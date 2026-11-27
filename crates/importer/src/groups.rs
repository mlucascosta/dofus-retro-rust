//! The monster groups of the maps (spec 46 §6.16): `grupos-mapas.txt`, one line per map that has a candidate or a fixed
//! group. The numbers come from the map scripts that the game loads, with the game's defaults for what a script does
//! not set; the dump's map table is not read for them. Each grade is the number the monster table gave to it (§6.10).
//!
//! A map line is `map:groups:minSize:fixSize:maxSize:monster,grade|monster,grade`, with an optional seventh field for
//! the fixed groups: `cell@monster,grade,grade|monster,grade!ms;cell@...`, where `ms` is the respawn time of the group
//! (spec 46 §6.19), taken from the dump's fixed-group table. `fixSize` is always `-1`: the scripts give no fixed size to
//! a random group.
use crate::scripts::{Built, Script, Table, Value};
use crate::store::Table as StoreTable;
use std::collections::{BTreeMap, HashSet};

/// The call that builds a map in the map scripts.
pub const MAP_CALL: &str = "MapDef";

/// The values a map has when its script does not set them (the game's defaults for a map).
const DEFAULT_GROUPS: i64 = 3;
const DEFAULT_MIN_SIZE: i64 = 1;
const DEFAULT_MAX_SIZE: i64 = 8;
/// The fixed size written for every random group.
const NO_FIXED_SIZE: i32 = -1;
/// The table of the dump that gives the respawn time of a fixed group, by map and cell (spec 46 §6.19).
pub const FIX_TABLE: &str = "mobgroups_fix";
/// The respawn time written for a fixed group the dump gives none for: the default of the game's table (30 000 ms).
pub const DEFAULT_RESPAWN_MS: i64 = 30_000;

/// The groups file, the number of map lines, candidates and fixed groups written, and the warnings found on the way.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct GroupFiles {
    pub groups: String,
    pub maps: usize,
    pub candidates: usize,
    pub fixed: usize,
    pub warnings: Vec<String>,
}

/// What one map gives: its line (`None` when it has nothing to write), the counts and the warnings.
#[derive(Debug, Default, PartialEq, Eq)]
struct MapLines {
    line: Option<String>,
    candidates: usize,
    fixed: usize,
    warnings: Vec<String>,
}

/// The respawn time of each fixed group, by `(map, cell)`.
pub type RespawnTimes = BTreeMap<(i64, i64), i64>;

/// The respawn times of the fixed groups, by `(map, cell)`, read from the dump's fixed-group table, with the notes for the
/// report. A dump without the table gives none, with a note: every fixed group then gets the default time.
pub fn respawn_times(table: Option<&StoreTable>) -> Result<(RespawnTimes, Vec<String>), String> {
    let Some(table) = table else {
        let note = format!("no {FIX_TABLE} table in the dump: every fixed group gets {DEFAULT_RESPAWN_MS} ms");
        return Ok((BTreeMap::new(), vec![note]));
    };
    let (map, cell, timer) =
        (table.column(FIX_TABLE, "mapid")?, table.column(FIX_TABLE, "cellid")?, table.column(FIX_TABLE, "Timer")?);
    let mut times = BTreeMap::new();
    for row in &table.rows {
        let whole = |column: usize, name: &str| {
            row[column].as_int().ok_or_else(|| format!("{FIX_TABLE} {name} is not a whole number"))
        };
        let timer = whole(timer, "Timer")?;
        if timer < 0 {
            return Err(format!("{FIX_TABLE} Timer {timer} is negative"));
        }
        times.insert((whole(map, "mapid")?, whole(cell, "cellid")?), timer);
    }
    Ok((times, Vec::new()))
}

/// Writes the groups file from the map scripts. `grades` maps each `(monster, grade)` of the dump to the grade number
/// it has in `monstros.txt`, and `times` gives the respawn time of a fixed group by `(map, cell)`. Any error stops this
/// file; the warnings are kept for the report.
pub fn convert(
    script: &Script,
    grades: &BTreeMap<(i64, i64), u8>,
    times: &BTreeMap<(i64, i64), i64>,
) -> Result<GroupFiles, Vec<String>> {
    let mut errors = Vec::new();
    let mut maps: Vec<(i64, &Built)> = Vec::new();
    for built in script.built(MAP_CALL) {
        match built.call.args.first().and_then(Value::as_int) {
            Some(id) => maps.push((id, built)),
            None => errors.push(format!("a {MAP_CALL} call has no whole number id")),
        }
    }
    if maps.is_empty() && errors.is_empty() {
        return Err(vec![format!("no {MAP_CALL} call in the map scripts")]);
    }
    maps.sort_by_key(|(id, _)| *id);

    let mut out = GroupFiles::default();
    let mut seen = HashSet::new();
    for (id, built) in maps {
        if !seen.insert(id) {
            errors.push(format!("map {id} appears twice"));
            continue;
        }
        match read_map(id, &built.fields, grades, times) {
            Ok(map) => {
                out.warnings.extend(map.warnings);
                if let Some(line) = map.line {
                    out.groups.push_str(&line);
                    out.maps += 1;
                    out.candidates += map.candidates;
                    out.fixed += map.fixed;
                }
            }
            Err(e) => errors.push(e),
        }
    }

    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

/// Reads the fields of one map into its line. A field that is not a whole number, or a list that is not a list, is an
/// error for the whole file.
fn read_map(
    id: i64,
    fields: &Table,
    grades: &BTreeMap<(i64, i64), u8>,
    times: &BTreeMap<(i64, i64), i64>,
) -> Result<MapLines, String> {
    let groups = whole(fields, "mobGroupsCount", DEFAULT_GROUPS, id)?;
    let min_size = whole(fields, "mobGroupsMinSize", DEFAULT_MIN_SIZE, id)?;
    let max_size = whole(fields, "mobGroupsMaxSize", DEFAULT_MAX_SIZE, id)?;

    let mut warnings = Vec::new();
    let had_candidates = present(fields, "allowedMobGrades");
    let pairs = candidates(id, fields, grades, &mut warnings)?;
    let fixed = fixed_groups(id, fields, grades, times, &mut warnings)?;

    if pairs.is_empty() && fixed.is_empty() {
        // A script without a candidate list is the default of the game (no group), not a fault.
        if had_candidates {
            warnings.push(format!("map {id}: no candidate is left, so no group line"));
        }
        return Ok(MapLines { warnings, ..MapLines::default() });
    }
    let mut line = format!("{id}:{groups}:{min_size}:{NO_FIXED_SIZE}:{max_size}:{}", pairs.join("|"));
    if !fixed.is_empty() {
        line.push(':');
        line.push_str(&fixed.join(";"));
    }
    line.push('\n');
    Ok(MapLines { line: Some(line), candidates: pairs.len(), fixed: fixed.len(), warnings })
}

/// A whole number field of the map, or its default when the script does not set it.
fn whole(fields: &Table, name: &str, default: i64, id: i64) -> Result<i32, String> {
    match fields.get(name) {
        None | Some(Value::Nil) => Ok(default as i32),
        Some(value) => value
            .as_int()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| format!("map {id}: {name} is not a whole number")),
    }
}

fn present(fields: &Table, name: &str) -> bool {
    !matches!(fields.get(name), None | Some(Value::Nil))
}

/// A list field of the map (`None` when the script does not set it). A value that is not a table is an error.
fn list_field<'a>(fields: &'a Table, name: &str, id: i64) -> Result<Option<&'a Table>, String> {
    match fields.get(name) {
        None | Some(Value::Nil) => Ok(None),
        Some(value) => value.as_table().map(Some).ok_or_else(|| format!("map {id}: {name} is not a list")),
    }
}

/// The candidates of the map as `monster,grade` pairs with the grade numbers of `monstros.txt`. A pair that does not read
/// as two numbers, or whose grade is not in the monster table, is left out with a warning.
fn candidates(
    id: i64,
    fields: &Table,
    grades: &BTreeMap<(i64, i64), u8>,
    warnings: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let Some(list) = list_field(fields, "allowedMobGrades", id)? else {
        return Ok(Vec::new());
    };
    let mut pairs = Vec::new();
    for (n, item) in list.positional().into_iter().enumerate() {
        let pair = item.as_table().and_then(|t| Some((t.index(1)?.as_int()?, t.index(2)?.as_int()?)));
        let Some((monster, grade)) = pair else {
            warnings.push(format!("map {id}: candidate {} is not a pair of numbers, left out", n + 1));
            continue;
        };
        match grades.get(&(monster, grade)) {
            Some(number) => pairs.push(format!("{monster},{number}")),
            None => {
                warnings.push(format!("map {id}: candidate {monster},{grade} has no grade in monstros.txt, left out"))
            }
        }
    }
    Ok(pairs)
}

/// The fixed groups of the map as `cell@monster,grade,grade|monster,grade!ms`, one item per group of the script, the time
/// from `times` (the default for a cell of `-1`, which has no row). A member whose grades are all left out is dropped; a
/// group with no member left is dropped; each with a warning.
fn fixed_groups(
    id: i64,
    fields: &Table,
    grades: &BTreeMap<(i64, i64), u8>,
    times: &BTreeMap<(i64, i64), i64>,
    warnings: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let Some(list) = list_field(fields, "staticGroups", id)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (n, item) in list.positional().into_iter().enumerate() {
        let at = n + 1;
        let Some(item) = item.as_table() else {
            return Err(format!("map {id}: staticGroups item {at} is not a table"));
        };
        let cell = item.index(1).and_then(Value::as_int).and_then(|c| i32::try_from(c).ok());
        let Some(cell) = cell else {
            return Err(format!("map {id}: staticGroups item {at} has no whole cell"));
        };
        let Some(members) = item.index(2).and_then(Value::as_table) else {
            return Err(format!("map {id}: staticGroups item {at} has no list of monsters"));
        };
        let mut parts = Vec::new();
        for member in members.positional() {
            let parts_of = member.as_table().and_then(|t| Some((t.index(1)?.as_int()?, t.index(2)?.as_table()?)));
            let Some((monster, graded)) = parts_of else {
                warnings.push(format!(
                    "map {id}: static group at cell {cell} has a member that is not monster and grades, left out"
                ));
                continue;
            };
            let mut numbers = Vec::new();
            for grade in graded.positional() {
                match grade.as_int().and_then(|g| grades.get(&(monster, g))) {
                    Some(number) => numbers.push(number.to_string()),
                    None => warnings.push(format!(
                        "map {id}: static group at cell {cell}, monster {monster}, grade {}: no grade in monstros.txt, left out",
                        grade.as_int().unwrap_or(0)
                    )),
                }
            }
            if numbers.is_empty() {
                warnings
                    .push(format!("map {id}: static group at cell {cell}, monster {monster}: no grade left, left out"));
                continue;
            }
            parts.push(format!("{monster},{}", numbers.join(",")));
        }
        if parts.is_empty() {
            warnings.push(format!("map {id}: static group at cell {cell} has no member left, left out"));
            continue;
        }
        let timer = match cell {
            -1 => DEFAULT_RESPAWN_MS,
            _ => times.get(&(id, i64::from(cell))).copied().unwrap_or(DEFAULT_RESPAWN_MS),
        };
        out.push(format!("{cell}@{}!{timer}", parts.join("|")));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs one script source as one file of the map scripts.
    fn script_of(source: &str) -> Script {
        let mut script = Script::new();
        let skipped = script.run(source).expect("the source lexes");
        assert!(skipped.is_empty(), "{skipped:?}");
        script
    }

    /// Grade 2 of monster 9001 is written as grade 1 (grade 1 was left out); grade 1 of 9002 is written as 2.
    fn grades() -> BTreeMap<(i64, i64), u8> {
        [((9001, 2), 1), ((9002, 1), 2)].into_iter().collect()
    }

    /// No dump time for any cell, unless a test gives one.
    fn times() -> BTreeMap<(i64, i64), i64> {
        BTreeMap::new()
    }

    fn convert_source(source: &str) -> Result<GroupFiles, Vec<String>> {
        convert(&script_of(source), &grades(), &times())
    }

    #[test]
    fn a_map_line_takes_the_script_numbers_and_the_grade_numbers() {
        let files = convert_source(
            "local map = MapDef(5001, 'd', 'k', 'c', 1, 1, 0, 0, 1)\n\
             map.mobGroupsCount = 3\nmap.mobGroupsMinSize = 1\nmap.mobGroupsMaxSize = 3\n\
             map.allowedMobGrades = { {9001, 2}, {9002, 1} }\n",
        )
        .expect("converts");
        assert_eq!(files.groups, "5001:3:1:-1:3:9001,1|9002,2\n");
        assert_eq!((files.maps, files.candidates, files.fixed), (1, 2, 0));
        assert!(files.warnings.is_empty(), "{:?}", files.warnings);
    }

    #[test]
    fn a_map_that_sets_no_numbers_gets_the_game_defaults() {
        let files = convert_source(
            "local map = MapDef(5002, 'd', 'k', 'c', 1, 1, 0, 0, 1)\nmap.allowedMobGrades = { {9001, 2} }\n",
        )
        .expect("converts");
        assert_eq!(files.groups, "5002:3:1:-1:8:9001,1\n");
    }

    #[test]
    fn a_zero_or_negative_count_is_written_as_it_is_for_the_server_to_decide() {
        let files =
            convert_source("local map = MapDef(5003)\nmap.mobGroupsCount = -1\nmap.allowedMobGrades = { {9002, 1} }\n")
                .expect("converts");
        assert_eq!(files.groups, "5003:-1:1:-1:8:9002,2\n");
    }

    #[test]
    fn a_candidate_without_a_written_grade_or_with_bad_text_is_left_out_with_a_warning() {
        let files = convert_source(
            "local map = MapDef(5004)\nmap.allowedMobGrades = { {9001, 2}, {9001, 9}, {'x', 1}, {9002} }\n",
        )
        .expect("converts");
        assert_eq!(files.groups, "5004:3:1:-1:8:9001,1\n");
        assert_eq!(files.warnings.len(), 3, "{:?}", files.warnings);
    }

    #[test]
    fn a_map_without_candidate_or_fixed_group_has_no_line_and_no_warning() {
        let files = convert_source("local map = MapDef(5005)\nmap.mobGroupsCount = 3\n").expect("converts");
        assert_eq!(files.groups, "");
        assert_eq!(files.maps, 0);
        assert!(files.warnings.is_empty(), "{:?}", files.warnings);
    }

    #[test]
    fn a_map_whose_candidates_are_all_left_out_has_no_line_and_a_warning() {
        let files =
            convert_source("local map = MapDef(5006)\nmap.allowedMobGrades = { {9009, 9} }\n").expect("converts");
        assert_eq!(files.groups, "");
        assert!(files.warnings.iter().any(|w| w.starts_with("map 5006: no candidate")), "{:?}", files.warnings);
    }

    #[test]
    fn fixed_groups_keep_their_cell_and_grade_numbers_and_come_last_on_the_line() {
        let files = convert_source(
            "local g1 = { {9001, {2}}, {9002, {1, 3}} }\n\
             local map = MapDef(5007)\nmap.staticGroups = { {295, g1}, {-1, { {9002, {1}} }} }\n",
        )
        .expect("converts");
        assert_eq!(files.groups, "5007:3:1:-1:8::295@9001,1|9002,2!30000;-1@9002,2!30000\n");
        assert_eq!((files.maps, files.candidates, files.fixed), (1, 0, 2));
        assert_eq!(files.warnings.len(), 1, "grade 3 of 9002 is not in the table: {:?}", files.warnings);
    }

    #[test]
    fn a_fixed_group_with_no_member_left_is_dropped_and_warned() {
        let files = convert_source(
            "local map = MapDef(5008)\nmap.allowedMobGrades = { {9001, 2} }\nmap.staticGroups = { {300, { {9009, {1}} }} }\n",
        )
        .expect("converts");
        assert_eq!(files.groups, "5008:3:1:-1:8:9001,1\n");
        assert!(files.warnings.iter().any(|w| w.contains("cell 300 has no member left")), "{:?}", files.warnings);
    }

    #[test]
    fn the_lines_come_in_the_order_of_the_map_id() {
        let files = convert_source(
            "local a = MapDef(5010)\na.allowedMobGrades = { {9002, 1} }\nlocal b = MapDef(5004)\nb.allowedMobGrades = { {9001, 2} }\n",
        )
        .expect("converts");
        assert_eq!(files.groups, "5004:3:1:-1:8:9001,1\n5010:3:1:-1:8:9002,2\n");
    }

    #[test]
    fn a_list_that_is_not_a_list_or_a_number_that_is_not_whole_is_an_error() {
        let errors = convert_source("local map = MapDef(5011)\nmap.mobGroupsCount = 'x'\n").unwrap_err();
        assert!(errors[0].contains("mobGroupsCount is not a whole number"), "{errors:?}");
        let errors = convert_source("local map = MapDef(5012)\nmap.allowedMobGrades = 4\n").unwrap_err();
        assert!(errors[0].contains("allowedMobGrades is not a list"), "{errors:?}");
    }

    #[test]
    fn a_map_given_twice_is_an_error() {
        let errors = convert_source("local a = MapDef(5006)\nlocal b = MapDef(5006)\n").unwrap_err();
        assert_eq!(errors, ["map 5006 appears twice"]);
    }

    #[test]
    fn scripts_without_any_map_call_are_an_error() {
        let errors = convert(&script_of("Other = 1\n"), &grades(), &times()).unwrap_err();
        assert_eq!(errors, ["no MapDef call in the map scripts"]);
    }

    /// The fixed-group table of the dump, with three invented rows.
    const FIX_CREATE: &str =
        "CREATE TABLE `mobgroups_fix` (`mapid`, `cellid`, `groupData`, `Donjon`, `Salle`, `Timer`);";

    fn fix_store(rows: &str) -> crate::store::Store {
        let mut store = crate::store::Store::new(&[FIX_TABLE]);
        let sql = format!("{FIX_CREATE}\n{rows}");
        let mut reader = crate::sql::Reader::new(sql.as_bytes());
        while let Some(statement) = reader.next_statement().expect("valid sql") {
            store.apply(statement).expect("applies");
        }
        store
    }

    #[test]
    fn a_fixed_group_takes_the_dump_time_of_its_map_and_cell_and_a_free_cell_the_default() {
        let mut times = BTreeMap::new();
        times.insert((5007, 295), 45_000);
        times.insert((5007, -1), 9);
        let files = convert(
            &script_of(
                "local g1 = { {9001, {2}} }\nlocal map = MapDef(5007)\nmap.staticGroups = { {295, g1}, {-1, g1} }\n",
            ),
            &grades(),
            &times,
        )
        .expect("converts");
        assert_eq!(files.groups, "5007:3:1:-1:8::295@9001,1!45000;-1@9001,1!30000\n");
    }

    #[test]
    fn the_respawn_times_are_read_by_map_and_cell_and_a_missing_table_is_a_note() {
        let store = fix_store(
            "INSERT INTO `mobgroups_fix` VALUES (5007, 295, '9001,1,1', 'x', '0', 45000);\n\
             INSERT INTO `mobgroups_fix` VALUES (5008, 295, '9001,1,1', 'x', '0', 600000);",
        );
        let (times, notes) = respawn_times(store.table(FIX_TABLE)).expect("reads");
        assert_eq!(times.get(&(5007, 295)), Some(&45_000));
        assert_eq!(times.get(&(5008, 295)), Some(&600_000));
        assert_eq!(times.get(&(5007, 296)), None, "no row, no time");
        assert!(notes.is_empty());
        let (none, notes) = respawn_times(None).expect("reads");
        assert!(none.is_empty());
        assert_eq!(notes.len(), 1, "{notes:?}");
    }

    #[test]
    fn a_negative_respawn_time_is_an_error() {
        let store = fix_store("INSERT INTO `mobgroups_fix` VALUES (5007, 295, '9001,1,1', 'x', '0', -5);");
        assert!(respawn_times(store.table(FIX_TABLE)).is_err());
    }
}
