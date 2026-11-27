//! A script played through the application (`31-tutorial.md`), against the fake server and the synthetic pack: it
//! talks to the NPC and answers by clicking, as a player would; a step that cannot happen fails after its limit and
//! says why.

use client::app::{App, SilentPlayer};
use client::script::{carried, Goal, Outcome, Script};
use headless_client::fake_server::{FakeServer, WorldConfig, FIGHT_LOOT, GATHER_REWARD};
use retro_game::resources::Resources;
use retro_game::synthetic;
use retro_game::ui::{Event, Screen};
use std::time::{Duration, Instant};

fn sent(srv: &FakeServer, prefix: &str) -> Vec<String> {
    let p = format!("jogo:{prefix}");
    srv.received().into_iter().filter(|l| l.starts_with(&p)).collect()
}

/// The clock of the shop loops: real milliseconds since `started`. The script sends a request again after two seconds
/// without an answer, so its pauses must be measured on the same clock as the answer's arrival; a counted clock would
/// send the request again whenever the machine is slow to answer.
fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}

#[test]
fn talk_answer_and_fail_with_a_reason() {
    let pack = std::env::temp_dir().join(format!("client-script-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let mut script = Script::new(vec![
        Goal::Talk { npc: 1 },
        Goal::Answer { question: 1, answer: 1 },
        // the second question has no answers: this step cannot happen
        Goal::Answer { question: 2, answer: 9 },
    ]);
    script.step_limit_ms = 3000;

    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(20);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {:?}", script.log);
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(matches!(&outcome, Outcome::Failed(why) if why.contains("question: 2")), "{outcome:?}");
    assert_eq!(sent(&srv, "DC"), ["jogo:DC-1"]);
    assert_eq!(sent(&srv, "DR"), ["jogo:DR1|1"], "the answer went by a click on its box");
    let log = script.log.join("\n");
    assert!(log.contains("ok   Talk { npc: 1 }"), "{log}");
    assert!(log.contains("ok   Answer { question: 1, answer: 1 }"), "{log}");
    assert!(log.contains("answer 9 is not on question 2"), "{log}");
    assert!(log.contains("FALHA"), "{log}");
    assert!(app.unknown.is_empty(), "the fake server speaks only known messages: {:?}", app.unknown);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn walk_out_and_win_the_fight_by_clicks() {
    let pack = std::env::temp_dir().join(format!("client-script-fight-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let east = *synthetic::maps()[0].exits.keys().max().unwrap();
    let mut script = Script::new(vec![
        Goal::Exit { map: synthetic::MAPS[0], cell: east, to: synthetic::MAPS[1] },
        Goal::Fight { monster: 1 },
    ]);
    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(40);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {}", script.log.join("\n"));
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let log = script.log.join("\n");
    assert_eq!(outcome, Outcome::Finished, "{log}");
    assert!(log.contains("the fight started") && log.contains("ready") && log.contains("spell"), "{log}");
    assert!(log.contains("won"), "{log}");
    assert!(app.game.fight.is_none());
    // after the end the game is created again, and only then the map comes back
    let end_at = app.traffic.iter().position(|l| l.starts_with("< GE")).expect("the end");
    let gc_at = app.traffic.iter().skip(end_at).position(|l| l == "> GC1").expect("GC1 after the end") + end_at;
    assert!(app.traffic.iter().skip(gc_at).any(|l| l.starts_with("< GDM")), "the map after GC1");
    // the exit was not clicked again while standing on it (that click would open the emotes panel)
    assert!(app.ui.window.is_none(), "{:?}", app.ui.window.as_ref().map(|w| w.kind));
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn fight_again_until_the_bag_holds_enough() {
    let pack = std::env::temp_dir().join(format!("client-script-coleta-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let east = *synthetic::maps()[0].exits.keys().max().unwrap();
    let mut script = Script::new(vec![
        Goal::Exit { map: synthetic::MAPS[0], cell: east, to: synthetic::MAPS[1] },
        Goal::Collect { monster: 1, item: FIGHT_LOOT, count: 2, roam: vec![] },
    ]);
    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(60);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {}", script.log.join("\n"));
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let log = script.log.join("\n");
    assert_eq!(outcome, Outcome::Finished, "{log}");
    assert_eq!(log.matches("the fight started").count(), 2, "two fights: {log}");
    assert!(log.contains(&format!("in the bag: 1 of item {FIGHT_LOOT}")), "{log}");
    assert_eq!(client::script::carried(&app, FIGHT_LOOT), 2);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn a_goal_that_is_not_a_trip_is_not_skipped_when_starting_later() {
    let pack = std::env::temp_dir().join(format!("client-script-retoma-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let east = *synthetic::maps()[0].exits.keys().max().unwrap();
    // starting at the talk, on the map where an exit of the list starts: the talk is played, not skipped
    let mut script = Script::new(vec![
        Goal::Exit { map: 9999, cell: 1, to: synthetic::MAPS[0] },
        Goal::Talk { npc: 1 },
        Goal::Leave,
        Goal::Exit { map: synthetic::MAPS[0], cell: east, to: synthetic::MAPS[1] },
    ]);
    script.start_at(2);
    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(20);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {}", script.log.join("\n"));
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let log = script.log.join("\n");
    assert_eq!(outcome, Outcome::Finished, "{log}");
    assert!(log.contains("ok   Talk { npc: 1 }"), "{log}");
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn roam_the_maps_until_a_group_of_the_monster_shows() {
    let pack = std::env::temp_dir().join(format!("client-script-ronda-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let east = *synthetic::maps()[0].exits.keys().max().unwrap();
    let west = *synthetic::maps()[1].exits.keys().min().unwrap();
    // the group stands on the second map; the collect starts on the first, which has none
    let roam = vec![(synthetic::MAPS[0], east, synthetic::MAPS[1]), (synthetic::MAPS[1], west, synthetic::MAPS[0])];
    let mut script = Script::new(vec![Goal::Collect { monster: 1, item: FIGHT_LOOT, count: 1, roam }]);
    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(30);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {}", script.log.join("\n"));
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let log = script.log.join("\n");
    assert_eq!(outcome, Outcome::Finished, "{log}");
    assert!(log.contains("no group with the monster 1 here: goes to map 1002"), "{log}");
    assert_eq!(log.matches("the fight started").count(), 1, "{log}");
    assert_eq!(client::script::carried(&app, FIGHT_LOOT), 1);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn an_answer_without_a_dialog_is_not_given() {
    let pack = std::env::temp_dir().join(format!("client-script-resposta-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    // no talk before: the answer waits for its question and fails after its limit instead of passing
    let mut script = Script::new(vec![Goal::Answer { question: 1, answer: 1 }]);
    script.step_limit_ms = 1500;
    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(20);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {}", script.log.join("\n"));
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}: {}", script.log.join("\n"));
    assert!(sent(&srv, "DR").is_empty());
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn hunt_walks_to_the_monster_and_ends_with_the_won_fight() {
    let pack = std::env::temp_dir().join(format!("client-script-caca-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let east = *synthetic::maps()[0].exits.keys().max().unwrap();
    let west = *synthetic::maps()[1].exits.keys().min().unwrap();
    // the group stands on the second map; the collect starts on the first, which has none
    let roam = vec![(synthetic::MAPS[0], east, synthetic::MAPS[1]), (synthetic::MAPS[1], west, synthetic::MAPS[0])];
    let mut script = Script::new(vec![Goal::Hunt { monster: 1, roam }]);
    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(30);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {}", script.log.join("\n"));
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let log = script.log.join("\n");
    assert_eq!(outcome, Outcome::Finished, "{log}");
    assert!(log.contains("no group with the monster 1 here: goes to map 1002"), "{log}");
    assert_eq!(log.matches("the fight started").count(), 1, "{log}");
    assert_eq!(client::script::carried(&app, FIGHT_LOOT), 1);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn a_click_on_a_group_walks_onto_its_cell() {
    let pack = std::env::temp_dir().join(format!("client-script-grupo-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let east = *synthetic::maps()[0].exits.keys().max().unwrap();
    let mut script = Script::new(vec![Goal::Exit { map: synthetic::MAPS[0], cell: east, to: synthetic::MAPS[1] }]);
    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(20);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running
        || !app.game.actors.values().any(|a| a.kind == Some(retro_protocol::map::ActorKind::MonsterGroup))
    {
        assert!(Instant::now() < end, "script stuck: {}", script.log.join("\n"));
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() && outcome == Outcome::Running {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    // the server starts a fight when the character steps on the group: the path ends on the group's cell
    let group =
        app.game.actors.values().find(|a| a.kind == Some(retro_protocol::map::ActorKind::MonsterGroup)).unwrap().cell;
    let out = app.game.click_cell(group);
    let last = out.iter().find_map(|o| match o {
        retro_game::state::Output::Send(retro_protocol::ClientMessage::RequestMove(p)) => p.0.last().map(|s| s.cell.0),
        _ => None,
    });
    assert_eq!(last, Some(group as u16), "{out:?}");
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn a_console_line_goes_once_before_the_hunt() {
    let pack = std::env::temp_dir().join(format!("client-script-console-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let east = *synthetic::maps()[0].exits.keys().max().unwrap();
    let west = *synthetic::maps()[1].exits.keys().min().unwrap();
    // the group stands on the second map; the collect starts on the first, which has none
    let roam = vec![(synthetic::MAPS[0], east, synthetic::MAPS[1]), (synthetic::MAPS[1], west, synthetic::MAPS[0])];
    let mut script = Script::new(vec![Goal::Console("SPAWN 1,1,1".into()), Goal::Hunt { monster: 1, roam }]);
    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(30);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {}", script.log.join("\n"));
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let log = script.log.join("\n");
    assert_eq!(outcome, Outcome::Finished, "{log}");
    assert!(log.contains("no group with the monster 1 here: goes to map 1002"), "{log}");
    assert_eq!(log.matches("the fight started").count(), 1, "{log}");
    assert_eq!(client::script::carried(&app, FIGHT_LOOT), 1);
    assert_eq!(app.traffic.iter().filter(|l| *l == "> BASPAWN 1,1,1").count(), 1, "sent once");
    let _ = std::fs::remove_dir_all(&pack);
}

/// A walk to an exit must not cross another exit of the map (the server stops there and moves the character): the
/// script first stops on a path clear of them.
#[test]
fn a_walk_stops_short_of_crossing_another_exit() {
    use retro_game::grid::Grid;
    use retro_game::pathfinding::{find_path, PathOptions};
    let m = synthetic::maps().remove(0);
    let grid = Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    let (from, to) = (m.input, *m.exits.keys().max().unwrap());
    let direct = find_path(&grid, from, to, &PathOptions::default()).unwrap();
    let middle = direct[direct.len() / 2];
    let clear: std::collections::HashSet<i32> = std::collections::HashSet::new();
    assert_eq!(client::script::clear_stop(&grid, &clear, from, to), None, "nothing in the way");
    let exits: std::collections::HashSet<i32> = [middle].into_iter().collect();
    let stop = client::script::clear_stop(&grid, &exits, from, to).expect("a stop");
    assert_ne!(stop, middle);
    let to_stop = find_path(&grid, from, stop, &PathOptions::default()).unwrap();
    assert!(!to_stop.contains(&middle), "the way to the stop is clear: {to_stop:?}");
    let around = find_path(&grid, from, to, &PathOptions { occupied: exits, ..PathOptions::default() }).unwrap();
    assert!(around.contains(&stop), "the stop is on the clear path");
}

#[test]
fn harvest_gathers_until_the_bag_holds_the_count() {
    let pack = std::env::temp_dir().join(format!("client-script-colheita-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let mut script = Script::new(vec![Goal::Harvest { item: GATHER_REWARD.0, count: GATHER_REWARD.1 }]);
    script.step_limit_ms = 3000;

    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(20);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {:?}", script.log);
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(outcome, Outcome::Finished, "{:?}", script.log);
    assert!(carried(&app, GATHER_REWARD.0) >= GATHER_REWARD.1);
    assert_eq!(sent(&srv, "GA500").len(), 1, "one gathering was enough");
    let log = script.log.join("\n");
    assert!(log.contains("gathers on cell"), "{log}");
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn equip_wears_the_bag_item_at_the_position() {
    let pack = std::env::temp_dir().join(format!("client-script-equipar-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    // the fake bag holds one item of model 100 (id 1), not worn
    let mut script = Script::new(vec![Goal::Equip { model: 100, position: 1 }]);
    script.step_limit_ms = 3000;

    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(20);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {:?}", script.log);
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(outcome, Outcome::Finished, "{:?}", script.log);
    assert!(app.game.items.values().any(|i| i.model == 100 && i.position == Some(1)));
    assert_eq!(sent(&srv, "OM1|1").len(), 1, "one move was enough");
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn inventory_window_opens_and_the_bag_item_is_worn() {
    let pack = std::env::temp_dir().join(format!("client-script-inventory-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    // the fake bag holds one item of model 100 (id 1), not worn
    let mut script = Script::new(vec![Goal::Inventory, Goal::Equip { model: 100, position: 1 }]);
    script.step_limit_ms = 3000;

    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(20);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {:?}", script.log);
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(outcome, Outcome::Finished, "{:?}", script.log);
    assert!(app.game.items.values().any(|i| i.model == 100 && i.position == Some(1)));
    assert_eq!(sent(&srv, "OM1|1").len(), 1, "one move was enough");
    assert!(app.ui.window_is(retro_game::windows::Kind::Inventory), "the inventory window is open");
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn shop_goal_opens_the_npc_shop_and_buys_one_unit() {
    let pack = std::env::temp_dir().join(format!("client-script-loja-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    // the synthetic merchant is NPC 2 (it sells the hat, model 100, for ten kamas)
    let mut script = Script::new(vec![Goal::Shop { npc: 2 }, Goal::Buy { model: 100 }]);
    script.step_limit_ms = 6000;

    let started = Instant::now();
    let end = started + Duration::from_secs(20);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {:?}", script.log);
        let t = elapsed_ms(started);
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(outcome, Outcome::Finished, "{:?}", script.log);
    assert_eq!(sent(&srv, "ER"), ["jogo:ER0|-2"], "the menu's buy/sell asked for the shop");
    assert_eq!(sent(&srv, "EB"), ["jogo:EB100|1"], "one unit asked, once");
    let kamas = app.game.stats.as_ref().and_then(|s| s.kamas()).unwrap();
    assert_eq!(kamas, 90, "the hat cost ten kamas");
    // the fake bag holds one of the model already: the purchase makes two
    assert_eq!(carried(&app, 100), 2);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn shop_goal_sells_one_unit_and_closes_the_shop() {
    let pack = std::env::temp_dir().join(format!("client-script-venda-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let mut script =
        Script::new(vec![Goal::Shop { npc: 2 }, Goal::Buy { model: 100 }, Goal::Sell { model: 100 }, Goal::Close]);
    script.step_limit_ms = 6000;

    let started = Instant::now();
    let end = started + Duration::from_secs(20);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {:?}", script.log);
        let t = elapsed_ms(started);
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(outcome, Outcome::Finished, "{:?}", script.log);
    assert_eq!(sent(&srv, "EB"), ["jogo:EB100|1"], "one unit bought, once");
    assert_eq!(sent(&srv, "ES").len(), 1, "one unit sold, once");
    assert_eq!(sent(&srv, "EV"), ["jogo:EV"], "the shop left once");
    assert!(app.game.shop.is_none(), "the shop is gone");
    // the fake takes ten kamas for the hat and pays one kama per unit sold (the real server pays a tenth of the price)
    let kamas = app.game.stats.as_ref().and_then(|s| s.kamas()).unwrap();
    assert_eq!(kamas, 91, "ten kamas spent, one kama earned");
    // the fake bag held one of the model already: the purchase made two, the sale takes one back
    assert_eq!(carried(&app, 100), 1);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn trade_steps_ask_offer_kamas_and_confirm_until_the_trade_is_over() {
    use headless_client::fake_server::{FAKE_POTION_MODEL, NEIGHBOR_KAMAS};
    let pack = std::env::temp_dir().join(format!("client-script-troca-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let goals = client::script::item_script("trade:Vizinho+offer:999:1+kamas:10+ready").unwrap();
    assert_eq!(goals.len(), 4);
    let mut script = Script::new(goals);
    script.step_limit_ms = 6000;

    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(20);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    let mut potion_before = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {:?}", script.log);
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            potion_before.get_or_insert_with(|| carried(&app, FAKE_POTION_MODEL));
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(outcome, Outcome::Finished, "{:?}", script.log);
    assert_eq!(sent(&srv, "ER"), ["jogo:ER1|900"], "one request, to the neighbor");
    assert_eq!(sent(&srv, "EMO").len(), 1, "one item put in, once: {:?}", script.log);
    assert_eq!(sent(&srv, "EMG"), ["jogo:EMG10"], "the kamas, once");
    assert_eq!(sent(&srv, "EK").len(), 1, "one mark: the trade is confirmed and swapped");
    assert!(app.game.trade.is_none(), "the trade is over");
    let kamas = app.game.stats.as_ref().and_then(|s| s.kamas()).unwrap();
    assert_eq!(kamas, 100 - 10 + NEIGHBOR_KAMAS, "ten kamas out, five in");
    assert_eq!(carried(&app, FAKE_POTION_MODEL), potion_before.unwrap() - 1, "one potion out");
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn trade_steps_parse_and_refuse_what_they_cannot_mean() {
    use client::script::item_script;
    assert_eq!(
        item_script("trade:TrocaB+accept+ready").unwrap(),
        vec![Goal::Trade { name: "TrocaB".into() }, Goal::AcceptTrade, Goal::TradeReady]
    );
    assert_eq!(
        item_script("offer:1934:1+kamas:50").unwrap(),
        vec![Goal::Offer { model: 1934, quantity: 1 }, Goal::OfferKamas(50)]
    );
    assert!(item_script("offer:1934:0").is_err(), "a zero offer is no offer");
    assert!(item_script("kamas:-5").is_err(), "negative kamas are refused");
    assert!(item_script("trade:").is_err(), "a trade needs a name");
}
