//! The gifts waiting for the accounts (spec 41 §3c) and the objects eaten by mimibiotes (spec 48 §12b).
//! [`crate::Store::put_gifts`] and [`crate::Store::put_eaten`] rewrite their table in one transaction, only the rows
//! that changed.

use crate::codec::{Reader, Writer};
use redb::TableDefinition;

/// Keyed by the account (format 11).
pub(crate) const GIFTS: TableDefinition<&str, &[u8]> = TableDefinition::new("gifts");
/// Keyed by the number the host keeps in its look effect (format 11).
pub(crate) const EATEN: TableDefinition<u64, &[u8]> = TableDefinition::new("eaten");

const NEWEST: u8 = 1;

/// The gifts of one account: `(model, quantity, perfect)` in the order given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftsRow {
    pub account: String,
    pub gifts: Vec<(u32, u32, bool)>,
}

/// An object whose look sits on a host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EatenRow {
    pub number: u32,
    pub model: u32,
    pub effects: String,
}

pub(crate) fn encode_gifts(g: &GiftsRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.list(&g.gifts, |w, (model, quantity, perfect)| {
        w.u32(*model).u32(*quantity).u8(u8::from(*perfect));
    });
    w.finish()
}

pub(crate) fn decode_gifts(account: &str, bytes: &[u8]) -> Result<GiftsRow, String> {
    let (mut r, _) = Reader::new("gifts", bytes, NEWEST)?;
    let gifts = r.list(|r| Ok((r.u32()?, r.u32()?, r.u8()? != 0)))?;
    r.done("gifts")?;
    Ok(GiftsRow { account: account.to_owned(), gifts })
}

pub(crate) fn encode_eaten(e: &EatenRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u32(e.number).u32(e.model).text(&e.effects);
    w.finish()
}

pub(crate) fn decode_eaten(bytes: &[u8]) -> Result<EatenRow, String> {
    let (mut r, _) = Reader::new("eaten", bytes, NEWEST)?;
    let row = EatenRow { number: r.u32()?, model: r.u32()?, effects: r.text()? };
    r.done("eaten")?;
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    fn gifts() -> GiftsRow {
        GiftsRow { account: "conta".into(), gifts: vec![(9101, 2, false), (9102, 1, true)] }
    }

    #[test]
    fn gifts_are_written_read_and_only_changed_rows_count() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.put_gifts(&[gifts()]).unwrap(), 1);
        assert_eq!(store.load().unwrap().gifts, vec![gifts()]);
        assert_eq!(store.put_gifts(&[gifts()]).unwrap(), 0);
        let mut less = gifts();
        less.gifts.remove(0);
        assert_eq!(store.put_gifts(&[less.clone()]).unwrap(), 1);
        assert_eq!(store.load().unwrap().gifts, vec![less]);
        assert_eq!(store.put_gifts(&[]).unwrap(), 1, "an account with no gift left has no row");
    }

    #[test]
    fn eaten_objects_are_written_read_and_removed() {
        let store = Store::in_memory().unwrap();
        let row = EatenRow { number: 0x4000_0000, model: 30, effects: "76#1#a#0#0d0+5".into() };
        assert_eq!(store.put_eaten(std::slice::from_ref(&row)).unwrap(), 1);
        assert_eq!(store.load().unwrap().eaten, vec![row.clone()]);
        assert_eq!(store.put_eaten(&[row]).unwrap(), 0);
        assert_eq!(store.put_eaten(&[]).unwrap(), 1);
    }

    #[test]
    fn damaged_records_are_refused() {
        let good = encode_gifts(&gifts());
        assert_eq!(decode_gifts("conta", &good), Ok(gifts()));
        assert!(decode_gifts("conta", &good[..good.len() - 2]).is_err());
        let eaten = encode_eaten(&EatenRow { number: 1, model: 2, effects: "x".into() });
        assert!(decode_eaten(&eaten[..eaten.len() - 1]).is_err());
        let mut extra = eaten.clone();
        extra.push(0);
        assert!(decode_eaten(&extra).unwrap_err().contains("left over"));
    }
}
