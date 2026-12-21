//! Actions tied to the cells of a map (spec 41 §35): a cell that does something when a walk ends on it (a scripted cell)
//! or when an interactive object on it is used with a skill (a lever). The effects are the small ones the dialog actions
//! also have: teleport, kamas, an info message.
//!
//! The text of a table has one rule per line: `map|cell|trigger|effects`; the trigger is `step` or `use:<skill>`; the
//! effects are separated by `;`: `tp:<map>:<cell>`, `kamas:<amount>` (negative takes), `info:<code>`, `need:<model>`
//! (the run stops when the bag holds none) and `take:<model>:<count>` (the run stops when the bag holds less). A dungeon
//! door that wants two keys reads `need:a;need:b;take:a:1;take:b:1;tp:m:c`. Empty lines and lines that start with `#` are
//! skipped; a line that does not read refuses the whole text. The server reads the table of the pack
//! (`acoes-celula.txt`, [`CellActions::load`]); the console adds and removes rules too.

use std::collections::BTreeMap;

/// What sets a rule off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// A walk ended on the cell.
    Step,
    /// The skill was used on the object of the cell.
    Use(u32),
}

/// What a rule does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Teleport {
        map: u32,
        cell: i32,
    },
    Kamas(i64),
    Info(String),
    /// The run goes on only when the bag holds this item model.
    Needs(u32),
    /// Takes `count` of the item model; the run stops when the bag holds less.
    Take {
        model: u32,
        count: u32,
    },
}

/// The table of cell actions of the pack.
pub const CELL_ACTIONS_FILE: &str = "acoes-celula.txt";

/// A trigger and what it does.
type Rule = (Trigger, Vec<Effect>);

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CellActions {
    rules: BTreeMap<(u32, i32), Vec<Rule>>,
}

impl CellActions {
    /// Adds a rule to a cell.
    pub fn add(&mut self, map: u32, cell: i32, trigger: Trigger, effects: Vec<Effect>) {
        self.rules.entry((map, cell)).or_default().push((trigger, effects));
    }

    /// The effects of the rules of the cell that `trigger` sets off, in the order they were added.
    pub fn effects_at(&self, map: u32, cell: i32, trigger: Trigger) -> Vec<Effect> {
        self.rules
            .get(&(map, cell))
            .into_iter()
            .flatten()
            .filter(|(t, _)| *t == trigger)
            .flat_map(|(_, effects)| effects.clone())
            .collect()
    }

    /// Takes every rule of the cell away; false when it had none.
    pub fn remove(&mut self, map: u32, cell: i32) -> bool {
        self.rules.remove(&(map, cell)).is_some()
    }

    /// How many rules there are.
    pub fn len(&self) -> usize {
        self.rules.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Reads `acoes-celula.txt` of `dir`; without the folder or the file there are no rules from the table.
    pub fn load(dir: Option<&std::path::Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(CELL_ACTIONS_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Reads a table of rules (format in the module doc).
    pub fn parse(text: &str) -> Result<CellActions, String> {
        let mut out = CellActions::default();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = || format!("line {}: not a cell action", n + 1);
            let [map, cell, trigger, effects] = line.split('|').collect::<Vec<_>>()[..] else {
                return Err(bad());
            };
            let trigger = match trigger.strip_prefix("use:") {
                Some(skill) => Trigger::Use(skill.parse().map_err(|_| bad())?),
                None if trigger == "step" => Trigger::Step,
                None => return Err(bad()),
            };
            let mut list = Vec::new();
            for effect in effects.split(';') {
                let parts: Vec<&str> = effect.split(':').collect();
                list.push(match parts[..] {
                    ["tp", map, cell] => Effect::Teleport {
                        map: map.parse().map_err(|_| bad())?,
                        cell: cell.parse().map_err(|_| bad())?,
                    },
                    ["kamas", amount] => Effect::Kamas(amount.parse().map_err(|_| bad())?),
                    ["info", code] => Effect::Info(code.to_owned()),
                    ["need", model] => Effect::Needs(model.parse().map_err(|_| bad())?),
                    ["take", model, count] => Effect::Take {
                        model: model.parse().map_err(|_| bad())?,
                        count: count.parse().map_err(|_| bad())?,
                    },
                    _ => return Err(bad()),
                });
            }
            out.add(map.parse().map_err(|_| bad())?, cell.parse().map_err(|_| bad())?, trigger, list);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_found_by_cell_and_trigger() {
        let mut t = CellActions::default();
        t.add(7, 100, Trigger::Step, vec![Effect::Kamas(5)]);
        t.add(7, 100, Trigger::Use(9), vec![Effect::Info("01".into())]);
        assert_eq!(t.effects_at(7, 100, Trigger::Step), vec![Effect::Kamas(5)]);
        assert_eq!(t.effects_at(7, 100, Trigger::Use(9)), vec![Effect::Info("01".into())]);
        assert!(t.effects_at(7, 100, Trigger::Use(10)).is_empty());
        assert!(t.effects_at(7, 101, Trigger::Step).is_empty());
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn a_table_is_read_and_a_bad_line_refuses_it() {
        let t = CellActions::parse("# x\n\n7|100|step|tp:8:50;kamas:-3\n7|101|use:44|info:04\n").unwrap();
        assert_eq!(t.effects_at(7, 100, Trigger::Step), vec![Effect::Teleport { map: 8, cell: 50 }, Effect::Kamas(-3)]);
        assert_eq!(t.effects_at(7, 101, Trigger::Use(44)), vec![Effect::Info("04".into())]);
        assert!(CellActions::parse("7|100|walk|kamas:1").is_err());
        assert!(CellActions::parse("7|100|step|fly:1").is_err());
        let keys = CellActions::parse("9|110|step|need:8342;take:8342:1;tp:10098:407").unwrap();
        assert_eq!(
            keys.effects_at(9, 110, Trigger::Step),
            vec![
                Effect::Needs(8342),
                Effect::Take { model: 8342, count: 1 },
                Effect::Teleport { map: 10098, cell: 407 }
            ]
        );
        assert!(CellActions::parse("7|100|step|take:5").is_err());
        assert!(CellActions::parse("7|x|step|kamas:1").is_err());
    }
}
