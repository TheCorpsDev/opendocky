//! La finestra del popup del volume: sopra le altre, senza prendere il fuoco e senza intercettare i
//! clic. Resta un momento e sfuma. Deriva dal popup del plugin Mixer.

use std::{
    sync::{OnceLock, mpsc},
    thread,
    time::{Duration, Instant},
};

use opendocky_core::popup::{PopupImage, SIZE as POPUP_SIZE, Theme};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::{
            AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint, ReleaseDC, SelectObject,
        },
        System::{LibraryLoader::GetModuleHandleW, Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RegGetValueW}},
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext},
            Shell::{QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DispatchMessageW, HWND_TOPMOST, MSG, PM_REMOVE, PeekMessageW, RegisterClassW,
                SPI_GETWORKAREA, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
                SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSW,
                WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
    core::{PCWSTR, w},
};

/// Quanto resta prima di sfumare.
const VISIBLE: Duration = Duration::from_millis(1500);
const FADE_STEP: u8 = 32;
const CLASS: PCWSTR = w!("OpenDockyPopup");

/// Distanza dal fondo dell'area libera: la stessa del riquadro del volume di Windows.
const MARGIN: f32 = 12.0;
const GAP: f32 = 8.0;

/// Un disegno e se va messo sopra il riquadro di Windows invece che al suo posto.
type Shown = (PopupImage, bool);

/// Mostra il popup (o aggiorna quello che c'è). Restituisce subito.
pub fn show(image: PopupImage, raised: bool) {
    static QUEUE: OnceLock<mpsc::Sender<Shown>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (send, receive) = mpsc::channel();
        thread::spawn(move || run(receive));
        send
    });
    let _ = queue.send((image, raised));
}

/// Davanti c'è qualcosa a schermo intero (gioco, video, presentazione).
pub fn full_screen() -> bool {
    unsafe { SHQueryUserNotificationState() }
        .is_ok_and(|state| [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE].contains(&state))
}

/// La scala dello schermo principale (1 = 96 punti per pollice).
pub fn scale() -> f32 {
    unsafe {
        // senza questo un programma non preparato agli schermi densi si sente rispondere 96
        let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let (mut x, mut y) = (0u32, 0u32);
        let found = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        SetThreadDpiAwarenessContext(before);
        if found.is_ok() && x > 0 { x as f32 / 96.0 } else { 1.0 }
    }
}

fn setting(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    let data = std::ptr::from_mut(&mut value).cast();
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(data), Some(&mut size)) }
        .is_ok()
        .then_some(value)
}

/// La tonalità del colore principale che Windows usa nei suoi cursori: più chiara sul tema scuro,
/// più scura su quello chiaro. La tavolozza è di 8 colori RGBA, dal più chiaro al più scuro.
fn shade(light: bool) -> Option<[u8; 3]> {
    let mut palette = [0u8; 32];
    let mut size = palette.len() as u32;
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent");
    let data = palette.as_mut_ptr().cast();
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("AccentPalette"), RRF_RT_REG_BINARY, None, Some(data), Some(&mut size)) }.ok().ok()?;
    let at = if light { 16 } else { 4 };
    (size == 32).then(|| [palette[at], palette[at + 1], palette[at + 2]])
}

/// Tema e colore principale scelti in Windows.
pub fn theme() -> Theme {
    let light = setting(w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("SystemUsesLightTheme")) == Some(1);
    let mut theme = Theme { light, ..Theme::default() };
    if let Some(color) = shade(theme.light) {
        theme.accent = color;
    } else if let Some(color) = setting(w!(r"Software\Microsoft\Windows\DWM"), w!("AccentColor")) {
        // scritto come ABGR
        theme.accent = [color as u8, (color >> 8) as u8, (color >> 16) as u8];
    }
    theme
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(window, message, w, l) }
}

fn create() -> Option<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let class = WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: instance.into(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            CLASS,
            w!("Volume"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .ok()
    }
}

/// In basso al centro dell'area libera dello schermo principale.
fn position(image: &PopupImage, raised: bool) -> POINT {
    let mut area = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(std::ptr::from_mut(&mut area).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    let above = if raised { POPUP_SIZE.1 + GAP } else { 0.0 };
    let margin = ((MARGIN + above) * scale()).round() as i32;
    POINT {
        x: area.left + (area.right - area.left - image.width as i32) / 2,
        y: area.bottom - image.height as i32 - margin,
    }
}

/// Dà alla finestra il disegno, con la trasparenza di ogni punto.
fn paint(window: HWND, shown: &Shown, alpha: u8) {
    let (image, raised) = shown;
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: image.width as i32,
            // dall'alto verso il basso
            biHeight: -(image.height as i32),
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        if let Ok(bitmap) = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let target = std::slice::from_raw_parts_mut(bits.cast::<u8>(), image.rgba.len());
            // Windows li vuole in ordine BGRA
            for (to, from) in target.as_chunks_mut::<4>().0.iter_mut().zip(image.rgba.as_chunks::<4>().0) {
                to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
            }
            let old = SelectObject(memory, bitmap.into());
            let size = SIZE { cx: image.width as i32, cy: image.height as i32 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(
                window,
                Some(screen),
                Some(&position(image, *raised)),
                Some(&size),
                Some(memory),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(memory, old);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
    }
}

fn pump() {
    let mut message = MSG::default();
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn run(receive: mpsc::Receiver<Shown>) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let Some(window) = create() else { return };
    // il disegno in vista, da quando, e quanto è opaco
    let mut shown: Option<(Shown, Instant, u8)> = None;
    loop {
        let wait = match &shown {
            None => Duration::from_millis(100),
            Some((_, at, _)) if at.elapsed() < VISIBLE => (VISIBLE - at.elapsed()).min(Duration::from_millis(50)),
            Some(_) => Duration::from_millis(15),
        };
        match receive.recv_timeout(wait) {
            Ok(mut image) => {
                // ne contano solo gli ultimi: scatti di fila non devono fare la coda
                while let Ok(next) = receive.try_recv() {
                    image = next;
                }
                paint(window, &image, 255);
                unsafe {
                    let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
                    let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
                shown = Some((image, Instant::now(), 255));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Some((image, at, alpha)) = &mut shown
                    && at.elapsed() >= VISIBLE {
                        *alpha = alpha.saturating_sub(FADE_STEP);
                        if *alpha == 0 {
                            unsafe {
                                let _ = ShowWindow(window, SW_HIDE);
                            }
                            shown = None;
                        } else {
                            paint(window, image, *alpha);
                        }
                    }
            }
        }
        pump();
    }
}
