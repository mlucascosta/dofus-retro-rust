//! Game windows drawn from pack templates (`17-personagem.md` §4), with a synthetic pack plus hand-written window
//! templates: the list of the spells window draws one row per spell with the row template, a click on the "+" of a
//! row asks to raise that spell, and a spell picked in the window goes to the place of the bar that is clicked.

use retro_data::png::Image;
use retro_game::compositor::{CpuCompositor, Painter};
use retro_game::resources::{Resources, PROGRAM_FOLDER};
use retro_game::state::GameState;
use retro_game::synthetic;
use retro_game::ui::{Event, Request, Role, Screen, Ui};
use retro_game::windows::Kind;
use retro_protocol::map::{LearnedSpell, Stats};
use retro_protocol::ClientMessage as C;
use serde_json::{json, Value};

fn component(name: &str, kind: &str, depth: u32, rect: [f64; 4], params: Value) -> Value {
    let [x, y, w, h] = rect;
    json!({"nome": name, "profundidade": depth, "tipo": kind, "simbolo": depth, "x": x, "y": y, "escala": [1.0, 1.0],
        "giro": [0.0, 0.0], "caixa": [x, y, x + w, y + h], "largura": w, "altura": h, "tamanho": [w, h],
        "parametros": params, "cor": null, "arte": null})
}

/// The synthetic pack with a spells window: a panel, a close button, a list of 30-pixel rows and the points text;
/// each row has a name, a level and a "+" at its right end.
fn pack(name: &str) -> (std::path::PathBuf, Resources) {
    let p = std::env::temp_dir().join(format!("retro-windows-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    synthetic::write_pack(&p).unwrap();
    let folder = p.join(PROGRAM_FOLDER).join("moldes");
    std::fs::create_dir_all(&folder).unwrap();
    let window = json!({"formato": "leiaute-1", "tela": "Spells", "quadros": 1, "componentes": [
        component("_winBackground", "Window", 1, [300.0, 20.0, 320.0, 300.0], json!({})),
        component("_btnClose", "Button", 2, [600.0, 24.0, 12.0, 12.0], json!({})),
        component("_lblPoints", "Label", 3, [310.0, 44.0, 50.0, 16.0], json!({})),
        component("_dgSpells", "DataGrid", 4, [310.0, 70.0, 300.0, 240.0],
            json!({"cellRenderer": "SpellsItem", "rowHeight": 30})),
    ]});
    let row = json!({"formato": "leiaute-1", "tela": "SpellsItem", "quadros": 1, "componentes": [
        component("_ldrIcon", "GAPILoader", 1, [3.0, 3.0, 24.0, 24.0], json!({})),
        component("_lblName", "Label", 2, [30.0, 0.0, 200.0, 16.0], json!({})),
        component("_lblLevel", "Label", 3, [200.0, 0.0, 70.0, 12.0], json!({})),
        component("_btnBoost", "Button", 4, [275.0, 16.0, 12.0, 12.0], json!({})),
    ]});
    let inventory = json!({"formato": "leiaute-1", "tela": "Inventory", "quadros": 1, "componentes": [
        component("_winInventory", "Window", 1, [240.0, 20.0, 490.0, 400.0], json!({})),
        component("_btnClose", "Button", 2, [712.0, 26.0, 12.0, 12.0], json!({})),
        component("_ctr6", "Container", 3, [388.0, 62.0, 30.0, 30.0],
            json!({"backgroundRenderer": "UI_InventoryContainerBackground"})),
        component("_lblPicked", "Label", 4, [253.0, 333.0, 316.0, 20.0], json!({})),
        component("_lblKamas", "Label", 5, [296.0, 216.0, 85.0, 20.0], json!({})),
        component("_cgGrid", "ContainerGrid", 6, [581.0, 124.0, 140.0, 70.0], json!({})),
    ]});
    std::fs::write(folder.join("UI_Inventory.json"), inventory.to_string()).unwrap();
    // the slot background of the original: parts of one pixel that its code stretches
    let background = json!({"formato": "leiaute-1", "tela": "SlotBackground", "quadros": 1, "componentes": [
        component("_mcBg", "Rectangle", 1, [0.0, 0.0, 1.0, 1.0], json!({})),
    ]});
    std::fs::write(folder.join("UI_InventoryContainerBackground.json"), background.to_string()).unwrap();
    std::fs::write(folder.join("UI_Spells.json"), window.to_string()).unwrap();
    std::fs::write(folder.join("SpellsItem.json"), row.to_string()).unwrap();
    let r = Resources::open(&p, "pt").unwrap();
    (p, r)
}

fn frame(ui: &Ui, game: &GameState, rec: &mut Resources) -> Image {
    let s = ui.scene(game, Some(&mut *rec));
    CpuCompositor::default().draw(&s, rec).clone()
}

fn sent(v: &[Request]) -> Vec<C> {
    v.iter().filter_map(|r| if let Request::Send(c) = r { Some(c.clone()) } else { None }).collect()
}

#[test]
fn the_spells_window_lists_raises_and_puts_on_the_bar() {
    let (root, mut rec) = pack("spells");
    let mut ui = Ui::new(Some(&mut rec));
    ui.screen = Screen::Game;
    let mut game = GameState::new(1);
    let mut stats = Stats::minimal((55, 55), 6, 3, 100);
    stats.groups[3] = "1".into();
    game.stats = Some(stats);
    game.spells = vec![
        LearnedSpell { id: 1, level: 1, position: "1".into() },
        LearnedSpell { id: 2, level: 2, position: "2".into() },
    ];

    // the roles of the window came from the pack: the list, and the "+" inside a row
    let layout = ui.window_layouts.iter().find(|(k, _)| *k == Kind::Spells).map(|(_, l)| l.clone()).expect("layout");
    let list = layout.widget(Role::Rows).expect("the list");
    let rows = layout.row.clone().expect("the row layout");
    assert_eq!(rows.height, 30.0);
    let plus = rows.widgets.iter().find(|(r, _)| *r == Role::RowRaise).map(|(_, w)| *w).expect("the +");

    // closed: nothing of the window is drawn; open: the "+" of the first row shows, the second row has none (its
    // spell costs two points and there is one)
    let before = frame(&ui, &game, &mut rec);
    ui.toggle(Kind::Spells, &mut game);
    let open = frame(&ui, &game, &mut rec);
    let at = |img: &Image, row: f32| {
        img.point((list.x + plus.x + plus.w / 2.0) as u32, (list.y + row * rows.height + plus.y + plus.h / 2.0) as u32)
    };
    assert_ne!(at(&open, 0.0), at(&before, 0.0), "the + of the first row is drawn");
    assert_ne!(at(&open, 0.0), at(&open, 1.0), "no + on the row that cannot be raised");

    // a click on the "+" asks to raise the first spell; on the second row it only picks the row
    let click = |ui: &mut Ui, game: &mut GameState, row: f32, on_plus: bool| {
        let x = if on_plus { list.x + plus.x + plus.w / 2.0 } else { list.x + 40.0 };
        ui.event(Event::Click { x, y: list.y + row * rows.height + plus.y + plus.h / 2.0 }, game)
    };
    assert_eq!(sent(&click(&mut ui, &mut game, 0.0, true)), [C::BoostSpell(1)]);
    assert_eq!(sent(&click(&mut ui, &mut game, 1.0, true)), [], "not enough points: no request");
    assert_eq!(ui.window.as_ref().unwrap().selected, Some(1));

    // with the second spell picked, a click on place 5 of the bar asks to put it there
    let slot = ui.layout(Screen::Game).widget(Role::Shortcut(5)).expect("place 5 of the bar");
    let out = ui.event(Event::Click { x: slot.x + slot.w / 2.0, y: slot.y + slot.h / 2.0 }, &mut game);
    assert_eq!(sent(&out), [C::MoveSpell { spell: 2, position: 5 }]);

    // the answer of the server moves it in the state, and the close button closes the window
    game.apply(&retro_protocol::ServerMessage::SpellMoved { spell: 2, position: 5 });
    assert_eq!(game.spells[1].in_bar(), Some(5));
    let close = layout.widget(Role::CloseWindow).unwrap();
    ui.event(Event::Click { x: close.x + 2.0, y: close.y + 2.0 }, &mut game);
    assert!(ui.window.is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_inventory_window_picks_wears_takes_off_and_uses() {
    use retro_game::template::{SLOT_FRAME, SLOT_PICKED};
    use retro_protocol::inventory::{slot, CarriedItem};
    use retro_protocol::ServerMessage as S;
    let (root, mut rec) = pack("inventory");
    // the roles of this test window: the names of the hand-written template stand for the real ones
    let template = retro_game::ui_roles::ScreenTemplate {
        roles: &[
            (Role::WindowPanel, "_winInventory"),
            (Role::CloseWindow, "_btnClose"),
            (Role::Worn(6), "_ctr6"),
            (Role::Bag, "_cgGrid"),
        ],
        hidden: &[],
        labels: &[],
        ..retro_game::ui_roles::INVENTORY_WINDOW
    };
    let layout = retro_game::ui::ScreenLayout::window_from_pack(&mut rec, &template).expect("layout");
    let mut ui = Ui::new(Some(&mut rec));
    ui.window_layouts.retain(|(k, _)| *k != Kind::Inventory);
    ui.window_layouts.push((Kind::Inventory, layout.clone()));
    ui.screen = Screen::Game;
    let mut game = GameState::new(1);
    game.item_kinds.insert(100, 16);
    let item = |id, model, quantity| CarriedItem { id, model, quantity, position: None, effects: String::new() };
    game.apply(&S::ItemsAdded(vec![item(1, 100, 1), item(2, 999, 3)]));
    ui.toggle(Kind::Inventory, &mut game);

    let grid = layout.widget(Role::Bag).unwrap();
    let side = grid.w / 4.0;
    let cell = |ui: &mut Ui, game: &mut GameState, i: f32| {
        ui.event(Event::Click { x: grid.x + i * side + side / 2.0, y: grid.y + side / 2.0 }, game)
    };
    let corner = |img: &Image, i: f32| img.point((grid.x + i * side + 1.0) as u32, (grid.y + 1.0) as u32).unwrap();

    // the first click picks the hat (its cell gets the picked frame), the second one asks to wear it on the head
    assert_eq!(corner(&frame(&ui, &game, &mut rec), 0.0), SLOT_FRAME);
    assert_eq!(sent(&cell(&mut ui, &mut game, 0.0)), []);
    assert_eq!(corner(&frame(&ui, &game, &mut rec), 0.0), SLOT_PICKED);
    assert_eq!(corner(&frame(&ui, &game, &mut rec), 1.0), SLOT_FRAME);
    let wear = C::MoveItem { id: 1, position: i32::from(slot::HAT), quantity: None };
    assert_eq!(sent(&cell(&mut ui, &mut game, 0.0)), [wear]);
    game.apply(&S::ItemMoved { id: 1, position: Some(slot::HAT) });

    // worn, it leaves the grid: the other item is now in the first cell; two clicks use it
    assert_eq!(sent(&cell(&mut ui, &mut game, 0.0)), []);
    assert_eq!(sent(&cell(&mut ui, &mut game, 0.0)), [C::UseItem(2)]);
    // an empty cell asks nothing
    assert_eq!(sent(&cell(&mut ui, &mut game, 3.0)), []);

    // the head slot is drawn as a slot (frame and inside)
    let head = layout.widget(Role::Worn(6)).unwrap();
    assert_eq!(frame(&ui, &game, &mut rec).point(head.x as u32, head.y as u32).unwrap(), SLOT_FRAME);
    // a click on the head slot takes the hat off
    let out = ui.event(Event::Click { x: head.x + 5.0, y: head.y + 5.0 }, &mut game);
    assert_eq!(sent(&out), [C::MoveItem { id: 1, position: -1, quantity: None }]);
    let _ = std::fs::remove_dir_all(root);
}
