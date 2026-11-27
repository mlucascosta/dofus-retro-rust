//! End to end on 127.0.0.1 with free ports, in one process: login and game server share the ticket store, as `server`
//! runs them. The client is the `headless-client` library and the protocol messages.
//!
//! Conversation: login, server choice, empty list, creation, list with the character, selection, map entry, one cell
//! walk (checked by the server and kept in the characters file), disconnection, reconnection on the kept cell, deletion,
//! empty list. Accounts, characters and the map pack are written in a temporary folder. The pack is synthetic (made
//! here, invented data), never the data of the original game.

use game_server::{maps, Shared as GameShared};
use headless_client::{actor_cell, login, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::grid::Grid;
use retro_game::synthetic;
use retro_protocol::ids::{BreedId, CellId, CharacterId, Color, Gender, ServerId};
use retro_protocol::path::{Direction, MovePath, Step};
use retro_protocol::server::{CharacterSummary, SelectedCharacter};
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use store::Store;

const TIMEOUT: Duration = Duration::from_secs(5);
const ACCOUNT: &str = "acct1";
const PASSWORD: &str = "pass1";
const NAME: &str = "Tester";
const BREED: BreedId = BreedId(2);

/// Starts the game server and the login that offers it, on free ports. Returns the login address and the game port.
fn start(accounts: &Path, store: &Arc<Store>, pack: &Path, start: (u32, i32)) -> (String, u16) {
    let tickets = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let characters = game_server::persist::load(store.clone()).unwrap().characters;
    let mut game = GameShared::new(ServerId(601), characters, tickets.clone());
    game.maps = maps::load(Some(pack), None, start).unwrap();
    game.start = start;
    std::thread::spawn(move || game_server::serve(game_listener, Arc::new(game)));

    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let login_address = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::parse(&std::fs::read_to_string(accounts).unwrap()).unwrap(),
        servers: vec![ServerEntry { id: ServerId(601), host: "127.0.0.1".into(), port: game_port }],
    };
    let login = Arc::new(LoginShared::with_tickets(config, tickets));
    std::thread::spawn(move || login_server::serve(login_listener, login));
    (login_address, game_port)
}

fn options(login_address: &str) -> Options {
    Options {
        login: login_address.into(),
        account: ACCOUNT.into(),
        password: PASSWORD.into(),
        name: NAME.into(),
        timeout: TIMEOUT,
        ..Options::default()
    }
}

/// A new login (a new ticket), then the game connection up to the character list: hello, ticket, version, list.
fn open_game(login_address: &str, game_port: u16) -> (Connection, Vec<CharacterSummary>) {
    let entry: GameEntry = login(&options(login_address), &mut |_| {}).unwrap();
    assert_eq!((entry.host.as_str(), entry.port), ("127.0.0.1", game_port));
    let mut game = Connection::connect(format!("{}:{}", entry.host, entry.port).parse().unwrap(), TIMEOUT).unwrap();
    game.wait_for("HG", TIMEOUT, |m| matches!(m, S::GameHello)).unwrap();
    game.send(&[C::SendTicket(entry.ticket)]).unwrap();
    let accepted = game.wait_for("ATK/ATE", TIMEOUT, |m| matches!(m, S::TicketAccepted(_) | S::TicketRefused)).unwrap();
    assert!(matches!(accepted, S::TicketAccepted(_)), "the ticket of a new login is accepted: {accepted:?}");
    game.send(&[C::RequestRegionalVersion]).unwrap();
    game.wait_for("AV", TIMEOUT, |m| matches!(m, S::RegionalVersion(_))).unwrap();
    let list = request_list(&mut game);
    (game, list)
}

fn request_list(game: &mut Connection) -> Vec<CharacterSummary> {
    game.send(&[C::RequestCharacters]).unwrap();
    match game.wait_for("ALK", TIMEOUT, |m| matches!(m, S::CharacterList { .. })).unwrap() {
        S::CharacterList { characters, .. } => characters,
        other => unreachable!("{other:?}"),
    }
}

fn select(game: &mut Connection, id: CharacterId) -> SelectedCharacter {
    game.send(&[C::SelectCharacter(id)]).unwrap();
    match game.wait_for("ASK/ASE", TIMEOUT, |m| matches!(m, S::SelectedCharacter(_) | S::SelectionRefused)).unwrap() {
        S::SelectedCharacter(selected) => selected,
        other => panic!("the character was not selected: {other:?}"),
    }
}

/// Enters the game with the selected character; returns the map and the cell where the character stands.
fn enter_map(game: &mut Connection, id: CharacterId) -> (u32, Option<i32>) {
    game.send(&[C::CreateGame(1)]).unwrap();
    let map = match game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap() {
        S::MapData { map, .. } => map.0,
        other => unreachable!("{other:?}"),
    };
    game.seen.clear();
    game.send(&[C::RequestMapContent]).unwrap();
    game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
    (map, actor_cell(&game.seen, id.0))
}

/// The map content request, answered after everything sent before it: a sync point on the game connection.
fn sync(game: &mut Connection) {
    game.seen.clear();
    game.send(&[C::RequestMapContent]).unwrap();
    game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
}

/// Asks to delete a character from `game` and returns the list the server sends back. The server refuses a deletion while
/// the character is in the game through a connection it has not finished closing (that connection is closed on the
/// server's own thread, after the client has dropped it), so the request is sent again after a refusal, for up to ten
/// seconds. Only the refusal is retried: the first answer that is not a refusal is the one checked.
fn delete_when_released(game: &mut Connection, id: CharacterId) -> Vec<CharacterSummary> {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        game.send(&[C::DeleteCharacter { id, answer: String::new() }]).unwrap();
        match game.wait_for("ALK/ADE", TIMEOUT, |m| matches!(m, S::CharacterList { .. } | S::DeletionRefused)).unwrap()
        {
            S::CharacterList { characters, .. } => return characters,
            S::DeletionRefused => {
                assert!(Instant::now() < end, "the character is still refused for its deletion after ten seconds");
                std::thread::sleep(Duration::from_millis(10));
            }
            other => panic!("the character was not deleted: {other:?}"),
        }
    }
}

/// The character rows the store holds.
fn character_rows(store: &Store) -> Vec<store::CharacterRow> {
    store.load().unwrap().players.characters
}

#[test]
fn create_enter_walk_reconnect_and_delete() {
    let dir = std::env::temp_dir().join(format!("server-end-to-end-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    synthetic::write_pack(&pack).unwrap();

    let synth = synthetic::maps().remove(0);
    let (map, from) = (synth.plain.id, synth.input);
    let (login_address, game_port) = start(&accounts, &store, &pack, (map, from));

    // 1. empty list
    let (mut game, list) = open_game(&login_address, game_port);
    assert!(list.is_empty(), "a new account has no character: {list:?}");

    // 2. creation, then the list with the character
    game.send(&[C::CreateCharacter {
        name: NAME.into(),
        breed: BREED,
        gender: Gender::Male,
        colors: [Color::NONE; 3],
    }])
    .unwrap();
    game.wait_for("AAK", TIMEOUT, |m| matches!(m, S::CreationAccepted)).unwrap();
    let list = request_list(&mut game);
    let names: Vec<&str> = list.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, [NAME], "the list has the created character");
    let id = list[0].id;
    assert_eq!(character_rows(&store).len(), 1, "the creation is written to the store");

    // 3. selection and map entry, with the start cell of the pack
    let selected = select(&mut game, id);
    assert_eq!((selected.name.as_str(), selected.level, selected.breed), (NAME, 1, i32::from(BREED.0)));
    let (entered, cell) = enter_map(&mut game, id);
    assert_eq!(entered, map, "the map of the start place");
    assert_eq!(cell, Some(from), "the character stands on the start cell");

    // 4. one cell walk, checked by the server
    let grid = Grid::from_cells(synth.plain.width, synth.plain.height, &synth.plain.cells);
    let (direction, target) = (0..8u8)
        .map(|d| (d, grid.neighbor(from, d, false)))
        .find(|(_, n)| grid.cell(*n).is_some() && grid.walkable(*n, false))
        .expect("the start cell has a walkable neighbour");
    let step = Step { direction: Direction::new(direction).unwrap(), cell: CellId(target as u16) };
    game.send(&[C::RequestMove(MovePath(vec![step]))]).unwrap();
    let reply = game
        .wait_for("GA", TIMEOUT, |m| match m {
            S::Movement { actor, .. } => *actor == id.0,
            S::ActionRefused => true,
            _ => false,
        })
        .unwrap();
    let S::Movement { action, path, .. } = reply else { panic!("the walk was refused: {reply:?}") };
    assert_eq!(path.destination(), Some(CellId(target as u16)), "the server confirms the cell");
    game.send(&[C::ActionFinished(action)]).unwrap();
    sync(&mut game);

    // the end cell is written to the store, on the row of the character
    let rows = character_rows(&store);
    assert_eq!(rows[0].place, Some((map, target)), "the place is kept in the store: {rows:?}");
    drop(game);

    // 5. reconnection: a new connection finds the character on the kept cell
    let (mut game, list) = open_game(&login_address, game_port);
    assert_eq!(list.len(), 1);
    let id = list[0].id;
    select(&mut game, id);
    let (entered, cell) = enter_map(&mut game, id);
    assert_eq!((entered, cell), (map, Some(target)), "the reconnection enters on the kept cell");
    drop(game);

    // 6. deletion, from a connection that has not chosen the character; the list is empty afterwards
    let (mut game, list) = open_game(&login_address, game_port);
    let id = list[0].id;
    let list = delete_when_released(&mut game, id);
    assert!(list.is_empty(), "the list is empty after the deletion: {list:?}");
    assert!(character_rows(&store).is_empty(), "the row is gone from the store");

    // deleting it again is refused: there is no such character any more
    game.send(&[C::DeleteCharacter { id, answer: String::new() }]).unwrap();
    game.wait_for("ADE", TIMEOUT, |m| matches!(m, S::DeletionRefused)).unwrap();
    drop(game);

    let _ = std::fs::remove_dir_all(&dir);
}
