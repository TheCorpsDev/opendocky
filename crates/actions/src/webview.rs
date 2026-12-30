//! WebView2, il componente di Microsoft che disegna la finestra. In Windows 11 c'è sempre; in Windows 10 può
//! mancare: l'installer di GitHub lo mette da sé, un pacchetto dello Store non può e lo chiede l'app.

use std::{fs, process::Command};

use opendocky_core::lang::tr;
use windows::{
    Win32::{
        System::Com::Urlmon::URLDownloadToFileW,
        UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO, MESSAGEBOX_STYLE, MessageBoxW},
    },
    core::{HSTRING, w},
};

/// Il programma di installazione di Microsoft: pesa meno di 2 MB e scarica il resto.
const SETUP: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
/// La pagina da cui lo si scarica a mano.
const PAGE: &str = "https://developer.microsoft.com/microsoft-edge/webview2/#download";

const IDYES: i32 = 6;

fn yes(text: &str, icon: MESSAGEBOX_STYLE) -> bool {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("OpenDocky"), MB_YESNO | MB_SETFOREGROUND | icon).0 == IDYES }
}

/// Scarica e avvia l'installazione, che mostra da sé a che punto è, e aspetta che finisca.
fn install() -> Result<(), String> {
    // i file temporanei di un pacchetto sono copie che gli altri programmi non vedono: la sua cartella dei dati è vera
    let folder = crate::store_data_dir().and_then(|data| data.parent().map(Into::into)).unwrap_or_else(std::env::temp_dir);
    let setup = folder.join("MicrosoftEdgeWebview2Setup.exe");
    crate::windows_impl::prepare();
    let result = unsafe { URLDownloadToFileW(None, &HSTRING::from(SETUP), &HSTRING::from(setup.as_path()), 0, None) }
        .map_err(|error| error.message())
        .and_then(|()| Command::new(&setup).arg("/install").status().map_err(|error| error.to_string()));
    let _ = fs::remove_file(&setup);
    result.and_then(|status| if status.success() { Ok(()) } else { Err(status.to_string()) })
}

/// Senza WebView2 la finestra non si apre: propone di installarlo. `present` controlla se c'è.
/// Vero se alla fine c'è.
pub fn ensure_webview(present: impl Fn() -> bool) -> bool {
    if present() {
        return true;
    }
    let ask = tr(
        "Per aprirsi, OpenDocky ha bisogno di Microsoft Edge WebView2, un componente gratuito di Microsoft che su questo PC manca.\n\nLo scarico e lo installo adesso? Serve internet e ci vuole circa un minuto.",
        "To open its window, OpenDocky needs Microsoft Edge WebView2, a free Microsoft component that is missing on this PC.\n\nDownload and install it now? It needs an internet connection and takes about a minute.",
    );
    if !yes(ask, MB_ICONINFORMATION) {
        return false;
    }
    let result = install();
    if present() {
        return true;
    }
    let mut text = tr(
        "WebView2 non è stato installato. Apro la pagina di Microsoft da cui scaricarlo? Poi avvia di nuovo OpenDocky.",
        "WebView2 was not installed. Open the Microsoft page to download it? Then start OpenDocky again.",
    )
    .to_string();
    if let Err(error) = result {
        text = format!("{text}\n\n({})", error.trim());
    }
    if yes(&text, MB_ICONWARNING) {
        let _ = crate::system::open(PAGE);
    }
    false
}
