//! Alignment over real sockets (login and game in one process, as `server` runs them). Bow is a staff character: it joins
//! a side with the console (`ALIGN`), gets `ZC` and a sheet whose alignment group says side 1, and Breeze, on the same map,
//! sees the new look of Bow in a `GM|~`. Bow then gains honor, asks what the wings cost (`GP*`), turns them off (`GP-`)
//! and on (`GP+`), and asks the conquest balance, bonus and world map. A neutral Breeze is refused the wings with `BN`.
//! Accounts, characters and the pack are synthetic, written in a temporary folder.

use game_server::{maps, Characters, Shared as GameShared};
use headless_client::{login, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::synthetic;
use retro_protocol::ids::{CharacterId, ServerId};
use retro_protocol::server::CharacterSummary;
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(5);
const PASSWORD: &str = "password";
/// The server the login offers (the client of the test asks for this one).
const SERVER: ServerId = ServerId(601);

/// Starts the game server and the login that offers it, on free ports.
fn start(accounts: &Path, characters: &Path, pack: &Path, start: (u32, i32)) -> (String, u16) {
    let tickets = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let mut game = GameShared::new(
        SERVER,
        Characters::parse(&std::fs::read_to_string(characters).unwrap()).unwrap(),
        tickets.clone(),
    );
    game.maps = maps::load(Some(pack), None, start).unwrap();
    game.start = start;
    std::thread::spawn(move || game_server::serve(game_listener, Arc::new(game)));

    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let login_address = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::parse(&std::fs::read_to_string(accounts).unwrap()).unwrap(),
        servers: vec![ServerEntry { id: SERVER, host: "127.0.0.1".into(), port: game_port }],
    };
    let login = Arc::new(LoginShared::with_tickets(config, tickets));
    std::thread::spawn(move || login_server::serve(login_listener, login));
    (login_address, game_port)
}

/// A new login of `account`, then the game connection up to the character list.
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

/// Chooses the character and enters the game with it; returns the map it stands on.
fn enter(game: &mut Connection, id: CharacterId) -> u32 {
    game.send(&[C::SelectCharacter(id)]).unwrap();
    game.wait_for("ASK", TIMEOUT, |m| matches!(m, S::SelectedCharacter(_))).unwrap();
    game.send(&[C::CreateGame(1)]).unwrap();
    let map = match game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap() {
        S::MapData { map, .. } => map.0,
        other => unreachable!("{other:?}"),
    };
    game.send(&[C::RequestMapContent]).unwrap();
    game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
    map
}

#[test]
fn a_character_joins_a_side_gains_honor_and_shows_its_wings() {
    let dir = std::env::temp_dir().join(format!("server-alignment-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    let characters = dir.join("characters.txt");
    std::fs::write(&accounts, format!("alfa:{PASSWORD}:Teste\nbravo:{PASSWORD}:Teste\n")).unwrap();
    let synth = synthetic::maps();
    let (first, from) = (synth[0].plain.id, synth[0].input);
    std::fs::write(&characters, "alfa:Bow:2:0:7:-1:-1:-1:g2\nbravo:Breeze:4:1:7:-1:-1:-1\n").unwrap();
    let pack = dir.join("pack");
    synthetic::write_pack(&pack).unwrap();
    let (login_address, game_port) = start(&accounts, &characters, &pack, (first, from));
    let (mut alfa, list) = open_game(&login_address, game_port, "alfa");
    enter(&mut alfa, id_of(&list, "Bow"));
    let (mut bravo, list) = open_game(&login_address, game_port, "bravo");
    enter(&mut bravo, id_of(&list, "Breeze"));

    // the neutral Breeze has no wings
    bravo.send(&[C::Wings('*')]).unwrap();
    bravo.wait_for("BN", TIMEOUT, |m| matches!(m, S::Nothing)).unwrap();

    // Bow joins the first side: ZC, the sheet, and the others see the side and the grade of the wings
    alfa.send(&[C::AdminCommand("ALIGN 1".into())]).unwrap();
    alfa.wait_for("ZC1", TIMEOUT, |m| matches!(m, S::AlignmentChanged(1))).unwrap();
    let sheet = alfa
        .wait_for("As", TIMEOUT, |m| matches!(m, S::Stats(s) if s.alignment().is_some_and(|a| a.side == 1)))
        .unwrap();
    let S::Stats(sheet) = sheet else { unreachable!() };
    let given = sheet.alignment().unwrap();
    assert_eq!((given.grade, given.honor, given.wings), (1, 0, true));
    let look = bravo
        .wait_for("GM~", TIMEOUT, |m| {
            matches!(m, S::MapActors(v) if v.iter().any(|c| matches!(c, retro_protocol::map::ActorChange::Change(a) if a.name() == "Bow")))
        })
        .unwrap();
    let S::MapActors(changes) = look else { unreachable!() };
    let seen = changes
        .iter()
        .find_map(|c| match c {
            retro_protocol::map::ActorChange::Change(a) => a.alignment(),
            _ => None,
        })
        .unwrap();
    assert_eq!(seen, (1, 1, false));

    // honor: notices for the amount and the new grade; the wings cost five percent when they go in
    alfa.send(&[C::AdminCommand("HONOR 2000".into())]).unwrap();
    alfa.wait_for(
        "Im080",
        TIMEOUT,
        |m| matches!(m, S::Info { code, params } if code == "080" && params.as_deref() == Some("2000")),
    )
    .unwrap();
    alfa.wait_for(
        "Im082",
        TIMEOUT,
        |m| matches!(m, S::Info { code, params } if code == "082" && params.as_deref() == Some("3")),
    )
    .unwrap();
    alfa.send(&[C::Wings('*')]).unwrap();
    alfa.wait_for("GIP", TIMEOUT, |m| matches!(m, S::WingsCost(100))).unwrap();
    alfa.send(&[C::Wings('-')]).unwrap();
    alfa.wait_for(
        "As",
        TIMEOUT,
        |m| matches!(m, S::Stats(s) if s.alignment().is_some_and(|a| !a.wings && a.honor == 1900)),
    )
    .unwrap();
    alfa.send(&[C::Wings('+')]).unwrap();
    alfa.wait_for("As", TIMEOUT, |m| matches!(m, S::Stats(s) if s.alignment().is_some_and(|a| a.wings))).unwrap();

    // the conquest: nothing is held, so every share is zero; the world map lists nothing, once for each city
    alfa.send(&[C::ConquestBonus]).unwrap();
    alfa.wait_for("CB", TIMEOUT, |m| matches!(m, S::ConquestBonus { world: 0, rank: 2 })).unwrap();
    alfa.send(&[C::ConquestWorld('J')]).unwrap();
    alfa.wait_for("CW", TIMEOUT, |m| matches!(m, S::ConquestWorld(t) if t == "0|0|0||0|0|")).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}
