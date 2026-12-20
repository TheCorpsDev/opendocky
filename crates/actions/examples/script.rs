//! Prova delle finestre aperte da uno script: un .bat avvia questo stesso programma con `--finestra`,
//! che apre una finestra propria. Si agisce solo se la finestra ricordata ha il titolo atteso.
//!
//! cargo zigbuild --target x86_64-pc-windows-gnu -p opendocky-actions --example script
#[cfg(windows)]
const TITLE: &str = "OpenDocky prova script";

/// La finestra di prova; si chiude da sola dopo un minuto.
#[cfg(windows)]
fn own_window() {
    use std::{thread::sleep, time::{Duration, Instant}};

    use windows::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DispatchMessageW, IsWindow, MSG, PM_REMOVE, PeekMessageW, SetForegroundWindow,
            WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        },
        core::{HSTRING, w},
    };

    let title = HSTRING::from(TITLE);
    let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
    let window = unsafe {
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), &title, style, 200, 200, 360, 140, None, None, None, None)
    }
    .unwrap();
    let _ = unsafe { SetForegroundWindow(window) };
    let start = Instant::now();
    while unsafe { IsWindow(Some(window)) }.as_bool() && start.elapsed() < Duration::from_secs(60) {
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&message) };
        }
        sleep(Duration::from_millis(20));
    }
}

#[cfg(windows)]
fn main() {
    use std::{thread::sleep, time::Duration};

    use opendocky_actions::{execute, window_of};
    use opendocky_core::model::{Action, WindowOp};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IsIconic};

    if std::env::args().any(|a| a == "--finestra") {
        return own_window();
    }
    let dir = std::env::temp_dir().join("opendocky-prova-script");
    std::fs::create_dir_all(&dir).unwrap();
    let bat = dir.join("avvio.bat");
    let me = std::env::current_exe().unwrap();
    std::fs::write(&bat, format!("@echo off\r\nstart \"\" \"{}\" --finestra\r\n", me.display())).unwrap();
    let target = bat.to_string_lossy().into_owned();

    let open = Action::OpenApp { path: target.clone(), name: "prova".into(), show_running: false };
    let act = |op| execute(&Action::Window { op, path: target.clone(), name: "prova".into(), front: false });
    let title = |w| {
        let mut text = [0u16; 128];
        let length = unsafe { GetWindowTextW(w, &mut text) }.max(0) as usize;
        String::from_utf16_lossy(&text[..length])
    };
    println!("prima: {:?}", window_of(&target).map(title));
    println!("avvio: {:?}", execute(&open));
    sleep(Duration::from_secs(6));
    let Some(found) = window_of(&target) else { return println!("nessuna finestra ricordata") };
    let name = title(found);
    println!("ricordata: {name}");
    if name != TITLE {
        return println!("non è la nostra: non la tocco");
    }
    println!("riduci: {:?}", act(WindowOp::Minimize));
    sleep(Duration::from_millis(900));
    println!("ridotta: {}", unsafe { IsIconic(found) }.as_bool());
    println!("riapro: {:?}", execute(&open));
    sleep(Duration::from_millis(900));
    println!("tornata: {}", !unsafe { IsIconic(found) }.as_bool());
    println!("chiudi: {:?}", act(WindowOp::CloseApp));
    sleep(Duration::from_millis(1500));
    println!("dopo: {:?}", window_of(&target).map(title));
}

#[cfg(not(windows))]
fn main() {}
