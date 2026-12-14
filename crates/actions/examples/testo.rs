//! Prova su Windows della scrittura di testo e password, solo dentro una finestra propria con un
//! campo di testo: niente viene scritto in programmi di altri. Se la finestra non riesce a passare
//! davanti, la prova si ferma senza scrivere.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use std::{thread, time::Duration};

    use opendocky_actions::{execute, seal_secret, window_of};
    use opendocky_core::model::{Action, WindowOp};
    use windows::{
        Win32::{
            Foundation::HWND,
            UI::{
                Input::KeyboardAndMouse::{GetFocus, SetFocus},
                WindowsAndMessaging::{
                    CreateWindowExW, DispatchMessageW, ES_AUTOHSCROLL, GetForegroundWindow, ES_MULTILINE, GetWindowTextW, MSG, PM_REMOVE,
                    PeekMessageW, SetWindowTextW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
                },
            },
        },
        core::{PCWSTR, w},
    };

    // `--piano "testo"`: dice quali caratteri si scrivono con i tasti veri, senza scrivere niente
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--piano") {
        let text = args.next().unwrap_or_else(|| "prova prova, sasizza cu du ova — Ciao È @#€ {} 😀".into());
        let plan = opendocky_actions::typing_plan(&text);
        let bare: String = plan.iter().filter(|(_, real)| !real).map(|(c, _)| *c).collect();
        println!("{} caratteri, {} con i tasti della tastiera; nudi: «{bare}»", plan.len(), plan.iter().filter(|(_, real)| *real).count());
        return;
    }

    let wait = |ms| thread::sleep(Duration::from_millis(ms));
    // una finestra con un campo di testo dentro: il testo si legge dal campo
    let parent = unsafe {
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("Prova testo OpenDocky"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 600, 300, None, None, None, None)
    }
    .unwrap();
    let field = WINDOW_STYLE((ES_MULTILINE | ES_AUTOHSCROLL) as u32) | WS_CHILD | WS_VISIBLE;
    let edit = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), w!(""), field, 10, 10, 500, 200, Some(parent), None, None, None) }.unwrap();
    let handle = edit.0 as isize;
    let front_handle = parent.0 as isize;
    let own = std::env::current_exe().unwrap().display().to_string();

    let worker = thread::spawn(move || {
        let edit = HWND(handle as *mut _);
        let parent = HWND(front_handle as *mut _);
        let read = || {
            let mut buffer = [0u16; 512];
            let n = unsafe { GetWindowTextW(edit, &mut buffer) } as usize;
            String::from_utf16_lossy(&buffer[..n])
        };
        let clear = || unsafe { SetWindowTextW(edit, PCWSTR::null()).unwrap() };
        let front = Action::Window { op: WindowOp::Restore, path: own, name: String::new(), front: false };
        println!("davanti: {:?}", execute(&front));
        wait(800);
        // niente si scrive se davanti non c'è davvero la finestra di prova: i tasti andrebbero a un altro programma
        if unsafe { GetForegroundWindow() } != parent {
            println!("la finestra di prova non è in primo piano: non scrivo niente");
            std::process::exit(1);
        }
        wait(500);
        let text = |text: &str, enter| Action::Text { text: text.into(), enter, paste: false };

        println!("testo: {:?}", execute(&text("Ciao, è l'ora: 25€ — «ok» @#\\ ✓ 😀", false)));
        wait(600);
        println!("  letto: {:?}", read());
        clear();
        println!("a capo: {:?}", execute(&text("riga1\nriga2", true)));
        wait(600);
        println!("  letto: {:?}", read());
        clear();

        let secret = seal_secret("Pa$$w0rd-àé!").unwrap();
        println!("cifrata ({} caratteri), contiene la password in chiaro: {}", secret.len(), secret.contains("Pa$$"));
        println!("password: {:?}", execute(&Action::Password { secret: secret.clone(), enter: false }));
        wait(600);
        println!("  letto: {:?}", read());
        clear();
        println!("password rovinata: {:?}", execute(&Action::Password { secret: "AAAA".into(), enter: false }));
        println!("password vuota: {:?}", execute(&Action::Password { secret: String::new(), enter: false }));
        println!("testo vuoto: {:?}", execute(&text("", false)));
        let _ = window_of;
        std::process::exit(0);
    });

    let mut message = MSG::default();
    let mut said = false;
    loop {
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            // senza TranslateMessage i tasti non diventano caratteri, come in qualunque programma
            unsafe {
                _ = TranslateMessage(&message);
                DispatchMessageW(&message)
            };
        }
        // il fuoco si dà dal thread che ha creato la finestra, e solo quando è davvero in primo piano
        if unsafe { GetForegroundWindow() } == parent {
            let r = unsafe { SetFocus(Some(edit)) };
            if !said {
                said = true;
                println!("fuoco dato: {:?}, ora: {:?}", r.is_ok(), unsafe { GetFocus() } == edit);
            }
        }
        thread::sleep(Duration::from_millis(5));
        if worker.is_finished() {
            break;
        }
    }
}
