//! Item sets (spec 48 §4, `conjuntos.txt` in the data folder): the bonus the worn pieces of one set give together.
//! One line per set: `set:model,model,...:group;group;...`, each group `effect:value,effect:value` (effect in decimal).

use std::collections::HashMap;

/// One set: the bonus groups by number of pieces worn (the first group is for two pieces).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSet {
    pub models: Vec<u32>,
    groups: Vec<Vec<(u32, i64)>>,
}

impl ItemSet {
    /// The bonus of `pieces` worn pieces: none for one piece or for more pieces than the groups reach.
    pub fn bonus(&self, pieces: usize) -> &[(u32, i64)] {
        match pieces.checked_sub(2).and_then(|i| self.groups.get(i)) {
            Some(group) => group,
            None => &[],
        }
    }
}

/// The sets by number.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ItemSets(HashMap<u32, ItemSet>);

impl ItemSets {
    /// Reads the text; a bad line is refused with its number. Lines that begin with `#` and empty lines are skipped.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut sets = HashMap::new();
        for (n, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("conjuntos.txt line {}: {what}", n + 1);
            let f: Vec<&str> = line.splitn(3, ':').collect();
            if f.len() != 3 {
                return Err(bad("three fields expected"));
            }
            let number: u32 = f[0].parse().map_err(|_| bad("set is not a number"))?;
            let models = f[1]
                .split(',')
                .filter(|m| !m.is_empty())
                .map(|m| m.parse::<u32>().map_err(|_| bad("model is not a number")))
                .collect::<Result<Vec<u32>, String>>()?;
            let mut groups = Vec::new();
            for group in f[2].split(';') {
                let mut effects = Vec::new();
                for entry in group.split(',').filter(|e| !e.is_empty()) {
                    let (effect, value) = entry.split_once(':').ok_or_else(|| bad("bonus is effect:value"))?;
                    effects.push((
                        effect.parse().map_err(|_| bad("effect is not a number"))?,
                        value.parse().map_err(|_| bad("value is not a number"))?,
                    ));
                }
                groups.push(effects);
            }
            sets.insert(number, ItemSet { models, groups });
        }
        Ok(ItemSets(sets))
    }

    pub fn get(&self, set: u32) -> Option<&ItemSet> {
        self.0.get(&set)
    }

    /// The set numbers in ascending order.
    pub fn numbers(&self) -> Vec<u32> {
        let mut numbers: Vec<u32> = self.0.keys().copied().collect();
        numbers.sort_unstable();
        numbers
    }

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

    const TEXT: &str = "# set:models:groups\n7:9001,9002,9003:118:5,126:5;118:10;;125:30\n";

    #[test]
    fn the_bonus_depends_on_the_number_of_pieces() {
        let sets = ItemSets::parse(TEXT).unwrap();
        let set = sets.get(7).unwrap();
        assert_eq!(set.models, vec![9001, 9002, 9003]);
        assert!(set.bonus(0).is_empty());
        assert!(set.bonus(1).is_empty(), "one piece gives nothing");
        assert_eq!(set.bonus(2), &[(118, 5), (126, 5)]);
        assert_eq!(set.bonus(3), &[(118, 10)]);
        assert!(set.bonus(4).is_empty(), "an empty group");
        assert_eq!(set.bonus(5), &[(125, 30)]);
        assert!(set.bonus(6).is_empty(), "more pieces than groups");
    }

    #[test]
    fn a_bad_line_is_refused_with_its_number() {
        assert!(ItemSets::parse("7:9001").unwrap_err().contains("line 1"));
        assert!(ItemSets::parse("x:9001:118:5").is_err());
        assert!(ItemSets::parse("7:9001:118").is_err());
        assert!(ItemSets::parse("7:9001:a:5").is_err());
    }
}
