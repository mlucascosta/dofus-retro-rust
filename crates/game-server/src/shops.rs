//! Shops of the NPCs (`lojas.txt` in the data folder, outside the repository; the generator
//! `the table tool` writes it from the the reference dump). One line per NPC model that sells:
//! `npc model:item model,item model,...`. The price of an item is its price in the item table (`itens.txt`), not in this
//! file. An NPC model with no line sells nothing.

use std::collections::HashMap;
use std::path::Path;

/// The item models each NPC model sells, in the order of the file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Shops(HashMap<u32, Vec<u32>>);

impl Shops {
    /// Reads the text; a bad line is refused with its number, and so is a NPC model that has two lines. Lines that begin
    /// with `#` and empty lines are skipped.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut shops: HashMap<u32, Vec<u32>> = HashMap::new();
        for (n, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("lojas.txt line {}: {what}", n + 1);
            let (npc, items) = line.split_once(':').ok_or_else(|| bad("npc and items are separated by ':'"))?;
            let npc = npc.parse::<u32>().map_err(|_| bad("npc is not a number"))?;
            let items = items
                .split(',')
                .map(|i| i.parse::<u32>().map_err(|_| bad("item is not a number")))
                .collect::<Result<Vec<u32>, String>>()?;
            if shops.insert(npc, items).is_some() {
                return Err(bad("this npc already has a line"));
            }
        }
        Ok(Shops(shops))
    }

    /// The table of the file, or an empty one without a path (then no NPC sells anything).
    pub fn load(path: Option<&Path>) -> Result<Self, String> {
        match path {
            None => Ok(Shops::default()),
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
                Shops::parse(&text)
            }
        }
    }

    /// The item models the NPC model sells (empty when it sells nothing).
    pub fn items(&self, npc: u32) -> &[u32] {
        self.0.get(&npc).map_or(&[], Vec::as_slice)
    }

    /// How many NPC models sell something.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYNTHETIC: &str = "# comment\n\n9001:9101,9102,9101\n9002:9103\n";

    #[test]
    fn lines_become_offers_in_file_order_and_unknown_npcs_sell_nothing() {
        let t = Shops::parse(SYNTHETIC).unwrap();
        assert_eq!(t.len(), 2);
        assert_eq!(t.items(9001), &[9101, 9102, 9101]);
        assert_eq!(t.items(9002), &[9103]);
        assert!(t.items(9999).is_empty());
    }

    #[test]
    fn a_bad_line_or_a_repeated_npc_is_refused_with_its_number() {
        assert!(Shops::parse("9001 9101").unwrap_err().contains("line 1"));
        assert!(Shops::parse("x:9101").unwrap_err().contains("npc is not a number"));
        assert!(Shops::parse("9001:9101,y").unwrap_err().contains("item is not a number"));
        assert!(Shops::parse("9001:9101\n9001:9102").unwrap_err().contains("line 2"));
    }

    #[test]
    fn without_a_path_the_table_is_empty() {
        assert!(Shops::load(None).unwrap().is_empty());
    }
}
