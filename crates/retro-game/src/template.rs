//! Screens drawn from the data pack: the template of each screen (`leiaute-1`), the program art sheet (skins, icons,
//! static pieces) and the style table. Specification: `ESPECIFICACOES/10-interface-e-leiautes.md` §3 and
//! `ESPECIFICACOES/16-interface-do-pacote.md`.
//!
//! A template is a list of components in depth order. Each one is either
//! - a **static piece** (shape, clip, static text): drawn with its art animation (`arte`), scaled and tinted;
//! - a **composite** component (one whose kind has its own template): drawn by recursion, inside the parent transform;
//! - a **library component** (button, label, text field, list, window...): drawn here from its parameters (skin and
//!   icon names, style) and from what the game fills in ([`Fill`]).
//!
//! Every component gets a **path** (instance names joined by `/`; a component without a readable name is `@<depth>`),
//! used to fill it, hide it, and to know what a click hit. Which path plays which role in each screen is data in
//! [`crate::ui_roles`].

use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Piece, Scene};
use retro_data::layout::{ColorTransform, Layout, LayoutComponent};
use std::collections::HashMap;

/// What the game puts in a component (by path).
#[derive(Debug, Clone, PartialEq)]
pub enum Fill {
    /// Not drawn (not clickable).
    Hidden,
    /// The component is moved by this offset (in scene pixels) from where the template puts it.
    Shift(f32, f32),
    /// Text of a label, text field or button (replaces the template text).
    Text(String),
    /// Width in pixels of a label: a box wider than this is narrowed around its centre, so its text fits it (the
    /// life number in the heart, whose box is wider than the heart art).
    Width(f32),
    /// Rows of a list; the selected one is highlighted.
    Lines { lines: Vec<String>, selected: Option<usize> },
    /// Button drawn pressed (down skin).
    Pressed,
    /// Button drawn released even when the template marks it selected (the tabs that are not shown).
    Released,
    /// Fraction from 0 to 1 (progress bar, clock).
    Gauge(f32),
    /// Pieces drawn centered in the component box (icon in a slot, sprite in a viewer).
    Pieces(Vec<Piece>),
    /// Cells of an item grid, in reading order: the pieces of each one (its icon), the text at its bottom right
    /// (a quantity) and whether it is the picked one.
    Cells(Vec<Cell>),
    /// Rows of a list or grid drawn by its row template: one set of fills per row, by the paths
    /// inside the row template.
    Rows(Vec<Fills>),
    /// Pieces drawn with their origin on the component origin (content of a loader: a sprite standing on it).
    PiecesAtOrigin(Vec<Piece>),
    /// Rows of an item list drawn by code in the component box (the original makes the list at run time): icon, name,
    /// a text at the right end, and the picked one highlighted.
    ItemRows(Vec<ItemRow>),
    /// Text field with the keyboard focus (draws a cursor).
    Focused,
    /// Selected slot or row: a light frame around the component box.
    Selected,
    /// Width and height the game sets by code on a component the template leaves at zero (the tab buttons of the bar).
    /// The box starts at the component origin.
    Size(f32, f32),
}

/// One row of an item list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ItemRow {
    pub pieces: Vec<Piece>,
    pub name: String,
    pub right: String,
    pub selected: bool,
}

/// Height of a line of text drawn in a box that is not a list.
pub const TEXT_LINE: f32 = 15.0;

/// Height of a row of an item list.
pub const ITEM_ROW: f32 = 20.0;

/// One cell of an item grid.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cell {
    pub pieces: Vec<Piece>,
    pub label: String,
    pub selected: bool,
}

/// Columns of an item grid and colors of an item slot (frame, inside, picked frame). **To be checked** with the
/// original: the slot is drawn by code there.
pub const GRID_COLUMNS: u32 = 4;

/// Columns of an item grid of this size: four, or as many square cells as fit in a row when the grid is lower than
/// those four cells (the one-row grids of the workbench) or too narrow for four (a single slot).
pub fn grid_columns(width: f32, height: f32) -> u32 {
    if height > 0.0 && (height < width / GRID_COLUMNS as f32 || width / (GRID_COLUMNS as f32) < 30.0) {
        (width / height).round().max(1.0) as u32
    } else {
        GRID_COLUMNS
    }
}

/// The cell of an item grid under a point inside it.
pub fn grid_cell(width: f32, height: f32, x: f32, y: f32) -> usize {
    let columns = grid_columns(width, height);
    let side = width / columns as f32;
    (y / side).floor() as usize * columns as usize + (x / side).floor() as usize
}
pub const SLOT_FRAME: [u8; 4] = [81, 74, 60, 255];
pub const SLOT_INSIDE: [u8; 4] = [190, 184, 148, 255];
pub const SLOT_PICKED: [u8; 4] = [255, 102, 0, 255];

/// Fills by path.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fills {
    map: HashMap<String, Vec<Fill>>,
}

impl Fills {
    pub fn set(&mut self, path: &str, f: Fill) -> &mut Self {
        self.map.entry(path.to_owned()).or_default().push(f);
        self
    }

    pub fn get(&self, path: &str) -> &[Fill] {
        self.map.get(path).map_or(&[], Vec::as_slice)
    }

    fn hidden(&self, path: &str) -> bool {
        self.get(path).iter().any(|f| matches!(f, Fill::Hidden))
    }

    fn text(&self, path: &str) -> Option<&str> {
        self.get(path).iter().find_map(|f| if let Fill::Text(t) = f { Some(t.as_str()) } else { None })
    }

    fn width(&self, path: &str) -> Option<f32> {
        self.get(path).iter().find_map(|f| if let Fill::Width(w) = f { Some(*w) } else { None })
    }

    fn has(&self, path: &str, f: &Fill) -> bool {
        self.get(path).iter().any(|x| x == f)
    }
}

/// A component as placed on the screen: its path, kind and box (x, y, width, height).
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub path: String,
    pub kind: String,
    pub rect: (f32, f32, f32, f32),
}

impl Placed {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let (rx, ry, w, h) = self.rect;
        x >= rx && y >= ry && x < rx + w && y < ry + h
    }
}

/// Side of the cells the colour square is painted in.
const COLOR_CELL: f32 = 3.0;
/// Width of the darkness strip of the colour square, the gap before it and the margin after it (the right end of the
/// component lies under the frame of its selector).
const COLOR_STRIP: (f32, f32, f32) = (10.0, 4.0, 20.0);

/// Width of the hue part of a colour square `width` wide, and where its darkness strip starts.
pub fn color_picker_parts(width: f32) -> (f32, f32) {
    let main = (width - COLOR_STRIP.0 - COLOR_STRIP.1 - COLOR_STRIP.2).max(1.0);
    (main, main + COLOR_STRIP.1)
}

/// The colour (0xRRGGBB) at `(u, v)` of the hue part of the colour square, both in 0..1: the hue from left to right,
/// full at the top and paler down to white at the bottom.
pub fn color_picker_hue(u: f32, v: f32) -> u32 {
    let h = u.clamp(0.0, 1.0) * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    let pale = v.clamp(0.0, 1.0);
    let ch = |c: f32| ((c + (1.0 - c) * pale) * 255.0).round() as u32;
    (ch(r) << 16) | (ch(g) << 8) | ch(b)
}

/// `rgb` made darker by `v` in 0..1 (0 keeps it, 1 is black): the darkness strip of the colour square.
pub fn color_darker(rgb: u32, v: f32) -> u32 {
    let k = 1.0 - v.clamp(0.0, 1.0);
    let ch = |shift: u32| ((((rgb >> shift) & 0xFF) as f32 * k).round() as u32) << shift;
    ch(16) | ch(8) | ch(0)
}

/// Bars of a slider whose mold gives no range.
const SLIDER_MARKERS: usize = 10;

/// Library components the engine draws itself (their art is a skin chosen by parameter, or nothing).
pub const LIBRARY: [&str; 21] = [
    "ContainerGrid",
    "VolumeSlider",
    "ColorPicker",
    "Button",
    "Label",
    "TextInput",
    "TextArea",
    "List",
    "DataGrid",
    "Window",
    "BackgroundHidder",
    "Container",
    "ProgressBar",
    "ComboBox",
    "GAPILoader",
    "StylizedRectangle",
    "CircleChrono",
    "ScrollBar",
    "ChatArea",
    "Loader",
    "texto_editavel",
];

/// Default skin of a button without a `backgroundUp` parameter.
pub const DEFAULT_BUTTON_SKIN: (&str, &str) = ("ButtonNormalUp", "ButtonNormalDown");

/// Text color of a typing field without a style.
const INPUT_TEXT: [u8; 4] = [81, 74, 60, 255];
/// Face of a template text field whose font has no name in the pack (the display fonts): the bold face.
const BOLD_FACE: &str = "Font2";
/// Text color when the style is unknown.
const DEFAULT_TEXT: [u8; 4] = [255, 255, 255, 255];

/// Segment of a path for a component: its name when readable, otherwise `@<depth>`.
pub fn segment(c: &LayoutComponent) -> String {
    match &c.name {
        Some(n) if !n.is_empty() && n.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') => n.clone(),
        _ => format!("@{}", c.depth),
    }
}

/// Transform from template coordinates to the screen.
#[derive(Debug, Clone, Copy)]
struct Frame {
    x: f32,
    y: f32,
    sx: f32,
    sy: f32,
    tint: ColorTransform,
}

impl Frame {
    fn point(&self, x: f64, y: f64) -> (f32, f32) {
        (self.x + self.sx * x as f32, self.y + self.sy * y as f32)
    }

    fn child(&self, c: &LayoutComponent) -> Frame {
        let (x, y) = self.point(c.x, c.y);
        let tint = c.color.map_or(self.tint, |t| t.then(&self.tint));
        Frame { x, y, sx: self.sx * c.scale[0] as f32, sy: self.sy * c.scale[1] as f32, tint }
    }
}

fn rgba(rgb: u32, alpha: f32) -> [u8; 4] {
    [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8]
}

/// Drawing pass: the scene (or none, to only measure), and where it goes.
struct Pass<'a> {
    scene: Option<&'a mut Scene>,
    order: DrawOrder,
    fills: &'a Fills,
    placed: Vec<Placed>,
    level: usize,
    /// Box of the masks in force (x0, y0, x1, y1): nothing is drawn outside it.
    clip: Option<(f32, f32, f32, f32)>,
    /// Silhouette of the mask in force (its art): the pieces under it show only where that art is opaque.
    shape: Option<Piece>,
    /// Color the next art takes in its key-colored points (a skin painted by the component style).
    key: Option<u32>,
    /// Colors (background, border) the next art takes in its drawn background and border (a tab skin).
    tone: Option<(u32, u32)>,
    /// Font and size of the next texts (from the component style); the default when none.
    face: Option<(String, u16)>,
    /// Gauge in force for the art of a composite (base y, share from 0 to 1): its pieces grow from the base.
    gauge: Option<(f32, f32)>,
}

/// Scales a piece about `base` (the y of the edge the fill grows from) by the share `g` of a gauge: the origin moves
/// toward the base and the piece shrinks toward it, so the base stays where it is and the far edge comes down to it.
pub fn gauge_piece(p: &mut crate::scene::Piece, base: f32, g: f32) {
    p.y = base + g * (p.y - base);
    p.scale.1 *= g;
}

/// What a label style name says: the style names are regular, so a style
/// missing from the table is read from its own name.
struct NamedStyle {
    color: u32,
    align: &'static str,
    size: u16,
    face: &'static str,
}

fn named_style(name: &str) -> Option<NamedStyle> {
    if !name.ends_with("Label") && !name.ends_with("TextArea") {
        return None;
    }
    let color = [
        ("DarkBrown", 0x3D_35_26),
        ("LightBrown", 0xB4_A8_7D),
        ("Brown", 0x51_4A_3C),
        ("White", 0xFF_FF_FF),
        ("Black", 0x00_00_00),
        ("Red", 0xC1_00_00),
        ("Orange", 0xFF_66_00),
        ("Green", 0x00_99_00),
        ("Blue", 0x00_66_FF),
        ("Gray", 0x66_66_66),
    ]
    .iter()
    .find(|(w, _)| name.starts_with(w))
    .map(|(_, c)| *c)?;
    let align = ["Left", "Right", "Center"].iter().find(|a| name.contains(*a)).map_or("left", |a| match *a {
        "Right" => "right",
        "Center" => "center",
        _ => "left",
    });
    let size = [
        ("ExtraHuge", 40),
        ("Huge", 15),
        ("Big", 13),
        ("ExtraMedium", 12),
        ("Medium", 11),
        ("Normal", 12),
        ("VerySmall", 9),
        ("ExtraSmall", 9),
        ("Small", 10),
    ]
    .iter()
    .find(|(w, _)| name.contains(w))
    .map_or(DEFAULT_FACE.1, |(_, s)| *s);
    Some(NamedStyle { color, align, size, face: if name.contains("Bold") { BOLD_FACE } else { DEFAULT_FACE.0 } })
}

/// Font of a text whose style names none: the plain face of the program, at its most common size.
pub const DEFAULT_FACE: (&str, u16) = ("Font1", 10);

fn intersect(a: (f32, f32, f32, f32), b: Option<(f32, f32, f32, f32)>) -> (f32, f32, f32, f32) {
    match b {
        Some(b) => (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3)),
        None => a,
    }
}

impl Pass<'_> {
    fn push(&mut self, d: Drawing) {
        let d = match (d, self.clip) {
            (d, None) => d,
            (Drawing::Piece(mut p), Some(c)) => {
                p.clip = Some(intersect(c, p.clip));
                if p.shape.is_none() {
                    p.shape = self.shape.clone().map(Box::new);
                }
                Drawing::Piece(p)
            }
            (Drawing::Rect { x, y, width, height, color }, Some(c)) => {
                let (x0, y0, x1, y1) = intersect((x, y, x + width, y + height), Some(c));
                if x1 <= x0 || y1 <= y0 {
                    return;
                }
                Drawing::Rect { x: x0, y: y0, width: x1 - x0, height: y1 - y0, color }
            }
            (Drawing::Text { x, y, text, color, scale }, Some(c)) => {
                if x < c.0 || y < c.1 || x >= c.2 || y >= c.3 {
                    return;
                }
                Drawing::Text { x, y, text, color, scale }
            }
            (Drawing::Label { rect, text, color, align, face, size }, Some(c)) => {
                if rect.0 + rect.2 / 2.0 < c.0 || rect.1 < c.1 || rect.0 + rect.2 / 2.0 >= c.2 || rect.1 >= c.3 {
                    return;
                }
                Drawing::Label { rect, text, color, align, face, size }
            }
        };
        if let Some(s) = self.scene.as_deref_mut() {
            s.push(self.order, d);
        }
    }

    fn rect(&mut self, (x, y, w, h): (f32, f32, f32, f32), color: [u8; 4], tint: &ColorTransform) {
        if w > 0.0 && h > 0.0 && color[3] > 0 {
            self.push(Drawing::Rect { x, y, width: w, height: h, color: tint.apply(color) });
        }
    }

    fn text(&mut self, rect: (f32, f32, f32, f32), t: &str, color: [u8; 4], align: &str) {
        if t.is_empty() {
            return;
        }
        let align = match align {
            "center" => 1,
            "right" => 2,
            _ => 0,
        };
        let (face, size) = self.face.clone().unwrap_or((DEFAULT_FACE.0.to_owned(), DEFAULT_FACE.1));
        self.push(Drawing::Label { rect, text: t.to_owned(), color, align, face, size });
    }

    /// The piece of art animation `name`, frame 0, with its origin at `at`, scaled so its box is `size` (when given).
    /// None when the pack has no such art.
    fn art_piece(
        rec: &mut Resources,
        name: &str,
        at: (f32, f32),
        scale: (f32, f32),
        size: Option<(f32, f32)>,
    ) -> Option<Piece> {
        let (sheet, anim) = rec.ui_art(name)?;
        let mut p = rec.piece(sheet, anim, 0)?;
        let (w, h) = rec.art_size(sheet, anim).unwrap_or((1.0, 1.0));
        p.x = at.0;
        p.y = at.1;
        p.scale = match size {
            Some((sw, sh)) if w > 0.0 && h > 0.0 => (sw / w, sh / h),
            _ => scale,
        };
        // the anchor is the symbol origin; a stretched skin keeps its box starting at the origin
        if size.is_some() {
            let z = p.zoom.max(1.0);
            p.x += p.anchor.0 / z * p.scale.0;
            p.y += p.anchor.1 / z * p.scale.1;
        }
        Some(p)
    }

    /// Art animation `name`, frame 0, with its origin at `(x, y)`, scaled so its box is `size` (when given).
    fn art(
        &mut self,
        rec: &mut Resources,
        name: &str,
        at: (f32, f32),
        scale: (f32, f32),
        size: Option<(f32, f32)>,
        tint: &ColorTransform,
    ) -> bool {
        let Some(mut p) = Self::art_piece(rec, name, at, scale, size) else { return false };
        if let Some((base, g)) = self.gauge {
            gauge_piece(&mut p, base, g);
        }
        if p.scale.0 == 0.0 || p.scale.1 == 0.0 {
            return true;
        }
        if *tint != ColorTransform::IDENTITY {
            p.tint = Some(*tint);
        }
        p.key = self.key;
        p.tone = self.tone;
        self.push(Drawing::Piece(p));
        true
    }

    /// A skin stretched to `rect`. A skin drawn in three parts side by side (two caps and a middle, separated by empty
    /// columns in the art) keeps its caps in proportion and stretches only the middle; any other is stretched whole.
    fn skin(&mut self, rec: &mut Resources, name: &str, rect: (f32, f32, f32, f32), tint: &ColorTransform) -> bool {
        use crate::resources::PageSource;
        let Some((sheet, anim)) = rec.ui_art(name) else { return false };
        let Some(whole) = rec.piece(sheet, anim, 0) else { return false };
        let (cx, cy, cw, ch) = whole.crop;
        let parts = rec.page(sheet, whole.page).and_then(|(base, _)| {
            let filled: Vec<bool> =
                (0..cw).map(|i| (0..ch).any(|j| base.point(cx + i, cy + j).is_some_and(|c| c[3] > 8))).collect();
            // runs of filled columns
            let mut runs: Vec<(u32, u32)> = Vec::new();
            for (i, f) in filled.iter().enumerate() {
                match (f, runs.last_mut()) {
                    (true, Some(r)) if r.1 == i as u32 => r.1 += 1,
                    (true, _) => runs.push((i as u32, i as u32 + 1)),
                    _ => {}
                }
            }
            (runs.len() == 3).then(|| [runs[0], runs[1], runs[2]])
        });
        let z = whole.zoom.max(1.0);
        let (x, y, w, h) = rect;
        let Some([left, middle, right]) = parts.filter(|_| ch > 0 && w > 0.0 && h > 0.0) else {
            return self.art(rec, name, (x, y), (1.0, 1.0), Some((w, h)), tint);
        };
        let sy = h / (ch as f32 / z);
        let cap = |r: (u32, u32)| (r.1 - r.0) as f32 / z * sy;
        let (lw, rw) = (cap(left), cap(right));
        if lw + rw >= w {
            return self.art(rec, name, (x, y), (1.0, 1.0), Some((w, h)), tint);
        }
        let mw = (middle.1 - middle.0) as f32 / z;
        for (run, px, sx) in [(left, x, sy), (middle, x + lw, (w - lw - rw) / mw), (right, x + w - rw, sy)] {
            let mut p = whole.clone();
            p.crop = (cx + run.0, cy, run.1 - run.0, ch);
            p.anchor = (0.0, 0.0);
            p.x = px;
            p.y = y;
            p.scale = (sx, sy);
            if *tint != ColorTransform::IDENTITY {
                p.tint = Some(*tint);
            }
            p.key = self.key;
            p.tone = self.tone;
            self.push(Drawing::Piece(p));
        }
        true
    }

    /// Art `name` with the center of its box at `center`, natural size.
    fn art_centered(&mut self, rec: &mut Resources, name: &str, center: (f32, f32), tint: &ColorTransform) -> bool {
        let Some((sheet, anim)) = rec.ui_art(name) else { return false };
        let Some(mut p) = rec.piece(sheet, anim, 0) else { return false };
        let (w, h) = rec.art_size(sheet, anim).unwrap_or((0.0, 0.0));
        let z = p.zoom.max(1.0);
        p.x = center.0 - w / 2.0 + p.anchor.0 / z;
        p.y = center.1 - h / 2.0 + p.anchor.1 / z;
        if *tint != ColorTransform::IDENTITY {
            p.tint = Some(*tint);
        }
        self.push(Drawing::Piece(p));
        true
    }

    /// An item slot: a frame one pixel wide and its inside.
    fn slot(&mut self, (x, y, w, h): (f32, f32, f32, f32), picked: bool, tint: &ColorTransform) {
        self.rect((x, y, w, h), if picked { SLOT_PICKED } else { SLOT_FRAME }, tint);
        self.rect((x + 1.0, y + 1.0, w - 2.0, h - 2.0), SLOT_INSIDE, tint);
    }

    fn pieces(&mut self, ps: &[Piece], (x, y, w, h): (f32, f32, f32, f32)) {
        for p in ps {
            let mut p = p.clone();
            p.x += x + w / 2.0;
            p.y += y + h / 2.0;
            self.push(Drawing::Piece(p));
        }
    }

    fn template(&mut self, rec: &mut Resources, t: &Layout, frame: Frame, path: &str) {
        self.level += 1;
        if self.level > 8 {
            self.level -= 1;
            return;
        }
        let mut comps: Vec<&LayoutComponent> = t.components.iter().collect();
        comps.sort_by_key(|c| c.depth);
        // a mask clips the components above it up to its last depth, and is not drawn itself
        let (outer, outer_shape) = (self.clip, self.shape.clone());
        let mut mask_end: Option<u32> = None;
        for c in comps {
            if mask_end.is_some_and(|end| c.depth > end) {
                mask_end = None;
                self.clip = outer;
                self.shape = outer_shape.clone();
            }
            if let Some(until) = c.mask_until {
                if let Some([x0, y0, x1, y1]) = c.bounds {
                    let (a, b) = (frame.point(x0, y0), frame.point(x1, y1));
                    let rect = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
                    self.clip = Some(intersect(rect, outer));
                    // a mask of art also clips to the shape of that art (a heart, not its box)
                    let f = frame.child(c);
                    self.shape =
                        c.art.as_deref().and_then(|art| Self::art_piece(rec, art, (f.x, f.y), (f.sx, f.sy), None));
                    mask_end = Some(until);
                }
                continue;
            }
            let p = if path.is_empty() { segment(c) } else { format!("{path}/{}", segment(c)) };
            if self.fills.hidden(&p) {
                continue;
            }
            self.component(rec, c, frame, &p);
        }
        self.clip = outer;
        self.shape = outer_shape;
        self.level -= 1;
    }

    fn component(&mut self, rec: &mut Resources, c: &LayoutComponent, parent: Frame, path: &str) {
        let mut f = parent.child(c);
        if let Some((dx, dy)) =
            self.fills.get(path).iter().find_map(|x| if let Fill::Shift(dx, dy) = x { Some((*dx, *dy)) } else { None })
        {
            f.x += dx;
            f.y += dy;
        }
        let (sw, sh) = match c.size {
            Some([w, h]) => ((w as f32) * parent.sx.abs(), (h as f32) * parent.sy.abs()),
            None => ((c.width as f32) * parent.sx.abs(), (c.height as f32) * parent.sy.abs()),
        };
        let mut rect = match (c.size, c.bounds) {
            (Some(_), _) | (None, None) => (f.x, f.y, sw, sh),
            (None, Some([x0, y0, _, _])) => {
                let (bx, by) = parent.point(x0, y0);
                (bx, by, sw, sh)
            }
        };
        // the size the game sets on it by code (a tab of the bar is zero in the template)
        if let Some((w, h)) =
            self.fills.get(path).iter().find_map(|x| if let Fill::Size(w, h) = x { Some((*w, *h)) } else { None })
        {
            rect = (f.x, f.y, w, h);
        }
        // a static piece without a box in the template takes the box of its art
        if let (Some(art), true) = (&c.art, rect.2 <= 0.0 || rect.3 <= 0.0) {
            if let Some((sheet, anim)) = rec.ui_art(art) {
                if let (Some((w, h)), Some(p)) = (rec.art_size(sheet, anim), rec.piece(sheet, anim, 0)) {
                    let z = p.zoom.max(1.0);
                    let (w, h) = (w * f.sx.abs(), h * f.sy.abs());
                    rect = (f.x - p.anchor.0 / z * f.sx.abs(), f.y - p.anchor.1 / z * f.sy.abs(), w, h);
                }
            }
        }
        self.placed.push(Placed { path: path.to_owned(), kind: c.kind.clone(), rect });
        let fills = self.fills;
        self.face = None;
        if let Some(art) = &c.art {
            self.art(rec, art, (f.x, f.y), (f.sx, f.sy), None, &f.tint);
        } else if LIBRARY.contains(&c.kind.as_str()) {
            self.library(rec, c, &f, rect, path);
        } else if let Some(sub) = rec.template(&c.kind) {
            let first = self.placed.len();
            // a composite may name the art drawn behind its parts (the star of the points viewers)
            if let Some(bg) = c.text_param("background") {
                self.art(rec, bg, (f.x, f.y), (f.sx, f.sy), None, &f.tint);
            }
            // a composite whose own path is filled with a gauge (the heart's fill) grows its art from the base of its box:
            // the edge its art starts from (the bottom when the scale is negative, the top otherwise)
            let outer = self.gauge;
            if let Some(g) = fills.get(path).iter().find_map(|x| if let Fill::Gauge(g) = x { Some(*g) } else { None }) {
                let base = if f.sy >= 0.0 { rect.1 } else { rect.1 + rect.3 };
                self.gauge = Some((base, g.clamp(0.0, 1.0)));
            }
            self.template(rec, &sub, f, path);
            self.gauge = outer;
            // a composite takes the box of its parts
            let mut u: Option<(f32, f32, f32, f32)> = None;
            for p in &self.placed[first..] {
                let (x, y, w, h) = p.rect;
                if w <= 0.0 || h <= 0.0 {
                    continue;
                }
                u = Some(match u {
                    None => (x, y, x + w, y + h),
                    Some((a, b, c2, d)) => (a.min(x), b.min(y), c2.max(x + w), d.max(y + h)),
                });
            }
            if let (Some((x0, y0, x1, y1)), true) = (u, rect.2 <= 0.0 || rect.3 <= 0.0) {
                rect = (x0, y0, x1 - x0, y1 - y0);
                self.placed[first - 1].rect = rect;
            }
            if let Some(t) = fills.text(path) {
                self.text(rect, t, DEFAULT_TEXT, "center");
            }
        } else {
            // a bar drawn from its art grows with the gauge the game sets on it, from its origin (the bottom)
            let gauge = fills.get(path).iter().find_map(|x| if let Fill::Gauge(g) = x { Some(*g) } else { None });
            let sy = gauge.map_or(f.sy, |g| f.sy * g.clamp(0.0, 1.0));
            self.art(rec, &c.kind, (f.x, f.y), (f.sx, sy), None, &f.tint);
        }
        for x in fills.get(path) {
            match x {
                Fill::Pieces(ps) => self.pieces(ps, rect),
                Fill::PiecesAtOrigin(ps) => self.pieces(ps, (f.x, f.y, 0.0, 0.0)),
                // text lines in a box that is not a list (the original fills it at run time)
                Fill::Lines { lines, .. } if !matches!(c.kind.as_str(), "List" | "DataGrid" | "ChatArea") => {
                    self.face = Some((DEFAULT_FACE.0.to_owned(), 10));
                    for (i, t) in lines.iter().enumerate() {
                        let y = rect.1 + 4.0 + i as f32 * TEXT_LINE;
                        if y + TEXT_LINE > rect.1 + rect.3 + 0.5 {
                            break;
                        }
                        self.text((rect.0 + 6.0, y, rect.2 - 12.0, TEXT_LINE), t, [60, 48, 30, 255], "left");
                    }
                }
                Fill::ItemRows(rows) => {
                    let id = ColorTransform::IDENTITY;
                    for (i, r) in rows.iter().enumerate() {
                        let y = rect.1 + i as f32 * ITEM_ROW;
                        if y + ITEM_ROW > rect.1 + rect.3 + 0.5 {
                            break;
                        }
                        if r.selected {
                            self.rect((rect.0, y, rect.2, ITEM_ROW), SLOT_PICKED, &id);
                        } else if i % 2 == 1 {
                            self.rect((rect.0, y, rect.2, ITEM_ROW), [0, 0, 0, 18], &id);
                        }
                        self.pieces(&r.pieces, (rect.0 + 2.0, y + 2.0, 16.0, 16.0));
                        self.face = Some((DEFAULT_FACE.0.to_owned(), 10));
                        let ink = [60, 48, 30, 255];
                        self.text((rect.0 + 22.0, y + 3.0, rect.2 - 26.0, 14.0), &r.name, ink, "left");
                        self.text((rect.0 + 22.0, y + 3.0, rect.2 - 26.0, 14.0), &r.right, ink, "right");
                    }
                }
                Fill::Selected => {
                    let (x, y, w, h) = rect;
                    let c = [255, 230, 140, 255];
                    let id = ColorTransform::IDENTITY;
                    self.rect((x - 1.0, y - 1.0, w + 2.0, 2.0), c, &id);
                    self.rect((x - 1.0, y + h - 1.0, w + 2.0, 2.0), c, &id);
                    self.rect((x - 1.0, y - 1.0, 2.0, h + 2.0), c, &id);
                    self.rect((x + w - 1.0, y - 1.0, 2.0, h + 2.0), c, &id);
                }
                _ => {}
            }
        }
    }

    fn style_text(&mut self, rec: &mut Resources, style: Option<&str>) -> ([u8; 4], String) {
        self.face = None;
        let Some(s) = style else { return (DEFAULT_TEXT, "left".into()) };
        let st = rec.styles();
        if st.get(s).is_none() {
            // a style the table lacks: its name says color, alignment, size and weight
            if let Some(n) = named_style(s) {
                self.face = Some((n.face.to_owned(), n.size));
                return (rgba(n.color, 1.0), n.align.to_owned());
            }
        }
        if let Some(x) = st.get(s) {
            let face = x.get("labelfont").or_else(|| x.get("font")).and_then(|p| p.text());
            let size = x.get("labelsize").or_else(|| x.get("size")).and_then(|p| p.number());
            // device fonts (`_sans`, `verdana`...) are not in the pack: the plain face stands for them
            let face = face.filter(|f| f.starts_with("Font")).unwrap_or(DEFAULT_FACE.0);
            self.face = Some((face.to_owned(), size.map_or(DEFAULT_FACE.1, |n| n.round().max(5.0) as u16)));
        }
        let color = st.color(s, "labelcolor").or_else(|| st.color(s, "color")).map_or(DEFAULT_TEXT, |c| rgba(c, 1.0));
        let align = st
            .get(s)
            .and_then(|x| x.get("labelalign").or_else(|| x.get("align")))
            .and_then(|p| p.text())
            .unwrap_or("left")
            .to_owned();
        (color, align)
    }

    fn library(&mut self, rec: &mut Resources, c: &LayoutComponent, f: &Frame, rect: (f32, f32, f32, f32), path: &str) {
        let fills = self.fills;
        let style = c.text_param("styleName");
        match c.kind.as_str() {
            "Button" => {
                let pressed = fills.has(path, &Fill::Pressed)
                    || (c.param("selected") == Some(&retro_data::layout::Param::Flag(true))
                        && !fills.has(path, &Fill::Released));
                let (up, down) = (
                    c.text_param("backgroundUp").unwrap_or(DEFAULT_BUTTON_SKIN.0),
                    c.text_param("backgroundDown").unwrap_or(DEFAULT_BUTTON_SKIN.1),
                );
                let skin = if pressed { down } else { up };
                // the style paints the key-colored points of the skin (white when the style has no color)
                let paint = style.and_then(|s| rec.styles().color(s, if pressed { "bgdowncolor" } else { "bgcolor" }));
                self.key = Some(paint.unwrap_or(0xFF_FF_FF));
                // the tab skins have their background and border drawn, not in the key color: the style paints them
                if skin.starts_with("ButtonTab") {
                    let border = style
                        .and_then(|s| rec.styles().color(s, if pressed { "borderdowncolor" } else { "bordercolor" }));
                    if let (Some(bg), Some(border)) = (paint, border) {
                        self.tone = Some((bg, border));
                    }
                }
                let drawn = self.skin(rec, skin, rect, &f.tint);
                self.key = None;
                self.tone = None;
                if !drawn {
                    let bg = style.and_then(|s| rec.styles().color(s, if pressed { "bgdowncolor" } else { "bgcolor" }));
                    self.rect(rect, rgba(bg.unwrap_or(0x8C_6A_3E), 1.0), &f.tint);
                }
                if let Some(icon) = c.text_param("icon") {
                    let center = (rect.0 + rect.2 / 2.0, rect.1 + rect.3 / 2.0);
                    self.art_centered(rec, icon, center, &f.tint);
                }
                // the label style of the state the button is in
                let state = if pressed { "labeldownstyle" } else { "labelupstyle" };
                let ls = style.and_then(|s| {
                    let x = rec.styles().get(s)?.clone();
                    x.get(state).or_else(|| x.get("labelupstyle")).and_then(|p| p.text()).map(str::to_owned)
                });
                // the template label is the library default; it only shows on a button whose style has a label style
                let default = if ls.is_some() { c.text_param("label").map(str::to_owned) } else { None };
                let label = fills.text(path).map(str::to_owned).or(default);
                if let Some(l) = label {
                    let (color, _) = self.style_text(rec, ls.as_deref());
                    self.text(rect, &l, color, "center");
                }
            }
            "Label" | "TextInput" | "TextArea" | "texto_editavel" => {
                // a width the game sets narrows the box around its centre (see `Fill::Width`)
                let rect = fills.width(path).map_or(rect, |w| narrow(rect, w));
                let (mut color, mut align) = self.style_text(rec, style);
                if style.is_none_or(|s| rec.styles().get(s).is_none()) {
                    // no style: a typing field is dark on its light box; a text field of the template carries its own
                    // format (alignment, color, size, font)
                    if c.kind == "TextInput" {
                        color = INPUT_TEXT;
                    }
                    if c.kind == "texto_editavel" {
                        if let Some(a) = c.text_param("alinhamento") {
                            align = a.to_owned();
                        }
                        if let Some(n) = c.param("cor_texto").and_then(|p| p.number()) {
                            color = rgba(n as u32, 1.0);
                        }
                        let size = c.param("tamanho_texto").and_then(|p| p.number());
                        let face = c.text_param("fonte").filter(|f| f.starts_with("Font")).unwrap_or(BOLD_FACE);
                        self.face = Some((face.to_owned(), size.map_or(DEFAULT_FACE.1, |n| n.round().max(5.0) as u16)));
                    }
                }
                let mut t = fills.text(path).map(str::to_owned).or_else(|| c.text_param("text").map(str::to_owned));
                if fills.has(path, &Fill::Focused) {
                    t = Some(format!("{}_", t.unwrap_or_default()));
                }
                if let Some(t) = t {
                    if c.kind == "TextArea" {
                        // a text area breaks its text into lines that fit its width, from the top
                        use crate::resources::PageSource;
                        let (face, size) = self.face.clone().unwrap_or((DEFAULT_FACE.0.to_owned(), DEFAULT_FACE.1));
                        let atlas = rec.font(&face, size);
                        let line = atlas.map_or(12.0, |a| a.line);
                        let width = |s: &str| atlas.map_or(crate::font::width(s), |a| a.width(s));
                        let mut lines: Vec<String> = Vec::new();
                        for paragraph in t.split(['\n', '\r']) {
                            let mut current = String::new();
                            for word in paragraph.split(' ') {
                                let candidate =
                                    if current.is_empty() { word.to_owned() } else { format!("{current} {word}") };
                                if width(&candidate) > rect.2 - 4.0 && !current.is_empty() {
                                    lines.push(std::mem::replace(&mut current, word.to_owned()));
                                } else {
                                    current = candidate;
                                }
                            }
                            lines.push(current);
                        }
                        for (i, l) in lines.iter().enumerate() {
                            let y = rect.1 + i as f32 * line;
                            if y + line > rect.1 + rect.3 + 1.0 {
                                break;
                            }
                            self.text((rect.0, y, rect.2, line), l, color, &align);
                        }
                    } else {
                        self.text(rect, &t, color, &align);
                    }
                }
            }
            "List" | "DataGrid" | "ChatArea" => {
                // the list is a box stretched by its placement; its rows keep their own size
                let row = c.param("rowHeight").and_then(|p| p.number()).map_or(20.0, |n| n as f32);
                for x in fills.get(path) {
                    if let (Fill::Rows(rows), Some(renderer)) = (x, c.text_param("cellRenderer")) {
                        // each row is the row template drawn at its place, with its own fills, inside the list box
                        if let Some(sub) = rec.template(renderer) {
                            let (outer_fills, outer_clip) = (self.fills, self.clip);
                            self.clip = Some(intersect((rect.0, rect.1, rect.0 + rect.2, rect.1 + rect.3), outer_clip));
                            for (i, row_fills) in rows.iter().enumerate() {
                                let y = rect.1 + i as f32 * row;
                                if y >= rect.1 + rect.3 {
                                    break;
                                }
                                self.fills = row_fills;
                                let frame = Frame { x: rect.0, y, sx: 1.0, sy: 1.0, tint: f.tint };
                                self.template(rec, &sub, frame, "");
                            }
                            self.fills = outer_fills;
                            self.clip = outer_clip;
                        }
                    }
                    if let Fill::Lines { lines, selected } = x {
                        let sel = style.and_then(|s| rec.styles().color(s, "cellselectedcolor")).unwrap_or(0xE6_C8_8C);
                        // a chat line wider than the box breaks into rows that fit it; each row keeps its line's index
                        let rows: Vec<(usize, String)> = if c.kind == "ChatArea" {
                            use crate::resources::PageSource;
                            let (face, size) = self.face.clone().unwrap_or((DEFAULT_FACE.0.to_owned(), DEFAULT_FACE.1));
                            let atlas = rec.font(&face, size);
                            let width = |s: &str| atlas.map_or(crate::font::width(s), |a| a.width(s));
                            lines
                                .iter()
                                .enumerate()
                                .flat_map(|(i, l)| break_line(l, rect.2, &width).into_iter().map(move |p| (i, p)))
                                .collect()
                        } else {
                            lines.iter().enumerate().map(|(i, l)| (i, l.clone())).collect()
                        };
                        // a chat area keeps the newest rows in view: the oldest that do not fit scroll out
                        let fit = ((rect.3 + 0.5) / row.max(1.0)).floor() as usize;
                        let skip = if c.kind == "ChatArea" { rows.len().saturating_sub(fit) } else { 0 };
                        for (i, (n, l)) in rows.iter().enumerate().skip(skip) {
                            let y = rect.1 + (i - skip) as f32 * row;
                            if y + row > rect.1 + rect.3 + 0.5 {
                                break;
                            }
                            if *selected == Some(*n) {
                                self.rect((rect.0, y, rect.2, row), rgba(sel, 0.6), &f.tint);
                            }
                            self.text((rect.0, y, rect.2, row), l, DEFAULT_TEXT, "left");
                        }
                    }
                }
            }
            "Container" if c.param("backgroundRenderer").is_some() => {
                // an item slot whose background the original draws by code (its template is a handful of one-pixel
                // parts): a frame and its inside. A background that is a drawn piece is left to its own art.
                // a background made only of plain rectangles is coloured by code too (the slots of the spell bar)
                let by_code = c.text_param("backgroundRenderer").and_then(|n| rec.template(n)).is_some_and(|t| {
                    !t.components.is_empty()
                        && t.components.iter().all(|x| (x.width <= 2.0 && x.height <= 2.0) || x.kind == "Rectangle")
                });
                if by_code {
                    self.slot(rect, false, &f.tint);
                }
            }
            "ContainerGrid" => {
                let columns = grid_columns(rect.2, rect.3);
                let side = rect.2 / columns as f32;
                // a grid a hair lower than its cells still has that row
                let rows = (rect.3 / side.max(1.0)).round().max(1.0) as usize;
                let visible = rows * columns as usize;
                let none = Vec::new();
                let cells = fills.get(path).iter().find_map(|x| if let Fill::Cells(v) = x { Some(v) } else { None });
                let cells = cells.unwrap_or(&none);
                for i in 0..visible {
                    let cell = (
                        rect.0 + (i as u32 % columns) as f32 * side,
                        rect.1 + (i as u32 / columns) as f32 * side,
                        side,
                        side,
                    );
                    let inside = (cell.0 + 1.0, cell.1 + 1.0, side - 2.0, side - 2.0);
                    let item = cells.get(i);
                    self.slot(inside, item.is_some_and(|c| c.selected), &f.tint);
                    if let Some(item) = item {
                        self.pieces(&item.pieces, inside);
                        if !item.label.is_empty() {
                            self.face = Some((DEFAULT_FACE.0.to_owned(), 9));
                            let line = (inside.0, inside.1 + inside.3 - 12.0, inside.2 - 1.0, 12.0);
                            self.text(line, &item.label, DEFAULT_TEXT, "right");
                        }
                    }
                }
            }
            "BackgroundHidder" => {
                let st = style.and_then(|s| rec.styles().get(s).cloned());
                let color = st.as_ref().and_then(|x| x.get("backgroundcolor")).and_then(|p| p.number()).unwrap_or(0.0);
                let alpha = st.as_ref().and_then(|x| x.get("backgroundalpha")).and_then(|p| p.number()).unwrap_or(50.0);
                self.rect(rect, rgba(color.max(0.0) as u32, alpha as f32 / 100.0), &f.tint);
            }
            "Window" | "StylizedRectangle" => {
                let st = style.and_then(|s| rec.styles().get(s).cloned()).unwrap_or_default();
                let num = |k: &str| st.get(k).and_then(|p| p.number());
                let bg = num("backgroundcolor").or_else(|| num("bgcolor")).unwrap_or(f64::from(0xD5_CF_AAu32));
                if let Some(b) = num("bordercolor") {
                    let w = num("borderwidth").unwrap_or(1.0) as f32;
                    self.rect(rect, rgba(b as u32, 1.0), &f.tint);
                    self.rect(
                        (rect.0 + w, rect.1 + w, rect.2 - 2.0 * w, rect.3 - 2.0 * w),
                        rgba(bg as u32, 1.0),
                        &f.tint,
                    );
                } else {
                    self.rect(rect, rgba(bg.max(0.0) as u32, 1.0), &f.tint);
                }
                if let (Some(h), Some(tc)) = (num("titleheight"), num("titlecolor")) {
                    self.rect((rect.0, rect.1, rect.2, h as f32), rgba(tc as u32, 1.0), &f.tint);
                    if let Some(t) = fills.text(path) {
                        self.text((rect.0 + 6.0, rect.1, rect.2, h as f32), t, DEFAULT_TEXT, "left");
                    }
                }
            }
            "ProgressBar" => {
                let g = fills.get(path).iter().find_map(|x| if let Fill::Gauge(g) = x { Some(*g) } else { None });
                if let Some(g) = g {
                    self.rect(rect, [40, 30, 20, 255], &f.tint);
                    self.rect((rect.0, rect.1, rect.2 * g.clamp(0.0, 1.0), rect.3), [230, 120, 20, 255], &f.tint);
                }
            }
            // the slider of the game: one bar per value, growing from left to right, the bars up to the value in
            // its "on" colour (`oncolor` of the style) and the others in its "off" colour
            "VolumeSlider" => {
                let g = fills.get(path).iter().find_map(|x| if let Fill::Gauge(g) = x { Some(*g) } else { None });
                if let Some(g) = g {
                    let num = |k: &str| match c.param(k) {
                        Some(retro_data::layout::Param::Number(n)) => Some(*n),
                        _ => None,
                    };
                    let count = match (num("min"), num("max")) {
                        (Some(a), Some(b)) if b > a => (b - a) as usize + 1,
                        _ => SLIDER_MARKERS,
                    };
                    let on = style.and_then(|s| rec.styles().color(s, "oncolor")).unwrap_or(0xFF_99_00);
                    let off = style.and_then(|s| rec.styles().color(s, "offcolor")).unwrap_or(0xB4_AC_8D);
                    let lit = (g.clamp(0.0, 1.0) * (count - 1) as f32).round() as usize;
                    let step = rect.2 / count as f32;
                    for i in 0..count {
                        let bar = rect.3 * (0.3 + 0.7 * i as f32 / (count - 1).max(1) as f32);
                        let color = rgba(if i <= lit { on } else { off }, 1.0);
                        let at = (rect.0 + i as f32 * step, rect.1 + rect.3 - bar, (step - 1.0).max(1.0), bar);
                        self.rect(at, color, &f.tint);
                    }
                }
            }
            // the colour square of the game: hues from left to right, paler downwards, and a strip of darkness at the
            // right (the colour chosen, `Fill::Gauge` carrying none: a grey ramp)
            "ColorPicker" => {
                let cell = COLOR_CELL;
                let (main_w, strip_x) = color_picker_parts(rect.2);
                let mut v = 0.0;
                while v < rect.3 {
                    let mut u = 0.0;
                    while u < main_w {
                        let rgb = color_picker_hue(u / main_w, v / rect.3);
                        self.rect((rect.0 + u, rect.1 + v, cell, cell), rgba(rgb, 1.0), &f.tint);
                        u += cell;
                    }
                    let grey = (255.0 * (1.0 - v / rect.3)).round() as u32;
                    let rgb = (grey << 16) | (grey << 8) | grey;
                    self.rect((rect.0 + strip_x, rect.1 + v, COLOR_STRIP.0, cell), rgba(rgb, 1.0), &f.tint);
                    v += cell;
                }
            }
            "CircleChrono" => {
                if let Some(bg) = c.text_param("background") {
                    self.art(rec, bg, (rect.0, rect.1), (1.0, 1.0), Some((rect.2, rect.3)), &f.tint);
                }
            }
            _ => {
                if let Some(t) = fills.text(path) {
                    self.text(rect, t, DEFAULT_TEXT, "center");
                }
            }
        }
    }
}

/// Breaks one chat line into pieces no wider than `max` pixels (`width` measures a text): whole words first, and a
/// word wider than a row is cut by letters. An empty line stays one empty piece.
fn break_line(text: &str, max: f32, width: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let candidate = if current.is_empty() { word.to_owned() } else { format!("{current} {word}") };
        if width(&candidate) <= max {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
        for ch in word.chars() {
            current.push(ch);
            if current.chars().count() > 1 && width(&current) > max {
                let last = current.pop().unwrap_or(ch);
                out.push(std::mem::replace(&mut current, last.to_string()));
            }
        }
    }
    out.push(current);
    out
}

/// Draws template `name` at `origin` into the scene (UI layer, at `depth`). Returns the placed components (for
/// clicks), or `None` when the pack has no such template.
pub fn draw(
    scene: &mut Scene,
    rec: &mut Resources,
    name: &str,
    origin: (f32, f32),
    fills: &Fills,
    depth: i64,
) -> Option<Vec<Placed>> {
    let t = rec.template(name)?;
    let mut pass = Pass {
        scene: Some(scene),
        order: DrawOrder { layer: layer::UI, depth },
        fills,
        placed: Vec::new(),
        level: 0,
        clip: None,
        shape: None,
        key: None,
        tone: None,
        face: None,
        gauge: None,
    };
    let frame = Frame { x: origin.0, y: origin.1, sx: 1.0, sy: 1.0, tint: ColorTransform::IDENTITY };
    pass.template(rec, &t, frame, "");
    Some(pass.placed)
}

/// The placed components of template `name` without drawing (same boxes as [`draw`]).
pub fn measure(rec: &mut Resources, name: &str, origin: (f32, f32), fills: &Fills) -> Option<Vec<Placed>> {
    let t = rec.template(name)?;
    let mut pass = Pass {
        scene: None,
        order: DrawOrder { layer: layer::UI, depth: 0 },
        fills,
        placed: Vec::new(),
        level: 0,
        clip: None,
        shape: None,
        key: None,
        tone: None,
        face: None,
        gauge: None,
    };
    let frame = Frame { x: origin.0, y: origin.1, sx: 1.0, sy: 1.0, tint: ColorTransform::IDENTITY };
    pass.template(rec, &t, frame, "");
    Some(pass.placed)
}

/// Path selector of the role tables: segments joined by `/`; each segment is an instance name (`_btnOK`) or the n-th
/// component of a kind in that template, in depth order (`TextInput#1`). Nested segments look inside the template of
/// the parent component's kind (`_hHeart/texto_editavel#0`). `None` when something is missing.
pub fn resolve(rec: &mut Resources, template: &str, selector: &str) -> Option<String> {
    let mut t = rec.template(template)?;
    let mut out: Vec<String> = Vec::new();
    let parts: Vec<&str> = selector.split('/').collect();
    for (i, part) in parts.iter().enumerate() {
        let c = if let Some((kind, n)) = part.split_once('#') {
            let n: usize = n.parse().ok()?;
            let mut v: Vec<&LayoutComponent> = t.components.iter().filter(|c| c.kind == kind).collect();
            v.sort_by_key(|c| c.depth);
            v.get(n).map(|c| (*c).clone())?
        } else {
            t.components.iter().find(|c| segment(c) == *part)?.clone()
        };
        out.push(segment(&c));
        if i + 1 < parts.len() {
            t = rec.template(&c.kind)?;
        }
    }
    Some(out.join("/"))
}

/// The box `rect` narrowed to `width` around its centre (kept as it is when `width` is not smaller than its width).
pub fn narrow(rect: (f32, f32, f32, f32), width: f32) -> (f32, f32, f32, f32) {
    if width > 0.0 && width < rect.2 {
        (rect.0 + (rect.2 - width) / 2.0, rect.1, width, rect.3)
    } else {
        rect
    }
}

/// Width of the widest art (`clipe`) of a pack template: the room its figure gives to a number drawn on it.
pub fn art_width(rec: &mut Resources, template: &str) -> Option<f32> {
    let t = rec.template(template)?;
    t.components
        .iter()
        .filter(|c| c.kind == "clipe")
        .filter_map(|c| c.bounds.map(|b| (b[2] - b[0]) as f32))
        .reduce(f32::max)
}

/// The topmost placed component under the point whose path is one of `paths` (or starts with it + `/`).
pub fn hit<'a>(placed: &[Placed], paths: &'a [String], x: f32, y: f32) -> Option<&'a str> {
    placed
        .iter()
        .rev()
        .filter(|p| p.contains(x, y))
        .find_map(|p| paths.iter().find(|q| p.path == **q || p.path.starts_with(&format!("{q}/"))).map(String::as_str))
}
