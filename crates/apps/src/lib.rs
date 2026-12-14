//! Le app installate, come le elenca il menu Start di Windows (comprese quelle dello Store), con le
//! loro icone.

/// Prefisso con cui Windows apre una voce dell'elenco a partire dal suo identificativo.
pub const PREFIX: &str = "shell:AppsFolder\\";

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
