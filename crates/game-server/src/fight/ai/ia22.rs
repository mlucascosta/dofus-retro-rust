//! The IA 22 monster boss (IA 22, spec 44 §92).

use super::*;

/// The IA number of the IA 22 monster boss and its steps per turn: the game builds it with 4.
pub const IA_22: u8 = 22;
const IA_22_STEPS: u8 = 4;
/// The spell of the vulnerability the boss casts on itself, and the base AP from which it casts it.
const VULNERABILITY_SPELL: u32 = 1039;
const VULNERABILITY_AP: i64 = 14;
/// The spell of the teleport the boss casts at the nearest foe.
const TELEPORT_SPELL: u32 = 1041;

impl Fight {
    /// The level of the spell `spell` the monster `id` knows.
    fn known_spell(&self, id: i64, spell: u32) -> Option<(u32, u8)> {
        self.fighters.iter().find(|f| f.id == id)?.spells.iter().copied().find(|&(s, _)| s == spell)
    }

    /// The turn of the IA 22 monster boss `id` (IA 22, spec 44 §92): four steps with no state. A step casts the vulnerability on
    /// itself when its base AP reach 14 (below that the cast counts as done). Done, it casts the teleport at the nearest foe;
    /// if the teleport is cast it walks away from the foes, else it walks to the foe, tries the teleport again and walks away
    /// if that one is cast; then it summons. If the vulnerability was tried and failed it buffs itself and walks to the foe.
    /// Ours: no time delays, and no extra packet for the failed vulnerability.
    pub(super) fn ia22_turn(&mut self, grid: &Grid, table: &SpellTable, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        for _ in 0..IA_22_STEPS {
            let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return };
            if me.life <= 0 {
                return;
            }
            let (base_ap, my_cell) = (me.max_ap, me.cell);
            let vulnerable = base_ap < VULNERABILITY_AP
                || self
                    .known_spell(id, VULNERABILITY_SPELL)
                    .is_some_and(|spell| self.try_cast_at(grid, table, id, my_cell, spell, n, out));
            let foe = self.nearest_foe(grid, id);
            if vulnerable {
                if !self.ia22_teleport(grid, table, id, foe, n, out) {
                    if let Some(foe) = foe {
                        self.move_near(grid, id, foe, n, out);
                    }
                    if self.ia22_teleport(grid, table, id, foe, n, out) {
                        self.ia22_walk_away(grid, id, n, out);
                    }
                } else {
                    self.ia22_walk_away(grid, id, n, out);
                }
                if self.fighters.iter().any(|f| f.id == id && f.ap > 0) {
                    self.summon_step(grid, table, id, n, out);
                }
            } else {
                let cell = self.cell_of(id);
                if let Some(spell) = self.get_buff_spell(grid, table, id, id) {
                    self.try_cast_at(grid, table, id, cell, spell, n, out);
                }
                if let Some(foe) = foe {
                    self.move_near(grid, id, foe, n, out);
                }
            }
        }
    }

    /// Casts the teleport of the boss `id` at the cell of `foe`; whether it was cast.
    fn ia22_teleport(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        foe: Option<i64>,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let (Some(foe), Some(spell)) = (foe, self.known_spell(id, TELEPORT_SPELL)) else { return false };
        let cell = self.cell_of(foe);
        self.try_cast_at(grid, table, id, cell, spell, n, out)
    }

    fn ia22_walk_away(&mut self, grid: &Grid, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        let steps = self.far_from_foes(grid, id);
        self.walk_steps(grid, id, n, out, steps);
    }
}
