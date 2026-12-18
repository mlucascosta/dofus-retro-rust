//! The stands and the merchants (spec 41 §33), kept apart from the player tables: one row per character with a stand, the
//! price of one unit of each object on it and, when the character is a merchant, where it stands. The objects themselves
//! stay in the inventory table, in the name of the stand. [`crate::Store::put_merchants`] rewrites the table in one
//! transaction, only the rows that changed.

use crate::codec::{Reader, Writer};
use redb::TableDefinition;

/// Keyed by the number of the character.
pub(crate) const STANDS: TableDefinition<u64, &[u8]> = TableDefinition::new("merchant_stands");

const NEWEST: u8 = 1;

/// One stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandRow {
    pub character: i64,
    /// `(object, price of one)`, in the order they were put.
    pub prices: Vec<(u32, u64)>,
    /// `(map, cell, direction)` of the merchant; none while the character plays.
    pub placed: Option<(u32, i32, u8)>,
}

pub(crate) fn encode_stand(s: &StandRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.i64(s.character).u32(u32::try_from(s.prices.len()).unwrap_or(u32::MAX));
    for (object, price) in &s.prices {
        w.u32(*object).u64(*price);
    }
    w.option(s.placed, |w, (map, cell, direction)| {
        w.u32(map).i32(cell).u8(direction);
    });
    w.finish()
}

pub(crate) fn decode_stand(bytes: &[u8]) -> Result<StandRow, String> {
    let (mut r, _) = Reader::new("merchant_stands", bytes, NEWEST)?;
    let character = r.i64()?;
    let count = r.u32()?;
    let mut prices = Vec::new();
    for _ in 0..count {
        prices.push((r.u32()?, r.u64()?));
    }
    let placed = r.option(|r| Ok((r.u32()?, r.i32()?, r.u8()?)))?;
    r.done("merchant_stands")?;
    Ok(StandRow { character, prices, placed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    fn row() -> StandRow {
        StandRow { character: 4, prices: vec![(10, 500), (11, 70)], placed: Some((1001, 210, 2)) }
    }

    #[test]
    fn stands_are_written_read_and_only_changed_rows_count() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.put_merchants(&[row()]).unwrap(), 1);
        assert_eq!(store.load().unwrap().merchant_stands, vec![row()]);
        assert_eq!(store.put_merchants(&[row()]).unwrap(), 0, "equal rows are not written");
        let mut back = row();
        back.placed = None;
        assert_eq!(store.put_merchants(&[back.clone()]).unwrap(), 1);
        assert_eq!(store.load().unwrap().merchant_stands, vec![back]);
        assert_eq!(store.put_merchants(&[]).unwrap(), 1, "an emptied stand is removed");
    }

    #[test]
    fn a_damaged_stand_record_is_refused() {
        let good = encode_stand(&row());
        assert_eq!(decode_stand(&good), Ok(row()));
        assert!(decode_stand(&good[..good.len() - 3]).is_err(), "short record");
        let mut extra = good.clone();
        extra.push(0);
        assert!(decode_stand(&extra).unwrap_err().contains("left over"));
    }
}
