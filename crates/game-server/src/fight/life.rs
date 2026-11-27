//! The damage effects outside 91 to 100 that fire the buffs of damage received (spec 43 R15): the percent-of-life damage
//! (85 to 89, 671), the gift of life (90) and the damage to the caster (109).

use super::*;

/// Percent and fixed resistance of an element (the game's ids), and the same two against a character.
fn resistance_ids(element: Element) -> ((u32, u32), (u32, u32)) {
    let (percent, fixed) = match element {
        Element::Earth => (210, 242),
        Element::Water => (211, 243),
        Element::Air => (212, 244),
        Element::Fire => (213, 240),
        Element::Neutral => (214, 241),
    };
    ((percent, fixed), (percent + 40, fixed + 20))
}

/// A `GA;100` that carries the element number after the amount, as the game writes it for these effects.
fn life_with_element(caster: i64, target: i64, text: &str) -> ServerMessage {
    ServerMessage::GameAction {
        action: None,
        kind: 100,
        fields: vec![caster.to_string(), format!("{target},{text},0")],
    }
}

impl Fight {
    /// Effects 85 to 89 and 671 with 0 turns (spec 43 R15): damage of a percent of the caster's life on `target`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn percent_life_damage(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        if e.turns > 0 {
            return Vec::new();
        }
        let element = match e.id {
            85 => Element::Water,
            86 => Element::Earth,
            87 => Element::Air,
            88 => Element::Fire,
            _ => Element::Neutral,
        };
        let Some(to) = self.fighters.iter().find(|f| f.id == target) else { return Vec::new() };
        let to_character = to.team == 0 && to.summoner.is_none();
        let ((rp, rf), (rp_character, rf_character)) = resistance_ids(element);
        let stats = self.total_stats(target);
        let (mut percent, mut fixed) = (stats.effect(rp), stats.effect(rf));
        if to_character {
            percent += stats.effect(rp_character);
            fixed += stats.effect(rf_character);
        }
        let jet = self.on_hit_jet(caster, target, e, roll(seed, 0x0085_0000));
        let life = self.fighters.iter().find(|f| f.id == caster).map_or(0, |f| f.life);
        let mut val = life / 100 * jet - fixed;
        val -= ((val as f32) / 100.0) as i64 * percent;
        let (val, mut out) = self.on_hit_buffs(caster, target, seed, n, spell, val.max(0));
        let taken = self.take_life(target, val);
        if e.id == 671 {
            out.push(life_with_element(caster, target, &(-taken).to_string()));
        } else {
            out.push(game(Some(n), FightAction::Life { source: caster, target, delta: -taken }));
        }
        out.extend(self.free_dead_carriers(n));
        out
    }

    /// Effect 90 with 0 turns (spec 43 R15): the caster gives life. It acts once, even without a target.
    pub(super) fn donate_life(
        &mut self,
        caster: i64,
        targets: &[i64],
        e: &Effect,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        if e.turns > 0 {
            return Vec::new();
        }
        let jet = self.on_hit_jet(caster, i64::MIN, e, roll(seed, 0x0090_0000));
        let life = self.fighters.iter().find(|f| f.id == caster).map_or(0, |f| f.life);
        let mut val = jet * (life / 100);
        let (damage, mut out) = self.on_hit_buffs(caster, caster, seed, n, spell, val);
        let taken = self.take_life(caster, damage);
        out.push(life_with_element(caster, caster, &(-taken).to_string()));
        for &t in targets {
            val = val.min(self.missing_life(t));
            if let Some(f) = self.fighter_mut(t) {
                f.life = (f.life + val).min(f.max_life);
            }
            out.push(ServerMessage::GameAction {
                action: None,
                kind: 100,
                fields: vec![caster.to_string(), format!("{t},+{val}")],
            });
        }
        out.extend(self.free_dead_carriers(n));
        out
    }

    /// Effect 109 with 0 turns (spec 43 R15): fixed neutral damage on the caster itself.
    pub(super) fn self_damage(
        &mut self,
        caster: i64,
        e: &Effect,
        roll_value: i64,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        if e.turns > 0 {
            return Vec::new();
        }
        let (raw, _) = self.damage_before_hit(caster, caster, e.id, roll_value);
        let (raw, mut out) = self.on_hit_buffs(caster, caster, seed, n, spell, raw);
        let taken = self.take_life(caster, raw);
        out.push(life_with_element(caster, caster, &(-taken).to_string()));
        out.extend(self.free_dead_carriers(n));
        out
    }
}

#[cfg(test)]
mod tests;
