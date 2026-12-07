//! Incarnam birth over real sockets: the headless-client logs in, creates a new character of breed 8, selects it and
//! enters the game; the map data it receives and the actor list put it on the birth map and cell of the class
//! (spec 31 section 2: map 10294, cell 309). The pack is synthetic (made here, invented data): the grid of a synthetic
//! map is stored under the number 10294, so only the number and the cell come from the specification.

use game_server::{maps, Shared as GameShared};
use headless_client::{actor_cell, grid_from_pack, login, monster_groups, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::fight::FightState;
use retro_game::pathfinding::{compress, find_path, PathOptions};
use retro_game::synthetic;
use retro_protocol::ids::{BreedId, CellId, CharacterId, Color, Gender, ServerId};
use retro_protocol::server::{CharacterSummary, SelectedCharacter};
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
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

fn options(login_address: &str) -> Options {
    Options {
        login: login_address.into(),
        account: ACCOUNT.into(),
        password: PASSWORD.into(),
        name: NAME.into(),
        timeout: TIMEOUT,
        ..Options::default()
    }
}

/// A new login (a new ticket), then the game connection up to the character list: hello, ticket, version, list.
fn open_game(login_address: &str, game_port: u16) -> (Connection, Vec<CharacterSummary>) {
    let entry: GameEntry = login(&options(login_address), &mut |_| {}).unwrap();
    assert_eq!((entry.host.as_str(), entry.port), ("127.0.0.1", game_port));
    let mut game = Connection::connect(format!("{}:{}", entry.host, entry.port).parse().unwrap(), TIMEOUT).unwrap();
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
    for number in numbers {
        std::fs::copy(&source, maps_dir.join(format!("{number}_{date}.txt"))).unwrap();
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
    // the exit of the synthetic map (its walkable east edge) leads from the birth map to the map of the NPC; the arrival
    // cell is one known to be walkable on the same synthetic grid
    let (exit_cell, _) = synthetic::maps().remove(0).exits.into_iter().next().expect("an exit");
    let exits = BTreeMap::from([((BIRTH.0, exit_cell), maps::Exit { map: NPC_843.0, cell: BIRTH.1, side: None })]);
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
    std::thread::sleep(Duration::from_millis(50 * cells.len() as u64));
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
    assert_eq!(status.write(), "172;0;0|172|7130,0;713,0|||3540", "quest 172 is on its first step (spec 31 section 3)");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Plays the fight as the client does until the end: answers the actions of the others, and in my turn walks the fight
/// grid toward the foe and casts the class spell 143 when next to it (4 AP, range 1: spec 41 section 4m, spec 31
/// section 3). Returns whether the GE message came.
fn play_fight(game: &mut Connection, fs: &mut FightState, grid: &retro_game::grid::Grid) -> bool {
    let mut clock = 0u64;
    let mut ended = false;
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    // reads for a short while, applying and acknowledging; true when the fight ended
    let mut drain = |game: &mut Connection, fs: &mut FightState, quiet: Duration| -> Option<bool> {
        let mut turn = false;
        loop {
            let Ok(m) = game.wait_for("fight", quiet, |_| true) else { return Some(turn) };
            clock += 1;
            fs.apply(&m, clock);
            match m {
                S::Movement { action, .. } => game.send(&[C::ActionFinished(action)]).unwrap(),
                S::GameAction { action: Some(a), .. } if a > 0 => game.send(&[C::ActionFinished(a)]).unwrap(),
                S::FightEnded { .. } => return None,
                S::TurnStarted { id, .. } if id == fs.me => turn = true,
                _ => {}
            }
        }
    };
    while std::time::Instant::now() < deadline {
        match drain(game, fs, Duration::from_millis(100)) {
            None => {
                ended = true;
                break;
            }
            Some(false) => continue,
            Some(true) => {}
        }
        for _ in 0..8 {
            let me = fs.my_fighter().cloned().expect("me");
            let Some(foe) = fs.fighters.values().find(|f| f.team != me.team && !f.dead && f.life > 0).cloned() else {
                break;
            };
            let sent = if grid.distance(me.cell, foe.cell) == 1 && me.ap >= 4 {
                game.send(&[C::CastSpell { spell: 143, cell: CellId(foe.cell as u16) }]).unwrap();
                true
            } else if me.mp > 0 {
                let best = fs
                    .reachable(grid)
                    .into_iter()
                    .filter(|c| grid.distance(*c, foe.cell) >= 1)
                    .min_by_key(|c| grid.distance(*c, foe.cell))
                    .filter(|c| grid.distance(*c, foe.cell) < grid.distance(me.cell, foe.cell));
                match best {
                    Some(cell) => {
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
            if drain(game, fs, Duration::from_millis(250)).is_none() {
                return true;
            }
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
    let (exit_cell, _) = synthetic::maps().remove(0).exits.into_iter().next().expect("an exit");
    let exits = BTreeMap::from([((BIRTH.0, exit_cell), maps::Exit { map: NPC_843.0, cell: BIRTH.1, side: None })]);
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
        game.levels = game_server::experience::Levels::parse("1:0\n2:110\n3:650\n").unwrap();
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
        std::thread::sleep(Duration::from_millis(50 * cells.len() as u64));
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
    go(&mut game, BIRTH.1, group_cell);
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
        "172;0;0|172|7130,1;713,0|||3540",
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
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
