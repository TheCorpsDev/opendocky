//! Le due lingue di quello che il motore scrive: registro, tasti del dispositivo, avvisi e menu.
//! La finestra ha le sue frasi in `app/src/lang`; qui ogni frase sta accanto alla sua traduzione.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// La lingua in uso, per tutto il programma. Di partenza italiano (è anche quella dei test).
static ENGLISH: AtomicBool = AtomicBool::new(false);
/// La lingua di Windows non è l'italiano: la scelta «automatica» è l'inglese.
static SYSTEM_ENGLISH: AtomicBool = AtomicBool::new(false);

/// Lo dice chi avvia il programma, prima di caricare le impostazioni.
pub fn set_system(english: bool) {
    SYSTEM_ENGLISH.store(english, Relaxed);
    ENGLISH.store(english, Relaxed);
}

/// Applica la scelta delle impostazioni: `it`, `en`, o vuota per seguire Windows.
pub fn apply(choice: &str) {
    let english = match choice {
        "it" => false,
        "en" => true,
        _ => SYSTEM_ENGLISH.load(Relaxed),
    };
    ENGLISH.store(english, Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Relaxed)
}

/// Il codice della lingua in uso.
pub fn code() -> &'static str {
    if english() {
        "en"
    } else {
        "it"
    }
}

/// La frase nella lingua in uso.
pub fn tr(it: &'static str, en: &'static str) -> &'static str {
    if english() {
        en
    } else {
        it
    }
}

/// Come `format!`, con le due frasi: `tf!("Pagina {n}", "Page {n}")`.
#[macro_export]
macro_rules! tf {
    ($it:literal, $en:literal $(, $($arg:tt)*)?) => {
        if $crate::lang::english() {
            format!($en $(, $($arg)*)?)
        } else {
            format!($it $(, $($arg)*)?)
        }
    };
}
