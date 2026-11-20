//! A dialog with an NPC without a window (C20, `18-npc-e-dialogo.md`), against the fake server and the synthetic
//! pack: a click on the NPC starts the dialog, the bubble shows its name and the question with the character name in
//! it, an answer leads to the next question, and the close mark leaves.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig, NPC_ID};
use retro_game::compositor::{CpuCompositor, Painter};
use retro_game::dialog;
use retro_game::resources::Resources;
use retro_game::synthetic;
use retro_game::ui::{Event, Screen};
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

/// Draws a frame (the click boxes of the bubble are the ones of the last frame drawn).
fn draw(app: &mut App) -> retro_data::png::Image {
    let rec = app.resources.as_mut().expect("the pack");
    let scene = app.ui.scene(&app.game, Some(&mut *rec));
    CpuCompositor::default().draw(&scene, rec).clone()
}

fn sent(srv: &FakeServer, prefix: &str) -> Vec<String> {
    let p = format!("jogo:{prefix}");
    srv.received().into_iter().filter(|l| l.starts_with(&p)).collect()
}

#[test]
fn talk_to_the_npc_answer_and_leave() {
    let pack = std::env::temp_dir().join(format!("cliente-dialogo-{}", std::process::id()));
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
    until(&mut app, &mut t, "the NPC on the map", |a| a.game.actors.contains_key(&NPC_ID));

    // a click on the cell of the NPC asks to talk; the character does not walk
    let before = draw(&mut app);
    let cell = app.game.actors[&NPC_ID].cell;
    let (x, y) = app.game.map.as_ref().unwrap().grid.center(cell);
    app.event(Event::Click { x, y: y + 2.0 });
    until(&mut app, &mut t, "the first question", |a| a.game.dialog.as_ref().is_some_and(|d| d.question.is_some()));
    assert_eq!(sent(&srv, "DC"), [format!("jogo:DC{NPC_ID}")]);
    assert!(sent(&srv, "GA001").is_empty(), "talking is not walking");
    let d = app.game.dialog.clone().unwrap();
    let q = d.question.clone().unwrap();
    assert_eq!((d.npc, q.id, q.answers.clone()), (NPC_ID, 1, vec![1, 2]));
    assert_eq!(dialog::npc_name(&app.game, app.resources.as_ref().unwrap(), &d), "Vendedor de Blocos");
    let text = app.resources.as_ref().unwrap().lang.dialogs.questions[&1].clone();
    assert_eq!(dialog::fill(&text, &q.params), "Olá, Quadrado. Quer um bloco?");

    // the bubble is drawn (paper where the map was) with one click box per answer
    let open = draw(&mut app);
    let at = (dialog::LEFT as u32 + 60, dialog::TOP as u32 + 8);
    assert_eq!(open.point(at.0, at.1), Some(dialog::PAPER));
    assert_ne!(before.point(at.0, at.1), Some(dialog::PAPER));
    let boxes = app.ui.dialog_boxes.borrow().clone();
    assert_eq!(boxes.answers.iter().map(|(a, _)| *a).collect::<Vec<_>>(), [1, 2]);

    // with the dialog open a click on the map does nothing
    app.event(Event::Click { x: 600.0, y: 300.0 });
    assert!(sent(&srv, "GA001").is_empty());

    // the first answer leads to the second question, which has no answers
    let first = boxes.answers[0].1;
    app.event(Event::Click { x: first.x + 20.0, y: first.y + 4.0 });
    until(&mut app, &mut t, "the second question", |a| {
        a.game.dialog.as_ref().and_then(|d| d.question.as_ref()).is_some_and(|q| q.id == 2)
    });
    assert_eq!(sent(&srv, "DR"), ["jogo:DR1|1"]);
    draw(&mut app);
    let boxes = app.ui.dialog_boxes.borrow().clone();
    assert!(boxes.answers.is_empty());

    // the close mark leaves the dialog
    let close = boxes.close.unwrap();
    app.event(Event::Click { x: close.x + 4.0, y: close.y + 4.0 });
    until(&mut app, &mut t, "the dialog closed", |a| a.game.dialog.is_none());
    assert_eq!(sent(&srv, "DV"), ["jogo:DV"]);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn texts_take_params_and_break_into_lines() {
    let params = vec!["a".to_owned(), "b".to_owned()];
    assert_eq!(dialog::fill("#1 e #2, #1 de novo", &params), "a e b, a de novo");
    let many: Vec<String> = (1..=10).map(|n| format!("<{n}>")).collect();
    assert_eq!(dialog::fill("#1 #10", &many), "<1> <10>", "#10 is not #1 followed by 0");
    assert_eq!(dialog::wrap("um dois tres quatro", 9), ["um dois", "tres", "quatro"]);
    assert_eq!(dialog::wrap("linha um\nlinha dois", 40), ["linha um", "linha dois"]);
    assert_eq!(dialog::wrap("", 10), [""]);
}
