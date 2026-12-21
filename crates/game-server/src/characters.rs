//! Characters of the game server. The player state lives in the store (`ESPECIFICACOES/49-gravacao.md`); the text below is
//! the old file form, still read by `Characters::parse` (tests and the one-time import): one line per character,
//! `account:name:breed:gender:level:color1:color2:color3`, optionally followed by `:map:cell` (where the character
//! stands; without it the server's start place) and then `:xp:kamas:life` (experience, kamas and life left after the last
//! fight, `-1` for full life; written once a fight has given experience, see spec 41 §4n), and then the energy (spec 41
//! §15), `:map:cell:xp:kamas:life:energy`. Colors are decimal, `-1` means none. Last, once the character has a job,
//! `j<job>,<experience>;...` (spec 45 §17). Ids are the line numbers (from 1) for text, and the permanent numbers of the store rows.

use crate::alignment::Standing;
use crate::energy::{self, MAX_ENERGY};
use crate::experience::{Levels, MAX_LEVEL};
use crate::persist::StoreHandle;
use crate::session::Places;
use retro_protocol::ids::{BreedId, CharacterId, Color, Gender};
use retro_protocol::server::CreationRefusal;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use store::{CharacterRow, Store};

/// Most characters one account keeps.
pub const MAX_PER_ACCOUNT: usize = 5;

/// From this level on, deleting needs the secret answer. The file keeps no answer yet, so such a character stays.
const SECRET_ANSWER_LEVEL: u32 = 20;

/// Highest class number (the twelve classes).
const LAST_BREED: u16 = 12;

/// Words a character name may not contain.
const BANNED_IN_NAMES: [&str; 5] = ["modo", "admin", "putain", "administrateur", "puta"];

/// Name rules, in our words: 3 to 20 characters, letters (without accent) and hyphens, at most six hyphens, no three
/// equal letters in a row, and no banned word. Case does not matter.
pub(crate) fn valid_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let length = lower.chars().count();
    if !(3..=20).contains(&length) || !lower.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
        return false;
    }
    if lower.chars().filter(|c| *c == '-').count() > 6 {
        return false;
    }
    let letters: Vec<char> = lower.chars().filter(|c| c.is_ascii_lowercase()).collect();
    if letters.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]) {
        return false;
    }
    !BANNED_IN_NAMES.iter().any(|word| lower.contains(word))
}

/// The stats a full morph imposes (the numbers of the morph's list, in the order of the table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MorphStats {
    pub life: i64,
    pub ap: i64,
    pub mp: i64,
    pub vitality: i64,
    pub wisdom: i64,
    pub strength: i64,
    pub intelligence: i64,
    pub chance: i64,
    pub agility: i64,
    pub initiative: i64,
    /// The sheet is the morph's alone: the worn objects count for nothing while it lasts.
    pub own_stats: bool,
    /// The morph ends with the first fight that ends in a dungeon.
    pub dungeon: bool,
}

/// A full morph worn by a character: the spell list it shows in place of the class's and the stats it imposes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullMorph {
    pub id: u32,
    pub spells: Vec<crate::spells::Starting>,
    pub stats: Option<MorphStats>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Character {
    pub id: CharacterId,
    pub account: String,
    pub name: String,
    pub breed: BreedId,
    /// 0 or 1, as the protocol has it.
    pub gender: u8,
    pub level: u32,
    pub colors: [Color; 3],
    /// Map and cell where the character stands, when the line gives them.
    pub place: Option<(u32, i32)>,
    /// Life left after the last fight; None until a fight, then full life.
    pub life: Option<i64>,
    /// Total experience; None for a line without it (then the level's own floor, see `progress`).
    pub xp: Option<u64>,
    /// Kamas won in the fights (0 at first).
    pub kamas: u64,
    /// Unspent characteristic points. A level just gained adds the points of spec 42 §3. A line does not keep them.
    pub capital: u32,
    /// Unspent spell points. A level just gained adds the points of spec 42 §3. A line does not keep them.
    pub spell_points: u32,
    /// Base vitality bought with characteristic points (spec 42 §3). It adds to the life at most. The store keeps it; a line does not.
    pub vitality: u32,
    /// Base points bought with characteristic points, in the order of the `As` groups (strength, vitality, wisdom, chance,
    /// agility, intelligence); the vitality slot stays 0 (see `vitality`). The store keeps them; a line does not.
    pub base_traits: [u32; 6],
    /// Levels of the spells raised with spell points (spec 41 §4l): `(spell, level)`; the others stay at the class level. A
    /// line does not keep it.
    pub spell_levels: Vec<(u32, u8)>,
    /// Energy (spec 41 §15): 0 to `MAX_ENERGY`, or `energy::DEAD` for a character dead by energy. A line without it has
    /// the maximum.
    pub energy: i64,
    /// Save point (spec 41 §22): the map and cell the character goes back to after a lost fight. None for a line
    /// without it: then the place of the start of the server (`--start`) is the save point, see `save_point_or`.
    pub save_point: Option<(u32, i32)>,
    /// The jobs the line gives, as (job, experience) in the order of their places; empty for a line without them. The
    /// job book takes them at the start (spec 45 §17).
    pub jobs: Vec<(u32, u64)>,
    /// Administration group (spec 51); -1 for none.
    pub group: i32,
    /// The percent (0 to 90) of the fight experience given to the mount (spec 52 §4); 0 at first.
    pub mount_share: u32,
    /// The alignment, honor, dishonor and wings (spec 41 §28). Neutral for a line, which does not keep them.
    pub standing: Standing,
    /// The full morph the character wears (spec 46 §30): its own spell list and stat sheet while it lasts. Kept in memory.
    pub full_morph: Option<FullMorph>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Characters(Vec<Character>, StoreHandle, i64, HashMap<CharacterId, Regen>, HashMap<CharacterId, u64>);

/// Milliseconds for one life point outside a fight, standing (spec 41 §15b).
pub const REGEN_STANDING_MS: u64 = 2000;
/// Milliseconds for one life point outside a fight, sitting (spec 41 §15b).
pub const REGEN_SITTING_MS: u64 = 1000;

/// Where the life regeneration of a character stands: the server clock (ms) it counts from and whether it sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Regen {
    pub since: u64,
    pub sitting: bool,
}

impl Regen {
    pub fn interval(self) -> u64 {
        if self.sitting {
            REGEN_SITTING_MS
        } else {
            REGEN_STANDING_MS
        }
    }
}

impl Characters {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut out: Vec<Character> = Vec::new();
        let mut names = HashSet::new();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("line {}: {msg}", number + 1);
            let mut fields: Vec<&str> = line.split(':').collect();
            let mut jobs_field = None;
            let mut group = -1;
            while fields.len() > 8 {
                match fields.last() {
                    Some(f) if f.starts_with('j') && jobs_field.is_none() => jobs_field = fields.pop(),
                    Some(f) if f.starts_with('g') && f[1..].parse::<i32>().is_ok() => {
                        group = f[1..].parse().unwrap_or(-1);
                        fields.pop();
                    }
                    _ => break,
                }
            }
            let jobs = match jobs_field {
                Some(field) => jobs_of(&field[1..]).ok_or_else(|| at("jobs: job,experience pairs"))?,
                None => Vec::new(),
            };
            if !matches!(fields.len(), 8 | 10 | 13 | 14 | 16) {
                return Err(at(
                    "expected account:name:breed:gender:level:color1:color2:color3[:map:cell[:xp:kamas:life[:energy[:save map:save cell]]]]",
                ));
            }
            let [account, name, breed, gender, level, c1, c2, c3] = fields[..8] else { unreachable!("checked above") };
            if account.is_empty() || name.is_empty() {
                return Err(at("empty account or name"));
            }
            if !names.insert(name.to_owned()) {
                return Err(at("name used twice"));
            }
            let breed: u16 = breed.parse().map_err(|_| at("breed: not a number"))?;
            let gender: u8 = gender.parse().ok().filter(|g| *g <= 1).ok_or_else(|| at("gender: 0 or 1"))?;
            let level: u32 = level.parse().ok().filter(|l| *l >= 1).ok_or_else(|| at("level: 1 or more"))?;
            let colors = [
                color(c1).ok_or_else(|| at("color1"))?,
                color(c2).ok_or_else(|| at("color2"))?,
                color(c3).ok_or_else(|| at("color3"))?,
            ];
            let place_of = |map: &str, cell: &str| -> Result<(u32, i32), String> {
                let map: u32 = map.parse().map_err(|_| at("map: not a number"))?;
                let cell: i32 = cell.parse().ok().filter(|c| *c >= 0).ok_or_else(|| at("cell: 0 or more"))?;
                Ok((map, cell))
            };
            let (place, progress, energy, save_point) = match &fields[8..] {
                [] => (None, None, MAX_ENERGY, None),
                [map, cell] => (Some(place_of(map, cell)?), None, MAX_ENERGY, None),
                [map, cell, xp, kamas, life, rest @ ..] => {
                    let place = place_of(map, cell)?;
                    let xp: u64 = xp.parse().map_err(|_| at("xp: not a number"))?;
                    let kamas: u64 = kamas.parse().map_err(|_| at("kamas: not a number"))?;
                    let life: i64 = life.parse().map_err(|_| at("life: not a number"))?;
                    let parse_energy = |energy: &str| {
                        energy
                            .parse::<i64>()
                            .ok()
                            .filter(|e| energy::is_valid(*e))
                            .ok_or_else(|| at("energy: -1 or 0 to 10000"))
                    };
                    let (energy, save_point) = match rest {
                        [] => (MAX_ENERGY, None),
                        [energy] => (parse_energy(energy)?, None),
                        [energy, map, cell] => (
                            parse_energy(energy)?,
                            Some(place_of(map, cell).map_err(|_| at("save point: map and cell"))?),
                        ),
                        _ => unreachable!("checked above"),
                    };
                    (Some(place), Some((xp, kamas, life)), energy, save_point)
                }
                _ => unreachable!("checked above"),
            };
            out.push(Character {
                id: CharacterId(out.len() as i64 + 1),
                account: account.into(),
                name: name.into(),
                breed: BreedId(breed),
                gender,
                level,
                colors,
                place,
                life: progress.and_then(|(_, _, life)| (life >= 0).then_some(life)),
                xp: progress.map(|(xp, _, _)| xp),
                kamas: progress.map_or(0, |(_, kamas, _)| kamas),
                capital: 0,
                spell_points: 0,
                vitality: 0,
                base_traits: [0; 6],
                spell_levels: Vec::new(),
                energy,
                save_point,
                jobs,
                group,
                mount_share: 0,
                standing: Standing::default(),
                full_morph: None,
            });
        }
        let next = out.len() as i64 + 1;
        Ok(Characters(out, StoreHandle::default(), next, HashMap::new(), HashMap::new()))
    }

    /// Every character, in the order of the file.
    pub fn all(&self) -> impl Iterator<Item = &Character> {
        self.0.iter()
    }

    /// The characters of the store rows (`jobs` by character number), written back to `store` from now on.
    pub fn from_rows(store: Arc<Store>, rows: &[CharacterRow], jobs: &[(u64, Vec<(u32, u64)>)], next: u64) -> Self {
        let characters: Vec<Character> = rows
            .iter()
            .map(|row| Character {
                id: CharacterId(row.number as i64),
                account: row.account.clone(),
                name: row.name.clone(),
                breed: BreedId(row.breed),
                gender: row.gender,
                level: row.level,
                colors: row.colors.map(|c| if c < 0 { Color::NONE } else { Color(Some(c as u32)) }),
                place: row.place,
                life: row.life.filter(|life| *life >= 0),
                xp: row.xp,
                kamas: row.kamas,
                capital: row.capital,
                spell_points: row.spell_points,
                vitality: row.traits[1],
                base_traits: std::array::from_fn(|i| if i == 1 { 0 } else { row.traits[i] }),
                spell_levels: row.spells.clone(),
                energy: row.energy,
                save_point: row.save_point,
                group: row.group,
                mount_share: row.mount_share,
                standing: Standing::of_row(row.alignment),
                full_morph: None,
                jobs: jobs.iter().find(|(number, _)| *number == row.number).map(|(_, j)| j.clone()).unwrap_or_default(),
            })
            .collect();
        let next = (next as i64).max(characters.iter().map(|c| c.id.0 + 1).max().unwrap_or(1));
        Characters(characters, StoreHandle::new(store), next, HashMap::new(), HashMap::new())
    }

    /// Writes to `store` from now on (the characters given as text have none).
    pub fn attach(mut self, store: Arc<Store>) -> Self {
        self.1 = StoreHandle::new(store);
        self
    }

    /// The store the characters are written to, if any.
    pub fn store(&self) -> Option<&Arc<Store>> {
        self.1.get()
    }

    /// The save point of a character (spec 41 §22): its own, else `start` (the place of the start of the server).
    pub fn save_point_or(&self, id: CharacterId, start: (u32, i32)) -> Option<(u32, i32)> {
        self.0.iter().find(|c| c.id == id).map(|c| c.save_point.unwrap_or(start))
    }

    /// Sets the save point of a character (spec 41 §22), kept in memory until the next `save_places`. The point goes to
    /// the file with the experience, so a character without experience keeps it in memory only. Returns the point kept,
    /// None when the character does not exist.
    pub fn set_save_point(&mut self, id: CharacterId, place: (u32, i32)) -> Option<(u32, i32)> {
        let c = self.0.iter_mut().find(|c| c.id == id)?;
        c.save_point = Some(place);
        Some(place)
    }

    /// Sets the life of a character (spec 41 §23), kept in memory until the next `save_places`. Returns the life kept,
    /// None when the character does not exist.
    pub fn set_life(&mut self, id: CharacterId, life: i64) -> Option<i64> {
        let c = self.0.iter_mut().find(|c| c.id == id)?;
        c.life = Some(life);
        Some(life)
    }

    /// The visit of a character to a tavern map (spec 41 §15, item 7): `Some(ms)` is the server clock when it came in,
    /// None when it is not in one. Not kept in the file.
    pub fn tavern_since(&self, id: CharacterId) -> Option<u64> {
        self.4.get(&id).copied()
    }

    /// Starts (`Some`) or ends (`None`) the tavern visit of a character.
    pub fn set_tavern(&mut self, id: CharacterId, since: Option<u64>) {
        match since {
            Some(ms) => self.4.insert(id, ms),
            None => self.4.remove(&id),
        };
    }

    /// The life regeneration of a character, None before the first count.
    pub fn regen_of(&self, id: CharacterId) -> Option<Regen> {
        self.3.get(&id).copied()
    }

    /// Starts the life regeneration of a character at `now_ms`, standing (spec 41 §15b): after a fight or a revive.
    pub fn start_regen(&mut self, id: CharacterId, now_ms: u64) {
        self.3.insert(id, Regen { since: now_ms, sitting: false });
    }

    /// Gives the life points the time since the last count earned, up to `max_life` (spec 41 §15b). A character that
    /// never fought (life None) or has no count is full or untouched. Returns the points gained.
    pub fn regain_life(&mut self, id: CharacterId, max_life: i64, now_ms: u64) -> i64 {
        let Some(regen) = self.3.get(&id).copied() else { return 0 };
        let Some(c) = self.0.iter_mut().find(|c| c.id == id) else { return 0 };
        let Some(life) = c.life else { return 0 };
        let steps = i64::try_from(now_ms.saturating_sub(regen.since) / regen.interval()).unwrap_or(i64::MAX);
        let gained = steps.min((max_life - life).max(0));
        c.life = Some(life + gained);
        // the count starts again at each reading: the part of an interval not yet complete is lost
        self.3.insert(id, Regen { since: now_ms, ..regen });
        gained
    }

    /// Sits or stands the character (spec 41 §15b), after counting what the old way earned. Returns the points gained
    /// and the new interval in ms; None when the character does not exist or already is so.
    pub fn set_sitting(&mut self, id: CharacterId, sitting: bool, max_life: i64, now_ms: u64) -> Option<(i64, u64)> {
        self.get(id)?;
        let was = self.3.get(&id).is_some_and(|r| r.sitting);
        if was == sitting {
            return None;
        }
        self.3.entry(id).or_insert(Regen { since: now_ms, sitting: false });
        let gained = self.regain_life(id, max_life, now_ms);
        let regen = self.3.get_mut(&id)?;
        regen.sitting = sitting;
        Some((gained, regen.interval()))
    }

    /// Sets the energy of a character (spec 41 §15), kept in memory until the next `save_places`. Returns the energy
    /// kept, None when the character does not exist.
    pub fn set_energy(&mut self, id: CharacterId, energy: i64) -> Option<i64> {
        let c = self.0.iter_mut().find(|c| c.id == id)?;
        c.energy = energy;
        Some(energy)
    }

    /// The store rows of the characters (spec 49 §3): the place is the one in `stored`, else the character's own.
    /// Experience, kamas, life, energy and the save point are always written.
    pub fn rows(&self, stored: &Places) -> Vec<CharacterRow> {
        let stored = stored.lock().unwrap_or_else(|p| p.into_inner());
        self.0.iter().map(|c| row_of(c, stored.get(&c.id).copied().or(c.place))).collect()
    }

    /// Adds a character of level 1 to `account` (its row to the store, when there is one). Refusals: name used on
    /// the server, in any account (`NameTaken`); name or class not valid, or an account without a name (`Failed`);
    /// `MAX_PER_ACCOUNT` characters already (`AccountFull`). Returns the new id (the next of the counter, which never goes back).
    pub fn create(
        &mut self,
        account: &str,
        name: &str,
        breed: BreedId,
        gender: Gender,
        colors: [Color; 3],
    ) -> Result<CharacterId, CreationRefusal> {
        if self.0.iter().any(|c| c.name.eq_ignore_ascii_case(name)) {
            return Err(CreationRefusal::NameTaken);
        }
        if account.is_empty() || account.contains(':') || !valid_name(name) || !(1..=LAST_BREED).contains(&breed.0) {
            return Err(CreationRefusal::Failed);
        }
        if self.of_account(account).count() >= MAX_PER_ACCOUNT {
            return Err(CreationRefusal::AccountFull);
        }
        let id = CharacterId(self.2);
        let character = Character {
            id,
            account: account.into(),
            name: name.into(),
            breed,
            gender: gender.number(),
            level: 1,
            colors,
            place: None,
            life: None,
            xp: None,
            kamas: 0,
            capital: 0,
            spell_points: 0,
            vitality: 0,
            base_traits: [0; 6],
            spell_levels: Vec::new(),
            energy: MAX_ENERGY,
            save_point: None,
            jobs: Vec::new(),
            group: -1,
            mount_share: 0,
            standing: Standing::default(),
            full_morph: None,
        };
        if let Some(store) = self.1.get() {
            store.put_character(&row_of(&character, None)).map_err(|error| {
                eprintln!("game-server: the character was not written: {error}");
                CreationRefusal::Failed
            })?;
        }
        self.0.push(character);
        self.2 += 1;
        Ok(id)
    }

    /// Deletes a character of `account`: its row, jobs, zaaps and bag leave the store and nothing is renumbered (the id
    /// is permanent and never handed out again). Its place in `places` is forgotten. Refused (false) when the character is not
    /// of the account, is level `SECRET_ANSWER_LEVEL` or more, or the store cannot be written.
    pub fn delete(&mut self, account: &str, id: CharacterId, places: &Places) -> bool {
        self.delete_answered(account, id, places, false)
    }

    /// The answer the account keeps to its secret question, and its points, read from the store; none without a store.
    pub fn account_secrets(&self, account: &str) -> Option<(String, u64)> {
        self.1.get()?.account_secrets(account).ok().flatten()
    }

    /// Takes `points` from the points of the account, written to the store at once. False when the account has fewer,
    /// when it has none in the store, or when the store cannot be written; then nothing is taken.
    pub fn spend_points(&self, account: &str, points: u64) -> bool {
        let Some(store) = self.1.get() else {
            return false;
        };
        let Ok(Some((_, kept))) = store.account_secrets(account) else {
            return false;
        };
        kept >= points && store.set_account_points(account, kept - points).unwrap_or(false)
    }

    /// Like `delete`, with whether the client gave the right answer to the secret question: a character of level
    /// `SECRET_ANSWER_LEVEL` or more goes only then.
    pub fn delete_answered(&mut self, account: &str, id: CharacterId, places: &Places, answered: bool) -> bool {
        let Some(level) = self.get(id).filter(|c| c.account == account).map(|c| c.level) else {
            return false;
        };
        if level >= SECRET_ANSWER_LEVEL && !answered {
            return false;
        }
        if let Some(store) = self.1.get() {
            if let Err(error) = store.delete_character(id.0 as u64) {
                eprintln!("game-server: the character was not deleted: {error}");
                return false;
            }
        }
        self.0.retain(|c| c.id != id);
        places.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
        true
    }

    /// The characters of one account, in file order.
    pub fn of_account<'a>(&'a self, account: &'a str) -> impl Iterator<Item = &'a Character> + 'a {
        self.0.iter().filter(move |c| c.account == account)
    }

    pub fn get(&self, id: CharacterId) -> Option<&Character> {
        self.0.iter().find(|c| c.id == id)
    }

    pub fn get_mut(&mut self, id: CharacterId) -> Option<&mut Character> {
        self.0.iter_mut().find(|c| c.id == id)
    }

    /// The character called `name` (names do not differ by case).
    pub fn named(&self, name: &str) -> Option<&Character> {
        self.0.iter().find(|c| c.name.eq_ignore_ascii_case(name))
    }

    /// Gives the character a new name; false when another character already has it (any letter case) or the
    /// character does not exist. Spec 51 §8 (`RENAMEPERSO`: the game does not check the letters of the new name).
    pub fn rename(&mut self, id: CharacterId, new: &str) -> bool {
        if new.is_empty() || self.0.iter().any(|c| c.id != id && c.name.eq_ignore_ascii_case(new)) {
            return false;
        }
        match self.get_mut(id) {
            Some(c) => {
                c.name = new.to_owned();
                true
            }
            None => false,
        }
    }

    /// After a fight: the life left, the experience and kamas won. The experience of a line without it starts at the floor
    /// of its level. The level follows the experience and never goes down. Returns the old and the new level (None when
    /// the character does not exist). Kept in memory until the next `save_places`.
    pub fn progress(
        &mut self,
        id: CharacterId,
        life: i64,
        xp_won: u64,
        kamas_won: u64,
        levels: &Levels,
    ) -> Option<(u32, u32)> {
        let c = self.0.iter_mut().find(|c| c.id == id)?;
        let before = c.level;
        let base = c.xp.unwrap_or_else(|| levels.floor_xp(before));
        let xp = base.saturating_add(xp_won);
        c.xp = Some(xp);
        c.kamas = c.kamas.saturating_add(kamas_won);
        c.life = Some(life);
        c.level = levels.level_for(xp).max(before).min(MAX_LEVEL);
        c.grant_level_points(before);
        Some((before, c.level))
    }
}

/// The places of the spell bar of the game: two rows of seven.
pub const BAR_PLACES: u8 = 14;

impl Character {
    /// The spells of the class at the level of the character (the starting ones and those learned on the way up), with
    /// the grades raised by spell points (spec 41 §4l).
    pub fn known_spells(&self, classes: &crate::spells::ClassSpells) -> Vec<crate::spells::Starting> {
        if let Some(morph) = &self.full_morph {
            return morph.spells.clone();
        }
        let raised = |spell| self.spell_levels.iter().find(|(s, _)| *s == spell).map(|(_, level)| *level);
        let base = classes.at_level(self.breed.0, self.level);
        let mut known: Vec<crate::spells::Starting> =
            base.iter().map(|k| crate::spells::Starting { level: raised(k.spell).unwrap_or(k.level), ..*k }).collect();
        // a spell learned on the way up takes the first free place of the spell bar, in the order it was learned, as
        // the author plays the game ("era para estar preenchido"); the reference leaves it off the bar (place 126)
        let mut taken: Vec<u8> = known.iter().map(|k| k.place).filter(|p| (1..=BAR_PLACES).contains(p)).collect();
        for k in known.iter_mut().filter(|k| !(1..=BAR_PLACES).contains(&k.place)) {
            if let Some(free) = (1..=BAR_PLACES).find(|p| !taken.contains(p)) {
                k.place = free;
                taken.push(free);
            }
        }
        known
    }

    /// Adds the characteristic and spell points of the levels just gained (spec 42 §3).
    pub fn grant_level_points(&mut self, before: u32) {
        let gained = self.level.saturating_sub(before);
        if gained == 0 {
            return;
        }
        let (capital, spells) = crate::formulas::level_points(gained);
        self.capital = self.capital.saturating_add(capital);
        self.spell_points = self.spell_points.saturating_add(spells);
    }
}

fn row_of(c: &Character, place: Option<(u32, i32)>) -> CharacterRow {
    CharacterRow {
        number: c.id.0 as u64,
        account: c.account.clone(),
        name: c.name.clone(),
        breed: c.breed.0,
        gender: c.gender,
        level: c.level,
        colors: c.colors.map(|color| color.0.map_or(-1, |v| v as i32)),
        place,
        xp: c.xp,
        kamas: c.kamas,
        life: c.life,
        energy: c.energy,
        save_point: c.save_point,
        group: c.group,
        mount_share: c.mount_share,
        quests: Vec::new(),
        spells: c.spell_levels.clone(),
        traits: std::array::from_fn(|i| if i == 1 { c.vitality } else { c.base_traits[i] }),
        capital: c.capital,
        spell_points: c.spell_points,
        alignment: c.standing.row(),
    }
}

/// The jobs of a line, without its `j`: `job,experience` pairs separated by `;`. None when one pair is not two numbers.
fn jobs_of(text: &str) -> Option<Vec<(u32, u64)>> {
    text.split(';')
        .map(|pair| {
            let (job, xp) = pair.split_once(',')?;
            Some((job.parse().ok()?, xp.parse().ok()?))
        })
        .collect()
}

fn color(text: &str) -> Option<Color> {
    if text == "-1" {
        return Some(Color::NONE);
    }
    Color::from_decimal(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::BankKamas;
    use crate::energy;
    use crate::gather::JobBook;
    use crate::inventories::Inventories;
    use crate::persist::testing::{reload, stored};
    use crate::zaaps::KnownZaaps;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[test]
    fn lines_become_characters_with_ids_from_one() {
        let c = Characters::parse("# comentario\nconta:Bow:2:0:5:-1:-1:-1\n\nconta:Breeze:4:1:1:255:-1:-1\n").unwrap();
        assert_eq!(c.0.len(), 2);
        assert_eq!(c.get(CharacterId(2)).unwrap().name, "Breeze");
        assert_eq!(c.get(CharacterId(1)).unwrap().colors, [Color::NONE; 3]);
        assert_eq!(c.get(CharacterId(2)).unwrap().colors[0], Color(Some(255)));
        assert_eq!(c.of_account("conta").count(), 2);
        assert_eq!(c.of_account("outra").count(), 0);
    }

    #[test]
    fn place_is_optional_and_comes_last() {
        let c = Characters::parse("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1:1001:300\n").unwrap();
        assert_eq!(c.get(CharacterId(1)).unwrap().place, None);
        assert_eq!(c.get(CharacterId(2)).unwrap().place, Some((1001, 300)));
    }

    /// Writes the characters the way an action does (one transaction) and reads them back from the store.
    fn save_and_reload(c: &Characters, places: &Places, jobs: &JobBook) -> Characters {
        let none = (&Inventories::default(), &BankKamas::default(), &KnownZaaps::default());
        crate::persist::save_parts(c, places, jobs, none.0, none.1, none.2, &crate::quests::QuestBooks::default())
            .unwrap();
        crate::persist::load(c.store().unwrap().clone()).unwrap().characters
    }

    #[test]
    fn saved_places_go_to_the_store_and_the_other_characters_stay() {
        let (characters, store) = stored("# topo\nconta:Bow:2:0:5:-1:-1:-1\n\nconta:Breeze:4:1:1:-1:-1:-1:1001:300\n");
        let places: Places = Mutex::new(HashMap::from([(CharacterId(1), (1002, 45))]));
        let again = save_and_reload(&characters, &places, &JobBook::default());
        assert_eq!(again.get(CharacterId(1)).unwrap().place, Some((1002, 45)));
        assert_eq!(again.get(CharacterId(2)).unwrap().place, Some((1001, 300)));
        assert_eq!(reload(&store).characters.all().count(), 2);
        // without a store nothing is written
        let loose = Characters::parse("conta:Bow:2:0:5:-1:-1:-1\n").unwrap();
        crate::persist::save_parts(
            &loose,
            &places,
            &JobBook::default(),
            &Inventories::default(),
            &BankKamas::default(),
            &KnownZaaps::default(),
            &crate::quests::QuestBooks::default(),
        )
        .unwrap();
    }

    #[test]
    fn bought_base_points_and_vitality_survive_a_save_and_a_fresh_character_has_none() {
        let (mut characters, _store) = stored("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1\n");
        {
            let bow = characters.get_mut(CharacterId(1)).unwrap();
            bow.vitality = 12;
            bow.base_traits = [3, 0, 5, 0, 7, 30];
        }
        let again = save_and_reload(&characters, &Places::default(), &JobBook::default());
        let bow = again.get(CharacterId(1)).unwrap();
        assert_eq!((bow.vitality, bow.base_traits), (12, [3, 0, 5, 0, 7, 30]));
        let breeze = again.get(CharacterId(2)).unwrap();
        assert_eq!((breeze.vitality, breeze.base_traits), (0, [0; 6]), "an old row loads with zeros");
    }

    #[test]
    fn the_alignment_survives_a_save_and_an_old_row_is_neutral() {
        let (mut characters, _store) = stored("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1\n");
        let given = Standing { side: 2, honor: 3100, dishonor: 4, wings: false };
        characters.get_mut(CharacterId(1)).unwrap().standing = given;
        let again = save_and_reload(&characters, &Places::default(), &JobBook::default());
        assert_eq!(again.get(CharacterId(1)).unwrap().standing, given);
        assert_eq!(again.get(CharacterId(2)).unwrap().standing, Standing::default());
    }

    #[test]
    fn unspent_characteristic_and_spell_points_survive_a_save() {
        let (mut characters, _store) = stored("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1\n");
        {
            let bow = characters.get_mut(CharacterId(1)).unwrap();
            bow.capital = 195;
            bow.spell_points = 39;
        }
        let again = save_and_reload(&characters, &Places::default(), &JobBook::default());
        let bow = again.get(CharacterId(1)).unwrap();
        assert_eq!((bow.capital, bow.spell_points), (195, 39));
        let breeze = again.get(CharacterId(2)).unwrap();
        assert_eq!((breeze.capital, breeze.spell_points), (0, 0));
    }

    #[test]
    fn bad_lines_are_refused_with_the_line_number() {
        for bad in [
            "conta:Bow:2:0:5:-1:-1",
            "conta:Bow:x:0:5:-1:-1:-1",
            "conta:Bow:2:2:5:-1:-1:-1",
            "conta:Bow:2:0:0:-1:-1:-1",
            "conta:Bow:2:0:5:zz:-1:-1",
            "conta:Bow:2:0:5:-1:-1:-1\nconta:Bow:4:0:1:-1:-1:-1",
            "conta:Bow:2:0:5:-1:-1:-1:1001",
            "conta:Bow:2:0:5:-1:-1:-1:1001:-4",
            "conta:Bow:2:0:5:-1:-1:-1:1001:2:120:33:-1:10001",
            "conta:Bow:2:0:5:-1:-1:-1:1001:2:120:33:-1:-2",
            "conta:Bow:2:0:5:-1:-1:-1:1001:2:120:33:-1:zz",
        ] {
            let err = Characters::parse(bad).unwrap_err();
            assert!(err.starts_with("line "), "{err}");
        }
    }

    #[test]
    fn a_line_with_experience_is_read_and_an_old_line_gets_none() {
        let c = Characters::parse("conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1\nconta:Bolt:2:0:1:1:2:-1\n").unwrap();
        let first = c.get(CharacterId(1)).unwrap();
        assert_eq!(
            (first.level, first.place, first.xp, first.kamas, first.life),
            (5, Some((7, 9)), Some(120), 33, None)
        );
        let second = c.get(CharacterId(2)).unwrap();
        assert_eq!((second.place, second.xp, second.kamas, second.life), (None, None, 0, None));
        assert!(Characters::parse("conta:Bow:2:0:5:1:2:-1:7:9:120\n").is_err());
    }

    #[test]
    fn a_fight_saves_level_experience_kamas_and_life_and_old_lines_stay_readable() {
        let (mut c, _store) = stored("# c\nconta:Bow:2:0:1:1:2:-1\nconta:Bolt:2:0:1:1:2:-1:4:5\n");
        let levels = Levels::parse("1:0\n2:100\n3:600\n").unwrap();
        assert_eq!(c.progress(CharacterId(1), 40, 700, 25, &levels), Some((1, 3)));
        let places = Places::default();
        places.lock().unwrap().insert(CharacterId(1), (1001, 200));
        let again = save_and_reload(&c, &places, &JobBook::default());
        let bow = again.get(CharacterId(1)).unwrap();
        assert_eq!(
            (bow.level, bow.xp, bow.kamas, bow.life, bow.place),
            (3, Some(700), 25, Some(40), Some((1001, 200)))
        );
        assert_eq!(bow.energy, energy::MAX_ENERGY);
        let bolt = again.get(CharacterId(2)).unwrap();
        assert_eq!((bolt.level, bolt.place, bolt.xp), (1, Some((4, 5)), None), "the other character is as it was");
    }

    #[test]
    fn energy_is_the_fourteenth_field_and_an_old_line_has_the_maximum() {
        let c = Characters::parse(
            "conta:Bow:2:0:5:1:2:-1\nconta:Bolt:2:0:5:1:2:-1:7:9:120:33:-1:4000\nconta:Dune:2:0:5:1:2:-1:7:9:120:33:-1:-1\n",
        )
        .unwrap();
        assert_eq!(c.get(CharacterId(1)).unwrap().energy, energy::MAX_ENERGY);
        assert_eq!(c.get(CharacterId(2)).unwrap().energy, 4000);
        assert_eq!(c.get(CharacterId(3)).unwrap().energy, energy::DEAD);
    }

    #[test]
    fn a_fight_saves_the_energy_and_a_new_character_starts_full() {
        let (mut c, _store) = stored("conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:4000\n");
        assert_eq!(c.set_energy(CharacterId(1), 3950), Some(3950));
        assert_eq!(c.set_energy(CharacterId(9), 1), None);
        let again = save_and_reload(&c, &Places::default(), &JobBook::default());
        assert_eq!(again.get(CharacterId(1)).unwrap().energy, 3950);
        let mut created = Characters::parse("conta:Bow:2:0:5:1:2:-1\n").unwrap();
        let id = created.create("conta", "Bolt", BreedId(2), Gender::Male, [Color::NONE; 3]).unwrap();
        assert_eq!(created.get(id).unwrap().energy, energy::MAX_ENERGY);
    }

    #[test]
    fn a_life_set_after_the_phoenix_is_kept_and_read_back() {
        let (mut c, _store) = stored("conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:0\n");
        assert_eq!(c.set_life(CharacterId(1), 1), Some(1));
        assert_eq!(c.set_life(CharacterId(9), 1), None);
        let again = save_and_reload(&c, &Places::default(), &JobBook::default());
        assert_eq!(again.get(CharacterId(1)).unwrap().life, Some(1));
    }

    #[test]
    fn the_save_point_is_the_sixteenth_field_and_an_old_line_takes_the_start() {
        let (mut c, _store) =
            stored("conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:4000:1002:77\nconta:Ash:2:0:5:1:2:-1:7:9:120:33:-1:4000\n");
        assert_eq!(c.get(CharacterId(1)).unwrap().save_point, Some((1002, 77)));
        assert_eq!(c.save_point_or(CharacterId(2), (1001, 300)), Some((1001, 300)), "an old line has no save point");
        assert_eq!(c.save_point_or(CharacterId(1), (1001, 300)), Some((1002, 77)));
        assert_eq!(c.save_point_or(CharacterId(9), (1001, 300)), None);
        assert_eq!(c.set_save_point(CharacterId(2), (1003, 5)), Some((1003, 5)));
        let again = save_and_reload(&c, &Places::default(), &JobBook::default());
        assert_eq!(again.get(CharacterId(1)).unwrap().save_point, Some((1002, 77)));
        assert_eq!(again.get(CharacterId(2)).unwrap().save_point, Some((1003, 5)));
        assert!(
            Characters::parse("conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:4000:1002\n").is_err(),
            "a save point has two fields"
        );
        assert!(Characters::parse("conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:4000:x:77\n").is_err());
        let created = Characters::parse("conta:Bow:2:0:5:1:2:-1\n").unwrap();
        assert_eq!(created.get(CharacterId(1)).unwrap().save_point, None);
    }

    #[test]
    fn experience_never_lowers_the_level_and_a_line_without_experience_starts_at_its_floor() {
        let mut c = Characters::parse("conta:Bow:2:0:2:1:2:-1\n").unwrap();
        let levels = Levels::parse("1:0\n2:100\n3:600\n").unwrap();
        assert_eq!(c.progress(CharacterId(1), 50, 5, 0, &levels), Some((2, 2)));
        assert_eq!(c.get(CharacterId(1)).unwrap().xp, Some(105));
        assert_eq!(c.progress(CharacterId(1), 50, 0, 0, &Levels::default()), Some((2, 2)));
        assert_eq!(c.progress(CharacterId(9), 50, 0, 0, &levels), None);
    }

    #[test]
    fn jobs_are_read_last_and_an_old_line_has_none() {
        let c = Characters::parse("conta:Bow:2:0:5:-1:-1:-1:j2,300;11,0\nconta:Bolt:2:0:1:-1:-1:-1:4:9:0:0:-1:j2,5\nconta:Bee:2:0:1:-1:-1:-1\n").unwrap();
        assert_eq!(c.get(CharacterId(1)).unwrap().jobs, vec![(2, 300), (11, 0)]);
        let bolt = c.get(CharacterId(2)).unwrap();
        assert_eq!((bolt.place, bolt.xp, bolt.jobs.clone()), (Some((4, 9)), Some(0), vec![(2, 5)]));
        assert!(c.get(CharacterId(3)).unwrap().jobs.is_empty());
        assert!(Characters::parse("conta:Bow:2:0:5:-1:-1:-1:j2;11\n").is_err(), "a pair without its experience");
    }

    #[test]
    fn saved_jobs_come_back_with_their_experience_and_the_places_of_the_jobs() {
        let (c, _store) = stored("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1:1001:300\n");
        let mut book = JobBook::default();
        book.learn(1, 13, 1, 0);
        book.learn(1, 2, 1, 0);
        book.learn(1, 43, 1, 0);
        book.restore(&crate::jobs::GatherTable::default(), 1, &[(13, 40), (2, 7), (43, 0)]);
        let again = save_and_reload(&c, &Places::default(), &book);
        assert_eq!(
            again.get(CharacterId(1)).unwrap().jobs,
            vec![(13, 40), (2, 7), (43, 0)],
            "the jobs are kept in the order of their places: 13 takes the first common place"
        );
        assert!(again.get(CharacterId(2)).unwrap().jobs.is_empty());
    }

    const ORIGINAL: &str = "# topo\nacct1:Bow:2:0:5:-1:-1:-1\n\nacct2:Breeze:4:1:1:255:-1:-1:1001:300\n";
    const NO_COLORS: [Color; 3] = [Color::NONE; 3];

    #[test]
    fn created_character_is_appended_and_the_other_rows_stay() {
        let (mut characters, store) = stored(ORIGINAL);
        let colors = [Color(Some(255)), Color::NONE, Color(Some(10))];
        let id = characters.create("acct1", "Tester", BreedId(3), Gender::Female, colors).unwrap();
        assert_eq!(id, CharacterId(3));
        // the store reads back the same, and the other characters are as they were
        let reread = reload(&store).characters;
        assert_eq!(reread.get(id).unwrap().name, "Tester");
        assert_eq!((reread.get(id).unwrap().breed, reread.get(id).unwrap().gender), (BreedId(3), 1));
        assert_eq!(reread.get(id).unwrap().colors, colors);
        assert_eq!(reread.of_account("acct1").count(), 2);
        assert_eq!(reread.get(CharacterId(2)).unwrap().place, Some((1001, 300)));
    }

    #[test]
    fn creation_refusals_name_taken_name_and_class_invalid_account_full() {
        let mut characters = Characters::parse(ORIGINAL).unwrap();
        let taken = characters.create("acct3", "bow", BreedId(1), Gender::Male, NO_COLORS);
        assert_eq!(taken, Err(CreationRefusal::NameTaken));
        for breed in [0, 13] {
            let refused = characters.create("acct1", "Tester", BreedId(breed), Gender::Male, NO_COLORS);
            assert_eq!(refused, Err(CreationRefusal::Failed), "class {breed}");
        }
        for name in ["Ab", "Te5ter", "Tessster", "Admin", "Ana--------------------"] {
            let refused = characters.create("acct1", name, BreedId(1), Gender::Male, NO_COLORS);
            assert_eq!(refused, Err(CreationRefusal::Failed), "name {name}");
        }
        for name in ["Aaron", "Bruno", "Carla", "Denis"] {
            characters.create("acct1", name, BreedId(1), Gender::Male, NO_COLORS).unwrap();
        }
        assert_eq!(characters.of_account("acct1").count(), 5);
        let full = characters.create("acct1", "Edson", BreedId(1), Gender::Male, NO_COLORS);
        assert_eq!(full, Err(CreationRefusal::AccountFull));
        // another account still has room
        assert!(characters.create("acct2", "Edson", BreedId(1), Gender::Male, NO_COLORS).is_ok());
    }

    #[test]
    fn deleting_renumbers_nothing_and_the_number_is_not_given_again() {
        let (mut characters, store) = stored(ORIGINAL);
        let places: Places = Mutex::new(HashMap::from([(CharacterId(1), (1001, 1)), (CharacterId(2), (1002, 7))]));
        assert!(characters.delete("acct1", CharacterId(1), &places));
        let reread = reload(&store).characters;
        assert_eq!(reread.all().count(), 1);
        assert_eq!(reread.get(CharacterId(2)).unwrap().name, "Breeze");
        assert_eq!(characters.get(CharacterId(2)).unwrap().name, "Breeze");
        assert_eq!(characters.get(CharacterId(1)), None);
        assert_eq!(places.lock().unwrap().get(&CharacterId(2)), Some(&(1002, 7)));
        assert_eq!(places.lock().unwrap().len(), 1);
        let id = characters.create("acct1", "Tester", BreedId(3), Gender::Female, NO_COLORS).unwrap();
        assert_eq!(id, CharacterId(3), "numbers 1 and 2 are not reused");
        assert!(characters.delete("acct1", id, &places));
        let again = characters.create("acct1", "Other", BreedId(3), Gender::Female, NO_COLORS).unwrap();
        assert_eq!(again, CharacterId(4), "not even the last number comes back");
        assert_eq!(reload(&store).characters.get(again).unwrap().name, "Other");
    }

    #[test]
    fn a_line_may_end_with_the_administration_group_before_or_after_the_jobs() {
        let c = Characters::parse(
            "a:Bow:2:0:5:-1:-1:-1:1001:5:0:0:10:g2\na:Belle:2:0:5:-1:-1:-1:1001:5:0:0:10:g3:j2,10\na:Chris:2:0:5:-1:-1:-1:1001:5:0:0:10:j2,10:g1\na:Dan:2:0:5:-1:-1:-1\n",
        )
        .unwrap();
        let groups: Vec<i32> = c.all().map(|c| c.group).collect();
        assert_eq!(groups, vec![2, 3, 1, -1]);
        assert_eq!(c.all().nth(1).unwrap().jobs, vec![(2, 10)]);
        assert_eq!(c.all().nth(2).unwrap().jobs, vec![(2, 10)]);
    }

    #[test]
    fn deletion_refusals_unknown_other_account_and_level_twenty() {
        let mut characters = Characters::parse("acct1:Bow:2:0:5:-1:-1:-1\nacct2:Breeze:4:1:20:-1:-1:-1\n").unwrap();
        let places: Places = Mutex::new(HashMap::new());
        assert!(!characters.delete("acct1", CharacterId(9), &places));
        assert!(!characters.delete("acct1", CharacterId(2), &places));
        assert!(!characters.delete("acct2", CharacterId(2), &places));
        assert!(!characters.delete("acct2", CharacterId(1), &places));
        assert_eq!(characters.of_account("acct1").count(), 1);
        assert!(characters.delete("acct1", CharacterId(1), &places));
        assert_eq!(characters.get(CharacterId(2)).unwrap().name, "Breeze");
    }
}
