//! Screen layout (`leiaute-1`): the template of each screen of the original program's UI, as data — name, position,
//! size and kind of each component. Specification: `ESPECIFICACOES/10-interface-e-leiautes.md`.

use crate::error::DataError;
use serde_json::Value;

pub const FORMAT: &str = "leiaute-1";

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
            components.push(LayoutComponent {
                name: c.get("nome").and_then(Value::as_str).map(str::to_owned),
                depth: c.get("profundidade").and_then(Value::as_u64).map_or(0, |n| n as u32),
                kind: c.get("tipo").and_then(Value::as_str).unwrap_or("forma").to_owned(),
                x: num(c, "x"),
                y: num(c, "y"),
                width: num(c, "largura"),
                height: num(c, "altura"),
                bounds,
            });
        }
        Ok(Layout { screen: v.get("tela").and_then(Value::as_str).unwrap_or_default().to_owned(), components })
    }

    pub fn component(&self, name: &str) -> Option<&LayoutComponent> {
        self.components.iter().find(|c| c.name.as_deref() == Some(name))
    }
}
