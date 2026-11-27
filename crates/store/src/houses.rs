//! Houses and chests (spec 54), kept apart from the player tables: a house belongs to an account and is seen by every
//! character that walks past its door. [`crate::Store::put_houses`] rewrites both tables in one transaction, only the
//! rows that changed.

use crate::codec::{Reader, Writer};
use redb::TableDefinition;

/// Keyed by the number of the house (format 10).
pub(crate) const HOUSES: TableDefinition<u64, &[u8]> = TableDefinition::new("houses");
/// Keyed by the number of the chest (format 10).
pub(crate) const CHESTS: TableDefinition<u64, &[u8]> = TableDefinition::new("chests");

const NEWEST: u8 = 1;

/// What changed in one house.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HouseRow {
    pub id: u32,
    /// The account that owns it (empty: nobody).
    pub owner: String,
    /// The sale price (0: not for sale).
    pub sale: u64,
    /// The code of the door.
    pub key: String,
    /// The guild of the house (0: none) and the rights it gives.
    pub guild: u32,
    pub rights: u32,
}

/// One chest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChestRow {
    pub id: u32,
    pub house: u32,
    pub map: u32,
    pub cell: i32,
    /// The account that owns it (empty: nobody).
    pub owner: String,
    pub key: String,
    pub kamas: u64,
}

pub(crate) fn encode_house(h: &HouseRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u32(h.id).text(&h.owner).u64(h.sale).text(&h.key).u32(h.guild).u32(h.rights);
    w.finish()
}

pub(crate) fn decode_house(bytes: &[u8]) -> Result<HouseRow, String> {
    let (mut r, _) = Reader::new("houses", bytes, NEWEST)?;
    let row =
        HouseRow { id: r.u32()?, owner: r.text()?, sale: r.u64()?, key: r.text()?, guild: r.u32()?, rights: r.u32()? };
    r.done("houses")?;
    Ok(row)
}

pub(crate) fn encode_chest(c: &ChestRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u32(c.id).u32(c.house).u32(c.map).i32(c.cell).text(&c.owner).text(&c.key).u64(c.kamas);
    w.finish()
}

pub(crate) fn decode_chest(bytes: &[u8]) -> Result<ChestRow, String> {
    let (mut r, _) = Reader::new("chests", bytes, NEWEST)?;
    let row = ChestRow {
        id: r.u32()?,
        house: r.u32()?,
        map: r.u32()?,
        cell: r.i32()?,
        owner: r.text()?,
        key: r.text()?,
        kamas: r.u64()?,
    };
    r.done("chests")?;
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    fn house() -> HouseRow {
        HouseRow { id: 4, owner: "ana".into(), sale: 90_000, key: "12345678".into(), guild: 3, rights: 2 | 8 }
    }

    fn chest() -> ChestRow {
        ChestRow { id: 9, house: 4, map: 7411, cell: 300, owner: "ana".into(), key: "-".into(), kamas: 40 }
    }

    #[test]
    fn houses_and_chests_are_written_read_and_only_changed_rows_count() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.put_houses(&[house()], &[chest()]).unwrap(), 2);
        let state = store.load().unwrap();
        assert_eq!(state.houses, vec![house()]);
        assert_eq!(state.chests, vec![chest()]);
        assert_eq!(store.put_houses(&[house()], &[chest()]).unwrap(), 0, "equal rows are not written");
        let mut sold = house();
        sold.sale = 0;
        assert_eq!(store.put_houses(&[sold], &[]).unwrap(), 2, "one changed, one removed");
        assert!(store.load().unwrap().chests.is_empty());
    }
}
