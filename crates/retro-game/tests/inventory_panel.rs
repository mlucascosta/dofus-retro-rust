//! The inventory and equipment model, driven by raw server messages (C18c). Names are made up here.

use retro_data::typed_lang::{Item, Items};
use retro_game::character::ItemAction;
use retro_game::inventory_panel::InventoryPanel;
use retro_game::state::GameState;
use retro_protocol::inventory::BaseStat;
use retro_protocol::map::Stats;
use retro_protocol::{ClientMessage as C, ServerMessage as S};

fn feed(g: &mut GameState, raw: &str) {
    g.apply(&S::read(raw).unwrap());
}

fn lang() -> Items {
    let mut l = Items::default();
    let mut add = |id, name: &str, kind| {
        l.items.insert(id, Item { id, name: name.into(), kind, gfx: 0, level: 1, description: String::new() });
    };
    add(100, "Hat", 16);
    add(101, "Ring", 9);
    add(102, "Potion", 12);
    add(103, "Wheat", 38);
    l.kinds.insert(16, "Hats".into());
    l.kinds.insert(9, "Rings".into());
    l.kinds.insert(12, "Potions".into());
    l
}

fn game() -> GameState {
    let mut g = GameState::new(1);
    g.item_kinds = lang().items.iter().map(|(id, i)| (*id, i.kind)).collect();
    g
}

#[test]
fn bag_is_grouped_by_kind_with_quantities() {
    let mut g = game();
    // id~model~quantity~position~effects, hexadecimal; model 0x68 = 104 is not in the lang
    feed(&mut g, "OAKO1~64~1~~;2~66~5~~;3~67~2~~;4~68~1~~");
    let p = InventoryPanel::build(&g, &lang());
    // ordered by kind number: potions (12), hats (16), wheat's kind without a name (38), then the unknown model
    let kinds: Vec<_> = p.categories.iter().map(|c| c.kind).collect();
    assert_eq!(kinds, vec![Some(12), Some(16), Some(38), None]);
    assert_eq!(p.categories[1].name, "Hats");
    let potions = p.categories.iter().find(|c| c.name == "Potions").unwrap();
    assert_eq!((potions.items[0].name.as_str(), potions.items[0].quantity), ("Potion", 5));
    assert_eq!(p.categories.last().unwrap().kind, None);
    assert!(p.slots.iter().all(|s| s.item.is_none()));

    feed(&mut g, "OQ2|7");
    assert_eq!(
        InventoryPanel::build(&g, &lang()).categories.iter().find(|c| c.name == "Potions").unwrap().items[0].quantity,
        7
    );
    feed(&mut g, "OR2");
    assert!(InventoryPanel::build(&g, &lang()).categories.iter().all(|c| c.name != "Potions"));
}

#[test]
fn wearing_and_taking_off_follow_the_server() {
    let mut g = game();
    feed(&mut g, "OAKO1~64~1~~;3~65~1~~");
    let p = InventoryPanel::build(&g, &lang());
    assert_eq!(p.activate(1), Some(C::MoveItem { id: 1, position: 6, quantity: None }));
    assert_eq!(p.activate(3), Some(C::MoveItem { id: 3, position: 2, quantity: None }));
    assert_eq!(p.activate(99), None);
    assert_eq!(p.unequip(6), None);

    feed(&mut g, "OM1|6");
    let p = InventoryPanel::build(&g, &lang());
    let hat = p.slots[6].item.as_ref().unwrap();
    assert_eq!((hat.name.as_str(), hat.action), ("Hat", ItemAction::TakeOff));
    assert!(p.categories.iter().all(|c| c.items.iter().all(|i| i.id != 1)));
    assert_eq!(p.activate(1), Some(C::MoveItem { id: 1, position: -1, quantity: None }));
    assert_eq!(p.unequip(6), Some(C::MoveItem { id: 1, position: -1, quantity: None }));

    feed(&mut g, "OM1|");
    let p = InventoryPanel::build(&g, &lang());
    assert!(p.slots[6].item.is_none());
    assert_eq!(p.categories.iter().map(|c| c.items.len()).sum::<usize>(), 2);
}

#[test]
fn potion_is_used_and_kamas_pods_and_stats_show_equipment() {
    let mut g = game();
    feed(&mut g, "OAKO2~66~5~~");
    let p = InventoryPanel::build(&g, &lang());
    assert_eq!(p.activate(2), Some(C::UseItem(2)));
    assert_eq!((p.kamas, p.pods, p.load(), p.pods_text()), (0, None, 0.0, None));

    let mut stats = Stats::minimal((50, 50), 6, 3, 1234);
    stats.groups[9] = "6,1,0,0,7".into();
    stats.groups[11] = "10,5,0,2,17".into();
    feed(&mut g, &format!("As{}", stats.write()));
    feed(&mut g, "Ow250|1000");
    let p = InventoryPanel::build(&g, &lang());
    assert_eq!(p.kamas, 1234);
    assert_eq!(p.pods_text().as_deref(), Some("Carga 250/1000"));
    assert!((p.load() - 0.25).abs() < 1e-6);
    assert_eq!((p.ap.base, p.ap.equipment, p.ap.value()), (6, 1, 7));
    let strength = p.stats.iter().find(|s| s.stat == BaseStat::Strength).unwrap();
    assert_eq!((strength.base, strength.equipment, strength.other, strength.total), (10, 5, 2, 17));
}

#[test]
fn reserve_list_has_headings_and_clicks_map_to_requests() {
    use retro_game::character::{row_actions, row_click, rows};
    use retro_game::windows::{Kind, Window};
    let mut g = game();
    feed(&mut g, "OAKO1~64~1~~;2~66~5~~;3~65~1~~");
    let mut w = Window::open(Kind::Inventory, &mut g).0;
    // no resources: the names are unknown, the headings and the order are not
    let before = rows(Kind::Inventory, &g, None, None);
    assert_eq!(before.len(), 6, "{before:?}");
    // rings (9), potions (12), hats (16): a heading then its items
    assert_eq!(row_actions(Kind::Inventory, &g, 0, None), [None, None], "a heading has no action");
    assert_eq!(row_actions(Kind::Inventory, &g, 1, None)[0], Some("Equipar"));
    let out = row_click(&mut w, &mut g, 0, 1);
    assert!(out.requests.is_empty(), "a click on a heading asks nothing");
    let out = row_click(&mut w, &mut g, 5, 1);
    assert_eq!(out.requests.len(), 1);
    // wear the hat: it moves under the worn heading and its row now takes it off
    feed(&mut g, "OM1|6");
    let after = rows(Kind::Inventory, &g, None, None);
    assert_eq!(after.len(), 6, "the hats heading is gone with its last item: {after:?}");
    assert_eq!(row_actions(Kind::Inventory, &g, 1, None), [Some("Tirar"), None]);
    let out = row_click(&mut w, &mut g, 1, 1);
    assert_eq!(out.requests.len(), 1);
}
