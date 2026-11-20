//! Screen layout (`leiaute-1`): the template of each screen of the original program's UI, as data — name, position,
//! size and kind of each component, the values the program sets on it when it is created (skins, icon, style), its
//! color transform and the art that draws it. Also the style table (`estilos-1`): colors, sizes and alignment of each
//! named style. Specification: `ESPECIFICACOES/10-interface-e-leiautes.md`.

use crate::error::DataError;
use serde_json::Value;
use std::collections::BTreeMap;

pub const FORMAT: &str = "leiaute-1";
pub const STYLES_FORMAT: &str = "estilos-1";

/// A component parameter or style field: text, number or flag (lists and objects are kept as text).
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Text(String),
    Number(f64),
    Flag(bool),
}

impl Param {
    fn from_json(v: &Value) -> Option<Param> {
        match v {
            Value::String(s) => Some(Param::Text(s.clone())),
            Value::Number(n) => n.as_f64().map(Param::Number),
            Value::Bool(b) => Some(Param::Flag(*b)),
            Value::Null => None,
            o => Some(Param::Text(o.to_string())),
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Param::Text(s) => Some(s),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Param::Number(n) => Some(*n),
            _ => None,
        }
    }
}

/// Flash color transform: each channel becomes `channel × mult + add` (mult 1 and add 0 = unchanged).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorTransform {
    /// Red, green, blue, alpha.
    pub mult: [f32; 4],
    /// Red, green, blue, alpha, from −255 to 255.
    pub add: [f32; 4],
}

impl ColorTransform {
    pub const IDENTITY: ColorTransform = ColorTransform { mult: [1.0; 4], add: [0.0; 4] };

    /// `self` applied first, then `outer`.
    pub fn then(&self, outer: &ColorTransform) -> ColorTransform {
        let mut r = ColorTransform::IDENTITY;
        for i in 0..4 {
            r.mult[i] = self.mult[i] * outer.mult[i];
            r.add[i] = self.add[i] * outer.mult[i] + outer.add[i];
        }
        r
    }

    pub fn apply(&self, c: [u8; 4]) -> [u8; 4] {
        let ch = |i: usize| (f32::from(c[i]) * self.mult[i] + self.add[i]).round().clamp(0.0, 255.0) as u8;
        [ch(0), ch(1), ch(2), ch(3)]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutComponent {
    /// Instance name (as the program calls it), if any.
    pub name: Option<String>,
    pub depth: u32,
    /// Kind: exported symbol name (e.g. a button component) or `clipe`, `forma`, `texto`, `texto_editavel`.
    pub kind: String,
    /// Position of the component origin, in screen pixels.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Box taken on screen (x0, y0, x1, y1), if the component has a drawing.
    pub bounds: Option<[f64; 4]>,
    /// Symbol number in the original program (identifies the art; not shown).
    pub symbol: u32,
    /// Horizontal and vertical scale of the placement (negative = flipped).
    pub scale: [f64; 2],
    /// Skew terms of the placement matrix (`b`, `c`); zero when it is a plain scale.
    pub skew: [f64; 2],
    /// Size of a component of the UI library (its base box × the scale), when it is one.
    pub size: Option<[f64; 2]>,
    /// Values the program sets on the component when it is created (skin names, icon, style, label...).
    pub params: BTreeMap<String, Param>,
    /// Color transform of the placement.
    pub color: Option<ColorTransform>,
    /// Name of the animation in the program art sheet that draws this piece (static pieces: shapes, clips, texts).
    pub art: Option<String>,
    /// When this component is a mask: the last depth it clips (components from the next depth up to this one only
    /// show inside the mask box; the mask itself is not drawn).
    pub mask_until: Option<u32>,
}

impl LayoutComponent {
    pub fn param(&self, k: &str) -> Option<&Param> {
        self.params.get(k)
    }

    /// Text parameter, ignoring empty values.
    pub fn text_param(&self, k: &str) -> Option<&str> {
        self.params.get(k).and_then(Param::text).filter(|s| !s.is_empty() && *s != "\"\"")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub screen: String,
    pub components: Vec<LayoutComponent>,
}

impl Layout {
    pub fn read(text: &str) -> Result<Self, DataError> {
        let v: Value = serde_json::from_str(text).map_err(|e| DataError::Format(format!("layout: {e}")))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMAT) {
            return Err(DataError::Format(format!("layout: missing format {FORMAT}")));
        }
        let num = |o: &Value, c: &str| o.get(c).and_then(Value::as_f64).unwrap_or(0.0);
        let mut components = Vec::new();
        for c in v.get("componentes").and_then(Value::as_array).ok_or(DataError::MissingField("componentes"))? {
            let bounds = c.get("caixa").and_then(Value::as_array).and_then(|l| {
                let n: Vec<f64> = l.iter().filter_map(Value::as_f64).collect();
                (n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
            });
            let pair = |k: &str, d: [f64; 2]| {
                c.get(k).and_then(Value::as_array).map(|l| {
                    [
                        l.first().and_then(Value::as_f64).unwrap_or(d[0]),
                        l.get(1).and_then(Value::as_f64).unwrap_or(d[1]),
                    ]
                })
            };
            let color = c.get("cor").and_then(Value::as_array).and_then(|l| {
                let n: Vec<f32> = l.iter().filter_map(Value::as_f64).map(|x| x as f32).collect();
                (n.len() == 8).then(|| ColorTransform { mult: [n[0], n[1], n[2], n[3]], add: [n[4], n[5], n[6], n[7]] })
            });
            components.push(LayoutComponent {
                name: c.get("nome").and_then(Value::as_str).map(str::to_owned),
                depth: c.get("profundidade").and_then(Value::as_u64).map_or(0, |n| n as u32),
                kind: c.get("tipo").and_then(Value::as_str).unwrap_or("forma").to_owned(),
                x: num(c, "x"),
                y: num(c, "y"),
                width: num(c, "largura"),
                height: num(c, "altura"),
                bounds,
                symbol: c.get("simbolo").and_then(Value::as_u64).map_or(0, |n| n as u32),
                scale: pair("escala", [1.0, 1.0]).unwrap_or([1.0, 1.0]),
                skew: pair("giro", [0.0, 0.0]).unwrap_or([0.0, 0.0]),
                size: c.get("tamanho").filter(|v| !v.is_null()).and(pair("tamanho", [0.0, 0.0])),
                params: c
                    .get("parametros")
                    .and_then(Value::as_object)
                    .map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), Param::from_json(v)?))).collect())
                    .unwrap_or_default(),
                color,
                art: c.get("arte").and_then(Value::as_str).map(str::to_owned),
                mask_until: c.get("mascara_ate").and_then(Value::as_u64).map(|n| n as u32),
            });
        }
        Ok(Layout { screen: v.get("tela").and_then(Value::as_str).unwrap_or_default().to_owned(), components })
    }

    pub fn component(&self, name: &str) -> Option<&LayoutComponent> {
        self.components.iter().find(|c| c.name.as_deref() == Some(name))
    }
}

/// One named style: its fields (`labelcolor`, `labelsize`, `labelalign`, `bgcolor`, `backgroundcolor`...).
pub type Style = BTreeMap<String, Param>;

/// Style table of the program (`estilos.json`, format `estilos-1`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Styles {
    pub styles: BTreeMap<String, Style>,
}

impl Styles {
    pub fn read(text: &str) -> Result<Self, DataError> {
        let v: Value = serde_json::from_str(text).map_err(|e| DataError::Format(format!("styles: {e}")))?;
        if v.get("formato").and_then(Value::as_str) != Some(STYLES_FORMAT) {
            return Err(DataError::Format(format!("styles: missing format {STYLES_FORMAT}")));
        }
        let styles = v
            .get("estilos")
            .and_then(Value::as_object)
            .ok_or(DataError::MissingField("estilos"))?
            .iter()
            .filter_map(|(k, s)| {
                let fields =
                    s.as_object()?.iter().filter_map(|(f, x)| Some((f.clone(), Param::from_json(x)?))).collect();
                Some((k.clone(), fields))
            })
            .collect();
        Ok(Styles { styles })
    }

    pub fn get(&self, name: &str) -> Option<&Style> {
        self.styles.get(name)
    }

    /// A numeric field of a style, as an RGB color (0xRRGGBB); negative numbers mean "none".
    pub fn color(&self, name: &str, field: &str) -> Option<u32> {
        let n = self.get(name)?.get(field)?.number()?;
        (n >= 0.0).then_some(n as u32 & 0xFF_FFFF)
    }
}
