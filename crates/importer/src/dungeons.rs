//! The dungeons (spec 50): `masmorras.txt`, with the entrances (the door keeper, the key and where it leads), the rooms
//! (where the winners of a fight are taken) and the fixed group of each room, which goes to the groups file.
//!
//! Three kinds of script give it: the one that creates each dungeon (key, question, the two answers and the first room),
//! the scripts of the NPCs (the model of the door keeper and the dungeon it opens) and one script per dungeon (a local
//! table of rooms: the destination after a win, and the cell and members of the fixed group).
use crate::scripts::{Key, Script, Table, Value};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

/// The script that creates the dungeons, relative to the folder of the init file.
const CREATION_FILE: &str = "data/Dungeons.lua";
/// The folder of the NPC scripts and the folder of the dungeon scripts, relative to the folder of the init file.
const NPC_FOLDER: &str = "data/npcs";
const DUNGEON_FOLDER: &str = "data/dungeons";

/// Everything the dungeons read: the creation script and the sources of the NPC and dungeon scripts, as
/// `(file name for the report, source)`.
#[derive(Debug, Default)]
pub struct Sources {
    pub creation: Script,
    pub npcs: Vec<(String, String)>,
    pub dungeons: Vec<(String, String)>,
}

/// Reads the scripts of the dungeons from the folder of the init file. A file that is not text is read with the bad bytes
/// replaced (only names and numbers matter here).
pub fn read_sources(init_path: &Path) -> Result<Sources, String> {
    let dir = init_path.parent().unwrap_or(Path::new("."));
    let text = |path: &Path| -> Result<String, String> {
        std::fs::read(path)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    let mut sources = Sources::default();
    let creation = dir.join(CREATION_FILE);
    sources
        .creation
        .run(&text(&creation)?)
        .map_err(|e| format!("{}: line {}: {}", creation.display(), e.line, e.message))?;
    for (folder, into) in [(NPC_FOLDER, &mut sources.npcs), (DUNGEON_FOLDER, &mut sources.dungeons)] {
        for file in crate::data_dir::lua_files(&dir.join(folder))? {
            let shown = file.strip_prefix(dir).unwrap_or(&file).display().to_string();
            into.push((shown, text(&file)?));
        }
    }
    Ok(sources)
}

/// Gives each map of the dungeon scripts its fixed group, as the scripts do when they load (the group of a room replaces
/// the map's own list). The groups file then has them. Returns how many maps got one; a map with no map script is
/// reported.
pub fn inject_groups(script: &mut Script, dungeons: &[(String, String)], warnings: &mut Vec<String>) -> usize {
    let mut count = 0;
    for (file, source) in dungeons {
        let rooms = match rooms_of(source) {
            Ok(rooms) => rooms,
            Err(e) => {
                warnings.push(format!("{file}: {e}, no group injected"));
                continue;
            }
        };
        for room in rooms {
            let Some((cell, members)) = &room.group else { continue };
            if script.set_built_field(crate::groups::MAP_CALL, room.map, "staticGroups", static_groups(*cell, members))
            {
                count += 1;
            } else {
                warnings.push(format!("{file}: map {} has no map script, its fixed group is left out", room.map));
            }
        }
    }
    count
}

/// The call that creates a dungeon in the scripts.
pub const DUNGEON_CALL: &str = "Dungeon";
/// The local table of rooms of a dungeon script.
const ROOMS_LOCAL: &str = "mapInfos";
/// The text that marks a door keeper of the standard form in an NPC script.
const KEEPER_MARK: &str = ":onTalkToGateKeeper(";
/// The call that creates an NPC in its script.
const NPC_CALL: &str = "Npc(";

/// A dungeon, as its creation call gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entrance {
    pub key: i64,
    pub question: i64,
    pub keychain_answer: i64,
    pub key_answer: i64,
    pub map: i64,
    pub cell: i64,
}

/// One room of a dungeon script: where a win leads, and the fixed group of the room.
#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    pub map: i64,
    pub dest: Option<(i64, i64)>,
    /// The cell and the members (`{monster, {grades}}` items, as the script wrote them) of the fixed group.
    pub group: Option<(i64, Table)>,
}

/// A room's end-of-fight function that chooses the destination by how many monsters of a model were defeated: with
/// exactly `count` of `monster` the winners go to `then`, else to `otherwise` (spec 50 T223).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountRule {
    pub map: i64,
    pub monster: i64,
    pub count: i64,
    pub then: (i64, i64),
    pub otherwise: (i64, i64),
}

/// The text of `masmorras.txt`, its counts, and what was left out.
#[derive(Debug, Default, PartialEq)]
pub struct DungeonFiles {
    pub text: String,
    pub entrances: usize,
    pub rooms: usize,
    pub warnings: Vec<String>,
}

/// The dungeons of the creation scripts, by the name of the global that holds each.
pub fn entrances(script: &Script, warnings: &mut Vec<String>) -> BTreeMap<String, Entrance> {
    let mut out = BTreeMap::new();
    for (name, call) in script.globals_of_call(DUNGEON_CALL) {
        let n = |i: usize| call.args.get(i).and_then(Value::as_int);
        let dest = call.args.get(4).and_then(Value::as_table);
        let at = |i: i64| dest.and_then(|t| t.index(i)).and_then(Value::as_int);
        match (n(0), n(1), n(2), n(3), at(1), at(2)) {
            (Some(key), Some(question), Some(keychain_answer), Some(key_answer), Some(map), Some(cell)) => {
                out.insert(name.to_owned(), Entrance { key, question, keychain_answer, key_answer, map, cell });
            }
            _ => warnings.push(format!("dungeon {name}: the creation call does not read, left out")),
        }
    }
    out
}

/// The text of the preamble form of a keeper: the dungeon is kept in a local of the script.
const LOCAL_MARK: &str = "local dungeon = ";

/// A door keeper found in an NPC script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keeper {
    pub model: i64,
    /// The name of the global that holds the dungeon the NPC opens.
    pub dungeon: String,
    /// True when the first question of the NPC is already the one of the dungeon (the standard form); false when the
    /// NPC opens with a question of its own and one of its answers leads to the dungeon's.
    pub direct: bool,
}

/// The name made of the letters, digits and `_` that end (`before`) or start (`after`) the text.
fn name_before(text: &str) -> String {
    let rev: String = text.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    rev.chars().rev().collect()
}

fn name_after(text: &str) -> String {
    text.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()
}

/// The door keeper of an NPC script: the model of the NPC and the dungeon it opens. The standard form calls the
/// dungeon's talk method; the other form keeps the dungeon in a local and uses its key and keychain answers itself.
pub fn keeper_of(source: &str) -> Option<Keeper> {
    let after = &source[source.find(NPC_CALL)? + NPC_CALL.len()..];
    let digits: String = after.trim_start().chars().take_while(char::is_ascii_digit).collect();
    let model: i64 = digits.parse().ok()?;
    if let Some(mark) = source.find(KEEPER_MARK) {
        let name = name_before(&source[..mark]);
        return (!name.is_empty()).then_some(Keeper { model, dungeon: name, direct: true });
    }
    let at = source.find(LOCAL_MARK)?;
    let name = name_after(&source[at + LOCAL_MARK.len()..]);
    let uses_answers = source.contains("dungeon.keyResponseID");
    (!name.is_empty() && uses_answers).then_some(Keeper { model, dungeon: name, direct: false })
}

/// The text after the first `marker` in `source`, when there is one.
fn after<'a>(source: &'a str, marker: &str) -> Option<&'a str> {
    source.find(marker).map(|at| &source[at + marker.len()..])
}

/// The integer written at the start of `text` (after spaces).
fn leading_int(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The inline form of a door keeper: the NPC script holds the dungeon itself, as `local dungeonKeyId = N`,
/// `local enterDungeonDest = {map, cell}`, `local showKeyResponse = N` and, in the branch of the first dialogue step
/// (`answer == 0`), `p:ask(question, responses)` where the responses are built with the key answer. The script has one
/// answer for the key and the keychain alike, so both columns get it. A script that opens with questions of its own
/// has no such branch and is left out. Returns the model of the NPC and the entrance.
pub fn inline_keeper_of(source: &str) -> Option<(i64, Entrance)> {
    let model = leading_int(after(source, NPC_CALL)?)?;
    let key = leading_int(after(source, "local dungeonKeyId =")?)?;
    let dest = after(source, "local enterDungeonDest = {")?;
    let (map, cell) = (leading_int(dest)?, leading_int(after(dest, ",")?)?);
    let answer = leading_int(after(source, "local showKeyResponse =")?)?;
    let first = after(source, "answer == 0 then")?;
    let first = &first[..first.find("elseif").unwrap_or(first.len())];
    let responses = after(first, "local responses =")?;
    if !responses.contains("{showKeyResponse") {
        return None;
    }
    let question = leading_int(after(first, "p:ask(")?)?;
    Some((model, Entrance { key, question, keychain_answer: answer, key_answer: answer, map, cell }))
}

/// The rooms of one dungeon script. The file is read alone, because every dungeon script names its table the same.
pub fn rooms_of(source: &str) -> Result<Vec<Room>, String> {
    let mut script = Script::new();
    script.run(source).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let Some(table) = script.local(ROOMS_LOCAL).and_then(Value::as_table) else {
        return Ok(Vec::new());
    };
    let mut rooms = Vec::new();
    for (key, value) in &table.entries {
        let (Key::Int(position), Some(fields)) = (key, value.as_table()) else {
            return Err(format!("{ROOMS_LOCAL} has an entry that is not a map number with a table"));
        };
        // A list entry names its map in a `mapId` field; its position in the list is not a map.
        let map = &fields.get("mapId").and_then(Value::as_int).unwrap_or(*position);
        let dest = match fields.get("winDest").and_then(Value::as_table) {
            Some(t) => match (t.index(1).and_then(Value::as_int), t.index(2).and_then(Value::as_int)) {
                (Some(m), Some(c)) => Some((m, c)),
                _ => return Err(format!("map {map}: winDest is not a map and a cell")),
            },
            None => None,
        };
        let group =
            match (fields.get("groupCell").and_then(Value::as_int), fields.get("group").and_then(Value::as_table)) {
                (Some(cell), Some(members)) => Some((cell, members.clone())),
                _ => None,
            };
        rooms.push(Room { map: *map, dest, group });
    }
    Ok(rooms)
}

/// The count rule of a dungeon script: the function that counts the defeated monsters of a model and picks one of two
/// entries of the room list (by position, from one), installed on one map as `if v.mapId == <map> then`. Only the form
/// `count == N` with an `else` is read; any other end-of-fight function is not a rule.
pub fn count_rule_of(source: &str) -> Result<Option<CountRule>, String> {
    let Some(at) = source.find("countFightersForMobId(") else { return Ok(None) };
    let rest = &source[at + "countFightersForMobId(".len()..];
    let monster = rest.split(',').nth(1).and_then(leading_int);
    let Some(monster) = monster else { return Err("count rule: the monster is not a number".to_owned()) };
    let branch = &rest[after(rest, "if count == ").map_or(0, |t| rest.len() - t.len())..];
    let count = leading_int(branch).ok_or("count rule: no `count == N`")?;
    let entry = |text: &str| -> Result<i64, String> {
        let tail = after(text, "mapInfos[").ok_or("count rule: no room entry")?;
        leading_int(tail).ok_or_else(|| "count rule: the room entry is not a number".to_owned())
    };
    let then_at = after(branch, "then").ok_or("count rule: no then")?;
    let else_at = after(then_at, "else").ok_or("count rule: no else")?;
    let then_entry = entry(&then_at[..then_at.len() - else_at.len()])?;
    let else_entry = entry(else_at)?;
    let map = leading_int(after(source, "v.mapId == ").ok_or("count rule: not installed on a map")?)
        .ok_or("count rule: the map is not a number")?;
    let rooms = rooms_of(source)?;
    let dest = |n: i64| -> Result<(i64, i64), String> {
        rooms
            .get(usize::try_from(n - 1).map_err(|_| "count rule: entry before the list")?)
            .and_then(|r| r.dest)
            .ok_or_else(|| format!("count rule: entry {n} of the list has no destination"))
    };
    Ok(Some(CountRule { map, monster, count, then: dest(then_entry)?, otherwise: dest(else_entry)? }))
}

/// A room rule of a dungeon whose rooms send the winners by the kind of monster they beat: with exactly `count` monsters
/// of `monster` defeated the winners go to `dest` (spec 50 T267).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitRule {
    pub map: i64,
    pub monster: i64,
    pub count: i64,
    pub dest: (i64, i64),
}

/// The members of the local group lists of a script, in the order they are written: `(name, monsters)`.
fn local_groups(script: &Script, source: &str) -> Vec<(String, Vec<i64>)> {
    let mut out = Vec::new();
    for line in source.lines() {
        let Some(rest) = line.strip_prefix("local ") else { continue };
        let Some((name, value)) = rest.split_once('=') else { continue };
        let name = name.trim();
        if !value.trim().starts_with('{') || name.contains(' ') {
            continue;
        }
        let Some(table) = script.local(name).and_then(Value::as_table) else { continue };
        let members: Vec<i64> = table
            .entries
            .iter()
            .filter_map(|(_, v)| v.as_table().and_then(|t| t.index(1)).and_then(Value::as_int))
            .collect();
        if !members.is_empty() {
            out.push((name.to_owned(), members));
        }
    }
    out
}

/// The room rules of a dungeon script that picks the next room by the monster beaten: a `mapsInfo` table with a `down`
/// and a `right` destination per room, the models `downMobId` and `rightMobId` whose defeat takes those ways, and the
/// model `bossMobId` whose defeat takes the winners to the place of its `p:teleport`. The number of monsters of each
/// model is counted in the first local group list that holds it. A script of another form gives no rule.
pub fn exit_rules_of(source: &str) -> Result<Vec<ExitRule>, String> {
    let model = |name: &str| after(source, &format!("local {name} =")).and_then(leading_int);
    let (Some(down), Some(right), Some(boss)) = (model("downMobId"), model("rightMobId"), model("bossMobId")) else {
        return Ok(Vec::new());
    };
    let mut script = Script::new();
    script.run(source).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let Some(rooms) = script.local("mapsInfo").and_then(Value::as_table) else { return Ok(Vec::new()) };
    let groups = local_groups(&script, source);
    let count = |monster: i64| -> Result<i64, String> {
        let group = groups.iter().find(|(_, members)| members.contains(&monster));
        group
            .map(|(_, members)| members.iter().filter(|m| **m == monster).count() as i64)
            .ok_or_else(|| format!("no group list holds monster {monster}"))
    };
    let pair = |t: &Table, field: &str| -> Option<(i64, i64)> {
        let t = t.get(field)?.as_table()?;
        Some((t.index(1)?.as_int()?, t.index(2)?.as_int()?))
    };
    let boss_dest = {
        // the last such branch is the end-of-fight one (an earlier one only tells which group has the boss)
        let marker = "== bossMobId then";
        let at = source.rfind(marker).map(|at| &source[at + marker.len()..]).ok_or("no branch for the boss")?;
        let at = after(at, "p:teleport(").ok_or("the boss branch does not teleport")?;
        (
            leading_int(at).ok_or("the boss place is not a map")?,
            leading_int(after(at, ",").ok_or("no cell")?).ok_or("no cell")?,
        )
    };
    let mut rules = Vec::new();
    for (key, value) in &rooms.entries {
        let (Key::Int(map), Some(fields)) = (key, value.as_table()) else { continue };
        for (monster, field) in [(down, "down"), (right, "right")] {
            let dest = pair(fields, field).ok_or_else(|| format!("map {map}: {field} is not a map and a cell"))?;
            rules.push(ExitRule { map: *map, monster, count: count(monster)?, dest });
        }
        rules.push(ExitRule { map: *map, monster: boss, count: count(boss)?, dest: boss_dest });
    }
    Ok(rules)
}

/// The `staticGroups` value a room's fixed group makes: a list with one item, `{cell, {members}}`.
pub fn static_groups(cell: i64, members: &Table) -> Value {
    let item = Table {
        entries: vec![(Key::Int(1), Value::Number(cell as f64)), (Key::Int(2), Value::Table(members.clone()))],
    };
    Value::Table(Table { entries: vec![(Key::Int(1), Value::Table(item))] })
}

/// Writes `masmorras.txt` from the dungeon creation script, the sources of the NPC scripts and the rooms of the dungeon
/// scripts (each given as `(name for the report, source)`). A dungeon that a keeper names but the script lacks and a
/// script that does not read are reported; a model that is a keeper twice is refused. A map that two dungeon scripts
/// both give a room to gets the room of the script read last (the files are read in name order), with a warning.
pub fn convert(
    script: &Script,
    npcs: &[(String, String)],
    dungeons: &[(String, String)],
) -> Result<DungeonFiles, Vec<String>> {
    let mut out = DungeonFiles::default();
    let by_name = entrances(script, &mut out.warnings);
    if by_name.is_empty() {
        return Err(vec![format!("no {DUNGEON_CALL} call in the scripts")]);
    }
    let mut errors = Vec::new();
    let mut lines = String::new();
    let mut seen_models = BTreeMap::new();
    for (file, source) in npcs {
        let (model, e, direct) = if let Some(keeper) = keeper_of(source) {
            let Some(e) = by_name.get(&keeper.dungeon) else {
                out.warnings
                    .push(format!("{file}: the keeper opens {}, which no script creates, left out", keeper.dungeon));
                continue;
            };
            (keeper.model, *e, keeper.direct)
        } else if let Some((model, e)) = inline_keeper_of(source) {
            (model, e, true)
        } else {
            continue;
        };
        if let Some(other) = seen_models.insert(model, file) {
            errors.push(format!("{file}: model {model} is a keeper in {other} too"));
            continue;
        }
        let _ = writeln!(
            lines,
            "E{model}:{}:{}:{}:{}:{}:{}:{}",
            e.question,
            e.key,
            e.key_answer,
            e.keychain_answer,
            e.map,
            e.cell,
            u8::from(direct)
        );
        out.entrances += 1;
    }
    let mut rooms: BTreeMap<i64, (String, (i64, i64))> = BTreeMap::new();
    for (file, source) in dungeons {
        match rooms_of(source) {
            Ok(found) => {
                for room in found {
                    let Some(dest) = room.dest else { continue };
                    if let Some((other, _)) = rooms.insert(room.map, (file.clone(), dest)) {
                        out.warnings
                            .push(format!("{file}: map {} is a room in {other} too, this one is kept", room.map));
                    }
                }
            }
            Err(e) => out.warnings.push(format!("{file}: {e}, left out")),
        }
    }
    let mut rules: BTreeMap<i64, CountRule> = BTreeMap::new();
    for (file, source) in dungeons {
        match count_rule_of(source) {
            Ok(Some(rule)) => {
                // the function replaces the plain destination of its map: its other branch is the room's own
                if rooms.get(&rule.map).is_some_and(|(_, d)| *d != rule.otherwise) {
                    out.warnings
                        .push(format!("{file}: map {} has another entry than the rule's else branch", rule.map));
                }
                rooms.insert(rule.map, (file.clone(), rule.otherwise));
                rules.insert(rule.map, rule);
            }
            Ok(None) => {}
            Err(e) => out.warnings.push(format!("{file}: {e}, the rule is left out")),
        }
    }
    let mut exit_rules = Vec::new();
    for (file, source) in dungeons {
        match exit_rules_of(source) {
            Ok(found) => exit_rules.extend(found),
            Err(e) => out.warnings.push(format!("{file}: {e}, the exit rules are left out")),
        }
    }
    for (map, (_, (dest_map, dest_cell))) in &rooms {
        let _ = writeln!(lines, "S{map}:{dest_map}:{dest_cell}");
        out.rooms += 1;
    }
    for rule in rules.values() {
        let _ = writeln!(lines, "R{}:{}:{}:{}:{}", rule.map, rule.monster, rule.count, rule.then.0, rule.then.1);
    }
    for rule in &exit_rules {
        let _ = writeln!(lines, "R{}:{}:{}:{}:{}", rule.map, rule.monster, rule.count, rule.dest.0, rule.dest.1);
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    out.text = lines;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CREATION: &str =
        "FooDungeon = Dungeon(100, 200, 300, 400, {5000, 10})\nBarDungeon = Dungeon(101, 201, 301, 401, {6000, 20})\n";

    fn creation() -> Script {
        let mut script = Script::new();
        script.run(CREATION).expect("lexes");
        script
    }

    #[test]
    fn creation_calls_give_the_entrances() {
        let mut warnings = Vec::new();
        let found = entrances(&creation(), &mut warnings);
        assert!(warnings.is_empty());
        assert_eq!(
            found["FooDungeon"],
            Entrance { key: 100, question: 200, keychain_answer: 300, key_answer: 400, map: 5000, cell: 10 }
        );
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn a_keeper_is_the_npc_model_and_the_dungeon_it_opens() {
        let source = "local npc = Npc(707, 9075)\nfunction npc:onTalk(p, answer)\n    FooDungeon:onTalkToGateKeeper(p, answer)\nend\n";
        assert_eq!(keeper_of(source), Some(Keeper { model: 707, dungeon: "FooDungeon".to_owned(), direct: true }));
        assert_eq!(keeper_of("local npc = Npc(1, 2)\nfunction npc:onTalk(p, a) p:ask(1, {}) end"), None);
        let other = "local npc = Npc(772, 30)\nlocal dungeon = BarDungeon\nfunction npc:onTalk(p, a)\n if a == dungeon.keyResponseID then end end";
        assert_eq!(keeper_of(other), Some(Keeper { model: 772, dungeon: "BarDungeon".to_owned(), direct: false }));
    }

    #[test]
    fn an_inline_keeper_keeps_the_dungeon_in_its_own_script() {
        let source = "local npc = Npc(886, 90)\nlocal dungeonKeyId = 8545\nlocal enterDungeonDest = {10360, 364}\n\
            local function talk(p, answer)\n    local showKeyResponse = 3358\n    if answer == 0 then\n        \
            local responses = has and {showKeyResponse, 3359} or {3359}\n        p:ask(3828, responses)\n    \
            elseif answer == showKeyResponse then\n        p:ask(1, {})\n    end\nend\n";
        let (model, e) = inline_keeper_of(source).expect("inline keeper");
        assert_eq!(model, 886);
        assert_eq!(
            e,
            Entrance { key: 8545, question: 3828, keychain_answer: 3358, key_answer: 3358, map: 10360, cell: 364 }
        );
        let opening = source.replace("answer == 0 then", "answer == 5 then");
        assert_eq!(inline_keeper_of(&opening), None);
        let files = convert(&creation(), &[("n.lua".to_owned(), source.to_owned())], &[]).expect("converts");
        assert_eq!(files.text, "E886:3828:8545:3358:3358:10360:364:1\n");
    }

    #[test]
    fn rooms_give_the_destination_and_the_fixed_group() {
        let source = "local g1 = {{134, {1, 2}}, {149, {3}}}\nlocal mapInfos = {\n [2073] = {groupCell = 270, group = g1, winDest = {2074, 409}},\n [2074] = {winDest = {2075, 12}},\n [2075] = {groupCell = 5, group = g1}\n}\n";
        let rooms = rooms_of(source).expect("reads");
        assert_eq!(rooms.len(), 3);
        assert_eq!(rooms[0].dest, Some((2074, 409)));
        assert_eq!(rooms[0].group.as_ref().map(|g| g.0), Some(270));
        assert_eq!(rooms[1].group, None);
        assert_eq!(rooms[2].dest, None);
    }

    #[test]
    fn list_rooms_take_their_map_from_the_map_id_field_not_from_the_position() {
        let source =
            "local mapInfos = {\n {mapId = 8541, winDest = {8542, 198}},\n {mapId = 8542, winDest = {8545, 320}}\n}\n";
        let rooms = rooms_of(source).expect("reads");
        assert_eq!(rooms.iter().map(|r| r.map).collect::<Vec<_>>(), [8541, 8542]);
        assert_eq!(rooms[1].dest, Some((8545, 320)));
    }

    const COUNT_RULE: &str = "local mapInfos = {\n {mapId = 1, winDest = {2, 3}},\n {mapId = 5, winDest = {6, 7}},\n \
        {mapId = 4, winDest = {8, 9}},\n {mapId = 5, winDest = {10, 11}}\n}\n\
        local function endFight5(p, isWinner, winners, losers)\n    local count = countFightersForMobId(losers, 123)\n    \
        local dest\n    if count == 2 then\n        dest = mapInfos[3].winDest\n    else\n        dest = mapInfos[4].winDest\n    end\n    \
        p:teleport(dest[1], dest[2])\nend\nfor _, v in ipairs(mapInfos) do\n    if v.mapId == 5 then\n        endFight = endFight5\n    end\nend\n";

    #[test]
    fn a_count_rule_picks_between_two_list_entries_by_the_monsters_defeated() {
        let rule = count_rule_of(COUNT_RULE).expect("reads").expect("a rule");
        assert_eq!(rule, CountRule { map: 5, monster: 123, count: 2, then: (8, 9), otherwise: (10, 11) });
        assert_eq!(count_rule_of("local mapInfos = {}\n").expect("reads"), None);
        let files = convert(&creation(), &[], &[("d.lua".to_owned(), COUNT_RULE.to_owned())]).expect("converts");
        assert_eq!(files.text, "S1:2:3\nS4:8:9\nS5:10:11\nR5:123:2:8:9\n");
    }

    #[test]
    fn convert_writes_keeper_entrances_and_rooms() {
        let npc = ("a.lua".to_owned(), "local npc = Npc(707, 1)\nBarDungeon:onTalkToGateKeeper(p, answer)".to_owned());
        let room = ("r.lua".to_owned(), "local mapInfos = {[1] = {winDest = {2, 3}}}".to_owned());
        let files = convert(&creation(), &[npc], &[room]).expect("converts");
        assert_eq!(files.text, "E707:201:101:401:301:6000:20:1\nS1:2:3\n");
        assert_eq!((files.entrances, files.rooms), (1, 1));
    }

    #[test]
    fn unknown_dungeon_and_repeated_rooms_are_reported_and_a_repeated_keeper_is_refused() {
        let npc =
            |f: &str| (f.to_owned(), "local npc = Npc(7, 1)\nNopeDungeon:onTalkToGateKeeper(p, answer)".to_owned());
        let files = convert(&creation(), &[npc("a.lua")], &[]).expect("converts");
        assert_eq!(files.entrances, 0);
        assert_eq!(files.warnings.len(), 1);
        let room = |f: &str, dest: &str| (f.to_owned(), format!("local mapInfos = {{[1] = {{winDest = {dest}}}}}"));
        let files = convert(&creation(), &[], &[room("a.lua", "{2, 3}"), room("b.lua", "{4, 5}")]).expect("converts");
        assert_eq!(files.text, "S1:4:5\n");
        assert_eq!(files.warnings.len(), 1);
        let keeper =
            |f: &str| (f.to_owned(), "local npc = Npc(7, 1)\nFooDungeon:onTalkToGateKeeper(p, answer)".to_owned());
        assert!(convert(&creation(), &[keeper("a.lua"), keeper("b.lua")], &[]).is_err());
    }

    #[test]
    fn room_groups_are_injected_into_the_map_scripts_and_reach_the_groups_file() {
        let mut script = Script::new();
        script.run("local map = MapDef(2073, 'd', 'k')\nmap.mobGroupsCount = 0\n").expect("lexes");
        let room = "local g = {{134, {1, 2}}}\nlocal mapInfos = {[2073] = {groupCell = 270, group = g, winDest = {1, 2}}, [9] = {groupCell = 1, group = g}}\n";
        let mut notes = Vec::new();
        let count = inject_groups(&mut script, &[("r.lua".to_owned(), room.to_owned())], &mut notes);
        assert_eq!(count, 1);
        assert_eq!(notes.len(), 1, "map 9 has no map script");
        let grades = [((134, 1), 1u8), ((134, 2), 2u8)].into_iter().collect();
        let files = crate::groups::convert(&script, &grades, &BTreeMap::new()).expect("converts");
        assert_eq!(files.fixed, 1);
        assert!(files.groups.contains("270@134,1,2!30000"), "{}", files.groups);
    }

    #[test]
    fn rooms_that_send_the_winners_by_the_monster_beaten_give_one_rule_per_way() {
        let source = "local downMobId = 819\nlocal rightMobId = 820\nlocal bossMobId = 289\n\
            local mapsInfo = {\n [100] = {down = {101, 5}, right = {102, 6}},\n [101] = {down = {100, 7}, right = {102, 8}}\n}\n\
            local bossGroup = {\n {289, {1}},\n {823, {1}}\n}\n\
            local groupA = {\n {820, {1}},\n {820, {1}},\n {281, {1}}\n}\n\
            local groupB = {\n {819, {1}},\n {819, {1}},\n {819, {1}}\n}\n\
            local function onFightEnd(p)\n if mob:id() == bossMobId then\n p:teleport(900, 50)\n end\nend\n";
        let rules = exit_rules_of(source).expect("reads");
        assert_eq!(rules.len(), 6);
        assert!(rules.contains(&ExitRule { map: 100, monster: 819, count: 3, dest: (101, 5) }));
        assert!(rules.contains(&ExitRule { map: 101, monster: 820, count: 2, dest: (102, 8) }));
        assert!(rules.contains(&ExitRule { map: 101, monster: 289, count: 1, dest: (900, 50) }));
        assert_eq!(exit_rules_of("local mapsInfo = {}\n").expect("reads"), Vec::new());
    }

    #[test]
    fn a_room_group_becomes_a_static_groups_value() {
        let members = Table { entries: vec![(Key::Int(1), Value::Number(1.0))] };
        let value = static_groups(9, &members);
        let item = value.as_table().and_then(|t| t.index(1)).and_then(Value::as_table).expect("an item");
        assert_eq!(item.index(1).and_then(Value::as_int), Some(9));
        assert_eq!(item.index(2).and_then(Value::as_table), Some(&members));
    }
}
