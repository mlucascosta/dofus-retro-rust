//! A group of players over real sockets (login and game in one process, as `server` runs them), with three accounts
//! on the synthetic map: Bow (alfa) invites Breeze (bravo), who accepts; the group is made and both get it. Bow invites
//! Chris (charlie), who refuses: Bow is told. The group channel reaches Breeze and not Chris. Breeze leaves: Bow is told
//! the group ended for them (two players only). Accounts, characters and the pack are synthetic (no id of the real game)
//! and written in a temporary folder.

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

/// Starts the game server (with the bags of `inventories`) and the login that offers it, on free ports. Returns the
/// login address.
fn start(accounts: &Path, characters: &Path, inventories: Inventories, start: (u32, i32)) -> String {
    let tickets = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let pack = characters.with_file_name("pack");
    let mut game = GameShared::new(
        ServerId(601),
        Characters::parse(&std::fs::read_to_string(characters).unwrap()).unwrap(),
        tickets.clone(),
    );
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
        accounts: Accounts::parse(&std::fs::read_to_string(accounts).unwrap()).unwrap(),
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

/// Files of the test: three accounts, one character each on the synthetic start map, and the pack.
fn setup(name: &str, map: u32, cell: i32) -> (PathBuf, PathBuf, Inventories) {
    let dir = std::env::temp_dir().join(format!("server-party-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    let characters = dir.join("characters.txt");
    std::fs::write(&accounts, format!("alfa:{PASSWORD}:Teste\nbravo:{PASSWORD}:Teste\ncharlie:{PASSWORD}:Teste\n"))
        .unwrap();
    std::fs::write(
        &characters,
        format!(
            "# characters of the group test\nalfa:Bow:2:0:5:-1:-1:-1:{map}:{cell}:0:0:-1\nbravo:Breeze:4:1:5:-1:-1:-1:{map}:{cell}:0:0:-1\ncharlie:Chris:3:0:5:-1:-1:-1:{map}:{cell}:0:0:-1\n"
        ),
    )
    .unwrap();
    synthetic::write_pack(&dir.join("pack")).unwrap();
    let inventories = Inventories::default();
    (dir, characters, inventories)
}

/// Waits until `game` gets a message that `accepted` takes.
fn expect(game: &mut Connection, label: &'static str, accepted: impl Fn(&S) -> bool) -> S {
    game.wait_for(label, TIMEOUT, accepted).unwrap()
}

#[test]
fn a_group_is_made_refused_chats_only_to_its_members_and_loses_one_on_leaving() {
    let synth = synthetic::maps().remove(0);
    let (dir, characters, inventories) = setup("group", synth.plain.id, synth.input);
    let login_address = start(&dir.join("accounts.txt"), &characters, inventories, (synth.plain.id, synth.input));

    let (mut alfa, list) = open_game(&login_address, "alfa");
    let bow = id_of(&list, "Bow");
    enter(&mut alfa, bow);
    let (mut bravo, list) = open_game(&login_address, "bravo");
    let breeze = id_of(&list, "Breeze");
    enter(&mut bravo, breeze);
    let (mut charlie, list) = open_game(&login_address, "charlie");
    let chris = id_of(&list, "Chris");
    enter(&mut charlie, chris);

    // alfa invites bravo; both get the invitation; bravo accepts: both get the group, alfa as leader, both members
    alfa.send(&[C::PartyInvite("Breeze".into())]).unwrap();
    expect(&mut alfa, "PIK", |m| matches!(m, S::PartyInvited { .. }));
    expect(&mut bravo, "PIK", |m| matches!(m, S::PartyInvited { .. }));
    bravo.send(&[C::PartyAccept]).unwrap();
    expect(&mut bravo, "PCK", |m| matches!(m, S::PartyCreated(l) if l.as_str() == "Bow"));
    expect(&mut alfa, "PCK", |m| matches!(m, S::PartyCreated(l) if l.as_str() == "Bow"));
    let members = match expect(&mut alfa, "PM+", |m| matches!(m, S::PartyMembers { joined: true, .. })) {
        S::PartyMembers { members, .. } => members,
        other => unreachable!("{other:?}"),
    };
    let names: Vec<&str> = members.iter().map(|m| m.name()).collect();
    assert_eq!(names, ["Bow", "Breeze"], "the members, the inviter first");
    expect(&mut alfa, "PR", |m| matches!(m, S::PartyInviteClosed));

    // a name that is not in the game is refused with n; alfa invites chris, chris refuses: alfa is told it is closed
    alfa.send(&[C::PartyInvite("Ninguem".into())]).unwrap();
    expect(&mut alfa, "PIE n", |m| matches!(m, S::PartyInviteRefused(c) if c.as_str() == "n"));
    alfa.send(&[C::PartyInvite("Chris".into())]).unwrap();
    expect(&mut alfa, "PIK", |m| matches!(m, S::PartyInvited { .. }));
    expect(&mut charlie, "PIK", |m| matches!(m, S::PartyInvited { .. }));
    charlie.send(&[C::PartyRefuse]).unwrap();
    expect(&mut charlie, "PR", |m| matches!(m, S::PartyInviteClosed));
    expect(&mut alfa, "PR", |m| matches!(m, S::PartyInviteClosed));

    // the group channel: bravo hears it and alfa gets its own line; chris's first chat is its own map line, so the
    // group line never reached it
    alfa.send(&[C::Speak { channel: '$', text: "group".into() }]).unwrap();
    expect(&mut bravo, "cMK$", |m| matches!(m, S::Chat(c) if c.channel == "$" && c.text == "group"));
    expect(&mut alfa, "cMK$", |m| matches!(m, S::Chat(c) if c.channel == "$" && c.text == "group"));
    charlie.send(&[C::Speak { channel: '*', text: "map".into() }]).unwrap();
    match expect(&mut charlie, "cMK", |m| matches!(m, S::Chat(_))) {
        S::Chat(c) => assert!(c.channel.is_empty() && c.text == "map", "chris hears only the map: {c:?}"),
        other => unreachable!("{other:?}"),
    }

    // bravo leaves: bravo is told it left, and alfa is told the group ended (one player left)
    bravo.send(&[C::PartyLeave(None)]).unwrap();
    expect(&mut bravo, "PV", |m| matches!(m, S::PartyLeft(w) if w.is_empty()));
    expect(&mut alfa, "PV", |m| matches!(m, S::PartyLeft(w) if w.is_empty()));
}
