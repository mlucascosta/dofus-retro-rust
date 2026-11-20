//! The bank without a window (C20, `21-banco.md`), against the fake server and the synthetic pack: the answer of
//! the banker opens the bank with what it holds; kamas go in and out, an item of the bag is stored, one of the bank
//! is taken out, and closing the panel leaves.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig, BANKER_ID, FAKE_BANK_KAMAS, FAKE_POTION_MODEL};
use retro_game::character::{self, BankRow};
use retro_game::compositor::{CpuCompositor, Painter};
use retro_game::resources::Resources;
use retro_game::synthetic;
use retro_game::ui::{Event, Screen};
use retro_game::windows::{Kind, ACTION_COLUMN, RESERVE_BOX, ROW};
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

fn draw(app: &mut App) {
    let rec = app.resources.as_mut().expect("the pack");
    let scene = app.ui.scene(&app.game, Some(&mut *rec));
    CpuCompositor::default().draw(&scene, rec);
}

fn sent(srv: &FakeServer, prefix: &str) -> Vec<String> {
    let p = format!("jogo:{prefix}");
    srv.received().into_iter().filter(|l| l.starts_with(&p)).collect()
}

/// Clicks action column `column` (1 or 2) of the row that matches.
fn click(app: &mut App, column: u8, pick: impl Fn(&BankRow) -> bool) {
    let row = character::bank_rows(&app.game).iter().position(pick).expect("the row");
    let (x0, y0, w, _) = RESERVE_BOX;
    let x = x0 + w - (3 - column) as f32 * ACTION_COLUMN + 10.0;
    app.event(Event::Click { x, y: y0 + 24.0 + row as f32 * ROW + 3.0 });
}

#[test]
fn open_move_kamas_store_take_out_and_leave() {
    let pack = std::env::temp_dir().join(format!("cliente-banco-{}", std::process::id()));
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
    until(&mut app, &mut t, "the banker on the map", |a| a.game.actors.contains_key(&BANKER_ID));
    until(&mut app, &mut t, "the sheet", |a| a.game.stats.is_some());
    let kamas = |a: &App| a.game.stats.as_ref().and_then(|s| s.kamas()).unwrap();
    let bank_kamas = |a: &App| a.game.bank.as_ref().map(|b| b.kamas);

    // the banker only talks; its answer closes the dialog and opens the bank
    let cell = app.game.actors[&BANKER_ID].cell;
    let (x, y) = app.game.map.as_ref().unwrap().grid.center(cell);
    app.event(Event::Click { x, y: y + 2.0 });
    until(&mut app, &mut t, "the question of the banker", |a| {
        a.game.dialog.as_ref().is_some_and(|d| d.question.is_some())
    });
    draw(&mut app);
    let answer = app.ui.dialog_boxes.borrow().answers[0].1;
    app.event(Event::Click { x: answer.x + 20.0, y: answer.y + 4.0 });
    until(&mut app, &mut t, "the bank open", |a| a.game.bank.as_ref().is_some_and(|b| b.items.len() == 1));
    assert!(app.game.dialog.is_none());
    assert_eq!(app.ui.window.as_ref().map(|w| w.kind), Some(Kind::Bank));
    assert_eq!(bank_kamas(&app), Some(FAKE_BANK_KAMAS));
    let rows = app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref());
    assert_eq!(rows[0], "Kamas no banco: 50");
    assert_eq!(rows.last().unwrap(), "Espada de Teste x2");

    // ten kamas in, then ten out twice
    click(&mut app, 1, |r| matches!(r, BankRow::Kamas(_)));
    until(&mut app, &mut t, "ten kamas in", |a| bank_kamas(a) == Some(60) && kamas(a) == 90);
    click(&mut app, 2, |r| matches!(r, BankRow::Kamas(_)));
    until(&mut app, &mut t, "ten kamas out", |a| bank_kamas(a) == Some(50) && kamas(a) == 100);
    assert_eq!(sent(&srv, "EMG"), ["jogo:EMG10", "jogo:EMG-10"]);

    // one of the three things of the bag goes to the bank
    let potion = app.game.items.values().find(|i| i.model == FAKE_POTION_MODEL).unwrap().id;
    click(&mut app, 1, |r| *r == BankRow::Mine(potion));
    until(&mut app, &mut t, "one stored", |a| {
        a.game.items[&potion].quantity == 2 && a.game.bank.as_ref().unwrap().items.len() == 2
    });
    // one of the two swords of the bank comes to the bag
    click(&mut app, 1, |r| *r == BankRow::Stored(500));
    until(&mut app, &mut t, "one taken out", |a| {
        a.game.bank.as_ref().unwrap().items[&500].quantity == 1 && a.game.items.values().any(|i| i.model == 101)
    });
    assert_eq!(sent(&srv, "EMO"), [format!("jogo:EMO+{potion}|1"), "jogo:EMO-500|1".to_owned()]);

    // the close box leaves the bank
    let (x0, y0, w, _) = RESERVE_BOX;
    app.event(Event::Click { x: x0 + w - 10.0, y: y0 + 10.0 });
    until(&mut app, &mut t, "the bank closed", |a| a.game.bank.is_none() && a.ui.window.is_none());
    assert_eq!(sent(&srv, "EV"), ["jogo:EV"]);
    let _ = std::fs::remove_dir_all(&pack);
}
