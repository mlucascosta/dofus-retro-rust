//! Spell tables: the tables the game server reads from outside the repository (`--spells DIR`). The generator of the
//! dump (written outside the repository) writes them in that folder:
//!
//! - `feiticos.txt`, one line per spell and level: `spell:level:AP:min-range:max-range:LOS(1/0):effects`, where
//!   `effects` is `effect,min,max|...` (or `-`), or `effect,min,max,turns,chance,dice|...` from the data tool of 25/11
//!   (the game reads an effect as id;value;value2;value3;turns;chance;dice). The damage effects are
//!   [`DAMAGE_EFFECTS`]: neutral and the four elements, direct damage.
//! - `feiticos-classe.txt`, the starting spells of each class: `breed:spell:level:place`, the place on the bar (1 to 30,
//!   the first ones in the class file are the first places). A character knows them when it enters the game. A line with
//!   a fifth field, `breed:spell:level:126:from`, is a spell learned at the character level `from` (place 126: no
//!   shortcut, as the game sends it).
//!
//! Lines starting with `#` and empty lines are skipped; any other line that does not read is refused with its number.
//! The value of an effect is drawn with a seed that the caller gives (deterministic, so the tests and the fight agree):
//! by its dice as the game rolls them when the line has them; an effect without dice has its first value, as the
//! game's effects that do not roll.

use retro_game::sight::{self, ZoneShape};
use std::collections::HashMap;
use std::path::Path;

/// Direct damage effects: neutral (100) and water, earth, air, fire (96 to 99).
pub const DAMAGE_EFFECTS: [u32; 5] = [96, 97, 98, 99, 100];
/// Life steal effects, in the order of [`DAMAGE_EFFECTS`] (91 water, 92 earth, 93 air, 94 fire, 95 neutral): the target
/// loses the damage and the caster heals half of it.
pub const STEAL_EFFECTS: [u32; 5] = [91, 92, 93, 94, 95];
/// Heal effect: gives life to an ally of the caster (or to the caster) in range.
pub const HEAL_EFFECT: u32 = 108;

/// The spell 67: its sight is the one from the caster's neighbour cell in the direction of the target (spec 44 §62).
pub const SPELL_OF_THE_NEIGHBOUR_SIGHT: u32 = 67;
/// AP removal from an enemy (101), AP steal (84) and MP steal (77): the points the dodges do not keep (see fight/).
pub const AP_REMOVAL: u32 = 101;
pub const AP_STEAL: u32 = 84;
pub const MP_STEAL: u32 = 77;
/// MP removal (127): the target loses MP as a buff of the spell's turns.
pub const MP_REMOVAL: u32 = 127;
/// MP gain (128): the target gets MP as a buff of the spell's turns.
pub const MP_GAIN: u32 = 128;
/// Unbewitch (132): takes off the target's effects that can be taken off.
pub const UNBEWITCH: u32 = 132;
/// Teleport of the caster to the spell's cell (4), push of the target away from the caster (5, the distance is the first
/// value of the effect) and pull of the target towards the caster (6, the same distance; sent as 5 by the game).
pub const TELEPORT_EFFECT: u32 = 4;
/// Summon effect: a monster of the caster's side on an empty cell (181, spec 43 group 4h); the cell is its target.
pub const SUMMON_EFFECT: u32 = 181;
pub const PUSH_EFFECT: u32 = 5;
pub const PULL_EFFECT: u32 = 6;

/// One effect of a spell level: its id, the two values of its range (the game's first two values), how
/// many turns it lasts (0: at once), its chance in percent (0: always) and its dice, when the table has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effect {
    pub id: u32,
    pub min: i64,
    pub max: i64,
    /// The values of the first argument when the line gives a `:` list (effect 181: the monster ids); empty otherwise.
    /// `min` is then the first of them.
    pub min_list: Vec<i64>,
    /// The values of the second argument when the line gives a `:` list (effect 181: the grades); empty otherwise.
    /// `max` is then the first of them.
    pub max_list: Vec<i64>,
    /// The third value of the game's arguments (`args[2]`, read by the packets of the effects 79, 788 and 950); 0
    /// when the line does not give it.
    pub third: i64,
    pub turns: i32,
    pub chance: i32,
    pub dice: Option<Dice>,
}

impl Effect {
    /// An effect that acts at once, always, drawn between `min` and `max`.
    pub fn new(id: u32, min: i64, max: i64) -> Effect {
        Effect { id, min, max, min_list: Vec::new(), max_list: Vec::new(), third: 0, turns: 0, chance: 0, dice: None }
    }
}

/// Dice of an effect, `<count>d<faces>+<add>` as the game writes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dice {
    pub count: i64,
    pub faces: i64,
    pub add: i64,
}

impl Dice {
    /// Reads `1d6+4`; `None` for anything else.
    pub fn parse(text: &str) -> Option<Dice> {
        let (count, rest) = text.split_once('d')?;
        let (faces, add) = rest.split_once('+')?;
        Some(Dice { count: count.parse().ok()?, faces: faces.parse().ok()?, add: add.parse().ok()? })
    }

    /// True for `0d0+0`, the game's "no dice".
    pub fn is_none(&self) -> bool {
        self.count == 0 && self.faces == 0 && self.add == 0
    }

    /// Lowest and highest value (/).
    pub fn range(&self) -> (i64, i64) {
        if self.faces == 0 && self.add == 0 {
            return (0, self.count);
        }
        (self.count + self.add, self.count * self.faces + self.add)
    }
}

/// One level of a spell: its AP cost, its range, whether it needs a line of sight, and its effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellLevel {
    pub ap: i64,
    pub min_range: i32,
    pub max_range: i32,
    pub line_of_sight: bool,
    pub effects: Vec<Effect>,
    /// The area of the effects, two characters per effect (shape letter and size, as `retro_game::sight::read_zone`);
    /// empty when `feiticos-alvos.txt` does not give it.
    pub area: String,
    /// The target number of each effect (the bits of the game's); empty when not given.
    pub targets: Vec<u32>,
    /// `line` of `feiticos-alvos.txt`: the spell only casts in one of the four diagonal directions.
    pub line_only: bool,
    /// `empty` of `feiticos-alvos.txt`: the spell needs an empty cell (kept, not checked when casting).
    pub needs_empty: bool,
    /// Most casts of the spell per turn of the caster; 0 means no limit.
    pub per_turn: u32,
    /// Most casts on the same target per turn of the caster; 0 means no limit.
    pub per_target: u32,
    /// Turns before the spell can be cast again after a cast; 0 means no wait.
    pub cooldown: u32,
    /// `modifiable_range` of `feiticos-alvos.txt`: the caster's range (effect 117) adds to the maximum range.
    pub modifiable_range: bool,
    /// The fields of `feiticos-criticos.txt` (critical and failure rates, sprite, critical effects); the defaults when the
    /// file does not give the level.
    pub outcome: Outcome,
    /// `needed states` of `feiticos-alvos.txt`: the states the caster must have to cast the level (spec 47 §8); empty
    /// when not given.
    pub needed_states: Vec<i64>,
    /// `forbidden states` of `feiticos-alvos.txt`: the states the caster must not have (spec 47 §8); empty when not given.
    pub forbidden_states: Vec<i64>,
}

/// How a cast of a level can turn out, from `feiticos-criticos.txt` (spec 43, critical and failure). The rates are
/// the game's and `failure` chances: a draw from 1 to the rate that equals it. A failure sends
/// `GA;302` and applies nothing; a critical applies the critical effects, with their own target masks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Critical rate, before the caster's critical bonus (effect 115) and agility (characters only); 0: no critical.
    pub critical_rate: u32,
    /// Failure rate; 0: the cast never fails.
    pub failure_rate: u32,
    /// Whether a failure ends the caster's turn.
    pub failure_ends_turn: bool,
    /// The sprite of the cast (the `GA;300` animation field).
    pub sprite: i32,
    /// The text of the cast's infos (the `GA;300` last field); empty when none.
    pub sprite_infos: String,
    /// The target number of each critical effect (`-` in the file: none).
    pub critical_targets: Vec<u32>,
    /// The critical effects, applied instead of the normal ones on a critical.
    pub critical_effects: Vec<Effect>,
}

impl SpellLevel {
    /// The level a critical cast applies: the critical effects with their targets, and their part of the area (the
    /// area of critical effect `num` is at `(normal effects + num) × 2`). The rest of the level is kept.
    pub fn critical_level(&self) -> SpellLevel {
        let normal = self.effects.len() * 2;
        let mut area: String = self.area.chars().skip(normal).collect();
        // a level with an area too short for its critical effects: keep a non-empty, too-short area so that the
        // critical effects count as having no zone (an empty area means "no area given", the target cell only)
        if area.is_empty() && !self.area.is_empty() {
            area.push('-');
        }
        SpellLevel {
            effects: self.outcome.critical_effects.clone(),
            targets: self.outcome.critical_targets.clone(),
            area,
            ..self.clone()
        }
    }

    /// The zone of effect `num`: shape and size. Without the area of the level, one cell (the target only).
    pub fn zone(&self, num: usize) -> (ZoneShape, u32) {
        sight::read_zone(&self.area, num * 2).unwrap_or((ZoneShape::TargetOnly('P'), 0))
    }

    /// Whether effect `num` has its two characters in the area. A level without an area (synthetic tables) counts as
    /// having them all: its effects hit the target cell only.
    pub fn has_zone(&self, num: usize) -> bool {
        self.area.is_empty() || self.area.chars().count() >= num * 2 + 2
    }

    /// The target number of effect `num`; 0 when not given (every fighter of the area).
    pub fn target(&self, num: usize) -> u32 {
        self.targets.get(num).copied().unwrap_or(0)
    }

    /// The first direct damage effect of the level, if it has one.
    pub fn damage(&self) -> Option<Effect> {
        self.effects.iter().find(|e| DAMAGE_EFFECTS.contains(&e.id)).cloned()
    }
}

/// The spell levels, by spell and level.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpellTable {
    levels: HashMap<(u32, u8), SpellLevel>,
    /// The type of each spell, from `feiticos-tipos.txt` (optional); a spell without a line has no type.
    types: HashMap<u32, u8>,
    /// The character level each grade asks for, from `feiticos-nivel.txt` (optional); a grade without a line asks for none.
    required: HashMap<(u32, u8), u32>,
}

/// A starting spell of a class: the spell, its level when the character starts, and its place on the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Starting {
    pub spell: u32,
    pub level: u8,
    pub place: u8,
}

/// The starting spells by breed (the class number, 1 to 12).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClassSpells {
    by_breed: HashMap<u16, Vec<Starting>>,
    /// The spells learned on the way up, by breed: the character level that teaches each one, and the spell.
    later: HashMap<u16, Vec<(u32, Starting)>>,
}

/// The place on the bar of a spell without a shortcut.
pub const NO_PLACE: u8 = 126;

/// Both tables, as the server holds them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spells {
    pub table: SpellTable,
    pub classes: ClassSpells,
}

impl SpellTable {
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    pub fn len(&self) -> usize {
        self.levels.len()
    }

    pub fn level(&self, spell: u32, level: u8) -> Option<&SpellLevel> {
        self.levels.get(&(spell, level))
    }

    /// The type of a spell (0 attack, 1 buff of an ally, 2 buff of an enemy, 3 heal, 4 teleport, 5 trap), when
    /// `feiticos-tipos.txt` gives it.
    pub fn spell_type(&self, spell: u32) -> Option<u8> {
        self.types.get(&spell).copied()
    }

    /// Reads the text of `feiticos.txt`.
    pub fn parse(text: &str) -> Result<SpellTable, String> {
        let mut table = SpellTable::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |what: &str| format!("feiticos.txt line {}: {what}", number + 1);
            // The effects come last and may hold `:` lists (effect 181), so only the first six colons split the line.
            let f: Vec<&str> = line.splitn(7, ':').collect();
            if f.len() != 7 {
                return Err(at("expected 7 fields"));
            }
            let spell: u32 = f[0].parse().map_err(|_| at("spell is not a number"))?;
            let level: u8 = f[1].parse().map_err(|_| at("level is not a number"))?;
            if !(1..=6).contains(&level) {
                return Err(at("level is not 1 to 6"));
            }
            let ap: i64 = f[2].parse().map_err(|_| at("AP is not a number"))?;
            let min_range: i32 = f[3].parse().map_err(|_| at("minimum range is not a number"))?;
            let max_range: i32 = f[4].parse().map_err(|_| at("maximum range is not a number"))?;
            let line_of_sight = match f[5] {
                "1" => true,
                "0" => false,
                _ => return Err(at("line of sight is not 1 or 0")),
            };
            // the spell 67 has its own sight rule, the neighbour one (spec 44 §62 and the addendum of §64): its
            // flag of sight is off, so the common sight check does not run on it
            let line_of_sight = line_of_sight && spell != SPELL_OF_THE_NEIGHBOUR_SIGHT;
            let effects = parse_effects(f[6], at)?;
            let area = String::new();
            let targets = Vec::new();
            table.levels.insert(
                (spell, level),
                SpellLevel {
                    ap,
                    min_range,
                    max_range,
                    line_of_sight,
                    effects,
                    area,
                    targets,
                    line_only: false,
                    needs_empty: false,
                    per_turn: 0,
                    per_target: 0,
                    cooldown: 0,
                    modifiable_range: false,
                    outcome: Outcome::default(),
                    needed_states: Vec::new(),
                    forbidden_states: Vec::new(),
                },
            );
        }
        Ok(table)
    }

    /// Reads the text of `feiticos-criticos.txt` (optional), one line per level: `spell:level:critical_rate:failure_rate:
    /// failure_ends_turn:sprite:sprite_infos:critical_targets:critical_effects` (spec 43, critical and failure). Only the
    /// first eight colons split the line, so the critical effects may hold `:` lists. A level the table does not have,
    /// a flag that is not 1 or 0 or a bad effect are refused (targets beyond the last critical effect are dropped) with the line number.
    /// Call it before [`SpellTable::with_targets`], whose area counts the critical effects too.
    pub fn with_criticals(mut self, text: &str) -> Result<SpellTable, String> {
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |what: &str| format!("feiticos-criticos.txt line {}: {what}", number + 1);
            let f: Vec<&str> = line.splitn(9, ':').collect();
            if f.len() != 9 {
                return Err(at("expected 9 fields"));
            }
            let spell: u32 = f[0].parse().map_err(|_| at("spell is not a number"))?;
            let level: u8 = f[1].parse().map_err(|_| at("level is not a number"))?;
            let Some(entry) = self.levels.get_mut(&(spell, level)) else {
                return Err(at("no such level in feiticos.txt"));
            };
            let count =
                |value: &str, what: &str| value.parse::<u32>().map_err(|_| at(&format!("{what} is not a number")));
            let flag = match f[4] {
                "1" => true,
                "0" => false,
                _ => return Err(at("failure ends turn is not 1 or 0")),
            };
            let sprite_infos = if f[6] == "-" { String::new() } else { f[6].to_string() };
            let critical_targets: Vec<u32> = if f[7] == "-" {
                Vec::new()
            } else {
                f[7].split(',').map(|t| count(t, "critical target")).collect::<Result<_, _>>()?
            };
            let critical_effects = parse_effects(f[8], at)?;
            // The game reads a target per effect by position; targets beyond the last effect are never read.
            let mut critical_targets = critical_targets;
            critical_targets.truncate(critical_effects.len());
            entry.outcome = Outcome {
                critical_rate: count(f[2], "critical rate")?,
                failure_rate: count(f[3], "failure rate")?,
                failure_ends_turn: flag,
                sprite: f[5].parse().map_err(|_| at("sprite is not a number"))?,
                sprite_infos,
                critical_targets,
                critical_effects,
            };
        }
        Ok(self)
    }

    /// Reads the text of `feiticos-alvos.txt` (optional): `spell:level:area:targets` for a level of the table. `area` has
    /// two characters per effect (`-` for none); `targets` has one number per effect, separated by `,` (`-` for none; a
    /// missing number is 0). A level the table does not have
    /// are refused with the number of the line.
    pub fn with_targets(mut self, text: &str) -> Result<SpellTable, String> {
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |what: &str| format!("feiticos-alvos.txt line {}: {what}", number + 1);
            let f: Vec<&str> = line.split(':').collect();
            if ![4, 10, 12].contains(&f.len()) {
                return Err(at("expected 4, 10 or 12 fields"));
            }
            let [spell, level, area, targets] = [f[0], f[1], f[2], f[3]];
            let spell: u32 = spell.parse().map_err(|_| at("spell is not a number"))?;
            let level: u8 = level.parse().map_err(|_| at("level is not a number"))?;
            let Some(entry) = self.levels.get_mut(&(spell, level)) else {
                return Err(at("no such level in feiticos.txt"));
            };
            let effects = entry.effects.len();
            let area = if area == "-" { String::new() } else { area.to_string() };
            // Two characters per effect, critical ones included. The game reads them by position: unused characters are
            // never read, and effects past the end of a short area are skipped (`SpellLevel::has_zone`).
            let mut targets: Vec<u32> = if targets == "-" {
                Vec::new()
            } else {
                targets
                    .split(',')
                    .map(|t| t.parse().map_err(|_| at("target is not a number")))
                    .collect::<Result<_, _>>()?
            };
            // The game reads a target per effect by position; targets beyond the last effect are never read.
            targets.truncate(effects);
            let flag = |value: &str| match value {
                "1" => Ok(true),
                "0" => Ok(false),
                _ => Err(at("flag is not 1 or 0")),
            };
            let count =
                |value: &str, what: &str| value.parse::<u32>().map_err(|_| at(&format!("{what} is not a number")));
            let (line_only, needs_empty, per_turn, per_target, cooldown, modifiable_range) = if f.len() >= 10 {
                (
                    flag(f[4])?,
                    flag(f[5])?,
                    count(f[6], "per turn")?,
                    count(f[7], "per target")?,
                    count(f[8], "cooldown")?,
                    flag(f[9])?,
                )
            } else {
                (false, false, 0, 0, 0, false)
            };
            let states = |value: &str| -> Result<Vec<i64>, String> {
                if value == "-" {
                    return Ok(Vec::new());
                }
                value.split(',').map(|t| t.parse().map_err(|_| at("state is not a number"))).collect()
            };
            let (needed_states, forbidden_states) =
                if f.len() == 12 { (states(f[10])?, states(f[11])?) } else { (Vec::new(), Vec::new()) };
            entry.area = area;
            entry.targets = targets;
            entry.line_only = line_only;
            entry.needs_empty = needs_empty;
            entry.per_turn = per_turn;
            entry.per_target = per_target;
            entry.cooldown = cooldown;
            entry.modifiable_range = modifiable_range;
            entry.needed_states = needed_states;
            entry.forbidden_states = forbidden_states;
        }
        Ok(self)
    }

    /// The character level a spell grade asks for before the spell is raised to it (0 when `feiticos-nivel.txt` does not
    /// say).
    pub fn required_level(&self, spell: u32, grade: u8) -> u32 {
        self.required.get(&(spell, grade)).copied().unwrap_or(0)
    }

    /// Reads the text of `feiticos-nivel.txt` (optional): `spell:grade:level`, one line per grade. A grade given twice, a
    /// line without three fields or a number that does not read is refused with the number of the line.
    pub fn with_required_levels(mut self, text: &str) -> Result<SpellTable, String> {
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |what: &str| format!("feiticos-nivel.txt line {}: {what}", number + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 3 {
                return Err(at("expected 3 fields"));
            }
            let spell: u32 = f[0].parse().map_err(|_| at("spell is not a number"))?;
            let grade: u8 = f[1].parse().map_err(|_| at("grade is not a number from 0 to 255"))?;
            let level: u32 = f[2].parse().map_err(|_| at("level is not a number"))?;
            if self.required.insert((spell, grade), level).is_some() {
                return Err(at("grade given twice"));
            }
        }
        Ok(self)
    }

    /// Reads the text of `feiticos-tipos.txt` (optional): `spell:type`, one line per spell. The spell must have a level in
    /// `feiticos.txt`; a spell given twice, a line without two fields or a type above 255 is refused with the number of
    /// the line.
    pub fn with_types(mut self, text: &str) -> Result<SpellTable, String> {
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |what: &str| format!("feiticos-tipos.txt line {}: {what}", number + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 2 {
                return Err(at("expected 2 fields"));
            }
            let spell: u32 = f[0].parse().map_err(|_| at("spell is not a number"))?;
            let kind: u8 = f[1].parse().map_err(|_| at("type is not a number from 0 to 255"))?;
            // a type for a spell without levels is kept: it is never asked for
            if self.types.insert(spell, kind).is_some() {
                return Err(at("spell given twice"));
            }
        }
        Ok(self)
    }
}

impl ClassSpells {
    /// Reads the text of `feiticos-classe.txt`.
    pub fn parse(text: &str) -> Result<ClassSpells, String> {
        let mut classes = ClassSpells::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |what: &str| format!("feiticos-classe.txt line {}: {what}", number + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 4 && f.len() != 5 {
                return Err(at("expected 4 or 5 fields"));
            }
            let breed: u16 = f[0].parse().map_err(|_| at("breed is not a number"))?;
            let spell: u32 = f[1].parse().map_err(|_| at("spell is not a number"))?;
            let level: u8 = f[2].parse().map_err(|_| at("level is not a number"))?;
            let place: u8 = f[3].parse().map_err(|_| at("place is not a number"))?;
            let starting = Starting { spell, level, place };
            if let Some(from) = f.get(4) {
                let from: u32 = from.parse().map_err(|_| at("level is not a number"))?;
                if place != NO_PLACE {
                    return Err(at("a learned spell has no place"));
                }
                classes.later.entry(breed).or_default().push((from, starting));
                continue;
            }
            if !(1..=30).contains(&place) {
                return Err(at("place is not 1 to 30"));
            }
            classes.by_breed.entry(breed).or_default().push(starting);
        }
        Ok(classes)
    }

    /// The starting spells of a breed (empty for an unknown breed).
    pub fn of(&self, breed: u16) -> &[Starting] {
        self.by_breed.get(&breed).map_or(&[], Vec::as_slice)
    }

    /// The spells of a breed at a character level, at their first grade: the starting ones, then those learned up to
    /// that level, in the order of the file.
    pub fn at_level(&self, breed: u16, level: u32) -> Vec<Starting> {
        let later = self.later.get(&breed).into_iter().flatten().filter(|(from, _)| *from <= level).map(|(_, s)| *s);
        self.of(breed).iter().copied().chain(later).collect()
    }

    /// The spells that a breed learns when the level goes from `before` (not included) to `after` (included).
    pub fn learned_between(&self, breed: u16, before: u32, after: u32) -> Vec<u32> {
        let range = before + 1..=after;
        self.later
            .get(&breed)
            .into_iter()
            .flatten()
            .filter(|(from, _)| range.contains(from))
            .map(|(_, s)| s.spell)
            .collect()
    }
}

/// Reads the two tables from `dir` (`feiticos.txt` and `feiticos-classe.txt`). Without a folder, both are empty: the
/// fight then uses its own values (`--spells` is optional).
pub fn load(dir: Option<&Path>) -> Result<Spells, String> {
    let Some(dir) = dir else { return Ok(Spells::default()) };
    let read = |name: &str| {
        let path = dir.join(name);
        std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    let mut table = SpellTable::parse(&read("feiticos.txt")?)?;
    if dir.join("feiticos-criticos.txt").exists() {
        table = table.with_criticals(&read("feiticos-criticos.txt")?)?;
    }
    if dir.join("feiticos-alvos.txt").exists() {
        table = table.with_targets(&read("feiticos-alvos.txt")?)?;
    }
    if dir.join("feiticos-tipos.txt").exists() {
        table = table.with_types(&read("feiticos-tipos.txt")?)?;
    }
    if dir.join("feiticos-nivel.txt").exists() {
        table = table.with_required_levels(&read("feiticos-nivel.txt")?)?;
    }
    Ok(Spells { table, classes: ClassSpells::parse(&read("feiticos-classe.txt")?)? })
}

/// The effects of a level line (`-` for none): `effect,min,max`, `effect,min,max,turns,chance,dice` or
/// `effect,min,max,third,turns,chance,dice`, separated by `|`.
/// `at` gives the error text with the line number.
fn parse_effects(text: &str, at: impl Fn(&str) -> String) -> Result<Vec<Effect>, String> {
    let mut effects = Vec::new();
    if text == "-" {
        return Ok(effects);
    }
    for e in text.split('|') {
        let p: Vec<&str> = e.split(',').collect();
        let (id, min, max, more) = match p[..] {
            [id, min, max] => (id, min, max, None),
            [id, min, max, turns, chance, dice] => (id, min, max, Some((None, turns, chance, dice))),
            [id, min, max, third, turns, chance, dice] => (id, min, max, Some((Some(third), turns, chance, dice))),
            _ => {
                return Err(at(
                    "effect is not id,min,max, id,min,max,turns,chance,dice or id,min,max,third,turns,chance,dice",
                ))
            }
        };
        let (min_list, max_list) = (list(min, &at, "minimum")?, list(max, &at, "maximum")?);
        // A negative id is an effect the game does not apply: it keeps its place in the line (the areas and targets
        // of the later effects are counted by position) and does nothing, as id 0.
        let id: i64 = id.parse().map_err(|_| at("effect id is not a number"))?;
        let id = u32::try_from(id).unwrap_or(0);
        let mut effect = Effect::new(id, min_list[0], max_list[0]);
        if min_list.len() > 1 || max_list.len() > 1 {
            effect.min_list = min_list;
            effect.max_list = max_list;
        }
        if let Some((third, turns, chance, dice)) = more {
            if let Some(third) = third {
                effect.third = third.parse().map_err(|_| at("effect third value is not a number"))?;
            }
            effect.turns = turns.parse().map_err(|_| at("effect turns is not a number"))?;
            effect.chance = chance.parse().map_err(|_| at("effect chance is not a number"))?;
            let dice = Dice::parse(dice).ok_or_else(|| at("effect dice is not <n>d<faces>+<add>"))?;
            effect.dice = (!dice.is_none()).then_some(dice);
        }
        effects.push(effect);
    }
    Ok(effects)
}

/// The values of one argument of an effect: a number, or several separated by `:` (effect 181 gives the monster ids and
/// the grades that way). Never empty; a bad number is refused with `at`.
fn list(text: &str, at: impl Fn(&str) -> String, what: &str) -> Result<Vec<i64>, String> {
    text.split(':').map(|v| v.parse().map_err(|_| at(&format!("effect {what} is not a number")))).collect()
}

/// One of `options` drawn with `seed` (the same way as `draw`), None when there are none.
pub fn pick(options: &[i64], seed: u64) -> Option<i64> {
    if options.is_empty() {
        return None;
    }
    let index = between(0, options.len() as i64 - 1, seed);
    options.get(index as usize).copied()
}

/// The value of an effect with `seed` (deterministic: the same seed gives the same value). With dice, as the game
/// rolls them: `<n>d0+0` is one value from 0 to n, anything else is n dice of 1 to faces plus
/// the add. Without dice, the effect's first value (the game's `value`), not rolled.
pub fn draw(effect: Effect, seed: u64) -> i64 {
    if let Some(d) = effect.dice {
        if d.faces == 0 && d.add == 0 {
            return between(0, d.count, seed);
        }
        return (0..d.count).map(|i| between(1, d.faces, seed.wrapping_add(i as u64 + 1))).sum::<i64>() + d.add;
    }
    effect.min
}

/// Which effects of a cast apply, by their chance (the game's). One draw
/// `jet` from 0 to 99 serves the whole cast. An effect with a chance of 0 or 100 always applies and takes no band. The
/// others share the draw in bands, in the order of the effects: an effect applies when the draw is above the bands
/// before it and below its own band's end (the game's `jet <= curMin || jet >= chance + curMin` skips it). Every
/// effect with a chance moves the bands on, applied or not.
pub fn chance_bands(effects: &[Effect], jet: i64) -> Vec<bool> {
    let mut low = 0;
    effects
        .iter()
        .map(|e| {
            let chance = i64::from(e.chance);
            if chance == 0 || chance == 100 {
                return true;
            }
            let applies = !(jet <= low || jet >= low + chance);
            low += chance;
            applies
        })
        .collect()
}

/// A value from `low` to `high` taken from `seed`; `low` when `high` is not above it.
fn between(low: i64, high: i64, seed: u64) -> i64 {
    if high <= low {
        return low;
    }
    // splitmix64 finaliser: spreads the seed over the range
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let span = (high - low + 1) as u64;
    low + (z % span) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALVOS: &str = "# area and targets\n1:2:CcXb:1,32\n2:1:-:-\n";

    #[test]
    fn the_targets_file_gives_the_zone_and_the_target_number_of_each_effect() {
        let t = SpellTable::parse(TABLE).unwrap().with_targets(ALVOS).unwrap();
        let l = t.level(1, 2).unwrap();
        assert_eq!(l.zone(0), (ZoneShape::Circle, 2));
        assert_eq!(l.zone(1), (ZoneShape::Cross, 1));
        assert_eq!((l.target(0), l.target(1)), (1, 32));
        // the size is the 64-symbol alphabet index: `c` is 2, `b` is 1
        // a level with no area in the file (or with `-`) hits the target cell only, with target 0
        let none = t.level(1, 1).unwrap();
        assert_eq!((none.zone(0), none.target(0)), ((ZoneShape::TargetOnly('P'), 0), 0));
        let dash = t.level(2, 1).unwrap();
        assert_eq!((dash.zone(0), dash.target(0)), ((ZoneShape::TargetOnly('P'), 0), 0));
    }

    #[test]
    fn a_bad_targets_line_is_refused_with_its_number() {
        let base = SpellTable::parse(TABLE).unwrap();
        for bad in ["9:1:-:-\n", "1:2:CcXb:x\n", "1:2:CcXb\n"] {
            let err = base.clone().with_targets(bad).unwrap_err();
            assert!(err.starts_with("feiticos-alvos.txt line 1:"), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn extra_targets_are_dropped_and_a_short_area_leaves_the_last_effects_without_a_zone() {
        let t = SpellTable::parse(TABLE).unwrap().with_targets("1:2:Cc:1,32,4\n").unwrap();
        let l = t.level(1, 2).unwrap();
        assert_eq!(l.targets.len(), l.effects.len());
        assert!(l.has_zone(0));
        assert_eq!(l.has_zone(1), l.effects.len() < 2);
    }

    #[test]
    fn a_ten_field_targets_line_reads_the_launch_limits() {
        let t = SpellTable::parse(TABLE).unwrap().with_targets("1:2:CcXb:1,32:1:0:2:1:3:1\n").unwrap();
        let l = t.level(1, 2).unwrap();
        assert!(l.line_only && !l.needs_empty && l.modifiable_range);
        assert_eq!((l.per_turn, l.per_target, l.cooldown), (2, 1, 3));
        // a four-field line keeps the limits at zero and the flags off
        let old = SpellTable::parse(TABLE).unwrap().with_targets("1:2:CcXb:1,32\n").unwrap();
        let l = old.level(1, 2).unwrap();
        assert!(!l.line_only && !l.needs_empty && !l.modifiable_range);
        assert_eq!((l.per_turn, l.per_target, l.cooldown), (0, 0, 0));
    }

    #[test]
    fn a_twelve_field_targets_line_reads_the_needed_and_forbidden_states() {
        let t = SpellTable::parse(TABLE).unwrap().with_targets("1:2:CcXb:1,32:1:0:2:1:3:1:6,7:8\n").unwrap();
        let l = t.level(1, 2).unwrap();
        assert_eq!((l.needed_states.clone(), l.forbidden_states.clone()), (vec![6, 7], vec![8]));
        assert_eq!((l.per_turn, l.per_target, l.cooldown), (2, 1, 3), "the limits still read");
        // a dash gives an empty list on each side
        let none = SpellTable::parse(TABLE).unwrap().with_targets("1:2:CcXb:1,32:1:0:2:1:3:1:-:-\n").unwrap();
        let l = none.level(1, 2).unwrap();
        assert!(l.needed_states.is_empty() && l.forbidden_states.is_empty());
        // with four or ten fields the states are empty, as the file does not give them
        for text in ["1:2:CcXb:1,32\n", "1:2:CcXb:1,32:1:0:2:1:3:1\n"] {
            let t = SpellTable::parse(TABLE).unwrap().with_targets(text).unwrap();
            let l = t.level(1, 2).unwrap();
            assert!(l.needed_states.is_empty() && l.forbidden_states.is_empty());
        }
        // a state that is not a number is refused with its line
        let bad = SpellTable::parse(TABLE).unwrap().with_targets("1:2:CcXb:1,32:1:0:2:1:3:1:x:-\n");
        assert!(bad.unwrap_err().contains("line 1"));
    }

    #[test]
    fn a_bad_launch_field_is_refused_with_its_line_number() {
        let base = SpellTable::parse(TABLE).unwrap();
        for bad in [
            "1:2:Cc:1,32:2:0:0:0:0:0\n",
            "1:2:Cc:1,32:1:0:-1:0:0:0\n",
            "1:2:Cc:1,32:1:0:0:0:0\n",
            "1:2:Cc:1,32:1:0:0:0:0:x\n",
        ] {
            let err = base.clone().with_targets(bad).unwrap_err();
            assert!(err.starts_with("feiticos-alvos.txt line 1:"), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn the_loader_reads_the_targets_file_only_when_it_is_there() {
        let dir = std::env::temp_dir().join(format!("spells-targets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("feiticos.txt"), TABLE).unwrap();
        std::fs::write(dir.join("feiticos-classe.txt"), "").unwrap();
        let without = load(Some(&dir)).unwrap();
        assert_eq!(without.table.level(1, 2).unwrap().target(0), 0);
        std::fs::write(dir.join("feiticos-alvos.txt"), ALVOS).unwrap();
        let with = load(Some(&dir)).unwrap();
        assert_eq!(with.table.level(1, 2).unwrap().target(1), 32);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_level_file_gives_the_character_level_of_each_grade() {
        let t = SpellTable::parse(TABLE).unwrap().with_required_levels("# level\n1:1:1\n1:6:101\n").unwrap();
        assert_eq!((t.required_level(1, 1), t.required_level(1, 6)), (1, 101));
        assert_eq!(t.required_level(1, 2), 0, "no line, no requirement");
        for (bad, why) in [
            ("1:2\n", "expected 3 fields"),
            ("1:2:x\n", "level is not a number"),
            ("1:2:3\n1:2:4\n", "grade given twice"),
        ] {
            let err = SpellTable::parse(TABLE).unwrap().with_required_levels(bad).unwrap_err();
            assert!(err.starts_with("feiticos-nivel.txt line") && err.contains(why), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn the_types_file_gives_one_type_per_spell_and_a_spell_without_a_line_has_none() {
        let t = SpellTable::parse(TABLE).unwrap().with_types("# type\n1:0\n2:5\n").unwrap();
        assert_eq!(t.spell_type(1), Some(0));
        assert_eq!(t.spell_type(2), Some(5));
        let none = SpellTable::parse(TABLE).unwrap();
        assert_eq!(none.spell_type(1), None);
    }

    #[test]
    fn a_type_line_is_refused_with_its_number_when_it_is_wrong() {
        let table = SpellTable::parse(TABLE).unwrap();
        for (bad, why) in [
            ("1:0:9\n", "expected 2 fields"),
            ("x:0\n", "spell is not a number"),
            ("1:x\n", "type is not a number from 0 to 255"),
            ("1:256\n", "type is not a number from 0 to 255"),
            ("1:0\n1:2\n", "spell given twice"),
        ] {
            let err = table.clone().with_types(bad).unwrap_err();
            let line = if bad.starts_with("1:0\n1:2") { 2 } else { 1 };
            assert!(err.starts_with(&format!("feiticos-tipos.txt line {line}: {why}")), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn the_loader_reads_the_types_file_only_when_it_is_there() {
        let dir = std::env::temp_dir().join(format!("spells-types-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("feiticos.txt"), TABLE).unwrap();
        std::fs::write(dir.join("feiticos-classe.txt"), "").unwrap();
        assert_eq!(load(Some(&dir)).unwrap().table.spell_type(1), None);
        std::fs::write(dir.join("feiticos-tipos.txt"), "1:3\n").unwrap();
        assert_eq!(load(Some(&dir)).unwrap().table.spell_type(1), Some(3));
        std::fs::write(dir.join("feiticos-tipos.txt"), "1:3:4\n").unwrap();
        assert!(load(Some(&dir)).unwrap_err().starts_with("feiticos-tipos.txt line 1"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    const TABLE: &str = "# comment\n\
        1:1:4:1:1:1:100,2,6\n\
        1:2:4:1:1:1:100,3,8|107,1,1\n\
        2:1:3:0:0:0:-\n";

    #[test]
    fn a_level_reads_its_cost_range_line_of_sight_and_effects() {
        let t = SpellTable::parse(TABLE).unwrap();
        assert_eq!(t.len(), 3);
        let l = t.level(1, 2).unwrap();
        assert_eq!((l.ap, l.min_range, l.max_range, l.line_of_sight), (4, 1, 1, true));
        assert_eq!(l.damage(), Some(Effect::new(100, 3, 8)));
        let none = t.level(2, 1).unwrap();
        assert!(!none.line_of_sight && none.effects.is_empty() && none.damage().is_none());
        assert!(t.level(1, 3).is_none());
    }

    #[test]
    fn a_bad_line_is_refused_with_its_number() {
        assert!(SpellTable::parse("1:7:4:1:1:1:-").unwrap_err().contains("line 1"));
        assert!(SpellTable::parse("\n1:1:4:1:1:2:-").unwrap_err().contains("line 2"));
        assert!(SpellTable::parse("1:1:4:1:1:1:100,2").is_err());
    }

    #[test]
    fn classes_read_their_starting_spells_by_breed() {
        let c = ClassSpells::parse("# c\n1:3:1:1\n1:6:1:2\n2:34:1:1\n").unwrap();
        assert_eq!(c.of(1), &[Starting { spell: 3, level: 1, place: 1 }, Starting { spell: 6, level: 1, place: 2 }]);
        assert!(c.of(9).is_empty());
        assert!(ClassSpells::parse("1:3:1:31").is_err());
    }

    #[test]
    fn a_five_field_line_is_a_spell_learned_at_a_character_level() {
        let c = ClassSpells::parse("1:3:1:1\n1:4:1:126:3\n1:2:1:126:6\n2:26:1:126:3\n").unwrap();
        let later = |spell| Starting { spell, level: 1, place: NO_PLACE };
        assert_eq!(c.of(1).len(), 1, "the starting spells do not include them");
        assert_eq!(c.at_level(1, 2), vec![Starting { spell: 3, level: 1, place: 1 }]);
        assert_eq!(c.at_level(1, 3)[1], later(4));
        assert_eq!(c.at_level(1, 200).len(), 3);
        assert_eq!(c.learned_between(1, 2, 3), vec![4]);
        assert_eq!(c.learned_between(1, 2, 6), vec![4, 2], "a jump of levels teaches all");
        assert!(c.learned_between(1, 3, 5).is_empty(), "the level of `before` is already known");
        assert!(ClassSpells::parse("1:4:1:5:3").unwrap_err().contains("no place"));
        assert!(ClassSpells::parse("1:4:1:126:x").is_err());
        assert!(ClassSpells::parse("1:4:1:126:3:9").is_err());
    }

    #[test]
    fn an_effect_argument_may_be_a_colon_list_and_the_first_value_is_kept_as_min_or_max() {
        let table = SpellTable::parse("1:1:4:1:1:1:181,31:34,2:3\n").expect("a list reads");
        let effect = &table.level(1, 1).expect("the level").effects[0];
        assert_eq!((effect.min, effect.max), (31, 2));
        assert_eq!((effect.min_list.as_slice(), effect.max_list.as_slice()), (&[31, 34][..], &[2, 3][..]));
        assert!(pick(&effect.min_list, 5).is_some_and(|v| v == 31 || v == 34));
        assert_eq!(pick(&[], 5), None);
        let plain = SpellTable::parse("1:1:4:1:1:1:96,5,9\n").expect("plain reads");
        let plain = &plain.level(1, 1).expect("the level").effects[0];
        assert!(plain.min_list.is_empty() && plain.max_list.is_empty());
        assert!(SpellTable::parse("1:1:4:1:1:1:181,3:x,2\n").is_err(), "a bad number in a list is refused");
    }

    #[test]
    fn an_effect_without_dice_has_its_first_value() {
        // the game does not roll an effect without dice: it uses its value (the first number)
        let e = Effect::new(100, 3, 8);
        assert!((0..50).all(|s| draw(e.clone(), s) == 3));
        assert_eq!(draw(Effect::new(100, 5, 5), 9), 5);
    }

    #[test]
    fn no_folder_gives_empty_tables() {
        let s = load(None).unwrap();
        assert!(s.table.is_empty() && s.classes.of(1).is_empty());
    }

    #[test]
    fn chance_bands_share_one_draw_and_always_effects_take_no_band() {
        let with = |chance| Effect { chance, ..Effect::new(99, 1, 2) };
        let effects = [with(30), Effect::new(99, 1, 2), with(40), with(100)];
        // the draw 10 is in the first band (above 0, below 30); 35 is in the second (above 30, below 70)
        assert_eq!(chance_bands(&effects, 10), vec![true, true, false, true]);
        assert_eq!(chance_bands(&effects, 35), vec![false, true, true, true]);
        assert_eq!(
            chance_bands(&effects, 0),
            vec![false, true, false, true],
            "0 is in no band: a band starts above its low end"
        );
        assert_eq!(chance_bands(&effects, 80), vec![false, true, false, true]);
    }

    #[test]
    fn effects_with_turns_chance_and_dice_are_read() {
        let t = SpellTable::parse("3:2:4:1:5:1:99,6,10,0,0,1d5+5|138,20,-1,3,50,0d0+20|111,1,-1,1,0,0d0+0\n").unwrap();
        let l = t.level(3, 2).unwrap();
        assert_eq!(
            l.effects[0],
            Effect { turns: 0, chance: 0, dice: Some(Dice { count: 1, faces: 5, add: 5 }), ..Effect::new(99, 6, 10) }
        );
        assert_eq!((l.effects[1].turns, l.effects[1].chance), (3, 50));
        assert_eq!(l.effects[2].dice, None, "0d0+0 is no dice");
        assert!(SpellTable::parse("3:2:4:1:5:1:99,6,10,0,0\n").is_err(), "five fields are refused");
        assert!(SpellTable::parse("3:2:4:1:5:1:99,6,10,0,0,xd5\n").is_err());
    }

    #[test]
    fn the_third_value_is_read_from_a_seventh_field_and_is_zero_otherwise() {
        let t = SpellTable::parse("3:2:4:1:5:1:79,6,10,7,0,0,1d5+5|950,1,2,4,0,0,0d0+0|99,6,10,0,0,1d5+5\n").unwrap();
        let l = t.level(3, 2).unwrap();
        assert_eq!(l.effects[0].third, 7, "the seventh form gives the third value");
        assert_eq!((l.effects[0].turns, l.effects[0].chance), (0, 0), "the fields after it keep their places");
        assert_eq!(l.effects[0].dice, Some(Dice { count: 1, faces: 5, add: 5 }));
        assert_eq!(l.effects[1].third, 4);
        assert_eq!(l.effects[2].third, 0, "a line of six fields has no third value");
        assert_eq!(Effect::new(950, 1, 2).third, 0);
        assert!(SpellTable::parse("3:2:4:1:5:1:79,6,10,x,0,0,1d5+5\n").is_err(), "a bad third value is refused");
        assert!(SpellTable::parse("3:2:4:1:5:1:79,6,10,7,0,0\n").is_err(), "six fields are not the seventh form");
    }

    #[test]
    fn a_damage_line_with_dice_rolls_across_its_range_not_always_the_minimum() {
        let t = SpellTable::parse("141:1:5:1:2:1:97,5,9,0,0,1d5+4\n").unwrap();
        let e = t.level(141, 1).unwrap().effects[0].clone();
        let values: Vec<i64> = (0..500).map(|s| draw(e.clone(), s)).collect();
        assert!(values.iter().all(|v| (5..=9).contains(v)));
        assert!(values.contains(&5) && values.contains(&9), "both ends are reached");
    }

    #[test]
    fn dice_draw_stays_in_the_game_range() {
        let e = Effect { dice: Dice::parse("2d6+3"), ..Effect::new(97, 5, 15) };
        let values: Vec<i64> = (0..500).map(|s| draw(e.clone(), s)).collect();
        assert!(values.iter().all(|v| (5..=15).contains(v)));
        assert!(values.contains(&5) && values.contains(&15), "both ends are reached");
        // n d0 + 0 is one value from 0 to n
        let z = Effect { dice: Dice::parse("3d0+0"), ..Effect::new(100, 0, 0) };
        let values: Vec<i64> = (0..200).map(|s| draw(z.clone(), s)).collect();
        assert!(values.iter().all(|v| (0..=3).contains(v)) && values.contains(&0) && values.contains(&3));
        assert_eq!(Dice::parse("2d6+3").unwrap().range(), (5, 15));
        assert_eq!(Dice::parse("3d0+0").unwrap().range(), (0, 3));
        assert_eq!(Dice::parse("1d6"), None);
    }

    const CRITICALS: &str = "# spell:level:critical_rate:failure_rate:failure_ends_turn:sprite:sprite_infos:critical_targets:critical_effects\n\
        1:2:10:4:1:77:two words:1,32:100,5,9|181,1:2,3\n";

    #[test]
    fn the_criticals_file_gives_the_rates_the_sprite_and_the_critical_effects() {
        let t = SpellTable::parse(TABLE).unwrap().with_criticals(CRITICALS).unwrap();
        let o = &t.level(1, 2).unwrap().outcome;
        assert_eq!((o.critical_rate, o.failure_rate, o.failure_ends_turn), (10, 4, true));
        assert_eq!((o.sprite, o.sprite_infos.as_str()), (77, "two words"));
        assert_eq!(o.critical_targets, vec![1, 32]);
        assert_eq!(o.critical_effects.len(), 2);
        assert_eq!((o.critical_effects[0].id, o.critical_effects[0].min, o.critical_effects[0].max), (100, 5, 9));
        // a colon list in the critical effects (effect 181) is kept, its first value as the minimum
        assert_eq!(o.critical_effects[1].min_list, vec![1, 2]);
        assert_eq!(o.critical_effects[1].max, 3);
    }

    #[test]
    fn a_dash_gives_no_sprite_infos_no_targets_and_no_critical_effects() {
        let t = SpellTable::parse(TABLE).unwrap().with_criticals("1:1:0:0:0:0:-:-:-\n").unwrap();
        let o = &t.level(1, 1).unwrap().outcome;
        assert_eq!(o, &Outcome::default());
    }

    #[test]
    fn a_level_without_a_criticals_line_keeps_the_defaults() {
        let t = SpellTable::parse(TABLE).unwrap().with_criticals(CRITICALS).unwrap();
        assert_eq!(t.level(2, 1).unwrap().outcome, Outcome::default());
    }

    #[test]
    fn a_sprite_of_minus_one_and_a_negative_effect_id_are_read() {
        // -1 is a cast without an animation; a negative effect id is an effect the game does not apply, read as id 0
        // so that the later effects keep their place.
        let t = SpellTable::parse(TABLE).unwrap().with_criticals("1:1:0:0:0:-1:-:1,2:-100,5,9|100,3,4\n").unwrap();
        let o = &t.level(1, 1).unwrap().outcome;
        assert_eq!(o.sprite, -1);
        let ids: Vec<u32> = o.critical_effects.iter().map(|e| e.id).collect();
        assert_eq!(ids, [0, 100]);
    }

    #[test]
    fn a_bad_criticals_line_is_refused_with_its_number() {
        let table = SpellTable::parse(TABLE).unwrap();
        let bad = [
            "1:2:10:4:1:77:x:1,32",
            "1:2:10:4:2:77:x:-:-",
            "1:2:x:4:1:77:x:-:-",
            "9:1:10:4:1:77:x:-:-",
            "1:2:10:4:1:77:x:1,2:100,5,9|bad",
        ];
        for line in bad {
            let err = table.clone().with_criticals(&format!("# head\n{line}\n")).unwrap_err();
            assert!(err.starts_with("feiticos-criticos.txt line 2:"), "{line:?} gave {err}");
        }
    }

    #[test]
    fn the_area_counts_the_critical_effects_after_the_normal_ones() {
        let t = SpellTable::parse(TABLE).unwrap().with_criticals(CRITICALS).unwrap();
        // level 2 has 2 normal effects and 2 critical ones: 8 area characters
        let full = t.clone().with_targets("1:2:CcXbCc-b:1,32\n").unwrap();
        assert!(full.level(1, 2).unwrap().critical_level().has_zone(1));
        // an area of 4 characters leaves the critical effects without a zone: the game skips them
        let short = t.with_targets("1:2:CcXb:1,32\n").unwrap();
        assert!(!short.level(1, 2).unwrap().critical_level().has_zone(0));
    }

    #[test]
    fn the_critical_level_takes_the_critical_effects_their_targets_and_area() {
        let t =
            SpellTable::parse(TABLE).unwrap().with_criticals(CRITICALS).unwrap().with_targets("1:2:CcXbCc-b:1,32\n");
        let l = t.unwrap();
        let level = l.level(1, 2).unwrap();
        let crit = level.critical_level();
        assert_eq!(crit.effects.iter().map(|e| e.id).collect::<Vec<_>>(), vec![100, 181]);
        assert_eq!((crit.target(0), crit.target(1)), (1, 32));
        // the critical effect 0 reads the area at (2 normal effects) × 2: `Cc`, a circle of size 2
        assert_eq!(crit.zone(0), (ZoneShape::Circle, 2));
        assert_eq!(crit.line_of_sight, level.line_of_sight);
    }

    #[test]
    fn the_loader_reads_the_criticals_file_when_it_is_there() {
        let dir = std::env::temp_dir().join(format!("spells-criticals-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("feiticos.txt"), TABLE).unwrap();
        std::fs::write(dir.join("feiticos-classe.txt"), "").unwrap();
        assert_eq!(load(Some(&dir)).unwrap().table.level(1, 2).unwrap().outcome, Outcome::default());
        std::fs::write(dir.join("feiticos-criticos.txt"), CRITICALS).unwrap();
        assert_eq!(load(Some(&dir)).unwrap().table.level(1, 2).unwrap().outcome.critical_rate, 10);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
