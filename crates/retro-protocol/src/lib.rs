//! Network protocol of Dofus Retro 1.39.8, written from `ESPECIFICACOES/01-protocolo.md`.
//!
//! - [`frame`]: cuts the byte stream into packets, both ways, in chunks and without breaking UTF-8.
//! - [`cipher`]: the password cipher with the key the login sends.
//! - [`ids`]: strong types for identifiers (map, cell, character, server, breed, color...).
//! - [`path`]: cell and direction encoding used in movement.
//! - [`map`]: actors, objects, stats, spells and chat on the map, with tolerant parsing.
//! - [`fight`]: fight messages (placement, turns, fighter states, typed fight actions).
//! - [`server`] and [`client`]: typed messages, with parsing and writing; what is unknown stays as raw text.

pub mod cipher;
pub mod client;
pub mod error;
pub mod fight;
pub mod frame;
pub mod ids;
pub mod inventory;
pub mod map;
pub mod market;
pub mod path;
pub mod server;

pub use client::{ClientMessage, ClientPhase};
pub use error::ProtocolError;
pub use frame::{Flow, FrameReader};
pub use server::ServerMessage;

/// Client version the login expects.
pub const CLIENT_VERSION: &str = "1.39.8";
