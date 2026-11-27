//! The experience of the characters (spec 46 §6.11): the total each level needs, read from the literal table the data
//! scripts keep for it. No formula is computed here: the values are the values the game holds.

use crate::scripts::{Script, Value};

/// The name of the table in the data scripts, and of the constant that gives the highest level.
const TABLE: &str = "PlayerLevelExp";
const MAX_LEVEL: &str = "MaxPlayerLevel";

/// Renders `experiencia.txt` (`level:experience`, one line per level from 1). Refused when the table is missing, is
/// not a list of whole numbers, has a length other than the highest level, or falls from one level to the next.
pub fn render(script: &Script) -> Result<String, String> {
    let max = script.global(MAX_LEVEL).and_then(Value::as_int).ok_or_else(|| format!("falta {MAX_LEVEL}"))?;
    let table = script.global(TABLE).and_then(Value::as_table).ok_or_else(|| format!("falta a tabela {TABLE}"))?;
    let values = table.positional();
    if values.len() as i64 != max {
        return Err(format!("{TABLE} tem {} níveis; o máximo é {max}", values.len()));
    }
    let mut out = String::new();
    let mut previous: Option<i64> = None;
    for (index, value) in values.iter().enumerate() {
        let level = index + 1;
        let xp = value.as_int().ok_or_else(|| format!("experiência do nível {level} não é número inteiro"))?;
        if xp < 0 || previous.is_some_and(|p| xp < p) {
            return Err(format!("experiência do nível {level} ({xp}) cai em relação ao nível anterior"));
        }
        previous = Some(xp);
        out.push_str(&format!("{level}:{xp}\n"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(source: &str) -> Script {
        let mut script = Script::new();
        script.run(source).expect("the synthetic data reads");
        script
    }

    #[test]
    fn each_level_gets_its_total_from_the_table() {
        let text = render(&script("MaxPlayerLevel = 3\nPlayerLevelExp = {0, 110, 650}\n")).expect("renders");
        assert_eq!(text, "1:0\n2:110\n3:650\n");
    }

    #[test]
    fn the_table_can_be_written_with_names_and_a_function_call_around_it() {
        // Only the literal is read: the call that makes the other tables is recorded and not run.
        let source = "MaxPlayerLevel = 2\nPlayerLevelExp = {0, 40}\nGuildLevelExp = mult(10, PlayerLevelExp)\n";
        assert_eq!(render(&script(source)).expect("renders"), "1:0\n2:40\n");
    }

    #[test]
    fn a_table_of_the_wrong_length_is_refused() {
        let err = render(&script("MaxPlayerLevel = 3\nPlayerLevelExp = {0, 110}\n")).expect_err("two of three");
        assert!(err.contains("2 níveis"), "{err}");
    }

    #[test]
    fn a_fall_in_the_total_is_refused_with_its_level() {
        let err = render(&script("MaxPlayerLevel = 3\nPlayerLevelExp = {0, 300, 200}\n")).expect_err("falls");
        assert!(err.contains("nível 3"), "{err}");
    }

    #[test]
    fn a_missing_table_or_a_missing_maximum_is_refused() {
        assert!(render(&script("MaxPlayerLevel = 1\n")).is_err());
        assert!(render(&script("PlayerLevelExp = {0}\n")).is_err());
    }

    #[test]
    fn a_real_number_is_refused() {
        let err = render(&script("MaxPlayerLevel = 2\nPlayerLevelExp = {0, 1.5}\n")).expect_err("not whole");
        assert!(err.contains("nível 2"), "{err}");
    }
}
