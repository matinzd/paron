//! The fonts for text in an SVG.
//!
//! `actool` takes the fonts of the Mac: Times for text that names no font, and Helvetica for
//! a font that is not there. The fonts here are free, and their letters have the widths of
//! Helvetica, Times and Courier. So a drawing is the same on each computer.

use std::sync::atomic::{AtomicBool, Ordering};

use usvg::{Font, FontData, FontFamily, FontKey, FontResolver, FontStyle};

/// `scripts/make-text-fonts.py` makes these files. For each family: regular, italic, bold, and
/// bold italic.
static FONTS: [&[u8]; 12] = [
    include_bytes!("../fonts/FoxitSans.otf"),
    include_bytes!("../fonts/FoxitSansItalic.otf"),
    include_bytes!("../fonts/FoxitSansBold.otf"),
    include_bytes!("../fonts/FoxitSansBoldItalic.otf"),
    include_bytes!("../fonts/FoxitSerif.otf"),
    include_bytes!("../fonts/FoxitSerifItalic.otf"),
    include_bytes!("../fonts/FoxitSerifBold.otf"),
    include_bytes!("../fonts/FoxitSerifBoldItalic.otf"),
    include_bytes!("../fonts/FoxitFixed.otf"),
    include_bytes!("../fonts/FoxitFixedItalic.otf"),
    include_bytes!("../fonts/FoxitFixedBold.otf"),
    include_bytes!("../fonts/FoxitFixedBoldItalic.otf"),
];

/// The place of a family in [`FONTS`].
const SANS: u64 = 0;
const SERIF: u64 = 4;
const FIXED: u64 = 8;

/// Finds the fonts, and remembers what it did not have.
#[derive(Debug, Default)]
pub struct Fonts {
    has_other_font: AtomicBool,
    has_unknown_character: AtomicBool,
}

impl Fonts {
    /// What is different in the text drawn so far, each one a phrase.
    pub fn warnings(&self) -> impl Iterator<Item = &'static str> {
        let other = "its text is not in Helvetica, Times or Courier, and is drawn in one of them: \
                     turn the text into outlines";
        let unknown = "a character of its text is not drawn: turn the text into outlines";
        [
            (&self.has_other_font, other),
            (&self.has_unknown_character, unknown),
        ]
        .into_iter()
        .filter(|(is_so, _)| is_so.load(Ordering::Relaxed))
        .map(|(_, warning)| warning)
    }
}

impl FontResolver for Fonts {
    fn select_font(&self, font: &Font) -> Option<FontKey> {
        let first = font.families().iter().position(|it| family(it).is_some());
        if first != Some(0) {
            self.has_other_font.store(true, Ordering::Relaxed);
        }
        let family = first
            .and_then(|first| family(&font.families()[first]))
            .unwrap_or(SANS);
        // CSS takes the regular letters for a weight up to 500.
        let bold = u64::from(font.weight() > 500) * 2;
        let italic = u64::from(font.style() != FontStyle::Normal);
        Some(FontKey(family + bold + italic))
    }

    fn select_fallback(&self, _: char, _: &Font, _: &[FontKey]) -> Option<FontKey> {
        // No other font here has more letters.
        self.has_unknown_character.store(true, Ordering::Relaxed);
        None
    }

    fn load(&self, key: FontKey) -> Option<FontData> {
        let font = FONTS.get(usize::try_from(key.0).ok()?)?;
        Some(FontData::new(font, 0))
    }
}

/// The family with the letters of this one, or almost the same ones.
fn family(family: &FontFamily) -> Option<u64> {
    match family {
        FontFamily::SansSerif => Some(SANS),
        FontFamily::Serif => Some(SERIF),
        FontFamily::Monospace => Some(FIXED),
        FontFamily::Cursive | FontFamily::Fantasy => None,
        FontFamily::Named(name) => match name.to_ascii_lowercase().as_str() {
            // `actool` draws the names for the font of the system in Helvetica.
            "helvetica" | "arial" | "system-ui" | "-apple-system" | "blinkmacsystemfont" => {
                Some(SANS)
            }
            "times" | "times new roman" => Some(SERIF),
            "courier" | "courier new" => Some(FIXED),
            _ => None,
        },
    }
}
