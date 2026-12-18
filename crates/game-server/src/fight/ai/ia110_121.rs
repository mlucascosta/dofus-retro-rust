//! The ia110_121 AIs (IA 110 to 121, spec 44 §91): twelve phase machines with the same loop.

use super::*;

/// The IA numbers of the ia110_121: class 12 110 to class 9 121.
pub const FIRST_IA_110: u8 = 110;
pub const LAST_IA_121: u8 = 121;
/// The most steps of one ia110_121 turn: our guard (the game stops only by AP and MP, spec 44 §91).
const IA_110_121_STEP_CAP: u32 = 64;
/// The salt of the draw of class 4's trap cell, apart from the others.
const CLASS4_SALT: u64 = 0x5352_414D_0000_0116;

/// What the ia110_121 machine keeps over one turn: the phase, the count, the time (only whether it is 0 matters), the stop and
/// class 3's list of the foes it threw at.
struct Machine {
    flag: i32,
    count: i32,
    time: i32,
    stop: bool,
    thrown: Vec<i64>,
}

impl Machine {
    /// The game's `setNextParams`: the phase the step before the wanted one, the count and the time.
    fn next(&mut self, flag: i32, count: i32, time: i32) {
        (self.flag, self.count, self.time) = (flag, count, time);
    }
}

impl Fight {
    fn spell_of(&self, id: i64, spell: u32) -> Option<(u32, u8)> {
        self.fighters.iter().find(|f| f.id == id)?.spells.iter().copied().find(|&(s, _)| s == spell)
    }

    /// The cast of `spell` on the fighter `target`: false when there is no target, no such spell or the rules refuse.
    #[allow(clippy::too_many_arguments)] // the fight's usual arguments and the cast's own
    fn dp_cast(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        target: Option<i64>,
        spell: u32,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let Some(target) = target else { return false };
        let cell = self.cell_of(target);
        let Some(level) = self.spell_of(id, spell) else { return false };
        self.try_cast_at(grid, table, id, cell, level, n, out)
    }

    /// The walk of the game's "move to attack" on a fighter: true when it walked. No target or spell: no walk.
    #[allow(clippy::too_many_arguments)] // the fight's usual arguments and the cast's own
    fn dp_walk(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        target: Option<i64>,
        spell: u32,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let (Some(goal), Some((s, lv))) = (target, self.spell_of(id, spell)) else { return false };
        let Some(l) = table.level(s, lv) else { return false };
        if let Some(walked) = self.retreat_for_min_range(grid, l, id, goal, n, out) {
            return walked;
        }
        self.move_to_cast(grid, l, id, goal, n, out)
    }

    /// The retreat of the game's "move to attack" (spec 44 §91, pending 4): a foe nearer than the minimum range of the
    /// spell (and not next to the monster) makes it look, from its cell and up to 30 times, for a neighbour farther from
    /// the foe that lets the spell reach, and walk there. `Some(walked)` when a cell was found (the game then does not
    /// go on to the normal walk, walked or not); None when the normal walk goes on. Ours: a neighbour must also be
    /// walkable and free, and the walk must fit the MP.
    pub(super) fn retreat_for_min_range(
        &mut self,
        grid: &Grid,
        l: &SpellLevel,
        id: i64,
        goal: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> Option<bool> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (from, mp) = (me.cell, me.mp);
        let target = self.cell_of(goal);
        let mut dist = grid.distance(from, target);
        if mp <= 0 || l.min_range <= 1 || dist >= l.min_range || dist == 1 || self.reach_ok(grid, id, from, target, l) {
            return None;
        }
        let taken: HashSet<i32> = self.fighters.iter().filter(|f| f.life > 0).map(|f| f.cell).collect();
        let mut temp = from;
        for _ in 0..30 {
            let next = [1u8, 3, 5, 7].into_iter().map(|d| grid.neighbor(temp, d, true)).find(|&c| {
                c >= 0
                    && grid.walkable(c, true)
                    && !taken.contains(&c)
                    && grid.distance(c, target) > dist
                    && self.reach_ok(grid, id, c, target, l)
            });
            if let Some(c) = next {
                temp = c;
                dist = grid.distance(c, target);
            }
            if dist >= l.min_range {
                break;
            }
        }
        if temp == from || !self.reach_ok(grid, id, temp, target, l) {
            return None;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        let path = find_path(grid, from, temp, &options).filter(|p| p.len() <= mp as usize);
        Some(path.is_some_and(|p| self.walk_steps(grid, id, n, out, p)))
    }

    /// The game's "step in front of the foe" (spec 44 §91, pending 3): the monster walks toward the free cell, on one of
    /// the four straight lines through the foe and within `dist` of it, nearest to the monster (the first found keeps a
    /// tie), and stops on the first cell of its path that is in line with the foe. Nothing happens when it has no MP, is
    /// next to the foe, or no such cell is reachable. Ours: a line stops at the first cell that is not walkable or is
    /// taken, and the game's glyph check on the cells is not made. True when it walked.
    pub(super) fn move_in_front(
        &mut self,
        grid: &Grid,
        id: i64,
        foe: i64,
        dist: i32,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return false };
        let (from, mp) = (me.cell, me.mp);
        let target = self.cell_of(foe);
        if mp <= 0 || grid.distance(from, target) == 1 {
            return false;
        }
        let taken: HashSet<i32> = self.fighters.iter().filter(|f| f.life > 0).map(|f| f.cell).collect();
        let mut goal: Option<(i32, i32)> = None;
        for d in [1u8, 3, 5, 7] {
            let mut cell = target;
            for _ in 0..dist {
                cell = grid.neighbor(cell, d, true);
                if cell < 0 || !grid.walkable(cell, true) || taken.contains(&cell) {
                    break;
                }
                let away = grid.distance(from, cell);
                if goal.is_none_or(|(best, _)| away < best) {
                    goal = Some((away, cell));
                }
            }
        }
        let Some((_, goal)) = goal else { return false };
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, foe), max_steps: None };
        let Some(path) = find_path(grid, from, goal, &options) else { return false };
        let mut steps = Vec::new();
        for c in path.into_iter().take(mp as usize) {
            steps.push(c);
            if sight::straight_direction(grid, c, target).is_some() {
                break;
            }
        }
        self.walk_steps(grid, id, n, out, steps)
    }

    /// The walk away from the foes (spec 44 §14): true when it walked.
    fn dp_far(&mut self, grid: &Grid, id: i64, n: u32, out: &mut Vec<ServerMessage>) -> bool {
        let steps = self.far_from_foes(grid, id);
        self.walk_steps(grid, id, n, out, steps)
    }

    /// The game's check of the limits of `spell` (AP, states, wait, per turn and per target) on the cell of `target`.
    fn dp_may_launch(&self, table: &SpellTable, id: i64, spell: u32, target: Option<i64>) -> bool {
        let Some((s, lv)) = self.spell_of(id, spell) else { return false };
        let Some(l) = table.level(s, lv) else { return false };
        self.monster_may_launch(id, s, l, target.map(|t| self.cell_of(t)))
    }

    /// The step shared by most ia110_121 phases: walk to cast on `target`, else cast on it. True when it walked or cast.
    #[allow(clippy::too_many_arguments)] // the machine and the walk need the grid, the table, the caster, the target, the spell and the output
    fn dp_walk_or_cast(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        target: Option<i64>,
        spell: u32,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        self.dp_walk(grid, table, id, target, spell, n, out) || self.dp_cast(grid, table, id, target, spell, n, out)
    }

    /// The turn of the ia110_121 `id` (spec 44 §91).
    pub(super) fn ia110_121_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        let Some(ia) = self.fighters.iter().find(|f| f.id == id).map(|f| f.ia) else { return };
        let count = if ia == 110 || ia == 115 { 5 } else { 4 };
        let mut m = Machine { flag: 0, count, time: 0, stop: false, thrown: Vec::new() };
        let mut guard = 0;
        while !m.stop && m.count > 0 && guard < IA_110_121_STEP_CAP {
            guard += 1;
            let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return };
            if me.life <= 0 {
                return;
            }
            if m.time == 0 && me.ap == 0 && me.mp == 0 {
                m.stop = true;
                m.time = 1000;
            }
            self.ia110_121_phase(grid, table, id, n, out, ia, &mut m);
            m.flag += 1;
            m.count -= 1;
        }
    }

    #[allow(clippy::too_many_arguments)] // the phase needs the machine, the model and the fight's usual arguments
    fn ia110_121_phase(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
        ia: u8,
        m: &mut Machine,
    ) {
        let friend = self.fighters.iter().find(|f| f.id == id).and_then(|f| f.summoner);
        let foe = self.nearest_foe(grid, id);
        let flag = m.flag;
        match (ia, flag) {
            // class 12
            (110, 0) => {
                if self.spell_of(id, 1677).is_some() && friend.is_some() {
                    if self.dp_walk(grid, table, id, friend, 1677, n, out) {
                        m.next(-1, 6, 1000);
                    } else if self.dp_cast(grid, table, id, friend, 1677, n, out) {
                        m.time = 1500;
                    }
                }
            }
            (110, 1) => {
                if self.dp_walk(grid, table, id, foe, 1678, n, out) {
                    m.time = 1000;
                }
            }
            (110, 2) => {
                if self.dp_cast(grid, table, id, Some(id), 1676, n, out) {
                    m.time = 2000;
                }
            }
            (110, 3) => {
                if self.dp_cast(grid, table, id, foe, 1678, n, out) {
                    m.time = 2000;
                }
            }
            (110, 4) => {
                if self.dp_cast(grid, table, id, foe, 687, n, out) {
                    m.next(3, 2, 1500);
                } else {
                    self.dp_far(grid, id, n, out);
                }
            }
            // class 1
            (111, 0) => {
                if self.spell_of(id, 4).is_some() && friend.is_some() {
                    if self.dp_walk(grid, table, id, friend, 4, n, out) {
                        m.next(-1, 5, 1500);
                    } else if self.dp_cast(grid, table, id, friend, 4, n, out) {
                        m.time = 1500;
                    }
                }
            }
            (111, 1) => {
                if self.spell_of(id, 16).is_some()
                    && friend.is_some()
                    && self.dp_cast(grid, table, id, friend, 16, n, out)
                {
                    m.time = 1500;
                }
            }
            (111, 2) => {
                if self.spell_of(id, 2).is_some() && foe.is_some() {
                    if self.dp_walk(grid, table, id, foe, 2, n, out) {
                        m.next(1, 3, 1500);
                    } else if self.dp_cast(grid, table, id, foe, 2, n, out) {
                        m.time = 1500;
                    }
                }
            }
            (111, 3) => {
                if self.spell_of(id, 3).is_some() && foe.is_some() {
                    if self.dp_cast(grid, table, id, foe, 3, n, out) {
                        m.next(2, 2, 1250);
                    } else {
                        self.dp_far(grid, id, n, out);
                        m.time = 1500;
                    }
                }
            }
            // class 11
            (112, 0) => {
                if self.spell_of(id, 437).is_some() && self.dp_cast(grid, table, id, Some(id), 437, n, out) {
                    m.time = 1500;
                }
            }
            (112, 1) => {
                if self.spell_of(id, 434).is_some() && foe.is_some() {
                    if self.dp_cast(grid, table, id, foe, 434, n, out) {
                        m.next(1, 3, 1500);
                    } else if let (Some(enemy), Some(range)) = (foe, self.max_range_of(table, id, 434)) {
                        // not cast: out of its line, the game steps in front of the foe and starts again (spec 44 §91)
                        let (mine, theirs) = (self.cell_of(id), self.cell_of(enemy));
                        let in_line = mine == theirs
                            || (sight::straight_direction(grid, mine, theirs).is_some()
                                && grid.distance(mine, theirs) <= range);
                        if !in_line && self.move_in_front(grid, id, enemy, range, n, out) {
                            m.next(0, 4, 1500);
                        }
                    }
                }
            }
            (112, 2) => {
                if self.spell_of(id, 432).is_some() && foe.is_some() && self.dp_cast(grid, table, id, foe, 432, n, out)
                {
                    m.next(1, 3, 1500);
                }
            }
            (112, 3) => {
                if self.spell_of(id, 442).is_some() && foe.is_some() {
                    if self.dp_walk_or_cast(grid, table, id, foe, 442, n, out) {
                        m.next(2, 2, 1500);
                    } else {
                        self.dp_far(grid, id, n, out);
                        m.time = 1500;
                    }
                }
            }
            // class 10
            (113, 0) => {
                if self.dp_cast(grid, table, id, Some(id), 199, n, out) {
                    m.time = 1500;
                }
            }
            (113, 1) => {
                if self.dp_may_launch(table, id, 193, None) || self.dp_may_launch(table, id, 182, None) {
                    let walked = foe.is_some_and(|f| self.move_near(grid, id, f, n, out));
                    m.time = if walked { 1500 } else { 0 };
                }
            }
            (113, 2) => {
                if self.summon_step(grid, table, id, n, out) {
                    m.next(1, 3, 1500);
                }
            }
            (113, 3) => {
                if self.spell_of(id, 183).is_some() && foe.is_some() {
                    if self.dp_walk_or_cast(grid, table, id, foe, 183, n, out) {
                        m.next(1, 2, 1500);
                    } else {
                        self.dp_far(grid, id, n, out);
                        m.time = 1500;
                    }
                }
            }
            // class 2 (phase 0: toward the summoner with the spell 23; the game only reads its cell when it has no better
            // zone, so with no summoner the step is a no-op)
            (114, 0) => {
                if self.spell_of(id, 23).is_some() {
                    if self.dp_walk(grid, table, id, friend, 23, n, out) {
                        m.next(-1, 5, 1500);
                    } else if self.dp_cast(grid, table, id, friend, 23, n, out) {
                        m.next(0, 4, 1500);
                    }
                }
            }
            (114, 1) => {
                if self.spell_of(id, 22).is_some() {
                    if self.dp_walk(grid, table, id, friend, 22, n, out) {
                        m.next(0, 4, 1500);
                    } else if self.dp_cast(grid, table, id, friend, 22, n, out) {
                        m.next(1, 3, 1500);
                    }
                }
            }
            (114, 2) => {
                if self.spell_of(id, 29).is_some() {
                    if self.dp_walk(grid, table, id, friend, 29, n, out) {
                        m.next(1, 3, 1500);
                    } else if self.dp_cast(grid, table, id, friend, 29, n, out) {
                        m.next(2, 2, 1500);
                    }
                }
            }
            (114, 3) => {
                if self.dp_walk_or_cast(grid, table, id, foe, 24, n, out) {
                    m.next(2, 2, 1500);
                } else {
                    self.dp_far(grid, id, n, out);
                    m.time = 1500;
                }
            }
            // class 3
            (115, f) => {
                m.time = 200;
                match f {
                    0 => {
                        if self.dp_walk(grid, table, id, friend, 55, n, out) {
                            m.next(-1, 5, 1500);
                        } else if self.dp_cast(grid, table, id, friend, 55, n, out) {
                            m.time = 2000;
                        }
                    }
                    1 | 2 => {
                        let spell = if f == 1 { 52 } else { 54 };
                        if self.dp_cast(grid, table, id, Some(id), spell, n, out) {
                            m.time = 2000;
                        }
                    }
                    3 | 4 => self.class3_throw(grid, table, id, n, out, m),
                    _ => {}
                }
            }
            // class 4
            (116, 0) => {
                if self.dp_cast(grid, table, id, Some(id), 62, n, out) {
                    m.time = 1500;
                }
            }
            (116, 1) => {
                if foe.is_some_and(|f| self.move_near(grid, id, f, n, out)) {
                    m.time = 1500;
                }
            }
            (116, 2) => {
                let team = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.team);
                let mine = self.cell_of(id);
                let enemy_next = self
                    .cells_around(grid, mine, true)
                    .into_iter()
                    .any(|c| c >= 0 && self.fighters.iter().any(|f| f.cell == c && f.life > 0 && f.team != team));
                if enemy_next {
                    if self.dp_cast(grid, table, id, Some(id), 68, n, out) {
                        m.next(1, 3, 2000);
                    }
                } else if self.fighters.iter().any(|f| f.id == id && f.mp == 0) {
                    m.time = 500;
                } else {
                    m.next(0, 4, 200);
                }
            }
            (116, 3) => {
                // without a foe the game reads the cell of nothing: the step fails and the machine stops
                if foe.is_none() {
                    m.stop = true;
                }
                if let Some(target) = foe {
                    let mine = self.cell_of(id);
                    let own = self.cells_around(grid, mine, true);
                    let target_cell = self.cell_of(target);
                    let cells: Vec<i32> = self
                        .cells_around(grid, target_cell, false)
                        .into_iter()
                        .filter(|c| !own.contains(c) && *c != target_cell)
                        .collect();
                    let mut cast = false;
                    if !cells.is_empty() {
                        let seed = CLASS4_SALT ^ ((id as u64) << 32) ^ (u64::from(n) << 8) ^ (m.flag as u64);
                        let cell = cells[(roll(seed, 0) % cells.len() as u64) as usize];
                        if let Some(level) = self.spell_of(id, 65) {
                            cast = self.try_cast_at(grid, table, id, cell, level, n, out);
                        }
                    }
                    if cast {
                        m.next(2, 2, 2500);
                    } else {
                        self.dp_far(grid, id, n, out);
                        m.time = 2000;
                    }
                }
            }
            // class 5 (phase 0 summons; phase 1 reads the summoner)
            (117, 0) => {
                if self.summon_step(grid, table, id, n, out) {
                    m.time = 1500;
                }
            }
            (117, 1) => {
                if friend.is_none() {
                    // the cell of the summoner is read first: the step fails and the machine stops
                    m.stop = true;
                } else if let (Some(f), Some(_)) = (friend, self.spell_of(id, 94)) {
                    if self.dp_may_launch(table, id, 94, Some(f)) {
                        if self.dp_walk(grid, table, id, friend, 94, n, out) {
                            m.next(0, 4, 1500);
                        } else if self.dp_cast(grid, table, id, friend, 94, n, out)
                            || self.dp_cast(grid, table, id, Some(id), 94, n, out)
                        {
                            m.time = 1500;
                        }
                    }
                }
            }
            (117, 2) => {
                if self.dp_walk(grid, table, id, foe, 87, n, out) {
                    m.next(1, 3, 1500);
                } else if self.dp_cast(grid, table, id, foe, 87, n, out) {
                    m.time = 1500;
                }
            }
            (117, 3) => self.walk_cast_far(grid, table, id, n, out, m, foe, 83),
            // class 6
            (118, 0) | (118, 1) => {
                self.friend_phase(grid, table, id, n, out, m, friend, 118, if flag == 0 { (-1, 5) } else { (0, 4) })
            }
            (118, 2) => {
                if self.dp_cast(grid, table, id, Some(id), 101, n, out) {
                    m.time = 1500;
                }
            }
            (118, 3) => self.walk_cast_far(grid, table, id, n, out, m, foe, 109),
            // class 7
            (119, 0) => self.friend_phase(grid, table, id, n, out, m, friend, 132, (-1, 5)),
            (119, 1) => {
                if self.dp_cast(grid, table, id, Some(id), 2021, n, out) {
                    m.time = 1500;
                }
            }
            (119, 2) => {
                if self.spell_of(id, 123).is_some() {
                    if self.dp_walk(grid, table, id, foe, 123, n, out) {
                        m.next(1, 3, 1500);
                    } else if self.dp_cast(grid, table, id, foe, 123, n, out) {
                        m.time = 1500;
                    }
                }
            }
            (119, 3) => self.walk_cast_far(grid, table, id, n, out, m, foe, 122),
            // class 8
            (120, 0) | (120, 2) => {
                if self.dp_cast(grid, table, id, Some(id), if flag == 0 { 147 } else { 148 }, n, out) {
                    m.time = 1500;
                }
            }
            (120, 1) => self.friend_phase(grid, table, id, n, out, m, friend, 153, (0, 4)),
            (120, 3) => self.class8_cut(grid, table, id, n, out, m, foe),
            // class 9
            (121, 0) => {
                if self.dp_may_launch(table, id, 172, Some(id)) {
                    if friend.is_some_and(|f| self.move_near(grid, id, f, n, out)) {
                        m.next(-1, 5, 1500);
                    } else if self.dp_cast(grid, table, id, Some(id), 172, n, out) {
                        m.time = 1500;
                    }
                }
            }
            (121, 1) => self.friend_phase(grid, table, id, n, out, m, friend, 166, (0, 4)),
            (121, 2) => {
                let ap = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.ap);
                let cost = self.spell_of(id, 177).and_then(|(s, l)| table.level(s, l)).map(|l| l.ap);
                if cost.is_some_and(|c| c <= ap)
                    && foe.is_some()
                    && (self.dp_cast(grid, table, id, foe, 177, n, out)
                        || self.dp_walk(grid, table, id, foe, 177, n, out))
                {
                    m.next(1, 3, 1500);
                }
            }
            (121, 3) => self.walk_cast_far(grid, table, id, n, out, m, foe, 173),
            _ => {}
        }
    }

    /// The phase "walk to cast `spell` on the foe or cast it, next phase `(2, 2)`; else walk away": class 1-like (spec 44 §91).
    #[allow(clippy::too_many_arguments)]
    fn walk_cast_far(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
        m: &mut Machine,
        foe: Option<i64>,
        spell: u32,
    ) {
        if self.dp_walk_or_cast(grid, table, id, foe, spell, n, out) {
            m.next(2, 2, 1500);
        } else {
            self.dp_far(grid, id, n, out);
            m.time = 1500;
        }
    }

    /// The phases that read the summoner (class 6 0 and 1, class 7 0, class 8 1, class 9 1): the game reads the summoner's cell
    /// without a check, so with no summoner the step fails and the machine stops (spec 44 §91, pending 1). With one: when the limits of
    /// `spell` allow it on the summoner, walk to cast on it (next phase `next`), else cast on it.
    #[allow(clippy::too_many_arguments)]
    fn friend_phase(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
        m: &mut Machine,
        friend: Option<i64>,
        spell: u32,
        next: (i32, i32),
    ) {
        // the game reads the cell of the summoner before it looks at the spell: without one the step fails and the machine
        // stops there (the turn is left to the clock)
        let Some(f) = friend else {
            m.stop = true;
            return;
        };
        if !self.dp_may_launch(table, id, spell, Some(f)) {
            return;
        }
        if self.dp_walk(grid, table, id, friend, spell, n, out) {
            m.next(next.0, next.1, 1500);
        } else if self.dp_cast(grid, table, id, friend, spell, n, out) {
            m.time = 1500;
        }
    }

    /// class 3's phases 3 and 4 (spec 44 §91): the coin throw.
    fn class3_throw(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
        m: &mut Machine,
    ) {
        let nearest = self.nearest_foe(grid, id);
        let mut target = self.foe_within_except(grid, id, 0, 666, &m.thrown);
        if target.is_none() {
            m.thrown.clear();
            target = self.foe_within_except(grid, id, 0, 666, &m.thrown);
        }
        if nearest.is_some()
            && self.dp_may_launch(table, id, 51, nearest)
            && self.dp_cast(grid, table, id, nearest, 51, n, out)
        {
            m.next(2, 2, 1500);
            m.thrown.extend(nearest);
        } else if self.dp_walk(grid, table, id, target, 51, n, out) {
            m.next(2, 2, 1500);
        } else if self.dp_cast(grid, table, id, target, 51, n, out) {
            m.next(2, 2, 1500);
            m.thrown.extend(target);
        } else {
            self.dp_far(grid, id, n, out);
            m.time = 1500;
        }
    }

    /// The longest reach of the spell `spell` of the fighter `id` at its level; None for a spell it does not have.
    fn max_range_of(&self, table: &SpellTable, id: i64, spell: u32) -> Option<i32> {
        let (s, lv) = self.spell_of(id, spell)?;
        Some(table.level(s, lv)?.max_range)
    }

    /// class 8's phase 3 (spec 44 §91): the cut; out of reach on a line the game steps in front of the foe.
    #[allow(clippy::too_many_arguments)] // the fight's usual arguments and the cast's own
    fn class8_cut(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
        m: &mut Machine,
        foe: Option<i64>,
    ) {
        let me = self.fighters.iter().find(|f| f.id == id).map(|f| (f.ap, f.cell));
        let level = self.spell_of(id, 150).and_then(|(s, l)| table.level(s, l));
        if let (Some((ap, mine)), Some(l), Some(enemy)) = (me, level, foe) {
            if l.ap <= ap {
                if self.dp_cast(grid, table, id, foe, 150, n, out) {
                    m.next(2, 2, 1500);
                    return;
                }
                let theirs = self.cell_of(enemy);
                let in_line = mine == theirs
                    || (sight::straight_direction(grid, mine, theirs).is_some()
                        && grid.distance(mine, theirs) <= l.max_range);
                if !in_line && self.dp_walk(grid, table, id, foe, 150, n, out) {
                    m.next(2, 2, 1750);
                    return;
                }
                if in_line && self.move_in_front(grid, id, enemy, l.max_range, n, out) {
                    m.next(2, 2, 2000);
                    return;
                }
            }
        }
        m.time = i32::from(self.dp_far(grid, id, n, out));
    }
}
