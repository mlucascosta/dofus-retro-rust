//! A trade between two characters of two accounts on the same synthetic map, over real sockets (login and game in one
//! process, as `server` runs them). Alfa's character offers an object and kamas, bravo's accepts the invitation and
//! both mark ready: the swap moves the object and the kamas and both files are written. A trade cancelled in the middle
//! changes nothing. Accounts, characters, objects and the pack are synthetic (no id of the real game) and written in a
//! temporary folder.

use game_server::inventories::Inventories;
use game_server::{maps, Characters, Shared as GameShared};
use headless_client::{login, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::synthetic;
use retro_protocol::ids::{CharacterId, ServerId};
use retro_protocol::server::CharacterSummary;
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(5);
const PASSWORD: &str = "password";
/// Synthetic model of the object given to alfa's character (not a model of the real game).
const MODEL: u32 = 9201;

/// Starts the game server (with the bags of `inventories`) and the login that offers it, on free ports. Returns the
/// login address.
fn start(accounts: &Path, characters: &Path, inventories: Inventories, start: (u32, i32)) -> String {
    let tickets = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let pack = characters.with_file_name("pack");
    let mut game = GameShared::new(ServerId(601), Characters::from_file(characters).unwrap(), tickets.clone());
    game.maps = maps::load(Some(&pack), None, start).unwrap();
    game.start = start;
    game.inventories = Mutex::new(inventories);
    let game = Arc::new(game);
    let serving = game.clone();
    std::thread::spawn(move || game_server::serve(game_listener, serving));

    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let login_address = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::from_file(accounts).unwrap(),
        servers: vec![ServerEntry { id: ServerId(601), host: "127.0.0.1".into(), port: game_port }],
    };
    let login = Arc::new(LoginShared::with_tickets(config, tickets));
    std::thread::spawn(move || login_server::serve(login_listener, login));
    login_address
}

/// A new login of `account`, then the game connection up to the character list.
fn open_game(login_address: &str, account: &str) -> (Connection, Vec<CharacterSummary>) {
    let options = Options {
        login: login_address.into(),
        account: account.into(),
        password: PASSWORD.into(),
        name: "Teste".into(),
        timeout: TIMEOUT,
        ..Options::default()
    };
    let entry: GameEntry = login(&options, &mut |_| {}).unwrap();
    let mut game = Connection::connect(format!("{}:{}", entry.host, entry.port).parse().unwrap(), TIMEOUT).unwrap();
    game.wait_for("HG", TIMEOUT, |m| matches!(m, S::GameHello)).unwrap();
    game.send(&[C::SendTicket(entry.ticket)]).unwrap();
    let accepted = game.wait_for("ATK/ATE", TIMEOUT, |m| matches!(m, S::TicketAccepted(_) | S::TicketRefused)).unwrap();
    assert!(matches!(accepted, S::TicketAccepted(_)), "the ticket of a new login is accepted: {accepted:?}");
    game.send(&[C::RequestRegionalVersion]).unwrap();
    game.wait_for("AV", TIMEOUT, |m| matches!(m, S::RegionalVersion(_))).unwrap();
    game.send(&[C::RequestCharacters]).unwrap();
    let list = match game.wait_for("ALK", TIMEOUT, |m| matches!(m, S::CharacterList { .. })).unwrap() {
        S::CharacterList { characters, .. } => characters,
        other => unreachable!("{other:?}"),
    };
    (game, list)
}

fn id_of(list: &[CharacterSummary], name: &str) -> CharacterId {
    list.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("{name} is in {list:?}")).id
}

/// Selects the character and enters the game with it on the map where it stands.
fn enter(game: &mut Connection, id: CharacterId) {
    game.send(&[C::SelectCharacter(id)]).unwrap();
    game.wait_for("ASK/ASE", TIMEOUT, |m| matches!(m, S::SelectedCharacter(_) | S::SelectionRefused)).unwrap();
    game.send(&[C::CreateGame(1)]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    game.send(&[C::RequestMapContent]).unwrap();
    game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
}

/// The files of the test: accounts, characters (both on the synthetic start map, alfa's with 500 kamas) and the pack.
/// Returns the folder, the characters file and the inventories (alfa's character carries 3 objects of `MODEL`).
fn setup(name: &str, map: u32, cell: i32) -> (PathBuf, PathBuf, Inventories, u32) {
    let dir = std::env::temp_dir().join(format!("server-trade-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    let characters = dir.join("characters.txt");
    std::fs::write(&accounts, format!("alfa:{PASSWORD}:Teste\nbravo:{PASSWORD}:Teste\n")).unwrap();
    std::fs::write(
        &characters,
        format!(
            "# characters of the trade test\nalfa:Bow:2:0:5:-1:-1:-1:{map}:{cell}:0:500:-1\nbravo:Breeze:4:1:5:-1:-1:-1:{map}:{cell}:0:0:-1\n"
        ),
    )
    .unwrap();
    synthetic::write_pack(&dir.join("pack")).unwrap();
    let mut inventories = Inventories::load(&dir.join("inventarios.txt")).unwrap();
    let object = inventories.give("Bow", MODEL, 3, "");
    inventories.save().unwrap();
    (dir, characters, inventories, object)
}

/// Waits until `game` gets a message that `accepted` takes.
fn expect(game: &mut Connection, label: &'static str, accepted: impl Fn(&S) -> bool) -> S {
    game.wait_for(label, TIMEOUT, accepted).unwrap()
}

#[test]
fn two_players_trade_an_object_and_kamas_when_both_are_ready() {
    let synth = synthetic::maps().remove(0);
    let (dir, characters, inventories, object) = setup("swap", synth.plain.id, synth.input);
    let login_address = start(&dir.join("accounts.txt"), &characters, inventories, (synth.plain.id, synth.input));

    let (mut alfa, list) = open_game(&login_address, "alfa");
    let bow = id_of(&list, "Bow");
    enter(&mut alfa, bow);
    let (mut bravo, list) = open_game(&login_address, "bravo");
    let breeze = id_of(&list, "Breeze");
    enter(&mut bravo, breeze);

    // alfa invites bravo; bravo accepts; the trade opens for both
    alfa.send(&[C::ExchangeRequest { kind: 1, target: breeze.0 }]).unwrap();
    expect(&mut bravo, "ERK", |m| matches!(m, S::ExchangeAsked { kind: 1, .. }));
    bravo.send(&[C::ExchangeAccept]).unwrap();
    expect(&mut alfa, "ECK", |m| matches!(m, S::ExchangeStarted { kind: 1, .. }));
    expect(&mut bravo, "ECK", |m| matches!(m, S::ExchangeStarted { kind: 1, .. }));

    // alfa offers 2 of the 3 objects and 40 kamas; bravo offers nothing
    alfa.send(&[C::TradeItem { add: true, item: object, quantity: 2 }]).unwrap();
    expect(&mut bravo, "EmKO", |m| matches!(m, S::TradeItem { mine: false, .. }));
    alfa.send(&[C::TradeKamas(40)]).unwrap();
    expect(&mut bravo, "EmKG", |m| matches!(m, S::TradeKamas { mine: false, .. }));

    // one side ready is not a trade; the second one makes it
    alfa.send(&[C::TradeReady]).unwrap();
    expect(&mut bravo, "EK", |m| matches!(m, S::TradeReady { ready: true, .. }));
    bravo.send(&[C::TradeReady]).unwrap();
    expect(&mut alfa, "EV", |m| matches!(m, S::ExchangeEnded(_)));
    expect(&mut bravo, "EV", |m| matches!(m, S::ExchangeEnded(_)));

    // the files: alfa keeps 1 object and 460 kamas, bravo has 2 objects and 40 kamas
    let text = std::fs::read_to_string(dir.join("inventarios.txt")).unwrap();
    let bags: Vec<&str> = text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    assert!(bags.iter().any(|l| l.starts_with(&format!("Bow:{object}:{MODEL}:1:"))), "alfa keeps 1: {bags:?}");
    assert!(bags.iter().any(|l| l.starts_with("Breeze:") && l.contains(&format!(":{MODEL}:2:"))), "{bags:?}");
    let chars = std::fs::read_to_string(&characters).unwrap();
    assert!(chars.contains(":0:460:-1"), "alfa has 460 kamas: {chars}");
    assert!(chars.contains(":0:40:-1"), "bravo has 40 kamas: {chars}");
}

#[test]
fn a_trade_cancelled_in_the_middle_changes_nothing() {
    let synth = synthetic::maps().remove(0);
    let (dir, characters, inventories, object) = setup("cancel", synth.plain.id, synth.input);
    let before_inventories = std::fs::read_to_string(dir.join("inventarios.txt")).unwrap();
    let before_characters = std::fs::read_to_string(&characters).unwrap();
    let login_address = start(&dir.join("accounts.txt"), &characters, inventories, (synth.plain.id, synth.input));

    let (mut alfa, list) = open_game(&login_address, "alfa");
    let bow = id_of(&list, "Bow");
    enter(&mut alfa, bow);
    let (mut bravo, list) = open_game(&login_address, "bravo");
    let breeze = id_of(&list, "Breeze");
    enter(&mut bravo, breeze);

    alfa.send(&[C::ExchangeRequest { kind: 1, target: breeze.0 }]).unwrap();
    expect(&mut bravo, "ERK", |m| matches!(m, S::ExchangeAsked { kind: 1, .. }));
    bravo.send(&[C::ExchangeAccept]).unwrap();
    expect(&mut alfa, "ECK", |m| matches!(m, S::ExchangeStarted { kind: 1, .. }));
    alfa.send(&[C::TradeItem { add: true, item: object, quantity: 3 }]).unwrap();
    alfa.send(&[C::TradeKamas(500)]).unwrap();
    alfa.send(&[C::TradeReady]).unwrap();
    expect(&mut bravo, "EK", |m| matches!(m, S::TradeReady { .. }));

    // bravo leaves before the second ready mark: both are told, nothing moves
    bravo.send(&[C::ExchangeLeave]).unwrap();
    expect(&mut bravo, "EV", |m| matches!(m, S::ExchangeEnded(_)));
    expect(&mut alfa, "EV", |m| matches!(m, S::ExchangeEnded(_)));

    assert_eq!(std::fs::read_to_string(dir.join("inventarios.txt")).unwrap(), before_inventories);
    assert_eq!(std::fs::read_to_string(&characters).unwrap(), before_characters);
}
