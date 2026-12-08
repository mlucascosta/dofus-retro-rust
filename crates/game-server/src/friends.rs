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
    /// Accounts that asked not to be told when a friend connects (`FO-`). Not kept in the store.
    quiet: std::collections::BTreeSet<String>,
}

impl Friends {
    /// The lists of the store rows.
    pub fn from_rows(rows: &[(String, Vec<String>)]) -> Self {
        Friends { lists: rows.iter().filter(|(_, f)| !f.is_empty()).cloned().collect(), ..Friends::default() }
    }

    /// The store rows.
    pub fn rows(&self) -> Vec<(String, Vec<String>)> {
        self.lists.iter().map(|(a, f)| (a.clone(), f.clone())).collect()
    }

    /// The friends of the account, in the order added.
    pub fn of(&self, account: &str) -> &[String] {
        self.lists.get(account).map_or(&[], Vec::as_slice)
    }

    /// Takes `friend` off the list of `account`; false when it was not there.
    pub fn remove(&mut self, account: &str, friend: &str) -> bool {
        let Some(list) = self.lists.get_mut(account) else {
            return false;
        };
        let before = list.len();
        list.retain(|f| f != friend);
        let removed = list.len() != before;
        if list.is_empty() {
            self.lists.remove(account);
        }
        removed
    }

    /// Whether `account` is told when a friend connects (on until `FO-`).
    pub fn notices(&self, account: &str) -> bool {
        !self.quiet.contains(account)
    }

    pub fn set_notices(&mut self, account: &str, on: bool) {
        if on {
            self.quiet.remove(account);
        } else {
            self.quiet.insert(account.to_owned());
        }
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
        assert!(!friends.remove("ana", "caio") && !friends.remove("zed", "bia"));
        assert!(friends.remove("ana", "bia"));
        assert!(friends.of("ana").is_empty() && friends.rows().is_empty(), "an empty list leaves no row");
        assert!(friends.notices("ana"));
        friends.set_notices("ana", false);
        assert!(!friends.notices("ana"));
        friends.set_notices("ana", true);
        assert!(friends.notices("ana"));
    }
}
