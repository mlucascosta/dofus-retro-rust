//! The auction queue (spec 51 §11, `.auction`): the objects waiting for their turn, who has the auction trade open, and
//! the price each seller set with the command. Pure state. The trade with the auctioneer that opens the sale is not
//! ported, so a seller is marked as open by the code that will open it.

use retro_protocol::ids::CharacterId;
use std::collections::{BTreeMap, BTreeSet};

/// The lowest and the highest price a seller may ask, in kamas.
pub const MIN_PRICE: u32 = 10;
pub const MAX_PRICE: u32 = 1_000_000;
/// The most objects one seller keeps in the queue.
pub const MAX_PER_SELLER: usize = 3;

/// One object waiting for its auction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Auction {
    pub owner: CharacterId,
    pub model: u32,
    pub quantity: u32,
    pub price: u32,
}

/// What `.auction <price>` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pricing {
    /// The price is out of the limits (or not a number).
    Invalid,
    /// The seller already has `MAX_PER_SELLER` objects waiting.
    TooMany,
    /// The price was kept for the object of the trade.
    Set(u32),
}

#[derive(Debug, Default)]
pub struct Auctions {
    queue: Vec<Auction>,
    open: BTreeSet<i64>,
    pending: BTreeMap<i64, u32>,
}

impl Auctions {
    /// The seller has the auction trade open (or closed again).
    pub fn set_open(&mut self, who: CharacterId, open: bool) {
        if open {
            self.open.insert(who.0);
        } else {
            self.open.remove(&who.0);
            self.pending.remove(&who.0);
        }
    }

    pub fn is_open(&self, who: CharacterId) -> bool {
        self.open.contains(&who.0)
    }

    /// Puts an object at the end of the queue.
    pub fn push(&mut self, auction: Auction) {
        self.queue.push(auction);
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// `.auction <price>`: keeps the price of the object the seller is about to put in the trade.
    pub fn set_price(&mut self, who: CharacterId, text: &str) -> Pricing {
        let Some(price) = text.parse::<u32>().ok().filter(|p| (MIN_PRICE..=MAX_PRICE).contains(p)) else {
            return Pricing::Invalid;
        };
        if self.queue.iter().filter(|a| a.owner == who).count() >= MAX_PER_SELLER {
            return Pricing::TooMany;
        }
        self.pending.insert(who.0, price);
        Pricing::Set(price)
    }

    /// The price the seller asked for the object it is putting in.
    pub fn pending_price(&self, who: CharacterId) -> Option<u32> {
        self.pending.get(&who.0).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_needs_the_limits_and_a_seller_keeps_three_objects() {
        let mut a = Auctions::default();
        let me = CharacterId(1);
        assert_eq!(a.set_price(me, "9"), Pricing::Invalid);
        assert_eq!(a.set_price(me, "1000001"), Pricing::Invalid);
        assert_eq!(a.set_price(me, "x"), Pricing::Invalid);
        assert_eq!(a.set_price(me, "500"), Pricing::Set(500));
        assert_eq!(a.pending_price(me), Some(500));
        for _ in 0..MAX_PER_SELLER {
            a.push(Auction { owner: me, model: 1, quantity: 1, price: 10 });
        }
        assert_eq!(a.set_price(me, "500"), Pricing::TooMany);
        assert_eq!(a.set_price(CharacterId(2), "500"), Pricing::Set(500));
    }
}
