//! Spell files (spec 46, section 6.3): turns the spell table of the dump into the four spell files the server reads.
//!
//! A spell row holds six level texts. A level text is a list of fields separated by `,`: the effects, the critical
//! effects, then the spell's numbers and flags. Effects inside a field are separated by `|`, and each effect is
//! `id;min;max;third;turns;chance;dice`; an effect with no dice field has no dice. The lab writes the effects as
//! `id,min,max,third,turns,chance,dice` separated by `|`.
//!
//! Where the dump's text does not fit the rules of the reference code, the importer follows the reference: an empty
//! AP is 6, a target that is not a number is 0, and a flag is true only when its text is `true`. A level text whose
//! shape the reference cannot read either is left out and reported as an expected skip (spec 46, P-S6).

use crate::sql::Value;
use crate::store::{Store, Table};
use std::collections::HashSet;

/// The dump table of the spells. A string constant: the importer reads the dump with it.
pub const SPELL_TABLE: &str = "sorts";

/// Columns of the spell table, as the dump names them.
const COLUMN_ID: &str = "id";
const COLUMN_SPRITE: &str = "sprite";
const COLUMN_SPRITE_INFOS: &str = "spriteInfos";
const COLUMN_TARGET: &str = "effectTarget";
const COLUMN_KIND: &str = "type";
const COLUMN_FORBIDDEN_STATE: &str = "invalid_state";
const COLUMN_NEEDED_STATE: &str = "needed_state";
const COLUMN_LEVELS: [&str; 6] = ["lvl1", "lvl2", "lvl3", "lvl4", "lvl5", "lvl6"];

/// Fields a level text has at least: the fixed fields 0 to 16, one list field, the character level and the flag.
const MIN_LEVEL_FIELDS: usize = 20;

/// The field the reference reads for "the failure ends the turn": by position, whatever the length of the text.
const END_TURN_FIELD: usize = 19;

/// The text of a level that does not exist (also the "no" value of a field that is not used).
const ABSENT: &str = "-1";

/// AP of a level whose AP field is empty or not a number, as the reference reads it.
const DEFAULT_AP: i64 = 6;

/// The four spell files, with the counts that go in the report and the levels left out.
#[derive(Debug, Default, PartialEq)]
pub struct SpellFiles {
    pub feiticos: String,
    pub criticos: String,
    pub alvos: String,
    pub tipos: String,
    /// `spell:level:character level` for every written level (`feiticos-nivel.txt`, spec 46 P-S1).
    pub niveis: String,
    pub spells: usize,
    pub levels: usize,
    /// Levels the reference cannot read either (its level stays empty there). They are not in the files.
    pub skipped: Vec<String>,
}

/// Parsed level text. Field names follow the lab's files.
#[derive(Debug, PartialEq)]
struct Level {
    effects: String,
    critical_effects: String,
    ap: i64,
    min_range: i64,
    max_range: i64,
    critical_rate: i64,
    failure_rate: i64,
    line_only: bool,
    line_of_sight: bool,
    empty_cell: bool,
    modifiable_range: bool,
    per_turn: i64,
    per_target: i64,
    cooldown: i64,
    area: String,
    failure_ends_turn: bool,
    /// The character level the level asks for.
    required_level: i64,
}

/// Targets of a spell: the normal list and the critical list, one number per effect, joined by `,`.
#[derive(Debug, PartialEq)]
struct Targets {
    normal: String,
    critical: String,
}

/// Why a level text was not read: the reference cannot read it either, so it is left out and counted as an expected
/// skip (`Shape`), or one of its values is wrong (an error).
#[derive(Debug, PartialEq)]
enum LevelProblem {
    Shape(String),
    Value(String),
}

/// The positions of the spell columns in a table.
struct Columns {
    id: usize,
    sprite: usize,
    sprite_infos: usize,
    target: usize,
    kind: usize,
    forbidden_state: usize,
    needed_state: usize,
    levels: [usize; 6],
}

impl Columns {
    fn resolve(table: &Table) -> Result<Columns, String> {
        let at = |name: &str| table.column(SPELL_TABLE, name);
        let mut levels = [0usize; 6];
        for (slot, name) in levels.iter_mut().zip(COLUMN_LEVELS) {
            *slot = at(name)?;
        }
        Ok(Columns {
            id: at(COLUMN_ID)?,
            sprite: at(COLUMN_SPRITE)?,
            sprite_infos: at(COLUMN_SPRITE_INFOS)?,
            target: at(COLUMN_TARGET)?,
            kind: at(COLUMN_KIND)?,
            forbidden_state: at(COLUMN_FORBIDDEN_STATE)?,
            needed_state: at(COLUMN_NEEDED_STATE)?,
            levels,
        })
    }
}

/// Converts the spell table of the store into the four files. Every error is returned and no files are returned. A
/// level of an unknown shape is not an error: it is listed in `SpellFiles::skipped`.
pub fn convert(store: &Store) -> Result<SpellFiles, Vec<String>> {
    let Some(table) = store.table(SPELL_TABLE) else {
        return Err(vec![format!("table {SPELL_TABLE} is missing from the dump")]);
    };
    let cols = Columns::resolve(table).map_err(|e| vec![e])?;

    let mut rows: Vec<&Vec<Value>> = table.rows.iter().collect();
    rows.sort_by_key(|row| row[cols.id].as_int().unwrap_or(i64::MIN));

    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    let mut out = SpellFiles::default();

    for row in rows {
        let Some(id) = row[cols.id].as_int() else {
            errors.push(format!("spell row with id {} is not a number", shown(&row[cols.id])));
            continue;
        };
        if !seen.insert(id) {
            errors.push(format!("spell {id} appears twice"));
            continue;
        }
        out.spells += 1;

        let kind = match row[cols.kind].as_int() {
            // A negative type is "no type": the spell has no line in the type file (spec 46, sections 2.4 and P-S7).
            Some(k) if k < 0 => None,
            Some(k) if k <= 255 => Some(k),
            _ => {
                errors.push(format!("spell {id}: type {} is not 0 to 255", shown(&row[cols.kind])));
                continue;
            }
        };
        if let Some(kind) = kind {
            out.tipos.push_str(&format!("{id}:{kind}\n"));
        }

        let targets = match text(row, cols.target).and_then(|t| targets(&t)) {
            Ok(t) => t,
            Err(e) => {
                errors.push(format!("spell {id}: effect target: {e}"));
                continue;
            }
        };
        // The states are per spell: every level of the spell carries them.
        let states = match (
            text(row, cols.needed_state).and_then(|t| state_list(&t)),
            text(row, cols.forbidden_state).and_then(|t| state_list(&t)),
        ) {
            (Ok(needed), Ok(forbidden)) => (needed, forbidden),
            (Err(e), _) | (_, Err(e)) => {
                errors.push(format!("spell {id}: states: {e}"));
                continue;
            }
        };
        let sprite = match text(row, cols.sprite) {
            Ok(s) => s,
            Err(e) => {
                errors.push(format!("spell {id}: sprite: {e}"));
                continue;
            }
        };
        let sprite_infos = match text(row, cols.sprite_infos) {
            Ok(s) if !s.is_empty() => s,
            Ok(_) => "-".to_string(),
            Err(e) => {
                errors.push(format!("spell {id}: sprite infos: {e}"));
                continue;
            }
        };

        for (n, &column) in cols.levels.iter().enumerate() {
            let level_number = n + 1;
            let raw = match text(row, column) {
                Ok(raw) => raw,
                Err(e) => {
                    errors.push(format!("spell {id} level {level_number}: {e}"));
                    continue;
                }
            };
            if raw == ABSENT {
                if level_number >= 5 {
                    continue;
                }
                errors.push(format!("spell {id} level {level_number} is absent, but levels 1 to 4 must exist"));
                continue;
            }
            let level = match parse_level(&raw) {
                Ok(level) => level,
                Err(LevelProblem::Shape(why)) => {
                    out.skipped.push(format!("spell {id} level {level_number}: {why}"));
                    continue;
                }
                Err(LevelProblem::Value(why)) => {
                    errors.push(format!("spell {id} level {level_number}: {why}"));
                    continue;
                }
            };
            out.levels += 1;
            out.feiticos.push_str(&format!(
                "{id}:{level_number}:{}:{}:{}:{}:{}\n",
                level.ap,
                level.min_range,
                level.max_range,
                flag(level.line_of_sight),
                level.effects
            ));
            out.niveis.push_str(&format!("{id}:{level_number}:{}\n", level.required_level));
            out.criticos.push_str(&format!(
                "{id}:{level_number}:{}:{}:{}:{sprite}:{sprite_infos}:{}:{}\n",
                level.critical_rate,
                level.failure_rate,
                flag(level.failure_ends_turn),
                targets.critical,
                level.critical_effects
            ));
            out.alvos.push_str(&format!(
                "{id}:{level_number}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}\n",
                level.area,
                targets.normal,
                flag(level.line_only),
                flag(level.empty_cell),
                level.per_turn,
                level.per_target,
                level.cooldown,
                flag(level.modifiable_range),
                states.0,
                states.1
            ));
        }
    }

    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

/// A text value of a row; NULL is an error, since every spell field is required.
fn text(row: &[Value], column: usize) -> Result<String, String> {
    row[column].to_text().ok_or_else(|| "NULL where a value is required".to_string())
}

/// A value as an error message shows it: NULL for NULL.
fn shown(value: &Value) -> String {
    value.to_text().unwrap_or_else(|| "NULL".to_string())
}

fn flag(value: bool) -> u8 {
    u8::from(value)
}

/// Parses a level text. Fields 0 to 15 and the end-of-turn flag (field 19) are read by position, the character level
/// is the second to last field. Fields 11 and 16 and the list are not read, so a text whose effects hold a `,` still
/// reads, shifted, exactly as the reference reads it. A text the reference cannot read (too few fields, a number that
/// is not one) is a `Shape` problem: the reference leaves that level empty too. The character level is written to
/// `feiticos-nivel.txt` (spec 46, P-S1).
fn parse_level(text: &str) -> Result<Level, LevelProblem> {
    let fields: Vec<&str> = text.split(',').map(str::trim).collect();
    if fields.len() < MIN_LEVEL_FIELDS {
        return Err(LevelProblem::Shape(format!(
            "level text has {} fields, expected at least {MIN_LEVEL_FIELDS}",
            fields.len()
        )));
    }
    // The reference reads the numbers one after the other with a plain integer parse; the first that fails leaves the
    // level empty (it is null there too). Field 16 is not read at all.
    let reads = |text: &str, what: &str| number(text, what).map_err(LevelProblem::Shape);
    let last = fields.len() - 1;
    // An AP that does not read keeps the default, as in the reference.
    let ap = number(fields[2], "AP").unwrap_or(DEFAULT_AP);
    let min_range = reads(fields[3], "minimum range")?;
    let max_range = reads(fields[4], "maximum range")?;
    let critical_rate = reads(fields[5], "critical rate")?;
    let failure_rate = reads(fields[6], "failure rate")?;
    let per_turn = reads(fields[12], "per turn")?;
    let per_target = reads(fields[13], "per target")?;
    let cooldown = reads(fields[14], "cooldown")?;
    let required_level = reads(fields[last - 1], "character level")?;
    Ok(Level {
        effects: effects(fields[0])?,
        critical_effects: effects(fields[1])?,
        ap,
        min_range,
        max_range,
        critical_rate,
        failure_rate,
        line_only: boolean(fields[7]),
        line_of_sight: boolean(fields[8]),
        empty_cell: boolean(fields[9]),
        modifiable_range: boolean(fields[10]),
        per_turn,
        per_target,
        cooldown,
        area: if fields[15].is_empty() { "-".to_string() } else { fields[15].to_string() },
        failure_ends_turn: boolean(fields[END_TURN_FIELD]),
        required_level,
    })
}

fn number(text: &str, what: &str) -> Result<i64, String> {
    text.parse().map_err(|_| format!("{what} {text:?} is not a number"))
}

/// The reference reads every flag as "is it `true`": any other text is false.
fn boolean(text: &str) -> bool {
    text.trim().eq_ignore_ascii_case("true")
}

/// Effects of a level: `-` when the text is `-1`, else each effect with its fields joined by `,`, the effects joined
/// by `|`. Empty items are dropped, as the reference drops a trailing empty item. An effect with six fields has no
/// dice and gets `0d0+0`.
fn effects(text: &str) -> Result<String, LevelProblem> {
    if text == ABSENT {
        return Ok("-".to_string());
    }
    let mut out = Vec::new();
    for effect in text.split('|').filter(|e| !e.trim().is_empty()) {
        let mut parts: Vec<&str> = effect.split(';').map(str::trim).collect();
        if parts.len() == 6 {
            parts.push("0d0+0");
        }
        // The dump writes a dice field of `0` for "no dice" as well.
        if parts.len() == 7 && parts[6] == "0" {
            parts[6] = "0d0+0";
        }
        // A chance that is not a number is 0: the reference leaves the chance at its default when it does not read.
        // The same happens when the dice text sits in the chance place of an effect without dice.
        if parts.len() == 7 && parts[5].parse::<i64>().is_err() {
            parts[5] = "0";
        }
        if parts.len() != 7 {
            return Err(LevelProblem::Value(format!("effect {effect:?} has {} fields, expected 6 or 7", parts.len())));
        }
        out.push(parts.join(","));
    }
    if out.is_empty() {
        return Ok("-".to_string());
    }
    Ok(out.join("|"))
}

/// Targets of a spell. The text is the normal list, then `:`, then the critical list; each list holds one number per
/// effect, separated by `;`. A text of `0` gives `0` for both lists, as the reference does.
fn targets(text: &str) -> Result<Targets, String> {
    if text == "0" {
        return Ok(Targets { normal: "0".to_string(), critical: "0".to_string() });
    }
    let mut parts = text.splitn(2, ':');
    let normal = parts.next().unwrap_or("");
    let critical = parts.next().unwrap_or("");
    Ok(Targets { normal: list(normal), critical: list(critical) })
}

/// A list of state numbers for `feiticos-alvos.txt`: `-` when the dump's text is empty, else the numbers separated
/// by `,`.
fn state_list(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok("-".to_string());
    }
    let numbers: Result<Vec<String>, String> = text
        .split(',')
        .map(|v| v.trim().parse::<i64>().map(|n| n.to_string()).map_err(|_| format!("state {v:?} is not a number")))
        .collect();
    Ok(numbers?.join(","))
}

/// One target per `;`-separated item. An item that is not a number is 0, and an empty list is 0 (the reference's
/// reading of both).
fn list(text: &str) -> String {
    if text.is_empty() {
        return "0".to_string();
    }
    text.split(';')
        .map(|v| v.trim().parse::<i64>().map(|n| n.to_string()).unwrap_or_else(|_| "0".to_string()))
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(&[SPELL_TABLE]);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        store
    }

    /// The dump's spell table with one row. `levels` are the six level texts; levels 1 to 4 must be real.
    fn table_sql(id: i64, sprite: &str, infos: &str, levels: [&str; 6], target: &str, kind: i64) -> String {
        table_sql_states(id, sprite, infos, levels, target, kind, "", "")
    }

    /// As `table_sql`, with the dump's forbidden and needed state texts.
    #[allow(clippy::too_many_arguments)]
    fn table_sql_states(
        id: i64,
        sprite: &str,
        infos: &str,
        levels: [&str; 6],
        target: &str,
        kind: i64,
        forbidden: &str,
        needed: &str,
    ) -> String {
        let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
        format!(
            "CREATE TABLE `sorts` (`id` int, `nom` text, `sprite` int, `spriteInfos` text, `lvl1` text, `lvl2` text, `lvl3` text, `lvl4` text, `lvl5` text, `lvl6` text, `effectTarget` text, `type` int, `invalid_state` text, `needed_state` text);\nINSERT INTO `sorts` VALUES ({id}, 'Nome sintético', {sprite}, {}, {}, {}, {}, {}, {}, {}, {}, {kind}, {}, {});\n",
            q(infos),
            q(levels[0]),
            q(levels[1]),
            q(levels[2]),
            q(levels[3]),
            q(levels[4]),
            q(levels[5]),
            q(target),
            q(forbidden),
            q(needed),
        )
    }

    /// A level text. `flags` are line only, line of sight, empty cell and modifiable range, in that order. The
    /// failure ends the turn and the character level is fixed. The field positions follow `parse_level`.
    fn level(effects: &str, crit: &str, ap: &str, min: i64, max: i64, area: &str, flags: [&str; 4]) -> String {
        let [line, los, empty, modifiable] = flags;
        format!(
            "{effects},{crit},{ap},{min},{max},20,50,{line},{los},{empty},{modifiable},0,0,0,0,{area},-1,18; 19,0,true"
        )
    }

    const NONE: [&str; 4] = ["false", "false", "false", "false"];

    fn problem_of(result: Result<String, LevelProblem>) -> String {
        match result {
            Err(LevelProblem::Value(m)) | Err(LevelProblem::Shape(m)) => m,
            Ok(v) => panic!("expected a problem, got {v}"),
        }
    }

    #[test]
    fn each_level_gives_one_line_in_each_file() {
        let lvl1 = level(
            "100;2;6;-1;0;0;1d5+1",
            "100;5;9;-1;0;0;1d5+4",
            "4",
            1,
            1,
            "PaPa",
            ["false", "true", "false", "false"],
        );
        let lvl2 = level("100;3;7;-1;0;0;1d5+2", "-1", "4", 1, 3, "Pa", ["true", "false", "false", "false"]);
        let store =
            store_of(&table_sql(9001, "-1", "0,0,0", [&lvl1, &lvl2, &lvl2, &lvl2, ABSENT, ABSENT], "4;5:6;7", 3));
        let files = convert(&store).unwrap();
        assert_eq!(files.spells, 1);
        assert_eq!(files.levels, 4);
        assert_eq!(files.tipos, "9001:3\n");
        assert_eq!(
            files.feiticos.lines().take(2).collect::<Vec<_>>(),
            vec!["9001:1:4:1:1:1:100,2,6,-1,0,0,1d5+1", "9001:2:4:1:3:0:100,3,7,-1,0,0,1d5+2"]
        );
    }

    #[test]
    fn the_character_level_a_level_asks_for_goes_to_the_level_file() {
        let plain = level("100;2;6;-1;0;0;1d5+1", "-1", "4", 1, 1, "Pa", NONE);
        let asks = plain.replace(",0,true", ",25,true");
        let store =
            store_of(&table_sql(9001, "-1", "0,0,0", [&plain, &asks, &asks, &asks, ABSENT, ABSENT], "4;5:6;7", 3));
        let files = convert(&store).unwrap();
        assert_eq!(files.niveis, "9001:1:0\n9001:2:25\n9001:3:25\n9001:4:25\n");
    }

    #[test]
    fn critical_and_target_files_follow_the_level_fields() {
        let lvl = level(
            "100;2;6;-1;0;0;1d5+1",
            "100;5;9;-1;0;0;1d5+4",
            "4",
            1,
            1,
            "PaPa",
            ["false", "true", "false", "false"],
        );
        let store = store_of(&table_sql(9001, "108", "10,1,1", [&lvl, &lvl, &lvl, &lvl, ABSENT, ABSENT], "4;5:6;7", 3));
        let files = convert(&store).unwrap();
        assert_eq!(files.criticos.lines().next(), Some("9001:1:20:50:1:108:10,1,1:6,7:100,5,9,-1,0,0,1d5+4"));
        assert_eq!(files.alvos.lines().next(), Some("9001:1:PaPa:4,5:0:0:0:0:0:0:-:-"));
    }

    #[test]
    fn states_of_the_spell_go_to_every_level_of_the_targets_file() {
        let lvl = level("-1", "-1", "1", 0, 0, "-", NONE);
        let store = store_of(&table_sql_states(
            9010,
            "-1",
            "0,0,0",
            [&lvl, &lvl, &lvl, &lvl, ABSENT, ABSENT],
            "0",
            0,
            "8",
            "6,7",
        ));
        let files = convert(&store).unwrap();
        assert!(files.alvos.lines().all(|l| l.ends_with(":6,7:8")), "{}", files.alvos);
        assert_eq!(files.alvos.lines().count(), 4);
    }

    #[test]
    fn spell_without_type_has_no_line_in_the_type_file() {
        let lvl = level("-1", "-1", "1", 0, 0, "-", NONE);
        let store = store_of(&table_sql(9007, "-1", "0,0,0", [&lvl, &lvl, &lvl, &lvl, ABSENT, ABSENT], "0", -1));
        let files = convert(&store).unwrap();
        assert_eq!(files.tipos, "");
        assert_eq!(files.spells, 1);
    }

    #[test]
    fn effects_keep_the_third_value_and_the_dice() {
        assert_eq!(effects("108;2;4;-1;0;0;1d3+0").unwrap(), "108,2,4,-1,0,0,1d3+0");
        assert_eq!(effects("-1").unwrap(), "-");
        assert_eq!(
            effects("100;2;6;-1;0;0;1d5+1|181;1:2;3;0;2;100;0d0+0").unwrap(),
            "100,2,6,-1,0,0,1d5+1|181,1:2,3,0,2,100,0d0+0"
        );
    }

    #[test]
    fn heal_effect_keeps_its_dice_in_the_level_line() {
        let lvl = level("108;2;4;-1;0;0;1d3+0", "-1", "3", 1, 3, "-", NONE);
        let store = store_of(&table_sql(9102, "-1", "0,0,0", [&lvl, &lvl, &lvl, &lvl, ABSENT, ABSENT], "0", 0));
        let files = convert(&store).unwrap();
        assert_eq!(files.feiticos.lines().next(), Some("9102:1:3:1:3:0:108,2,4,-1,0,0,1d3+0"));
    }

    #[test]
    fn effect_without_dice_gets_the_no_dice_value() {
        assert_eq!(effects("106;-1;1;100;1;0").unwrap(), "106,-1,1,100,1,0,0d0+0");
        assert_eq!(effects("1002;946;1;-1;0;0;0").unwrap(), "1002,946,1,-1,0,0,0d0+0");
        assert_eq!(effects("781;-1;-1;-1;1;;0d0+0").unwrap(), "781,-1,-1,-1,1,0,0d0+0");
        assert_eq!(effects("6;6;-1;-1;0;0d0+6").unwrap(), "6,6,-1,-1,0,0,0d0+0");
    }

    #[test]
    fn empty_effect_items_are_dropped_and_an_effect_with_too_few_fields_is_an_error() {
        assert_eq!(effects("100;2;6;-1;0;0;1d5+1|").unwrap(), "100,2,6,-1,0,0,1d5+1");
        assert_eq!(effects("|").unwrap(), "-");
        assert!(problem_of(effects("100;2;6;0")).contains("expected 6 or 7"));
    }

    #[test]
    fn targets_use_one_number_per_effect_and_zero_is_kept() {
        assert_eq!(targets("4;5:6;7").unwrap(), Targets { normal: "4,5".into(), critical: "6,7".into() });
        assert_eq!(targets("0").unwrap(), Targets { normal: "0".into(), critical: "0".into() });
        assert_eq!(targets("3").unwrap(), Targets { normal: "3".into(), critical: "0".into() });
    }

    #[test]
    fn a_target_that_is_not_a_number_is_zero_as_in_the_reference() {
        assert_eq!(list("2,2"), "0");
        assert_eq!(list("1;x"), "1,0");
        assert_eq!(list(""), "0");
    }

    #[test]
    fn flags_are_true_only_when_the_text_says_true() {
        assert!(boolean("true"));
        assert!(boolean(" TRUE"));
        assert!(!boolean("true'"));
        assert!(!boolean("0"));
    }

    #[test]
    fn empty_ap_is_the_reference_default_six() {
        let lvl = level("-1", "-1", "", 0, 0, "-", NONE);
        let store = store_of(&table_sql(9008, "-1", "0,0,0", [&lvl, &lvl, &lvl, &lvl, ABSENT, ABSENT], "0", 0));
        let files = convert(&store).unwrap();
        assert_eq!(files.feiticos.lines().next(), Some("9008:1:6:0:0:0:-"));
    }

    #[test]
    fn a_level_the_reference_cannot_read_is_an_expected_skip_not_an_error() {
        // A text with too few fields, and a text whose minimum range is not a number: the reference leaves both empty.
        let short = "-1,-1,1,0,0,20,50,false,false,false,false,0,0,0,0,-,5,0,true".to_string();
        let ranged = level("-1", "-1", "1", 0, 0, "-", NONE).replace(",1,0,0,20,", ",1,5;2,0,20,");
        let ok = level("-1", "-1", "1", 0, 0, "-", NONE);
        let store = store_of(&table_sql(9009, "-1", "0,0,0", [&short, &ranged, &ok, &ok, ABSENT, ABSENT], "0", 0));
        let files = convert(&store).unwrap();
        assert_eq!(files.levels, 2);
        assert_eq!(files.skipped.len(), 2, "{:?}", files.skipped);
        assert!(files.skipped[0].starts_with("spell 9009 level 1:"), "{:?}", files.skipped);
        assert!(files.skipped[1].contains("minimum range"), "{:?}", files.skipped);
    }

    #[test]
    fn a_comma_inside_the_effects_shifts_the_fields_as_the_reference_reads_them() {
        // Field 16 is not read: here it holds the area's neighbour, and the text still reads, fixed by position.
        let shifted =
            "108;10;-1;-1;0;0;0d0+10,-1, 3, 0, 0, 0, 100, false, false, false, false, 0, 4, 0, 0, Xb, 8,1, 0, true";
        let ok = level("-1", "-1", "1", 0, 0, "-", NONE);
        let store = store_of(&table_sql(9011, "-1", "0,0,0", [shifted, &ok, &ok, &ok, ABSENT, ABSENT], "0", 0));
        let files = convert(&store).unwrap();
        assert_eq!(files.levels, 4);
        assert!(files.skipped.is_empty(), "{:?}", files.skipped);
        assert_eq!(files.niveis.lines().next(), Some("9011:1:0"));
        assert!(files.feiticos.starts_with("9011:1:3:0:0:0:108,10,-1,-1,0,0,0d0+10\n"), "{}", files.feiticos);
    }

    #[test]
    fn a_bad_effect_is_an_error_that_names_the_spell_and_the_level() {
        let bad = level("100;2;6;0", "-1", "1", 1, 1, "Pa", NONE);
        let ok = level("-1", "-1", "1", 0, 0, "-", NONE);
        let store = store_of(&table_sql(9002, "-1", "0,0,0", [&bad, &ok, &ok, &ok, ABSENT, ABSENT], "0", 0));
        let errors = convert(&store).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("spell 9002 level 1:"), "{}", errors[0]);
        assert!(errors[0].contains("expected 6 or 7"), "{}", errors[0]);
    }

    #[test]
    fn an_ap_that_is_not_a_number_is_six_as_in_the_reference() {
        let odd = level("-1", "-1", "97;31;50", 0, 0, "-", NONE);
        let ok = level("-1", "-1", "1", 0, 0, "-", NONE);
        let store = store_of(&table_sql(9013, "-1", "0,0,0", [&odd, &ok, &ok, &ok, ABSENT, ABSENT], "0", 0));
        let files = convert(&store).unwrap();
        assert_eq!(files.feiticos.lines().next(), Some("9013:1:6:0:0:0:-"));
    }

    #[test]
    fn absent_levels_five_and_six_are_skipped_but_an_absent_first_level_is_an_error() {
        let lvl = level("-1", "-1", "1", 0, 0, "-", NONE);
        let store = store_of(&table_sql(9003, "-1", "0,0,0", [&lvl, &lvl, &lvl, &lvl, ABSENT, ABSENT], "0", 0));
        assert_eq!(convert(&store).unwrap().levels, 4);

        let store = store_of(&table_sql(9004, "-1", "0,0,0", [ABSENT, &lvl, &lvl, &lvl, &lvl, &lvl], "0", 0));
        let errors = convert(&store).unwrap_err();
        assert!(errors.iter().any(|e| e == "spell 9004 level 1 is absent, but levels 1 to 4 must exist"), "{errors:?}");
    }

    #[test]
    fn duplicate_spell_ids_and_bad_types_are_reported() {
        let lvl = level("-1", "-1", "1", 0, 0, "-", NONE);
        let mut sql = table_sql(9005, "-1", "0,0,0", [&lvl, &lvl, &lvl, &lvl, ABSENT, ABSENT], "0", 0);
        sql.push_str(&format!(
            "INSERT INTO `sorts` VALUES (9005, 'outro', -1, '0,0,0', '{lvl}', '{lvl}', '{lvl}', '{lvl}', '-1', '-1', '0', 0, '', '');\n"
        ));
        let errors = convert(&store_of(&sql)).unwrap_err();
        assert!(errors.iter().any(|e| e == "spell 9005 appears twice"), "{errors:?}");

        let store = store_of(&table_sql(9006, "-1", "0,0,0", [&lvl, &lvl, &lvl, &lvl, ABSENT, ABSENT], "0", 300));
        let errors = convert(&store).unwrap_err();
        assert!(errors.iter().any(|e| e == "spell 9006: type 300 is not 0 to 255"), "{errors:?}");
    }

    #[test]
    fn state_lists_are_dash_or_numbers() {
        assert_eq!(state_list("").unwrap(), "-");
        assert_eq!(state_list(" 31, 32 ").unwrap(), "31,32");
        assert!(state_list("x").unwrap_err().contains("not a number"));
    }

    #[test]
    fn missing_table_is_an_error() {
        let errors = convert(&Store::new(&[SPELL_TABLE])).unwrap_err();
        assert!(errors[0].contains("missing"), "{errors:?}");
    }
}
