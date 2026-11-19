//! Target formats: what the Rust game reads instead of the SWF files. Specification in
//! `ESPECIFICACOES/04-destino-dos-swf.md`.
//!
//! The converted files (Ankama art and data) live in a data folder outside the repository, given by the
//! environment variable [`DIR_VARIABLE`]. Nothing converted is embedded in the code.

use crate::error::DataError;
use crate::lang::LangFile;
use crate::map::{Cell, MapFile};
use crate::value::AvmValue;
use serde_json::{Map, Number, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Environment variable with the converted data folder.
pub const DIR_VARIABLE: &str = "DOFUS_RETRO_DADOS";

/// The converted data folder, if configured.
pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os(DIR_VARIABLE).map(PathBuf::from)
}

fn json_error(e: serde_json::Error) -> DataError {
    DataError::Format(format!("JSON: {e}"))
}

// ---------------------------------------------------------------- lang

/// Value → JSON. Whole numbers become integers; the others, numbers with a fraction.
pub fn value_to_json(v: &AvmValue) -> Value {
    match v {
        AvmValue::Undefined | AvmValue::Null => Value::Null,
        AvmValue::Bool(b) => Value::Bool(*b),
        AvmValue::Int(i) => Value::from(*i),
        AvmValue::Number(n) => Number::from_f64(*n).map_or(Value::Null, Value::Number),
        AvmValue::Text(s) => Value::String(s.clone()),
        AvmValue::List(l) => Value::Array(l.iter().map(value_to_json).collect()),
        AvmValue::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), value_to_json(v))).collect()),
    }
}

/// JSON → Value (inverse of [`value_to_json`]; undefined and null come back as null).
pub fn value_from_json(v: &Value) -> AvmValue {
    match v {
        Value::Null => AvmValue::Null,
        Value::Bool(b) => AvmValue::Bool(*b),
        Value::Number(n) => match n.as_i64().and_then(|i| i32::try_from(i).ok()) {
            Some(i) => AvmValue::Int(i),
            None => AvmValue::Number(n.as_f64().unwrap_or(f64::NAN)),
        },
        Value::String(s) => AvmValue::Text(s.clone()),
        Value::Array(l) => AvmValue::List(l.iter().map(value_from_json).collect()),
        Value::Object(o) => AvmValue::Object(o.iter().map(|(k, v)| (k.clone(), value_from_json(v))).collect()),
    }
}

/// Converted lang: a JSON object `{ "formato": "idioma-1", "variaveis": { ... } }`.
pub fn lang_to_json(a: &LangFile) -> String {
    let mut m = Map::new();
    m.insert("formato".into(), Value::from("idioma-1"));
    m.insert(
        "variaveis".into(),
        Value::Object(a.variables.iter().map(|(k, v)| (k.clone(), value_to_json(v))).collect()),
    );
    serde_json::to_string(&Value::Object(m)).expect("in-memory JSON does not fail")
}

pub fn lang_from_json(text: &str) -> Result<LangFile, DataError> {
    variables_from_json(text, "idioma-1")
}

/// Converted document or tutorial (`documento-1`, same layout as the lang). See `ESPECIFICACOES/10`.
pub fn document_from_json(text: &str) -> Result<LangFile, DataError> {
    variables_from_json(text, "documento-1")
}

fn variables_from_json(text: &str, format: &str) -> Result<LangFile, DataError> {
    let v: Value = serde_json::from_str(text).map_err(json_error)?;
    if v.get("formato").and_then(Value::as_str) != Some(format) {
        return Err(DataError::Format(format!("missing format {format}")));
    }
    let vars = v.get("variaveis").and_then(Value::as_object).ok_or(DataError::MissingField("variaveis"))?;
    Ok(LangFile { variables: vars.iter().map(|(k, v)| (k.clone(), value_from_json(v))).collect() })
}

// ---------------------------------------------------------------- plain map

/// Converted map: `field = value` lines and, last, `mapData = <plain cells>`.
/// It is the same text the external tools decryption tool writes into `mapas-decifrados/`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlainMap {
    pub id: u32,
    pub width: u32,
    pub height: u32,
    /// The other header fields (background, ambience, music, outdoor, capabilities), as text.
    pub fields: BTreeMap<String, String>,
    pub cells: Vec<Cell>,
}

impl PlainMap {
    /// Builds from the original file and the key (this is the converter).
    pub fn from_file(m: &MapFile, hex_key: &str) -> Result<Self, DataError> {
        let mut fields = BTreeMap::new();
        for k in ["backgroundNum", "ambianceId", "musicId", "bOutdoor", "capabilities"] {
            if let Some(v) = m.variables.get(k) {
                fields.insert(k.to_owned(), v.to_string());
            }
        }
        Ok(PlainMap { id: m.id, width: m.width, height: m.height, fields, cells: m.cells(hex_key)? })
    }

    pub fn write(&self) -> String {
        let mut s = format!("id = {}\nwidth = {}\nheight = {}\n", self.id, self.width, self.height);
        for (k, v) in &self.fields {
            s.push_str(&format!("{k} = {v}\n"));
        }
        s.push_str("mapData = ");
        for c in &self.cells {
            s.push_str(&c.text());
        }
        s.push('\n');
        s
    }

    pub fn read(text: &str) -> Result<Self, DataError> {
        let mut fields = BTreeMap::new();
        let mut data = None;
        for line in text.lines() {
            let Some((k, v)) = line.split_once(" = ") else { continue };
            if k == "mapData" {
                data = Some(v.trim().to_owned());
            } else {
                fields.insert(k.trim().to_owned(), v.trim().to_owned());
            }
        }
        let mut take = |k: &'static str| -> Result<u32, DataError> {
            fields.remove(k).and_then(|v| v.parse().ok()).ok_or(DataError::MissingField(k))
        };
        let (id, width, height) = (take("id")?, take("width")?, take("height")?);
        let cells = crate::map::read_cells(&data.ok_or(DataError::MissingField("mapData"))?)?;
        Ok(PlainMap { id, width, height, fields, cells })
    }
}

// ---------------------------------------------------------------- sprite

/// Rectangle in pixels on the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Animation {
    pub name: String,
    pub action: String,
    /// `S`, `R`, `L`, `F`, `B` or empty.
    pub direction: String,
    pub width: u32,
    pub height: u32,
    /// Frame point that sits over the cell center, if known.
    pub anchor: Option<(f64, f64)>,
    pub anchor_checked: bool,
    /// Top-left corner of each frame on the sheet.
    pub positions: Vec<(u32, u32)>,
}

impl Animation {
    pub fn frame(&self, i: usize) -> Option<Rect> {
        self.positions.get(i).map(|&(x, y)| Rect { x, y, width: self.width, height: self.height })
    }
}

/// Converted sprite: folder with `folha.json`, `base.png` (drawing without the player color) and `mascara.png` (same
/// grid; the color of each point gives the color slot). See `ESPECIFICACOES/05-figura.md`.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub sprite: String,
    pub zoom: u32,
    pub frames_per_second: f64,
    /// Color slot → how many paintable pieces use that slot.
    pub color_slots: BTreeMap<u8, u32>,
    /// Color slot → key color (RGB) with which the slot appears in the mask.
    pub mask_keys: BTreeMap<u8, [u8; 3]>,
    pub animations: Vec<Animation>,
    /// Size of `base.png` and `mascara.png` (equal).
    pub sheet_size: (u32, u32),
}

/// Width and height of a PNG, read from the header (without decoding the image).
pub fn png_size(bytes: &[u8]) -> Result<(u32, u32), DataError> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < 24 || &bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return Err(DataError::Format("not a PNG".into()));
    }
    let n = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    Ok((n(16), n(20)))
}

fn u(v: &Value, field: &'static str) -> Result<u32, DataError> {
    v.get(field).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or(DataError::MissingField(field))
}

impl Sheet {
    /// Reads only the metadata.
    pub fn read_metadata(text: &str, sheet_size: (u32, u32)) -> Result<Self, DataError> {
        let v: Value = serde_json::from_str(text).map_err(json_error)?;
        let map_num = |field: &'static str| -> Result<Vec<(u8, &Value)>, DataError> {
            let o = v.get(field).and_then(Value::as_object).ok_or(DataError::MissingField(field))?;
            o.iter()
                .map(|(k, x)| k.parse::<u8>().map(|k| (k, x)).map_err(|_| DataError::Format(format!("{field}: {k}"))))
                .collect()
        };
        let color_slots =
            map_num("casas_de_cor")?.into_iter().map(|(k, x)| (k, x.as_u64().unwrap_or(0) as u32)).collect();
        let mut mask_keys = BTreeMap::new();
        for (k, x) in map_num("chaves_da_mascara")? {
            let c: Vec<u8> = x.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|n| n as u8).collect();
            if c.len() != 3 {
                return Err(DataError::Format(format!("slot {k} key is not RGB")));
            }
            mask_keys.insert(k, [c[0], c[1], c[2]]);
        }
        let mut animations = Vec::new();
        for a in v.get("animacoes").and_then(Value::as_array).ok_or(DataError::MissingField("animacoes"))? {
            let text = |c: &str| a.get(c).and_then(Value::as_str).unwrap_or_default().to_owned();
            let positions: Vec<(u32, u32)> = a
                .get("posicoes")
                .and_then(Value::as_array)
                .ok_or(DataError::MissingField("posicoes"))?
                .iter()
                .map(|p| (p[0].as_u64().unwrap_or(0) as u32, p[1].as_u64().unwrap_or(0) as u32))
                .collect();
            let anim = Animation {
                name: text("nome"),
                action: text("acao"),
                direction: text("direcao"),
                width: u(a, "largura")?,
                height: u(a, "altura")?,
                anchor: a
                    .get("ancora")
                    .and_then(Value::as_array)
                    .and_then(|p| Some((p.first()?.as_f64()?, p.get(1)?.as_f64()?))),
                anchor_checked: a.get("ancora_conferida_pelo_tamanho").and_then(Value::as_bool).unwrap_or(false),
                positions,
            };
            if u(a, "quadros")? as usize != anim.positions.len() {
                return Err(DataError::Format(format!("{}: frames does not match posicoes", anim.name)));
            }
            for (i, p) in anim.positions.iter().enumerate() {
                if p.0 + anim.width > sheet_size.0 || p.1 + anim.height > sheet_size.1 {
                    return Err(DataError::Format(format!("{}: frame {i} leaves the sheet", anim.name)));
                }
            }
            animations.push(anim);
        }
        Ok(Sheet {
            sprite: v.get("figura").and_then(Value::as_str).unwrap_or_default().to_owned(),
            zoom: u(&v, "zoom")?,
            frames_per_second: v.get("quadros_por_segundo").and_then(Value::as_f64).unwrap_or(0.0),
            color_slots,
            mask_keys,
            animations,
            sheet_size,
        })
    }

    /// Reads a converted sprite folder and checks that base and mask exist and have the same size.
    pub fn open(folder: &Path) -> Result<Self, DataError> {
        let base = png_size(&std::fs::read(folder.join("base.png"))?)?;
        let mask = png_size(&std::fs::read(folder.join("mascara.png"))?)?;
        if base != mask {
            return Err(DataError::Format(format!("base {base:?} and mask {mask:?} have different sizes")));
        }
        Self::read_metadata(&std::fs::read_to_string(folder.join("folha.json"))?, base)
    }

    pub fn animation(&self, name: &str) -> Option<&Animation> {
        self.animations.iter().find(|a| a.name == name)
    }

    /// Color slot of a mask point (the closest color among the keys; none if transparent or far).
    pub fn point_slot(&self, rgba: [u8; 4]) -> Option<u8> {
        if rgba[3] < 128 {
            return None;
        }
        let dist = |c: &[u8; 3]| (0..3).map(|i| (i32::from(c[i]) - i32::from(rgba[i])).pow(2)).sum::<i32>();
        self.mask_keys.iter().map(|(k, c)| (dist(c), *k)).filter(|(d, _)| *d < 96 * 96).min().map(|(_, k)| k)
    }
}
