//! Player state of the Rust servers in one embedded database (spec 49). The crate knows plain records only, not the
//! types of the game: the servers turn their state into a [`Players`] snapshot and back.
//!
//! One file holds every table. [`Store::save_players`] rewrites the player tables in ONE write transaction, so an
//! action of a player is saved whole or not at all.

pub mod codec;

use codec::{Reader, Writer};
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use std::path::Path;

/// The schema number kept in `meta`.
pub const FORMAT: u32 = 1;
const NEWEST: u8 = 1;

const META: TableDefinition<&str, &[u8]> = TableDefinition::new("meta");
const ACCOUNT: TableDefinition<&str, &[u8]> = TableDefinition::new("account");
const CHARACTER: TableDefinition<u64, &[u8]> = TableDefinition::new("character");
const JOBS: TableDefinition<u64, &[u8]> = TableDefinition::new("jobs");
const ITEM: TableDefinition<u64, &[u8]> = TableDefinition::new("item");
const BANK: TableDefinition<&str, &[u8]> = TableDefinition::new("bank");
const ZAAPS: TableDefinition<u64, &[u8]> = TableDefinition::new("zaaps");

/// A login account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    pub password: String,
    pub nickname: String,
}

/// A character row (`number` is its place in the list, from 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterRow {
    pub number: u64,
    pub account: String,
    pub name: String,
    pub breed: u16,
    pub gender: u8,
    pub level: u32,
    pub colors: [i32; 3],
    pub place: Option<(u32, i32)>,
    pub xp: Option<u64>,
    pub kamas: u64,
    pub life: Option<i64>,
    pub energy: i64,
    pub save_point: Option<(u32, i32)>,
}

/// One object of an owner (a character name, or `@account` for the bank of the account).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRow {
    pub owner: String,
    pub id: u32,
    pub model: u32,
    pub quantity: u32,
    pub position: Option<u8>,
    pub effects: String,
}

/// What belongs to the players: everything a player action can change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Players {
    pub characters: Vec<CharacterRow>,
    /// By character number: (job, experience) in the order learned.
    pub jobs: Vec<(u64, Vec<(u32, u64)>)>,
    /// In the order of the bags.
    pub items: Vec<ItemRow>,
    /// Kamas of the bank, by account.
    pub banks: Vec<(String, i64)>,
    /// By character number: the maps of the known zaaps in the order learned.
    pub zaaps: Vec<(u64, Vec<u32>)>,
}

/// Everything the database holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub accounts: Vec<Account>,
    pub players: Players,
}

fn db_err(what: &str, e: impl std::fmt::Display) -> String {
    format!("store: {what}: {e}")
}

fn encode_account(a: &Account) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.text(&a.password).text(&a.nickname);
    w.finish()
}

fn decode_account(name: &str, bytes: &[u8]) -> Result<Account, String> {
    let (mut r, _) = Reader::new("account", bytes, NEWEST)?;
    let account = Account { name: name.to_owned(), password: r.text()?, nickname: r.text()? };
    r.done("account")?;
    Ok(account)
}

fn encode_character(c: &CharacterRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.text(&c.account).text(&c.name).u16(c.breed).u8(c.gender).u32(c.level);
    for color in c.colors {
        w.i32(color);
    }
    let put_place = |w: &mut Writer, (map, cell): (u32, i32)| {
        w.u32(map).i32(cell);
    };
    w.option(c.place, put_place);
    w.option(c.xp, |w, v| {
        w.u64(v);
    });
    w.u64(c.kamas);
    w.option(c.life, |w, v| {
        w.i64(v);
    });
    w.i64(c.energy);
    w.option(c.save_point, put_place);
    w.finish()
}

fn decode_character(number: u64, bytes: &[u8]) -> Result<CharacterRow, String> {
    let what = "character";
    let (mut r, _) = Reader::new(what, bytes, NEWEST)?;
    let place = |r: &mut Reader| Ok((r.u32()?, r.i32()?));
    let row = CharacterRow {
        number,
        account: r.text()?,
        name: r.text()?,
        breed: r.u16()?,
        gender: r.u8()?,
        level: r.u32()?,
        colors: [r.i32()?, r.i32()?, r.i32()?],
        place: r.option(place)?,
        xp: r.option(|r| r.u64())?,
        kamas: r.u64()?,
        life: r.option(|r| r.i64())?,
        energy: r.i64()?,
        save_point: r.option(place)?,
    };
    r.done(what)?;
    Ok(row)
}

fn encode_jobs(jobs: &[(u32, u64)]) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.list(jobs, |w, (job, xp)| {
        w.u32(*job).u64(*xp);
    });
    w.finish()
}

fn decode_jobs(bytes: &[u8]) -> Result<Vec<(u32, u64)>, String> {
    let (mut r, _) = Reader::new("jobs", bytes, NEWEST)?;
    let jobs = r.list(|r| Ok((r.u32()?, r.u64()?)))?;
    r.done("jobs")?;
    Ok(jobs)
}

fn encode_item(i: &ItemRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.text(&i.owner).u32(i.id).u32(i.model).u32(i.quantity);
    w.option(i.position, |w, p| {
        w.u8(p);
    });
    w.text(&i.effects);
    w.finish()
}

fn decode_item(bytes: &[u8]) -> Result<ItemRow, String> {
    let (mut r, _) = Reader::new("item", bytes, NEWEST)?;
    let item = ItemRow {
        owner: r.text()?,
        id: r.u32()?,
        model: r.u32()?,
        quantity: r.u32()?,
        position: r.option(|r| r.u8())?,
        effects: r.text()?,
    };
    r.done("item")?;
    Ok(item)
}

fn encode_bank(kamas: i64) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.i64(kamas);
    w.finish()
}

fn decode_bank(bytes: &[u8]) -> Result<i64, String> {
    let (mut r, _) = Reader::new("bank", bytes, NEWEST)?;
    let kamas = r.i64()?;
    r.done("bank")?;
    Ok(kamas)
}

fn encode_zaaps(maps: &[u32]) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.list(maps, |w, m| {
        w.u32(*m);
    });
    w.finish()
}

fn decode_zaaps(bytes: &[u8]) -> Result<Vec<u32>, String> {
    let (mut r, _) = Reader::new("zaaps", bytes, NEWEST)?;
    let maps = r.list(|r| r.u32())?;
    r.done("zaaps")?;
    Ok(maps)
}

/// The database file.
#[derive(Debug)]
pub struct Store {
    db: Database,
}

impl Store {
    /// Opens the file, creating it and its tables when missing. A file written by a newer format is refused.
    pub fn open(path: &Path) -> Result<Self, String> {
        let db = Database::create(path).map_err(|e| db_err(&path.display().to_string(), e))?;
        Self::prepare(db)
    }

    /// A database in memory only (tests).
    pub fn in_memory() -> Result<Self, String> {
        let db = Database::builder()
            .create_with_backend(redb::backends::InMemoryBackend::new())
            .map_err(|e| db_err("memory", e))?;
        Self::prepare(db)
    }

    fn prepare(db: Database) -> Result<Self, String> {
        let tx = db.begin_write().map_err(|e| db_err("begin", e))?;
        {
            let mut meta = tx.open_table(META).map_err(|e| db_err("meta", e))?;
            let found = meta.get("format").map_err(|e| db_err("meta", e))?.map(|v| v.value().to_vec());
            match found {
                Some(bytes) => {
                    let (mut r, _) = Reader::new("meta", &bytes, NEWEST)?;
                    let format = r.u32()?;
                    if format > FORMAT {
                        return Err(format!("store: file format {format} is newer than this build ({FORMAT})"));
                    }
                }
                None => {
                    let mut w = Writer::new(NEWEST);
                    w.u32(FORMAT);
                    meta.insert("format", w.finish().as_slice()).map_err(|e| db_err("meta", e))?;
                }
            }
            tx.open_table(ACCOUNT).map_err(|e| db_err("account", e))?;
            tx.open_table(CHARACTER).map_err(|e| db_err("character", e))?;
            tx.open_table(JOBS).map_err(|e| db_err("jobs", e))?;
            tx.open_table(ITEM).map_err(|e| db_err("item", e))?;
            tx.open_table(BANK).map_err(|e| db_err("bank", e))?;
            tx.open_table(ZAAPS).map_err(|e| db_err("zaaps", e))?;
        }
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(Store { db })
    }

    /// Reads every table in one read transaction.
    pub fn load(&self) -> Result<State, String> {
        let tx = self.db.begin_read().map_err(|e| db_err("begin", e))?;
        let mut state = State::default();
        let table = tx.open_table(ACCOUNT).map_err(|e| db_err("account", e))?;
        for entry in table.iter().map_err(|e| db_err("account", e))? {
            let (k, v) = entry.map_err(|e| db_err("account", e))?;
            state.accounts.push(decode_account(k.value(), v.value())?);
        }
        let table = tx.open_table(CHARACTER).map_err(|e| db_err("character", e))?;
        for entry in table.iter().map_err(|e| db_err("character", e))? {
            let (k, v) = entry.map_err(|e| db_err("character", e))?;
            state.players.characters.push(decode_character(k.value(), v.value())?);
        }
        let table = tx.open_table(JOBS).map_err(|e| db_err("jobs", e))?;
        for entry in table.iter().map_err(|e| db_err("jobs", e))? {
            let (k, v) = entry.map_err(|e| db_err("jobs", e))?;
            state.players.jobs.push((k.value(), decode_jobs(v.value())?));
        }
        let table = tx.open_table(ITEM).map_err(|e| db_err("item", e))?;
        for entry in table.iter().map_err(|e| db_err("item", e))? {
            let (_, v) = entry.map_err(|e| db_err("item", e))?;
            state.players.items.push(decode_item(v.value())?);
        }
        let table = tx.open_table(BANK).map_err(|e| db_err("bank", e))?;
        for entry in table.iter().map_err(|e| db_err("bank", e))? {
            let (k, v) = entry.map_err(|e| db_err("bank", e))?;
            state.players.banks.push((k.value().to_owned(), decode_bank(v.value())?));
        }
        let table = tx.open_table(ZAAPS).map_err(|e| db_err("zaaps", e))?;
        for entry in table.iter().map_err(|e| db_err("zaaps", e))? {
            let (k, v) = entry.map_err(|e| db_err("zaaps", e))?;
            state.players.zaaps.push((k.value(), decode_zaaps(v.value())?));
        }
        Ok(state)
    }

    /// Adds or replaces accounts, in one transaction.
    pub fn put_accounts(&self, accounts: &[Account]) -> Result<(), String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        {
            let mut table = tx.open_table(ACCOUNT).map_err(|e| db_err("account", e))?;
            for a in accounts {
                table.insert(a.name.as_str(), encode_account(a).as_slice()).map_err(|e| db_err("account", e))?;
            }
        }
        tx.commit().map_err(|e| db_err("commit", e))
    }

    /// Adds or replaces one character row (a new character), in one transaction.
    pub fn put_character(&self, row: &CharacterRow) -> Result<(), String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        {
            let mut table = tx.open_table(CHARACTER).map_err(|e| db_err("character", e))?;
            table.insert(row.number, encode_character(row).as_slice()).map_err(|e| db_err("character", e))?;
        }
        tx.commit().map_err(|e| db_err("commit", e))
    }

    /// Deletes the character `number`, in one transaction: its row, its jobs and its zaaps go, and every character
    /// after it (rows, jobs, zaaps) takes the number one less, as the list of the server does.
    pub fn delete_character(&self, number: u64) -> Result<(), String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        for (name, table) in [("character", CHARACTER), ("jobs", JOBS), ("zaaps", ZAAPS)] {
            let mut table = tx.open_table(table).map_err(|e| db_err(name, e))?;
            let mut after = Vec::new();
            for entry in table.range(number..).map_err(|e| db_err(name, e))? {
                let (k, v) = entry.map_err(|e| db_err(name, e))?;
                after.push((k.value(), v.value().to_vec()));
            }
            for (key, bytes) in after {
                table.remove(key).map_err(|e| db_err(name, e))?;
                if key > number {
                    table.insert(key - 1, bytes.as_slice()).map_err(|e| db_err(name, e))?;
                }
            }
        }
        tx.commit().map_err(|e| db_err("commit", e))
    }

    /// Replaces the player tables with `players`, in ONE write transaction. A failure aborts it and leaves the tables
    /// as they were.
    pub fn save_players(&self, players: &Players) -> Result<(), String> {
        self.write_players(players, |_| Ok(()))
    }

    /// Like [`Store::save_players`], and `check` runs inside the transaction after the writes: when it fails the
    /// transaction is aborted (used by the import and by the tests of atomicity).
    pub fn write_players(
        &self,
        players: &Players,
        check: impl FnOnce(&Players) -> Result<(), String>,
    ) -> Result<(), String> {
        self.write_all(&[], players, check)
    }

    /// The one-time import: adds or replaces `accounts` and replaces the player tables, in ONE transaction. Refused
    /// (nothing written) when the store already has characters, so a second import never overwrites played state.
    pub fn import(&self, accounts: &[Account], players: &Players) -> Result<(), String> {
        if !self.load()?.players.characters.is_empty() {
            return Err("store: it already has characters; the import does not overwrite them".into());
        }
        self.write_all(accounts, players, |_| Ok(()))
    }

    fn write_all(
        &self,
        accounts: &[Account],
        players: &Players,
        check: impl FnOnce(&Players) -> Result<(), String>,
    ) -> Result<(), String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        {
            let mut table = tx.open_table(ACCOUNT).map_err(|e| db_err("account", e))?;
            for a in accounts {
                table.insert(a.name.as_str(), encode_account(a).as_slice()).map_err(|e| db_err("account", e))?;
            }
        }
        for (name, table) in [("character", CHARACTER), ("jobs", JOBS), ("item", ITEM), ("zaaps", ZAAPS)] {
            tx.delete_table(table).map_err(|e| db_err(name, e))?;
        }
        tx.delete_table(BANK).map_err(|e| db_err("bank", e))?;
        {
            let mut table = tx.open_table(CHARACTER).map_err(|e| db_err("character", e))?;
            for c in &players.characters {
                table.insert(c.number, encode_character(c).as_slice()).map_err(|e| db_err("character", e))?;
            }
            let mut table = tx.open_table(JOBS).map_err(|e| db_err("jobs", e))?;
            for (number, jobs) in players.jobs.iter().filter(|(_, jobs)| !jobs.is_empty()) {
                table.insert(*number, encode_jobs(jobs).as_slice()).map_err(|e| db_err("jobs", e))?;
            }
            let mut table = tx.open_table(ITEM).map_err(|e| db_err("item", e))?;
            for (order, item) in players.items.iter().enumerate() {
                table.insert(order as u64, encode_item(item).as_slice()).map_err(|e| db_err("item", e))?;
            }
            let mut table = tx.open_table(BANK).map_err(|e| db_err("bank", e))?;
            for (account, kamas) in players.banks.iter().filter(|(_, kamas)| *kamas > 0) {
                table.insert(account.as_str(), encode_bank(*kamas).as_slice()).map_err(|e| db_err("bank", e))?;
            }
            let mut table = tx.open_table(ZAAPS).map_err(|e| db_err("zaaps", e))?;
            for (number, maps) in players.zaaps.iter().filter(|(_, maps)| !maps.is_empty()) {
                table.insert(*number, encode_zaaps(maps).as_slice()).map_err(|e| db_err("zaaps", e))?;
            }
        }
        if let Err(e) = check(players) {
            let _ = tx.abort();
            return Err(e);
        }
        tx.commit().map_err(|e| db_err("commit", e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Players {
        Players {
            characters: vec![
                CharacterRow {
                    number: 1,
                    account: "conta".into(),
                    name: "Bow".into(),
                    breed: 2,
                    gender: 0,
                    level: 5,
                    colors: [-1, 255, 16_777_215],
                    place: Some((1001, 300)),
                    xp: Some(1234),
                    kamas: 40,
                    life: Some(77),
                    energy: 9000,
                    save_point: Some((1002, 5)),
                },
                CharacterRow {
                    number: 2,
                    account: "conta".into(),
                    name: "Ação".into(),
                    breed: 4,
                    gender: 1,
                    level: 1,
                    colors: [-1, -1, -1],
                    place: None,
                    xp: None,
                    kamas: 0,
                    life: None,
                    energy: 10_000,
                    save_point: None,
                },
            ],
            jobs: vec![(1, vec![(2, 10), (24, 0)])],
            items: vec![
                ItemRow { owner: "Bow".into(), id: 9, model: 7, quantity: 2, position: None, effects: "7d#1#2".into() },
                ItemRow { owner: "@conta".into(), id: 3, model: 8, quantity: 1, position: Some(1), effects: "".into() },
            ],
            banks: vec![("conta".into(), 500)],
            zaaps: vec![(1, vec![1001, 1100, 900])],
        }
    }

    #[test]
    fn every_record_round_trips_and_order_is_kept() {
        let store = Store::in_memory().unwrap();
        store.save_players(&sample()).unwrap();
        assert_eq!(store.load().unwrap().players, sample());
    }

    #[test]
    fn saving_again_replaces_the_tables() {
        let store = Store::in_memory().unwrap();
        store.save_players(&sample()).unwrap();
        let mut smaller = sample();
        smaller.characters.truncate(1);
        smaller.items.clear();
        smaller.banks.clear();
        smaller.zaaps.clear();
        store.save_players(&smaller).unwrap();
        assert_eq!(store.load().unwrap().players, Players { jobs: sample().jobs, ..smaller });
    }

    #[test]
    fn a_failed_transaction_leaves_the_old_state() {
        let store = Store::in_memory().unwrap();
        store.save_players(&sample()).unwrap();
        let err = store.write_players(&Players::default(), |_| Err("boom".into())).unwrap_err();
        assert_eq!(err, "boom");
        assert_eq!(store.load().unwrap().players, sample(), "nothing of the failed action was kept");
    }

    #[test]
    fn put_and_delete_character_keep_the_numbers_contiguous() {
        let store = Store::in_memory().unwrap();
        let mut players = sample();
        let mut third = players.characters[0].clone();
        third.number = 3;
        third.name = "Terceiro".into();
        players.characters.push(third.clone());
        players.jobs.push((3, vec![(11, 5)]));
        players.zaaps.push((3, vec![1001]));
        store.save_players(&Players { characters: players.characters[..2].to_vec(), ..players.clone() }).unwrap();
        store.put_character(&third).unwrap();
        store.delete_character(2).unwrap();
        let state = store.load().unwrap().players;
        let names: Vec<_> = state.characters.iter().map(|c| (c.number, c.name.as_str())).collect();
        assert_eq!(names, vec![(1, "Bow"), (2, "Terceiro")]);
        assert_eq!(state.jobs, vec![(1, vec![(2, 10), (24, 0)]), (2, vec![(11, 5)])]);
        assert_eq!(state.zaaps, vec![(1, vec![1001, 1100, 900]), (2, vec![1001])]);
        assert_eq!(state.items, players.items, "objects are kept under names and do not move");
    }

    #[test]
    fn import_writes_accounts_and_players_together_and_never_overwrites() {
        let store = Store::in_memory().unwrap();
        let account = Account { name: "conta".into(), password: "p".into(), nickname: "Nick".into() };
        store.import(std::slice::from_ref(&account), &sample()).unwrap();
        let state = store.load().unwrap();
        assert_eq!((state.accounts, state.players), (vec![account.clone()], sample()));
        let again = store.import(&[], &Players::default()).unwrap_err();
        assert!(again.contains("already has characters"), "{again}");
        assert_eq!(store.load().unwrap().players, sample(), "the second import changed nothing");
    }

    #[test]
    fn accounts_are_kept_apart_from_the_players() {
        let store = Store::in_memory().unwrap();
        let account = Account { name: "conta".into(), password: "p".into(), nickname: "Nick".into() };
        store.put_accounts(std::slice::from_ref(&account)).unwrap();
        store.save_players(&sample()).unwrap();
        store.save_players(&Players::default()).unwrap();
        assert_eq!(store.load().unwrap().accounts, vec![account]);
    }

    #[test]
    fn the_file_keeps_its_state_after_reopening() {
        let path = std::env::temp_dir().join(format!("store-reopen-{}.redb", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let store = Store::open(&path).unwrap();
            store.save_players(&sample()).unwrap();
        }
        let again = Store::open(&path).unwrap();
        assert_eq!(again.load().unwrap().players, sample());
        drop(again);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn unknown_versions_and_leftover_bytes_are_refused() {
        let good = encode_bank(5);
        assert_eq!(decode_bank(&good), Ok(5));
        let mut newer = good.clone();
        newer[0] = 2;
        assert!(decode_bank(&newer).unwrap_err().contains("unknown record version 2"));
        let mut zero = good.clone();
        zero[0] = 0;
        assert!(decode_bank(&zero).is_err());
        let mut extra = good.clone();
        extra.push(0);
        assert!(decode_bank(&extra).unwrap_err().contains("left over"));
        assert!(decode_bank(&good[..4]).is_err(), "short record");
        assert!(decode_bank(&[]).is_err());
        assert!(decode_zaaps(&[1, 255, 255, 255, 255]).is_err(), "count larger than the record");
    }
}
