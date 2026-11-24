//! Chat over real sockets (login and game in one process, as `server` runs them). Arco and Brisa are on the first
//! synthetic map, Caio on the second. Arco speaks on the map channel: Brisa hears it, Caio (on the other map) does not,
//! and the speaker gets its own line back. Arco whispers Brisa: only Brisa gets it (`cMKF`), Arco gets the echo
//! (`cMKT`); a whisper to a name that is not in the game is refused (`cMEf`). An empty text says nothing and a text
//! longer than 200 characters is cut. Accounts, characters and the pack are synthetic, written in a temporary folder.

use game_server::{maps, Characters, Shared as GameShared};
use headless_client::{login, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::synthetic;
use retro_protocol::ids::{CharacterId, ServerId};
use retro_protocol::map::ChatMessage;
use retro_protocol::server::CharacterSummary;
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(5);
const PASSWORD: &str = "senha";
/// The server the login offers (the client of the test asks for this one).
const SERVER: ServerId = ServerId(601);

/// Starts the game server and the login that offers it, on free ports.
fn start(accounts: &Path, characters: &Path, pack: &Path, start: (u32, i32)) -> (String, u16) {
    let store = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let mut game = GameShared::new(SERVER, Characters::from_file(characters).unwrap(), store.clone());
    game.maps = maps::load(Some(pack), None, start).unwrap();
    game.start = start;
    std::thread::spawn(move || game_server::serve(game_listener, Arc::new(game)));

    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let login_address = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::from_file(accounts).unwrap(),
        servers: vec![ServerEntry { id: SERVER, host: "127.0.0.1".into(), port: game_port }],
    };
    let login = Arc::new(LoginShared::with_tickets(config, store));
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

/// Whether a chat line with this text is among the messages the connection has read so far.
fn heard(game: &Connection, text: &str) -> bool {
    game.seen.iter().any(|m| matches!(m, S::Chat(c) if c.text == text))
}

#[test]
fn map_chat_reaches_the_map_and_whispers_reach_only_their_target() {
    let dir = std::env::temp_dir().join(format!("server-chat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    let characters = dir.join("characters.txt");
    std::fs::write(&accounts, format!("alfa:{PASSWORD}:Teste\nbravo:{PASSWORD}:Teste\ncharlie:{PASSWORD}:Teste\n"))
        .unwrap();
    let synth = synthetic::maps();
    let (first, from) = (synth[0].plain.id, synth[0].input);
    let (second, second_cell) = (synth[1].plain.id, synth[1].input);
    std::fs::write(
        &characters,
        format!(
            "# characters of the chat test\nalfa:Arco:2:0:5:-1:-1:-1\nbravo:Brisa:4:1:5:-1:-1:-1\n\
             charlie:Caio:3:0:5:-1:-1:-1:{second}:{second_cell}\n"
        ),
    )
    .unwrap();
    let pack = dir.join("pack");
    synthetic::write_pack(&pack).unwrap();
    let (login_address, game_port) = start(&accounts, &characters, &pack, (first, from));

    // Arco and Brisa stand on the first map; Caio on the second
    let (mut alfa, list) = open_game(&login_address, game_port, "alfa");
    let arco = id_of(&list, "Arco");
    assert_eq!(enter(&mut alfa, arco), first);
    let (mut bravo, list) = open_game(&login_address, game_port, "bravo");
    let brisa = id_of(&list, "Brisa");
    assert_eq!(enter(&mut bravo, brisa), first);
    let (mut charlie, list) = open_game(&login_address, game_port, "charlie");
    let caio = id_of(&list, "Caio");
    assert_eq!(enter(&mut charlie, caio), second);

    // 1. map chat: the speaker gets its line back and the one on the same map hears it
    alfa.send(&[C::Speak { channel: '*', text: "Ola, mapa".into() }]).unwrap();
    let own = alfa.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "Ola, mapa")).unwrap();
    assert_eq!(
        own,
        S::Chat(ChatMessage {
            channel: String::new(),
            id: arco.0,
            name: "Arco".into(),
            text: "Ola, mapa".into(),
            extra: vec![]
        })
    );
    bravo.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "Ola, mapa")).unwrap();

    // 2. an empty text is said to nobody; a long text is cut to 200 characters
    alfa.send(&[C::Speak { channel: '*', text: "   ".into() }]).unwrap();
    alfa.send(&[C::Speak { channel: '*', text: "a".repeat(250) }]).unwrap();
    bravo.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "a".repeat(200))).unwrap();
    assert!(
        !bravo.seen.iter().any(|m| matches!(m, S::Chat(c) if c.text.trim().is_empty())),
        "the empty text is not sent"
    );

    // 3. a whisper reaches its target only (cMKF) and the speaker gets the echo (cMKT)
    alfa.send(&[C::Whisper { name: "Brisa".into(), text: "psiu".into() }]).unwrap();
    let echo = alfa.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "psiu")).unwrap();
    assert_eq!(
        echo,
        S::Chat(ChatMessage {
            channel: "T".into(),
            id: brisa.0,
            name: "Brisa".into(),
            text: "psiu".into(),
            extra: vec![]
        })
    );
    let got = bravo.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "psiu")).unwrap();
    assert_eq!(
        got,
        S::Chat(ChatMessage {
            channel: "F".into(),
            id: arco.0,
            name: "Arco".into(),
            text: "psiu".into(),
            extra: vec![]
        })
    );
    // Caio is read after the others: what it was sent by now is in its list, and nothing else reaches it
    alfa.send(&[C::Whisper { name: "Caio".into(), text: "fim".into() }]).unwrap();
    charlie.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "fim")).unwrap();
    assert!(!heard(&charlie, "Ola, mapa"), "the map chat does not reach the other map");
    assert!(!heard(&charlie, "psiu"), "the whisper to Brisa does not reach Caio");

    // 4. a name that is not in the game is refused to the speaker
    alfa.send(&[C::Whisper { name: "Ninguem".into(), text: "oi".into() }]).unwrap();
    alfa.wait_for("cMEf", TIMEOUT, |m| matches!(m, S::WhisperRefused(n) if n == "Ninguem")).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}
