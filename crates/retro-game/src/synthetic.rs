//! Synthetic data pack: art, sound, maps, lang and layouts **made up here**, in the format of the real pack
//! (`ESPECIFICACOES/06-pacote-de-dados.md`). Used by the tests (expected images checked through invariants), by the
//! fake server and by the window demo without the author's pack.
//!
//! Nothing here comes from the original game: the avatar is made of blocks, so is the mount, the ground is a plain
//! diamond, the trees are a trunk and a ball, the sounds are generated tones.

use retro_data::destination::PlainMap;
use retro_data::map::{Cell, CellFields, CellLayers};
use retro_data::png::{self, Image};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// Key color of each color slot in the mask (as the real converter writes it).
pub const KEYS: [(u8, [u8; 3]); 5] =
    [(1, [255, 0, 0]), (2, [0, 255, 0]), (3, [0, 0, 255]), (4, [255, 255, 0]), (5, [0, 255, 255])];

/// Directions the sheets carry (the other three come from flipping).
pub const SHEET_DIRECTIONS: [&str; 5] = ["S", "R", "L", "F", "B"];

/// Numbers of the synthetic maps, in a row from west to east.
pub const MAPS: [u32; 3] = [1001, 1002, 1003];
pub const MAPS_DATE: &str = "sintetico";
/// Sprite of the block avatar (breed 1, both genders) and of the mount; accessories.
pub const AVATAR_SPRITE: u32 = 10;
pub const NPC_SPRITE: u32 = 11;
pub const MONSTER_SPRITE: u32 = 12;
pub const MOUNT_SPRITE: u32 = 20;
pub const RIDER: u32 = 10;
pub const HAT_GFX: u32 = 1;
pub const SWORD_GFX: u32 = 2;
/// Synthetic items: hat and sword (item number → accessory graphic in the items lang).
pub const HAT_ITEM: u32 = 100;
pub const SWORD_ITEM: u32 = 101;

// ---------------------------------------------------------------- simple drawing

/// Image with minimal brushes (rectangle, diamond, circle), to build frames.
#[derive(Debug, Clone)]
pub struct Screen {
    pub base: Image,
    pub mask: Image,
}

impl Screen {
    pub fn new(l: u32, a: u32) -> Self {
        Screen { base: Image::new(l, a), mask: Image::new(l, a) }
    }
    fn point(&mut self, x: i32, y: i32, color: [u8; 4], slot: Option<u8>) {
        if x < 0 || y < 0 {
            return;
        }
        self.base.paint(x as u32, y as u32, color);
        let m = slot.and_then(|c| KEYS.iter().find(|k| k.0 == c)).map_or([0; 4], |k| [k.1[0], k.1[1], k.1[2], 255]);
        self.mask.paint(x as u32, y as u32, m);
    }
    pub fn rect(&mut self, x: i32, y: i32, l: i32, a: i32, color: [u8; 4], slot: Option<u8>) {
        for j in y..y + a {
            for i in x..x + l {
                self.point(i, j, color, slot);
            }
        }
    }
    /// Filled diamond centered at (cx, cy) with half sizes (rx, ry), with a darker border.
    pub fn diamond(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: [u8; 4], edge: [u8; 4]) {
        for j in (cy - ry).floor() as i32..=(cy + ry).ceil() as i32 {
            for i in (cx - rx).floor() as i32..=(cx + rx).ceil() as i32 {
                let d = ((i as f32 + 0.5 - cx) / rx).abs() + ((j as f32 + 0.5 - cy) / ry).abs();
                if d <= 1.0 {
                    self.point(i, j, if d > 0.9 { edge } else { color }, None);
                }
            }
        }
    }
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: [u8; 4], slot: Option<u8>) {
        for j in (cy - r) as i32..=(cy + r) as i32 {
            for i in (cx - r) as i32..=(cx + r) as i32 {
                if (i as f32 + 0.5 - cx).powi(2) + (j as f32 + 0.5 - cy).powi(2) <= r * r {
                    self.point(i, j, color, slot);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- sheet building

/// An animation being built: extra metadata (events, attachments, layer...) and the frames.
pub struct AnimationBuilder {
    pub name: String,
    pub anchor: (f64, f64),
    pub frames: Vec<Screen>,
    pub extra: serde_json::Map<String, Value>,
}

impl AnimationBuilder {
    pub fn new(name: impl Into<String>, anchor: (f64, f64), frames: Vec<Screen>) -> Self {
        AnimationBuilder { name: name.into(), anchor, frames, extra: serde_json::Map::new() }
    }
    pub fn with(mut self, field: &str, v: Value) -> Self {
        self.extra.insert(field.into(), v);
        self
    }
}

/// Writes a `folha-2` sheet into the folder: frames on shelves on a single page, mask when `painted`.
pub fn write_sheet(
    folder: &Path,
    origin: &str,
    frames_per_second: f64,
    painted: bool,
    animations: &[AnimationBuilder],
) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let page_width = 1024u32;
    let (mut x, mut y, mut high) = (0u32, 0u32, 0u32);
    let mut places: Vec<Vec<(u32, u32)>> = Vec::new();
    for a in animations {
        let (l, h) = (a.frames[0].base.width, a.frames[0].base.height);
        let mut v = Vec::new();
        for _ in &a.frames {
            if x + l > page_width {
                x = 0;
                y += high;
                high = 0;
            }
            v.push((x, y));
            x += l;
            high = high.max(h);
        }
        places.push(v);
    }
    let page_height = (y + high).max(1);
    let mut base = Image::new(page_width, page_height);
    let mut mask = Image::new(page_width, page_height);
    let mut list = Vec::new();
    for (a, l) in animations.iter().zip(&places) {
        for (q, &(qx, qy)) in a.frames.iter().zip(l) {
            for j in 0..q.base.height {
                for i in 0..q.base.width {
                    base.paint(qx + i, qy + j, q.base.point(i, j).unwrap_or([0; 4]));
                    mask.paint(qx + i, qy + j, q.mask.point(i, j).unwrap_or([0; 4]));
                }
            }
        }
        let (action, direction) = action_and_direction(&a.name);
        let mut m = serde_json::Map::new();
        m.insert("nome".into(), json!(a.name));
        m.insert("acao".into(), json!(action));
        m.insert("direcao".into(), json!(direction));
        m.insert("largura".into(), json!(a.frames[0].base.width));
        m.insert("altura".into(), json!(a.frames[0].base.height));
        m.insert("ancora".into(), json!([a.anchor.0, a.anchor.1]));
        m.insert("ancora_conferida".into(), json!(true));
        m.insert("quadros".into(), Value::Array(l.iter().map(|(x, y)| json!([0, x, y])).collect()));
        for (k, v) in &a.extra {
            m.insert(k.clone(), v.clone());
        }
        list.push(Value::Object(m));
    }
    std::fs::write(folder.join("base_0.png"), png::write(&base))?;
    if painted {
        std::fs::write(folder.join("mascara_0.png"), png::write(&mask))?;
    }
    let keys: serde_json::Map<String, Value> = KEYS.iter().map(|(k, c)| (k.to_string(), json!(c))).collect();
    let sheet = json!({
        "formato": "folha-2",
        "origem": origin,
        "zoom": 1,
        "quadros_por_segundo": frames_per_second,
        "casas_de_cor": if painted { json!({"1": 1, "2": 1, "3": 1}) } else { json!({}) },
        "chaves_da_mascara": keys,
        "paginas": [{"base": "base_0.png", "mascara": if painted { json!("mascara_0.png") } else { Value::Null },
                     "largura": page_width, "altura": page_height}],
        "animacoes": list,
        "sem_desenho": [],
        "quadros_repetidos": 0,
    });
    std::fs::write(folder.join("folha.json"), serde_json::to_string_pretty(&sheet).unwrap_or_default())
}

/// `walkR` → (`walk`, `R`); `staticS_Front` → (`static`, `S`).
pub fn action_and_direction(name: &str) -> (String, String) {
    let base = name.split('_').next().unwrap_or(name);
    match base.char_indices().last() {
        Some((i, c)) if "SRLFB".contains(c) && i > 0 => (base[..i].to_owned(), c.to_string()),
        _ => (base.to_owned(), String::new()),
    }
}

// ---------------------------------------------------------------- sprites

const BLACK: [u8; 4] = [20, 20, 24, 255];
const LIGHT_GRAY: [u8; 4] = [200, 200, 200, 255];
const MID_GRAY: [u8; 4] = [150, 150, 150, 255];

/// Block avatar (original): legs (slot 3), torso (slot 1), head (slot 2), eyes according to the direction.
/// Frame 40 × 72, anchor at the feet (20, 66). `walking` moves the legs over 4 frames.
pub fn avatar_frame(direction: &str, frame: usize, walking: bool, sitting: bool) -> Screen {
    let mut t = Screen::new(40, 72);
    let step = if walking { [0, 3, 0, -3][frame % 4] } else { 0 };
    let rise = if walking && frame % 2 == 1 { -1 } else { 0 };
    if !sitting {
        t.rect(13 + step.min(0), 46 + rise, 6, 20, MID_GRAY, Some(3));
        t.rect(21 - step.min(0) + step.max(0), 46 + rise, 6, 20, MID_GRAY, Some(3));
    } else {
        t.rect(12, 50, 16, 6, MID_GRAY, Some(3));
    }
    t.rect(11, 24 + rise, 18, 23, LIGHT_GRAY, Some(1));
    t.rect(12, 6 + rise, 16, 17, LIGHT_GRAY, Some(2));
    // eyes: they show where it is looking
    let eyes: &[i32] = match direction {
        "S" => &[15, 22],
        "F" => &[18, 24],
        "R" => &[24],
        "L" => &[13],
        _ => &[],
    };
    for &ox in eyes {
        t.rect(ox, 11 + rise, 3, 3, BLACK, None);
    }
    // feet outline
    t.rect(12, 66, 16, 2, BLACK, None);
    t
}

fn step_event() -> Value {
    json!([{"quadro": 1, "tipo": "som", "nome": "passo", "som": "efeito_sonoro/1"},
           {"quadro": 3, "tipo": "som", "nome": "passo", "som": "efeito_sonoro/1"}])
}

/// Avatar attachments: slot 2 (hat) on top of the head, slot 1 (weapon) in the hand.
fn avatar_attachments(frames: usize, walking: bool) -> Value {
    let hat: Vec<Value> =
        (0..frames).map(|q| json!([20.0, if walking && q % 2 == 1 { 5.0 } else { 6.0 }, 1.0, 0.0, 0.0, 1.0])).collect();
    let weapon: Vec<Value> = (0..frames).map(|_| json!([30.0, 40.0, 1.0, 0.0, 0.0, 1.0])).collect();
    json!({"2": hat, "1": weapon})
}

fn avatar_animations(sitting: bool) -> Vec<AnimationBuilder> {
    let mut v = Vec::new();
    for d in SHEET_DIRECTIONS {
        let stopped =
            AnimationBuilder::new(format!("static{d}"), (20.0, 66.0), vec![avatar_frame(d, 0, false, sitting)])
                .with("encaixes", avatar_attachments(1, false));
        v.push(stopped);
        let q: Vec<Screen> = (0..4).map(|i| avatar_frame(d, i, true, sitting)).collect();
        let walking = AnimationBuilder::new(format!("walk{d}"), (20.0, 66.0), q)
            .with("eventos", step_event())
            .with("encaixes", avatar_attachments(4, true));
        v.push(walking);
        let q: Vec<Screen> = (0..4).map(|i| avatar_frame(d, i, true, sitting)).collect();
        v.push(AnimationBuilder::new(format!("run{d}"), (20.0, 66.0), q).with("eventos", step_event()));
    }
    v
}

/// Block mount: body (slot 1), mane (slot 2), legs (slot 3); back layer (body and hind legs) and front layer (head
/// and front legs). Frame 64 × 48, anchor (32, 44).
fn mount_frame(direction: &str, frame: usize, front: bool) -> Screen {
    let mut t = Screen::new(64, 48);
    let step = [0, 3, 0, -3][frame % 4];
    let to_left = direction == "L";
    let head_x = if to_left { 4 } else { 46 };
    if front {
        t.rect(head_x, 8, 14, 12, LIGHT_GRAY, Some(1));
        t.rect(head_x + 2, 4, 10, 4, MID_GRAY, Some(2));
        t.rect(if to_left { 14 } else { 42 } + step, 30, 5, 14, MID_GRAY, Some(3));
        t.rect(head_x + if to_left { 1 } else { 10 }, 11, 2, 2, BLACK, None);
    } else {
        t.rect(12, 18, 40, 14, LIGHT_GRAY, Some(1));
        t.rect(if to_left { 42 } else { 16 } - step, 30, 5, 14, MID_GRAY, Some(3));
    }
    t
}

fn mount_animations() -> Vec<AnimationBuilder> {
    let mut v = Vec::new();
    for d in SHEET_DIRECTIONS {
        for (action, n) in [("static", 1usize), ("walk", 4), ("run", 4)] {
            for (layer, front) in [("Back", false), ("Front", true)] {
                let q: Vec<Screen> = (0..n).map(|i| mount_frame(d, i, front)).collect();
                let mut a = AnimationBuilder::new(format!("{action}{d}_{layer}"), (32.0, 44.0), q)
                    .with("camada", json!(if front { "frente" } else { "tras" }));
                if !front {
                    // the mount says where the rider sits (slot 0, no direction): on its back
                    let saddle: Vec<Value> = (0..n).map(|_| json!([32.0, 20.0, 1.0, 0.0, 0.0, 1.0])).collect();
                    a = a.with("encaixes", json!({ "0": saddle }));
                }
                v.push(a);
            }
        }
    }
    v
}

fn monster_frame(frame: usize) -> Screen {
    let mut t = Screen::new(36, 36);
    let r = if frame % 2 == 0 { 14.0 } else { 13.0 };
    t.circle(18.0, 32.0 - r, r, [120, 40, 160, 255], None);
    t.rect(12, 12, 4, 4, [250, 250, 250, 255], None);
    t.rect(21, 12, 4, 4, [250, 250, 250, 255], None);
    t
}

fn accessory_frame(gfx: u32) -> Screen {
    if gfx == HAT_GFX {
        let mut t = Screen::new(20, 12);
        t.rect(0, 9, 20, 3, [160, 30, 30, 255], None);
        t.rect(5, 0, 10, 9, [190, 40, 40, 255], None);
        t
    } else {
        let mut t = Screen::new(6, 28);
        t.rect(2, 0, 2, 22, [210, 210, 230, 255], None);
        t.rect(0, 20, 6, 3, [120, 80, 30, 255], None);
        t.rect(2, 23, 2, 5, [120, 80, 30, 255], None);
        t
    }
}

// ---------------------------------------------------------------- map graphics

fn tile(color: [u8; 4], edge: [u8; 4], offset: f32) -> Screen {
    let mut t = Screen::new(54, 28 + 8);
    t.diamond(27.0, 14.0 + offset, 26.5, 13.5, color, edge);
    t
}

fn tree() -> Screen {
    let mut t = Screen::new(44, 70);
    t.rect(18, 34, 8, 30, [110, 70, 30, 255], None);
    t.circle(22.0, 22.0, 20.0, [40, 130, 50, 255], None);
    t.circle(16.0, 16.0, 6.0, [70, 160, 80, 255], None);
    t
}

fn stone() -> Screen {
    let mut t = Screen::new(30, 20);
    t.circle(15.0, 12.0, 9.0, [130, 130, 140, 255], None);
    t.rect(6, 12, 18, 6, [110, 110, 120, 255], None);
    t
}

fn flower(frame: usize) -> Screen {
    let mut t = Screen::new(16, 20);
    t.rect(7, 8, 2, 12, [40, 120, 40, 255], None);
    let colors = [[230, 80, 80, 255], [230, 200, 60, 255], [200, 90, 220, 255], [250, 250, 250, 255]];
    t.circle(8.0, 6.0, 5.0, colors[frame % 4], None);
    t
}

fn background() -> Screen {
    let (l, a) = (742u32, 432u32);
    let mut t = Screen::new(l, a);
    for j in 0..a {
        let k = (j * 60 / a) as u8;
        for i in 0..l {
            t.base.paint(i, j, [60 + k, 90 + k, 60 + k / 2, 255]);
        }
    }
    t
}

// ---------------------------------------------------------------- maps

/// A synthetic map with exits: exit cell → (destination map, arrival cell).
#[derive(Debug, Clone)]
pub struct SyntheticMap {
    pub plain: PlainMap,
    pub exits: BTreeMap<i32, (u32, i32)>,
    /// Cell where one arrives when entering the map for the first time.
    pub input: i32,
}

fn row_and_column(i: usize, w: usize) -> (usize, usize) {
    let pair = 2 * w - 1;
    let (b, r) = (i / pair, i % pair);
    if r < w {
        (2 * b, r)
    } else {
        (2 * b + 1, r - w)
    }
}

/// The three maps (15 × 17), linked by the east and west edges. Each one has obstacles (trees and stones that are not
/// walkable), animated flowers that are walkable, a ramp (slope) and two kinds of ground.
pub fn maps() -> Vec<SyntheticMap> {
    let (w, h) = (15usize, 17usize);
    let n = w * h + (w - 1) * (h - 1);
    let mut out = Vec::new();
    for (k, &id) in MAPS.iter().enumerate() {
        let mut cells = Vec::with_capacity(n);
        let mut bench = false;
        for i in 0..n {
            let (line, column) = row_and_column(i, w);
            let edge = line == 0 || line == 2 * h - 2 || (line % 2 == 0 && (column == 0 || column == w - 1));
            let seed = (i * 7 + k * 13) % 23;
            let mut c = CellFields {
                active: true,
                line_of_sight: true,
                movement: if edge { 0 } else { 4 },
                height: 7,
                slope: 1,
                ground: if (line / 4 + column / 3 + k) % 3 == 0 { 2 } else { 1 },
                ..Default::default()
            };
            if !edge && seed == 3 && line > 4 && column > 1 && column < w - 2 {
                c.object2 = 10; // tree
                c.movement = 0;
                c.line_of_sight = false;
            } else if !edge && seed == 11 {
                // the first stone of the upper half is a workbench: same look, on the interactive layer
                if !bench && line > 4 && line < 14 && column > 1 && column < w - 2 {
                    c.object2 = 13;
                    bench = true;
                } else {
                    c.object1 = 11; // stone
                }
                c.movement = 0;
            } else if !edge && seed == 17 {
                c.object1 = 12; // flower
            }
            if !edge && line == 16 && column == 7 {
                c.slope = 3;
                c.ground = 3;
            }
            let mut cell = Cell::build(&c);
            if c.ground == 1 && column % 2 == 1 {
                cell = cell.with_layers(&CellLayers { ground_flipped: true, ..Default::default() });
            }
            cells.push(cell);
        }
        // exits: the westernmost and easternmost walkable column on the middle row
        let middle = 16usize;
        let cell = |l: usize, c: usize| -> i32 { ((l / 2) * (2 * w - 1) + if l % 2 == 0 { c } else { w + c }) as i32 };
        let west = cell(middle + 1, 0);
        let east = cell(middle + 1, w - 2);
        let mut exits = BTreeMap::new();
        for c in [west, east] {
            let mut fields = cells[c as usize].fields();
            fields.movement = 4;
            fields.object1 = 0;
            fields.object2 = 0;
            cells[c as usize] = Cell::build(&fields);
        }
        if k > 0 {
            exits.insert(west, (MAPS[k - 1], cell(middle + 1, w - 3)));
        }
        if k + 1 < MAPS.len() {
            exits.insert(east, (MAPS[k + 1], cell(middle + 1, 1)));
        }
        let input = cell(middle, 7);
        let mut e = cells[input as usize].fields();
        e.movement = 4;
        e.object1 = 0;
        e.object2 = 0;
        cells[input as usize] = Cell::build(&e);
        let mut fields = BTreeMap::new();
        fields.insert("backgroundNum".into(), "71".into());
        fields.insert("ambianceId".into(), if k == 2 { "0".into() } else { "1".into() });
        fields.insert(
            "musicId".into(),
            match k {
                0 => "1".into(),
                1 => "2".into(),
                _ => "0".into(),
            },
        );
        fields.insert("bOutdoor".into(), "true".into());
        fields.insert("capabilities".into(), "0".into());
        out.push(SyntheticMap {
            plain: PlainMap { id, width: w as u32, height: h as u32, fields, cells },
            exits,
            input,
        });
    }
    out
}

// ---------------------------------------------------------------- sound

/// 16-bit mono WAV with a sequence of tones (frequency in Hz, duration in ms).
pub fn wav(tones: &[(f32, u32)], volume: f32) -> Vec<u8> {
    let rate = 22050u32;
    let mut samples: Vec<i16> = Vec::new();
    for &(f, ms) in tones {
        let n = rate * ms / 1000;
        for i in 0..n {
            let t = i as f32 / rate as f32;
            let envelope = (1.0 - i as f32 / n as f32).min(1.0) * (i as f32 / 200.0).min(1.0);
            let v = if f > 0.0 { (t * f * std::f32::consts::TAU).sin() * envelope * volume } else { 0.0 };
            samples.push((v * 32767.0) as i16);
        }
    }
    let data = samples.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for a in samples {
        b.extend_from_slice(&a.to_le_bytes());
    }
    b
}

// ---------------------------------------------------------------- whole pack

fn lang(folder: &Path, name: &str, variables: Value) -> std::io::Result<()> {
    let v = json!({"formato": "idioma-1", "variaveis": variables});
    std::fs::write(folder.join(format!("{name}_pt.json")), v.to_string())
}

/// The text of the first synthetic map with `cells` made walkable (movement 4, no object on them), for tests that need
/// cell numbers of a real map on the synthetic grid.
pub fn first_map_with_open_cells(cells: &[i32]) -> String {
    let mut map = maps().remove(0);
    for &c in cells {
        let mut fields = map.plain.cells[c as usize].fields();
        fields.movement = 4;
        fields.object1 = 0;
        fields.object2 = 0;
        map.plain.cells[c as usize] = Cell::build(&fields);
    }
    map.plain.write()
}

/// Writes the whole synthetic pack into `root`.
pub fn write_pack(root: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(root)?;
    let mut resources: Vec<Value> = Vec::new();
    let mut resource = |id: &str, kind: &str, path: &str| {
        resources.push(json!({"id": id, "tipo": kind, "caminho": path, "origem": "sintetico",
                             "familia": "", "estado": "convertido"}));
    };

    // sprites
    write_sheet(
        &root.join(format!("figuras/{AVATAR_SPRITE}")),
        "sintetico/boneco",
        12.0,
        true,
        &avatar_animations(false),
    )?;
    resource(&format!("figura/{AVATAR_SPRITE}"), "figura", &format!("figuras/{AVATAR_SPRITE}"));
    write_sheet(
        &root.join(format!("figuras/chevauchor/{RIDER}")),
        "sintetico/cavaleiro",
        12.0,
        true,
        &avatar_animations(true),
    )?;
    write_sheet(&root.join(format!("figuras/{MOUNT_SPRITE}")), "sintetico/montaria", 12.0, true, &mount_animations())?;
    let mut npc = Vec::new();
    for d in SHEET_DIRECTIONS {
        npc.push(AnimationBuilder::new(format!("static{d}"), (20.0, 66.0), vec![avatar_frame(d, 0, false, false)]));
    }
    write_sheet(&root.join(format!("figuras/{NPC_SPRITE}")), "sintetico/npc", 12.0, true, &npc)?;
    // quest mark over an NPC (extra clip 4, a short green bar with a dot), one frame
    let mut mark = Screen::new(6, 14);
    mark.rect(2, 0, 2, 10, [40, 200, 40, 255], None);
    mark.rect(2, 11, 2, 2, [40, 200, 40, 255], None);
    let mark_anim = AnimationBuilder::new("raiz", (3.0, 14.0), vec![mark]);
    write_sheet(&root.join("interface/clips/extra/4"), "sintetico/marca", 12.0, false, &[mark_anim])?;
    let mut monster = Vec::new();
    for d in SHEET_DIRECTIONS {
        monster.push(AnimationBuilder::new(format!("static{d}"), (18.0, 33.0), (0..2).map(monster_frame).collect()));
        monster.push(AnimationBuilder::new(format!("walk{d}"), (18.0, 33.0), (0..4).map(monster_frame).collect()));
    }
    write_sheet(&root.join(format!("figuras/{MONSTER_SPRITE}")), "sintetico/monstro", 8.0, false, &monster)?;
    for g in [HAT_GFX, SWORD_GFX] {
        let q = accessory_frame(g);
        let anchor = if g == HAT_GFX { (10.0, 11.0) } else { (3.0, 21.0) };
        write_sheet(
            &root.join(format!("figuras/accessories/{g}")),
            "sintetico/acessorio",
            12.0,
            false,
            &[AnimationBuilder::new("raiz", anchor, vec![q])],
        )?;
    }

    // map graphics
    let number = |n: u32| json!(n);
    write_sheet(
        &root.join("graficos-de-mapa/g1"),
        "sintetico/chao",
        1.0,
        false,
        &[
            AnimationBuilder::new("1", (27.0, 14.0), vec![tile([96, 160, 80, 255], [70, 130, 60, 255], 0.0)])
                .with("numero", number(1)),
            AnimationBuilder::new("2", (27.0, 14.0), vec![tile([170, 160, 140, 255], [140, 130, 115, 255], 0.0)])
                .with("numero", number(2)),
            AnimationBuilder::new(
                "3",
                (27.0, 14.0),
                (0..4).map(|q| tile([120 + 20 * q as u8, 150, 90, 255], [80, 110, 60, 255], q as f32)).collect(),
            )
            .with("numero", number(3)),
            // the background is a ground symbol too: the original attaches it by the same number (backgroundNum)
            AnimationBuilder::new("71", (0.0, 0.0), vec![background()]).with("numero", number(71)),
        ],
    )?;
    write_sheet(
        &root.join("graficos-de-mapa/o1"),
        "sintetico/objetos",
        4.0,
        false,
        &[
            AnimationBuilder::new("10", (22.0, 64.0), vec![tree()]).with("numero", number(10)),
            AnimationBuilder::new("11", (15.0, 16.0), vec![stone()]).with("numero", number(11)),
            AnimationBuilder::new("13", (15.0, 16.0), vec![stone()]).with("numero", number(13)),
            AnimationBuilder::new("12", (8.0, 18.0), (0..4).map(flower).collect())
                .with("numero", number(12))
                .with("aleatorio", json!(true)),
        ],
    )?;

    // maps
    std::fs::create_dir_all(root.join("mapas"))?;
    for m in maps() {
        let path = format!("mapas/{}_{MAPS_DATE}.txt", m.plain.id);
        std::fs::write(root.join(&path), m.plain.write())?;
        resource(&format!("mapa/{}", m.plain.id), "mapa", &path);
    }

    // lang
    let folder = root.join("idioma");
    std::fs::create_dir_all(&folder)?;
    lang(
        &folder,
        "maps",
        json!({"MA": {
        "m": {"1001": {"x": 0, "y": 0, "sa": 1, "ep": 0}, "1002": {"x": 1, "y": 0, "sa": 1, "ep": 0}, "1003": {"x": 2, "y": 0, "sa": 2, "ep": 0}},
        "sa": {"1": {"n": "Campo de Blocos", "a": 1, "m": [1], "v": []}, "2": {"n": "Bosque de Blocos", "a": 1, "m": [2], "v": []}},
        "a": {"1": {"n": "Terra Sintética", "sua": 0}},
        "sua": {"0": "Mundo de Teste"}}}),
    )?;
    lang(
        &folder,
        "audio",
        json!({
        "AUM": [null, {"f": "musica1.wav", "l": true, "v": 70, "o": 0, "s": false}, {"f": "musica2.wav", "l": true, "v": 70, "o": 0, "s": false}],
        "AUE": [null, {"f": "passo.wav", "l": false, "v": 60, "o": 0, "s": false}, {"f": "vento.wav", "l": true, "v": 40, "o": 0, "s": false}],
        "AUA": [null, {"bg": [2], "n": [1], "mind": 4, "maxd": 9}],
        "AUMC": {"FIGHT_TESTE": 2}, "AUEC": {"PASSO": 1}, "AUAC": {"ENVIRONMENT_TESTE": 1}}),
    )?;
    lang(
        &folder,
        "classes",
        json!({"G": {
        "1": {"sn": "Bloco", "ln": "Guerreiro de Blocos", "d": "Classe de teste feita de blocos.", "s": [1, 2], "ep": 0},
        "2": {"sn": "Cubo", "ln": "Mago de Cubos", "d": "Outra classe de teste.", "s": [3], "ep": 0}}}),
    )?;
    lang(
        &folder,
        "items",
        json!({"I": {
        "t": {"16": {"n": "Chapéu", "t": 1}, "6": {"n": "Espada", "t": 1}},
        "u": {"100": {"n": "Chapéu de Teste", "t": 16, "g": HAT_GFX, "l": 1, "d": "", "w": 1, "p": 1, "ep": 0},
              "101": {"n": "Espada de Teste", "t": 6, "g": SWORD_GFX, "l": 1, "d": "", "w": 1, "p": 1, "ep": 0}}}}),
    )?;
    lang(
        &folder,
        "spells",
        json!({"S": {
        "1": {"n": "Golpe de Bloco", "d": "Bate com um bloco.", "b": 0, "c": 0, "o": 0, "t": 0,
              "l1": [[[100, 5, 10, null, 0, 0, "", "1d6+4"]], null, 3, 1, 6, 0, 0, false, true, false, true, 0, 0, 0, 0,
                     "Pa", [], [], 1, false, 1001]},
        "2": {"n": "Muro de Blocos", "d": "Ergue blocos.", "b": 0, "c": 0, "o": 0, "t": 0,
              "l1": [[[100, 1, 3, null, 0, 0, "", "1d3+0"]], null, 3, 1, 1, 0, 0, true, true, true, false, 0, 0, 0, 0,
                     "Pa", [], [], 1, false, 1002]},
        "3": {"n": "Cubo Voador", "d": "Arremessa um cubo.", "b": 0, "c": 0, "o": 0, "t": 0}}}),
    )?;
    lang(
        &folder,
        "dialog",
        json!({"D": {
        "q": {"1": "Olá, #1. Quer um bloco?", "2": "Tome o seu bloco.\nVolte quando quiser outro.",
              "3": "Quer abrir o seu cofre?"},
        "a": {"1": "Quero.", "2": "Não, obrigado.", "3": "Abrir o cofre."}}}),
    )?;
    lang(
        &folder,
        "npc",
        json!({"N": {
        "d": {"1": {"n": "Vendedor de Blocos", "a": [3]}, "2": {"n": "Mercador de Blocos", "a": [1, 3]},
              "3": {"n": "Banqueiro de Blocos", "a": [3]}},
        "a": {"1": "Comprar/Vender", "3": "Falar"}}}),
    )?;
    lang(
        &folder,
        "quests",
        json!({"Q": {
        "q": {"1": "Blocos perdidos", "2": "Primeiro bloco"},
        "s": {"1": {"n": "Encontre os blocos", "d": "O mercador perdeu três blocos pelo mapa. Fale com ele e traga os blocos de volta.", "r": [10, null, null, null, null, null]}},
        "o": {"1": {"t": 1, "p": [2]}, "2": {"t": 0, "p": ["Trazer três blocos"]}},
        "t": {"0": "#1", "1": "Falar com #1"}}}),
    )?;
    lang(&folder, "emotes", json!({"EM": {"1": {"n": "Sentar", "s": "sit"}, "2": {"n": "Acenar", "s": "bye"}}}))?;
    lang(&folder, "jobs", json!({"J": {"2": {"n": "Lenhador de Blocos", "g": 1, "s": 0}}}))?;
    lang(
        &folder,
        "skills",
        json!({"SK": {"6": {"d": "Cortar bloco", "j": 2, "io": 1},
            "7": {"d": "Montar bloco", "j": 2, "io": 2, "cl": [101]}}}),
    )?;
    lang(
        &folder,
        "interactiveobjects",
        json!({"IO": {"d": {"1": {"n": "Árvore de Blocos", "sk": [6], "t": 1},
            "2": {"n": "Bancada de Blocos", "sk": [7], "t": 2}}, "g": {"10": 1, "13": 2}}}),
    )?;
    lang(&folder, "crafts", json!({"CR": {"101": [[100, 2]]}}))?;
    lang(
        &folder,
        "fightChallenge",
        json!({"FC": {"1": {"n": "Sem fugir", "d": "Vença sem ser alcançado por nenhum inimigo.", "g": 1}}}),
    )?;
    lang(&folder, "lang", json!({"SERVER_NAME": "Servidor Sintético"}))?;

    // sounds
    let sounds = root.join("sons");
    std::fs::create_dir_all(sounds.join("musicas"))?;
    std::fs::create_dir_all(sounds.join("efeitos"))?;
    std::fs::write(
        sounds.join("musicas/musica1.wav"),
        wav(&[(262.0, 400), (330.0, 400), (392.0, 400), (330.0, 400)], 0.3),
    )?;
    std::fs::write(
        sounds.join("musicas/musica2.wav"),
        wav(&[(220.0, 500), (277.0, 500), (330.0, 500), (0.0, 300)], 0.3),
    )?;
    std::fs::write(sounds.join("efeitos/passo.wav"), wav(&[(900.0, 30), (0.0, 20)], 0.4))?;
    std::fs::write(sounds.join("efeitos/vento.wav"), wav(&[(110.0, 1500), (98.0, 1500)], 0.15))?;
    let sounds_json = json!({"formato": "sons-1", "sons": [
        {"id": "musica/1", "tipo": "musica", "numero": 1, "nome": "musica1.wav", "arquivo": "sons/musicas/musica1.wav", "laco": true, "volume": 70, "deslocamento": 0, "duracao_ms": 1600},
        {"id": "musica/2", "tipo": "musica", "numero": 2, "nome": "musica2.wav", "arquivo": "sons/musicas/musica2.wav", "laco": true, "volume": 70, "deslocamento": 0, "duracao_ms": 1800},
        {"id": "efeito_sonoro/1", "tipo": "efeito_sonoro", "numero": 1, "nome": "passo.wav", "arquivo": "sons/efeitos/passo.wav", "laco": false, "volume": 60, "deslocamento": 0, "duracao_ms": 50},
        {"id": "efeito_sonoro/2", "tipo": "efeito_sonoro", "numero": 2, "nome": "vento.wav", "arquivo": "sons/efeitos/vento.wav", "laco": true, "volume": 40, "deslocamento": 0, "duracao_ms": 3000}],
        "nomes": {"passo": "efeito_sonoro/1", "vento": "efeito_sonoro/2", "fight_teste": "musica/2"},
        "ambientes": [{"numero": 1, "fundo": ["efeito_sonoro/2"], "esporadicos": ["efeito_sonoro/1"], "intervalo_min_s": 4, "intervalo_max_s": 9}],
        "nomes_de_ambiente": {"environment_teste": 1}});
    std::fs::write(sounds.join("sons.json"), sounds_json.to_string())?;
    resource("musica/1", "musica", "sons/musicas/musica1.wav");

    // UI: program art, screen templates, styles, spell icons and effects
    crate::synthetic_ui::write(root)?;

    let index = json!({"formato": "pacote-1", "versao_do_jogo": "sintetico", "gerado_em": "", "recursos": resources});
    std::fs::write(root.join("pacote.json"), serde_json::to_string_pretty(&index).unwrap_or_default())
}
