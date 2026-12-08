//! The character windows without a window (C18), against the fake server and the synthetic pack: spend a capital
//! point, raise a spell, wear and take off a hat, use and destroy an item. The rules of the fake sheet are made up
//! (see `fake_server`); what is checked is that each click sends its message and the answer changes what is shown.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig};
use retro_game::character;
use retro_game::resources::Resources;
use retro_game::synthetic;
use retro_game::ui::{Event, Screen};
use retro_game::windows::{Kind, ACTION_COLUMN, RESERVE_BOX, ROW};
use retro_protocol::inventory::{slot, BaseStat};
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

/// Clicks row `row` of the open window, on action column `column` (0: the row itself).
fn click_row(app: &mut App, row: usize, column: u8) {
    let (x0, y0, w, _) = RESERVE_BOX;
    let x = match column {
        0 => x0 + 20.0,
        c => x0 + w - (3 - c) as f32 * ACTION_COLUMN + 10.0,
    };
    app.event(Event::Click { x, y: y0 + 24.0 + row as f32 * ROW + 3.0 });
}

fn open(app: &mut App, kind: Kind) {
    if app.ui.window.as_ref().is_none_or(|w| w.kind != kind) {
        app.ui.toggle(kind, &mut app.game);
    }
}

/// How many lines the game side of the fake server got that start with `prefix`.
fn sent(srv: &FakeServer, prefix: &str) -> Vec<String> {
    let p = format!("jogo:{prefix}");
    srv.received().into_iter().filter(|l| l.starts_with(&p)).collect()
}

#[test]
fn stats_spells_and_items_through_the_windows() {
    let pack = std::env::temp_dir().join(format!("client-character-{}", std::process::id()));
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
    until(&mut app, &mut t, "the sheet", |a| a.game.stats.is_some() && a.game.spells.len() == 2);
    assert_eq!(app.game.items.len(), 2, "the items came with the selected character");
    assert_eq!(app.game.item_kinds.get(&100), Some(&16), "the kind of the hat comes from the items lang");

    // the jobs came with the sheet; their panel names the job and its skills from the lang
    assert_eq!(app.game.jobs.get(&2).map(|j| (j.level, j.skills.len())), Some((3, 2)));
    open(&mut app, Kind::Jobs);
    let rows = app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref());
    assert_eq!(
        rows,
        [
            "Lenhador de Blocos: nível 3 (experiência 40 de 100)",
            "  Cortar bloco: 1 a 3, 4.0 s",
            "  Montar bloco: 2 espaços, 80%"
        ]
    );

    // stats: one capital point into vitality
    open(&mut app, Kind::Stats);
    let capital = |a: &App| a.game.stats.as_ref().and_then(|s| s.capital()).unwrap();
    assert_eq!(capital(&app), 5);
    let vitality = character::STAT_ROWS_BEFORE + BaseStat::ALL.iter().position(|b| *b == BaseStat::Vitality).unwrap();
    click_row(&mut app, vitality, 1);
    until(&mut app, &mut t, "capital spent", |a| capital(a) == 4);
    let traits = app.game.stats.as_ref().unwrap().traits();
    assert_eq!(traits[usize::from(BaseStat::Vitality.number() - 10)].base, 1);
    // a row that is not a base stat has no action
    click_row(&mut app, 0, 1);
    assert_eq!(sent(&srv, "AB"), ["jogo:AB11"]);

    // spells: the first one goes from level 1 to 2 (one point), then to 3 (two points); no points left for more
    open(&mut app, Kind::Spells);
    click_row(&mut app, 0, 1);
    until(&mut app, &mut t, "spell level 2", |a| a.game.spells[0].level == 2);
    click_row(&mut app, 0, 1);
    until(&mut app, &mut t, "spell level 3", |a| a.game.spells[0].level == 3);
    until(&mut app, &mut t, "spell points spent", |a| a.game.stats.as_ref().and_then(|s| s.spell_points()) == Some(0));
    click_row(&mut app, 0, 1);
    assert_eq!(sent(&srv, "SB").len(), 2, "no request without points");

    // items: the hat goes on the head and comes back
    open(&mut app, Kind::Inventory);
    // the list has headings: the worn items under theirs, then each kind of the bag under its name
    let row_of = |a: &App, pick: &dyn Fn(u32) -> bool| {
        let panel = character::inventory_panel(&a.game, a.resources.as_ref());
        (0..panel.lines().len()).find(|r| panel.item_at(*r).is_some_and(|i| pick(i.model))).unwrap()
    };
    let hat_row = |a: &App| row_of(a, &|m| m == 100);
    let hat = |a: &App| a.game.items.values().find(|i| i.model == 100).unwrap().position;
    let row = hat_row(&app);
    click_row(&mut app, row, 1);
    until(&mut app, &mut t, "the hat on", |a| hat(a) == Some(slot::HAT));
    assert_eq!(hat_row(&app), 1, "worn items are listed first, under their heading");
    // a worn item has no destroy column
    click_row(&mut app, 1, 2);
    click_row(&mut app, 1, 2);
    assert!(sent(&srv, "Od").is_empty());
    click_row(&mut app, 1, 1);
    until(&mut app, &mut t, "the hat off", |a| hat(a).is_none());

    // the other item is used once, then destroyed with two clicks
    let potion = |a: &App| a.game.items.values().find(|i| i.model != 100).map(|i| i.quantity);
    let row = row_of(&app, &|m| m != 100);
    click_row(&mut app, row, 1);
    until(&mut app, &mut t, "one used", |a| potion(a) == Some(2));
    click_row(&mut app, row, 2);
    assert!(sent(&srv, "Od").is_empty(), "the first click only arms the destruction");
    click_row(&mut app, row, 2);
    until(&mut app, &mut t, "destroyed", |a| potion(a).is_none());
    assert_eq!(app.game.items.len(), 1);
    let _ = std::fs::remove_dir_all(&pack);
}
