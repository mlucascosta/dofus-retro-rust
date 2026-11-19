//! Frame sheet, version 2 (`folha-2`): the target format of all client art (sprites, items, artworks, spells, map
//! graphics, UI). Specification: `ESPECIFICACOES/05-figura.md`.
//!
//! A folder with `folha.json` and pages `base_<n>.png` (drawing without the player color) and, when the art is
//! painted by the program, `mascara_<n>.png` (each point with the key color of its color slot). Each animation has
//! frames of the same size, an anchor (the point that sits over the symbol origin: the cell center, for sprites and
//! map graphics) and, when present, per-frame events (sounds, end) and accessory attachments.

use crate::error::DataError;
use crate::png::{self, Image};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "folha-2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub base: String,
    pub mask: Option<String>,
    pub width: u32,
    pub height: u32,
}

/// Where a frame is: page and top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FramePlacement {
    pub page: usize,
    pub x: u32,
    pub y: u32,
}

/// Layer of a mount animation: the rider sits between the back and the front one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Front,
    Back,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Sound requested by name; `sound` is the resource id in the sound index, when the name was found.
    Sound { name: String, sound: Option<String> },
    /// The animation tells the program it has finished.
    End,
    /// The timeline stops on this frame.
    Stop,
    /// A clip removes itself (end of effect).
    Remove,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameEvent {
    pub frame: usize,
    pub event: Event,
}

/// Position and transform of an attachment on a frame: `x`, `y` in pixels relative to the frame corner and the
/// matrix `[a, b, c, d]` (scale, rotation, skew) of the attachment point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attachment {
    pub x: f64,
    pub y: f64,
    pub matrix: [f64; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct SheetAnimation {
    pub name: String,
    pub action: String,
    pub direction: String,
    pub layer: Option<Layer>,
    pub width: u32,
    pub height: u32,
    pub anchor: (f64, f64),
    pub anchor_checked: bool,
    pub frames: Vec<FramePlacement>,
    pub events: Vec<FrameEvent>,
    /// Accessory slot (with direction, e.g. `2:R`) → one attachment per frame, or none on that frame.
    pub attachments: BTreeMap<String, Vec<Option<Attachment>>>,
    /// Map graphics: starts on a random frame.
    pub random: bool,
    /// Symbol number (map graphics), when the name is numeric.
    pub number: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameSheet {
    pub folder: PathBuf,
    pub origin: String,
    pub zoom: u32,
    pub frames_per_second: f64,
    pub color_slots: BTreeMap<u8, u32>,
    pub mask_keys: BTreeMap<u8, [u8; 3]>,
    pub pages: Vec<Page>,
    pub animations: Vec<SheetAnimation>,
}

fn f(m: String) -> DataError {
    DataError::Format(format!("sheet: {m}"))
}

fn num_u32(v: &Value, field: &'static str) -> Result<u32, DataError> {
    v.get(field).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or(DataError::MissingField(field))
}

fn text(v: &Value, field: &str) -> String {
    v.get(field).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn safe_name(n: &str) -> bool {
    !n.is_empty() && !n.contains('/') && !n.contains('\\') && n != ".." && n != "."
}

fn read_event(e: &Value) -> Result<FrameEvent, DataError> {
    let frame = e.get("quadro").and_then(Value::as_u64).ok_or(DataError::MissingField("quadro"))? as usize;
    let event = match e.get("tipo").and_then(Value::as_str) {
        Some("som") => {
            Event::Sound { name: text(e, "nome"), sound: e.get("som").and_then(Value::as_str).map(str::to_owned) }
        }
        Some("fim") => Event::End,
        Some("parar") => Event::Stop,
        Some("remover") => Event::Remove,
        other => return Err(f(format!("unknown event {other:?}"))),
    };
    Ok(FrameEvent { frame, event })
}

impl FrameSheet {
    /// Reads `folha.json` (without opening the images). `folder` is where the pages are.
    pub fn read_metadata(folder: &Path, json_text: &str) -> Result<Self, DataError> {
        let v: Value = serde_json::from_str(json_text).map_err(|e| f(e.to_string()))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMAT) {
            return Err(f(format!("missing format {FORMAT}")));
        }
        let mut pages = Vec::new();
        for p in v.get("paginas").and_then(Value::as_array).ok_or(DataError::MissingField("paginas"))? {
            let base = text(p, "base");
            let mask = p.get("mascara").and_then(Value::as_str).map(str::to_owned);
            if !safe_name(&base) || mask.as_deref().is_some_and(|m| !safe_name(m)) {
                return Err(f(format!("invalid page name: {base:?}")));
            }
            pages.push(Page { base, mask, width: num_u32(p, "largura")?, height: num_u32(p, "altura")? });
        }
        let map_num = |field: &str| -> Vec<(u8, Value)> {
            v.get(field)
                .and_then(Value::as_object)
                .map(|o| o.iter().filter_map(|(k, x)| Some((k.parse::<u8>().ok()?, x.clone()))).collect())
                .unwrap_or_default()
        };
        let color_slots =
            map_num("casas_de_cor").into_iter().map(|(k, x)| (k, x.as_u64().unwrap_or(0) as u32)).collect();
        let mut mask_keys = BTreeMap::new();
        for (k, x) in map_num("chaves_da_mascara") {
            let c: Vec<u8> = x.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|n| n as u8).collect();
            if c.len() != 3 {
                return Err(f(format!("slot {k} key is not RGB")));
            }
            mask_keys.insert(k, [c[0], c[1], c[2]]);
        }
        let mut animations = Vec::new();
        for a in v.get("animacoes").and_then(Value::as_array).ok_or(DataError::MissingField("animacoes"))? {
            let (width, height) = (num_u32(a, "largura")?, num_u32(a, "altura")?);
            let name = text(a, "nome");
            let mut frames = Vec::new();
            for q in a.get("quadros").and_then(Value::as_array).ok_or(DataError::MissingField("quadros"))? {
                let n: Vec<u64> = q.as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
                if n.len() != 3 {
                    return Err(f(format!("{name}: frame is not [page, x, y]")));
                }
                let place = FramePlacement { page: n[0] as usize, x: n[1] as u32, y: n[2] as u32 };
                let page =
                    pages.get(place.page).ok_or_else(|| f(format!("{name}: page {} does not exist", place.page)))?;
                if u64::from(place.x) + u64::from(width) > u64::from(page.width)
                    || u64::from(place.y) + u64::from(height) > u64::from(page.height)
                {
                    return Err(f(format!("{name}: frame {} leaves the page", frames.len())));
                }
                frames.push(place);
            }
            if frames.is_empty() {
                return Err(f(format!("{name}: animation without frames")));
            }
            let anchor = a
                .get("ancora")
                .and_then(Value::as_array)
                .and_then(|p| Some((p.first()?.as_f64()?, p.get(1)?.as_f64()?)))
                .ok_or(DataError::MissingField("ancora"))?;
            let events = match a.get("eventos").and_then(Value::as_array) {
                Some(l) => l.iter().map(read_event).collect::<Result<Vec<_>, _>>()?,
                None => Vec::new(),
            };
            if let Some(e) = events.iter().find(|e| e.frame >= frames.len()) {
                return Err(f(format!("{name}: event on frame {} of {}", e.frame, frames.len())));
            }
            let mut attachments = BTreeMap::new();
            if let Some(o) = a.get("encaixes").and_then(Value::as_object) {
                for (slot, list) in o {
                    let l: Vec<Option<Attachment>> = list
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|e| {
                            let n: Vec<f64> = e.as_array()?.iter().filter_map(Value::as_f64).collect();
                            (n.len() == 6).then(|| Attachment { x: n[0], y: n[1], matrix: [n[2], n[3], n[4], n[5]] })
                        })
                        .collect();
                    if l.len() != frames.len() {
                        return Err(f(format!("{name}: attachment {slot} with {} frames", l.len())));
                    }
                    attachments.insert(slot.clone(), l);
                }
            }
            animations.push(SheetAnimation {
                action: text(a, "acao"),
                direction: text(a, "direcao"),
                layer: match a.get("camada").and_then(Value::as_str) {
                    Some("frente") => Some(Layer::Front),
                    Some("tras") => Some(Layer::Back),
                    _ => None,
                },
                width,
                height,
                anchor,
                anchor_checked: a.get("ancora_conferida").and_then(Value::as_bool).unwrap_or(false),
                frames,
                events,
                attachments,
                random: a.get("aleatorio").and_then(Value::as_bool).unwrap_or(false),
                number: a.get("numero").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()),
                name,
            });
        }
        Ok(FrameSheet {
            folder: folder.to_owned(),
            origin: text(&v, "origem"),
            zoom: num_u32(&v, "zoom")?,
            frames_per_second: v.get("quadros_por_segundo").and_then(Value::as_f64).unwrap_or(0.0),
            color_slots,
            mask_keys,
            pages,
            animations,
        })
    }

    /// Opens the folder and checks that each page exists and has the declared size (mask equal to base).
    pub fn open(folder: &Path) -> Result<Self, DataError> {
        let sheet = Self::read_metadata(folder, &std::fs::read_to_string(folder.join("folha.json"))?)?;
        for p in &sheet.pages {
            for file in std::iter::once(&p.base).chain(p.mask.as_ref()) {
                let t = png::size(&std::fs::read(folder.join(file))?)?;
                if t != (p.width, p.height) {
                    return Err(f(format!("{file} has {t:?}, declared {}x{}", p.width, p.height)));
                }
            }
        }
        Ok(sheet)
    }

    pub fn animation(&self, name: &str) -> Option<&SheetAnimation> {
        self.animations.iter().find(|a| a.name == name)
    }

    /// Reads page `n` (base and, if any, mask).
    pub fn page(&self, n: usize) -> Result<(Image, Option<Image>), DataError> {
        let p = self.pages.get(n).ok_or_else(|| f(format!("page {n} does not exist")))?;
        let base = png::read(&std::fs::read(self.folder.join(&p.base))?)?;
        let mask = match &p.mask {
            Some(m) => Some(png::read(&std::fs::read(self.folder.join(m))?)?),
            None => None,
        };
        Ok((base, mask))
    }

    /// Crops a frame from an already read page.
    pub fn frame(&self, page: &Image, animation: &SheetAnimation, i: usize) -> Option<Image> {
        let l = animation.frames.get(i)?;
        page.crop(l.x, l.y, animation.width, animation.height)
    }

    /// Color slot of a mask point (closest key color, tolerance of 96 in distance).
    pub fn point_slot(&self, rgba: [u8; 4]) -> Option<u8> {
        if rgba[3] < 128 {
            return None;
        }
        let dist = |c: &[u8; 3]| (0..3).map(|i| (i32::from(c[i]) - i32::from(rgba[i])).pow(2)).sum::<i32>();
        self.mask_keys.iter().map(|(k, c)| (dist(c), *k)).filter(|(d, _)| *d < 96 * 96).min().map(|(_, k)| k)
    }

    /// Sound events of an animation, in order.
    pub fn sounds(animation: &SheetAnimation) -> impl Iterator<Item = (usize, &str, Option<&str>)> {
        animation.events.iter().filter_map(|e| match &e.event {
            Event::Sound { name, sound } => Some((e.frame, name.as_str(), sound.as_deref())),
            _ => None,
        })
    }
}
