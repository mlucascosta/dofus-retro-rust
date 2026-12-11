//! The pet models (spec 52 §1.2): `familiares.txt`, one line per model of the pet table of the dump,
//! `model:type:min,max:gains:ceiling:gain:ghost model:potion item`. A row that does not read is left out and reported.
use crate::sql::Value;
use crate::store::{Store, Table};

/// The pet table of the dump: `TemplateID`, `Type`, `Gap`, `StatsUp`, `Max`, `Gain`, `DeadTemplate` and `Epo`.
pub const PET_TABLE: &str = "pets";

/// The text of the file, how many lines it has, and what was left out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PetFiles {
    pub text: String,
    pub lines: usize,
    pub warnings: Vec<String>,
}

/// The column of a table by name, whatever its case.
fn column(table: &Table, name: &str) -> Result<usize, Vec<String>> {
    table
        .columns
        .iter()
        .position(|c| c.eq_ignore_ascii_case(name))
        .ok_or_else(|| vec![format!("table {PET_TABLE} has no column {name}")])
}

fn text(value: &Value) -> String {
    value.to_text().unwrap_or_default().trim().to_owned()
}

/// A list of numbers (with `#`), characteristics in hexadecimal and the soul pairs: the shape the server reads.
fn gains_read(kind: i64, text: &str) -> bool {
    if kind == 0 {
        return true;
    }
    text.split(';').all(|part| {
        let Some((effect, list)) = part.split_once('|') else { return false };
        u32::from_str_radix(effect, 16).is_ok()
            && list.split('#').all(|item| {
                if kind == 1 {
                    item.split_once(',').is_some_and(|(m, q)| m.parse::<u32>().is_ok() && q.parse::<u32>().is_ok())
                } else {
                    item.parse::<u32>().is_ok()
                }
            })
    })
}

/// Writes the file. A missing table or column refuses everything.
pub fn convert(store: &Store) -> Result<PetFiles, Vec<String>> {
    let table = store
        .table(PET_TABLE)
        .ok_or_else(|| vec![format!("the dump has no table {PET_TABLE}, so the pet file cannot be written")])?;
    let names = ["TemplateID", "Type", "Gap", "StatsUp", "Max", "Gain", "DeadTemplate", "Epo"];
    let mut at = Vec::new();
    for name in names {
        at.push(column(table, name)?);
    }
    let mut out = PetFiles::default();
    let mut seen = std::collections::HashSet::new();
    for row in &table.rows {
        let int = |i: usize| row[at[i]].as_int().and_then(|n| u32::try_from(n).ok());
        // a negative potion item (-1) is the dump's way to say there is none
        let potion = row[at[7]].as_int().map(|n| u32::try_from(n).unwrap_or(0));
        let (Some(model), Some(kind), Some(ceiling), Some(gain), Some(ghost), Some(potion)) =
            (int(0), int(1), int(4), int(5), int(6), potion)
        else {
            out.warnings.push(format!("{PET_TABLE} has a row with a number that does not read: left out"));
            continue;
        };
        let gap = text(&row[at[2]]);
        let gains = text(&row[at[3]]);
        if kind > 3 || !gains_read(i64::from(kind), &gains) || gap.contains(':') {
            out.warnings.push(format!("pet {model}: the type or the gains do not read, left out"));
            continue;
        }
        if !seen.insert(model) {
            out.warnings.push(format!("pet {model}: given twice, the first one is kept"));
            continue;
        }
        out.text.push_str(&format!("{model}:{kind}:{gap}:{gains}:{ceiling}:{gain}:{ghost}:{potion}\n"));
        out.lines += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(&[PET_TABLE]);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        store
    }

    const SQL: &str = "CREATE TABLE `pets` (`TemplateID` int, `Type` int, `Gap` text, `StatsUp` text, `Max` int, `Gain` int, `DeadTemplate` int, `Epo` int, `jet` text);
        INSERT INTO `pets` VALUES (7000, 3, '5,72', '7c|34#35;70|36', 80, 1, 7001, 7300, '7c#1#0#0#0d0+1');
        INSERT INTO `pets` VALUES (7003, 1, '0,0', '7c|31,5#32,2', 100, 1, 0, 0, '');
        INSERT INTO `pets` VALUES (7004, 0, '0,0', '', 0, 0, 0, 0, '');
        INSERT INTO `pets` VALUES (7007, 0, '0', '', 0, 0, 7536, -1, '');
        INSERT INTO `pets` VALUES (7005, 2, '1,2', '7c|x', 1, 1, 0, 0, '');
        INSERT INTO `pets` VALUES (7000, 2, '1,2', '7c|1', 1, 1, 0, 0, '');
        INSERT INTO `pets` VALUES (7006, 9, '1,2', '7c|1', 1, 1, 0, 0, '');";

    #[test]
    fn the_pets_are_written_one_per_line_and_the_bad_rows_are_left_out_and_reported() {
        let out = convert(&store_of(SQL)).expect("converts");
        assert_eq!(
            out.text,
            "7000:3:5,72:7c|34#35;70|36:80:1:7001:7300\n7003:1:0,0:7c|31,5#32,2:100:1:0:0\n7004:0:0,0::0:0:0:0\n7007:0:0::0:0:7536:0\n"
        );
        assert_eq!(out.lines, 4);
        assert_eq!(out.warnings.len(), 3, "{:?}", out.warnings);
        assert!(out.warnings.iter().any(|w| w.contains("7000") && w.contains("twice")));
    }

    #[test]
    fn a_missing_table_or_column_refuses_the_file() {
        assert!(convert(&Store::new(&[PET_TABLE])).is_err());
        let sql = "CREATE TABLE `pets` (`TemplateID` int); INSERT INTO `pets` VALUES (1);";
        assert!(convert(&store_of(sql)).unwrap_err()[0].contains("no column"));
    }
}
