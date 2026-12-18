//! The gifts waiting for an account (spec 41 §3c): objects the account may give to one of its characters, one at a
//! time, from the character list (`Ag` asks for them, `AG` takes one). They are kept in the store (`gifts` table, [`Gifts::rows`] and
//! [`Gifts::with_rows`]); the game gives them with `Gifts::add`.

use std::collections::BTreeMap;

/// One kind of gift: the model, how many are left, and whether the object comes with its best stats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gift {
    pub model: u32,
    pub quantity: u32,
    pub perfect: bool,
}

#[derive(Debug, Default)]
pub struct Gifts(BTreeMap<String, Vec<Gift>>);

impl Gifts {
    /// Adds `quantity` of `model` to the gifts of `account`; the same model and kind of stats join.
    pub fn add(&mut self, account: &str, model: u32, quantity: u32, perfect: bool) {
        if quantity == 0 {
            return;
        }
        let list = self.0.entry(account.to_owned()).or_default();
        match list.iter_mut().find(|g| g.model == model && g.perfect == perfect) {
            Some(gift) => gift.quantity += quantity,
            None => list.push(Gift { model, quantity, perfect }),
        }
    }

    /// The gifts as rows for the store.
    pub fn rows(&self) -> Vec<store::gifts::GiftsRow> {
        self.0
            .iter()
            .map(|(account, list)| store::gifts::GiftsRow {
                account: account.clone(),
                gifts: list.iter().map(|g| (g.model, g.quantity, g.perfect)).collect(),
            })
            .collect()
    }

    /// Takes the gifts back from the rows the store kept.
    pub fn with_rows(mut self, rows: &[store::gifts::GiftsRow]) -> Self {
        self.0 = rows
            .iter()
            .map(|r| {
                let list =
                    r.gifts.iter().map(|&(model, quantity, perfect)| Gift { model, quantity, perfect }).collect();
                (r.account.clone(), list)
            })
            .collect();
        self
    }

    /// What waits for `account`.
    pub fn of(&self, account: &str) -> &[Gift] {
        self.0.get(account).map_or(&[], Vec::as_slice)
    }

    /// Takes one object of `model` out of the gifts of `account`: its kind of stats, None when there is none.
    pub fn take_one(&mut self, account: &str, model: u32) -> Option<bool> {
        let list = self.0.get_mut(account)?;
        let at = list.iter().position(|g| g.model == model)?;
        let perfect = list[at].perfect;
        list[at].quantity -= 1;
        if list[at].quantity == 0 {
            list.remove(at);
        }
        Some(perfect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gifts_join_by_model_and_kind_and_leave_one_at_a_time() {
        let mut gifts = Gifts::default();
        gifts.add("conta", 7, 2, false);
        gifts.add("conta", 7, 1, false);
        gifts.add("conta", 7, 1, true);
        gifts.add("conta", 8, 0, false);
        assert_eq!(gifts.of("conta").len(), 2);
        assert_eq!(gifts.of("conta")[0].quantity, 3);
        assert_eq!(gifts.take_one("conta", 7), Some(false));
        assert_eq!(gifts.take_one("conta", 7), Some(false));
        assert_eq!(gifts.take_one("conta", 7), Some(false));
        assert_eq!(gifts.take_one("conta", 7), Some(true), "the other kind stays after the first is gone");
        assert_eq!(gifts.take_one("conta", 7), None);
        assert!(gifts.of("conta").is_empty());
        assert!(gifts.of("outra").is_empty());
    }

    #[test]
    fn gifts_go_to_rows_and_come_back() {
        let mut gifts = Gifts::default();
        gifts.add("conta", 7, 2, false);
        gifts.add("conta", 8, 1, true);
        let back = Gifts::default().with_rows(&gifts.rows());
        assert_eq!(back.of("conta"), gifts.of("conta"));
    }
}
