//! Workshop recipes (spec 46, section 10): turns the job table and the recipe table of the dump into `receitas.txt`, the
//! file the server reads for the crafts of the workshops.
//!
//! The job table gives, for each job, the items each craft skill makes (`skill;item,item|...`). The recipe table gives,
//! for each item made, its ingredients (`model*quantity;...`). A line of the file joins the two: job, skill, item, then
//! the ingredients. A piece of the dump that does not read is left out and reported, as the game leaves it out.
use crate::sql::Value;
use crate::store::{Store, Table};
use std::collections::HashMap;

/// The table of the jobs of the dump: `id` and `crafts` (the items of each craft skill).
pub const JOBS_TABLE: &str = "jobs_data";
/// The table of the recipes of the dump: `id` (the item made) and `craft` (its ingredients).
pub const CRAFT_TABLE: &str = "crafts";

/// The text of `receitas.txt`, how many recipes it has, and what was left out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RecipeFiles {
    pub text: String,
    pub recipes: usize,
    pub warnings: Vec<String>,
}

/// Writes the recipes of the workshops from the two tables. A missing table or column refuses the whole file.
pub fn convert(store: &Store) -> Result<RecipeFiles, Vec<String>> {
    let jobs = table(store, JOBS_TABLE)?;
    let crafts = table(store, CRAFT_TABLE)?;
    let (job_id, job_crafts) = (column(jobs, JOBS_TABLE, "id")?, column(jobs, JOBS_TABLE, "crafts")?);
    let (item_id, item_craft) = (column(crafts, CRAFT_TABLE, "id")?, column(crafts, CRAFT_TABLE, "craft")?);

    let mut out = RecipeFiles::default();
    let mut ingredients: HashMap<u32, Result<Vec<(u32, u32)>, String>> = HashMap::new();
    for row in &crafts.rows {
        let Some(id) = whole(&row[item_id]).and_then(|n| u32::try_from(n).ok()) else {
            out.warnings.push(format!("{CRAFT_TABLE} has an item id that is not a number: left out"));
            continue;
        };
        let parsed = parse_ingredients(&text(&row[item_craft])).map_err(|e| format!("item {id}: {e}"));
        ingredients.insert(id, parsed);
    }

    let mut lines = Vec::new();
    for row in &jobs.rows {
        let Some(job) = whole(&row[job_id]).and_then(|n| u32::try_from(n).ok()) else {
            out.warnings.push(format!("{JOBS_TABLE} has a job id that is not a number: left out"));
            continue;
        };
        for segment in text(&row[job_crafts]).split('|').filter(|s| !s.is_empty()) {
            let Some((skill, items)) = segment.split_once(';') else {
                out.warnings.push(format!("job {job}: segment {segment} has no items: left out"));
                continue;
            };
            let Ok(skill) = skill.parse::<u32>() else {
                out.warnings.push(format!("job {job}: skill {skill} is not a number: left out"));
                continue;
            };
            let Some(items) = parse_items(items) else {
                out.warnings.push(format!("job {job} skill {skill}: an item is not a number: segment left out"));
                continue;
            };
            for item in items {
                match ingredients.get(&item) {
                    None => out.warnings.push(format!("job {job} skill {skill}: item {item} has no recipe: left out")),
                    Some(Err(e)) => out.warnings.push(format!("job {job} skill {skill}: {e}: left out")),
                    Some(Ok(list)) => {
                        let list: Vec<String> = list.iter().map(|(m, q)| format!("{m}*{q}")).collect();
                        lines.push(format!("{job}:{skill}:{item}:{}", list.join(";")));
                    }
                }
            }
        }
    }
    out.recipes = lines.len();
    out.text = lines.iter().map(|l| format!("{l}\n")).collect();
    Ok(out)
}

fn table<'a>(store: &'a Store, name: &str) -> Result<&'a Table, Vec<String>> {
    store.table(name).ok_or_else(|| vec![format!("the dump has no table {name}, so the recipes cannot be written")])
}

fn column(table: &Table, name: &str, column: &str) -> Result<usize, Vec<String>> {
    table.column(name, column).map_err(|e| vec![e])
}

fn whole(value: &Value) -> Option<i64> {
    value.as_int()
}

fn text(value: &Value) -> String {
    value.to_text().unwrap_or_default()
}

/// The items of a segment (`a,b,c`); None when one of them is not a number, so the segment is left out whole.
fn parse_items(text: &str) -> Option<Vec<u32>> {
    text.split(',').map(|item| item.parse::<u32>().ok()).collect()
}

/// The ingredients of a recipe (`model*quantity;...`). An ingredient of quantity 0, a repeated model, or a text that
/// does not read leaves the whole recipe out: the game never makes it.
fn parse_ingredients(text: &str) -> Result<Vec<(u32, u32)>, String> {
    let mut list: Vec<(u32, u32)> = Vec::new();
    for part in text.split(';').filter(|p| !p.is_empty()) {
        let (model, quantity) = part.split_once('*').ok_or_else(|| format!("ingredient {part} has no quantity"))?;
        let model: u32 = model.parse().map_err(|_| format!("model {model} is not a number"))?;
        let quantity: u32 = quantity.parse().map_err(|_| format!("quantity {quantity} is not a number"))?;
        if quantity == 0 {
            return Err(format!("ingredient {model} has quantity 0"));
        }
        if list.iter().any(|(m, _)| *m == model) {
            return Err(format!("ingredient {model} is repeated"));
        }
        list.push((model, quantity));
    }
    if list.is_empty() {
        return Err("no ingredients".to_string());
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::Reader;

    fn store_of(sql: &str) -> Store {
        let mut store = Store::new(&[JOBS_TABLE, CRAFT_TABLE]);
        let mut reader = Reader::new(sql.as_bytes());
        while let Some(s) = reader.next_statement().unwrap() {
            store.apply(s).unwrap();
        }
        store
    }

    const SQL: &str = "CREATE TABLE `jobs_data` (`id` int, `name` text, `crafts` text);
        INSERT INTO `jobs_data` VALUES (2, 'Lenhador', '101;9001,9003|47;9005|999;9006');
        CREATE TABLE `crafts` (`id` int, `craft` text);
        INSERT INTO `crafts` VALUES (9001, '9101*1;9102*2');
        INSERT INTO `crafts` VALUES (9003, '9101*3');
        INSERT INTO `crafts` VALUES (9005, '9102*1;9102*2');
        INSERT INTO `crafts` VALUES (9006, '');";

    #[test]
    fn each_job_skill_item_becomes_a_line_with_its_ingredients_in_order() {
        let out = convert(&store_of(SQL)).expect("converts");
        assert_eq!(out.text, "2:101:9001:9101*1;9102*2\n2:101:9003:9101*3\n");
        assert_eq!(out.recipes, 2);
    }

    #[test]
    fn what_does_not_read_is_left_out_and_reported_not_written() {
        let out = convert(&store_of(SQL)).expect("converts");
        assert!(out.warnings.iter().any(|w| w.contains("item 9005") && w.contains("repeated")));
        assert!(out.warnings.iter().any(|w| w.contains("item 9006") && w.contains("no ingredients")));
        assert!(!out.text.contains("9005"), "no line of the item left out");
        assert!(!out.text.contains("9006"));
    }

    #[test]
    fn a_missing_table_refuses_the_file() {
        let store = Store::new(&[JOBS_TABLE, CRAFT_TABLE]);
        assert!(convert(&store).is_err());
        let only_jobs = store_of(
            "CREATE TABLE `jobs_data` (`id` int, `crafts` text); INSERT INTO `jobs_data` VALUES (2, '101;1');",
        );
        assert!(convert(&only_jobs).is_err());
    }

    #[test]
    fn a_segment_with_a_bad_item_is_left_out_whole() {
        let sql = "CREATE TABLE `jobs_data` (`id` int, `crafts` text);
            INSERT INTO `jobs_data` VALUES (2, '101;9001,x');
            CREATE TABLE `crafts` (`id` int, `craft` text);
            INSERT INTO `crafts` VALUES (9001, '9101*1');";
        let out = convert(&store_of(sql)).expect("converts");
        assert_eq!(out.text, "");
        assert_eq!(out.warnings.len(), 1);
    }
}
