//! What the players changed in the paddocks (spec 52 §7.1): the owner, the guild, the asking price and the breeding
//! objects on the cells. The table of the paddocks (`cercados.txt`) is data and is not kept; the mounts in the stable or
//! the pen are in the mount table. [`crate::Store::put_paddocks`] rewrites the table in one transaction, only the rows
//! that changed.

use crate::codec::{Reader, Writer};
use redb::TableDefinition;

/// Keyed by the number of the map of the paddock (format 11).
pub(crate) const PADDOCKS: TableDefinition<u64, &[u8]> = TableDefinition::new("paddock_states");

const NEWEST: u8 = 1;

/// A breeding object on a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectRow {
    pub cell: i32,
    pub model: u32,
    /// The character that placed it.
    pub owner: i64,
    pub durability: i32,
    pub max: i32,
}

/// One paddock with something changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaddockRow {
    pub map: u32,
    pub owner: Option<i64>,
    pub guild: Option<u32>,
    /// The asking price; none before the first purchase, 0 for not for sale.
    pub price: Option<u32>,
    pub objects: Vec<ObjectRow>,
}

pub(crate) fn encode_paddock(p: &PaddockRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u32(p.map);
    w.option(p.owner, |w, v| {
        w.i64(v);
    });
    w.option(p.guild, |w, v| {
        w.u32(v);
    });
    w.option(p.price, |w, v| {
        w.u32(v);
    });
    w.list(&p.objects, |w, o| {
        w.i32(o.cell).u32(o.model).i64(o.owner).i32(o.durability).i32(o.max);
    });
    w.finish()
}

pub(crate) fn decode_paddock(bytes: &[u8]) -> Result<PaddockRow, String> {
    let (mut r, _) = Reader::new("paddock_states", bytes, NEWEST)?;
    let map = r.u32()?;
    let owner = r.option(|r| r.i64())?;
    let guild = r.option(|r| r.u32())?;
    let price = r.option(|r| r.u32())?;
    let objects = r.list(|r| {
        Ok(ObjectRow { cell: r.i32()?, model: r.u32()?, owner: r.i64()?, durability: r.i32()?, max: r.i32()? })
    })?;
    r.done("paddock_states")?;
    Ok(PaddockRow { map, owner, guild, price, objects })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    fn row() -> PaddockRow {
        PaddockRow {
            map: 7,
            owner: Some(4),
            guild: Some(2),
            price: Some(900_000),
            objects: vec![ObjectRow { cell: 50, model: 7590, owner: 4, durability: 3, max: 5 }],
        }
    }

    #[test]
    fn paddock_states_are_written_read_and_only_changed_rows_count() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.put_paddocks(&[row()]).unwrap(), 1);
        assert_eq!(store.load().unwrap().paddocks, vec![row()]);
        assert_eq!(store.put_paddocks(&[row()]).unwrap(), 0);
        let mut worn = row();
        worn.objects[0].durability = 2;
        worn.owner = None;
        assert_eq!(store.put_paddocks(&[worn.clone()]).unwrap(), 1);
        assert_eq!(store.load().unwrap().paddocks, vec![worn]);
        assert_eq!(store.put_paddocks(&[]).unwrap(), 1);
    }

    #[test]
    fn a_damaged_paddock_record_is_refused() {
        let good = encode_paddock(&row());
        assert_eq!(decode_paddock(&good), Ok(row()));
        assert!(decode_paddock(&good[..good.len() - 3]).is_err());
        let mut extra = good.clone();
        extra.push(0);
        assert!(decode_paddock(&extra).unwrap_err().contains("left over"));
    }
}
