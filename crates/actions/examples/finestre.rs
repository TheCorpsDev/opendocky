//! Prova su Windows: un'app già aperta e ridotta a icona deve tornare davanti, senza una seconda
//! copia. Usa una finestra propria (una copia del programma di nome `opendocky-finestra.exe`) e,
//! se indicate, delle app dell'elenco, da lanciare solo se non sono già aperte.
//!
//! `finestre.exe [shell:AppsFolder\…]`, oppure `finestre.exe --cerca` per vedere, senza toccare
//! niente, quali app installate risultano aperte in una finestra.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use std::{thread, time::Duration};

    use opendocky_actions::{Runner, execute, window_of};
    use opendocky_core::model::Action;
    use windows::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DispatchMessageW, GetForegroundWindow, IsIconic, MSG, PM_REMOVE, PeekMessageW,
            PostMessageW, SW_MINIMIZE, SetForegroundWindow, ShowWindow, WINDOW_EX_STYLE, WM_CLOSE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        },
        core::w,
    };

    let wait = |ms| thread::sleep(Duration::from_millis(ms));
    let own = std::env::current_exe().unwrap();

    if own.file_name().unwrap() == "opendocky-finestra.exe" {
        // ogni copia avviata lascia una riga: così si contano
        use std::io::Write;
        let log = own.with_file_name("avvii.txt");
        writeln!(std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap(), "avvio").unwrap();
        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0), w!("STATIC"), w!("Prova OpenDocky"), style, 100, 100, 400, 200, None, None, None, None,
            )
        }
        .unwrap();
        let mut message = MSG::default();
        for _ in 0..1500 {
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                if message.message == WM_CLOSE {
                    return;
                }
                unsafe { DispatchMessageW(&message) };
            }
            wait(10);
        }
        return;
    }

    if std::env::args().any(|a| a == "--cerca") {
        for app in opendocky_apps::list().unwrap_or_default() {
            if window_of(&format!("{}{}", opendocky_apps::PREFIX, app.id)).is_some() {
                println!("aperta: {}", app.name);
            }
        }
        return;
    }

    let folder = std::env::temp_dir().join("opendocky-finestre");
    std::fs::create_dir_all(&folder).unwrap();
    let copy = folder.join("opendocky-finestra.exe");
    std::fs::copy(&own, &copy).unwrap();
    let _ = std::fs::remove_file(folder.join("avvii.txt"));

    let mut targets = vec![copy.display().to_string()];
    for app in std::env::args().skip(1) {
        if window_of(&app).is_some() {
            println!("{app}: già aperta, non la tocco");
        } else {
            targets.push(app);
        }
    }

    for target in targets {
        let open = Action::OpenApp { path: target.clone(), name: String::new(), show_running: false };
        let first = execute(&open);
        let mut found = None;
        for _ in 0..40 {
            wait(250);
            found = window_of(&target);
            if found.is_some() {
                break;
            }
        }
        let Some(window) = found else {
            println!("{target}: {first:?}, ma la finestra non si trova");
            continue;
        };
        wait(1500);
        let _ = unsafe { ShowWindow(window, SW_MINIMIZE) };
        wait(1500);
        let hidden = unsafe { IsIconic(window) }.as_bool();
        let second = execute(&open);
        wait(1500);
        println!(
            "{target}: aperta {first:?}, ridotta {hidden}; ripremuta {second:?}: ridotta ancora {}, davanti {}, stessa finestra {}",
            unsafe { IsIconic(window) }.as_bool(),
            unsafe { GetForegroundWindow() } == window,
            window_of(&target) == Some(window),
        );
        let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, Default::default(), Default::default()) };
        wait(1000);
    }

    // una scorciatoia chiesta dalla nostra finestra deve andare a quella usata prima
    {
        let pump = |ms: u64| {
            let mut message = MSG::default();
            for _ in 0..ms / 10 {
                while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                    unsafe { DispatchMessageW(&message) };
                }
                wait(10);
            }
        };
        let path = copy.display().to_string();
        let open = Action::OpenApp { path: path.clone(), name: String::new(), show_running: false };
        let _ = execute(&open);
        wait(1500);
        let other = window_of(&path).expect("finestra di prova");
        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
        let ours = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("La nostra"), style, 150, 150, 400, 200, None, None, None, None)
        }
        .unwrap();
        // il tocco a vuoto di un'azione ci dà il permesso di passare davanti
        let _ = execute(&Action::Hotkey { keys: vec!["F24".into()] });
        let _ = unsafe { SetForegroundWindow(ours) };
        pump(800);
        let before = unsafe { GetForegroundWindow() } == ours;
        let runner = Runner::default();
        runner.run_elsewhere(Action::Hotkey { keys: vec!["F24".into()] });
        pump(1200);
        println!(
            "scorciatoia dalla nostra finestra: eravamo davanti {before}, passa alla precedente {}",
            unsafe { GetForegroundWindow() } == other,
        );
        let _ = unsafe { PostMessageW(Some(other), WM_CLOSE, Default::default(), Default::default()) };
        wait(1000);
    }

    let starts = std::fs::read_to_string(folder.join("avvii.txt")).unwrap_or_default();
    println!("copie avviate della finestra di prova: {}", starts.lines().count());
    wait(500);
    let _ = std::fs::remove_dir_all(&folder);
}
