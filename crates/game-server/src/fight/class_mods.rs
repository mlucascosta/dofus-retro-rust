//! What the worn class pieces change in the spells of the character (spec 50, T227): the object effects 281 to 291, each
//! with a spell and a value. The game keeps one change per spell and reads it where the spell is checked and cast.

use super::*;

/// The object effects, by what they change in the spell: the most range, the range that the character's range changes, the
/// damage and the heal rolled, the AP, the wait between casts, the critical rate, the line of fire, the sight, the casts per
/// turn and per target.
pub(super) const CLASS_RANGE: u32 = 281;
pub(super) const CLASS_MODIFIABLE_RANGE: u32 = 282;
pub(super) const CLASS_DAMAGE: u32 = 283;
pub(super) const CLASS_HEAL: u32 = 284;
pub(super) const CLASS_AP: u32 = 285;
pub(super) const CLASS_COOLDOWN: u32 = 286;
pub(super) const CLASS_CRITICAL: u32 = 287;
pub(super) const CLASS_LINE: u32 = 288;
pub(super) const CLASS_SIGHT: u32 = 289;
pub(super) const CLASS_PER_TURN: u32 = 290;
pub(super) const CLASS_PER_TARGET: u32 = 291;

impl Fight {
    /// The value of the change of kind `effect` that `caster` has for `spell`; 0 when its change for the spell is of
    /// another kind or it has none.
    pub(super) fn class_mod(&self, caster: i64, spell: u32, effect: u32) -> i64 {
        self.class_mods
            .get(&caster)
            .and_then(|mods| mods.iter().find(|m| m.spell == spell))
            .filter(|m| m.effect == effect)
            .map_or(0, |m| m.value)
    }

    /// The level `caster` casts: `level` with the change of its worn class pieces for `spell`.
    pub(super) fn modified_level(&self, caster: i64, spell: u32, level: &SpellLevel) -> SpellLevel {
        let change = |effect: u32| self.class_mod(caster, spell, effect);
        let mut level = level.clone();
        level.ap = (level.ap - change(CLASS_AP)).max(0);
        level.max_range = level.max_range.saturating_add(i32::try_from(change(CLASS_RANGE)).unwrap_or(0));
        level.modifiable_range |= change(CLASS_MODIFIABLE_RANGE) == 1;
        level.line_only &= change(CLASS_LINE) != 1;
        level.line_of_sight &= change(CLASS_SIGHT) == 0;
        level.cooldown = u32::try_from(i64::from(level.cooldown) - change(CLASS_COOLDOWN)).unwrap_or(0);
        level.per_turn = u32::try_from(i64::from(level.per_turn) + change(CLASS_PER_TURN)).unwrap_or(0);
        level.per_target = u32::try_from(i64::from(level.per_target) + change(CLASS_PER_TARGET)).unwrap_or(0);
        // the damage and the heal rolled grow by the value, in the normal effects and in the critical ones
        let (damage, heal) = (change(CLASS_DAMAGE), change(CLASS_HEAL));
        let raise = |effects: &mut Vec<Effect>| {
            for e in effects {
                let by = match e.id {
                    91..=100 => damage,
                    108 => heal,
                    _ => 0,
                };
                e.min += by;
                e.max += by;
                if let Some(dice) = e.dice.as_mut() {
                    dice.add += by;
                }
            }
        };
        raise(&mut level.effects);
        raise(&mut level.outcome.critical_effects);
        level
    }
}

#[cfg(test)]
mod tests;
