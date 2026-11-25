//! End to end on 127.0.0.1 with free ports, in one process: the login and the game server share the ticket store. The
//! client is the `headless-client` library: login, then the game (ticket, list, choice).

use game_server::{Characters, MapIndex, Shared as GameShared};
use headless_client::{choose_character, login, probe, Connection, GameEntry, Options, StepTarget};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::grid::Grid;
use retro_game::synthetic;
use retro_protocol::ids::{ServerId, Ticket};
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
use server_common::{new_shared_tickets, SharedTickets};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

const CHARACTERS: &str = "conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:255:-1:-1\noutra:Stranger:1:0:1:-1:-1:-1\n";

/// Starts the game server, then the login that offers it. Returns the login address, the game port and the tickets.
fn start() -> (String, u16, SharedTickets) {
    start_with(|_| {})
}

/// Same, with the game server set up by `setup` (maps, start place).
fn start_with(setup: impl FnOnce(&mut GameShared)) -> (String, u16, SharedTickets) {
    let tickets = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let characters = Characters::parse(CHARACTERS).unwrap();
    let mut shared = GameShared::new(ServerId(601), characters, tickets.clone());
    setup(&mut shared);
    let game = Arc::new(shared);
    std::thread::spawn(move || game_server::serve(game_listener, game));

    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::parse("conta:password:Nick\noutra:outra:Other").unwrap(),
        servers: vec![ServerEntry::parse(&format!("601@127.0.0.1:{game_port}")).unwrap()],
    };
    let login = Arc::new(LoginShared::with_tickets(config, tickets.clone()));
    std::thread::spawn(move || login_server::serve(login_listener, login));
    (address, game_port, tickets)
}

fn options(address: &str, name: &str) -> Options {
    Options {
        login: address.into(),
        account: "conta".into(),
        password: "password".into(),
        name: name.into(),
        timeout: Duration::from_secs(5),
        ..Options::default()
    }
}

/// Opens the game connection with `ticket` and reads the answer to it.
fn ticket_answer(port: u16, ticket: &str) -> S {
    let mut game = Connection::connect(format!("127.0.0.1:{port}").parse().unwrap(), Duration::from_secs(5)).unwrap();
    game.wait_for("HG", Duration::from_secs(5), |m| matches!(m, S::GameHello)).unwrap();
    game.send(&[C::SendTicket(Ticket(ticket.into()))]).unwrap();
    game.wait_for("ATK/ATE", Duration::from_secs(5), |m| matches!(m, S::TicketAccepted(_) | S::TicketRefused)).unwrap()
}

#[test]
fn client_goes_from_login_to_the_character_choice() {
    let (address, game_port, _) = start();
    let o = options(&address, "Breeze");
    let entry = login(&o, &mut |_| {}).unwrap();
    assert_eq!((entry.host.as_str(), entry.port), ("127.0.0.1", game_port));

    let mut steps = Vec::new();
    let (list, selected) = choose_character(&o, &entry, &mut |text| steps.push(text)).unwrap();
    let names: Vec<&str> = list.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Bow", "Breeze"], "only the characters of the account are listed");
    assert_eq!((selected.name.as_str(), selected.level, selected.breed), ("Breeze", 1, 4));
    assert_eq!(selected.id, list[1].id);
    assert_eq!(steps.len(), 2, "list and choice: {steps:?}");
}

#[test]
fn another_account_character_cannot_be_chosen() {
    let (address, game_port, _) = start();
    let o = options(&address, "Breeze");
    let entry = login(&o, &mut |_| {}).unwrap();
    let mut game =
        Connection::connect(format!("127.0.0.1:{game_port}").parse().unwrap(), Duration::from_secs(5)).unwrap();
    let wait = Duration::from_secs(5);
    game.wait_for("HG", wait, |m| matches!(m, S::GameHello)).unwrap();
    game.send(&[C::SendTicket(entry.ticket.clone())]).unwrap();
    game.wait_for("ATK/ATE", wait, |m| matches!(m, S::TicketAccepted(_))).unwrap();
    // "Stranger" is the third line of the file, from another account
    game.send(&[C::SelectCharacter(retro_protocol::ids::CharacterId(3))]).unwrap();
    let answer =
        game.wait_for("ASK/ASE", wait, |m| matches!(m, S::SelectedCharacter(_) | S::SelectionRefused)).unwrap();
    assert_eq!(answer, S::SelectionRefused);
}

#[test]
fn invalid_ticket_is_refused() {
    let (_, game_port, _) = start();
    assert_eq!(ticket_answer(game_port, &"x".repeat(32)), S::TicketRefused);
}

#[test]
fn used_ticket_is_refused_the_second_time() {
    let (address, game_port, tickets) = start();
    let o = options(&address, "Breeze");
    let entry: GameEntry = login(&o, &mut |_| {}).unwrap();
    choose_character(&o, &entry, &mut |_| {}).unwrap();
    assert_eq!(ticket_answer(game_port, &entry.ticket.0), S::TicketRefused);
    assert_eq!(tickets.lock().unwrap().pending(), 0);
}

#[test]
fn ticket_from_a_store_of_another_process_is_refused() {
    // a ticket from another process (another store) is not known here
    let (_, game_port, _) = start();
    let other = new_shared_tickets();
    let grant = server_common::Grant { account: "conta".into(), server: ServerId(601) };
    let ticket = other.lock().unwrap().issue(grant, &mut server_common::random::Random::with_seed(3));
    assert_eq!(ticket_answer(game_port, &ticket.0), S::TicketRefused);
}

#[test]
fn client_enters_the_map_with_its_character_on_the_start_cell() {
    // the synthetic pack: the date comes from the file names; the start place is the first synthetic map's entry cell
    let pack = std::env::temp_dir().join(format!("game-server-entrada-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let start = synthetic::maps()[0].clone();
    let (map, cell) = (start.plain.id, start.input);
    let index = MapIndex::from_pack(&pack, &Default::default()).unwrap();
    let (address, _, _) = start_with(move |game| {
        game.maps = index;
        game.start = (map, cell);
    });
    let o = Options { pack: Some(pack.clone()), ..options(&address, "Breeze") };
    let mut out = Vec::new();
    let report = probe(&o, &mut out).unwrap_or_else(|e| panic!("{e}\n{}", String::from_utf8_lossy(&out)));
    assert_eq!(report.character, Some(2), "Breeze is the second line");
    assert_eq!(report.map, Some(map), "{}", String::from_utf8_lossy(&out));
    assert_eq!(report.maps, vec![map]);
    assert_eq!(report.final_cell, Some(cell));
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn walk_is_checked_by_the_server_and_the_end_is_kept_for_the_next_connection() {
    // the synthetic pack: the walk is planned by the client on the same grid; a wall next to the target is sent as it is
    let pack = std::env::temp_dir().join(format!("game-server-andar-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let synth = synthetic::maps().remove(0);
    let (map, from) = (synth.plain.id, synth.input);
    let grid = Grid::from_cells(synth.plain.width, synth.plain.height, &synth.plain.cells);
    let target = (0..8u8)
        .map(|d| grid.neighbor(from, d, false))
        .find(|n| grid.cell(*n).is_some() && grid.walkable(*n, false))
        .expect("the entry cell has a walkable neighbour");
    let index = MapIndex::from_pack(&pack, &Default::default()).unwrap();
    let (address, _, _) = start_with(move |game| {
        game.maps = index;
        game.start = (map, from);
    });
    let fast =
        |o: Options| Options { time_per_cell: Duration::from_millis(1), change_wait: Duration::from_millis(200), ..o };
    let walk = fast(Options {
        pack: Some(pack.clone()),
        targets: vec![StepTarget::Cell(target as u16)],
        ..options(&address, "Breeze")
    });
    let mut out = Vec::new();
    let report = probe(&walk, &mut out).unwrap_or_else(|e| panic!("{e}\n{}", String::from_utf8_lossy(&out)));
    assert_eq!(report.final_cell, Some(target), "{}", String::from_utf8_lossy(&out));

    // a wall next to the character, sent without being checked by the client: the server refuses it
    let wall = (0..8u8)
        .find_map(|d| {
            let n = grid.neighbor(target, d, false);
            (grid.cell(n).is_some() && !grid.walkable(n, false)).then_some((d, n))
        })
        .expect("a wall next to the target");
    let bump = fast(Options {
        pack: Some(pack.clone()),
        targets: vec![StepTarget::Straight { direction: wall.0, cell: wall.1 as u16 }],
        ..options(&address, "Breeze")
    });
    let report = probe(&bump, &mut Vec::new()).unwrap();
    assert_eq!(report.final_cell, Some(target), "the refused walk moved nothing");

    // a new connection finds the character where its last walk ended
    let again = fast(Options { pack: Some(pack.clone()), ..options(&address, "Breeze") });
    let report = probe(&again, &mut Vec::new()).unwrap();
    assert_eq!(report.final_cell, Some(target));
    let _ = std::fs::remove_dir_all(&pack);
}
