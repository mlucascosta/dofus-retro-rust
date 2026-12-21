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
//!   defeated, the winners are taken there instead of to the destination of the `S` record;
//! - `B<monster,grade,grade|monster,grade>:<map>,<map>`: the boss a dungeon script puts on a room it draws: its members
//!   (each with its grades) and the rooms it may stand on (one record at most).
use std::collections::BTreeMap;
use std::path::Path;

/// The file of the dungeons, in the folder of the gathering tables (spec 46 §11.1).
pub const DUNGEONS_FILE: &str = "masmorras.txt";

/// The model of the keychain, the key of the effect that keeps its keys (814, `32e` in hexadecimal) and the text the
/// effects of the keychain start with.
pub const KEYCHAIN_MODEL: u32 = 10207;
const KEYCHAIN_EFFECT: &str = "32e";

/// The "dica" hint of the room NPC of dungeon 774 (Lord Crow; spec 50 §9): the dialog number of a room map, when the
/// boss currently stands on it. Each room map holds a dialog question.
pub fn lord_crow_room_dialog(map: u32) -> Option<u32> {
    const ROOMS: &[(u32, u32)] = &[
        (9590, 3185),
        (9591, 3185),
        (9594, 3185),
        (9596, 3185),
        (9592, 3187),
        (9593, 3187),
        (9597, 3187),
        (9598, 3187),
        (9595, 3193),
        (9599, 3193),
        (9600, 3193),
        (9603, 3193),
        (9601, 3194),
        (9602, 3194),
        (9723, 3194),
        (9724, 3194),
    ];
    ROOMS.iter().find(|(m, _)| *m == map).map(|(_, d)| *d)
}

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

/// The boss a dungeon script puts on one room of a list (spec 50 §9): its members, each with the grades it may take, and
/// the rooms it may stand on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Boss {
    pub members: Vec<(u32, Vec<u8>)>,
    pub maps: Vec<u32>,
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
    /// The boss that stands on one room it was drawn for, now and after every fight it is beaten in.
    boss: Option<Boss>,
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
                ('B', [members, maps]) => {
                    let mut parsed = Vec::new();
                    for member in members.split('|') {
                        let mut numbers = member.split(',');
                        let monster = num(numbers.next().unwrap_or(""))?;
                        let grades = numbers
                            .map(|g| g.parse::<u8>().map_err(|_| at("a grade is not a number")))
                            .collect::<Result<Vec<_>, _>>()?;
                        if grades.is_empty() {
                            return Err(at("a member has no grade"));
                        }
                        parsed.push((monster, grades));
                    }
                    let maps = maps.split(',').map(num).collect::<Result<Vec<_>, _>>()?;
                    if out.boss.replace(Boss { members: parsed, maps }).is_some() {
                        return Err(at("a second boss"));
                    }
                }
                _ => return Err(at("expected E, S, R or B with the right number of fields")),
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

    /// The boss a dungeon script puts on a room it draws (spec 50 §9).
    pub fn boss(&self) -> Option<&Boss> {
        self.boss.as_ref()
    }

    pub fn len(&self) -> usize {
        self.keepers.len()
            + self.rooms.len()
            + self.rules.values().map(Vec::len).sum::<usize>()
            + usize::from(self.boss.is_some())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Where the boss of a dungeon stands (spec 50 §9). The dungeon script puts it on one room of its list when the server
/// starts and again every time it is beaten, always on a room it draws: a dormant group on each room of the list
/// (`monsters`), woken on the one this state draws, the same for the same count of draws.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RoamingBoss {
    maps: Vec<u32>,
    active: Option<u32>,
    draws: u64,
}

impl RoamingBoss {
    pub fn new(maps: Vec<u32>) -> RoamingBoss {
        RoamingBoss { maps, active: None, draws: 0 }
    }

    /// The room the boss stands on, when it stands.
    pub fn active(&self) -> Option<u32> {
        self.active
    }

    /// The room the boss comes on next: none while it stands, else the one the draw of this count gives.
    pub fn due(&self) -> Option<u32> {
        if self.active.is_some() || self.maps.is_empty() {
            return None;
        }
        Some(self.maps[(crate::bandits::mix(self.draws) % self.maps.len() as u64) as usize])
    }

    /// The boss came on `map`.
    pub fn popped(&mut self, map: u32) {
        self.active = Some(map);
        self.draws += 1;
    }

    /// The boss of `map` was beaten: the next one comes on the next draw.
    pub fn beaten(&mut self, map: u32) {
        if self.active == Some(map) {
            self.active = None;
        }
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
    fn the_boss_record_reads_with_its_members_and_its_rooms() {
        let d = Dungeons::parse("B289,1,2|823,1:9590,9591\n").expect("reads");
        let boss = d.boss().expect("a boss");
        assert_eq!(boss.members, vec![(289, vec![1, 2]), (823, vec![1])]);
        assert_eq!(boss.maps, vec![9590, 9591]);
        assert_eq!(d.len(), 1);
        assert!(Dungeons::parse("B289,1:1\nB290,1:2\n").is_err(), "one boss per table");
        assert!(Dungeons::parse("B289:1\n").is_err(), "a member needs a grade");
        assert!(Dungeons::parse("B289,1\n").is_err());
        assert!(Dungeons::parse("S1:2:3\n").expect("no boss").boss().is_none());
    }

    #[test]
    fn the_roaming_boss_stands_on_one_room_and_comes_again_only_when_beaten() {
        let mut state = RoamingBoss::new(vec![10, 20, 30]);
        let first = state.due().expect("it comes at the start");
        assert!([10, 20, 30].contains(&first));
        state.popped(first);
        assert_eq!((state.active(), state.due()), (Some(first), None));
        state.beaten(99);
        assert_eq!(state.active(), Some(first), "another room's fight changes nothing");
        state.beaten(first);
        assert!(state.due().is_some() && state.active().is_none());
        assert_eq!(RoamingBoss::new(vec![]).due(), None);
        let mut other = RoamingBoss::new(vec![10, 20, 30]);
        assert_eq!(other.due(), Some(first), "the same first draw");
        other.popped(first);
        other.beaten(first);
        assert_eq!(other.due(), state.due(), "the same second draw");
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
    /// The dungeons whose last map has no way out in the tables because the reference has none either: the only one
    /// there talks and does not move the player, so the player leaves by the usual means (spec 50 §9, P-M7).
    const NO_WAY_OUT_IN_REFERENCE: [u32; 1] = [1162];

    /// With the real pack, the 14 dungeons without a keeper record (the door is a conversation of their own or a cell
    /// that wants keys) have a way in: a rule of the NPC, or the cell, teleports to the first room of the dungeon, a map
    /// with a fixed group whose win leads on (20-21/12/2026, read from the scripts of the reference).
    #[test]
    fn the_real_pack_opens_the_fourteen_dungeons_without_a_keeper_record() {
        let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
        let dir = Path::new(&pack).join("servidor");
        let Ok(text) = std::fs::read_to_string(dir.join(DUNGEONS_FILE)) else { return };
        let dungeons = Dungeons::parse(&text).expect("the table reads");
        let scripts = crate::scripts::Scripts::load(Some(&dir.join("roteiros-masmorra.txt"))).expect("the routes");
        let cells = crate::cell_actions::CellActions::load(Some(&dir)).expect("the cell actions");
        let by_npc = |npc: u32, to: u32| {
            scripts.all_rules().any(|(n, rule)| {
                n == npc
                    && rule.steps.iter().any(|s| matches!(s, crate::scripts::Step::Teleport { map, .. } if *map == to))
            })
        };
        // (npc, first room): Tynril, Otomai, Rasboul, Kimbo, Hesque, Koolich, rainbow Blop, castle rats, wabbits, Nowel x3
        let doors = [
            (943, 10807),
            (942, 11067),
            (945, 11259),
            (946, 11108),
            (941, 10814),
            (754, 8950),
            (1034, 11892),
            (818, 10141),
            (147, 1783),
            (795, 9981),
            (795, 11943),
            (795, 11953),
        ];
        for (npc, room) in doors {
            assert!(by_npc(npc, room), "NPC {npc} leads to no room {room}");
            assert!(dungeons.rooms.contains_key(&room), "{room} is no room of a dungeon");
        }
        // the castle of the wabbit king (the three pieces) and the dreggon sanctuary (two keys, taken)
        let castle = cells.effects_at(822, 356, crate::cell_actions::Trigger::Step);
        assert_eq!(castle.last(), Some(&crate::cell_actions::Effect::Teleport { map: 1767, cell: 394 }), "{castle:?}");
        assert_eq!(castle.iter().filter(|e| matches!(e, crate::cell_actions::Effect::Needs(_))).count(), 3);
        for cell in [110, 125] {
            let door = cells.effects_at(9788, cell, crate::cell_actions::Trigger::Step);
            assert!(door.contains(&crate::cell_actions::Effect::Take { model: 8343, count: 1 }), "{door:?}");
            assert!(matches!(door.last(), Some(crate::cell_actions::Effect::Teleport { map: 10098, .. })), "{door:?}");
        }
        assert!(dungeons.rooms.contains_key(&1767) && dungeons.rooms.contains_key(&10098));
    }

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
        let mut boss_rooms = BTreeSet::new();
        for (&model, e) in &dungeons.keepers {
            let me = |what: &str| format!("dungeon of keeper {model}: {what}");
            // the door: the keeper stands somewhere, the key exists, the way in lands on a cell of a map of the pack
            assert!(stands.contains_key(&model), "{}", me("the keeper is on no map"));
            assert!(items.contains(&e.key), "{}", me("the key is no item"));
            let opens = e.direct || scripts.has(model) || dialogs.start(model).is_some();
            assert!(opens, "{}", me("nothing opens the conversation"));
            // P-M1: a keeper that opens on a question of its own talks on every map it stands on, by a rule of that map
            // or by the table of dialogs (else the dialog is refused there)
            if !e.direct {
                for map in &stands[&model] {
                    let by_rule = scripts.all_rules().any(|(npc, rule)| {
                        npc == model
                            && rule.answer == Some(0)
                            && matches!(rule.state.first(), Some((crate::scripts::State::OnMap(m), false)) if m == map)
                    });
                    assert!(
                        by_rule || dialogs.start(model).is_some(),
                        "{}",
                        me(&format!("the keeper has no opening on map {map}"))
                    );
                }
            }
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
                    // dungeon that the script puts on a room it draws is held by that draw, not by a fixed group
                    for (count, _) in rules {
                        let held = |g: &crate::monsters::FixedGroup| {
                            g.members.iter().filter(|(m, _)| m == monster).count() as u32
                        };
                        if found.fixed.iter().any(|g| held(g) == *count) {
                            continue;
                        }
                        let drawn = dungeons.boss().is_some_and(|b| {
                            b.members.iter().filter(|(m, _)| m == monster).count() as u32 == *count
                                && b.maps.contains(&room)
                        });
                        assert!(drawn, "{}", me(&format!("room {room}: no group beaten by {count} of {monster}")));
                        boss_rooms.insert(room);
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
            assert_eq!(
                !out,
                NO_WAY_OUT_IN_REFERENCE.contains(&model),
                "{}",
                me("way out against the list of the ones the reference leaves closed")
            );
            served += 1;
            room_count += rooms.len();
        }
        eprintln!("DUNGEONS served {served} of 26, {room_count} rooms with a group");
        // the boss that the script draws a room for: every room of its list is a room of the dungeon, and the engine
        // brings it on one of them, then on another room of the list after each fight it is beaten in
        let boss = dungeons.boss().expect("the table has the boss that stands on a drawn room");
        assert_eq!(boss_rooms.iter().copied().collect::<Vec<_>>(), {
            let mut maps = boss.maps.clone();
            maps.sort_unstable();
            maps
        });
        let table = table.with_dungeon_boss(dungeons.boss());
        let npcs = crate::npcs::Npcs::default();
        let monsters = crate::monsters::Monsters::place(&table, &index, &npcs);
        assert_eq!(
            monsters.boss_maps(),
            boss_rooms.iter().copied().collect::<Vec<_>>(),
            "a dormant boss on every room"
        );
        let mut presence = crate::presence::Presence::default();
        presence.arm_boss(&monsters);
        let mut stood = BTreeSet::new();
        for _ in 0..4 {
            let (map, group) = presence.boss_pop(&monsters).expect("the boss comes on a room");
            assert!(boss_rooms.contains(&map), "a room of the list");
            let found = monsters.group(map, (crate::monsters::GROUP_ID - group) as usize, 1, &index, &npcs);
            let found = found.expect("the group of the boss is made");
            assert!(found.members.iter().any(|(monster, ..)| *monster == boss.members[0].0), "with the boss in it");
            assert_eq!(presence.boss_pop(&monsters), None, "none while it stands");
            presence.group_won(map, group, 1, u64::MAX - 1);
            presence.boss_beaten(map, group, &monsters);
            stood.insert(map);
        }
        assert!(stood.len() > 1, "the draw moves it between fights");
        assert_eq!(served, 26);
    }
}
