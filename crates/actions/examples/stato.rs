//! Prova su Windows delle azioni sulle finestre (riduci, ingrandisci, ripristina), solo su una
//! finestra propria: una copia del programma di nome `opendocky-stato.exe` che ne apre una vuota.
//! Non tocca le finestre di nessun altro: quella in primo piano si prova solo se è davvero la sua.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use std::{process::Command, thread, time::Duration};

    use opendocky_actions::{Runner, execute, window_of};
    use opendocky_core::model::{Action, AppRef, WindowOp};
    use windows::{
        Win32::{
            Foundation::HWND,
            UI::WindowsAndMessaging::{
                CreateWindowExW, DispatchMessageW, GetForegroundWindow, IsIconic, IsZoomed, MSG, PM_REMOVE, PeekMessageW,
                WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
            },
        },
        core::w,
    };

    let wait = |ms| thread::sleep(Duration::from_millis(ms));
    let own = std::env::current_exe().unwrap();

    if own.file_name().unwrap() == "opendocky-stato.exe" {
        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
        unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("Prova OpenDocky"), style, 100, 100, 400, 200, None, None, None, None)
        }
        .unwrap();
        let mut message = MSG::default();
        for _ in 0..4000 {
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
            wait(10);
        }
        return;
    }

    let copy = std::env::temp_dir().join("opendocky-stato.exe");
    std::fs::copy(&own, &copy).unwrap();
    let mut child = Command::new(&copy).spawn().unwrap();
    wait(1500);
    let path = copy.display().to_string();
    let Some(window) = window_of(&path) else {
        println!("la finestra di prova non si trova");
        let _ = child.kill();
        let _ = child.wait();
        return;
    };

    // `--davanti`: porta la finestra in primo piano e la tiene qualche secondo, per provare chi la guarda
    if std::env::args().any(|a| a == "--davanti") {
        let on = |op| Action::Window { op, path: path.clone(), name: String::new(), front: false };
        let _ = execute(&on(WindowOp::Maximize));
        wait(9000);
        let _ = child.kill();
        let _ = child.wait();
        return;
    }

    // `--giro`: davanti, ridotta, di nuovo davanti, chiusa: per provare chi segue la finestra in primo piano
    if std::env::args().any(|a| a == "--giro") {
        let on = |op| Action::Window { op, path: path.clone(), name: String::new(), front: false };
        for op in [WindowOp::Maximize, WindowOp::Minimize, WindowOp::Maximize] {
            let _ = execute(&on(op));
            // si dice anche se davanti c'è davvero la finestra di prova: chi usa il PC può cambiarla
            for _ in 0..5 {
                wait(1000);
                println!("{op:?}, davanti: {}", if unsafe { GetForegroundWindow() } == window { "prova" } else { "altro" });
            }
        }
        let _ = child.kill();
        println!("chiusa");
        return;
    }

    let state = |window: HWND| unsafe {
        match (IsIconic(window).as_bool(), IsZoomed(window).as_bool()) {
            (true, _) => "a icona",
            (false, true) => "ingrandita",
            _ => "normale",
        }
    };
    let on = |op| Action::Window { op, path: path.clone(), name: "Prova".into(), front: false };
    let run = |label: &str, action: &Action, window: HWND| {
        let result = execute(action);
        wait(900);
        println!("{label}: {result:?} → {}", state(window));
    };
    use WindowOp::{Maximize, Minimize, Restore, ToggleMaximize};
    println!("all'inizio: {}", state(window));
    run("ingrandisci", &on(Maximize), window);
    run("riporta normale", &on(Restore), window);
    run("riduci a icona", &on(Minimize), window);
    run("riporta da icona", &on(Restore), window);
    run("alterna (ingrandisce)", &on(ToggleMaximize), window);
    run("alterna (riporta)", &on(ToggleMaximize), window);
    run("riduci", &on(Minimize), window);
    run("ingrandisci da icona", &on(Maximize), window);
    run("normale", &on(Restore), window);

    // quale profilo riguarda l'app in primo piano (solo se davanti c'è la finestra di prova)
    run("di nuovo davanti", &on(Maximize), window);
    if unsafe { GetForegroundWindow() } == window {
        let runner = Runner::default();
        let app = |name: &str, path: &str| AppRef { name: name.into(), path: path.into() };
        runner.front(vec![("altro".into(), app("Altro", r"C:\x\altro.exe")), ("giochi".into(), app("Prova", &path))]);
        wait(600);
        println!("profilo dell'app in primo piano: {:?}", runner.reports().map(|r| format!("{r:?}")).collect::<Vec<_>>());
        runner.front(vec![("altro".into(), app("Altro", r"C:\x\altro.exe"))]);
        wait(600);
        println!("senza profilo per questa app: {:?}", runner.reports().map(|r| format!("{r:?}")).collect::<Vec<_>>());
    }
    run("normale", &on(Restore), window);

    // la finestra in primo piano, solo se è la nostra
    let front = Action::Window { op: Minimize, path: String::new(), name: String::new(), front: true };
    if unsafe { GetForegroundWindow() } == window {
        run("in primo piano: riduci", &front, window);
    } else {
        println!("in primo piano: non è la finestra di prova, salto (non tocco quelle degli altri)");
    }

    let missing = Action::Window { op: Minimize, path: r"C:\niente\non-esiste.exe".into(), name: "Non esiste".into(), front: false };
    println!("app senza finestre: {:?}", execute(&missing));
    // chiusura: solo della finestra di prova
    let exists = || window_of(&path).is_some();
    println!("prima di chiudere: finestra presente = {}", exists());
    println!("chiudi la finestra: {:?}", execute(&on(WindowOp::Close)));
    wait(1200);
    println!("dopo: finestra presente = {}", exists());
    println!("chiudi l'app senza finestre: {:?}", execute(&on(WindowOp::CloseApp)));
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_file(&copy);
}
