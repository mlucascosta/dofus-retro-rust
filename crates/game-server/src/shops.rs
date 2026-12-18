//! Shops of the NPCs (`lojas.txt` in the data folder, outside the repository; the generator
//! the data tool writes it from the game dump). One line per NPC model that sells:
//! `npc model:item model,item model,...`. The price of an item is its price in the item table (`itens.txt`), not in this
//! file unless the entry says otherwise: `item model@price` sells at that price, and `item model@price@currency` takes
//! the currency too (a positive number is an item model the buyer pays with, -1 is kamas, -2 the points of the
//! account). An NPC model with no line sells nothing.

use std::collections::HashMap;
use std::path::Path;

/// What an NPC asks for an item when it is not the price of the table or not kamas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    pub model: u32,
    /// The price of one, or none for the price of the item table.
    pub price: Option<u32>,
    pub currency: Currency,
}

/// What the buyer pays with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Currency {
    Kamas,
    /// The points of the account (the server keeps none: such an offer cannot be bought).
    Points,
    /// An item model the bag gives up.
    Item(u32),
}

/// The item models each NPC model sells, in the order of the file, and what each one costs.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Shops(HashMap<u32, Vec<Offer>>, HashMap<u32, Vec<u32>>);

fn read_offer(text: &str) -> Result<Offer, &'static str> {
    let mut f = text.split('@');
    let model = f.next().unwrap_or("").parse::<u32>().map_err(|_| "item is not a number")?;
    let price = match f.next() {
        None | Some("") => None,
        Some(p) => Some(p.parse::<u32>().map_err(|_| "price is not a number")?),
    };
    let currency = match f.next() {
        None => Currency::Kamas,
        Some(c) => match c.parse::<i64>().map_err(|_| "currency is not a number")? {
            -1 | 0 => Currency::Kamas,
            -2 => Currency::Points,
            n if n > 0 => Currency::Item(u32::try_from(n).map_err(|_| "currency is not a number")?),
            _ => return Err("unknown currency"),
        },
    };
    Ok(Offer { model, price, currency })
}

impl Shops {
    /// Reads the text; a bad line is refused with its number, and so is a NPC model that has two lines. Lines that begin
    /// with `#` and empty lines are skipped.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut shops: HashMap<u32, Vec<Offer>> = HashMap::new();
        for (n, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("lojas.txt line {}: {what}", n + 1);
            let (npc, items) = line.split_once(':').ok_or_else(|| bad("npc and items are separated by ':'"))?;
            let npc = npc.parse::<u32>().map_err(|_| bad("npc is not a number"))?;
            let items = items.split(',').map(|i| read_offer(i).map_err(bad)).collect::<Result<Vec<Offer>, String>>()?;
            if shops.insert(npc, items).is_some() {
                return Err(bad("this npc already has a line"));
            }
        }
        let models = shops.iter().map(|(npc, o)| (*npc, o.iter().map(|o| o.model).collect())).collect();
        Ok(Shops(shops, models))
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
        self.1.get(&npc).map_or(&[], Vec::as_slice)
    }

    /// How the NPC model sells an item model (the first entry of the file when it is repeated); none when it does not.
    pub fn offer(&self, npc: u32, model: u32) -> Option<Offer> {
        self.0.get(&npc)?.iter().find(|o| o.model == model).copied()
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
    fn an_entry_may_set_its_price_and_its_currency() {
        let t = Shops::parse("9001:9101@50,9102@7@9103,9103@@-2,9101@1@-1").unwrap();
        assert_eq!(t.items(9001), &[9101, 9102, 9103, 9101]);
        assert_eq!(t.offer(9001, 9101), Some(Offer { model: 9101, price: Some(50), currency: Currency::Kamas }));
        assert_eq!(t.offer(9001, 9102), Some(Offer { model: 9102, price: Some(7), currency: Currency::Item(9103) }));
        assert_eq!(t.offer(9001, 9103), Some(Offer { model: 9103, price: None, currency: Currency::Points }));
        assert_eq!(t.offer(9001, 9999), None);
        assert!(Shops::parse("9001:9101@x").unwrap_err().contains("price"));
        assert!(Shops::parse("9001:9101@1@-9").unwrap_err().contains("currency"));
    }

    #[test]
    fn without_a_path_the_table_is_empty() {
        assert!(Shops::load(None).unwrap().is_empty());
    }
}
