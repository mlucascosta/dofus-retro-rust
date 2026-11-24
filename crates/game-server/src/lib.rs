//! Minimal game server of Dofus Retro 1.39.8, for the Rust side (porte item S2, first part).
//!
//! - [`characters`]: the characters of each account, read from a text file outside the repository.
//! - [`session`]: the state machine of one connection; it takes a line and answers with typed messages.
//! - [`net`]: TCP on 127.0.0.1, one thread per connection.
//!
//! The protocol and the limits are written in `ESPECIFICACOES/41-servidor-jogo.md`.

pub mod characters;
pub mod maps;
pub mod net;
pub mod presence;
pub mod session;

pub use characters::{Character, Characters};
pub use maps::{MapIndex, DEFAULT_START};
pub use net::{serve, Shared};
pub use presence::Presence;
pub use session::{Reply, Session, World};
