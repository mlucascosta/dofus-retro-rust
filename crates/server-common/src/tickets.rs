//! Game tickets: handed to the client when it chooses a server, taken back by the game server (S2).

use crate::random::Random;
use retro_protocol::ids::{ServerId, Ticket};
use retro_protocol::path::ALPHABET;
use std::collections::HashMap;

/// Length of a ticket, in symbols.
pub const TICKET_LENGTH: usize = 32;

/// What a ticket allows: the account that chose the server, and the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub account: String,
    pub server: ServerId,
}

#[derive(Debug, Default)]
pub struct TicketStore {
    grants: HashMap<String, Grant>,
}

impl TicketStore {
    /// Creates a ticket that is not in use yet and keeps it with the grant.
    pub fn issue(&mut self, grant: Grant, rng: &mut Random) -> Ticket {
        loop {
            let text = rng.text(TICKET_LENGTH, ALPHABET);
            if !self.grants.contains_key(&text) {
                self.grants.insert(text.clone(), grant);
                return Ticket(text);
            }
        }
    }

    /// Takes the grant out: a ticket works once.
    pub fn take(&mut self, ticket: &str) -> Option<Grant> {
        self.grants.remove(ticket)
    }

    pub fn pending(&self) -> usize {
        self.grants.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticket_works_once() {
        let mut store = TicketStore::default();
        let grant = Grant { account: "conta".into(), server: ServerId(601) };
        let t = store.issue(grant.clone(), &mut Random::with_seed(1));
        assert_eq!(t.0.len(), TICKET_LENGTH);
        assert_eq!(store.pending(), 1);
        assert_eq!(store.take(&t.0), Some(grant));
        assert_eq!(store.take(&t.0), None);
        assert_eq!(store.pending(), 0);
    }
}
