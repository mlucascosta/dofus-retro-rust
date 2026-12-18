//! Minimal login server of Dofus Retro 1.39.8, for the Rust side (porte item S1).
//!
//! - [`config`]: accounts (`account:password:nickname` lines) and the server list (`id@host:port`).
//! - [`session`]: the state machine of one connection; it takes a line and answers with typed messages.
//! - [`tickets`]: the game tickets handed out when a server is chosen; kept for S2 to take them back.
//! - [`net`]: TCP on 127.0.0.1, one thread per connection, framing with `retro-protocol`.
//! - [`random`]: small generator for the cipher key and the tickets (not cryptographic).
//!
//! The protocol is written in `ESPECIFICACOES/40-servidor-login.md`.

pub mod config;
pub mod net;
pub mod session;
pub mod texts;

pub use server_common::{random, tickets};

pub use config::{Accounts, Config, ServerEntry};
pub use net::{serve, Shared};
pub use session::{Reply, Session};
pub use tickets::{Grant, TicketStore};
