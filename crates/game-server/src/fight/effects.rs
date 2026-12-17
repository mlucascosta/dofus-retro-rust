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

/// The direction checks of a launch from `from` to `cell` (spec 43, volta 3; spec 44 §62), in the game's order:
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

    /// Whether `caster` standing on `from` reaches `cell` with `l` (spec 43, volta 3 rules): the distance is in its range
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
    /// (effect 115), then the agility's divisor ([`formulas::critical_rate`]), then one draw of 1 to that rate.
    /// Monsters do not come here (their rate is the spell's, spec 43, volta 3).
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
            // the summons and the clone (181, 180) act once from the caster, on the cell of the cast
            let self_buff = e.id == INVISIBILITY_EFFECT && SELF_INVISIBILITY_SPELLS.contains(&spell);
            // the carry takes the first fighter of the cell, the zone and the target number do not count (spec 43 R12)
            let mut targets =
                if e.id == 180 || e.id == 181 || e.id == spells::TELEPORT_EFFECT || self_buff || e.id == THROW_EFFECT {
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
                out.extend(self.punishment_damage(caster, &targets, e, spell, seed, n));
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
            // the Odorat (115) draws once for its AP and MP effects: every target gets the first target's points
            let repeated = spell == 115 && matches!(e.id, 111 | 128 | 168 | 169);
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
    /// (108) gives the target life up to its maximum. Other effects are not applied yet (spec 43), so they send nothing.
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
            out.extend(self.steal_life(caster, target, e.id, roll, spell, seed, n));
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
    #[allow(clippy::too_many_arguments)] // the steal needs the caster, the target, the effect, the roll, the spell, the seed and the action
    fn steal_life(
        &mut self,
        caster: i64,
        target: i64,
        effect: u32,
        roll: i64,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let (raw, armour) = self.damage_before_hit(caster, target, effect, roll);
        let (raw, mut out) = self.on_hit_buffs(caster, target, seed, n, spell, raw);
        let v = self.take_life(target, raw);
        let heal = self.heal_target(caster, v / 2);
        out.extend(armour_message(caster, target, armour, n));
        out.push(game(Some(n), FightAction::Life { source: caster, target, delta: -v }));
        out.extend(self.free_dead_carriers(n));
        out.push(game(Some(n), FightAction::Life { source: target, target: caster, delta: heal }));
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
            672 => self.punishment_damage(caster, &[target], e, spell, seed, n),
            // the life effects with turns put a buff, which only the 89 lets act at the start of the turn (spec 43 R18)
            82 | 85..=88 | 89 if e.turns > 0 => self.dormant_buff(caster, target, e, spell),
            85..=89 | 671 => self.percent_life_damage(caster, target, e, spell, seed, n),
            96..=100 => {
                let (raw, armour) = self.damage_before_hit(caster, target, e.id, roll);
                let (raw, mut out) = self.on_hit_buffs(caster, target, seed, n, spell, raw);
                out.extend(armour_message(caster, target, armour, n));
                let v = self.take_life(target, raw);
                out.push(game(Some(n), FightAction::Life { source: caster, target, delta: -v }));
                out.extend(self.free_dead_carriers(n));
                out
            }
            82 | 91..=95 => self.steal_life(caster, target, e.id, roll, spell, seed, n),
            id if is_buff(id) => self.buff_effect(caster, target, e, roll, spell, n),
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
                let mut out = self.displace_target(grid, caster, target, e.min, e.id == spells::PULL_EFFECT, n);
                out.extend(self.after_move(grid, target));
                out
            }
            spells::AP_REMOVAL => self.remove_points(caster, target, roll, seed, n, false, e.turns, spell),
            spells::MP_REMOVAL => self.remove_points(caster, target, roll, seed, n, true, e.turns, spell),
            spells::MP_GAIN => self.gain_mp(caster, target, roll, e.turns, spell, n),
            111 => self.gain_ap(caster, target, roll, e.turns, spell, n),
            168 | 169 => self.lose_points(caster, target, roll, e.turns, spell, e.id == 169, n),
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
                let healed = self.heal_target(target, formulas::heal(roll, &stats));
                vec![game(Some(n), FightAction::Heal { source: caster, target, amount: healed })]
            }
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
    /// roll `roll` through `formulas::damage_with_armour` (the caster's characteristics and damage, the target's
    /// resistances; characters are team 0). Both fighters count with their buffs ([`Fight::total_stats`]).
    ///
    /// Returns that damage and the damage the target's armours took off (`GA;105` when above 0).
    pub(super) fn damage_before_hit(&self, caster: i64, target: i64, effect: u32, roll: i64) -> (i64, i64) {
        let element =
            Element::of_damage_effect(effect).or_else(|| Element::of_steal_effect(effect)).unwrap_or(Element::Neutral);
        let Some(from) = self.fighters.iter().find(|f| f.id == caster) else { return (0, 0) };
        let Some(to) = self.fighters.iter().find(|f| f.id == target) else { return (0, 0) };
        let (from_team, to_character) =
            (if from.summoner.is_some() { 1 } else { from.team }, to.team == 0 && to.summoner.is_none());
        let (from_stats, to_stats) = (self.total_stats(caster), self.total_stats(target));
        let armour = self.armour_of(target, element, &to_stats);
        let v = formulas::damage_scaled(
            roll,
            self.strike_scale,
            element,
            &from_stats,
            from_team == 0,
            &Target { stats: &to_stats, is_character: to_character },
            armour,
        );
        (v, armour)
    }

    /// Takes `raw` damage from `target`'s life as the game does: a character loses a tenth of the damage from its
    /// maximum life (`formulas::erosion`), then the damage is cut to the life left. A negative `raw` is a heal (the
    /// effect 79), capped at the maximum life. Returns the life taken, negative when the target was healed.
    pub(super) fn take_life(&mut self, target: i64, raw: i64) -> i64 {
        let Some(to_character) =
            self.fighters.iter().find(|f| f.id == target).map(|f| f.team == 0 && f.summoner.is_none())
        else {
            return 0;
        };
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
        }
        taken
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
