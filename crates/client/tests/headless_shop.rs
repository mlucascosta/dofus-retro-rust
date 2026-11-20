//! The action menu of an NPC and its shop without a window (C20, `18-npc-e-dialogo.md` §5), against the fake server
//! and the synthetic pack: a click on a merchant opens its menu, "buy/sell" opens the shop, buying takes kamas and
//! gives the item, a price above the kamas is refused, selling gives kamas, and closing the panel leaves the exchange.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig, FAKE_SHOP, MERCHANT_ID};
use retro_game::character;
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

/// Clicks the first action column of row `row` of the reserve panel.
fn click_action(app: &mut App, row: usize) {
    let (x0, y0, w, _) = RESERVE_BOX;
    app.event(Event::Click { x: x0 + w - 2.0 * ACTION_COLUMN + 10.0, y: y0 + 24.0 + row as f32 * ROW + 3.0 });
}

#[test]
fn menu_shop_buy_sell_and_leave() {
    let pack = std::env::temp_dir().join(format!("cliente-loja-{}", std::process::id()));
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
    until(&mut app, &mut t, "the merchant on the map", |a| a.game.actors.contains_key(&MERCHANT_ID));
    until(&mut app, &mut t, "the sheet", |a| a.game.stats.is_some());
    let kamas = |a: &App| a.game.stats.as_ref().and_then(|s| s.kamas()).unwrap();
    assert_eq!(kamas(&app), 100);

    // a click on the merchant opens its menu and asks nothing; the menu lists its two actions
    let cell = app.game.actors[&MERCHANT_ID].cell;
    let (x, y) = app.game.map.as_ref().unwrap().grid.center(cell);
    app.event(Event::Click { x, y: y + 2.0 });
    assert_eq!(app.game.npc_menu.as_ref().map(|m| m.actions.clone()), Some(vec![action::BUY_SELL, action::TALK]));
    assert!(sent(&srv, "DC").is_empty() && sent(&srv, "ER").is_empty());
    draw(&mut app);
    let boxes = app.ui.menu_boxes.borrow().clone();
    assert_eq!(boxes.len(), 2);

    // a click outside the menu closes it; opened again, "buy/sell" asks for the shop
    app.event(Event::Click { x: 20.0, y: 20.0 });
    assert!(app.game.npc_menu.is_none());
    app.event(Event::Click { x, y: y + 2.0 });
    draw(&mut app);
    let buy_sell = app.ui.menu_boxes.borrow().iter().find(|(a, _)| *a == action::BUY_SELL).unwrap().1;
    app.event(Event::Click { x: buy_sell.x + 10.0, y: buy_sell.y + 4.0 });
    until(&mut app, &mut t, "the shop", |a| a.game.shop.as_ref().is_some_and(|s| s.offers.len() == FAKE_SHOP.len()));
    assert_eq!(sent(&srv, "ER"), [format!("jogo:ER0|{MERCHANT_ID}")]);
    assert_eq!(app.ui.window.as_ref().map(|w| w.kind), Some(Kind::Shop));
    let rows = app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref());
    assert_eq!(rows[0], "Chapéu de Teste: 10 kamas");
    assert_eq!(rows.len(), FAKE_SHOP.len() + 2, "the offers, then the two items of the bag");

    // buying the hat takes ten kamas and gives the item
    click_action(&mut app, 0);
    until(&mut app, &mut t, "the hat bought", |a| a.game.items.len() == 3 && kamas(a) == 90);
    assert_eq!(sent(&srv, "EB"), ["jogo:EB100|1"]);
    // the sword costs more than the kamas left: asked, refused, nothing changes
    click_action(&mut app, 1);
    until(&mut app, &mut t, "the answer to the second purchase", |_| sent(&srv, "EB").len() == 2);
    until(&mut app, &mut t, "a few steps", |_| true);
    assert_eq!((app.game.items.len(), kamas(&app)), (3, 90));

    // selling one of the three things of the bag gives one kama
    let mine = character::bag_items(&app.game).iter().position(|i| i.quantity == 3).unwrap();
    let id = character::bag_items(&app.game)[mine].id;
    click_action(&mut app, FAKE_SHOP.len() + mine);
    until(&mut app, &mut t, "one sold", |a| a.game.items[&id].quantity == 2 && kamas(a) == 91);
    assert_eq!(sent(&srv, "ES"), [format!("jogo:ES{id}|1")]);

    // the close box leaves the exchange: the server ends it and the panel goes away
    let (x0, y0, w, _) = RESERVE_BOX;
    app.event(Event::Click { x: x0 + w - 10.0, y: y0 + 10.0 });
    until(&mut app, &mut t, "the shop closed", |a| a.game.shop.is_none() && a.ui.window.is_none());
    assert_eq!(sent(&srv, "EV"), ["jogo:EV"]);
    let _ = std::fs::remove_dir_all(&pack);
}
