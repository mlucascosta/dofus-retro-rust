//! Map index of the game server: the date and the key of each map the client may enter.
//!
//! The data pack (`--pack DIR`) has the maps in `DIR/mapas/<map>_<date>.txt`: the date is the part of the name after
//! the underscore. The pack has no key (the key is not in the file; the server sends it in `GDM`). The key comes from
//! `--map-keys FILE` (outside the repository, one `map:key` per line). A map without a key in that file is sent with an
//! empty key: a client that reads the pack already decrypted does not use it.

//! The grid of a map (for movement, S4) is read from its file when a character enters it; tests give it in memory.

use retro_data::destination::PlainMap;
use retro_game::grid::Grid;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// Start place when the character line has none: map and cell.
pub const DEFAULT_START: (u32, i32) = (10295, 300);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEntry {
    pub date: String,
    pub key: String,
    /// The pack file of the map (`mapas/<map>_<date>.txt`), where the grid is read from.
    file: Option<PathBuf>,
    /// Grid given in memory (tests only).
    grid: Option<Grid>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapIndex(BTreeMap<u32, MapEntry>);

impl MapIndex {
    /// Reads the file names of `pack/mapas`. Two files for one map are refused (the date would be ambiguous).
    pub fn from_pack(pack: &Path, keys: &HashMap<u32, String>) -> Result<Self, String> {
        let dir = pack.join("mapas");
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut out = BTreeMap::new();
        for name in entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()) {
            let Some((id, date)) = parse_name(&name) else { continue };
            let key = keys.get(&id).cloned().unwrap_or_default();
            let entry = MapEntry { date: date.to_owned(), key, file: Some(dir.join(&name)), grid: None };
            if out.insert(id, entry).is_some() {
                return Err(format!("map {id} has more than one file in {}", dir.display()));
            }
        }
        Ok(MapIndex(out))
    }

    /// Index of the given (map, date, key) entries, for tests.
    #[cfg(test)]
    pub fn with(entries: &[(u32, &str, &str)]) -> Self {
        let entry = |d: &str, k: &str| MapEntry { date: d.into(), key: k.into(), file: None, grid: None };
        MapIndex(entries.iter().map(|(m, d, k)| (*m, entry(d, k))).collect())
    }

    /// Gives a map of the index its grid in memory, for tests.
    #[cfg(test)]
    pub fn set_grid(&mut self, map: u32, grid: Grid) {
        if let Some(entry) = self.0.get_mut(&map) {
            entry.grid = Some(grid);
        }
    }

    pub fn get(&self, map: u32) -> Option<&MapEntry> {
        self.0.get(&map)
    }

    /// Grid of the map for movement: from memory, or read from its pack file. None when the map is not in the index or
    /// its file cannot be read (then the character cannot walk there).
    pub fn grid(&self, map: u32) -> Option<Grid> {
        let entry = self.0.get(&map)?;
        if let Some(grid) = &entry.grid {
            return Some(grid.clone());
        }
        let text = std::fs::read_to_string(entry.file.as_ref()?).ok()?;
        let plain = PlainMap::read(&text).ok()?;
        Some(Grid::from_cells(plain.width, plain.height, &plain.cells))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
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

/// `map:cell`, as `--start` takes it.
pub fn parse_start(text: &str) -> Result<(u32, i32), String> {
    let (map, cell) = text.split_once(':').ok_or("--start expects MAP:CELL")?;
    let map: u32 = map.parse().map_err(|_| "--start: map is not a number".to_owned())?;
    let cell: i32 = cell.parse().ok().filter(|c| *c >= 0).ok_or("--start: cell is not a number")?;
    Ok((map, cell))
}

/// Loads the index for the binaries. With a pack, the start map must be in it.
pub fn load(pack: Option<&Path>, keys: Option<&Path>, start: (u32, i32)) -> Result<MapIndex, String> {
    let Some(pack) = pack else { return Ok(MapIndex::default()) };
    let keys = match keys {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            parse_keys(&text)?
        }
        None => HashMap::new(),
    };
    let index = MapIndex::from_pack(pack, &keys)?;
    if index.get(start.0).is_none() {
        return Err(format!("start map {} is not in the pack", start.0));
    }
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_give_map_and_date() {
        assert_eq!(parse_name("10000_0706131721.txt"), Some((10000, "0706131721")));
        assert_eq!(parse_name("10000_.txt"), None);
        assert_eq!(parse_name("10000.txt"), None);
        assert_eq!(parse_name("x_1.txt"), None);
        assert_eq!(parse_name("10000_1.swf"), None);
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
}
