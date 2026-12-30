//! Modello dei dati, così come viene salvato in JSON.
//!
//! Le cartelle appartengono al profilo, così duplicarlo o esportarlo porta con sé tutto.
//! Tasti tondi e manopole si definiscono sul profilo; pagine e cartelle possono sostituirne
//! alcuni (`overrides`), il resto si eredita.

use crate::lang::tr;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const SCHEMA: u32 = 1;
pub const LCD_KEYS: usize = 6;
pub const BUTTONS: usize = 3;
pub const KNOBS: usize = 3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema: u32,
    pub active_profile: String,
    /// I profili nell'ordine scelto (id); quelli che mancano vanno in fondo, in ordine alfabetico.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profile_order: Vec<String>,
    /// Il profilo di sistema: quello che si usa quando davanti non c'è un'app con un suo profilo.
    pub default_profile: String,
    /// Luminosità dei display, 0-100.
    pub brightness: u8,
    /// Lato in pixel delle immagini dei tasti.
    pub display_size: u32,
    /// Spegnere i display quando il PC è bloccato.
    pub sleep_when_locked: bool,
    /// Mostrare il popup del volume anche con un gioco o un'app a schermo intero.
    pub popup_over_games: bool,
    /// La colonna delle azioni a destra è aperta (altrimenti resta una maniglia sul bordo).
    pub actions_open: bool,
    /// La guida al primo avvio è già comparsa (o chiusa). Un file di impostazioni di una versione
    /// precedente non ha il campo: chi aggiorna ha già usato l'app e non la rivede da solo.
    #[serde(default = "yes")]
    pub tour_seen: bool,
    /// La lingua: `it`, `en`, o vuota per seguire Windows. Un file di impostazioni di una versione
    /// precedente non ha il campo: chi aggiorna resta in italiano.
    #[serde(default = "italian")]
    pub language: String,
    /// Immagine divisa sui 6 tasti a display spenti (`WALL_EMBLEM` o un file di `images`); senza,
    /// restano neri.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen_off_image: Option<String>,
    /// Chiedere da sé a GitHub se c'è una versione nuova (installarla resta un gesto dell'utente).
    pub check_updates: bool,
    /// Cosa mostrano i display dopo un po' che il dispositivo non si tocca.
    pub screensaver: Screensaver,
    /// Dopo quanti minuti.
    pub screensaver_minutes: u16,
    /// L'indirizzo di Orbital, per i tasti che ne mostrano i conteggi.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub orbital_url: String,
    /// La sua chiave, cifrata come le password dei tasti.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub orbital_key: String,
    /// L'account TP-Link delle prese Tapo; la password è cifrata come quelle dei tasti.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tapo_email: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tapo_password: String,
    /// Le prese trovate con l'ultima ricerca.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tapo_plugs: Vec<crate::tapo::Plug>,
    /// I plugin spenti (`Plugin::id`): senza, sono tutti accesi.
    #[serde(skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub plugins_off: std::collections::BTreeSet<String>,
    /// Le scorciatoie scelte in Discord per muto, audio e webcam; vuota = quella di Discord, se ce l'ha.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub discord_mute: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub discord_deafen: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub discord_camera: Vec<String>,
}

fn yes() -> bool {
    true
}

fn italian() -> String {
    "it".into()
}

/// Il salvaschermo scelto. Di partenza non c'è.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Screensaver {
    #[default]
    Never,
    /// Ora e data sui 6 tasti.
    Clock,
    /// Un'immagine divisa sui 6 tasti (`WALL_EMBLEM` o un file di `images`).
    Image { image: String },
    /// Come «Spegni i display».
    Dark,
}

impl Default for Settings {
    fn default() -> Self {
        Self { schema: SCHEMA, active_profile: String::new(), profile_order: Vec::new(), default_profile: String::new(), brightness: 80, display_size: 64, sleep_when_locked: true, popup_over_games: false, actions_open: true, tour_seen: false, language: String::new(), screen_off_image: None, check_updates: true, screensaver: Screensaver::Never, screensaver_minutes: 5, orbital_url: String::new(), orbital_key: String::new(), tapo_email: String::new(), tapo_password: String::new(), tapo_plugs: Vec::new(), plugins_off: Default::default(), discord_mute: Vec::new(), discord_deafen: Vec::new(), discord_camera: Vec::new() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub schema: u32,
    pub id: String,
    pub name: String,
    /// App che attiva il profilo in automatico, scritta come in `open_app`: percorso, nome del
    /// programma o `shell:AppsFolder\<id>`.
    pub app: Option<String>,
    /// Come mostrarla.
    pub app_name: Option<String>,
    /// L'app resta scritta ma per ora non attiva il profilo.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto_off: bool,
    /// Icona scelta per l'elenco dei profili: una di quelle integrate o un file di `images`.
    /// Senza, è automatica (il logo dell'app, se ne ha una).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    pub pages: Vec<Page>,
    pub folders: BTreeMap<String, Folder>,
    pub buttons: [Button; BUTTONS],
    pub knobs: [Knob; KNOBS],
}

/// Lo sfondo unico incluso: l'emblema di OpenDocky.
pub const WALL_EMBLEM: &str = "emblem";

/// Inizio di uno sfondo a tinta unita: `color:#RRGGBB`.
pub const WALL_COLOR: &str = "color:";

/// Il colore di uno sfondo a tinta unita, se `name` lo è e il colore è scritto bene.
pub fn wall_color(name: &str) -> Option<[u8; 3]> {
    let hex = name.strip_prefix(WALL_COLOR)?.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    /// In ordine di lettura: riga sopra da sinistra a destra, poi riga sotto.
    pub keys: [Option<Key>; LCD_KEYS],
    pub overrides: Overrides,
    /// Sfondo unico: un'immagine divisa sui 6 tasti (`WALL_EMBLEM` o un file di `images`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall: Option<String>,
}

/// Una cartella ha sempre almeno una pagina. Tondi e manopole diversi valgono in tutte le sue pagine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "FolderFile", into = "FolderFile")]
pub struct Folder {
    pub name: String,
    pub pages: Vec<FolderPage>,
    pub overrides: Overrides,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderPage {
    pub keys: [Option<Key>; LCD_KEYS],
    /// Come in `Page`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall: Option<String>,
}

impl Default for Folder {
    fn default() -> Self {
        Self { name: String::new(), pages: vec![FolderPage::default()], overrides: Overrides::default() }
    }
}

/// Come una cartella è scritta su disco: la prima pagina sta fuori dall'elenco, come quando le
/// cartelle ne avevano una sola. I file di allora si leggono così come sono, e una versione vecchia
/// vede almeno quella pagina.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct FolderFile {
    name: String,
    keys: [Option<Key>; LCD_KEYS],
    overrides: Overrides,
    #[serde(skip_serializing_if = "Option::is_none")]
    wall: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    more_pages: Vec<FolderPage>,
}

impl From<FolderFile> for Folder {
    fn from(file: FolderFile) -> Self {
        let mut pages = vec![FolderPage { keys: file.keys, wall: file.wall }];
        pages.extend(file.more_pages);
        Self { name: file.name, pages, overrides: file.overrides }
    }
}

impl From<Folder> for FolderFile {
    fn from(folder: Folder) -> Self {
        let mut pages = folder.pages.into_iter();
        let FolderPage { keys, wall } = pages.next().unwrap_or_default();
        Self { name: folder.name, keys, overrides: folder.overrides, wall, more_pages: pages.collect() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Overrides {
    pub buttons: [Option<Button>; BUTTONS],
    pub knobs: [Option<Knob>; KNOBS],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitlePosition {
    Top,
    #[default]
    Bottom,
    Hidden,
}

/// Come un'immagine dell'utente occupa il tasto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageFit {
    /// Tutta visibile, nello spazio lasciato libero dal titolo.
    #[default]
    Contain,
    /// Copre tutto il tasto, tagliando quello che sporge.
    Fill,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Key {
    pub title: String,
    /// Nome di un'icona integrata (vedi `icons`).
    pub icon: Option<String>,
    /// File immagine nella cartella `images` dei dati; ha la precedenza su icona e colore.
    pub image: Option<String>,
    pub image_fit: ImageFit,
    /// Grandezza dell'immagine intera, in percentuale; assente = 100.
    pub image_size: Option<u8>,
    /// Colore di sfondo `#rrggbb`.
    pub color: Option<String>,
    pub title_position: TitlePosition,
    /// Su un tasto che apre una cartella, non disegnare il simbolo cartella.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_badge: bool,
    pub action: Action,
    pub hold: Option<Action>,
    pub double: Option<Action>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Button {
    pub title: String,
    pub icon: Option<String>,
    /// Immagine dell'utente: si vede solo nella finestra, il tasto non ha display.
    pub image: Option<String>,
    /// Sfondo `#rrggbb`; assente = quello automatico.
    pub color: Option<String>,
    pub press: Action,
    pub hold: Option<Action>,
    pub double: Option<Action>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Knob {
    pub title: String,
    /// Icona al centro; assente = scelta in base a cosa fa la rotazione.
    pub icon: Option<String>,
    pub image: Option<String>,
    /// Sfondo `#rrggbb`; assente = scelto in base a cosa fa la rotazione.
    pub color: Option<String>,
    pub rotate: Rotate,
    /// Punti percentuali per scatto.
    pub step: u8,
    pub acceleration: bool,
    /// Il popup del volume quando la manopola regola un'app.
    pub popup: bool,
    pub press: Action,
    pub hold: Option<Action>,
}

impl Default for Knob {
    fn default() -> Self {
        Self {
            title: String::new(),
            icon: None,
            image: None,
            color: None,
            rotate: Rotate::None,
            step: 2,
            acceleration: true,
            popup: true,
            press: Action::None,
            hold: None,
        }
    }
}

/// Un'app di cui una manopola regola il volume.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedApp")]
pub struct AppRef {
    pub name: String,
    /// Come in `Action::OpenApp`. Vuoto per quelle scritte a mano, riconosciute dal nome del programma.
    pub path: String,
}

/// Prima di poterle scegliere dall'elenco si salvava solo il nome.
#[derive(Deserialize)]
#[serde(untagged)]
enum SavedApp {
    Name(String),
    Full {
        name: String,
        #[serde(default)]
        path: String,
    },
}

impl From<SavedApp> for AppRef {
    fn from(saved: SavedApp) -> Self {
        match saved {
            SavedApp::Name(name) => Self { name, path: String::new() },
            SavedApp::Full { name, path } => Self { name, path },
        }
    }
}

impl From<&str> for AppRef {
    fn from(name: &str) -> Self {
        Self { name: name.into(), path: String::new() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Rotate {
    #[default]
    None,
    VolumeMaster,
    VolumeApp { apps: Vec<AppRef> },
    Brightness,
    /// Un'azione per ogni scatto, una girando a sinistra e una a destra: scorrimento, scorciatoie,
    /// pagine, brani.
    Actions { left: Box<Action>, right: Box<Action> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowOp {
    Minimize,
    Maximize,
    /// Da ingrandita torna normale, da ridotta a icona torna com'era.
    Restore,
    /// Ingrandita diventa normale, altrimenti si ingrandisce.
    ToggleMaximize,
    /// Chiede alla finestra di chiudersi, come la X: l'app può ancora chiedere di salvare.
    Close,
    /// Lo stesso per tutte le finestre dell'app.
    CloseApp,
}

/// Cosa fa il mouse: clic dove si trova il puntatore, rotella, o uno spostamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseOp {
    Click,
    RightClick,
    MiddleClick,
    DoubleClick,
    /// Gira la rotella verso l'alto di `amount` scatti.
    WheelUp,
    WheelDown,
    /// Sposta il puntatore di `x` e `y` punti rispetto a dov'è.
    Move,
}

fn one() -> i32 {
    1
}

/// Le pagine delle Impostazioni di Windows che si aprono con un'azione.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsPage {
    Home,
    System,
    Display,
    Sound,
    Bluetooth,
    Network,
    Personalization,
    Apps,
    Accounts,
    Time,
    Gaming,
    Accessibility,
    Privacy,
    Update,
}

impl SettingsPage {
    /// L'indirizzo con cui Windows la apre. Windows 10 non conosce quelli di tre categorie e resta sulla
    /// pagina iniziale: lì si apre la loro prima pagina.
    pub fn uri(self, windows_10: bool) -> &'static str {
        match self {
            Self::System if windows_10 => "ms-settings:display",
            Self::Accounts if windows_10 => "ms-settings:yourinfo",
            Self::Accessibility if windows_10 => "ms-settings:easeofaccess-display",
            Self::Home => "ms-settings:",
            Self::System => "ms-settings:system",
            Self::Display => "ms-settings:display",
            Self::Sound => "ms-settings:sound",
            Self::Bluetooth => "ms-settings:bluetooth",
            Self::Network => "ms-settings:network-status",
            Self::Personalization => "ms-settings:personalization",
            Self::Apps => "ms-settings:appsfeatures",
            Self::Accounts => "ms-settings:accounts",
            Self::Time => "ms-settings:dateandtime",
            Self::Gaming => "ms-settings:gaming-gamebar",
            Self::Accessibility => "ms-settings:easeofaccess",
            Self::Privacy => "ms-settings:privacy",
            Self::Update => "ms-settings:windowsupdate",
        }
    }

    /// Come si chiama in Windows.
    pub fn name(self) -> &'static str {
        match self {
            Self::Home => tr("Pagina iniziale", "Home page"),
            Self::System => tr("Sistema", "System"),
            Self::Display => tr("Schermo", "Screen"),
            Self::Sound => tr("Audio", "Audio"),
            Self::Bluetooth => tr("Bluetooth e dispositivi", "Bluetooth and devices"),
            Self::Network => tr("Rete e Internet", "Network and Internet"),
            Self::Personalization => tr("Personalizzazione", "Personalisation"),
            Self::Apps => tr("App", "Apps"),
            Self::Accounts => tr("Account", "Accounts"),
            Self::Time => tr("Data/ora e lingua", "Time and language"),
            Self::Gaming => tr("Giochi", "Gaming"),
            Self::Accessibility => tr("Accessibilità", "Accessibility"),
            Self::Privacy => tr("Privacy e sicurezza", "Privacy and security"),
            Self::Update => tr("Windows Update", "Windows Update"),
        }
    }

    /// L'icona che prende il controllo quando la si sceglie.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Home => "gear",
            Self::System => "laptop",
            Self::Display => "monitor",
            Self::Sound => "wave",
            Self::Bluetooth => "bluetooth",
            Self::Network => "wifi",
            Self::Personalization => "brush",
            Self::Apps => "apps",
            Self::Accounts => "user",
            Self::Time => "datetime",
            Self::Gaming => "gamepad",
            Self::Accessibility => "accessibility",
            Self::Privacy => "shield",
            Self::Update => "refresh",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    #[default]
    None,
    // Navigazione (eseguite dalla fase 2)
    OpenFolder { folder: String },
    Back,
    PagePrevious,
    PageNext,
    /// Pagina contata da 1.
    /// Un display che mostra a che pagina si è (es. 2/3); premerlo non fa niente.
    PageIndicator,
    /// Un display con ora e data; premerlo non fa niente.
    Clock,
    /// Il tasto mostra il brano in ascolto; premendolo, play/pausa.
    NowPlaying {
        /// Solo la copertina; senza, copertina piccola con titolo e artista.
        #[serde(default)]
        cover_only: bool,
    },
    /// Più azioni una dopo l'altra.
    Flow {
        #[serde(default)]
        steps: Vec<Action>,
    },
    /// Un'attesa tra due passaggi di un flusso.
    Wait { ms: u32 },
    /// Un timer sul tasto: conto alla rovescia o Pomodoro. Tocco: avvia, ferma o riprende.
    Timer {
        #[serde(default)]
        op: crate::timer::Op,
        #[serde(default)]
        mode: crate::timer::Mode,
        /// Minuti del conto alla rovescia, o del lavoro.
        #[serde(default = "work_minutes")]
        minutes: u16,
        /// Minuti della pausa del Pomodoro.
        #[serde(default = "pause_minutes")]
        pause: u16,
        /// Un file audio da suonare alla fine; vuoto = nessun suono.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        sound: String,
    },
    /// Due azioni che si alternano a ogni pressione. Da spento il tasto ha il suo aspetto; da acceso
    /// quello scritto qui, dove manca qualcosa resta il suo.
    Toggle {
        /// Premendo da spento (accende).
        #[serde(default)]
        turn_on: Box<Action>,
        /// Premendo da acceso (spegne).
        #[serde(default)]
        turn_off: Box<Action>,
        #[serde(default)]
        title: String,
        #[serde(default)]
        icon: Option<String>,
        #[serde(default)]
        color: Option<String>,
    },
    PageGoto { page: usize },
    SwitchProfile { profile: String },
    /// Cambia di `change` punti; con `value` va a quel valore.
    Brightness {
        change: i8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<u8>,
    },
    ScreenOff,
    // Sul computer
    OpenApp {
        path: String,
        /// Nome da mostrare, per le app scelte dall'elenco.
        #[serde(default)]
        name: String,
        /// Sul tasto un puntino verde quando l'app è aperta.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        show_running: bool,
    },
    /// Un comando di Spotify.
    Spotify {
        #[serde(default)]
        op: crate::spotify::Op,
        /// La playlist (o album, artista) da aprire.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        link: String,
    },
    /// Il tasto mostra quante sessioni di Claude Code lavorano o aspettano; premendolo, quelle in
    /// attesa risultano viste.
    Claude,
    /// Muto o audio di Discord, con la scorciatoia scritta nel suo plugin.
    Discord {
        #[serde(default)]
        op: crate::plugins::DiscordOp,
    },
    /// Il tasto mostra un conteggio di Orbital; premendolo, apre la pagina di Orbital.
    Orbital {
        #[serde(default)]
        show: crate::orbital::Count,
    },
    /// Accende o spegne una presa Tapo; il tasto mostra com'è.
    Tapo {
        #[serde(default)]
        op: crate::tapo::TapoOp,
        /// Il MAC della presa; vuoto = ancora da scegliere.
        #[serde(default)]
        plug: String,
        /// Il suo nome, per il tasto anche quando non è collegata.
        #[serde(default)]
        name: String,
        /// Sul tasto anche il consumo, per le prese che lo misurano.
        #[serde(default)]
        watts: bool,
    },
    OpenUrl {
        url: String,
        /// In una finestra nuova del browser predefinito, invece che in una scheda.
        #[serde(default)]
        new_window: bool,
    },
    /// Riduce a icona, ingrandisce o riporta alla grandezza normale una finestra. Senza `path` è
    /// quella in primo piano, altrimenti quella dell'app.
    Window {
        op: WindowOp,
        #[serde(default)]
        path: String,
        #[serde(default)]
        name: String,
        /// Scelta apposta: la finestra in primo piano invece di quella di un'app.
        #[serde(default)]
        front: bool,
    },
    Hotkey { keys: Vec<String> },
    /// Un evento del mouse. `amount`: scatti di rotella; `x` e `y`: spostamento in punti.
    Mouse {
        op: MouseOp,
        #[serde(default = "one")]
        amount: i32,
        #[serde(default)]
        x: i32,
        #[serde(default)]
        y: i32,
    },
    /// Scrive un testo come se si battesse sulla tastiera; con `enter` poi preme Invio. Con `paste`
    /// invece lo incolla.
    Text {
        text: String,
        #[serde(default)]
        enter: bool,
        #[serde(default)]
        paste: bool,
    },
    /// Come `Text`, ma il testo è una password: `secret` è cifrato con Windows (DPAPI, solo per questo
    /// utente di questo computer) e in chiaro non si salva mai.
    Password {
        secret: String,
        #[serde(default)]
        enter: bool,
    },
    Media { key: String },
    Mute,
    /// Muta o riattiva il microfono predefinito; il tasto mostra lo stato.
    Microphone,
    /// Chiama un indirizzo web con un tocco; per due secondi il tasto mostra l'esito.
    WebRequest {
        #[serde(default)]
        method: crate::web::Method,
        url: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        body: String,
        /// Il valore dell'intestazione Authorization, cifrato come le password.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        auth: String,
    },
    /// Controlla un indirizzo ogni 30 secondi: verde con i millisecondi, rosso se non risponde.
    ServerStatus {
        url: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        auth: String,
    },
    /// Processore, memoria, disco o rete sul tasto; premuto apre Gestione attività.
    PcStatus {
        #[serde(default)]
        metric: crate::pcstats::Metric,
    },
    /// Passa all'uscita audio successiva tra `outputs` (id di Windows); vuoto = tutte quelle attive.
    SwitchAudioOutput {
        #[serde(default)]
        outputs: Vec<String>,
        /// Icona scelta per un'uscita (id → nome dell'icona); le altre hanno quella del loro genere.
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        icons: std::collections::BTreeMap<String, String>,
    },
    /// La pagina «Mixer volume» delle Impostazioni.
    OpenMixer,
    /// Apre Gestione attività.
    OpenTaskManager,
    /// Una pagina delle Impostazioni di Windows.
    OpenSettings { page: SettingsPage },
    /// Riproduce un file audio. `volume` va da 0 a 100; `output` è l'id di un'uscita di Windows
    /// (vuoto = quella predefinita).
    PlaySound {
        file: String,
        #[serde(default = "full_volume")]
        volume: u8,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        output: String,
        /// Ricomincia da capo finché non lo si ferma.
        #[serde(default)]
        repeat: bool,
        /// Premendo di nuovo, il suono che sta andando si ferma.
        #[serde(default)]
        stop_again: bool,
    },
    StopSounds,
}

impl Action {
    /// Il segreto cifrato che l'azione porta con sé, se ne ha uno: la password o l'intestazione
    /// Authorization di una richiesta web.
    pub fn secret_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::Password { secret, .. } => Some(secret),
            Self::WebRequest { auth, .. } | Self::ServerStatus { auth, .. } => Some(auth),
            _ => None,
        }
    }

    /// Il tasto si ridisegna da solo con quello che succede (non solo quando lo si modifica).
    pub fn is_live(&self) -> bool {
        matches!(self, Self::Timer { .. } | Self::PcStatus { .. } | Self::WebRequest { .. } | Self::ServerStatus { .. })
    }
}

fn full_volume() -> u8 {
    100
}

fn work_minutes() -> u16 {
    25
}

fn pause_minutes() -> u16 {
    5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_app_scritte_a_mano_si_leggono_ancora() {
        let old: Rotate = serde_json::from_str(r#"{"type":"volume_app","apps":["Spotify","chrome"]}"#).unwrap();
        assert_eq!(old, Rotate::VolumeApp { apps: vec!["Spotify".into(), "chrome".into()] });
        let chosen = AppRef { name: "Discord".into(), path: r"shell:AppsFolder\com.squirrel.Discord.Discord".into() };
        let rotate = Rotate::VolumeApp { apps: vec![chosen, "chrome".into()] };
        let saved = serde_json::to_string(&rotate).unwrap();
        assert_eq!(serde_json::from_str::<Rotate>(&saved).unwrap(), rotate);
    }

    #[test]
    fn il_mouse_si_legge_con_i_valori_di_partenza() {
        let a: Action = serde_json::from_str(r#"{"type":"mouse","op":"wheel_down"}"#).unwrap();
        assert_eq!(a, Action::Mouse { op: MouseOp::WheelDown, amount: 1, x: 0, y: 0 });
        let a: Action = serde_json::from_str(r#"{"type":"mouse","op":"move","x":-20,"y":5}"#).unwrap();
        assert_eq!(a, Action::Mouse { op: MouseOp::Move, amount: 1, x: -20, y: 5 });
    }

    #[test]
    fn l_uscita_audio_si_legge_anche_senza_elenco() {
        let old: Action = serde_json::from_str(r#"{"type":"switch_audio_output"}"#).unwrap();
        assert_eq!(old, Action::SwitchAudioOutput { outputs: vec![], icons: Default::default() });
        let some: Action = serde_json::from_str(r#"{"type":"switch_audio_output","outputs":["a","b"]}"#).unwrap();
        assert_eq!(some, Action::SwitchAudioOutput { outputs: vec!["a".into(), "b".into()], icons: Default::default() });
    }

    #[test]
    fn testo_e_password_si_leggono_anche_senza_invio() {
        let old: Action = serde_json::from_str(r#"{"type":"text","text":"ciao"}"#).unwrap();
        assert_eq!(old, Action::Text { text: "ciao".into(), enter: false, paste: false });
        let step: Action = serde_json::from_str(r#"{"type":"brightness","change":20}"#).unwrap();
        assert_eq!(step, Action::Brightness { change: 20, value: None });
        let pass: Action = serde_json::from_str(r#"{"type":"password","secret":"AQID","enter":true}"#).unwrap();
        assert_eq!(pass, Action::Password { secret: "AQID".into(), enter: true });
        let again: Action = serde_json::from_str(&serde_json::to_string(&pass).unwrap()).unwrap();
        assert_eq!(again, pass);
    }

    #[test]
    fn l_azione_sulle_finestre_si_legge_e_si_scrive() {
        let json = r#"{"type":"window","op":"toggle_maximize"}"#;
        let action: Action = serde_json::from_str(json).unwrap();
        assert_eq!(action, Action::Window { op: WindowOp::ToggleMaximize, path: String::new(), name: String::new(), front: false });
        let again: Action = serde_json::from_str(&serde_json::to_string(&action).unwrap()).unwrap();
        assert_eq!(again, action);
        for (name, op) in [("close", WindowOp::Close), ("close_app", WindowOp::CloseApp)] {
            let json = format!(r#"{{"type":"window","op":"{name}","path":"x.exe"}}"#);
            let action: Action = serde_json::from_str(&json).unwrap();
            assert_eq!(action, Action::Window { op, path: "x.exe".into(), name: String::new(), front: false });
        }
    }

    #[test]
    fn sounds_saved_before_the_options_play_as_they_did() {
        let old: Action = serde_json::from_str(r#"{"type":"play_sound","file":"a.mp3"}"#).unwrap();
        let same = Action::PlaySound { file: "a.mp3".into(), volume: 100, output: String::new(), repeat: false, stop_again: false };
        assert_eq!(old, same);
    }

    #[test]
    fn settings_of_an_older_version_keep_their_values() {
        let old = r#"{"schema":1,"active_profile":"musica","default_profile":"windows","brightness":35}"#;
        let settings: Settings = serde_json::from_str(old).unwrap();
        assert!(settings.check_updates);
        assert!(settings.actions_open);
        assert!(settings.tour_seen, "chi aggiorna non rivede la guida");
        assert!(!Settings::default().tour_seen, "una prima installazione la vede");
        assert_eq!(settings.language, "it", "chi aggiorna resta in italiano");
        assert_eq!(Settings::default().language, "", "una prima installazione segue Windows");
        assert_eq!((settings.brightness, settings.default_profile.as_str()), (35, "windows"));
    }

    #[test]
    fn a_folder_file_keeps_its_first_page_where_it_always_was() {
        let key = |title: &str| Some(Key { title: title.into(), ..Default::default() });
        // come la scriveva chi non conosceva le pagine: si legge e si riscrive identica
        let old = r#"{"name":"Dev","keys":[null,null,null,null,null,null],"overrides":{"buttons":[null,null,null],"knobs":[null,null,null]},"wall":"emblem"}"#;
        let mut folder: Folder = serde_json::from_str(old).unwrap();
        assert_eq!((folder.pages.len(), folder.pages[0].wall.as_deref()), (1, Some("emblem")));
        assert_eq!(serde_json::to_string(&folder).unwrap(), old);

        folder.pages[0].keys[1] = key("uno");
        folder.pages.push(FolderPage::default());
        folder.pages[1].keys[2] = key("due");
        let text = serde_json::to_value(&folder).unwrap();
        assert_eq!((&text["keys"][1]["title"], &text["more_pages"][0]["keys"][2]["title"]), (&"uno".into(), &"due".into()));
        assert_eq!(serde_json::from_value::<Folder>(text).unwrap(), folder);
        assert_eq!(serde_json::from_str::<Folder>("{}").unwrap(), Folder::default());
    }
}
