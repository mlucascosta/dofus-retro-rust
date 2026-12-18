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

/// The buff of the sacrifice and the one of the return of spell (spec 43 R18).
const SACRIFICE_BUFF: u32 = 765;
const RETURN_BUFF: u32 = 106;

/// The spells of poison, which the return of spell never sends back (spec 43 R18).
fn is_poison(spell: u32) -> bool {
    matches!(spell, 66 | 164 | 71 | 196 | 219 | 181 | 200)
}

impl Fight {
    /// The buffs of effect `effect` held by `id`.
    fn held(&self, id: i64, effect: u32) -> Vec<Buff> {
        self.fighters
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.buffs.iter().filter(|b| b.effect == effect).cloned().collect())
            .unwrap_or_default()
    }

    /// The target after the sacrifice (765), and the cell-trade messages (spec 43 R18). Effect 82 rolls on this target,
    /// before the return of spell.
    pub(super) fn sacrifice_target(&mut self, target: i64, n: u32) -> (i64, Vec<ServerMessage>) {
        let Some(sacrificed) = self.held(target, SACRIFICE_BUFF).iter().find(|b| b.turns > 0).map(|b| b.caster) else {
            return (target, Vec::new());
        };
        if !self.alive(sacrificed) {
            return (target, Vec::new());
        }
        let out = self.sacrifice_swap(sacrificed, target, n);
        (sacrificed, out)
    }

    /// The target after the return of spell (106), and its `GA;106` (spec 43 R18). The effects 85 to 89 roll on this
    /// target. A poison spell is never sent back.
    pub(super) fn spell_return_target(&mut self, caster: i64, target: i64, spell: u32) -> (i64, Vec<ServerMessage>) {
        if is_poison(spell) {
            return (target, Vec::new());
        }
        let buffs = self.held(target, RETURN_BUFF);
        let sum: i64 = buffs.iter().map(|b| b.value).sum();
        if buffs.iter().any(|b| b.turns > 0) && sum >= i64::from(self.cast_level.max(1)) {
            let out = vec![ServerMessage::GameAction {
                action: None,
                kind: 106,
                fields: vec![target.to_string(), format!("{target},1")],
            }];
            return (caster, out);
        }
        (target, Vec::new())
    }

    /// The target a damage branch really hits (spec 43 R18): the sacrifice (765) gives it to the one that put the buff,
    /// then the return of spell (106) gives it back to the caster. `spell_return` is false for the branches without the
    /// return. Returns the final target and the messages (the cell trade and `GA;106`).
    pub(super) fn redirect_target(
        &mut self,
        caster: i64,
        target: i64,
        spell: u32,
        spell_return: bool,
        n: u32,
    ) -> (i64, Vec<ServerMessage>) {
        let (target, mut out) = self.sacrifice_target(target, n);
        if spell_return {
            let (target, returned) = self.spell_return_target(caster, target, spell);
            out.extend(returned);
            return (target, out);
        }
        (target, out)
    }

    /// The cell trade of the sacrifice: the sacrificer and the target swap cells, unless one of them carries or is carried.
    fn sacrifice_swap(&mut self, sacrificer: i64, target: i64, n: u32) -> Vec<ServerMessage> {
        let linked = |s: &Self, id: i64| {
            s.fighters.iter().any(|f| f.id == id && (f.carrying.is_some() || f.carried_by.is_some()))
        };
        if linked(self, sacrificer) || linked(self, target) {
            return Vec::new();
        }
        let (from, to) = (self.cell_of(sacrificer), self.cell_of(target));
        if let Some(f) = self.fighter_mut(sacrificer) {
            f.cell = to;
        }
        if let Some(f) = self.fighter_mut(target) {
            f.cell = from;
        }
        vec![
            game(Some(n), FightAction::Displace { kind: 4, actor: target, target, cell: CellId(from as u16) }),
            game(
                Some(n),
                FightAction::Displace { kind: 4, actor: sacrificer, target: sacrificer, cell: CellId(to as u16) },
            ),
        ]
    }

    /// Effects 85 to 89 and 671 with 0 turns (spec 43 R15): damage of a percent of the caster's life on `target`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn percent_life_damage(
        &mut self,
        grid: Option<&Grid>,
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
        if self.fighters.iter().all(|f| f.id != target) {
            return Vec::new();
        }
        let to_character = self.counts_as_character(target);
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
        val = formulas::reduce_by_percent(val, stats.get(164));
        let (val, mut out) = self.on_hit_from(grid, element, caster, target, seed, n, spell, val.max(0));
        let taken = self.take_life(target, val);
        out.extend(self.life_tree(caster, target, taken, n));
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
            return targets.iter().flat_map(|&t| self.dormant_buff(caster, t, e, spell)).collect();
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

    /// The maximum life of `id` without the vitality buffs and without the erosion (spec 43 R17): what the game calls its
    /// base maximum life. A clone has the one of its summoner.
    pub(super) fn base_max_life(&self, id: i64) -> i64 {
        let Some(f) = self.fighters.iter().find(|f| f.id == id) else { return 0 };
        if f.clone {
            if let Some(owner) = f.summoner {
                return self.base_max_life(owner);
            }
        }
        let vitality: i64 = f.buffs.iter().filter(|b| b.effect == VITALITY_BUFF).map(|b| b.value).sum();
        f.max_life - vitality + self.eroded.get(&id).copied().unwrap_or(0)
    }

    /// Effect 672 (spec 43 R17): the punishment. One draw for all the targets; the damage depends on the caster's base
    /// maximum life and on how much life it has left (most with half of it), and takes the neutral resistance and the 105
    /// reduction of each target, with no armour.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn punishment_damage(
        &mut self,
        grid: &Grid,
        caster: i64,
        targets: &[i64],
        e: &Effect,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let jet = self.on_hit_jet(caster, i64::MIN, e, roll(seed, 0x0672_0000));
        let value = jet as f64 / 100.0;
        let base = self.base_max_life(caster) as f64;
        let (life, max_life) = self.fighters.iter().find(|f| f.id == caster).map_or((0, 0), |f| (f.life, f.max_life));
        let left = life as f64 / max_life as f64;
        let cosine = (2.0 * std::f64::consts::PI * (left - 0.5)).cos();
        let rate = (cosine + 1.0).powi(2) / 4.0;
        let damage = (rate * (value * base)) as i64;
        let mut out = Vec::new();
        for &target in targets {
            let (target, redirect) = self.redirect_target(caster, target, spell, true, n);
            out.extend(redirect);
            let (mut dmg, hooks) =
                self.on_hit_from(Some(grid), Element::Neutral, caster, target, seed, n, spell, damage);
            out.extend(hooks);
            let neutral = self.total_stats(target).effect(214);
            // Outside -2..=2 the percent applies with its sign, so a negative resistance raises the damage (spec 43 R17).
            if !(-2..=2).contains(&neutral) {
                dmg -= dmg * neutral / 100;
            }
            let reduction = self
                .fighters
                .iter()
                .find(|f| f.id == target)
                .and_then(|f| f.buffs.iter().find(|b| b.effect == 105 && b.turns > 0));
            if let Some(b) = reduction.filter(|_| !matches!(spell, 66 | 71 | 196 | 213 | 181 | 200)) {
                let value = b.value;
                out.push(ServerMessage::GameAction {
                    action: None,
                    kind: 105,
                    fields: vec![caster.to_string(), format!("{target},{value}")],
                });
                dmg = (dmg - value).max(0);
            }
            let taken = self.take_life(target, dmg);
            out.push(life_with_element(caster, target, &(-taken).to_string()));
            out.extend(self.free_dead_carriers(n));
        }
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
            return self.dormant_buff(caster, caster, e, spell);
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
