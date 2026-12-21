//! Fight on the client (C19): what the server says about the fight (placement, turns, fighters' life, AP, MP and cells)
//! and what the player may ask (pick a starting cell, be ready, walk with the MP, cast a spell, pass the turn). The
//! client checks a request before sending it, the server decides. Specification: `ESPECIFICACOES/15-luta.md`.

use crate::grid::Grid;
use crate::pathfinding::{compress, find_path, PathOptions};
use crate::sight::{line_of_sight, middle_cells};
use retro_data::typed_lang::SpellLevel;
use retro_protocol::fight::{FightAction, FightJoin, FighterTurnState};
use retro_protocol::ids::CellId;
use retro_protocol::{ClientMessage as C, ServerMessage as S};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FightPhase {
    /// Picking starting cells; the fight starts when everybody is ready (or the time runs out).
    Placement,
    /// Turns.
    Running,
    /// The server sent the end (`GE`).
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fighter {
    pub id: i64,
    /// 0 or 1, from the placement cell the fighter first stood on; `None` while unknown.
    pub team: Option<u8>,
    pub cell: i32,
    pub life: i64,
    pub max_life: i64,
    pub ap: i64,
    pub mp: i64,
    pub dead: bool,
    pub ready: bool,
    /// A creature summoned in the fight (the map actor of kind -1): it shows on the timeline but does not play a turn
    /// of its own the way the fighters of the placement do.
    pub summoned: bool,
}

/// The place of the turns left in the fields of a lasting effect (`GIE`, after the effect and the fighter).
pub const EFFECT_TURNS: usize = 4;
/// The pick of the weapon strike in `selected_spell` (no spell has this number).
pub const WEAPON: u32 = u32::MAX;

/// Why the client does not send a request (the texts for the player are in [`crate::texts`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FightRefusal {
    NotPlacement,
    NotAPlacementCell,
    CellTaken,
    NotMyTurn,
    NoPath,
    NotEnoughAp,
    OutOfRange,
    NotInLine,
    NoLineOfSight,
    CellNotFree,
    UnknownSpell,
    TooManyCasts,
    TooManyOnTarget,
    Cooldown,
}

#[derive(Debug, Clone)]
pub struct FightState {
    pub phase: FightPhase,
    pub join: FightJoin,
    /// Placement cells of each team.
    pub places: [Vec<i32>; 2],
    pub my_team: u8,
    /// My fighter (the character id).
    pub me: i64,
    pub fighters: BTreeMap<i64, Fighter>,
    pub order: Vec<i64>,
    pub current: Option<i64>,
    /// Instant (ms of the game clock) at which the current turn ends.
    pub turn_ends_ms: Option<u64>,
    /// Spell chosen in the bar, waiting for a target cell.
    /// The spell picked for the next cell click; [`WEAPON`] for the weapon strike.
    pub selected_spell: Option<u32>,
    /// Spells cast, as the server announced them (caster, spell, cell), last ones at the end.
    pub casts: Vec<(i64, u32, i32)>,
    pub duration_ms: Option<i64>,
    /// The end as the server gave it (`GE`): my experience and kamas, and each fighter's line. None until the end, or
    /// when the text does not read.
    pub end: Option<retro_protocol::fight::FightEnd>,
    /// Lasting effects on the fighters, as the server announced them: fighter, effect, the other fields.
    pub effects_on: Vec<(i64, u32, Vec<String>)>,
    /// Challenges of the fight: number and, once decided, whether it was met.
    pub challenges: Vec<(u32, Option<bool>)>,
    /// How many of my turns have started (the clock of the spell waits).
    pub my_turns: u32,
    /// My casts confirmed in my current turn: spell and target cell.
    pub turn_casts: Vec<(u32, i32)>,
    /// The turn (of [`Self::my_turns`]) in which I last cast each spell.
    pub last_cast_turn: std::collections::BTreeMap<u32, u32>,
}

impl FightState {
    pub fn new(join: FightJoin, me: i64) -> Self {
        FightState {
            phase: FightPhase::Placement,
            join,
            places: [Vec::new(), Vec::new()],
            my_team: 0,
            me,
            fighters: BTreeMap::new(),
            order: Vec::new(),
            current: None,
            turn_ends_ms: None,
            selected_spell: None,
            casts: Vec::new(),
            duration_ms: None,
            end: None,
            effects_on: Vec::new(),
            challenges: Vec::new(),
            my_turns: 0,
            turn_casts: Vec::new(),
            last_cast_turn: std::collections::BTreeMap::new(),
        }
    }

    pub fn my_fighter(&self) -> Option<&Fighter> {
        self.fighters.get(&self.me)
    }

    pub fn my_turn(&self) -> bool {
        self.phase == FightPhase::Running && self.current == Some(self.me)
    }

    fn team_of_cell(&self, c: i32) -> Option<u8> {
        (0..2u8).find(|t| self.places[usize::from(*t)].contains(&c))
    }

    /// A fighter appears (from `GM` while in the fight) or moves.
    pub fn put(&mut self, id: i64, cell: i32) {
        let team = self.team_of_cell(cell);
        let f = self.fighters.entry(id).or_insert(Fighter {
            id,
            team,
            cell,
            life: 0,
            max_life: 0,
            ap: 0,
            mp: 0,
            dead: false,
            ready: false,
            summoned: false,
        });
        f.cell = cell;
        // a fighter that stands on a cell of a placement list takes the team of that list while the placement lasts: the
        // one who made the fight starts on the cell of its group, a cell of the other side's list, and then places itself
        // on one of its own; once the fight runs the cells say nothing more and the team stays
        if f.team.is_none() || (self.phase == FightPhase::Placement && team.is_some()) {
            f.team = team.or(f.team);
        }
    }

    /// The side a fighter's line names (the `GM` of the fight): it settles the team whatever the placement cells said, and
    /// for my own fighter it is my team (a character that comes back into a fight in progress never gets the cells).
    pub fn set_team(&mut self, id: i64, team: u8) {
        if let Some(f) = self.fighters.get_mut(&id) {
            f.team = Some(team);
        }
        if id == self.me {
            self.my_team = team;
        }
    }

    /// Marks a fighter as a summoned creature (it came in as the actor of kind -1).
    pub fn mark_summoned(&mut self, id: i64) {
        if let Some(f) = self.fighters.get_mut(&id) {
            f.summoned = true;
        }
    }

    /// The effects now on a fighter, with the turns each one has left (None for the ones that do not run out).
    pub fn effects_of(&self, id: i64) -> Vec<(u32, Option<i64>)> {
        self.effects_on
            .iter()
            .filter(|(who, ..)| *who == id)
            .map(|(_, effect, fields)| {
                (*effect, fields.get(EFFECT_TURNS).and_then(|t| t.parse::<i64>().ok()).filter(|t| *t >= 0))
            })
            .collect()
    }

    /// Ends one turn of a fighter: each lasting effect on it loses a turn and the ones with none left are gone (a
    /// negative number of turns never runs out).
    fn age_effects(&mut self, id: i64) {
        self.effects_on.retain_mut(|(who, _, fields)| {
            if *who != id {
                return true;
            }
            let Some(turns) = fields.get(EFFECT_TURNS).and_then(|t| t.parse::<i64>().ok()) else { return true };
            if turns < 0 {
                return true;
            }
            fields[EFFECT_TURNS] = (turns - 1).to_string();
            turns > 1
        });
    }

    /// Cells taken by living fighters, except `except`.
    pub fn occupied(&self, except: i64) -> HashSet<i32> {
        self.fighters.values().filter(|f| !f.dead && f.id != except).map(|f| f.cell).collect()
    }

    /// One server message; returns whether it was a fight message.
    pub fn apply(&mut self, m: &S, now_ms: u64) -> bool {
        match m {
            S::FightPlaces(p) => {
                self.places = [
                    p.teams[0].iter().map(|c| i32::from(c.0)).collect(),
                    p.teams[1].iter().map(|c| i32::from(c.0)).collect(),
                ];
                self.my_team = p.my_team;
                let cells: Vec<(i64, i32)> = self.fighters.values().map(|f| (f.id, f.cell)).collect();
                for (id, c) in cells {
                    self.put(id, c);
                }
            }
            S::FightCells(v) => {
                for (id, c) in v {
                    self.put(*id, i32::from(c.0));
                }
            }
            S::FighterReady { ready, id } => {
                if let Some(f) = self.fighters.get_mut(id) {
                    f.ready = *ready;
                }
            }
            S::FightStarted => self.phase = FightPhase::Running,
            S::TurnOrder(v) => self.order = v.clone(),
            S::FighterEffect { effect, fighter, fields } => {
                self.effects_on.push((*fighter, *effect, fields.clone()));
            }
            S::ChallengeShown { challenge, .. } => {
                if !self.challenges.iter().any(|(c, _)| c == challenge) {
                    self.challenges.push((*challenge, None));
                }
            }
            S::ChallengeResult { challenge, met } => match self.challenges.iter_mut().find(|(c, _)| c == challenge) {
                Some(c) => c.1 = Some(*met),
                None => self.challenges.push((*challenge, Some(*met))),
            },
            S::TurnStarted { id, time_ms } => {
                if *id == self.me {
                    self.my_turns += 1;
                    self.turn_casts.clear();
                }
                self.current = Some(*id);
                self.turn_ends_ms = Some(now_ms + (*time_ms).max(0) as u64);
                self.phase = FightPhase::Running;
            }
            S::TurnFinished(id) => {
                self.age_effects(*id);
                if self.current == Some(*id) {
                    self.current = None;
                    self.turn_ends_ms = None;
                }
                if *id == self.me {
                    self.selected_spell = None;
                }
            }
            S::FighterStates(v) => {
                for s in v {
                    match s {
                        FighterTurnState::Dead(id) => {
                            if let Some(f) = self.fighters.get_mut(id) {
                                f.dead = true;
                            }
                            self.effects_on.retain(|(who, ..)| who != id);
                        }
                        FighterTurnState::Alive { id, life, ap, mp, cell, max_life } => {
                            if let Some(c) = cell {
                                self.put(*id, i32::from(c.0));
                            }
                            if let Some(f) = self.fighters.get_mut(id) {
                                (f.life, f.ap, f.mp, f.max_life, f.dead) = (*life, *ap, *mp, *max_life, false);
                            }
                        }
                    }
                }
            }
            S::Movement { actor, path, .. } if self.phase != FightPhase::Ended => {
                if let Some(c) = path.destination() {
                    self.put(*actor, i32::from(c.0));
                }
            }
            S::GameAction { kind, fields, .. } => match FightAction::read(*kind, fields) {
                Some(FightAction::SpellCast { caster, spell, cell, .. }) => {
                    self.casts.push((caster, spell, i32::from(cell.0)));
                    if caster == self.me {
                        self.turn_casts.push((spell, i32::from(cell.0)));
                        self.last_cast_turn.insert(spell, self.my_turns);
                    }
                }
                // a failed cast applies nothing and is not a cast of the spell (spec 43)
                Some(FightAction::SpellFailed { .. }) => {}
                Some(FightAction::Life { target, delta, .. }) => {
                    if let Some(f) = self.fighters.get_mut(&target) {
                        f.life = (f.life + delta).max(0);
                        if f.life == 0 && f.max_life > 0 {
                            f.dead = true;
                            self.effects_on.retain(|(who, ..)| *who != target);
                        }
                    }
                }
                Some(FightAction::Points { kind, target, delta, .. }) => {
                    if let Some(f) = self.fighters.get_mut(&target) {
                        if matches!(kind, 127 | 128) {
                            f.mp = (f.mp + delta).max(0);
                        } else {
                            f.ap = (f.ap + delta).max(0);
                        }
                    }
                }
                Some(FightAction::Displace { target, cell, .. }) => {
                    self.put(target, i32::from(cell.0));
                }
                // a buff stays on the fighter for its turns, the same as the lasting effects of `GIE`
                Some(FightAction::Buff { effect, target, value, turns, .. }) => {
                    if let Ok(effect) = u32::try_from(effect) {
                        let mut fields = vec![value.to_string(), "0".into(), "0".into(), "0".into()];
                        fields.push(turns.to_string());
                        self.effects_on.push((target, effect, fields));
                    }
                }
                // the unbewitch takes off every lasting effect of the target
                Some(FightAction::Unbewitch { target, .. }) => self.effects_on.retain(|(who, ..)| *who != target),
                // states, armour and the like do not change what this state keeps (life, AP, MP, cell); the sheet comes with `GTM`
                Some(
                    FightAction::Dodged { .. }
                    | FightAction::State { .. }
                    | FightAction::Invisibility { .. }
                    | FightAction::Morph { .. }
                    | FightAction::Armour { .. }
                    | FightAction::WeaponStrike { .. }
                    | FightAction::WeaponCritical { .. }
                    | FightAction::WeaponFumble { .. },
                ) => {}
                Some(FightAction::Heal { target, amount, .. }) => {
                    if let Some(f) = self.fighters.get_mut(&target) {
                        f.life = (f.life + amount).min(f.max_life);
                    }
                }
                Some(FightAction::Ap { target, delta }) => {
                    if let Some(f) = self.fighters.get_mut(&target) {
                        f.ap = (f.ap + delta).max(0);
                    }
                }
                Some(FightAction::Mp { target, delta }) => {
                    if let Some(f) = self.fighters.get_mut(&target) {
                        f.mp = (f.mp + delta).max(0);
                    }
                }
                None => return false,
            },
            S::FightEnded { duration_ms, .. } => {
                self.phase = FightPhase::Ended;
                self.duration_ms = *duration_ms;
                self.end = match m {
                    S::FightEnded { raw, .. } => retro_protocol::fight::read_fight_end(raw).ok(),
                    _ => None,
                };
                self.current = None;
            }
            _ => return false,
        }
        true
    }

    /// Placement: asks to stand on one of my team's cells.
    pub fn place(&self, cell: i32) -> Result<C, FightRefusal> {
        if self.phase != FightPhase::Placement {
            return Err(FightRefusal::NotPlacement);
        }
        if !self.places[usize::from(self.my_team.min(1))].contains(&cell) {
            return Err(FightRefusal::NotAPlacementCell);
        }
        if self.occupied(self.me).contains(&cell) {
            return Err(FightRefusal::CellTaken);
        }
        Ok(C::Place(CellId(u16::try_from(cell).map_err(|_| FightRefusal::NotAPlacementCell)?)))
    }

    pub fn ready(&self, ready: bool) -> Result<C, FightRefusal> {
        if self.phase != FightPhase::Placement {
            return Err(FightRefusal::NotPlacement);
        }
        Ok(C::Ready(ready))
    }

    /// Cells I can walk to now: path in the four fight directions, around the other fighters, up to my MP.
    pub fn reachable(&self, grid: &Grid) -> Vec<i32> {
        let Some(me) = self.my_fighter().filter(|_| self.my_turn()) else { return Vec::new() };
        let options = PathOptions { in_fight: true, occupied: self.occupied(self.me), max_steps: Some(me.mp as usize) };
        (0..grid.count() as i32)
            .filter(|&c| c != me.cell && grid.walkable(c, true))
            .filter(|&c| find_path(grid, me.cell, c, &options).is_some_and(|p| p.len() as i64 <= me.mp))
            .collect()
    }

    /// Asks to walk to the cell in my turn.
    pub fn move_to(&self, grid: &Grid, cell: i32) -> Result<C, FightRefusal> {
        if !self.my_turn() {
            return Err(FightRefusal::NotMyTurn);
        }
        let me = self.my_fighter().ok_or(FightRefusal::NotMyTurn)?;
        let options = PathOptions { in_fight: true, occupied: self.occupied(self.me), max_steps: Some(me.mp as usize) };
        let cells = find_path(grid, me.cell, cell, &options).filter(|p| !p.is_empty()).ok_or(FightRefusal::NoPath)?;
        if cells.len() as i64 > me.mp {
            return Err(FightRefusal::NoPath);
        }
        compress(grid, me.cell, &cells, true).map(C::RequestMove).ok_or(FightRefusal::NoPath)
    }

    /// Whether the spell level can be cast from my cell on `cell`: AP, range, line, line of sight (the map and the
    /// other fighters in between block it) and free cell. Range boosts are not counted (see the specification).
    pub fn check_cast(&self, grid: &Grid, level: &SpellLevel, cell: i32) -> Result<(), FightRefusal> {
        if !self.my_turn() {
            return Err(FightRefusal::NotMyTurn);
        }
        let me = self.my_fighter().ok_or(FightRefusal::NotMyTurn)?;
        if me.ap < level.ap_cost {
            return Err(FightRefusal::NotEnoughAp);
        }
        let d = i64::from(grid.distance(me.cell, cell));
        if d < level.range_min || d > level.range_max {
            return Err(FightRefusal::OutOfRange);
        }
        if level.line_only && grid.x(me.cell) != grid.x(cell) && grid.y(me.cell) != grid.y(cell) {
            return Err(FightRefusal::NotInLine);
        }
        let others = self.occupied(self.me);
        if level.free_cell && others.contains(&cell) {
            return Err(FightRefusal::CellNotFree);
        }
        if level.line_of_sight
            && cell != me.cell
            && (!line_of_sight(grid, me.cell, cell)
                || middle_cells(grid, me.cell, cell).iter().any(|c| others.contains(c)))
        {
            return Err(FightRefusal::NoLineOfSight);
        }
        Ok(())
    }

    /// The limits of a spell in my turn: casts per turn, casts on the same target in the turn, and the turns to
    /// wait between casts.
    pub fn check_limits(&self, spell: u32, level: &SpellLevel, cell: i32) -> Result<(), FightRefusal> {
        let this_turn = self.turn_casts.iter().filter(|(s, _)| *s == spell);
        if level.casts_per_turn > 0 && this_turn.clone().count() as i64 >= level.casts_per_turn {
            return Err(FightRefusal::TooManyCasts);
        }
        if level.casts_per_target > 0 && this_turn.filter(|(_, c)| *c == cell).count() as i64 >= level.casts_per_target
        {
            return Err(FightRefusal::TooManyOnTarget);
        }
        if let Some(last) = self.last_cast_turn.get(&spell) {
            if level.cooldown > 0 && i64::from(self.my_turns - last) < level.cooldown {
                return Err(FightRefusal::Cooldown);
            }
        }
        Ok(())
    }

    /// Asks to cast the spell (with its current level) on the cell.
    /// The weapon strike on a cell (`GA303`): in my turn; the server checks the reach of the weapon.
    pub fn strike(&self, cell: i32) -> Result<C, FightRefusal> {
        if !self.my_turn() {
            return Err(FightRefusal::NotMyTurn);
        }
        Ok(C::UseWeapon(CellId(u16::try_from(cell).map_err(|_| FightRefusal::OutOfRange)?)))
    }

    pub fn cast(&self, grid: &Grid, spell: u32, level: &SpellLevel, cell: i32) -> Result<C, FightRefusal> {
        self.check_cast(grid, level, cell)?;
        self.check_limits(spell, level, cell)?;
        Ok(C::CastSpell { spell, cell: CellId(u16::try_from(cell).map_err(|_| FightRefusal::OutOfRange)?) })
    }

    /// Cells where the level can be cast now (show the range).
    pub fn castable(&self, grid: &Grid, level: &SpellLevel) -> Vec<i32> {
        (0..grid.count() as i32).filter(|&c| self.check_cast(grid, level, c).is_ok()).collect()
    }

    pub fn pass(&self) -> Result<C, FightRefusal> {
        if self.my_turn() {
            Ok(C::PassTurn)
        } else {
            Err(FightRefusal::NotMyTurn)
        }
    }
}
