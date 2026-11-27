//! The houses (spec 54 §1.2): `casas.txt`, one line per house of the dump:
//! `number:door map:door cell:inside map:inside cell:price`. A row that does not read is left out and reported.
use crate::sql::Value;
use crate::store::Store;

/// The house table of the dump: `id`, `map_id`, `cell_id`, `mapid`, `caseid`, and `saleBase` when the dump has it.
pub const HOUSE_TABLE: &str = "world_base_houses";

/// The text of the file, how many lines it has, and what was left out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HouseFiles {
    pub text: String,
    pub lines: usize,
    pub warnings: Vec<String>,
}

fn column(columns: &[String], name: &str) -> Option<usize> {
    columns.iter().position(|c| c.eq_ignore_ascii_case(name))
}

/// Writes the file. A missing table or column (other than the price) refuses everything.
pub fn convert(store: &Store) -> Result<HouseFiles, Vec<String>> {
    let table = store
        .table(HOUSE_TABLE)
        .ok_or_else(|| vec![format!("the dump has no table {HOUSE_TABLE}, so the house file cannot be written")])?;
    let mut at = Vec::new();
    for name in ["id", "map_id", "cell_id", "mapid", "caseid"] {
        at.push(column(&table.columns, name).ok_or_else(|| vec![format!("table {HOUSE_TABLE} has no column {name}")])?);
    }
    let price_at = column(&table.columns, "saleBase");
    let mut out = HouseFiles::default();
    if price_at.is_none() {
        out.warnings.push(format!("table {HOUSE_TABLE} has no column saleBase: every price is 0 (not for sale)"));
    }
    let mut seen = std::collections::HashSet::new();
    for row in &table.rows {
        let int = |i: usize| -> Option<i64> { value_int(&row[at[i]]) };
        let (Some(id), Some(door_map), Some(door_cell), Some(map), Some(cell)) =
            (int(0), int(1), int(2), int(3), int(4))
        else {
            out.warnings.push(format!("{HOUSE_TABLE} has a row with a number that does not read: left out"));
            continue;
        };
        let price = match price_at {
            Some(i) => value_int(&row[i]),
            None => Some(0),
        };
        let Some(price) = price.filter(|p| *p >= 0) else {
            out.warnings.push(format!("house {id}: the price does not read, left out"));
            continue;
        };
        if id <= 0 || door_map < 0 || map < 0 {
            out.warnings.push(format!("house {id}: a value is out of range, left out"));
            continue;
        }
        if !seen.insert(id) {
            out.warnings.push(format!("house {id}: given twice, the first one is kept"));
            continue;
        }
        out.text.push_str(&format!("{id}:{door_map}:{door_cell}:{map}:{cell}:{price}\n"));
        out.lines += 1;
    }
    Ok(out)
}

fn value_int(value: &Value) -> Option<i64> {
    value.as_int()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(&[HOUSE_TABLE]);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        store
    }

    const SQL: &str = "CREATE TABLE `world_base_houses` (`id` int, `map_id` int, `cell_id` int, `mapid` int, `caseid` int, `saleBase` int);
        INSERT INTO `world_base_houses` VALUES (1, 100, 50, 900, 300, 2000000);
        INSERT INTO `world_base_houses` VALUES (2, 101, 51, 901, 301, 0);
        INSERT INTO `world_base_houses` VALUES (1, 1, 1, 1, 1, 1);
        INSERT INTO `world_base_houses` VALUES (3, 102, 52, 902, 302, -5);";

    #[test]
    fn the_houses_are_written_one_per_line_and_the_bad_rows_are_left_out_and_reported() {
        let out = convert(&store_of(SQL)).expect("converts");
        assert_eq!(out.text, "1:100:50:900:300:2000000\n2:101:51:901:301:0\n");
        assert_eq!(out.lines, 2);
        assert_eq!(out.warnings.len(), 2, "{:?}", out.warnings);
        assert!(out.warnings.iter().any(|w| w.contains("house 1") && w.contains("twice")));
    }

    #[test]
    fn without_the_price_column_every_price_is_zero_and_a_missing_table_or_column_refuses() {
        let sql = "CREATE TABLE `world_base_houses` (`id` int, `map_id` int, `cell_id` int, `mapid` int, `caseid` int);
            INSERT INTO `world_base_houses` VALUES (1, 100, 50, 900, 300);";
        let out = convert(&store_of(sql)).expect("converts");
        assert_eq!(out.text, "1:100:50:900:300:0\n");
        assert!(out.warnings[0].contains("saleBase"));
        assert!(convert(&Store::new(&[HOUSE_TABLE])).is_err());
        let sql = "CREATE TABLE `world_base_houses` (`id` int); INSERT INTO `world_base_houses` VALUES (1);";
        assert!(convert(&store_of(sql)).unwrap_err()[0].contains("no column"));
    }
}
