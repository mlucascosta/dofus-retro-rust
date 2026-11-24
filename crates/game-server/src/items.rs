//! Item models (`itens.txt` in the data folder, outside the repository; the generator `the table tool` writes
//! it from the the reference dump). One line per model: `model:type:level:weight:price:positions:effects`. `positions` lists
//! the equipment positions the type can take, separated by `,` (empty: not equipment); `effects` is the base effect text
//! as the dump has it. No name: that text belongs to the client's data pack.

use std::collections::HashMap;
use std::path::Path;

/// What the server needs of one item model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    /// Type of the item (the number of the items lang).
    pub kind: u32,
    /// Level the character needs to wear it.
    pub level: u32,
    pub weight: u32,
    pub price: u32,
    /// Equipment positions the type can take (see `retro_protocol::inventory::slot`).
    pub positions: Vec<u8>,
    pub effects: String,
}

/// The item models by number.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ItemTable(HashMap<u32, Model>);

impl ItemTable {
    /// Reads the text; a bad line is refused with its number. Lines that begin with `#` and empty lines are skipped.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut models = HashMap::new();
        for (n, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("itens.txt line {}: {what}", n + 1);
            let f: Vec<&str> = line.splitn(7, ':').collect();
            if f.len() != 7 {
                return Err(bad("seven fields expected"));
            }
            let num = |s: &str, name: &str| s.parse::<u32>().map_err(|_| bad(&format!("{name} is not a number")));
            let positions =
                if f[5].is_empty() {
                    Vec::new()
                } else {
                    f[5].split(',')
                        .map(|p| p.parse::<u8>().map_err(|_| bad("position is not a number")))
                        .collect::<Result<Vec<u8>, String>>()?
                };
            let model = Model {
                kind: num(f[1], "type")?,
                level: num(f[2], "level")?,
                weight: num(f[3], "weight")?,
                price: num(f[4], "price")?,
                positions,
                effects: f[6].to_owned(),
            };
            models.insert(num(f[0], "model")?, model);
        }
        Ok(ItemTable(models))
    }

    /// The table of the file, or an empty one without a path (then no item model is known).
    pub fn load(path: Option<&Path>) -> Result<Self, String> {
        match path {
            None => Ok(ItemTable::default()),
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
                ItemTable::parse(&text)
            }
        }
    }

    pub fn get(&self, model: u32) -> Option<&Model> {
        self.0.get(&model)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether a character of `level` may wear `model` at `position`: the type takes that position and the level is
    /// enough. An unknown model is never worn.
    pub fn may_wear(&self, model: u32, position: u8, level: u32) -> bool {
        self.get(model).is_some_and(|m| m.positions.contains(&position) && level >= m.level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invented models: a hat (type 16, level 1), a sword (type 6, level 3), a potion (type 12, not equipment).
    const SYNTHETIC: &str = "# model:type:level:weight:price:positions:effects\n\
        9001:16:1:2:10:6:1f#0#0#0\n\
        9002:6:3:5:50:1:70#2#0#0#0+1\n\
        9003:12:1:0:3::3b1#0#0#9\n\
        9004:9:1:0:20:2,4:a#1#1#1\n";

    #[test]
    fn lines_become_models_and_comments_and_blank_lines_are_skipped() {
        let t = ItemTable::parse(&format!("\n{SYNTHETIC}")).unwrap();
        assert_eq!(t.len(), 4);
        let sword = t.get(9002).unwrap();
        assert_eq!((sword.kind, sword.level, sword.weight, sword.price), (6, 3, 5, 50));
        assert_eq!(sword.positions, vec![1]);
        assert_eq!(sword.effects, "70#2#0#0#0+1");
        assert!(t.get(9003).unwrap().positions.is_empty());
        assert_eq!(t.get(9004).unwrap().positions, vec![2, 4]);
    }

    #[test]
    fn a_bad_line_is_refused_with_its_number() {
        assert!(ItemTable::parse("9001:16:1:2:10:6").unwrap_err().contains("line 1"));
        assert!(ItemTable::parse("9001:x:1:2:10:6:e").unwrap_err().contains("type"));
        assert!(ItemTable::parse("9001:16:1:2:10:q:e").unwrap_err().contains("position"));
    }

    #[test]
    fn wearing_needs_a_position_of_the_type_and_the_level() {
        let t = ItemTable::parse(SYNTHETIC).unwrap();
        assert!(t.may_wear(9002, 1, 3));
        assert!(!t.may_wear(9002, 1, 2), "level 2 is too low for level 3");
        assert!(!t.may_wear(9002, 6, 10), "a sword is not a hat");
        assert!(!t.may_wear(9003, 1, 10), "a potion is not equipment");
        assert!(t.may_wear(9004, 4, 1) && t.may_wear(9004, 2, 1));
        assert!(!t.may_wear(9999, 1, 10), "unknown model");
    }

    #[test]
    fn without_a_path_the_table_is_empty() {
        assert!(ItemTable::load(None).unwrap().is_empty());
    }
}
