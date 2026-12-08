//! The quest book without a window (C20, `19-missoes.md`), against the fake server and the synthetic pack: opening
//! the window asks for the list, picking a quest asks where the character is in it, and the panel shows the step, its
//! description and its objectives with the names of the lang.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig};
use retro_game::resources::Resources;
use retro_game::synthetic;
use retro_game::ui::{Event, Role, Screen};
use retro_game::windows::{Kind, RESERVE_BOX, ROW};
use std::time::{Duration, Instant};

fn until(app: &mut App, clock: &mut u64, what: &str, cond: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !cond(app) {
        assert!(Instant::now() < end, "waiting for {what}; screen {:?}, notice {:?}", app.ui.screen, app.ui.notice);
        *clock += 16;
        app.step(*clock);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn sent(srv: &FakeServer, prefix: &str) -> Vec<String> {
    let p = format!("jogo:{prefix}");
    srv.received().into_iter().filter(|l| l.starts_with(&p)).collect()
}

fn rows(app: &App) -> Vec<String> {
    app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref())
}

#[test]
fn the_quest_book_lists_and_shows_the_step() {
    let pack = std::env::temp_dir().join(format!("client-quests-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let mut t = 0u64;
    app.event(Event::Confirm);
    until(&mut app, &mut t, "servers", |a| a.ui.screen == Screen::Servers);
    app.event(Event::Confirm);
    until(&mut app, &mut t, "characters", |a| a.ui.screen == Screen::Characters);
    app.event(Event::Confirm);
    until(&mut app, &mut t, "map", |a| a.game.map.is_some() && a.game.own_actor().is_some());

    // opening the window asks for the list
    let button = app.ui.layout(Screen::Game).widget(Role::OpenQuests).expect("the quest button of the bar");
    app.event(Event::Click { x: button.x + button.w / 2.0, y: button.y + button.h / 2.0 });
    assert_eq!(app.ui.window.as_ref().map(|w| w.kind), Some(Kind::Quests));
    until(&mut app, &mut t, "the quest list", |a| a.game.quests.len() == 2);
    assert_eq!(sent(&srv, "QL"), ["jogo:QL"]);
    assert_eq!(rows(&app), ["Em andamento", "Blocos perdidos", "Terminadas", "Primeiro bloco"]);

    // picking the first quest asks for its step; the panel then shows the step under the list
    let (x0, y0, _, _) = RESERVE_BOX;
    // (the first line is the heading of the section)
    app.event(Event::Click { x: x0 + 20.0, y: y0 + 24.0 + 3.0 });
    assert!(sent(&srv, "QS").is_empty(), "a heading asks nothing");
    app.event(Event::Click { x: x0 + 20.0, y: y0 + 24.0 + ROW + 3.0 });
    until(&mut app, &mut t, "the quest status", |a| a.game.quest_status.contains_key(&1));
    assert_eq!(sent(&srv, "QS"), ["jogo:QS1"]);
    let r = rows(&app);
    assert_eq!(&r[..4], ["Em andamento", "Blocos perdidos", "Terminadas", "Primeiro bloco"]);
    assert_eq!(r[5], "Encontre os blocos");
    assert!(r[6].starts_with("O mercador perdeu três blocos"));
    let n = r.len();
    assert_eq!(&r[n - 2..], ["[x] Falar com Mercador de Blocos", "[ ] Trazer três blocos"]);
    assert!(r[6..n - 2].iter().all(|l| l.chars().count() <= retro_game::character::QUEST_CHARS));

    // a click on a line that is not a quest asks nothing more
    app.event(Event::Click { x: x0 + 20.0, y: y0 + 24.0 + 4.0 * ROW + 3.0 });
    assert_eq!(sent(&srv, "QS").len(), 1);
    let _ = std::fs::remove_dir_all(&pack);
}
