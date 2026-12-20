//! Capire se una finestra aperta è dell'app scelta per un tasto.
//!
//! Windows identifica un'app in due modi: con un id (le app dello Store e quelle che se lo danno) o
//! con il programma che la fa girare. Si prova prima l'id, poi il programma.

use opendocky_apps::PREFIX;
use opendocky_core::model::AppRef;

/// Programmi che ne ospitano tanti: riconoscerli per nome porterebbe avanti la finestra sbagliata.
const SHARED: [&str; 14] = [
    "applicationframehost.exe", "chrome_proxy.exe", "cmd.exe", "control.exe", "explorer.exe", "java.exe",
    "javaw.exe", "mmc.exe", "msedge_proxy.exe", "powershell.exe", "pwsh.exe", "rundll32.exe", "update.exe",
    "wscript.exe",
];

/// Cosa cercare tra le finestre.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wanted {
    pub id: Option<String>,
    /// Percorso o solo nome del programma, in minuscolo.
    pub program: Option<String>,
}

/// Cosa si sa di una finestra aperta.
#[derive(Debug, Default)]
pub struct Window {
    /// Id dichiarato dalla finestra.
    pub id: Option<String>,
    /// Id dell'app dello Store a cui appartiene il processo.
    pub package: Option<String>,
    /// Percorso del programma.
    pub program: String,
}

pub(crate) fn name_of(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn program(path: &str) -> Option<String> {
    let path = path.trim().to_lowercase();
    (path.ends_with(".exe") && !SHARED.contains(&name_of(&path))).then_some(path)
}

/// `link` è il programma a cui punta il collegamento, se `target` è un collegamento o un'app
/// dell'elenco. `None` se `target` è un documento o una cartella: quelli si aprono e basta.
pub fn wanted(target: &str, link: Option<&str>) -> Option<Wanted> {
    let linked = link.and_then(program);
    if let Some(id) = target.strip_prefix(PREFIX) {
        // le app installate con Squirrel (Discord, Slack…) hanno il nome del programma in coda all'id
        let squirrel = id.strip_prefix("com.squirrel.").and_then(|rest| rest.rsplit('.').next());
        let guessed = || match squirrel {
            Some(name) => program(&format!("{name}.exe")),
            None => program(name_of(id)),
        };
        return Some(Wanted { id: Some(id.into()), program: linked.or_else(guessed) });
    }
    let lower = target.to_lowercase();
    let found = if lower.ends_with(".lnk") {
        linked
    } else if lower.ends_with(".exe") {
        program(&lower)
    } else if !target.contains(['\\', '/', '.', ':']) {
        program(&format!("{lower}.exe"))
    } else {
        None
    };
    found.map(|p| Wanted { id: None, program: Some(p) })
}

/// Se il programma ne ospita tanti: la sua finestra può essere solo la console di uno script.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_shared(program: &str) -> bool {
    SHARED.contains(&name_of(&program.to_lowercase()))
}

/// Se `path` è uno script: avvia altro ed esce, quindi le sue finestre non si riconoscono da lui.
pub fn is_script(path: &str) -> bool {
    let path = path.strip_prefix(PREFIX).unwrap_or(path).trim().to_lowercase();
    [".bat", ".cmd", ".ps1", ".vbs"].iter().any(|end| path.ends_with(end))
}

/// `Spotify.exe`, `spotify` e ` Spotify ` sono lo stesso programma.
pub fn plain(path: &str) -> String {
    let name = name_of(path).trim().to_lowercase();
    name.strip_suffix(".exe").map(Into::into).unwrap_or(name)
}

/// Se il programma che sta usando l'audio è l'app scelta; `wanted` è ricavato dal suo percorso.
pub fn plays(app: &AppRef, wanted: Option<&Wanted>, session: &Window) -> bool {
    // scritta a mano: vale il nome. Un programma indicato per file vale anche se ne ospita tanti
    // (i giochi in Java girano tutti in javaw.exe)
    if app.path.is_empty() {
        return plain(&app.name) == plain(&session.program);
    }
    if app.path.to_lowercase().ends_with(".exe") && plain(&app.path) == plain(&session.program) {
        return true;
    }
    wanted.is_some_and(|w| w.has_id(session) || w.has_program(session))
}

impl Wanted {
    pub fn has_id(&self, window: &Window) -> bool {
        let Some(id) = &self.id else { return false };
        [&window.id, &window.package].into_iter().flatten().any(|other| other.eq_ignore_ascii_case(id))
    }

    pub fn has_program(&self, window: &Window) -> bool {
        let Some(program) = &self.program else { return false };
        // i siti installati come app girano dentro il browser, ma non sono il browser
        if window.id.as_deref().is_some_and(|id| id.contains("_crx_")) {
            return false;
        }
        // basta il nome: spesso il collegamento punta a un lanciatore in un'altra cartella
        name_of(&window.program.to_lowercase()) == name_of(program)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(program: &str, id: Option<&str>, package: Option<&str>) -> Window {
        Window { program: program.into(), id: id.map(Into::into), package: package.map(Into::into) }
    }

    #[test]
    fn app_dello_store_per_id() {
        let w = wanted(r"shell:AppsFolder\Microsoft.WindowsTerminal_x!App", None).unwrap();
        assert!(w.has_id(&window(r"C:\a\WindowsTerminal.exe", None, Some("microsoft.windowsterminal_x!app"))));
        assert!(!w.has_id(&window(r"C:\a\WindowsTerminal.exe", None, None)));
    }

    #[test]
    fn programmi_per_nome() {
        // Discord: il collegamento punta a Update.exe, che non serve a riconoscerlo
        let discord = wanted(r"shell:AppsFolder\com.squirrel.Discord.Discord", Some(r"C:\d\Update.exe")).unwrap();
        assert!(discord.has_program(&window(r"C:\d\app-1.0\Discord.exe", None, None)));
        let code = wanted(r"shell:AppsFolder\Microsoft.VisualStudioCode", Some(r"C:\v\Code.exe")).unwrap();
        assert!(code.has_program(&window(r"C:\v\Code.exe", None, None)));
        let bare = wanted("spotify", None).unwrap();
        assert!(bare.has_program(&window(r"C:\s\Spotify.exe", None, None)));
        let path = wanted(r"D:\Giochi\Gioco.exe", None).unwrap();
        assert!(path.has_program(&window(r"d:\giochi\gioco.exe", None, None)));
        assert!(!path.has_program(&window(r"d:\giochi\altro.exe", None, None)));
    }

    #[test]
    fn chi_sta_usando_l_audio() {
        let heard = |path: &str, name: &str, link: Option<&str>, session: &Window| {
            let app = AppRef { name: name.into(), path: path.into() };
            plays(&app, wanted(path, link).as_ref(), session)
        };
        let spotify = window(r"C:\Programmi\WindowsApps\Spotify\Spotify.exe", None, Some("SpotifyAB.Music_x!Spotify"));
        assert!(heard(r"shell:AppsFolder\SpotifyAB.Music_x!Spotify", "Spotify", None, &spotify));
        assert!(heard("", "spotify", None, &spotify));
        let discord = window(r"C:\d\app-1.0\Discord.exe", None, None);
        assert!(heard(r"shell:AppsFolder\com.squirrel.Discord.Discord", "Discord", None, &discord));
        assert!(!heard(r"shell:AppsFolder\SpotifyAB.Music_x!Spotify", "Spotify", None, &discord));
        let java = window(r"C:\j\bin\javaw.exe", None, None);
        assert!(heard(r"D:\j\javaw.exe", "javaw", None, &java));
        assert!(heard("", "javaw", None, &java));
    }

    #[test]
    fn niente_finestre_sbagliate() {
        let chrome = wanted(r"shell:AppsFolder\Chrome", Some(r"C:\c\chrome.exe")).unwrap();
        assert!(!chrome.has_program(&window(r"C:\c\chrome.exe", Some("Chrome._crx_abc"), None)));
        let console = wanted(r"C:\x\Prompt.lnk", Some(r"C:\Windows\System32\cmd.exe"));
        assert_eq!(console, None);
        assert_eq!(wanted(r"C:\Users\x\relazione.pdf", None), None);
        assert_eq!(wanted(r"C:\Users\x\Documenti", None), None);
    }

    #[test]
    fn gli_script_si_riconoscono_dal_nome() {
        assert!(is_script(r"shell:AppsFolder\C:\Scripts\vps.bat"));
        assert!(is_script(r"C:\Scripts\Avvio.CMD"));
        assert!(!is_script(r"C:\Programmi\app.exe"));
        assert!(!is_script("shell:AppsFolder\\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"));
    }
}
