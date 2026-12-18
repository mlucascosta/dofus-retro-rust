//! What a characteristic point costs in capital points, by breed and base value (the table the pack carries as
//! `servidor/custos-capital.txt`): the stats window only offers a "+" the capital can pay, and the click only goes
//! when it can. The same table the server spends by. Windowless.

use std::collections::HashMap;

/// One tier: from the base value `from` on, a spend takes `cost` capital points and gives `gain` stat points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tier {
    from: i64,
    cost: i64,
    gain: i64,
}

/// The tiers by `(breed, stat number)`; the stat number is the one of the stats window (10 to 15).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BoostCosts(HashMap<(i32, u8), Vec<Tier>>);

impl BoostCosts {
    /// Reads `breed:stat:from,cost,gain;from,cost,gain` lines (`#` starts a comment); a line of the wrong form is
    /// left out, so a damaged table only loses that line.
    pub fn read(text: &str) -> Self {
        let mut table = HashMap::new();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let parts: Vec<&str> = line.split(':').collect();
            let [breed, stat, tiers] = parts[..] else { continue };
            let (Ok(breed), Ok(stat)) = (breed.parse::<i32>(), stat.parse::<u8>()) else { continue };
            let list: Option<Vec<Tier>> = tiers
                .split(';')
                .map(|t| {
                    let n: Vec<i64> = t.split(',').map(|x| x.parse().ok()).collect::<Option<_>>()?;
                    let [from, cost, gain] = n[..] else { return None };
                    (cost > 0 && gain > 0).then_some(Tier { from, cost, gain })
                })
                .collect();
            if let Some(list) = list.filter(|l| !l.is_empty()) {
                table.insert((breed, stat), list);
            }
        }
        BoostCosts(table)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The `(cost, gain)` of one spend on `stat` for a `breed` whose base value is `base`; none without a line.
    pub fn step(&self, breed: i32, stat: u8, base: i64) -> Option<(i64, i64)> {
        let tiers = self.0.get(&(breed, stat))?;
        let tier = tiers.iter().rev().find(|t| t.from <= base).or_else(|| tiers.first())?;
        Some((tier.cost, tier.gain))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "# comment\n1:10:0,2,1;50,3,1;150,4,1\n1:11:0,1,1\nbad line\n2:12:0,0,1\n";

    #[test]
    fn the_tier_of_the_base_value_sets_the_cost() {
        let t = BoostCosts::read(TABLE);
        assert_eq!(t.step(1, 10, 0), Some((2, 1)));
        assert_eq!(t.step(1, 10, 49), Some((2, 1)));
        assert_eq!(t.step(1, 10, 50), Some((3, 1)));
        assert_eq!(t.step(1, 10, 900), Some((4, 1)));
        assert_eq!(t.step(1, 11, 400), Some((1, 1)));
    }

    #[test]
    fn what_has_no_line_has_no_cost() {
        let t = BoostCosts::read(TABLE);
        assert_eq!(t.step(1, 13, 0), None);
        assert_eq!(t.step(9, 10, 0), None);
        // a zero cost is a damaged line, left out
        assert_eq!(t.step(2, 12, 0), None);
        assert!(BoostCosts::read("").is_empty());
    }
}
