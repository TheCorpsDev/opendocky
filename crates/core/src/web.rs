//! Le richieste web dai tasti: «Richiesta web» (un indirizzo chiamato a un tocco) e «Stato di un
//! indirizzo» (controllato ogni tanto, verde se risponde).

use serde::{Deserialize, Serialize};

use crate::lang::tr;

/// Ogni quanto si controlla un indirizzo mentre il suo tasto è in vista.
pub const CHECK_EVERY_MS: u64 = 30_000;
/// Quanto resta sul tasto l'esito di una richiesta.
pub const FLASH_MS: u64 = 2_000;
/// Oltre questo un indirizzo si considera fermo.
pub const PATIENCE_MS: u64 = 10_000;

const MAX_URL: usize = 2000;
pub const MAX_BODY: usize = 10_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Get,
    Post,
}

/// Cosa ha risposto un indirizzo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// Il codice HTTP, se è arrivata una risposta.
    pub code: Option<u16>,
    /// Quanto ci ha messo, in millisecondi.
    pub ms: u32,
    /// Se non è arrivata: perché (testo breve).
    pub problem: String,
}

impl Reply {
    pub fn answered(code: u16, ms: u32) -> Self {
        Self { code: Some(code), ms, problem: String::new() }
    }

    pub fn failed(problem: impl Into<String>) -> Self {
        Self { code: None, ms: 0, problem: problem.into() }
    }

    /// Risposta riuscita: 2xx, oppure 3xx (non si segue il reindirizzamento).
    pub fn up(&self) -> bool {
        self.code.is_some_and(|code| code < 400)
    }

    /// Per l'errore nel registro.
    pub fn describe(&self) -> String {
        match self.code {
            Some(code) => format!("{code} ({} ms)", self.ms),
            None => self.problem.clone(),
        }
    }
}

/// Nessun indirizzo ancora: vuoto, o solo `https://` appena messo dalla scheda.
pub fn blank(url: &str) -> bool {
    matches!(url.trim(), "" | "http://" | "https://")
}

/// Un indirizzo vuoto è ammesso (il tasto è ancora da scrivere); altrimenti `http://` o `https://`,
/// senza spazi.
pub fn valid_url(url: &str) -> bool {
    if url.is_empty() {
        return true;
    }
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    url.len() <= MAX_URL && rest.is_some_and(|rest| !rest.starts_with('/')) && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Il nome dell'indirizzo, per il tasto che non ha un titolo: `example.com`.
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    host.rsplit_once('@').map_or(host, |(_, h)| h).to_string()
}

/// Come si vede un tasto di stato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    /// `None`: non si sa ancora.
    pub up: Option<bool>,
    pub top: String,
    pub big: String,
}

/// Il tasto di stato senza un indirizzo: dice cosa manca invece di sembrare in attesa.
pub fn blank_face() -> Face {
    Face { up: None, top: tr("indirizzo", "address").into(), big: "?".into() }
}

pub fn server_face(reply: Option<&Reply>) -> Face {
    let Some(reply) = reply else { return Face { up: None, top: tr("controllo", "checking").into(), big: "…".into() } };
    if reply.up() {
        return Face { up: Some(true), top: "ONLINE".into(), big: format!("{} ms", reply.ms) };
    }
    match reply.code {
        Some(code) => Face { up: Some(false), top: "OFFLINE".into(), big: code.to_string() },
        None => Face { up: Some(false), top: "OFFLINE".into(), big: short_problem(&reply.problem) },
    }
}

/// L'esito di una richiesta appena fatta, per un paio di secondi sul tasto.
pub fn flash_face(reply: &Reply) -> Face {
    let top = if reply.up() { tr("Inviata", "Sent") } else { tr("Errore", "Error") };
    let big = match reply.code {
        Some(code) => code.to_string(),
        None => short_problem(&reply.problem),
    };
    Face { up: Some(reply.up()), top: top.into(), big }
}

fn short_problem(problem: &str) -> String {
    let problem = problem.trim();
    if problem.is_empty() { tr("nessuna", "none").into() } else { problem.chars().take(9).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_are_accepted() {
        for ok in ["", "http://192.168.1.5/on", "https://example.com/a?b=c", "http://localhost:8080"] {
            assert!(valid_url(ok), "{ok}");
        }
        assert!(blank("") && blank("https://") && blank(" http:// ") && !blank("https://a.it"));
        for bad in ["ftp://x.it", "example.com", "http:///x", "https://a b.it", "file:///c:/x", "javascript:alert(1)"] {
            assert!(!valid_url(bad), "{bad}");
        }
        assert!(!valid_url(&format!("https://{}", "a".repeat(2000))));
    }

    #[test]
    fn the_host_is_what_the_key_shows_without_a_title() {
        assert_eq!(host("https://example.com/a/b?c=1"), "example.com");
        assert_eq!(host("http://user:pw@10.0.0.2:8080/x"), "10.0.0.2:8080");
        assert_eq!(host("http://localhost"), "localhost");
    }

    #[test]
    fn up_means_a_reply_below_400() {
        assert!(Reply::answered(200, 5).up() && Reply::answered(302, 5).up());
        assert!(!Reply::answered(404, 5).up() && !Reply::answered(503, 5).up() && !Reply::failed("timeout").up());
    }

    #[test]
    fn the_faces_tell_what_happened() {
        assert_eq!(server_face(None).up, None);
        let up = server_face(Some(&Reply::answered(200, 87)));
        assert_eq!((up.up, up.big.as_str()), (Some(true), "87 ms"));
        let down = server_face(Some(&Reply::failed("non risponde troppo a lungo")));
        assert_eq!((down.up, down.big.chars().count()), (Some(false), 9));
        assert_eq!(server_face(Some(&Reply::answered(503, 9))).big, "503");
        assert_eq!(flash_face(&Reply::answered(204, 3)).up, Some(true));
        assert_eq!(flash_face(&Reply::answered(500, 3)).up, Some(false));
    }
}
