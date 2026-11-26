//! `retro-importer`: reads one or more MySQL dumps, in order, and prints what they hold per table.

use importer::sql::{Columns, Reader, Statement};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::process::ExitCode;

#[derive(Default)]
struct Count {
    inserts: u64,
    rows: u64,
    updates: u64,
    creates: u64,
    drops: u64,
}

fn run(paths: &[String]) -> Result<(), String> {
    let mut columns: Columns = Columns::new();
    let mut counts: BTreeMap<String, Count> = BTreeMap::new();
    let mut skipped = 0u64;
    for path in paths {
        let file = File::open(path).map_err(|e| format!("{path}: {e}"))?;
        let mut reader = Reader::with_columns(BufReader::new(file), columns, |_| true);
        loop {
            let statement = reader.next_statement().map_err(|e| format!("{path}: {e}"))?;
            let Some(statement) = statement else { break };
            match statement {
                Statement::Insert { table, rows, .. } => {
                    let c = counts.entry(table).or_default();
                    c.inserts += 1;
                    c.rows += rows.len() as u64;
                }
                Statement::Update { table, .. } => counts.entry(table).or_default().updates += 1,
                Statement::Create { table, .. } => counts.entry(table).or_default().creates += 1,
                Statement::Drop { table } => counts.entry(table).or_default().drops += 1,
                Statement::Skipped { .. } => skipped += 1,
            }
        }
        columns = reader.into_columns();
    }
    println!("{:<32} {:>8} {:>10} {:>8} {:>8} {:>6}", "table", "inserts", "rows", "updates", "creates", "drops");
    for (table, c) in &counts {
        println!("{:<32} {:>8} {:>10} {:>8} {:>8} {:>6}", table, c.inserts, c.rows, c.updates, c.creates, c.drops);
    }
    println!("statements skipped: {skipped}");
    Ok(())
}

fn main() -> ExitCode {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: retro-importer DUMP.sql [DUMP2.sql ...]");
        return ExitCode::from(2);
    }
    match run(&paths) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
