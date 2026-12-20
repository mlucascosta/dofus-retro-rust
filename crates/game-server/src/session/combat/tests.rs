//! Tests of the combat module of the session.

use super::*;

use crate::session::test_support::*;

use retro_protocol::ids::{BreedId, Color};

#[test]
fn walking_onto_the_second_group_starts_the_fight_with_it() {
    let (mut realm, grid, from, _group) = group_realm();
    let (map, second) = second_group(&realm);
    let (tx1, _rx1) = std::sync::mpsc::channel();
    realm.presence.open(1, tx1);
    let mut s1 = log_in(&mut realm, 1);
    realm.handle(&mut s1, "GI");
    realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, second)));
    let fought = realm.handle(&mut s1, "GKK1").messages;
    let [ServerMessage::MapActors(gone), ServerMessage::FightJoined(_), ..] = &fought[..] else {
        panic!("the fight with the second group, got {fought:?}")
    };
    assert_eq!(gone, &vec![ActorChange::Leave(crate::monsters::group_id(1))]);
    assert!(realm.presence.group_hidden(map, crate::monsters::group_id(1)));
    assert!(!realm.presence.group_hidden(map, GROUP_ID), "the first group stays on the map");
}

#[test]
fn a_won_group_comes_back_after_the_respawn_time_as_a_new_composition_and_the_map_hears_it() {
    let (mut realm, _grid, _from, _group) = group_realm();
    let map = realm.start.0;
    let (tx, rx) = std::sync::mpsc::channel();
    realm.presence.open(77, tx);
    let watcher = retro_protocol::map::Actor::character(
        9,
        "Watcher",
        2,
        0,
        CellId(200),
        1,
        retro_protocol::ids::SpriteId(2),
        [Color::NONE; 3],
        &[],
    );
    realm.presence.enter(77, map, CharacterId(9), watcher);
    realm.presence.group_won(map, GROUP_ID, 100, 120);
    assert!(realm.presence.group_hidden(map, GROUP_ID), "gone while it respawns");
    let npcs = Npcs::default();
    assert!(respawn_groups(219, &realm.monsters, &realm.maps, &npcs, &mut realm.presence).is_empty());
    assert_eq!(respawn_groups(220, &realm.monsters, &realm.maps, &npcs, &mut realm.presence), vec![(map, GROUP_ID)]);
    assert!(!realm.presence.group_hidden(map, GROUP_ID));
    assert_eq!(realm.presence.group_generation(map, GROUP_ID), 1);
    // the composition comes from the new generation, the cell from the draw made when the group came back (spec 41 §25)
    let drawn = realm.presence.group_cell(map, GROUP_ID).expect("a cell was drawn");
    let expected =
        realm.monsters.group(map, 0, 1, &realm.maps, &npcs).expect("the new composition").moved_to(drawn).actor;
    let heard: Vec<ServerMessage> = rx.try_iter().collect();
    assert!(
        heard
            .iter()
            .any(|m| matches!(m, ServerMessage::MapActors(c) if c == &vec![ActorChange::Enter(expected.clone())])),
        "the watcher hears the group back: {heard:?}"
    );
}

#[test]
fn a_won_fixed_group_from_the_pack_comes_back_on_its_own_cell_after_its_own_time() {
    let (mut realm, _grid, _from, _group) = group_realm();
    let map = realm.start.0;
    let table = crate::monsters::Table::parse("9002:1:7002:120:ffffff:-1:-1:4\n", "")
        .unwrap()
        .with_sheets("9002:1:4:60:6:3:5:0,0,0,0,0,0,0:\n")
        .unwrap()
        .with_fixed_groups(&format!("{map}:238:9002,1:90000\n"))
        .unwrap();
    let npcs = Npcs::default();
    realm.monsters = Monsters::place(&table, &realm.maps, &npcs);
    assert_eq!(realm.monsters.count(map), 1);
    let group = GROUP_ID;
    let wait = realm.monsters.respawn_wait(map, group, 0).expect("the line gives a time");
    assert_eq!(wait, 90, "90 000 ms");
    let (tx, _rx) = std::sync::mpsc::channel();
    realm.presence.open(77, tx);
    realm.presence.group_won(map, group, 1_000, wait);
    assert!(realm.presence.group_hidden(map, group));
    assert!(respawn_groups(1_000 + wait - 1, &realm.monsters, &realm.maps, &npcs, &mut realm.presence).is_empty());
    assert_eq!(
        respawn_groups(1_000 + wait, &realm.monsters, &realm.maps, &npcs, &mut realm.presence),
        vec![(map, group)]
    );
    assert!(!realm.presence.group_hidden(map, group));
    let back = realm.monsters.group(map, 0, 1, &realm.maps, &npcs).expect("the group");
    assert_eq!(back.cell, 238, "a fixed group with a real cell stays on it");
}

#[test]
fn walking_onto_the_group_starts_the_fight_and_the_others_stop_seeing_the_group() {
    let (mut realm, grid, from, group) = group_realm();
    // a table where the win of this fight takes the character up a level (Bow is level 5, with 40 experience)
    realm.levels = Levels::parse("1:0\n2:10\n3:20\n4:30\n5:40\n6:50\n7:60\n8:70\n9:80\n10:90\n").unwrap();
    let map = realm.start.0;
    let (tx1, _rx1) = std::sync::mpsc::channel();
    realm.presence.open(1, tx1);
    let (tx2, rx2) = std::sync::mpsc::channel();
    realm.presence.open(2, tx2);
    let mut s1 = log_in(&mut realm, 1);
    realm.handle(&mut s1, "GI");
    let mut s2 = log_in(&mut realm, 2);
    realm.handle(&mut s2, "GI");

    let walk = realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group))).messages;
    assert!(matches!(walk[0], ServerMessage::Movement { action: 1, .. }), "{walk:?}");
    let fought = realm.handle(&mut s1, "GKK1").messages;
    let [ServerMessage::MapActors(gone), ServerMessage::FightJoined(join), ServerMessage::FightPlaces(places), ServerMessage::MapActors(gm), ServerMessage::FightCells(cells)] =
        &fought[..]
    else {
        panic!("join, places, the fighters' lines and cells after the group leaves, got {fought:?}")
    };
    assert_eq!(gone, &vec![ActorChange::Leave(GROUP_ID)]);
    assert_eq!(gm.len(), cells.len(), "one `+` line for each fighter (spec 43, R8-O2)");
    assert!(gm.iter().all(|a| matches!(a, ActorChange::Raw(s) if s.starts_with('+'))), "{gm:?}");
    assert_eq!((join.state, join.kind, join.time_ms), (2, 4, 45_000));
    assert_eq!(
        cells.len(),
        1 + realm.monsters.group(map, 0, 0, &realm.maps, &Npcs::default()).map_or(0, |g| g.members.len()),
        "the character and the monsters"
    );
    assert_eq!(cells[0], (1, CellId(group as u16)));
    assert!(realm.presence.group_hidden(map, GROUP_ID));

    // the other connection on the map sees the character and the group leave
    let heard: Vec<ServerMessage> = rx2.try_iter().collect();
    assert!(heard.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(1)])), "{heard:?}");
    assert!(heard.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(GROUP_ID)])), "{heard:?}");

    // a character entering the map later gets no group
    // a second character, not in the fight (the first one comes back into it, spec 41 §8)
    realm.characters = Characters::parse("conta:Bow:2:0:5:-1:-1:-1\nconta:Belle:2:0:5:-1:-1:-1\n").unwrap();
    let mut s3 = log_in_as(&mut realm, 3, 2);
    let entered = realm.handle(&mut s3, "GI").messages;
    let [ServerMessage::MapActors(changes), ..] = &entered[..] else { panic!("{entered:?}") };
    assert!(!changes.iter().any(|c| matches!(c, ActorChange::Enter(a) if a.id() == Some(GROUP_ID))));

    // while in the fight: walking is refused, a cell of the other team or of a monster is refused, a cell of
    // the own team is taken, and ready starts the turns once
    assert_eq!(
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group))).messages,
        vec![ServerMessage::ActionRefused]
    );
    let own = join_places(&places.teams[0]);
    assert_eq!(realm.handle(&mut s1, &format!("Gp{}", cells[1].1 .0)).messages, vec![]);
    let mine = own.iter().copied().find(|c| *c != group).expect("a second cell of the team");
    assert_eq!(
        realm.handle(&mut s1, &format!("Gp{mine}")).messages,
        vec![ServerMessage::FightCells(vec![(1, CellId(mine as u16))])]
    );
    let started = realm.handle(&mut s1, "GR1").messages;
    assert_eq!(started[0], ServerMessage::FighterReady { ready: true, id: 1 });
    assert_eq!(started[2], ServerMessage::FightStarted);
    let monsters = realm.monsters.group(map, 0, 0, &realm.maps, &Npcs::default()).map_or(0, |g| g.members.len()) as i64;
    // everyone plays by initiative (not by place): the character and each monster once, in any position
    let ServerMessage::TurnOrder(order) = &started[3] else { panic!("turn order, got {:?}", started[3]) };
    let mut all: Vec<i64> = order.clone();
    all.sort_unstable_by(|a, b| b.cmp(a));
    let mut want: Vec<i64> = std::iter::once(1).chain((0..monsters).map(|i| -2000 - i)).collect();
    want.sort_unstable_by(|a, b| b.cmp(a));
    assert_eq!(all, want);
    // the monsters ahead of the character play their opening turns before its first one
    assert_eq!(started.last(), Some(&ServerMessage::TurnStarted { id: 1, time_ms: 30_000 }), "{started:?}");
    assert!(realm.handle(&mut s1, "GR1").messages.is_empty());

    // the character passes its turn: the monsters play (walk, hit) and the turn comes back to the character
    let passed = realm.handle(&mut s1, "Gt").messages;
    assert_eq!(passed.first(), Some(&ServerMessage::TurnFinished(1)), "{passed:?}");
    assert!(passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id < 0)), "{passed:?}");
    assert_eq!(passed.last(), Some(&ServerMessage::TurnStarted { id: 1, time_ms: 30_000 }), "{passed:?}");

    // the character casts on the one monster left alive (next to it): the fight ends (GE) and it goes back to the map
    let monster_cell = grid.neighbor(mine, 1, true);
    let fight = realm.fights.get_mut(s1.fight.expect("the fight goes on")).expect("the fight goes on");
    for f in fight.fighters.iter_mut().filter(|f| f.team == 1) {
        f.life = 0;
    }
    let target = fight.fighters.iter_mut().find(|f| f.team == 1).expect("a monster");
    target.cell = monster_cell;
    target.life = 10;
    let won = realm.handle(&mut s1, &format!("GA3007;{monster_cell}")).messages;
    assert!(won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "{won:?}");
    assert!(matches!(won.last(), Some(ServerMessage::MapData { .. })), "{won:?}");
    assert!(s1.fight.is_none(), "the fight is over");
    // the end (GE) carries Bow's line and the experience it won; then the level up (AN from 6) and the new sheet (As)
    let raw = won
        .iter()
        .find_map(|m| match m {
            ServerMessage::FightEnded { raw, .. } => Some(raw.clone()),
            _ => None,
        })
        .expect("the end");
    let end = retro_protocol::fight::read_fight_end(&raw).expect("the end reads back");
    assert_eq!(end.entries[0].name, "Bow", "{raw}");
    assert!(end.entries[0].xp_won > 0 && end.entries[0].kamas_won >= 0, "{raw}");
    let at = |f: fn(&ServerMessage) -> bool| won.iter().position(f).expect("the message");
    let ge = at(|m| matches!(m, ServerMessage::FightEnded { .. }));
    let an = at(|m| matches!(m, ServerMessage::LevelUp(6)));
    let sheet = at(|m| matches!(m, ServerMessage::Stats(_)));
    assert!(ge < an && an < sheet, "{won:?}");
}

#[test]
fn a_second_character_joins_the_placement_and_the_fight_starts_when_all_are_ready() {
    let (mut realm, grid, from, group) = three_heroes();
    let (tx1, rx1) = std::sync::mpsc::channel();
    realm.presence.open(1, tx1);
    let (tx2, _rx2) = std::sync::mpsc::channel();
    realm.presence.open(2, tx2);
    let (tx3, rx3) = std::sync::mpsc::channel();
    realm.presence.open(3, tx3);
    let mut s1 = log_in_as(&mut realm, 1, 1);
    realm.handle(&mut s1, "GI");
    let mut s2 = log_in_as(&mut realm, 2, 2);
    realm.handle(&mut s2, "GI");
    let mut s3 = log_in_as(&mut realm, 3, 3);
    realm.handle(&mut s3, "GI");

    realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
    let fought = realm.handle(&mut s1, "GKK1").messages;
    assert!(fought.iter().any(|m| matches!(m, ServerMessage::FightJoined(_))), "{fought:?}");

    // the second character joins during the placement: its join, the places and the cells of the fight
    let joined = realm.handle(&mut s2, "GA903;1").messages;
    let [ServerMessage::FightJoined(join), ServerMessage::FightPlaces(places), ServerMessage::MapActors(gm), ServerMessage::FightCells(cells)] =
        &joined[..]
    else {
        panic!("join, places, the fighters' lines and cells, got {joined:?}")
    };
    assert_eq!(gm.len(), cells.len(), "the character and each monster, the joiner included");
    assert_eq!((join.state, join.kind), (2, 4));
    let mine = cells.iter().find(|(id, _)| *id == 2).expect("the second character has a cell").1 .0 as i32;
    assert!(join_places(&places.teams[0]).contains(&mine), "a cell of its team");
    assert_ne!(cells[0].1 .0 as i32, mine, "not the cell of the first character");
    // the first character hears the new one; the map hears the second one leave
    let heard: Vec<ServerMessage> = rx1.try_iter().collect();
    assert!(heard.contains(&ServerMessage::FightCells(vec![(2, CellId(mine as u16))])), "{heard:?}");
    let heard3: Vec<ServerMessage> = rx3.try_iter().collect();
    assert!(heard3.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(2)])), "{heard3:?}");
    // a character already in a fight cannot be asked to join again
    assert_eq!(realm.handle(&mut s2, "GA903;1").messages, vec![ServerMessage::ActionRefused]);

    // ready: the first alone does not start the fight; the second one does
    assert_eq!(realm.handle(&mut s1, "GR1").messages, vec![ServerMessage::FighterReady { ready: true, id: 1 }]);
    let started = realm.handle(&mut s2, "GR1").messages;
    assert_eq!(started[0], ServerMessage::FighterReady { ready: true, id: 2 });
    assert_eq!(started[2], ServerMessage::FightStarted);
    let ServerMessage::TurnOrder(order) = &started[3] else { panic!("turn order, got {:?}", started[3]) };
    let heroes: Vec<i64> = order.iter().copied().filter(|id| *id > 0).collect();
    assert_eq!(heroes, [2, 1], "the characters play by initiative (here the second one has more)");
    let playing_first = started.iter().find_map(|m| match m {
        ServerMessage::TurnStarted { id, .. } => Some(*id),
        _ => None,
    });
    assert!(playing_first.is_some(), "a turn starts: {started:?}");
    assert!(rx1.try_iter().any(|m| m == ServerMessage::FightStarted));
    // after the start a third character is refused
    assert_eq!(realm.handle(&mut s3, "GA903;1").messages, vec![ServerMessage::ActionRefused]);

    // the turns alternate: the second character cannot pass on the first one's turn
    let fight_now = realm.fights.find_by_hero(1).expect("the fight");
    let first_id = playing(&realm, fight_now);
    let second_id = 3 - first_id;
    let (first, second) = if first_id == 1 { (&mut s1, &mut s2) } else { (&mut s2, &mut s1) };
    assert!(realm.handle(second, "Gt").messages.is_empty());
    let passed = realm.handle(first, "Gt").messages;
    assert!(passed.contains(&ServerMessage::TurnFinished(first_id)), "{passed:?}");
    assert!(passed.contains(&ServerMessage::TurnStarted { id: second_id, time_ms: 30_000 }), "{passed:?}");

    // the monsters fall: the second character's pass ends the fight for both
    let id = realm.fights.find_by_hero(1).expect("the fight");
    for f in realm.fights.get_mut(id).unwrap().fighters.iter_mut().filter(|f| f.team == 1) {
        f.life = 0;
    }
    let last = if second_id == 1 { &mut s1 } else { &mut s2 };
    let ended = realm.handle(last, "Gt").messages;
    let end = ending_of(&ended);
    assert_eq!(end.me, second_id, "the header names the one it is for");
    assert_eq!(end.entries.iter().map(|e| e.id).collect::<Vec<_>>(), vec![1, 2], "one entry per character");
    assert!(end.entries[0].xp_won > 0 && end.entries[0].xp_won == end.entries[1].xp_won, "{end:?}");
    assert!(end.entries.iter().all(|e| e.kamas_won >= 10), "{end:?}");
    if second_id == 2 {
        assert_eq!(ending_of(&rx1.try_iter().collect::<Vec<_>>()).me, 1, "the other one hears its own end");
    }
    assert!(realm.place_of(1).is_some() && realm.place_of(2).is_some(), "both go back to the map");
    assert!(s1.fight.is_none() || s2.fight.is_none(), "the session that ended the fight leaves it");
    assert!(realm.fights.get(id).is_none());
}

#[test]
fn a_character_that_loses_its_connection_stays_in_the_fight_and_comes_back_into_it() {
    let (mut realm, grid, from, group) = three_heroes();
    let (tx1, rx1) = std::sync::mpsc::channel();
    realm.presence.open(1, tx1);
    let (tx2, _rx2) = std::sync::mpsc::channel();
    realm.presence.open(2, tx2);
    let mut s1 = log_in_as(&mut realm, 1, 1);
    realm.handle(&mut s1, "GI");
    let mut s2 = log_in_as(&mut realm, 2, 2);
    realm.handle(&mut s2, "GI");
    realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
    realm.handle(&mut s1, "GKK1");
    realm.handle(&mut s2, "GA903;1");
    realm.handle(&mut s1, "GR1");
    realm.handle(&mut s2, "GR1");
    let id = realm.fights.find_by_hero(1).expect("the fight");
    rx1.try_iter().count();

    // the second character's connection closes while the first one plays: the fight goes on, and the first hears it
    disconnect(&mut realm, &mut s2);
    assert_eq!(realm.fights.find_by_hero(2), Some(id), "it stays in the fight");
    let heard: Vec<ServerMessage> = rx1.try_iter().collect();
    assert!(heard.contains(&info("1182", "Belle~20")), "{heard:?}");

    // its turn comes: the first character passes, then the clock counts the away turn and passes it
    realm.handle(&mut s1, "Gt");
    let t0 = 10_000_000;
    clock(&mut realm, t0);
    assert!(rx1.try_iter().any(|m| m == info("0162", "Belle~19")));
    clock(&mut realm, t0 + 32_000);
    assert!(rx1.try_iter().any(|m| m == ServerMessage::TurnStarted { id: 1, time_ms: 30_000 }));

    // it logs in again: the map is ready, then the fight in its order, and no map of its own
    let (tx3, rx3) = std::sync::mpsc::channel();
    realm.presence.open(3, tx3);
    let (tx3b, _rx3b) = std::sync::mpsc::channel();
    realm.presence.open(4, tx3b);
    let mut probe = Session::linked(SERVER, 4);
    let ticket = realm.ticket("conta", SERVER);
    realm.handle(&mut probe, &format!("AT{ticket}"));
    let entry = realm.handle(&mut probe, "AS2").messages;
    assert_eq!(entry.last(), Some(&ServerMessage::LifeRegained(0)), "the entry of a fighter ends with ILF0: {entry:?}");
    realm.presence.close(4);
    let mut s3 = log_in_as(&mut realm, 3, 2);
    let back = realm.handle(&mut s3, "GI").messages;
    let [ServerMessage::MapComplete, ServerMessage::FightJoined(join), ServerMessage::FightTeamMember { leader: 1, id: 2, .. }, ServerMessage::Stats(_), ServerMessage::MapActors(gm), ServerMessage::FightStarted, ServerMessage::TurnOrder(order), ServerMessage::TurnStarted { id: 1, .. }, ..] =
        &back[..]
    else {
        panic!("the fight comes back in order, got {back:?}")
    };
    assert_eq!((join.state, join.kind), (3, 4), "a fight in progress");
    assert_eq!(gm.len(), order.len(), "the fighters' lines: the characters and the monsters");
    assert_eq!(s3.fight, Some(id), "the session is in the fight");
    assert!(rx1.try_iter().any(|m| m == info("1184", "Belle")), "the first one hears it comes back");
    assert!(realm.fights.get(id).unwrap().away.is_empty(), "its count is taken off");

    // its connection hears the fight again: the first character's pass reaches it
    realm.handle(&mut s1, "Gt");
    assert!(rx3.try_iter().any(|m| m == ServerMessage::TurnStarted { id: 2, time_ms: 30_000 }));
}

#[test]
fn a_count_at_zero_takes_the_character_out_of_the_fight_and_it_does_not_come_back_into_it() {
    let (mut realm, grid, from, group) = three_heroes();
    let (mut s1, mut s2, id, rx1) = fight_of_two(&mut realm, &grid, from, group);
    rx1.try_iter().count();
    disconnect(&mut realm, &mut s2);
    realm.handle(&mut s1, "Gt");
    // one start of its turn per round: the count goes 19, 18, ..., 1 with a message, then 0 takes it out
    let mut t = 10_000_000;
    for left in (0..20).rev() {
        clock(&mut realm, t);
        if left == 0 {
            break;
        }
        assert!(rx1.try_iter().any(|m| m == info("0162", &format!("Belle~{left}"))), "the count {left}");
        t += 32_000;
        clock(&mut realm, t);
        realm.handle(&mut s1, "Gt");
        t += 1_000;
    }
    assert_eq!(realm.fights.find_by_hero(1), Some(id), "the fight goes on for the first one");
    assert_eq!(realm.fights.find_by_hero(2), None, "the second one left it");
    assert!(rx1.try_iter().any(|m| m == ServerMessage::TurnStarted { id: 1, time_ms: 30_000 }), "its turn passed");

    // it logs in again: it is not sent back into the fight, it gets the common map
    let (tx3, _rx3) = std::sync::mpsc::channel();
    realm.presence.open(3, tx3);
    let mut s3 = log_in_as(&mut realm, 3, 2);
    let back = realm.handle(&mut s3, "GI").messages;
    assert!(!back.iter().any(|m| matches!(m, ServerMessage::FightJoined(_))), "{back:?}");
    assert!(s3.fight.is_none());
}

#[test]
fn the_sixth_disconnection_takes_the_character_out_of_the_fight_and_the_fight_goes_on() {
    let (mut realm, grid, from, group) = three_heroes();
    let (_s1, mut s2, id, rx1) = fight_of_two(&mut realm, &grid, from, group);
    rx1.try_iter().count();
    // five disconnections, each one followed by a login back into the fight
    for conn in 10..15 {
        disconnect(&mut realm, &mut s2);
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(conn, tx);
        s2 = log_in_as(&mut realm, conn, 2);
        realm.handle(&mut s2, "GI");
        assert_eq!(realm.fights.find_by_hero(2), Some(id), "it is back in the fight");
    }
    let comebacks: Vec<ServerMessage> = rx1.try_iter().collect();
    assert!(comebacks.contains(&info("1184", "Belle")), "the first one hears the comebacks");
    // the sixth: no count message, the character is out, and the first character keeps its fight
    disconnect(&mut realm, &mut s2);
    assert_eq!(realm.fights.find_by_hero(2), None, "it left the fight");
    assert_eq!(realm.fights.find_by_hero(1), Some(id), "the fight goes on");
    let heard: Vec<ServerMessage> = rx1.try_iter().collect();
    assert!(!heard.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "1182")), "{heard:?}");
}

#[test]
fn the_turn_of_a_connected_character_passes_by_itself_after_its_time_and_the_other_hears_it() {
    let (mut realm, grid, from, group) = three_heroes();
    realm.clock_ms = 10_000_000;
    let (_s1, _s2, id, rx1) = fight_of_two(&mut realm, &grid, from, group);
    rx1.try_iter().count();
    let first = playing(&realm, id);
    clock(&mut realm, 10_031_999);
    assert_eq!(playing(&realm, id), first, "not yet");
    clock(&mut realm, 10_032_000);
    let heard: Vec<ServerMessage> = rx1.try_iter().collect();
    assert!(heard.contains(&ServerMessage::TurnFinished(first)), "{heard:?}");
    assert_ne!(playing(&realm, id), first, "the turn went on");
}

#[test]
fn a_character_that_comes_back_gets_the_time_left_of_its_turn() {
    let (mut realm, grid, from, group) = three_heroes();
    realm.clock_ms = 10_000_000;
    let (mut s1, mut s2, id, _rx1) = fight_of_two(&mut realm, &grid, from, group);
    let playing_now = playing(&realm, id);
    // the character that leaves is the one that is not playing (the order is by initiative)
    let away = if playing_now == 2 { 1 } else { 2 };
    disconnect(&mut realm, if away == 2 { &mut s2 } else { &mut s1 });
    realm.clock_ms = 10_010_000;
    clock(&mut realm, 10_010_000);
    let (tx, _rx) = std::sync::mpsc::channel();
    realm.presence.open(12, tx);
    let mut back = log_in_as(&mut realm, 12, away);
    let reply = realm.handle(&mut back, "GI");
    assert!(
        reply.messages.contains(&ServerMessage::TurnStarted { id: playing_now, time_ms: 20_000 }),
        "{:?}",
        reply.messages
    );
}

#[test]
fn the_placement_starts_the_fight_by_itself_when_its_time_is_up() {
    let (mut realm, grid, from, group) = three_heroes();
    realm.clock_ms = 10_000_000;
    let (mut s1, tx1_rx) = {
        let (tx1, rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        (log_in_as(&mut realm, 1, 1), rx1)
    };
    realm.handle(&mut s1, "GI");
    realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
    realm.handle(&mut s1, "GKK1");
    let id = realm.fights.find_by_hero(1).expect("the fight");
    tx1_rx.try_iter().count();
    clock(&mut realm, 10_044_999);
    assert!(!realm.fights.get(id).unwrap().started, "not yet");
    clock(&mut realm, 10_045_000);
    assert!(realm.fights.get(id).unwrap().started, "the fight started by itself");
    let heard: Vec<ServerMessage> = tx1_rx.try_iter().collect();
    assert!(heard.contains(&ServerMessage::FightStarted), "{heard:?}");
    assert!(heard.contains(&ServerMessage::TurnStarted { id: 1, time_ms: 30_000 }), "{heard:?}");
}

#[test]
fn a_fight_that_the_clock_ends_gives_its_end_to_the_connected_characters() {
    let (mut realm, grid, from, group) = three_heroes();
    let (mut s1, mut s2, id, rx1) = fight_of_two(&mut realm, &grid, from, group);
    rx1.try_iter().count();
    disconnect(&mut realm, &mut s2);
    realm.handle(&mut s1, "Gt");
    // the first character is dead: the second one, away, is the only one left in its team
    for f in realm.fights.get_mut(id).unwrap().fighters.iter_mut().filter(|f| f.id == 1) {
        f.life = 0;
    }
    // the clock counts the away turns; the fight ends when the count is at zero (or before, if the monsters win)
    let mut t = 10_000_000;
    for _ in 0..25 {
        if realm.fights.get(id).is_none() {
            break;
        }
        clock(&mut realm, t);
        t += 32_000;
        clock(&mut realm, t);
        t += 1_000;
    }
    assert!(realm.fights.get(id).is_none(), "the fight is over");
    let heard: Vec<ServerMessage> = rx1.try_iter().collect();
    assert!(heard.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "{heard:?}");
    assert_eq!(ending_of(&heard).me, 1, "the header names the one it is for");
    assert!(realm.place_of(1).is_some(), "the connected character goes back to its map");
}

#[test]
fn the_sixth_disconnection_that_ends_the_fight_gives_its_end_to_the_connected_characters() {
    let (mut realm, grid, from, group) = three_heroes();
    let (mut s1, mut s2, id, rx1) = fight_of_two(&mut realm, &grid, from, group);
    // the first character is dead; it passes its turn, and the second one is the only one left
    for f in realm.fights.get_mut(id).unwrap().fighters.iter_mut().filter(|f| f.id == 1) {
        f.life = 0;
    }
    realm.handle(&mut s1, "Gt");
    rx1.try_iter().count();
    for conn in 10..15 {
        disconnect(&mut realm, &mut s2);
        if realm.fights.get(id).is_none() {
            break;
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(conn, tx);
        s2 = log_in_as(&mut realm, conn, 2);
        realm.handle(&mut s2, "GI");
    }
    if realm.fights.get(id).is_some() {
        disconnect(&mut realm, &mut s2);
    }
    assert!(realm.fights.get(id).is_none(), "the fight is over");
    let heard: Vec<ServerMessage> = rx1.try_iter().collect();
    assert!(heard.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "{heard:?}");
    assert_eq!(ending_of(&heard).me, 1, "the header names the one it is for");
}

#[test]
fn a_lost_fight_puts_the_same_group_back_on_its_map_and_the_others_there_are_told() {
    let (mut realm, grid, from, group) = group_realm();
    let map = realm.start.0;
    let (tx1, _rx1) = std::sync::mpsc::channel();
    realm.presence.open(1, tx1);
    let (tx2, rx2) = std::sync::mpsc::channel();
    realm.presence.open(2, tx2);
    let mut s1 = log_in(&mut realm, 1);
    realm.handle(&mut s1, "GI");
    let mut s2 = log_in(&mut realm, 2);
    realm.handle(&mut s2, "GI");
    let walk = realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group))).messages;
    assert!(matches!(walk[0], ServerMessage::Movement { action: 1, .. }), "{walk:?}");
    realm.handle(&mut s1, "GKK1");
    assert!(realm.presence.group_hidden(map, GROUP_ID), "in the fight, so off the map");
    // the character loses its life: the fight ends at the next message (GE), and the group goes back
    let fight = realm.fights.get_mut(s1.fight.expect("the fight goes on")).expect("the fight goes on");
    let me = fight.heroes[0];
    for f in fight.fighters.iter_mut().filter(|f| f.id == me) {
        f.life = 0;
    }
    let ended = realm.handle(&mut s1, "Gt").messages;
    assert!(ended.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "{ended:?}");
    assert!(s1.fight.is_none(), "the fight is over");
    assert!(!realm.presence.group_hidden(map, GROUP_ID), "the lost group is back on its map");
    let npcs = Npcs::default();
    let back = realm.monsters.group(map, 0, 0, &realm.maps, &npcs).expect("the same group").actor;
    let heard: Vec<ServerMessage> = rx2.try_iter().collect();
    assert!(heard.contains(&ServerMessage::MapActors(vec![ActorChange::Enter(back)])), "{heard:?}");
}

#[test]
fn a_lost_fight_takes_ten_energy_for_each_level_and_says_so_before_the_end() {
    let (realm, id, ended) = lost_group_fight(energy::MAX_ENERGY);
    let loss = ended
        .iter()
        .position(|m| *m == ServerMessage::Info { code: "034".into(), params: Some("50".into()) })
        .expect("the loss is said");
    let end = ended.iter().position(|m| matches!(m, ServerMessage::FightEnded { .. })).expect("the end");
    assert!(loss < end, "the loss comes before the end: {ended:?}");
    assert_eq!(realm.characters.get(id).unwrap().energy, 9950);
    let sheet = sheet_of(&ended);
    assert_eq!(sheet.energy(), Some((9950, 10_000)));
    assert_eq!(sheet.life().map(|(now, _)| now), Some(1), "a loser with energy keeps one point of life");
}

#[test]
fn a_loser_with_energy_goes_back_to_its_save_point_and_enters_it_on_asking_for_the_map() {
    let (mut realm, id, ended, mut s1) = lost_group_fight_from(energy::MAX_ENERGY, Some((1002, 77)));
    let end = ended.iter().position(|m| matches!(m, ServerMessage::FightEnded { .. })).expect("the end");
    let arrival = ended
        .iter()
        .position(|m| matches!(m, ServerMessage::MapData { map: MapId(1002), .. }))
        .expect("the map of the save point is sent");
    assert!(end < arrival, "the map change comes after the end: {ended:?}");
    assert_eq!(realm.places.lock().unwrap().get(&id).copied(), Some((1002, 77)));
    assert_eq!(s1.place, Some((1002, 77)), "the session of the loser takes the save point");
    let entered = realm.handle(&mut s1, "GI").messages;
    assert!(entered.iter().any(|m| matches!(m, ServerMessage::MapActors(_))), "{entered:?}");
    assert_eq!(s1.place, Some((1002, 77)));
}

#[test]
fn a_loser_left_dead_by_energy_stays_on_the_fight_map() {
    let (realm, id, ended, s1) = lost_group_fight_from(30, Some((1002, 77)));
    assert_eq!(realm.characters.get(id).unwrap().energy, energy::DEAD);
    assert!(!ended.iter().any(|m| matches!(m, ServerMessage::MapData { map: MapId(1002), .. })), "{ended:?}");
    assert_eq!(s1.place.map(|p| p.0), Some(1001));
    assert_eq!(realm.places.lock().unwrap().get(&id).map(|p| p.0), Some(1001));
}

#[test]
fn a_loss_that_empties_the_energy_gives_the_death_packets_and_the_dead_figure() {
    let (realm, id, ended, _) = lost_group_fight_from(30, None);
    assert!(ended.contains(&ServerMessage::AccountRights("3K".into())), "{ended:?}");
    assert!(ended.contains(&ServerMessage::Dead), "{ended:?}");
    let c = realm.characters.get(id).unwrap();
    assert_eq!(super::figure(c), SpriteId(u32::from(c.breed.0) * 10 + 3));
}

#[test]
fn the_dead_ask_to_be_ghosts_and_a_character_with_energy_is_ignored() {
    let (mut realm, id, _, mut s1) = lost_group_fight_from(30, None);
    let asked = realm.handle(&mut s1, "F").messages;
    assert!(asked.contains(&ServerMessage::AccountRights("6bk".into())), "{asked:?}");
    assert_eq!(realm.characters.get(id).unwrap().energy, 0);
    assert_eq!(super::figure(realm.characters.get(id).unwrap()), SpriteId(8004));
    let (mut living, living_id, _, mut alive) = lost_group_fight_from(9950, None);
    assert!(living.handle(&mut alive, "F").messages.is_empty());
    assert_eq!(living.characters.get(living_id).unwrap().energy, 9900);
}

#[test]
fn entering_the_game_tells_a_dead_or_a_ghost_its_state() {
    for (energy, expected) in [
        (energy::DEAD, vec![ServerMessage::AccountRights("3K".into()), ServerMessage::Dead]),
        (0, vec![ServerMessage::AccountRights("6bk".into())]),
    ] {
        let (mut realm, _, _) = walking();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let id = realm.characters.named("Bow").unwrap().id;
        realm.characters.set_energy(id, energy);
        let (_s1, entered) = log_in_entry(&mut realm, 1);
        for message in &expected {
            assert!(entered.contains(message), "energy {energy}: {entered:?}");
        }
    }
}

#[test]
fn the_phoenix_statue_brings_a_ghost_back_with_one_life_and_no_other_cell_does() {
    let (mut realm, _, _) = walking();
    realm.maps = MapIndex::with(&[(8534, "synthetic", "")]);
    let (tx1, _rx1) = std::sync::mpsc::channel();
    realm.presence.open(1, tx1);
    let id = realm.characters.named("Bow").unwrap().id;
    realm.characters.set_energy(id, 0);
    realm.places.lock().unwrap().insert(id, (8534, 252));
    let mut s1 = log_in(&mut realm, 1);
    realm.handle(&mut s1, "GI");
    assert!(realm.handle(&mut s1, "GA500253;0").messages.is_empty(), "another cell");
    assert_eq!(realm.characters.get(id).unwrap().energy, 0);
    let back = realm.handle(&mut s1, "GA500252;0").messages;
    assert!(back.contains(&ServerMessage::AccountRights("6bk".into())), "{back:?}");
    assert_eq!(realm.characters.get(id).unwrap().energy, 1000);
    assert_eq!(realm.characters.get(id).unwrap().life, Some(1));
    assert!(realm.handle(&mut s1, "GA500252;0").messages.is_empty(), "a living character is not brought back");
}

#[test]
fn a_loss_that_empties_the_energy_leaves_the_character_dead_by_energy() {
    let (realm, id, ended) = lost_group_fight(30);
    assert_eq!(realm.characters.get(id).unwrap().energy, energy::DEAD);
    assert!(ended.contains(&ServerMessage::Info { code: "034".into(), params: Some("50".into()) }), "{ended:?}");
    assert_eq!(sheet_of(&ended).energy(), Some((energy::DEAD, 10_000)));
}

#[test]
fn the_sheet_of_a_character_grows_with_its_level_and_keeps_its_life_after_a_fight() {
    let mut c = Character {
        id: CharacterId(1),
        account: "conta".into(),
        name: "Bow".into(),
        breed: BreedId(2),
        gender: 0,
        level: 5,
        colors: [Color(Some(1)), Color(Some(2)), Color::NONE],
        place: None,
        life: None,
        xp: None,
        kamas: 0,
        capital: 0,
        spell_points: 0,
        vitality: 0,
        base_traits: [0; 6],
        spell_levels: Vec::new(),
        energy: energy::MAX_ENERGY,
        save_point: None,
        group: -1,
        mount_share: 0,
        standing: Default::default(),
        full_morph: None,
        jobs: Vec::new(),
    };
    let none = Bonus::default();
    assert_eq!(
        hero_of(&c, &none),
        Hero {
            life: 70,
            max_life: 70,
            ap: 6,
            mp: 3,
            prospecting: 100,
            // the initiative of the fight (stat 174) comes from the life and the characteristics: (70 - 55) / 4
            stats: crate::formulas::FightStats::default().with(174, 3),
            class_mods: Vec::new(),
            weapon: None,
            line: fighter_line(&c, &none, 5, 70),
        },
        "level 5: 50 plus 5 per level above 1"
    );
    c.life = Some(20);
    assert_eq!(hero_of(&c, &none).life, 20, "the life left after the last fight");
    c.level = 100;
    c.life = None;
    assert_eq!(
        hero_of(&c, &none),
        Hero {
            life: 545,
            max_life: 545,
            ap: 7,
            mp: 3,
            prospecting: 100,
            stats: crate::formulas::FightStats::default().with(174, 122),
            class_mods: Vec::new(),
            weapon: None,
            line: fighter_line(&c, &none, 100, 545),
        },
        "level 100: one more AP"
    );
}

#[test]
fn a_random_group_that_comes_back_never_stands_on_the_cell_of_a_group_present_and_keeps_that_cell() {
    use retro_game::grid::{Grid, GridCell};
    // four walkable cells and three random groups: the regeneration of the whole map would often land on a group present
    let mut cells = vec![GridCell { active: false, movement: 0, ..Default::default() }; 510];
    for c in [120, 121, 122, 123] {
        cells[c] = GridCell { active: true, movement: 2, ..Default::default() };
    }
    let mut maps = MapIndex::with(&[(5001, "synthetic", "ab")]);
    maps.set_grid(5001, Grid { width: 15, height: 17, cells });
    let table = crate::monsters::Table::parse("9002:1:7002:120:ffffff:-1:-1:4\n", "5001:3:3:-1:8:9002,1\n")
        .unwrap()
        .with_sheets("9002:1:4:60:6:3:5:0,0,0,0,0,0,0:\n")
        .unwrap();
    let npcs = Npcs::default();
    let monsters = Monsters::place(&table, &maps, &npcs);
    let mut presence = Presence::default();
    let mut now = 100;
    for round in 0..30 {
        let won = group_id(round % 3);
        presence.group_won(5001, won, now, 10);
        now += 10;
        assert_eq!(respawn_groups(now, &monsters, &maps, &npcs, &mut presence), vec![(5001, won)]);
        let groups = visible_groups_of(&monsters, &maps, &npcs, &presence, 5001);
        assert_eq!(groups.len(), 3, "round {round}: all three are on the map");
        let cells: HashSet<i32> = groups.iter().map(|g| g.cell).collect();
        assert_eq!(cells.len(), 3, "round {round}: the group that came back is not on a group present: {groups:?}");
        let back = groups.iter().find(|g| g.id == won).unwrap();
        assert_eq!(presence.group_cell(5001, won), Some(back.cell), "the cell drawn is kept");
        assert_eq!(back.actor.cell().map(|c| c.0 as i32), Some(back.cell), "the actor is on that cell");
    }
}

#[test]
fn a_random_group_that_comes_back_never_stands_on_the_cell_of_a_character_on_the_map() {
    use retro_game::grid::{Grid, GridCell};
    // two walkable cells and one random group: a character on one of them leaves the other as the only free cell
    let mut cells = vec![GridCell { active: false, movement: 0, ..Default::default() }; 510];
    for c in [120, 121] {
        cells[c] = GridCell { active: true, movement: 2, ..Default::default() };
    }
    let mut maps = MapIndex::with(&[(5001, "synthetic", "ab")]);
    maps.set_grid(5001, Grid { width: 15, height: 17, cells });
    let table = crate::monsters::Table::parse("9002:1:7002:120:ffffff:-1:-1:4\n", "5001:1:1:-1:8:9002,1\n")
        .unwrap()
        .with_sheets("9002:1:4:60:6:3:5:0,0,0,0,0,0,0:\n")
        .unwrap();
    let npcs = Npcs::default();
    let monsters = Monsters::place(&table, &maps, &npcs);
    let mut presence = Presence::default();
    let (tx, _rx) = std::sync::mpsc::channel();
    presence.open(77, tx);
    for stand in [120, 121] {
        let hero = retro_protocol::map::Actor::character(
            9,
            "Hero",
            2,
            0,
            CellId(stand),
            1,
            retro_protocol::ids::SpriteId(2),
            [Color::NONE; 3],
            &[],
        );
        presence.enter(77, 5001, CharacterId(9), hero);
        let mut now = 100;
        for round in 0..20 {
            presence.group_won(5001, GROUP_ID, now, 10);
            now += 10;
            respawn_groups(now, &monsters, &maps, &npcs, &mut presence);
            let back = visible_groups_of(&monsters, &maps, &npcs, &presence, 5001);
            assert_eq!(back.len(), 1, "round {round}: the group is back");
            assert_ne!(back[0].cell, i32::from(stand), "round {round}: the group is not under the character");
        }
    }
}

/// "Bow" wearing a sword (model 8201: 4 AP, range 1 to 1, a neutral line of 20 to 20) in a fight that has started, with
/// one monster left (10 life) next to it; returns the realm, the session and that cell.
fn bow_with_a_sword_in_a_started_fight(with_sheet: bool) -> (Realm, Session, i32) {
    let (mut realm, grid, from, group) = group_realm();
    realm.items = ItemTable::parse("8201:6:1:1:10:1:64#14#14#0#1d1+19\n").unwrap();
    if with_sheet {
        realm.items = realm.items.clone().with_weapons("8201:4:1:1:0:0:0:0\n").unwrap();
    }
    let sword = realm.inventories.give("Bow", 8201, 1, "64#14#14#0#1d1+19");
    assert!(realm.inventories.set_position("Bow", sword, Some(slot::WEAPON)));
    let (tx1, _rx1) = std::sync::mpsc::channel();
    realm.presence.open(1, tx1);
    let mut s1 = log_in(&mut realm, 1);
    realm.handle(&mut s1, "GI");
    realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
    realm.handle(&mut s1, "GKK1");
    realm.handle(&mut s1, "GR1");
    let me = realm.fights.get(s1.fight.expect("the fight goes on")).expect("the fight").heroes[0];
    let mine = realm.fights.get(s1.fight.unwrap()).unwrap().cell_of(me);
    let monster_cell = grid.neighbor(mine, 1, true);
    let fight = realm.fights.get_mut(s1.fight.unwrap()).unwrap();
    for f in fight.fighters.iter_mut().filter(|f| f.team == 1) {
        f.life = 0;
    }
    let target = fight.fighters.iter_mut().find(|f| f.team == 1).expect("a monster");
    target.cell = monster_cell;
    target.life = 10;
    (realm, s1, monster_cell)
}

#[test]
fn the_weapon_worn_strikes_with_ga303_and_the_fight_ends_when_the_last_foe_falls() {
    let (mut realm, mut s1, cell) = bow_with_a_sword_in_a_started_fight(true);
    let struck = realm.handle(&mut s1, &format!("GA303{cell}")).messages;
    assert!(
        struck
            .iter()
            .any(|m| matches!(m, ServerMessage::GameAction { kind: 303, fields, .. } if fields[1] == cell.to_string())),
        "{struck:?}"
    );
    assert!(struck.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "{struck:?}");
    assert!(s1.fight.is_none(), "the fight is over");
}

#[test]
fn gq_in_a_started_fight_against_monsters_gives_it_up_and_the_character_is_out_of_it() {
    let (mut realm, mut s1, _) = bow_with_a_sword_in_a_started_fight(true);
    let reply = realm.handle(&mut s1, "GQ").messages;
    assert!(reply.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "{reply:?}");
    assert!(s1.fight.is_none(), "the character is out of the fight");
    assert!(realm.fights.find_by_hero(1).is_none(), "and a login does not put it back");
    assert!(realm.fights.get(1).is_none(), "the fight is over");
}

#[test]
fn placement_cells_the_map_does_not_let_a_fighter_stand_on_are_dropped_and_a_team_left_empty_falls_back() {
    let (mut realm, grid, from, group) = group_realm();
    let map = realm.start.0;
    let blocked = (0..grid.count() as i32).find(|&c| !grid.walkable(c, true)).expect("a cell nobody can stand on");
    // the table lists a team on cells of the map that are not walkable (a source that does not match the map file)
    realm.presence.edits.set_places(map, Some([vec![blocked, from], vec![blocked]]));
    assert_eq!(world_of(&mut realm).fight_places_in_use(map), None, "a team with no walkable cell: no placement cells");
    realm.presence.edits.set_places(map, Some([vec![blocked, from], vec![group, blocked]]));
    assert_eq!(world_of(&mut realm).fight_places_in_use(map), Some([vec![from], vec![group]]));
    assert_eq!(world_of(&mut realm).fight_places(map), Some([vec![blocked, from], vec![group, blocked]]));
}

#[test]
fn a_model_without_a_weapon_sheet_strikes_with_the_fist_spell() {
    let (mut realm, mut s1, cell) = bow_with_a_sword_in_a_started_fight(false);
    let struck = realm.handle(&mut s1, &format!("GA303{cell}")).messages;
    assert!(!struck.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 303, .. })), "{struck:?}");
    assert!(
        struck
            .iter()
            .any(|m| matches!(m, ServerMessage::GameAction { kind: 300, fields, .. } if fields[1].starts_with("0,"))),
        "the fist is the spell 0: {struck:?}"
    );
}

/// Bow loses a group fight wearing a sword (type 6) whose effects are `worn`, and keeping `bag` in the bag.
fn lost_fight_with_sword(worn: &str, bag: &str) -> (Realm, u32, u32, Vec<ServerMessage>) {
    let (mut realm, grid, from, group) = group_realm();
    realm.items = ItemTable::parse("8001:6:1:1:10:1:\n").unwrap();
    let weapon = realm.inventories.give("Bow", 8001, 1, worn);
    assert!(realm.inventories.set_position("Bow", weapon, Some(slot::WEAPON)));
    let spare = realm.inventories.give("Bow", 8001, 1, bag);
    let (tx1, _rx1) = std::sync::mpsc::channel();
    realm.presence.open(1, tx1);
    let mut s1 = log_in(&mut realm, 1);
    realm.handle(&mut s1, "GI");
    realm.characters.set_energy(realm.characters.named("Bow").unwrap().id, energy::MAX_ENERGY);
    realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
    realm.handle(&mut s1, "GKK1");
    let fight = realm.fights.get_mut(s1.fight.expect("the fight goes on")).expect("the fight goes on");
    let me = fight.heroes[0];
    for fighter in fight.fighters.iter_mut().filter(|fighter| fighter.id == me) {
        fighter.life = 0;
    }
    let ended = realm.handle(&mut s1, "Gt").messages;
    (realm, weapon, spare, ended)
}

#[test]
fn a_lost_fight_spends_one_resistance_of_the_worn_weapon_and_leaves_the_bag_alone() {
    let (realm, weapon, spare, ended) = lost_fight_with_sword("32c#0#0#0#2,76#5#0#0#0d0+5", "32c#0#0#0#5");
    let objects = realm.inventories.of("Bow");
    let worn = objects.iter().find(|item| item.id == weapon).expect("the sword stays");
    assert_eq!(worn.effects, "32c#0#0#0#1,76#5#0#0#0d0+5");
    assert_eq!(worn.position, Some(slot::WEAPON));
    assert_eq!(objects.iter().find(|item| item.id == spare).unwrap().effects, "32c#0#0#0#5");
    assert!(ended.iter().any(
        |message| matches!(message, ServerMessage::ItemsChanged(items) if items.iter().any(|item| item.id == weapon))
    ));
    assert!(!ended.iter().any(|message| matches!(message, ServerMessage::Info { code, .. } if code == "160")));
}

#[test]
fn a_weapon_whose_resistance_reaches_zero_leaves_with_the_notice() {
    let (realm, weapon, spare, ended) = lost_fight_with_sword("32c#0#0#0#1", "32c#0#0#0#4");
    assert!(realm.inventories.of("Bow").iter().all(|item| item.id != weapon), "the sword is gone");
    assert_eq!(realm.inventories.of("Bow").iter().find(|item| item.id == spare).unwrap().effects, "32c#0#0#0#4");
    assert!(ended.contains(&ServerMessage::ItemRemoved(weapon)), "{ended:?}");
    assert!(ended.contains(&ServerMessage::Info { code: "160".into(), params: None }), "{ended:?}");
}

#[test]
fn a_won_fight_that_gives_an_item_sends_the_new_weight() {
    won_fight_with_a_drop(false);
}

#[test]
fn a_won_drop_that_stacks_onto_a_bag_item_sends_its_new_quantity() {
    let (ended, stack) = won_fight_with_a_drop(true);
    let stack = stack.expect("the stack");
    assert!(
        ended
            .iter()
            .any(|m| matches!(m, ServerMessage::ItemQuantity { id, quantity } if *id == stack && *quantity > 5)),
        "{ended:?}"
    );
    assert!(!ended.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))), "{ended:?}");
}

/// Wins a fight whose monster always drops the item 9101, with the bag already holding five of it or not.
fn won_fight_with_a_drop(stacked: bool) -> (Vec<ServerMessage>, Option<u32>) {
    let (mut realm, grid, from, _) = group_realm();
    let map = realm.start.0;
    let table = crate::monsters::Table::parse(
        "9001:1:7001:100:a1120a:-1:501c1c:3\n9002:1:7002:120:ffffff:-1:-1:4\n",
        &format!("{map}:3:3:-1:8:9001,1|9002,1\n"),
    )
    .unwrap()
    .with_sheets("9001:1:3:50:6:3:10:0,0,0,0,0,0,0:\n9002:1:4:60:6:3:5:0,0,0,0,0,0,0:\n")
    .unwrap()
    .with_rewards("9001:1:200:50:70\n9002:1:300:10:10\n")
    .unwrap()
    .with_drops("9001:9101:-1::100:100,0,0,0,0\n")
    .unwrap();
    realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &Npcs::default());
    realm.items = ItemTable::parse("9101:12:1:7:1::\n").unwrap();
    let stack = stacked.then(|| realm.inventories.add("Bow", 9101, 5, ""));
    let group = realm.monsters.group(map, 0, 0, &realm.maps, &Npcs::default()).unwrap().cell;
    let (tx1, _rx1) = std::sync::mpsc::channel();
    realm.presence.open(1, tx1);
    let mut s1 = log_in(&mut realm, 1);
    realm.handle(&mut s1, "GI");
    realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
    realm.handle(&mut s1, "GKK1");
    let fight = realm.fights.get_mut(s1.fight.expect("the fight goes on")).expect("the fight goes on");
    for fighter in fight.fighters.iter_mut().filter(|fighter| fighter.team == 1) {
        fighter.life = 0;
    }
    let ended = realm.handle(&mut s1, "Gt").messages;
    let bag = realm.inventories.of("Bow");
    // the new object is told after the end (`OAKO`) and before the weight
    let added =
        ended.iter().position(|m| matches!(m, ServerMessage::ItemsAdded(v) if v.iter().any(|i| i.model == 9101)));
    let end = ended.iter().position(|m| matches!(m, ServerMessage::FightEnded { .. }));
    let weight = ended.iter().position(|m| matches!(m, ServerMessage::Pods { .. }));
    if !stacked {
        assert!(end < added && added < weight, "{ended:?}");
    }
    let quantity: u32 = bag.iter().filter(|item| item.model == 9101).map(|item| item.quantity).sum();
    assert!(quantity >= 1, "the drop is in the bag");
    let used = i64::from(quantity) * 7;
    let pods =
        ended.iter().position(|message| matches!(message, ServerMessage::Pods { used: u, max: 10000 } if *u == used));
    let ge = ended.iter().position(|message| matches!(message, ServerMessage::FightEnded { .. }));
    assert!(ge.is_some_and(|end| pods.is_some_and(|weight| weight > end)), "{ended:?}");
    (ended, stack)
}

/// A level 5 character of the sheet tests, with `intelligence` base points bought with capital.
fn bought_intelligence(intelligence: u32) -> Character {
    Character {
        id: CharacterId(1),
        account: "conta".into(),
        name: "Bow".into(),
        breed: BreedId(2),
        gender: 0,
        level: 5,
        colors: [Color(Some(1)), Color(Some(2)), Color::NONE],
        place: None,
        life: None,
        xp: None,
        kamas: 0,
        capital: 0,
        spell_points: 0,
        vitality: 0,
        base_traits: [0, 0, 0, 0, 0, intelligence],
        spell_levels: Vec::new(),
        energy: energy::MAX_ENERGY,
        save_point: None,
        group: -1,
        mount_share: 0,
        standing: Default::default(),
        full_morph: None,
        jobs: Vec::new(),
    }
}

#[test]
fn base_points_bought_with_capital_join_the_fight_stats_and_zero_leaves_them_untouched() {
    let none = Bonus::default();
    let untouched = hero_of(&bought_intelligence(0), &none).stats;
    assert_eq!((untouched.get(126), untouched.get(118), untouched.get(123), untouched.get(119)), (0, 0, 0, 0));
    let mut c = bought_intelligence(30);
    c.base_traits[0] = 4;
    let worn = Bonus { stats: crate::formulas::FightStats::default().with(126, 10), ..Bonus::default() };
    let stats = hero_of(&c, &worn).stats;
    assert_eq!((stats.get(126), stats.get(118), stats.get(123)), (40, 4, 0), "worn plus base, per characteristic");
}

#[test]
fn a_boosted_intelligence_makes_the_same_fire_spell_hit_harder_in_the_same_fight() {
    use crate::fight::{placement_cells, Fight};
    use crate::spells::{SpellTable, Starting};
    use retro_game::grid::{Grid, GridCell};
    let grid =
        Grid { width: 15, height: 17, cells: vec![GridCell { active: true, movement: 2, ..Default::default() }; 510] };
    let sheet = crate::monsters::Sheet {
        look: Default::default(),
        level: 3,
        life: 500,
        ap: 6,
        mp: 3,
        initiative: 1,
        resistances: [0; 7],
        characteristics: None,
        numbers: None,
        spells: Vec::new(),
        reward: Default::default(),
        drops: Vec::new(),
        ia: 1,
    };
    // spell 141 at level 1: fire damage of 1d5+4 (effect 99; 97 would be earth)
    let table = SpellTable::parse("141:1:3:1:1:0:99,5,9,0,0,1d5+4\n").unwrap();
    let known = [Starting { spell: 141, level: 1, place: 1 }];
    let taken = |intelligence: u32| {
        let hero = hero_of(&bought_intelligence(intelligence), &Bonus::default());
        let cells = placement_cells(&grid, |_| false);
        let mut fight = Fight::new(&grid, 1, 200, 150, hero, &[(9001, 1, sheet.clone())], &cells).unwrap();
        fight.set_ready(1, true);
        let target = grid.neighbor(200, 1, true);
        fight.fighters.iter_mut().find(|f| f.id != 1).unwrap().cell = target;
        let foe = fight.fighters.iter().find(|f| f.id != 1).unwrap().id;
        let before = fight.fighters.iter().find(|f| f.id == foe).unwrap().life;
        fight.cast(1, &grid, 141, target, &table, &known);
        before - fight.fighters.iter().find(|f| f.id == foe).unwrap().life
    };
    let (plain, boosted) = (taken(0), taken(100));
    assert!(plain > 0, "the spell hurts: {plain}");
    assert!(boosted > plain, "100 points of intelligence: {boosted} against {plain}");
}

#[test]
fn a_walk_fights_the_first_group_of_the_map_that_reaches_its_end_cell() {
    let line = |a: i32, b: i32| (a - b).abs();
    // groups on 100, 101 and 300 with no reach: only the one on the end cell meets the walk, a neighbour does not
    let quiet = [(100, 0), (101, 0), (300, 0)];
    assert_eq!(picked_group(&quiet, 101, line), Some(1));
    assert_eq!(picked_group(&quiet, 102, line), None, "next to a group with no reach nothing happens");
    // a group that reaches two cells takes a walk that ends two cells off; the first of the map wins
    let reaching = [(100, 2), (101, 2), (300, 0)];
    assert_eq!(picked_group(&reaching, 102, line), Some(0));
    assert_eq!(picked_group(&reaching, 200, line), None, "no group within reach");
}

/// Level 5 "Bow" of the realm with three invented worn objects: a hat (life and vitality), a ring (strength and damage)
/// and a belt (flat and percent neutral resistance); `worn` false leaves them in the bag.
fn bow_wearing(worn: bool) -> (Hero, Bonus) {
    let (mut realm, _grid, _from) = walking();
    realm.items = ItemTable::parse("8101:16:1:1:10:6:\n8102:9:1:1:10:2:\n8103:10:1:1:10:3:\n").unwrap();
    for (model, effects, place) in [
        (8101, "6e#64#0#0,7d#32#0#0", slot::HAT),
        (8102, "76#32#0#0,70#a#0#0", slot::RING_LEFT),
        (8103, "f1#a#0#0,d6#14#0#0", slot::BELT),
    ] {
        let id = realm.inventories.give("Bow", model, 1, effects);
        if worn {
            assert!(realm.inventories.set_position("Bow", id, Some(place)));
        }
    }
    let c = realm.characters.named("Bow").unwrap().clone();
    let bonus = worn_bonus(&c, &realm.inventories, &realm.items);
    (hero_of(&c, &bonus), bonus)
}

#[test]
fn worn_objects_change_the_fighter_life_damage_and_resistances_in_the_fight() {
    use crate::fight::{placement_cells, Fight, FIRST_MONSTER_ID};
    use crate::spells::{SpellTable, Starting};
    use retro_game::grid::{Grid, GridCell};
    let grid =
        Grid { width: 15, height: 17, cells: vec![GridCell { active: true, movement: 2, ..Default::default() }; 510] };
    let sheet = crate::monsters::Sheet {
        look: Default::default(),
        level: 3,
        life: 5000,
        ap: 3,
        mp: 0,
        initiative: 1,
        resistances: [0; 7],
        characteristics: None,
        numbers: None,
        spells: vec![(7, 1)],
        reward: Default::default(),
        drops: Vec::new(),
        ia: 1,
    };
    // spell 141: the character's earth hit of 1d5+4; spell 7: the monster's neutral melee hit of 40 to 40
    let table = SpellTable::parse("141:1:3:1:1:0:97,5,9,0,0,1d5+4\n7:1:3:1:1:0:100,40,40\n")
        .unwrap()
        .with_types("7:0\n141:0\n")
        .unwrap();
    let known = [Starting { spell: 141, level: 1, place: 1 }];
    // (life at most, life of the monster after the hero's hit, life of the hero after the monster's hit)
    let play = |worn: bool| {
        let (hero, _) = bow_wearing(worn);
        let max_life = hero.max_life;
        let cells = placement_cells(&grid, |_| false);
        let mut fight = Fight::new(&grid, 1, 200, 150, hero, &[(9001, 1, sheet.clone())], &cells).unwrap();
        fight.set_ready(1, true);
        let target = grid.neighbor(200, 3, true);
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().cell = target;
        fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().ap = 3;
        fight.cast(1, &grid, 141, target, &table, &known);
        let foe = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID).unwrap().life;
        let before = fight.fighters.iter().find(|f| f.id == 1).unwrap().life;
        fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().mp = 0;
        fight.pass(1, &grid, &table);
        let after = fight.fighters.iter().find(|f| f.id == 1).unwrap().life;
        (max_life, 5000 - foe, before - after)
    };
    let ((plain_life, plain_dealt, plain_taken), (worn_life, worn_dealt, worn_taken)) = (play(false), play(true));
    assert_eq!(worn_life, plain_life + 150, "the hat's life 100 and vitality 50 join the life at most");
    assert!(worn_dealt > plain_dealt, "strength 50 and damage 10: {worn_dealt} against {plain_dealt}");
    assert!(worn_taken > 0 && worn_taken < plain_taken, "resistances 10 and 20%: {worn_taken} against {plain_taken}");
}

#[test]
fn class_pieces_worn_on_the_armour_positions_give_the_spell_changes_and_a_spell_keeps_the_first_one() {
    use crate::fight::ClassMod;
    let (mut realm, _grid, _from) = walking();
    // the models carry the values (`id#spell#_#value`, hexadecimal): the hat has 287 for spell 145 by 25 and 285 for spell
    // 154 by 1; the ring another change for spell 145 and one for spell 141; the weapon one that the game never reads
    realm.items = ItemTable::parse(
        "8201:16:40:1:10:6:11f#91#0#19#0d0+145,11d#9a#0#1#0d0+154\n\
         8202:9:1:1:10:2,4:119#91#0#1#0d0+145,119#8d#0#2#0d0+141\n\
         8203:6:1:1:10:1:119#8c#0#3#0d0+140\n",
    )
    .unwrap();
    // the objects' own texts have the value rolled away, as the shop gives them
    let hat = realm.inventories.give("Bow", 8201, 1, "11f#91#0#0#0d0+145,11d#9a#0#0#0d0+154");
    let ring = realm.inventories.give("Bow", 8202, 1, "119#91#0#0#0d0+145,119#8d#0#0#0d0+141");
    let weapon = realm.inventories.give("Bow", 8203, 1, "119#8c#0#0#0d0+140");
    for (id, place) in [(hat, slot::HAT), (ring, slot::RING_LEFT), (weapon, slot::WEAPON)] {
        assert!(realm.inventories.set_position("Bow", id, Some(place)));
    }
    let c = realm.characters.named("Bow").unwrap().clone();
    let mods = worn_bonus(&c, &realm.inventories, &realm.items).class_mods;
    // the rings come before the hat, so the ring's change for spell 145 is the one kept
    assert_eq!(
        mods,
        vec![
            ClassMod { spell: 145, effect: 281, value: 1 },
            ClassMod { spell: 141, effect: 281, value: 2 },
            ClassMod { spell: 154, effect: 285, value: 1 },
        ]
    );
    assert_eq!(hero_of(&c, &worn_bonus(&c, &realm.inventories, &realm.items)).class_mods, mods);
}

#[test]
fn the_ghost_is_told_where_the_statues_are_and_the_one_brought_back_is_told_there_are_none() {
    let (mut realm, id, _, mut s1) = lost_group_fight_from(30, None);
    let asked = realm.handle(&mut s1, "F").messages;
    assert!(asked.contains(&ServerMessage::PhoenixList(energy::PHOENIX_LIST.to_owned())), "{asked:?}");
    realm.characters.get_mut(id).unwrap().energy = 0;
    let (mut statue, _, _) = walking();
    statue.maps = MapIndex::with(&[(8534, "synthetic", "")]);
    let (tx1, _rx1) = std::sync::mpsc::channel();
    statue.presence.open(1, tx1);
    let sid = statue.characters.named("Bow").unwrap().id;
    statue.characters.set_energy(sid, 0);
    statue.places.lock().unwrap().insert(sid, (8534, 252));
    let mut s2 = log_in(&mut statue, 1);
    statue.handle(&mut s2, "GI");
    let back = statue.handle(&mut s2, "GA500252;0").messages;
    assert!(back.contains(&ServerMessage::PhoenixList(String::new())), "{back:?}");
}

/// A realm with Bow at 5000 energy in a tavern map (465), with a second map (10300) to leave to.
fn tavern_realm() -> (Realm, Session, CharacterId) {
    let (mut realm, _, _) = walking();
    realm.maps = MapIndex::with(&[(465, "synthetic", ""), (10300, "synthetic", "")]);
    let (tx1, _rx1) = std::sync::mpsc::channel();
    realm.presence.open(1, tx1);
    let id = realm.characters.named("Bow").unwrap().id;
    realm.characters.set_energy(id, 5000);
    realm.places.lock().unwrap().insert(id, (465, 300));
    let mut s = log_in(&mut realm, 1);
    realm.handle(&mut s, "GI");
    (realm, s, id)
}

#[test]
fn a_stay_in_a_tavern_gives_one_energy_a_second_when_the_character_leaves_for_another_map() {
    let (mut realm, mut s, id) = tavern_realm();
    assert!(realm.characters.tavern_since(id).is_some(), "the stay starts on the tavern map");
    assert_eq!(realm.characters.get(id).unwrap().energy, 5000);
    realm.clock_ms += 90_000;
    s.place = Some((10300, 300));
    let left = realm.handle(&mut s, "GI").messages;
    assert!(left.contains(&ServerMessage::Info { code: "092".into(), params: Some("90".into()) }), "{left:?}");
    assert_eq!(realm.characters.get(id).unwrap().energy, 5090);
    assert_eq!(realm.characters.tavern_since(id), None, "the stay is over");
}

#[test]
fn a_ghost_and_a_full_character_earn_nothing_in_a_tavern() {
    for energy in [0, energy::MAX_ENERGY] {
        let (mut realm, mut s, id) = tavern_realm();
        realm.characters.set_energy(id, energy);
        realm.characters.set_tavern(id, None);
        realm.handle(&mut s, "GI");
        assert_eq!(realm.characters.tavern_since(id), None, "energy {energy}");
    }
}

#[test]
fn an_object_with_the_energy_effect_gives_energy_up_to_the_maximum_and_is_spent() {
    let (mut realm, _, _) = walking();
    let mut s = enter(&mut realm);
    let id = s.selected.unwrap();
    let name = realm.characters.get(id).unwrap().name.clone();
    realm.characters.set_energy(id, 9800);
    let item = realm.inventories.give(&name, 9003, 2, &format!("{:x}#c8#0#0#0d0+200", 139));
    let said = realm.handle(&mut s, &format!("OU{item}")).messages;
    assert_eq!(said[0], ServerMessage::ItemQuantity { id: item, quantity: 1 });
    assert_eq!(said.last(), Some(&ServerMessage::Info { code: "07".into(), params: Some("200".into()) }));
    assert_eq!(realm.characters.get(id).unwrap().energy, energy::MAX_ENERGY);
    assert!(realm.handle(&mut s, &format!("OU{item}")).messages.is_empty(), "full energy keeps the object");
}

#[test]
fn class_three_fights_with_a_prospection_of_120_and_the_others_with_100() {
    let (realm, _, _) = walking();
    let mut c = realm.characters.named("Bow").unwrap().clone();
    c.breed = BreedId(3);
    assert_eq!(hero_of(&c, &Bonus::default()).prospecting, 120);
    c.breed = BreedId(1);
    assert_eq!(hero_of(&c, &Bonus::default()).prospecting, 100);
}

#[test]
fn a_point_of_vitality_of_class_eleven_gives_two_life_for_one_capital_point() {
    let (mut realm, _, _) = walking();
    let mut s = enter(&mut realm);
    let id = s.selected.unwrap();
    {
        let c = realm.characters.get_mut(id).unwrap();
        c.breed = BreedId(11);
        c.grant_level_points(1);
    }
    let before = hero_of(realm.characters.get(id).unwrap(), &Bonus::default()).max_life;
    let capital = realm.characters.get(id).unwrap().capital;
    assert!(!realm.handle(&mut s, "AB11").messages.is_empty());
    let c = realm.characters.get(id).unwrap();
    assert_eq!(hero_of(c, &Bonus::default()).max_life, before + 2);
    assert_eq!(c.capital, capital - 1, "one capital point is spent");
}
