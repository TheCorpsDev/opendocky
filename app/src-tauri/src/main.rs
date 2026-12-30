//! L'app di OpenDocky: la finestra, l'icona nell'area di notifica e il motore su un thread a
//! parte. Chiudendo la finestra l'app resta attiva; si esce dal menu dell'icona.
//!
//! `opendocky-app.exe [--dati <cartella>] [--senza-dispositivo]`

// Nella versione di rilascio non si apre la finestra nera della console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod update;

use opendocky_core::lang::tr;
use opendocky_core::tf;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
    thread::JoinHandle,
};

use base64::Engine as _;
use opendocky_core::{bundle, claude, edit::Command, icons, import, model::Profile, store::Store, view::Screen};
use opendocky_engine::{default_data_dir, installer_data_dir, Event, Options, Status};
use serde::Serialize;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, RunEvent, WindowEvent,
};

const OWN_EXE: &str = "opendocky-app.exe";
const LOG_LINES: usize = 60;

/// Ultimo stato noto, per la finestra che si apre (o si ricarica) dopo il motore.
#[derive(Debug, Clone, Serialize)]
struct LogLine {
    at: u64,
    text: String,
}

#[derive(Debug, Clone, Default, Serialize)]
struct Snapshot {
    screen: Option<Box<Screen>>,
    status: Status,
    log: Vec<LogLine>,
}

struct Shared {
    snapshot: Arc<Mutex<Snapshot>>,
    stop: Arc<AtomicBool>,
    /// La finestra si vede: non è chiusa né ridotta a icona.
    visible: Arc<AtomicBool>,
    engine: Mutex<Option<JoinHandle<()>>>,
    commands: Sender<Command>,
    images_dir: PathBuf,
}

#[tauri::command]
fn snapshot(shared: tauri::State<Shared>) -> Snapshot {
    shared.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Una modifica o uno spostamento: lo esegue il motore, che risponde con la nuova schermata.
#[tauri::command]
fn command(shared: tauri::State<Shared>, command: Command) -> Result<(), String> {
    shared.commands.send(command).map_err(|_| tr("il motore non è attivo", "the engine is not running").to_string())
}

/// Cifra una password con Windows: nel profilo si salva solo il risultato.
/// Prova indirizzo e chiave salvati: dice solo se Orbital risponde.
#[tauri::command(async)]
fn orbital_check() -> Result<(), String> {
    let settings = Store::new(options().data_dir).load()?.settings;
    opendocky_actions::orbital_check(&settings.orbital_url, &settings.orbital_key)
}

/// Cerca le prese Tapo ed entra in ognuna. `secret` è la password appena scritta, già cifrata;
/// senza, vale quella salvata.
#[tauri::command(async)]
fn tapo_search(email: String, secret: Option<String>) -> Result<Vec<opendocky_core::tapo::Plug>, String> {
    let settings = Store::new(options().data_dir).load()?.settings;
    let secret = secret.unwrap_or(settings.tapo_password);
    opendocky_actions::tapo_search(&email, &secret, &settings.tapo_plugs)
}

#[derive(Serialize)]
struct ClaudeStatus {
    /// Dove scrive il comando di Claude Code.
    folder: String,
    /// Da quanti secondi è arrivato l'ultimo segnale.
    seconds: Option<u64>,
}

#[tauri::command]
fn claude_status() -> ClaudeStatus {
    let folder = options().data_dir.join("claude");
    let seconds = claude::last_signal(&folder, std::time::SystemTime::now()).map(|age| age.as_secs());
    ClaudeStatus { folder: folder.display().to_string().replace('\\', "/"), seconds }
}

/// Come si collega Claude Code: la sua parte del README.
#[tauri::command]
fn claude_guide() -> Result<(), String> {
    opendocky_actions::open_page("https://github.com/TheCorpsDev/opendocky/blob/main/README.it.md#claude-code")
}

#[tauri::command]
fn seal_secret(plain: String) -> Result<String, String> {
    opendocky_actions::seal_secret(&plain)
}

/// Le uscite audio attive: id, nome e se è quella in uso.
#[tauri::command(async)]
fn output_list() -> Vec<(String, String, bool, &'static str)> {
    opendocky_actions::outputs().unwrap_or_default().into_iter().map(|o| (o.id, o.name, o.current, o.icon)).collect()
}

/// Le icone integrate: nome e contenuto SVG.
#[tauri::command]
fn icon_list() -> Vec<(&'static str, &'static str)> {
    icons::NAMES.iter().chain(opendocky_core::devices::NAMES).filter_map(|name| Some((*name, icons::markup(name)?))).collect()
}

/// Riceve i byte di un'immagine e restituisce il nome con cui è stata salvata. `async`: una foto grande
/// richiede qualche istante, e intanto la finestra non si deve fermare.
#[tauri::command(async)]
fn import_image(shared: tauri::State<Shared>, request: tauri::ipc::Request) -> Result<String, String> {
    match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => import::import(&shared.images_dir, bytes),
        _ => Err(tr("immagine mancante", "missing picture").into()),
    }
}

/// Come `import_image`, per lo sfondo unico: l'immagine resta intera.
#[tauri::command(async)]
fn import_wall(shared: tauri::State<Shared>, request: tauri::ipc::Request) -> Result<String, String> {
    match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => import::wall(&shared.images_dir, bytes),
        _ => Err(tr("immagine mancante", "missing picture").into()),
    }
}

#[derive(Serialize)]
struct AppEntry {
    id: String,
    name: String,
}

// Queste leggono dal sistema: `async` le tiene fuori dal thread della finestra.

/// Le app installate, come nel menu Start.
#[tauri::command(async)]
fn app_list() -> Result<Vec<AppEntry>, String> {
    Ok(opendocky_apps::list()?.into_iter().map(|a| AppEntry { id: a.id, name: a.name }).collect())
}

/// Icona piccola di un'app o di un file, per la finestra (data URI).
#[tauri::command(async)]
fn app_icon(path: String) -> Result<String, String> {
    let png = opendocky_apps::icon_png(&path, 48)?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

/// Un'immagine dei tasti così com'è nel file, per prenderne un colore esatto.
#[tauri::command(async)]
fn image_bytes(shared: tauri::State<Shared>, name: String) -> Result<tauri::ipc::Response, String> {
    import::read(&shared.images_dir, &name).map(tauri::ipc::Response::new).ok_or_else(|| tr("immagine non trovata", "picture not found").into())
}

/// Nome e copertina di una playlist di Spotify, per il tasto che la apre.
#[derive(Serialize)]
struct SpotifyLook {
    title: String,
    image: Option<String>,
}

#[tauri::command(async)]
fn spotify_look(shared: tauri::State<Shared>, link: String) -> Result<SpotifyLook, String> {
    let (title, picture) = opendocky_actions::spotify_cover(&link)?;
    let image = picture.and_then(|bytes| import::import(&shared.images_dir, &bytes).ok());
    Ok(SpotifyLook { title, image })
}

/// Salva l'icona di un'app o di un file tra le immagini, per metterla su un controllo.
#[tauri::command(async)]
fn app_image(shared: tauri::State<Shared>, path: String) -> Result<String, String> {
    import::import(&shared.images_dir, &opendocky_apps::icon_png(&path, 256)?)
}

fn publish(app: &AppHandle, snapshot: &Mutex<Snapshot>, event: Event) {
    let mut language_changed = false;
    if let Ok(mut s) = snapshot.lock() {
        match &event {
            Event::Screen(screen) => {
                language_changed = s.screen.as_ref().is_some_and(|before| before.lang != screen.lang);
                s.screen = Some(screen.clone());
            }
            Event::Status(status) => s.status = status.clone(),
            Event::Log { at, text } => {
                s.log.push(LogLine { at: *at, text: text.clone() });
                let excess = s.log.len().saturating_sub(LOG_LINES);
                s.log.drain(..excess);
            }
            Event::Input(_) | Event::Level(_) | Event::Turned { .. } | Event::Dials { .. } => {}
        }
    }
    let _ = app.emit("engine", &event);
    // fuori dal lucchetto: cambiare il menu passa dal thread principale
    if language_changed {
        if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), tray_menu(app)) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

fn publish_log(app: &AppHandle, text: &str) {
    if let Some(shared) = app.try_state::<Shared>() {
        publish(app, &shared.snapshot, Event::log(text));
    }
}

fn options() -> Options {
    let args: Vec<String> = std::env::args().collect();
    Options {
        data_dir: args
            .iter()
            .position(|a| a == "--dati")
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
            .unwrap_or_else(default_data_dir),
        own_exe: OWN_EXE.into(),
        use_device: !args.iter().any(|a| a == "--senza-dispositivo"),
    }
}

fn start_engine(
    app: AppHandle,
    options: Options,
    commands: Receiver<Command>,
    snapshot: Arc<Mutex<Snapshot>>,
    stop: Arc<AtomicBool>,
    visible: Arc<AtomicBool>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("runtime del motore");
        let result = runtime.block_on(opendocky_engine::run(options, commands, &stop, &visible, |event| {
            publish(&app, &snapshot, event)
        }));
        if let Err(message) = result {
            publish(&app, &snapshot, Event::Status(Status { connected: false, message: message.clone() }));
            publish(&app, &snapshot, Event::log(tf!("ERRORE: {message}", "ERROR: {message}")));
        }
    })
}

/// Una prova (senza dispositivo e con dati a parte) può stare accanto all'app vera e non tocca
/// quello che vale per lei.
fn trial() -> bool {
    ["--senza-dispositivo", "--dati"].iter().all(|flag| std::env::args().any(|a| a == *flag))
}

/// Dove Windows legge cosa avviare insieme a lui; le prove scrivono altrove.
fn startup_key() -> &'static str {
    if trial() {
        r"Software\OpenDocky\Prova"
    } else {
        r"Software\Microsoft\Windows\CurrentVersion\Run"
    }
}

/// Avviato da Windows la finestra resta chiusa: c'è l'icona vicino all'orologio.
fn startup_line() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(format!("\"{}\" --ridotto", exe.display()))
}

/// Questa copia viene dal Microsoft Store: si aggiorna da lì. Le prove restano prove anche nel pacchetto.
fn from_store() -> bool {
    opendocky_actions::from_store() && !trial()
}

// `async`: nella copia dello Store risponde Windows, con i suoi tempi

#[tauri::command(async)]
fn autostart() -> bool {
    if from_store() {
        return opendocky_actions::store_startup();
    }
    opendocky_actions::startup_command(startup_key()).is_some()
}

#[tauri::command(async)]
fn set_autostart(on: bool) -> Result<(), String> {
    if from_store() {
        return opendocky_actions::set_store_startup(on);
    }
    let line = if on { Some(startup_line()?) } else { None };
    opendocky_actions::set_startup_command(startup_key(), line.as_deref())
}

/// Scrive in un file i profili scelti (nessuno = tutti) con le loro immagini, senza password.
/// I profili con questi id (nessuno = tutti), come sono salvati.
fn saved_profiles(ids: &[String]) -> Result<Vec<Profile>, String> {
    // il motore salva a ogni modifica: sui dati su disco c'è quello che si vede
    let mut profiles = Store::new(options().data_dir).load()?.profiles;
    if !ids.is_empty() {
        profiles.retain(|p| ids.contains(&p.id));
    }
    if profiles.is_empty() {
        return Err(tr("il profilo non esiste più", "the profile no longer exists").into());
    }
    Ok(profiles)
}

/// Quante password salvate finirebbero nell'esportazione.
#[tauri::command(async)]
fn export_secrets(ids: Vec<String>) -> Result<usize, String> {
    Ok(bundle::count_secrets(&saved_profiles(&ids)?))
}

/// Con `password` il file è cifrato e porta anche le password dei tasti; senza, quelle restano fuori.
#[tauri::command(async)]
fn export_profiles(shared: tauri::State<Shared>, path: PathBuf, ids: Vec<String>, password: Option<String>) -> Result<usize, String> {
    let profiles = saved_profiles(&ids)?;
    let default = Store::new(options().data_dir).load()?.settings.default_profile;
    let text = match password {
        Some(password) => bundle::export_locked(&profiles, &default, &shared.images_dir, &password, |secret| {
            opendocky_actions::unseal_secret(secret)
                .map_err(|_| tr("una password salvata non si rilegge: rimettila nel suo tasto, o esporta senza password", "a saved password cannot be read: type it again in its key, or export without passwords").to_string())
        })?,
        None => bundle::export(&profiles, &default, &shared.images_dir)?,
    };
    std::fs::write(&path, text).map_err(|e| tf!("non riesco a scrivere il file: {e}", "Could not write the file: {e}"))?;
    Ok(profiles.len())
}

fn read_bundle(path: &PathBuf) -> Result<String, String> {
    if std::fs::metadata(path).is_ok_and(|file| file.len() > bundle::MAX_FILE as u64) {
        return Err(tr("il file è troppo grande", "the file is too large").into());
    }
    std::fs::read_to_string(path).map_err(|e| tf!("non riesco a leggere il file: {e}", "Could not read the file: {e}"))
}

/// Il file chiede una password per essere importato?
#[tauri::command(async)]
fn bundle_locked(path: PathBuf) -> Result<bool, String> {
    Ok(bundle::is_locked(&read_bundle(&path)?))
}

/// Un file da importare, accanto a quello che c'è: le password sono in chiaro da entrambe le parti,
/// così si possono confrontare. Non escono mai da qui.
struct Opened {
    parsed: bundle::Parsed,
    here: Vec<Profile>,
    /// Password di un file vecchio che qui non si rileggono.
    lost: usize,
}

fn open_bundle(path: &PathBuf, password: Option<&str>) -> Result<Opened, String> {
    let text = read_bundle(path)?;
    let mut parsed = bundle::parse(&text, password)?;
    let mut lost = 0;
    if !bundle::is_locked(&text) {
        // i file di prima hanno le password cifrate da Windows: altrove si svuotano
        lost = bundle::drop_unreadable(&mut parsed.profiles, opendocky_actions::secret_readable);
        bundle::map_secrets(&mut parsed.profiles, opendocky_actions::unseal_secret)?;
    }
    let mut here = Store::new(options().data_dir).load()?.profiles;
    // una password che non si rilegge resta com'è: risulterà diversa
    bundle::map_secrets(&mut here, |secret| Ok(opendocky_actions::unseal_secret(secret).unwrap_or_else(|_| secret.into())))?;
    Ok(Opened { parsed, here, lost })
}

#[derive(Serialize)]
struct Preview {
    /// I nomi dei profili che ci sono adesso.
    here: Vec<String>,
    /// Sono solo quelli di esempio, mai toccati.
    untouched: bool,
    /// Password salvate adesso.
    secrets: usize,
    profiles: Vec<Incoming>,
}

#[derive(Serialize)]
struct Incoming {
    name: String,
    pages: usize,
    keys: usize,
    passwords: usize,
    status: bundle::Status,
}

/// Cosa c'è in un file, prima di importarlo: non cambia niente.
#[tauri::command(async)]
fn preview_profiles(path: PathBuf, password: Option<String>) -> Result<Preview, String> {
    let Opened { parsed, here, .. } = open_bundle(&path, password.as_deref())?;
    let profiles = parsed
        .profiles
        .iter()
        .map(|p| Incoming {
            name: p.name.clone(),
            pages: p.pages.len(),
            keys: p.pages.iter().map(|page| &page.keys).chain(p.folders.values().flat_map(|f| &f.pages).map(|page| &page.keys)).map(|keys| keys.iter().flatten().count()).sum(),
            passwords: bundle::count_secrets(std::slice::from_ref(p)),
            status: bundle::status(&here, p),
        })
        .collect();
    Ok(Preview { untouched: bundle::untouched(&here), secrets: bundle::count_secrets(&here), here: here.into_iter().map(|p| p.name).collect(), profiles })
}

#[derive(Serialize)]
struct Imported {
    added: usize,
    lost: usize,
}

/// Legge un file esportato: le immagini si copiano qui, i profili li aggiunge il motore. Con
/// `replace` prendono il posto di quelli che ci sono; unendo, quelli già uguali si saltano.
#[tauri::command(async)]
fn import_profiles(shared: tauri::State<Shared>, path: PathBuf, password: Option<String>, replace: bool) -> Result<Imported, String> {
    let Opened { parsed, here, lost } = open_bundle(&path, password.as_deref())?;
    let mut profiles = parsed.profiles.clone();
    if !replace {
        profiles.retain(|p| bundle::status(&here, p) != bundle::Status::Same);
    }
    let added = profiles.len();
    if added > 0 {
        // le password tornano cifrate da Windows prima di arrivare al motore
        bundle::map_secrets(&mut profiles, opendocky_actions::seal_secret)?;
        parsed.save_images(&shared.images_dir)?;
        shared
            .commands
            .send(Command::ImportProfiles { profiles, replace, default: parsed.default })
            .map_err(|_| tr("il motore non è attivo", "the engine is not running").to_string())?;
    }
    Ok(Imported { added, lost })
}

/// Crea la finestra descritta in `tauri.conf.json`, ancora nascosta. Nella copia dello Store i dati di WebView2
/// stanno con quelli del pacchetto: al loro posto solito li dividerebbe con la copia dell'installer, e
/// disinstallandone una resterebbero lì o sparirebbero all'altra.
fn open_window(app: &tauri::App) -> tauri::Result<()> {
    let config = &app.config().app.windows[0];
    let mut window = tauri::WebviewWindowBuilder::from_config(app, config)?;
    if from_store() {
        if let Some(data) = opendocky_actions::store_data_dir() {
            window = window.data_directory(data.with_file_name("WebView"));
        }
    }
    window.build().map(drop)
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        set_visible(app, true);
    }
}

/// Avviata senza mostrare la finestra: c'è l'icona vicino all'orologio.
fn minimised() -> bool {
    std::env::args().any(|a| a == "--ridotto") || opendocky_actions::started_with_windows()
}

/// Dice al motore se la finestra si vede. Le prove che girano a finestra chiusa la guardano lo stesso.
fn set_visible(app: &AppHandle, visible: bool) {
    if let Some(shared) = app.try_state::<Shared>() {
        shared.visible.store(visible || (trial() && minimised()), Ordering::Relaxed);
    }
}

/// Il menu dell'icona vicino all'orologio, nella lingua in uso.
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", tr("Apri OpenDocky", "Open OpenDocky"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", tr("Esci", "Quit"), true, None::<&str>)?;
    Menu::with_items(app, &[&open, &quit])
}

fn tray(app: &tauri::App) -> tauri::Result<()> {
    let menu = tray_menu(app.handle())?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("OpenDocky")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Ferma il motore e aspetta che abbia rimesso il dispositivo a riposo.
fn stop_engine(app: &AppHandle) {
    if let Some(shared) = app.try_state::<Shared>() {
        shared.stop.store(true, Ordering::Relaxed);
        if let Some(engine) = shared.engine.lock().ok().and_then(|mut e| e.take()) {
            let _ = engine.join();
        }
    }
}

fn main() {
    // il motore sceglie la lingua più tardi: qui serve già per dire che WebView2 manca
    opendocky_engine::init_language(&options().data_dir);
    if !opendocky_actions::ensure_webview(|| tauri::webview_version().is_ok()) {
        return;
    }
    let mut builder = tauri::Builder::default();
    if !trial() {
        // un secondo avvio riporta in primo piano la finestra già aperta
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_window(app)));
    }
    builder
        // per scegliere programmi e file dalle azioni
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            open_window(app)?;
            let adopted = if from_store() { Store::new(options().data_dir).adopt(&installer_data_dir()) } else { Ok(false) };
            opendocky_engine::init_language(&options().data_dir);
            tray(app)?;
            let snapshot = Arc::new(Mutex::new(Snapshot::default()));
            let stop = Arc::new(AtomicBool::new(false));
            let options = options();
            let store = Store::new(&options.data_dir);
            let images_dir = store.images_dir();
            // lo Store aggiorna da sé, senza che nessuno abbia la finestra davanti
            let updated = !from_store() && store.just_updated(&app.package_info().version.to_string());
            let (commands, received) = channel();
            let visible = Arc::new(AtomicBool::new(trial() && minimised()));
            let engine = start_engine(app.handle().clone(), options, received, snapshot.clone(), stop.clone(), visible.clone());
            app.manage(Shared { snapshot, stop, visible, engine: Mutex::new(Some(engine)), commands, images_dir });
            match adopted {
                Ok(true) => publish_log(app.handle(), tr("Ho copiato qui i profili della versione installata a parte.", "I copied the profiles of the separately installed version here.")),
                Ok(false) => {}
                Err(error) => publish_log(app.handle(), &tf!("Non riesco a copiare i profili della versione installata a parte: {error}", "Could not copy the profiles of the separately installed version: {error}")),
            }
            // se il programma è stato spostato, l'avvio con Windows deve puntare qui
            if !from_store() {
                if let (Some(old), Ok(line)) = (opendocky_actions::startup_command(startup_key()), startup_line()) {
                    if old != line {
                        let _ = opendocky_actions::set_startup_command(startup_key(), Some(&line));
                    }
                }
            }
            // l'installer la riavvia con le opzioni che aveva, anche `--ridotto` se era partita con
            // Windows: ma chi aggiorna lo fa dalla finestra, e la rivuole
            if !minimised() || updated {
                show_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window.hide();
                set_visible(window.app_handle(), false);
            }
            // anche ridurla a icona e ripristinarla passano da qui
            WindowEvent::Resized(_) | WindowEvent::Focused(_) => {
                let seen = window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false);
                set_visible(window.app_handle(), seen);
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![snapshot, command, icon_list, output_list, seal_secret, orbital_check, tapo_search, claude_status, claude_guide, import_image, image_bytes, app_list, app_icon, app_image, spotify_look, autostart, set_autostart, export_profiles, import_profiles, export_secrets, bundle_locked, preview_profiles, import_wall, update::update_from_store, update::update_check, update::update_notify, update::update_install, update::update_page])
        .build(tauri::generate_context!())
        .expect("avvio di OpenDocky")
        .run(|app, event| {
            // all'uscita aspetta il motore, che rimette il dispositivo a riposo
            if let RunEvent::Exit = event {
                stop_engine(app);
            }
        });
}
