//! The dungeons (spec 50): the door keepers with their key and where it leads, and the rooms whose won fights take the
//! winners to the next room. The importer writes `masmorras.txt`; the server reads it at start.
//!
//! One record per line (empty lines and lines starting with `#` are skipped; a line that does not read refuses the whole
//! text, with its number):
//!
//! - `E<npc model>:<question>:<key item>:<key answer>:<keychain answer>:<map>:<cell>:<direct>`: the door keeper of a
//!   dungeon; `direct` is 1 when the keeper opens on the question of the dungeon, 0 when it opens on a question of its own;
//! - `S<map>:<map>:<cell>`: a room, and where the winners of a fight against monsters on it are taken;
//! - `R<map>:<monster model>:<count>:<map>:<cell>`: a rule of a room: when exactly that many monsters of that model were
//!   defeated, the winners are taken there instead of to the destination of the `S` record.
use std::collections::BTreeMap;
use std::path::Path;

/// The file of the dungeons, in the folder of the gathering tables (spec 46 §11.1).
pub const DUNGEONS_FILE: &str = "masmorras.txt";

/// The model of the keychain, the key of the effect that keeps its keys (814, `32e` in hexadecimal) and the text the
/// effects of the keychain start with.
pub const KEYCHAIN_MODEL: u32 = 10207;
const KEYCHAIN_EFFECT: &str = "32e";

/// A door keeper: what it asks, the key it takes, the two answers that use it, and where they lead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entrance {
    pub question: u32,
    pub key: u32,
    pub key_answer: u32,
    pub keychain_answer: u32,
    pub map: u32,
    pub cell: i32,
    pub direct: bool,
}

/// A count rule: with exactly this many monsters of the model defeated, the winners go to the place.
type Rule = (u32, (u32, i32));

/// The dungeons: keepers by NPC model, rooms by map.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Dungeons {
    keepers: BTreeMap<u32, Entrance>,
    rooms: BTreeMap<u32, (u32, i32)>,
    /// Rooms whose destination depends on the monsters killed: `(map, monster model)` to `(count, destination)` rules.
    rules: BTreeMap<(u32, u32), Vec<Rule>>,
}

impl Dungeons {
    /// Reads the records of a text. A line of the wrong form, or a model or map given twice, refuses the whole text.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut out = Dungeons::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("{DUNGEONS_FILE} line {}: {msg}", number + 1);
            let kind = line.chars().next().unwrap_or(' ');
            let fields: Vec<&str> = line[kind.len_utf8()..].split(':').collect();
            let num = |s: &str| s.parse::<u32>().map_err(|_| at("a field is not a number"));
            match (kind, fields.as_slice()) {
                ('E', [model, question, key, key_answer, keychain_answer, map, cell, direct]) => {
                    let entrance = Entrance {
                        question: num(question)?,
                        key: num(key)?,
                        key_answer: num(key_answer)?,
                        keychain_answer: num(keychain_answer)?,
                        map: num(map)?,
                        cell: i32::try_from(num(cell)?).map_err(|_| at("cell is too big"))?,
                        direct: match *direct {
                            "0" => false,
                            "1" => true,
                            _ => return Err(at("direct is 0 or 1")),
                        },
                    };
                    if out.keepers.insert(num(model)?, entrance).is_some() {
                        return Err(at("this model is a keeper twice"));
                    }
                }
                ('S', [map, to_map, to_cell]) => {
                    let to = (num(to_map)?, i32::try_from(num(to_cell)?).map_err(|_| at("cell is too big"))?);
                    if out.rooms.insert(num(map)?, to).is_some() {
                        return Err(at("this map is a room twice"));
                    }
                }
                ('R', [map, monster, count, to_map, to_cell]) => {
                    let to = (num(to_map)?, i32::try_from(num(to_cell)?).map_err(|_| at("cell is too big"))?);
                    let rules = out.rules.entry((num(map)?, num(monster)?)).or_default();
                    let count = num(count)?;
                    if rules.iter().any(|(c, _)| *c == count) {
                        return Err(at("this rule is given twice"));
                    }
                    rules.push((count, to));
                }
                _ => return Err(at("expected E, S or R with the right number of fields")),
            }
        }
        Ok(out)
    }

    /// Reads the dungeons from the folder of the gathering tables. No folder, or no file, gives no dungeons.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(DUNGEONS_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// The dungeon a keeper opens, by the model of its NPC.
    pub fn keeper(&self, model: u32) -> Option<Entrance> {
        self.keepers.get(&model).copied()
    }

    /// The question a keeper opens on when it is of the standard form (spec 50 §2).
    pub fn start_question(&self, model: u32) -> Option<u32> {
        self.keeper(model).filter(|e| e.direct).map(|e| e.question)
    }

    /// Where the winners of a fight against monsters on `map` are taken, when `map` is a room (spec 50 §3).
    pub fn win_destination(&self, map: u32) -> Option<(u32, i32)> {
        self.rooms.get(&map).copied()
    }

    /// Where the winners go when the fight on `map` defeated `killed` (monster model and how many of it): the rule of the
    /// room that matches, else the destination of the room (spec 50 T223).
    pub fn win_destination_after(&self, map: u32, killed: &[(u32, u32)]) -> Option<(u32, i32)> {
        for (&(rule_map, model), rules) in &self.rules {
            if rule_map != map {
                continue;
            }
            let count = killed.iter().find(|(m, _)| *m == model).map_or(0, |(_, n)| *n);
            if let Some((_, to)) = rules.iter().find(|(c, _)| *c == count) {
                return Some(*to);
            }
        }
        self.win_destination(map)
    }

    pub fn len(&self) -> usize {
        self.keepers.len() + self.rooms.len() + self.rules.values().map(Vec::len).sum::<usize>()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Entrance {
    /// The answers the question of the dungeon offers (spec 50 §2): the key's if the character carries the key, then the
    /// keychain's if its keychain keeps this key.
    pub fn answers(&self, has_key: bool, keychain_effects: Option<&str>) -> Vec<u32> {
        let mut out = Vec::new();
        if has_key {
            out.push(self.key_answer);
        }
        if keychain_effects.is_some_and(|e| keychain_has(e, self.key)) && !out.contains(&self.keychain_answer) {
            out.push(self.keychain_answer);
        }
        out
    }
}

/// The key a keychain effect entry (`32e###<hex>`) holds, when it is one.
fn entry_key(entry: &str) -> Option<&str> {
    let mut parts = entry.split('#');
    if parts.next()? != KEYCHAIN_EFFECT {
        return None;
    }
    parts.nth(2)
}

/// Whether the effects of a keychain keep `key` (spec 50 §2, rule 3).
pub fn keychain_has(effects: &str, key: u32) -> bool {
    let hex = format!("{key:x}");
    effects.split(',').any(|entry| entry_key(entry) == Some(hex.as_str()))
}

/// The effects of a keychain without any entry for `key`; none when the keychain did not keep it.
pub fn keychain_without(effects: &str, key: u32) -> Option<String> {
    if !keychain_has(effects, key) {
        return None;
    }
    let hex = format!("{key:x}");
    let kept: Vec<&str> = effects.split(',').filter(|entry| entry_key(entry) != Some(hex.as_str())).collect();
    Some(kept.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str =
        "# keepers\nE707:2941:7311:2577:6604:8502:388:1\nE772:3163:7927:2781:6602:9578:384:0\nS2073:2074:409\n";

    #[test]
    fn the_records_are_read() {
        let d = Dungeons::parse(TEXT).expect("reads");
        assert_eq!(
            d.keeper(707),
            Some(Entrance {
                question: 2941,
                key: 7311,
                key_answer: 2577,
                keychain_answer: 6604,
                map: 8502,
                cell: 388,
                direct: true
            })
        );
        assert_eq!(d.start_question(707), Some(2941));
        assert_eq!(d.start_question(772), None, "a keeper with an opening question of its own");
        assert_eq!(d.win_destination(2073), Some((2074, 409)));
        assert_eq!(d.win_destination(1), None);
        assert_eq!(d.len(), 3);
    }

    #[test]
    fn a_room_rule_depends_on_the_monsters_killed() {
        let d = Dungeons::parse("S50:60:7\nR50:123:2:70:9\n").expect("reads");
        assert_eq!(d.len(), 2);
        assert_eq!(d.win_destination_after(50, &[(123, 2)]), Some((70, 9)), "exactly that many of the model");
        assert_eq!(d.win_destination_after(50, &[(123, 3), (603, 3)]), Some((60, 7)), "another count: the room's own");
        assert_eq!(d.win_destination_after(50, &[(603, 2)]), Some((60, 7)), "none of the model");
        assert_eq!(d.win_destination_after(50, &[]), Some((60, 7)));
        assert_eq!(d.win_destination_after(51, &[(123, 2)]), None, "not a room");
        assert!(Dungeons::parse("R50:123:2:70:9\nR50:123:2:71:9\n").is_err(), "the same rule twice");
        assert!(Dungeons::parse("R50:123:2:70\n").is_err());
    }

    #[test]
    fn a_bad_line_or_a_repeat_refuses_the_text() {
        assert!(Dungeons::parse("E1:2:3\n").is_err());
        assert!(Dungeons::parse("S1:2:x\n").is_err());
        assert!(Dungeons::parse("E1:2:3:4:5:6:7:2\n").is_err());
        assert!(Dungeons::parse("S1:2:3\nS1:4:5\n").is_err());
        assert!(Dungeons::parse("E1:2:3:4:5:6:7:1\nE1:2:3:4:5:6:7:0\n").is_err());
        assert!(Dungeons::parse("Q1\n").is_err());
        assert!(Dungeons::parse("").expect("empty").is_empty());
    }

    #[test]
    fn no_folder_or_no_file_gives_no_dungeons() {
        assert!(Dungeons::load(None).expect("none").is_empty());
        let dir = std::env::temp_dir().join(format!("dungeons-none-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        assert!(Dungeons::load(Some(&dir)).expect("no file").is_empty());
        std::fs::write(dir.join(DUNGEONS_FILE), TEXT).expect("write");
        assert_eq!(Dungeons::load(Some(&dir)).expect("file").len(), 3);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_keychain_keeps_keys_as_hexadecimal_entries() {
        // 7311 is 1c8f, 8073 is 1f89
        let effects = "32e###1c8f,32e###1f89,3dd#0#0#0";
        assert!(keychain_has(effects, 7311));
        assert!(keychain_has(effects, 8073));
        assert!(!keychain_has(effects, 7312));
        assert!(!keychain_has("", 7311));
        assert_eq!(keychain_without(effects, 7311).as_deref(), Some("32e###1f89,3dd#0#0#0"));
        assert_eq!(keychain_without("32e###1c8f,32e###1c8f", 7311).as_deref(), Some(""), "every entry of the key goes");
        assert_eq!(keychain_without(effects, 7312), None);
    }

    #[test]
    fn the_answers_are_the_key_then_the_keychain() {
        let e = Dungeons::parse(TEXT).expect("reads").keeper(707).expect("keeper");
        assert_eq!(e.answers(false, None), Vec::<u32>::new());
        assert_eq!(e.answers(true, None), vec![2577]);
        assert_eq!(e.answers(false, Some("32e###1c8f")), vec![6604]);
        assert_eq!(e.answers(true, Some("32e###1c8f")), vec![2577, 6604]);
        assert_eq!(e.answers(true, Some("32e###1c90")), vec![2577]);
    }
}
