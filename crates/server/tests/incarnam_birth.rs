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
use retro_protocol::fight::{read_fight_end, read_items};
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

thread_local! {
    /// The raw `GE` message of the last fight `play_fight` saw end.
    static LAST_FIGHT_END: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Plays the fight as the client does until the end: answers the actions of the others, and in my turn walks the fight
/// grid toward the foe and casts the class spell 143 when next to it (4 AP, range 1: spec 41 section 4m, spec 31
/// section 3). Returns whether the GE message came.
fn play_fight(game: &mut Connection, fs: &mut FightState, grid: &retro_game::grid::Grid) -> bool {
    let mut clock = 0u64;
    let mut ended = false;
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    // reads, applying and acknowledging, until the message `until` accepts has been handled (no fixed pauses: the
    // server answers an action with a known closing message); None when the fight ended
    let mut drain = |game: &mut Connection, fs: &mut FightState, until: &dyn Fn(&S) -> bool| -> Option<bool> {
        let mut turn = false;
        loop {
            let Ok(m) = game.wait_for("fight", TIMEOUT, |_| true) else { return Some(turn) };
            clock += 1;
            fs.apply(&m, clock);
            let stop = until(&m);
            match m {
                S::Movement { action, .. } => game.send(&[C::ActionFinished(action)]).unwrap(),
                S::GameAction { action: Some(a), .. } if a > 0 => game.send(&[C::ActionFinished(a)]).unwrap(),
                S::FightEnded { raw, .. } => {
                    LAST_FIGHT_END.with(|slot| *slot.borrow_mut() = Some(raw));
                    return None;
                }
                S::TurnStarted { id, .. } if id == fs.me => turn = true,
                _ => {}
            }
            if stop {
                return Some(turn);
            }
        }
    };
    let me_id = fs.me;
    let my_turn = move |m: &S| matches!(m, S::TurnStarted { id, .. } if *id == me_id);
    let cast_done = move |m: &S| matches!(m, S::ActionFinishedBy { id, .. } if *id == me_id);
    let move_done = |m: &S| matches!(m, S::GameAction { kind: 129, .. });
    while std::time::Instant::now() < deadline {
        match drain(game, fs, &my_turn) {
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
            let mut casting = false;
            let sent = if grid.distance(me.cell, foe.cell) == 1 && me.ap >= 4 {
                game.send(&[C::CastSpell { spell: 143, cell: CellId(foe.cell as u16) }]).unwrap();
                casting = true;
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
            if drain(game, fs, if casting { &cast_done } else { &move_done }).is_none() {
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

/// Walks from `from` to `to` on the map grid along the shortest path, as the client does, and finishes the move.
fn walk(game: &mut Connection, grid: &retro_game::grid::Grid, id: CharacterId, from: i32, to: i32) {
    let cells = find_path(grid, from, to, &PathOptions::default()).expect("a path");
    game.send(&[C::RequestMove(compress(grid, from, &cells, false).expect("a path"))]).unwrap();
    let moved = game.wait_for("GA", TIMEOUT, |m| matches!(m, S::Movement { actor, .. } if *actor == id.0)).unwrap();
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

/// Like `win_fight`, and also returns the quantity of item 384 listed in the character's entry of the fight end.
fn win_fight_loot(
    game: &mut Connection,
    grid: &retro_game::grid::Grid,
    id: CharacterId,
    from: i32,
    group_cell: i32,
    map: u32,
) -> (Option<i32>, u32) {
    game.seen.clear();
    walk(game, grid, id, from, group_cell);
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
    assert!(play_fight(game, &mut fs, grid), "the fight ends with a GE message");
    let me = fs.my_fighter().expect("me");
    assert!(me.life > 0, "the character is alive");
    assert!(fs.fighters.values().filter(|f| f.team != me.team).all(|f| f.dead || f.life <= 0), "the foe is down");
    let wool = LAST_FIGHT_END.with(|slot| slot.borrow_mut().take()).and_then(|raw| read_fight_end(&raw).ok()).map_or(
        0,
        |end| {
            end.entries
                .iter()
                .flat_map(|e| read_items(&e.items))
                .filter(|(model, _)| *model == 384)
                .map(|(_, quantity)| quantity)
                .sum()
        },
    );
    game.seen.clear();
    game.send(&[C::CreateGame(1)]).unwrap();
    game.wait_for("GDM", TIMEOUT, |m| matches!(m, S::MapData { map: m, .. } if m.0 == map)).unwrap();
    (read_content(game, id), wool)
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

/// Opens the dialog with the NPC and takes each `(question, answer)` in turn; the dialog ends after the last answer.
fn talk_chain(game: &mut Connection, steps: &[(u32, u32)]) {
    game.send(&[C::DialogStart(-1)]).unwrap();
    for &(question, answer) in steps {
        let asked = game.wait_for("DQ", TIMEOUT, |m| matches!(m, S::DialogQuestion { .. })).unwrap();
        assert!(matches!(asked, S::DialogQuestion { question: q, .. } if q == question), "{asked:?}");
        game.send(&[C::DialogAnswer { question, answer }]).unwrap();
    }
    game.wait_for("DV", TIMEOUT, |m| matches!(m, S::DialogEnded)).unwrap();
}

/// Fights against the 971 groups of map 10286 needed for three wools with the fixed seed (quest 173).
const WOOL_FIGHTS: u32 = 4;

/// Quest 173 played to the end over real sockets, after 172 (spec 31 sections 3, 13): NPC 846 on map 10290 starts it
/// (questions 3567 -> 3568 -> 3569 with the answers 3150, 3152, 3154, spec 31 section 3), the character fights groups
/// with the 971 on map 10286 until the three wools (item 384) are in the bag (the real drop line of the 971,
/// `971:384:-1::0:60,65,70,75,80`, grade 1 = 60 %, spec 31 section 13), delivers them to 846 (120 XP and 150 kamas;
/// notices 022, 08, 045), takes the advance answer to the discover step and walks the real chain 10290 -> 10286 ->
/// 10282 -> 10281 -> 10306 -> 10307 (spec 31 section 13; no direct exit from 10290; notice 056 for 173, then the last
/// 25 XP). The grids are synthetic; only numbers and rules come from the specs. The advance answer 9102 has no real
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
    let (east, _) = synthetic::maps().remove(0).exits.into_iter().next().expect("an exit");
    // a second exit cell on 10286 for the way back to 10290: the west exit cell of the second synthetic map
    let (west, _) = synthetic::maps().remove(1).exits.into_iter().find(|(c, _)| *c != east).expect("a second exit");
    let exit = |map: u32, cell: i32, to: u32| ((map, cell), maps::Exit { map: to, cell: BIRTH.1, side: None });
    let exits = BTreeMap::from([
        exit(BIRTH.0, east, NPC_843.0),
        exit(NPC_843.0, east, m846),
        exit(m846, east, m971),
        exit(m971, east, m282),
        exit(m282, east, m281),
        exit(m281, east, m306),
        exit(m306, east, m307),
        exit(m971, west, m846),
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
            &format!("{}:0:0:0:0::-1@973,1\n{m971}:0:0:0:0::-1@971,1;-1@971,1;-1@971,1;-1@971,1\n", NPC_843.0),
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
        game.levels = game_server::experience::Levels::parse("1:0\n2:110\n3:650\n").unwrap();
    });

    let (mut game, _) = open_game(&login_address, game_port);
    let (id, map, from) = create_and_enter(&mut game);
    assert_eq!((map, from), (BIRTH.0, Some(BIRTH.1)));
    let grid = grid_from_pack(&pack, BIRTH.0, &date).expect("the grid");

    // quest 172 first, as in the previous test: dialog, the 973 fight, the talk objective
    walk(&mut game, &grid, id, BIRTH.1, east);
    arrive(&mut game, id, NPC_843.0);
    talk(&mut game, QUESTION, ANSWER);
    let (_, group) = *monster_groups(&game.seen).first().expect("the 973 group");
    let cell = win_fight(&mut game, &grid, id, BIRTH.1, group, NPC_843.0).expect("my cell");
    game.seen.clear();
    talk(&mut game, QUESTION, ANSWER);
    assert!(game.seen.contains(&S::Info { code: "056".into(), params: Some("172".into()) }), "172 done");

    // map 10290: NPC 846 starts quest 173 with the accept answer
    walk(&mut game, &grid, id, cell, east);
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
    assert_eq!(status.write(), "173;0;0|173|1731,0||1730|3567", "173 is on its first step (spec 31 section 3)");

    // map 10286: fights against groups with the 971 until the bag holds three wools; each 971 drops a wool with the
    // real 60 % chance of grade 1, so the number of fights comes from the fixed seed of the drop draw
    walk(&mut game, &grid, id, BIRTH.1, east);
    let mut cell = arrive(&mut game, id, m971).expect("my cell");
    let (mut wool, mut fights) = (0, 0);
    while wool < 3 {
        let groups = monster_groups(&game.seen);
        let (_, group) = *groups.first().expect("a 971 group stands on the map");
        let (next, won) = win_fight_loot(&mut game, &grid, id, cell, group, m971);
        cell = next.expect("my cell");
        wool += won;
        fights += 1;
    }
    assert_eq!((wool, fights), (3, WOOL_FIGHTS), "the seed fixes how many 971 fights give the three wools");

    // back on 10290: the next talk takes the wools and pays the first reward (spec 31 section 3)
    walk(&mut game, &grid, id, cell, west);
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
    assert_eq!(status.write(), "173;0;0|1730|1732,0|173|", "the discover step is next (spec 31 section 3)");

    // discovering map 10307 on foot through the real chain ends the quest and pays the last 25 XP
    game.seen.clear();
    for next in [m971, m282, m281, m306] {
        walk(&mut game, &grid, id, BIRTH.1, east);
        arrive(&mut game, id, next);
    }
    walk(&mut game, &grid, id, BIRTH.1, east);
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
