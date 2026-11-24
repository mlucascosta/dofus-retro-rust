//! Characters of the game server, read from text: one line per character,
//! `account:name:breed:gender:level:color1:color2:color3`. Colors are decimal, `-1` means none. Ids are the line
//! numbers (from 1). The file stays outside the repository.

use retro_protocol::ids::{BreedId, CharacterId, Color};
use std::collections::HashSet;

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
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Characters(Vec<Character>);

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
            let [account, name, breed, gender, level, c1, c2, c3] = fields[..] else {
                return Err(at("expected account:name:breed:gender:level:color1:color2:color3"));
            };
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
            out.push(Character {
                id: CharacterId(out.len() as i64 + 1),
                account: account.into(),
                name: name.into(),
                breed: BreedId(breed),
                gender,
                level,
                colors,
            });
        }
        Ok(Characters(out))
    }

    pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text)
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
    fn bad_lines_are_refused_with_the_line_number() {
        for bad in [
            "conta:Arco:2:0:5:-1:-1",
            "conta:Arco:x:0:5:-1:-1:-1",
            "conta:Arco:2:2:5:-1:-1:-1",
            "conta:Arco:2:0:0:-1:-1:-1",
            "conta:Arco:2:0:5:zz:-1:-1",
            "conta:Arco:2:0:5:-1:-1:-1\nconta:Arco:4:0:1:-1:-1:-1",
        ] {
            let err = Characters::parse(bad).unwrap_err();
            assert!(err.starts_with("line "), "{err}");
        }
    }
}
