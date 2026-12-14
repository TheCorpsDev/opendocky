//! I tasti di Spotify: cosa fanno e i conti che servono. Casuale, ripeti e il salto nel brano passano
//! da Windows; «mi piace» è una scorciatoia di Spotify; le playlist si aprono col loro indirizzo.

use serde::{Deserialize, Serialize};

/// Di quanto si salta nel brano.
pub const SEEK_SECONDS: i64 = 15;
/// La raccolta «Brani che ti piacciono».
pub const LIKED: &str = "spotify:collection:tracks";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    #[default]
    Shuffle,
    Repeat,
    Like,
    Forward,
    Back,
    Open,
}

impl Op {
    /// Il tasto ne mostra lo stato.
    pub fn shows_state(self) -> bool {
        matches!(self, Op::Shuffle | Op::Repeat)
    }

    /// Passa dal lettore di Windows, senza toccare la finestra di Spotify.
    pub fn in_background(self) -> bool {
        matches!(self, Op::Shuffle | Op::Repeat | Op::Forward | Op::Back)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Off,
    All,
    One,
}

impl Repeat {
    /// Nell'ordine del pulsante di Spotify.
    pub fn next(self) -> Self {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shuffle {
    Off,
    On,
    /// La casuale intelligente.
    Smart,
}

/// La scritta del pulsante di Spotify dice cosa farà il prossimo clic: da lì si sa com'è adesso.
/// In italiano e in inglese; con altre lingue `None`.
pub fn shuffle_from_button(label: &str) -> Option<Shuffle> {
    const STARTS: [(&str, Shuffle); 10] = [
        ("disabilita smart shuffle", Shuffle::Smart),
        ("disable smart shuffle", Shuffle::Smart),
        ("abilita smart shuffle", Shuffle::On),
        ("enable smart shuffle", Shuffle::On),
        ("disabilita la riproduzione casuale", Shuffle::On),
        ("disabilita riproduzione casuale", Shuffle::On),
        ("disable shuffle", Shuffle::On),
        ("abilita la riproduzione casuale", Shuffle::Off),
        ("abilita riproduzione casuale", Shuffle::Off),
        ("enable shuffle", Shuffle::Off),
    ];
    let label = label.to_lowercase();
    STARTS.iter().find(|(start, _)| label.starts_with(start)).map(|&(_, state)| state)
}

/// Lo stato della casuale: Windows sa se è accesa, il pulsante (quando si legge) anche di che tipo.
pub fn shuffle_state(windows: bool, button: Option<Shuffle>) -> Shuffle {
    match (windows, button) {
        (false, _) => Shuffle::Off,
        (true, Some(Shuffle::Smart)) => Shuffle::Smart,
        (true, _) => Shuffle::On,
    }
}

/// Cosa dice Spotify di sé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub shuffle: Shuffle,
    pub repeat: Repeat,
}

/// Il punto del brano a cui andare, in decimi di microsecondo (le unità di Windows). `playing_for`:
/// da quanto suona dall'ultimo aggiornamento della posizione, zero se è in pausa.
pub fn seek_target(position: i64, playing_for: i64, seconds: i64, min: i64, max: i64) -> i64 {
    (position + playing_for.max(0) + seconds * 10_000_000).clamp(min, max.max(min))
}

/// L'indirizzo `spotify:` di una playlist, un album, un artista o un podcast, da quello che si copia
/// con «Condividi». `None` per tutto il resto: non si apre un indirizzo qualsiasi.
pub fn uri(link: &str) -> Option<String> {
    let link = link.trim();
    if link == LIKED {
        return Some(link.into());
    }
    let parts: Vec<&str> = if let Some(rest) = link.strip_prefix("spotify:") {
        rest.split(':').collect()
    } else {
        let rest = link.strip_prefix("https://").unwrap_or(link).strip_prefix("open.spotify.com/")?;
        let path = rest.split(['?', '#']).next()?.trim_end_matches('/');
        // i link condivisi a volte hanno la lingua davanti (`intl-it/`)
        path.split('/').skip_while(|part| part.starts_with("intl-")).collect()
    };
    match parts[..] {
        [kind @ ("playlist" | "album" | "artist" | "show"), id] if id.len() == 22 && id.chars().all(|c| c.is_ascii_alphanumeric()) => {
            Some(format!("spotify:{kind}:{id}"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_spotify_links_become_addresses() {
        let id = "37i9dQZF1DXcBWIGoYBM5M";
        let expected = Some(format!("spotify:playlist:{id}"));
        for link in [
            format!("https://open.spotify.com/playlist/{id}?si=abc123"),
            format!("https://open.spotify.com/intl-it/playlist/{id}/"),
            format!(" open.spotify.com/playlist/{id} "),
            format!("spotify:playlist:{id}"),
        ] {
            assert_eq!(uri(&link), expected, "{link}");
        }
        assert_eq!(uri(LIKED).as_deref(), Some(LIKED));
        for link in ["", "https://example.com/playlist/37i9dQZF1DXcBWIGoYBM5M", "spotify:playlist:corto", "https://open.spotify.com/user/pippo", "file:///c:/x", "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M:play"] {
            assert_eq!(uri(link), None, "{link}");
        }
    }

    #[test]
    fn the_shuffle_button_says_what_comes_next() {
        for (label, state) in [
            ("Abilita la riproduzione casuale per Una playlist", Shuffle::Off),
            ("Abilita Smart Shuffle per Una playlist", Shuffle::On),
            ("Disabilita Smart Shuffle per Una playlist", Shuffle::Smart),
            ("Disabilita la riproduzione casuale", Shuffle::On),
            ("Enable shuffle", Shuffle::Off),
            ("Disable Smart Shuffle", Shuffle::Smart),
        ] {
            assert_eq!(shuffle_from_button(label), Some(state), "{label}");
        }
        assert_eq!(shuffle_from_button("Play Abilita Smart Shuffle"), None);
        assert_eq!(shuffle_state(false, Some(Shuffle::Smart)), Shuffle::Off);
        assert_eq!(shuffle_state(true, Some(Shuffle::Off)), Shuffle::On);
        assert_eq!(shuffle_state(true, None), Shuffle::On);
    }

    #[test]
    fn seeking_stays_inside_the_track_and_repeat_follows_spotify() {
        const S: i64 = 10_000_000;
        assert_eq!(seek_target(100 * S, 3 * S, 15, 0, 300 * S), 118 * S);
        assert_eq!(seek_target(5 * S, 0, -15, 0, 300 * S), 0);
        assert_eq!(seek_target(295 * S, 0, 15, 0, 300 * S), 300 * S);
        assert_eq!([Repeat::Off.next(), Repeat::All.next(), Repeat::One.next()], [Repeat::All, Repeat::One, Repeat::Off]);
    }
}
