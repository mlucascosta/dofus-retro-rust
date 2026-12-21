//! The job boxes of the sheet and the recipe panel of the workbench: the clicks.

use retro_game::character::{recipe_panel_click, RECIPE_PANEL};
use retro_game::resources::Resources;
use retro_game::state::GameState;
use retro_game::ui::{Event, Request, Screen, Ui};
use retro_game::windows::{Kind, Window};
use retro_protocol::inventory::CarriedItem;
use retro_protocol::ClientMessage as C;
use retro_protocol::ServerMessage as S;

fn bag(game: &mut GameState, id: u32, model: u32, quantity: u32) {
    game.apply(&S::ItemsAdded(vec![CarriedItem { id, model, quantity, position: None, effects: String::new() }]));
}

#[test]
fn a_filter_box_turns_its_number_of_ingredients_off_and_on() {
    let mut game = GameState::new(1);
    let (mut w, _) = Window::open(Kind::Craft, &mut game);
    // the third box (recipes of three ingredients), from the places of the recipe viewer
    let (x, y) = (RECIPE_PANEL.0 + 186.0 + 2.0 * 16.14 + 5.0, RECIPE_PANEL.1 + 10.0);
    assert!(recipe_panel_click(&mut w, &game, x, y).is_some());
    assert_eq!(w.recipe_filter, !(1 << 2));
    recipe_panel_click(&mut w, &game, x, y);
    assert_eq!(w.recipe_filter, u8::MAX);
}

#[test]
fn a_recipe_puts_the_ingredients_the_bag_has_enough_of() {
    let mut game = GameState::new(1);
    bag(&mut game, 7, 100, 3);
    bag(&mut game, 8, 200, 1);
    let (mut w, _) = Window::open(Kind::Craft, &mut game);
    // second row: two of model 100 and two of model 200 (the bag has only one of those)
    *w.recipe_rows.borrow_mut() = vec![vec![(300, 1)], vec![(100, 2), (200, 2)]];
    let out = recipe_panel_click(&mut w, &game, RECIPE_PANEL.0 + 50.0, RECIPE_PANEL.1 + 22.2 + 60.0 + 20.0).unwrap();
    assert_eq!(out.requests, vec![Request::Send(C::TradeItem { add: true, item: 7, quantity: 2 })]);
    // a click past the last row and one beside the panel are not the panel's
    assert!(recipe_panel_click(&mut w, &game, RECIPE_PANEL.0 + 50.0, RECIPE_PANEL.1 + 22.2 + 250.0).is_none());
    assert!(recipe_panel_click(&mut w, &game, RECIPE_PANEL.0 + 400.0, RECIPE_PANEL.1 + 100.0).is_none());
}

#[test]
fn a_job_box_of_the_sheet_shows_that_job() {
    let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS").map(std::path::PathBuf::from) else { return };
    let Ok(mut rec) = Resources::open(&pack, "pt") else { return };
    let mut ui = Ui::new(Some(&mut rec));
    ui.screen = Screen::Game;
    let mut game = GameState::new(1);
    for (id, level) in [(2, 3), (24, 10)] {
        game.jobs.insert(id, retro_game::dialog::Job { level, experience: (0, 0, 10), skills: Vec::new() });
    }
    ui.toggle(Kind::Stats, &mut game);
    // the second job box of the sheet (`_ctrJob1` of `UI_StatsJob`)
    ui.event(Event::Click { x: 546.0 + 15.0, y: 383.0 + 15.0 }, &mut game);
    let w = ui.window.as_ref().unwrap();
    assert_eq!((w.kind, w.selected), (Kind::Jobs, Some(1)));
}
