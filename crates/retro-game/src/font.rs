//! 8 × 8 bitmap font for UI texts (public domain, from the `font8x8` crate). The original game ships its own fonts
//! in the program; replacing them is left for when the real UI is drawn.

use font8x8::UnicodeFonts;

/// The 8 rows of the character (bit 0 = leftmost point); `?` for what the font does not have.
pub fn glyph(c: char) -> Option<[u8; 8]> {
    if c == ' ' {
        return Some([0; 8]);
    }
    font8x8::BASIC_FONTS.get(c).or_else(|| font8x8::LATIN_FONTS.get(c)).or_else(|| font8x8::BASIC_FONTS.get('?'))
}

/// Text width in pixels (scale 1).
pub fn width(t: &str) -> f32 {
    t.chars().count() as f32 * 8.0
}
