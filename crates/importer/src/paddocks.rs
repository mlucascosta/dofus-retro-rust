//! The mount paddocks (spec 52 §3): `cercados.txt`, one line per paddock of the dump:
//! `map:cell:size:base price:mount cell:door:object cells:most objects`. A row that does not read is left out and
//! reported.
use crate::sql::Value;
use crate::store::Store;

/// The paddock table of the dump: `mapid`, `cellid`, `size`, `priceBase`, `cellMount`, `cellporte`, `cellEnclos`, `sizeObj`.
pub const PADDOCK_TABLE: &str = "world_base_mountparks";

/// The text of the file, how many lines it has, and what was left out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PaddockFiles {
    pub text: String,
    pub lines: usize,
    pub warnings: Vec<String>,
}

fn text(value: &Value) -> String {
    value.to_text().unwrap_or_default().trim().to_owned()
}

/// Writes the file. A missing table or column refuses everything.
pub fn convert(store: &Store) -> Result<PaddockFiles, Vec<String>> {
    let table = store
        .table(PADDOCK_TABLE)
        .ok_or_else(|| vec![format!("the dump has no table {PADDOCK_TABLE}, so the paddock file cannot be written")])?;
    let names = ["mapid", "cellid", "size", "priceBase", "cellMount", "cellporte", "cellEnclos", "sizeObj"];
    let mut at = Vec::new();
    for name in names {
        let found = table.columns.iter().position(|c| c.eq_ignore_ascii_case(name));
        at.push(found.ok_or_else(|| vec![format!("table {PADDOCK_TABLE} has no column {name}")])?);
    }
    let mut out = PaddockFiles::default();
    let mut seen = std::collections::HashSet::new();
    for row in &table.rows {
        let int = |i: usize| row[at[i]].as_int();
        let (Some(map), Some(cell), Some(size), Some(price), Some(spawn), Some(door), Some(most)) =
            (int(0), int(1), int(2), int(3), int(4), int(5), int(7))
        else {
            out.warnings.push(format!("{PADDOCK_TABLE} has a row with a number that does not read: left out"));
            continue;
        };
        let cells = text(&row[at[6]]);
        let readable = cells.is_empty() || cells.split(';').all(|c| c.trim().parse::<i64>().is_ok());
        if !readable || size < 0 || price < 0 || most < 0 {
            out.warnings.push(format!("paddock {map}: a value does not read, left out"));
            continue;
        }
        if !seen.insert(map) {
            out.warnings.push(format!("paddock {map}: given twice, the first one is kept"));
            continue;
        }
        let cells: Vec<&str> = cells.split(';').map(str::trim).filter(|c| !c.is_empty()).collect();
        out.text.push_str(&format!("{map}:{cell}:{size}:{price}:{spawn}:{door}:{}:{most}\n", cells.join(";")));
        out.lines += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(&[PADDOCK_TABLE]);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        store
    }

    const SQL: &str = "CREATE TABLE `world_base_mountparks` (`mapid` int, `cellid` int, `size` int, `priceBase` int, `cellMount` int, `cellporte` int, `cellEnclos` text, `sizeObj` int);
        INSERT INTO `world_base_mountparks` VALUES (100, 50, 20, 800000, 60, 70, '10;20;0;30', 5);
        INSERT INTO `world_base_mountparks` VALUES (101, 51, 10, 0, 61, 71, '', 0);
        INSERT INTO `world_base_mountparks` VALUES (102, 51, 10, 0, 61, 71, '1;x', 0);
        INSERT INTO `world_base_mountparks` VALUES (100, 1, 1, 1, 1, 1, '', 1);";

    #[test]
    fn the_paddocks_are_written_one_per_line_and_the_bad_rows_are_left_out_and_reported() {
        let out = convert(&store_of(SQL)).expect("converts");
        assert_eq!(out.text, "100:50:20:800000:60:70:10;20;0;30:5\n101:51:10:0:61:71::0\n");
        assert_eq!(out.lines, 2);
        assert_eq!(out.warnings.len(), 2, "{:?}", out.warnings);
        assert!(out.warnings.iter().any(|w| w.contains("100") && w.contains("twice")));
    }

    #[test]
    fn a_missing_table_or_column_refuses_the_file() {
        assert!(convert(&Store::new(&[PADDOCK_TABLE])).is_err());
        let sql = "CREATE TABLE `world_base_mountparks` (`mapid` int); INSERT INTO `world_base_mountparks` VALUES (1);";
        assert!(convert(&store_of(sql)).unwrap_err()[0].contains("no column"));
    }
}
