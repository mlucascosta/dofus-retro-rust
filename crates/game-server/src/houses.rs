//! The houses (spec 54 §1): the table of `casas.txt` (doors, inside maps, prices) and what changes in a house (owner,
//! sale price, door code, guild and the rights the guild has). The session rules are in `session/house.rs`.

use std::collections::BTreeMap;
use std::path::Path;

/// The file of the houses, in the folder of the gathering tables.
pub const HOUSES_FILE: &str = "casas.txt";

/// The graphics of the door objects of the houses (spec 54 §1.3).
pub const DOOR_GRAPHICS: std::ops::RangeInclusive<u32> = 6700..=6776;

/// The skills of a house: lock (put the code), enter, buy, sell, and change the price.
pub const SKILL_LOCK: u32 = 81;
pub const SKILL_ENTER: u32 = 84;
pub const SKILL_BUY: u32 = 97;
pub const SKILL_SELL: u32 = 98;
pub const SKILL_PRICE: u32 = 108;

/// The model of the object a guild house teleport spends (spec 54 §3.4).
pub const GUILD_POTION: u32 = 8883;

/// How many digits the code has (what the client is told).
pub const CODE_DIGITS: u32 = 8;

/// The code of a house nobody locked.
pub const NO_CODE: &str = "-";

/// The rights of a guild house (spec 54 §1.9).
pub const EMBLEM_FOR_GUILD: u32 = 2;
pub const EMBLEM_FOR_OTHERS: u32 = 4;
pub const GUILD_NO_CODE: u32 = 8;
pub const OTHERS_CANNOT_OPEN: u32 = 16;
pub const CHEST_GUILD_NO_CODE: u32 = 32;
pub const CHEST_OTHERS_CANNOT_OPEN: u32 = 64;
pub const GUILD_TELEPORT: u32 = 128;
pub const GUILD_REST: u32 = 256;
/// Every bit that is a right of a house.
pub const RIGHT_BITS: u32 = EMBLEM_FOR_GUILD
    | EMBLEM_FOR_OTHERS
    | GUILD_NO_CODE
    | OTHERS_CANNOT_OPEN
    | CHEST_GUILD_NO_CODE
    | CHEST_OTHERS_CANNOT_OPEN
    | GUILD_TELEPORT
    | GUILD_REST;

/// A guild keeps a house only with this many members (and a number above `FREE_GUILDS`).
pub const MIN_GUILD_MEMBERS: usize = 10;

/// The guilds with a number up to this one are not bound by the member count and by the limit of houses.
pub const FREE_GUILDS: u32 = 2;

/// One house of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct House {
    /// The map and the cell of the door, outside.
    pub door: (u32, i32),
    /// The map and the cell inside.
    pub inside: (u32, i32),
    /// The sale price of a house nobody changed.
    pub base_price: u64,
}

/// What changed in a house.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// The account that owns it.
    pub owner: Option<String>,
    /// The sale price (0: not for sale).
    pub sale: u64,
    pub key: String,
    /// The guild of the house (0: none) and what it allows.
    pub guild: u32,
    pub rights: u32,
}

impl State {
    fn fresh(house: &House) -> Self {
        State { owner: None, sale: house.base_price, key: NO_CODE.to_owned(), guild: 0, rights: 0 }
    }

    /// Whether the house gives the right `bit` to the guild or to the others.
    pub fn allows(&self, bit: u32) -> bool {
        self.rights & bit != 0
    }

    /// The state of a house that was just bought (spec 54 §1.6).
    pub fn bought_by(account: &str) -> Self {
        State { owner: Some(account.to_owned()), sale: 0, key: NO_CODE.to_owned(), guild: 0, rights: 0 }
    }
}

/// The houses by number, with their state.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Houses {
    table: BTreeMap<u32, House>,
    state: BTreeMap<u32, State>,
}

impl Houses {
    /// Reads the text; a bad line, or a number given twice, refuses the whole text with the line number.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut table = BTreeMap::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("{HOUSES_FILE} line {}: {what}", n + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 6 {
                return Err(bad("six fields expected"));
            }
            let unsigned = |s: &str, name: &str| s.parse::<u32>().map_err(|_| bad(&format!("{name} is not a number")));
            let int = |s: &str, name: &str| s.parse::<i32>().map_err(|_| bad(&format!("{name} is not a number")));
            let id = unsigned(f[0], "number")?;
            let house = House {
                door: (unsigned(f[1], "door map")?, int(f[2], "door cell")?),
                inside: (unsigned(f[3], "inside map")?, int(f[4], "inside cell")?),
                base_price: f[5].parse().map_err(|_| bad("price is not a number"))?,
            };
            if table.insert(id, house).is_some() {
                return Err(bad("the number is given twice"));
            }
        }
        Ok(Houses { table, state: BTreeMap::new() })
    }

    /// Reads `casas.txt` of `dir`; without the folder or the file there are no houses.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(HOUSES_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// The table with the state the store kept (a row of a house that is not in the table is left out).
    pub fn with_rows(mut self, rows: &[store::houses::HouseRow]) -> Self {
        for r in rows.iter().filter(|r| self.table.contains_key(&r.id)) {
            let owner = (!r.owner.is_empty()).then(|| r.owner.clone());
            self.state
                .insert(r.id, State { owner, sale: r.sale, key: r.key.clone(), guild: r.guild, rights: r.rights });
        }
        self
    }

    /// The store rows: the houses that changed.
    pub fn rows(&self) -> Vec<store::houses::HouseRow> {
        self.state
            .iter()
            .map(|(id, s)| store::houses::HouseRow {
                id: *id,
                owner: s.owner.clone().unwrap_or_default(),
                sale: s.sale,
                key: s.key.clone(),
                guild: s.guild,
                rights: s.rights,
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.table.len()
    }

    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }

    pub fn get(&self, id: u32) -> Option<&House> {
        self.table.get(&id)
    }

    /// The state of the house (that of an untouched house when nothing changed); None for a number not in the table.
    pub fn state(&self, id: u32) -> Option<State> {
        let house = self.table.get(&id)?;
        Some(self.state.get(&id).cloned().unwrap_or_else(|| State::fresh(house)))
    }

    /// Replaces the state of the house.
    pub fn set(&mut self, id: u32, state: State) {
        if self.table.contains_key(&id) {
            self.state.insert(id, state);
        }
    }

    /// Changes the state of the house with `change`; false for a number not in the table.
    pub fn update(&mut self, id: u32, change: impl FnOnce(&mut State)) -> bool {
        let Some(mut state) = self.state(id) else { return false };
        change(&mut state);
        self.state.insert(id, state);
        true
    }

    /// The house whose door is on this cell of this map.
    pub fn at_door(&self, map: u32, cell: i32) -> Option<u32> {
        self.table.iter().find(|(_, h)| h.door == (map, cell)).map(|(id, _)| *id)
    }

    /// The houses whose door is on the map.
    pub fn on_map(&self, map: u32) -> Vec<u32> {
        self.table.iter().filter(|(_, h)| h.door.0 == map).map(|(id, _)| *id).collect()
    }

    /// The house that this account owns (an account owns one).
    pub fn owned_by(&self, account: &str) -> Option<u32> {
        self.state.iter().find(|(_, s)| s.owner.as_deref() == Some(account)).map(|(id, _)| *id)
    }

    /// The houses that belong to a guild.
    pub fn of_guild(&self, guild: u32) -> Vec<u32> {
        self.state.iter().filter(|(_, s)| s.guild == guild).map(|(id, _)| *id).collect()
    }

    /// The guild leaves every house it had (it was dissolved), or one house leaves it.
    pub fn free_guild(&mut self, guild: u32) {
        for s in self.state.values_mut().filter(|s| s.guild == guild) {
            s.guild = 0;
            s.rights = 0;
        }
    }
}

/// The right bits of a number the client sent: what is not a right of a house is dropped (spec 54 §1.9).
pub fn clean_rights(number: u32) -> u32 {
    number & RIGHT_BITS
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# houses\n1:100:50:900:300:2000000\n2:100:60:901:301:0\n3:101:51:902:302:500\n";

    #[test]
    fn the_table_reads_and_finds_a_house_by_its_door_and_by_its_map() {
        let houses = Houses::parse(TEXT).unwrap();
        assert_eq!(houses.len(), 3);
        assert_eq!(houses.at_door(100, 60), Some(2));
        assert_eq!(houses.at_door(100, 61), None);
        assert_eq!(houses.on_map(100), vec![1, 2]);
        assert_eq!(houses.get(3).unwrap().inside, (902, 302));
        assert!(Houses::load(None).unwrap().is_empty());
    }

    #[test]
    fn a_bad_line_or_a_repeated_number_refuses_the_table_with_its_line() {
        assert!(Houses::parse("1:2:3").is_err());
        assert!(Houses::parse("1:2:x:4:5:6").unwrap_err().contains("line 1"));
        assert!(Houses::parse("1:2:3:4:5:6\n1:2:3:4:5:6").unwrap_err().contains("line 2"));
    }

    #[test]
    fn an_untouched_house_has_nobody_its_base_price_and_no_code_and_the_state_goes_to_rows_and_back() {
        let mut houses = Houses::parse(TEXT).unwrap();
        let fresh = houses.state(1).unwrap();
        assert_eq!(
            (fresh.owner, fresh.sale, fresh.key.as_str(), fresh.guild, fresh.rights),
            (None, 2_000_000, "-", 0, 0)
        );
        assert!(houses.rows().is_empty(), "nothing changed, nothing to keep");
        assert_eq!(houses.state(9), None);
        assert!(houses.update(1, |s| *s = State::bought_by("ana")));
        assert!(!houses.update(9, |_| {}));
        assert_eq!(houses.owned_by("ana"), Some(1));
        let again = Houses::parse(TEXT).unwrap().with_rows(&houses.rows());
        assert_eq!(again.state(1), houses.state(1));
        assert_eq!(again.owned_by("ana"), Some(1));
        let outside =
            store::houses::HouseRow { id: 77, owner: "x".into(), sale: 0, key: "-".into(), guild: 0, rights: 0 };
        assert!(
            Houses::parse(TEXT).unwrap().with_rows(&[outside]).rows().is_empty(),
            "a house outside the table is left out"
        );
    }

    #[test]
    fn only_the_bits_of_the_house_rights_are_kept() {
        assert_eq!(clean_rights(1), 0);
        assert_eq!(clean_rights(2 | 8 | 512 | 1), 2 | 8);
        assert_eq!(clean_rights(RIGHT_BITS), RIGHT_BITS);
        let mut s = State::bought_by("a");
        s.rights = GUILD_NO_CODE | GUILD_TELEPORT;
        assert!(s.allows(GUILD_NO_CODE) && s.allows(GUILD_TELEPORT) && !s.allows(OTHERS_CANNOT_OPEN));
    }

    #[test]
    fn a_dissolved_guild_leaves_its_houses() {
        let mut houses = Houses::parse(TEXT).unwrap();
        houses.update(1, |s| {
            s.guild = 5;
            s.rights = 8;
        });
        assert_eq!(houses.of_guild(5), vec![1]);
        houses.free_guild(5);
        assert_eq!((houses.state(1).unwrap().guild, houses.state(1).unwrap().rights), (0, 0));
    }
}
