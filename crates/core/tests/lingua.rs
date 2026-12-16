//! La lingua vale per tutto il programma, quindi sta in un test a parte (un processo suo).

use opendocky_core::{controller::Controller, edit::Command, example, lang, view::Screen};

#[test]
fn in_inglese_cambiano_eventi_descrizioni_ed_esempi() {
    lang::set_system(true);
    // una prima installazione segue Windows: anche i profili di esempio nascono in inglese
    let english = example::library();
    assert_eq!(english.profiles[1].name, "Music");
    assert!(opendocky_core::bundle::untouched(&english.profiles));

    let mut c = Controller::new(english);
    assert_eq!(c.library.settings.language, "");
    assert_eq!(c.nav.announce(&c.library), "Profile «Windows», page «1» of 3");

    let out = c.command(Command::SetLanguage { language: "it".into() }, 0);
    assert_eq!(lang::code(), "it");
    assert_eq!(c.library.settings.language, "it");
    assert!(!out.is_empty());
    assert_eq!(c.nav.announce(&c.library), "Profilo «Windows», pagina «1» di 3");
    // gli esempi nati in inglese restano «mai toccati» anche cambiando lingua
    assert!(opendocky_core::bundle::untouched(&c.library.profiles));

    // un valore che non esiste non cambia niente
    assert!(c.command(Command::SetLanguage { language: "fr".into() }, 0).is_empty());
    assert_eq!(c.library.settings.language, "it");
    let _: Option<Screen> = None;
}
