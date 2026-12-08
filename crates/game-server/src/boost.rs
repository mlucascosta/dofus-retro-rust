//! What a characteristic point costs, by class (`custos-capital.txt`, spec 46 §6.21): for each class and base stat, tiers
//! of the base value, each with the capital points one spend takes and the stat points it gives. Without the file only the
//! vitality can be raised (see `Session::boost_stat`).

use std::collections::HashMap;
use std::path::Path;

/// The file of the costs, in the folder of the monster tables.
pub const BOOST_FILE: &str = "custos-capital.txt";

/// One tier: from the base value `from` on, a spend takes `cost` capital points and gives `gain` stat points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tier {
    from: u32,
    cost: u32,
    gain: u32,
}

/// The tiers of every class and stat, by `(class, stat number)`; the stat number is the one of `AB` (10 to 15).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BoostCosts(HashMap<(u32, u8), Vec<Tier>>);

impl BoostCosts {
    /// Reads the text of `custos-capital.txt`: `class:stat:from,cost,gain;from,cost,gain`. Any line of the wrong form
    /// refuses the whole text with its number.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut table = HashMap::new();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |what: &str| format!("{BOOST_FILE} line {}: {what}", number + 1);
            let fields: Vec<&str> = line.split(':').collect();
            let [class, stat, tiers] = fields[..] else { return Err(at("expected class:stat:tiers")) };
            let class: u32 = class.parse().map_err(|_| at("class: not a number"))?;
            let stat: u8 = stat.parse().map_err(|_| at("stat: not a number"))?;
            let mut list: Vec<Tier> = Vec::new();
            for tier in tiers.split(';') {
                let n: Vec<u32> =
                    tier.split(',').map(str::parse).collect::<Result<_, _>>().map_err(|_| at("tier: not numbers"))?;
                let [from, cost, gain] = n[..] else { return Err(at("tier: expected from,cost,gain")) };
                if cost == 0 || gain == 0 {
                    return Err(at("tier: cost and gain must not be zero"));
                }
                if list.last().is_some_and(|t| t.from >= from) {
                    return Err(at("tier: starts must go up"));
                }
                list.push(Tier { from, cost, gain });
            }
            if table.insert((class, stat), list).is_some() {
                return Err(at("class and stat repeated"));
            }
        }
        Ok(BoostCosts(table))
    }

    /// Reads the file from `dir`. No folder, or no file, gives an empty table.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(BOOST_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The `(cost, gain)` of one spend on `stat` for a character of `class` whose base value is `base`: the last tier that
    /// starts at or below it. None when the class or stat has no line.
    pub fn step(&self, class: u32, stat: u8, base: u32) -> Option<(u32, u32)> {
        let tiers = self.0.get(&(class, stat))?;
        let tier = tiers.iter().rev().find(|t| t.from <= base).or_else(|| tiers.first())?;
        Some((tier.cost, tier.gain))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# comment\n8:15:0,1,1;20,2,1;40,3,1\n11:11:0,1,2\n";

    #[test]
    fn a_tier_starts_at_its_value() {
        let costs = BoostCosts::parse(TEXT).unwrap();
        assert_eq!(costs.step(8, 15, 0), Some((1, 1)));
        assert_eq!(costs.step(8, 15, 19), Some((1, 1)));
        assert_eq!(costs.step(8, 15, 20), Some((2, 1)));
        assert_eq!(costs.step(8, 15, 39), Some((2, 1)));
        assert_eq!(costs.step(8, 15, 40), Some((3, 1)));
        assert_eq!(costs.step(8, 15, 900), Some((3, 1)));
    }

    #[test]
    fn a_spend_can_give_more_than_one_point() {
        assert_eq!(BoostCosts::parse(TEXT).unwrap().step(11, 11, 5), Some((1, 2)));
    }

    #[test]
    fn a_class_or_stat_without_a_line_has_no_step() {
        let costs = BoostCosts::parse(TEXT).unwrap();
        assert_eq!(costs.step(8, 10, 0), None);
        assert_eq!(costs.step(3, 15, 0), None);
    }

    #[test]
    fn lines_that_do_not_read_are_refused_with_their_number() {
        for bad in ["8:15", "8:15:0,1", "x:15:0,1,1", "8:15:0,0,1", "8:15:20,1,1;0,2,1", "8:15:0,1,1\n8:15:0,1,1"] {
            assert!(BoostCosts::parse(bad).is_err(), "{bad}");
        }
        assert!(BoostCosts::parse("8:15:0,1,1\n8:x:0,1,1").unwrap_err().contains("line 2"));
    }

    #[test]
    fn no_folder_or_no_file_is_an_empty_table() {
        assert!(BoostCosts::load(None).unwrap().is_empty());
        let dir = std::env::temp_dir().join("boost-costs-missing");
        assert!(BoostCosts::load(Some(&dir)).unwrap().is_empty());
    }
}
