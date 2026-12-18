//! A group fight over real sockets (login and game in one process, as `server` runs them). Two accounts on the synthetic
//! map: Bow (alfa) walks onto a monster group of two weak monsters and starts the fight; Breeze (bravo) joins it with
//! `GA903;<Bow>` while it is in placement. Both are ready, the fight starts, and the characters play in turns (cast on
//! a monster, then pass) until the group is beaten. Each one gets its end (`GE`) with an entry per character, goes back
//! to the map, and the character file keeps the experience and kamas of each. A join after the start is refused (a
//! second test). Accounts, characters, monsters, spells and levels are synthetic (no id of the real game) and written in
//! a temporary folder.

use game_server::{maps, spells, Characters, Levels, MonsterTable, Monsters, Npcs, Shared as GameShared};
use headless_client::{login, Connection, GameEntry, Options};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::grid::Grid;
use retro_game::pathfinding::{compress, find_path, PathOptions};
use retro_game::synthetic;
use retro_protocol::fight::read_fight_end;
use retro_protocol::fight::FighterTurnState;
use retro_protocol::ids::{CellId, CharacterId, ServerId};
use retro_protocol::server::CharacterSummary;
use retro_protocol::{ClientMessage as C, ServerMessage as S, CLIENT_VERSION};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use store::Store;

const TIMEOUT: Duration = Duration::from_secs(5);
const PASSWORD: &str = "password";
/// Spell of the test: neutral damage (30 to 40) at any distance of the map, no line of sight, 2 AP.
const SPELL: u32 = 9100;
/// Turns given to the two characters before the test gives up.
const ROUNDS: usize = 20;

/// Starts the game server (the group, the spell and the levels of `dir`) and the login that offers it. Returns the login
/// address, the cell of the group, the grid of the map and the store the characters are written to.
fn start(dir: &Path, map: u32, cell: i32) -> (String, i32, Grid, Arc<Store>) {
    let tickets = new_shared_tickets();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let pack = dir.join("pack");
    let characters = dir.join("characters.txt");
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let characters = Characters::parse(&std::fs::read_to_string(&characters).unwrap()).unwrap().attach(store.clone());
    let mut game = GameShared::new(ServerId(601), characters, tickets.clone());
    game.maps = maps::load(Some(&pack), None, (map, cell)).unwrap();
    game.start = (map, cell);
    game.levels = Levels::load(Some(dir)).unwrap();
    game.spells = spells::load(Some(dir)).unwrap();
    let table = MonsterTable::load(Some(dir)).unwrap();
    game.monsters = Monsters::place(&table, &game.maps, &Npcs::default());
    let group = game.monsters.group(map, 0, 0, &game.maps, &Npcs::default()).expect("the group of the map").cell;
    let grid = game.maps.grid(map).expect("the grid of the map");
    let game = Arc::new(game);
    let serving = game.clone();
    std::thread::spawn(move || game_server::serve(game_listener, serving));

    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let login_address = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::parse(&std::fs::read_to_string(dir.join("accounts.txt")).unwrap()).unwrap(),
        servers: vec![ServerEntry { id: ServerId(601), host: "127.0.0.1".into(), port: game_port }],
    };
    let login = Arc::new(LoginShared::with_tickets(config, tickets));
    std::thread::spawn(move || login_server::serve(login_listener, login));
    (login_address, group, grid, store)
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

/// Files of the test: two accounts, one character each (breed 2, at `cell` of `map`), a weak group of two monsters
/// (one hit kills each, no move, no attack) with its rewards, one spell for the breed, the levels and the pack.
fn setup(name: &str, map: u32, cell: i32) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("server-group-fight-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("accounts.txt"), format!("alfa:{PASSWORD}:Teste\nbravo:{PASSWORD}:Teste\n")).unwrap();
    std::fs::write(
        dir.join("characters.txt"),
        format!(
            "# characters of the group fight test\nalfa:Bow:2:0:5:-1:-1:-1:{map}:{cell}:0:0:-1\nbravo:Breeze:2:1:5:-1:-1:-1:{map}:{cell}:0:0:-1\n"
        ),
    )
    .unwrap();
    // monster 9001, grade 1: figure 7001, size 100, colours, level 3; one group of two (min and max 2) on the map
    std::fs::write(dir.join("monstros.txt"), "9001:1:7001:100:a1120a:-1:501c1c:3\n").unwrap();
    std::fs::write(dir.join("grupos-mapas.txt"), format!("{map}:1:2:-1:2:9001,1\n")).unwrap();
    // sheet: life 1, no AP, no MP (the monsters do not move), initiative 10, no resistances, no spell
    std::fs::write(dir.join("monstros-fichas.txt"), "9001:1:3:1:0:0:10:0,0,0,0,0,0,0:\n").unwrap();
    std::fs::write(dir.join("monstros-recompensas.txt"), "9001:1:100:20:30\n").unwrap();
    // one spell, level 1: 2 AP, range 1 to 60, no line of sight, neutral damage 30 to 40; known by breed 2 at start
    std::fs::write(dir.join("feiticos.txt"), format!("{SPELL}:1:2:1:60:0:100,30,40\n")).unwrap();
    std::fs::write(dir.join("feiticos-classe.txt"), format!("2:{SPELL}:1:1\n")).unwrap();
    let levels: String = (1..=10).map(|l| format!("{l}:{}\n", (l - 1) * 10)).collect();
    std::fs::write(dir.join("experiencia.txt"), levels).unwrap();
    synthetic::write_pack(&dir.join("pack")).unwrap();
    dir
}

/// Waits until `game` gets a message that `accepted` takes.
fn expect(game: &mut Connection, label: &'static str, accepted: impl Fn(&S) -> bool) -> S {
    game.wait_for(label, TIMEOUT, accepted).unwrap()
}

/// The shortest walk of `from` onto `to`, as the client sends it in `GA001`.
fn walk_to(grid: &Grid, from: i32, to: i32) -> retro_protocol::path::MovePath {
    let cells = find_path(grid, from, to, &PathOptions::default()).expect("a path to the group");
    compress(grid, from, &cells, false).expect("the path compresses")
}

/// Bow walks onto the group and gets the join, the placement and the cells (the walk ends with `GKK1`). Returns the
/// monsters' cells from the states of the start of the fight after Bravo joins and both are ready.
fn fight_with_both(
    alfa: &mut Connection,
    bravo: &mut Connection,
    bow: CharacterId,
    breeze: CharacterId,
    walk: retro_protocol::path::MovePath,
) -> (Vec<i32>, Vec<i64>) {
    alfa.send(&[C::RequestMove(walk)]).unwrap();
    expect(alfa, "GA Movement", |m| matches!(m, S::Movement { action: 1, .. }));
    alfa.send(&[C::ActionFinished(1)]).unwrap();
    expect(alfa, "GJK", |m| matches!(m, S::FightJoined(_)));
    expect(alfa, "GP", |m| matches!(m, S::FightPlaces(_)));

    bravo.send(&[C::JoinFight(bow.0)]).unwrap();
    expect(bravo, "GJK", |m| matches!(m, S::FightJoined(_)));
    expect(alfa, "GIC of breeze", |m| matches!(m, S::FightCells(c) if c.iter().any(|(id, _)| *id == breeze.0)));

    alfa.send(&[C::Ready(true)]).unwrap();
    expect(alfa, "GR", |m| matches!(m, S::FighterReady { ready: true, id } if *id == bow.0));
    bravo.send(&[C::Ready(true)]).unwrap();
    expect(bravo, "GS", |m| matches!(m, S::FightStarted));
    expect(alfa, "GS", |m| matches!(m, S::FightStarted));
    // the turn order is by initiative: the characters play in the order it gives, not the order they joined
    let order = match expect(alfa, "GTL", |m| matches!(m, S::TurnOrder(_))) {
        S::TurnOrder(order) => order.into_iter().filter(|id| *id > 0).collect::<Vec<i64>>(),
        other => unreachable!("{other:?}"),
    };
    let states = match expect(alfa, "GTM", |m| matches!(m, S::FighterStates(_))) {
        S::FighterStates(states) => states,
        other => unreachable!("{other:?}"),
    };
    let cells = states
        .iter()
        .filter_map(|s| match s {
            FighterTurnState::Alive { id, cell: Some(cell), .. } if *id < 0 => Some(i32::from(cell.0)),
            _ => None,
        })
        .collect();
    (cells, order)
}

#[test]
fn two_characters_beat_a_group_together_and_each_gets_its_share() {
    let synth = synthetic::maps().remove(0);
    let map = synth.plain.id;
    let dir = setup("win", map, synth.input);
    let (login_address, group, grid, store) = start(&dir, map, synth.input);

    let (mut alfa, list) = open_game(&login_address, "alfa");
    let bow = id_of(&list, "Bow");
    enter(&mut alfa, bow);
    let (mut bravo, list) = open_game(&login_address, "bravo");
    let breeze = id_of(&list, "Breeze");
    enter(&mut bravo, breeze);

    let (monsters, order) = fight_with_both(&mut alfa, &mut bravo, bow, breeze, walk_to(&grid, synth.input, group));
    assert_eq!(monsters.len(), 2, "the two monsters of the group, with their cells: {monsters:?}");
    let heroes: Vec<(u8, CharacterId)> =
        order.iter().map(|id| if *id == bow.0 { (0, bow) } else { (1, breeze) }).collect();

    // turns: the one whose turn it is casts on the first monster not hit yet, then passes; the other waits for its turn
    let mut hit: Vec<i32> = Vec::new();
    let mut end: Option<(String, u8)> = None;
    'fight: for _ in 0..ROUNDS {
        for &(me, hero) in &heroes {
            let game = if me == 0 { &mut alfa } else { &mut bravo };
            let turn = game
                .wait_for("TUR or GE", TIMEOUT, |m| {
                    matches!(m, S::FightEnded { .. }) || matches!(m, S::TurnStarted { id, .. } if *id == hero.0)
                })
                .unwrap();
            if let S::FightEnded { raw, .. } = turn {
                end = Some((raw, me));
                break 'fight;
            }
            let target = monsters.iter().copied().find(|c| !hit.contains(c)).unwrap_or(monsters[0]);
            game.seen.clear();
            game.send(&[C::CastSpell { spell: SPELL, cell: CellId(target as u16) }, C::PassTurn]).unwrap();
            let after = game
                .wait_for("GE or the end of the turn", TIMEOUT, |m| {
                    matches!(m, S::FightEnded { .. }) || matches!(m, S::TurnFinished(id) if *id == hero.0)
                })
                .unwrap();
            if !game.seen.iter().any(|m| matches!(m, S::ActionRefused)) {
                hit.push(target);
            }
            if let S::FightEnded { raw, .. } = after {
                end = Some((raw, me));
                break 'fight;
            }
        }
    }
    let (raw_of_first, first) = end.expect("the group is beaten within the rounds");
    assert!(
        monsters.iter().all(|c| hit.contains(c)),
        "every monster was hit by a cast that was not refused: {hit:?} of {monsters:?}"
    );

    // each character gets its own end: the same message, its header names it; two entries, one per character
    let raw_of_second = match if first == 0 {
        expect(&mut bravo, "GE", |m| matches!(m, S::FightEnded { .. }))
    } else {
        expect(&mut alfa, "GE", |m| matches!(m, S::FightEnded { .. }))
    } {
        S::FightEnded { raw, .. } => raw,
        other => unreachable!("{other:?}"),
    };
    let (raw_alfa, raw_bravo) = if first == 0 { (raw_of_first, raw_of_second) } else { (raw_of_second, raw_of_first) };
    let end_alfa = read_fight_end(&raw_alfa).expect("alfa's end reads back");
    let end_bravo = read_fight_end(&raw_bravo).expect("bravo's end reads back");
    assert_eq!((end_alfa.me, end_bravo.me), (bow.0, breeze.0));
    for end in [&end_alfa, &end_bravo] {
        let names: Vec<&str> = end.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Bow", "Breeze"], "one entry per character: {end:?}");
    }
    let won = |name: &str| {
        let e = end_alfa.entries.iter().find(|e| e.name == name).expect("the entry");
        (e.xp_won, e.kamas_won)
    };
    assert!(won("Bow").0 > 0 && won("Breeze").0 > 0, "the group's experience is shared: {end_alfa:?}");

    // both go back to the map (MapData), then ask for its content
    for game in [&mut alfa, &mut bravo] {
        expect(game, "GDM", |m| matches!(m, S::MapData { .. }));
        game.send(&[C::RequestMapContent]).unwrap();
        expect(game, "GDK", |m| matches!(m, S::MapComplete));
    }

    // the store keeps the experience and kamas of each (both started at zero)
    let kept = store.load().unwrap().players.characters;
    for (name, (xp, kamas)) in [("Bow", won("Bow")), ("Breeze", won("Breeze"))] {
        let row = kept.iter().find(|c| c.name == name).expect("the row");
        assert_eq!(row.xp, Some(xp as u64), "{name}'s experience in the store: {row:?}");
        assert_eq!(row.kamas, kamas as u64, "{name}'s kamas in the store: {row:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_join_after_the_start_of_the_fight_is_refused() {
    let synth = synthetic::maps().remove(0);
    let map = synth.plain.id;
    let dir = setup("refused", map, synth.input);
    let (login_address, group, grid, _store) = start(&dir, map, synth.input);

    let (mut alfa, list) = open_game(&login_address, "alfa");
    let bow = id_of(&list, "Bow");
    enter(&mut alfa, bow);
    let (mut bravo, list) = open_game(&login_address, "bravo");
    enter(&mut bravo, id_of(&list, "Breeze"));

    // Bow walks onto the group and is ready alone: the fight starts with one character
    alfa.send(&[C::RequestMove(walk_to(&grid, synth.input, group))]).unwrap();
    expect(&mut alfa, "GA Movement", |m| matches!(m, S::Movement { action: 1, .. }));
    alfa.send(&[C::ActionFinished(1)]).unwrap();
    expect(&mut alfa, "GJK", |m| matches!(m, S::FightJoined(_)));
    alfa.send(&[C::Ready(true)]).unwrap();
    expect(&mut alfa, "GS", |m| matches!(m, S::FightStarted));

    // Breeze, still on the map, asks to join the started fight: refused, and it stays on the map
    bravo.send(&[C::JoinFight(bow.0)]).unwrap();
    expect(&mut bravo, "GA;0", |m| matches!(m, S::ActionRefused));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_character_that_drops_in_the_fight_comes_back_to_it_in_its_place_and_finishes_it() {
    let synth = synthetic::maps().remove(0);
    let map = synth.plain.id;
    let dir = setup("reconnect", map, synth.input);
    let (login_address, group, grid, _store) = start(&dir, map, synth.input);

    let (mut alfa, list) = open_game(&login_address, "alfa");
    let bow = id_of(&list, "Bow");
    enter(&mut alfa, bow);
    let (mut bravo, list) = open_game(&login_address, "bravo");
    let breeze = id_of(&list, "Breeze");
    enter(&mut bravo, breeze);
    let (monsters, _) = fight_with_both(&mut alfa, &mut bravo, bow, breeze, walk_to(&grid, synth.input, group));
    assert_eq!(monsters.len(), 2);

    let (own_cell, own_life) = match expect(&mut bravo, "GTM", |m| matches!(m, S::FighterStates(_))) {
        S::FighterStates(states) => states
            .iter()
            .find_map(|s| match s {
                FighterTurnState::Alive { id, cell: Some(cell), life, .. } if *id == breeze.0 => {
                    Some((i32::from(cell.0), *life))
                }
                _ => None,
            })
            .expect("Breeze's own state"),
        other => unreachable!("{other:?}"),
    };

    // Breeze's line drops in the middle of the fight: Bow hears the warning and the fight goes on
    drop(bravo);
    expect(&mut alfa, "Im1182", |m| matches!(m, S::Info { code, .. } if code == "1182"));

    // it logs in again with the same character: the map is ready, then the fight in progress, for it alone
    let (mut bravo, list) = open_game(&login_address, "bravo");
    assert_eq!(id_of(&list, "Breeze"), breeze);
    bravo.send(&[C::SelectCharacter(breeze)]).unwrap();
    bravo.wait_for("ASK/ASE", TIMEOUT, |m| matches!(m, S::SelectedCharacter(_) | S::SelectionRefused)).unwrap();
    bravo.send(&[C::CreateGame(1)]).unwrap();
    expect(&mut bravo, "GDM", |m| matches!(m, S::MapData { .. }));
    bravo.send(&[C::RequestMapContent]).unwrap();
    expect(&mut bravo, "GDK", |m| matches!(m, S::MapComplete));
    match expect(&mut bravo, "GJK", |m| matches!(m, S::FightJoined(_))) {
        S::FightJoined(join) => assert_eq!(join.state, 3, "a fight in progress"),
        other => unreachable!("{other:?}"),
    }
    match expect(&mut bravo, "Gt", |m| matches!(m, S::FightTeamMember { .. })) {
        S::FightTeamMember { id, leader, .. } => assert_eq!((id, leader), (breeze.0, bow.0), "Breeze is in Bow's team"),
        other => unreachable!("{other:?}"),
    }
    expect(&mut bravo, "Stats", |m| matches!(m, S::Stats(_)));
    let lines = match expect(&mut bravo, "GM of the fight", |m| matches!(m, S::MapActors(_))) {
        S::MapActors(lines) => lines,
        other => unreachable!("{other:?}"),
    };
    let own = lines
        .iter()
        .find_map(|l| match l {
            retro_protocol::map::ActorChange::Enter(actor) if actor.name() == "Breeze" => Some(actor),
            _ => None,
        })
        .unwrap_or_else(|| panic!("Breeze is in the fighters of the fight: {lines:?}"));
    assert_eq!(lines.len(), 4, "two characters and two monsters: {lines:?}");
    assert_eq!(own.cell().map(|c| i32::from(c.0)), Some(own_cell), "Breeze is back in its cell: {own:?}");
    assert!(own_life > 0 && own.fields.iter().any(|f| f == &own_life.to_string()), "same life: {own:?}");
    expect(&mut bravo, "GS", |m| matches!(m, S::FightStarted));
    expect(&mut bravo, "GTL", |m| matches!(m, S::TurnOrder(_)));
    expect(&mut alfa, "Im1184", |m| matches!(m, S::Info { code, .. } if code == "1184"));

    // the fight finishes with both: each casts on a monster and passes on its turn
    let mut hit: Vec<i32> = Vec::new();
    let mut ended = (false, false);
    // Bow's first turn began while the test was still waiting for the warnings: it is among the messages seen
    let mut bow_turn_seen = alfa.seen.iter().any(|m| matches!(m, S::TurnStarted { id, .. } if *id == bow.0));
    'fight: for _ in 0..ROUNDS {
        for (me, hero) in [(0u8, bow), (1, breeze)] {
            let game = if me == 0 { &mut alfa } else { &mut bravo };
            let turn = if me == 0 && std::mem::take(&mut bow_turn_seen) {
                S::TurnStarted { id: bow.0, time_ms: 0 }
            } else {
                game.wait_for("TUR or GE", TIMEOUT, |m| {
                    matches!(m, S::FightEnded { .. }) || matches!(m, S::TurnStarted { id, .. } if *id == hero.0)
                })
                .unwrap()
            };
            if matches!(turn, S::FightEnded { .. }) {
                if me == 0 {
                    ended.0 = true
                } else {
                    ended.1 = true
                }
                break 'fight;
            }
            let target = monsters.iter().copied().find(|c| !hit.contains(c)).unwrap_or(monsters[0]);
            game.seen.clear();
            game.send(&[C::CastSpell { spell: SPELL, cell: CellId(target as u16) }, C::PassTurn]).unwrap();
            let after = game
                .wait_for("GE or the end of the turn", TIMEOUT, |m| {
                    matches!(m, S::FightEnded { .. }) || matches!(m, S::TurnFinished(id) if *id == hero.0)
                })
                .unwrap();
            if !game.seen.iter().any(|m| matches!(m, S::ActionRefused)) {
                hit.push(target);
            }
            if matches!(after, S::FightEnded { .. }) {
                if me == 0 {
                    ended.0 = true
                } else {
                    ended.1 = true
                }
                break 'fight;
            }
        }
    }
    assert!(ended.0 || ended.1, "the group is beaten within the rounds");
    assert!(monsters.iter().all(|c| hit.contains(c)), "every monster was hit: {hit:?} of {monsters:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
