//! Trades between two players of the same map (spec 41 §4v): the invitation, the two offers, the ready marks and the
//! open trade. Pure state: the session reads the characters and the bags, and does the swap; this file only keeps who
//! trades with whom and what each side offers. A player is busy while an invitation or a trade involves it.

use crate::presence::ConnId;
use retro_protocol::ids::CharacterId;
use std::collections::BTreeMap;

/// One player of a trade: its connection and its character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Player {
    pub conn: ConnId,
    pub character: CharacterId,
}

/// What one side puts in the trade: objects of the bag (object id to quantity), kamas, and whether it is ready.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Offer {
    pub items: BTreeMap<u32, u32>,
    pub kamas: u64,
    pub ready: bool,
}

/// An open trade. `players[0]` asked for it, `players[1]` accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
    pub players: [Player; 2],
    pub offers: [Offer; 2],
}

impl Trade {
    /// The index (0 or 1) of the side of `conn`, None when it is not in this trade.
    pub fn side(&self, conn: ConnId) -> Option<usize> {
        self.players.iter().position(|p| p.conn == conn)
    }

    /// Any change of the offers takes the ready marks of both sides back. Returns the sides that were ready.
    pub fn clear_ready(&mut self) -> Vec<bool> {
        self.offers.iter_mut().map(|o| std::mem::replace(&mut o.ready, false)).collect()
    }
}

/// The invitations waiting for an answer and the open trades of the server.
#[derive(Debug, Default)]
pub struct Trades {
    invites: Vec<(Player, Player)>,
    open: Vec<Trade>,
}

impl Trades {
    /// True when `conn` has an invitation (either way) or a trade open.
    pub fn busy(&self, conn: ConnId) -> bool {
        self.invites.iter().any(|(a, b)| a.conn == conn || b.conn == conn)
            || self.open.iter().any(|t| t.side(conn).is_some())
    }

    /// True when `conn` is in a trade that is open (the invitation alone does not count).
    pub fn is_open(&self, conn: ConnId) -> bool {
        self.open.iter().any(|t| t.side(conn).is_some())
    }

    /// `from` asks `to` for a trade. Refused when they are the same connection or either one is busy.
    pub fn invite(&mut self, from: Player, to: Player) -> bool {
        if from.conn == to.conn || self.busy(from.conn) || self.busy(to.conn) {
            return false;
        }
        self.invites.push((from, to));
        true
    }

    /// `conn` accepts the invitation it got: the trade opens and its players are returned (asker first).
    pub fn accept(&mut self, conn: ConnId) -> Option<[Player; 2]> {
        let k = self.invites.iter().position(|(_, to)| to.conn == conn)?;
        let (from, to) = self.invites.remove(k);
        let players = [from, to];
        self.open.push(Trade { players, offers: [Offer::default(), Offer::default()] });
        Some(players)
    }

    /// The open trade of `conn`, with the index of its side.
    pub fn trade_mut(&mut self, conn: ConnId) -> Option<(&mut Trade, usize)> {
        self.open.iter_mut().find_map(|t| {
            let s = t.side(conn)?;
            Some((t, s))
        })
    }

    /// Takes the open trade of `conn` out (for the swap or the end).
    pub fn take(&mut self, conn: ConnId) -> Option<Trade> {
        let k = self.open.iter().position(|t| t.side(conn).is_some())?;
        Some(self.open.remove(k))
    }

    /// `conn` leaves: its invitations and its trade end. Returns the connections of the others that were in them, to
    /// tell them the exchange ended.
    pub fn close(&mut self, conn: ConnId) -> Vec<ConnId> {
        let mut others = Vec::new();
        self.invites.retain(|(a, b)| {
            let involved = a.conn == conn || b.conn == conn;
            if involved {
                others.push(if a.conn == conn { b.conn } else { a.conn });
            }
            !involved
        });
        while let Some(trade) = self.take(conn) {
            for p in trade.players {
                if p.conn != conn {
                    others.push(p.conn);
                }
            }
        }
        others
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(conn: ConnId, character: i64) -> Player {
        Player { conn, character: CharacterId(character) }
    }

    #[test]
    fn an_invitation_makes_both_busy_until_it_is_accepted_or_closed() {
        let mut t = Trades::default();
        assert!(t.invite(player(1, 1), player(2, 2)));
        assert!(t.busy(1) && t.busy(2));
        assert!(!t.invite(player(3, 3), player(2, 2)), "busy players cannot be asked");
        assert!(!t.is_open(2), "an invitation is not a trade yet");
        assert_eq!(t.accept(2), Some([player(1, 1), player(2, 2)]));
        assert!(t.is_open(1) && t.is_open(2));
        assert_eq!(t.close(1), vec![2], "the other side is told");
        assert!(!t.busy(1) && !t.busy(2));
    }

    #[test]
    fn only_the_invited_one_accepts_and_nobody_asks_itself() {
        let mut t = Trades::default();
        assert!(!t.invite(player(1, 1), player(1, 1)));
        assert!(t.invite(player(1, 1), player(2, 2)));
        assert_eq!(t.accept(1), None, "the asker does not accept its own invitation");
        assert_eq!(t.accept(3), None);
    }

    #[test]
    fn closing_an_invitation_tells_the_other_and_frees_both() {
        let mut t = Trades::default();
        t.invite(player(1, 1), player(2, 2));
        assert_eq!(t.close(2), vec![1]);
        assert!(!t.busy(1) && !t.busy(2));
        assert!(t.close(9).is_empty());
    }

    #[test]
    fn offers_are_kept_per_side_and_a_change_clears_the_ready_marks() {
        let mut t = Trades::default();
        t.invite(player(1, 1), player(2, 2));
        t.accept(2);
        let (trade, s) = t.trade_mut(2).unwrap();
        assert_eq!(s, 1);
        trade.offers[1].items.insert(7, 2);
        trade.offers[1].ready = true;
        trade.offers[0].ready = true;
        assert_eq!(trade.clear_ready(), vec![true, true]);
        assert!(trade.offers.iter().all(|o| !o.ready));
        assert_eq!(trade.offers[1].items.get(&7), Some(&2));
        let taken = t.take(1).unwrap();
        assert_eq!(taken.offers[1].items.get(&7), Some(&2));
        assert!(!t.is_open(2));
    }
}
