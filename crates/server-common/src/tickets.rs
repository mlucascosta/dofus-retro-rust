//! Game tickets: handed to the client when it chooses a server, taken back by the game server (S2). The same store
//! keeps what the two servers tell each other while they run in one process: which accounts are in a game server (the
//! login refuses a second entry and asks the first to leave) and how many characters each account has in each server.

use crate::random::Random;
use retro_protocol::ids::{ServerId, Ticket};
use retro_protocol::path::ALPHABET;
use std::collections::{HashMap, HashSet};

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
    connected: HashMap<String, ServerId>,
    kicks: HashSet<String>,
    characters: HashMap<(String, ServerId), u32>,
    counted: HashSet<ServerId>,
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

    /// The account entered a game server (its ticket was taken).
    pub fn enter(&mut self, account: &str, server: ServerId) {
        self.kicks.remove(account);
        self.connected.insert(account.to_owned(), server);
    }

    /// The connection of the account in a game server closed.
    pub fn leave(&mut self, account: &str) {
        self.connected.remove(account);
        self.kicks.remove(account);
    }

    /// The server the account is in, if any.
    pub fn connected_on(&self, account: &str) -> Option<ServerId> {
        self.connected.get(account).copied()
    }

    /// The login asks the game server to close the connection of the account (the reference's `WK`).
    pub fn ask_kick(&mut self, account: &str) {
        if self.connected.contains_key(account) {
            self.kicks.insert(account.to_owned());
        }
    }

    /// Whether a kick is waiting for the account; the request is taken out.
    pub fn take_kick(&mut self, account: &str) -> bool {
        self.kicks.remove(account)
    }

    /// How many characters the account has in the server, as the game server counted them.
    pub fn set_characters(&mut self, account: &str, server: ServerId, count: u32) {
        self.characters.insert((account.to_owned(), server), count);
    }

    /// The game server counted every account it has: an account without a count has no characters there.
    pub fn mark_counted(&mut self, server: ServerId) {
        self.counted.insert(server);
    }

    /// The count the game server gave; none when it never counted.
    pub fn characters_of(&self, account: &str, server: ServerId) -> Option<u32> {
        match self.characters.get(&(account.to_owned(), server)) {
            Some(count) => Some(*count),
            None => self.counted.contains(&server).then_some(0),
        }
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

    #[test]
    fn an_account_in_a_game_server_can_be_asked_to_leave_and_its_characters_are_counted() {
        let mut store = TicketStore::default();
        store.ask_kick("conta");
        assert!(!store.take_kick("conta"), "nobody to kick");
        store.enter("conta", ServerId(601));
        assert_eq!(store.connected_on("conta"), Some(ServerId(601)));
        store.ask_kick("conta");
        assert!(store.take_kick("conta") && !store.take_kick("conta"), "the request is taken once");
        store.leave("conta");
        assert_eq!(store.connected_on("conta"), None);
        assert_eq!(store.characters_of("conta", ServerId(601)), None);
        store.set_characters("conta", ServerId(601), 3);
        assert_eq!(store.characters_of("conta", ServerId(601)), Some(3));
        assert_eq!(store.characters_of("outra", ServerId(601)), None, "the game never counted this one");
        store.mark_counted(ServerId(601));
        assert_eq!(store.characters_of("outra", ServerId(601)), Some(0), "counted: no row means none");
    }
}
