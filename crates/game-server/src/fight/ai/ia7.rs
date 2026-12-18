//! The AI of the collector (model 7, spec 44 §93): the collector of a guild plays its guild's spells in five phases.

use super::*;

/// The steps of a turn: the game builds the AI with a count of 7 each turn.
const IA_7_STEPS: u8 = 7;
/// The buffs it casts on itself (phase 0), the debuff it casts on a buffed foe (phase 1), the attacks in the order it
/// looks for them (phase 2) and the shield it casts on itself (phase 3).
const BUFF_SPELLS: [u32; 5] = [461, 451, 452, 453, 454];
const DEBUFF_SPELL: u32 = 460;
const ATTACK_SPELLS: [u32; 5] = [458, 456, 457, 458, 462];
const SHIELD_SPELL: u32 = 459;
/// The attack spell that hits an area (the rock): it is cast only where it reaches more than one fighter.
const ROCK_SPELL: u32 = 458;
/// A foe farther than this is not a target of the debuff.
const DEBUFF_REACH: i32 = 12;

impl Fight {
    /// The first spell of the collector `id`, in the order of its guild's spells, that is one of `wanted` and may be cast
    /// at `cell` now.
    fn ia7_best_spell(&self, grid: &Grid, table: &SpellTable, id: i64, wanted: &[u32], cell: i32) -> Option<(u32, u8)> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        me.spells.iter().copied().find(|&(spell, level)| {
            wanted.contains(&spell)
                && table.level(spell, level).is_some_and(|l| self.may_cast_at(grid, id, spell, l, cell))
        })
    }

    /// The turn of the collector `id` (model 7, spec 44 §93): seven steps with a phase that goes up by one at each step
    /// that had a foe to play against (with none it walks away and the phase stays). Phase 0 casts a buff on itself and
    /// stays in the phase (back to 6 steps) while another buff is left; phase 1 casts the debuff on a foe that carries
    /// more than one buff, within twelve cells; phase 2 casts the first attack that reaches the nearest foe (the rock only
    /// where it hits two or more); phase 3 casts the shield on itself; phase 4 walks away from the foes. Ours: no time
    /// delays, the walk to reach a target is left out (a spell is cast only where it already reaches) and the rock counts
    /// the fighters on the cell and around it.
    pub(super) fn ia7_turn(&mut self, grid: &Grid, table: &SpellTable, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        let mut phase: i32 = 0;
        let mut count = i32::from(IA_7_STEPS);
        while count > 0 {
            let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return };
            if me.life <= 0 {
                return;
            }
            let my_cell = me.cell;
            let Some(foe) = self.nearest_foe(grid, id) else {
                let steps = self.far_from_foes(grid, id);
                self.walk_steps(grid, id, n, out, steps);
                count -= 1;
                continue;
            };
            match phase {
                0 => {
                    if let Some(spell) = self.ia7_best_spell(grid, table, id, &BUFF_SPELLS, my_cell) {
                        self.try_cast_at(grid, table, id, my_cell, spell, n, out);
                        let cell = self.cell_of(id);
                        if self.ia7_best_spell(grid, table, id, &BUFF_SPELLS, cell).is_some() {
                            phase = -1;
                            count = 6;
                        }
                    }
                }
                1 => {
                    if let Some(target) = self.ia7_debuff_target(grid, id) {
                        let cell = self.cell_of(target);
                        if let Some(spell) = self.ia7_best_spell(grid, table, id, &[DEBUFF_SPELL], cell) {
                            self.try_cast_at(grid, table, id, cell, spell, n, out);
                        }
                    }
                }
                2 => {
                    let cell = self.cell_of(foe);
                    if let Some(spell) = self.ia7_best_spell(grid, table, id, &ATTACK_SPELLS, cell) {
                        if spell.0 != ROCK_SPELL || self.ia7_rock_hits(grid, id, cell) > 1 {
                            self.try_cast_at(grid, table, id, cell, spell, n, out);
                        }
                    }
                }
                3 => {
                    if let Some(spell) = self.ia7_best_spell(grid, table, id, &[SHIELD_SPELL], my_cell) {
                        self.try_cast_at(grid, table, id, my_cell, spell, n, out);
                    }
                }
                4 => {
                    let steps = self.far_from_foes(grid, id);
                    self.walk_steps(grid, id, n, out, steps);
                }
                _ => {}
            }
            phase += 1;
            count -= 1;
        }
    }

    /// A foe of the collector `id` within [`DEBUFF_REACH`] cells that carries more than one buff: the first in fight order
    /// (the game draws one at random; ours is the first, so the turn is the same every time).
    fn ia7_debuff_target(&self, grid: &Grid, id: i64) -> Option<i64> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        self.game_walk()
            .into_iter()
            .map(|i| &self.fighters[i])
            .find(|f| {
                f.team != me.team && f.life > 0 && f.buffs.len() > 1 && grid.distance(me.cell, f.cell) <= DEBUFF_REACH
            })
            .map(|f| f.id)
    }

    /// How many living fighters other than the collector `id` stand on `cell` or next to it (what the rock reaches).
    fn ia7_rock_hits(&self, grid: &Grid, id: i64, cell: i32) -> usize {
        self.fighters.iter().filter(|f| f.id != id && f.life > 0 && grid.distance(f.cell, cell) <= 1).count()
    }
}
