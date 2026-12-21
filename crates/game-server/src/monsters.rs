//! Monster groups of the maps: the tables the game server reads from outside the repository (`--monsters DIR`, with
//! `monstros.txt` and `grupos-mapas.txt`, written by a tool outside the repository).
//!
//! - `monstros.txt`, one line per monster and grade: `monster:grade:figure:size:color1:color2:color3:level`, an
//!   optional ninth field `:ia` with the AI number of the grade (see `spec 44`), and an optional tenth field
//!   `:alignment` (spec 46 §6.18). Without the AI the AI is `0`, which means "not ported, keep the current behaviour";
//!   without the alignment it is `-1`, neutral. Colors are hexadecimal, `-1` for none. The size is the scale of the
//!   sprite in percent.
//! - `grupos-mapas.txt`, one line per map: `map:groups:minSize:fixedSize:maxSize:monster,grade|monster,grade`, with an
//!   optional seventh field for the fixed groups, `cell@monster,grade,grade|monster,grade!ms`, the `!ms` being the
//!   respawn time (spec 46 §6.19). A map gets `groups` random groups (none when that is zero or less, or when the map has
//!   no neutral candidate), fewer when its fixed groups count twice against that number; each group's size is drawn from
//!   `minSize` to `maxSize`, and `fixedSize` is not used for random groups.
//! - `grupos-fixos.txt` (optional), one fixed group per line on its real cell: `map:cell:monster,grade,grade|...:ms`
//!   (spec 46 §6.20); it joins the fixed groups of its map.
//!
//! The groups of a map are generated from a fixed seed per map and generation (no clock): monsters drawn from the list
//! of the map, on a walkable cell drawn from the grid, with a direction drawn from the four odd ones (3 on map 11095;
//! spec 41 §21). The
//! group is an actor of kind `-3` (see `retro_protocol::map::ActorKind::MonsterGroup`) with id `-1000`, so it never
//! clashes with an NPC (ids `-1`, `-2`,...). A character that walks next to the group
//! starts a fight with it (see `fight`); the group then leaves the map (`Presence::take_group`).

use crate::maps::MapIndex;
use crate::npcs::Npcs;
use retro_game::grid::Grid;
use retro_protocol::ids::Color;
use retro_protocol::map::Actor;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// Id of the group actor on each map (negative, and below the NPC ids: see the module docs).
pub const GROUP_ID: i64 = -1000;
/// Most NPCs a map may have before its group is left out (the NPC ids go from `-1` down to `-999`).
const MAX_NPCS: usize = 999;
/// Fixed salt of the per-map seed (the map number is mixed in with it).
const SEED: u64 = 0x4D4F_4E53;

/// The salt of the draw of the cell of a group that comes back.
const RESPAWN_CELL_SALT: u64 = 0x5A17;
/// The cell of the dormant bandit group of a map: a free cell, drawn when the group pops (spec 46 §6.19, the bandits).
pub const BANDIT_CELL: i32 = -2;
/// The cell of the dormant boss group of a dungeon with a boss on a drawn room: a free cell, drawn when the group comes on
/// (spec 50 §9).
pub const BOSS_CELL: i32 = -3;
/// Whether a fixed group is dormant (the bandits, the boss of a dungeon): it takes no place from the random groups and
/// waits for the state that wakes it.
fn dormant(cell: i32) -> bool {
    cell == BANDIT_CELL || cell == BOSS_CELL
}
/// Most groups a map gets (ids `GROUP_ID` down to `GROUP_ID - 49`, still below the NPC ids).
const MAX_GROUPS: usize = 50;
/// The alignment the game gives a monster that is neutral: the only one a random group draws (spec 46 §6.18).
pub const NEUTRAL: i32 = -1;
/// Shortest wait, in seconds, before a group whose fight was won comes back in a new composition. The game
/// server draws its wait from 120 000 to 300 000 ms in its source (not a setting; spec 41 §4p).
pub const RESPAWN_MIN_SECS: u64 = 120;
/// Longest wait, in seconds (see `RESPAWN_MIN_SECS`).
pub const RESPAWN_MAX_SECS: u64 = 300;

/// The wait of group `group` of `map` after its fight was won, for the generation fought: a number from
/// `RESPAWN_MIN_SECS` to `RESPAWN_MAX_SECS`, the same every time for the same group.
pub fn respawn_delay(map: u32, group: i64, generation: u32) -> u64 {
    let mut rng = Seeded(
        u64::from(map)
            ^ SEED
            ^ (group as u64).wrapping_mul(0x2545_F491_4F6C_DD1D)
            ^ u64::from(generation).wrapping_mul(0x9E37_79B9_7F4A_7C15),
    );
    RESPAWN_MIN_SECS + rng.below((RESPAWN_MAX_SECS - RESPAWN_MIN_SECS + 1) as usize) as u64
}

/// Id of group `k` of a map (0 is the first): `GROUP_ID`, then one less for each next group.
pub fn group_id(k: usize) -> i64 {
    GROUP_ID - k as i64
}

/// How a monster grade looks in a fight line: its monster id, its grade, the figure and
/// size of its sprite, and its three colors. Empty (the default) for a sheet made by hand, in tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Look {
    pub monster: u32,
    pub grade: u8,
    pub figure: u32,
    pub size: u32,
    pub colors: [String; 3],
}

/// One monster grade of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub figure: u32,
    pub size: u32,
    pub colors: [String; 3],
    pub level: u32,
    /// The AI number of the grade (`monstros.txt`, ninth field); `0` when the table has none.
    pub ia: u8,
    /// The alignment of the monster (`monstros.txt`, tenth field); `NEUTRAL` when the table has none.
    pub align: i32,
}

/// What a monster grade gives when it is beaten (`monstros-recompensas.txt`): its experience and the kamas range of its
/// monster (kept per grade, the same for every grade of the monster). Zero when the file has no line for the grade.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reward {
    pub xp: u64,
    pub kamas_min: u32,
    pub kamas_max: u32,
}

/// The wanted monsters of the board of NPC 606, and the monster 482 of quest 3 (last), as (monster, map, cell): stand-ins
/// for a spawn rule the reference does not have (spec 41 §26). Each map is a field map of Astrub next to the board (its random groups give way to the wanted one,
/// as the game's count of a map with a fixed group does) and the cell is a free one of that map that the character can reach from the entry of the map.
pub const WANTED_STAND_INS: [(u32, u32, i32); 12] = [
    (463, 7444, 397),
    (460, 7445, 397),
    (550, 7461, 393),
    (464, 7463, 364),
    (481, 7457, 438),
    (462, 7458, 397),
    (554, 7609, 397),
    (552, 7610, 397),
    (555, 7608, 397),
    (459, 7474, 397),
    (446, 7464, 393),
    // quest 3, step 32: the monster 482 stands on 7402, the fields map the character crosses to reach step 5
    (482, 7402, 397),
];

/// Milliseconds before a wanted monster of [`WANTED_STAND_INS`] comes back after its fight is won (stand-in).
pub const WANTED_RESPAWN_MS: u64 = 600_000;

/// One drop of a monster grade (`drops.txt`, from the drop table of the game dump): the item model, the action (-1
/// always, -2 once per fight, 1 by the hunter job, 4 by a quest condition, the others need a condition the server does
/// not read yet), the prospection ceil (the drop needs a prospection at least this high), the chance in thousandths of a
/// percent (0.001 % is 1) and the condition: the quest number of action 4, the hunter level of action 1, the side of
/// action 3, the object of action 6, else 0. `list` holds the maps of actions 2 and 7 and the two bounds of the
/// quantity of action 8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropRule {
    pub model: u32,
    pub action: i32,
    pub ceil: u32,
    pub chance: u32,
    pub condition: u32,
    pub list: Vec<u32>,
}

/// The real sheet of one monster grade (`monstros-fichas.txt`): level, life, AP, MP, initiative, the seven resistances
/// (kept, not used yet), the spells of the grade as (spell, level), and what it gives when beaten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    /// How the grade looks in a fight line (a summon's line uses it).
    pub look: Look,
    pub level: u32,
    pub life: i64,
    pub ap: i64,
    pub mp: i64,
    pub initiative: i64,
    pub resistances: [i64; 7],
    /// The optional characteristics `c1..c5` of the sheet (strength, wisdom, intelligence, chance, agility), when given.
    pub characteristics: Option<[i64; 5]>,
    /// The optional damage numbers `i1..i4` of the sheet (damage, percent damage, heals, summons), when given.
    pub numbers: Option<[i64; 4]>,
    pub spells: Vec<(u32, u8)>,
    pub reward: Reward,
    /// The drops of this grade (`drops.txt`); empty when the file has none for it.
    pub drops: Vec<DropRule>,
    /// The AI number of the grade (`monstros.txt`, ninth field); `0` is not ported, the current behaviour.
    pub ia: u8,
}

/// The monsters a map may have: candidates as (monster, grade) pairs, and its fixed groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapMonsters {
    pub map: u32,
    pub groups: i32,
    pub min_size: i32,
    pub fixed_size: i32,
    pub max_size: i32,
    pub candidates: Vec<(u32, u8)>,
    pub fixed: Vec<FixedGroup>,
}

/// A fixed group of a map: its cell (`-1` for a free cell drawn when the group is placed) and its members, each with
/// the grades it can take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedGroup {
    pub cell: i32,
    pub members: Vec<(u32, Vec<u8>)>,
    /// Milliseconds before the group comes back after its fight is won; `None` when the game has no time for it, and
    /// then the group never comes back (spec 41 §21).
    pub respawn_ms: Option<u64>,
}

/// Reads the fixed groups of a map line: `cell@monster,grade,grade|monster,grade!ms;cell@...`, the `!ms` (the respawn
/// time) optional. A group with no `!ms`, and a group on a cell of `-1`, has no respawn time: the game looks the time up
/// by the cell the group stands on, and only a cell that has a row in its table gives one (spec 41 §21). Every grade
/// must have a template. A bad item is an error with its text.
fn fixed_groups(text: &str, templates: &BTreeMap<(u32, u8), Template>) -> Result<Vec<FixedGroup>, String> {
    let mut groups = Vec::new();
    for item in text.split(';').filter(|i| !i.is_empty()) {
        let (cell, rest) = item.split_once('@').ok_or("fixed group is cell@members")?;
        let cell: i32 = cell.parse().map_err(|_| "fixed group cell is not a number".to_string())?;
        let (members, time) = match rest.rsplit_once('!') {
            Some((members, ms)) => {
                (members, Some(ms.parse::<u64>().map_err(|_| "fixed group time is not a whole number".to_string())?))
            }
            None => (rest, None),
        };
        // A group on a free cell (`-1`) is looked up by the cell it is drawn on, which has no row: it never comes back.
        let respawn_ms = if cell == -1 { None } else { time };
        let mut parts = Vec::new();
        for member in members.split('|') {
            let mut numbers = member.split(',');
            let monster: u32 = numbers
                .next()
                .and_then(|m| m.parse().ok())
                .ok_or_else(|| "fixed group member has no monster number".to_string())?;
            let mut grades = Vec::new();
            for grade in numbers {
                let grade: u8 = grade.parse().map_err(|_| "fixed group grade is not a number".to_string())?;
                if !templates.contains_key(&(monster, grade)) {
                    return Err("fixed group grade has no template in monstros.txt".into());
                }
                grades.push(grade);
            }
            if grades.is_empty() {
                return Err("fixed group member has no grade".into());
            }
            parts.push((monster, grades));
        }
        groups.push(FixedGroup { cell, members: parts, respawn_ms });
    }
    Ok(groups)
}

/// The parsed tables: the templates by (monster, grade) and the candidates of each map, in file order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Table {
    pub templates: BTreeMap<(u32, u8), Template>,
    pub maps: Vec<MapMonsters>,
    /// The sheets by (monster, grade); a candidate without a sheet is not placed.
    pub sheets: BTreeMap<(u32, u8), Sheet>,
    /// The aggression distance of each monster that has one (`monstros-agressao.txt`); a monster not in it has none (zero).
    pub aggression: BTreeMap<u32, i32>,
    /// The extra monsters of each map as (monster, chance) (`monstros-extras.txt`, see [`Table::with_catalog`]): a chance of
    /// `-1` is the one group of the map that holds the monster, a chance above zero the percent of each random group.
    pub extras: BTreeMap<u32, Vec<(u32, i64)>>,
    /// The maps that hold the dormant bandit group, as the last of their fixed groups (see [`Table::with_catalog`]).
    pub bandit_maps: Vec<u32>,
    /// The rooms that hold the dormant boss group of a dungeon (spec 50 §9), as the last of their fixed groups.
    pub boss_maps: Vec<u32>,
}

/// The groups the maps can have: the table, and how many groups each map gets.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Monsters {
    table: Table,
    by_map: BTreeMap<u32, Counts>,
}

/// How many groups of each kind a map has: the random ones come first in the group ids, then the fixed ones.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    random: usize,
    fixed: usize,
    /// The guard groups of the factions, after the fixed ones (spec 46 §6.18, P-A1).
    guards: usize,
}

/// One group of a map in one generation: its id, cell, direction, members (monster, grade, sheet) and the actor the
/// clients see.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub id: i64,
    pub cell: i32,
    pub direction: u8,
    pub members: Vec<(u32, u8, Sheet)>,
    pub actor: Actor,
}

impl Group {
    /// The same group standing on `cell` (the cell it came back on, spec 41 §25).
    pub fn moved_to(mut self, cell: i32) -> Group {
        self.cell = cell;
        if let Ok(cell) = u16::try_from(cell) {
            self.actor.set_place(retro_protocol::ids::CellId(cell), self.direction);
        }
        self
    }
}

/// The candidates a random group draws from: the neutral ones, in file order (the game draws no other alignment for
/// a random group, spec 46 §6.18).
fn neutral_candidates(map: &MapMonsters, templates: &BTreeMap<(u32, u8), Template>) -> Vec<(u32, u8)> {
    aligned_candidates(map, templates, NEUTRAL)
}

/// The alignment of the guards of the two factions, in the order the game spawns them: Bontarian, then Brakmarian.
const GUARD_ALIGNMENTS: [i32; 2] = [1, 2];

/// The candidates of a map with the alignment `align`, in file order.
fn aligned_candidates(map: &MapMonsters, templates: &BTreeMap<(u32, u8), Template>, align: i32) -> Vec<(u32, u8)> {
    map.candidates.iter().copied().filter(|key| templates.get(key).is_some_and(|t| t.align == align)).collect()
}

/// The faction guard groups of a map (spec 46 §6.18, P-A1). After the neutral groups the game spawns one group of
/// Bontarian guards and one of Brakmarian guards from the candidates of that alignment, each only while the map is below
/// its group limit (the fixed groups count twice, as for the random ones) and only when the map has such a candidate.
fn guard_alignments(
    map: &MapMonsters,
    templates: &BTreeMap<(u32, u8), Template>,
    random: usize,
    fixed: usize,
) -> Vec<i32> {
    let limit = usize::try_from(map.groups).unwrap_or(0);
    let mut held = random + 2 * fixed;
    let mut guards = Vec::new();
    for align in GUARD_ALIGNMENTS {
        if held >= limit {
            break;
        }
        if !aligned_candidates(map, templates, align).is_empty() {
            guards.push(align);
            held += 1;
        }
    }
    guards
}

/// The fixed groups of a map that are placed: a member keeps the grades that have a sheet, and a member or a group
/// with none left is dropped, as the game leaves out a group with no monster.
fn placed_fixed(map: &MapMonsters, sheets: &BTreeMap<(u32, u8), Sheet>) -> Vec<FixedGroup> {
    map.fixed
        .iter()
        .filter_map(|group| {
            let members: Vec<(u32, Vec<u8>)> = group
                .members
                .iter()
                .filter_map(|(monster, grades)| {
                    let kept: Vec<u8> =
                        grades.iter().copied().filter(|g| sheets.contains_key(&(*monster, *g))).collect();
                    (!kept.is_empty()).then_some((*monster, kept))
                })
                .collect();
            (!members.is_empty()).then_some(FixedGroup { cell: group.cell, members, respawn_ms: group.respawn_ms })
        })
        .collect()
}

/// Random groups of a map: the number of its line, and none for a number of zero or less, for a map without a neutral
/// candidate (the draw is from the neutral candidates only), or when its `fixed` groups count twice against that number
/// (the game adds the fixed groups to its group list and to its fixed list, spec 46 §6.19).
fn random_count(map: &MapMonsters, templates: &BTreeMap<(u32, u8), Template>, fixed: usize) -> usize {
    if map.groups < 1 || 2 * fixed >= map.groups as usize || neutral_candidates(map, templates).is_empty() {
        return 0;
    }
    (map.groups as usize).min(MAX_GROUPS)
}

/// Monsters of a random group, as the game draws them: a number from the minimum to the maximum of the map (both
/// included; zero when the range is empty). A number from 1 to 8 is the size. Any other number gives a size from a
/// normal curve (mean zero, deviation one) cut to -4..4 by drawing again, mapped to 1..9 and rounded.
fn group_size(rng: &mut Seeded, min: i32, max: i32) -> usize {
    let drawn = if max < min { 0 } else { min as i64 + rng.below((max as i64 - min as i64 + 1) as usize) as i64 };
    if (1..=8).contains(&drawn) {
        return drawn as usize;
    }
    let curve = loop {
        let x = rng.normal();
        if (-4.0..=4.0).contains(&x) {
            break x;
        }
    };
    (5.0 + curve).round() as usize
}

fn number<T: std::str::FromStr>(text: &str, what: &str, at: impl Fn(&str) -> String) -> Result<T, String> {
    text.trim().parse().map_err(|_| at(&format!("{what} is not a number")))
}

impl Table {
    /// Reads both tables. Empty lines and lines starting with `#` are skipped; any other line that does not read is
    /// refused with its number. A candidate whose (monster, grade) has no template is refused too.
    pub fn parse(templates: &str, maps: &str) -> Result<Table, String> {
        let mut table = Table::default();
        for (number_of, line) in templates.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("monstros line {}: {msg}", number_of + 1);
            let fields: Vec<&str> = line.split(':').collect();
            let (base, ia, align) = match fields.len() {
                8 => (&fields[..], "0", "-1"),
                9 => (&fields[..8], fields[8], "-1"),
                10 => (&fields[..8], fields[8], fields[9]),
                _ => return Err(at("expected 8 to 10 fields")),
            };
            let [monster, grade, figure, size, c1, c2, c3, level] = base else {
                return Err(at("expected 8 to 10 fields"));
            };
            let ia: u8 = ia.parse().map_err(|_| at("ia is a number up to 255"))?;
            let align: i32 = number(align, "alignment", at)?;
            let monster: u32 = number(monster, "monster", at)?;
            let grade: u8 =
                grade.parse().ok().filter(|g| (1..=12).contains(g)).ok_or_else(|| at("grade is 1 to 12"))?;
            let figure: u32 = number(figure, "figure", at)?;
            let size: u32 = number(size, "size", at)?;
            if size == 0 {
                return Err(at("size is not zero"));
            }
            let colors = [c1, c2, c3].map(|c| Color::from_hex(c).map(|_| c.to_string()));
            let [Some(c1), Some(c2), Some(c3)] = colors else {
                return Err(at("color is not hexadecimal"));
            };
            let level: u32 = number(level, "level", at)?;
            let template = Template { figure, size, colors: [c1, c2, c3], level, ia, align };
            if table.templates.insert((monster, grade), template).is_some() {
                return Err(at("monster and grade given twice"));
            }
        }
        for (number_of, line) in maps.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("grupos-mapas line {}: {msg}", number_of + 1);
            let fields: Vec<&str> = line.split(':').collect();
            let (base, fixed_text) = match fields.len() {
                6 => (&fields[..], None),
                7 => (&fields[..6], Some(fields[6])),
                _ => return Err(at("expected 6 or 7 fields")),
            };
            let [map, groups, min_size, fixed_size, max_size, list] = base[..] else {
                return Err(at("expected 6 or 7 fields"));
            };
            let map: u32 = number(map, "map", at)?;
            let groups: i32 = number(groups, "groups", at)?;
            let min_size: i32 = number(min_size, "minimum size", at)?;
            let fixed_size: i32 = number(fixed_size, "fixed size", at)?;
            let max_size: i32 = number(max_size, "maximum size", at)?;
            let mut candidates = Vec::new();
            for pair in list.split('|').filter(|p| !p.is_empty()) {
                let [monster, grade] = pair.split(',').collect::<Vec<_>>()[..] else {
                    return Err(at("candidate is monster,grade"));
                };
                let monster: u32 = number(monster, "candidate monster", at)?;
                let grade: u8 = number(grade, "candidate grade", at)?;
                if !table.templates.contains_key(&(monster, grade)) {
                    return Err(at("candidate has no template in monstros.txt"));
                }
                candidates.push((monster, grade));
            }
            let fixed = match fixed_text.filter(|t| !t.is_empty()) {
                Some(text) => fixed_groups(text, &table.templates).map_err(|e| at(&e))?,
                None => Vec::new(),
            };
            if candidates.is_empty() && fixed.is_empty() {
                return Err(at("no candidate and no fixed group"));
            }
            table.maps.push(MapMonsters { map, groups, min_size, fixed_size, max_size, candidates, fixed });
        }
        Ok(table)
    }

    /// Reads `monstros.txt` and `grupos-mapas.txt` of `dir`, if a directory is given (an empty table otherwise).
    pub fn load(dir: Option<&Path>) -> Result<Table, String> {
        let Some(dir) = dir else {
            return Ok(Table::default());
        };
        let read = |name: &str| {
            let path = dir.join(name);
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
        };
        let mut table = Table::parse(&read("monstros.txt")?, &read("grupos-mapas.txt")?)?
            .with_sheets(&read("monstros-fichas.txt")?)?;
        // The rewards are optional: without the file the monsters give nothing (the fights say so).
        if let Ok(text) = read("monstros-recompensas.txt") {
            table = table.with_rewards(&text)?;
        }
        // The drops are optional too: without the file the fights give no items.
        if let Ok(text) = read("drops.txt") {
            table = table.with_drops(&text)?;
        }
        // The aggression distances are optional: without the file no group reaches past its own cell.
        if let Ok(text) = read("monstros-agressao.txt") {
            table = table.with_aggression(&text)?;
        }
        // The fixed groups with their real cells are optional: without the file the maps keep the groups they have.
        if let Ok(text) = read("grupos-fixos.txt") {
            table = table.with_fixed_groups(&text)?;
        }
        // The wanted monsters of the board of NPC 606 are in no group of the reference: stand-ins place them (spec 50 T244).
        Ok(table.with_wanted_stand_ins())
    }

    /// Reads `monstros-agressao.txt`: `monster:distance`, the distance (in grid steps, |dx| + |dy|) at which a group with
    /// this monster attacks a character that stops there (spec 41 §27). A bad line is refused with its number.
    pub fn with_aggression(mut self, text: &str) -> Result<Table, String> {
        for (number_of, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("monstros-agressao line {}: {msg}", number_of + 1);
            let [monster, distance] = line.split(':').collect::<Vec<_>>()[..] else {
                return Err(at("needs 2 fields"));
            };
            self.aggression.insert(number(monster, "monster", at)?, number(distance, "distance", at)?);
        }
        Ok(self)
    }

    /// Reads `grupos-fixos.txt`: `map:cell:monster,grade,grade|monster,grade:ms`, one fixed group on its real cell with
    /// its respawn time. The group joins the fixed groups of its map (a map with no line gets one with no random
    /// group); a group already on that cell of that map is replaced. A bad line is refused with its number.
    pub fn with_fixed_groups(mut self, text: &str) -> Result<Table, String> {
        for (number_of, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("grupos-fixos line {}: {msg}", number_of + 1);
            let [map, cell, members, ms] = line.split(':').collect::<Vec<_>>()[..] else {
                return Err(at("needs 4 fields"));
            };
            let map: u32 = number(map, "map", at)?;
            let _: u64 = number(ms, "respawn time", at)?;
            let group = fixed_groups(&format!("{}@{members}!{}", cell.trim(), ms.trim()), &self.templates)
                .map_err(|e| at(&e))?
                .remove(0);
            match self.maps.iter_mut().find(|m| m.map == map) {
                Some(found) => {
                    found.fixed.retain(|g| g.cell != group.cell);
                    found.fixed.push(group);
                }
                None => self.maps.push(MapMonsters {
                    map,
                    groups: 0,
                    min_size: -1,
                    fixed_size: -1,
                    max_size: -1,
                    candidates: Vec::new(),
                    fixed: vec![group],
                }),
            }
        }
        Ok(self)
    }

    /// Places the wanted monsters of the board of NPC 606 that no group of the table holds (spec 41 §26, spec 50 T244).
    /// The reference has no spawn rule for them (no random or fixed group, no script), so each one stands alone on a map
    /// of [`WANTED_STAND_INS`] as a fixed group of grade 1 that comes back [`WANTED_RESPAWN_MS`] after its fight is won.
    /// A monster with no sheet of grade 1 or already in a group is left alone.
    pub fn with_wanted_stand_ins(mut self) -> Table {
        for (monster, map, cell) in WANTED_STAND_INS {
            let held = self.maps.iter().any(|m| {
                m.candidates.iter().any(|(c, _)| *c == monster)
                    || m.fixed.iter().any(|g| g.members.iter().any(|(c, _)| *c == monster))
            });
            if held || !self.sheets.contains_key(&(monster, 1)) {
                continue;
            }
            let group = FixedGroup { cell, members: vec![(monster, vec![1])], respawn_ms: Some(WANTED_RESPAWN_MS) };
            match self.maps.iter_mut().find(|m| m.map == map) {
                Some(found) => found.fixed.push(group),
                None => self.maps.push(MapMonsters {
                    map,
                    groups: 0,
                    min_size: -1,
                    fixed_size: -1,
                    max_size: -1,
                    candidates: Vec::new(),
                    fixed: vec![group],
                }),
            }
        }
        self
    }

    /// Applies the catalog tables that put monsters on the maps (spec 46 §30). `subareas` is the subarea of each map.
    ///
    /// - heroic groups and fixed heroic groups (`grupos-heroicos*.txt`): a fixed group on its cell, its members the grades
    ///   whose level lies in the level range of the row; it never comes back after its fight. The object numbers of a row
    ///   are objects of the one world that wrote them and are not used;
    /// - extra monsters (`monstros-extras.txt`): for each row, one map of its subareas that has random groups and no fixed
    ///   group is drawn (by the monster number), and the first random group of that map holds the monster; a chance above
    ///   zero also gives the monster to each random group of the subarea maps, that percent of the time;
    /// - the bandits (`bandidos.txt`, the last row): a dormant fixed group of all its monsters on each of its maps, last of
    ///   the fixed groups, that `Presence` wakes on one of them (see `crate::bandits`).
    pub fn with_catalog(mut self, catalog: &crate::catalogs::Catalog, subareas: &BTreeMap<u32, u32>) -> Table {
        let heroic = catalog
            .heroic
            .iter()
            .map(|g| (g.map, g.cell, g.group.as_str()))
            .chain(catalog.heroic_fixed.iter().map(|g| (g.map, g.cell, g.group.as_str())));
        for (map, cell, text) in heroic {
            let members: Vec<(u32, Vec<u8>)> = text
                .split(';')
                .filter_map(|part| {
                    let mut f = part.split(',').map(|n| n.parse::<i64>().ok());
                    let (monster, low, high) = (f.next()??, f.next()??, f.next()??);
                    let monster = u32::try_from(monster).ok()?;
                    let grades: Vec<u8> = self
                        .templates
                        .range((monster, 0)..=(monster, u8::MAX))
                        .filter(|(_, t)| (low..=high).contains(&i64::from(t.level)))
                        .map(|(key, _)| key.1)
                        .collect();
                    (!grades.is_empty()).then_some((monster, grades))
                })
                .collect();
            if members.is_empty() || cell < 0 {
                continue;
            }
            let group = FixedGroup { cell, members, respawn_ms: None };
            self.put_fixed(map, group);
        }
        // the maps an extra monster may go to: random groups and no fixed group
        let possible = |table: &Table, wanted: &[i64]| -> Vec<u32> {
            let mut maps: Vec<u32> = table
                .maps
                .iter()
                .filter(|m| m.groups > 0 && m.fixed.is_empty() && !m.candidates.is_empty())
                .filter(|m| subareas.get(&m.map).is_some_and(|a| wanted.contains(&i64::from(*a))))
                .map(|m| m.map)
                .collect();
            maps.sort_unstable();
            maps
        };
        for extra in &catalog.extras {
            let maps = possible(&self, &extra.sub_areas);
            if maps.is_empty() {
                continue;
            }
            let mut rng = Seeded(u64::from(extra.monster) ^ SEED ^ 0xE47A);
            let chosen = maps[rng.below(maps.len())];
            self.extras.entry(chosen).or_default().push((extra.monster, -1));
            if extra.chance > 0 {
                for map in maps {
                    self.extras.entry(map).or_default().push((extra.monster, extra.chance));
                }
            }
        }
        if let Some(row) = catalog.bandits.last() {
            let members: Vec<(u32, Vec<u8>)> = row
                .mobs
                .iter()
                .filter_map(|m| {
                    let monster = u32::try_from(*m).ok()?;
                    let grades: Vec<u8> =
                        self.templates.range((monster, 0)..=(monster, u8::MAX)).map(|(key, _)| key.1).collect();
                    (!grades.is_empty()).then_some((monster, grades))
                })
                .collect();
            if !members.is_empty() {
                for &map in &row.maps {
                    let Ok(map) = u32::try_from(map) else { continue };
                    self.put_fixed(map, FixedGroup { cell: BANDIT_CELL, members: members.clone(), respawn_ms: None });
                    self.bandit_maps.push(map);
                }
            }
        }
        self
    }

    /// Puts the boss a dungeon script spawns on a drawn room (spec 50 §9) as a dormant fixed group on each room of its
    /// list, last of the fixed groups; `Presence` wakes it on one of them. A member keeps the grades that have a template (the
    /// sheets filter it again when the group is placed); a member with none is dropped.
    pub fn with_dungeon_boss(mut self, boss: Option<&crate::dungeons::Boss>) -> Table {
        let Some(boss) = boss else { return self };
        let members: Vec<(u32, Vec<u8>)> = boss
            .members
            .iter()
            .filter_map(|(monster, grades)| {
                let kept: Vec<u8> =
                    grades.iter().copied().filter(|g| self.templates.contains_key(&(*monster, *g))).collect();
                (!kept.is_empty()).then_some((*monster, kept))
            })
            .collect();
        if members.is_empty() {
            return self;
        }
        for &map in &boss.maps {
            self.put_fixed(map, FixedGroup { cell: BOSS_CELL, members: members.clone(), respawn_ms: None });
            self.boss_maps.push(map);
        }
        self
    }

    /// Adds a fixed group to `map` (a map with no line gets one with no random group); a group already on that cell is
    /// replaced.
    fn put_fixed(&mut self, map: u32, group: FixedGroup) {
        match self.maps.iter_mut().find(|m| m.map == map) {
            Some(found) => {
                found.fixed.retain(|g| g.cell != group.cell || group.cell < 0);
                found.fixed.push(group);
            }
            None => self.maps.push(MapMonsters {
                map,
                groups: 0,
                min_size: -1,
                fixed_size: -1,
                max_size: -1,
                candidates: Vec::new(),
                fixed: vec![group],
            }),
        }
    }

    /// Reads `monstros-recompensas.txt`: `monster:grade:xp:kamas-min:kamas-max`, for the grades that have a sheet (a
    /// line of a grade without a sheet is skipped). A bad line is refused with its number.
    pub fn with_rewards(mut self, text: &str) -> Result<Table, String> {
        for (number_of, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("monstros-recompensas line {}: {msg}", number_of + 1);
            let fields: Vec<&str> = line.split(':').collect();
            let [monster, grade, xp, kamas_min, kamas_max] = fields[..] else {
                return Err(at("needs 5 fields"));
            };
            let key = (number(monster, "monster", at)?, number(grade, "grade", at)?);
            let reward = Reward {
                xp: number(xp, "experience", at)?,
                kamas_min: number(kamas_min, "kamas min", at)?,
                kamas_max: number(kamas_max, "kamas max", at)?,
            };
            if reward.kamas_max < reward.kamas_min {
                return Err(at("kamas: max under min"));
            }
            if let Some(sheet) = self.sheets.get_mut(&key) {
                sheet.reward = reward;
            }
        }
        Ok(self)
    }

    /// Reads `drops.txt`: `monster:item:action:condition:ceil:chance-grade1,...,chance-grade5` (chances in percent; the
    /// generator writes it). Each grade 1 to 5 with a sheet and a chance above zero gets the rule. The condition is read
    /// as a number for actions 1, 3, 4 and 6 (0 when it is not one) and as a list of numbers for actions 2, 7 and 8.
    /// A bad line is refused with its number.
    pub fn with_drops(mut self, text: &str) -> Result<Table, String> {
        for (number_of, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("drops line {}: {msg}", number_of + 1);
            let fields: Vec<&str> = line.split(':').collect();
            let [monster, model, action, condition, ceil, chances] = fields[..] else {
                return Err(at("needs 6 fields"));
            };
            let monster: u32 = number(monster, "monster", at)?;
            let model: u32 = number(model, "item", at)?;
            let action: i32 = number(action, "action", at)?;
            let ceil: u32 = number(ceil, "ceil", at)?;
            let condition_text = condition;
            let condition: u32 =
                if matches!(action, 1 | 3 | 4 | 6) { condition.trim().parse().unwrap_or(0) } else { 0 };
            let list: Vec<u32> = if matches!(action, 2 | 7 | 8) {
                condition_text.split(',').filter_map(|n| n.trim().parse().ok()).collect()
            } else {
                Vec::new()
            };
            let chances: Vec<&str> = chances.split(',').collect();
            if chances.len() != 5 {
                return Err(at("five chances, one per grade"));
            }
            for (grade, text) in chances.iter().enumerate() {
                let percent: f64 = number(text, "chance", at)?;
                if !percent.is_finite() || percent < 0.0 {
                    return Err(at("chance under zero"));
                }
                let chance = (percent * 1000.0).round() as u32;
                if chance == 0 {
                    continue;
                }
                if let Some(sheet) = self.sheets.get_mut(&(monster, grade as u8 + 1)) {
                    sheet.drops.push(DropRule { model, action, ceil, chance, condition, list: list.clone() });
                }
            }
        }
        Ok(self)
    }

    /// Reads the sheets of `monstros-fichas.txt`: `monster:grade:level:life:AP:MP:initiative:r1,...,r7:spell@level,...`,
    /// optionally followed by `:c1,...,c5:i1,...,i4` (characteristics and damage numbers, see [`Sheet`]).
    /// Empty lines and lines starting with `#` are skipped; a bad line is refused with its number.
    pub fn with_sheets(mut self, text: &str) -> Result<Table, String> {
        for (number_of, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("monstros-fichas line {}: {msg}", number_of + 1);
            let fields: Vec<&str> = line.split(':').collect();
            let (fields, extra) = match fields.len() {
                9 => (&fields[..], None),
                11 => (&fields[..9], Some((fields[9], fields[10]))),
                _ => return Err(at("needs 9 fields, or 11 with the characteristics and the numbers")),
            };
            let [monster, grade, level, life, ap, mp, initiative, res, spells] = fields else {
                return Err(at("needs 9 fields"));
            };
            let (characteristics, numbers) = match extra {
                None => (None, None),
                Some((c, i)) => {
                    let c: Vec<i64> =
                        c.split(',').map(|v| number(v, "characteristic", at)).collect::<Result<_, _>>()?;
                    let i: Vec<i64> = i.split(',').map(|v| number(v, "number", at)).collect::<Result<_, _>>()?;
                    let (Ok(c), Ok(i)) = (<[i64; 5]>::try_from(c), <[i64; 4]>::try_from(i)) else {
                        return Err(at("needs 5 characteristics and 4 numbers"));
                    };
                    (Some(c), Some(i))
                }
            };
            let monster: u32 = number(monster, "monster", at)?;
            let grade: u8 = number(grade, "grade", at)?;
            let resistances: Vec<i64> =
                res.split(',').map(|r| number(r, "resistance", at)).collect::<Result<_, _>>()?;
            let [r1, r2, r3, r4, r5, r6, r7] = resistances[..] else {
                return Err(at("needs 7 resistances"));
            };
            let mut list = Vec::new();
            for pair in spells.split(',').filter(|p| !p.is_empty()) {
                let Some((spell, spell_level)) = pair.split_once('@') else {
                    return Err(at("spell is spell@level"));
                };
                list.push((number(spell, "spell", at)?, number(spell_level, "spell level", at)?));
            }
            let Some(template) = self.templates.get(&(monster, grade)) else {
                return Err(at("no template in monstros.txt"));
            };
            let look =
                Look { monster, grade, figure: template.figure, size: template.size, colors: template.colors.clone() };
            let sheet = Sheet {
                look,
                level: number(level, "level", at)?,
                life: number(life, "life", at)?,
                ap: number(ap, "AP", at)?,
                mp: number(mp, "MP", at)?,
                initiative: number(initiative, "initiative", at)?,
                resistances: [r1, r2, r3, r4, r5, r6, r7],
                characteristics,
                numbers,
                spells: list,
                reward: Reward::default(),
                drops: Vec::new(),
                ia: self.templates.get(&(monster, grade)).map_or(0, |t| t.ia),
            };
            self.sheets.insert((monster, grade), sheet);
        }
        Ok(self)
    }
}

/// Splitmix64, a fixed generator: the same map always gets the same group.
struct Seeded(u64);

impl Seeded {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 to `n - 1` (`n` is not zero).
    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    /// A number from 0 (included) to 1 (excluded).
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A standard normal number (Box-Muller).
    fn normal(&mut self) -> f64 {
        let u1 = 1.0 - self.unit();
        let u2 = self.unit();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

/// The item of the group, in the field order of the protocol (as `Actor::monster_group` writes it): cell, direction, 0,
/// id, monster list, `-3`, `figure^size` list, grade list, then per monster its colors and `0,0,0,0`.
pub fn group_item(id: i64, cell: i32, direction: u8, members: &[(u32, &Template, u8)]) -> String {
    let ids: Vec<String> = members.iter().map(|m| m.0.to_string()).collect();
    let sprites: Vec<String> = members.iter().map(|m| format!("{}^{}", m.1.figure, m.1.size)).collect();
    let grades: Vec<String> = members.iter().map(|m| m.2.to_string()).collect();
    let mut fields = vec![
        cell.to_string(),
        direction.to_string(),
        "0".to_owned(),
        id.to_string(),
        ids.join(","),
        "-3".to_owned(),
        sprites.join(","),
        grades.join(","),
    ];
    for m in members {
        fields.push(m.1.colors.join(","));
        fields.push("0,0,0,0".to_owned());
    }
    fields.push(String::new());
    fields.join(";")
}

/// Walkable cells of the grid where a group may stand: active, walkable outside fights, not on the edge, not an exit,
/// not an NPC cell.
fn free_cells(grid: &Grid, map: u32, index: &MapIndex, taken: &HashSet<i32>) -> Vec<i32> {
    (0..grid.count() as i32)
        .filter(|&c| {
            grid.cell(c).is_some_and(|g| g.active && g.movement >= 1)
                && !grid.on_edge(c)
                && index.exit(map, c).is_none()
                && !taken.contains(&c)
        })
        .collect()
}

impl Monsters {
    /// Records the groups of each map of the table that is in the index, has a grid and at least one free cell. A map
    /// with NPCs beyond the limit gets no group. Maps outside the pack are left out.
    pub fn place(table: &Table, index: &MapIndex, npcs: &Npcs) -> Monsters {
        let mut by_map = BTreeMap::new();
        for map in &table.maps {
            if npcs.on(map.map).len() > MAX_NPCS {
                continue;
            }
            let Some(grid) = index.grid(map.map) else {
                continue;
            };
            let taken: HashSet<i32> = npcs.on(map.map).iter().filter_map(|a| a.cell()).map(|c| c.0 as i32).collect();
            if free_cells(&grid, map.map, index, &taken).is_empty() {
                continue;
            }
            let fixed = placed_fixed(map, &table.sheets).len();
            // the dormant bandit group is no fixed group of the map: it takes no place from the random ones
            let held = placed_fixed(map, &table.sheets).iter().filter(|g| !dormant(g.cell)).count();
            let random = random_count(map, &table.templates, held);
            let guards = guard_alignments(map, &table.templates, random, held).len();
            let counts = Counts { random, fixed, guards };
            if counts.random + counts.fixed + counts.guards > 0 {
                by_map.insert(map.map, counts);
            }
        }
        Monsters { table: table.clone(), by_map }
    }

    /// Every group of `map` in `generation`, drawn from a fixed seed per (map, generation): the same generation always
    /// gives the same groups, on distinct walkable cells. A later generation is a new composition (the respawn). The
    /// fixed groups are drawn first, as the game places them before any random group (spec 46 §6.19).
    fn generate(&self, map: u32, generation: u32, index: &MapIndex, npcs: &Npcs) -> Vec<Group> {
        let (Some(&counts), Some(pack), Some(grid)) =
            (self.by_map.get(&map), self.table.maps.iter().find(|m| m.map == map), index.grid(map))
        else {
            return Vec::new();
        };
        let taken: HashSet<i32> = npcs.on(map).iter().filter_map(|a| a.cell()).map(|c| c.0 as i32).collect();
        let mut cells = free_cells(&grid, map, index, &taken);
        let mut rng = Seeded(u64::from(map) ^ SEED ^ u64::from(generation).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut groups = Vec::new();
        let pool = neutral_candidates(pack, &self.table.templates);
        for (j, fixed) in placed_fixed(pack, &self.table.sheets).iter().enumerate() {
            let cell = if fixed.cell < 0 {
                if cells.is_empty() {
                    break;
                }
                cells.remove(rng.below(cells.len()))
            } else {
                cells.retain(|c| *c != fixed.cell);
                fixed.cell
            };
            let members: Vec<(u32, &Template, u8, Sheet)> = fixed
                .members
                .iter()
                .filter_map(|(monster, grades)| {
                    let grade = grades[rng.below(grades.len())];
                    let t = self.table.templates.get(&(*monster, grade))?;
                    self.table.sheets.get(&(*monster, grade)).map(|s| (*monster, t, grade, s.clone()))
                })
                .collect();
            let direction = if map == 11095 { 3 } else { (rng.below(4) * 2 + 1) as u8 };
            if members.is_empty() {
                continue;
            }
            let shown: Vec<(u32, &Template, u8)> = members.iter().map(|(m, t, g, _)| (*m, *t, *g)).collect();
            let id = group_id(counts.random + j);
            let actor = Actor::read(&group_item(id, cell, direction, &shown));
            let members = members.into_iter().map(|(m, _, g, s)| (m, g, s)).collect();
            groups.push(Group { id, cell, direction, members, actor });
        }
        for k in 0..counts.random {
            let size = group_size(&mut rng, pack.min_size, pack.max_size);
            let mut members: Vec<(u32, &Template, u8, Sheet)> = (0..size)
                .filter_map(|_| {
                    let (monster, grade) = pool[rng.below(pool.len())];
                    let t = self.table.templates.get(&(monster, grade))?;
                    self.table.sheets.get(&(monster, grade)).map(|s| (monster, t, grade, s.clone()))
                })
                .collect();
            // the extra monsters of the map join the group: the single one in the first group, the others by their chance
            for &(monster, chance) in self.table.extras.get(&map).into_iter().flatten() {
                let hit = if chance < 0 { k == 0 } else { (rng.below(100) as i64) < chance };
                let grades: Vec<u8> = self
                    .table
                    .templates
                    .range((monster, 0)..=(monster, u8::MAX))
                    .map(|(key, _)| key.1)
                    .filter(|g| self.table.sheets.contains_key(&(monster, *g)))
                    .collect();
                if hit && !grades.is_empty() {
                    let grade = grades[rng.below(grades.len())];
                    if let (Some(t), Some(sheet)) =
                        (self.table.templates.get(&(monster, grade)), self.table.sheets.get(&(monster, grade)))
                    {
                        members.push((monster, t, grade, sheet.clone()));
                    }
                }
            }
            if cells.is_empty() {
                break;
            }
            let cell = cells.remove(rng.below(cells.len()));
            let direction = if map == 11095 { 3 } else { (rng.below(4) * 2 + 1) as u8 };
            if members.is_empty() {
                continue;
            }
            let shown: Vec<(u32, &Template, u8)> = members.iter().map(|(m, t, g, _)| (*m, *t, *g)).collect();
            let id = group_id(k);
            let actor = Actor::read(&group_item(id, cell, direction, &shown));
            let members = members.into_iter().map(|(m, _, g, s)| (m, g, s)).collect();
            groups.push(Group { id, cell, direction, members, actor });
        }
        // the guards of the factions come last: one group of each faction the map has candidates for
        let held = placed_fixed(pack, &self.table.sheets).iter().filter(|g| !dormant(g.cell)).count();
        let guards = guard_alignments(pack, &self.table.templates, counts.random, held);
        for (i, align) in guards.into_iter().enumerate() {
            let pool = aligned_candidates(pack, &self.table.templates, align);
            let size = group_size(&mut rng, pack.min_size, pack.max_size);
            let members: Vec<(u32, &Template, u8, Sheet)> = (0..size)
                .filter_map(|_| {
                    let (monster, grade) = pool[rng.below(pool.len())];
                    let t = self.table.templates.get(&(monster, grade))?;
                    self.table.sheets.get(&(monster, grade)).map(|s| (monster, t, grade, s.clone()))
                })
                .collect();
            if cells.is_empty() {
                break;
            }
            let cell = cells.remove(rng.below(cells.len()));
            let direction = if map == 11095 { 3 } else { (rng.below(4) * 2 + 1) as u8 };
            if members.is_empty() {
                continue;
            }
            let shown: Vec<(u32, &Template, u8)> = members.iter().map(|(m, t, g, _)| (*m, *t, *g)).collect();
            let id = group_id(counts.random + counts.fixed + i);
            let actor = Actor::read(&group_item(id, cell, direction, &shown));
            let members = members.into_iter().map(|(m, _, g, s)| (m, g, s)).collect();
            groups.push(Group { id, cell, direction, members, actor });
        }
        groups
    }

    /// The cell a random group `group` of `map` takes when it comes back in `generation` (spec 41 §25): a free cell drawn
    /// now, with every cell in `present` (the groups and characters on the map at this moment) left out as the NPC cells are.
    /// None for a fixed group with a given cell, which comes back on it, and for a map with no free cell.
    pub fn respawn_cell(
        &self,
        map: u32,
        group: i64,
        generation: u32,
        index: &MapIndex,
        npcs: &Npcs,
        present: &[i32],
    ) -> Option<i32> {
        let counts = self.by_map.get(&map).copied()?;
        let k = usize::try_from(GROUP_ID - group).ok()?;
        // A fixed group whose map line leaves the cell to the draw (`-1`) draws it like a random one.
        let drawn = k < counts.random
            || k >= counts.random + counts.fixed
            || self
                .table
                .maps
                .iter()
                .find(|m| m.map == map)
                .and_then(|m| placed_fixed(m, &self.table.sheets).get(k - counts.random).map(|g| g.cell < 0))
                .unwrap_or(false);
        if !drawn {
            return None;
        }
        let grid = index.grid(map)?;
        let mut taken: HashSet<i32> = npcs.on(map).iter().filter_map(|a| a.cell()).map(|c| c.0 as i32).collect();
        taken.extend(present.iter().copied());
        let cells = free_cells(&grid, map, index, &taken);
        if cells.is_empty() {
            return None;
        }
        let mut rng = Seeded(
            u64::from(map)
                ^ SEED
                ^ u64::from(generation).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ (group as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)
                ^ RESPAWN_CELL_SALT,
        );
        Some(cells[rng.below(cells.len())])
    }

    /// The maps that get groups, in order.
    pub fn map_ids(&self) -> Vec<u32> {
        self.by_map.keys().copied().collect()
    }

    /// The group id of the dormant bandit group of `map`, when the map holds one (it is the last of its fixed groups).
    pub fn bandit_group(&self, map: u32) -> Option<i64> {
        let counts = self.by_map.get(&map).copied()?;
        let pack = self.table.maps.iter().find(|m| m.map == map)?;
        let placed = placed_fixed(pack, &self.table.sheets);
        let at = placed.iter().position(|g| g.cell == BANDIT_CELL)?;
        Some(group_id(counts.random + at))
    }

    /// The group id of the dormant boss group of `map`, when the map holds one (it is the last of its fixed groups).
    pub fn boss_group(&self, map: u32) -> Option<i64> {
        let counts = self.by_map.get(&map).copied()?;
        let pack = self.table.maps.iter().find(|m| m.map == map)?;
        let placed = placed_fixed(pack, &self.table.sheets);
        let at = placed.iter().position(|g| g.cell == BOSS_CELL)?;
        Some(group_id(counts.random + at))
    }

    /// The rooms that hold a dormant boss group, in order.
    pub fn boss_maps(&self) -> Vec<u32> {
        let mut maps: Vec<u32> =
            self.table.boss_maps.iter().copied().filter(|m| self.boss_group(*m).is_some()).collect();
        maps.sort_unstable();
        maps.dedup();
        maps
    }

    /// The maps that hold a dormant bandit group, in order.
    pub fn bandit_maps(&self) -> Vec<u32> {
        let mut maps: Vec<u32> =
            self.table.bandit_maps.iter().copied().filter(|m| self.bandit_group(*m).is_some()).collect();
        maps.sort_unstable();
        maps.dedup();
        maps
    }

    /// A group made on request (`SPAWN`): the given monsters with their grades, standing on `cell`, with the group number
    /// `id`. None when none of the members has a template and a sheet.
    pub fn make_group(&self, id: i64, cell: i32, members: &[(u32, u8)]) -> Option<Group> {
        let found: Vec<(u32, &Template, u8, Sheet)> = members
            .iter()
            .filter_map(|&(monster, grade)| {
                let t = self.table.templates.get(&(monster, grade))?;
                self.table.sheets.get(&(monster, grade)).map(|s| (monster, t, grade, s.clone()))
            })
            .collect();
        if found.is_empty() {
            return None;
        }
        let direction = 3;
        let shown: Vec<(u32, &Template, u8)> = found.iter().map(|(m, t, g, _)| (*m, *t, *g)).collect();
        let actor = Actor::read(&group_item(id, cell, direction, &shown));
        let members = found.into_iter().map(|(m, _, g, s)| (m, g, s)).collect();
        Some(Group { id, cell, direction, members, actor })
    }

    /// The maps where an extra monster may come out, with the monster.
    pub fn extra_maps(&self) -> Vec<(u32, u32)> {
        self.table.extras.iter().flat_map(|(map, list)| list.iter().map(|(m, _)| (*map, *m))).collect()
    }

    /// The grades the table has a template and a sheet for, for a monster, from the lowest.
    pub fn grades_of(&self, monster: u32) -> Vec<u8> {
        self.table
            .templates
            .range((monster, 0)..=(monster, u8::MAX))
            .map(|(key, _)| key.1)
            .filter(|g| self.table.sheets.contains_key(&(monster, *g)))
            .collect()
    }

    /// Group `k` of `map` (0 is the first) in `generation`; None when the map has no such group in that generation.
    pub fn group(&self, map: u32, k: usize, generation: u32, index: &MapIndex, npcs: &Npcs) -> Option<Group> {
        let id = group_id(k);
        self.generate(map, generation, index, npcs).into_iter().find(|g| g.id == id)
    }

    /// How far a group reaches: the greatest aggression distance of its monsters (zero when none has one, and then the
    /// group only meets a character standing on its own cell).
    pub fn aggression(&self, group: &Group) -> i32 {
        group
            .members
            .iter()
            .map(|(monster, ..)| self.table.aggression.get(monster).copied().unwrap_or(0))
            .max()
            .unwrap_or(0)
    }

    /// The sheet of one grade of a monster, when the table has it.
    pub fn sheet(&self, monster: u32, grade: u8) -> Option<&Sheet> {
        self.table.sheets.get(&(monster, grade))
    }

    /// How many groups `map` is given (none for a map without one).
    /// The sheets of every grade of the table, for the summons of a fight (effect 181).
    pub fn sheets(&self) -> BTreeMap<(u32, u8), Sheet> {
        self.table.sheets.clone()
    }

    /// How many groups `map` is given: its random groups and its fixed groups (none for a map without any).
    pub fn count(&self, map: u32) -> usize {
        self.by_map.get(&map).map_or(0, |c| c.random + c.fixed + c.guards)
    }

    /// How many seconds group `group` of `map` waits after its fight was won, for the generation fought: a fixed group's
    /// time (spec 46 §6.19), rounded up to whole seconds, or a random group's wait (`respawn_delay`, spec 41 §4p). None
    /// for a fixed group the game has no time for: it never comes back (spec 41 §21).
    pub fn respawn_wait(&self, map: u32, group: i64, generation: u32) -> Option<u64> {
        let counts = self.by_map.get(&map).copied().unwrap_or_default();
        let fixed = match usize::try_from(GROUP_ID - group).ok().and_then(|k| k.checked_sub(counts.random)) {
            Some(j) => self
                .table
                .maps
                .iter()
                .find(|m| m.map == map)
                .and_then(|m| placed_fixed(m, &self.table.sheets).get(j).map(|g| g.respawn_ms)),
            None => None,
        };
        match fixed {
            Some(time) => time.map(|ms| ms.div_ceil(1000)),
            None => Some(respawn_delay(map, group, generation)),
        }
    }

    /// Number of maps that get groups.
    pub fn len(&self) -> usize {
        self.by_map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_map.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_game::grid::GridCell;
    use retro_protocol::ids::CellId;
    use retro_protocol::map::ActorKind;
    use std::collections::HashSet;

    // Invented numbers, not the data of the dump: monsters 9001 (grades 1 and 2) and 9002 (grade 1).
    const TEMPLATES: &str = "# comment\n\n\
        9001:1:7001:100:a1120a:-1:501c1c:3\n\
        9001:2:7001:90:-1:-1:-1:5\n\
        9002:1:7002:120:ffffff:-1:-1:4\n";
    const MAPS: &str = "5001:3:3:-1:8:9001,1|9002,1\n\
        5002:2:1:-1:4:9001,2\n";
    /// Sheets of the templates above (invented): life, AP, MP, initiative, resistances, spells.
    const SHEETS: &str = "9001:1:3:50:6:3:10:1,2,3,4,5,6,7:\n\
        9001:2:5:70:6:3:10:1,2,3,4,5,6,7:\n\
        9002:1:4:60:6:3:5:0,0,0,0,0,0,0:\n";

    /// A map of 15 x 17 cells, all active and walkable outside fights.
    fn grid() -> Grid {
        Grid { width: 15, height: 17, cells: vec![GridCell { active: true, movement: 2, ..Default::default() }; 510] }
    }

    fn index() -> MapIndex {
        let mut index =
            MapIndex::with(&[(5001, "synthetic", "ab"), (5002, "synthetic", "ab"), (5003, "synthetic", "")]);
        index.set_grid(5001, grid());
        index.set_grid(5002, grid());
        index
    }

    /// The wanted monster 463 and its sheet of grade 1 (the numbers of the pack), on a pack with `groups` map lines.
    fn wanted_table(groups: &str) -> Table {
        Table::parse("463:1:7001:100:a1120a:-1:501c1c:3\n", groups)
            .unwrap()
            .with_sheets("463:1:5:50:6:3:10:1,2,3,4,5,6,7:\n")
            .unwrap()
    }

    #[test]
    fn a_wanted_monster_in_no_group_stands_alone_on_its_map_and_comes_back() {
        let map = WANTED_STAND_INS[0].1;
        assert_eq!(WANTED_STAND_INS[0].0, 463);
        let table = wanted_table("").with_wanted_stand_ins();
        assert_eq!(table.maps.len(), 1);
        let mut index = MapIndex::with(&[(map, "synthetic", "ab")]);
        index.set_grid(map, grid());
        let npcs = Npcs::default();
        let monsters = Monsters::place(&table, &index, &npcs);
        assert_eq!(monsters.count(map), 1);
        let group = monsters.group(map, 0, 0, &index, &npcs).expect("the wanted group");
        assert_eq!(group.members.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(), vec![(463, 1)]);
        assert_eq!(monsters.respawn_wait(map, group.id, 0), Some(WANTED_RESPAWN_MS / 1000));
        // it stands on its own cell and comes back on it
        assert_eq!(group.cell, WANTED_STAND_INS[0].2);
        assert_eq!(monsters.respawn_cell(map, group.id, 1, &index, &npcs, &[]), None);
    }

    #[test]
    fn the_monster_of_quest_3_step_32_stands_alone_on_its_fields_map() {
        let (monster, map, cell) = WANTED_STAND_INS[11];
        assert_eq!((monster, map), (482, 7402));
        let table = Table::parse("482:1:7001:100:a1120a:-1:501c1c:3\n", "")
            .unwrap()
            .with_sheets("482:1:35:500:1:1:600:1,2,3,4,5,6,7:\n")
            .unwrap()
            .with_wanted_stand_ins();
        assert_eq!(table.maps.len(), 1);
        let mut index = MapIndex::with(&[(map, "synthetic", "ab")]);
        index.set_grid(map, grid());
        let npcs = Npcs::default();
        let monsters = Monsters::place(&table, &index, &npcs);
        let group = monsters.group(map, 0, 0, &index, &npcs).expect("the group of 482");
        assert_eq!((group.members.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(), group.cell), (vec![(482, 1)], cell));
    }

    #[test]
    fn a_wanted_monster_already_in_a_group_or_with_no_sheet_gets_no_stand_in() {
        // the monster is a candidate of another map: the pack places it, the stand-in does nothing
        let held = wanted_table("5001:1:1:-1:8:463,1\n").with_wanted_stand_ins();
        assert!(held.maps.iter().all(|m| m.map != WANTED_STAND_INS[0].1), "{:?}", held.maps);
        // a fixed group of the pack holds it too
        let fixed = wanted_table("").with_fixed_groups("5001:100:463,1:1000\n").unwrap().with_wanted_stand_ins();
        assert!(fixed.maps.iter().all(|m| m.map != WANTED_STAND_INS[0].1));
        // no sheet of grade 1: nothing to fight
        let bare = Table::parse("463:1:7001:100:a1120a:-1:501c1c:3\n", "").unwrap().with_wanted_stand_ins();
        assert!(bare.maps.is_empty());
    }

    #[test]
    fn the_ai_is_an_optional_ninth_field_and_zero_without_it() {
        let text = "9001:1:7001:100:a1120a:-1:501c1c:3:1\n9001:2:7001:90:-1:-1:-1:5\n";
        let table = Table::parse(text, "").unwrap();
        assert_eq!(table.templates[&(9001, 1)].ia, 1);
        assert_eq!(table.templates[&(9001, 2)].ia, 0, "no ninth field: not ported");
        assert!(Table::parse("9001:1:7001:100:a1120a:-1:501c1c:3:x\n", "").is_err(), "ia is a number");
        assert!(Table::parse("9001:1:7001:100:a1120a:-1:501c1c:3:1:2:3\n", "").is_err(), "eleven fields");
    }

    #[test]
    fn the_alignment_is_an_optional_tenth_field_and_neutral_without_it() {
        let text = "9001:1:7001:100:a1120a:-1:501c1c:3:0:1\n9001:2:7001:90:-1:-1:-1:5:0\n9001:3:7001:90:-1:-1:-1:5\n\
            9001:4:7001:90:-1:-1:-1:5:0:-1\n";
        let table = Table::parse(text, "").unwrap();
        assert_eq!(table.templates[&(9001, 1)].align, 1, "a tenth field is the alignment");
        assert_eq!(table.templates[&(9001, 2)].align, NEUTRAL, "a ninth field alone leaves it neutral");
        assert_eq!(table.templates[&(9001, 3)].align, NEUTRAL, "eight fields: neutral");
        assert_eq!(table.templates[&(9001, 4)].align, NEUTRAL, "-1 is neutral");
        assert!(Table::parse("9001:1:7001:100:a1120a:-1:501c1c:3:0:x\n", "").is_err(), "alignment is a number");
    }

    #[test]
    fn a_random_group_draws_only_the_neutral_candidates_of_its_map() {
        // 9003 is aligned (bonta, 1): the map's random groups take 9001 only, and 9004 alone is aligned, so no group.
        let templates = "9001:1:7001:100:a1120a:-1:501c1c:3\n9003:1:7003:100:a1120a:-1:501c1c:3:0:1\n\
            9004:1:7004:100:a1120a:-1:501c1c:3:0:2\n";
        let sheets = "9001:1:3:50:6:3:10:1,2,3,4,5,6,7:\n9003:1:3:50:6:3:10:1,2,3,4,5,6,7:\n\
            9004:1:3:50:6:3:10:1,2,3,4,5,6,7:\n";
        let maps = "5001:3:3:-1:8:9001,1|9003,1\n5002:2:1:-1:4:9003,1|9004,1\n";
        let table = Table::parse(templates, maps).unwrap().with_sheets(sheets).unwrap();
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        // 5002 has no neutral candidate, but the faction guards of the map (one group each) still come
        assert_eq!((monsters.count(5001), monsters.count(5002)), (3, 2), "no neutral candidate, only the guards");
        for generation in 0..4 {
            for k in 0..3 {
                let group = monsters.group(5001, k, generation, &index(), &Npcs::default()).expect("a group");
                assert!(group.members.iter().all(|(monster, _, _)| *monster == 9001), "only neutral monsters");
            }
        }
    }

    #[test]
    fn a_map_without_neutral_candidates_gets_one_guard_group_of_each_faction_and_the_limit_holds_them() {
        // P-A1: after the neutral groups the game spawns a Bontarian and a Brakmarian guard group, while the map is
        // below its limit. Neutral groups fill the limit first, so they leave no room.
        let templates = "9001:1:7001:100:a1120a:-1:501c1c:3\n9003:1:7003:100:a1120a:-1:501c1c:3:0:1\n\
            9004:1:7004:100:a1120a:-1:501c1c:3:0:2\n";
        let sheets = "9001:1:3:50:6:3:10:1,2,3,4,5,6,7:\n9003:1:3:50:6:3:10:1,2,3,4,5,6,7:\n\
            9004:1:3:50:6:3:10:1,2,3,4,5,6,7:\n";
        let maps = "5001:3:1:-1:3:9003,1|9004,1\n5002:1:1:-1:3:9001,1|9003,1|9004,1\n";
        let table = Table::parse(templates, maps).unwrap().with_sheets(sheets).unwrap();
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        assert_eq!(monsters.count(5001), 2, "one group of each faction");
        let first = monsters.group(5001, 0, 0, &index(), &Npcs::default()).expect("the Bontarian guards");
        let second = monsters.group(5001, 1, 0, &index(), &Npcs::default()).expect("the Brakmarian guards");
        assert!(first.members.iter().all(|(monster, ..)| *monster == 9003), "Bontarian candidates only");
        assert!(second.members.iter().all(|(monster, ..)| *monster == 9004), "Brakmarian candidates only");
        assert_ne!(first.cell, second.cell);
        assert_eq!(monsters.count(5002), 1, "the neutral group takes the one place of the limit");
    }

    #[test]
    fn a_map_gets_its_groups_on_distinct_walkable_cells_with_its_size_range() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap().with_sheets(SHEETS).unwrap();
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        // 5001: three groups of three to eight monsters; 5002: two groups of one to four
        assert_eq!((monsters.len(), monsters.count(5001), monsters.count(5002), monsters.count(5003)), (2, 3, 2, 0));
        let groups: Vec<Group> =
            (0..3).map(|k| monsters.group(5001, k, 0, &index(), &Npcs::default()).expect("a group")).collect();
        let ids: Vec<i64> = groups.iter().map(|g| g.id).collect();
        assert_eq!(ids, vec![GROUP_ID, GROUP_ID - 1, GROUP_ID - 2]);
        let cells: HashSet<i32> = groups.iter().map(|g| g.cell).collect();
        assert_eq!(cells.len(), 3, "no two groups share a cell");
        for g in &groups {
            assert!(grid().cell(g.cell).is_some_and(|c| c.active && c.movement >= 1));
            assert!((3..=8).contains(&g.members.len()), "{} monsters", g.members.len());
            assert_eq!(g.actor.kind(), Some(ActorKind::MonsterGroup));
            assert_eq!(g.actor.cell(), Some(CellId(g.cell as u16)));
        }
        assert!(monsters.group(5001, 3, 0, &index(), &Npcs::default()).is_none(), "no fourth group");
    }

    #[test]
    fn a_map_with_zero_or_negative_groups_has_no_group() {
        let maps = "5001:0:1:-1:8:9001,1\n5002:-1:1:-1:8:9001,2\n";
        let table = Table::parse(TEMPLATES, maps).unwrap().with_sheets(SHEETS).unwrap();
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        assert_eq!((monsters.count(5001), monsters.count(5002), monsters.len()), (0, 0, 0));
        assert!(monsters.group(5001, 0, 0, &index(), &Npcs::default()).is_none());
        assert!(monsters.group(5002, 0, 0, &index(), &Npcs::default()).is_none());
    }

    #[test]
    fn a_random_group_takes_its_size_from_the_range_and_ignores_the_fixed_size() {
        // Range 2 to 3, with a fixed size of 5 that must not be used for a random group.
        let table = Table::parse(TEMPLATES, "5001:1:2:5:3:9001,1|9001,2\n").unwrap().with_sheets(SHEETS).unwrap();
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        let sizes: HashSet<usize> = (0..200)
            .map(|generation| {
                monsters.group(5001, 0, generation, &index(), &Npcs::default()).expect("a group").members.len()
            })
            .collect();
        assert_eq!(sizes, HashSet::from([2, 3]), "only the sizes of the range");
    }

    #[test]
    fn a_random_size_from_one_to_eight_is_the_draw_and_other_draws_use_the_curve() {
        let mut rng = Seeded(7);
        let inside: HashSet<usize> = (0..2000).map(|_| group_size(&mut rng, 1, 8)).collect();
        assert_eq!(inside, (1..=8).collect(), "a range of 1 to 8 gives every size from 1 to 8");
        for (min, max) in [(3, 1), (1, 12), (9, 12)] {
            let sizes: Vec<usize> = (0..2000).map(|_| group_size(&mut rng, min, max)).collect();
            assert!(sizes.iter().all(|s| (1..=9).contains(s)), "{min}..{max} gave {sizes:?}");
        }
        let middle = (0..2000).filter(|_| (4..=6).contains(&group_size(&mut rng, 1, 12))).count();
        assert!(middle > 1000, "the curve puts most sizes in the middle, got {middle} of 2000");
    }

    #[test]
    fn the_respawn_wait_is_between_the_two_bounds_and_the_same_every_time() {
        let mut seen = HashSet::new();
        for map in 1..=40u32 {
            for group in [GROUP_ID, GROUP_ID - 1, GROUP_ID - 7] {
                let wait = respawn_delay(map, group, 0);
                assert!((RESPAWN_MIN_SECS..=RESPAWN_MAX_SECS).contains(&wait), "{wait} out of range");
                assert_eq!(wait, respawn_delay(map, group, 0));
                seen.insert(wait);
            }
        }
        assert!(seen.len() > 20, "the wait is drawn, not fixed");
    }

    #[test]
    fn a_new_generation_is_a_new_composition_that_is_the_same_every_time() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap().with_sheets(SHEETS).unwrap();
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        let (first, again) = (
            monsters.group(5001, 0, 1, &index(), &Npcs::default()),
            monsters.group(5001, 0, 1, &index(), &Npcs::default()),
        );
        assert_eq!(first, again);
        let gen0 = monsters.group(5001, 0, 0, &index(), &Npcs::default()).unwrap();
        assert_eq!(first.unwrap().id, gen0.id);
    }

    #[test]
    fn the_same_table_always_gives_the_same_group() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap().with_sheets(SHEETS).unwrap();
        let first = Monsters::place(&table, &index(), &Npcs::default());
        let second = Monsters::place(&table, &index(), &Npcs::default());
        assert_eq!(first, second);
    }

    #[test]
    fn the_group_actor_has_the_fields_the_client_reads() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap().with_sheets(SHEETS).unwrap();
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        let group = monsters.group(5002, 0, 0, &index(), &Npcs::default()).expect("a group on 5002").actor;
        // 5002 has one candidate: monster 9001 grade 2, figure 7001, size 90
        assert!(group.name().split(',').all(|m| m == "9001"), "{}", group.name());
        let sprites: Vec<_> = group.sprites().iter().map(|s| (s.sprite.0, s.scale)).collect();
        assert!(!sprites.is_empty() && sprites.iter().all(|s| *s == (7001, (90, 90))), "{sprites:?}");
        let grades = group.write().split(';').nth(7).unwrap_or_default().to_owned();
        assert!(!grades.is_empty() && grades.split(',').all(|g| g == "2"), "grade list {grades}");
        let item = group_item(
            GROUP_ID,
            296,
            3,
            &[(9001, &table.templates[&(9001, 1)], 1), (9002, &table.templates[&(9002, 1)], 1)],
        );
        let actor = Actor::read(&item);
        assert_eq!(actor.name(), "9001,9002");
        assert_eq!(actor.kind(), Some(ActorKind::MonsterGroup));
        assert_eq!(actor.direction(), Some(3));
        assert_eq!(actor.cell(), Some(CellId(296)));
        assert_eq!(actor.sprites().len(), 2);
        assert_eq!(
            actor.write(),
            "296;3;0;-1000;9001,9002;-3;7001^100,7002^120;1,1;a1120a,-1,501c1c;0,0,0,0;ffffff,-1,-1;0,0,0,0;"
        );
    }

    #[test]
    fn a_map_without_monsters_has_no_group() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap().with_sheets(SHEETS).unwrap();
        let mut index = index();
        index.set_grid(5003, grid());
        let monsters = Monsters::place(&table, &index, &Npcs::default());
        assert_eq!(monsters.count(5003), 0);
        assert!(monsters.group(5003, 0, 0, &index, &Npcs::default()).is_none());
        assert!(Monsters::default().is_empty());
        assert!(Table::load(None).unwrap().maps.is_empty());
    }

    #[test]
    fn a_map_outside_the_pack_or_without_grid_has_no_group() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap().with_sheets(SHEETS).unwrap();
        let index = MapIndex::with(&[(5002, "synthetic", "ab")]);
        assert!(Monsters::place(&table, &index, &Npcs::default()).is_empty());
    }

    #[test]
    fn a_map_line_may_have_fixed_groups_after_the_candidates_or_without_them() {
        let templates = "9001:1:7001:100:-1:-1:-1:3\n9001:2:7001:100:-1:-1:-1:4\n9002:1:7002:100:-1:-1:-1:4\n";
        let maps = "5001:2:1:-1:3:9001,1|9002,1:295@9001,1,2|9002,1!45000;-1@9002,1!30000\n5002:0:1:-1:8::281@9001,2\n";
        let table = Table::parse(templates, maps).expect("parses");
        let first = &table.maps[0];
        assert_eq!(first.candidates, [(9001, 1), (9002, 1)]);
        assert_eq!(first.fixed.len(), 2);
        assert_eq!(
            first.fixed[0],
            FixedGroup { cell: 295, members: vec![(9001, vec![1, 2]), (9002, vec![1])], respawn_ms: Some(45_000) }
        );
        assert_eq!(
            first.fixed[1],
            FixedGroup { cell: -1, members: vec![(9002, vec![1])], respawn_ms: None },
            "a group on a free cell has no time, whatever its line says"
        );
        let second = &table.maps[1];
        assert!(second.candidates.is_empty());
        assert_eq!(
            second.fixed,
            [FixedGroup { cell: 281, members: vec![(9001, vec![2])], respawn_ms: None }],
            "a line without a time gives no time"
        );
        assert_eq!(second.groups, 0, "the count is kept as the file gives it");
        for bad in [
            "5003:1:1:-1:1:9001,1:295\n",              // fixed group without members
            "5003:1:1:-1:1::295@9001\n",               // fixed member without grade
            "5003:1:1:-1:1::x@9001,1\n",               // cell not a number
            "5003:1:1:-1:1::295@9001,9\n",             // grade 9 has no template
            "5003:1:1:-1:1:9001,1:295@9001,1:extra\n", // eight fields
        ] {
            let err = Table::parse(templates, bad).unwrap_err();
            assert!(err.starts_with("grupos-mapas line 1:"), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn bad_lines_are_refused_with_their_number() {
        let good = "9001:1:7001:100:-1:-1:-1:3\n";
        assert!(Table::parse(good, "").is_ok());
        for bad in [
            "9001:1:7001:100:-1:-1:3\n",       // 7 fields
            "9001:13:7001:100:-1:-1:-1:3\n",   // grade 13
            "9001:1:7001:0:-1:-1:-1:3\n",      // size 0
            "9001:1:7001:100:zz:-1:-1:3\n",    // color not hexadecimal
            "9001:1:7001:100:-1:-1:-1:alto\n", // level not a number
        ] {
            let err = Table::parse(&format!("{good}{bad}"), "").unwrap_err();
            assert!(err.starts_with("monstros line 2:"), "{bad:?} gave {err}");
        }
        assert!(Table::parse(&format!("{good}{good}"), "").unwrap_err().starts_with("monstros line 2:"));
        let table = format!("{good}9002:1:7002:100:-1:-1:-1:4\n");
        for bad in [
            "5001:1:1:-1:1\n",            // 5 fields
            "5001:1:1:-1:1:9001\n",       // candidate without grade
            "5001:1:1:-1:1:9001,9\n",     // grade 9 has no template
            "5001:1:1:-1:1:9001,1|xyz\n", // candidate is not a pair
            "5001:1:1:-1:1:\n",           // empty candidate
            "cinco:1:1:-1:1:9001,1\n",    // map not a number
        ] {
            let err = Table::parse(&table, bad).unwrap_err();
            assert!(err.starts_with("grupos-mapas line 1:"), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn sheets_give_the_real_life_ap_mp_and_spells_of_each_grade_and_bad_ones_are_refused() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap().with_sheets(SHEETS).unwrap();
        let sheet = &table.sheets[&(9001, 1)];
        assert_eq!((sheet.level, sheet.life, sheet.ap, sheet.mp, sheet.initiative), (3, 50, 6, 3, 10));
        assert_eq!(sheet.resistances, [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(table.sheets[&(9002, 1)].initiative, 5);
        let with_spells =
            Table::parse(TEMPLATES, MAPS).unwrap().with_sheets("9001:1:3:50:6:3:10:0,0,0,0,0,0,0:7@2,8@1\n");
        assert_eq!(with_spells.unwrap().sheets[&(9001, 1)].spells, vec![(7, 2), (8, 1)]);
        let base = Table::parse(TEMPLATES, MAPS).unwrap();
        for bad in [
            "9001:1:3:50:6:3:10:1,2,3,4,5,6:\n",
            "9001:1:3:50:6:3:10:1,2,3,4,5,6,7:7\n",
            "9001:1:3:x:6:3:10:1,2,3,4,5,6,7:\n",
            "9003:1:3:50:6:3:10:1,2,3,4,5,6,7:\n",
        ] {
            let err = base.clone().with_sheets(bad).unwrap_err();
            assert!(err.starts_with("monstros-fichas line 1:"), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn a_sheet_with_characteristics_and_numbers_puts_them_in_the_grade_stats() {
        use crate::formulas::FightStats;
        let line = "9001:1:3:50:6:3:10:1,2,3,4,5,6,7:7@2:10,20,30,40,50:1,2,3,4\n";
        let table = Table::parse(TEMPLATES, MAPS).unwrap().with_sheets(line).unwrap();
        let sheet = &table.sheets[&(9001, 1)];
        assert_eq!(sheet.characteristics, Some([10, 20, 30, 40, 50]));
        assert_eq!(sheet.numbers, Some([1, 2, 3, 4]));
        let stats = FightStats::of_monster_grade(&sheet.resistances, sheet.characteristics, sheet.numbers);
        // strength 118, intelligence 126, chance 123, agility 119; damage 121, percent 138, heals 178, summons 182
        assert_eq!([stats.get(118), stats.get(126), stats.get(123), stats.get(119)], [10, 30, 40, 50]);
        assert_eq!([stats.get(121), stats.get(138), stats.get(178), stats.get(182)], [1, 2, 3, 4]);
        // wisdom 124 is overwritten by the AP dodge (sixth resistance, 6) times 3, whatever the characteristic says
        assert_eq!(stats.get(124), 18);
        assert_eq!(stats.get(160), 6);
    }

    #[test]
    fn a_sheet_without_the_two_fields_has_no_characteristics_but_keeps_the_wisdom_rule() {
        use crate::formulas::FightStats;
        let table = Table::parse(TEMPLATES, MAPS).unwrap().with_sheets(SHEETS).unwrap();
        let sheet = &table.sheets[&(9001, 1)];
        assert_eq!((sheet.characteristics, sheet.numbers), (None, None));
        let stats = FightStats::of_monster_grade(&sheet.resistances, sheet.characteristics, sheet.numbers);
        assert_eq!([stats.get(118), stats.get(121), stats.get(178), stats.get(182)], [0, 0, 0, 0]);
        assert_eq!(stats.get(124), 18);
    }

    #[test]
    fn bad_characteristics_and_numbers_are_refused_with_their_line() {
        let base = Table::parse(TEMPLATES, MAPS).unwrap();
        for bad in [
            "9001:1:3:50:6:3:10:1,2,3,4,5,6,7::10,20,30,40:1,2,3,4\n",
            "9001:1:3:50:6:3:10:1,2,3,4,5,6,7::10,20,30,40,50:1,2,3\n",
            "9001:1:3:50:6:3:10:1,2,3,4,5,6,7::10,20,30,40,50\n",
            "9001:1:3:50:6:3:10:1,2,3,4,5,6,7::10,20,30,40,50:1,2,3,x\n",
        ] {
            let err = base.clone().with_sheets(bad).unwrap_err();
            assert!(err.starts_with("monstros-fichas line 1:"), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn drops_go_to_the_grades_with_a_chance_and_bad_lines_are_refused() {
        // invented monster 9001 with grades 1 and 2 (no sheet for grade 3)
        let sheet = |grade: u8| (9001u32, grade);
        let mut table = Table::default();
        for grade in [1u8, 2] {
            let (m, g) = sheet(grade);
            table.sheets.insert(
                (m, g),
                Sheet {
                    look: Look::default(),
                    level: 3,
                    life: 10,
                    ap: 6,
                    mp: 3,
                    initiative: 1,
                    resistances: [0; 7],
                    characteristics: None,
                    numbers: None,
                    spells: Vec::new(),
                    reward: Reward::default(),
                    drops: Vec::new(),
                    ia: 0,
                },
            );
        }
        let text = "# comment\n9001:9101:-1::100:0.001,0,0.5,0,0\n9001:9102:-2::120:0.002,0.002,0.002,0.002,0.002\n";
        let table = table.with_drops(text).unwrap();
        let grade1 = &table.sheets[&(9001, 1)].drops;
        assert_eq!(
            grade1,
            &vec![
                DropRule { model: 9101, action: -1, ceil: 100, chance: 1, condition: 0, list: Vec::new() },
                DropRule { model: 9102, action: -2, ceil: 120, chance: 2, condition: 0, list: Vec::new() },
            ]
        );
        // grade 2: chance 0 is no rule, the 0.5 of grade 3 has no sheet
        assert_eq!(
            table.sheets[&(9001, 2)].drops,
            vec![DropRule { model: 9102, action: -2, ceil: 120, chance: 2, condition: 0, list: Vec::new() }]
        );
        for bad in [
            "9001:9101:-1::100:1,2,3",
            "9001:9101:-1::100:x,0,0,0,0",
            "9001:9101:-1:100",
            "9001:9101:-1::100:-1,0,0,0,0",
        ] {
            let err = Table::default().with_drops(bad).unwrap_err();
            assert!(err.starts_with("drops line 1:"), "{bad:?} gave {err}");
        }
    }

    /// Sheets for the fixed-group tests (invented): monster 9001 has grades 1 and 2, 9002 grade 1.
    const FIXED_SHEETS: &str = "9001:1:3:50:6:3:10:1,2,3,4,5,6,7:\n9001:2:5:70:6:3:10:1,2,3,4,5,6,7:\n\
        9002:1:4:60:6:3:5:0,0,0,0,0,0,0:\n";

    fn placed(maps: &str, groups_text: &str) -> Monsters {
        let table = Table::parse(groups_text, maps).unwrap().with_sheets(FIXED_SHEETS).unwrap();
        Monsters::place(&table, &index(), &Npcs::default())
    }

    #[test]
    fn a_group_reaches_as_far_as_its_most_aggressive_monster() {
        let maps = "5001:3:3:-1:8:9002,1:120@9001,1,2|9002,1!45000\n";
        let table = Table::parse(FIXED_TEMPLATES, maps)
            .unwrap()
            .with_sheets(FIXED_SHEETS)
            .unwrap()
            .with_aggression("# monster:distance\n9002:3\n9003:1\n")
            .unwrap();
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        let fixed = monsters.group(5001, 3, 0, &index(), &Npcs::default()).expect("the fixed group");
        assert_eq!(monsters.aggression(&fixed), 3, "9001 has none, 9002 reaches three cells");
        let quiet = placed(maps, FIXED_TEMPLATES).group(5001, 3, 0, &index(), &Npcs::default()).unwrap();
        assert_eq!(placed(maps, FIXED_TEMPLATES).aggression(&quiet), 0, "no table: the cell of the group only");
        for bad in ["9002\n", "9002:x\n", "x:1\n", "9002:1:2\n"] {
            assert!(Table::default().with_aggression(bad).is_err(), "{bad:?}");
        }
    }

    const FIXED_TEMPLATES: &str =
        "9001:1:7001:100:a1120a:-1:501c1c:3\n9001:2:7001:90:-1:-1:-1:5\n9002:1:7002:120:ffffff:-1:-1:4\n";

    #[test]
    fn a_fixed_group_stands_on_its_cell_and_draws_a_grade_per_monster() {
        // Map 5001 has three random groups; its fixed group is on cell 120, 9001 with grades 1 or 2, 9002 with grade 1.
        let maps = "5001:3:3:-1:8:9002,1:120@9001,1,2|9002,1!45000\n";
        let monsters = placed(maps, FIXED_TEMPLATES);
        assert_eq!(monsters.count(5001), 4, "three random groups and the fixed one");
        let mut grades_seen = HashSet::new();
        for generation in 0..40 {
            let fixed = monsters.group(5001, 3, generation, &index(), &Npcs::default()).expect("the fixed group");
            assert_eq!(fixed.cell, 120);
            assert_eq!(fixed.id, group_id(3));
            assert_eq!(fixed.members.len(), 2);
            assert_eq!((fixed.members[0].0, fixed.members[1].0), (9001, 9002));
            assert_eq!(fixed.members[1].1, 1, "9002 has only grade 1");
            grades_seen.insert(fixed.members[0].1);
        }
        assert_eq!(grades_seen, HashSet::from([1, 2]), "9001 takes either grade, over the generations");
        assert_eq!(monsters.respawn_wait(5001, group_id(3), 0), Some(45), "45 000 ms, rounded up to seconds");
    }

    #[test]
    fn the_real_pack_dungeon_rooms_have_only_their_script_group() {
        // A room whose script places a group gets that group only: the extra table's group on another cell was a
        // second way through the room (spec 50).
        let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
        let dir = std::path::Path::new(&pack).join("servidor");
        let Ok(table) = Table::load(Some(&dir)) else { return };
        for (map, cell) in [(8965, 225), (10109, 237), (9879, 322)] {
            let line = table.maps.iter().find(|m| m.map == map).expect("the room has monsters");
            let cells: Vec<i32> = line.fixed.iter().map(|g| g.cell).collect();
            assert_eq!(cells, vec![cell], "room {map}");
        }
    }

    #[test]
    fn fixed_group_lines_join_their_map_on_their_real_cell_with_their_time() {
        let table = Table::parse(FIXED_TEMPLATES, "5001:3:3:-1:8:9002,1:120@9001,1\n").unwrap();
        let text = "# header\n5001:120:9002,1|9001,1,2:45000\n5001:121:9002,1:30000\n5002:200:9001,2:600000\n";
        let table = table.with_fixed_groups(text).unwrap();
        assert_eq!(table.maps.len(), 2, "map 5002 had no line");
        let first = &table.maps[0];
        assert_eq!(first.fixed.len(), 2, "cell 120 is replaced, cell 121 is added");
        assert_eq!(first.fixed[1], FixedGroup { cell: 121, members: vec![(9002, vec![1])], respawn_ms: Some(30_000) });
        assert_eq!(first.fixed[0].respawn_ms, Some(45_000));
        let second = &table.maps[1];
        assert_eq!((second.groups, second.candidates.len()), (0, 0));
        assert_eq!(second.fixed, [FixedGroup { cell: 200, members: vec![(9001, vec![2])], respawn_ms: Some(600_000) }]);
        for bad in
            ["5001:120:9002,1\n", "5001:x:9002,1:1\n", "5001:120:9002,7:1\n", "5001:120:9002,1:x\n", "x:1:9002,1:1\n"]
        {
            let err = Table::default().with_fixed_groups(bad).unwrap_err();
            assert!(err.starts_with("grupos-fixos line 1:"), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn a_fixed_group_with_no_cell_takes_a_free_one_and_never_comes_back() {
        // The game looks the time up by the drawn cell, which has no row: the group stays gone, even with a `!` time.
        for maps in ["5002:0:1:-1:8:9002,1:-1@9002,1\n", "5002:0:1:-1:8:9002,1:-1@9002,1!30000\n"] {
            let monsters = placed(maps, FIXED_TEMPLATES);
            assert_eq!(monsters.count(5002), 1, "no random group, one fixed group");
            let group = monsters.group(5002, 0, 0, &index(), &Npcs::default()).expect("the fixed group");
            assert!(grid().cell(group.cell).is_some_and(|c| c.active && c.movement >= 1), "a walkable cell");
            assert!(!grid().on_edge(group.cell));
            assert_eq!(monsters.respawn_wait(5002, group_id(0), 0), None, "no time: never back");
        }
    }

    #[test]
    fn a_fixed_group_on_a_cell_with_no_time_never_comes_back_and_one_with_a_time_does() {
        let no_time = placed("5001:3:3:-1:8:9002,1:120@9002,1\n", FIXED_TEMPLATES);
        assert_eq!(no_time.respawn_wait(5001, group_id(3), 0), None, "a line with no `!` gives no time");
        let timed = placed("5001:3:3:-1:8:9002,1:120@9002,1!30000\n", FIXED_TEMPLATES);
        assert_eq!(timed.respawn_wait(5001, group_id(3), 0), Some(30), "its own time");
    }

    #[test]
    fn a_fixed_group_counts_twice_against_the_group_limit_of_its_map() {
        // One fixed group against a limit of 3: 2 < 3, so the three random groups come. Two fixed groups: 4 >= 3, so none.
        let one = placed("5001:3:3:-1:8:9002,1:120@9002,1\n", FIXED_TEMPLATES);
        assert_eq!(one.count(5001), 4);
        let two = placed("5001:3:3:-1:8:9002,1:120@9002,1;130@9002,1\n", FIXED_TEMPLATES);
        assert_eq!(two.count(5001), 2, "only the two fixed groups");
        assert!(two.group(5001, 2, 0, &index(), &Npcs::default()).is_none());
        let fixed_only = placed("5001:3:3:-1:8:9002,1:120@9002,1;130@9002,1\n", FIXED_TEMPLATES);
        assert_eq!(fixed_only.group(5001, 1, 0, &index(), &Npcs::default()).map(|g| g.cell), Some(130));
    }

    #[test]
    fn random_groups_keep_clear_of_the_cell_of_a_fixed_group() {
        let maps = "5001:3:3:-1:8:9002,1:120@9002,1\n";
        let monsters = placed(maps, FIXED_TEMPLATES);
        let cells: HashSet<i32> =
            (0..4).map(|k| monsters.group(5001, k, 0, &index(), &Npcs::default()).unwrap().cell).collect();
        assert_eq!(cells.len(), 4, "no two groups share a cell, the fixed one included");
    }

    #[test]
    fn two_fixed_groups_on_one_cell_both_stay_and_random_groups_keep_off_it() {
        // The game does not check a group on a given cell against the others: both fixed groups stand on 120. A random
        // group takes a free cell, so none of the five is on 120 nor on another random group's cell.
        let monsters = placed("5001:5:3:-1:8:9002,1:120@9002,1;120@9002,1\n", FIXED_TEMPLATES);
        assert_eq!(monsters.count(5001), 7, "five random groups and the two fixed ones");
        for k in [5, 6] {
            assert_eq!(monsters.group(5001, k, 0, &index(), &Npcs::default()).map(|g| g.cell), Some(120));
        }
        let random: Vec<i32> =
            (0..5).map(|k| monsters.group(5001, k, 0, &index(), &Npcs::default()).unwrap().cell).collect();
        assert!(random.iter().all(|c| *c != 120), "no random group on the cell of the fixed ones");
        assert_eq!(random.iter().collect::<HashSet<_>>().len(), 5, "random groups on distinct cells");
    }

    #[test]
    fn a_random_group_faces_an_odd_direction_and_map_11095_always_faces_3() {
        let table = Table::parse(FIXED_TEMPLATES, "5001:6:3:-1:8:9002,1\n11095:6:3:-1:8:9002,1\n")
            .unwrap()
            .with_sheets(FIXED_SHEETS)
            .unwrap();
        let mut index = MapIndex::with(&[(5001, "synthetic", "ab"), (11095, "synthetic", "ab")]);
        index.set_grid(5001, grid());
        index.set_grid(11095, grid());
        let monsters = Monsters::place(&table, &index, &Npcs::default());
        let mut seen = HashSet::new();
        for generation in 0..20 {
            for k in 0..6 {
                let group = monsters.group(5001, k, generation, &index, &Npcs::default()).expect("a random group");
                assert!(group.direction % 2 == 1 && group.direction <= 7, "odd, from 1 to 7: {}", group.direction);
                seen.insert(group.direction);
                let on_11095 = monsters.group(11095, k, generation, &index, &Npcs::default()).expect("a group");
                assert_eq!(on_11095.direction, 3, "the game gives map 11095 the direction 3");
            }
        }
        assert_eq!(seen, HashSet::from([1, 3, 5, 7]), "all four odd directions come up");
    }

    #[test]
    fn a_random_group_wait_is_still_the_random_wait_and_a_bad_time_is_an_error() {
        let monsters = placed("5001:3:3:-1:8:9002,1:120@9002,1!30000\n", FIXED_TEMPLATES);
        assert_eq!(monsters.respawn_wait(5001, group_id(0), 0), Some(respawn_delay(5001, group_id(0), 0)));
        assert_eq!(monsters.respawn_wait(5001, group_id(3), 0), Some(30));
        assert!(Table::parse(FIXED_TEMPLATES, "5001:3:3:-1:8:9002,1:120@9002,1!x\n").is_err());
    }

    /// A grid with only four walkable cells inside, so that groups crowd it.
    fn small_index() -> MapIndex {
        let mut cells = vec![GridCell { active: false, movement: 0, ..Default::default() }; 510];
        for c in [120, 121, 122, 123] {
            cells[c] = GridCell { active: true, movement: 2, ..Default::default() };
        }
        let mut index = MapIndex::with(&[(5001, "synthetic", "ab")]);
        index.set_grid(5001, Grid { width: 15, height: 17, cells });
        index
    }

    #[test]
    fn a_group_that_comes_back_draws_a_free_cell_without_the_cells_of_the_groups_present() {
        let table = Table::parse(FIXED_TEMPLATES, "5001:3:3:-1:8:9002,1\n").unwrap().with_sheets(FIXED_SHEETS).unwrap();
        let (index, npcs) = (small_index(), Npcs::default());
        let monsters = Monsters::place(&table, &index, &npcs);
        assert_eq!(monsters.count(5001), 3);
        let mut moved_from_regeneration = 0;
        for generation in 1..40 {
            let others: Vec<i32> = (1..3).map(|k| monsters.group(5001, k, 0, &index, &npcs).unwrap().cell).collect();
            let cell = monsters
                .respawn_cell(5001, group_id(0), generation, &index, &npcs, &others)
                .expect("two free cells are left");
            assert!(!others.contains(&cell), "generation {generation}: {cell} is a cell of a group present");
            assert!([120, 121, 122, 123].contains(&cell));
            assert_eq!(monsters.respawn_cell(5001, group_id(0), generation, &index, &npcs, &others), Some(cell));
            // the regeneration of the whole map, which the old rule used, may land on a group present
            let regenerated = monsters.group(5001, 0, generation, &index, &npcs).unwrap().cell;
            if others.contains(&regenerated) {
                moved_from_regeneration += 1;
            }
        }
        assert!(moved_from_regeneration > 0, "the old rule did land on a group present in some generation");
    }

    #[test]
    fn only_a_random_group_draws_a_cell_when_it_comes_back_and_a_full_map_gives_none() {
        let maps = "5001:3:3:-1:8:9002,1:120@9002,1\n";
        let monsters = placed(maps, FIXED_TEMPLATES);
        let (index, npcs) = (index(), Npcs::default());
        assert!(monsters.respawn_cell(5001, group_id(0), 1, &index, &npcs, &[]).is_some(), "the random group");
        assert_eq!(monsters.respawn_cell(5001, group_id(3), 1, &index, &npcs, &[]), None, "the fixed group");
        assert_eq!(monsters.respawn_cell(5001, group_id(0), 1, &small_index(), &npcs, &[120, 121, 122, 123]), None);
        let moved = monsters.group(5001, 0, 1, &index, &npcs).unwrap().moved_to(130);
        assert_eq!((moved.cell, moved.actor.cell()), (130, Some(retro_protocol::ids::CellId(130))));
    }

    /// Monster 9003 (level 6), only in the catalog tests: no random group draws it.
    const CATALOG_TEMPLATES: &str = "9001:1:7001:100:a1120a:-1:501c1c:3\n9001:2:7001:90:-1:-1:-1:5\n\
        9002:1:7002:120:ffffff:-1:-1:4\n9003:1:7003:100:ffffff:-1:-1:6\n";
    const CATALOG_SHEETS: &str = "9001:1:3:50:6:3:10:1,2,3,4,5,6,7:\n9001:2:5:70:6:3:10:1,2,3,4,5,6,7:\n\
        9002:1:4:60:6:3:5:0,0,0,0,0,0,0:\n9003:1:6:80:6:3:5:0,0,0,0,0,0,0:\n";

    fn with_catalog(maps: &str, catalog: &crate::catalogs::Catalog) -> Monsters {
        let subareas = BTreeMap::from([(5001, 33), (5002, 33)]);
        let table = Table::parse(CATALOG_TEMPLATES, maps)
            .unwrap()
            .with_sheets(CATALOG_SHEETS)
            .unwrap()
            .with_catalog(catalog, &subareas);
        Monsters::place(&table, &index(), &Npcs::default())
    }

    #[test]
    fn heroic_groups_stand_on_their_cells_with_the_grades_of_their_levels() {
        use crate::catalogs::{parse_heroic, parse_heroic_fixed, Catalog};
        let catalog = Catalog {
            heroic: parse_heroic("1:5001:100:9001,3,3;9002,4,4:7:2\n").unwrap(),
            heroic_fixed: parse_heroic_fixed("5001:101:9001,5,5:7\n").unwrap(),
            ..Catalog::default()
        };
        let monsters = with_catalog("5001:3:3:-1:8:9001,1|9002,1\n", &catalog);
        // two fixed groups count twice each against the three of the map: no random group is left
        assert_eq!(monsters.count(5001), 2);
        let groups: Vec<Group> =
            (0..2).map(|k| monsters.group(5001, k, 0, &index(), &Npcs::default()).unwrap()).collect();
        assert_eq!(groups[0].cell, 100);
        assert_eq!(groups[0].members.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(), vec![(9001, 1), (9002, 1)]);
        assert_eq!(groups[1].cell, 101);
        assert_eq!(
            groups[1].members.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(),
            vec![(9001, 2)],
            "level 5 is grade 2"
        );
        assert_eq!(monsters.respawn_wait(5001, group_id(0), 0), None, "a heroic group does not come back");
    }

    #[test]
    fn an_extra_monster_joins_one_map_of_its_subareas_and_a_chance_gives_it_to_the_others() {
        use crate::catalogs::{parse_extras, Catalog};
        let maps = "5001:3:3:-1:8:9001,1|9002,1\n5002:2:1:-1:4:9001,2\n";
        let has = |monsters: &Monsters, map: u32, generation: u32| {
            (0..monsters.count(map)).any(|k| {
                monsters
                    .group(map, k, generation, &index(), &Npcs::default())
                    .unwrap()
                    .members
                    .iter()
                    .any(|m| m.0 == 9003)
            })
        };
        // the single one (chance -1): exactly one of the two maps of subarea 33 holds it, in every generation
        let single = Catalog { extras: parse_extras("9003::33:-1\n").unwrap(), ..Catalog::default() };
        let monsters = with_catalog(maps, &single);
        for generation in 0..4 {
            assert_ne!(has(&monsters, 5001, generation), has(&monsters, 5002, generation), "one map only");
        }
        // a subarea no map is in: nothing changes
        let far = Catalog { extras: parse_extras("9003::99:-1\n").unwrap(), ..Catalog::default() };
        assert!(!has(&with_catalog(maps, &far), 5001, 0) && !has(&with_catalog(maps, &far), 5002, 0));
        // a chance of 100: every random group of both maps has it
        let sure = Catalog { extras: parse_extras("9003::33:100\n").unwrap(), ..Catalog::default() };
        let monsters = with_catalog(maps, &sure);
        for map in [5001, 5002] {
            for k in 0..monsters.count(map) {
                let group = monsters.group(map, k, 0, &index(), &Npcs::default()).unwrap();
                assert!(group.members.iter().any(|m| m.0 == 9003), "map {map} group {k}");
            }
        }
    }

    #[test]
    fn the_bandit_group_is_the_last_fixed_group_of_each_of_its_maps_and_takes_no_place_from_the_random_ones() {
        use crate::catalogs::{parse_bandits, Catalog};
        let catalog = Catalog { bandits: parse_bandits("9001,9002:5001,5002,5003:0\n").unwrap(), ..Catalog::default() };
        let monsters = with_catalog("5001:3:3:-1:8:9001,1|9002,1\n5002:2:1:-1:4:9001,2\n", &catalog);
        // 5003 has no grid: no group; 5001 and 5002 keep their random groups and add the dormant one
        assert_eq!(monsters.bandit_maps(), vec![5001, 5002]);
        assert_eq!((monsters.count(5001), monsters.count(5002)), (4, 3));
        assert_eq!((monsters.bandit_group(5001), monsters.bandit_group(5002)), (Some(group_id(3)), Some(group_id(2))));
        let bandit = monsters.group(5001, 3, 1, &index(), &Npcs::default()).expect("the bandit group");
        assert_eq!(bandit.members.iter().map(|m| m.0).collect::<Vec<_>>(), vec![9001, 9002]);
        assert_eq!(monsters.respawn_wait(5001, group_id(3), 0), None, "only the bandit clock wakes it");
        assert!(
            monsters.respawn_cell(5001, group_id(3), 1, &index(), &Npcs::default(), &[]).is_some(),
            "a free cell is drawn"
        );
    }

    #[test]
    fn the_bandit_group_sleeps_pops_once_on_one_map_and_waits_six_to_eighteen_hours_after_a_pop() {
        use crate::catalogs::{parse_bandits, Catalog};
        use crate::presence::Presence;
        let catalog = Catalog { bandits: parse_bandits("9001,9002:5001,5002:0\n").unwrap(), ..Catalog::default() };
        let monsters = with_catalog("5001:3:3:-1:8:9001,1|9002,1\n5002:2:1:-1:4:9001,2\n", &catalog);
        let mut presence = Presence::default();
        presence.catalog = catalog;
        presence.arm_bandits(&monsters);
        let slots = [(5001, group_id(3)), (5002, group_id(2))];
        assert!(slots.iter().all(|&(map, group)| presence.group_hidden(map, group)), "asleep on both maps");
        // never popped: it pops at once, on one of its maps, and that group is on its map now in a new generation
        let (map, group) = presence.bandit_pop(1_000, &monsters).expect("it pops");
        assert!(slots.contains(&(map, group)));
        assert!(!presence.group_hidden(map, group));
        assert_eq!(presence.group_generation(map, group), 1);
        let other = slots.iter().find(|s| s.0 != map).unwrap();
        assert!(presence.group_hidden(other.0, other.1), "the other map's slot sleeps");
        // while it stands nothing pops; beaten, it sleeps and the wait counts from its pop
        assert_eq!(presence.bandit_pop(100 * 3_600_000, &monsters), None);
        presence.group_won(map, group, 1, u64::MAX - 1);
        presence.bandit_beaten(map, group, &monsters);
        assert_eq!(presence.bandit_pop(1_000 + 5 * 3_600_000, &monsters), None, "before six hours");
        assert!(presence.group_hidden(map, group));
        let (again, _) = presence.bandit_pop(1_000 + 19 * 3_600_000, &monsters).expect("after eighteen hours");
        assert!(slots.iter().any(|s| s.0 == again));
    }

    #[test]
    fn the_dungeon_boss_sleeps_on_every_room_of_its_list_and_stands_on_one_it_is_drawn_for_after_each_fight() {
        use crate::dungeons::Dungeons;
        use crate::presence::Presence;
        let dungeons = Dungeons::parse("B9001,1,2|9002,1:5001,5002,5003\n").unwrap();
        let table = Table::parse(CATALOG_TEMPLATES, "5001:3:3:-1:8:9001,1|9002,1\n5002:2:1:-1:4:9001,2\n")
            .unwrap()
            .with_sheets(CATALOG_SHEETS)
            .unwrap()
            .with_dungeon_boss(dungeons.boss());
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        // 5003 has no grid: no group; the two others add a dormant group that takes no place from the random ones
        assert_eq!(monsters.boss_maps(), vec![5001, 5002]);
        assert_eq!((monsters.count(5001), monsters.count(5002)), (4, 3));
        assert_eq!(monsters.bandit_maps(), Vec::<u32>::new());
        assert_eq!((monsters.boss_group(5001), monsters.boss_group(5002)), (Some(group_id(3)), Some(group_id(2))));
        assert_eq!(monsters.respawn_wait(5001, group_id(3), 0), None, "only its own state wakes it");
        let mut presence = Presence::default();
        presence.arm_boss(&monsters);
        let slots = [(5001, group_id(3)), (5002, group_id(2))];
        assert!(slots.iter().all(|&(map, group)| presence.group_hidden(map, group)), "asleep on both rooms");
        let (map, group) = presence.boss_pop(&monsters).expect("it comes on at the first call");
        assert!(slots.contains(&(map, group)) && !presence.group_hidden(map, group));
        assert_eq!(presence.group_generation(map, group), 1);
        assert_eq!(presence.boss_pop(&monsters), None, "none while it stands");
        assert!(monsters.group(map, (GROUP_ID - group) as usize, 1, &index(), &Npcs::default()).is_some());
        // beaten: the room goes quiet and the next one comes at once on a room of the list, the same draw every time
        presence.group_won(map, group, 1, u64::MAX - 1);
        presence.boss_beaten(map, group, &monsters);
        assert!(presence.group_hidden(map, group));
        let (next, _) = presence.boss_pop(&monsters).expect("the next one");
        assert!(slots.iter().any(|s| s.0 == next));
        let mut again = Presence::default();
        again.arm_boss(&monsters);
        assert_eq!(again.boss_pop(&monsters).map(|p| p.0), Some(map), "the first draw is the same");
        // a boss with no member that has a template leaves the table as it was
        let empty = Dungeons::parse("B777,1:5001\n").unwrap();
        let bare = Table::parse(CATALOG_TEMPLATES, "5001:1:1:-1:2:9001,1\n").unwrap().with_dungeon_boss(empty.boss());
        assert!(bare.boss_maps.is_empty());
    }
}
