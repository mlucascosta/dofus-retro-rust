//! Maps: the client file (`data/maps/<id>_<date>X.swf`), decryption of the cell text with the key the server sends,
//! and parsing of each cell. Details in `ESPECIFICACOES/03-mapa.md`.

use crate::avm1::file_variables;
use crate::error::DataError;
use crate::swf::SwfFile;
use crate::value::AvmValue;
use std::collections::BTreeMap;

/// The 64 symbols used in the cells.
pub const ALPHABET: &[u8; 64] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";

fn index(b: u8) -> Option<u8> {
    ALPHABET.iter().position(|a| *a == b).map(|p| p as u8)
}

/// What the map file declares.
#[derive(Debug, Clone, PartialEq)]
pub struct MapFile {
    pub id: u32,
    pub width: u32,
    pub height: u32,
    pub background: i64,
    pub ambience: i64,
    pub music: i64,
    pub outdoor: bool,
    pub capabilities: i64,
    /// Cell text as it is in the file: encrypted hexadecimal.
    pub encrypted_data: String,
    /// Every variable, including the ones without a field of their own above.
    pub variables: BTreeMap<String, AvmValue>,
}

impl MapFile {
    pub fn read(bytes: &[u8]) -> Result<Self, DataError> {
        let v = file_variables(&SwfFile::read(bytes)?)?;
        let int = |k: &'static str| v.get(k).and_then(AvmValue::as_int).ok_or(DataError::MissingField(k));
        let opt = |k: &str| v.get(k).and_then(AvmValue::as_int).unwrap_or(0);
        Ok(MapFile {
            id: int("id")? as u32,
            width: int("width")? as u32,
            height: int("height")? as u32,
            background: opt("backgroundNum"),
            ambience: opt("ambianceId"),
            music: opt("musicId"),
            outdoor: v.get("bOutdoor").and_then(AvmValue::as_bool).unwrap_or(false),
            capabilities: opt("capabilities"),
            encrypted_data: v.get("mapData").map(|d| d.to_string()).ok_or(DataError::MissingField("mapData"))?,
            variables: v,
        })
    }

    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self, DataError> {
        Self::read(&std::fs::read(path)?)
    }

    /// Decrypts and parses the cells.
    pub fn cells(&self, hex_key: &str) -> Result<Vec<Cell>, DataError> {
        read_cells(&decrypt(&self.encrypted_data, hex_key)?)
    }

    /// Most common cell count for these dimensions (alternating rows of `width` and `width - 1`).
    /// Some maps have another count; treat it as a reference, not a rule.
    pub fn expected_cells(&self) -> u32 {
        self.width * self.height + self.width.saturating_sub(1) * self.height.saturating_sub(1)
    }
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Undoes `%XX`; invalid sequences stay as they are. Each byte becomes one character (Latin-1).
fn unescape(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(a), Some(c)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(a * 16 + c);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// Escapes like the escape function of the client language: letters, digits and `@*_+-./` stay, the rest becomes
/// `%XX`. (The real files confirm that `-` and `_` are not escaped.) Used to build synthetic encrypted data.
fn escape(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    for &c in b {
        if c.is_ascii_alphanumeric() || b"@*_+-./".contains(&c) {
            out.push(c);
        } else {
            out.extend_from_slice(format!("%{c:02X}").as_bytes());
        }
    }
    out
}

/// Key bytes: hexadecimal pairs become bytes (a lone digit at the end counts by itself), then `%XX` is undone.
fn prepare_key(hex_key: &str) -> Result<Vec<u8>, DataError> {
    let b = hex_key.as_bytes();
    let mut bytes = Vec::with_capacity(b.len() / 2 + 1);
    for (i, pair) in b.chunks(2).enumerate() {
        let mut v = 0u8;
        for &x in pair {
            v = v * 16 + hex(x).ok_or(DataError::NotHex(i * 2))?;
        }
        bytes.push(v);
    }
    let k = unescape(&bytes);
    if k.is_empty() {
        return Err(DataError::EmptyKey);
    }
    Ok(k)
}

/// Initial offset in the key: sum of the key's (byte mod 16), mod 16, times 2.
fn offset(k: &[u8]) -> usize {
    (k.iter().map(|b| usize::from(b % 16)).sum::<usize>() % 16) * 2
}

/// Decrypts the cell text: each hexadecimal pair i becomes a byte, XORed with key byte
/// (i + offset) mod key length; the result is unescaped. Checks that only alphabet symbols are left.
pub fn decrypt(hex_data: &str, hex_key: &str) -> Result<String, DataError> {
    let k = prepare_key(hex_key)?;
    let c = offset(&k);
    let b = hex_data.as_bytes();
    let mut x = Vec::with_capacity(b.len() / 2);
    for (i, pair) in b.chunks_exact(2).enumerate() {
        let v = hex(pair[0]).zip(hex(pair[1])).map(|(a, d)| a * 16 + d).ok_or(DataError::NotHex(i * 2))?;
        x.push(v ^ k[(i + c) % k.len()]);
    }
    let plain = unescape(&x);
    if let Some(p) = plain.iter().position(|b| index(*b).is_none()) {
        return Err(DataError::OutOfAlphabet { position: p });
    }
    Ok(plain.into_iter().map(char::from).collect())
}

/// Inverse of [`decrypt`], to build synthetic maps.
pub fn encrypt(plain: &str, hex_key: &str) -> Result<String, DataError> {
    let k = prepare_key(hex_key)?;
    let c = offset(&k);
    let e = escape(plain.as_bytes());
    let mut out = String::with_capacity(e.len() * 2);
    for (i, b) in e.iter().enumerate() {
        let v = b ^ k[(i + c) % k.len()];
        out.push(char::from(b"0123456789abcdef"[usize::from(v >> 4)]));
        out.push(char::from(b"0123456789abcdef"[usize::from(v & 15)]));
    }
    Ok(out)
}

/// One cell: 10 alphabet symbols, 6 bits each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cell {
    /// The 10 values from 0 to 63, as they came.
    pub raw: [u8; 10],
}

/// Fields of a cell, to build synthetic cells and for readable parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CellFields {
    pub active: bool,
    pub line_of_sight: bool,
    /// 0 = not walkable; other values are walkable ground kinds (4 is the common one).
    pub movement: u8,
    pub height: u8,
    pub slope: u8,
    pub ground: u16,
    pub object1: u16,
    pub object2: u16,
    pub interactive: bool,
}

impl Cell {
    pub fn from_text(t: &[u8]) -> Result<Self, DataError> {
        let mut raw = [0u8; 10];
        for (i, b) in t.iter().take(10).enumerate() {
            raw[i] = index(*b).ok_or(DataError::OutOfAlphabet { position: i })?;
        }
        if t.len() != 10 {
            return Err(DataError::CellCount(t.len()));
        }
        Ok(Cell { raw })
    }

    pub fn text(&self) -> String {
        self.raw.iter().map(|v| ALPHABET[usize::from(*v)] as char).collect()
    }

    pub fn fields(&self) -> CellFields {
        let d = self.raw.map(u16::from);
        CellFields {
            active: d[0] & 0x20 != 0,
            line_of_sight: d[0] & 1 != 0,
            movement: ((d[2] & 0x38) >> 3) as u8,
            height: (d[1] & 0x0F) as u8,
            slope: ((d[4] & 0x3C) >> 2) as u8,
            ground: ((d[0] & 0x18) << 6) | ((d[2] & 7) << 6) | d[3],
            object1: ((d[0] & 4) << 11) | ((d[4] & 1) << 12) | (d[5] << 6) | d[6],
            object2: ((d[0] & 2) << 12) | ((d[7] & 1) << 12) | (d[8] << 6) | d[9],
            interactive: d[7] & 2 != 0,
        }
    }

    /// Builds the cell from the fields (bits the fields do not cover stay zero).
    pub fn build(c: &CellFields) -> Self {
        let mut d = [0u16; 10];
        d[0] = (u16::from(c.active) << 5)
            | ((c.ground >> 6) & 0x18)
            | ((c.object1 >> 11) & 4)
            | ((c.object2 >> 12) & 2)
            | u16::from(c.line_of_sight);
        d[1] = u16::from(c.height) & 0x0F;
        d[2] = ((u16::from(c.movement) & 7) << 3) | ((c.ground >> 6) & 7);
        d[3] = c.ground & 63;
        d[4] = ((u16::from(c.slope) & 15) << 2) | ((c.object1 >> 12) & 1);
        d[5] = (c.object1 >> 6) & 63;
        d[6] = c.object1 & 63;
        d[7] = (u16::from(c.interactive) << 1) | ((c.object2 >> 12) & 1);
        d[8] = (c.object2 >> 6) & 63;
        d[9] = c.object2 & 63;
        Cell { raw: d.map(|v| v as u8) }
    }

    pub fn walkable(&self) -> bool {
        let c = self.fields();
        c.active && c.movement > 0
    }
}

/// Rotation and flipping of the layers of a cell (bits [`CellFields`] does not cover).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CellLayers {
    /// Ground rotation, in quarter turns (0 to 3).
    pub ground_rotation: u8,
    pub ground_flipped: bool,
    /// Object 1 rotation, in quarter turns (0 to 3).
    pub object1_rotation: u8,
    pub object1_flipped: bool,
    pub object2_flipped: bool,
}

impl Cell {
    /// Rotation and flipping: ground in `d1 & 0x30` and `d4 & 0x02`; object 1 in `d7 & 0x30` and `d7 & 0x08`; object 2
    /// flipped in `d7 & 0x04`. See `ESPECIFICACOES/03-mapa.md`.
    pub fn layers(&self) -> CellLayers {
        let d = self.raw;
        CellLayers {
            ground_rotation: (d[1] & 0x30) >> 4,
            ground_flipped: d[4] & 2 != 0,
            object1_rotation: (d[7] & 0x30) >> 4,
            object1_flipped: d[7] & 8 != 0,
            object2_flipped: d[7] & 4 != 0,
        }
    }

    /// Same cell with another rotation and flip (to build synthetic maps).
    pub fn with_layers(mut self, c: &CellLayers) -> Self {
        let d = &mut self.raw;
        d[1] = (d[1] & !0x30) | ((c.ground_rotation & 3) << 4);
        d[4] = (d[4] & !2) | (u8::from(c.ground_flipped) << 1);
        d[7] = (d[7] & !0x3C)
            | ((c.object1_rotation & 3) << 4)
            | (u8::from(c.object1_flipped) << 3)
            | (u8::from(c.object2_flipped) << 2);
        self
    }
}

/// Splits the plain text into cells.
pub fn read_cells(plain: &str) -> Result<Vec<Cell>, DataError> {
    let b = plain.as_bytes();
    if b.len() % 10 != 0 {
        return Err(DataError::CellCount(b.len()));
    }
    b.chunks_exact(10).map(Cell::from_text).collect()
}

/// Drawing position of the cell center, in original client pixels: alternating rows of `width` and `width - 1`
/// cells; each cell is 53 wide and 27 high (half height 13.5 per row), odd rows shifted half a cell; each height
/// level above 7 rises 20.
pub fn screen_position(index: usize, width: u32, cell_height: u8) -> (f32, f32) {
    let w = width.max(1) as usize;
    let pair = 2 * w - 1;
    let (block, rest) = (index / pair, index % pair);
    let (line, column) = if rest < w { (2 * block, rest) } else { (2 * block + 1, rest - w) };
    let x = column as f32 * 53.0 + if line % 2 == 1 { 26.5 } else { 0.0 };
    let y = line as f32 * 13.5 - (f32::from(cell_height) - 7.0) * 20.0;
    (x, y)
}
