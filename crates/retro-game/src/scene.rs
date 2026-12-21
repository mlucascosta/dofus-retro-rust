//! The scene: **the drawing contract** between the game and whoever draws (`ESPECIFICACOES/13-cena-e-desenho.md`).
//!
//! The core builds a [`Scene`] — ordered list of pieces (crop of a sheet page, position, anchor, signed scale =
//! flip, rotation, colors per slot, transparency), rectangles and texts. Whoever draws (this crate's software
//! compositor, a light window, or another shell) only needs the scene and the sheet pages; it knows nothing about
//! maps, actors or animations.

use crate::grid::Grid;
use crate::resources::{Resources, SheetId};
use retro_data::destination::PlainMap;
use retro_data::map_graphics::{map_pieces, MapLayer};

/// A sheet piece to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub sheet: SheetId,
    pub page: usize,
    /// Crop on the page (x, y, width, height), in sheet pixels.
    pub crop: (u32, u32, u32, u32),
    /// Crop point (sheet pixels) that sits over the origin.
    pub anchor: (f32, f32),
    /// Sheet pixels per scene pixel.
    pub zoom: f32,
    /// Origin in the scene, in scene pixels.
    pub x: f32,
    pub y: f32,
    /// Horizontal and vertical scale; negative = flip.
    pub scale: (f32, f32),
    /// Rotation in quarter turns, clockwise, after the scale.
    pub rotation: u8,
    /// Color of each slot (1 to 5; index 0 = slot 1), when the piece is painted through the mask.
    pub colors: Option<[Option<u32>; 5]>,
    /// Opacity from 0 to 1.
    pub alpha: f32,
    /// Color transform (UI pieces: the template tints shapes this way), applied after the paint rule.
    pub tint: Option<retro_data::layout::ColorTransform>,
    /// Color (0xRRGGBB) that replaces the key color of the art ([`KEY_COLOR`]): UI skins are drawn in the key color
    /// where the style of the component chooses the color.
    pub key: Option<u32>,
    /// Colors (background, border) that replace the drawn background and border of a skin whose parts are not in the
    /// key color (the tab skins): see [`paint_tone`].
    pub tone: Option<(u32, u32)>,
    /// Only the part inside this box (x0, y0, x1, y1, scene pixels) is drawn (template masks).
    pub clip: Option<(f32, f32, f32, f32)>,
    /// Silhouette of a template mask of art: the piece shows only where this art is opaque (its own place and scale).
    pub shape: Option<Box<Piece>>,
}

/// Key color of the UI art: the points the component style paints (pure magenta in the program art).
pub const KEY_COLOR: [u8; 3] = [255, 0, 255];

/// Whether an art point is a shade of the key color: red and blue equal, green well below them (pure magenta, its
/// lighter edge and its darker edge).
pub fn is_key(c: [u8; 4]) -> bool {
    c[0].abs_diff(c[2]) <= 12 && c[0] >= 96 && u16::from(c[1]) + 40 <= u16::from(c[0])
}

/// Drawn color of the background of the tab skins (a gradient of this hue, darker towards the edges) and of their
/// border. The original paints these named parts with the colors of the style; the flattened art keeps them drawn.
pub const TONE_BACKGROUND: [u8; 3] = [0x99, 0x33, 0x00];
pub const TONE_BORDER: [u8; 3] = [0xCC, 0xCC, 0xCC];

/// A point of a tab skin painted with the style colors: the background hue (red three times the green, no blue)
/// takes `background` with the same shade, the border gray takes `border`; any other point stays as drawn.
pub fn paint_tone(c: [u8; 4], (background, border): (u32, u32)) -> [u8; 4] {
    let rgb = |v: u32| [(v >> 16) as u8, (v >> 8) as u8, v as u8];
    if c[2] == 0 && c[0] >= 0x60 && (i32::from(c[1]) * 3 - i32::from(c[0])).abs() <= 6 {
        let shade = f32::from(c[0]) / f32::from(TONE_BACKGROUND[0]);
        let [r, g, b] = rgb(background);
        let s = |x: u8| (f32::from(x) * shade).round().clamp(0.0, 255.0) as u8;
        return [s(r), s(g), s(b), c[3]];
    }
    if [c[0], c[1], c[2]] == TONE_BORDER {
        let [r, g, b] = rgb(border);
        return [r, g, b, c[3]];
    }
    c
}

/// The key-colored point painted with `color` (0xRRGGBB), keeping its shade: a darker key gives a darker color, a
/// lighter key (green raised) goes towards white. The transparency stays.
pub fn paint_key(c: [u8; 4], color: u32) -> [u8; 4] {
    let dark = f32::from(c[0]) / 255.0;
    let light = f32::from(c[1]) / 255.0;
    let channel = |shift: u32| {
        let base = ((color >> shift) & 0xFF) as f32 * dark;
        (base + (255.0 - base) * light).round().clamp(0.0, 255.0) as u8
    };
    [channel(16), channel(8), channel(0), c[3]]
}

/// Scene item.
#[derive(Debug, Clone, PartialEq)]
pub enum Drawing {
    Piece(Piece),
    /// Filled rectangle (RGBA).
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: [u8; 4],
    },
    /// Text in a font of the pack, aligned inside a box (x, y, width, height): `align` 0 = left, 1 = center,
    /// 2 = right; vertically centered. Whoever draws falls back to the bitmap font when the pack lacks the font.
    Label {
        rect: (f32, f32, f32, f32),
        text: String,
        color: [u8; 4],
        align: u8,
        face: String,
        size: u16,
    },
    /// Text in an 8 × 8 bitmap font (integer scale).
    Text {
        x: f32,
        y: f32,
        text: String,
        color: [u8; 4],
        scale: u32,
    },
}

/// Drawing order: layer, then depth, then insertion order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DrawOrder {
    pub layer: u8,
    pub depth: i64,
}

/// Drawing layers. Actors and map layer-2 objects share the `WORLD` layer, sorted by depth.
pub mod layer {
    pub const BACKGROUND: u8 = 0;
    pub const GROUND: u8 = 1;
    pub const OBJECT1: u8 = 2;
    pub const WORLD: u8 = 3;
    pub const OVERLAY: u8 = 4;
    pub const UI: u8 = 10;
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    pub width: u32,
    pub height: u32,
    pub background: [u8; 4],
    items: Vec<(DrawOrder, usize, Drawing)>,
}

impl Scene {
    pub fn new(width: u32, height: u32, background: [u8; 4]) -> Self {
        Scene { width, height, background, items: Vec::new() }
    }

    pub fn push(&mut self, order: DrawOrder, d: Drawing) {
        let n = self.items.len();
        self.items.push((order, n, d));
    }

    /// Moves every item of `other` into this scene, each one passed through `turn` first (a mold drawn apart and
    /// then turned, like the arrow of the compass).
    pub fn absorb(&mut self, other: Scene, turn: impl Fn(Drawing) -> Drawing) {
        for (order, _, drawing) in other.items {
            self.push(order, turn(drawing));
        }
    }

    /// The items in drawing order (the first one is at the bottom).
    pub fn items(&self) -> Vec<(&DrawOrder, &Drawing)> {
        let mut v: Vec<&(DrawOrder, usize, Drawing)> = self.items.iter().collect();
        v.sort_by_key(|(o, n, _)| (*o, *n));
        v.into_iter().map(|(o, _, d)| (o, d)).collect()
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }
}

/// Protocol colors (three slots) → the five slots of the piece.
pub fn slot_colors(c: &[retro_protocol::ids::Color; 3]) -> Option<[Option<u32>; 5]> {
    if c.iter().all(|x| x.0.is_none()) {
        return None;
    }
    Some([c[0].0, c[1].0, c[2].0, None, None])
}

/// Puts the whole map in the scene (background, ground, objects 1 and 2) at instant `now_ms`, with the map origin at
/// (`dx`, `dy`). Rules in `08-graficos-de-mapa.md`; animated ones move with time, with a random start frame when the
/// animation is marked `aleatorio`. Returns how many pieces found no graphic.
pub fn for_map(
    scene: &mut Scene,
    rec: &mut Resources,
    map: &PlainMap,
    now_ms: u64,
    seed: u64,
    offset: (f32, f32),
) -> usize {
    let mut missing = 0;
    for p in map_pieces(map) {
        let Some((sheet, anim)) = rec.map_graphics(&p) else {
            missing += 1;
            continue;
        };
        let (n, fps, random) = {
            let f = rec.sheet(sheet);
            let a = &f.animations[anim];
            (a.frames.len(), f.frames_per_second, a.random)
        };
        let frame = match p.fixed_frame {
            Some(q) => (q as usize).min(n.saturating_sub(1)),
            // the frames of a ground symbol are drawings of one tile, never an animation: its slopes, or (marked random)
            // variants of the texture, of which the program picks one for the cell and keeps it
            None if p.layer == MapLayer::Ground => {
                if random && n > 1 {
                    crate::animation::random_frame(seed, p.cell, p.number, n)
                } else {
                    0
                }
            }
            None if n > 1 => {
                let start = if random { crate::animation::random_frame(seed, p.cell, p.number, n) } else { 0 };
                let fps = if fps > 0.0 { fps } else { 12.0 };
                (start + (now_ms as f64 * fps / 1000.0) as usize) % n
            }
            None => 0,
        };
        let Some(mut piece) = rec.piece(sheet, anim, frame) else {
            missing += 1;
            continue;
        };
        piece.x = p.x + offset.0;
        piece.y = p.y + offset.1;
        piece.scale = p.scale;
        piece.rotation = p.rotation;
        let order = match p.layer {
            MapLayer::Background => DrawOrder { layer: layer::BACKGROUND, depth: 0 },
            MapLayer::Ground => DrawOrder { layer: layer::GROUND, depth: p.depth as i64 },
            MapLayer::Object1 => DrawOrder { layer: layer::OBJECT1, depth: p.depth as i64 },
            MapLayer::Object2 => DrawOrder { layer: layer::WORLD, depth: p.depth as i64 },
        };
        scene.push(order, Drawing::Piece(piece));
    }
    missing
}

/// Depth of an actor on cell `c`: in front of object 2 of the same cell (which uses `c × 100`).
pub fn actor_depth(c: i32) -> i64 {
    i64::from(c) * 100 + 50
}

/// Highlight diamond on a cell (cursor, path), as two thin rectangles do not work: diamond points.
pub fn by_diamond(scene: &mut Scene, grid: &Grid, c: i32, color: [u8; 4], offset: (f32, f32)) {
    let (cx, cy) = grid.center(c);
    let (cx, cy) = (cx + offset.0, cy + offset.1);
    // the cell filled, as the game shows a highlighted cell: one band of pixels per row of the diamond
    let (w, h) = (DIAMOND_HALF.0, DIAMOND_HALF.1);
    let rows = (2.0 * h) as i32;
    for r in 0..rows {
        let y = -h + r as f32 + 0.5;
        let half = w * (1.0 - y.abs() / h);
        scene.push(
            DrawOrder { layer: layer::OBJECT1, depth: i64::MAX },
            Drawing::Rect { x: cx - half, y: cy + y - 0.5, width: 2.0 * half, height: 1.0, color },
        );
    }
}

/// Half width and half height of the diamond of a cell on the screen.
const DIAMOND_HALF: (f32, f32) = (26.5, 13.5);
