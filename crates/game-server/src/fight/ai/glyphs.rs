//! The Disciple (IA 18) and IA 20 monster (IA 20), the AIs that read the glyphs of the fighter (spec 44 §90).

use super::*;

/// The IA numbers of the two models and their steps per turn.
pub const DISCIPLE_IA: u8 = 18;
const DISCIPLE_STEPS: u8 = 4;
pub const IA_20: u8 = 20;
const IA_20_STEPS: u8 = 2;

/// The monster the Disciple looks for in its team, and the two states it reads on it.
const MONSTER_1045: u32 = 1045;
const EVEN_STATE: i64 = 30;
const ODD_STATE: i64 = 29;
/// The glyph spells of the Disciple for the even and the odd state.
const EVEN_GLYPH: u32 = 1072;
const ODD_GLYPH: u32 = 1073;
/// The teleport and the attack of IA 20 monster.
const IA_20_TELEPORT: u32 = 445;
const IA_20_ATTACK: u32 = 949;
/// The salt of the draws of IA 20 monster (the order of the cells around the foe), apart from the others.
const IA_20_SALT: u64 = 0x4B41_534B_0000_0020;

impl Fight {
    /// Casts the spell `spell` of fighter `id` at `cell`, as the game's cast with a result does: true when it was cast.
    /// A spell the fighter does not have, or one the rules refuse, is a cast that did not happen.
    #[allow(clippy::too_many_arguments)] // the cast needs the grid, the table, the caster, the spell, its cell and the output
    fn cast_known(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        spell: u32,
        cell: i32,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let Some(level) =
            self.fighters.iter().find(|f| f.id == id).and_then(|f| f.spells.iter().copied().find(|&(s, _)| s == spell))
        else {
            return false;
        };
        self.try_cast_at(grid, table, id, cell, level, n, out)
    }

    /// The turn of the Disciple `id` (IA 18, spec 44 §90): [`DISCIPLE_STEPS`] steps. Ours: no time delays.
    pub(super) fn disciple_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        let (mut even, mut odd, mut ok) = (false, false, false);
        for _ in 0..DISCIPLE_STEPS {
            let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return };
            if me.life <= 0 {
                return;
            }
            let (team, mp, cell) = (me.team, me.mp, me.cell);
            // the monster 1045: the first of the team that is the monster 1045, in the order of the team's map
            let monster_1045 = self.game_walk().into_iter().map(|i| self.fighters[i].id).find(|&f| {
                self.fighters.iter().any(|o| o.id == f && o.team == team && o.template == Some(MONSTER_1045))
            });
            if let Some(k) = monster_1045 {
                for (state, mark) in [(EVEN_STATE, &mut even), (ODD_STATE, &mut odd)] {
                    if self.fighter_has_state(k, state) {
                        if let Some(f) = self.fighter_mut(k) {
                            f.states.remove(&state);
                        }
                        *mark = true;
                        if let Some(f) = self.fighter_mut(id) {
                            f.states.insert(state, 1);
                        }
                    }
                }
            }
            if ok && mp > 0 {
                if monster_1045.is_some_and(|k| self.move_near(grid, id, k, n, out)) {
                    return;
                }
            } else if even || odd {
                let spell = if even { EVEN_GLYPH } else { ODD_GLYPH };
                // the game turns `ok` on when the cast did NOT happen
                if !self.cast_known(grid, table, id, spell, cell, n, out) {
                    ok = true;
                    let on_cell = self.glyphs.iter().filter(|g| g.cell == cell).count();
                    for _ in 0..on_cell {
                        self.add_buff(id, id, 128, 1, 1, EVEN_GLYPH);
                    }
                }
            }
        }
    }

    /// The turn of IA 20 monster `id` (IA 20, spec 44 §90): [`IA_20_STEPS`] steps. Ours: no time delays.
    pub(super) fn ia20_turn(&mut self, grid: &Grid, table: &SpellTable, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        let mut coop = false;
        for step in 0..IA_20_STEPS {
            if !self.fighters.iter().any(|f| f.id == id && f.life > 0) {
                return;
            }
            let mut nearest = self.foe_within(grid, id, 0, 10).or_else(|| self.foe_within(grid, id, 0, 60));
            if let Some(foe) = nearest {
                self.move_near(grid, id, foe, n, out);
            }
            let my_cell = self.cell_of(id);
            if !coop && self.glyphs.iter().any(|g| g.caster == id && g.cell == my_cell) {
                nearest = self.foe_within(grid, id, 0, 10);
                // no foe counts as a cast that went right
                let teleport = |fight: &mut Fight, out: &mut Vec<ServerMessage>| match nearest {
                    None => true,
                    Some(foe) => {
                        let cell = fight.cell_of(foe);
                        fight.cast_known(grid, table, id, IA_20_TELEPORT, cell, n, out)
                    }
                };
                if !teleport(self, out) {
                    if let Some(foe) = nearest {
                        self.move_near(grid, id, foe, n, out);
                    }
                    coop = teleport(self, out);
                } else {
                    coop = true;
                }
            }
            if let Some(foe) = nearest {
                let (mine, theirs) = (self.cell_of(id), self.cell_of(foe));
                let seed = IA_20_SALT ^ ((id as u64) << 32) ^ (u64::from(n) << 8) ^ u64::from(step);
                // next to the foe: a free cell around it; farther: a cell on the way to it (spec 44 §90)
                let cell = if grid.distance(mine, theirs) <= 1 {
                    Some(self.free_cell_around_shuffled(grid, theirs, seed))
                } else {
                    self.ia20_cell_toward(grid, id, theirs)
                };
                if let Some(cell) = cell {
                    let occupied = self.fighters.iter().any(|f| f.cell == cell && f.life > 0 && f.carried_by.is_none());
                    if !occupied {
                        self.cast_known(grid, table, id, IA_20_ATTACK, cell, n, out);
                    }
                }
            }
        }
    }

    /// The cell IA 20 monster attacks when the foe is not next to it: of the cells of the way to the foe (one step at a
    /// time to the one nearest to it) within two cells of the monster, the last one that is neither the foe's cell nor one
    /// of the monster's glyphs. With none, the cell next to the monster toward the foe, and nothing if it is occupied.
    fn ia20_cell_toward(&self, grid: &Grid, id: i64, foe_cell: i32) -> Option<i32> {
        let mine = self.cell_of(id);
        let glyphs: Vec<i32> = self.glyphs.iter().filter(|g| g.caster == id).map(|g| g.cell).collect();
        let (mut at, mut seen, mut best) = (mine, vec![mine], None);
        for _ in 0..2 {
            let next = [1u8, 3, 5, 7]
                .into_iter()
                .map(|d| grid.neighbor(at, d, true))
                .filter(|&c| c >= 0 && grid.walkable(c, true) && !seen.contains(&c))
                .min_by_key(|&c| grid.distance(c, foe_cell));
            let Some(c) = next else { break };
            seen.push(c);
            at = c;
            if c != foe_cell && !glyphs.contains(&c) && grid.distance(mine, c) < 3 {
                best = Some(c);
            }
        }
        if best.is_some() {
            return best;
        }
        let dir = sight::straight_direction(grid, mine, foe_cell).unwrap_or_else(|| grid.facing(mine, foe_cell) | 1);
        Some(grid.neighbor(mine, dir, true)).filter(|&c| c >= 0)
    }

    /// The first free walkable cell next to `cell`, the four directions in a random order (the game's), or 0 when none.
    fn free_cell_around_shuffled(&self, grid: &Grid, cell: i32, seed: u64) -> i32 {
        let mut dirs = [5u8, 3, 1, 7];
        for i in (1..dirs.len()).rev() {
            dirs.swap(i, (roll(seed, i as u64) % (i as u64 + 1)) as usize);
        }
        for d in dirs {
            let c = grid.neighbor(cell, d, true);
            let occupied = self.fighters.iter().any(|f| f.cell == c && f.life > 0 && f.carried_by.is_none());
            if c >= 0 && !occupied && grid.walkable(c, true) {
                return c;
            }
        }
        0
    }
}
