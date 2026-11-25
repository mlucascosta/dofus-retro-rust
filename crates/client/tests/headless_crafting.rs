//! Crafting without a window (`29-criacao.md`), against the fake server and the synthetic pack: a click on a
//! workbench opens its panel, ingredients go in and out, the lang names the recipe, and the server makes the item.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{
    FakeServer, WorldConfig, CRAFT_GRAPHIC, CRAFT_RECIPE, CRAFT_SKILL, CRAFT_SLOTS, CRAFT_XP, GATHER_GRAPHIC,
};
use retro_game::character::{craft_rows, CraftRow};
use retro_game::resources::Resources;
use retro_game::state::GameState;
use retro_game::synthetic;
use retro_game::ui::{Event, Screen};
use retro_game::windows::{Kind, ACTION_COLUMN, RESERVE_BOX, ROW};
use retro_protocol::inventory::CraftResult;
use retro_protocol::ServerMessage as S;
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

fn click(app: &mut App, row: usize, column: u8) {
    let (x0, y0, w, _) = RESERVE_BOX;
    let x = x0 + w - (3 - column) as f32 * ACTION_COLUMN + 10.0;
    app.event(Event::Click { x, y: y0 + 24.0 + row as f32 * ROW + 3.0 });
}

fn owned(game: &GameState, model: u32) -> u32 {
    game.items.values().filter(|i| i.model == model).map(|i| i.quantity).sum()
}

fn object(app: &App, graphic: u16) -> i32 {
    let me = app.game.own_actor().unwrap().cell;
    let map = app.game.map.as_ref().unwrap();
    (0..map.plain.cells.len() as i32)
        .filter(|c| map.plain.cells[*c as usize].fields().object2 == graphic)
        .min_by_key(|c| map.grid.distance(me, *c))
        .unwrap()
}

fn click_cell(app: &mut App, cell: i32) {
    let (x, y) = app.game.map.as_ref().unwrap().grid.center(cell);
    app.event(Event::Click { x, y: y + 2.0 });
}

#[test]
fn a_workbench_makes_the_item_of_the_recipe() {
    let pack = std::env::temp_dir().join(format!("client-creation-{}", std::process::id()));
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
    let ((ingredient, needed), made) = CRAFT_RECIPE;

    // first a tree is gathered, to have enough of the ingredient
    let tree = object(&app, GATHER_GRAPHIC);
    click_cell(&mut app, tree);
    until(&mut app, &mut t, "the blocks of the tree", |a| owned(&a.game, ingredient) >= needed);
    until(&mut app, &mut t, "the gathering over", |a| a.game.gathering.is_none());
    let (had, xp) = (owned(&app.game, ingredient), app.game.jobs[&2].experience.1);

    // a click on the workbench walks to it and asks for the crafting skill; the server opens the panel
    let bench = object(&app, CRAFT_GRAPHIC);
    assert_eq!(app.game.object_at(bench).map(|o| o.0.as_str()), Some("Bancada de Blocos"));
    click_cell(&mut app, bench);
    until(&mut app, &mut t, "the workbench", |a| a.game.craft.is_some());
    assert_eq!(sent(&srv, "GA500").last().unwrap(), &format!("jogo:GA500{bench};{CRAFT_SKILL}"));
    assert_eq!(app.ui.window.as_ref().map(|w| w.kind), Some(Kind::Craft));
    let c = app.game.craft.clone().unwrap();
    assert_eq!((c.skill, c.slots), (CRAFT_SKILL, CRAFT_SLOTS));
    let rows = app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref());
    assert_eq!(rows[0], "Montar bloco: 0 de 2 ingredientes");
    assert_eq!(rows[1], "Receita: nenhuma conhecida com estes ingredientes");
    assert_eq!(rows[2], "--- Na bolsa ---");

    // one of the ingredient is not the recipe yet; asking to make it is refused and nothing is lost
    let pile = app.game.items.values().find(|i| i.model == ingredient).unwrap().id;
    let bag_row = |a: &App| craft_rows(&a.game).iter().position(|r| *r == CraftRow::Mine(pile)).unwrap();
    let row = bag_row(&app);
    click(&mut app, row, 1);
    until(&mut app, &mut t, "one in", |a| a.game.craft.as_ref().unwrap().ingredients.len() == 1);
    assert_eq!(sent(&srv, "EMO").last().unwrap(), &format!("jogo:EMO+{pile}|1"));
    let rows = app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref());
    assert_eq!(rows[0], "Montar bloco: 1 de 2 ingredientes");
    assert_eq!(craft_rows(&app.game)[1..4], [CraftRow::Ingredient(pile), CraftRow::Recipe, CraftRow::Make]);
    assert!(rows[2].starts_with("Receita: nenhuma"));
    click(&mut app, 3, 1);
    until(&mut app, &mut t, "refused", |a| a.game.craft.as_ref().unwrap().last == Some(CraftResult::Impossible));
    assert_eq!(app.game.craft.as_ref().unwrap().ingredients.len(), 1);
    assert_eq!(owned(&app.game, ingredient), had);

    // the second one completes the recipe, and the lang names what it makes
    let row = bag_row(&app);
    click(&mut app, row, 1);
    until(&mut app, &mut t, "two in", |a| a.game.craft.as_ref().unwrap().ingredients[0].quantity == needed);
    let rows = app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref());
    let name = app.resources.as_ref().unwrap().lang.items.items[&made].name.clone();
    assert_eq!(rows[2], format!("Receita: {name}"));

    // made: the ingredients leave the bag and the workbench, the item comes, the job gains experience
    click(&mut app, 3, 1);
    until(&mut app, &mut t, "made", |a| a.game.craft.as_ref().unwrap().last == Some(CraftResult::Made(made)));
    until(&mut app, &mut t, "the item", |a| owned(&a.game, made) == 1 && a.game.jobs[&2].experience.1 == xp + CRAFT_XP);
    assert_eq!(owned(&app.game, ingredient), had - needed);
    let c = app.game.craft.clone().unwrap();
    assert!(c.ingredients.is_empty());
    assert_eq!(c.made.as_ref().and_then(|m| m.model), Some(made));
    let rows = app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref());
    assert!(rows.contains(&format!("Criado: {name}")), "{rows:?}");
    assert!(app.game.chat.iter().any(|l| l.text == "Criação concluída."));

    // the server ends the exchange: the panel goes away
    let ended = S::ExchangeEnded(String::new());
    app.ui.message(&ended, &mut app.game);
    app.game.apply(&ended);
    assert!(app.game.craft.is_none() && app.ui.window.is_none());
    let _ = std::fs::remove_dir_all(&pack);
}
