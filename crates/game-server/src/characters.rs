//! Characters of the game server, read from text: one line per character,
//! `account:name:breed:gender:level:color1:color2:color3`, optionally followed by `:map:cell` (where the character
//! stands; without it the server's start place). Colors are decimal, `-1` means none. Ids are the line numbers (from
//! 1). The file stays outside the repository.

use crate::session::Places;
use retro_protocol::ids::{BreedId, CharacterId, Color};
use std::collections::HashSet;
use std::path::PathBuf;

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
            let fields: Vec<&str> = line.split(':').collect();
            if fields.len() != 8 && fields.len() != 10 {
                return Err(at("expected account:name:breed:gender:level:color1:color2:color3[:map:cell]"));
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
            let place = match fields[8..] {
                [] => None,
                [map, cell] => {
                    let map: u32 = map.parse().map_err(|_| at("map: not a number"))?;
                    let cell: i32 = cell.parse().ok().filter(|c| *c >= 0).ok_or_else(|| at("cell: 0 or more"))?;
                    Some((map, cell))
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
            });
        }
        Ok(Characters(out, None))
    }

    pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut characters = Self::parse(&text)?;
        characters.1 = Some(Source { path: path.to_owned(), text });
        Ok(characters)
    }

    /// Writes the place of every character that has one (from `stored`, else its line) back into the file it was read
    /// from: the other lines and their order stay, a line without a place gets `:map:cell` added. A temporary file next
    /// to it is renamed over it, so a reader sees the old file or the new one. Nothing is written for characters that
    /// were not read from a file.
    pub fn save_places(&self, stored: &Places) -> Result<(), String> {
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
            out.push_str(&fields[..8].join(":"));
            if let Some((map, cell)) = stored.get(&character.id).copied().or(character.place) {
                out.push_str(&format!(":{map}:{cell}"));
            }
            out.push('\n');
        }
        let mut temporary = source.path.clone().into_os_string();
        temporary.push(".tmp");
        let temporary = PathBuf::from(temporary);
        std::fs::write(&temporary, &out).map_err(|e| format!("{}: {e}", temporary.display()))?;
        std::fs::rename(&temporary, &source.path).map_err(|e| format!("{}: {e}", source.path.display()))
    }

    /// The characters of one account, in file order.
    pub fn of_account<'a>(&'a self, account: &'a str) -> impl Iterator<Item = &'a Character> + 'a {
        self.0.iter().filter(move |c| c.account == account)
    }

    pub fn get(&self, id: CharacterId) -> Option<&Character> {
        self.0.iter().find(|c| c.id == id)
    }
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
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[test]
    fn lines_become_characters_with_ids_from_one() {
        let c = Characters::parse("# comentario\nconta:Arco:2:0:5:-1:-1:-1\n\nconta:Brisa:4:1:1:255:-1:-1\n").unwrap();
        assert_eq!(c.0.len(), 2);
        assert_eq!(c.get(CharacterId(2)).unwrap().name, "Brisa");
        assert_eq!(c.get(CharacterId(1)).unwrap().colors, [Color::NONE; 3]);
        assert_eq!(c.get(CharacterId(2)).unwrap().colors[0], Color(Some(255)));
        assert_eq!(c.of_account("conta").count(), 2);
        assert_eq!(c.of_account("outra").count(), 0);
    }

    #[test]
    fn place_is_optional_and_comes_last() {
        let c = Characters::parse("conta:Arco:2:0:5:-1:-1:-1\nconta:Brisa:4:1:1:-1:-1:-1:1001:300\n").unwrap();
        assert_eq!(c.get(CharacterId(1)).unwrap().place, None);
        assert_eq!(c.get(CharacterId(2)).unwrap().place, Some((1001, 300)));
    }

    #[test]
    fn saved_places_keep_the_other_lines_and_their_order() {
        let path = std::env::temp_dir().join(format!("game-server-lugares-{}.txt", std::process::id()));
        let text = "# topo\nconta:Arco:2:0:5:-1:-1:-1\n\nconta:Brisa:4:1:1:-1:-1:-1:1001:300\n";
        std::fs::write(&path, text).unwrap();
        let characters = Characters::from_file(&path).unwrap();
        let stored: Places = Mutex::new(HashMap::from([(CharacterId(1), (1002, 45))]));
        characters.save_places(&stored).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# topo\nconta:Arco:2:0:5:-1:-1:-1:1002:45\n\nconta:Brisa:4:1:1:-1:-1:-1:1001:300\n"
        );
        assert!(!path.with_extension("txt.tmp").exists());
        std::fs::remove_file(&path).unwrap();
        // without a file nothing is written
        Characters::parse(text).unwrap().save_places(&stored).unwrap();
    }

    #[test]
    fn bad_lines_are_refused_with_the_line_number() {
        for bad in [
            "conta:Arco:2:0:5:-1:-1",
            "conta:Arco:x:0:5:-1:-1:-1",
            "conta:Arco:2:2:5:-1:-1:-1",
            "conta:Arco:2:0:0:-1:-1:-1",
            "conta:Arco:2:0:5:zz:-1:-1",
            "conta:Arco:2:0:5:-1:-1:-1\nconta:Arco:4:0:1:-1:-1:-1",
            "conta:Arco:2:0:5:-1:-1:-1:1001",
            "conta:Arco:2:0:5:-1:-1:-1:1001:-4",
        ] {
            let err = Characters::parse(bad).unwrap_err();
            assert!(err.starts_with("line "), "{err}");
        }
    }
}
