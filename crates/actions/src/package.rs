//! La copia del Microsoft Store gira dentro un pacchetto (MSIX). Il programma è lo stesso dell'installer,
//! ma lì Windows vuole che dati e avvio automatico passino da lui: `%APPDATA%` e il registro, visti da
//! dentro, sono copie che gli altri programmi non vedono.

use std::{path::PathBuf, sync::OnceLock};

use opendocky_core::lang::tr;
use windows::{
    ApplicationModel::{Activation::ActivationKind, AppInstance, StartupTask, StartupTaskState},
    Storage::ApplicationData,
    Win32::{Foundation::APPMODEL_ERROR_NO_PACKAGE, Storage::Packaging::Appx::GetCurrentPackageFullName},
    core::HSTRING,
};

/// Lo stesso nome di `TaskId` in `packaging/msix/AppxManifest.xml`.
const STARTUP_TASK: &str = "OpenDockyStartup";

/// Questa copia viene dal Microsoft Store.
pub fn from_store() -> bool {
    static PACKAGED: OnceLock<bool> = OnceLock::new();
    *PACKAGED.get_or_init(|| {
        let mut length = 0;
        // senza spazio per il nome risponde comunque se un pacchetto c'è
        unsafe { GetCurrentPackageFullName(&mut length, None) != APPMODEL_ERROR_NO_PACKAGE }
    })
}

/// La cartella dei dati che Windows dà al pacchetto: un percorso vero, che anche gli altri programmi
/// (gli hook di Claude Code) possono usare. `None` fuori dallo Store.
pub fn store_data_dir() -> Option<PathBuf> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            if !from_store() {
                return None;
            }
            super::keep_com();
            let path = ApplicationData::Current().and_then(|data| data.LocalFolder()).and_then(|folder| folder.Path()).ok()?;
            Some(PathBuf::from(path.to_os_string()).join("OpenDocky"))
        })
        .clone()
}

/// L'ha avviata Windows all'accesso, non l'utente. Windows lo dice una volta sola: si tiene la risposta.
pub fn started_with_windows() -> bool {
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| {
        if !from_store() {
            return false;
        }
        super::keep_com();
        AppInstance::GetActivatedEventArgs().and_then(|args| args.Kind()).is_ok_and(|kind| kind == ActivationKind::StartupTask)
    })
}

fn startup_task() -> windows::core::Result<StartupTask> {
    super::keep_com();
    StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK))?.join()
}

fn enabled(state: StartupTaskState) -> bool {
    state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy
}

/// L'avvio con Windows della copia dello Store è acceso.
pub fn store_startup() -> bool {
    startup_task().and_then(|task| task.State()).is_ok_and(enabled)
}

/// Accende o spegne l'avvio con Windows della copia dello Store. Se l'utente l'ha spento da Windows, solo
/// lì si riaccende.
pub fn set_store_startup(on: bool) -> Result<(), String> {
    let change = || {
        let task = startup_task()?;
        if on { task.RequestEnableAsync()?.join() } else { task.Disable().and_then(|()| task.State()) }
    };
    let state = change().map_err(|error| error.message())?;
    if enabled(state) == on {
        return Ok(());
    }
    Err(match state {
        StartupTaskState::DisabledByUser => tr(
            "L'avvio è stato spento da Windows: riaccendilo in Impostazioni > App > Avvio",
            "Startup was turned off in Windows: turn it back on in Settings > Apps > Startup",
        ),
        _ => tr("Lo decide chi amministra questo PC", "It is decided by whoever manages this PC"),
    }
    .into())
}
