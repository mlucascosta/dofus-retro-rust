//! The documents of the maps (spec 41, section 26): the signs a character reads, and the quests a document can start.
//! The table is `documentos.txt` of the server tables (spec 46).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The file of the documents, in the folder of the server tables.
pub const FILE: &str = "documentos.txt";

/// What a sign shows: the document and its date (the client finds the text by both).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sign {
    pub document: u32,
    pub date: String,
}

/// The signs of the cells, and the documents each quest can be started from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Documents {
    signs: BTreeMap<(u32, i32), Sign>,
    quests: BTreeSet<(u32, u32)>,
}

impl Documents {
    /// Reads a text: `placa:<map>:<cell>:<document>:<date>` (a sign) and `missao:<quest>:<document>` (a quest the
    /// document can start) lines. A line of the wrong form, or a cell given twice, refuses the text.
    pub fn parse(text: &str) -> Result<Documents, String> {
        let mut out = Documents::default();
        for (number, line) in text.lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
            let at = |e: String| format!("{FILE} line {}: {e}", number + 1);
            let num = |field: &str| field.parse::<u32>().map_err(|_| at(format!("{field} is not a number")));
            let fields: Vec<&str> = line.split(':').collect();
            match fields[..] {
                ["placa", map, cell, document, date] => {
                    let cell = cell.parse::<i32>().map_err(|_| at(format!("{cell} is not a number")))?;
                    let sign = Sign { document: num(document)?, date: date.to_owned() };
                    if out.signs.insert((num(map)?, cell), sign).is_some() {
                        return Err(at(format!("cell {cell} of map {map} appears twice")));
                    }
                }
                ["missao", quest, document] => {
                    out.quests.insert((num(document)?, num(quest)?));
                }
                _ => return Err(at("expected placa:map:cell:document:date or missao:quest:document".into())),
            }
        }
        Ok(out)
    }

    /// Reads the file of a folder (empty when the file is missing).
    pub fn load(dir: Option<&Path>) -> Result<Documents, String> {
        let Some(dir) = dir else { return Ok(Documents::default()) };
        let path = dir.join(FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Documents::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Documents::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// The sign standing on a cell of a map.
    pub fn sign_at(&self, map: u32, cell: i32) -> Option<&Sign> {
        self.signs.get(&(map, cell))
    }

    /// Whether the document can start the quest.
    pub fn starts(&self, document: u32, quest: u32) -> bool {
        self.quests.contains(&(document, quest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_and_quest_links_are_read() {
        let d = Documents::parse("# c\nplaca:7460:270:70:0706251122\nmissao:34:70\n").unwrap();
        assert_eq!(d.sign_at(7460, 270), Some(&Sign { document: 70, date: "0706251122".into() }));
        assert_eq!(d.sign_at(7460, 271), None);
        assert!(d.starts(70, 34));
        assert!(!d.starts(70, 30));
        assert!(!d.starts(63, 34));
    }

    #[test]
    fn bad_lines_are_refused() {
        for bad in ["placa:1:2:3", "placa:a:2:3:x", "missao:1", "placa:1:2:3:d\nplaca:1:2:4:e", "x:1:2"] {
            assert!(Documents::parse(bad).is_err(), "{bad}");
        }
    }
}
