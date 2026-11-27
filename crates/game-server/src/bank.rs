//! The bank of the account (`ESPECIFICACOES/21-banco.md`, section 4): the kamas it holds, kept in the store (table `bank`,
//! spec 49) for each account with kamas. The items of the bank are objects of the inventory, in the name of the owner
//! `@<account>` (no character can have that name), so the numbers of the objects stay unique in the world. The old
//! text form, `account:kamas` per line, is still read by `BankKamas::parse_text` (the one-time import).

use std::collections::BTreeMap;
use std::sync::Mutex;

/// NPC models of the bankers: their dialog opens the bank.
pub const BANKERS: [u32; 5] = [100, 520, 522, 691, 692];

/// The answer of the banker's question that opens the bank.
pub const OPEN_ANSWER: u32 = 259;

/// The name the bank items of an account are kept under in the inventory file.
pub fn owner(account: &str) -> String {
    format!("@{account}")
}

/// The kamas the banks hold, by account.
#[derive(Debug, Default)]
pub struct BankKamas {
    kamas: BTreeMap<String, i64>,
}

/// The banks, shared by the connections.
pub type Banks = Mutex<BankKamas>;

fn parse(text: &str) -> Result<BTreeMap<String, i64>, String> {
    let mut kamas = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("bank text line {}: {what}", n + 1);
        let (account, amount) = line.rsplit_once(':').ok_or_else(|| bad("account:kamas expected"))?;
        let amount: i64 = amount.parse().map_err(|_| bad("kamas is not a number"))?;
        if account.is_empty() || amount < 0 {
            return Err(bad("empty account or negative kamas"));
        }
        kamas.insert(account.to_owned(), amount);
    }
    Ok(kamas)
}

impl BankKamas {
    /// The kamas of the old text form (the one-time import).
    pub fn parse_text(text: &str) -> Result<Self, String> {
        Ok(BankKamas { kamas: parse(text)? })
    }

    /// The kamas of the store rows.
    pub fn from_rows(rows: &[(String, i64)]) -> Self {
        BankKamas { kamas: rows.iter().filter(|(_, kamas)| *kamas > 0).cloned().collect() }
    }

    /// The store rows: each account with kamas.
    pub fn rows(&self) -> Vec<(String, i64)> {
        self.kamas.iter().map(|(account, kamas)| (account.clone(), *kamas)).collect()
    }

    /// The kamas the bank of the account holds.
    pub fn get(&self, account: &str) -> i64 {
        self.kamas.get(account).copied().unwrap_or(0)
    }

    /// Sets the kamas of the bank of the account (a negative amount counts as none).
    pub fn set(&mut self, account: &str, kamas: i64) {
        if kamas <= 0 {
            self.kamas.remove(account);
        } else {
            self.kamas.insert(account.to_owned(), kamas);
        }
    }
}

/// What opening the bank does to the kamas, as the game computes it: the price is one kama for each line of the bank.
#[derive(Debug, PartialEq, Eq)]
pub enum Opening {
    /// Opens; the character now has `kamas` and the bank `bank`; `paid` is the amount of the message when the sheet
    /// changed (None when nothing came out of the character).
    Open { kamas: i64, bank: i64, paid: Option<i64> },
    /// Neither can pay: the bank stays closed.
    Refused,
}

/// The price of opening against the kamas of the character and of the bank. The character pays when it can; else the
/// bank pays when it can; else both together pay (the character is left with none and the message tells what it had).
pub fn open_cost(cost: i64, kamas: i64, bank: i64) -> Opening {
    if cost <= 0 {
        return Opening::Open { kamas, bank, paid: None };
    }
    if kamas >= cost {
        Opening::Open { kamas: kamas - cost, bank, paid: Some(cost) }
    } else if bank >= cost {
        Opening::Open { kamas, bank: bank - cost, paid: None }
    } else if kamas + bank >= cost {
        Opening::Open { kamas: 0, bank: kamas + bank - cost, paid: Some(kamas) }
    } else {
        Opening::Refused
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_price_comes_from_the_character_then_the_bank_then_both() {
        assert_eq!(open_cost(0, 5, 5), Opening::Open { kamas: 5, bank: 5, paid: None });
        assert_eq!(open_cost(3, 10, 0), Opening::Open { kamas: 7, bank: 0, paid: Some(3) });
        assert_eq!(open_cost(3, 2, 9), Opening::Open { kamas: 2, bank: 6, paid: None });
        assert_eq!(open_cost(3, 2, 1), Opening::Open { kamas: 0, bank: 0, paid: Some(2) });
        assert_eq!(open_cost(5, 2, 2), Opening::Refused);
    }

    #[test]
    fn the_kamas_go_to_the_store_rows_per_account_and_come_back() {
        let mut bank = BankKamas::default();
        assert_eq!(bank.get("ana"), 0);
        bank.set("ana", 40);
        bank.set("bia", 7);
        bank.set("bia", 0);
        let again = BankKamas::from_rows(&bank.rows());
        assert_eq!((again.get("ana"), again.get("bia")), (40, 0));
        assert_eq!(BankKamas::parse_text("ana:12\n").unwrap().get("ana"), 12);
        assert!(parse("ana:x").is_err());
        assert!(parse("ana").unwrap_err().contains("line 1"));
    }
}
