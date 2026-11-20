//! A trade with another player without a window (C20, `20-trocas.md`), against the fake server and the synthetic
//! pack: a click on the neighbor opens the menu, "trade" asks, the neighbor accepts and offers, the character puts
//! kamas and items in, takes one back, confirms, and the trade happens.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig, FAKE_POTION_MODEL, NEIGHBOR_ID, NEIGHBOR_KAMAS};
use retro_game::character::{self, TradeRow};
use retro_game::compositor::{CpuCompositor, Painter};
use retro_game::dialog::action;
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
fn click(app: &mut App, column: u8, pick: impl Fn(&TradeRow) -> bool) {
    let row = character::trade_rows(&app.game).iter().position(pick).expect("the row");
    let (x0, y0, w, _) = RESERVE_BOX;
    let x = x0 + w - (3 - column) as f32 * ACTION_COLUMN + 10.0;
    app.event(Event::Click { x, y: y0 + 24.0 + row as f32 * ROW + 3.0 });
}

#[test]
fn ask_offer_take_back_confirm() {
    let pack = std::env::temp_dir().join(format!("cliente-troca-{}", std::process::id()));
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
    until(&mut app, &mut t, "the neighbor on the map", |a| a.game.actors.contains_key(&NEIGHBOR_ID));
    until(&mut app, &mut t, "the sheet", |a| a.game.stats.is_some());
    let kamas = |a: &App| a.game.stats.as_ref().and_then(|s| s.kamas()).unwrap();

    // a click on the neighbor opens the menu with "trade"; picking it asks for the trade
    let cell = app.game.actors[&NEIGHBOR_ID].cell;
    let (x, y) = app.game.map.as_ref().unwrap().grid.center(cell);
    app.event(Event::Click { x, y: y + 2.0 });
    let actions = app.game.npc_menu.as_ref().map(|m| m.actions.clone()).unwrap();
    assert_eq!(actions[0], action::PLAYER_TRADE);
    draw(&mut app);
    let entry = app.ui.menu_boxes.borrow().iter().find(|(a, _)| *a == action::PLAYER_TRADE).unwrap().1;
    app.event(Event::Click { x: entry.x + 10.0, y: entry.y + 4.0 });
    until(&mut app, &mut t, "the trade open with the offer of the neighbor", |a| {
        a.game.trade.as_ref().is_some_and(|t| t.open && t.their_kamas == NEIGHBOR_KAMAS && t.theirs.len() == 1)
    });
    assert_eq!(sent(&srv, "ER"), [format!("jogo:ER1|{NEIGHBOR_ID}")]);
    assert_eq!(app.ui.window.as_ref().map(|w| w.kind), Some(Kind::Trade));
    let rows = app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref());
    assert_eq!(rows[0], "Meus kamas na troca: 0");
    assert!(rows.iter().any(|r| r == "Oferta de Vizinho: 5 kamas"), "{rows:?}");
    assert!(rows.iter().any(|r| r == "Espada de Teste"), "{rows:?}");

    // ten kamas, two of the three things, then one taken back
    click(&mut app, 1, |r| matches!(r, TradeRow::MyKamas(_)));
    until(&mut app, &mut t, "ten kamas offered", |a| a.game.trade.as_ref().unwrap().my_kamas == 10);
    let potion = app.game.items.values().find(|i| i.model == FAKE_POTION_MODEL).unwrap().id;
    let offered = |a: &App| {
        a.game.trade.as_ref().and_then(|t| t.mine.iter().find(|x| x.item == potion)).map_or(0, |x| x.quantity)
    };
    click(&mut app, 1, |r| matches!(r, TradeRow::Mine { item, .. } if *item == potion));
    until(&mut app, &mut t, "one offered", |a| offered(a) == 1);
    click(&mut app, 1, |r| matches!(r, TradeRow::Mine { item, .. } if *item == potion));
    until(&mut app, &mut t, "two offered", |a| offered(a) == 2);
    click(&mut app, 2, |r| matches!(r, TradeRow::Mine { item, .. } if *item == potion));
    until(&mut app, &mut t, "one taken back", |a| offered(a) == 1);
    assert_eq!(
        sent(&srv, "EMO"),
        [format!("jogo:EMO+{potion}|1"), format!("jogo:EMO+{potion}|1"), format!("jogo:EMO-{potion}|1")]
    );

    // confirming: the neighbor confirms too and the trade happens (ten kamas out, five in; one thing out, a sword in)
    click(&mut app, 1, |r| matches!(r, TradeRow::Ready { .. }));
    until(&mut app, &mut t, "the trade done", |a| a.game.trade.is_none() && a.ui.window.is_none());
    until(&mut app, &mut t, "the sheet after the trade", |a| kamas(a) == 100 - 10 + NEIGHBOR_KAMAS);
    assert_eq!(app.game.items[&potion].quantity, 2);
    assert!(app.game.items.values().any(|i| i.model == 101), "the sword of the neighbor came");
    assert_eq!(sent(&srv, "EK"), ["jogo:EK"]);
    let _ = std::fs::remove_dir_all(&pack);
}
