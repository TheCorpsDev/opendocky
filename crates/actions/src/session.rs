//! Quello che si chiede a Windows e non è un'azione dei tasti: se il PC è bloccato e l'avvio insieme
//! a Windows.

use opendocky_core::tf;
use windows::{
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::{
            Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW},
            RemoteDesktop::{
                WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx,
            },
        },
    },
    core::{HSTRING, PWSTR, w},
};

const NAME: windows::core::PCWSTR = w!("OpenDocky");

/// La sessione è bloccata (schermata di accesso).
pub fn session_locked() -> bool {
    let mut buffer = PWSTR::null();
    let mut length = 0u32;
    unsafe {
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut buffer, &mut length).is_err() {
            return false;
        }
        let long_enough = length as usize >= size_of::<WTSINFOEXW>();
        let info = buffer.0 as *const WTSINFOEXW;
        // 0 è bloccata, 1 sbloccata (da Windows 8 in poi)
        let locked = long_enough && (*info).Level == 1 && (*info).Data.WTSInfoExLevel1.SessionFlags == 0;
        WTSFreeMemory(buffer.0.cast());
        locked
    }
}

/// Il comando di avvio scritto sotto `key` (in HKEY_CURRENT_USER), se c'è.
pub fn startup_command(key: &str) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    let found = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), NAME, RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size))
    };
    // la lunghezza è in byte e comprende lo zero finale
    found.is_ok().then(|| String::from_utf16_lossy(&buffer[..(size as usize / 2).saturating_sub(1)]))
}

/// Scrive il comando di avvio sotto `key`, o lo toglie con `None`.
pub fn set_startup_command(key: &str, command: Option<&str>) -> Result<(), String> {
    let key = HSTRING::from(key);
    let done = unsafe {
        match command {
            Some(command) => {
                let data: Vec<u16> = command.encode_utf16().chain([0]).collect();
                RegSetKeyValueW(HKEY_CURRENT_USER, &key, NAME, REG_SZ.0, Some(data.as_ptr().cast()), (data.len() * 2) as u32)
            }
            None => match RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, NAME) {
                // non c'era già
                ERROR_FILE_NOT_FOUND => Default::default(),
                other => other,
            },
        }
    };
    done.ok().map_err(|e| tf!("Windows non lo permette: {e}", "Windows does not allow it: {e}"))
}
