//! The listings of the markets (spec 41 §32), kept apart from the player tables: a listing belongs to a market (a map)
//! and to the account that put the object up for sale. [`crate::Store::put_markets`] rewrites the table in one
//! transaction, only the rows that changed. The object itself stays in the inventory table, in the name of the market.

use crate::codec::{Reader, Writer};
use redb::TableDefinition;

/// Keyed by the number of the listing.
pub(crate) const LISTINGS: TableDefinition<u64, &[u8]> = TableDefinition::new("market_listings");

const NEWEST: u8 = 1;

/// One object for sale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingRow {
    pub id: u32,
    /// The map of the market it was put up in.
    pub market: u32,
    /// The account that gets the price (and the object back when it is not sold).
    pub seller: String,
    pub price: u64,
    /// The size of the lot: 0 for one, 1 for ten, 2 for a hundred.
    pub lot: u8,
    /// The number of the object (in the inventory, owned by the market).
    pub object: u32,
    pub model: u32,
    pub effects: String,
    /// The second (server clock) the listing was made at.
    pub since: u64,
}

pub(crate) fn encode_listing(l: &ListingRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u32(l.id).u32(l.market).text(&l.seller).u64(l.price).u8(l.lot).u32(l.object).u32(l.model).text(&l.effects);
    w.u64(l.since);
    w.finish()
}

pub(crate) fn decode_listing(bytes: &[u8]) -> Result<ListingRow, String> {
    let (mut r, _) = Reader::new("market_listings", bytes, NEWEST)?;
    let row = ListingRow {
        id: r.u32()?,
        market: r.u32()?,
        seller: r.text()?,
        price: r.u64()?,
        lot: r.u8()?,
        object: r.u32()?,
        model: r.u32()?,
        effects: r.text()?,
        since: r.u64()?,
    };
    r.done("market_listings")?;
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    fn row() -> ListingRow {
        ListingRow {
            id: 3,
            market: 7100,
            seller: "ana".into(),
            price: 1200,
            lot: 1,
            object: 88,
            model: 9101,
            effects: "7e#1#2#3".into(),
            since: 500,
        }
    }

    #[test]
    fn listings_are_written_read_and_only_changed_rows_count() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.put_markets(&[row()]).unwrap(), 1);
        assert_eq!(store.load().unwrap().market_listings, vec![row()]);
        assert_eq!(store.put_markets(&[row()]).unwrap(), 0, "equal rows are not written");
        let mut cheaper = row();
        cheaper.price = 900;
        assert_eq!(store.put_markets(&[cheaper]).unwrap(), 1);
        assert_eq!(store.put_markets(&[]).unwrap(), 1, "a sold listing is removed");
        assert!(store.load().unwrap().market_listings.is_empty());
    }

    #[test]
    fn a_damaged_listing_record_is_refused() {
        let good = encode_listing(&row());
        assert_eq!(decode_listing(&good), Ok(row()));
        assert!(decode_listing(&good[..good.len() - 3]).is_err(), "short record");
        let mut extra = good.clone();
        extra.push(0);
        assert!(decode_listing(&extra).unwrap_err().contains("left over"));
    }
}
