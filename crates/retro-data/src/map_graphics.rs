//! Map graphics: what to draw on each cell (background, ground, object 1, object 2), where and how, and which data
//! pack sheet holds each symbol. Specification: `ESPECIFICACOES/08-graficos-de-mapa.md`.
//!
//! [`map_pieces`] only needs the parsed map; [`MapGraphics`] finds the sheet and animation of each piece in the pack.

use crate::destination::PlainMap;
use crate::error::DataError;
use crate::map::screen_position;
use crate::sheet::{FrameSheet, SheetAnimation};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MapLayer {
    Background,
    Ground,
    Object1,
    Object2,
}

/// Scale the original program uses to draw a piece rotated a quarter turn (53 × 27 diamond lying down).
pub const ROTATION_SCALE: (f32, f32) = (0.5185, 1.9286);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapPiece {
    pub layer: MapLayer,
    /// Cell index (0 for the background).
    pub cell: usize,
    /// Symbol number (ground, object or background).
    pub number: u32,
    /// Symbol origin on screen, in original client pixels.
    pub x: f32,
    pub y: f32,
    /// Rotation in quarter turns (0 to 3), clockwise.
    pub rotation: u8,
    /// Horizontal and vertical scale (negative = flipped).
    pub scale: (f32, f32),
    /// Fixed frame (starting at 0), when the program stops the symbol on one frame (sloped ground). None = animates.
    pub fixed_frame: Option<u32>,
    pub interactive: bool,
    /// Drawing order inside the layer (higher on top).
    pub depth: u32,
}

/// Lists the pieces of a map in drawing order: background, then ground, object 1 and object 2, each layer per cell.
///
/// Rules (read from the original program, see the specification): only active cells; sloped ground (slope ≠ 1)
/// stays on the slope frame and does not rotate; flat ground rotates `rotation × 90°` and, when rotated a quarter,
/// uses [`ROTATION_SCALE`]; object 1 rotates the same way only when the ground is flat; flipping changes the sign of
/// the horizontal scale; object 2 does not rotate and may be interactive.
pub fn map_pieces(map: &PlainMap) -> Vec<MapPiece> {
    let mut out = Vec::new();
    if let Some(f) = map.fields.get("backgroundNum").and_then(|v| v.trim().parse::<u32>().ok()).filter(|n| *n > 0) {
        out.push(MapPiece {
            layer: MapLayer::Background,
            cell: 0,
            number: f,
            x: 0.0,
            y: 0.0,
            rotation: 0,
            scale: (1.0, 1.0),
            fixed_frame: None,
            interactive: false,
            depth: 0,
        });
    }
    let rotate = |rotation: u8, flipped: bool| {
        let mut e = if rotation % 2 == 1 { ROTATION_SCALE } else { (1.0, 1.0) };
        if flipped {
            e.0 = -e.0;
        }
        e
    };
    let mut layers: [Vec<MapPiece>; 3] = Default::default();
    for (i, c) in map.cells.iter().enumerate() {
        let fields = c.fields();
        if !fields.active {
            continue;
        }
        let k = c.layers();
        let (x, y) = screen_position(i, map.width, fields.height);
        let base = MapPiece {
            layer: MapLayer::Ground,
            cell: i,
            number: 0,
            x,
            y,
            rotation: 0,
            scale: (1.0, 1.0),
            fixed_frame: None,
            interactive: false,
            depth: i as u32,
        };
        let flat = fields.slope == 1;
        if fields.ground != 0 {
            let (rotation, fixed_frame) =
                if flat { (k.ground_rotation, None) } else { (0, Some(u32::from(fields.slope).saturating_sub(1))) };
            layers[0].push(MapPiece {
                number: u32::from(fields.ground),
                rotation,
                scale: rotate(rotation, k.ground_flipped),
                fixed_frame,
                ..base
            });
        }
        if fields.object1 != 0 {
            let rotation = if flat { k.object1_rotation } else { 0 };
            layers[1].push(MapPiece {
                layer: MapLayer::Object1,
                number: u32::from(fields.object1),
                rotation,
                scale: rotate(rotation, k.object1_flipped),
                ..base
            });
        }
        if fields.object2 != 0 {
            layers[2].push(MapPiece {
                layer: MapLayer::Object2,
                number: u32::from(fields.object2),
                scale: if k.object2_flipped { (-1.0, 1.0) } else { (1.0, 1.0) },
                interactive: fields.interactive,
                depth: i as u32 * 100,
                ..base
            });
        }
    }
    for c in layers {
        out.extend(c);
    }
    out
}

/// The map graphics sheets of the data pack (`graficos-de-mapa/<g1, g2, o1..o12, cell>`) and, for each number, where
/// it is. Ground and backgrounds come from the `g*` sheets (the original attaches both from the same library, by the
/// same number), objects from `o*`. `graficos-de-mapa/fundos/*` is the sub-area art of the world map, not backgrounds,
/// so it is not read here.
#[derive(Debug, Default)]
pub struct MapGraphics {
    pub sheets: Vec<FrameSheet>,
    index: HashMap<(MapLayer, u32), (usize, usize)>,
}

fn folder_layer(name: &str) -> Option<MapLayer> {
    if name.starts_with('g') {
        Some(MapLayer::Ground)
    } else if name.starts_with('o') {
        Some(MapLayer::Object1)
    } else {
        None
    }
}

impl MapGraphics {
    /// Reads the sheets of `<pack>/graficos-de-mapa`. Folders that are not sheets are ignored.
    pub fn open(pack: &Path) -> Result<Self, DataError> {
        let root = pack.join("graficos-de-mapa");
        let mut g = MapGraphics::default();
        let mut folders: Vec<(MapLayer, std::path::PathBuf)> = Vec::new();
        let mut names: Vec<_> = std::fs::read_dir(&root)?.flatten().map(|e| e.path()).collect();
        names.sort();
        for p in names {
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if let Some(c) = folder_layer(&name) {
                folders.push((c, p));
            }
        }
        for (layer, p) in folders {
            if !p.join("folha.json").exists() {
                continue;
            }
            let sheet = FrameSheet::open(&p)?;
            let n = g.sheets.len();
            for (k, a) in sheet.animations.iter().enumerate() {
                let number = a.number.or_else(|| a.name.parse().ok());
                if let Some(number) = number {
                    // the first file that has the number wins (some numbers repeat across files)
                    g.index.entry((layer, number)).or_insert((n, k));
                }
            }
            g.sheets.push(sheet);
        }
        Ok(g)
    }

    /// Sheet and animation of a piece (objects 1 and 2 look in the same sheets).
    pub fn locate(&self, piece: &MapPiece) -> Option<(&FrameSheet, &SheetAnimation)> {
        // object 2 is drawn from the object sheets; the background is a ground symbol with the `backgroundNum` number
        let layer = match piece.layer {
            MapLayer::Object2 => MapLayer::Object1,
            MapLayer::Background => MapLayer::Ground,
            layer => layer,
        };
        let &(f, a) = self.index.get(&(layer, piece.number))?;
        let sheet = &self.sheets[f];
        Some((sheet, &sheet.animations[a]))
    }

    pub fn count(&self) -> usize {
        self.index.len()
    }
}

/// Top-left corner of the frame on screen, for a piece without rotation or flip: origin − anchor ÷ zoom.
pub fn screen_corner(piece: &MapPiece, sheet: &FrameSheet, anim: &SheetAnimation) -> (f32, f32) {
    let z = sheet.zoom.max(1) as f32;
    (piece.x - anim.anchor.0 as f32 / z, piece.y - anim.anchor.1 as f32 / z)
}
