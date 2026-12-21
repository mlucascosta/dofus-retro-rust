//! Monster AI: the IA turns (IA 1, 2 and 3), the IA 102 monster and the IA 100 monster, the spell choice and the move helpers.

use super::*;

/// One item of a list of IA 1 (spec 44 §29): a cast of a spell on a fighter, or the walk that brings the monster to a
/// cast of its spell on that fighter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ia1Item {
    Cast {
        goal: i64,
        spell: u32,
        level: u8,
    },
    Walk {
        goal: i64,
        spell: u32,
        level: u8,
    },
    /// A teleport (effect 4) of the attack list of IA 2 and IA 3, on the cell the game gives (spec 44 §61).
    TeleportCast {
        goal: i64,
        spell: u32,
        level: u8,
        cell: i32,
    },
    /// A ranged cast of IA 2 and IA 3 on the cell the game guesses for a hidden foe (spec 44 §89).
    CastAt {
        goal: i64,
        spell: u32,
        level: u8,
        cell: i32,
    },
}

/// The order in which the game's hash map walks `keys` (inserted in the order given), as indexes into `keys`
/// (spec 44 §56). The table starts at 16 buckets and doubles when the entries pass 75% of it; a bucket index is
/// `hash & (buckets - 1)` with `hash = h ^ (h >>> 16)` and `h` the key as a 32-bit `int`; inside a bucket the entries keep
/// their insertion order. The trees of a crowded bucket (eight or more entries) are not reproduced: a table this small
/// never gets one (spec 44 R10, 5a).
pub(super) fn hash_bucket_order(keys: &[i64]) -> Vec<usize> {
    let mut buckets = 16usize;
    while keys.len() > buckets * 3 / 4 {
        buckets *= 2;
    }
    let bucket = |key: i64| {
        let h = key as i32 as u32;
        ((h ^ (h >> 16)) as usize) & (buckets - 1)
    };
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by_key(|&i| bucket(keys[i]));
    order
}

/// The middle value of a jet, (spec 44 §38): `(1 + faces) / 2 * count + add`. Zero when the jet
/// does not read (the game's `catch`). Ours: the jet is the dice of the effect in `feiticos.txt`.
pub(super) fn middle_jet(e: &spells::Effect) -> i64 {
    e.dice.as_ref().map_or(0, |d| (1 + d.faces) / 2 * d.count + d.add)
}

/// The influence of one effect for (spec 44 §38, the game's table). Effect 265 falls through to
/// 765 in the game, so it is -1000 as 765 is.
pub(super) fn effect_influence(e: &spells::Effect) -> i64 {
    let mid = middle_jet(e);
    match e.id {
        5 => 500 * mid,
        77 | 84 => 1500 * mid,
        89 => 200 * mid,
        91..=95 => 150 * mid,
        96..=100 => 100 * mid,
        101 => 1000 * mid,
        106 => -900,
        111 => -1000 * mid,
        121 => -100 * mid,
        127 => 1000 * mid,
        128 => -1000 * mid,
        131 => 300 * mid,
        132 => 2000,
        138 => -50 * mid,
        150 => -2000,
        168 | 169 => 1000 * mid,
        210..=214 => -300 * mid,
        215..=219 => 300 * mid,
        265 | 765 | 786 => -1000,
        _ => 0,
    }
}

/// (spec 44 §38): the sum of the effects' influence, taken away when the caster and the target share a
/// team and added otherwise.
pub(super) fn buff_influence(effects: &[spells::Effect], same_team: bool) -> i64 {
    effects.iter().map(|e| if same_team { -effect_influence(e) } else { effect_influence(e) }).sum()
}

/// The influence of a spell as a heal (spec 44 §15): 100 per middle value of each effect, and
/// zero when the spell has any effect that is not a heal (the game counts only pure heals). The middle of a jet is
/// the game's: `((1 + faces) / 2) * count + add`. Without dice (no jet in the pack) it is the mean of `min` and `max`
/// (ours, pending: spec 44 R9-OURS).
pub(super) fn heal_influence(effects: &[spells::Effect]) -> i64 {
    if effects.is_empty() || effects.iter().any(|e| e.id != spells::HEAL_EFFECT) {
        return 0;
    }
    effects
        .iter()
        .map(|e| {
            let middle = match &e.dice {
                Some(d) => ((1 + d.faces) / 2) * d.count + d.add,
                None => (e.min + e.max) / 2,
            };
            100 * middle
        })
        .sum()
}

/// The maximum of a jet: `count` times `faces`, plus `add` (spec 44 §48). Zero without a jet.
pub(super) fn max_jet(e: &spells::Effect) -> i64 {
    e.dice.as_ref().map_or(0, |d| d.count * d.faces + d.add)
}

/// of the game (spec 44 §46 and §48): the damage influence of a spell, summed over its effects. Not
/// the table of (`effect_influence`). Only the effects' jets count; no fight is passed.
pub(super) fn get_influence(effects: &[spells::Effect]) -> i64 {
    effects
        .iter()
        .map(|e| match e.id {
            91..=100 => 500 * middle_jet(e),
            101 => 1000 * max_jet(e),
            168 => 1500 * max_jet(e),
            950 => 2500,
            _ => middle_jet(e),
        })
        .sum()
}

/// The IA number of the barrel (spec 44 §86) and its steps per turn: the game builds it with 4.
pub const IA_107: u8 = 107;
const IA_107_STEPS: u8 = 4;
/// The barrel's throw and release spells.
const IA_107_THROW: u32 = 1674;
const IA_107_RELEASE: u32 = 1675;
/// The state of the soul: a barrel throws at allies that have it too.
const SOUL_STATE: i64 = 1;
/// The IA number of the boss helper (spec 44 §86) and its steps per turn: 3.
pub const HELPER_IA: u8 = 23;
const HELPER_STEPS: u8 = 3;

/// The salt of the draw of the cell of a trap of IA 2 and IA 3, apart from the others.
const TRAP_SALT: u64 = 0x5452_4150_0000_0005;

impl Fight {
    /// Whether monster `caster` may launch the level `l` now, at `cell` (or at no cell): AP, wait, per turn and per target
    /// (spec 43, launch rules). The per-target count needs the fighter on `cell`.
    pub(super) fn monster_may_launch(&self, caster: i64, spell: u32, l: &SpellLevel, cell: Option<i32>) -> bool {
        let Some(f) = self.fighters.iter().find(|f| f.id == caster) else { return false };
        if f.ap < l.ap || !states_allow(f, l) || self.on_cooldown(caster, spell) {
            return false;
        }
        let casts = self.launches(caster, spell);
        if l.per_turn > 0 && casts.len() >= l.per_turn as usize {
            return false;
        }
        let target =
            cell.and_then(|c| self.fighters.iter().find(|f| f.life > 0 && f.cell == c && f.carried_by.is_none()));
        match target {
            Some(t) if l.per_target > 0 => {
                casts.iter().filter(|c| c.target == Some(t.id)).count() < l.per_target as usize
            }
            _ => true,
        }
    }

    /// Records a cast of a monster at `cell` (the fighter there, if any) with the wait of its level.
    pub(super) fn record_monster_cast(&mut self, caster: i64, spell: u32, cell: i32, cooldown: u32) {
        let target =
            self.fighters.iter().find(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none()).map(|f| f.id);
        self.record_launch(caster, spell, target, cooldown);
    }

    /// The living enemy nearest to monster `id`, summons included, as IA 1 asks for it: the game walks its fight list
    /// (see `game_walk`) and keeps one only when it is strictly nearer, so on a tie the first one walked wins. A hidden
    /// fighter is no candidate (spec 44 R10, 3). IA 1 walks towards it and attacks it (spec 44 §2, phase 3).
    pub(super) fn nearest_foe(&self, grid: &Grid, id: i64) -> Option<i64> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (team, cell) = (me.team, me.cell);
        let mut best: Option<(i32, i64)> = None;
        for f in self
            .game_walk()
            .into_iter()
            .map(|i| &self.fighters[i])
            .filter(|f| f.team != team && f.life > 0 && !is_hidden(f))
        {
            let d = grid.distance(cell, f.cell);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, f.id));
            }
        }
        best.map(|(_, foe)| foe)
    }

    /// The living foes of fighter `id`, not hidden (spec 44 §21, §56 and R10, 3). The game picks them by life,
    /// lowest first, the first of the walk wins a tie, and returns them in a hash map keyed by id: its callers walk that
    /// map, so they see the bucket order of the game's map, which [`hash_bucket_order`] reproduces.
    pub(super) fn foes_low_life_first(&self, id: i64) -> Vec<i64> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let team = me.team;
        let foes: Vec<&Fighter> = self
            .game_walk()
            .into_iter()
            .map(|i| &self.fighters[i])
            .filter(|f| f.team != team && f.life > 0 && !is_hidden(f))
            .collect();
        let ids: Vec<i64> = foes.iter().map(|f| f.id).collect();
        // the walk over the `ennemy` map, in its own order
        let mut left: Vec<usize> = hash_bucket_order(&ids);
        let mut picked: Vec<i64> = Vec::with_capacity(foes.len());
        while !left.is_empty() {
            let mut best = 0;
            for (k, &i) in left.iter().enumerate() {
                if foes[i].life < foes[left[best]].life {
                    best = k;
                }
            }
            picked.push(foes[left.remove(best)].id);
        }
        hash_bucket_order(&picked).into_iter().map(|k| picked[k]).collect()
    }

    /// The cell next to `start` nearest to `end` (spec 44 §43). It tries the eight directions
    /// a to h in that order and keeps a strictly nearer cell that is walkable in fight, has no living fighter and is not
    /// in `forbidden`; ties keep the first direction. Returns -1 when no neighbour beats `start`.
    /// Ours: a dead fighter does not block the cell (the game removes it from the cell).
    pub(super) fn nearest_cell_around_ga(&self, grid: &Grid, start: i32, end: i32, forbidden: &[i32]) -> i32 {
        let mut best = 1000;
        let mut cell_id = start;
        for d in 0..8u8 {
            let c = grid.neighbor(start, d, true);
            if c < 0 {
                continue;
            }
            let dis = grid.distance(end, c);
            let occupied = self.fighters.iter().any(|f| f.cell == c && f.life > 0 && f.carried_by.is_none());
            if dis < best && grid.walkable(c, true) && !occupied && !forbidden.contains(&c) {
                best = dis;
                cell_id = c;
            }
        }
        if cell_id == start {
            -1
        } else {
            cell_id
        }
    }

    /// The living ally nearest to fighter `id` that is not a summon, the fighter itself excluded (
    /// spec 44 §13). The game walks its fight list (see `game_walk`) and keeps the first of the nearest, and it does
    /// not look at the hidden fighters here (spec 44 R10, 3 and 5b).
    #[allow(dead_code)] // the first caller is the IA 102 monster IA (spec 44 §13); the tests use it now
    pub(super) fn nearest_friend_no_summon(&self, grid: &Grid, id: i64) -> Option<i64> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (team, cell) = (me.team, me.cell);
        let mut best: Option<(i32, i64)> = None;
        for f in self
            .game_walk()
            .into_iter()
            .map(|i| &self.fighters[i])
            .filter(|f| f.id != id && f.team == team && f.life > 0 && f.summoner.is_none())
        {
            let d = grid.distance(cell, f.cell);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, f.id));
            }
        }
        best.map(|(_, friend)| friend)
    }

    /// The living ally nearest to fighter `id` as counts it (spec 44 §41): a summon counts only when
    /// the fighter itself is a summon, and a hidden one does not count (spec 44 R10, 3). The fight's list is walked in
    /// the game's order (`game_walk`), and the first of the nearest wins, as the game's strict `<` does.
    pub(super) fn nearest_friend(&self, grid: &Grid, id: i64) -> Option<i64> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (team, cell, requester_is_summon) = (me.team, me.cell, me.summoner.is_some());
        let mut best: Option<(i32, i64)> = None;
        for f in self
            .game_walk()
            .into_iter()
            .map(|i| &self.fighters[i])
            .filter(|f| f.id != id && f.team == team && f.life > 0 && (f.summoner.is_none() || requester_is_summon))
            .filter(|f| !is_hidden(f))
        {
            let d = grid.distance(cell, f.cell);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, f.id));
            }
        }
        best.map(|(_, friend)| friend)
    }

    /// The living enemies of team `team` on the four diagonal neighbours of `cell` (`b`, `d`, `f`, `h`), in that order
    /// (spec 44 §75). With `return_null`, None when there is none or when all four
    /// are foes, as the game's flag does. Hidden fighters are skipped, as the game does (spec 43 R13).
    pub(super) fn enemy_fighter_around(&self, grid: &Grid, cell: i32, team: u8, return_null: bool) -> Option<Vec<i64>> {
        let foes: Vec<i64> = [1u8, 3, 5, 7]
            .into_iter()
            .filter_map(|d| {
                let c = grid.neighbor(cell, d, false);
                self.fighters
                    .iter()
                    .find(|f| {
                        f.life > 0
                            && f.cell == c
                            && f.team != team
                            && f.carried_by.is_none()
                            && !self.is_fighter_hidden(f.id)
                    })
                    .map(|f| f.id)
            })
            .collect();
        if return_null && (foes.is_empty() || foes.len() == 4) {
            return None;
        }
        Some(foes)
    }

    /// (spec 44 §76): the monster `id` walks round its target `target`, towards the free cell next
    /// to it that is nearest to the monster. Nothing when it stands next to the target, has no MP, or has no way there.
    /// When no such cell exists, it tries its foes by lowest life and takes the first cell found next to one of them. It
    /// walks the first MP steps of the path, without stopping at the target. Returns whether it walked.
    pub(super) fn move_autour(
        &mut self,
        grid: &Grid,
        id: i64,
        target: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let (Some(me), Some(t)) =
            (self.fighters.iter().find(|f| f.id == id), self.fighters.iter().find(|f| f.id == target))
        else {
            return false;
        };
        let (from, mp, target_cell) = (me.cell, me.mp, t.cell);
        if mp <= 0 || is_next_to(grid, from, target_cell) {
            return false;
        }
        let mut goal = self.nearest_cell_around_ga(grid, target_cell, from, &[]);
        if goal == -1 {
            for foe in self.foes_low_life_first(id) {
                let c = self.nearest_cell_around_ga(grid, self.cell_of(foe), from, &[]);
                if c != -1 {
                    goal = c;
                    break;
                }
            }
        }
        if goal == -1 {
            return false;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, -1), max_steps: None };
        let Some(path) = find_path(grid, from, goal, &options) else { return false };
        let steps: Vec<i32> = path.into_iter().take(mp as usize).collect();
        self.walk_steps(grid, id, n, out, steps)
    }

    /// The turn of the IA 100 monster `id` (IA 100, spec 44 §77): its steps while the count lasts and it does not stop. The
    /// The game builds a new IA 100 monster each turn, so its flag, target and count start over here.
    pub(super) fn ia100_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        let mut state = Ia100State { flag: 0, target: None, stop: false };
        let mut count = IA_100_COUNT;
        let mut step = 0u64;
        while !state.stop && count > 0 && self.fighters.iter().any(|f| f.id == id && f.life > 0) {
            step += 1;
            if let Some(reset) = self.ia100_step(grid, table, id, n, step, &mut state, out) {
                count = reset;
            }
            count -= 1;
        }
    }

    /// One step of the IA 100 monster `id` (spec 44 §77). Without a target it walks away from its foes and keeps
    /// its flag. With one, it runs the phase of the flag, then `flag++`. Returns the count the step sets, or None.
    /// `step` and `n` make the draws of the step: the same fight gives the same choices.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ia100_step(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        step: u64,
        state: &mut Ia100State,
        out: &mut Vec<ServerMessage>,
    ) -> Option<u8> {
        let seed = IA_100_SALT ^ ((id as u64) << 32) ^ (u64::from(n) << 8) ^ step;
        let friend = self.nearest_friend(grid, id);
        let enemy = self.nearest_foe(grid, id);
        // the friend is the target one time in three, when there is one; otherwise the nearest foe
        if state.target.is_none() {
            state.target = if friend.is_some() && one_in(seed, 3) { friend } else { enemy };
        }
        let mut reset = None;
        match state.target {
            None => {
                let steps = self.far_from_foes(grid, id);
                self.walk_steps(grid, id, n, out, steps);
            }
            Some(target) => {
                reset = self.ia100_phase(grid, table, id, n, seed, target, (friend, enemy), state, out);
                state.flag = state.flag.saturating_add(1);
            }
        }
        if self.fighters.iter().any(|f| f.id == id && f.ap == 0 && f.mp == 0) {
            state.stop = true;
        }
        reset
    }

    /// The phase `state.flag` of the IA 100 monster `id` on its `target` (the `switch`, spec 44 §77). Returns the
    /// count the phase sets (4 when it starts over), or None.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ia100_phase(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        seed: u64,
        target: i64,
        (friend, enemy): (Option<i64>, Option<i64>),
        state: &mut Ia100State,
        out: &mut Vec<ServerMessage>,
    ) -> Option<u8> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (team, my_cell, spells) = (me.team, me.cell, me.spells.clone());
        match state.flag {
            -1 => {
                // the buff of itself
                if let Some(spell) = self.get_buff_spell(grid, table, id, id) {
                    self.try_cast_at(grid, table, id, my_cell, spell, n, out);
                }
                None
            }
            0 => {
                // a foe next to it (one to three of them, `returnNull`): it walks round the target; else it walks to it
                if self.enemy_fighter_around(grid, my_cell, team, true).is_some() {
                    self.move_autour(grid, id, target, n, out);
                } else if !self.move_near(grid, id, target, n, out) {
                    // nothing moved, so the cell is still the one of the friend test
                    if let Some(friend) = friend {
                        if diagonal_steps(grid, my_cell, self.cell_of(friend)) > 1 {
                            state.target = enemy;
                            state.flag = -1;
                            return Some(IA_100_COUNT);
                        }
                    }
                }
                None
            }
            1..=3 => {
                let target_cell = self.cell_of(target);
                let best = self.best_spell_for_target(grid, table, id, target_cell, &spells);
                let launched = match best {
                    Some(spell) if self.try_cast_at(grid, table, id, target_cell, spell, n, out) => Some(spell),
                    _ => None,
                };
                match launched {
                    Some((spell, level)) => {
                        let per_target = table.level(spell, level).map_or(0, |l| l.per_target);
                        state.flag = -1;
                        if per_target == 1 {
                            // one launch per target: the next one goes to another foe round the IA 100 monster, if there is one
                            let mut foes = self.enemy_fighter_around(grid, my_cell, team, false).unwrap_or_default();
                            foes.retain(|&f| f != target);
                            state.target = if foes.is_empty() {
                                if Some(target) == friend {
                                    enemy
                                } else {
                                    friend
                                }
                            } else {
                                Some(foes[(roll(seed, 1) % foes.len() as u64) as usize])
                            };
                        } else {
                            state.target = None;
                        }
                        Some(IA_100_COUNT)
                    }
                    None => {
                        if !self.move_near(grid, id, target, n, out) {
                            state.stop = true;
                        }
                        None
                    }
                }
            }
            _ => None,
        }
    }

    /// for the monster `id` (spec 44 §77): casts `spell` (spell and level) at `cell` when the monster
    /// may cast it there now (`may_cast_at`), and returns whether it cast. A failed cast is a cast, as the game's 0.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_cast_at(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        cell: i32,
        (spell, level): (u32, u8),
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let Some(l) = table.level(spell, level) else { return false };
        if !self.may_cast_at(grid, id, spell, l, cell) {
            return false;
        }
        self.launch_at(grid, table, id, spell, level, l, cell, n, out);
        true
    }

    /// Casts the heal `(spell, level, ap)` of fighter `id` on `target` at `cell`: the cast, its effects and the AP paid.
    /// Shared by the IA 2 heal and by `heal_if_possible` (spec 44 §15).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn cast_heal(
        &mut self,
        grid: &Grid,
        id: i64,
        target: i64,
        cell: i32,
        (spell, level): (u32, u8),
        l: &SpellLevel,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        let ap = l.ap;
        if let Some(f) = self.fighter_mut(id) {
            f.ap -= ap;
        }
        let seed = (u64::from(spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
        // the failure and the critical of the level (spec 43, launch rules), as the monster's damage cast
        if one_in(seed ^ FAILURE_SALT, i64::from(l.outcome.failure_rate)) {
            out.push(game(Some(n), FightAction::SpellFailed { caster: id, spell }));
            out.push(game(Some(n), FightAction::Ap { target: id, delta: -ap }));
            return;
        }
        let critical = one_in(seed ^ CRITICAL_SALT, i64::from(l.outcome.critical_rate));
        let critical_level;
        let shown = if critical {
            critical_level = l.critical_level();
            &critical_level
        } else {
            l
        };
        let cast = |critical: bool| FightAction::SpellCast {
            caster: id,
            spell,
            cell: CellId(cell as u16),
            animation: l.outcome.sprite,
            level,
            critical,
            infos: l.outcome.sprite_infos.clone(),
        };
        out.push(game(Some(n), cast(false)));
        if critical {
            out.push(game(Some(n), cast(true)));
        }
        for e in &shown.effects {
            out.extend(self.apply_effect(grid, id, target, cell, e, spell, seed, n));
        }
        out.push(game(Some(n), FightAction::Ap { target: id, delta: -ap }));
        self.record_monster_cast(id, spell, cell, l.cooldown);
    }

    /// The best heal spell of fighter `me` for a target at `cell`: a spell of type 3 whose effects are all heals (effect
    /// 108, the game's), that its AP pays and whose range holds the distance. Its influence is 100 per
    /// middle value of the heal (ours: the mean of min and max). The first of the best ones wins, as in the game.
    pub(super) fn best_heal(&self, grid: &Grid, table: &SpellTable, me: &Fighter, cell: i32) -> Option<(u32, u8)> {
        let mut best: Option<((u32, u8), i64)> = None;
        for (spell, level) in spells_in_game_order(&me.spells) {
            let Some(l) = table.level(spell, level) else { continue };
            // the heals are the spells of type 3 (spec 44 §28 and §34); their influence still ranks them (spec 44 §15)
            if table.spell_type(spell) != Some(3)
                || l.ap > me.ap
                || !self.reach_ok(grid, me.id, me.cell, cell, l)
                || !self.monster_may_launch(me.id, spell, l, Some(cell))
            {
                continue;
            }
            let influence = heal_influence(&l.effects);
            if influence > 0 && best.is_none_or(|(_, b)| influence > b) {
                best = Some(((spell, level), influence));
            }
        }
        best.map(|(s, _)| s)
    }

    /// IA 2 and IA 102 monster, the heal rule (spec 44 §15). With `auto_self`, the fighter heals itself when its
    /// life share is under `limit` and under 95 percent. Otherwise it heals the living ally with the lowest share under
    /// `limit` and under 95 that a heal spell reaches (the next one must be lower than the last one chosen, as in the
    /// game). Ours: the spell is the best one of `best_heal`. True when it healed (the game returns 0 then).
    #[allow(dead_code, clippy::too_many_arguments)] // the first caller is the IA 102 monster IA (spec 44 §15); the tests use it now
    pub(super) fn heal_if_possible(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        auto_self: bool,
        limit: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let Some(me) = self.fighters.iter().find(|f| f.id == id).cloned() else { return false };
        if me.life <= 0 || me.max_life <= 0 {
            return false;
        }
        let share = |f: &Fighter| f.life * 100 / f.max_life;
        let (target, cell, heal) = if auto_self {
            let s = share(&me);
            if s >= limit || s >= 95 {
                return false;
            }
            let Some(heal) = self.best_heal(grid, table, &me, me.cell) else { return false };
            (id, me.cell, heal)
        } else {
            let mut low = limit;
            let mut chosen = None;
            let mut allies: Vec<&Fighter> =
                self.fighters.iter().filter(|f| f.team == me.team && f.id != id && f.life > 0).collect();
            allies.sort_by_key(|f| f.id);
            for ally in allies {
                let s = share(ally);
                if s >= low || s >= 95 {
                    continue;
                }
                if let Some(heal) = self.best_heal(grid, table, &me, ally.cell) {
                    low = s;
                    chosen = Some((ally.id, ally.cell, heal));
                }
            }
            let Some(chosen) = chosen else { return false };
            chosen
        };
        let Some(l) = table.level(heal.0, heal.1) else { return false };
        self.cast_heal(grid, id, target, cell, (heal.0, heal.1), l, n, out);
        true
    }

    /// The summon of IA 2 and IA 3 (spec 44 §9 and §32, phase 1): while it has room for another
    /// summon, it summons with its first summon spell that can be cast on a free cell. The cell is next to the monster
    /// when the spell reaches one cell only, else next to a foe, the foes by path length. True when it acted (a summon, or
    /// a failure that spent the AP). Ours: the cell is drawn among the free ones (spec 44 §37, `summon_items`), and
    /// the room is `summon_limit`, our rule.
    pub(super) fn summon_step(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        self.summon_step_except(grid, table, id, n, out, &[])
    }

    /// [`Fight::summon_step`] with the spells of `skip` taken off the summon list first (IA 10, spec 44 §88).
    pub(super) fn summon_step_except(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
        skip: &[u32],
    ) -> bool {
        let alive = self
            .fighters
            .iter()
            .filter(|f| f.summoner == Some(id) && f.life > 0 && f.states.get(&super::ROOTED_STATE) != Some(&9999))
            .count() as i64;
        if alive >= self.summon_limit(id) {
            return false;
        }
        for (spell, level, cell) in self.summon_items(grid, table, id, n) {
            let Some(l) = table.level(spell, level) else { continue };
            if skip.contains(&spell) {
                continue;
            }
            let seed = (u64::from(spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
            // the failure (spec 43, launch rules): nothing is summoned and nothing recorded; the AP are spent
            if one_in(seed ^ FAILURE_SALT, i64::from(l.outcome.failure_rate)) {
                if let Some(f) = self.fighter_mut(id) {
                    f.ap -= l.ap;
                }
                out.push(game(Some(n), FightAction::SpellFailed { caster: id, spell }));
                out.push(game(Some(n), FightAction::Ap { target: id, delta: -l.ap }));
                return true;
            }
            // a critical summons with the critical effect 181 when the level has one; without it, nothing is summoned
            let critical = one_in(seed ^ CRITICAL_SALT, i64::from(l.outcome.critical_rate));
            let critical_level;
            let shown = if critical {
                critical_level = l.critical_level();
                &critical_level
            } else {
                l
            };
            let summoned = match shown.effects.iter().find(|e| e.id == spells::SUMMON_EFFECT).cloned() {
                Some(effect) => self.summon_effect(id, &effect, cell, seed),
                None => Vec::new(),
            };
            if summoned.is_empty() && !critical {
                continue;
            }
            self.record_launch(id, spell, None, l.cooldown);
            if let Some(f) = self.fighter_mut(id) {
                f.ap -= l.ap;
            }
            let cast = |critical: bool| FightAction::SpellCast {
                caster: id,
                spell,
                cell: CellId(cell as u16),
                animation: l.outcome.sprite,
                level,
                critical,
                infos: l.outcome.sprite_infos.clone(),
            };
            out.push(game(Some(n), cast(false)));
            if critical {
                out.push(game(Some(n), cast(true)));
            }
            out.push(game(Some(n), FightAction::Ap { target: id, delta: -l.ap }));
            out.extend(summoned);
            return true;
        }
        false
    }

    /// The summon list of IA 2 and IA 3 (spec 44 §9 and §37): for each foe in path order, each
    /// spell with effect 181 that the rules accept from the monster's cell towards the foe. The summon cell is drawn among
    /// the free cells next to the anchor (the monster for a reach of 1 or less, else the foe), and the drawn cell must pass
    /// the reach and the AP; a spell of reach 1 or less goes to the front. Ours: the draw is a seeded pick (same odds as
    /// the game's random order of the directions, spec 44 §22).
    pub(super) fn summon_items(&self, grid: &Grid, table: &SpellTable, id: i64, n: u32) -> Vec<(u32, u8, i32)> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let (team, my_cell, spells) = (me.team, me.cell, me.spells.clone());
        let mut foes: Vec<(i32, i32)> = self
            .fighters
            .iter()
            .filter(|f| f.team != team && f.life > 0)
            .map(|f| (self.path_length(grid, id, f.id), f.cell))
            .collect();
        foes.sort();
        let occupied = self.occupied(id, id);
        let mut items = Vec::new();
        for &(_, foe) in &foes {
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if !l.effects.iter().any(|e| e.id == spells::SUMMON_EFFECT)
                    || !self.monster_may_launch(id, spell, l, Some(foe))
                    || !self.reach_ok(grid, id, my_cell, foe, l)
                {
                    continue;
                }
                let anchor = if l.max_range <= 1 { my_cell } else { foe };
                let free: Vec<i64> = (0..8u8)
                    .map(|d| grid.neighbor(anchor, d, true))
                    .filter(|&c| c >= 0 && c != my_cell && grid.walkable(c, true) && !occupied.contains(&c))
                    .map(i64::from)
                    .collect();
                let seed = (u64::from(spell) << 32)
                    ^ ((anchor as u64) << 16)
                    ^ ((foe as u64) << 40)
                    ^ u64::from(n)
                    ^ SUMMON_CELL_SALT;
                let Some(cell) = spells::pick(&free, seed) else { continue };
                let cell = cell as i32;
                if !self.may_cast_at(grid, id, spell, l, cell) {
                    continue;
                }
                if l.max_range <= 1 {
                    items.insert(0, (spell, level, cell));
                } else {
                    items.push((spell, level, cell));
                }
            }
        }
        items
    }

    /// The rules of a launch of monster `id` at `cell` (spec 43, launch rules): its range and line of sight from
    /// where it stands, and the AP, wait and limits of `monster_may_launch`.
    pub(super) fn may_cast_at(&self, grid: &Grid, id: i64, spell: u32, l: &spells::SpellLevel, cell: i32) -> bool {
        let my_cell = self.cell_of(id);
        self.reach_ok(grid, id, my_cell, cell, l)
            && direction_rules(grid, my_cell, cell, spell, l).is_ok()
            && self.monster_may_launch(id, spell, l, Some(cell))
    }

    /// The checks of a teleport of monster `id` to `cell` (spec 44 §70 and R9-OURS): the reach up to its maximum (the
    /// minimum is not checked, as in the game's) and the launch rules. The game's teleport has no sight or direction
    /// test. The landing cell comes from `tp_cell`, so it is within the reach already.
    pub(super) fn teleport_may_cast_at(&self, grid: &Grid, id: i64, spell: u32, l: &SpellLevel, cell: i32) -> bool {
        let my_cell = self.cell_of(id);
        let (_, max) = self.spell_range(id, l);
        grid.distance(my_cell, cell) <= max && self.monster_may_launch(id, spell, l, Some(cell))
    }

    /// Casts the level `l` (`level` of `spell`) of monster `id` at `cell`, the rules already checked by the caller: the
    /// AP, the failure (`GA302`) or the cast with its critical, the effects (`apply_spell`) and the record of the launch
    /// (spec 43, launch rules; spec 44 §29).
    #[allow(clippy::too_many_arguments)] // the cast needs the grid, the caster, the spell, its level and cell, and the output
    pub(super) fn launch_at(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        spell: u32,
        level: u8,
        l: &spells::SpellLevel,
        cell: i32,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        if let Some(f) = self.fighter_mut(id) {
            f.ap -= l.ap;
        }
        let seed = (u64::from(spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
        // the failure and the critical of the level (spec 43, launch rules), as the character's cast
        if one_in(seed ^ FAILURE_SALT, i64::from(l.outcome.failure_rate)) {
            out.push(game(Some(n), FightAction::SpellFailed { caster: id, spell }));
            out.push(game(Some(n), FightAction::Ap { target: id, delta: -l.ap }));
            return;
        }
        let critical = one_in(seed ^ CRITICAL_SALT, i64::from(l.outcome.critical_rate));
        let critical_level;
        let shown = if critical {
            critical_level = l.critical_level();
            &critical_level
        } else {
            l
        };
        let mut effect_messages = self.cast_reveal(id, spell, n);
        self.remember_zone_levels(table, shown);
        self.cast_level = level;
        effect_messages.extend(self.apply_spell(grid, id, cell, spell, shown, seed, n));
        self.cast_level = 0;
        self.record_monster_cast(id, spell, cell, l.cooldown);
        let cast = |critical: bool| FightAction::SpellCast {
            caster: id,
            spell,
            cell: CellId(cell as u16),
            animation: l.outcome.sprite,
            level,
            critical,
            infos: l.outcome.sprite_infos.clone(),
        };
        out.push(game(Some(n), cast(false)));
        if critical {
            out.push(game(Some(n), cast(true)));
        }
        out.extend(effect_messages);
        out.push(game(Some(n), FightAction::Ap { target: id, delta: -l.ap }));
    }

    /// The spells of monster `id` of the type `kind` in the table (spec 44 §28), in the monster's own order.
    pub(super) fn ia1_spells(&self, table: &SpellTable, id: i64, kind: u8) -> Vec<(u32, u8)> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        spells_in_game_order(&me.spells)
            .into_iter()
            .filter(|&(spell, level)| table.level(spell, level).is_some() && table.spell_type(spell) == Some(kind))
            .collect()
    }

    /// The living fighters IA 1 looks at, shortest path first (spec 44 §29 and R10, 3): with `allies_only`, the fighters of
    /// the monster's team (itself included); else all of them. The hidden ones are left out. The path is from the monster and avoids the other fighters;
    /// no path counts 999, and the monster itself counts 0. Ties keep the fight's list order.
    pub(super) fn ia1_ranked(&self, grid: &Grid, id: i64, allies_only: bool) -> Vec<i64> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let team = me.team;
        let mut ranked: Vec<(i32, i64)> = self
            .fighters
            .iter()
            .filter(|f| f.life > 0 && !is_hidden(f) && (!allies_only || f.team == team))
            .map(|f| (self.path_length(grid, id, f.id), f.id))
            .collect();
        ranked.sort_by_key(|&(d, _)| d);
        ranked.into_iter().map(|(_, goal)| goal).collect()
    }

    /// The length of the shortest path from monster `id` to fighter `goal`: 0 for itself, 999 when there is no path.
    pub(super) fn path_length(&self, grid: &Grid, id: i64, goal: i64) -> i32 {
        let (from, target) = (self.cell_of(id), self.cell_of(goal));
        if from == target {
            return 0;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        find_path(grid, from, target, &options).map_or(999, |p| p.len() as i32)
    }

    /// The steps of the shortest path from monster `id` to fighter `goal` (spec 44 §60 and §61): the number of cells after
    /// the monster's own; None when there is no path.
    pub(super) fn path_steps(&self, grid: &Grid, id: i64, goal: i64) -> Option<usize> {
        let (from, target) = (self.cell_of(id), self.cell_of(goal));
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        find_path(grid, from, target, &options).map(|p| p.len())
    }

    /// The cell a teleport of monster `id` on fighter `goal` lands on, with the reach `dist` of the spell (spec 44 §61 and
    /// §70). None when the foe is next to the monster, there is no path or
    /// no free cell. The path excludes the monster's own cell, so the first `dist` cells are the ones the game
    /// looks at. The last one without a fighter is the landing cell; a cell whose number equals the foe's fighter id is
    /// skipped too, as the game compares.
    pub(super) fn tp_cell(&self, grid: &Grid, id: i64, goal: i64, dist: i32) -> Option<i32> {
        let (from, target) = (self.cell_of(id), self.cell_of(goal));
        if dist < 1 || grid.distance(from, target) == 1 {
            return None;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        let path = find_path(grid, from, target, &options)?;
        path.iter().take(dist as usize).copied().rfind(|&c| {
            i64::from(c) != goal && !self.fighters.iter().any(|f| f.life > 0 && f.cell == c && f.carried_by.is_none())
        })
    }

    /// The buff list of IA 1 (spec 44 §29): the high-priority casts on the allies (itself included, in path order), and
    /// when there are none, the low-priority walks towards a buff the monster can cast on an ally and then the cast.
    pub(super) fn ia1_buff_items(&self, grid: &Grid, table: &SpellTable, id: i64) -> Vec<Ia1Item> {
        let Some(my_cell) = self.fighters.iter().find(|f| f.id == id).map(|f| f.cell) else { return Vec::new() };
        let spells = self.ia1_spells(table, id, 1);
        let ranked = self.ia1_ranked(grid, id, true);
        let mut high = Vec::new();
        for &goal in &ranked {
            let cell = self.cell_of(goal);
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if self.reach_ok(grid, id, my_cell, cell, l) && self.monster_may_launch(id, spell, l, Some(cell)) {
                    let item = Ia1Item::Cast { goal, spell, level };
                    // a buff of range 0 on the monster itself goes first (the game adds it to the front)
                    if goal == id && l.max_range == 0 {
                        high.insert(0, item);
                    } else {
                        high.push(item);
                    }
                }
            }
        }
        if !high.is_empty() {
            return high;
        }
        self.walk_cast_items(grid, table, id, &ranked, 1)
    }

    /// The low-priority items of the IA 1 and IA 2 lists (spec 44 §29 and §32): for each goal in order and each spell of
    /// type `kind` that the rules accept on the goal's cell, when a walk brings the monster into reach, the walk and then
    /// the cast.
    pub(super) fn walk_cast_items(
        &self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        goals: &[i64],
        kind: u8,
    ) -> Vec<Ia1Item> {
        let spells = self.ia1_spells(table, id, kind);
        let mut low = Vec::new();
        for &goal in goals {
            let cell = self.cell_of(goal);
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if self.monster_may_launch(id, spell, l, Some(cell)) && self.cast_path(grid, l, id, goal).is_some() {
                    low.push(Ia1Item::Walk { goal, spell, level });
                    low.push(Ia1Item::Cast { goal, spell, level });
                }
            }
        }
        low
    }

    /// The attack list of IA 1 (spec 44 §29, high priority only): on each fighter next to the monster, in path order, the
    /// attack spells of type 0 that reach it. A fighter of the monster's team is skipped when `friend` is on.
    pub(super) fn ia1_attack_items(&self, grid: &Grid, table: &SpellTable, id: i64, friend: bool) -> Vec<Ia1Item> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let (team, my_cell) = (me.team, me.cell);
        let spells = self.ia1_spells(table, id, 0);
        let mut items = Vec::new();
        for goal in self.ia1_ranked(grid, id, false) {
            let Some(f) = self.fighters.iter().find(|f| f.id == goal) else { continue };
            if (friend && f.team == team) || grid.distance(my_cell, f.cell) != 1 {
                continue;
            }
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if self.may_cast_at(grid, id, spell, l, f.cell) {
                    items.push(Ia1Item::Cast { goal, spell, level });
                }
            }
        }
        items
    }

    /// The path a walk of monster `id` towards `goal` takes to bring `l` into reach (with the walk, spec 44
    /// §17). None when it has no MP, cannot pay `l`, already reaches `goal` from its cell, stands next to it, or has no path.
    pub(super) fn cast_path(&self, grid: &Grid, l: &spells::SpellLevel, id: i64, goal: i64) -> Option<Vec<i32>> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (from, mp, ap) = (me.cell, me.mp, me.ap);
        let target = self.cell_of(goal);
        if mp <= 0 || l.ap > ap || self.reach_ok(grid, id, from, target, l) || grid.distance(from, target) == 1 {
            return None;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        find_path(grid, from, target, &options)
    }

    /// Runs one item of an IA 1 list (spec 44 §29). True when it did its job: a launch that the rules accept, or a walk.
    pub(super) fn ia1_do(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        item: Ia1Item,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        match item {
            Ia1Item::Cast { goal, spell, level } => {
                let Some(l) = table.level(spell, level) else { return false };
                let Some(cell) = self.attack_cell(grid, id, goal, spell, l) else { return false };
                if !self.may_cast_at(grid, id, spell, l, cell) {
                    return false;
                }
                self.launch_at(grid, table, id, spell, level, l, cell, n, out);
                true
            }
            Ia1Item::Walk { goal, spell, level } => {
                let Some(l) = table.level(spell, level) else { return false };
                self.move_to_cast(grid, l, id, goal, n, out)
            }
            Ia1Item::CastAt { spell, level, cell, .. } => {
                let Some(l) = table.level(spell, level) else { return false };
                if !self.may_cast_at(grid, id, spell, l, cell) {
                    return false;
                }
                self.launch_at(grid, table, id, spell, level, l, cell, n, out);
                true
            }
            Ia1Item::TeleportCast { spell, level, cell, .. } => {
                let Some(l) = table.level(spell, level) else { return false };
                if !self.teleport_may_cast_at(grid, id, spell, l, cell) {
                    return false;
                }
                self.launch_at(grid, table, id, spell, level, l, cell, n, out);
                true
            }
        }
    }

    /// Repeats the last cast of IA 1 on the same cell (spec 44 §27, "repeated launch"). True when the rules accept it,
    /// and then it is cast. A spell of 0 AP is never repeated: nothing would stop the repeat (spec 44 §29, choice b).
    pub(super) fn ia1_repeat(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        saved: (u32, u8, i32),
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let (spell, level, cell) = saved;
        let Some(l) = table.level(spell, level) else { return false };
        if !self.may_cast_at(grid, id, spell, l, cell) {
            return false;
        }
        self.launch_at(grid, table, id, spell, level, l, cell, n, out);
        true
    }

    /// The attacks without walking of IA 2 (spec 44 §8 and §32, phase 3): on each living foe, in path order, the spells of
    /// type 0 that the rules accept from the cell the monster stands on.
    pub(super) fn ia2_reach_items(&self, grid: &Grid, table: &SpellTable, id: i64) -> Vec<Ia1Item> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let (my_cell, mp) = (me.cell, me.mp);
        let spells = self.ia1_spells(table, id, 0);
        let mut items = Vec::new();
        for (goal, hidden_cell) in self.ia2_foes(grid, id) {
            let Some(f) = self.fighters.iter().find(|f| f.id == goal) else { continue };
            let foe = f.cell;
            if let Some(guess) = hidden_cell {
                // a hidden foe (spec 44 §89): only the plain ranged cast, on the guessed cell
                for &(spell, level) in &spells {
                    let Some(l) = table.level(spell, level) else { continue };
                    let effects = |kind: u32| l.effects.iter().filter(|e| e.id == kind).count();
                    if effects(LINE_EFFECT) == 1 || effects(spells::TELEPORT_EFFECT) == 1 || l.max_range == 0 {
                        continue;
                    }
                    if self.may_cast_at(grid, id, spell, l, foe) && self.may_cast_at(grid, id, spell, l, guess) {
                        items.push(Ia1Item::CastAt { goal, spell, level, cell: guess });
                    }
                }
                continue;
            }
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                let effects = |kind: u32| l.effects.iter().filter(|e| e.id == kind).count();
                // a line spell and a teleport (spec 44 §60 and §61) only enter when the foe is out of walking reach
                if effects(LINE_EFFECT) == 1 || effects(spells::TELEPORT_EFFECT) == 1 {
                    // the game compares the size of its path minus one with the PM (spec 44 §70)
                    let out_of_reach =
                        self.path_steps(grid, id, goal).is_some_and(|steps| steps.saturating_sub(1) > mp as usize);
                    if !out_of_reach {
                        continue;
                    }
                    if effects(LINE_EFFECT) == 1 {
                        let in_line = sight::straight_direction(grid, my_cell, foe).is_some()
                            && grid.distance(my_cell, foe) <= l.max_range;
                        if in_line && self.may_cast_at(grid, id, spell, l, foe) {
                            // the game puts a line attack at the front of the list
                            items.insert(0, Ia1Item::Cast { goal, spell, level });
                        }
                    } else if let Some(cell) = self.tp_cell(grid, id, goal, l.max_range) {
                        if self.teleport_may_cast_at(grid, id, spell, l, cell) {
                            items.push(Ia1Item::TeleportCast { goal, spell, level, cell });
                        }
                    }
                    continue;
                }
                if self
                    .attack_cell(grid, id, goal, spell, l)
                    .is_some_and(|cell| self.may_cast_at(grid, id, spell, l, cell))
                {
                    items.push(Ia1Item::Cast { goal, spell, level });
                }
            }
        }
        items
    }

    /// The foes IA 2 and IA 3 attack, in their order (spec 44 §89): every living foe, the hidden ones too, by the length of
    /// the path to the cell the game reads for them plus the foe's MP when it is hidden (no path counts 999). A hidden foe
    /// comes with the cell guessed for its casts. A hidden foe with no guess (the game's undefined draw) is left out.
    pub(super) fn ia2_foes(&self, grid: &Grid, id: i64) -> Vec<(i64, Option<i32>)> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let seed = HIDDEN_SALT ^ ((id as u64) << 32) ^ ((me.cell as u64) << 16) ^ u64::from(me.mp as u32);
        let mut keyed: Vec<(i32, i64, Option<i32>)> = Vec::new();
        for f in self.fighters.iter().filter(|f| f.life > 0 && f.team != me.team) {
            if !is_hidden(f) {
                keyed.push((self.path_length(grid, id, f.id), f.id, None));
                continue;
            }
            let fseed = seed ^ (f.id as u64).wrapping_mul(0x9E37_79B9);
            let (Some(for_path), Some(for_cast)) =
                (self.hidden_guess(grid, f, fseed, 0), self.hidden_guess(grid, f, fseed, 1))
            else {
                continue;
            };
            let options = PathOptions { in_fight: true, occupied: self.occupied(id, f.id), max_steps: None };
            let len = if me.cell == for_path {
                0
            } else {
                find_path(grid, me.cell, for_path, &options).map_or(999, |p| p.len() as i32)
            };
            keyed.push((len + f.mp.max(0) as i32, f.id, Some(for_cast)));
        }
        keyed.sort_by_key(|&(k, _, _)| k);
        keyed.into_iter().map(|(_, goal, guess)| (goal, guess)).collect()
    }

    /// The cell the game reads for the hidden fighter `f` (spec 44 §89): a random one around it. None when the list has
    /// exactly one cell (the game's draw is undefined there); the fighter's own cell when the list is empty or the drawn
    /// cell is off the map.
    fn hidden_guess(&self, grid: &Grid, f: &Fighter, seed: u64, index: u64) -> Option<i32> {
        let cells = self.cells_around(grid, f.cell, f.mp == 1);
        match cells.len() {
            0 => Some(f.cell),
            1 => None,
            n => {
                let c = cells[(roll(seed, index) % (n as u64 - 1)) as usize];
                Some(if c < 0 { f.cell } else { c })
            }
        }
    }

    /// The cells the game lists around `cell` (spec 44 §89): with `once`, its four neighbours in the fight directions as
    /// they are (-1 for one off the map); else the free neighbours (no fighter, walkable, no trap) and then the free
    /// neighbours of each neighbour, repeats included.
    pub(super) fn cells_around(&self, grid: &Grid, cell: i32, once: bool) -> Vec<i32> {
        let free = |c: i32| {
            c >= 0
                && grid.walkable(c, true)
                && !self.fighters.iter().any(|o| o.cell == c && o.life > 0 && o.carried_by.is_none())
                && !self.traps.iter().any(|t| t.cell == c)
        };
        let around = |c: i32| [1u8, 3, 5, 7].map(|d| grid.neighbor(c, d, true));
        if once {
            return around(cell).to_vec();
        }
        let first = around(cell);
        let mut all: Vec<i32> = first.iter().copied().filter(|&c| free(c)).collect();
        for c in first.into_iter().filter(|&c| c >= 0) {
            all.extend(around(c).into_iter().filter(|&c| free(c)));
        }
        all
    }

    /// The cell an attack of monster `id` on `goal` is launched at (spec 44 §41). A range-0
    /// spell on a foe is launched from the monster's own cell, and only when the foe is next to it and the rules accept
    /// the launch from there; otherwise there is no cell. Any other spell, and the monster itself, use the goal's cell.
    pub(super) fn attack_cell(&self, grid: &Grid, id: i64, goal: i64, spell: u32, l: &SpellLevel) -> Option<i32> {
        let foe = self.cell_of(goal);
        if goal == id || l.max_range != 0 {
            return Some(foe);
        }
        let mine = self.cell_of(id);
        let launchable = grid.distance(mine, foe) == 1
            && self.reach_ok(grid, id, mine, mine, l)
            && self.monster_may_launch(id, spell, l, Some(mine));
        launchable.then_some(mine)
    }

    /// The heal list of IA 2 and IA 3 (spec 44 §35, phase 4). The candidates are the living fighters of the monster's team
    /// hurt below their maximum, itself included, in path order. High priority: the heal spells of type 3 that the rules
    /// accept from the monster's cell; a range-0 heal on the monster itself goes first. When that list is empty, the low
    /// one: a walk and then the cast for each candidate and heal spell that a walk brings into reach. Ours: the ties of
    /// the path order go by id, as in `ia1_ranked`.
    pub(super) fn ia2_heal_items(&self, grid: &Grid, table: &SpellTable, id: i64) -> Vec<Ia1Item> {
        let spells = self.ia1_spells(table, id, 3);
        let hurt: Vec<i64> = self
            .ia1_ranked(grid, id, true)
            .into_iter()
            .filter(|&g| self.fighters.iter().any(|f| f.id == g && f.life < f.max_life))
            .collect();
        let mut high = Vec::new();
        for &goal in &hurt {
            let cell = self.cell_of(goal);
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if self.may_cast_at(grid, id, spell, l, cell) {
                    let item = Ia1Item::Cast { goal, spell, level };
                    if goal == id && l.max_range == 0 {
                        high.insert(0, item);
                    } else {
                        high.push(item);
                    }
                }
            }
        }
        if !high.is_empty() {
            return high;
        }
        self.walk_cast_items(grid, table, id, &hurt, 3)
    }

    /// The turn of IA 2 and IA 3 (spec 44 §31, §32 and §33): six phases in steps, starting at phase 0 with a count of 7.
    /// Phase 1 summons,
    /// 2 buffs, 3 attacks without walking, 4 heals (spec 44 §35), 5 attacks (walking when it must), 6 walks to the
    /// nearest foe (IA 2) or away from the foes (`retreat`, IA 3, spec 44 §33). A phase that acts is run again on the next step (its step leaves phase k-1 and count 8-k); one that
    /// does not act hands over to the next phase. A saved cast of phases 2 to 5 is repeated first when the rules accept
    /// it, and that repeat spends no step; a refused repeat forgets the target and the step ends. Ours: the loop guard
    /// [`IA1_STEP_CAP`] counts every iteration, and the state lasts this turn only.
    pub(super) fn phased_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
        retreat: bool,
    ) {
        let mut flag: u8 = 0;
        let mut count: u8 = 7;
        let mut saved: Option<(u32, u8, i32)> = None;
        let mut steps = 0;
        while count > 0 && steps < IA1_STEP_CAP {
            steps += 1;
            if let Some(last) = saved.take() {
                if self.ia1_repeat(grid, table, id, last, n, out) {
                    saved = Some(last);
                }
                continue;
            }
            let (ap, mp) = self.fighters.iter().find(|f| f.id == id).map_or((0, 0), |f| (f.ap, f.mp));
            // the phase the step leaves in the state, and the count it leaves
            let (mut next, mut next_count) = (flag, count);
            let buffed = if flag == 6 { self.ia2_enemy_buff(grid, table, id, n, out) } else { None };
            match flag {
                1 if ap > 0 => {
                    if self.summon_step(grid, table, id, n, out) {
                        next = 0;
                        next_count = 7;
                    }
                }
                2 | 3 | 5 if ap > 0 || (flag == 5 && mp > 0) => {
                    let items = match flag {
                        2 => self.ia1_buff_items(grid, table, id),
                        3 => self.ia2_reach_items(grid, table, id),
                        _ => {
                            let high = self.ia2_reach_items(grid, table, id);
                            if high.is_empty() {
                                let team = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.team);
                                let foes: Vec<i64> = self
                                    .ia1_ranked(grid, id, false)
                                    .into_iter()
                                    .filter(|&g| self.fighters.iter().any(|f| f.id == g && f.team != team))
                                    .collect();
                                self.walk_cast_items(grid, table, id, &foes, 0)
                            } else {
                                high
                            }
                        }
                    };
                    if let Some(&item) = items.first() {
                        if self.ia1_do(grid, table, id, item, n, out) {
                            match item {
                                Ia1Item::Cast { goal, spell, level } => {
                                    saved = Some((spell, level, self.cell_of(goal)))
                                }
                                Ia1Item::TeleportCast { spell, level, cell, .. }
                                | Ia1Item::CastAt { spell, level, cell, .. } => saved = Some((spell, level, cell)),
                                Ia1Item::Walk { .. } => {}
                            }
                            next = flag - 1;
                            next_count = 8 - flag;
                        }
                    }
                }
                4 if ap > 0 => {
                    // a heal saves no target: only the attacks and the buffs are repeated (spec 44 §31 and §35)
                    if let Some(&item) = self.ia2_heal_items(grid, table, id).first() {
                        if self.ia1_do(grid, table, id, item, n, out) {
                            next = 3;
                            next_count = 4;
                        }
                    }
                }
                // the enemy buff of phase 6 comes before the trap (spec 44 §32)
                6 if buffed.is_some() => {
                    (next, next_count) = buffed.unwrap_or((flag, count));
                }
                // the trap of phase 6 comes before the walk (spec 44 §32): a cast that goes through ends the phase
                6 if self.ia2_trap(grid, table, id, n, out) => {
                    next = 2;
                    next_count = 2;
                }
                6 if mp > 0 => {
                    let walked = if retreat {
                        let steps = self.far_from_foes(grid, id);
                        self.walk_steps(grid, id, n, out, steps)
                    } else {
                        self.nearest_foe(grid, id).is_some_and(|foe| self.move_near(grid, id, foe, n, out))
                    };
                    let left = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.mp);
                    if walked && left > 0 {
                        next = 5;
                        next_count = 2;
                    }
                }
                _ => {}
            }
            flag = next.wrapping_add(1);
            count = next_count - 1;
        }
    }

    /// The trap step of IA 2 and IA 3, phase 6 (spec 44 §32): with a trap spell (type 5) and a foe, the cells the game lists
    /// around the foe (free, walkable, without a trap, and their free neighbours) less the cells around the monster and the
    /// foe's own cell; one is drawn and each trap spell is tried on it in turn. True when a cast went through.
    pub(super) fn ia2_trap(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let spells = self.ia1_spells(table, id, 5);
        let Some(foe) = self.nearest_foe(grid, id).filter(|_| !spells.is_empty()) else { return false };
        let (mine, theirs) = (self.cell_of(id), self.cell_of(foe));
        let near_me = self.cells_around(grid, mine, true);
        let cells: Vec<i32> = self
            .cells_around(grid, theirs, false)
            .into_iter()
            .filter(|c| !near_me.contains(c) && *c != theirs)
            .collect();
        if cells.is_empty() {
            return false;
        }
        let seed = TRAP_SALT ^ ((id as u64) << 32) ^ (u64::from(n) << 8) ^ (self.fighters.len() as u64);
        let cell = cells[(roll(seed, cells.len() as u64) % cells.len() as u64) as usize];
        spells.into_iter().any(|level| self.try_cast_at(grid, table, id, cell, level, n, out))
    }

    /// The enemy buff step of IA 2 and IA 3, phase 6 (spec 44 §32): for each foe in the fight's order and each spell of type
    /// 2, a spell with the effect 132 skips a foe that holds more than 2 buffs put by the monster's team or at most 1 put
    /// by anyone else. Else the monster walks to bring the spell into reach (the state becomes phase 2, count 3) or, when
    /// it already reaches, casts it (phase 0, count 5). Returns the state to leave, None when nothing was done.
    pub(super) fn ia2_enemy_buff(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> Option<(u8, u8)> {
        let spells = self.ia1_spells(table, id, 2);
        let team = self.fighters.iter().find(|f| f.id == id).map(|f| f.team)?;
        if spells.is_empty() || self.nearest_foe(grid, id).is_none() {
            return None;
        }
        let foes: Vec<i64> = self.fighters.iter().filter(|f| f.life > 0 && f.team != team).map(|f| f.id).collect();
        for goal in foes {
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if l.effects.iter().any(|e| e.id == 132) {
                    let holder = self.fighters.iter().find(|f| f.id == goal)?;
                    let own = holder
                        .buffs
                        .iter()
                        .filter(|b| self.fighters.iter().any(|c| c.id == b.caster && c.team == team))
                        .count();
                    if own > 2 || holder.buffs.len() - own <= 1 {
                        continue;
                    }
                }
                if self.move_to_cast(grid, l, id, goal, n, out) {
                    return Some((2, 3));
                }
                if self.ia1_do(grid, table, id, Ia1Item::Cast { goal, spell, level }, n, out) {
                    return Some((0, 5));
                }
            }
        }
        None
    }

    /// The turn of IA 1 (spec 44 §27 and §29): the four phases of the game, in steps. A step first repeats the saved
    /// cast when the rules accept it (it spends no step); else it runs the phase: 1 buff, 2 attack next to the monster,
    /// 3 walk to the nearest foe. The count is 4 at the start, reset by a cast or a walk (4 after a buff, 3 after an
    /// attack) and taken one by one; the turn ends at zero. Ours: the state lasts this turn only (spec 44 §27, pendência 6),
    /// and the loop guard [`IA1_STEP_CAP`] counts every iteration, repetitions included (spec 44 §29, choice c).
    pub(super) fn ia1_turn(&mut self, grid: &Grid, table: &SpellTable, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        let mut flag: u8 = 0;
        let mut count: u8 = 4;
        let mut friend = false;
        let mut saved: Option<(u32, u8, i32)> = None;
        let mut steps = 0;
        while count > 0 && steps < IA1_STEP_CAP {
            steps += 1;
            if let Some(last) = saved {
                if self.ia1_repeat(grid, table, id, last, n, out) {
                    continue;
                }
                saved = None;
            }
            let ap = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.ap);
            let my_team = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.team);
            // the phase the step leaves in the state, and the count it leaves
            let (mut next, mut next_count) = (flag, count);
            match flag {
                1 if ap > 0 => {
                    if let Some(&item) = self.ia1_buff_items(grid, table, id).first() {
                        if self.ia1_do(grid, table, id, item, n, out) {
                            if let Ia1Item::Cast { goal, spell, level } = item {
                                saved = Some((spell, level, self.cell_of(goal)));
                            }
                            next = 0;
                            next_count = 4;
                        }
                    }
                }
                2 if ap > 0 => {
                    if let Some(&item) = self.ia1_attack_items(grid, table, id, friend).first() {
                        if self.ia1_do(grid, table, id, item, n, out) {
                            if let Ia1Item::Cast { goal, spell, level } = item {
                                let cell = self.cell_of(goal);
                                let empty_or_friend = self
                                    .fighters
                                    .iter()
                                    .find(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none())
                                    .is_none_or(|f| f.team == my_team);
                                friend |= empty_or_friend;
                                saved = Some((spell, level, cell));
                            }
                            next = 1;
                            next_count = 3;
                        }
                    }
                }
                3 => {
                    if let Some(foe) = self.nearest_foe(grid, id) {
                        self.move_near(grid, id, foe, n, out);
                    }
                }
                _ => {}
            }
            flag = next.wrapping_add(1);
            count = next_count - 1;
        }
    }

    /// The turn of monster `id`, by its AI (spec 44): IA 1, 2 and 3 run their phases and then walk into the range of
    /// their damage spell and cast it when they have the AP (`GA300`-like action from the monster, `GA<n>;<spell>`); the
    /// IA 102 monster runs its own; any other AI number is the game's blank AI, which does nothing. A monster only hurts
    /// with its spells. Then the states and the end of the action sequence.
    pub(super) fn monster_turn(&mut self, grid: &Grid, table: &SpellTable, id: i64, out: &mut Vec<ServerMessage>) {
        let n = self.next_action();
        let ia = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.ia);
        out.push(ServerMessage::ActionStarted(id));
        // a monster whose AI is not one of the ported ones plays the game's blank AI: it does nothing and its turn
        // ends (gives `Blank` to the AI numbers it does not know; ends the turn)
        // a clone has no monster grade in the game, so gives it the `Blocker` whatever its IA
        // number (spec 44 §81)
        let clone = self.fighters.iter().any(|f| f.id == id && f.clone);
        match ia {
            _ if clone => self.blocker_turn(grid, id, n, out),
            1 => self.ia1_turn(grid, table, id, n, out),
            2 => self.phased_turn(grid, table, id, n, out, false),
            3 => self.phased_turn(grid, table, id, n, out, true),
            IA_102 => self.ia102_turn(grid, table, id, n, out),
            IA_100 => self.ia100_turn(grid, table, id, n, out),
            IA_107 => self.ia107_turn(grid, table, id, n, out),
            HELPER_IA => self.helper_turn(grid, table, id, n, out),
            kraken::KRAKEN_IA => self.kraken_turn(grid, table, id, n, out),
            ia10::IA_10 => self.ia10_turn(grid, table, id, n, out),
            ia17::IA_17 => self.ia17_turn(grid, table, id, n, out),
            ia22::IA_22 => self.ia22_turn(grid, table, id, n, out),
            glyphs::DISCIPLE_IA => self.disciple_turn(grid, table, id, n, out),
            glyphs::IA_20 => self.ia20_turn(grid, table, id, n, out),
            crate::fight::collector::COLLECTOR_IA => self.ia7_turn(grid, table, id, n, out),
            ia110_121::FIRST_IA_110..=ia110_121::LAST_IA_121 => self.ia110_121_turn(grid, table, id, n, out),
            _ => {}
        }
        out.push(self.states());
        out.push(ServerMessage::ActionFinishedBy { n: i64::from(n), id });
    }

    /// The turn of the barrel `id` (IA 107, spec 44 §86): [`IA_107_STEPS`] steps. Carried, it casts its release spell on
    /// itself. Else it casts its throw spell at the first foe in line (not next to it) it has not thrown at this turn.
    /// The list of those it threw at starts empty each turn, as the game builds a new IA each turn. Ours: no time delays.
    pub(super) fn ia107_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        let mut done: Vec<i64> = Vec::new();
        for _ in 0..IA_107_STEPS {
            let Some(me) = self.fighters.iter().find(|f| f.id == id).cloned() else { return };
            if me.life <= 0 {
                return;
            }
            let spell_of = |spell: u32| me.spells.iter().copied().find(|&(s, _)| s == spell);
            if me.carried_by.is_some() {
                if let Some(release) = spell_of(IA_107_RELEASE) {
                    self.try_cast_at(grid, table, id, me.cell, release, n, out);
                }
                continue;
            }
            let Some(throw) = spell_of(IA_107_THROW) else { continue };
            let Some(l) = table.level(throw.0, throw.1) else { continue };
            let next = self
                .game_walk()
                .into_iter()
                .map(|i| &self.fighters[i])
                .filter(|f| f.life > 0 && f.id != id && (f.team != me.team || f.states.contains_key(&SOUL_STATE)))
                .filter(|f| !done.contains(&f.id))
                .filter(|f| {
                    let adjacent = [1u8, 3, 5, 7].iter().any(|&d| grid.neighbor(f.cell, d, true) == me.cell);
                    !adjacent
                        && sight::straight_direction(grid, f.cell, me.cell).is_some()
                        && self.may_cast_at(grid, id, throw.0, l, f.cell)
                })
                .map(|f| (f.id, f.cell))
                .next();
            if let Some((target, cell)) = next {
                self.try_cast_at(grid, table, id, cell, throw, n, out);
                done.push(target);
            }
        }
    }

    /// The turn of the boss helper `id` (IA 23, spec 44 §86): [`HELPER_STEPS`] steps; each walks to the nearest friend that
    /// is not a summon, or, when it does not walk, heals an ally (limit 100). Ours: no time delays.
    pub(super) fn helper_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        for _ in 0..HELPER_STEPS {
            if !self.fighters.iter().any(|f| f.id == id && f.life > 0) {
                return;
            }
            let walked =
                self.nearest_friend_no_summon(grid, id).is_some_and(|friend| self.move_near(grid, id, friend, n, out));
            if !walked {
                self.heal_if_possible(grid, table, id, false, 100, n, out);
            }
        }
    }

    /// The state of the AI of fighter `id` (the default when it has none).
    pub(super) fn ia_state_of(&self, id: i64) -> IaState {
        self.fighters.iter().find(|f| f.id == id).map_or_else(IaState::default, |f| f.ia_state)
    }

    /// The turn of a clone `id` (`Blocker`, spec 44 §81): it walks next to its nearest foe, or round it while it has the
    /// move points (the count is 4 again each time it walks round), and never casts, as the game's is
    /// null for a clone. The phase starts at 0 each turn, as the game builds a new IA each turn. Ours: no time delays.
    pub(super) fn blocker_turn(&mut self, grid: &Grid, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        let mut count = BLOCKER_STEPS;
        let mut flag: i32 = 0;
        while count > 0 {
            if let Some(foe) = self.nearest_foe(grid, id) {
                if flag == 0 && !self.move_near(grid, id, foe, n, out) && self.move_autour(grid, id, foe, n, out) {
                    count = BLOCKER_STEPS;
                    flag = -1;
                }
                flag += 1;
            }
            count -= 1;
        }
    }

    /// The turn of the IA 102 monster `id` (IA 102, spec 44 §18): up to [`IA_102_STEPS`] steps of its state machine. A step that
    /// acts sets the count again (3 or 4), as the game's `count`. Its state stays on the fighter from turn to turn.
    /// Ours: no time delays, and every turn starts with [`IA_102_STEPS`].
    pub(super) fn ia102_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        let mut count = IA_102_STEPS;
        while count > 0 && !self.ia_state_of(id).stop {
            if let Some(reset) = self.ia102_step(grid, table, id, n, out) {
                count = reset;
            }
            count -= 1;
        }
    }

    /// One step of the IA 102 monster `id` (spec 44 §18). Without a friend it walks away from its foes and keeps
    /// its phase. With a friend it runs the phase: 0 buffs the friend, 1 and 2 heal, 3 walks away. Returns the count
    /// the step sets, or `None` when it keeps the count.
    pub(super) fn ia102_step(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> Option<u8> {
        let Some(friend) = self.nearest_friend_no_summon(grid, id) else {
            let steps = self.far_from_foes(grid, id);
            self.walk_steps(grid, id, n, out, steps);
            return None;
        };
        let state = self.ia_state_of(id);
        let friend_cell = self.cell_of(friend);
        let mut flag = state.flag;
        let mut stop = false;
        let mut reset = None;
        match flag {
            0 => {
                if let Some((spell, level)) = self.ia102_buff(table, id, friend) {
                    if let Some(l) = table.level(spell, level) {
                        if self.move_to_cast(grid, l, id, friend, n, out) {
                            reset = Some(4);
                            flag = -1;
                        } else if self.reaches_from(grid, id, friend_cell, l) {
                            self.cast_heal(grid, id, friend, friend_cell, (spell, level), l, n, out);
                        }
                    }
                }
            }
            1 | 2 => {
                let me = self.fighters.iter().find(|f| f.id == id).cloned();
                let heal = me.as_ref().and_then(|m| self.best_heal(grid, table, m, friend_cell));
                if let (Some(heal), Some(hl)) = (heal, heal.and_then(|(s, l)| table.level(s, l))) {
                    if hl.max_range == 0 {
                        let my_cell = self.cell_of(id);
                        self.cast_heal(grid, id, id, my_cell, (heal.0, heal.1), hl, n, out);
                        reset = Some(4);
                        flag = 0;
                    } else if self.move_to_cast(grid, hl, id, friend, n, out)
                        || self.heal_if_possible(grid, table, id, false, 95, n, out)
                    {
                        // Walked to heal, or healed the ally: the count is 3 and the phase goes back to 0.
                        reset = Some(3);
                        flag = 0;
                    } else if self.heal_if_possible(grid, table, id, true, 95, n, out) {
                        stop = true;
                    }
                }
            }
            3 => {
                let steps = self.far_from_foes(grid, id);
                self.walk_steps(grid, id, n, out, steps);
            }
            _ => {}
        }
        // The game adds one to the phase after every step that has a friend (a buff that walked goes -1 to 0).
        flag = flag.wrapping_add(1);
        if let Some(f) = self.fighter_mut(id) {
            f.ia_state = IaState { flag, stop: state.stop || stop };
        }
        reset
    }

    /// The buff the IA 102 monster `id` gives its ally `friend` (spec 44 §38 and §65): among the buff levels of its spells, the one
    /// of the highest influence (it starts at -1500000 and the first of the best wins). No filter on
    /// the AP, the reach or a buff the ally already carries: the game does not check them here, and the step
    /// checks the cast after the choice, so a best buff that does not fit gives no cast and no other buff.
    /// The spells are walked in the game's order (spec 44 R10, 5a).
    pub(super) fn ia102_buff(&self, table: &SpellTable, id: i64, friend: i64) -> Option<(u32, u8)> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let same_team = self.fighters.iter().find(|f| f.id == friend).is_some_and(|f| f.team == me.team);
        let mut influence = -1_500_000;
        let mut best = None;
        for (spell, level) in spells_in_game_order(&me.spells) {
            let Some(l) = table.level(spell, level) else { continue };
            // the buffs of an ally are the spells of type 1 (spec 44 §28 and §34)
            if table.spell_type(spell) != Some(1) {
                continue;
            }
            let i = buff_influence(&l.effects, same_team);
            if influence < i {
                influence = i;
                best = Some((spell, level));
            }
        }
        best
    }

    ///, the monster branch (spec 44 §50): the type 1 spell of `id` with the most influence on `target`, among
    /// those that may be cast at the target's cell now. Strict `>` from -1 500 000: a negative influence can still be chosen,
    /// and the first of equal ones wins. The collector branch is not ported.
    pub(super) fn get_buff_spell(&self, grid: &Grid, table: &SpellTable, id: i64, target: i64) -> Option<(u32, u8)> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let target_cell = self.cell_of(target);
        let same_team = self.fighters.iter().find(|f| f.id == target).is_some_and(|f| f.team == me.team);
        let mut influence = -1_500_000;
        let mut best = None;
        for (spell, level) in spells_in_game_order(&me.spells) {
            let Some(l) = table.level(spell, level) else { continue };
            if table.spell_type(spell) != Some(1) {
                continue;
            }
            let i = buff_influence(&l.effects, same_team);
            if influence < i && self.may_cast_at(grid, id, spell, l, target_cell) {
                influence = i;
                best = Some((spell, level));
            }
        }
        best
    }

    ///, the damage branch (spec 44 §50): the damage spell (type 0) of `id` to cast at `cell`
    /// with the best influence, plus up to two more damage spells that fit in the monster's AP. Copies the game's three
    /// loops, including its quirk: the result is always the spell of the outer loop that set the best value, not the spell
    /// of the combination. The AP is the fighter's `max_ap` (the game uses the model's AP; spec 44 §50).
    pub(super) fn best_spell_for_target(
        &self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        cell: i32,
        list: &[(u32, u8)],
    ) -> Option<(u32, u8)> {
        let pa = self.fighters.iter().find(|f| f.id == id)?.max_ap;
        // (spell, level, AP, influence) of each damage spell that may be cast there and has an influence
        let usable: Vec<(u32, u8, i64, i64)> = list
            .iter()
            .filter_map(|&(spell, level)| {
                let l = table.level(spell, level)?;
                if table.spell_type(spell) != Some(0) || !self.may_cast_at(grid, id, spell, l, cell) {
                    return None;
                }
                let influence = get_influence(&l.effects);
                (influence != 0).then_some((spell, level, l.ap, influence))
            })
            .collect();
        let mut best = 0;
        let mut ss = None;
        for &(spell, level, ap, infl) in &usable {
            let mut infl1 = 0;
            let mut infl2 = 0;
            let mut used = [0_i64, 0];
            if infl > best {
                ss = Some((spell, level));
                used[0] = ap;
                infl1 = infl;
                best = infl1;
            }
            for &(_, _, ap2, infl_2) in &usable {
                if pa - used[0] < ap2 {
                    continue;
                }
                if infl1 + infl_2 > best {
                    ss = Some((spell, level));
                    used[1] = ap2;
                    infl2 = infl_2;
                    best = infl1 + infl2;
                }
                for &(_, _, ap3, infl_3) in &usable {
                    if pa - used[0] - used[1] >= ap3 && infl_3 + infl1 + infl2 > best {
                        ss = Some((spell, level));
                        best = infl_3 + infl1 + infl2;
                    }
                }
            }
        }
        ss
    }

    /// Whether fighter `id` can cast `l` at `cell` from where it stands: its AP pays, the distance is in the range and,
    /// when the level asks for it, the sight is clear (spec 44 R10, 2).
    pub(super) fn reaches_from(&self, grid: &Grid, id: i64, cell: i32, l: &spells::SpellLevel) -> bool {
        self.fighters
            .iter()
            .find(|f| f.id == id)
            .is_some_and(|me| me.ap >= l.ap && self.reach_ok(grid, id, me.cell, cell, l))
    }

    /// Walks monster `id` towards fighter `goal` until its spell `spell` reaches the goal (with
    ///, spec 44 §17). Nothing when it has no MP, cannot pay the spell, already reaches the goal from its cell,
    /// stands next to the goal, or has no way there. Otherwise it walks the shortest path, cut at the first cell where
    /// the spell reaches or at its MP. The reach is the one of `reach_ok`, sight included (spec 44 R10, 2).
    /// Returns whether it walked.
    #[allow(dead_code)] // the first caller is the IA 102 monster IA (spec 44 §17); the tests use it now
    pub(super) fn move_to_cast(
        &mut self,
        grid: &Grid,
        l: &spells::SpellLevel,
        id: i64,
        goal: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let Some(path) = self.cast_path(grid, l, id, goal) else { return false };
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return false };
        let (mp, ap) = (me.mp as usize, me.ap);
        let target = self.cell_of(goal);
        let reaches = |c: i32| l.ap <= ap && self.reach_ok(grid, id, c, target, l);
        // The game stops on the first cell where the spell reaches, inside the MP; else on the last cell the MP covers.
        let mut last = path.len().min(mp);
        if let Some(i) = path.iter().take(mp).position(|&c| reaches(c)) {
            last = i + 1;
        }
        self.walk_steps(grid, id, n, out, path[..last].to_vec())
    }

    /// The fighter `id` walks on its MP along the shortest path to `goal` and stops on the first cell next to it
    /// (spec 44 §20). Nothing happens when it already stands next to `goal`, has no MP, or has no
    /// path. The game also computes a cell around the goal, but never uses it, so it is not ported. Ours: the
    /// other living fighters are obstacles and the goal's own cell stays free for the path.
    pub(super) fn move_near(&mut self, grid: &Grid, id: i64, goal: i64, n: u32, out: &mut Vec<ServerMessage>) -> bool {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return false };
        let (from, mp) = (me.cell, me.mp);
        let target = self.cell_of(goal);
        if mp <= 0 || grid.distance(from, target) == 1 {
            return false;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        let Some(path) = find_path(grid, from, target, &options) else { return false };
        let mut steps = Vec::new();
        for c in path.into_iter().take(mp as usize) {
            steps.push(c);
            if grid.distance(c, target) == 1 {
                break;
            }
        }
        self.walk_steps(grid, id, n, out, steps)
    }

    /// The cells the fighter `id` walks on its MP to get away from its foes (spec 44 §14). Each
    /// step takes the diagonal neighbour that leaves the most of the ten nearest foes farther away than the fighter
    /// stands now; no such neighbour, no step. The walk goes along the shortest path to the last cell chosen, cut at
    /// the MP. Ours: the diagonals are the odd directions of `Grid::neighbor` in fight, and the border check is the
    /// one `neighbor` makes from the cell the step starts on. Empty when there is nothing to walk.
    pub(super) fn far_from_foes(&self, grid: &Grid, id: i64) -> Vec<i32> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let (team, start, mp) = (me.team, me.cell, me.mp.max(0) as usize);
        if mp == 0 {
            return Vec::new();
        }
        let mut foes: Vec<(i32, i32)> = self
            .fighters
            .iter()
            .filter(|f| f.team != team && f.life > 0)
            .map(|f| (grid.distance(start, f.cell), f.cell))
            .collect();
        foes.sort_unstable();
        foes.truncate(10);
        let occupied = self.occupied(id, id);
        let mut dest = start;
        let mut used = vec![start];
        for _ in 0..=mp {
            let depart = dest;
            let mut best = 0;
            for d in [1u8, 3, 5, 7] {
                let c = grid.neighbor(depart, d, true);
                if c < 0 || !grid.walkable(c, true) || occupied.contains(&c) || used.contains(&c) {
                    continue;
                }
                let farther = foes.iter().filter(|&&(dist, cell)| grid.distance(c, cell) > dist).count();
                if farther > best {
                    best = farther;
                    dest = c;
                }
            }
            used.push(dest);
        }
        if dest == start || !grid.walkable(dest, true) {
            return Vec::new();
        }
        let options = PathOptions { in_fight: true, occupied, max_steps: None };
        let Some(path) = find_path(grid, start, dest, &options) else { return Vec::new() };
        path.into_iter().take(mp).collect()
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod ia_models_tests;

mod glyphs;
#[cfg(test)]
mod glyphs_tests;
mod ia10;
#[cfg(test)]
mod ia10_tests;
mod ia110_121;
#[cfg(test)]
mod ia110_121_tests;
mod ia17;
#[cfg(test)]
mod ia17_tests;
mod ia22;
#[cfg(test)]
mod ia22_tests;
mod ia7;
#[cfg(test)]
mod ia7_tests;
mod kraken;
#[cfg(test)]
mod kraken_tests;
