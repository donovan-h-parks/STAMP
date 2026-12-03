//! The fonts of plot text, bundled so that plots look and measure the same
//! everywhere, whatever fonts are installed.

use std::sync::OnceLock;

/// The fonts plot text can be set in. Each is bundled as a free font with
/// the same letter widths as the font it is named for, and SVG files name
/// that font first, so viewers that have it use it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
pub enum PlotFont {
    /// The usual font of scientific figures (Liberation Sans, with Arial's
    /// and Helvetica's letter widths).
    #[default]
    Arial,
    /// A serif font (Liberation Serif, with the widths of Times New Roman).
    TimesNewRoman,
    /// A fixed-width font (Liberation Mono, with the widths of Courier New).
    CourierNew,
    /// The font of STAMP v2's plots (matplotlib's default).
    DejaVuSans,
}

impl PlotFont {
    pub const ALL: [PlotFont; 4] = [
        PlotFont::Arial,
        PlotFont::TimesNewRoman,
        PlotFont::CourierNew,
        PlotFont::DejaVuSans,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PlotFont::Arial => "Arial",
            PlotFont::TimesNewRoman => "Times New Roman",
            PlotFont::CourierNew => "Courier New",
            PlotFont::DejaVuSans => "DejaVu Sans",
        }
    }

    /// The bundled font file.
    pub fn data(self) -> &'static [u8] {
        // Statics, so that each font is in the program once (see
        // `FALLBACK_DATA`).
        static SANS: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");
        static SERIF: &[u8] = include_bytes!("../fonts/LiberationSerif-Regular.ttf");
        static MONO: &[u8] = include_bytes!("../fonts/LiberationMono-Regular.ttf");
        static DEJAVU: &[u8] = include_bytes!("../fonts/DejaVuSans.ttf");
        match self {
            PlotFont::Arial => SANS,
            PlotFont::TimesNewRoman => SERIF,
            PlotFont::CourierNew => MONO,
            PlotFont::DejaVuSans => DEJAVU,
        }
    }

    /// Family name of the bundled font.
    pub fn bundled_family(self) -> &'static str {
        match self {
            PlotFont::Arial => "Liberation Sans",
            PlotFont::TimesNewRoman => "Liberation Serif",
            PlotFont::CourierNew => "Liberation Mono",
            PlotFont::DejaVuSans => "DejaVu Sans",
        }
    }

    /// The font families an SVG file asks for, best first: the font itself,
    /// fonts with the same widths, the bundled font, and a generic family.
    pub fn css_families(self) -> &'static str {
        match self {
            PlotFont::Arial => "Arial, Helvetica, Liberation Sans, sans-serif",
            PlotFont::TimesNewRoman => "Times New Roman, Times, Liberation Serif, serif",
            PlotFont::CourierNew => "Courier New, Courier, Liberation Mono, monospace",
            PlotFont::DejaVuSans => "DejaVu Sans, Verdana, sans-serif",
        }
    }

    /// [`PlotFont::css_families`] with the bundled fallback font named
    /// before the generic family, for text with characters the font lacks.
    pub fn css_families_with_fallback(self) -> String {
        let families = self.css_families();
        match families.rsplit_once(", ") {
            Some((named, generic)) => format!("{named}, {FALLBACK_FAMILY}, {generic}"),
            None => format!("{families}, {FALLBACK_FAMILY}"),
        }
    }

    /// A short name without spaces, for registering the font.
    pub fn key(self) -> &'static str {
        match self {
            PlotFont::Arial => "arial",
            PlotFont::TimesNewRoman => "times-new-roman",
            PlotFont::CourierNew => "courier-new",
            PlotFont::DejaVuSans => "dejavu-sans",
        }
    }

    pub(crate) fn face(self) -> &'static ttf_parser::Face<'static> {
        static FACES: [OnceLock<ttf_parser::Face<'static>>; 4] = [
            OnceLock::new(),
            OnceLock::new(),
            OnceLock::new(),
            OnceLock::new(),
        ];
        let index = Self::ALL.iter().position(|f| *f == self).unwrap_or(0);
        FACES[index]
            .get_or_init(|| ttf_parser::Face::parse(self.data(), 0).expect("bundled font is valid"))
    }
}

/// Family name of the bundled fallback font, which draws the characters the
/// plot fonts lack (Chinese, Japanese and Korean among them).
pub const FALLBACK_FAMILY: &str = "Droid Sans Fallback";

/// The bundled fallback font file (Droid Sans Fallback). The desktop
/// application uses the same bytes for its own text.
pub fn fallback_data() -> &'static [u8] {
    &FALLBACK_DATA
}

/// A static, not a constant: a constant (as `include_bytes!` in a function
/// is) may be copied into each part of the program that uses it, and this
/// font is large.
static FALLBACK_DATA: [u8; include_bytes!("../fonts/DroidSansFallback.ttf").len()] =
    *include_bytes!("../fonts/DroidSansFallback.ttf");

pub(crate) fn fallback_face() -> &'static ttf_parser::Face<'static> {
    static FACE: OnceLock<ttf_parser::Face<'static>> = OnceLock::new();
    FACE.get_or_init(|| ttf_parser::Face::parse(fallback_data(), 0).expect("bundled font is valid"))
}

/// The glyph that draws a character: from the plot font when it has one,
/// from the fallback font when only that has one, and otherwise the plot
/// font's "missing character" glyph (glyph 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Glyph {
    pub id: ttf_parser::GlyphId,
    pub fallback: bool,
}

/// The face of the font in force (see [`crate::axes::with_fonts`]).
#[cfg(test)]
fn face() -> &'static ttf_parser::Face<'static> {
    crate::axes::fonts().family.face()
}

impl PlotFont {
    /// The glyph that draws `c` (see [`Glyph`]).
    pub(crate) fn glyph(self, c: char) -> Glyph {
        if let Some(id) = self.face().glyph_index(c) {
            return Glyph {
                id,
                fallback: false,
            };
        }
        match fallback_face().glyph_index(c) {
            Some(id) => Glyph { id, fallback: true },
            None => Glyph {
                id: ttf_parser::GlyphId(0),
                fallback: false,
            },
        }
    }

    /// Whether the text has characters that only the fallback font has.
    pub fn needs_fallback(self, text: &str) -> bool {
        text.chars().any(|c| self.glyph(c).fallback)
    }

    /// Width of a single line of text at the given font size, in the same
    /// unit as the size. Characters the font lacks are measured in the
    /// fallback font, which draws them.
    pub fn width(self, text: &str, size: f64) -> f64 {
        let face = self.face();
        let fallback = fallback_face();
        let (mut units, mut fallback_units) = (0u32, 0u32);
        for c in text.chars() {
            let glyph = self.glyph(c);
            if glyph.fallback {
                fallback_units += u32::from(fallback.glyph_hor_advance(glyph.id).unwrap_or(0));
            } else {
                units += u32::from(face.glyph_hor_advance(glyph.id).unwrap_or(0));
            }
        }
        let width = f64::from(units) / f64::from(face.units_per_em()) * size;
        if fallback_units == 0 {
            // Exactly as without a fallback font.
            return width;
        }
        width + f64::from(fallback_units) / f64::from(fallback.units_per_em()) * size
    }

    /// Height of capital letters above the baseline.
    pub fn cap_height(self, size: f64) -> f64 {
        let face = self.face();
        let height = face
            .capital_height()
            .unwrap_or((f32::from(face.units_per_em()) * 0.73) as i16);
        f64::from(height) / f64::from(face.units_per_em()) * size
    }

    /// Distance from the baseline to the top of the tallest letters.
    pub fn ascent(self, size: f64) -> f64 {
        // Lower-case ascenders (as in "d") are slightly taller than capitals.
        self.cap_height(size) * 1.04
    }

    /// Distance from the baseline to the bottom of letters such as "p": the
    /// font's descender.
    pub fn descent(self, size: f64) -> f64 {
        let face = self.face();
        -f64::from(face.descender()) / f64::from(face.units_per_em()) * size
    }

    /// The font's ascender line above the baseline: where a text layout
    /// (egui's, for one) puts the top of a line.
    pub fn line_ascender(self, size: f64) -> f64 {
        let face = self.face();
        f64::from(face.ascender()) / f64::from(face.units_per_em()) * size
    }
}

/// Width of a single line of text in the font in force, at the given font
/// size, in the same unit as the size.
pub fn width(text: &str, size: f64) -> f64 {
    crate::axes::fonts().family.width(text, size)
}

/// Height of capital letters above the baseline, in the font in force.
pub fn cap_height(size: f64) -> f64 {
    crate::axes::fonts().family.cap_height(size)
}

/// Distance from the baseline to the top of the tallest letters, in the font
/// in force.
pub fn ascent(size: f64) -> f64 {
    crate::axes::fonts().family.ascent(size)
}

/// Distance from the baseline to the bottom of letters such as "p", in the
/// font in force.
pub fn descent(size: f64) -> f64 {
    crate::axes::fonts().family.descent(size)
}

/// Text broken into lines at spaces, each no wider than `max_width` at the
/// given font size in the font in force (a word wider than that has a line
/// of its own).
pub fn wrap(text: &str, size: f64, max_width: f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        let longer = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || width(&longer, size) <= max_width {
            line = longer;
        } else {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        }
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

/// Shorten text to `max_chars` characters followed by an ellipsis, if it is
/// more than three characters longer than that.
pub fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() > max_chars + 3 {
        let mut shortened: String = text.chars().take(max_chars).collect();
        shortened.push_str("...");
        shortened
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_wrapped_at_spaces() {
        let text = "PERMANOVA cannot be run: the samples do not vary within groups";
        let lines = wrap(text, 8.0, width("PERMANOVA cannot be run: the", 8.0));
        assert_eq!(lines[0], "PERMANOVA cannot be run: the");
        assert_eq!(lines.join(" "), text);
        assert!(lines
            .iter()
            .all(|l| width(l, 8.0) <= width("PERMANOVA cannot be run: the", 8.0)));
        // Short text, a word longer than the line, and nothing.
        assert_eq!(wrap("Model", 8.0, 1000.0), ["Model"]);
        assert_eq!(
            wrap("a Pseudomonadaceae b", 8.0, 5.0),
            ["a", "Pseudomonadaceae", "b"]
        );
        assert_eq!(wrap("", 8.0, 100.0), [""]);
    }

    use crate::axes::{with_fonts, Fonts};

    fn in_font<R>(font: PlotFont, measure: impl FnOnce() -> R) -> R {
        with_fonts(
            Fonts {
                family: font,
                ..Fonts::default()
            },
            measure,
        )
    }

    /// Digit widths, in ems, of the fonts each bundled font stands in for,
    /// from Adobe's standard metrics (Helvetica, Times-Roman and Courier
    /// AFM files: 556, 500 and 600 units of 1000), which Arial, Times New
    /// Roman and Courier New share; and DejaVu Sans's own (1303 of 2048).
    #[test]
    fn bundled_fonts_have_the_widths_of_the_fonts_they_stand_for() {
        for (font, digit) in [
            (PlotFont::Arial, 0.556),
            (PlotFont::TimesNewRoman, 0.5),
            (PlotFont::CourierNew, 0.6),
            (PlotFont::DejaVuSans, 1303.0 / 2048.0),
        ] {
            let one = in_font(font, || width("0", 10.0));
            assert!((one - 10.0 * digit).abs() < 0.005, "{font:?}: {one}");
        }
        // A fixed-width font: every letter as wide as the next.
        in_font(PlotFont::CourierNew, || {
            assert!((width("W", 10.0) - width("i", 10.0)).abs() < 1e-9);
        });
        // Arial is the default.
        assert_eq!(PlotFont::default(), PlotFont::Arial);
        assert!((width("0", 10.0) - 5.56).abs() < 0.005);
    }

    #[test]
    fn measures_text() {
        for font in PlotFont::ALL {
            in_font(font, || {
                assert_eq!(width("", 8.0), 0.0);
                let one = width("0", 10.0);
                assert!((width("00", 10.0) - 2.0 * one).abs() < 1e-9);
                assert!((width("abc", 16.0) - 2.0 * width("abc", 8.0)).abs() < 1e-9);
                // The glyphs the plots rely on are present.
                for c in ['≥', '−', '%', 'é', '²', '±'] {
                    assert!(face().glyph_index(c).is_some(), "{font:?}: {c}");
                }
            });
        }
        in_font(PlotFont::Arial, || {
            assert!(width("W", 8.0) > width("i", 8.0))
        });
    }

    /// Characters no plot font has (Chinese, Japanese, Korean) are measured
    /// by the fallback font's advances; the rest of the text by the plot
    /// font's, as before.
    #[test]
    fn characters_the_font_lacks_are_measured_in_the_fallback_font() {
        let fallback = fallback_face();
        let ems = |c: char| {
            let glyph = fallback.glyph_index(c).unwrap();
            f64::from(fallback.glyph_hor_advance(glyph).unwrap())
                / f64::from(fallback.units_per_em())
        };
        for font in PlotFont::ALL {
            for c in ['日', '本', '한'] {
                assert!(font.face().glyph_index(c).is_none(), "{font:?}: {c}");
                assert!(font.glyph(c).fallback);
                let width = font.width(&c.to_string(), 10.0);
                assert!(width > 0.0);
                assert!((width - 10.0 * ems(c)).abs() < 1e-9, "{font:?}: {c}");
            }
            let name = "Bactériophage_ß_日本";
            assert!(font.needs_fallback(name));
            assert!(!font.needs_fallback("Bactériophage_ß"));
            assert!(
                (font.width(name, 10.0)
                    - font.width("Bactériophage_ß_", 10.0)
                    - 10.0 * (ems('日') + ems('本')))
                .abs()
                    < 1e-9
            );
            // A character in neither font (U+10FFFD, for private use) is the
            // font's "missing character" glyph.
            let missing = font.glyph('\u{10FFFD}');
            assert_eq!((missing.id.0, missing.fallback), (0, false));
            let notdef = f64::from(font.face().glyph_hor_advance(missing.id).unwrap())
                / f64::from(font.face().units_per_em());
            assert!((font.width("\u{10FFFD}", 10.0) - 10.0 * notdef).abs() < 1e-9);
            assert!(!font.needs_fallback("\u{10FFFD}"));
        }
        assert_eq!(
            PlotFont::Arial.css_families_with_fallback(),
            "Arial, Helvetica, Liberation Sans, Droid Sans Fallback, sans-serif"
        );
    }

    #[test]
    fn vertical_metrics() {
        for font in PlotFont::ALL {
            in_font(font, || {
                let cap = cap_height(10.0);
                assert!((5.5..8.0).contains(&cap), "{font:?}: {cap}");
                assert!(ascent(10.0) > cap);
                assert!(descent(10.0) > 0.0);
            });
        }
        // DejaVu Sans capitals are 0.729 em high.
        in_font(PlotFont::DejaVuSans, || {
            assert!((cap_height(10.0) - 7.29).abs() < 0.01)
        });
    }

    #[test]
    fn fonts_have_distinct_names() {
        for font in PlotFont::ALL {
            assert!(font.css_families().starts_with(font.name()));
            assert!(font.css_families().contains(font.bundled_family()));
            assert!(!font.key().contains(' '));
        }
    }

    #[test]
    fn truncates_long_labels() {
        assert_eq!(truncate("abcdefghij", 5), "abcde...");
        assert_eq!(truncate("abcdefgh", 5), "abcdefgh");
        assert_eq!(truncate("naïve café terrace", 6), "naïve ...");
    }
}
