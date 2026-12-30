//! Quello che la finestra deve mostrare: le stesse immagini dei tasti inviate al dispositivo
//! (solo più grandi) e i nomi di tasti tondi e manopole.

use std::collections::BTreeSet;
use std::io::Cursor;

use base64::Engine;
use serde::Serialize;

use crate::tf;
use crate::{
    lang::tr,
    plugins::{self, DiscordOp},
    edit::{room, Location, Room},
    icons,
    model::{Action, ImageFit, Key, Profile, Rotate, Screensaver, TitlePosition, WindowOp, MouseOp, BUTTONS, KNOBS, LCD_KEYS},
    nav::Nav,
    orbital::Count,
    spotify,
    render::{Overlay, Renderer},
    store::Library,
};

/// Lato delle immagini per la finestra: il doppio del display, per vederle nitide.
const PREVIEW_SIZE: u32 = 128;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Screen {
    pub profile: String,
    pub profiles: Vec<ProfileEntry>,
    /// Il profilo di sistema.
    pub default_profile: String,
    pub sleep_when_locked: bool,
    pub popup_over_games: bool,
    /// La colonna delle azioni è aperta.
    pub actions_open: bool,
    /// La guida al primo avvio è già stata vista.
    pub tour_seen: bool,
    /// La lingua in uso (`it` o `en`).
    pub lang: &'static str,
    /// La scelta fatta: `it`, `en`, o vuota per seguire Windows.
    pub language: String,
    pub check_updates: bool,
    pub screensaver: Screensaver,
    pub screensaver_minutes: u16,
    pub orbital_url: String,
    /// Indirizzo e chiave ci sono; la chiave non arriva mai alla finestra.
    pub orbital_connected: bool,
    pub tapo_email: String,
    /// Email e password ci sono; la password non arriva mai alla finestra.
    pub tapo_connected: bool,
    pub tapo_plugs: Vec<crate::tapo::Plug>,
    /// I plugin spenti.
    pub plugins_off: Vec<String>,
    pub discord_mute: Vec<String>,
    pub discord_deafen: Vec<String>,
    pub discord_camera: Vec<String>,
    pub page: usize,
    pub pages: usize,
    /// Per ogni pagina di quelle in vista (della cartella aperta, o del profilo) i colori dei suoi 6
    /// tasti, in ordine di lettura.
    pub page_colors: Vec<Vec<String>>,
    /// Tra le stesse, quelle senza più posti liberi: un tasto non ci si può aggiungere, solo scambiare.
    pub full_pages: Vec<usize>,
    /// Dentro una cartella: la pagina a cui si torna uscendo non ha più posti liberi.
    pub outside_full: bool,
    /// Lo sfondo unico di quello che si vede.
    pub wall: Option<String>,
    /// Le cartelle aperte, dalla più esterna.
    pub folders: Vec<OpenedFolder>,
    /// Dove vanno applicate le modifiche a quello che si vede.
    pub location: Location,
    pub can_undo: bool,
    pub can_redo: bool,
    /// 6 immagini PNG come data URI, in ordine di lettura.
    pub keys: Vec<KeyView>,
    pub buttons: Vec<ControlView>,
    pub knobs: Vec<ControlView>,
    /// Cartelle del profilo, per l'azione "apri cartella".
    pub folder_list: Vec<FolderEntry>,
    pub brightness: u8,
    pub dark: bool,
    /// Spenti, ma con un'immagine sopra.
    pub picture: bool,
    pub screen_off_image: Option<String>,
    /// Le 6 porzioni di quell'immagine, per l'anteprima nella vista Dispositivo.
    pub off_preview: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct ProfileEntry {
    pub id: String,
    pub name: String,
    pub app: Option<String>,
    pub app_name: Option<String>,
    /// L'app lo attiva da sola.
    pub auto: bool,
    /// Quante pagine ha.
    pub pages: usize,
    /// L'icona scelta (il nome tra quelle integrate) o l'immagine propria (data URI);
    /// senza, è automatica.
    pub icon: Option<String>,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct KeyView {
    pub title: String,
    pub image: String,
    pub title_position: TitlePosition,
    pub hide_badge: bool,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub has_image: bool,
    /// File dell'immagine, per prenderne i colori.
    pub image_name: Option<String>,
    pub image_fit: ImageFit,
    pub image_size: u8,
    pub press: Action,
    pub double: Option<Action>,
    pub hold: Option<Action>,
    /// Cartella aperta da questo tasto.
    pub folder: Option<String>,
    /// Dove finirebbe un tasto lasciato su quella cartella.
    pub folder_room: Room,
    /// Cosa fa, in parole. Vuoto se non fa niente.
    pub action: String,
    /// In parole, cosa fa ogni gesto: tocco, doppio tocco, pressione lunga.
    pub texts: [String; 3],
}

/// Tasto tondo o manopola.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct ControlView {
    pub title: String,
    /// Contenuto SVG (24×24) dell'icona al centro.
    pub icon: Option<&'static str>,
    /// Lo sfondo che si vede.
    pub color: String,
    /// Quello scelto; assente = automatico.
    pub color_name: Option<String>,
    /// Immagine dell'utente (data URI), al posto dell'icona.
    pub image: Option<String>,
    pub image_tile: bool,
    /// Il suo file, per prenderne un colore.
    pub image_name: Option<String>,
    /// Icona scelta (non quella automatica delle manopole).
    pub icon_name: Option<String>,
    pub press: Action,
    pub double: Option<Action>,
    pub hold: Option<Action>,
    pub rotate: Rotate,
    pub step: u8,
    pub acceleration: bool,
    pub popup: bool,
    /// Vale solo in questa pagina o cartella.
    pub local: bool,
    /// Cosa fa, in parole.
    pub action: String,
    /// In parole, cosa fa ogni gesto: tocco, doppio tocco, pressione lunga.
    pub texts: [String; 3],
}

/// Una cartella aperta: `id` e `page` (da 0) servono alla finestra per tornarci.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct OpenedFolder {
    pub id: String,
    pub page: usize,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct FolderEntry {
    pub id: String,
    pub name: String,
}

/// Quello che sul tasto non dipende dal suo aspetto: `page` (da zero) e `pages` per l'indicatore.
pub fn overlay_for(key: Option<&Key>, page: usize, pages: usize, on: bool, plugins_off: &BTreeSet<String>) -> Overlay {
    let action = key.map(|k| &k.action);
    Overlay {
        folder_badge: matches!(action, Some(Action::OpenFolder { .. })) && !key.is_some_and(|k| k.hide_badge),
        page: matches!(action, Some(Action::PageIndicator)).then_some((page + 1, pages)),
        on,
        off: action.is_some_and(|a| plugins::switched_off(a, plugins_off).is_some()),
        wall: None,
        timer: None,
    }
}

/// A display spenti con un'immagine: i tasti ne mostrano le porzioni, come sul dispositivo.
pub fn show_picture(screen: &mut Screen, renderer: &Renderer, picture: &str) {
    screen.picture = true;
    for (key, tile) in screen.keys.iter_mut().zip(picture_tiles(renderer, picture)) {
        key.image = tile;
    }
}

/// I tasti della finestra con l'orologio del salvaschermo.
pub fn show_clock(screen: &mut Screen, renderer: &Renderer) {
    screen.picture = true;
    for (i, key) in screen.keys.iter_mut().enumerate() {
        key.image = data_uri(&renderer.clock_tile(i, PREVIEW_SIZE));
    }
}

fn picture_tiles(renderer: &Renderer, picture: &str) -> Vec<String> {
    (0..LCD_KEYS)
        .map(|i| {
            let overlay = Overlay { wall: Some((picture.to_string(), i)), ..Default::default() };
            data_uri(&renderer.key(None, &overlay, PREVIEW_SIZE))
        })
        .collect()
}

pub fn screen(library: &Library, nav: &Nav, renderer: &Renderer, dark: bool, lit: [bool; LCD_KEYS], timers: &[Option<crate::timer::Face>; LCD_KEYS]) -> Screen {
    let Some(profile) = nav.current_profile(library) else { return Screen::default() };

    let (page, pages) = nav.paging(library);
    let keys = nav
        .keys(library)
        .iter()
        .enumerate()
        .map(|(i, key)| {
            let mut overlay = overlay_for(*key, page, pages, lit[i], &library.settings.plugins_off);
            overlay.wall = nav.wall(library).map(|wall| (wall.to_string(), i));
            overlay.timer = timers[i].clone();
            let image = renderer.key(*key, &overlay, PREVIEW_SIZE);
            key_view(profile, *key, data_uri(&image))
        })
        .collect();

    let overrides = nav.overrides(library);
    // le pagine della cartella aperta, o quelle del profilo
    let sheets: Vec<(&[Option<Key>; LCD_KEYS], Option<&str>)> = match nav.folders.last().and_then(|open| profile.folders.get(&open.id)) {
        Some(folder) => folder.pages.iter().map(|p| (&p.keys, p.wall.as_deref())).collect(),
        None => profile.pages.iter().map(|p| (&p.keys, p.wall.as_deref())).collect(),
    };

    let buttons = (0..BUTTONS)
        .map(|i| match nav.button(library, i) {
            Some(b) => {
                let (image, image_tile) = picture(renderer, b.image.as_deref());
                ControlView {
                    title: b.title.clone(),
                    icon: b.icon.as_deref().and_then(icons::markup),
                    color: b.color.clone().unwrap_or_else(|| "#363B49".into()),
                    color_name: b.color.clone(),
                    image,
                    image_tile,
                    image_name: b.image.clone(),
                    icon_name: b.icon.clone(),
                    press: b.press.clone(),
                    double: b.double.clone(),
                    hold: b.hold.clone(),
                    local: overrides.is_some_and(|o| o.buttons[i].is_some()),
                    action: describe(profile, &b.press),
                    texts: gestures(profile, &b.press, b.double.as_ref(), b.hold.as_ref()),
                    ..Default::default()
                }
            }
            None => ControlView::default(),
        })
        .collect();

    let knobs = (0..KNOBS)
        .map(|i| match nav.knob(library, i) {
            Some(k) => {
                let (automatic, color) = knob_look(&k.rotate);
                let (image, image_tile) = picture(renderer, k.image.as_deref());
                ControlView {
                    title: k.title.clone(),
                    icon: icons::markup(k.icon.as_deref().unwrap_or(automatic)),
                    color: k.color.clone().unwrap_or_else(|| color.into()),
                    color_name: k.color.clone(),
                    image,
                    image_tile,
                    image_name: k.image.clone(),
                    icon_name: k.icon.clone(),
                    press: k.press.clone(),
                    double: None,
                    hold: k.hold.clone(),
                    rotate: k.rotate.clone(),
                    step: k.step,
                    acceleration: k.acceleration,
                    popup: k.popup,
                    local: overrides.is_some_and(|o| o.knobs[i].is_some()),
                    action: describe_rotation(profile, &k.rotate),
                    texts: gestures(profile, &k.press, None, k.hold.as_ref()),
                }
            }
            None => ControlView::default(),
        })
        .collect();

    Screen {
        profile: profile.id.clone(),
        default_profile: library.settings.default_profile.clone(),
        sleep_when_locked: library.settings.sleep_when_locked,
        popup_over_games: library.settings.popup_over_games,
        actions_open: library.settings.actions_open,
        tour_seen: library.settings.tour_seen,
        lang: crate::lang::code(),
        language: library.settings.language.clone(),
        check_updates: library.settings.check_updates,
        screensaver: library.settings.screensaver.clone(),
        screensaver_minutes: library.settings.screensaver_minutes,
        orbital_url: library.settings.orbital_url.clone(),
        orbital_connected: !library.settings.orbital_url.is_empty() && !library.settings.orbital_key.is_empty(),
        tapo_email: library.settings.tapo_email.clone(),
        tapo_connected: !library.settings.tapo_email.is_empty() && !library.settings.tapo_password.is_empty(),
        tapo_plugs: library.settings.tapo_plugs.clone(),
        plugins_off: library.settings.plugins_off.iter().cloned().collect(),
        discord_mute: library.settings.discord_mute.clone(),
        discord_deafen: library.settings.discord_deafen.clone(),
        discord_camera: library.settings.discord_camera.clone(),
        profiles: library
            .profiles
            .iter()
            .map(|p| ProfileEntry { id: p.id.clone(), name: p.name.clone(), app: p.app.clone(), app_name: p.app_name.clone(), auto: p.app.is_some() && !p.auto_off, pages: p.pages.len(), icon: p.icon.clone(), image: p.image.as_deref().and_then(|name| renderer.picture(name)).map(|p| p.thumbnail().to_string()) })
            .collect(),
        page: nav.page,
        pages: profile.pages.len(),
        outside_full: match nav.folders.as_slice() {
            [] => false,
            [_] => profile.pages.get(nav.page).is_some_and(|p| p.keys.iter().all(Option::is_some)),
            [.., outer, _] => profile.folders.get(&outer.id).and_then(|f| f.pages.get(outer.page)).is_some_and(|p| p.keys.iter().all(Option::is_some)),
        },
        full_pages: (0..sheets.len()).filter(|&i| sheets[i].0.iter().all(Option::is_some)).collect(),
        page_colors: sheets
            .iter()
            .map(|(keys, wall)| {
                let color = |(i, key): (usize, &Option<Key>)| {
                    // solo un'immagine a tutto tasto copre lo sfondo unico
                    let covered = key.as_ref().is_some_and(|k| k.image.is_some() && k.image_fit == ImageFit::Fill);
                    wall.filter(|_| !covered).and_then(|wall| renderer.wall_swatch(wall, i)).unwrap_or_else(|| renderer.swatch(key.as_ref()))
                };
                keys.iter().enumerate().map(color).collect()
            })
            .collect(),
        wall: nav.wall(library).map(Into::into),
        folders: nav
            .folders
            .iter()
            .filter_map(|open| Some(OpenedFolder { id: open.id.clone(), page: open.page, name: profile.folders.get(&open.id)?.name.clone() }))
            .collect(),
        location: Location { profile: profile.id.clone(), page: nav.page, folder: nav.folders.last().cloned() },
        can_undo: false,
        can_redo: false,
        keys,
        buttons,
        knobs,
        folder_list: folder_list(profile),
        brightness: library.settings.brightness,
        dark,
        picture: false,
        screen_off_image: library.settings.screen_off_image.clone(),
        off_preview: library.settings.screen_off_image.as_deref().map_or_else(Vec::new, |picture| picture_tiles(renderer, picture)),
    }
}

/// Le cartelle di un profilo, in ordine di nome.
fn folder_list(profile: &Profile) -> Vec<FolderEntry> {
    let mut list: Vec<FolderEntry> =
        profile.folders.iter().map(|(id, f)| FolderEntry { id: id.clone(), name: f.name.clone() }).collect();
    list.sort_by_key(|f| f.name.to_lowercase());
    list
}

fn key_view(profile: &Profile, key: Option<&Key>, image: String) -> KeyView {
    let Some(key) = key else { return KeyView { image, ..Default::default() } };
    KeyView {
        title: key.title.clone(),
        image,
        title_position: key.title_position,
        hide_badge: key.hide_badge,
        icon: key.icon.clone(),
        color: key.color.clone(),
        has_image: key.image.is_some(),
        image_name: key.image.clone(),
        image_fit: key.image_fit,
        image_size: key.image_size.unwrap_or(100),
        press: key.action.clone(),
        double: key.double.clone(),
        hold: key.hold.clone(),
        folder: match &key.action {
            Action::OpenFolder { folder } if profile.folders.contains_key(folder) => Some(folder.clone()),
            _ => None,
        },
        folder_room: match &key.action {
            Action::OpenFolder { folder } => profile.folders.get(folder).map_or(Room::Free, room),
            _ => Room::Free,
        },
        action: describe(profile, &key.action),
        texts: gestures(profile, &key.action, key.double.as_ref(), key.hold.as_ref()),
    }
}

fn gestures(profile: &Profile, tap: &Action, double: Option<&Action>, hold: Option<&Action>) -> [String; 3] {
    let text = |a: Option<&Action>| a.map_or_else(String::new, |a| describe(profile, a));
    [text(Some(tap)), text(double), text(hold)]
}

fn describe(profile: &Profile, action: &Action) -> String {
    match action {
        Action::None => String::new(),
        Action::OpenFolder { folder } => {
            tf!("Apre la cartella «{}»", "Opens the folder «{}»", profile.folders.get(folder).map_or(folder, |f| &f.name))
        }
        Action::Back => tr("Torna indietro", "Go back").into(),
        Action::PagePrevious => tr("Pagina precedente", "Previous page").into(),
        Action::PageNext => tr("Pagina successiva", "Next page").into(),
        Action::PageGoto { page } => tf!("Va alla pagina {page}", "Goes to page {page}"),
        Action::PageIndicator => tr("Mostra a che pagina sei", "Shows which page you are on").into(),
        Action::Clock => tr("Mostra l'ora e la data", "Shows time and date").into(),
        Action::Timer { op: crate::timer::Op::Reset, .. } => tr("Azzera il timer", "Resets the timer").into(),
        Action::Timer { mode: crate::timer::Mode::Countdown, minutes, .. } => tf!("Timer di {minutes} minuti; tocco: avvia o ferma", "{minutes}-minute timer; tap: start or stop"),
        Action::Timer { mode: crate::timer::Mode::Pomodoro, minutes, pause, .. } => {
            tf!("Pomodoro: {minutes} minuti di lavoro, {pause} di pausa", "Pomodoro: {minutes} minutes of work, {pause} of break")
        }
        Action::NowPlaying { .. } => tr("Mostra il brano in ascolto; play/pausa", "Shows the track playing; play/pause").into(),
        Action::Claude => tr("Mostra le sessioni di Claude Code", "Shows the Claude Code sessions").into(),
        Action::Tapo { plug, name, .. } if plug.is_empty() && name.is_empty() => tr("Tapo: scegli una presa", "Tapo: choose a plug").into(),
        Action::Tapo { op: crate::tapo::TapoOp::Toggle, name, .. } => tf!("Tapo: accende e spegne {name}", "Tapo: turns {name} on and off"),
        Action::Tapo { op: crate::tapo::TapoOp::On, name, .. } => tf!("Tapo: accende {name}", "Tapo: turns {name} on"),
        Action::Tapo { op: crate::tapo::TapoOp::Off, name, .. } => tf!("Tapo: spegne {name}", "Tapo: turns {name} off"),
        Action::Discord { op: DiscordOp::Mute } => tr("Discord: muto", "Discord: mute").into(),
        Action::Discord { op: DiscordOp::Deafen } => tr("Discord: audio", "Discord: deafen").into(),
        Action::Discord { op: DiscordOp::Camera } => tr("Discord: webcam", "Discord: webcam").into(),
        Action::Spotify { op, .. } => match op {
            spotify::Op::Shuffle => tr("Spotify: casuale", "Spotify: shuffle"),
            spotify::Op::Repeat => tr("Spotify: ripeti", "Spotify: repeat"),
            spotify::Op::Like => tr("Spotify: mi piace", "Spotify: like"),
            spotify::Op::Forward => tr("Spotify: avanti di 15 secondi", "Spotify: forward 15 seconds"),
            spotify::Op::Back => tr("Spotify: indietro di 15 secondi", "Spotify: back 15 seconds"),
            spotify::Op::Open => tr("Spotify: apre una playlist", "Spotify: opens a playlist"),
            spotify::Op::Playlists => tr("Spotify: le mie playlist", "Spotify: my playlists"),
        }
        .into(),
        Action::Orbital { show } => match show {
            Count::PullRequests => tr("Orbital: PR aperte", "Orbital: open PRs"),
            Count::Checks => tr("Orbital: controlli falliti", "Orbital: failed checks"),
            Count::Dependabot => tr("Orbital: PR di Dependabot", "Orbital: Dependabot PRs"),
            Count::Tasks => tr("Orbital: task da fare", "Orbital: tasks to do"),
        }
        .into(),
        Action::Flow { steps } if steps.len() == 1 => tr("Flusso di 1 passaggio", "Flow of 1 step").into(),
        Action::Flow { steps } => tf!("Flusso di {} passaggi", "Flow of {} steps", steps.len()),
        Action::Wait { ms } => tf!("Aspetta {} secondi", "Waits {} seconds", f64::from(*ms) / 1000.0),
        Action::Toggle { turn_on, turn_off, .. } => {
            let or_nothing = |a: &Action| Some(describe(profile, a)).filter(|d| !d.is_empty()).unwrap_or_else(|| tr("niente", "nothing").into());
            tf!("Interruttore: {} / {}", "Toggle: {} / {}", or_nothing(turn_on), or_nothing(turn_off))
        }
        Action::SwitchProfile { profile } => tf!("Passa al profilo «{profile}»", "Goes to profile «{profile}»"),
        Action::Brightness { value: Some(value), .. } => tf!("Luminosità al {value}%", "Brightness to {value}%"),
        Action::Brightness { change, .. } => tf!("Luminosità {change:+}", "Brightness {change:+}"),
        Action::ScreenOff => tr("Spegne i display", "Turns the displays off").into(),
        Action::OpenApp { path, name, .. } if path.is_empty() && name.is_empty() => tr("App da scegliere", "App to choose").into(),
        Action::OpenApp { path, name, .. } => tf!("Apre {}", "Opens {}", if name.is_empty() { path } else { name }),
        Action::OpenUrl { url, new_window } => tf!("Apre {url}{}", "Opens {url}{}", if *new_window { tr(" in una finestra nuova", " in a new window") } else { "" }),
        Action::Window { op, path, name, front } => {
            let what = match op {
                WindowOp::Minimize => tr("Riduce a icona", "Minimises"),
                WindowOp::Maximize => tr("Ingrandisce", "Maximises"),
                WindowOp::Restore => tr("Riporta alla grandezza normale", "Restores the normal size of"),
                WindowOp::ToggleMaximize => tr("Ingrandisce o riporta alla grandezza normale", "Maximises or restores"),
                WindowOp::Close => tr("Chiude", "Closes"),
                WindowOp::CloseApp => tr("Chiude tutte le finestre di", "Closes all the windows of"),
            };
            match (path.is_empty(), name.is_empty()) {
                (true, _) if *front && *op == WindowOp::CloseApp => tr("Chiude tutte le finestre del programma in primo piano", "Closes all the windows of the program in front").into(),
                (true, _) if *front => tf!("{what} la finestra in primo piano", "{what} the foreground window"),
                (true, _) if *op == WindowOp::CloseApp => tr("Chiude tutte le finestre dell'app", "Closes all the windows of the app").into(),
                (true, _) => tf!("{what} la finestra dell'app", "{what} the app's window"),
                (false, true) => format!("{what} {path}"),
                (false, false) => tf!("{what} «{name}»", "{what} «{name}»"),
            }
        }
        Action::Mouse { op, amount, x, y } => match op {
            MouseOp::Click => tr("Clic sinistro del mouse", "Left mouse click").into(),
            MouseOp::RightClick => tr("Clic destro del mouse", "Right mouse click").into(),
            MouseOp::MiddleClick => tr("Clic centrale del mouse", "Middle mouse click").into(),
            MouseOp::DoubleClick => tr("Doppio clic del mouse", "Double mouse click").into(),
            MouseOp::WheelUp => tf!("Rotella del mouse su di {amount}", "Mouse wheel up by {amount}"),
            MouseOp::WheelDown => tf!("Rotella del mouse giù di {amount}", "Mouse wheel down by {amount}"),
            MouseOp::Move => tf!("Sposta il mouse di {x}, {y}", "Moves the mouse by {x}, {y}"),
        },
        Action::Hotkey { keys } => tf!("Scorciatoia {}", "Shortcut {}", keys.join(" + ")),
        Action::Text { enter: true, paste: true, .. } => tr("Incolla un testo e preme Invio", "Pastes a text and presses Enter").into(),
        Action::Text { paste: true, .. } => tr("Incolla un testo", "Pastes a text").into(),
        Action::Text { enter: true, .. } => tr("Scrive un testo e preme Invio", "Types a text and presses Enter").into(),
        Action::Text { .. } => tr("Scrive un testo", "Types a text").into(),
        Action::Password { secret, .. } if secret.is_empty() => tr("Password da impostare", "Password to set").into(),
        Action::Password { enter: true, .. } => tr("Scrive la password e preme Invio", "Types the password and presses Enter").into(),
        Action::Password { .. } => tr("Scrive la password", "Types the password").into(),
        Action::Media { key } => tf!("Tasto multimediale: {}", "Media key: {}", media_name(key)),
        Action::Mute => tr("Muto", "Mute").into(),
        Action::WebRequest { url, .. } if crate::web::blank(url) => tr("Indirizzo da scrivere", "Address to write").into(),
        Action::WebRequest { method, url, .. } => tf!("{} a {}", "{} to {}", if *method == crate::web::Method::Post { "POST" } else { "GET" }, crate::web::host(url)),
        Action::ServerStatus { url, .. } if crate::web::blank(url) => tr("Indirizzo da scrivere", "Address to write").into(),
        Action::ServerStatus { url, .. } => tf!("Controlla {} ogni 30 secondi", "Checks {} every 30 seconds", crate::web::host(url)),
        Action::PcStatus { metric } => {
            let what = match metric {
                crate::pcstats::Metric::Cpu => tr("il processore", "the processor"),
                crate::pcstats::Metric::Ram => tr("la memoria", "the memory"),
                crate::pcstats::Metric::Disk => tr("il disco", "the disk"),
                crate::pcstats::Metric::Network => tr("la rete", "the network"),
            };
            tf!("Mostra {what}; premuto apre Gestione attività", "Shows {what}; pressed it opens Task Manager")
        }
        Action::Microphone => tr("Muta o riattiva il microfono", "Mutes or unmutes the microphone").into(),
        Action::SwitchAudioOutput { outputs, .. } if outputs.is_empty() => tr("Passa alla prossima uscita audio", "Switches to the next audio output").into(),
        Action::OpenMixer => tr("Apre il mixer del volume", "Opens the volume mixer").into(),
        Action::OpenTaskManager => tr("Apre Gestione attività", "Opens Task Manager").into(),
        Action::OpenSettings { page } => tf!("Apre le impostazioni: {}", "Opens the settings: {}", page.name()),
        Action::SwitchAudioOutput { outputs, .. } => tf!("Passa alla prossima delle {} uscite audio scelte", "Switches to the next of the {} chosen audio outputs", outputs.len()),
        Action::PlaySound { file, .. } if file.is_empty() => tr("Suono da scegliere", "Sound to choose").into(),
        Action::PlaySound { file, repeat, .. } => {
            let name = file.rsplit(['\\', '/']).next().unwrap_or(file);
            tf!("Riproduce {name}{}", "Plays {name}{}", if *repeat { tr(" in ripetizione", " on repeat") } else { "" })
        }
        Action::StopSounds => tr("Ferma i suoni", "Stops the sounds").into(),
    }
}

fn media_name(key: &str) -> &str {
    match key {
        "play_pause" => tr("Play/Pausa", "Play/Pause"),
        "next" => tr("brano successivo", "next track"),
        "previous" => tr("brano precedente", "previous track"),
        "stop" => "stop",
        "volume_up" => tr("volume su", "volume up"),
        "volume_down" => tr("volume giù", "volume down"),
        "mute" => tr("muto", "mute"),
        other => other,
    }
}

fn describe_rotation(profile: &Profile, rotate: &Rotate) -> String {
    match rotate {
        Rotate::Actions { left, right } if scrolls(left, right) => tr("Gira: scorre la pagina", "Turn: scrolls the page").into(),
        Rotate::Actions { left, right } if **left == Action::None && **right == Action::None => tr("Gira: azioni da scegliere", "Turn: actions to choose").into(),
        Rotate::Actions { left, right } => {
            let side = |a: &Action| if *a == Action::None { tr("niente", "nothing").to_string() } else { describe(profile, a) };
            tf!("A sinistra: {}. A destra: {}", "Left: {}. Right: {}", side(left), side(right))
        }
        Rotate::None => tr("La rotazione non fa niente", "Turning does nothing").into(),
        Rotate::VolumeMaster => tr("Gira: volume generale", "Turn: master volume").into(),
        Rotate::VolumeApp { apps } if apps.is_empty() => tr("Gira: nessuna app scelta", "Turn: no app chosen").into(),
        Rotate::VolumeApp { apps } => {
            tf!("Gira: volume di {}", "Turn: volume of {}", apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "))
        }
        Rotate::Brightness => tr("Gira: luminosità dei display", "Turn: display brightness").into(),
    }
}

fn picture(renderer: &Renderer, name: Option<&str>) -> (Option<String>, bool) {
    match name.and_then(|n| renderer.picture(n)) {
        Some(p) => (Some(p.uri().to_string()), p.tile),
        None => (None, false),
    }
}

/// La coppia che fa scorrere come la rotella del mouse.
fn scrolls(left: &Action, right: &Action) -> bool {
    matches!(left, Action::Mouse { op: MouseOp::WheelUp, .. }) && matches!(right, Action::Mouse { op: MouseOp::WheelDown, .. })
}

/// Icona e colore del cerchio al centro di una manopola.
pub fn knob_look(rotate: &Rotate) -> (&'static str, &'static str) {
    match rotate {
        Rotate::VolumeMaster => ("speaker", "#363B49"),
        Rotate::VolumeApp { apps } => match apps.first().map(|a| a.name.to_lowercase()) {
            Some(a) if a.contains("spotify") => ("spotify", "#1DB954"),
            Some(a) if a.contains("discord") => ("discord", "#5865F2"),
            _ => ("sliders", "#1F6B45"),
        },
        Rotate::Brightness => ("sun", "#8A6A1F"),
        Rotate::None => ("press", "#2B2F38"),
        Rotate::Actions { left, right } if scrolls(left, right) => ("scroll", "#2B3140"),
        Rotate::Actions { left, .. } => match **left {
            Action::Media { .. } => ("playpause", "#2B3140"),
            Action::PagePrevious | Action::PageNext => ("pages", "#2B3140"),
            Action::Hotkey { .. } => ("shortcut", "#2B3140"),
            Action::Brightness { .. } => ("sun", "#8A6A1F"),
            _ => ("switch", "#2B3140"),
        },
    }
}

fn data_uri(image: &image::RgbImage) -> String {
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).expect("PNG in memoria");
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_symbol_can_be_hidden() {
        let mut key = Key { action: Action::OpenFolder { folder: "a".into() }, ..Default::default() };
        assert!(overlay_for(Some(&key), 0, 1, false, &Default::default()).folder_badge);
        key.hide_badge = true;
        assert!(!overlay_for(Some(&key), 0, 1, false, &Default::default()).folder_badge);
    }

    #[test]
    fn descrive_la_schermata_e_le_cartelle() {
        let lib = crate::example::library();
        let mut nav = Nav::new(&lib);
        let renderer = Renderer::new("images");
        let s = screen(&lib, &nav, &renderer, false, Default::default(), &Default::default());
        assert_eq!((s.keys.len(), s.buttons.len(), s.knobs.len()), (6, 3, 3));
        assert!(s.keys[0].image.starts_with("data:image/png;base64,"));
        assert_eq!(s.profiles.len(), 2);
        nav.apply(&lib, &Action::OpenFolder { folder: "dev".into() });
        let s = screen(&lib, &nav, &renderer, false, Default::default(), &Default::default());
        assert_eq!(s.folders, vec![OpenedFolder { id: "dev".into(), page: 0, name: "Dev".into() }]);
        assert_eq!(s.keys[0].title, "Indietro");
    }

    #[test]
    fn a_page_says_when_it_has_no_room_left() {
        let mut lib = crate::example::library();
        let nav = Nav::new(&lib);
        let renderer = Renderer::new("images");
        let full = |lib: &Library| screen(lib, &nav, &renderer, false, Default::default(), &Default::default()).full_pages;
        for page in &mut lib.profiles[0].pages {
            page.keys[2] = None;
        }
        assert!(full(&lib).is_empty());
        lib.profiles[0].pages[1].keys = std::array::from_fn(|_| Some(Key::default()));
        assert_eq!(full(&lib), vec![1]);
    }

    #[test]
    fn inside_a_folder_the_page_behind_it_says_when_it_has_no_room_left() {
        let mut lib = crate::example::library();
        let mut nav = Nav::new(&lib);
        let renderer = Renderer::new("images");
        let full = |lib: &Library, nav: &Nav| screen(lib, nav, &renderer, false, Default::default(), &Default::default()).outside_full;
        let id = nav.profile.clone();
        let profile = lib.profiles.iter_mut().find(|p| p.id == id).unwrap();
        profile.pages[0].keys = std::array::from_fn(|_| Some(Key::default()));
        profile.pages[1].keys[3] = None;
        profile.folders.get_mut("dev").unwrap().pages[0].keys[5] = None;
        assert!(!full(&lib, &nav), "fuori dalle cartelle non c'è da dove uscire");
        let open = |id: &str| crate::nav::FolderAt { id: id.into(), page: 0 };
        nav.folders = vec![open("dev")];
        assert!(full(&lib, &nav));
        nav.page = 1;
        assert!(!full(&lib, &nav));
        // da una cartella dentro un'altra si torna in quella
        nav.page = 0;
        nav.folders.push(open("discord"));
        assert!(!full(&lib, &nav));
    }

    #[test]
    fn a_folder_says_when_it_has_no_room_left() {
        let mut lib = crate::example::library();
        let nav = Nav::new(&lib);
        let renderer = Renderer::new("images");
        let full = |lib: &Library| {
            let s = screen(lib, &nav, &renderer, false, Default::default(), &Default::default());
            s.keys.iter().find(|k| k.folder.as_deref() == Some("dev")).map(|k| k.folder_room)
        };
        lib.profiles[0].folders.get_mut("dev").unwrap().pages[0].keys[5] = None;
        assert_eq!(full(&lib), Some(Room::Free));
        for key in &mut lib.profiles[0].folders.get_mut("dev").unwrap().pages[0].keys {
            key.get_or_insert_with(Default::default);
        }
        assert_eq!(full(&lib), Some(Room::NewPage));
        // una pagina con un posto basta
        lib.profiles[0].folders.get_mut("dev").unwrap().pages.push(Default::default());
        assert_eq!(full(&lib), Some(Room::Free));
    }

    #[test]
    fn inside_a_folder_the_thumbnails_are_its_pages() {
        let mut lib = crate::example::library();
        let mut nav = Nav::new(&lib);
        let index = lib.profiles.iter().position(|p| p.id == nav.profile).unwrap();
        let full = crate::model::FolderPage { keys: std::array::from_fn(|_| Some(Key { color: Some("#5865f2".into()), ..Default::default() })), wall: None };
        lib.profiles[index].folders.get_mut("dev").unwrap().pages.push(full);
        nav.folders = vec![crate::nav::FolderAt { id: "dev".into(), page: 1 }];
        let s = screen(&lib, &nav, &Renderer::new("images"), false, Default::default(), &Default::default());
        assert_eq!((s.page_colors.len(), s.page_colors[1][0].as_str()), (2, "#5865F2"));
        assert!(s.full_pages.contains(&1));
        // la pagina e il numero di pagine restano quelli del profilo, per «Vai alla pagina»
        assert_eq!((s.page, s.pages), (0, lib.profiles[index].pages.len()));
        assert_eq!(s.location.folder, Some(crate::nav::FolderAt { id: "dev".into(), page: 1 }));
        assert_eq!((s.folders[0].page, s.keys[0].color.as_deref()), (1, Some("#5865f2")));
    }

    #[test]
    fn miniature_con_i_colori_di_ogni_pagina() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-miniature-{}", std::process::id()));
        // un logo: disco rosso con un riquadro bianco dentro, su fondo trasparente
        let logo = image::RgbaImage::from_fn(64, 64, |x, y| match (x as i32 - 32, y as i32 - 32) {
            (dx, dy) if dx.abs() < 8 && dy.abs() < 8 => image::Rgba([255, 255, 255, 255]),
            (dx, dy) if dx * dx + dy * dy < 900 => image::Rgba([220, 20, 20, 255]),
            _ => image::Rgba([0, 0, 0, 0]),
        });
        let mut png = Cursor::new(Vec::new());
        logo.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let name = crate::import::import(&dir, png.get_ref()).unwrap();

        let mut lib = crate::example::library();
        let mut page = crate::model::Page::default();
        page.keys[0] = Some(Key { color: Some("#5865f2".into()), ..Default::default() });
        page.keys[1] = Some(Key { icon: Some("folder".into()), ..Default::default() });
        page.keys[2] = Some(Key { image: Some(name), ..Default::default() });
        page.keys[3] = Some(Key { image: Some("manca.png".into()), ..Default::default() });
        let nav = Nav::new(&lib);
        let index = lib.profiles.iter().position(|p| p.id == nav.current_profile(&lib).unwrap().id).unwrap();
        lib.profiles[index].pages.push(page);

        let s = screen(&lib, &nav, &Renderer::new(&dir), false, Default::default(), &Default::default());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(s.page_colors.len(), s.pages);
        let colors = s.page_colors.last().unwrap();
        assert_eq!(colors[0], "#5865F2");
        assert_eq!(colors[1], "#1E2230");
        let red = u32::from_str_radix(&colors[2][1..], 16).unwrap();
        assert!(red >> 16 > 200 && (red >> 8 & 0xFF) < 60, "il logo deve restare rosso: {}", colors[2]);
        assert_eq!(colors[3], "#1E2230");
        assert_eq!((colors[4].as_str(), colors[5].as_str()), ("#000000", "#000000"));
    }
}
