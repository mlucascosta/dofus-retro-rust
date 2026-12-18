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

    /// The dungeons whose reference has no fight room at all: the keeper opens the door and the first map is the whole
    /// dungeon (no script of the reference lists rooms for it).
    const NO_ROOMS: [u32; 1] = [707];
    /// The dungeons whose last map has no way out in the tables: the way out is held by an NPC conversation that the
    /// route tables do not cover yet (or the reference only talks there and does not move the player).
    /// The bosses a dungeon script spawns on a room of its own pick: (keeper, monster). The engine has no such spawn yet,
    /// so the rule that sends the winners to the treasure fires only when a group with the boss is put on a room.
    const SPAWNED_BY_SCRIPT: [(u32, u32); 1] = [(774, 289)];
    const NO_WAY_OUT: [u32; 4] = [758, 783, 797, 1162];

    /// With the real pack, each of the 26 keepers opens a dungeon that can be walked: the door and its key, every room
    /// of the chain with its fixed group (the monsters have their sheets, the cell is on the grid), the destination of
    /// each win, and a way out of the dungeon from the entrance (spec 50 §8). Pure data and engine, no sockets, no fight.
    #[test]
    fn the_real_pack_serves_each_dungeon_from_the_door_to_the_way_out() {
        use std::collections::{BTreeSet, HashMap};
        let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
        let pack = Path::new(&pack);
        let dir = pack.join("servidor");
        let read = |name: &str| std::fs::read_to_string(dir.join(name));
        let Ok(text) = read(DUNGEONS_FILE) else { return };
        let dungeons = Dungeons::parse(&text).expect("the table reads");
        assert_eq!(dungeons.keepers.len(), 26, "the reference has 26 dungeons with a keeper");
        let index = crate::maps::MapIndex::from_pack(pack, &HashMap::new()).expect("the maps");
        let table = crate::monsters::Table::load(Some(&dir)).expect("the monsters");
        let scripts = crate::scripts::Scripts::load(Some(&dir.join("roteiros-masmorra.txt"))).expect("the routes");
        let dialogs = crate::dialogs::Dialogs::load(Some(&dir.join("dialogos.txt"))).expect("the dialogs");
        let field = |line: &str, at: usize| line.split(':').nth(at).and_then(|f| f.parse::<u32>().ok());
        let lines = |name: &str| read(name).unwrap_or_default().lines().map(str::to_owned).collect::<Vec<_>>();
        let items: BTreeSet<u32> = lines("itens.txt").iter().filter_map(|l| field(l, 0)).collect();
        let inside: BTreeSet<u32> = lines("mapas-masmorra.txt").iter().filter_map(|l| l.trim().parse().ok()).collect();
        let mut stands: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for line in lines("npcs.txt").iter().filter(|l| !l.starts_with('#')) {
            if let (Some(map), Some(model)) = (field(line, 0), field(line, 3)) {
                stands.entry(model).or_default().insert(map);
            }
        }
        // where a player can go from a map: wins, exits, cells that move, and the conversations that teleport
        let mut ways: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for (&map, &(to, _)) in &dungeons.rooms {
            ways.entry(map).or_default().insert(to);
        }
        for (&(map, _), rules) in &dungeons.rules {
            ways.entry(map).or_default().extend(rules.iter().map(|(_, (to, _))| *to));
        }
        let exits = crate::maps::parse_exits(&read("saidas.txt").expect("the exits")).expect("the exits read");
        for (&(map, _), exit) in &exits {
            ways.entry(map).or_default().insert(exit.map);
        }
        for line in lines("acoes-celula.txt") {
            let parts: Vec<&str> = line.split('|').collect();
            if let (Some(map), Some(step)) = (parts.first().and_then(|m| m.parse::<u32>().ok()), parts.get(3)) {
                if let Some(to) =
                    step.strip_prefix("tp:").and_then(|t| t.split(':').next()).and_then(|t| t.parse().ok())
                {
                    ways.entry(map).or_default().insert(to);
                }
            }
        }
        for (npc, rule) in scripts.all_rules() {
            let on: Vec<u32> = match rule.state.as_slice() {
                [(crate::scripts::State::OnMap(map), false), ..] => vec![*map],
                _ => stands.get(&npc).map(|m| m.iter().copied().collect()).unwrap_or_default(),
            };
            for step in rule.steps.iter().chain(&rule.otherwise) {
                if let crate::scripts::Step::Teleport { map, .. } = step {
                    for from in &on {
                        ways.entry(*from).or_default().insert(*map);
                    }
                }
            }
        }
        let mut served = 0;
        let mut room_count = 0;
        let mut unspawned = BTreeSet::new();
        for (&model, e) in &dungeons.keepers {
            let me = |what: &str| format!("dungeon of keeper {model}: {what}");
            // the door: the keeper stands somewhere, the key exists, the way in lands on a cell of a map of the pack
            assert!(stands.contains_key(&model), "{}", me("the keeper is on no map"));
            assert!(items.contains(&e.key), "{}", me("the key is no item"));
            let opens = e.direct || scripts.has(model) || dialogs.start(model).is_some();
            assert!(opens, "{}", me("nothing opens the conversation"));
            let grid = index.grid(e.map).unwrap_or_else(|| panic!("{}", me("the entrance map has no grid")));
            assert!(grid.cell(e.cell).is_some(), "{}", me("the entrance cell is off the grid"));
            // the chain: every map that can be reached from the entrance inside the dungeon
            let mut reached = BTreeSet::from([e.map]);
            let mut todo = vec![e.map];
            while let Some(map) = todo.pop() {
                for &next in ways.get(&map).into_iter().flatten() {
                    if inside.contains(&next) && reached.insert(next) {
                        todo.push(next);
                    }
                }
            }
            let rooms: Vec<u32> = reached
                .iter()
                .copied()
                .filter(|m| dungeons.rooms.contains_key(m) || dungeons.rules.keys().any(|(rm, _)| rm == m))
                .collect();
            assert_eq!(
                rooms.is_empty(),
                NO_ROOMS.contains(&model),
                "{}",
                me("rooms against the list of the bare ones")
            );
            for &room in &rooms {
                let found = table.maps.iter().find(|m| m.map == room && !m.fixed.is_empty());
                let found = found.unwrap_or_else(|| panic!("{}", me(&format!("room {room} has no fixed group"))));
                for group in &found.fixed {
                    let on = index.grid(room).unwrap_or_else(|| panic!("{}", me(&format!("room {room} has no grid"))));
                    assert!(
                        on.cell(group.cell).is_some(),
                        "{}",
                        me(&format!("room {room}: the group is off the grid"))
                    );
                    for (monster, grades) in &group.members {
                        // a grade with no sheet is never drawn; the monster needs at least one that has one
                        assert!(
                            grades.iter().any(|g| table.sheets.contains_key(&(*monster, *g))),
                            "{}",
                            me(&format!("room {room}: monster {monster} has no sheet"))
                        );
                    }
                }
                let mut destinations: Vec<(u32, i32)> = dungeons.rooms.get(&room).copied().into_iter().collect();
                for ((rule_map, monster), rules) in &dungeons.rules {
                    if *rule_map != room {
                        continue;
                    }
                    destinations.extend(rules.iter().map(|(_, to)| *to));
                    // a rule that no group of the room can fire is a rule that would never take anyone; the boss of a
                    // dungeon that spawns it by script (no fixed group holds it) is listed apart
                    for (count, _) in rules {
                        let held = |g: &crate::monsters::FixedGroup| {
                            g.members.iter().filter(|(m, _)| m == monster).count() as u32
                        };
                        if found.fixed.iter().any(|g| held(g) == *count) {
                            continue;
                        }
                        let anywhere = rooms
                            .iter()
                            .any(|r| table.maps.iter().any(|m| m.map == *r && m.fixed.iter().any(|g| held(g) > 0)));
                        assert!(!anywhere, "{}", me(&format!("room {room}: no group beaten by {count} of {monster}")));
                        unspawned.insert((model, *monster));
                    }
                }
                assert!(!destinations.is_empty(), "{}", me(&format!("room {room} leads nowhere")));
                for (to, cell) in destinations {
                    let grid = index
                        .grid(to)
                        .unwrap_or_else(|| panic!("{}", me(&format!("room {room} leads to a lost map {to}"))));
                    assert!(
                        grid.cell(cell).is_some(),
                        "{}",
                        me(&format!("room {room}: arrival cell {cell} is off map {to}"))
                    );
                }
            }
            // the way out: some map of the chain leads outside the dungeon
            let out = reached.iter().any(|m| ways.get(m).is_some_and(|w| w.iter().any(|n| !inside.contains(n))));
            assert_eq!(!out, NO_WAY_OUT.contains(&model), "{}", me("way out against the list of the closed ones"));
            served += 1;
            room_count += rooms.len();
        }
        eprintln!("DUNGEONS served {served} of 26, {room_count} rooms with a group");
        assert_eq!(unspawned.into_iter().collect::<Vec<_>>(), SPAWNED_BY_SCRIPT, "bosses no fixed group holds");
        assert_eq!(served, 26);
    }
}
