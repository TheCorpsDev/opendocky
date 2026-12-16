//! Quello che la finestra deve mostrare: le stesse immagini dei tasti inviate al dispositivo
//! (solo più grandi) e i nomi di tasti tondi e manopole.

use std::collections::BTreeSet;
use std::io::Cursor;

use base64::Engine;
use serde::Serialize;

use crate::{
    plugins::{self, DiscordOp},
    edit::Location,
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
    pub check_updates: bool,
    pub screensaver: Screensaver,
    pub screensaver_minutes: u16,
    pub orbital_url: String,
    /// Indirizzo e chiave ci sono; la chiave non arriva mai alla finestra.
    pub orbital_connected: bool,
    /// I plugin spenti.
    pub plugins_off: Vec<String>,
    pub discord_mute: Vec<String>,
    pub discord_deafen: Vec<String>,
    pub discord_camera: Vec<String>,
    pub page: usize,
    pub pages: usize,
    /// Per ogni pagina i colori dei suoi 6 tasti, in ordine di lettura.
    pub page_colors: Vec<Vec<String>>,
    /// Lo sfondo unico di quello che si vede.
    pub wall: Option<String>,
    /// Nomi delle cartelle aperte, dalla più esterna.
    pub folders: Vec<String>,
    /// I loro id, per tornare indietro dalla finestra.
    pub folder_ids: Vec<String>,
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

pub fn screen(library: &Library, nav: &Nav, renderer: &Renderer, dark: bool, lit: [bool; LCD_KEYS]) -> Screen {
    let Some(profile) = nav.current_profile(library) else { return Screen::default() };

    let keys = nav
        .keys(library)
        .iter()
        .enumerate()
        .map(|(i, key)| {
            let mut overlay = overlay_for(*key, nav.page, profile.pages.len(), lit[i], &library.settings.plugins_off);
            overlay.wall = nav.wall(library).map(|wall| (wall.to_string(), i));
            let image = renderer.key(*key, &overlay, PREVIEW_SIZE);
            key_view(profile, *key, data_uri(&image))
        })
        .collect();

    let overrides = match nav.folders.last().and_then(|id| profile.folders.get(id)) {
        Some(folder) => Some(&folder.overrides),
        None => profile.pages.get(nav.page).map(|p| &p.overrides),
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
        check_updates: library.settings.check_updates,
        screensaver: library.settings.screensaver.clone(),
        screensaver_minutes: library.settings.screensaver_minutes,
        orbital_url: library.settings.orbital_url.clone(),
        orbital_connected: !library.settings.orbital_url.is_empty() && !library.settings.orbital_key.is_empty(),
        plugins_off: library.settings.plugins_off.iter().cloned().collect(),
        discord_mute: library.settings.discord_mute.clone(),
        discord_deafen: library.settings.discord_deafen.clone(),
        discord_camera: library.settings.discord_camera.clone(),
        profiles: library
            .profiles
            .iter()
            .map(|p| ProfileEntry { id: p.id.clone(), name: p.name.clone(), app: p.app.clone(), app_name: p.app_name.clone(), auto: p.app.is_some() && !p.auto_off, pages: p.pages.len(), icon: p.icon.clone(), image: picture(renderer, p.image.as_deref()).0 })
            .collect(),
        page: nav.page,
        pages: profile.pages.len(),
        page_colors: profile
            .pages
            .iter()
            .map(|p| {
                let color = |(i, key): (usize, &Option<Key>)| {
                    // solo un'immagine a tutto tasto copre lo sfondo unico
                    let covered = key.as_ref().is_some_and(|k| k.image.is_some() && k.image_fit == ImageFit::Fill);
                    p.wall.as_deref().filter(|_| !covered).and_then(|wall| renderer.wall_swatch(wall, i)).unwrap_or_else(|| renderer.swatch(key.as_ref()))
                };
                p.keys.iter().enumerate().map(color).collect()
            })
            .collect(),
        wall: nav.wall(library).map(Into::into),
        folders: nav.folders.iter().filter_map(|id| profile.folders.get(id)).map(|f| f.name.clone()).collect(),
        folder_ids: nav.folders.clone(),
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
            format!("Apre la cartella «{}»", profile.folders.get(folder).map_or(folder, |f| &f.name))
        }
        Action::Back => "Torna indietro".into(),
        Action::PagePrevious => "Pagina precedente".into(),
        Action::PageNext => "Pagina successiva".into(),
        Action::PageGoto { page } => format!("Va alla pagina {page}"),
        Action::PageIndicator => "Mostra a che pagina sei".into(),
        Action::Clock => "Mostra l'ora e la data".into(),
        Action::NowPlaying { .. } => "Mostra il brano in ascolto; play/pausa".into(),
        Action::Claude => "Mostra le sessioni di Claude Code".into(),
        Action::Discord { op: DiscordOp::Mute } => "Discord: muto".into(),
        Action::Discord { op: DiscordOp::Deafen } => "Discord: audio".into(),
        Action::Discord { op: DiscordOp::Camera } => "Discord: webcam".into(),
        Action::Spotify { op, .. } => match op {
            spotify::Op::Shuffle => "Spotify: casuale",
            spotify::Op::Repeat => "Spotify: ripeti",
            spotify::Op::Like => "Spotify: mi piace",
            spotify::Op::Forward => "Spotify: avanti di 15 secondi",
            spotify::Op::Back => "Spotify: indietro di 15 secondi",
            spotify::Op::Open => "Spotify: apre una playlist",
            spotify::Op::Playlists => "Spotify: le mie playlist",
        }
        .into(),
        Action::Orbital { show } => match show {
            Count::PullRequests => "Orbital: PR aperte",
            Count::Checks => "Orbital: controlli falliti",
            Count::Dependabot => "Orbital: PR di Dependabot",
            Count::Tasks => "Orbital: task da fare",
        }
        .into(),
        Action::Flow { steps } if steps.len() == 1 => "Flusso di 1 passaggio".into(),
        Action::Flow { steps } => format!("Flusso di {} passaggi", steps.len()),
        Action::Wait { ms } => format!("Aspetta {} secondi", f64::from(*ms) / 1000.0),
        Action::Toggle { turn_on, turn_off, .. } => {
            let or_nothing = |a: &Action| Some(describe(profile, a)).filter(|d| !d.is_empty()).unwrap_or_else(|| "niente".into());
            format!("Interruttore: {} / {}", or_nothing(turn_on), or_nothing(turn_off))
        }
        Action::SwitchProfile { profile } => format!("Passa al profilo «{profile}»"),
        Action::Brightness { value: Some(value), .. } => format!("Luminosità al {value}%"),
        Action::Brightness { change, .. } => format!("Luminosità {change:+}"),
        Action::ScreenOff => "Spegne i display".into(),
        Action::OpenApp { path, name } if path.is_empty() && name.is_empty() => "App da scegliere".into(),
        Action::OpenApp { path, name } => format!("Apre {}", if name.is_empty() { path } else { name }),
        Action::OpenUrl { url, new_window } => format!("Apre {url}{}", if *new_window { " in una finestra nuova" } else { "" }),
        Action::Window { op, path, name, front } => {
            let what = match op {
                WindowOp::Minimize => "Riduce a icona",
                WindowOp::Maximize => "Ingrandisce",
                WindowOp::Restore => "Riporta alla grandezza normale",
                WindowOp::ToggleMaximize => "Ingrandisce o riporta alla grandezza normale",
                WindowOp::Close => "Chiude",
                WindowOp::CloseApp => "Chiude tutte le finestre di",
            };
            match (path.is_empty(), name.is_empty()) {
                (true, _) if *front && *op == WindowOp::CloseApp => "Chiude tutte le finestre del programma in primo piano".into(),
                (true, _) if *front => format!("{what} la finestra in primo piano"),
                (true, _) if *op == WindowOp::CloseApp => "Chiude tutte le finestre dell'app".into(),
                (true, _) => format!("{what} la finestra dell'app"),
                (false, true) => format!("{what} {path}"),
                (false, false) => format!("{what} «{name}»"),
            }
        }
        Action::Mouse { op, amount, x, y } => match op {
            MouseOp::Click => "Clic sinistro del mouse".into(),
            MouseOp::RightClick => "Clic destro del mouse".into(),
            MouseOp::MiddleClick => "Clic centrale del mouse".into(),
            MouseOp::DoubleClick => "Doppio clic del mouse".into(),
            MouseOp::WheelUp => format!("Rotella del mouse su di {amount}"),
            MouseOp::WheelDown => format!("Rotella del mouse giù di {amount}"),
            MouseOp::Move => format!("Sposta il mouse di {x}, {y}"),
        },
        Action::Hotkey { keys } => format!("Scorciatoia {}", keys.join(" + ")),
        Action::Text { enter: true, paste: true, .. } => "Incolla un testo e preme Invio".into(),
        Action::Text { paste: true, .. } => "Incolla un testo".into(),
        Action::Text { enter: true, .. } => "Scrive un testo e preme Invio".into(),
        Action::Text { .. } => "Scrive un testo".into(),
        Action::Password { secret, .. } if secret.is_empty() => "Password da impostare".into(),
        Action::Password { enter: true, .. } => "Scrive la password e preme Invio".into(),
        Action::Password { .. } => "Scrive la password".into(),
        Action::Media { key } => format!("Tasto multimediale: {}", media_name(key)),
        Action::Mute => "Muto".into(),
        Action::Microphone => "Muta o riattiva il microfono".into(),
        Action::SwitchAudioOutput { outputs, .. } if outputs.is_empty() => "Passa alla prossima uscita audio".into(),
        Action::OpenMixer => "Apre il mixer del volume".into(),
        Action::OpenSettings { page } => format!("Apre le impostazioni: {}", page.name()),
        Action::SwitchAudioOutput { outputs, .. } => format!("Passa alla prossima delle {} uscite audio scelte", outputs.len()),
        Action::PlaySound { file, .. } if file.is_empty() => "Suono da scegliere".into(),
        Action::PlaySound { file, repeat, .. } => {
            let name = file.rsplit(['\\', '/']).next().unwrap_or(file);
            format!("Riproduce {name}{}", if *repeat { " in ripetizione" } else { "" })
        }
        Action::StopSounds => "Ferma i suoni".into(),
    }
}

fn media_name(key: &str) -> &str {
    match key {
        "play_pause" => "Play/Pausa",
        "next" => "brano successivo",
        "previous" => "brano precedente",
        "stop" => "stop",
        "volume_up" => "volume su",
        "volume_down" => "volume giù",
        "mute" => "muto",
        other => other,
    }
}

fn describe_rotation(profile: &Profile, rotate: &Rotate) -> String {
    match rotate {
        Rotate::Actions { left, right } if scrolls(left, right) => "Gira: scorre la pagina".into(),
        Rotate::Actions { left, right } if **left == Action::None && **right == Action::None => "Gira: azioni da scegliere".into(),
        Rotate::Actions { left, right } => {
            let side = |a: &Action| if *a == Action::None { "niente".to_string() } else { describe(profile, a) };
            format!("A sinistra: {}. A destra: {}", side(left), side(right))
        }
        Rotate::None => "La rotazione non fa niente".into(),
        Rotate::VolumeMaster => "Gira: volume generale".into(),
        Rotate::VolumeApp { apps } if apps.is_empty() => "Gira: nessuna app scelta".into(),
        Rotate::VolumeApp { apps } => {
            format!("Gira: volume di {}", apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "))
        }
        Rotate::Brightness => "Gira: luminosità dei display".into(),
    }
}

fn picture(renderer: &Renderer, name: Option<&str>) -> (Option<String>, bool) {
    match name.and_then(|n| renderer.picture(n)) {
        Some(p) => (Some(p.uri), p.tile),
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
        let s = screen(&lib, &nav, &renderer, false, Default::default());
        assert_eq!((s.keys.len(), s.buttons.len(), s.knobs.len()), (6, 3, 3));
        assert!(s.keys[0].image.starts_with("data:image/png;base64,"));
        assert_eq!(s.profiles.len(), 2);
        nav.apply(&lib, &Action::OpenFolder { folder: "dev".into() });
        let s = screen(&lib, &nav, &renderer, false, Default::default());
        assert_eq!(s.folders, vec!["Dev".to_string()]);
        assert_eq!(s.keys[0].title, "Indietro");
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

        let s = screen(&lib, &nav, &Renderer::new(&dir), false, Default::default());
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
