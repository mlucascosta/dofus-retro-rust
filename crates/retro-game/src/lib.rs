//! Client core, windowless and deterministic.
//!
//! - [`grid`], [`pathfinding`], [`sight`]: map geometry, path (C11), line of sight and zones (C12).
//! - [`logical`]: the logical scene (C23, no pixels); [`render2d`]: its 2D translation into a [`scene`].
//! - [`scene`]: the 2D drawing contract (ordered list of pieces); [`compositor`]: the scene in pixels, in software.
//! - [`resources`]: the data pack opened on demand; [`animation`]: frames, events and directions.
//! - [`actors`], [`state`]: actors on the map (sprites, mount, accessories, movement) and the game state.
//! - [`fight`]: the fight on the client (C19): placement, turns, walking and casting checked before sending.
//! - [`ui`]: login, servers, characters, creation and the game panel (C17, minimal C18).
//! - [`texts`]: every player-facing text, in Brazilian Portuguese.
//! - [`sound`]: choice of music, ambience and effects (C21), without playing.
//! - [`shot`]: frames without server or window (map, fight), to check the drawing with the real pack.
//! - [`synthetic`]: made-up data pack for tests and demos.
pub mod account;
pub mod actors;
pub mod animation;
pub mod boost_cost;
pub mod character;
pub mod client_store;
pub mod compositor;
pub mod conquest;
pub mod craft_panel;
pub mod creation_ui;
pub mod dialog;
pub mod dialog_panel;
pub mod effects;
pub mod extra_panels;
pub mod fight;
pub mod fight_options;
pub mod fight_panel;
pub mod font;
pub mod gather_panel;
pub mod grid;
pub mod help_ui;
pub mod inventory_panel;
pub mod items_ui;
pub mod logical;
pub mod market;
pub mod menu_ui;
pub mod menus;
pub mod mount_panels;
pub mod particles;
pub mod pathfinding;
pub mod quest_journal;
pub mod render2d;
pub mod resources;
pub mod rest_ui;
pub mod result_ui;
pub mod scene;
pub mod shortcut_keys;
pub mod shot;
pub mod sight;
pub mod sound;
pub mod state;
pub mod synthetic;
pub mod synthetic_ui;
pub mod template;
pub mod texts;
pub mod travel_ui;
pub mod ui;
pub mod ui_roles;
pub mod window_panels;
pub mod window_ui;
pub mod windows;
