//! Glyph atlas of one font at one size (`fonte-1`): the fonts the original program embeds, drawn once per size by the
//! author's converter. Specification: `ESPECIFICACOES/16-interface-do-pacote.md` §6.

use crate::error::DataError;
use crate::png::Image;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

pub const FORMAT: &str = "fonte-1";

/// Where a glyph is on the page and how it sits on the line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// From the pen (left, top of the line) to the glyph corner.
    pub dx: f32,
    pub dy: f32,
    /// How far the pen moves.
    pub advance: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontAtlas {
    pub size: u16,
    /// Line height and distance from the top of the line to the baseline, in pixels.
    pub line: f32,
    pub ascent: f32,
    pub glyphs: HashMap<char, Glyph>,
    /// White glyphs; the alpha channel is the coverage.
    pub page: Image,
}

impl FontAtlas {
    /// Opens `<folder>/<name>-<size>.json` and its page.
    pub fn open(folder: &Path, name: &str, size: u16) -> Result<Self, DataError> {
        let text = std::fs::read_to_string(folder.join(format!("{name}-{size}.json")))?;
        let v: Value = serde_json::from_str(&text).map_err(|e| DataError::Format(format!("font: {e}")))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMAT) {
            return Err(DataError::Format(format!("font: missing format {FORMAT}")));
        }
        let page_name = v.get("pagina").and_then(Value::as_str).ok_or(DataError::MissingField("pagina"))?;
        let page = crate::png::read(&std::fs::read(folder.join(page_name))?)?;
        let num = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let mut glyphs = HashMap::new();
        for (k, g) in v.get("glifos").and_then(Value::as_object).ok_or(DataError::MissingField("glifos"))? {
            let n: Vec<f64> = g.as_array().map(|l| l.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
            let (Some(c), 7) = (k.parse::<u32>().ok().and_then(char::from_u32), n.len()) else { continue };
            glyphs.insert(
                c,
                Glyph {
                    x: n[0] as u32,
                    y: n[1] as u32,
                    width: n[2] as u32,
                    height: n[3] as u32,
                    dx: n[4] as f32,
                    dy: n[5] as f32,
                    advance: n[6] as f32,
                },
            );
        }
        Ok(FontAtlas { size, line: num("linha"), ascent: num("subida"), glyphs, page })
    }

    /// Glyph of the character (`?` for what the font lacks).
    pub fn glyph(&self, c: char) -> Option<&Glyph> {
        self.glyphs.get(&c).or_else(|| self.glyphs.get(&'?'))
    }

    /// Width of the text on one line, in pixels.
    pub fn width(&self, t: &str) -> f32 {
        t.chars().filter_map(|c| self.glyph(c)).map(|g| g.advance).sum()
    }
}
