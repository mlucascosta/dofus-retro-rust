//! Pieces shared by the login server and the game server (S2). When both run in the same process, they receive the
//! same [`SharedTickets`]: the login puts the ticket in, the game takes it out. Nothing is written to disk.

use std::sync::{Arc, Mutex};

pub mod random;
pub mod tickets;

pub use tickets::{Grant, TicketStore};

/// Tickets shared by the servers of one process.
pub type SharedTickets = Arc<Mutex<TicketStore>>;

pub fn new_shared_tickets() -> SharedTickets {
    Arc::new(Mutex::new(TicketStore::default()))
}
