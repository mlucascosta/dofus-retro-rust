//! Smoke test of the server with the whole data pack: every table is loaded exactly as the `server` binary does it
//! (`server::build_game`), nothing may fail, and a windowless client enters, creates a character, reaches the birth
//! map and walks one real exit. Does nothing without `DOFUS_RETRO_DADOS` (the pack folder); the pack is only read.

use game_server::persist;
use headless_client::{actor_cell, grid_from_pack, login, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::pathfinding::{compress, find_path, PathOptions};
use retro_protocol::ids::{BreedId, Color, Gender, ServerId};
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
use server::{build_game, Tables};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use store::Store;

const TIMEOUT: Duration = Duration::from_secs(10);
const BREED: BreedId = BreedId(8);
/// The birth map and cell of the class, and its real exit to the west (cell 405, arrival 349 on map 10327).
const BIRTH: (u32, i32) = (10294, 309);
const EXIT: (i32, u32) = (405, 10327);

#[test]
fn whole_pack_loads_and_a_client_walks_an_exit() {
    let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
    let pack = Path::new(&pack);
    let s = pack.join("servidor");
    let tables = Tables {
        pack: Some(pack.to_path_buf()),
        map_keys: Some(s.join("chaves-mapas.txt")),
        exits: Some(s.join("saidas.txt")),
        npcs: Some(s.join("npcs.txt")),
        dialogs: Some(s.join("dialogos.txt")),
        scripts: Some(s.join("roteiros-npc.txt")),
        quests: Some(s.join("missoes.txt")),
        map_positions: Some(pack.join("idioma").join("maps_pt.json")),
        monsters: Some(s.clone()),
        spells: Some(s.clone()),
        items: Some(s.join("itens.txt")),
        shops: Some(s.join("lojas.txt")),
        start: BIRTH,
        ..Tables::default()
    };
    for file in [&tables.map_keys, &tables.exits, &tables.npcs, &tables.dialogs, &tables.scripts, &tables.quests] {
        assert!(file.as_ref().unwrap().exists(), "pack file {file:?}");
    }

    let dir = std::env::temp_dir().join(format!("server-pack-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let tickets = new_shared_tickets();
    let loaded = persist::load(store).unwrap();
    let game = build_game(ServerId(601), loaded, tickets.clone(), &tables).expect("every table of the pack loads");
    assert!(game.maps.get(BIRTH.0).is_some(), "the birth map is in the pack");

    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    std::thread::spawn(move || game_server::serve(game_listener, Arc::new(game)));
    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let login_address = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::parse("smoke:pass:Tester\n").unwrap(),
        servers: vec![ServerEntry { id: ServerId(601), host: "127.0.0.1".into(), port: game_port }],
    };
    let login_state = Arc::new(LoginShared::with_tickets(config, tickets));
    std::thread::spawn(move || login_server::serve(login_listener, login_state));

    let options = Options {
        login: login_address,
        account: "smoke".into(),
        password: "pass".into(),
        name: "Fumaca".into(),
        timeout: TIMEOUT,
        ..Options::default()
    };
    let entry: GameEntry = login(&options, &mut |_| {}).unwrap();
    let mut game = Connection::connect(format!("{}:{}", entry.host, entry.port).parse().unwrap(), TIMEOUT).unwrap();
    game.wait_for("HG", TIMEOUT, |m| matches!(m, S::GameHello)).unwrap();
    game.send(&[C::SendTicket(entry.ticket)]).unwrap();
    let accepted = game.wait_for("ATK/ATE", TIMEOUT, |m| matches!(m, S::TicketAccepted(_) | S::TicketRefused)).unwrap();
    assert!(matches!(accepted, S::TicketAccepted(_)), "{accepted:?}");
    game.send(&[C::RequestRegionalVersion]).unwrap();
    game.wait_for("AV", TIMEOUT, |m| matches!(m, S::RegionalVersion(_))).unwrap();
    game.send(&[C::CreateCharacter {
        name: "Fumaca".into(),
        breed: BREED,
        gender: Gender::Male,
        colors: [Color::NONE; 3],
    }])
    .unwrap();
    game.wait_for("AAK", TIMEOUT, |m| matches!(m, S::CreationAccepted)).unwrap();
    game.send(&[C::RequestCharacters]).unwrap();
    let S::CharacterList { characters, .. } =
        game.wait_for("ALK", TIMEOUT, |m| matches!(m, S::CharacterList { .. })).unwrap()
    else {
        unreachable!()
    };
    let id = characters[0].id;
    game.send(&[C::SelectCharacter(id)]).unwrap();
    let selected = game.wait_for("ASK/ASE", TIMEOUT, |m| matches!(m, S::SelectedCharacter(_) | S::SelectionRefused));
    assert!(matches!(selected.unwrap(), S::SelectedCharacter(_)));
    game.send(&[C::CreateGame(1)]).unwrap();
    let (map, date) = match game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap() {
        S::MapData { map, data, .. } => (map.0, data.0),
        other => unreachable!("{other:?}"),
    };
    assert_eq!(map, BIRTH.0, "the character is born on the Incarnam map");
    game.seen.clear();
    game.send(&[C::RequestMapContent]).unwrap();
    game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
    assert_eq!(actor_cell(&game.seen, id.0), Some(BIRTH.1), "the character stands on the birth cell");

    // one real exit: walk onto its cell and finish the walk; the server answers with the map on the other side
    let grid = grid_from_pack(pack, BIRTH.0, &date).expect("the grid of the birth map");
    let cells = find_path(&grid, BIRTH.1, EXIT.0, &PathOptions::default()).expect("a path to the exit");
    game.send(&[C::RequestMove(compress(&grid, BIRTH.1, &cells, false).unwrap())]).unwrap();
    let moved = game.wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == id.0)).unwrap();
    let S::Movement { action, .. } = moved else { unreachable!("{moved:?}") };
    game.send(&[C::ActionFinished(action)]).unwrap();
    let changed = game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    assert!(matches!(changed, S::MapData { map, .. } if map.0 == EXIT.1), "the exit leads to map {}", EXIT.1);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
