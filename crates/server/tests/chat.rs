//! Chat over real sockets (login and game in one process, as `server` runs them). Bow and Breeze are on the first
//! synthetic map, Chris on the second. Bow speaks on the map channel: Breeze hears it, Chris (on the other map) does not,
//! and the speaker gets its own line back. Bow whispers Breeze: only Breeze gets it (`cMKF`), Bow gets the echo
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
            "# characters of the chat test\nalfa:Bow:2:0:5:-1:-1:-1\nbravo:Breeze:4:1:5:-1:-1:-1\n\
             charlie:Chris:3:0:5:-1:-1:-1:{second}:{second_cell}\n"
        ),
    )
    .unwrap();
    let pack = dir.join("pack");
    synthetic::write_pack(&pack).unwrap();
    let (login_address, game_port) = start(&accounts, &characters, &pack, (first, from));

    // Bow and Breeze stand on the first map; Chris on the second
    let (mut alfa, list) = open_game(&login_address, game_port, "alfa");
    let bow = id_of(&list, "Bow");
    assert_eq!(enter(&mut alfa, bow), first);
    let (mut bravo, list) = open_game(&login_address, game_port, "bravo");
    let breeze = id_of(&list, "Breeze");
    assert_eq!(enter(&mut bravo, breeze), first);
    let (mut charlie, list) = open_game(&login_address, game_port, "charlie");
    let chris = id_of(&list, "Chris");
    assert_eq!(enter(&mut charlie, chris), second);

    // 1. map chat: the speaker gets its line back and the one on the same map hears it
    alfa.send(&[C::Speak { channel: '*', text: "Hello, map".into() }]).unwrap();
    let own = alfa.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "Hello, map")).unwrap();
    assert_eq!(
        own,
        S::Chat(ChatMessage {
            channel: String::new(),
            id: bow.0,
            name: "Bow".into(),
            text: "Hello, map".into(),
            extra: vec![]
        })
    );
    bravo.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "Hello, map")).unwrap();

    // 2. an empty text is said to nobody; a long text is cut to 200 characters
    alfa.send(&[C::Speak { channel: '*', text: "   ".into() }]).unwrap();
    // the map channel takes one line each half second (S5b), so the long line waits
    std::thread::sleep(Duration::from_millis(600));
    alfa.send(&[C::Speak { channel: '*', text: "a".repeat(250) }]).unwrap();
    bravo.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "a".repeat(200))).unwrap();
    assert!(
        !bravo.seen.iter().any(|m| matches!(m, S::Chat(c) if c.text.trim().is_empty())),
        "the empty text is not sent"
    );

    // 3. a whisper reaches its target only (cMKF) and the speaker gets the echo (cMKT)
    alfa.send(&[C::Whisper { name: "Breeze".into(), text: "psiu".into() }]).unwrap();
    let echo = alfa.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "psiu")).unwrap();
    assert_eq!(
        echo,
        S::Chat(ChatMessage {
            channel: "T".into(),
            id: breeze.0,
            name: "Breeze".into(),
            text: "psiu".into(),
            extra: vec![]
        })
    );
    let got = bravo.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "psiu")).unwrap();
    assert_eq!(
        got,
        S::Chat(ChatMessage { channel: "F".into(), id: bow.0, name: "Bow".into(), text: "psiu".into(), extra: vec![] })
    );
    // Chris is read after the others: what it was sent by now is in its list, and nothing else reaches it
    alfa.send(&[C::Whisper { name: "Chris".into(), text: "end".into() }]).unwrap();
    charlie.wait_for("cMK", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "end")).unwrap();
    assert!(!heard(&charlie, "Hello, map"), "the map chat does not reach the other map");
    assert!(!heard(&charlie, "psiu"), "the whisper to Breeze does not reach Chris");

    // 4. a name that is not in the game is refused to the speaker
    alfa.send(&[C::Whisper { name: "Ninguem".into(), text: "oi".into() }]).unwrap();
    alfa.wait_for("cMEf", TIMEOUT, |m| matches!(m, S::WhisperRefused(n) if n == "Ninguem")).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn channels_states_date_and_smileys_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-chat-channels-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    let characters = dir.join("characters.txt");
    std::fs::write(&accounts, format!("alfa:{PASSWORD}:Teste\nbravo:{PASSWORD}:Teste\ncharlie:{PASSWORD}:Teste\n"))
        .unwrap();
    let synth = synthetic::maps();
    let (first, from) = (synth[0].plain.id, synth[0].input);
    let (second, second_cell) = (synth[1].plain.id, synth[1].input);
    // Bow and Breeze are level 7, Chris level 3 (below the level that speaks to everyone)
    std::fs::write(
        &characters,
        format!(
            "alfa:Bow:2:0:7:-1:-1:-1\nbravo:Breeze:4:1:7:-1:-1:-1\n\
             charlie:Chris:3:0:3:-1:-1:-1:{second}:{second_cell}\n"
        ),
    )
    .unwrap();
    let pack = dir.join("pack");
    synthetic::write_pack(&pack).unwrap();
    let (login_address, game_port) = start(&accounts, &characters, &pack, (first, from));
    let (mut alfa, list) = open_game(&login_address, game_port, "alfa");
    let bow = id_of(&list, "Bow");
    enter(&mut alfa, bow);
    let (mut bravo, list) = open_game(&login_address, game_port, "bravo");
    enter(&mut bravo, id_of(&list, "Breeze"));
    let (mut charlie, list) = open_game(&login_address, game_port, "charlie");
    enter(&mut charlie, id_of(&list, "Chris"));
    let line = |channel: &str, text: &str| {
        S::Chat(ChatMessage {
            channel: channel.into(),
            id: bow.0,
            name: "Bow".into(),
            text: text.into(),
            extra: vec![],
        })
    };

    // the trade channel reaches every map; a second line too soon is told how long to wait
    alfa.send(&[C::Speak { channel: ':', text: "compro".into() }]).unwrap();
    assert_eq!(
        alfa.wait_for("cMK:", TIMEOUT, |m| matches!(m, S::Chat(c) if c.text == "compro")).unwrap(),
        line(":", "compro")
    );
    bravo.wait_for("cMK:", TIMEOUT, |m| matches!(m, S::Chat(c) if c.channel == ":")).unwrap();
    charlie.wait_for("cMK:", TIMEOUT, |m| matches!(m, S::Chat(c) if c.channel == ":")).unwrap();
    alfa.send(&[C::Speak { channel: ':', text: "outra".into() }]).unwrap();
    alfa.wait_for("Im0115", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "0115")).unwrap();

    // recruitment: Chris, below level 6, is refused with a notice and nobody hears it
    charlie.send(&[C::Speak { channel: '?', text: "guilda".into() }]).unwrap();
    charlie.wait_for("cs", TIMEOUT, |m| matches!(m, S::ServerNotice(_))).unwrap();

    // a channel turned off: the change is confirmed and the line is not said
    charlie.send(&[C::Channel { on: false, channel: '*' }]).unwrap();
    charlie
        .wait_for("cC-", TIMEOUT, |m| matches!(m, S::ChatChannels { on: false, channels } if channels == "*"))
        .unwrap();

    // away: a whisper to Breeze is refused with Im114 and nothing reaches it
    bravo.send(&[C::SetState('A')]).unwrap();
    bravo.wait_for("Im037", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "037")).unwrap();
    alfa.send(&[C::Whisper { name: "Breeze".into(), text: "psiu".into() }]).unwrap();
    alfa.wait_for(
        "Im114",
        TIMEOUT,
        |m| matches!(m, S::Info { code, params } if code == "114" && params.as_deref() == Some("Breeze")),
    )
    .unwrap();
    bravo.send(&[C::SetState('A')]).unwrap();
    bravo.wait_for("Im038", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "038")).unwrap();
    assert!(!heard(&bravo, "psiu"));

    // the date, the who-is and a smiley seen by the map
    alfa.send(&[C::AskDate]).unwrap();
    alfa.wait_for("BD", TIMEOUT, |m| matches!(m, S::ServerDate { year, .. } if *year >= 2024)).unwrap();
    alfa.wait_for("BT", TIMEOUT, |m| matches!(m, S::ServerTime(_))).unwrap();
    alfa.send(&[C::WhoIs("Breeze".into())]).unwrap();
    alfa.wait_for("BWK", TIMEOUT, |m| matches!(m, S::WhoIsAnswer { name, .. } if name == "Breeze")).unwrap();
    alfa.send(&[C::Smiley(4)]).unwrap();
    bravo.wait_for("cS", TIMEOUT, |m| matches!(m, S::SmileyShown { actor, smiley: 4 } if *actor == bow.0)).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}
