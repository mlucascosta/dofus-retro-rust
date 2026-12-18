//! The item sheet, the bag viewers with their filters, the search, the custom sets and the notice of a won item in the
//! `Ui` (C18): what the draw list holds and where, and what a click does to the state of each screen. Needs the real
//! pack (`DOFUS_RETRO_DADOS`); no window, no image.

use retro_game::items_ui::{self, Context, Group, Screen, Tab};
use retro_game::menus::{Control, Kind};
use retro_game::resources::Resources;
use retro_game::scene::{Drawing, Scene};
use retro_game::state::GameState;
use retro_game::template::{self, Fills};
use retro_game::ui::{Event, Request, Ui};
use retro_game::windows;
use retro_protocol::inventory::CarriedItem;
use retro_protocol::ClientMessage as C;
use retro_protocol::ServerMessage as S;

fn real_pack() -> Option<Resources> {
    let pack = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return None;
    }
    Resources::open(&pack, "pt").ok()
}

fn texts(s: &Scene) -> Vec<String> {
    s.items()
        .into_iter()
        .filter_map(|(_, d)| match d {
            Drawing::Label { text, .. } | Drawing::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn centre(r: (f32, f32, f32, f32)) -> (f32, f32) {
    (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)
}

fn click(ui: &mut Ui, game: &mut GameState, at: (f32, f32)) -> Vec<Request> {
    ui.event(Event::Click { x: at.0, y: at.1 }, game)
}

fn rect(ui: &Ui, screen: Screen, key: &str) -> (f32, f32, f32, f32) {
    ui.items.place(screen).unwrap_or_else(|| panic!("{screen:?} placed")).rect(key).unwrap_or_else(|| panic!("{key}"))
}

fn scene_texts(ui: &Ui, game: &GameState, rec: &mut Resources) -> Vec<String> {
    texts(&ui.scene(game, Some(rec)))
}

/// A model of the lang of this kind (the first one with a name).
fn model_of_kind(rec: &Resources, kind: u32) -> u32 {
    *rec.lang
        .items
        .items
        .iter()
        .find(|(_, i)| i.kind == kind && !i.name.is_empty())
        .map(|(id, _)| id)
        .unwrap_or_else(|| panic!("a model of kind {kind}"))
}

fn press(w: &mut World, screen: Screen, key: &str) -> Vec<Request> {
    let at = centre(rect(&w.ui, screen, key));
    click(&mut w.ui, &mut w.game, at)
}

struct World {
    ui: Ui,
    game: GameState,
    sword: u32,
    ring: u32,
    resource: u32,
}

/// A character with a worn sword (item 1, position 1), a ring in the bag (2), three of a resource (3) and a second
/// sword in the bag (4).
fn world(rec: &mut Resources) -> World {
    let mut ui = Ui::new(Some(rec));
    ui.screen = retro_game::ui::Screen::Game;
    let mut game = GameState::new(1);
    let (sword, ring, resource) = (model_of_kind(rec, 6), model_of_kind(rec, 9), model_of_kind(rec, 15));
    // an effect of the lang that reads a number, at 10 (0x0a)
    let effect = rec.lang.effect_texts.iter().find(|(_, t)| t.contains("#1")).map(|(id, _)| *id).expect("an effect");
    let effects = format!("{effect:x}#a#0#0#0d0+10");
    let put = |g: &mut GameState, id, model, quantity, position, effects: &str| {
        g.items.insert(id, CarriedItem { id, model, quantity, position, effects: effects.to_owned() });
        g.item_kinds.insert(model, rec.lang.items.items[&model].kind);
    };
    put(&mut game, 1, sword, 1, Some(1), &effects);
    put(&mut game, 2, ring, 1, None, "");
    put(&mut game, 3, resource, 3, None, "");
    put(&mut game, 4, sword, 1, None, &effects);
    World { ui, game, sword, ring, resource }
}

#[test]
fn every_mold_the_module_calls_is_in_the_pack_and_in_the_families() {
    let Some(mut rec) = real_pack() else { return };
    let families: Vec<&str> = retro_game::window_panels::molds().collect();
    for m in items_ui::MOLDS {
        assert!(template::measure(&mut rec, m, (0.0, 0.0), &Fills::default()).is_some(), "{m} opens");
        assert!(families.contains(&m), "{m} is one of the window families");
    }
    let mut sorted = items_ui::MOLDS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), items_ui::MOLDS.len());
}

#[test]
fn the_sheet_shows_the_item_its_effects_and_a_button_that_wears_it() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let name = rec.lang.items.items[&w.sword].name.clone();
    // the item in the bag (4): the action wears it
    w.ui.items.open_sheet(4, Screen::Sheet);
    let shown = scene_texts(&w.ui, &w.game, &mut rec);
    assert!(shown.contains(&name), "the name of the item");
    assert!(shown.iter().any(|t| t.contains("10")), "the effect with its value: {shown:?}");
    assert!(shown.contains(&"Equipar".to_owned()));
    // the tabs: characteristics reads the kind and the level, conditions says there are none
    let r = rect(&w.ui, Screen::Sheet, "tab1");
    click(&mut w.ui, &mut w.game, (r.0 + r.2 - 6.0, r.1 + r.3 / 2.0));
    assert_eq!(w.ui.items.sheet.tab, Tab::Characteristics);
    assert!(scene_texts(&w.ui, &w.game, &mut rec).iter().any(|t| t.starts_with("Tipo:")));
    let r = rect(&w.ui, Screen::Sheet, "tab2");
    click(&mut w.ui, &mut w.game, (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0));
    assert_eq!(w.ui.items.sheet.tab, Tab::Conditions);
    assert!(scene_texts(&w.ui, &w.game, &mut rec).contains(&"Nenhuma condição".to_owned()));
    // the action button wears it and closes the sheet
    let out = press(&mut w, Screen::Sheet, "action");
    assert_eq!(out.len(), 1);
    assert!(matches!(&out[0], Request::Send(C::MoveItem { id: 4, quantity: None, .. })), "{out:?}");
    assert!(!w.ui.items.is_open(Screen::Sheet));
}

#[test]
fn the_worn_item_sheet_takes_it_off_and_the_close_button_closes() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.items.open_sheet(1, Screen::SheetLite);
    assert!(scene_texts(&w.ui, &w.game, &mut rec).contains(&"Desequipar".to_owned()));
    let out = press(&mut w, Screen::SheetLite, "action");
    assert_eq!(out, vec![Request::Send(C::MoveItem { id: 1, position: -1, quantity: None })]);
    // the tall variant and the window variant answer the same
    w.ui.items.open_sheet(2, Screen::SheetTall);
    assert!(w.ui.items.is_open(Screen::SheetTall) && !w.ui.items.is_open(Screen::SheetLite));
    w.ui.items.open_sheet(2, Screen::Sheet);
    press(&mut w, Screen::Sheet, "close");
    assert!(!w.ui.items.any_open());
}

#[test]
fn the_bag_viewer_filters_by_type_and_a_second_click_wears_the_item() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.toggle_items(Screen::Bag);
    let shown = |w: &World, rec: &mut Resources| scene_texts(&w.ui, &w.game, rec);
    assert!(shown(&w, &mut rec).contains(&"3".to_owned()), "the cell of the resource shows its quantity");
    // equipment only: the resource (and the ring? a ring is equipment) -- the resource goes away
    press(&mut w, Screen::Bag, "filter0");
    assert_eq!(w.ui.items.bag.filter, Some(Group::Equipment));
    let kept: Vec<u32> = items_ui::visible_items(&w.game, w.ui.items.bag.filter).iter().map(|i| i.id).collect();
    assert_eq!(kept, vec![4, 2], "the bag order: by kind, the sword before the ring");
    assert!(!shown(&w, &mut rec).contains(&"3".to_owned()));
    // the first click on the first cell picks, the second wears
    let g = rect(&w.ui, Screen::Bag, "grid");
    let columns = template::grid_columns(g.2, g.3) as f32;
    let cell = (g.0 + g.2 / columns / 2.0, g.1 + g.2 / columns / 2.0);
    assert!(click(&mut w.ui, &mut w.game, cell).is_empty());
    assert_eq!(w.ui.items.bag.picked, Some(4));
    let out = click(&mut w.ui, &mut w.game, cell);
    assert!(matches!(&out[..], [Request::Send(C::MoveItem { id: 4, quantity: None, .. })]), "{out:?}");
    // the same button again turns the filter off; the resources button keeps the resource only
    press(&mut w, Screen::Bag, "filter0");
    assert_eq!(w.ui.items.bag.filter, None);
    press(&mut w, Screen::Bag, "filter2");
    let kept: Vec<u32> = items_ui::visible_items(&w.game, w.ui.items.bag.filter).iter().map(|i| i.id).collect();
    assert_eq!(kept, vec![3]);
    let _ = (w.ring, w.resource);
}

#[test]
fn the_slot_art_follows_the_cells_and_the_exchange_has_its_own() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.toggle_items(Screen::Bag);
    let draw = |w: &World, rec: &mut Resources, exchange: bool| {
        let mut c = Scene::new(742, 432, [0, 0, 0, 255]);
        w.ui.items.draw(&mut c, rec, &w.game, Context { exchange, ..Context::default() });
        c.items().len()
    };
    let plain = draw(&w, &mut rec, false);
    let exchange = draw(&w, &mut rec, true);
    assert!(plain > 0 && exchange > 0);
    // a picked cell adds the highlight art
    w.ui.items.bag.picked = Some(3);
    assert!(draw(&w, &mut rec, false) > plain);
    // the list variant draws the rows by the row mold: the names of the three bag items
    w.ui.items.close(Screen::Bag);
    w.ui.toggle_items(Screen::BagList);
    let names = scene_texts(&w.ui, &w.game, &mut rec);
    for m in [w.ring, w.resource, w.sword] {
        assert!(names.iter().any(|t| t.starts_with(&rec.lang.items.items[&m].name)), "row of model {m}");
    }
}

#[test]
fn the_search_lists_the_items_by_name_and_view_opens_the_sheet() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let ring = rec.lang.items.items[&w.ring].name.clone();
    w.ui.toggle_items(Screen::Search);
    assert!(w.ui.items.wants_keys());
    assert!(scene_texts(&w.ui, &w.game, &mut rec).contains(&"4 item(ns) encontrado(s)".to_owned()));
    for c in ring.chars() {
        w.ui.event(Event::Text(c), &mut w.game);
    }
    let shown = scene_texts(&w.ui, &w.game, &mut rec);
    assert!(shown.contains(&ring), "the typed text and the row");
    assert!(shown.iter().any(|t| t.starts_with("1 item") || t.starts_with("2 item")));
    w.ui.event(Event::Backspace, &mut w.game);
    assert_eq!(w.ui.items.search.text.chars().count(), ring.chars().count() - 1);
    if let Some(c) = ring.chars().last() {
        w.ui.event(Event::Text(c), &mut w.game);
    }
    let list = rect(&w.ui, Screen::Search, "items");
    click(&mut w.ui, &mut w.game, (list.0 + 10.0, list.1 + 5.0));
    assert_eq!(w.ui.items.search.picked, Some(0));
    press(&mut w, Screen::Search, "view");
    assert!(w.ui.items.is_open(Screen::SheetLite));
    assert!(game_item_is_a_ring(&w));
    press(&mut w, Screen::SheetLite, "action");
    assert!(!w.ui.items.is_open(Screen::SheetLite));
}

fn game_item_is_a_ring(w: &World) -> bool {
    w.game.items[&w.ui.items.sheet.item].model == w.ring
}

#[test]
fn the_custom_sets_save_load_edit_and_erase() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.toggle_items(Screen::Sets);
    // nothing picked: the buttons do nothing
    assert!(press(&mut w, Screen::Sets, "load").is_empty());
    // save what is worn (the sword at 1) in the first place
    press(&mut w, Screen::Sets, "save");
    assert_eq!(w.ui.items.sets.picked, Some(0));
    let set = w.ui.items.sets.places[0].clone().expect("saved");
    assert_eq!(set.pieces, vec![(1, w.sword)]);
    let name = rec.lang.items.items[&w.sword].name.clone();
    assert!(scene_texts(&w.ui, &w.game, &mut rec).contains(&name), "the row of the set names its item");
    // take the sword off: loading puts the sword of the bag back on its place
    w.game.items.get_mut(&1).unwrap().position = None;
    let out = press(&mut w, Screen::Sets, "load");
    assert_eq!(out, vec![Request::Send(C::MoveItem { id: 1, position: 1, quantity: None })]);
    // the editor: a new name and the icon of the piece
    press(&mut w, Screen::Sets, "edit");
    assert!(w.ui.items.is_open(Screen::SetEdit) && w.ui.items.wants_keys());
    for _ in 0..set.name.chars().count() {
        w.ui.event(Event::Backspace, &mut w.game);
    }
    for c in "Meu jogo".chars() {
        w.ui.event(Event::Text(c), &mut w.game);
    }
    assert!(scene_texts(&w.ui, &w.game, &mut rec).contains(&"Meu jogo_".to_owned()));
    press(&mut w, Screen::SetEdit, "save");
    assert_eq!(w.ui.items.sets.places[0].as_ref().unwrap().name, "Meu jogo");
    // erase it from the editor
    press(&mut w, Screen::Sets, "edit");
    press(&mut w, Screen::SetEdit, "delete");
    assert!(w.ui.items.sets.places[0].is_none() && w.ui.items.sets.picked.is_none());
    assert!(w.ui.items.is_open(Screen::Sets) && !w.ui.items.is_open(Screen::SetEdit));
}

#[test]
fn a_container_of_the_sets_window_picks_its_place_and_gets_the_highlight() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.toggle_items(Screen::Sets);
    let before = w.ui.scene(&w.game, Some(&mut rec)).items().len();
    press(&mut w, Screen::Sets, "slot3");
    assert_eq!(w.ui.items.sets.picked, Some(3));
    assert!(w.ui.scene(&w.game, Some(&mut rec)).items().len() > before, "the highlight is drawn over the container");
}

#[test]
fn a_won_item_shows_the_notice_for_a_few_seconds() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let name = rec.lang.items.items[&w.resource].name.clone();
    let add = S::ItemsAdded(vec![CarriedItem {
        id: 9,
        model: w.resource,
        quantity: 2,
        position: None,
        effects: String::new(),
    }]);
    w.ui.message(&add, &mut w.game);
    let found = w.ui.items.found.expect("the notice");
    assert_eq!((found.model, found.quantity), (w.resource, 2));
    // the text area breaks the line to fit: the first words are on the first row
    let line = "Você obteve".to_owned();
    assert!(scene_texts(&w.ui, &w.game, &mut rec).iter().any(|t| t.starts_with(&line)));
    let _ = name;
    let mut late = Scene::new(742, 432, [0, 0, 0, 255]);
    w.ui.items.draw(
        &mut late,
        &mut rec,
        &w.game,
        Context { now_ms: found.at_ms + items_ui::FOUND_MS, ..Context::default() },
    );
    assert!(!texts(&late).iter().any(|t| t.starts_with(&line)), "gone after its time");
}

#[test]
fn the_inventory_window_gets_the_sheet_inline_and_the_slot_highlight_for_the_picked_item() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let (win, _) = windows::Window::open(windows::Kind::Inventory, &mut w.game);
    w.ui.window = Some(win);
    let plain = w.ui.scene(&w.game, Some(&mut rec)).items().len();
    assert!(!scene_texts(&w.ui, &w.game, &mut rec).contains(&"Equipar".to_owned()));
    w.ui.window.as_mut().unwrap().picked_item = Some(4);
    let shown = scene_texts(&w.ui, &w.game, &mut rec);
    assert!(shown.contains(&"Equipar".to_owned()), "the viewer inside the window");
    assert!(w.ui.scene(&w.game, Some(&mut rec)).items().len() > plain);
    // the sword's place is taken by the worn one: the quick highlight, not the plain one
    w.ui.window.as_mut().unwrap().picked_item = Some(2);
    assert!(w.ui.scene(&w.game, Some(&mut rec)).items().len() > plain);
}

#[test]
fn the_shortcut_rows_the_bar_frames_and_the_door_code_cells_are_drawn_by_their_molds() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let count = |w: &World, rec: &mut Resources| w.ui.scene(&w.game, Some(rec)).items().len();
    let base = count(&w, &mut rec);
    // the bar: a background and a border for each of the fifteen slots
    w.ui.toggle_menu(Kind::SlotBar);
    let bar = count(&w, &mut rec);
    assert!(bar >= base + 30, "{base} -> {bar}");
    let slot = w.ui.menus.layout(Kind::SlotBar).unwrap().rect(Control::Slot(2)).expect("slot 2");
    click(&mut w.ui, &mut w.game, centre(slot));
    assert_eq!(w.ui.menus.slot_bar.used, Some(2));
    assert!(count(&w, &mut rec) > bar, "the used slot gets its highlight");
    // the door code: eight cells, the cursor, ten symbol frames
    w.ui.toggle_menu(Kind::KeyCode);
    let code = count(&w, &mut rec);
    let symbol = w.ui.menus.layout(Kind::KeyCode).unwrap().rect(Control::Symbol(4)).expect("symbol 4");
    click(&mut w.ui, &mut w.game, centre(symbol));
    assert_eq!(w.ui.menus.key_code.last, Some(4));
    assert!(count(&w, &mut rec) > code, "the picked symbol gets its highlight");
    // the shortcut window: its rows come from the row mold, with the description on each
    w.ui.toggle_menu(Kind::Shortcuts);
    let first =
        w.ui.menus
            .shortcuts
            .as_ref()
            .expect("window")
            .page_rows(w.ui.menus.layout(Kind::Shortcuts).unwrap().rect(Control::List).unwrap());
    assert!(first.len() > 3 && first[0].heading);
    let shown = scene_texts(&w.ui, &w.game, &mut rec);
    assert!(shown.contains(&first[0].name) && shown.contains(&first[1].name));
}
