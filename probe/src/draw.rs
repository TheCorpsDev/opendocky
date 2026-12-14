//! Immagini di prova per i display: servono a capire, guardando il dispositivo, dimensione,
//! orientamento e specchiatura giuste. Nessun file esterno: il numero è disegnato a mano.

use image::{DynamicImage, Rgb, RgbImage};

/// Cifre 5×7, una riga per byte (bit più significativo = pixel a sinistra, su 5 bit).
const FONT: [[u8; 7]; 10] = [
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110], // 0
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110], // 1
    [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111], // 2
    [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110], // 3
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010], // 4
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110], // 5
    [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110], // 6
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000], // 7
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110], // 8
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100], // 9
];

const BG: Rgb<u8> = Rgb([24, 24, 28]);
const WHITE: Rgb<u8> = Rgb([255, 255, 255]);
const TOP: Rgb<u8> = Rgb([255, 40, 40]); // bordo alto: rosso
const RIGHT: Rgb<u8> = Rgb([40, 220, 60]); // bordo destro: verde
const BOTTOM: Rgb<u8> = Rgb([50, 90, 255]); // bordo basso: blu
const LEFT: Rgb<u8> = Rgb([255, 220, 0]); // bordo sinistro: giallo

fn put(img: &mut RgbImage, x: i32, y: i32, c: Rgb<u8>) {
    if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
        img.put_pixel(x as u32, y as u32, c);
    }
}

fn rect(img: &mut RgbImage, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb<u8>) {
    for y in y0..y1 {
        for x in x0..x1 {
            put(img, x, y, c);
        }
    }
}

fn disc(img: &mut RgbImage, cx: i32, cy: i32, r: i32, c: Rgb<u8>) {
    for y in -r..=r {
        for x in -r..=r {
            if x * x + y * y <= r * r {
                put(img, cx + x, cy + y, c);
            }
        }
    }
}

/// Immagine quadrata `size`×`size` per il tasto `index` (0-9):
/// bordo ROSSO in alto, VERDE a destra, BLU in basso, GIALLO a sinistra; numero al centro;
/// freccia bianca verso l'alto sotto il bordo alto; punto bianco in alto a sinistra.
/// Con orientamento giusto: rosso in alto, giallo a sinistra, numero leggibile, freccia in su.
pub fn test_image(index: usize, size: usize) -> DynamicImage {
    let s = size as i32;
    let mut img = RgbImage::from_pixel(size as u32, size as u32, BG);

    let t = (s / 12).max(2);
    rect(&mut img, 0, 0, s, t, TOP);
    rect(&mut img, s - t, 0, s, s, RIGHT);
    rect(&mut img, 0, s - t, s, s, BOTTOM);
    rect(&mut img, 0, 0, t, s, LEFT);
    // gli angoli seguono il bordo alto e il bordo basso, i lati restano ai lati
    rect(&mut img, 0, 0, s, t, TOP);
    rect(&mut img, 0, s - t, s, s, BOTTOM);

    // numero al centro, scala intera per avere pixel nitidi
    let digit = FONT[index % 10];
    let scale = ((s * 45 / 100) / 7).max(1);
    let (w, h) = (5 * scale, 7 * scale);
    let (ox, oy) = ((s - w) / 2, (s - h) / 2 + s / 10);
    for (row, bits) in digit.iter().enumerate() {
        for col in 0..5 {
            if bits & (1 << (4 - col)) != 0 {
                rect(
                    &mut img,
                    ox + col * scale,
                    oy + row as i32 * scale,
                    ox + (col + 1) * scale,
                    oy + (row as i32 + 1) * scale,
                    WHITE,
                );
            }
        }
    }

    // freccia verso l'alto, sotto il bordo alto
    let (ax, ay) = (s / 2, t + 2);
    let (aw, ah) = (s / 7, s / 7);
    for i in 0..ah {
        let half = (aw * i) / ah;
        rect(&mut img, ax - half, ay + i, ax + half + 1, ay + i + 1, WHITE);
    }
    rect(&mut img, ax - aw / 4, ay + ah, ax + aw / 4 + 1, ay + ah + s / 14, WHITE);

    // punto in alto a sinistra
    disc(&mut img, t + s / 10, t + s / 7 + s / 12, (s / 18).max(2), WHITE);

    DynamicImage::ImageRgb8(img)
}
