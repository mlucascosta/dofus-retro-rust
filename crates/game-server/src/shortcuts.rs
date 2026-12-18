//! The shortcut bar of the characters (spec 41 §33): a place holds an object seen by its model and its effects, not by its
//! number, so it still shows when the object is used up and bought again. Kept while the server runs.

use std::collections::BTreeMap;

/// What a place of the bar shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub model: u32,
    pub effects: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Shortcuts(BTreeMap<i64, BTreeMap<u32, Shown>>);

impl Shortcuts {
    /// The bars for the store: one row per character with a place in use.
    pub fn rows(&self) -> Vec<store::settings::ShortcutsRow> {
        self.0
            .iter()
            .filter(|(_, bar)| !bar.is_empty())
            .map(|(character, bar)| store::settings::ShortcutsRow {
                character: *character,
                places: bar.iter().map(|(place, s)| (*place, s.model, s.effects.clone())).collect(),
            })
            .collect()
    }

    /// Takes the bars back from the rows the store kept.
    pub fn with_rows(mut self, rows: &[store::settings::ShortcutsRow]) -> Self {
        for r in rows {
            let bar = r
                .places
                .iter()
                .map(|(place, model, effects)| (*place, Shown { model: *model, effects: effects.clone() }));
            self.0.insert(r.character, bar.collect());
        }
        self
    }

    /// Puts `shown` on `place`. The same object on another place leaves it first; the place it left is returned.
    pub fn add(&mut self, character: i64, place: u32, shown: Shown) -> Option<u32> {
        let bar = self.0.entry(character).or_default();
        let left = bar.iter().find(|(_, s)| **s == shown).map(|(p, _)| *p);
        if let Some(p) = left {
            bar.remove(&p);
        }
        bar.insert(place, shown);
        left
    }

    /// Moves what is on `from` to `to`; the place it left is returned with it. None when `from` is empty.
    pub fn move_to(&mut self, character: i64, from: u32, to: u32) -> Option<(Shown, Option<u32>)> {
        let shown = self.0.get(&character)?.get(&from)?.clone();
        let left = self.add(character, to, shown.clone());
        Some((shown, left))
    }

    /// Frees `place`; false when nothing was there.
    pub fn remove(&mut self, character: i64, place: u32) -> bool {
        self.0.get_mut(&character).is_some_and(|bar| bar.remove(&place).is_some())
    }

    /// The places in use, in order.
    pub fn of(&self, character: i64) -> Vec<(u32, Shown)> {
        self.0.get(&character).map(|b| b.iter().map(|(p, s)| (*p, s.clone())).collect()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(model: u32) -> Shown {
        Shown { model, effects: String::new() }
    }

    #[test]
    fn an_object_is_on_one_place_of_the_bar_at_a_time() {
        let mut bar = Shortcuts::default();
        assert_eq!(bar.add(1, 3, shown(9101)), None);
        assert_eq!(bar.add(1, 5, shown(9101)), Some(3), "it left place 3");
        assert_eq!(bar.of(1), vec![(5, shown(9101))]);
    }

    #[test]
    fn a_move_takes_the_object_to_the_new_place_and_an_empty_place_has_nothing_to_move() {
        let mut bar = Shortcuts::default();
        bar.add(1, 3, shown(9101));
        bar.add(1, 4, shown(9102));
        assert_eq!(bar.move_to(1, 3, 9), Some((shown(9101), Some(3))));
        assert_eq!(bar.of(1), vec![(4, shown(9102)), (9, shown(9101))]);
        assert_eq!(bar.move_to(1, 3, 4), None);
        assert_eq!(bar.move_to(2, 3, 4), None);
    }

    #[test]
    fn the_bars_go_to_rows_and_come_back() {
        let mut bar = Shortcuts::default();
        bar.add(1, 3, Shown { model: 9101, effects: "7e#1".into() });
        bar.add(1, 8, shown(9102));
        bar.add(2, 1, shown(9103));
        bar.remove(2, 1);
        let rows = bar.rows();
        assert_eq!(rows.len(), 1, "an empty bar has no row");
        assert_eq!(Shortcuts::default().with_rows(&rows).of(1), bar.of(1));
    }

    #[test]
    fn a_place_is_freed_once() {
        let mut bar = Shortcuts::default();
        bar.add(1, 3, shown(9101));
        assert!(bar.remove(1, 3));
        assert!(!bar.remove(1, 3));
        assert!(bar.of(1).is_empty());
    }
}
