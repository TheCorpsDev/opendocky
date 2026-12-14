//! `--confronto`: mostra immagini da 60 px sulla riga sopra e da 64 px sulla riga sotto,
//! per scegliere quale riempie meglio i display. Si risponde premendo un tasto.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use image::{Rgb, RgbImage};
use opendocky_core::{
    input::Input,
    model::{Key, TitlePosition},
    render::{Overlay, Renderer},
    store::Store,
};
use opendocky_device::Akp03;


/// Cornice bianca di 2 pixel sul bordo: si vede se l'immagine è tagliata o lascia un margine.
fn framed(renderer: &Renderer, size: u32) -> RgbImage {
    let key = Key {
        title: format!("{size} px"),
        icon: Some("grid".into()),
        color: Some(if size == 60 { "#1E4D7A".into() } else { "#12633F".into() }),
        title_position: TitlePosition::Bottom,
        ..Default::default()
    };
    let mut img = renderer.key(Some(&key), &Overlay::default(), size);
    for i in 0..size {
        for edge in [0, 1, size - 2, size - 1] {
            img.put_pixel(i, edge, Rgb([255, 255, 255]));
            img.put_pixel(edge, i, Rgb([255, 255, 255]));
        }
    }
    img
}

pub async fn run(store: &Store, stop: &AtomicBool) -> Result<(), String> {
    let Some(device) = Akp03::open().await? else {
        return Err("AKP03E non trovato".into());
    };
    let mut library = store.load()?;
    let renderer = Renderer::new(store.images_dir());
    let (small, large) = (framed(&renderer, 60), framed(&renderer, 64));
    let images: Vec<RgbImage> = (0..6).map(|i| if i < 3 { small.clone() } else { large.clone() }).collect();
    device.set_brightness(80).await?;
    device.draw(&images).await?;

    println!("\nSopra: immagini da 60 px. Sotto: da 64 px. Guarda la cornice bianca.");
    println!("Premi un TASTO della riga che si vede meglio (cornice intera, senza margine nero).");
    println!("Se sono uguali, premi un tasto TONDO.");

    let mut alive = Instant::now();
    let choice = loop {
        if stop.load(Ordering::Relaxed) {
            device.shutdown().await;
            return Ok(());
        }
        match device.read(Duration::from_millis(100)).await? {
            Some(Input::Key { index, pressed: true }) => break Some(if index < 3 { 60 } else { 64 }),
            Some(Input::Button { pressed: true, .. }) => break None,
            _ => {}
        }
        if alive.elapsed() >= Duration::from_secs(10) {
            device.keep_alive().await?;
            alive = Instant::now();
        }
    };

    match choice {
        Some(size) => {
            library.settings.display_size = size;
            println!("Scelta: {size} px. Salvata nelle impostazioni.");
        }
        None => println!("Scelta: sono uguali. Resta {} px.", library.settings.display_size),
    }
    store.save_settings(&library.settings)?;
    device.shutdown().await;
    println!("Fatto. Premi Invio per chiudere.");
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    Ok(())
}
