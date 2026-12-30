//! Profili di esempio, usati al primo avvio e nei test. Ricalcano il profilo
//! "WINDOWS Controllo" in uso nel software Ajazz.

use crate::{
    model::{Action, Button, Folder, FolderPage, Key, Knob, Page, Profile, Rotate, Settings, SCHEMA},
    store::Library,
};

fn key(title: &str, icon: &str, color: &str, action: Action) -> Option<Key> {
    Some(Key {
        title: title.into(),
        icon: Some(icon.into()),
        color: Some(color.into()),
        action,
        ..Default::default()
    })
}

fn folder(title: &str, icon: &str, color: &str, id: &str) -> Option<Key> {
    key(title, icon, color, Action::OpenFolder { folder: id.into() })
}

fn back() -> Option<Key> {
    key("Indietro", "back", "#2A2D36", Action::Back)
}

fn url(title: &str, icon: &str, color: &str, url: &str) -> Option<Key> {
    key(title, icon, color, Action::OpenUrl { url: url.into(), new_window: false })
}

fn app(title: &str, icon: &str, color: &str, path: &str) -> Option<Key> {
    key(title, icon, color, Action::OpenApp { path: path.into(), name: String::new(), show_running: false })
}

fn hotkey(title: &str, icon: &str, color: &str, keys: &[&str]) -> Option<Key> {
    key(title, icon, color, Action::Hotkey { keys: keys.iter().map(|k| k.to_string()).collect() })
}

fn media(title: &str, icon: &str, media: &str) -> Button {
    Button {
        title: title.into(),
        icon: Some(icon.into()),
        press: Action::Media { key: media.into() },
        ..Default::default()
    }
}

fn knob(title: &str, rotate: Rotate) -> Knob {
    Knob { title: title.into(), rotate, press: Action::Mute, ..Default::default() }
}

fn folder_of(name: &str, keys: [Option<Key>; 6]) -> Folder {
    Folder { name: name.into(), pages: vec![FolderPage { keys, wall: None }], ..Default::default() }
}

fn page(keys: [Option<Key>; 6]) -> Page {
    Page { keys, ..Default::default() }
}

fn controls() -> ([Button; 3], [Knob; 3]) {
    let apps = |list: &[&str]| Rotate::VolumeApp { apps: list.iter().map(|&a| a.into()).collect() };
    (
        [
            media("Precedente", "prev", "previous"),
            media("Play/Pausa", "playpause", "play_pause"),
            media("Successivo", "next", "next"),
        ],
        [
            knob("Master", Rotate::VolumeMaster),
            knob("Spotify", apps(&["Spotify", "chrome"])),
            knob("Discord", apps(&["Discord"])),
        ],
    )
}

fn windows() -> Profile {
    let (buttons, knobs) = controls();

    let mut gestures = key("Gesti", "press", "#6B3FA0", Action::Media { key: "play_pause".into() });
    if let Some(k) = gestures.as_mut() {
        k.hold = Some(Action::PageGoto { page: 1 });
        k.double = Some(Action::Brightness { change: 20, value: None });
    }

    Profile {
        schema: SCHEMA,
        id: "windows".into(),
        name: "Windows".into(),
        app: None,
        app_name: None,
        auto_off: false,
        icon: None,
        image: None,
        pages: vec![
            page([
                folder("Terminale", "terminal", "#1C2B4A", "terminale"),
                folder("Discord", "discord", "#5865F2", "discord"),
                folder("Streaming", "film", "#7A0A10", "streaming"),
                app("Spotify", "spotify", "#12633F", "spotify"),
                key("Avanti", "pagenext", "#2B3140", Action::PageNext),
                folder("Dev", "code", "#C9702E", "dev"),
            ]),
            page([
                app("Calcolatr.", "calc", "#2B3140", "calc.exe"),
                key("Avanti", "pagenext", "#2B3140", Action::PageNext),
                key("Luce -", "moon", "#2B2F55", Action::Brightness { change: -20, value: None }),
                key("Luce +", "sun", "#8A6A1F", Action::Brightness { change: 20, value: None }),
                key("Spegni", "power", "#14171D", Action::ScreenOff),
                key("Musica", "music", "#3A2E6B", Action::SwitchProfile { profile: "musica".into() }),
            ]),
            page([
                gestures,
                None,
                None,
                key("Pagina 1", "list", "#2B3140", Action::PageGoto { page: 1 }),
                None,
                None,
            ]),
        ],
        folders: [
            (
                "terminale",
                folder_of("Terminale", [
                    back(),
                    app("SSH", "terminal", "#1C2B4A", "wt.exe"),
                    url("WUD", "refresh", "#1B2433", "https://github.com/getwud/wud"),
                    app("Docker", "box", "#0E3A5C", "docker"),
                    None,
                    None,
                ]),
            ),
            (
                "discord",
                folder_of("Discord", [
                    back(),
                    app("Discord", "discord", "#5865F2", "discord"),
                    hotkey("Webcam", "camera", "#2E5C8A", &["Ctrl", "Shift", "V"]),
                    hotkey("Microfono", "mic", "#1E7A4E", &["Ctrl", "Shift", "M"]),
                    hotkey("Audio", "headphones", "#2A6F6A", &["Ctrl", "Shift", "D"]),
                    hotkey("Overlay", "layers", "#6B3FA0", &["Shift", "Tab"]),
                ]),
            ),
            (
                "streaming",
                folder_of("Streaming", [
                    back(),
                    url("Netflix", "film", "#B20710", "https://www.netflix.com"),
                    url("Disney+", "spark", "#0E3B70", "https://www.disneyplus.com"),
                    url("Prime", "play", "#1A73C9", "https://www.primevideo.com"),
                    url("YouTube", "play", "#D9201C", "https://www.youtube.com"),
                    None,
                ]),
            ),
            (
                "dev",
                folder_of("Dev", [
                    back(),
                    app("Linux", "terminal", "#2A2A2A", "wsl.exe"),
                    url("Claude", "claude", "#C2603C", "https://claude.ai"),
                    url("GitHub", "branch", "#161B22", "https://github.com"),
                    url("Orbital", "orbital", "#2440C9", "https://github.com"),
                    url("VPS", "server", "#13502F", "https://github.com"),
                ]),
            ),
        ]
        .into_iter()
        .map(|(id, f)| (id.to_string(), f))
        .collect(),
        buttons,
        knobs,
    }
}

fn music() -> Profile {
    let (buttons, knobs) = controls();
    Profile {
        schema: SCHEMA,
        id: "musica".into(),
        name: "Musica".into(),
        app: Some("Spotify.exe".into()),
        app_name: None,
        auto_off: false,
        icon: None,
        image: None,
        pages: vec![page([
            key("Windows", "monitor", "#2B3140", Action::SwitchProfile { profile: "windows".into() }),
            app("Spotify", "spotify", "#12633F", "spotify"),
            key("Playlist", "list", "#1F6B45", Action::None),
            key("Mi piace", "heart", "#7A1F3D", Action::None),
            None,
            None,
        ])],
        folders: Default::default(),
        buttons,
        knobs,
    }
}

/// Gli esempi nella lingua in uso.
pub fn library() -> Library {
    library_in(crate::lang::english())
}

/// Gli esempi in italiano o in inglese: cambiano solo i nomi che si leggono.
pub fn library_in(english: bool) -> Library {
    let mut library = Library {
        settings: Settings { active_profile: "windows".into(), ..Default::default() },
        profiles: vec![windows(), music()],
    };
    if english {
        library.profiles.iter_mut().for_each(to_english);
    }
    library
}

/// I nomi inglesi di quello che negli esempi è scritto in italiano (gli id restano quelli).
const ENGLISH: [(&str, &str); 15] = [
    ("Indietro", "Back"),
    ("Precedente", "Previous"),
    ("Play/Pausa", "Play/Pause"),
    ("Successivo", "Next"),
    ("Gesti", "Gestures"),
    ("Terminale", "Terminal"),
    ("Avanti", "Next"),
    ("Calcolatr.", "Calculator"),
    ("Luce -", "Light -"),
    ("Luce +", "Light +"),
    ("Spegni", "Off"),
    ("Musica", "Music"),
    ("Pagina 1", "Page 1"),
    ("Microfono", "Mic"),
    ("Mi piace", "Like"),
];

fn to_english(profile: &mut Profile) {
    let rename = |name: &mut String| {
        let found = ENGLISH.iter().find(|(italian, _)| italian == name);
        if let Some((_, english)) = found {
            *name = (*english).into();
        }
    };
    rename(&mut profile.name);
    let keys = profile.pages.iter_mut().flat_map(|p| p.keys.iter_mut());
    keys.flatten().for_each(|k| rename(&mut k.title));
    for folder in profile.folders.values_mut() {
        rename(&mut folder.name);
        folder.pages.iter_mut().flat_map(|p| p.keys.iter_mut()).flatten().for_each(|k| rename(&mut k.title));
    }
    profile.buttons.iter_mut().for_each(|b| rename(&mut b.title));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::Nav;

    /// Dalla prima pagina si arriva a tutte le altre premendo i tasti, e si torna indietro.
    #[test]
    fn tutte_le_pagine_sono_raggiungibili_dai_tasti() {
        let lib = library();
        for profile in &lib.profiles {
            let go = |from: usize| -> Vec<usize> {
                let mut nav = Nav { profile: profile.id.clone(), page: from, folders: vec![] };
                nav.keys(&lib)
                    .iter()
                    .flatten()
                    .filter(|k| matches!(k.action, Action::PageNext | Action::PagePrevious | Action::PageGoto { .. }))
                    .map(|k| {
                        nav.page = from;
                        nav.apply(&lib, &k.action);
                        nav.page
                    })
                    .collect()
            };
            let reachable = |start: usize| {
                let mut seen = vec![start];
                let mut i = 0;
                while i < seen.len() {
                    for next in go(seen[i]) {
                        if !seen.contains(&next) {
                            seen.push(next);
                        }
                    }
                    i += 1;
                }
                seen
            };
            for page in 0..profile.pages.len() {
                assert!(reachable(0).contains(&page), "{}: pagina {} irraggiungibile", profile.name, page + 1);
                assert!(reachable(page).contains(&0), "{}: da pagina {} non si torna", profile.name, page + 1);
            }
        }
    }
}
