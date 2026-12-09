use std::sync::{Arc, LazyLock};

use kurbo::{Affine, Rect};
use peniko::FontData;
use skrifa::{Font, GlyphId, ScalerFont};
use vello::Glyph;

use crate::element::{TextAlign, TextStyle};

pub static FONT_DATA_MI_SANS_VF: LazyLock<FontData> = LazyLock::new(|| {
    FontData::new(
        peniko::Blob::new(Arc::new(include_bytes!(
            "../../../assets/fonts/MiSans VF.ttf"
        ))),
        0,
    )
});

pub trait FontExt {
    fn layout(self, style: &TextStyle, rect: Rect) -> (Affine, Vec<Glyph>);
}
impl FontExt for Font {
    fn layout(self, style: &TextStyle, rect: Rect) -> (Affine, Vec<Glyph>) {
        let scaler_font = ScalerFont::unhinted(self, Some(style.font_size));
        let charmap = scaler_font.font().charmap();
        let scaled_glyph_metrics = scaler_font.linear_glyph_metrics();
        let mut x = 0.;
        let mut glyphs = Vec::with_capacity(style.text.len());
        for ch in style.text.chars() {
            let glyph_id = charmap.map_unicode(ch).unwrap_or(GlyphId::new(0));
            glyphs.push(Glyph {
                id: glyph_id.to_u32(),
                x,
                y: 0.,
            });
            x += scaled_glyph_metrics.h_advance(glyph_id);
        }
        let text_width = x as f64;
        let start = match style.text_align {
            TextAlign::Left => rect.x0,
            TextAlign::Center => rect.x0 + (rect.width() - text_width) / 2.,
            TextAlign::Right => rect.x1 - text_width,
        };
        let (ascender, descender) = scaler_font
            .metrics()
            .h_line()
            .map(|line| (line.ascender, line.descender))
            .unwrap_or((style.font_size * 0.8, -style.font_size * 0.2));
        let content_height = (ascender - descender) as f64;
        let baseline = rect.y0 + (style.line_height as f64 - content_height) / 2. + ascender as f64;
        (Affine::translate((start, baseline)), glyphs)
    }
}
