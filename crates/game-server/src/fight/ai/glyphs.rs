//! The Disciple (IA 18) and Kaskargo (IA 20), the AIs that read the glyphs of the fighter (spec 44 §90).

use super::*;

/// The IA numbers of the two models and their steps per turn.
pub const DISCIPLE_IA: u8 = 18;
const DISCIPLE_STEPS: u8 = 4;
pub const KASKARGO_IA: u8 = 20;
const KASKARGO_STEPS: u8 = 2;

/// The monster the Disciple looks for in its team, and the two states it reads on it.
const KIMBO_MONSTER: u32 = 1045;
const EVEN_STATE: i64 = 30;
const ODD_STATE: i64 = 29;
/// The glyph spells of the Disciple for the even and the odd state.
const EVEN_GLYPH: u32 = 1072;
const ODD_GLYPH: u32 = 1073;
/// The teleport and the attack of Kaskargo.
const KASKARGO_TELEPORT: u32 = 445;
const KASKARGO_ATTACK: u32 = 949;
/// The salt of the draws of Kaskargo (the order of the cells around the foe), apart from the others.
const KASKARGO_SALT: u64 = 0x4B41_534B_0000_0020;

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
            // the Kimbo: the first of the team that is the monster 1045, in the order of the team's map
            let kimbo = self.game_walk().into_iter().map(|i| self.fighters[i].id).find(|&f| {
                self.fighters.iter().any(|o| o.id == f && o.team == team && o.template == Some(KIMBO_MONSTER))
            });
            if let Some(k) = kimbo {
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
                if kimbo.is_some_and(|k| self.move_near(grid, id, k, n, out)) {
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

    /// The turn of Kaskargo `id` (IA 20, spec 44 §90): [`KASKARGO_STEPS`] steps. Ours: no time delays.
    pub(super) fn kaskargo_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        let mut coop = false;
        for step in 0..KASKARGO_STEPS {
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
                        fight.cast_known(grid, table, id, KASKARGO_TELEPORT, cell, n, out)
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
                // only the foe within one cell (spec 44 §90, pending 1)
                if grid.distance(mine, theirs) <= 1 {
                    let seed = KASKARGO_SALT ^ ((id as u64) << 32) ^ (u64::from(n) << 8) ^ u64::from(step);
                    let cell = self.free_cell_around_shuffled(grid, theirs, seed);
                    let occupied = self.fighters.iter().any(|f| f.cell == cell && f.life > 0 && f.carried_by.is_none());
                    if !occupied {
                        self.cast_known(grid, table, id, KASKARGO_ATTACK, cell, n, out);
                    }
                }
            }
        }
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
