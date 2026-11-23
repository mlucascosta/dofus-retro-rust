//! A script played through the application (`31-tutorial.md`), against the fake server and the synthetic pack: it
//! talks to the NPC and answers by clicking, as a player would; a step that cannot happen fails after its limit and
//! says why.

use client::app::{App, SilentPlayer};
use client::script::{Goal, Outcome, Script};
use headless_client::fake_server::{FakeServer, WorldConfig};
use retro_game::resources::Resources;
use retro_game::synthetic;
use retro_game::ui::{Event, Screen};
use std::time::{Duration, Instant};

fn sent(srv: &FakeServer, prefix: &str) -> Vec<String> {
    let p = format!("jogo:{prefix}");
    srv.received().into_iter().filter(|l| l.starts_with(&p)).collect()
}

#[test]
fn talk_answer_and_fail_with_a_reason() {
    let pack = std::env::temp_dir().join(format!("cliente-roteiro-{}", std::process::id()));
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
    assert!(log.contains("a resposta 9 não está na pergunta 2"), "{log}");
    assert!(log.contains("FALHA"), "{log}");
    assert!(app.unknown.is_empty(), "the fake server speaks only known messages: {:?}", app.unknown);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn walk_out_and_win_the_fight_by_clicks() {
    let pack = std::env::temp_dir().join(format!("cliente-roteiro-luta-{}", std::process::id()));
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
    assert!(log.contains("a luta começou") && log.contains("pronto") && log.contains("feitiço"), "{log}");
    assert!(log.contains("vitória"), "{log}");
    assert!(app.game.fight.is_none());
    // after the end the game is created again, and only then the map comes back
    let end_at = app.traffic.iter().position(|l| l.starts_with("< GE")).expect("the end");
    let gc_at = app.traffic.iter().skip(end_at).position(|l| l == "> GC1").expect("GC1 after the end") + end_at;
    assert!(app.traffic.iter().skip(gc_at).any(|l| l.starts_with("< GDM")), "the map after GC1");
    // the exit was not clicked again while standing on it (that click would open the emotes panel)
    assert!(app.ui.window.is_none(), "{:?}", app.ui.window.as_ref().map(|w| w.kind));
    let _ = std::fs::remove_dir_all(&pack);
}
