//! «Incolla»: il testo passa dagli appunti, che subito dopo tornano come prima.

use opendocky_core::lang::tr;
use opendocky_core::tf;
use std::{sync::Mutex, thread, time::Duration};

use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardOwner, OpenClipboard,
                RegisterClipboardFormatW, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        },
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE},
    },
    core::{PCWSTR, w},
};

const CF_UNICODETEXT: u32 = 13;

/// Il tempo che il programma davanti ha per leggere gli appunti, prima che tornino com'erano.
const READING: Duration = Duration::from_millis(400);

/// Due «incolla» insieme si scambierebbero i testi.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Il contenuto degli appunti, formato per formato.
type Contents = Vec<(u32, Vec<u8>)>;

/// Una finestra invisibile che fa da proprietaria: senza, Windows può rifiutare quello che si scrive.
struct Owner(HWND);

impl Owner {
    fn new() -> Result<Self, String> {
        let window = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), PCWSTR::null(), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None)
        };
        window.map(Owner).map_err(|e| tf!("appunti non disponibili: {e}", "clipboard not available: {e}"))
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

/// Gli appunti aperti: si chiudono da soli.
struct Open;

impl Open {
    /// Altri programmi li tengono aperti per qualche istante: si ritenta.
    fn new(owner: &Owner) -> Result<Self, String> {
        for _ in 0..25 {
            if unsafe { OpenClipboard(Some(owner.0)) }.is_ok() {
                return Ok(Open);
            }
            thread::sleep(Duration::from_millis(20));
        }
        Err(tr("gli appunti sono occupati da un altro programma", "the clipboard is in use by another program").into())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

/// I formati che sono un blocco di memoria si possono copiare. Gli altri sono oggetti grafici, e
/// Windows li ricrea da quelli che restano (un'immagine resta come DIB).
fn is_memory(format: u32) -> bool {
    !matches!(format, 2 | 3 | 9 | 14 | 0x80..=0x8E | 0x300..=0x3FF)
}

fn read(owner: &Owner) -> Result<Contents, String> {
    let _open = Open::new(owner)?;
    let mut all = Vec::new();
    let mut format = 0;
    loop {
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            return Ok(all);
        }
        if !is_memory(format) {
            continue;
        }
        let Ok(handle) = (unsafe { GetClipboardData(format) }) else { continue };
        let memory = HGLOBAL(handle.0);
        unsafe {
            let start = GlobalLock(memory) as *const u8;
            if start.is_null() {
                continue;
            }
            all.push((format, std::slice::from_raw_parts(start, GlobalSize(memory)).to_vec()));
            let _ = GlobalUnlock(memory);
        }
    }
}

fn put(format: u32, bytes: &[u8]) -> Result<(), String> {
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)).map_err(|e| e.to_string())?;
        let start = GlobalLock(memory) as *mut u8;
        if start.is_null() {
            let _ = GlobalFree(Some(memory));
            return Err(tr("memoria esaurita", "out of memory").into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), start, bytes.len());
        let _ = GlobalUnlock(memory);
        if let Err(e) = SetClipboardData(format, Some(HANDLE(memory.0))) {
            let _ = GlobalFree(Some(memory));
            return Err(tf!("appunti non scritti: {e}", "clipboard not written: {e}"));
        }
    }
    Ok(())
}

/// Sostituisce il contenuto degli appunti, fuori dalla cronologia di Win+V e dalla sincronizzazione.
fn write(owner: &Owner, contents: &[(u32, Vec<u8>)]) -> Result<(), String> {
    let _open = Open::new(owner)?;
    unsafe { EmptyClipboard() }.map_err(|e| tf!("appunti non svuotati: {e}", "clipboard not emptied: {e}"))?;
    for (format, bytes) in contents {
        put(*format, bytes)?;
    }
    if !contents.is_empty() {
        let private = unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) };
        if private != 0 {
            put(private, &[0])?;
        }
    }
    Ok(())
}

/// Negli appunti a capo è «\r\n», e il testo finisce con uno zero.
fn wide(text: &str) -> Vec<u8> {
    let text = text.replace('\r', "").replace('\n', "\r\n");
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Mette `text` negli appunti, esegue `paste` e rimette quello che c'era. Se intanto un altro
/// programma ha copiato qualcosa, resta il suo.
pub fn lend(text: &str, paste: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let owner = Owner::new()?;
    let before = read(&owner)?;
    let result = write(&owner, &[(CF_UNICODETEXT, wide(text))]).and_then(|()| paste());
    if result.is_ok() {
        thread::sleep(READING);
    }
    if unsafe { GetClipboardOwner() }.is_ok_and(|current| current == owner.0) {
        write(&owner, &before)?;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::{
        StationsAndDesktops::{
            CreateDesktopW, CreateWindowStationW, DESKTOP_CONTROL_FLAGS, GetProcessWindowStation, GetUserObjectInformationW,
            SetProcessWindowStation, SetThreadDesktop, UOI_NAME,
        },
    };

    fn station_name() -> String {
        let mut name = [0u16; 256];
        unsafe {
            let station = GetProcessWindowStation().unwrap();
            GetUserObjectInformationW(HANDLE(station.0), UOI_NAME, Some(name.as_mut_ptr().cast()), 512, None).unwrap();
        }
        String::from_utf16_lossy(&name).trim_end_matches('\0').to_string()
    }

    fn text_of(contents: &Contents) -> Option<String> {
        let bytes = &contents.iter().find(|(f, _)| *f == CF_UNICODETEXT)?.1;
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|u| *u != 0).collect();
        Some(String::from_utf16_lossy(&units))
    }

    /// Ogni «window station» ha i suoi appunti: la prova ne usa una sua, quelli di chi usa il
    /// computer non si toccano. Da lanciare da sola (cambia l'intero processo).
    #[test]
    #[ignore]
    fn lends_the_clipboard_and_gives_it_back() {
        const ALL: u32 = 0x000F_01FF;
        unsafe {
            let station = CreateWindowStationW(PCWSTR::null(), 0, 0x000F_037F, None).unwrap();
            SetProcessWindowStation(station).unwrap();
        }
        assert!(!station_name().eq_ignore_ascii_case("WinSta0"), "gli appunti sarebbero quelli veri");
        unsafe {
            let desktop = CreateDesktopW(w!("prova"), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), ALL, None).unwrap();
            SetThreadDesktop(desktop).unwrap();
        }
        let owner = Owner::new().unwrap();
        let extra = unsafe { RegisterClipboardFormatW(w!("OpenDocky prova")) };
        write(&owner, &[(CF_UNICODETEXT, wide("di prima")), (extra, vec![1, 2, 3])]).unwrap();

        let mut seen = None;
        lend("riga uno\nriga due è 🙂", || {
            seen = text_of(&read(&Owner::new()?)?);
            Ok(())
        })
        .unwrap();
        assert_eq!(seen.as_deref(), Some("riga uno\r\nriga due è 🙂"));
        let after = read(&owner).unwrap();
        assert_eq!(text_of(&after).as_deref(), Some("di prima"));
        assert_eq!(after.iter().find(|(f, _)| *f == extra).map(|(_, b)| b[..3].to_vec()), Some(vec![1, 2, 3]));

        // chi copia nel frattempo non viene sovrascritto
        lend("mio", || write(&Owner::new()?, &[(CF_UNICODETEXT, wide("copiato intanto"))])).unwrap();
        assert_eq!(text_of(&read(&owner).unwrap()).as_deref(), Some("copiato intanto"));

        // se incollare non riesce, gli appunti tornano comunque; da vuoti restano vuoti
        write(&owner, &[]).unwrap();
        assert!(lend("x", || Err("no".into())).is_err());
        assert!(read(&owner).unwrap().is_empty());
    }
}
