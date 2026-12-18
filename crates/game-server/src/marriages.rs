//! Who is married to whom and who said yes at the wedding in progress (spec 41 §35). The reference keeps the spouse in the
//! character and the answer in a counter of the character; here the marriages are kept in the store (`marriages` table,
//! [`Marriages::rows`] and [`Marriages::with_rows`]) and the answers of a wedding in progress live in memory.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Marriages {
    spouse: BTreeMap<i64, i64>,
    said_yes: BTreeSet<i64>,
    /// The two who stand before the priest cannot walk until the ceremony ends.
    blocked: BTreeSet<i64>,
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

    /// Ends the marriage of a character: both spouses are free again. Returns the former spouse.
    pub fn end(&mut self, character: i64) -> Option<i64> {
        let other = self.spouse.remove(&character)?;
        self.spouse.remove(&other);
        Some(other)
    }

    /// The marriages as rows for the store, one per married character.
    pub fn rows(&self) -> Vec<store::marriages::MarriageRow> {
        self.spouse.iter().map(|(&character, &spouse)| store::marriages::MarriageRow { character, spouse }).collect()
    }

    /// Takes the marriages back from the rows the store kept.
    pub fn with_rows(mut self, rows: &[store::marriages::MarriageRow]) -> Self {
        self.spouse = rows.iter().map(|r| (r.character, r.spouse)).collect();
        self
    }

    /// Clears the answers of the two and lets them walk again (the wedding ended).
    pub fn clear(&mut self, groom: i64, bride: i64) {
        for who in [groom, bride] {
            self.said_yes.remove(&who);
            self.blocked.remove(&who);
        }
    }

    /// The ceremony starts: the two cannot walk until it ends.
    pub fn block(&mut self, groom: i64, bride: i64) {
        self.blocked.insert(groom);
        self.blocked.insert(bride);
    }

    /// Whether the character is held before the priest.
    pub fn is_blocked(&self, character: i64) -> bool {
        self.blocked.contains(&character)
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

    #[test]
    fn the_two_are_held_until_the_wedding_ends() {
        let mut m = Marriages::default();
        m.block(1, 2);
        assert!(m.is_blocked(1) && m.is_blocked(2) && !m.is_blocked(3));
        m.wed(1, 2);
        assert!(!m.is_blocked(1) && !m.is_blocked(2));
        m.block(3, 4);
        m.clear(3, 4);
        assert!(!m.is_blocked(3));
    }

    #[test]
    fn marriages_go_to_rows_and_come_back_and_can_end() {
        let mut m = Marriages::default();
        m.answer(5, true);
        m.wed(1, 2);
        let back = Marriages::default().with_rows(&m.rows());
        assert_eq!((back.spouse_of(1), back.spouse_of(2)), (Some(2), Some(1)));
        assert!(!back.said_yes(5), "the answers of a wedding in progress are not kept");
        let mut back = back;
        assert_eq!(back.end(2), Some(1));
        assert!(back.rows().is_empty());
        assert_eq!(back.end(2), None);
    }
}
