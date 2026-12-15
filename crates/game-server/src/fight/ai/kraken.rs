//! The Kraken's tentacle (IA 11, spec 44 §87).

use super::*;

/// The IA number of the Kraken's tentacle and its steps per turn: the game builds it with 2.
pub const KRAKEN_IA: u8 = 11;
const KRAKEN_STEPS: u8 = 2;

/// The salt of the draws of the tentacle (the foe it casts at), apart from the others.
const KRAKEN_SALT: u64 = 0x4B52_414B_0000_0011;

/// The spells of the "other spell" of the tentacle, in the order the game looks for them.
const KRAKEN_OTHER: [u32; 4] = [261, 1100, 1101, 1102];

/// The cells the game's area search gives for the zone `shape size` centred on `cell` for a cast from `from` (spec 44
/// §87): a circle (the cells in rings, directions `b`, `d`, `f`, `h`), a cross or a line; any other letter is the cell only.
fn search_area(grid: &Grid, cell: i32, from: i32, area: &str) -> Vec<i32> {
    let mut cells = vec![cell];
    let mut chars = area.chars();
    let (Some(shape), Some(size)) = (chars.next(), chars.next().and_then(retro_protocol::path::alphabet_index)) else {
        return cells;
    };
    match shape {
        'C' => {
            for _ in 0..size {
                for c in cells.clone() {
                    for d in [1u8, 3, 5, 7] {
                        let next = grid.neighbor(c, d, true);
                        if next >= 0 && !cells.contains(&next) {
                            cells.push(next);
                        }
                    }
                }
            }
        }
        'X' => {
            for d in [1u8, 3, 5, 7] {
                let mut c = cell;
                for _ in 0..size {
                    c = grid.neighbor(c, d, true);
                    if c < 0 {
                        break;
                    }
                    cells.push(c);
                }
            }
        }
        'L' => {
            if let Some(d) = sight::straight_direction(grid, from, cell) {
                let mut c = cell;
                for _ in 0..size {
                    c = grid.neighbor(c, d, true);
                    if c < 0 {
                        break;
                    }
                    cells.push(c);
                }
            }
        }
        _ => {}
    }
    cells
}

impl Fight {
    /// The turn of the tentacle `id` (IA 11, spec 44 §87): [`KRAKEN_STEPS`] steps.
    pub(super) fn kraken_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        for step in 0..KRAKEN_STEPS {
            let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return };
            if me.life <= 0 {
                return;
            }
            let seed = KRAKEN_SALT ^ ((id as u64) << 32) ^ (u64::from(n) << 8) ^ (u64::from(step) << 4);
            self.kraken_cast(grid, table, id, n, seed, out);
            let nearest = self.foe_within(grid, id, 0, 10).or_else(|| self.foe_within(grid, id, 0, 50));
            let (team, cell) = self.fighters.iter().find(|f| f.id == id).map_or((0, 0), |f| (f.team, f.cell));
            let next_to_foe = self.enemy_fighter_around(grid, cell, team, false).is_some_and(|v| !v.is_empty());
            if !next_to_foe {
                if let Some(foe) = nearest {
                    self.move_near(grid, id, foe, n, out);
                }
            }
            self.kraken_cast(grid, table, id, n, seed ^ 1, out);
            self.kraken_other(grid, table, id, n, seed ^ 2, out);
        }
    }

    /// The nearest foe of `id` at `min..=max` cells, as the game looks for it (spec 44 §87): the fighters in the game's
    /// order, the summons (unless `id` is one) and the static summons left out on the first pass, then all of them; a foe at a distance not above
    /// the best so far replaces it, so on a tie the last one wins.
    pub(super) fn foe_within(&self, grid: &Grid, id: i64, min: i32, max: i32) -> Option<i64> {
        self.foe_within_except(grid, id, min, max, &[])
    }

    /// [`Fight::foe_within`] leaving out the fighters in `skip` (the game's list of fighters to avoid).
    pub(super) fn foe_within_except(&self, grid: &Grid, id: i64, min: i32, max: i32, skip: &[i64]) -> Option<i64> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (team, cell, summon) = (me.team, me.cell, me.summoner.is_some());
        for with_summons in [false, true] {
            let mut limit = max;
            let mut found = None;
            for f in self.game_walk().into_iter().map(|i| &self.fighters[i]) {
                let is_static = f.template.is_some_and(|m| STATIC_SUMMONS.contains(&m));
                if !with_summons && (f.summoner.is_some() && !summon || is_static) {
                    continue;
                }
                if f.life <= 0 || is_hidden(f) || f.team == team || skip.contains(&f.id) {
                    continue;
                }
                let d = grid.distance(cell, f.cell);
                if d <= limit && d >= min {
                    limit = d;
                    found = Some(f.id);
                }
            }
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// The Kraken cast of the tentacle `id` (spec 44 §87): the first of the spells 1096, 1097, 1098 and 1099 it has, with the
    /// states 31 to 33 the last three ask for. True when it stopped on one (a state ahead, or a cast).
    fn kraken_cast(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        seed: u64,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        for (spell, state) in [(1096u32, None), (1097, Some(31i64)), (1098, Some(32)), (1099, Some(33))] {
            let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return false };
            let Some(level) = me.spells.iter().copied().find(|&(s, _)| s == spell) else { continue };
            let (team, cell, ap) = (me.team, me.cell, me.ap);
            if let Some(state) = state {
                if !me.states.contains_key(&state) {
                    continue;
                }
                if me.states.contains_key(&(state + 1)) {
                    return true;
                }
            }
            if spell == 1096 && ap == 4 {
                if let Some(first) = me.spells.iter().copied().find(|&(s, _)| s == 261) {
                    self.try_cast_at(grid, table, id, cell, first, n, out);
                }
            }
            if let Some(foes) = self.enemy_fighter_around(grid, cell, team, true).filter(|v| !v.is_empty()) {
                let foe = foes[(roll(seed, u64::from(spell)) % foes.len() as u64) as usize];
                let at = self.cell_of(foe);
                self.try_cast_at(grid, table, id, at, (spell, level.1), n, out);
            }
            let cell = self.cell_of(id);
            self.try_cast_at(grid, table, id, cell, (spell, level.1), n, out);
            return true;
        }
        false
    }

    /// The other spell of the tentacle `id` (spec 44 §87): the best zone, else a random foe next to it.
    fn kraken_other(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        seed: u64,
        out: &mut Vec<ServerMessage>,
    ) {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return };
        let (team, cell) = (me.team, me.cell);
        let Some(spell) = KRAKEN_OTHER.iter().find_map(|&s| me.spells.iter().copied().find(|&(sp, _)| sp == s)) else {
            return;
        };
        let Some(l) = table.level(spell.0, spell.1) else { return };
        let best = self.best_target_zone(grid, id, spell.0, l);
        let target = if best == 0 {
            self.enemy_fighter_around(grid, cell, team, true)
                .filter(|v| !v.is_empty())
                .map_or(0, |foes| self.cell_of(foes[(roll(seed, 7) % foes.len() as u64) as usize]))
        } else {
            best % 1000
        };
        if target != 0 {
            self.try_cast_at(grid, table, id, target, spell, n, out);
        }
    }

    /// The best cell to cast the level `l` of `spell` from the cell of `id` (spec 44 §87): the cell plus 1000 times the
    /// foes in its zone, or 0.
    pub(super) fn best_target_zone(&self, grid: &Grid, id: i64, spell: u32, l: &SpellLevel) -> i32 {
        if l.area.is_empty() || l.area.starts_with("Pa") {
            return 0;
        }
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return 0 };
        let (team, launch) = (me.team, me.cell);
        let candidates = if l.max_range != 0 {
            let size = l.max_range.min(20) as u8;
            let letter = (b'a' + size) as char;
            search_area(grid, launch, launch, &format!("C{letter}"))
        } else {
            vec![launch]
        };
        let (mut best_count, mut best_cell) = (0, -1);
        for cell in candidates {
            if !self.may_cast_at(grid, id, spell, l, cell) {
                continue;
            }
            let zone = search_area(grid, cell, launch, &l.area);
            let count = zone
                .iter()
                .filter(|&&c| {
                    self.fighters
                        .iter()
                        .find(|f| f.life > 0 && f.cell == c && f.carried_by.is_none())
                        .is_some_and(|f| f.team != team)
                })
                .count();
            if count > best_count {
                let ally = self
                    .fighters
                    .iter()
                    .any(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none() && f.team == team);
                if ally {
                    continue;
                }
                best_count = count;
                best_cell = cell;
            }
        }
        if best_count > 0 && best_cell != -1 {
            best_cell + best_count as i32 * 1000
        } else {
            0
        }
    }
}
