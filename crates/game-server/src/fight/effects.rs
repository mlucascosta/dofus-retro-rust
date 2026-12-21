//! Spell casting: the checks of a cast, the dispatch of the spell effects and their branches.

use super::*;

/// Whether a spell effect takes something from an enemy: life (the direct damage 96 to 100 and the life steal 91 to 95),
/// AP (removal 101, steal 84), MP (steal 77), or moves it (push 5, pull 6).
/// Whether fighter `f` passes the target number `te` of an effect that `caster` casts: every
/// bit set must hold. Bit 0: not an ally; 1: not the caster; 2: an ally; 3: a summon; 4: not a summon; 5: the caster;
/// 6: an ally and not the caster; 10: nobody. The other bits are not read yet (spec 44, pending).
pub(super) fn passes(te: u32, caster: &Fighter, f: &Fighter) -> bool {
    let ally = f.team == caster.team;
    let itself = f.id == caster.id;
    let summon = f.summoner.is_some();
    (te & 1 == 0 || !ally)
        && (te & 2 == 0 || !itself)
        && (te & 4 == 0 || ally)
        && (te & 8 == 0 || summon)
        && (te & 16 == 0 || !summon)
        && (te & 32 == 0 || itself)
        && (te & 64 == 0 || (ally && !itself))
        && (te & 1024) == 0
}

/// Whether the sight from `from` to `to` is clear: the line of sight of `retro_game::sight` and no cell in between in
/// `blockers`.
pub(super) fn sight_between(grid: &Grid, from: i32, to: i32, blockers: &[i32]) -> bool {
    sight::line_of_sight(grid, from, to)
        && sight::middle_cells(grid, from, to).into_iter().all(|c| !blockers.contains(&c))
}

/// The direction checks of a launch from `from` to `cell` (spec 43, launch rules; spec 44 §62), in the game's order:
/// the spell `line_only` needs a diagonal (`Im1173`), and the spell 67 needs the sight from the caster's neighbour cell in
/// that direction (`Im1174`). Ours: a target off the four diagonals has no direction, so the spell 67 is not checked
/// there (spec 44 §62, pending). Returns the message code of the refusal.
pub(super) fn direction_rules(
    grid: &Grid,
    from: i32,
    cell: i32,
    spell: u32,
    l: &SpellLevel,
) -> Result<(), &'static str> {
    let straight = sight::straight_direction(grid, from, cell);
    // the game takes a cell as in line with itself, so a line spell may be cast on the caster's own cell
    if l.line_only && straight.is_none() && from != cell {
        return Err("1173");
    }
    if spell == SPELL_OF_THE_NEIGHBOUR_SIGHT {
        if let Some(d) = straight {
            let neighbour = grid.neighbor(from, d, true);
            if !sight::line_of_sight(grid, neighbour, cell) {
                return Err("1174");
            }
        }
    }
    Ok(())
}

impl Fight {
    /// `GA300<spell>;<cell>` of the character in its turn: the cell must be a cell of the map at a distance the spell
    /// reaches. Any cell will do, empty or not: the effects choose whom they hit ([`Fight::apply_spell`]). The spell must be
    /// one the character knows (`known`, its starting spells) with a level in `table`, and the character must have its AP.
    /// Costs the AP, then applies the effects of the level in their order. With an empty `table` (no spell folder), our
    /// values apply: [`SPELL_AP`], a range of 1 to [`SPELL_RANGE`], [`SPELL_DAMAGE`] life, and the spell is not checked.
    /// The sight from `caster` to `cell` (spec 43, launch rules): the line of sight of `retro_game::sight`, and no living
    /// fighter on a cell in between (the caster's and the target's cells do not count).
    pub(super) fn sight_clear(&self, grid: &Grid, caster: i64, cell: i32) -> bool {
        self.sight_clear_from(grid, caster, self.cell_of(caster), cell)
    }

    /// The same sight, from `from` (where the caster stands or will stand); the caster itself does not block it.
    pub(super) fn sight_clear_from(&self, grid: &Grid, caster: i64, from: i32, cell: i32) -> bool {
        let blockers: Vec<i32> =
            self.fighters.iter().filter(|f| f.life > 0 && f.id != caster && !is_hidden(f)).map(|f| f.cell).collect();
        sight_between(grid, from, cell, &blockers)
    }

    /// Whether `caster` standing on `from` reaches `cell` with `l` (spec 43, launch rules): the distance is in its range
    /// and, when the level needs sight, the sight is clear.
    pub(super) fn reach_ok(&self, grid: &Grid, caster: i64, from: i32, cell: i32, l: &SpellLevel) -> bool {
        let (min, max) = self.spell_range(caster, l);
        (min..=max).contains(&grid.distance(from, cell))
            && (!l.line_of_sight || self.sight_clear_from(grid, caster, from, cell))
    }

    /// The range of a level for `caster` (spec 43, launch rules): the maximum gets the caster's range stat (117, with its
    /// buffs) when the level's `modifiable_range` is on; it is never below the minimum.
    pub(super) fn spell_range(&self, caster: i64, level: &SpellLevel) -> (i32, i32) {
        let min = level.min_range;
        let mut max = i64::from(level.max_range);
        if level.modifiable_range {
            max += self.total_stats(caster).effect(crate::items::effect::RANGE);
            if max < i64::from(min) {
                max = i64::from(min) + 1;
            }
        }
        let max = i32::try_from(max).unwrap_or(i32::MAX);
        (min, max.max(min))
    }

    /// Whether a cast of a character is critical (spec 43): the spell's critical rate less the caster's critical bonus
    /// (effect 115, which already subtracts the loss 171), then the agility's divisor ([`formulas::critical_rate`]),
    /// then one draw of 1 to that rate. A weapon strike reads the same pair. Monsters do not come here (their rate is
    /// the spell's, spec 43, launch rules).
    pub(super) fn critical_hit(&self, caster: i64, spell: u32, outcome: &spells::Outcome, seed: u64) -> bool {
        if outcome.critical_rate == 0 {
            return false;
        }
        let stats = self.total_stats(caster);
        let rate = formulas::critical_rate(
            i64::from(outcome.critical_rate)
                - stats.effect(crate::items::effect::CRITICAL)
                - self.class_mod(caster, spell, super::class_mods::CLASS_CRITICAL),
            stats.effect(crate::items::effect::AGILITY),
        );
        one_in(seed ^ CRITICAL_SALT, rate)
    }

    pub fn cast(
        &mut self,
        hero: i64,
        grid: &Grid,
        spell: u32,
        cell: i32,
        table: &SpellTable,
        known: &[Starting],
    ) -> Vec<ServerMessage> {
        if !self.is_my_turn(hero) {
            return refused();
        }
        let me = hero;
        let my_cell = self.cell_of(me);
        let my_ap = self.fighters.iter().find(|f| f.id == me).map_or(0, |f| f.ap);
        let (level, cost, spell_level) = if table.is_empty() {
            let fixed = Effect::new(spells::DAMAGE_EFFECTS[4], SPELL_DAMAGE, SPELL_DAMAGE);
            let fallback = SpellLevel {
                ap: SPELL_AP,
                min_range: 1,
                max_range: SPELL_RANGE,
                line_of_sight: false,
                effects: vec![fixed],
                area: String::new(),
                targets: Vec::new(),
                line_only: false,
                needs_empty: false,
                per_turn: 0,
                per_target: 0,
                cooldown: 0,
                modifiable_range: false,
                outcome: spells::Outcome::default(),
                needed_states: Vec::new(),
                forbidden_states: Vec::new(),
            };
            (SPELL_LEVEL, SPELL_AP, fallback)
        } else {
            let Some(start) = known.iter().find(|k| k.spell == spell) else { return refused() };
            let Some(l) = table.level(spell, start.level) else { return refused() };
            let modified = self.modified_level(me, spell, l);
            (start.level, modified.ap, modified)
        };
        // a trap spell on a cell that already has a trap is refused with a message (spec 43 R14)
        if self.trap_on_cell_refuses(&spell_level, cell) {
            return refusal(me, Some(("1229", String::new())));
        }
        // the states the level needs or forbids (spec 47 §8): refused without a message, as the game does
        if !self.fighters.iter().find(|f| f.id == me).is_some_and(|f| states_allow(f, &spell_level)) {
            return refused();
        }
        // the checks of the game, in its order (spec 43, launch rules)
        if my_ap < cost {
            return refusal(me, Some(("1170", format!("{my_ap}~{cost}"))));
        }
        if grid.cell(cell).is_none() {
            return refusal(me, Some(("1172", String::new())));
        }
        if let Err(code) = direction_rules(grid, my_cell, cell, spell, &spell_level) {
            return refusal(me, Some((code, String::new())));
        }
        if spell_level.line_of_sight && !self.sight_clear(grid, me, cell) {
            return refusal(me, Some(("1174", String::new())));
        }
        let distance = grid.distance(my_cell, cell);
        let (min, max) = self.spell_range(me, &spell_level);
        if !(min..=max).contains(&distance) {
            return refusal(me, Some(("1171", format!("{min}~{max}~{distance}"))));
        }
        if self.on_cooldown(me, spell) {
            return refused();
        }
        let casts = self.launches(me, spell);
        if spell_level.per_turn > 0 && casts.len() >= spell_level.per_turn as usize {
            return refused();
        }
        let target =
            self.fighters.iter().find(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none()).map(|f| f.id);
        if let Some(t) = target {
            let on_target = casts.iter().filter(|l| l.target == Some(t)).count();
            if spell_level.per_target > 0 && on_target >= spell_level.per_target as usize {
                return refused();
            }
        }
        if let Some(f) = self.fighter_mut(me) {
            f.ap -= cost;
            f.ap_used += cost;
        }
        let n = self.next_action();
        let seed = (u64::from(spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
        // the failure (spec 43, critical and failure): nothing applies and nothing is recorded, the AP are still spent
        if one_in(seed ^ FAILURE_SALT, i64::from(spell_level.outcome.failure_rate)) {
            let mut out = vec![
                ServerMessage::ActionStarted(me),
                game(Some(n), FightAction::SpellFailed { caster: me, spell }),
                game(Some(n), FightAction::Ap { target: me, delta: -cost }),
                self.states(),
                ServerMessage::ActionFinishedBy { n: i64::from(n), id: me },
            ];
            if spell_level.outcome.failure_ends_turn {
                out.extend(self.pass(me, grid, table));
            }
            return out;
        }
        self.record_launch(me, spell, target, spell_level.cooldown);
        let critical = self.critical_hit(me, spell, &spell_level.outcome, seed);
        // a critical applies the critical effects, with their targets and their part of the area
        let critical_level;
        let shown = if critical {
            critical_level = spell_level.critical_level();
            &critical_level
        } else {
            &spell_level
        };
        let mut effect_messages = self.cast_reveal(me, spell, n);
        self.remember_zone_levels(table, shown);
        self.cast_level = level;
        effect_messages.extend(self.apply_spell(grid, me, cell, spell, shown, seed, n));
        self.cast_level = 0;
        let cast = |critical: bool| FightAction::SpellCast {
            caster: me,
            spell,
            cell: CellId(cell as u16),
            animation: spell_level.outcome.sprite,
            level,
            critical,
            infos: spell_level.outcome.sprite_infos.clone(),
        };
        let mut out = vec![ServerMessage::ActionStarted(me), game(Some(n), cast(false))];
        if critical {
            out.push(game(Some(n), cast(true)));
        }
        out.extend(effect_messages);
        out.push(game(Some(n), FightAction::Ap { target: me, delta: -cost }));
        out.push(self.states());
        out.push(ServerMessage::ActionFinishedBy { n: i64::from(n), id: me });
        out
    }

    /// The effects of a level cast by `caster` on `cell` (spec 43, as the game does). One draw of
    /// 0 to 99 decides the effects with a chance (`spells::chance_bands`). Each effect that applies hits the fighters
    /// [`Fight::effect_targets`] gives for its zone and its target number, one after the other, each with its own seed
    /// (the first one is the cast's seed). The summon (181) and the teleport act once, on the caster and the cell, as
    /// before: their cell rule is pending (spec 44).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_spell(
        &mut self,
        grid: &Grid,
        caster: i64,
        cell: i32,
        spell: u32,
        level: &SpellLevel,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let jet = (roll(seed, 0) % 100) as i64;
        let applies = spells::chance_bands(&level.effects, jet);
        let mut out = Vec::new();
        for (num, (e, applies)) in level.effects.iter().zip(applies).enumerate() {
            // an area too short for this effect: the game fails to read the effect's zone and skips the effect
            if !applies || !level.has_zone(num) {
                continue;
            }
            // the traps and the glyphs act once, on the cell of the cast (spec 43 R14)
            if (400..=402).contains(&e.id) {
                out.extend(self.place_zone(grid, caster, cell, e, spell, level));
                continue;
            }
            // the even and odd glyphs fill a group of cells of the map, once (spec 43 R17)
            if e.id == 1000 || e.id == 1001 {
                out.extend(self.place_odd_even(grid, caster, e, spell, level));
                continue;
            }
            // the IA 20 monster glyph teleports the caster and puts one glyph, once (spec 43 R17)
            if e.id == 1002 {
                out.extend(self.place_ia20(grid, caster, cell, spell, n));
                continue;
            }
            // the summons and the clone (181, 180) and the rooted copy (185) act once from the caster, on the cell of the cast
            let self_buff = e.id == INVISIBILITY_EFFECT && SELF_INVISIBILITY_SPELLS.contains(&spell);
            // the carry takes the first fighter of the cell, the zone and the target number do not count (spec 43 R12)
            let mut targets = if e.id == 180
                || e.id == 181
                || e.id == 185
                || e.id == spells::TELEPORT_EFFECT
                || self_buff
                || e.id == THROW_EFFECT
            {
                vec![caster]
            } else if e.id == CARRY_EFFECT {
                self.fighter_on_cell(cell).filter(|&t| t != caster).into_iter().collect()
            } else {
                self.effect_targets(grid, caster, cell, level.zone(num), level.target(num))
            };
            // an instant damage effect of a hidden caster shows it, before any target is hit (spec 43 R11)
            if (91..=100).contains(&e.id) && e.turns <= 0 {
                out.extend(self.reveal(caster, spell, n));
            }
            // the 671 with turns is one buff on the caster, not one per target (spec 43 R18)
            if e.id == 671 && e.turns > 0 {
                out.extend(self.dormant_buff(caster, caster, e, spell));
                continue;
            }
            // the damage to the caster acts once, on the caster (spec 43 R15)
            if e.id == 109 {
                out.extend(self.self_damage(caster, e, spells::draw(e.clone(), seed), spell, seed, n));
                continue;
            }
            // the punishment draws once for all its targets (spec 43 R17)
            if e.id == 672 {
                out.extend(self.punishment_damage(grid, caster, &targets, e, spell, seed, n));
                continue;
            }
            // the gift of life acts once, even without a target (spec 43 R15)
            if e.id == 90 {
                out.extend(self.donate_life(caster, &targets, e, spell, seed, n));
                continue;
            }
            // the swap trades with the first target only (spec 47 §17)
            if e.id == SWAP_EFFECT {
                targets.truncate(1);
            }
            // effect 320 trades range once for the whole zone: 116 on each target, 117 of the sum on the caster
            if e.id == 320 {
                out.extend(self.effect_320(caster, &targets, e, spell, n));
                continue;
            }
            // effect 165 buffs the caster once with the second value; -1 stores nothing. The arm below covers a direct call.
            if e.id == 165 {
                if e.max != -1 {
                    out.extend(self.buff_effect(caster, caster, e, e.max, spell, n));
                }
                continue;
            }
            // 666 does nothing. The arm below covers a direct call, including a zone with no fighter.
            if e.id == 666 {
                continue;
            }
            // 776 draws once for every target. The arm below covers a direct call.
            if e.id == 776 {
                let roll = spells::draw(e.clone(), seed);
                if roll != -1 {
                    for target in self.effect_targets(grid, caster, cell, level.zone(num), level.target(num)) {
                        out.extend(self.buff_effect(caster, target, e, roll, spell, n));
                    }
                }
                continue;
            }
            // 780, 783 and 784 act once, on the cell of the cast. The arms below cover a direct call.
            if e.id == 780 {
                out.extend(self.effect_780(caster, cell, e, n));
                continue;
            }
            if e.id == 783 {
                out.extend(self.effect_783(grid, caster, cell, n));
                continue;
            }
            if e.id == 784 {
                out.extend(self.effect_784(n));
                continue;
            }
            // the Odorat (115) draws once for its AP and MP effects: every target gets the first target's points
            // the 144 draws its two values once for the whole zone too
            let repeated = (spell == 115 && matches!(e.id, 111 | 128 | 168 | 169)) || e.id == 144;
            for (k, target) in targets.into_iter().enumerate() {
                let seed = if repeated { seed } else { seed.wrapping_add(k as u64) };
                out.extend(self.apply_effect(grid, caster, target, cell, e, spell, seed, n));
            }
            // the perception also shows every trap to the team of the caster (spec 43 R13, R14)
            if e.id == 202 && (spell == 113 || spell == 64) {
                let team = self.team_of(caster);
                out.extend(self.reveal_traps(team));
            }
        }
        out
    }

    /// The living fighters an effect hits: those standing on the cells of its zone around
    /// `cell`, the zone cast from the caster's cell, that pass its target number `te`. Bit 5 (the caster) adds the caster's
    /// cell to the zone when it is not there. In fighter order; empty when `caster` is not a fighter.
    pub(super) fn effect_targets(
        &self,
        grid: &Grid,
        caster: i64,
        cell: i32,
        zone: (ZoneShape, u32),
        te: u32,
    ) -> Vec<i64> {
        if let Some(list) = &self.strike_targets {
            return list.clone();
        }
        let Some(me) = self.fighters.iter().find(|f| f.id == caster) else { return Vec::new() };
        let mut cells = sight::zone(grid, cell, me.cell, zone.0, zone.1);
        if te & 32 != 0 && !cells.contains(&me.cell) {
            cells.push(me.cell);
        }
        self.fighters
            .iter()
            .filter(|f| f.life > 0 && f.carried_by.is_none() && cells.contains(&f.cell) && passes(te, me, f))
            .map(|f| f.id)
            .collect()
    }

    /// One effect of a spell cast by `caster` on `target`, with the messages it sends (in the game's order). The
    /// damage effects (96 to 100) take life; the life steal effects (91 to 95) take life and give the caster half of what
    /// was taken, up to its maximum life (the damage is cut at the life the target had, the heal comes after it); the heal
    /// (108) gives the target life up to its maximum. An effect with no branch below sends nothing (spec 43).
    // eight arguments with the receiver: the grid, the caster, its target, the spell's cell, the effect, the spell, the
    // seed of the draws and the number of the action; a struct would only rename them
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_effect(
        &mut self,
        grid: &Grid,
        caster: i64,
        target: i64,
        cell: i32,
        e: &Effect,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        // the damage branches give their target to the sacrifice and to the return of spell first (spec 43 R18).
        // Effect 82 rolls on the target after the sacrifice and before the return; 85 to 89 roll after both.
        let hits = e.turns <= 0 && matches!(e.id, 82 | 85..=89 | 91..=100 | 671);
        if !hits {
            return self.apply_effect_to(grid, caster, target, cell, e, spell, seed, n);
        }
        if e.id == 82 {
            let (mid, mut out) = self.sacrifice_target(target, n);
            let roll = self.roll_of_82(caster, mid, e, seed);
            let (target, returned) = self.spell_return_target(caster, mid, spell);
            out.extend(returned);
            out.extend(self.steal_life(grid, caster, target, e.id, roll, spell, seed, n));
            return out;
        }
        let (target, mut out) = self.redirect_target(caster, target, spell, true, n);
        out.extend(self.apply_effect_to(grid, caster, target, cell, e, spell, seed, n));
        out
    }

    /// The roll of effect 82 (spec 43 R18): the maximum when `target` (the one before the spell return) has 782, the
    /// minimum when the caster has 781, otherwise the same draw as the other steals.
    fn roll_of_82(&self, caster: i64, target: i64, e: &Effect, seed: u64) -> i64 {
        let has = |id: i64, effect: u32| {
            self.fighters.iter().find(|f| f.id == id).is_some_and(|f| f.buffs.iter().any(|b| b.effect == effect))
        };
        if has(target, 782) || has(caster, 781) {
            self.on_hit_jet(caster, target, e, seed)
        } else {
            spells::draw(e.clone(), seed)
        }
    }

    /// A life steal (82 and 91 to 95): `roll` comes off the target, and the caster gains half of what was taken.
    #[allow(clippy::too_many_arguments)] // the steal needs the grid, the caster, the target, the effect, the roll, the spell, the seed and the action
    fn steal_life(
        &mut self,
        grid: &Grid,
        caster: i64,
        target: i64,
        effect: u32,
        roll: i64,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let (raw, armour) = self.damage_before_hit(caster, target, effect, roll);
        let element = Element::of_steal_effect(effect).unwrap_or(Element::Neutral);
        let (raw, mut out) = self.on_hit_from(Some(grid), element, caster, target, seed, n, spell, raw);
        let (raw, returned) = self.return_to_caster(caster, target, raw, n);
        out.extend(returned);
        let v = self.take_life(target, raw);
        let tree = self.life_tree(caster, target, v, n);
        let heal = self.heal_target(caster, v / 2);
        out.extend(armour_message(caster, target, armour, n));
        out.extend(tree);
        out.push(game(Some(n), FightAction::Life { source: caster, target, delta: -v }));
        out.extend(self.free_dead_carriers(n));
        out.push(game(Some(n), FightAction::Life { source: target, target: caster, delta: heal }));
        out.extend(self.check_monsters(caster, target, effect, spell, n, 0));
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_effect_to(
        &mut self,
        grid: &Grid,
        caster: i64,
        target: i64,
        cell: i32,
        e: &Effect,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let roll = spells::draw(e.clone(), seed);
        match e.id {
            // a damage, life steal or heal with turns is put as a buff and acts at the start of each turn of the holder
            id if e.turns > 0 && OVER_TIME_EFFECTS.contains(&id) => self.put_over_time(caster, target, e, roll, spell),
            181 => {
                let before = self.fighters.len();
                let mut out = self.summon_effect(caster, e, cell, seed);
                if let Some(id) = self.fighters.get(before..).and_then(|f| f.first()).map(|f| f.id) {
                    out.extend(self.after_move(grid, id));
                }
                out
            }
            950 => {
                let mut out = self.put_state(caster, target, e, roll, spell, n);
                // the spell 686 shows its target whether or not it is hidden (spec 43 R13); a line without a state stops first
                if spell == 686 && e.third != -1 {
                    out.extend(self.reveal_always(target, n));
                }
                out
            }
            202 => self.perception(caster, target, spell, n),
            INVISIBILITY_EFFECT => self.put_invisibility(caster, target, e, spell, n),
            951 => self.take_state(caster, target, e, n),
            // carrying and throwing (spec 43 R12, spec 47 §24): the target is chosen in `apply_spell`
            CARRY_EFFECT => self.carry(caster, target, n),
            THROW_EFFECT => {
                let carried = self.fighters.iter().find(|f| f.id == caster).and_then(|f| f.carrying);
                let mut out = self.throw(grid, caster, cell, n);
                if let Some(c) = carried.filter(|c| self.fighters.iter().any(|f| f.id == *c && f.carried_by.is_none()))
                {
                    out.extend(self.after_move(grid, c));
                }
                out
            }
            // the clone of a character (spec 43 R7-J2, R8-O3): `clone_hero` makes it, then its two messages go out
            180 => match self.clone_hero(caster, cell) {
                Some(id) => {
                    let mut out = self.clone_messages(caster, id);
                    out.extend(self.after_move(grid, id));
                    out
                }
                None => Vec::new(),
            },
            606 | 607 | 608 | 609 | 611 => self.put_on_hit(caster, target, e, spell),
            79 | 788 => self.put_reacting(caster, target, e, spell),
            // reached from a trap, which applies its effects target by target (a cast goes through `apply_spell`)
            672 => self.punishment_damage(grid, caster, &[target], e, spell, seed, n),
            // the life effects with turns put a buff, which only the 89 lets act at the start of the turn (spec 43 R18)
            82 | 85..=88 | 89 if e.turns > 0 => self.dormant_buff(caster, target, e, spell),
            85..=89 | 671 => self.percent_life_damage(Some(grid), caster, target, e, spell, seed, n),
            96..=100 => {
                let (raw, armour) = self.damage_before_hit(caster, target, e.id, roll);
                let element = Element::of_damage_effect(e.id).unwrap_or(Element::Neutral);
                let (raw, mut out) = self.on_hit_from(Some(grid), element, caster, target, seed, n, spell, raw);
                let (raw, returned) = self.return_to_caster(caster, target, raw, n);
                out.extend(returned);
                out.extend(armour_message(caster, target, armour, n));
                let v = self.take_life(target, raw);
                out.extend(self.life_tree(caster, target, v, n));
                out.push(game(Some(n), FightAction::Life { source: caster, target, delta: -v }));
                out.extend(self.free_dead_carriers(n));
                out.extend(self.check_monsters(caster, target, e.id, spell, n, 0));
                out
            }
            82 | 91..=95 => self.steal_life(grid, caster, target, e.id, roll, spell, seed, n),
            // a step back (9) and the poison per AP (131) wait on the line; 107 only when it lasts at least one turn
            9 | 131 => self.put_on_hit(caster, target, e, spell),
            107 if e.turns >= 1 => self.put_on_hit(caster, target, e, spell),
            81 => self.heal_or_store(caster, target, e, roll, spell, n, 521),
            143 => self.heal_143(caster, target, e, roll, spell, seed, n),
            130 => self.steal_kamas(caster, target, e, roll, spell, n),
            140 => self.quiet_buff(caster, target, 140, e.turns, spell, Some(e)),
            141 => self.kill_target(target, n),
            144 => self.damage_malus(caster, target, e, roll, spell, seed, n),
            id if is_buff(id) => {
                // 115, 116, 117, 122 and 145 are stat buffs; an unreadable jet (-1) puts nothing
                if matches!(id, 115 | 116 | 117 | 122 | 145) && roll == -1 {
                    Vec::new()
                } else {
                    self.buff_effect(caster, target, e, roll, spell, n)
                }
            }
            spells::TELEPORT_EFFECT => {
                let mut out = self.teleport(grid, caster, cell, n);
                out.extend(self.after_move(grid, caster));
                out
            }
            SWAP_EFFECT => {
                let mut out = self.swap(caster, target, spell);
                out.extend(self.after_swap(grid, caster, target));
                out
            }
            spells::PUSH_EFFECT | spells::PULL_EFFECT => {
                let push = Some((spell, seed));
                let mut out = self.displace_target(grid, caster, target, e.min, e.id == spells::PULL_EFFECT, n, push);
                // a target that a blocked push killed stands on its cell dead: no trap springs for it
                if self.fighters.iter().any(|f| f.id == target && f.life > 0) {
                    out.extend(self.after_move(grid, target));
                }
                out
            }
            spells::AP_REMOVAL => self.remove_points(caster, target, roll, seed, n, false, e.turns, spell, e.min),
            spells::MP_REMOVAL => self.remove_points(caster, target, roll, seed, n, true, e.turns, spell, e.min),
            spells::MP_GAIN => self.gain_mp(caster, target, roll, e.turns, spell, n),
            111 => self.gain_ap(caster, target, roll, e.turns, spell, n),
            168 | 169 => self.lose_points(caster, target, roll, e.turns, spell, e.id == 169, n),
            // 164 stores the first value on each target. 165 stores the second value on the caster.
            // 220 stores the first value, and only when it lasts at least one turn. -1 stores nothing.
            164 => self.fixed_value_buff(caster, target, e, e.min, spell, n),
            165 => self.fixed_value_buff(caster, caster, e, e.max, spell, n),
            220 => {
                if e.turns < 1 {
                    Vec::new()
                } else {
                    self.fixed_value_buff(caster, target, e, e.min, spell, n)
                }
            }
            // 171, 183 and 184 store the roll. 179 and 186 store it after the target's 782 and 781.
            // 171 is the loss read with 115. 179 comes off a spell heal's roll. 183, 184 and 186 feed the damage formula.
            // more summons (182) is a rolled buff like 183 and 184 (`applyEffect_182`)
            171 | 182 | 183 | 184 => self.rolled_buff(caster, target, e, roll, spell, n, false),
            // the return of spell holds the highest spell level it sends back, its second value (`applyEffect_106`);
            // without one it puts nothing
            106 if e.max == -1 => Vec::new(),
            106 => {
                let b = self.add_buff(target, caster, 106, e.max, e.turns, spell);
                vec![ServerMessage::FightBuff(gie_packet(&b, target, caster, spell, Some(e)))]
            }
            // the sacrifice holds 0 (`applyEffect_765`): the hits on the target go to its caster (`Fight::sacrifice`)
            765 => self.quiet_buff(caster, target, 765, e.turns, spell, Some(e)),
            179 | 186 => self.rolled_buff(caster, target, e, roll, spell, n, true),
            185 => self.rooted_summon(caster, e, cell),
            // a hidden target shows itself before the unbewitch (spec 43 R11)
            spells::UNBEWITCH => {
                let mut out = self.reveal(target, spell, n);
                out.extend(self.unbewitch(caster, target, n));
                out
            }
            spells::AP_STEAL => self.steal_points(caster, target, roll, seed, n, false, e.turns, spell),
            spells::MP_STEAL => self.steal_points(caster, target, roll, seed, n, true, e.turns, spell),
            spells::HEAL_EFFECT => {
                let stats = self.fighters.iter().find(|f| f.id == caster).map(|f| f.stats.clone()).unwrap_or_default();
                let cut = self.total_stats(target).get(179).max(0);
                let healed = self.heal_target(target, formulas::heal((roll - cut).max(0), &stats));
                vec![game(Some(n), FightAction::Heal { source: caster, target, amount: healed })]
            }
            666 => Vec::new(),
            776 => {
                if roll == -1 {
                    Vec::new()
                } else {
                    self.buff_effect(caster, target, e, roll, spell, n)
                }
            }
            780 => self.effect_780(caster, cell, e, n),
            783 => self.effect_783(grid, caster, cell, n),
            784 => self.effect_784(n),
            786 | 787 => self.store_flag(caster, target, e, spell),
            _ => Vec::new(),
        }
    }

    /// Gives `amount` life to the fighter `id`, up to its maximum life, and returns what it got (0 when less than 1 is
    /// due: the game sends no heal below 1). Used by the heal spell (108).
    pub(super) fn heal_target(&mut self, id: i64, amount: i64) -> i64 {
        let Some(f) = self.fighter_mut(id) else { return 0 };
        let missing = (f.max_life - f.life).max(0);
        let healed = amount.min(missing);
        if healed < 1 {
            return 0;
        }
        f.life += healed;
        healed
    }

    /// The damage of a direct hit of effect `effect` from `caster` on `target` before the target's life is taken: the
    /// roll `roll` through `formulas::damage_scaled` (the caster's characteristics and damage, the target's
    /// resistances). A character is a fighter with no monster sheet, no summoner and no clone flag. Both fighters
    /// count with their buffs ([`Fight::total_stats`]). The target's 164 then takes that percent off, including a buff
    /// that lasts the whole fight.
    ///
    /// Returns that damage and the damage the target's armours took off (`GA;105` when above 0).
    pub(super) fn damage_before_hit(&self, caster: i64, target: i64, effect: u32, roll: i64) -> (i64, i64) {
        let element =
            Element::of_damage_effect(effect).or_else(|| Element::of_steal_effect(effect)).unwrap_or(Element::Neutral);
        if self.fighters.iter().all(|f| f.id != caster) || self.fighters.iter().all(|f| f.id != target) {
            return (0, 0);
        }
        let (from_stats, to_stats) = (self.total_stats(caster), self.total_stats(target));
        let armour = self.armour_of(target, element, &to_stats);
        let mut v = formulas::damage_scaled(
            roll,
            self.strike_scale,
            element,
            &from_stats,
            self.counts_as_character(caster),
            &Target { stats: &to_stats, is_character: self.counts_as_character(target) },
            armour,
        );
        v = formulas::reduce_by_percent(v, to_stats.get(164));
        (v, armour)
    }

    /// Takes `raw` damage from `target`'s life as the game does: a character loses a tenth of the damage from its
    /// maximum life (`formulas::erosion`), then the damage is cut to the life left. A negative `raw` is a heal (the
    /// effect 79), capped at the maximum life. Returns the life taken, negative when the target was healed.
    pub(super) fn take_life(&mut self, target: i64, raw: i64) -> i64 {
        if self.fighters.iter().all(|f| f.id != target) {
            return 0;
        }
        let to_character = self.counts_as_character(target);
        if to_character {
            *self.eroded.entry(target).or_insert(0) += formulas::erosion(raw);
        }
        let Some(f) = self.fighter_mut(target) else { return 0 };
        if to_character {
            f.max_life -= formulas::erosion(raw);
        }
        let before = f.life;
        let v = raw.min(before.max(0));
        f.life = (before - v).min(f.max_life);
        let taken = before - f.life;
        if f.life <= 0 {
            self.kill_summons(target);
            self.note_death(target);
        }
        taken
    }

    /// Buff 786: after life is taken, the attacker gains that much, capped at the life it is missing.
    /// The packet is sent even when the gain is 0. A heal (`taken` of 0 or less) does nothing.
    pub(super) fn life_tree(&mut self, attacker: i64, holder: i64, taken: i64, n: u32) -> Vec<ServerMessage> {
        if taken <= 0 {
            return Vec::new();
        }
        let armed = self.fighters.iter().any(|f| f.id == holder && f.buffs.iter().any(|b| b.effect == 786));
        if !armed {
            return Vec::new();
        }
        let heal = taken.min(self.missing_life(attacker).max(0));
        if let Some(f) = self.fighter_mut(attacker) {
            f.life += heal;
        }
        vec![game(Some(n), FightAction::Life { source: holder, target: attacker, delta: heal })]
    }

    /// Effects 786 and 787: a buff of the line's first field, `GIE` only. 787 also keeps the line for the end of the turn.
    fn store_flag(&mut self, caster: i64, target: i64, e: &Effect, spell: u32) -> Vec<ServerMessage> {
        let b = self.add_buff(target, caster, e.id, e.min, e.turns, spell);
        if e.id == 787 {
            if let Some(last) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
                last.on_hit = Some(e.clone());
            }
        }
        vec![ServerMessage::FightBuff(gie_packet(&b, target, caster, spell, Some(e)))]
    }

    /// Effect 780: the last dead fighter of the caster's team (a character wins over a later monster) stands on `cell`
    /// with life cut by the percent the first field is short of 100. The caster becomes its summoner. It is placed in
    /// the turn order just after the caster.
    fn effect_780(&mut self, caster: i64, cell: i32, e: &Effect, n: u32) -> Vec<ServerMessage> {
        let team = self.team_of(caster);
        let mut last = None;
        let mut player = None;
        for &id in &self.dead.clone() {
            if self.left.contains(&id) {
                continue;
            }
            let Some(f) = self.fighters.iter().find(|f| f.id == id) else { continue };
            if f.team != team || f.life > 0 {
                continue;
            }
            last = Some(id);
            if is_player(f) {
                player = Some(id);
            }
        }
        let Some(id) = player.or(last) else { return Vec::new() };
        if let Some(f) = self.fighter_mut(id) {
            let vitality: i64 = f.buffs.iter().filter(|b| b.effect == VITALITY_BUFF).map(|b| b.value).sum();
            f.life -= vitality;
            f.max_life -= vitality;
            f.buffs.clear();
            f.summoner = Some(caster);
        }
        self.order.retain(|&x| x != id);
        if let Some(pos) = self.order.iter().position(|&x| x == caster) {
            self.order.insert(pos + 1, id);
            self.current = pos;
        }
        self.put_on(id, cell);
        let max = self.fighters.iter().find(|f| f.id == id).map(|f| f.max_life).unwrap_or(0);
        let life = (max - (100 - e.min).max(0) * max / 100).max(0);
        if let Some(f) = self.fighter_mut(id) {
            f.life = life;
        }
        self.dead.retain(|&x| x != id);
        let body = self.revive_line(id);
        let order_text = ServerMessage::TurnOrder(self.order.clone()).write();
        vec![
            self.positions(),
            ServerMessage::GameAction { action: Some(n), kind: 780, fields: vec![id.to_string(), body] },
            ServerMessage::TurnOrder(self.order.clone()),
            self.states(),
            ServerMessage::GameAction { action: Some(n), kind: 999, fields: vec![id.to_string(), order_text] },
        ]
    }

    /// The `+` body of a fighter brought back by effect 780. A monster line shows the maximum life. No look gives `+`.
    fn revive_line(&self, id: i64) -> String {
        let Some(f) = self.fighters.iter().find(|f| f.id == id) else { return "+".to_owned() };
        if let Some(look) = self.monster_looks.get(&id) {
            return monster_line(f, look);
        }
        if let Some(hero) = self.hero_lines.get(&id) {
            let line = HeroLine { cell: f.cell, id: f.id, team: f.team, life: f.life, ..hero.clone() };
            return write_hero_line(&line, '+', false);
        }
        "+".to_owned()
    }

    /// Effect 783: the living fighter on the next diagonal, in the direction of the cast, is pushed onto the cast cell.
    /// State 6 and a static summon do not move. The push stops on the cell before one that is blocked, and on a trap.
    /// `GA;5` names the caster. The move is settled at once.
    fn effect_783(&mut self, grid: &Grid, caster: i64, cell: i32, n: u32) -> Vec<ServerMessage> {
        let from = self.cell_of(caster);
        let Some(dir) = sight::straight_direction(grid, from, cell) else { return Vec::new() };
        let neighbour = grid.neighbor(from, dir, true);
        let Some(target) = self.fighter_on_cell(neighbour) else { return Vec::new() };
        let blocked = self.fighters.iter().any(|f| {
            f.id == target
                && (f.states.contains_key(&ROOTED_STATE) || f.template.is_some_and(|m| STATIC_SUMMONS.contains(&m)))
        });
        if blocked {
            return Vec::new();
        }
        let mut at = neighbour;
        let mut reached = false;
        for _ in 0..50 {
            let next = grid.neighbor(at, dir, true);
            if next < 0 {
                return Vec::new();
            }
            if next == cell {
                reached = true;
                break;
            }
            at = next;
        }
        if !reached {
            return Vec::new();
        }
        let dest = self.push_limit(grid, from, cell, dir).unwrap_or(cell);
        let old = self.cell_of(target);
        let carried = self.fighters.iter().find(|f| f.id == target).and_then(|f| f.carrying);
        let mut out =
            vec![game(Some(n), FightAction::Displace { kind: 5, actor: caster, target, cell: CellId(dest as u16) })];
        self.put_on(target, dest);
        out.extend(self.set_down(target, old, n));
        if let Some(c) = carried {
            if self.fighters.iter().any(|f| f.id == c && f.carried_by.is_none()) {
                out.extend(self.after_move(grid, c));
            }
        }
        out.extend(self.after_move(grid, target));
        out
    }

    /// The cell a push toward `end` stops on: the cell before one that is not walkable or that any fighter holds
    /// (a dead fighter holds its cell), or the cell of a trap the push steps on. None keeps `end`.
    fn push_limit(&self, grid: &Grid, start: i32, end: i32, dir: u8) -> Option<i32> {
        let mut current = grid.neighbor(start, dir, true);
        if current < 0 {
            return Some(start);
        }
        while current != end {
            let next = grid.neighbor(current, dir, true);
            if next < 0 || !grid.walkable(next, true) || self.fighters.iter().any(|f| f.cell == next) {
                return Some(current);
            }
            current = next;
            if self.traps.iter().any(|t| grid.distance(t.cell, current) <= t.size as i32) {
                return Some(current);
            }
        }
        None
    }

    /// Effect 784: each living fighter that is not already home moves there when nobody, living or dead, holds the cell.
    /// Several passes let a chain of homes free itself. `GA;4` names the fighter that moves.
    fn effect_784(&mut self, n: u32) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        let passes = self.fighters.len().saturating_sub(1);
        for _ in 0..passes {
            let ids: Vec<i64> = self.fighters.iter().map(|f| f.id).collect();
            for id in ids {
                let Some(home) = self.start_cells.get(&id).copied() else { continue };
                let Some(f) = self.fighters.iter().find(|f| f.id == id) else { continue };
                if f.life <= 0 || f.cell == home || self.fighters.iter().any(|o| o.cell == home) {
                    continue;
                }
                self.put_on(id, home);
                out.push(game(
                    Some(n),
                    FightAction::Displace { kind: 4, actor: id, target: id, cell: CellId(home as u16) },
                ));
            }
        }
        out
    }

    /// The roll adjusted by the target's buffs 782 (the line's maximum, or the minimum when the maximum is -1) and 781
    /// (the minimum). Both are read on the target, and only a buff with turns left counts.
    fn bound_by_target(&self, target: i64, e: &Effect, value: i64) -> i64 {
        let has = |effect: u32| {
            self.fighters
                .iter()
                .find(|f| f.id == target)
                .is_some_and(|f| f.buffs.iter().any(|b| b.effect == effect && b.turns > 0))
        };
        if has(782) {
            if e.max == -1 {
                e.min
            } else {
                e.max
            }
        } else if has(781) {
            e.min
        } else {
            value
        }
    }

    /// A heal spell (81, and 143 except spell 450): the target's 179 comes off the roll first (floor 0), then the spell
    /// heal formula on the caster's totals, capped at the life missing. The packet is `GA;108` with no element colour.
    /// Spell 450 keeps the reduced roll and skips the formula. The half returned by a life steal is not reduced here.
    fn heal_now(&mut self, caster: i64, target: i64, roll: i64, e: &Effect, n: u32, raw: bool) -> Vec<ServerMessage> {
        let adjusted = self.bound_by_target(target, e, roll);
        let reduced = (adjusted - self.total_stats(target).get(179).max(0)).max(0);
        let amount = if raw { reduced } else { formulas::heal(reduced, &self.total_stats(caster)) };
        let healed = self.heal_target(target, amount);
        vec![game(Some(n), FightAction::Heal { source: caster, target, amount: healed })]
    }

    /// Effect 81, and the shared immediate-or-stored heal. `same_team_spell` (521 for 81) heals only the caster's team
    /// when the heal is immediate. With turns above 0 the buff is stored and does not tick.
    #[allow(clippy::too_many_arguments)]
    fn heal_or_store(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        roll: i64,
        spell: u32,
        n: u32,
        same_team_spell: u32,
    ) -> Vec<ServerMessage> {
        if !self.alive(target) {
            return Vec::new();
        }
        if e.turns <= 0 {
            if spell == same_team_spell && self.team_of(caster) != self.team_of(target) {
                return Vec::new();
            }
            let mut out = self.heal_now(caster, target, roll, e, n, false);
            // the 81 heals with the colour of the element 3 (the third field of the `GA;108`)
            if e.id == 81 {
                for m in &mut out {
                    if let ServerMessage::GameAction { kind: 108, fields, .. } = m {
                        if let Some(last) = fields.last_mut() {
                            last.push_str(",2");
                        }
                    }
                }
            }
            out
        } else {
            self.quiet_buff(caster, target, e.id, e.turns, spell, Some(e))
        }
    }

    /// Effect 143. Spell 470 heals the caster's team at once and never stores a buff. Otherwise a buff 87 of spell
    /// 1009 on the target deals that percent damage instead of healing. Spell 450 uses the roll with no heal formula.
    /// With turns above 0 the buff is stored and does not tick.
    #[allow(clippy::too_many_arguments)]
    fn heal_143(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        roll: i64,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        if !self.alive(target) {
            return Vec::new();
        }
        if spell == 470 {
            if self.team_of(caster) != self.team_of(target) {
                return Vec::new();
            }
            return self.heal_now(caster, target, roll, e, n, false);
        }
        if e.turns > 0 {
            return self.quiet_buff(caster, target, 143, e.turns, spell, Some(e));
        }
        if let Some(out) = self.heal_as_percent(target, seed, n) {
            return out;
        }
        self.heal_now(caster, target, roll, e, n, spell == 450)
    }

    /// The buff 87 of spell 1009, applied once as percent damage (its turns forced to 0) instead of a heal.
    fn heal_as_percent(&mut self, target: i64, seed: u64, n: u32) -> Option<Vec<ServerMessage>> {
        let found = self
            .fighters
            .iter()
            .find(|f| f.id == target)
            .and_then(|f| f.buffs.iter().find(|b| b.effect == 87 && b.spell == 1009 && b.turns > 0).cloned())?;
        let mut line = found.over_time.unwrap_or_else(|| Effect::new(87, found.value, found.value));
        line.id = 87;
        line.turns = 0;
        Some(self.percent_life_damage(None, found.caster, target, &line, found.spell, seed, n))
    }

    /// Effect 130. With turns above 0, a stored buff of value 0. Otherwise the roll leaves a character (never below 0)
    /// and the caster, when it is a character, gains that whole roll. A target that is not a character gives 0. The
    /// caster still gains the rolled amount when the target had less.
    fn steal_kamas(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        roll: i64,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        if e.turns > 0 {
            return self.quiet_buff(caster, target, 130, e.turns, spell, Some(e));
        }
        if !self.heroes.contains(&caster) {
            return Vec::new();
        }
        let mut amount = roll;
        if self.kind() != 0 && self.heroes.contains(&target) {
            if let Some(f) = self.fighter_mut(target) {
                f.kamas = (f.kamas - amount).max(0);
            }
        } else {
            amount = 0;
        }
        if let Some(f) = self.fighter_mut(caster) {
            f.kamas += amount;
        }
        vec![ServerMessage::GameAction {
            action: Some(n),
            kind: 130,
            fields: vec![caster.to_string(), amount.to_string()],
        }]
    }

    /// Effect 141: the target dies from the life it has left. Monster 1088 is spared. A buff 765 whose caster is alive
    /// redirects the death. No life packet.
    fn kill_target(&mut self, target: i64, n: u32) -> Vec<ServerMessage> {
        if self.fighters.iter().any(|f| f.id == target && f.template == Some(1088)) {
            return Vec::new();
        }
        let (victim, mut out) = self.sacrifice_target(target, n);
        let life = self.fighters.iter().find(|f| f.id == victim).map(|f| f.life.max(0)).unwrap_or(0);
        if life > 0 {
            self.take_life(victim, life);
        }
        out.extend(self.free_dead_carriers(n));
        out
    }

    /// Effect 144: one buff 145 with the roll adjusted by the target's 782 and 781, then a second 145 from a new draw
    /// (no adjustment). The second is put even when the first roll is -1. The draw is taken again for each target.
    #[allow(clippy::too_many_arguments)]
    fn damage_malus(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        roll: i64,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let mut line = e.clone();
        line.id = 145;
        let mut out = Vec::new();
        if roll != -1 {
            let adjusted = self.bound_by_target(target, e, roll);
            out.extend(self.buff_effect(caster, target, &line, adjusted, spell, n));
        }
        let second = spells::draw(e.clone(), seed.wrapping_add(0x0144));
        if second != -1 {
            out.extend(self.buff_effect(caster, target, &line, second, spell, n));
        }
        out
    }

    /// Effects 171, 183 and 184 store `roll`. Effects 179 and 186 store it after the target's buffs 782 and 781.
    /// A roll of -1 stores nothing. There is no carry of the adjusted roll from one target to the next.
    #[allow(clippy::too_many_arguments)]
    fn rolled_buff(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        roll: i64,
        spell: u32,
        n: u32,
        bound: bool,
    ) -> Vec<ServerMessage> {
        if roll == -1 {
            return Vec::new();
        }
        let value = if bound { self.bound_by_target(target, e, roll) } else { roll };
        self.buff_effect(caster, target, e, value, spell, n)
    }

    /// Effect 320, once for the whole zone: each target gets a buff 116 of the line's first value, and the caster gets
    /// one buff 117 of the sum when the sum is not 0. The characteristics are not changed a second time.
    pub(super) fn effect_320(
        &mut self,
        caster: i64,
        targets: &[i64],
        e: &Effect,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        let mut total = 0;
        for &target in targets {
            let mut line = e.clone();
            line.id = 116;
            out.extend(self.buff_effect(caster, target, &line, e.min, spell, n));
            total += e.min;
        }
        if total != 0 {
            let mut line = e.clone();
            line.id = 117;
            out.extend(self.buff_effect(caster, caster, &line, total, spell, n));
        }
        out
    }

    /// A buff of a fixed `value` (effects 164, 165 and 220). A value of -1 stores nothing. The packet is `GA` and `GIE`.
    fn fixed_value_buff(
        &mut self,
        caster: i64,
        holder: i64,
        e: &Effect,
        value: i64,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        if value == -1 {
            return Vec::new();
        }
        self.buff_effect(caster, holder, e, value, spell, n)
    }

    /// Effect 220, after the hit is fully scaled and after effect 107: the target's buff 220 (the line's first field)
    /// comes off that damage, capped at the damage, and the caster loses that life. `GA;107` names actor `-1`;
    /// `GA;100` shows the life the caster lost. A character loses the tenth, as any life loss does. Nothing when the
    /// caster is the target, the damage is 0 or less, or the buff is 0 or less. Percent-of-life damage does not come here.
    fn return_to_caster(&mut self, caster: i64, target: i64, mut raw: i64, n: u32) -> (i64, Vec<ServerMessage>) {
        if caster == target || raw <= 0 {
            return (raw, Vec::new());
        }
        let value = self.total_stats(target).get(220).max(0);
        if value <= 0 {
            return (raw, Vec::new());
        }
        let cut = value.min(raw);
        raw -= cut;
        let lost = self.take_life(caster, cut);
        let out = vec![
            ServerMessage::GameAction {
                action: Some(n),
                kind: 107,
                fields: vec!["-1".into(), format!("{target},{cut}")],
            },
            game(Some(n), FightAction::Life { source: caster, target: caster, delta: -lost }),
        ];
        (raw, out)
    }

    /// Templates 232, 233, 423, 1045 and 1071 react to a hit or to a loss of points. Any other template does nothing.
    /// `worth` is the line's first field for an AP loss and 0 otherwise.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_monsters(
        &mut self,
        caster: i64,
        target: i64,
        effect: u32,
        spell: u32,
        n: u32,
        worth: i64,
    ) -> Vec<ServerMessage> {
        let template = self.fighters.iter().find(|f| f.id == target).and_then(|f| f.template);
        match template {
            Some(232) => self.template_232(caster, target, spell, n),
            Some(233) => self.template_233(caster, target, effect, spell, n),
            Some(423) => self.template_423(caster, target, effect, n),
            Some(1045) => self.template_1045(caster, target, effect, n),
            Some(1071) => self.template_1071(caster, target, effect, spell, n, worth),
            _ => Vec::new(),
        }
    }

    /// Template 1071. An AP loss with no duration stores buff 111 of `worth` for one turn and does not give the points.
    /// A hit of an element, and only while buff 214 is on, stores four buffs of 50 for four turns (spell 1039, not
    /// removable) and one `GA;1039`. Effects 100 and 95 do not react.
    #[allow(clippy::too_many_arguments)]
    fn template_1071(
        &mut self,
        caster: i64,
        target: i64,
        effect: u32,
        spell: u32,
        n: u32,
        worth: i64,
    ) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        if effect == 101 {
            let b = self.add_buff(target, target, 111, worth, 1, spell);
            out.push(ServerMessage::FightBuff(gie_packet(&b, target, target, spell, None)));
            out.push(game(
                Some(n),
                FightAction::Points { kind: 111, actor: target, target, delta: worth, turns: None },
            ));
        }
        let armed =
            self.fighters.iter().find(|f| f.id == target).is_some_and(|f| f.buffs.iter().any(|b| b.effect == 214));
        if !armed {
            return out;
        }
        let Some(stats) = (match effect {
            99 | 94 => Some([218u32, 210, 211, 212]),
            98 | 93 => Some([217, 210, 211, 213]),
            97 | 92 => Some([215, 212, 211, 213]),
            96 | 91 => Some([216, 212, 210, 213]),
            _ => None,
        }) else {
            return out;
        };
        for stat in stats {
            let b = self.add_buff(target, target, stat, 50, 4, 1039);
            if let Some(last) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
                last.debuffable = false;
            }
            out.push(ServerMessage::FightBuff(gie_packet(&b, target, target, 1039, None)));
        }
        out.push(ServerMessage::GameAction {
            action: Some(n),
            kind: 1039,
            fields: vec![caster.to_string(), format!("{target},,1")],
        });
        out
    }

    /// Template 232: while any buff 112 is on (a duration of -1 counts), add another 112 of 5 for the whole fight.
    /// The packet is `GA;112` only. The stored id stays 112. One hit adds one buff.
    fn template_232(&mut self, caster: i64, target: i64, spell: u32, n: u32) -> Vec<ServerMessage> {
        let armed =
            self.fighters.iter().find(|f| f.id == target).is_some_and(|f| f.buffs.iter().any(|b| b.effect == 112));
        if !armed {
            return Vec::new();
        }
        self.add_buff(target, caster, 112, 5, -1, spell);
        vec![game(Some(n), FightAction::Buff { effect: 112, caster, target, value: 5, turns: -1 })]
    }

    /// Template 233. Effects 168 and 101 give one MP to this fighter now, with a buff 128 of 2 turns whose caster is
    /// the spell caster. Effects 169 and 127 give one AP the same way (buff 111). Effects 100 and 97 take life from
    /// the spell caster, up to 200 and capped at the life it is missing (0 when full), with no erosion. The packet is
    /// still `GA;108` naming this fighter.
    fn template_233(&mut self, caster: i64, target: i64, effect: u32, spell: u32, n: u32) -> Vec<ServerMessage> {
        match effect {
            168 | 101 => self.template_233_points(caster, target, effect, 128, true, spell, n),
            169 | 127 => self.template_233_points(caster, target, effect, 111, false, spell, n),
            100 | 97 => {
                let amount = 200.min(self.missing_life(caster)).max(0);
                if let Some(f) = self.fighter_mut(caster) {
                    f.life = (f.life - amount).max(0);
                }
                self.note_death(caster);
                vec![game(Some(n), FightAction::Heal { source: caster, target, amount })]
            }
            _ => Vec::new(),
        }
    }

    /// One point buff of template 233, plus one AP or MP on the template fighter now.
    #[allow(clippy::too_many_arguments)]
    fn template_233_points(
        &mut self,
        caster: i64,
        target: i64,
        trigger: u32,
        buff: u32,
        mp: bool,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        let b = self.add_buff(target, caster, buff, 1, 2, spell);
        self.give_points(target, mp, 1);
        vec![
            ServerMessage::FightBuff(gie_packet(&b, target, caster, spell, None)),
            game(Some(n), FightAction::Buff { effect: trigger as i32, caster, target, value: 1, turns: 2 }),
        ]
    }

    /// Template 423: one element state comes on and the other three go off. `GA;950` is sent for a state that was on
    /// and for the state that comes on. The states are written directly, not through effect 950.
    /// Template 1045: a damage or steal of the even-numbered lines (93, 94, 98, 99) puts the state 30 on and takes the
    /// state 29 off; the odd-numbered lines (91, 92, 96, 97) do the reverse. The state goes on first, then the other off.
    fn template_1045(&mut self, caster: i64, target: i64, effect: u32, n: u32) -> Vec<ServerMessage> {
        let (on, off) = match effect {
            93 | 94 | 98 | 99 => (30, 29),
            91 | 92 | 96 | 97 => (29, 30),
            _ => return Vec::new(),
        };
        let Some(f) = self.fighter_mut(target) else { return Vec::new() };
        f.states.insert(on, 1);
        let mut out = vec![game(Some(n), FightAction::State { caster, target, state: on, on: true })];
        if self.fighter_mut(target).is_some_and(|f| f.states.remove(&off).is_some()) {
            out.push(game(Some(n), FightAction::State { caster, target, state: off, on: false }));
        }
        out
    }

    fn template_423(&mut self, caster: i64, target: i64, effect: u32, n: u32) -> Vec<ServerMessage> {
        let Some((on, clear)) = (match effect {
            99 | 94 => Some((37, [38, 36, 35])),
            98 | 93 => Some((35, [38, 36, 37])),
            97 | 92 => Some((38, [35, 36, 37])),
            96 | 91 => Some((36, [35, 38, 37])),
            _ => None,
        }) else {
            return Vec::new();
        };
        let Some(f) = self.fighter_mut(target) else { return Vec::new() };
        let mut out = Vec::new();
        for state in clear {
            if f.states.remove(&state).is_some() {
                out.push(game(Some(n), FightAction::State { caster, target, state, on: false }));
            }
        }
        f.states.insert(on, 1);
        out.push(game(Some(n), FightAction::State { caster, target, state: on, on: true }));
        out
    }

    /// Records a cast of `spell` by `caster` on `target` (a fighter, or none for an empty cell) that waits `cooldown`
    /// turns before the spell can be cast again.
    pub fn record_launch(&mut self, caster: i64, spell: u32, target: Option<i64>, cooldown: u32) {
        if let Some(f) = self.fighter_mut(caster) {
            f.launched.push(Launch { spell, target, cooldown: i32::try_from(cooldown).unwrap_or(i32::MAX) });
        }
    }

    /// The casts of `spell` by `caster` that count for its limits now.
    pub fn launches(&self, caster: i64, spell: u32) -> Vec<Launch> {
        self.fighters
            .iter()
            .find(|f| f.id == caster)
            .map_or_else(Vec::new, |f| f.launched.iter().filter(|l| l.spell == spell).copied().collect())
    }

    /// Whether `caster` has a cast of `spell` whose wait is not over yet.
    pub fn on_cooldown(&self, caster: i64, spell: u32) -> bool {
        self.launches(caster, spell).iter().any(|l| l.cooldown > 0)
    }

    /// The turn of `id` ends: its casts lose one turn of wait and those that reach zero or less are forgotten
    ///.
    pub(super) fn count_down_launches(&mut self, id: i64) {
        if let Some(f) = self.fighter_mut(id) {
            f.launched.retain_mut(|l| {
                l.cooldown -= 1;
                l.cooldown > 0
            });
        }
    }
}

#[cfg(test)]
mod tests;
