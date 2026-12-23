//! Le app installate, come le elenca il menu Start di Windows (comprese quelle dello Store), con le
//! loro icone.

/// Prefisso con cui Windows apre una voce dell'elenco a partire dal suo identificativo.
pub const PREFIX: &str = "shell:AppsFolder\\";

/// Se il percorso si può guardare senza che nessuno abbia premuto niente: una voce dell'elenco delle app
/// o un file su un'unità di questo computer. Un percorso di rete (`\\\\server\\…`) no: solo per leggerne
/// l'icona Windows si collegherebbe a quel server con il nome e la password (cifrata) dell'utente, e il
/// percorso può arrivare da un profilo importato.
pub fn is_local(path: &str) -> bool {
    let drive = matches!(path.as_bytes(), [letter, b':', b'\\' | b'/', ..] if letter.is_ascii_alphabetic());
    drive || path.starts_with(PREFIX)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// Identificativo di Windows: va dopo `PREFIX`.
    pub id: String,
    pub name: String,
}

/// Il menu Start contiene anche disinstallatori, guide e collegamenti a pagine: non sono app.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_app(name: &str, id: &str) -> bool {
    let (name, id) = (name.to_lowercase(), id.to_lowercase());
    let junk_name = ["uninstall", "disinstalla", "readme", "release notes", "license", "documentation"];
    let junk_id = [".url", ".txt", ".html", ".htm", ".chm", ".pdf"];
    !junk_name.iter().any(|w| name.contains(w))
        && !junk_id.iter().any(|e| id.ends_with(e))
        && !id.starts_with("http")
}

#[cfg_attr(not(windows), allow(dead_code))]
fn tidy(mut apps: Vec<App>) -> Vec<App> {
    apps.retain(|a| is_app(&a.name, &a.id));
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.name == b.name);
    apps
}

/// L'icona come file PNG.
/// `path` è un'app dell'elenco (`PREFIX` + id) oppure il percorso di un file.
pub fn icon_png(path: &str, size: u32) -> Result<Vec<u8>, String> {
    let mut png = std::io::Cursor::new(Vec::new());
    icon(path, size)?.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

#[cfg(windows)]
mod shell;
#[cfg(windows)]
pub use shell::{icon, list};

#[cfg(not(windows))]
pub fn list() -> Result<Vec<App>, String> {
    Err("l'elenco delle app c'è solo su Windows".into())
}

#[cfg(not(windows))]
pub fn icon(_path: &str, _size: u32) -> Result<image::RgbaImage, String> {
    Err("le icone delle app ci sono solo su Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_paths_are_not_local() {
        for path in [r"C:\Programmi\a.exe", "d:/giochi/a.lnk", r"shell:AppsFolder\Spotify!Spotify"] {
            assert!(is_local(path), "{path}");
        }
        for path in [r"\\server\cartella\a.lnk", "//server/cartella/a.exe", r"\\?\UNC\server\a.lnk", r"\\.\pipe\x", "file://server/a.lnk", r"shell:\\server\a", "a.exe", ":\\a", ""] {
            assert!(!is_local(path), "{path}");
        }
    }

    #[test]
    fn scarta_il_superfluo_e_ordina() {
        let app = |name: &str, id: &str| App { name: name.into(), id: id.into() };
        let apps = tidy(vec![
            app("spotify", "Spotify!Spotify"),
            app("Uninstall Gioco", "x.exe"),
            app("Sito del gioco", "C:\\x\\sito.url"),
            app("Discord", "com.squirrel.Discord"),
            app("Discord", "doppione"),
        ]);
        assert_eq!(apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Discord", "spotify"]);
    }
}
