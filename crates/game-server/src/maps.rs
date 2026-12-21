//! Map index of the game server: the date and the key of each map the client may enter, and the exits between maps.
//!
//! The data pack (`--pack DIR`) has the maps in `DIR/mapas/<map>_<date>.txt`: the date is the part of the name after
//! the underscore. The pack has no key (the key is not in the file; the server sends it in `GDM`). The key comes from
//! `--map-keys FILE` (outside the repository, one `map:key` per line). A map without a key in that file is sent with an
//! empty key: a client that reads the pack already decrypted does not use it.
//!
//! The pack has no exits (no border cells, no neighbours, no coordinates of the maps). They come from `--exits FILE`
//! (outside the repository, one `map:cell>map:cell [top|bottom|left|right]` per line; see `parse_exits`).

//! The grid of a map (for movement, S4) is read from its file when a character enters it; tests give it in memory.

use retro_data::destination::PlainMap;
use retro_game::grid::Grid;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// Start place when the character line has none: map and cell.
pub const DEFAULT_START: (u32, i32) = (10295, 300);

/// Where a new character of each class is born: map and cell of the classes 1 to 12 (the Incarnam training maps).
const BIRTHS: [(u32, i32); 12] = [
    (10300, 337),
    (10284, 386),
    (10299, 300),
    (10285, 263),
    (10298, 315),
    (10276, 311),
    (10283, 299),
    (10294, 309),
    (10292, 299),
    (10279, 284),
    (10296, 258),
    (10289, 250),
];

/// The birth place of a class (1 to 12); `None` for a number outside the classes.
pub fn birth_place(breed: u16) -> Option<(u32, i32)> {
    BIRTHS.get(usize::from(breed).checked_sub(1)?).copied()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEntry {
    pub date: String,
    pub key: String,
    /// The pack file of the map (`mapas/<map>_<date>.txt`), where the grid is read from.
    file: Option<PathBuf>,
    /// Grid given in memory (tests only).
    grid: Option<Grid>,
    /// Interactive cells given in memory (tests only): cell and graphic.
    interactive: Option<Vec<(i32, u32)>>,
}

/// Side of a map where an exit leads, as the exits file gives it (the pack has no coordinates to work it out).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    fn parse(word: &str) -> Option<Side> {
        match word {
            "top" => Some(Side::Top),
            "bottom" => Some(Side::Bottom),
            "left" => Some(Side::Left),
            "right" => Some(Side::Right),
            _ => None,
        }
    }
}

/// Where an exit leads: the map and the arrival cell on it. The exit itself is the cell of the origin map it is keyed by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exit {
    pub map: u32,
    pub cell: i32,
    pub side: Option<Side>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapIndex {
    maps: BTreeMap<u32, MapEntry>,
    /// Exit cells: (map, cell) of the cell the walk ends on → where it leads.
    exits: BTreeMap<(u32, i32), Exit>,
    /// Exits given to `with_exits` that were left out because the arrival cell is not on its map.
    discarded_exits: usize,
    /// The fight placement cells of a map, one list per team (the reference's `positions` of the map).
    fight_places: BTreeMap<u32, [Vec<i32>; 2]>,
    /// The signs of the maps and the quests the documents start (`documentos.txt`).
    documents: crate::documents::Documents,
}

/// The file of the fight placement cells, in the folder of the server tables: `map:cells0:cells1` per line, the cells
/// of each team separated by commas.
pub const FIGHT_PLACES_FILE: &str = "posicoes-luta.txt";

/// Reads the fight placement cells of a text. A line of the wrong form, or a map given twice, refuses the whole text.
pub fn parse_fight_places(text: &str) -> Result<BTreeMap<u32, [Vec<i32>; 2]>, String> {
    let mut out = BTreeMap::new();
    for (number, line) in text.lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
        let at = |e: String| format!("{FIGHT_PLACES_FILE} line {}: {e}", number + 1);
        let fields: Vec<&str> = line.split(':').collect();
        let [map, team0, team1] = fields[..] else { return Err(at("expected 3 fields".into())) };
        let map: u32 = map.parse().map_err(|_| at(format!("map {map} is not a number")))?;
        let cells = |t: &str| -> Result<Vec<i32>, String> {
            t.split(',').map(|c| c.parse().map_err(|_| at(format!("cell {c} is not a number")))).collect()
        };
        if out.insert(map, [cells(team0)?, cells(team1)?]).is_some() {
            return Err(at(format!("map {map} appears twice")));
        }
    }
    Ok(out)
}

impl MapIndex {
    /// The placement cells of the teams of a fight on `map`, when the map has them (a map without them places by
    /// distance, our rule).
    pub fn fight_places(&self, map: u32) -> Option<&[Vec<i32>; 2]> {
        self.fight_places.get(&map)
    }

    /// The same index with the placement cells of the maps (an empty team leaves the map without them).
    pub fn with_fight_places(mut self, places: BTreeMap<u32, [Vec<i32>; 2]>) -> Self {
        self.fight_places = places.into_iter().filter(|(_, p)| !p[0].is_empty() && !p[1].is_empty()).collect();
        self
    }

    /// Gives the maps in `maps` that have no placement cells of their own the cells of a fight schema (`esquemas-luta.txt`):
    /// the schema is picked by the map number among the schemas that have two teams, and kept only when `fits` agrees (the
    /// caller checks the cells against the grid of the map). The cells of `posicoes-luta.txt` stay where the file has them.
    pub fn with_schema_places(
        mut self,
        schemas: &std::collections::BTreeMap<u32, crate::catalogs::Schema>,
        maps: &[u32],
        fits: impl Fn(&MapIndex, u32, &[Vec<i32>; 2]) -> bool,
    ) -> Self {
        let rows: Vec<[Vec<i32>; 2]> = schemas
            .values()
            .filter(|s| s.teams.len() >= 2 && !s.teams[0].is_empty() && !s.teams[1].is_empty())
            .map(|s| [0, 1].map(|t| s.teams[t].iter().map(|c| i32::from(c.0)).collect()))
            .collect();
        if rows.is_empty() {
            return self;
        }
        let mut given = Vec::new();
        for &map in maps {
            let places = &rows[map as usize % rows.len()];
            if !self.fight_places.contains_key(&map) && fits(&self, map, places) {
                given.push((map, places.clone()));
            }
        }
        self.fight_places.extend(given);
        self
    }

    /// The documents of the maps.
    pub fn documents(&self) -> &crate::documents::Documents {
        &self.documents
    }

    /// The same index with these documents.
    pub fn with_documents(mut self, documents: crate::documents::Documents) -> Self {
        self.documents = documents;
        self
    }

    /// The same index with the documents of the file of a folder (none when the file is missing).
    pub fn load_documents(mut self, dir: Option<&Path>) -> Result<Self, String> {
        self.documents = crate::documents::Documents::load(dir)?;
        Ok(self)
    }

    /// Reads the fight placement cells of the file of a folder (none when the file is missing).
    pub fn load_fight_places(self, dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(self) };
        let path = dir.join(FIGHT_PLACES_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(self.with_fight_places(parse_fight_places(&text)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(self),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Reads the file names of `pack/mapas`. Two files for one map are refused (the date would be ambiguous).
    pub fn from_pack(pack: &Path, keys: &HashMap<u32, String>) -> Result<Self, String> {
        let dir = pack.join("mapas");
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut out = BTreeMap::new();
        for name in entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()) {
            let Some((id, date)) = parse_name(&name) else { continue };
            let key = keys.get(&id).cloned().unwrap_or_default();
            let entry =
                MapEntry { date: date.to_owned(), key, file: Some(dir.join(&name)), grid: None, interactive: None };
            if out.insert(id, entry).is_some() {
                return Err(format!("map {id} has more than one file in {}", dir.display()));
            }
        }
        Ok(MapIndex {
            maps: out,
            exits: BTreeMap::new(),
            discarded_exits: 0,
            fight_places: BTreeMap::new(),
            documents: Default::default(),
        })
    }

    /// Index of the given (map, date, key) entries, for tests.
    #[cfg(test)]
    pub fn with(entries: &[(u32, &str, &str)]) -> Self {
        let entry =
            |d: &str, k: &str| MapEntry { date: d.into(), key: k.into(), file: None, grid: None, interactive: None };
        MapIndex {
            maps: entries.iter().map(|(m, d, k)| (*m, entry(d, k))).collect(),
            exits: BTreeMap::new(),
            discarded_exits: 0,
            fight_places: BTreeMap::new(),
            documents: Default::default(),
        }
    }

    /// Gives a map of the index its interactive cells (cell and graphic) in memory, for tests.
    #[cfg(test)]
    pub fn set_interactive(&mut self, map: u32, cells: Vec<(i32, u32)>) {
        if let Some(entry) = self.maps.get_mut(&map) {
            entry.interactive = Some(cells);
        }
    }

    /// Gives a map of the index its grid in memory (tests, and the stand-in of a door that stands open).
    pub fn set_grid(&mut self, map: u32, grid: Grid) {
        if let Some(entry) = self.maps.get_mut(&map) {
            entry.grid = Some(grid);
        }
    }

    /// Gives the index its exits. Every exit must start on a map of the index and lead to one: a map outside the pack
    /// is refused (nothing would be sent for it). An exit whose arrival cell does not exist on the map it leads to
    /// (or whose map has no readable grid) is left out and counted (`discarded_exits`): the server still starts. A cell
    /// that exists but is blocked is kept: the reference only refuses a missing cell, and the character just stands there.
    pub fn with_exits(mut self, exits: BTreeMap<(u32, i32), Exit>) -> Result<Self, String> {
        let mut kept = BTreeMap::new();
        let mut discarded = 0;
        for ((map, cell), exit) in exits {
            if !self.maps.contains_key(&map) {
                return Err(format!("exit at map {map} cell {cell}: map is not in the pack"));
            }
            if !self.maps.contains_key(&exit.map) {
                return Err(format!(
                    "exit at map {map} cell {cell} leads to map {}, which is not in the pack",
                    exit.map
                ));
            }
            if self.grid(exit.map).is_some_and(|grid| grid.cell(exit.cell).is_some()) {
                kept.insert((map, cell), exit);
            } else {
                discarded += 1;
            }
        }
        self.exits = kept;
        self.discarded_exits = discarded;
        Ok(self)
    }

    /// Exits left out by `with_exits` because their arrival cell does not exist on the destination map (or it has no grid).
    pub fn discarded_exits(&self) -> usize {
        self.discarded_exits
    }

    pub fn get(&self, map: u32) -> Option<&MapEntry> {
        self.maps.get(&map)
    }

    /// The exit of the cell `cell` of `map`, if the cell is an exit.
    pub fn exit(&self, map: u32, cell: i32) -> Option<Exit> {
        self.exits.get(&(map, cell)).copied()
    }

    /// The map on the given side of `map`, from its exits (the first exit with that side).
    pub fn neighbour(&self, map: u32, side: Side) -> Option<u32> {
        self.exits
            .range((map, i32::MIN)..=(map, i32::MAX))
            .map(|(_, exit)| exit)
            .find(|exit| exit.side == Some(side))
            .map(|exit| exit.map)
    }

    /// Grid of the map for movement: from memory, or read from its pack file. None when the map is not in the index or
    /// its file cannot be read (then the character cannot walk there).
    pub fn grid(&self, map: u32) -> Option<Grid> {
        let entry = self.maps.get(&map)?;
        if let Some(grid) = &entry.grid {
            return Some(grid.clone());
        }
        let text = std::fs::read_to_string(entry.file.as_ref()?).ok()?;
        let plain = PlainMap::read(&text).ok()?;
        Some(Grid::from_cells(plain.width, plain.height, &plain.cells))
    }

    /// The cell `cell` of `map` as the map file has it (the symbols a `GDC` carries). None for a map that cannot be read
    /// (a map given a grid in memory has no file).
    pub fn raw_cell(&self, map: u32, cell: i32) -> Option<retro_data::map::Cell> {
        let text = std::fs::read_to_string(self.maps.get(&map)?.file.as_ref()?).ok()?;
        PlainMap::read(&text).ok()?.cells.get(usize::try_from(cell).ok()?).copied()
    }

    /// The interactive cells of a map, with the graphic of each (`object2` of the cell): what the objects of the map are.
    /// Empty for a map that cannot be read.
    pub fn interactive_cells(&self, map: u32) -> Vec<(i32, u32)> {
        let Some(entry) = self.maps.get(&map) else { return Vec::new() };
        if let Some(cells) = &entry.interactive {
            return cells.clone();
        }
        let Some(file) = entry.file.as_ref() else { return Vec::new() };
        let Some(plain) = std::fs::read_to_string(file).ok().and_then(|t| PlainMap::read(&t).ok()) else {
            return Vec::new();
        };
        plain
            .cells
            .iter()
            .enumerate()
            .filter(|(_, c)| c.fields().interactive)
            .map(|(i, c)| (i as i32, u32::from(c.fields().object2)))
            .collect()
    }

    pub fn len(&self) -> usize {
        self.maps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.maps.is_empty()
    }
}

/// `<map>_<date>.txt` → (map, date).
fn parse_name(name: &str) -> Option<(u32, &str)> {
    let stem = name.strip_suffix(".txt")?;
    let (id, date) = stem.split_once('_')?;
    let id: u32 = id.parse().ok()?;
    (!date.is_empty()).then_some((id, date))
}

/// Keys file: `map:key` per line; empty lines and lines starting with `#` are skipped.
pub fn parse_keys(text: &str) -> Result<HashMap<u32, String>, String> {
    let mut out = HashMap::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |msg: &str| format!("keys line {}: {msg}", number + 1);
        let (map, key) = line.split_once(':').ok_or_else(|| at("expected map:key"))?;
        let map: u32 = map.trim().parse().map_err(|_| at("map: not a number"))?;
        let key = key.trim();
        if key.is_empty() {
            return Err(at("empty key"));
        }
        out.insert(map, key.to_owned());
    }
    Ok(out)
}

/// Exits file: `map:cell>map:cell [top|bottom|left|right]` per line. The first pair is the exit cell of the origin
/// map, the second the map it leads to and the arrival cell there; the word after them, when there is one, is the side
/// of the origin map the exit is on. Empty lines and lines starting with `#` are skipped. Two exits on one cell are
/// refused. Nothing checks the cells against the grid here (that needs the pack; see `MapIndex::with_exits`).
pub fn parse_exits(text: &str) -> Result<BTreeMap<(u32, i32), Exit>, String> {
    let mut out = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |msg: &str| format!("exits line {}: {msg}", number + 1);
        let mut words = line.split_whitespace();
        let pair = words.next().ok_or_else(|| at("expected map:cell>map:cell"))?;
        let side = words.next();
        if words.next().is_some() {
            return Err(at("too many fields"));
        }
        let (from, to) = pair.split_once('>').ok_or_else(|| at("expected map:cell>map:cell"))?;
        let origin = place(from).map_err(|m| at(&m))?;
        let (map, cell) = place(to).map_err(|m| at(&m))?;
        let side = match side {
            Some(word) => Some(Side::parse(word).ok_or_else(|| at("side is top, bottom, left or right"))?),
            None => None,
        };
        if out.insert(origin, Exit { map, cell, side }).is_some() {
            return Err(at("this cell already has an exit"));
        }
    }
    Ok(out)
}

/// `map:cell` of the exits file: two numbers, the cell not negative.
fn place(text: &str) -> Result<(u32, i32), String> {
    let (map, cell) = text.split_once(':').ok_or("expected map:cell")?;
    let map: u32 = map.trim().parse().map_err(|_| "map is not a number".to_owned())?;
    let cell: i32 = cell.trim().parse().ok().filter(|c| *c >= 0).ok_or("cell is not a number")?;
    Ok((map, cell))
}

/// `map:cell`, as `--start` takes it.
pub fn parse_start(text: &str) -> Result<(u32, i32), String> {
    let (map, cell) = text.split_once(':').ok_or("--start expects MAP:CELL")?;
    let map: u32 = map.parse().map_err(|_| "--start: map is not a number".to_owned())?;
    let cell: i32 = cell.parse().ok().filter(|c| *c >= 0).ok_or("--start: cell is not a number")?;
    Ok((map, cell))
}

/// Loads the index for the binaries. With a pack, the start map must be in it.
pub fn load(pack: Option<&Path>, keys: Option<&Path>, start: (u32, i32)) -> Result<MapIndex, String> {
    load_with_exits(pack, keys, None, start)
}

/// Like [`load`], with the exits file too. Exits need a pack: without one, the file is refused.
pub fn load_with_exits(
    pack: Option<&Path>,
    keys: Option<&Path>,
    exits: Option<&Path>,
    start: (u32, i32),
) -> Result<MapIndex, String> {
    let Some(pack) = pack else {
        if exits.is_some() {
            return Err("--exits needs --pack".into());
        }
        return Ok(MapIndex::default());
    };
    let keys = match keys {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            parse_keys(&text)?
        }
        None => HashMap::new(),
    };
    let mut index = MapIndex::from_pack(pack, &keys)?;
    if let Some(path) = exits {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        index = index.with_exits(parse_exits(&text)?)?;
        if index.discarded_exits() > 0 {
            eprintln!(
                "maps: {} exit(s) discarded: the arrival cell is not walkable on its map (or the map has no grid)",
                index.discarded_exits()
            );
        }
    }
    if index.get(start.0).is_none() {
        return Err(format!("start map {} is not in the pack", start.0));
    }
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_game::grid::GridCell;

    #[test]
    fn names_give_map_and_date() {
        assert_eq!(parse_name("10000_0706131721.txt"), Some((10000, "0706131721")));
        assert_eq!(parse_name("10000_.txt"), None);
        assert_eq!(parse_name("10000.txt"), None);
        assert_eq!(parse_name("x_1.txt"), None);
        assert_eq!(parse_name("10000_1.swf"), None);
    }

    #[test]
    fn fight_places_are_read_per_map() {
        let p = parse_fight_places("# c\n7552:1,2:3,4,5\n").unwrap();
        assert_eq!(p[&7552], [vec![1, 2], vec![3, 4, 5]]);
        assert!(parse_fight_places("7552:1:2\n7552:1:2").is_err());
        assert!(parse_fight_places("7552:1").is_err());
        assert!(parse_fight_places("7552:a:2").is_err());
        let index = MapIndex::default().with_fight_places(p);
        assert_eq!(index.fight_places(7552).map(|p| p[1].len()), Some(3));
        assert_eq!(index.fight_places(1), None);
        // a map with no cells of its own takes a schema's, picked by its number; a map that has cells keeps them
        let schemas = crate::catalogs::parse_schemas("11:cWcXcY|dndodp\n").unwrap();
        let index = index.with_schema_places(&schemas, &[1, 7552, 2], |_, map, _| map != 2);
        assert_eq!(index.fight_places(1).map(|p| (p[0].len(), p[1].len())), Some((3, 3)));
        assert_eq!(index.fight_places(7552).map(|p| p[1].len()), Some(3), "its own cells stay");
        assert_eq!(index.fight_places(7552).map(|p| p[0].len()), Some(2));
        assert_eq!(index.fight_places(2), None, "cells that do not fit the grid are not kept");
    }

    #[test]
    fn each_class_has_its_birth_place() {
        assert_eq!(birth_place(8), Some((10294, 309)));
        assert_eq!(birth_place(1), Some((10300, 337)));
        assert_eq!(birth_place(12), Some((10289, 250)));
        assert_eq!((birth_place(0), birth_place(13)), (None, None));
    }

    #[test]
    fn keys_and_start_are_read() {
        let k = parse_keys("# chaves\n10000: 4a2f\n\n10001:ff\n").unwrap();
        assert_eq!((k[&10000].as_str(), k[&10001].as_str()), ("4a2f", "ff"));
        assert!(parse_keys("10000 4a2f").is_err());
        assert!(parse_keys("10000:").is_err());
        assert_eq!(parse_start("10295:300"), Ok((10295, 300)));
        assert!(parse_start("10295").is_err());
        assert!(parse_start("10295:-1").is_err());
    }

    #[test]
    fn exits_are_read_with_their_optional_side() {
        let e =
            parse_exits("# saidas\n1001:247>1002:232 right\n\n1002:232>1001:260 left\n1002:260>1003:232\n").unwrap();
        assert_eq!(e[&(1001, 247)], Exit { map: 1002, cell: 232, side: Some(Side::Right) });
        assert_eq!(e[&(1002, 232)].side, Some(Side::Left));
        assert_eq!(e[&(1002, 260)], Exit { map: 1003, cell: 232, side: None });
    }

    #[test]
    fn bad_exit_lines_are_refused_with_their_number() {
        assert!(parse_exits("1001:247 1002:232").unwrap_err().contains("line 1"));
        assert!(parse_exits("1001:247>1002").is_err());
        assert!(parse_exits("1001:-1>1002:3").is_err());
        assert!(parse_exits("1001:1>1002:3 up").is_err());
        assert!(parse_exits("1001:1>1002:3 right extra").is_err());
        assert!(parse_exits("1001:1>1002:3\n1001:1>1003:4").unwrap_err().contains("line 2"));
    }

    /// A grid of one row: cell `i` is walkable when `walk[i]` is true.
    fn grid_walkable(walk: &[bool]) -> Grid {
        let cells = walk
            .iter()
            .map(|w| GridCell {
                active: true,
                movement: if *w { 2 } else { 0 },
                free_sight: true,
                height: 0,
                interactive: false,
            })
            .collect();
        Grid { width: walk.len() as i32, height: 1, cells }
    }

    #[test]
    fn exits_to_a_cell_off_the_map_are_left_out_and_counted() {
        let mut index = MapIndex::with(&[(1001, "d", ""), (1002, "d", ""), (1003, "d", "")]);
        index.set_grid(1002, grid_walkable(&[true, false]));
        // 1003 has no grid: its exit is left out too
        let exits = parse_exits("1001:5>1002:0 right\n1001:6>1002:1 left\n1001:7>1002:9 top\n1001:8>1003:0\n").unwrap();
        let index = index.with_exits(exits).unwrap();
        assert_eq!(index.discarded_exits(), 2);
        assert_eq!(index.exit(1001, 5), Some(Exit { map: 1002, cell: 0, side: Some(Side::Right) }));
        // a blocked cell that exists is kept (the reference teleports without checking walkability)
        assert_eq!(index.exit(1001, 6), Some(Exit { map: 1002, cell: 1, side: Some(Side::Left) }));
        assert_eq!(index.exit(1001, 7), None);
        assert_eq!(index.exit(1001, 8), None);
        assert_eq!(index.neighbour(1001, Side::Top), None);
    }

    #[test]
    fn exits_lead_only_to_maps_of_the_pack() {
        let mut index = MapIndex::with(&[(1001, "d", ""), (1002, "d", "")]);
        index.set_grid(1001, grid_walkable(&[true; 8]));
        index.set_grid(1002, grid_walkable(&[true; 8]));
        let exits = parse_exits("1001:5>1002:6 right\n1002:6>1001:5 left\n").unwrap();
        let index = index.with_exits(exits).unwrap();
        assert_eq!(index.exit(1001, 5), Some(Exit { map: 1002, cell: 6, side: Some(Side::Right) }));
        assert_eq!(index.exit(1001, 6), None);
        assert_eq!(index.neighbour(1001, Side::Right), Some(1002));
        assert_eq!(index.neighbour(1001, Side::Top), None);
        let outside = parse_exits("1001:5>1009:6").unwrap();
        assert!(index.clone().with_exits(outside).unwrap_err().contains("1009"));
        let from_outside = parse_exits("1009:5>1001:6").unwrap();
        assert!(index.with_exits(from_outside).unwrap_err().contains("1009"));
    }

    #[test]
    fn index_comes_from_the_file_names_and_refuses_twice_a_map() {
        let dir = std::env::temp_dir().join(format!("game-server-mapas-{}", std::process::id()));
        let maps = dir.join("mapas");
        std::fs::create_dir_all(&maps).unwrap();
        for name in ["1001_0706131721.txt", "1002_0706131721.txt", "notas.txt"] {
            std::fs::write(maps.join(name), "").unwrap();
        }
        let keys = HashMap::from([(1001, "ab".to_owned())]);
        let index = MapIndex::from_pack(&dir, &keys).unwrap();
        assert_eq!(index.len(), 2);
        let first = index.get(1001).unwrap();
        assert_eq!((first.date.as_str(), first.key.as_str()), ("0706131721", "ab"));
        assert_eq!(index.get(1002).unwrap().key, "");
        assert!(index.get(1003).is_none());
        std::fs::write(maps.join("1001_outra.txt"), "").unwrap();
        assert!(MapIndex::from_pack(&dir, &keys).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_real_pack_opens_every_map_and_keeps_every_exit() {
        // Every map of the pack reads into a grid, and every exit lands on a map and a cell that exist (spec 41).
        let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
        let pack = Path::new(&pack);
        let exits = pack.join("servidor").join("saidas.txt");
        if !exits.exists() {
            return;
        }
        let index = load_with_exits(Some(pack), None, Some(&exits), (7411, 311)).expect("the world loads");
        assert!(index.len() > 9000, "the pack has its maps");
        assert_eq!(index.discarded_exits(), 0, "no exit lands on a missing cell");
        let unreadable: Vec<u32> = index.maps.keys().copied().filter(|&m| index.grid(m).is_none()).collect();
        assert!(unreadable.is_empty(), "maps with no grid: {unreadable:?}");
    }
}
