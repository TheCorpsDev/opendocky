//! Quello che serve solo alla finestra non si legge mentre è chiusa.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::channel,
    },
    time::Duration,
};

use opendocky_engine::{Event, Options, run};

#[test]
fn dials_are_read_only_while_the_window_is_visible() {
    let data_dir = std::env::temp_dir().join(format!("opendocky-test-finestra-{}", std::process::id()));
    let (stop, visible) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (events, seen) = channel();
    let (_commands, waiting) = channel();
    let engine = {
        let (stop, visible) = (stop.clone(), visible.clone());
        let options = Options { data_dir: data_dir.clone(), own_exe: "prova.exe".into(), use_device: false };
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
            runtime.block_on(run(options, waiting, &stop, &visible, |event| drop(events.send(event)))).unwrap();
        })
    };
    // la prima schermata dice che il motore è partito
    while !matches!(seen.recv_timeout(Duration::from_secs(30)).expect("il motore parte"), Event::Screen(_)) {}
    std::thread::sleep(Duration::from_millis(1200));
    assert!(!seen.try_iter().any(|event| matches!(event, Event::Dials { .. })), "a finestra chiusa non si leggono");

    visible.store(true, Ordering::Relaxed);
    while !matches!(seen.recv_timeout(Duration::from_secs(5)).expect("aperta la finestra arrivano i livelli"), Event::Dials { .. }) {}

    stop.store(true, Ordering::Relaxed);
    engine.join().unwrap();
    let _ = std::fs::remove_dir_all(&data_dir);
}
