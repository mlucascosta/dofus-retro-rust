//! The tables the importer reads, held in memory after the dump statements have been applied in order.
//!
//! Only the tables asked for are kept. Each `INSERT` appends rows, each `UPDATE` changes the rows its filter
//! matches, `CREATE TABLE` defines the columns and empties the table, and `DROP TABLE` removes it.

use crate::sql::{Columns, Reader, Statement, Value};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

/// One table: its column names, and its rows with one value per column, in the same order.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

impl Table {
    /// The position of a column, or an error that names the table and the column.
    pub fn column(&self, table: &str, name: &str) -> Result<usize, String> {
        self.columns.iter().position(|c| c == name).ok_or_else(|| format!("table {table} has no column {name}"))
    }
}

/// The wanted tables, in memory.
#[derive(Debug, Default)]
pub struct Store {
    wanted: Vec<String>,
    tables: HashMap<String, Table>,
    /// The table as it was when its last `DROP TABLE` came: a later dump file that rebuilds a table can be read against
    /// what was there before (empty when the table did not exist).
    previous: HashMap<String, Table>,
}

impl Store {
    /// An empty store that keeps the tables named in `wanted`.
    pub fn new(wanted: &[&str]) -> Store {
        Store {
            wanted: wanted.iter().map(|s| s.to_string()).collect(),
            tables: HashMap::new(),
            previous: HashMap::new(),
        }
    }

    /// The table as it stood before the last `DROP TABLE` of it, if the table is kept and was dropped.
    pub fn before_drop(&self, name: &str) -> Option<&Table> {
        self.previous.get(name)
    }

    /// The table, if it was kept and the dump defined it.
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.get(name)
    }

    fn keeps(&self, table: &str) -> bool {
        self.wanted.iter().any(|w| w == table)
    }

    /// Applies one statement. Statements of tables that are not wanted are ignored.
    pub fn apply(&mut self, statement: Statement) -> Result<(), String> {
        match statement {
            Statement::Insert { table, columns, rows } if self.keeps(&table) => {
                let entry = self
                    .tables
                    .entry(table.clone())
                    .or_insert_with(|| Table { columns: columns.clone(), rows: Vec::new() });
                // Each row is put in the order of the table's columns; a column the insert leaves out is NULL.
                let positions: Vec<Option<usize>> =
                    entry.columns.iter().map(|name| columns.iter().position(|c| c == name)).collect();
                if let Some(unknown) = columns.iter().find(|c| !entry.columns.contains(*c)) {
                    return Err(format!("insert into {table} names column {unknown}, which the table does not have"));
                }
                for row in rows {
                    let aligned = positions.iter().map(|p| p.map_or(Value::Null, |i| row[i].clone())).collect();
                    entry.rows.push(aligned);
                }
            }
            Statement::Update { table, set, filter } if self.keeps(&table) => {
                let Some(entry) = self.tables.get_mut(&table) else {
                    return Ok(());
                };
                let set: Vec<(usize, Value)> = set
                    .into_iter()
                    .map(|(name, value)| entry.column(&table, &name).map(|i| (i, value)))
                    .collect::<Result<_, _>>()?;
                let filter: Vec<(usize, Value)> = filter
                    .into_iter()
                    .map(|(name, value)| entry.column(&table, &name).map(|i| (i, value)))
                    .collect::<Result<_, _>>()?;
                for row in entry.rows.iter_mut() {
                    if filter.iter().all(|(i, v)| same(&row[*i], v)) {
                        for (i, value) in &set {
                            row[*i] = value.clone();
                        }
                    }
                }
            }
            Statement::Create { table, columns } if self.keeps(&table) => {
                self.tables.insert(table, Table { columns, rows: Vec::new() });
            }
            Statement::Drop { table } if self.keeps(&table) => {
                let old = self.tables.remove(&table).unwrap_or_default();
                self.previous.insert(table, old);
            }
            _ => {}
        }
        Ok(())
    }
}

/// Equality of a column and a filter value. NULL matches nothing; a number matches the same number written as text.
fn same(column: &Value, filter: &Value) -> bool {
    match (column, filter) {
        (Value::Null, _) | (_, Value::Null) => false,
        (Value::Int(a), Value::Int(b)) => a == b,
        (Value::Real(a), Value::Real(b)) => a == b,
        (a, b) => a.to_text() == b.to_text(),
    }
}

/// Reads the dump files in order and keeps the wanted tables. The table definitions carry over from one file to the
/// next, so a later file can insert into a table an earlier one created.
pub fn load(paths: &[impl AsRef<Path>], wanted: &[&str]) -> Result<Store, String> {
    let mut store = Store::new(wanted);
    let names: Vec<String> = wanted.iter().map(|s| s.to_string()).collect();
    let mut columns = Columns::new();
    for path in paths {
        let path = path.as_ref();
        let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let names = names.clone();
        let mut reader = Reader::with_columns(BufReader::new(file), columns, move |t| names.iter().any(|n| n == t));
        while let Some(statement) = reader.next_statement().map_err(|e| format!("{}: {e}", path.display()))? {
            store.apply(statement).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        columns = reader.into_columns();
    }
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_sql(store: &mut Store, sql: &str) -> Result<(), String> {
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().map_err(|e| e.to_string())? {
            store.apply(s)?;
        }
        Ok(())
    }

    #[test]
    fn inserts_append_and_keep_the_order_of_the_table_columns() {
        let mut store = Store::new(&["t"]);
        apply_sql(
            &mut store,
            "CREATE TABLE `t` (`a` int, `b` text, `c` int);\nINSERT INTO `t` (`c`, `a`) VALUES (3, 1);\nINSERT INTO `t` VALUES (4, 'x', 5);",
        )
        .unwrap();
        let t = store.table("t").unwrap();
        assert_eq!(t.columns, vec!["a", "b", "c"]);
        assert_eq!(
            t.rows,
            vec![
                vec![Value::Int(1), Value::Null, Value::Int(3)],
                vec![Value::Int(4), Value::Text("x".into()), Value::Int(5)],
            ]
        );
    }

    #[test]
    fn update_changes_only_the_rows_its_filter_matches() {
        let mut store = Store::new(&["m"]);
        apply_sql(
            &mut store,
            "CREATE TABLE `m` (`id` int, `name` text);\nINSERT INTO `m` VALUES (1, 'a'),(2, 'b');\nUPDATE `m` SET `name`='z' WHERE (`id`='2');",
        )
        .unwrap();
        let t = store.table("m").unwrap();
        assert_eq!(t.rows[0][1], Value::Text("a".into()));
        assert_eq!(t.rows[1][1], Value::Text("z".into()));
    }

    #[test]
    fn update_with_unknown_column_is_an_error() {
        let mut store = Store::new(&["m"]);
        let err =
            apply_sql(&mut store, "CREATE TABLE `m` (`id` int);\nUPDATE `m` SET `nope`=1 WHERE (`id`=1);").unwrap_err();
        assert!(err.contains("table m has no column nope"), "{err}");
    }

    #[test]
    fn create_empties_and_drop_removes_a_table() {
        let mut store = Store::new(&["t"]);
        apply_sql(&mut store, "CREATE TABLE `t` (`a` int);\nINSERT INTO `t` VALUES (1);").unwrap();
        assert_eq!(store.table("t").unwrap().rows.len(), 1);
        apply_sql(&mut store, "CREATE TABLE `t` (`a` int);").unwrap();
        assert_eq!(store.table("t").unwrap().rows.len(), 0);
        apply_sql(&mut store, "DROP TABLE IF EXISTS `t`;").unwrap();
        assert!(store.table("t").is_none());
    }

    #[test]
    fn tables_that_are_not_wanted_are_not_kept() {
        let mut store = Store::new(&["keep"]);
        apply_sql(
            &mut store,
            "CREATE TABLE `other` (`a` int);\nINSERT INTO `other` VALUES (1);\nUPDATE `other` SET `a`=2 WHERE (`a`=1);",
        )
        .unwrap();
        assert!(store.table("other").is_none());
    }

    #[test]
    fn a_number_matches_the_same_number_written_as_text() {
        assert!(same(&Value::Int(1170), &Value::Text("1170".into())));
        assert!(!same(&Value::Null, &Value::Null));
        assert!(!same(&Value::Int(1), &Value::Text("01x".into())));
    }

    #[test]
    fn load_carries_definitions_from_one_file_to_the_next() {
        let dir = std::env::temp_dir().join(format!("importer-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("first.sql");
        let second = dir.join("second.sql");
        std::fs::write(&first, "CREATE TABLE `t` (`a` int, `b` int);\nINSERT INTO `t` VALUES (1, 2);").unwrap();
        std::fs::write(&second, "INSERT INTO `t` VALUES (3, 4);\nUPDATE `t` SET `b`=9 WHERE (`a`=3);").unwrap();
        let store = load(&[&first, &second], &["t"]).unwrap();
        let t = store.table("t").unwrap();
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.rows[1], vec![Value::Int(3), Value::Int(9)]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
