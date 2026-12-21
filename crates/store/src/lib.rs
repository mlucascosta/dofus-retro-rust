//! Player state of the Rust servers in one embedded database (spec 49). The crate knows plain records only, not the
//! types of the game: the servers turn their state into a [`Players`] snapshot and back.
//!
//! One file holds every table. [`Store::save_players`] rewrites the player tables in ONE write transaction, so an
//! action of a player is saved whole or not at all.

pub mod codec;
pub mod gifts;
pub mod guilds;
pub mod houses;
pub mod markets;
pub mod marriages;
pub mod merchants;
pub mod paddocks;
pub mod password;
pub mod prisms;
pub mod settings;

use codec::{Reader, Writer};
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use std::collections::BTreeMap;
use std::path::Path;

/// The schema number kept in `meta`.
pub const FORMAT: u32 = 15;
const NEWEST: u8 = 1;
/// Version 1 of a mount record ended with the percent of the experience; version 2 does not (it is on the
/// character); version 3 ends with the map of the paddock whose stable holds the mount; version 4 adds whether the mount
/// is out in the pen, the date of the gestation and the number of the mate.
const MOUNT_VERSION: u8 = 4;
/// Version 1 of a character record had no administration group; version 2 ends with it; version 3 adds the percent of
/// the experience given to the mount; version 4 adds the quest book (spec 41 §26); version 5 adds the raised spell levels (spec 41 §4l); version 6 adds the base points bought with capital; version 7 adds the points not spent yet.
const CHARACTER_VERSION: u8 = 8;
/// Version 1 of an account record had the password as typed; version 2 has its Argon2 hash (spec 49, section 12);
/// version 3 ends with the secret question; version 4 adds the answer to it and the points of the account.
const ACCOUNT_VERSION: u8 = 4;
/// Version 1 of an item record ended at the effect text. Version 2 adds the forge well (spec 48 §8, spec 49).
const ITEM_VERSION: u8 = 2;

const META: TableDefinition<&str, &[u8]> = TableDefinition::new("meta");
const ACCOUNT: TableDefinition<&str, &[u8]> = TableDefinition::new("account");
const CHARACTER: TableDefinition<u64, &[u8]> = TableDefinition::new("character");
const JOBS: TableDefinition<u64, &[u8]> = TableDefinition::new("jobs");
/// Keyed by the object number (format 2; format 1 keyed it by the place in the list).
const ITEM: TableDefinition<u64, &[u8]> = TableDefinition::new("item");
const BANK: TableDefinition<&str, &[u8]> = TableDefinition::new("bank");
const ZAAPS: TableDefinition<u64, &[u8]> = TableDefinition::new("zaaps");
/// Keyed by the account: the accounts it has as friends (spec 23 §4).
const FRIENDS: TableDefinition<&str, &[u8]> = TableDefinition::new("friends");
/// Keyed by the account: the accounts it has as enemies (spec 23 §4).
const ENEMIES: TableDefinition<&str, &[u8]> = TableDefinition::new("enemies");
/// Keyed by the account: the second its ban ends, `u64::MAX` for a ban without end (spec 51 §8).
const BANS: TableDefinition<&str, &[u8]> = TableDefinition::new("bans");
/// Keyed by the object number of the pet (format 5).
const PETS: TableDefinition<u64, &[u8]> = TableDefinition::new("pets");
/// Keyed by the number of the mount (format 6).
const MOUNTS: TableDefinition<u64, &[u8]> = TableDefinition::new("mounts");

/// A login account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    /// The PHC string of the Argon2id hash of the password (see [`password`]); never the clear text.
    pub password_hash: String,
    pub nickname: String,
    /// The secret question the login sends; empty for none.
    pub question: String,
    /// The answer to the question, asked to delete a character of level 20 or more; empty for none.
    pub answer: String,
    /// The points of the account, the currency of the shops that sell for points (format 14).
    pub points: u64,
}

/// Where one character is in one quest (spec 41 §26). The catalog stays out of the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestProgressRow {
    pub quest: u32,
    pub step: u32,
    /// Objective ids already done, in ascending order.
    pub done: Vec<u32>,
    /// 0 or 1 on the wire. True when the quest is finished.
    pub finished: bool,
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
    /// The administration group of the character (spec 51); -1 for none.
    pub group: i32,
    /// The percent (0 to 90) of the fight experience the character gives to its mount (spec 52 §4).
    pub mount_share: u32,
    /// Quests this character has, in quest id order. Empty on a record older than version 4.
    pub quests: Vec<QuestProgressRow>,
    /// Spell levels raised with spell points, as (spell, level) in spell order. Empty on a record older than version 5.
    pub spells: Vec<(u32, u8)>,
    /// Base points bought with characteristic points, in the order strength, vitality, wisdom, chance, agility,
    /// intelligence (spec 46 §6.21). Zeros on a record older than version 6.
    pub traits: [u32; 6],
    /// The characteristic points and the spell points not spent yet (spec 46 §6.21). Zero on a record older than version 7.
    pub capital: u32,
    pub spell_points: u32,
    /// The alignment of the character, its honor and dishonor and the wings (spec 41 §29). Neutral on a record older
    /// than version 8.
    pub alignment: AlignmentRow,
}

/// The alignment part of a character record (see `CharacterRow::alignment`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AlignmentRow {
    /// 0 neutral, 1 and 2 the two cities, 3 the mercenaries.
    pub side: u8,
    pub honor: u32,
    pub dishonor: u32,
    pub wings: bool,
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
    /// The forge well of the object (spec 48 §8). 0 when it has none. Absent on a version 1 record.
    pub well: i32,
}

/// The state of one pet object (spec 52 §1.3), by the number of the object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetRow {
    pub item: u32,
    /// The model of the living pet (the object may carry the ghost model).
    pub model: u32,
    /// Milliseconds since the epoch of the last meal.
    pub last_meal: i64,
    pub meals: u32,
    pub life: i32,
    pub corpulence: i32,
    pub potion: bool,
}

/// One mount (spec 52 §2.8), by its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountRow {
    pub id: u32,
    /// The name of the character the mount belongs to.
    pub owner: String,
    pub color: u32,
    pub sex: u8,
    pub name: String,
    pub level: u32,
    pub exp: u64,
    pub fatigue: i32,
    pub energy: i32,
    pub maturity: i32,
    pub love: i32,
    pub endurance: i32,
    pub state: i32,
    pub reproduction: i32,
    pub size: u32,
    pub savage: bool,
    pub ancestors: String,
    pub capacities: Vec<u32>,
    /// The mount the owner carries (and rides), not one in a stable.
    pub equipped: bool,
    /// The map of the paddock whose stable holds the mount (spec 52 §5); None when it is carried or in a certificate.
    pub stable: Option<u32>,
    /// The mount is out in the pen of the paddock of `stable` (breeding), not in its stable (spec 52 §7).
    pub raising: bool,
    /// The milliseconds of the date the gestation began, -1 for none.
    pub fecundated: i64,
    /// The number of the mate of the gestation, -1 for none.
    pub couple: i64,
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
    /// The pets, by object number.
    pub pets: Vec<PetRow>,
    /// The mounts, by number.
    pub mounts: Vec<MountRow>,
}

/// How many rows one save wrote or removed in each table (rows that were already equal are not counted).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Changes {
    pub characters: usize,
    pub jobs: usize,
    pub items: usize,
    pub banks: usize,
    pub zaaps: usize,
    pub pets: usize,
    pub mounts: usize,
}

impl Changes {
    /// Rows touched in all the tables.
    pub fn total(&self) -> usize {
        self.characters + self.jobs + self.items + self.banks + self.zaaps + self.pets + self.mounts
    }
}

/// Everything the database holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub accounts: Vec<Account>,
    pub players: Players,
    /// The next character number to hand out (never lowered, never reused).
    pub next_character: u64,
    /// The guilds and the collectors on the maps (spec 53).
    pub guilds: Vec<guilds::GuildRow>,
    pub collectors: Vec<guilds::CollectorRow>,
    /// What changed in the houses and the chests inside them (spec 54).
    pub houses: Vec<houses::HouseRow>,
    pub chests: Vec<houses::ChestRow>,
    /// The objects for sale in the markets (spec 41 §32).
    pub market_listings: Vec<markets::ListingRow>,
    /// The stands of the characters and the merchants on the maps (spec 41 §33).
    pub merchant_stands: Vec<merchants::StandRow>,
    /// The marriages, one row per married character (spec 41 §35).
    pub marriages: Vec<marriages::MarriageRow>,
    /// What the players changed in the paddocks (spec 52 §7.1).
    pub paddocks: Vec<paddocks::PaddockRow>,
    /// The gifts waiting for the accounts (spec 41 §3c).
    pub gifts: Vec<gifts::GiftsRow>,
    /// The objects eaten by mimibiotes (spec 48 §12b).
    pub eaten: Vec<gifts::EatenRow>,
    /// The chat channels each character listens to (spec 41 §4f).
    pub channels: Vec<settings::ChannelsRow>,
    /// The shortcut bar of each character (spec 41 §33).
    pub shortcuts: Vec<settings::ShortcutsRow>,
    /// The options of the jobs of each character (`JO`, spec 45 §15).
    pub job_options: Vec<settings::JobOptionsRow>,
    /// The characters whose public workshop is open (spec 41 §33).
    pub workshops: Vec<i64>,
    /// The units sold and the kamas paid by model, for the average price of the market (spec 41 §32).
    pub sales: Vec<settings::SaleRow>,
    /// The prisms standing on the maps (spec 41 §35).
    pub prisms: Vec<prisms::PrismRow>,
    /// The side that holds each subarea and area the conquest has touched (spec 41 §28).
    pub conquest_sides: Vec<prisms::SideRow>,
    /// The friends of each account: (account, friend accounts in the order added).
    pub friends: Vec<(String, Vec<String>)>,
    /// The enemies of each account, in the same form.
    pub enemies: Vec<(String, Vec<String>)>,
    /// The banned accounts and the second the ban ends (`None`: never).
    pub bans: Vec<(String, Option<u64>)>,
    /// The millisecond (since the epoch) the bandit group popped last; `None` when it never popped here (format 15).
    pub bandit_last: Option<i64>,
}

fn db_err(what: &str, e: impl std::fmt::Display) -> String {
    format!("store: {what}: {e}")
}

const NEXT_CHARACTER: &str = "next_character";
const BANDIT_LAST: &str = "bandit_last";

/// Raises the counter of character numbers to at least `at_least`, inside the transaction `tx`.
fn raise_next_character(tx: &redb::WriteTransaction, at_least: u64) -> Result<(), String> {
    let mut meta = tx.open_table(META).map_err(|e| db_err("meta", e))?;
    let current = match meta.get(NEXT_CHARACTER).map_err(|e| db_err("meta", e))? {
        Some(v) => decode_counter(v.value())?,
        None => 1,
    };
    if at_least > current {
        let mut w = Writer::new(NEWEST);
        w.u64(at_least);
        meta.insert(NEXT_CHARACTER, w.finish().as_slice()).map_err(|e| db_err("meta", e))?;
    }
    Ok(())
}

fn decode_counter(bytes: &[u8]) -> Result<u64, String> {
    let (mut r, _) = Reader::new("meta", bytes, NEWEST)?;
    let n = r.u64()?;
    r.done("meta")?;
    Ok(n)
}

/// Migration 2 to 3: an account record of version 1 holds the password as typed; it becomes the hash (version 2).
fn hash_clear_passwords(tx: &redb::WriteTransaction) -> Result<(), String> {
    let mut table = tx.open_table(ACCOUNT).map_err(|e| db_err("account", e))?;
    let mut old = Vec::new();
    for entry in table.iter().map_err(|e| db_err("account", e))? {
        let (k, v) = entry.map_err(|e| db_err("account", e))?;
        let bytes = v.value().to_vec();
        if bytes.first() == Some(&1) {
            old.push((k.value().to_owned(), decode_account(k.value(), &bytes)?));
        }
    }
    for (name, mut account) in old {
        account.password_hash = password::hash(&account.password_hash)?;
        table.insert(name.as_str(), encode_account(&account).as_slice()).map_err(|e| db_err("account", e))?;
    }
    Ok(())
}

/// Migration 6 to 7: the percent of the experience given to the mount was kept on the mount; it moves to the character
/// (record version 3), taken from the mount the character carries, or 0 without one. The mounts keep their old
/// records, which are read as before and rewritten in version 2 at the next save.
fn move_mount_share_to_characters(tx: &redb::WriteTransaction) -> Result<(), String> {
    let mut shares: BTreeMap<String, u32> = BTreeMap::new();
    {
        let mounts = tx.open_table(MOUNTS).map_err(|e| db_err("mounts", e))?;
        for entry in mounts.iter().map_err(|e| db_err("mounts", e))? {
            let (_, v) = entry.map_err(|e| db_err("mounts", e))?;
            let (row, share) = decode_mount_with_old_share(v.value())?;
            if row.equipped {
                shares.insert(row.owner, share);
            }
        }
    }
    let mut table = tx.open_table(CHARACTER).map_err(|e| db_err("character", e))?;
    let mut rows = Vec::new();
    for entry in table.iter().map_err(|e| db_err("character", e))? {
        let (k, v) = entry.map_err(|e| db_err("character", e))?;
        rows.push(decode_character(k.value(), v.value())?);
    }
    for mut row in rows {
        row.mount_share = shares.get(&row.name).copied().unwrap_or(0);
        table.insert(row.number, encode_character(&row).as_slice()).map_err(|e| db_err("character", e))?;
    }
    Ok(())
}

/// Refuses an account whose password is not an Argon2 hash.
fn check_hashes(accounts: &[Account]) -> Result<(), String> {
    match accounts.iter().find(|a| !password::is_hash(&a.password_hash)) {
        Some(a) => Err(format!("store: the password of the account {} is not a hash; hash it first", a.name)),
        None => Ok(()),
    }
}

/// Migration 1 to 2: the `item` rows were keyed by their place in the list; now by the object number.
fn rekey_items_by_number(tx: &redb::WriteTransaction) -> Result<(), String> {
    let table = tx.open_table(ITEM).map_err(|e| db_err("item", e))?;
    let mut rows = Vec::new();
    for entry in table.iter().map_err(|e| db_err("item", e))? {
        let (_, v) = entry.map_err(|e| db_err("item", e))?;
        let bytes = v.value().to_vec();
        rows.push((u64::from(decode_item(&bytes)?.id), bytes));
    }
    drop(table);
    tx.delete_table(ITEM).map_err(|e| db_err("item", e))?;
    let mut table = tx.open_table(ITEM).map_err(|e| db_err("item", e))?;
    for (id, bytes) in rows {
        if table.insert(id, bytes.as_slice()).map_err(|e| db_err("item", e))?.is_some() {
            return Err(format!("store: two objects have the number {id}; the file is corrupted"));
        }
    }
    Ok(())
}

/// Makes the table hold exactly `new`: equal rows are left alone, new or different ones are written, the others are
/// removed. Returns how many rows were written or removed.
fn sync_numbers(
    tx: &redb::WriteTransaction,
    name: &str,
    def: TableDefinition<u64, &[u8]>,
    new: Vec<(u64, Vec<u8>)>,
) -> Result<usize, String> {
    let mut table = tx.open_table(def).map_err(|e| db_err(name, e))?;
    let mut old: BTreeMap<u64, Vec<u8>> = BTreeMap::new();
    for entry in table.iter().map_err(|e| db_err(name, e))? {
        let (k, v) = entry.map_err(|e| db_err(name, e))?;
        old.insert(k.value(), v.value().to_vec());
    }
    let mut changed = 0;
    let mut seen = std::collections::BTreeSet::new();
    for (key, bytes) in new {
        if !seen.insert(key) {
            return Err(format!("store: {name}: the number {key} appears twice"));
        }
        if old.remove(&key).as_deref() != Some(bytes.as_slice()) {
            table.insert(key, bytes.as_slice()).map_err(|e| db_err(name, e))?;
            changed += 1;
        }
    }
    for key in old.keys() {
        table.remove(*key).map_err(|e| db_err(name, e))?;
        changed += 1;
    }
    Ok(changed)
}

fn sync_banks(tx: &redb::WriteTransaction, new: Vec<(String, Vec<u8>)>) -> Result<usize, String> {
    sync_texts(tx, "bank", BANK, new)
}

/// Like [`sync_numbers`], for a table keyed by text.
fn sync_texts(
    tx: &redb::WriteTransaction,
    name: &str,
    def: TableDefinition<&str, &[u8]>,
    new: Vec<(String, Vec<u8>)>,
) -> Result<usize, String> {
    let mut table = tx.open_table(def).map_err(|e| db_err(name, e))?;
    let mut old: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for entry in table.iter().map_err(|e| db_err(name, e))? {
        let (k, v) = entry.map_err(|e| db_err(name, e))?;
        old.insert(k.value().to_owned(), v.value().to_vec());
    }
    let mut changed = 0;
    for (key, bytes) in new {
        if old.remove(&key).as_deref() != Some(bytes.as_slice()) {
            table.insert(key.as_str(), bytes.as_slice()).map_err(|e| db_err(name, e))?;
            changed += 1;
        }
    }
    for key in old.keys() {
        table.remove(key.as_str()).map_err(|e| db_err(name, e))?;
        changed += 1;
    }
    Ok(changed)
}

fn encode_account(a: &Account) -> Vec<u8> {
    let mut w = Writer::new(ACCOUNT_VERSION);
    w.text(&a.password_hash).text(&a.nickname).text(&a.question).text(&a.answer).u64(a.points);
    w.finish()
}

fn decode_account(name: &str, bytes: &[u8]) -> Result<Account, String> {
    let (mut r, version) = Reader::new("account", bytes, ACCOUNT_VERSION)?;
    let (password_hash, nickname) = (r.text()?, r.text()?);
    let question = if version >= 3 { r.text()? } else { String::new() };
    let (answer, points) = if version >= 4 { (r.text()?, r.u64()?) } else { (String::new(), 0) };
    let account = Account { name: name.to_owned(), password_hash, nickname, question, answer, points };
    r.done("account")?;
    Ok(account)
}

fn encode_character(c: &CharacterRow) -> Vec<u8> {
    let mut w = Writer::new(CHARACTER_VERSION);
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
    w.i32(c.group).u32(c.mount_share);
    w.list(&c.quests, |w, quest| {
        w.u32(quest.quest).u32(quest.step);
        w.list(&quest.done, |w, id| {
            w.u32(*id);
        });
        w.u8(u8::from(quest.finished));
    });
    w.list(&c.spells, |w, (spell, level)| {
        w.u32(*spell).u8(*level);
    });
    for value in c.traits {
        w.u32(value);
    }
    w.u32(c.capital).u32(c.spell_points);
    w.u8(c.alignment.side).u32(c.alignment.honor).u32(c.alignment.dishonor).u8(u8::from(c.alignment.wings));
    w.finish()
}

fn decode_character(number: u64, bytes: &[u8]) -> Result<CharacterRow, String> {
    let what = "character";
    let (mut r, version) = Reader::new(what, bytes, CHARACTER_VERSION)?;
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
        group: if version >= 2 { r.i32()? } else { -1 },
        mount_share: if version >= 3 { r.u32()? } else { 0 },
        // a record written before the quest book existed has none (spec 41 §26)
        quests: if version >= 4 {
            r.list(|r| {
                Ok(QuestProgressRow {
                    quest: r.u32()?,
                    step: r.u32()?,
                    done: r.list(|r| r.u32())?,
                    finished: r.u8()? == 1,
                })
            })?
        } else {
            Vec::new()
        },
        // a record written before the spell levels were kept has none raised
        spells: if version >= 5 { r.list(|r| Ok((r.u32()?, r.u8()?)))? } else { Vec::new() },
        // a record written before the base points were kept has none bought
        traits: if version >= 6 { [r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?] } else { [0; 6] },
        // a record written before the unspent points were kept has none
        capital: if version >= 7 { r.u32()? } else { 0 },
        spell_points: if version >= 7 { r.u32()? } else { 0 },
        // a record written before the alignment was kept is neutral
        alignment: if version >= 8 {
            AlignmentRow { side: r.u8()?, honor: r.u32()?, dishonor: r.u32()?, wings: r.u8()? == 1 }
        } else {
            AlignmentRow::default()
        },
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
    let mut w = Writer::new(ITEM_VERSION);
    w.text(&i.owner).u32(i.id).u32(i.model).u32(i.quantity);
    w.option(i.position, |w, p| {
        w.u8(p);
    });
    w.text(&i.effects).i32(i.well);
    w.finish()
}

fn decode_item(bytes: &[u8]) -> Result<ItemRow, String> {
    let (mut r, version) = Reader::new("item", bytes, ITEM_VERSION)?;
    let item = ItemRow {
        owner: r.text()?,
        id: r.u32()?,
        model: r.u32()?,
        quantity: r.u32()?,
        position: r.option(|r| r.u8())?,
        effects: r.text()?,
        // a record written before the column existed has no well (spec 49)
        well: if version >= 2 { r.i32()? } else { 0 },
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

fn encode_friends(friends: &[String]) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.list(friends, |w, f| {
        w.text(f);
    });
    w.finish()
}

fn decode_friends(bytes: &[u8]) -> Result<Vec<String>, String> {
    let (mut r, _) = Reader::new("friends", bytes, NEWEST)?;
    let friends = r.list(|r| r.text())?;
    r.done("friends")?;
    Ok(friends)
}

fn encode_ban(until: Option<u64>) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u64(until.unwrap_or(u64::MAX));
    w.finish()
}

fn decode_ban(bytes: &[u8]) -> Result<Option<u64>, String> {
    let (mut r, _) = Reader::new("bans", bytes, NEWEST)?;
    let until = r.u64()?;
    r.done("bans")?;
    Ok((until != u64::MAX).then_some(until))
}

fn encode_pet(p: &PetRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u32(p.item).u32(p.model).i64(p.last_meal).u32(p.meals).i64(i64::from(p.life)).i64(i64::from(p.corpulence));
    w.u8(u8::from(p.potion));
    w.finish()
}

fn decode_pet(bytes: &[u8]) -> Result<PetRow, String> {
    let (mut r, _) = Reader::new("pets", bytes, NEWEST)?;
    let row = PetRow {
        item: r.u32()?,
        model: r.u32()?,
        last_meal: r.i64()?,
        meals: r.u32()?,
        life: i32::try_from(r.i64()?).map_err(|_| "store: pets: life out of range".to_string())?,
        corpulence: i32::try_from(r.i64()?).map_err(|_| "store: pets: corpulence out of range".to_string())?,
        potion: r.u8()? != 0,
    };
    r.done("pets")?;
    Ok(row)
}

fn encode_mount(m: &MountRow) -> Vec<u8> {
    let mut w = Writer::new(MOUNT_VERSION);
    w.u32(m.id).text(&m.owner).u32(m.color).u8(m.sex).text(&m.name).u32(m.level).i64(m.exp as i64);
    for v in [m.fatigue, m.energy, m.maturity, m.love, m.endurance, m.state, m.reproduction] {
        w.i64(i64::from(v));
    }
    w.u32(m.size).u8(u8::from(m.savage)).text(&m.ancestors);
    w.list(&m.capacities, |w, c| {
        w.u32(*c);
    });
    w.u8(u8::from(m.equipped));
    w.option(m.stable, |w, v| {
        w.u32(v);
    });
    w.u8(u8::from(m.raising)).i64(m.fecundated).i64(m.couple);
    w.finish()
}

fn decode_mount(bytes: &[u8]) -> Result<MountRow, String> {
    decode_mount_with_old_share(bytes).map(|(row, _)| row)
}

/// The mount and the percent a version 1 record held (0 for a version 2 record, which has none).
fn decode_mount_with_old_share(bytes: &[u8]) -> Result<(MountRow, u32), String> {
    let (mut r, version) = Reader::new("mounts", bytes, MOUNT_VERSION)?;
    let small = |v: i64| i32::try_from(v).map_err(|_| "store: mounts: number out of range".to_string());
    let id = r.u32()?;
    let owner = r.text()?;
    let color = r.u32()?;
    let sex = r.u8()?;
    let name = r.text()?;
    let level = r.u32()?;
    let exp = u64::try_from(r.i64()?).map_err(|_| "store: mounts: experience out of range".to_string())?;
    let (fatigue, energy, maturity) = (small(r.i64()?)?, small(r.i64()?)?, small(r.i64()?)?);
    let (love, endurance, state, reproduction) =
        (small(r.i64()?)?, small(r.i64()?)?, small(r.i64()?)?, small(r.i64()?)?);
    let size = r.u32()?;
    let savage = r.u8()? != 0;
    let ancestors = r.text()?;
    let capacities = r.list(|r| r.u32())?;
    let equipped = r.u8()? != 0;
    let old_share = if version < 2 { r.u32()? } else { 0 };
    let stable = if version >= 3 { r.option(|r| r.u32())? } else { None };
    let (raising, fecundated, couple) = if version >= 4 { (r.u8()? != 0, r.i64()?, r.i64()?) } else { (false, -1, -1) };
    r.done("mounts")?;
    let row = MountRow {
        id,
        owner,
        color,
        sex,
        name,
        level,
        exp,
        fatigue,
        energy,
        maturity,
        love,
        endurance,
        state,
        reproduction,
        size,
        savage,
        ancestors,
        capacities,
        equipped,
        stable,
        raising,
        fecundated,
        couple,
    };
    Ok((row, old_share))
}

/// The database file.
#[derive(Debug)]
pub struct Store {
    db: Database,
}

/// Reads the schema version of an existing file without changing it, when it reads as a redb file.
fn format_on_disk(path: &Path) -> Option<u32> {
    let db = redb::ReadOnlyDatabase::open(path).ok()?;
    let format = (|| {
        let tx = db.begin_read().ok()?;
        let meta = tx.open_table(META).ok()?;
        let value = meta.get("format").ok()??;
        let bytes = value.value().to_vec();
        drop(value);
        let (mut r, _) = Reader::new("meta", &bytes, NEWEST).ok()?;
        r.u32().ok()
    })();
    let _ = db.close();
    format
}

/// The path of the backup made before a file of an older format is migrated (the file path plus `.bak`).
fn backup_path(path: &Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".bak");
    std::path::PathBuf::from(name)
}

impl Store {
    /// Opens the file, creating it and its tables when missing. A file written by a newer format is refused.
    /// A file of an older format is copied to `<path>.bak` before the migration writes anything.
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(format) = format_on_disk(path) {
            if format < FORMAT {
                let backup = backup_path(path);
                std::fs::copy(path, &backup)
                    .map_err(|e| format!("store: cannot back up {} to {}: {e}", path.display(), backup.display()))?;
            }
        }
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
            let old_format = match &found {
                Some(bytes) => {
                    let (mut r, _) = Reader::new("meta", bytes, NEWEST)?;
                    let format = r.u32()?;
                    if format > FORMAT {
                        return Err(format!("store: file format {format} is newer than this build ({FORMAT})"));
                    }
                    format
                }
                None => FORMAT,
            };
            if found.is_none() || old_format < FORMAT {
                let mut w = Writer::new(NEWEST);
                w.u32(FORMAT);
                meta.insert("format", w.finish().as_slice()).map_err(|e| db_err("meta", e))?;
            }
            drop(meta);
            if old_format < 2 {
                rekey_items_by_number(&tx)?;
            }
            if old_format < 3 {
                hash_clear_passwords(&tx)?;
            }
            if old_format < 7 {
                move_mount_share_to_characters(&tx)?;
            }
        }
        {
            tx.open_table(ACCOUNT).map_err(|e| db_err("account", e))?;
            tx.open_table(CHARACTER).map_err(|e| db_err("character", e))?;
            tx.open_table(JOBS).map_err(|e| db_err("jobs", e))?;
            tx.open_table(ITEM).map_err(|e| db_err("item", e))?;
            tx.open_table(BANK).map_err(|e| db_err("bank", e))?;
            tx.open_table(ZAAPS).map_err(|e| db_err("zaaps", e))?;
            tx.open_table(PETS).map_err(|e| db_err("pets", e))?;
            tx.open_table(MOUNTS).map_err(|e| db_err("mounts", e))?;
            tx.open_table(guilds::GUILDS).map_err(|e| db_err("guilds", e))?;
            tx.open_table(guilds::COLLECTORS).map_err(|e| db_err("collectors", e))?;
            tx.open_table(houses::HOUSES).map_err(|e| db_err("houses", e))?;
            tx.open_table(houses::CHESTS).map_err(|e| db_err("chests", e))?;
            tx.open_table(markets::LISTINGS).map_err(|e| db_err("market_listings", e))?;
            tx.open_table(merchants::STANDS).map_err(|e| db_err("merchant_stands", e))?;
            tx.open_table(marriages::MARRIAGES).map_err(|e| db_err("marriages", e))?;
            tx.open_table(paddocks::PADDOCKS).map_err(|e| db_err("paddock_states", e))?;
            tx.open_table(gifts::GIFTS).map_err(|e| db_err("gifts", e))?;
            tx.open_table(gifts::EATEN).map_err(|e| db_err("eaten", e))?;
            tx.open_table(settings::CHANNELS).map_err(|e| db_err("channels", e))?;
            tx.open_table(settings::SHORTCUTS).map_err(|e| db_err("shortcuts", e))?;
            tx.open_table(settings::JOB_OPTIONS).map_err(|e| db_err("job_options", e))?;
            tx.open_table(settings::WORKSHOPS).map_err(|e| db_err("workshops", e))?;
            tx.open_table(settings::SALES).map_err(|e| db_err("market_sales", e))?;
            tx.open_table(prisms::PRISMS).map_err(|e| db_err("prisms", e))?;
            tx.open_table(prisms::SIDES).map_err(|e| db_err("conquest_sides", e))?;
            tx.open_table(FRIENDS).map_err(|e| db_err("friends", e))?;
            tx.open_table(ENEMIES).map_err(|e| db_err("enemies", e))?;
            tx.open_table(BANS).map_err(|e| db_err("bans", e))?;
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
        let table = tx.open_table(PETS).map_err(|e| db_err("pets", e))?;
        for entry in table.iter().map_err(|e| db_err("pets", e))? {
            let (_, v) = entry.map_err(|e| db_err("pets", e))?;
            state.players.pets.push(decode_pet(v.value())?);
        }
        let table = tx.open_table(MOUNTS).map_err(|e| db_err("mounts", e))?;
        for entry in table.iter().map_err(|e| db_err("mounts", e))? {
            let (_, v) = entry.map_err(|e| db_err("mounts", e))?;
            state.players.mounts.push(decode_mount(v.value())?);
        }
        let table = tx.open_table(guilds::GUILDS).map_err(|e| db_err("guilds", e))?;
        for entry in table.iter().map_err(|e| db_err("guilds", e))? {
            let (_, v) = entry.map_err(|e| db_err("guilds", e))?;
            state.guilds.push(guilds::decode_guild(v.value())?);
        }
        let table = tx.open_table(guilds::COLLECTORS).map_err(|e| db_err("collectors", e))?;
        for entry in table.iter().map_err(|e| db_err("collectors", e))? {
            let (_, v) = entry.map_err(|e| db_err("collectors", e))?;
            state.collectors.push(guilds::decode_collector(v.value())?);
        }
        let table = tx.open_table(houses::HOUSES).map_err(|e| db_err("houses", e))?;
        for entry in table.iter().map_err(|e| db_err("houses", e))? {
            let (_, v) = entry.map_err(|e| db_err("houses", e))?;
            state.houses.push(houses::decode_house(v.value())?);
        }
        let table = tx.open_table(houses::CHESTS).map_err(|e| db_err("chests", e))?;
        for entry in table.iter().map_err(|e| db_err("chests", e))? {
            let (_, v) = entry.map_err(|e| db_err("chests", e))?;
            state.chests.push(houses::decode_chest(v.value())?);
        }
        let table = tx.open_table(markets::LISTINGS).map_err(|e| db_err("market_listings", e))?;
        for entry in table.iter().map_err(|e| db_err("market_listings", e))? {
            let (_, v) = entry.map_err(|e| db_err("market_listings", e))?;
            state.market_listings.push(markets::decode_listing(v.value())?);
        }
        let table = tx.open_table(merchants::STANDS).map_err(|e| db_err("merchant_stands", e))?;
        for entry in table.iter().map_err(|e| db_err("merchant_stands", e))? {
            let (_, v) = entry.map_err(|e| db_err("merchant_stands", e))?;
            state.merchant_stands.push(merchants::decode_stand(v.value())?);
        }
        let table = tx.open_table(marriages::MARRIAGES).map_err(|e| db_err("marriages", e))?;
        for entry in table.iter().map_err(|e| db_err("marriages", e))? {
            let (_, v) = entry.map_err(|e| db_err("marriages", e))?;
            state.marriages.push(marriages::decode_marriage(v.value())?);
        }
        let table = tx.open_table(paddocks::PADDOCKS).map_err(|e| db_err("paddock_states", e))?;
        for entry in table.iter().map_err(|e| db_err("paddock_states", e))? {
            let (_, v) = entry.map_err(|e| db_err("paddock_states", e))?;
            state.paddocks.push(paddocks::decode_paddock(v.value())?);
        }
        let table = tx.open_table(gifts::GIFTS).map_err(|e| db_err("gifts", e))?;
        for entry in table.iter().map_err(|e| db_err("gifts", e))? {
            let (k, v) = entry.map_err(|e| db_err("gifts", e))?;
            state.gifts.push(gifts::decode_gifts(k.value(), v.value())?);
        }
        let table = tx.open_table(gifts::EATEN).map_err(|e| db_err("eaten", e))?;
        for entry in table.iter().map_err(|e| db_err("eaten", e))? {
            let (_, v) = entry.map_err(|e| db_err("eaten", e))?;
            state.eaten.push(gifts::decode_eaten(v.value())?);
        }
        let table = tx.open_table(settings::CHANNELS).map_err(|e| db_err("channels", e))?;
        for entry in table.iter().map_err(|e| db_err("channels", e))? {
            let (k, v) = entry.map_err(|e| db_err("channels", e))?;
            state.channels.push(settings::decode_channels(k.value(), v.value())?);
        }
        let table = tx.open_table(settings::SHORTCUTS).map_err(|e| db_err("shortcuts", e))?;
        for entry in table.iter().map_err(|e| db_err("shortcuts", e))? {
            let (k, v) = entry.map_err(|e| db_err("shortcuts", e))?;
            state.shortcuts.push(settings::decode_shortcuts(k.value(), v.value())?);
        }
        let table = tx.open_table(settings::JOB_OPTIONS).map_err(|e| db_err("job_options", e))?;
        for entry in table.iter().map_err(|e| db_err("job_options", e))? {
            let (k, v) = entry.map_err(|e| db_err("job_options", e))?;
            state.job_options.push(settings::decode_job_options(k.value(), v.value())?);
        }
        let table = tx.open_table(settings::WORKSHOPS).map_err(|e| db_err("workshops", e))?;
        for entry in table.iter().map_err(|e| db_err("workshops", e))? {
            let (k, v) = entry.map_err(|e| db_err("workshops", e))?;
            settings::decode_workshop(v.value())?;
            state.workshops.push(k.value() as i64);
        }
        let table = tx.open_table(settings::SALES).map_err(|e| db_err("market_sales", e))?;
        for entry in table.iter().map_err(|e| db_err("market_sales", e))? {
            let (k, v) = entry.map_err(|e| db_err("market_sales", e))?;
            state.sales.push(settings::decode_sale(k.value(), v.value())?);
        }
        let table = tx.open_table(prisms::PRISMS).map_err(|e| db_err("prisms", e))?;
        for entry in table.iter().map_err(|e| db_err("prisms", e))? {
            let (k, v) = entry.map_err(|e| db_err("prisms", e))?;
            state.prisms.push(prisms::decode_prism(k.value(), v.value())?);
        }
        let table = tx.open_table(prisms::SIDES).map_err(|e| db_err("conquest_sides", e))?;
        for entry in table.iter().map_err(|e| db_err("conquest_sides", e))? {
            let (k, v) = entry.map_err(|e| db_err("conquest_sides", e))?;
            state.conquest_sides.push(prisms::decode_side(k.value(), v.value())?);
        }
        let table = tx.open_table(FRIENDS).map_err(|e| db_err("friends", e))?;
        for entry in table.iter().map_err(|e| db_err("friends", e))? {
            let (k, v) = entry.map_err(|e| db_err("friends", e))?;
            state.friends.push((k.value().to_owned(), decode_friends(v.value())?));
        }
        let table = tx.open_table(ENEMIES).map_err(|e| db_err("enemies", e))?;
        for entry in table.iter().map_err(|e| db_err("enemies", e))? {
            let (k, v) = entry.map_err(|e| db_err("enemies", e))?;
            state.enemies.push((k.value().to_owned(), decode_friends(v.value())?));
        }
        let table = tx.open_table(BANS).map_err(|e| db_err("bans", e))?;
        for entry in table.iter().map_err(|e| db_err("bans", e))? {
            let (k, v) = entry.map_err(|e| db_err("bans", e))?;
            state.bans.push((k.value().to_owned(), decode_ban(v.value())?));
        }
        let meta = tx.open_table(META).map_err(|e| db_err("meta", e))?;
        let stored = match meta.get(NEXT_CHARACTER).map_err(|e| db_err("meta", e))? {
            Some(v) => decode_counter(v.value())?,
            None => 1,
        };
        state.bandit_last = match meta.get(BANDIT_LAST).map_err(|e| db_err("meta", e))? {
            Some(v) => {
                let (mut r, _) = Reader::new("meta", v.value(), NEWEST)?;
                let ms = r.i64()?;
                r.done("meta")?;
                Some(ms)
            }
            None => None,
        };
        let after_last = state.players.characters.iter().map(|c| c.number + 1).max().unwrap_or(1);
        state.next_character = stored.max(after_last);
        Ok(state)
    }

    /// Adds or replaces accounts, in one transaction.
    pub fn put_accounts(&self, accounts: &[Account]) -> Result<(), String> {
        check_hashes(accounts)?;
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
        raise_next_character(&tx, row.number + 1)?;
        tx.commit().map_err(|e| db_err("commit", e))
    }

    /// Deletes the character `number`, in one transaction: its row, its jobs, its zaaps and the objects of its bag
    /// (owner = its name) go. Nothing is renumbered: numbers are permanent. The bank of the account stays.
    pub fn delete_character(&self, number: u64) -> Result<(), String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        {
            let mut table = tx.open_table(CHARACTER).map_err(|e| db_err("character", e))?;
            let removed = table.remove(number).map_err(|e| db_err("character", e))?.map(|v| v.value().to_vec());
            let Some(bytes) = removed else {
                return Err(format!("store: character {number} does not exist"));
            };
            let name = decode_character(number, &bytes)?.name;
            tx.open_table(JOBS).map_err(|e| db_err("jobs", e))?.remove(number).map_err(|e| db_err("jobs", e))?;
            tx.open_table(ZAAPS).map_err(|e| db_err("zaaps", e))?.remove(number).map_err(|e| db_err("zaaps", e))?;
            let mut items = tx.open_table(ITEM).map_err(|e| db_err("item", e))?;
            let mut mine = Vec::new();
            for entry in items.iter().map_err(|e| db_err("item", e))? {
                let (k, v) = entry.map_err(|e| db_err("item", e))?;
                if decode_item(v.value())?.owner == name {
                    mine.push(k.value());
                }
            }
            for key in mine {
                items.remove(key).map_err(|e| db_err("item", e))?;
            }
        }
        tx.commit().map_err(|e| db_err("commit", e))
    }

    /// Makes the guild and collector tables hold these rows, in ONE write transaction, writing only the rows that
    /// changed (spec 53). Returns how many rows were written or removed.
    pub fn put_guilds(
        &self,
        guilds_now: &[guilds::GuildRow],
        collectors_now: &[guilds::CollectorRow],
    ) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let guilds_new = guilds_now.iter().map(|g| (u64::from(g.id), guilds::encode_guild(g))).collect();
        let collectors_new = collectors_now.iter().map(|c| (u64::from(c.id), guilds::encode_collector(c))).collect();
        let changed = sync_numbers(&tx, "guilds", guilds::GUILDS, guilds_new)?
            + sync_numbers(&tx, "collectors", guilds::COLLECTORS, collectors_new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the house and chest tables hold these rows, in ONE write transaction, writing only the rows that changed
    /// (spec 54). Returns how many rows were written or removed.
    pub fn put_houses(
        &self,
        houses_now: &[houses::HouseRow],
        chests_now: &[houses::ChestRow],
    ) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let houses_new = houses_now.iter().map(|h| (u64::from(h.id), houses::encode_house(h))).collect();
        let chests_new = chests_now.iter().map(|c| (u64::from(c.id), houses::encode_chest(c))).collect();
        let changed = sync_numbers(&tx, "houses", houses::HOUSES, houses_new)?
            + sync_numbers(&tx, "chests", houses::CHESTS, chests_new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the market listings table hold these rows, writing only the rows that changed (spec 41 §32). Returns how
    /// many rows were written or removed.
    pub fn put_markets(&self, rows: &[markets::ListingRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().map(|l| (u64::from(l.id), markets::encode_listing(l))).collect();
        let changed = sync_numbers(&tx, "market_listings", markets::LISTINGS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the merchant stands table hold these rows, writing only the rows that changed (spec 41 §33). Returns how
    /// many rows were written or removed.
    pub fn put_merchants(&self, rows: &[merchants::StandRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().map(|s| (s.character as u64, merchants::encode_stand(s))).collect();
        let changed = sync_numbers(&tx, "merchant_stands", merchants::STANDS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the marriages table hold these rows (one per married character), writing only the rows that changed
    /// (spec 41 §35). Returns how many rows were written or removed.
    pub fn put_marriages(&self, rows: &[marriages::MarriageRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().map(|m| (m.character as u64, marriages::encode_marriage(m))).collect();
        let changed = sync_numbers(&tx, "marriages", marriages::MARRIAGES, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the paddock states table hold these rows, writing only the rows that changed (spec 52 §7.1).
    pub fn put_paddocks(&self, rows: &[paddocks::PaddockRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().map(|p| (u64::from(p.map), paddocks::encode_paddock(p))).collect();
        let changed = sync_numbers(&tx, "paddock_states", paddocks::PADDOCKS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the gifts table hold these rows (an account with no gift has no row), writing only the rows that changed
    /// (spec 41 §3c).
    pub fn put_gifts(&self, rows: &[gifts::GiftsRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new =
            rows.iter().filter(|g| !g.gifts.is_empty()).map(|g| (g.account.clone(), gifts::encode_gifts(g))).collect();
        let changed = sync_texts(&tx, "gifts", gifts::GIFTS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the table of the objects eaten by mimibiotes hold these rows, writing only the rows that changed.
    pub fn put_eaten(&self, rows: &[gifts::EatenRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().map(|e| (u64::from(e.number), gifts::encode_eaten(e))).collect();
        let changed = sync_numbers(&tx, "eaten", gifts::EATEN, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the table of chat channels hold these rows, writing only the rows that changed (spec 41 §4f).
    pub fn put_channels(&self, rows: &[settings::ChannelsRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().map(|c| (c.character as u64, settings::encode_channels(c))).collect();
        let changed = sync_numbers(&tx, "channels", settings::CHANNELS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the shortcut table hold these rows (a character with an empty bar has no row), writing only the rows
    /// that changed (spec 41 §33).
    pub fn put_shortcuts(&self, rows: &[settings::ShortcutsRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows
            .iter()
            .filter(|s| !s.places.is_empty())
            .map(|s| (s.character as u64, settings::encode_shortcuts(s)))
            .collect();
        let changed = sync_numbers(&tx, "shortcuts", settings::SHORTCUTS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the job options table hold these rows, writing only the rows that changed (spec 45 §15).
    pub fn put_job_options(&self, rows: &[settings::JobOptionsRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows
            .iter()
            .filter(|j| !j.jobs.is_empty())
            .map(|j| (j.character as u64, settings::encode_job_options(j)))
            .collect();
        let changed = sync_numbers(&tx, "job_options", settings::JOB_OPTIONS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the table of the open public workshops hold these characters (spec 41 §33).
    pub fn put_workshops(&self, characters: &[i64]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = characters.iter().map(|c| (*c as u64, settings::encode_workshop())).collect();
        let changed = sync_numbers(&tx, "workshops", settings::WORKSHOPS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the table of the market sales hold these rows, writing only the rows that changed (spec 41 §32).
    pub fn put_sales(&self, rows: &[settings::SaleRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().map(|s| (u64::from(s.model), settings::encode_sale(s))).collect();
        let changed = sync_numbers(&tx, "market_sales", settings::SALES, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the table of the prisms hold these rows, writing only the rows that changed (spec 41 §35).
    pub fn put_prisms(&self, rows: &[prisms::PrismRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().map(|p| (u64::from(p.id.unsigned_abs()), prisms::encode_prism(p))).collect();
        let changed = sync_numbers(&tx, "prisms", prisms::PRISMS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the table of the sides of the subareas and areas hold these rows, writing only the rows that changed
    /// (spec 41 §28).
    pub fn put_conquest_sides(&self, rows: &[prisms::SideRow]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().map(|s| (s.key(), prisms::encode_side(s))).collect();
        let changed = sync_numbers(&tx, "conquest_sides", prisms::SIDES, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Keeps the nickname of one account, in one transaction. False when the account does not exist.
    pub fn set_account_nickname(&self, name: &str, nickname: &str) -> Result<bool, String> {
        self.change_account(name, |a| a.nickname = nickname.to_owned())
    }

    /// Keeps the secret question of one account, in one transaction. False when the account does not exist.
    pub fn set_account_question(&self, name: &str, question: &str) -> Result<bool, String> {
        self.change_account(name, |a| a.question = question.to_owned())
    }

    /// Keeps the answer to the secret question of one account. False when the account does not exist.
    pub fn set_account_answer(&self, name: &str, answer: &str) -> Result<bool, String> {
        self.change_account(name, |a| a.answer = answer.to_owned())
    }

    /// Keeps the points of one account (format 14). False when the account does not exist.
    pub fn set_account_points(&self, name: &str, points: u64) -> Result<bool, String> {
        self.change_account(name, |a| a.points = points)
    }

    /// The answer and the points of one account, read alone; none for an account the store does not hold.
    pub fn account_secrets(&self, name: &str) -> Result<Option<(String, u64)>, String> {
        let tx = self.db.begin_read().map_err(|e| db_err("begin", e))?;
        let table = tx.open_table(ACCOUNT).map_err(|e| db_err("account", e))?;
        let Some(found) = table.get(name).map_err(|e| db_err("account", e))? else {
            return Ok(None);
        };
        let account = decode_account(name, found.value())?;
        Ok(Some((account.answer, account.points)))
    }

    fn change_account(&self, name: &str, change: impl FnOnce(&mut Account)) -> Result<bool, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let found = {
            let mut table = tx.open_table(ACCOUNT).map_err(|e| db_err("account", e))?;
            let old = table.get(name).map_err(|e| db_err("account", e))?.map(|v| v.value().to_vec());
            match old {
                Some(bytes) => {
                    let mut account = decode_account(name, &bytes)?;
                    change(&mut account);
                    table.insert(name, encode_account(&account).as_slice()).map_err(|e| db_err("account", e))?;
                    true
                }
                None => false,
            }
        };
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(found)
    }

    /// Makes the friends table hold these rows (account, friend accounts), writing only the rows that changed (spec 23
    /// §4). Returns how many rows were written or removed.
    pub fn put_friends(&self, rows: &[(String, Vec<String>)]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().filter(|(_, f)| !f.is_empty()).map(|(a, f)| (a.clone(), encode_friends(f))).collect();
        let changed = sync_texts(&tx, "friends", FRIENDS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Like [`Store::put_friends`], for the enemies table.
    pub fn put_enemies(&self, rows: &[(String, Vec<String>)]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().filter(|(_, f)| !f.is_empty()).map(|(a, f)| (a.clone(), encode_friends(f))).collect();
        let changed = sync_texts(&tx, "enemies", ENEMIES, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the bans table hold these rows (account, second the ban ends or `None`), writing only what changed
    /// (spec 51 §8). Returns how many rows were written or removed.
    pub fn put_bans(&self, rows: &[(String, Option<u64>)]) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let new = rows.iter().map(|(a, until)| (a.clone(), encode_ban(*until))).collect();
        let changed = sync_texts(&tx, "bans", BANS, new)?;
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Notes the millisecond the bandit group popped last (spec 49 §17). Returns whether the number changed.
    pub fn put_bandit_last(&self, ms: i64) -> Result<bool, String> {
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        let mut w = Writer::new(NEWEST);
        w.i64(ms);
        let bytes = w.finish();
        let changed = {
            let mut meta = tx.open_table(META).map_err(|e| db_err("meta", e))?;
            let same =
                meta.get(BANDIT_LAST).map_err(|e| db_err("meta", e))?.is_some_and(|v| v.value() == bytes.as_slice());
            if !same {
                meta.insert(BANDIT_LAST, bytes.as_slice()).map_err(|e| db_err("meta", e))?;
            }
            !same
        };
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changed)
    }

    /// Makes the player tables hold `players`, in ONE write transaction, writing only the rows that changed. A failure
    /// aborts it and leaves the tables as they were.
    pub fn save_players(&self, players: &Players) -> Result<Changes, String> {
        self.write_players(players, |_| Ok(()))
    }

    /// Like [`Store::save_players`], and `check` runs inside the transaction after the writes: when it fails the
    /// transaction is aborted (used by the import and by the tests of atomicity).
    pub fn write_players(
        &self,
        players: &Players,
        check: impl FnOnce(&Players) -> Result<(), String>,
    ) -> Result<Changes, String> {
        self.write_all(&[], players, check)
    }

    /// The one-time import: adds or replaces `accounts` and writes the player tables, in ONE transaction. Refused
    /// (nothing written) when the store already has characters, so a second import never overwrites played state.
    pub fn import(&self, accounts: &[Account], players: &Players) -> Result<(), String> {
        if !self.load()?.players.characters.is_empty() {
            return Err("store: it already has characters; the import does not overwrite them".into());
        }
        self.write_all(accounts, players, |_| Ok(())).map(|_| ())
    }

    fn write_all(
        &self,
        accounts: &[Account],
        players: &Players,
        check: impl FnOnce(&Players) -> Result<(), String>,
    ) -> Result<Changes, String> {
        check_hashes(accounts)?;
        let tx = self.db.begin_write().map_err(|e| db_err("begin", e))?;
        {
            let mut table = tx.open_table(ACCOUNT).map_err(|e| db_err("account", e))?;
            for a in accounts {
                table.insert(a.name.as_str(), encode_account(a).as_slice()).map_err(|e| db_err("account", e))?;
            }
        }
        let mut changes = Changes::default();
        let characters = players.characters.iter().map(|c| (c.number, encode_character(c))).collect();
        changes.characters = sync_numbers(&tx, "character", CHARACTER, characters)?;
        let jobs = players.jobs.iter().filter(|(_, jobs)| !jobs.is_empty());
        changes.jobs = sync_numbers(&tx, "jobs", JOBS, jobs.map(|(n, jobs)| (*n, encode_jobs(jobs))).collect())?;
        let items = players.items.iter().map(|i| (u64::from(i.id), encode_item(i))).collect();
        changes.items = sync_numbers(&tx, "item", ITEM, items)?;
        let banks = players.banks.iter().filter(|(_, kamas)| *kamas > 0);
        changes.banks = sync_banks(&tx, banks.map(|(a, kamas)| (a.clone(), encode_bank(*kamas))).collect())?;
        let zaaps = players.zaaps.iter().filter(|(_, maps)| !maps.is_empty());
        changes.zaaps = sync_numbers(&tx, "zaaps", ZAAPS, zaaps.map(|(n, maps)| (*n, encode_zaaps(maps))).collect())?;
        let pets = players.pets.iter().map(|p| (u64::from(p.item), encode_pet(p))).collect();
        changes.pets = sync_numbers(&tx, "pets", PETS, pets)?;
        let mounts = players.mounts.iter().map(|m| (u64::from(m.id), encode_mount(m))).collect();
        changes.mounts = sync_numbers(&tx, "mounts", MOUNTS, mounts)?;
        raise_next_character(&tx, players.characters.iter().map(|c| c.number + 1).max().unwrap_or(1))?;
        if let Err(e) = check(players) {
            let _ = tx.abort();
            return Err(e);
        }
        tx.commit().map_err(|e| db_err("commit", e))?;
        Ok(changes)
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
                    group: 2,
                    mount_share: 35,
                    quests: Vec::new(),
                    spells: vec![(143, 2)],
                    traits: [0, 12, 0, 0, 0, 30],
                    capital: 0,
                    spell_points: 0,
                    alignment: AlignmentRow::default(),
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
                    group: -1,
                    mount_share: 0,
                    quests: Vec::new(),
                    spells: Vec::new(),
                    traits: [0; 6],
                    capital: 0,
                    spell_points: 0,
                    alignment: AlignmentRow::default(),
                },
            ],
            jobs: vec![(1, vec![(2, 10), (24, 0)])],
            items: vec![
                ItemRow {
                    owner: "@conta".into(),
                    id: 3,
                    model: 8,
                    quantity: 1,
                    position: Some(1),
                    effects: "".into(),
                    well: 0,
                },
                ItemRow {
                    owner: "Bow".into(),
                    id: 9,
                    model: 7,
                    quantity: 2,
                    position: None,
                    effects: "7d#1#2".into(),
                    well: 4,
                },
            ],
            banks: vec![("conta".into(), 500)],
            zaaps: vec![(1, vec![1001, 1100, 900])],
            mounts: vec![MountRow {
                id: 5,
                owner: "Bow".into(),
                color: 10,
                sex: 1,
                name: "Rex".into(),
                level: 3,
                exp: 99_999,
                fatigue: 12,
                energy: -4,
                maturity: 1000,
                love: 7500,
                endurance: 100,
                state: -2000,
                reproduction: -1,
                size: 50,
                savage: true,
                ancestors: "?,?".into(),
                capacities: vec![1, 8],
                equipped: true,
                stable: Some(8743),
                raising: true,
                fecundated: 1_700_000_000_000,
                couple: 6,
            }],
            pets: vec![PetRow {
                item: 1,
                model: 7000,
                last_meal: 1_700_000_000_000,
                meals: 1,
                life: 9,
                corpulence: -2,
                potion: true,
            }],
        }
    }

    #[test]
    fn every_record_round_trips_and_objects_come_back_by_number() {
        let store = Store::in_memory().unwrap();
        store.save_players(&sample()).unwrap();
        assert_eq!(store.load().unwrap().players, sample());
    }

    #[test]
    fn an_item_record_of_version_1_has_no_well_and_version_2_keeps_it() {
        let mut w = Writer::new(1);
        w.text("Bow").u32(9).u32(7).u32(2);
        w.option(None::<u8>, |w, p| {
            w.u8(p);
        });
        w.text("7d#1#2");
        let old = decode_item(&w.finish()).unwrap();
        assert_eq!(old.well, 0, "a record written before the column existed has no well");
        assert_eq!(old.effects, "7d#1#2");
        let mut kept = old;
        kept.well = 4;
        assert_eq!(decode_item(&encode_item(&kept)).unwrap(), kept);
        kept.well = -3;
        assert_eq!(decode_item(&encode_item(&kept)).unwrap().well, -3, "the column is a signed number");
        let mut newer = encode_item(&kept);
        newer[0] = 3;
        assert!(decode_item(&newer).unwrap_err().contains("unknown record version"));
    }

    #[test]
    fn friends_are_written_per_account_and_read_back() {
        let store = Store::in_memory().unwrap();
        let rows = vec![("ana".to_owned(), vec!["bia".to_owned(), "caio".to_owned()])];
        assert_eq!(store.put_friends(&rows).unwrap(), 1);
        assert_eq!(store.load().unwrap().friends, rows);
        assert_eq!(store.put_friends(&rows).unwrap(), 0, "equal rows are not written");
        assert_eq!(store.put_friends(&[("ana".to_owned(), vec![])]).unwrap(), 1, "an empty list removes the row");
        assert!(store.load().unwrap().friends.is_empty());
    }

    #[test]
    fn enemies_are_written_per_account_and_read_back() {
        let store = Store::in_memory().unwrap();
        let rows = vec![("ana".to_owned(), vec!["bia".to_owned()])];
        assert_eq!(store.put_enemies(&rows).unwrap(), 1);
        let loaded = store.load().unwrap();
        assert_eq!((loaded.enemies, loaded.friends.is_empty()), (rows.clone(), true));
        assert_eq!(store.put_enemies(&[]).unwrap(), 1, "no rows removes the old one");
        assert!(store.load().unwrap().enemies.is_empty());
    }

    #[test]
    fn bans_are_written_per_account_and_read_back() {
        let store = Store::in_memory().unwrap();
        let rows = vec![("ana".to_owned(), Some(500)), ("bia".to_owned(), None)];
        assert_eq!(store.put_bans(&rows).unwrap(), 2);
        assert_eq!(store.load().unwrap().bans, rows);
        assert_eq!(store.put_bans(&rows).unwrap(), 0, "equal rows are not written");
        assert_eq!(store.put_bans(&rows[1..]).unwrap(), 1, "a lifted ban removes the row");
        assert_eq!(store.load().unwrap().bans, rows[1..]);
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

    fn account(clear: &str) -> Account {
        Account {
            name: "conta".into(),
            password_hash: password::hash(clear).unwrap(),
            nickname: "Nick".into(),
            question: String::new(),
            answer: String::new(),
            points: 0,
        }
    }

    #[test]
    fn a_clear_password_is_refused_by_every_write_of_accounts() {
        let store = Store::in_memory().unwrap();
        let clear = Account {
            name: "conta".into(),
            password_hash: "segredo".into(),
            nickname: "Nick".into(),
            question: String::new(),
            answer: String::new(),
            points: 0,
        };
        let error = store.put_accounts(std::slice::from_ref(&clear)).unwrap_err();
        assert!(error.contains("not a hash"), "{error}");
        assert!(store.import(std::slice::from_ref(&clear), &sample()).unwrap_err().contains("not a hash"));
        let state = store.load().unwrap();
        assert!(state.accounts.is_empty() && state.players.characters.is_empty(), "nothing was written");
        store.put_accounts(&[account("segredo")]).unwrap();
        assert!(password::verify("segredo", &store.load().unwrap().accounts[0].password_hash));
    }

    #[test]
    fn a_format_2_file_gets_its_clear_passwords_hashed() {
        let path = std::env::temp_dir().join(format!("store-hash-{}.redb", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let db = Database::create(&path).unwrap();
            let tx = db.begin_write().unwrap();
            {
                let mut meta = tx.open_table(META).unwrap();
                let mut w = Writer::new(NEWEST);
                w.u32(2);
                meta.insert("format", w.finish().as_slice()).unwrap();
                let mut accounts = tx.open_table(ACCOUNT).unwrap();
                let mut w = Writer::new(1);
                w.text("senha-antiga").text("Nick");
                accounts.insert("conta", w.finish().as_slice()).unwrap();
            }
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        let accounts = store.load().unwrap().accounts;
        assert_eq!(accounts.len(), 1);
        assert!(password::is_hash(&accounts[0].password_hash), "no clear text is left");
        assert!(password::verify("senha-antiga", &accounts[0].password_hash), "the old password still enters");
        assert_eq!(accounts[0].nickname, "Nick");
        drop(store);
        let again = Store::open(&path).unwrap();
        assert_eq!(again.load().unwrap().accounts, accounts, "a second open does not hash the hash again");
        drop(again);
        std::fs::remove_file(&path).unwrap();
    }

    fn item(owner: &str, id: u32) -> ItemRow {
        ItemRow { owner: owner.into(), id, model: 1, quantity: 1, position: None, effects: "".into(), well: 0 }
    }

    #[test]
    fn saving_the_same_snapshot_again_writes_nothing() {
        let store = Store::in_memory().unwrap();
        let first = store.save_players(&sample()).unwrap();
        assert_eq!(first, Changes { characters: 2, jobs: 1, items: 2, banks: 1, zaaps: 1, pets: 1, mounts: 1 });
        assert_eq!(store.save_players(&sample()).unwrap().total(), 0);
    }

    #[test]
    fn an_action_of_one_character_writes_only_its_rows() {
        let store = Store::in_memory().unwrap();
        let mut players = sample();
        players.items.push(item("Ação", 20));
        store.save_players(&players).unwrap();
        // Bow earns kamas, learns a zaap and loses an object: Ação's rows are not part of the write
        players.characters[0].kamas += 5;
        players.zaaps[0].1.push(77);
        players.items.retain(|i| i.id != 9);
        let changes = store.save_players(&players).unwrap();
        assert_eq!(changes, Changes { characters: 1, jobs: 0, items: 1, banks: 0, zaaps: 1, pets: 0, mounts: 0 });
        assert_eq!(store.load().unwrap().players, players);
        // a new object for Ação touches one object row and nothing of Bow
        players.items.push(item("Ação", 21));
        let changes = store.save_players(&players).unwrap();
        assert_eq!(changes, Changes { items: 1, ..Changes::default() });
    }

    #[test]
    fn a_row_missing_from_the_snapshot_is_removed_and_a_duplicate_object_number_is_refused() {
        let store = Store::in_memory().unwrap();
        store.save_players(&sample()).unwrap();
        let mut players = sample();
        players.characters.pop();
        players.banks.clear();
        let changes = store.save_players(&players).unwrap();
        assert_eq!(changes, Changes { characters: 1, banks: 1, ..Changes::default() });
        assert_eq!(store.load().unwrap().players, Players { jobs: sample().jobs, ..players.clone() });
        let mut twice = players.clone();
        twice.items.push(item("Bow", 9));
        let error = store.save_players(&twice).unwrap_err();
        assert!(error.contains("appears twice"), "{error}");
        assert_eq!(store.load().unwrap().players.items, players.items, "the refused save left the old state");
    }

    #[test]
    fn an_older_file_is_backed_up_before_migrating_and_a_current_one_is_not() {
        let path = std::env::temp_dir().join(format!("store-backup-{}.redb", std::process::id()));
        let backup = backup_path(&path);
        let fresh = std::env::temp_dir().join(format!("store-fresh-{}.redb", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&backup);
        let _ = std::fs::remove_file(&fresh);
        {
            let db = Database::create(&path).unwrap();
            let tx = db.begin_write().unwrap();
            {
                let mut meta = tx.open_table(META).unwrap();
                let mut w = Writer::new(NEWEST);
                w.u32(14);
                meta.insert("format", w.finish().as_slice()).unwrap();
                tx.open_table(BANK).unwrap().insert("conta", encode_bank(700).as_slice()).unwrap();
            }
            tx.commit().unwrap();
        }
        let original = std::fs::read(&path).unwrap();
        let store = Store::open(&path).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), original, "the backup is the whole file before the migration");
        let loaded = store.load().unwrap();
        assert_eq!(loaded.players.banks, vec![("conta".into(), 700)]);
        let tx = store.db.begin_read().unwrap();
        let meta = tx.open_table(META).unwrap();
        let bytes = meta.get("format").unwrap().unwrap().value().to_vec();
        drop(meta);
        drop(tx);
        assert_eq!(Reader::new("meta", &bytes, NEWEST).unwrap().0.u32().unwrap(), FORMAT);
        drop(store);
        std::fs::write(&backup, b"kept").unwrap();
        let reopened = Store::open(&path).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), b"kept", "opening a current file does not replace the backup");
        drop(reopened);
        let created = Store::open(&fresh).unwrap();
        assert!(!backup_path(&fresh).exists(), "a new file has nothing to back up");
        drop(created);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&backup).unwrap();
        std::fs::remove_file(&fresh).unwrap();
    }

    #[test]
    fn a_failed_backup_refuses_the_open_and_leaves_the_old_file_untouched() {
        let path = std::env::temp_dir().join(format!("store-backup-fail-{}.redb", std::process::id()));
        let backup = backup_path(&path);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir_all(&backup);
        {
            let db = Database::create(&path).unwrap();
            let tx = db.begin_write().unwrap();
            {
                let mut meta = tx.open_table(META).unwrap();
                let mut w = Writer::new(NEWEST);
                w.u32(14);
                meta.insert("format", w.finish().as_slice()).unwrap();
            }
            tx.commit().unwrap();
        }
        let original = std::fs::read(&path).unwrap();
        std::fs::create_dir(&backup).unwrap();
        let error = Store::open(&path).unwrap_err();
        assert!(error.contains("cannot back up"), "{error}");
        assert_eq!(std::fs::read(&path).unwrap(), original, "the migration did not run without the backup");
        std::fs::remove_dir(&backup).unwrap();
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_format_1_file_gets_its_objects_rekeyed_by_number() {
        let path = std::env::temp_dir().join(format!("store-migrate-{}.redb", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let db = Database::create(&path).unwrap();
            let tx = db.begin_write().unwrap();
            {
                let mut meta = tx.open_table(META).unwrap();
                let mut w = Writer::new(NEWEST);
                w.u32(1);
                meta.insert("format", w.finish().as_slice()).unwrap();
                let mut items = tx.open_table(ITEM).unwrap();
                // the old key was the place in the list
                items.insert(0, encode_item(&item("Bow", 9)).as_slice()).unwrap();
                items.insert(1, encode_item(&item("Bow", 3)).as_slice()).unwrap();
            }
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        let ids: Vec<u32> = store.load().unwrap().players.items.iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![3, 9]);
        assert_eq!(
            store
                .save_players(&Players { items: vec![item("Bow", 3), item("Bow", 9)], ..Default::default() })
                .unwrap()
                .items,
            0
        );
        drop(store);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_format_3_file_opens_as_format_4_and_its_characters_have_no_group() {
        let path = std::env::temp_dir().join(format!("store-group-{}.redb", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut row = sample().characters[0].clone();
        row.group = -1;
        row.mount_share = 0;
        row.spells.clear();
        row.traits = [0; 6];
        {
            let db = Database::create(&path).unwrap();
            let tx = db.begin_write().unwrap();
            {
                let mut meta = tx.open_table(META).unwrap();
                let mut w = Writer::new(NEWEST);
                w.u32(3);
                meta.insert("format", w.finish().as_slice()).unwrap();
                // a version 1 record: drop the group, the mount percent, the empty quest list (version 4) and the
                // empty spell list (version 5) and the six base points (version 6)
                let mut old = encode_character(&row);
                old.truncate(old.len() - 58);
                old[0] = 1;
                tx.open_table(CHARACTER).unwrap().insert(row.number, old.as_slice()).unwrap();
            }
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(store.load().unwrap().players.characters, vec![row.clone()]);
        let mut admin = row.clone();
        admin.group = 2;
        store.save_players(&Players { characters: vec![admin.clone()], ..Default::default() }).unwrap();
        assert_eq!(store.load().unwrap().players.characters, vec![admin]);
        drop(store);
        let reopened = Store::open(&path).unwrap();
        let tx = reopened.db.begin_read().unwrap();
        let meta = tx.open_table(META).unwrap();
        let found = meta.get("format").unwrap().unwrap().value().to_vec();
        assert_eq!(Reader::new("meta", &found, NEWEST).unwrap().0.u32().unwrap(), FORMAT);
        drop(meta);
        drop(tx);
        drop(reopened);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_version_4_character_record_loads_with_no_spell_levels() {
        let mut row = sample().characters[0].clone();
        row.spells.clear();
        row.traits = [0; 6];
        // a version 4 record is the current one without the trailing (empty) spell list and the base points
        let mut old = encode_character(&row);
        old.truncate(old.len() - 46);
        old[0] = 4;
        assert_eq!(decode_character(row.number, &old).unwrap(), row);
        // the current version keeps the raised levels (spec 41 §4l)
        row.spells = vec![(143, 2)];
        assert_eq!(decode_character(row.number, &encode_character(&row)).unwrap(), row);
    }

    #[test]
    fn a_version_5_character_record_loads_with_no_base_points_and_version_6_keeps_them() {
        let mut row = sample().characters[0].clone();
        row.traits = [0; 6];
        // a version 5 record is the current one without the trailing six base points
        let mut old = encode_character(&row);
        old.truncate(old.len() - 42);
        old[0] = 5;
        assert_eq!(decode_character(row.number, &old).unwrap(), row);
        row.traits = [3, 12, 0, 0, 7, 30];
        assert_eq!(decode_character(row.number, &encode_character(&row)).unwrap(), row);
    }

    #[test]
    fn a_version_6_character_record_loads_with_no_unspent_points_and_version_7_keeps_them() {
        let mut row = sample().characters[0].clone();
        row.capital = 0;
        row.spell_points = 0;
        // a version 6 record is the current one without the two trailing numbers
        let mut old = encode_character(&row);
        old.truncate(old.len() - 18);
        old[0] = 6;
        assert_eq!(decode_character(row.number, &old).unwrap(), row);
        row.capital = 195;
        row.spell_points = 39;
        assert_eq!(decode_character(row.number, &encode_character(&row)).unwrap(), row);
    }

    #[test]
    fn a_version_7_character_record_is_neutral_and_version_8_keeps_the_alignment() {
        let mut row = sample().characters[0].clone();
        // a version 7 record is the current one without the trailing alignment (ten bytes)
        let mut old = encode_character(&row);
        old.truncate(old.len() - 10);
        old[0] = 7;
        assert_eq!(decode_character(row.number, &old).unwrap(), row, "no alignment: neutral");
        row.alignment = AlignmentRow { side: 2, honor: 3100, dishonor: 4, wings: true };
        assert_eq!(decode_character(row.number, &encode_character(&row)).unwrap(), row);
    }

    #[test]
    fn a_format_4_file_opens_as_format_6_with_no_pets_and_no_mounts() {
        let path = std::env::temp_dir().join(format!("store-pets-{}.redb", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let db = Database::create(&path).unwrap();
            let tx = db.begin_write().unwrap();
            {
                let mut meta = tx.open_table(META).unwrap();
                let mut w = Writer::new(NEWEST);
                w.u32(4);
                meta.insert("format", w.finish().as_slice()).unwrap();
            }
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert!(store.load().unwrap().players.pets.is_empty());
        assert!(store.load().unwrap().players.mounts.is_empty());
        let pet = sample().pets[0].clone();
        let mount = sample().mounts[0].clone();
        store
            .save_players(&Players { pets: vec![pet.clone()], mounts: vec![mount.clone()], ..Default::default() })
            .unwrap();
        assert_eq!(store.load().unwrap().players.pets, vec![pet]);
        assert_eq!(store.load().unwrap().players.mounts, vec![mount]);
        drop(store);
        let reopened = Store::open(&path).unwrap();
        assert_eq!(reopened.load().unwrap().players.pets.len(), 1, "the pet survives a reopening");
        drop(reopened);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_format_6_file_moves_the_mount_percent_to_the_character_that_carries_the_mount() {
        let path = std::env::temp_dir().join(format!("store-share-{}.redb", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut carrier = sample().characters[0].clone();
        carrier.mount_share = 0;
        carrier.spells.clear();
        let mut other = sample().characters[1].clone();
        other.mount_share = 0;
        let mut worn = sample().mounts[0].clone();
        worn.owner = carrier.name.clone();
        worn.stable = None;
        (worn.raising, worn.fecundated, worn.couple) = (false, -1, -1);
        let mut stabled = worn.clone();
        stabled.id = worn.id + 1;
        stabled.owner = other.name.clone();
        stabled.equipped = false;
        {
            let db = Database::create(&path).unwrap();
            let tx = db.begin_write().unwrap();
            {
                let mut meta = tx.open_table(META).unwrap();
                let mut w = Writer::new(NEWEST);
                w.u32(6);
                meta.insert("format", w.finish().as_slice()).unwrap();
                // version 2 records: the character without the percent or the quest list; the mount with the percent at its end
                let mut table = tx.open_table(CHARACTER).unwrap();
                for row in [&carrier, &other] {
                    let mut old = encode_character(row);
                    old.truncate(old.len() - 54);
                    old[0] = 2;
                    table.insert(row.number, old.as_slice()).unwrap();
                }
                let mut table = tx.open_table(MOUNTS).unwrap();
                for (row, share) in [(&worn, 45u32), (&stabled, 60)] {
                    let mut old = encode_mount(row);
                    old.truncate(old.len() - 17); // the version 4 tail: raising, gestation date, mate
                    old.pop(); // a version 1 record has no stable (a missing one is a single byte)
                    old.extend_from_slice(&share.to_le_bytes());
                    old[0] = 1;
                    table.insert(u64::from(row.id), old.as_slice()).unwrap();
                }
            }
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        let loaded = store.load().unwrap().players;
        let share_of = |name: &str| loaded.characters.iter().find(|c| c.name == name).unwrap().mount_share;
        assert_eq!(share_of(&carrier.name), 45, "the percent of the mount it carries");
        assert_eq!(share_of(&other.name), 0, "a mount in a stable gives none");
        assert_eq!(loaded.mounts.len(), 2);
        assert!(loaded.mounts.contains(&worn) && loaded.mounts.contains(&stabled));
        drop(store);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_version_4_character_keeps_its_quests_and_a_version_3_one_has_none() {
        let mut row = sample().characters[0].clone();
        row.quests = vec![
            QuestProgressRow { quest: 1, step: 10, done: vec![100], finished: false },
            QuestProgressRow { quest: 9, step: 11, done: vec![102], finished: true },
        ];
        let store = Store::in_memory().unwrap();
        store.save_players(&Players { characters: vec![row.clone()], ..Default::default() }).unwrap();
        assert_eq!(store.load().unwrap().players.characters, vec![row.clone()]);

        let mut bare = row.clone();
        bare.quests.clear();
        bare.spells.clear();
        bare.traits = [0; 6];
        let mut old = encode_character(&bare);
        old.truncate(old.len() - 50);
        old[0] = 3;
        assert_eq!(decode_character(bare.number, &old).unwrap(), bare, "version 3 has no quest book");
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
    fn delete_character_renumbers_nothing_and_removes_its_own_rows() {
        let store = Store::in_memory().unwrap();
        let mut players = sample();
        let mut third = players.characters[0].clone();
        third.number = 3;
        third.name = "Terceiro".into();
        players.characters.push(third.clone());
        players.jobs.push((3, vec![(11, 5)]));
        players.zaaps.push((3, vec![1001]));
        players.items.push(ItemRow {
            owner: "Terceiro".into(),
            id: 11,
            model: 1,
            quantity: 1,
            position: None,
            effects: "".into(),
            well: 0,
        });
        players.items.push(ItemRow {
            owner: "Ação".into(),
            id: 12,
            model: 1,
            quantity: 1,
            position: None,
            effects: "".into(),
            well: 0,
        });
        store.save_players(&Players { characters: players.characters[..2].to_vec(), ..players.clone() }).unwrap();
        store.put_character(&third).unwrap();
        store.delete_character(2).unwrap();
        let state = store.load().unwrap();
        let names: Vec<_> = state.players.characters.iter().map(|c| (c.number, c.name.as_str())).collect();
        assert_eq!(names, vec![(1, "Bow"), (3, "Terceiro")]);
        assert_eq!(state.players.jobs, vec![(1, vec![(2, 10), (24, 0)]), (3, vec![(11, 5)])]);
        assert_eq!(state.players.zaaps, vec![(1, vec![1001, 1100, 900]), (3, vec![1001])]);
        let owners: Vec<_> = state.players.items.iter().map(|i| i.owner.as_str()).collect();
        assert_eq!(owners, vec!["@conta", "Bow", "Terceiro"], "only the bag of the deleted one went");
        assert_eq!(state.next_character, 4);
        assert!(store.delete_character(2).unwrap_err().contains("does not exist"));
    }

    #[test]
    fn the_counter_never_goes_down_not_even_after_deleting_the_last_one() {
        let path = std::env::temp_dir().join(format!("store-counter-{}.redb", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let store = Store::open(&path).unwrap();
            assert_eq!(store.load().unwrap().next_character, 1);
            store.save_players(&sample()).unwrap();
            assert_eq!(store.load().unwrap().next_character, 3);
            store.delete_character(2).unwrap();
            assert_eq!(store.load().unwrap().next_character, 3, "number 2 is not handed out again");
        }
        let again = Store::open(&path).unwrap();
        assert_eq!(again.load().unwrap().next_character, 3);
        drop(again);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn import_writes_accounts_and_players_together_and_never_overwrites() {
        let store = Store::in_memory().unwrap();
        let account = account("p");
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
        let account = account("p");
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
    fn the_last_bandit_pop_is_written_once_and_read_back() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.load().unwrap().bandit_last, None);
        assert!(store.put_bandit_last(1_700_000_000_000).unwrap());
        assert!(!store.put_bandit_last(1_700_000_000_000).unwrap(), "the same instant is not written again");
        assert_eq!(store.load().unwrap().bandit_last, Some(1_700_000_000_000));
        assert!(store.put_bandit_last(1_700_000_100_000).unwrap());
        assert_eq!(store.load().unwrap().bandit_last, Some(1_700_000_100_000));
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
