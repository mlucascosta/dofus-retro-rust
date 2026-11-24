//! Monster groups of the maps: the tables the game server reads from outside the repository (`--monsters DIR`, with
//! `monstros.txt` and `grupos-mapas.txt`, written by `ferramentas/servidor/the table tool`).
//!
//! - `monstros.txt`, one line per monster and grade: `monster:grade:figure:size:color1:color2:color3:level`. Colors are
//!   hexadecimal, `-1` for none. The size is the scale of the sprite in percent.
//! - `grupos-mapas.txt`, one line per map: `map:groups:minSize:fixedSize:maxSize:monster,grade|monster,grade`. The sizes
//!   and the number of groups (`-1` when the dump has none) are kept for later; the server places one group only (see
//!   [`Monsters::place`]).
//!
//! The group of a map is generated once, when the server starts, from a fixed seed per map (no clock): 1 to 3 monsters
//! drawn from the list of the map, on a walkable cell drawn from the grid, with a direction drawn from the eight. The
//! group is an actor of kind `-3` (see `retro_protocol::map::ActorKind::MonsterGroup`) with id `-1000`, so it never
//! clashes with an NPC (ids `-1`, `-2`, ...). A character that walks next to the group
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

/// One monster grade of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub figure: u32,
    pub size: u32,
    pub colors: [String; 3],
    pub level: u32,
}

/// The monsters a map may have: candidates as (monster, grade) pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapMonsters {
    pub map: u32,
    pub groups: i32,
    pub min_size: i32,
    pub fixed_size: i32,
    pub max_size: i32,
    pub candidates: Vec<(u32, u8)>,
}

/// The parsed tables: the templates by (monster, grade) and the candidates of each map, in file order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Table {
    pub templates: BTreeMap<(u32, u8), Template>,
    pub maps: Vec<MapMonsters>,
}

/// The group actors of the maps (at most one per map).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Monsters {
    by_map: BTreeMap<u32, Vec<Actor>>,
    /// The members of the group of each map: (monster, grade, level of the grade), in the order of the group.
    members: BTreeMap<u32, Vec<(u32, u8, u32)>>,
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
            let [monster, grade, figure, size, c1, c2, c3, level] = fields[..] else {
                return Err(at("expected 8 fields"));
            };
            let monster: u32 = number(monster, "monster", at)?;
            let grade: u8 =
                grade.parse().ok().filter(|g| (1..=12).contains(g)).ok_or_else(|| at("grade is 1 to 12"))?;
            let figure: u32 = number(figure, "figure", at)?;
            let size: u32 = number(size, "size", at)?;
            if size == 0 {
                return Err(at("size is not zero"));
            }
            let colors = [c1, c2, c3].map(|c| Color::from_hex(c).map(|_| c.to_owned()));
            let [Some(c1), Some(c2), Some(c3)] = colors else {
                return Err(at("color is not hexadecimal"));
            };
            let level: u32 = number(level, "level", at)?;
            let template = Template { figure, size, colors: [c1, c2, c3], level };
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
            let [map, groups, min_size, fixed_size, max_size, list] = fields[..] else {
                return Err(at("expected 6 fields"));
            };
            let map: u32 = number(map, "map", at)?;
            let groups: i32 = number(groups, "groups", at)?;
            let min_size: i32 = number(min_size, "minimum size", at)?;
            let fixed_size: i32 = number(fixed_size, "fixed size", at)?;
            let max_size: i32 = number(max_size, "maximum size", at)?;
            let mut candidates = Vec::new();
            for pair in list.split('|') {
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
            if candidates.is_empty() {
                return Err(at("no candidate"));
            }
            table.maps.push(MapMonsters { map, groups, min_size, fixed_size, max_size, candidates });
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
        Table::parse(&read("monstros.txt")?, &read("grupos-mapas.txt")?)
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
}

/// The item of the group, in the field order of the protocol (as `Actor::monster_group` writes it): cell, direction, 0,
/// id, monster list, `-3`, `figure^size` list, grade list, then per monster its colors and `0,0,0,0`.
pub fn group_item(cell: i32, direction: u8, members: &[(u32, &Template, u8)]) -> String {
    let ids: Vec<String> = members.iter().map(|m| m.0.to_string()).collect();
    let sprites: Vec<String> = members.iter().map(|m| format!("{}^{}", m.1.figure, m.1.size)).collect();
    let grades: Vec<String> = members.iter().map(|m| m.2.to_string()).collect();
    let mut fields = vec![
        cell.to_string(),
        direction.to_string(),
        "0".to_owned(),
        GROUP_ID.to_string(),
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
    /// Generates one group on each map of the table that is in the index and has a grid. A map with NPCs beyond the
    /// limit gets no group. Maps outside the pack are left out.
    pub fn place(table: &Table, index: &MapIndex, npcs: &Npcs) -> Monsters {
        let mut by_map = BTreeMap::new();
        let mut members_of = BTreeMap::new();
        for map in &table.maps {
            if npcs.on(map.map).len() > MAX_NPCS {
                continue;
            }
            let Some(grid) = index.grid(map.map) else {
                continue;
            };
            let taken: HashSet<i32> = npcs.on(map.map).iter().filter_map(|a| a.cell()).map(|c| c.0 as i32).collect();
            let cells = free_cells(&grid, map.map, index, &taken);
            if cells.is_empty() {
                continue;
            }
            let mut rng = Seeded(u64::from(map.map) ^ SEED);
            let count = 1 + rng.below(3);
            let members: Vec<(u32, &Template, u8)> = (0..count)
                .filter_map(|_| {
                    let (monster, grade) = map.candidates[rng.below(map.candidates.len())];
                    table.templates.get(&(monster, grade)).map(|t| (monster, t, grade))
                })
                .collect();
            let cell = cells[rng.below(cells.len())];
            let direction = rng.below(8) as u8;
            let item = group_item(cell, direction, &members);
            by_map.insert(map.map, vec![Actor::read(&item)]);
            let roster = members.iter().map(|(monster, t, grade)| (*monster, *grade, t.level)).collect();
            members_of.insert(map.map, roster);
        }
        Monsters { by_map, members: members_of }
    }

    /// The members of the group of `map` (monster, grade, level of the grade); none for a map without a group.
    pub fn members(&self, map: u32) -> &[(u32, u8, u32)] {
        self.members.get(&map).map_or(&[], Vec::as_slice)
    }

    /// The group actors of `map` (none for a map without a group).
    pub fn on(&self, map: u32) -> &[Actor] {
        self.by_map.get(&map).map_or(&[], Vec::as_slice)
    }

    /// Number of group actors (one per map that got a group).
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

    // Invented numbers, not the data of the dump: monsters 9001 (grades 1 and 2) and 9002 (grade 1).
    const TEMPLATES: &str = "# comment\n\n\
        9001:1:7001:100:a1120a:-1:501c1c:3\n\
        9001:2:7001:90:-1:-1:-1:5\n\
        9002:1:7002:120:ffffff:-1:-1:4\n";
    const MAPS: &str = "5001:3:3:-1:8:9001,1|9002,1\n\
        5002:2:1:-1:4:9001,2\n";

    /// A map of 15 x 17 cells, all active and walkable outside fights.
    fn grid() -> Grid {
        Grid { width: 15, height: 17, cells: vec![GridCell { active: true, movement: 2, ..Default::default() }; 510] }
    }

    fn index() -> MapIndex {
        let mut index =
            MapIndex::with(&[(5001, "sintetico", "ab"), (5002, "sintetico", "ab"), (5003, "sintetico", "")]);
        index.set_grid(5001, grid());
        index.set_grid(5002, grid());
        index
    }

    #[test]
    fn a_map_gets_one_group_of_one_to_three_monsters_on_a_walkable_cell() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap();
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        assert_eq!((monsters.len(), monsters.on(5001).len(), monsters.on(5002).len()), (2, 1, 1));
        let [group] = monsters.on(5001) else { panic!("one group on 5001") };
        assert_eq!(group.id(), Some(GROUP_ID));
        assert_eq!(group.kind(), Some(ActorKind::MonsterGroup));
        let cell = group.cell().expect("a cell");
        assert!(grid().cell(i32::from(cell.0)).is_some_and(|g| g.active && g.movement >= 1));
        let ids = group.name().split(',').count();
        assert!((1..=3).contains(&ids), "{} monsters", ids);
    }

    #[test]
    fn the_same_table_always_gives_the_same_group() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap();
        let first = Monsters::place(&table, &index(), &Npcs::default());
        let second = Monsters::place(&table, &index(), &Npcs::default());
        assert_eq!(first, second);
    }

    #[test]
    fn the_group_actor_has_the_fields_the_client_reads() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap();
        let monsters = Monsters::place(&table, &index(), &Npcs::default());
        let [group] = monsters.on(5002) else { panic!("one group on 5002") };
        // 5002 has one candidate: monster 9001 grade 2, figure 7001, size 90
        assert!(group.name().split(',').all(|m| m == "9001"), "{}", group.name());
        let sprites: Vec<_> = group.sprites().iter().map(|s| (s.sprite.0, s.scale)).collect();
        assert!(!sprites.is_empty() && sprites.iter().all(|s| *s == (7001, (90, 90))), "{sprites:?}");
        let grades = group.write().split(';').nth(7).unwrap_or_default().to_owned();
        assert!(!grades.is_empty() && grades.split(',').all(|g| g == "2"), "grade list {grades}");
        let item =
            group_item(296, 3, &[(9001, &table.templates[&(9001, 1)], 1), (9002, &table.templates[&(9002, 1)], 1)]);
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
        let table = Table::parse(TEMPLATES, MAPS).unwrap();
        let mut index = index();
        index.set_grid(5003, grid());
        let monsters = Monsters::place(&table, &index, &Npcs::default());
        assert!(monsters.on(5003).is_empty());
        assert!(Monsters::default().is_empty());
        assert!(Table::load(None).unwrap().maps.is_empty());
    }

    #[test]
    fn a_map_outside_the_pack_or_without_grid_has_no_group() {
        let table = Table::parse(TEMPLATES, MAPS).unwrap();
        let index = MapIndex::with(&[(5002, "sintetico", "ab")]);
        assert!(Monsters::place(&table, &index, &Npcs::default()).is_empty());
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
}
