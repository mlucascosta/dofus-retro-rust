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

#[test]
fn the_shop_window_picks_buys_and_sells() {
    use retro_game::template::{ITEM_ROW, SLOT_PICKED};
    use retro_protocol::inventory::{CarriedItem, ShopOffer};
    use retro_protocol::ServerMessage as S;
    let (root, mut rec) = pack("shop");
    let folder = root.join(PROGRAM_FOLDER).join("moldes");
    let shop = json!({"formato": "leiaute-1", "tela": "NpcShop", "quadros": 1, "componentes": [
        component("_winShop", "Window", 1, [5.0, 130.0, 730.0, 290.0], json!({})),
        component("_goods", "Rectangle", 2, [8.0, 160.0, 195.0, 180.0], json!({})),
        component("_bag", "Rectangle", 3, [539.0, 160.0, 195.0, 180.0], json!({})),
        component("_lblName", "Label", 4, [220.0, 140.0, 250.0, 20.0], json!({})),
        component("_btnBuy", "Button", 5, [229.0, 342.0, 120.0, 20.0], json!({})),
        component("_btnSell", "Button", 6, [392.0, 342.0, 120.0, 20.0], json!({})),
        component("_btnClose", "Button", 7, [717.0, 140.0, 12.0, 12.0], json!({})),
    ]});
    std::fs::write(folder.join("UI_NpcShop.json"), shop.to_string()).unwrap();
    let mut rec2 = Resources::open(&root, "pt").unwrap();
    std::mem::swap(&mut rec, &mut rec2);
    let template = retro_game::ui_roles::ScreenTemplate {
        roles: &[
            (Role::WindowPanel, "_winShop"),
            (Role::CloseWindow, "_btnClose"),
            (Role::ItemList(0), "_goods"),
            (Role::ItemList(1), "_bag"),
            (Role::Value(retro_game::ui_roles::text::NAME), "_lblName"),
            (Role::Buy, "_btnBuy"),
            (Role::Sell, "_btnSell"),
        ],
        hidden: &[],
        labels: &[],
        ..retro_game::ui_roles::SHOP_WINDOW
    };
    let layout = retro_game::ui::ScreenLayout::window_from_pack(&mut rec, &template).expect("layout");
    let mut ui = Ui::new(Some(&mut rec));
    ui.window_layouts.retain(|(k, _)| *k != Kind::Shop);
    ui.window_layouts.push((Kind::Shop, layout.clone()));
    ui.screen = Screen::Game;
    let mut game = GameState::new(1);
    game.apply(&S::ItemsAdded(vec![CarriedItem {
        id: 7,
        model: 100,
        quantity: 3,
        position: None,
        effects: String::new(),
    }]));
    let opened = S::ExchangeStarted { kind: 0, target: Some(-2) };
    ui.message(&opened, &mut game);
    game.apply(&opened);
    let offer = |model, price| ShopOffer { model, effects: String::new(), currency: None, price, rest: ";".into() };
    game.apply(&S::ShopOffers(vec![offer(100, 10), offer(101, 250)]));
    assert_eq!(ui.window.as_ref().map(|w| w.kind), Some(Kind::Shop));

    let (goods, bag) = (layout.widget(Role::ItemList(0)).unwrap(), layout.widget(Role::ItemList(1)).unwrap());
    let (buy, sell) = (layout.widget(Role::Buy).unwrap(), layout.widget(Role::Sell).unwrap());
    let click = |ui: &mut Ui, game: &mut GameState, x: f32, y: f32| sent(&ui.event(Event::Click { x, y }, game));
    let row = |i: f32| ITEM_ROW * i + ITEM_ROW / 2.0;
    let edge = |img: &Image, w: &retro_game::ui::Widget, i: f32| {
        img.point((w.x + w.w - 2.0) as u32, (w.y + ITEM_ROW * i + 1.0) as u32).unwrap()
    };

    // nothing picked: the buttons do nothing
    assert_eq!(click(&mut ui, &mut game, buy.x + 5.0, buy.y + 5.0), []);
    assert_ne!(edge(&frame(&ui, &game, &mut rec), &goods, 1.0), SLOT_PICKED);

    // the second thing on sale is picked (its row is highlighted) and bought, one at a time
    assert_eq!(click(&mut ui, &mut game, goods.x + 30.0, goods.y + row(1.0)), []);
    assert_eq!(ui.window.as_ref().unwrap().selected, Some(1));
    assert_eq!(edge(&frame(&ui, &game, &mut rec), &goods, 1.0), SLOT_PICKED);
    assert_eq!(click(&mut ui, &mut game, sell.x + 5.0, sell.y + 5.0), []);
    assert_eq!(click(&mut ui, &mut game, buy.x + 5.0, buy.y + 5.0), [C::ShopBuy { model: 101, quantity: 1 }]);

    // an item of the bag is picked instead and sold
    assert_eq!(click(&mut ui, &mut game, bag.x + 30.0, bag.y + row(0.0)), []);
    let img = frame(&ui, &game, &mut rec);
    assert_eq!(edge(&img, &bag, 0.0), SLOT_PICKED);
    assert_ne!(edge(&img, &goods, 1.0), SLOT_PICKED);
    assert_eq!(click(&mut ui, &mut game, buy.x + 5.0, buy.y + 5.0), []);
    assert_eq!(click(&mut ui, &mut game, sell.x + 5.0, sell.y + 5.0), [C::ShopSell { item: 7, quantity: 1 }]);

    // a click under the last row picks nothing; closing tells the server
    assert_eq!(click(&mut ui, &mut game, bag.x + 30.0, bag.y + row(4.0)), []);
    assert_eq!(ui.window.as_ref().unwrap().selected, None);
    let close = layout.widget(Role::CloseWindow).unwrap();
    assert_eq!(click(&mut ui, &mut game, close.x + 3.0, close.y + 3.0), [C::ExchangeLeave]);
    assert!(ui.window.is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_bank_window_picks_moves_and_shows_kamas() {
    use retro_game::template::{SLOT_FRAME, SLOT_PICKED};
    use retro_protocol::inventory::CarriedItem;
    use retro_protocol::ServerMessage as S;
    let (root, _) = pack("bank");
    let folder = root.join(PROGRAM_FOLDER).join("moldes");
    let storage = json!({"formato": "leiaute-1", "tela": "Storage", "quadros": 1, "componentes": [
        component("_winStorage", "Window", 1, [10.0, 80.0, 720.0, 340.0], json!({})),
        component("_cgBank", "ContainerGrid", 2, [20.0, 112.0, 172.0, 129.0], json!({})),
        component("_cgBag", "ContainerGrid", 3, [550.0, 112.0, 172.0, 129.0], json!({})),
        component("_lblBankKamas", "Label", 4, [72.0, 396.0, 80.0, 18.0], json!({})),
        component("_lblBagKamas", "Label", 5, [602.0, 396.0, 80.0, 18.0], json!({})),
        component("_lblName", "Label", 6, [220.0, 84.0, 250.0, 20.0], json!({})),
        component("_btnClose", "Button", 7, [712.0, 89.0, 12.0, 12.0], json!({})),
    ]});
    std::fs::write(folder.join("UI_Storage.json"), storage.to_string()).unwrap();
    let mut rec = Resources::open(&root, "pt").unwrap();
    use retro_game::ui_roles::text;
    let template = retro_game::ui_roles::ScreenTemplate {
        roles: &[
            (Role::WindowPanel, "_winStorage"),
            (Role::CloseWindow, "_btnClose"),
            (Role::ItemGrid(0), "_cgBank"),
            (Role::ItemGrid(1), "_cgBag"),
            (Role::KamasOf(0), "_lblBankKamas"),
            (Role::KamasOf(1), "_lblBagKamas"),
            (Role::Value(text::NAME), "_lblName"),
        ],
        hidden: &[],
        labels: &[],
        ..retro_game::ui_roles::BANK_WINDOW
    };
    let layout = retro_game::ui::ScreenLayout::window_from_pack(&mut rec, &template).expect("layout");
    let mut ui = Ui::new(Some(&mut rec));
    ui.window_layouts.retain(|(k, _)| *k != Kind::Bank);
    ui.window_layouts.push((Kind::Bank, layout.clone()));
    ui.screen = Screen::Game;
    let mut game = GameState::new(1);
    let item = |id, model, quantity| CarriedItem { id, model, quantity, position: None, effects: String::new() };
    game.apply(&S::ItemsAdded(vec![item(7, 100, 3)]));
    let opened = S::ExchangeStarted { kind: 5, target: None };
    ui.message(&opened, &mut game);
    game.apply(&opened);
    game.apply(&S::BankContents { items: vec![item(40, 101, 2)], kamas: 500 });
    assert_eq!(ui.window.as_ref().map(|w| w.kind), Some(Kind::Bank));

    let (bank, bag) = (layout.widget(Role::ItemGrid(0)).unwrap(), layout.widget(Role::ItemGrid(1)).unwrap());
    let side = bank.w / 4.0;
    let click = |ui: &mut Ui, game: &mut GameState, x: f32, y: f32| sent(&ui.event(Event::Click { x, y }, game));
    let corner = |img: &Image, g: &retro_game::ui::Widget| img.point((g.x + 1.0) as u32, (g.y + 1.0) as u32).unwrap();

    // the first click on what the bank holds picks it (its cell gets the picked frame); the second takes one out
    assert_eq!(corner(&frame(&ui, &game, &mut rec), &bank), SLOT_FRAME);
    assert_eq!(click(&mut ui, &mut game, bank.x + side / 2.0, bank.y + side / 2.0), []);
    assert_eq!(ui.window.as_ref().unwrap().picked_item, Some(40));
    assert_eq!(corner(&frame(&ui, &game, &mut rec), &bank), SLOT_PICKED);
    let take = C::TradeItem { add: false, item: 40, quantity: 1 };
    assert_eq!(click(&mut ui, &mut game, bank.x + side / 2.0, bank.y + side / 2.0), [take]);

    // an item of the bag: picked, then stored one at a time
    assert_eq!(click(&mut ui, &mut game, bag.x + side / 2.0, bag.y + side / 2.0), []);
    assert_eq!(ui.window.as_ref().unwrap().picked_item, Some(7));
    let img = frame(&ui, &game, &mut rec);
    assert_eq!((corner(&img, &bag), corner(&img, &bank)), (SLOT_PICKED, SLOT_FRAME));
    let store = C::TradeItem { add: true, item: 7, quantity: 1 };
    assert_eq!(click(&mut ui, &mut game, bag.x + side / 2.0, bag.y + side / 2.0), [store]);

    // an empty cell picks nothing
    assert_eq!(click(&mut ui, &mut game, bag.x + side * 2.5, bag.y + side / 2.0), []);
    assert_eq!(ui.window.as_ref().unwrap().picked_item, None);

    // the kamas: the bag's deposit ten, the bank's withdraw ten
    let (bank_kamas, bag_kamas) = (layout.widget(Role::KamasOf(0)).unwrap(), layout.widget(Role::KamasOf(1)).unwrap());
    assert_eq!(click(&mut ui, &mut game, bag_kamas.x + 5.0, bag_kamas.y + 5.0), [C::TradeKamas(10)]);
    assert_eq!(click(&mut ui, &mut game, bank_kamas.x + 5.0, bank_kamas.y + 5.0), [C::TradeKamas(-10)]);

    // closing tells the server
    let close = layout.widget(Role::CloseWindow).unwrap();
    assert_eq!(click(&mut ui, &mut game, close.x + 3.0, close.y + 3.0), [C::ExchangeLeave]);
    assert!(ui.window.is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_trade_window_offers_takes_back_and_confirms() {
    use retro_game::template::SLOT_PICKED;
    use retro_protocol::inventory::{CarriedItem, TradeItem};
    use retro_protocol::ServerMessage as S;
    let (root, _) = pack("trade");
    let folder = root.join(PROGRAM_FOLDER).join("moldes");
    let exchange = json!({"formato": "leiaute-1", "tela": "Exchange", "quadros": 1, "componentes": [
        component("_winExchange", "Window", 1, [16.0, 61.0, 714.0, 330.0], json!({})),
        component("_cgDistant", "ContainerGrid", 2, [39.0, 297.0, 280.0, 76.0], json!({})),
        component("_cgLocal", "ContainerGrid", 3, [431.0, 297.0, 280.0, 76.0], json!({})),
        component("_cgGrid", "ContainerGrid", 4, [417.0, 135.0, 300.0, 96.0], json!({})),
        component("_lblLocalKamas", "Label", 5, [449.0, 279.0, 124.0, 16.0], json!({})),
        component("_lblDistantKamas", "Label", 6, [191.0, 279.0, 113.0, 16.0], json!({})),
        component("_lblKamas", "Label", 7, [617.0, 117.0, 80.0, 16.0], json!({})),
        component("_btnValidate", "Button", 8, [610.0, 389.0, 120.0, 20.0], json!({})),
        component("_btnClose", "Button", 9, [707.0, 69.0, 12.0, 12.0], json!({})),
    ]});
    std::fs::write(folder.join("UI_Exchange.json"), exchange.to_string()).unwrap();
    let mut rec = Resources::open(&root, "pt").unwrap();
    let template = retro_game::ui_roles::ScreenTemplate {
        roles: &[
            (Role::WindowPanel, "_winExchange"),
            (Role::CloseWindow, "_btnClose"),
            (Role::ItemGrid(0), "_cgDistant"),
            (Role::ItemGrid(1), "_cgGrid"),
            (Role::ItemGrid(2), "_cgLocal"),
            (Role::KamasOf(0), "_lblDistantKamas"),
            (Role::KamasOf(1), "_lblKamas"),
            (Role::KamasOf(2), "_lblLocalKamas"),
            (Role::Ready, "_btnValidate"),
        ],
        hidden: &[],
        labels: &[],
        ..retro_game::ui_roles::TRADE_WINDOW
    };
    let layout = retro_game::ui::ScreenLayout::window_from_pack(&mut rec, &template).expect("layout");
    let mut ui = Ui::new(Some(&mut rec));
    ui.window_layouts.retain(|(k, _)| *k != Kind::Trade);
    ui.window_layouts.push((Kind::Trade, layout.clone()));
    ui.screen = Screen::Game;
    let mut game = GameState::new(1);
    game.me = Some(1);
    let item = |id, model, quantity| CarriedItem { id, model, quantity, position: None, effects: String::new() };
    game.apply(&S::ItemsAdded(vec![item(7, 100, 3), item(8, 101, 1)]));
    let click = |ui: &mut Ui, game: &mut GameState, x: f32, y: f32| sent(&ui.event(Event::Click { x, y }, game));
    let (bag, mine, theirs) = (
        layout.widget(Role::ItemGrid(1)).unwrap(),
        layout.widget(Role::ItemGrid(2)).unwrap(),
        layout.widget(Role::ItemGrid(0)).unwrap(),
    );
    let at = |g: &retro_game::ui::Widget, i: f32| (g.x + g.w / 4.0 * (i + 0.5), g.y + g.w / 8.0);

    // while it is being asked the window is not the template: the reserve panel asks
    let asked = S::ExchangeAsked { from: 900, to: 1, kind: 1 };
    ui.message(&asked, &mut game);
    game.apply(&asked);
    assert_eq!(ui.window.as_ref().map(|w| w.kind), Some(Kind::Trade));
    let (x, y) = at(&bag, 0.0);
    assert_eq!(click(&mut ui, &mut game, x, y), []);
    assert_eq!(ui.window.as_ref().unwrap().picked_item, None, "no template: the bag grid is not there");
    game.apply(&S::ExchangeStarted { kind: 1, target: None });

    // open: an item of the bag is picked, then one of it goes into my offer
    assert_eq!(click(&mut ui, &mut game, x, y), []);
    assert_eq!(ui.window.as_ref().unwrap().picked_item, Some(7));
    assert_eq!(click(&mut ui, &mut game, x, y), [C::TradeItem { add: true, item: 7, quantity: 1 }]);
    let one = TradeItem { add: true, item: 7, quantity: 1, model: None, effects: String::new() };
    game.apply(&S::TradeItem { mine: true, item: one });
    assert_eq!(retro_game::character::grid_items(&game, Kind::Trade, 2), [(7, 100, 1)]);
    assert_eq!(retro_game::character::grid_items(&game, Kind::Trade, 1), [(7, 100, 2), (8, 101, 1)]);

    // in my offer: the same item, picked there first (a pick in the bag does not count), then taken back
    let (mx, my) = at(&mine, 0.0);
    assert_eq!(click(&mut ui, &mut game, mx, my), []);
    assert_eq!(click(&mut ui, &mut game, mx, my), [C::TradeItem { add: false, item: 7, quantity: 1 }]);

    // what the other side offers can be picked and seen, not moved
    let sword = TradeItem { add: true, item: 9001, quantity: 1, model: Some(101), effects: String::new() };
    game.apply(&S::TradeItem { mine: false, item: sword });
    let (tx, ty) = at(&theirs, 0.0);
    assert_eq!(click(&mut ui, &mut game, tx, ty), []);
    assert_eq!(click(&mut ui, &mut game, tx, ty), []);
    assert_eq!(ui.window.as_ref().unwrap().picked_item, Some(9001));
    let img = frame(&ui, &game, &mut rec);
    assert_eq!(img.point((theirs.x + 1.0) as u32, (theirs.y + 1.0) as u32).unwrap(), SLOT_PICKED);

    // kamas: my kamas put ten more into the offer, the kamas of my offer take it all back
    game.apply(&S::TradeKamas { mine: true, kamas: 20 });
    let (k1, k2) = (layout.widget(Role::KamasOf(1)).unwrap(), layout.widget(Role::KamasOf(2)).unwrap());
    assert_eq!(click(&mut ui, &mut game, k1.x + 5.0, k1.y + 5.0), [C::TradeKamas(30)]);
    assert_eq!(click(&mut ui, &mut game, k2.x + 5.0, k2.y + 5.0), [C::TradeKamas(0)]);

    // the button confirms; closing leaves the trade
    let ready = layout.widget(Role::Ready).unwrap();
    assert_eq!(click(&mut ui, &mut game, ready.x + 5.0, ready.y + 5.0), [C::TradeReady]);
    let close = layout.widget(Role::CloseWindow).unwrap();
    assert_eq!(click(&mut ui, &mut game, close.x + 3.0, close.y + 3.0), [C::ExchangeLeave]);
    assert!(ui.window.is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_workbench_window_puts_takes_back_and_crafts() {
    use retro_game::template::{grid_columns, SLOT_PICKED};
    use retro_protocol::inventory::{CarriedItem, CraftResult, TradeItem};
    use retro_protocol::ServerMessage as S;
    let (root, _) = pack("craft");
    let folder = root.join(PROGRAM_FOLDER).join("moldes");
    let craft = json!({"formato": "leiaute-1", "tela": "Craft", "quadros": 1, "componentes": [
        component("_winCraft", "Window", 1, [16.0, 49.0, 711.0, 340.0], json!({})),
        component("_cgResult", "ContainerGrid", 2, [138.0, 338.0, 38.0, 38.0], json!({})),
        component("_cgLocal", "ContainerGrid", 3, [263.0, 338.0, 456.0, 38.0], json!({})),
        component("_cgGrid", "ContainerGrid", 4, [417.0, 192.0, 300.0, 96.0], json!({})),
        component("_lblTitle", "Label", 5, [417.0, 59.0, 300.0, 20.0], json!({})),
        component("_lblResult", "Label", 6, [28.0, 348.0, 110.0, 20.0], json!({})),
        component("_btnValidate", "Button", 7, [625.0, 389.0, 102.0, 20.0], json!({})),
        component("_btnClose", "Button", 8, [707.0, 124.0, 12.0, 12.0], json!({})),
    ]});
    std::fs::write(folder.join("UI_Craft.json"), craft.to_string()).unwrap();
    let mut rec = Resources::open(&root, "pt").unwrap();
    use retro_game::ui_roles::text;
    let template = retro_game::ui_roles::ScreenTemplate {
        roles: &[
            (Role::WindowPanel, "_winCraft"),
            (Role::CloseWindow, "_btnClose"),
            (Role::ItemGrid(0), "_cgResult"),
            (Role::ItemGrid(1), "_cgGrid"),
            (Role::ItemGrid(2), "_cgLocal"),
            (Role::Value(text::TITLE), "_lblTitle"),
            (Role::Value(text::RESULT), "_lblResult"),
            (Role::Ready, "_btnValidate"),
        ],
        hidden: &[],
        labels: &[],
        ..retro_game::ui_roles::CRAFT_WINDOW
    };
    let layout = retro_game::ui::ScreenLayout::window_from_pack(&mut rec, &template).expect("layout");
    let mut ui = Ui::new(Some(&mut rec));
    ui.window_layouts.retain(|(k, _)| *k != Kind::Craft);
    ui.window_layouts.push((Kind::Craft, layout.clone()));
    ui.screen = Screen::Game;
    let mut game = GameState::new(1);
    game.apply(&S::ItemsAdded(vec![CarriedItem {
        id: 7,
        model: 100,
        quantity: 3,
        position: None,
        effects: String::new(),
    }]));
    let opened = S::CraftStarted { kind: 3, slots: 2, skill: 7 };
    ui.message(&opened, &mut game);
    game.apply(&opened);
    assert_eq!(ui.window.as_ref().map(|w| w.kind), Some(Kind::Craft));

    // the long low grid is one row of square cells, the result slot is one cell
    let (bag, put, result) = (
        layout.widget(Role::ItemGrid(1)).unwrap(),
        layout.widget(Role::ItemGrid(2)).unwrap(),
        layout.widget(Role::ItemGrid(0)).unwrap(),
    );
    assert_eq!((grid_columns(put.w, put.h), grid_columns(result.w, result.h), grid_columns(bag.w, bag.h)), (12, 1, 4));
    let click = |ui: &mut Ui, game: &mut GameState, x: f32, y: f32| sent(&ui.event(Event::Click { x, y }, game));
    let (bx, by) = (bag.x + bag.w / 8.0, bag.y + bag.w / 8.0);
    let (px, py) = (put.x + put.h / 2.0, put.y + put.h / 2.0);

    // no ingredient: no button
    let ready = layout.widget(Role::Ready).unwrap();
    assert_eq!(click(&mut ui, &mut game, ready.x + 5.0, ready.y + 5.0), []);

    // from the bag: picked, then one put on the workbench
    assert_eq!(click(&mut ui, &mut game, bx, by), []);
    assert_eq!(frame(&ui, &game, &mut rec).point((bag.x + 1.0) as u32, (bag.y + 1.0) as u32).unwrap(), SLOT_PICKED);
    assert_eq!(click(&mut ui, &mut game, bx, by), [C::TradeItem { add: true, item: 7, quantity: 1 }]);
    let in_ = |q| TradeItem { add: true, item: 7, quantity: q, model: None, effects: String::new() };
    game.apply(&S::TradeItem { mine: true, item: in_(1) });
    assert_eq!(retro_game::character::grid_items(&game, Kind::Craft, 1), [(7, 100, 2)]);
    assert_eq!(retro_game::character::grid_items(&game, Kind::Craft, 2), [(7, 100, 1)]);

    // on the workbench: picked, then one taken back
    assert_eq!(click(&mut ui, &mut game, px, py), []);
    assert_eq!(click(&mut ui, &mut game, px, py), [C::TradeItem { add: false, item: 7, quantity: 1 }]);

    // two in: the button asks to craft; made, the result slot holds the new item and can be looked at
    game.apply(&S::TradeItem { mine: true, item: in_(2) });
    assert_eq!(click(&mut ui, &mut game, ready.x + 5.0, ready.y + 5.0), [C::TradeReady]);
    let made = TradeItem { add: true, item: 8, quantity: 1, model: Some(101), effects: String::new() };
    game.apply(&S::TradeItem { mine: false, item: made });
    game.apply(&S::CraftResult(CraftResult::Made(101)));
    assert_eq!(retro_game::character::grid_items(&game, Kind::Craft, 0), [(8, 101, 1)]);
    assert!(retro_game::character::grid_items(&game, Kind::Craft, 2).is_empty());
    assert_eq!(click(&mut ui, &mut game, result.x + 10.0, result.y + 10.0), []);
    assert_eq!(ui.window.as_ref().unwrap().picked_item, Some(8));

    // closing leaves the workbench
    let close = layout.widget(Role::CloseWindow).unwrap();
    assert_eq!(click(&mut ui, &mut game, close.x + 3.0, close.y + 3.0), [C::ExchangeLeave]);
    assert!(ui.window.is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_quest_book_lists_marks_and_shows_the_picked_step() {
    use retro_protocol::inventory::{QuestEntry, QuestStatus};
    use retro_protocol::ServerMessage as S;
    let (root, _) = pack("quests");
    let folder = root.join(PROGRAM_FOLDER).join("moldes");
    let book = json!({"formato": "leiaute-1", "tela": "Quests", "quadros": 1, "componentes": [
        component("_winQuests", "Window", 1, [405.0, 57.0, 326.0, 385.0], json!({})),
        component("_winStep", "Window", 2, [30.0, 57.0, 327.0, 385.0], json!({})),
        component("_dgQuests", "DataGrid", 3, [408.0, 81.0, 320.0, 300.0],
            json!({"cellRenderer": "UI_QuestsQuestItem", "rowHeight": 20})),
        component("_lblCount", "Label", 4, [498.0, 407.0, 220.0, 20.0], json!({})),
        component("_rectStep", "Rectangle", 5, [33.0, 120.0, 320.0, 312.0], json!({})),
        component("_btnClose", "Button", 6, [711.0, 65.0, 12.0, 12.0], json!({})),
    ]});
    let item = json!({"formato": "leiaute-1", "tela": "QuestsQuestItem", "quadros": 1, "componentes": [
        component("_mcCurrent", "clipe", 1, [8.0, 6.0, 15.0, 9.0], json!({})),
        component("_mcDone", "clipe", 2, [10.0, 5.0, 9.0, 9.0], json!({})),
        component("_lblName", "Label", 3, [40.0, 0.0, 260.0, 20.0], json!({})),
    ]});
    std::fs::write(folder.join("UI_Quests.json"), book.to_string()).unwrap();
    std::fs::write(folder.join("UI_QuestsQuestItem.json"), item.to_string()).unwrap();
    let mut rec = Resources::open(&root, "pt").unwrap();
    use retro_game::ui_roles::{mark, row, text, RowTemplate};
    let template = retro_game::ui_roles::ScreenTemplate {
        roles: &[
            (Role::WindowPanel, "_winQuests"),
            (Role::WindowPanel, "_winStep"),
            (Role::CloseWindow, "_btnClose"),
            (Role::Rows, "_dgQuests"),
            (Role::Value(text::COUNT), "_lblCount"),
            (Role::Viewer, "_winStep"),
            (Role::Viewer, "_rectStep"),
            (Role::Value(text::TITLE), "_winStep"),
            (Role::Details, "_rectStep"),
        ],
        hidden: &[],
        labels: &[],
        rows: Some(RowTemplate {
            template: "UI_QuestsQuestItem",
            roles: &[
                (Role::RowText(row::NAME), "_lblName"),
                (Role::RowMark(mark::CURRENT), "_mcCurrent"),
                (Role::RowMark(mark::FINISHED), "_mcDone"),
            ],
        }),
        ..retro_game::ui_roles::QUESTS_WINDOW
    };
    let layout = retro_game::ui::ScreenLayout::window_from_pack(&mut rec, &template).expect("layout");
    let mut ui = Ui::new(Some(&mut rec));
    ui.window_layouts.retain(|(k, _)| *k != Kind::Quests);
    ui.window_layouts.push((Kind::Quests, layout.clone()));
    ui.screen = Screen::Game;
    let mut game = GameState::new(1);
    let opened = ui.toggle(Kind::Quests, &mut game);
    assert_eq!(sent(&opened), [C::QuestList]);
    let quests = vec![
        QuestEntry { id: 1, finished: false, rest: ";0;0".into() },
        QuestEntry { id: 2, finished: true, rest: ";0;0".into() },
    ];
    game.apply(&S::QuestList(quests));

    // what goes in: a heading and its quests per section (in progress, then finished), the right mark on each quest,
    // the count; nothing picked hides the step panel
    let fills = |ui: &Ui, game: &GameState, rec: &mut Resources| {
        let mut f = retro_game::template::Fills::default();
        let w = ui.window.as_ref().unwrap();
        retro_game::character::window_fills(Kind::Quests, game, rec, &layout, &mut f, Some(w));
        f
    };
    use retro_game::template::Fill;
    let f = fills(&ui, &game, &mut rec);
    let list = layout.path(Role::Rows).unwrap().to_owned();
    let Some(Fill::Rows(rows)) = f.get(&list).first() else { panic!("rows") };
    assert_eq!(rows.len(), 4);
    let name = |i: usize| {
        rows[i].get("_lblName").iter().find_map(|x| if let Fill::Text(t) = x { Some(t.clone()) } else { None })
    };
    assert_eq!(name(0).as_deref(), Some("Em andamento"));
    assert_eq!(name(2).as_deref(), Some("Terminadas"));
    assert!(rows[0].get("_mcDone").contains(&Fill::Hidden) && rows[0].get("_mcCurrent").contains(&Fill::Hidden));
    assert!(rows[1].get("_mcDone").contains(&Fill::Hidden) && !rows[1].get("_mcCurrent").contains(&Fill::Hidden));
    assert!(rows[3].get("_mcCurrent").contains(&Fill::Hidden) && !rows[3].get("_mcDone").contains(&Fill::Hidden));
    assert_eq!(f.get(layout.path(Role::Value(text::COUNT)).unwrap()), [Fill::Text("2 missões".into())]);
    assert!(f.get(layout.path(Role::Details).unwrap()).contains(&Fill::Hidden));

    // a click on a heading asks nothing and picks nothing
    let g = layout.widget(Role::Rows).unwrap();
    let out = ui.event(Event::Click { x: g.x + 60.0, y: g.y + 5.0 }, &mut game);
    assert_eq!(sent(&out), []);
    assert_eq!(ui.window.as_ref().unwrap().picked_quest, None);

    // a click on the finished quest (the fourth line) picks it by its number and asks where the character is in it
    let out = ui.event(Event::Click { x: g.x + 60.0, y: g.y + 3.0 * 20.0 + 5.0 }, &mut game);
    assert_eq!(sent(&out), [C::QuestSteps(2)]);
    assert_eq!(ui.window.as_ref().unwrap().picked_quest, Some(2));
    let step = rec.lang.quests.steps.keys().next().copied().unwrap_or(1);
    game.apply(&S::QuestStatus(QuestStatus {
        quest: 2,
        flags: "0;0".into(),
        step,
        objectives: vec![(1, true)],
        rest: vec![],
    }));
    let f = fills(&ui, &game, &mut rec);
    assert!(rows_selected(&f, &list, 3) && !rows_selected(&f, &list, 1));
    let Some(Fill::Lines { lines, .. }) = f.get(layout.path(Role::Details).unwrap()).first() else { panic!("details") };
    assert!(lines.iter().any(|l| l.starts_with("[x] ")), "{lines:?}");
    let _ = std::fs::remove_dir_all(root);
}

fn rows_selected(f: &retro_game::template::Fills, list: &str, i: usize) -> bool {
    use retro_game::template::Fill;
    match f.get(list).first() {
        Some(Fill::Rows(rows)) => rows[i].get("_lblName").contains(&Fill::Selected),
        _ => false,
    }
}

#[test]
fn the_friends_window_switches_tabs_adds_by_name_and_removes() {
    use retro_protocol::inventory::FriendEntry;
    use retro_protocol::ServerMessage as S;
    let (root, _) = pack("friends");
    let folder = root.join(PROGRAM_FOLDER).join("moldes");
    let friends = json!({"formato": "leiaute-1", "tela": "Friends", "quadros": 1, "componentes": [
        component("_winFriends", "Window", 1, [213.0, 37.0, 517.0, 400.0], json!({})),
        component("_btnTabFriends", "Button", 2, [221.0, 104.0, 100.0, 20.0], json!({})),
        component("_btnTabEnemies", "Button", 3, [321.0, 104.0, 100.0, 20.0], json!({})),
        component("_tiName", "TextInput", 4, [427.0, 74.0, 125.0, 20.0], json!({})),
        component("_btnAdd", "Button", 5, [567.0, 75.0, 80.0, 18.0], json!({})),
        component("_dgFriends", "DataGrid", 6, [221.0, 163.0, 345.0, 240.0],
            json!({"cellRenderer": "UI_FriendsConnectedItem", "rowHeight": 20})),
        component("_btnClose", "Button", 7, [710.0, 45.0, 12.0, 12.0], json!({})),
    ]});
    let item = json!({"formato": "leiaute-1", "tela": "FriendsConnectedItem", "quadros": 1, "componentes": [
        component("_btnRemove", "Button", 1, [4.0, 4.0, 12.0, 12.0], json!({})),
        component("_lblName", "Label", 2, [36.0, 0.0, 181.0, 16.0], json!({})),
    ]});
    std::fs::write(folder.join("UI_Friends.json"), friends.to_string()).unwrap();
    std::fs::write(folder.join("UI_FriendsConnectedItem.json"), item.to_string()).unwrap();
    let mut rec = Resources::open(&root, "pt").unwrap();
    use retro_game::ui_roles::{row, RowTemplate};
    let template = retro_game::ui_roles::ScreenTemplate {
        roles: &[
            (Role::WindowPanel, "_winFriends"),
            (Role::CloseWindow, "_btnClose"),
            (Role::Tab(0), "_btnTabFriends"),
            (Role::Tab(1), "_btnTabEnemies"),
            (Role::NameInput, "_tiName"),
            (Role::Add, "_btnAdd"),
            (Role::Rows, "_dgFriends"),
        ],
        hidden: &[],
        labels: &[],
        rows: Some(RowTemplate {
            template: "UI_FriendsConnectedItem",
            roles: &[(Role::RowRaise, "_btnRemove"), (Role::RowText(row::NAME), "_lblName")],
        }),
        ..retro_game::ui_roles::FRIENDS_WINDOW
    };
    let layout = retro_game::ui::ScreenLayout::window_from_pack(&mut rec, &template).expect("layout");
    let mut ui = Ui::new(Some(&mut rec));
    ui.window_layouts.retain(|(k, _)| *k != Kind::Friends);
    ui.window_layouts.push((Kind::Friends, layout.clone()));
    ui.screen = Screen::Game;
    let mut game = GameState::new(1);
    let entry = |n: &str, d: &str| FriendEntry { nickname: n.into(), details: d.into() };
    game.apply(&S::FriendList {
        enemy: false,
        entries: vec![entry("amiga", "?;Ayla;42;0;8;1;81"), entry("velho", "")],
    });
    game.apply(&S::FriendList { enemy: true, entries: vec![entry("ladrao", "")] });
    ui.toggle(Kind::Friends, &mut game);
    let click = |ui: &mut Ui, game: &mut GameState, w: retro_game::ui::Widget, dx: f32, dy: f32| {
        sent(&ui.event(Event::Click { x: w.x + dx, y: w.y + dy }, game))
    };
    let list = layout.widget(Role::Rows).unwrap();

    // the second friend: a click on the row picks it, a click on its remove button asks to remove it
    assert_eq!(click(&mut ui, &mut game, list, 60.0, 25.0), []);
    assert_eq!(ui.window.as_ref().unwrap().selected, Some(1));
    let remove = C::FriendRemove { enemy: false, nickname: "velho".into() };
    assert_eq!(click(&mut ui, &mut game, list, 8.0, 28.0), [remove]);

    // the enemies tab: its list, its remove
    let tab = layout.widget(Role::Tab(1)).unwrap();
    assert_eq!(click(&mut ui, &mut game, tab, 5.0, 5.0), []);
    assert_eq!(ui.window.as_ref().unwrap().tab, 1);
    let remove = C::FriendRemove { enemy: true, nickname: "ladrao".into() };
    assert_eq!(click(&mut ui, &mut game, list, 8.0, 8.0), [remove]);
    assert_eq!(click(&mut ui, &mut game, list, 8.0, 28.0), [], "no second enemy");

    // the field takes the keyboard after a click; Enter (or the button) adds the name to the list of the tab
    let field = layout.widget(Role::NameInput).unwrap();
    assert_eq!(click(&mut ui, &mut game, field, 5.0, 5.0), []);
    for c in "rival".chars() {
        assert!(sent(&ui.event(Event::Text(c), &mut game)).is_empty());
    }
    assert!(ui.chat.is_empty(), "the typing went to the field, not the chat");
    let add = C::FriendAdd { enemy: true, name: "rival".into() };
    assert_eq!(sent(&ui.event(Event::Confirm, &mut game)), [add]);
    assert_eq!(click(&mut ui, &mut game, tab, -95.0, 5.0), []);
    assert_eq!(ui.window.as_ref().unwrap().tab, 0);
    assert_eq!(click(&mut ui, &mut game, field, 5.0, 5.0), []);
    ui.event(Event::Text('x'), &mut game);
    let button = layout.widget(Role::Add).unwrap();
    assert_eq!(click(&mut ui, &mut game, button, 5.0, 5.0), [C::FriendAdd { enemy: false, name: "x".into() }]);
    assert_eq!(click(&mut ui, &mut game, button, 5.0, 5.0), [], "nothing typed, nothing added");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_guild_window_lists_members_kicks_and_leaves() {
    use retro_game::template::{Fill, ITEM_ROW};
    use retro_protocol::inventory::GuildMember;
    use retro_protocol::ServerMessage as S;
    let (root, _) = pack("guild");
    let folder = root.join(PROGRAM_FOLDER).join("moldes");
    let guild = json!({"formato": "leiaute-1", "tela": "Guild", "quadros": 1, "componentes": [
        component("_winGuild", "Window", 1, [183.0, 47.0, 550.0, 410.0], json!({})),
        component("_lblName", "Label", 2, [195.0, 84.0, 250.0, 16.0], json!({})),
        component("_btnTabMembers", "Button", 3, [195.0, 139.0, 100.0, 20.0], json!({})),
        component("_btnTabBoosts", "Button", 4, [295.0, 139.0, 120.0, 20.0], json!({})),
        component("_rectContent", "Rectangle", 5, [195.0, 159.0, 530.0, 260.0], json!({})),
        component("_btnClose", "Button", 6, [713.0, 55.0, 12.0, 12.0], json!({})),
    ]});
    std::fs::write(folder.join("UI_Guild.json"), guild.to_string()).unwrap();
    let mut rec = Resources::open(&root, "pt").unwrap();
    use retro_game::ui_roles::text;
    let template = retro_game::ui_roles::ScreenTemplate {
        roles: &[
            (Role::WindowPanel, "_winGuild"),
            (Role::CloseWindow, "_btnClose"),
            (Role::Value(text::NAME), "_lblName"),
            (Role::Tab(0), "_btnTabMembers"),
            (Role::Tab(1), "_btnTabBoosts"),
            (Role::ItemList(0), "_rectContent"),
        ],
        hidden: &[],
        labels: &[],
        ..retro_game::ui_roles::GUILD_WINDOW
    };
    let layout = retro_game::ui::ScreenLayout::window_from_pack(&mut rec, &template).expect("layout");
    let mut ui = Ui::new(Some(&mut rec));
    ui.window_layouts.retain(|(k, _)| *k != Kind::Guild);
    ui.window_layouts.push((Kind::Guild, layout.clone()));
    ui.screen = Screen::Game;
    let mut game = GameState::new(1);
    game.me = Some(7);
    game.apply(&S::GuildJoined { name: "Guilda dos Blocos".into(), rest: "1|0|1|16777215|1".into() });
    let members: Vec<GuildMember> = ["7;Quadrado;3;10;1;0;0;1;1;0;0", "801;Bloco Velho;30;10;2;0;0;1;0;0;72"]
        .iter()
        .filter_map(|m| GuildMember::read(m))
        .collect();
    game.apply(&S::GuildMembers(members));
    ui.toggle(Kind::Guild, &mut game);
    let list = layout.widget(Role::ItemList(0)).unwrap();
    let click = |ui: &mut Ui, game: &mut GameState, x: f32, row: f32| {
        sent(&ui.event(Event::Click { x, y: list.y + ITEM_ROW * row + ITEM_ROW / 2.0 }, game))
    };
    let (left, right) = (list.x + 30.0, list.x + list.w - 10.0);

    // the name of the guild and one row per member
    let fills = |ui: &Ui, game: &GameState, rec: &mut Resources| {
        let mut f = retro_game::template::Fills::default();
        let w = ui.window.as_ref().unwrap();
        retro_game::character::window_fills(Kind::Guild, game, rec, &layout, &mut f, Some(w));
        f
    };
    let f = fills(&ui, &game, &mut rec);
    assert_eq!(f.get(layout.path(Role::Value(text::NAME)).unwrap()), [Fill::Text("Guilda dos Blocos".into())]);
    let Some(Fill::ItemRows(rows)) = f.get(layout.path(Role::ItemList(0)).unwrap()).first() else { panic!("rows") };
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Quadrado", "Bloco Velho"]);
    assert_eq!(rows[1].right, "nível 30, desconectado");

    // the right end of a row does nothing until the row is picked; then it kicks the member
    assert_eq!(click(&mut ui, &mut game, right, 1.0), []);
    assert_eq!(ui.window.as_ref().unwrap().selected, Some(1));
    assert_eq!(click(&mut ui, &mut game, left, 1.0), []);
    assert_eq!(click(&mut ui, &mut game, right, 1.0), [C::GuildKick("Bloco Velho".into())]);

    // my own row offers to leave, which is kicking myself
    assert_eq!(click(&mut ui, &mut game, left, 0.0), []);
    let f = fills(&ui, &game, &mut rec);
    let Some(Fill::ItemRows(rows)) = f.get(layout.path(Role::ItemList(0)).unwrap()).first() else { panic!("rows") };
    assert_eq!(rows[0].right, "Sair");
    assert_eq!(click(&mut ui, &mut game, right, 0.0), [C::GuildKick("Quadrado".into())]);

    // another tab: it asks the server for its content, there is no member list and no kicking
    let tab = layout.widget(Role::Tab(1)).unwrap();
    assert_eq!(sent(&ui.event(Event::Click { x: tab.x + 5.0, y: tab.y + 5.0 }, &mut game)), [C::GuildInfo('B')]);
    assert_eq!(click(&mut ui, &mut game, right, 0.0), []);
    let f = fills(&ui, &game, &mut rec);
    let Some(Fill::ItemRows(rows)) = f.get(layout.path(Role::ItemList(0)).unwrap()).first() else { panic!("rows") };
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), [retro_game::texts::GUILD_NO_BOOSTS]);

    // an invitation is asked in the reserve panel, not in the template
    assert!(retro_game::windows::from_pack_now(Kind::Guild, &game));
    game.apply(&S::GuildInvited { inviter: 9, name: "Other".into(), guild: "Other".into() });
    assert!(!retro_game::windows::from_pack_now(Kind::Guild, &game));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_emote_the_lang_does_not_name_has_an_empty_label_not_a_placeholder() {
    let names = std::collections::BTreeMap::from([(1, "Sentar".to_owned())]);
    assert_eq!(retro_game::character::emote_name(&names, 1), "Sentar");
    assert_eq!(retro_game::character::emote_name(&names, 32), "", "no \"[texto 32]\" in the emotes window");
}
