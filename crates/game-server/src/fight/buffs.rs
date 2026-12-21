//! Buffs: the over-time and reacting buffs, the point steals, the stats and the buff clock of the turn.

use super::*;

/// One turn off a buff, as the game counts it: only a buff with turns left loses one, so a buff of 0 turns (a line with
/// no duration, put on a player) goes at the end of the turn it was held through and a buff of -1 turns never goes.
fn count_down(b: &mut Buff) {
    if b.turns > 0 {
        b.turns -= 1;
    }
}

/// Keeps the buffs of `f` that `keep` accepts (it may count their turns down). A vitality buff that goes takes its value off
/// the life and the maximum life again, as the game reads them (is the raw life plus the buff).
/// The states that dropped 950 buffs take off come back as (state, caster of the buff): the state goes with its buff
/// (spec 47 §5). The caller sends their packets.
pub(super) fn drop_buffs(f: &mut Fighter, mut keep: impl FnMut(&mut Buff) -> bool) -> Vec<(i64, i64)> {
    let mut vitality = 0;
    let mut lapsed = Vec::new();
    f.buffs.retain_mut(|b| {
        let kept = keep(b);
        if !kept && b.effect == VITALITY_BUFF {
            vitality += b.value;
        }
        if !kept {
            if let Some(state) = b.state {
                lapsed.push((state, b.caster));
            }
        }
        kept
    });
    for (state, _) in &lapsed {
        f.states.remove(state);
    }
    f.life -= vitality;
    f.max_life -= vitality;
    lapsed
}

/// The turns a `GIE` packet announces for a buff stored with `stored` turns (after the buff is
/// stored: the game takes one turn off for a spell of the list 1, 4, 5, 6, 7, 14, 18, 20 cast on someone else,
/// and then, unless the effect is 950 or the spell 446, for a spell 101, 114 or 170 one turn off when it is not 0, and
/// for any other spell one turn off when the caster is the holder). Specification: `42-formulas.md`, R7-G1.
pub(super) fn local_buff_turns(stored: i32, holder: i64, caster: i64, effect: u32, spell: u32) -> i32 {
    let mut turns = stored;
    if holder != caster && SHIELD_SPELLS.contains(&spell) {
        turns -= 1;
    }
    if effect != 950 && spell != 446 {
        if matches!(spell, 101 | 114 | 170) {
            if turns != 0 {
                turns -= 1;
            }
        } else if holder == caster {
            turns -= 1;
        }
    }
    turns
}

impl Fight {
    /// Puts a damage, life steal or heal over time (`e.turns` > 0) on `target` as a buff of the effect, with the roll
    /// of the cast as its value. Only its `GIE` packet is sent now (sent without a `GA`): the effect is
    /// rolled again at the start of each turn of the holder ([`Fight::begin_turn_effects`]).
    pub(super) fn put_over_time(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        roll: i64,
        spell: u32,
    ) -> Vec<ServerMessage> {
        let b = self.add_buff(target, caster, e.id, roll, e.turns, spell);
        let level = self.cast_level;
        if let Some(last) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
            last.over_time = Some(e.clone());
            last.spell_level = level;
        }
        // the game's `addBuff(..., sendGA = false, sendGIE = true)` on a damage with turns: the packet only
        vec![ServerMessage::FightBuff(gie_packet(&b, target, caster, spell, Some(e)))]
    }

    /// Puts the buff of a life effect with turns above 0 (spec 43 R18) on `holder`: value 0 (the 89 keeps the first value of
    /// its line), only the `GIE` packet. The 89 buff acts at the start of the holder's turn; the others stay as they are.
    pub(super) fn dormant_buff(&mut self, caster: i64, holder: i64, e: &Effect, spell: u32) -> Vec<ServerMessage> {
        let value = if e.id == 89 { e.min } else { 0 };
        let b = self.add_buff(holder, caster, e.id, value, e.turns, spell);
        // 85 to 88 keep the line too (effect 143 reads a 87 of spell 1009). Only 89 is in the turn-start list.
        if matches!(e.id, 85..=89) {
            let level = self.cast_level;
            if let Some(last) = self.fighter_mut(holder).and_then(|f| f.buffs.last_mut()) {
                last.over_time = Some(e.clone());
                last.spell_level = level;
            }
        }
        vec![ServerMessage::FightBuff(gie_packet(&b, holder, caster, spell, Some(e)))]
    }

    /// A buff of value 0 with no `GA`, only the `GIE` (effects 81, 130 and 140 with a duration, and 143).
    pub(super) fn quiet_buff(
        &mut self,
        caster: i64,
        holder: i64,
        effect: u32,
        turns: i32,
        spell: u32,
        line: Option<&Effect>,
    ) -> Vec<ServerMessage> {
        let b = self.add_buff(holder, caster, effect, 0, turns, spell);
        vec![ServerMessage::FightBuff(gie_packet(&b, holder, caster, spell, line))]
    }

    /// Puts a reacting buff of the effects 606 to 609 or 611 on `target`: it holds the first value of the line as the
    /// characteristic to add, and the line keeps its dice for [`Fight::on_hit_buffs`]. Only the `GIE` packet is sent
    /// (sent without a `GA`).
    pub(super) fn put_on_hit(&mut self, caster: i64, target: i64, e: &Effect, spell: u32) -> Vec<ServerMessage> {
        let b = self.add_buff(target, caster, e.id, e.min, e.turns, spell);
        if let Some(last) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
            last.on_hit = Some(e.clone());
        }
        vec![ServerMessage::FightBuff(gie_packet(&b, target, caster, spell, Some(e)))]
    }

    /// Puts the reacting buff of the effect 79 or 788 on `target`, with the `GIE` packet only (the game's `addBuff`
    /// without a `GA`). The effect 79 needs turns and holds -1, with `caster` as its caster; the effect 788 holds its
    /// first value (the characteristic) and its own holder as caster. The line keeps its values for
    /// [`Fight::on_hit_buffs`].
    pub(super) fn put_reacting(&mut self, caster: i64, target: i64, e: &Effect, spell: u32) -> Vec<ServerMessage> {
        let (buff_caster, value) = match e.id {
            79 if e.turns >= 1 => (caster, -1),
            788 => (target, e.min),
            _ => return Vec::new(),
        };
        let b = self.add_buff(target, buff_caster, e.id, value, e.turns, spell);
        if let Some(last) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
            last.on_hit = Some(e.clone());
        }
        vec![ServerMessage::FightBuff(gie_packet(&b, target, caster, spell, Some(e)))]
    }

    /// The reacting buffs of `target` when it takes damage from `caster` with the spell `spell`, in the game's order.
    /// Callers that do not know the grid or the element (percent life, a gift of life, punishment, damage to the caster)
    /// come here: effect 9 does not push, and effect 107 uses neutral resistances.
    pub(super) fn on_hit_buffs(
        &mut self,
        caster: i64,
        target: i64,
        seed: u64,
        n: u32,
        spell: u32,
        raw: i64,
    ) -> (i64, Vec<ServerMessage>) {
        self.on_hit_from(None, Element::Neutral, caster, target, seed, n, spell, raw)
    }

    /// The same hook with the hit's grid and element. Order: 9 (a step back that can cancel the hit), 79, 107 (damage
    /// sent back, after 79 has changed the hit), 788, then 606 to 609 and 611. Takes the `raw` damage (before the life
    /// is taken) and returns it as changed, with the messages.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn on_hit_from(
        &mut self,
        grid: Option<&Grid>,
        element: Element,
        caster: i64,
        target: i64,
        seed: u64,
        n: u32,
        spell: u32,
        raw: i64,
    ) -> (i64, Vec<ServerMessage>) {
        let reacting: Vec<Buff> = self
            .fighters
            .iter()
            .find(|f| f.id == target)
            .map(|f| f.buffs.iter().filter(|b| b.on_hit.is_some()).cloned().collect())
            .unwrap_or_default();
        let mut raw = raw;
        let mut out = Vec::new();
        for (i, b) in reacting.iter().enumerate() {
            let Some(line) = b.on_hit.as_ref().filter(|l| l.id == 9) else { continue };
            self.step_back(grid, caster, target, seed, n, spell, i, b.value, line, &mut raw, &mut out);
        }
        for (i, b) in reacting.iter().enumerate() {
            let Some(line) = b.on_hit.as_ref().filter(|l| l.id == 79) else { continue };
            // the game's draw from 0 to 99: under the chance, the damage turns into a heal, capped at the life missing
            let jet = (roll(seed, 0x0079_0000 + i as u64) % 100) as i64;
            raw = if jet < line.third {
                let heal = -(raw * line.max);
                heal.max(-self.missing_life(target))
            } else {
                raw * line.min
            };
        }
        out.extend(self.damage_returned(&reacting, element, caster, target, seed, n, spell, &mut raw));
        // the effect 788 does not trigger for these spells (the game's list)
        if !matches!(spell, 66 | 71 | 196 | 213 | 181 | 200) {
            for b in &reacting {
                let Some(line) = b.on_hit.as_ref().filter(|l| l.id == 788) else { continue };
                let factor = if self.is_character_side(caster) { 2 } else { 1 };
                out.extend(self.gain_punishment(caster, target, b.value as u32, raw / factor, line.max, n));
            }
        }
        for (i, b) in reacting.iter().enumerate() {
            let Some(line) = b.on_hit.as_ref().filter(|l| matches!(l.id, 606..=609 | 611)) else { continue };
            let jet = self.on_hit_jet(caster, target, line, roll(seed, 0x0606_0000 + i as u64));
            let stat = b.value as u32;
            let added = self.add_buff(target, caster, stat, jet, -1, b.spell);
            // the game's flag for the characteristic: listed effects and listed spells are debuffable, 293 never
            let debuffable = stat != 293 && (DEBUFF_SPELLS.contains(&b.spell) || matches!(stat, 125 | 114 | 606..=611));
            if let Some(last) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
                last.debuffable = debuffable;
            }
            out.push(ServerMessage::FightBuff(gie_packet(&added, target, caster, b.spell, None)));
            out.push(game(Some(n), FightAction::Buff { effect: stat as i32, caster, target, value: jet, turns: -1 }));
        }
        (raw, out)
    }

    /// Effect 9 on one buff: a close hit can push the holder away and cancel that hit. A poison spell and a hit on
    /// oneself never push. Without a grid the push is not done (the damage stays). A push blocked at its first cell is a
    /// collision: the hit becomes 28 to 33 damage and the packet goes to cell 0.
    #[allow(clippy::too_many_arguments)]
    fn step_back(
        &mut self,
        grid: Option<&Grid>,
        caster: i64,
        target: i64,
        seed: u64,
        n: u32,
        spell: u32,
        index: usize,
        chance: i64,
        line: &Effect,
        raw: &mut i64,
        out: &mut Vec<ServerMessage>,
    ) {
        // 66, 164, 71, 196, 219, 181, 200: the poison list, which never steps back
        if matches!(spell, 66 | 164 | 71 | 196 | 219 | 181 | 200) || caster == target {
            return;
        }
        let jet = (roll(seed, 0x0009_0000 + index as u64) % 100) as i64 + 1;
        if jet >= chance {
            return;
        }
        let Some(grid) = grid else { return };
        let steps = line.max;
        if grid.distance(self.cell_of(target), self.cell_of(caster)) > 1 || steps == 0 {
            return;
        }
        let before = self.cell_of(target);
        let moved = self.displace_target(grid, caster, target, steps, false, n, None);
        if self.cell_of(target) != before {
            *raw = 0;
            out.extend(moved);
            out.extend(self.after_move(grid, target));
        } else if self.fighters.iter().any(|f| f.id == target && !f.states.contains_key(&ROOTED_STATE))
            && sight::straight_direction(grid, self.cell_of(caster), before).is_some()
        {
            // the collision: a push blocked at its first cell replaces the hit by 28 to 33 damage and sends the
            // displacement to cell 0
            *raw = 28 + (roll(seed, 0x0009_1000 + index as u64) % 6) as i64;
            out.push(game(Some(n), FightAction::Displace { kind: 5, actor: target, target, cell: CellId(0) }));
        }
    }

    /// Effect 107: each buff sends part of the hit back to the attacker, capped at the hit still left. Spells 66, 71,
    /// 196, 181 and 200, and a hit on oneself, send the packets with a total of 0. The holder loses a tenth of what was
    /// sent back from its maximum life.
    #[allow(clippy::too_many_arguments)]
    fn damage_returned(
        &mut self,
        reacting: &[Buff],
        element: Element,
        mut caster: i64,
        holder: i64,
        seed: u64,
        n: u32,
        spell: u32,
        raw: &mut i64,
    ) -> Vec<ServerMessage> {
        let buffs: Vec<(usize, Effect)> = reacting
            .iter()
            .enumerate()
            .filter_map(|(i, b)| b.on_hit.as_ref().filter(|l| l.id == 107).cloned().map(|l| (i, l)))
            .collect();
        if buffs.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut total = 0i64;
        // the skip stops every remaining 107, and the packets below still go out
        let skip = matches!(spell, 66 | 71 | 196 | 181 | 200) || holder == caster;
        if !skip {
            for (i, line) in buffs {
                if self.buff_active(caster, 765) {
                    let (redirected, swapped) = self.sacrifice_target(caster, n);
                    out.extend(swapped);
                    caster = redirected;
                }
                let wis = self.total_stats(holder).effect(crate::items::effect::WISDOM);
                let factor = 1.0 + wis as f64 / 100.0;
                let base = if line.max == -1 {
                    line.min
                } else {
                    self.span_roll(seed, 0x0107_0000 + i as u64, line.min, line.max)
                };
                let mut back = (factor * base as f64) as i64;
                back = back.min(*raw);
                *raw -= back;
                back = self.return_resisted(element, back, caster);
                let life = self.fighters.iter().find(|f| f.id == caster).map(|f| f.life).unwrap_or(0);
                back = back.min(life);
                *raw = (*raw).max(0);
                back -= self.flat_return_armour(caster);
                if self
                    .fighters
                    .iter()
                    .any(|f| f.id == caster && f.buffs.iter().any(|b| b.effect == 149 && b.spell == 197 && b.turns > 0))
                {
                    back = 0;
                }
                if let Some(cut) = self.active_value(caster, REDUCTION_BUFF) {
                    back -= cut;
                }
                if back < 0 {
                    back = 0;
                }
                if back > 0 {
                    let life = self.fighters.iter().find(|f| f.id == caster).map(|f| f.life).unwrap_or(0);
                    if back > life {
                        back = life;
                    }
                    self.take_life(caster, back);
                    self.cut_max_life(holder, back / 10);
                    total += back;
                }
            }
        }
        if let Some(cut) = self.active_value(caster, REDUCTION_BUFF) {
            out.push(game(Some(n), FightAction::Armour { caster, target: holder, amount: cut }));
        }
        // a total of 0 is written `,-0`, which the life action would write as `,+0`
        out.push(ServerMessage::GameAction {
            action: Some(n),
            kind: 107,
            fields: vec!["-1".into(), format!("{holder},{total}")],
        });
        out.push(ServerMessage::GameAction {
            action: Some(n),
            kind: 100,
            fields: vec![caster.to_string(), format!("{caster},-{total}")],
        });
        out
    }

    /// A draw from `low` to `high`, both included.
    fn span_roll(&self, seed: u64, index: u64, low: i64, high: i64) -> i64 {
        if high <= low {
            return low;
        }
        let span = (high - low + 1) as u64;
        low + (roll(seed, index) % span) as i64
    }

    /// Resistances on damage sent back: percent and fixed of the element, the shared fixed (184 or 183), then the two
    /// raw numbers against a character. A character's percent is capped at 50.
    fn return_resisted(&self, element: Element, damage: i64, bearer: i64) -> i64 {
        let (percent, fixed_elem, shared, pvp_percent, pvp_fixed) = match element {
            Element::Neutral => (214, 241, 184, 254, 264),
            Element::Earth => (210, 242, 184, 250, 260),
            Element::Water => (211, 243, 183, 251, 261),
            Element::Fire => (213, 240, 183, 253, 263),
            Element::Air => (212, 244, 183, 252, 262),
        };
        let stats = self.total_stats(bearer);
        let res_fixed = stats.effect(fixed_elem) + stats.effect(shared) + stats.get(pvp_fixed);
        let mut res_percent = stats.effect(percent) + stats.get(pvp_percent);
        if self.heroes.contains(&bearer) {
            res_percent = res_percent.min(50);
        }
        let damage = damage - res_fixed;
        (damage as f64 * (1.0 - res_percent as f64 / 100.0)) as i64
    }

    /// Flat armour on damage sent back (the stat id is not an element): elemental armours are skipped, and every other
    /// 265 and every 105 use the bearer's intelligence only.
    fn flat_return_armour(&self, bearer: i64) -> i64 {
        let Some(f) = self.fighters.iter().find(|f| f.id == bearer) else { return 0 };
        let intel = self.total_stats(bearer).effect(crate::items::effect::INTELLIGENCE);
        let scaled = |value: i64| value * (100 + intel / 2) / 100;
        let mut armour = 0;
        for b in &f.buffs {
            if b.effect == ARMOUR_BUFF && !matches!(b.spell, 1 | 452 | 6 | 453 | 14 | 454 | 18 | 451) {
                armour += scaled(b.value);
            }
        }
        for b in &f.buffs {
            if b.effect == REDUCTION_BUFF {
                armour += scaled(b.value);
            }
        }
        armour
    }

    /// Whether `id` has a buff of `effect` with turns left (a buff of -1 does not count).
    pub(super) fn buff_active(&self, id: i64, effect: u32) -> bool {
        self.active_value(id, effect).is_some()
    }

    /// The value of the first buff of `effect` on `id` that still has turns, when there is one.
    pub(super) fn active_value(&self, id: i64, effect: u32) -> Option<i64> {
        self.fighters
            .iter()
            .find(|f| f.id == id)
            .and_then(|f| f.buffs.iter().find(|b| b.effect == effect && b.turns > 0).map(|b| b.value))
    }

    /// Takes `by` off the maximum life of `id` (effect 107's tenth). Life above the new maximum is cut to it.
    fn cut_max_life(&mut self, id: i64, by: i64) {
        if by <= 0 {
            return;
        }
        if let Some(f) = self.fighter_mut(id) {
            f.max_life -= by;
            if f.life > f.max_life {
                f.life = f.max_life;
            }
        }
    }

    /// Effect 131 at the end of the turn of `id`: damage is the line's second value times the AP spent this turn
    /// divided by the step (the buff's value). AP spent is the AP at the opening of the turn minus the AP left. A step
    /// of 0 or less, or a second value of -1, does nothing. Spell 200 raises the damage by the caster's intelligence
    /// and percent damage, the division done first.
    pub(super) fn poison_from_ap(&mut self, id: i64) -> Vec<ServerMessage> {
        let held: Vec<Buff> = self
            .fighters
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.buffs.iter().filter(|b| b.effect == 131).cloned().collect())
            .unwrap_or_default();
        let used = self.fighters.iter().find(|f| f.id == id).map(|f| f.ap_used.max(0)).unwrap_or(0);
        let mut out = Vec::new();
        for b in held {
            let Some(line) = b.on_hit.as_ref() else { continue };
            let (pas, val) = (b.value, line.max);
            if pas <= 0 || val == -1 {
                continue;
            }
            let mut dgt = val * (used / pas);
            if b.spell == 200 {
                let stats = self.total_stats(b.caster);
                let inte = stats.effect(crate::items::effect::INTELLIGENCE).max(0);
                let percent = stats.effect(formulas::id::PERCENT_DAMAGE).max(0);
                dgt *= (100 + inte + percent) / 100;
            }
            if let Some(cut) = self.active_value(id, 184) {
                out.push(game(None, FightAction::Armour { caster: id, target: id, amount: cut }));
                dgt -= cut;
            }
            if let Some(cut) = self.active_value(id, REDUCTION_BUFF) {
                out.push(game(None, FightAction::Armour { caster: id, target: id, amount: cut }));
                dgt -= cut;
            }
            if dgt <= 0 {
                continue;
            }
            let life = self.fighters.iter().find(|f| f.id == id).map(|f| f.life).unwrap_or(0);
            if dgt > life {
                dgt = life;
            }
            self.take_life(id, dgt);
            out.push(game(None, FightAction::Life { source: b.caster, target: id, delta: -dgt }));
        }
        out
    }

    /// Effect 140, or the morph 149 of spell 197, ends the turn before it is announced.
    pub(super) fn skips_opening(&self, id: i64) -> bool {
        self.buff_active(id, 140)
            || self
                .fighters
                .iter()
                .any(|f| f.id == id && f.buffs.iter().any(|b| b.effect == 149 && b.spell == 197 && b.turns > 0))
    }

    /// Closes a turn that was skipped: the poison of AP spent (none, the turn just opened), the end glyphs, the buff
    /// clock and the end of the turn. No start packet was sent.
    pub(super) fn close_skipped_turn(&mut self, grid: &Grid, id: i64, out: &mut Vec<ServerMessage>) {
        out.extend(self.poison_from_ap(id));
        out.extend(self.glyphs_at_turn_end(grid, id));
        out.extend(self.end_turn_buffs_on(id, Some(grid)));
        out.push(ServerMessage::TurnFinished(id));
    }

    /// The effect 788 for one characteristic: the gain (the damage divided, `gain`) cut to the cap `max` less what the
    /// fighter already has of it in this fight. Nothing when the cut gain is 0 (the game's `gain == 0`); a negative
    /// gain, from a damage turned into a heal, is kept and subtracted (spec 42, R9-OURS). A gain of life (125) goes to
    /// the life, capped at the maximum life (the game's `setPdv`), with `GA;110` carrying the whole gain; any other gain
    /// is a buff of 5 turns with its `GA;7`.
    pub(super) fn gain_punishment(
        &mut self,
        caster: i64,
        target: i64,
        stat: u32,
        gain: i64,
        max: i64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let old = self.punishment_of(target, stat);
        let gain = gain.min(max - old);
        if gain == 0 {
            return Vec::new();
        }
        if let Some(f) = self.fighter_mut(target) {
            match f.punishments.iter_mut().find(|(s, _)| *s == stat) {
                Some(slot) => slot.1 = old + gain,
                None => f.punishments.push((stat, old + gain)),
            }
        }
        if stat == 125 {
            if let Some(f) = self.fighter_mut(target) {
                f.life = (f.life + gain).min(f.max_life);
            }
            return vec![game(
                Some(n),
                FightAction::Points { kind: 110, actor: caster, target, delta: gain, turns: None },
            )];
        }
        // spell 0 stands for the game's -1 (no spell) on this buff
        let added = self.add_buff(target, caster, stat, gain, 5, 0);
        vec![
            ServerMessage::FightBuff(gie_packet(&added, target, caster, 0, None)),
            game(Some(n), FightAction::Buff { effect: stat as i32, caster, target, value: gain, turns: 5 }),
        ]
    }

    /// The life `id` is missing up to its maximum (0 when it has all or is not in the fight).
    pub(super) fn missing_life(&self, id: i64) -> i64 {
        self.fighters.iter().find(|f| f.id == id).map_or(0, |f| (f.max_life - f.life).max(0))
    }

    /// The total the effect 788 has given `id` in this fight (0 for none).
    pub(super) fn punishment_of(&self, id: i64, stat: u32) -> i64 {
        self.fighters
            .iter()
            .find(|f| f.id == id)
            .and_then(|f| f.punishments.iter().find(|(s, _)| *s == stat))
            .map_or(0, |(_, total)| *total)
    }

    /// Whether `id` counts as a character's side for the effect 788's divisor: a character, or any summon.
    pub(super) fn is_character_side(&self, id: i64) -> bool {
        self.fighters.iter().find(|f| f.id == id).is_some_and(|f| super::is_player(f) || f.summoner.is_some())
    }

    /// Whether `id` is a character for resistances, erosion and a buff of 0 turns: no monster sheet, no summoner and
    /// not a clone. A summon and a clone stay non-characters. A monster on team 1 stays a monster.
    pub(super) fn counts_as_character(&self, id: i64) -> bool {
        self.fighters.iter().find(|f| f.id == id).is_some_and(super::is_player)
    }

    /// The roll of a reacting buff's dice: the maximum when `target` has the effect 782, the
    /// minimum when `caster` has 781, otherwise a draw from `seed`; no dice gives 0.
    pub(super) fn on_hit_jet(&self, caster: i64, target: i64, line: &Effect, seed: u64) -> i64 {
        let has = |id: i64, effect: u32| {
            self.fighters.iter().find(|f| f.id == id).is_some_and(|f| f.buffs.iter().any(|b| b.effect == effect))
        };
        let (low, high) = jet_bounds(line.dice);
        if has(target, 782) {
            high
        } else if has(caster, 781) {
            low
        } else if line.dice.is_some() {
            spells::draw(line.clone(), seed)
        } else {
            0
        }
    }

    /// The over-time effects of fighter `id` at the start of its turn, in the order of [`BEGIN_TURN_ORDER`] and then of
    /// its buffs. Each is applied once more as an immediate effect from its caster (the same path as a cast, so the armour
    /// and the messages are the same), with the spell level the buff kept. The loop stops when the holder dies, so a dead
    /// fighter does not play.
    pub(super) fn begin_turn_effects(&mut self, grid: &Grid, id: i64, out: &mut Vec<ServerMessage>) {
        for effect in BEGIN_TURN_ORDER {
            let held: Vec<Buff> = self
                .fighters
                .iter()
                .find(|f| f.id == id)
                .map(|f| f.buffs.iter().filter(|b| b.effect == effect && b.over_time.is_some()).cloned().collect())
                .unwrap_or_default();
            for b in held {
                let Some(e) = b.over_time else { continue };
                if !self.alive(id) {
                    return;
                }
                let once = Effect { turns: 0, ..e };
                let n = self.next_action();
                let cell = self.cell_of(id);
                let seed = (u64::from(b.spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
                let outer = self.cast_level;
                self.cast_level = b.spell_level;
                out.extend(self.apply_effect(grid, b.caster, id, cell, &once, b.spell, seed, n));
                self.cast_level = outer;
            }
        }
    }

    /// Points of AP (or MP when `mp`) that `target` keeps against `value` points of a spell of `caster`: the game's
    /// (`formulas::points_lost`), with our draws (a number from 0 to 100 for each point, from `seed`). The game
    /// does not cap the loss at the points the target has left this turn.
    pub(super) fn points_taken(&self, caster: i64, target: i64, value: i64, mp: bool, seed: u64) -> i64 {
        let (Some(c), Some(t)) =
            (self.fighters.iter().find(|f| f.id == caster), self.fighters.iter().find(|f| f.id == target))
        else {
            return 0;
        };
        // the chance reads the target's total points (base plus buffs), not the ones it has left this turn
        let (dodge, max, total) = if mp {
            (formulas::id::DODGE_MP, t.max_mp, t.max_mp + self.buff_points(target, true))
        } else {
            (formulas::id::DODGE_AP, t.max_ap, t.max_ap + self.buff_points(target, false))
        };
        // the game reads both dodges with its stat rules (wisdom and losses count): the caster's from its sheet
        // without the fight buffs, the target's with them
        let caster_dodge = c.stats.effect(dodge);
        let target_dodge = self.total_stats(target).effect(dodge);
        let mut index = 0;
        formulas::points_lost(value, total, max, caster_dodge, target_dodge, || {
            index += 1;
            (roll(seed, index) % 101) as i64
        })
    }

    /// Sets the AP (or MP) of the fighter `id` down by `amount` (never below 0).
    pub(super) fn take_points(&mut self, id: i64, mp: bool, amount: i64) {
        if let Some(f) = self.fighter_mut(id) {
            if mp {
                f.mp = (f.mp - amount).max(0);
            } else {
                f.ap = (f.ap - amount).max(0);
            }
        }
    }

    /// Gives `amount` AP (or MP when `mp`) to the fighter `id`.
    pub(super) fn give_points(&mut self, id: i64, mp: bool, amount: i64) {
        if let Some(f) = self.fighter_mut(id) {
            if mp {
                f.mp += amount;
            } else {
                f.ap += amount;
            }
        }
    }

    /// AP removal (101) and MP removal (127) of a spell (`_127`): the target loses the
    /// points the draw gives that its dodge does not keep, as a buff of `turns` turns (`Fight::add_buff`, no message when
    /// put). The dodged points are `GA;308` (AP) or `GA;309` (MP) from the caster. The loss is announced with `GA;101` or
    /// `GA;127` as the target's own action: always for AP, and for MP only when the buff lasts one turn or less (the
    /// game's condition). The game takes the points off at once only for the AP of the fighter whose turn it is
    /// The MP of 127 is not taken off at once, and the loss is read from the buff at the start of the
    /// next turn (`Fight::buff_points`).
    // Nine inputs, as `apply_effect` takes them: the buff needs the caster, the target, the draw, its seed, its spell,
    // its turns, the message number and the line's first field; a struct would only move them.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn remove_points(
        &mut self,
        caster: i64,
        target: i64,
        value: i64,
        seed: u64,
        n: u32,
        mp: bool,
        turns: i32,
        spell: u32,
        line_min: i64,
    ) -> Vec<ServerMessage> {
        let lost = self.points_taken(caster, target, value, mp, seed);
        let mut out = Vec::new();
        if value > lost {
            let dodged_kind = if mp { 309 } else { 308 };
            out.push(game(
                Some(n),
                FightAction::Dodged { kind: dodged_kind, actor: caster, target, points: value - lost },
            ));
        }
        if lost > 0 {
            let kind = if mp { 127 } else { 101 };
            self.add_buff(target, caster, kind, lost, turns, spell);
            if !mp || turns <= 1 {
                out.push(game(
                    Some(n),
                    FightAction::Points { kind: kind as i32, actor: target, target, delta: -lost, turns: None },
                ));
            }
            if !mp && self.is_active(target) {
                self.take_points(target, false, lost);
            }
        }
        // Template 1071 with a lasting AP loss stores the jet as buff 111 and does not reach the reaction.
        if !mp && turns > 0 && self.fighters.iter().any(|f| f.id == target && f.template == Some(1071)) {
            let b = self.add_buff(target, target, 111, value, turns, spell);
            out.push(ServerMessage::FightBuff(gie_packet(&b, target, target, spell, None)));
            out.push(game(
                Some(n),
                FightAction::Points { kind: 111, actor: target, target, delta: value, turns: None },
            ));
        }
        // Templates 232, 233, 423 and 1071: AP loss fires when points were lost and the buff does not last.
        // MP loss fires when points were lost. The 1071 AP arm reads the line's first field, not the points lost.
        if lost > 0 && (mp || turns <= 0) {
            let kind = if mp { 127 } else { 101 };
            let worth = if mp { 0 } else { line_min };
            out.extend(self.check_monsters(caster, target, kind, spell, n, worth));
        }
        out
    }

    /// MP gain (128) of a spell (but not the repeated 115): the target gets the points as a
    /// buff of `turns` turns, announced as `GA;128` from the caster. The caster's own MP also goes up at once when it is
    /// its turn (ours: the same rule for the caster only).
    pub(super) fn gain_mp(
        &mut self,
        caster: i64,
        target: i64,
        value: i64,
        turns: i32,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        let b = self.add_buff(target, caster, 128, value, turns, spell);
        if target == caster && self.is_active(caster) {
            self.give_points(caster, true, value);
        }
        vec![game(
            Some(n),
            FightAction::Points { kind: 128, actor: caster, target, delta: value, turns: Some(i64::from(b.turns)) },
        )]
    }

    /// AP gain (111) of a spell: the target gets the points as a buff of `turns` turns, announced as `GA;111` from the
    /// caster; the caster's own AP also goes up at once when it is its turn (the reference's `_111`).
    pub(super) fn gain_ap(
        &mut self,
        caster: i64,
        target: i64,
        value: i64,
        turns: i32,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        let b = self.add_buff(target, caster, 111, value, turns, spell);
        if target == caster && self.is_active(caster) {
            self.give_points(caster, false, value);
        }
        vec![game(
            Some(n),
            FightAction::Points { kind: 111, actor: caster, target, delta: value, turns: Some(i64::from(b.turns)) },
        )]
    }

    /// The loss of AP (168) or MP (169) that cannot be dodged (the reference's `_168` and `_169`): the target gets the
    /// loss as a buff of `turns` turns, announced as the target's own `GA;168` or `GA;169`, and the fighter whose turn it
    /// is loses the points at once.
    #[allow(clippy::too_many_arguments)] // the caster, the target, the draw, the turns, the spell, the kind and the action
    pub(super) fn lose_points(
        &mut self,
        caster: i64,
        target: i64,
        value: i64,
        turns: i32,
        spell: u32,
        mp: bool,
        n: u32,
    ) -> Vec<ServerMessage> {
        let kind = if mp { 169 } else { 168 };
        self.add_buff(target, caster, kind, value, turns, spell);
        if self.is_active(target) {
            self.take_points(target, mp, value);
        }
        let mut out = vec![game(
            Some(n),
            FightAction::Points { kind: kind as i32, actor: target, target, delta: -value, turns: None },
        )];
        out.extend(self.check_monsters(caster, target, kind, spell, n, 0));
        out
    }

    /// True when `id` is the fighter whose turn it is.
    pub(super) fn is_active(&self, id: i64) -> bool {
        self.order.get(self.current) == Some(&id)
    }

    /// Unbewitch (132) of the target: takes off the buffs that can be
    /// taken off, except those of the spells 431, 433, 437, 441, 443, 1104 and 1105 (kept); the buffs of the spells 52, 197
    /// and 228 go without a message. When the caster is the target, each taken-off gain or loss of AP or MP is announced
    /// and undone (78 and 128: `GA;127` and the MP goes down; 111 and 120: `GA;101` and the AP goes down; 168: `GA;111` and
    /// the AP goes up; 169: `GA;128` and the MP goes up). Then `GA;132`. Ours: the hidden state is not read.
    pub(super) fn unbewitch(&mut self, caster: i64, target: i64, n: u32) -> Vec<ServerMessage> {
        let Some(f) = self.fighters.iter().find(|f| f.id == target) else { return Vec::new() };
        let buffs = f.buffs.clone();
        let mut out = Vec::new();
        let mut kept = Vec::new();
        let mut undo = Vec::new();
        for b in buffs {
            let gone = if b.effect == 293 {
                false
            } else {
                match b.spell {
                    52 | 197 | 228 => true,
                    431 | 433 | 437 | 441 | 443 | 1104 | 1105 => false,
                    _ => b.debuffable,
                }
            };
            if !gone {
                kept.push(b);
            } else if caster == target && !matches!(b.spell, 52 | 197 | 228) {
                undo.push(b);
            }
        }
        if let Some(f) = self.fighter_mut(target) {
            f.buffs = kept;
        }
        for b in undo {
            let v = b.value;
            let message = match b.effect {
                78 | 128 => {
                    self.take_points(target, true, v);
                    Some((127, -v))
                }
                111 | 120 => {
                    self.take_points(target, false, v);
                    Some((101, -v))
                }
                168 => {
                    self.give_points(target, false, v);
                    Some((111, v))
                }
                169 => {
                    self.give_points(target, true, v);
                    Some((128, v))
                }
                _ => None,
            };
            if let Some((kind, delta)) = message {
                out.push(game(Some(n), FightAction::Points { kind, actor: target, target, delta, turns: None }));
            }
        }
        out.push(game(Some(n), FightAction::Unbewitch { caster, target }));
        out
    }

    /// AP steal (84) and MP steal (77) of a spell (`_77`, one target at a time). The
    /// target gets a buff of the points it loses (101 or 127) for `turns` turns (1 when the spell gives 0), announced
    /// with `GIE` and then `GA;101` or `GA;127` with the spell's own turns; the points leave it at its next turn. The
    /// caster gets the points as a buff (111 or 128: 0 turns for an AP steal, the spell's turns for an MP steal),
    /// announced as `GA` with the turns it stores and then `GIE`, and its own AP or MP goes up at once when it is the
    /// fighter whose turn it is. The dodged points are `GA;308` (AP) or `GA;309` (MP). Specification:
    /// `ESPECIFICACOES/42-formulas.md`, R7-G2.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn steal_points(
        &mut self,
        caster: i64,
        target: i64,
        value: i64,
        seed: u64,
        n: u32,
        mp: bool,
        turns: i32,
        spell: u32,
    ) -> Vec<ServerMessage> {
        let lost = self.points_taken(caster, target, value, mp, seed);
        let mut out = Vec::new();
        let dodged_kind = if mp { 309 } else { 308 };
        if value > lost {
            out.push(game(
                Some(n),
                FightAction::Dodged { kind: dodged_kind, actor: caster, target, points: value - lost },
            ));
        }
        if lost > 0 {
            let (loss_kind, gain_kind) = if mp { (127, 128) } else { (101, 111) };
            let loss_turns = if turns == 0 { 1 } else { turns };
            let loss = self.add_buff(target, caster, loss_kind, lost, loss_turns, spell);
            out.push(ServerMessage::FightBuff(gie_packet(&loss, target, caster, spell, None)));
            out.push(game(
                Some(n),
                FightAction::Points {
                    kind: loss_kind as i32,
                    actor: caster,
                    target,
                    delta: -lost,
                    turns: Some(i64::from(turns)),
                },
            ));
            let gain_turns = if mp { turns } else { 0 };
            let gain = self.add_buff(caster, caster, gain_kind, lost, gain_turns, spell);
            out.push(game(
                Some(n),
                FightAction::Buff {
                    effect: gain_kind as i32,
                    caster,
                    target: caster,
                    value: gain.value,
                    turns: i64::from(gain.turns),
                },
            ));
            out.push(ServerMessage::FightBuff(gie_packet(&gain, caster, caster, spell, None)));
            if self.is_active(caster) {
                self.give_points(caster, mp, lost);
            }
        }
        out
    }

    /// The numbers of fighter `id` with its buffs added (the game's: base plus).
    pub fn total_stats(&self, id: i64) -> FightStats {
        let Some(f) = self.fighters.iter().find(|f| f.id == id) else { return FightStats::default() };
        let mut stats = f.stats.clone();
        for b in &f.buffs {
            stats.add(b.effect, b.value);
        }
        stats
    }

    /// The AP (or MP) the buffs of fighter `id` add to its sheet at the start of its turn (`FightStats::effect` of the
    /// buffs alone: AP gains 111 and 120 minus losses 101 and 168; MP gains 128 and 78 minus losses 127 and 169). The
    /// sheet's own points (the worn objects too) are `max_ap` and `max_mp`, so the turn starts with their sum.
    pub fn buff_points(&self, id: i64, mp: bool) -> i64 {
        let Some(f) = self.fighters.iter().find(|f| f.id == id) else { return 0 };
        let mut stats = FightStats::default();
        for b in &f.buffs {
            stats.add(b.effect, b.value);
        }
        if mp {
            stats.effect(formulas::id::MP)
        } else {
            stats.effect(formulas::id::AP)
        }
    }

    /// Damage the armours of `target` take off a hit of `element`: each 265 buff that counts
    /// for the element (`formulas::armour_owner`), with the characteristics of its caster or of the wearer, and each 105
    /// buff with the wearer's.
    pub(super) fn armour_of(&self, target: i64, element: Element, wearer: &FightStats) -> i64 {
        let Some(f) = self.fighters.iter().find(|f| f.id == target) else { return 0 };
        let mut total = 0;
        for b in &f.buffs {
            let owner = match b.effect {
                ARMOUR_BUFF => formulas::armour_owner(b.spell, element),
                REDUCTION_BUFF => Some(formulas::ArmourOwner::Wearer),
                _ => None,
            };
            total += match owner {
                Some(formulas::ArmourOwner::Caster) => formulas::armour(b.value, element, &self.total_stats(b.caster)),
                Some(formulas::ArmourOwner::Wearer) => formulas::armour(b.value, element, wearer),
                None => 0,
            };
        }
        total
    }

    /// A buff effect of a spell (spec 43, group 4): the value is the effect's roll; a characteristic steal (266 to 271)
    /// puts the loss on the target and the characteristic on the caster. Each buff is announced with
    /// `GA;<effect>;<caster>;<holder>,<value>,<turns>`, but the 105 reduction, which the game puts silently.
    pub(super) fn buff_effect(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        roll: i64,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        let plain = !CHARACTERISTIC_STEALS.iter().any(|(steal, _, _)| *steal == e.id);
        let mut put = |fight: &mut Fight, holder: i64, effect: u32| {
            let b = fight.add_buff(holder, caster, effect, roll, e.turns, spell);
            if effect != REDUCTION_BUFF {
                out.push(game(
                    Some(n),
                    FightAction::Buff {
                        effect: effect as i32,
                        caster,
                        target: holder,
                        value: b.value,
                        turns: i64::from(b.turns),
                    },
                ));
                if plain {
                    out.extend(gie_side_packet(&b, holder, spell, e).map(ServerMessage::FightBuff));
                    out.push(ServerMessage::FightBuff(gie_packet(&b, holder, caster, spell, Some(e))));
                }
            }
        };
        if let Some(&(_, loss, gain)) = CHARACTERISTIC_STEALS.iter().find(|(steal, _, _)| *steal == e.id) {
            put(self, target, loss);
            put(self, caster, gain);
        } else {
            put(self, target, e.id);
        }
        out
    }

    /// Puts a buff on `holder` and returns it, with the game's count of turns: a shield spell
    /// cast on someone else gets one more turn; a buff the caster puts on itself gets one more turn too (it is counted
    /// down at the end of the turn in which it was cast), but for the effects 84 and 950, the spell 446, and the spells
    /// 114, 138 and 170; a team-1 fighter that is not a character gets -1 for a buff of 0 turns (it lasts the fight).
    /// A character on team 1 keeps 0.
    pub fn add_buff(&mut self, holder: i64, caster: i64, effect: u32, value: i64, turns: i32, spell: u32) -> Buff {
        let mut d = turns;
        if SHIELD_SPELLS.contains(&spell) && holder != caster {
            d += 1;
        }
        if holder == caster && effect != 84 && effect != 950 && spell != 446 {
            d += 1;
            if matches!(spell, 114 | 138 | 170) {
                d -= 1;
            }
        }
        let monster = self.fighters.iter().any(|f| f.id == holder && f.team == 1 && !super::is_player(f));
        if monster && d == 0 {
            d = -1;
        }
        //: a listed spell or the effects 606 to 609, 611, 125 and 114 make it debuffable; the effect 293
        // never is (it wins last); the other effects take the caller's flag, which is false for the losses 101 and 127.
        let debuffable = effect != 293
            && (DEBUFF_SPELLS.contains(&spell)
                || matches!(effect, 606 | 607 | 608 | 609 | 611 | 125 | 114)
                || !matches!(effect, 101 | 127));
        let b = Buff {
            effect,
            value,
            turns: d,
            caster,
            spell,
            spell_level: 0,
            debuffable,
            over_time: None,
            on_hit: None,
            state: None,
        };
        if let Some(f) = self.fighter_mut(holder) {
            f.buffs.push(b.clone());
            if effect == VITALITY_BUFF {
                f.life += value;
                f.max_life += value;
            }
        }
        b
    }

    /// The end of the turn of fighter `id` for the buffs: the shield buffs it cast, on
    /// any fighter, lose a turn; then its own buffs that are not shields lose a turn; a buff that reaches 0 turns, or
    /// whose caster is dead, goes. A buff of -1 turns never reaches 0.
    ///
    /// Returns the packets of the states that the 950 buffs which went took off (spec 47 §5).
    pub fn end_turn_buffs(&mut self, id: i64) -> Vec<ServerMessage> {
        self.end_turn_buffs_on(id, None)
    }

    /// Casts the spell level a buff 787 stored, from the holder, when that buff ends.
    /// Effect 89 of the stored level hits the four fight neighbours first. The holder is the caster of those hits.
    /// The whole level is then cast by the fighter whose turn it is, on the holder's cell.
    /// Nothing happens when the level was not in the table at the cast that stored the buff.
    fn release_stored_spell(&mut self, grid: &Grid, holder: i64, buff: &Buff) -> Vec<ServerMessage> {
        if buff.effect != 787 {
            return Vec::new();
        }
        let Some(line) = buff.on_hit.as_ref() else { return Vec::new() };
        let key = (line.min as u32, line.max as u8);
        let Some(level) = self.zone_levels.get(&key).cloned() else { return Vec::new() };
        let cell = self.cell_of(holder);
        let mut around = Vec::new();
        for dir in [1u8, 3, 5, 7] {
            if let Some(id) = self.fighter_on_cell(grid.neighbor(cell, dir, true)) {
                around.push(id);
            }
        }
        around.reverse();
        let n = self.next_action();
        let mut out = Vec::new();
        let hits: Vec<_> = level.effects.iter().filter(|e| e.id == 89).cloned().collect();
        for effect in &hits {
            for (k, id) in around.iter().copied().enumerate() {
                let seed = u64::from(n).wrapping_add(k as u64);
                out.extend(self.apply_effect(grid, holder, id, cell, effect, buff.spell, seed, n));
            }
        }
        let caster = self.order.get(self.current).copied().unwrap_or(holder);
        out.extend(self.apply_spell(grid, caster, cell, buff.spell, &level, u64::from(n), n));
        out
    }

    /// As [`Fight::end_turn_buffs`]. When `grid` is set, a buff 787 that ends casts the spell level it stored.
    pub fn end_turn_buffs_on(&mut self, id: i64, grid: Option<&Grid>) -> Vec<ServerMessage> {
        self.count_down_launches(id);
        let hidden_by = self.fighter_buff_caster(id, INVISIBILITY_EFFECT);
        let mut lapsed = Vec::new();
        let mut released = Vec::new();
        for f in &mut self.fighters {
            let holder = f.id;
            lapsed.extend(drop_buffs(f, |b| {
                if SHIELD_SPELLS.contains(&b.spell) && b.caster == id {
                    count_down(b);
                    let keep = b.turns != 0;
                    if !keep && b.effect == 787 {
                        released.push((holder, b.clone()));
                    }
                    return keep;
                }
                true
            }));
        }
        let dead: Vec<i64> = self.fighters.iter().filter(|f| f.life <= 0).map(|f| f.id).collect();
        if let Some(f) = self.fighter_mut(id) {
            lapsed.extend(drop_buffs(f, |b| {
                if SHIELD_SPELLS.contains(&b.spell) {
                    return true;
                }
                count_down(b);
                let keep = b.turns != 0 && !dead.contains(&b.caster);
                if !keep && b.effect == 787 {
                    released.push((id, b.clone()));
                }
                keep
            }));
        }
        // the game names the caster in both fields of this packet, not the fighter who lost the state (spec 47 §5)
        let mut out: Vec<ServerMessage> = lapsed
            .into_iter()
            .map(|(state, caster)| game(None, FightAction::State { caster, target: caster, state, on: false }))
            .collect();
        // an invisibility that ends shows the fighter with the caster of the buff as actor (spec 43 R11)
        if let Some(by) = hidden_by {
            if !self.fighters.iter().any(|f| f.id == id && is_hidden(f)) {
                out.push(game(None, FightAction::Invisibility { actor: by, target: id, turns: 0 }));
                out.push(ServerMessage::FightCells(vec![(id, CellId(self.cell_of(id) as u16))]));
            }
        }
        if let Some(grid) = grid {
            for (holder, buff) in released {
                out.extend(self.release_stored_spell(grid, holder, &buff));
            }
        }
        out
    }

    /// The caster of the buff `effect` the fighter `id` carries, if it carries one.
    pub(super) fn fighter_buff_caster(&self, id: i64, effect: u32) -> Option<i64> {
        self.fighters
            .iter()
            .find(|f| f.id == id)
            .and_then(|f| f.buffs.iter().find(|b| b.effect == effect).map(|b| b.caster))
    }
}

#[cfg(test)]
mod tests;
