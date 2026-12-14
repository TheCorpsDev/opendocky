//! Le sessioni di Claude Code: un file per sessione, scritto dal comando in
//! `integrations/claude-code`. Il nome è la sessione, dentro c'è solo lo stato.

use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime},
};

/// Senza altri segni di vita, oltre questo non si conta più come al lavoro: interrompendo Claude
/// non arriva nessun avviso.
const WORKING_FOR: Duration = Duration::from_secs(15 * 60);
/// Oltre questo una sessione che aspetta non si conta più.
const WAITING_FOR: Duration = Duration::from_secs(30 * 60);
/// I file rimasti da sessioni chiuse male si buttano dopo un giorno.
const KEPT_FOR: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sessions {
    pub working: u32,
    pub waiting: u32,
}

/// `None`: la cartella non c'è, cioè Claude Code non ha mai scritto niente. Chi aspettava da prima
/// di `seen` è già stato visto e non si conta.
pub fn read(folder: &Path, now: SystemTime, seen: Option<SystemTime>) -> Option<Sessions> {
    let mut sessions = Sessions::default();
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let Ok(changed) = entry.metadata().and_then(|m| m.modified()) else { continue };
        let age = now.duration_since(changed).unwrap_or_default();
        if age > KEPT_FOR {
            let _ = fs::remove_file(entry.path());
            continue;
        }
        // quelli col punto sono scritture a metà
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        match fs::read_to_string(entry.path()).unwrap_or_default().trim() {
            "working" if age <= WORKING_FOR => sessions.working += 1,
            "waiting" if age <= WAITING_FOR && seen.is_none_or(|seen| changed > seen) => sessions.waiting += 1,
            _ => {}
        }
    }
    Some(sessions)
}

/// Da quanto è arrivato l'ultimo segnale del comando di Claude Code; `None`: mai.
pub fn last_signal(folder: &Path, now: SystemTime) -> Option<Duration> {
    let changed = fs::read_dir(folder).ok()?.flatten().filter_map(|entry| entry.metadata().and_then(|m| m.modified()).ok()).max()?;
    Some(now.duration_since(changed).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_recent_sessions_count_and_seen_ones_stop_waiting() {
        let folder = std::env::temp_dir().join(format!("opendocky-claude-{}", std::process::id()));
        assert_eq!(read(&folder.join("manca"), SystemTime::now(), None), None);
        fs::create_dir_all(&folder).unwrap();
        for (name, state) in [("a", "working\n"), ("b", "waiting\n"), ("c", "waiting\n"), (".d.tmp", "working\n"), ("e", "altro")] {
            fs::write(folder.join(name), state).unwrap();
        }
        assert!(last_signal(&folder, SystemTime::now()).is_some_and(|age| age < Duration::from_secs(60)));
        assert_eq!(last_signal(&folder.join("manca"), SystemTime::now()), None);
        let now = SystemTime::now();
        let after = |minutes: u64| read(&folder, now + Duration::from_secs(minutes * 60), None).unwrap();
        assert_eq!(after(0), Sessions { working: 1, waiting: 2 });
        assert_eq!(after(20), Sessions { working: 0, waiting: 2 });
        assert_eq!(after(40), Sessions::default());
        // viste adesso: tornano solo quando cambiano di nuovo
        assert_eq!(read(&folder, now, Some(now + Duration::from_secs(1))), Some(Sessions { working: 1, waiting: 0 }));
        assert_eq!(after(25 * 60), Sessions::default());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0, "dopo un giorno si buttano");
        fs::remove_dir_all(&folder).unwrap();
    }
}
