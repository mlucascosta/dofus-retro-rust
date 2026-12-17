//! Duels and attacks between two characters over real sockets (spec 41 §29). Bow asks Breeze for a duel (`GA900`) and
//! cancels it (`GA902`); asks again, Breeze accepts (`GA901`) and both get the join of a duel (kind 0, no time, cancel
//! button), the placement with their own team, and the start when both are ready. In a second fight Bow, of a side
//! (staff console `ALIGN`), attacks the neutral Breeze (`GA906`): the attack costs a point of dishonor (`Im084`) and the
//! join is kind 1 with the placement time. Accounts, characters and the pack are synthetic, in a temporary folder.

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

/// Bow and Breeze (each on its own connection, in the game on the first synthetic map), and the folder to remove.
fn two_players(name: &str) -> (Connection, Connection, CharacterId, CharacterId, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("server-pvp-{name}-{}", std::process::id()));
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
    let bow = id_of(&list, "Bow");
    enter(&mut alfa, bow);
    let (mut bravo, list) = open_game(&login_address, game_port, "bravo");
    let breeze = id_of(&list, "Breeze");
    enter(&mut bravo, breeze);
    (alfa, bravo, bow, breeze, dir)
}

#[test]
fn two_characters_duel() {
    let (mut alfa, mut bravo, bow, breeze, dir) = two_players("duel");

    // the ask is heard by the map (Breeze) and by the asker; the asker cancels it
    alfa.send(&[C::AskDuel(breeze.0)]).unwrap();
    let is_ask = |m: &S| matches!(m, S::GameAction { kind: 900, fields, .. } if fields == &[bow.0.to_string(), breeze.0.to_string()]);
    bravo.wait_for("GA;900", TIMEOUT, is_ask).unwrap();
    alfa.wait_for("GA;900", TIMEOUT, is_ask).unwrap();
    alfa.send(&[C::CancelDuel(breeze.0)]).unwrap();
    bravo.wait_for("GA;902", TIMEOUT, |m| matches!(m, S::GameAction { kind: 902, .. })).unwrap();

    // asked again, Breeze accepts: both are in a duel with their own team
    alfa.send(&[C::AskDuel(breeze.0)]).unwrap();
    bravo.wait_for("GA;900", TIMEOUT, is_ask).unwrap();
    bravo.send(&[C::AcceptDuel(bow.0)]).unwrap();
    bravo.wait_for("GA;901", TIMEOUT, |m| matches!(m, S::GameAction { kind: 901, .. })).unwrap();
    let join = bravo.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap();
    let S::FightJoined(join) = join else { unreachable!() };
    assert_eq!((join.kind, join.duel, join.cancel_button, join.time_ms), (0, true, true, 0));
    let places = bravo.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
    assert!(matches!(places, S::FightPlaces(p) if p.my_team == 1));
    alfa.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap();
    let places = alfa.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
    assert!(matches!(places, S::FightPlaces(p) if p.my_team == 0));
    alfa.send(&[C::Ready(true)]).unwrap();
    bravo.send(&[C::Ready(true)]).unwrap();
    alfa.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();
    bravo.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_character_of_a_side_attacks_a_neutral_one() {
    let (mut alfa, mut bravo, bow, breeze, dir) = two_players("attack");
    alfa.send(&[C::AdminCommand("ALIGN 1".into())]).unwrap();
    alfa.wait_for("ZC1", TIMEOUT, |m| matches!(m, S::AlignmentChanged(1))).unwrap();
    alfa.send(&[C::Aggress(breeze.0)]).unwrap();
    alfa.wait_for(
        "Im084",
        TIMEOUT,
        |m| matches!(m, S::Info { code, params } if code == "084" && params.as_deref() == Some("1")),
    )
    .unwrap();
    let attack = |m: &S| matches!(m, S::GameAction { kind: 906, fields, .. } if fields == &[bow.0.to_string(), breeze.0.to_string()]);
    alfa.wait_for("GA;906", TIMEOUT, attack).unwrap();
    let join = alfa.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap();
    let S::FightJoined(join) = join else { unreachable!() };
    assert_eq!((join.kind, join.duel, join.cancel_button, join.time_ms), (1, true, false, 45_000));
    // Breeze is taken into the fight without asking
    let join = bravo.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap();
    assert!(matches!(join, S::FightJoined(j) if j.kind == 1));
    let places = bravo.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
    assert!(matches!(places, S::FightPlaces(p) if p.my_team == 1));
    alfa.send(&[C::Ready(true)]).unwrap();
    bravo.send(&[C::Ready(true)]).unwrap();
    alfa.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
