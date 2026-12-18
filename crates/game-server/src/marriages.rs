//! Who is married to whom and who said yes at the wedding in progress (spec 41 §35). The reference keeps the spouse in the
//! character and the answer in a counter of the character; here both live in memory (a stand-in: a restart forgets them).

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Marriages {
    spouse: BTreeMap<i64, i64>,
    said_yes: BTreeSet<i64>,
}

impl Marriages {
    /// The spouse of a character, if it has one.
    pub fn spouse_of(&self, character: i64) -> Option<i64> {
        self.spouse.get(&character).copied()
    }

    /// Marks the answer of a character at the wedding.
    pub fn answer(&mut self, character: i64, yes: bool) {
        if yes {
            self.said_yes.insert(character);
        } else {
            self.said_yes.remove(&character);
        }
    }

    /// Whether the character said yes.
    pub fn said_yes(&self, character: i64) -> bool {
        self.said_yes.contains(&character)
    }

    /// Marries the two and clears their answers.
    pub fn wed(&mut self, groom: i64, bride: i64) {
        self.spouse.insert(groom, bride);
        self.spouse.insert(bride, groom);
        self.clear(groom, bride);
    }

    /// Clears the answers of the two (the wedding ended without a marriage).
    pub fn clear(&mut self, groom: i64, bride: i64) {
        self.said_yes.remove(&groom);
        self.said_yes.remove(&bride);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_kept_and_cleared_and_a_wedding_links_the_two() {
        let mut m = Marriages::default();
        m.answer(1, true);
        assert!(m.said_yes(1) && !m.said_yes(2));
        m.answer(1, false);
        assert!(!m.said_yes(1));
        m.answer(1, true);
        m.answer(2, true);
        m.wed(1, 2);
        assert_eq!((m.spouse_of(1), m.spouse_of(2)), (Some(2), Some(1)));
        assert!(!m.said_yes(1) && !m.said_yes(2));
        assert_eq!(m.spouse_of(3), None);
    }
}
