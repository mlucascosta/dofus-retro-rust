//! The monster groups of the maps (spec 46 §6.14): one line per map of the map table, in `grupos-mapas.txt`.
//!
//! A map line is `map:groups:minSize:fixSize:maxSize:monster,grade|monster,grade`. The four numbers are the dump's
//! columns as they are. The candidates are the pairs of the map's `monsters` text; each grade is the number the
//! monster table gave to that grade (spec 46 §6.10), so a candidate whose grade was left out is dropped with a warning.

use std::collections::{BTreeMap, HashSet};

use crate::sql::Value;
use crate::store::{Store, Table};

/// The table of maps in the dump.
pub const MAP_TABLE: &str = "maps";

/// The groups file, the number of map lines and candidates written, and the warnings found on the way.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct GroupFiles {
    pub groups: String,
    pub maps: usize,
    pub candidates: usize,
    pub warnings: Vec<String>,
}

/// The columns of the map table that the importer reads, by position in the table.
struct Columns {
    id: usize,
    groups: usize,
    min_size: usize,
    fix_size: usize,
    max_size: usize,
    monsters: usize,
}

impl Columns {
    fn resolve(table: &Table) -> Result<Columns, String> {
        let at = |name: &str| table.column(MAP_TABLE, name);
        Ok(Columns {
            id: at("id")?,
            groups: at("numgroup")?,
            min_size: at("minSize")?,
            fix_size: at("fixSize")?,
            max_size: at("maxSize")?,
            monsters: at("monsters")?,
        })
    }
}

/// Writes the groups file from the map table. `grades` maps each `(monster, grade)` of the dump to the grade number
/// it has in `monstros.txt`. Any error stops this file; the warnings are kept for the report.
pub fn convert(store: &Store, grades: &BTreeMap<(i64, i64), u8>) -> Result<GroupFiles, Vec<String>> {
    let Some(table) = store.table(MAP_TABLE) else {
        return Err(vec![format!("table {MAP_TABLE} is missing from the dump")]);
    };
    let cols = Columns::resolve(table).map_err(|e| vec![e])?;

    let mut rows: Vec<&Vec<Value>> = table.rows.iter().collect();
    rows.sort_by_key(|row| row[cols.id].as_int().unwrap_or(i64::MIN));

    let mut out = GroupFiles::default();
    let mut errors = Vec::new();
    let mut seen = HashSet::new();

    for row in rows {
        let Some(id) = row[cols.id].as_int() else {
            errors.push(format!("map row with id {:?} is not a number", row[cols.id]));
            continue;
        };
        if !seen.insert(id) {
            errors.push(format!("map {id} appears twice"));
            continue;
        }
        match read_map(row, &cols, id, grades) {
            Ok((line, candidates, warnings)) => {
                out.warnings.extend(warnings);
                match line {
                    Some(line) => {
                        out.groups.push_str(&line);
                        out.maps += 1;
                        out.candidates += candidates;
                    }
                    None => out.warnings.push(format!("map {id}: no candidate is left, so no group line")),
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

/// Reads one map row into its line (`None` when no candidate is left), the number of candidates and the warnings.
/// A bad number of the row is an error for the whole file.
fn read_map(
    row: &[Value],
    cols: &Columns,
    id: i64,
    grades: &BTreeMap<(i64, i64), u8>,
) -> Result<(Option<String>, usize, Vec<String>), String> {
    let number = |column: usize, name: &str| -> Result<i32, String> {
        row[column]
            .as_int()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| format!("map {id}: {name} is not a whole number"))
    };
    let groups = number(cols.groups, "numgroup")?;
    let min_size = number(cols.min_size, "minSize")?;
    let fix_size = number(cols.fix_size, "fixSize")?;
    let max_size = number(cols.max_size, "maxSize")?;
    let text = row[cols.monsters].to_text().unwrap_or_default();

    let mut warnings = Vec::new();
    let mut pairs = Vec::new();
    for pair in text.split('|').map(str::trim).filter(|p| !p.is_empty()) {
        let parts: Vec<&str> = pair.split(',').collect();
        let [monster, grade] = parts[..] else {
            warnings.push(format!("map {id}: candidate {pair} is not monster,grade, left out"));
            continue;
        };
        let (Ok(monster), Ok(grade)) = (monster.trim().parse::<i64>(), grade.trim().parse::<i64>()) else {
            warnings.push(format!("map {id}: candidate {pair} is not two numbers, left out"));
            continue;
        };
        match grades.get(&(monster, grade)) {
            Some(number) => pairs.push(format!("{monster},{number}")),
            None => warnings.push(format!("map {id}: candidate {pair} has no grade in monstros.txt, left out")),
        }
    }
    if pairs.is_empty() {
        return Ok((None, 0, warnings));
    }
    let count = pairs.len();
    let line = format!("{id}:{groups}:{min_size}:{fix_size}:{max_size}:{}\n", pairs.join("|"));
    Ok((Some(line), count, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    const CREATE: &str = "CREATE TABLE `maps` (`id`, `numgroup`, `minSize`, `fixSize`, `maxSize`, `monsters`);";

    fn store_of(rows: &str) -> Store {
        let mut store = Store::new(&[MAP_TABLE]);
        let sql = format!("{CREATE}{rows}");
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(statement) = reader.next_statement().expect("valid sql") {
            store.apply(statement).expect("applies");
        }
        store
    }

    /// Grade 2 of monster 9001 is written as grade 1 (grade 1 was left out); grade 1 of 9002 is written as 2.
    fn grades() -> BTreeMap<(i64, i64), u8> {
        [((9001, 2), 1), ((9002, 1), 2)].into_iter().collect()
    }

    fn convert_rows(rows: &str) -> Result<GroupFiles, Vec<String>> {
        convert(&store_of(rows), &grades())
    }

    #[test]
    fn a_map_line_keeps_the_dump_numbers_and_takes_the_grade_numbers() {
        let files = convert_rows("INSERT INTO `maps` VALUES (5001, 3, 1, -1, 3, '|9001,2|9002,1');").expect("converts");
        assert_eq!(files.groups, "5001:3:1:-1:3:9001,1|9002,2\n");
        assert_eq!((files.maps, files.candidates), (1, 2));
        assert!(files.warnings.is_empty());
    }

    #[test]
    fn a_candidate_without_a_written_grade_or_with_bad_text_is_left_out_with_a_warning() {
        let files =
            convert_rows("INSERT INTO `maps` VALUES (5002, 2, 2, 2, 4, '9001,2|9001,9|x,1|9002');").expect("converts");
        assert_eq!(files.groups, "5002:2:2:2:4:9001,1\n");
        assert_eq!(files.warnings.len(), 3, "{:?}", files.warnings);
    }

    #[test]
    fn a_map_with_no_candidate_left_has_no_line() {
        let files = convert_rows("INSERT INTO `maps` VALUES (5003, 3, 1, -1, 3, '');").expect("converts");
        assert_eq!(files.groups, "");
        assert_eq!(files.maps, 0);
        assert!(files.warnings.iter().any(|w| w.starts_with("map 5003: no candidate")), "{:?}", files.warnings);
    }

    #[test]
    fn the_lines_come_in_the_order_of_the_map_id() {
        let files =
            convert_rows("INSERT INTO `maps` VALUES (5010, 1, 1, -1, 2, '9002,1'), (5004, 1, 1, -1, 2, '9001,2');")
                .expect("converts");
        assert_eq!(files.groups, "5004:1:1:-1:2:9001,1\n5010:1:1:-1:2:9002,2\n");
    }

    #[test]
    fn a_number_that_is_not_a_whole_number_is_an_error() {
        let errors = convert_rows("INSERT INTO `maps` VALUES (5005, 'x', 1, -1, 3, '9001,2');").unwrap_err();
        assert!(errors[0].contains("numgroup is not a whole number"), "{errors:?}");
    }

    #[test]
    fn a_map_given_twice_is_an_error() {
        let errors = convert_rows(
            "INSERT INTO `maps` VALUES (5006, 1, 1, -1, 2, '9001,2'); INSERT INTO `maps` VALUES (5006, 1, 1, -1, 2, '9001,2');",
        )
        .unwrap_err();
        assert_eq!(errors, ["map 5006 appears twice"]);
    }

    #[test]
    fn a_table_missing_from_the_dump_is_an_error() {
        let errors = convert(&Store::new(&[MAP_TABLE]), &grades()).unwrap_err();
        assert_eq!(errors, ["table maps is missing from the dump"]);
    }
}
