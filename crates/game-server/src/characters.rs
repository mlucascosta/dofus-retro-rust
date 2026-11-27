//! Characters of the game server, read from text: one line per character,
//! `account:name:breed:gender:level:color1:color2:color3`, optionally followed by `:map:cell` (where the character
//! stands; without it the server's start place) and then `:xp:kamas:life` (experience, kamas and life left after the last
//! fight, `-1` for full life; written once a fight has given experience, see spec 41 §4n), and then the energy (spec 41
//! §15), `:map:cell:xp:kamas:life:energy`. Colors are decimal, `-1` means none. Last, once the character has a job,
//! `j<job>,<experience>;...` (spec 45 §17). Ids are the line numbers (from 1). The file stays outside the repository.

use crate::energy::{self, MAX_ENERGY};
use crate::experience::{Levels, MAX_LEVEL};
use crate::gather::JobBook;
use crate::session::Places;
use retro_protocol::ids::{BreedId, CharacterId, Color, Gender};
use retro_protocol::server::CreationRefusal;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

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
fn valid_name(name: &str) -> bool {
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

/// Writes `text` over `path` through a temporary file next to it, so a reader sees the old file or the new one.
pub(crate) fn write_file(path: &Path, text: &str) -> Result<(), String> {
    let mut temporary = path.to_path_buf().into_os_string();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, text).map_err(|e| format!("{}: {e}", temporary.display()))?;
    std::fs::rename(&temporary, path).map_err(|e| format!("{}: {e}", path.display()))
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
    /// Energy (spec 41 §15): 0 to `MAX_ENERGY`, or `energy::DEAD` for a character dead by energy. A line without it has
    /// the maximum.
    pub energy: i64,
    /// Save point (spec 41 §22): the map and cell the character goes back to after a lost fight. None for a line
    /// without it: then the place of the start of the server (`--start`) is the save point, see `save_point_or`.
    pub save_point: Option<(u32, i32)>,
    /// The jobs the line gives, as (job, experience) in the order of their places; empty for a line without them. The
    /// job book takes them at the start (spec 45 §17).
    pub jobs: Vec<(u32, u64)>,
}

/// The file the characters were read from, with its text: the places are written back into it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Source {
    path: PathBuf,
    text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Characters(Vec<Character>, Option<Source>);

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
            let jobs_field =
                if fields.len() > 8 && fields.last().is_some_and(|f| f.starts_with('j')) { fields.pop() } else { None };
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
                energy,
                save_point,
                jobs,
            });
        }
        Ok(Characters(out, None))
    }

    /// Every character, in the order of the file.
    pub fn all(&self) -> impl Iterator<Item = &Character> {
        self.0.iter()
    }

    pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut characters = Self::parse(&text)?;
        characters.1 = Some(Source { path: path.to_owned(), text });
        Ok(characters)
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

    /// Sets the energy of a character (spec 41 §15), kept in memory until the next `save_places`. Returns the energy
    /// kept, None when the character does not exist.
    pub fn set_energy(&mut self, id: CharacterId, energy: i64) -> Option<i64> {
        let c = self.0.iter_mut().find(|c| c.id == id)?;
        c.energy = energy;
        Some(energy)
    }

    /// Writes the characters back into the file they were read from: the other lines and their order stay. Each line
    /// of a character is written from its values (level included) with its place (from `stored`, else its line) and,
    /// once it has experience, `:xp:kamas:life`. A temporary file next to it is renamed over it, so a reader sees the
    /// old file or the new one. The jobs of each character come from `jobs` (spec 45 §17). Nothing is written for
    /// characters that were not read from a file.
    pub fn save_places(&self, stored: &Places, jobs: &JobBook) -> Result<(), String> {
        let Some(source) = &self.1 else {
            return Ok(());
        };
        let stored = stored.lock().unwrap_or_else(|p| p.into_inner());
        let mut out = String::with_capacity(source.text.len() + 32);
        let mut index = 0;
        for line in source.text.lines() {
            let trimmed = line.trim();
            let fields: Vec<&str> = trimmed.split(':').collect();
            let character = match self.0.get(index) {
                Some(character) if !trimmed.is_empty() && !trimmed.starts_with('#') && fields.len() >= 8 => character,
                _ => {
                    out.push_str(line);
                    out.push('\n');
                    continue;
                }
            };
            index += 1;
            out.push_str(&format!(
                "{}:{}:{}:{}:{}:{}:{}:{}",
                character.account,
                character.name,
                character.breed.0,
                character.gender,
                character.level,
                character.colors[0].decimal(),
                character.colors[1].decimal(),
                character.colors[2].decimal()
            ));
            if let Some((map, cell)) = stored.get(&character.id).copied().or(character.place) {
                out.push_str(&format!(":{map}:{cell}"));
                // the energy goes with the experience: a fight that changes it always gives experience first
                if let Some(xp) = character.xp {
                    let life = character.life.unwrap_or(-1);
                    out.push_str(&format!(":{xp}:{}:{life}:{}", character.kamas, character.energy));
                    if let Some((save_map, save_cell)) = character.save_point {
                        out.push_str(&format!(":{save_map}:{save_cell}"));
                    }
                }
            }
            let known = jobs.saved(character.id.0);
            if !known.is_empty() {
                let pairs: Vec<String> = known.iter().map(|(job, xp)| format!("{job},{xp}")).collect();
                out.push_str(&format!(":j{}", pairs.join(";")));
            }
            out.push('\n');
        }
        write_file(&source.path, &out)
    }

    /// Adds a character of level 1 to `account` (its line to the file, when there is one). Refusals: name used on
    /// the server, in any account (`NameTaken`); name or class not valid, or an account without a name (`Failed`);
    /// `MAX_PER_ACCOUNT` characters already (`AccountFull`). Returns the new id (the last line).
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
        let id = CharacterId(self.0.len() as i64 + 1);
        let line = format!(
            "{account}:{name}:{}:{}:1:{}:{}:{}",
            breed.0,
            gender.number(),
            colors[0].decimal(),
            colors[1].decimal(),
            colors[2].decimal()
        );
        let text = self.1.as_ref().map(|source| {
            let mut text = source.text.clone();
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&line);
            text.push('\n');
            text
        });
        let mut characters = self.0.clone();
        characters.push(Character {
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
            energy: MAX_ENERGY,
            save_point: None,
            jobs: Vec::new(),
        });
        self.commit(text, characters).map_err(|error| {
            eprintln!("game-server: the character file was not written: {error}");
            CreationRefusal::Failed
        })?;
        Ok(id)
    }

    /// Deletes a character of `account`: its line leaves the file, and the characters after it take the id one less
    /// (ids are line numbers). Their places in `places` move the same way. Refused (false) when the character is not
    /// of the account, is level `SECRET_ANSWER_LEVEL` or more, or the file cannot be written.
    pub fn delete(&mut self, account: &str, id: CharacterId, places: &Places) -> bool {
        let Some(level) = self.get(id).filter(|c| c.account == account).map(|c| c.level) else {
            return false;
        };
        if level >= SECRET_ANSWER_LEVEL {
            return false;
        }
        let index = (id.0 - 1) as usize;
        let text = self.1.as_ref().map(|source| {
            let mut out = String::with_capacity(source.text.len());
            let mut seen = 0;
            for line in source.text.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    seen += 1;
                    if seen - 1 == index {
                        continue;
                    }
                }
                out.push_str(line);
                out.push('\n');
            }
            out
        });
        let characters = self
            .0
            .iter()
            .filter(|c| c.id != id)
            .map(|c| {
                let mut c = c.clone();
                if c.id.0 > id.0 {
                    c.id = CharacterId(c.id.0 - 1);
                }
                c
            })
            .collect();
        if let Err(error) = self.commit(text, characters) {
            eprintln!("game-server: the character file was not written: {error}");
            return false;
        }
        let mut stored = places.lock().unwrap_or_else(|p| p.into_inner());
        let moved: Vec<_> = stored
            .drain()
            .filter(|(key, _)| *key != id)
            .map(|(key, place)| (if key.0 > id.0 { CharacterId(key.0 - 1) } else { key }, place))
            .collect();
        stored.extend(moved);
        true
    }

    /// Puts `characters` and the new file text in place. The file is written first, so a failed write leaves both as
    /// they were. Without a file (characters given as text) only the list changes.
    fn commit(&mut self, text: Option<String>, characters: Vec<Character>) -> Result<(), String> {
        if let (Some(source), Some(text)) = (&self.1, &text) {
            write_file(&source.path, text)?;
        }
        if let (Some(source), Some(text)) = (&mut self.1, text) {
            source.text = text;
        }
        self.0 = characters;
        Ok(())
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
        Some((before, c.level))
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
    use crate::energy;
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

    #[test]
    fn saved_places_keep_the_other_lines_and_their_order() {
        let path = std::env::temp_dir().join(format!("game-server-lugares-{}.txt", std::process::id()));
        let text = "# topo\nconta:Bow:2:0:5:-1:-1:-1\n\nconta:Breeze:4:1:1:-1:-1:-1:1001:300\n";
        std::fs::write(&path, text).unwrap();
        let characters = Characters::from_file(&path).unwrap();
        let stored: Places = Mutex::new(HashMap::from([(CharacterId(1), (1002, 45))]));
        characters.save_places(&stored, &JobBook::default()).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# topo\nconta:Bow:2:0:5:-1:-1:-1:1002:45\n\nconta:Breeze:4:1:1:-1:-1:-1:1001:300\n"
        );
        assert!(!path.with_extension("txt.tmp").exists());
        std::fs::remove_file(&path).unwrap();
        // without a file nothing is written
        Characters::parse(text).unwrap().save_places(&stored, &JobBook::default()).unwrap();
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
        let path = path_for("progress");
        std::fs::write(&path, "# c\nconta:Bow:2:0:1:1:2:-1\nconta:Bolt:2:0:1:1:2:-1:4:5\n").unwrap();
        let mut c = Characters::from_file(&path).unwrap();
        let levels = Levels::parse("1:0\n2:100\n3:600\n").unwrap();
        assert_eq!(c.progress(CharacterId(1), 40, 700, 25, &levels), Some((1, 3)));
        let places = Places::default();
        places.lock().unwrap().insert(CharacterId(1), (1001, 200));
        c.save_places(&places, &JobBook::default()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "# c\nconta:Bow:2:0:3:1:2:-1:1001:200:700:25:40:10000\nconta:Bolt:2:0:1:1:2:-1:4:5\n");
        let again = Characters::from_file(&path).unwrap();
        let bow = again.get(CharacterId(1)).unwrap();
        assert_eq!((bow.level, bow.xp, bow.kamas, bow.life), (3, Some(700), 25, Some(40)));
        let _ = std::fs::remove_file(&path);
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
        let path = path_for("energy");
        std::fs::write(&path, "conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:4000\n").unwrap();
        let mut c = Characters::from_file(&path).unwrap();
        assert_eq!(c.set_energy(CharacterId(1), 3950), Some(3950));
        assert_eq!(c.set_energy(CharacterId(9), 1), None);
        c.save_places(&Places::default(), &JobBook::default()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:3950\n");
        let again = Characters::from_file(&path).unwrap();
        assert_eq!(again.get(CharacterId(1)).unwrap().energy, 3950);
        let _ = std::fs::remove_file(&path);
        let mut created = Characters::parse("conta:Bow:2:0:5:1:2:-1\n").unwrap();
        let id = created.create("conta", "Bolt", BreedId(2), Gender::Male, [Color::NONE; 3]).unwrap();
        assert_eq!(created.get(id).unwrap().energy, energy::MAX_ENERGY);
    }

    #[test]
    fn a_life_set_after_the_phoenix_is_kept_and_read_back() {
        let path = path_for("life_set");
        std::fs::write(&path, "conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:0\n").unwrap();
        let mut c = Characters::from_file(&path).unwrap();
        assert_eq!(c.set_life(CharacterId(1), 1), Some(1));
        assert_eq!(c.set_life(CharacterId(9), 1), None);
        c.save_places(&Places::default(), &JobBook::default()).unwrap();
        assert_eq!(Characters::from_file(&path).unwrap().get(CharacterId(1)).unwrap().life, Some(1));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_save_point_is_the_sixteenth_field_and_an_old_line_takes_the_start() {
        let path = path_for("save_point");
        std::fs::write(
            &path,
            "conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:4000:1002:77\nconta:Ash:2:0:5:1:2:-1:7:9:120:33:-1:4000\n",
        )
        .unwrap();
        let mut c = Characters::from_file(&path).unwrap();
        assert_eq!(c.get(CharacterId(1)).unwrap().save_point, Some((1002, 77)));
        assert_eq!(c.save_point_or(CharacterId(2), (1001, 300)), Some((1001, 300)), "an old line has no save point");
        assert_eq!(c.save_point_or(CharacterId(1), (1001, 300)), Some((1002, 77)));
        assert_eq!(c.save_point_or(CharacterId(9), (1001, 300)), None);
        assert_eq!(c.set_save_point(CharacterId(2), (1003, 5)), Some((1003, 5)));
        c.save_places(&Places::default(), &JobBook::default()).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:4000:1002:77\nconta:Ash:2:0:5:1:2:-1:7:9:120:33:-1:4000:1003:5\n"
        );
        let again = Characters::from_file(&path).unwrap();
        assert_eq!(again.get(CharacterId(2)).unwrap().save_point, Some((1003, 5)));
        let _ = std::fs::remove_file(&path);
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
        let path = path_for("jobs");
        std::fs::write(&path, "conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1:1001:300\n").unwrap();
        let mut book = JobBook::default();
        book.learn(1, 13, 1, 0);
        book.learn(1, 2, 1, 0);
        book.learn(1, 43, 1, 0);
        book.restore(&crate::jobs::GatherTable::default(), 1, &[(13, 40), (2, 7), (43, 0)]);
        let c = Characters::from_file(&path).unwrap();
        c.save_places(&Places::default(), &book).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text, "conta:Bow:2:0:5:-1:-1:-1:j13,40;2,7;43,0\nconta:Breeze:4:1:1:-1:-1:-1:1001:300\n",
            "the jobs are written in the order of their places: 13 takes the first common place"
        );
        let again = Characters::from_file(&path).unwrap();
        assert_eq!(again.get(CharacterId(1)).unwrap().jobs, vec![(13, 40), (2, 7), (43, 0)]);
        assert!(again.get(CharacterId(2)).unwrap().jobs.is_empty());
        std::fs::remove_file(&path).unwrap();
    }

    fn path_for(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("game-server-{tag}-{}.txt", std::process::id()))
    }

    const ORIGINAL: &str = "# topo\nacct1:Bow:2:0:5:-1:-1:-1\n\nacct2:Breeze:4:1:1:255:-1:-1:1001:300\n";
    const NO_COLORS: [Color; 3] = [Color::NONE; 3];

    #[test]
    fn created_character_is_appended_and_the_other_lines_stay() {
        let path = path_for("criar");
        std::fs::write(&path, ORIGINAL).unwrap();
        let mut characters = Characters::from_file(&path).unwrap();
        let colors = [Color(Some(255)), Color::NONE, Color(Some(10))];
        let id = characters.create("acct1", "Tester", BreedId(3), Gender::Female, colors).unwrap();
        assert_eq!(id, CharacterId(3));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("{ORIGINAL}acct1:Tester:3:1:1:255:-1:10\n"));
        assert!(!path.with_extension("txt.tmp").exists());
        // the file reads back the same, and the next save keeps the new line
        let reread = Characters::from_file(&path).unwrap();
        assert_eq!(reread.get(id).unwrap().name, "Tester");
        assert_eq!(reread.of_account("acct1").count(), 2);
        std::fs::remove_file(&path).unwrap();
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
    fn deleted_line_leaves_the_file_and_later_ids_move_back_with_their_places() {
        let path = path_for("apagar");
        std::fs::write(&path, ORIGINAL).unwrap();
        let mut characters = Characters::from_file(&path).unwrap();
        let places: Places = Mutex::new(HashMap::from([(CharacterId(2), (1002, 7))]));
        assert!(characters.delete("acct1", CharacterId(1), &places));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# topo\n\nacct2:Breeze:4:1:1:255:-1:-1:1001:300\n");
        assert_eq!(characters.get(CharacterId(1)).unwrap().name, "Breeze");
        assert_eq!(characters.get(CharacterId(2)), None);
        assert_eq!(places.lock().unwrap().get(&CharacterId(1)), Some(&(1002, 7)));
        assert_eq!(places.lock().unwrap().len(), 1);
        std::fs::remove_file(&path).unwrap();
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
        assert_eq!(characters.get(CharacterId(1)).unwrap().name, "Breeze");
    }
}
