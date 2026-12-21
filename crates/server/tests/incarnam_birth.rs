//! Incarnam birth over real sockets: the headless-client logs in, creates a new character of breed 8, selects it and
//! enters the game; the map data it receives and the actor list put it on the birth map and cell of the class
//! (spec 31 section 2: map 10294, cell 309). The pack is synthetic (made here, invented data): the grid of a synthetic
//! map is stored under the number 10294, so only the number and the cell come from the specification.

use game_server::{maps, Shared as GameShared};
use headless_client::{actor_cell, grid_from_pack, login, monster_groups, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::fight::FightState;
use retro_game::pathfinding::{compress, find_path, PathOptions};
use retro_game::sight::{line_of_sight, middle_cells};
use retro_game::synthetic;
use retro_protocol::fight::{read_fight_end, read_items};
use retro_protocol::ids::{BreedId, CellId, CharacterId, Color, Gender, ServerId};
use retro_protocol::server::{CharacterSummary, SelectedCharacter};
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};

/// The real level table, levels 1 to 20 of `experiencia.txt` (spec 41 section 4n).
const REAL_LEVELS_1_TO_20: &str =
    "1:0\n2:110\n3:650\n4:1500\n5:2800\n6:4800\n7:7300\n8:10500\n9:14500\n10:19200\n11:25200\n12:32600\n\
    13:41000\n14:50500\n15:61000\n16:75000\n17:91000\n18:115000\n19:142000\n20:171000\n";
use server_common::new_shared_tickets;
use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use store::Store;

const TIMEOUT: Duration = Duration::from_secs(5);
const ACCOUNT: &str = "acct1";
const PASSWORD: &str = "pass1";
const NAME: &str = "Ensaio";
/// The test class of the script (spec 31 section 2).
const BREED: BreedId = BreedId(8);
/// Birth map and cell of that class (spec 31 section 2).
const BIRTH: (u32, i32) = (10294, 309);
/// NPC 843 of quest 172: map 10295, cell 427 (spec 31 section 3). The class question is 3540, answer 3135 (same row).
const NPC_843: (u32, i32) = (10295, 427);
/// Real arrival cell on map 10295: the last hop of the tutorial chain, 10258 cell 463 to 10295 cell 218 (spec 31 section 3,
/// exits table of the pack). The test collapses the chain 10294, 10327, 10273, 10337, 10258 into one exit to this cell.
const ARRIVAL_10295: i32 = 218;

/// The real exit lines (`saidas.txt`, `<map>:<cell>><map>:<cell>`, line numbers in the comments) of every map change the
/// tests take: (map, exit cell, destination map, arrival cell). Where a test collapses a chain into one hop, the row has
/// the real first exit cell and the real last arrival cell of the chain.
const REAL_EXITS: [(u32, i32, u32, i32); 87] = [
    (10294, 405, 10295, 218), // collapsed: 10294:405>10327:349 (line 20632) and 10258:463>10295:218 (line 20580)
    (10295, 26, 10288, 461),  // line 20633
    (10295, 405, 10297, 349), // line 20635
    (10297, 20, 10290, 441),  // line 20638
    (10295, 26, 10290, 117),  // collapsed: 10295:26>10288:461 (line 20633) and 10288:115>10290:117 (line 20614)
    (10288, 115, 10290, 117), // line 20614
    (10290, 24, 10286, 445),  // line 20617
    (10290, 260, 10291, 233), // line 20619
    (10286, 115, 10282, 117), // line 20607
    (10286, 459, 10290, 38),  // line 20610
    (10286, 247, 10287, 274), // line 20609
    (10287, 460, 10288, 40),  // line 20612
    (10282, 231, 10281, 233), // line 20602
    (10282, 102, 10286, 129), // line 20601
    (10281, 405, 10306, 378), // line 20597
    (10281, 218, 10282, 245), // line 20596
    (10306, 260, 10307, 233), // line 20663
    (10306, 392, 10281, 419), // line 20664
    (10306, 455, 10311, 35),  // line 20665
    (10307, 19, 10304, 440),  // line 20666
    (10307, 376, 10308, 378), // line 20669
    (10307, 247, 10306, 245), // line 20667
    (10304, 305, 10303, 332), // line 20658
    (10303, 334, 10280, 361), // line 20656
    (10280, 305, 10278, 303), // line 20590
    (10278, 218, 10277, 245), // line 20586
    (10277, 460, 10286, 40),  // line 20585
    (10291, 318, 10293, 189), // line 20623
    (10293, 453, 10302, 32),  // line 20631
    (10302, 458, 10338, 38),  // line 20654
    (10302, 376, 10312, 349), // line 20653
    (10308, 455, 10309, 34),  // line 20672
    (10308, 363, 10307, 390), // line 20671
    (10309, 453, 10314, 33),  // line 20675
    (10309, 20, 10308, 440),  // line 20673
    (10314, 451, 10317, 31),  // line 20694
    (10314, 18, 10309, 439),  // line 20692
    (10317, 16, 10314, 437),  // line 20697
    (10311, 456, 10312, 34),  // line 20683
    (10311, 20, 10306, 440),  // line 20680
    (10312, 19, 10311, 441),  // line 20684
    (10312, 453, 10332, 32),  // line 20687
    (10332, 18, 10312, 438),  // line 20728
    (10332, 452, 10333, 32),  // line 20731
    (10333, 17, 10332, 438),  // line 20732
    (10333, 405, 10334, 407), // line 20734
    (10334, 86, 10335, 88),   // line 20737
    (10335, 211, 10352, 123), // line 20742
    (10333, 457, 10341, 36),  // line 20735
    (10341, 22, 10333, 442),  // line 20757
    (10290, 456, 10297, 35),  // line 20620
    (10297, 452, 10344, 33),  // line 20641
    (10344, 318, 10343, 291), // line 20768
    (10343, 460, 10348, 40),  // line 20765
    (10348, 459, 10349, 39),  // line 20782
    (10343, 144, 10338, 117), // line 20763
    (10338, 260, 10332, 233), // line 20748
    (10332, 86, 10319, 59),   // line 20729
    (10295, 189, 10258, 448), // line 20634
    (10319, 231, 10317, 233), // line 20706
    (10294, 405, 10327, 349), // line 20632
    (10327, 434, 10273, 276), // line 20721
    (10273, 459, 10337, 32),  // line 20582
    (10297, 363, 10295, 390), // line 20640
    (10297, 289, 10301, 262), // line 20639
    (10301, 260, 10302, 262), // line 20646
    (10338, 457, 10339, 35),  // line 20749
    (10339, 456, 10340, 36),  // line 20753
    (10340, 21, 10339, 442),  // line 20754
    (10339, 21, 10338, 443),  // line 20750
    (10338, 24, 10302, 443),  // line 20746
    (10302, 327, 10354, 310), // line 20651
    (10354, 324, 10302, 341), // line 20792
    (10307, 311, 10358, 338), // line 20668
    (10358, 352, 10307, 325), // line 20799
    (10307, 458, 10310, 38),  // line 20670
    (10310, 24, 10307, 444),  // line 20676
    (10281, 451, 10293, 31),  // line 20598
    (10310, 456, 10313, 36),  // line 20679
    (10313, 456, 10319, 36),  // line 20691
    (10319, 461, 10334, 41),  // line 20707
    (10334, 461, 10342, 40),  // line 20739
    (10352, 108, 10335, 226), // line 20789
    (10339, 247, 10348, 216), // line 20752
    (10348, 189, 10347, 187), // line 20780
    (10347, 202, 10348, 175), // line 20776
    (10348, 231, 10339, 262), // line 20781
];

/// Exit cell on `from` and arrival cell on `to` of the real map change `from` -> `to`.
fn real_exit(from: u32, to: u32) -> (i32, i32) {
    REAL_EXITS
        .iter()
        .find(|e| e.0 == from && e.2 == to)
        .map(|e| (e.1, e.3))
        .unwrap_or_else(|| panic!("no real exit from {from} to {to}"))
}

/// The real map change `from` -> `to` as a step of a walk: (exit cell, destination map).
fn step(from: u32, to: u32) -> (i32, u32) {
    (real_exit(from, to).0, to)
}
const QUESTION: u32 = 3540;
const ANSWER: u32 = 3135;

/// Starts the game server and the login that offers it, on free ports. Returns the login address and the game port.
fn start(
    accounts: &Path,
    store: &Arc<Store>,
    pack: &Path,
    start: (u32, i32),
    exits: BTreeMap<(u32, i32), maps::Exit>,
    setup: impl FnOnce(&mut GameShared),
) -> (String, u16) {
    let tickets = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let characters = game_server::persist::load(store.clone()).unwrap().characters;
    let mut game = GameShared::new(ServerId(601), characters, tickets.clone());
    game.maps = maps::load(Some(pack), None, start).unwrap().with_exits(exits).unwrap();
    game.start = start;
    setup(&mut game);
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

fn options(login_address: &str, account: &str, password: &str) -> Options {
    Options {
        login: login_address.into(),
        account: account.into(),
        password: password.into(),
        name: NAME.into(),
        timeout: TIMEOUT,
        ..Options::default()
    }
}

/// A new login (a new ticket), then the game connection up to the character list: hello, ticket, version, list.
fn open_game(login_address: &str, game_port: u16) -> (Connection, Vec<CharacterSummary>) {
    open_game_as(login_address, game_port, ACCOUNT, PASSWORD)
}

/// Like [`open_game`], on another account.
fn open_game_as(
    login_address: &str,
    game_port: u16,
    account: &str,
    password: &str,
) -> (Connection, Vec<CharacterSummary>) {
    let entry: GameEntry = login(&options(login_address, account, password), &mut |_| {}).unwrap();
    assert_eq!((entry.host.as_str(), entry.port), ("127.0.0.1", game_port));
    let mut game = Connection::connect(format!("{}:{}", entry.host, entry.port).parse().unwrap(), TIMEOUT).unwrap();
    game.tap = TAP.with(|t| t.borrow().clone());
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

fn select(game: &mut Connection, id: CharacterId) -> SelectedCharacter {
    game.send(&[C::SelectCharacter(id)]).unwrap();
    match game.wait_for("ASK/ASE", TIMEOUT, |m| matches!(m, S::SelectedCharacter(_) | S::SelectionRefused)).unwrap() {
        S::SelectedCharacter(selected) => selected,
        other => panic!("the character was not selected: {other:?}"),
    }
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

/// A synthetic pack whose first map is also stored under each given number (the grid is synthetic, only the numbers
/// come from the specification). Returns the date of the map files, which the client needs to read the grid.
fn seed_pack(pack: &Path, numbers: &[u32]) -> String {
    synthetic::write_pack(pack).unwrap();
    let first = synthetic::maps().remove(0).plain.id;
    let maps_dir = pack.join("mapas");
    let source = std::fs::read_dir(&maps_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{first}_")))
        .expect("the synthetic pack has the first map");
    let date = source.file_stem().unwrap().to_string_lossy().split_once('_').unwrap().1.to_owned();
    // the grid stays synthetic, but every real exit and arrival cell of the table is walkable on it
    let cells: Vec<i32> = REAL_EXITS.iter().flat_map(|e| [e.1, e.3]).collect();
    let open = synthetic::first_map_with_open_cells(&cells);
    for number in numbers {
        std::fs::write(maps_dir.join(format!("{number}_{date}.txt")), &open).unwrap();
    }
    date
}

/// Creates the character of the script on a new account, selects it and enters the game: returns its id.
fn create_and_enter(game: &mut Connection) -> (CharacterId, u32, Option<i32>) {
    game.send(&[C::CreateCharacter {
        name: NAME.into(),
        breed: BREED,
        gender: Gender::Male,
        colors: [Color::NONE; 3],
    }])
    .unwrap();
    game.wait_for("AAK", TIMEOUT, |m| matches!(m, S::CreationAccepted)).unwrap();
    let list = request_list(game);
    let id = list[0].id;
    let selected = select(game, id);
    assert_eq!((selected.name.as_str(), selected.breed), (NAME, i32::from(BREED.0)));
    let (map, cell) = enter_map(game, id);
    (id, map, cell)
}

#[test]
fn new_breed_8_character_is_born_on_the_incarnam_map() {
    let dir = std::env::temp_dir().join(format!("server-birth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    // the birth map of the class: the file of the first synthetic map, under the number of the specification
    seed_pack(&pack, &[BIRTH.0]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, BTreeMap::new(), |_| {});

    let (mut game, list) = open_game(&login_address, game_port);
    assert!(list.is_empty(), "a new account has no character: {list:?}");
    let (_, map, cell) = create_and_enter(&mut game);
    assert_eq!(map, BIRTH.0, "the character is born on the Incarnam map (spec 31 section 2)");
    assert_eq!(cell, Some(BIRTH.1), "the character stands on the birth cell (spec 31 section 2)");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The newborn reaches NPC 843 on map 10295 by a map change, opens the dialog, answers the class question 3540 and
/// quest 172 starts on its first step (spec 31 section 3; the quest message is the status line of spec 19 section 1).
#[test]
fn newborn_breed_8_starts_quest_172_through_npc_843_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest172-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0, NPC_843.0]);
    // the real first exit cell of the birth map (405) leads to the map of the NPC, arriving on the real cell 218
    let (exit_cell, _) = real_exit(BIRTH.0, NPC_843.0);
    let exits =
        BTreeMap::from([((BIRTH.0, exit_cell), maps::Exit { map: NPC_843.0, cell: ARRIVAL_10295, side: None })]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        game.npcs =
            game_server::npcs::Npcs::parse(&format!("{}:{}:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n", NPC_843.0, NPC_843.1))
                .unwrap();
        game.dialogs =
            game_server::dialogs::Dialogs::parse(&format!("N843:{QUESTION}\nQ{QUESTION}::{ANSWER}\nR{ANSWER}:M172\n"))
                .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));

    // walk to the exit cell along the shortest path, as the client does, and follow the map change
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid of the birth map");
    let cells = find_path(&grid, BIRTH.1, exit_cell, &PathOptions::default()).expect("a path to the exit");
    let path = compress(&grid, BIRTH.1, &cells, false).expect("a compressed path");
    game.send(&[C::RequestMove(path)]).unwrap();
    let moved = game.wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == id.0)).unwrap();
    let S::Movement { action, .. } = moved else { unreachable!("{moved:?}") };
    game.send(&[C::ActionFinished(action)]).unwrap();
    let changed = game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    assert!(matches!(changed, S::MapData { map, .. } if map.0 == NPC_843.0), "the exit leads to the NPC map");
    game.seen.clear();
    game.send(&[C::RequestMapContent]).unwrap();
    game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
    assert_eq!(
        actor_cell(&game.seen, -1),
        Some(NPC_843.1),
        "NPC 843 stands on cell 427 of map 10295 (spec 31 section 3)"
    );

    // the dialog: question 3540 with the answer 3135, then the answer starts quest 172
    game.send(&[C::DialogStart(-1)]).unwrap();
    let question = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. } | S::DialogRefused)).unwrap();
    let S::DialogQuestion { question, answers, .. } = question else {
        panic!("the dialog did not start: {question:?}")
    };
    assert_eq!((question, answers), (QUESTION, vec![ANSWER]));
    game.send(&[C::DialogAnswer { question: QUESTION, answer: ANSWER }]).unwrap();
    let started = game.wait_for("Im054", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "054")).unwrap();
    assert!(
        matches!(started, S::Info { params: Some(ref p), .. } if p == "172"),
        "the quest 172 start notice: {started:?}"
    );
    game.wait_for("DV", TIMEOUT, |m| matches!(m, S::DialogEnded)).unwrap();
    game.send(&[C::QuestSteps(172)]).unwrap();
    let status = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap();
    let S::QuestStatus(status) = status else { unreachable!() };
    assert_eq!(status.write(), "172;0;0|329|7130,0;713,0|||3548", "quest 172 is on its first step (spec 31 section 3)");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// One level of a class spell, read from the pack's `feiticos.txt`: AP cost, range, line of sight and the average
/// damage of its damage effects (96 to 100).
#[derive(Clone)]
struct PackSpell {
    id: u32,
    ap: i64,
    min: i32,
    max: i32,
    sight: bool,
    average: f64,
    /// The damage effects (96 water, 97 earth, 98 air, 99 fire, 100 neutral) with their average: the fight player weighs
    /// them by the resistances of the monster it hits.
    elements: Vec<(i64, f64)>,
    /// The limits of the spell level (`feiticos-alvos.txt`): casts per turn, casts per target and turns of wait; 0 for none.
    limits: (u32, u32, u32),
}

impl PackSpell {
    fn parse(line: &str) -> PackSpell {
        let f: Vec<&str> = line.splitn(7, ':').collect();
        let elements: Vec<(i64, f64)> = f[6]
            .split('|')
            .filter_map(|e| {
                let p: Vec<i64> = e.split(',').filter_map(|x| x.parse().ok()).collect();
                (p.len() >= 3 && (96..=100).contains(&p[0])).then(|| (p[0], (p[1] + p[2]) as f64 / 2.0))
            })
            .collect();
        let average = elements.iter().map(|e| e.1).sum();
        PackSpell {
            id: f[0].parse().unwrap(),
            ap: f[2].parse().unwrap(),
            min: f[3].parse().unwrap(),
            max: f[4].parse().unwrap(),
            sight: f[5] == "1",
            average,
            elements,
            limits: (0, 0, 0),
        }
    }
}

/// The number the fight player gives the weapon it wears, among its spells: a strike (`GA303`) and not a cast.
const WEAPON_SPELL: u32 = 999_999;

/// The weapon worn as a spell of the fight player (spec 50, T228): the AP and the range of its sheet in `armas.txt` and the
/// damage lines of the object, the class factor of breed 8 (sword 100 %, hammer 95 %, the rest 90 %) on their average.
fn weapon_as_spell(pack: &Path, model: u32, kind: u32, effects: &str) -> Option<PackSpell> {
    let sheets = std::fs::read_to_string(pack.join("servidor/armas.txt")).ok()?;
    let sheet: Vec<i64> = sheets
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{model}:")))?
        .split(':')
        .filter_map(|x| x.parse().ok())
        .collect();
    let factor = match kind {
        6 => 1.0,
        7 => 0.95,
        _ => 0.9,
    };
    let elements: Vec<(i64, f64)> = effects
        .split(',')
        .filter_map(|entry| {
            let f: Vec<&str> = entry.split('#').collect();
            let hex = |i: usize| f.get(i).and_then(|x| i64::from_str_radix(x, 16).ok());
            let id = hex(0)?;
            // the damage lines (96 to 100), as the dice give them
            if !(96..=100).contains(&id) {
                return None;
            }
            Some((id, (hex(1)? + hex(2)?) as f64 / 2.0 * factor))
        })
        .collect();
    let average = elements.iter().map(|e| e.1).sum();
    Some(PackSpell {
        id: WEAPON_SPELL,
        ap: sheet[0],
        min: sheet[1] as i32,
        max: sheet[2] as i32,
        sight: false,
        average,
        elements,
        limits: (0, 0, 0),
    })
}

/// What a test observes of the fight a helper plays, at the moments the client would draw it.
enum Stage {
    /// The places are known and I have not placed yet.
    Placement,
    /// My turn began and I have not acted.
    MyTurn,
}

type Observer = Box<dyn FnMut(Stage, &FightState, &retro_game::grid::Grid)>;

/// What each monster grade deals in a round (the sheet's spells at their average), set once by the party's helper: the fight
/// player kills the dangerous ones first.
static FOE_THREAT: std::sync::OnceLock<BTreeMap<(u32, u8), f64>> = std::sync::OnceLock::new();

thread_local! {
    /// Where the connections opened by `open_game_as` copy every message they read (a graphical client reads it).
    static TAP: std::cell::RefCell<Option<std::sync::mpsc::Sender<S>>> = const { std::cell::RefCell::new(None) };
    static FIGHT_OBSERVER: std::cell::RefCell<Option<Observer>> = const { std::cell::RefCell::new(None) };
    /// The `Im` notices `play_fight` read while the fight ran (the fight loop consumes them).
    /// The class spells the fight player picks from (read from the pack); empty: the player casts spell 143 next to the foe.
    static PACK_SPELLS: std::cell::RefCell<Vec<PackSpell>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The self buff the fight player casts first and again when it ends: spell, AP and the turns it lasts (spec 50, T229).
    /// The foe the whole party hits (the same cell of memory for the four threads of a group fight): set per fight.
    static FOCUS: std::cell::RefCell<Option<std::sync::Arc<std::sync::Mutex<Option<i64>>>>> = const { std::cell::RefCell::new(None) };
    /// The self buff that adds life for many turns (effect 125): spell and AP; cast once a fight, after the damage buff.
    static LIFE_BUFF: std::cell::Cell<Option<(u32, i64)>> = const { std::cell::Cell::new(None) };
    static BUFF_SPELL: std::cell::Cell<Option<(u32, i64, u32, u32)>> = const { std::cell::Cell::new(None) };
    /// The characteristics of the character the fight player plays (strength, vitality, wisdom, chance, agility,
    /// intelligence) as its last sheet showed them: `grow_character` sets them; zeros weigh the spells by their base damage.
    static TRAITS: std::cell::Cell<[i64; 6]> = const { std::cell::Cell::new([0; 6]) };
    static FIGHT_NOTICES: std::cell::RefCell<Vec<S>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The raw `GE` message of the last fight `play_fight` saw end.
    static LAST_FIGHT_END: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// The last `As` sheet the fight player read while a fight ran (the fight loop consumes them).
    /// The turns the fight player has played in the fight on this thread (the rounds a character took part in, T236).
    static TURNS_PLAYED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static LAST_SHEET: std::cell::RefCell<Option<retro_protocol::map::Stats>> = const { std::cell::RefCell::new(None) };
    /// The experience the character has after the last fight `fight_group` won (from its entry of the fight end).
    static LAST_FIGHT_XP: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    /// The items (model, quantity) the last fight `fight_group` won put in the bag, from its entry of the fight end.
    static LAST_FIGHT_ITEMS: std::cell::RefCell<Vec<(u32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The life of the character through the fight being played, and what the last fight cost and paid (spec 50 section T198).
    static LIFE_TRACK: std::cell::RefCell<FightDetail> = std::cell::RefCell::new(FightDetail::default());
    /// The clock of the session the test built (the respawn of the groups and the rest wait for it).
    static SESSION_CLOCK: std::cell::RefCell<Option<game_server::Clock>> = const { std::cell::RefCell::new(None) };
    /// Set while a test builds a leveled session: the character is seeded at level 1, in the administration group (the
    /// console `LEVEL` raises it), and the session loads the class and the experience tables of the pack.
    static LEVELED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The base points of wisdom `grow_character` buys before the element (read once, then back to 0).
    static WISDOM_POINTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// What one fight cost the character and paid: the life at the placement, the life taken and given back by effects during
/// the fight, the life at the end, the turns of the character, the experience, the kamas and the items won.
#[derive(Default, Clone, Debug)]
struct FightDetail {
    start: i64,
    max: i64,
    taken: i64,
    healed: i64,
    end: i64,
    turns: u32,
    xp: i64,
    kamas: i64,
    items: Vec<(u32, u32)>,
    won: bool,
}

/// Notes the (monster, grade) of the fighters a `GM` message shows (a monster of a fight, kind -2: model in the name, grade
/// in the eighth field).
fn note_monsters(m: &S, models: &mut BTreeMap<i64, (u32, u8)>) {
    use retro_protocol::map::{ActorChange, ActorKind};
    // a summon comes in the action 181 of its summoner: the fields are the summoner, the cell with its sign, 1, 0, the id, the
    // monster, -2, the look and the grade
    if let S::GameAction { kind: 181, fields, .. } = m {
        if let (Some(Ok(id)), Some(Ok(model)), Some(Ok(grade))) = (
            fields.get(4).map(|x| x.parse::<i64>()),
            fields.get(5).map(|x| x.parse::<u32>()),
            fields.get(8).map(|x| x.parse::<u8>()),
        ) {
            models.insert(id, (model, grade));
        }
        return;
    }
    let S::MapActors(changes) = m else { return };
    for change in changes {
        let (ActorChange::Enter(a) | ActorChange::Change(a)) = change else { continue };
        if let (Some(ActorKind::Fighter(-2 | -1)), Some(id), Ok(model)) = (a.kind(), a.id(), a.name().parse::<u32>()) {
            if let Some(grade) = a.fields.get(7).and_then(|g| g.parse::<u8>().ok()) {
                models.insert(id, (model, grade));
            }
        }
    }
}

/// The sheet of a monster grade in `monstros-fichas.txt`: its life and its seven resistances (neutral, earth, fire, water,
/// air, then the two dodges); None for a fighter the pack does not know (a summon, a character).
fn monster_sheet(of: (u32, u8)) -> Option<(i64, [i64; 7])> {
    type Sheets = BTreeMap<(u32, u8), (i64, [i64; 7])>;
    thread_local! {
        static SHEETS: std::cell::OnceCell<Sheets> = const { std::cell::OnceCell::new() };
    }
    // without the pack (the synthetic tests) no sheet is known
    std::env::var_os("DOFUS_RETRO_DADOS")?;
    SHEETS.with(|cell| {
        cell.get_or_init(|| {
            pack_file("monstros-fichas.txt")
                .lines()
                .filter(|l| !l.starts_with('#'))
                .filter_map(|l| {
                    let f: Vec<&str> = l.split(':').collect();
                    let r: Vec<i64> = f.get(7)?.split(',').filter_map(|x| x.parse().ok()).collect();
                    let sheet = (f.get(3)?.parse().ok()?, <[i64; 7]>::try_from(r).ok()?);
                    Some(((f[0].parse().ok()?, f[1].parse().ok()?), sheet))
                })
                .collect()
        })
        .get(&of)
        .copied()
    })
}

/// The resistances of a monster grade, zeros for a fighter the pack does not know.
fn foe_resistances(of: Option<(u32, u8)>) -> [i64; 7] {
    of.and_then(monster_sheet).map_or([0; 7], |s| s.1)
}

/// The life of all the members of a group together, by the sheets: what a player reads in the monster levels to pick the
/// group it can beat.
fn group_life(members: &[(u32, u8)]) -> i64 {
    members.iter().map(|m| monster_sheet(*m).map_or(0, |s| s.0)).sum()
}

/// The life a cast of `spell` is expected to take from a monster with `resistances`: each damage effect at its average,
/// raised by the characteristic of its element (`TRAITS`), less the percent resistance of its element (neutral, earth, fire, water, air in the sheet; effects 100, 97, 99, 96, 98).
fn expected_damage(spell: &PackSpell, resistances: &[i64; 7]) -> f64 {
    let traits = TRAITS.get();
    spell
        .elements
        .iter()
        .map(|&(effect, average)| {
            // the element is raised by its characteristic: strength (neutral, earth), chance, intelligence, agility
            let stat = match effect {
                96 => traits[3],
                98 => traits[4],
                99 => traits[5],
                _ => traits[0],
            };
            let average = average * (100 + stat.max(0)) as f64 / 100.0;
            let resistance = match effect {
                100 => resistances[0],
                97 => resistances[1],
                99 => resistances[2],
                96 => resistances[3],
                _ => resistances[4],
            };
            average * (100 - resistance.min(100)) as f64 / 100.0
        })
        .sum()
}

/// Per caster and spell: casts, life taken from my team, life given to the foes.
type CastTotals = BTreeMap<String, (u32, i64, i64)>;

thread_local! {
    /// `CAST_LOG`: per (caster, spell) the casts, the life taken from my team and the life the foes were given.
    static CAST_STATS: std::cell::RefCell<(Option<String>, CastTotals)> =
        const { std::cell::RefCell::new((None, BTreeMap::new())) };
}

/// `CAST_LOG`: the spells of a fight by who cast them (read by the first fighter of my team only, since all see the same
/// fight), printed at the end: how many casts, the life they took from my team and the life they gave the foes.
fn log_casts(m: &S, fs: &FightState, models: &BTreeMap<i64, (u32, u8)>) {
    use retro_protocol::fight::FightAction as A;
    let team = fs.my_fighter().and_then(|f| f.team);
    if fs.fighters.values().filter(|f| f.team == team).map(|f| f.id).min() != Some(fs.me) {
        return;
    }
    let name = |id: i64| match models.get(&id) {
        Some((model, _)) => format!("foe {model}"),
        None => "ally".to_string(),
    };
    let ally = |id: i64| fs.fighters.get(&id).is_some_and(|f| f.team == team);
    CAST_STATS.with(|cell| {
        let (cur, stats) = &mut *cell.borrow_mut();
        match m {
            S::GameAction { kind, fields, .. } => match A::read(*kind, fields) {
                Some(A::SpellCast { caster, spell, .. }) => {
                    let key = format!("{} spell {spell}", name(caster));
                    stats.entry(key.clone()).or_default().0 += 1;
                    *cur = Some(key);
                }
                Some(A::Life { target, delta, .. }) => {
                    if let Some(k) = cur.clone() {
                        if delta < 0 && ally(target) {
                            stats.entry(k).or_default().1 -= delta;
                        } else if delta > 0 && !ally(target) {
                            stats.entry(k).or_default().2 += delta;
                        }
                    }
                }
                Some(A::Heal { target, amount, .. }) if !ally(target) => {
                    if let Some(k) = cur.clone() {
                        stats.entry(k).or_default().2 += amount;
                    }
                }
                _ => {}
            },
            S::FightEnded { .. } => {
                for (k, v) in stats.iter() {
                    eprintln!("CASTS {k}: casts {}, taken from my team {}, given to foes {}", v.0, v.1, v.2);
                }
                stats.clear();
                *cur = None;
            }
            _ => {}
        }
    });
}

/// The damage a point of AP is worth to the fight player in one turn (about what a cast of the class spells takes per AP).
const AP_WORTH: f64 = 8.0;

/// How much more the life of the focus foe is worth to the fight player (spec 50, T230).
const FOCUS_WEIGHT: f64 = 1.5;

/// Plays the fight as the client does until the end: answers the actions of the others, and in my turn walks the fight
/// grid toward the foe and casts the class spell 143 when next to it (4 AP, range 1: spec 41 section 4m, spec 31
/// section 3). Returns whether the GE message came.
fn play_fight(game: &mut Connection, fs: &mut FightState, grid: &retro_game::grid::Grid) -> bool {
    play_fight_for(game, fs, grid, Duration::from_secs(20))
}

/// `play_fight` with a time limit: false when the fight has not ended after `limit`.
fn play_fight_for(game: &mut Connection, fs: &mut FightState, grid: &retro_game::grid::Grid, limit: Duration) -> bool {
    let observe = |stage: Stage, fs: &FightState| {
        FIGHT_OBSERVER.with(|o| {
            if let Some(f) = o.borrow_mut().as_mut() {
                f(stage, fs, grid)
            }
        })
    };
    let mut clock = 0u64;
    let mut ended = false;
    let deadline = std::time::Instant::now() + limit;
    // the (monster, grade) of each fighter the server showed, to read its resistances in the pack
    let models: std::cell::RefCell<BTreeMap<i64, (u32, u8)>> = std::cell::RefCell::new(BTreeMap::new());
    game.seen.iter().for_each(|m| note_monsters(m, &mut models.borrow_mut()));
    // reads, applying and acknowledging, until the message `until` accepts has been handled (no fixed pauses: the
    // server answers an action with a known closing message); None when the fight ended
    let mut drain = |game: &mut Connection, fs: &mut FightState, until: &dyn Fn(&S) -> bool| -> Option<bool> {
        let mut turn = false;
        loop {
            let Ok(m) = game.wait_for("fight", TIMEOUT, |_| true) else { return Some(turn) };
            clock += 1;
            fs.apply(&m, clock);
            if let Some(me) = fs.my_fighter() {
                LIFE_TRACK.with(|t| {
                    let mut t = t.borrow_mut();
                    if t.max == 0 {
                        (t.start, t.max, t.end) = (me.life, me.max_life, me.life);
                    } else if me.life < t.end {
                        t.taken += t.end - me.life;
                    } else {
                        t.healed += me.life - t.end;
                    }
                    t.end = me.life;
                });
            }
            note_monsters(&m, &mut models.borrow_mut());
            if std::env::var_os("CAST_LOG").is_some() {
                log_casts(&m, fs, &models.borrow());
            }
            if matches!(m, S::Info { .. }) {
                FIGHT_NOTICES.with(|slot| slot.borrow_mut().push(m.clone()));
            }
            let stop = until(&m);
            match m {
                S::Movement { action, .. } => game.send(&[C::ActionFinished(action)]).unwrap(),
                S::GameAction { action: Some(a), .. } if a > 0 => game.send(&[C::ActionFinished(a)]).unwrap(),
                S::FightEnded { raw, .. } => {
                    LAST_FIGHT_END.with(|slot| *slot.borrow_mut() = Some(raw));
                    return None;
                }
                S::Stats(sheet) => LAST_SHEET.with(|slot| *slot.borrow_mut() = Some(sheet)),
                S::TurnStarted { id, .. } if id == fs.me => {
                    turn = true;
                    LIFE_TRACK.with(|t| t.borrow_mut().turns += 1);
                    if std::env::var_os("FIGHT_LOG").is_some() {
                        let me = fs.my_fighter().cloned();
                        let foes: Vec<_> = fs
                            .fighters
                            .values()
                            .filter(|f| f.team != me.as_ref().and_then(|m| m.team) && !f.dead && f.life > 0)
                            .map(|f| (f.cell, f.life))
                            .collect();
                        eprintln!(
                            "my turn: me {:?} foes {foes:?}",
                            me.map(|m| (m.cell, m.life, m.max_life, m.ap, m.mp))
                        );
                    }
                }
                _ => {}
            }
            if stop {
                return Some(turn);
            }
        }
    };
    let mut spells = PACK_SPELLS.with(|slot| slot.borrow().clone());
    if spells.is_empty() {
        // no class spells given: the first class spell, 143, next to the foe (4 AP, range 1)
        spells.push(PackSpell {
            id: 143,
            ap: 4,
            min: 1,
            max: 1,
            sight: false,
            average: 1.0,
            elements: vec![(100, 1.0)],
            limits: (0, 0, 0),
        });
    }
    let me_id = fs.me;
    let my_turn = move |m: &S| matches!(m, S::TurnStarted { id, .. } if *id == me_id);
    let cast_seen = std::cell::Cell::new(false);
    // a cast ends with the closing message of its action; a refusal answers with the notice 1170 to 1176 or, for the limits
    // of the spell, with nothing at all
    let cast_done = |m: &S| {
        let done = matches!(m, S::ActionFinishedBy { id, .. } if *id == me_id);
        cast_seen.set(cast_seen.get() || done);
        done || matches!(m, S::Info { code, .. } if (1170..=1176).contains(&code.parse::<u32>().unwrap_or(0)))
    };
    let move_done = |m: &S| matches!(m, S::GameAction { kind: 129, .. });
    // the casts of this turn (spell, target cell), the turn each spell was last cast and the turn count: the limits of the
    // spell levels (per turn, per target, wait) are kept as the server keeps them, since a cast it refuses has no answer
    let mut casts: Vec<(u32, i32)> = Vec::new();
    let mut refused: Vec<(u32, i32)> = Vec::new();
    let mut last_cast: BTreeMap<u32, u32> = BTreeMap::new();
    let mut turn_no: u32 = 0;
    let mut last_buff: Option<u32> = None;
    let mut life_cast = false;
    let mut last_life: u32 = 0;
    while std::time::Instant::now() < deadline {
        match drain(game, fs, &my_turn) {
            None => {
                ended = true;
                break;
            }
            Some(false) => continue,
            Some(true) => observe(Stage::MyTurn, fs),
        }
        casts.clear();
        refused.clear();
        turn_no += 1;
        TURNS_PLAYED.with(|t| t.set(turn_no));
        let turn_start = fs.my_fighter().map(|m| (m.ap, m.mp, m.cell)).unwrap_or_default();
        let foe_total = |fs: &FightState| -> i64 {
            let team = fs.my_fighter().and_then(|m| m.team);
            fs.fighters.values().filter(|f| f.team != team && !f.dead).map(|f| f.life.max(0)).sum()
        };
        let life_start = foe_total(fs);
        // the buff goes on the caster first, when the fight starts and each time it has run out
        // the buff is cast again once it has run out and the spell's wait is over: the server refuses a cast inside the wait
        // with no answer at all, and the test then waited `TIMEOUT` (5 s) for it every turn (spec 50, T232)
        if let Some((buff, cost, turns, wait)) = BUFF_SPELL.get() {
            let me = fs.my_fighter().cloned().expect("me");
            // `JITTER=k`: the member whose id is k modulo 8 casts the damage buff one turn late; the dice of the fight are
            // fixed by what was cast, so this gives another fight of the same strength to compare tactics over
            let late = std::env::var("JITTER")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .is_some_and(|k| k > 0 && turn_no == 1 && fs.me % 8 == k % 8);
            if me.ap >= cost && !late && last_buff.is_none_or(|t| turn_no >= t + turns.max(wait)) {
                cast_seen.set(false);
                game.send(&[C::CastSpell { spell: buff, cell: CellId(me.cell as u16) }]).unwrap();
                if drain(game, fs, &cast_done).is_none() {
                    return true;
                }
                if std::env::var_os("FIGHT_LOG").is_some() {
                    eprintln!("buff {buff} cast on turn {turn_no}: done {}", cast_seen.get());
                }
                // a refused cast is not tried again before the buff would have run out
                last_buff = Some(turn_no);
            }
        }
        let mut moved = false;
        // the life buff goes on the caster once, from the second turn when its AP are there
        if let Some((spell, cost)) = LIFE_BUFF.get() {
            let me = fs.my_fighter().cloned().expect("me");
            // in the rooms of the list dungeon it is cast again each time its wait is over (5 turns; it lasts 20 and the
            // bonuses of the casts add up, as the game's buff list adds them: spec 50, T237)
            let again = LIFE_RECAST.load(std::sync::atomic::Ordering::Relaxed);
            let due = !life_cast || (again > 0 && turn_no >= last_life + again);
            if me.ap >= cost && due && turn_no >= 2 {
                cast_seen.set(false);
                game.send(&[C::CastSpell { spell, cell: CellId(me.cell as u16) }]).unwrap();
                if drain(game, fs, &cast_done).is_none() {
                    return true;
                }
                if std::env::var_os("FIGHT_LOG").is_some() {
                    eprintln!(
                        "life buff {spell} cast on turn {turn_no}: done {} notice {:?}",
                        cast_seen.get(),
                        FIGHT_NOTICES.with(|n| n.borrow().last().cloned())
                    );
                }
                life_cast = cast_seen.get() || life_cast;
                last_life = turn_no;
            }
        }
        for _ in 0..12 {
            let me = fs.my_fighter().cloned().expect("me");
            let others = fs.occupied(fs.me);
            let foes: Vec<retro_game::fight::Fighter> =
                fs.fighters.values().filter(|f| f.team != me.team && !f.dead && f.life > 0).cloned().collect();
            if foes.is_empty() {
                break;
            }
            // the damage a foe deals in a round (the sheet's spells), what a player reads to pick whom to kill first
            let allies: Vec<i32> =
                fs.fighters.values().filter(|f| f.team == me.team && !f.dead && f.life > 0).map(|f| f.cell).collect();
            // whether some spell of the party takes life from `foe` (a cast on a foe that resists its element at 100 percent
            // takes none: spec 50, T247); the party kills only what it can hurt while such a foe is in the fight
            let hurts = |foe: &retro_game::fight::Fighter| -> bool {
                let resistances = foe_resistances(models.borrow().get(&foe.id).copied());
                spells.iter().any(|s| s.average > 0.0 && expected_damage(s, &resistances) > 0.0)
            };
            let any_hurt = foes.iter().any(&hurts);
            // the foe the party kills together (the most dangerous one that can strike it soon, kept until it falls): the
            // life a spell takes from it counts more, so the four do not split their damage over foes that heal
            let focus_id = FOCUS.with(|slot| {
                let slot = slot.borrow();
                let shared = slot.as_ref()?;
                let mut held = shared.lock().ok()?;
                if held.is_none_or(|id| !foes.iter().any(|f| f.id == id)) {
                    let near = |f: &retro_game::fight::Fighter| {
                        fs.fighters.values().any(|a| a.team == me.team && !a.dead && grid.distance(a.cell, f.cell) <= 5)
                    };
                    let rank = |f: &retro_game::fight::Fighter| -> f64 {
                        let key = models.borrow().get(&f.id).copied();
                        key.and_then(|k| FOE_THREAT.get().and_then(|t| t.get(&k).copied())).unwrap_or(50.0)
                    };
                    *held = foes
                        .iter()
                        .filter(|f| near(f) && (hurts(f) || !any_hurt))
                        .max_by(|a, b| rank(a).total_cmp(&rank(b)).then(b.life.cmp(&a.life)))
                        .map(|f| f.id);
                }
                *held
            });
            let threat = |foe: &retro_game::fight::Fighter| -> f64 {
                let key = models.borrow().get(&foe.id).copied();
                let base = key.and_then(|k| FOE_THREAT.get().and_then(|t| t.get(&k).copied())).unwrap_or(50.0).max(1.0);
                let base = if Some(foe.id) == focus_id { base * FOCUS_WEIGHT } else { base };
                // a foe too far to strike the party next turn (its MP and a step) weighs less
                if allies.iter().all(|&a| grid.distance(a, foe.cell) > 4) {
                    base * 0.3
                } else {
                    base
                }
            };
            // the life a cast of `s` from `from` on `foe` is expected to take (None when it cannot be cast: AP, range, line of
            // sight, the limits of the level), `casts` being the casts already made or planned this turn
            let usable = |s: &PackSpell,
                          from: i32,
                          ap: i64,
                          foe: &retro_game::fight::Fighter,
                          casts: &[(u32, i32)]|
             -> Option<f64> {
                let (per_turn, per_target, wait) = s.limits;
                let (turn, target) = (
                    casts.iter().filter(|c| c.0 == s.id).count() as u32,
                    casts.iter().filter(|c| **c == (s.id, foe.cell)).count() as u32,
                );
                let distance = grid.distance(from, foe.cell);
                (s.average > 0.0
                    && !refused.contains(&(s.id, foe.cell))
                    && (per_turn == 0 || turn < per_turn)
                    && (per_target == 0 || target < per_target)
                    && last_cast.get(&s.id).is_none_or(|t| turn_no >= t + wait)
                    && ap >= s.ap
                    && (s.min..=s.max).contains(&distance)
                    && (!s.sight
                        || (line_of_sight(grid, from, foe.cell)
                            && !middle_cells(grid, from, foe.cell).iter().any(|c| others.contains(c)))))
                .then(|| expected_damage(s, &foe_resistances(models.borrow().get(&foe.id).copied())))
                .filter(|taken| *taken > 0.0)
            };
            // the worth of that damage per AP: the share of the foe's life it takes (a kill counting one more) times the
            // damage the foe deals in a round, so the weak and dangerous die first
            let value = |taken: f64, s: &PackSpell, life: i64, foe: &retro_game::fight::Fighter| -> f64 {
                let life = life.max(1) as f64;
                (taken.min(life) / life + if taken >= life { 1.0 } else { 0.0 }) * threat(foe) / s.ap.max(1) as f64
            };
            // the turn played greedily from `from`: the total worth of what the AP buy there and the first cast, the foes'
            // life going down as the casts land
            let plan = |from: i32, ap: i64| -> (f64, Option<(u32, retro_game::fight::Fighter)>) {
                let mut lives: Vec<i64> = foes.iter().map(|f| f.life).collect();
                let mut sim = casts.clone();
                let (mut left, mut total, mut first) = (ap, 0.0, None);
                loop {
                    let pick = foes
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| lives[*i] > 0)
                        .flat_map(|(i, foe)| {
                            let sim = &sim;
                            let live = lives[i];
                            spells.iter().filter_map(move |s| {
                                usable(s, from, left, foe, sim).map(|t| (i, s, t, value(t, s, live, foe)))
                            })
                        })
                        .max_by(|a, b| a.3.total_cmp(&b.3).then(foes[b.0].life.cmp(&foes[a.0].life)));
                    let Some((i, s, taken, w)) = pick else { break };
                    lives[i] -= taken as i64;
                    sim.push((s.id, foes[i].cell));
                    left -= s.ap;
                    total += w * s.ap as f64;
                    first.get_or_insert((s.id, foes[i].clone()));
                }
                (total, first)
            };
            let engaged = |cell: i32| foes.iter().any(|f| grid.distance(cell, f.cell) == 1);
            // the damage the foes can bring to a cell next turn: those a walk of their MP and a step reach
            let exposure =
                |cell: i32| foes.iter().filter(|f| grid.distance(cell, f.cell) <= 4).map(&threat).sum::<f64>();
            let here = plan(me.cell, me.ap);
            if turn_no == 1 && std::env::var_os("FIGHT_LOG").is_some() && !moved && casts.is_empty() {
                let list: Vec<_> = foes
                    .iter()
                    .map(|f| {
                        (
                            models.borrow().get(&f.id).copied(),
                            f.cell,
                            f.life,
                            threat(f) as i64,
                            grid.distance(me.cell, f.cell),
                        )
                    })
                    .collect();
                eprintln!("FOES (model, cell, life, threat, distance): {list:?}");
            }
            let cheapest = spells.iter().filter(|s| s.average > 0.0).map(|s| s.ap).min().unwrap_or(1);
            let mut casting = false;
            let mut cast_on = None;
            // a better place to stand: leaving a cell next to a foe risks its tackle (the walk cut, AP lost), so the worth
            // of a place there counts that risk
            let tackle = if engaged(me.cell) { 0.5 } else { 0.0 };
            // a wounded character that staying would kill and that cannot finish a foe from anywhere it reaches steps out of
            // the foes' reach once its casts are made (spec 50, T231)
            let survive = std::env::var_os("RETREAT_SURVIVE").is_some();
            let retreat = (me.mp > 0
                && !moved
                && (RETREAT_ON.load(std::sync::atomic::Ordering::Relaxed) || std::env::var_os("RETREAT").is_some()))
            .then(|| {
                let here_risk = exposure(me.cell);
                let cells = fs.reachable(grid);
                let can_finish = |from: i32| {
                    foes.iter().any(|f| {
                        spells.iter().any(|s| usable(s, from, me.ap, f, &casts).is_some_and(|t| t >= f.life as f64))
                    })
                };
                (me.life as f64 <= here_risk && !can_finish(me.cell) && !cells.iter().any(|&c| can_finish(c)))
                    .then(|| {
                        cells
                            .iter()
                            .copied()
                            .map(|c| (c, exposure(c)))
                            .filter(|(_, e)| *e < here_risk && (!survive || *e < me.life as f64))
                            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
                            .map(|(c, _)| c)
                    })
                    .flatten()
            })
            .flatten();
            let better = (me.mp > 0 && !moved && me.ap >= cheapest && retreat.is_none())
                .then(|| {
                    fs.reachable(grid)
                        .iter()
                        .map(|&c| (c, (1.0 - tackle) * plan(c, me.ap).0 + tackle * 0.6 * here.0))
                        .filter(|(_, v)| *v > here.0 * 1.05 + 1e-9)
                        .max_by(|a, b| a.1.total_cmp(&b.1).then(exposure(b.0).total_cmp(&exposure(a.0))))
                        .map(|(c, _)| c)
                })
                .flatten();
            let sent = if let Some(cell) = better {
                moved = true;
                game.send(&[fs.move_to(grid, cell).expect("a fight step")]).unwrap();
                true
            } else if let Some((spell, foe)) = here.1 {
                let at = CellId(foe.cell as u16);
                game.send(&[if spell == WEAPON_SPELL { C::UseWeapon(at) } else { C::CastSpell { spell, cell: at } }])
                    .unwrap();
                casting = true;
                cast_on = Some((spell, foe.cell));
                cast_seen.set(false);
                true
            } else if let Some(cell) = retreat {
                moved = true;
                if std::env::var_os("FIGHT_LOG").is_some() {
                    eprintln!("retreat from {} to {cell}: life {} exposure {}", me.cell, me.life, exposure(me.cell));
                }
                game.send(&[fs.move_to(grid, cell).expect("a fight step")]).unwrap();
                true
            } else if me.mp > 0 {
                // nothing reaches from anywhere: with AP left, get closer (by the walk) to the most dangerous foe near on foot
                let walk = |from: i32, to: i32| -> Option<usize> {
                    let mut occupied = others.clone();
                    occupied.remove(&to);
                    find_path(grid, from, to, &PathOptions { in_fight: true, occupied, max_steps: None })
                        .map(|p| p.len())
                };
                let reachable = fs.reachable(grid);
                let closer = || {
                    let cost = |f: &retro_game::fight::Fighter| -> f64 {
                        walk(me.cell, f.cell).map_or(1e9, |w| w as f64) - threat(f) / 20.0
                    };
                    let target = foes
                        .iter()
                        .filter(|f| hurts(f) || !any_hurt)
                        .min_by(|a, b| cost(a).total_cmp(&cost(b)).then(a.life.cmp(&b.life)))?;
                    let now = walk(me.cell, target.cell)?;
                    reachable
                        .iter()
                        .filter_map(|&c| walk(c, target.cell).map(|d| (c, d)))
                        .filter(|(_, d)| *d < now)
                        .min_by_key(|(c, d)| (*d, walk(me.cell, *c)))
                        .map(|(c, _)| c)
                };
                let step = if me.ap >= cheapest { closer() } else { None };
                match step {
                    Some(cell) => {
                        moved = true;
                        game.send(&[fs.move_to(grid, cell).expect("a fight step")]).unwrap();
                        true
                    }
                    None => false,
                }
            } else {
                false
            };
            if !sent {
                break;
            }
            if drain(game, fs, if casting { &cast_done } else { &move_done }).is_none() {
                return true;
            }
            if let (Some((spell, cell)), true) = (cast_on, casting) {
                if cast_seen.get() {
                    casts.push((spell, cell));
                    last_cast.insert(spell, turn_no);
                } else {
                    // refused: that spell on that cell is not tried again this turn
                    refused.push((spell, cell));
                }
            }
        }
        if std::env::var_os("FIGHT_LOG").is_some() {
            let me = fs.my_fighter().cloned();
            eprintln!(
                "TURN {turn_no}: ap {}->{} mp {}->{} cell {}->{} casts {casts:?} refused {refused:?} foe life taken {}",
                turn_start.0,
                me.as_ref().map_or(0, |m| m.ap),
                turn_start.1,
                me.as_ref().map_or(0, |m| m.mp),
                turn_start.2,
                me.as_ref().map_or(0, |m| m.cell),
                life_start - foe_total(fs)
            );
        }
        game.send(&[C::PassTurn]).unwrap();
    }
    ended
}

/// The newborn walks to the 973 group of map 10295 over sockets, starts the fight, places and readies, walks the fight
/// grid toward the monster each turn and casts spell 143 until victory; quest 172 marks the defeat objective (spec 31
/// section 3; lines of the 973 sheet, spell 143 and the class table as in spec 31 section 3 and spec 41 sections 4l, 4m).
#[test]
fn newborn_breed_8_wins_the_973_fight_of_quest_172_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-fight973-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0, NPC_843.0]);
    let (exit_cell, _) = real_exit(BIRTH.0, NPC_843.0);
    let exits =
        BTreeMap::from([((BIRTH.0, exit_cell), maps::Exit { map: NPC_843.0, cell: ARRIVAL_10295, side: None })]);
    let mut clock = None;
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        game.npcs =
            game_server::npcs::Npcs::parse(&format!("{}:{}:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n", NPC_843.0, NPC_843.1))
                .unwrap();
        game.dialogs =
            game_server::dialogs::Dialogs::parse(&format!("N843:{QUESTION}\nQ{QUESTION}::{ANSWER}\nR{ANSWER}:M172\n"))
                .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // grade 1 of the 973, spell 143 and the class table (spec 31 section 3; spec 41 sections 4l, 4m)
        let table = game_server::monsters::Table::parse(
            "973:1:1571:100:-1:-1:-1:1\n",
            &format!("{}:0:0:0:0::-1@973,1\n", NPC_843.0),
        )
        .unwrap()
        .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
        .unwrap()
        .with_rewards("973:1:50:50:70\n")
        .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table = game_server::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        // the first levels of the real experience table (spec 41 section 4n): level 2 needs 110 XP, level 3 650
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
        clock = Some(game.clock.clone());
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let go = |game: &mut Connection, from: i32, to: i32| {
        let cells = find_path(&grid, from, to, &PathOptions::default()).expect("a path");
        game.send(&[C::RequestMove(compress(&grid, from, &cells, false).expect("a path"))]).unwrap();
        let moved = game.wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == id.0)).unwrap();
        let S::Movement { action, .. } = moved else { unreachable!() };
        game.send(&[C::ActionFinished(action)]).unwrap();
    };
    go(&mut game, BIRTH.1, exit_cell);
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    game.seen.clear();
    game.send(&[C::RequestMapContent]).unwrap();
    game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
    game.send(&[C::DialogStart(-1)]).unwrap();
    game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    game.send(&[C::DialogAnswer { question: QUESTION, answer: ANSWER }]).unwrap();
    game.wait_for("DV", TIMEOUT, |m| matches!(m, S::DialogEnded)).unwrap();

    // walk to the group: the fight starts when the walk ends
    let groups = monster_groups(&game.seen);
    let (_, group_cell) = *groups.first().expect("the 973 group stands on the map");
    game.seen.clear();
    go(&mut game, ARRIVAL_10295, group_cell);
    let S::FightJoined(join) = game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap() else {
        unreachable!()
    };
    let mut fs = FightState::new(join, id.0);
    let after = game.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
    for m in &game.seen[after..] {
        fs.apply(m, 0);
    }
    if !game.seen.iter().any(|m| matches!(m, S::FightPlaces(_))) {
        let places = game.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
        fs.apply(&places, 0);
    }
    // place on the team cell farthest from the monster, then ready
    let foe = fs.fighters.values().find(|f| f.team != Some(fs.my_team)).map(|f| f.cell);
    if let Some(foe) = foe {
        let cell = fs.places[usize::from(fs.my_team)]
            .iter()
            .copied()
            .filter(|c| fs.place(*c).is_ok())
            .max_by_key(|c| grid.distance(*c, foe))
            .expect("a free placement cell");
        game.send(&[fs.place(cell).unwrap()]).unwrap();
    }
    game.send(&[C::Ready(true)]).unwrap();
    game.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();

    assert!(play_fight(&mut game, &mut fs, &grid), "the fight ends with a GE message");
    let me = fs.my_fighter().expect("me");
    assert!(me.life > 0, "the character is alive");
    assert!(fs.fighters.values().filter(|f| f.team != me.team).all(|f| f.dead || f.life <= 0), "the 973 is down");

    game.send(&[C::QuestSteps(172)]).unwrap();
    let status = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap();
    let S::QuestStatus(status) = status else { unreachable!() };
    assert_eq!(
        status.write(),
        "172;0;0|329|7130,1;713,0|||3548",
        "the defeat objective of 172 is marked (spec 31 section 3)"
    );

    // back to the map (the client sends GC1 after GE, spec 31 section 12), then talk to NPC 843 again: the talk
    // objective 713 ends quest 172 (spec 31 section 11): notice 056, 105 XP (notice 08), level 2 (AN) and the sheet (As)
    game.seen.clear();
    game.send(&[C::CreateGame(1)]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map, .. } if map.0 == NPC_843.0)).unwrap();
    game.send(&[C::RequestMapContent]).unwrap();
    game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
    game.seen.clear();
    game.send(&[C::DialogStart(-1)]).unwrap();
    game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    game.send(&[C::DialogAnswer { question: QUESTION, answer: ANSWER }]).unwrap();
    game.wait_for("DV", TIMEOUT, |m| matches!(m, S::DialogEnded)).unwrap();
    let has = |game: &Connection, wanted: S| game.seen.contains(&wanted);
    assert!(has(&game, S::Info { code: "056".into(), params: Some("172".into()) }), "quest done: {:?}", game.seen);
    assert!(has(&game, S::Info { code: "08".into(), params: Some("105".into()) }), "105 XP: {:?}", game.seen);
    assert!(has(&game, S::LevelUp(2)), "the level-up notice AN2: {:?}", game.seen);
    // the As sheet follows the level-up: 5 capital points and 1 spell point (spec 42 section 3, spec 51 LEVEL)
    let sheet = game.seen.iter().rev().find_map(|m| match m {
        S::Stats(stats) => Some(stats.clone()),
        _ => None,
    });
    let sheet = sheet.expect("the As sheet after the reward");
    assert_eq!((sheet.capital(), sheet.spell_points()), (Some(5), Some(1)), "the level-2 sheet: {sheet:?}");

    // the fight left the character hurt: 30 s later (the server clock advanced) sitting counts what the standing
    // interval earned, at one point per REGEN_STANDING_MS, up to the maximum (spec 41 section 15b)
    let (life, max) = sheet.life().expect("life on the sheet");
    assert!(life < max, "the 973 fight left the character hurt: {sheet:?}");
    clock.expect("the clock handle").advance(30_000);
    game.seen.clear();
    game.send(&[C::UseEmote(1)]).unwrap();
    let wanted = (30_000 / game_server::characters::REGEN_STANDING_MS) as i64;
    let gained = u32::try_from(wanted.min(max - life)).unwrap();
    game.wait_for("eUK", TIMEOUT, |m| matches!(m, S::EmoteUsed { .. })).unwrap();
    assert!(game.seen.contains(&S::LifeRegained(gained)), "life regained by the advance: {:?}", game.seen);
    assert!(
        game.seen.contains(&S::LifeRegenInterval(game_server::characters::REGEN_SITTING_MS as u32)),
        "the sitting interval follows: {:?}",
        game.seen
    );
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sits the character for the time the fights need to be forgotten: the server clock advances half an hour, which the
/// standing and the sitting rates of the regeneration turn into full life (a build with vitality has more to heal), then
/// the character stands again.
fn rest(game: &mut Connection, clock: &game_server::Clock) {
    clock.advance(1_800_000);
    for _ in 0..2 {
        game.send(&[C::UseEmote(1)]).unwrap();
        game.wait_for("eUK", TIMEOUT, |m| matches!(m, S::EmoteUsed { .. })).unwrap();
    }
}

/// The most life all the monsters of a group may have together for the player to take the fight (a bigger group is
/// walked around, as the player reads the monster levels: the character cannot beat a 1500 life monster).
const SAFE_GROUP_LIFE: i64 = 2000;

/// Fights the real groups of `map` (the character stands on `cell`, the map content is in `seen`) that hold one of the
/// `droppers` (and at most `max_members` monsters), the weakest first (the least life of all its monsters together, by the
/// sheets), until `count` of `item` came in the fight ends, at most `cap` fights; when no such group stands on the map
/// the clock waits for the respawn. The life is rested between fights. Returns the character's cell.
#[allow(clippy::too_many_arguments)]
fn farm_item(
    game: &mut Connection,
    grid: &retro_game::grid::Grid,
    id: CharacterId,
    map: u32,
    mut cell: i32,
    droppers: &[u32],
    (item, count): (u32, u32),
    (max_members, cap): (usize, u32),
) -> i32 {
    let clock = SESSION_CLOCK.with(|c| c.borrow().clone()).expect("the session clock");
    let (mut got, mut fights) = (0, 0);
    while got < count {
        assert!(fights < cap, "{got} of the item {item} after {fights} fights: the drop never came");
        let found = group_members(&game.seen)
            .into_iter()
            .filter(|(_, _, m)| m.len() <= max_members && m.iter().any(|(model, _)| droppers.contains(model)))
            .filter(|(_, _, m)| group_life(m) <= SAFE_GROUP_LIFE)
            .min_by_key(|(_, _, m)| group_life(m));
        let Some((_, group_cell, members)) = found else {
            assert!(
                fights > 0 || got > 0,
                "no small group with {droppers:?} on {map}: {:?}",
                group_members(&game.seen)
            );
            clock.advance(300_000);
            std::thread::sleep(Duration::from_millis(1300));
            cell = read_content(game, id).expect("my cell");
            fights += 1;
            continue;
        };
        let (next, _, outcome) = fight_group(game, grid, id, cell, group_cell, map, Duration::from_secs(120));
        assert!(
            outcome.ended && outcome.alive && outcome.foes_down,
            "the group {members:?} is beaten: ended {} alive {} foes down {}",
            outcome.ended,
            outcome.alive,
            outcome.foes_down
        );
        cell = next.expect("my cell");
        got += LAST_FIGHT_ITEMS.with(|s| s.borrow().iter().filter(|(m, _)| *m == item).map(|(_, q)| q).sum::<u32>());
        fights += 1;
        // a half hour of rest gives back about a thousand life, and a crowd of eight leaves the character with less than
        // that: sit until the life is whole again, so the next fight does not start wounded
        for _ in 0..3 {
            rest(game, &clock);
        }
        std::thread::sleep(Duration::from_millis(1300));
        cell = read_content(game, id).unwrap_or(cell);
    }
    cell
}

/// A test on the members (monster, grade) of a group.
type Wanted<'a> = &'a dyn Fn(&[(u32, u8)]) -> bool;

/// The smallest real group of `map` (the character stands on `cell`, the map content is in `seen`) that `wanted` accepts.
/// When none stands there, the character fights the smallest group that is, as a player does, rests, and looks again
/// when the groups have come back (the draw gives other monsters), at most `cap` fights. Returns the character's cell, the
/// cell of the group and its members.
fn group_where(
    game: &mut Connection,
    grid: &retro_game::grid::Grid,
    id: CharacterId,
    map: u32,
    mut cell: i32,
    wanted: Wanted,
    cap: u32,
) -> (i32, i32, Vec<(u32, u8)>) {
    let clock = SESSION_CLOCK.with(|c| c.borrow().clone()).expect("the session clock");
    for _ in 0..=cap {
        // the groups the character can walk to without stepping on another one
        let all = group_members(&game.seen);
        let groups: Vec<_> = all
            .iter()
            .filter(|(_, at, _)| {
                let others = all.iter().map(|g| g.1).filter(|c| c != at).collect();
                *at == cell
                    || find_path(grid, cell, *at, &PathOptions { occupied: others, ..PathOptions::default() }).is_some()
            })
            .cloned()
            .collect();
        if let Some((_, group_cell, members)) =
            groups.iter().filter(|(_, _, m)| wanted(m)).min_by_key(|(_, _, m)| m.len())
        {
            return (cell, *group_cell, members.clone());
        }
        let Some((_, group_cell, members)) = groups.iter().min_by_key(|(_, _, m)| m.len()) else {
            clock.advance(300_000);
            std::thread::sleep(Duration::from_millis(1300));
            cell = read_content(game, id).expect("my cell");
            continue;
        };
        let (next, _, outcome) = fight_group(game, grid, id, cell, *group_cell, map, Duration::from_secs(120));
        assert!(
            outcome.ended && outcome.alive && outcome.foes_down,
            "the group {members:?} is beaten: ended {} alive {} foes down {}",
            outcome.ended,
            outcome.alive,
            outcome.foes_down
        );
        cell = next.expect("my cell");
        rest(game, &clock);
        std::thread::sleep(Duration::from_millis(1300));
        cell = read_content(game, id).unwrap_or(cell);
    }
    panic!("no wanted group on {map} after {cap} fights: {:?}", group_members(&game.seen));
}

/// Walks from `from` to `to` on the map grid along the shortest path, as the client does, and finishes the move.
fn walk(game: &mut Connection, grid: &retro_game::grid::Grid, id: CharacterId, from: i32, to: i32) {
    walk_around(game, grid, id, from, to, Default::default());
}

/// `walk` that goes around the cells `avoid` (the other monster groups of a real map: stepping on one starts its fight).
fn walk_around(
    game: &mut Connection,
    grid: &retro_game::grid::Grid,
    id: CharacterId,
    from: i32,
    to: i32,
    avoid: std::collections::HashSet<i32>,
) {
    let options = PathOptions { occupied: avoid, ..PathOptions::default() };
    if from == to {
        // a fight can leave the character on the exit cell: it steps off to a free neighbour and walks back onto it
        let step = [14, 15, -14, -15]
            .into_iter()
            .map(|d| from + d)
            .find(|n| *n >= 0 && find_path(grid, from, *n, &options).is_some_and(|p| p.len() == 1))
            .unwrap_or_else(|| panic!("a free neighbour of the exit cell {from}"));
        walk_around(game, grid, id, from, step, options.occupied.clone());
        return walk_around(game, grid, id, step, to, options.occupied);
    }
    let cells = find_path(grid, from, to, &options).unwrap_or_else(|| panic!("a path from cell {from} to cell {to}"));
    let packed = compress(grid, from, &cells, false).expect("a path");
    game.send(&[C::RequestMove(packed.clone())]).unwrap();
    let moved = game
        .wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == id.0))
        .unwrap_or_else(|e| panic!("walk of {id:?} from {from} to {to} ({packed:?}) got no answer: {e:?}"));
    let S::Movement { action, .. } = moved else { unreachable!("{moved:?}") };
    game.send(&[C::ActionFinished(action)]).unwrap();
}

/// Reads the content of the map the character just arrived on; `seen` keeps it. Returns the character's cell.
fn read_content(game: &mut Connection, id: CharacterId) -> Option<i32> {
    game.seen.clear();
    game.send(&[C::RequestMapContent]).unwrap();
    game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
    actor_cell(&game.seen, id.0)
}

/// Walks to the group on `group_cell`, joins the fight that starts, places, readies and plays it to the end (spell 143
/// by walking the fight grid); then asks for the map again, as the client does after GE (spec 31 section 12).
/// Returns the character's cell on the map; `seen` keeps the map content.
fn win_fight(
    game: &mut Connection,
    grid: &retro_game::grid::Grid,
    id: CharacterId,
    from: i32,
    group_cell: i32,
    map: u32,
) -> Option<i32> {
    win_fight_loot(game, grid, id, from, group_cell, map).0
}

/// Like `win_fight`, and also returns the quantity of item 384 or 884 (the drop of the test) listed in the character's entry of the fight end.
fn win_fight_loot(
    game: &mut Connection,
    grid: &retro_game::grid::Grid,
    id: CharacterId,
    from: i32,
    group_cell: i32,
    map: u32,
) -> (Option<i32>, u32) {
    let (cell, wool, outcome) = fight_group(game, grid, id, from, group_cell, map, Duration::from_secs(20));
    assert!(outcome.ended, "the fight ends with a GE message");
    assert!(outcome.alive, "the character is alive");
    assert!(outcome.foes_down, "the foe is down");
    (cell, wool)
}

/// How a fight against a group ended for the character.
struct FightOutcome {
    ended: bool,
    alive: bool,
    foes_down: bool,
}

/// Walks to the group on `group_cell`, plays the fight as `win_fight` does and reports how it ended; the map is read again
/// (and the cell and the wool returned) only when the character won; a fight not over after `limit` is `ended: false`.
fn fight_group(
    game: &mut Connection,
    grid: &retro_game::grid::Grid,
    id: CharacterId,
    from: i32,
    group_cell: i32,
    map: u32,
    limit: Duration,
) -> (Option<i32>, u32, FightOutcome) {
    let mut group_cell = group_cell;
    let mut others: std::collections::HashSet<i32> =
        group_members(&game.seen).into_iter().map(|g| g.1).filter(|c| *c != group_cell).collect();
    // another group shuts the way to the wanted one: the group that stands first on the plain path is fought instead
    if from != group_cell
        && find_path(grid, from, group_cell, &PathOptions { occupied: others.clone(), ..PathOptions::default() })
            .is_none()
    {
        let plain = find_path(grid, from, group_cell, &PathOptions::default()).unwrap_or_else(|| {
            panic!("a path from {from} to the group on {group_cell} (others {others:?}) on map {map}")
        });
        if let Some(&blocker) = plain.iter().find(|c| others.contains(c)) {
            group_cell = blocker;
            others = group_members(&game.seen).into_iter().map(|g| g.1).filter(|c| *c != group_cell).collect();
        }
    }
    game.seen.clear();
    let mut already = None;
    if from == group_cell {
        // the cell the character stands on after a fight can be the one of the next group: a one-step move request
        // starts the fight with no movement of its own
        let near = [from + 1, from - 1, from + 14, from + 15, from - 14, from - 15]
            .into_iter()
            .find_map(|c| find_path(grid, from, c, &PathOptions::default()).filter(|p| p.len() == 1))
            .expect("a walkable neighbour");
        game.send(&[C::RequestMove(compress(grid, from, &near, false).expect("a path"))]).unwrap();
        let moved = game.wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == id.0)).unwrap();
        let S::Movement { action, .. } = moved else { unreachable!("{moved:?}") };
        game.send(&[C::ActionFinished(action)]).unwrap();
        // a group of reach 0 only meets the character who steps onto its cell: step back onto it, unless the step
        // off already started a fight (a group that reaches the neighbour cell)
        game.send(&[C::RequestMove(compress(grid, near[0], &[from], false).expect("a path"))]).unwrap();
        let answer = game
            .wait_for("GA or GJK", TIMEOUT, |m| {
                matches!(m, S::FightJoined(_)) || matches!(m, S::Movement { actor, .. } if *actor == id.0)
            })
            .unwrap();
        match answer {
            S::Movement { action, .. } => game.send(&[C::ActionFinished(action)]).unwrap(),
            joined => already = Some(joined),
        }
    } else {
        walk_around(game, grid, id, from, group_cell, others);
    }
    let joined = match already {
        Some(m) => m,
        None => game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap(),
    };
    let S::FightJoined(join) = joined else { unreachable!() };
    let mut fs = FightState::new(join, id.0);
    let after = game.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
    for m in &game.seen[after..] {
        fs.apply(m, 0);
    }
    if !game.seen.iter().any(|m| matches!(m, S::FightPlaces(_))) {
        let places = game.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
        fs.apply(&places, 0);
    }
    FIGHT_OBSERVER.with(|o| {
        if let Some(f) = o.borrow_mut().as_mut() {
            f(Stage::Placement, &fs, grid)
        }
    });
    LIFE_TRACK.with(|t| {
        *t.borrow_mut() = fs.my_fighter().map_or_else(FightDetail::default, |me| FightDetail {
            start: me.life,
            max: me.max_life,
            end: me.life,
            ..FightDetail::default()
        });
    });
    let foe = fs.fighters.values().find(|f| f.team != Some(fs.my_team)).map(|f| f.cell);
    if let Some(foe) = foe {
        let cell = fs.places[usize::from(fs.my_team)]
            .iter()
            .copied()
            .filter(|c| fs.place(*c).is_ok())
            .max_by_key(|c| grid.distance(*c, foe))
            .expect("a free placement cell");
        game.send(&[fs.place(cell).unwrap()]).unwrap();
    }
    game.send(&[C::Ready(true)]).unwrap();
    game.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();
    let ended = play_fight_for(game, &mut fs, grid, limit);
    let me = fs.my_fighter().expect("me");
    let alive = me.life > 0;
    let foes_down = fs.fighters.values().filter(|f| f.team != me.team).all(|f| f.dead || f.life <= 0);
    if ended && alive && !foes_down {
        let up: Vec<_> = fs
            .fighters
            .values()
            .filter(|f| f.team != me.team && !f.dead && f.life > 0)
            .map(|f| (f.id, f.life, f.team))
            .collect();
        eprintln!("DEBUG foes_down false: me team {:?}, foes up {up:?}", me.team);
    }
    let outcome = FightOutcome { ended, alive, foes_down };
    LIFE_TRACK.with(|t| {
        let mut t = t.borrow_mut();
        t.won = outcome.ended && outcome.alive && outcome.foes_down;
        let raw = LAST_FIGHT_END.with(|slot| slot.borrow().clone());
        if let Some(end) = raw.and_then(|raw| read_fight_end(&raw).ok()) {
            if let Some(e) = end.entries.iter().find(|x| x.id == id.0) {
                (t.xp, t.kamas, t.items) = (e.xp_won, e.kamas_won, read_items(&e.items));
            }
        }
    });
    if !(outcome.ended && outcome.alive && outcome.foes_down) {
        return (None, 0, outcome);
    }
    let end = LAST_FIGHT_END.with(|slot| slot.borrow_mut().take()).and_then(|raw| read_fight_end(&raw).ok());
    LAST_FIGHT_XP.with(|slot| {
        slot.set(end.as_ref().and_then(|e| e.entries.iter().find(|x| x.id == id.0)).map(|x| x.xp as u64));
    });
    let won: Vec<(u32, u32)> =
        end.iter().flat_map(|end| end.entries.iter()).flat_map(|e| read_items(&e.items)).collect();
    let wool = won.iter().filter(|(model, _)| matches!(*model, 384 | 884)).map(|(_, quantity)| quantity).sum();
    LAST_FIGHT_ITEMS.with(|slot| *slot.borrow_mut() = won);
    game.seen.clear();
    game.send(&[C::CreateGame(1)]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == map)).unwrap();
    // the notices of the fight end (quest reward notices 056, 08, 021) are read in the fight loop or before the map
    // data; keep them for the caller, since `read_content` clears `seen`
    let mut notices = FIGHT_NOTICES.with(|slot| std::mem::take(&mut *slot.borrow_mut()));
    notices.extend(game.seen.iter().filter(|m| matches!(m, S::Info { .. })).cloned());
    let cell = read_content(game, id);
    game.seen.extend(notices);
    (cell, wool, outcome)
}

/// How one character of a group fight ended.
struct MateOutcome {
    outcome: FightOutcome,
    /// Its cell on the next map when it won (the fight end takes the winners there).
    cell: Option<i32>,
    /// Its experience after the fight, from its entry of the fight end.
    xp: Option<u64>,
    /// The last sheet the server sent it during the fight and the win (a level-up sends one).
    sheet: Option<retro_protocol::map::Stats>,
    /// The items (model, quantity) its entry of the fight end gave it.
    items: Vec<(u32, u32)>,
    /// The turns this character played, and the life the foes still had when the fight ended (T236).
    turns: u32,
    foe_left: i64,
}

/// What a character reads of the fight it joined before it places itself: the messages after the join, the placement cells
/// (`GP`) and the cell of every fighter (`GIC`, the last of the messages the join brings), applied to `fs` in that order.
fn settle_join(game: &mut Connection, fs: &mut FightState, after: usize) {
    for m in &game.seen[after..] {
        fs.apply(m, 0);
    }
    if !game.seen[after..].iter().any(|m| matches!(m, S::FightPlaces(_))) {
        let places = game.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
        fs.apply(&places, 0);
    }
    if !game.seen[after..].iter().any(|m| matches!(m, S::FightCells(_))) {
        let cells = game.wait_for("GIC", TIMEOUT, |m| matches!(m, S::FightCells(_))).unwrap();
        fs.apply(&cells, 0);
    }
}

/// The start cell a character of a group takes in the placement phase (spec 50, T231): of the cells of its team that the
/// server shows free and that nobody of the group took yet, the one farthest from the nearest foe of `foes` (the cells of
/// the monsters); `PLACE_MODE=near` takes the nearest instead. None when no cell is left.
fn member_start_cell(fs: &FightState, grid: &retro_game::grid::Grid, foes: &[i32], taken: &[i32]) -> Option<i32> {
    let near = std::env::var("PLACE_MODE").is_ok_and(|m| m == "near");
    let reach = |c: &i32| foes.iter().map(|f| grid.distance(*c, *f)).min().unwrap_or(0);
    let free =
        fs.places[usize::from(fs.my_team)].iter().copied().filter(|c| !taken.contains(c) && fs.place(*c).is_ok());
    if near {
        free.min_by_key(|c| (reach(c), *c))
    } else if std::env::var("PLACE_MODE").is_ok_and(|m| m == "edge") {
        // the nearest cell outside what the foes reach in their first turn (their MP and a step)
        let cells: Vec<i32> = free.collect();
        let outside = cells.iter().copied().filter(|c| reach(c) >= 5).min_by_key(|c| (reach(c), *c));
        outside.or_else(|| cells.iter().copied().max_by_key(|c| (reach(c), -*c)))
    } else {
        free.max_by_key(|c| (reach(c), -*c))
    }
}

/// The fixed group of a dungeon room fought by a group of characters: the leader (the first connection) walks onto the
/// group and gets the placement, each mate joins its fight (`JoinFight`) before the start, all are ready, and every
/// character plays its own turns on its own thread, as every player of a group plays on its own machine. The winners are
/// taken to the map `map` and read it again. Returns what happened to each character, the leader first.
fn fight_group_together(
    group: &mut [(Connection, CharacterId)],
    grid: &retro_game::grid::Grid,
    from: i32,
    group_cell: i32,
    map: u32,
    limit: Duration,
) -> Vec<MateOutcome> {
    assert_ne!(from, group_cell, "the leader walks to the group");
    let all = group_members(&group[0].0.seen);
    // another group shuts the way to the wanted one: the group in the way is fought instead
    let group_cell = group_in_way(grid, from, group_cell, &all).map_or(group_cell, |g| g.1);
    let others: std::collections::HashSet<i32> = all.iter().map(|g| g.1).filter(|c| *c != group_cell).collect();
    for (game, _) in group.iter_mut() {
        game.seen.clear();
    }
    let (leader, mates) = group.split_first_mut().expect("a leader");
    walk_around(&mut leader.0, grid, leader.1, from, group_cell, others);
    let S::FightJoined(join) = leader.0.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap() else {
        unreachable!()
    };
    let mut states = vec![FightState::new(join, leader.1 .0)];
    let after = leader.0.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
    settle_join(&mut leader.0, &mut states[0], after);
    // the characters place themselves, each on its own cell (spec 50, T231): the leader first, the mates after they join
    let leader_id = leader.1 .0;
    let group_ids: Vec<i64> = std::iter::once(leader_id).chain(mates.iter().map(|m| m.1 .0)).collect();
    let place = std::env::var("PLACE_MODE").is_ok_and(|m| m != "server");
    let foes_of = |fs: &FightState| -> Vec<i32> {
        fs.fighters
            .values()
            .filter(|f| !group_ids.contains(&f.id) && f.team != Some(fs.my_team))
            .map(|f| f.cell)
            .collect()
    };
    let mut taken: Vec<i32> = Vec::new();
    if place {
        if let Some(cell) = member_start_cell(&states[0], grid, &foes_of(&states[0]), &taken) {
            leader.0.send(&[states[0].place(cell).unwrap()]).unwrap();
            taken.push(cell);
        }
    }
    // the mates join the fight of the leader while it is still being placed
    for (game, id) in mates.iter_mut() {
        game.seen.clear();
        game.send(&[C::JoinFight(leader_id)]).unwrap();
        let S::FightJoined(join) = game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap() else {
            unreachable!()
        };
        let mut fs = FightState::new(join, id.0);
        let after = game.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
        settle_join(game, &mut fs, after);
        if place {
            if let Some(cell) = member_start_cell(&fs, grid, &foes_of(&fs), &taken) {
                game.send(&[fs.place(cell).unwrap()]).unwrap();
                taken.push(cell);
            }
        }
        states.push(fs);
    }
    if std::env::var_os("FIGHT_LOG").is_some() {
        eprintln!("start cells: {taken:?}");
    }
    for (game, _) in group.iter_mut() {
        game.send(&[C::Ready(true)]).unwrap();
    }
    for (game, _) in group.iter_mut() {
        game.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();
    }
    let spells = PACK_SPELLS.with(|slot| slot.borrow().clone());
    let traits = TRAITS.get();
    let buff = BUFF_SPELL.get();
    let life_buff = LIFE_BUFF.get();
    let focus = std::sync::Arc::new(std::sync::Mutex::new(None::<i64>));
    type Played = (bool, Option<u64>, Option<retro_protocol::map::Stats>, Vec<(u32, u32)>, u32);
    let played: Vec<Played> = std::thread::scope(|scope| {
        let handles: Vec<_> = group
            .iter_mut()
            .zip(states.iter_mut())
            .map(|((game, id), fs)| {
                let spells = spells.clone();
                let focus = focus.clone();
                let me = id.0;
                scope.spawn(move || {
                    PACK_SPELLS.with(|slot| *slot.borrow_mut() = spells);
                    TRAITS.set(traits);
                    BUFF_SPELL.set(buff);
                    LIFE_BUFF.set(life_buff);
                    FOCUS.with(|slot| *slot.borrow_mut() = Some(focus));
                    LAST_SHEET.with(|slot| *slot.borrow_mut() = None);
                    TURNS_PLAYED.with(|t| t.set(0));
                    let ended = play_fight_for(game, fs, grid, limit);
                    let end =
                        LAST_FIGHT_END.with(|slot| slot.borrow_mut().take()).and_then(|raw| read_fight_end(&raw).ok());
                    let xp = end.as_ref().and_then(|e| e.entries.iter().find(|x| x.id == me)).map(|x| x.xp as u64);
                    let items = end
                        .as_ref()
                        .and_then(|e| e.entries.iter().find(|x| x.id == me))
                        .map(|x| read_items(&x.items))
                        .unwrap_or_default();
                    (ended, xp, LAST_SHEET.with(|slot| slot.borrow_mut().take()), items, TURNS_PLAYED.with(|t| t.get()))
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("the fight player")).collect()
    });
    let mut out = Vec::new();
    // a mate who fell in a fight the team wins is carried to the end like in the reference: it stays a winner with one
    // point of life, no energy lost; only a team with nobody standing has lost
    let someone_stands =
        group.iter().zip(states.iter()).any(|((_, id), fs)| fs.fighters.get(&id.0).is_some_and(|m| m.life > 0));
    for (((game, id), fs), (ended, xp, mut sheet, items, turns)) in group.iter_mut().zip(states.iter()).zip(played) {
        let me = fs.fighters.get(&id.0).expect("me");
        let outcome = FightOutcome {
            ended,
            alive: me.life > 0,
            foes_down: fs.fighters.values().filter(|f| f.team != me.team).all(|f| f.dead || f.life <= 0),
        };
        let cell = if outcome.ended && (outcome.alive || someone_stands) && outcome.foes_down {
            game.seen.clear();
            game.send(&[C::CreateGame(1)]).unwrap();
            game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == map)).unwrap();
            sheet =
                game.seen.iter().rev().find_map(|m| if let S::Stats(s) = m { Some(s.clone()) } else { None }).or(sheet);
            read_content(game, *id)
        } else {
            None
        };
        let foe_left =
            fs.fighters.values().filter(|f| f.team != me.team && !f.dead).map(|f| f.life.max(0)).sum::<i64>();
        out.push(MateOutcome { outcome, cell, xp, sheet, items, turns, foe_left });
    }
    out
}

/// Follows a map change: waits for GDM of `map`, then reads the content; returns the character's cell.
fn arrive(game: &mut Connection, id: CharacterId, map: u32) -> Option<i32> {
    let changed = game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    assert!(matches!(changed, S::MapData { map: m, .. } if m.0 == map), "the exit leads to map {map}: {changed:?}");
    read_content(game, id)
}

/// Opens the dialog with the NPC (id -1 in this synthetic map content), answers `answer` and waits for its end.
fn talk(game: &mut Connection, question: u32, answer: u32) {
    game.send(&[C::DialogStart(-1)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: q, .. } if q == question), "{asked:?}");
    game.send(&[C::DialogAnswer { question, answer }]).unwrap();
    game.wait_for("DV", TIMEOUT, |m| matches!(m, S::DialogEnded)).unwrap();
}

/// Opens the dialog with the NPC `actor` of the map, checks the question it shows and leaves by the close button (the
/// speech has no answers, or its answer is not taken: spec 31 sections 14, 16). The server sends nothing to a leave.
fn listen(game: &mut Connection, actor: i64, question: u32) {
    game.send(&[C::DialogStart(actor)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: q, .. } if q == question), "{asked:?}");
    game.send(&[C::DialogEnd]).unwrap();
}

/// Opens the dialog with the NPC and takes each `(question, answer)` in turn; the dialog ends after the last answer.
fn talk_chain(game: &mut Connection, steps: &[(u32, u32)]) {
    talk_chain_to(game, -1, steps);
}

/// `talk_chain` with the NPC `actor` of the map.
fn talk_chain_to(game: &mut Connection, actor: i64, steps: &[(u32, u32)]) {
    game.send(&[C::DialogStart(actor)]).unwrap();
    for &(question, answer) in steps {
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        assert!(matches!(asked, S::DialogQuestion { question: q, .. } if q == question), "{asked:?}");
        game.send(&[C::DialogAnswer { question, answer }]).unwrap();
    }
    game.wait_for("DV", TIMEOUT, |m| matches!(m, S::DialogEnded)).unwrap();
}

/// Upper bound of fights against the 971 groups of map 10286 while waiting for three wools (quest 173). The drop is
/// 60 % or better per kill and the seed of each roll comes from the cell of the group, so the exact count moves
/// whenever the exits change; the test fights until the wools are in the bag and only caps the loop.
const WOOL_FIGHTS_CAP: u32 = 40;

/// Quest 173 played to the end over real sockets, after 172 (spec 31 sections 3, 13): NPC 846 on map 10290 starts it
/// (questions 3567 -> 3568 -> 3569 with the answers 3150, 3152, 3154, spec 31 section 3), the character fights groups
/// with the 971 on map 10286 until the three wools (item 384) are in the bag (the real drop line of the 971,
/// `971:384:-1::0:60,65,70,75,80`, grade 1 = 60 %, spec 31 section 13), delivers them to 846 (120 XP and 150 kamas;
/// notices 022, 08, 045), takes the advance answer to the discover step and walks the real chain 10290 -> 10286 ->
/// 10282 -> 10281 -> 10306 -> 10307 (spec 31 section 13; no direct exit from 10290; notice 056 for 173, then the last
/// 25 XP). The grids are synthetic; the numbers, the rules and the exit and arrival cells (`saidas.txt`) are the real ones. The advance answer 9102 has no real
/// id (the reference moves the finished step without a dialog answer): it only stands for the `A173` action.
#[test]
fn newborn_breed_8_plays_quest_173_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest173-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let (m846, m971, m307) = (10290u32, 10286u32, 10307u32);
    let (m282, m281, m306) = (10282u32, 10281u32, 10306u32);
    let date = seed_pack(&pack, &[BIRTH.0, NPC_843.0, m846, m971, m282, m281, m306, m307]);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits = BTreeMap::from([
        exit(BIRTH.0, NPC_843.0),
        exit(NPC_843.0, m846),
        exit(m846, m971),
        exit(m971, m282),
        exit(m282, m281),
        exit(m281, m306),
        exit(m306, m307),
        exit(m971, m846),
    ]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        game.npcs = game_server::npcs::Npcs::parse(&format!(
            "{}:{}:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n{m846}:169:2:846:7101:100:1:-1:-1:-1:,,,,:-1\n",
            NPC_843.0, NPC_843.1
        ))
        .unwrap();
        game.dialogs = game_server::dialogs::Dialogs::parse(&format!(
            "N843:{QUESTION}\nQ{QUESTION}::{ANSWER}\nR{ANSWER}:M172\nN846:3567\nQ3567::3150\nR3150:P3568\nQ3568::3152\nR3152:P3569\nQ3569::3154;9102\nR3154:M173\nR9102:A173\n"
        ))
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        game.items = game_server::items::ItemTable::parse("384:10:1:1:0::\n").unwrap();
        // grade 1 of the 973 and the 971, spell 143, 247 and the class table (spec 31 sections 3, 63; spec 41
        // sections 4l, 4m); the 971 drops the wool 384 (spec 31 section 13), groups of it stand on 10286
        let table = game_server::monsters::Table::parse(
            "973:1:1571:100:-1:-1:-1:1\n971:1:1566:100:-1:-1:-1:3\n",
            &format!(
                "{}:0:0:0:0::-1@973,1\n{m971}:0:0:0:0::-1@971,1;-1@971,1;-1@971,1;-1@971,1;-1@971,1;-1@971,1\n",
                NPC_843.0
            ),
        )
        .unwrap()
        .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n971:1:3:20:5:3:10:0,0,0,0,0,1,1:247@1\n")
        .unwrap()
        .with_rewards("973:1:50:50:70\n971:1:50:50:70\n")
        .unwrap()
        .with_drops("971:384:-1::0:60,65,70,75,80\n")
        .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table = game_server::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n247:1:3:1:1:1:97,1,4\n",
        )
        .unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");

    // quest 172 first, as in the previous test: dialog, the 973 fight, the talk objective
    walk(&mut game, &grid, id, BIRTH.1, real_exit(BIRTH.0, NPC_843.0).0);
    arrive(&mut game, id, NPC_843.0);
    talk(&mut game, QUESTION, ANSWER);
    let (_, group) = *monster_groups(&game.seen).first().expect("the 973 group");
    let cell = win_fight(&mut game, &grid, id, ARRIVAL_10295, group, NPC_843.0).expect("my cell");
    game.seen.clear();
    talk(&mut game, QUESTION, ANSWER);
    assert!(game.seen.contains(&S::Info { code: "056".into(), params: Some("172".into()) }), "172 done");

    // map 10290: NPC 846 starts quest 173 with the accept answer
    walk(&mut game, &grid, id, cell, real_exit(NPC_843.0, m846).0);
    arrive(&mut game, id, m846);
    game.seen.clear();
    talk_chain(&mut game, &[(3567, 3150), (3568, 3152), (3569, 3154)]);
    assert!(
        game.seen.contains(&S::Info { code: "054".into(), params: Some("173".into()) }),
        "the quest 173 start notice: {:?}",
        game.seen
    );
    game.send(&[C::QuestSteps(173)]).unwrap();
    let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
        unreachable!()
    };
    assert_eq!(status.write(), "173;0;0|332|1731,0||346|3567", "173 is on its first step (spec 31 section 3)");

    // map 10286: fights against groups with the 971 until the bag holds three wools; each 971 drops a wool with the
    // real 60 % chance of grade 1, so the number of fights comes from the fixed seed of the drop draw
    walk(&mut game, &grid, id, real_exit(NPC_843.0, m846).1, real_exit(m846, m971).0);
    let mut cell = arrive(&mut game, id, m971).expect("my cell");
    let (mut wool, mut fights) = (0, 0);
    while wool < 3 {
        assert!(fights < WOOL_FIGHTS_CAP, "{wool} wools after {fights} fights: the drop never came");
        let groups = monster_groups(&game.seen);
        let (_, group) = *groups.first().expect("a 971 group stands on the map");
        let (next, won) = win_fight_loot(&mut game, &grid, id, cell, group, m971);
        cell = next.expect("my cell");
        wool += won;
        fights += 1;
    }
    assert_eq!(wool, 3, "each 971 drops at most one wool, so the loop stops on exactly three");
    assert!(fights >= 3, "three wools need at least three fights, got {fights}");

    // back on 10290: the next talk takes the wools and pays the first reward (spec 31 section 3)
    walk(&mut game, &grid, id, cell, real_exit(m971, m846).0);
    arrive(&mut game, id, m846);
    game.seen.clear();
    talk_chain(&mut game, &[(3567, 3150), (3568, 3152), (3569, 9102)]);
    let has = |game: &Connection, wanted: S| game.seen.contains(&wanted);
    assert!(has(&game, S::Info { code: "022".into(), params: Some("3~384".into()) }), "{:?}", game.seen);
    assert!(has(&game, S::Info { code: "08".into(), params: Some("120".into()) }), "120 XP: {:?}", game.seen);
    assert!(has(&game, S::Info { code: "045".into(), params: Some("150".into()) }), "150 kamas: {:?}", game.seen);
    game.send(&[C::QuestSteps(173)]).unwrap();
    let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
        unreachable!()
    };
    assert_eq!(status.write(), "173;0;0|346|1732,0|332|", "the discover step is next (spec 31 section 3)");

    // discovering map 10307 on foot through the real chain ends the quest and pays the last 25 XP
    game.seen.clear();
    let mut at = (m846, real_exit(m971, m846).1);
    for next in [m971, m282, m281, m306] {
        walk(&mut game, &grid, id, at.1, real_exit(at.0, next).0);
        arrive(&mut game, id, next);
        at = (next, real_exit(at.0, next).1);
    }
    walk(&mut game, &grid, id, at.1, real_exit(m306, m307).0);
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map, .. } if map.0 == m307)).unwrap();
    let done = game.wait_for("Im056", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "056")).unwrap();
    assert_eq!(done, S::Info { code: "056".into(), params: Some("173".into()) }, "173 done: {:?}", game.seen);
    let xp = game.wait_for("Im08", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "08")).unwrap();
    assert_eq!(xp, S::Info { code: "08".into(), params: Some("25".into()) }, "the last 25 XP");
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(list.iter().any(|q| q.id == 173 && q.finished), "173 is finished: {list:?}");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 174 played to the end over real sockets (spec 31 sections 3, 14, 15): NPC 847 on map 10307 starts it
/// (question 3573 with the real answer 3156 of the data pack; the `M174` start action stands for the pack's complex
/// action `X`, as `M173` does above), then the character, alone, beats one group each of the 980 (map 10303), the 971
/// (10277), the 974 (10288) and the 976 (10338), walking the real exit chain between those maps
/// 10307 -> 10304 -> 10303 -> 10280 -> 10278 -> 10277 -> 10286 -> 10287 -> 10288 -> 10290 -> 10291 -> 10293 -> 10302 ->
/// 10338 (`saidas.txt`, spec 31 section 15). The fourth win finishes the quest: 370 XP and the item 8536 (spec 31
/// section 3). Quest 174 has no prerequisite (`requires: None`), so 172 and 173 are not replayed: the character walks
/// the real chain 10294 -> 10295 -> 10288 -> 10290 -> 10286 -> 10282 -> 10281 -> 10306 -> 10307 to the NPC. Stand-ins:
/// the grids are synthetic (the exit and arrival cells are the real ones), each fight map holds one group with just the
/// quest monster (the real group tables list many candidates without a cell, spec 31 section 3), and no drop table is
/// loaded. Monster rows, sheets, spells and the four XP rewards of grade 1 are the real ones.
#[test]
fn newborn_breed_8_plays_quest_174_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest174-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let all_maps = [
        BIRTH.0, 10295, 10288, 10290, 10286, 10282, 10281, 10306, 10307, 10304, 10303, 10280, 10278, 10277, 10287,
        10291, 10293, 10302, 10338,
    ];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits = BTreeMap::from([
        exit(BIRTH.0, 10295),
        exit(10295, 10288),
        exit(10288, 10290),
        exit(10290, 10286),
        exit(10290, 10291),
        exit(10286, 10282),
        exit(10286, 10287),
        exit(10282, 10281),
        exit(10281, 10306),
        exit(10306, 10307),
        exit(10307, 10304),
        exit(10304, 10303),
        exit(10303, 10280),
        exit(10280, 10278),
        exit(10278, 10277),
        exit(10277, 10286),
        exit(10287, 10288),
        exit(10291, 10293),
        exit(10293, 10302),
        exit(10302, 10338),
    ]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        game.npcs = game_server::npcs::Npcs::parse("10307:294:1:847:111:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        game.dialogs = game_server::dialogs::Dialogs::parse("N847:3573\nQ3573::3156\nR3156:M174\n").unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        game.items = game_server::items::ItemTable::parse("8536:10:1:1:1:3:e1#1#0#0#0d0+1\n").unwrap();
        // grade 1 rows, sheets, spells and rewards of the four monsters (spec 31 section 3, spec 41 sections 4l, 4m)
        let table = game_server::monsters::Table::parse(
            "976:1:1567:100:-1:-1:-1:5\n974:1:1572:100:-1:-1:-1:1\n971:1:1566:100:-1:-1:-1:3\n980:1:1561:100:-1:-1:-1:4\n",
            "10303:0:0:0:0::-1@980,1\n10277:0:0:0:0::-1@971,1\n10288:0:0:0:0::-1@974,1\n10338:0:0:0:0::-1@976,1\n",
        )
        .unwrap()
        .with_sheets(
            "976:1:5:25:4:2:20:5,-9,-9,10,1,0,0:212@1,213@1\n974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1\n971:1:3:20:5:3:10:0,0,0,0,0,1,1:247@1\n980:1:4:10:4:3:10:5,-10,5,-10,5,0,0:220@1,219@1\n",
        )
        .unwrap()
        .with_rewards("976:1:200:50:70\n974:1:80:50:70\n971:1:100:50:70\n980:1:150:50:70\n")
        .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table = game_server::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n212:1:3:1:5:1:101,1,-1|96,1,2\n213:1:3:1:1:1:97,2,4\n325:1:3:1:1:1:97,1,5\n247:1:3:1:1:1:97,1,4\n220:1:4:1:1:1:100,2,5|101,1,-1|127,1,-1\n219:1:4:1:3:1:97,3,-1\n",
        )
        .unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    // walks to the exit cell and follows the map change; returns the character's cell on the next map
    let hop = |game: &mut Connection, cell: i32, exit_cell: i32, to: u32| {
        walk(game, &grid, id, cell, exit_cell);
        arrive(game, id, to).expect("my cell")
    };
    let steps = |game: &mut Connection| {
        game.send(&[C::QuestSteps(174)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };

    // the real chain to the NPC, then the accept dialog (3573 -> 3156)
    let mut cell = BIRTH.1;
    let mut at = BIRTH.0;
    for to in [10295, 10288, 10290, 10286, 10282, 10281, 10306, 10307] {
        cell = hop(&mut game, cell, real_exit(at, to).0, to);
        at = to;
    }
    game.seen.clear();
    talk(&mut game, 3573, 3156);
    assert!(game.seen.contains(&S::Info { code: "054".into(), params: Some("174".into()) }), "{:?}", game.seen);
    assert_eq!(
        steps(&mut game),
        "174;0;0|333|1741,0;1742,0;1743,0;1744,0|||3573",
        "174 starts open (spec 31 section 3)"
    );

    // one fight each, in the order of the route; each win marks its objective (1744 = 980, 1743 = 971, 1742 = 974,
    // 1741 = 976) and the others stay open until the fourth
    type Leg<'a> = (&'a [(i32, u32)], u32, &'a str);
    let legs: [Leg; 4] = [
        (&[step(10307, 10304), step(10304, 10303)], 10303, "1741,0;1742,0;1743,0;1744,1"),
        (&[step(10303, 10280), step(10280, 10278), step(10278, 10277)], 10277, "1741,0;1742,0;1743,1;1744,1"),
        (&[step(10277, 10286), step(10286, 10287), step(10287, 10288)], 10288, "1741,0;1742,1;1743,1;1744,1"),
        (
            &[step(10288, 10290), step(10290, 10291), step(10291, 10293), step(10293, 10302), step(10302, 10338)],
            10338,
            "1741,1;1742,1;1743,1;1744,1",
        ),
    ];
    for (path, fight_map, objectives) in legs {
        for &(exit_cell, to) in path {
            cell = hop(&mut game, cell, exit_cell, to);
        }
        let (_, group) = *monster_groups(&game.seen).first().expect("the quest monster group");
        cell = win_fight(&mut game, &grid, id, cell, group, fight_map).expect("my cell");
        assert_eq!(steps(&mut game), format!("174;0;0|333|{objectives}|||3573"), "after the fight on {fight_map}");
    }
    // the weight is sent when the game is entered (spec 41 §15b), not on the map reload: the reward item 8536 is told by
    // its gain notice (spec 31 section 3)
    assert!(
        game.seen.iter().any(|m| matches!(m, S::Info { code, params: Some(p) } if code == "021" && p == "1~8536")),
        "the reward item is carried: {:?}",
        game.seen
    );
    // the quest end notices (spec 31 section 3): 056 for the quest and 08 for the 370 XP
    let has = |wanted: S| game.seen.contains(&wanted);
    assert!(has(S::Info { code: "056".into(), params: Some("174".into()) }), "174 done: {:?}", game.seen);
    assert!(has(S::Info { code: "08".into(), params: Some("370".into()) }), "370 XP: {:?}", game.seen);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(list.iter().any(|q| q.id == 174 && q.finished), "174 is finished: {list:?}");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quests 179 and 180 played over real sockets, after the birth chain (spec 31 sections 3, 14, 16): NPC 855 on map 10307
/// (cell 251) starts 179 (question 3636, answer 3208); the character talks to 860 (10317), 861 (10281) and 862 (10341)
/// along the 22 real map changes of the section 14 route, each one a speech with no answers (3674, 3690, 3691, notice
/// 055), and back at 855 the quest ends (056, 230 XP). 855 then starts 180 (3637, 3240); the speeches of 858 (10286,
/// 3683), 859 (10317, 3682) and 848 (10302, 3683) and the last one at 855 end it (056, 150 XP, item 8535, notice 021).
/// The grids are synthetic, but the exit and arrival cells of every hop are the real ones of `saidas.txt`, and the map
/// numbers and the route follow the real exits. The NPCs run their real script rules (roteiros-npc.txt): the speeches
/// of 860, 861, 862, 858, 859 and 848 that mark a talk objective are the pack questions 3674, 3690, 3691, 3683, 3682
/// and 3683, and the last talk at 855 shows 3635 (179) and 3638 (180); starting 180 shows 3681 after the answer 3240.
#[test]
fn newborn_breed_8_plays_quests_179_and_180_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest179-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let all_maps = [
        BIRTH.0, 10295, 10288, 10290, 10286, 10282, 10281, 10306, 10307, 10308, 10309, 10314, 10317, 10311, 10312,
        10332, 10333, 10341, 10291, 10293, 10302,
    ];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits = BTreeMap::from([
        exit(BIRTH.0, 10295),
        exit(10295, 10288),
        exit(10288, 10290),
        exit(10290, 10286),
        exit(10290, 10291),
        exit(10286, 10282),
        exit(10286, 10290),
        exit(10282, 10281),
        exit(10282, 10286),
        exit(10281, 10306),
        exit(10281, 10282),
        exit(10306, 10307),
        exit(10306, 10281),
        exit(10306, 10311),
        exit(10307, 10308),
        exit(10307, 10306),
        exit(10308, 10309),
        exit(10308, 10307),
        exit(10309, 10314),
        exit(10309, 10308),
        exit(10314, 10317),
        exit(10314, 10309),
        exit(10317, 10314),
        exit(10311, 10312),
        exit(10311, 10306),
        exit(10312, 10332),
        exit(10312, 10311),
        exit(10332, 10333),
        exit(10332, 10312),
        exit(10333, 10341),
        exit(10333, 10332),
        exit(10341, 10333),
        exit(10291, 10293),
        exit(10293, 10302),
        exit(10302, 10312),
    ]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC cells (spec 31 section 3); 860 comes before 859 on 10317, so they are the actors -1 and -2
        game.npcs = game_server::npcs::Npcs::parse(
            "10307:251:1:855:111:100:1:-1:-1:-1:,,,,:-1\n10317:183:1:860:111:100:1:-1:-1:-1:,,,,:-1\n\
             10317:208:1:859:111:100:1:-1:-1:-1:,,,,:-1\n10281:401:1:861:111:100:1:-1:-1:-1:,,,,:-1\n\
             10341:52:1:862:111:100:1:-1:-1:-1:,,,,:-1\n10286:269:1:858:111:100:1:-1:-1:-1:,,,,:-1\n\
             10302:220:1:848:111:100:1:-1:-1:-1:,,,,:-1\n",
        )
        .unwrap();
        // the real script rules of NPCs 855, 858, 859, 860, 861, 862 and 848 for quests 179 and 180 (roteiros-npc.txt)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "855|avail:179|0|ask:3636:3208,3209\n\
             855|avail:179|3209|ask:3640\n\
             855|avail:179|3208|quest:179;end\n\
             855|avail:180|0|ask:3637:3240,3239\n\
             855|avail:180|3239|ask:3680\n\
             855|avail:180|3240|quest:180;ask:3681\n\
             855|open:179+todo:179:1794+has:179:1791+has:179:1792+has:179:1793|-|obj:179:1794;ask:3635\n\
             855|open:179|-|ask:3688\n\
             855|open:180+todo:180:1804+has:180:1801+has:180:1802+has:180:1803|-|obj:180:1804;ask:3638\n\
             855|open:180|-|ask:3688\n\
             855|-|-|ask:3639\n\
             858|open:180+todo:180:1801|-|obj:180:1801;ask:3683\n\
             858|-|-|ask:3658\n\
             859|open:180+todo:180:1802|-|obj:180:1802;ask:3682\n\
             859|-|0|ask:3665\n\
             860|open:179+todo:179:1791|-|obj:179:1791;ask:3674\n\
             860|open:179|0|ask:3675\n\
             860|-|0|ask:3675\n\
             861|open:179+todo:179:1792|-|obj:179:1792;ask:3690\n\
             861|open:179|0|ask:3692\n\
             861|-|0|ask:3692\n\
             862|open:179+todo:179:1793|-|obj:179:1793;ask:3691\n\
             862|open:179|0|ask:3693\n\
             862|-|0|ask:3693\n\
             848|open:180+todo:180:1803|0|obj:180:1803;ask:3683\n\
             848|open:180|0|ask:3588\n\
             848|-|0|ask:3588\n\
             848|open:180+todo:180:1803|-|obj:180:1803;ask:3683\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        game.items = game_server::items::ItemTable::parse("8535:11:1:1:1:5:f4#1#0#0#0d0+1\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let hop = |game: &mut Connection, cell: i32, exit_cell: i32, to: u32| {
        walk(game, &grid, id, cell, exit_cell);
        arrive(game, id, to).expect("my cell")
    };
    let steps = |game: &mut Connection, quest: u32| {
        game.send(&[C::QuestSteps(quest)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    // follows the map changes `path` from `cell`, then listens to the speech of `actor`; the quest notice must follow
    let visit = |game: &mut Connection, mut cell: i32, path: &[(i32, u32)], actor: i64, question: u32, quest: u32| {
        for &(exit_cell, to) in path {
            cell = hop(game, cell, exit_cell, to);
        }
        game.seen.clear();
        listen(game, actor, question);
        steps(game, quest);
        assert!(game.seen.contains(&notice("055", &quest.to_string())), "objective notice: {:?}", game.seen);
        cell
    };

    // the birth chain to 855, then the accept dialog (3636 -> 3208)
    let mut cell = BIRTH.1;
    let mut at = BIRTH.0;
    for to in [10295, 10288, 10290, 10286, 10282, 10281, 10306, 10307] {
        cell = hop(&mut game, cell, real_exit(at, to).0, to);
        at = to;
    }
    game.seen.clear();
    talk(&mut game, 3636, 3208);
    assert!(game.seen.contains(&notice("054", "179")), "{:?}", game.seen);
    assert_eq!(steps(&mut game, 179), "179;0;0|345|1791,0;1792,0;1793,0;1794,0|||3636", "179 starts open");

    // 860 on 10317, 861 on 10281, 862 on 10341: the 22 real map changes of the route (spec 31 section 14)
    let to_860 = [step(10307, 10308), step(10308, 10309), step(10309, 10314), step(10314, 10317)];
    cell = visit(&mut game, cell, &to_860, -1, 3674, 179);
    assert_eq!(steps(&mut game, 179), "179;0;0|345|1791,1;1792,0;1793,0;1794,0|||3636");
    let to_861 = [
        step(10317, 10314),
        step(10314, 10309),
        step(10309, 10308),
        step(10308, 10307),
        step(10307, 10306),
        step(10306, 10281),
    ];
    cell = visit(&mut game, cell, &to_861, -1, 3690, 179);
    assert_eq!(steps(&mut game, 179), "179;0;0|345|1791,1;1792,1;1793,0;1794,0|||3636");
    let to_862 = [
        step(10281, 10306),
        step(10306, 10311),
        step(10311, 10312),
        step(10312, 10332),
        step(10332, 10333),
        step(10333, 10341),
    ];
    cell = visit(&mut game, cell, &to_862, -1, 3691, 179);
    assert_eq!(steps(&mut game, 179), "179;0;0|345|1791,1;1792,1;1793,1;1794,0|||3636");

    // back at 855 the last talk objective ends 179: notice 056 and 230 XP (notice 08), level 2
    for (exit_cell, to) in [
        step(10341, 10333),
        step(10333, 10332),
        step(10332, 10312),
        step(10312, 10311),
        step(10311, 10306),
        step(10306, 10307),
    ] {
        cell = hop(&mut game, cell, exit_cell, to);
    }
    game.seen.clear();
    listen(&mut game, -1, 3635);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(game.seen.contains(&notice("056", "179")), "{:?}", game.seen);
    assert!(game.seen.contains(&notice("08", "230")), "{:?}", game.seen);
    assert!(list.iter().any(|q| q.id == 179 && q.finished), "179 is finished: {list:?}");

    // 179 is finished by play: 855 now shows 3637 and starts 180 (3240)
    game.seen.clear();
    game.send(&[C::DialogStart(-1)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 3637, .. }), "{asked:?}");
    game.send(&[C::DialogAnswer { question: 3637, answer: 3240 }]).unwrap();
    // the rule `quest:180;ask:3681` shows the question 3681 after the start
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 3681, .. }), "{asked:?}");
    game.send(&[C::DialogEnd]).unwrap();
    assert!(game.seen.contains(&notice("054", "180")), "{:?}", game.seen);
    assert_eq!(steps(&mut game, 180), "180;0;0|347|1801,0;1802,0;1803,0;1804,0|||3637", "180 starts open");

    // 858 on 10286, 848 on 10302, 859 on 10317 (actor -2: 860 stands before it), then 855 again
    let to_858 = [step(10307, 10306), step(10306, 10281), step(10281, 10282), step(10282, 10286)];
    cell = visit(&mut game, cell, &to_858, -1, 3683, 180);
    assert_eq!(steps(&mut game, 180), "180;0;0|347|1801,1;1802,0;1803,0;1804,0|||3637");
    let to_848 = [step(10286, 10290), step(10290, 10291), step(10291, 10293), step(10293, 10302)];
    cell = visit(&mut game, cell, &to_848, -1, 3683, 180);
    assert_eq!(steps(&mut game, 180), "180;0;0|347|1801,1;1802,0;1803,1;1804,0|||3637");
    let to_859 = [step(10302, 10312), step(10312, 10311), step(10311, 10306), step(10306, 10307)];
    for (exit_cell, to) in
        to_859.into_iter().chain([step(10307, 10308), step(10308, 10309), step(10309, 10314), step(10314, 10317)])
    {
        cell = hop(&mut game, cell, exit_cell, to);
    }
    game.seen.clear();
    listen(&mut game, -2, 3682);
    assert_eq!(steps(&mut game, 180), "180;0;0|347|1801,1;1802,1;1803,1;1804,0|||3637");
    assert!(game.seen.contains(&notice("055", "180")), "{:?}", game.seen);

    // back at 855: notice 056, 150 XP (08) and the reward item 8535 (notice 021, one pod in the bag)
    for (exit_cell, to) in [step(10317, 10314), step(10314, 10309), step(10309, 10308), step(10308, 10307)] {
        cell = hop(&mut game, cell, exit_cell, to);
    }
    game.seen.clear();
    listen(&mut game, -1, 3638);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(game.seen.contains(&notice("056", "180")), "{:?}", game.seen);
    assert!(game.seen.contains(&notice("08", "150")), "{:?}", game.seen);
    assert!(game.seen.contains(&notice("021", "1~8535")), "{:?}", game.seen);
    assert!(list.iter().any(|q| q.id == 180 && q.finished), "180 is finished: {list:?}");
    let _ = cell;
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 181 over real sockets (spec 31 sections 3, 17): NPC 856 on 10295 (cell 214) runs the real seven-question chain
/// (3646 -> 3213, 3647 -> 3216, 3648 -> 3217, 3649 -> 3218, 3650 -> 3219, 3651 -> 3221, 3652 -> 3222) and the last
/// answer starts the quest; 857 on 10297 (cell 220) runs 3655 -> 3223, 3656 -> 3224, 3657 -> 3226 and hands the recipe
/// (item 8528); 858 on 10286 (cell 269) takes it, ends the quest and pays 50 XP and 75 kamas. The NPCs run their real
/// script rules (roteiros-npc.txt: `quest:181` after 3222, `give:8528:1` after 3226, and 858 shows 3659 after the
/// delivery). The grids are synthetic; the numbers and the exit and arrival cells are the real ones.
#[test]
fn newborn_breed_8_plays_quest_181_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest181-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0, 10295, 10297, 10290, 10286]);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits = BTreeMap::from([exit(BIRTH.0, 10295), exit(10295, 10297), exit(10297, 10290), exit(10290, 10286)]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC cells (spec 31 section 3); one NPC per map, so each is the actor -1
        game.npcs = game_server::npcs::Npcs::parse(
            "10295:214:1:856:30:100:0:ff0000:2d0000:130000:,2bd,,,:4\n\
             10297:220:1:857:30:100:0:6363b3:ffe926:d1cdad:,1b4c,,,:-1\n\
             10286:269:1:858:31:100:1:ffaa0d:3e2734:ffef99:,9e3,9e4,,1ba4:-1\n",
        )
        .unwrap();
        // the real script rules of NPCs 856, 857 and 858 for quest 181 (roteiros-npc.txt)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "856|avail:181|0|ask:3646:3213,3215,3214\n\
             856|avail:181|3213|ask:3647:3216\n\
             856|avail:181|3214|ask:3647:3216\n\
             856|avail:181|3215|ask:3647:3216\n\
             856|avail:181|3216|ask:3648:3217\n\
             856|avail:181|3217|ask:3649:3218\n\
             856|avail:181|3218|ask:3650:3219,3220\n\
             856|avail:181|3219|ask:3651:3221\n\
             856|avail:181|3221|ask:3652:3222\n\
             856|avail:181|3222|quest:181;compass:1:3;end\n\
             856|avail:181|3220|end\n\
             856|open:181|-|ask:3644\n\
             856|done:181|-|ask:3673\n\
             857|avail:181|-|ask:3654\n\
             857|open:181+step:181:342+!item:8528|0|give:8528:1;compass:1:1;ask:3653\n\
             857|open:181+step:181:342|0|compass:1:1;ask:3653\n\
             857|open:181|0|ask:3655:3223\n\
             857|open:181|3223|ask:3656:3224,3225\n\
             857|open:181|3224|obj:181:745;ask:3657:3226\n\
             857|open:181|3225|end\n\
             857|open:181+!item:8528|3226|obj:181:745;give:8528:1;end\n\
             857|open:181|3226|obj:181:745;end\n\
             857|-|0|ask:3654\n\
             858|open:181+step:181:342+!has:181:744|0|take:8528:1;obj:181:744;ask:3659;else;ask:3659\n\
             858|open:181+step:181:342|0|ask:3658\n\
             858|open:180+todo:180:1801|-|obj:180:1801;ask:3683\n\
             858|-|-|ask:3658\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        game.items = game_server::items::ItemTable::parse("8528:25:1:1:1::\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let steps = |game: &mut Connection, quest: u32| {
        game.send(&[C::QuestSteps(quest)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };

    // 856 on 10295: the seven questions, the last answer starts 181 with both objectives open
    let mut cell = BIRTH.1;
    let (exit_cell, to) = step(BIRTH.0, 10295);
    walk(&mut game, &grid, id, cell, exit_cell);
    cell = arrive(&mut game, id, to).expect("my cell");
    game.seen.clear();
    talk_chain(
        &mut game,
        &[(3646, 3213), (3647, 3216), (3648, 3217), (3649, 3218), (3650, 3219), (3651, 3221), (3652, 3222)],
    );
    assert!(game.seen.contains(&notice("054", "181")), "{:?}", game.seen);
    assert_eq!(steps(&mut game, 181), "181;0;0|343|745,0||342|3646", "181 starts open");

    // 857 on 10297: the three questions mark the talk objective and hand over the recipe (item 8528)
    walk(&mut game, &grid, id, cell, real_exit(10295, 10297).0);
    cell = arrive(&mut game, id, 10297).expect("my cell");
    game.seen.clear();
    talk_chain(&mut game, &[(3655, 3223), (3656, 3224), (3657, 3226)]);
    assert!(game.seen.contains(&notice("055", "181")), "{:?}", game.seen);
    assert!(game.seen.contains(&notice("08", "50")), "the first step pays its 50 XP: {:?}", game.seen);
    assert_eq!(steps(&mut game, 181), "181;0;0|342|744,0|343||3659");

    // 858 on 10286 (10297 -> 10290 -> 10286): the recipe leaves the bag (022), the quest ends (056) with the 75 kamas (045); the 50 XP
    // (08) came at 857
    for (exit_cell, to) in [step(10297, 10290), step(10290, 10286)] {
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }
    game.seen.clear();
    listen(&mut game, -1, 3659);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(game.seen.contains(&notice("022", "1~8528")), "{:?}", game.seen);
    assert!(game.seen.contains(&notice("056", "181")), "{:?}", game.seen);
    assert!(!game.seen.contains(&notice("08", "50")), "the 50 XP was paid at 857: {:?}", game.seen);
    assert!(game.seen.contains(&notice("045", "75")), "{:?}", game.seen);
    assert!(list.iter().any(|q| q.id == 181 && q.finished), "181 is finished: {list:?}");
    assert_eq!(steps(&mut game, 181), "181;0;0|342|744,1|343||3659");
    let _ = cell;
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 182 played to the end over real sockets, after 181 (spec 31 sections 3, 19): 181 is played as in its own test,
/// then the character walks back to 857 (10286 -> 10290 -> 10297) and the dialog 3660 -> 3227, 3661 -> 3229, 3662 ->
/// 3230, 3663 -> 3231 starts 182 (it needs the finished 181: the script rule `done:181` swaps the question). The route to 859 is
/// the real one, 10297 -> 10344 -> 10343 -> 10338 -> 10332 -> 10319 -> 10317, and 859 (cell 208) takes the item 8529
/// (022), ends the quest (056) and pays 150 XP (08) and shows 3666. The NPCs run their real script rules
/// (roteiros-npc.txt): the answer 3231 starts 182, hands over the item 8529 and ends the dialog.
#[test]
fn newborn_breed_8_plays_quest_182_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest182-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0, 10295, 10297, 10290, 10286, 10344, 10343, 10338, 10332, 10319, 10317]);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits = BTreeMap::from([
        exit(BIRTH.0, 10295),
        exit(10295, 10297),
        exit(10297, 10290),
        exit(10290, 10286),
        exit(10286, 10290),
        exit(10290, 10297),
        exit(10297, 10344),
        exit(10344, 10343),
        exit(10343, 10338),
        exit(10338, 10332),
        exit(10332, 10319),
        exit(10319, 10317),
    ]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC cells (spec 31 section 3, npcs.txt); one NPC per map, so each is the actor -1
        game.npcs = game_server::npcs::Npcs::parse(
            "10295:214:1:856:30:100:0:ff0000:2d0000:130000:,2bd,,,:4\n\
             10297:220:1:857:30:100:0:6363b3:ffe926:d1cdad:,1b4c,,,:-1\n\
             10286:269:1:858:31:100:1:ffaa0d:3e2734:ffef99:,9e3,9e4,,1ba4:-1\n\
             10317:208:1:859:9079:100:1:6464e6:-1:ffffff:,9aa,1b04,,:-1\n",
        )
        .unwrap();
        // the real dialog rows of 856-859 with their conditions (dialogos.txt lines 522-525, 1452-1472, 2327-2346); the
        // NPCs have script rules, so the table is not used and the conditions never decide the question shown
        game.dialogs = game_server::dialogs::Dialogs::parse(
            "N856:3646\nN857:3655\nN858:3658\nN859:3665\nQ3644:::3673:QEt==745\nQ3646::3214;3215;3213:3644:QE!=181\n\
             Q3647::3216\nQ3648::3217\nQ3649::3218\nQ3650::3220;3219\nQ3651::3221\nQ3652::3222\n\
             Q3653:::3660:QEt==744\nQ3654::\nQ3655::3223:3653:QEt==745\nQ3656::3224;3225\nQ3657::3226\nQ3658::\n\
             Q3660::3228;3227:3654:QE!=182\nQ3661::3229\nQ3662::3230\nQ3663::3231\nQ3664::\nQ3665::\nQ3673::\n\
             R3222:M181\nR3227:P3661\nR3229:P3662\nR3230:P3663\nR3231:M182+P3664\n",
        )
        .unwrap();
        // the real script rules of NPCs 856, 857, 858 and 859 for quests 181 and 182 (roteiros-npc.txt)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "856|avail:181|0|ask:3646:3213,3215,3214\n\
             856|avail:181|3213|ask:3647:3216\n\
             856|avail:181|3214|ask:3647:3216\n\
             856|avail:181|3215|ask:3647:3216\n\
             856|avail:181|3216|ask:3648:3217\n\
             856|avail:181|3217|ask:3649:3218\n\
             856|avail:181|3218|ask:3650:3219,3220\n\
             856|avail:181|3219|ask:3651:3221\n\
             856|avail:181|3221|ask:3652:3222\n\
             856|avail:181|3222|quest:181;compass:1:3;end\n\
             856|avail:181|3220|end\n\
             856|open:181|-|ask:3644\n\
             856|done:181|-|ask:3673\n\
             857|done:182|0|ask:3654\n\
             857|avail:181|-|ask:3654\n\
             857|open:181+step:181:342+!item:8528|0|give:8528:1;compass:1:1;ask:3653\n\
             857|open:181+step:181:342|0|compass:1:1;ask:3653\n\
             857|open:181|0|ask:3655:3223\n\
             857|open:181|3223|ask:3656:3224,3225\n\
             857|open:181|3224|obj:181:745;ask:3657:3226\n\
             857|open:181|3225|end\n\
             857|open:181+!item:8528|3226|obj:181:745;give:8528:1;end\n\
             857|open:181|3226|obj:181:745;end\n\
             857|done:182|-|ask:3654\n\
             857|done:181|0|ask:3660:3228,3227\n\
             857|done:181|3228|end\n\
             857|done:181|3227|ask:3661:3229\n\
             857|done:181|3229|ask:3662:3230\n\
             857|done:181|3230|ask:3663:3231\n\
             857|done:181+!item:8529+!done:182+!open:182|3231|give:8529:1;quest:182;end\n\
             857|done:181+!item:8529|3231|give:8529:1;end\n\
             857|done:181+!done:182+!open:182|3231|quest:182;end\n\
             857|done:181|3231|end\n\
             857|-|0|ask:3654\n\
             858|open:181+step:181:342+!has:181:744|0|take:8528:1;obj:181:744;ask:3659;else;ask:3659\n\
             858|open:181+step:181:342|0|ask:3658\n\
             858|open:180+todo:180:1801|-|obj:180:1801;ask:3683\n\
             858|-|-|ask:3658\n\
             859|open:182|-|take:8529:1;obj:182:746;ask:3666:3233,3232;else;end\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // the real item rows (itens.txt: 8528 and 8529)
        game.items = game_server::items::ItemTable::parse("8528:25:1:1:1::\n8529:24:1:0:1::\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let steps = |game: &mut Connection, quest: u32| {
        game.send(&[C::QuestSteps(quest)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };

    // quest 181 as in its own test: 856, 857, then 858 on 10286
    let mut cell = BIRTH.1;
    let (exit_cell, to) = step(BIRTH.0, 10295);
    walk(&mut game, &grid, id, cell, exit_cell);
    cell = arrive(&mut game, id, to).expect("my cell");
    talk_chain(
        &mut game,
        &[(3646, 3213), (3647, 3216), (3648, 3217), (3649, 3218), (3650, 3219), (3651, 3221), (3652, 3222)],
    );
    walk(&mut game, &grid, id, cell, real_exit(10295, 10297).0);
    cell = arrive(&mut game, id, 10297).expect("my cell");
    game.seen.clear();
    talk_chain(&mut game, &[(3655, 3223), (3656, 3224), (3657, 3226)]);
    assert!(game.seen.contains(&notice("08", "50")), "the first step pays its 50 XP: {:?}", game.seen);
    for (exit_cell, to) in [step(10297, 10290), step(10290, 10286)] {
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }
    game.seen.clear();
    listen(&mut game, -1, 3659);
    game.send(&[C::QuestList]).unwrap();
    game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap();
    assert!(game.seen.contains(&notice("056", "181")), "{:?}", game.seen);
    assert!(!game.seen.contains(&notice("08", "50")), "the 50 XP was paid at 857: {:?}", game.seen);

    // back to 857 on 10297 (10286 -> 10290 -> 10297): 181 is finished, so 3655 gives way to 3660 and the four answers
    // start 182 (054)
    for (exit_cell, to) in [step(10286, 10290), step(10290, 10297)] {
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }
    game.seen.clear();
    game.send(&[C::DialogStart(-1)]).unwrap();
    for (question, answer) in [(3660, 3227), (3661, 3229), (3662, 3230), (3663, 3231)] {
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        assert!(matches!(asked, S::DialogQuestion { question: q, .. } if q == question), "{asked:?}");
        game.send(&[C::DialogAnswer { question, answer }]).unwrap();
    }
    // the rule `done:181+!item:8529+!done:182+!open:182|3231|give:8529:1;quest:182;end` starts 182 (054), hands over
    // the item 8529 (021) and ends the dialog
    game.wait_for("DV", TIMEOUT, |m| matches!(m, S::DialogEnded)).unwrap();
    assert!(game.seen.contains(&notice("054", "182")), "{:?}", game.seen);
    assert_eq!(steps(&mut game, 182), "182;0;0|344|746,0|||3666", "182 starts open");
    assert!(game.seen.contains(&notice("021", "1~8529")), "{:?}", game.seen);
    for to in [10344, 10343, 10338, 10332, 10319, 10317] {
        let from_map = match to {
            10344 => 10297,
            10343 => 10344,
            10338 => 10343,
            10332 => 10338,
            10319 => 10332,
            _ => 10319,
        };
        let (exit_cell, to) = step(from_map, to);
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }

    // 859 on 10317: the item leaves the bag (022), the quest ends (056) with 150 XP (08)
    game.seen.clear();
    listen(&mut game, -1, 3666);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(game.seen.contains(&notice("022", "1~8529")), "{:?}", game.seen);
    assert!(game.seen.contains(&notice("056", "182")), "{:?}", game.seen);
    assert!(game.seen.contains(&notice("08", "150")), "{:?}", game.seen);
    assert!(list.iter().any(|q| q.id == 182 && q.finished), "182 is finished: {list:?}");
    assert_eq!(steps(&mut game, 182), "182;0;0|344|746,1|||3666");
    let _ = cell;
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 183 over real sockets (spec 31 sections 3, 18): the newborn walks the real western route 10294 -> 10327 -> 10273
/// -> 10337 (exits of saidas.txt lines 20632, 20721, 20582) to NPC 868 (cell 225). The NPC runs its script rules, which ask
/// 3706 with the single answer 3248 whatever the conditions of the pack's rows say (the pack alone would show a new
/// character 3707): the answer starts the quest (054) with the talk objective 1831 open and shows 3707. Talking to 868 again (the objective is "talk to 868") ends the quest (056) and pays 20 XP (08). The pack
/// rows are the questions 3706 to 3709 and the answers 3248 to 3253; the closing dialog 3707 -> 3249, 3708 ->
/// 3251, 3709 -> 3253 is played on the second talk. The grids are synthetic; the numbers, cells and exits are real.
#[test]
fn newborn_breed_8_plays_quest_183_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest183-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0, 10327, 10273, 10337]);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits = BTreeMap::from([exit(BIRTH.0, 10327), exit(10327, 10273), exit(10273, 10337)]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 741)
        game.npcs =
            game_server::npcs::Npcs::parse("10337:225:1:868:101:100:1:f8e1ac:e88b1c:b16d41:,2bf,,,:-1\n").unwrap();
        // the real dialog rows of 868 (dialogos.txt lines 534, 1483-1486, 1488, 2348-2353): on their own, the pack's
        // conditions (3706 needs `QE!=183`, else 3713; 3713 needs `QT==183`, else 3707) would show a new character 3707
        // without ever starting the quest; the NPC has script rules, so the table is not used
        game.dialogs = game_server::dialogs::Dialogs::parse(
            "N868:3706\nQ3706::3248:3713:QE!=183\nQ3707::3250;3249\nQ3708::3252;3251\nQ3709::3253\nQ3713:::3707:QT==183\n\
             R3248:M183+P3707\nR3249:P3708\nR3250:X\nR3251:P3709\nR3252:X\nR3253:X\n",
        )
        .unwrap();
        // the real script rules of NPC 868 (roteiros-npc.txt)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "868|avail:183|0|ask:3706:3248\n868|avail:183|3248|quest:183;ask:3707:3250,3249\n\
             868|open:183|0|ask:3707:3250,3249\n868|open:183|3249|ask:3708:3252,3251\n\
             868|open:183|3250|xp:5;obj:183:1831;end\n868|open:183|3251|ask:3709:3253\n\
             868|open:183|3252|xp:10;obj:183:1831;end\n868|open:183|3253|xp:20;obj:183:1831;end\n\
             868|done:183|-|ask:3713\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let steps = |game: &mut Connection, quest: u32| {
        game.send(&[C::QuestSteps(quest)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };

    // the western route to 10337
    let mut cell = BIRTH.1;
    for (from_map, to) in [(BIRTH.0, 10327), (10327, 10273), (10273, 10337)] {
        let (exit_cell, to) = step(from_map, to);
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }

    // 868: the answer 3248 starts the quest (`quest:183`) with the talk objective open and shows 3707
    game.seen.clear();
    game.send(&[C::DialogStart(-1)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 3706, .. }), "{asked:?}");
    game.send(&[C::DialogAnswer { question: 3706, answer: 3248 }]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 3707, .. }), "{asked:?}");
    game.send(&[C::DialogEnd]).unwrap();
    assert!(game.seen.contains(&notice("054", "183")), "{:?}", game.seen);
    assert_eq!(steps(&mut game, 183), "183;0;0|348|1831,0|||3706", "183 starts open");

    // talking to 868 again ends the quest (056) and pays 20 XP (08); the closing dialog 3707 -> 3709 is played
    game.seen.clear();
    talk_chain(&mut game, &[(3707, 3249), (3708, 3251), (3709, 3253)]);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(game.seen.contains(&notice("056", "183")), "{:?}", game.seen);
    assert!(game.seen.contains(&notice("08", "20")), "{:?}", game.seen);
    assert!(list.iter().any(|q| q.id == 183 && q.finished), "183 is finished: {list:?}");
    assert_eq!(steps(&mut game, 183), "183;0;0|348|1831,1|||3706");
    let _ = cell;
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 184 over real sockets (spec 31 sections 3, 19): the newborn walks the real eastern route 10295 -> 10297 ->
/// 10290 -> 10286 -> 10282 (exits of saidas.txt) to NPC 869 (cell 433, npcs.txt). The pack has the question 3710 with
/// the answers 3262 and 3260; the script rules of 869 (roteiros-npc.txt) chain 3710 -> 3262, 3724 -> 3269, 3723 -> 3263,
/// 3725 -> 3266, the last one `quest:184` (054). The bag is filled
/// before the character exists with the two bring items (6 of 289 and 6 of 421, harvested in the real game; the
/// console that gives items needs an administration group a newborn does not have); talking to 869 again takes them
/// (022), ends the quest (055, 056) and pays 250 XP (08), 2 of 6897 and 1 of 8537 (021). The item rows are the real
/// ones (itens.txt lines 166, 288, 6223, 7709); the grids are synthetic.
#[test]
fn newborn_breed_8_plays_quest_184_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest184-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0, 10295, 10297, 10290, 10286, 10282]);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits = BTreeMap::from([
        exit(BIRTH.0, 10295),
        exit(10295, 10297),
        exit(10297, 10290),
        exit(10290, 10286),
        exit(10286, 10282),
    ]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 698)
        game.npcs = game_server::npcs::Npcs::parse("10282:433:1:869:1212:100:1:9e9d3:-1:ffffff:,,,,:4\n").unwrap();
        // the real script rules of NPC 869 (roteiros-npc.txt lines 151-160)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "869|avail:184|0|ask:3710:3260,3262\n869|avail:184|3265|ask:3710:3260,3262\n\
             869|avail:184|3262|ask:3724:3269,3265\n869|avail:184|3269|ask:3723:3264,3263\n\
             869|avail:184|3260|ask:3723:3264,3263\n869|avail:184|3264|end\n869|avail:184|3263|ask:3725:3266\n\
             869|avail:184|3266|quest:184;end\n869|open:184|-|bring:184;ask:3722;else;ask:3712\n\
             869|done:184|-|ask:3711\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // the real item rows (itens.txt: 289, 421, 6897 and 8537)
        game.items = game_server::items::ItemTable::parse(
            "289:34:1:2:0::\n421:35:1:1:0::\n6897:53:1:1:10::\n8537:9:1:1:1:2,4:73#1#0#0#0d0+1\n",
        )
        .unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
        let mut bag = game.inventories.lock().unwrap();
        bag.give(NAME, 289, 6, "");
        bag.give(NAME, 421, 6, "");
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let steps = |game: &mut Connection, quest: u32| {
        game.send(&[C::QuestSteps(quest)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };

    // the eastern route to 10282
    let mut cell = BIRTH.1;
    for (from_map, to) in [(BIRTH.0, 10295), (10295, 10297), (10297, 10290), (10290, 10286), (10286, 10282)] {
        let (exit_cell, to) = step(from_map, to);
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }

    // 869: the four questions end with the answer 3266 (`M184`), which starts the quest (054)
    game.seen.clear();
    talk_chain(&mut game, &[(3710, 3262), (3724, 3269), (3723, 3263), (3725, 3266)]);
    assert!(game.seen.contains(&notice("054", "184")), "{:?}", game.seen);
    assert_eq!(steps(&mut game, 184), "184;0;0|349|1841,0;1842,0|||3710", "184 starts open");

    // talking to 869 again with both items in the bag takes them (022), ends the quest (055, 056) and pays 250 XP (08)
    // and the reward items (021)
    game.seen.clear();
    listen(&mut game, -1, 3722);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    for (code, params) in [
        ("022", "6~289"),
        ("022", "6~421"),
        ("055", "184"),
        ("056", "184"),
        ("08", "250"),
        ("021", "2~6897"),
        ("021", "1~8537"),
    ] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert!(list.iter().any(|q| q.id == 184 && q.finished), "184 is finished: {list:?}");
    assert_eq!(steps(&mut game, 184), "184;0;0|349|1841,1;1842,1|||3710");
    let _ = cell;
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 185 played to the end over real sockets (spec 31 sections 3, 19): NPC 870 on map 10258 (cell 271, npcs.txt line
/// 688) starts it (answer 3258 = `R3258:M185`, notice 054), asks for 4 of the item 311 and, when the bag has them,
/// takes them (022), ends the quest (055, 056) and pays 75 XP and 25 kamas (08, 045). The NPC runs its real script rules
/// (roteiros-npc.txt: 3718 with the answer 3258 starts the quest, then 3719 once the items are handed over). The bag is
/// filled by the console because the harvest is not played (spec 31
/// section 19). Item row 311 is itens.txt line 188.
#[test]
fn newborn_breed_8_plays_quest_185_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest185-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0, 10295, 10258]);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits = BTreeMap::from([exit(BIRTH.0, 10295), exit(10295, 10258)]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 688)
        game.npcs = game_server::npcs::Npcs::parse("10258:271:1:870:9044:100:1:-1:-1:-1:,,,,:4\n").unwrap();
        // the real script rules of NPC 870 (roteiros-npc.txt lines 161-166)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "870|avail:185|0|ask:3718:3258,3257\n870|avail:185|3257|end\n870|avail:185|3258|quest:185;end\n\
             870|open:185|-|bring:185;ask:3719:3259;else;ask:3720\n870|-|3259|end\n870|done:185|-|ask:3721\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        game.items = game_server::items::ItemTable::parse("311:15:1:1:1::\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
        game.inventories.lock().unwrap().give(NAME, 311, 4, "");
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let steps = |game: &mut Connection, quest: u32| {
        game.send(&[C::QuestSteps(quest)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };

    // 10294 -> 10295 -> 10258 by the real exit and arrival cells
    let mut cell = BIRTH.1;
    for (from_map, to) in [(BIRTH.0, 10295), (10295, 10258)] {
        let (exit_cell, to) = step(from_map, to);
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }

    // 870: the question 3718 and the answer 3258 (`M185`) start the quest (054)
    game.seen.clear();
    talk(&mut game, 3718, 3258);
    assert!(game.seen.contains(&notice("054", "185")), "{:?}", game.seen);
    assert_eq!(steps(&mut game, 185), "185;0;0|350|1851,0|||3718", "185 starts open");

    // talking again takes the 4 items (022), ends the quest (055, 056) and pays 75 XP (08) and 25 kamas (045)
    game.seen.clear();
    listen(&mut game, -1, 3719);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    for (code, params) in [("022", "4~311"), ("055", "185"), ("056", "185"), ("08", "75"), ("045", "25")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert!(list.iter().any(|q| q.id == 185 && q.finished), "185 is finished: {list:?}");
    assert_eq!(steps(&mut game, 185), "185;0;0|350|1851,1|||3718");
    let _ = cell;
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 186 played to the end over real sockets (spec 31 sections 3, 19; the quest row, step 351 and objective 759 come
/// from the server data, not from the spec table): NPC 871 on map 10280 starts it with its real script rules (questions
/// 3726 -> 3727 -> 3728, answers 3267, 3270, 3272), then the real way back through 10278, 10277, 10286, 10290, 10297 and
/// 10295 leads to NPC 870 on 10258, whose dialog marks the talk objective: 75 XP, no kamas, no items. Quest 185 is not
/// played first: 870 only shows its opening question (3718), which is enough for the talk objective. NPC 879 is not
/// part of the quest (it holds quest 189). The grids are synthetic; numbers, rules and exit cells are the real ones.
#[test]
fn newborn_breed_8_plays_quest_186_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest186-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let all_maps =
        [BIRTH.0, 10295, 10290, 10286, 10282, 10281, 10306, 10307, 10304, 10303, 10280, 10278, 10277, 10297, 10258];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let route = [
        (BIRTH.0, 10295),
        (10295, 10290),
        (10290, 10286),
        (10286, 10282),
        (10282, 10281),
        (10281, 10306),
        (10306, 10307),
        (10307, 10304),
        (10304, 10303),
        (10303, 10280),
    ];
    let way_back = [
        (10280, 10278),
        (10278, 10277),
        (10277, 10286),
        (10286, 10290),
        (10290, 10297),
        (10297, 10295),
        (10295, 10258),
    ];
    let exits: BTreeMap<_, _> = route.iter().chain(way_back.iter()).map(|&(from, to)| exit(from, to)).collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC rows (npcs.txt lines 688 and 695)
        game.npcs = game_server::npcs::Npcs::parse(
            "10258:271:1:870:9044:100:1:-1:-1:-1:,,,,:4\n10280:221:1:871:81:100:1:ffffff:ff6513:df51d9:1091,1ef1,,6c0,:4\n",
        )
        .unwrap();
        // the real script rules of NPCs 870 and 871 (roteiros-npc.txt lines 161-172)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "870|avail:185|0|ask:3718:3258,3257\n870|avail:185|3257|end\n870|avail:185|3258|quest:185;end\n\
             870|open:185|-|bring:185;ask:3719:3259;else;ask:3720\n870|-|3259|end\n870|done:185|-|ask:3721\n\
             871|avail:186|0|ask:3726:3268,3267\n871|avail:186|3268|end\n871|avail:186|3271|end\n\
             871|avail:186|3267|ask:3727:3270,3271\n871|avail:186|3270|ask:3728:3272\n871|avail:186|3272|quest:186;end\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let steps = |game: &mut Connection, quest: u32| {
        game.send(&[C::QuestSteps(quest)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let mut cell = BIRTH.1;
    let mut go = |game: &mut Connection, hops: &[(u32, u32)]| {
        for &(from_map, to) in hops {
            let (exit_cell, to) = step(from_map, to);
            walk(game, &grid, id, cell, exit_cell);
            cell = arrive(game, id, to).expect("my cell");
        }
    };

    // 10294 -> ... -> 10280 by the real exit and arrival cells
    go(&mut game, &route);

    // 871: 3726 -> 3267, 3727 -> 3270 and 3728 -> 3272 (`quest:186`) start the quest (054)
    game.seen.clear();
    talk_chain(&mut game, &[(3726, 3267), (3727, 3270), (3728, 3272)]);
    assert!(game.seen.contains(&notice("054", "186")), "{:?}", game.seen);
    assert_eq!(steps(&mut game, 186), "186;0;0|351|759,0|||3726", "186 starts open");

    // the way back to 870 on 10258
    go(&mut game, &way_back);

    // 870's dialog marks the talk objective: the quest ends (055, 056) and pays 75 XP (08)
    game.seen.clear();
    listen(&mut game, -1, 3718);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    for (code, params) in [("055", "186"), ("056", "186"), ("08", "75")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert!(list.iter().any(|q| q.id == 186 && q.finished), "186 is finished: {list:?}");
    assert_eq!(steps(&mut game, 186), "186;0;0|351|759,1|||3726");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 188 over real sockets (spec 31 sections 3, 18): the newborn walks the real exit 10294 -> 10327, where NPC 876
/// stands too (cell 277, npcs.txt line 732), whose real script rules (roteiros-npc.txt) start the quest with
/// 3771 -> 3398 (054). The 999 is the real fixed group of 10327 (cell 308, grade 5, `grupos-fixos.txt`; the rows of
/// that grade in monstros.txt, monstros-fichas.txt and monstros-recompensas.txt, the template with its ninth field
/// `ia` 0, the passive AI), defeated alone, which marks the defeat objective 778, the only one of the step: the win ends
/// the quest (055, 056) and pays 25 XP (08), with no talk to report back, and 876 then shows its done speech (3773). The same NPC also stands on 10331, which a real exit reaches from 10300
/// (the reference teleports are map-end cells of the maps, saidas.txt), so no stand-in exit is needed. The grids are
/// synthetic.
#[test]
fn newborn_breed_8_plays_quest_188_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest188-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0, 10327]);
    let (to_10327, arrival_10327) = real_exit(BIRTH.0, 10327);
    let exits = BTreeMap::from([((BIRTH.0, to_10327), maps::Exit { map: 10327, cell: arrival_10327, side: None })]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 732)
        game.npcs = game_server::npcs::Npcs::parse("10327:277:1:876:9059:100:0:bfd284:603425:6ca347:,,,,:4\n").unwrap();
        // the real script rules of NPC 876 (roteiros-npc.txt lines 183-187)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "876|avail:188|0|quest:188;ask:3771:3398\n876|open:188|0|ask:3772:3400\n876|open:188|3398|end\n\
             876|open:188|3400|end\n876|done:188|-|ask:3773\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // grade 5 of the 999 (monstros.txt line 4072, monstros-fichas.txt line 4001, monstros-recompensas.txt line
        // 4076), its fixed group (grupos-fixos.txt line 319) and the class spell 143
        let table = game_server::monsters::Table::parse("999:5:1219:100:-1:-1:-1:1:0\n", "")
            .unwrap()
            .with_sheets("999:5:1:10:0:0:0:0,0,0,0,0,0,0:\n")
            .unwrap()
            .with_rewards("999:5:0:0:0\n")
            .unwrap()
            .with_fixed_groups("10327:308:999,5:5000\n")
            .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table = game_server::spells::SpellTable::parse("143:1:4:1:1:1:100,1,2|5,1,-1\n").unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let steps = |game: &mut Connection| {
        game.send(&[C::QuestSteps(188)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };

    // 10294 -> 10327 by the real exit
    walk(&mut game, &grid, id, BIRTH.1, to_10327);
    arrive(&mut game, id, 10327).expect("my cell");
    let (_, group) = *monster_groups(&game.seen).first().expect("the 999 group stands on the map");

    // 876: 3771 -> 3398 (`quest:188`) starts the quest (054) with its only objective open
    game.seen.clear();
    talk_chain(&mut game, &[(3771, 3398)]);
    assert!(game.seen.contains(&notice("054", "188")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "188;0;0|358|778,0|||3771", "188 starts open");

    // the fight against the single 999 of the map
    win_fight(&mut game, &grid, id, 349, group, 10327).expect("my cell");
    // the defeat is the only objective, so the win ends the quest (055, 056) and pays 25 XP (08)
    for (code, params) in [("055", "188"), ("056", "188"), ("08", "25")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert_eq!(steps(&mut game), "188;0;0|358|778,1|||3771", "the objective is marked");
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(list.iter().any(|q| q.id == 188 && q.finished), "188 is finished: {list:?}");

    // 876 again shows the closing speech of the done rule (3773)
    listen(&mut game, -1, 3773);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 191 over real sockets (spec 31 section 3, spec 46 sections 27, 28): the newborn walks the real exits
/// 10294 -> ... -> 10303 to NPC 880 (cell 225, npcs.txt line 717), whose real script rules (roteiros-npc.txt) take
/// 3798 -> 3335 and 3801 -> 3333 (`quest:191;fight:1002:2`): the quest starts (054) and the forced fight against one
/// 1002 of grade 2 begins at once. The client places, readies and plays it to the win; the defeat objective 786 ends
/// the quest (055, 056) and pays 500 XP (08) and item 8534 (021). Rows of the 1002 grade 2 (monstros.txt, monstros-
/// fichas.txt, monstros-recompensas.txt), of its spells 34 and 35 grade 2 (feiticos.txt) and of item 8534 are real.
/// Stand-ins: the grids are synthetic and the fight is the 1002 alone (no group row on 10303 is used). The pack has the
/// rows of the monsters its spells 34 and 35 summon (43 and 36, grade 2, which the table here carries), but the 1002
/// has 1 AP against the 5 and 6 AP of those spells, so no summon appears.
#[test]
fn newborn_breed_8_plays_quest_191_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest191-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let route = [
        (BIRTH.0, 10295),
        (10295, 10290),
        (10290, 10286),
        (10286, 10282),
        (10282, 10281),
        (10281, 10306),
        (10306, 10307),
        (10307, 10304),
        (10304, 10303),
    ];
    let all_maps = [BIRTH.0, 10295, 10290, 10286, 10282, 10281, 10306, 10307, 10304, 10303];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits: BTreeMap<_, _> = route.iter().map(|&(from, to)| exit(from, to)).collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 717)
        game.npcs =
            game_server::npcs::Npcs::parse("10303:225:1:880:20:100:0:59591a:ffffff:964146:,,2156,,:4\n").unwrap();
        // the real script rules of NPC 880 for quest 191 (roteiros-npc.txt lines 192-199)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "880|avail:191|0|ask:3798:3335,3334\n880|avail:191|3334|end\n880|avail:191|3335|ask:3801:3333\n\
             880|avail:191|3333|quest:191;fight:1002:2\n880|done:191|-|ask:3799\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        game.items = game_server::items::ItemTable::parse("8534:17:1:10:100:7:b2#1#0#0#0d0+1\n").unwrap();
        // grade 2 of the 1002 (monstros.txt line 4079, monstros-fichas.txt line 4008, monstros-recompensas.txt line
        // 4083), its spells 34 and 35 grade 2 (feiticos.txt lines 207, 213) and the class spell 143
        let table = game_server::monsters::Table::parse(
            "1002:2:20:100:-1:-1:-1:11:2\n36:2:1566:100:-1:-1:-1:2:2\n43:2:1558:100:-1:-1:-1:2:3\n",
            "",
        )
        .unwrap()
        .with_sheets(
            "1002:2:11:72:1:1:0:6,6,6,6,6,5,5:35@2,34@2\n36:2:2:40:5:2:330:30,0,-10,7,-45,16,16:1709@2,2000@2\n\
             43:2:2:12:5:10:340:0,7,-10,7,-10,12,12:1999@2\n",
        )
        .unwrap()
        .with_rewards("1002:2:2100:0:0\n")
        .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table = game_server::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n34:2:5:1:1:1:181,43,2\n35:2:6:1:1:1:181,36,2\n",
        )
        .unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let mut cell = BIRTH.1;
    for &(from_map, to) in &route {
        let (exit_cell, to) = step(from_map, to);
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }

    // 880: 3798 -> 3335 and 3801 -> 3333 start the quest (054); the scripted fight follows the end of the dialog
    game.seen.clear();
    talk_chain(&mut game, &[(3798, 3335), (3801, 3333)]);
    assert!(game.seen.contains(&notice("054", "191")), "{:?}", game.seen);
    let S::FightJoined(join) = game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap() else {
        unreachable!()
    };
    let mut fs = FightState::new(join, id.0);
    let after = game.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
    for m in &game.seen[after..] {
        fs.apply(m, 0);
    }
    if !game.seen.iter().any(|m| matches!(m, S::FightPlaces(_))) {
        let places = game.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
        fs.apply(&places, 0);
    }
    if let Some(foe) = fs.fighters.values().find(|f| f.team != Some(fs.my_team)).map(|f| f.cell) {
        let place = fs.places[usize::from(fs.my_team)]
            .iter()
            .copied()
            .filter(|c| fs.place(*c).is_ok())
            .max_by_key(|c| grid.distance(*c, foe))
            .expect("a free placement cell");
        game.send(&[fs.place(place).unwrap()]).unwrap();
    }
    game.send(&[C::Ready(true)]).unwrap();
    game.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();
    assert!(play_fight(&mut game, &mut fs, &grid), "the fight ends with a GE message");
    assert!(fs.my_fighter().is_some_and(|me| me.life > 0), "the character is alive");
    // the 1002 has 1 AP and its summon spells 34 and 35 cost 5 and 6: with the real rows of the summoned 43 and 36 in
    // the table, the fight still holds only the character and the 1002
    assert_eq!(fs.fighters.len(), 2, "no summon: the 1002 cannot pay the AP of its summon spells");

    // the win marks the defeat objective: the quest ends (055, 056) and pays 500 XP (08) and item 8534 (021)
    game.seen.clear();
    game.send(&[C::CreateGame(1)]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 10303)).unwrap();
    let mut notices = FIGHT_NOTICES.with(|slot| std::mem::take(&mut *slot.borrow_mut()));
    notices.extend(game.seen.iter().filter(|m| matches!(m, S::Info { .. })).cloned());
    for (code, params) in [("055", "191"), ("056", "191"), ("08", "500"), ("021", "1~8534")] {
        assert!(notices.contains(&notice(code, params)), "{code} {params}: {notices:?}");
    }
    game.send(&[C::QuestSteps(191)]).unwrap();
    let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
        unreachable!()
    };
    assert_eq!(status.write(), "191;0;0|363|786,1||", "the objective is marked");
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(list.iter().any(|q| q.id == 191 && q.finished), "191 is finished: {list:?}");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 192 over real sockets (spec 31 section 3, quest table `missoes.txt`): the newborn walks the real exits 10294 ->
/// 10295 -> 10297 -> 10344 -> 10343 -> 10348 -> 10349 to NPC 874 (npcs.txt line 745, cell 191) and opens its dialog
/// (question 3763). The step (364) has five delivery objectives to 874 (787 to 791: items 8546, 421 x5, 303 x10, 1782,
/// 289 x10) and no reward. The bag holds exactly those items; talking to 874 takes them (022), marks the objectives
/// and ends the quest (055, 056). Stand-ins: the pack names no giver (`Q192:0`) and no dialog action starts the quest,
/// so the script rules of 874 are written here (`quest:192` on the first talk, `bring:192` after it); the barter
/// the reference gives 874 (item 8538 for the same items) is not part of the quest. The grids are synthetic.
#[test]
fn newborn_breed_8_plays_quest_192_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest192-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let route = [(BIRTH.0, 10295), (10295, 10297), (10297, 10344), (10344, 10343), (10343, 10348), (10348, 10349)];
    let all_maps = [BIRTH.0, 10295, 10297, 10344, 10343, 10348, 10349];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits: BTreeMap<_, _> = route.iter().map(|&(from, to)| exit(from, to)).collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 745)
        game.npcs =
            game_server::npcs::Npcs::parse("10349:191:1:874:9013:100:1:9a646c:ede331:eaea3a:,,,6c0,:-1\n").unwrap();
        // stand-in script rules (see the doc comment)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "874|avail:192|-|quest:192;ask:3763\n874|open:192|-|bring:192;ask:3763;else;ask:3763\n874|done:192|-|ask:3763\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // the real item rows (itens.txt lines 166, 180, 288, 1439, 7718)
        game.items = game_server::items::ItemTable::parse(
            "289:34:1:2:0::\n303:38:1:5:0::\n421:35:1:1:0::\n1782:41:1:3:1::\n8546:59:1:10:1::\n",
        )
        .unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
        for (model, count) in [(8546, 1), (421, 5), (303, 10), (1782, 1), (289, 10)] {
            game.inventories.lock().unwrap().give(NAME, model, count, "");
        }
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let steps = |game: &mut Connection| {
        game.send(&[C::QuestSteps(192)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let mut cell = BIRTH.1;
    for &(from_map, to) in &route {
        let (exit_cell, to) = step(from_map, to);
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }

    // the first talk starts the quest (054) with the five objectives open
    game.seen.clear();
    listen(&mut game, -1, 3763);
    assert!(game.seen.contains(&notice("054", "192")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "192;0;0|364|787,0;788,0;789,0;790,0;791,0||", "192 starts open");

    // the second talk takes the five stacks (022), marks the objectives and ends the quest (055, 056) with no reward
    game.seen.clear();
    listen(&mut game, -1, 3763);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    for (code, params) in [
        ("022", "1~8546"),
        ("022", "5~421"),
        ("022", "10~303"),
        ("022", "1~1782"),
        ("022", "10~289"),
        ("055", "192"),
        ("056", "192"),
    ] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert!(list.iter().any(|q| q.id == 192 && q.finished), "192 is finished: {list:?}");
    assert_eq!(steps(&mut game), "192;0;0|364|787,1;788,1;789,1;790,1;791,1||", "every objective is marked");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 194 over real sockets (spec 31 section 3, quest table `missoes.txt`): the newborn walks the real exits 10294 ->
/// 10295 -> 10297 -> 10301 -> 10302 -> 10338 -> 10339 -> 10340 to NPC 878 (npcs.txt line 743). The pack starts the quest
/// there: question 3786 has the other question 3788 (condition `QE!=190`, which holds only for a character who never had
/// 190, so the newborn first starts 190 by 3786 -> 3323 -> 3787 -> 3325, and then 3788 is shown) and its answer 3347 runs the
/// dialog action `M194` (`dialogos.txt`, the lines are the real ones). The step 366
/// (objective 795, talk to 872) pays 15 XP and 10 kamas and the step 367 (objective 796) asks for item 8543 at 878 and
/// pays nothing. The character walks the real exits 10340 -> 10339 -> 10338 -> 10302 -> 10354 to NPC 872 (npcs.txt line
/// 747, real script rules of `roteiros-npc.txt`), whose talk ends the first step, then back to 878, which takes the
/// item (022) and ends the quest (055, 056). Stand-ins: 878 runs the question table alone, because the rules the
/// converter writes for it from the reference scripts always ask 3786 and never meet the other question of the table;
/// the reference has no script for 194, so one stand-in rule of 872 (`open:194`) confirms the talk objective, which is
/// what moves the quest to its second step; the item is in the bag from the start. The grids are synthetic.
#[test]
fn newborn_breed_8_plays_quest_194_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest194-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let to_878 = [
        (BIRTH.0, 10295),
        (10295, 10297),
        (10297, 10301),
        (10301, 10302),
        (10302, 10338),
        (10338, 10339),
        (10339, 10340),
    ];
    let to_872 = [(10340, 10339), (10339, 10338), (10338, 10302), (10302, 10354)];
    let back = [(10354, 10302), (10302, 10338), (10338, 10339), (10339, 10340)];
    let all_maps = [BIRTH.0, 10295, 10297, 10301, 10302, 10338, 10339, 10340, 10354];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits: BTreeMap<_, _> = to_878.iter().chain(&to_872).chain(&back).map(|&(from, to)| exit(from, to)).collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC rows (npcs.txt lines 743 and 747)
        game.npcs = game_server::npcs::Npcs::parse(
            "10340:82:1:878:40:100:0:7c7cb5:d0b461:38332d:,20f9,2a5,1d5e,1b9e:4\n\
             10354:228:3:872:1207:100:0:856d0d:-1:c9a741:,,,,:-1\n",
        )
        .unwrap();
        // the real first questions (dialogos.txt lines 538, 543, 1505, 1507, 2370) and the real script rules of 872
        // (roteiros-npc.txt lines 173-179) under one stand-in rule (`open:194`, see the doc comment); 878 has no rules
        game.dialogs = game_server::dialogs::Dialogs::parse(
            "N872:3731\nN878:3786\nQ3786::3323;3324:3788:QE!=190\nQ3787::3325;3326\nQ3788::3347\nR3323:P3787\nR3325:M190\nR3347:M194\n",
        )
        .unwrap();
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "872|open:194|0|obj:194:795;ask:3731:3352,3279,3278\n872|-|0|ask:3731:3352,3279,3278\n872|-|3352|ask:3821\n872|-|3279|ask:3735\n\
             872|-|3278|ask:3734:3280,3287\n872|-|3280|ask:3736:3286\n872|-|3286|tp:10302:296\n872|-|3287|end\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // the real item row (itens.txt line 7715)
        game.items = game_server::items::ItemTable::parse("8543:79:1:1:1::6e#1#5#0#1d5+0\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
        game.inventories.lock().unwrap().give(NAME, 8543, 1, "");
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let steps = |game: &mut Connection| {
        game.send(&[C::QuestSteps(194)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let mut cell = BIRTH.1;
    let go = |game: &mut Connection, route: &[(u32, u32)], cell: &mut i32| {
        for &(from_map, to) in route {
            let (exit_cell, to) = step(from_map, to);
            walk(game, &grid, id, *cell, exit_cell);
            *cell = arrive(game, id, to).expect("my cell");
        }
    };
    go(&mut game, &to_878, &mut cell);

    // 878: a character who never had 190 is shown 3786 (T217: `QE!=190` holds for it), whose chain starts 190 (054); the
    // question 3788, with the start of 194, is for who has 190
    game.seen.clear();
    talk_chain(&mut game, &[(3786, 3323), (3787, 3325)]);
    assert!(game.seen.contains(&notice("054", "190")), "{:?}", game.seen);
    // 878: 3788 -> 3347 starts the quest (054) with the talk objective open
    game.seen.clear();
    talk_chain(&mut game, &[(3788, 3347)]);
    assert!(game.seen.contains(&notice("054", "194")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "194;0;0|366|795,0||367|3814", "194 starts open");

    // 872: the talk ends the first step (055): 15 XP (08) and 10 kamas (045); the second step opens
    go(&mut game, &to_872, &mut cell);
    game.seen.clear();
    listen(&mut game, -1, 3731);
    game.send(&[C::QuestList]).unwrap();
    game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap();
    for (code, params) in [("055", "194"), ("08", "15"), ("045", "10")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert!(!game.seen.contains(&notice("056", "194")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "194;0;0|367|796,0|366||3817", "the delivery step is open");

    // 878 again: the item leaves the bag (022) and the quest ends (056); the step pays nothing
    go(&mut game, &back, &mut cell);
    game.seen.clear();
    listen(&mut game, -1, 3788);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    for (code, params) in [("022", "1~8543"), ("055", "194"), ("056", "194")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert!(
        !game.seen.iter().any(|m| matches!(m, S::Info { code, .. } if code == "08" || code == "045")),
        "{:?}",
        game.seen
    );
    assert!(list.iter().any(|q| q.id == 194 && q.finished), "194 is finished: {list:?}");
    assert_eq!(steps(&mut game), "194;0;0|367|796,1|366||3817", "the delivery is marked");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 195 over real sockets (spec 31 section 3, quest table `missoes.txt`): the one step (368, no question, 195 XP, no
/// kamas or items) has three defeat objectives (797 to 799: one each of the monsters 979, 980 and 981, alone in the fight)
/// and the talk objective 800 with NPC 854 (npcs.txt line 755, map 10358, first question 3629). The newborn walks the real
/// exits 10294 -> ... -> 10307 -> 10358 to 854, whose first talk starts the quest and marks the talk objective (the server
/// marks a talk objective when the dialog opens), then wins the three fights on real maps (981 on 10358, 979 on 10308,
/// 980 on 10310, reached by the real exits of 10307): the third win ends the quest (055, 056) and pays 195 XP (08).
/// Stand-ins: the pack names no giver (`Q195:0`) and no dialog action starts it, so 854 runs one rule written here
/// (`quest:195` on the talk while the quest is available); the three monsters stand alone on one map each
/// as fixed groups (the pack lists them in groups of the dungeon rooms and in random groups of the maps around 10307);
/// the monster rows (grade 1, sheets, rewards) and their spells are the real ones, the class spell 143 and the AI field
/// of the templates (monsters stand still) are as in the quest 174 test. The grids are synthetic.
#[test]
fn newborn_breed_8_plays_quest_195_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest195-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let to_854 = [
        (BIRTH.0, 10295),
        (10295, 10290),
        (10290, 10286),
        (10286, 10282),
        (10282, 10281),
        (10281, 10306),
        (10306, 10307),
        (10307, 10358),
    ];
    let to_979 = [(10358, 10307), (10307, 10308)];
    let to_980 = [(10308, 10307), (10307, 10310)];
    let all_maps = [BIRTH.0, 10295, 10290, 10286, 10282, 10281, 10306, 10307, 10308, 10310, 10358];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits: BTreeMap<_, _> = to_854.iter().chain(&to_979).chain(&to_980).map(|&(from, to)| exit(from, to)).collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 755) and its real first question (dialogos.txt line 520)
        game.npcs = game_server::npcs::Npcs::parse("10358:241:3:854:1197:100:0:-1:0:0:,774,210a,,1baa:4\n").unwrap();
        game.dialogs = game_server::dialogs::Dialogs::parse("N854:3629\n").unwrap();
        game.dialogs.scripts =
            game_server::scripts::Scripts::parse("854|avail:195|0|quest:195;ask:3629\n854|-|0|ask:3629\n").unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // grade 1 rows, sheets, rewards (monstros.txt, monstros-fichas.txt lines 3917, 3922, 3927, monstros-recompensas.txt)
        // and spells (feiticos.txt lines 1100, 1112, 1202, 1303, 1308) of the three monsters, and the class spell 143
        let table = game_server::monsters::Table::parse(
            "979:1:1560:100:-1:-1:-1:2\n980:1:1561:100:-1:-1:-1:4\n981:1:1569:100:-1:-1:-1:8\n",
            "10358:0:0:0:0::-1@981,1\n10308:0:0:0:0::-1@979,1\n10310:0:0:0:0::-1@980,1\n",
        )
        .unwrap()
        .with_sheets(
            "979:1:2:15:6:3:0:-25,5,-25,-10,2,0,0:220@1,185@1\n980:1:4:10:4:3:10:5,-10,5,-10,5,0,0:220@1,219@1\n\
             981:1:8:40:5:3:0:2,2,-10,3,-15,0,0:183@1,200@1\n",
        )
        .unwrap()
        .with_rewards("979:1:100:50:70\n980:1:150:50:70\n981:1:400:50:70\n")
        .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table = game_server::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n183:1:5:1:6:1:97,4,6\n185:1:6:0:6:1:127,1,2|99,2,5\n200:1:3:1:2:1:131,1,1\n\
             219:1:4:1:3:1:97,3,-1\n220:1:4:1:1:1:100,2,5|101,1,-1|127,1,-1\n",
        )
        .unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let steps = |game: &mut Connection| {
        game.send(&[C::QuestSteps(195)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let mut cell = BIRTH.1;
    let go = |game: &mut Connection, route: &[(u32, u32)], cell: &mut i32| {
        for &(from_map, to) in route {
            let (exit_cell, to) = step(from_map, to);
            walk(game, &grid, id, *cell, exit_cell);
            *cell = arrive(game, id, to).expect("my cell");
        }
    };
    go(&mut game, &to_854, &mut cell);

    // 854: the first talk starts the quest (054) and marks the talk objective
    game.seen.clear();
    listen(&mut game, -1, 3629);
    assert!(game.seen.contains(&notice("054", "195")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "195;0;0|368|797,0;798,0;799,0;800,1||", "195 starts with the talk marked");

    // one fight per monster, each win marks its objective; the quest stays open until the talk
    cell = read_content(&mut game, id).expect("my cell");
    let (_, group) = *monster_groups(&game.seen).first().expect("the 981 group");
    cell = win_fight(&mut game, &grid, id, cell, group, 10358).expect("my cell");
    assert_eq!(steps(&mut game), "195;0;0|368|797,0;798,0;799,1;800,1||", "981 down");
    go(&mut game, &to_979, &mut cell);
    let (_, group) = *monster_groups(&game.seen).first().expect("the 979 group");
    cell = win_fight(&mut game, &grid, id, cell, group, 10308).expect("my cell");
    assert_eq!(steps(&mut game), "195;0;0|368|797,1;798,0;799,1;800,1||", "979 down");
    go(&mut game, &to_980, &mut cell);
    let (_, group) = *monster_groups(&game.seen).first().expect("the 980 group");
    game.seen.clear();
    win_fight(&mut game, &grid, id, cell, group, 10310).expect("my cell");
    // the third win ends the quest (055, 056) and pays 195 XP (08), no kamas
    for (code, params) in [("055", "195"), ("056", "195"), ("08", "195")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert!(!game.seen.iter().any(|m| matches!(m, S::Info { code, .. } if code == "045")), "{:?}", game.seen);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(list.iter().any(|q| q.id == 195 && q.finished), "195 is finished: {list:?}");
    assert_eq!(steps(&mut game), "195;0;0|368|797,1;798,1;799,1;800,1||", "the four objectives are marked");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 196 over real sockets (spec 31 section 3, quest table `missoes.txt`): the one step (369, no question, 195 XP, no
/// kamas or items) has three defeat objectives (801 to 803: one each of the monsters 976, 977 and 975, alone in the
/// fight) and the talk objective 804 with NPC 854 (npcs.txt line 755, map 10358, first question 3629). The newborn walks
/// the real exits 10294 -> ... -> 10307 -> 10358 to 854, whose first talk starts the quest and marks the talk objective,
/// then walks the real exits 10358 -> 10307 -> 10306 -> 10281 -> 10293 -> 10302 -> 10338 and wins the three fights on
/// map 10338 (the pack lists 975, 976 and 977 in the random groups of that map): the third win ends the quest (055, 056)
/// and pays 195 XP (08). Stand-ins: the pack names no giver (`Q196:0`) and no dialog action starts it, so 854 runs one
/// rule written here (`quest:196` on the talk while the quest is available); the three monsters stand as three fixed
/// groups of one monster each on map 10338 (the pack has no fixed group for them); the monster rows (grade 1, sheets,
/// rewards) and their spells are the real ones, the class spell 143 and the AI field of the templates (monsters stand
/// still) are as in the quest 195 test. The grids are synthetic.
#[test]
fn newborn_breed_8_plays_quest_196_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest196-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let to_854 = [
        (BIRTH.0, 10295),
        (10295, 10290),
        (10290, 10286),
        (10286, 10282),
        (10282, 10281),
        (10281, 10306),
        (10306, 10307),
        (10307, 10358),
    ];
    let to_fight = [(10358, 10307), (10307, 10306), (10306, 10281), (10281, 10293), (10293, 10302), (10302, 10338)];
    let all_maps = [BIRTH.0, 10295, 10290, 10286, 10282, 10281, 10306, 10307, 10358, 10293, 10302, 10338];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits: BTreeMap<_, _> = to_854.iter().chain(&to_fight).map(|&(from, to)| exit(from, to)).collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 755) and its real first question (dialogos.txt line 520)
        game.npcs = game_server::npcs::Npcs::parse("10358:241:3:854:1197:100:0:-1:0:0:,774,210a,,1baa:4\n").unwrap();
        game.dialogs = game_server::dialogs::Dialogs::parse("N854:3629\n").unwrap();
        game.dialogs.scripts =
            game_server::scripts::Scripts::parse("854|avail:196|0|quest:196;ask:3629\n854|-|0|ask:3629\n").unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // grade 1 rows, sheets, rewards (monstros.txt, monstros-fichas.txt lines 3897 to 3907, monstros-recompensas.txt)
        // and spells (feiticos.txt lines 1267 and 1272) of the three monsters, and the class spell 143
        let table = game_server::monsters::Table::parse(
            "975:1:1563:100:-1:-1:-1:2\n976:1:1567:100:-1:-1:-1:5\n977:1:1568:100:-1:-1:-1:4\n",
            "10338:0:0:0:0::-1@976,1;-1@977,1;-1@975,1\n",
        )
        .unwrap()
        .with_sheets(
            "975:1:2:10:3:2:10:1,5,5,-9,-9,0,0:212@1,213@1\n976:1:5:25:4:2:20:5,-9,-9,10,1,0,0:212@1,213@1\n\
             977:1:4:15:4:2:35:6,5,-10,6,10,2,2:212@1,213@1\n",
        )
        .unwrap()
        .with_rewards("975:1:100:50:70\n976:1:200:50:70\n977:1:150:50:70\n")
        .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table = game_server::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n212:1:3:1:5:1:101,1,-1|96,1,2\n213:1:3:1:1:1:97,2,4\n",
        )
        .unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let steps = |game: &mut Connection| {
        game.send(&[C::QuestSteps(196)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let mut cell = BIRTH.1;
    let go = |game: &mut Connection, route: &[(u32, u32)], cell: &mut i32| {
        for &(from_map, to) in route {
            let (exit_cell, to) = step(from_map, to);
            walk(game, &grid, id, *cell, exit_cell);
            *cell = arrive(game, id, to).expect("my cell");
        }
    };
    go(&mut game, &to_854, &mut cell);

    // 854: the first talk starts the quest (054) and marks the talk objective
    game.seen.clear();
    listen(&mut game, -1, 3629);
    assert!(game.seen.contains(&notice("054", "196")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "196;0;0|369|801,0;802,0;803,0;804,1||", "196 starts with the talk marked");

    // the walk to map 10338, then one fight per group, each win marks one of the three defeat objectives
    go(&mut game, &to_fight, &mut cell);
    let marked = |game: &mut Connection| steps(game).matches(",1").count();
    for won in 1..=3usize {
        let (_, group) = *monster_groups(&game.seen).first().expect("a monster group");
        game.seen.clear();
        cell = win_fight(&mut game, &grid, id, cell, group, 10338).expect("my cell");
        if won < 3 {
            assert_eq!(marked(&mut game), 1 + won, "{won} defeat objectives marked, with the talk");
        }
    }
    // the third win ends the quest (055, 056) and pays 195 XP (08), no kamas
    for (code, params) in [("055", "196"), ("056", "196"), ("08", "195")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(list.iter().any(|q| q.id == 196 && q.finished), "196 is finished: {list:?}");
    assert_eq!(steps(&mut game), "196;0;0|369|801,1;802,1;803,1;804,1||", "the objectives are marked");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 197 over real sockets (spec 31 section 3, quest table `missoes.txt`): the one step (370, no question, 195 XP, no
/// kamas or items) has the defeat objective 805 (two of monster 996, killed in one fight alone) and the talk objective
/// 806 with NPC 854 (npcs.txt line 755, map 10358, first question 3629). The newborn walks the real exits 10294 -> ... ->
/// 10307 -> 10358 to 854, whose first talk starts the quest and marks the talk objective, then walks the real exits
/// 10358 -> 10307 -> 10310 -> 10313 -> 10319 -> 10334 -> 10342 and wins one fight against two 996 (the pack lists 996
/// in the random groups of that map): the win ends the quest (055, 056) and pays 195 XP (08). Stand-ins: the pack names
/// no giver (`Q197:0`) and no dialog action starts it, so 854 runs one rule written here (`quest:197` on the talk
/// while the quest is available); the two monsters stand as one fixed group of two 996 on map 10342; the monster row
/// (grade 1, sheet, reward) and its spell are the real ones, the class spell 143 and the AI field of the template
/// (monsters stand still) are as in the quest 195 test. The grids are synthetic.
#[test]
fn newborn_breed_8_plays_quest_197_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest197-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let to_854 = [
        (BIRTH.0, 10295),
        (10295, 10290),
        (10290, 10286),
        (10286, 10282),
        (10282, 10281),
        (10281, 10306),
        (10306, 10307),
        (10307, 10358),
    ];
    let to_fight = [(10358, 10307), (10307, 10310), (10310, 10313), (10313, 10319), (10319, 10334), (10334, 10342)];
    let all_maps = [BIRTH.0, 10295, 10290, 10286, 10282, 10281, 10306, 10307, 10358, 10310, 10313, 10319, 10334, 10342];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits: BTreeMap<_, _> = to_854.iter().chain(&to_fight).map(|&(from, to)| exit(from, to)).collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 755) and its real first question (dialogos.txt line 520)
        game.npcs = game_server::npcs::Npcs::parse("10358:241:3:854:1197:100:0:-1:0:0:,774,210a,,1baa:4\n").unwrap();
        game.dialogs = game_server::dialogs::Dialogs::parse("N854:3629\n").unwrap();
        game.dialogs.scripts =
            game_server::scripts::Scripts::parse("854|avail:197|0|quest:197;ask:3629\n854|-|0|ask:3629\n").unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // grade 1 row, sheet, reward (monstros.txt, monstros-fichas.txt line 3987, monstros-recompensas.txt) and spell
        // (feiticos.txt line 1553) of 996, and the class spell 143
        let table =
            game_server::monsters::Table::parse("996:1:1014:100:-1:-1:-1:10\n", "10342:0:0:0:0::-1@996,1|996,1\n")
                .unwrap()
                .with_sheets("996:1:10:50:5:4:0:0,-10,10,0,5,0,0:268@1\n")
                .unwrap()
                .with_rewards("996:1:600:50:70\n")
                .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table =
            game_server::spells::SpellTable::parse("143:1:4:1:1:1:100,1,2|5,1,-1\n268:1:4:1:1:1:97,11,14\n").unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let steps = |game: &mut Connection| {
        game.send(&[C::QuestSteps(197)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let mut cell = BIRTH.1;
    let go = |game: &mut Connection, route: &[(u32, u32)], cell: &mut i32| {
        for &(from_map, to) in route {
            let (exit_cell, to) = step(from_map, to);
            walk(game, &grid, id, *cell, exit_cell);
            *cell = arrive(game, id, to).expect("my cell");
        }
    };
    go(&mut game, &to_854, &mut cell);

    // 854: the first talk starts the quest (054) and marks the talk objective
    game.seen.clear();
    listen(&mut game, -1, 3629);
    assert!(game.seen.contains(&notice("054", "197")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "197;0;0|370|805,0;806,1||", "197 starts with the talk marked");

    // the walk to map 10342, then one fight against the group of two 996 (the objective counts the kills of one fight)
    go(&mut game, &to_fight, &mut cell);
    let (_, group) = *monster_groups(&game.seen).first().expect("the 996 group");
    game.seen.clear();
    win_fight(&mut game, &grid, id, cell, group, 10342).expect("my cell");
    // the win ends the quest (055, 056) and pays 195 XP (08), no kamas
    for (code, params) in [("055", "197"), ("056", "197"), ("08", "195")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(list.iter().any(|q| q.id == 197 && q.finished), "197 is finished: {list:?}");
    assert_eq!(steps(&mut game), "197;0;0|370|805,1;806,1||", "the objectives are marked");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 199 over real sockets (spec 31 section 3, quest table `missoes.txt`): one step (372, no question, 75 XP and 75
/// kamas) with the deliver objective 810 (2 of item 884 to NPC 887, npcs.txt line 718, map 10304). The newborn walks the
/// real exits 10294 -> ... -> 10307 -> 10304 to 887, whose real script rules (`roteiros-npc.txt` lines 218 to 223, from
/// the reference script) start the quest by the answer 3363 of the question 3832 (`quest:199`, 054); the second talk takes
/// the two items (022), ends the quest (055, 056) and pays 75 XP (08) and 75 kamas (045) with the question 3844. The two items
/// come from the real drop line of the 973 (60 % per win) in fights on the way, on map 10286 (stand-in groups of only the
/// 973); the item row is the real one (itens.txt line 601). The grids are synthetic.
#[test]
fn newborn_breed_8_plays_quest_199_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest199-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let route = [
        (BIRTH.0, 10295),
        (10295, 10290),
        (10290, 10286),
        (10286, 10282),
        (10282, 10281),
        (10281, 10306),
        (10306, 10307),
        (10307, 10304),
    ];
    let all_maps = [BIRTH.0, 10295, 10290, 10286, 10282, 10281, 10306, 10307, 10304];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits: BTreeMap<_, _> = route.iter().map(|&(from, to)| exit(from, to)).collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 718) and the real script rules of 887 (roteiros-npc.txt lines 218-223)
        game.npcs = game_server::npcs::Npcs::parse("10304:283:7:887:9083:100:0:7f7f7f:-1:-1:,,,,:4\n").unwrap();
        game.dialogs = game_server::dialogs::Dialogs::parse("N887:3832\n").unwrap();
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "887|avail:199|0|ask:3832:3363,3364\n887|avail:199|3363|quest:199;end\n887|avail:199|3364|end\n\
             887|open:199|0|bring:199;ask:3844;else;ask:3845\n887|open:199|-|bring:199;ask:3844\n\
             887|done:199|-|ask:3845\n887|-|-|end\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // the real item row (itens.txt line 601)
        game.items = game_server::items::ItemTable::parse("884:56:2:1:1::\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
        // the two items come from the real drop line of the 973 (`973:884:-1::0:60,65,70,75,80`, drops.txt line 12774):
        // groups of it stand on map 10286 (stand-ins: the real groups of that map are mixed with other monsters); the row,
        // sheet, reward and spells are the ones of quest 173
        let table = game_server::monsters::Table::parse(
            "973:1:1571:100:-1:-1:-1:1\n",
            &format!("10286:0:0:0:0::{}\n", ["-1@973,1"; 10].join(";")),
        )
        .unwrap()
        .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
        .unwrap()
        .with_rewards("973:1:50:50:70\n")
        .unwrap()
        .with_drops("973:884:-1::0:60,65,70,75,80\n")
        .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table = game_server::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let steps = |game: &mut Connection| {
        game.send(&[C::QuestSteps(199)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let mut cell = BIRTH.1;
    let (mut items, mut fights) = (0, 0);
    for &(from_map, to) in &route {
        let (exit_cell, to) = step(from_map, to);
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
        // map 10286: fights against the 973 groups until the bag holds the two items 884 (60 % each win)
        while to == 10286 && items < 2 && fights < 10 {
            let (_, group) = *monster_groups(&game.seen).first().expect("a 973 group stands on the map");
            let (next, got) = win_fight_loot(&mut game, &grid, id, cell, group, 10286);
            cell = next.expect("my cell");
            items += got;
            fights += 1;
        }
    }
    assert!(items >= 2, "the 973 drop gave {items} items 884 in {fights} fights");

    // 887: 3832 -> 3363 starts the quest (054) with the deliver objective open
    game.seen.clear();
    talk_chain(&mut game, &[(3832, 3363)]);
    assert!(game.seen.contains(&notice("054", "199")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "199;0;0|372|810,0||", "199 starts open");

    // the second talk takes the two items (022), ends the quest (055, 056) and pays 75 XP (08) and 75 kamas (045)
    game.seen.clear();
    listen(&mut game, -1, 3844);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    for (code, params) in [("022", "2~884"), ("055", "199"), ("056", "199"), ("08", "75"), ("045", "75")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert!(list.iter().any(|q| q.id == 199 && q.finished), "199 is finished: {list:?}");
    assert_eq!(steps(&mut game), "199;0;0|372|810,1||", "the delivery is marked");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 190 over real sockets (spec 31 section 3, spec 46 section 28): the newborn walks the real exits 10294 -> 10295 ->
/// 10297 -> 10301 -> 10302 -> 10338 -> 10339 -> 10340 to NPC 878 (npcs.txt line 743). The reference script of 878 has no quest
/// step (it only asks 3786, then 3787, and ends); the real rules the converter writes for it do the same, and the answer
/// 3325 of the second question has no rule, so the dialog table starts the quest through its action `M190` (3786 -> 3323
/// -> 3787 -> 3325). The catalog row has one step (362, no reward) with a `discover` objective with coordinates only (783,
/// 1,5) and a type 9 one (784, a talk to 878): the character walks the real exits 10340 -> 10339 -> 10348 -> 10347 (the
/// map at 1,5), which meets the first, and the second talk to 878, back through the real exits, meets the second and ends
/// the quest. The grids are synthetic.
#[test]
fn newborn_breed_8_plays_quest_190_to_the_end_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest190-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let to_878 = [
        (BIRTH.0, 10295),
        (10295, 10297),
        (10297, 10301),
        (10301, 10302),
        (10302, 10338),
        (10338, 10339),
        (10339, 10340),
    ];
    let to_1_5 = [(10340, 10339), (10339, 10348), (10348, 10347)];
    let back = [(10347, 10348), (10348, 10339), (10339, 10340)];
    let all_maps = [BIRTH.0, 10295, 10297, 10301, 10302, 10338, 10339, 10340, 10348, 10347];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits: BTreeMap<_, _> = to_878.iter().chain(&to_1_5).chain(&back).map(|&(from, to)| exit(from, to)).collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 743)
        game.npcs =
            game_server::npcs::Npcs::parse("10340:82:1:878:40:100:0:7c7cb5:d0b461:38332d:,20f9,2a5,1d5e,1b9e:4\n")
                .unwrap();
        // the real first question and answer actions (dialogos.txt: N878, R3323, R3325) and the script rules of NPC 878
        // (roteiros-npc.txt lines 188-191)
        game.dialogs = game_server::dialogs::Dialogs::parse("N878:3786\nR3323:P3787\nR3325:M190\n").unwrap();
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "878|-|0|ask:3786:3323,3324\n878|-|3323|ask:3787:3325,3326\n878|-|3324|end\n878|-|3326|end\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        // the real positions of the maps (idioma `maps`: x, y, super-area 3 = Incarnam)
        game.quest_books.set_positions(BTreeMap::from([
            (10339, (3, 5, 3)),
            (10340, (3, 6, 3)),
            (10348, (2, 5, 3)),
            (10347, (1, 5, 3)),
        ]));
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let steps = |game: &mut Connection| {
        game.send(&[C::QuestSteps(190)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let mut cell = BIRTH.1;
    let go = |game: &mut Connection, route: &[(u32, u32)], cell: &mut i32| {
        for &(from_map, to) in route {
            let (exit_cell, to) = step(from_map, to);
            walk(game, &grid, id, *cell, exit_cell);
            *cell = arrive(game, id, to).expect("my cell");
        }
    };
    go(&mut game, &to_878, &mut cell);

    // 878: 3786 -> 3323 -> 3787 -> 3325 starts the quest (054) with its only objective open
    game.seen.clear();
    talk_chain(&mut game, &[(3786, 3323), (3787, 3325)]);
    assert!(game.seen.contains(&notice("054", "190")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "190;0;0|362|783,0;784,0||", "190 starts with both objectives open");
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(list.iter().any(|q| q.id == 190 && !q.finished), "190 is in progress: {list:?}");

    // map 10347 is at 1,5: arriving there by a map change meets 783 (notice 055) and nothing else; the objective 784
    // (type 9, read as a talk to 878) waits for the second visit, so the quest stays open
    game.seen.clear();
    go(&mut game, &to_1_5, &mut cell);
    assert!(game.seen.contains(&notice("055", "190")), "{:?}", game.seen);
    assert!(!game.seen.contains(&notice("056", "190")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "190;0;0|362|783,1;784,0||", "783 is done, 784 stays open");

    // back to 878: the question comes again (the rules have no quest states), the answer 3324 ends the talk; the talk
    // objective 784 is met on opening, which ends the quest (056); the catalog gives it no reward, so no XP, kamas or
    // item notice
    go(&mut game, &back, &mut cell);
    game.seen.clear();
    talk_chain(&mut game, &[(3786, 3324)]);
    assert!(game.seen.contains(&notice("056", "190")), "{:?}", game.seen);
    assert!(
        !game.seen.iter().any(|m| matches!(m, S::Info { code, .. } if ["08", "045", "021"].contains(&code.as_str()))),
        "{:?}",
        game.seen
    );
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(list.iter().any(|q| q.id == 190 && q.finished), "190 is finished: {list:?}");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A monster group on the map: id, cell and the (monster, grade) of each member.
type GroupOnMap = (i64, i32, Vec<(u32, u8)>);

/// The monster groups on the map content in `seen`: id, cell and the (monster, grade) of each member.
fn group_members(seen: &[S]) -> Vec<GroupOnMap> {
    use retro_protocol::map::{ActorChange, ActorKind};
    let mut found: Vec<GroupOnMap> = Vec::new();
    for m in seen {
        let S::MapActors(changes) = m else { continue };
        for change in changes {
            match change {
                ActorChange::Enter(a) | ActorChange::Change(a) => {
                    if let (Some(ActorKind::MonsterGroup), Some(id), Some(cell)) = (a.kind(), a.id(), a.cell()) {
                        let monsters = a.name().split(',').filter_map(|n| n.parse::<u32>().ok());
                        let grades =
                            a.fields.get(7).into_iter().flat_map(|g| g.split(',')).filter_map(|g| g.parse::<u8>().ok());
                        found.retain(|(x, _, _)| *x != id);
                        found.push((id, i32::from(cell.0), monsters.zip(grades).collect()));
                    }
                }
                ActorChange::Leave(id) => found.retain(|(x, _, _)| x != id),
                ActorChange::Raw(_) => {}
            }
        }
    }
    found
}

/// The group a character on `from` really meets when it goes for the group on `group_cell`: that one when a path around
/// the other groups exists, otherwise the first group that stands on the plain path (a crowded map shuts the way with its
/// groups, and a player fights the group nearest to him).
fn group_in_way(grid: &retro_game::grid::Grid, from: i32, group_cell: i32, all: &[GroupOnMap]) -> Option<GroupOnMap> {
    let wanted = all.iter().find(|g| g.1 == group_cell)?;
    let others: std::collections::HashSet<i32> = all.iter().map(|g| g.1).filter(|c| *c != group_cell).collect();
    let around = PathOptions { occupied: others.clone(), ..PathOptions::default() };
    if from == group_cell || find_path(grid, from, group_cell, &around).is_some() {
        return Some(wanted.clone());
    }
    let plain = find_path(grid, from, group_cell, &PathOptions::default())?;
    let blocker = plain.iter().find(|c| others.contains(c))?;
    all.iter().find(|g| g.1 == *blocker).cloned()
}

/// The last `As` sheet in `seen`.
fn last_sheet(seen: &[S]) -> retro_protocol::map::Stats {
    seen.iter()
        .rev()
        .find_map(|m| match m {
            S::Stats(stats) => Some(stats.clone()),
            _ => None,
        })
        .expect("an As sheet")
}

/// The level the grind reaches before the dungeon: spell 141 at level 5 (two casts of 3 AP per turn) costs 10 spell
/// points in all, one per level from level 4 on.
const GRIND_LEVEL: u32 = 14;

/// The numbers a grind needs: the level table and capital costs of the pack, the monster levels of the sheets.
struct Grind {
    levels: game_server::experience::Levels,
    costs: game_server::boost::BoostCosts,
    /// Level of each (monster, grade) from the pack sheets.
    monster_level: BTreeMap<(u32, u8), u32>,
    /// The level the character must reach before the dungeon.
    target: u32,
    /// Level of the spell 141 the character holds.
    spell_141: u8,
    /// The pack line of each level of the spell 141: the fight player reads its AP cost, range and damage from the level held.
    lines_141: BTreeMap<u8, PackSpell>,
    fights: u32,
    /// The experience of the character: its start plus every `Im08` notice of the fights.
    xp: u64,
}

impl Grind {
    fn level(&self) -> u32 {
        self.levels.level_for(self.xp)
    }

    /// Spends the capital on strength and the spell points on spell 141, as a player does after a level-up.
    fn spend(&mut self, game: &mut Connection) {
        loop {
            let sheet = last_sheet(&game.seen);
            let base = sheet.traits()[0].base as u32;
            let Some((cost, _)) = self.costs.step(u32::from(BREED.0), 10, base) else { break };
            if sheet.capital().unwrap_or(0) < i64::from(cost) {
                break;
            }
            game.send(&[C::BoostStat(retro_protocol::inventory::BaseStat::Strength)]).unwrap();
            let sheet = game.wait_for("As", TIMEOUT, |m| matches!(m, S::Stats(_))).unwrap();
            game.seen.push(sheet);
        }
        while self.spell_141 < 6 && last_sheet(&game.seen).spell_points().unwrap_or(0) >= i64::from(self.spell_141) {
            game.send(&[C::BoostSpell(141)]).unwrap();
            let answer = game
                .wait_for("SUK or SUE", TIMEOUT, |m| matches!(m, S::SpellUpgraded { .. } | S::SpellUpgradeRefused))
                .unwrap();
            if matches!(answer, S::SpellUpgradeRefused) {
                // the next grade asks for a higher level than the character has (`feiticos-nivel.txt`): later
                break;
            }
            let sheet = game.wait_for("As", TIMEOUT, |m| matches!(m, S::Stats(_))).unwrap();
            game.seen.push(sheet);
            self.spell_141 += 1;
            let raised = self.lines_141[&self.spell_141].clone();
            PACK_SPELLS
                .with(|slot| slot.borrow_mut().iter_mut().filter(|s| s.id == 141).for_each(|s| *s = raised.clone()));
        }
    }

    /// Fights the groups of the map the character stands on, the weakest first, until the target level is reached or no
    /// group is safe: rests after each fight, spends the points, reads the map again. Returns the character's cell.
    fn on_map(
        &mut self,
        game: &mut Connection,
        grid: &retro_game::grid::Grid,
        id: CharacterId,
        map: u32,
        mut cell: i32,
        clock: &game_server::Clock,
    ) -> i32 {
        let mut idle = 0;
        loop {
            let level = self.level();
            if level >= self.target {
                return cell;
            }
            let threat = |members: &[(u32, u8)]| -> u32 {
                members.iter().map(|k| self.monster_level.get(k).copied().unwrap_or(99)).sum()
            };
            let mut groups = group_members(&game.seen);
            // a group on a cell the character cannot reach (a closed pocket of the map) is left alone
            groups.retain(|g| find_path(grid, cell, g.1, &PathOptions::default()).is_some());
            groups.sort_by_key(|(_, _, members)| threat(members));
            // no group safe to fight: the groups come back in a new composition after their wait, so the character
            // rests and looks again, a bounded number of times
            let safe = groups.into_iter().next().filter(|(_, _, members)| threat(members) <= 3 * level);
            let Some((_, group_cell, members)) = safe else {
                idle += 1;
                if idle > 30 {
                    return cell;
                }
                rest(game, clock);
                // the server brings the groups back on its own second tick
                std::thread::sleep(Duration::from_millis(1100));
                cell = read_content(game, id).unwrap_or(cell);
                continue;
            };
            let (landed, _, outcome) = fight_group(game, grid, id, cell, group_cell, map, Duration::from_secs(20));
            self.fights += 1;
            assert!(
                outcome.ended && outcome.alive && outcome.foes_down,
                "grind fight {} on {map} lost: {members:?}",
                self.fights
            );
            cell = landed.expect("my cell");
            self.xp = LAST_FIGHT_XP.with(|slot| slot.get()).expect("the experience in the fight end");
            if std::env::var_os("GRIND_LOG").is_some() {
                eprintln!("grind {} on {map}: {members:?} -> xp {} level {}", self.fights, self.xp, self.level());
            }
            rest(game, clock);
            cell = read_content(game, id).unwrap_or(cell);
            self.spend(game);
        }
    }
}

/// Quest 189 over real sockets (spec 31 section 20, spec 23 section 4, quest table `missoes.txt`): NPC 879 (npcs.txt line 748,
/// map 10354, the real rules of `roteiros-npc.txt`) starts the quest through the real dialog (question 3791, answer 3328,
/// question 3792, answer 3330: notice 054) and the one objective (782, step 361, 20 XP) is done only when the account has
/// a friend. Without one, talking again shows question 3795 and the quest stays open. A second account creates the
/// character the newborn adds with `FA%`; the add is refused for an unknown name (`FAEf`) and for a character of the same
/// account; the list is kept in the store. With the friend, the talk shows 3793, marks the objective and ends the quest
/// (055, 056), paying 20 XP (08). The newborn walks the real exits 10294 -> 10295 -> 10297 -> 10301 -> 10302 -> 10354.
/// The grids are synthetic.
#[test]
fn newborn_breed_8_plays_quest_189_with_a_friend_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-quest189-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\nacct2:pass2:Other\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let route = [(BIRTH.0, 10295), (10295, 10297), (10297, 10301), (10301, 10302), (10302, 10354)];
    let all_maps = [BIRTH.0, 10295, 10297, 10301, 10302, 10354];
    let date = seed_pack(&pack, &all_maps);
    let exit = |map: u32, to: u32| {
        let (cell, arrival) = real_exit(map, to);
        ((map, cell), maps::Exit { map: to, cell: arrival, side: None })
    };
    let exits: BTreeMap<_, _> = route.iter().map(|&(from, to)| exit(from, to)).collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 748)
        game.npcs =
            game_server::npcs::Npcs::parse("10354:241:3:879:41:100:1:ffdba6:fef8fc:305da1:,1c3a,3bd,,:-1\n").unwrap();
        // the real rules of 879 (roteiros-npc.txt lines 192 to 199)
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "879|done:189|-|ask:3794\n879|avail:189|0|ask:3791:3328,3329\n879|avail:189|3328|ask:3792:3330\n\
             879|avail:189|3329|end\n879|avail:189|3330|quest:189;end\n879|open:189+friends:1|0|obj:189:782;ask:3793\n\
             879|open:189|0|ask:3795\n879|-|0|ask:3794\n",
        )
        .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    // the other account makes the character the newborn will add
    let (mut other, _) = open_game_as(&login_address, game_port, "acct2", "pass2");
    other
        .send(&[C::CreateCharacter {
            name: "Amigo".into(),
            breed: BREED,
            gender: Gender::Male,
            colors: [Color::NONE; 3],
        }])
        .unwrap();
    other.wait_for("AAK", TIMEOUT, |m| matches!(m, S::CreationAccepted)).unwrap();
    drop(other);

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let steps = |game: &mut Connection| {
        game.send(&[C::QuestSteps(189)]).unwrap();
        let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
            unreachable!()
        };
        status.write()
    };
    let mut cell = BIRTH.1;
    for &(from_map, to) in &route {
        let (exit_cell, to) = step(from_map, to);
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }

    // the real dialog starts the quest (054) with the objective open
    game.seen.clear();
    talk_chain(&mut game, &[(3791, 3328), (3792, 3330)]);
    assert!(game.seen.contains(&notice("054", "189")), "{:?}", game.seen);
    assert_eq!(steps(&mut game), "189;0;0|361|782,0||", "189 starts open");

    // no friend yet: the talk shows 3795 and the quest stays open
    game.seen.clear();
    listen(&mut game, -1, 3795);
    assert_eq!(steps(&mut game), "189;0;0|361|782,0||", "still open without a friend");
    assert!(!game.seen.contains(&notice("055", "189")), "{:?}", game.seen);
    let friends_of = |game: &mut Connection| {
        game.send(&[C::FriendList { enemy: false }]).unwrap();
        match game.wait_for("FL", TIMEOUT, |m| matches!(m, S::FriendList { enemy: false, .. })).unwrap() {
            S::FriendList { entries, .. } => entries.into_iter().map(|e| e.nickname).collect::<Vec<_>>(),
            other => unreachable!("{other:?}"),
        }
    };
    assert!(friends_of(&mut game).is_empty());

    // an unknown name is refused (f); the character of the other account is added
    game.send(&[C::FriendAdd { enemy: false, name: "Ninguem".into() }]).unwrap();
    let refused = game.wait_for("FAE", TIMEOUT, |m| matches!(m, S::FriendAddRefused { .. })).unwrap();
    assert_eq!(refused, S::FriendAddRefused { enemy: false, reason: "f".into() });
    game.send(&[C::FriendAdd { enemy: false, name: "Amigo".into() }]).unwrap();
    let added = game.wait_for("FAK", TIMEOUT, |m| matches!(m, S::FriendAdded { .. })).unwrap();
    assert!(matches!(&added, S::FriendAdded { enemy: false, entry } if entry.nickname == "acct2"), "{added:?}");
    assert_eq!(friends_of(&mut game), vec!["acct2".to_owned()]);
    assert_eq!(
        store.load().unwrap().friends,
        vec![(ACCOUNT.to_owned(), vec!["acct2".to_owned()])],
        "kept in the store"
    );

    // with the friend the talk shows 3793 and ends the quest (055, 056) with its 20 XP (08)
    game.seen.clear();
    listen(&mut game, -1, 3793);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    for (code, params) in [("055", "189"), ("056", "189"), ("08", "20")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert!(list.iter().any(|q| q.id == 189 && q.finished), "189 is finished: {list:?}");
    assert_eq!(steps(&mut game), "189;0;0|361|782,1||", "the objective is marked");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Friends and enemies over real sockets with two accounts (spec 23): the second account adds the first by character name
/// and asks for the connection notices; when the first one chooses its character, the second hears `Im0143`; the first adds
/// the second by account (`FA*`) and sees its character and level (the second has it as a friend too), takes it off (`FD*`,
/// refused the second time with `Ef`), and keeps it as an enemy and takes it off that list too. The store keeps both lists.
#[test]
fn two_accounts_see_each_other_connect_and_remove_friends_and_enemies_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-friends-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\nacct2:pass2:Other\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    seed_pack(&pack, &[BIRTH.0]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, BTreeMap::new(), |_| {});

    // the first account makes its character and leaves; the second one makes its own and plays
    let (mut first, _) = open_game(&login_address, game_port);
    first
        .send(&[C::CreateCharacter { name: NAME.into(), breed: BREED, gender: Gender::Male, colors: [Color::NONE; 3] }])
        .unwrap();
    first.wait_for("AAK", TIMEOUT, |m| matches!(m, S::CreationAccepted)).unwrap();
    drop(first);
    let (mut second, _) = open_game_as(&login_address, game_port, "acct2", "pass2");
    second
        .send(&[C::CreateCharacter {
            name: "Amigo".into(),
            breed: BREED,
            gender: Gender::Male,
            colors: [Color::NONE; 3],
        }])
        .unwrap();
    second.wait_for("AAK", TIMEOUT, |m| matches!(m, S::CreationAccepted)).unwrap();
    let id = request_list(&mut second)[0].id;
    select(&mut second, id);
    enter_map(&mut second, id);
    second.send(&[C::FriendNotices(true)]).unwrap();
    second.wait_for("BN", TIMEOUT, |m| matches!(m, S::Nothing)).unwrap();
    second.send(&[C::FriendAdd { enemy: false, name: NAME.into() }]).unwrap();
    let added = second.wait_for("FAK", TIMEOUT, |m| matches!(m, S::FriendAdded { .. })).unwrap();
    assert!(
        matches!(&added, S::FriendAdded { enemy: false, entry } if entry.nickname == ACCOUNT && !entry.connected()),
        "{added:?}"
    );

    // the first account chooses its character: the second one is told
    let (mut first, list) = open_game(&login_address, game_port);
    let id = list[0].id;
    select(&mut first, id);
    let told = second.wait_for("Im0143", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "0143")).unwrap();
    assert!(matches!(&told, S::Info { params: Some(p), .. } if p.starts_with(ACCOUNT) && p.contains(NAME)), "{told:?}");
    enter_map(&mut first, id);

    // by account: the character shows with its level, because the second account has the first as a friend too
    let list_of = |game: &mut Connection, enemy: bool| {
        game.send(&[C::FriendList { enemy }]).unwrap();
        match game.wait_for("FL/iL", TIMEOUT, |m| matches!(m, S::FriendList { enemy: e, .. } if *e == enemy)).unwrap() {
            S::FriendList { entries, .. } => entries,
            other => unreachable!("{other:?}"),
        }
    };
    first.send(&[C::FriendAddAccount { enemy: false, nickname: "acct2".into() }]).unwrap();
    first.wait_for("FAK", TIMEOUT, |m| matches!(m, S::FriendAdded { .. })).unwrap();
    let listed = list_of(&mut first, false);
    assert_eq!((listed.len(), listed[0].nickname.as_str(), listed[0].character()), (1, "acct2", Some("Amigo")));
    assert_eq!(listed[0].level(), Some(1), "{listed:?}");
    let other_side = list_of(&mut second, false);
    assert_eq!((other_side[0].nickname.as_str(), other_side[0].character()), (ACCOUNT, Some(NAME)));

    // taking it off: once, then refused
    first.send(&[C::FriendRemove { enemy: false, nickname: "acct2".into() }]).unwrap();
    first.wait_for("FDK", TIMEOUT, |m| matches!(m, S::FriendRemoved { enemy: false })).unwrap();
    assert!(list_of(&mut first, false).is_empty());
    first.send(&[C::FriendRemove { enemy: false, nickname: "acct2".into() }]).unwrap();
    first.wait_for("FDEf", TIMEOUT, |m| matches!(m, S::FriendRemoveRefused { enemy: false })).unwrap();
    assert_eq!(store.load().unwrap().friends, vec![("acct2".to_owned(), vec![ACCOUNT.to_owned()])]);

    // enemies are their own list
    first.send(&[C::FriendAdd { enemy: true, name: "Amigo".into() }]).unwrap();
    let enemy = first.wait_for("iAK", TIMEOUT, |m| matches!(m, S::FriendAdded { enemy: true, .. })).unwrap();
    assert!(matches!(&enemy, S::FriendAdded { entry, .. } if entry.nickname == "acct2"), "{enemy:?}");
    assert_eq!(list_of(&mut first, true).len(), 1);
    assert!(list_of(&mut first, false).is_empty(), "an enemy is no friend");
    assert_eq!(store.load().unwrap().enemies, vec![(ACCOUNT.to_owned(), vec!["acct2".to_owned()])]);
    first.send(&[C::FriendRemove { enemy: true, nickname: "acct2".into() }]).unwrap();
    first.wait_for("iDK", TIMEOUT, |m| matches!(m, S::FriendRemoved { enemy: true })).unwrap();
    assert!(list_of(&mut first, true).is_empty());
    assert!(store.load().unwrap().enemies.is_empty());
    drop((first, second));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The graphical client of the core, fed by the socket: every message the connection reads goes into the game state
/// (as the shell does), and the models the windows draw are built from it.
struct Ui {
    state: retro_game::state::GameState,
    rec: retro_game::resources::Resources,
    rx: std::sync::mpsc::Receiver<S>,
    /// The number the server gave the map on show (the synthetic file keeps its own number inside).
    map_number: Option<u32>,
    placement_checks: u32,
    turn_checks: u32,
}

impl Ui {
    /// Feeds the game state with what the connection read since the last call; a map change loads the map from the pack
    /// at once, as the shell does. Returns how many messages went in.
    fn pump(&mut self) -> usize {
        let mut n = 0;
        while let Ok(m) = self.rx.try_recv() {
            n += 1;
            self.state.now_ms += 10;
            if let S::MapData { map, .. } = &m {
                self.map_number = Some(map.0);
            }
            for out in self.state.apply(&m) {
                if let retro_game::state::Output::LoadMap { map, data, .. } = out {
                    let plain = self.rec.map(map.0, Some(&data.0)).expect("the map file of the pack");
                    self.state.map_loaded(&self.rec, plain);
                }
            }
        }
        n
    }

    fn scene(&mut self) -> retro_game::logical::LogicalScene {
        self.pump();
        self.state.logical_scene()
    }
}

/// Made-up texts of the lang for the models: dialog 3540 with the answer 3135, quest 172, the item 384.
fn made_up_lang() -> (
    retro_data::typed_lang::Dialogs,
    retro_data::typed_lang::Quests,
    retro_data::typed_lang::Npcs,
    retro_data::typed_lang::Items,
) {
    use retro_data::typed_lang::{Dialogs, Item, Items, Npc, Npcs, QuestObjective, QuestStep, Quests};
    let mut dialogs = Dialogs::default();
    dialogs.questions.insert(QUESTION, "Welcome, traveller. Will you help the village?".into());
    dialogs.answers.insert(ANSWER, "I will.".into());
    let mut quests = Quests::default();
    quests.names.insert(172, "The first errand".into());
    quests
        .steps
        .insert(329, QuestStep { name: "Meet the guide".into(), description: "Clear the field, then report.".into() });
    quests.objectives.insert(7130, QuestObjective { kind: 2, params: vec!["973".into()] });
    quests.objectives.insert(713, QuestObjective { kind: 1, params: vec!["843".into()] });
    quests.objective_texts.insert(1, "Talk to #1".into());
    quests.objective_texts.insert(2, "Defeat monster #1".into());
    let mut npcs = Npcs::default();
    npcs.npcs.insert(843, Npc { id: 843, name: "The Guide".into(), actions: vec![] });
    let mut items = Items::default();
    items
        .items
        .insert(384, Item { id: 384, name: "Wool".into(), kind: 12, gfx: 0, level: 1, description: String::new() });
    items.kinds.insert(12, "Resources".into());
    (dialogs, quests, npcs, items)
}

/// The graphical client against the real servers, headless: login, creation, the first map, the dialog with NPC 843,
/// quest 172, a walk and one fight to the end. Every message of the session goes into the game state, and at each step
/// the models of the windows (dialog, journal, fight panel, scene cells, inventory) show what the server said.
#[test]
fn graphical_client_models_follow_a_real_session_over_sockets() {
    use retro_game::dialog_panel::{AnswerRow, DialogPanel};
    use retro_game::fight::FightPhase;
    use retro_game::fight_panel::FightPanel;
    use retro_game::inventory_panel::InventoryPanel;
    use retro_game::logical::{ActorPlace, CellRole};
    use retro_game::quest_journal::QuestJournal;
    use std::cell::RefCell;
    use std::rc::Rc;

    let dir = std::env::temp_dir().join(format!("server-graphical-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0, NPC_843.0]);
    let (exit_cell, _) = real_exit(BIRTH.0, NPC_843.0);
    let exits =
        BTreeMap::from([((BIRTH.0, exit_cell), maps::Exit { map: NPC_843.0, cell: ARRIVAL_10295, side: None })]);
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        game.npcs =
            game_server::npcs::Npcs::parse(&format!("{}:{}:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n", NPC_843.0, NPC_843.1))
                .unwrap();
        game.dialogs =
            game_server::dialogs::Dialogs::parse(&format!("N843:{QUESTION}\nQ{QUESTION}::{ANSWER}\nR{ANSWER}:M172\n"))
                .unwrap();
        for quest in game_server::quests::incarnam() {
            game.quest_books.table_mut().insert(quest).expect("quest");
        }
        game.items = game_server::items::ItemTable::parse("384:10:1:1:0::\n").unwrap();
        let table = game_server::monsters::Table::parse(
            "973:1:1571:100:-1:-1:-1:1\n",
            &format!("{}:0:0:0:0::-1@973,1\n", NPC_843.0),
        )
        .unwrap()
        .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
        .unwrap()
        .with_rewards("973:1:50:50:70\n")
        .unwrap()
        .with_drops("973:384:-1::0:100,100,100,100,100\n")
        .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table = game_server::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
    });

    let (dialogs, quests, npcs, items) = made_up_lang();
    let (tx, rx) = std::sync::mpsc::channel();
    TAP.with(|t| *t.borrow_mut() = Some(tx));
    let mut state = retro_game::state::GameState::new(7);
    state.item_kinds = items.items.iter().map(|(id, i)| (*id, i.kind)).collect();
    let rec = retro_game::resources::Resources::open(&pack, "pt").unwrap();
    let ui = Rc::new(RefCell::new(Ui { state, rec, rx, map_number: None, placement_checks: 0, turn_checks: 0 }));

    // login, creation, the first map
    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let scene = ui.borrow_mut().scene();
    assert_eq!(ui.borrow().state.me, Some(id.0), "the selected character is me");
    assert!(scene.map.is_some() && ui.borrow().map_number == Some(BIRTH.0), "the birth map is on show");
    assert_eq!(scene.actor(id.0).map(|a| a.place), Some(ActorPlace::On(BIRTH.1)), "I stand on the birth cell");
    assert!(scene.highlighted.is_empty(), "no cell highlighted out of a fight");

    // the walk to the exit: the scene shows me between cells, then on the exit cell once the walk is over
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    walk(&mut game, &grid, id, BIRTH.1, exit_cell);
    {
        let mut u = ui.borrow_mut();
        let u = &mut *u;
        let walking = u.scene().actor(id.0).expect("me").place;
        assert_eq!(walking.nearest_cell(), BIRTH.1, "the walk starts on the birth cell: {walking:?}");
        let later = u.state.now_ms + 120_000;
        u.state.advance(&mut u.rec, later);
        assert_eq!(
            u.scene().actor(id.0).map(|a| a.place),
            Some(ActorPlace::On(exit_cell)),
            "the walk ends on the exit"
        );
    }
    arrive(&mut game, id, NPC_843.0);
    let groups = monster_groups(&game.seen);
    let (_, group_cell) = *groups.first().expect("the 973 group stands on the map");
    let scene = ui.borrow_mut().scene();
    assert!(scene.map.is_some() && ui.borrow().map_number == Some(NPC_843.0), "the map change loaded the new map");
    assert_eq!(scene.actor(id.0).map(|a| a.place), Some(ActorPlace::On(ARRIVAL_10295)), "I arrive on the real cell");
    assert_eq!(scene.actor(-1).map(|a| a.place), Some(ActorPlace::On(NPC_843.1)), "NPC 843 stands on its cell");
    assert!(scene.actors.iter().any(|a| a.id != id.0 && a.id != -1), "the monster group is on the map");

    // the dialog: the question and the answer of the language texts, answered through the panel
    game.send(&[C::DialogStart(-1)]).unwrap();
    game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    let panel = {
        let mut u = ui.borrow_mut();
        u.pump();
        DialogPanel::build(u.state.dialog.as_ref(), "The Guide".into(), &dialogs).expect("a dialog is open")
    };
    assert_eq!(panel.question_id, Some(QUESTION));
    assert_eq!(panel.question, "Welcome, traveller. Will you help the village?");
    assert_eq!(panel.answers, vec![AnswerRow { id: ANSWER, text: "I will.".into() }]);
    let answer = panel.choose(0).expect("the answer on row 0");
    assert_eq!(answer, C::DialogAnswer { question: QUESTION, answer: ANSWER });
    game.send(&[answer]).unwrap();
    game.wait_for("DV", TIMEOUT, |m| matches!(m, S::DialogEnded)).unwrap();
    {
        let mut u = ui.borrow_mut();
        u.pump();
        assert!(
            u.state.dialog.is_none() && DialogPanel::build(u.state.dialog.as_ref(), String::new(), &dialogs).is_none()
        );
    }

    // the journal: quest 172 in progress on its first step, with the objectives of the lang
    game.send(&[C::QuestList]).unwrap();
    game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap();
    game.send(&[C::QuestSteps(172)]).unwrap();
    game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap();
    let journal = |ui: &Rc<RefCell<Ui>>| {
        let mut u = ui.borrow_mut();
        u.pump();
        QuestJournal::build(&u.state.quests, &u.state.quest_status, &quests, &npcs, Some(172))
    };
    let j = journal(&ui);
    assert_eq!(
        j.in_progress.iter().map(|r| (r.id, r.name.as_str())).collect::<Vec<_>>(),
        vec![(172, "The first errand")]
    );
    assert!(j.finished.is_empty());
    let d = j.detail.expect("the status of 172");
    assert_eq!((d.step_name.as_str(), d.description.as_str()), ("Meet the guide", "Clear the field, then report."));
    let objectives: Vec<_> = d.objectives.iter().map(|o| (o.text.as_str(), o.done)).collect();
    assert_eq!(objectives, vec![("Defeat monster 973", false), ("Talk to The Guide", false)]);

    // the fight: the observer checks the models at the placement and at each of my turns
    let seen_ui = ui.clone();
    FIGHT_OBSERVER.with(|o| {
        *o.borrow_mut() = Some(Box::new(move |stage, fs, grid| {
            let mut u = seen_ui.borrow_mut();
            u.pump();
            let f = u.state.fight.as_ref().expect("the game state is in the fight").clone();
            let panel = FightPanel::build(&f, Some(grid), None, u.state.now_ms);
            let scene = u.state.logical_scene();
            match stage {
                Stage::Placement => {
                    u.placement_checks += 1;
                    assert_eq!(panel.phase, FightPhase::Placement);
                    let mine = &fs.places[usize::from(fs.my_team)];
                    let enemy = &fs.places[usize::from(1 - fs.my_team)];
                    assert!(!mine.is_empty() && !enemy.is_empty());
                    assert_eq!(&panel.placement_cells, mine, "the free cells of my team");
                    assert_eq!(&panel.enemy_placement_cells, enemy, "the cells of the other team");
                    assert_eq!(&scene.cells_with(CellRole::PlacementMine), mine, "scene: my cells");
                    assert_eq!(&scene.cells_with(CellRole::PlacementEnemy), enemy, "scene: their cells");
                    assert!(mine.iter().all(|c| !enemy.contains(c)));
                    assert!(!panel.ready && !panel.my_turn);
                }
                Stage::MyTurn => {
                    u.turn_checks += 1;
                    let me = fs.my_fighter().expect("me");
                    assert_eq!(panel.phase, FightPhase::Running);
                    assert!(panel.my_turn && panel.current == Some(fs.me), "{panel:?}");
                    assert_eq!((panel.ap, panel.mp), (me.ap, me.mp), "AP and MP of my turn");
                    assert!(panel.ap > 0 && panel.mp > 0, "{panel:?}");
                    assert!(panel.timeline.iter().any(|t| t.id == fs.me && t.current), "I am the current one");
                    assert_eq!(scene.cells_with(CellRole::Reachable), fs.reachable(grid), "the cells I can walk to");
                    assert!(scene.cells_with(CellRole::PlacementMine).is_empty());
                }
            }
        }));
    });
    let (cell, wool, outcome) =
        fight_group(&mut game, &grid, id, ARRIVAL_10295, group_cell, NPC_843.0, Duration::from_secs(20));
    FIGHT_OBSERVER.with(|o| *o.borrow_mut() = None);
    assert!(outcome.ended && outcome.alive && outcome.foes_down, "the fight is won");
    assert!(cell.is_some() && wool >= 1, "the monster dropped the wool: {wool}");
    {
        let u = ui.borrow();
        assert_eq!(u.placement_checks, 1, "the placement was checked once");
        assert!(u.turn_checks >= 1, "at least one turn of mine was checked");
    }

    // the end panel and the inventory after the fight, with the map back
    let mut u = ui.borrow_mut();
    u.pump();
    let last = u.state.last_fight.clone().expect("the ended fight is kept when the map comes back");
    assert!(u.state.fight.is_none(), "no fight on the map");
    let end =
        FightPanel::build(&last, u.state.map.as_ref().map(|m| &m.grid), None, u.state.now_ms).end.expect("end panel");
    assert!(end.won && end.losers.is_empty(), "{end:?}");
    let mine = end.winners.iter().find(|r| r.id == id.0).expect("my row");
    assert!(mine.xp_won > 0, "the fight gave experience: {mine:?}");
    assert_eq!(
        mine.items.iter().filter(|(m, _)| *m == 384).map(|(_, q)| *q).sum::<u32>(),
        wool,
        "the wool of the end panel"
    );
    assert!(end
        .lines(|m| items.items.get(&m).map_or_else(String::new, |i| i.name.clone()))
        .iter()
        .any(|l| l.contains("Wool")));
    // the weight and the kamas of the won fight reach the sheet, and the won wool is in the bag list (`OAKO`/`OQ`)
    let bag = InventoryPanel::build(&u.state, &items);
    let in_bag: u32 = bag.categories.iter().flat_map(|c| &c.items).filter(|i| i.model == 384).map(|i| i.quantity).sum();
    assert_eq!(in_bag, wool, "the bag shows the won wool: {:?}", bag.categories);
    assert!(bag.pods.is_some_and(|(used, _)| used >= i64::from(wool)), "the weight counts the wool: {:?}", bag.pods);
    assert_eq!(bag.kamas, mine.kamas_won, "the kamas of the end panel are in the sheet");
    assert_eq!((bag.ap.total, bag.mp.total), (Some(6), Some(3)), "the sheet keeps AP and MP");
    drop(u);

    // quest 172 now shows the defeat objective done
    game.send(&[C::QuestSteps(172)]).unwrap();
    game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap();
    let d = journal(&ui).detail.expect("the status of 172");
    let objectives: Vec<_> = d.objectives.iter().map(|o| (o.text.as_str(), o.done)).collect();
    assert_eq!(objectives, vec![("Defeat monster 973", true), ("Talk to The Guide", false)]);

    TAP.with(|t| *t.borrow_mut() = None);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The graphical client gathers on an object against the real servers, headless (C20c, quest 184 style): a tree on the
/// birth map, the lumberjack job known before the character exists. The models show the menu of the tree (skill, job,
/// level), the walk and the request of the chosen skill, the skill waiting, the reward in the bag, the job experience
/// and the spent tree.
#[test]
fn graphical_client_gathers_on_an_object_over_sockets() {
    use retro_data::destination::PlainMap;
    use retro_data::map::Cell;
    use retro_game::gather_panel::{GatherPanel, ObjectStatus};
    use retro_game::state::Output;
    use retro_protocol::map::object_state;

    let dir = std::env::temp_dir().join(format!("server-gathering-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0]);

    // a tree (graphic 10 of the lang, interactive) a few steps from the birth cell, on a free cell
    let file = pack.join("mapas").join(format!("{}_{date}.txt", BIRTH.0));
    let mut plain = PlainMap::read(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let tree = (0..plain.cells.len() as i32)
        .filter(|c| (3..=5).contains(&grid.distance(BIRTH.1, *c)) && grid.walkable(*c, false))
        .filter(|c| REAL_EXITS.iter().all(|e| e.1 != *c && e.3 != *c))
        .find(|c| plain.cells[*c as usize].fields().object2 == 0)
        .expect("a free cell near the start");
    let mut fields = plain.cells[tree as usize].fields();
    (fields.object2, fields.interactive, fields.movement) = (10, true, 0);
    plain.cells[tree as usize] = Cell::build(&fields);
    std::fs::write(&file, plain.write()).unwrap();

    let mut clock = None;
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, BTreeMap::new(), |game| {
        clock = Some(game.clock.clone());
        game.items = game_server::items::ItemTable::parse("289:34:1:2:0::\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
        // skill 6 of job 2 on object 1 (graphic 10) gives 289; the first character of the store knows the job
        game.gather = game_server::jobs::GatherTable::parse(
            "6:2:1:0:289:10:6000:10000\n",
            "2:none\n",
            "10:1:633:1000\n",
            "1:0\n2:100\n3:300\n4:600\n5:1000\n6:1500\n7:2000\n8:2500\n9:3000\n10:3500\n11:4000\n",
        )
        .unwrap();
        game.gathering.lock().unwrap().jobs.learn(1, 2, 10, 0);
    });
    let clock = clock.expect("the clock handle");

    let (tx, rx) = std::sync::mpsc::channel();
    TAP.with(|t| *t.borrow_mut() = Some(tx));
    let rec = retro_game::resources::Resources::open(&pack, "pt").unwrap();
    let mut ui = Ui {
        state: retro_game::state::GameState::new(7),
        rec,
        rx,
        map_number: None,
        placement_checks: 0,
        turn_checks: 0,
    };
    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((id.0, map, from), (1, BIRTH.0, Some(BIRTH.1)), "the first character is the one that knows the job");
    ui.pump();

    // the jobs (JS, JX) reach the state and the menu of the tree lists the skill with its job and level
    let menu = |ui: &Ui| GatherPanel::build(&ui.state, tree, &ui.rec.lang);
    assert_eq!(ui.state.jobs[&2].level, 10, "the job came with the entry");
    let panel = menu(&ui).expect("the tree offers a skill of my job");
    assert_eq!((panel.object.as_str(), panel.status, panel.waiting), ("Árvore de Blocos", ObjectStatus::Ready, None));
    assert_eq!(panel.skills.len(), 1);
    let row = &panel.skills[0];
    assert_eq!((row.skill, row.job, row.job_level), (6, 2, 10));
    assert_eq!(row.text(), "Cortar bloco (Lenhador de Blocos, nível 10)");
    let xp_before = row.job_experience.1;

    // choosing the skill walks next to the tree; the request waits for the end of the walk
    let sent = panel.choose(&mut ui.state, 0);
    let [Output::Send(walk_message @ C::RequestMove(_))] = &sent[..] else { panic!("a walk first: {sent:?}") };
    assert_eq!(ui.state.pending_skill, Some((tree as u16, 6)));
    assert!(panel.choose(&mut ui.state, 1).is_empty(), "no such row");
    game.send(std::slice::from_ref(walk_message)).unwrap();
    let moved = game.wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == id.0)).unwrap();
    let S::Movement { action, .. } = moved else { unreachable!() };
    ui.pump();
    let later = ui.state.now_ms + 120_000;
    let ended: Vec<Output> =
        ui.state.advance(&mut ui.rec, later).into_iter().filter(|o| matches!(o, Output::Send(_))).collect();
    assert_eq!(
        ended,
        vec![
            Output::Send(C::ActionFinished(action)),
            Output::Send(C::UseSkill { cell: retro_protocol::ids::CellId(tree as u16), skill: 6 })
        ],
        "the walk ends, then the skill is asked for"
    );
    assert!(ui.state.pending_skill.is_none());
    assert_eq!(grid.distance(ui.state.own_actor().expect("me").cell, tree), 1, "I stand next to the tree");
    for out in ended {
        let Output::Send(m) = out else { continue };
        game.send(&[m]).unwrap();
    }

    // GA501: the object is locked and the skill is waiting its time
    let started = game.wait_for("GA501", TIMEOUT, |m| matches!(m, S::GameAction { kind: 501, .. })).unwrap();
    let S::GameAction { fields, .. } = started else { unreachable!() };
    let duration: u64 = fields[1].split(',').nth(1).unwrap().parse().unwrap();
    ui.pump();
    let panel = menu(&ui).expect("the menu while in use");
    assert_eq!(panel.status, ObjectStatus::InUse);
    assert_eq!(ui.state.objects[&(tree as u16)].state, object_state::LOCKED);
    let waiting = panel.waiting.expect("the skill is waiting");
    assert_eq!(waiting.total_ms, duration);
    assert!(waiting.remaining_ms <= duration && waiting.fraction() < 1.0, "{waiting:?}");
    assert!(ui.state.infos.iter().any(|i| i.starts_with("Árvore de Blocos: usando")), "{:?}", ui.state.infos);
    assert!(panel.choose(&mut ui.state, 0).is_empty(), "nothing to choose while the skill runs");
    assert!(ui.state.click_cell(BIRTH.1).is_empty(), "the character does not walk while the skill runs");

    // the time passes on the server: the reward, the experience, then the stump
    clock.advance(duration + 1_000);
    game.wait_for("JX", TIMEOUT, |m| matches!(m, S::JobProgress(_))).unwrap();
    game.wait_for(
        "GDF",
        TIMEOUT,
        |m| matches!(m, S::MapObjects(v) if v.iter().any(|o| o.state == object_state::NOT_READY)),
    )
    .unwrap();
    ui.pump();
    let gained: u32 = ui.state.items.values().filter(|i| i.model == 289).map(|i| i.quantity).sum();
    assert!(gained >= 1, "the harvest is in the bag: {:?}", ui.state.items);
    assert!(ui.state.infos.iter().any(|i| i == &format!("Você obteve +{gained}.")), "{:?}", ui.state.infos);
    assert!(ui.state.jobs[&2].experience.1 > xp_before, "the job got experience: {:?}", ui.state.jobs[&2]);
    let panel = menu(&ui).expect("the menu of the stump");
    assert_eq!(panel.status, ObjectStatus::Spent);
    assert_eq!(panel.skills[0].job_experience.1, ui.state.jobs[&2].experience.1);
    assert!(panel.choose(&mut ui.state, 0).is_empty(), "a spent object is not asked again");

    // the client finishes the action when its own time is over
    let end = ui.state.now_ms + duration + 1_000;
    let outs = ui.state.advance(&mut ui.rec, end);
    assert!(
        outs.contains(&Output::Send(C::ActionFinished(0)))
            || outs.iter().any(|o| matches!(o, Output::Send(C::ActionFinished(_))))
    );
    assert!(ui.state.gathering.is_none());
    assert!(menu(&ui).expect("the menu").waiting.is_none());

    TAP.with(|t| *t.borrow_mut() = None);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The graphical client crafts at a workbench against the real servers, headless (C20d): the lumberjack saw (skill 101)
/// on a bench cell of the birth map, a real recipe of the lang (item 459 from 20 of the item 303), a character that
/// knows the job at level 10. The pack lang is the real one, copied to a temporary folder (the real pack is only read).
/// The models show the menu of the bench, the places and the recipes, the ingredients put, the matching recipe, the
/// request, the result, the bag and the experience.
#[test]
fn graphical_client_crafts_at_a_workbench_over_sockets() {
    use retro_data::destination::PlainMap;
    use retro_data::map::Cell;
    use retro_game::craft_panel::CraftPanel;
    use retro_game::gather_panel::GatherPanel;
    use retro_game::state::Output;
    use retro_protocol::inventory::CraftResult;

    let Some(real) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
    let dir = std::env::temp_dir().join(format!("server-crafting-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0]);
    for name in ["skills", "crafts", "interactiveobjects", "jobs", "items"] {
        let file = format!("{name}_pt.json");
        std::fs::copy(Path::new(&real).join("idioma").join(&file), pack.join("idioma").join(&file)).unwrap();
    }

    // the saw (graphic 7003 of the lang) a few steps from the birth cell, on a free cell
    let file = pack.join("mapas").join(format!("{}_{date}.txt", BIRTH.0));
    let mut plain = PlainMap::read(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let bench = (0..plain.cells.len() as i32)
        .filter(|c| (3..=5).contains(&grid.distance(BIRTH.1, *c)) && grid.walkable(*c, false))
        .filter(|c| REAL_EXITS.iter().all(|e| e.1 != *c && e.3 != *c))
        .find(|c| plain.cells[*c as usize].fields().object2 == 0)
        .expect("a free cell near the start");
    let mut fields = plain.cells[bench as usize].fields();
    (fields.object2, fields.interactive, fields.movement) = (7003, true, 0);
    plain.cells[bench as usize] = Cell::build(&fields);
    std::fs::write(&file, plain.write()).unwrap();

    let mut clock = None;
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, BTreeMap::new(), |game| {
        clock = Some(game.clock.clone());
        game.items = game_server::items::ItemTable::parse("303:34:1:2:0::\n459:34:1:2:0::\n").unwrap();
        game.levels = game_server::experience::Levels::parse(REAL_LEVELS_1_TO_20).unwrap();
        game.gather = game_server::jobs::GatherTable::parse(
            "",
            "2:none\n",
            "",
            "1:0\n2:100\n3:300\n4:600\n5:1000\n6:1500\n7:2000\n8:2500\n9:3000\n10:3500\n11:4000\n",
        )
        .unwrap();
        game.recipes = game_server::crafting::Recipes::parse("2:101:459:303*20\n").unwrap();
        game.gathering.lock().unwrap().jobs.learn(1, 2, 10, 0);
        game.inventories.lock().unwrap().give(NAME, 303, 25, "");
    });
    let clock = clock.expect("the clock handle");

    let (tx, rx) = std::sync::mpsc::channel();
    TAP.with(|t| *t.borrow_mut() = Some(tx));
    let rec = retro_game::resources::Resources::open(&pack, "pt").unwrap();
    let mut ui = Ui {
        state: retro_game::state::GameState::new(7),
        rec,
        rx,
        map_number: None,
        placement_checks: 0,
        turn_checks: 0,
    };
    let (mut game, _) = open_game(&login_address, game_port);
    let (id, _, _) = create_and_enter(&mut game);
    assert_eq!(id.0, 1, "the first character is the one that knows the job");
    ui.pump();
    let owned =
        |ui: &Ui, model: u32| -> u32 { ui.state.items.values().filter(|i| i.model == model).map(|i| i.quantity).sum() };
    assert_eq!(owned(&ui, 303), 25);
    assert!(CraftPanel::build(&ui.state, &ui.rec.lang).is_none(), "no bench is open");

    // the menu of the saw offers the skill of the job; choosing it walks and then asks for it
    let menu = GatherPanel::build(&ui.state, bench, &ui.rec.lang).expect("the saw offers a skill of my job");
    assert_eq!((menu.object.as_str(), menu.skills[0].skill, menu.skills[0].job_level), ("Serra", 101, 10));
    let xp_before = menu.skills[0].job_experience.1;
    let sent = menu.choose(&mut ui.state, 0);
    let [Output::Send(walk_message @ C::RequestMove(_))] = &sent[..] else { panic!("a walk first: {sent:?}") };
    game.send(std::slice::from_ref(walk_message)).unwrap();
    let moved = game.wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == id.0)).unwrap();
    let S::Movement { action, .. } = moved else { unreachable!() };
    ui.pump();
    let later = ui.state.now_ms + 120_000;
    let ended: Vec<Output> =
        ui.state.advance(&mut ui.rec, later).into_iter().filter(|o| matches!(o, Output::Send(_))).collect();
    assert_eq!(
        ended,
        vec![
            Output::Send(C::ActionFinished(action)),
            Output::Send(C::UseSkill { cell: retro_protocol::ids::CellId(bench as u16), skill: 101 })
        ],
        "the walk ends, then the skill is asked for"
    );
    for out in &ended {
        if let Output::Send(m) = out {
            game.send(std::slice::from_ref(m)).unwrap();
        }
    }

    // ECK3: the bench opens with the places of level 10 and the recipes of the saw that fit them
    game.wait_for("ECK", TIMEOUT, |m| matches!(m, S::CraftStarted { .. })).unwrap();
    ui.pump();
    let panel = CraftPanel::build(&ui.state, &ui.rec.lang).expect("the bench is open");
    assert_eq!(
        (panel.skill, panel.skill_name.as_str(), panel.job, panel.job_level, panel.places),
        (101, "Serra", 2, 10, 4)
    );
    assert!(panel.slots.is_empty() && panel.matching.is_none() && panel.last.is_none());
    assert!(panel.make().is_none(), "nothing to craft with an empty bench");
    let row = panel.recipes.iter().position(|r| r.item == 459).expect("the recipe of item 459");
    let recipe = &panel.recipes[row];
    assert_eq!(recipe.name, "Tábua de Freixo");
    assert_eq!(recipe.ingredients.len(), 1);
    assert_eq!((recipe.ingredients[0].model, recipe.ingredients[0].needed, recipe.ingredients[0].owned), (303, 20, 25));
    assert!(recipe.affordable());
    assert_eq!(recipe.text(), "Tábua de Freixo: 20 Madeira de Freixo");
    assert!(panel.recipes.iter().all(|r| r.ingredients.len() <= 4), "only recipes that fit the places");

    // choosing the recipe puts the ingredients from the bag; the server confirms them one by one
    let puts = panel.choose(&ui.state, row);
    assert_eq!(puts.len(), 1, "one stack");
    let Output::Send(C::TradeItem { add: true, quantity: 20, .. }) = &puts[0] else { panic!("{puts:?}") };
    assert!(panel.choose(&ui.state, 9999).is_empty(), "no such row");
    for out in &puts {
        if let Output::Send(m) = out {
            game.send(std::slice::from_ref(m)).unwrap();
        }
    }
    game.wait_for("EMKO", TIMEOUT, |m| matches!(m, S::TradeItem { mine: true, .. })).unwrap();
    ui.pump();
    let panel = CraftPanel::build(&ui.state, &ui.rec.lang).unwrap();
    assert_eq!(panel.slots.len(), 1);
    assert_eq!(
        (panel.slots[0].model, panel.slots[0].quantity, panel.slots[0].name.as_str()),
        (303, 20, "Madeira de Freixo")
    );
    assert_eq!(panel.matching, Some(459), "these ingredients are the recipe");
    assert_eq!(owned(&ui, 303), 25, "nothing leaves the bag before the craft");

    // EK: the server waits half a second of its clock, then crafts: the result, the item, the bag, the experience
    game.send(&[match panel.make() {
        Some(Output::Send(m)) => m,
        other => panic!("the request: {other:?}"),
    }])
    .unwrap();
    clock.advance(1_000);
    game.wait_for("Ec", TIMEOUT, |m| matches!(m, S::CraftResult(_))).unwrap();
    game.wait_for("JX", TIMEOUT, |m| matches!(m, S::JobProgress(_))).unwrap();
    ui.pump();
    let panel = CraftPanel::build(&ui.state, &ui.rec.lang).unwrap();
    assert_eq!((panel.last, panel.made), (Some(CraftResult::Made(459)), Some(459)));
    assert_eq!(panel.result_text(&ui.rec.lang).as_deref(), Some("Criado: Tábua de Freixo"));
    assert!(panel.slots.is_empty() && panel.matching.is_none(), "the bench is empty after a try");
    assert_eq!((owned(&ui, 303), owned(&ui, 459)), (5, 1), "the ingredients left, the board arrived");
    assert!(ui.state.infos.iter().any(|i| i == "Criação concluída."), "{:?}", ui.state.infos);
    assert!(ui.state.jobs[&2].experience.1 > xp_before, "the job got experience: {:?}", ui.state.jobs[&2]);
    assert!(panel.recipes.iter().find(|r| r.item == 459).is_some_and(|r| !r.affordable()), "5 of 20 left");
    assert!(panel.choose(&ui.state, row).is_empty(), "the bag lacks the ingredients now");

    // EV: leaving closes the bench
    game.send(&[C::ExchangeLeave]).unwrap();
    game.wait_for("EV", TIMEOUT, |m| matches!(m, S::ExchangeEnded(_))).unwrap();
    ui.pump();
    assert!(CraftPanel::build(&ui.state, &ui.rec.lang).is_none());

    TAP.with(|t| *t.borrow_mut() = None);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real map changes from the birth map to Astrub (`saidas.txt`, line numbers in the comments): the east route to
/// 10317, the exit cell 320 of 10318 (the NPC 888 stands on the other exit cell, 198) and the exit 260 of 7395.
const ROUTE_TO_ASTRUB: [(u32, i32, u32, i32); 12] = [
    (10294, 405, 10295, 218), // collapsed: 10294:405>10327:349 (line 20632) and 10258:463>10295:218 (line 20580)
    (10295, 405, 10297, 349), // line 20635
    (10297, 289, 10301, 262), // line 20639
    (10301, 260, 10302, 262), // line 20646
    (10302, 376, 10312, 349), // line 20653
    (10312, 405, 10313, 378), // line 20686
    (10313, 86, 10314, 59),   // line 20689
    (10314, 451, 10317, 31),  // line 20694
    (10317, 318, 10318, 320), // line 20699
    (10318, 320, 7395, 371),  // line 20703
    (7395, 260, 7411, 262),   // line 14004
    (7411, 0, 0, 0),          // end marker, never walked
];

/// Seeds the pack with the maps of the first `hops` of the route, every exit and arrival cell walkable.
fn seed_route_pack(pack: &Path, hops: usize) -> String {
    synthetic::write_pack(pack).unwrap();
    let first = synthetic::maps().remove(0).plain.id;
    let maps_dir = pack.join("mapas");
    let source = std::fs::read_dir(&maps_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{first}_")))
        .expect("the synthetic pack has the first map");
    let date = source.file_stem().unwrap().to_string_lossy().split_once('_').unwrap().1.to_owned();
    let cells: Vec<i32> = ROUTE_TO_ASTRUB[..hops].iter().flat_map(|e| [e.1, e.3]).chain([198, 320, 334]).collect();
    let open = synthetic::first_map_with_open_cells(&cells);
    for hop in &ROUTE_TO_ASTRUB[..hops] {
        std::fs::write(maps_dir.join(format!("{}_{date}.txt", hop.0)), &open).unwrap();
        std::fs::write(maps_dir.join(format!("{}_{date}.txt", hop.2)), &open).unwrap();
    }
    date
}

/// Leaving Incarnam over real sockets (spec 31 section 23): the newborn walks the real exits to 10318 and, with no
/// console, goes on by the real exit cell 320 to Astrub 7395 and by the exit 260 to the zaap map 7411. The grids are
/// synthetic; the exit and arrival cells are the real ones.
#[test]
fn newborn_breed_8_walks_the_real_exits_from_incarnam_to_astrub_7411_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-astrub-walk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let hops = ROUTE_TO_ASTRUB.len() - 1;
    let date = seed_route_pack(&pack, hops);
    let exits: BTreeMap<(u32, i32), maps::Exit> = ROUTE_TO_ASTRUB[..hops]
        .iter()
        .map(|&(map, cell, to, arrival)| ((map, cell), maps::Exit { map: to, cell: arrival, side: None }))
        .collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |_| {});

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let mut cell = BIRTH.1;
    for &(_, exit_cell, to, _) in &ROUTE_TO_ASTRUB[..hops] {
        if cell == exit_cell {
            // arriving on an exit cell does not take it: step off and walk back, as a player does
            walk(&mut game, &grid, id, cell, 334);
            cell = 334;
        }
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }
    assert_eq!(cell, 262, "the character stands on the real arrival cell of 7411");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The other real exit of Incarnam (spec 31 section 23): NPC 888 on cell 198 of 10318. Its real script rules send a
/// breed 8 character from the answer 3373 to its statue map in Astrub, 7427 cell 267; the dialog ends there.
#[test]
fn newborn_breed_8_leaves_incarnam_through_npc_888_over_sockets() {
    let dir = std::env::temp_dir().join(format!("server-npc888-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let hops = 9;
    let date = seed_route_pack(&pack, hops);
    let open = std::fs::read_to_string(pack.join("mapas").join(format!("10294_{date}.txt"))).unwrap();
    std::fs::write(pack.join("mapas").join(format!("7427_{date}.txt")), open).unwrap();
    let exits: BTreeMap<(u32, i32), maps::Exit> = ROUTE_TO_ASTRUB[..hops]
        .iter()
        .map(|&(map, cell, to, arrival)| ((map, cell), maps::Exit { map: to, cell: arrival, side: None }))
        .collect();
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        // the real NPC row (npcs.txt line 726)
        game.npcs = game_server::npcs::Npcs::parse("10318:198:1:888:9059:100:0:-1:-1:ffffff:,,,,:-1\n").unwrap();
        // the real dialog rows of 888 (dialogos.txt lines 552, 1515, 2375) and the script rules of roteiros-npc.txt
        game.dialogs = game_server::dialogs::Dialogs::parse("N888:3840\nQ3840::3373;338\nR3373:X\n").unwrap();
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "888|-|0|ask:3840:3373,3380\n888|-|3380|end\n888|breed:8|3373|tp:7427:267\n888|-|3373|end\n",
        )
        .unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, _, _) = create_and_enter(&mut game);
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    let mut cell = BIRTH.1;
    for &(_, exit_cell, to, _) in &ROUTE_TO_ASTRUB[..hops] {
        if to == 7395 {
            break;
        }
        walk(&mut game, &grid, id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
    }
    game.send(&[C::DialogStart(-1)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 3840, .. }), "{asked:?}");
    game.send(&[C::DialogAnswer { question: 3840, answer: 3373 }]).unwrap();
    let changed = game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    assert!(matches!(changed, S::MapData { map: m, .. } if m.0 == 7427), "the class 8 statue map: {changed:?}");
    let _ = (id, cell);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The folder of the real data pack, or None (the tests that need it return silently).
fn real_pack() -> Option<std::path::PathBuf> {
    std::env::var_os("DOFUS_RETRO_DADOS").map(std::path::PathBuf::from)
}

/// The real grid of `map` from the pack (the file name carries a date that differs from map to map).
fn real_grid(pack: &Path, map: u32) -> retro_game::grid::Grid {
    let prefix = format!("{map}_");
    let file = std::fs::read_dir(pack.join("mapas"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with(&prefix))
        .unwrap_or_else(|| panic!("map {map} is in the pack"));
    let date = file.strip_prefix(&prefix).unwrap().trim_end_matches(".txt");
    grid_from_pack(pack, map, date).expect("the real grid")
}

/// A server on the real server state: every table and every map of the pack, loaded by `server::build_game` exactly as the
/// binary does it (the same call as `pack_smoke.rs`), with the characters and items `players` holds and the accounts
/// `accounts` (`account:password:name` lines); `extra` runs on the server state before it listens. Returns the address of
/// the login server, the port of the game server, the store and the folder, or None without the pack.
fn real_server(
    name: &str,
    players: store::Players,
    accounts: &str,
    extra: impl FnOnce(&mut GameShared),
) -> Option<(String, u16, Arc<Store>, std::path::PathBuf)> {
    real_server_from(name, Some(players), None, accounts, extra)
}

/// `real_server`, either on `players` written to a fresh store or on a copy of the store file `saved` (the state a
/// server wrote itself, see `save_party_state`).
fn real_server_from(
    name: &str,
    players: Option<store::Players>,
    saved: Option<&Path>,
    accounts: &str,
    extra: impl FnOnce(&mut GameShared),
) -> Option<(String, u16, Arc<Store>, std::path::PathBuf)> {
    let pack = real_pack()?;
    let dir = std::env::temp_dir().join(format!("server-real-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(saved) = saved {
        std::fs::copy(saved, dir.join("estado.redb")).expect("the saved party state is readable");
    }
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    if let Some(players) = players {
        store.save_players(&players).unwrap();
    }
    let tickets = new_shared_tickets();
    let tables = server::Tables { pack: Some(pack), start: Some((7411, 262)), ..server::Tables::default() };
    let mut game =
        server::build_game(ServerId(601), game_server::persist::load(store.clone()).unwrap(), tickets.clone(), &tables)
            .expect("every table of the pack loads");
    extra(&mut game);
    let accounts = Accounts::parse(accounts).unwrap();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    std::thread::spawn(move || game_server::serve(game_listener, Arc::new(game)));
    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let login_address = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts,
        servers: vec![ServerEntry { id: ServerId(601), host: "127.0.0.1".into(), port: game_port }],
    };
    let login = Arc::new(LoginShared::with_tickets(config, tickets));
    std::thread::spawn(move || login_server::serve(login_listener, login));
    Some((login_address, game_port, store, dir))
}

/// The row of a level `level` breed 8 character `name` of `account` standing on `place`.
fn real_character(
    number: u64,
    account: &str,
    name: &str,
    level: u32,
    place: (u32, i32),
    kamas: u64,
) -> store::CharacterRow {
    store::CharacterRow {
        number,
        account: account.into(),
        name: name.into(),
        breed: 8,
        gender: 0,
        level,
        colors: [-1; 3],
        place: Some(place),
        xp: None,
        kamas,
        life: None,
        energy: 10000,
        save_point: None,
        group: if LEVELED.get() { 2 } else { -1 },
        mount_share: 0,
        quests: Vec::new(),
        spells: if level > 1 { vec![(141, 5)] } else { Vec::new() },
        traits: [if level > 1 { 40 } else { 0 }, 0, 0, 0, 0, 0],
        capital: 0,
        spell_points: 0,
        alignment: Default::default(),
    }
}

/// The eleven Astrub quests whose start the reference scripts never give (spec 41 §26, T217) start from the pack's own
/// dialog table for a character who never had them: the first question of the NPC (`QE!=<quest>`) is shown, and an answer it
/// offers, straight or through the questions it opens, runs `M<quest>`. A character that has the quest, open or done, is
/// shown no start.
#[test]
fn the_dialog_table_of_the_pack_starts_the_eleven_astrub_quests_for_a_character_who_never_had_them() {
    use game_server::conditions::Facts;
    use game_server::dialogs::{Action, Dialogs};
    if real_pack().is_none() {
        return;
    }
    let table = Dialogs::parse(&pack_file("dialogos.txt")).expect("the pack's dialog table");
    // the quests that start by the table and the model of the NPC that offers each
    let npcs = [
        (3, 449),
        (5, 462),
        (9, 448),
        (10, 463),
        (11, 451),
        (13, 468),
        (14, 467),
        (24, 454),
        (128, 732),
        (131, 747),
        (151, 810),
    ];
    let starts = |model: u32, facts: &Facts| {
        let mut found = std::collections::BTreeSet::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut next = vec![table.start(model).expect("the NPC has a first question")];
        while let Some(question) = next.pop() {
            let Some(shown) = table.shown(question, facts) else { continue };
            if !seen.insert(shown) {
                continue;
            }
            for answer in table.question(shown).map(|q| q.answers.clone()).unwrap_or_default() {
                for action in table.actions(answer) {
                    match action {
                        Action::StartQuest(quest) => {
                            found.insert(*quest);
                        }
                        Action::Ask(question) => next.push(*question),
                        _ => {}
                    }
                }
            }
        }
        found
    };
    let fresh = Facts { level: 30, ..Facts::default() };
    for (quest, model) in npcs {
        assert!(starts(model, &fresh).contains(&quest), "the table of NPC {model} starts quest {quest}");
        let open = Facts { quests_open: vec![quest], ..fresh.clone() };
        let done = Facts { quests_done: vec![quest], ..fresh.clone() };
        assert!(!starts(model, &open).contains(&quest), "quest {quest} in progress is not offered again");
        assert!(!starts(model, &done).contains(&quest), "quest {quest} finished is not offered again");
    }
}

/// A session on the real server state (`real_server`). The character is level `level`, stands on cell 262 of Astrub
/// 7411 with 500 kamas and has learned the zaaps `known`; `extra` runs on the server state before it listens. Returns the
/// game connection, the character, the store and the folder, or None without the pack.
/// Quest 53 played by the character of level 30 that the climb of the party saved (spec 50, T215), on a copy of the saved
/// state and with **no stand-in at all**: no rule written here, nothing in the bag, no console, no level, no life written.
/// The first member walks the real exits to NPC 477 on 7551 and starts the quest by the real answer 1610 of the real
/// question 1852 (`M53`, a question with no condition); the real fixed group of eight monsters 480 of 7552 (the reference's
/// `staticGroups`) falls to its own spells and marks the defeat (step 147, 10 XP); the next talk to 477 marks the talk
/// objective, pays step 148 (40 XP, 30 kamas) and ends the quest.
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_level_30_character_plays_quest_53_in_astrub_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some(mut party) = party_from_state_file_with("astrub53", PARTY_DUNGEON_LEVEL, &party_state_path(), |game| {
        set_rules(game, "");
        let fixed = pack_file("grupos-fixos.txt");
        let line = fixed.lines().find(|l| l.starts_with("7552:")).expect("the fixed group of 7552");
        monsters_with_fixed(game, &format!("{line}\n"), &[]);
    }) else {
        return;
    };
    assert!(
        party.grind.levels.level_for(party.xp[0]) >= PARTY_DUNGEON_LEVEL,
        "the character is level 30 by its experience"
    );
    let (at, cell) = (party.map, party.cells[0]);
    let (game, id) = &mut party.members[0];
    let id = *id;
    let cell = walk_real_maps(game, &pack, id, at, cell, &[7551]);
    let npc = real_actor(7551, 477);

    // the answer 1610 starts the quest (054) and shows 1854
    game.seen.clear();
    start_by_answers_to(game, npc, &[(1852, 1610)]);
    let text = quest_steps_text(game, 53);
    assert!(text.starts_with("53;0;0|147|307,0|"), "53 starts on step 147: {text}");

    // the fixed group of 7552 falls to the character alone: the defeat is marked and the step pays 10 XP
    let arrival = walk_real_maps(game, &pack, id, 7551, cell, &[7552]);
    let (_, group) = *monster_groups(&game.seen).first().expect("the fixed group of 7552");
    let (landed, _, outcome) =
        fight_group(game, &real_grid(&pack, 7552), id, arrival, group, 7552, Duration::from_secs(120));
    assert!(outcome.ended && outcome.alive && outcome.foes_down, "the group of eight is beaten");
    for (code, params) in [("055", "53"), ("08", "10")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    let text = quest_steps_text(game, 53);
    assert!(text.starts_with("53;0;0|148|308,0|"), "the defeat moves the quest on: {text}");

    // back at 477 the talk marks the talk objective, pays 40 XP and 30 kamas and ends it
    let _ = walk_real_maps(game, &pack, id, 7552, landed.expect("my cell"), &[7551]);
    let seen = quest_listen_to(game, npc, 1852);
    for (code, params) in [("055", "53"), ("056", "53"), ("08", "40"), ("045", "30")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    assert!(text_finished(game, 53), "53 is finished");
}

fn real_astrub_session(
    name: &str,
    known: &[u32],
    level: u32,
    extra: impl FnOnce(&mut GameShared),
) -> Option<(Connection, CharacterId, Arc<Store>, std::path::PathBuf)> {
    let players = store::Players {
        characters: vec![real_character(1, ACCOUNT, NAME, level, (7411, 262), 500)],
        zaaps: if known.is_empty() { Vec::new() } else { vec![(1, known.to_vec())] },
        ..store::Players::default()
    };
    let (login_address, game_port, store, dir) =
        real_server(name, players, &format!("{ACCOUNT}:{PASSWORD}:Tester\n"), extra)?;
    let (mut game, list) = open_game(&login_address, game_port);
    let id = list[0].id;
    select(&mut game, id);
    assert_eq!(enter_map(&mut game, id), (7411, Some(262)));
    Some((game, id, store, dir))
}

/// `real_astrub_session` for a character built as a player builds one: born at level 1 in the administration group, raised
/// to `level` by the console `LEVEL` and given its characteristic points and spell points through the session
/// (`grow_character`). The session clock is kept for `farm_item` and `rest`.
fn real_leveled_session(
    name: &str,
    level: u32,
    extra: impl FnOnce(&mut GameShared),
) -> Option<(Connection, CharacterId, Arc<Store>, std::path::PathBuf)> {
    LEVELED.set(true);
    let made = real_astrub_session(name, &[], 1, |game| {
        SESSION_CLOCK.with(|c| *c.borrow_mut() = Some(game.clock.clone()));
        extra(game);
    });
    LEVELED.set(false);
    let (mut game, id, store, dir) = made?;
    grow_character(&mut game, level);
    Some((game, id, store, dir))
}

/// Walks the real map changes `route` (map, exit cell, destination, arrival cell) one after the other over the real grid of
/// each map, starting from `cell` on the map of the first step; checks the arrival cell the server gives against the table
/// and returns it.
fn walk_real_route(
    game: &mut Connection,
    pack: &Path,
    id: CharacterId,
    mut cell: i32,
    route: &[(u32, i32, u32, i32)],
) -> i32 {
    for &(map, exit_cell, to, arrival) in route {
        walk(game, &real_grid(pack, map), id, cell, exit_cell);
        cell = arrive(game, id, to).expect("my cell");
        assert_eq!(cell, arrival, "the arrival cell of the real exit {map}:{exit_cell} -> {to}");
    }
    cell
}

/// A real map change: map, exit cell, destination, arrival cell.
type Hop = (u32, i32, u32, i32);

/// The shortest chain of real map changes (`saidas.txt`) the character can walk from `cell` of `from` to the map `to`:
/// unlike `pack_route` it looks at the real grids, so an exit cell the character cannot reach from where it stands (a map cut
/// in two, as 2056 and 2060, whose halves meet through other maps or a same-map exit) is left out. Empty when `from == to`.
fn real_route(pack: &Path, from: u32, cell: i32, to: u32) -> Vec<Hop> {
    real_route_avoiding(pack, from, cell, to, &std::collections::BTreeSet::new())
        .unwrap_or_else(|| panic!("no walkable real route from {from} to {to}"))
}

/// `real_route` that leaves out the exits `shut` (map, exit cell); None when no route is left.
fn real_route_avoiding(
    pack: &Path,
    from: u32,
    cell: i32,
    to: u32,
    shut: &std::collections::BTreeSet<(u32, i32)>,
) -> Option<Vec<Hop>> {
    let mut edges: BTreeMap<u32, Vec<(i32, u32, i32)>> = BTreeMap::new();
    for line in pack_file("saidas.txt").lines().filter(|l| !l.starts_with('#')) {
        let Some((start, end)) = line.split_once('>') else { continue };
        let (Some((map, exit)), Some((dest, arrival))) =
            (start.split_once(':'), end.split(' ').next().and_then(|e| e.split_once(':')))
        else {
            continue;
        };
        if let (Ok(map), Ok(exit), Ok(dest), Ok(arrival)) = (map.parse(), exit.parse(), dest.parse(), arrival.parse()) {
            edges.entry(map).or_default().push((exit, dest, arrival));
        }
    }
    let mut grids: BTreeMap<u32, retro_game::grid::Grid> = BTreeMap::new();
    let mut before: BTreeMap<(u32, i32), ((u32, i32), Hop)> = BTreeMap::new();
    let mut queue = std::collections::VecDeque::from([(from, cell)]);
    let mut found = (from == to).then_some((from, cell));
    while found.is_none() {
        let (map, at) = queue.pop_front()?;
        for &(exit, dest, arrival) in edges.get(&map).into_iter().flatten() {
            if shut.contains(&(map, exit)) || before.contains_key(&(dest, arrival)) || (dest, arrival) == (from, cell) {
                continue;
            }
            let grid = grids.entry(map).or_insert_with(|| real_grid(pack, map));
            if find_path(grid, at, exit, &PathOptions::default()).is_none() {
                continue;
            }
            before.insert((dest, arrival), ((map, at), (map, exit, dest, arrival)));
            if dest == to {
                found = Some((dest, arrival));
                break;
            }
            queue.push_back((dest, arrival));
        }
    }
    let mut route = Vec::new();
    let mut state = found.unwrap();
    while state != (from, cell) {
        let Some(&(prev, hop)) = before.get(&state) else { break };
        route.push(hop);
        state = prev;
    }
    route.reverse();
    Some(route)
}

/// The destination maps of `route`, in order.
fn destinations(route: &[(u32, i32, u32, i32)]) -> Vec<u32> {
    route.iter().map(|h| h.2).collect()
}

/// Walks to each map of `maps` in turn by the real route over the real grids (`real_route`), starting on `map` at `cell`;
/// returns the arrival cell on the last one.
fn walk_real_maps(
    game: &mut Connection,
    pack: &Path,
    id: CharacterId,
    mut map: u32,
    mut cell: i32,
    maps: &[u32],
) -> i32 {
    for &to in maps {
        cell = walk_real_route(game, pack, id, cell, &real_route(pack, map, cell, to));
        map = to;
    }
    cell
}

/// The cell of the zaap object (graphic 7000) on the real map 7411: it stands next to the zaap cell 311 of the table, which
/// is where the character is taken and saved. The synthetic maps of the other tests put the object on cell 311.
const REAL_ZAAP_OBJECT: u16 = 297;

/// Uses the zaap object standing on `cell` with `skill`.
fn use_zaap_object_at(game: &mut Connection, cell: u16, skill: u32) {
    game.send(&[C::UseSkill { cell: CellId(cell), skill }]).unwrap();
}

/// The zaap of Astrub over sockets (spec 41 section 24) on the real pack (`real_astrub_session`: real grids and zaap table;
/// the object stands on cell 297 of 7411, the zaap cell is 311; 9454 has its zaap cell 268, three steps east and fourteen
/// south). The Astrub zaap list: the save point is stored on the zaap, the list shows the known zaaps with the price, and the
/// trip to 9454 takes its 140 kamas (ten for each step of the coordinates less one), changes the map and is stored.
#[test]
fn newborn_uses_the_astrub_zaap_to_travel_over_sockets() {
    let Some((mut game, id, store, dir)) = real_astrub_session("trip", &[9454], 5, |_| {}) else { return };
    // the zaap saves the point (skill 44)
    use_zaap_object_at(&mut game, REAL_ZAAP_OBJECT, 44);
    game.wait_for("Im06", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "06")).unwrap();
    // the zaap opens the list (skill 114): 7411 is learned, the list starts with the save map
    use_zaap_object_at(&mut game, REAL_ZAAP_OBJECT, 114);
    game.wait_for("Im024", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "024")).unwrap();
    let list = match game.wait_for("WC", TIMEOUT, |m| matches!(m, S::ZaapList(_))).unwrap() {
        S::ZaapList(text) => text,
        other => unreachable!("{other:?}"),
    };
    assert_eq!(list, "7411|9454;140|7411;0", "{list}");
    game.send(&[C::ZaapUse(9454)]).unwrap();
    let changed = game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    assert!(matches!(changed, S::MapData { map: m, .. } if m.0 == 9454), "{changed:?}");
    game.wait_for("WV", TIMEOUT, |m| matches!(m, S::ZaapClosed)).unwrap();
    assert_eq!(read_content(&mut game, id), Some(268), "the zaap cell of the destination");
    let kept = game_server::persist::load(store).unwrap();
    let row = kept.characters.get(id).expect("the character is stored");
    assert_eq!(row.kamas, 360, "140 kamas were taken");
    assert_eq!(row.save_point, Some((7411, 311)), "the point saved on the zaap of Astrub");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A trip to a zaap the character has not learned is refused: the list is closed, the kamas and the map stay.
#[test]
fn newborn_cannot_travel_to_an_unknown_zaap_over_sockets() {
    let Some((mut game, id, store, dir)) = real_astrub_session("refused", &[], 5, |_| {}) else { return };
    use_zaap_object_at(&mut game, REAL_ZAAP_OBJECT, 114);
    game.wait_for("WC", TIMEOUT, |m| matches!(m, S::ZaapList(_))).unwrap();
    game.send(&[C::ZaapUse(9454)]).unwrap();
    game.wait_for("WV", TIMEOUT, |m| matches!(m, S::ZaapClosed)).unwrap();
    // still on the map: the object answers again
    game.seen.clear();
    use_zaap_object_at(&mut game, REAL_ZAAP_OBJECT, 114);
    game.wait_for("WC", TIMEOUT, |m| matches!(m, S::ZaapList(_))).unwrap();
    assert!(!game.seen.iter().any(|m| matches!(m, S::MapData { .. })), "no map change: {:?}", game.seen);
    let kept = game_server::persist::load(store).unwrap();
    assert_eq!(kept.characters.get(id).expect("stored").kamas, 500);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real map changes around the Astrub zaap map used by the Astrub quest tests (`saidas.txt`, line numbers are those of
/// the table: map, exit cell, destination, arrival cell).
const ASTRUB_EXITS: [(u32, i32, u32, i32); 9] = [
    (7411, 247, 7395, 245),
    (7411, 456, 7412, 36),
    (7412, 22, 7411, 442),
    (7395, 21, 7394, 442),
    (7395, 456, 7396, 36),
    (7394, 456, 7395, 36),
    (7396, 457, 7397, 37),
    (7397, 22, 7396, 443),
    (7396, 21, 7395, 441),
];

/// The real exits of `ASTRUB_EXITS` that take the character through the maps `maps` one after the other.
fn astrub_route(maps: &[u32]) -> Vec<(u32, i32, u32, i32)> {
    maps.windows(2).map(|w| *ASTRUB_EXITS.iter().find(|e| e.0 == w[0] && e.2 == w[1]).expect("a real exit")).collect()
}

/// The actor number the session gives the NPC of `model` standing on `map` (`npcs.txt`: the NPCs of a map are -1, -2, ... in
/// the order of the file).
fn real_actor(map: u32, model: u32) -> i64 {
    let prefix = format!("{map}:");
    let found = pack_file("npcs.txt")
        .lines()
        .filter(|l| l.starts_with(&prefix))
        .position(|l| l.split(':').nth(3).and_then(|m| m.parse::<u32>().ok()) == Some(model))
        .unwrap_or_else(|| panic!("NPC {model} stands on map {map}"));
    -(found as i64) - 1
}

/// The quest steps text (`QS`) of `quest`.
fn quest_steps_text(game: &mut Connection, quest: u32) -> String {
    game.send(&[C::QuestSteps(quest)]).unwrap();
    let S::QuestStatus(status) = game.wait_for("QS", TIMEOUT, |m| matches!(m, S::QuestStatus(_))).unwrap() else {
        unreachable!()
    };
    status.write()
}

/// `quest_listen` for the NPC `actor` of the map (the real map 7394 has two NPCs: 503 is -1, 448 is -2).
fn quest_listen_to(game: &mut Connection, actor: i64, question: u32) -> Vec<S> {
    game.seen.clear();
    listen(game, actor, question);
    game.send(&[C::QuestList]).unwrap();
    game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap();
    game.seen.clone()
}

fn notice(code: &str, params: &str) -> S {
    S::Info { code: code.into(), params: Some(params.into()) }
}

/// Quest 9 over real sockets (`missoes.txt`, `dialogos.txt`): the character walks the real exits 7411 -> 7395 -> 7394 to
/// NPC 448 (cell 337). The pack starts the quest there: the first question 1840 offers the answer 1746, whose dialog
/// action `M9+P2069` starts it (054) and shows the question 2069. Step 23 asks for item 151 at 448 (4000 XP, 50 kamas);
/// the next talk takes it (022), pays the step (055, 08, 045) and opens step 27 (items 6868 twice and 468 three times,
/// 8000 XP, 450 kamas), which the following talk takes and ends the quest (055, 056). Stand-ins (T218: the start rule is gone, the dialog table starts the quest; this text is older than that): the pack's reference
/// script for 448 only asks 1840 and 2069 and never takes the items, so the rules written here ask 1840 while the quest
/// is available (the answer 1746 is left to the dialog table), take the items while it is open and confirm the objective
/// of step 23, which moves the quest to step 27; the question table
/// condition of 1840 (`QE!=9`) is not used, as it does not hold for a character who never had the quest. The session is the real one
/// (`real_astrub_session`: every grid, NPC row, dialog and item of the pack; map 7394 has two NPCs, so 448 is the actor -2);
/// the items are in the bag from the start.
#[test]
fn character_plays_quest_9_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest9", &[], 5, |game| {
        // the NPC (448 on 7394 cell 337), the dialogs, the items and the quest are the real ones of the pack; only the
        // script rules are the stand-ins described above
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "448|step:9:23|0|bring:9;obj:9:50;ask:2069;else;ask:2069\n448|step:9:27|0|bring:9;ask:2069;else;ask:2069\n\
             448|done:9|0|ask:2069\n",
        )
        .unwrap();
        for (model, count) in [(151, 1), (6868, 2), (468, 3)] {
            game.inventories.lock().unwrap().give(NAME, model, count, "");
        }
    }) else {
        return;
    };
    // the real exits over the real grids: 7411 -> 7395 -> 7394, then the NPC stands on cell 337 of 7394
    let route: Vec<_> =
        ASTRUB_EXITS.iter().copied().filter(|e| (e.0, e.2) == (7411, 7395) || (e.0, e.2) == (7395, 7394)).collect();
    let cell = walk_real_route(&mut game, &pack, id, 262, &route);
    assert_eq!(cell, 442, "the real arrival cell on 7394");

    // the answer 1746 starts the quest (054) and shows 2069
    game.seen.clear();
    game.send(&[C::DialogStart(-2)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 1840, .. }), "{asked:?}");
    game.send(&[C::DialogAnswer { question: 1840, answer: 1746 }]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 2069, .. }), "{asked:?}");
    game.send(&[C::DialogEnd]).unwrap();
    assert!(game.seen.contains(&notice("054", "9")), "{:?}", game.seen);
    let text = quest_steps_text(&mut game, 9);
    assert!(text.starts_with("9;0;0|23|50,0|"), "9 starts on step 23: {text}");

    // the second talk takes item 151 (022), pays step 23 (055, 08, 045) and opens step 27
    let seen = quest_listen_to(&mut game, -2, 2069);
    for (code, params) in [("022", "1~151"), ("055", "9"), ("08", "4000"), ("045", "50")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let text = quest_steps_text(&mut game, 9);
    assert!(text.starts_with("9;0;0|27|57,0;58,0|"), "step 27 is open: {text}");

    // the third talk takes 6868 x2 and 468 x3 and ends the quest (055, 056)
    let seen = quest_listen_to(&mut game, -2, 2069);
    for (code, params) in
        [("022", "2~6868"), ("022", "3~468"), ("055", "9"), ("056", "9"), ("08", "8000"), ("045", "450")]
    {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    assert!(text_finished(&mut game, 9), "9 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whether the quest list shows `quest` as finished.
fn text_finished(game: &mut Connection, quest: u32) -> bool {
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    list.iter().any(|q| q.id == quest && q.finished)
}

/// Quest 147 over real sockets (`missoes.txt`): NPC 807 (cell 216 of 7412, one real exit south of the zaap map; first
/// question 3330) wants twenty of item 593 (objective 551) and a talk (552); the step 263 pays 7500 XP and 4000 kamas
/// and ends the quest. Stand-ins: the pack names no giver and no dialog action starts it, so the rules written here start
/// it on the first talk and take the items on the second. The session is the real one (`real_astrub_session`: the real
/// grids, NPC row, dialog and item); the items are in the bag.
#[test]
fn character_plays_quest_147_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest147", &[], 5, |game| {
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "807|avail:147|0|quest:147;ask:3330\n807|open:147|0|bring:147;ask:3330;else;ask:3330\n807|-|0|ask:3330\n",
        )
        .unwrap();
        game.inventories.lock().unwrap().give(NAME, 593, 20, "");
    }) else {
        return;
    };
    walk_real_route(&mut game, &pack, id, 262, &astrub_route(&[7411, 7412]));
    let npc = real_actor(7412, 807);

    let seen = quest_listen_to(&mut game, npc, 3330);
    assert!(seen.contains(&notice("054", "147")), "{seen:?}");
    assert_eq!(quest_steps_text(&mut game, 147), "147;0;0|263|551,0;552,1||", "147 starts with the talk marked");

    let seen = quest_listen_to(&mut game, npc, 3330);
    for (code, params) in [("022", "20~593"), ("055", "147"), ("056", "147"), ("08", "7500"), ("045", "4000")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    assert!(text_finished(&mut game, 147), "147 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 12 over real sockets (`missoes.txt`): three steps (38, 39, 40), each with item 6850 for NPC 449 (cell 385 of
/// 7396; first question 1841) and a talk to NPC 487 (cell 401 of 7397; question 2001), no reward. The character walks the
/// real exits 7411 -> 7395 -> 7396 -> 7397 and between the two maps: the first talk to 449 starts the quest, then each
/// round is a talk to 487 (marks the talk objective) and a talk to 449 (takes one item and moves the quest on); the
/// last round ends it (055, 056). Stand-ins: the pack names no giver and no dialog action starts it, so the rules
/// written here start it on the first talk to 449, take the item on the later ones and confirm the bring objective that
/// moves the quest on to the next step; the talk to 487 comes before each delivery. The session is the real one
/// (`real_astrub_session`: real grids, NPC rows, dialogs and item); the three items are in the bag.
#[test]
fn character_plays_quest_12_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest12", &[], 5, |game| {
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "449|avail:12|0|quest:12;ask:1841\n449|step:12:38|0|bring:12;obj:12:70;ask:1841;else;ask:1841\n\
             449|step:12:39|0|bring:12;obj:12:276;ask:1841;else;ask:1841\n\
             449|step:12:40|0|bring:12;ask:1841;else;ask:1841\n449|-|0|ask:1841\n487|-|0|ask:2001\n",
        )
        .unwrap();
        game.inventories.lock().unwrap().give(NAME, 6850, 3, "");
    }) else {
        return;
    };
    let mut cell = walk_real_route(&mut game, &pack, id, 262, &astrub_route(&[7411, 7395, 7396]));
    let (giver, other) = (real_actor(7396, 449), real_actor(7397, 487));

    let seen = quest_listen_to(&mut game, giver, 1841);
    assert!(seen.contains(&notice("054", "12")), "{seen:?}");
    assert_eq!(quest_steps_text(&mut game, 12), "12;0;0|38|70,0;278,0||39", "12 starts on step 38");

    for round in 0..3 {
        cell = walk_real_route(&mut game, &pack, id, cell, &astrub_route(&[7396, 7397]));
        let seen = quest_listen_to(&mut game, other, 2001);
        assert!(!seen.contains(&notice("056", "12")), "round {round}: {seen:?}");
        cell = walk_real_route(&mut game, &pack, id, cell, &astrub_route(&[7397, 7396]));
        let seen = quest_listen_to(&mut game, giver, 1841);
        assert!(seen.contains(&notice("022", "1~6850")), "round {round}: {seen:?}");
        assert!(seen.contains(&notice("055", "12")), "round {round}: {seen:?}");
        assert_eq!(seen.contains(&notice("056", "12")), round == 2, "round {round}: {seen:?}");
    }
    assert!(text_finished(&mut game, 12), "12 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real map changes from the Astrub zaap map to NPC 451 on 7424 and on to the bandit camp 7386 (`saidas.txt`).
const ROUTE_TO_KRY: [(u32, i32, u32, i32); 12] = [
    (7411, 22, 7410, 458),
    (7410, 21, 7409, 441),
    (7409, 25, 7408, 446),
    (7408, 347, 7424, 378),
    (7424, 23, 7423, 444),
    (7423, 21, 7422, 442),
    (7422, 24, 7421, 445),
    (7421, 21, 7420, 441),
    (7420, 22, 7419, 442),
    (7419, 160, 7403, 187),
    (7403, 218, 7387, 245),
    (7387, 21, 7386, 442),
];

/// Quest 11 over real sockets, with the discover objective the pack gives only as a text (spec 41 section 26 stand-in
/// table): the character walks the real exits to 7424, where NPC 451 (cell 205) starts the quest by the real dialog
/// answer 1856 (`M11`, question 1910), hands over item 6852 (objective 71) and walks the real exits on to 7386, the
/// only map of the sub-area named by objective 192 (the bandit camp): `GDM`, `Im055` for the quest and the 2000 XP of
/// step 31. Stand-ins (T218: the start rule is gone, the dialog table starts the quest; this text is older than that): the pack's script for 451 is not read, so the rules written here ask 1910 while the quest is
/// available, take the item while step 31 is open and ask 2239 otherwise. The grids are synthetic.
#[test]
fn character_discovers_the_bandit_camp_of_quest_11_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest11", &[], 5, |game| {
        game.dialogs.scripts =
            game_server::scripts::Scripts::parse("451|step:11:31|0|bring:11;obj:11:71;ask:2239;else;ask:2239\n")
                .unwrap();
        game.inventories.lock().unwrap().give(NAME, 6852, 1, "");
    }) else {
        return;
    };
    let mut cell = walk_real_route(&mut game, &pack, id, 262, &ROUTE_TO_KRY[..4]);
    assert_eq!(cell, 378);

    // the real answer 1856 starts the quest (054)
    game.seen.clear();
    game.send(&[C::DialogStart(real_actor(7424, 451))]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 1910, .. }), "{asked:?}");
    game.send(&[C::DialogAnswer { question: 1910, answer: 1856 }]).unwrap();
    game.wait_for("Im054", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "054")).unwrap();
    game.send(&[C::DialogEnd]).unwrap();
    let text = quest_steps_text(&mut game, 11);
    assert!(text.starts_with("11;0;0|31|71,0;192,0|"), "11 starts on step 31: {text}");

    // the next talk takes item 6852 (022) and marks objective 71 (055)
    let seen = quest_listen_to(&mut game, real_actor(7424, 451), 2239);
    for (code, params) in [("022", "1~6852"), ("055", "11")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let text = quest_steps_text(&mut game, 11);
    assert!(text.starts_with("11;0;0|31|71,1;192,0|"), "only the delivery is done: {text}");

    // the real exits lead to the bandit camp, which marks objective 192 and pays step 31
    game.seen.clear();
    for (step, &(_, _, to, _)) in ROUTE_TO_KRY[4..].iter().enumerate() {
        cell = walk_real_route(&mut game, &pack, id, cell, &[ROUTE_TO_KRY[4 + step]]);
        let marked = game.seen.contains(&notice("055", "11"));
        assert_eq!(marked, to == 7386, "map {to}: {:?}", game.seen);
    }
    assert!(game.seen.contains(&notice("08", "2000")), "{:?}", game.seen);
    let text = quest_steps_text(&mut game, 11);
    assert!(text.starts_with("11;0;0|33|193,0|"), "the arrival ends step 31 and moves the quest on at once: {text}");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real map changes of the tour of quest 131 from the Astrub zaap map (`saidas.txt`): to NPC 747 on 7363 (3), on to
/// the north gate of the castle 9459 (10), the castle basement (6), the port of sub-area 1 183 (9), its prison (7) and
/// back to 7363 (29).
const ROUTE_TOUR: [(u32, i32, u32, i32); 64] = [
    (7411, 247, 7395, 245),
    (7395, 247, 7379, 274),
    (7379, 276, 7363, 274),
    (7363, 289, 7379, 291),
    (7379, 289, 7395, 262),
    (7395, 260, 7411, 262),
    (7411, 376, 7427, 363),
    (7427, 231, 7443, 233),
    (7443, 184, 2060, 184),
    (2060, 376, 7767, 349),
    (7767, 318, 7801, 291),
    (7801, 231, 7804, 204),
    (7804, 453, 9459, 31),
    (9459, 16, 7804, 439),
    (7804, 231, 7805, 204),
    (7805, 231, 7807, 204),
    (7807, 231, 7777, 233),
    (7777, 329, 7780, 47),
    (7780, 276, 9636, 332),
    (9636, 347, 7780, 262),
    (7780, 429, 7781, 50),
    (7781, 457, 7782, 65),
    (7782, 327, 164, 109),
    (164, 434, 765, 393),
    (765, 455, 763, 36),
    (763, 144, 166, 262),
    (166, 456, 167, 36),
    (167, 457, 183, 37),
    (183, 23, 167, 442),
    (167, 22, 166, 441),
    (166, 25, 761, 445),
    (761, 144, 1040, 407),
    (1040, 57, 1041, 407),
    (1041, 57, 1042, 407),
    (1042, 239, 1048, 409),
    (1048, 225, 1002, 429),
    (1002, 444, 1041, 100),
    (1041, 421, 1040, 71),
    (1040, 421, 761, 158),
    (761, 460, 166, 40),
    (166, 276, 763, 129),
    (763, 21, 765, 440),
    (765, 18, 9468, 439),
    (9468, 247, 9466, 100),
    (9466, 16, 9467, 438),
    (9467, 276, 9464, 274),
    (9464, 20, 9465, 442),
    (9465, 334, 9462, 361),
    (9462, 450, 9459, 419),
    (9459, 16, 7804, 439),
    (7804, 22, 7799, 443),
    (7799, 19, 7763, 440),
    (7763, 35, 7762, 426),
    (7762, 36, 7761, 427),
    (7761, 21, 7417, 441),
    (7417, 21, 7416, 440),
    (7416, 16, 7415, 408),
    (7415, 22, 7414, 443),
    (7414, 36, 7413, 441),
    (7413, 21, 7412, 440),
    (7412, 22, 7411, 442),
    (7411, 247, 7395, 245),
    (7395, 247, 7379, 274),
    (7379, 276, 7363, 274),
];

/// The real map changes of quest 128 from the Astrub zaap map: to NPC 732 on 8534 (8), on to the temple of class 5 50
/// (16), back to 8534 (16) and to NPC 733 on 8601 (10).
const ROUTE_STATUE: [(u32, i32, u32, i32); 50] = [
    (7411, 376, 7427, 363),
    (7427, 231, 7443, 233),
    (7443, 184, 2060, 184),
    (2060, 27, 2056, 447),
    (2056, 173, 7766, 146),
    (7766, 36, 7765, 427),
    (7765, 23, 7811, 444),
    (7811, 22, 8534, 442),
    (8534, 231, 8536, 204),
    (8536, 347, 7761, 378),
    (7761, 442, 7762, 51),
    (7762, 441, 7763, 50),
    (7763, 454, 7799, 34),
    (7799, 457, 7804, 36),
    (7804, 453, 9459, 31),
    (9459, 460, 9458, 40),
    (9458, 457, 9457, 38),
    (9457, 455, 9456, 34),
    (9456, 460, 220, 37),
    (220, 363, 9452, 390),
    (9452, 461, 45, 41),
    (45, 454, 48, 49),
    (48, 454, 49, 33),
    (49, 461, 50, 41),
    (50, 26, 49, 447),
    (49, 19, 48, 440),
    (48, 20, 45, 440),
    (45, 26, 9452, 447),
    (9452, 376, 220, 349),
    (220, 22, 9456, 445),
    (9456, 20, 9457, 440),
    (9457, 23, 9458, 443),
    (9458, 25, 9459, 446),
    (9459, 16, 7804, 439),
    (7804, 22, 7799, 443),
    (7799, 19, 7763, 440),
    (7763, 35, 7762, 426),
    (7762, 36, 7761, 427),
    (7761, 363, 8536, 361),
    (8536, 218, 8534, 245),
    (8534, 231, 8536, 204),
    (8536, 347, 7761, 378),
    (7761, 318, 7771, 320),
    (7771, 260, 7772, 262),
    (7772, 260, 7809, 233),
    (7809, 260, 8599, 204),
    (8599, 457, 8598, 37),
    (8598, 457, 8597, 37),
    (8597, 457, 8602, 37),
    (8602, 457, 8601, 36),
];

/// The lines of `grupos-mapas.txt` of these maps.
fn pack_group_lines(maps: &[u32]) -> String {
    pack_file("grupos-mapas.txt")
        .lines()
        .filter(|l| maps.iter().any(|m| l.starts_with(&format!("{m}:"))))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// The lines of `grupos-mapas.txt` of these maps with a stand-in on the draw: only the candidates of the `keep` monsters
/// (all when empty) and the group size from `min` to `max`. The real draw gives 1 to 8 monsters from every candidate of
/// the map, which seldom holds the group a quest asks or one a test character can beat; the rest of the line is the pack's.
fn pack_group_lines_with(maps: &[u32], keep: &[u32], (min, max): (i32, i32)) -> String {
    pack_file("grupos-mapas.txt")
        .lines()
        .filter(|l| maps.iter().any(|m| l.starts_with(&format!("{m}:"))))
        .map(|l| {
            let mut fields: Vec<String> = l.split(':').map(str::to_string).collect();
            fields[2] = min.to_string();
            fields[4] = max.to_string();
            if !keep.is_empty() {
                fields[5] = fields[5]
                    .split('|')
                    .filter(|c| {
                        c.split(',').next().and_then(|m| m.parse::<u32>().ok()).is_some_and(|m| keep.contains(&m))
                    })
                    .collect::<Vec<_>>()
                    .join("|");
            }
            format!("{}\n", fields.join(":"))
        })
        .collect()
}

/// The data pack of the environment, `servidor` file `file`.
fn pack_file(file: &str) -> String {
    let root = std::env::var_os("DOFUS_RETRO_DADOS").expect("DOFUS_RETRO_DADOS");
    std::fs::read_to_string(Path::new(&root).join("servidor").join(file)).expect(file)
}

/// The rules of the pack (`roteiros-npc.txt`) of these NPC models, in the file order.
fn pack_rules(models: &[u32]) -> String {
    pack_file("roteiros-npc.txt")
        .lines()
        .filter(|l| l.split('|').next().and_then(|m| m.parse::<u32>().ok()).is_some_and(|m| models.contains(&m)))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// Quest 131 over real sockets, with the discover objectives the pack gives only as a text (spec 41 section 26): the
/// character walks the real exits to NPC 747 on 7363, whose real answer 2688 starts the quest (`M131`, question 3044);
/// the tour (459 and 464 by the world coordinates the pack gives, 460 and 462 in the castle, 463 in its basement, 465 in
/// the prison and 466 in the port of sub-area 1 by the stand-in table) walks 60 real map changes and back to 747, whose
/// talk (467) pays step 222: 7000 XP and 50 kamas, and ends the quest. Stand-ins (T218: the start rule is gone, the dialog table starts the quest; this text is older than that): the rules written here ask 3044 while
/// the quest is available and 3047 otherwise; the grids are synthetic.
#[test]
fn character_tours_the_castle_of_quest_131_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest131", &[], 5, |game| {
        game.dialogs.scripts = game_server::scripts::Scripts::parse("").unwrap();
    }) else {
        return;
    };
    let cell = walk_real_route(&mut game, &pack, id, 262, &ROUTE_TOUR[..3]);

    // the real answer 2688 starts the quest (054)
    game.seen.clear();
    game.send(&[C::DialogStart(real_actor(7363, 747))]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 3044, .. }), "{asked:?}");
    game.send(&[C::DialogAnswer { question: 3044, answer: 2688 }]).unwrap();
    game.wait_for("Im054", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "054")).unwrap();
    game.send(&[C::DialogEnd]).unwrap();
    let text = quest_steps_text(&mut game, 131);
    assert!(text.starts_with("131;0;0|222|459,0;460,0;462,0;463,0;464,0;465,0;466,0;467,0|"), "{text}");

    // the tour marks the seven discover objectives and nothing is paid before the last talk
    game.seen.clear();
    let cell = walk_real_maps(&mut game, &pack, id, 7363, cell, &destinations(&ROUTE_TOUR[3..61]));
    let text = quest_steps_text(&mut game, 131);
    assert!(text.starts_with("131;0;0|222|459,1;460,1;462,1;463,1;464,1;465,1;466,1;467,0|"), "{text}");
    assert!(!game.seen.contains(&notice("08", "7000")), "{:?}", game.seen);
    let _ = walk_real_maps(&mut game, &pack, id, 7411, cell, &[7395, 7379, 7363]);

    // the talk with 747 marks the last objective and pays the step, which ends the quest
    let seen = quest_listen_to(&mut game, real_actor(7363, 747), 3047);
    for (code, params) in [("055", "131"), ("056", "131"), ("08", "7000"), ("045", "50")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    assert!(text_finished(&mut game, 131), "131 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 128 over real sockets (spec 41 section 26 stand-in for objective 454): NPC 732 on 8534 starts it by the real
/// answers 2662 (question 3016) and 2663 (`M128+P3018`); the character walks the real exits to the temple of class 5
/// (objective 454, 500 XP), back to 732 (one talk confirms 454 and marks 484, 1000 XP) and on to NPC 733 on 8601, whose talk (455) pays 1500 XP,
/// 50 kamas and item 7934 and ends it. Stand-ins (T218: the start rule is gone, the dialog table starts the quest; this text is older than that): the rules written here ask 3016 while the quest is available and 3020
/// afterwards; the grids are synthetic.
#[test]
fn character_plays_quest_128_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest128", &[], 5, |game| {
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "732|step:128:218|0|obj:128:454;ask:3020\n732|step:128:234|0|obj:128:484;ask:3020\n\
             733|-|0|ask:3034\n",
        )
        .unwrap();
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &destinations(&ROUTE_STATUE[..8]));
    let (npc_732, npc_733) = (real_actor(8534, 732), real_actor(8601, 733));

    // the answers 2662 and 2663 start the quest (054) and show 3018
    game.seen.clear();
    game.send(&[C::DialogStart(npc_732)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 3016, .. }), "{asked:?}");
    game.send(&[C::DialogAnswer { question: 3016, answer: 2662 }]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { question: 3017, .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: 3017, .. }), "{asked:?}");
    game.send(&[C::DialogAnswer { question: 3017, answer: 2663 }]).unwrap();
    game.wait_for("Im054", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "054")).unwrap();
    game.send(&[C::DialogEnd]).unwrap();
    let text = quest_steps_text(&mut game, 128);
    assert!(text.starts_with("128;0;0|218|454,0|"), "128 starts on step 218: {text}");

    // the temple of class 5 marks 454 and pays step 218 (055, 08 500)
    game.seen.clear();
    cell = walk_real_maps(&mut game, &pack, id, 8534, cell, &destinations(&ROUTE_STATUE[8..24]));
    for (code, params) in [("055", "128"), ("08", "500")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    let text = quest_steps_text(&mut game, 128);
    assert!(text.starts_with("128;0;0|234|484,0|"), "the arrival ends step 218 and opens step 234 at once: {text}");

    // back at 732 one talk marks 484 and pays step 234, which moves the quest on to step 219
    cell = walk_real_maps(&mut game, &pack, id, 50, cell, &destinations(&ROUTE_STATUE[24..40]));
    let seen = quest_listen_to(&mut game, npc_732, 3020);
    for (code, params) in [("055", "128"), ("08", "1000")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let text = quest_steps_text(&mut game, 128);
    assert!(text.starts_with("128;0;0|219|455,0|"), "step 219 is open: {text}");

    // the talk with 733 pays step 219 and ends the quest
    let _ = walk_real_maps(&mut game, &pack, id, 8534, cell, &destinations(&ROUTE_STATUE[40..]));
    let seen = quest_listen_to(&mut game, npc_733, 3034);
    for (code, params) in [("055", "128"), ("056", "128"), ("08", "1500"), ("045", "50"), ("021", "1~7934")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    assert!(text_finished(&mut game, 128), "128 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real map changes of quest 27 from the Astrub zaap map, in legs: NPC 486 on 7516 (2), NPC 459 on 7363 (5), 486 (5),
/// NPC 479 on 7361 (7), 459 (2), 479 (2), the mines of Astrub (10), NPC 462 on 7544 (12) and 459 (8).
const ROUTE_DISEASE: [(u32, i32, u32, i32); 53] = [
    (7411, 456, 7412, 36),
    (7412, 326, 7516, 280),
    (7516, 294, 7412, 340),
    (7412, 22, 7411, 442),
    (7411, 247, 7395, 245),
    (7395, 247, 7379, 274),
    (7379, 276, 7363, 274),
    (7363, 289, 7379, 291),
    (7379, 289, 7395, 262),
    (7395, 260, 7411, 262),
    (7411, 456, 7412, 36),
    (7412, 326, 7516, 280),
    (7516, 294, 7412, 340),
    (7412, 22, 7411, 442),
    (7411, 22, 7410, 458),
    (7410, 21, 7409, 441),
    (7409, 363, 7289, 419),
    (7289, 305, 7377, 390),
    (7377, 305, 7361, 245),
    (7361, 455, 7362, 36),
    (7362, 455, 7363, 35),
    (7363, 20, 7362, 440),
    (7362, 21, 7361, 441),
    (7361, 21, 7360, 441),
    (7360, 318, 7376, 320),
    (7376, 434, 7392, 378),
    (7392, 289, 7408, 291),
    (7408, 347, 7424, 378),
    (7424, 23, 7423, 444),
    (7423, 21, 7422, 442),
    (7422, 173, 7438, 146),
    (7438, 231, 7454, 262),
    (7454, 260, 7470, 262),
    (7470, 247, 7454, 274),
    (7454, 247, 7438, 245),
    (7438, 160, 7422, 187),
    (7422, 456, 7423, 35),
    (7423, 458, 7424, 37),
    (7424, 455, 7425, 35),
    (7425, 455, 7426, 35),
    (7426, 456, 7427, 36),
    (7427, 457, 7428, 48),
    (7428, 457, 7429, 36),
    (7429, 457, 7430, 37),
    (7430, 270, 7544, 337),
    (7544, 351, 7430, 284),
    (7430, 22, 7429, 443),
    (7429, 21, 7428, 443),
    (7428, 34, 7427, 442),
    (7427, 392, 7411, 405),
    (7411, 247, 7395, 245),
    (7395, 247, 7379, 274),
    (7379, 276, 7363, 274),
];

/// Quest 27 over real sockets (`missoes.txt`): six steps with no reward, bring and talk objectives for NPCs 486 (7516),
/// 479 (7361), 462 (7544) and 459, and the discover objective 159 (the bottom of the mine, spec 41 section 26 stand-in
/// table: the maps of the mines of Astrub). The character walks 53 real map changes and ends the quest (056) with the
/// last delivery to 459. Stand-ins: the pack names no giver, no dialog action starts it and NPC 459 has no map, so the
/// rules written here start it on the first talk to 486, take the items (`bring`) and confirm the bring objectives
/// that move the quest on, and NPC 459 stands on 7363 (cell 410) with an empty question; the talks are marked as the
/// pack's step asks. The grids are synthetic; the items are in the bag.
#[test]
fn character_plays_quest_27_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest27", &[], 5, |game| {
        // NPC 459 has no map in the pack: the stand-in row puts it on 7363 next to NPC 747
        let rows = pack_file("npcs.txt") + "7363:410:1:459:30:100:0:3a5dc3:-1:f0da0e:,,,,:4\n";
        game.npcs = game_server::npcs::Npcs::parse(&rows).unwrap();
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "486|avail:27|0|quest:27;ask:2030\n486|step:27:77|0|bring:27;obj:27:149;ask:2030;else;ask:2030\n486|-|0|ask:2030\n\
             479|step:27:82|0|bring:27;obj:27:152;obj:27:153;obj:27:154;ask:2248;else;obj:27:154;ask:2248\n479|-|0|ask:2248\n\
             462|step:27:83|0|bring:27;obj:27:160;ask:1918;else;ask:1918\n462|-|0|ask:1918\n\
             459|step:27:84|0|bring:27;obj:27:157;ask:3015;else;ask:3015\n\
             459|step:27:85|0|bring:27;obj:27:156;ask:3015;else;ask:3015\n\
             459|step:27:86|0|bring:27;obj:27:161;ask:3015;else;ask:3015\n459|-|0|ask:3015\n",
        )
        .unwrap();
        for (model, count) in [(6820, 1), (6823, 1), (377, 5), (2662, 1), (385, 1), (6822, 1), (6824, 1), (6826, 1)] {
            game.inventories.lock().unwrap().give(NAME, model, count, "");
        }
    }) else {
        return;
    };
    let mut cell = walk_real_route(&mut game, &pack, id, 262, &ROUTE_DISEASE[..2]);
    // the stand-in 459 comes after the real NPC 747 of 7363
    let (n486, n479, n462, n459) = (real_actor(7516, 486), real_actor(7361, 479), real_actor(7544, 462), -2);
    let steps = |game: &mut Connection, text: &str| {
        let got = quest_steps_text(game, 27);
        assert!(got.starts_with(text), "expected {text}: {got}");
    };

    // the first talk to 486 starts the quest (054) and the second delivers 6820, which moves it on to step 84
    let seen = quest_listen_to(&mut game, n486, 2030);
    assert!(seen.contains(&notice("054", "27")), "{seen:?}");
    steps(&mut game, "27;0;0|77|149,0|");
    let seen = quest_listen_to(&mut game, n486, 2030);
    assert!(seen.contains(&notice("022", "1~6820")), "{seen:?}");
    steps(&mut game, "27;0;0|84|157,0|");

    // 459 takes 6823 (step 82), the talk to 486 and to 479 and the three items for 479 move it on to step 85
    cell = walk_real_route(&mut game, &pack, id, cell, &ROUTE_DISEASE[2..7]);
    let seen = quest_listen_to(&mut game, n459, 3015);
    assert!(seen.contains(&notice("022", "1~6823")), "{seen:?}");
    steps(&mut game, "27;0;0|82|150,0;151,0;152,0;153,0;154,0|");
    cell = walk_real_route(&mut game, &pack, id, cell, &ROUTE_DISEASE[7..12]);
    let _ = quest_listen_to(&mut game, n486, 2030);
    steps(&mut game, "27;0;0|82|150,1;151,0;152,0;153,0;154,0|");
    cell = walk_real_route(&mut game, &pack, id, cell, &ROUTE_DISEASE[12..19]);
    let seen = quest_listen_to(&mut game, n479, 2248);
    for (code, params) in [("022", "5~377"), ("022", "1~2662"), ("022", "1~385")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    steps(&mut game, "27;0;0|85|156,0|");

    // 459 takes 6822 (step 83), then 479 is talked to, the mines are discovered and 462 takes 6824
    cell = walk_real_route(&mut game, &pack, id, cell, &ROUTE_DISEASE[19..21]);
    let _ = quest_listen_to(&mut game, n459, 3015);
    steps(&mut game, "27;0;0|83|158,0;159,0;160,0|");
    cell = walk_real_route(&mut game, &pack, id, cell, &ROUTE_DISEASE[21..23]);
    let _ = quest_listen_to(&mut game, n479, 2248);
    steps(&mut game, "27;0;0|83|158,1;159,0;160,0|");
    cell = walk_real_route(&mut game, &pack, id, cell, &ROUTE_DISEASE[23..33]);
    steps(&mut game, "27;0;0|83|158,1;159,1;160,0|");
    cell = walk_real_route(&mut game, &pack, id, cell, &ROUTE_DISEASE[33..45]);
    let seen = quest_listen_to(&mut game, n462, 1918);
    assert!(seen.contains(&notice("022", "1~6824")), "{seen:?}");
    steps(&mut game, "27;0;0|86|161,0|");

    // the last delivery to 459 ends the quest (056)
    let _ = walk_real_route(&mut game, &pack, id, cell, &ROUTE_DISEASE[45..]);
    let seen = quest_listen_to(&mut game, n459, 3015);
    for (code, params) in [("022", "1~6826"), ("055", "27"), ("056", "27")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    assert!(text_finished(&mut game, 27), "27 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `start_by_answers` with the NPC `actor` of the map.
fn start_by_answers_to(game: &mut Connection, actor: i64, steps: &[(u32, u32)]) {
    game.send(&[C::DialogStart(actor)]).unwrap();
    for &(question, answer) in steps {
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        assert!(matches!(asked, S::DialogQuestion { question: q, .. } if q == question), "{asked:?}");
        game.send(&[C::DialogAnswer { question, answer }]).unwrap();
    }
    game.wait_for("Im054", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "054")).unwrap();
    game.send(&[C::DialogEnd]).unwrap();
}

/// The real map changes from the Astrub zaap map to NPC 462 on 7544 (quest 5).
const ROUTE_Q5: [(u32, i32, u32, i32); 5] = [
    (7411, 376, 7427, 363),
    (7427, 457, 7428, 48),
    (7428, 457, 7429, 36),
    (7429, 457, 7430, 37),
    (7430, 270, 7544, 337),
];

/// The real map changes from the Astrub zaap map to NPC 467 on 7548 (quest 14).
const ROUTE_Q14: [(u32, i32, u32, i32); 7] = [
    (7411, 22, 7410, 458),
    (7410, 21, 7409, 441),
    (7409, 25, 7408, 446),
    (7408, 276, 7392, 303),
    (7392, 392, 7376, 448),
    (7376, 305, 7360, 303),
    (7360, 370, 7548, 295),
];

/// The real map changes from the Astrub zaap map to NPC 477 on 7551, on to the fixed group of 7552 and back (quest 53).
const ROUTE_Q53: [(u32, i32, u32, i32); 5] = [
    (7411, 376, 7427, 363),
    (7427, 457, 7428, 48),
    (7428, 312, 7551, 314),
    (7551, 195, 7552, 210),
    (7552, 196, 7551, 224),
];

/// The fight player casts spell 141 at level 5, as the dungeon walk grinds it.
fn use_spell_141() {
    let line = pack_file("feiticos.txt").lines().find(|l| l.starts_with("141:5:")).map(PackSpell::parse).expect("141");
    PACK_SPELLS.with(|slot| *slot.borrow_mut() = vec![line]);
}

/// The next sheet (`As`) the server sends.
fn next_sheet(game: &mut Connection) -> retro_protocol::map::Stats {
    let S::Stats(sheet) = game.wait_for("As", TIMEOUT, |m| matches!(m, S::Stats(_))).unwrap() else { unreachable!() };
    sheet
}

/// Raises the level-1 character of a leveled session (`LEVELED` set while it was built) to `level` and builds it as a player does, all through the
/// session: the console `LEVEL` (the reference raises level by level, paying 5 characteristic points and 1 spell point
/// each), then `AB` packets that spend the characteristic points (strength by the tiers of `custos-capital.txt` until
/// 60 % of them are spent, the rest on vitality) and `SB` packets that raise the three best class spells by turns, up to
/// what the points and `feiticos-nivel.txt` allow. The fight player then casts the class spells at the grades it got.
/// Life and sheet are never written.
fn grow_character(game: &mut Connection, level: u32) {
    use retro_protocol::inventory::BaseStat;
    game.send(&[C::AdminCommand(format!("LEVEL {level}"))]).unwrap();
    let mut sheet = next_sheet(game);
    assert_eq!(
        (sheet.capital(), sheet.spell_points()),
        (Some(5 * i64::from(level - 1)), Some(i64::from(level - 1))),
        "each level paid its points"
    );

    let table =
        game_server::spells::load(Some(&Path::new(&std::env::var_os("DOFUS_RETRO_DADOS").unwrap()).join("servidor")))
            .unwrap()
            .table;
    let classes = game_server::spells::ClassSpells::parse(&pack_file("feiticos-classe.txt")).unwrap();
    let all = pack_file("feiticos.txt");
    let line =
        |spell: u32, grade: u8| all.lines().find(|l| l.starts_with(&format!("{spell}:{grade}:"))).map(PackSpell::parse);
    // the element of a spell: its first damage effect (96 water, 97 earth, 98 air, 99 fire, 100 neutral), which the stat
    // of the same name raises (chance, strength, agility, intelligence, strength)
    let stat_of = |spell: u32| -> Option<BaseStat> {
        let text = all.lines().find(|l| l.starts_with(&format!("{spell}:5:")))?;
        let effect =
            text.splitn(7, ':').nth(6)?.split('|').find_map(|e| {
                e.split(',').next().and_then(|n| n.parse::<u32>().ok()).filter(|n| (96..=100).contains(n))
            })?;
        Some(match effect {
            96 => BaseStat::Chance,
            98 => BaseStat::Agility,
            99 => BaseStat::Intelligence,
            _ => BaseStat::Strength,
        })
    };
    let mut grades: BTreeMap<u32, u8> = classes.at_level(BREED.0, level).iter().map(|k| (k.spell, k.level)).collect();
    // the player puts everything on the element whose three best spells hit hardest, and raises those spells
    let mut elements: BTreeMap<u8, Vec<(u32, f64)>> = BTreeMap::new();
    for &spell in grades.keys() {
        if let (Some(stat), Some(l)) = (stat_of(spell), line(spell, 5)) {
            if l.average > 0.0 {
                elements.entry(stat.number()).or_default().push((spell, l.average));
            }
        }
    }
    for list in elements.values_mut() {
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
    }
    let top = |list: &Vec<(u32, f64)>| list.iter().take(3).map(|s| s.1).sum::<f64>();
    let (stat_number, best) = elements
        .iter()
        .max_by(|a, b| top(a.1).total_cmp(&top(b.1)))
        .map(|(n, l)| (*n, l.clone()))
        .expect("a damage spell");
    let element_stat = BaseStat::from_number(stat_number).unwrap();

    // The capital goes to the element up to its soft cap, the stat a player wants at the level (one point per level: 200 at
    // level 200); every point above what reaches that cap goes to vitality, which a build with no more damage to gain
    // needs to live through the fights (the soft cap is at the `custos-capital.txt` tier the points are paid by).
    let costs = game_server::boost::BoostCosts::parse(&pack_file("custos-capital.txt")).unwrap();
    let soft_cap = level;
    // `WISDOM_POINTS`: a test that reads the experience of a fight puts this many points on wisdom first (three capital each)
    for _ in 0..WISDOM_POINTS.take() {
        game.send(&[C::BoostStat(BaseStat::Wisdom)]).unwrap();
        sheet = next_sheet(game);
    }
    let mut base = 0u32;
    while let Some(capital) = sheet.capital().filter(|c| *c > 0) {
        let step = costs
            .step(u32::from(BREED.0), stat_number, base)
            .filter(|(cost, _)| i64::from(*cost) <= capital)
            .filter(|_| base < soft_cap);
        let stat = match step {
            Some((_, gain)) => {
                base += gain;
                element_stat
            }
            None => BaseStat::Vitality,
        };
        game.send(&[C::BoostStat(stat)]).unwrap();
        sheet = next_sheet(game);
    }

    loop {
        let mut raised = false;
        for &(spell, _) in best.iter().take(3) {
            let grade = grades[&spell];
            if grade >= 6
                || sheet.spell_points().unwrap_or(0) < i64::from(grade)
                || level < table.required_level(spell, grade + 1)
            {
                continue;
            }
            game.send(&[C::BoostSpell(spell)]).unwrap();
            let answer = game
                .wait_for("SUK or SUE", TIMEOUT, |m| matches!(m, S::SpellUpgraded { .. } | S::SpellUpgradeRefused))
                .unwrap();
            assert_eq!(answer, S::SpellUpgraded { spell, level: grade + 1 }, "spell {spell} grade {}", grade + 1);
            grades.insert(spell, grade + 1);
            sheet = next_sheet(game);
            raised = true;
        }
        if !raised {
            break;
        }
    }
    // the fight player casts the damage spells of the element it built, at the grades they got
    let traits: Vec<i64> = sheet.traits().iter().map(|t| t.value()).collect();
    TRAITS.set(<[i64; 6]>::try_from(traits.clone()).expect("six characteristics"));
    let limited = |sp: u32, gr: u8| {
        line(sp, gr).map(|l| {
            let level = table.level(sp, gr).expect("the spell level");
            PackSpell { limits: (level.per_turn, level.per_target, level.cooldown), ..l }
        })
    };
    PACK_SPELLS.with(|slot| {
        *slot.borrow_mut() = best.iter().filter_map(|(sp, _)| limited(*sp, grades[sp])).collect();
    });
}

/// The monster tables of the pack (sheets, rewards, drops) with the fixed group lines `fixed`, placed on the maps.
/// `edits` replace text (file, from, to) in the pack file before it is read.
fn monsters_with_fixed(game: &mut GameShared, fixed: &str, edits: &[(&str, &str, &str)]) {
    monsters_with_groups(game, "", fixed, edits);
}

/// `monsters_with_fixed` with the random group lines `groups` of the map file as well.
fn monsters_with_groups(game: &mut GameShared, groups: &str, fixed: &str, edits: &[(&str, &str, &str)]) {
    let file =
        |name: &str| edits.iter().filter(|e| e.0 == name).fold(pack_file(name), |text, e| text.replacen(e.1, e.2, 1));
    let table = game_server::monsters::Table::parse(&pack_file("monstros.txt"), groups)
        .unwrap()
        .with_sheets(&file("monstros-fichas.txt"))
        .unwrap()
        .with_rewards(&pack_file("monstros-recompensas.txt"))
        .unwrap()
        .with_drops(&pack_file("drops.txt"))
        .unwrap()
        .with_fixed_groups(fixed)
        .unwrap();
    game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
}

/// Plays the fight that has just been joined (the character and its foes on `grid`) to its end and returns the end.
fn play_joined_fight(game: &mut Connection, id: CharacterId, grid: &retro_game::grid::Grid, limit: Duration) {
    let S::FightJoined(join) = game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap() else {
        unreachable!()
    };
    let mut fs = FightState::new(join, id.0);
    let after = game.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
    for m in &game.seen[after..] {
        fs.apply(m, 0);
    }
    if !game.seen.iter().any(|m| matches!(m, S::FightPlaces(_))) {
        let places = game.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
        fs.apply(&places, 0);
    }
    let foes: Vec<_> = fs.fighters.values().filter(|f| f.team != Some(fs.my_team)).map(|f| f.cell).collect();
    let place = fs.places[usize::from(fs.my_team)]
        .iter()
        .copied()
        .filter(|c| fs.place(*c).is_ok())
        .max_by_key(|c| foes.iter().map(|f| grid.distance(*c, *f)).sum::<i32>())
        .expect("a free placement cell");
    game.send(&[fs.place(place).unwrap()]).unwrap();
    game.send(&[C::Ready(true)]).unwrap();
    game.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();
    assert!(play_fight_for(game, &mut fs, grid, limit), "the fight ends with a GE message");
    let raw = LAST_FIGHT_END.with(|slot| slot.borrow().clone()).expect("the end of the fight");
    let end = read_fight_end(&raw).unwrap();
    let mine = end.entries.iter().find(|e| e.id == id.0).expect("my entry");
    assert!(!mine.dead, "the character won: {end:?}");
}

/// Quest 5 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`): the level 80 character walks the real exits to
/// NPC 462 on 7544 (cell 209). The real question 1918 offers the answer 1657, which opens 1921 whose answer 1658 has the
/// dialog action `M5`: it starts the quest (054) and shows 1922. The three delivery steps (10, 11, 12) take 10 of item
/// 365, 10 of 385 and 6 of 377 and pay 1700 XP and item 6773, 1700 XP and 200 kamas, 2600 XP and 250 kamas; the last
/// step asks to defeat one monster 47 and pays 11000 XP, 1200 kamas and item 6793, which ends the quest. The 47 is beaten
/// in the real group of 4239 (the first of the map: a 47 and a 79, 12 real map changes from 7544, no group of Astrub
/// holds that monster), and the win ends the quest. Stand-ins (T218: the start rule is gone, the dialog table starts the quest; this text is older than that): the pack has no script for 462, so the rules written here
/// ask 1918 while the quest is available (the table condition `QE!=5` does not hold for a character who never had it),
/// take the items and confirm the objective that moves each step on. The sheet of that 47 is the pack's, whole: its
/// spells 214 (a summon, once a turn, one wait of 5 turns), 241 (a heal, a wait of 15 turns) and 585 are held by the
/// limits of `feiticos-alvos.txt`, which the session loads with the other spell files. The grids are synthetic; the
/// items are in the bag.
#[test]
fn character_plays_quest_5_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_leveled_session("quest5", 80, |game| {
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "462|step:5:10|0|bring:5;obj:5:42;ask:1923;else;ask:1923\n\
             462|step:5:11|0|bring:5;obj:5:43;ask:1923;else;ask:1923\n\
             462|step:5:12|0|bring:5;obj:5:44;ask:1923;else;ask:1923\n\
             ",
        )
        .unwrap();
        for (model, count) in [(365, 10), (385, 10), (377, 6)] {
            game.inventories.lock().unwrap().give(NAME, model, count, "");
        }
        monsters_with_groups(game, &pack_group_lines(&[4239]), "", &[]);
    }) else {
        return;
    };
    let cell = walk_real_route(&mut game, &pack, id, 262, &ROUTE_Q5);
    let npc = real_actor(7544, 462);

    // the answers 1657 and 1658 start the quest (054) and show 1922
    game.seen.clear();
    start_by_answers_to(&mut game, npc, &[(1918, 1657), (1921, 1658)]);
    let text = quest_steps_text(&mut game, 5);
    assert!(text.starts_with("5;0;0|10|42,0|"), "5 starts on step 10: {text}");

    // each delivery pays its step and moves the quest on
    let seen = quest_listen_to(&mut game, npc, 1923);
    for (code, params) in [("022", "10~365"), ("055", "5"), ("08", "1700"), ("021", "1~6773")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let text = quest_steps_text(&mut game, 5);
    assert!(text.starts_with("5;0;0|11|43,0|"), "step 11 is open: {text}");
    let seen = quest_listen_to(&mut game, npc, 1923);
    for (code, params) in [("022", "10~385"), ("055", "5"), ("08", "1700"), ("045", "200")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let seen = quest_listen_to(&mut game, npc, 1923);
    for (code, params) in [("022", "6~377"), ("055", "5"), ("08", "2600"), ("045", "250")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let text = quest_steps_text(&mut game, 5);
    assert!(text.starts_with("5;0;0|13|45,0|"), "step 13 is open: {text}");

    // the real group of 4239 with a 47: beaten alone, the win ends the quest
    let to_group = real_route(&pack, 7544, cell, 4239);
    let arrival = walk_real_route(&mut game, &pack, id, cell, &to_group);
    let (_, group_cell, members) = group_members(&game.seen)
        .into_iter()
        .filter(|(_, _, m)| m.iter().any(|(model, _)| *model == 47))
        .min_by_key(|(_, _, m)| m.len())
        .expect("a real group with a 47 on 4239");
    let (_, _, outcome) =
        fight_group(&mut game, &real_grid(&pack, 4239), id, arrival, group_cell, 4239, Duration::from_secs(120));
    assert!(outcome.ended && outcome.alive && outcome.foes_down, "the group {members:?} is beaten");
    let notices = game.seen.clone();
    for (code, params) in [("055", "5"), ("056", "5"), ("08", "11000"), ("045", "1200"), ("021", "1~6793")] {
        assert!(notices.contains(&notice(code, params)), "{code} {params}: {notices:?}");
    }
    assert!(text_finished(&mut game, 5), "5 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 14 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`): the character walks the real exits to NPC 467
/// on 7548 (cell 223). The real question 1856 offers the answer 1613, which opens 1858 whose answer 1649 has the dialog
/// action `M14`: it starts the quest (054) and shows 2133. Step 52 takes 5 of item 881 and 5 of 885 and pays 2500 XP and
/// item 6800; step 53 takes 5 of 384 and the 6800 it was paid and pays 3500 XP and item 6801; step 54 takes 387, two of
/// 388, 1690 and two of 407, pays 11000 XP, 500 kamas and item 6802 and ends the quest. Stand-ins (T218: the start rule is gone, the dialog table starts the quest; this text is older than that): the pack has no
/// script for 467, so the rules written here ask 1856 while the quest is available (the table condition `QE!=14` does
/// not hold for a character who never had it) and take the items and confirm the objective that moves each step on. The
/// grids are synthetic; the items other than 6800 are in the bag.
#[test]
fn character_plays_quest_14_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_leveled_session("quest14", 80, |game| {
        monsters_with_groups(game, &pack_group_lines(&[7607]), "", &[]);
        game.dialogs.scripts = game_server::scripts::Scripts::parse(
            "467|step:14:52|0|bring:14;obj:14:89;ask:2133;else;ask:2133\n\
             467|step:14:53|0|bring:14;obj:14:91;ask:2133;else;ask:2133\n\
             467|step:14:54|0|bring:14;obj:14:96;ask:2133;else;ask:2133\n",
        )
        .unwrap();
        for (model, count) in [(881, 5), (885, 5), (387, 1), (388, 2), (1690, 1), (407, 2)] {
            game.inventories.lock().unwrap().give(NAME, model, count, "");
        }
    }) else {
        return;
    };
    // the five wools 384 come from the real groups of 7607 with a 101 (60 % at grade 1, `drops.txt`)
    let to_wool = real_route(&pack, 7411, 262, 7607);
    let arrival = walk_real_route(&mut game, &pack, id, 262, &to_wool);
    let arrival = farm_item(&mut game, &real_grid(&pack, 7607), id, 7607, arrival, &[101], (384, 5), (8, 80));
    let from_wool = real_route(&pack, 7607, arrival, 7411);
    let back = walk_real_route(&mut game, &pack, id, arrival, &from_wool);
    let _ = walk_real_route(&mut game, &pack, id, back, &ROUTE_Q14);
    let npc = real_actor(7548, 467);

    // the answers 1613 and 1649 start the quest (054) and show 2133
    game.seen.clear();
    start_by_answers_to(&mut game, npc, &[(1856, 1613), (1858, 1649)]);
    let text = quest_steps_text(&mut game, 14);
    assert!(text.starts_with("14;0;0|52|88,0;89,0|"), "14 starts on step 52: {text}");

    // step 52 pays the item 6800 that step 53 asks for back
    let seen = quest_listen_to(&mut game, npc, 2133);
    for (code, params) in [("022", "5~881"), ("022", "5~885"), ("055", "14"), ("08", "2500"), ("021", "1~6800")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let text = quest_steps_text(&mut game, 14);
    assert!(text.starts_with("14;0;0|53|90,0;91,0|"), "step 53 is open: {text}");
    let seen = quest_listen_to(&mut game, npc, 2133);
    for (code, params) in [("022", "5~384"), ("022", "1~6800"), ("055", "14"), ("08", "3500"), ("021", "1~6801")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let text = quest_steps_text(&mut game, 14);
    assert!(text.starts_with("14;0;0|54|92,0;93,0;95,0;96,0|"), "step 54 is open: {text}");

    // the last delivery pays and ends the quest (056)
    let seen = quest_listen_to(&mut game, npc, 2133);
    for (code, params) in
        [("022", "1~387"), ("022", "2~388"), ("022", "1~1690"), ("022", "2~407"), ("055", "14"), ("056", "14")]
    {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    for (code, params) in [("08", "11000"), ("045", "500"), ("021", "1~6802")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    assert!(text_finished(&mut game, 14), "14 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 53 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `grupos-fixos.txt`): the level 50 character walks
/// the real exits to NPC 477 on 7551 (cell 282). The real question 1852 offers the answer 1610, whose dialog action
/// `M53` starts the quest (054) and shows 1854. Step 147 asks to defeat eight monsters 480, the real fixed group of 7552
/// (cell 267, grade 5), next door by the real exit: the win pays 10 XP. Back at 477 the talk (objective 308) pays step 148,
/// 40 XP and 30 kamas, and ends the quest (056). The table starts it; the one rule written here asks 1854 while the quest is
/// open (the table keeps showing 1852); the win moves the quest to step 148. A group of
/// eight monsters fights whole. The grids are synthetic.
#[test]
fn character_plays_quest_53_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest53", &[], 50, |game| {
        game.dialogs.scripts = game_server::scripts::Scripts::parse("477|open:53|0|ask:1854\n").unwrap();
        let fixed = pack_file("grupos-fixos.txt");
        let line = fixed.lines().find(|l| l.starts_with("7552:")).expect("the fixed group of 7552");
        monsters_with_fixed(game, &format!("{line}\n"), &[]);
    }) else {
        return;
    };
    use_spell_141();
    let cell = walk_real_route(&mut game, &pack, id, 262, &ROUTE_Q53[..3]);
    let npc = real_actor(7551, 477);

    // the answer 1610 starts the quest (054) and shows 1854
    game.seen.clear();
    start_by_answers_to(&mut game, npc, &[(1852, 1610)]);
    let text = quest_steps_text(&mut game, 53);
    assert!(text.starts_with("53;0;0|147|307,0|"), "53 starts on step 147: {text}");

    // the fixed group of 7552 falls with the character alone: the defeat is marked and the step pays 10 XP
    let arrival = walk_real_route(&mut game, &pack, id, cell, &ROUTE_Q53[3..4]);
    let (_, group) = *monster_groups(&game.seen).first().expect("the fixed group of 7552");
    let (landed, _, outcome) =
        fight_group(&mut game, &real_grid(&pack, 7552), id, arrival, group, 7552, Duration::from_secs(120));
    assert!(outcome.ended && outcome.alive && outcome.foes_down, "the group of eight is beaten");
    for (code, params) in [("055", "53"), ("08", "10")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    let text = quest_steps_text(&mut game, 53);
    assert!(text.starts_with("53;0;0|148|308,0|"), "the defeat moves the quest on: {text}");

    // back at 477 the talk marks the talk objective, pays 40 XP and 30 kamas and ends it
    let _ = walk_real_route(&mut game, &pack, id, landed.expect("my cell"), &ROUTE_Q53[4..]);
    let seen = quest_listen_to(&mut game, npc, 1854);
    for (code, params) in [("055", "53"), ("056", "53"), ("08", "40"), ("045", "30")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    assert!(text_finished(&mut game, 53), "53 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real placement cells of the maps (`posicoes-luta.txt`, the reference's `positions`): the server state of the pack
/// holds them, and a fight of the fixed group of eight of 7552 on its real grid stands both teams on them.
#[test]
fn fights_use_the_placement_cells_of_the_real_map() {
    let Some(pack) = real_pack() else { return };
    let dir = std::env::temp_dir().join(format!("server-places-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let tables = server::Tables { pack: Some(pack.clone()), ..server::Tables::default() };
    let game =
        server::build_game(ServerId(601), game_server::persist::load(store).unwrap(), new_shared_tickets(), &tables)
            .expect("every table of the pack loads");
    let places = game.maps.fight_places(7552).expect("7552 has placement cells");
    assert_eq!(places[0], vec![253, 254, 268, 282, 283, 297, 311, 312]);
    assert_eq!(places[1], vec![210, 251, 256, 279, 286, 309, 314, 355]);
    assert!(game.maps.fight_places(1).is_none());
    let grid = real_grid(&pack, 7552);
    assert!(places.iter().flatten().all(|&c| grid.cell(c).is_some_and(|g| g.active && g.movement >= 1)));
    let sheet = game.monsters.sheet(480, 5).expect("480 grade 5").clone();
    let members = vec![(480, 5, sheet); 8];
    let hero = game_server::fight::Hero {
        life: 50,
        max_life: 50,
        ap: 6,
        mp: 3,
        prospecting: 100,
        stats: Default::default(),
        class_mods: Vec::new(),
        weapon: None,
        line: Default::default(),
    };
    let fight = game_server::fight::Fight::new_on(&grid, 1, 268, 267, hero, &members, &[], Some(places)).unwrap();
    assert_eq!(fight.places[0][0], 268, "the character starts on the real place nearest to where it stopped");
    let mut mine = fight.places[0].clone();
    mine.sort_unstable();
    assert_eq!(mine, places[0]);
    assert_eq!(fight.places[1], places[1]);
    let monsters: Vec<i32> = fight.fighters.iter().filter(|f| f.team == 1).map(|f| f.cell).collect();
    assert_eq!(monsters, places[1], "the eight monsters stand on the eight real places");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real map changes from the Astrub zaap map to NPC 811 on 7429 (quest 152).
const ROUTE_Q152: [(u32, i32, u32, i32); 3] = [(7411, 376, 7427, 363), (7427, 457, 7428, 48), (7428, 457, 7429, 36)];

/// Takes the forced fight the answer `answer` of the NPC starts after its question `question`: the dialog, the fight on
/// `map` played to the win and the notices that follow it.
fn forced_fight(
    game: &mut Connection,
    id: CharacterId,
    (grid, actor): (&retro_game::grid::Grid, i64),
    map: u32,
    question: u32,
    answer: u32,
) -> Vec<S> {
    game.seen.clear();
    talk_chain_to(game, actor, &[(question, answer)]);
    play_joined_fight(game, id, grid, Duration::from_secs(120));
    game.seen.clear();
    game.send(&[C::CreateGame(1)]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == map)).unwrap();
    let mut notices = FIGHT_NOTICES.with(|slot| std::mem::take(&mut *slot.borrow_mut()));
    notices.extend(game.seen.iter().filter(|m| matches!(m, S::Info { .. })).cloned());
    notices
}

/// Quest 151 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `grupos-mapas.txt`): the level 80 character walks
/// the real exits to NPC 810 on 7366 (cell 386). The real question 3353 offers the answers 2987 and 2988; the first one's action `M151` starts
/// the quest (054; the step 267 asks one 31, two 61 and two 104 and a talk). The next talk to 810 marks the talk (569).
/// The three monsters are beaten in real groups, walked to by the real exits (24 real map changes in all): the 31 in the
/// smallest group of 174 with one (two 31), the two 61 in a group of 188 and the two 104 in a group of 488 (stand-in on the
/// draw: only that monster, two to a group, see `pack_group_lines_with`); each win marks its objective and the last pays 7500 XP, 200 kamas and the item 1568 and ends the
/// quest (055, 056). The script of 810 is the pack's own (`roteiros-npc.txt`): it asks 3353 with both answers and leaves their effect to
/// the dialog table. The grids are synthetic.
#[test]
fn character_plays_quest_151_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    // stronger since blocked pushes hurt (T338, reference push damage)
    let Some((mut game, id, _, dir)) = real_leveled_session("quest151", 100, quest_151_rules) else {
        return;
    };
    play_quest_151(&mut game, id, &pack);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The rules and groups quest 151 needs on the server state (stand-ins in the doc of the test that plays it).
fn quest_151_rules(game: &mut GameShared) {
    // the draw of 188 keeps only the 61 (grade 5, one candidate in 21), two to a group: the objective counts the two in one
    // fight, which the real draw gives about once in fifty groups
    let lines = pack_group_lines(&[174, 488]) + &pack_group_lines_with(&[188], &[61], (2, 2));
    monsters_with_groups(game, &lines, "", &[]);
}

/// Plays quest 151 from the Astrub zaap map (cell 262) to its end and returns the map and the cell of the last fight.
fn play_quest_151(game: &mut Connection, id: CharacterId, pack: &Path) -> (u32, i32) {
    let to_npc = real_route(pack, 7411, 262, 7366);
    let mut cell = walk_real_route(game, pack, id, 262, &to_npc);
    assert_eq!(cell, 34);
    let npc = real_actor(7366, 810);

    // the answer 2987 starts the quest (054); the next talk marks the talk (569)
    game.seen.clear();
    start_by_answers_to(game, npc, &[(3353, 2987)]);
    let text = quest_steps_text(game, 151);
    assert!(text.starts_with("151;0;0|267|566,0;567,0;568,0;569,0|"), "151 starts on step 267: {text}");
    let _ = quest_listen_to(game, npc, 3353);
    let text = quest_steps_text(game, 151);
    assert!(text.starts_with("151;0;0|267|566,0;567,0;568,0;569,1|"), "the talk is marked: {text}");

    // each real group is beaten alone: the 31 on 174, the two 61 on 188, the two 104 on 57 (the last win ends the quest)
    let mut at = 7366;
    for (map, monster, count, marks) in
        [(174, 31, 1, "566,1;567,0;568,0;569,1"), (188, 61, 2, "566,1;567,1;568,0;569,1"), (488, 104, 2, "")]
    {
        let leg = real_route(pack, at, cell, map);
        let arrival = walk_real_route(game, pack, id, cell, &leg);
        at = map;
        let grid = real_grid(pack, map);
        let (arrival, group_cell, members) = group_where(
            game,
            &grid,
            id,
            map,
            arrival,
            &|m| m.iter().filter(|(model, _)| *model == monster).count() >= count,
            8,
        );
        let (landed, _, outcome) = fight_group(game, &grid, id, arrival, group_cell, map, Duration::from_secs(120));
        assert!(outcome.ended && outcome.alive && outcome.foes_down, "the group {members:?} is beaten");
        cell = landed.expect("my cell");
        if !marks.is_empty() {
            let text = quest_steps_text(game, 151);
            assert!(text.starts_with(&format!("151;0;0|267|{marks}|")), "{marks}: {text}");
        }
    }
    for (code, params) in [("055", "151"), ("056", "151"), ("08", "7500"), ("045", "200"), ("021", "1~1568")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    assert!(text_finished(game, 151), "151 is finished");
    (at, cell)
}

/// Quest 152, step 268, over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `grupos-mapas.txt`): the level 120
/// character, built as a player builds one (`grow_character`: points on its element and its best spells), walks the real exits to NPC 811 on 7429 (cell 369). The real question 3364 offers the answer 3008, which
/// opens 3365 (answer 3009), which opens 3366 whose answer 3010 has the action `M152`: it starts the quest (054; step 268
/// asks two 47, two 344, one 343 and a talk). The next talk to 811 marks the talk (573). None of the three monsters is in
/// a real group of Astrub, so the character walks the real exits (38 real map changes in all) to the first group of 2180
/// with two 47 (a 47 of grade 4 and one of grade 2, with a 52 and a 31), on to the group of 3660 with one 343 alone and
/// on to the group of 3701 with two 344: each win marks its objectives and the last pays 5000 XP (055, 08) and
/// moves the quest to step 281, which asks a talk with NPC 813: that NPC is not in `npcs.txt`, so it is recorded in
/// spec 41 and not played (T242: it is placed by a stand-in next to 811 and the quest ends there). Stand-ins (T218: the start rule is gone, the dialog table starts the quest; this text is older than that): the rules written here ask 3364 while the quest is available. The sheets are the pack's, whole;
/// the character sits between the fights until the clock gives its life back (the 343 hits for up to 105 a cast, as its
/// sheet says). The grids are synthetic.
#[test]
fn character_plays_quest_152_first_step_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let mut clock = None;
    let Some((mut game, id, _, dir)) = real_leveled_session("quest152", 120, |game| {
        clock = Some(game.clock.clone());
        game.dialogs.scripts = game_server::scripts::Scripts::parse("").unwrap();
        let lines = pack_group_lines_with(&[2180], &[47], (2, 2))
            + &pack_group_lines_with(&[3660], &[343], (1, 1))
            + &pack_group_lines_with(&[3701], &[344], (2, 2));
        monsters_with_groups(game, &lines, "", &[]);
    }) else {
        return;
    };
    let mut cell = walk_real_route(&mut game, &pack, id, 262, &ROUTE_Q152);
    let npc = real_actor(7429, 811);

    // the answers 3008, 3009 and 3010 start the quest (054); the next talk marks the talk (573)
    game.seen.clear();
    start_by_answers_to(&mut game, npc, &[(3364, 3008), (3365, 3009), (3366, 3010)]);
    let text = quest_steps_text(&mut game, 152);
    assert!(text.starts_with("152;0;0|268|570,0;571,0;572,0;573,0|"), "152 starts on step 268: {text}");
    let _ = quest_listen_to(&mut game, npc, 3364);
    let text = quest_steps_text(&mut game, 152);
    assert!(text.starts_with("152;0;0|268|570,0;571,0;572,0;573,1|"), "the talk is marked: {text}");

    // the two 47 on 2180, the 343 on 3666 and the two 344 on 3707 (the last win moves the quest to step 281)
    let mut at = 7429;
    for (map, needs, marks) in
        [(2180, (47, 2), "570,1;571,0;572,0"), (3660, (343, 1), "570,1;571,0;572,1"), (3701, (344, 2), "")]
    {
        let leg = real_route(&pack, at, cell, map);
        let arrival = walk_real_route(&mut game, &pack, id, cell, &leg);
        at = map;
        let (_, group_cell, members) = group_members(&game.seen)
            .into_iter()
            .filter(|(_, _, m)| m.iter().filter(|(x, _)| *x == needs.0).count() >= needs.1)
            .min_by_key(|(_, _, m)| m.len())
            .unwrap_or_else(|| panic!("a real group with {needs:?} on {map}: {:?}", group_members(&game.seen)));
        let (landed, _, outcome) =
            fight_group(&mut game, &real_grid(&pack, map), id, arrival, group_cell, map, Duration::from_secs(120));
        assert!(outcome.ended && outcome.alive && outcome.foes_down, "the group {members:?} is beaten");
        cell = landed.expect("my cell");
        // the wounds of a win heal with time, as for the player: sit until the clock gives the life back
        for _ in 0..2 {
            rest(&mut game, clock.as_ref().expect("the clock handle"));
        }
        if !marks.is_empty() {
            let text = quest_steps_text(&mut game, 152);
            assert!(text.starts_with(&format!("152;0;0|268|{marks};573,1|")), "{marks}: {text}");
        }
    }
    for (code, params) in [("055", "152"), ("08", "5000")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }
    let text = quest_steps_text(&mut game, 152);
    assert!(text.starts_with("152;0;0|281|596,0|"), "the three defeats open step 281: {text}");
    assert!(!text_finished(&mut game, 152), "152 goes on to step 281");

    // step 281 asks a talk with NPC 813, which the pack places on no map: the stand-in puts it on 7429, next to 811 (T242)
    let _ = walk_real_maps(&mut game, &pack, id, at, cell, &[7429]);
    let keeper = real_actor(7429, 811) - 1;
    let seen = quest_listen_to(&mut game, keeper, 3379);
    assert_notices(&seen, &[("055", "152"), ("056", "152"), ("08", "10000")]);
    assert!(text_finished(&mut game, 152), "152 is finished by the talk to 813");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Losing a fight after saving the point on the zaap (spec 41 sections 15 and 22): the level 1 character saves the point
/// on the zaap of Astrub 7411, walks the real exit 22 to 7410, joins the real group there and passes every turn until the
/// monsters win. The reference takes ten energy for each level, leaves one life point and puts the loser on the saved
/// map and cell.
#[test]
fn newborn_loses_a_real_astrub_group_and_goes_back_to_the_zaap_point_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, store, dir)) = real_astrub_session("defeat", &[], 1, |_| {}) else { return };
    use_zaap_object_at(&mut game, REAL_ZAAP_OBJECT, 44);
    game.wait_for("Im06", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "06")).unwrap();
    walk(&mut game, &real_grid(&pack, 7411), id, 262, 22);
    assert_eq!(arrive(&mut game, id, 7410), Some(458));
    let grid = real_grid(&pack, 7410);
    let groups = group_members(&game.seen);
    let (_, group_cell, members) =
        groups.iter().cloned().max_by_key(|(_, _, m)| m.len()).expect("a real group on 7410");
    let others = groups.iter().map(|g| g.1).filter(|c| *c != group_cell).collect();
    walk_around(&mut game, &grid, id, 458, group_cell, others);
    let S::FightJoined(join) = game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap() else {
        unreachable!()
    };
    let mut fs = FightState::new(join, id.0);
    let after = game.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
    for m in &game.seen[after..] {
        fs.apply(m, 0);
    }
    if !game.seen.iter().any(|m| matches!(m, S::FightPlaces(_))) {
        let places = game.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
        fs.apply(&places, 0);
    }
    game.send(&[C::Ready(true)]).unwrap();
    game.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();
    // passes every turn: nothing is cast, so the group wins
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    let mut end = None;
    while end.is_none() && std::time::Instant::now() < deadline {
        let Ok(m) = game.wait_for("fight", TIMEOUT, |_| true) else { break };
        match m {
            S::Movement { action, .. } => game.send(&[C::ActionFinished(action)]).unwrap(),
            S::GameAction { action: Some(a), .. } if a > 0 => game.send(&[C::ActionFinished(a)]).unwrap(),
            S::TurnStarted { id: who, .. } if who == id.0 => game.send(&[C::PassTurn]).unwrap(),
            S::FightEnded { raw, .. } => end = Some(read_fight_end(&raw).unwrap()),
            _ => {}
        }
    }
    let end = end.unwrap_or_else(|| panic!("the group ({members:?}) did not win in time"));
    let mine = end.entries.iter().find(|e| e.id == id.0).expect("my entry");
    assert!(mine.dead && mine.xp_won == 0 && mine.kamas_won == 0, "the character lost: {end:?}");
    // the loser is put on the saved map
    let back = game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    assert!(matches!(back, S::MapData { map: m, .. } if m.0 == 7411), "{back:?}");
    assert_eq!(read_content(&mut game, id), Some(311), "the cell of the zaap saved");
    let kept = game_server::persist::load(store).unwrap();
    let row = kept.characters.get(id).expect("the character is stored");
    assert_eq!(row.place, Some((7411, 311)));
    assert_eq!(row.save_point, Some((7411, 311)), "the saved point does not change");
    assert_eq!(row.energy, 9990);
    assert_eq!(row.life, Some(1), "one life point is left");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Winning a fight in Astrub (spec 41 sections 4m and 22): the character (level 14 with spell 141 at level 5, the state the
/// dungeon walk grinds to; a level 1 one loses to every group of 7410) walks the real exit 22 of 7411 to 7410, joins
/// the weakest real group there (by the monster levels of the sheets) and wins it with spell 143. The end of the fight
/// gives experience, the bag is told of the drop (`OAKO` or `OQ`) after it, and the character is alive on 7410.
#[test]
fn newborn_wins_a_real_astrub_group_with_xp_and_drop_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _store, dir)) = real_astrub_session("victory", &[], GRIND_LEVEL, |_| {}) else { return };
    let (tx, rx) = std::sync::mpsc::channel();
    game.tap = Some(tx);
    let pack_root = std::env::var_os("DOFUS_RETRO_DADOS").expect("the pack");
    let sheets = std::fs::read_to_string(Path::new(&pack_root).join("servidor").join("monstros-fichas.txt"))
        .expect("the sheets");
    let level_of: BTreeMap<(u32, u8), u32> = sheets
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            Some(((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?), f.get(2)?.parse().ok()?))
        })
        .collect();
    // the fight player casts spell 141 at the level held, as in the dungeon walk
    let line_141 = std::fs::read_to_string(Path::new(&pack_root).join("servidor").join("feiticos.txt"))
        .expect("the spells")
        .lines()
        .find(|l| l.starts_with("141:5:"))
        .map(PackSpell::parse)
        .expect("spell 141 level 5");
    PACK_SPELLS.with(|slot| *slot.borrow_mut() = vec![line_141]);
    walk(&mut game, &real_grid(&pack, 7411), id, 262, 22);
    assert_eq!(arrive(&mut game, id, 7410), Some(458));
    let grid = real_grid(&pack, 7410);
    let (_, group_cell, members) = group_members(&game.seen)
        .into_iter()
        .min_by_key(|(_, _, m)| m.iter().map(|k| level_of.get(k).copied().unwrap_or(99)).sum::<u32>())
        .expect("a real group on 7410");
    let (cell, _, outcome) = fight_group(&mut game, &grid, id, 458, group_cell, 7410, Duration::from_secs(60));
    assert!(
        outcome.ended && outcome.alive && outcome.foes_down,
        "the group {members:?} is beaten: ended {} alive {} down {}",
        outcome.ended,
        outcome.alive,
        outcome.foes_down
    );
    assert!(cell.is_some(), "the character is on the map again");
    let xp = LAST_FIGHT_XP.with(|slot| slot.get()).expect("the experience of the fight end");
    assert!(xp > 0, "the fight gave experience");
    let mut end = None;
    let mut bagged = false;
    while let Ok(m) = rx.try_recv() {
        match m {
            S::FightEnded { raw, .. } => end = Some(read_fight_end(&raw).unwrap()),
            S::ItemsAdded(_) | S::ItemQuantity { .. } => bagged = true,
            _ => {}
        }
    }
    let end = end.expect("the end of the fight");
    let mine = end.entries.iter().find(|e| e.id == id.0).expect("my entry");
    assert!(!mine.dead && mine.xp_won > 0, "the character won experience: {mine:?}");
    let items = read_items(&mine.items);
    assert!(!items.is_empty(), "the group dropped an item: {members:?}");
    assert!(bagged, "the bag was told of the drop (OAKO or OQ): {items:?}");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 43 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`): the level 14 character (spell 141 at level 5,
/// as the Astrub fight test) walks the real exits 7411 -> 7410 -> 7409 -> 7408 -> 7424 -> 7423 to the real NPC 524 (cell
/// 179). The first question is 2245 and its answer 1878 has the dialog action `M43`: it starts the quest (054) and a
/// forced fight against three monsters 469 (grades 2, 3 and 4; the grades are checked in a session unit test) follows the end of the dialog. The fight is not a group
/// of the map (no group is taken off it) and the 469 sheet gives no experience. Winning marks the defeat objective (301,
/// defeat 3 of 469 alone): the quest ends (055, 056) and pays 2500 XP (08) and 20 kamas (045). The rules of NPC 524 come from the pack
/// (`roteiros-npc.txt`): the answer 1878 starts the quest and the fight (`quest:43;fight:469:2,469:3,469:4`). The grids are synthetic; every number, exit and cell is the pack's.
#[test]
fn character_plays_quest_43_with_a_forced_fight_of_three_monsters_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _store, dir)) = real_astrub_session("quest43", &[], GRIND_LEVEL, |game| {
        // the rules of NPC 524, its dialogs and quest 43 are the pack's; only the groups of the maps are left out
        let rules = pack_rules(&[524]);
        assert!(rules.contains("quest:43;fight:469:2,469:3,469:4"), "the pack rule of NPC 524: {rules}");
        monsters_with_groups(game, "", "", &[]);
    }) else {
        return;
    };
    use_spell_141();
    let route = real_route(&pack, 7411, 262, 7423);
    let cell = walk_real_route(&mut game, &pack, id, 262, &route);
    assert_eq!(cell, 444);
    let grid = real_grid(&pack, 7423);

    // the answer 1878 starts the quest (054); the forced fight follows the end of the dialog
    game.seen.clear();
    talk_chain_to(&mut game, real_actor(7423, 524), &[(2245, 1878)]);
    assert!(game.seen.contains(&notice("054", "43")), "{:?}", game.seen);
    let S::FightJoined(join) = game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap() else {
        unreachable!()
    };
    let mut fs = FightState::new(join, id.0);
    let after = game.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
    for m in &game.seen[after..] {
        fs.apply(m, 0);
    }
    if !game.seen.iter().any(|m| matches!(m, S::FightPlaces(_))) {
        let places = game.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
        fs.apply(&places, 0);
    }
    let foes: Vec<_> = fs.fighters.values().filter(|f| f.team != Some(fs.my_team)).map(|f| f.cell).collect();
    let place = fs.places[usize::from(fs.my_team)]
        .iter()
        .copied()
        .filter(|c| fs.place(*c).is_ok())
        .max_by_key(|c| foes.iter().map(|f| grid.distance(*c, *f)).sum::<i32>())
        .expect("a free placement cell");
    game.send(&[fs.place(place).unwrap()]).unwrap();
    game.send(&[C::Ready(true)]).unwrap();
    game.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();
    assert!(play_fight_for(&mut game, &mut fs, &grid, Duration::from_secs(90)), "the fight ends with a GE message");
    assert_eq!(fs.fighters.len(), 4, "the character and three foes: {:?}", fs.fighters);
    let raw = LAST_FIGHT_END.with(|slot| slot.borrow().clone()).expect("the end of the fight");
    let end = read_fight_end(&raw).unwrap();
    let mine = end.entries.iter().find(|e| e.id == id.0).expect("my entry");
    assert!(!mine.dead, "the character won: {end:?}");
    assert_eq!(mine.xp_won, 0, "the 469 sheet gives no experience: {mine:?}");
    // the win marks the defeat objective: the quest ends (055, 056) and pays 2500 XP (08) and 20 kamas (045)
    game.seen.clear();
    game.send(&[C::CreateGame(1)]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 7423)).unwrap();
    let mut notices = FIGHT_NOTICES.with(|slot| std::mem::take(&mut *slot.borrow_mut()));
    notices.extend(game.seen.iter().filter(|m| matches!(m, S::Info { .. })).cloned());
    for (code, params) in [("055", "43"), ("056", "43"), ("08", "2500"), ("045", "20")] {
        assert!(notices.contains(&notice(code, params)), "{code} {params}: {notices:?}");
    }
    assert!(text_finished(&mut game, 43), "43 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Spells after Incarnam over sockets: a newborn of breed 8 grinds real groups of map 10295 (the weakest each time)
/// and earns its experience in fights alone; the real level table gives the levels. At level 3 the class table teaches
/// spell 144 (`SL` with the whole list, the new spell at place 126, after the `AN` notice), the sheet shows the spell
/// points of the levels, `SB` raises spells at the reference cost (the level held in points), and a raise above the
/// points is refused (`SUE`).
#[test]
fn newborn_learns_the_class_spell_and_raises_spells_after_real_fights_over_sockets() {
    let Some(pack_root) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
    let read = |file: &str| std::fs::read_to_string(Path::new(&pack_root).join("servidor").join(file)).expect(file);
    let dir = std::env::temp_dir().join(format!("server-spells-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let accounts = dir.join("accounts.txt");
    std::fs::write(&accounts, format!("{ACCOUNT}:{PASSWORD}:Tester\n")).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let pack = dir.join("pack");
    let date = seed_pack(&pack, &[BIRTH.0, NPC_843.0]);
    let (exit_cell, arrival) = real_exit(BIRTH.0, NPC_843.0);
    let exits = BTreeMap::from([((BIRTH.0, exit_cell), maps::Exit { map: NPC_843.0, cell: arrival, side: None })]);
    let level_of: BTreeMap<(u32, u8), u32> = read("monstros-fichas.txt")
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            Some(((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?), f.get(2)?.parse().ok()?))
        })
        .collect();
    let class_spells = game_server::spells::ClassSpells::parse(&read("feiticos-classe.txt")).unwrap();
    let starting: Vec<u32> = class_spells.of(BREED.0).iter().map(|s| s.spell).collect();
    let fight_spells: Vec<PackSpell> = read("feiticos.txt")
        .lines()
        .filter(|l| {
            let mut f = l.split(':');
            let (n, lv) = (f.next().unwrap(), f.next().unwrap());
            lv == "1" && n.parse::<u32>().is_ok_and(|n| starting.contains(&n))
        })
        .map(PackSpell::parse)
        .collect();
    PACK_SPELLS.with(|slot| *slot.borrow_mut() = fight_spells);
    let mut clock = None;
    let (login_address, game_port) = start(&accounts, &store, &pack, BIRTH, exits, |game| {
        clock = Some(game.clock.clone());
        let groups: String = read("grupos-mapas.txt").lines().filter(|l| l.starts_with("10295:")).collect();
        let table = game_server::monsters::Table::parse(&read("monstros.txt"), &format!("{groups}\n"))
            .unwrap()
            .with_sheets(&read("monstros-fichas.txt"))
            .unwrap()
            .with_rewards(&read("monstros-recompensas.txt"))
            .unwrap();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
        game.spells.table = game_server::spells::SpellTable::parse(&read("feiticos.txt"))
            .unwrap()
            .with_types(&read("feiticos-tipos.txt"))
            .unwrap()
            .with_required_levels(&read("feiticos-nivel.txt"))
            .unwrap();
        game.spells.classes = game_server::spells::ClassSpells::parse(&read("feiticos-classe.txt")).unwrap();
        game.levels = game_server::experience::Levels::parse(&read("experiencia.txt")).unwrap();
    });
    let clock = clock.expect("the clock handle");
    let (mut game, _) = open_game(&login_address, game_port);
    let (tx, rx) = std::sync::mpsc::channel();
    game.tap = Some(tx);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, NPC_843.0, &date).expect("the grid");
    let entry_grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");
    walk(&mut game, &entry_grid, id, BIRTH.1, exit_cell);
    let mut cell = arrive(&mut game, id, NPC_843.0).expect("my cell");

    // fights against the weakest real group until level 3, the level that teaches the fourth class spell
    let (mut level, mut fights, mut idle) = (1u32, 0u32, 0u32);
    let mut lists: Vec<Vec<retro_protocol::map::LearnedSpell>> = Vec::new();
    let mut sheet = None;
    while level < 3 {
        assert!(fights < WOOL_FIGHTS_CAP, "level {level} after {fights} fights");
        let weakest = group_members(&game.seen)
            .into_iter()
            .min_by_key(|(_, _, m)| m.iter().map(|k| level_of.get(k).copied().unwrap_or(99)).sum::<u32>());
        let Some((_, group_cell, members)) = weakest else {
            idle += 1;
            assert!(idle < 30, "no group came back on 10295");
            rest(&mut game, &clock);
            std::thread::sleep(Duration::from_millis(1100));
            cell = read_content(&mut game, id).unwrap_or(cell);
            continue;
        };
        let (landed, _, outcome) =
            fight_group(&mut game, &grid, id, cell, group_cell, NPC_843.0, Duration::from_secs(30));
        fights += 1;
        assert!(outcome.ended && outcome.alive && outcome.foes_down, "fight {fights} against {members:?} not won");
        cell = landed.expect("my cell");
        while let Ok(m) = rx.try_recv() {
            match m {
                S::LevelUp(n) => level = level.max(n),
                S::Spells(list) => lists.push(list),
                S::Stats(s) => sheet = Some(s),
                _ => {}
            }
        }
        rest(&mut game, &clock);
        cell = read_content(&mut game, id).unwrap_or(cell);
    }
    assert_eq!(level, 3, "the notice of the third level came after {fights} fights");
    assert_eq!(lists.len(), 2, "the SL of the entry and one on the way up, at level 3: {lists:?}");
    assert!(lists[0].iter().all(|s| s.id != 144), "the entry list has no spell 144: {lists:?}");
    let list = &lists[1];
    let want: Vec<u32> = class_spells.at_level(BREED.0, 3).iter().map(|s| s.spell).collect();
    assert!(want.contains(&144), "the class table teaches 144 by level 3");
    assert_eq!(list.len(), want.len(), "the list holds every spell of level 3: {list:?}");
    let new = list.iter().find(|s| s.id == 144).expect("spell 144 in SL");
    // the new spell takes the first place of the bar the other spells leave free
    let taken: Vec<u8> =
        list.iter().filter(|s| s.id != 144).filter_map(|s| u8::from_str_radix(&s.position, 16).ok()).collect();
    let free = (1..=14u8).find(|p| !taken.contains(p)).expect("a free place on the bar");
    assert_eq!((new.level, new.position.clone()), (1, format!("{free:x}")), "the new spell comes at level 1: {list:?}");
    assert!(starting.iter().all(|s| list.iter().any(|l| l.id == *s)), "the starting spells stay: {list:?}");

    // the sheet of the last fight holds the spell points of two levels
    let sheet = sheet.expect("a sheet after the level-up");
    assert_eq!(sheet.spell_points(), Some(2), "one point per level gained");
    let raise = |game: &mut Connection, spell: u32| -> Option<i64> {
        game.send(&[C::BoostSpell(spell)]).unwrap();
        let answer = game
            .wait_for("SUK or SUE", TIMEOUT, |m| matches!(m, S::SpellUpgraded { .. } | S::SpellUpgradeRefused))
            .unwrap();
        if matches!(answer, S::SpellUpgradeRefused) {
            return None;
        }
        let sheet = game.wait_for("As", TIMEOUT, |m| matches!(m, S::Stats(_))).unwrap();
        let S::Stats(sheet) = sheet else { unreachable!() };
        sheet.spell_points()
    };
    // level 1 to 2 costs one point; level 2 to 3 costs two, so with one point left it is refused
    assert_eq!(raise(&mut game, 141), Some(1), "spell 141 to level 2 costs 1 point");
    assert_eq!(raise(&mut game, 141), None, "level 3 costs 2 points and only 1 is left");
    assert_eq!(raise(&mut game, 142), Some(0), "spell 142 to level 2 costs the last point");
    assert_eq!(raise(&mut game, 143), None, "no points left: refused");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real NPC shop next to the Astrub zaap (spec 31): model 605 stands on 7409 cell 295 and sells item 940 (price 1500 in
/// the item table). The character walks the real exits 7411 -> 7410 -> 7409, opens the shop, sells ten of the item at a tenth
/// of the price, buys one back, and a second purchase without the kamas is refused. Kamas and bag are checked in the store.
#[test]
fn character_buys_and_sells_at_the_real_astrub_npc_shop_over_sockets() {
    let route = [(7411, 22, 7410, 458), (7410, 21, 7409, 441)];
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, store, dir)) = real_astrub_session("shop", &[], 5, |game| {
        game.inventories.lock().unwrap().give(NAME, 940, 10, "");
    }) else {
        return;
    };
    // the real map changes over the real grids; the NPC (model 605, cell 295 of 7409) comes from the real NPC table
    let cell = walk_real_route(&mut game, &pack, id, 262, &route);
    assert_eq!(cell, 441);

    // the shop opens with the real price
    game.seen.clear();
    game.send(&[C::ExchangeRequest { kind: 0, target: -1 }]).unwrap();
    game.wait_for("ECK", TIMEOUT, |m| matches!(m, S::ExchangeStarted { kind: 0, .. })).unwrap();
    let offers = match game.wait_for("EL", TIMEOUT, |m| matches!(m, S::ShopOffers(_))).unwrap() {
        S::ShopOffers(offers) => offers,
        other => unreachable!("{other:?}"),
    };
    assert_eq!(offers.len(), 1, "{offers:?}");
    assert_eq!((offers[0].model, offers[0].price), (940, 1500));

    // selling gives a tenth of the price: 4 then 6 units, 150 each
    let bag = store_bag(&store, id);
    let object = bag[0].id;
    assert_eq!((bag[0].model, bag[0].quantity), (940, 10));
    game.send(&[C::ShopSell { item: object, quantity: 4 }]).unwrap();
    game.wait_for("ESK", TIMEOUT, |m| matches!(m, S::SellAccepted)).unwrap();
    assert_eq!(store_kamas(&store, id), 500 + 600);
    game.send(&[C::ShopSell { item: object, quantity: 6 }]).unwrap();
    game.wait_for("ESK", TIMEOUT, |m| matches!(m, S::SellAccepted)).unwrap();
    assert_eq!(store_kamas(&store, id), 500 + 1500);
    assert!(store_bag(&store, id).is_empty(), "the last units leave the bag");

    // buying takes the price and puts the object in the bag
    game.send(&[C::ShopBuy { model: 940, quantity: 1 }]).unwrap();
    game.wait_for("EBK", TIMEOUT, |m| matches!(m, S::BuyAccepted)).unwrap();
    assert_eq!(store_kamas(&store, id), 500);
    let bag = store_bag(&store, id);
    assert_eq!(bag.len(), 1);
    assert_eq!((bag[0].model, bag[0].quantity), (940, 1));

    // 500 kamas do not cover 1500: refused, nothing changes
    game.send(&[C::ShopBuy { model: 940, quantity: 1 }]).unwrap();
    game.wait_for("EBE", TIMEOUT, |m| matches!(m, S::BuyRefused)).unwrap();
    assert_eq!(store_kamas(&store, id), 500);
    assert_eq!(store_bag(&store, id).len(), 1);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A session at the Astrub bank (map 7549, bankers of models 520 and 522 from the real NPC table), reached by the real exits
/// 7411 -> 7412 -> 7413 -> 7414 -> 7549 with the real dialog table; `extra` runs on the server state before it starts.
fn astrub_bank_session(
    name: &str,
    extra: impl FnOnce(&mut GameShared),
) -> Option<(Connection, CharacterId, Arc<Store>, std::path::PathBuf)> {
    let route = [(7411, 456, 7412, 36), (7412, 455, 7413, 35), (7413, 456, 7414, 50), (7414, 142, 7549, 367)];
    let pack = real_pack()?;
    let (mut game, id, store, dir) = real_astrub_session(name, &[], 5, extra)?;
    let cell = walk_real_route(&mut game, &pack, id, 262, &route);
    assert_eq!(cell, 367);
    Some((game, id, store, dir))
}

/// Talks to the first banker and answers 259 (the real answer that opens the bank); returns the price in the question.
fn open_bank_by_dialog(game: &mut Connection) -> String {
    game.seen.clear();
    game.send(&[C::DialogStart(-1)]).unwrap();
    let question = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. } | S::DialogRefused)).unwrap();
    let S::DialogQuestion { question, params, answers } = question else { panic!("no banker dialog: {question:?}") };
    assert_eq!((question, answers), (318, vec![259, 329]));
    game.send(&[C::DialogAnswer { question: 318, answer: 259 }]).unwrap();
    params.join(",")
}

fn store_bank(store: &Arc<Store>, account: &str) -> (i64, Vec<store::ItemRow>) {
    let kept = store.load().unwrap().players;
    let kamas = kept.banks.iter().find(|(a, _)| a == account).map_or(0, |(_, k)| *k);
    (kamas, kept.items.into_iter().filter(|i| i.owner == format!("@{account}")).collect())
}

/// The real bankers of Astrub (map 7549, reached by the real exits): the answer 259 opens the bank, which is free while it
/// is empty; kamas and an item go in, the bank closes, and the next opening costs one kama for the one line it holds.
#[test]
fn character_uses_the_real_astrub_bank_over_sockets() {
    let Some((mut game, id, store, dir)) = astrub_bank_session("bank", |game| {
        game.inventories.lock().unwrap().give(NAME, 940, 5, "");
    }) else {
        return;
    };
    assert_eq!(open_bank_by_dialog(&mut game), "0", "the price in the question: no line yet");
    game.wait_for("ECK", TIMEOUT, |m| matches!(m, S::ExchangeStarted { kind: 5, .. })).unwrap();
    let held = game.wait_for("EL", TIMEOUT, |m| matches!(m, S::BankContents { .. })).unwrap();
    assert!(matches!(held, S::BankContents { ref items, kamas: 0 } if items.is_empty()), "{held:?}");
    assert_eq!(store_kamas(&store, id), 500, "an empty bank is free");

    // deposit 300 kamas and 2 of the 5 items
    game.send(&[C::TradeKamas(300)]).unwrap();
    game.wait_for("EsKG", TIMEOUT, |m| matches!(m, S::BankKamas(300))).unwrap();
    let object = store_bag(&store, id)[0].id;
    game.send(&[C::TradeItem { add: true, item: object, quantity: 2 }]).unwrap();
    game.wait_for("EsKO", TIMEOUT, |m| matches!(m, S::BankItem(i) if i.quantity == 2 && i.model == Some(940))).unwrap();
    assert_eq!(store_kamas(&store, id), 200);
    let (bank_kamas, vault) = store_bank(&store, ACCOUNT);
    assert_eq!((bank_kamas, vault.len(), vault[0].quantity), (300, 1, 2));
    assert_eq!(store_bag(&store, id)[0].quantity, 3);
    game.send(&[C::ExchangeLeave]).unwrap();
    game.wait_for("EV", TIMEOUT, |m| matches!(m, S::ExchangeEnded(_))).unwrap();

    // reopening: one line, one kama, paid by the character; the contents come back
    assert_eq!(open_bank_by_dialog(&mut game), "1", "the price in the question: one line");
    game.wait_for("Im020", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "020")).unwrap();
    let held = game.wait_for("EL", TIMEOUT, |m| matches!(m, S::BankContents { .. })).unwrap();
    let S::BankContents { items, kamas } = held else { unreachable!() };
    assert_eq!((kamas, items.len(), items[0].model, items[0].quantity), (300, 1, 940, 2));
    assert_eq!(store_kamas(&store, id), 199, "the opening took one kama");
    assert_eq!(store_bank(&store, ACCOUNT).0, 300);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The bank stays closed when neither the character (500 kamas) nor the bank (none) can pay the price of 501 lines.
#[test]
fn bank_of_astrub_refuses_when_there_are_no_kamas_for_the_price_over_sockets() {
    let Some((mut game, id, store, dir)) = astrub_bank_session("bank-refused", |game| {
        let mut inventories = game.inventories.lock().unwrap();
        for line in 0..501 {
            inventories.give(&format!("@{ACCOUNT}"), 940, 1, &format!("7d#{line}#0#0#0d0+{line}"));
        }
    }) else {
        return;
    };
    assert_eq!(open_bank_by_dialog(&mut game), "501");
    let refused = game.wait_for("M110", TIMEOUT, |m| matches!(m, S::BankCostRefused(501))).unwrap();
    assert!(matches!(refused, S::BankCostRefused(501)));
    assert!(game.seen.iter().all(|m| !matches!(m, S::BankContents { .. })), "the bank did not open");
    assert_eq!(store_kamas(&store, id), 500, "nothing was taken");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

fn store_kamas(store: &Arc<Store>, id: CharacterId) -> u64 {
    game_server::persist::load(store.clone()).unwrap().characters.get(id).expect("the character is stored").kamas
}

fn store_bag(store: &Arc<Store>, id: CharacterId) -> Vec<store::ItemRow> {
    let kept = store.load().unwrap().players;
    let name = kept.characters.iter().find(|c| c.number as i64 == id.0).expect("the character is stored").name.clone();
    kept.items.into_iter().filter(|i| i.owner == name).collect()
}

/// The shoemaker of Astrub (map 7616, the NPC of model 597 with the real dialog table), reached by the real exits over the
/// real session (`real_astrub_session`: every grid, NPC row, dialog, item, recipe and job table of the pack). The real work
/// table (interactive object 7011, offering the skills 13 and 14) stands on cell 282 of the map; the real recipes and
/// workshop objects are the pack's (the boots of item 297 among them), with `lots` batches of their ingredients in the
/// bag; `known` jobs are learned before the start.
fn shoemaker_session(
    name: &str,
    lots: u32,
    known: &[(u32, u32)],
) -> Option<(Connection, CharacterId, Arc<Store>, std::path::PathBuf, game_server::Clock)> {
    let pack = real_pack()?;
    let mut clock = None;
    let (mut game, id, store, dir) = real_astrub_session(name, &[], 5, |game| {
        clock = Some(game.clock.clone());
        for &(job, level) in known {
            game.gathering.lock().unwrap().jobs.learn(1, job, level, 0);
        }
        if lots > 0 {
            let mut bag = game.inventories.lock().unwrap();
            bag.give(NAME, 883, lots, "");
            bag.give(NAME, 881, lots, "");
        }
    })?;
    let route = real_route(&pack, 7411, 262, 7616);
    let cell = walk_real_route(&mut game, &pack, id, 262, &route);
    assert_eq!(cell, 340);
    Some((game, id, store, dir, clock.expect("the clock handle")))
}

/// Talks to the shoemaker and picks the answer that teaches the job (the real question 2403, answer 2044).
fn ask_shoemaker_for_the_job(game: &mut Connection) {
    game.seen.clear();
    game.send(&[C::DialogStart(-1)]).unwrap();
    let question = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. } | S::DialogRefused)).unwrap();
    let S::DialogQuestion { question, answers, .. } = question else { panic!("no shoemaker dialog: {question:?}") };
    assert_eq!((question, answers), (2403, vec![2043, 2044]));
    game.send(&[C::DialogAnswer { question: 2403, answer: 2044 }]).unwrap();
}

/// The real shoemaker of Astrub (map 7616) teaches the job 15 by the dialog: the game messages of a learned job, then the
/// next question; at the real work table the character crafts the real level 1 boots (item 297) from 883 and 881 and the
/// job gets experience, in the bag and in the store.
#[test]
fn character_learns_a_job_from_the_real_astrub_shoemaker_and_crafts_over_sockets() {
    let Some((mut game, id, store, dir, clock)) = shoemaker_session("shoemaker", 8, &[]) else {
        return;
    };
    ask_shoemaker_for_the_job(&mut game);
    game.wait_for(
        "Im02",
        TIMEOUT,
        |m| matches!(m, S::Info { code, params } if code == "02" && params.as_deref() == Some("15")),
    )
    .unwrap();
    let skills = game.wait_for("JS", TIMEOUT, |m| matches!(m, S::JobSkills(_))).unwrap();
    let S::JobSkills(list) = skills else { unreachable!() };
    assert!(list.iter().any(|j| j.job == 15 && j.skills.iter().any(|s| s.skill == 13)), "{list:?}");
    let progress = game.wait_for("JX", TIMEOUT, |m| matches!(m, S::JobProgress(_))).unwrap();
    let S::JobProgress(list) = progress else { unreachable!() };
    assert_eq!((list[0].job, list[0].level, list[0].experience.1), (15, 1, 0), "a new job starts at level 1");
    game.wait_for("DQ 2405", TIMEOUT, |m| matches!(m, S::DialogQuestion { question: 2405, .. })).unwrap();
    game.send(&[C::DialogEnd]).unwrap();

    // the work table opens the workshop of the new job; the recipe is put from the bag and made (the chance at level 1 is
    // 50%: a failed try takes the ingredients and gives experience too, so the lots allow a few tries)
    game.send(&[C::UseSkill { cell: CellId(282), skill: 13 }]).unwrap();
    game.wait_for("ECK", TIMEOUT, |m| matches!(m, S::CraftStarted { skill: 13, .. })).unwrap();
    let mut tries = 0;
    let made = loop {
        tries += 1;
        assert!(tries <= 8, "no boots in 8 tries");
        for model in [883, 881] {
            let object = store_bag(&store, id).iter().find(|i| i.model == model).expect("the ingredient").id;
            game.send(&[C::TradeItem { add: true, item: object, quantity: 1 }]).unwrap();
            game.wait_for("EMKO", TIMEOUT, |m| matches!(m, S::TradeItem { mine: true, .. })).unwrap();
        }
        game.send(&[C::TradeReady]).unwrap();
        clock.advance(1_000);
        let result = game.wait_for("Ec", TIMEOUT, |m| matches!(m, S::CraftResult(_))).unwrap();
        let progress = game.wait_for("JX", TIMEOUT, |m| matches!(m, S::JobProgress(_))).unwrap();
        let S::JobProgress(list) = progress else { unreachable!() };
        assert_eq!(list[0].job, 15);
        assert!(list[0].experience.1 > 0, "the craft gave job experience: {list:?}");
        match result {
            S::CraftResult(retro_protocol::inventory::CraftResult::Made(item)) => break item,
            S::CraftResult(retro_protocol::inventory::CraftResult::Failed) => {}
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(made, 297);
    let bag = store_bag(&store, id);
    let count = |model: u32| bag.iter().filter(|i| i.model == model).map(|i| i.quantity).sum::<u32>();
    assert_eq!((count(297), count(883), count(881)), (1, 8 - tries, 8 - tries), "the boots in, the ingredients out");
    let kept = store.load().unwrap().players.jobs;
    let (_, jobs) = kept.iter().find(|(c, _)| *c == 1).expect("the jobs of the character are stored");
    assert!(jobs.iter().any(|(job, xp)| *job == 15 && *xp > 0), "{jobs:?}");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The shoemaker refuses with the game message when the character already has three common jobs (the check comes before
/// the level check), and when the job is known; nothing is learned.
#[test]
fn real_astrub_shoemaker_refuses_a_fourth_job_over_sockets() {
    let Some((mut game, id, store, dir, _)) = shoemaker_session("shoemaker-full", 0, &[(2, 1), (24, 1), (25, 1)])
    else {
        return;
    };
    ask_shoemaker_for_the_job(&mut game);
    game.wait_for("Im19", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "19")).unwrap();
    assert!(!game.seen.iter().any(|m| matches!(m, S::JobSkills(_) | S::JobProgress(_))), "nothing learned");
    let kept = store.load().unwrap().players.jobs;
    let jobs: Vec<u32> = kept
        .iter()
        .find(|(c, _)| *c == id.0 as u64)
        .map(|(_, j)| j.iter().map(|(job, _)| *job).collect())
        .unwrap_or_default();
    assert!(!jobs.contains(&15), "{jobs:?}");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Both connections, the character ids, the store and the temporary folder of a trade test.
type TradeSession = (Connection, Connection, [CharacterId; 2], Arc<Store>, std::path::PathBuf);

/// Two accounts with a character each on the real Astrub zaap map (7411), each with a bag: the first has 3 objects of model
/// 940 and 500 kamas, the second 2 of model 1000 and 100 kamas. Returns both connections, the character ids and the store.
fn astrub_trade_session(name: &str) -> Option<TradeSession> {
    let item = |owner: &str, id: u32, model: u32, quantity: u32| store::ItemRow {
        owner: owner.into(),
        id,
        model,
        quantity,
        position: None,
        effects: String::new(),
        well: 0,
    };
    let players = store::Players {
        characters: vec![
            real_character(1, ACCOUNT, NAME, 5, (7411, 262), 500),
            real_character(2, "acct2", "Parceiro", 5, (7411, 262), 100),
        ],
        items: vec![item(NAME, 1, 940, 3), item("Parceiro", 2, 1000, 2)],
        ..store::Players::default()
    };
    let accounts = format!("{ACCOUNT}:{PASSWORD}:Tester\nacct2:pass2:Other\n");
    let (login_address, game_port, store, dir) = real_server(&format!("trade-{name}"), players, &accounts, |_| {})?;
    let (mut first, list) = open_game(&login_address, game_port);
    let one = list[0].id;
    select(&mut first, one);
    enter_map(&mut first, one);
    let (mut second, list) = open_game_as(&login_address, game_port, "acct2", "pass2");
    let two = list[0].id;
    select(&mut second, two);
    enter_map(&mut second, two);
    Some((first, second, [one, two], store, dir))
}

/// Opens a trade: the first asks (ER, kind 1), the second accepts (EA) and both get ECK.
fn open_trade(first: &mut Connection, second: &mut Connection, ids: [CharacterId; 2]) {
    first.send(&[C::ExchangeRequest { kind: 1, target: ids[1].0 }]).unwrap();
    second.wait_for("ERK", TIMEOUT, |m| matches!(m, S::ExchangeAsked { kind: 1, .. })).unwrap();
    second.send(&[C::ExchangeAccept]).unwrap();
    first.wait_for("ECK", TIMEOUT, |m| matches!(m, S::ExchangeStarted { kind: 1, .. })).unwrap();
    second.wait_for("ECK", TIMEOUT, |m| matches!(m, S::ExchangeStarted { kind: 1, .. })).unwrap();
}

/// Two players of the Astrub zaap map trade objects and kamas over sockets: the offers show on the other side, changing an
/// offer after a ready mark takes the marks back, and the swap happens only when both are ready, in the store.
#[test]
fn two_players_trade_objects_and_kamas_in_astrub_over_sockets() {
    let Some((mut first, mut second, ids, store, dir)) = astrub_trade_session("swap") else { return };
    open_trade(&mut first, &mut second, ids);

    first.send(&[C::TradeItem { add: true, item: 1, quantity: 2 }]).unwrap();
    second
        .wait_for("EmKO", TIMEOUT, |m| matches!(m, S::TradeItem { mine: false, item, .. } if item.model == Some(940)))
        .unwrap();
    first.send(&[C::TradeKamas(40)]).unwrap();
    second.wait_for("EmKG", TIMEOUT, |m| matches!(m, S::TradeKamas { mine: false, kamas: 40 })).unwrap();
    second.send(&[C::TradeItem { add: true, item: 2, quantity: 1 }]).unwrap();
    first
        .wait_for("EmKO", TIMEOUT, |m| matches!(m, S::TradeItem { mine: false, item, .. } if item.model == Some(1000)))
        .unwrap();
    second.send(&[C::TradeKamas(15)]).unwrap();
    first.wait_for("EmKG", TIMEOUT, |m| matches!(m, S::TradeKamas { mine: false, kamas: 15 })).unwrap();

    // the first confirms, then changes its offer: its mark is taken back for both and nothing is swapped
    first.send(&[C::TradeReady]).unwrap();
    second.wait_for("EK1", TIMEOUT, |m| matches!(m, S::TradeReady { ready: true, .. })).unwrap();
    first.send(&[C::TradeKamas(50)]).unwrap();
    first
        .wait_for("EK0", TIMEOUT, |m| matches!(m, S::TradeReady { ready: false, player } if *player == ids[0].0))
        .unwrap();
    second
        .wait_for("EK0", TIMEOUT, |m| matches!(m, S::TradeReady { ready: false, player } if *player == ids[0].0))
        .unwrap();
    assert_eq!(store_kamas(&store, ids[0]), 500, "nothing moved yet");

    // the second confirms, still not both; then the first confirms again and the swap is done
    second.send(&[C::TradeReady]).unwrap();
    first
        .wait_for("EK1", TIMEOUT, |m| matches!(m, S::TradeReady { ready: true, player } if *player == ids[1].0))
        .unwrap();
    assert_eq!(store_kamas(&store, ids[1]), 100, "one mark is not a trade");
    first.send(&[C::TradeReady]).unwrap();
    first.wait_for("EV", TIMEOUT, |m| matches!(m, S::ExchangeEnded(_))).unwrap();
    second.wait_for("EV", TIMEOUT, |m| matches!(m, S::ExchangeEnded(_))).unwrap();

    assert_eq!((store_kamas(&store, ids[0]), store_kamas(&store, ids[1])), (500 - 50 + 15, 100 - 15 + 50));
    let mine: Vec<(u32, u32)> = store_bag(&store, ids[0]).iter().map(|i| (i.model, i.quantity)).collect();
    assert_eq!(mine.len(), 2, "{mine:?}");
    assert!(mine.contains(&(940, 1)) && mine.contains(&(1000, 1)), "{mine:?}");
    let theirs: Vec<(u32, u32)> = store_bag(&store, ids[1]).iter().map(|i| (i.model, i.quantity)).collect();
    assert_eq!(theirs.len(), 2, "{theirs:?}");
    assert!(theirs.contains(&(940, 2)) && theirs.contains(&(1000, 1)), "{theirs:?}");
    drop((first, second));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A refused invitation (EV by the asked one) and a trade left in the middle (EV after offers and a ready mark) change
/// nothing in the store, and both sides are told.
#[test]
fn a_refused_or_cancelled_trade_in_astrub_changes_nothing_over_sockets() {
    let Some((mut first, mut second, ids, store, dir)) = astrub_trade_session("cancel") else { return };
    let before = store.load().unwrap().players;

    // refused before it starts
    first.send(&[C::ExchangeRequest { kind: 1, target: ids[1].0 }]).unwrap();
    second.wait_for("ERK", TIMEOUT, |m| matches!(m, S::ExchangeAsked { kind: 1, .. })).unwrap();
    second.send(&[C::ExchangeLeave]).unwrap();
    first.wait_for("EV", TIMEOUT, |m| matches!(m, S::ExchangeEnded(_))).unwrap();
    second.wait_for("EV", TIMEOUT, |m| matches!(m, S::ExchangeEnded(_))).unwrap();
    assert_eq!(store.load().unwrap().players, before);

    // left after the offers and one ready mark
    open_trade(&mut first, &mut second, ids);
    first.send(&[C::TradeItem { add: true, item: 1, quantity: 3 }]).unwrap();
    first.send(&[C::TradeKamas(500)]).unwrap();
    first.send(&[C::TradeReady]).unwrap();
    second.wait_for("EK1", TIMEOUT, |m| matches!(m, S::TradeReady { ready: true, .. })).unwrap();
    second.send(&[C::ExchangeLeave]).unwrap();
    second.wait_for("EV", TIMEOUT, |m| matches!(m, S::ExchangeEnded(_))).unwrap();
    first.wait_for("EV", TIMEOUT, |m| matches!(m, S::ExchangeEnded(_))).unwrap();
    assert_eq!(store.load().unwrap().players, before);
    drop((first, second));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The zaapi of Bonta over sockets (spec 41 section 24), on the real server state (`real_server`: the real zaapi table and
/// the real maps 2214, 2221 and 4549): the zaapi objects stand on cells 529, 228 and 530 (graphics 7030 and 7031) and the
/// character arrives on the cell below (the object cell plus 18). The character stands in 2214 on cell 547 with `kamas`
/// kamas. Returns the connection, its number, the store and the folder, or None when the pack is not there.
fn zaapi_session(name: &str, kamas: u64) -> Option<(Connection, CharacterId, Arc<Store>, std::path::PathBuf)> {
    let players = store::Players {
        characters: vec![real_character(1, ACCOUNT, NAME, 5, (2214, 547), kamas)],
        ..store::Players::default()
    };
    let (login_address, game_port, store, dir) =
        real_server(&format!("zaapi-{name}"), players, &format!("{ACCOUNT}:{PASSWORD}:Tester\n"), |_| {})?;
    let (mut game, list) = open_game(&login_address, game_port);
    let id = list[0].id;
    select(&mut game, id);
    let (map, cell) = enter_map(&mut game, id);
    assert_eq!((map, cell), (2214, Some(547)));
    Some((game, id, store, dir))
}

/// Uses the zaapi object of Bonta 2214 (cell 529, skill 157).
fn use_zaapi_object(game: &mut Connection) {
    game.send(&[C::UseSkill { cell: CellId(529), skill: 157 }]).unwrap();
}

fn zaapi_list_of(game: &mut Connection) -> String {
    match game.wait_for("Wc", TIMEOUT, |m| matches!(m, S::ZaapiList(_))).unwrap() {
        S::ZaapiList(text) => text,
        other => unreachable!("{other:?}"),
    }
}

/// The zaapi list shows the 38 zaapi maps of Bonta at twenty kamas (the neutral price), and the trip to 2221 takes the
/// twenty kamas, changes the map to the cell below the destination zaapi and is stored.
#[test]
fn newborn_uses_the_bonta_zaapi_to_travel_over_sockets() {
    let Some((mut game, id, store, dir)) = zaapi_session("trip", 500) else { return };
    use_zaapi_object(&mut game);
    let list = zaapi_list_of(&mut game);
    let entries: Vec<&str> = list.split('|').collect();
    assert_eq!(entries[0], "2214", "the list starts with the map of the zaapi: {list}");
    assert_eq!(entries.len(), 1 + 38, "the 38 zaapi of Bonta: {list}");
    assert_eq!(&entries[1..4], ["2214;20", "2221;20", "4074;20"], "{list}");
    assert!(entries[1..].iter().all(|e| e.ends_with(";20")), "{list}");
    assert!(!list.contains("4549"), "no zaapi of Brakmar in the list: {list}");
    game.send(&[C::ZaapiUse(2221)]).unwrap();
    let changed = game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
    assert!(matches!(changed, S::MapData { map: m, .. } if m.0 == 2221), "{changed:?}");
    game.wait_for("Wv", TIMEOUT, |m| matches!(m, S::ZaapiClosed)).unwrap();
    assert_eq!(read_content(&mut game, id), Some(246), "the cell below the zaapi of 2221");
    let kept = game_server::persist::load(store).unwrap();
    assert_eq!(kept.characters.get(id).expect("the character is stored").kamas, 480, "20 kamas were taken");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Without the twenty kamas the trip does not happen: the kamas and the map stay, and the list stays open.
#[test]
fn newborn_without_kamas_cannot_use_the_bonta_zaapi_over_sockets() {
    let Some((mut game, id, store, dir)) = zaapi_session("poor", 19) else { return };
    use_zaapi_object(&mut game);
    zaapi_list_of(&mut game);
    game.seen.clear();
    game.send(&[C::ZaapiUse(2221)]).unwrap();
    // the same answer as a second opening proves the server is still on 2214 and still answering
    use_zaapi_object(&mut game);
    zaapi_list_of(&mut game);
    assert!(!game.seen.iter().any(|m| matches!(m, S::MapData { .. })), "no map change: {:?}", game.seen);
    let kept = game_server::persist::load(store).unwrap();
    assert_eq!(kept.characters.get(id).expect("stored").kamas, 19);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A zaapi of the other city (Brakmar, 4549) is not on the list of Bonta: the trip is refused (`WUE`) and nothing is paid.
#[test]
fn newborn_cannot_use_the_bonta_zaapi_to_reach_brakmar_over_sockets() {
    let Some((mut game, id, store, dir)) = zaapi_session("other-city", 500) else { return };
    use_zaapi_object(&mut game);
    zaapi_list_of(&mut game);
    game.send(&[C::ZaapiUse(4549)]).unwrap();
    game.wait_for("WUE", TIMEOUT, |m| matches!(m, S::ZaapRefused)).unwrap();
    assert!(!game.seen.iter().any(|m| matches!(m, S::MapData { .. })), "no map change: {:?}", game.seen);
    game.send(&[C::ZaapiLeave]).unwrap();
    // a closed list answers no trip any more
    game.send(&[C::ZaapiUse(2221)]).unwrap();
    use_zaapi_object(&mut game);
    zaapi_list_of(&mut game);
    assert!(!game.seen.iter().any(|m| matches!(m, S::MapData { .. })), "still on 2214: {:?}", game.seen);
    let kept = game_server::persist::load(store).unwrap();
    assert_eq!(kept.characters.get(id).expect("stored").kamas, 500);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whether `seen` holds an experience notice (the step reward was paid).
fn paid(seen: &[S]) -> bool {
    seen.iter().any(|m| matches!(m, S::Info { code, .. } if code == "08"))
}

/// The notices that must be in `seen`.
fn assert_notices(seen: &[S], wanted: &[(&str, &str)]) {
    for (code, params) in wanted {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
}

/// Puts the rules `scripts` written here in the dialogs of the real server state (the pack's own rules of the NPCs are left
/// out, as in the other quest tests).
fn set_rules(game: &mut GameShared, scripts: &str) {
    game.dialogs.scripts = game_server::scripts::Scripts::parse(scripts).unwrap();
}

/// Puts `bag` in the bag of the character.
fn fill_bag(game: &mut GameShared, bag: &[(u32, u32)]) {
    for &(model, count) in bag {
        game.inventories.lock().unwrap().give(NAME, model, count, "");
    }
}

/// Opens the dialog of the NPC `model` of `map`, checks its first question and leaves; returns the messages seen.
fn listen_at(game: &mut Connection, map: u32, model: u32, question: u32) -> Vec<S> {
    quest_listen_to(game, real_actor(map, model), question)
}

/// Quest 15 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `saidas.txt`): four talks. The first talk to NPC
/// 489 (7441, question 2145) starts the quest and marks the talk of step 45, which pays 600 XP and opens step 49; the
/// talks to 474 (7412, 2140) and 493 (7415, 2143) mark the two objectives of step 49 (1200 XP, in any order) and the
/// talk to 481 (7442, 2111) pays step 51 (1200 XP and item 6786) and ends the quest (056). The character walks the real
/// map changes over the real grids (`real_astrub_session`). Stand-ins: the pack has no giver, no start answer and no
/// script for these NPCs (the dialog actions of the table start none of the four quests), so the rule written here
/// starts the quest on the first talk to 489 while it is available.
#[test]
fn character_plays_quest_15_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest15", &[], 5, |game| {
        set_rules(game, "489|avail:15|0|quest:15;ask:2145\n");
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7441]);
    let seen = listen_at(&mut game, 7441, 489, 2145);
    assert_notices(&seen, &[("054", "15"), ("055", "15"), ("08", "600")]);
    let text = quest_steps_text(&mut game, 15);
    assert!(text.starts_with("15;0;0|49|85,0;103,0|"), "step 49 is open: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7441, cell, &[7412]);
    let seen = listen_at(&mut game, 7412, 474, 2140);
    assert!(!paid(&seen), "{seen:?}");
    cell = walk_real_maps(&mut game, &pack, id, 7412, cell, &[7415]);
    let seen = listen_at(&mut game, 7415, 493, 2143);
    assert_notices(&seen, &[("055", "15"), ("08", "1200")]);
    let text = quest_steps_text(&mut game, 15);
    assert!(text.starts_with("15;0;0|51|87,0|"), "step 51 is open: {text}");

    let _ = walk_real_maps(&mut game, &pack, id, 7415, cell, &[7442]);
    let seen = listen_at(&mut game, 7442, 481, 2111);
    assert_notices(&seen, &[("055", "15"), ("056", "15"), ("08", "1200"), ("021", "1~6786")]);
    assert!(text_finished(&mut game, 15), "15 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 16 over real sockets: the first talk to NPC 492 (7396, question 1998) starts the quest and marks the talk of
/// step 44 (600 XP, item 6798); the item goes to 486 (7516, 2030) for step 46 (1200 XP), then 6803 goes to 479 (7361,
/// 2248) and to 492 again for step 47, which pays 1200 XP and the item 6781 and ends the quest (056). Real map changes
/// over the real grids. Stand-ins: the rule written here starts the quest on the first talk to 492 and each delivery rule
/// confirms its bring objective; the pack names no giver of the item 6803, which is in the bag from the start.
#[test]
fn character_plays_quest_16_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest16", &[], 5, |game| {
        set_rules(
            game,
            "492|avail:16|0|quest:16;ask:1998\n492|step:16:47|0|bring:16;obj:16:275;ask:1998;else;ask:1998\n486|step:16:46|0|bring:16;obj:16:79;ask:2030;else;ask:2030\n479|step:16:47|0|bring:16;obj:16:84;ask:2248;else;ask:2248\n",
        );
        fill_bag(game, &[(6803, 2)]);
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7396]);
    let seen = listen_at(&mut game, 7396, 492, 1998);
    assert_notices(&seen, &[("054", "16"), ("055", "16"), ("08", "600"), ("021", "1~6798")]);
    let text = quest_steps_text(&mut game, 16);
    assert!(text.starts_with("16;0;0|46|79,0|"), "step 46 is open: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7396, cell, &[7516]);
    let seen = listen_at(&mut game, 7516, 486, 2030);
    assert_notices(&seen, &[("022", "1~6798"), ("055", "16"), ("08", "1200")]);
    let text = quest_steps_text(&mut game, 16);
    assert!(text.starts_with("16;0;0|47|84,0;275,0|"), "step 47 is open: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7516, cell, &[7361]);
    let seen = listen_at(&mut game, 7361, 479, 2248);
    assert_notices(&seen, &[("022", "1~6803")]);
    assert!(!paid(&seen), "{seen:?}");

    let _ = walk_real_maps(&mut game, &pack, id, 7361, cell, &[7396]);
    let seen = listen_at(&mut game, 7396, 492, 1998);
    assert_notices(&seen, &[("022", "1~6803"), ("055", "16"), ("056", "16"), ("08", "1200"), ("021", "1~6781")]);
    assert!(text_finished(&mut game, 16), "16 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 38 over real sockets: the first talk to NPC 479 (7361, question 2248) starts the quest and marks the talk of
/// step 93 (1200 XP, item 6849); the item goes to 485 (7443, 2241) and the talk to 497 (7545, 2221) pays step 94
/// (1800 XP, item 6785) and ends the quest (056). Real map changes over the real grids. Stand-ins: the rule written here
/// starts the quest on the first talk to 479 and the delivery rule confirms the bring objective.
#[test]
fn character_plays_quest_38_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest38", &[], 5, |game| {
        set_rules(
            game,
            "479|avail:38|0|quest:38;ask:2248\n485|step:38:94|0|bring:38;obj:38:184;ask:2241;else;ask:2241\n",
        );
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7361]);
    let seen = listen_at(&mut game, 7361, 479, 2248);
    assert_notices(&seen, &[("054", "38"), ("055", "38"), ("08", "1200"), ("021", "1~6849")]);
    let text = quest_steps_text(&mut game, 38);
    assert!(text.starts_with("38;0;0|94|184,0;185,0|"), "step 94 is open: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7361, cell, &[7443]);
    let seen = listen_at(&mut game, 7443, 485, 2241);
    assert_notices(&seen, &[("022", "1~6849")]);
    assert!(!paid(&seen), "{seen:?}");

    let _ = walk_real_maps(&mut game, &pack, id, 7443, cell, &[7545]);
    let seen = listen_at(&mut game, 7545, 497, 2221);
    assert_notices(&seen, &[("055", "38"), ("056", "38"), ("08", "1800"), ("021", "1~6785")]);
    assert!(text_finished(&mut game, 38), "38 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 39 over real sockets: the first talk to NPC 484 (7377, question 2210) starts the quest and marks the first
/// talk of step 102; the talk to 485 (7443, 2241) marks the second and pays the step (1200 XP, item 6853); the talk to
/// 496 (7395, 2064) and the delivery of 6853 to 492 (7396, 1998) pay step 104 (1800 XP, item 6782) and end the quest
/// (056). Real map changes over the real grids. Stand-ins: the rule written here starts the quest on the first talk to
/// 484 and the delivery rule confirms the bring objective.
#[test]
fn character_plays_quest_39_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest39", &[], 5, |game| {
        set_rules(
            game,
            "484|avail:39|0|quest:39;ask:2210\n492|step:39:104|0|bring:39;obj:39:197;ask:1998;else;ask:1998\n",
        );
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7377]);
    let seen = listen_at(&mut game, 7377, 484, 2210);
    assert_notices(&seen, &[("054", "39")]);
    assert!(!paid(&seen), "{seen:?}");
    let text = quest_steps_text(&mut game, 39);
    assert!(text.starts_with("39;0;0|102|"), "39 starts on step 102: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7377, cell, &[7443]);
    let seen = listen_at(&mut game, 7443, 485, 2241);
    assert_notices(&seen, &[("055", "39"), ("08", "1200"), ("021", "1~6853")]);
    let text = quest_steps_text(&mut game, 39);
    assert!(text.starts_with("39;0;0|104|196,0;197,0|"), "step 104 is open: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7443, cell, &[7395]);
    let seen = listen_at(&mut game, 7395, 496, 2064);
    assert!(!paid(&seen), "{seen:?}");
    let _ = walk_real_maps(&mut game, &pack, id, 7395, cell, &[7396]);
    let seen = listen_at(&mut game, 7396, 492, 1998);
    assert_notices(&seen, &[("022", "1~6853"), ("055", "39"), ("056", "39"), ("08", "1800"), ("021", "1~6782")]);
    assert!(text_finished(&mut game, 39), "39 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 7 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `saidas.txt`): the first talk to NPC 475 starts the
/// quest and marks the talk of step 20 (600 XP, 054, 055); the talk to 478 (7442, question 1979) pays step 22 (1200 XP);
/// the delivery of item 6779 to 475 pays step 24 (1200 XP and the item 6784) and ends the quest (056). Real map changes
/// over the real grids. Stand-ins: NPC 475 is in no map of `npcs.txt`, so it stands on 7411 (cell 200, after the real NPCs
/// of the map) with the first question 2012 of the NPC 473 (a row and a line written here), the rule written here starts
/// the quest on the first talk to it while it is available, and the pack names no giver of the item 6779, which is in the
/// bag from the start.
#[test]
fn character_plays_quest_7_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest7", &[], 5, |game| {
        let rows = pack_file("npcs.txt") + "7411:200:1:475:40:100:0:-1:-1:-1:,,,,:-1\n";
        game.npcs = game_server::npcs::Npcs::parse(&rows).unwrap();
        game.dialogs = game_server::dialogs::Dialogs::parse(&(pack_file("dialogos.txt") + "N475:2012\n")).unwrap();
        set_rules(game, "475|avail:7|0|quest:7;ask:2012\n");
        fill_bag(game, &[(6779, 1)]);
    }) else {
        return;
    };
    // the NPC written here comes after the real ones of 7411
    let stranger = -(pack_file("npcs.txt").lines().filter(|l| l.starts_with("7411:")).count() as i64) - 1;
    let seen = quest_listen_to(&mut game, stranger, 2012);
    assert_notices(&seen, &[("054", "7"), ("055", "7"), ("08", "600")]);
    let text = quest_steps_text(&mut game, 7);
    assert!(text.starts_with("7;0;0|22|49,0|"), "step 22 is open: {text}");

    let cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7442]);
    let seen = listen_at(&mut game, 7442, 478, 1979);
    assert_notices(&seen, &[("055", "7"), ("08", "1200")]);
    let text = quest_steps_text(&mut game, 7);
    assert!(text.starts_with("7;0;0|24|52,0|"), "step 24 is open: {text}");

    let _ = walk_real_maps(&mut game, &pack, id, 7442, cell, &[7411]);
    let seen = quest_listen_to(&mut game, stranger, 2012);
    assert_notices(&seen, &[("022", "1~6779"), ("055", "7"), ("056", "7"), ("08", "1200"), ("021", "1~6784")]);
    assert!(text_finished(&mut game, 7), "7 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 20 over real sockets: the first talk to NPC 482 (7511, question 2163) starts the quest and marks the talk of
/// step 67 (no reward), which opens step 68; the talks to 484 (7377, 2210) and again to 482 pay it (1200 XP); the talk to
/// 494 (7427, 2028) pays step 69 (900 XP and the item 6780); a real group of 7607 holds two 52, beaten alone, and a last
/// talk to 494 pays step 76 (900 XP) and ends the quest (056). Real map changes over the real grids. Stand-ins: the pack
/// names no giver and no dialog action starts it, so the rule written here starts it on the first talk to 482; the draw of
/// the groups of 7607 keeps only the 52, two to a group (`pack_group_lines_with`).
#[test]
fn character_plays_quest_20_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_leveled_session("quest20", 80, |game| {
        set_rules(game, "482|avail:20|0|quest:20;ask:2163\n");
        monsters_with_groups(game, &pack_group_lines(&[7607]), "", &[]);
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7511]);
    let seen = listen_at(&mut game, 7511, 482, 2163);
    assert_notices(&seen, &[("054", "20"), ("055", "20")]);
    assert!(!paid(&seen), "{seen:?}");
    let text = quest_steps_text(&mut game, 20);
    assert!(text.starts_with("20;0;0|68|122,0;123,0|"), "step 68 is open: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7511, cell, &[7377]);
    let seen = listen_at(&mut game, 7377, 484, 2210);
    assert!(!paid(&seen), "{seen:?}");
    cell = walk_real_maps(&mut game, &pack, id, 7377, cell, &[7511]);
    let seen = listen_at(&mut game, 7511, 482, 2163);
    assert_notices(&seen, &[("055", "20"), ("08", "1200")]);
    cell = walk_real_maps(&mut game, &pack, id, 7511, cell, &[7427]);
    let seen = listen_at(&mut game, 7427, 494, 2028);
    assert_notices(&seen, &[("055", "20"), ("08", "900"), ("021", "1~6780")]);
    let text = quest_steps_text(&mut game, 20);
    assert!(text.starts_with("20;0;0|76|137,0;139,0|"), "step 76 is open: {text}");

    // a real group of 7607 with two 52 (other groups are fought first while the draw gives none)
    let arrival = walk_real_maps(&mut game, &pack, id, 7427, cell, &[7607]);
    let grid_7607 = real_grid(&pack, 7607);
    let (arrival, group_cell, members) = group_where(
        &mut game,
        &grid_7607,
        id,
        7607,
        arrival,
        &|m| m.iter().filter(|(model, _)| *model == 52).count() >= 2,
        8,
    );
    let (landed, _, outcome) =
        fight_group(&mut game, &grid_7607, id, arrival, group_cell, 7607, Duration::from_secs(120));
    assert!(outcome.ended && outcome.alive && outcome.foes_down, "the group {members:?} is beaten");
    let text = quest_steps_text(&mut game, 20);
    assert!(text.starts_with("20;0;0|76|137,1;139,0|"), "the two 52 are marked: {text}");

    let _ = walk_real_maps(&mut game, &pack, id, 7607, landed.expect("my cell"), &[7427]);
    let seen = listen_at(&mut game, 7427, 494, 2028);
    assert_notices(&seen, &[("055", "20"), ("056", "20"), ("08", "900")]);
    assert!(text_finished(&mut game, 20), "20 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 21 over real sockets: six deliveries between NPCs 482 (7511, question 2163), 486 (7516, 2030) and 495 (7446, 7143).
/// The first talk to 482 starts the quest; the second takes 6833 (objective 110) and the one at 486 takes the other 6833
/// and pays step 61 (600 XP); 6836 goes to 486 and 6835 to 482 and pay step 62 (1200 XP); 495 takes 6838 and 6837 together
/// and pays step 63 (1200 XP), which ends the quest (056). Real map changes over the real grids. Stand-ins: the pack names
/// no giver and no dialog action starts the quest, so the rule written here starts it on the first talk to 482, and the
/// pack gives the items to no one, so they are in the bag from the start.
#[test]
fn character_plays_quest_21_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest21", &[], 5, |game| {
        set_rules(game, "482|avail:21|0|quest:21;ask:2163\n");
        fill_bag(game, &[(6833, 2), (6836, 1), (6835, 1), (6838, 1), (6837, 1)]);
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7511]);
    let seen = listen_at(&mut game, 7511, 482, 2163);
    assert_notices(&seen, &[("054", "21")]);
    let text = quest_steps_text(&mut game, 21);
    assert!(text.starts_with("21;0;0|61|110,0;111,0|"), "21 starts on step 61: {text}");
    let seen = listen_at(&mut game, 7511, 482, 2163);
    assert_notices(&seen, &[("022", "1~6833")]);
    assert!(!paid(&seen), "{seen:?}");

    cell = walk_real_maps(&mut game, &pack, id, 7511, cell, &[7516]);
    let seen = listen_at(&mut game, 7516, 486, 2030);
    assert_notices(&seen, &[("022", "1~6833"), ("055", "21"), ("08", "600")]);
    let text = quest_steps_text(&mut game, 21);
    assert!(text.starts_with("21;0;0|62|112,0;113,0|"), "step 62 is open: {text}");
    let seen = listen_at(&mut game, 7516, 486, 2030);
    assert_notices(&seen, &[("022", "1~6836")]);
    assert!(!paid(&seen), "{seen:?}");

    cell = walk_real_maps(&mut game, &pack, id, 7516, cell, &[7511]);
    let seen = listen_at(&mut game, 7511, 482, 2163);
    assert_notices(&seen, &[("022", "1~6835"), ("055", "21"), ("08", "1200")]);
    let text = quest_steps_text(&mut game, 21);
    assert!(text.starts_with("21;0;0|63|114,0;181,0|"), "step 63 is open: {text}");

    let _ = walk_real_maps(&mut game, &pack, id, 7511, cell, &[7446]);
    let seen = listen_at(&mut game, 7446, 495, 7143);
    assert_notices(&seen, &[("022", "1~6838"), ("022", "1~6837"), ("055", "21"), ("056", "21"), ("08", "1200")]);
    assert!(text_finished(&mut game, 21), "21 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 37 over real sockets: the first talk to NPC 486 (7516, question 2030) starts the quest and marks the first of the
/// four talks of step 90; 487 (7397, 2001), 484 (7377, 2210) and 473 (7332, 2012) mark the others and pay it (600 XP); the
/// real group of 7489 holds a 31, beaten alone, which pays step 91 (1200 XP); the talk to 473 pays step 92 (1200 XP)
/// and ends the quest (056). Real map changes over the real grids. Stand-in: the pack names no giver and no dialog action
/// starts it, so the rule written here starts it on the first talk to 486.
#[test]
fn character_plays_quest_37_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_leveled_session("quest37", 80, |game| {
        set_rules(game, "486|avail:37|0|quest:37;ask:2030\n");
        monsters_with_groups(game, &pack_group_lines(&[7489]), "", &[]);
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7516]);
    let seen = listen_at(&mut game, 7516, 486, 2030);
    assert_notices(&seen, &[("054", "37"), ("055", "37")]);
    assert!(!paid(&seen), "{seen:?}");
    let text = quest_steps_text(&mut game, 37);
    assert!(text.starts_with("37;0;0|90|169,1;170,0;171,0;172,0|"), "step 90 has one talk: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7516, cell, &[7397]);
    let _ = listen_at(&mut game, 7397, 487, 2001);
    cell = walk_real_maps(&mut game, &pack, id, 7397, cell, &[7377]);
    let _ = listen_at(&mut game, 7377, 484, 2210);
    cell = walk_real_maps(&mut game, &pack, id, 7377, cell, &[7332]);
    let seen = listen_at(&mut game, 7332, 473, 2012);
    assert_notices(&seen, &[("055", "37"), ("08", "600")]);
    let text = quest_steps_text(&mut game, 37);
    assert!(text.starts_with("37;0;0|91|175,0|"), "step 91 is open: {text}");

    // the real group of 7489 with a 31
    let arrival = walk_real_maps(&mut game, &pack, id, 7332, cell, &[7489]);
    let (_, group_cell, members) = group_members(&game.seen)
        .into_iter()
        .find(|(_, _, m)| m.iter().any(|(model, _)| *model == 31))
        .expect("a real group with a 31 on 7489");
    let (landed, _, outcome) =
        fight_group(&mut game, &real_grid(&pack, 7489), id, arrival, group_cell, 7489, Duration::from_secs(120));
    assert!(outcome.ended && outcome.alive && outcome.foes_down, "the group {members:?} is beaten");
    let text = quest_steps_text(&mut game, 37);
    assert!(text.starts_with("37;0;0|92|180,0|"), "the 31 moves the quest to step 92: {text}");

    let _ = walk_real_maps(&mut game, &pack, id, 7489, landed.expect("my cell"), &[7332]);
    let seen = listen_at(&mut game, 7332, 473, 2012);
    assert_notices(&seen, &[("055", "37"), ("056", "37"), ("08", "1200")]);
    assert!(text_finished(&mut game, 37), "37 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A one-step quest of NPC 808 (7314, question 3336): the first talk starts it by the rule written here, the second takes
/// `bag` and pays the step (`xp`, `kamas`, `items` as `quantity~model` notices) and ends the quest; `discover` adds the walk
/// to the map at 4,-22 after the deliveries, which pays instead.
fn bring_to_808(quest: u32, step: u32, bag: &[(u32, u32)], paid_notices: &[(&str, String)], discover: bool) {
    let Some(pack) = real_pack() else { return };
    let scripts = format!(
        "808|avail:{quest}|0|quest:{quest};ask:3336\n808|step:{quest}:{step}|0|bring:{quest};ask:3336;else;ask:3336\n"
    );
    let Some((mut game, id, _, dir)) = real_astrub_session(&format!("quest{quest}"), &[], 5, |game| {
        set_rules(game, &scripts);
        fill_bag(game, bag);
    }) else {
        return;
    };
    let cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7314]);
    let seen = listen_at(&mut game, 7314, 808, 3336);
    assert_notices(&seen, &[("054", &quest.to_string())]);
    assert!(!paid(&seen), "{seen:?}");
    let text = quest_steps_text(&mut game, quest);
    assert!(text.starts_with(&format!("{quest};0;0|{step}|")), "{quest} starts on step {step}: {text}");

    let seen = listen_at(&mut game, 7314, 808, 3336);
    let wanted: Vec<(&str, &str)> = paid_notices.iter().map(|(c, p)| (*c, p.as_str())).collect();
    if discover {
        assert!(!paid(&seen), "the discover objective is still open: {seen:?}");
        assert!(!text_finished(&mut game, quest), "{quest} waits for the discovery");
        game.seen.clear();
        let _ = walk_real_maps(&mut game, &pack, id, 7314, cell, &[7408]);
        let seen = game.seen.clone();
        assert_notices(&seen, &wanted);
    } else {
        assert_notices(&seen, &wanted);
    }
    assert_notices(&game.seen, &[("056", &quest.to_string())]);
    assert!(text_finished(&mut game, quest), "{quest} is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 148 over real sockets (`missoes.txt`, `npcs.txt`, `saidas.txt`): NPC 808 on 7314 (real map changes over the real
/// grids from the zaap map of Astrub). Stand-ins: the pack has no answer, script or giver for the quest (the question 3336
/// of 808 has no answer), so the rule written here starts it on the first talk; the delivery takes the items 7904 twice,
/// 7903 twice and 10786 twice (objectives 553 to 555) and pays 30000 XP and the items 989 (10) and 281 (2). The pack drops
/// these items only from monsters whose groups stand on maps far from Astrub (or from none, or at 5 %), so they are in the
/// bag from the start. Tried with `farm_item` and the grown character (T179) and kept: the 7903 and 7904 drop at 5 % from
/// monsters 25 to 54 map changes away, and the 10786 from the 748 (5 %), far too many fights and walks for a test; the
/// monsters of the 10787 to 10788 and 2598, 2599, 2179 (the 200 and the 171 of the maps 8810 to 8869 and 1279) have 30 MP
/// and run, so that a character with 3 MP and range 4 spells does not catch them before they wear it out (85 turns), and
/// a third of the monsters of those groups is a 666 of 1500 life.
#[test]
fn character_plays_quest_148_to_the_end_over_sockets() {
    bring_to_808(
        148,
        264,
        &[(7904, 2), (7903, 2), (10786, 2)],
        &[("08", "30000".into()), ("055", "148".into()), ("021", "10~989".into()), ("021", "2~281".into())],
        false,
    );
}

/// Quest 150 over real sockets: as 148 at NPC 808, with 10789 twice, 10790 and 10791 (objectives 562 to 564) paying 350000
/// XP, 11000 kamas and the items 539 (30), 991 (10), 548 (5), 6964 (5) and 6965 (5). Same stand-ins (rule that starts the
/// quest, items in the bag: the pack drops them at 5 % from monsters far from Astrub).
#[test]
fn character_plays_quest_150_to_the_end_over_sockets() {
    bring_to_808(
        150,
        266,
        &[(10789, 2), (10790, 1), (10791, 1)],
        &[
            ("08", "350000".into()),
            ("045", "11000".into()),
            ("055", "150".into()),
            ("021", "30~539".into()),
            ("021", "10~991".into()),
            ("021", "5~548".into()),
            ("021", "5~6964".into()),
            ("021", "5~6965".into()),
        ],
        false,
    );
}

/// Quest 493 over real sockets: as 148 at NPC 808, with 10787 three times (objective 3515) and no reward; the step
/// closes the quest (055, 056). Same stand-ins (the pack drops 10787 only from monsters with no group on any map).
#[test]
fn character_plays_quest_493_to_the_end_over_sockets() {
    bring_to_808(493, 1055, &[(10787, 3)], &[("055", "493".into())], false);
}

/// Quest 149 over real sockets: as 148 at NPC 808, with 2598 and 2599 five times, 2179 ten times and 10788 three times
/// (objectives 558 to 560 and 3516), then the discover objective 3517 given by the world position 4,-22, met on foot on
/// 7408 through 8 more real map changes, which pays 120000 XP, 6000 kamas and the items 283 (10), 548 (5) and 580 (10).
/// Same stand-ins (rule that starts the quest, items in the bag: the pack drops them only from monsters far from Astrub).
#[test]
fn character_plays_quest_149_to_the_end_over_sockets() {
    bring_to_808(
        149,
        265,
        &[(2598, 5), (2599, 5), (2179, 10), (10788, 3)],
        &[
            ("08", "120000".into()),
            ("045", "6000".into()),
            ("055", "149".into()),
            ("021", "10~283".into()),
            ("021", "5~548".into()),
            ("021", "10~580".into()),
        ],
        true,
    );
}

// ---- T158: generic objectives (type 0), the area objective (type 5) and quests 8, 25 and 44

/// Opens the dialog with the NPC `actor` of the map, takes each `(question, answer)` of `steps` in turn, waits for the
/// question `last` that the final answer shows, leaves by the close button and returns what was seen.
fn talk_and_leave(game: &mut Connection, actor: i64, steps: &[(u32, u32)], last: u32) -> Vec<S> {
    game.seen.clear();
    game.send(&[C::DialogStart(actor)]).unwrap();
    for &(question, answer) in steps {
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        assert!(matches!(asked, S::DialogQuestion { question: q, .. } if q == question), "{asked:?}");
        game.send(&[C::DialogAnswer { question, answer }]).unwrap();
    }
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(matches!(asked, S::DialogQuestion { question: q, .. } if q == last), "{asked:?}");
    game.send(&[C::DialogEnd]).unwrap();
    game.send(&[C::QuestList]).unwrap();
    game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap();
    game.seen.clone()
}

/// Quest 44 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `saidas.txt`): NPC 470 on 7606 starts it by the
/// real answer 1898 (`M44`, question 2265); 482 on 7511 takes 3 of item 312 and marks the talk (objectives 302 and 303,
/// 2000 XP); 470 takes item 6859 (objective 262, 1750 XP) and a later talk to 470 meets the generic objective 263 (3000 XP
/// and 150 kamas), which ends the quest. Stand-ins: objective 263 (type 0, bring back eleven locks of hair) is met by
/// opening the dialog with 470 once the step is open (spec 41 section 26); the 312 comes from real fights (a level 200
/// character built by `grow_character` beats the real 118 groups of 1051) and 6859 is in the bag (no monster drops it).
/// The session is the real one (`real_astrub_session`).
#[test]
fn character_plays_quest_44_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    // the three locks 312 come from the real groups of 1051 (the 118, 1 to 5 % in `drops.txt`), fought by a character
    // built as a player builds one (`grow_character`): born at level 1 in the administration group, raised by `LEVEL`
    LEVELED.set(true);
    let made = real_astrub_session("quest44", &[], 1, |game| {
        SESSION_CLOCK.with(|c| *c.borrow_mut() = Some(game.clock.clone()));
        set_rules(game, "");
        fill_bag(game, &[(6859, 1)]);
        monsters_with_groups(game, &pack_group_lines(&[1051]), "", &[]);
    });
    LEVELED.set(false);
    let Some((mut game, id, _, dir)) = made else { return };
    grow_character(&mut game, 200);
    let arrival = walk_real_maps(&mut game, &pack, id, 7411, 262, &[1051]);
    let arrival = farm_item(&mut game, &real_grid(&pack, 1051), id, 1051, arrival, &[118], (312, 3), (8, 60));
    let back = walk_real_maps(&mut game, &pack, id, 1051, arrival, &[7411]);
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, back, &[7606]);
    game.seen.clear();
    start_by_answers_to(&mut game, real_actor(7606, 470), &[(2265, 1898)]);
    let text = quest_steps_text(&mut game, 44);
    assert!(text.starts_with("44;0;0|133|302,0;303,0|"), "44 starts on step 133: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7606, cell, &[7511]);
    let seen = listen_at(&mut game, 7511, 482, 2163);
    assert_notices(&seen, &[("022", "3~312"), ("055", "44"), ("08", "2000")]);
    let text = quest_steps_text(&mut game, 44);
    assert!(text.starts_with("44;0;0|145|262,0|"), "the step moves on at once: {text}");

    let _ = walk_real_maps(&mut game, &pack, id, 7511, cell, &[7606]);
    let seen = listen_at(&mut game, 7606, 470, 2265);
    assert_notices(&seen, &[("022", "1~6859"), ("055", "44"), ("08", "1750")]);
    assert!(!seen.contains(&notice("056", "44")), "{seen:?}");
    let text = quest_steps_text(&mut game, 44);
    assert!(text.starts_with("44;0;0|134|263,0|"), "the generic objective is open: {text}");

    let seen = listen_at(&mut game, 7606, 470, 2265);
    assert_notices(&seen, &[("055", "44"), ("056", "44"), ("08", "3000"), ("045", "150")]);
    assert!(text_finished(&mut game, 44), "44 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 8 over real sockets: the first talk to NPC 472 on 7581 (real map changes over the real grids from the zaap map
/// of Astrub) starts it and marks the talk 72; the real answer 1973 of its question 2115 meets the generic objective 48
/// (600 XP). 486 on 7516 marks the talk 73 and, from an answer written here, starts the forced fight against one 458,
/// whose drop 6816 (100 %) meets 74; the second talk takes 6816 and 6815 (75 and 118) and the real answer 1953 of 2347
/// meets the generic objective 204 (1200 XP). 481 on 7442 marks 76 and the last talk to 472 marks 176 and 285 (1200 XP),
/// which ends the quest. Stand-ins: no dialog action starts quest 8 (the rule written here does, on the first talk to
/// 472), objective 48 is the answer 1973 and 204 the answer 1953 (spec 41 section 26), the monster 458 is in no group so
/// a rule fights it, and the item 6815, which nothing drops, is in the bag.
#[test]
fn character_plays_quest_8_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let scripts = "472|avail:8|0|quest:8;ask:2115:1973,1832\n\
                   486|todo:8:74|0|ask:2030:9801\n486|todo:8:74|9801|fight:458:1\n\
                   486|has:8:74|0|bring:8;ask:2347:1953;else;ask:2030\n";
    let Some((mut game, id, _, dir)) = real_astrub_session("quest8", &[], 80, |game| {
        set_rules(game, scripts);
        fill_bag(game, &[(6815, 1)]);
        monsters_with_groups(game, "", "", &[]);
    }) else {
        return;
    };
    use_spell_141();
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7581]);
    let seen = talk_and_leave(&mut game, real_actor(7581, 472), &[(2115, 1973)], 1181);
    assert_notices(&seen, &[("054", "8"), ("055", "8"), ("08", "600")]);
    let text = quest_steps_text(&mut game, 8);
    assert!(text.starts_with("8;0;0|25|73,0;74,0;75,0;118,0;204,0|"), "step 21 is paid and step 25 is open: {text}");

    let _ = walk_real_maps(&mut game, &pack, id, 7581, cell, &[7516]);
    let guard = real_actor(7516, 486);
    let notices = forced_fight(&mut game, id, (&real_grid(&pack, 7516), guard), 7516, 2030, 9801);
    assert!(notices.contains(&notice("055", "8")), "{notices:?}");
    cell = read_content(&mut game, id).expect("my cell");
    let text = quest_steps_text(&mut game, 8);
    assert!(text.starts_with("8;0;0|25|73,1;74,1;75,0;118,0;204,0|"), "the talk and the win are marked: {text}");

    let seen = talk_and_leave(&mut game, guard, &[(2347, 1953)], 2348);
    assert_notices(&seen, &[("022", "1~6816"), ("022", "1~6815"), ("055", "8"), ("08", "1200")]);
    let text = quest_steps_text(&mut game, 8);
    assert!(text.starts_with("8;0;0|41|76,0;176,0;285,0|"), "step 41 is open: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7516, cell, &[7442]);
    let seen = listen_at(&mut game, 7442, 481, 2111);
    assert_notices(&seen, &[("055", "8")]);
    assert!(!paid(&seen), "{seen:?}");
    let _ = walk_real_maps(&mut game, &pack, id, 7442, cell, &[7581]);
    let seen = listen_at(&mut game, 7581, 472, 2115);
    assert_notices(&seen, &[("055", "8"), ("056", "8"), ("08", "1200")]);
    assert!(text_finished(&mut game, 8), "8 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 25 over real sockets: the first talk to NPC 480 on 7381 starts it and marks the talk 134, and an answer written
/// here fights one 472 (135); the real answer 176 of the girl 483 on 7378 meets the generic objective 155 (600 XP, 50
/// kamas). Step 75 asks talks to 483, 484 (7377), 471 (7416), 503 (7394) and 480 again, the items 6853 (503), 384 and 88
/// (483), and pays 1200 XP and the item 6783, which 486 on 7516 takes with the last talk to 483 (step 78, 1200 XP) to end
/// the quest. Stand-ins: no dialog action starts quest 25 (the rule written here does), the monster 472 is in no group
/// so a rule fights it, objective 155 is the answer 176 (spec 41 section 26), and the items 6853, 384 and 88 are in
/// the bag. The session is the real one (`real_astrub_session`).
#[test]
fn character_plays_quest_25_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let scripts = "480|avail:25|0|quest:25;ask:2080:9301\n480|todo:25:135|0|ask:2080:9301\n\
                   480|todo:25:135|9301|fight:472:1\n484|avail:39|0|quest:39;ask:2210\n";
    let Some((mut game, id, _, dir)) = real_astrub_session("quest25", &[], 80, |game| {
        SESSION_CLOCK.with(|c| *c.borrow_mut() = Some(game.clock.clone()));
        set_rules(game, scripts);
        fill_bag(game, &[(88, 1)]);
        monsters_with_groups(game, &pack_group_lines(&[7607]), "", &[]);
    }) else {
        return;
    };
    use_spell_141();
    play_quest_25(&mut game, id, &pack, 7411, 262);
    assert!(text_finished(&mut game, 25), "25 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The first Astrub quest for a character of level 30 that the climb of the party made (spec 50, T213): the saved party
/// (`party_state_path`, born at level 1 in Incarnam, which left it by the real exits of the route and grew by real fights)
/// stands somewhere in Astrub or its fields; its first member walks the real exits to the zaap map 7411 and plays quest 25
/// (`play_quest_25`: wool from the real groups of 7607, the talks, the items of the other quests) on a copy of the saved
/// state, no console, no level, no life written. The server rules and the bag are the stand-ins of
/// `character_plays_quest_25_to_the_end_over_sockets`.
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_level_30_character_plays_quest_25_in_astrub_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let scripts = "480|avail:25|0|quest:25;ask:2080:9301\n480|todo:25:135|0|ask:2080:9301\n\
                   480|todo:25:135|9301|fight:472:1\n484|avail:39|0|quest:39;ask:2210\n";
    let Some(mut party) = party_from_state_file_with("astrub25", PARTY_DUNGEON_LEVEL, &party_state_path(), |game| {
        set_rules(game, scripts);
        game.inventories.lock().unwrap().give("Grupo1", 88, 1, "");
    }) else {
        return;
    };
    assert!(
        party.grind.levels.level_for(party.xp[0]) >= PARTY_DUNGEON_LEVEL,
        "the character is level 30 by its experience"
    );
    eprintln!("the saved party stands on map {} (cells {:?})", party.map, party.cells);
    let (at, cell) = (party.map, party.cells[0]);
    let (game, id) = &mut party.members[0];
    let to_zaap = real_route(&pack, at, cell, 7411);
    let arrival = if to_zaap.is_empty() { cell } else { walk_real_route(game, &pack, *id, cell, &to_zaap) };
    play_quest_25(game, *id, &pack, 7411, arrival);
    assert!(text_finished(game, 25), "25 is finished");
}

/// Quest 25 played by the character `id` from cell `cell` of map `from`, as the test above documents it (the wool 384 from
/// real fights on 7607, the forced fight of the 472, the talks and the items of the other quests); ends with the last talk to
/// 483, which finishes the quest (the caller checks the book).
fn play_quest_25(game: &mut Connection, id: CharacterId, pack: &Path, from: u32, cell: i32) {
    // the wool 384 comes from the real groups of 7607 with a 101 (60 % at grade 1, `drops.txt`)
    let arrival = walk_real_maps(game, pack, id, from, cell, &[7607]);
    let arrival = farm_item(game, &real_grid(pack, 7607), id, 7607, arrival, &[101], (384, 1), (4, 40));
    let _ = walk_real_maps(game, pack, id, 7607, arrival, &[7381]);
    let seen = listen_at(game, 7381, 480, 2080);
    assert_notices(&seen, &[("054", "25"), ("055", "25")]);
    let notices = forced_fight(game, id, (&real_grid(pack, 7381), real_actor(7381, 480)), 7381, 2080, 9301);
    assert!(notices.contains(&notice("055", "25")), "{notices:?}");
    let mut cell = read_content(game, id).expect("my cell");
    let text = quest_steps_text(game, 25);
    assert!(text.starts_with("25;0;0|73|134,1;135,1;155,0|"), "{text}");

    cell = walk_real_maps(game, pack, id, 7381, cell, &[7378]);
    game.seen.clear();
    talk_chain_to(game, real_actor(7378, 483), &[(2083, 176)]);
    assert_notices(&game.seen, &[("055", "25"), ("08", "600"), ("045", "50")]);
    let text = quest_steps_text(game, 25);
    assert!(text.starts_with("25;0;0|75|136,0;140,0;141,0;142,0;168,0;182,0;246,0;249,0;250,0;281,0|"), "{text}");
    let seen = listen_at(game, 7378, 483, 2083);
    assert_notices(&seen, &[("022", "1~384"), ("022", "1~88"), ("055", "25")]);

    cell = walk_real_maps(game, pack, id, 7378, cell, &[7377]);
    assert_notices(&listen_at(game, 7377, 484, 2210), &[("055", "25"), ("054", "39")]);
    // the item 6853 is the reward of step 102 of quest 39, which the talk to 485 on 7443 pays (the other source: quest 39)
    cell = walk_real_maps(game, pack, id, 7377, cell, &[7443]);
    assert_notices(&listen_at(game, 7443, 485, 2241), &[("055", "39"), ("08", "1200"), ("021", "1~6853")]);
    cell = walk_real_maps(game, pack, id, 7443, cell, &[7416]);
    assert_notices(&listen_at(game, 7416, 471, 1874), &[("055", "25")]);
    cell = walk_real_maps(game, pack, id, 7416, cell, &[7394]);
    let seen = listen_at(game, 7394, 503, 2190);
    assert_notices(&seen, &[("022", "1~6853"), ("055", "25")]);
    assert!(!paid(&seen), "{seen:?}");
    cell = walk_real_maps(game, pack, id, 7394, cell, &[7381]);
    let seen = listen_at(game, 7381, 480, 2080);
    assert_notices(&seen, &[("055", "25"), ("08", "1200"), ("021", "1~6783")]);
    let text = quest_steps_text(game, 25);
    assert!(text.starts_with("25;0;0|78|143,0;144,0|"), "step 78 is open: {text}");

    cell = walk_real_maps(game, pack, id, 7381, cell, &[7516]);
    let seen = listen_at(game, 7516, 486, 2030);
    assert_notices(&seen, &[("022", "1~6783"), ("055", "25")]);
    assert!(!paid(&seen), "{seen:?}");
    let _ = walk_real_maps(game, pack, id, 7516, cell, &[7378]);
    let seen = listen_at(game, 7378, 483, 2083);
    assert_notices(&seen, &[("055", "25"), ("056", "25"), ("08", "1200")]);
}

/// The maps of the real walk from the house of quest 3 (7396) to the port of sub-area 1, up to the last map before the
/// prison (`saidas.txt`): the sub-areas of the port are not the area of the prison.
const Q3_TO_PRISON: [u32; 22] = [
    7395, 7411, 7427, 7443, 2060, 7767, 7801, 7804, 7805, 7807, 7777, 7780, 7781, 7782, 164, 765, 763, 166, 761, 1040,
    1041, 1042,
];

/// The discover-area objective 284 of quest 3 (step 5) over real sockets: the area is the one the language file gives
/// the map through its sub-area (area 3, the prison of sub-area 34). NPC 449 on 7396 starts the quest with rules written
/// here, which stand for the steps before it (the pack's objectives 2, 32, 177, 3, 287, 178, 286 and 179 are met by the
/// talks, the delivery of item 306 and `obj` steps); step 5 then asks the talk 26, the area 284 and the delivery 288,
/// and the walk over 24 real map changes to the prison marks only the area, on arriving at 1048 (the maps before it, in
/// the sub-areas of the port, do not). Stand-ins: the earlier steps are played by the rules written here and the quest
/// is not played past step 5 (the objectives 148 and 315 of step 32 stay out of reach, spec 41 section 26).
#[test]
fn character_discovers_the_area_of_quest_3_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let scripts = "449|avail:3|0|quest:3;obj:3:2;obj:3:32;ask:1841\n449|step:3:3|0|bring:3;ask:1841\n\
                   449|step:3:4|0|obj:3:287;obj:3:178;obj:3:286;ask:1841\n";
    let Some((mut game, id, _, dir)) = real_astrub_session("quest3", &[], 5, |game| {
        set_rules(game, scripts);
        fill_bag(game, &[(306, 1)]);
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7396]);
    for _ in 0..3 {
        let seen = listen_at(&mut game, 7396, 449, 1841);
        assert_notices(&seen, &[("055", "3")]);
    }
    let text = quest_steps_text(&mut game, 3);
    assert!(text.starts_with("3;0;0|5|26,0;284,0;288,0|"), "step 5 is open: {text}");

    cell = walk_real_maps(&mut game, &pack, id, 7396, cell, &Q3_TO_PRISON);
    let text = quest_steps_text(&mut game, 3);
    assert!(text.starts_with("3;0;0|5|26,0;284,0;288,0|"), "the area is not met before the prison: {text}");
    let _ = walk_real_maps(&mut game, &pack, id, 1042, cell, &[1048]);
    assert_notices(&game.seen, &[("055", "3")]);
    let text = quest_steps_text(&mut game, 3);
    assert!(text.starts_with("3;0;0|5|26,0;284,1;288,0|"), "the area is met: {text}");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Astrub zaap map -> 7601 (NPC 606, the wanted board).
const LEG_TO_606: &[(u32, i32, u32, i32)] = &[
    (7411, 376, 7427, 363),
    (7427, 231, 7443, 233),
    (7443, 260, 7459, 233),
    (7459, 452, 7460, 33),
    (7460, 238, 7601, 381),
];

/// Walks on 7460 from `from` to the sign on `sign` and reads it: the document `document` opens with its `date`, the link
/// of the document starts `quest` (`Im054`) and the character closes the document. Returns the cell of the sign.
fn read_board_sign(
    game: &mut Connection,
    grid: &retro_game::grid::Grid,
    id: CharacterId,
    from: i32,
    (sign, document, date): (i32, u32, &str),
    quest: u32,
) -> i32 {
    walk(game, grid, id, from, sign);
    let opened = game.wait_for("dCK", TIMEOUT, |m| matches!(m, S::DocumentOpen { .. })).unwrap();
    assert_eq!(opened, S::DocumentOpen { id: document, date: date.into() });
    game.seen.clear();
    game.send(&[C::DocumentQuest(quest)]).unwrap();
    game.send(&[C::DocumentClose]).unwrap();
    game.wait_for("dV", TIMEOUT, |m| matches!(m, S::DocumentClosed)).unwrap();
    sign
}

/// The real server state with `size` breed 8 characters (each on its own account, raised to `level` by the console and built as
/// a player builds one) on the Astrub zaap map, the first one the leader of the fight; `rules` sets the server state.
fn wanted_party_session(
    name: &str,
    level: u32,
    size: usize,
    rules: impl FnOnce(&mut GameShared),
) -> Option<(Vec<(Connection, CharacterId)>, std::path::PathBuf)> {
    real_pack()?;
    LEVELED.set(true);
    let players = store::Players {
        characters: (0..size)
            .map(|i| {
                real_character(i as u64 + 1, &format!("acct{}", i + 1), &format!("Grupo{}", i + 1), 1, (7411, 262), 0)
            })
            .collect(),
        ..store::Players::default()
    };
    LEVELED.set(false);
    let accounts: String = (0..size).map(|i| format!("acct{0}:pass{0}:Tester\n", i + 1)).collect();
    let (login_address, game_port, _store, dir) = real_server(&format!("party-{name}"), players, &accounts, rules)?;
    let mut group = Vec::new();
    for n in 0..size {
        let (mut game, list) =
            open_game_as(&login_address, game_port, &format!("acct{}", n + 1), &format!("pass{}", n + 1));
        let id = list[0].id;
        select(&mut game, id);
        assert_eq!(enter_map(&mut game, id), (7411, Some(262)));
        grow_character(&mut game, level);
        group.push((game, id));
    }
    Some((group, dir))
}

/// A wanted quest of the guard 606 (7601, question 2450) with a fight against the wanted `foe`: the character walks the
/// real exits from the zaap map of Astrub to the map where the stand-in places the wanted (`WANTED_STAND_INS`, the reference
/// has no spawn rule for them) and beats the group of that monster alone; the drop of action 4 of `drops.txt` (condition
/// `QE==<quest>`, which holds while the quest was never had or is finished, not while it is open) puts the trophy in the bag,
/// so the fight is won before the quest starts. Then it reads the sign of the wanted on 7460 (`sign`: cell, document and
/// date), whose link starts the quest, and back at 606 the answer `response` takes the `trophy` from the bag and pays
/// `kamas`. A wanted that beats the level 80 character that casts spell 141 is met by one grown the way a player grows one
/// (level over 80, `real_leveled_session`). Once the quest is open the NPC runs the real rules of the pack
/// (`roteiros-npc.txt`, from the script of the board): the question lists the answer of each trophy in the bag, and the
/// answer takes the trophy, completes the objective and shows the final question 2906.
fn wanted_at_606(
    quest: u32,
    step: u32,
    objective: u32,
    response: u32,
    (trophy, kamas): (u32, u64),
    (foe, level, party): (u32, u32, usize),
    sign: (i32, u32, &str),
) {
    let Some(pack) = real_pack() else { return };
    let scripts = pack_rules(&[606]);
    let rules = move |game: &mut GameShared| {
        SESSION_CLOCK.with(|c| *c.borrow_mut() = Some(game.clock.clone()));
        game.dialogs.scripts = game_server::scripts::Scripts::parse(&scripts).unwrap();
        let table = game_server::monsters::Table::parse(&pack_file("monstros.txt"), "")
            .unwrap()
            .with_sheets(&pack_file("monstros-fichas.txt"))
            .unwrap()
            .with_rewards(&pack_file("monstros-recompensas.txt"))
            .unwrap()
            .with_drops(&pack_file("drops.txt"))
            .unwrap()
            .with_wanted_stand_ins();
        game.monsters = game_server::monsters::Monsters::place(&table, &game.maps, &game.npcs);
    };
    let (mut group, dir) = if party > 1 {
        let Some(made) = wanted_party_session(&format!("wanted{quest}"), level, party, rules) else { return };
        made
    } else {
        let made = if level > 80 {
            real_leveled_session(&format!("wanted{quest}"), level, rules)
        } else {
            real_astrub_session(&format!("wanted{quest}"), &[], level, rules)
        };
        let Some((game, id, _, dir)) = made else { return };
        if level <= 80 {
            use_spell_141();
        }
        (vec![(game, id)], dir)
    };

    // the wanted stands on its map (stand-in): the character walks there and beats it before the quest; the drop puts its
    // trophy in the bag
    let (_, lair, _) = *game_server::monsters::WANTED_STAND_INS.iter().find(|w| w.0 == foe).expect("a stand-in");
    let to_lair = real_route(&pack, 7411, 262, lair);
    let mut arrival = 0;
    for (game, id) in group.iter_mut() {
        arrival = walk_real_route(game, &pack, *id, 262, &to_lair);
    }
    let lair_grid = real_grid(&pack, lair);
    let groups = group_members(&group[0].0.seen);
    let (_, group_cell, members) = groups.first().cloned().expect("the wanted group of the map");
    assert_eq!(members.iter().map(|m| m.0).collect::<Vec<_>>(), vec![foe], "the wanted stands alone");
    let landed = if party > 1 {
        let results = fight_group_together(&mut group, &lair_grid, arrival, group_cell, lair, Duration::from_secs(300));
        let lead = &results[0];
        assert!(
            lead.outcome.ended && lead.outcome.foes_down && lead.cell.is_some(),
            "the wanted {foe} is beaten by {party}: life left {}",
            lead.foe_left
        );
        lead.cell
    } else {
        let group_id = group[0].1;
        let group_game = &mut group[0].0;
        let (landed, _, outcome) =
            fight_group(group_game, &lair_grid, group_id, arrival, group_cell, lair, Duration::from_secs(120));
        assert!(outcome.ended && outcome.alive && outcome.foes_down, "the wanted {foe} is beaten");
        landed
    };
    let (mut game, id) = group.swap_remove(0);
    assert!(!game.seen.contains(&notice("056", &quest.to_string())), "{:?}", game.seen);

    // on 7460 the sign of the wanted opens its document and the link of the document starts the quest (054)
    let to_signs = real_route(&pack, lair, landed.expect("my cell"), 7460);
    let arrival = walk_real_route(&mut game, &pack, id, landed.expect("my cell"), &to_signs);
    let grid = real_grid(&pack, 7460);
    let on_sign = read_board_sign(&mut game, &grid, id, arrival, sign, quest);
    assert!(game.seen.contains(&notice("054", &quest.to_string())), "{:?}", game.seen);
    let text = quest_steps_text(&mut game, quest);
    assert!(text.starts_with(&format!("{quest};0;0|{step}|{objective},0|")), "{quest} is open: {text}");
    walk(&mut game, &grid, id, on_sign, 238);
    arrive(&mut game, id, 7601).expect("my cell");

    let guard = real_actor(7601, 606);
    // the real rules: the question offers the answer of the trophy in the bag; the answer takes the trophy, pays the step
    // and ends the quest, and the final question 2906 closes the talk
    game.seen.clear();
    game.send(&[C::DialogStart(guard)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(
        matches!(&asked, S::DialogQuestion { question: 2450, answers, .. } if answers == &[response]),
        "only the answer of the trophy held: {asked:?}"
    );
    game.send(&[C::DialogAnswer { question: 2450, answer: response }]).unwrap();
    game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { question: 2906, .. })).unwrap();
    let ended = game.wait_for("Im045", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "045")).unwrap();
    game.send(&[C::DialogEnd]).unwrap();
    let mut seen = game.seen.clone();
    seen.push(ended);
    assert_notices(
        &seen,
        &[
            ("022", &format!("1~{trophy}")),
            ("055", &quest.to_string()),
            ("056", &quest.to_string()),
            ("045", &kamas.to_string()),
        ],
    );
    assert!(!paid(&seen), "the board pays no experience: {seen:?}");
    assert!(text_finished(&mut game, quest), "{quest} is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 34 over real sockets (`missoes.txt`, `npcs.txt`, `saidas.txt`): the guard 606 on 7601 (5 real map changes from
/// the zaap map of Astrub; question 2450, answer 2113). The reference pays 200 kamas for the trophy 6875 of the squirrel
/// 463 (minimum level 1). The pack rules of the board (`roteiros-npc.txt`, from the script of the guard) offer the
/// answer for the trophy in the bag, take it, complete the objective and show 2906. The quest starts from the sign of
/// Akornadikt on 7460 (cell 270, document 70): its link starts the quest. Stand-in: the forced fight against the 463
/// stands for finding him (no group holds him); the trophy is the real drop of the 463, in the bag and not worn.
#[test]
fn character_plays_quest_34_to_the_end_over_sockets() {
    wanted_at_606(34, 111, 207, 2113, (6875, 200), (463, 80, 1), (270, 70, "0706251122"));
}

/// The board signs on the real map 7460 (real grid, real interactive cells, the documents of the pack): the character walks
/// the real exits from the zaap map of Astrub to 7460, stands on the sign of Akornadikt (cell 270) and reads document 70;
/// the link starts quest 34 (`Im054`); the sign of document 63 (cell 149, document 63) opens its own document and its link
/// refuses a quest of another sign (34 again changes nothing, and 30 needs level 7).
#[test]
fn character_reads_the_wanted_signs_of_the_real_map_7460_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("signs", &[], 5, |_| {}) else { return };
    let route = [(7411, 376, 7427, 363), (7427, 231, 7443, 233), (7443, 260, 7459, 233), (7459, 452, 7460, 33)];
    let cell = walk_real_route(&mut game, &pack, id, 262, &route);
    let grid = real_grid(&pack, 7460);

    // a link with no document open starts nothing
    game.seen.clear();
    game.send(&[C::DocumentQuest(34)]).unwrap();
    walk(&mut game, &grid, id, cell, 270);
    let opened = game.wait_for("dCK", TIMEOUT, |m| matches!(m, S::DocumentOpen { .. })).unwrap();
    assert_eq!(opened, S::DocumentOpen { id: 70, date: "0706251122".into() });
    assert!(!game.seen.contains(&notice("054", "34")), "{:?}", game.seen);

    // the link of the sign starts quest 34
    game.send(&[C::DocumentQuest(34)]).unwrap();
    game.wait_for("Im054", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "054")).unwrap();
    let text = quest_steps_text(&mut game, 34);
    assert!(text.starts_with("34;0;0|111|207,0|"), "34 is open: {text}");

    // the next sign opens another document, and a link to a quest it does not start changes nothing
    walk(&mut game, &grid, id, 270, 149);
    let opened = game.wait_for("dCK", TIMEOUT, |m| matches!(m, S::DocumentOpen { .. })).unwrap();
    assert_eq!(opened, S::DocumentOpen { id: 63, date: "0706251124".into() });
    game.seen.clear();
    game.send(&[C::DocumentQuest(34)]).unwrap();
    game.send(&[C::DocumentClose]).unwrap();
    game.wait_for("dV", TIMEOUT, |m| matches!(m, S::DocumentClosed)).unwrap();
    assert!(!game.seen.iter().any(|m| matches!(m, S::Info { .. })), "{:?}", game.seen);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 118 refused over real sockets: the wanted monster of quest 118 asks for level 91 and the character is level 80. The sign of
/// the wanted on 7460 (cell 329, document 98) opens, its link starts nothing and says nothing (the reference starts no
/// quest below the minimum level and has no message), the document closes and the quest stays out of the book.
#[test]
fn character_below_the_minimum_level_is_refused_a_wanted_quest_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("wanted118", &[], 80, |_| {}) else { return };
    let cell = walk_real_route(&mut game, &pack, id, 262, &LEG_TO_606[..4]);
    let grid = real_grid(&pack, 7460);
    read_board_sign(&mut game, &grid, id, cell, (329, 98, "0706251211"), 118);
    assert!(!game.seen.contains(&notice("054", "118")), "{:?}", game.seen);
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(!list.iter().any(|q| q.id == 118), "118 is not in the book: {list:?}");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 30 over real sockets: as 34 with the answer 2109, the trophy 6871 of the 460 and 2000 kamas (minimum level 7).
#[test]
fn character_plays_quest_30_to_the_end_over_sockets() {
    wanted_at_606(30, 119, 213, 2109, (6871, 2000), (460, 80, 1), (149, 63, "0706251124"));
}

/// Quest 115 over real sockets (T243): as 34 with the answer 2550, the trophy 7351 of the 550, 6000 kamas, the sign of
/// document 93 on cell 299 (minimum level 20).
#[test]
fn character_plays_quest_115_to_the_end_over_sockets() {
    wanted_at_606(115, 201, 421, 2550, (7351, 6000), (550, 200, 1), (299, 93, "0706251135"));
}

/// Quest 33 over real sockets (T243): the answer 2112, the trophy 6874 of the 464, 33600 kamas, the sign of document 68 on
/// cell 179 (minimum level 30).
#[test]
fn character_plays_quest_33_to_the_end_over_sockets() {
    wanted_at_606(33, 113, 209, 2112, (6874, 33600), (464, 200, 1), (179, 68, "0706251126"));
}

/// Quest 32 over real sockets (T243): the answer 2111, the trophy 6873 of the 481, 19200 kamas, the sign of document 67 on
/// cell 150 (minimum level 32; the objective is the 310 of the pack, spec 41 section 26).
#[test]
fn character_plays_quest_32_to_the_end_over_sockets() {
    wanted_at_606(32, 115, 310, 2111, (6873, 19200), (481, 200, 1), (150, 67, "0706251223"));
}

/// Quest 35 over real sockets (T243): the answer 2114, the trophy 6876 of the 462, 32000 kamas, the sign of document 69 on
/// cell 180 (minimum level 41).
#[test]
fn character_plays_quest_35_to_the_end_over_sockets() {
    wanted_at_606(35, 109, 313, 2114, (6876, 32000), (462, 200, 1), (180, 69, "0706251058"));
}

/// Quest 117 over real sockets (T244): the answer 2552, the trophy 7353 of the 554, 25000 kamas, the sign of document 96 on
/// cell 119 (minimum level 50); the 554 stands on map 7609 (stand-in) and is fought there.
#[test]
fn character_plays_quest_117_to_the_end_over_sockets() {
    wanted_at_606(117, 203, 425, 2552, (7353, 25000), (554, 200, 1), (119, 96, "0706251201"));
}

/// Quest 116 over real sockets (T244): the answer 2551, the trophy 7352 of the 552, 64000 kamas, the sign of document 94 on
/// cell 269 (minimum level 61).
#[test]
fn character_plays_quest_116_to_the_end_over_sockets() {
    wanted_at_606(116, 202, 423, 2551, (7352, 64000), (552, 200, 4), (269, 94, "0706251138"));
}

/// Quest 29 over real sockets (T244): the answer 2108, the trophy 6870 of the 459, 72500 kamas, the sign of document 61 on
/// cell 120 (minimum level 81).
#[test]
fn character_plays_quest_29_to_the_end_over_sockets() {
    wanted_at_606(29, 121, 215, 2108, (6870, 72500), (459, 200, 4), (120, 61, "0802081743"));
}

/// Quest 118 over real sockets (T244): the answer 2553, the trophy 7354 of the 555, 112500 kamas, the sign of document 98 on
/// cell 329 (minimum level 91).
#[test]
fn character_plays_quest_118_to_the_end_over_sockets() {
    wanted_at_606(118, 204, 428, 2553, (7354, 112500), (555, 200, 4), (329, 98, "0706251211"));
}

/// Quest 119 over real sockets (T244): the answer 2554, the trophy 7350 of the 446, 16000 kamas, the sign of document 100 on
/// cell 300 (minimum level 32).
#[test]
fn character_plays_quest_119_to_the_end_over_sockets() {
    wanted_at_606(119, 206, 431, 2554, (7350, 16000), (446, 200, 4), (300, 100, "0706251214"));
}

/// The first dungeon end to end on the real server state (spec 50, spec 31 section 3), over sockets, with no table or map
/// written by the test: a level 1 newborn of breed 8 is grown by real fights alone (the weakest real group of each Incarnam
/// map it crosses, rest between fights, characteristic and spell points spent through `AB` and `SB`), takes quest 193 from the
/// real NPC 884 (its real rules, the forced fight against the 984 on the real placement cells of 10332), is paid the key 8545
/// by the real quest table, walks the real exits to the door keeper 886 of map 10359, spends the key on the real dungeon
/// line and fights the real fixed groups of rooms 10360 to 10363 on their real cells (every candidate of the reference
/// script, each with a grade drawn from its list). It wins rooms 10360 and 10361 alone and falls in room 10362 (seven monsters):
/// with the reference push damage the grown character does not win it. The loss rule
/// applies and the character is not taken to 10363.
#[test]
fn newborn_breed_8_grown_by_real_fights_wins_two_dungeon_rooms_and_alone_loses_the_third_over_sockets() {
    first_dungeon_end_to_end(None);
}

/// The same walk with the character raised the way the Astrub tests do it (console `LEVEL`, then `AB` and `SB` packets) to
/// level 40: it wins the same three rooms and falls in the boss room too (the group test below wins it).
#[test]
fn newborn_breed_8_raised_by_the_console_wins_three_dungeon_rooms_and_alone_loses_the_boss_room_over_sockets() {
    first_dungeon_end_to_end(Some(CONSOLE_DUNGEON_LEVEL));
}

/// T198 (spec 50): the same walk with the character raised to level 200 by the console: the four rooms and the boss are won,
/// the table of the fights is written. One copy only, in the foreground (`--ignored`).
#[test]
#[ignore = "the level 200 tour of Incarnam is long (spec 50, T198)"]
fn level_200_breed_8_plays_the_dungeon_of_incarnam_over_sockets() {
    first_dungeon_end_to_end(Some(T198_LEVEL));
}

/// The level the console raises the character to before the dungeon.
// stronger since blocked pushes hurt (T338, reference push damage)
const CONSOLE_DUNGEON_LEVEL: u32 = 40;

/// T198 (spec 50): the level 200 character plays the dungeon of Incarnam, writes a row per fight and recovers between rooms.
const T198_LEVEL: u32 = 200;
/// The bread of the bag of the T198 character (item type 33, heals 50 to 100 life).
const T198_BREAD: u32 = 520;

/// One row of the T198 table: the fight (label, group), life at the placement and at the end, life taken, given back, turns,
/// experience, kamas and items of the fight end.
fn t198_row(label: &str, members: &[(u32, u8)], d: &FightDetail) -> String {
    format!(
        "{label} | group {members:?} | won {} | life {}/{} -> {} | taken {} | healed {} | turns {} | xp {} | kamas {} | items {:?}",
        d.won, d.start, d.max, d.end, d.taken, d.healed, d.turns, d.xp, d.kamas, d.items
    )
}

/// Recovery after the fight of `room` (T198): the first room, a rest standing for 60 s then a sit of 60 s; the second, a bread
/// from the bag; the third, a long sit. Each step writes a row with the life the character has after it (the sheet).
fn t198_recover(game: &mut Connection, clock: &game_server::Clock, bread: u32, room: u32, rows: &mut Vec<String>) {
    let from = game.seen.len();
    match room {
        10360 => {
            clock.advance(60_000);
            game.send(&[C::UseEmote(1)]).unwrap();
            game.wait_for("eUK", TIMEOUT, |m| matches!(m, S::EmoteUsed { .. })).unwrap();
            clock.advance(60_000);
            game.send(&[C::UseEmote(1)]).unwrap();
            game.wait_for("eUK", TIMEOUT, |m| matches!(m, S::EmoteUsed { .. })).unwrap();
        }
        10361 => {
            game.send(&[C::UseItem(bread)]).unwrap();
            game.wait_for("Im01", TIMEOUT, |m| matches!(m, S::Info { code, .. } if code == "01")).unwrap();
        }
        _ => rest(game, clock),
    }
    let told: Vec<String> = game.seen[from..]
        .iter()
        .filter_map(|m| match m {
            S::LifeRegained(n) => Some(format!("life regained {n}")),
            S::Info { code, params } => Some(format!("notice {code} {params:?}")),
            S::Stats(sheet) => sheet.life().map(|(now, most)| format!("sheet life {now}/{most}")),
            S::ItemQuantity { id, quantity } => Some(format!("item {id} x{quantity}")),
            S::ItemRemoved(id) => Some(format!("item {id} gone")),
            _ => None,
        })
        .collect();
    rows.push(format!("after room {room}: {told:?}"));
}

fn first_dungeon_end_to_end(console_level: Option<u32>) {
    let Some(pack) = real_pack() else { return };
    LEVELED.set(console_level.is_some());
    let players =
        store::Players { characters: vec![real_character(1, ACCOUNT, NAME, 1, BIRTH, 0)], ..store::Players::default() };
    LEVELED.set(false);
    let t198 = console_level == Some(T198_LEVEL);
    let bread = std::cell::Cell::new(0u32);
    let Some((login_address, game_port, _store, dir)) = real_server(
        &format!("dungeon-e2e-{}", console_level.is_some()),
        players,
        &format!("{ACCOUNT}:{PASSWORD}:Tester\n"),
        |game| {
            SESSION_CLOCK.with(|c| *c.borrow_mut() = Some(game.clock.clone()));
            if t198 {
                bread.set(game.inventories.lock().unwrap().create(&game.items, NAME, T198_BREAD, 20, false, 0));
            }
        },
    ) else {
        return;
    };
    let clock = SESSION_CLOCK.with(|c| c.borrow().clone()).expect("the clock");
    // the class spells the character starts with, at their first grades: the fight player casts them
    let classes = game_server::spells::ClassSpells::parse(&pack_file("feiticos-classe.txt")).unwrap();
    let all_spells = pack_file("feiticos.txt");
    let starting = classes.of(BREED.0);
    let fight_spells: Vec<PackSpell> = all_spells
        .lines()
        .filter(|l| {
            let mut f = l.split(':');
            let (n, lv) = (f.next().unwrap(), f.next().unwrap());
            starting.iter().any(|s| n == s.spell.to_string() && lv == s.level.to_string())
        })
        .map(PackSpell::parse)
        .collect();
    PACK_SPELLS.with(|slot| *slot.borrow_mut() = fight_spells);
    let monster_level: BTreeMap<(u32, u8), u32> = pack_file("monstros-fichas.txt")
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            Some(((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?), f.get(2)?.parse().ok()?))
        })
        .collect();
    let mut rows: Vec<String> = Vec::new();
    let mut grind = Grind {
        levels: game_server::experience::Levels::parse(&pack_file("experiencia.txt")).unwrap(),
        costs: game_server::boost::BoostCosts::parse(&pack_file("custos-capital.txt")).unwrap(),
        monster_level,
        target: DUNGEON_LEVEL,
        spell_141: starting.iter().find(|k| k.spell == 141).unwrap().level,
        lines_141: all_spells
            .lines()
            .filter(|l| l.starts_with("141:"))
            .map(|l| (l.split(':').nth(1).unwrap().parse().unwrap(), PackSpell::parse(l)))
            .collect(),
        fights: 0,
        xp: 0,
    };

    let (mut game, list) = open_game(&login_address, game_port);
    let id = list[0].id;
    select(&mut game, id);
    assert_eq!(enter_map(&mut game, id), (BIRTH.0, Some(BIRTH.1)));
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };

    // the real route to quest 193; with no console level the character grows by real fights on the maps the way crosses
    let started = std::time::Instant::now();
    if let Some(level) = console_level {
        grow_character(&mut game, level);
    }
    let route = real_route(&pack, BIRTH.0, BIRTH.1, 10332);
    eprintln!("route: {:?}", destinations(&route));
    let mut cell = BIRTH.1;
    for &(map, exit_cell, to, arrival) in &route {
        walk(&mut game, &real_grid(&pack, map), id, cell, exit_cell);
        cell = arrive(&mut game, id, to).expect("my cell");
        assert_eq!(cell, arrival, "the arrival cell of the real exit {map}:{exit_cell} -> {to}");
        if console_level.is_none() && matches!(to, 10295 | 10297 | 10301 | 10302 | 10312) {
            cell = grind.on_map(&mut game, &real_grid(&pack, to), id, to, cell, &clock);
        }
    }
    if console_level.is_none() {
        eprintln!("level {} after {} fights in {:?}", grind.level(), grind.fights, started.elapsed());
        assert!(grind.level() >= DUNGEON_LEVEL, "grown to level {DUNGEON_LEVEL} by real fights alone");
    }
    let grid = real_grid(&pack, 10332);
    let (keeper_884, keeper_886) = (real_actor(10332, 884), real_actor(10359, 886));

    // 884: 3813 -> 3349 starts the quest (054); the forced fight against the 984 follows the end of the dialog
    game.seen.clear();
    talk_chain_to(&mut game, keeper_884, &[(3813, 3349)]);
    assert!(game.seen.contains(&notice("054", "193")), "{:?}", game.seen);
    let S::FightJoined(join) = game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap() else {
        unreachable!()
    };
    let mut fs = FightState::new(join, id.0);
    let after = game.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
    for m in &game.seen[after..] {
        fs.apply(m, 0);
    }
    if !game.seen.iter().any(|m| matches!(m, S::FightPlaces(_))) {
        let places = game.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
        fs.apply(&places, 0);
    }
    if let Some(foe) = fs.fighters.values().find(|f| f.team != Some(fs.my_team)).map(|f| f.cell) {
        let place = fs.places[usize::from(fs.my_team)]
            .iter()
            .copied()
            .filter(|c| fs.place(*c).is_ok())
            .max_by_key(|c| grid.distance(*c, foe))
            .expect("a free placement cell");
        game.send(&[fs.place(place).unwrap()]).unwrap();
    }
    game.send(&[C::Ready(true)]).unwrap();
    game.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();
    assert!(play_fight(&mut game, &mut fs, &grid), "the fight ends with a GE message");
    assert!(fs.my_fighter().is_some_and(|me| me.life > 0), "the character is alive");
    game.seen.clear();
    game.send(&[C::CreateGame(1)]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 10332)).unwrap();
    cell = read_content(&mut game, id).expect("my cell");
    rest(&mut game, &clock);

    // 884 again: the objective 794 ends the quest (056), 55 XP (08) and the key 8545 (021) come as the reward
    game.seen.clear();
    game.send(&[C::DialogStart(keeper_884)]).unwrap();
    game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { question: 3815, .. })).unwrap();
    game.send(&[C::DialogEnd]).unwrap();
    game.send(&[C::QuestList]).unwrap();
    let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
        unreachable!()
    };
    assert!(list.iter().any(|q| q.id == 193 && q.finished), "193 is finished: {list:?}");
    for (code, params) in [("056", "193"), ("08", "55"), ("021", "1~8545")] {
        assert!(game.seen.contains(&notice(code, params)), "{code} {params}: {:?}", game.seen);
    }

    // the real exits to the map of the dungeon door (10352): the keeper 886 there gives quest 198 (answers 3354, 3355 and
    // 3356), then the way past the rock to its exit cell 84
    let to_door = real_route(&pack, 10332, cell, 10352);
    eprintln!("to the door: {:?}", destinations(&to_door));
    cell = walk_real_route(&mut game, &pack, id, cell, &to_door);
    start_quest_198(&mut game);
    cell = pass_the_rock(&mut game, &pack, id, cell, &clock, true);
    assert_eq!(cell, 277, "the arrival cell on the map of the door keeper");

    // the keeper 886 of 10359: the question of the dungeon offers the key; the key is spent and the first room follows
    game.seen.clear();
    game.send(&[C::DialogStart(keeper_886)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(
        matches!(&asked, S::DialogQuestion { question: 3828, answers, .. } if answers == &vec![3358u32, 3359]),
        "the key's answer and the way back: {asked:?}"
    );
    // the way back (3359) sends the character to the map before the door (10335, cell 267) and takes nothing; it walks
    // back, passes the rock (still open, then opened again) and asks again
    game.send(&[C::DialogAnswer { question: 3828, answer: 3359 }]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 10335)).unwrap();
    cell = read_content(&mut game, id).expect("my cell");
    assert_eq!(cell, 267, "the way back lands on the map before the door");
    let back = real_route(&pack, 10335, cell, 10352);
    cell = walk_real_route(&mut game, &pack, id, cell, &back);
    cell = pass_the_rock(&mut game, &pack, id, cell, &clock, false);
    assert_eq!(cell, 277, "the arrival cell on the map of the door keeper, again");
    game.seen.clear();
    game.send(&[C::DialogStart(keeper_886)]).unwrap();
    game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { question: 3828, .. })).unwrap();
    game.send(&[C::DialogAnswer { question: 3828, answer: 3358 }]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 10360)).unwrap();
    assert!(game.seen.contains(&notice("022", "1~8545")), "the key is spent: {:?}", game.seen);
    cell = read_content(&mut game, id).expect("my cell");
    assert_eq!(cell, 364, "the key lands on the entry cell of the first room");

    // the four rooms: the one fixed group of each stands on its real cell (`grupos-fixos.txt`) with every candidate of the
    // reference script as a member; the win drops the character on the entry cell of the next room (spec 50 section 3)
    for (room, next, landing, group_cell) in
        [(10360u32, 10361u32, 379, 238), (10361, 10362, 320, 256), (10362, 10363, 305, 373), (10363, 10364, 305, 213)]
    {
        let groups = group_members(&game.seen);
        assert_eq!(groups.len(), 1, "one fixed group in room {room}: {groups:?}");
        let (_, at, members) = groups[0].clone();
        assert_eq!(at, group_cell, "the real cell of the group of room {room}");
        eprintln!("room {room}: {members:?}");
        let (landed, _, outcome) =
            fight_group(&mut game, &real_grid(&pack, room), id, cell, group_cell, next, Duration::from_secs(120));
        let detail = LIFE_TRACK.with(|t| t.borrow().clone());
        rows.push(t198_row(&format!("room {room}"), &members, &detail));
        if t198 {
            eprintln!("{}", rows.last().unwrap());
        }
        let lost_room = if console_level.is_some() { 10363 } else { 10362 };
        if room == lost_room && !t198 {
            // the boss room of 8 monsters with a level 24 boss is beyond a character alone (level 40 raised by the console);
            // the fights-only character falls one room earlier, in room 10362 (seven monsters): it falls, and the
            // loss rule applies (spec 50 section 4): no destination of the win, the character is back on a map before
            // the dungeon with energy left
            assert!(
                outcome.ended && !outcome.alive,
                "the character falls in the boss room (ended {} alive {})",
                outcome.ended,
                outcome.alive
            );
            game.seen.clear();
            game.send(&[C::CreateGame(1)]).unwrap();
            let back = game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
            assert!(matches!(back, S::MapData { map: m, .. } if m.0 != 10364 && m.0 != 10363), "{back:?}");
            drop(game);
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        assert!(
            outcome.ended && outcome.alive && outcome.foes_down,
            "room {room} lost: {members:?} (ended {} alive {} down {})",
            outcome.ended,
            outcome.alive,
            outcome.foes_down
        );
        cell = landed.expect("my cell");
        assert_eq!(cell, landing, "the win of room {room} lands on the entry cell of room {next}");
        if t198 {
            t198_recover(&mut game, &clock, bread.get(), room, &mut rows);
        } else {
            rest(&mut game, &clock);
        }
    }

    // the exit map: the keeper 886 speaks about the way out (the rules of `roteiros-masmorra.txt`), and the answer takes the
    // character back to the map before the door
    let way_out = real_actor(10364, 886);
    game.seen.clear();
    game.send(&[C::DialogStart(way_out)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(
        matches!(&asked, S::DialogQuestion { question: 3829, answers, .. } if answers == &vec![3360u32, 3361]),
        "{asked:?}"
    );
    game.send(&[C::DialogAnswer { question: 3829, answer: 3360 }]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 10335)).unwrap();
    assert_eq!(read_content(&mut game, id), Some(267), "the way out of the dungeon");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = game_port;
    if t198 {
        let table = rows.join("\n");
        eprintln!("T198 table:\n{table}");
        if let Some(out) = std::env::var_os("T198_OUT") {
            std::fs::write(out, table).unwrap();
        }
    }
}

/// Quest 198 from the keeper 886 of map 10352 (the rules of the reference script, by map): the question 3823 offers 3354 and
/// 3353, then 3824 (3355), 3826 (3356); the last answer starts the quest (`Im054`); a second talk gets the question 3847.
fn start_quest_198(game: &mut Connection) {
    let keeper = real_actor(10352, 886);
    game.seen.clear();
    game.send(&[C::DialogStart(keeper)]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(
        matches!(&asked, S::DialogQuestion { question: 3823, answers, .. } if answers == &vec![3354u32, 3353]),
        "{asked:?}"
    );
    for (question, answer, next) in [(3823, 3354, 3824), (3824, 3355, 3826)] {
        game.send(&[C::DialogAnswer { question, answer }]).unwrap();
        game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { question: q, .. } if *q == next)).unwrap();
    }
    game.send(&[C::DialogAnswer { question: 3826, answer: 3356 }]).unwrap();
    game.wait_for("DV", TIMEOUT, |m| matches!(m, S::DialogEnded)).unwrap();
    assert!(
        game.seen.contains(&S::Info { code: "054".into(), params: Some("198".into()) }),
        "quest 198 starts: {:?}",
        game.seen
    );
    game.seen.clear();
    game.send(&[C::DialogStart(keeper)]).unwrap();
    game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { question: 3847, .. })).unwrap();
    game.send(&[C::DialogEnd]).unwrap();
}

/// From map 10352 to the keeper map 10359 past the sliding rock of cell 98. The rock blocks the exit cell 84 (when `closed`
/// the walk there is refused); a character that ends its walk on a slab (cell 299) makes it open: the map hears the frames
/// of the door (`GDF` 2, then 3 with the open cell in `GDC` once the clock passes the opening time) and the walk to 84 is
/// accepted. With `closed` false the rock is already open (another character opened it): no frames are waited for. Returns the arrival cell on 10359.
fn pass_the_rock(
    game: &mut Connection,
    pack: &Path,
    id: CharacterId,
    cell: i32,
    clock: &game_server::Clock,
    closed: bool,
) -> i32 {
    let open = open_door_grid(pack);
    let mut cell = cell;
    if closed {
        // the walk the client plans through the rock is cut short before it: the character stops next to cell 98
        let cells = find_path(&open, cell, 84, &PathOptions::default()).expect("a path through the open rock");
        game.send(&[C::RequestMove(compress(&open, cell, &cells, false).expect("a path"))]).unwrap();
        let moved = game.wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == id.0)).unwrap();
        let S::Movement { action, path, .. } = moved else { unreachable!("{moved:?}") };
        let end = path.destination().map(|c| i32::from(c.0)).expect("the end of the walk");
        assert!(path.0.iter().all(|step| step.cell.0 != 98 && step.cell.0 != 84), "the rock blocks: {path:?}");
        game.send(&[C::ActionFinished(action)]).unwrap();
        cell = end;
    }
    let frame = |n: u32| move |m: &S| matches!(m, S::MapObjects(v) if v.iter().any(|o| o.cell.0 == 98 && o.state == n));
    game.seen.clear();
    walk(game, &real_grid(pack, 10352), id, cell, 299);
    if closed {
        game.wait_for("GDF 2", TIMEOUT, frame(2)).unwrap();
    }
    clock.advance(3_400);
    if closed {
        game.wait_for("GDF 3", TIMEOUT, frame(3)).unwrap_or_else(|_| panic!("the rock opens: {:?}", game.seen));
        assert!(game.seen.iter().any(|m| matches!(m, S::CellChange { cell, .. } if cell.0 == 98)), "{:?}", game.seen);
    }
    walk(game, &open, id, 299, 84);
    arrive(game, id, 10359).expect("my cell")
}

/// The real grid of map 10352 with the sliding rock of cell 98 open (movement 4, the open phase of the door animation): what
/// the client plans its walks on once it has heard `GDC`.
fn open_door_grid(pack: &Path) -> retro_game::grid::Grid {
    let mut grid = real_grid(pack, 10352);
    grid.cells[98].movement = 4;
    grid
}

/// The first dungeon played by a group, over sockets, on the real server state: `size` breed 8 characters raised by the
/// console `LEVEL` to `level` and built as a player builds one (`AB` and `SB`), each with a key 8545 (console `ITEM`), walk
/// the real exits to the door keeper 886, spend the key, and fight the four rooms together (the leader walks onto the
/// fixed group, the others join its fight in the placement, each plays its own turns). In the boss room 10363, which one
/// character alone does not survive, the group wins; it reaches 10364 and leaves by the keeper 886: the leader by the
/// answer 3360 (map 10335, cell 267), the mates by 3361 (map 10354, cell 297).
fn first_dungeon_group(level: u32, size: usize) {
    let Some(pack) = real_pack() else { return };
    LEVELED.set(true);
    let names: Vec<String> = (0..size).map(|i| format!("Grupo{}", i + 1)).collect();
    let players = store::Players {
        characters: names
            .iter()
            .enumerate()
            .map(|(i, name)| real_character(i as u64 + 1, &format!("acct{}", i + 1), name, 1, BIRTH, 0))
            .collect(),
        ..store::Players::default()
    };
    LEVELED.set(false);
    let accounts: String = (0..size).map(|i| format!("acct{0}:pass{0}:Tester\n", i + 1)).collect();
    let Some((login_address, game_port, _store, dir)) =
        real_server(&format!("dungeon-group-{level}-{size}"), players, &accounts, |game| {
            SESSION_CLOCK.with(|c| *c.borrow_mut() = Some(game.clock.clone()));
        })
    else {
        return;
    };
    let clock = SESSION_CLOCK.with(|c| c.borrow().clone()).expect("the clock");
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let route = real_route(&pack, BIRTH.0, BIRTH.1, 10352);
    let mut group: Vec<(Connection, CharacterId)> = Vec::new();
    let mut cells: Vec<i32> = Vec::new();
    for n in 0..size {
        let (mut game, list) =
            open_game_as(&login_address, game_port, &format!("acct{}", n + 1), &format!("pass{}", n + 1));
        let id = list[0].id;
        select(&mut game, id);
        assert_eq!(enter_map(&mut game, id), (BIRTH.0, Some(BIRTH.1)));
        grow_character(&mut game, level);
        game.send(&[C::AdminCommand("ITEM 8545".into())]).unwrap();
        game.wait_for("OAKO", TIMEOUT, |m| matches!(m, S::ItemsAdded(_))).unwrap();
        // the real exits to the map of the dungeon door (10352), then its exit cell 84 past the rock the slabs open
        let mut cell = walk_real_route(&mut game, &pack, id, BIRTH.1, &route);
        cell = pass_the_rock(&mut game, &pack, id, cell, &clock, n == 0);
        assert_eq!(cell, 277, "the arrival cell on the map of the door keeper");
        game.seen.clear();
        game.send(&[C::DialogStart(real_actor(10359, 886))]).unwrap();
        game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { question: 3828, .. })).unwrap();
        game.send(&[C::DialogAnswer { question: 3828, answer: 3358 }]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 10360)).unwrap();
        assert!(game.seen.contains(&notice("022", "1~8545")), "the key is spent: {:?}", game.seen);
        cells.push(read_content(&mut game, id).expect("my cell"));
        group.push((game, id));
    }
    assert!(cells.iter().all(|c| *c == 364), "the key lands everyone on the entry cell of the first room: {cells:?}");

    for (room, next, landing, group_cell) in
        [(10360u32, 10361u32, 379, 238), (10361, 10362, 320, 256), (10362, 10363, 305, 373), (10363, 10364, 305, 213)]
    {
        let groups = group_members(&group[0].0.seen);
        assert_eq!(groups.len(), 1, "one fixed group in room {room}: {groups:?}");
        assert_eq!(groups[0].1, group_cell, "the real cell of the group of room {room}");
        eprintln!("room {room}: {:?}", groups[0].2);
        let results = fight_group_together(
            &mut group,
            &real_grid(&pack, room),
            cells[0],
            group_cell,
            next,
            Duration::from_secs(120),
        );
        let summary: Vec<(bool, bool, bool)> =
            results.iter().map(|r| (r.outcome.ended, r.outcome.alive, r.outcome.foes_down)).collect();
        for (r, name) in results.iter().zip(&names) {
            assert!(
                r.outcome.ended && r.outcome.alive && r.outcome.foes_down,
                "{name} lost room {room}: {:?} (ended {} alive {} down {}); the group (ended, alive, down): {summary:?}",
                groups[0].2,
                r.outcome.ended,
                r.outcome.alive,
                r.outcome.foes_down
            );
            assert_eq!(r.cell, Some(landing), "the win of room {room} lands {name} on the entry cell of room {next}");
        }
        for (game, _) in group.iter_mut() {
            rest(game, &clock);
        }
        cells.iter_mut().for_each(|c| *c = landing);
    }

    // the exit map: the keeper 886 speaks about the way out; the leader takes the first answer (back to the map before
    // the door), the mates the second (the map of the key quest)
    let way_out = real_actor(10364, 886);
    for (n, (game, id)) in group.iter_mut().enumerate() {
        let (answer, map, cell) = if n == 0 { (3360u32, 10335u32, 267) } else { (3361, 10354, 297) };
        game.seen.clear();
        game.send(&[C::DialogStart(way_out)]).unwrap();
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        assert!(
            matches!(&asked, S::DialogQuestion { question: 3829, answers, .. } if answers == &vec![3360u32, 3361]),
            "{asked:?}"
        );
        game.send(&[C::DialogAnswer { question: 3829, answer }]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == map)).unwrap();
        assert_eq!(read_content(game, *id), Some(cell), "the way out of the dungeon by the answer {answer}");
    }
    drop(group);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The level of the characters of the group test: at 30 the boss room is won with a casualty now and then (the dice of a
/// fight come from the clock), so the group is raised well above it and the test does not depend on the draws.
const GROUP_LEVEL: u32 = 40;

/// A group of four level 40 characters wins the four rooms of the first dungeon, the boss room included (one alone falls
/// there, two fall, three win with a casualty), and leaves by the keeper.
#[test]
fn four_console_raised_breed_8_characters_win_the_four_dungeon_rooms_together_and_leave_by_the_keeper_over_sockets() {
    first_dungeon_group(GROUP_LEVEL, 4);
}

/// The level the real-server dungeon walk grows to by fights before quest 193.
const DUNGEON_LEVEL: u32 = 14;

/// The ten rooms of the second dungeon (`masmorras.txt`, `grupos-fixos.txt`): the map, the map a win leads to, the cell it
/// lands on and the cell of the fixed group.
const SECOND_DUNGEON_ROOMS: [(u32, u32, i32, i32); 10] = [
    (2073, 2074, 409, 270),
    (2074, 2075, 409, 267),
    (2075, 2076, 409, 211),
    (2076, 2077, 409, 282),
    (2077, 2079, 409, 270),
    (2079, 2080, 409, 183),
    (2080, 2081, 409, 183),
    (2081, 2082, 409, 296),
    (2082, 2083, 409, 268),
    (2083, 2084, 395, 269),
];

/// The level of the characters of the second dungeon.
const SECOND_DUNGEON_LEVEL: u32 = 50;

/// The characters of a test of the second dungeon at its first room.
struct SecondDungeonDoor {
    group: Vec<(Connection, CharacterId)>,
    names: Vec<String>,
    clock: game_server::Clock,
    dir: std::path::PathBuf,
}

/// The real server state with one breed 8 character per entry of `levels` (raised by the console `LEVEL` and built as a
/// player builds one when the level is above 1), each with a key 1568 (console `ITEM`), standing on the Astrub zaap map: they
/// walk the real exits to map 1856 and spend the key on the guardian 174 (question 660, answer 564, notice `022`); all stand on
/// the entry cell 409 of room 2073. None without the pack.
fn second_dungeon_door(name: &str, levels: &[u32]) -> Option<SecondDungeonDoor> {
    let pack = real_pack()?;
    LEVELED.set(true);
    let names: Vec<String> = (0..levels.len()).map(|i| format!("Grupo{}", i + 1)).collect();
    let players = store::Players {
        characters: names
            .iter()
            .enumerate()
            .map(|(i, name)| real_character(i as u64 + 1, &format!("acct{}", i + 1), name, 1, (7411, 262), 0))
            .collect(),
        ..store::Players::default()
    };
    LEVELED.set(false);
    let accounts: String = (0..levels.len()).map(|i| format!("acct{0}:pass{0}:Tester\n", i + 1)).collect();
    let (login_address, game_port, _store, dir) =
        real_server(&format!("dungeon2-{name}"), players, &accounts, |game| {
            SESSION_CLOCK.with(|c| *c.borrow_mut() = Some(game.clock.clone()));
        })?;
    let clock = SESSION_CLOCK.with(|c| c.borrow().clone()).expect("the clock");
    let route = real_route(&pack, 7411, 262, 1856);
    eprintln!("route to the keeper: {:?}", destinations(&route));
    let mut group: Vec<(Connection, CharacterId)> = Vec::new();
    for (n, &level) in levels.iter().enumerate() {
        let (mut game, list) =
            open_game_as(&login_address, game_port, &format!("acct{}", n + 1), &format!("pass{}", n + 1));
        let id = list[0].id;
        select(&mut game, id);
        assert_eq!(enter_map(&mut game, id), (7411, Some(262)));
        if level > 1 {
            grow_character(&mut game, level);
        }
        game.send(&[C::AdminCommand("ITEM 1568".into())]).unwrap();
        game.wait_for("OAKO", TIMEOUT, |m| matches!(m, S::ItemsAdded(_))).unwrap();
        walk_real_route(&mut game, &pack, id, 262, &route);
        spend_key_on_the_guardian(&mut game, id);
        group.push((game, id));
    }
    Some(SecondDungeonDoor { group, names, clock, dir })
}

/// The character, standing on map 1856 with the key 1568, spends it on the guardian 174 (question 660, answer 564, notice
/// `022`) and lands on the entry cell 409 of room 2073.
fn spend_key_on_the_guardian(game: &mut Connection, id: CharacterId) {
    game.seen.clear();
    game.send(&[C::DialogStart(real_actor(1856, 174))]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(
        matches!(&asked, S::DialogQuestion { question: 660, answers, .. } if answers == &vec![564u32]),
        "the key's answer: {asked:?}"
    );
    game.send(&[C::DialogAnswer { question: 660, answer: 564 }]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 2073)).unwrap();
    assert!(game.seen.contains(&notice("022", "1~1568")), "the key is spent: {:?}", game.seen);
    assert_eq!(read_content(game, id), Some(409), "the key lands on the entry cell of the first room");
}

/// The second dungeon played by a group, over sockets, on the real server state: `size` breed 8 characters raised by the
/// console `LEVEL` to `level` and built as a player builds one, each with a key 1568 (console `ITEM`: stand-in for the
/// reward of quest 151, which `character_plays_quest_151_to_the_end_over_sockets` plays), start on the Astrub zaap map,
/// walk the real exits to map 1856, spend the key on the guardian 174 (question 660, answer 564) and win the ten rooms
/// together; the exit keeper 177 of map 2084 gives the ring 1728 and takes them back to 1856.
fn second_dungeon_group(level: u32, size: usize) {
    let Some(door) = second_dungeon_door(&format!("group-{level}-{size}"), &vec![level; size]) else { return };
    clear_second_dungeon(door);
}

/// The ten rooms of the second dungeon won by the group of `door` (all standing on the entry cell of the first room), and
/// the way out by the keeper 177 of map 2084; the folder of the door is removed at the end.
fn clear_second_dungeon(mut door: SecondDungeonDoor) {
    let Some(pack) = real_pack() else { return };
    let (clock, dir, names) = (door.clock.clone(), door.dir.clone(), door.names.clone());
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    let group = &mut door.group;
    for (room, next, landing, group_cell) in SECOND_DUNGEON_ROOMS {
        let groups = group_members(&group[0].0.seen);
        assert_eq!(groups.len(), 1, "one fixed group in room {room}: {groups:?}");
        assert_eq!(groups[0].1, group_cell, "the real cell of the group of room {room}");
        let from = if room == 2073 { 409 } else { SECOND_DUNGEON_ROOMS.iter().find(|r| r.1 == room).unwrap().2 };
        eprintln!("room {room}: {:?}", groups[0].2);
        let results =
            fight_group_together(group, &real_grid(&pack, room), from, group_cell, next, Duration::from_secs(180));
        let summary: Vec<(bool, bool, bool)> =
            results.iter().map(|r| (r.outcome.ended, r.outcome.alive, r.outcome.foes_down)).collect();
        for (r, name) in results.iter().zip(&names) {
            assert!(
                r.outcome.ended && r.outcome.alive && r.outcome.foes_down,
                "{name} lost room {room}: {:?}; the group (ended, alive, down): {summary:?}",
                groups[0].2
            );
            assert_eq!(r.cell, Some(landing), "the win of room {room} lands {name} on the entry cell of room {next}");
        }
        for (game, _) in group.iter_mut() {
            rest(game, &clock);
        }
    }

    // the exit keeper 177 of map 2084: the question 677 offers 605, which pays the ring 1728 and takes the character
    // back to the map of the guardian
    let way_out = real_actor(2084, 177);
    for (game, id) in group.iter_mut() {
        game.seen.clear();
        game.send(&[C::DialogStart(way_out)]).unwrap();
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        assert!(
            matches!(&asked, S::DialogQuestion { question: 677, answers, .. } if answers == &vec![605u32]),
            "{asked:?}"
        );
        game.send(&[C::DialogAnswer { question: 677, answer: 605 }]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 1856)).unwrap();
        assert!(game.seen.contains(&notice("021", "1~1728")), "the ring is paid: {:?}", game.seen);
        assert_eq!(read_content(game, *id), Some(226), "the way out of the dungeon");
    }
    drop(door);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The candidates (level, experience) of the random groups of each map, how many groups it holds and the most monsters
/// one group has (the smallest and the largest: each group's size is drawn between them).
type GrindMaps = BTreeMap<u32, (Vec<(f64, f64)>, u32, (u32, u32))>;

/// A party of characters growing by real fights alone: the numbers it reads from the pack and what it does with them.
/// The party fights the random groups of the real maps, as a player does: it goes to the map whose groups are about its
/// level (the mean level of the candidates of `grupos-mapas.txt`), fights the strongest group it can beat, sits to heal and,
/// after each level, spends the characteristic points on the element of its best spells and the spell points on those
/// spells, the way `grow_character` builds a character (the choice is the same; the points come one level at a time).
struct PartyGrind {
    levels: game_server::experience::Levels,
    costs: game_server::boost::BoostCosts,
    classes: game_server::spells::ClassSpells,
    table: game_server::spells::SpellTable,
    all_spells: String,
    /// Level of each (monster, grade) from the pack sheets.
    monster_level: BTreeMap<(u32, u8), u32>,
    /// The sheet of each (monster, grade): life, AP, the spells it holds and the highest of its characteristics.
    monster_sheet: BTreeMap<(u32, u8), MonsterSheet>,
    /// What each member of the party holds now (set by `spend`): the risk estimate of a group reads it (spec 50, T227).
    power: Vec<Option<MemberPower>>,
    /// The maps one exit leads to, from each map.
    neighbours: BTreeMap<u32, Vec<u32>>,
    /// Experience of each (monster, grade) from the pack rewards.
    reward: BTreeMap<(u32, u8), f64>,
    /// The candidates (level, experience) of the random groups of each map, how many groups it holds and the most monsters
    /// one group has.
    maps: GrindMaps,
    /// The characteristic of the element the party builds, and the three best spells of that element at the final level.
    element: retro_protocol::inventory::BaseStat,
    best: Vec<(u32, f64)>,
    /// The class spell that gives the caster life for ten turns or more (effect 125), raised with the points the others leave.
    life_spell: Option<u32>,
    /// The self buff of damage the class has (spell 144 here): upgraded with the damage spells and cast first in a fight.
    buff: Option<u32>,
    /// Grade of each spell each character holds (they are built alike).
    grades: Vec<BTreeMap<u32, u8>>,
    fights: u32,
    /// What each map paid in this run (see `record`), and the seconds and exits walked so far.
    rates: BTreeMap<u32, MapRate>,
    hops: (f64, u32),
    /// Whether the seconds the rates are kept in come from the model (`FIGHT_SECS`, `VISIT_SECS`) and not from the wall
    /// clock: the route of a short climb then does not depend on how busy the machine is, so the same fights are drawn
    /// on every run (T219).
    modeled: bool,
    /// When the grind began: the climb limit counts from here, over every `grow` call of the stretch.
    born: std::time::Instant,
}

/// The sheet of one monster grade, from `monstros-fichas.txt`.
struct MonsterSheet {
    life: f64,
    ap: f64,
    spells: Vec<(u32, u8)>,
    /// The highest of the characteristics the sheet lists (the first grade holds them; the others take them).
    stat: f64,
}

/// What one member of the party can do in a round and take before it falls, from its own sheet.
#[derive(Clone, Copy)]
struct MemberPower {
    life: f64,
    damage: f64,
}

/// How much of the average damage a member lands in a real fight (the foe resists, stands out of reach or out of sight,
/// the spell is refused for its limits): measured on the fights of room 8547 and 8544 of the list-style dungeon (T227).
const FIGHT_EFFICIENCY: f64 = 0.35;
/// The share of the foe's damage that falls on the party: the foes fall one by one while the fight runs, and some stand out of
/// reach at first.
const FOE_UPTIME: f64 = 0.4;
/// How many times the life of the party must cover the damage the estimate expects: the margin of the estimate.
const RISK_MARGIN: f64 = 1.5;

/// The damage one turn gives from a list of `(AP, average damage, casts per turn, turns of wait)` and `ap` points: the best
/// damage for the AP first, as the fight player casts.
fn burst(spells: &[(f64, f64, u32, u32)], ap: f64) -> f64 {
    let mut list = spells.to_vec();
    list.sort_by(|a, b| (b.1 / b.0.max(1.0)).total_cmp(&(a.1 / a.0.max(1.0))));
    let mut left = ap;
    let mut total = 0.0;
    for (cost, average, per_turn, wait) in list {
        if cost <= 0.0 || average <= 0.0 {
            continue;
        }
        let mut casts = (left / cost).floor();
        if per_turn > 0 {
            casts = casts.min(f64::from(per_turn));
        }
        if wait > 0 {
            casts = casts.min(1.0);
            total += average * casts / f64::from(wait + 1);
        } else {
            total += average * casts;
        }
        left -= cost * casts;
    }
    total
}

/// What the party earned on a map in this run: decaying sums of the experience of one member, of the seconds and of the
/// fights, the level at the last note and how many notes there are.
struct MapRate {
    level: u32,
    xp: f64,
    secs: f64,
    weight: f64,
    fights: u32,
}

impl PartyGrind {
    /// The tables of the pack, and the build planned for a party that ends at level `target`.
    fn new(target: u32, size: usize) -> PartyGrind {
        use retro_protocol::inventory::BaseStat;
        let monster_level: BTreeMap<(u32, u8), u32> = pack_file("monstros-fichas.txt")
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split(':').collect();
                Some(((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?), f.get(2)?.parse().ok()?))
            })
            .collect();
        let mut neighbours: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for line in pack_file("saidas.txt").lines().filter(|l| !l.starts_with('#')) {
            let Some((start, end)) = line.split_once('>') else { continue };
            let from = start.split(':').next().and_then(|m| m.parse::<u32>().ok());
            let to = end.split(':').next().and_then(|m| m.parse::<u32>().ok());
            if let (Some(from), Some(to)) = (from, to) {
                neighbours.entry(from).or_default().push(to);
            }
        }
        let reward: BTreeMap<(u32, u8), f64> = pack_file("monstros-recompensas.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let f: Vec<&str> = l.split(':').collect();
                Some(((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?), f.get(2)?.parse().ok()?))
            })
            .collect();
        let maps: GrindMaps = pack_file("grupos-mapas.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let f: Vec<&str> = l.split(':').collect();
                let candidates: Vec<(f64, f64)> = f
                    .get(5)?
                    .split('|')
                    .filter_map(|c| {
                        let (m, g) = c.split_once(',')?;
                        let key = (m.parse().ok()?, g.parse().ok()?);
                        Some((f64::from(*monster_level.get(&key)?), *reward.get(&key)?))
                    })
                    .collect();
                if candidates.is_empty() {
                    return None;
                }
                Some((
                    f[0].parse().ok()?,
                    (candidates, f[1].parse().ok()?, (f.get(2)?.parse().ok()?, f.get(4)?.parse().ok()?)),
                ))
            })
            .collect();
        let all_spells = pack_file("feiticos.txt");
        let sheets = pack_file("monstros-fichas.txt");
        let stat_of_monster: BTreeMap<u32, f64> = sheets
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split(':').collect();
                let stats = f.get(9)?.split(',').filter_map(|x| x.parse::<f64>().ok()).fold(0.0, f64::max);
                Some((f.first()?.parse().ok()?, stats))
            })
            .collect();
        let monster_sheet: BTreeMap<(u32, u8), MonsterSheet> = sheets
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split(':').collect();
                let id: u32 = f.first()?.parse().ok()?;
                let spells = f
                    .get(8)?
                    .split(',')
                    .filter_map(|s| {
                        let (spell, grade) = s.split_once('@')?;
                        Some((spell.parse().ok()?, grade.parse().ok()?))
                    })
                    .collect();
                Some((
                    (id, f.get(1)?.parse().ok()?),
                    MonsterSheet {
                        life: f.get(3)?.parse().ok()?,
                        ap: f.get(4)?.parse().ok()?,
                        spells,
                        stat: stat_of_monster.get(&id).copied().unwrap_or(0.0),
                    },
                ))
            })
            .collect();
        let table = game_server::spells::load(Some(
            &Path::new(&std::env::var_os("DOFUS_RETRO_DADOS").unwrap()).join("servidor"),
        ))
        .unwrap()
        .table;
        let classes = game_server::spells::ClassSpells::parse(&pack_file("feiticos-classe.txt")).unwrap();
        // the element whose three best spells (at the final level) hit hardest, as `grow_character` picks it
        let stat_of = |spell: u32| -> Option<BaseStat> {
            let text = all_spells.lines().find(|l| l.starts_with(&format!("{spell}:5:")))?;
            let effect = text.splitn(7, ':').nth(6)?.split('|').find_map(|e| {
                e.split(',').next().and_then(|n| n.parse::<u32>().ok()).filter(|n| (96..=100).contains(n))
            })?;
            Some(match effect {
                96 => BaseStat::Chance,
                98 => BaseStat::Agility,
                99 => BaseStat::Intelligence,
                _ => BaseStat::Strength,
            })
        };
        // The build is planned for the level the strongest rooms ask (never below 40), so every stretch of a climb picks the
        // same element: the one whose spells hit hardest in one turn of the points it can pay (spec 50, T229).
        let costs = game_server::boost::BoostCosts::parse(&pack_file("custos-capital.txt")).unwrap();
        // `PARTY_PLAN` fixes the level the build is planned for: a climb past 40 keeps the element and the spells of the
        // characters it started with (spec 50, T248)
        let plan =
            std::env::var("PARTY_PLAN").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| target.max(BUILD_LEVEL));
        let mut elements: BTreeMap<u8, Vec<(u32, f64, i64)>> = BTreeMap::new();
        for k in classes.at_level(BREED.0, plan) {
            let line = all_spells.lines().find(|l| l.starts_with(&format!("{}:5:", k.spell))).map(PackSpell::parse);
            if let (Some(stat), Some(l)) = (stat_of(k.spell), line) {
                if l.average > 0.0 {
                    elements.entry(stat.number()).or_default().push((k.spell, l.average, l.ap));
                }
            }
        }
        for list in elements.values_mut() {
            list.sort_by(|a, b| (b.1 / b.2 as f64).total_cmp(&(a.1 / a.2 as f64)));
        }
        // the base the whole capital reaches on the element (one level pays 5 points; the first level pays none)
        let reach = |number: u8| {
            let (mut capital, mut base) = (5 * i64::from(plan - 1), 0u32);
            while let Some((cost, gain)) =
                costs.step(u32::from(BREED.0), number, base).filter(|(c, _)| i64::from(*c) <= capital)
            {
                capital -= i64::from(cost);
                base += gain;
            }
            base
        };
        // the damage of the best way to spend a turn of 6 AP on spells of the list, at that base (unbounded casts)
        let turn = |list: &Vec<(u32, f64, i64)>, base: u32| {
            let mut best = [0.0f64; 7];
            for ap in 1..=6usize {
                best[ap] = best[ap - 1];
                for &(_, average, cost) in list {
                    if cost as usize <= ap {
                        best[ap] = best[ap].max(best[ap - cost as usize] + average * (100.0 + f64::from(base)) / 100.0);
                    }
                }
            }
            best[6]
        };
        let (number, best) = elements
            .iter()
            .max_by(|a, b| turn(a.1, reach(*a.0)).total_cmp(&turn(b.1, reach(*b.0))))
            .map(|(n, l)| (*n, l.iter().take(3).map(|s| (s.0, s.1)).collect::<Vec<_>>()))
            .expect("a damage spell");
        eprintln!("the party builds the element {number}: spells {best:?}, base reached {}", reach(number));
        // the class spell that adds damage (effect 112) to the caster for the most turns at the least AP
        let buff = classes
            .at_level(BREED.0, plan)
            .iter()
            .filter_map(|k| {
                let text = all_spells.lines().find(|l| l.starts_with(&format!("{}:5:", k.spell)))?;
                let (ap, effect) = (text.split(':').nth(2)?.parse::<f64>().ok()?, text.splitn(7, ':').nth(6)?);
                let p: Vec<f64> = effect.split('|').next()?.split(',').filter_map(|x| x.parse().ok()).collect();
                (p.first() == Some(&112.0) && p.get(3).is_some_and(|d| *d >= 3.0))
                    .then(|| (k.spell, (p[1] + p[2]) / 2.0 * p[3] / ap))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|b| b.0);
        // the class spell that gives life for the most turns at the least AP, by the pack line of its highest grade
        let life_spell = classes
            .at_level(BREED.0, plan)
            .iter()
            .filter_map(|k| {
                let text = all_spells.lines().find(|l| l.starts_with(&format!("{}:5:", k.spell)))?;
                let (ap, effect) = (text.split(':').nth(2)?.parse::<f64>().ok()?, text.splitn(7, ':').nth(6)?);
                let p: Vec<f64> = effect.split('|').next()?.split(',').filter_map(|x| x.parse().ok()).collect();
                (p.first() == Some(&125.0) && p.get(3).is_some_and(|d| *d >= 10.0))
                    .then(|| (k.spell, (p[1] + p[2]) / 2.0 / ap))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|b| b.0)
            .filter(|_| std::env::var_os("NO_LIFE_POINTS").is_none());
        PartyGrind {
            levels: game_server::experience::Levels::parse(&pack_file("experiencia.txt")).unwrap(),
            costs: game_server::boost::BoostCosts::parse(&pack_file("custos-capital.txt")).unwrap(),
            classes,
            table,
            all_spells,
            monster_level,
            monster_sheet,
            power: vec![None; size],
            reward,
            neighbours,
            maps,
            element: BaseStat::from_number(number).unwrap(),
            best,
            buff,
            life_spell,
            grades: vec![BTreeMap::new(); size],
            fights: 0,
            rates: BTreeMap::new(),
            hops: (0.0, 0),
            modeled: target <= CHECKPOINT_EVERY,
            born: std::time::Instant::now(),
        }
    }

    /// The pack line of `spell` at `grade`.
    fn line(&self, spell: u32, grade: u8) -> Option<PackSpell> {
        self.all_spells.lines().find(|l| l.starts_with(&format!("{spell}:{grade}:"))).map(PackSpell::parse)
    }

    /// Spends what the sheet shows as a player does after a level-up: the capital on the element up to the soft cap of the
    /// level (one point per level) and on vitality above it, the spell points on the three best spells (the level the
    /// character has asks for each grade in `feiticos-nivel.txt`); then the fight player is set to the build. Returns the
    /// sheet the last answer gave.
    fn spend(
        &mut self,
        member: usize,
        game: &mut Connection,
        mut sheet: retro_protocol::map::Stats,
        level: u32,
    ) -> retro_protocol::map::Stats {
        use retro_protocol::inventory::BaseStat;
        FOE_THREAT.get_or_init(|| self.monster_sheet.keys().map(|k| (*k, self.foe_round(k))).collect());
        let number = self.element.number();
        while let Some(capital) = sheet.capital().filter(|c| *c > 0) {
            // `PARTY_WISDOM=n`: the first points go to wisdom up to a base of n, a quarter of it being the AP and MP dodge that
            // keeps the AP of the party from the foes that take them away (spec 50, T248)
            let wisdom = sheet.traits()[2].base as u32;
            let wanted = std::env::var("PARTY_WISDOM").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            if wisdom < wanted
                && self.costs.step(u32::from(BREED.0), 12, wisdom).is_some_and(|(cost, _)| i64::from(cost) <= capital)
            {
                game.send(&[C::BoostStat(BaseStat::Wisdom)]).unwrap();
                sheet = next_sheet(game);
                continue;
            }
            let base = sheet.traits()[usize::from(number - 10)].base as u32;
            let step = self
                .costs
                .step(u32::from(BREED.0), number, base)
                .filter(|(cost, _)| i64::from(*cost) <= capital)
                .filter(|(cost, _)| element_cap().map_or(*cost <= 1, |cap| base < cap));
            game.send(&[C::BoostStat(if step.is_some() { self.element } else { BaseStat::Vitality })]).unwrap();
            sheet = next_sheet(game);
        }
        for k in self.classes.at_level(BREED.0, level) {
            self.grades[member].entry(k.spell).or_insert(k.level);
        }
        loop {
            let mut raised = false;
            // the life buff comes before the damage buff: grade 5 of it holds the party longer than grade 5 of the other
            let order: Vec<u32> = self.best.iter().map(|b| b.0).chain(self.life_spell).chain(self.buff).collect();
            for spell in order {
                let Some(&grade) = self.grades[member].get(&spell) else { continue };
                if grade >= 6
                    || sheet.spell_points().unwrap_or(0) < i64::from(grade)
                    || level < self.table.required_level(spell, grade + 1)
                {
                    continue;
                }
                game.send(&[C::BoostSpell(spell)]).unwrap();
                let answer = game
                    .wait_for("SUK or SUE", TIMEOUT, |m| matches!(m, S::SpellUpgraded { .. } | S::SpellUpgradeRefused))
                    .unwrap();
                assert_eq!(answer, S::SpellUpgraded { spell, level: grade + 1 }, "spell {spell} grade {}", grade + 1);
                self.grades[member].insert(spell, grade + 1);
                sheet = next_sheet(game);
                raised = true;
            }
            if !raised {
                break;
            }
        }
        // the fight player casts the damage spells of the element at the grades the characters got; before the best spells
        // are learned, whatever damage spells it holds
        let traits: Vec<i64> = sheet.traits().iter().map(|t| t.value()).collect();
        TRAITS.set(<[i64; 6]>::try_from(traits.clone()).expect("six characteristics"));
        let limited = |sp: u32, gr: u8| {
            self.line(sp, gr).map(|l| {
                let level = self.table.level(sp, gr).expect("the spell level");
                PackSpell { limits: (level.per_turn, level.per_target, level.cooldown), ..l }
            })
        };
        let mut chosen: Vec<PackSpell> =
            self.best.iter().filter_map(|(sp, _)| self.grades[member].get(sp).and_then(|g| limited(*sp, *g))).collect();
        if chosen.is_empty() {
            chosen =
                self.grades[member].iter().filter_map(|(sp, g)| limited(*sp, *g)).filter(|l| l.average > 0.0).collect();
        }
        // what this member can do in a round, for the risk estimate of the groups it meets (T227)
        let element = traits.get(usize::from(number - 10)).copied().unwrap_or(0) as f64;
        let list: Vec<(f64, f64, u32, u32)> =
            chosen.iter().map(|c| (c.ap as f64, c.average, c.limits.0, c.limits.2)).collect();
        let ap = sheet.ap().and_then(|a| a.total).unwrap_or(6) as f64;
        self.power[member] = sheet.life().map(|(_, max)| MemberPower {
            life: max as f64,
            damage: burst(&list, ap) * (100.0 + element) / 100.0 * FIGHT_EFFICIENCY,
        });
        PACK_SPELLS.with(|slot| *slot.borrow_mut() = chosen);
        if std::env::var_os("FIGHT_LOG").is_some() {
            eprintln!("member {member}: buff {:?}, grades {:?}, traits {traits:?}", self.buff, self.grades[member]);
        }
        LIFE_BUFF.set(
            self.grades[member]
                .iter()
                .filter_map(|(&spell, &grade)| {
                    let text = self.all_spells.lines().find(|l| l.starts_with(&format!("{spell}:{grade}:")))?;
                    let ap: i64 = text.split(':').nth(2)?.parse().ok()?;
                    let p: Vec<f64> = text
                        .splitn(7, ':')
                        .nth(6)?
                        .split('|')
                        .next()?
                        .split(',')
                        .filter_map(|x| x.parse().ok())
                        .collect();
                    (p.first() == Some(&125.0) && p.get(3).is_some_and(|d| *d >= 10.0))
                        .then(|| (spell, ap, (p[1] + p[2]) / 2.0 / ap as f64))
                })
                .max_by(|a, b| a.2.total_cmp(&b.2))
                .map(|b| (b.0, b.1)),
        );
        BUFF_SPELL.set(self.buff.and_then(|spell| {
            let grade = *self.grades[member].get(&spell)?;
            let text = self.all_spells.lines().find(|l| l.starts_with(&format!("{spell}:{grade}:")))?;
            let ap = text.split(':').nth(2)?.parse().ok()?;
            let turns = text.splitn(7, ':').nth(6)?.split('|').next()?.split(',').nth(3)?.parse().ok()?;
            let wait = self.table.level(spell, grade).map_or(0, |l| l.cooldown);
            Some((spell, ap, turns, wait))
        }));
        sheet
    }

    /// The damage the foes of a group deal in a round while all of them stand: each monster casts its spells for its AP
    /// (the damage effects 91 to 100 by the average of their dice; a summon adds a fifth), the characteristic of the sheet
    /// raises it.
    fn foe_round(&self, key: &(u32, u8)) -> f64 {
        let Some(sheet) = self.monster_sheet.get(key) else { return f64::MAX };
        let mut list = Vec::new();
        let mut summons = 0.0;
        for &(spell, grade) in &sheet.spells {
            let Some(line) = self.all_spells.lines().find(|l| l.starts_with(&format!("{spell}:{grade}:"))) else {
                continue;
            };
            let f: Vec<&str> = line.splitn(7, ':').collect();
            let mut average = 0.0;
            for e in f[6].split('|') {
                let p: Vec<i64> = e.split(',').filter_map(|x| x.parse().ok()).collect();
                match p.first() {
                    Some(91..=100) if p.len() >= 3 => average += (p[1] + p[2]) as f64 / 2.0,
                    // a loss of AP (101) takes the damage the party would have dealt with them: each point worth `AP_WORTH` for
                    // the turns it lasts (at most four), so the drainers die first (spec 50, T248)
                    Some(101) if p.len() >= 4 => {
                        average += (p[1] + p[2].max(p[1])) as f64 / 2.0 * AP_WORTH * p[3].clamp(1, 4) as f64
                    }
                    Some(180 | 181) => summons += 0.2,
                    _ => {}
                }
            }
            list.push((f[2].parse().unwrap_or(99.0), average, 0, 0));
        }
        burst(&list, sheet.ap) * (100.0 + sheet.stat) / 100.0 * (1.0 + summons)
    }

    /// The risk of a fight against `members` for the party it holds now: the rounds the party needs to take all the life of
    /// the group, the damage the group deals in them and the life of the party. None when the party is not built yet.
    fn risk(&self, members: &[(u32, u8)]) -> Option<(f64, f64, f64)> {
        let powers: Vec<MemberPower> = self.power.iter().flatten().copied().collect();
        if powers.is_empty() || members.is_empty() {
            return None;
        }
        // the party is built alike: the members not read yet count as the mean of the others
        let count = self.power.len() as f64;
        let mean = |f: fn(&MemberPower) -> f64| powers.iter().map(f).sum::<f64>() / powers.len() as f64;
        let (life, damage) = (mean(|p| p.life) * count, mean(|p| p.damage) * count);
        let foe_life: f64 = members.iter().map(|k| self.monster_sheet.get(k).map_or(1e9, |s| s.life)).sum();
        let foe_round: f64 = members.iter().map(|k| self.foe_round(k)).sum();
        let rounds = foe_life / damage.max(1.0);
        Some((rounds, foe_round * rounds * FOE_UPTIME, life))
    }

    /// The maps within `hops` exits of `from`, with their distance.
    fn within(&self, from: u32, hops: u32) -> BTreeMap<u32, u32> {
        let mut seen = BTreeMap::from([(from, 0)]);
        let mut queue = std::collections::VecDeque::from([from]);
        while let Some(map) = queue.pop_front() {
            let d = seen[&map];
            if d == hops {
                continue;
            }
            for &next in self.neighbours.get(&map).into_iter().flatten() {
                if let std::collections::btree_map::Entry::Vacant(e) = seen.entry(next) {
                    e.insert(d + 1);
                    queue.push_back(next);
                }
            }
        }
        seen
    }

    /// The most the levels of the monsters of a group of `monsters` may add up to for a party of four of `level` to beat it.
    fn cap_sum(level: u32, monsters: usize) -> f64 {
        // from level 15 a group of three hits three times a turn and the sums at the old margin lost a fight (T211): tighter
        if level >= 15 && monsters >= 3 {
            f64::from(level) + 3.0
        // from level 12 the damage of a big group varies enough to kill a member of the party: a smaller margin
        } else if level >= 12 {
            f64::from(level) + 5.0
        } else {
            // one point under the old margin (T219): a full run lost one random fight at these levels
            f64::from(level) * 1.25 + 2.0
        }
    }

    /// The experience each member of a party of four of `level` gets from a won fight against monsters whose levels add up
    /// to `losers` and whose experience adds up to `group_xp` (spec 42: wisdom is half the level, the bonus of four
    /// characters is 4.3, the rapport is the ratio of the sums of levels, the gap factor is 1 under a ratio of 3).
    fn share(group_xp: f64, losers: f64, level: u32) -> f64 {
        let winners = f64::from(level) * 4.0;
        let ratio = losers / winners;
        let rapport = if (0.9..=1.1).contains(&ratio) {
            1.0
        } else if ratio > 1.0 {
            1.0 / ratio
        } else {
            ratio.max(0.01)
        };
        let gap = if ratio >= 1.0 { ratio } else { 1.0 / ratio };
        let factor = if gap < 3.0 { 1.0 } else { 1.0 / gap };
        (1.0 + f64::from(level) * 0.5 / 100.0) * (4.3 + rapport) * factor * group_xp / 4.0
    }

    /// Notes what a stay on `map` paid: the experience of one member and the seconds since the last note (the fights, the
    /// rests and the waits for new groups), kept as a decaying sum so a map that runs dry shows it soon.
    fn record(&mut self, map: u32, level: u32, gain: u64, secs: f64) {
        let r = self.rates.entry(map).or_insert(MapRate { level, xp: 0.0, secs: 0.0, weight: 0.0, fights: 0 });
        r.level = level;
        r.xp = r.xp * RATE_DECAY + gain as f64;
        r.secs = r.secs * RATE_DECAY + secs;
        r.weight = r.weight * RATE_DECAY + 1.0;
        r.fights += 1;
    }

    /// What a visit to the map is worth a party of `level`: the experience of the groups it holds that the party beats
    /// (each member's share) and how many fights that is. For the groups of k monsters (up to three) of the candidates the
    /// party can take, the chance that a drawn group is all of them times the groups the map holds; the k that pays most
    /// per second counts. None when no group of the map fits the level.
    fn visit(&self, map: u32, level: u32) -> Option<(f64, f64)> {
        let (candidates, n, (smallest, size)) = self.maps.get(&map)?;
        // the highest level `beatable` lets a group hold
        let top = if level >= 12 { level } else { level + 2 };
        let fit: Vec<&(f64, f64)> = candidates.iter().filter(|c| c.0 <= f64::from(top)).collect();
        if fit.is_empty() {
            return None;
        }
        let p = fit.len() as f64 / candidates.len() as f64;
        let mean = fit.iter().map(|c| c.0).sum::<f64>() / fit.len() as f64;
        let xp = fit.iter().map(|c| c.1).sum::<f64>() / fit.len() as f64;
        // the size of each group is drawn from the smallest to the largest (spec 46 §6.20): a size is one draw in that many
        let sizes = f64::from((*size).max(*smallest) - *smallest + 1);
        (1..=(*size).min(3))
            .filter(|k| k >= smallest)
            .map(f64::from)
            .filter(|k| k * mean <= Self::cap_sum(level, *k as usize))
            .map(|k| {
                let fights = f64::from(*n) / sizes * p.powf(k);
                (Self::share(k * xp, k * mean, level) * fights, fights)
            })
            .max_by(|a, b| (a.0 / (a.1 * FIGHT_SECS + VISIT_SECS)).total_cmp(&(b.0 / (b.1 * FIGHT_SECS + VISIT_SECS))))
    }

    /// What the map pays a party of `level` that is `d` exits from it, in experience per second: the rate measured on it
    /// in this very run (scaled from the level it was measured at by what a visit then and now is worth), or, where the
    /// party has not stayed yet, a visit's experience over its seconds (the fights, the wait for new groups and the walk
    /// to it). None when no group of the map fits the level.
    fn rate(&self, map: u32, level: u32, d: u32) -> Option<f64> {
        let (xp, fights) = self.visit(map, level)?;
        let walk = f64::from(d) * self.hop_secs();
        match self.rates.get(&map) {
            Some(r) if r.fights >= MEASURED_FIGHTS && r.secs > 0.0 => {
                let then = self.visit(map, r.level).map_or(xp, |v| v.0);
                Some(r.xp / r.secs * xp / then.max(1e-9) * VISIT_SECS / (VISIT_SECS + walk))
            }
            _ => Some(self.optimism() * xp / (fights * FIGHT_SECS + VISIT_SECS + walk)),
        }
    }

    /// How much of its rate a map the party has not stayed on is credited with: what the maps it has stayed on paid, over
    /// what the same estimate said of them (the estimate counts no groups that are too strong, no walk between groups).
    fn optimism(&self) -> f64 {
        let (paid, said) = self.rates.iter().filter(|(_, r)| r.fights >= MEASURED_FIGHTS && r.secs > 0.0).fold(
            (0.0, 0.0),
            |(paid, said), (map, r)| match self.visit(*map, r.level) {
                Some((xp, fights)) => (paid + r.xp / r.secs, said + xp / (fights * FIGHT_SECS + VISIT_SECS)),
                None => (paid, said),
            },
        );
        if said > 0.0 {
            (paid / said).clamp(0.02, 1.0)
        } else {
            0.3
        }
    }

    /// The seconds the party takes to cross one map (half a second before it has data).
    fn hop_secs(&self) -> f64 {
        if self.hops.1 > 0 {
            self.hops.0 / f64::from(self.hops.1)
        } else {
            0.5
        }
    }

    /// The map a party of `level` goes to: it stays while its map pays at least 1 / `STAY_FACTOR` of the best one within a
    /// short walk (six exits); the best one is the map that pays the most in experience per second, the walk included.
    /// Leaves out `skip`; with no map in the band, the nearest one below it.
    fn pick_map(&self, at: u32, level: u32, skip: &std::collections::BTreeSet<u32>) -> Option<u32> {
        // from level 4 on the Astrub zaap map and its surroundings count as near: the Incarnam monsters pay too little
        let astrub = self.within(7411, 6);
        let far = self.within(at, 40);
        let reach: BTreeMap<u32, u32> = far
            .into_iter()
            .filter(|(m, d)| *d <= 6 || (level >= 4 && astrub.contains_key(m)))
            // the one long walk to Astrub is paid once: its maps count by their distance from the zaap
            .map(|(m, d)| (m, if level >= 4 { astrub.get(&m).copied().unwrap_or(d) } else { d }))
            .collect();
        let best = reach
            .iter()
            .filter(|(m, _)| !skip.contains(m))
            .filter_map(|(m, d)| self.rate(*m, level, *d).map(|v| (*m, v)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let here = self.rate(at, level, 0).filter(|_| !skip.contains(&at));
        if std::env::var_os("GRIND_RANK").is_some() {
            let mut top: Vec<(u32, f64)> = reach
                .iter()
                .filter(|(m, _)| !skip.contains(m))
                .filter_map(|(m, d)| self.rate(*m, level, *d).map(|v| (*m, v)))
                .collect();
            top.sort_by(|a, b| b.1.total_cmp(&a.1));
            top.truncate(4);
            eprintln!("rank at {at} (level {level}): here {here:?}, best {top:?}, secs/hop {:.1}", self.hop_secs());
        }
        match (best, here) {
            (Some((_, b)), Some(h)) if h * stay_factor() >= b => Some(at),
            (Some((m, _)), _) => Some(m),
            (None, Some(_)) => Some(at),
            (None, None) => reach
                .iter()
                .filter(|(m, _)| !skip.contains(m) && self.maps.contains_key(m))
                .min_by_key(|(_, d)| **d)
                .map(|(m, _)| *m),
        }
    }

    /// The sum of the levels of the members of a group, and the highest.
    fn threat(&self, members: &[(u32, u8)]) -> (u32, u32) {
        let levels: Vec<u32> = members.iter().map(|k| self.monster_level.get(k).copied().unwrap_or(99)).collect();
        (levels.iter().sum(), levels.iter().copied().max().unwrap_or(0))
    }

    /// The experience a member of a party of four of `level` gets from the group.
    fn estimate(&self, members: &[(u32, u8)], level: u32) -> f64 {
        let xp: f64 = members.iter().map(|k| self.reward.get(k).copied().unwrap_or(0.0)).sum();
        Self::share(xp, f64::from(self.threat(members).0), level)
    }

    /// Whether a party of four of `level` beats the group: by the risk estimate of the monster sheets against what the
    /// members hold (`risk`) once the party is built; before that, no member far above the level and the sum of the levels
    /// within what four characters of the level carry.
    fn beatable(&self, members: &[(u32, u8)], level: u32) -> bool {
        // the party is built: the sheets of the monsters against the sheets of the members decide (T227)
        if let Some((_, taken, life)) = self.risk(members) {
            return taken * RISK_MARGIN <= life;
        }
        let (sum, highest) = self.threat(members);
        highest <= if level >= 12 { level } else { level + 2 }
            && members.len() <= 3
            && f64::from(sum) <= Self::cap_sum(level, members.len())
    }

    /// Grows the party (one connection per character, all on `map` at `cells`) by real fights until every character has the
    /// level `target`, never writing a level, a point or a life. Returns the map the party stands on.
    #[allow(clippy::too_many_arguments)]
    fn grow(
        &mut self,
        party: &mut [(Connection, CharacterId)],
        pack: &Path,
        clock: &game_server::Clock,
        mut map: u32,
        cells: &mut [i32],
        xp: &mut [u64],
        target: u32,
    ) -> u32 {
        let log = std::env::var_os("GRIND_LOG").is_some();
        let started = std::time::Instant::now();
        let mut skip = std::collections::BTreeSet::new();
        // the maps whose exit never opened and the exits themselves: the party never goes back to them
        let mut closed = std::collections::BTreeSet::new();
        let mut shut_exits = std::collections::BTreeSet::new();
        let mut built = vec![1u32; party.len()];
        let mut waits = 0;
        // when the party last started a fight, left a map or arrived on one: what a map pays is measured from there
        let mut mark = std::time::Instant::now();
        let mut reached = 1;
        loop {
            let level = xp.iter().map(|x| self.levels.level_for(*x)).min().unwrap();
            if level > reached {
                reached = level;
                eprintln!("[{:?}] level {level} reached after {} fights, on map {map}", started.elapsed(), self.fights);
            }
            if level >= target {
                return map;
            }
            assert!(
                self.born.elapsed() < climb_limit(),
                "the climb passed {:?} at level {level} on map {map} after {} fights: xp {xp:?}",
                climb_limit(),
                self.fights
            );
            // when every map near was given up, the party forgets the list and tries them again (the groups moved)
            let avoid = |skip: &std::collections::BTreeSet<u32>| skip.union(&closed).copied().collect();
            let goal = match self.pick_map(map, level, &avoid(&skip)) {
                Some(goal) => goal,
                None => {
                    skip.clear();
                    self.pick_map(map, level, &avoid(&skip)).expect("a map with groups near")
                }
            };
            if goal != map {
                if log {
                    eprintln!("level {level}: from map {map} to map {goal}");
                }
                let hops = self.within(map, 40).get(&goal).copied().unwrap_or(1).max(1);
                let walked = std::time::Instant::now();
                let stopped = travel_gated(party, pack, map, cells, goal, Some(clock), &mut shut_exits, &|m| {
                    self.beatable(m, level)
                });
                self.hops.0 += if self.modeled { f64::from(hops) * VISIT_SECS } else { walked.elapsed().as_secs_f64() };
                self.hops.1 += hops;
                mark = std::time::Instant::now();
                if let Some(stopped) = stopped {
                    skip.insert(goal);
                    // the map whose exit stayed shut is left for good, the one the party stopped on included
                    closed.insert(stopped);
                    eprintln!("map {stopped} is closed: an exit of it does not open (level {level}, goal {goal})");
                    map = stopped;
                    continue;
                }
                map = goal;
                waits = 0;
            }
            let groups: Vec<_> = group_members(&party[0].0.seen)
                .into_iter()
                .filter(|(_, at, m)| *at != cells[0] && self.beatable(m, level))
                .collect();
            let grid = real_grid(pack, map);
            let reachable = |at: i32, all: &[GroupOnMap]| {
                let others = all.iter().map(|g| g.1).filter(|c| *c != at).collect();
                find_path(&grid, cells[0], at, &PathOptions { occupied: others, ..PathOptions::default() }).is_some()
            };
            let all = group_members(&party[0].0.seen);
            let best_of = |found: Vec<GroupOnMap>| {
                found.into_iter().max_by(|a, b| self.estimate(&a.2, level).total_cmp(&self.estimate(&b.2, level)))
            };
            let mut pick = best_of(groups.iter().filter(|(_, at, _)| reachable(*at, &all)).cloned().collect());
            if pick.is_none() {
                // a crowded map: groups shut the way to every wanted group, so the party fights the group nearest to
                // it that it beats, as a player does
                let in_way = groups
                    .iter()
                    .filter_map(|(_, at, _)| group_in_way(&grid, cells[0], *at, &all))
                    .filter(|(_, at, m)| *at != cells[0] && self.beatable(m, level))
                    .collect();
                pick = best_of(in_way);
            }
            let Some((_, group_cell, members)) = pick else {
                waits += 1;
                if waits > 3 {
                    let secs = if self.modeled { VISIT_SECS } else { mark.elapsed().as_secs_f64() };
                    self.record(map, level, 0, secs);
                    mark = std::time::Instant::now();
                    skip.insert(map);
                    waits = 0;
                    continue;
                }
                // the groups come back in a new composition after their wait
                clock.advance(300_000);
                std::thread::sleep(Duration::from_millis(1100));
                for (i, (game, id)) in party.iter_mut().enumerate() {
                    cells[i] = read_content(game, *id).unwrap_or(cells[i]);
                }
                continue;
            };
            waits = 0;
            let xp_before = xp[0];
            let results = fight_group_together(party, &grid, cells[0], group_cell, map, Duration::from_secs(120));
            self.fights += 1;
            let summary: Vec<(bool, bool, bool)> =
                results.iter().map(|r| (r.outcome.ended, r.outcome.alive, r.outcome.foes_down)).collect();
            assert!(
                results.iter().all(|r| r.outcome.ended && r.outcome.foes_down)
                    && results.iter().any(|r| r.outcome.alive),
                "fight {} on map {map} lost at level {level}: {members:?}; (ended, alive, down): {summary:?}",
                self.fights
            );
            for (i, r) in results.into_iter().enumerate() {
                cells[i] = r.cell.expect("my cell");
                xp[i] = r.xp.expect("the experience in the fight end");
                let now = self.levels.level_for(xp[i]);
                if now > built[i] {
                    let sheet = r.sheet.unwrap_or_else(|| last_sheet(&party[i].0.seen));
                    self.spend(i, &mut party[i].0, sheet, now);
                    built[i] = now;
                }
            }
            eprintln!(
                "[{:?}] fight {} on map {map}: {members:?} -> level {:?}, xp {xp:?}",
                started.elapsed(),
                self.fights,
                xp.iter().map(|x| self.levels.level_for(*x)).collect::<Vec<_>>()
            );
            clock.advance(1_800_000);
            for (game, _) in party.iter_mut() {
                for _ in 0..2 {
                    game.send(&[C::UseEmote(1)]).unwrap();
                    game.wait_for("eUK", TIMEOUT, |m| matches!(m, S::EmoteUsed { .. })).unwrap();
                }
            }
            let secs = if self.modeled { FIGHT_SECS } else { mark.elapsed().as_secs_f64() };
            self.record(map, level, xp[0] - xp_before, secs);
            mark = std::time::Instant::now();
        }
    }
}

/// Walks the whole party over the real exits from `from` to the map `to`, each character over its own cells and around the
/// groups its map shows (stepping on one starts its fight). The map content of the last map is read.
fn travel(party: &mut [(Connection, CharacterId)], pack: &Path, from: u32, cells: &mut [i32], to: u32) {
    let mut shut = std::collections::BTreeSet::new();
    assert_eq!(travel_gated(party, pack, from, cells, to, None, &mut shut, &|_| true), None, "the way is open");
}

/// A monster of a group: its model and its grade.
type GroupMember = (u32, u8);

/// `travel` that fights a group in the way only if `may_fight` accepts it; otherwise it waits for the group to move.
/// Returns the map where the party stopped when a group that never moves shuts the way (its exit is then added to `shut`,
/// which the next route leaves out), `None` on arrival. When every route is shut it returns `from`.
#[allow(clippy::too_many_arguments)]
fn travel_gated(
    party: &mut [(Connection, CharacterId)],
    pack: &Path,
    from: u32,
    cells: &mut [i32],
    to: u32,
    clock: Option<&game_server::Clock>,
    shut_exits: &mut std::collections::BTreeSet<(u32, i32)>,
    may_fight: &dyn Fn(&[GroupMember]) -> bool,
) -> Option<u32> {
    let Some(route) = real_route_avoiding(pack, from, cells[0], to, shut_exits) else { return Some(from) };
    for &(map, exit, dest, arrival) in &route {
        let grid = real_grid(pack, map);
        // a group that stands in a corridor of the map is fought by the party (the way is shut around it); each member is
        // judged by the groups its own map content shows, as the walk below does; a way shut by a group that no plain
        // path crosses (it moved) is retried after a fresh read of the map, a few times
        let mut attempts = 0;
        loop {
            let mut shut = None;
            for (i, (game, _)) in party.iter().enumerate() {
                let all = group_members(&game.seen);
                let around = PathOptions { occupied: all.iter().map(|g| g.1).collect(), ..PathOptions::default() };
                if find_path(&grid, cells[i], exit, &around).is_none() {
                    shut = Some((i, all));
                    break;
                }
            }
            let Some((stuck, all)) = shut else { break };
            attempts += 1;
            if attempts > 12 {
                // a group that does not move shuts the way: the party stays on this map
                let groups: Vec<_> = all.iter().map(|g| (g.1, g.2.clone())).collect();
                eprintln!(
                    "the way from cell {} to the exit {exit} of map {map} stays shut (groups {groups:?})",
                    cells[stuck]
                );
                shut_exits.insert((map, exit));
                return Some(map);
            }
            let plain = find_path(&grid, cells[stuck], exit, &PathOptions::default()).expect("a path to the exit");
            // the leader walks onto it: if other groups shut the leader's way, the one it meets first is fought
            let leaders = group_members(&party[0].0.seen);
            let in_way = all
                .iter()
                .find(|g| plain.contains(&g.1))
                .and_then(|g| group_in_way(&grid, cells[0], g.1, &leaders))
                .filter(|g| g.1 != cells[0] && may_fight(&g.2));
            let Some((_, group_cell, members)) = in_way else {
                // the groups come back in a new composition after their wait
                if let Some(clock) = clock {
                    clock.advance(300_000);
                }
                std::thread::sleep(Duration::from_millis(1000));
                let (game, id) = &mut party[stuck];
                cells[stuck] = read_content(game, *id).unwrap_or(cells[stuck]);
                continue;
            };
            let results = fight_group_together(party, &grid, cells[0], group_cell, map, Duration::from_secs(120));
            assert!(
                results.iter().all(|r| r.outcome.ended && r.outcome.alive && r.outcome.foes_down),
                "the group {members:?} in the way on map {map} is beaten"
            );
            for (i, r) in results.into_iter().enumerate() {
                cells[i] = r.cell.expect("my cell");
            }
        }
        for (i, (game, id)) in party.iter_mut().enumerate() {
            let avoid = group_members(&game.seen).into_iter().map(|g| g.1).collect();
            walk_around(game, &grid, *id, cells[i], exit, avoid);
        }
        for (i, (game, id)) in party.iter_mut().enumerate() {
            cells[i] = arrive(game, *id, dest).expect("my cell");
            assert_eq!(cells[i], arrival, "the arrival cell of the real exit {map}:{exit} -> {dest}");
        }
    }
    None
}

/// The kamas each member of `party` holds in `rows`, in the order of the party (its members are the characters of the state by
/// number, the names tell which row is whose).
fn kamas_of_members(party: &Party, rows: &[store::CharacterRow]) -> Vec<i64> {
    party
        .names
        .iter()
        .map(|name| i64::try_from(rows.iter().find(|r| &r.name == name).map_or(0, |r| r.kamas)).unwrap())
        .collect()
}

/// The party of the grown-by-play tests: four breed 8 characters born at level 1 in Incarnam on the real server state.
struct Party {
    members: Vec<(Connection, CharacterId)>,
    names: Vec<String>,
    clock: game_server::Clock,
    dir: std::path::PathBuf,
    _store: Arc<Store>,
    grind: PartyGrind,
    /// Map and cells of the members, and their experience as the last fight end gave it.
    map: u32,
    cells: Vec<i32>,
    xp: Vec<u64>,
    /// The prefix of the checkpoint files this party writes (`checkpoint-<tag>L<level>.redb`); empty for a party that
    /// owns its whole store, a group name when two groups of one store climb one after the other (spec 50, T239).
    tag: String,
}

/// Four level 1 characters born in Incarnam on the real server state (no console: the accounts are players), which the
/// `PartyGrind` grows by real fights alone to level `target`. The monsters of every map and the fixed groups of the dungeons are the pack's.
fn party_grown_by_fights(name: &str, target: u32) -> Option<Party> {
    let pack = real_pack()?;
    // `PARTY_RESUME` names a checkpoint of an earlier stretch (see `save_checkpoint`): the climb goes on from it, with the
    // same real fights only, and the party is saved again every five levels (`PARTY_CHECKPOINT_DIR`)
    if let Some(saved) = std::env::var_os("PARTY_RESUME").map(std::path::PathBuf::from) {
        let mut party = party_from_state_file(name, target, &saved)?;
        grow_in_stretches(&mut party, &pack, target);
        return Some(party);
    }
    let first = party_first();
    let players = store::Players {
        characters: (first..first + 4)
            .map(|i| real_character(i, &format!("acct{i}"), &format!("Grupo{i}"), 1, BIRTH, 0))
            .collect(),
        ..store::Players::default()
    };
    let (login_address, game_port, store, dir) =
        real_server_from(&format!("party-{name}"), Some(players), None, &party_accounts(), party_server_state)?;
    let clock = SESSION_CLOCK.with(|c| c.borrow().clone()).expect("the clock");
    let mut grind = PartyGrind::new(target, 4);
    let mut members = Vec::new();
    for (k, n) in (first..first + 4).enumerate() {
        let (mut game, list) = open_game_as(&login_address, game_port, &format!("acct{n}"), &format!("pass{n}"));
        let id = list[0].id;
        select(&mut game, id);
        assert_eq!(enter_map(&mut game, id), (BIRTH.0, Some(BIRTH.1)));
        let sheet = last_sheet(&game.seen);
        grind.spend(k, &mut game, sheet, 1);
        members.push((game, id));
    }
    let started = std::time::Instant::now();
    let (mut cells, xp) = (vec![BIRTH.1; 4], vec![0u64; 4]);
    for (game, id) in members.iter_mut() {
        cells[0] = read_content(game, *id).expect("my cell");
    }
    let cell = cells[0];
    cells.iter_mut().for_each(|c| *c = cell);
    let names = (first..first + 4).map(|i| format!("Grupo{i}")).collect();
    let mut party =
        Party { members, names, clock, dir, _store: store, grind, map: BIRTH.0, cells, xp, tag: String::new() };
    grow_in_stretches(&mut party, &pack, target);
    eprintln!(
        "party of four grown to level {target} by {} real fights in {:?}: xp {:?}",
        party.grind.fights,
        started.elapsed(),
        party.xp
    );
    Some(party)
}

/// Levels between two checkpoints of the climb (also the size of a climb that is modeled, not timed).
const CHECKPOINT_EVERY: u32 = 5;

/// The levels between two checkpoints: `PARTY_CHECKPOINT_EVERY` from the environment (1 saves at every level, spec 50,
/// T232), `CHECKPOINT_EVERY` by default.
fn checkpoint_every() -> u32 {
    std::env::var("PARTY_CHECKPOINT_EVERY")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|n| *n > 0)
        .unwrap_or(CHECKPOINT_EVERY)
}

/// Grows `party` to `target` by real fights, `checkpoint_every` levels at a time (five by default). With `PARTY_CHECKPOINT_DIR` set, the state is copied to
/// `checkpoint-L<level>.redb` there after each step, and a later stretch of the test resumes from one (`PARTY_RESUME`).
fn grow_in_stretches(party: &mut Party, pack: &Path, target: u32) {
    let checkpoints = std::env::var_os("PARTY_CHECKPOINT_DIR").map(std::path::PathBuf::from);
    let every = checkpoint_every();
    loop {
        let level = party.xp.iter().map(|x| party.grind.levels.level_for(*x)).min().unwrap_or(1);
        if level >= target {
            return;
        }
        let step = (level / every + 1) * every;
        let step = step.min(target);
        party.map =
            party.grind.grow(&mut party.members, pack, &party.clock, party.map, &mut party.cells, &mut party.xp, step);
        if let (Some(dir), true) = (&checkpoints, step < target) {
            save_checkpoint(party, step, dir);
        }
    }
}

/// Copies the store file of the server of `party` to `dir/checkpoint-L<level>.redb`, and checks the copy by loading it.
fn save_checkpoint(party: &Party, level: u32, dir: &Path) {
    std::fs::create_dir_all(dir).expect("the checkpoint folder");
    let path = dir.join(format!("checkpoint-{}L{level}.redb", party.tag));
    let _ = std::fs::remove_file(&path);
    std::fs::copy(party.dir.join("estado.redb"), &path).expect("the checkpoint is copied");
    let state = Store::open(&path).unwrap().load().unwrap();
    // the rows of this party only: a store may hold other groups, at other levels
    let rows: Vec<_> = state.players.characters.iter().filter(|r| party.names.contains(&r.name)).collect();
    assert_eq!(rows.len(), party.members.len(), "every member is checkpointed");
    for row in rows {
        let at = party.grind.levels.level_for(row.xp.unwrap_or(0));
        assert!(at >= level, "{} is checkpointed at level {at}: {row:?}", row.name);
    }
    eprintln!("checkpoint of level {level} saved to {} ({} fights)", path.display(), party.grind.fights);
}

/// The accounts of the party tests: eight (the most a party holds, spec 50, T236); a party of four logs in with its own.
fn party_accounts() -> String {
    (1..=8).map(|i| format!("acct{i}:pass{i}:Tester\n")).collect()
}

/// The number of the first character of a party grown by fights: `PARTY_FIRST` from the environment (5 grows the four
/// characters that join the first four in a party of eight, T236), 1 by default. The characters of one party are numbered
/// from it, and so are their accounts and names.
fn party_first() -> u64 {
    std::env::var("PARTY_FIRST").ok().and_then(|v| v.parse().ok()).filter(|n| (1..=5).contains(n)).unwrap_or(1)
}

/// The server state of the party tests: the pack's groups on every map, as it ships (no stand-in draw).
fn party_server_state(game: &mut GameShared) {
    SESSION_CLOCK.with(|c| *c.borrow_mut() = Some(game.clock.clone()));
    monsters_with_groups(game, &pack_file("grupos-mapas.txt"), &pack_file("grupos-fixos.txt"), &[]);
}

/// Where the party grown by fights is kept: the file the environment variable `PARTY_STATE` names, or `party-level30.redb`
/// in the temporary folder. It is the store file of the server itself (its own save after each fight and each exit), so
/// it holds only what the climb wrote.
fn party_state_path() -> std::path::PathBuf {
    std::env::var_os("PARTY_STATE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("party-level30.redb"))
}

/// Copies the store file of the server of `party` to `party_state_path()` once the climb is over, and checks the copy by
/// loading it: four characters, every one at `target` by its experience.
fn save_party_state(party: &Party, target: u32) {
    let path = party_state_path();
    let _ = std::fs::remove_file(&path);
    std::fs::copy(party.dir.join("estado.redb"), &path).expect("the party state is copied");
    let state = Store::open(&path).unwrap().load().unwrap();
    assert_eq!(state.players.characters.len(), party.members.len(), "every member is saved");
    for row in &state.players.characters {
        let level = party.grind.levels.level_for(row.xp.unwrap_or(0));
        assert!(level >= target, "{} is saved at level {level}: {row:?}", row.name);
    }
    eprintln!("party state saved to {}", path.display());
}

/// Two saved parties in one store (spec 50, T236): every character of `second` (its rows, bags, pets, zaaps, jobs, mounts)
/// is added to a copy of `first`, written to `out`. The two parties never shared a store, so the characters are numbered
/// apart (`PARTY_FIRST`) and the objects of the second one are renumbered above the first one's (an object number is the
/// key of its pet row, and a store holds one object under one number); nothing of any character is changed.
fn merge_saved_parties(first: &Path, second: &Path, out: &Path) {
    let _ = std::fs::remove_file(out);
    std::fs::copy(first, out).expect("the first state is copied");
    let target = Store::open(out).unwrap();
    let mut players = target.load().unwrap().players;
    let other = Store::open(second).unwrap().load().unwrap();
    let numbers: Vec<u64> = players.characters.iter().map(|r| r.number).collect();
    assert!(
        other.players.characters.iter().all(|r| !numbers.contains(&r.number)),
        "the two parties are numbered apart: {numbers:?}"
    );
    let names: Vec<&String> = players.characters.iter().map(|r| &r.name).collect();
    assert!(other.players.characters.iter().all(|r| !names.contains(&&r.name)), "the two parties are named apart");
    let lift = players
        .items
        .iter()
        .map(|i| i.id)
        .max()
        .unwrap_or(0)
        .max(players.pets.iter().map(|p| p.item).max().unwrap_or(0));
    let mount_lift = players.mounts.iter().map(|m| m.id).max().unwrap_or(0);
    players.characters.extend(other.players.characters);
    players.jobs.extend(other.players.jobs);
    players.items.extend(other.players.items.into_iter().map(|mut i| {
        i.id += lift;
        i
    }));
    players.banks.extend(other.players.banks);
    players.zaaps.extend(other.players.zaaps);
    players.pets.extend(other.players.pets.into_iter().map(|mut p| {
        p.item += lift;
        p
    }));
    players.mounts.extend(other.players.mounts.into_iter().map(|mut m| {
        m.id += mount_lift;
        m
    }));
    let ids: std::collections::BTreeSet<u32> = players.items.iter().map(|i| i.id).collect();
    assert_eq!(ids.len(), players.items.len(), "every object keeps its own number");
    target.save_players(&players).expect("the merged party is written");
    let back = Store::open(out).unwrap().load().unwrap();
    assert_eq!(back.players.characters.len(), players.characters.len());
    eprintln!(
        "merged: {} characters, {} objects, {} pets (the second party's objects lifted by {lift})",
        back.players.characters.len(),
        back.players.items.len(),
        back.players.pets.len()
    );
}

/// The two saved parties of `PARTY_MERGE_A` and `PARTY_MERGE_B` (copies) in one store, written to `PARTY_MERGE_OUT` (T236).
#[test]
#[ignore = "merges two saved parties into one store of eight (spec 50, T236)"]
fn two_saved_parties_are_merged_into_one_store() {
    let get = |k: &str| std::env::var_os(k).map(std::path::PathBuf::from);
    let (Some(a), Some(b), Some(out)) = (get("PARTY_MERGE_A"), get("PARTY_MERGE_B"), get("PARTY_MERGE_OUT")) else {
        return;
    };
    merge_saved_parties(&a, &b, &out);
}

/// Eight characters form one party over sockets (spec 50, T236): the first invites the other seven by name, each accepts, the
/// panel of every member lists the eight, the leader stays the first, and a ninth invitation is refused for a full group.
#[test]
fn eight_characters_form_one_party_over_sockets() {
    let players = store::Players {
        characters: (1..=9)
            .map(|i| real_character(i, &format!("acct{i}"), &format!("Grupo{i}"), 1, BIRTH, 0))
            .collect(),
        ..store::Players::default()
    };
    let accounts: String = (1..=9).map(|i| format!("acct{0}:pass{0}:Tester\n", i)).collect();
    let Some((login_address, game_port, _store, dir)) = real_server("party-of-eight", players, &accounts, |_| {})
    else {
        return;
    };
    let mut members = Vec::new();
    for n in 1..=9usize {
        let (mut game, list) = open_game_as(&login_address, game_port, &format!("acct{n}"), &format!("pass{n}"));
        let id = list[0].id;
        select(&mut game, id);
        enter_map(&mut game, id);
        members.push((game, id));
    }
    for n in 1..8usize {
        members[0].0.send(&[C::PartyInvite(format!("Grupo{}", n + 1))]).unwrap();
        members[0].0.wait_for("PIK", TIMEOUT, |m| matches!(m, S::PartyInvited { .. })).unwrap();
        members[n].0.wait_for("PIK", TIMEOUT, |m| matches!(m, S::PartyInvited { .. })).unwrap();
        members[n].0.send(&[C::PartyAccept]).unwrap();
        let S::PartyMembers { members: listed, .. } =
            members[n].0.wait_for("PM+", TIMEOUT, |m| matches!(m, S::PartyMembers { .. })).unwrap()
        else {
            unreachable!()
        };
        // the newcomer is shown the whole party at once: the members so far and itself
        assert_eq!(listed.len(), n + 1, "member {} is shown the party", n + 1);
    }
    members[0].0.seen.clear();
    members[0].0.send(&[C::PartyInvite("Grupo9".into())]).unwrap();
    let refused = members[0].0.wait_for("PIE", TIMEOUT, |m| matches!(m, S::PartyInviteRefused(_))).unwrap();
    assert!(matches!(&refused, S::PartyInviteRefused(code) if code == "f"), "a group of nine is refused: {refused:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The party of the saved state (`save_party_state`) on a fresh server: the members log in where the climb left them.
fn party_from_saved_state(name: &str, target: u32) -> Option<Party> {
    let pick = party_pick();
    party_from_state_subset(name, target, &party_state_path(), pick.as_deref(), "", |_| {})
}

/// The characters of the saved store a test plays, by number: `PARTY_PICK` (a list such as `3,6`), or None for all of them
/// (spec 50, T248).
fn party_pick() -> Option<Vec<u64>> {
    let list = std::env::var("PARTY_PICK").ok()?;
    let numbers: Vec<u64> = list.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    (!numbers.is_empty()).then_some(numbers)
}

/// The party of the store file `saved` on a fresh server (`target` is the level the build is planned for).
fn party_from_state_file(name: &str, target: u32, saved: &Path) -> Option<Party> {
    party_from_state_file_with(name, target, saved, |_| {})
}

/// `party_from_state_file` with `extra` run on the server state after the party's own (rules and bag a test needs).
fn party_from_state_file_with(
    name: &str,
    target: u32,
    saved: &Path,
    extra: impl FnOnce(&mut GameShared),
) -> Option<Party> {
    party_from_state_subset(name, target, saved, None, "", extra)
}

/// `party_from_state_file_with` for the characters of the state whose numbers are in `only` (all of them when None): a store
/// of eight holds two groups of four that climb one after the other (spec 50, T239). `tag` prefixes the checkpoint files.
fn party_from_state_subset(
    name: &str,
    target: u32,
    saved: &Path,
    only: Option<&[u64]>,
    tag: &str,
    extra: impl FnOnce(&mut GameShared),
) -> Option<Party> {
    if !saved.exists() {
        eprintln!("no saved party at {}: run the climb test first", saved.display());
        return None;
    }
    real_pack()?;
    let (login_address, game_port, store, dir) =
        real_server_from(&format!("party-{name}"), None, Some(saved), &party_accounts(), |game| {
            party_server_state(game);
            extra(game);
        })?;
    let clock = SESSION_CLOCK.with(|c| c.borrow().clone()).expect("the clock");
    let state = store.load().unwrap();
    // the party is every character of the state, by number (four, or eight in T236)
    let mut numbers: Vec<u64> = state
        .players
        .characters
        .iter()
        .map(|r| r.number)
        .filter(|n| only.is_none_or(|only| only.contains(n)))
        .collect();
    numbers.sort_unstable();
    // the cheap spells and the weapon of this party only (a thread plays one party after another in a chain)
    PACK_SPELLS.with(|slot| slot.borrow_mut().clear());
    let tag = tag.to_owned();
    let mut grind = PartyGrind::new(target, numbers.len());
    let xp: Vec<u64> = numbers
        .iter()
        .map(|n| state.players.characters.iter().find(|r| r.number == *n).and_then(|r| r.xp).unwrap_or(0))
        .collect();
    let (mut members, mut cells, mut map) = (Vec::new(), Vec::new(), 0);
    for (k, n) in numbers.iter().copied().enumerate() {
        let n = n as usize;
        let (mut game, list) = open_game_as(&login_address, game_port, &format!("acct{n}"), &format!("pass{n}"));
        let id = list[0].id;
        select(&mut game, id);
        // the list of spells comes with the selection, before the map content clears what the connection saw
        game.send(&[C::CreateGame(1)]).unwrap();
        let at = match game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap() {
            S::MapData { map, .. } => map.0,
            other => unreachable!("{other:?}"),
        };
        let held = game.seen.iter().rev().find_map(|m| if let S::Spells(list) = m { Some(list.clone()) } else { None });
        game.seen.clear();
        game.send(&[C::RequestMapContent]).unwrap();
        game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
        let cell = actor_cell(&game.seen, id.0);
        assert!(map == 0 || map == at, "the party stands on one map: {map} and {at}");
        map = at;
        // the fight player casts the spells the saved character holds, at the grades the list shows (the fight build
        // is set as after a level-up; the points left, if any, are spent on the best spells)
        for spell in held.into_iter().flatten() {
            grind.grades[k].insert(spell.id, spell.level);
        }
        let sheet = last_sheet(&game.seen);
        grind.spend(k, &mut game, sheet, grind.levels.level_for(xp[k]));
        cells.push(cell.or_else(|| read_content(&mut game, id)).expect("my cell"));
        members.push((game, id));
    }
    // the characters were saved at the end of a fight: they sit to heal first, as the party does after every fight
    clock.advance(1_800_000);
    for (game, _) in members.iter_mut() {
        for _ in 0..2 {
            game.send(&[C::UseEmote(1)]).unwrap();
            game.wait_for("eUK", TIMEOUT, |m| matches!(m, S::EmoteUsed { .. })).unwrap();
        }
    }
    // the best spells cost 5 and 6 AP and the foes of the first maps take AP away: the fight player keeps the cheaper damage
    // spells the characters hold for the turns with fewer AP, or it stands still next to a foe that kites it
    let last = numbers.len() - 1;
    let cheap: Vec<PackSpell> = grind.grades[last]
        .iter()
        .filter(|(sp, _)| !grind.best.iter().any(|(b, _)| b == *sp))
        .filter_map(|(sp, gr)| {
            let level = grind.table.level(*sp, *gr)?;
            grind.line(*sp, *gr).map(|l| PackSpell { limits: (level.per_turn, level.per_target, level.cooldown), ..l })
        })
        .filter(|l| l.average > 0.0 && l.ap <= 4)
        .collect();
    PACK_SPELLS.with(|slot| slot.borrow_mut().extend(cheap));
    // the weapon the last member wears (the members are alike) joins the spells: the fight player strikes when it is worth more
    if let Some(pack) = real_pack() {
        let last_name = state.players.characters.iter().find(|r| r.number == numbers[last]).map(|r| r.name.clone());
        let weapon = state
            .players
            .items
            .iter()
            .find(|i| Some(&i.owner) == last_name.as_ref() && i.position == Some(1))
            .and_then(|i| {
                let kind = std::fs::read_to_string(pack.join("servidor/itens.txt")).ok()?.lines().find_map(|l| {
                    let f: Vec<&str> = l.split(':').collect();
                    (f.first()? == &i.model.to_string()).then(|| f[1].parse().ok())?
                })?;
                weapon_as_spell(&pack, i.model, kind, &i.effects)
            });
        if let Some(weapon) = weapon.filter(|w| w.average > 0.0) {
            eprintln!(
                "the worn weapon joins the fight spells: {} AP, range {} to {}, average {}",
                weapon.ap, weapon.min, weapon.max, weapon.average
            );
            PACK_SPELLS.with(|slot| slot.borrow_mut().push(weapon));
        }
    }
    let names = numbers
        .iter()
        .map(|n| state.players.characters.iter().find(|r| r.number == *n).map(|r| r.name.clone()).unwrap_or_default())
        .collect();
    Some(Party { members, names, clock, dir, _store: store, grind, map, cells, xp, tag })
}

/// Quest 151 played by the party together (the single character plays it in `play_quest_151`): every member takes it from
/// NPC 810, and the groups are fought by all four, so each member has the objectives marked (the reference credits every
/// winner of a fight against monsters, spec 50 T208). Returns the map and the cells
/// of the last fight. Stand-ins are those of quest 151.
fn play_quest_151_together(party: &mut Party, pack: &Path) -> u32 {
    let (members, cells) = (&mut party.members, &mut party.cells);
    travel(members, pack, party.map, cells, 7366);
    let npc = real_actor(7366, 810);
    for (game, _) in members.iter_mut() {
        game.seen.clear();
        start_by_answers_to(game, npc, &[(3353, 2987)]);
        let text = quest_steps_text(game, 151);
        assert!(text.starts_with("151;0;0|267|566,0;567,0;568,0;569,0|"), "151 starts on step 267: {text}");
        let _ = quest_listen_to(game, npc, 3353);
    }
    let mut at = 7366;
    for (map, monster, count) in QUEST_151_MAPS {
        travel(members, pack, at, cells, map);
        at = map;
        let grid = real_grid(pack, map);
        for attempt in 0..=80 {
            let all = group_members(&members[0].0.seen);
            let reachable: Vec<&GroupOnMap> = all
                .iter()
                .filter(|(_, group_cell, _)| {
                    let others = all.iter().map(|g| g.1).filter(|c| c != group_cell).collect();
                    *group_cell != cells[0]
                        && find_path(
                            &grid,
                            cells[0],
                            *group_cell,
                            &PathOptions { occupied: others, ..PathOptions::default() },
                        )
                        .is_some()
                })
                .collect();
            let wanted = reachable
                .iter()
                .filter(|(_, _, m)| m.iter().filter(|(model, _)| *model == monster).count() >= count)
                // a party picks a group it can take: at most four monsters, until the draws run out
                .filter(|(_, _, m)| m.len() <= 4 || attempt >= 40)
                .min_by_key(|(_, _, m)| m.len());
            // none of the wanted: the smallest group the party can beat, then the groups come back in a new draw
            let pick = wanted.or_else(|| {
                reachable.iter().filter(|(_, _, m)| party.grind.beatable(m, 28)).min_by_key(|(_, _, m)| m.len())
            });
            let Some(&&(_, group_cell, ref group)) = pick else {
                party.clock.advance(300_000);
                std::thread::sleep(Duration::from_millis(1300));
                for (i, (game, id)) in members.iter_mut().enumerate() {
                    cells[i] = read_content(game, *id).expect("my cell");
                }
                continue;
            };
            let found = group.iter().filter(|(model, _)| *model == monster).count() >= count;
            let results = fight_group_together(members, &grid, cells[0], group_cell, map, Duration::from_secs(180));
            assert!(
                results.iter().all(|r| r.outcome.ended && r.outcome.foes_down)
                    && results.iter().any(|r| r.outcome.alive),
                "the group {group:?} on map {map} is beaten by the party: {:?}",
                results.iter().map(|r| (r.outcome.ended, r.outcome.alive, r.outcome.foes_down)).collect::<Vec<_>>()
            );
            for (i, r) in results.into_iter().enumerate() {
                cells[i] = r.cell.expect("my cell");
            }
            party.clock.advance(1_800_000);
            for (game, _) in members.iter_mut() {
                for _ in 0..2 {
                    game.send(&[C::UseEmote(1)]).unwrap();
                    game.wait_for("eUK", TIMEOUT, |m| matches!(m, S::EmoteUsed { .. })).unwrap();
                }
            }
            if found {
                break;
            }
        }
    }
    for (game, _) in members.iter_mut() {
        assert!(text_finished(game, 151), "151 is finished for every member: {}", quest_steps_text(game, 151));
    }
    at
}

/// Where the party looks for the three groups of quest 151 (map, monster, how many in one fight), by the pack's own draw:
/// 174 for the 31, a map made only of the 61 (grade 5; the map 188 gives two of them in a group about once in fifty draws)
/// and a map of the Astrub fields where the 104 is one candidate in four.
const QUEST_151_MAPS: [(u32, u32, usize); 3] = [(174, 31, 1), (7989, 61, 2), (8554, 104, 2)];

/// A fight on a map costs a fraction of a second and a walk to another one tens of seconds (T210: map 7805 paid 500
/// experience per second, the walks 15), so the party stays on its map while it pays at least 1 / this of the best one.
const STAY_FACTOR: f64 = 3.0;

/// `STAY_FACTOR`, or the `STAY_FACTOR` of the environment (a number, for measuring a climb with another one).
fn stay_factor() -> f64 {
    std::env::var("STAY_FACTOR").ok().and_then(|v| v.parse().ok()).unwrap_or(STAY_FACTOR)
}

/// The seconds a fight costs, rest included (map 7805 of the pack: a fight every 0.3 s), and the seconds a visit to a map
/// costs besides its fights (the waits for new groups when the map runs dry, the walk between the groups).
const FIGHT_SECS: f64 = 0.4;
const VISIT_SECS: f64 = 5.0;

/// How much of what a map paid is kept at each new note (the groups of a map run dry or the level outgrows it).
const RATE_DECAY: f64 = 0.8;

/// The notes a map needs before its measured rate replaces the model's.
const MEASURED_FIGHTS: u32 = 3;

/// The longest a climb may take before it fails with a clear message.
/// The base of the element above which the capital goes to vitality, from `PARTY_ELEMENT_CAP`; without it the element gets the
/// capital while one point of it costs as little as one of vitality (spec 50, T229).
fn element_cap() -> Option<u32> {
    std::env::var("PARTY_ELEMENT_CAP").ok().and_then(|v| v.parse().ok())
}

/// The level the character build is planned for (spec 50, T229).
const BUILD_LEVEL: u32 = 40;
const CLIMB_LIMIT: Duration = Duration::from_secs(75 * 60);

/// The time a climb may take: `CLIMB_LIMIT`, or `CLIMB_LIMIT_MIN` minutes from the environment (a long climb with checkpoints).
fn climb_limit() -> Duration {
    std::env::var("CLIMB_LIMIT_MIN")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(|m: u64| Duration::from_secs(m * 60))
        .unwrap_or(CLIMB_LIMIT)
}

/// The level the party of the tests grown by play reaches before the second dungeon.
const PARTY_DUNGEON_LEVEL: u32 = 30;

/// Four newborns of breed 8 grow from level 1 to level 5 by real fights alone, with no console `LEVEL`: the party goes to
/// the real Incarnam map whose groups are about its level, fights the strongest group it beats (all four in the same fight),
/// sits to heal and spends the points of each level on its element and its best spells (`AB`, `SB`). The long version, to
/// the second dungeon, is below.
#[test]
fn four_newborns_grow_to_level_5_by_real_fights_alone_over_sockets() {
    let Some(party) = party_grown_by_fights("quick", 5) else { return };
    assert!(party.xp.iter().all(|x| party.grind.levels.level_for(*x) >= 5), "every member is level 5: {:?}", party.xp);
    let _ = std::fs::remove_dir_all(&party.dir);
}

/// The climb alone to level 15 with the real draw of every map, to time it (the log has the time of each level).
#[test]
#[ignore = "a probe of the climb driver: minutes (spec 50, T211)"]
fn four_newborns_grow_to_level_15_by_real_fights_alone_over_sockets() {
    let Some(party) = party_grown_by_fights("probe", 15) else { return };
    assert!(party.xp.iter().all(|x| party.grind.levels.level_for(*x) >= 15), "level 15: {:?}", party.xp);
    let _ = std::fs::remove_dir_all(&party.dir);
}

/// The second dungeon from level 1 with no console: four newborns grow by real fights alone (Incarnam, then the Astrub
/// maps) to level 30, play quest 151 together for the key 1568, spend it on the guardian 174 and win the ten rooms.
#[test]
#[ignore = "the whole way from level 1 takes minutes (spec 50)"]
fn four_newborns_grown_by_real_fights_play_quest_151_and_win_the_second_dungeon_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some(party) = party_grown_by_fights("long", PARTY_DUNGEON_LEVEL) else { return };
    save_party_state(&party, PARTY_DUNGEON_LEVEL);
    quest_151_and_second_dungeon(party, &pack);
}

/// The whole climb from level 1 to `PARTY_GROW_TO` (40 by default) by real fights alone, with the checkpoints of
/// `PARTY_CHECKPOINT_DIR` every five levels (spec 50, T231); a later round resumes from one with `PARTY_RESUME`.
#[test]
#[ignore = "the climb from level 1 with checkpoints: hours (spec 50, T231)"]
fn four_newborns_climb_with_checkpoints_over_sockets() {
    let target: u32 = std::env::var("PARTY_GROW_TO").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    let Some(party) = party_grown_by_fights("climb1", target) else { return };
    assert!(party.xp.iter().all(|x| party.grind.levels.level_for(*x) >= target), "level {target}: {:?}", party.xp);
    save_party_state(&party, target);
}

/// One stretch of the climb past level 30 (spec 50, T225): the party of the saved state (`PARTY_STATE`, a copy) goes on by
/// real fights alone to the level `PARTY_GROW_TO`, with the checkpoints of `PARTY_CHECKPOINT_DIR` every five levels, and the
/// stronger state is written to `PARTY_GROWN_STATE`. The climb stops by itself after 75 minutes (`CLIMB_LIMIT`).
#[test]
#[ignore = "a stretch of the climb past level 30: up to 75 minutes (spec 50, T225)"]
fn saved_party_climbs_on_past_level_30_by_real_fights_over_sockets() {
    let target: u32 = std::env::var("PARTY_GROW_TO").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    let Some(out) = std::env::var_os("PARTY_GROWN_STATE").map(std::path::PathBuf::from) else { return };
    let Some(mut party) = party_from_saved_state("climb-on", target) else { return };
    let Some(pack) = real_pack() else { return };
    let result =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| grow_in_stretches(&mut party, &pack, target)));
    // the state is kept even when the stretch ran out of time: the least level of the party is what it reached
    let _ = std::fs::remove_file(&out);
    std::fs::copy(party.dir.join("estado.redb"), &out).expect("the grown state is copied");
    let levels: Vec<u32> = party.xp.iter().map(|x| party.grind.levels.level_for(*x)).collect();
    eprintln!("grown state saved to {} at levels {levels:?} after {} fights", out.display(), party.grind.fights);
    if let Err(e) = result {
        std::panic::resume_unwind(e);
    }
}

/// The party of four fights the real groups of `maps` that hold a monster of `droppers` (the smallest first, at most six
/// monsters) until the first member has come by every item of `wants` (model, count); `got` keeps the count between calls.
/// A map shows the same groups until one of them dies, so when no group is left on a map the party goes on to the next, and
/// after a round of all of them the clock waits for the groups to come back. Returns the map the party stands on.
fn farm_with_party(
    party: &mut Party,
    pack: &Path,
    mut at: u32,
    maps: &[u32],
    droppers: &[u32],
    wants: &[(u32, u32)],
    got: &mut [u32],
) -> u32 {
    let done = |got: &[u32]| wants.iter().zip(got).all(|(w, g)| g >= &w.1);
    for round in 0..8 {
        for &map in maps {
            if done(got) {
                return at;
            }
            travel(&mut party.members, pack, at, &mut party.cells, map);
            at = map;
            let grid = real_grid(pack, map);
            while !done(got) {
                let all = group_members(&party.members[0].0.seen);
                let cell = party.cells[0];
                let pick = all
                    .iter()
                    .filter(|(_, at_cell, m)| {
                        let others = all.iter().map(|g| g.1).filter(|c| c != at_cell).collect();
                        *at_cell != cell
                            && m.len() <= 6
                            && m.iter().any(|(model, _)| droppers.contains(model))
                            && find_path(
                                &grid,
                                cell,
                                *at_cell,
                                &PathOptions { occupied: others, ..PathOptions::default() },
                            )
                            .is_some()
                    })
                    .min_by_key(|(_, _, m)| m.len());
                let Some(&(_, group_cell, ref group)) = pick else { break };
                let results =
                    fight_group_together(&mut party.members, &grid, cell, group_cell, map, Duration::from_secs(180));
                assert!(
                    results.iter().all(|r| r.outcome.ended && r.outcome.foes_down)
                        && results.iter().any(|r| r.outcome.alive),
                    "the group {group:?} on map {map} is beaten by the party: {:?}",
                    results.iter().map(|r| (r.outcome.ended, r.outcome.alive, r.outcome.foes_down)).collect::<Vec<_>>()
                );
                for (n, (item, _)) in wants.iter().enumerate() {
                    got[n] += results[0].items.iter().filter(|(m, _)| m == item).map(|(_, q)| q).sum::<u32>();
                }
                for (i, r) in results.into_iter().enumerate() {
                    party.cells[i] = r.cell.expect("my cell");
                }
                party.clock.advance(1_800_000);
                for (game, _) in party.members.iter_mut() {
                    for _ in 0..2 {
                        game.send(&[C::UseEmote(1)]).unwrap();
                        game.wait_for("eUK", TIMEOUT, |m| matches!(m, S::EmoteUsed { .. })).unwrap();
                    }
                }
            }
        }
        if round < 7 && !done(got) {
            // the groups that died come back, drawn again
            party.clock.advance(300_000);
            std::thread::sleep(Duration::from_millis(1300));
        }
    }
    at
}

/// Learns the zaap of the map the character stands on (the list of the zaaps opens and is closed), and returns the list.
fn learn_zaap_here(game: &mut Connection, object: u16) -> String {
    game.seen.clear();
    use_zaap_object_at(game, object, 114);
    // a character that knows the zaap already (the geared state does) gets the list and no notice of a new one
    let S::ZaapList(list) = game.wait_for("WC", TIMEOUT, |m| matches!(m, S::ZaapList(_))).unwrap() else {
        unreachable!()
    };
    // the client closing the list is not answered
    game.send(&[C::ZaapLeave]).unwrap();
    list
}

/// The entrance of the list-style dungeon (spec 50, T224) for the party of level 30 that the climb saved, on a copy of the
/// saved state, no console, no kamas, items, level or life written (the kamas in the bags are those the climb won by real
/// fights). Every member learns the zaap of Astrub (7411) and the one of the key seller hall (10114), buys the maze key
/// (7511) and the dungeon key (8320) from NPC 786 on 10121 at 2000 kamas each, leaves the hall by the zaap (the hall has no
/// exit to the world), walks the real exits to 1413 and through its exit 210 into the maze entrance 9397, answers NPC 784
/// (the key shown, the way into the maze), crosses the maze 9371 to 9394 over the real exits to the maze exit 9395 (the
/// groups of the maze are fought on the way) and answers 784 there: the keys are spent and the four stand on the entry
/// cell of the first room 8541.
fn party_in_the_first_room_of_the_list_dungeon(name: &str) -> Option<Party> {
    let pack = real_pack()?;
    let mut party = party_from_saved_state(name, PARTY_DUNGEON_LEVEL)?;
    enter_the_first_room_of_the_list_dungeon(&mut party, &pack);
    Some(party)
}

/// The walk of `party_in_the_first_room_of_the_list_dungeon` for a party already on its server.
fn enter_the_first_room_of_the_list_dungeon(party: &mut Party, pack: &Path) {
    const KEY_PRICE: i64 = 2000;
    let rows = party._store.load().unwrap().players.characters;
    let mut kamas = kamas_of_members(party, &rows);
    eprintln!("the party starts on map {} with {kamas:?} kamas", party.map);
    assert!(kamas.iter().all(|k| *k >= 2 * KEY_PRICE + 300), "each member holds the price of both keys and the trip");
    // the zaap of Astrub is learned on the way, the one of the hall when the party reaches it
    let from = party.map;
    travel(&mut party.members, pack, from, &mut party.cells, 7411);
    for (game, _) in party.members.iter_mut() {
        let list = learn_zaap_here(game, 297);
        eprintln!("zaap list at 7411: {list}");
    }
    travel(&mut party.members, pack, 7411, &mut party.cells, 10114);
    for (game, _) in party.members.iter_mut() {
        let list = learn_zaap_here(game, 268);
        assert!(list.starts_with("7411|") && list.contains("10114;0"), "7411 and 10114 are learned: {list}");
    }
    travel(&mut party.members, pack, 10114, &mut party.cells, 10121);
    let seller = real_actor(10121, 786);
    for (n, (game, _)) in party.members.iter_mut().enumerate() {
        game.seen.clear();
        game.send(&[C::ExchangeRequest { kind: 0, target: seller }]).unwrap();
        let S::ShopOffers(offers) = game.wait_for("EL", TIMEOUT, |m| matches!(m, S::ShopOffers(_))).unwrap() else {
            unreachable!()
        };
        for key in [7511, 8320] {
            let offer = offers.iter().find(|o| o.model == key).unwrap_or_else(|| panic!("786 sells {key}"));
            assert_eq!(offer.price, KEY_PRICE, "the key {key} costs 2000");
            game.seen.clear();
            game.send(&[C::ShopBuy { model: key, quantity: 1 }]).unwrap();
            game.wait_for("EBK", TIMEOUT, |m| matches!(m, S::BuyAccepted)).unwrap();
            kamas[n] -= KEY_PRICE;
            assert_eq!(last_sheet(&game.seen).kamas(), Some(kamas[n]), "the kamas of member {n} after buying {key}");
        }
        game.send(&[C::ExchangeLeave]).unwrap();
    }
    // back to the hall map and out by its zaap to Astrub (the price of the trip by the coordinates)
    travel(&mut party.members, pack, 10121, &mut party.cells, 10114);
    for (i, (game, id)) in party.members.iter_mut().enumerate() {
        game.seen.clear();
        use_zaap_object_at(game, 268, 114);
        game.wait_for("WC", TIMEOUT, |m| matches!(m, S::ZaapList(_))).unwrap();
        game.send(&[C::ZaapUse(7411)]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 7411)).unwrap();
        game.wait_for("WV", TIMEOUT, |m| matches!(m, S::ZaapClosed)).unwrap();
        party.cells[i] = read_content(game, *id).expect("my cell");
    }
    // the real exits to the maze entrance (1413, then its exit 210)
    travel(&mut party.members, pack, 7411, &mut party.cells, 9397);
    let keeper = real_actor(9397, 784);
    for (i, (game, id)) in party.members.iter_mut().enumerate() {
        game.seen.clear();
        game.send(&[C::DialogStart(keeper)]).unwrap();
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        assert!(
            matches!(&asked, S::DialogQuestion { question: 3216, answers, .. } if answers == &vec![2847u32, 2849]),
            "the key of the maze is shown: {asked:?}"
        );
        game.send(&[C::DialogAnswer { question: 3216, answer: 2847 }]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 9396)).unwrap();
        party.cells[i] = read_content(game, *id).expect("my cell");
        assert_eq!(party.cells[i], 387, "the arrival cell of the maze");
    }
    // the maze: the real exits from 9396 to the maze exit 9395
    let route = real_route(pack, 9396, party.cells[0], 9395);
    eprintln!("the maze way: {} hops {:?}", route.len(), route.iter().map(|h| h.0).collect::<Vec<_>>());
    travel(&mut party.members, pack, 9396, &mut party.cells, 9395);
    let keeper = real_actor(9395, 784);
    for (game, id) in party.members.iter_mut() {
        game.seen.clear();
        game.send(&[C::DialogStart(keeper)]).unwrap();
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        assert!(
            matches!(&asked, S::DialogQuestion { question: 3223, answers, .. } if answers == &vec![2856u32]),
            "both keys are held, the door answer is shown: {asked:?}"
        );
        game.send(&[C::DialogAnswer { question: 3223, answer: 2856 }]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 8541)).unwrap();
        assert!(game.seen.contains(&notice("022", "1~7511")), "the maze key is spent: {:?}", game.seen);
        assert!(game.seen.contains(&notice("022", "1~8320")), "the dungeon key is spent: {:?}", game.seen);
        assert_eq!(read_content(game, *id), Some(336), "the character stands on the entry cell of room 1");
    }
}

#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_level_30_party_buys_the_keys_crosses_the_maze_and_enters_the_first_room_over_sockets() {
    let Some(party) = party_in_the_first_room_of_the_list_dungeon("keys") else { return };
    let _ = std::fs::remove_dir_all(&party.dir);
}

/// The value an effects text gives for `effect` (decimal id), as the sheet reads it: the fourth field when it is not zero,
/// else the second one; 0 when the text has no such effect.
fn effect_value(effects: &str, effect: i64) -> i64 {
    effects
        .split(',')
        .filter_map(|entry| {
            let f: Vec<&str> = entry.split('#').collect();
            let hex = |i: usize| f.get(i).and_then(|x| i64::from_str_radix(x, 16).ok());
            (hex(0)? == effect).then(|| hex(3).filter(|v| *v != 0).or_else(|| hex(1)).unwrap_or(0))
        })
        .sum()
}

/// One purchase of the gear test (spec 50, T227): the NPC and its map, the object, the position it is worn at, the effect
/// whose roll picks the best of the objects bought and how many are bought to pick from.
struct GearWant {
    map: u32,
    npc: u32,
    model: u32,
    slot: u8,
    key: i64,
    tries: u32,
}

/// Buys `want.tries` objects of the model from the shop that `seller` runs (every member stands on its map), keeps the one
/// with the best roll of `want.key` and wears it. Returns the kamas the purchases cost, the roll of the worn object.
fn buy_and_wear(game: &mut Connection, seller: i64, want: &GearWant) -> (i64, i64, retro_protocol::map::Stats) {
    game.seen.clear();
    game.send(&[C::ExchangeRequest { kind: 0, target: seller }]).unwrap();
    let S::ShopOffers(offers) = game.wait_for("EL", TIMEOUT, |m| matches!(m, S::ShopOffers(_))).unwrap() else {
        unreachable!()
    };
    let price = offers
        .iter()
        .find(|o| o.model == want.model)
        .unwrap_or_else(|| panic!("{} sells {}", want.npc, want.model))
        .price;
    let mut bought: Vec<(u32, String)> = Vec::new();
    for _ in 0..want.tries {
        game.seen.clear();
        game.send(&[C::ShopBuy { model: want.model, quantity: 1 }]).unwrap();
        // a member that cannot pay for one more of the tries keeps the best of what it has (the kamas are the climb's)
        let answer = game.wait_for("EBK or EBE", TIMEOUT, |m| matches!(m, S::BuyAccepted | S::BuyRefused)).unwrap();
        if answer == S::BuyRefused && !bought.is_empty() {
            break;
        }
        assert_eq!(answer, S::BuyAccepted, "the first object of {} is paid for", want.model);
        let added = game.seen.iter().find_map(|m| match m {
            S::ItemsAdded(items) => items.first().cloned(),
            _ => None,
        });
        if let Some(item) = added {
            assert_eq!((item.model, item.position), (want.model, None));
            bought.push((item.id, item.effects));
        }
    }
    let (id, effects) = bought
        .iter()
        .max_by_key(|(_, e)| effect_value(e, want.key))
        .cloned()
        .unwrap_or_else(|| panic!("an object of {} was announced", want.model));
    game.send(&[C::ExchangeLeave]).unwrap();
    game.seen.clear();
    game.send(&[C::MoveItem { id, position: i32::from(want.slot), quantity: None }]).unwrap();
    game.wait_for(
        "OM",
        TIMEOUT,
        |m| matches!(m, S::ItemMoved { id: moved, position: Some(p) } if *moved == id && *p == want.slot),
    )
    .unwrap();
    let S::Stats(sheet) = game.wait_for("As", TIMEOUT, |m| matches!(m, S::Stats(_))).unwrap() else { unreachable!() };
    let rolls: Vec<i64> = bought.iter().map(|(_, e)| effect_value(e, want.key)).collect();
    eprintln!(
        "  {} x{} of {} at {price} each: rolls of effect {} {rolls:?}, worn {id} with {effects}",
        want.npc, want.tries, want.model, want.key
    );
    (price * i64::try_from(bought.len()).unwrap(), effect_value(&effects, want.key), sheet)
}

/// The gear of the party (spec 50, T227), by the shops of the key seller hall, on a copy of the saved level 40 state and
/// with the kamas the members hold (no stand-in, no state written): every member learns the zaaps of Astrub and of the
/// hall, walks to the hat seller (10117) and to the cape and pet sellers (10122), buys what `GEAR` lists, wears it
/// (`OM`, the sheet answers) and leaves by the zaap. The state is saved to `PARTY_GEAR_STATE`.
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_party_buys_and_wears_the_gear_of_the_hall_shops_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some(out) = std::env::var_os("PARTY_GEAR_STATE").map(std::path::PathBuf::from) else { return };
    let Some(mut party) = party_from_saved_state("gear", PARTY_DUNGEON_LEVEL) else { return };
    if !gear_from_the_hall_shops(&mut party, &pack) {
        return;
    }
    let _ = std::fs::remove_file(&out);
    std::fs::copy(party.dir.join("estado.redb"), &out).expect("the geared state is copied");
    let kept = Store::open(&out).unwrap().load().unwrap().players;
    for row in &kept.characters {
        let worn: Vec<(u32, u8)> = kept
            .items
            .iter()
            .filter(|i| i.owner == row.name)
            .filter_map(|i| i.position.map(|p| (i.model, p)))
            .collect();
        eprintln!("{} saved with kamas {} and worn {worn:?}", row.name, row.kamas);
        assert!(worn.len() >= 2, "{} wears its gear in the saved state", row.name);
    }
    let _ = std::fs::remove_dir_all(&party.dir);
}

/// The purchases of the gear test (spec 50, T227) for every member of `party`; false when `GEAR_DRY` stops it before any.
fn gear_from_the_hall_shops(party: &mut Party, pack: &Path) -> bool {
    // (map, NPC, model, position, effect that picks the roll, objects bought) of each member
    const GEAR: [[GearWant; 2]; 8] = {
        const fn want(map: u32, npc: u32, model: u32, slot: u8, key: i64, tries: u32) -> GearWant {
            GearWant { map, npc, model, slot, key, tries }
        }
        // the class hat of the spells 141, 145, 154 and 155 (the one of 154 takes an AP off its cost) and the cape of the six
        // characteristics, the best of three by its strength (the build is the strength one, T229)
        const MEMBER: [GearWant; 2] = [want(10117, 958, 8619, 6, 0, 1), want(10122, 1158, 958, 7, 118, 3)];
        [MEMBER; 8]
    };
    let rows = party._store.load().unwrap().players.characters;
    let mut kamas = kamas_of_members(party, &rows);
    eprintln!(
        "the fight build: element {:?}, best spells {:?}, grades {:?}",
        party.grind.element.number(),
        party.grind.best,
        party.grind.grades[0]
    );
    if std::env::var_os("GEAR_DRY").is_some() {
        return false;
    }
    let mut sheets: Vec<Option<retro_protocol::map::Stats>> = vec![None; party.members.len()];
    let from = party.map;
    travel(&mut party.members, pack, from, &mut party.cells, 7411);
    for (game, _) in party.members.iter_mut() {
        learn_zaap_here(game, 297);
    }
    travel(&mut party.members, pack, 7411, &mut party.cells, 10114);
    for (game, _) in party.members.iter_mut() {
        learn_zaap_here(game, 268);
    }
    for map in [10117, 10122] {
        let from = if map == 10117 { 10114 } else { 10117 };
        let from = if map == 10122 { 10114 } else { from };
        travel(&mut party.members, pack, from, &mut party.cells, map);
        for (n, (game, _)) in party.members.iter_mut().enumerate() {
            // the pet of the seller 812 (one kama; it rolls no stat, the meals give it, `saved_party_feeds_its_pets_over_sockets`)
            let pet = GearWant { map: 10122, npc: 812, model: pet_model(), slot: 8, key: 0, tries: 1 };
            // `PET_ONLY` swaps the pet of a state that already has its gear (the capes are a lottery: they are kept)
            let pet_only = std::env::var_os("PET_ONLY").is_some();
            // `CAPE_ONLY` swaps the cape for another model of the same seller (one object, no roll to pick)
            let cape_only: Option<u32> = std::env::var("CAPE_ONLY").ok().and_then(|v| v.parse().ok());
            let other = cape_only.map(|model| GearWant { map: 10122, npc: 1158, model, slot: 7, key: 0, tries: 1 });
            for want in GEAR[n]
                .iter()
                .chain(std::iter::once(&pet))
                .filter(|w| w.map == map && (!pet_only || w.npc == 812) && (other.is_none() || w.npc == 1158))
            {
                let want = other.as_ref().unwrap_or(want);
                let seller = real_actor(map, want.npc);
                let (cost, roll, sheet) = buy_and_wear(game, seller, want);
                sheets[n] = Some(sheet);
                kamas[n] -= cost;
                eprintln!(
                    "member {n}: {} bought, worn at {}, roll {roll}, cost {cost}, kamas {}",
                    want.model, want.slot, kamas[n]
                );
            }
        }
        if map == 10117 {
            travel(&mut party.members, pack, 10117, &mut party.cells, 10114);
        }
    }
    travel(&mut party.members, pack, 10122, &mut party.cells, 10115);
    travel(&mut party.members, pack, 10115, &mut party.cells, 10114);
    for (i, (game, id)) in party.members.iter_mut().enumerate() {
        game.seen.clear();
        use_zaap_object_at(game, 268, 114);
        game.wait_for("WC", TIMEOUT, |m| matches!(m, S::ZaapList(_))).unwrap();
        game.send(&[C::ZaapUse(7411)]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 7411)).unwrap();
        game.wait_for("WV", TIMEOUT, |m| matches!(m, S::ZaapClosed)).unwrap();
        party.cells[i] = read_content(game, *id).expect("my cell");
    }
    party.map = 7411;
    for (n, sh) in sheets.iter().enumerate() {
        let sh = sh.as_ref().expect("a sheet");
        eprintln!(
            "member {n} after: life {:?} ap {:?} mp {:?} traits (base, worn) {:?} kamas {:?}",
            sh.life(),
            sh.ap().map(|a| a.total),
            sh.mp().map(|a| a.total),
            sh.traits().iter().map(|t| (t.base, t.equipment)).collect::<Vec<_>>(),
            sh.kamas()
        );
    }
    true
}

/// The weapon of each member (spec 50, T228), by the playable path: from Astrub the party walks to the shop of the NPC 482
/// (map 7511), where the weapons that a level 40 character may wear are the hammers of 150 kamas (the shops of the hall sell
/// weapons from level 107 on), buys one hammer for each, wears it (`OM`) and walks back. The state is saved to
/// `PARTY_GEAR_STATE`; the fight player then counts the weapon among its spells (`weapon_as_spell`).
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_party_buys_and_wears_a_weapon_of_a_shop_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some(out) = std::env::var_os("PARTY_GEAR_STATE").map(std::path::PathBuf::from) else { return };
    let Some(mut party) = party_from_saved_state("weapon", PARTY_DUNGEON_LEVEL) else { return };
    let want = weapon_from_a_shop(&mut party, &pack);
    let _ = std::fs::remove_file(&out);
    std::fs::copy(party.dir.join("estado.redb"), &out).expect("the weapon state is copied");
    let kept = Store::open(&out).unwrap().load().unwrap().players;
    for row in &kept.characters {
        let weapon = kept.items.iter().find(|i| i.owner == row.name && i.position == Some(1));
        assert_eq!(weapon.map(|i| i.model), Some(want.model), "{} wears the weapon in the saved state", row.name);
    }
    let _ = std::fs::remove_dir_all(&party.dir);
}

/// The hammer of the shop of NPC 482 for every member of `party` (spec 50, T228); returns the purchase.
fn weapon_from_a_shop(party: &mut Party, pack: &Path) -> GearWant {
    let before: Vec<i64> =
        party._store.load().unwrap().players.characters.iter().map(|r| i64::try_from(r.kamas).unwrap()).collect();
    let from = party.map;
    travel(&mut party.members, pack, from, &mut party.cells, 7511);
    let want = GearWant { map: 7511, npc: 482, model: 493, slot: 1, key: 0, tries: 1 };
    let seller = real_actor(7511, want.npc);
    let mut spent = 0;
    for (n, (game, _)) in party.members.iter_mut().enumerate() {
        let (cost, _, sheet) = buy_and_wear(game, seller, &want);
        spent += cost;
        eprintln!("member {n}: weapon {} worn, cost {cost}, kamas {:?}", want.model, sheet.kamas());
    }
    travel(&mut party.members, pack, 7511, &mut party.cells, from);
    party.map = from;
    eprintln!("the party spent {spent} kamas on the weapons (before {before:?})");
    want
}

/// The model of the pet the gear test buys (`PET_MODEL`): 7518 gives vitality (its foods are of type 47), 7712 strength (its
/// foods are the models 287, 288 and 300); both are fed with `saved_party_feeds_its_pets_over_sockets`.
fn pet_model() -> u32 {
    std::env::var("PET_MODEL").ok().and_then(|v| v.parse().ok()).unwrap_or(7518)
}

/// The pets of the party grow by meals (spec 50, T234; spec 52 §1.4 and §1.5): the pet of the shop worn at position 8 (the
/// bought one rolls no stat, the stat comes with the meals) eats the food of the bag that its table line names, one meal
/// each time the interval of its line has passed (5 hours for both pets: the clock of the server is moved, as the party
/// does to sit and heal), `PET_MEALS` times (10 give the 150 of the vitality pet, 8 the 80 of the strength one; `PET_FOODS` and
/// `PET_KEY` name the food models and the effect for the strength one). The state goes to `PARTY_GEAR_STATE`.
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_party_feeds_its_pets_over_sockets() {
    let Some(out) = std::env::var_os("PARTY_GEAR_STATE").map(std::path::PathBuf::from) else { return };
    let Some(mut party) = party_from_saved_state("pets", PARTY_DUNGEON_LEVEL) else { return };
    feed_the_pets(&mut party);
    let _ = std::fs::remove_file(&out);
    std::fs::copy(party.dir.join("estado.redb"), &out).expect("the fed state is copied");
    let _ = std::fs::remove_dir_all(&party.dir);
}

/// The meals of the pets of `party` (see the test above for the environment variables).
fn feed_the_pets(party: &mut Party) {
    // the foods of the vitality pet 7518 (its line of `familiares.txt` names the item type 47: the model 366 is of that type)
    let foods_wanted: Vec<u32> = std::env::var("PET_FOODS")
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_else(|_| vec![366]);
    let key: i64 = std::env::var("PET_KEY").ok().and_then(|v| v.parse().ok()).unwrap_or(125);
    let interval_ms: u64 = (5 * 60 + 1) * 60_000;
    let meals: u32 = std::env::var("PET_MEALS").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
    let players = party._store.load().unwrap().players;
    let clock = party.clock.clone();
    let mut worn_pets = Vec::new();
    let mut foods = Vec::new();
    for name in &party.names {
        let pet = players.items.iter().find(|i| &i.owner == name && i.position == Some(8)).expect("a pet is worn");
        let food = players
            .items
            .iter()
            .filter(|i| &i.owner == name && i.position.is_none() && foods_wanted.contains(&i.model))
            .find(|i| i.quantity >= meals)
            .expect("the bag holds enough of the pet's food");
        worn_pets.push(pet.id);
        foods.push(food.id);
    }
    for meal in 0..meals {
        if meal > 0 {
            clock.advance(interval_ms);
        }
        for (n, (game, _)) in party.members.iter_mut().enumerate() {
            game.seen.clear();
            game.send(&[C::MoveItem { id: foods[n], position: 8, quantity: Some(1) }]).unwrap();
            let S::ItemsChanged(now) = game.wait_for("OCO", TIMEOUT, |m| matches!(m, S::ItemsChanged(_))).unwrap()
            else {
                unreachable!()
            };
            let pet = now.iter().find(|i| i.id == worn_pets[n]).expect("the pet is the item that changed");
            eprintln!("meal {meal}, member {n}: stat {key} of the pet {}", effect_value(&pet.effects, key));
        }
    }
    for (n, (game, _)) in party.members.iter_mut().enumerate() {
        let S::Stats(sheet) = game.wait_for("As", TIMEOUT, |m| matches!(m, S::Stats(_))).unwrap() else {
            unreachable!()
        };
        eprintln!(
            "member {n}: traits (base, worn) {:?}",
            sheet.traits().iter().map(|t| (t.base, t.equipment)).collect::<Vec<_>>()
        );
    }
}

/// A round of the list-style dungeon (spec 50, T225): the room, the cell the party stands on, the cell of the group to fight
/// (None: the weakest group of the room; a negative cell: any group but the one on that cell), the map the win leads to and the cell it lands on.
type DungeonRound = (u32, i32, Option<i32>, u32, i32);

/// The rooms in the order the party plays them when it takes the first branch of room 8545: the group of cell 373 holds
/// exactly two monsters 123, so the win goes to 8543, and the way back through 8544 and 8546 comes to 8545 again, where a
/// group with three (cell 150) sends the win to 8547.
const LIST_DUNGEON_ROUNDS_VIA_8543: [DungeonRound; 10] = [
    (8541, 336, None, 8542, 198),
    (8542, 198, None, 8545, 320),
    (8545, 320, Some(373), 8543, 403),
    (8543, 403, Some(295), 8544, 345),
    (8544, 345, None, 8546, 245),
    (8546, 245, None, 8545, 74),
    (8545, 74, Some(-373), 8547, 393),
    (8547, 393, None, 8548, 407),
    (8548, 407, None, 8549, 422),
    (8549, 422, None, 9989, 422),
];

/// The rooms when the party takes the other branch of room 8545 at the first visit (a group with three monsters 123).
const LIST_DUNGEON_ROUNDS_DIRECT: [DungeonRound; 6] = [
    (8541, 336, None, 8542, 198),
    (8542, 198, None, 8545, 320),
    (8545, 320, Some(-373), 8547, 393),
    (8547, 393, None, 8548, 407),
    (8548, 407, None, 8549, 422),
    (8549, 422, None, 9989, 422),
];

/// The turns between two casts of the life buff (0: once per fight, as the climbs play it); the dungeon rooms set it.
static LIFE_RECAST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Whether the fight player lets a wounded character step out of the foes' reach (set by the dungeon rooms, or by `RETREAT`).
static RETREAT_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Plays `rounds` with the saved party (every member rests between rooms) and stops at the first room the party loses.
/// Returns how many rounds were won. A loss is not a failure of the engine: the groups of the later rooms are of level 60
/// and more, and the party the climb has saved is of level 30 to 40 (spec 50, T225).
fn play_list_dungeon_rounds(party: &mut Party, rounds: &[DungeonRound]) -> usize {
    let Some(pack) = real_pack() else { return 0 };
    // the wounded step out of the foes' reach in the rooms (T234: with the pet's life it no longer costs the party the
    // fight; `NO_RETREAT` plays the rooms without it)
    RETREAT_ON.store(std::env::var_os("NO_RETREAT").is_none(), std::sync::atomic::Ordering::Relaxed);
    // the life buff, whose wait is 5 turns and whose bonus stays 20, goes on again and again (`NO_LIFE_RECAST` plays it once)
    LIFE_RECAST
        .store(if std::env::var_os("NO_LIFE_RECAST").is_some() { 0 } else { 5 }, std::sync::atomic::Ordering::Relaxed);
    let clock = party.clock.clone();
    for (n, &(room, from, wanted, next, landing)) in rounds.iter().enumerate() {
        // `ROOM_SAVE_AT=<room>` and `ROOM_SAVE_TO=<file>`: the store is copied as the party stands in that room, rested (the
        // fights of the earlier rooms were played on the real path), so that one room can be played again quickly
        if std::env::var("ROOM_SAVE_AT").ok().and_then(|v| v.parse::<u32>().ok()) == Some(room) {
            if let Some(to) = std::env::var_os("ROOM_SAVE_TO") {
                std::fs::copy(party.dir.join("estado.redb"), &to).expect("the room state is copied");
                eprintln!("the party state at room {room} is saved in {to:?}");
            }
        }
        let groups = group_members(&party.members[0].0.seen);
        eprintln!("round {n}, room {room}: groups {groups:?}");
        for g in &groups {
            eprintln!("  risk of group {} (rounds, damage taken, party life): {:?}", g.1, party.grind.risk(&g.2));
        }
        assert!(!groups.is_empty(), "room {room} has groups");
        let cell = match wanted {
            Some(not) if not < 0 => {
                // the group in the way of the party is the one it meets, so the nearest group other than `not` is taken
                let grid = real_grid(&pack, room);
                groups
                    .iter()
                    .filter(|g| g.1 != -not)
                    .filter_map(|g| group_in_way(&grid, from, g.1, &groups))
                    .filter(|met| met.1 != -not)
                    .min_by_key(|met| grid.distance(from, met.1))
                    .map(|met| met.1)
                    .unwrap_or_else(|| panic!("the party reaches a group other than {}: {groups:?}", -not))
            }
            Some(cell) => {
                assert!(groups.iter().any(|g| g.1 == cell), "room {room} holds the group of cell {cell}: {groups:?}");
                cell
            }
            None => groups.iter().min_by_key(|g| g.2.len()).map(|g| g.1).unwrap(),
        };
        let results = fight_group_together(
            &mut party.members,
            &real_grid(&pack, room),
            from,
            cell,
            next,
            Duration::from_secs(300),
        );
        let turns = results.iter().map(|r| r.turns).max().unwrap_or(0);
        let alive = results.iter().filter(|r| r.outcome.alive).count();
        eprintln!(
            "ROOM {room}: {} after {turns} rounds, foe life left {}, {alive} of {} characters alive",
            if results.iter().any(|r| r.outcome.ended && r.outcome.foes_down) { "won" } else { "lost" },
            results.iter().map(|r| r.foe_left).max().unwrap_or(0),
            results.len()
        );
        if n + 1 == rounds.len() {
            for (r, name) in results.iter().zip(&party.names) {
                eprintln!("  the end of room {room}, {name}: experience {:?}, items {:?}", r.xp, r.items);
            }
        }
        let summary: Vec<(bool, bool, bool)> =
            results.iter().map(|r| (r.outcome.ended, r.outcome.alive, r.outcome.foes_down)).collect();
        if !results.iter().any(|r| r.outcome.ended && r.outcome.foes_down) {
            eprintln!("the party lost room {room} at round {n}: (ended, alive, down) {summary:?}");
            return n;
        }
        for (r, name) in results.iter().zip(&party.names) {
            assert!(r.outcome.ended && r.outcome.foes_down, "{name} did not finish room {room}: {summary:?}");
            assert_eq!(r.cell, Some(landing), "the win of room {room} lands {name} on the entry cell of map {next}");
        }
        for (game, _) in party.members.iter_mut() {
            rest(game, &clock);
        }
    }
    rounds.len()
}

/// One room of the list-style dungeon played again from a state saved there by `ROOM_SAVE_AT` (`ROOM_SAVE_TO`): the party
/// of the state stands in `ROOM_NO` (default 8549) on `ROOM_FROM` (default 422) and fights the weakest group; the win leads
/// to `ROOM_NEXT` (default 9989). The state was reached by playing the earlier rooms, so this is only a quick loop.
#[test]
#[ignore = "needs a state saved in a room of the list dungeon (spec 50, T237)"]
fn saved_party_replays_one_room_of_the_list_dungeon_over_sockets() {
    let Some(mut party) = party_from_saved_state("room", PARTY_DUNGEON_LEVEL) else { return };
    let env = |k: &str, d: i64| std::env::var(k).ok().and_then(|v| v.parse::<i64>().ok()).unwrap_or(d);
    let room = env("ROOM_NO", 8549) as u32;
    assert_eq!(party.map, room, "the saved party stands in the room");
    if std::env::var_os("FORM_PARTY").is_some() {
        form_party_of_eight(&mut party);
    }
    let (game, id) = &mut party.members[0];
    game.seen.clear();
    game.send(&[C::RequestMapContent]).unwrap();
    game.wait_for("GDK", TIMEOUT, |m| matches!(m, S::MapComplete)).unwrap();
    let _ = id;
    // the state was copied as the party stood, before the rest of the fight before was written to the rows
    let clock = party.clock.clone();
    for (game, _) in party.members.iter_mut() {
        for _ in 0..env("ROOM_RESTS", 3) {
            rest(game, &clock);
        }
    }
    let round =
        [(room, env("ROOM_FROM", 422) as i32, None, env("ROOM_NEXT", 9989) as u32, env("ROOM_FROM", 422) as i32)];
    let won = play_list_dungeon_rounds(&mut party, &round);
    if won == round.len() && room == 8549 {
        leave_the_list_dungeon(&mut party);
    }
    let _ = std::fs::remove_dir_all(&party.dir);
    assert!(won >= list_rounds_min(1), "the party won {won} rounds");
}

/// The end of the list dungeon (spec 50, T237): the win of the last room leaves the party on map 9989, cell 422, the
/// treasure room of the script, where the keeper (NPC 784) has one answer, which takes the party back to map 9397, cell 90.
fn leave_the_list_dungeon(party: &mut Party) {
    let keeper = real_actor(9989, 784);
    for (n, (game, id)) in party.members.iter_mut().enumerate() {
        game.seen.clear();
        game.send(&[C::DialogStart(keeper)]).unwrap();
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        assert!(
            matches!(&asked, S::DialogQuestion { question: 3231, answers, .. } if answers == &vec![2855u32]),
            "the keeper of the last room asks the way out: {asked:?}"
        );
        game.send(&[C::DialogAnswer { question: 3231, answer: 2855 }]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 9397)).unwrap();
        assert_eq!(read_content(game, *id), Some(90), "member {n} leaves by the entrance map, cell 90");
    }
    eprintln!("the party left the list dungeon on map 9397, cell 90");
}

/// The seven rooms of the next dungeon after the list dungeon (spec 50, T240): the entrance NPC 780 stands on map 7453 and
/// the key 8143 opens room 9768 on cell 306; every room holds one fixed group and the win leads to the next one
/// (`masmorras.txt`: `S9768:9769:415` and the like); the win of 9774 leads to the exit room 9786, whose cell 260 is the real
/// exit to map 7452, cell 292.
const DUNGEON_780_ROUNDS: [DungeonRound; 7] = [
    (9768, 306, Some(199), 9769, 415),
    (9769, 415, Some(266), 9770, 308),
    (9770, 308, Some(241), 9771, 293),
    (9771, 293, Some(270), 9772, 394),
    (9772, 394, Some(179), 9773, 289),
    (9773, 289, Some(240), 9774, 276),
    (9774, 276, Some(215), 9786, 276),
];

/// How a dungeon of the table `masmorras.txt` is entered (spec 50, T246): the key bought from NPC 786 (hall map 10121), the
/// entrance NPC and the map it stands on, the question and answer that spend the key (the keeper of some dungeons opens on a
/// question of its own first: `opening`) and the room and cell the answer lands on.
struct KeyEntrance {
    key: u32,
    keeper_map: u32,
    keeper: u32,
    opening: Option<(u32, u32)>,
    question: u32,
    answer: u32,
    room: u32,
    cell: i32,
}

/// The entrance of dungeon 780.
const ENTRANCE_780: KeyEntrance = KeyEntrance {
    key: 8143,
    keeper_map: 7453,
    keeper: 780,
    opening: None,
    question: 3178,
    answer: 2802,
    room: 9768,
    cell: 306,
};

/// The party buys the key of `e` from NPC 786 (hall map 10121) and stands before the entrance NPC: it walks to the hall by
/// the real exits and the zaap, buys one key each, leaves by the zaap to Astrub (7411) and walks the real exits to the map
/// of the keeper, where the answer spends the key and lands every member on the first room.
fn enter_dungeon_by_key(party: &mut Party, pack: &Path, e: &KeyEntrance) {
    let rows = party._store.load().unwrap().players.characters;
    let mut kamas = kamas_of_members(party, &rows);
    eprintln!("the party starts on map {} with {kamas:?} kamas", party.map);
    if party.map != 10121 {
        let from = party.map;
        if from != 10114 {
            travel(&mut party.members, pack, from, &mut party.cells, 7411);
            travel(&mut party.members, pack, 7411, &mut party.cells, 10114);
        }
        travel(&mut party.members, pack, 10114, &mut party.cells, 10121);
    }
    let seller = real_actor(10121, 786);
    for (n, (game, _)) in party.members.iter_mut().enumerate() {
        game.seen.clear();
        game.send(&[C::ExchangeRequest { kind: 0, target: seller }]).unwrap();
        let S::ShopOffers(offers) = game.wait_for("EL", TIMEOUT, |m| matches!(m, S::ShopOffers(_))).unwrap() else {
            unreachable!()
        };
        let offer = offers.iter().find(|o| o.model == e.key).expect("786 sells the key");
        assert!(offer.price <= kamas[n], "member {n} holds the price {} of the key", offer.price);
        if n == 0 {
            eprintln!("the key {} costs {} kamas", e.key, offer.price);
        }
        game.seen.clear();
        game.send(&[C::ShopBuy { model: e.key, quantity: 1 }]).unwrap();
        game.wait_for("EBK", TIMEOUT, |m| matches!(m, S::BuyAccepted)).unwrap();
        kamas[n] -= offer.price;
        assert_eq!(last_sheet(&game.seen).kamas(), Some(kamas[n]), "the kamas of member {n} after buying the key");
        game.send(&[C::ExchangeLeave]).unwrap();
    }
    travel(&mut party.members, pack, 10121, &mut party.cells, 10114);
    for (i, (game, id)) in party.members.iter_mut().enumerate() {
        game.seen.clear();
        use_zaap_object_at(game, 268, 114);
        game.wait_for("WC", TIMEOUT, |m| matches!(m, S::ZaapList(_))).unwrap();
        game.send(&[C::ZaapUse(7411)]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 7411)).unwrap();
        game.wait_for("WV", TIMEOUT, |m| matches!(m, S::ZaapClosed)).unwrap();
        party.cells[i] = read_content(game, *id).expect("my cell");
    }
    // a small party leaves alone the large groups of the open maps on the way (they would beat it), and waits for them to move
    let size = party.members.len();
    let mut shut = std::collections::BTreeSet::new();
    let mut at = 7411;
    while at != e.keeper_map {
        let stopped = travel_gated(
            &mut party.members,
            pack,
            at,
            &mut party.cells,
            e.keeper_map,
            Some(&party.clock),
            &mut shut,
            &|group| group.len() <= 3 * size,
        );
        // a group that never moves shuts one exit: the walk goes on by another way from the map it stopped on
        match stopped {
            None => at = e.keeper_map,
            Some(map) => {
                assert_ne!(map, at, "a way to the keeper stays open (shut exits {shut:?})");
                at = map;
            }
        }
    }
    let keeper = real_actor(e.keeper_map, e.keeper);
    for (i, (game, id)) in party.members.iter_mut().enumerate() {
        game.seen.clear();
        game.send(&[C::DialogStart(keeper)]).unwrap();
        let mut asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        if let Some((question, answer)) = e.opening {
            assert!(
                matches!(&asked, S::DialogQuestion { question: q, answers, .. } if *q == question && answers == &vec![answer]),
                "the keeper opens on its own question: {asked:?}"
            );
            game.send(&[C::DialogAnswer { question, answer }]).unwrap();
            asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        }
        assert!(
            matches!(&asked, S::DialogQuestion { question, answers, .. } if *question == e.question && answers == &vec![e.answer]),
            "the key's answer is shown: {asked:?}"
        );
        game.send(&[C::DialogAnswer { question: e.question, answer: e.answer }]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == e.room)).unwrap();
        assert!(game.seen.contains(&notice("022", &format!("1~{}", e.key))), "the key is spent: {:?}", game.seen);
        party.cells[i] = read_content(game, *id).expect("my cell");
        assert_eq!(party.cells[i], e.cell, "member {i} stands on the entry cell of room {}", e.room);
    }
    party.map = e.room;
}

/// One stage of a dungeon played over sockets (spec 50, T246): rooms won by fights, a walk by the real exits to a map, or the
/// one answer of an NPC that takes the party to another room.
enum DungeonStage<'a> {
    Rooms(&'a [DungeonRound]),
    Walk(u32),
    Talk { npc: u32, question: u32, answer: u32, room: u32, cell: i32 },
}

/// Plays a dungeon with the first `PARTY_SIZE` (default `size`) characters of the saved party (`PARTY_STATE`): buys the key,
/// enters and plays the stages. The party ends on `(map, cell)` when every room was won. Prints `DUNGEON <tag>: rooms won`.
/// A lost room is reported with the foe life left and is not a failure of the server (`LIST_ROUNDS_MIN` sets the rooms that
/// must be won, 0 here).
fn play_dungeon_over_sockets(tag: &str, size: u64, entrance: &KeyEntrance, stages: &[DungeonStage], ends: (u32, i32)) {
    let Some(pack) = real_pack() else { return };
    // the start cells of the team in a room are as many as the characters a fight takes (`posicoes-luta.txt`), so the party
    // is as large as the smallest room allows
    let size: u64 = std::env::var("PARTY_SIZE").ok().and_then(|v| v.parse().ok()).unwrap_or(size);
    let only: Vec<u64> = party_pick().unwrap_or_else(|| (1..=size).collect());
    let Some(mut party) =
        party_from_state_subset(tag, PARTY_DUNGEON_LEVEL, &party_state_path(), Some(&only), "", |_| {})
    else {
        return;
    };
    enter_dungeon_by_key(&mut party, &pack, entrance);
    if size > 1 {
        form_party_of_eight(&mut party);
    }
    let total: usize = stages.iter().map(|s| if let DungeonStage::Rooms(r) = s { r.len() } else { 0 }).sum();
    let (mut won, mut complete) = (0, true);
    for stage in stages {
        match stage {
            DungeonStage::Rooms(rounds) => {
                let n = play_list_dungeon_rounds(&mut party, rounds);
                won += n;
                if n < rounds.len() {
                    complete = false;
                    break;
                }
                let last = rounds[rounds.len() - 1];
                party.map = last.3;
                party.cells = vec![last.4; party.members.len()];
            }
            DungeonStage::Walk(to) => {
                let from = party.map;
                travel(&mut party.members, &pack, from, &mut party.cells, *to);
                party.map = *to;
            }
            DungeonStage::Talk { npc, question, answer, room, cell } => {
                let who = real_actor(party.map, *npc);
                for (i, (game, id)) in party.members.iter_mut().enumerate() {
                    game.seen.clear();
                    game.send(&[C::DialogStart(who)]).unwrap();
                    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
                    assert!(
                        matches!(&asked, S::DialogQuestion { question: q, answers, .. } if q == question && answers == &vec![*answer]),
                        "the NPC {npc} asks the question {question}: {asked:?}"
                    );
                    game.send(&[C::DialogAnswer { question: *question, answer: *answer }]).unwrap();
                    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == *room)).unwrap();
                    party.cells[i] = read_content(game, *id).expect("my cell");
                    assert_eq!(party.cells[i], *cell, "member {i} lands on cell {cell} of room {room}");
                }
                party.map = *room;
            }
        }
    }
    eprintln!("DUNGEON {tag}: rooms won {won} of {total}, complete {complete}");
    if complete {
        assert_eq!(party.map, ends.0, "the party leaves on map {}", ends.0);
        assert!(party.cells.iter().all(|c| *c == ends.1), "the exit lands on cell {}: {:?}", ends.1, party.cells);
        eprintln!("the party left dungeon {tag} on map {}, cell {}", ends.0, ends.1);
    }
    let _ = std::fs::remove_dir_all(&party.dir);
    assert!(won >= list_rounds_min(0), "the party won {won} rounds");
}

/// The first `PARTY_SIZE` (default 3) characters of a saved party (a store from the chain test, spec 50, T239: eight
/// characters of level 40 or more, geared) buy the key of the next dungeon, enter it and play its rooms; the win of the last
/// room ends in the exit room 9786, and its cell 260 takes the party out to map 7452, cell 292. `PARTY_STATE` names the
/// store. The start cells of the team in rooms 9770 and 9772 are three and four (`posicoes-luta.txt`).
#[test]
#[ignore = "needs a saved party of level 40 or more (spec 50, T240)"]
fn saved_party_buys_the_key_and_plays_the_rooms_of_dungeon_780_over_sockets() {
    play_dungeon_over_sockets(
        "d780",
        3,
        &ENTRANCE_780,
        &[DungeonStage::Rooms(&DUNGEON_780_ROUNDS), DungeonStage::Walk(7452)],
        (7452, 292),
    );
}

/// Dungeon 775 (key 8135, entrance NPC 775 on map 9470, spec 50, T246): three rooms to the hub 9753, a walk by the exits
/// 9753 to 9754 to 9755, then five rooms to the last room 9767. Eight start cells at least in every room.
#[test]
#[ignore = "needs a saved party of level 40 or more (spec 50, T246)"]
fn saved_party_buys_the_key_and_plays_the_rooms_of_dungeon_775_over_sockets() {
    const ENTRANCE: KeyEntrance = KeyEntrance {
        key: 8135,
        keeper_map: 9470,
        keeper: 775,
        opening: None,
        question: 3172,
        answer: 2794,
        room: 9750,
        cell: 351,
    };
    const FIRST: [DungeonRound; 3] =
        [(9750, 351, None, 9751, 399), (9751, 399, None, 9752, 366), (9752, 366, None, 9753, 380)];
    const SECOND: [DungeonRound; 5] = [
        (9755, 351, None, 9757, 375),
        (9757, 375, None, 9758, 366),
        (9758, 366, None, 9759, 366),
        (9759, 366, None, 9760, 403),
        (9760, 403, None, 9767, 403),
    ];
    play_dungeon_over_sockets(
        "d775",
        8,
        &ENTRANCE,
        &[
            DungeonStage::Rooms(&FIRST),
            DungeonStage::Walk(9754),
            DungeonStage::Walk(9755),
            DungeonStage::Rooms(&SECOND),
        ],
        (9767, 403),
    );
}

/// Dungeon 772 (key 7927, entrance NPC 772 on map 749 which opens on a question of its own, spec 50, T246): eight rooms in a
/// line to the hub 9588, a walk to the boss room 9580 and its win, which leads out to map 749, cell 291. The team has two
/// start cells in room 9586, so two characters play it.
#[test]
#[ignore = "needs a saved party of level 40 or more (spec 50, T246)"]
fn saved_party_buys_the_key_and_plays_the_rooms_of_dungeon_772_over_sockets() {
    const ENTRANCE: KeyEntrance = KeyEntrance {
        key: 7927,
        keeper_map: 749,
        keeper: 772,
        opening: Some((3162, 2780)),
        question: 3163,
        answer: 2781,
        room: 9578,
        cell: 384,
    };
    const LINE: [DungeonRound; 8] = [
        (9578, 384, None, 9581, 427),
        (9581, 427, None, 9582, 235),
        (9582, 235, None, 9583, 338),
        (9583, 338, None, 9584, 36),
        (9584, 36, None, 9585, 165),
        (9585, 165, None, 9586, 326),
        (9586, 326, None, 9587, 360),
        (9587, 360, None, 9588, 407),
    ];
    const BOSS: [DungeonRound; 1] = [(9580, 286, None, 749, 291)];
    play_dungeon_over_sockets(
        "d772",
        2,
        &ENTRANCE,
        &[DungeonStage::Rooms(&LINE), DungeonStage::Walk(9580), DungeonStage::Rooms(&BOSS)],
        (749, 291),
    );
}

/// Dungeon 781 (key 8139, entrance NPC 781 on map 1298, spec 50, T246): one room, the hub 9776 (its cell 112 is the way on),
/// six rooms to the exit room 9785, whose cell 112 leads out to map 1298, cell 148.
#[test]
#[ignore = "needs a saved party of level 40 or more (spec 50, T246)"]
fn saved_party_buys_the_key_and_plays_the_rooms_of_dungeon_781_over_sockets() {
    const ENTRANCE: KeyEntrance = KeyEntrance {
        key: 8139,
        keeper_map: 1298,
        keeper: 781,
        opening: None,
        question: 3179,
        answer: 2947,
        room: 9775,
        cell: 436,
    };
    const FIRST: [DungeonRound; 1] = [(9775, 436, None, 9776, 422)];
    const SECOND: [DungeonRound; 6] = [
        (9778, 436, None, 9779, 436),
        (9779, 436, None, 9780, 436),
        (9780, 436, None, 9781, 394),
        (9781, 394, None, 9782, 436),
        (9782, 436, None, 9784, 436),
        (9784, 436, None, 9785, 436),
    ];
    play_dungeon_over_sockets(
        "d781",
        8,
        &ENTRANCE,
        &[
            DungeonStage::Rooms(&FIRST),
            DungeonStage::Walk(9778),
            DungeonStage::Rooms(&SECOND),
            DungeonStage::Walk(1298),
        ],
        (1298, 148),
    );
}

/// Dungeon 777 (key 7918, entrance NPC 777 on map 1384 which opens on a question of its own, spec 50, T246): three rooms to
/// the hole room 9525 (most of its cells drop to 9526; cell 67 leads to 9527), where the gate NPC 778 has one answer without
/// a key (the rule of `roteiros-masmorra.txt`) to room 9530; four rooms to the exit room 9522, whose cell 462 leads out to
/// map 524, cell 360.
#[test]
#[ignore = "needs a saved party of level 40 or more (spec 50, T246)"]
fn saved_party_buys_the_key_and_plays_the_rooms_of_dungeon_777_over_sockets() {
    const ENTRANCE: KeyEntrance = KeyEntrance {
        key: 7918,
        keeper_map: 1384,
        keeper: 777,
        opening: Some((3174, 2796)),
        question: 3175,
        answer: 2797,
        room: 9521,
        cell: 451,
    };
    const FIRST: [DungeonRound; 3] =
        [(9521, 451, None, 9523, 436), (9523, 436, None, 9524, 436), (9524, 436, None, 9525, 436)];
    const SECOND: [DungeonRound; 4] = [
        (9530, 90, None, 9533, 450),
        (9533, 450, None, 9765, 436),
        (9765, 436, None, 9766, 436),
        (9766, 436, None, 9522, 436),
    ];
    play_dungeon_over_sockets(
        "d777",
        8,
        &ENTRANCE,
        &[
            DungeonStage::Rooms(&FIRST),
            DungeonStage::Walk(9527),
            DungeonStage::Talk { npc: 778, question: 3176, answer: 2800, room: 9530, cell: 90 },
            DungeonStage::Rooms(&SECOND),
            DungeonStage::Walk(524),
        ],
        (524, 360),
    );
}

/// The members of `party` form one in-game party: the first invites the others by name and each accepts (spec 50, T236, T239).
fn form_party_of_eight(party: &mut Party) {
    for n in 1..party.members.len() {
        let name = party.names[n].clone();
        party.members[0].0.send(&[C::PartyInvite(name)]).unwrap();
        party.members[0].0.wait_for("PIK", TIMEOUT, |m| matches!(m, S::PartyInvited { .. })).unwrap();
        party.members[n].0.wait_for("PIK", TIMEOUT, |m| matches!(m, S::PartyInvited { .. })).unwrap();
        party.members[n].0.send(&[C::PartyAccept]).unwrap();
        let S::PartyMembers { members: listed, .. } =
            party.members[n].0.wait_for("PM+", TIMEOUT, |m| matches!(m, S::PartyMembers { .. })).unwrap()
        else {
            unreachable!()
        };
        assert_eq!(listed.len(), n + 1, "member {} is shown the party", n + 1);
    }
}

/// The level at which the newborns of the chain take quest 193 (the forced fight against the 984 is a level 10 monster of 80
/// life): the climb stops there, the party walks to NPC 884 of map 10332, and goes on.
const CHAIN_QUEST_LEVEL: u32 = 9;

/// `CHAIN_QUEST_LEVEL`, or the `CHAIN_QUEST_LEVEL` of the environment.
fn chain_quest_level() -> u32 {
    std::env::var("CHAIN_QUEST_LEVEL").ok().and_then(|v| v.parse().ok()).unwrap_or(CHAIN_QUEST_LEVEL)
}

/// Every member of `party`, one after the other, takes quest 193 from NPC 884 on map 10332 (the forced fight against the 984
/// follows the dialog), wins it alone, rests and is paid the key 8545 (spec 50, T239; the way
/// `first_dungeon_end_to_end` plays it for one character).
fn party_plays_quest_193(party: &mut Party, pack: &Path) {
    let from = party.map;
    travel(&mut party.members, pack, from, &mut party.cells, 10332);
    party.map = 10332;
    let grid = real_grid(pack, 10332);
    let keeper = real_actor(10332, 884);
    let clock = party.clock.clone();
    let notice = |code: &str, params: &str| S::Info { code: code.into(), params: Some(params.into()) };
    for n in 0..party.members.len() {
        let (game, id) = &mut party.members[n];
        let id = *id;
        game.seen.clear();
        talk_chain_to(game, keeper, &[(3813, 3349)]);
        assert!(game.seen.contains(&notice("054", "193")), "member {n} starts 193: {:?}", game.seen);
        let S::FightJoined(join) = game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).unwrap() else {
            unreachable!()
        };
        let mut fs = FightState::new(join, id.0);
        let after = game.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
        for m in &game.seen[after..] {
            fs.apply(m, 0);
        }
        if !game.seen.iter().any(|m| matches!(m, S::FightPlaces(_))) {
            let places = game.wait_for("GP", TIMEOUT, |m| matches!(m, S::FightPlaces(_))).unwrap();
            fs.apply(&places, 0);
        }
        if let Some(foe) = fs.fighters.values().find(|f| f.team != Some(fs.my_team)).map(|f| f.cell) {
            let place = fs.places[usize::from(fs.my_team)]
                .iter()
                .copied()
                .filter(|c| fs.place(*c).is_ok())
                .max_by_key(|c| grid.distance(*c, foe))
                .expect("a free placement cell");
            game.send(&[fs.place(place).unwrap()]).unwrap();
        }
        game.send(&[C::Ready(true)]).unwrap();
        game.wait_for("GS", TIMEOUT, |m| matches!(m, S::FightStarted)).unwrap();
        assert!(play_fight(game, &mut fs, &grid), "the forced fight of member {n} ends with a GE message");
        assert!(
            fs.my_fighter().is_some_and(|me| me.life > 0),
            "member {n} is alive after the forced fight at level {}",
            party.grind.levels.level_for(party.xp[n])
        );
        game.seen.clear();
        game.send(&[C::CreateGame(1)]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 10332)).unwrap();
        party.cells[n] = read_content(game, id).expect("my cell");
        rest(game, &clock);
        game.seen.clear();
        game.send(&[C::DialogStart(keeper)]).unwrap();
        game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { question: 3815, .. })).unwrap();
        game.send(&[C::DialogEnd]).unwrap();
        game.send(&[C::QuestList]).unwrap();
        let S::QuestList(list) = game.wait_for("QL", TIMEOUT, |m| matches!(m, S::QuestList(_))).unwrap() else {
            unreachable!()
        };
        assert!(list.iter().any(|q| q.id == 193 && q.finished), "193 is finished for member {n}: {list:?}");
        for (code, params) in [("056", "193"), ("021", "1~8545")] {
            assert!(game.seen.contains(&notice(code, params)), "member {n}: {code} {params}: {:?}", game.seen);
        }
    }
    eprintln!("every member took quest 193 and holds the key 8545");
}

/// The characters of the chain's store by account number, the numbers of the rows and the level each one has.
fn chain_rows(state: &Path, levels: &game_server::experience::Levels) -> Vec<(u64, String, u32, bool)> {
    let rows = Store::open(state).unwrap().load().unwrap().players.characters;
    let mut out: Vec<(u64, String, u32, bool)> = rows
        .iter()
        .map(|r| {
            let done = r.quests.iter().any(|q| q.quest == 193 && q.finished);
            (r.number, r.account.clone(), levels.level_for(r.xp.unwrap_or(0)), done)
        })
        .collect();
    out.sort_by_key(|r| r.1.clone());
    out
}

/// The least stage of the chain's store after the climb: 0 when some member lacks its gear of the hall shops, 1 its weapon,
/// 2 its pet meals, 3 when the party is ready for the rooms.
fn chain_stage(state: &Path) -> u8 {
    let players = Store::open(state).unwrap().load().unwrap().players;
    let worn = |name: &str, model: u32, slot: u8| {
        players.items.iter().any(|i| i.owner == name && i.model == model && i.position == Some(slot))
    };
    let all = |f: &dyn Fn(&str) -> bool| players.characters.iter().all(|r| f(&r.name));
    if !all(&|n| worn(n, 8619, 6) && worn(n, pet_model(), 8)) {
        return 0;
    }
    if !all(&|n| worn(n, 493, 1)) {
        return 1;
    }
    let fed = |name: &str| {
        players
            .items
            .iter()
            .find(|i| i.owner == name && i.position == Some(8))
            .and_then(|i| players.pets.iter().find(|p| p.item == i.id))
            .is_some_and(|p| p.meals >= 10)
    };
    if all(&fed) {
        3
    } else {
        2
    }
}

/// One group of the chain (four accounts of the store) climbs from where its rows stand to level `target` by real fights,
/// takes quest 193 on the way, and the store is copied to `done` (spec 50, T239). Returns the seconds it took.
fn chain_climb_group(
    state: &mut std::path::PathBuf,
    done: &Path,
    pack: &Path,
    tag: &str,
    accounts: [&str; 4],
    target: u32,
) -> f64 {
    let began = std::time::Instant::now();
    let levels = game_server::experience::Levels::parse(&pack_file("experiencia.txt")).unwrap();
    let rows = chain_rows(state, &levels);
    let mine: Vec<&(u64, String, u32, bool)> = rows.iter().filter(|r| accounts.contains(&r.1.as_str())).collect();
    assert_eq!(mine.len(), 4, "the group {tag} has four characters in the store");
    let numbers: Vec<u64> = mine.iter().map(|r| r.0).collect();
    let least = mine.iter().map(|r| r.2).min().unwrap();
    let need_quest = !mine.iter().all(|r| r.3) && least <= chain_quest_level();
    if least >= target {
        eprintln!("group {tag} is at level {least}: nothing to climb");
        return 0.0;
    }
    let mut party =
        party_from_state_subset(&format!("chain-{tag}"), target, state, Some(&numbers), &format!("{tag}-"), |_| {})
            .expect("the group logs in");
    if need_quest {
        grow_in_stretches(&mut party, pack, chain_quest_level().min(target));
        party_plays_quest_193(&mut party, pack);
    }
    grow_in_stretches(&mut party, pack, target);
    assert!(
        party.xp.iter().all(|x| party.grind.levels.level_for(*x) >= target),
        "{tag} is at {target}: {:?}",
        party.xp
    );
    // both groups wait on the zaap square of Astrub (7411), where the eight meet for the shops and the dungeon
    let from = party.map;
    travel(&mut party.members, pack, from, &mut party.cells, 7411);
    party.map = 7411;
    std::thread::sleep(Duration::from_millis(500));
    let _ = std::fs::remove_file(done);
    std::fs::copy(party.dir.join("estado.redb"), done).expect("the climbed state is copied");
    eprintln!("group {tag} climbed to level {target} in {:?} and {} fights", began.elapsed(), party.grind.fights);
    let dir = party.dir.clone();
    drop(party);
    let _ = std::fs::remove_dir_all(dir);
    *state = done.to_path_buf();
    began.elapsed().as_secs_f64()
}

/// The whole playable path in one run, with no state written by hand (spec 50, T239): eight new accounts create a breed 8
/// character each over sockets; two groups of four climb from level 1 to 40 by real fights (quest 193 and its key 8545 on the
/// way), one after the other in the same store, with a checkpoint at every level; the eight buy the hat, the cape, the pet
/// and the hammer with their own kamas and feed the pets; they form one party, buy the keys, cross the maze and play the
/// rooms 8541 to 8549 (branch through 8543), and leave by the keeper 784. `PARTY_CHECKPOINT_DIR` is the folder of the
/// checkpoints and of the files of each phase (`chain-*.redb`); `PARTY_RESUME` names one of them (a level checkpoint
/// `checkpoint-g<A|B>-L<level>.redb` or a phase file) and the run goes on from it. `CLIMB_LIMIT_MIN` should be large.
#[test]
#[ignore = "eight newborns climb to level 40 and clear the list dungeon: hours (spec 50, T239)"]
fn newborn_party_climbs_and_clears_the_list_dungeon_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let target: u32 = std::env::var("PARTY_GROW_TO").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    let dir = std::env::var_os("PARTY_CHECKPOINT_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("chain-checkpoints"));
    std::fs::create_dir_all(&dir).unwrap();
    let mut times: Vec<(String, f64)> = Vec::new();
    let began = std::time::Instant::now();
    let mut state: std::path::PathBuf = match std::env::var_os("PARTY_RESUME") {
        Some(saved) => std::path::PathBuf::from(saved),
        None => {
            // phase 0: eight accounts create their character, each on its own connection
            let (login_address, game_port, store, server_dir) =
                real_server_from("chain-create", Some(store::Players::default()), None, &party_accounts(), |game| {
                    party_server_state(game);
                    // a newborn starts where its breed does, as on the server of the binary
                    game.birth_by_breed = true;
                })
                .expect("the pack");
            for n in 1..=8usize {
                let (mut game, list) =
                    open_game_as(&login_address, game_port, &format!("acct{n}"), &format!("pass{n}"));
                assert!(list.is_empty(), "account {n} is new");
                game.send(&[C::CreateCharacter {
                    // a name has letters only: Grupoa to Grupoh
                    name: format!("Grupo{}", char::from(b'a' + u8::try_from(n).unwrap() - 1)),
                    breed: BREED,
                    gender: Gender::Male,
                    colors: [Color::NONE; 3],
                }])
                .unwrap();
                game.wait_for("AAK", TIMEOUT, |m| matches!(m, S::CreationAccepted)).unwrap();
                let id = request_list(&mut game)[0].id;
                select(&mut game, id);
                assert_eq!(enter_map(&mut game, id), (BIRTH.0, Some(BIRTH.1)), "member {n} is born in Incarnam");
            }
            let created = dir.join("chain-created.redb");
            let _ = std::fs::remove_file(&created);
            std::fs::copy(server_dir.join("estado.redb"), &created).expect("the created state is copied");
            assert_eq!(store.load().unwrap().players.characters.len(), 8);
            let _ = std::fs::remove_dir_all(&server_dir);
            times.push(("eight characters created".into(), began.elapsed().as_secs_f64()));
            created
        }
    };
    // phases 1 and 2: the groups of four climb, one after the other
    let secs = chain_climb_group(
        &mut state,
        &dir.join("chain-climbed-gA.redb"),
        &pack,
        "gA",
        ["acct1", "acct2", "acct3", "acct4"],
        target,
    );
    times.push(("climb of group A (accounts 1 to 4)".into(), secs));
    let secs = chain_climb_group(
        &mut state,
        &dir.join("chain-climbed.redb"),
        &pack,
        "gB",
        ["acct5", "acct6", "acct7", "acct8"],
        target,
    );
    times.push(("climb of group B (accounts 5 to 8)".into(), secs));
    // phases 3 to 5: the gear, the weapon and the pet meals of the eight, each on a fresh server on the store of the one before
    let stage = chain_stage(&state);
    for (phase, name, file) in [
        (0u8, "hat, cape and pet from the hall shops", "chain-geared.redb"),
        (1, "hammer from the shop of NPC 482", "chain-armed.redb"),
        (2, "ten meals of the pets", "chain-fed.redb"),
    ] {
        if stage > phase {
            continue;
        }
        let at = std::time::Instant::now();
        let mut party =
            party_from_state_subset(&format!("chain-{file}"), PARTY_DUNGEON_LEVEL, &state, None, "", |_| {})
                .expect("the party logs in");
        assert_eq!(party.members.len(), 8);
        match phase {
            0 => assert!(gear_from_the_hall_shops(&mut party, &pack), "the gear is bought"),
            1 => {
                weapon_from_a_shop(&mut party, &pack);
            }
            _ => feed_the_pets(&mut party),
        }
        let out = dir.join(file);
        let _ = std::fs::remove_file(&out);
        std::fs::copy(party.dir.join("estado.redb"), &out).expect("the phase state is copied");
        let server_dir = party.dir.clone();
        drop(party);
        let _ = std::fs::remove_dir_all(server_dir);
        state = out;
        times.push((name.into(), at.elapsed().as_secs_f64()));
    }
    // phase 6: one party of eight, the keys, the maze and the nine rooms
    let at = std::time::Instant::now();
    std::env::set_var("ROOM_SAVE_AT", "8549");
    std::env::set_var("ROOM_SAVE_TO", dir.join("chain-at8549.redb"));
    let mut party = party_from_state_subset("chain-rooms", PARTY_DUNGEON_LEVEL, &state, None, "", |_| {})
        .expect("the party logs in");
    assert_eq!(party.members.len(), 8);
    form_party_of_eight(&mut party);
    enter_the_first_room_of_the_list_dungeon(&mut party, &pack);
    times.push(("keys, maze and entrance of the dungeon".into(), at.elapsed().as_secs_f64()));
    let at = std::time::Instant::now();
    let won = play_list_dungeon_rounds(&mut party, &LIST_DUNGEON_ROUNDS_VIA_8543);
    times.push((
        format!("rooms 8541 to 8549 ({won} of {} won)", LIST_DUNGEON_ROUNDS_VIA_8543.len()),
        at.elapsed().as_secs_f64(),
    ));
    if won == LIST_DUNGEON_ROUNDS_VIA_8543.len() {
        leave_the_list_dungeon(&mut party);
    }
    for (name, secs) in &times {
        eprintln!("CHAIN PHASE {name}: {secs:.0} s");
    }
    eprintln!("CHAIN TOTAL {:.0} s", began.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&party.dir);
    assert_eq!(won, LIST_DUNGEON_ROUNDS_VIA_8543.len(), "the party built from scratch cleared the list dungeon");
}

/// What the saved party holds before anything is spent (spec 50, T229): the base points bought with characteristic points
/// and the spell levels raised with spell points, read from the store rows of `PARTY_STATE`.
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_party_build_is_read_from_the_store_rows() {
    if real_pack().is_none() {
        return;
    }
    let plan = PartyGrind::new(BUILD_LEVEL, 4);
    eprintln!("the build plan: element {:?}, spells {:?}", plan.element, plan.best);
    let path = party_state_path();
    if !path.exists() {
        return;
    }
    let state = Store::open(&path).unwrap().load().unwrap();
    let levels = game_server::experience::Levels::parse(&pack_file("experiencia.txt")).unwrap();
    for row in &state.players.characters {
        let level = levels.level_for(row.xp.unwrap_or(0));
        eprintln!(
            "{}: level {level}, breed {}, bought points {:?}, spells {:?}, capital {}, spell points {}, kamas {}",
            row.name, row.breed, row.traits, row.spells, row.capital, row.spell_points, row.kamas
        );
        if std::env::var_os("BAG").is_some() {
            let mut bag: BTreeMap<u32, u32> = BTreeMap::new();
            for item in state.players.items.iter().filter(|i| i.owner == row.name && i.position.is_none()) {
                *bag.entry(item.model).or_default() += item.quantity;
            }
            eprintln!("  bag: {bag:?}");
        }
    }
}

/// An experiment, not the playable path (spec 50, T229): the saved party with every point it spent given back (the base
/// points and the raised spells cleared, the capital and the spell points of its level unspent), written to
/// `PARTY_RESPEC_STATE`. The party that loads it spends them by the build plan of `PartyGrind`, so the damage a build asks
/// for can be tried against the rooms before a whole climb is paid for.
#[test]
#[ignore = "an experiment on a copy of the saved party (spec 50, T229)"]
fn saved_party_gets_its_points_back_for_a_new_build() {
    let Some(out) = std::env::var_os("PARTY_RESPEC_STATE").map(std::path::PathBuf::from) else { return };
    let path = party_state_path();
    if !path.exists() || real_pack().is_none() {
        return;
    }
    let _ = std::fs::remove_file(&out);
    std::fs::copy(&path, &out).unwrap();
    let store = Store::open(&out).unwrap();
    let levels = game_server::experience::Levels::parse(&pack_file("experiencia.txt")).unwrap();
    for mut row in store.load().unwrap().players.characters {
        let level = levels.level_for(row.xp.unwrap_or(0));
        row.traits = [0; 6];
        row.spells.clear();
        row.capital = 5 * (level - 1);
        row.spell_points = level - 1;
        row.life = None;
        store.put_character(&row).unwrap();
    }
    eprintln!("the points are given back in {}", out.display());
}

/// An experiment, not the playable path (spec 50, T248): the saved party raised to the level `EXP_LEVEL` in the rows of a copy
/// (`PARTY_RESPEC_STATE`): the experience of the level and the points that the levels pay (5 capital, 1 spell point each).
/// It shows what a level is worth against a room before the climb that earns it is paid for.
#[test]
#[ignore = "an experiment on a copy of the saved party (spec 50, T248)"]
fn saved_party_is_given_the_experience_of_a_level_for_a_trial() {
    let Some(out) = std::env::var_os("PARTY_RESPEC_STATE").map(std::path::PathBuf::from) else { return };
    let target: u32 = std::env::var("EXP_LEVEL").ok().and_then(|v| v.parse().ok()).unwrap_or(45);
    let path = party_state_path();
    if !path.exists() || real_pack().is_none() {
        return;
    }
    let _ = std::fs::remove_file(&out);
    std::fs::copy(&path, &out).unwrap();
    let store = Store::open(&out).unwrap();
    let levels = game_server::experience::Levels::parse(&pack_file("experiencia.txt")).unwrap();
    for mut row in store.load().unwrap().players.characters {
        let level = levels.level_for(row.xp.unwrap_or(0));
        if level >= target {
            continue;
        }
        row.xp = Some(levels.floor_xp(target));
        row.capital += 5 * (target - level);
        row.spell_points += target - level;
        row.life = None;
        store.put_character(&row).unwrap();
    }
    eprintln!("the levels are given in {}", out.display());
}

/// The rounds the party must win, from `LIST_ROUNDS_MIN` (the default is what a level 30 to 40 party reaches).
fn list_rounds_min(default: usize) -> usize {
    std::env::var("LIST_ROUNDS_MIN").ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// The fights of the list-style dungeon (spec 50, T225) by the saved party of four, no stand-in: the entrance as in the test
/// above, then the fixed groups of the rooms 8541 to 8549 together, taking the branch of room 8545 that goes through 8543
/// (the group with two monsters 123) first and the other one on the second visit (a group with three).
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_party_plays_the_rooms_of_the_list_dungeon_taking_both_branches_of_room_8545_over_sockets() {
    let Some(mut party) = party_in_the_first_room_of_the_list_dungeon("rooms") else { return };
    let won = play_list_dungeon_rounds(&mut party, &LIST_DUNGEON_ROUNDS_VIA_8543);
    eprintln!("rounds won: {won} of {}", LIST_DUNGEON_ROUNDS_VIA_8543.len());
    if won == LIST_DUNGEON_ROUNDS_VIA_8543.len() {
        leave_the_list_dungeon(&mut party);
    }
    let _ = std::fs::remove_dir_all(&party.dir);
    assert!(won >= list_rounds_min(3), "the party won {won} rounds");
}

/// The same rooms with the other branch of room 8545 at the first visit: a group of three monsters 123 sends the win straight
/// to 8547.
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_party_plays_the_rooms_of_the_list_dungeon_taking_the_direct_branch_of_room_8545_over_sockets() {
    let Some(mut party) = party_in_the_first_room_of_the_list_dungeon("direct") else { return };
    let won = play_list_dungeon_rounds(&mut party, &LIST_DUNGEON_ROUNDS_DIRECT);
    eprintln!("rounds won: {won} of {}", LIST_DUNGEON_ROUNDS_DIRECT.len());
    if won == LIST_DUNGEON_ROUNDS_DIRECT.len() {
        leave_the_list_dungeon(&mut party);
    }
    let _ = std::fs::remove_dir_all(&party.dir);
    assert!(won >= list_rounds_min(3), "the party won {won} rounds");
}

/// Quest 14 played with the party of level 30 that the climb saved (spec 50, T217), on a copy of the saved state, with no
/// rule written here, nothing in the bag, no console, no level and no life written. The pack's own dialog table starts it
/// (question 1856 is shown to a character who never had the quest, spec 41 §26): the four characters fight the real groups
/// of the fields as the climb did and the items fall to the first member by the real drop lines (881, 885 and 384 from the
/// 134, 149 and 101 of the fields next to Astrub; 387, 388, 1690 and 407 from the 104, 159 and 103 of 7375 and its
/// neighbours). The first member then walks to NPC 467 on 7548, starts the quest by the real answers 1613 and 1649
/// (`M14`) and makes the three deliveries (the dialog opens, the server takes the items and pays the step).
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_level_30_party_plays_quest_14_started_by_the_dialog_table_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some(mut party) = party_from_state_file_with("astrub14", PARTY_DUNGEON_LEVEL, &party_state_path(), |game| {
        set_rules(game, "");
        monsters_with_groups(game, &pack_group_lines(&QUEST_14_MAPS.concat()), "", &[]);
    }) else {
        return;
    };
    assert!(
        party.grind.levels.level_for(party.xp[0]) >= PARTY_DUNGEON_LEVEL,
        "the character is level 30 by its experience"
    );
    let at = party.map;
    let mut got = [0u32; 3];
    let at = farm_with_party(
        &mut party,
        &pack,
        at,
        &QUEST_14_MAPS[0],
        &[101, 134, 149],
        &[(881, 5), (885, 5), (384, 5)],
        &mut got,
    );
    let mut got_far = [0u32; 4];
    let at = farm_with_party(
        &mut party,
        &pack,
        at,
        &QUEST_14_MAPS[1],
        &[103, 104, 159],
        &[(387, 1), (388, 2), (1690, 1), (407, 2)],
        &mut got_far,
    );
    eprintln!("items by fights: {got:?} {got_far:?}");
    travel(&mut party.members, &pack, at, &mut party.cells, 7548);
    let (game, _) = &mut party.members[0];
    let npc = real_actor(7548, 467);

    // the table starts it: 1856 is shown to a character who never had 14, the answers 1613 and 1649 run `M14`
    game.seen.clear();
    start_by_answers_to(game, npc, &[(1856, 1613), (1858, 1649)]);
    let text = quest_steps_text(game, 14);
    assert!(text.starts_with("14;0;0|52|88,0;89,0|"), "14 starts on step 52: {text}");

    let seen = quest_listen_to(game, npc, 2133);
    for (code, params) in [("022", "5~881"), ("022", "5~885"), ("055", "14"), ("08", "2500"), ("021", "1~6800")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let seen = quest_listen_to(game, npc, 2133);
    for (code, params) in [("022", "5~384"), ("022", "1~6800"), ("055", "14"), ("08", "3500"), ("021", "1~6801")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let seen = quest_listen_to(game, npc, 2133);
    for (code, params) in
        [("022", "1~387"), ("022", "2~388"), ("022", "1~1690"), ("022", "2~407"), ("055", "14"), ("056", "14")]
    {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    for (code, params) in [("08", "11000"), ("045", "500"), ("021", "1~6802")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    assert!(text_finished(game, 14), "14 is finished");
    let _ = std::fs::remove_dir_all(&party.dir);
}

/// Quest 5 played with the party of level 30 that the climb saved (spec 50, T218), on a copy of the saved state, with no
/// rule written here, nothing in the bag, no console, no level and no life written. The pack's dialog table starts it
/// (question 1918 is shown to a character who never had the quest) and pays the three deliveries: the items 365, 385 and
/// 377 fall to the first member by the real drop lines from the 52, 101 and 59 of the fields next to Astrub, and the
/// monster 47 is beaten by the four in the real group of 4239.
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_level_30_party_plays_quest_5_started_by_the_dialog_table_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some(mut party) = party_from_state_file_with("astrub5", PARTY_DUNGEON_LEVEL, &party_state_path(), |game| {
        set_rules(game, "");
        let mut maps = QUEST_14_MAPS.concat();
        maps.push(4239);
        monsters_with_groups(game, &pack_group_lines(&maps), "", &[]);
    }) else {
        return;
    };
    let at = party.map;
    let mut got = [0u32; 2];
    let at = farm_with_party(&mut party, &pack, at, &QUEST_14_MAPS[0], &[52, 101], &[(365, 10), (385, 10)], &mut got);
    let mut got_far = [0u32; 1];
    let at = farm_with_party(&mut party, &pack, at, &QUEST_14_MAPS[1], &[59], &[(377, 6)], &mut got_far);
    eprintln!("items by fights: {got:?} {got_far:?}");
    travel(&mut party.members, &pack, at, &mut party.cells, 7544);
    let npc = real_actor(7544, 462);
    let (game, _) = &mut party.members[0];

    // the table starts it: 1918 is shown to a character who never had 5, the answers 1657 and 1658 run `M5`
    game.seen.clear();
    start_by_answers_to(game, npc, &[(1918, 1657), (1921, 1658)]);
    let text = quest_steps_text(game, 5);
    assert!(text.starts_with("5;0;0|10|42,0|"), "5 starts on step 10: {text}");
    let seen = quest_listen_to(game, npc, 1923);
    for (code, params) in [("022", "10~365"), ("055", "5"), ("08", "1700"), ("021", "1~6773")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let seen = quest_listen_to(game, npc, 1923);
    for (code, params) in [("022", "10~385"), ("055", "5"), ("08", "1700"), ("045", "200")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let seen = quest_listen_to(game, npc, 1923);
    for (code, params) in [("022", "6~377"), ("055", "5"), ("08", "2600"), ("045", "250")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    let text = quest_steps_text(game, 5);
    assert!(text.starts_with("5;0;0|13|45,0|"), "step 13 is open: {text}");

    // the real group of 4239 with a 47: the four beat it, the win ends the quest of the first member
    travel(&mut party.members, &pack, 7544, &mut party.cells, 4239);
    let grid = real_grid(&pack, 4239);
    let all = group_members(&party.members[0].0.seen);
    let cell = party.cells[0];
    let (_, group_cell, members) = all
        .iter()
        .filter(|(_, c, m)| *c != cell && m.iter().any(|(model, _)| *model == 47))
        .min_by_key(|(_, _, m)| m.len())
        .cloned()
        .expect("a real group with a 47 on 4239");
    let results = fight_group_together(&mut party.members, &grid, cell, group_cell, 4239, Duration::from_secs(240));
    assert!(
        results.iter().all(|r| r.outcome.ended && r.outcome.foes_down) && results.iter().any(|r| r.outcome.alive),
        "the group {members:?} is beaten by the party"
    );
    // the map is read again after the fight, so the notices are gone: the quest state and the item of the last step remain
    assert!(text_finished(&mut party.members[0].0, 5), "5 is finished");
    let sheet =
        party.members[0].0.seen.iter().rev().find_map(|m| if let S::Stats(s) = m { Some(s.clone()) } else { None });
    eprintln!("sheet after the fight: {sheet:?}");
    let _ = std::fs::remove_dir_all(&party.dir);
}

/// Quest 45 over real sockets for the saved party of four, no stand-in and nothing written: NPC 505 (map 7557, cell 301)
/// starts it, arriving on 7571 meets the discover objective 264, the real fixed group of 465 stands on 7571 and the
/// NPC 506, which the pack places on 7571 by a map script, takes the talk objective; 505 closes it.
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_level_30_party_plays_quest_45_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some(mut party) = party_from_state_file_with("astrub45", PARTY_DUNGEON_LEVEL, &party_state_path(), |_| {})
    else {
        return;
    };
    let at = party.map;
    travel(&mut party.members, &pack, at, &mut party.cells, 7557);
    let giver = real_actor(7557, 505);
    let (game, _) = &mut party.members[0];
    game.seen.clear();
    start_by_answers_to(game, giver, &[(2214, 1858)]);
    let text = quest_steps_text(game, 45);
    assert!(text.starts_with("45;0;0|135|264,0||146"), "45 starts on its discover step: {text}");
    travel(&mut party.members, &pack, 7557, &mut party.cells, 7571);
    let text = quest_steps_text(&mut party.members[0].0, 45);
    assert!(text.starts_with("45;0;0|146|305,0;306,0;309,0|"), "the discover step is paid, step 146 is open: {text}");
    // the real fixed group of the 465 on 7571: the four beat it
    let grid = real_grid(&pack, 7571);
    let all = group_members(&party.members[0].0.seen);
    let cell = party.cells[0];
    let (_, group_cell, members) = all
        .iter()
        .filter(|(_, c, m)| *c != cell && m.iter().any(|(model, _)| *model == 465))
        .min_by_key(|(_, _, m)| m.len())
        .cloned()
        .expect("the fixed group of the 465 on 7571");
    let results = fight_group_together(&mut party.members, &grid, cell, group_cell, 7571, Duration::from_secs(240));
    assert!(
        results.iter().all(|r| r.outcome.ended && r.outcome.foes_down) && results.iter().any(|r| r.outcome.alive),
        "the group {members:?} is beaten by the party"
    );
    for (i, r) in results.into_iter().enumerate() {
        party.cells[i] = r.cell.expect("my cell");
    }
    let text = quest_steps_text(&mut party.members[0].0, 45);
    assert!(text.starts_with("45;0;0|146|305,1;306,0;309,0|"), "the 465 is down: {text}");
    // 506 stands on 7571 (cell 164, placed by the map script): the talk objective 306
    let wilde = real_actor(7571, 506);
    let game = &mut party.members[0].0;
    game.seen.clear();
    game.send(&[C::DialogStart(wilde)]).unwrap();
    for _ in 0..4 {
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        eprintln!("506 asks {asked:?}");
        let S::DialogQuestion { question, answers, .. } = asked else { unreachable!() };
        let Some(&answer) = answers.first() else { break };
        game.send(&[C::DialogAnswer { question, answer }]).unwrap();
    }
    let _ = game.send(&[C::DialogEnd]);
    let text = quest_steps_text(game, 45);
    assert!(text.starts_with("45;0;0|146|305,1;306,1;309,0|"), "506 met the talk objective 306: {text}");
    // back to 505: the last talk objective 309 ends the quest
    travel(&mut party.members, &pack, 7571, &mut party.cells, 7557);
    let seen = quest_listen_to(&mut party.members[0].0, giver, 2389);
    for (code, params) in [("055", "45"), ("08", "8000")] {
        assert!(seen.contains(&notice(code, params)), "{code} {params}: {seen:?}");
    }
    assert!(text_finished(&mut party.members[0].0, 45), "45 is finished");
    let _ = std::fs::remove_dir_all(&party.dir);
}

/// Where the party of quest 14 looks for the items: the fields of 881, 885 and 384 (the 134, 149 and 101), then the fields
/// of 387, 388, 1690 and 407 (the 104, 159 and 103).
const QUEST_14_MAPS: [[u32; 4]; 2] = [[7607, 7289, 7423, 7440], [7375, 7390, 7359, 7374]];

/// Quest 151 and the second dungeon for the party of level 30 saved by the climb above (`PARTY_STATE`, see
/// `party_state_path`): a fresh server on a copy of that state, no console, no level, no life written.
#[test]
#[ignore = "needs the saved party of the climb test (spec 50, T205)"]
fn saved_party_of_four_plays_quest_151_and_wins_the_second_dungeon_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some(party) = party_from_saved_state("saved", PARTY_DUNGEON_LEVEL) else { return };
    quest_151_and_second_dungeon(party, &pack);
}

/// Quest 151 played together, the key spent on the guardian 174 and the ten rooms won.
fn quest_151_and_second_dungeon(mut party: Party, pack: &Path) {
    let last = play_quest_151_together(&mut party, pack);
    travel(&mut party.members, pack, last, &mut party.cells, 1856);
    for (game, id) in party.members.iter_mut() {
        spend_key_on_the_guardian(game, *id);
    }
    let Party { members, names, clock, dir, .. } = party;
    clear_second_dungeon(SecondDungeonDoor { group: members, names, clock, dir });
}

/// A group of four console-raised characters wins the ten rooms of the second dungeon, the boss room included, and leaves
/// by the keeper of the exit map.
#[test]
fn four_console_raised_breed_8_characters_win_the_ten_rooms_of_the_second_dungeon_over_sockets() {
    second_dungeon_group(SECOND_DUNGEON_LEVEL, 4);
}

/// The key of the second dungeon is won in the game: the level 80 character plays quest 151 to its end (the key 1568 is the
/// item of its last step, notice `021`), walks the real exits from the last fight to map 1856 and spends that very key on the
/// guardian 174 (question 660, answer 564, notice `022`): no console `ITEM`. Stand-ins are those of quest 151.
#[test]
fn character_plays_quest_151_and_spends_the_key_it_pays_on_the_guardian_of_the_second_dungeon_over_sockets() {
    let Some(pack) = real_pack() else { return };
    // stronger since blocked pushes hurt (T338, reference push damage)
    let Some((mut game, id, _, dir)) = real_leveled_session("quest151-dungeon2", 100, quest_151_rules) else {
        return;
    };
    let (map, cell) = play_quest_151(&mut game, id, &pack);
    let route = real_route(&pack, map, cell, 1856);
    walk_real_route(&mut game, &pack, id, cell, &route);
    game.seen.clear();
    game.send(&[C::DialogStart(real_actor(1856, 174))]).unwrap();
    let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
    assert!(
        matches!(&asked, S::DialogQuestion { question: 660, answers, .. } if answers == &vec![564u32]),
        "the key of the quest is the one the guardian wants: {asked:?}"
    );
    game.send(&[C::DialogAnswer { question: 660, answer: 564 }]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 2073)).unwrap();
    assert!(game.seen.contains(&notice("022", "1~1568")), "the key is spent: {:?}", game.seen);
    assert_eq!(read_content(&mut game, id), Some(409), "the key lands on the entry cell of the first room");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The keychain (model 10207, the key as the effect `32e###620`) opens the guardian 174 with the answer 6602 and gives the
/// key up; a keychain that keeps another key (and no key in the bag) leaves the question without answers.
#[test]
fn character_with_the_keychain_enters_the_second_dungeon_by_the_answer_6602_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let chain = |owner: &str, id: u32, effects: &str| store::ItemRow {
        owner: owner.into(),
        id,
        model: 10207,
        quantity: 1,
        position: None,
        effects: effects.into(),
        well: 0,
    };
    let players = store::Players {
        characters: vec![
            real_character(1, ACCOUNT, NAME, 5, (7411, 262), 0),
            real_character(2, "acct2", "Outro", 5, (7411, 262), 0),
        ],
        items: vec![chain(NAME, 1, "32e###620"), chain("Outro", 2, "32e###621")],
        ..store::Players::default()
    };
    let accounts = format!("{ACCOUNT}:{PASSWORD}:Tester\nacct2:pass2:Other\n");
    let Some((login_address, game_port, _store, dir)) = real_server("dungeon2-keychain", players, &accounts, |_| {})
    else {
        return;
    };
    let route = real_route(&pack, 7411, 262, 1856);
    for (account, password, kept) in [("acct2", "pass2", false), (ACCOUNT, PASSWORD, true)] {
        let (mut game, list) = open_game_as(&login_address, game_port, account, password);
        let id = list[0].id;
        select(&mut game, id);
        assert_eq!(enter_map(&mut game, id), (7411, Some(262)));
        walk_real_route(&mut game, &pack, id, 262, &route);
        game.seen.clear();
        game.send(&[C::DialogStart(real_actor(1856, 174))]).unwrap();
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        if !kept {
            assert!(
                matches!(&asked, S::DialogQuestion { question: 660, answers, .. } if answers.is_empty()),
                "a keychain without this key offers nothing: {asked:?}"
            );
            continue;
        }
        assert!(
            matches!(&asked, S::DialogQuestion { question: 660, answers, .. } if answers == &vec![6602u32]),
            "the keychain's answer: {asked:?}"
        );
        game.send(&[C::DialogAnswer { question: 660, answer: 6602 }]).unwrap();
        game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == 2073)).unwrap();
        let changed = game.seen.iter().find_map(|m| match m {
            S::ItemsChanged(items) => items.first().cloned(),
            _ => None,
        });
        assert!(
            changed.is_some_and(|i| i.model == 10207),
            "the keychain is sent again without the key: {:?}",
            game.seen
        );
        assert_eq!(read_content(&mut game, id), Some(409), "the keychain lands on the entry cell of the first room");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The loss rule in the second dungeon (spec 50 section 4): a level 10 character alone wins what it can and falls in a room
/// whose group is beyond it; the fall gives no destination of the win and brings it back to a map outside the dungeon.
#[test]
fn character_alone_falls_in_a_room_of_the_second_dungeon_and_leaves_the_dungeon_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some(mut door) = second_dungeon_door("loss", &[10]) else { return };
    let clock = door.clock.clone();
    let rooms: Vec<u32> = SECOND_DUNGEON_ROOMS.iter().map(|r| r.0).chain([2084]).collect();
    let mut from = 409;
    let mut fell_in = None;
    for (room, next, landing, group_cell) in SECOND_DUNGEON_ROOMS {
        let id = door.group[0].1;
        let (game, _) = &mut door.group[0];
        let (landed, _, outcome) =
            fight_group(game, &real_grid(&pack, room), id, from, group_cell, next, Duration::from_secs(120));
        if !(outcome.ended && outcome.alive && outcome.foes_down) {
            assert!(outcome.ended && !outcome.alive, "room {room}: a clean loss (ended {})", outcome.ended);
            fell_in = Some(room);
            game.seen.clear();
            game.send(&[C::CreateGame(1)]).unwrap();
            let back = game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { .. })).unwrap();
            let S::MapData { map, .. } = back else { unreachable!() };
            eprintln!("fell in room {room}, back on map {}", map.0);
            assert!(!rooms.contains(&map.0), "the fall in room {room} leaves the dungeon, not {}", map.0);
            break;
        }
        assert_eq!(landed, Some(landing), "the win of room {room} lands on the entry cell of room {next}");
        from = landing;
        rest(game, &clock);
    }
    assert!(fell_in.is_some(), "a level 10 character alone does not clear the ten rooms");
    let _ = std::fs::remove_dir_all(&door.dir);
}

/// The wait of a fixed group of the second dungeon (`grupos-fixos.txt`, 30000 ms for room 2073): a level 50 character wins the
/// room and leaves for the next; the second character, still in room 2073 and not in the fight, finds the map without the group
/// until the wait is over, and then the group stands on its real cell again (cell 270). The map is not reset by the others
/// leaving: the game only counts the wait of the group (spec 50, P-M4).
#[test]
fn fixed_group_of_the_second_dungeon_comes_back_after_its_wait_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some(mut door) = second_dungeon_door("respawn", &[50, 1]) else { return };
    let clock = door.clock.clone();
    let before = group_members(&door.group[1].0.seen);
    assert_eq!(before.iter().map(|g| g.1).collect::<Vec<_>>(), [270], "the group of room 2073 stands on its cell");
    let (fighter, watcher) = door.group.split_at_mut(1);
    let (game, id) = &mut fighter[0];
    let (landed, _, outcome) =
        fight_group(game, &real_grid(&pack, 2073), *id, 409, 270, 2074, Duration::from_secs(120));
    assert!(outcome.ended && outcome.alive && outcome.foes_down, "the character wins room 2073");
    assert_eq!(landed, Some(409));
    let (watching, watcher_id) = &mut watcher[0];
    std::thread::sleep(Duration::from_millis(1300));
    read_content(watching, *watcher_id).expect("my cell");
    assert!(
        group_members(&watching.seen).is_empty(),
        "the group is beaten and gone: {:?}",
        group_members(&watching.seen)
    );

    clock.advance(20_000);
    std::thread::sleep(Duration::from_millis(1300));
    read_content(watching, *watcher_id).expect("my cell");
    assert!(group_members(&watching.seen).is_empty(), "20 s into its 30 s wait the group is still away");

    clock.advance(15_000);
    std::thread::sleep(Duration::from_millis(1300));
    read_content(watching, *watcher_id).expect("my cell");
    let back = group_members(&watching.seen);
    assert_eq!(
        back.iter().map(|g| g.1).collect::<Vec<_>>(),
        [270],
        "35 s later the group is back on its cell: {back:?}"
    );
    let _ = std::fs::remove_dir_all(&door.dir);
}

/// A session on the real server state with a level 1 character standing on `place` (the map of a real group), the
/// map content read. Returns the connection, the character, the real grid of the map, the groups on it and the folder,
/// or None without the pack.
fn real_session_at(
    name: &str,
    place: (u32, i32),
) -> Option<(Connection, CharacterId, retro_game::grid::Grid, Vec<GroupOnMap>, std::path::PathBuf)> {
    let players = store::Players {
        characters: vec![real_character(1, ACCOUNT, NAME, 1, place, 500)],
        ..store::Players::default()
    };
    let (login_address, game_port, _store, dir) =
        real_server(name, players, &format!("{ACCOUNT}:{PASSWORD}:Tester\n"), |_| {})?;
    let (mut game, list) = open_game(&login_address, game_port);
    let id = list[0].id;
    select(&mut game, id);
    assert_eq!(enter_map(&mut game, id), (place.0, Some(place.1)));
    let grid = real_grid(&real_pack()?, place.0);
    let groups = group_members(&game.seen);
    Some((game, id, grid, groups, dir))
}

/// A walk over the wire: the request, the answer the server gives to this connection (the path it accepts, which ends
/// where the server stops the walk) and the end of the walk (`GKK`). Returns the cell the accepted path ends on.
fn walk_notice(game: &mut Connection, grid: &retro_game::grid::Grid, id: CharacterId, from: i32, cells: &[i32]) -> i32 {
    game.send(&[C::RequestMove(compress(grid, from, cells, false).expect("a path"))]).unwrap();
    let moved = game.wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == id.0)).unwrap();
    let S::Movement { action, path, .. } = moved else { unreachable!("{moved:?}") };
    game.send(&[C::ActionFinished(action)]).unwrap();
    i32::from(path.destination().expect("a destination").0)
}

/// True when the character is still on its map after the end of a walk: the content of the map is asked for, and the
/// answer says no fight was joined in the meantime (a fight would have been answered `GJK` before it).
fn still_on_map(game: &mut Connection, id: CharacterId) -> Option<i32> {
    let cell = read_content(game, id);
    (!game.seen.iter().any(|m| matches!(m, S::FightJoined(_)))).then_some(cell).flatten()
}

/// Aggression of monster groups on a real Astrub map (spec 41 §4q): the group of map 7520 on cell 268 holds monsters
/// with an aggression distance of 1, so a walk that passes within one cell of it stops there and the fight starts, with
/// no click on the group; a walk that stays two cells away from it is left alone.
#[test]
fn an_aggressive_group_of_astrub_stops_a_walk_within_its_reach_and_attacks_over_sockets() {
    const MAP: u32 = 7520;
    const GROUP: i32 = 268;
    let Some(pack) = real_pack() else { return };
    let grid = real_grid(&pack, MAP);
    let ring = |d: i32| -> Vec<i32> {
        (0..grid.count() as i32).filter(|&c| grid.walkable(c, false) && grid.distance(c, GROUP) == d).collect()
    };
    let avoid: std::collections::HashSet<i32> = [GROUP].into();
    let path = |from: i32, to: i32| {
        find_path(&grid, from, to, &PathOptions { occupied: avoid.clone(), ..PathOptions::default() })
    };
    // a first walk from `start` to `calm` that never comes within one cell of the group, then a second one from `calm` to
    // `far` whose first cell within one of the group is in the middle of a straight stretch (not where the path turns)
    let mut found = None;
    'search: for &calm in &ring(2) {
        for far in ring(3).into_iter().chain(ring(4)) {
            let Some(second) = path(calm, far) else { continue };
            let Some(at) = second.iter().position(|&c| grid.distance(c, GROUP) <= 1) else { continue };
            let Some(compressed) = compress(&grid, calm, &second, false) else { continue };
            let turns: Vec<i32> = compressed.0.iter().map(|s| i32::from(s.cell.0)).collect();
            if at + 1 == second.len() || turns.contains(&second[at]) {
                continue;
            }
            for &start in &ring(4) {
                if let Some(first) = path(start, calm) {
                    if first.iter().all(|&c| grid.distance(c, GROUP) >= 2) && !first.is_empty() {
                        found = Some((start, calm, far, second.clone(), at));
                        break 'search;
                    }
                }
            }
        }
    }
    let (start, calm, far, second, at) = found.expect("a calm walk and a walk that crosses the reach of the group");
    let Some((mut game, id, grid, groups, dir)) = real_session_at("aggro", (MAP, start)) else { return };
    assert!(groups.iter().any(|(_, cell, _)| *cell == GROUP), "the fixed group stands on cell {GROUP}: {groups:?}");

    // the calm walk: two cells from the group, nobody attacks
    let first = path(start, calm).unwrap();
    assert_eq!(walk_notice(&mut game, &grid, id, start, &first), calm);
    assert_eq!(still_on_map(&mut game, id), Some(calm), "two cells away the group lets the character be");

    // the walk that crosses the reach: the answer ends on the first cell within one of the group, not on `far`
    let stop = walk_notice(&mut game, &grid, id, calm, &second);
    assert_eq!(stop, second[at], "the walk stops where the group reaches it, not on {far}");
    assert_eq!(grid.distance(stop, GROUP), 1);
    game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).expect("the group attacks");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The negative case on a real map: map 7524 has a fixed group on cell 343 of monsters with no aggression distance, so a
/// walk that ends next to it, and a walk that passes by it, are left alone; only a walk that ends on the group's own
/// cell starts the fight.
#[test]
fn a_group_without_aggression_distance_attacks_only_a_walk_onto_its_cell_over_sockets() {
    const MAP: u32 = 7524;
    const GROUP: i32 = 343;
    let Some(pack) = real_pack() else { return };
    let grid = real_grid(&pack, MAP);
    let next_to: Vec<i32> =
        (0..grid.count() as i32).filter(|&c| grid.walkable(c, false) && grid.distance(c, GROUP) == 1).collect();
    let avoid: std::collections::HashSet<i32> = [GROUP].into();
    let path = |from: i32, to: i32| {
        find_path(&grid, from, to, &PathOptions { occupied: avoid.clone(), ..PathOptions::default() })
    };
    let (start, beside, via) = (0..grid.count() as i32)
        .filter(|&c| grid.walkable(c, false) && grid.distance(c, GROUP) >= 4)
        .find_map(|start| {
            let beside = next_to.iter().copied().find(|&b| path(start, b).is_some_and(|p| !p.is_empty()))?;
            Some((start, beside, path(start, beside)?))
        })
        .expect("a walk to a cell next to the group");
    let Some((mut game, id, grid, groups, dir)) = real_session_at("calm", (MAP, start)) else { return };
    assert!(groups.iter().any(|(_, cell, _)| *cell == GROUP), "the fixed group stands on cell {GROUP}: {groups:?}");
    assert_eq!(walk_notice(&mut game, &grid, id, start, &via), beside);
    assert_eq!(still_on_map(&mut game, id), Some(beside), "next to a group with no reach nothing happens");
    // now onto the cell of the group: the fight starts
    let onto = find_path(&grid, beside, GROUP, &PathOptions::default()).expect("the cell of the group");
    assert_eq!(walk_notice(&mut game, &grid, id, beside, &onto), GROUP);
    game.wait_for("GJK", TIMEOUT, |m| matches!(m, S::FightJoined(_))).expect("the walk onto the group fights it");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 10 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `saidas.txt`): NPC 463 on 7546 shows the real
/// question 1903 (the table condition `QE!=10` holds for a character who never had the quest, T217); the answer 1648 opens
/// 1905, whose answer 1641 has the dialog action `M10`: it starts the quest (054). Step 26 takes item 6788 to each of the
/// NPCs 464 (7573), 482 (7511), 467 (7548) and 453 (7550) and asks one talk to 463 (1000 XP); step 28 asks a talk to 463
/// and a generic objective (2000 XP, 500 kamas); step 29 takes item 6787 to 463 (2000 XP, 250 kamas); step 30 takes
/// another 6788 to 477 (7551) and asks the last talk to 463 (5000 XP), which ends the quest (056). Stand-ins: the generic
/// objective 59 has only a free text, so a rule confirms it at the talk to 463; the deliveries and the talks that move a
/// step on are rules of the NPCs (no script of the pack reads them); the items are in the bag. The map changes are real,
/// over the real grids.
#[test]
fn character_plays_quest_10_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let scripts = "464|todo:10:53|0|bring:10;ask:1930;else;ask:1930\n467|todo:10:54|0|bring:10;ask:1856;else;ask:1856\n\
                   482|todo:10:55|0|bring:10;ask:2163;else;ask:2163\n453|todo:10:56|0|bring:10;ask:1879;else;ask:1879\n\
                   477|todo:10:61|0|bring:10;ask:1852;else;ask:1852\n463|step:10:26|0|obj:10:63;ask:1906\n\
                   463|step:10:28|0|obj:10:59;obj:10:62;ask:1906\n463|step:10:29|0|bring:10;obj:10:267;ask:1906;else;ask:1906\n\
                   463|step:10:30|0|obj:10:64;ask:1906\n";
    let Some((mut game, id, _, dir)) = real_astrub_session("quest10", &[], 20, |game| {
        set_rules(game, scripts);
        fill_bag(game, &[(6788, 5), (6787, 1)]);
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7546]);
    let giver = real_actor(7546, 463);

    // the table starts the quest by the real answers 1648 and 1641
    game.seen.clear();
    start_by_answers_to(&mut game, giver, &[(1903, 1648), (1905, 1641)]);
    let text = quest_steps_text(&mut game, 10);
    assert!(text.starts_with("10;0;0|26|53,0;54,0;55,0;56,0;63,0|"), "10 starts on step 26: {text}");

    // the four deliveries of step 26 (the talk to 463 comes last)
    let mut from = 7546;
    for (map, model, question) in [(7573, 464, 1930), (7511, 482, 2163), (7548, 467, 1856), (7550, 453, 1879)] {
        cell = walk_real_maps(&mut game, &pack, id, from, cell, &[map]);
        from = map;
        let seen = listen_at(&mut game, map, model, question);
        assert_notices(&seen, &[("022", "1~6788"), ("055", "10")]);
    }
    cell = walk_real_maps(&mut game, &pack, id, from, cell, &[7546]);
    let seen = listen_at(&mut game, 7546, 463, 1906);
    assert_notices(&seen, &[("055", "10"), ("08", "1000")]);
    let text = quest_steps_text(&mut game, 10);
    assert!(text.starts_with("10;0;0|28|59,0;62,1|"), "step 28 is open: {text}");

    // step 28: the generic objective is confirmed by the rule, the talk is the real one
    let seen = listen_at(&mut game, 7546, 463, 1906);
    assert_notices(&seen, &[("055", "10"), ("08", "2000"), ("045", "500")]);
    let text = quest_steps_text(&mut game, 10);
    assert!(text.starts_with("10;0;0|29|60,0;267,1|"), "step 29 is open: {text}");

    // step 29: item 6787 for 463
    let seen = listen_at(&mut game, 7546, 463, 1906);
    assert_notices(&seen, &[("022", "1~6787"), ("055", "10"), ("08", "2000"), ("045", "250")]);
    let text = quest_steps_text(&mut game, 10);
    assert!(text.starts_with("10;0;0|30|61,0;64,1|"), "step 30 is open: {text}");

    // step 30: the talk to 463 was marked with step 29, so the last 6788 for 477 pays 5000 XP and ends the quest (056)
    let _ = walk_real_maps(&mut game, &pack, id, 7546, cell, &[7551]);
    let seen = listen_at(&mut game, 7551, 477, 1852);
    assert_notices(&seen, &[("022", "1~6788"), ("055", "10"), ("056", "10"), ("08", "5000")]);
    assert!(text_finished(&mut game, 10), "10 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 13 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `grupos-fixos.txt`, `saidas.txt`): NPC 468 on 7391
/// shows the real question 1895 (the table condition `QE!=13` holds for a character who never had the quest, T217); the
/// answer 1642 has the dialog action `M13` and starts it (054). Step 34 asks a generic objective (750 XP); step 35 a talk to
/// 468 (3000 XP); step 36 the lair of the creature, the map 7323 of its fixed group (stand-in table, 3000 XP); step 37 takes
/// item 6862 to 497 (7545) and a last talk to 468 (9000 XP, 2500 kamas) and ends the quest (056). Stand-ins: the generic
/// objective 65 has only a free text, so a rule confirms it at the first talk after the start (that talk also marks the talk of step 35, and the rule of
/// that step moves it on); the delivery is a rule of the NPC 497 (no script of the pack reads them); the item is in the bag (the
/// pack drops it from the monster of the lair). The map changes are real, over the real grids.
#[test]
fn character_plays_quest_13_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let scripts = "468|step:13:34|0|obj:13:65;ask:2289\n468|step:13:35|0|obj:13:66;ask:2289\n\
                   468|step:13:37|0|obj:13:69;ask:2289\n497|todo:13:68|0|bring:13;ask:2221;else;ask:2221\n";
    let Some((mut game, id, _, dir)) = real_astrub_session("quest13", &[], 20, |game| {
        set_rules(game, scripts);
        fill_bag(game, &[(6862, 1)]);
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7391]);
    let giver = real_actor(7391, 468);

    // the table starts the quest by the real answer 1642
    game.seen.clear();
    start_by_answers_to(&mut game, giver, &[(1895, 1642)]);
    let text = quest_steps_text(&mut game, 13);
    assert!(text.starts_with("13;0;0|34|65,0|"), "13 starts on step 34: {text}");

    // steps 34 and 35: one talk confirms the generic objective (750 XP) and, as the quest moves to step 35, marks its talk (3000 XP)
    let seen = listen_at(&mut game, 7391, 468, 2289);
    assert_notices(&seen, &[("055", "13"), ("08", "750"), ("08", "3000")]);
    let text = quest_steps_text(&mut game, 13);
    assert!(text.starts_with("13;0;0|36|67,0|"), "step 36 is open: {text}");

    // step 36: the lair marks the objective on arrival
    game.seen.clear();
    cell = walk_real_maps(&mut game, &pack, id, 7391, cell, &[7323]);
    assert_notices(&game.seen.clone(), &[("055", "13"), ("08", "3000")]);
    let text = quest_steps_text(&mut game, 13);
    assert!(text.starts_with("13;0;0|37|68,0;69,0|"), "step 37 is open: {text}");

    // step 37: the item for 497, then the last talk to 468 ends the quest
    cell = walk_real_maps(&mut game, &pack, id, 7323, cell, &[7545]);
    let seen = listen_at(&mut game, 7545, 497, 2221);
    assert_notices(&seen, &[("022", "1~6862"), ("055", "13")]);
    let _ = walk_real_maps(&mut game, &pack, id, 7545, cell, &[7391]);
    let seen = listen_at(&mut game, 7391, 468, 2289);
    assert_notices(&seen, &[("055", "13"), ("056", "13"), ("08", "9000"), ("045", "2500")]);
    assert!(text_finished(&mut game, 13), "13 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 24 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `saidas.txt`): NPC 454 on 7553 shows the real
/// question 1885, whose answers 1638 and 1639 (`M24`) start the quest (054). Step 70 asks a talk to 455 (7555) and two of
/// item 6818 for 454 (1500 XP, 500 kamas); step 71 asks three paths by text only (127 the forest of Astrub, 128 the mines,
/// 129 the maps southeast of the city) and a talk to 454, which the talk of step 70 marks at once (1500 XP, 250 kamas); step 72 asks the chest (132, the next mine map) and the defeat of one monster 470 (4000 XP); step 150 asks the last talk to 454 (5000 XP and the item 1519),
/// which ends the quest (056). Stand-ins (spec 41 section 26): the three paths and the chest are maps of the sub-areas
/// that fit their texts; the delivery is a rule of NPC 454; the items 6818 are in the bag; the monster 470 is in no group of
/// the pack, so a group written here (one 470) stands on the mine 7486. The map changes are real, over the real grids.
#[test]
fn character_plays_quest_24_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let mut clock = None;
    let Some((mut game, id, _, dir)) = real_astrub_session("quest24", &[], 120, |game| {
        clock = Some(game.clock.clone());
        set_rules(game, "454|todo:24:126|0|bring:24;ask:1887;else;ask:1887\n");
        fill_bag(game, &[(6818, 2)]);
        monsters_with_groups(game, "7486:1:1:-1:1:470,1\n", "", &[]);
    }) else {
        return;
    };
    use_spell_141();
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7553]);
    let giver = real_actor(7553, 454);

    // the real answers 1638 and 1639 start the quest (054); the talk to 455 and the delivery to 454 close step 70
    game.seen.clear();
    start_by_answers_to(&mut game, giver, &[(1885, 1638), (1886, 1639)]);
    let text = quest_steps_text(&mut game, 24);
    assert!(text.starts_with("24;0;0|70|125,0;126,0|"), "24 starts on step 70: {text}");
    cell = walk_real_maps(&mut game, &pack, id, 7553, cell, &[7555]);
    let _ = listen_at(&mut game, 7555, 455, 1888);
    cell = walk_real_maps(&mut game, &pack, id, 7555, cell, &[7553]);
    let seen = listen_at(&mut game, 7553, 454, 1887);
    assert_notices(&seen, &[("022", "2~6818"), ("055", "24"), ("08", "1500"), ("045", "500")]);
    let text = quest_steps_text(&mut game, 24);
    assert!(text.starts_with("24;0;0|71|127,0;128,0;129,0;131,1|"), "step 71 is open, its talk marked at once: {text}");

    // step 71: the forest, the maps southeast and the mines; the last path pays the step and opens step 72
    let mut at = 7553;
    for to in [7359, 7432] {
        cell = walk_real_maps(&mut game, &pack, id, at, cell, &[to]);
        at = to;
    }
    let text = quest_steps_text(&mut game, 24);
    assert!(text.starts_with("24;0;0|71|127,1;128,0;129,1;131,1|"), "the forest and the southeast are found: {text}");
    game.seen.clear();
    cell = walk_real_maps(&mut game, &pack, id, at, cell, &[7470]);
    assert_notices(&game.seen.clone(), &[("055", "24"), ("08", "1500"), ("045", "250")]);
    let text = quest_steps_text(&mut game, 24);
    assert!(text.starts_with("24;0;0|72|132,0;259,0|"), "step 72 is open: {text}");

    // step 72: the next mine map (the chest) holds the group of one 470
    let arrival = walk_real_maps(&mut game, &pack, id, 7470, cell, &[7486]);
    let (_, group_cell, members) = group_members(&game.seen)
        .into_iter()
        .find(|(_, _, m)| m.iter().any(|(x, _)| *x == 470))
        .unwrap_or_else(|| panic!("the group of a 470 on 7486: {:?}", group_members(&game.seen)));
    let (landed, _, outcome) =
        fight_group(&mut game, &real_grid(&pack, 7486), id, arrival, group_cell, 7486, Duration::from_secs(120));
    assert!(outcome.ended && outcome.alive && outcome.foes_down, "the group {members:?} is beaten");
    cell = landed.expect("my cell");
    rest(&mut game, clock.as_ref().expect("the clock handle"));
    assert_notices(&game.seen.clone(), &[("055", "24"), ("08", "4000")]);
    let text = quest_steps_text(&mut game, 24);
    assert!(text.starts_with("24;0;0|150|317,0|"), "step 150 is open: {text}");

    // step 150: the last talk to 454 pays 5000 XP and ends the quest
    let _ = walk_real_maps(&mut game, &pack, id, 7486, cell, &[7553]);
    let seen = listen_at(&mut game, 7553, 454, 1887);
    assert_notices(&seen, &[("055", "24"), ("056", "24"), ("08", "5000")]);
    assert!(text_finished(&mut game, 24), "24 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 4 over real sockets (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `saidas.txt`): NPC 457 on 7462 shows the real
/// question 1842, whose answers 1602 and 1724 (`M4`) start the quest (054). Step 6 takes item 6765 to 457 (1220 XP); step 7
/// asks the generic objective 35 (1220 XP); step 8 asks the four maps 36, 37, 38 and 40 and the generic objective 41 (1500 XP);
/// step 9 asks the generic objective 39 (3060 XP) and ends the quest (056). Stand-ins (spec 41 section 26): the delivery is a
/// rule of NPC 457; objective 35 is the dialog with 502, 41 the dialog with 457 and 39 the dialog with 464; the four maps
/// are 7410, 7412, 7395 and the zaap map 7411, which the character leaves and enters again; item 6765 is in the bag. The map
/// changes are real, over the real grids.
#[test]
fn character_plays_quest_4_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let Some((mut game, id, _, dir)) = real_astrub_session("quest4", &[], 20, |game| {
        set_rules(game, "457|todo:4:34|0|bring:4;ask:1842;else;ask:1842\n");
        fill_bag(game, &[(6765, 1)]);
    }) else {
        return;
    };
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7462]);
    game.seen.clear();
    start_by_answers_to(&mut game, real_actor(7462, 457), &[(1842, 1602), (1843, 1724)]);
    let text = quest_steps_text(&mut game, 4);
    assert!(text.starts_with("4;0;0|6|34,0|"), "4 starts on step 6: {text}");

    // step 6: the delivery; step 7: the dialog with 502
    let seen = listen_at(&mut game, 7462, 457, 1842);
    assert_notices(&seen, &[("022", "1~6765"), ("055", "4"), ("08", "1220")]);
    let text = quest_steps_text(&mut game, 4);
    assert!(text.starts_with("4;0;0|7|35,0|"), "step 7 is open: {text}");
    cell = walk_real_maps(&mut game, &pack, id, 7462, cell, &[7529]);
    let seen = listen_at(&mut game, 7529, 502, 2168);
    assert_notices(&seen, &[("055", "4"), ("08", "1220")]);
    let text = quest_steps_text(&mut game, 4);
    assert!(text.starts_with("4;0;0|8|36,0;37,0;38,0;40,0;41,0|"), "step 8 is open: {text}");

    // step 8: the four maps, then the dialog with 457
    let mut at = 7529;
    for to in [7410, 7411, 7412, 7411, 7395, 7411] {
        cell = walk_real_maps(&mut game, &pack, id, at, cell, &[to]);
        at = to;
    }
    let text = quest_steps_text(&mut game, 4);
    assert!(text.starts_with("4;0;0|8|36,1;37,1;38,1;40,1;41,0|"), "the four maps are found: {text}");
    cell = walk_real_maps(&mut game, &pack, id, at, cell, &[7462]);
    let seen = listen_at(&mut game, 7462, 457, 1842);
    assert_notices(&seen, &[("055", "4"), ("08", "1500")]);
    let text = quest_steps_text(&mut game, 4);
    assert!(text.starts_with("4;0;0|9|39,0|"), "step 9 is open: {text}");

    // step 9: the dialog with 464 ends the quest
    let _ = walk_real_maps(&mut game, &pack, id, 7462, cell, &[7573]);
    let seen = listen_at(&mut game, 7573, 464, 1930);
    assert_notices(&seen, &[("055", "4"), ("056", "4"), ("08", "3060")]);
    assert!(text_finished(&mut game, 4), "4 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quest 3 over real sockets, from the start to the end (`missoes.txt`, `dialogos.txt`, `npcs.txt`, `saidas.txt`): NPC 449 on
/// 7396 shows the real question 1841, whose answer 1637 (`M3`) starts the quest (054). Step 2 asks the house of 449 (the
/// objective 2, arrival on 7396), the generic objective 32 and a talk to 449 (3000 XP); step 3 takes item 306 to 449 (6000
/// XP); step 4 asks the fields of Astrub (three objectives met by one arrival) and a talk to 449 (6500 XP, 500 kamas), which
/// opens step 5. Step 5 asks a talk to NPC 488, the area 3 (the prison, 24 real map changes away) and item 6864 for 449
/// (12500 XP); step 32 asks the generic objectives 148 and 315, a talk to 449 and the defeat of one monster 482 (15000 XP,
/// 2500 kamas), which ends the quest (056). Stand-ins (spec 41 section 26 and spec 50, T245): the objective 32 is the dialog
/// with 449, 2 the map of 449 and the three of step 4 the maps of sub-area 98; 148 and 315 are the dialog with 449; NPC 488
/// stands on 2060 (field of the walk to the prison) with a question of no answer; the monster 482 is in no group of the
/// pack and stands alone on 7402; the delivery is a rule of NPC 449; items 306 and 6864 are in the bag. The map changes
/// are real, over the real grids.
#[test]
fn character_plays_quest_3_to_the_end_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let mut clock = None;
    let Some((mut game, id, _, dir)) = real_astrub_session("quest3-end", &[], 120, |game| {
        clock = Some(game.clock.clone());
        set_rules(
            game,
            "449|todo:3:3|0|bring:3;ask:1881;else;ask:1881\n449|todo:3:288|0|bring:3;ask:1881;else;ask:1881\n",
        );
        fill_bag(game, &[(306, 1), (6864, 1)]);
    }) else {
        return;
    };
    use_spell_141();
    let mut cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7396]);
    game.seen.clear();
    start_by_answers_to(&mut game, real_actor(7396, 449), &[(1841, 1637)]);
    let text = quest_steps_text(&mut game, 3);
    assert!(text.starts_with("3;0;0|2|2,0;32,0;177,0|"), "3 starts on step 2: {text}");

    // step 2: leave and enter the house again (the objective 2), then one talk meets 32 and 177
    cell = walk_real_maps(&mut game, &pack, id, 7396, cell, &[7395, 7396]);
    let seen = listen_at(&mut game, 7396, 449, 1881);
    assert_notices(&seen, &[("055", "3"), ("08", "3000")]);
    let text = quest_steps_text(&mut game, 3);
    assert!(text.starts_with("3;0;0|3|3,0|"), "step 3 is open: {text}");

    // step 3: the delivery; the talk of step 4 is marked at once
    let seen = listen_at(&mut game, 7396, 449, 1881);
    assert_notices(&seen, &[("022", "1~306"), ("055", "3"), ("08", "6000")]);
    let text = quest_steps_text(&mut game, 3);
    assert!(text.starts_with("3;0;0|4|287,0;178,0;286,0;179,1|"), "step 4 is open: {text}");

    // step 4: one map of the fields of Astrub meets the three objectives and moves the quest to step 5
    cell = walk_real_maps(&mut game, &pack, id, 7396, cell, &[7402]);
    let text = quest_steps_text(&mut game, 3);
    assert!(text.starts_with("3;0;0|5|26,0;284,0;288,0|"), "step 5 waits for 488, the area and 449: {text}");

    // step 5: the talk to 488 on 2060 (stand-in), the walk to the prison (the area) and the delivery to 449
    cell = walk_real_maps(&mut game, &pack, id, 7402, cell, &[2060]);
    game.seen.clear();
    listen(&mut game, -1, 90488);
    let text = quest_steps_text(&mut game, 3);
    assert!(text.starts_with("3;0;0|5|26,1;284,0;288,0|"), "the talk to 488 is met: {text}");
    cell = walk_real_maps(&mut game, &pack, id, 2060, cell, &Q3_TO_PRISON[5..]);
    cell = walk_real_maps(&mut game, &pack, id, 1042, cell, &[1048]);
    let text = quest_steps_text(&mut game, 3);
    assert!(text.starts_with("3;0;0|5|26,1;284,1;288,0|"), "the area is met: {text}");
    cell = walk_real_maps(&mut game, &pack, id, 1048, cell, &[7396]);
    let seen = listen_at(&mut game, 7396, 449, 1881);
    assert_notices(&seen, &[("022", "1~6864"), ("055", "3"), ("08", "12500")]);
    let text = quest_steps_text(&mut game, 3);
    assert!(text.starts_with("3;0;0|32|148,1;315,1;304,0;314,1|"), "step 32 waits for the defeat: {text}");
    assert!(!text_finished(&mut game, 3), "3 goes on to step 32");

    // step 32: the monster 482 stands alone on 7402; beating it pays the step and ends the quest
    let arrival = walk_real_maps(&mut game, &pack, id, 7396, cell, &[7402]);
    let (_, group_cell, members) = group_members(&game.seen)
        .into_iter()
        .find(|(_, _, m)| m.iter().any(|(x, _)| *x == 482))
        .unwrap_or_else(|| panic!("the group of a 482 on 7402: {:?}", group_members(&game.seen)));
    assert_eq!(members.iter().map(|m| m.0).collect::<Vec<_>>(), vec![482], "the monster 482 stands alone");
    let (_, _, outcome) =
        fight_group(&mut game, &real_grid(&pack, 7402), id, arrival, group_cell, 7402, Duration::from_secs(120));
    assert!(outcome.ended && outcome.alive && outcome.foes_down, "the group {members:?} is beaten");
    rest(&mut game, clock.as_ref().expect("the clock handle"));
    assert_notices(&game.seen.clone(), &[("055", "3"), ("056", "3"), ("08", "15000"), ("045", "2500")]);
    assert!(text_finished(&mut game, 3), "3 is finished");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The damage of the reference formula for one jet, written from its code (the float arithmetic of the game, strength and
/// the like read as the sheet shows them, no bonus damage, no armour): `jet * (100 + stat) / 100`, less the percent of the
/// target's resistance cut to a whole number, nothing below 1, cut to a whole number again.
fn reference_damage(jet: i32, stat: i64, resistance_percent: i64) -> i32 {
    let stat = stat.max(0) as f32;
    let raw = jet as f32 * ((100.0 + stat) / 100.0);
    let cut = ((raw / 100.0_f32) * resistance_percent as f32) as i32;
    let left = raw - cut as f32;
    if left < 1.0 {
        0
    } else {
        left as i32
    }
}

/// The experience of the reference for a character that fights alone (`getXp`): `(1 + wisdom / 100) * (0.5 + 0.6) * ratio *
/// group experience / 1`, the wisdom being half the level plus the wisdom stat, the ratio 1 under a spread of 3 between the sums of
/// the levels and its inverse above, cut to a whole number. The percent of the challenges won is divided by 100 in whole
/// numbers by the game, so one challenge of less than 100 adds nothing (the fight of the test has at most one).
fn reference_xp(level: u32, wisdom: i64, foes_levels: u32, group_xp: u64) -> i64 {
    reference_xp_with(level, wisdom, foes_levels, group_xp, 1)
}

/// `reference_xp` with the whole-number factor `1 + challenge / 100` the game multiplies by.
fn reference_xp_with(level: u32, wisdom: i64, foes_levels: u32, group_xp: u64, challenge_factor: i64) -> i64 {
    let sage = f64::from(level) * 0.5 + wisdom as f64;
    let (high, low) = (foes_levels.max(level), foes_levels.min(level));
    let spread = f64::from(high) / f64::from(low);
    let ratio = if spread < 3.0 { 1.0 } else { 1.0 / spread };
    ((1.0 + sage / 100.0) * challenge_factor as f64 * (0.5 + 0.6) * ratio * (group_xp as f64)) as i64
}

/// The initiative of the reference (`getInitiative`) of a character of a class other than the one with the double life
/// divisor: the maximum life less 55 over 4 (whole), plus the equipment and the four characteristics, times the share of the
/// life left.
fn reference_initiative(life: i64, max_life: i64, characteristics: i64) -> i64 {
    let coef = ((max_life - 55) / 4 + characteristics) as f64;
    ((coef * ((life - 55) as f64 / (max_life - 55) as f64)) as i64).max(0)
}

/// A cast seen in the fight: spell, level, critical, and the (target, life change) pairs.
type Cast = (u32, u8, bool, Vec<(i64, i64)>);

/// S6, damage, initiative, experience and drops against the reference (T307): a character built as a player builds one
/// (wisdom bought first) beats a real group of 7410 over sockets. Every damage line of every cast of the character (the
/// critical casts left out) must be a number the reference formula gives for one of the jets of its line, with the strength,
/// chance, intelligence or agility of the sheet and the resistance of the sheet of the monster hit; the initiative of the
/// sheet is the reference's; the experience of the end of the fight is the reference's, from the sheets and the rewards of the
/// monsters; and every item won is a drop of a monster of the group whose ceil is within the prospecting of the sheet.
#[test]
fn fight_numbers_match_the_reference_formulas_over_sockets() {
    use retro_protocol::fight::FightAction as A;
    let Some(pack) = real_pack() else { return };
    WISDOM_POINTS.set(20);
    let Some((mut game, id, _store, dir)) = real_leveled_session("formulas", GRIND_LEVEL, |_| {}) else { return };
    let (tx, rx) = std::sync::mpsc::channel();
    game.tap = Some(tx);
    let level_of: BTreeMap<(u32, u8), u32> = pack_file("monstros-fichas.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            Some(((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?), f.get(2)?.parse().ok()?))
        })
        .collect();
    walk(&mut game, &real_grid(&pack, 7411), id, 262, 22);
    assert_eq!(arrive(&mut game, id, 7410), Some(458));
    let grid = real_grid(&pack, 7410);
    let (_, group_cell, members) = group_members(&game.seen)
        .into_iter()
        .min_by_key(|(_, _, m)| m.iter().map(|k| level_of.get(k).copied().unwrap_or(99)).sum::<u32>())
        .expect("a real group on 7410");
    let traits: Vec<i64> = TRAITS.get().to_vec();
    let (_, _, outcome) = fight_group(&mut game, &grid, id, 458, group_cell, 7410, Duration::from_secs(90));
    assert!(outcome.ended && outcome.alive && outcome.foes_down, "the group {members:?} is beaten");

    // what the tap saw: the monsters, the casts of the character and the life each one took
    let mut models: BTreeMap<i64, (u32, u8)> = BTreeMap::new();
    let mut casts: Vec<Cast> = Vec::new();
    let mut sheet = None;
    let mut end = None;
    while let Ok(m) = rx.try_recv() {
        note_monsters(&m, &mut models);
        match &m {
            S::Stats(s) => sheet = Some(s.clone()),
            S::FightEnded { raw, .. } => end = Some(read_fight_end(raw).unwrap()),
            S::GameAction { kind, fields, .. } => match A::read(*kind, fields) {
                Some(A::SpellCast { caster, spell, level, critical, .. }) if caster == id.0 => {
                    casts.push((spell, level, critical, Vec::new()))
                }
                Some(A::SpellCast { .. }) => casts.push((0, 0, true, Vec::new())),
                Some(A::Life { source, target, delta }) if source == id.0 && delta < 0 => {
                    if let Some(last) = casts.last_mut() {
                        last.3.push((target, -delta));
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    if std::env::var_os("FORMULAS_LOG").is_some() {
        eprintln!("FORMULAS traits {traits:?} casts {casts:?} models {models:?}");
    }
    let spells = pack_file("feiticos.txt");
    let (mut checked, mut critical, mut killing) = (0, 0, 0);
    // the hit that kills a monster shows the life it had left, which is below the jet: the last cast on each target
    let mut last_cast: BTreeMap<i64, usize> = BTreeMap::new();
    for (index, cast) in casts.iter().enumerate() {
        for hit in &cast.3 {
            last_cast.insert(hit.0, index);
        }
    }
    for (index, (spell, level, is_critical, hits)) in casts.iter().enumerate() {
        if *spell == 0 {
            continue;
        }
        if *is_critical {
            critical += 1;
            continue;
        }
        let line = spells.lines().find(|l| l.starts_with(&format!("{spell}:{level}:"))).expect("the spell line");
        let lines: Vec<(i64, i32, i32)> = line
            .splitn(7, ':')
            .nth(6)
            .unwrap()
            .split('|')
            .filter_map(|e| {
                let p: Vec<i64> = e.split(',').filter_map(|x| x.parse().ok()).collect();
                (p.len() >= 3 && (96..=100).contains(&p[0])).then(|| (p[0], p[1] as i32, p[2] as i32))
            })
            .collect();
        let mut targets: Vec<i64> = hits.iter().map(|h| h.0).collect();
        targets.dedup();
        for target in targets {
            let taken: Vec<i64> = hits.iter().filter(|h| h.0 == target).map(|h| h.1).collect();
            assert_eq!(taken.len(), lines.len(), "one hit per damage line of {spell}:{level} on {target}: {taken:?}");
            let resistances = foe_resistances(models.get(&target).copied());
            for (&(effect, low, high), &got) in lines.iter().zip(&taken) {
                // strength for neutral and earth, chance for water, intelligence for fire, agility for air
                let (stat, resistance) = match effect {
                    100 => (traits[0], resistances[0]),
                    97 => (traits[0], resistances[1]),
                    99 => (traits[5], resistances[2]),
                    96 => (traits[3], resistances[3]),
                    _ => (traits[4], resistances[4]),
                };
                let allowed: Vec<i32> = (low..=high).map(|j| reference_damage(j, stat, resistance)).collect();
                if last_cast.get(&target) == Some(&index) && (got as i32) < *allowed.iter().min().unwrap() {
                    killing += 1;
                    continue;
                }
                assert!(
                    allowed.contains(&(got as i32)),
                    "spell {spell}:{level} effect {effect} took {got} from {:?}; the reference gives {allowed:?} (stat {stat}, resistance {resistance})",
                    models.get(&target)
                );
                checked += 1;
            }
        }
    }
    eprintln!(
        "FORMULAS damage lines checked {checked}, critical casts left out {critical}, killing hits left out {killing}"
    );
    assert!(checked >= 3, "the fight has damage lines to check: {casts:?}");

    // the initiative of the sheet
    let sheet = sheet.expect("a sheet after the fight");
    let (life, max_life) = sheet.life().expect("life");
    let characteristics = traits[0] + traits[3] + traits[4] + traits[5];
    assert_eq!(
        sheet.initiative(),
        Some(reference_initiative(life, max_life, characteristics)),
        "initiative of life {life}/{max_life} and characteristics {characteristics}"
    );

    // the experience of the fight: the sheets give the levels and the rewards the experience of each monster
    let end = end.expect("the end of the fight");
    let mine = end.entries.iter().find(|e| e.id == id.0).expect("my entry");
    let rewards = pack_file("monstros-recompensas.txt");
    let group_xp: u64 = members
        .iter()
        .map(|(model, grade)| {
            rewards
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{model}:{grade}:")))
                .and_then(|r| r.split(':').next()?.parse::<u64>().ok())
                .expect("the reward of the monster")
        })
        .sum();
    let foes_levels: u32 = members.iter().map(|k| level_of[k]).sum();
    // the challenge of the fight (75 here) is under 100 and adds nothing; one of 150 would double the share
    let plain = reference_xp(GRIND_LEVEL, traits[2], foes_levels, group_xp);
    assert!(
        mine.xp_won == plain || mine.xp_won == reference_xp_with(GRIND_LEVEL, traits[2], foes_levels, group_xp, 2),
        "experience {} of {members:?} (wisdom {}, group {group_xp}); the reference gives {plain}",
        mine.xp_won,
        traits[2]
    );

    // the drops: only what the monsters of the group can drop, with a ceil within the prospecting
    let prospecting = sheet.prospecting().expect("prospecting");
    let drops = pack_file("drops.txt");
    for (model, _) in read_items(&mine.items) {
        let possible = drops.lines().filter(|l| !l.starts_with('#')).any(|l| {
            let f: Vec<&str> = l.split(':').collect();
            let monster: u32 = f.first().and_then(|x| x.parse().ok()).unwrap_or(u32::MAX);
            f.get(1).and_then(|x| x.parse::<u32>().ok()) == Some(model)
                && (monster == 0 || members.iter().any(|(m, _)| *m == monster))
                && f.get(4).and_then(|x| x.parse::<i64>().ok()).is_some_and(|ceil| ceil <= prospecting)
        });
        assert!(possible, "item {model} is a drop of {members:?} within a prospecting of {prospecting}");
    }
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The show objective over real sockets (T307, quest 304, `missoes.txt`): NPC 726 (map 7760, question 2975) asks to be shown
/// the item 9110 (objective 1149, step 526). Stand-in: the pack names no giver, so the rules written here start the quest on
/// the first talk and take the show on the second. The show marks the objective and the step moves on (938), and unlike a
/// delivery the item stays in the bag.
#[test]
fn character_is_shown_an_item_for_quest_304_over_sockets() {
    let Some(pack) = real_pack() else { return };
    let scripts = "726|avail:304|0|quest:304;ask:2975\n726|step:304:526|0|bring:304;ask:2975;else;ask:2975\n";
    let Some((mut game, id, store, dir)) = real_astrub_session("quest304", &[], 5, |game| {
        set_rules(game, scripts);
        fill_bag(game, &[(9110, 1)]);
    }) else {
        return;
    };
    let _ = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7760]);
    let seen = listen_at(&mut game, 7760, 726, 2975);
    assert_notices(&seen, &[("054", "304")]);
    let text = quest_steps_text(&mut game, 304);
    assert!(text.starts_with("304;0;0|526|1149,0|"), "304 asks the show: {text}");
    let seen = listen_at(&mut game, 7760, 726, 2975);
    assert!(!seen.contains(&notice("022", "1~9110")), "nothing is taken by a show: {seen:?}");
    let text = quest_steps_text(&mut game, 304);
    assert!(text.starts_with("304;0;0|938|"), "the show moves the quest to step 938: {text}");
    assert_eq!(store_bag(&store, id).iter().filter(|i| i.model == 9110).map(|i| i.quantity).sum::<u32>(), 1);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The escort objective over real sockets (T307, quest 31, `missoes.txt`): the step 116 asks a generic objective (211) and an escort to the map at 7,-18 (212, map 7460 by the table of positions). A
/// rule starts the quest at NPC 808 (7314, question 3336); from then on the entry of each map shows the escorted NPC (the actor
/// of negative id the session gives it), and the walk over the real exits to 7460 meets the objective, which ends the escort (the generic objective stays open: nothing in the pack meets it).
#[test]
fn character_escorts_an_npc_to_the_map_of_quest_31_over_sockets() {
    use retro_protocol::map::ActorChange;
    let Some(pack) = real_pack() else { return };
    let scripts = "808|avail:31|0|quest:31;ask:3336\n";
    let Some((mut game, id, _, dir)) = real_astrub_session("quest31", &[], 5, |game| set_rules(game, scripts)) else {
        return;
    };
    let cell = walk_real_maps(&mut game, &pack, id, 7411, 262, &[7314]);
    let seen = listen_at(&mut game, 7314, 808, 3336);
    assert_notices(&seen, &[("054", "31")]);
    let text = quest_steps_text(&mut game, 31);
    assert!(text.starts_with("31;0;0|116|"), "31 is open on step 116: {text}");
    // the escorted NPC enters the next map with the character, and again on each map after it
    game.seen.clear();
    let escort = -3_000_000 - id.0;
    let shows = |seen: &[S]| {
        seen.iter().any(|m| {
            matches!(m, S::MapActors(changes)
                if changes.iter().any(|c| matches!(c, ActorChange::Enter(a) if a.id() == Some(escort))))
        })
    };
    let cell = walk_real_maps(&mut game, &pack, id, 7314, cell, &[7329]);
    assert!(shows(&game.seen), "the escort walks in: {:?}", game.seen);
    game.seen.clear();
    let cell = walk_real_maps(&mut game, &pack, id, 7329, cell, &[7331]);
    assert!(shows(&game.seen), "and follows to the next map: {:?}", game.seen);
    game.seen.clear();
    let _ = walk_real_maps(&mut game, &pack, id, 7331, cell, &[7332, 7348, 7381, 7380, 7396, 7412, 7428, 7444, 7460]);
    let text = quest_steps_text(&mut game, 31);
    assert!(text.contains("212,1") && text.contains("211,0"), "the arrival meets only the escort objective: {text}");
    assert!(
        !game.seen.iter().any(|m| matches!(m, S::MapActors(c)
            if c.iter().any(|c| matches!(c, ActorChange::Enter(a) if a.id() == Some(escort))))),
        "the escort is gone on arrival"
    );
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
