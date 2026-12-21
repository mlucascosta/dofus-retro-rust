//! The zaap and zaapi lists, the subway, the pay zone, the market, the stands of the merchants, the group strip and the
//! explorer of the world in the [`crate::ui::Ui`] (C18, spec 16 §8.4): each one is drawn by [`template::draw`] from its
//! mold (and the part molds of it: the row of the lists, the arrow and the locate icon, the price row of the market, the
//! category icon, the flag and the rectangles of the explorer), its text comes from the state the client keeps (the
//! waypoint lists and prices, the stand lines, `retro_game::market`, the group, the lang maps), and a click goes back to
//! the state model of the screen and turns into a request. Pure data and draw list: no pixel logic, no window.
//!
//! Which control is which was read from the names in the pack and is **to be confirmed** by the author.

use crate::inventory_panel::{bag_order, InventoryPanel};
use crate::items_ui::{centred, part, Place, Spec};
use crate::market::MarketState;
use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Piece, Scene};
use crate::state::GameState;
use crate::template::{self, Fill, Fills, ItemRow, ITEM_ROW};
use crate::texts;
use retro_protocol::ids::Color;
use retro_protocol::ClientMessage as C;
use retro_protocol::ServerMessage as S;

/// Depth of the windows of this module (above the artisan and mount screens of [`crate::window_ui`]).
const DEPTH: i64 = 140;

/// Height of a row of the lists of waypoints and prisms.
const TRAVEL_ROW: f32 = 25.0;

/// The columns of a row of the prices of the market: the icon, three lots and the buy button.
const PRICE_COLUMNS: [f32; 4] = [21.0, 108.0, 195.0, 282.0];

/// How far apart the rectangles of the explorer are drawn, and how many each side of the map of the character.
const CELL: (f32, f32) = (40.0, 23.0);
const REACH: (i32, i32) = (8, 7);
/// Size of one map in the world art at full size, and how many maps a block of that art covers on each side.
const WORLD_ART_MAP: (f32, f32) = (60.0, 34.5);
const WORLD_ART_BLOCK: i32 = 10;

/// How many rows the search of the market lists at most.
const FOUND_ROWS: usize = 40;

/// How many members the strip of the group holds.
pub const PARTY_SLOTS: usize = 8;

/// Every template this module calls by name (the screens and their part molds), checked against the pack by
/// `tests/travel_ui.rs`.
pub const MOLDS: [&str; 25] = [
    "UI_Waypoints",
    "UI_WaypointsItem",
    "UI_WaypointItemArrow",
    "UI_WaypointItemLocate",
    "UI_Subway",
    "UI_SubwayItem",
    "UI_PayZone",
    "UI_PayZoneIcon",
    "UI_PayZoneDialog",
    "UI_PayZoneDialog2",
    "UI_BigStoreBuy",
    "UI_BigStoreCategories",
    "UI_BigStorePriceItem",
    "UI_BigStoreSearch",
    "UI_BigStoreSearchFullSoul",
    "UI_BigStoreSell",
    "UI_PlayerShop",
    "UI_PlayerShopModifier",
    "UI_Party",
    "UI_PartyItem",
    "UI_PartyItemInfo",
    "UI_MapExplorer",
    "UI_MapExplorerFlag",
    "UI_MapExplorerRectangle",
    "UI_MapExplorerSelectRectangle",
];

// ---------------------------------------------------------------- the screens

/// The screens of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The zaap and the zaapi list (the same mold).
    Waypoints,
    Subway,
    /// The icon of a pay zone, its short dialog and the picture dialog the button of that one opens.
    PayZone,
    PayZoneInfo,
    PayZoneDialog,
    MarketBuy,
    MarketSell,
    MarketSearch,
    MarketSoul,
    /// The stand of another merchant, and the own stand.
    Stand,
    StandOwn,
    Party,
    Map,
}

/// The screens the state of the game opens and closes on its own (the others are opened by a click).
const FOLLOWING: [Screen; 7] = [
    Screen::Waypoints,
    Screen::Subway,
    Screen::MarketBuy,
    Screen::MarketSell,
    Screen::Stand,
    Screen::StandOwn,
    Screen::Party,
];

fn viewer_keys(prefix: &str) -> Vec<(String, String)> {
    let p = |s: &str| format!("{prefix}{s}");
    vec![
        part("v_icon", &p("_ldrIcon")),
        part("v_kind", &p("Label#0")),
        part("v_name", &p("Label#1")),
        part("v_level", &p("Label#2")),
        part("v_price", &p("_txtPriceLabel")),
    ]
}

fn viewer_hidden(prefix: &str) -> Vec<String> {
    ["_pbEthereal", "_ldrTwoHanded", "_btnTabEffects", "_btnTabCharacteristics", "_btnTabConditions", "_btnAction"]
        .iter()
        .chain(["List#0"].iter())
        .map(|s| format!("{prefix}{s}"))
        .collect()
}

fn specs() -> Vec<Spec<Screen>> {
    let keys = |v: &[(&str, &str)]| -> Vec<(String, String)> { v.iter().map(|(k, s)| part(k, s)).collect() };
    let spec = |screen, template, parts: Vec<(String, String)>, hidden: &[&str]| Spec {
        screen,
        template,
        parts,
        hidden: hidden.iter().map(|s| (*s).to_owned()).collect(),
    };
    let lists = |extra: &[(&str, &str)]| {
        let mut v = keys(&[
            ("mine", "_livInventory2/@7"),
            ("bag", "_livInventory/@7"),
            ("bag_kamas", "_livInventory/@6"),
            ("weight", "PlayerWeight#0/ProgressBar#0"),
            ("close", "_btnClose"),
        ]);
        v.extend(keys(extra));
        v.extend(viewer_keys("ItemViewer#0/"));
        v
    };
    let list_hidden = ["_livInventory2/_cbTypes", "_livInventory/_cbTypes", "_livInventory2/@6", "_livInventory2/@3"];
    let mut buy = keys(&[
        ("close", "_btnClose"),
        ("close2", "_btnClose2"),
        ("search", "_btnSearch"),
        ("switch", "_btnSwitchToSell"),
        ("items", "_lstItems"),
        ("types", "_cbTypes"),
        ("prices", "_dgPrices"),
        ("items_label", "_lblItems"),
        ("types_label", "@73"),
        ("info", "@74"),
        ("name", "@78"),
        ("count", "@79"),
        ("kamas", "@80"),
        ("kamas_label", "@81"),
        ("weight", "PlayerWeight#0/ProgressBar#0"),
    ]);
    buy.extend(viewer_keys("ItemViewer#0/"));
    let sell = lists(&[
        ("remove", "_btnRemove"),
        ("add", "_btnAdd"),
        ("switch", "_btnSwitchToBuy"),
        ("lot", "@82"),
        ("price", "@84"),
        ("lot_label", "@79"),
        ("price_label", "@80"),
        ("fee", "@83"),
        ("name", "@91"),
        ("filter", "_btnFilterSell"),
        ("filter_label", "@94"),
    ]);
    let mut shop_hidden: Vec<&str> = list_hidden.to_vec();
    shop_hidden.extend(["@85", "@86", "@87"]);
    let own = lists(&[
        ("remove", "_btnRemove"),
        ("add", "_btnAdd"),
        ("modify", "_btnModify"),
        ("offline", "_btnOffline"),
        ("quantity_label", "@73"),
        ("quantity", "@74"),
        ("price", "_txtPrice"),
        ("price_label", "_txtPriceLabel"),
    ]);
    let other =
        lists(&[("buy", "_btnBuy"), ("next", "_btnViewNextMerchant"), ("previous", "_btnViewPreviousMerchant")]);
    let mut party = Vec::new();
    for n in 0..PARTY_SLOTS {
        // the button first: a click on it is the member's, not the strip's
        party.push(part(&format!("pick{n}"), &format!("_piMember{n}/_btn")));
        party.push(part(&format!("member{n}"), &format!("_piMember{n}")));
    }
    party.extend(keys(&[("toggle", "_btnOpenClose"), ("info", "@178"), ("leave", "@193")]));
    let mut specs = vec![
        spec(
            Screen::Waypoints,
            "UI_Waypoints",
            keys(&[
                ("close", "_btnClose"),
                ("close2", "_btnClose2"),
                ("list", "_lstWaypoints"),
                ("footer", "@9"),
                ("head_name", "@10"),
                ("head_coord", "@12"),
                ("head_cost", "@13"),
            ]),
            &["@11"],
        ),
        spec(
            Screen::Subway,
            "UI_Subway",
            keys(&[
                ("close", "_btnClose"),
                ("close2", "_btnClose2"),
                ("list", "@8"),
                ("head_name", "@9"),
                ("head_coord", "@10"),
                ("head_cost", "@11"),
                ("footer", "@12"),
                ("title", "@13"),
            ]),
            &[],
        ),
        spec(Screen::PayZone, "UI_PayZone", keys(&[("button", "@1")]), &[]),
        spec(
            Screen::PayZoneInfo,
            "UI_PayZoneDialog2",
            keys(&[
                ("close", "_btnClose"),
                ("title", "_lblTitle"),
                ("content", "_taContent"),
                ("more", "_btnMoreInfo"),
            ]),
            &[],
        ),
        spec(Screen::PayZoneDialog, "UI_PayZoneDialog", keys(&[("art", "_ldrArtwork")]), &[]),
        spec(Screen::MarketBuy, "UI_BigStoreBuy", buy, &["@82"]),
        spec(Screen::MarketSell, "UI_BigStoreSell", sell, &shop_hidden),
        spec(
            Screen::MarketSearch,
            "UI_BigStoreSearch",
            keys(&[
                ("close", "_btnClose"),
                ("close2", "_btnClose2"),
                ("view", "_btnView"),
                ("items", "_lstItems"),
                ("input", "_tiSearch"),
                ("title", "@11"),
                ("count", "@14"),
            ]),
            &[],
        ),
        spec(
            Screen::MarketSoul,
            "UI_BigStoreSearchFullSoul",
            keys(&[
                ("close", "_btnClose"),
                ("close2", "_btnClose2"),
                ("view", "_btnView"),
                ("input", "_tiSearch"),
                ("title", "@10"),
            ]),
            &[],
        ),
        spec(Screen::Stand, "UI_PlayerShop", other, &list_hidden),
        spec(Screen::StandOwn, "UI_PlayerShopModifier", own, &list_hidden),
        spec(Screen::Party, "UI_Party", party, &[]),
        spec(
            Screen::Map,
            "UI_MapExplorer",
            keys(&[
                ("close", "_btnClose"),
                ("zoom_in", "_btnZoomPlus"),
                ("zoom_out", "_btnZoomMinous"),
                ("move", "_btnMove"),
                ("select", "_btnSelect"),
                ("center", "_btnCenterOnMe"),
                ("map", "_mnMap"),
                ("coordinates", "@29"),
                ("place", "@30"),
                ("area", "@31"),
            ]),
            &["@26", "@21"],
        ),
    ];
    // the viewers of the shops hide what only the item sheet shows
    for s in &mut specs {
        if matches!(s.screen, Screen::MarketBuy | Screen::MarketSell | Screen::Stand | Screen::StandOwn) {
            s.hidden.extend(viewer_hidden("ItemViewer#0/"));
        }
    }
    specs
}

// ---------------------------------------------------------------- state of the screens

/// What the market windows keep: the model whose lines are shown, what is typed, the lot and the rows picked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarketView {
    pub model: Option<u32>,
    /// The text of the search by name.
    pub search: String,
    pub found: Option<usize>,
    /// The lot size of the next listing: 0, 1 or 2 (1, 10 or 100 objects).
    pub lot: u8,
    /// The price typed for the next listing.
    pub price: String,
    pub picked_model: Option<usize>,
    pub picked_bag: Option<usize>,
    pub picked_mine: Option<usize>,
}

/// What the stand windows keep: the rows picked and what is typed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StandView {
    pub picked_line: Option<usize>,
    pub picked_bag: Option<usize>,
    pub price: String,
    pub quantity: String,
    /// The quantity field has the keyboard (otherwise the price one).
    pub quantity_focus: bool,
}

/// The explorer of the world: the map picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MapView {
    pub picked: Option<u32>,
}

/// What a key goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Search,
    SellPrice,
    StandPrice,
    StandQuantity,
}

/// The screens of this module, measured, with their state.
#[derive(Debug, Clone, Default)]
pub struct TravelUi {
    pub market: MarketView,
    pub stand: StandView,
    pub map: MapView,
    /// The strip of the group is folded to its title.
    pub party_folded: bool,
    /// The member of the strip picked.
    pub party_picked: Option<usize>,
    /// The character stands in a pay zone (the icon shows). The server does not tell it yet.
    pub pay_zone: bool,
    open: Vec<Screen>,
    places: Vec<Place<Screen>>,
    /// Where the locate icon sits inside a row of the waypoint list and of the subway list.
    locates: [(f32, f32); 2],
    /// The maps and the items of the lang, for what a click needs (the explorer, the search).
    maps: retro_data::typed_lang::Maps,
    items: retro_data::typed_lang::Items,
}

/// The text of an item model: its name in the lang.
fn model_name(rec: &Resources, model: u32) -> String {
    rec.lang.items.items.get(&model).map_or_else(|| texts::unknown_text(model), |m| m.name.clone())
}

/// The name of the sub-area of a map and its coordinates.
fn map_label(rec: &Resources, map: u32) -> (String, String) {
    let maps = &rec.lang.maps;
    match maps.maps.get(&map) {
        Some(m) => (
            maps.subareas.get(&m.subarea).map_or_else(|| texts::unknown_text(map), |s| s.name.clone()),
            texts::waypoint_coordinates(m.x, m.y),
        ),
        None => (texts::unknown_text(map), String::new()),
    }
}

/// A color the way the packets write it (hexadecimal, `-1` for none).
fn color_of(field: Option<&String>) -> Color {
    Color(field.and_then(|f| i64::from_str_radix(f, 16).ok()).and_then(|v| u32::try_from(v).ok()))
}

impl TravelUi {
    /// Measures the screens in the pack. A screen the pack lacks is just not drawn.
    pub fn from_pack(rec: &mut Resources) -> Self {
        let mut places = Vec::new();
        for spec in &specs() {
            // the strip of the group and the pay zone icon sit where the mold puts them; the others are centred
            let origin = match spec.screen {
                Screen::Party | Screen::PayZone | Screen::Map | Screen::Waypoints | Screen::Subway => (0.0, 0.0),
                _ => centred(rec, spec.template),
            };
            if let Some(p) = Place::measure(rec, spec, origin) {
                places.push(p);
            }
        }
        let locate = |rec: &mut Resources, mold: &str| {
            template::resolve(rec, mold, "_btnLocate")
                .and_then(|p| {
                    template::measure(rec, mold, (0.0, 0.0), &Fills::default())?
                        .into_iter()
                        .find(|c| c.path == p)
                        .map(|c| (c.rect.0, c.rect.1))
                })
                .unwrap_or_default()
        };
        let locates = [locate(rec, "UI_WaypointsItem"), locate(rec, "UI_SubwayItem")];
        TravelUi { places, locates, maps: rec.lang.maps.clone(), items: rec.lang.items.clone(), ..TravelUi::default() }
    }

    pub fn place(&self, screen: Screen) -> Option<&Place<Screen>> {
        self.places.iter().find(|p| p.screen == screen)
    }

    pub fn is_open(&self, screen: Screen) -> bool {
        self.open.contains(&screen)
    }

    pub fn any_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// Opens a screen on top (a screen the pack has no mold for does not open).
    pub fn open(&mut self, screen: Screen) {
        if self.place(screen).is_none() {
            return;
        }
        match screen {
            Screen::MarketSearch | Screen::MarketSoul => self.market.search.clear(),
            Screen::MarketSell => self.market.price.clear(),
            Screen::StandOwn => self.stand = StandView::default(),
            _ => {}
        }
        self.close(screen);
        self.open.push(screen);
    }

    pub fn close(&mut self, screen: Screen) {
        self.open.retain(|s| *s != screen);
    }

    pub fn toggle(&mut self, screen: Screen) {
        if self.is_open(screen) {
            self.close(screen);
        } else {
            self.open(screen);
        }
    }

    /// What the state of the game says is open now, for the screens it opens on its own.
    fn wanted(&self, game: &GameState) -> Vec<Screen> {
        let mut v = Vec::new();
        if game.waypoints.open {
            v.push(Screen::Waypoints);
        }
        if game.waypoints.subway.open {
            v.push(Screen::Subway);
        }
        match &game.market {
            Some(m) if m.selling => v.push(Screen::MarketSell),
            Some(_) => v.push(Screen::MarketBuy),
            None => {}
        }
        match &game.stand {
            Some(w) if w.seller.is_some() => v.push(Screen::Stand),
            Some(_) => v.push(Screen::StandOwn),
            None => {}
        }
        if game.party.as_ref().is_some_and(|p| !p.members.is_empty()) {
            v.push(Screen::Party);
        }
        v
    }

    /// Opens what the state says is open and closes what it says is not: the lists of travel, the market, the stands
    /// and the strip of the group. Call before drawing and before a click.
    pub fn sync(&mut self, game: &GameState) {
        let wanted = self.wanted(game);
        for screen in FOLLOWING {
            let want = wanted.contains(&screen);
            if want && !self.is_open(screen) {
                self.open(screen);
            } else if !want && self.is_open(screen) {
                self.close(screen);
            }
        }
        if game.market.is_none() {
            self.close(Screen::MarketSearch);
            self.close(Screen::MarketSoul);
        }
        if self.pay_zone != self.is_open(Screen::PayZone) {
            if self.pay_zone {
                self.open(Screen::PayZone);
            } else {
                self.close(Screen::PayZone);
                self.close(Screen::PayZoneInfo);
                self.close(Screen::PayZoneDialog);
            }
        }
    }

    /// What the server says and the screens answer to: a new list of the market starts a new picking.
    pub fn message(&mut self, message: &S, game: &GameState) {
        match message {
            S::MarketOpened { .. } => self.market = MarketView::default(),
            S::MarketLines { model, .. } => self.market.model = Some(*model),
            S::MarketSearch(found) => {
                if *found {
                    self.close(Screen::MarketSearch);
                    self.close(Screen::MarketSoul);
                }
            }
            S::StoreList(_) => {
                self.stand.picked_line = None;
            }
            S::ZaapList(_) | S::ZaapiList(_) => {}
            _ => {}
        }
        self.sync(game);
    }

    // ------------------------------------------------------------ typing

    /// The field the keys go to: the one of the topmost open screen with one.
    fn typing(&self) -> Option<Field> {
        self.open.iter().rev().find_map(|s| match s {
            Screen::MarketSearch | Screen::MarketSoul => Some(Field::Search),
            Screen::MarketSell => Some(Field::SellPrice),
            Screen::StandOwn if self.stand.quantity_focus => Some(Field::StandQuantity),
            Screen::StandOwn => Some(Field::StandPrice),
            _ => None,
        })
    }

    /// Whether the keys go to a field of these screens now.
    pub fn wants_keys(&self) -> bool {
        self.typing().is_some()
    }

    pub fn type_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        let digits = |s: &mut String, n: usize| {
            if c.is_ascii_digit() && s.len() < n {
                s.push(c);
            }
        };
        match self.typing() {
            Some(Field::Search) if self.market.search.chars().count() < 30 => self.market.search.push(c),
            Some(Field::SellPrice) => digits(&mut self.market.price, 12),
            Some(Field::StandPrice) => digits(&mut self.stand.price, 12),
            Some(Field::StandQuantity) => digits(&mut self.stand.quantity, 6),
            _ => {}
        }
    }

    pub fn backspace(&mut self) {
        match self.typing() {
            Some(Field::Search) => self.market.search.pop(),
            Some(Field::SellPrice) => self.market.price.pop(),
            Some(Field::StandPrice) => self.stand.price.pop(),
            Some(Field::StandQuantity) => self.stand.quantity.pop(),
            None => None,
        };
    }

    // ------------------------------------------------------------ what the lists hold

    /// The models the search lists: the objects of the lang of a type the market takes, whose name holds the text.
    pub fn found_models(&self, game: &GameState, soul_only: bool) -> Vec<u32> {
        let Some(m) = &game.market else { return Vec::new() };
        let text = self.market.search.trim().to_lowercase();
        if text.is_empty() {
            return Vec::new();
        }
        let soul = |kind: u32| crate::items_ui::group_of(kind) == crate::items_ui::Group::Soul;
        self.items
            .items
            .values()
            .filter(|i| if soul_only { soul(i.kind) } else { m.info.categories.contains(&i.kind) })
            .filter(|i| i.name.to_lowercase().contains(&text))
            .map(|i| i.id)
            .take(FOUND_ROWS)
            .collect()
    }

    /// The type the buy window shows now.
    fn category(game: &GameState) -> Option<u32> {
        game.market.as_ref().and_then(|m| m.category.as_ref().map(|c| c.0))
    }

    /// The models of the type shown.
    fn models(game: &GameState) -> Vec<u32> {
        game.market.as_ref().and_then(|m| m.category.as_ref().map(|c| c.1.clone())).unwrap_or_default()
    }

    // ------------------------------------------------------------ drawing helpers

    fn icon(rec: &mut Resources, model: u32, side: f32) -> Vec<Piece> {
        crate::windows::item_icon(rec, model, side).into_iter().collect()
    }

    fn kamas(game: &GameState) -> i64 {
        game.stats.as_ref().and_then(|s| s.kamas()).unwrap_or_default()
    }

    fn row(rec: &mut Resources, model: u32, right: String, selected: bool) -> ItemRow {
        ItemRow { pieces: Self::icon(rec, model, 14.0), name: model_name(rec, model), right, selected }
    }

    fn bag_rows(&self, rec: &mut Resources, game: &GameState, picked: Option<usize>) -> Vec<ItemRow> {
        bag_order(game)
            .into_iter()
            .enumerate()
            .map(|(i, item)| {
                let mut r = Self::row(rec, item.model, String::new(), picked == Some(i));
                r.name = texts::item_row(&r.name, item.quantity, false);
                r
            })
            .collect()
    }

    /// The viewer in the middle of a shop: the picked object.
    fn viewer(f: &mut Fills, place: &Place<Screen>, rec: &mut Resources, model: Option<u32>, price: Option<u64>) {
        let Some(model) = model else { return };
        place.set(f, "v_icon", Fill::Pieces(Self::icon(rec, model, 44.0)));
        place.set(f, "v_name", Fill::Text(model_name(rec, model)));
        if let Some(item) = rec.lang.items.items.get(&model) {
            let (level, kind) = (item.level, rec.lang.items.kinds.get(&item.kind).cloned().unwrap_or_default());
            place.set(f, "v_level", Fill::Text(texts::mount_level(level)));
            place.set(f, "v_kind", Fill::Text(kind));
        }
        if let Some(p) = price {
            place.set(f, "v_price", Fill::Text(texts::stand_price(p)));
        }
    }

    fn weight(f: &mut Fills, place: &Place<Screen>, rec: &Resources, game: &GameState) {
        let load = InventoryPanel::build(game, &rec.lang.items).load();
        place.set(f, "weight", Fill::Gauge(load));
    }

    // ------------------------------------------------------------ drawing

    fn draw_waypoints(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let w = &game.waypoints;
        let mut f = place.base_fills();
        place.set(&mut f, "head_name", Fill::Text(texts::WAYPOINT_HEAD_NAME.to_owned()));
        place.set(&mut f, "head_coord", Fill::Text(texts::WAYPOINT_HEAD_COORD.to_owned()));
        place.set(&mut f, "head_cost", Fill::Text(texts::WAYPOINT_HEAD_COST.to_owned()));
        place.set(&mut f, "close2", Fill::Text(texts::CLOSE_BUTTON.to_owned()));
        let footer = if w.refused {
            texts::WAYPOINT_REFUSED.to_owned()
        } else if w.kind == crate::window_panels::TravelKind::Zaap {
            texts::waypoint_save_point(&map_label(rec, w.current).0)
        } else {
            String::new()
        };
        place.set(&mut f, "footer", Fill::Text(footer));
        let rows: Vec<Fills> = w
            .destinations
            .iter()
            .map(|d| {
                let (name, coordinates) = map_label(rec, d.map);
                let mut r = Fills::default();
                r.set("@7", Fill::Text(name));
                r.set("@10", Fill::Text(coordinates));
                r.set("@11", Fill::Text(d.cost.to_string()));
                if d.map != w.current {
                    r.set("_mcCurrent", Fill::Hidden);
                }
                r
            })
            .collect();
        let count = rows.len();
        place.set(&mut f, "list", Fill::Rows(rows));
        template::draw(c, rec, place.template, place.origin, &f, depth);
        if let Some((x, y, _, h)) = place.rect("list") {
            for i in 0..count.min((h / TRAVEL_ROW) as usize) {
                let at = (x + self.locates[0].0, y + i as f32 * TRAVEL_ROW + self.locates[0].1);
                template::draw(c, rec, "UI_WaypointItemLocate", at, &Fills::default(), depth + 1);
            }
        }
    }

    fn draw_subway(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let s = &game.waypoints.subway;
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::SUBWAY_TITLE.to_owned()));
        place.set(&mut f, "head_name", Fill::Text(texts::WAYPOINT_HEAD_NAME.to_owned()));
        place.set(&mut f, "head_coord", Fill::Text(texts::WAYPOINT_HEAD_COORD.to_owned()));
        place.set(&mut f, "head_cost", Fill::Text(texts::WAYPOINT_HEAD_COST.to_owned()));
        place.set(&mut f, "close2", Fill::Text(texts::CLOSE_BUTTON.to_owned()));
        place.set(&mut f, "footer", Fill::Text(texts::waypoint_save_point(&map_label(rec, s.current).0)));
        let rows: Vec<Fills> = s
            .prisms
            .iter()
            .map(|p| {
                let (name, coordinates) = map_label(rec, p.map);
                let mut r = Fills::default();
                r.set("@5", Fill::Text(name));
                r.set("@6", Fill::Text(coordinates));
                r.set("@7", Fill::Text(p.cost.map_or_else(|| texts::SUBWAY_FIGHTING.to_owned(), |c| c.to_string())));
                r
            })
            .collect();
        let count = rows.len();
        place.set(&mut f, "list", Fill::Rows(rows));
        template::draw(c, rec, place.template, place.origin, &f, depth);
        if let Some((x, y, _, h)) = place.rect("list") {
            for i in 0..count.min((h / TRAVEL_ROW) as usize) {
                let at = (x + self.locates[1].0, y + i as f32 * TRAVEL_ROW + self.locates[1].1);
                template::draw(c, rec, "UI_WaypointItemLocate", at, &Fills::default(), depth + 1);
            }
        }
    }

    fn draw_pay_zone(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        template::draw(c, rec, place.template, place.origin, &place.base_fills(), depth);
        if let Some((x, y, w, h)) = place.rect("button") {
            let _ = (w, h);
            template::draw(c, rec, "UI_PayZoneIcon", (x + 18.0, y + 18.0), &Fills::default(), depth + 1);
        }
    }

    fn draw_pay_info(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::PAY_ZONE_TITLE.to_owned()));
        place.set(&mut f, "content", Fill::Text(texts::PAY_ZONE_CONTENT.to_owned()));
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_market_buy(
        &self,
        c: &mut Scene,
        rec: &mut Resources,
        game: &GameState,
        market: &MarketState,
        place: &Place<Screen>,
        depth: i64,
    ) {
        let mut f = place.base_fills();
        place.set(&mut f, "close2", Fill::Text(texts::CLOSE_BUTTON.to_owned()));
        place.set(&mut f, "search", Fill::Text(texts::MARKET_SEARCH.to_owned()));
        place.set(&mut f, "switch", Fill::Text(texts::MARKET_GO_SELL.to_owned()));
        place.set(&mut f, "items_label", Fill::Text(texts::MARKET_MODELS.to_owned()));
        place.set(&mut f, "types_label", Fill::Text(texts::MARKET_CATEGORY.to_owned()));
        place.set(&mut f, "kamas_label", Fill::Text(texts::KAMAS.to_owned()));
        place.set(&mut f, "kamas", Fill::Text(Self::kamas(game).to_string()));
        let kind_name = |k: u32| rec.lang.items.kinds.get(&k).cloned().unwrap_or_else(|| texts::unknown_text(k));
        let category = Self::category(game);
        place.set(
            &mut f,
            "types",
            Fill::Text(category.map_or_else(|| texts::MARKET_NO_CATEGORY.to_owned(), kind_name)),
        );
        let models = Self::models(game);
        place.set(&mut f, "count", Fill::Text(texts::market_found(models.len())));
        let rows: Vec<ItemRow> = models
            .iter()
            .enumerate()
            .map(|(i, m)| Self::row(rec, *m, String::new(), self.market.picked_model == Some(i)))
            .collect();
        place.set(&mut f, "items", Fill::ItemRows(rows));
        if let Some(model) = self.market.model {
            place.set(&mut f, "name", Fill::Text(model_name(rec, model)));
            Self::viewer(&mut f, place, rec, Some(model), None);
            if let Some((m, price)) = market.average {
                if m == model {
                    place.set(&mut f, "info", Fill::Text(texts::market_average(price)));
                }
            }
        }
        // the lines of the model: the icon, the lowest price of each lot and the buy button
        let line_rows: Vec<Fills> = market
            .lines
            .iter()
            .map(|l| {
                let mut r = Fills::default();
                r.set("_ldrIcon", Fill::Pieces(Self::icon(rec, l.model, 14.0)));
                for (n, p) in l.prices.iter().enumerate() {
                    let text = if *p > 0 { p.to_string() } else { String::new() };
                    r.set(&format!("_btnPriceSet{}", n + 1), Fill::Text(text));
                }
                r.set("_btnBuy", Fill::Text(texts::MARKET_GO_BUY.to_owned()));
                r
            })
            .collect();
        place.set(&mut f, "prices", Fill::Rows(line_rows));
        Self::weight(&mut f, place, rec, game);
        template::draw(c, rec, place.template, place.origin, &f, depth);
        // the icon of the type sits at the left of the combo
        if let (Some(r), Some(_)) = (place.rect("types"), category) {
            template::draw(c, rec, "UI_BigStoreCategories", (r.0 + 10.0, r.1 + 10.0), &Fills::default(), depth + 1);
        }
    }

    fn draw_market_sell(
        &self,
        c: &mut Scene,
        rec: &mut Resources,
        game: &GameState,
        market: &MarketState,
        place: &Place<Screen>,
        depth: i64,
    ) {
        let mut f = place.base_fills();
        place.set(&mut f, "switch", Fill::Text(texts::MARKET_GO_BUY.to_owned()));
        place.set(&mut f, "add", Fill::Text(texts::MARKET_PUT.to_owned()));
        place.set(&mut f, "remove", Fill::Text(texts::MARKET_TAKE.to_owned()));
        place.set(&mut f, "lot_label", Fill::Text(texts::MARKET_LOT.to_owned()));
        place.set(&mut f, "price_label", Fill::Text(texts::MARKET_PRICE.to_owned()));
        place.set(&mut f, "lot", Fill::Text(texts::market_lot(LOTS[self.market.lot.min(2) as usize])));
        place.set(&mut f, "price", Fill::Text(self.market.price.clone()));
        place.set(&mut f, "price", Fill::Focused);
        place.set(&mut f, "bag_kamas", Fill::Text(Self::kamas(game).to_string()));
        let price: u64 = self.market.price.parse().unwrap_or(0);
        place.set(&mut f, "fee", Fill::Text(texts::market_fee(market.info.fee(price))));
        let mine: Vec<ItemRow> = market
            .mine
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let mut r = Self::row(rec, e.model, e.price.to_string(), self.market.picked_mine == Some(i));
                r.name = texts::market_listing(&r.name, e.quantity, e.hours);
                r
            })
            .collect();
        place.set(&mut f, "mine", Fill::ItemRows(mine));
        place.set(&mut f, "bag", Fill::ItemRows(self.bag_rows(rec, game, self.market.picked_bag)));
        let shown = self
            .market
            .picked_bag
            .and_then(|i| bag_order(game).get(i).map(|x| x.model))
            .or_else(|| self.market.picked_mine.and_then(|i| market.mine.get(i)).map(|e| e.model));
        Self::viewer(&mut f, place, rec, shown, None);
        if let Some(m) = shown {
            place.set(&mut f, "name", Fill::Text(model_name(rec, m)));
        }
        Self::weight(&mut f, place, rec, game);
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_search(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let soul = place.screen == Screen::MarketSoul;
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::MARKET_FIND_TITLE.to_owned()));
        place.set(&mut f, "close2", Fill::Text(texts::CLOSE_BUTTON.to_owned()));
        place.set(&mut f, "view", Fill::Text(texts::MARKET_VIEW.to_owned()));
        place.set(&mut f, "input", Fill::Text(self.market.search.clone()));
        place.set(&mut f, "input", Fill::Focused);
        if !soul {
            let found = self.found_models(game, false);
            place.set(&mut f, "count", Fill::Text(texts::market_found(found.len())));
            let rows = found
                .iter()
                .enumerate()
                .map(|(i, m)| Self::row(rec, *m, String::new(), self.market.found == Some(i)))
                .collect();
            place.set(&mut f, "items", Fill::ItemRows(rows));
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_stand(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let own = place.screen == Screen::StandOwn;
        let Some(stand) = &game.stand else { return };
        let mut f = place.base_fills();
        place.set(&mut f, "bag_kamas", Fill::Text(Self::kamas(game).to_string()));
        let lines: Vec<ItemRow> = stand
            .lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let mut r = Self::row(rec, l.model, l.price.to_string(), self.stand.picked_line == Some(i));
                r.name = texts::item_row(&r.name, l.quantity, false);
                r
            })
            .collect();
        place.set(&mut f, "mine", Fill::ItemRows(lines));
        place.set(&mut f, "bag", Fill::ItemRows(self.bag_rows(rec, game, self.stand.picked_bag)));
        let line = self.stand.picked_line.and_then(|i| stand.lines.get(i));
        let bag = self.stand.picked_bag.and_then(|i| bag_order(game).get(i).map(|x| x.model));
        Self::viewer(&mut f, place, rec, line.map(|l| l.model).or(bag), line.map(|l| l.price));
        if own {
            place.set(&mut f, "add", Fill::Text(texts::STAND_PUT.to_owned()));
            place.set(&mut f, "remove", Fill::Text(texts::STAND_TAKE.to_owned()));
            place.set(&mut f, "modify", Fill::Text(texts::STAND_MODIFY.to_owned()));
            place.set(&mut f, "quantity_label", Fill::Text(texts::STAND_QUANTITY.to_owned()));
            place.set(&mut f, "price_label", Fill::Text(texts::STAND_PRICE.to_owned()));
            place.set(&mut f, "quantity", Fill::Text(self.stand.quantity.clone()));
            place.set(&mut f, "price", Fill::Text(self.stand.price.clone()));
            place.set(&mut f, if self.stand.quantity_focus { "quantity" } else { "price" }, Fill::Focused);
            // one of the two buttons that share the place shows: the one for what is picked
            place.set(&mut f, if self.changes_price() { "add" } else { "modify" }, Fill::Hidden);
        } else {
            place.set(&mut f, "buy", Fill::Text(texts::STAND_BUY.to_owned()));
        }
        Self::weight(&mut f, place, rec, game);
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_party(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let Some(party) = &game.party else { return };
        let mut members: Vec<_> = party.members.iter().collect();
        members.sort_by_key(|(id, _)| (party.leader != Some(**id), **id));
        let mut f = place.base_fills();
        for n in 0..PARTY_SLOTS {
            let path = format!("_piMember{n}");
            let Some((id, m)) = members.get(n).filter(|_| !self.party_folded) else {
                f.set(&path, Fill::Hidden);
                continue;
            };
            let at = |s: &str| format!("{path}/{s}");
            if let Some(sprite) = m.fields.get(2).and_then(|s| s.parse::<u32>().ok()) {
                let colors = [color_of(m.fields.get(3)), color_of(m.fields.get(4)), color_of(m.fields.get(5))];
                if let Some(p) = crate::windows::sprite_preview(rec, sprite, &colors) {
                    f.set(&at("@14"), Fill::Pieces(vec![p]));
                }
            }
            if let Some((now, max)) = m.life() {
                f.set(&at("@17"), Fill::Gauge(if max > 0 { (now as f32 / max as f32).clamp(0.0, 1.0) } else { 0.0 }));
            }
            if party.leader != Some(**id) {
                f.set(&at("@21"), Fill::Hidden);
            }
            if self.party_picked == Some(n) {
                f.set(&at("_btn"), Fill::Selected);
            }
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    /// The maps around the character, with their offset on the grid of the explorer.
    fn around(&self, game: &GameState) -> Vec<(i32, i32, u32)> {
        let Some(map) = &game.map else { return Vec::new() };
        self.maps.around(map.id, REACH.0).into_iter().filter(|(_, dy, _)| dy.abs() <= REACH.1).collect()
    }

    fn draw_map(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let around = self.around(game);
        let here = game.map.as_ref().map(|m| m.id);
        let picked = self.map.picked.or(here);
        let (subarea, area) = picked.map_or((String::new(), String::new()), |id| {
            let maps = &rec.lang.maps;
            let sub = maps.maps.get(&id).and_then(|m| maps.subareas.get(&m.subarea));
            (
                sub.map_or_else(String::new, |s| s.name.clone()),
                sub.and_then(|s| maps.areas.get(&s.area)).map_or_else(String::new, |a| a.name.clone()),
            )
        });
        let mut f = place.base_fills();
        place.set(
            &mut f,
            "area",
            Fill::Text(if area.is_empty() { texts::MAP_EXPLORER_TITLE.to_owned() } else { area }),
        );
        place.set(&mut f, "place", Fill::Text(subarea));
        if let Some((x, y)) = picked.and_then(|id| rec.lang.maps.maps.get(&id)).map(|m| (m.x, m.y)) {
            place.set(&mut f, "coordinates", Fill::Text(texts::map_explorer_here(x, y)));
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
        let Some((x, y, w, h)) = place.rect("map") else { return };
        let centre = (x + w / 2.0, y + h / 2.0);
        // the art of the super area under the slots: blocks of 10 by 10 maps named "<x>_<y>" (the map coordinates
        // divided by 10, rounded down), 60 by 34.5 pixels a map at full size, cut to the map box
        if let Some((hx, hy, superarea)) = here.and_then(|id| {
            let maps = &rec.lang.maps;
            let m = maps.maps.get(&id)?;
            let area = maps.subareas.get(&m.subarea).and_then(|s| maps.areas.get(&s.area))?;
            Some((m.x, m.y, area.superarea))
        }) {
            if let Some(sheet) = rec.sheet_at(&format!("graficos-de-mapa/fundos/{superarea}")) {
                let scale = CELL.0 / WORLD_ART_MAP.0;
                let (bx, by) = ((REACH.0 + 1) / WORLD_ART_BLOCK + 1, (REACH.1 + 1) / WORLD_ART_BLOCK + 1);
                for cy in hy.div_euclid(WORLD_ART_BLOCK) - by..=hy.div_euclid(WORLD_ART_BLOCK) + by {
                    for cx in hx.div_euclid(WORLD_ART_BLOCK) - bx..=hx.div_euclid(WORLD_ART_BLOCK) + bx {
                        let name = format!("{cx}_{cy}");
                        let Some(anim) = rec.sheet(sheet).animations.iter().position(|a| a.name == name) else {
                            continue;
                        };
                        let Some(mut p) = rec.piece(sheet, anim, 0) else { continue };
                        let z = p.zoom.max(1.0);
                        // the top left of the block is the top left of the slot of its first map
                        let (mx, my) = (cx * WORLD_ART_BLOCK - hx, cy * WORLD_ART_BLOCK - hy);
                        p.scale = (scale, scale);
                        p.x = centre.0 + mx as f32 * CELL.0 - CELL.0 / 2.0 + p.anchor.0 / z * scale;
                        p.y = centre.1 + my as f32 * CELL.1 + p.anchor.1 / z * scale;
                        p.clip = Some((x, y, x + w, y + h));
                        c.push(DrawOrder { layer: layer::UI, depth: depth + 2 }, Drawing::Piece(p));
                    }
                }
            }
        }
        for (dx, dy, id) in &around {
            let at = (centre.0 + *dx as f32 * CELL.0, centre.1 + *dy as f32 * CELL.1);
            template::draw(c, rec, "UI_MapExplorerRectangle", at, &Fills::default(), depth + 1);
            if Some(*id) == self.map.picked {
                template::draw(c, rec, "UI_MapExplorerSelectRectangle", at, &Fills::default(), depth + 3);
            }
        }
        template::draw(c, rec, "UI_MapExplorerFlag", (centre.0, centre.1 + CELL.1 / 2.0), &Fills::default(), depth + 4);
    }

    /// Draws the open screens, each over the one opened before.
    pub fn draw(&self, c: &mut Scene, rec: &mut Resources, game: &GameState) {
        for (i, screen) in self.open.iter().enumerate() {
            let Some(place) = self.place(*screen) else { continue };
            let depth = DEPTH + i as i64 * 8;
            match screen {
                Screen::Waypoints => self.draw_waypoints(c, rec, game, place, depth),
                Screen::Subway => self.draw_subway(c, rec, game, place, depth),
                Screen::PayZone => self.draw_pay_zone(c, rec, place, depth),
                Screen::PayZoneInfo => self.draw_pay_info(c, rec, place, depth),
                Screen::PayZoneDialog => {
                    template::draw(c, rec, place.template, place.origin, &place.base_fills(), depth);
                }
                Screen::MarketBuy => {
                    if let Some(m) = &game.market {
                        self.draw_market_buy(c, rec, game, m, place, depth);
                    }
                }
                Screen::MarketSell => {
                    if let Some(m) = &game.market {
                        self.draw_market_sell(c, rec, game, m, place, depth);
                    }
                }
                Screen::MarketSearch | Screen::MarketSoul => self.draw_search(c, rec, game, place, depth),
                Screen::Stand | Screen::StandOwn => self.draw_stand(c, rec, game, place, depth),
                Screen::Party => self.draw_party(c, rec, game, place, depth),
                Screen::Map => self.draw_map(c, rec, game, place, depth),
            }
        }
    }

    // ------------------------------------------------------------ clicks

    fn screen_at(&self, x: f32, y: f32) -> Option<(Screen, String)> {
        for screen in self.open.iter().rev() {
            let Some(place) = self.place(*screen) else { continue };
            if let Some(key) = place.part_at(x, y) {
                return Some((*screen, key.to_owned()));
            }
            // an open window takes every click inside its box; the strip and the icon only their own parts
            if !matches!(screen, Screen::Party | Screen::PayZone) && place.contains(x, y) {
                return Some((*screen, String::new()));
            }
        }
        None
    }

    /// Whether a click at the point lands on one of the open screens.
    pub fn takes_click(&self, x: f32, y: f32) -> bool {
        self.screen_at(x, y).is_some()
    }

    fn row_in(place: Option<&Place<Screen>>, key: &str, y: f32, height: f32) -> Option<usize> {
        let r = place?.rect(key)?;
        (y >= r.1 && y < r.1 + r.3).then(|| ((y - r.1) / height) as usize)
    }

    /// Whether the buttons of the own stand change the price of a line (a line is picked and no bag object is).
    fn changes_price(&self) -> bool {
        self.stand.picked_line.is_some() && self.stand.picked_bag.is_none()
    }

    /// The next type of the market after the one shown (the first when none is).
    fn next_category(game: &GameState) -> Option<u32> {
        let list = &game.market.as_ref()?.info.categories;
        let now = Self::category(game).and_then(|c| list.iter().position(|k| *k == c));
        match now {
            Some(i) => list.get(i + 1).or_else(|| list.first()).copied(),
            None => list.first().copied(),
        }
    }

    /// What the click on a price row of the market asks: a lot column buys that lot, the buy button the first one.
    fn buy_click(market: &MarketState, row: usize, x: f32, origin: f32) -> Vec<C> {
        let Some(line) = market.lines.get(row) else { return Vec::new() };
        let rel = x - origin;
        // the columns: the icon, the three lots, the buy button
        let lot = match rel {
            r if r < PRICE_COLUMNS[0] => None,
            r if r < PRICE_COLUMNS[1] => Some(0),
            r if r < PRICE_COLUMNS[2] => Some(1),
            r if r < PRICE_COLUMNS[3] => Some(2),
            _ => (0..3).find(|n| market.price(line.line, *n).is_some()),
        };
        lot.and_then(|n| market.ask_buy(line.line, n)).into_iter().collect()
    }

    /// A click: the part under it answers; the requests it makes for the server come back.
    pub fn click(&mut self, x: f32, y: f32, game: &mut GameState) -> Vec<C> {
        let Some((screen, key)) = self.screen_at(x, y) else { return Vec::new() };
        let place = self.place(screen).cloned();
        let key = key.as_str();
        match (screen, key) {
            // the lists of travel
            (Screen::Waypoints, "close" | "close2") => {
                let leave = game.waypoints.close();
                game.waypoints.apply(&S::ZaapClosed);
                self.close(screen);
                return vec![leave];
            }
            (Screen::Waypoints, "list") => {
                let n = game.waypoints.destinations.len();
                let row = Self::row_in(place.as_ref(), "list", y, TRAVEL_ROW).filter(|r| *r < n);
                return row.and_then(|r| game.waypoints.go(r)).into_iter().collect();
            }
            (Screen::Subway, "close" | "close2") => {
                game.waypoints.subway.open = false;
                self.close(screen);
                return vec![C::PrismLeave];
            }
            (Screen::Subway, "list") => {
                let n = game.waypoints.subway.prisms.len();
                let row = Self::row_in(place.as_ref(), "list", y, TRAVEL_ROW).filter(|r| *r < n);
                return row.and_then(|r| game.waypoints.subway.go(r)).into_iter().collect();
            }
            // the pay zone
            (Screen::PayZone, "button") => self.toggle(Screen::PayZoneInfo),
            (Screen::PayZoneInfo, "close") => self.close(screen),
            (Screen::PayZoneInfo, "more") => self.open(Screen::PayZoneDialog),
            (Screen::PayZoneDialog, _) => self.close(screen),
            // the window that buys
            (Screen::MarketBuy | Screen::MarketSell, "close" | "close2") => {
                game.market = None;
                self.sync(game);
                return vec![C::ExchangeLeave];
            }
            (Screen::MarketBuy, "switch") => return vec![MarketState::ask_open(true)],
            (Screen::MarketSell, "switch") => return vec![MarketState::ask_open(false)],
            (Screen::MarketBuy, "search") => {
                let soul =
                    Self::category(game).is_some_and(|k| crate::items_ui::group_of(k) == crate::items_ui::Group::Soul);
                self.open(if soul { Screen::MarketSoul } else { Screen::MarketSearch });
            }
            (Screen::MarketBuy, "types") => {
                return Self::next_category(game).map(MarketState::ask_category).into_iter().collect();
            }
            (Screen::MarketBuy, "items") => {
                let models = Self::models(game);
                let row = Self::row_in(place.as_ref(), "items", y, ITEM_ROW).filter(|r| *r < models.len());
                self.market.picked_model = row;
                if let Some(model) = row.map(|r| models[r]) {
                    self.market.model = Some(model);
                    return MarketState::ask_model(model);
                }
            }
            (Screen::MarketBuy, "prices") => {
                let r = place.as_ref().and_then(|p| p.rect("prices")).unwrap_or_default();
                let row = Self::row_in(place.as_ref(), "prices", y, ITEM_ROW);
                if let (Some(row), Some(market)) = (row, game.market.as_ref()) {
                    return Self::buy_click(market, row, x, r.0);
                }
            }
            // the window that sells
            (Screen::MarketSell, "lot") => self.market.lot = (self.market.lot + 1) % 3,
            (Screen::MarketSell, "mine") => {
                let n = game.market.as_ref().map_or(0, |m| m.mine.len());
                self.market.picked_mine = Self::row_in(place.as_ref(), "mine", y, ITEM_ROW).filter(|r| *r < n);
                self.market.picked_bag = None;
            }
            (Screen::MarketSell, "bag") => {
                let n = bag_order(game).len();
                self.market.picked_bag = Self::row_in(place.as_ref(), "bag", y, ITEM_ROW).filter(|r| *r < n);
                self.market.picked_mine = None;
            }
            (Screen::MarketSell, "add") => {
                let price: u64 = self.market.price.parse().unwrap_or(0);
                let item = self.market.picked_bag.and_then(|i| bag_order(game).get(i).map(|x| x.id));
                if let (Some(item), true) = (item, price > 0) {
                    self.market.price.clear();
                    return vec![MarketState::ask_put(item, self.market.lot, price)];
                }
            }
            (Screen::MarketSell, "remove") => {
                let id = self.market.picked_mine.and_then(|i| game.market.as_ref()?.mine.get(i).map(|e| e.id));
                self.market.picked_mine = None;
                return id.map(MarketState::ask_take).into_iter().collect();
            }
            // the search by name
            (Screen::MarketSearch | Screen::MarketSoul, "close" | "close2") => self.close(screen),
            (Screen::MarketSearch, "items") => {
                let n = self.found_models(game, false).len();
                self.market.found = Self::row_in(place.as_ref(), "items", y, ITEM_ROW).filter(|r| *r < n);
            }
            (Screen::MarketSearch | Screen::MarketSoul, "view") => {
                let soul = screen == Screen::MarketSoul;
                let models = self.found_models(game, soul);
                let model = if soul { models.first() } else { self.market.found.and_then(|i| models.get(i)) };
                let kind = model.and_then(|m| self.items.items.get(m)).map(|i| (i.kind, i.id));
                return kind.map(|(category, model)| C::MarketSearch { category, model }).into_iter().collect();
            }
            // the stands
            (Screen::Stand | Screen::StandOwn, "close") => {
                game.stand = None;
                self.sync(game);
                return vec![C::ExchangeLeave];
            }
            (Screen::Stand | Screen::StandOwn, "mine") => {
                let n = game.stand.as_ref().map_or(0, |s| s.lines.len());
                self.stand.picked_line = Self::row_in(place.as_ref(), "mine", y, ITEM_ROW).filter(|r| *r < n);
                self.stand.picked_bag = None;
            }
            (Screen::Stand | Screen::StandOwn, "bag") => {
                let n = bag_order(game).len();
                self.stand.picked_bag = Self::row_in(place.as_ref(), "bag", y, ITEM_ROW).filter(|r| *r < n);
                self.stand.picked_line = None;
            }
            (Screen::Stand, "buy") => {
                let line = self.stand.picked_line.and_then(|i| game.stand.as_ref()?.lines.get(i));
                return line.map(|l| C::ShopBuy { model: l.id, quantity: 1 }).into_iter().collect();
            }
            (Screen::StandOwn, "price") => self.stand.quantity_focus = false,
            (Screen::StandOwn, "quantity") => self.stand.quantity_focus = true,
            (Screen::StandOwn, "add" | "modify") if self.changes_price() => {
                let price: u64 = self.stand.price.parse().unwrap_or(0);
                let line = self.stand.picked_line.and_then(|i| game.stand.as_ref()?.lines.get(i));
                if let (Some(l), true) = (line, price > 0) {
                    self.stand.price.clear();
                    return vec![C::StoreAdd { item: l.id, quantity: l.quantity, price }];
                }
            }
            (Screen::StandOwn, "add" | "modify") => {
                let price: u64 = self.stand.price.parse().unwrap_or(0);
                let quantity: u32 = self.stand.quantity.parse().unwrap_or(1).max(1);
                let item = self.stand.picked_bag.and_then(|i| bag_order(game).get(i).map(|x| x.id));
                if let (Some(item), true) = (item, price > 0) {
                    self.stand.price.clear();
                    self.stand.quantity.clear();
                    return vec![C::StoreAdd { item, quantity, price }];
                }
            }
            (Screen::StandOwn, "remove") => {
                let line = self.stand.picked_line.and_then(|i| game.stand.as_ref()?.lines.get(i));
                let ask = line.map(|l| C::TradeItem { add: false, item: l.id, quantity: l.quantity });
                self.stand.picked_line = None;
                return ask.into_iter().collect();
            }
            (Screen::StandOwn, "offline") => return vec![C::MerchantTax],
            // the strip of the group
            (Screen::Party, "toggle") => self.party_folded = !self.party_folded,
            (Screen::Party, "leave") => return vec![C::PartyLeave(None)],
            (Screen::Party, k) if k.starts_with("pick") => {
                let n: usize = k[4..].parse().unwrap_or(usize::MAX);
                self.party_picked = (self.party_picked != Some(n)).then_some(n);
            }
            // the explorer of the world
            (Screen::Map, "close") => self.close(screen),
            (Screen::Map, "center") => self.map.picked = None,
            (Screen::Map, "map") => {
                let r = place.as_ref().and_then(|p| p.rect("map")).unwrap_or_default();
                let (cx, cy) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
                let cell = (((x - cx) / CELL.0).round() as i32, ((y - cy) / CELL.1).round() as i32);
                // the rectangles are drawn by `draw_map`; the map under the cell is the one it holds
                self.map.picked = self.around(game).into_iter().find(|(dx, dy, _)| (*dx, *dy) == cell).map(|m| m.2);
            }
            _ => {}
        }
        Vec::new()
    }
}

/// The three lot sizes of the market.
pub const LOTS: [u8; 3] = [1, 10, 100];
