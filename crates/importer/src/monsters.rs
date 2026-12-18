//! The monster tables (spec 46 §6.10): one line per monster grade for the templates, the sheets and the rewards, read
//! from the monster table of the dump after its update statements have been applied.
//!
//! A grade is item `n` of each per-grade list of the row. A grade with a missing item is an error. A grade above 12 is
//! a warning: the server reads grades 1 to 12 only. Any error stops the three files of this table.

use std::collections::{BTreeMap, HashSet};

use crate::sql::Value;
use crate::store::{Store, Table};

/// The table of monsters in the dump.
pub const MONSTER_TABLE: &str = "monsters";

/// The highest grade the server reads: the first twelve items of each list.
const MAX_GRADE: usize = 12;

/// The three monster files, the number of monsters and grades written, and the warnings found on the way.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MonsterFiles {
    pub templates: String,
    pub sheets: String,
    pub rewards: String,
    pub monsters: usize,
    pub grades: usize,
    /// Monsters with no readable grade: the reference builds an empty template for them, which no fight can use, and the
    /// files write monsters by grade.
    pub no_grades: usize,
    /// Non-empty grade items the reference cannot read either (a placeholder without resistances, a missing stats or spells
    /// item, a resistance or stat that is not a number): its grade is left out there too.
    pub unreadable_grades: usize,
    pub warnings: Vec<String>,
    /// The number each written grade got in the files, by `(monster, grade)` where the grade is the item number of the
    /// dump (from 1). The monster groups of the maps name grades this way (spec 46 §6.14).
    pub grade_numbers: BTreeMap<(i64, i64), u8>,
}

/// The columns of the monster table that the importer reads, by position in the table.
struct Columns {
    id: usize,
    gfx: usize,
    grades: usize,
    colors: usize,
    stats: usize,
    stats_info: usize,
    spells: usize,
    life: usize,
    points: usize,
    inits: usize,
    min_kamas: usize,
    max_kamas: usize,
    exps: usize,
    ai: usize,
    align: usize,
}

impl Columns {
    fn resolve(table: &Table) -> Result<Columns, String> {
        let at = |name: &str| table.column(MONSTER_TABLE, name);
        Ok(Columns {
            id: at("id")?,
            gfx: at("gfxID")?,
            grades: at("grades")?,
            colors: at("colors")?,
            stats: at("stats")?,
            stats_info: at("statsInfos")?,
            spells: at("spells")?,
            life: at("pdvs")?,
            points: at("points")?,
            inits: at("inits")?,
            min_kamas: at("minKamas")?,
            max_kamas: at("maxKamas")?,
            exps: at("exps")?,
            ai: at("AI_Type")?,
            align: at("align")?,
        })
    }
}

/// Converts the monster table of the store into the three files. The rows are read in id order. `spell_levels` holds
/// the `(spell, level)` pairs of the spell table: a spell pair that is not in it is left out, as the game leaves out
/// a spell it does not know (spec 46 §6.10).
pub fn convert(store: &Store, spell_levels: &HashSet<(i64, i64)>) -> Result<MonsterFiles, Vec<String>> {
    let Some(table) = store.table(MONSTER_TABLE) else {
        return Err(vec![format!("table {MONSTER_TABLE} is missing from the dump")]);
    };
    let cols = Columns::resolve(table).map_err(|e| vec![e])?;

    let mut rows: Vec<&Vec<Value>> = table.rows.iter().collect();
    rows.sort_by_key(|row| row[cols.id].as_int().unwrap_or(i64::MIN));

    let mut out = MonsterFiles::default();
    let mut errors = Vec::new();
    let mut seen = HashSet::new();

    for row in rows {
        let Some(id) = row[cols.id].as_int() else {
            errors.push(format!("monster row with id {} is not a number", shown(&row[cols.id])));
            continue;
        };
        if !seen.insert(id) {
            errors.push(format!("monster {id} appears twice"));
            continue;
        }
        match read_monster(row, &cols, id) {
            Ok(monster) => write_monster(&mut out, &monster, spell_levels),
            Err(e) => errors.push(e),
        }
    }

    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

/// One monster row, read: the values that are the same for every grade, and the per-grade lists by name.
struct Monster {
    id: i64,
    gfx: i64,
    colors: [String; 3],
    /// The four numbers of `statsInfos` (damage, percent damage, healing, summons).
    info: [i64; 4],
    ai: i64,
    /// The alignment of the monster (`-1` is neutral); the same on every grade line.
    align: i32,
    kamas: (i64, i64),
    grades: Vec<String>,
    stats: Vec<String>,
    spells: String,
    spell_items: Vec<String>,
    life: Vec<String>,
    points: Vec<String>,
    inits: Vec<String>,
    exps: Vec<String>,
}

/// Reads one row into a [`Monster`]. A bad value of the row itself is an error for the whole monster.
fn read_monster(row: &[Value], cols: &Columns, id: i64) -> Result<Monster, String> {
    let bad = |what: &str| format!("monster {id}: {what}");
    let gfx = number(row, cols.gfx, "gfxID").map_err(|e| bad(&e))?;
    let colors = colors_of(&text(row, cols.colors, "colors").map_err(|e| bad(&e))?).map_err(|e| bad(&e))?;
    let info = read_info(&text(row, cols.stats_info, "statsInfos").map_err(|e| bad(&e))?)
        .ok_or_else(|| bad("statsInfos has fewer than four numbers"))?;
    let ai = number(row, cols.ai, "AI_Type").map_err(|e| bad(&e))?;
    if !(0..=255).contains(&ai) {
        return Err(bad(&format!("AI_Type {ai} is not 0 to 255")));
    }
    let align = number(row, cols.align, "align").map_err(|e| bad(&e))?;
    let align = i32::try_from(align).map_err(|_| bad(&format!("align {align} is out of range")))?;
    let min_kamas = number(row, cols.min_kamas, "minKamas").map_err(|e| bad(&e))?;
    let max_kamas = number(row, cols.max_kamas, "maxKamas").map_err(|e| bad(&e))?;
    if min_kamas < 0 || max_kamas < min_kamas {
        return Err(bad(&format!("kamas {min_kamas} to {max_kamas} is not a range")));
    }
    let list = |column: usize, name: &str| -> Result<Vec<String>, String> {
        Ok(text(row, column, name).map_err(|e| bad(&e))?.split('|').map(str::to_string).collect())
    };
    let spells = text(row, cols.spells, "spells").map_err(|e| bad(&e))?;
    Ok(Monster {
        id,
        gfx,
        colors,
        info,
        ai,
        align,
        kamas: (min_kamas, max_kamas),
        grades: list(cols.grades, "grades")?,
        stats: list(cols.stats, "stats")?,
        spell_items: spells.split('|').map(str::to_string).collect(),
        spells,
        life: list(cols.life, "pdvs")?,
        points: list(cols.points, "points")?,
        inits: list(cols.inits, "inits")?,
        exps: list(cols.exps, "exps")?,
    })
}

/// The first four numbers of `statsInfos`, or `None` when fewer than four are there. Numbers after the fourth are
/// ignored, as the reference does.
fn read_info(text: &str) -> Option<[i64; 4]> {
    let parts: Vec<i64> = text.split(';').take(4).map_while(|p| p.trim().parse().ok()).collect();
    <[i64; 4]>::try_from(parts).ok()
}

/// The grades of one monster, in order. A grade that cannot be read is left out with a warning, and the grades after
/// it take the next numbers: the written grade numbers have no gaps.
fn write_monster(out: &mut MonsterFiles, monster: &Monster, spell_levels: &HashSet<(i64, i64)>) {
    let id = monster.id;
    let info = monster.info;
    let mut written = 0;
    for index in 0..MAX_GRADE.min(monster.grades.len()) {
        let item = monster.grades[index].as_str();
        match read_grade(monster, index, spell_levels) {
            Ok((grade, warnings)) => {
                out.warnings.extend(warnings);
                written += 1;
                let number = written;
                out.grade_numbers.insert((id, index as i64 + 1), number as u8);
                let [c1, c2, c3] = &monster.colors;
                let size = 90 + 5 * number as i64;
                out.templates.push_str(&format!(
                    "{id}:{number}:{}:{size}:{c1}:{c2}:{c3}:{}:{}:{}\n",
                    monster.gfx, grade.level, monster.ai, monster.align
                ));
                out.sheets.push_str(&format!(
                    "{id}:{number}:{}:{}:{}:{}:{}:{}:{}:{}:{}\n",
                    grade.level,
                    grade.life,
                    grade.points.0,
                    grade.points.1,
                    grade.init,
                    join(&grade.resistances),
                    grade.spells,
                    join(&grade.stats),
                    join(&info),
                ));
                out.rewards.push_str(&format!("{id}:{number}:{}:{}:{}\n", grade.xp, monster.kamas.0, monster.kamas.1));
            }
            Err(left) => {
                if item.contains('@') {
                    out.warnings.push(format!("monster {id} item {}: left out: {}", index + 1, left.reason));
                }
                if left.expected && !item.is_empty() {
                    out.unreadable_grades += 1;
                }
            }
        }
    }
    out.grades += written;
    if written > 0 {
        out.monsters += 1;
    } else {
        out.no_grades += 1;
    }
}

/// One grade as the files need it.
struct Grade {
    level: i64,
    resistances: [i64; 7],
    stats: [i64; 5],
    spells: String,
    life: i64,
    init: i64,
    points: (i64, i64),
    xp: i64,
}

/// Why a grade item is left out. `expected` is true when the reference cannot read the item either, so its grade is
/// left out there too; it is false for an item the reference reads and the files cannot hold yet.
struct Left {
    reason: String,
    expected: bool,
}

impl From<String> for Left {
    fn from(reason: String) -> Left {
        Left { reason, expected: true }
    }
}

impl From<&str> for Left {
    fn from(reason: &str) -> Left {
        Left::from(reason.to_string())
    }
}

/// Whether the reference reads the short form of resistance (`a,b;dodge;dodge`): two numbers in the first entry, then
/// two more entries that are numbers. The seven-value files cannot hold it (P-M5).
fn short_form_reads(items: &[&str]) -> bool {
    let mut first = items.first().map_or(Vec::new(), |t| t.split(',').collect::<Vec<_>>()).into_iter();
    let numbers = |t: Option<&str>| t.is_some_and(|t| t.trim().parse::<i64>().is_ok());
    numbers(first.next()) && numbers(first.next()) && numbers(items.get(1).copied()) && numbers(items.get(2).copied())
}

/// Reads grade item `index` (0-based). `Err` leaves the grade out, with the reason; `Ok` carries the warnings about the
/// values that fell back to the reference's defaults.
fn read_grade(
    monster: &Monster,
    index: usize,
    spell_levels: &HashSet<(i64, i64)>,
) -> Result<(Grade, Vec<String>), Left> {
    let id = monster.id;
    let item_of = |list: &[String]| list.get(index).cloned();
    let grade_item = item_of(&monster.grades).ok_or("no grade item")?;
    let mut parts = grade_item.split('@');
    let level = parts.next().unwrap_or("").parse::<i64>().ok().filter(|l| *l >= 0).ok_or("level is not a number")?;
    let resist_text = parts.next().ok_or("no resistances after @")?;
    let resist_items: Vec<&str> = resist_text.split(';').collect();
    if resist_items.len() <= 3 {
        if short_form_reads(&resist_items) {
            return Err(Left {
                reason: format!("resistances in the short form ({} entries), pending P-M5", resist_items.len()),
                expected: false,
            });
        }
        let reason =
            format!("resistances in the short form ({} entries) that the reference cannot read", resist_items.len());
        return Err(reason.into());
    }
    if resist_items.len() < 7 {
        return Err(format!("{} resistances, needs 7", resist_items.len()).into());
    }
    let mut resistances = [0; 7];
    for (slot, text) in resistances.iter_mut().zip(&resist_items) {
        *slot = text.parse().map_err(|_| format!("resistance {text} is not a number"))?;
    }

    let stat_item = item_of(&monster.stats).ok_or("no stats item")?;
    let stat_values: Vec<&str> = stat_item.split(',').collect();
    if stat_values.len() < 5 {
        return Err(format!("stats has {} values, needs 5", stat_values.len()).into());
    }
    let mut stats = [0; 5];
    for (slot, text) in stats.iter_mut().zip(&stat_values) {
        *slot = text.parse().map_err(|_| format!("stat {text} is not a number"))?;
    }

    let mut warnings = Vec::new();
    let spells = if matches!(monster.spells.as_str(), "" | "-1" | "||||") {
        String::new()
    } else {
        let item = item_of(&monster.spell_items).ok_or("no spells item")?;
        spell_list(&item, id, index + 1, spell_levels, &mut warnings)
    };

    // Life and initiative: when the life does not read, both are 1 (the initiative is read only after the life).
    let (mut life, mut init) = (1, 1);
    if let Some(value) = item_of(&monster.life).and_then(|v| v.parse::<i64>().ok()) {
        life = value;
        match item_of(&monster.inits).and_then(|v| v.parse::<i64>().ok()) {
            Some(value) => init = value,
            None => warnings.push(format!("monster {id} item {}: initiative unreadable, 1 used", index + 1)),
        }
    } else {
        warnings.push(format!("monster {id} item {}: life unreadable, 1 used", index + 1));
    }

    // PA, PM and experience: when the points do not read, 3, 3 and 10; the experience is read only after PA and PM.
    let (mut pa, mut pm, mut xp) = (3, 3, 10);
    let points: Option<(i64, i64)> = item_of(&monster.points).and_then(|p| {
        let mut values = p.split(';');
        let a = values.next()?.parse().ok()?;
        let b = values.next()?.parse().ok()?;
        Some((a, b))
    });
    match points {
        Some((a, b)) => {
            pa = a;
            pm = b;
            match item_of(&monster.exps).and_then(|v| v.parse::<i64>().ok()) {
                Some(value) => xp = value,
                None => warnings.push(format!("monster {id} item {}: experience unreadable, 10 used", index + 1)),
            }
        }
        None => warnings.push(format!("monster {id} item {}: points unreadable, 3, 3 and 10 used", index + 1)),
    }

    Ok((Grade { level, resistances, stats, spells, life, init, points: (pa, pm), xp }, warnings))
}

/// A text value of a row; NULL is an error.
fn text(row: &[Value], column: usize, name: &str) -> Result<String, String> {
    row[column].to_text().ok_or_else(|| format!("{name} is NULL"))
}

fn number(row: &[Value], column: usize, name: &str) -> Result<i64, String> {
    row[column].as_int().ok_or_else(|| format!("{name} is not a number"))
}

/// A value as an error message shows it: NULL for NULL.
fn shown(value: &Value) -> String {
    value.to_text().unwrap_or_else(|| "NULL".to_string())
}

/// The three colors of a monster: each one hexadecimal, or `-1` for no color.
fn colors_of(text: &str) -> Result<[String; 3], String> {
    let parts: Vec<&str> = text.split(',').collect();
    let [a, b, c] = parts[..] else {
        return Err("colors need three values".into());
    };
    for color in [a, b, c] {
        let ok =
            color == "-1" || (!color.is_empty() && color.len() <= 8 && color.chars().all(|ch| ch.is_ascii_hexdigit()));
        if !ok {
            return Err(format!("color {color} is not hexadecimal"));
        }
    }
    Ok([a.to_string(), b.to_string(), c.to_string()])
}

/// The spells of a grade as `spell@level` pairs joined by `,`. A pair is kept when the spell table has that spell at
/// that level; the others are left out with a warning, and the rest stay. `-1` and empty pieces are no spell.
fn spell_list(
    text: &str,
    id: i64,
    grade: usize,
    spell_levels: &HashSet<(i64, i64)>,
    warnings: &mut Vec<String>,
) -> String {
    let mut pairs = Vec::new();
    for pair in text.split(';').filter(|p| !p.is_empty() && *p != "-1") {
        let mut parts = pair.split('@');
        let read =
            parts.next().and_then(|s| s.parse::<i64>().ok()).zip(parts.next().and_then(|l| l.parse::<i64>().ok()));
        match read {
            Some((spell, level)) if spell_levels.contains(&(spell, level)) => pairs.push(format!("{spell}@{level}")),
            Some((spell, level)) => warnings.push(format!(
                "monster {id} item {grade}: spell {spell} at level {level} is not in the spell table, left out"
            )),
            None => warnings.push(format!("monster {id} item {grade}: spell {pair} left out")),
        }
    }
    pairs.join(",")
}

fn join(values: &[i64]) -> String {
    values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    /// The monster table with the columns the importer reads, in the order of the dump.
    const CREATE: &str = "CREATE TABLE `monsters` (`id`, `name`, `gfxID`, `align`, `grades`, `colors`, `stats`, \
        `statsInfos`, `spells`, `pdvs`, `points`, `inits`, `minKamas`, `maxKamas`, `exps`, `AI_Type`, `capturable`, \
        `type`, `aggroDistance`, `isBoss`, `isArchmonster`);";

    /// A synthetic monster with two grades: grade 1 has a spell, grade 2 has none (`-1`). Its AI is 2.
    const ONE: &str = "INSERT INTO `monsters` VALUES (9001, 'Teste', 7001, -1, \
        '2@1;5;5;-9;-9;5;3|3@2;6;6;-8;-8;6;4', '-1,ff00aa,-1', '0,50,160,0,25|0,60,170,0,30', '0;0;0;1', \
        '210@1;582@1|-1', '100|130', '5;2|5;3', '265|285', 3, 9, '0|0', 2, 1, 1, 0, 0, 0);";

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(&[MONSTER_TABLE]);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(statement) = reader.next_statement().expect("valid sql") {
            store.apply(statement).expect("applies");
        }
        store
    }

    /// The spell pairs the tests use, as the spell table would give them.
    fn known() -> HashSet<(i64, i64)> {
        [(210, 1), (582, 1), (582, 2), (210, 2), (582, 3)].into_iter().collect()
    }

    fn convert_sql(sql: &str) -> Result<MonsterFiles, Vec<String>> {
        convert(&store_of(sql), &known())
    }

    /// One monster row from its per-grade lists. The row is the same as `ONE` except for the lists given.
    #[allow(clippy::too_many_arguments)]
    fn row(
        id: i64,
        grades: &str,
        stats: &str,
        spells: &str,
        life: &str,
        points: &str,
        inits: &str,
        exps: &str,
    ) -> String {
        format!(
            "INSERT INTO `monsters` VALUES ({id}, 'T', 7001, -1, '{grades}', '-1,-1,-1', '{stats}', '0;0;0;1', \
             '{spells}', '{life}', '{points}', '{inits}', 0, 0, '{exps}', 1, 1, 1, 0, 0, 0);"
        )
    }

    #[test]
    fn each_grade_is_one_line_per_file_with_the_size_of_the_grade() {
        let files = convert_sql(&format!("{CREATE}\n{ONE}")).expect("the monster converts");
        assert_eq!(files.templates, "9001:1:7001:95:-1:ff00aa:-1:2:2:-1\n9001:2:7001:100:-1:ff00aa:-1:3:2:-1\n");
        assert_eq!((files.monsters, files.grades), (1, 2));
        assert!(files.warnings.is_empty(), "{:?}", files.warnings);
    }

    #[test]
    fn the_sheet_has_the_life_points_initiative_resistances_spells_and_numbers() {
        let files = convert_sql(&format!("{CREATE}\n{ONE}")).expect("converts");
        assert_eq!(
            files.sheets,
            "9001:1:2:100:5:2:265:1,5,5,-9,-9,5,3:210@1,582@1:0,50,160,0,25:0,0,0,1\n\
             9001:2:3:130:5:3:285:2,6,6,-8,-8,6,4::0,60,170,0,30:0,0,0,1\n"
        );
    }

    #[test]
    fn rewards_take_the_experience_of_the_grade_and_the_kamas_of_the_monster() {
        let files = convert_sql(&format!("{CREATE}\n{ONE}")).expect("converts");
        assert_eq!(files.rewards, "9001:1:0:3:9\n9001:2:0:3:9\n");
    }

    #[test]
    fn a_stats_list_with_six_values_keeps_the_first_five() {
        let sql = format!(
            "{CREATE}\n{}",
            row(9010, "2@1;5;5;-9;-9;5;3", "10,20,30,40,50,60", "-1", "100", "5;2", "265", "0")
        );
        let files = convert_sql(&sql).expect("converts");
        assert!(files.sheets.ends_with(":10,20,30,40,50:0,0,0,1\n"), "{}", files.sheets);
    }

    #[test]
    fn the_grade_numbers_map_each_dump_item_to_the_number_it_has_in_the_files() {
        // Item 2 is left out (two stats), so dump item 3 is written as grade 2 and dump item 1 keeps grade 1.
        let sql = format!(
            "{CREATE}\n{}",
            row(
                9012,
                "2@1;5;5;-9;-9;5;3|3@1;5;5;-9;-9;5;3|4@1;5;5;-9;-9;5;3",
                "0,0,0,0,0|0,0|0,0,0,0,0",
                "-1|-1|-1",
                "100|130|160",
                "5;2|5;2|5;2",
                "265|285|305",
                "0|0|0"
            )
        );
        let files = convert_sql(&sql).expect("converts");
        let numbers: Vec<((i64, i64), u8)> = files.grade_numbers.iter().map(|(k, v)| (*k, *v)).collect();
        assert_eq!(numbers, [((9012, 1), 1), ((9012, 3), 2)]);
    }

    #[test]
    fn a_grade_that_cannot_be_read_is_left_out_and_the_next_takes_its_number() {
        // Grade 2 has no stats value; grade 3 is the second grade written.
        let sql = format!(
            "{CREATE}\n{}",
            row(
                9011,
                "2@1;5;5;-9;-9;5;3|3@1;5;5;-9;-9;5;3|4@1;5;5;-9;-9;5;3",
                "0,0,0,0,0|0,0|0,0,0,0,0",
                "-1|-1|-1",
                "100|130|160",
                "5;2|5;2|5;2",
                "265|285|305",
                "0|0|0"
            )
        );
        let files = convert_sql(&sql).expect("converts");
        assert_eq!(files.grades, 2);
        assert!(files.templates.contains("9011:2:7001:100:"), "{}", files.templates);
        assert!(
            files.warnings.iter().any(|w| w.contains("item 2: left out: stats has 2 values")),
            "{:?}",
            files.warnings
        );
    }

    #[test]
    fn a_placeholder_grade_item_without_an_at_sign_is_left_out_without_a_warning() {
        let sql = format!(
            "{CREATE}\n{}",
            row(9012, "2@1;5;5;-9;-9;5;3|-1", "0,0,0,0,0|0,0,0,0,0", "-1|-1", "100|130", "5;2|5;2", "265|285", "0|0")
        );
        let files = convert_sql(&sql).expect("converts");
        assert_eq!(files.grades, 1);
        assert!(files.warnings.is_empty(), "{:?}", files.warnings);
    }

    #[test]
    fn a_short_resistance_form_is_left_out_with_its_pending_note() {
        let sql = format!(
            "{CREATE}\n{}",
            row(
                9013,
                "2@1;5;5;-9;-9;5;3|3@1,2;3;4",
                "0,0,0,0,0|0,0,0,0,0",
                "-1|-1",
                "100|130",
                "5;2|5;2",
                "265|285",
                "0|0"
            )
        );
        let files = convert_sql(&sql).expect("converts");
        assert_eq!(files.grades, 1);
        assert!(files.warnings.iter().any(|w| w.contains("pending P-M5")), "{:?}", files.warnings);
        assert_eq!(files.unreadable_grades, 0, "the reference reads this form, so it is not an expected skip");
    }

    #[test]
    fn grade_items_the_reference_cannot_read_and_monsters_without_grades_are_counted_as_expected() {
        // Monster 9020: a short form the reference cannot read, a placeholder and a seven-value grade. Monster 9021 has
        // no grade item at all.
        let sql = format!(
            "{CREATE}\n{}{}",
            row(
                9020,
                "2@1;5;5;-9;-9;5;3|3@1;2|1@|4@1;5;5;-9;-9;5;3",
                "0,0,0,0,0|0,0,0,0,0|0,0,0,0,0|0,0,0,0,0",
                "-1|-1|-1|-1",
                "100|130|1|160",
                "5;2|5;2|5;2|5;2",
                "265|285|1|305",
                "0|0|0|0"
            ),
            row(9021, "", "", "", "", "", "", "")
        );
        let files = convert_sql(&sql).expect("converts");
        assert_eq!((files.monsters, files.grades), (1, 2));
        assert_eq!(files.unreadable_grades, 2);
        assert_eq!(files.no_grades, 1);
    }

    #[test]
    fn unreadable_life_or_points_fall_back_to_the_reference_values_with_a_warning() {
        let sql = format!(
            "{CREATE}\n{}",
            row(
                9014,
                "2@1;5;5;-9;-9;5;3|3@1;5;5;-9;-9;5;3",
                "0,0,0,0,0|0,0,0,0,0",
                "-1|-1",
                "x|130",
                "5;2|zz",
                "265|285",
                "0|0"
            )
        );
        let files = convert_sql(&sql).expect("converts");
        assert_eq!(files.grades, 2);
        // Grade 1: life 1 and initiative 1 (not read). Grade 2: PA and PM 3, 3 and experience 10.
        assert!(files.sheets.starts_with("9014:1:2:1:5:2:1:"), "{}", files.sheets);
        assert!(files.sheets.contains("9014:2:3:130:3:3:285:"), "{}", files.sheets);
        assert_eq!(files.rewards.lines().nth(1), Some("9014:2:10:0:0"));
        assert!(files.warnings.iter().any(|w| w.contains("life unreadable")), "{:?}", files.warnings);
        assert!(files.warnings.iter().any(|w| w.contains("points unreadable")), "{:?}", files.warnings);
    }

    #[test]
    fn a_bad_spell_pair_is_left_out_and_the_others_stay() {
        let sql = format!(
            "{CREATE}\n{}",
            row(9015, "2@1;5;5;-9;-9;5;3", "0,0,0,0,0", "210@1;zz;582@2", "100", "5;2", "265", "0")
        );
        let files = convert_sql(&sql).expect("converts");
        assert!(files.sheets.contains(":210@1,582@2:"), "{}", files.sheets);
        assert!(files.warnings.iter().any(|w| w.contains("spell zz left out")), "{:?}", files.warnings);
    }

    #[test]
    fn grades_above_twelve_are_ignored() {
        let n = 13;
        let join_items = |item: &dyn Fn(usize) -> String| (1..=n).map(item).collect::<Vec<_>>().join("|");
        let sql = format!(
            "{CREATE}\n{}",
            row(
                9004,
                &join_items(&|g| format!("{g}@1;5;5;-9;-9;5;3")),
                &join_items(&|_| "0,0,0,0,0".to_string()),
                "-1",
                &join_items(&|g| (g * 10).to_string()),
                &join_items(&|_| "1;1".to_string()),
                &join_items(&|g| (g * 10).to_string()),
                &join_items(&|g| (g * 10).to_string()),
            )
        );
        let files = convert_sql(&sql).expect("the first twelve grades convert");
        assert_eq!(files.grades, 12);
        assert!(files.templates.lines().last().expect("a line").starts_with("9004:12:"));
    }

    #[test]
    fn a_bad_ai_color_or_kamas_range_or_info_is_an_error() {
        for (what, values) in [
            (
                "ai",
                "'-1,-1,-1', '0,50,160,0,25', '0;0;0;1', '-1|-1', '100|130', '5;2|5;3', '265|285', 0, 0, '0|0', 300",
            ),
            (
                "color",
                "'zz,-1,-1', '0,50,160,0,25', '0;0;0;1', '-1|-1', '100|130', '5;2|5;3', '265|285', 0, 0, '0|0', 1",
            ),
            (
                "kamas",
                "'-1,-1,-1', '0,50,160,0,25', '0;0;0;1', '-1|-1', '100|130', '5;2|5;3', '265|285', 9, 3, '0|0', 1",
            ),
            ("info", "'-1,-1,-1', '0,50,160,0,25', '0;0', '-1|-1', '100|130', '5;2|5;3', '265|285', 0, 0, '0|0', 1"),
        ] {
            let sql = format!(
                "{CREATE}\nINSERT INTO `monsters` VALUES (9003, 'Ruim', 7003, -1, \
                 '2@1;5;5;-9;-9;5;3|3@2;6;6;-8;-8;6;4', {values}, 1, 1, 0, 0, 0);"
            );
            assert!(convert_sql(&sql).is_err(), "{what} must be refused");
        }
    }

    #[test]
    fn an_update_changes_the_row_it_matches_before_the_files_are_written() {
        let sql = format!(
            "{CREATE}\n{ONE}\nUPDATE `monsters` SET `AI_Type` = 4, `grades` = '5@1;1;1;1;1;1;1' \
             WHERE (`id`='9001');"
        );
        let files = convert_sql(&sql).expect("the update keeps the other lists");
        assert_eq!(files.templates, "9001:1:7001:95:-1:ff00aa:-1:5:4:-1\n");
    }

    #[test]
    fn the_spell_list_of_a_grade_is_read_and_minus_one_is_no_spell() {
        let (known, mut warnings) = (known(), Vec::new());
        assert_eq!(spell_list("210@1;582@2", 1, 1, &known, &mut warnings), "210@1,582@2");
        assert_eq!(spell_list("-1", 1, 1, &known, &mut warnings), "");
        assert_eq!(spell_list("", 1, 1, &known, &mut warnings), "");
        assert_eq!(spell_list("210@1@9", 1, 1, &known, &mut warnings), "210@1");
        assert!(warnings.is_empty());
        assert_eq!(spell_list("210", 1, 1, &known, &mut warnings), "");
        assert_eq!(warnings.len(), 1);
        assert_eq!(spell_list("210@2124", 1, 1, &known, &mut warnings), "");
        assert!(warnings.last().expect("a warning").contains("not in the spell table"));
    }

    #[test]
    fn a_table_missing_from_the_dump_is_an_error() {
        let store = Store::new(&[MONSTER_TABLE]);
        assert!(convert(&store, &known()).is_err());
    }

    #[test]
    fn the_alignment_of_the_monster_is_the_tenth_field_of_every_grade_line() {
        let sql = format!("{CREATE}{}", ONE.replacen("'Teste', 7001, -1,", "'Teste', 7001, 2,", 1));
        let files = convert_sql(&sql).expect("converts");
        let lines: Vec<&str> = files.templates.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|line| line.split(':').count() == 10), "ten fields: {lines:?}");
        assert!(lines.iter().all(|line| line.ends_with(":2")), "the alignment is 2: {lines:?}");
    }
}
