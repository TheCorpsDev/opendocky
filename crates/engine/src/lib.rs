//! Il motore: tiene insieme dispositivo e logica, ed è lo stesso per il programma senza finestra
//! e per l'app. Chi lo usa riceve eventi (schermata, stato, ingressi, messaggi).
//!
//! Funziona anche senza dispositivo: la schermata si aggiorna e il collegamento viene ritentato.

use opendocky_core::lang::tr;
use opendocky_core::tf;
use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Receiver,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use opendocky_actions::{local_time, running_programs, session_locked, show_popup, tapo_problem, Report, Runner};
use opendocky_core::{
    claude,
    orbital::{Count, Problem},
    conflict, popup,
    controller::{AudioChange, device_brightness, Controller, Level, Out},
    edit::Command,
    example,
    input::Input,
    model::{Action, Key},
    render::{Overlay, Renderer},
    timer::Face,
    store::Store,
    view::{self, Screen},
};
use opendocky_device::Akp03;
use serde::Serialize;

const RETRY: Duration = Duration::from_secs(1);
const KEEP_ALIVE: Duration = Duration::from_secs(10);
const RELOAD_CHECK: Duration = Duration::from_secs(1);
const CONFLICT_CHECK: Duration = Duration::from_secs(3);
/// Ogni quanto si guarda quale app è in primo piano, per i profili che si attivano da soli.
const FRONT_EVERY: Duration = Duration::from_millis(700);
const LOCK_EVERY: Duration = Duration::from_secs(1);
/// Ogni quanto si guarda l'uscita audio in uso, se un tasto in vista la mostra.
const OUTPUT_EVERY: Duration = Duration::from_millis(1500);
/// Il microfono si può silenziare anche da altre app: il suo tasto lo segue.
const MICROPHONE_EVERY: Duration = Duration::from_millis(1000);
const APPS_EVERY: Duration = Duration::from_millis(2000);
const STATS_EVERY: Duration = Duration::from_millis(2000);
const PLAYING_EVERY: Duration = Duration::from_secs(1);
const CLAUDE_EVERY: Duration = Duration::from_secs(1);
const ORBITAL_LOOK: Duration = Duration::from_millis(500);
const ORBITAL_EVERY: Duration = Duration::from_secs(90);
/// Una presa la si accende anche dal telefono: il tasto la rilegge spesso.
const TAPO_LOOK: Duration = Duration::from_millis(500);
const TAPO_EVERY: Duration = Duration::from_secs(10);
/// Per quanto resta in vista il riquadro del volume di Windows dopo l'ultimo tasto.
const WINDOWS_FLYOUT: Duration = Duration::from_secs(3);
/// Ogni quanto si guarda l'ora.
const CLOCK_EVERY: Duration = Duration::from_millis(500);
/// Ogni quanto si rileggono i volumi: possono cambiare anche da Windows o dall'app stessa.
const DIALS_EVERY: Duration = Duration::from_millis(700);
/// Un volume entra nel registro quando ha smesso di cambiare, non a ogni scatto.
const LOG_SETTLE: Duration = Duration::from_millis(400);
/// Durante le modifiche, una copia di sicurezza del profilo ogni tanto e non a ogni tocco.
const BACKUP_EVERY: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Screen(Box<Screen>),
    Status(Status),
    Input(InputNote),
    /// Un volume o la luminosità appena cambiati.
    Level(Level),
    /// Scatti appena dati a un volume, prima che Windows li applichi.
    Turned { knob: usize, points: i16 },
    /// A che punto sono le manopole che regolano qualcosa.
    Dials { levels: Vec<Level> },
    Log {
        /// Quando, in millisecondi dal 1970: l'ora da mostrare la calcola la finestra.
        at: u64,
        text: String,
    },
}

impl Event {
    pub fn log(text: impl Into<String>) -> Event {
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        Event::Log { at, text: text.into() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Status {
    pub connected: bool,
    pub message: String,
}

/// Un controllo premuto, rilasciato o girato (per animare la finestra).
#[derive(Debug, Clone, Serialize)]
pub struct InputNote {
    /// `key`, `button` o `knob`.
    pub control: &'static str,
    pub index: usize,
    /// `down`, `up` o `turn`.
    pub event: &'static str,
    pub direction: i8,
}

impl From<Input> for InputNote {
    fn from(input: Input) -> Self {
        let state = |pressed| if pressed { "down" } else { "up" };
        let (control, index, event, direction) = match input {
            Input::Key { index, pressed } => ("key", index, state(pressed), 0),
            Input::Button { index, pressed } => ("button", index, state(pressed), 0),
            Input::KnobPress { index, pressed } => ("knob", index, state(pressed), 0),
            Input::KnobTurn { index, direction } => ("knob", index, "turn", direction),
        };
        Self { control, index, event, direction }
    }
}

pub struct Options {
    /// Cartella dei dati.
    pub data_dir: PathBuf,
    /// Nome del proprio eseguibile, per non scambiarlo per un altro programma.
    pub own_exe: String,
    /// `false`: non tocca il dispositivo (prove dell'interfaccia).
    pub use_device: bool,
}

/// Cartella dei dati predefinita: `%APPDATA%\OpenDocky`, o quella che Windows dà alla copia dello Store.
pub fn default_data_dir() -> PathBuf {
    opendocky_actions::store_data_dir().unwrap_or_else(installer_data_dir)
}

/// Dove tiene i dati la copia dell'installer: `%APPDATA%\OpenDocky`.
pub fn installer_data_dir() -> PathBuf {
    match std::env::var_os("APPDATA") {
        Some(appdata) => PathBuf::from(appdata).join("OpenDocky"),
        None => "opendocky-dati".into(),
    }
}

/// Il software Ajazz, OpenDeck o un altro OpenDocky, se in esecuzione.
pub fn other_software(own_exe: &str) -> Option<&'static str> {
    conflict::running_in(&running_programs(), own_exe)
}

struct Engine<F: FnMut(Event)> {
    store: Store,
    controller: Controller,
    renderer: Renderer,
    device: Option<Akp03>,
    status: Status,
    fingerprint: u64,
    log: Option<File>,
    runner: Runner,
    /// `None` = da leggere subito.
    dials_read: Option<Instant>,
    /// `None` = da leggere subito.
    front_read: Option<Instant>,
    lock_read: Option<Instant>,
    locked: bool,
    output_read: Option<Instant>,
    microphone_read: Option<Instant>,
    apps_read: Option<Instant>,
    stats_read: Option<Instant>,
    /// Quando si è chiesto l'ultima volta a ogni indirizzo dei tasti di stato.
    servers_asked: HashMap<String, Instant>,
    /// Quando si è chiesto a Windows qualcosa che fa comparire il suo riquadro del volume.
    flyout: Option<Instant>,
    clock_read: Option<Instant>,
    playing_read: Option<Instant>,
    orbital_read: Option<Instant>,
    tapo_read: Option<Instant>,
    /// L'ultima lettura delle prese: quando, con che account e di quali.
    tapo_asked: Option<(Instant, String, String, Vec<(String, bool)>)>,
    claude_read: Option<Instant>,
    /// Dove il comando di Claude Code scrive le sessioni.
    claude_folder: PathBuf,
    /// Fino a quando le sessioni in attesa sono state viste.
    claude_seen: Option<SystemTime>,
    /// L'ultima richiesta a Orbital: quando, e con che indirizzo, chiave e conteggi.
    orbital_asked: Option<(Instant, String, String, Vec<Count>)>,
    /// Volume in attesa di finire nel registro: nome, riga e ultimo cambio.
    level_log: Option<(String, String, Instant)>,
    backed_up: HashMap<String, Instant>,
    /// Ultima posizione scritta nel registro.
    place: String,
    start: Instant,
    sink: F,
}

impl<F: FnMut(Event)> Engine<F> {
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn log(&mut self, text: impl Into<String>) {
        let text = text.into();
        if let Some(file) = self.log.as_mut() {
            let _ = writeln!(file, "[{:9.3}] {text}", self.start.elapsed().as_secs_f64());
        }
        (self.sink)(Event::log(text));
    }

    fn set_status(&mut self, connected: bool, message: impl Into<String>) {
        let status = Status { connected, message: message.into() };
        if status != self.status {
            self.status = status.clone();
            self.log(status.message.clone());
            (self.sink)(Event::Status(status));
        }
    }

    /// La lingua è cambiata: lo stato che non si ripete da solo si riscrive. Gli altri (in attesa,
    /// altro programma aperto) li riscrive il prossimo tentativo di collegamento.
    fn translate_status(&mut self, use_device: bool) {
        if self.device.is_some() {
            self.set_status(true, tr("AKP03E collegato", "AKP03E connected"));
        } else if !use_device {
            self.set_status(false, tr("Prova senza dispositivo", "Trial without device"));
        }
    }

    fn lost(&mut self, error: String) {
        self.device = None;
        self.set_status(false, tf!("Collegamento perso: {error}", "Connection lost: {error}"));
    }

    fn send_screen(&mut self) {
        let mut screen = view::screen(
            &self.controller.library,
            &self.controller.nav,
            &self.renderer,
            self.controller.dark,
            self.controller.lit(),
            &self.controller.timers(),
        );
        if let Some(picture) = self.controller.dark_picture() {
            view::show_picture(&mut screen, &self.renderer, picture);
        }
        if self.controller.clock_saver() {
            view::show_clock(&mut screen, &self.renderer);
        }
        screen.can_undo = self.controller.history.can_undo();
        screen.can_redo = self.controller.history.can_redo();
        (self.sink)(Event::Screen(Box::new(screen)));
    }

    async fn read_claude(&mut self) {
        if !self.controller.shows_claude() {
            return;
        }
        let sessions = claude::read(&self.claude_folder, SystemTime::now(), self.claude_seen);
        if self.renderer.set_claude(sessions) {
            self.redraw().await;
        }
    }

    async fn ask_orbital(&mut self) {
        let wanted = self.controller.orbital_wanted();
        if wanted.is_empty() {
            return;
        }
        let settings = &self.controller.library.settings;
        let (url, key) = (settings.orbital_url.clone(), settings.orbital_key.clone());
        let moved = self.orbital_asked.as_ref().is_some_and(|(_, u, k, _)| *u != url || *k != key);
        let due = self.orbital_asked.as_ref().is_none_or(|(at, _, _, w)| at.elapsed() >= ORBITAL_EVERY || *w != wanted);
        if !moved && !due {
            return;
        }
        self.orbital_asked = Some((Instant::now(), url.clone(), key.clone(), wanted.clone()));
        if url.is_empty() || key.is_empty() {
            if self.renderer.set_orbital(Some(Err(Problem::NotConnected))) {
                self.redraw().await;
            }
            return;
        }
        // con un altro indirizzo o un'altra chiave i numeri di prima non valgono
        if moved && self.renderer.set_orbital(None) {
            self.redraw().await;
        }
        self.runner.orbital(url, key, wanted);
    }

    async fn ask_tapo(&mut self) {
        let wanted = self.controller.tapo_wanted();
        if wanted.is_empty() {
            return;
        }
        let settings = &self.controller.library.settings;
        let (email, secret) = (settings.tapo_email.clone(), settings.tapo_password.clone());
        let moved = self.tapo_asked.as_ref().is_some_and(|(_, e, s, _)| *e != email || *s != secret);
        let due = self.tapo_asked.as_ref().is_none_or(|(at, _, _, w)| at.elapsed() >= TAPO_EVERY || *w != wanted);
        if !moved && !due {
            return;
        }
        // di una presa cercata di nuovo o di un altro account non vale più quello di prima
        if moved {
            self.renderer.forget_tapo();
        }
        let plugs: Vec<_> = wanted
            .iter()
            .filter_map(|(id, watts)| settings.tapo_plugs.iter().find(|plug| plug.id == *id).map(|plug| (plug.clone(), *watts)))
            .collect();
        let missing: Vec<String> = wanted
            .iter()
            .map(|(id, _)| id.clone())
            .filter(|id| email.is_empty() || secret.is_empty() || plugs.iter().all(|(plug, _)| plug.id != *id))
            .collect();
        self.tapo_asked = Some((Instant::now(), email.clone(), secret.clone(), wanted));
        let mut changed = moved;
        for id in &missing {
            changed |= self.renderer.set_tapo(id, Err(opendocky_core::tapo::Problem::NotConnected));
        }
        if changed {
            self.redraw().await;
        }
        if !email.is_empty() && !secret.is_empty() && !plugs.is_empty() {
            self.runner.read_tapo(email, secret, plugs);
        }
    }

    /// Quello che sta sopra al tasto `i` della schermata: com'è messo, che pagina è, lo sfondo unico.
    fn overlay(&self, i: usize, key: Option<&Key>, on: bool, wall: Option<&str>, timer: Option<Face>) -> Overlay {
        let page = self.controller.nav.page;
        let pages = self.controller.nav.current_profile(&self.controller.library).map_or(1, |p| p.pages.len());
        let mut overlay = view::overlay_for(key, page, pages, on, &self.controller.library.settings.plugins_off);
        overlay.wall = wall.map(|wall| (wall.to_string(), i));
        overlay.timer = timer;
        overlay
    }

    async fn redraw(&mut self) {
        let place = self.controller.nav.announce(&self.controller.library);
        // modificando un tasto si ridisegna spesso: il registro segna solo gli spostamenti
        if place != self.place {
            self.log(place.clone());
            self.place = place;
        }
        self.send_screen();
        let Some(device) = &self.device else { return };
        let size = self.controller.library.settings.display_size;
        // spenti: alla luminosità zero il pannello resta visibile, quindi si manda anche il nero
        // (o l'immagine scelta per i display spenti)
        let dark = self.controller.dark;
        let lit = self.controller.lit();
        let timers = self.controller.timers();
        let wall = if dark { self.controller.dark_picture() } else { self.controller.nav.wall(&self.controller.library) };
        let images: Vec<_> = self
            .controller
            .nav
            .keys(&self.controller.library)
            .into_iter()
            .zip(lit)
            .map(|(key, on)| (if dark { None } else { key }, on))
            .enumerate()
            .map(|(i, (key, on))| {
                if self.controller.clock_saver() {
                    return self.renderer.clock_tile(i, size);
                }
                let overlay = self.overlay(i, key, on, wall, timers[i].clone());
                self.renderer.key(key, &overlay, size)
            })
            .collect();
        if let Err(e) = device.draw(&images).await {
            self.lost(e);
        }
    }

    /// Un timer o lo stato del computer ha cambiato quello che mostra: la finestra si aggiorna e sul
    /// dispositivo si rimandano solo quei tasti, non tutti e sei.
    async fn redraw_live(&mut self) {
        self.send_screen();
        if self.controller.dark || self.controller.clock_saver() {
            return;
        }
        let Some(device) = &self.device else { return };
        let size = self.controller.library.settings.display_size;
        let (lit, timers) = (self.controller.lit(), self.controller.timers());
        let wall = self.controller.nav.wall(&self.controller.library);
        let keys = self.controller.nav.keys(&self.controller.library);
        let images: Vec<(usize, _)> = (0..timers.len())
            .filter(|i| timers[*i].is_some() || keys[*i].is_some_and(|k| k.action.is_live()))
            .map(|i| (i, self.renderer.key(keys[i], &self.overlay(i, keys[i], lit[i], wall, timers[i].clone()), size)))
            .collect();
        if images.is_empty() {
            return;
        }
        if let Err(e) = device.draw_some(&images).await {
            self.lost(e);
        }
    }

    async fn apply(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Redraw => {
                    // con un'altra schermata le manopole possono regolare altro
                    self.dials_read = None;
                    self.output_read = None;
                    self.microphone_read = None;
                    self.apps_read = None;
                    self.stats_read = None;
                    self.playing_read = None;
                    self.redraw().await
                }
                Out::Refresh => self.send_screen(),
                Out::Timers => self.redraw_live().await,
                Out::Brightness(value) => {
                    if let Some(device) = &self.device {
                        if let Err(e) = device.set_brightness(device_brightness(value)).await {
                            self.lost(e);
                        }
                    }
                }
                Out::Tapo { plug, op } => {
                    let settings = &self.controller.library.settings;
                    if let Some(plug) = settings.tapo_plugs.iter().find(|known| known.id == plug) {
                        self.runner.switch_tapo(settings.tapo_email.clone(), settings.tapo_password.clone(), plug.clone(), op);
                    }
                }
                // al prossimo giro si rilegge
                Out::ClaudeSeen => {
                    self.claude_seen = Some(SystemTime::now());
                    self.claude_read = None;
                }
                Out::SaveSettings => {
                    if let Err(e) = self.store.save_settings(&self.controller.library.settings) {
                        self.log(tf!("Non riesco a salvare le impostazioni: {e}", "Could not save the settings: {e}"));
                    }
                    // la modifica è nostra: non deve far ricaricare
                    self.fingerprint = self.store.fingerprint();
                }
                Out::SaveProfile(id) => self.save_profile(&id),
                Out::DeleteProfile(id) => {
                    if let Err(e) = self.store.delete_profile(&id) {
                        self.log(tf!("Non riesco a togliere il profilo: {e}", "Could not remove the profile: {e}"));
                    }
                    self.fingerprint = self.store.fingerprint();
                }
                Out::Run(action) => {
                    if matches!(&action, Action::Media { key } if ["volume_up", "volume_down", "mute"].contains(&key.as_str())) {
                        self.flyout = Some(Instant::now());
                    }
                    self.runner.run(action)
                }
                Out::RunElsewhere(action) => self.runner.run_elsewhere(action),
                Out::Flow { steps } => self.runner.flow(steps),
                Out::Audio(request) => {
                    // la finestra muove subito il pallino, senza aspettare che Windows risponda
                    if let (Some(knob), Some(points)) = (request.knob, request.points()) {
                        (self.sink)(Event::Turned { knob, points });
                    }
                    // il generale passa dai tasti del volume, che mostrano il riquadro di Windows
                    if request.apps.is_none() && !matches!(request.change, AudioChange::To(_)) {
                        self.flyout = Some(Instant::now());
                    }
                    self.runner.audio(request)
                }
                Out::Level(level) => (self.sink)(Event::Level(level)),
                Out::Log(text) => self.log(text),
            }
        }
    }

    /// Il popup del volume di un'app, con l'aspetto della manopola che lo muove.
    fn popup(&self, level: &Level) {
        let library = &self.controller.library;
        let knob = level.knob.and_then(|i| self.controller.nav.knob(library, i));
        let content = popup::Popup {
            percent: level.percent,
            muted: level.muted,
            missing: level.missing,
            image: knob.and_then(|k| k.image.clone()),
            icon: knob.map(|k| k.icon.clone().unwrap_or_else(|| view::knob_look(&k.rotate).0.into())),
        };
        let raised = self.flyout.is_some_and(|at| at.elapsed() < WINDOWS_FLYOUT);
        show_popup(&self.renderer, &content, library.settings.popup_over_games, raised);
    }

    fn save_profile(&mut self, id: &str) {
        let Some(profile) = self.controller.library.profile(id) else { return };
        let backup = self.backed_up.get(id).is_none_or(|t| t.elapsed() >= BACKUP_EVERY);
        let saved = if backup { self.store.save_profile(profile) } else { self.store.write_profile(profile) };
        match saved {
            Ok(()) if backup => {
                self.backed_up.insert(id.into(), Instant::now());
            }
            Ok(()) => {}
            Err(e) => self.log(tf!("Non riesco a salvare il profilo: {e}", "Could not save the profile: {e}")),
        }
        // la modifica è nostra: non deve far ricaricare
        self.fingerprint = self.store.fingerprint();
    }

    async fn connect(&mut self, own_exe: &str) {
        // gli altri programmi contano solo se c'è un dispositivo da contendersi
        let opened = match Akp03::present().await {
            Ok(true) => {
                if let Some(name) = other_software(own_exe) {
                    self.set_status(false, tf!("È aperto «{name}»: chiudilo (anche dall'icona vicino all'orologio).", "«{name}» is open: close it (also from the icon next to the clock)."));
                    return;
                }
                Akp03::open().await
            }
            Ok(false) => Ok(None),
            Err(e) => Err(e),
        };
        match opened {
            Ok(Some(device)) => {
                self.device = Some(device);
                self.set_status(true, tr("AKP03E collegato", "AKP03E connected"));
                let outs = self.controller.connected();
                self.apply(outs).await;
            }
            Ok(None) => self.set_status(false, tr("In attesa dell'AKP03E: collegalo al PC.", "Waiting for the AKP03E: connect it to the PC.")),
            Err(e) => self.set_status(false, tf!("Dispositivo non disponibile: {e}", "Device not available: {e}")),
        }
    }

    async fn reload_if_changed(&mut self) {
        let fingerprint = self.store.fingerprint();
        if fingerprint == self.fingerprint {
            return;
        }
        self.fingerprint = fingerprint;
        match self.store.load() {
            Ok(library) => {
                self.log(tr("File modificati: ricaricati.", "Files changed: reloaded."));
                self.renderer.forget_pictures();
                let outs = self.controller.reload(library);
                self.apply(outs).await;
            }
            // un errore di battitura nel JSON non deve fermare il programma
            Err(e) => self.log(tf!("Non ricarico, il file ha un errore: {e}", "Not reloading, the file has an error: {e}")),
        }
    }
}

/// Sceglie la lingua di quello che si scrive: quella salvata, altrimenti quella di Windows.
/// Serve prima di creare i profili di esempio e il menu vicino all'orologio.
pub fn init_language(data_dir: &std::path::Path) {
    opendocky_core::lang::set_system(!opendocky_actions::system_is_italian());
    let store = Store::new(data_dir);
    if !store.is_empty() {
        if let Ok(library) = store.load() {
            opendocky_core::lang::apply(&library.settings.language);
        }
    }
}

/// Esegue il motore finché `stop` non diventa vero. `visible`: qualcuno sta guardando la finestra; senza,
/// quello che serve solo a lei non si legge.
///
/// Va eseguito su un runtime tokio multi-thread (lo richiede il driver per le immagini).
pub async fn run(
    options: Options,
    commands: Receiver<Command>,
    stop: &AtomicBool,
    visible: &AtomicBool,
    sink: impl FnMut(Event),
) -> Result<(), String> {
    init_language(&options.data_dir);
    let store = Store::new(&options.data_dir);
    std::fs::create_dir_all(store.images_dir()).map_err(|e| e.to_string())?;
    let seeded = store.is_empty();
    if seeded {
        store.save(&example::library())?;
    }
    let library = store.load()?;

    let log_path = options.data_dir.join("opendocky.log");
    if std::fs::metadata(&log_path).is_ok_and(|m| m.len() > 1_000_000) {
        let _ = std::fs::remove_file(&log_path);
    }

    let mut engine = Engine {
        renderer: Renderer::new(store.images_dir()),
        fingerprint: store.fingerprint(),
        controller: Controller::new(library),
        store,
        device: None,
        status: Status::default(),
        log: OpenOptions::new().create(true).append(true).open(log_path).ok(),
        runner: Runner::default(),
        dials_read: None,
        front_read: None,
        lock_read: None,
        locked: false,
        output_read: None,
        microphone_read: None,
        apps_read: None,
        stats_read: None,
        servers_asked: HashMap::new(),
        flyout: None,
        clock_read: None,
        playing_read: None,
        orbital_read: None,
        tapo_read: None,
        tapo_asked: None,
        claude_read: None,
        claude_folder: options.data_dir.join("claude"),
        claude_seen: None,
        orbital_asked: None,
        level_log: None,
        backed_up: HashMap::new(),
        place: String::new(),
        start: Instant::now(),
        sink,
    };

    engine.log(tf!("«OpenDocky {}» avviato\tdati in {}", "«OpenDocky {}» started\tdata in {}", env!("CARGO_PKG_VERSION"), options.data_dir.display()));
    if seeded {
        engine.log(tr("Primo avvio: ho creato i profili di esempio.", "First start: I created the example profiles."));
    }
    engine.renderer.set_time(local_time());
    engine.send_screen();
    if !options.use_device {
        engine.set_status(false, tr("Prova senza dispositivo", "Trial without device"));
    }

    let mut tried: Option<Instant> = None;
    let mut alive = Instant::now();
    let mut checked = Instant::now();
    let mut conflict_checked = Instant::now();

    while !stop.load(Ordering::Relaxed) {
        if engine.device.is_none() {
            if options.use_device && tried.is_none_or(|t| t.elapsed() >= RETRY) {
                tried = Some(Instant::now());
                engine.connect(&options.own_exe).await;
                alive = Instant::now();
                conflict_checked = Instant::now();
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        } else {
            let read = match &engine.device {
                Some(device) => device.read(Duration::from_millis(40)).await,
                None => Ok(None),
            };
            match read {
                Ok(Some(input)) => {
                    (engine.sink)(Event::Input(input.into()));
                    let outs = engine.controller.input(input, engine.now());
                    engine.apply(outs).await;
                }
                Ok(None) => {}
                Err(e) => engine.lost(e),
            }
            if alive.elapsed() >= KEEP_ALIVE {
                alive = Instant::now();
                if let Some(device) = &engine.device {
                    if let Err(e) = device.keep_alive().await {
                        engine.lost(e);
                    }
                }
            }
        }

        // un altro programma può aprirsi a dispositivo già collegato
        if engine.device.is_some() && conflict_checked.elapsed() >= CONFLICT_CHECK {
            conflict_checked = Instant::now();
            if let Some(name) = other_software(&options.own_exe) {
                // lascio il dispositivo all'altro programma, senza mandargli altro
                engine.device = None;
                engine.set_status(false, tf!("Si è aperto {name}: mi fermo finché non lo chiudi.", "{name} was opened: I stop until you close it."));
            }
        }

        let waiting: Vec<Command> = commands.try_iter().collect();
        if !waiting.is_empty() {
            // prima i file cambiati a mano, per non sovrascriverli
            engine.reload_if_changed().await;
            let language = opendocky_core::lang::code();
            // più comandi in coda (es. il selettore colore): si salva e si ridisegna una volta sola
            let mut outs = Vec::new();
            for command in waiting {
                for out in engine.controller.command(command, engine.now()) {
                    // due richieste uguali di eseguire restano due
                    if !matches!(out, Out::Run(_) | Out::RunElsewhere(_) | Out::Flow { .. } | Out::Audio(_)) {
                        outs.retain(|o| *o != out);
                    }
                    outs.push(out);
                }
            }
            engine.apply(outs).await;
            if opendocky_core::lang::code() != language {
                engine.translate_status(options.use_device);
            }
        }

        // il mixer di Windows costa qualche millisecondo ogni volta, e i livelli si vedono solo nella finestra
        if !visible.load(Ordering::Relaxed) {
            engine.dials_read = None;
        } else if engine.dials_read.is_none_or(|at| at.elapsed() >= DIALS_EVERY) {
            engine.dials_read = Some(Instant::now());
            let (known, ask) = engine.controller.dials();
            engine.runner.dials(known, ask);
        }

        if engine.lock_read.is_none_or(|at| at.elapsed() >= LOCK_EVERY) {
            engine.lock_read = Some(Instant::now());
            let locked = session_locked();
            if locked != engine.locked {
                engine.locked = locked;
                let outs = engine.controller.locked(locked);
                engine.apply(outs).await;
            }
        }

        if engine.front_read.is_none_or(|at| at.elapsed() >= FRONT_EVERY) {
            engine.front_read = Some(Instant::now());
            let candidates = engine.controller.auto_profiles();
            if !candidates.is_empty() {
                engine.runner.front(candidates);
            }
        }

        if engine.clock_read.is_none_or(|at| at.elapsed() >= CLOCK_EVERY) {
            engine.clock_read = Some(Instant::now());
            // al cambio del minuto si ridisegna solo se un orologio è in vista
            if engine.renderer.set_time(local_time()) {
                let shown = engine.controller.nav.keys(&engine.controller.library);
                let on_a_key = !engine.controller.dark && shown.iter().any(|key| key.is_some_and(|k| k.action == Action::Clock));
                if on_a_key || engine.controller.clock_saver() {
                    engine.redraw().await;
                }
            }
        }

        if engine.output_read.is_none_or(|at| at.elapsed() >= OUTPUT_EVERY) {
            engine.output_read = Some(Instant::now());
            let shown = engine.controller.nav.keys(&engine.controller.library);
            if shown.iter().any(|key| key.is_some_and(|k| matches!(k.action, Action::SwitchAudioOutput { .. }))) {
                engine.runner.output();
            }
        }

        // le app si guardano solo se un tasto ne mostra il puntino
        if engine.apps_read.is_none_or(|at| at.elapsed() >= APPS_EVERY) && !engine.controller.dark {
            engine.apps_read = Some(Instant::now());
            let wanted = engine.controller.apps_wanted();
            if !wanted.is_empty() {
                engine.runner.apps(wanted);
            }
        }

        // gli indirizzi dei tasti di stato in vista, ognuno ogni 30 secondi; la pagina cambiata non
        // fa richieste in più a chi è stato controllato da poco
        if !engine.controller.dark {
            let every = Duration::from_millis(opendocky_core::web::CHECK_EVERY_MS);
            for (url, auth) in engine.controller.servers_wanted() {
                if engine.servers_asked.get(&url).is_none_or(|at| at.elapsed() >= every) {
                    engine.servers_asked.insert(url.clone(), Instant::now());
                    engine.runner.check(url, auth);
                }
            }
        }
        // l'esito di una richiesta si toglie dal tasto dopo due secondi
        if engine.renderer.expire_flashes() && !engine.controller.dark {
            engine.redraw_live().await;
        }

        // lo stato del computer si legge solo se un tasto lo mostra
        if engine.stats_read.is_none_or(|at| at.elapsed() >= STATS_EVERY) && !engine.controller.dark {
            engine.stats_read = Some(Instant::now());
            if engine.controller.shows_pc_status() {
                engine.runner.stats();
            }
        }

        if engine.microphone_read.is_none_or(|at| at.elapsed() >= MICROPHONE_EVERY) {
            engine.microphone_read = Some(Instant::now());
            let shown = engine.controller.nav.keys(&engine.controller.library);
            if shown.iter().any(|key| key.is_some_and(|k| k.action == Action::Microphone)) {
                engine.runner.microphone();
            }
        }

        // si chiede a Windows solo se un tasto lo mostra
        if engine.playing_read.is_none_or(|at| at.elapsed() >= PLAYING_EVERY) && !engine.controller.dark {
            engine.playing_read = Some(Instant::now());
            let shown = engine.controller.nav.keys(&engine.controller.library);
            if shown.iter().any(|key| key.is_some_and(|k| matches!(k.action, Action::NowPlaying { .. }))) {
                engine.runner.now_playing();
            }
            if engine.controller.shows_spotify() {
                engine.runner.spotify();
            }
        }

        // Orbital si interroga solo se un suo tasto è in vista, e di rado: i suoi dati cambiano piano
        if engine.orbital_read.is_none_or(|at| at.elapsed() >= ORBITAL_LOOK) && !engine.controller.dark {
            engine.orbital_read = Some(Instant::now());
            engine.ask_orbital().await;
        }

        // le prese si leggono solo se un loro tasto è in vista
        if engine.tapo_read.is_none_or(|at| at.elapsed() >= TAPO_LOOK) && !engine.controller.dark {
            engine.tapo_read = Some(Instant::now());
            engine.ask_tapo().await;
        }

        if engine.claude_read.is_none_or(|at| at.elapsed() >= CLAUDE_EVERY) && !engine.controller.dark {
            engine.claude_read = Some(Instant::now());
            engine.read_claude().await;
        }

        let reports: Vec<Report> = engine.runner.reports().collect();
        for report in reports {
            match report {
                Report::Failed(error) => engine.log(tf!("Non riuscito: {error}", "Could not run it: {error}")),
                Report::Orbital(status) => {
                    let problem = match &status {
                        Err(Problem::KeyRefused) => Some(tr("Orbital ha rifiutato la chiave", "Orbital refused the key").to_string()),
                        Err(Problem::Unreachable(why)) => Some(tf!("Orbital non risponde: {why}", "Orbital does not answer: {why}")),
                        _ => None,
                    };
                    if engine.renderer.set_orbital(Some(status)) {
                        // una volta per cambiamento, non a ogni giro
                        if let Some(problem) = problem {
                            engine.log(problem);
                        }
                        if !engine.controller.dark {
                            engine.redraw().await;
                        }
                    }
                }
                Report::Tapo(plug, reading) => {
                    // una volta per cambiamento, non a ogni giro
                    let problem = reading.as_ref().err().map(tapo_problem);
                    if engine.renderer.set_tapo(&plug, reading) {
                        if let Some(problem) = problem {
                            engine.log(format!("Tapo: {problem}"));
                        }
                        if !engine.controller.dark {
                            engine.redraw().await;
                        }
                    }
                }
                Report::TapoSwitched(name, result) => match result {
                    Ok(true) => engine.log(tf!("«{name}» accesa", "«{name}» turned on")),
                    Ok(false) => engine.log(tf!("«{name}» spenta", "«{name}» turned off")),
                    Err(problem) => engine.log(tf!("«{name}» non comandata: {}", "«{name}» not switched: {}", tapo_problem(&problem))),
                },
                Report::TapoMoved(plug, ip) => {
                    let outs = engine.controller.tapo_moved(&plug, &ip);
                    engine.apply(outs).await;
                }
                Report::Spotify(state) => {
                    if engine.renderer.set_spotify(state) && !engine.controller.dark {
                        engine.redraw().await;
                    }
                }
                Report::NowPlaying(found) => {
                    if engine.renderer.set_now_playing(found) && !engine.controller.dark {
                        engine.redraw().await;
                    }
                }
                Report::Dials(levels) => (engine.sink)(Event::Dials { levels }),
                Report::Output(output) => {
                    if engine.renderer.set_output(output) {
                        engine.redraw().await;
                    }
                }
                Report::Web { url, flash, reply } => {
                    if flash {
                        engine.log(tf!("Richiesta a {}: {}", "Request to {}: {}", opendocky_core::web::host(&url), reply.describe()));
                        engine.renderer.set_flash(&url, reply);
                        if !engine.controller.dark {
                            engine.redraw_live().await;
                        }
                    } else if engine.renderer.set_server(&url, reply) && !engine.controller.dark {
                        engine.redraw_live().await;
                    }
                }
                Report::Stats(stats) => {
                    if engine.renderer.set_stats(stats) && !engine.controller.dark {
                        engine.redraw_live().await;
                    }
                }
                Report::Apps(open) => {
                    if engine.renderer.set_open_apps(open) && !engine.controller.dark {
                        engine.redraw().await;
                    }
                }
                Report::Microphone { muted, toggled } => {
                    if toggled {
                        engine.log(tf!("«Microfono» {}", "«Microphone» {}", if muted == Some(true) { tr("muto", "muted") } else { tr("attivo", "on") }));
                    }
                    if engine.renderer.set_microphone(muted) {
                        engine.redraw().await;
                    }
                }
                Report::Front(matched, shown) => {
                    let mut outs = engine.controller.foreground(matched);
                    if let Some(shown) = shown {
                        outs.extend(engine.controller.on_screen(&shown));
                    }
                    engine.apply(outs).await;
                }
                Report::Step(action) => {
                    let outs = engine.controller.step(action);
                    engine.apply(outs).await;
                }
                Report::Level(level) => {
                    let value = match (level.missing, level.muted) {
                        (true, _) => tr("non sta usando l'audio", "is not using audio").into(),
                        (false, true) => tr("muto", "muted").into(),
                        (false, false) => tf!("al {}%", "at {}%", level.percent),
                    };
                    let line = format!("«{}» {value}", level.name);
                    // cambiata l'app o il volume: quello di prima si scrive subito
                    if let Some((_, previous, _)) = engine.level_log.take().filter(|(name, ..)| *name != level.name) {
                        engine.log(previous);
                    }
                    engine.level_log = Some((level.name.clone(), line, Instant::now()));
                    if level.popup {
                        engine.popup(&level);
                    }
                    (engine.sink)(Event::Level(level));
                }
            }
        }

        if engine.level_log.as_ref().is_some_and(|(.., at)| at.elapsed() >= LOG_SETTLE) {
            if let Some((_, line, _)) = engine.level_log.take() {
                engine.log(line);
            }
        }

        let outs = engine.controller.tick(engine.now());
        engine.apply(outs).await;

        if checked.elapsed() >= RELOAD_CHECK {
            checked = Instant::now();
            engine.reload_if_changed().await;
        }
    }

    if let Some(device) = &engine.device {
        device.shutdown().await;
    }
    engine.log(tr("Chiusura.", "Closing."));
    Ok(())
}
