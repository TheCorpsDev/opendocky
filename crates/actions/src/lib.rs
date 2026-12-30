//! L'esecuzione delle azioni che agiscono sul computer: app e file, siti, scorciatoie e tasti
//! multimediali. Girano su un thread a parte, così un avvio lento non ferma il dispositivo.

use opendocky_core::lang::tr;
use opendocky_core::tf;
use std::{
    collections::VecDeque,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::Duration,
};

use opendocky_core::spotify;
use opendocky_core::{
    controller::{Audio, AudioChange, Level},
    model::{Action, AppRef},
};

#[cfg(any(windows, test))]
mod base64;
pub mod keys;
#[cfg(any(windows, test))]
mod matching;

/// Apre una pagina web che sceglie il programma, non un tasto.
pub fn open_page(url: &str) -> Result<(), String> {
    system::open(url)
}

#[cfg(windows)]
mod audio;
#[cfg(windows)]
pub use audio::{master, sessions, set_master};
#[cfg(windows)]
mod processes;
#[cfg(windows)]
pub use processes::running_programs;
#[cfg(not(windows))]
pub fn running_programs() -> Vec<String> {
    Vec::new()
}
#[cfg(windows)]
mod window;
#[cfg(windows)]
mod secret;
#[cfg(windows)]
mod output;
#[cfg(windows)]
mod popup;
#[cfg(windows)]
pub use output::{Output, current as current_output, outputs, set_default as set_output, switch_to_next as next_output};
#[cfg(not(windows))]
pub fn current_output() -> Option<(String, String)> {
    None
}
#[cfg(not(windows))]
pub fn next_output(_outputs: &[String]) -> Result<String, String> {
    Err("si può solo su Windows".into())
}
#[cfg(windows)]
mod notice;
#[cfg(windows)]
pub use notice::show as notify;
#[cfg(windows)]
mod package;
#[cfg(windows)]
pub use package::{from_store, set_store_startup, started_with_windows, store_data_dir, store_startup};
#[cfg(not(windows))]
pub fn from_store() -> bool {
    false
}
#[cfg(not(windows))]
pub fn store_data_dir() -> Option<std::path::PathBuf> {
    None
}
#[cfg(windows)]
mod webview;
#[cfg(windows)]
pub use webview::ensure_webview;
#[cfg(not(windows))]
pub fn ensure_webview(_present: impl Fn() -> bool) -> bool {
    true
}
#[cfg(windows)]
mod sound;
#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
pub use sound::playing as sounds_playing;
#[cfg(windows)]
pub use secret::seal as seal_secret;
#[cfg(not(windows))]
pub fn seal_secret(_plain: &str) -> Result<String, String> {
    Err("si può solo su Windows".into())
}
/// Rilegge una password salvata, solo per rimetterla in un file protetto.
pub fn unseal_secret(secret: &str) -> Result<String, String> {
    system::unseal(secret)
}

/// La password salvata si rilegge qui (stesso PC e utente)? Il testo non esce da questa funzione.
pub fn secret_readable(secret: &str) -> bool {
    system::unseal(secret).is_ok()
}
#[cfg(windows)]
pub use window::find as window_of;
#[cfg(windows)]
mod orbital;
#[cfg(windows)]
pub use orbital::check as orbital_check;
#[cfg(not(windows))]
mod orbital {
    use std::sync::mpsc::{Sender, channel};

    use opendocky_core::orbital::Count;

    #[allow(dead_code)]
    pub struct Request {
        pub url: String,
        pub key: String,
        pub wanted: Vec<Count>,
    }

    pub fn spawn(_report: Sender<super::Report>) -> Sender<Request> {
        channel().0
    }
}
#[cfg(not(windows))]
pub fn orbital_check(_url: &str, _key: &str) -> Result<(), String> {
    Err("si può solo su Windows".into())
}
#[cfg(windows)]
mod web;
#[cfg(not(windows))]
mod web {
    use std::sync::mpsc::{Sender, channel};

    use opendocky_core::web::Method;

    #[allow(dead_code)]
    pub struct Request {
        pub url: String,
        pub method: Method,
        pub body: String,
        pub auth: String,
        pub flash: bool,
    }

    pub fn spawn(_report: Sender<super::Report>) -> Sender<Request> {
        channel().0
    }

    pub fn send_blocking(_method: Method, _url: String, _body: String, _auth: String) -> opendocky_core::web::Reply {
        opendocky_core::web::Reply::failed("si può solo su Windows")
    }
}
#[cfg(windows)]
mod plugs;
#[cfg(windows)]
pub use plugs::{explain as tapo_problem, search as tapo_search};
#[cfg(not(windows))]
mod plugs {
    use std::sync::mpsc::{Sender, channel};

    use opendocky_core::tapo::{Plug, TapoOp};

    #[allow(dead_code)]
    pub struct Account {
        pub email: String,
        pub secret: String,
    }

    #[allow(dead_code)]
    pub enum Request {
        Read { account: Account, plugs: Vec<(Plug, bool)> },
        Set { account: Account, plug: Plug, op: TapoOp },
    }

    pub fn spawn(_report: Sender<super::Report>) -> Sender<Request> {
        channel().0
    }
}
#[cfg(not(windows))]
pub fn tapo_problem(_problem: &opendocky_core::tapo::Problem) -> String {
    "si può solo su Windows".into()
}
#[cfg(not(windows))]
pub fn tapo_search(_email: &str, _secret: &str, _known: &[opendocky_core::tapo::Plug]) -> Result<Vec<opendocky_core::tapo::Plug>, String> {
    Err("si può solo su Windows".into())
}

#[cfg(windows)]
mod media;
#[cfg(windows)]
mod spotify_button;

#[cfg(windows)]
mod spotify_web;
#[cfg(windows)]
pub use spotify_web::cover as spotify_cover;
#[cfg(not(windows))]
pub fn spotify_cover(_link: &str) -> Result<(String, Option<Vec<u8>>), String> {
    Err("si può solo su Windows".into())
}

/// Un thread che fa una richiesta e finisce porterebbe via con sé quello che Windows ha preparato (e
/// che il programma tiene da parte): la volta dopo si chiuderebbe di colpo.
#[cfg(windows)]
fn keep_com() {
    static KEEP: std::sync::Once = std::sync::Once::new();
    KEEP.call_once(|| {
        let _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() };
    });
}
#[cfg(not(windows))]
mod media {
    use std::sync::mpsc::{Sender, channel};

    #[allow(dead_code)]
    pub enum Request {
        Read,
        PlayPause,
        Spotify,
        Command(opendocky_core::spotify::Op),
    }

    /// Fuori da Windows non c'è niente da leggere: le richieste si perdono.
    pub fn spawn(_report: Sender<super::Report>) -> Sender<Request> {
        channel().0
    }
}
#[cfg(windows)]
mod session;
#[cfg(windows)]
pub use session::{session_locked, set_startup_command, startup_command};
#[cfg(not(windows))]
pub fn session_locked() -> bool {
    false
}
#[cfg(not(windows))]
pub fn startup_command(_key: &str) -> Option<String> {
    None
}
#[cfg(not(windows))]
pub fn set_startup_command(_key: &str, _command: Option<&str>) -> Result<(), String> {
    Err("si può solo su Windows".into())
}
/// La lingua di Windows è l'italiano? La segue chi non ne ha scelta una.
#[cfg(windows)]
pub fn system_is_italian() -> bool {
    // la parte bassa del codice è la lingua: 0x10 è l'italiano, di qualunque paese
    (unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff) == 0x10
}
#[cfg(not(windows))]
pub fn system_is_italian() -> bool {
    true
}

/// È Windows 10? La build 22000 è la prima di Windows 11.
#[cfg(windows)]
fn windows_10() -> bool {
    windows_version::OsVersion::current().build < 22000
}
#[cfg(not(windows))]
fn windows_10() -> bool {
    false
}

#[cfg(windows)]
mod windows_impl;
#[cfg(windows)]
pub use windows_impl::typing_plan;
#[cfg(windows)]
use windows_impl as system;

#[cfg(not(windows))]
mod system {
    pub fn spotify_playlists() -> Result<(), String> {
        Err("si può solo su Windows".into())
    }

    pub fn spotify_like() -> Result<(), String> {
        Err("si può solo su Windows".into())
    }

    use crate::keys::Stroke;
    use opendocky_core::{
        controller::{Audio, Level},
        model::AppRef,
    };

    pub fn open(_target: &str) -> Result<(), String> {
        Err("si può solo su Windows".into())
    }
    pub fn open_window(_url: &str) -> Result<(), String> {
        Err("si può solo su Windows".into())
    }
    pub fn open_app(_target: &str) -> Result<(), String> {
        Err("si può solo su Windows".into())
    }
    pub fn press(_strokes: &[Stroke]) -> Result<(), String> {
        Err("si può solo su Windows".into())
    }
    pub fn type_text(_text: &str, _enter: bool) -> Result<(), String> {
        Err("si può solo su Windows".into())
    }
    pub fn paste_text(_text: &str, _enter: bool) -> Result<(), String> {
        Err("si può solo su Windows".into())
    }
    pub fn mouse(_op: opendocky_core::model::MouseOp, _amount: i32, _x: i32, _y: i32) -> Result<(), String> {
        Err("si può solo su Windows".into())
    }
    pub fn unseal(_secret: &str) -> Result<String, String> {
        Err("si può solo su Windows".into())
    }
    pub fn play_sound(_file: &str, _volume: u8, _output: &str, _repeat: bool, _stop_again: bool) -> Result<(), String> {
        Err("si può solo su Windows".into())
    }
    pub fn stop_sounds() {}
    pub fn front(_candidates: &[(String, opendocky_core::model::AppRef)]) -> (Option<Option<String>>, Option<Vec<String>>) {
        (None, None)
    }
    pub fn window(_op: opendocky_core::model::WindowOp, _target: &str, _name: &str) -> Result<(), String> {
        Err("si può solo su Windows".into())
    }
    pub fn prepare() {}
    pub fn microphone_muted() -> Option<bool> {
        None
    }
    pub fn apps_open(_targets: &[String]) -> Vec<String> {
        Vec::new()
    }
    pub fn pc_stats() -> Option<opendocky_core::pcstats::Stats> {
        None
    }
    pub fn toggle_microphone() -> Result<bool, String> {
        Err("si può solo su Windows".into())
    }
    pub fn local_time() -> Option<opendocky_core::render::Moment> {
        None
    }
    pub fn step_aside() {}
    pub fn audio(_request: &Audio) -> Result<Option<Level>, String> {
        Err("si può solo su Windows".into())
    }
    pub fn peek(_ask: &[(usize, Option<Vec<AppRef>>)]) -> Vec<Level> {
        Vec::new()
    }
}

/// Mostra il popup del volume. `over_games`: anche con un'app a schermo intero; `raised`: in vista
/// c'è il riquadro di Windows, che sta sempre davanti: ci si mette sopra.
#[cfg(windows)]
pub fn show_popup(renderer: &opendocky_core::render::Renderer, content: &opendocky_core::popup::Popup, over_games: bool, raised: bool) {
    if !over_games && popup::full_screen() {
        return;
    }
    if let Some(image) = renderer.popup(content, popup::theme(), popup::scale()) {
        popup::show(image, raised);
    }
}

#[cfg(not(windows))]
pub fn show_popup(_renderer: &opendocky_core::render::Renderer, _content: &opendocky_core::popup::Popup, _over_games: bool, _raised: bool) {}

/// Se il microfono è silenziato, solo lettura.
pub fn microphone_muted() -> Option<bool> {
    system::microphone_muted()
}

/// Che ore sono sul computer, per i tasti con l'orologio.
pub fn local_time() -> Option<opendocky_core::render::Moment> {
    system::local_time()
}

/// Le azioni che vanno al filo dei contenuti multimediali: in quello delle azioni le attese di
/// Windows non tornano mai.
fn media_request(action: &Action) -> Option<media::Request> {
    match action {
        Action::NowPlaying { .. } => Some(media::Request::PlayPause),
        Action::Spotify { op, .. } if op.in_background() => Some(media::Request::Command(*op)),
        _ => None,
    }
}

/// Esegue subito un'azione. Le altre (navigazione, audio, testo) non passano di qui.
pub fn execute(action: &Action) -> Result<(), String> {
    match action {
        Action::OpenApp { path, .. } if path.trim().is_empty() => Err(tr("non è stata scelta nessuna app", "no app has been chosen").into()),
        Action::OpenApp { path, .. } => system::open_app(path.trim()),
        Action::OpenUrl { url, new_window: false } => system::open(&web_address(url)?),
        Action::OpenUrl { url, new_window: true } => system::open_window(&web_address(url)?),
        Action::Window { path, front: false, .. } if path.trim().is_empty() => {
            Err(tr("non è stato scelto su quale finestra agire", "no window has been chosen to act on").into())
        }
        Action::Window { op, path, name, .. } => system::window(*op, path.trim(), name.trim()),
        Action::Hotkey { keys } => system::press(&keys::parse(keys)?),
        Action::SwitchAudioOutput { outputs, .. } => next_output(outputs).map(drop),
        // di un interruttore il controller manda l'azione di turno; i flussi passano da `Runner::flow`
        Action::Toggle { .. } | Action::Flow { .. } => Ok(()),
        Action::Wait { ms } => {
            thread::sleep(Duration::from_millis(u64::from(*ms)));
            Ok(())
        }
        // la pagina «Mixer volume» delle Impostazioni
        Action::OpenMixer => system::open("ms-settings:apps-volume"),
        Action::OpenTaskManager => system::open_app("taskmgr.exe"),
        Action::PcStatus { .. } => system::open_app("taskmgr.exe"),
        Action::Spotify { op: spotify::Op::Like, .. } => system::spotify_like(),
        Action::Spotify { op: spotify::Op::Playlists, .. } => system::spotify_playlists(),
        Action::Spotify { op: spotify::Op::Open, link } => {
            system::open(&spotify::uri(link).ok_or(tr("questo non è il link di una playlist, un album o un artista di Spotify", "this is not the link of a Spotify playlist, album or artist"))?)
        }
        Action::Microphone => system::toggle_microphone().map(drop),
        Action::WebRequest { url, .. } if opendocky_core::web::blank(url) => Err(tr("non è stato scritto nessun indirizzo", "no address has been written").into()),
        Action::WebRequest { method, url, body, auth } => {
            let reply = web::send_blocking(*method, url.clone(), body.clone(), auth.clone());
            if reply.up() { Ok(()) } else { Err(reply.describe()) }
        }
        Action::OpenSettings { page } => system::open(page.uri(windows_10())),
        Action::PlaySound { file, volume, output, repeat, stop_again } => system::play_sound(file, *volume, output, *repeat, *stop_again),
        Action::StopSounds => {
            system::stop_sounds();
            Ok(())
        }
        Action::Mouse { op, amount, x, y } => system::mouse(*op, *amount, *x, *y),
        Action::Text { text, enter, .. } if text.is_empty() => {
            if *enter { system::press(&keys::parse(&["Enter".to_string()])?) } else { Err(tr("il testo è vuoto", "the text is empty").into()) }
        }
        Action::Text { text, enter, paste: true } => system::paste_text(text, *enter),
        Action::Text { text, enter, .. } => system::type_text(text, *enter),
        Action::Password { secret, .. } if secret.is_empty() => Err(tr("non è stata impostata nessuna password", "no password has been set").into()),
        Action::Password { secret, enter } => system::type_text(&system::unseal(secret)?, *enter),
        Action::Media { key } => system::press(&[keys::media(key)?]),
        other => Err(tf!("azione non eseguibile qui: {other:?}", "action that cannot run here: {other:?}")),
    }
}

/// Un indirizzo senza `https://` resta un sito, non diventa il nome di un programma.
fn web_address(url: &str) -> Result<String, String> {
    let url = url.trim();
    if url.is_empty() || url == "https://" || url == "http://" {
        return Err(tr("manca l'indirizzo del sito", "the website address is missing").into());
    }
    if url.contains("://") || url.starts_with("mailto:") {
        Ok(url.into())
    } else {
        Ok(format!("https://{url}"))
    }
}

/// Con che parametri si chiede al browser `program` una finestra nuova su `url`; `None` se non è un
/// browser di cui lo si sa. Solo per i siti: il resto (posta, altri programmi) si apre come sempre.
#[cfg_attr(not(windows), allow(dead_code))]
fn window_arguments(program: &str, url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return None;
    }
    let name = program.rsplit(['\\', '/']).next().unwrap_or(program).to_ascii_lowercase();
    let flag = match name.as_str() {
        "chrome.exe" | "msedge.exe" | "brave.exe" | "vivaldi.exe" | "opera.exe" | "chromium.exe" => "--new-window",
        "firefox.exe" | "librewolf.exe" | "waterfox.exe" | "zen.exe" => "-new-window",
        _ => return None,
    };
    // l'indirizzo resta un solo parametro: niente virgolette o spazi che lo spezzino
    let safe: String = url
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '"' => "%22".into(),
            ' ' => "%20".into(),
            '\\' => "%5C".into(),
            c => c.to_string(),
        })
        .collect();
    Some(format!("{flag} \"{safe}\""))
}

enum Job {
    Action(Action),
    /// Prima lascia il posto al programma usato per ultimo.
    Elsewhere(Action),
    Audio(Audio),
    /// Leggere i livelli, senza cambiare niente.
    Dials(Vec<Level>, Vec<(usize, Option<Vec<AppRef>>)>),
    /// Quale app è in primo piano, tra quelle che attivano un profilo.
    Front(Vec<(String, AppRef)>),
    /// Quale uscita audio è in uso.
    Output,
    /// Il microfono è silenziato?
    Microphone,
    /// Quali di queste app (come sono salvate nei tasti) sono aperte.
    Apps(Vec<String>),
    /// Com'è il computer.
    Stats,
}

/// Quello che il motore deve sapere a lavoro fatto.
#[derive(Debug)]
pub enum Report {
    Failed(String),
    Level(Level),
    /// A che punto sono le manopole.
    Dials(Vec<Level>),
    /// L'app in primo piano, come la vuole `Controller::foreground`.
    Front(Option<Option<String>>, Option<Vec<String>>),
    /// L'uscita audio in uso (id e icona).
    Output(Option<(String, String)>),
    /// Le app aperte tra quelle chieste.
    Apps(Vec<String>),
    /// La risposta di un indirizzo; `flash`: viene da un tasto «Richiesta web».
    Web { url: String, flash: bool, reply: opendocky_core::web::Reply },
    /// Com'è il computer (processore, memoria, disco, rete).
    Stats(Option<opendocky_core::pcstats::Stats>),
    /// Il microfono è muto; `toggled`: lo si è appena cambiato.
    Microphone { muted: Option<bool>, toggled: bool },
    /// Un passaggio di un flusso che deve fare il motore (pagine, profili, luminosità).
    Step(Action),
    NowPlaying(Option<opendocky_core::render::NowPlaying>),
    Orbital(opendocky_core::orbital::Status),
    Spotify(Option<opendocky_core::spotify::State>),
    /// Com'è una presa Tapo (per MAC).
    Tapo(String, opendocky_core::tapo::Reading),
    /// Il comando di un tasto a una presa: il suo nome, e se ora è accesa.
    TapoSwitched(String, Result<bool, opendocky_core::tapo::Problem>),
    /// Una presa ritrovata a un altro indirizzo.
    TapoMoved(String, String),
}

/// Mette in coda le richieste e le esegue una alla volta, nell'ordine.
pub struct Runner {
    queue: Sender<Job>,
    media: Sender<media::Request>,
    orbital: Sender<orbital::Request>,
    plugs: Sender<plugs::Request>,
    web: Sender<web::Request>,
    reports: Receiver<Report>,
    report: Sender<Report>,
}

/// Richieste arrivate mentre si lavorava: scatti di seguito sulla stessa manopola si sommano e di
/// più valori esatti conta l'ultimo, così il volume non insegue la mano in ritardo.
fn merge(jobs: &mut VecDeque<Job>, next: Job) {
    use AudioChange::{By, To};

    if let (Some(Job::Audio(last)), Job::Audio(new)) = (jobs.back_mut(), &next)
        && last.knob == new.knob
        && last.apps == new.apps
    {
        // chi ha chiesto il popup lo vuole anche se le richieste si sommano
        let popup = last.popup || new.popup;
        match (last.points(), new.points(), new.change) {
            (Some(a), Some(b), _) if (a > 0) == (b > 0) => {
                (last.change, last.popup) = (By(a.saturating_add(b)), popup);
                return;
            }
            (None, None, To(value)) if matches!(last.change, To(_)) => {
                (last.change, last.popup) = (To(value), popup);
                return;
            }
            _ => {}
        }
    }
    jobs.push_back(next);
}

impl Default for Runner {
    fn default() -> Self {
        let (queue, waiting) = channel::<Job>();
        let (report, reports) = channel();
        let to_flows = report.clone();
        let media = media::spawn(report.clone());
        let orbital = orbital::spawn(report.clone());
        let plugs = plugs::spawn(report.clone());
        let web = web::spawn(report.clone());
        thread::spawn(move || {
            let mut jobs = VecDeque::new();
            loop {
                if jobs.is_empty() {
                    let Ok(job) = waiting.recv() else { break };
                    jobs.push_back(job);
                }
                while let Ok(job) = waiting.try_recv() {
                    merge(&mut jobs, job);
                }
                let Some(job) = jobs.pop_front() else { continue };
                let result = match job {
                    Job::Action(Action::Microphone) => {
                        system::toggle_microphone().map(|muted| Some(Report::Microphone { muted: Some(muted), toggled: true }))
                    }
                    Job::Microphone => Ok(Some(Report::Microphone { muted: system::microphone_muted(), toggled: false })),
                    Job::Stats => Ok(Some(Report::Stats(system::pc_stats()))),
                    Job::Apps(targets) => Ok(Some(Report::Apps(system::apps_open(&targets)))),
                    // cambiata l'uscita, il tasto deve mostrarlo subito
                    Job::Action(action) => execute(&action).map(|()| {
                        matches!(action, Action::SwitchAudioOutput { .. }).then(|| Report::Output(current_output()))
                    }),
                    Job::Elsewhere(action) => {
                        system::step_aside();
                        execute(&action).map(|()| None)
                    }
                    Job::Audio(request) => system::audio(&request).map(|level| level.map(Report::Level)),
                    Job::Front(candidates) => {
                        let (front, shown) = system::front(&candidates);
                        Ok(Some(Report::Front(front, shown)))
                    }
                    Job::Output => Ok(Some(Report::Output(current_output()))),
                    Job::Dials(mut levels, ask) => {
                        levels.extend(system::peek(&ask));
                        Ok(Some(Report::Dials(levels)))
                    }
                };
                match result {
                    Ok(Some(done)) => drop(report.send(done)),
                    Ok(None) => {}
                    Err(e) => drop(report.send(Report::Failed(e))),
                }
            }
        });
        Self { queue, media, orbital, plugs, web, reports, report: to_flows }
    }
}

impl Runner {
    pub fn run(&self, action: Action) {
        if let Action::WebRequest { method, url, body, auth } = &action {
            if opendocky_core::web::blank(url) {
                return;
            }
            let _ = self.web.send(web::Request { url: url.clone(), method: *method, body: body.clone(), auth: auth.clone(), flash: true });
            return;
        }
        if let Some(request) = media_request(&action) {
            let _ = self.media.send(request);
            return;
        }
        let _ = self.queue.send(Job::Action(action));
    }

    /// Prima lascia il posto al programma usato per ultimo, se davanti c'è il nostro.
    pub fn run_elsewhere(&self, action: Action) {
        let _ = self.queue.send(Job::Elsewhere(action));
    }

    /// I passaggi di un flusso, in un filo a parte: durante le attese il resto continua a rispondere.
    pub fn flow(&self, steps: Vec<Action>) {
        let report = self.report.clone();
        let media = self.media.clone();
        thread::spawn(move || {
            system::prepare();
            for step in steps {
                if let Some(request) = media_request(&step) {
                    let _ = media.send(request);
                    thread::sleep(Duration::from_millis(80));
                    continue;
                }
                match step {
                    Action::None => continue,
                    Action::PageNext
                    | Action::PagePrevious
                    | Action::PageGoto { .. }
                    | Action::Back
                    | Action::SwitchProfile { .. }
                    | Action::Brightness { .. }
                    | Action::ScreenOff
                    // audio e suoni vanno al filo di sempre: Windows lega un suono al filo che lo apre,
                    // qui si troncherebbe alla fine del flusso
                    | Action::Mute
                    | Action::PlaySound { .. }
                    | Action::StopSounds
                    | Action::SwitchAudioOutput { .. }
                    | Action::Microphone => drop(report.send(Report::Step(step))),
                    _ => {
                        if matches!(step, Action::Hotkey { .. } | Action::Text { .. } | Action::Password { .. }) {
                            system::step_aside();
                        }
                        if let Err(e) = execute(&step) {
                            // un passaggio fallito ferma il flusso: i successivi contavano su di lui
                            return drop(report.send(Report::Failed(e)));
                        }
                    }
                }
                // un respiro tra un passaggio e l'altro
                thread::sleep(Duration::from_millis(80));
            }
        });
    }

    pub fn audio(&self, request: Audio) {
        let _ = self.queue.send(Job::Audio(request));
    }

    /// Chiede a che livello sono le manopole: `known` si sa già, `ask` va letto da Windows.
    pub fn dials(&self, known: Vec<Level>, ask: Vec<(usize, Option<Vec<AppRef>>)>) {
        let _ = self.queue.send(Job::Dials(known, ask));
    }

    /// Chiede quale delle app che attivano un profilo è in primo piano.
    pub fn front(&self, candidates: Vec<(String, AppRef)>) {
        let _ = self.queue.send(Job::Front(candidates));
    }

    /// Chiede a Orbital i conteggi; `key` è la chiave cifrata.
    /// Legge le prese Tapo dei tasti in vista; `true` = anche il consumo.
    pub fn read_tapo(&self, email: String, secret: String, wanted: Vec<(opendocky_core::tapo::Plug, bool)>) {
        let _ = self.plugs.send(plugs::Request::Read { account: plugs::Account { email, secret }, plugs: wanted });
    }

    pub fn switch_tapo(&self, email: String, secret: String, plug: opendocky_core::tapo::Plug, op: opendocky_core::tapo::TapoOp) {
        let _ = self.plugs.send(plugs::Request::Set { account: plugs::Account { email, secret }, plug, op });
    }

    pub fn orbital(&self, url: String, key: String, wanted: Vec<opendocky_core::orbital::Count>) {
        let _ = self.orbital.send(orbital::Request { url, key, wanted });
    }

    /// Chiede a Spotify casuale e ripeti.
    pub fn spotify(&self) {
        let _ = self.media.send(media::Request::Spotify);
    }

    /// Chiede cosa si sta ascoltando.
    pub fn now_playing(&self) {
        let _ = self.media.send(media::Request::Read);
    }

    /// Chiede se il microfono è muto.
    pub fn microphone(&self) {
        let _ = self.queue.send(Job::Microphone);
    }

    /// Chiede a un indirizzo come sta (per un tasto di stato).
    pub fn check(&self, url: String, auth: String) {
        let _ = self.web.send(web::Request { url, method: opendocky_core::web::Method::Get, body: String::new(), auth, flash: false });
    }

    /// Chiede com'è il computer.
    pub fn stats(&self) {
        let _ = self.queue.send(Job::Stats);
    }

    /// Chiede quali di queste app sono aperte.
    pub fn apps(&self, targets: Vec<String>) {
        let _ = self.queue.send(Job::Apps(targets));
    }

    /// Chiede quale uscita audio è in uso.
    pub fn output(&self) {
        let _ = self.queue.send(Job::Output);
    }

    /// Cosa è successo dall'ultima volta.
    pub fn reports(&self) -> impl Iterator<Item = Report> + '_ {
        self.reports.try_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Il thread delle azioni, dopo una lettura dell'audio, è a «appartamento singolo»: lì le attese
    /// di Windows sui contenuti multimediali non tornano mai, e si fermava ogni altra azione.
    #[cfg(windows)]
    #[test]
    fn reading_the_media_never_stops_the_other_actions() {
        use std::time::{Duration, Instant};

        let runner = Runner::default();
        runner.microphone();
        runner.now_playing();
        runner.microphone();
        // anche lo stato di Spotify (sola lettura) passa dallo stesso filo
        runner.spotify();
        runner.microphone();
        let (mut microphone, mut media, mut spotify) = (0, 0, 0);
        let started = Instant::now();
        while (microphone < 3 || media < 1 || spotify < 1) && started.elapsed() < Duration::from_secs(10) {
            for report in runner.reports() {
                match report {
                    Report::Microphone { .. } => microphone += 1,
                    Report::NowPlaying(_) => media += 1,
                    Report::Spotify(_) => spotify += 1,
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!((microphone, media, spotify), (3, 1, 1));
    }

    /// Ogni prova del collegamento usa un thread suo: finito il primo, quello che Windows aveva
    /// preparato non deve sparire, altrimenti alla prova dopo il programma si chiude di colpo.
    #[cfg(windows)]
    #[test]
    fn checking_orbital_more_than_once_does_not_crash() {
        let key = seal_secret("chiave finta").expect("la cifratura di Windows");
        for _ in 0..3 {
            assert!(orbital_check("https://non-esiste.invalid", &key).is_err());
        }
    }

    #[test]
    fn completa_gli_indirizzi() {
        assert_eq!(web_address(" github.com/x "), Ok("https://github.com/x".into()));
        assert_eq!(web_address("http://a.it"), Ok("http://a.it".into()));
        assert_eq!(web_address("mailto:a@b.it"), Ok("mailto:a@b.it".into()));
        assert_eq!(web_address("calc.exe"), Ok("https://calc.exe".into()));
        assert!(web_address("https://").is_err());
        assert!(web_address("  ").is_err());
        let args = window_arguments(r"C:\Program Files\Chrome\chrome.exe", "https://a.it/x y?q=\"1\"");
        assert_eq!(args.as_deref(), Some("--new-window \"https://a.it/x%20y?q=%221%22\""));
        assert_eq!(window_arguments("firefox.exe", "http://a.it").as_deref(), Some("-new-window \"http://a.it\""));
        assert_eq!(window_arguments("firefox.exe", "mailto:a@b.it"), None);
        assert_eq!(window_arguments("chrome.exe", "--gpu-launcher=calc://"), None);
        assert_eq!(window_arguments("iexplore.exe", "https://a.it"), None);
    }

    #[test]
    fn senza_app_scelta_dice_perche() {
        let empty = Action::OpenApp { path: String::new(), name: String::new(), show_running: false };
        assert!(execute(&empty).unwrap_err().contains("nessuna app"));
    }

    #[test]
    fn le_richieste_in_attesa_si_riuniscono() {
        use AudioChange::{By, To, ToggleMute};

        let turn = |knob, change| Job::Audio(Audio { knob: Some(knob), apps: None, change, popup: false });
        let mut jobs = VecDeque::new();
        for job in [turn(0, By(2)), turn(0, By(4)), turn(0, By(-2)), turn(1, To(10)), turn(1, To(30)), turn(1, ToggleMute), turn(1, ToggleMute)] {
            merge(&mut jobs, job);
        }
        let left: Vec<AudioChange> = jobs.iter().filter_map(|j| match j { Job::Audio(a) => Some(a.change), _ => None }).collect();
        assert_eq!(left, [By(6), By(-2), To(30), ToggleMute, ToggleMute]);
    }
}
