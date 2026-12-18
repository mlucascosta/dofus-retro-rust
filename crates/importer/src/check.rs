//! The count check: for each table the importer reads from the dump, how many rows were read and how many were
//! written, so a table that silently drops rows shows up (spec 46 P-I4).

use crate::store::Store;
use crate::{catalogs, chests, drops, houses, items, monsters, paddocks, pets, spells, zaaps};
use std::collections::HashSet;

/// Rows read from one dump table against the units written for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    pub table: String,
    pub read: usize,
    pub written: usize,
    /// Rows the reference itself leaves out, so they are not a loss.
    pub expected: usize,
    /// Why the reference leaves them out; empty when `expected` is 0.
    pub reason: String,
}

impl Count {
    /// The rows read that did not come out and that the reference keeps.
    pub fn dropped(&self) -> usize {
        self.read.saturating_sub(self.written + self.expected)
    }
}

/// The counts that drop rows.
pub fn dropping(counts: &[Count]) -> Vec<&Count> {
    counts.iter().filter(|c| c.dropped() > 0).collect()
}

/// One line per table, then the verdict.
pub fn report(counts: &[Count]) -> String {
    let mut text = String::new();
    for c in counts {
        let mark = if c.dropped() > 0 { "DROPS" } else { "ok" };
        text.push_str(&format!("check: {} read {} written {} {mark} {}", c.table, c.read, c.written, c.dropped()));
        if c.expected > 0 {
            text.push_str(&format!(" expected skips {} ({})", c.expected, c.reason));
        }
        text.push('\n');
    }
    let bad = dropping(counts);
    if bad.is_empty() {
        text.push_str("check: no table drops rows\n");
    } else {
        let names: Vec<&str> = bad.iter().map(|c| c.table.as_str()).collect();
        text.push_str(&format!("check: {} table(s) drop rows: {}\n", bad.len(), names.join(", ")));
    }
    text
}

fn rows_of(store: &Store, name: &str) -> usize {
    store.table(name).map_or(0, |t| t.rows.len())
}

fn push(counts: &mut Vec<Count>, table: &str, read: usize, written: usize) {
    counts.push(Count { table: table.to_string(), read, written, expected: 0, reason: String::new() });
}

/// As `push`, with the rows the reference itself leaves out and the reason.
fn push_expected(counts: &mut Vec<Count>, table: &str, read: usize, written: usize, expected: usize, reason: &str) {
    counts.push(Count { table: table.to_string(), read, written, expected, reason: reason.to_string() });
}

/// The grade items a monster row offers: the non-empty items of `grades`, up to the highest grade the server reads.
fn grade_items(store: &Store) -> usize {
    let Some(table) = store.table(monsters::MONSTER_TABLE) else {
        return 0;
    };
    let Ok(at) = table.column(monsters::MONSTER_TABLE, "grades") else {
        return 0;
    };
    table
        .rows
        .iter()
        .map(|row| row[at].to_text().unwrap_or_default().split('|').filter(|g| !g.is_empty()).count().min(12))
        .sum()
}

/// The counts of every table of the store that has a one-to-one file. A table that is refused is counted as written
/// zero. Item rules are not counted: the file keeps only the items that have a rule.
pub fn counts(store: &Store) -> Vec<Count> {
    let mut counts = Vec::new();
    let spell_files = spells::convert(store).ok();
    if let Some(files) = &spell_files {
        push(&mut counts, spells::SPELL_TABLE, rows_of(store, spells::SPELL_TABLE), files.spells);
        push_expected(
            &mut counts,
            "sorts levels",
            files.levels + files.skipped.len(),
            files.levels,
            files.skipped.len(),
            "the level text does not read in the reference either: its level stays empty",
        );
    }
    if let Some(files) = &spell_files {
        let known: HashSet<(i64, i64)> = files
            .feiticos
            .lines()
            .filter_map(|line| {
                let mut fields = line.split(':');
                Some((fields.next()?.parse().ok()?, fields.next()?.parse().ok()?))
            })
            .collect();
        let converted = monsters::convert(store, &known).ok();
        if let (Some(files), Some(items)) = (&converted, store.table(items::ITEM_TABLE)) {
            let at = items.column(items::ITEM_TABLE, "id").ok();
            let models: HashSet<i64> =
                at.map_or_else(HashSet::new, |at| items.rows.iter().filter_map(|r| r[at].as_int()).collect());
            let sheets: HashSet<i64> = files.grade_numbers.keys().map(|(monster, _)| *monster).collect();
            let (written, expected) =
                drops::convert(store, &models, &sheets).map_or((0, 0), |f| (f.kept, f.no_model + f.no_sheet));
            push_expected(
                &mut counts,
                drops::DROP_TABLE,
                rows_of(store, drops::DROP_TABLE),
                written,
                expected,
                "the object has no model (the reference skips it) or the monster has no grade to fight with",
            );
        }
        push_expected(
            &mut counts,
            monsters::MONSTER_TABLE,
            rows_of(store, monsters::MONSTER_TABLE),
            converted.as_ref().map_or(0, |f| f.monsters),
            converted.as_ref().map_or(0, |f| f.no_grades),
            "no grade item reads: the reference builds an empty template that no fight can use",
        );
        push_expected(
            &mut counts,
            "monsters grades",
            grade_items(store),
            converted.as_ref().map_or(0, |f| f.grades),
            converted.as_ref().map_or(0, |f| f.unreadable_grades),
            "the reference cannot read the grade item either, so it leaves the grade out",
        );
    }
    if let Ok(files) = items::convert(store) {
        push(&mut counts, items::SET_TABLE, rows_of(store, items::SET_TABLE), files.set_lines);
        push(&mut counts, items::RUNE_TABLE, rows_of(store, items::RUNE_TABLE), files.rune_lines);
    }
    push(&mut counts, pets::PET_TABLE, rows_of(store, pets::PET_TABLE), pets::convert(store).map_or(0, |f| f.lines));
    push(
        &mut counts,
        houses::HOUSE_TABLE,
        rows_of(store, houses::HOUSE_TABLE),
        houses::convert(store).map_or(0, |f| f.lines),
    );
    push(
        &mut counts,
        chests::CHEST_TABLE,
        rows_of(store, chests::CHEST_TABLE),
        chests::convert(store).map_or(0, |f| f.lines),
    );
    push(
        &mut counts,
        paddocks::PADDOCK_TABLE,
        rows_of(store, paddocks::PADDOCK_TABLE),
        paddocks::convert(store).map_or(0, |f| f.lines),
    );
    push(
        &mut counts,
        zaaps::ZAAPI_TABLE,
        rows_of(store, zaaps::ZAAPI_TABLE),
        zaaps::convert_zaapi(store).map_or(0, |f| f.1),
    );
    let made = [
        (catalogs::BANDITS, catalogs::bandits(store)),
        (catalogs::CHALLENGES, catalogs::challenges(store)),
        (catalogs::END_FIGHTS, catalogs::end_fights(store)),
        (catalogs::EXTRAS, catalogs::extras(store)),
        (catalogs::MORPHS, catalogs::morphs(store)),
        (catalogs::HEROIC, catalogs::heroic(store)),
        (catalogs::HEROIC_FIXED, catalogs::heroic_fixed(store)),
        (catalogs::OBJECT_ACTIONS, catalogs::object_actions(store)),
        (catalogs::SCHEMAS, catalogs::schemas(store)),
        (catalogs::TUTORIALS, catalogs::tutorials(store)),
        (catalogs::MARKETS, catalogs::markets(store)),
        (catalogs::MARKET_ITEMS, catalogs::market_items(store)),
        (catalogs::MAPS, catalogs::map_positions(store)),
        (catalogs::SUB_AREAS, catalogs::subareas(store)),
    ];
    for (name, result) in made {
        push(&mut counts, name, rows_of(store, name), result.map_or(0, |f| f.lines));
    }
    counts
}

/// Every dump table `counts` reads.
pub fn tables() -> Vec<&'static str> {
    let mut names = vec![
        spells::SPELL_TABLE,
        monsters::MONSTER_TABLE,
        items::ITEM_TABLE,
        drops::DROP_TABLE,
        items::SET_TABLE,
        items::RUNE_TABLE,
        pets::PET_TABLE,
        houses::HOUSE_TABLE,
        chests::CHEST_TABLE,
        paddocks::PADDOCK_TABLE,
        zaaps::SUB_AREA_TABLE,
        zaaps::AREA_TABLE,
        zaaps::ZAAPI_TABLE,
    ];
    names.extend_from_slice(catalogs::TABLES);
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(&tables());
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        store
    }

    #[test]
    fn a_table_that_writes_fewer_lines_than_it_read_is_reported_as_dropping() {
        let sql = "CREATE TABLE `world_base_trunks` (`id` int, `id_house` int, `mapid` int, `cellid` int);
            INSERT INTO `world_base_trunks` VALUES (1, 7, 900, 300);
            INSERT INTO `world_base_trunks` VALUES (1, 1, 1, 1);
            INSERT INTO `world_base_trunks` VALUES (2, 7, 900, 310);";
        let all = counts(&store_of(sql));
        let chest = all.iter().find(|c| c.table == chests::CHEST_TABLE).expect("chests counted");
        assert_eq!((chest.read, chest.written, chest.dropped()), (3, 2, 1));
        let bad = dropping(&all);
        assert!(bad.iter().any(|c| c.table == chests::CHEST_TABLE));
        assert!(report(&all).contains("drop rows: world_base_trunks"));
    }

    #[test]
    fn rows_the_reference_also_leaves_out_are_expected_skips_and_not_losses() {
        let expected = Count {
            table: "t".into(),
            read: 10,
            written: 7,
            expected: 3,
            reason: "the reference leaves them out".into(),
        };
        assert_eq!(expected.dropped(), 0);
        let text = report(&[expected]);
        assert!(text.contains("ok 0 expected skips 3 (the reference leaves them out)"), "{text}");
        assert!(text.contains("no table drops rows"));
        let lost = Count { table: "u".into(), read: 10, written: 7, expected: 2, reason: "x".into() };
        assert_eq!(lost.dropped(), 1);
        assert!(report(&[lost]).contains("drop rows: u"));
    }

    #[test]
    fn a_table_that_keeps_every_row_is_not_reported() {
        let sql = "CREATE TABLE `world_base_trunks` (`id` int, `id_house` int, `mapid` int, `cellid` int);
            INSERT INTO `world_base_trunks` VALUES (1, 7, 900, 300);";
        let all = counts(&store_of(sql));
        assert!(dropping(&all).is_empty(), "{:?}", dropping(&all));
        assert!(report(&all).contains("no table drops rows"));
    }

    #[test]
    fn a_table_the_dump_lacks_counts_zero_and_does_not_drop() {
        let all = counts(&Store::new(&tables()));
        assert!(all.iter().all(|c| c.read == 0 && c.written == 0));
    }
}
