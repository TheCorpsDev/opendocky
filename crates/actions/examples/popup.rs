//! Mostra il popup del volume con valori finti, senza toccare l'audio, e dice se ha preso il fuoco.
//!
//! `popup.exe`, o `popup.exe sopra` per la posizione sopra il riquadro di Windows.

#[cfg(windows)]
fn main() {
    use opendocky_core::{popup::Popup, render::Renderer};
    use std::{thread::sleep, time::Duration};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, IsWindowVisible,
    };

    let renderer = Renderer::new(std::env::temp_dir());
    let before = unsafe { GetForegroundWindow() };
    let raised = std::env::args().any(|a| a == "sopra");
    for percent in [40, 42, 44] {
        let content = Popup { percent, icon: Some("music".into()), ..Default::default() };
        opendocky_actions::show_popup(&renderer, &content, true, raised);
        sleep(Duration::from_millis(250));
    }
    let window = unsafe { FindWindowW(windows::core::w!("OpenDockyPopup"), None) }.expect("la finestra non c'è");
    let mut rect = Default::default();
    unsafe { GetWindowRect(window, &mut rect) }.expect("misure");
    println!("visibile: {} | misure: {}x{} in {},{}", unsafe { IsWindowVisible(window) }.as_bool(), rect.right - rect.left, rect.bottom - rect.top, rect.left, rect.top);
    println!("stile: {:#010x}", unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) });
    println!("fuoco invariato: {}", unsafe { GetForegroundWindow() } == before);
    sleep(Duration::from_millis(2000));
    println!("sparito da solo: {}", !unsafe { IsWindowVisible(window) }.as_bool());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Funziona solo su Windows.");
}
