//! The chests of the houses (spec 54 §2.2): `baus.txt`, one line per chest of the dump: `number:house:map:cell`. A row
//! that does not read is left out and reported.
use crate::store::Store;

/// The chest table of the dump: `id`, `id_house`, `mapid`, `cellid`.
pub const CHEST_TABLE: &str = "world_base_trunks";

/// The text of the file, how many lines it has, and what was left out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ChestFiles {
    pub text: String,
    pub lines: usize,
    pub warnings: Vec<String>,
}

/// Writes the file. A missing table or column refuses everything.
pub fn convert(store: &Store) -> Result<ChestFiles, Vec<String>> {
    let table = store
        .table(CHEST_TABLE)
        .ok_or_else(|| vec![format!("the dump has no table {CHEST_TABLE}, so the chest file cannot be written")])?;
    let mut at = Vec::new();
    for name in ["id", "id_house", "mapid", "cellid"] {
        let found = table.columns.iter().position(|c| c.eq_ignore_ascii_case(name));
        at.push(found.ok_or_else(|| vec![format!("table {CHEST_TABLE} has no column {name}")])?);
    }
    let mut out = ChestFiles::default();
    let mut seen = std::collections::HashSet::new();
    for row in &table.rows {
        let int = |i: usize| row[at[i]].as_int();
        let (Some(id), Some(house), Some(map), Some(cell)) = (int(0), int(1), int(2), int(3)) else {
            out.warnings.push(format!("{CHEST_TABLE} has a row with a number that does not read: left out"));
            continue;
        };
        // The reference accepts any number: the dump holds negative ones, for the chests that belong to no house.
        if id == 0 || house < 0 || map < 0 {
            out.warnings.push(format!("chest {id}: a value is out of range, left out"));
            continue;
        }
        if !seen.insert(id) {
            out.warnings.push(format!("chest {id}: given twice, the first one is kept"));
            continue;
        }
        out.text.push_str(&format!("{id}:{house}:{map}:{cell}\n"));
        out.lines += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(&[CHEST_TABLE]);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        store
    }

    const SQL: &str = "CREATE TABLE `world_base_trunks` (`id` int, `id_house` int, `mapid` int, `cellid` int);
        INSERT INTO `world_base_trunks` VALUES (1, 7, 900, 300);
        INSERT INTO `world_base_trunks` VALUES (2, 7, 900, 310);
        INSERT INTO `world_base_trunks` VALUES (1, 1, 1, 1);
        INSERT INTO `world_base_trunks` VALUES (0, 7, 900, 320);";

    #[test]
    fn the_chests_are_written_one_per_line_and_the_bad_rows_are_left_out_and_reported() {
        let out = convert(&store_of(SQL)).expect("converts");
        assert_eq!(out.text, "1:7:900:300\n2:7:900:310\n");
        assert_eq!(out.lines, 2);
        assert_eq!(out.warnings.len(), 2, "{:?}", out.warnings);
        assert!(out.warnings.iter().any(|w| w.contains("chest 1") && w.contains("twice")));
    }

    #[test]
    fn a_negative_number_is_kept_as_the_reference_keeps_it() {
        let sql = "CREATE TABLE `world_base_trunks` (`id` int, `id_house` int, `mapid` int, `cellid` int);
            INSERT INTO `world_base_trunks` VALUES (-12, 0, 7923, 212);
            INSERT INTO `world_base_trunks` VALUES (3, 7, 900, 310);";
        let out = convert(&store_of(sql)).expect("converts");
        assert_eq!(out.text, "-12:0:7923:212\n3:7:900:310\n");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    }

    #[test]
    fn a_missing_table_or_column_refuses_the_file() {
        assert!(convert(&Store::new(&[CHEST_TABLE])).is_err());
        let sql = "CREATE TABLE `world_base_trunks` (`id` int); INSERT INTO `world_base_trunks` VALUES (1);";
        assert!(convert(&store_of(sql)).unwrap_err()[0].contains("no column"));
    }
}
