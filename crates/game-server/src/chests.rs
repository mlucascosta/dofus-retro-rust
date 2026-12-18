//! The chests inside the houses (spec 54 §2): the table of `baus.txt`, what changed in each chest (owner, code, kamas) and
//! who has a chest open. The items of a chest are objects of the inventory in the name of `#<number>`; the rules of the
//! session are in `session/chest.rs`.

use retro_protocol::ids::CharacterId;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The file of the chests, in the folder of the gathering tables.
pub const CHESTS_FILE: &str = "baus.txt";

/// The graphics of the chest objects (spec 54 §2.3).
pub const OBJECT_GRAPHICS: [u32; 3] = [7350, 7351, 7353];

/// The skills of a chest: open and put the code.
pub const SKILL_OPEN: u32 = 104;
pub const SKILL_LOCK: u32 = 105;
/// The skill of a trash can: it opens the chest of its cell with no code, in a house or out of one (spec 54 §2.9).
pub const SKILL_TRASH: u32 = 153;

/// A chest holds this many different objects at most.
pub const MOST_OBJECTS: usize = 10_000;

/// The effect an object carries when its owner is written on it: such an object does not go in a chest.
const OWNER_EFFECT: u32 = 987;

/// The name the objects of the chest are kept under in the inventory file.
pub fn owner_name(chest: u32) -> String {
    format!("#{chest}")
}

/// Whether the effects of an object carry the owner (`<hex id>#...,` entries).
pub fn has_owner_effect(effects: &str) -> bool {
    effects.split(',').any(|e| e.split('#').next().and_then(|h| u32::from_str_radix(h, 16).ok()) == Some(OWNER_EFFECT))
}

/// One chest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chest {
    pub house: u32,
    pub map: u32,
    pub cell: i32,
    /// The account that owns it.
    pub owner: Option<String>,
    pub key: String,
    pub kamas: u64,
}

/// The chests by number, and who has each one open.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Chests {
    table: BTreeMap<u32, Chest>,
    /// Chests of the table file: their place never comes from the store.
    from_file: BTreeSet<u32>,
    open: BTreeSet<(u32, CharacterId)>,
}

impl Chests {
    /// Reads the text; a bad line, or a number given twice, refuses the whole text with the line number.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut chests = Chests::default();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("{CHESTS_FILE} line {}: {what}", n + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 4 {
                return Err(bad("four fields expected"));
            }
            let unsigned = |s: &str, name: &str| s.parse::<u32>().map_err(|_| bad(&format!("{name} is not a number")));
            // The dump has negative numbers (chests of no house); they are kept as their two's complement, a number the
            // game never makes (it counts up from the biggest small number, see `create`).
            let id = f[0].parse::<i32>().map_err(|_| bad("number is not a number"))? as u32;
            let chest = Chest {
                house: unsigned(f[1], "house")?,
                map: unsigned(f[2], "map")?,
                cell: f[3].parse().map_err(|_| bad("cell is not a number"))?,
                owner: None,
                key: crate::houses::NO_CODE.to_owned(),
                kamas: 0,
            };
            if chests.table.insert(id, chest).is_some() {
                return Err(bad("the number is given twice"));
            }
            chests.from_file.insert(id);
        }
        Ok(chests)
    }

    /// Reads `baus.txt` of `dir`; without the folder or the file there are no chests from the table.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(CHESTS_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// The table with what the store kept: a chest of the file takes the owner, the code and the kamas; a chest only the
    /// store knows (one the game made) is taken whole.
    pub fn with_rows(mut self, rows: &[store::houses::ChestRow]) -> Self {
        for r in rows {
            let owner = (!r.owner.is_empty()).then(|| r.owner.clone());
            match self.table.get_mut(&r.id) {
                Some(c) if self.from_file.contains(&r.id) => {
                    c.owner = owner;
                    c.key = r.key.clone();
                    c.kamas = r.kamas;
                }
                _ => {
                    self.table.insert(
                        r.id,
                        Chest { house: r.house, map: r.map, cell: r.cell, owner, key: r.key.clone(), kamas: r.kamas },
                    );
                }
            }
        }
        self
    }

    /// The store rows: every chest.
    pub fn rows(&self) -> Vec<store::houses::ChestRow> {
        self.table
            .iter()
            .map(|(id, c)| store::houses::ChestRow {
                id: *id,
                house: c.house,
                map: c.map,
                cell: c.cell,
                owner: c.owner.clone().unwrap_or_default(),
                key: c.key.clone(),
                kamas: c.kamas,
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.table.len()
    }

    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }

    pub fn get(&self, id: u32) -> Option<&Chest> {
        self.table.get(&id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Chest> {
        self.table.get_mut(&id)
    }

    /// The chest on this cell of this map.
    pub fn at(&self, map: u32, cell: i32) -> Option<u32> {
        self.table.iter().find(|(_, c)| c.map == map && c.cell == cell).map(|(id, _)| *id)
    }

    /// The chests of a house.
    pub fn of_house(&self, house: u32) -> Vec<u32> {
        self.table.iter().filter(|(_, c)| c.house == house).map(|(id, _)| *id).collect()
    }

    /// Makes a chest the game did not have in its table (spec 54 §2.3): the next number after the biggest.
    pub fn create(&mut self, house: u32, map: u32, cell: i32, owner: Option<String>) -> u32 {
        let id = self.table.keys().rev().find(|id| **id <= i32::MAX as u32).map_or(1, |last| last + 1);
        self.table.insert(id, Chest { house, map, cell, owner, key: crate::houses::NO_CODE.to_owned(), kamas: 0 });
        id
    }

    /// The character has the chest open.
    pub fn open_by(&mut self, chest: u32, who: CharacterId) {
        self.open.insert((chest, who));
    }

    /// The character closed whatever chest it had open.
    pub fn close_for(&mut self, who: CharacterId) {
        self.open.retain(|(_, c)| *c != who);
    }

    /// The characters that have the chest open.
    pub fn viewers(&self, chest: u32) -> Vec<CharacterId> {
        self.open.iter().filter(|(id, _)| *id == chest).map(|(_, who)| *who).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_reads_and_finds_a_chest_by_its_cell_and_by_its_house() {
        let chests = Chests::parse("# chests\n1:7:1002:300\n2:7:1002:310\n3:8:1003:300\n").unwrap();
        assert_eq!(chests.len(), 3);
        assert_eq!(chests.at(1002, 310), Some(2));
        assert_eq!(chests.at(1002, 311), None);
        assert_eq!(chests.of_house(7), vec![1, 2]);
        assert_eq!(chests.get(3).unwrap().key, "-");
        assert!(Chests::load(None).unwrap().is_empty());
        assert!(Chests::parse("1:2:3").is_err());
        assert!(Chests::parse("1:2:3:x").unwrap_err().contains("line 1"));
        assert!(Chests::parse("1:2:3:4\n1:2:3:4").unwrap_err().contains("line 2"));
    }

    #[test]
    fn a_negative_number_of_the_table_reads_and_does_not_disturb_the_numbers_the_game_makes() {
        let mut chests = Chests::parse("-1:0:7348:245\n2:7:1002:310\n").unwrap();
        assert_eq!(chests.at(7348, 245), Some(-1i32 as u32));
        assert_eq!(chests.create(7, 1002, 320, None), 3);
        assert!(Chests::parse("-1:0:7348:245\n-1:0:7348:246\n").unwrap_err().contains("line 2"));
    }

    #[test]
    fn the_store_rows_give_a_file_chest_its_owner_code_and_kamas_but_not_its_place() {
        let mut chests = Chests::parse("1:7:1002:300\n").unwrap();
        let made = chests.create(7, 1002, 320, Some("ana".into()));
        assert_eq!(made, 2, "the next number after the biggest");
        chests.get_mut(1).unwrap().kamas = 40;
        chests.get_mut(1).unwrap().owner = Some("ana".into());
        let mut rows = chests.rows();
        rows[0].map = 5555;
        let again = Chests::parse("1:7:1002:300\n").unwrap().with_rows(&rows);
        let one = again.get(1).unwrap();
        assert_eq!((one.map, one.cell, one.kamas, one.owner.as_deref()), (1002, 300, 40, Some("ana")));
        assert_eq!(again.get(2), chests.get(2), "a chest only the store knows is taken whole");
    }

    #[test]
    fn who_has_a_chest_open_is_kept_and_an_owner_effect_is_found_in_the_effects() {
        let mut chests = Chests::default();
        chests.open_by(1, CharacterId(5));
        chests.open_by(1, CharacterId(6));
        chests.open_by(2, CharacterId(5));
        assert_eq!(chests.viewers(1), vec![CharacterId(5), CharacterId(6)]);
        chests.close_for(CharacterId(5));
        assert_eq!(chests.viewers(1), vec![CharacterId(6)]);
        assert!(chests.viewers(2).is_empty());
        assert!(has_owner_effect("7d#0#0#a,3db#0#0#0#Ana"));
        assert!(!has_owner_effect("7d#0#0#a,3e4####x"));
        assert!(!has_owner_effect(""));
        assert_eq!(owner_name(4), "#4");
    }
}
