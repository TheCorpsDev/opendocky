//! Una notifica di Windows. La mostra solo per i programmi installati: `app_id` è il nome scritto
//! dall'installer nel collegamento del menu Start.

use std::sync::Mutex;

use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::{ToastNotification, ToastNotificationManager},
    core::{HSTRING, Result},
};

/// L'ultima mostrata: si tiene, altrimenti il clic potrebbe non arrivare.
static LAST: Mutex<Option<ToastNotification>> = Mutex::new(None);

/// Mostra titolo e testo; `clicked` parte quando l'utente la preme. Con lo stesso `tag` la nuova prende il
/// posto della vecchia.
pub fn show(app_id: &str, tag: &str, title: &str, text: &str, clicked: impl Fn() + Send + 'static) -> std::result::Result<(), String> {
    super::keep_com();
    let toast = build(title, text).map_err(|error| error.message())?;
    let show = || -> Result<()> {
        toast.SetTag(&HSTRING::from(tag))?;
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            clicked();
            Ok(())
        }))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id))?.Show(&toast)
    };
    show().map_err(|error| error.message())?;
    if let Ok(mut last) = LAST.lock() {
        *last = Some(toast);
    }
    Ok(())
}

fn build(title: &str, text: &str) -> Result<ToastNotification> {
    let page = XmlDocument::new()?;
    page.LoadXml(&HSTRING::from("<toast><visual><binding template='ToastGeneric'><text/><text/></binding></visual></toast>"))?;
    let lines = page.GetElementsByTagName(&HSTRING::from("text"))?;
    // scritti così, un titolo non può aggiungere altro alla notifica
    for (index, line) in [title, text].into_iter().enumerate() {
        lines.Item(index as u32)?.SetInnerText(&HSTRING::from(line))?;
    }
    ToastNotification::CreateToastNotification(&page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_stay_words() {
        super::super::keep_com();
        let toast = build("Versione <b>&\"2\"", "riga </text><actions/>").unwrap();
        let page = toast.Content().unwrap();
        let lines = page.GetElementsByTagName(&HSTRING::from("text")).unwrap();
        assert_eq!(lines.Item(0).unwrap().InnerText().unwrap(), "Versione <b>&\"2\"");
        assert_eq!(lines.Item(1).unwrap().InnerText().unwrap(), "riga </text><actions/>");
        assert_eq!(page.GetElementsByTagName(&HSTRING::from("actions")).unwrap().Length().unwrap(), 0);
    }
}
