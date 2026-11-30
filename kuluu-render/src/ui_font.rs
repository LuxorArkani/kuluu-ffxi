use std::sync::OnceLock;

use ab_glyph::{Font as _, FontArc};
use bevy::prelude::*;
use bevy::text::{Font, FontSource, TextFont};

// DejaVu Sans Mono (DejaVu license — see assets/fonts/DejaVu-LICENSE.txt). Bevy's
// built-in default is a FiraMono *subset* with no geometric shapes / arrows /
// symbols, so glyphs like ▶ render as tofu. This font covers them across the HUD.
pub const DEJAVU_SANS_MONO: &[u8] = include_bytes!("../assets/fonts/DejaVuSansMono.ttf");

// The window fonts (SIL Open Font License; see assets/fonts/OFL-*.txt).
pub const CORMORANT_GARAMOND_BOLD: &[u8] =
    include_bytes!("../assets/fonts/CormorantGaramond-Bold.ttf");
pub const RAJDHANI_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Rajdhani-SemiBold.ttf");
pub const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
pub const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

#[derive(Resource, Default)]
pub struct UiFont(pub Handle<Font>);

/// The font of a text entity in a HUD window. Text with no `Typeface` keeps the HUD mono font.
/// A change of the component changes the font.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typeface {
    /// A window title.
    Title,
    /// A section heading.
    Heading,
    Body,
    BodyStrong,
}

#[derive(Resource, Default)]
pub struct WindowFonts {
    title: Handle<Font>,
    heading: Handle<Font>,
    body: Handle<Font>,
    body_strong: Handle<Font>,
}

impl WindowFonts {
    fn source(&self, typeface: Typeface) -> FontSource {
        FontSource::Handle(match typeface {
            Typeface::Title => self.title.clone(),
            Typeface::Heading => self.heading.clone(),
            Typeface::Body => self.body.clone(),
            Typeface::BodyStrong => self.body_strong.clone(),
        })
    }
}

pub fn load_ui_font(
    mut fonts: ResMut<Assets<Font>>,
    mut ui_font: ResMut<UiFont>,
    mut window_fonts: ResMut<WindowFonts>,
) {
    // Parse errors surface later in the text pipeline under Parley; the
    // unit tests below gate the bundled bytes at build time instead.
    ui_font.0 = fonts.add(Font::from_bytes(DEJAVU_SANS_MONO.to_vec()));
    *window_fonts = WindowFonts {
        title: fonts.add(Font::from_bytes(CORMORANT_GARAMOND_BOLD.to_vec())),
        heading: fonts.add(Font::from_bytes(RAJDHANI_SEMIBOLD.to_vec())),
        body: fonts.add(Font::from_bytes(INTER_REGULAR.to_vec())),
        body_strong: fonts.add(Font::from_bytes(INTER_SEMIBOLD.to_vec())),
    };
}

pub fn apply_ui_font(
    ui_font: Res<UiFont>,
    window_fonts: Res<WindowFonts>,
    mut q: Query<(&mut TextFont, Option<&Typeface>), Or<(Added<TextFont>, Changed<Typeface>)>>,
) {
    if ui_font.0 == Handle::default() {
        return;
    }
    let mono = FontSource::Handle(ui_font.0.clone());
    for (mut text_font, typeface) in &mut q {
        let want = match typeface {
            Some(typeface) => window_fonts.source(*typeface),
            None => mono.clone(),
        };
        if text_font.font != want {
            text_font.font = want;
        }
    }
}

struct MonoMetrics {
    advance_em: f32,
    line_em: f32,
}

fn metrics() -> &'static MonoMetrics {
    static METRICS: OnceLock<MonoMetrics> = OnceLock::new();
    METRICS.get_or_init(|| {
        let font = FontArc::try_from_slice(DEJAVU_SANS_MONO)
            .expect("bundled DejaVuSansMono.ttf must parse as a valid TTF for ab_glyph");
        let upem = font
            .units_per_em()
            .expect("bundled DejaVuSansMono.ttf must declare units_per_em");
        MonoMetrics {
            advance_em: font.h_advance_unscaled(font.glyph_id('0')) / upem,
            line_em: font.height_unscaled() / upem,
        }
    })
}

/// Laid-out width of `text` at `font_size`, read from the bundled font's own
/// metrics. Exact rather than estimated because the HUD font is monospace, which
/// lets layout reserve room for a label's worst case (a countdown's longest
/// string, say) without a text-pipeline round trip.
pub fn text_width_px(text: &str, font_size: f32) -> f32 {
    text.chars().count() as f32 * metrics().advance_em * font_size
}

/// Height of one laid-out line at `font_size` — what a caller must clear to sit
/// something below a single-line label.
pub fn line_height_px(font_size: f32) -> f32 {
    metrics().line_em * font_size
}

#[cfg(test)]
mod tests {
    use super::*;
    use ab_glyph::FontArc;

    #[test]
    fn bundled_font_parses_for_ab_glyph() {
        assert!(FontArc::try_from_slice(DEJAVU_SANS_MONO).is_ok());
    }

    #[test]
    fn window_fonts_parse() {
        for bytes in [
            CORMORANT_GARAMOND_BOLD,
            RAJDHANI_SEMIBOLD,
            INTER_REGULAR,
            INTER_SEMIBOLD,
        ] {
            assert!(FontArc::try_from_slice(bytes).is_ok());
        }
    }

    // text_width_px multiplies one advance by the char count, which only holds
    // while the bundled font is monospace across every glyph the HUD measures.
    #[test]
    fn bundled_font_is_monospace_over_hud_glyphs() {
        let font = FontArc::try_from_slice(DEJAVU_SANS_MONO).expect("valid ttf");
        let upem = font.units_per_em().expect("units_per_em");
        let want = font.h_advance_unscaled(font.glyph_id('0')) / upem;
        for ch in ['0', '9', ':', 'h', 'm', 's', 'W', ' '] {
            let got = font.h_advance_unscaled(font.glyph_id(ch)) / upem;
            assert!(
                (got - want).abs() < f32::EPSILON,
                "'{ch}' advances {got} em, not {want} em"
            );
        }
    }

    #[test]
    fn text_width_scales_with_length_and_size() {
        let one = text_width_px("0", 10.0);
        assert!(one > 0.0);
        assert!((text_width_px("00000", 10.0) - one * 5.0).abs() < 1e-3);
        assert!((text_width_px("0", 20.0) - one * 2.0).abs() < 1e-3);
        assert!(line_height_px(10.0) > 10.0, "line box exceeds the em size");
    }

    #[test]
    fn bundled_font_covers_hud_glyphs_that_tofu_in_firamono() {
        let font = FontArc::try_from_slice(DEJAVU_SANS_MONO).expect("valid ttf");
        // glyph_id 0 is .notdef (tofu). These render as [] in Bevy's default
        // FiraMono subset; the whole point of vendoring DejaVu is to cover them.
        for ch in ['▶', '▸', '»', '→', '↑', '↓'] {
            assert_ne!(
                font.glyph_id(ch).0,
                0,
                "DejaVu Sans Mono must cover U+{:04X} ({ch})",
                ch as u32
            );
        }
    }
}
