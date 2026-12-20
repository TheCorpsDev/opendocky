//! Prova su Windows senza disturbare: un aggancio alla tastiera registra i tasti simulati e li
//! ferma prima che arrivino ai programmi. L'apertura si prova con un .bat che lascia un segno.
//!
//! `prova.exe [app da aprire…]`

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use std::{sync::Mutex, thread, time::Duration};

    use opendocky_actions::execute;
    use opendocky_core::model::Action;
    use windows::Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{
            CallNextHookEx, GetMessageW, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, LLKHF_UP, MSG,
            PostThreadMessageW, SetWindowsHookExW, WH_KEYBOARD_LL, WM_QUIT,
        },
    };

    static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

    unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let key = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            if key.flags.0 & LLKHF_INJECTED.0 != 0 {
                SEEN.lock().unwrap().push(format!(
                    "{}{:02X}{}",
                    if key.flags.0 & LLKHF_UP.0 != 0 { '-' } else { '+' },
                    key.vkCode,
                    if key.flags.0 & LLKHF_EXTENDED.0 != 0 { "e" } else { "" },
                ));
                return LRESULT(1);
            }
        }
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) }.expect("aggancio non riuscito: non premo niente");
    let main_thread = unsafe { GetCurrentThreadId() };
    let apps: Vec<String> = std::env::args().skip(1).collect();

    thread::spawn(move || {
        let wait = |ms| thread::sleep(Duration::from_millis(ms));
        let show = |label: &str, action: Action| {
            SEEN.lock().unwrap().clear();
            let result = execute(&action);
            wait(300);
            println!("{label}: {result:?} {}", SEEN.lock().unwrap().join(" "));
        };
        let hotkey = |keys: &[&str]| Action::Hotkey { keys: keys.iter().map(|k| k.to_string()).collect() };
        let open = |path: String| Action::OpenApp { path, name: String::new(), show_running: false };

        wait(300);
        show("Ctrl+Shift+M", hotkey(&["Ctrl", "Shift", "M"]));
        show("Win+D", hotkey(&["Win", "D"]));
        show("Alt+F4", hotkey(&["Alt", "F4"]));
        show("Ctrl+Plus", hotkey(&["Ctrl", "Plus"]));
        show("@", hotkey(&["@"]));
        show("Ctrl+Su", hotkey(&["Ctrl", "Up"]));
        show("tasto inventato", hotkey(&["Ctrl", "Boh"]));
        for key in opendocky_core::edit::MEDIA_KEYS {
            show(key, Action::Media { key: key.into() });
        }

        let folder = std::env::temp_dir().join("opendocky-prova");
        let mark = folder.join("segno.txt");
        std::fs::create_dir_all(&folder).unwrap();
        let _ = std::fs::remove_file(&mark);
        let script = folder.join("con spazi.bat");
        std::fs::write(&script, "@echo off\r\necho %cd%> \"%~dp0segno.txt\"\r\n").unwrap();
        show("apre un file", open(script.display().to_string()));
        wait(1500);
        println!("  segno: {:?}", std::fs::read_to_string(&mark).map(|s| s.trim().to_string()));
        let _ = std::fs::remove_dir_all(&folder);

        show("file che non c'è", open(r"C:\non\esiste.exe".into()));
        show("app che non c'è", open(r"shell:AppsFolder\Non.Esiste!App".into()));
        for app in apps {
            show(&app.clone(), open(app));
        }

        let _ = unsafe { PostThreadMessageW(main_thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
    });

    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {}
}
