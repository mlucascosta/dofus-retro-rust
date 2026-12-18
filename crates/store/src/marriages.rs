//! The marriages (spec 41 §35): one row per married character with the character it is married to, so a pair takes two
//! rows. The answers at a wedding in progress are not kept (a restart cancels the wedding).
//! [`crate::Store::put_marriages`] rewrites the table in one transaction, only the rows that changed.

use crate::codec::{Reader, Writer};
use redb::TableDefinition;

/// Keyed by the number of the character (format 11).
pub(crate) const MARRIAGES: TableDefinition<u64, &[u8]> = TableDefinition::new("marriages");

const NEWEST: u8 = 1;

/// One married character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarriageRow {
    pub character: i64,
    pub spouse: i64,
}

pub(crate) fn encode_marriage(m: &MarriageRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.i64(m.character).i64(m.spouse);
    w.finish()
}

pub(crate) fn decode_marriage(bytes: &[u8]) -> Result<MarriageRow, String> {
    let (mut r, _) = Reader::new("marriages", bytes, NEWEST)?;
    let row = MarriageRow { character: r.i64()?, spouse: r.i64()? };
    r.done("marriages")?;
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    #[test]
    fn marriages_are_written_read_and_ended() {
        let store = Store::in_memory().unwrap();
        let pair = [MarriageRow { character: 1, spouse: 2 }, MarriageRow { character: 2, spouse: 1 }];
        assert_eq!(store.put_marriages(&pair).unwrap(), 2);
        assert_eq!(store.load().unwrap().marriages, pair.to_vec());
        assert_eq!(store.put_marriages(&pair).unwrap(), 0, "equal rows are not written");
        assert_eq!(store.put_marriages(&[]).unwrap(), 2, "the end of a marriage removes both rows");
        assert!(store.load().unwrap().marriages.is_empty());
    }

    #[test]
    fn a_damaged_marriage_record_is_refused() {
        let good = encode_marriage(&MarriageRow { character: 3, spouse: 4 });
        assert!(decode_marriage(&good).is_ok());
        assert!(decode_marriage(&good[..good.len() - 2]).is_err());
        let mut extra = good.clone();
        extra.push(0);
        assert!(decode_marriage(&extra).unwrap_err().contains("left over"));
    }
}
