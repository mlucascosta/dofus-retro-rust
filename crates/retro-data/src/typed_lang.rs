//! Typed lang (C9): the lang kinds the window uses now, with named fields. Specification:
//! `ESPECIFICACOES/02-idioma.md` (section 5).
//!
//! Each reader takes a [`LangFile`] (from the pack JSON or straight from the original file) and returns structs;
//! entries with a missing field or of another type are skipped (counted in `ignored`), they never break the parse.

use crate::destination::lang_from_json;
use crate::error::DataError;
use crate::lang::LangFile;
use crate::value::AvmValue;
use std::collections::BTreeMap;
use std::path::Path;

fn text(v: &AvmValue, c: &str) -> String {
    v.field(c).and_then(AvmValue::as_text).unwrap_or_default().to_owned()
}
/// The name of a sub-area as the player reads it: some lang names start with a "//" mark, which is internal and not
/// part of the text, and the spaces after it go too.
fn player_name(raw: &str) -> String {
    raw.trim_start_matches('/').trim().to_owned()
}
fn int(v: &AvmValue, c: &str) -> Option<i64> {
    v.field(c).and_then(AvmValue::as_int)
}
fn int_list(v: Option<&AvmValue>) -> Vec<i64> {
    v.and_then(AvmValue::as_list).map(|l| l.iter().filter_map(AvmValue::as_int).collect()).unwrap_or_default()
}

/// Walks the numbered entries of an object (`{"1": {...}, "2": {...}}`) or of a list with holes.
fn entries(v: Option<&AvmValue>) -> Vec<(u32, &AvmValue)> {
    match v {
        Some(AvmValue::Object(o)) => o.iter().filter_map(|(k, x)| Some((k.parse().ok()?, x))).collect(),
        Some(AvmValue::List(l)) => l
            .iter()
            .enumerate()
            .filter(|(_, x)| !matches!(x, AvmValue::Null | AvmValue::Undefined))
            .map(|(i, x)| (i as u32, x))
            .collect(),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- maps (MA)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldMap {
    pub id: u32,
    /// Coordinates on the world map.
    pub x: i32,
    pub y: i32,
    pub subarea: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subarea {
    pub id: u32,
    pub name: String,
    pub area: u32,
    /// Subarea music (what it is for was not found; see `07-sons.md`).
    pub musics: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    pub id: u32,
    pub name: String,
    pub superarea: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Maps {
    pub maps: BTreeMap<u32, WorldMap>,
    pub subareas: BTreeMap<u32, Subarea>,
    pub areas: BTreeMap<u32, Area>,
    pub superareas: BTreeMap<u32, String>,
    pub ignored: usize,
}

impl Maps {
    pub fn read(a: &LangFile) -> Self {
        let mut r = Maps::default();
        let Some(ma) = a.get("MA") else { return r };
        for (id, v) in entries(ma.field("m")) {
            match (int(v, "x"), int(v, "y"), int(v, "sa")) {
                (Some(x), Some(y), Some(sa)) => {
                    r.maps.insert(id, WorldMap { id, x: x as i32, y: y as i32, subarea: sa as u32 });
                }
                _ => r.ignored += 1,
            }
        }
        for (id, v) in entries(ma.field("sa")) {
            let musics = int_list(v.field("m")).into_iter().map(|m| m as u32).collect();
            r.subareas.insert(
                id,
                Subarea { id, name: player_name(&text(v, "n")), area: int(v, "a").unwrap_or(0) as u32, musics },
            );
        }
        for (id, v) in entries(ma.field("a")) {
            r.areas.insert(id, Area { id, name: text(v, "n"), superarea: int(v, "sua").unwrap_or(0) as u32 });
        }
        for (id, v) in entries(ma.field("sua")) {
            r.superareas.insert(id, v.as_text().unwrap_or_default().to_owned());
        }
        r
    }

    /// Super-area of a map (through its sub-area and area).
    pub fn superarea_of(&self, map: u32) -> Option<u32> {
        let m = self.maps.get(&map)?;
        let sa = self.subareas.get(&m.subarea)?;
        Some(self.areas.get(&sa.area)?.superarea)
    }

    /// The maps of the same super-area around a map, up to `radius` positions away: (dx, dy, map), the map itself
    /// included. Several maps may share a position (indoors, floors): the one with the lowest number is given.
    pub fn around(&self, map: u32, radius: i32) -> Vec<(i32, i32, u32)> {
        let (Some(center), Some(world)) = (self.maps.get(&map), self.superarea_of(map)) else { return Vec::new() };
        let mut found: BTreeMap<(i32, i32), u32> = BTreeMap::new();
        found.insert((0, 0), map);
        for m in self.maps.values() {
            let (dx, dy) = (m.x - center.x, m.y - center.y);
            if dx.abs() <= radius && dy.abs() <= radius && self.superarea_of(m.id) == Some(world) {
                found.entry((dx, dy)).or_insert(m.id);
            }
        }
        found.into_iter().map(|((dx, dy), id)| (dx, dy, id)).collect()
    }

    /// "Area (Subarea)" of a map, and the coordinates, for the UI.
    pub fn describe(&self, map: u32) -> Option<(String, i32, i32)> {
        let m = self.maps.get(&map)?;
        let sa = self.subareas.get(&m.subarea);
        let area = sa.and_then(|s| self.areas.get(&s.area)).map(|a| a.name.clone()).unwrap_or_default();
        let name = match sa {
            Some(s) if !area.is_empty() => format!("{area} ({})", s.name),
            Some(s) => s.name.clone(),
            None => area,
        };
        Some((name, m.x, m.y))
    }
}

// ---------------------------------------------------------------- audio (AUM, AUE, AUA)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LangSound {
    pub number: u32,
    pub file: String,
    pub looped: bool,
    pub volume: u8,
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LangAmbience {
    pub number: u32,
    pub background: Vec<u32>,
    pub sporadic: Vec<u32>,
    pub interval_min_s: i64,
    pub interval_max_s: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Audio {
    pub musics: BTreeMap<u32, LangSound>,
    pub effects: BTreeMap<u32, LangSound>,
    pub ambiences: BTreeMap<u32, LangAmbience>,
    /// Readable constants: musics (`AUMC`), effects (`AUEC`), ambiences (`AUAC`).
    pub music_names: BTreeMap<String, u32>,
    pub effect_names: BTreeMap<String, u32>,
    pub ambience_names: BTreeMap<String, u32>,
}

fn sounds(v: Option<&AvmValue>) -> BTreeMap<u32, LangSound> {
    entries(v)
        .into_iter()
        .map(|(n, s)| {
            (
                n,
                LangSound {
                    number: n,
                    file: text(s, "f"),
                    looped: s.field("l").and_then(AvmValue::as_bool).unwrap_or(false),
                    volume: int(s, "v").unwrap_or(100).clamp(0, 100) as u8,
                    offset: int(s, "o").unwrap_or(0),
                },
            )
        })
        .collect()
}

fn constants(v: Option<&AvmValue>) -> BTreeMap<String, u32> {
    v.and_then(AvmValue::as_object)
        .map(|o| o.iter().filter_map(|(k, x)| Some((k.clone(), x.as_int()? as u32))).collect())
        .unwrap_or_default()
}

impl Audio {
    pub fn read(a: &LangFile) -> Self {
        let ambiences = entries(a.get("AUA"))
            .into_iter()
            .map(|(n, v)| {
                let l = |c| int_list(v.field(c)).into_iter().map(|x| x as u32).collect();
                (
                    n,
                    LangAmbience {
                        number: n,
                        background: l("bg"),
                        sporadic: l("n"),
                        interval_min_s: int(v, "mind").unwrap_or(0),
                        interval_max_s: int(v, "maxd").unwrap_or(0),
                    },
                )
            })
            .collect();
        Audio {
            musics: sounds(a.get("AUM")),
            effects: sounds(a.get("AUE")),
            ambiences,
            music_names: constants(a.get("AUMC")),
            effect_names: constants(a.get("AUEC")),
            ambience_names: constants(a.get("AUAC")),
        }
    }
}

// ---------------------------------------------------------------- breeds (G)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breed {
    pub id: u32,
    pub short_name: String,
    pub long_name: String,
    pub description: String,
    /// One line about the class (`sd`), shown under its name when a character is made.
    pub short_description: String,
    /// Breed spells.
    pub spells: Vec<u32>,
}

pub fn breeds(a: &LangFile) -> BTreeMap<u32, Breed> {
    entries(a.get("G"))
        .into_iter()
        .map(|(id, v)| {
            (
                id,
                Breed {
                    id,
                    short_name: text(v, "sn"),
                    long_name: text(v, "ln"),
                    description: text(v, "d"),
                    short_description: text(v, "sd"),
                    spells: int_list(v.field("s")).into_iter().map(|x| x as u32).collect(),
                },
            )
        })
        .collect()
}

// ---------------------------------------------------------------- items (I)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub kind: u32,
    /// Graphic number (icon and, for worn items, the accessory on the sprite).
    pub gfx: u32,
    pub level: u32,
    /// What the item is, in words.
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Items {
    pub items: BTreeMap<u32, Item>,
    /// Kind → name.
    pub kinds: BTreeMap<u32, String>,
}

impl Items {
    pub fn read(a: &LangFile) -> Self {
        let Some(i) = a.get("I") else { return Items::default() };
        let items = entries(i.field("u"))
            .into_iter()
            .map(|(id, v)| {
                (
                    id,
                    Item {
                        id,
                        name: text(v, "n"),
                        kind: int(v, "t").unwrap_or(0) as u32,
                        gfx: int(v, "g").unwrap_or(0) as u32,
                        level: int(v, "l").unwrap_or(0) as u32,
                        description: text(v, "d"),
                    },
                )
            })
            .collect();
        let kinds = entries(i.field("t")).into_iter().map(|(id, v)| (id, text(v, "n"))).collect();
        Items { items, kinds }
    }
}

// ---------------------------------------------------------------- spells (S)

/// One effect of a spell level: `[effect, param1, param2, param3, turns, chance, condition, dice]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellEffect {
    pub effect: u32,
    /// The three parameters (absent ones stay `None`).
    pub params: [Option<i64>; 3],
    /// Duration in turns (0 = immediate).
    pub turns: i64,
    /// Chance in percent (0 = always).
    pub chance: i64,
    /// Extra condition text (rare, e.g. a fighter state test); empty when absent.
    pub condition: String,
    /// Dice text (`1d3+8`).
    pub dice: String,
}

fn spell_effect(v: &AvmValue) -> Option<SpellEffect> {
    let l = v.as_list()?;
    let opt = |i: usize| l.get(i).and_then(AvmValue::as_int);
    Some(SpellEffect {
        effect: u32::try_from(opt(0)?).ok()?,
        params: [opt(1), opt(2), opt(3)],
        turns: opt(4).unwrap_or(0),
        chance: opt(5).unwrap_or(0),
        condition: l.get(6).and_then(AvmValue::as_text).unwrap_or_default().to_owned(),
        dice: l.get(7).and_then(AvmValue::as_text).unwrap_or_default().to_owned(),
    })
}

/// One level of a spell (`l1` to `l6`): a list of 21 positions. Meanings deduced from the values and from the
/// game's spell level fields (`02-idioma.md` §5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellLevel {
    /// 1 to 6.
    pub level: u8,
    /// 0: normal effects; 1: critical-hit effects (empty when the level has none).
    pub effects: Vec<SpellEffect>,
    pub critical_effects: Vec<SpellEffect>,
    /// 2 to 4: AP cost, minimum and maximum range.
    pub ap_cost: i64,
    pub range_min: i64,
    pub range_max: i64,
    /// 5, 6: critical hit and critical failure as "1 in N" (0 = never).
    pub critical_hit: i64,
    pub critical_failure: i64,
    /// 7 to 10: cast in a line only, needs line of sight, needs a free cell, range can be boosted.
    pub line_only: bool,
    pub line_of_sight: bool,
    pub free_cell: bool,
    pub boostable_range: bool,
    /// 11: meaning not deciphered (0 in 97 % of the levels).
    pub undeciphered_11: i64,
    /// 12 to 14: casts per turn, casts per target per turn (0 = no limit) and turns between casts.
    pub casts_per_turn: i64,
    pub casts_per_target: i64,
    pub cooldown: i64,
    /// 15: zone of each effect, two letters each (shape and size, `12-caminho-e-visao.md`).
    pub zones: String,
    /// 16, 17: states the caster needs and states that forbid the cast.
    pub required_states: Vec<i64>,
    pub forbidden_states: Vec<i64>,
    /// 18: minimum character level.
    pub required_level: i64,
    /// 19: a critical failure ends the turn.
    pub failure_ends_turn: bool,
    /// 20: unique number of the level.
    pub id: u32,
}

impl SpellLevel {
    /// Reads the 21-position list; anything shorter or of another type gives `None`.
    pub fn read(level: u8, v: &AvmValue) -> Option<Self> {
        let l = v.as_list()?;
        if l.len() < 21 {
            return None;
        }
        let i = |n: usize| l[n].as_int();
        let b = |n: usize| l[n].as_bool();
        let effects = |n: usize| -> Option<Vec<SpellEffect>> {
            match &l[n] {
                AvmValue::Null | AvmValue::Undefined => Some(Vec::new()),
                x => x.as_list()?.iter().map(spell_effect).collect(),
            }
        };
        Some(SpellLevel {
            level,
            effects: effects(0)?,
            critical_effects: effects(1)?,
            ap_cost: i(2)?,
            range_min: i(3)?,
            range_max: i(4)?,
            critical_hit: i(5)?,
            critical_failure: i(6)?,
            line_only: b(7)?,
            line_of_sight: b(8)?,
            free_cell: b(9)?,
            boostable_range: b(10)?,
            undeciphered_11: i(11)?,
            casts_per_turn: i(12)?,
            casts_per_target: i(13)?,
            cooldown: i(14)?,
            zones: l[15].as_text()?.to_owned(),
            required_states: int_list(Some(&l[16])),
            forbidden_states: int_list(Some(&l[17])),
            required_level: i(18)?,
            failure_ends_turn: b(19)?,
            id: u32::try_from(i(20)?).ok()?,
        })
    }

    /// Zone code of effect `n` (two letters), when present.
    pub fn zone(&self, n: usize) -> Option<&str> {
        self.zones.get(n * 2..n * 2 + 2)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spell {
    pub id: u32,
    pub name: String,
    pub description: String,
    /// Levels 1 to 6 that were read (the sixth one exists in ~40 % of the spells).
    pub levels: Vec<SpellLevel>,
}

impl Spell {
    pub fn level(&self, n: u8) -> Option<&SpellLevel> {
        self.levels.iter().find(|l| l.level == n)
    }
}

/// Spells; levels that do not read are skipped and counted in the second value.
pub fn spells_counted(a: &LangFile) -> (BTreeMap<u32, Spell>, usize) {
    let mut ignored = 0;
    let spells = entries(a.get("S"))
        .into_iter()
        .map(|(id, v)| {
            let mut levels = Vec::new();
            for n in 1..=6u8 {
                if let Some(x) = v.field(&format!("l{n}")) {
                    match SpellLevel::read(n, x) {
                        Some(l) => levels.push(l),
                        None => ignored += 1,
                    }
                }
            }
            (id, Spell { id, name: text(v, "n"), description: text(v, "d"), levels })
        })
        .collect();
    (spells, ignored)
}

pub fn spells(a: &LangFile) -> BTreeMap<u32, Spell> {
    spells_counted(a).0
}

// ---------------------------------------------------------------- monsters (M, MR, MSR)

/// One grade of a monster (`g1`, `g2`...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonsterGrade {
    pub grade: u8,
    pub level: i64,
    /// `r`: seven values. Order deduced: neutral, earth, fire, water, air, AP dodge, MP dodge.
    pub resistances: [i64; 7],
    /// `lp`, `ap`, `mp`: present only on a few grades (life, AP, MP).
    pub life: Option<i64>,
    pub ap: Option<i64>,
    pub mp: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monster {
    pub id: u32,
    pub name: String,
    /// `g`: sprite number (`clips/sprites/<g>`).
    pub sprite: u32,
    /// `b`: race (key of `MR`).
    pub race: i64,
    /// `a`: alignment (-1 none; deduced: 0 neutral, 1 and 2 the two sides).
    pub alignment: i64,
    /// `d`, `k`, `s`: flags whose meaning was not deciphered, in that order.
    pub undeciphered_flags: [bool; 3],
    /// Grades in order (5 in most monsters, up to 10).
    pub grades: Vec<MonsterGrade>,
}

/// Race (`MR`) or super race (`MSR`): name and the parent (`s`, a number in text; the super race of a race).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonsterRace {
    pub id: i64,
    pub name: String,
    pub parent: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Monsters {
    pub monsters: BTreeMap<u32, Monster>,
    pub races: BTreeMap<i64, MonsterRace>,
    pub super_races: BTreeMap<i64, MonsterRace>,
    /// Monsters skipped because a required field (`n`, `g`) is missing.
    pub ignored: usize,
}

fn signed_entries(v: Option<&AvmValue>) -> Vec<(i64, &AvmValue)> {
    v.and_then(AvmValue::as_object)
        .map(|o| o.iter().filter_map(|(k, x)| Some((k.parse().ok()?, x))).collect())
        .unwrap_or_default()
}

fn races(v: Option<&AvmValue>) -> BTreeMap<i64, MonsterRace> {
    signed_entries(v)
        .into_iter()
        .map(|(id, x)| {
            let parent = x.field("s").and_then(|s| s.as_int().or_else(|| s.as_text()?.trim().parse().ok()));
            (id, MonsterRace { id, name: text(x, "n"), parent })
        })
        .collect()
}

impl Monsters {
    pub fn read(a: &LangFile) -> Self {
        let mut ignored = 0;
        let mut monsters = BTreeMap::new();
        for (id, v) in entries(a.get("M")) {
            let (Some(name), Some(sprite)) = (v.field("n").and_then(AvmValue::as_text), int(v, "g")) else {
                ignored += 1;
                continue;
            };
            let mut grades = Vec::new();
            for n in 1..=u8::MAX {
                let Some(g) = v.field(&format!("g{n}")) else { break };
                let r = int_list(g.field("r"));
                let mut resistances = [0i64; 7];
                for (i, x) in r.iter().take(7).enumerate() {
                    resistances[i] = *x;
                }
                grades.push(MonsterGrade {
                    grade: n,
                    level: int(g, "l").unwrap_or(0),
                    resistances,
                    life: int(g, "lp"),
                    ap: int(g, "ap"),
                    mp: int(g, "mp"),
                });
            }
            let flag = |c: &str| v.field(c).and_then(AvmValue::as_bool).unwrap_or(false);
            monsters.insert(
                id,
                Monster {
                    id,
                    name: name.to_owned(),
                    sprite: sprite as u32,
                    race: int(v, "b").unwrap_or(0),
                    alignment: int(v, "a").unwrap_or(-1),
                    undeciphered_flags: [flag("d"), flag("k"), flag("s")],
                    grades,
                },
            );
        }
        Monsters { monsters, races: races(a.get("MR")), super_races: races(a.get("MSR")), ignored }
    }
}

// ---------------------------------------------------------------- dialogs (D) and NPCs (N)

/// NPC dialog texts: questions (`D.q`) and answers (`D.a`) by number. The server says which question an NPC asks and
/// which answers it offers (`11-mensagens-de-mapa.md`); the text comes from here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Dialogs {
    pub questions: BTreeMap<u32, String>,
    pub answers: BTreeMap<u32, String>,
}

impl Dialogs {
    pub fn read(a: &LangFile) -> Self {
        let Some(d) = a.get("D") else { return Dialogs::default() };
        let texts = |c: &str| {
            entries(d.field(c)).into_iter().filter_map(|(id, v)| Some((id, v.as_text()?.to_owned()))).collect()
        };
        Dialogs { questions: texts("q"), answers: texts("a") }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Npc {
    pub id: u32,
    pub name: String,
    /// Actions offered (keys of [`Npcs::actions`]).
    pub actions: Vec<u32>,
}

/// NPCs (`N.d`) and the names of their actions (`N.a`). The NPC look comes from the server, not from here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Npcs {
    pub npcs: BTreeMap<u32, Npc>,
    pub actions: BTreeMap<u32, String>,
}

impl Npcs {
    pub fn read(a: &LangFile) -> Self {
        let Some(n) = a.get("N") else { return Npcs::default() };
        let npcs = entries(n.field("d"))
            .into_iter()
            .map(|(id, v)| {
                let actions = int_list(v.field("a")).into_iter().filter_map(|x| u32::try_from(x).ok()).collect();
                (id, Npc { id, name: text(v, "n"), actions })
            })
            .collect();
        let actions =
            entries(n.field("a")).into_iter().filter_map(|(id, v)| Some((id, v.as_text()?.to_owned()))).collect();
        Npcs { npcs, actions }
    }
}

// ---------------------------------------------------------------- jobs (J) and skills (SK)

/// A skill of a job (or one anybody has): what it does, in words, and the job it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Skill {
    pub name: String,
    pub job: u32,
    /// Item models the skill can make at a workbench (empty for a gathering skill).
    pub craftable: Vec<u32>,
}

pub fn job_names(a: &LangFile) -> BTreeMap<u32, String> {
    entries(a.get("J")).into_iter().map(|(id, v)| (id, text(v, "n"))).collect()
}

pub fn skills(a: &LangFile) -> BTreeMap<u32, Skill> {
    entries(a.get("SK"))
        .into_iter()
        .map(|(id, v)| {
            let craftable = int_list(v.field("cl")).into_iter().map(|x| x as u32).collect();
            (id, Skill { name: text(v, "d"), job: int(v, "j").unwrap_or(0) as u32, craftable })
        })
        .collect()
}

/// A challenge of the fights (`fightChallenge` lang): name, what it asks, and its icon number.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Challenge {
    pub name: String,
    pub description: String,
    pub icon: u32,
}

pub fn challenges(a: &LangFile) -> BTreeMap<u32, Challenge> {
    entries(a.get("FC"))
        .into_iter()
        .map(|(id, v)| {
            (id, Challenge { name: text(v, "n"), description: text(v, "d"), icon: int(v, "g").unwrap_or(0) as u32 })
        })
        .collect()
}

/// The recipes (`crafts` lang): for each item model, the ingredients (model and quantity).
pub fn recipes(a: &LangFile) -> BTreeMap<u32, Vec<(u32, u32)>> {
    entries(a.get("CR"))
        .into_iter()
        .map(|(id, v)| {
            let list = v.as_list().unwrap_or_default();
            let parts = list.iter().filter_map(|p| {
                let p = p.as_list()?;
                Some((p.first()?.as_int()? as u32, p.get(1)?.as_int()? as u32))
            });
            (id, parts.collect())
        })
        .collect()
}

// ---------------------------------------------------------------- interactive objects (IO)

/// A kind of interactive object of the maps: its name and the skills that can be used on it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InteractiveObject {
    pub name: String,
    pub skills: Vec<u32>,
    pub kind: u32,
}

/// The interactive objects (`interactiveobjects` lang): the kinds and which map graphic is which kind.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InteractiveObjects {
    pub objects: BTreeMap<u32, InteractiveObject>,
    pub by_graphic: BTreeMap<u32, u32>,
}

impl InteractiveObjects {
    pub fn read(a: &LangFile) -> Self {
        let Some(io) = a.get("IO") else { return Self::default() };
        let objects = entries(io.field("d"))
            .into_iter()
            .map(|(id, v)| {
                let skills = v
                    .field("sk")
                    .and_then(|s| s.as_list())
                    .map(|l| l.iter().filter_map(|x| x.as_int()).map(|x| x as u32).collect())
                    .unwrap_or_default();
                (id, InteractiveObject { name: text(v, "n"), skills, kind: int(v, "t").unwrap_or(0) as u32 })
            })
            .collect();
        let by_graphic =
            entries(io.field("g")).into_iter().filter_map(|(g, v)| Some((g, v.as_int()? as u32))).collect();
        InteractiveObjects { objects, by_graphic }
    }

    /// The kind of object a map graphic of the second object layer is, if it is interactive.
    pub fn of_graphic(&self, graphic: u32) -> Option<&InteractiveObject> {
        self.objects.get(self.by_graphic.get(&graphic)?)
    }
}

// ---------------------------------------------------------------- quests (Q)

/// A step of a quest: its name and what it asks for, in words.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuestStep {
    pub name: String,
    pub description: String,
}

/// An objective of a step: its kind (key of [`Quests::objective_texts`]) and the values that go into its text, as
/// they came (numbers of NPCs, items, monsters, or loose words).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuestObjective {
    pub kind: u32,
    pub params: Vec<String>,
}

/// Quests (`Q`): names (`q`), steps (`s`), objectives (`o`) and the text of each kind of objective (`t`, with `#1`,
/// `#2`... for the values).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Quests {
    pub names: BTreeMap<u32, String>,
    pub steps: BTreeMap<u32, QuestStep>,
    pub objectives: BTreeMap<u32, QuestObjective>,
    pub objective_texts: BTreeMap<u32, String>,
    /// World coordinates some objectives carry (`x`, `y`): where to go or whom to take where.
    pub points: BTreeMap<u32, (i32, i32)>,
}

impl Quests {
    pub fn read(a: &LangFile) -> Self {
        let Some(q) = a.get("Q") else { return Quests::default() };
        let texts = |c: &str| {
            entries(q.field(c)).into_iter().filter_map(|(id, v)| Some((id, v.as_text()?.to_owned()))).collect()
        };
        let steps = entries(q.field("s"))
            .into_iter()
            .map(|(id, v)| (id, QuestStep { name: text(v, "n"), description: text(v, "d") }))
            .collect();
        let objectives = entries(q.field("o"))
            .into_iter()
            .map(|(id, v)| {
                let params = v.field("p").and_then(AvmValue::as_list).unwrap_or(&[]);
                let params = params
                    .iter()
                    .map(|p| match (p.as_int(), p.as_text()) {
                        (Some(n), _) => n.to_string(),
                        (_, Some(t)) => t.to_owned(),
                        _ => String::new(),
                    })
                    .collect();
                (id, QuestObjective { kind: int(v, "t").unwrap_or(0) as u32, params })
            })
            .collect();
        let points = entries(q.field("o"))
            .into_iter()
            .filter_map(|(id, v)| Some((id, (int(v, "x")? as i32, int(v, "y")? as i32))))
            .collect();
        Quests { names: texts("q"), steps, objectives, objective_texts: texts("t"), points }
    }
}

// ---------------------------------------------------------------- keyboard shortcuts (SH, SSC, SSK, SST)

/// An action a key can be bound to (`SH`): its name, what it does and the group it is listed under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutAction {
    pub name: String,
    pub description: String,
    pub category: u32,
    /// The `s` flag of the lang (what it means is not confirmed; it is kept as it is and nothing reads it).
    pub special: bool,
}

/// Keys of an action on one keyboard (`SSK`, key `<keyboard>|<action>`): the main key and, for a few actions, a second one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutKeys {
    /// Key codes of the original client (main, second).
    pub codes: [Option<u32>; 2],
    /// What the keys are called (`Ctrl+S`, `Direita`); the modifiers are the prefixes of the name.
    pub labels: [String; 2],
}

/// Keyboard shortcuts (`shortcuts` lang): the actions, their groups in the order the list shows them, the keyboard
/// types and the default keys of each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shortcuts {
    pub actions: BTreeMap<String, ShortcutAction>,
    /// Group number to (name, position in the list).
    pub categories: BTreeMap<u32, (String, u32)>,
    pub keyboards: BTreeMap<u32, String>,
    /// By (keyboard, action name).
    pub keys: BTreeMap<(u32, String), ShortcutKeys>,
}

impl Shortcuts {
    pub fn read(a: &LangFile) -> Self {
        let actions = match a.get("SH") {
            Some(AvmValue::Object(o)) => o
                .iter()
                .map(|(name, v)| {
                    let action = ShortcutAction {
                        name: name.clone(),
                        description: text(v, "d"),
                        category: int(v, "c").unwrap_or(0) as u32,
                        special: v.field("s").and_then(AvmValue::as_bool).unwrap_or(false),
                    };
                    (name.clone(), action)
                })
                .collect(),
            _ => BTreeMap::new(),
        };
        let categories = entries(a.get("SSC"))
            .into_iter()
            .map(|(_, v)| (int(v, "i").unwrap_or(0) as u32, (text(v, "d"), int(v, "o").unwrap_or(0) as u32)))
            .collect();
        let keyboards =
            entries(a.get("SST")).into_iter().map(|(_, v)| (int(v, "i").unwrap_or(0) as u32, text(v, "d"))).collect();
        let mut keys = BTreeMap::new();
        if let Some(AvmValue::Object(o)) = a.get("SSK") {
            for (key, v) in o {
                let Some((keyboard, name)) = key.split_once('|') else { continue };
                let Ok(keyboard) = keyboard.parse::<u32>() else { continue };
                let code = |f: &str| int(v, f).filter(|c| *c > 0).map(|c| c as u32);
                keys.insert(
                    (keyboard, name.to_owned()),
                    ShortcutKeys { codes: [code("k"), code("k2")], labels: [text(v, "s"), text(v, "s2")] },
                );
            }
        }
        Shortcuts { actions, categories, keyboards, keys }
    }
}

// ---------------------------------------------------------------- knowledge base (KBA, KBC, KBT)

/// A category of the knowledge base (`KBC`): its number, name and place in the list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KbCategory {
    pub id: u32,
    pub name: String,
    pub order: i64,
}

/// An article of the knowledge base (`KBA`): its category, title, body and keywords.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KbArticle {
    pub id: u32,
    pub category: u32,
    pub title: String,
    pub body: String,
    pub keywords: Vec<String>,
}

/// The knowledge base (`kb` lang): categories, articles and the tips (`KBT`, text by number).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnowledgeBase {
    pub categories: Vec<KbCategory>,
    pub articles: Vec<KbArticle>,
    pub tips: BTreeMap<u32, String>,
}

impl KnowledgeBase {
    pub fn read(a: &LangFile) -> Self {
        let mut categories: Vec<KbCategory> = entries(a.get("KBC"))
            .into_iter()
            .map(|(_, v)| KbCategory {
                id: int(v, "i").unwrap_or(0) as u32,
                name: text(v, "n"),
                order: int(v, "o").unwrap_or(0),
            })
            .collect();
        categories.sort_by_key(|c| (c.order < 0, c.order, c.id));
        let articles = entries(a.get("KBA"))
            .into_iter()
            .map(|(_, v)| KbArticle {
                id: int(v, "i").unwrap_or(0) as u32,
                category: int(v, "c").unwrap_or(0) as u32,
                title: text(v, "n"),
                body: text(v, "a"),
                keywords: v
                    .field("k")
                    .and_then(AvmValue::as_list)
                    .map(|l| l.iter().filter_map(|x| x.as_text().map(str::to_owned)).collect())
                    .unwrap_or_default(),
            })
            .collect();
        let tips =
            entries(a.get("KBT")).into_iter().map(|(_, v)| (int(v, "i").unwrap_or(0) as u32, text(v, "c"))).collect();
        KnowledgeBase { categories, articles, tips }
    }
}

// ---------------------------------------------------------------- everything together

/// The lang the window uses, read from the pack (`idioma/<kind>_<language>.json`). A missing kind stays empty.
#[derive(Debug, Clone, Default)]
pub struct GameLang {
    pub maps: Maps,
    pub audio: Audio,
    pub breeds: BTreeMap<u32, Breed>,
    pub items: Items,
    pub spells: BTreeMap<u32, Spell>,
    pub monsters: Monsters,
    pub dialogs: Dialogs,
    pub npcs: Npcs,
    pub quests: Quests,
    /// Emotes (`emotes` lang): the name of each one.
    pub emotes: BTreeMap<u32, String>,
    /// Job names (`jobs` lang) and skills (`skills` lang).
    pub jobs: BTreeMap<u32, String>,
    pub skills: BTreeMap<u32, Skill>,
    /// Texts of the item and spell effects (`effects` lang, `E`): the description with `#1`, `#2`, `#3` for the values.
    pub effect_texts: BTreeMap<u32, String>,
    /// Challenges of the fights (`fightChallenge` lang).
    pub challenges: BTreeMap<u32, Challenge>,
    /// Recipes of the jobs (`crafts` lang): item model made, ingredients.
    pub recipes: BTreeMap<u32, Vec<(u32, u32)>>,
    /// Interactive objects of the maps (`interactiveobjects` lang).
    pub objects: InteractiveObjects,
    /// Loose texts (`lang` lang), when present.
    pub texts: BTreeMap<String, String>,
    /// Keyboard shortcuts (`shortcuts` lang).
    pub shortcuts: Shortcuts,
    /// Help articles and tips (`kb` lang).
    pub knowledge: KnowledgeBase,
}

impl GameLang {
    pub fn open(pack: &Path, language: &str) -> Result<Self, DataError> {
        let read = |kind: &str| -> Result<Option<LangFile>, DataError> {
            let p = pack.join("idioma").join(format!("{kind}_{language}.json"));
            if !p.exists() {
                return Ok(None);
            }
            lang_from_json(&std::fs::read_to_string(p)?).map(Some)
        };
        let mut r = GameLang::default();
        if let Some(a) = read("maps")? {
            r.maps = Maps::read(&a);
        }
        if let Some(a) = read("audio")? {
            r.audio = Audio::read(&a);
        }
        if let Some(a) = read("classes")? {
            r.breeds = breeds(&a);
        }
        if let Some(a) = read("items")? {
            r.items = Items::read(&a);
        }
        if let Some(a) = read("spells")? {
            r.spells = spells(&a);
        }
        if let Some(a) = read("monsters")? {
            r.monsters = Monsters::read(&a);
        }
        if let Some(a) = read("dialog")? {
            r.dialogs = Dialogs::read(&a);
        }
        if let Some(a) = read("emotes")? {
            r.emotes = entries(a.get("EM")).into_iter().map(|(id, v)| (id, text(v, "n"))).collect();
        }
        if let Some(a) = read("jobs")? {
            r.jobs = job_names(&a);
        }
        if let Some(a) = read("skills")? {
            r.skills = skills(&a);
        }
        if let Some(a) = read("effects")? {
            r.effect_texts = entries(a.get("E")).into_iter().map(|(id, v)| (id, text(v, "d"))).collect();
        }
        if let Some(a) = read("fightChallenge")? {
            r.challenges = challenges(&a);
        }
        if let Some(a) = read("crafts")? {
            r.recipes = recipes(&a);
        }
        if let Some(a) = read("interactiveobjects")? {
            r.objects = InteractiveObjects::read(&a);
        }
        if let Some(a) = read("quests")? {
            r.quests = Quests::read(&a);
        }
        if let Some(a) = read("npc")? {
            r.npcs = Npcs::read(&a);
        }
        if let Some(a) = read("shortcuts")? {
            r.shortcuts = Shortcuts::read(&a);
        }
        if let Some(a) = read("kb")? {
            r.knowledge = KnowledgeBase::read(&a);
        }
        if let Some(a) = read("lang")? {
            r.texts = a.data().filter_map(|(k, v)| Some((k.clone(), v.as_text()?.to_owned()))).collect();
        }
        // our own translation over the lang (`traducao_<language>.json`, in the data pack, never in the repository)
        let own = pack.join("idioma").join(format!("traducao_{language}.json"));
        if own.exists() {
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(own)?)
                .map_err(|e| DataError::Format(format!("traducao_{language}.json: {e}")))?;
            r.apply_translation(&v);
        }
        Ok(r)
    }

    /// Puts our own names over the lang ones: `{"itens": {"<id>": "<name>"}, "tipos": {...}, "monstros": {...},
    /// "profissoes": {...}}`.
    /// Ids that the lang does not have are left out; returns how many names changed.
    pub fn apply_translation(&mut self, v: &serde_json::Value) -> usize {
        let pairs = |key: &str| -> Vec<(u32, String)> {
            v.get(key)
                .and_then(|m| m.as_object())
                .map(|m| m.iter().filter_map(|(k, n)| Some((k.parse().ok()?, n.as_str()?.to_owned()))).collect())
                .unwrap_or_default()
        };
        let mut changed = 0;
        for (id, name) in pairs("itens") {
            if let Some(i) = self.items.items.get_mut(&id) {
                i.name = name;
                changed += 1;
            }
        }
        for (id, name) in pairs("tipos") {
            if let Some(k) = self.items.kinds.get_mut(&id) {
                *k = name;
                changed += 1;
            }
        }
        for (id, name) in pairs("monstros") {
            if let Some(m) = self.monsters.monsters.get_mut(&id) {
                m.name = name;
                changed += 1;
            }
        }
        for (id, name) in pairs("profissoes") {
            if let Some(j) = self.jobs.get_mut(&id) {
                *j = name;
                changed += 1;
            }
        }
        changed
    }
}
