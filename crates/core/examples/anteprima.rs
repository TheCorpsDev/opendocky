//! Disegna tutte le pagine e cartelle dei profili di esempio in un'unica immagine,
//! per controllare i tasti senza dispositivo:
//! `cargo run -p opendocky-core --example anteprima -- anteprima.png`

use image::{imageops, Rgb, RgbImage};
use opendocky_core::{
    example,
    model::Action,
    render::{Overlay, Renderer},
};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "anteprima.png".into());
    let library = example::library();
    let renderer = Renderer::new("images");
    let size = library.settings.display_size;

    let mut screens = Vec::new();
    for profile in &library.profiles {
        screens.extend(profile.pages.iter().map(|p| &p.keys));
        screens.extend(profile.folders.values().flat_map(|f| &f.pages).map(|p| &p.keys));
    }

    let (zoom, gap) = (2, 8);
    let tile = size * zoom;
    let (screen_w, screen_h) = (3 * tile + 2 * gap, 2 * tile + gap);
    let columns = 3;
    let rows = (screens.len() as u32).div_ceil(columns);
    let mut sheet = RgbImage::from_pixel(
        columns * screen_w + (columns + 1) * 3 * gap,
        rows * screen_h + (rows + 1) * 3 * gap,
        Rgb([60, 62, 68]),
    );
    for (n, keys) in screens.iter().enumerate() {
        let n = n as u32;
        let x0 = 3 * gap + (n % columns) * (screen_w + 3 * gap);
        let y0 = 3 * gap + (n / columns) * (screen_h + 3 * gap);
        for (i, key) in keys.iter().enumerate() {
            let overlay = Overlay {
                folder_badge: matches!(key, Some(k) if matches!(k.action, Action::OpenFolder { .. })),
                ..Default::default()
            };
            let img = renderer.key(key.as_ref(), &overlay, size);
            let big = imageops::resize(&img, tile, tile, imageops::FilterType::Nearest);
            let (col, row) = (i as u32 % 3, i as u32 / 3);
            imageops::overlay(&mut sheet, &big, i64::from(x0 + col * (tile + gap)), i64::from(y0 + row * (tile + gap)));
        }
    }
    sheet.save(&out).expect("salvataggio dell'anteprima");
    println!("{out}: {} schermate", screens.len());
}
