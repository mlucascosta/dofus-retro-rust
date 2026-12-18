//! Minimal game server of Dofus Retro 1.39.8, for the Rust side (porte item S2, first part).
//!
//! - [`characters`]: the characters of each account, read from a text file outside the repository.
//! - [`session`]: the state machine of one connection; it takes a line and answers with typed messages.
//! - [`net`]: TCP on 127.0.0.1, one thread per connection.
//!
//! The protocol and the limits are written in `ESPECIFICACOES/41-servidor-jogo.md`.

pub mod alignment;
pub mod auctions;
pub mod bandits;
pub mod bank;
pub mod boost;
pub mod breeding;
pub mod breeds;
pub mod catalogs;
pub mod cell_actions;
pub mod characters;
pub mod chat;
pub mod chests;
pub mod collectors;
pub mod commands;
pub mod conditions;
pub mod conquest;
pub mod crafting;
pub mod dialogs;
pub mod documents;
pub mod doors;
pub mod dungeons;
pub mod edits;
pub mod energy;
pub mod escort;
pub mod events;
pub mod experience;
pub mod fight;
pub mod fights;
pub mod forgemagic;
pub mod formulas;
pub mod friends;
pub mod gather;
pub mod gifts;
pub mod ground;
pub mod guilds;
pub mod houses;
pub mod inventories;
pub mod item_roll;
pub mod items;
pub mod jobs;
pub mod maps;
pub mod markets;
pub mod marriages;
pub mod merchants;
pub mod mimibiotes;
pub mod moderation;
pub mod monsters;
pub mod mount_colors;
pub mod mounts;
pub mod names;
pub mod net;
pub mod npcs;
pub mod objects;
pub mod obvijevans;
pub mod paddocks;
pub mod parties;
pub mod persist;
pub mod pets;
pub mod presence;
pub mod pvp;
pub mod quests;
pub mod scripts;
pub mod session;
pub mod sets;
pub mod shops;
pub mod shortcuts;
pub mod spells;
pub mod timers;
pub mod trades;
pub mod zaaps;

pub use characters::{Character, Characters};
pub use dialogs::Dialogs;
pub use experience::Levels;
pub use inventories::Inventories;
pub use items::ItemTable;
pub use maps::{birth_place, MapIndex, DEFAULT_START};
pub use monsters::{Monsters, Table as MonsterTable};
pub use net::{serve, Clock, Shared};
pub use npcs::Npcs;
pub use presence::Presence;
pub use session::{Reply, Session, World};
pub use shops::Shops;
pub use spells::Spells;
