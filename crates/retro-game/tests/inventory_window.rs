//! The inventory window drawn from the pack with real item models: a click on a bag cell picks it and shows its sheet
//! over the window, a second click wears it or uses it, a click on a worn slot takes it off, and a hover names the item
//! under the pointer. Needs the real pack (`DOFUS_RETRO_DADOS`); no window, no image.

use retro_game::inventory_panel::bag_order;
use retro_game::resources::Resources;
use retro_game::scene::Drawing;
use retro_game::state::GameState;
use retro_game::template::GRID_COLUMNS;
use retro_game::texts;
use retro_game::ui::{Event, Request, Role, ScreenLayout, Ui};
use retro_game::ui_roles::INVENTORY_WINDOW;
use retro_game::windows::Kind;
use retro_protocol::inventory::{slot, CarriedItem};
use retro_protocol::ClientMessage as C;

/// Item models of the real pack (`servidor/itens.txt`, format `modelo:tipo:nivel:...`): a ring (type 9, level 1), a
/// potion (type 12, level 20) and a hat (type 16, level 21).
const RING: u32 = 100;
const POTION: u32 = 282;
const HAT: u32 = 629;

fn real_pack() -> Option<Resources> {
    let pack = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return None;
    }
    Resources::open(&pack, "pt").ok()
}

/// A character with one item (id 1) of the model: worn at `worn` when it is some, in the bag otherwise.
fn character(rec: &mut Resources, model: u32, worn: Option<u8>) -> (Ui, GameState) {
    let mut game = GameState::new(1);
    game.item_kinds.insert(model, rec.lang.items.items[&model].kind);
    game.items.insert(1, CarriedItem { id: 1, model, quantity: 1, position: worn, effects: String::new() });
    let mut ui = Ui::new(Some(rec));
    ui.screen = retro_game::ui::Screen::Game;
    (ui, game)
}

/// The inventory window with the real roles of the pack, opened on the character.
fn open_window(ui: &mut Ui, game: &mut GameState, rec: &mut Resources) -> ScreenLayout {
    let layout = ScreenLayout::window_from_pack(rec, &INVENTORY_WINDOW).expect("the inventory window in the pack");
    ui.window_layouts.retain(|(k, _)| *k != Kind::Inventory);
    ui.window_layouts.push((Kind::Inventory, layout.clone()));
    ui.toggle(Kind::Inventory, game);
    layout
}

fn name_of(rec: &Resources, model: u32) -> String {
    rec.lang.items.items[&model].name.clone()
}

/// The centre of the bag cell where the item with this id is.
fn bag_cell(layout: &ScreenLayout, game: &GameState, id: u32) -> (f32, f32) {
    let grid = layout.widget(Role::Bag).expect("the bag grid");
    let index = bag_order(game).iter().position(|i| i.id == id).expect("the item in the bag");
    let columns = GRID_COLUMNS;
    let side = grid.w / columns as f32;
    let (column, row) = (index as u32 % columns, index as u32 / columns);
    (grid.x + (column as f32 + 0.5) * side, grid.y + (row as f32 + 0.5) * side)
}

fn centre_of_worn(layout: &ScreenLayout, position: u8) -> (f32, f32) {
    let r = layout.widget(Role::Worn(position)).expect("the worn slot");
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

fn sent(v: &[Request]) -> Vec<C> {
    v.iter()
        .filter_map(|r| match r {
            Request::Send(m) => Some(m.clone()),
            _ => None,
        })
        .collect()
}

fn click(ui: &mut Ui, game: &mut GameState, at: (f32, f32)) -> Vec<C> {
    sent(&ui.event(Event::Click { x: at.0, y: at.1 }, game))
}

/// The texts drawn on the screen, with their depth.
fn labels(ui: &Ui, game: &GameState, rec: &mut Resources) -> Vec<(i64, String)> {
    ui.scene(game, Some(rec))
        .items()
        .into_iter()
        .filter_map(|(o, d)| match d {
            Drawing::Label { text, .. } | Drawing::Text { text, .. } => Some((o.depth, text.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_second_click_wears_a_ring_wears_a_hat_and_uses_a_potion_of_the_real_pack() {
    let Some(mut rec) = real_pack() else { return };
    for (model, expected) in [
        (RING, C::MoveItem { id: 1, position: i32::from(slot::RING_LEFT), quantity: None }),
        (HAT, C::MoveItem { id: 1, position: i32::from(slot::HAT), quantity: None }),
        (POTION, C::UseItem(1)),
    ] {
        let (mut ui, mut game) = character(&mut rec, model, None);
        let layout = open_window(&mut ui, &mut game, &mut rec);
        let at = bag_cell(&layout, &game, 1);
        assert_eq!(click(&mut ui, &mut game, at), [], "the first click only picks the item");
        assert_eq!(click(&mut ui, &mut game, at), [expected], "the second click acts on it");
    }
}

#[test]
fn a_click_on_a_worn_slot_takes_the_hat_off_on_the_real_pack() {
    let Some(mut rec) = real_pack() else { return };
    let (mut ui, mut game) = character(&mut rec, HAT, Some(slot::HAT));
    let layout = open_window(&mut ui, &mut game, &mut rec);
    let at = centre_of_worn(&layout, slot::HAT);
    assert_eq!(click(&mut ui, &mut game, at), [C::MoveItem { id: 1, position: -1, quantity: None }]);
}

#[test]
fn the_sheet_of_the_picked_item_is_drawn_over_the_window_on_the_real_pack() {
    let Some(mut rec) = real_pack() else { return };
    let (mut ui, mut game) = character(&mut rec, HAT, None);
    let layout = open_window(&mut ui, &mut game, &mut rec);
    let at = bag_cell(&layout, &game, 1);
    click(&mut ui, &mut game, at);
    // the window is drawn at depth 100: the sheet's button and name must come after it, or the panel hides them
    let shown = labels(&ui, &game, &mut rec);
    let wear = shown.iter().find(|(_, t)| t == texts::ITEM_WEAR).expect("the sheet's button");
    assert!(wear.0 > 100, "the sheet is over the window: {wear:?}");
    let name = name_of(&rec, HAT);
    assert!(shown.iter().any(|(d, t)| *d > 100 && *t == name), "the sheet's name over the window");
}

#[test]
fn hovering_an_item_names_it_with_its_level_in_the_bag_and_in_a_worn_slot() {
    let Some(mut rec) = real_pack() else { return };
    let tip = texts::item_tip(&name_of(&rec, HAT), rec.lang.items.items[&HAT].level);
    let (mut ui, mut game) = character(&mut rec, HAT, None);
    let layout = open_window(&mut ui, &mut game, &mut rec);
    let at = bag_cell(&layout, &game, 1);
    assert!(sent(&ui.event(Event::Pointer { x: at.0, y: at.1 }, &mut game)).is_empty());
    assert!(labels(&ui, &game, &mut rec).iter().any(|(d, t)| *d > 100 && *t == tip), "the tooltip of the bag item");

    // an empty part of the window has no tooltip
    let grid = layout.widget(Role::Bag).expect("the bag grid");
    ui.event(Event::Pointer { x: grid.x + grid.w - 2.0, y: grid.y + grid.h - 2.0 }, &mut game);
    assert!(!labels(&ui, &game, &mut rec).iter().any(|(_, t)| *t == tip), "no item, no tooltip");

    let (mut ui, mut game) = character(&mut rec, HAT, Some(slot::HAT));
    let layout = open_window(&mut ui, &mut game, &mut rec);
    let (x, y) = centre_of_worn(&layout, slot::HAT);
    ui.event(Event::Pointer { x, y }, &mut game);
    assert!(labels(&ui, &game, &mut rec).iter().any(|(d, t)| *d > 100 && *t == tip), "the tooltip of the worn item");
}
