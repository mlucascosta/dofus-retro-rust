//! Fight options and the list of the fights over real sockets (spec 41 §30). Bow duels Breeze (`GA900`, `GA901`); a third
//! character on the map asks for the list (`fL`) and the details (`fD`) and hears the options Bow turns on (`Go`); Bow blocks
//! the joiners and Breeze, then a late joiner, is refused (`GA;903;..;f`); Bow leaves the placement (`GQ`): both are back on
//! the map. Accounts, characters and the pack are synthetic, in a temporary folder.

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

/// Bow, Breeze and Carl (each on its own connection, in the game on the first synthetic map), and the folder to remove.
fn three_players(name: &str) -> (Connection, Connection, Connection, [CharacterId; 3], std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("server-fight-options-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    let characters = dir.join("characters.txt");
    std::fs::write(&accounts, format!("alfa:{PASSWORD}:Teste\nbravo:{PASSWORD}:Teste\ncharlie:{PASSWORD}:Teste\n"))
        .unwrap();
    let synth = synthetic::maps();
    let (first, from) = (synth[0].plain.id, synth[0].input);
    std::fs::write(
        &characters,
        "alfa:Bow:2:0:7:-1:-1:-1:g2\nbravo:Breeze:4:1:7:-1:-1:-1\ncharlie:Carl:4:0:7:-1:-1:-1\n",
    )
    .unwrap();
    let pack = dir.join("pack");
    synthetic::write_pack(&pack).unwrap();
    let (login_address, game_port) = start(&accounts, &characters, &pack, (first, from));
    let open = |account: &str, name: &str| {
        let (mut game, list) = open_game(&login_address, game_port, account);
        let id = id_of(&list, name);
        enter(&mut game, id);
        (game, id)
    };
    let (alfa, bow) = open("alfa", "Bow");
    let (bravo, breeze) = open("bravo", "Breeze");
    let (charlie, carl) = open("charlie", "Carl");
    (alfa, bravo, charlie, [bow, breeze, carl], dir)
}

#[test]
fn the_chiefs_options_the_list_and_the_leaving_of_a_fight_in_placement() {
    let (mut alfa, mut bravo, mut charlie, [bow, breeze, _carl], dir) = three_players("options");
    alfa.send(&[C::AskDuel(breeze.0)]).unwrap();
    bravo.wait_for("GA;900", TIMEOUT, |m| matches!(m, S::GameAction { kind: 900, .. })).unwrap();
    bravo.send(&[C::AcceptDuel(bow.0)]).unwrap();
    alfa.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap();
    bravo.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap();

    // Carl, on the map, sees the fight in the list and who is in it
    charlie.send(&[C::FightList]).unwrap();
    let list = charlie.wait_for("fL", TIMEOUT, |m| matches!(m, S::FightList(l) if !l.is_empty())).unwrap();
    let S::FightList(list) = list else { unreachable!() };
    assert_eq!((list[0].started, list[0].teams[0].size, list[0].teams[1].size), (None, 1, 1));
    charlie.send(&[C::FightDetails(list[0].id)]).unwrap();
    let details = charlie.wait_for("fD", TIMEOUT, |m| matches!(m, S::FightDetails(_))).unwrap();
    let S::FightDetails(details) = details else { unreachable!() };
    assert_eq!((details.teams[0][0].0.as_str(), details.teams[1][0].0.as_str()), ("Bow", "Breeze"));

    // Bow blocks the joiners: the map and Breeze hear it, and Carl is refused
    alfa.send(&[C::FightBlockJoiners]).unwrap();
    let go = |m: &S| matches!(m, S::FightOption { on: true, option: 'A', owner } if *owner == bow.0);
    alfa.wait_for("Go+A", TIMEOUT, go).unwrap();
    charlie.wait_for("Go+A", TIMEOUT, go).unwrap();
    bravo.wait_for("Go+A", TIMEOUT, go).unwrap();
    charlie.send(&[C::JoinFight(bow.0)]).unwrap();
    charlie
        .wait_for("GA;903;f", TIMEOUT, |m| matches!(m, S::GameAction { kind: 903, fields, .. } if fields[1] == "f"))
        .unwrap();
    // a character that is not a chief of a fight cannot turn an option on
    charlie.send(&[C::FightPartyOnly]).unwrap();

    // Bow leaves the placement: both hear `GV` and the fight is gone
    alfa.send(&[C::LeaveFight(None)]).unwrap();
    alfa.wait_for("GV", TIMEOUT, |m| matches!(m, S::FightLeft)).unwrap();
    bravo.wait_for("GV", TIMEOUT, |m| matches!(m, S::FightLeft)).unwrap();
    charlie.send(&[C::FightList]).unwrap();
    charlie.wait_for("fL", TIMEOUT, |m| matches!(m, S::FightList(l) if l.is_empty())).unwrap();
    // and Bow is back on the map when it asks for it
    alfa.send(&[C::CreateGame(1)]).unwrap();
    alfa.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
