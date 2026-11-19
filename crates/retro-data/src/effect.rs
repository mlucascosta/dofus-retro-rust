//! Effects (spells, auras, cinematics): `efeito.json` next to the sheet, with the behavior kind read from the code of
//! the original file. Specification: `ESPECIFICACOES/09-efeitos.md`.

use crate::error::DataError;
use serde_json::Value;

pub const FORMAT: &str = "efeito-1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Behavior {
    /// Only frames, sounds and end: the sheet is enough.
    Timeline,
    /// Uses origin, destination, angle or level given by the game: the sheet is enough, the engine places and rotates.
    Oriented,
    /// Creates clips, rolls numbers or runs code every frame: needs its own executor in the engine.
    Particles,
}

/// What the effect receives from the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Origin,
    Destination,
    Angle,
    ComputedAngle,
    Level,
    Rotation,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub behavior: Behavior,
    pub inputs: Vec<Input>,
    /// Hints read from the code (`onEnterFrame`, `attachMovie`, `aleatorio`, `duplica_clipe`, `relogio`, `Math`...).
    pub hints: Vec<String>,
    /// Names of animations of the same sheet that the code creates at run time.
    pub created_clips: Vec<String>,
    pub needs_engine: bool,
    pub duration_frames: u32,
}

impl Effect {
    pub fn read(text: &str) -> Result<Self, DataError> {
        let v: Value = serde_json::from_str(text).map_err(|e| DataError::Format(format!("effect: {e}")))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMAT) {
            return Err(DataError::Format(format!("effect: missing format {FORMAT}")));
        }
        let list = |c: &str| -> Vec<String> {
            v.get(c)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        };
        let behavior = match v.get("tipo").and_then(Value::as_str) {
            Some("linha_do_tempo") => Behavior::Timeline,
            Some("orientado") => Behavior::Oriented,
            Some("particulas") => Behavior::Particles,
            t => return Err(DataError::Format(format!("effect: kind {t:?}"))),
        };
        let inputs = list("entradas")
            .iter()
            .map(|e| match e.as_str() {
                "origem" => Ok(Input::Origin),
                "destino" => Ok(Input::Destination),
                "angulo" => Ok(Input::Angle),
                "angulo_calculado" => Ok(Input::ComputedAngle),
                "nivel" => Ok(Input::Level),
                "rotacao" => Ok(Input::Rotation),
                o => Err(DataError::Format(format!("effect: input {o:?}"))),
            })
            .collect::<Result<_, _>>()?;
        let needs_engine = v.get("precisa_do_motor").and_then(Value::as_bool).unwrap_or(behavior != Behavior::Timeline);
        Ok(Effect {
            behavior,
            inputs,
            hints: list("sinais"),
            created_clips: list("clipes_criados"),
            needs_engine,
            duration_frames: v
                .get("duracao_quadros")
                .and_then(Value::as_u64)
                .map_or(1, |n| n.min(u64::from(u32::MAX)) as u32),
        })
    }
}
