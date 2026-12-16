//! Il popup del volume delle app, grande e fatto come quello di Windows 11: l'icona dell'app (al
//! posto dell'altoparlante), barra e valore. Qui si disegna soltanto; la finestra sta altrove.

use crate::lang::tr;
use resvg::{tiny_skia, usvg};

use crate::{
    icons,
    render::{Renderer, hex, image_tag},
};

/// Misure a scala 1: quelle del riquadro del volume di Windows.
pub const SIZE: (f32, f32) = (192.0, 48.0);

/// Cosa mostrare.
#[derive(Debug, Clone, Default)]
pub struct Popup {
    pub percent: u8,
    pub muted: bool,
    /// L'app non sta usando l'audio: niente barra.
    pub missing: bool,
    /// L'immagine della manopola (file di `images`), se ne ha una: è ciò che dice di quale app è.
    pub image: Option<String>,
    /// Altrimenti la sua icona (nome tra quelle integrate).
    pub icon: Option<String>,
}

/// I colori di Windows: tema chiaro o scuro e colore principale.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub light: bool,
    pub accent: [u8; 3],
}

impl Default for Theme {
    fn default() -> Self {
        Self { light: false, accent: [0x4C, 0xC2, 0xFF] }
    }
}

/// Il disegno pronto: RGBA con i colori già moltiplicati per la trasparenza.
#[derive(Debug, Clone, PartialEq)]
pub struct PopupImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Renderer {
    pub fn popup(&self, popup: &Popup, theme: Theme, scale: f32) -> Option<PopupImage> {
        let svg = self.popup_svg(popup, theme, scale);
        let tree = usvg::Tree::from_str(&svg, &self.options).ok()?;
        let (width, height) = ((SIZE.0 * scale).round() as u32, (SIZE.1 * scale).round() as u32);
        let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        Some(PopupImage { width, height, rgba: pixmap.take() })
    }

    fn popup_svg(&self, popup: &Popup, theme: Theme, scale: f32) -> String {
        let (background, border, text, track) = if theme.light {
            ("#F9F9F9", ("#000", 0.16), "#1A1A1A", ("#000", 0.27))
        } else {
            ("#2C2C2C", ("#fff", 0.12), "#fff", ("#fff", 0.31))
        };
        let silent = popup.muted || popup.missing;
        let mut s = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="Segoe UI, sans-serif"><rect x="0.5" y="0.5" width="{}" height="{}" rx="8" fill="{background}" fill-opacity="0.98" stroke="{}" stroke-opacity="{}"/>"##,
            SIZE.0 - 1.0,
            SIZE.1 - 1.0,
            border.0,
            border.1,
            w = SIZE.0,
            h = SIZE.1,
        );

        // l'icona a sinistra, attenuata se non si sente niente
        let dim = if silent { 0.45 } else { 1.0 };
        match popup.image.as_deref().and_then(|name| self.picture(name)) {
            Some(picture) => {
                let tag = image_tag(&picture, (12.0, 14.0, 20.0, 20.0), scale, false);
                s.push_str(&format!(r##"<g opacity="{dim}">{tag}</g>"##));
            }
            None => {
                let markup = popup.icon.as_deref().and_then(icons::markup).or_else(|| icons::markup("speaker")).unwrap_or_default();
                s.push_str(&format!(
                    r##"<g transform="translate(13 15) scale(0.75)" opacity="{dim}" color="{text}" fill="none" stroke="{text}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">{}</g>"##,
                    markup.replace("#fff", text)
                ));
            }
        }
        if popup.muted {
            s.push_str(&format!(
                r##"<circle cx="30" cy="32" r="6" fill="{background}"/><path d="M27.5 29.5l5 5M32.5 29.5l-5 5" stroke="{text}" stroke-width="1.5" stroke-linecap="round"/>"##
            ));
        }

        if popup.missing {
            s.push_str(&format!(r##"<text x="42" y="28" font-size="12" fill="{text}" fill-opacity="0.65">Non sta usando l'audio</text>"##));
        } else {
            // «Muto» è più largo di un numero: la barra gli lascia il posto
            let (left, right) = (42.0, if popup.muted { 140.0 } else { 148.0 });
            s.push_str(&format!(r##"<rect x="{left}" y="22" width="{}" height="4" rx="2" fill="{}" fill-opacity="{}"/>"##, right - left, track.0, track.1));
            if popup.percent > 0 && !popup.muted {
                let filled = ((right - left) * f32::from(popup.percent.min(100)) / 100.0).max(4.0);
                s.push_str(&format!(r##"<rect x="{left}" y="22" width="{filled}" height="4" rx="2" fill="{}"/>"##, hex(theme.accent)));
            }
            let value = if popup.muted { tr("Muto", "Muted").to_string() } else { popup.percent.to_string() };
            s.push_str(&format!(r##"<text x="181" y="29" font-size="14" text-anchor="end" fill="{text}">{value}</text>"##));
        }
        s.push_str("</svg>");
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn il_popup_dice_volume_muto_e_app_silenziosa() {
        let r = Renderer::new(std::env::temp_dir());
        let popup = Popup { percent: 42, ..Default::default() };
        let theme = Theme::default();
        let svg = r.popup_svg(&popup, theme, 1.0);
        assert!(svg.contains(">42<"), "{svg}");
        assert!(r.popup_svg(&Popup { muted: true, ..popup.clone() }, theme, 1.0).contains(">Muto<"));
        let missing = r.popup_svg(&Popup { missing: true, ..popup.clone() }, theme, 1.0);
        assert!(missing.contains("Non sta usando l'audio") && !missing.contains(">42<"));
        let image = r.popup(&popup, theme, 1.5).unwrap();
        assert_eq!((image.width, image.height, image.rgba.len()), (288, 72, 288 * 72 * 4));
        // gli angoli restano trasparenti, il centro no
        assert_eq!(image.rgba[3], 0);
        assert!(image.rgba[(36 * 288 + 144) * 4 + 3] > 240);
    }
}
