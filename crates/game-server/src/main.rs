//! Runs the game server alone on 127.0.0.1. Its ticket store is empty: a ticket only comes from a login in the same
//! process, so run `crates/server` (login and game together) to play. Here every ticket is refused.
//!
//! Usage: `game-server --store FILE [--server 601] [--port 5555] [--pack DIR] [--map-keys FILE] [--exits FILE]
//!                     [--npcs FILE] [--dialogs FILE] [--monsters DIR] [--start MAP:CELL]`
//! `--pack` is the data pack (its `mapas` folder gives the date of each map); `--map-keys` gives the keys (outside the
//! repository, `map:key` per line); `--exits` gives the exits between maps (outside the repository, see `maps::parse_exits`);
//! `--npcs` gives the NPCs of the maps (outside the repository, see `npcs`); the NPCs of a map outside the pack are left out.
//! `--dialogs` gives the dialogs with the NPCs (outside the repository, see `dialogs`); `--shops` the items the NPCs sell
//! (see `shops`).
//! `--monsters` gives the monster groups of the maps (outside the repository, a directory with `monstros.txt` and
//! `grupos-mapas.txt`, see `monsters`): one group per map of the pack that has candidates.
//! `--start` is the place of a character whose line has none.
//! `--gather` gives the gathering tables (outside the repository, a directory with the four texts of spec 46 §8; see
//! `jobs::GatherTable`) and the workshop recipes in the same folder (`receitas.txt`, spec 46 §10; see `crafting`).
//! `--items` gives the item models (outside the repository, see `items`; the generator writes `itens.txt`). The objects
//! the characters carry are kept in the store with the characters (see `persist`, spec 49).
//! `--give CHARACTER:MODEL:QUANTITY` (repeatable) puts an object in the bag of a character when the server starts,
//! for tests only: the model must be in the `--items` table, and the object is written to the store.
//! `--drop-rate N` multiplies the chance of every rolled drop of a won fight (the reference's `rate.drop`, default 1).

use game_server::{inventories, maps, persist, Dialogs, MonsterTable, Monsters, Npcs, Shared, Shops};
use retro_protocol::ids::ServerId;
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use store::Store;

struct Args {
    port: u16,
    server: ServerId,
    store: PathBuf,
    pack: Option<PathBuf>,
    map_keys: Option<PathBuf>,
    exits: Option<PathBuf>,
    npcs: Option<PathBuf>,
    dialogs: Option<PathBuf>,
    scripts: Option<PathBuf>,
    quests: Option<PathBuf>,
    shops: Option<PathBuf>,
    monsters: Option<PathBuf>,
    start: (u32, i32),
    items: Option<PathBuf>,
    gather: Option<PathBuf>,
    gives: Vec<String>,
    drop_rate: u32,
}

fn parse_args(mut raw: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut args = Args {
        port: 5555,
        server: ServerId(601),
        store: PathBuf::new(),
        pack: None,
        map_keys: None,
        exits: None,
        npcs: None,
        dialogs: None,
        scripts: None,
        quests: None,
        shops: None,
        monsters: None,
        start: game_server::DEFAULT_START,
        items: None,
        gather: None,
        gives: Vec::new(),
        drop_rate: 1,
    };
    let mut has_store = false;
    while let Some(flag) = raw.next() {
        let mut value = || raw.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--port" => args.port = value()?.parse().map_err(|_| "--port: not a number".to_owned())?,
            "--server" => args.server = value()?.parse().map_err(|_| "--server: not a number".to_owned())?,
            "--store" => {
                args.store = value()?.into();
                has_store = true;
            }
            "--pack" => args.pack = Some(value()?.into()),
            "--map-keys" => args.map_keys = Some(value()?.into()),
            "--exits" => args.exits = Some(value()?.into()),
            "--npcs" => args.npcs = Some(value()?.into()),
            "--dialogs" => args.dialogs = Some(value()?.into()),
            "--scripts" => args.scripts = Some(value()?.into()),
            "--quests" => args.quests = Some(value()?.into()),
            "--shops" => args.shops = Some(value()?.into()),
            "--monsters" => args.monsters = Some(value()?.into()),
            "--start" => args.start = maps::parse_start(&value()?)?,
            "--items" => args.items = Some(value()?.into()),
            "--gather" => args.gather = Some(value()?.into()),
            "--give" => args.gives.push(value()?),
            "--drop-rate" => args.drop_rate = value()?.parse().map_err(|_| "--drop-rate: not a number".to_owned())?,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if !has_store {
        return Err("--store FILE is required".into());
    }
    Ok(args)
}

fn main() {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let store = match Store::open(&args.store) {
        Ok(store) => Arc::new(store),
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let mut loaded = match persist::load(store) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let items =
        match inventories::start(&mut loaded.inventories, &loaded.characters, args.items.as_deref(), &args.gives) {
            Ok(items) => items,
            Err(message) => {
                eprintln!("game-server: {message}");
                std::process::exit(2);
            }
        };
    let index = match maps::load_with_exits(
        args.pack.as_deref(),
        args.map_keys.as_deref(),
        args.exits.as_deref(),
        args.start,
    ) {
        Ok(index) => index,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let index = match index.load_documents(args.gather.as_deref()) {
        Ok(index) => index,
        Err(message) => {
            eprintln!("game-server: --gather (documents): {message}");
            std::process::exit(2);
        }
    };
    let mut npcs = match Npcs::load(args.npcs.as_deref()) {
        Ok(npcs) if args.npcs.is_some() => npcs.with_stand_ins(),
        Ok(npcs) => npcs,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let shops = match Shops::load(args.shops.as_deref()) {
        Ok(shops) => shops,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let dialogs = match Dialogs::load(args.dialogs.as_deref()) {
        Ok(dialogs) if args.dialogs.is_some() => dialogs.with_stand_ins(),
        Ok(dialogs) => dialogs,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let mut dialogs = dialogs;
    match game_server::scripts::Scripts::load(args.scripts.as_deref()) {
        Ok(scripts) => dialogs.scripts = scripts,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    }
    let left_out = npcs.keep_maps_of(&index);
    let catalog = match game_server::catalogs::Catalog::load(args.gather.as_deref()) {
        Ok(catalog) => catalog,
        Err(e) => {
            eprintln!("game-server: --gather (catalogs): {e}");
            std::process::exit(1);
        }
    };
    let positions = match game_server::collectors::load_map_positions(args.gather.as_deref()) {
        Ok(positions) => positions,
        Err(e) => {
            eprintln!("game-server: --gather (map positions): {e}");
            std::process::exit(1);
        }
    };
    let dungeon_boss = match game_server::dungeons::Dungeons::load(args.gather.as_deref()) {
        Ok(dungeons) => dungeons.boss().cloned(),
        Err(e) => {
            eprintln!("game-server: --gather (dungeons): {e}");
            std::process::exit(1);
        }
    };
    let table = match MonsterTable::load(args.monsters.as_deref()).map(|t| {
        t.with_catalog(&catalog, &game_server::collectors::subareas_of(&positions))
            .with_dungeon_boss(dungeon_boss.as_ref())
    }) {
        Ok(table) => table,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let levels = match game_server::Levels::load(args.monsters.as_deref()) {
        Ok(levels) => levels,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let boost_costs = match game_server::boost::BoostCosts::load(args.monsters.as_deref()) {
        Ok(costs) => costs,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let monsters = Monsters::place(&table, &index, &npcs);
    let listener = match TcpListener::bind(("127.0.0.1", args.port)) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("game-server: cannot bind 127.0.0.1:{}: {e}", args.port);
            std::process::exit(1);
        }
    };
    println!(
        "game-server listening on 127.0.0.1:{} (server {}), no login: no ticket is accepted; {} maps in the pack",
        args.port,
        args.server,
        index.len()
    );
    let mut shared = Shared::new(args.server, loaded.characters, new_shared_tickets());
    shared.maps = index;
    shared.levels = levels;
    shared.boost_costs = boost_costs;
    shared.drop_rate = args.drop_rate;
    shared.start = args.start;
    println!("game-server: {} NPCs on the pack's maps ({left_out} outside the pack left out)", npcs.len());
    shared.npcs = npcs;
    println!("game-server: {} dialogs of NPC models, {} questions", dialogs.models(), dialogs.questions());
    shared.dialogs = dialogs;
    println!("game-server: {} NPC models with a shop", shops.len());
    shared.shops = shops;
    println!("game-server: {} monster groups of {} candidate maps", monsters.len(), table.maps.len());
    shared.monsters = monsters;
    println!("game-server: {} item models, {} objects in the store", items.len(), loaded.inventories.len());
    shared.items = items;
    shared.inventories = Mutex::new(loaded.inventories);
    shared.banks = Mutex::new(loaded.banks);
    shared.known_zaaps = Mutex::new(loaded.known_zaaps);
    shared.quest_books = loaded.quest_books;
    shared.quest_books.set_min_levels(game_server::quests::min_levels());
    for quest in game_server::quests::incarnam()
        .into_iter()
        .chain(game_server::quests::astrub())
        .chain(game_server::quests::wanted())
    {
        shared.quest_books.table_mut().insert(quest).expect("Incarnam quest is well formed");
    }
    match game_server::quests::load_table(args.quests.as_deref()) {
        Ok(more) => {
            for refused in shared.quest_books.table_mut().merge_missing(more) {
                eprintln!("game-server: --quests: {refused}");
            }
        }
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    }
    {
        let presence = shared.presence.get_mut().unwrap_or_else(|p| p.into_inner());
        presence.guilds = loaded.guilds;
        presence.collectors = loaded.collectors;
        presence.marriages = loaded.marriages;
        presence.gifts = loaded.gifts;
        presence.eaten = loaded.eaten;
        presence.chat = std::mem::take(&mut presence.chat).with_rows(&loaded.channels);
        presence.shortcuts = loaded.shortcuts;
        presence.friends = loaded.friends;
        presence.enemies = loaded.enemies;
        presence.moderation = std::mem::take(&mut presence.moderation).with_ban_rows(&loaded.bans);
        presence.houses = match game_server::houses::Houses::load(args.gather.as_deref()) {
            Ok(houses) => houses.with_rows(&loaded.house_rows),
            Err(e) => {
                eprintln!("game-server: --gather (houses): {e}");
                std::process::exit(1);
            }
        };
        presence.chests = match game_server::chests::Chests::load(args.gather.as_deref()) {
            Ok(chests) => chests.with_rows(&loaded.chest_rows),
            Err(e) => {
                eprintln!("game-server: --gather (chests): {e}");
                std::process::exit(1);
            }
        };
        presence.merchants = match game_server::persist::merchants_from_rows(&loaded.merchant_rows)
            .load_banned(args.gather.as_deref())
        {
            Ok(merchants) => merchants.with_public(&loaded.workshops),
            Err(e) => {
                eprintln!("game-server: --gather (merchants): {e}");
                std::process::exit(1);
            }
        };
        presence.markets = match game_server::markets::Markets::load(args.gather.as_deref()) {
            Ok(markets) => markets.with_rows(&loaded.market_rows).with_sale_rows(&loaded.sales),
            Err(e) => {
                eprintln!("game-server: --gather (markets): {e}");
                std::process::exit(1);
            }
        };
        presence.map_subareas = game_server::collectors::subareas_of(&positions);
        presence.map_positions = positions;
        presence.conquest = {
            let mut conquest = game_server::conquest::Conquest::default();
            if let Err(e) = conquest.load(args.gather.as_deref()) {
                eprintln!("game-server: --gather (subareas): {e}");
                std::process::exit(1);
            }
            conquest.with_rows(&loaded.prisms, &loaded.conquest_sides)
        };
        presence.catalog = catalog;
        presence.arm_bandits(&shared.monsters);
        if let Some(last) = loaded.bandit_last {
            presence.bandits.restore(last);
        }
        presence.arm_boss(&shared.monsters);
    }
    shared.gather = match game_server::jobs::GatherTable::load(args.gather.as_deref()) {
        Ok(table) => table,
        Err(e) => {
            eprintln!("game-server: --gather: {e}");
            std::process::exit(1);
        }
    };
    shared.recipes = match game_server::crafting::Recipes::load(args.gather.as_deref()) {
        Ok(recipes) => recipes,
        Err(e) => {
            eprintln!("game-server: --gather (recipes): {e}");
            std::process::exit(1);
        }
    };
    shared.paddocks = match game_server::paddocks::Paddocks::load(args.gather.as_deref()) {
        Ok(paddocks) => paddocks,
        Err(e) => {
            eprintln!("game-server: --gather (paddocks): {e}");
            std::process::exit(1);
        }
    };
    shared.pets = match game_server::pets::Pets::load(args.gather.as_deref()) {
        Ok(pets) => pets,
        Err(e) => {
            eprintln!("game-server: --gather (pets): {e}");
            std::process::exit(1);
        }
    };
    shared.dungeons = match game_server::dungeons::Dungeons::load(args.gather.as_deref()) {
        Ok(dungeons) => dungeons,
        Err(e) => {
            eprintln!("game-server: --gather (dungeons): {e}");
            std::process::exit(1);
        }
    };
    shared.zaaps = match game_server::zaaps::Zaaps::load(args.gather.as_deref()) {
        Ok(zaaps) => zaaps,
        Err(e) => {
            eprintln!("game-server: --gather (zaaps): {e}");
            std::process::exit(1);
        }
    };
    let book = shared.gathering.get_mut().unwrap_or_else(|p| p.into_inner());
    book.doors = match game_server::doors::Doors::load(args.gather.as_deref()) {
        Ok(doors) => doors,
        Err(e) => {
            eprintln!("game-server: --gather (doors): {e}");
            std::process::exit(1);
        }
    };
    game_server::gather::restore_jobs(
        &mut book.jobs,
        &shared.gather,
        shared.characters.get_mut().unwrap_or_else(|p| p.into_inner()).all(),
    );
    book.jobs.restore_options(&loaded.job_options);
    if !args.gives.is_empty() {
        if let Err(message) = persist::save_shared(&shared) {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    }
    game_server::serve(listener, Arc::new(shared));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> impl Iterator<Item = String> + '_ {
        line.split_whitespace().map(str::to_owned)
    }

    #[test]
    fn arguments_are_read_and_checked() {
        let a = parse_args(words("--store s.redb --port 5600 --server 602")).unwrap();
        assert_eq!((a.port, a.server.0), (5600, 602));
        assert!(parse_args(words("--port 5600")).is_err());
        assert!(parse_args(words("--store s.redb --host 0.0.0.0")).is_err());
        let a = parse_args(words("--store s.redb --pack p --map-keys k --start 1001:200")).unwrap();
        assert_eq!((a.pack.unwrap(), a.map_keys.unwrap(), a.start), ("p".into(), "k".into(), (1001, 200)));
        assert!(parse_args(words("--store s.redb --start 1001")).is_err());
        let a = parse_args(words("--store s.redb --npcs n.txt")).unwrap();
        assert_eq!(a.npcs.unwrap(), PathBuf::from("n.txt"));
        let a = parse_args(words("--store s.redb --dialogs d.txt")).unwrap();
        assert_eq!(a.dialogs.unwrap(), PathBuf::from("d.txt"));
        let a = parse_args(words("--store s.redb --items i.txt --give Ana:9001:2 --give Bia:9002:1")).unwrap();
        assert_eq!(a.items.unwrap(), PathBuf::from("i.txt"));
        assert_eq!(a.gives.len(), 2);
    }
}
