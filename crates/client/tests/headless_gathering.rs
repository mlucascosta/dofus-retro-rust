//! Gathering without a window (`28-colheita.md`), against the fake server and the synthetic pack: a click on an
//! object the character has a skill for walks next to it, asks for the skill, waits its time, tells the server and
//! gets the reward; a spent object is not asked again.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig, GATHER_GRAPHIC, GATHER_REWARD, GATHER_SKILL, GATHER_XP};
use retro_game::resources::Resources;
use retro_game::state::GameState;
use retro_game::synthetic;
use retro_game::ui::{Event, Screen};
use retro_protocol::map::object_state;
use std::time::{Duration, Instant};

fn until(app: &mut App, clock: &mut u64, what: &str, cond: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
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

fn blocks(game: &GameState) -> u32 {
    game.items.values().filter(|i| i.model == GATHER_REWARD.0).map(|i| i.quantity).sum()
}

#[test]
fn a_click_on_a_tree_gathers_it_once() {
    let pack = std::env::temp_dir().join(format!("cliente-colheita-{}", std::process::id()));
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
    until(&mut app, &mut t, "map and jobs", |a| {
        a.game.map.is_some() && a.game.own_actor().is_some() && !a.game.jobs.is_empty()
    });

    // the nearest tree of the map: an object of the lang, with the skill of the job of the character
    let me = app.game.own_actor().unwrap().cell;
    let map = app.game.map.as_ref().unwrap();
    let tree = (0..map.plain.cells.len() as i32)
        .filter(|c| map.plain.cells[*c as usize].fields().object2 == GATHER_GRAPHIC)
        .min_by_key(|c| map.grid.distance(me, *c))
        .unwrap();
    assert_eq!(app.game.object_at(tree).map(|o| o.0.as_str()), Some("Árvore de Blocos"));
    assert_eq!(app.game.usable_skill(tree), Some(GATHER_SKILL));
    assert!(map.grid.distance(me, tree) > 1, "the test wants a walk first");
    let (before, xp) = (blocks(&app.game), app.game.jobs[&2].experience.1);

    // the click walks next to the tree; the skill is only asked for at the end of the walk
    let (x, y) = map.grid.center(tree);
    app.event(Event::Click { x, y: y + 2.0 });
    assert_eq!(app.game.pending_skill, Some((tree as u16, GATHER_SKILL)));
    until(&mut app, &mut t, "the walk asked", |_| sent(&srv, "GA001").len() == 1);
    assert!(sent(&srv, "GA500").is_empty());
    until(&mut app, &mut t, "the skill in use", |a| a.game.gathering.is_some());
    assert_eq!(sent(&srv, "GA500"), [format!("jogo:GA500{tree};{GATHER_SKILL}")]);
    let g = app.game.gathering.clone().unwrap();
    assert_eq!(i32::from(g.cell), tree);
    let map = app.game.map.as_ref().unwrap();
    assert_eq!(map.grid.distance(app.game.own_actor().unwrap().cell, tree), 1);
    assert_eq!(app.game.objects[&g.cell].state, object_state::LOCKED);
    assert!(app.game.infos.iter().any(|i| i.starts_with("Árvore de Blocos: usando")));

    // while the skill is in use the character does not walk
    assert!(app.game.click_cell(me).is_empty());

    // its time over, the server is told and answers: items, the quantity over the head, job experience, the stump
    until(&mut app, &mut t, "the reward", |a| blocks(&a.game) == before + GATHER_REWARD.1);
    until(&mut app, &mut t, "the stump", |a| a.game.objects[&g.cell].state == object_state::NOT_READY);
    assert!(app.game.gathering.is_none());
    assert_eq!(app.game.jobs[&2].experience.1, xp + GATHER_XP);
    assert!(app.game.infos.iter().any(|i| i == &format!("Você obteve +{}.", GATHER_REWARD.1)));

    // a spent object is not asked again
    assert_eq!(app.game.usable_skill(tree), None);
    app.event(Event::Click { x, y: y + 2.0 });
    for _ in 0..20 {
        t += 16;
        app.step(t);
    }
    assert_eq!(sent(&srv, "GA500").len(), 1);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn without_the_job_an_object_is_just_an_obstacle() {
    let pack = std::env::temp_dir().join(format!("cliente-colheita-sem-oficio-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut game = GameState::new(1);
    let m = synthetic::maps().remove(0);
    game.map_loaded(&rec, m.plain.clone());
    let tree = (0..m.plain.cells.len() as i32).find(|c| m.plain.cells[*c as usize].fields().object2 == GATHER_GRAPHIC);
    let tree = tree.unwrap();
    assert!(game.object_at(tree).is_some());
    assert_eq!(game.usable_skill(tree), None);
    assert!(game.click_cell(tree).is_empty());
    let _ = std::fs::remove_dir_all(&pack);
}
