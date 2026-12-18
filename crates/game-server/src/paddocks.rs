//! The mount paddocks (spec 52 §3): the table of `cercados.txt` and the notice of the paddock of a map.

use std::collections::BTreeMap;
use std::path::Path;

/// The file of the paddocks, in the folder of the gathering tables.
pub const PADDOCKS_FILE: &str = "cercados.txt";

/// One paddock of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paddock {
    pub cell: i32,
    pub size: u32,
    pub base_price: u32,
    /// The cell where the mounts of the paddock start, and the door.
    pub mount_cell: i32,
    pub door: i32,
    /// The cells that take a breeding object (only those above zero).
    pub object_cells: Vec<i32>,
    pub most_objects: u32,
}

/// The paddocks by map.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Paddocks(BTreeMap<u32, Paddock>);

impl Paddocks {
    /// Reads the text; a bad line, or a map given twice, refuses the whole text with the line number.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut out = BTreeMap::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("{PADDOCKS_FILE} line {}: {what}", n + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 8 {
                return Err(bad("eight fields expected"));
            }
            let int = |s: &str, name: &str| s.parse::<i32>().map_err(|_| bad(&format!("{name} is not a number")));
            let unsigned = |s: &str, name: &str| s.parse::<u32>().map_err(|_| bad(&format!("{name} is not a number")));
            let map = unsigned(f[0], "map")?;
            let mut object_cells = Vec::new();
            for cell in f[6].split(';').filter(|c| !c.is_empty()) {
                let cell = int(cell, "object cell")?;
                if cell > 0 {
                    object_cells.push(cell);
                }
            }
            let paddock = Paddock {
                cell: int(f[1], "cell")?,
                size: unsigned(f[2], "size")?,
                base_price: unsigned(f[3], "price")?,
                mount_cell: int(f[4], "mount cell")?,
                door: int(f[5], "door")?,
                object_cells,
                most_objects: unsigned(f[7], "most objects")?,
            };
            if out.insert(map, paddock).is_some() {
                return Err(bad("the map is given twice"));
            }
        }
        Ok(Paddocks(out))
    }

    /// Reads `cercados.txt` of `dir`; without the folder or the file there are no paddocks.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(PADDOCKS_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn get(&self, map: u32) -> Option<&Paddock> {
        self.0.get(&map)
    }

    /// All paddocks, by map.
    pub fn iter(&self) -> impl Iterator<Item = (u32, &Paddock)> + '_ {
        self.0.iter().map(|(map, p)| (*map, p))
    }

    /// Adds one paddock (used by tests).
    #[cfg(test)]
    pub fn insert(&mut self, map: u32, paddock: Paddock) {
        self.0.insert(map, paddock);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The notice of the paddock of `map` (spec 52 §3.3), None when the map has none: owner (0: none kept), price,
    /// size, most objects, and the empty guild fields.
    pub fn notice(&self, map: u32) -> Option<String> {
        self.notice_for(map, None, None)
    }

    /// The notice of the paddock of `map` with what the players changed (spec 52 §7.1): the owner, the asking price, and the
    /// name and emblem of the guild that owns it.
    pub fn notice_for(
        &self,
        map: u32,
        state: Option<&crate::breeding::ParkState>,
        guild: Option<&crate::guilds::Guild>,
    ) -> Option<String> {
        let p = self.get(map)?;
        let owner = state.and_then(|s| s.owner).map_or(0, |id| id.0);
        let price = state.map_or(p.base_price, |s| s.price_or(p.base_price));
        let guild = guild.map_or_else(|| ";".to_owned(), |g| format!("{};{}", g.name, g.emblem));
        Some(format!("{owner};{price};{};{};{guild}", p.size, p.most_objects))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_reads_and_the_notice_names_price_size_and_objects() {
        let paddocks =
            Paddocks::parse("# paddocks\n100:50:20:800000:60:70:10;20;0;30:5\n101:51:10:0:61:71::0\n").unwrap();
        assert_eq!(paddocks.len(), 2);
        let first = paddocks.get(100).unwrap();
        assert_eq!((first.cell, first.size, first.base_price, first.mount_cell, first.door), (50, 20, 800_000, 60, 70));
        assert_eq!((first.object_cells.clone(), first.most_objects), (vec![10, 20, 30], 5));
        assert!(paddocks.get(101).unwrap().object_cells.is_empty());
        assert_eq!(paddocks.notice(100), Some("0;800000;20;5;;".to_owned()));
        assert_eq!(paddocks.notice(7), None);
    }

    #[test]
    fn a_bad_line_or_a_repeated_map_refuses_the_table_with_its_line() {
        assert!(Paddocks::parse("1:2:3").is_err());
        assert!(Paddocks::parse("1:2:x:4:5:6::7").unwrap_err().contains("line 1"));
        assert!(Paddocks::parse("1:2:3:4:5:6::7\n1:2:3:4:5:6::7").unwrap_err().contains("line 2"));
        assert!(Paddocks::load(None).unwrap().is_empty());
    }
}
