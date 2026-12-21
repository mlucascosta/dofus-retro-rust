//! The loading of the game tables of the `server` binary, apart from `main` so that a test loads them the same way.

use game_server::{inventories, maps, persist, Dialogs, MonsterTable, Monsters, Npcs, Shared as GameShared};
use retro_protocol::ids::ServerId;
use server_common::SharedTickets;
use std::path::PathBuf;

/// The files and folders the game tables are read from. `None` is filled from the pack folder (`pack`, the folder with
/// `servidor/`, `idioma/` and the maps) when the file is there, else it is the built-in default of the table (empty).
#[derive(Default)]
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
    /// The folder of the gathering, craft, house, chest, dungeon, zaap, pet and paddock tables.
    pub gather: Option<PathBuf>,
    /// The place every new character starts at; `None`: each class is born on its own map (the reference's rule).
    pub start: Option<(u32, i32)>,
    pub items: Option<PathBuf>,
    pub shops: Option<PathBuf>,
    pub gives: Vec<String>,
    /// Multiplier of the chance of every rolled drop of a won fight (`None`: 1, the reference's default).
    pub drop_rate: Option<u32>,
}

impl Tables {
    /// The same tables with every unset path taken from the `servidor` folder of the pack (and `idioma/maps_pt.json`),
    /// when the file or folder exists.
    pub fn with_pack_defaults(&self) -> Tables {
        let mut t = Tables { gives: self.gives.clone(), drop_rate: self.drop_rate, ..Tables::default() };
        t.pack = self.pack.clone();
        t.start = self.start;
        let given = [
            &self.map_keys,
            &self.exits,
            &self.npcs,
            &self.dialogs,
            &self.scripts,
            &self.quests,
            &self.map_positions,
            &self.monsters,
            &self.spells,
            &self.items,
            &self.shops,
            &self.gather,
        ];
        let [map_keys, exits, npcs, dialogs, scripts, quests, positions, monsters, spells, items, shops, gather] =
            given.map(|g| g.clone());
        let from = |own: Option<PathBuf>, relative: &str| {
            own.or_else(|| self.pack.as_ref().map(|p| p.join(relative)).filter(|p| p.exists()))
        };
        t.map_keys = from(map_keys, "servidor/chaves-mapas.txt");
        t.exits = from(exits, "servidor/saidas.txt");
        t.npcs = from(npcs, "servidor/npcs.txt");
        t.dialogs = from(dialogs, "servidor/dialogos.txt");
        t.scripts = from(scripts, "servidor/roteiros-npc.txt");
        t.quests = from(quests, "servidor/missoes.txt");
        t.map_positions = from(positions, "idioma/maps_pt.json");
        t.monsters = from(monsters, "servidor");
        t.spells = from(spells, "servidor");
        t.items = from(items, "servidor/itens.txt");
        t.shops = from(shops, "servidor/lojas.txt");
        t.gather = from(gather, "servidor");
        t
    }
}

/// Loads every table and builds the game state, as the binary does before it listens.
pub fn build_game(
    server: ServerId,
    mut loaded: persist::Loaded,
    tickets: SharedTickets,
    tables: &Tables,
) -> Result<GameShared, String> {
    let tables = &tables.with_pack_defaults();
    let start = tables.start.unwrap_or(game_server::DEFAULT_START);
    let index =
        maps::load_with_exits(tables.pack.as_deref(), tables.map_keys.as_deref(), tables.exits.as_deref(), start)?;
    let index = index.load_fight_places(tables.gather.as_deref())?;
    let index = index.load_documents(tables.gather.as_deref())?;
    let mut npcs = Npcs::load(tables.npcs.as_deref())?;
    if tables.npcs.is_some() {
        npcs = npcs.with_stand_ins();
    }
    npcs.keep_maps_of(&index);
    let mut dialogs = Dialogs::load(tables.dialogs.as_deref())?;
    if tables.dialogs.is_some() {
        dialogs = dialogs.with_stand_ins();
    }
    dialogs.scripts = game_server::scripts::Scripts::load(tables.scripts.as_deref())?;
    // the rules of the dungeon NPCs (spec 50 §4), from the pack folder of the gathering tables next to the other scripts
    if let Some(folder) = tables.gather.as_deref() {
        dialogs.scripts.extend(game_server::scripts::Scripts::load(Some(&folder.join("roteiros-masmorra.txt")))?);
    }
    // the catalog tables that put monsters on the maps (heroic groups, extra monsters, bandits) need the subareas
    let catalog =
        game_server::catalogs::Catalog::load(tables.gather.as_deref()).map_err(|e| format!("catalogs: {e}"))?;
    let subareas = game_server::collectors::subareas_of(
        &game_server::collectors::load_map_positions(tables.gather.as_deref())
            .map_err(|e| format!("map positions: {e}"))?,
    );
    let dungeons =
        game_server::dungeons::Dungeons::load(tables.gather.as_deref()).map_err(|e| format!("dungeons: {e}"))?;
    let table = MonsterTable::load(tables.monsters.as_deref())?
        .with_catalog(&catalog, &subareas)
        .with_dungeon_boss(dungeons.boss());
    let spells = game_server::spells::load(tables.spells.as_deref())?;
    let shops = game_server::Shops::load(tables.shops.as_deref())?;
    let levels = game_server::Levels::load(tables.monsters.as_deref())?;
    let boost_costs = game_server::boost::BoostCosts::load(tables.monsters.as_deref())?;
    let items =
        inventories::start(&mut loaded.inventories, &loaded.characters, tables.items.as_deref(), &tables.gives)?;
    let monsters = Monsters::place(&table, &index, &npcs);
    // the maps with monsters and no cells of their own take the cells of a fight schema (when the cells walk on the grid)
    let index = index.with_schema_places(&catalog.schemas, &monsters.map_ids(), |index, map, places| {
        index.grid(map).is_some_and(|grid| {
            grid.cells.len() == 479
                && places.iter().flatten().all(|&c| grid.cell(c).is_some_and(|g| g.active && g.movement >= 1))
        })
    });

    // the login lists the characters of each account: count them now, before anyone enters the game
    {
        let mut counts: std::collections::BTreeMap<&str, u32> = std::collections::BTreeMap::new();
        for character in loaded.characters.all() {
            *counts.entry(character.account.as_str()).or_default() += 1;
        }
        let mut shared = tickets.lock().unwrap_or_else(|p| p.into_inner());
        for (account, count) in counts {
            shared.set_characters(account, server, count);
        }
        shared.mark_counted(server);
    }
    let mut game = GameShared::new(server, loaded.characters, tickets);
    game.maps = index;
    game.npcs = npcs;
    game.dialogs = dialogs;
    game.monsters = monsters;
    game.spells = spells;
    game.levels = levels;
    game.boost_costs = boost_costs;
    game.start = start;
    game.birth_by_breed = tables.start.is_none();
    game.drop_rate = tables.drop_rate.unwrap_or(1);
    game.items = items;
    game.shops = shops;
    game.inventories = std::sync::Mutex::new(loaded.inventories);
    game.banks = std::sync::Mutex::new(loaded.banks);
    game.known_zaaps = std::sync::Mutex::new(loaded.known_zaaps);
    {
        let presence = game.presence.get_mut().unwrap_or_else(|p| p.into_inner());
        presence.guilds = loaded.guilds;
        presence.collectors = loaded.collectors;
        presence.friends = loaded.friends;
        presence.enemies = loaded.enemies;
        presence.moderation = std::mem::take(&mut presence.moderation).with_ban_rows(&loaded.bans);
        presence.houses = game_server::houses::Houses::load(tables.gather.as_deref())
            .map_err(|e| format!("houses: {e}"))?
            .with_rows(&loaded.house_rows);
        presence.cell_actions = game_server::cell_actions::CellActions::load(tables.gather.as_deref())
            .map_err(|e| format!("cell actions: {e}"))?;
        presence.chests = game_server::chests::Chests::load(tables.gather.as_deref())
            .map_err(|e| format!("chests: {e}"))?
            .with_rows(&loaded.chest_rows);
        presence.merchants = game_server::persist::merchants_from_rows(&loaded.merchant_rows)
            .load_banned(tables.gather.as_deref())
            .map_err(|e| format!("merchants: {e}"))?;
        presence.markets = game_server::markets::Markets::load(tables.gather.as_deref())
            .map_err(|e| format!("markets: {e}"))?
            .with_rows(&loaded.market_rows);
        presence.catalog = catalog;
        presence.arm_bandits(&game.monsters);
        if let Some(last) = loaded.bandit_last {
            presence.bandits.restore(last);
        }
        presence.arm_boss(&game.monsters);
    }
    let gather = tables.gather.as_deref();
    game.gather = game_server::jobs::GatherTable::load(gather).map_err(|e| format!("gathering: {e}"))?;
    game.recipes = game_server::crafting::Recipes::load(gather).map_err(|e| format!("recipes: {e}"))?;
    game.paddocks = game_server::paddocks::Paddocks::load(gather).map_err(|e| format!("paddocks: {e}"))?;
    game.pets = game_server::pets::Pets::load(gather).map_err(|e| format!("pets: {e}"))?;
    game.dungeons = game_server::dungeons::Dungeons::load(gather).map_err(|e| format!("dungeons: {e}"))?;
    game.zaaps = game_server::zaaps::Zaaps::load(gather).map_err(|e| format!("zaaps: {e}"))?;
    let book = game.gathering.get_mut().unwrap_or_else(|p| p.into_inner());
    book.doors = game_server::doors::Doors::load(gather).map_err(|e| format!("doors: {e}"))?;
    game_server::gather::restore_jobs(
        &mut book.jobs,
        &game.gather,
        game.characters.get_mut().unwrap_or_else(|p| p.into_inner()).all(),
    );
    game.quest_books = loaded.quest_books;
    game.quest_books.set_min_levels(game_server::quests::min_levels());
    for quest in game_server::quests::incarnam()
        .into_iter()
        .chain(game_server::quests::astrub())
        .chain(game_server::quests::wanted())
    {
        game.quest_books.table_mut().insert(quest)?;
    }
    let hints = game_server::quests::GenericHints::load(tables.map_positions.as_deref(), tables.scripts.as_deref())?;
    let more = game_server::quests::load_table_with(tables.quests.as_deref(), &hints)?;
    for refused in game.quest_books.table_mut().merge_missing(more) {
        eprintln!("server: --quests: {refused}");
    }
    // `missoes-inicio.txt` is a rule of this port, not of the reference (author 20/12/2026, spec 46 §28). A missing
    // file starts nothing.
    let starts = tables.quests.as_ref().map(|p| p.with_file_name("missoes-inicio.txt"));
    game.quest_books.set_openings(game_server::quests::QuestOpenings::load(starts.as_deref())?);
    game.quest_books.set_conditions(game_server::quests::load_conditions(tables.quests.as_deref())?);
    game.quest_books.set_positions(game_server::quests::load_positions(tables.map_positions.as_deref())?);
    game.quest_books.set_areas(game_server::quests::load_areas(tables.map_positions.as_deref())?);
    game.quest_books.set_subareas(game_server::quests::load_subareas(tables.map_positions.as_deref())?);
    Ok(game)
}
