//! End to end on 127.0.0.1 with free ports, in one process: the login and the game server share the ticket store. The
//! client is the `headless-client` library: login, then the game (ticket, list, choice).

use game_server::{Characters, Shared as GameShared};
use headless_client::{choose_character, login, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_protocol::ids::{ServerId, Ticket};
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
use server_common::{new_shared_tickets, SharedTickets};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

const CHARACTERS: &str = "conta:Arco:2:0:5:-1:-1:-1\nconta:Brisa:4:1:1:255:-1:-1\noutra:Estranho:1:0:1:-1:-1:-1\n";

/// Starts the game server, then the login that offers it. Returns the login address, the game port and the store.
fn start() -> (String, u16, SharedTickets) {
    let store = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let characters = Characters::parse(CHARACTERS).unwrap();
    let game = Arc::new(GameShared::new(ServerId(601), characters, store.clone()));
    std::thread::spawn(move || game_server::serve(game_listener, game));

    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::parse("conta:senha:Apelido\noutra:outra:Outro").unwrap(),
        servers: vec![ServerEntry::parse(&format!("601@127.0.0.1:{game_port}")).unwrap()],
    };
    let login = Arc::new(LoginShared::with_tickets(config, store.clone()));
    std::thread::spawn(move || login_server::serve(login_listener, login));
    (address, game_port, store)
}

fn options(address: &str, name: &str) -> Options {
    Options {
        login: address.into(),
        account: "conta".into(),
        password: "senha".into(),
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
    let o = options(&address, "Brisa");
    let entry = login(&o, &mut |_| {}).unwrap();
    assert_eq!((entry.host.as_str(), entry.port), ("127.0.0.1", game_port));

    let mut steps = Vec::new();
    let (list, selected) = choose_character(&o, &entry, &mut |text| steps.push(text)).unwrap();
    let names: Vec<&str> = list.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Arco", "Brisa"], "only the characters of the account are listed");
    assert_eq!((selected.name.as_str(), selected.level, selected.breed), ("Brisa", 1, 4));
    assert_eq!(selected.id, list[1].id);
    assert_eq!(steps.len(), 2, "list and choice: {steps:?}");
}

#[test]
fn another_account_character_cannot_be_chosen() {
    let (address, game_port, _) = start();
    let o = options(&address, "Brisa");
    let entry = login(&o, &mut |_| {}).unwrap();
    let mut game =
        Connection::connect(format!("127.0.0.1:{game_port}").parse().unwrap(), Duration::from_secs(5)).unwrap();
    let wait = Duration::from_secs(5);
    game.wait_for("HG", wait, |m| matches!(m, S::GameHello)).unwrap();
    game.send(&[C::SendTicket(entry.ticket.clone())]).unwrap();
    game.wait_for("ATK/ATE", wait, |m| matches!(m, S::TicketAccepted(_))).unwrap();
    // "Estranho" is the third line of the file, from another account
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
    let (address, game_port, store) = start();
    let o = options(&address, "Brisa");
    let entry: GameEntry = login(&o, &mut |_| {}).unwrap();
    choose_character(&o, &entry, &mut |_| {}).unwrap();
    assert_eq!(ticket_answer(game_port, &entry.ticket.0), S::TicketRefused);
    assert_eq!(store.lock().unwrap().pending(), 0);
}

#[test]
fn ticket_of_a_login_that_is_not_this_store_is_refused() {
    // a ticket from another process (another store) is not known here
    let (_, game_port, _) = start();
    let other = new_shared_tickets();
    let grant = server_common::Grant { account: "conta".into(), server: ServerId(601) };
    let ticket = other.lock().unwrap().issue(grant, &mut server_common::random::Random::with_seed(3));
    assert_eq!(ticket_answer(game_port, &ticket.0), S::TicketRefused);
}
