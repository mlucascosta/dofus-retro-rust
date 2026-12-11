//! The loading of the game tables of the `server` binary, apart from `main` so that a test loads them the same way.

use game_server::{inventories, maps, persist, Dialogs, MonsterTable, Monsters, Npcs, Shared as GameShared};
use retro_protocol::ids::ServerId;
use server_common::SharedTickets;
use std::path::PathBuf;

/// The files and folders the game tables are read from; `None` is the built-in default of each table.
pub struct Tables {
    pub pack: Option<PathBuf>,
    pub map_keys: Option<PathBuf>,
    pub exits: Option<PathBuf>,
    pub npcs: Option<PathBuf>,
    pub dialogs: Option<PathBuf>,
    pub scripts: Option<PathBuf>,
    pub quests: Option<PathBuf>,
    pub map_positions: Option<PathBuf>,
    pub monsters: Option<PathBuf>,
    pub spells: Option<PathBuf>,
    pub start: (u32, i32),
    pub items: Option<PathBuf>,
    pub shops: Option<PathBuf>,
    pub gives: Vec<String>,
}

impl Default for Tables {
    fn default() -> Self {
        Tables {
            pack: None,
            map_keys: None,
            exits: None,
            npcs: None,
            dialogs: None,
            scripts: None,
            quests: None,
            map_positions: None,
            monsters: None,
            spells: None,
            start: game_server::DEFAULT_START,
            items: None,
            shops: None,
            gives: Vec::new(),
        }
    }
}

/// Loads every table and builds the game state, as the binary does before it listens.
pub fn build_game(
    server: ServerId,
    mut loaded: persist::Loaded,
    tickets: SharedTickets,
    tables: &Tables,
) -> Result<GameShared, String> {
    let index = maps::load_with_exits(
        tables.pack.as_deref(),
        tables.map_keys.as_deref(),
        tables.exits.as_deref(),
        tables.start,
    )?;
    let mut npcs = Npcs::load(tables.npcs.as_deref())?;
    npcs.keep_maps_of(&index);
    let mut dialogs = Dialogs::load(tables.dialogs.as_deref())?;
    dialogs.scripts = game_server::scripts::Scripts::load(tables.scripts.as_deref())?;
    let table = MonsterTable::load(tables.monsters.as_deref())?;
    let spells = game_server::spells::load(tables.spells.as_deref())?;
    let shops = game_server::Shops::load(tables.shops.as_deref())?;
    let levels = game_server::Levels::load(tables.monsters.as_deref())?;
    let items =
        inventories::start(&mut loaded.inventories, &loaded.characters, tables.items.as_deref(), &tables.gives)?;
    let monsters = Monsters::place(&table, &index, &npcs);

    let mut game = GameShared::new(server, loaded.characters, tickets);
    game.maps = index;
    game.npcs = npcs;
    game.dialogs = dialogs;
    game.monsters = monsters;
    game.spells = spells;
    game.levels = levels;
    game.start = tables.start;
    game.items = items;
    game.shops = shops;
    game.inventories = std::sync::Mutex::new(loaded.inventories);
    game.banks = std::sync::Mutex::new(loaded.banks);
    game.known_zaaps = std::sync::Mutex::new(loaded.known_zaaps);
    game.quest_books = loaded.quest_books;
    game.quest_books.set_min_levels(game_server::quests::min_levels());
    for quest in game_server::quests::incarnam()
        .into_iter()
        .chain(game_server::quests::astrub())
        .chain(game_server::quests::wanted())
    {
        game.quest_books.table_mut().insert(quest)?;
    }
    let more = game_server::quests::load_table(tables.quests.as_deref())?;
    for refused in game.quest_books.table_mut().merge_missing(more) {
        eprintln!("server: --quests: {refused}");
    }
    game.quest_books.set_positions(game_server::quests::load_positions(tables.map_positions.as_deref())?);
    game.quest_books.set_areas(game_server::quests::load_areas(tables.map_positions.as_deref())?);
    Ok(game)
}
