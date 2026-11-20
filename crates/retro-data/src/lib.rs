//! Reading of the Dofus Retro 1.39.8 client data files, written from `ESPECIFICACOES/02-idioma.md` and
//! `ESPECIFICACOES/03-mapa.md`.
//!
//! - [`swf`]: opens the Flash container (with or without compression) and walks the tags; [`swf::writer`] builds
//!   synthetic files (used by the tests and by tools).
//! - [`avm1`]: runs the simple code of the data files (only pushing values and setting variables).
//! - [`value`]: the values that come out of that execution.
//! - [`lang`]: lang files and the version list; [`typed_lang`]: maps, audio, breeds, items and spells with named
//!   fields.
//! - [`map`]: map file, `mapData` decryption and cells.
//! - [`pack`]: the data pack index (every visual and sound resource, converted or pending).
//! - [`png`]: PNG reading and writing (the sheet pages).
//! - [`sheet`]: `folha-2` frame sheet, the format of all converted art (with events and attachments).
//! - [`sound`]: sound index, MP3 frames and the map music and ambience rule.
//! - [`map_graphics`]: pieces of each cell (background, ground, objects) with screen position, and where to find
//!   them in the data pack.
//! - [`effect`]: behavior of spell, aura and cinematic effects.
//! - [`layout`]: templates of the UI screens.
//! - [`destination`]: the own formats each kind of SWF is converted into (lang as JSON, plain map as text, sprite
//!   as frame sheet + mask + metadata), with reading and writing. The Rust game reads only these.

pub mod avm1;
pub mod destination;
pub mod effect;
pub mod error;
pub mod font_atlas;
pub mod lang;
pub mod layout;
pub mod map;
pub mod map_graphics;
pub mod pack;
pub mod png;
pub mod sheet;
pub mod sound;
pub mod swf;
pub mod typed_lang;
pub mod value;

pub use error::DataError;
pub use value::AvmValue;
