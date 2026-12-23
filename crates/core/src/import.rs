//! Immagini scelte dall'utente: qualunque formato diventa un PNG nella cartella `images`.

use crate::lang::tr;
use std::{collections::hash_map::DefaultHasher, fs, hash::Hasher, io::Cursor, path::Path};

use image::{DynamicImage, RgbaImage};
use resvg::{tiny_skia, usvg};

/// Lato massimo salvato: abbonda per un display da 64 e per l'anteprima.
const MAX_SIDE: u32 = 256;
const MAX_BYTES: usize = 15 * 1024 * 1024;
/// Misure salvate di uno sfondo unico: bastano all'anteprima della finestra.
const WALL: (u32, u32) = (640, 402);

/// Salva l'immagine e restituisce il nome del file. La stessa immagine non viene duplicata.
pub fn import(images_dir: &Path, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_BYTES {
        return Err(tr("l'immagine è troppo grande (massimo 15 MB)", "the picture is too large (15 MB at most)").into());
    }
    let picture = match image::load_from_memory(bytes) {
        Ok(picture) => picture,
        Err(_) => from_svg(bytes).ok_or(tr("formato non riconosciuto: usa PNG, JPG, WebP, SVG, GIF, BMP o ICO", "format not recognised: use PNG, JPG, WebP, SVG, GIF, BMP or ICO"))?,
    };
    // prima si tolgono i bordi vuoti, così il logo non rimpicciolisce insieme a loro
    let mut picture = DynamicImage::ImageRgba8(trim(picture.into_rgba8()).ok_or(tr("l'immagine è tutta trasparente", "the picture is completely transparent"))?);
    if picture.width() > MAX_SIDE || picture.height() > MAX_SIDE {
        picture = picture.thumbnail(MAX_SIDE, MAX_SIDE);
    }

    save(images_dir, &picture)
}

/// Toglie i bordi trasparenti e il filo bianco di certe icone. `None` se non resta niente.
/// Il contenuto di un'immagine già salvata. Solo file dentro la cartella delle immagini.
pub fn read(images_dir: &Path, name: &str) -> Option<Vec<u8>> {
    let relative = Path::new(name);
    if !relative.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
        return None;
    }
    fs::read(images_dir.join(relative)).ok()
}

/// Salva l'immagine con il nome del suo contenuto.
fn save(images_dir: &Path, picture: &DynamicImage) -> Result<String, String> {
    let mut png = Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    let png = png.into_inner();

    let mut hasher = DefaultHasher::new();
    hasher.write(&png);
    let name = format!("{:016x}.png", hasher.finish());
    fs::create_dir_all(images_dir).map_err(|e| e.to_string())?;
    fs::write(images_dir.join(&name), png).map_err(|e| e.to_string())?;
    Ok(name)
}

/// Lo sfondo unico: l'immagine intera, ritagliata alle proporzioni dei 6 display, senza togliere
/// bordi.
pub fn wall(images_dir: &Path, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_BYTES {
        return Err(tr("l'immagine è troppo grande (massimo 15 MB)", "the picture is too large (15 MB at most)").into());
    }
    let picture = match image::load_from_memory(bytes) {
        Ok(picture) => picture,
        Err(_) => from_svg(bytes).ok_or(tr("formato non riconosciuto: usa PNG, JPG, WebP, SVG, GIF, BMP o ICO", "format not recognised: use PNG, JPG, WebP, SVG, GIF, BMP or ICO"))?,
    };
    save(images_dir, &picture.resize_to_fill(WALL.0, WALL.1, image::imageops::FilterType::Lanczos3))
}

pub(crate) fn trim(mut picture: RgbaImage) -> Option<RgbaImage> {
    remove_white_frame(&mut picture);
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, pixel) in picture.enumerate_pixels() {
        if pixel[3] > 8 {
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x), bottom.max(y));
        }
    }
    if left == u32::MAX {
        return None;
    }
    Some(image::imageops::crop_imm(&picture, left, top, right - left + 1, bottom - top + 1).to_image())
}

/// Molte icone scaricate hanno gli angoli arrotondati su fondo bianco, non trasparente. Si toglie
/// il bianco collegato al bordo solo se è poco (al più un decimo): un logo disegnato su un foglio
/// bianco ne ha molto di più e resta com'è.
fn remove_white_frame(picture: &mut RgbaImage) {
    let (w, h) = picture.dimensions();
    if w < 8 || h < 8 {
        return;
    }
    let white = |p: &image::Rgba<u8>| p[3] > 200 && p.0[..3].iter().all(|c| *c >= 235);
    if ![(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().all(|&(x, y)| white(picture.get_pixel(x, y))) {
        return;
    }
    let limit = (w as usize * h as usize) / 10;
    let mut seen = vec![false; w as usize * h as usize];
    let mut queue: Vec<(u32, u32)> =
        (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)])).collect();
    let mut found = Vec::new();
    while let Some((x, y)) = queue.pop() {
        let index = (y * w + x) as usize;
        if seen[index] || !white(picture.get_pixel(x, y)) {
            continue;
        }
        seen[index] = true;
        found.push((x, y));
        if found.len() > limit {
            return;
        }
        if x > 0 { queue.push((x - 1, y)); }
        if x + 1 < w { queue.push((x + 1, y)); }
        if y > 0 { queue.push((x, y - 1)); }
        if y + 1 < h { queue.push((x, y + 1)); }
    }
    for (x, y) in found {
        picture.get_pixel_mut(x, y)[3] = 0;
    }
}

/// Un riquadro pieno (foto, icona di un'app) invece di un logo sagomato.
pub(crate) fn is_tile(picture: &RgbaImage) -> bool {
    let solid = picture.pixels().filter(|p| p[3] > 200).count();
    solid * 10 >= (picture.width() * picture.height()) as usize * 9
}

/// Come si leggono i disegni SVG: le immagini che contengono valgono, quelle fuori no. Un file scaricato
/// potrebbe altrimenti far leggere altri file del computer, o far collegare Windows al server scritto in un
/// percorso di rete.
pub(crate) fn svg_options() -> usvg::Options<'static> {
    let image_href_resolver = usvg::ImageHrefResolver { resolve_string: Box::new(|_, _| None), ..Default::default() };
    usvg::Options { image_href_resolver, ..Default::default() }
}

fn from_svg(bytes: &[u8]) -> Option<DynamicImage> {
    let tree = usvg::Tree::from_data(bytes, &svg_options()).ok()?;
    let size = tree.size();
    let scale = MAX_SIDE as f32 / size.width().max(size.height());
    let (width, height) = ((size.width() * scale).round() as u32, (size.height() * scale).round() as u32);
    let mut pixmap = tiny_skia::Pixmap::new(width.max(1), height.max(1))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let pixels: Vec<u8> = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    RgbaImage::from_raw(pixmap.width(), pixmap.height(), pixels).map(DynamicImage::ImageRgba8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toglie_il_filo_bianco_ma_non_il_foglio_bianco() {
        let white = image::Rgba([255, 255, 255, 255]);
        let blue = image::Rgba([0, 60, 90, 255]);
        // icona piena con un pixel di bianco intorno
        let framed = RgbaImage::from_fn(100, 100, |x, y| if x == 0 || y == 0 || x == 99 || y == 99 { white } else { blue });
        assert_eq!(trim(framed).unwrap().dimensions(), (98, 98));
        // piccolo disegno su un foglio bianco: resta intero
        let sheet = RgbaImage::from_fn(100, 100, |x, y| if (40..60).contains(&x) && (40..60).contains(&y) { blue } else { white });
        let kept = trim(sheet.clone()).unwrap();
        assert_eq!(kept, sheet);
    }

    /// Un disegno che ne richiama un altro: quello incluso si vede, quello in un file del computer no.
    #[test]
    fn an_svg_never_reads_other_files() {
        use base64::Engine as _;

        let dir = std::env::temp_dir().join(format!("opendocky-test-svg-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut red = Cursor::new(Vec::new());
        RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 0, 255])).write_to(&mut red, image::ImageFormat::Png).unwrap();
        let file = dir.join("segreto.png");
        fs::write(&file, red.get_ref()).unwrap();
        let encode = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
        let path = file.display().to_string();
        let inside = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="{path}" width="10" height="10"/></svg>"#);
        let included = format!("data:image/png;base64,{}", encode(red.get_ref()));
        let nested = format!("data:image/svg+xml;base64,{}", encode(inside.as_bytes()));

        let has_red = |content: String| {
            let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20" fill="#00f"/>{content}</svg>"##);
            from_svg(svg.as_bytes()).unwrap().into_rgba8().pixels().any(|p| p[0] > 200)
        };
        let image = |href: &str| format!(r#"<image href="{href}" x="5" y="5" width="10" height="10"/>"#);
        let filter = |href: &str| {
            format!(r##"<filter id="f" x="0" y="0" width="1" height="1"><feImage href="{href}"/></filter><rect width="20" height="20" fill="#0f0" filter="url(#f)"/>"##)
        };
        assert!(has_red(image(&included)), "le immagini incluse si vedono");
        assert!(has_red(filter(&included)), "anche nei filtri");
        for (what, content) in [("immagine", image(&path)), ("indirizzo", image(&format!("file://{path}"))), ("filtro", filter(&path)), ("disegno nel disegno", image(&nested))] {
            assert!(!has_red(content), "{what}: letto un file di fuori");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn importa_ridimensiona_e_non_duplica() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-import-{}", std::process::id()));
        let mut png = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(800, 400).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let name = import(&dir, png.get_ref()).unwrap();
        assert_eq!(import(&dir, png.get_ref()).unwrap(), name);
        let saved = image::open(dir.join(&name)).unwrap();
        assert_eq!((saved.width(), saved.height()), (256, 128));

        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#f00"/></svg>"##;
        let name = import(&dir, svg).unwrap();
        assert_eq!(image::open(dir.join(name)).unwrap().to_rgb8().get_pixel(5, 5).0, [255, 0, 0]);

        assert!(import(&dir, b"non sono un'immagine").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
