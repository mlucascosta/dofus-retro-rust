//! The monster drops (spec 46 §1.1, P-S4): `drops.txt`, one line per monster and object,
//! `monster:object:action:condition:ceiling:chance1,...,chance5`. The monster 0 of the dump drops for every monster, so its
//! lines come after the own lines of each monster. A drop of an object without a model, or of a monster without a sheet, is
//! left out and counted.

use crate::sql::Value;
use crate::store::{Store, Table};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The drop table of the dump: the monster, the object, five chances (one for each grade), the prospection ceiling, the
/// action (`-1` always, `-2` once for a fight, others with a condition after `:`) and the level of the hunter.
pub const DROP_TABLE: &str = "drops";

/// The text of the file, its lines, and what was left out.
#[derive(Debug, Default, PartialEq)]
pub struct DropFiles {
    pub text: String,
    pub lines: usize,
    /// The drops of the table that were kept: the lines of the monster 0 count once, though they are written for every monster.
    pub kept: usize,
    /// Drops left out because the object has no model; the reference leaves them out too.
    pub no_model: usize,
    /// Drops left out because the monster has no sheet: it is not in the monster table, or it has no readable grade (the
    /// reference keeps an empty template for it, which no fight can use).
    pub no_sheet: usize,
    /// Rows put right after the table was rebuilt by a later dump file.
    pub corrected: usize,
    pub warnings: Vec<String>,
}

/// One drop, as the table holds it.
#[derive(Debug, Clone, PartialEq)]
struct Drop {
    action: i64,
    condition: String,
    ceiling: String,
    chances: [String; 5],
    /// The level of the hunter the row carries (the action 1 reads it).
    level: i64,
}

type Key = (i64, i64);

fn column(table: &Table, name: &str) -> Result<usize, String> {
    table.column(DROP_TABLE, name)
}

/// The number as the files show it: whole numbers without a point.
fn shown(value: &Value) -> Option<String> {
    match value {
        Value::Int(n) => Some(n.to_string()),
        Value::Real(r) => Some(r.to_string()),
        Value::Text(s) => s.trim().parse::<f64>().ok().map(|n| n.to_string()),
        Value::Null => None,
    }
}

/// The rows of a table in order, one entry for each monster and object: a later row replaces an earlier one and keeps its
/// place. The action text is the number, then `:` and the condition.
fn read(table: &Table, warnings: &mut Vec<String>) -> Result<Vec<(Key, Drop)>, String> {
    let monster = column(table, "monsterId")?;
    let object = column(table, "objectId")?;
    let chances = ["percentGrade1", "percentGrade2", "percentGrade3", "percentGrade4", "percentGrade5"]
        .iter()
        .map(|name| column(table, name))
        .collect::<Result<Vec<_>, _>>()?;
    let (ceiling, action, level) = (column(table, "ceil")?, column(table, "action")?, column(table, "level")?);
    let mut order: Vec<Key> = Vec::new();
    let mut rows: HashMap<Key, Drop> = HashMap::new();
    for row in &table.rows {
        let (Some(m), Some(o), Some(lv)) = (row[monster].as_int(), row[object].as_int(), row[level].as_int()) else {
            warnings.push(format!("{DROP_TABLE}: a row has no whole monster, object or level, left out"));
            continue;
        };
        let text = row[action].to_text().unwrap_or_default();
        let (number, condition) = text.split_once(':').unwrap_or((text.as_str(), ""));
        let Ok(number) = number.trim().parse::<i64>() else {
            warnings.push(format!("{DROP_TABLE}: monster {m} object {o} has the action {text:?}, left out"));
            continue;
        };
        let shown_chances: Option<Vec<String>> = chances.iter().map(|c| shown(&row[*c])).collect();
        let (Some(shown_chances), Some(ceiling)) = (shown_chances, shown(&row[ceiling])) else {
            warnings.push(format!("{DROP_TABLE}: monster {m} object {o} has a chance that does not read, left out"));
            continue;
        };
        let Ok(chances) = <[String; 5]>::try_from(shown_chances) else { continue };
        let drop = Drop { action: number, condition: condition.to_owned(), ceiling, chances, level: lv };
        if rows.insert((m, o), drop).is_none() {
            order.push((m, o));
        }
    }
    Ok(order.into_iter().map(|key| (key, rows.remove(&key).unwrap_or_else(|| unreachable!()))).collect())
}

/// Writes the file. `models` are the objects that have a model and `monsters` the monsters that have a sheet. The table of
/// the dump is read as the game loads it, except for one thing: a later dump file rebuilds the table and gives the action 1
/// (a hunter's drop) to rows of level 0, which are not hunter's drops. Such a row goes back to what the table had before
/// the rebuild, or becomes a plain drop when it is new.
pub fn convert(store: &Store, models: &HashSet<i64>, monsters: &HashSet<i64>) -> Result<DropFiles, Vec<String>> {
    let table = store.table(DROP_TABLE).ok_or_else(|| vec![format!("the dump has no table {DROP_TABLE}")])?;
    let mut out = DropFiles::default();
    let mut drops = read(table, &mut out.warnings).map_err(|e| vec![e])?;
    if let Some(before) = store.before_drop(DROP_TABLE) {
        let earlier: HashMap<Key, Drop> = read(before, &mut Vec::new()).map_err(|e| vec![e])?.into_iter().collect();
        for (key, drop) in drops.iter_mut().filter(|(_, d)| d.action == 1 && d.level == 0) {
            match earlier.get(key) {
                None => {
                    drop.action = -1;
                    drop.condition.clear();
                    out.corrected += 1;
                }
                Some(was) if was.action != 1 => {
                    drop.action = was.action;
                    drop.condition = was.condition.clone();
                    out.corrected += 1;
                }
                Some(_) => {}
            }
        }
    }
    let mut own: BTreeMap<i64, Vec<(i64, &Drop)>> = BTreeMap::new();
    let mut everyone: Vec<(i64, &Drop)> = Vec::new();
    for ((monster, object), drop) in &drops {
        if !models.contains(object) {
            out.no_model += 1;
        } else if *monster == 0 {
            everyone.push((*object, drop));
        } else if !monsters.contains(monster) {
            out.no_sheet += 1;
        } else {
            own.entry(*monster).or_default().push((*object, drop));
        }
    }
    out.kept = own.values().map(Vec::len).sum::<usize>() + everyone.len();
    let mut sheets: Vec<i64> = monsters.iter().copied().collect();
    sheets.sort_unstable();
    for monster in sheets {
        let own_lines = own.get(&monster).map(Vec::as_slice).unwrap_or(&[]);
        for (object, drop) in own_lines.iter().chain(everyone.iter()) {
            out.text.push_str(&format!(
                "{monster}:{object}:{}:{}:{}:{}\n",
                drop.action,
                drop.condition,
                drop.ceiling,
                drop.chances.join(",")
            ));
            out.lines += 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    const HEAD: &str = "CREATE TABLE `drops` (`monsterName` text, `monsterId` int, `objectName` text, `objectId` int, `percentGrade1` double, `percentGrade2` double, `percentGrade3` double, `percentGrade4` double, `percentGrade5` double, `ceil` int, `action` text, `level` int);\n";

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(&[DROP_TABLE]);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        store
    }

    fn set(items: &[i64]) -> HashSet<i64> {
        items.iter().copied().collect()
    }

    fn row(monster: i64, object: i64, action: &str, level: i64) -> String {
        format!("INSERT INTO `drops` VALUES ('', {monster}, '', {object}, 0.5, 10, 0.001, 0, 0, 100, '{action}', {level});\n")
    }

    #[test]
    fn each_drop_is_a_line_with_the_own_lines_of_the_monster_before_the_lines_for_everyone() {
        let sql = format!("{HEAD}{}{}{}", row(0, 50, "-1", -1), row(7, 60, "-2", -1), row(7, 61, "3:PL>=10", -1));
        let out = convert(&store_of(&sql), &set(&[50, 60, 61]), &set(&[7])).unwrap();
        assert_eq!(
            out.text,
            "7:60:-2::100:0.5,10,0.001,0,0\n7:61:3:PL>=10:100:0.5,10,0.001,0,0\n7:50:-1::100:0.5,10,0.001,0,0\n"
        );
        assert_eq!(out.lines, 3);
        assert_eq!(out.kept, 3);
    }

    #[test]
    fn an_object_without_a_model_and_a_monster_without_a_sheet_are_left_out_and_counted() {
        let sql = format!("{HEAD}{}{}{}", row(7, 60, "-1", -1), row(7, 99, "-1", -1), row(8, 60, "-1", -1));
        let out = convert(&store_of(&sql), &set(&[60]), &set(&[7])).unwrap();
        assert_eq!((out.lines, out.kept, out.no_model, out.no_sheet), (1, 1, 1, 1));
    }

    #[test]
    fn a_later_row_of_the_same_monster_and_object_replaces_the_earlier_one() {
        let sql = format!("{HEAD}{}{}", row(7, 60, "-1", -1), row(7, 60, "-2", -1));
        let out = convert(&store_of(&sql), &set(&[60]), &set(&[7])).unwrap();
        assert_eq!(out.text, "7:60:-2::100:0.5,10,0.001,0,0\n");
    }

    #[test]
    fn a_rebuilt_table_gives_a_row_of_level_zero_back_its_old_action_or_makes_it_plain() {
        let sql = format!(
            "{HEAD}{}{}DROP TABLE `drops`;\n{HEAD}{}{}{}",
            row(7, 60, "-2", -1),
            row(7, 62, "1", 3),
            row(7, 60, "1", 0),
            row(7, 61, "1", 0),
            row(7, 62, "1", 3)
        );
        let out = convert(&store_of(&sql), &set(&[60, 61, 62]), &set(&[7])).unwrap();
        let lines: Vec<&str> = out.text.lines().collect();
        assert!(lines[0].starts_with("7:60:-2:"), "back to the old action: {lines:?}");
        assert!(lines[1].starts_with("7:61:-1:"), "new in the rebuild: plain: {lines:?}");
        assert!(lines[2].starts_with("7:62:1:"), "a real hunter's drop stays: {lines:?}");
        assert_eq!(out.corrected, 2);
    }

    #[test]
    fn a_missing_table_or_column_refuses_the_file() {
        assert!(convert(&Store::new(&[DROP_TABLE]), &set(&[]), &set(&[])).is_err());
        let sql = "CREATE TABLE `drops` (`monsterId` int); INSERT INTO `drops` VALUES (1);";
        assert!(convert(&store_of(sql), &set(&[]), &set(&[])).unwrap_err()[0].contains("no column"));
    }
}
