//! Ingrandisce punto per punto i loghi come finiscono nel popup (a 100, 125 e 150%) e sui tasti,
//! per vedere se vengono sgranati.
//!
//! `cargo run -p opendocky-core --example loghi -- loghi.png cartella_immagini a.png b.png`

use image::{RgbaImage, imageops};
use opendocky_core::{
    model::{Key, TitlePosition},
    popup::{Popup, Theme},
    render::{Overlay, Renderer},
};

const CELL: u32 = 300;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("file di uscita");
    let renderer = Renderer::new(args.next().expect("cartella delle immagini"));
    let names: Vec<String> = args.collect();
    let mut sheet = RgbaImage::from_pixel(4 * CELL, names.len() as u32 * CELL, image::Rgba([90, 100, 120, 255]));
    let big = |picture: &RgbaImage| imageops::resize(picture, CELL - 12, CELL - 12, imageops::FilterType::Nearest);
    for (row, name) in names.iter().enumerate() {
        let top = i64::from(row as u32 * CELL + 6);
        let popup = Popup { percent: 50, image: Some(name.clone()), ..Default::default() };
        for (column, scale) in [1.0f32, 1.25, 1.5].into_iter().enumerate() {
            let drawn = renderer.popup(&popup, Theme::default(), scale).expect("disegno");
            let whole = RgbaImage::from_raw(drawn.width, drawn.height, drawn.rgba).expect("misure");
            // il quadrato a sinistra, dove sta il logo
            let corner = imageops::crop_imm(&whole, 0, 0, drawn.height, drawn.height).to_image();
            imageops::overlay(&mut sheet, &big(&corner), (column as u32 * CELL + 6) as i64, top);
        }
        let key = Key { image: Some(name.clone()), title_position: TitlePosition::Hidden, ..Default::default() };
        let face = image::DynamicImage::ImageRgb8(renderer.key(Some(&key), &Overlay::default(), 64)).into_rgba8();
        imageops::overlay(&mut sheet, &big(&face), i64::from(3 * CELL + 6), top);
    }
    sheet.save(&out).expect("salvataggio");
    println!("{out}");
}
