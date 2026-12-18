//! The twelve data tables the importer did not write yet (spec 46 §30): bandits, fight challenges, end-of-fight
//! actions, extra monsters, full morphs, the two heroic group tables, object actions, fight-place schemas, the
//! tutorial steps, and the two market tables. Names from the dump are not written. A row that does not read is left
//! out and reported. A missing table or column refuses that file.

use crate::sql::Value;
use crate::store::{Store, Table};

pub const BANDITS: &str = "bandits";
pub const CHALLENGES: &str = "challenge";
pub const END_FIGHTS: &str = "endfight_action";
pub const EXTRAS: &str = "extra_monster";
pub const MORPHS: &str = "full_morphs";
pub const HEROIC: &str = "heroic_mobs_groups";
pub const HEROIC_FIXED: &str = "heroic_mobs_groups_fix";
pub const OBJECT_ACTIONS: &str = "objectsactions";
pub const SCHEMAS: &str = "schemafights";
pub const TUTORIALS: &str = "tutoriel";
pub const MARKETS: &str = "hdvs";
pub const MARKET_ITEMS: &str = "hdvs_items";
/// The map table of the dump: only its position column is read (spec 46 §31).
pub const MAPS: &str = "maps";
/// The subarea tables: the area and the neighbours of each subarea (login dump) and its side and whether it can be
/// conquered (game dump), for the conquest (spec 41 §28).
pub const SUB_AREAS: &str = "world_base_sub_areas";
pub const SUB_AREA_DATA: &str = "subarea_data";

/// Every table this module reads, in the order the files are written.
pub const TABLES: &[&str] = &[
    BANDITS,
    CHALLENGES,
    END_FIGHTS,
    EXTRAS,
    MORPHS,
    HEROIC,
    HEROIC_FIXED,
    OBJECT_ACTIONS,
    SCHEMAS,
    TUTORIALS,
    MARKETS,
    MARKET_ITEMS,
    MAPS,
    SUB_AREAS,
    SUB_AREA_DATA,
];

/// One written file: its text, how many lines, and the rows left out.
pub struct FileOut {
    pub text: String,
    pub lines: usize,
    pub warnings: Vec<String>,
}

fn table<'a>(store: &'a Store, name: &str) -> Result<&'a Table, Vec<String>> {
    store.table(name).ok_or_else(|| vec![format!("the dump has no table {name}")])
}

fn columns(table: &Table, name: &str, wanted: &[&str]) -> Result<Vec<usize>, Vec<String>> {
    wanted.iter().map(|column| table.column(name, column).map_err(|e| vec![e])).collect()
}

fn text_of(value: &Value) -> String {
    value.to_text().unwrap_or_default()
}

fn whole(value: &Value) -> Option<i64> {
    match value {
        Value::Int(n) => Some(*n),
        Value::Real(r) if r.fract() == 0.0 && r.is_finite() => Some(*r as i64),
        Value::Text(s) => s.trim().parse().ok(),
        Value::Null | Value::Real(_) => None,
    }
}

/// Comma-separated integers, or empty. Anything else is refused. Empty items at the end are dropped, as the reference's
/// split drops them (`8,71,` is `8,71`).
fn id_list(raw: &str) -> Option<String> {
    let raw = raw.trim_end_matches(',');
    if raw.is_empty() {
        return Some(String::new());
    }
    let mut ids = Vec::new();
    for part in raw.split(',') {
        let part = part.trim();
        if part.parse::<i64>().is_err() {
            return None;
        }
        ids.push(part.to_string());
    }
    Some(ids.join(","))
}

fn plain(raw: &str, allowed: impl Fn(char) -> bool) -> bool {
    !raw.contains(':') && !raw.contains('\n') && raw.chars().all(allowed)
}

/// `mobs:maps:time`. Monster and map lists are comma-separated numbers. The time is the last pop, in milliseconds.
pub fn bandits(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, BANDITS)?;
    let at = columns(table, BANDITS, &["mobs", "maps", "time"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    for row in &table.rows {
        let (Some(mobs), Some(maps), Some(time)) =
            (id_list(&text_of(&row[at[0]])), id_list(&text_of(&row[at[1]])), whole(&row[at[2]]))
        else {
            out.warnings.push(format!("{BANDITS}: a row does not read, left out"));
            continue;
        };
        out.text.push_str(&format!("{mobs}:{maps}:{time}\n"));
        out.lines += 1;
    }
    Ok(out)
}

/// `id:xp:drop:per_monster:conditions`. The name column is not written. The first row of an id is kept.
pub fn challenges(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, CHALLENGES)?;
    let at = columns(table, CHALLENGES, &["id", "gainXp", "gainDrop", "gainParMob", "conditions"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    let mut seen = std::collections::HashSet::new();
    for row in &table.rows {
        let nums: Option<Vec<i64>> = at.iter().map(|i| whole(&row[*i])).collect();
        let Some(nums) = nums else {
            out.warnings.push(format!("{CHALLENGES}: a row does not read, left out"));
            continue;
        };
        if nums[0] <= 0 {
            out.warnings.push(format!("{CHALLENGES}: id {} is out of range, left out", nums[0]));
            continue;
        }
        if !seen.insert(nums[0]) {
            out.warnings.push(format!("{CHALLENGES}: id {} given twice, the first one is kept", nums[0]));
            continue;
        }
        out.text.push_str(&format!("{}:{}:{}:{}:{}\n", nums[0], nums[1], nums[2], nums[3], nums[4]));
        out.lines += 1;
    }
    Ok(out)
}

/// `map:fight_type:action:args:condition`. `args` and the condition stay as text when they have no `:`.
pub fn end_fights(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, END_FIGHTS)?;
    let at = columns(table, END_FIGHTS, &["map", "fighttype", "action", "args", "cond"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    for row in &table.rows {
        let (Some(map), Some(kind), Some(action)) = (whole(&row[at[0]]), whole(&row[at[1]]), whole(&row[at[2]])) else {
            out.warnings.push(format!("{END_FIGHTS}: a row does not read, left out"));
            continue;
        };
        let args = text_of(&row[at[3]]);
        let cond = text_of(&row[at[4]]);
        if map < 0 || !plain(&args, |_| true) || !plain(&cond, |_| true) {
            out.warnings.push(format!("{END_FIGHTS}: map {map} has a field that does not read, left out"));
            continue;
        }
        out.text.push_str(&format!("{map}:{kind}:{action}:{args}:{cond}\n"));
        out.lines += 1;
    }
    Ok(out)
}

/// `monster:super_areas:sub_areas:chance`. The name is not written. Areas are comma-separated numbers, or empty.
/// Chance `-1` means the row names no chance of its own.
pub fn extras(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, EXTRAS)?;
    let at = columns(table, EXTRAS, &["idMob", "superArea", "subArea", "chances"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    for row in &table.rows {
        let (Some(id), Some(super_area), Some(sub_area), Some(chance)) =
            (whole(&row[at[0]]), id_list(&text_of(&row[at[1]])), id_list(&text_of(&row[at[2]])), whole(&row[at[3]]))
        else {
            out.warnings.push(format!("{EXTRAS}: a row does not read, left out"));
            continue;
        };
        if id <= 0 {
            out.warnings.push(format!("{EXTRAS}: monster {id} is out of range, left out"));
            continue;
        }
        out.text.push_str(&format!("{id}:{super_area}:{sub_area}:{chance}\n"));
        out.lines += 1;
    }
    Ok(out)
}

/// `id:gfx:spells:args`. The name is not written. `args` of `0` means the morph has no stat list.
pub fn morphs(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, MORPHS)?;
    let at = columns(table, MORPHS, &["id", "gfxId", "spells", "args"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    let mut seen = std::collections::HashSet::new();
    let spell_ok = |c: char| c.is_ascii_alphanumeric() || matches!(c, ',' | ';' | '@');
    for row in &table.rows {
        let (Some(id), Some(gfx)) = (whole(&row[at[0]]), whole(&row[at[1]])) else {
            out.warnings.push(format!("{MORPHS}: a row does not read, left out"));
            continue;
        };
        // The dump keeps a line break or a space at the end of some texts; the reference never looks at the end.
        let spells = text_of(&row[at[2]]).trim().to_string();
        let args = text_of(&row[at[3]]).trim().to_string();
        if id <= 0 || !plain(&spells, spell_ok) || !plain(&args, spell_ok) {
            out.warnings.push(format!("{MORPHS}: id {id} has a field that does not read, left out"));
            continue;
        }
        if !seen.insert(id) {
            out.warnings.push(format!("{MORPHS}: id {id} given twice, the first one is kept"));
            continue;
        }
        out.text.push_str(&format!("{id}:{gfx}:{spells}:{args}\n"));
        out.lines += 1;
    }
    Ok(out)
}

fn heroic_group(raw: &str) -> Option<String> {
    if raw.is_empty() {
        return Some(String::new());
    }
    for member in raw.split(';') {
        let parts: Vec<&str> = member.split(',').collect();
        if parts.len() != 3 || parts.iter().any(|p| p.parse::<i64>().is_err()) {
            return None;
        }
    }
    Some(raw.to_string())
}

/// `id:map:cell:group:objects:stars`. `group` is `monster,level,level` parts separated by `;`.
pub fn heroic(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, HEROIC)?;
    let at = columns(table, HEROIC, &["id", "map", "cell", "group", "objects", "stars"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    for row in &table.rows {
        let (Some(id), Some(map), Some(cell), Some(group), Some(objects), Some(stars)) = (
            whole(&row[at[0]]),
            whole(&row[at[1]]),
            whole(&row[at[2]]),
            heroic_group(&text_of(&row[at[3]])),
            id_list(&text_of(&row[at[4]])),
            whole(&row[at[5]]),
        ) else {
            out.warnings.push(format!("{HEROIC}: a row does not read, left out"));
            continue;
        };
        if map < 0 || cell < 0 {
            out.warnings.push(format!("{HEROIC}: id {id} is out of range, left out"));
            continue;
        }
        out.text.push_str(&format!("{id}:{map}:{cell}:{group}:{objects}:{stars}\n"));
        out.lines += 1;
    }
    Ok(out)
}

/// `map:cell:group:objects`. Same group text as the live heroic groups. This table has no stars column.
pub fn heroic_fixed(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, HEROIC_FIXED)?;
    let at = columns(table, HEROIC_FIXED, &["map", "cell", "group", "objects"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    for row in &table.rows {
        let (Some(map), Some(cell), Some(group), Some(objects)) = (
            whole(&row[at[0]]),
            whole(&row[at[1]]),
            heroic_group(&text_of(&row[at[2]])),
            id_list(&text_of(&row[at[3]])),
        ) else {
            out.warnings.push(format!("{HEROIC_FIXED}: a row does not read, left out"));
            continue;
        };
        if map < 0 || cell < 0 {
            out.warnings.push(format!("{HEROIC_FIXED}: map {map} is out of range, left out"));
            continue;
        }
        out.text.push_str(&format!("{map}:{cell}:{group}:{objects}\n"));
        out.lines += 1;
    }
    Ok(out)
}

/// `template:type:args`. Several rows of one template are all written, in dump order. `args` may contain `:`.
pub fn object_actions(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, OBJECT_ACTIONS)?;
    let at = columns(table, OBJECT_ACTIONS, &["template", "type", "args"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    for row in &table.rows {
        let Some(template) = whole(&row[at[0]]) else {
            out.warnings.push(format!("{OBJECT_ACTIONS}: a row does not read, left out"));
            continue;
        };
        let kind = text_of(&row[at[1]]);
        // A line break left at the end of the arguments is dropped. The type `-1` is the reference's empty effect.
        let args = text_of(&row[at[2]]).trim_end().to_string();
        if template <= 0
            || kind.is_empty()
            || !plain(&kind, |c| c.is_ascii_digit() || matches!(c, ';' | '-'))
            || args.contains('\n')
        {
            out.warnings.push(format!("{OBJECT_ACTIONS}: template {template} does not read, left out"));
            continue;
        }
        out.text.push_str(&format!("{template}:{kind}:{args}\n"));
        out.lines += 1;
    }
    Ok(out)
}

/// `id:places`. `places` is the cell code of each team, teams separated by `|` (the same alphabet as a path cell).
pub fn schemas(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, SCHEMAS)?;
    let at = columns(table, SCHEMAS, &["id", "places"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    let mut seen = std::collections::HashSet::new();
    for row in &table.rows {
        let Some(id) = whole(&row[at[0]]) else {
            out.warnings.push(format!("{SCHEMAS}: a row does not read, left out"));
            continue;
        };
        let places = text_of(&row[at[1]]).trim().to_string();
        let ok = places
            .split('|')
            .all(|team| team.is_empty() || (team.chars().count() % 2 == 0 && team.chars().all(path_symbol)));
        if id <= 0 || !ok {
            out.warnings.push(format!("{SCHEMAS}: id {id} has a place code that does not read, left out"));
            continue;
        }
        if !seen.insert(id) {
            out.warnings.push(format!("{SCHEMAS}: id {id} given twice, the first one is kept"));
            continue;
        }
        out.text.push_str(&format!("{id}:{places}\n"));
        out.lines += 1;
    }
    Ok(out)
}

fn path_symbol(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// `id:start:reward1:reward2:reward3:reward4:end`. The name is not written. A step field is numbers with `,` `@` `;`.
pub fn tutorials(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, TUTORIALS)?;
    let at = columns(table, TUTORIALS, &["id", "start", "reward1", "reward2", "reward3", "reward4", "end"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    let mut seen = std::collections::HashSet::new();
    let step_ok = |c: char| c.is_ascii_digit() || matches!(c, ',' | '@' | ';');
    for row in &table.rows {
        let Some(id) = whole(&row[at[0]]) else {
            out.warnings.push(format!("{TUTORIALS}: a row does not read, left out"));
            continue;
        };
        let steps: Vec<String> = (1..7).map(|i| text_of(&row[at[i]])).collect();
        if id <= 0 || steps.iter().any(|s| !plain(s, step_ok)) {
            out.warnings.push(format!("{TUTORIALS}: id {id} has a field that does not read, left out"));
            continue;
        }
        if !seen.insert(id) {
            out.warnings.push(format!("{TUTORIALS}: id {id} given twice, the first one is kept"));
            continue;
        }
        out.text
            .push_str(&format!("{id}:{}:{}:{}:{}:{}:{}\n", steps[0], steps[1], steps[2], steps[3], steps[4], steps[5]));
        out.lines += 1;
    }
    Ok(out)
}

/// `map:categories:tax:level:listings:hours`, the market file the server already reads. The first row of a map is kept.
pub fn markets(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, MARKETS)?;
    let at = columns(table, MARKETS, &["map", "categories", "sellTaxe", "lvlMax", "accountItem", "sellTime"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    let mut seen = std::collections::HashSet::new();
    for row in &table.rows {
        let (Some(map), Some(categories), Some(level), Some(listings), Some(hours)) = (
            whole(&row[at[0]]),
            id_list(&text_of(&row[at[1]])),
            whole(&row[at[3]]),
            whole(&row[at[4]]),
            whole(&row[at[5]]),
        ) else {
            out.warnings.push(format!("{MARKETS}: a row does not read, left out"));
            continue;
        };
        let Some(tax) = tax_text(&row[at[2]]) else {
            out.warnings.push(format!("{MARKETS}: map {map} has a tax that does not read, left out"));
            continue;
        };
        if map < 0 || categories.is_empty() || !seen.insert(map) {
            out.warnings.push(format!("{MARKETS}: map {map} is out of range or given twice, left out"));
            continue;
        }
        out.text.push_str(&format!("{map}:{categories}:{tax}:{level}:{listings}:{hours}\n"));
        out.lines += 1;
    }
    Ok(out)
}

fn tax_text(value: &Value) -> Option<String> {
    let n = match value {
        Value::Int(n) => *n as f64,
        Value::Real(r) => *r,
        Value::Text(s) => s.trim().parse().ok()?,
        Value::Null => return None,
    };
    if !n.is_finite() || n < 0.0 {
        return None;
    }
    if n.fract() == 0.0 {
        Some((n as i64).to_string())
    } else {
        Some(n.to_string())
    }
}

/// `id:map:owner:price:count:item:date`. A saved listing of the market. The date is the last field and may contain `:`.
pub fn market_items(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, MARKET_ITEMS)?;
    let at = columns(table, MARKET_ITEMS, &["id", "map", "ownerGuid", "price", "count", "itemID", "sellDate"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    let mut seen = std::collections::HashSet::new();
    for row in &table.rows {
        let (Some(id), Some(map), Some(owner), Some(price), Some(count), Some(item)) = (
            whole(&row[at[0]]),
            whole(&row[at[1]]),
            whole(&row[at[2]]),
            whole(&row[at[3]]),
            whole(&row[at[4]]),
            whole(&row[at[5]]),
        ) else {
            out.warnings.push(format!("{MARKET_ITEMS}: a row does not read, left out"));
            continue;
        };
        let date = text_of(&row[at[6]]);
        if id <= 0 || map < 0 || price < 0 || count <= 0 || item <= 0 || date.contains('\n') {
            out.warnings.push(format!("{MARKET_ITEMS}: id {id} is out of range, left out"));
            continue;
        }
        if !seen.insert(id) {
            out.warnings.push(format!("{MARKET_ITEMS}: id {id} given twice, the first one is kept"));
            continue;
        }
        out.text.push_str(&format!("{id}:{map}:{owner}:{price}:{count}:{item}:{date}\n"));
        out.lines += 1;
    }
    Ok(out)
}

/// `map:x:y:subarea`, the position of each map on the world grid and its subarea (spec 46 §31). The dump keeps both in the
/// `mappos` column of `maps` as `x,y,subarea`. The first row of a map is kept; a row whose position does not read is left
/// out. A subarea of 0 means the map has none.
pub fn map_positions(store: &Store) -> Result<FileOut, Vec<String>> {
    let table = table(store, MAPS)?;
    let at = columns(table, MAPS, &["id", "mappos"])?;
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    let mut seen = std::collections::HashSet::new();
    for row in &table.rows {
        let Some(map) = whole(&row[at[0]]).filter(|m| *m >= 0) else {
            out.warnings.push(format!("{MAPS}: a row has a map number that does not read, left out"));
            continue;
        };
        let text = text_of(&row[at[1]]);
        let parts: Vec<Option<i64>> = text.split(',').map(|p| p.trim().parse().ok()).collect();
        let [Some(x), Some(y), Some(subarea)] = parts[..] else {
            out.warnings.push(format!("{MAPS}: map {map} has a position that does not read, left out"));
            continue;
        };
        if subarea < 0 || !seen.insert(map) {
            out.warnings.push(format!("{MAPS}: map {map} has a negative subarea or is given twice, left out"));
            continue;
        }
        out.text.push_str(&format!("{map}:{x}:{y}:{subarea}\n"));
        out.lines += 1;
    }
    Ok(out)
}

/// `subarea:area:conquerable:side:neighbours`, one line per subarea of the login dump (the first row of a subarea is kept).
/// The side and the flag come from `subarea_data` (the dump keeps `conquistable` as 0 for a conquerable one); a subarea
/// with no row there is not conquerable and has no side. The neighbours are the `nearest_sub_areas` numbers, comma
/// separated. A row that does not read is left out.
pub fn subareas(store: &Store) -> Result<FileOut, Vec<String>> {
    let base = table(store, SUB_AREAS)?;
    let at = columns(base, SUB_AREAS, &["id", "area", "nearest_sub_areas"])?;
    let data = table(store, SUB_AREA_DATA)?;
    let dat = columns(data, SUB_AREA_DATA, &["id", "alignement", "conquistable"])?;
    let mut state = std::collections::HashMap::new();
    for row in &data.rows {
        if let (Some(id), Some(side), Some(flag)) = (whole(&row[dat[0]]), whole(&row[dat[1]]), whole(&row[dat[2]])) {
            state.entry(id).or_insert((side, flag));
        }
    }
    let mut out = FileOut { text: String::new(), lines: 0, warnings: Vec::new() };
    let mut seen = std::collections::HashSet::new();
    for row in &base.rows {
        let (Some(id), Some(area)) = (whole(&row[at[0]]).filter(|i| *i >= 0), whole(&row[at[1]]).filter(|a| *a >= 0))
        else {
            out.warnings.push(format!("{SUB_AREAS}: a row has a number that does not read, left out"));
            continue;
        };
        let near = text_of(&row[at[2]]);
        let near: Vec<Option<i64>> =
            near.split(',').filter(|n| !n.trim().is_empty()).map(|n| n.trim().parse().ok()).collect();
        if near.iter().any(Option::is_none) || !seen.insert(id) {
            out.warnings.push(format!("{SUB_AREAS}: subarea {id} has bad neighbours or is given twice, left out"));
            continue;
        }
        let near: Vec<String> = near.iter().flatten().map(i64::to_string).collect();
        let (side, flag) = state.get(&id).copied().unwrap_or((0, 1));
        out.text.push_str(&format!("{id}:{area}:{}:{side}:{}\n", i32::from(flag == 0), near.join(",")));
        out.lines += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    fn store_of(sql: &str, tables: &[&str]) -> Store {
        let mut store = Store::new(tables);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(statement) = reader.next_statement().unwrap() {
            store.apply(statement).unwrap();
        }
        store
    }

    #[test]
    fn a_list_with_a_comma_at_its_end_reads_as_the_reference_splits_it() {
        let sql =
            "CREATE TABLE `extra_monster` (`idMob` int, `name` text, `superArea` text, `subArea` text, `chances` int);
            INSERT INTO `extra_monster` VALUES (2416, 'x', '', '8,71,', -1);";
        let out = extras(&store_of(sql, &[EXTRAS])).expect("converts");
        assert_eq!(out.text, "2416::8,71:-1\n");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    }

    #[test]
    fn morph_and_schema_texts_lose_the_line_break_or_space_the_dump_leaves_at_their_end() {
        let sql = "CREATE TABLE `full_morphs` (`id` int, `name` text, `gfxId` int, `spells` text, `args` text);
            INSERT INTO `full_morphs` VALUES (7, 'x', 8032, '1561;1;b,1562;1;c\r\n', '0');
            INSERT INTO `full_morphs` VALUES (12, 'x', 1313, '1525;1;b,1527;1;c ', '1@90,6,3');";
        let out = morphs(&store_of(sql, &[MORPHS])).expect("converts");
        assert_eq!(out.text, "7:8032:1561;1;b,1562;1;c:0\n12:1313:1525;1;b,1527;1;c:1@90,6,3\n");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let sql = "CREATE TABLE `schemafights` (`id` int, `places` text);
            INSERT INTO `schemafights` VALUES (34, 'cWcI|gfgt\r\n');";
        let out = schemas(&store_of(sql, &[SCHEMAS])).expect("converts");
        assert_eq!(out.text, "34:cWcI|gfgt\n");
    }

    #[test]
    fn the_empty_effect_type_and_a_line_break_in_the_arguments_are_kept() {
        let sql = "CREATE TABLE `objectsactions` (`template` int, `type` text, `args` text);
            INSERT INTO `objectsactions` VALUES (7124, '-1', 'Empty effect');
            INSERT INTO `objectsactions` VALUES (10241, '25', 'true;1;1187,100,120\r\n');";
        let out = object_actions(&store_of(sql, &[OBJECT_ACTIONS])).expect("converts");
        assert_eq!(out.text, "7124:-1:Empty effect\n10241:25:true;1;1187,100,120\n");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    }

    #[test]
    fn bandits_keep_the_monster_and_map_lists_and_leave_out_a_bad_row() {
        let sql = "CREATE TABLE `bandits` (`mobs` text, `maps` text, `time` bigint);
            INSERT INTO `bandits` VALUES ('465,466', '7411,7412', 0);
            INSERT INTO `bandits` VALUES ('nope', '1', 1);";
        let out = bandits(&store_of(sql, &[BANDITS])).expect("converts");
        assert_eq!(out.text, "465,466:7411,7412:0\n");
        assert_eq!(out.lines, 1);
        assert_eq!(out.warnings.len(), 1);
    }

    #[test]
    fn challenges_drop_the_name_and_keep_the_first_id() {
        let sql = "CREATE TABLE `challenge` (`id` int, `nom` text, `gainXp` int, `gainDrop` int, `gainParMob` int, `conditions` int);
            INSERT INTO `challenge` VALUES (1, 'unused', 40, 40, 2, 0);
            INSERT INTO `challenge` VALUES (1, 'unused', 1, 1, 1, 1);
            INSERT INTO `challenge` VALUES (2, 'unused', 10, 0, 5, 8);";
        let out = challenges(&store_of(sql, &[CHALLENGES])).expect("converts");
        assert_eq!(out.text, "1:40:40:2:0\n2:10:0:5:8\n");
        assert_eq!(out.lines, 2);
        assert_eq!(out.warnings.len(), 1);
    }

    #[test]
    fn end_fights_keep_the_action_and_leave_out_a_colon_in_the_arguments() {
        let sql = "CREATE TABLE `endfight_action` (`map` int, `fighttype` int, `action` int, `args` text, `cond` text);
            INSERT INTO `endfight_action` VALUES (325, 4, 0, '12,40', '');
            INSERT INTO `endfight_action` VALUES (326, 4, 1, 'a:b', '');";
        let out = end_fights(&store_of(sql, &[END_FIGHTS])).expect("converts");
        assert_eq!(out.text, "325:4:0:12,40:\n");
        assert_eq!(out.lines, 1);
        assert_eq!(out.warnings.len(), 1);
    }

    #[test]
    fn extra_monsters_drop_the_name_and_keep_an_empty_area_and_a_negative_chance() {
        let sql =
            "CREATE TABLE `extra_monster` (`idMob` int, `name` text, `superArea` text, `subArea` text, `chances` int);
            INSERT INTO `extra_monster` VALUES (253, 'unused', '', '4,5', -1);
            INSERT INTO `extra_monster` VALUES (254, 'unused', 'area', '', 10);";
        let out = extras(&store_of(sql, &[EXTRAS])).expect("converts");
        assert_eq!(out.text, "253::4,5:-1\n");
        assert_eq!(out.lines, 1);
        assert_eq!(out.warnings.len(), 1);
    }

    #[test]
    fn morphs_drop_the_name_and_keep_the_spell_list_and_the_stat_list() {
        let sql = "CREATE TABLE `full_morphs` (`id` int, `name` text, `gfxId` int, `spells` text, `args` text);
            INSERT INTO `full_morphs` VALUES (1, 'unused', 1700, '35;1;a,34;1;b', 'x@10,6,3,100,0,0,0,0,0,0,0,1');
            INSERT INTO `full_morphs` VALUES (1, 'unused', 1, '0', '0');
            INSERT INTO `full_morphs` VALUES (2, 'unused', -1, '', '0');";
        let out = morphs(&store_of(sql, &[MORPHS])).expect("converts");
        assert_eq!(out.text, "1:1700:35;1;a,34;1;b:x@10,6,3,100,0,0,0,0,0,0,0,1\n2:-1::0\n");
        assert_eq!(out.lines, 2);
        assert_eq!(out.warnings.len(), 1);
    }

    #[test]
    fn heroic_groups_keep_the_members_the_objects_and_the_stars() {
        let sql = "CREATE TABLE `heroic_mobs_groups` (`id` bigint, `map` int, `cell` int, `group` text, `objects` text, `stars` int);
            INSERT INTO `heroic_mobs_groups` VALUES (9, 7411, 120, '465,10,10;466,8,8', '100,101', 20);
            INSERT INTO `heroic_mobs_groups` VALUES (10, 7411, 121, 'bad', '', 0);";
        let out = heroic(&store_of(sql, &[HEROIC])).expect("converts");
        assert_eq!(out.text, "9:7411:120:465,10,10;466,8,8:100,101:20\n");
        assert_eq!(out.lines, 1);
        assert_eq!(out.warnings.len(), 1);
    }

    #[test]
    fn fixed_heroic_groups_have_no_stars_column() {
        let sql = "CREATE TABLE `heroic_mobs_groups_fix` (`map` int, `cell` int, `objects` text, `group` text);
            INSERT INTO `heroic_mobs_groups_fix` VALUES (7411, 80, '50', '465,10,10');
            INSERT INTO `heroic_mobs_groups_fix` VALUES (1, 2, '', '1,2');";
        let out = heroic_fixed(&store_of(sql, &[HEROIC_FIXED])).expect("converts");
        assert_eq!(out.text, "7411:80:465,10,10:50\n");
        assert_eq!(out.lines, 1);
        assert_eq!(out.warnings.len(), 1);
        assert!(heroic_fixed(&Store::new(&[HEROIC_FIXED])).is_err());
    }

    #[test]
    fn object_actions_keep_every_row_of_a_template_and_arguments_with_a_colon() {
        let sql = "CREATE TABLE `objectsactions` (`template` int, `type` text, `args` text);
            INSERT INTO `objectsactions` VALUES (281, '0', '900,300');
            INSERT INTO `objectsactions` VALUES (281, '2', '50');
            INSERT INTO `objectsactions` VALUES (282, 'go', '1');";
        let out = object_actions(&store_of(sql, &[OBJECT_ACTIONS])).expect("converts");
        assert_eq!(out.text, "281:0:900,300\n281:2:50\n");
        assert_eq!(out.lines, 2);
        assert_eq!(out.warnings.len(), 1);
    }

    #[test]
    fn fight_schemas_keep_a_pair_code_and_leave_out_an_odd_one() {
        let sql = "CREATE TABLE `schemafights` (`id` int, `places` text);
            INSERT INTO `schemafights` VALUES (11, 'aa|bb');
            INSERT INTO `schemafights` VALUES (12, 'abc');";
        let out = schemas(&store_of(sql, &[SCHEMAS])).expect("converts");
        assert_eq!(out.text, "11:aa|bb\n");
        assert_eq!(out.lines, 1);
        assert_eq!(out.warnings.len(), 1);
    }

    #[test]
    fn tutorials_drop_the_name_and_keep_the_six_step_fields() {
        let sql = "CREATE TABLE `tutoriel` (`id` int, `start` text, `reward1` text, `reward2` text, `reward3` text, `reward4` text, `end` text, `name` text);
            INSERT INTO `tutoriel` VALUES (21, '1@2', '', '', '', '', '3@4', 'unused');
            INSERT INTO `tutoriel` VALUES (21, '1', '', '', '', '', '', 'unused');
            INSERT INTO `tutoriel` VALUES (22, 'word', '', '', '', '', '', 'unused');";
        let out = tutorials(&store_of(sql, &[TUTORIALS])).expect("converts");
        assert_eq!(out.text, "21:1@2:::::3@4\n");
        assert_eq!(out.lines, 1);
        assert_eq!(out.warnings.len(), 2);
    }

    #[test]
    fn markets_match_the_market_file_and_keep_the_first_row_of_a_map() {
        let sql = "CREATE TABLE `hdvs` (`id` int, `map` int, `categories` text, `sellTaxe` double, `lvlMax` int, `accountItem` int, `sellTime` int);
            INSERT INTO `hdvs` VALUES (1, 4216, '1,9', 1, 200, 20, 720);
            INSERT INTO `hdvs` VALUES (2, 4216, '2', 5, 10, 1, 1);
            INSERT INTO `hdvs` VALUES (3, 4271, '12', 1.5, 35, 200, 1500);";
        let out = markets(&store_of(sql, &[MARKETS])).expect("converts");
        assert_eq!(out.text, "4216:1,9:1:200:20:720\n4271:12:1.5:35:200:1500\n");
        assert_eq!(out.lines, 2);
        assert_eq!(out.warnings.len(), 1);
    }

    #[test]
    fn market_listings_keep_the_date_as_the_last_field() {
        let sql = "CREATE TABLE `hdvs_items` (`id` int, `map` int, `ownerGuid` int, `price` int, `count` int, `sellDate` text, `itemID` int);
            INSERT INTO `hdvs_items` VALUES (4, 4216, 7, 100, 10, '12:00', 281);
            INSERT INTO `hdvs_items` VALUES (4, 1, 1, 1, 1, '0', 1);
            INSERT INTO `hdvs_items` VALUES (0, 1, 1, 1, 1, '0', 1);";
        let out = market_items(&store_of(sql, &[MARKET_ITEMS])).expect("converts");
        assert_eq!(out.text, "4:4216:7:100:10:281:12:00\n");
        assert_eq!(out.lines, 1);
        assert_eq!(out.warnings.len(), 2);
    }

    #[test]
    fn map_positions_read_x_y_and_subarea_and_leave_out_a_bad_or_repeated_row() {
        let sql = "CREATE TABLE `maps` (`id` int, `mappos` varchar(15));
            INSERT INTO `maps` VALUES (7411, '5,-3,12');
            INSERT INTO `maps` VALUES (7412, '5,-4,12');
            INSERT INTO `maps` VALUES (7411, '9,9,9');
            INSERT INTO `maps` VALUES (7413, 'x,1,2');
            INSERT INTO `maps` VALUES (7414, '0,0,0');";
        let out = map_positions(&store_of(sql, &[MAPS])).expect("converts");
        assert_eq!(out.text, "7411:5:-3:12\n7412:5:-4:12\n7414:0:0:0\n");
        assert_eq!(out.lines, 3);
        assert_eq!(out.warnings.len(), 2);
    }

    #[test]
    fn subareas_join_the_area_neighbours_side_and_conquerable_flag() {
        let sql = "CREATE TABLE `world_base_sub_areas` (`id` int, `area` int, `name` text, `nearest_sub_areas` text);
            INSERT INTO `world_base_sub_areas` VALUES (10, 1, 'a', '11,12');
            INSERT INTO `world_base_sub_areas` VALUES (11, 1, 'b', '');
            INSERT INTO `world_base_sub_areas` VALUES (12, 2, 'c', '10');
            INSERT INTO `world_base_sub_areas` VALUES (10, 9, 'dup', '');
            INSERT INTO `world_base_sub_areas` VALUES (13, 2, 'bad', '1,x');
            CREATE TABLE `subarea_data` (`id` int, `alignement` int, `conquistable` int, `prisme` int);
            INSERT INTO `subarea_data` VALUES (10, 1, 0, 0);
            INSERT INTO `subarea_data` VALUES (11, 0, 1, 0);";
        let out = subareas(&store_of(sql, &[SUB_AREAS, SUB_AREA_DATA])).expect("converts");
        assert_eq!(out.text, "10:1:1:1:11,12\n11:1:0:0:\n12:2:0:0:10\n");
        assert_eq!(out.lines, 3);
        assert_eq!(out.warnings.len(), 2);
    }
}
