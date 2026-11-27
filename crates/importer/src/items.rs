//! Item rules and item sets (spec 48, section 5): turns the item table and the set table of the dump into
//! `itens-regras.txt` (set number, two hands and conditions of each model that has any) and `conjuntos.txt` (the models
//! and the bonus of each set). A piece of the dump that does not read is left out and reported.
use crate::sql::Value;
use crate::store::{Store, Table};

/// The item table of the dump: `id`, `panoplie` (set number, -1 for none), `conditions` and `armesInfos`.
pub const ITEM_TABLE: &str = "item_template";
/// The set table of the dump: `ID`, `items` (models separated by `,`) and `bonus` (groups separated by `;`).
pub const SET_TABLE: &str = "itemsets";

/// The rune table of the dump (spec 48 §8): `id` (the model of the rune), `weight` and `bonus`.
pub const RUNE_TABLE: &str = "runes";

/// The text of the files, how many lines each has, and what was left out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ItemFiles {
    pub rules: String,
    pub rule_lines: usize,
    pub sets: String,
    pub set_lines: usize,
    pub runes: String,
    pub rune_lines: usize,
    pub warnings: Vec<String>,
}

/// Writes both files. A missing table or column refuses everything.
pub fn convert(store: &Store) -> Result<ItemFiles, Vec<String>> {
    let items = table(store, ITEM_TABLE)?;
    let sets = table(store, SET_TABLE)?;
    let col = |t: &Table, name: &str, c: &str| t.column(name, c).map_err(|e| vec![e]);
    let (id, set, conditions, weapon) = (
        col(items, ITEM_TABLE, "id")?,
        col(items, ITEM_TABLE, "panoplie")?,
        col(items, ITEM_TABLE, "conditions")?,
        col(items, ITEM_TABLE, "armesInfos")?,
    );
    let (set_id, set_items, set_bonus) =
        (col(sets, SET_TABLE, "ID")?, col(sets, SET_TABLE, "items")?, col(sets, SET_TABLE, "bonus")?);

    let mut out = ItemFiles::default();
    for row in &items.rows {
        let Some(model) = row[id].as_int().and_then(|n| u32::try_from(n).ok()) else {
            out.warnings.push(format!("{ITEM_TABLE} has an id that is not a number: left out"));
            continue;
        };
        let set_number = row[set].as_int().filter(|n| *n > 0).unwrap_or(0);
        // The condition is one line: the line breaks some texts end with are not part of it.
        let cond: String = text(&row[conditions]).chars().filter(|c| !matches!(c, '\r' | '\n')).collect();
        let cond = cond.trim();
        let two_handed = text(&row[weapon]).split(';').nth(6) == Some("1");
        if set_number > 0 || two_handed || !cond.is_empty() {
            out.rules.push_str(&format!("{model}:{set_number}:{}:{cond}\n", u8::from(two_handed)));
            out.rule_lines += 1;
        }
    }
    for row in &sets.rows {
        let Some(number) = row[set_id].as_int().and_then(|n| u32::try_from(n).ok()) else {
            out.warnings.push(format!("{SET_TABLE} has an id that is not a number: left out"));
            continue;
        };
        let models: Vec<String> = text(&row[set_items])
            .split(',')
            .filter(|m| !m.trim().is_empty())
            .filter_map(|m| match m.trim().parse::<u32>() {
                Ok(n) => Some(n.to_string()),
                Err(_) => {
                    out.warnings.push(format!("set {number}: model {m} is not a number: left out"));
                    None
                }
            })
            .collect();
        let mut groups = Vec::new();
        for group in text(&row[set_bonus]).split(';') {
            let mut entries = Vec::new();
            for entry in group.split(',').filter(|e| !e.is_empty()) {
                match entry
                    .split_once(':')
                    .and_then(|(a, b)| Some((a.trim().parse::<u32>().ok()?, b.trim().parse::<i64>().ok()?)))
                {
                    Some((effect, value)) => entries.push(format!("{effect}:{value}")),
                    None => out.warnings.push(format!("set {number}: bonus {entry} does not read: left out")),
                }
            }
            groups.push(entries.join(","));
        }
        out.sets.push_str(&format!("{number}:{}:{}\n", models.join(","), groups.join(";")));
        out.set_lines += 1;
    }
    match store.table(RUNE_TABLE) {
        None => out.warnings.push(format!("the dump has no table {RUNE_TABLE}: no runas.txt")),
        Some(runes) => {
            let col = |c: &str| runes.column(RUNE_TABLE, c).map_err(|e| vec![e]);
            let (id, weight, bonus) = (col("id")?, col("weight")?, col("bonus")?);
            for row in &runes.rows {
                let model = row[id].as_int().and_then(|n| u32::try_from(n).ok());
                let weight = text(&row[weight]).trim().parse::<f32>().ok();
                let bonus = row[bonus].as_int();
                match (model, weight, bonus) {
                    (Some(model), Some(weight), Some(bonus)) => {
                        out.runes.push_str(&format!("{model}:{weight}:{bonus}\n"));
                        out.rune_lines += 1;
                    }
                    _ => out.warnings.push(format!("{RUNE_TABLE} has a row that does not read: left out")),
                }
            }
        }
    }
    Ok(out)
}

fn table<'a>(store: &'a Store, name: &str) -> Result<&'a Table, Vec<String>> {
    store.table(name).ok_or_else(|| vec![format!("the dump has no table {name}, so the item files cannot be written")])
}

fn text(value: &Value) -> String {
    value.to_text().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(&[ITEM_TABLE, SET_TABLE]);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        store
    }

    const SQL: &str =
        "CREATE TABLE `item_template` (`id` int, `type` int, `panoplie` int, `conditions` text, `armesInfos` text);
        INSERT INTO `item_template` VALUES (9001, 1, -1, '', '');
        INSERT INTO `item_template` VALUES (9002, 1, 7, 'PL>5\\r\\n', '');
        INSERT INTO `item_template` VALUES (9003, 6, -1, '', '4;1;1;50;2;0;1');
        INSERT INTO `item_template` VALUES (9004, 6, -1, '', '4;1;1;50;2;0;0');
        CREATE TABLE `itemsets` (`ID` int, `name` text, `items` text, `bonus` text);
        INSERT INTO `itemsets` VALUES (7, 'x', '9002, 9005', '118:5,126:5;118:10,x:3;;');";

    #[test]
    fn rules_are_written_only_for_models_with_a_set_two_hands_or_condition() {
        let out = convert(&store_of(SQL)).expect("converts");
        assert_eq!(out.rules, "9002:7:0:PL>5\n9003:0:1:\n");
        assert_eq!(out.rule_lines, 2);
    }

    #[test]
    fn sets_keep_the_groups_by_place_and_skip_the_entries_that_do_not_read() {
        let out = convert(&store_of(SQL)).expect("converts");
        assert_eq!(out.sets, "7:9002,9005:118:5,126:5;118:10;;\n");
        assert!(out.warnings.iter().any(|w| w.contains("x:3")));
    }

    #[test]
    fn runes_are_written_with_their_weight_and_bonus_and_a_missing_table_only_warns() {
        let sql = format!(
            "{SQL} CREATE TABLE `runes` (`id` int, `weight` float, `bonus` tinyint);
            INSERT INTO `runes` VALUES (1519, 1, 1);
            INSERT INTO `runes` VALUES (1545, 2.5, 3);"
        );
        let mut store = Store::new(&[ITEM_TABLE, SET_TABLE, RUNE_TABLE]);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        let out = convert(&store).expect("converts");
        assert_eq!(out.runes, "1519:1:1\n1545:2.5:3\n");
        assert_eq!(out.rune_lines, 2);
        let without = convert(&store_of(SQL)).expect("converts");
        assert!(without.runes.is_empty());
        assert!(without.warnings.iter().any(|w| w.contains("no table runes")));
    }

    #[test]
    fn a_missing_table_refuses_the_files() {
        assert!(convert(&Store::new(&[ITEM_TABLE, SET_TABLE])).is_err());
    }
}
