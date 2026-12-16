//! Dai nomi dei tasti, come si leggono nella finestra, ai codici di Windows.

use opendocky_core::lang::tr;
use opendocky_core::tf;

/// Un tasto da premere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stroke {
    /// Codice virtuale di Windows; `extended` per frecce, tasti di navigazione e simili.
    Key { code: u16, extended: bool },
    /// Un carattere: il tasto che lo produce dipende dalla disposizione della tastiera.
    Char(char),
}

const fn key(code: u16) -> Stroke {
    Stroke::Key { code, extended: false }
}

const fn extended(code: u16) -> Stroke {
    Stroke::Key { code, extended: true }
}

/// La combinazione, nell'ordine in cui va premuta.
pub fn parse(names: &[String]) -> Result<Vec<Stroke>, String> {
    if names.is_empty() {
        return Err(tr("la scorciatoia è vuota", "the shortcut is empty").into());
    }
    names.iter().map(|n| one(n)).collect()
}

fn one(name: &str) -> Result<Stroke, String> {
    let name = name.trim();
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Ok(match c.to_ascii_uppercase() {
            u @ ('A'..='Z' | '0'..='9') => key(u as u16),
            _ => Stroke::Char(c),
        });
    }
    let lower = name.to_lowercase();
    if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u16>().ok())
        && (1..=24).contains(&n)
    {
        return Ok(key(0x70 + n - 1));
    }
    if let Some(n) = lower.strip_prefix("num").and_then(|n| n.parse::<u16>().ok())
        && n <= 9
    {
        return Ok(key(0x60 + n));
    }
    Ok(match lower.as_str() {
        "ctrl" | "control" => key(0x11),
        "shift" | "maiusc" => key(0x10),
        "alt" => key(0x12),
        "altgr" => extended(0xA5),
        "win" | "windows" | "meta" => extended(0x5B),
        "enter" | "invio" => key(0x0D),
        "tab" => key(0x09),
        "space" | "spazio" => key(0x20),
        "escape" | "esc" => key(0x1B),
        "backspace" => key(0x08),
        "delete" | "del" | "canc" => extended(0x2E),
        "insert" | "ins" => extended(0x2D),
        "home" => extended(0x24),
        "end" | "fine" => extended(0x23),
        "pageup" | "pgup" => extended(0x21),
        "pagedown" | "pgdn" => extended(0x22),
        "up" | "su" => extended(0x26),
        "down" | "giù" | "giu" => extended(0x28),
        "left" | "sinistra" => extended(0x25),
        "right" | "destra" => extended(0x27),
        "printscreen" | "stamp" => extended(0x2C),
        "pause" | "pausa" => key(0x13),
        "capslock" => key(0x14),
        "numlock" => extended(0x90),
        "scrolllock" => key(0x91),
        "contextmenu" | "menu" => extended(0x5D),
        // "+" separa i tasti nella finestra, quindi ha un nome
        "plus" | "più" => Stroke::Char('+'),
        _ => return Err(tf!("tasto non riconosciuto: «{name}»", "unknown key: «{name}»")),
    })
}

/// I tasti multimediali, con i nomi salvati nelle azioni.
pub fn media(name: &str) -> Result<Stroke, String> {
    Ok(extended(match name {
        "mute" => 0xAD,
        "volume_down" => 0xAE,
        "volume_up" => 0xAF,
        "next" => 0xB0,
        "previous" => 0xB1,
        "stop" => 0xB2,
        "play_pause" => 0xB3,
        _ => return Err(tf!("tasto multimediale sconosciuto: «{name}»", "unknown media key: «{name}»")),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Result<Vec<Stroke>, String> {
        parse(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn combinazioni_registrate_e_scritte_a_mano() {
        assert_eq!(list(&["Ctrl", "Shift", "M"]), Ok(vec![key(0x11), key(0x10), key(0x4D)]));
        assert_eq!(list(&["win", "d"]), Ok(vec![extended(0x5B), key(0x44)]));
        assert_eq!(list(&["Alt", "F4"]), Ok(vec![key(0x12), key(0x73)]));
        assert_eq!(list(&["Canc"]), Ok(vec![extended(0x2E)]));
        assert_eq!(list(&["Ctrl", "Plus"]), Ok(vec![key(0x11), Stroke::Char('+')]));
        assert_eq!(list(&["ò"]), Ok(vec![Stroke::Char('ò')]));
        assert_eq!(list(&["Num7"]), Ok(vec![key(0x67)]));
        assert!(list(&["Ctrl", "Boh"]).is_err());
        assert!(list(&["F30"]).is_err());
        assert!(list(&[]).is_err());
    }

    #[test]
    fn ogni_tasto_multimediale_dell_elenco_esiste() {
        for name in opendocky_core::edit::MEDIA_KEYS {
            assert!(media(name).is_ok(), "{name}");
        }
    }
}
