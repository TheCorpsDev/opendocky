//! Gli aggiornamenti: l'app chiede a GitHub se c'è una versione nuova e la installa solo quando lo
//! dice l'utente. Il file scaricato deve portare la firma di chi pubblica (la chiave pubblica è in
//! `tauri.conf.json`). La copia del Microsoft Store non controlla e non scarica niente: ci pensa lo Store.

use opendocky_core::lang::tr;
use opendocky_core::tf;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

const RELEASES: &str = "https://github.com/TheCorpsDev/opendocky/releases";
const STORE_UPDATES: &str = "ms-windows-store://downloadsandupdates";

#[derive(Serialize)]
pub struct Found {
    current: String,
    /// La versione nuova, se c'è.
    available: Option<String>,
    /// Questa copia è quella installata: solo lei si aggiorna da sé.
    installable: bool,
}

/// L'installer scrive sulla copia che ha messo lui (accanto c'è il suo `uninstall.exe`): da una
/// copia avviata altrove, o da una prova, non si installa niente.
fn installed() -> bool {
    !crate::trial() && std::env::current_exe().ok().is_some_and(|exe| exe.with_file_name("uninstall.exe").is_file())
}

async fn find(app: &AppHandle) -> Result<Option<Update>, Error> {
    let closing = app.clone();
    app.updater_builder()
        .timeout(std::time::Duration::from_secs(120))
        // l'installer chiude l'app: prima il motore rimette il dispositivo a riposo
        .on_before_exit(move || {
            crate::stop_engine(&closing);
            closing.cleanup_before_exit();
        })
        .build()?
        .check()
        .await
}

/// Gli aggiornamenti di questa copia arrivano dal Microsoft Store.
#[tauri::command]
pub fn update_from_store() -> bool {
    crate::from_store()
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Found, String> {
    if crate::from_store() {
        return Ok(Found { current: app.package_info().version.to_string(), available: None, installable: false });
    }
    let found = match find(&app).await {
        Ok(found) => found,
        // su GitHub non c'è ancora niente di pubblicato
        Err(Error::ReleaseNotFound) => None,
        Err(error) => return Err(tf!("Non riesco a controllare: {error}", "Could not check: {error}")),
    };
    Ok(Found { current: app.package_info().version.to_string(), available: found.map(|u| u.version), installable: installed() })
}

/// Dice con una notifica di Windows che c'è una versione nuova. Premendola si apre la pagina degli
/// aggiornamenti.
#[tauri::command(async)]
pub fn update_notify(app: AppHandle, version: String) -> Result<(), String> {
    let id = app.config().identifier.clone();
    let title = tf!("OpenDocky {version} è disponibile", "OpenDocky {version} is available");
    let text = tr("Premi per vedere l'aggiornamento: si installa solo quando lo dici tu.", "Click to see the update: it installs only when you say so.");
    opendocky_actions::notify(&id, "update", &title, text, move || {
        crate::show_window(&app);
        let _ = app.emit("show-updates", ());
    })
}

/// Scarica, controlla la firma e avvia l'installer, che chiude l'app e la riavvia aggiornata.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    if !installed() {
        return Err(tr("Questa copia non è quella installata", "This copy is not the installed one").into());
    }
    let failed = |error: Error| tf!("Aggiornamento non riuscito: {error}", "Update failed: {error}");
    let update = find(&app).await.map_err(failed)?.ok_or(tr("Non c'è una versione nuova", "There is no new version"))?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(failed)
}

/// La pagina delle versioni, per chi usa l'app senza installarla, o quella degli aggiornamenti dello Store.
#[tauri::command]
pub fn update_page() -> Result<(), String> {
    let page = if crate::from_store() { STORE_UPDATES } else { RELEASES };
    std::process::Command::new("explorer").arg(page).spawn().map(drop).map_err(|e| e.to_string())
}
