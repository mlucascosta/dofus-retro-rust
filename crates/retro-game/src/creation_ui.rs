//! The class carousel of the character creation (`ClassSelector` of `UI_CreateCharacter`, which the original builds
//! in code): the portrait of the class being made in the middle, its two neighbours beside it and the next two small
//! at the ends, each on its round back; the arrows turn it, a click on a portrait picks that class, the two round
//! buttons under the middle portrait pick the gender.

use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Piece, Scene};
use retro_protocol::ids::{Color, Gender};

/// Centre and scale of each place of the carousel, from the leftmost (two before the class) to the rightmost.
const PLACES: [(f32, f32, f32); 5] =
    [(88.0, 107.0, 0.42), (203.0, 135.0, 0.75), (376.0, 140.0, 1.0), (547.0, 135.0, 0.75), (658.0, 107.0, 0.42)];
/// Side of the round back of a portrait at scale 1.
const BACK_SIDE: f32 = 149.0;
/// The arrows (`_mcLeft`, `_mcRight`) and the gender buttons (the two round shapes under the middle portrait), from
/// the template: x, y, width, height.
const LEFT_ARROW: (f32, f32, f32, f32) = (270.35, 209.1, 48.4, 61.7);
const RIGHT_ARROW: (f32, f32, f32, f32) = (477.45, 209.1, 48.4, 61.7);
const MALE_BUTTON: (f32, f32, f32, f32) = (285.7, 204.35, 43.77, 43.77);
const FEMALE_BUTTON: (f32, f32, f32, f32) = (418.5, 204.5, 43.82, 43.82);
/// Depth of the carousel over the screen template.
const DEPTH: i64 = 5;

fn inside((x0, y0, w, h): (f32, f32, f32, f32), x: f32, y: f32) -> bool {
    x >= x0 && x < x0 + w && y >= y0 && y < y0 + h
}

/// The art `path` (`raiz`) centred on `centre` at `scale`.
fn art(rec: &mut Resources, path: &str, centre: (f32, f32), scale: f32) -> Option<Piece> {
    let sheet = rec.sheet_at(path)?;
    let anim = rec.sheet(sheet).animations.iter().position(|a| a.name == "raiz").unwrap_or(0);
    let mut p = rec.piece(sheet, anim, 0)?;
    let (w, h) = rec.art_size(sheet, anim)?;
    let z = p.zoom.max(1.0);
    p.scale = (scale, scale);
    p.x = centre.0 - w * scale / 2.0 + p.anchor.0 / z * scale;
    p.y = centre.1 - h * scale / 2.0 + p.anchor.1 / z * scale;
    Some(p)
}

/// The class `offset` places from `breed` in the list (turning round).
fn neighbour(breeds: &[(u16, String)], breed: u16, offset: i32) -> Option<u16> {
    let n = breeds.len() as i32;
    let at = breeds.iter().position(|b| b.0 == breed)? as i32;
    Some(breeds[(at + offset).rem_euclid(n) as usize].0)
}

/// Draws the carousel; false when the pack has no portrait of the class being made (the list stays then).
pub fn draw(
    c: &mut Scene,
    rec: &mut Resources,
    breeds: &[(u16, String)],
    breed: u16,
    gender: Gender,
    colors: &[Color; 3],
) -> bool {
    draw_colors(c, colors);
    let female = u16::from(gender == Gender::Female);
    if rec.sheet_at(&format!("ilustracoes/breeds/slide/{}", breed * 10 + female)).is_none() {
        return false;
    }
    // the far ones first, so the nearer ones cover them
    for i in [0usize, 4, 1, 3, 2] {
        let (x, y, s) = PLACES[i];
        let Some(b) = neighbour(breeds, breed, i as i32 - 2) else { continue };
        let order = DrawOrder { layer: layer::UI, depth: DEPTH + (2 - (i as i64 - 2).abs()) * 2 };
        if let Some(p) = art(rec, &format!("ilustracoes/breeds/back/{b}"), (x, y), s) {
            c.push(order, Drawing::Piece(p));
        }
        let next = DrawOrder { depth: order.depth + 1, ..order };
        if let Some(p) = art(rec, &format!("ilustracoes/breeds/slide/{}", b * 10 + female), (x, y), s) {
            c.push(next, Drawing::Piece(p));
        }
    }
    true
}

/// The colour selector of the creation (`ColorSelector`, `@63` of `UI_CreateCharacter`): where it is, its colour
/// square, the three colour buttons (their paths and corners), the side of their swatch and the reset button.
const COLORS_AT: (f32, f32) = (461.25, 310.5);
const COLOR_SQUARE: (f32, f32, f32, f32) = (66.45, 8.7, 159.0, 80.0);
pub const COLOR_BUTTONS: [&str; 3] = ["@63/_btnColor1", "@63/_btnColor2", "@63/_btnColor3"];
const COLOR_BUTTON_AT: [(f32, f32); 3] = [(10.0, 7.55), (10.1, 35.95), (10.4, 66.15)];
const SWATCH: f32 = 20.0;
const COLOR_RESET: (f32, f32, f32, f32) = (225.9, 3.0, 12.0, 12.0);

/// The swatch of each colour chosen, over its button (a button without a colour keeps its "none" drawing).
fn draw_colors(c: &mut Scene, colors: &[Color; 3]) {
    for (color, (bx, by)) in colors.iter().zip(COLOR_BUTTON_AT) {
        let Some(rgb) = color.0 else { continue };
        let rgba = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255];
        let (x, y) = (COLORS_AT.0 + bx + 1.0, COLORS_AT.1 + by + 1.0);
        c.push(
            DrawOrder { layer: layer::UI, depth: DEPTH + 10 },
            Drawing::Rect { x, y, width: SWATCH - 2.0, height: SWATCH - 2.0, color: rgba },
        );
    }
}

/// A click on the colour selector: a colour button picks the colour being set, the colour square sets it (its strip
/// darkens it), the reset button takes all three back to the colours of the class. False when the click is elsewhere.
pub fn color_click(colors: &mut [Color; 3], slot: &mut usize, x: f32, y: f32) -> bool {
    let (x, y) = (x - COLORS_AT.0, y - COLORS_AT.1);
    if let Some(i) = COLOR_BUTTON_AT.iter().position(|&(bx, by)| inside((bx, by, SWATCH, SWATCH), x, y)) {
        *slot = i;
        return true;
    }
    if inside(COLOR_RESET, x, y) {
        *colors = [Color::NONE; 3];
        return true;
    }
    let (sx, sy, sw, sh) = COLOR_SQUARE;
    if !inside(COLOR_SQUARE, x, y) {
        return false;
    }
    let (main, strip) = crate::template::color_picker_parts(sw);
    let (u, v) = (x - sx, (y - sy) / sh);
    let rgb = if u < main {
        crate::template::color_picker_hue(u / main, v)
    } else if u >= strip && u < strip + 10.0 {
        crate::template::color_darker(colors[*slot].0.unwrap_or(0xFF_FF_FF), v)
    } else {
        return true;
    };
    colors[(*slot).min(2)] = Color(Some(rgb));
    true
}

/// What a click on the carousel picks: the class and the gender, or `None` when the click is elsewhere.
pub fn click(breeds: &[(u16, String)], breed: u16, gender: Gender, x: f32, y: f32) -> Option<(u16, Gender)> {
    if inside(MALE_BUTTON, x, y) {
        return Some((breed, Gender::Male));
    }
    if inside(FEMALE_BUTTON, x, y) {
        return Some((breed, Gender::Female));
    }
    if inside(LEFT_ARROW, x, y) {
        return Some((neighbour(breeds, breed, -1)?, gender));
    }
    if inside(RIGHT_ARROW, x, y) {
        return Some((neighbour(breeds, breed, 1)?, gender));
    }
    // a portrait: the nearest place whose round back holds the point (the middle one keeps the class)
    PLACES
        .iter()
        .enumerate()
        .find_map(|(i, &(cx, cy, s))| {
            let r = BACK_SIDE * s / 2.0;
            ((x - cx).powi(2) + (y - cy).powi(2) <= r * r).then(|| neighbour(breeds, breed, i as i32 - 2))?
        })
        .map(|b| (b, gender))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Vec<(u16, String)> {
        (1..=12).map(|b| (b, format!("classe {b}"))).collect()
    }

    #[test]
    fn the_arrows_turn_round_and_the_buttons_pick_the_gender() {
        let l = list();
        assert_eq!(click(&l, 1, Gender::Male, 280.0, 230.0), Some((12, Gender::Male)));
        assert_eq!(click(&l, 12, Gender::Male, 490.0, 230.0), Some((1, Gender::Male)));
        assert_eq!(click(&l, 5, Gender::Male, 440.0, 226.0), Some((5, Gender::Female)));
        assert_eq!(click(&l, 5, Gender::Female, 307.0, 226.0), Some((5, Gender::Male)));
    }

    #[test]
    fn the_colour_buttons_pick_the_colour_the_square_sets_and_reset_clears() {
        let mut colors = [Color::NONE; 3];
        let mut slot = 0;
        // the second colour button
        assert!(color_click(&mut colors, &mut slot, 461.25 + 15.0, 310.5 + 40.0));
        assert_eq!(slot, 1);
        // the top left corner of the square: pure red
        assert!(color_click(&mut colors, &mut slot, 461.25 + 67.0, 310.5 + 9.0));
        assert_eq!(colors[1].0.map(|c| c >> 16), Some(0xFF));
        assert_eq!(colors[0], Color::NONE);
        // the bottom of the darkness strip: black
        assert!(color_click(&mut colors, &mut slot, 461.25 + 66.45 + 134.0, 310.5 + 8.7 + 79.9));
        assert_eq!(colors[1].0, Some(0));
        assert!(color_click(&mut colors, &mut slot, 461.25 + 230.0, 310.5 + 8.0));
        assert_eq!(colors, [Color::NONE; 3]);
        assert!(!color_click(&mut colors, &mut slot, 100.0, 100.0));
    }

    #[test]
    fn a_side_portrait_picks_its_class_and_the_rest_of_the_screen_is_not_the_carousel() {
        let l = list();
        assert_eq!(click(&l, 5, Gender::Male, 547.0, 135.0), Some((6, Gender::Male)));
        assert_eq!(click(&l, 5, Gender::Male, 88.0, 107.0), Some((3, Gender::Male)));
        assert_eq!(click(&l, 5, Gender::Male, 376.0, 140.0), Some((5, Gender::Male)));
        assert_eq!(click(&l, 5, Gender::Male, 376.0, 470.0), None);
    }
}
