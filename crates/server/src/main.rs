//! Runs the login server and the game server in one process, on 127.0.0.1, with one ticket store: the login puts the
//! tickets in, the game takes them out.
//!
//! Usage: `server --store FILE [--import-text DIR] [--server 601] [--login-port 450] [--game-port 5555]
//!                [--pack DIR] [--map-keys FILE] [--exits FILE] [--npcs FILE] [--dialogs FILE] [--monsters DIR]
//!                [--spells DIR] [--start MAP:CELL] [--items FILE] [--shops FILE]
//!                [--give CHARACTER:MODEL:QUANTITY]...`
//! `--import-text DIR` reads the old text files of `DIR` (`accounts.txt`, `characters.txt`, `inventarios.txt`,
//! `banco.txt`) into the store once, and exits without serving (spec 49 §7).
//! The login offers one game server, `--server`, at 127.0.0.1 on `--game-port`. `--pack`, `--map-keys`, `--exits`,
//! `--npcs`, `--dialogs`, `--monsters`, `--spells`, `--start`, `--items`, `--shops` and `--give` are the same as in
//! `game-server`.

mod import;

use game_server::{inventories, maps, persist, Dialogs, MonsterTable, Monsters, Npcs, Shared as GameShared};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_protocol::ids::ServerId;
use retro_protocol::CLIENT_VERSION;
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use store::Store;

struct Args {
    login_port: u16,
    game_port: u16,
    server: ServerId,
    store: PathBuf,
    import_text: Option<PathBuf>,
    pack: Option<PathBuf>,
    map_keys: Option<PathBuf>,
    exits: Option<PathBuf>,
    npcs: Option<PathBuf>,
    dialogs: Option<PathBuf>,
    scripts: Option<PathBuf>,
    quests: Option<PathBuf>,
    map_positions: Option<PathBuf>,
    monsters: Option<PathBuf>,
    spells: Option<PathBuf>,
    start: (u32, i32),
    items: Option<PathBuf>,
    shops: Option<PathBuf>,
    gives: Vec<String>,
}

fn parse_args(mut raw: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut args = Args {
        login_port: 450,
        game_port: 5555,
        server: ServerId(601),
        store: PathBuf::new(),
        import_text: None,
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
        items: None,
        shops: None,
        gives: Vec::new(),
        start: game_server::DEFAULT_START,
    };
    let mut has_store = false;
    while let Some(flag) = raw.next() {
        let mut value = || raw.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--login-port" => {
                args.login_port = value()?.parse().map_err(|_| "--login-port: not a number".to_owned())?
            }
            "--game-port" => args.game_port = value()?.parse().map_err(|_| "--game-port: not a number".to_owned())?,
            "--server" => args.server = value()?.parse().map_err(|_| "--server: not a number".to_owned())?,
            "--import-text" => args.import_text = Some(value()?.into()),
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
            "--map-positions" => args.map_positions = Some(value()?.into()),
            "--monsters" => args.monsters = Some(value()?.into()),
            "--spells" => args.spells = Some(value()?.into()),
            "--items" => args.items = Some(value()?.into()),
            "--shops" => args.shops = Some(value()?.into()),
            "--give" => args.gives.push(value()?),
            "--start" => args.start = maps::parse_start(&value()?)?,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if !has_store {
        return Err("--store FILE is required".into());
    }
    Ok(args)
}

fn fail(message: String) -> ! {
    eprintln!("server: {message}");
    std::process::exit(2);
}

fn main() {
    let args = parse_args(std::env::args().skip(1)).unwrap_or_else(|m| fail(m));
    let store = Arc::new(Store::open(&args.store).unwrap_or_else(|m| fail(m)));
    if let Some(dir) = &args.import_text {
        let done = import::import_text(&store, dir).unwrap_or_else(|m| fail(m));
        println!(
            "server: imported {} accounts, {} characters, {} objects and {} bank balances into {}",
            done.accounts,
            done.characters,
            done.objects,
            done.banks,
            args.store.display()
        );
        return;
    }
    let accounts = Accounts::from_store(&store).unwrap_or_else(|m| fail(m));
    let mut loaded = persist::load(store).unwrap_or_else(|m| fail(m));
    let index =
        maps::load_with_exits(args.pack.as_deref(), args.map_keys.as_deref(), args.exits.as_deref(), args.start)
            .unwrap_or_else(|m| fail(m));
    let mut npcs = Npcs::load(args.npcs.as_deref()).unwrap_or_else(|m| fail(m));
    npcs.keep_maps_of(&index);
    let mut dialogs = Dialogs::load(args.dialogs.as_deref()).unwrap_or_else(|m| fail(m));
    dialogs.scripts = game_server::scripts::Scripts::load(args.scripts.as_deref()).unwrap_or_else(|m| fail(m));
    let table = MonsterTable::load(args.monsters.as_deref()).unwrap_or_else(|m| fail(m));
    let spells = game_server::spells::load(args.spells.as_deref()).unwrap_or_else(|m| fail(m));
    let shops = game_server::Shops::load(args.shops.as_deref()).unwrap_or_else(|m| fail(m));
    let levels = game_server::Levels::load(args.monsters.as_deref()).unwrap_or_else(|m| fail(m));
    let items = inventories::start(&mut loaded.inventories, &loaded.characters, args.items.as_deref(), &args.gives)
        .unwrap_or_else(|m| fail(m));
    let monsters = Monsters::place(&table, &index, &npcs);
    let bind = |port: u16| {
        TcpListener::bind(("127.0.0.1", port)).unwrap_or_else(|e| fail(format!("cannot bind 127.0.0.1:{port}: {e}")))
    };
    let login_listener = bind(args.login_port);
    let game_listener = bind(args.game_port);

    let tickets = new_shared_tickets();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts,
        servers: vec![ServerEntry { id: args.server, host: "127.0.0.1".into(), port: args.game_port }],
    };
    let login = Arc::new(LoginShared::with_tickets(config, tickets.clone()));
    let mut game = GameShared::new(args.server, loaded.characters, tickets);
    game.maps = index;
    game.npcs = npcs;
    game.dialogs = dialogs;
    game.monsters = monsters;
    game.spells = spells;
    game.levels = levels;
    game.start = args.start;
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
        game.quest_books.table_mut().insert(quest).unwrap_or_else(|m| fail(m));
    }
    let more = game_server::quests::load_table(args.quests.as_deref()).unwrap_or_else(|m| fail(m));
    for refused in game.quest_books.table_mut().merge_missing(more) {
        eprintln!("server: --quests: {refused}");
    }
    game.quest_books
        .set_positions(game_server::quests::load_positions(args.map_positions.as_deref()).unwrap_or_else(|m| fail(m)));
    game.quest_books
        .set_areas(game_server::quests::load_areas(args.map_positions.as_deref()).unwrap_or_else(|m| fail(m)));
    if !args.gives.is_empty() {
        persist::save_shared(&game).unwrap_or_else(|m| fail(m));
    }
    let game = Arc::new(game);
    std::thread::spawn(move || login_server::serve(login_listener, login));
    println!("server: login 127.0.0.1:{}, game 127.0.0.1:{} (server {})", args.login_port, args.game_port, args.server);
    game_server::serve(game_listener, game);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> impl Iterator<Item = String> + '_ {
        line.split_whitespace().map(str::to_owned)
    }

    #[test]
    fn arguments_are_read_and_checked() {
        let a = parse_args(words("--store s.redb --game-port 5600")).unwrap();
        assert_eq!((a.login_port, a.game_port, a.server.0), (450, 5600, 601));
        assert!(parse_args(words("--pack p")).is_err(), "the store is required");
        assert!(parse_args(words("--store s.redb --host 0.0.0.0")).is_err());
        let a = parse_args(words("--store s.redb --pack p --start 1001:200")).unwrap();
        assert_eq!((a.pack.unwrap(), a.start), ("p".into(), (1001, 200)));
        let a = parse_args(words("--store s.redb --npcs n.txt")).unwrap();
        assert_eq!(a.npcs.unwrap(), PathBuf::from("n.txt"));
        let a = parse_args(words("--store s.redb --dialogs d.txt")).unwrap();
        assert_eq!(a.dialogs.unwrap(), PathBuf::from("d.txt"));
        let a = parse_args(words("--store s.redb --import-text old")).unwrap();
        assert_eq!(a.import_text.unwrap(), PathBuf::from("old"));
        let a = parse_args(words("--store s.redb --quests q.txt")).unwrap();
        assert_eq!(a.quests.unwrap(), PathBuf::from("q.txt"));
        let a = parse_args(words("--store s.redb --spells s")).unwrap();
        assert_eq!(a.spells.unwrap(), PathBuf::from("s"));
    }
}
