//! Spell effects on the map (family `efeito-1`, `ESPECIFICACOES/09-efeitos.md` and `16-interface-do-pacote.md` §5):
//! when a spell is cast (`GA;300`), the animation number the server sends opens the sheet `feiticos/<n>` and its
//! `efeito.json`; the effect plays once, by the clock, with its frame events (sounds, end, remove).
//!
//! Placement by behavior (**to be checked** with the original): a `linha_do_tempo` effect plays on the target cell; an
//! `orientado` one plays on the target cell (destination input) or the caster's cell (origin only), turned towards the
//! target by the nearest quarter turn when it takes an angle; a `particulas` effect plays its root animation on the
//! target (its particles need their own executor, not done). The effect ends at its `fim`/`remover` event or after its
//! last frame.

use crate::animation::{Animator, Trigger};
use crate::resources::{Resources, SheetId};
use crate::scene::{layer, DrawOrder, Drawing, Scene};
use crate::sound::SoundDirector;
use crate::state::{GameState, Output};
use retro_data::effect::{Behavior, Effect, Input};

/// Longest an effect may play, whatever its sheet says.
pub const MAX_EFFECT_MS: u64 = 5_000;

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveEffect {
    pub spell: u32,
    /// Spell animation number (`feiticos/<n>`); 0 = none.
    pub animation: u32,
    pub from: i32,
    pub to: i32,
    pub animator: Animator,
    pub start_ms: u64,
    pub done: bool,
}

impl ActiveEffect {
    pub fn new(spell: u32, animation: u32, from: i32, to: i32, now_ms: u64) -> Self {
        ActiveEffect {
            spell,
            animation,
            from,
            to,
            animator: Animator::new(now_ms, false),
            start_ms: now_ms,
            done: false,
        }
    }
}

/// Sheet, animation index and behavior of an effect.
fn open(rec: &mut Resources, n: u32) -> Option<(SheetId, usize, Option<Effect>)> {
    if n == 0 {
        return None;
    }
    let folder = format!("feiticos/{n}");
    let sheet = rec.sheet_at(&folder)?;
    let f = rec.sheet(sheet);
    let anim = f.animations.iter().position(|a| a.name == "raiz").unwrap_or(0);
    let effect =
        std::fs::read_to_string(rec.root.join(&folder).join("efeito.json")).ok().and_then(|t| Effect::read(&t).ok());
    Some((sheet, anim, effect))
}

/// Advances the effects: sounds of their frames, end. Effects without a sheet in the pack end at once.
pub fn advance(
    effects: &mut Vec<ActiveEffect>,
    rec: &mut Resources,
    sound: &mut SoundDirector,
    now_ms: u64,
) -> Vec<Output> {
    let mut out = Vec::new();
    for e in effects.iter_mut() {
        let Some((sheet, anim, _)) = open(rec, e.animation) else {
            e.done = true;
            continue;
        };
        let (a, fps) = {
            let f = rec.sheet(sheet);
            (f.animations[anim].clone(), if f.frames_per_second > 0.0 { f.frames_per_second } else { 12.0 })
        };
        for t in e.animator.advance(&a, fps, now_ms) {
            match t {
                Trigger::Sound { name, sound: id } => {
                    if let Some(c) = sound.effect(rec, id.as_deref(), &name) {
                        out.push(Output::Sound(c));
                    }
                }
                Trigger::End | Trigger::Remove => e.done = true,
                Trigger::Stop => {}
            }
        }
        if now_ms.saturating_sub(e.start_ms) > MAX_EFFECT_MS {
            e.done = true;
        }
    }
    effects.retain(|e| !e.done);
    out
}

/// Quarter turns (clockwise) from the caster to the target, on the screen.
fn quarter_turns(game: &GameState, from: i32, to: i32) -> u8 {
    let Some(m) = &game.map else { return 0 };
    let (a, b) = (m.grid.center(from), m.grid.center(to));
    let angle = (b.1 - a.1).atan2(b.0 - a.0); // 0 = right, clockwise with y down
    (((angle / std::f32::consts::FRAC_PI_2).round() as i32).rem_euclid(4)) as u8
}

/// Draws the effects playing, over the world.
pub fn draw(c: &mut Scene, rec: &mut Resources, game: &GameState) {
    let Some(m) = &game.map else { return };
    for e in &game.effects {
        let Some((sheet, anim, effect)) = open(rec, e.animation) else { continue };
        let (a, fps) = {
            let f = rec.sheet(sheet);
            (f.animations[anim].clone(), if f.frames_per_second > 0.0 { f.frames_per_second } else { 12.0 })
        };
        let frame = e.animator.frame(&a, fps, game.now_ms);
        let Some(mut p) = rec.piece(sheet, anim, frame) else { continue };
        let (behavior, inputs) = effect.map_or((Behavior::Timeline, Vec::new()), |x| (x.behavior, x.inputs));
        let on_caster =
            behavior == Behavior::Oriented && inputs.contains(&Input::Origin) && !inputs.contains(&Input::Destination);
        let cell = if on_caster { e.from } else { e.to };
        let (x, y) = m.grid.center(cell);
        p.x = x;
        p.y = y;
        if behavior == Behavior::Oriented
            && (inputs.contains(&Input::Angle)
                || inputs.contains(&Input::ComputedAngle)
                || inputs.contains(&Input::Rotation))
        {
            p.rotation = quarter_turns(game, e.from, e.to);
        }
        c.push(DrawOrder { layer: layer::OVERLAY, depth: i64::from(cell) }, Drawing::Piece(p));
    }
}
