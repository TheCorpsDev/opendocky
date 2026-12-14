//! Disegna in un PNG il popup del volume nei suoi stati, per guardarlo senza Windows.
//!
//! `cargo run -p opendocky-core --example popup_disegno -- popup.png`

use opendocky_core::{
    popup::{Popup, Theme},
    render::Renderer,
};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "popup.png".into());
    let renderer = Renderer::new(std::env::temp_dir());
    let base = Popup { percent: 42, icon: Some("music".into()), ..Default::default() };
    let states = [base.clone(), Popup { muted: true, ..base.clone() }, Popup { missing: true, ..base }];
    let themes = [Theme::default(), Theme { light: true, accent: [0, 0x67, 0xC0] }];
    let mut sheet = image::RgbaImage::from_pixel(2 * 212 * 2, 3 * 68 * 2, image::Rgba([90, 100, 120, 255]));
    for (column, theme) in themes.iter().enumerate() {
        for (row, state) in states.iter().enumerate() {
            let drawn = renderer.popup(state, *theme, 2.0).expect("disegno");
            // l'immagine ha i colori già moltiplicati: per il PNG si dividono
            let mut pixels = drawn.rgba;
            for p in pixels.as_chunks_mut::<4>().0.iter_mut().filter(|p| p[3] > 0) {
                for i in 0..3 {
                    p[i] = (u16::from(p[i]) * 255 / u16::from(p[3])).min(255) as u8;
                }
            }
            let picture = image::RgbaImage::from_raw(drawn.width, drawn.height, pixels).expect("misure");
            image::imageops::overlay(&mut sheet, &picture, (column * 424 + 20) as i64, (row * 136 + 20) as i64);
        }
    }
    sheet.save(&out).expect("salvataggio");
    println!("{out}");
}
