//! The IA 17 monster (IA 17, spec 44 §93).

use super::*;

/// The IA number of the IA 17 monster and its steps per turn: the game builds it with 6.
pub const IA_17: u8 = 17;
const IA_17_STEPS: u8 = 6;
/// The spell the highest-reach list keeps even with a teleport or pull effect.
const KEPT_WITH_BOND: u32 = 805;
/// The cells the game accepts as a target cell of a cast (the map without its edge).
const CAST_CELLS: std::ops::RangeInclusive<i32> = 15..=463;

/// The spell lists the IA 17 monster builds from its spells (spec 44 §93), each in the game's spell order.
#[derive(Debug, Default)]
pub(super) struct Ia17Lists {
    /// The spells with a summon effect.
    pub summons: Vec<(u32, u8)>,
    /// Damage spells with no teleport or pull effect and a reach under 3.
    pub close: Vec<(u32, u8)>,
    /// Damage spells with a reach over 1, without teleport or pull (spell 805 excepted).
    pub far: Vec<(u32, u8)>,
    /// The last spell with a teleport or pull effect, and whether it has the pull.
    pub bond: Option<((u32, u8), bool)>,
}

impl Fight {
    /// The spell lists of the IA 17 monster `id` (spec 44 §93).
    pub(super) fn ia17_lists(&self, table: &SpellTable, id: i64) -> Ia17Lists {
        let mut lists = Ia17Lists::default();
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return lists };
        for (spell, level) in spells_in_game_order(&me.spells) {
            let Some(l) = table.level(spell, level) else { continue };
            let has = |effect: u32| l.effects.iter().any(|e| e.id == effect);
            if has(spells::SUMMON_EFFECT) {
                lists.summons.push((spell, level));
            }
            let bonded = has(spells::TELEPORT_EFFECT) || has(spells::PULL_EFFECT);
            if bonded {
                lists.bond = Some(((spell, level), has(spells::PULL_EFFECT)));
            }
            if table.spell_type(spell) == Some(0) {
                if !bonded && l.max_range < 3 {
                    lists.close.push((spell, level));
                }
                if (!bonded || spell == KEPT_WITH_BOND) && l.max_range > 1 {
                    lists.far.push((spell, level));
                }
            }
        }
        lists
    }

    /// The turn of the IA 17 monster `id` (IA 17, spec 44 §93): six steps. A step tries, until one acts: a summon (twice);
    /// with MP and no foe within 2 cells, a walk round the nearest foe; with AP and no foe within 2, the teleport or pull
    /// spell on that foe, then the far attack; with a foe within 2, the close attack. With MP left and nothing done, it
    /// walks round the nearest foe. The game counts a cast that went through as "nothing done" (its cast returns 0) and a
    /// cast the rules refuse as "done"; the port keeps both. The turn stops when AP and MP are gone.
    pub(super) fn ia17_turn(&mut self, grid: &Grid, table: &SpellTable, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        let lists = self.ia17_lists(table, id);
        let points = |fight: &Fight| fight.fighters.iter().find(|f| f.id == id && f.life > 0).map(|f| (f.ap, f.mp));
        for _ in 0..IA_17_STEPS {
            let Some((ap, mp)) = points(self) else { return };
            let foe = self.nearest_foe(grid, id);
            let mut target = self.foe_within(grid, id, 0, 2);
            let mut action = false;
            if ap > 0 {
                action = self.ia17_summon(grid, table, id, &lists.summons, n, out);
            }
            if !action && points(self).is_some_and(|p| p.0 > 0) {
                action = self.ia17_summon(grid, table, id, &lists.summons, n, out);
            }
            if !action && mp > 0 && target.is_none() {
                if let Some(foe) = foe {
                    if self.move_autour(grid, id, foe, n, out) {
                        action = true;
                        target = self.foe_within(grid, id, 0, 2);
                    }
                }
            }
            if !action && points(self).is_some_and(|p| p.0 > 0) && target.is_none() {
                action = self.ia17_bond(grid, table, id, foe, lists.bond, n, out);
            }
            let ap = points(self).map_or(0, |p| p.0);
            if !action && ap > 0 && target.is_none() {
                action = self.ia17_attack(grid, table, id, &lists.far, n, out);
            } else if ap > 0 && target.is_some() && !action {
                action = self.ia17_attack(grid, table, id, &lists.close, n, out);
            }
            if !action && points(self).is_some_and(|p| p.1 > 0) {
                if let Some(foe) = foe {
                    self.move_autour(grid, id, foe, n, out);
                }
            }
            if points(self) == Some((0, 0)) {
                return;
            }
        }
    }

    /// The summon of the IA 17 monster (spec 44 §93): with room for a summon and a foe alive, the first spell of `summons`
    /// the rules accept on its own cell is cast there. The game looks for a cell nearer the foe by a walk that
    /// accepts only edge cells, which its own neighbour lookup never returns, so it never finds one; the port keeps that
    /// and looks at the own cell only. True when it cast.
    fn ia17_summon(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        summons: &[(u32, u8)],
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let alive = self
            .fighters
            .iter()
            .filter(|f| {
                f.summoner == Some(id) && f.life > 0 && f.states.get(&super::super::ROOTED_STATE) != Some(&9999)
            })
            .count() as i64;
        if alive >= self.summon_limit(id) || self.nearest_foe(grid, id).is_none() {
            return false;
        }
        let cell = self.cell_of(id);
        for &(spell, level) in summons {
            let Some(l) = table.level(spell, level) else { continue };
            if self.may_cast_at(grid, id, spell, l, cell) {
                self.launch_at(grid, table, id, spell, level, l, cell, n, out);
                return true;
            }
        }
        false
    }

    /// The leap of the IA 17 monster (spec 44 §93): the teleport or pull spell `bond` at `foe`: at its cell for the pull,
    /// else at the first free walkable cell next to it in the order `f`, `d`, `b`, `h` (none: cell 0). True when the
    /// game would count the step as done: when the rules refuse the cast. A cast that goes through is not counted.
    #[allow(clippy::too_many_arguments)]
    fn ia17_bond(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        foe: Option<i64>,
        bond: Option<((u32, u8), bool)>,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let (Some(foe), Some((spell, pull))) = (foe, bond) else { return false };
        let foe_cell = self.cell_of(foe);
        let cell = if pull {
            foe_cell
        } else {
            [5u8, 3, 1, 7]
                .into_iter()
                .map(|d| grid.neighbor(foe_cell, d, false))
                .find(|&c| {
                    c >= 0
                        && grid.walkable(c, true)
                        && !self.fighters.iter().any(|f| f.life > 0 && f.cell == c && f.carried_by.is_none())
                })
                .unwrap_or(0)
        };
        self.ia17_cast(grid, table, id, spell, cell, n, out)
    }

    /// The attack of the IA 17 monster with the spells of `list` (spec 44 §93): the zone that holds the most foes, as
    /// the Kraken's tentacle finds it, with the first spell to hold the most; with no such zone, the best spell on
    /// the first foe, lowest life first, that has one. True when the game would count the step as done (the rules refuse).
    fn ia17_attack(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        list: &[(u32, u8)],
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let mut fallback = None;
        for foe in self.foes_low_life_first(id) {
            if let Some(spell) = self.best_spell_for_target(grid, table, id, self.cell_of(foe), list) {
                fallback = Some((spell, foe));
                break;
            }
        }
        let mut zone: Option<((u32, u8), i32)> = None;
        let mut most = 0;
        for &(spell, level) in list {
            let Some(l) = table.level(spell, level) else { continue };
            let best = self.best_target_zone(grid, id, spell, l);
            if best <= 0 {
                continue;
            }
            if best / 1000 > most {
                most = best / 1000;
                zone = Some(((spell, level), best % 1000));
            }
        }
        match zone {
            Some((spell, cell)) if CAST_CELLS.contains(&cell) => self.ia17_cast(grid, table, id, spell, cell, n, out),
            _ => match fallback {
                Some((spell, foe)) => {
                    let cell = self.cell_of(foe);
                    self.ia17_cast(grid, table, id, spell, cell, n, out)
                }
                None => false,
            },
        }
    }

    /// Casts `spell` of monster `id` at `cell` when the rules accept it; true when they refuse (the game's cast then
    /// returns a code that counts as done, spec 44 §93), false after a cast.
    #[allow(clippy::too_many_arguments)]
    fn ia17_cast(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        (spell, level): (u32, u8),
        cell: i32,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let Some(l) = table.level(spell, level) else { return true };
        if cell <= 0 || !self.may_cast_at(grid, id, spell, l, cell) {
            return true;
        }
        self.launch_at(grid, table, id, spell, level, l, cell, n, out);
        false
    }
}
