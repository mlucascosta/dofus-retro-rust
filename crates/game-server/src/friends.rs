//! The friends of the accounts (`ESPECIFICACOES/23-amigos.md`, section 4): the list belongs to the account, not to the
//! character, and is kept in the store (table `friends`). An entry is the account of the friend.

use std::collections::BTreeMap;

/// Why a friend was not added; the letter is the reason of `FAE` (spec 23 section 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The name is of no character, or of a character of the same account.
    NotFound,
    /// Already in the list.
    Already,
}

impl Refusal {
    pub fn letter(self) -> &'static str {
        match self {
            Refusal::NotFound => "f",
            Refusal::Already => "a",
        }
    }
}

/// The friends of every account, in the order added.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Friends {
    lists: BTreeMap<String, Vec<String>>,
}

impl Friends {
    /// The lists of the store rows.
    pub fn from_rows(rows: &[(String, Vec<String>)]) -> Self {
        Friends { lists: rows.iter().filter(|(_, f)| !f.is_empty()).cloned().collect() }
    }

    /// The store rows.
    pub fn rows(&self) -> Vec<(String, Vec<String>)> {
        self.lists.iter().map(|(a, f)| (a.clone(), f.clone())).collect()
    }

    /// The friends of the account, in the order added.
    pub fn of(&self, account: &str) -> &[String] {
        self.lists.get(account).map_or(&[], Vec::as_slice)
    }

    /// Adds the account `friend` to the list of `account`. An account is no friend of itself.
    pub fn add(&mut self, account: &str, friend: &str) -> Result<(), Refusal> {
        if account == friend {
            return Err(Refusal::NotFound);
        }
        let list = self.lists.entry(account.to_owned()).or_default();
        if list.iter().any(|f| f == friend) {
            return Err(Refusal::Already);
        }
        list.push(friend.to_owned());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_friend_is_added_once_and_never_the_account_itself() {
        let mut friends = Friends::default();
        assert!(friends.of("ana").is_empty());
        assert_eq!(friends.add("ana", "ana"), Err(Refusal::NotFound));
        assert_eq!(friends.add("ana", "bia"), Ok(()));
        assert_eq!(friends.add("ana", "bia"), Err(Refusal::Already));
        assert_eq!((friends.of("ana"), friends.of("bia")), (&["bia".to_owned()][..], &[][..]), "one way only");
        assert_eq!(Friends::from_rows(&friends.rows()), friends);
    }
}
