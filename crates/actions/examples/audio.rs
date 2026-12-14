//! Prova del mixer su Windows, lasciando tutto com'era. Per le app usa un suono muto proprio (una
//! copia del programma di nome `opendocky-suono.exe`); il volume generale si muove di 2 punti e torna.
//!
//! `audio.exe`, oppure `audio.exe --elenco` per leggere soltanto. `audio.exe --suona` fa solo da
//! suono muto per mezzo minuto; `audio.exe --cambia -30` ne cambia il volume, come farebbe Windows;
//! `audio.exe --generale 40` porta lì il volume generale, come la ghiera nella finestra.
//! `audio.exe --riconosci` dice, senza cambiare niente, quali app dell'elenco stanno usando l'audio.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use std::{process::Command, thread, time::Duration};

    use opendocky_actions::{Report, Runner, master, sessions, set_master};
    use opendocky_core::{
        controller::{Audio, AudioChange},
        model::AppRef,
    };
    use windows::{
        Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_LOOP, SND_MEMORY},
        core::PCWSTR,
    };

    let wait = |ms| thread::sleep(Duration::from_millis(ms));
    let own = std::env::current_exe().unwrap();
    let argument = std::env::args().nth(1).unwrap_or_default();

    if argument == "--suona" {
        // un secondo di silenzio a 8 kHz, 16 bit, mono, ripetuto
        let data = 16000u32;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + data).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        for field in [1u16, 1] {
            wav.extend(field.to_le_bytes());
        }
        for field in [8000u32, 16000] {
            wav.extend(field.to_le_bytes());
        }
        for field in [2u16, 16] {
            wav.extend(field.to_le_bytes());
        }
        wav.extend(b"data");
        wav.extend(data.to_le_bytes());
        wav.resize(wav.len() + data as usize, 0);
        let _ = unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_LOOP) };
        wait(30_000);
        return;
    }
    if argument == "--elenco" {
        println!("generale: {:?}", master());
        for (name, state) in sessions().unwrap_or_default() {
            println!("{name}: {state:?}");
        }
        return;
    }

    use AudioChange::{By, ToggleMute};

    let runner = Runner::default();
    if argument == "--riconosci" {
        let installed = opendocky_apps::list().unwrap();
        let ask = installed.iter().enumerate().map(|(index, app)| {
            let path = format!("{}{}", opendocky_apps::PREFIX, app.id);
            (index, Some(vec![AppRef { name: app.name.clone(), path }]))
        });
        runner.dials(Vec::new(), ask.collect());
        for _ in 0..120 {
            wait(500);
            if let Some(Report::Dials(levels)) = runner.reports().into_iter().next() {
                println!("app nell'elenco: {}", installed.len());
                for level in levels.iter().filter(|l| !l.missing) {
                    println!("riconosciuta: {} {}%", level.name, level.percent);
                }
                break;
            }
        }
        return;
    }
    if argument == "--generale" {
        let percent = std::env::args().nth(2).and_then(|d| d.parse().ok()).expect("serve il valore");
        runner.audio(Audio { knob: None, apps: None, change: AudioChange::To(percent), popup: false });
        wait(300);
        println!("{:?}", master());
        return;
    }
    if argument == "--cambia" {
        let delta = std::env::args().nth(2).and_then(|d| d.parse().ok()).unwrap_or(0);
        runner.audio(Audio { knob: None, apps: Some(vec!["opendocky-suono".into()]), change: AudioChange::By(delta), popup: false });
        wait(500);
        return;
    }
    let ask = |label: &str, apps: Option<&[&str]>, change| {
        let apps = apps.map(|a| a.iter().map(|&s| s.into()).collect());
        runner.audio(Audio { knob: Some(0), apps, change, popup: false });
        wait(500);
        for report in runner.reports() {
            match report {
                Report::Level(l) => println!("{label}: {} {}% muto={} assente={}", l.name, l.percent, l.muted, l.missing),
                Report::Failed(e) => println!("{label}: NON RIUSCITO {e}"),
                Report::Dials(_) => {}
            }
        }
    };

    let copy = std::env::temp_dir().join("opendocky-suono.exe");
    std::fs::copy(&own, &copy).unwrap();
    let mut sound = Command::new(&copy).arg("--suona").spawn().unwrap();
    wait(2000);
    let app: &[&str] = &["non-esiste", "OpenDocky-Suono.exe"];
    ask("app com'è (+0 sul volume pieno)", Some(app), By(100));
    ask("app -30", Some(app), By(-30));
    ask("app muto", Some(app), ToggleMute);
    ask("app +2 toglie il muto", Some(app), By(2));
    ask("app muto", Some(app), ToggleMute);
    ask("app di nuovo", Some(app), ToggleMute);
    ask("app rimessa al massimo", Some(app), By(100));
    // come quelle scelte con "Altro file…": si riconoscono dal percorso, non dal nome
    let chosen = AppRef { name: "Suono scelto".into(), path: copy.to_string_lossy().into_owned() };
    for delta in [-10, 100] {
        runner.audio(Audio { knob: Some(0), apps: Some(vec![chosen.clone()]), change: By(delta), popup: false });
        wait(500);
        for report in runner.reports() {
            if let Report::Level(l) = report {
                println!("app scelta dal file {delta:+}: {} {}% assente={}", l.name, l.percent, l.missing);
            }
        }
    }
    ask("app che non suona", Some(&["non-esiste"]), By(2));
    ask("nessuna app scelta", Some(&[]), By(2));
    let _ = sound.kill();
    let _ = sound.wait();
    let _ = std::fs::remove_file(&copy);

    let before = master().unwrap();
    let step: i16 = if before.percent >= 50 { -2 } else { 2 };
    println!("generale prima: {}% muto={}", before.percent, before.muted);
    if !before.muted {
        ask("generale uno scatto", None, By(step));
        ask("generale e ritorno", None, By(-step));
        ask("generale muto", None, ToggleMute);
        ask("generale di nuovo", None, ToggleMute);
    }
    // come dalla ghiera nella finestra: valore preciso, senza risposta
    let target = if before.percent >= 50 { before.percent - 3 } else { before.percent + 3 };
    ask("generale al valore", None, AudioChange::To(target));
    println!("generale impostato a {target}%: {}%", master().unwrap().percent);
    set_master(before).unwrap();
    let after = master().unwrap();
    println!("generale dopo: {}% muto={}", after.percent, after.muted);
}
