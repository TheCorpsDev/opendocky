//! OpenDocky senza finestra: avvia il motore e mostra i messaggi.
//!
//! `opendocky.exe [--dati <cartella>] [--confronto | --anteprima <file.png>]`

mod compare;

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use opendocky_core::{example, nav::Nav, render::Renderer, store::Store, view};
use opendocky_engine::{default_data_dir, other_software, Event, Options};

const OWN_EXE: &str = "opendocky.exe";

fn argument(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}

/// Disegna la schermata attuale in un PNG, senza toccare il dispositivo.
fn preview(store: &Store, out: &str) -> Result<(), String> {
    let mut library = store.load()?;
    // questo strumento non disegna l'immagine dei display spenti
    library.settings.screen_off_image = None;
    let nav = Nav::new(&library);
    let renderer = Renderer::new(store.images_dir());
    let size = library.settings.display_size;
    let mut sheet = image::RgbImage::new(3 * size + 16, 2 * size + 12);
    for (i, key) in nav.keys(&library).iter().enumerate() {
        let mut overlay = view::overlay_for(*key, 0, 1, false, &Default::default());
        overlay.wall = nav.wall(&library).map(|wall| (wall.to_string(), i));
        let img = renderer.key(*key, &overlay, size);
        let (col, row) = (i as u32 % 3, i as u32 / 3);
        image::imageops::overlay(&mut sheet, &img, i64::from(4 + col * (size + 4)), i64::from(4 + row * (size + 4)));
    }
    sheet.save(out).map_err(|e| e.to_string())?;
    println!("Anteprima salvata in {out} ({})", nav.place(&library));
    Ok(())
}

async fn run() -> Result<(), String> {
    let data_dir = argument("--dati").map(PathBuf::from).unwrap_or_else(default_data_dir);

    let stop = Arc::new(AtomicBool::new(false));
    {
        let stop = stop.clone();
        tokio::spawn(async move {
            let _ = tokio::signal::ctrl_c().await;
            stop.store(true, Ordering::Relaxed);
        });
    }

    let confronto = std::env::args().any(|a| a == "--confronto");
    let anteprima = argument("--anteprima");
    if confronto || anteprima.is_some() {
        let store = Store::new(&data_dir);
        if store.is_empty() {
            store.save(&example::library())?;
        }
        return match anteprima {
            Some(out) => preview(&store, &out),
            None => match other_software(OWN_EXE) {
                Some(name) => Err(format!("è aperto {name}: chiudilo e riprova")),
                None => compare::run(&store, &stop).await,
            },
        };
    }

    println!("Per uscire: Ctrl+C.");
    let options = Options { data_dir, own_exe: OWN_EXE.into(), use_device: true };
    // il programma senza finestra non riceve comandi: il canale resta vuoto
    let (_, commands) = std::sync::mpsc::channel();
    opendocky_engine::run(options, commands, &stop, &AtomicBool::new(false), |event| {
        if let Event::Log { text, .. } = event {
            println!("{text}");
        }
    })
    .await
}

#[cfg(windows)]
fn setup_console() {
    let _ = std::process::Command::new("cmd").args(["/C", "chcp 65001 >nul"]).status();
}

#[cfg(not(windows))]
fn setup_console() {}

#[tokio::main]
async fn main() {
    setup_console();
    if let Err(e) = run().await {
        println!("ERRORE: {e}");
        println!("Premi Invio per chiudere.");
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        std::process::exit(1);
    }
}
