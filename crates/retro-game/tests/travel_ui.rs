//! The zaap and zaapi lists, the subway, the pay zone, the market, the stands, the group strip and the explorer of the
//! world in the `Ui` (C18): what the draw list holds and where, and what a click does to the state of each screen.
//! Needs the real pack (`DOFUS_RETRO_DADOS`); no window, no image.

use retro_game::dialog::Party;
use retro_game::resources::Resources;
use retro_game::scene::{Drawing, Scene};
use retro_game::state::{CurrentMap, GameState};
use retro_game::template::{self, Fills};
use retro_game::travel_ui::{self, Screen};
use retro_game::ui::{Event, Request, Ui};
use retro_protocol::inventory::{CarriedItem, PartyMember, StoreLine};
use retro_protocol::market::{MarketLine, MarketListingEntry};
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

struct World {
    ui: Ui,
    game: GameState,
}

fn world(rec: &mut Resources) -> World {
    let mut ui = Ui::new(Some(rec));
    ui.screen = retro_game::ui::Screen::Game;
    World { ui, game: GameState::new(1) }
}

impl World {
    fn shown(&self, rec: &mut Resources) -> Vec<String> {
        texts(&self.ui.scene(&self.game, Some(rec)))
    }

    fn drawings(&self, rec: &mut Resources) -> usize {
        self.ui.scene(&self.game, Some(rec)).items().len()
    }

    fn rect(&self, screen: Screen, key: &str) -> (f32, f32, f32, f32) {
        self.ui
            .travel
            .place(screen)
            .unwrap_or_else(|| panic!("{screen:?} placed"))
            .rect(key)
            .unwrap_or_else(|| panic!("{key}"))
    }

    fn click_at(&mut self, at: (f32, f32)) -> Vec<Request> {
        self.ui.event(Event::Click { x: at.0, y: at.1 }, &mut self.game)
    }

    fn press(&mut self, screen: Screen, key: &str) -> Vec<C> {
        let r = self.rect(screen, key);
        sent(self.click_at((r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)))
    }

    /// A click on a row of a list part, `height` high each; `x` is a distance from the left edge of the part.
    fn row(&mut self, screen: Screen, key: &str, row: usize, height: f32, x: f32) -> Vec<C> {
        let r = self.rect(screen, key);
        sent(self.click_at((r.0 + x, r.1 + (row as f32 + 0.5) * height)))
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.ui.event(Event::Text(c), &mut self.game);
        }
    }

    fn server(&mut self, m: S) {
        self.game.apply(&m);
        self.ui.message(&m, &mut self.game);
    }

    fn market(&mut self, kind: u8, category: u32) {
        let info = MARKET.replace("{kind}", &category.to_string());
        self.server(S::MarketOpened { kind, info });
    }
}

fn sent(out: Vec<Request>) -> Vec<C> {
    out.into_iter().filter_map(|r| if let Request::Send(m) = r { Some(m) } else { None }).collect()
}

/// Two maps of different places, and the name of the place of each.
fn two_maps(rec: &Resources) -> [(u32, String); 2] {
    let maps = &rec.lang.maps;
    let mut found: Vec<(u32, String)> = Vec::new();
    for (id, m) in &maps.maps {
        let Some(name) = maps.subareas.get(&m.subarea).map(|s| s.name.clone()) else { continue };
        if !name.is_empty() && found.iter().all(|(_, n)| *n != name) {
            found.push((*id, name));
        }
        if found.len() == 2 {
            break;
        }
    }
    [found[0].clone(), found[1].clone()]
}

/// Two models of one item type, and the type.
fn two_models(rec: &Resources) -> (u32, [u32; 2]) {
    let mut by_kind: std::collections::BTreeMap<u32, Vec<u32>> = std::collections::BTreeMap::new();
    for (id, i) in &rec.lang.items.items {
        if !i.name.is_empty() {
            by_kind.entry(i.kind).or_default().push(*id);
        }
    }
    by_kind.into_iter().find(|(_, v)| v.len() >= 2).map(|(k, v)| (k, [v[0], v[1]])).expect("a type with two items")
}

fn store_line(id: u32, quantity: u32, model: u32, price: u64) -> StoreLine {
    StoreLine { id, quantity, model, effects: String::new(), price }
}

const MARKET: &str = "1,10,100;{kind};1.0;2000;200;-1;1500";

#[test]
fn every_mold_the_module_calls_is_in_the_pack_and_in_the_families() {
    let Some(mut rec) = real_pack() else { return };
    let families: Vec<&str> = retro_game::window_panels::molds().chain(retro_game::extra_panels::molds()).collect();
    for m in travel_ui::MOLDS {
        assert!(template::measure(&mut rec, m, (0.0, 0.0), &Fills::default()).is_some(), "{m} opens");
        // the group strip and the explorer are named by the window table, not by a family
        assert!(families.contains(&m) || ["UI_Party", "UI_MapExplorer"].contains(&m), "{m} is one of the families");
    }
    let mut sorted = travel_ui::MOLDS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), travel_ui::MOLDS.len());
}

#[test]
fn every_screen_is_measured_and_draws_something() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let (kind, models) = two_models(&rec);
    w.market(11, kind);
    w.server(S::ExchangeStarted { kind: 4, target: Some(9) });
    w.server(S::StoreList(vec![store_line(7, 3, 9101, 500)]));
    let mut party = Party { leader: Some(1), ..Party::default() };
    party.members.insert(1, PartyMember::read("1;Ana;10;ff;-1;-1;;50,100;20").unwrap());
    w.game.party = Some(party);
    let _ = models;
    for s in [
        Screen::Waypoints,
        Screen::Subway,
        Screen::PayZone,
        Screen::PayZoneInfo,
        Screen::PayZoneDialog,
        Screen::MarketBuy,
        Screen::MarketSell,
        Screen::MarketSearch,
        Screen::MarketSoul,
        Screen::Stand,
        Screen::StandOwn,
        Screen::Party,
        Screen::Map,
    ] {
        assert!(w.ui.travel.place(s).is_some(), "{s:?} is in the pack");
        w.ui.travel.close(s);
        let before = w.drawings(&mut rec);
        w.ui.travel.open(s);
        assert!(w.ui.travel.is_open(s));
        let after = w.drawings(&mut rec);
        assert!(after > before, "{s:?} adds drawings");
        w.ui.travel.close(s);
    }
}

#[test]
fn the_zaap_list_shows_names_and_prices_travels_on_a_click_and_closes() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let [(a, name_a), (b, name_b)] = two_maps(&rec);
    w.server(S::ZaapList(format!("{a}|{a};0|{b};45")));
    assert!(w.ui.travel.is_open(Screen::Waypoints), "the list opens when the server sends it");
    let shown = w.shown(&mut rec);
    for t in [name_a.as_str(), name_b.as_str(), "45", "Destino", "Preço", "Fechar"] {
        assert!(shown.iter().any(|s| s == t), "{t} in {shown:?}");
    }
    assert!(shown.iter().any(|s| s.starts_with("Ponto de salvamento")), "the save point under the list");
    // the second row travels; the first (the map itself) asks the same for its own map
    assert_eq!(w.row(Screen::Waypoints, "list", 1, 25.0, 40.0), vec![C::ZaapUse(b)]);
    // the close button leaves the list and takes it off the screen
    assert_eq!(w.press(Screen::Waypoints, "close2"), vec![C::ZaapLeave]);
    assert!(!w.ui.travel.is_open(Screen::Waypoints));
    // the zaapi list is the same mold with the other packets
    w.server(S::ZaapiList(format!("{a}|{b};10")));
    assert_eq!(w.row(Screen::Waypoints, "list", 0, 25.0, 40.0), vec![C::ZaapiUse(b)]);
    assert_eq!(w.press(Screen::Waypoints, "close"), vec![C::ZaapiLeave]);
    // a refused trip says so under the list
    w.server(S::ZaapList(format!("{a}|{b};10")));
    w.server(S::ZaapRefused);
    assert!(w.shown(&mut rec).contains(&"Não foi possível viajar para este destino.".to_owned()));
}

#[test]
fn the_subway_lists_the_prisms_and_a_prism_in_a_fight_cannot_be_chosen() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let [(a, name_a), (b, _)] = two_maps(&rec);
    w.server(S::PrismMenu(format!("{a}|{a};0|{b};*")));
    assert!(w.ui.travel.is_open(Screen::Subway));
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&name_a) && shown.contains(&"em luta".to_owned()), "{shown:?}");
    assert_eq!(w.row(Screen::Subway, "list", 0, 25.0, 40.0), vec![C::ZaapiUse(a)]);
    assert!(w.row(Screen::Subway, "list", 1, 25.0, 40.0).is_empty(), "the prism in a fight does not answer");
    assert_eq!(w.press(Screen::Subway, "close2"), vec![C::ZaapiLeave]);
    assert!(!w.ui.travel.is_open(Screen::Subway));
}

#[test]
fn the_pay_zone_icon_opens_the_short_dialog_and_that_one_the_picture() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    assert!(!w.ui.travel.is_open(Screen::PayZone));
    w.ui.travel.pay_zone = true;
    w.ui.travel.sync(&w.game);
    assert!(w.ui.travel.is_open(Screen::PayZone));
    assert!(w.press(Screen::PayZone, "button").is_empty());
    assert!(w.ui.travel.is_open(Screen::PayZoneInfo));
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&"Zona de assinantes".to_owned()), "{shown:?}");
    w.press(Screen::PayZoneInfo, "more");
    assert!(w.ui.travel.is_open(Screen::PayZoneDialog));
    let r = w.rect(Screen::PayZoneDialog, "art");
    w.click_at((r.0 + 5.0, r.1 + 5.0));
    assert!(!w.ui.travel.is_open(Screen::PayZoneDialog));
    w.press(Screen::PayZoneInfo, "close");
    assert!(!w.ui.travel.is_open(Screen::PayZoneInfo));
    w.ui.travel.pay_zone = false;
    w.ui.travel.sync(&w.game);
    assert!(!w.ui.travel.any_open());
}

#[test]
fn the_buy_window_lists_the_models_the_lines_and_buys_by_the_lot_clicked() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let (kind, [first, second]) = two_models(&rec);
    w.market(11, kind);
    assert!(w.ui.travel.is_open(Screen::MarketBuy));
    assert!(!w.ui.travel.is_open(Screen::MarketSell));
    // the combo asks the first type
    assert_eq!(w.press(Screen::MarketBuy, "types"), vec![C::MarketCategory(kind)]);
    w.server(S::MarketCategory { category: kind, models: vec![first, second] });
    let name = rec.lang.items.items[&second].name.clone();
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&name) && shown.iter().any(|s| s.contains("objeto")), "{shown:?}");
    // a click on the second model asks its lines and its average price
    assert_eq!(
        w.row(Screen::MarketBuy, "items", 1, 20.0, 40.0),
        vec![C::MarketLines(second), C::MarketAverage(second)]
    );
    w.server(S::MarketLines {
        model: second,
        lines: vec![MarketLine { line: 1, model: second, effects: String::new(), prices: [50, 0, 900] }],
    });
    w.server(S::MarketAverage { model: second, price: 77 });
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&"50".to_owned()) && shown.contains(&"900".to_owned()), "{shown:?}");
    assert!(shown.contains(&"Preço médio: 77 kamas".to_owned()), "{shown:?}");
    // the first lot column buys the lot of one; the third one has no lot; the button buys the first lot there is
    let r = w.rect(Screen::MarketBuy, "prices");
    let at = |x: f32| (r.0 + x, r.1 + 10.0);
    assert_eq!(sent(w.click_at(at(60.0))), vec![C::MarketBuy { line: 1, lot: 1, price: 50 }]);
    assert!(sent(w.click_at(at(150.0))).is_empty(), "no lot of ten");
    assert_eq!(sent(w.click_at(at(230.0))), vec![C::MarketBuy { line: 1, lot: 3, price: 900 }]);
    assert_eq!(sent(w.click_at(at(320.0))), vec![C::MarketBuy { line: 1, lot: 1, price: 50 }]);
    // the switch asks the other window, and closing leaves the exchange
    assert_eq!(w.press(Screen::MarketBuy, "switch"), vec![C::ExchangeRequest { kind: 10, target: 0 }]);
    assert_eq!(w.press(Screen::MarketBuy, "close2"), vec![C::ExchangeLeave]);
    assert!(!w.ui.travel.is_open(Screen::MarketBuy));
}

#[test]
fn the_search_by_name_lists_what_matches_and_asks_the_one_picked() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let (kind, [first, _]) = two_models(&rec);
    w.market(11, kind);
    w.press(Screen::MarketBuy, "search");
    assert!(w.ui.travel.is_open(Screen::MarketSearch));
    assert!(w.ui.travel.wants_keys());
    let name = rec.lang.items.items[&first].name.clone();
    w.type_text(&name);
    assert_eq!(w.ui.travel.market.search, name);
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&name), "the match is listed: {shown:?}");
    let found = w.ui.travel.found_models(&w.game, false);
    let row = found.iter().position(|m| *m == first).expect("the item is found");
    assert!(w.row(Screen::MarketSearch, "items", row, 20.0, 40.0).is_empty());
    assert_eq!(w.press(Screen::MarketSearch, "view"), vec![C::MarketSearch { category: kind, model: first }]);
    // the server found it: the window goes away
    w.server(S::MarketSearch(true));
    assert!(!w.ui.travel.is_open(Screen::MarketSearch));
    assert!(!w.ui.travel.wants_keys());
    // backspace takes a letter off, and a text that matches nothing lists nothing
    w.ui.travel.open(Screen::MarketSearch);
    w.type_text("zzzzqq");
    assert!(w.ui.travel.found_models(&w.game, false).is_empty());
    w.ui.event(Event::Backspace, &mut w.game);
    assert_eq!(w.ui.travel.market.search, "zzzzq");
    w.press(Screen::MarketSearch, "close2");
    assert!(!w.ui.travel.is_open(Screen::MarketSearch));
}

#[test]
fn the_sell_window_puts_a_bag_object_up_at_the_price_typed_and_takes_a_listing_back() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let (kind, [first, second]) = two_models(&rec);
    w.market(10, kind);
    assert!(w.ui.travel.is_open(Screen::MarketSell));
    w.game.items.insert(8, CarriedItem { id: 8, model: first, quantity: 5, position: None, effects: String::new() });
    w.game.item_kinds.insert(first, kind);
    let listing =
        MarketListingEntry { id: 3, quantity: 10, model: second, effects: String::new(), price: 300, hours: 24 };
    w.server(S::MarketMine(vec![listing]));
    let name = rec.lang.items.items[&first].name.clone();
    let shown = w.shown(&mut rec);
    assert!(shown.iter().any(|t| t.starts_with(&name)), "the bag lists {name}: {shown:?}");
    // no price, no listing
    w.row(Screen::MarketSell, "bag", 0, 20.0, 40.0);
    assert!(w.press(Screen::MarketSell, "add").is_empty());
    w.type_text("120");
    assert_eq!(w.ui.travel.market.price, "120");
    assert!(w.shown(&mut rec).contains(&"Taxa: 1 kamas".to_owned()));
    // the lot goes from one to ten and the listing asks it
    w.press(Screen::MarketSell, "lot");
    assert_eq!(w.press(Screen::MarketSell, "add"), vec![C::MarketPut { item: 8, lot: 2, price: 120 }]);
    assert!(w.ui.travel.market.price.is_empty());
    // the listing of the account goes back with a click on it and on the button
    assert!(w.row(Screen::MarketSell, "mine", 0, 20.0, 40.0).is_empty());
    assert_eq!(w.press(Screen::MarketSell, "remove"), vec![C::TradeItem { add: false, item: 3, quantity: 1 }]);
    assert_eq!(w.press(Screen::MarketSell, "switch"), vec![C::ExchangeRequest { kind: 11, target: 0 }]);
}

#[test]
fn the_stand_of_a_merchant_buys_the_line_picked_and_the_own_stand_puts_takes_and_changes_the_price() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let (kind, [first, second]) = two_models(&rec);
    w.server(S::ExchangeStarted { kind: 4, target: Some(9) });
    w.server(S::StoreList(vec![store_line(7, 3, first, 500), store_line(8, 1, second, 60)]));
    assert!(w.ui.travel.is_open(Screen::Stand));
    assert!(!w.ui.travel.is_open(Screen::StandOwn));
    let name = rec.lang.items.items[&second].name.clone();
    let shown = w.shown(&mut rec);
    assert!(shown.iter().any(|t| t.starts_with(&name)) && shown.contains(&"500".to_owned()), "{shown:?}");
    // nothing picked: nothing to buy; picked: the line bought, one of it
    assert!(w.press(Screen::Stand, "buy").is_empty());
    w.row(Screen::Stand, "mine", 1, 20.0, 40.0);
    assert!(w.shown(&mut rec).contains(&"60 kamas".to_owned()), "the viewer shows the price");
    assert_eq!(w.press(Screen::Stand, "buy"), vec![C::ShopBuy { model: 8, quantity: 1 }]);
    assert_eq!(w.press(Screen::Stand, "close"), vec![C::ExchangeLeave]);
    assert!(!w.ui.travel.is_open(Screen::Stand));
    // the own stand
    w.game.items.insert(5, CarriedItem { id: 5, model: first, quantity: 9, position: None, effects: String::new() });
    w.game.item_kinds.insert(first, kind);
    w.server(S::ExchangeStarted { kind: 6, target: None });
    w.server(S::StoreList(vec![store_line(7, 3, second, 500)]));
    assert!(w.ui.travel.is_open(Screen::StandOwn));
    w.row(Screen::StandOwn, "bag", 0, 20.0, 40.0);
    assert!(w.press(Screen::StandOwn, "add").is_empty(), "no price");
    w.type_text("250");
    w.press(Screen::StandOwn, "quantity");
    w.type_text("4");
    assert_eq!((w.ui.travel.stand.price.as_str(), w.ui.travel.stand.quantity.as_str()), ("250", "4"));
    assert_eq!(w.press(Screen::StandOwn, "add"), vec![C::StoreAdd { item: 5, quantity: 4, price: 250 }]);
    // change the price of the line picked, and take it back
    w.row(Screen::StandOwn, "mine", 0, 20.0, 40.0);
    w.press(Screen::StandOwn, "price");
    w.type_text("700");
    assert_eq!(w.press(Screen::StandOwn, "modify"), vec![C::StoreAdd { item: 7, quantity: 3, price: 700 }]);
    assert_eq!(w.press(Screen::StandOwn, "remove"), vec![C::TradeItem { add: false, item: 7, quantity: 3 }]);
    assert_eq!(w.press(Screen::StandOwn, "offline"), vec![C::MerchantTax]);
}

#[test]
fn the_group_strip_draws_one_item_for_each_member_and_leaves_the_group() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    assert!(!w.ui.travel.is_open(Screen::Party), "no group, no strip");
    let before = w.drawings(&mut rec);
    let mut party = Party { leader: Some(1), ..Party::default() };
    for (id, name) in [(1, "Ana"), (2, "Beto")] {
        party.members.insert(id, PartyMember::read(&format!("{id};{name};10;ff;-1;-1;;50,100;20")).unwrap());
    }
    w.game.party = Some(party);
    w.ui.travel.sync(&w.game);
    assert!(w.ui.travel.is_open(Screen::Party));
    let two = w.drawings(&mut rec);
    assert!(two > before);
    // folding the strip leaves the title only
    w.press(Screen::Party, "toggle");
    assert!(w.ui.travel.party_folded);
    assert!(w.drawings(&mut rec) < two);
    w.press(Screen::Party, "toggle");
    // a click on a member picks it and a second one lets it go
    let r = w.rect(Screen::Party, "pick0");
    w.click_at((r.0 + 3.0, r.1 + 3.0));
    assert_eq!(w.ui.travel.party_picked, Some(0));
    w.click_at((r.0 + 3.0, r.1 + 3.0));
    assert_eq!(w.ui.travel.party_picked, None);
    assert_eq!(w.press(Screen::Party, "leave"), vec![C::PartyLeave(None)]);
    // the strip goes with the group
    w.game.party = None;
    w.ui.travel.sync(&w.game);
    assert!(!w.ui.travel.is_open(Screen::Party));
}

#[test]
fn the_explorer_opens_from_the_map_button_marks_the_character_and_picks_a_map() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    // a real map with neighbours, with the character on it
    let maps = &rec.lang.maps;
    let here = *maps
        .maps
        .keys()
        .find(|id| maps.around(**id, 8).len() > 8 && maps.maps[*id].x.abs() < 20 && maps.maps[*id].y.abs() < 20)
        .expect("a map with neighbours");
    let synthetic = retro_game::synthetic::maps().remove(0);
    let grid =
        retro_game::grid::Grid::from_cells(synthetic.plain.width, synthetic.plain.height, &synthetic.plain.cells);
    w.game.map = Some(CurrentMap { id: here, plain: synthetic.plain, grid });
    let before = w.drawings(&mut rec);
    // the window button of the world map opens the mold, not the reserve panel
    assert!(w.ui.toggle(retro_game::windows::Kind::WorldMap, &mut w.game).is_empty());
    assert!(w.ui.window.is_none(), "no reserve panel");
    assert!(w.ui.travel.is_open(Screen::Map));
    let after = w.drawings(&mut rec);
    assert!(after > before + 10, "the rectangles are drawn: {before} -> {after}");
    // a click on the rectangle beside the centre picks the map there
    let r = w.rect(Screen::Map, "map");
    let centre = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    let neighbour = rec.lang.maps.around(here, 8).into_iter().find(|(dx, dy, _)| (*dx, *dy) == (1, 0));
    if let Some((_, _, id)) = neighbour {
        w.click_at((centre.0 + 40.0, centre.1));
        assert_eq!(w.ui.travel.map.picked, Some(id));
        let (x, y) = (rec.lang.maps.maps[&id].x, rec.lang.maps.maps[&id].y);
        assert!(w.shown(&mut rec).contains(&format!("[{x}, {y}]")));
    }
    w.press(Screen::Map, "center");
    assert_eq!(w.ui.travel.map.picked, None);
    w.press(Screen::Map, "close");
    assert!(!w.ui.travel.is_open(Screen::Map));
}

#[test]
fn the_emotes_open_the_smileys_mold_when_the_pack_has_it() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    assert!(!w.ui.menus.chat.smileys_open);
    assert!(w.ui.toggle(retro_game::windows::Kind::Emotes, &mut w.game).is_empty());
    assert!(w.ui.menus.chat.smileys_open && w.ui.window.is_none(), "no reserve panel");
    w.ui.toggle(retro_game::windows::Kind::Emotes, &mut w.game);
    assert!(!w.ui.menus.chat.smileys_open);
}
