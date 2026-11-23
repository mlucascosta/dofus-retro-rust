//! 8 × 8 bitmap font for UI texts (public domain, from the `font8x8` crate). The original game ships its own fonts
//! in the program; replacing them is left for when the real UI is drawn.

use font8x8::UnicodeFonts;

/// The 8 rows of the character (bit 0 = leftmost point); `?` for what the font does not have.
pub fn glyph(c: char) -> Option<[u8; 8]> {
    if c == ' ' {
        return Some([0; 8]);
    }
    // the circumflex of the crate is a closed ring ("ô" reads as "8"): these are drawn here, with an open one
    match c {
        'ô' => return Some([0x0C, 0x12, 0x00, 0x1E, 0x33, 0x33, 0x1E, 0x00]),
        'â' => return Some([0x0C, 0x12, 0x1E, 0x30, 0x3E, 0x33, 0x7E, 0x00]),
        'ê' => return Some([0x0C, 0x12, 0x1E, 0x33, 0x3F, 0x03, 0x1E, 0x00]),
        'Ô' => return Some([0x0C, 0x12, 0x1E, 0x33, 0x33, 0x33, 0x1E, 0x00]),
        _ => {}
    }
    font8x8::BASIC_FONTS.get(c).or_else(|| font8x8::LATIN_FONTS.get(c)).or_else(|| font8x8::BASIC_FONTS.get('?'))
}

/// Text width in pixels (scale 1).
pub fn width(t: &str) -> f32 {
    t.chars().count() as f32 * 8.0
}
