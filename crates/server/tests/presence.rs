//! Two accounts on the same synthetic map, over real sockets (login and game in one process, as `server` runs them).
//! The second character sees the first when it enters; the first hears the second enter; a walk of the second reaches
//! the first with the same action; the leaving of the second is told; a character in the game cannot be deleted from
//! another connection of its account, and can be once it has left. Accounts, characters and the pack are synthetic and
//! written in a temporary folder.

use game_server::{maps, Characters, Shared as GameShared};
use headless_client::{actor_cell, login, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::grid::Grid;
use retro_game::synthetic;
use retro_protocol::ids::{CellId, CharacterId, ServerId};
use retro_protocol::map::ActorChange;
use retro_protocol::path::{Direction, MovePath, Step};
use retro_protocol::server::CharacterSummary;
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(5);
const PASSWORD: &str = "password";

/// Starts the game server and the login that offers it, on free ports. Returns the login address and the game port.
fn start(accounts: &Path, characters: &Path, pack: &Path, start: (u32, i32)) -> (String, u16) {
    let tickets = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let mut game = GameShared::new(
        ServerId(601),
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
    let mut game = Connection::connect(format!("{}:{}", entry.host, entry.port).parse().unwrap(), TIMEOUT).unwrap();
    assert_eq!(entry.port, game_port);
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

fn id_of(list: &[CharacterSummary], name: &str) -> CharacterId {
    list.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("{name} is in {list:?}")).id
}

fn select(game: &mut Connection, id: CharacterId) {
    game.send(&[C::SelectCharacter(id)]).unwrap();
    game.wait_for("ASK/ASE", TIMEOUT, |m| matches!(m, S::SelectedCharacter(_) | S::SelectionRefused)).unwrap();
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

/// Ids of the characters that enter with a `GM` message.
fn entered(messages: &[S]) -> Vec<i64> {
    messages
        .iter()
        .flat_map(|m| match m {
            S::MapActors(changes) => changes.clone(),
            _ => Vec::new(),
        })
        .filter_map(|c| match c {
            ActorChange::Enter(a) => a.id(),
            _ => None,
        })
        .collect()
}

/// Whether a `GM` message makes the character `id` enter.
fn enters(m: &S, id: i64) -> bool {
    entered(std::slice::from_ref(m)).contains(&id)
}

/// Whether a `GM` message makes the character `id` leave.
fn leaves(m: &S, id: i64) -> bool {
    matches!(m, S::MapActors(changes) if changes.contains(&ActorChange::Leave(id)))
}

#[test]
fn players_on_the_same_map_see_each_other_and_a_character_in_the_game_is_kept() {
    let dir = std::env::temp_dir().join(format!("server-presence-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    let characters = dir.join("characters.txt");
    std::fs::write(&accounts, format!("alfa:{PASSWORD}:Teste\nbravo:{PASSWORD}:Teste\n")).unwrap();
    std::fs::write(
        &characters,
        "# characters of the presence test\nalfa:Bow:2:0:5:-1:-1:-1\nbravo:Breeze:4:1:5:-1:-1:-1\nalfa:Dani:3:0:5:-1:-1:-1\n",
    )
    .unwrap();
    let pack = dir.join("pack");
    synthetic::write_pack(&pack).unwrap();

    let synth = synthetic::maps().remove(0);
    let (map, from) = (synth.plain.id, synth.input);
    let (login_address, game_port) = start(&accounts, &characters, &pack, (map, from));

    // 1. the first character of the first account is alone on the map
    let (mut alfa, list) = open_game(&login_address, game_port, "alfa");
    let bow = id_of(&list, "Bow");
    // a second connection of the account, opened before a character is chosen: the login refuses an account only
    // while one of its characters is in the game (the reference answers `AlEd` and closes the old connection then)
    let (mut other, other_list) = open_game(&login_address, game_port, "alfa");
    select(&mut alfa, bow);
    let (entered_map, cell) = enter_map(&mut alfa, bow);
    assert_eq!((entered_map, cell), (map, Some(from)));
    assert_eq!(entered(&alfa.seen), vec![bow.0], "alone: only itself");

    // 2. the second account enters the same map: it sees the first, and the first is told of it
    let (mut bravo, list) = open_game(&login_address, game_port, "bravo");
    let breeze = id_of(&list, "Breeze");
    select(&mut bravo, breeze);
    let (_, cell) = enter_map(&mut bravo, breeze);
    assert_eq!(cell, Some(from));
    assert_eq!(entered(&bravo.seen), vec![breeze.0, bow.0], "the newcomer, then the one already there");
    alfa.wait_for("GM", TIMEOUT, |m| enters(m, breeze.0)).unwrap();

    // 3. a walk of the second character reaches the first with the same action
    let grid = Grid::from_cells(synth.plain.width, synth.plain.height, &synth.plain.cells);
    let (direction, target) = (0..8u8)
        .map(|d| (d, grid.neighbor(from, d, false)))
        .find(|(_, n)| grid.cell(*n).is_some() && grid.walkable(*n, false))
        .expect("the start cell has a walkable neighbour");
    let step = Step { direction: Direction::new(direction).unwrap(), cell: CellId(target as u16) };
    bravo.send(&[C::RequestMove(MovePath(vec![step]))]).unwrap();
    let own = bravo
        .wait_for("GA", TIMEOUT, |m| match m {
            S::Movement { actor, .. } => *actor == breeze.0,
            S::ActionRefused => true,
            _ => false,
        })
        .unwrap();
    let S::Movement { action, .. } = own else { panic!("the walk was refused: {own:?}") };
    let heard = alfa.wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == breeze.0)).unwrap();
    assert!(matches!(heard, S::Movement { action: a, .. } if a == action), "the first hears the same action");
    bravo.send(&[C::ActionFinished(action)]).unwrap();

    // 4. the second character leaves: the first is told
    drop(bravo);
    alfa.wait_for("GM", TIMEOUT, |m| leaves(m, breeze.0)).unwrap();

    // 5. a character in the game cannot be deleted from another connection of its account
    let list = other_list;
    other.send(&[C::DeleteCharacter { id: bow, answer: String::new() }]).unwrap();
    let refused = other.wait_for("ALK/ADE", TIMEOUT, |m| matches!(m, S::CharacterList { .. } | S::DeletionRefused));
    assert_eq!(refused.unwrap(), S::DeletionRefused, "Bow is in the game on the first connection");
    assert_eq!(list.len(), 2);

    // 6. once the first connection closes, the deletion goes through (the close is seen a moment later)
    drop(alfa);
    let names = (0..50)
        .find_map(|_| {
            other.send(&[C::DeleteCharacter { id: bow, answer: String::new() }]).unwrap();
            match other.wait_for("ALK/ADE", TIMEOUT, |m| matches!(m, S::CharacterList { .. } | S::DeletionRefused)) {
                Ok(S::CharacterList { characters, .. }) => Some(characters),
                _ => {
                    std::thread::sleep(Duration::from_millis(100));
                    None
                }
            }
        })
        .expect("Bow is deleted once it has left");
    let names: Vec<&str> = names.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Dani"], "the list of alfa after the deletion");

    let _ = std::fs::remove_dir_all(&dir);
}
