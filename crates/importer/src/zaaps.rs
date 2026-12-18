//! Zaap table (spec 46, section 11): the maps that have a zaap, with the cell of the zaap, the coordinates of the map and
//! its super area, written as `zaaps.txt`. The cell and the coordinates come from the map scripts (the map's zaap cell
//! and the arguments of its creation call); the super area comes from the sub-area and area tables of the login dump.
//! A map without a zaap cell, or with a cell below zero, has no zaap and is not written.
use crate::groups::MAP_CALL;
use crate::scripts::{Script, Value};
use crate::store::{Store, Table};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The table of the sub areas of the login dump: `id` and `area` (the area a sub area belongs to).
pub const SUB_AREA_TABLE: &str = "world_base_sub_areas";
/// The table of the areas of the login dump: `id` and `superarea`.
pub const AREA_TABLE: &str = "world_base_areas";

/// The table of the zaapi (the small zaaps inside the two cities) of the game dump: `mapid` and `align`.
pub const ZAAPI_TABLE: &str = "zaapi";

/// The field of a map that gives its zaap cell.
const ZAAP_FIELD: &str = "zaapCell";

/// Positions of the arguments of the map creation call.
const X_ARG: usize = 6;
const Y_ARG: usize = 7;
const SUB_AREA_ARG: usize = 8;

/// The text of `zaaps.txt`, how many zaaps it has, and what was left out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ZaapFiles {
    pub text: String,
    pub zaaps: usize,
    pub warnings: Vec<String>,
}

/// One zaap, as the file gives it: the map, the cell, the coordinates and the super area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Zaap {
    map: i64,
    cell: i64,
    x: i64,
    y: i64,
    super_area: i64,
}

/// Writes the zaaps of the maps from the scripts, with the super areas of the dump. A missing table, a map that is
/// given twice, or no map at all refuses the whole file; a map that does not read is left out and reported.
pub fn convert(script: &Script, store: &Store) -> Result<ZaapFiles, Vec<String>> {
    let subs = table(store, SUB_AREA_TABLE)?;
    let areas = table(store, AREA_TABLE)?;
    let sub_to_area = pairs(subs, SUB_AREA_TABLE, "id", "area")?;
    let area_to_super = pairs(areas, AREA_TABLE, "id", "superarea")?;

    let built: Vec<_> = script.built(MAP_CALL).collect();
    if built.is_empty() {
        return Err(vec![format!("no {MAP_CALL} call in the map scripts")]);
    }
    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    let mut out = ZaapFiles::default();
    let mut zaaps: BTreeMap<i64, Zaap> = BTreeMap::new();
    for call in built {
        let Some(map) = call.call.args.first().and_then(Value::as_int) else {
            errors.push(format!("a {MAP_CALL} call has no whole number id"));
            continue;
        };
        if !seen.insert(map) {
            errors.push(format!("map {map} appears twice"));
            continue;
        }
        let Some(cell_value) = call.fields.get(ZAAP_FIELD) else { continue };
        let Some(cell) = cell_value.as_int() else {
            out.warnings.push(format!("map {map}: {ZAAP_FIELD} is not a whole number: left out"));
            continue;
        };
        if cell < 0 {
            continue;
        }
        match zaap_of(map, cell, &call.call.args, &sub_to_area, &area_to_super) {
            Ok(zaap) => {
                zaaps.insert(map, zaap);
            }
            Err(message) => out.warnings.push(format!("map {map}: {message}: left out")),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    for zaap in zaaps.values() {
        out.text.push_str(&format!("{}:{}:{}:{}:{}\n", zaap.map, zaap.cell, zaap.x, zaap.y, zaap.super_area));
    }
    out.zaaps = zaaps.len();
    Ok(out)
}

/// The text of `zaapi.txt` (`map:alignment`, in map order) and how many lines it has. A missing table or a map given
/// twice refuses the file.
pub fn convert_zaapi(store: &Store) -> Result<(String, usize), Vec<String>> {
    let table = table(store, ZAAPI_TABLE)?;
    let map = table.column(ZAAPI_TABLE, "mapid").map_err(|e| vec![e])?;
    let align = table.column(ZAAPI_TABLE, "align").map_err(|e| vec![e])?;
    let mut rows: BTreeMap<i64, i64> = BTreeMap::new();
    let mut errors = Vec::new();
    for row in &table.rows {
        let (Some(m), Some(a)) = (row[map].as_int(), row[align].as_int()) else {
            errors.push(format!("{ZAAPI_TABLE}: a row has no whole numbers"));
            continue;
        };
        if rows.insert(m, a).is_some() {
            errors.push(format!("{ZAAPI_TABLE}: map {m} appears twice"));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let text: String = rows.iter().map(|(m, a)| format!("{m}:{a}\n")).collect();
    Ok((text, rows.len()))
}

/// The zaap of one map, from its creation arguments and the sub-area and area tables. Any missing piece is an error
/// that names it.
fn zaap_of(
    map: i64,
    cell: i64,
    args: &[Value],
    sub_to_area: &HashMap<i64, i64>,
    area_to_super: &HashMap<i64, i64>,
) -> Result<Zaap, String> {
    let number = |index: usize, name: &str| {
        args.get(index).and_then(Value::as_int).ok_or_else(|| format!("{name} is not a whole number"))
    };
    let x = number(X_ARG, "x")?;
    let y = number(Y_ARG, "y")?;
    let sub = number(SUB_AREA_ARG, "sub area")?;
    let area = sub_to_area.get(&sub).ok_or_else(|| format!("sub area {sub} has no area"))?;
    let super_area = area_to_super.get(area).ok_or_else(|| format!("area {area} has no super area"))?;
    Ok(Zaap { map, cell, x, y, super_area: *super_area })
}

fn table<'a>(store: &'a Store, name: &str) -> Result<&'a Table, Vec<String>> {
    store.table(name).ok_or_else(|| vec![format!("the dump has no table {name}, so the zaaps cannot be written")])
}

/// Reads two whole-number columns of a table, by row, into a map from the first to the second. A row whose value is
/// not a number is left out (the sub areas and areas of the game have all numbers).
fn pairs(table: &Table, name: &str, key: &str, value: &str) -> Result<HashMap<i64, i64>, Vec<String>> {
    let k = table.column(name, key).map_err(|e| vec![e])?;
    let v = table.column(name, value).map_err(|e| vec![e])?;
    Ok(table.rows.iter().filter_map(|row| Some((row[k].as_int()?, row[v].as_int()?))).collect())
}

/// The field of a map that holds its capabilities, and the bit of it that forbids merchants.
const CAPABILITIES_FIELD: &str = "capabilities";
const NO_MERCHANT_BIT: i64 = 128;

/// The maps whose script forbids merchants (the `capabilities` bit 128), one map number per line in map order, and how
/// many there are. A map whose capabilities are not a whole number is left out.
pub fn no_merchant_maps(script: &Script) -> (String, usize) {
    let mut maps: Vec<i64> = script
        .built(MAP_CALL)
        .filter_map(|b| {
            let map = b.call.args.first().and_then(Value::as_int)?;
            let caps = b.fields.get(CAPABILITIES_FIELD).and_then(Value::as_int)?;
            (caps & NO_MERCHANT_BIT != 0).then_some(map)
        })
        .collect();
    maps.sort_unstable();
    maps.dedup();
    let text = maps.iter().map(|m| format!("{m}\n")).collect();
    (text, maps.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::Script;
    use crate::sql::Reader;

    const TABLES: &[&str] = &[SUB_AREA_TABLE, AREA_TABLE];

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(TABLES);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        store
    }

    /// Synthetic sub areas (id, area) and areas (id, super area): sub 10 is in area 1, area 1 in super area 3.
    const SQL: &str = "CREATE TABLE `world_base_sub_areas` (`id` int, `area` int, `name` text);
        INSERT INTO `world_base_sub_areas` VALUES (10, 1, 'a');
        INSERT INTO `world_base_sub_areas` VALUES (11, 2, 'b');
        CREATE TABLE `world_base_areas` (`id` int, `superarea` int, `name` text);
        INSERT INTO `world_base_areas` VALUES (1, 3, 'x');
        INSERT INTO `world_base_areas` VALUES (2, 4, 'y');";

    fn script_of(source: &str) -> Script {
        let mut script = Script::new();
        script.run(source).expect("runs");
        script
    }

    fn map_file(id: u32, sub: u32, x: i32, y: i32, extra: &str) -> String {
        format!("local map = MapDef({id}, 'd', 'k', 'c', 15, 17, {x}, {y}, {sub})\n{extra}\n")
    }

    #[test]
    fn the_zaapi_table_is_written_as_map_and_alignment_in_map_order() {
        let mut store = Store::new(&[ZAAPI_TABLE]);
        let sql = "CREATE TABLE `zaapi` (`mapid` int, `align` int);
            INSERT INTO `zaapi` VALUES (4549, 2);
            INSERT INTO `zaapi` VALUES (2214, 1);";
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        assert_eq!(convert_zaapi(&store), Ok(("2214:1\n4549:2\n".to_owned(), 2)));
        assert!(convert_zaapi(&Store::new(&[])).is_err(), "no table, no file");
    }

    #[test]
    fn a_zaap_map_gives_its_cell_coordinates_and_super_area() {
        let source = format!("{}{}", map_file(1001, 10, -3, 5, "map.zaapCell = 282"), map_file(1002, 10, 4, 4, ""));
        let out = convert(&script_of(&source), &store_of(SQL)).expect("converts");
        assert_eq!(out.text, "1001:282:-3:5:3\n");
        assert_eq!(out.zaaps, 1);
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    }

    #[test]
    fn the_capabilities_bit_128_forbids_merchants_and_the_maps_come_in_order() {
        let source = format!(
            "{}{}{}",
            map_file(3000, 10, 0, 0, "map.capabilities = 130"),
            map_file(1500, 10, 0, 0, "map.capabilities = 128"),
            map_file(2000, 10, 0, 0, "map.capabilities = 46")
        );
        assert_eq!(no_merchant_maps(&script_of(&source)), ("1500\n3000\n".to_owned(), 2));
        assert_eq!(no_merchant_maps(&script_of(&map_file(1, 10, 0, 0, ""))), (String::new(), 0));
    }

    #[test]
    fn a_cell_below_zero_or_no_cell_is_no_zaap() {
        let source = format!(
            "{}{}",
            map_file(1001, 10, 0, 0, "map.zaapCell = -1"),
            map_file(1002, 11, 1, 1, "map.zaapCell = 5")
        );
        let out = convert(&script_of(&source), &store_of(SQL)).expect("converts");
        assert_eq!(out.text, "1002:5:1:1:4\n");
        assert!(out.warnings.is_empty());
    }

    #[test]
    fn the_lines_are_in_map_order() {
        let source =
            format!("{}{}", map_file(2000, 10, 0, 0, "map.zaapCell = 7"), map_file(1500, 11, 2, 2, "map.zaapCell = 9"));
        let out = convert(&script_of(&source), &store_of(SQL)).expect("converts");
        assert_eq!(out.text, "1500:9:2:2:4\n2000:7:0:0:3\n");
    }

    #[test]
    fn a_sub_area_without_an_area_leaves_the_map_out_with_a_warning() {
        let source = map_file(1001, 99, 0, 0, "map.zaapCell = 3");
        let out = convert(&script_of(&source), &store_of(SQL)).expect("converts");
        assert_eq!(out.text, "");
        assert_eq!(out.zaaps, 0);
        assert!(out.warnings.iter().any(|w| w.contains("map 1001") && w.contains("sub area 99")), "{:?}", out.warnings);
    }

    #[test]
    fn a_zaap_cell_that_is_not_a_number_leaves_the_map_out() {
        let source = map_file(1001, 10, 0, 0, "map.zaapCell = 'x'");
        let out = convert(&script_of(&source), &store_of(SQL)).expect("converts");
        assert_eq!(out.text, "");
        assert!(out.warnings.iter().any(|w| w.contains("zaapCell is not a whole number")));
    }

    #[test]
    fn a_map_given_twice_refuses_the_file() {
        let source =
            format!("{}{}", map_file(1001, 10, 0, 0, "map.zaapCell = 3"), map_file(1001, 10, 0, 0, "map.zaapCell = 4"));
        let errors = convert(&script_of(&source), &store_of(SQL)).expect_err("refused");
        assert!(errors.iter().any(|e| e.contains("1001") && e.contains("twice")));
    }

    #[test]
    fn no_map_call_refuses_the_file_and_a_missing_table_too() {
        assert!(convert(&script_of("local x = 1\n"), &store_of(SQL)).is_err());
        let only_areas = store_of("CREATE TABLE `world_base_areas` (`id` int, `superarea` int); INSERT INTO `world_base_areas` VALUES (1, 3);");
        let source = map_file(1001, 10, 0, 0, "map.zaapCell = 3");
        assert!(convert(&script_of(&source), &only_areas).is_err());
    }

    #[test]
    fn maps_without_zaaps_give_an_empty_file_not_an_error() {
        let source = map_file(1001, 10, 0, 0, "");
        let out = convert(&script_of(&source), &store_of(SQL)).expect("converts");
        assert_eq!(out.text, "");
        assert_eq!(out.zaaps, 0);
    }
}
