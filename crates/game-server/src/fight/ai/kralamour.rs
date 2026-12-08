//! The giant Kralamour (IA 10, spec 44 §88).

use super::*;

/// The IA number of the giant Kralamour and its steps per turn: the game builds it with 4.
pub const KRALAMOUR_IA: u8 = 10;
const KRALAMOUR_STEPS: u8 = 4;

/// The four summon spells of the giant, each with the monster it summons and the state the giant keeps for it: the
/// spell is left off the list while that monster is alive, and after a summon the state of the first monster found
/// (in this order) is taken off.
const KRALAMOUR_SUMMONS: [(u32, u32, i64); 4] = [(1108, 1092, 38), (1109, 1091, 37), (1110, 1090, 36), (1107, 424, 35)];

impl Fight {
    /// Whether a living monster of the table number `template` is in the fight.
    fn has_monster_in_fight(&self, template: u32) -> bool {
        self.fighters.iter().any(|f| f.life > 0 && f.template == Some(template))
    }

    /// The turn of the giant Kralamour `id` (IA 10, spec 44 §88): four phases in steps, with no walk and no repeat of the
    /// last cast. Phase 1 buffs (the buff list of IA 1) and goes back to 4 steps; phase 2 summons, without the spells whose
    /// monster is already alive, and takes the state of the first such monster off; phase 3 attacks without walking
    /// (the attack list of IA 2); phase 4 buffs. A phase that did nothing leaves the count to run down. Ours: the state
    /// lasts this turn only, and the loop guard [`IA1_STEP_CAP`] bounds it.
    pub(super) fn kralamour_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        let mut flag: u8 = 0;
        let mut count = KRALAMOUR_STEPS;
        let mut steps = 0;
        while count > 0 && steps < IA1_STEP_CAP {
            steps += 1;
            let ap = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.ap);
            // the phase the step leaves in the state, and the count it leaves
            let (mut next, mut next_count) = (flag, count);
            match flag {
                1 | 4 if ap > 0 => {
                    if let Some(&item) = self.ia1_buff_items(grid, table, id).first() {
                        if self.ia1_do(grid, table, id, item, n, out) {
                            (next, next_count) = if flag == 1 { (0, 5) } else { (3, 2) };
                        }
                    }
                }
                2 if ap > 0 => {
                    let skip: Vec<u32> = KRALAMOUR_SUMMONS
                        .iter()
                        .filter(|&&(_, monster, _)| self.has_monster_in_fight(monster))
                        .map(|&(spell, _, _)| spell)
                        .collect();
                    if self.summon_step_except(grid, table, id, n, out, &skip) {
                        if let Some(&(_, _, state)) =
                            KRALAMOUR_SUMMONS.iter().find(|&&(_, monster, _)| self.has_monster_in_fight(monster))
                        {
                            if let Some(f) = self.fighter_mut(id) {
                                f.states.remove(&state);
                            }
                        }
                        (next, next_count) = (1, 4);
                    }
                }
                3 if ap > 0 => {
                    if let Some(&item) = self.ia2_reach_items(grid, table, id).first() {
                        if self.ia1_do(grid, table, id, item, n, out) {
                            (next, next_count) = (2, 3);
                        }
                    }
                }
                _ => {}
            }
            flag = next.wrapping_add(1);
            count = next_count - 1;
        }
    }
}
