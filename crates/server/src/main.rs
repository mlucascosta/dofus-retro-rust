//! Runs the login server and the game server in one process, on 127.0.0.1, with one ticket store: the login puts the
//! tickets in, the game takes them out.
//!
//! Usage: `server --store FILE [--import-text DIR] [--server 601] [--login-port 450] [--game-port 5555]
//!                [--pack DIR] [--map-keys FILE] [--exits FILE] [--npcs FILE] [--dialogs FILE] [--monsters DIR]
//!                [--spells DIR] [--gather DIR] [--start MAP:CELL] [--items FILE] [--shops FILE]
//!                [--give CHARACTER:MODEL:QUANTITY]... [--drop-rate N]`
//! `--import-text DIR` reads the old text files of `DIR` (`accounts.txt`, `characters.txt`, `inventarios.txt`,
//! `banco.txt`) into the store once, and exits without serving (spec 49 §7).
//! Without a flag, each table is read from `--pack` (`servidor/`, `idioma/maps_pt.json`) when it is there; without `--start`
//! a new character is born on the map of its class. The login offers one game server, `--server`, at 127.0.0.1 on `--game-port`. `--pack`, `--map-keys`, `--exits`,
//! `--npcs`, `--dialogs`, `--monsters`, `--spells`, `--gather`, `--start`, `--items`, `--shops`, `--give` and
//! `--drop-rate` are the same as in `game-server`.

mod import;

use game_server::{maps, persist};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_protocol::ids::ServerId;
use retro_protocol::CLIENT_VERSION;
use server::{build_game, Tables};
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
    tables: Tables,
}

fn parse_args(mut raw: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut args = Args {
        login_port: 450,
        game_port: 5555,
        server: ServerId(601),
        store: PathBuf::new(),
        import_text: None,
        tables: Tables::default(),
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
            "--pack" => args.tables.pack = Some(value()?.into()),
            "--map-keys" => args.tables.map_keys = Some(value()?.into()),
            "--exits" => args.tables.exits = Some(value()?.into()),
            "--npcs" => args.tables.npcs = Some(value()?.into()),
            "--dialogs" => args.tables.dialogs = Some(value()?.into()),
            "--scripts" => args.tables.scripts = Some(value()?.into()),
            "--quests" => args.tables.quests = Some(value()?.into()),
            "--map-positions" => args.tables.map_positions = Some(value()?.into()),
            "--monsters" => args.tables.monsters = Some(value()?.into()),
            "--spells" => args.tables.spells = Some(value()?.into()),
            "--gather" => args.tables.gather = Some(value()?.into()),
            "--items" => args.tables.items = Some(value()?.into()),
            "--shops" => args.tables.shops = Some(value()?.into()),
            "--give" => args.tables.gives.push(value()?),
            "--drop-rate" => {
                args.tables.drop_rate = Some(value()?.parse().map_err(|_| "--drop-rate: not a number".to_owned())?)
            }
            "--start" => args.tables.start = Some(maps::parse_start(&value()?)?),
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
    let accounts = Accounts::from_store(&store).unwrap_or_else(|m| fail(m)).attach(store.clone());
    let loaded = persist::load(store).unwrap_or_else(|m| fail(m));
    let tickets = new_shared_tickets();
    let game = build_game(args.server, loaded, tickets.clone(), &args.tables).unwrap_or_else(|m| fail(m));
    let bind = |port: u16| {
        TcpListener::bind(("127.0.0.1", port)).unwrap_or_else(|e| fail(format!("cannot bind 127.0.0.1:{port}: {e}")))
    };
    let login_listener = bind(args.login_port);
    let game_listener = bind(args.game_port);

    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts,
        servers: vec![ServerEntry { id: args.server, host: "127.0.0.1".into(), port: args.game_port }],
    };
    let login = Arc::new(LoginShared::with_tickets(config, tickets.clone()));
    if !args.tables.gives.is_empty() {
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
        assert_eq!((a.tables.pack.unwrap(), a.tables.start), ("p".into(), Some((1001, 200))));
        let a = parse_args(words("--store s.redb --npcs n.txt")).unwrap();
        assert_eq!(a.tables.npcs.unwrap(), PathBuf::from("n.txt"));
        let a = parse_args(words("--store s.redb --dialogs d.txt")).unwrap();
        assert_eq!(a.tables.dialogs.unwrap(), PathBuf::from("d.txt"));
        let a = parse_args(words("--store s.redb --import-text old")).unwrap();
        assert_eq!(a.import_text.unwrap(), PathBuf::from("old"));
        let a = parse_args(words("--store s.redb --quests q.txt")).unwrap();
        assert_eq!(a.tables.quests.unwrap(), PathBuf::from("q.txt"));
        let a = parse_args(words("--store s.redb --spells s")).unwrap();
        assert_eq!(a.tables.spells.unwrap(), PathBuf::from("s"));
    }
}
