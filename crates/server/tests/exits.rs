//! Map change by an exit, over real sockets (login and game in one process, as `server` runs them). Two accounts are on
//! the first synthetic map. Bow walks onto the exit cell and the client finishes the walk: its connection is answered
//! with the map on the other side (`GDM`); Breeze, who stayed on the first map, is told Bow left (`GM|-`); Bow asks for
//! the content and stands on the arrival cell. A new connection of alfa finds Bow on the second map. The pack and the
//! exits are synthetic (made here, invented data) and written in a temporary folder.

use game_server::{maps, Shared as GameShared};
use headless_client::{actor_cell, login, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::grid::Grid;
use retro_game::synthetic;
use retro_protocol::ids::{BreedId, CellId, CharacterId, Color, Gender, ServerId};
use retro_protocol::map::ActorChange;
use retro_protocol::path::{Direction, MovePath, Step};
use retro_protocol::server::CharacterSummary;
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use store::Store;

const TIMEOUT: Duration = Duration::from_secs(5);
const PASSWORD: &str = "password";
const BREED: BreedId = BreedId(2);

/// Starts the game server (with the exits file) and the login that offers it, on free ports.
fn start(accounts: &Path, store: &Arc<Store>, pack: &Path, exits: &Path, start: (u32, i32)) -> (String, u16) {
    let tickets = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let mut game =
        GameShared::new(ServerId(601), game_server::persist::load(store.clone()).unwrap().characters, tickets.clone());
    game.maps = maps::load_with_exits(Some(pack), None, Some(exits), start).unwrap();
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

/// A new login of `account` (a new ticket), then the game connection up to the character list.
fn open_game(login_address: &str, game_port: u16, account: &str) -> (Connection, Vec<CharacterSummary>) {
    let options = Options {
        login: login_address.into(),
        account: account.into(),
        password: PASSWORD.into(),
        name: "Teste".into(),
        timeout: TIMEOUT,
        ..Options::default()
    };
    let entry: GameEntry = login(&options, &mut |_| {}).unwrap();
    assert_eq!(entry.port, game_port);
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

fn create(game: &mut Connection, name: &str) {
    game.send(&[C::CreateCharacter {
        name: name.into(),
        breed: BREED,
        gender: Gender::Male,
        colors: [Color::NONE; 3],
    }])
    .unwrap();
    game.wait_for("AAK", TIMEOUT, |m| matches!(m, S::CreationAccepted)).unwrap();
}

fn select(game: &mut Connection, id: CharacterId) {
    game.send(&[C::SelectCharacter(id)]).unwrap();
    match game.wait_for("ASK/ASE", TIMEOUT, |m| matches!(m, S::SelectedCharacter(_) | S::SelectionRefused)).unwrap() {
        S::SelectedCharacter(_) => {}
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

/// The character rows the store holds.
fn character_rows(store: &Store) -> Vec<store::CharacterRow> {
    store.load().unwrap().players.characters
}

#[test]
fn walking_onto_an_exit_changes_the_map() {
    let dir = std::env::temp_dir().join(format!("server-exits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    let exits = dir.join("exits.txt");
    std::fs::write(&accounts, format!("alfa:{PASSWORD}:Alfa\nbravo:{PASSWORD}:Bravo\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    synthetic::write_pack(&pack).unwrap();

    // the exits of the synthetic pack, written as the exits file gives them: the side is left when the destination
    // has the lower id (the maps are linked in a row, by their west and east edges)
    let maps_ = synthetic::maps();
    let mut text = String::new();
    for m in &maps_ {
        for (cell, (to, arrival)) in &m.exits {
            let side = if *to < m.plain.id { "left" } else { "right" };
            text.push_str(&format!("{}:{cell}>{to}:{arrival} {side}\n", m.plain.id));
        }
    }
    std::fs::write(&exits, text).unwrap();

    // the first map has one exit; Bow starts on a walkable cell next to it
    let first = &maps_[0];
    assert_eq!(first.exits.len(), 1, "the first map has one exit");
    let (&exit_cell, &(to_map, arrival)) = first.exits.iter().next().unwrap();
    let grid = Grid::from_cells(first.plain.width, first.plain.height, &first.plain.cells);
    let (start_cell, direction) = (0..8u8)
        .find_map(|d| {
            let n = grid.neighbor(exit_cell, d, false);
            if grid.cell(n).is_none() || !grid.walkable(n, false) || first.exits.contains_key(&n) {
                return None;
            }
            let back = (0..8u8).find(|b| grid.neighbor(n, *b, false) == exit_cell)?;
            Some((n, back))
        })
        .expect("the exit has a walkable neighbour");
    assert!(grid.walkable(exit_cell, false), "the exit cell is walkable");

    let (login_address, game_port) = start(&accounts, &store, &pack, &exits, (first.plain.id, start_cell));

    // 1. alfa creates Bow, which enters the first map on the start cell; bravo's Breeze enters there too
    let (mut arco_game, _) = open_game(&login_address, game_port, "alfa");
    create(&mut arco_game, "Bow");
    let bow = request_list(&mut arco_game)[0].id;
    select(&mut arco_game, bow);
    assert_eq!(enter_map(&mut arco_game, bow), (first.plain.id, Some(start_cell)));

    let (mut brisa_game, list) = open_game(&login_address, game_port, "bravo");
    assert!(list.is_empty());
    create(&mut brisa_game, "Breeze");
    let breeze = request_list(&mut brisa_game)[0].id;
    select(&mut brisa_game, breeze);
    assert_eq!(enter_map(&mut brisa_game, breeze), (first.plain.id, Some(start_cell)));
    assert_eq!(actor_cell(&brisa_game.seen, bow.0), Some(start_cell), "Breeze sees Bow on the first map");

    // 2. Bow walks onto the exit cell; the client finishes the walk
    let step = Step { direction: Direction::new(direction).unwrap(), cell: CellId(exit_cell as u16) };
    arco_game.send(&[C::RequestMove(MovePath(vec![step]))]).unwrap();
    let reply = arco_game
        .wait_for("GA", TIMEOUT, |m| match m {
            S::Movement { actor, .. } => *actor == bow.0,
            S::ActionRefused => true,
            _ => false,
        })
        .unwrap();
    let S::Movement { action, path, .. } = reply else { panic!("the walk was refused: {reply:?}") };
    assert_eq!(path.destination(), Some(CellId(exit_cell as u16)), "the server confirms the exit cell");
    arco_game.send(&[C::ActionFinished(action)]).unwrap();

    // 3. the answer is the map on the other side of the exit
    let data = arco_game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    let S::MapData { map, .. } = data else { unreachable!("{data:?}") };
    assert_eq!(map.0, to_map, "the exit leads to the map of the pack");

    // 4. Breeze, on the first map, is told Bow left
    let left = brisa_game
        .wait_for("GM|-", TIMEOUT, |m| {
            matches!(m, S::MapActors(changes) if matches!(changes.as_slice(), [ActorChange::Leave(id)] if *id == bow.0))
        })
        .unwrap();
    assert!(matches!(left, S::MapActors(_)));

    // 5. the content request enters Bow on the arrival cell of the second map
    arco_game.seen.clear();
    arco_game.send(&[C::RequestMapContent]).unwrap();
    arco_game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
    assert_eq!(actor_cell(&arco_game.seen, bow.0), Some(arrival), "Bow stands on the arrival cell");
    drop(arco_game);

    // 6. a new connection of alfa finds Bow on the second map, on the arrival cell, and the store keeps that place
    let (mut again, list) = open_game(&login_address, game_port, "alfa");
    assert_eq!(list.len(), 1);
    select(&mut again, bow);
    assert_eq!(enter_map(&mut again, bow), (to_map, Some(arrival)), "the reconnection enters the second map");
    assert!(
        character_rows(&store).iter().any(|c| c.place == Some((to_map, arrival))),
        "the arrival place is in the store: {:?}",
        character_rows(&store)
    );
    drop(again);
    drop(brisa_game);

    let _ = std::fs::remove_dir_all(&dir);
}

/// The real pack: every exit of the table leads to a cell that exists on a map with a grid, as in the reference (which
/// teleports without checking walkability), so none is discarded.
#[test]
fn real_pack_exits_are_all_kept() {
    let Ok(dir) = std::env::var("DOFUS_RETRO_DADOS") else { return };
    let pack = Path::new(&dir);
    let exits = pack.join("servidor/saidas.txt");
    if !exits.exists() {
        return;
    }
    let index = maps::load_with_exits(Some(pack), None, Some(&exits), game_server::DEFAULT_START).unwrap();
    assert_eq!(index.discarded_exits(), 0);
}
