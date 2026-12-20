//! Shops of the NPCs (`lojas.txt` in the data folder, outside the repository; the generator
//! the data tool writes it from the game dump). One line per NPC model that sells:
//! `npc model:item model,item model,...`. The price of an item is its price in the item table (`itens.txt`), not in this
//! file unless the entry says otherwise: `item model@price` sells at that price, and `item model@price@currency` takes
//! the currency too (a positive number is an item model the buyer pays with, -1 is kamas, -2 the points of the
//! account). An offer may be gated by the buyer through additional tiers separated by `|`:
//! `item model@price@currency@condition|price2@currency2@condition2|...`. The first tier whose condition holds for
//! the buyer is used; an empty condition always holds, and an offer whose tiers all fail is hidden. An NPC model with
//! no line sells nothing.

use crate::conditions;
use std::collections::HashMap;
use std::path::Path;

/// A price tier with an optional condition. The first tier whose condition holds for the buyer is used; when none
/// holds, the offer is hidden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceTier {
    pub price: Option<u32>,
    pub currency: Currency,
    pub condition: String,
}

/// What an NPC asks for an item when it is not the price of the table or not kamas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub model: u32,
    /// Price tiers for this item. The first tier whose condition holds for the buyer is used.
    pub tiers: Vec<PriceTier>,
}

/// What the buyer pays with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Currency {
    Kamas,
    /// The points of the account, kept in the store (format 14).
    Points,
    /// An item model the bag gives up.
    Item(u32),
}

impl Currency {
    fn from_str(s: &str) -> Result<Self, &'static str> {
        if s.is_empty() {
            return Ok(Currency::Kamas);
        }
        match s.parse::<i64>().map_err(|_| "currency is not a number")? {
            -1 | 0 => Ok(Currency::Kamas),
            -2 => Ok(Currency::Points),
            n if n > 0 => Ok(Currency::Item(u32::try_from(n).map_err(|_| "currency is not a number")?)),
            _ => Err("unknown currency"),
        }
    }
}

/// The item models each NPC model sells, in the order of the file, and what each one costs.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Shops(HashMap<u32, Vec<Offer>>, HashMap<u32, Vec<u32>>);

fn parse_currency(s: &str) -> Result<Currency, &'static str> {
    Currency::from_str(s)
}

fn read_tier(text: &str) -> Result<PriceTier, &'static str> {
    // Format: price@currency@condition (condition may be empty)
    let mut parts = text.splitn(3, '@');
    let price = match parts.next() {
        None | Some("") => None,
        Some(p) => Some(p.parse::<u32>().map_err(|_| "price is not a number")?),
    };
    let currency = parse_currency(parts.next().unwrap_or(""))?;
    let condition = parts.next().unwrap_or("").to_string();
    Ok(PriceTier { price, currency, condition })
}

fn read_offer(text: &str) -> Result<Offer, &'static str> {
    // Format: model@tier1|tier2|... where tier = price@currency@condition
    // The first tier is the base (may have empty condition), additional tiers have conditions.
    let (model_str, tiers_str) = text.split_once('@').unwrap_or((text, ""));
    let model = model_str.parse::<u32>().map_err(|_| "item is not a number")?;

    let mut tiers = Vec::new();
    if tiers_str.is_empty() {
        // No explicit tiers: base tier with no price (uses item table) and no condition
        tiers.push(PriceTier { price: None, currency: Currency::Kamas, condition: String::new() });
    } else {
        for tier_text in tiers_str.split('|') {
            tiers.push(read_tier(tier_text)?);
        }
    }
    Ok(Offer { model, tiers })
}

impl Offer {
    /// The price tier that applies to the given facts (the first whose condition holds); none hides the offer.
    pub fn tier_for(&self, facts: &conditions::Facts) -> Option<&PriceTier> {
        self.tiers.iter().find(|t| conditions::holds(&t.condition, facts))
    }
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
        self.0.get(&npc)?.iter().find(|o| o.model == model).cloned()
    }

    /// The price tier for an item sold by an NPC model, evaluated for the given buyer facts; none when the item is
    /// not sold or every tier fails.
    pub fn tier_for(&self, npc: u32, model: u32, facts: &conditions::Facts) -> Option<PriceTier> {
        self.offer(npc, model)?.tier_for(facts).cloned()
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
    use crate::conditions::Facts;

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
        let offer = t.offer(9001, 9101).unwrap();
        assert_eq!(offer.model, 9101);
        assert_eq!(offer.tiers.len(), 1);
        assert_eq!(offer.tiers[0].price, Some(50));
        assert_eq!(offer.tiers[0].currency, Currency::Kamas);
        let offer = t.offer(9001, 9102).unwrap();
        assert_eq!(offer.tiers[0].price, Some(7));
        assert_eq!(offer.tiers[0].currency, Currency::Item(9103));
        let offer = t.offer(9001, 9103).unwrap();
        assert_eq!(offer.tiers[0].price, None);
        assert_eq!(offer.tiers[0].currency, Currency::Points);
        assert_eq!(t.offer(9001, 9999), None);
        assert!(Shops::parse("9001:9101@x").unwrap_err().contains("price"));
        assert!(Shops::parse("9001:9101@1@-9").unwrap_err().contains("currency"));
    }

    #[test]
    fn conditional_tiers_are_parsed_and_evaluated_and_a_failed_condition_hides_the_offer() {
        // Format: model@price@currency@cond|price2@currency2@cond2
        // Conditions use PL for level and JL<job> for job level, only < and > operators (no <= or >=)
        let t = Shops::parse("9001:9101@50@@PL>10|30@@PL<11,9102@100").unwrap();
        let offer = t.offer(9001, 9101).unwrap();
        assert_eq!(offer.tiers.len(), 2);
        assert_eq!(offer.tiers[0].price, Some(50));
        assert_eq!(offer.tiers[0].condition, "PL>10");
        assert_eq!(offer.tiers[1].price, Some(30));
        assert_eq!(offer.tiers[1].condition, "PL<11");
        // High level player gets tier 0 (50)
        let high = Facts { level: 20, ..Facts::default() };
        assert_eq!(offer.tier_for(&high).map(|t| t.price), Some(Some(50)));
        // Low level player gets tier 1 (30)
        let low = Facts { level: 5, ..Facts::default() };
        assert_eq!(offer.tier_for(&low).map(|t| t.price), Some(Some(30)));
        // Item 9102 has no tiers (uses base)
        let offer2 = t.offer(9001, 9102).unwrap();
        assert_eq!(offer2.tiers.len(), 1);
        assert_eq!(offer2.tiers[0].price, Some(100));
        assert_eq!(offer2.tiers[0].condition, "");

        // A single conditional tier is hidden when its condition fails.
        let gated = Shops::parse("9001:9103@@@JL41>29").unwrap();
        let level_30 = Facts { job_levels: vec![(41, 30)], ..Facts::default() };
        let level_29 = Facts { job_levels: vec![(41, 29)], ..Facts::default() };
        assert_eq!(gated.tier_for(9001, 9103, &level_30).map(|t| t.price), Some(None));
        assert_eq!(gated.tier_for(9001, 9103, &level_29), None);
        assert_eq!(gated.tier_for(9001, 9999, &level_30), None, "not sold");
    }

    #[test]
    fn without_a_path_the_table_is_empty() {
        assert!(Shops::load(None).unwrap().is_empty());
    }
}
