//! Client core, windowless and deterministic.
//!
//! - [`grid`], [`pathfinding`], [`sight`]: map geometry, path (C11), line of sight and zones (C12).
//! - [`logical`]: the logical scene (C23, no pixels); [`render2d`]: its 2D translation into a [`scene`].
//! - [`scene`]: the 2D drawing contract (ordered list of pieces); [`compositor`]: the scene in pixels, in software.
//! - [`resources`]: the data pack opened on demand; [`animation`]: frames, events and directions.
//! - [`actors`], [`state`]: actors on the map (sprites, mount, accessories, movement) and the game state.
//! - [`ui`]: login, servers, characters, creation and the game panel (C17, minimal C18).
//! - [`texts`]: every player-facing text, in Brazilian Portuguese.
//! - [`sound`]: choice of music, ambience and effects (C21), without playing.
//! - [`synthetic`]: made-up data pack for tests and demos.
pub mod actors;
pub mod animation;
pub mod compositor;
pub mod font;
pub mod grid;
pub mod logical;
pub mod pathfinding;
pub mod render2d;
pub mod resources;
pub mod scene;
pub mod sight;
pub mod sound;
pub mod state;
pub mod synthetic;
pub mod texts;
pub mod ui;
