//! Il dispositivo si lascia aprire anche mentre un altro programma lo sta usando, e i due si
//! sovrascriverebbero i display a vicenda: meglio accorgersene e aspettare.

/// Programmi che pilotano l'AKP03E: nome del processo e nome da mostrare.
const KNOWN: [(&str, &str); 4] = [
    ("stream dock ajazz.exe", "il software Ajazz (Stream Dock)"),
    ("opendeck.exe", "OpenDeck"),
    ("opendocky.exe", "il programma OpenDocky senza finestra"),
    ("opendocky-app.exe", "l'app OpenDocky"),
];

/// Cerca tra i nomi dei programmi aperti, ignorando il proprio eseguibile `own`.
pub fn running_in(programs: &[String], own: &str) -> Option<&'static str> {
    KNOWN
        .iter()
        .find(|(exe, _)| !exe.eq_ignore_ascii_case(own) && programs.iter().any(|p| p.eq_ignore_ascii_case(exe)))
        .map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn riconosce_ajazz_e_opendeck() {
        let ajazz = list(&["explorer.exe", "Stream Dock AJAZZ.exe"]);
        assert_eq!(running_in(&ajazz, "opendocky.exe"), Some("il software Ajazz (Stream Dock)"));
        assert_eq!(running_in(&list(&["opendeck.exe"]), "opendocky.exe"), Some("OpenDeck"));
        assert_eq!(running_in(&list(&["AjazzMixer.exe", "opendocky.exe"]), "OpenDocky.exe"), None);
        assert!(running_in(&list(&["opendocky.exe"]), "opendocky-app.exe").is_some());
    }
}
