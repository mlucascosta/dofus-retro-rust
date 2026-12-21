//! The item sheet, the bag viewers with their type filters, the item search, the custom equipment sets and the
//! "item found" notice in the [`crate::ui::Ui`] (C18, spec 16 §8.2): each one is drawn by [`template::draw`] from its
//! mold (and the part molds of it: slot art, rows, weight, kama symbol), its text and icons come from the state the
//! client keeps (bag, worn items, item effects, lang), and a click goes back to the state model of the screen.
//! Pure data and draw list: no pixel logic here, no window.
//!
//! Which control is which was read from the names in the pack and is **to be confirmed** by the author; so is the
//! table of item kinds behind each filter button ([`group_of`]).

use crate::character::{self, ItemAction};
use crate::inventory_panel::{bag_order, InventoryPanel};
use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Piece, Scene};
use crate::state::GameState;
use crate::template::{self, Cell, Fill, Fills, Placed, ITEM_ROW};
use crate::texts;
use crate::ui::{HEIGHT, WIDTH};
use retro_data::typed_lang::Items;
use retro_protocol::inventory::CarriedItem;
use retro_protocol::ClientMessage as C;
use std::collections::BTreeMap;

/// Depth of the popups of this module (above the menus of [`crate::menu_ui`]).
const DEPTH: i64 = 50;

/// Depth of what sits over the inventory window: the window is drawn at depth 100, and its lower-left panel holds
/// the sheet of the picked item (which must not hide under the window).
const INVENTORY_DEPTH: i64 = 101;

/// The tooltip of an item in the inventory: its offset from the pointer, its box and its text size.
const TIP_OFFSET: f32 = 12.0;
const TIP_PADDING: f32 = 6.0;
const TIP_HEIGHT: f32 = 18.0;
const TIP_CHAR_WIDTH: f32 = 7.2;
const TIP_BACKGROUND: [u8; 4] = [40, 34, 26, 235];

/// How long the "item found" notice stays, in milliseconds.
pub const FOUND_MS: u64 = 4000;

/// How many sets the window holds (one container each).
pub const SET_PLACES: usize = 10;

/// How many rows the set window lists (one for each worn position it shows).
pub const SET_ROWS: usize = 11;

/// Every template this module calls by name (the whole screens and their part molds), checked against the pack by
/// `tests/items_ui.rs`.
pub const MOLDS: [&str; 24] = [
    "UI_ItemViewer",
    "ItemViewer",
    "ItemViewerLite",
    "ItemViewerBigLite",
    "ItemViewerEffects",
    "ItemViewerItem",
    "KamaSymbol",
    "GridInventoryViewer",
    "ListInventoryViewer",
    "ListInventoryViewerItemNoPrice",
    "PlayerWeight",
    "UI_InventorySearch",
    "UI_InventoryGridBackground",
    "UI_InventoryGridHighlight",
    "UI_ExchangeGridBackground",
    "UI_ExchangeGridHighlight",
    "UI_InventoryContainerHighlight",
    "UI_InventoryContainerHighlight_TripleFramerate",
    "UI_ItemFound",
    "UI_CustomSet",
    "UI_CustomSetEdit",
    "UI_CustomSetContainerBackground",
    "UI_CustomSetContainerBorder",
    "UI_CustomSetContainerHighLight",
];

// ---------------------------------------------------------------- the type of each filter button

/// What a filter button of the bag viewers keeps in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Equipment,
    Other,
    Resources,
    Soul,
    Runes,
    Cards,
    Quest,
}

/// The seven filter buttons, in the order of their numbers (`filter0` to `filter6`), with the names the pack gives
/// them. **To be confirmed:** the unnamed seventh button was taken for the quest filter.
pub const FILTER_BUTTONS: [(Group, &str); 7] = [
    (Group::Equipment, "_btnFilterEquipement"),
    (Group::Other, "_btnFilterNonEquipement"),
    (Group::Resources, "_btnFilterRessoureces"),
    (Group::Soul, "_btnFilterSoul"),
    (Group::Runes, "_btnFilterRunes"),
    (Group::Cards, "_btnFilterCards"),
    (Group::Quest, ""),
];

/// The filter group of an item kind (the kind numbers of the items lang): what is worn is equipment; quest items,
/// soul stones, runes and cards are their own; the raw materials (15, 33 to 42, 46 to 71 and the parts of animals,
/// 95 to 111 but the certificate) are resources; the rest is other.
pub fn group_of(kind: u32) -> Group {
    if character::slot_of_kind(kind, |_| true).is_some() {
        return Group::Equipment;
    }
    match kind {
        24 | 80 => Group::Quest,
        83 | 85 => Group::Soul,
        78 => Group::Runes,
        119..=123 => Group::Cards,
        15 | 33..=42 | 46..=71 | 95 | 96 | 98 | 100..=111 => Group::Resources,
        _ => Group::Other,
    }
}

// ---------------------------------------------------------------- tables of the screens

/// The screens of this module that open on their own (the notice and the inline sheet are drawn, not opened).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The item sheet in its window (`UI_ItemViewer`), and its small and tall variants.
    Sheet,
    SheetLite,
    SheetTall,
    /// The search of the bag by name.
    Search,
    /// The bag viewer, in grid or in list.
    Bag,
    BagList,
    /// The custom sets and the editor of one.
    Sets,
    SetEdit,
    /// The notice of a won item.
    Found,
}

/// The tab of the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Effects,
    Characteristics,
    Conditions,
}

/// One screen: its template, the places by key (controls and fill targets) and what it hides.
#[derive(Debug, Clone)]
pub(crate) struct Spec<S = Screen> {
    pub(crate) screen: S,
    pub(crate) template: &'static str,
    pub(crate) parts: Vec<(String, String)>,
    pub(crate) hidden: Vec<String>,
}

pub(crate) fn part(key: &str, selector: &str) -> (String, String) {
    (key.to_owned(), selector.to_owned())
}

/// The parts of an item viewer (the three variants share them), under `prefix` when the viewer is inside another mold.
pub(crate) fn viewer_parts(prefix: &str) -> Vec<(String, String)> {
    let p = |s: &str| format!("{prefix}{s}");
    vec![
        part("tab0", &p("_btnTabEffects")),
        part("tab1", &p("_btnTabCharacteristics")),
        part("tab2", &p("_btnTabConditions")),
        part("action", &p("_btnAction")),
        part("icon", &p("_ldrIcon")),
        part("kind", &p("Label#0")),
        part("name", &p("Label#1")),
        part("level", &p("Label#2")),
        part("list", &p("List#0")),
        part("ethereal", &p("_pbEthereal")),
        part("two_handed", &p("_ldrTwoHanded")),
    ]
}

/// What the viewers hide: the price that only shops fill, the bar of the ethereal items and the two-handed mark.
pub(crate) fn viewer_hidden(prefix: &str) -> Vec<String> {
    ["_pbEthereal", "_ldrTwoHanded", "_txtPriceLabel", "_ldrMoneyIcon", "KamaSymbol#0"]
        .iter()
        .map(|s| format!("{prefix}{s}"))
        .collect()
}

fn specs() -> Vec<Spec> {
    let mut sheet = viewer_parts("ItemViewer#0/");
    sheet.push(part("close", "_btnClose"));
    sheet.push(part("description", "ItemViewer#0/TextArea#0"));
    let mut lite = viewer_parts("");
    lite.push(part("description", "TextArea#0"));
    let mut tall = viewer_parts("");
    tall.push(part("description", "TextArea#0"));
    let bag_common = |quest: &str| {
        let mut v: Vec<(String, String)> = FILTER_BUTTONS
            .iter()
            .enumerate()
            .map(|(n, (_, sel))| part(&format!("filter{n}"), if sel.is_empty() { quest } else { sel }))
            .collect();
        v.push(part("types", "_cbTypes"));
        v.push(part("kamas", "Label#0"));
        v
    };
    // the viewers draw the kama symbol of their own; the screen hides it and draws the mold by name at its place
    let mut grid = bag_common("@18");
    grid.extend([part("grid", "_cgGrid"), part("kama_symbol", "KamaSymbol#1"), part("kama_symbol0", "KamaSymbol#0")]);
    let mut list = bag_common("@13");
    list.extend([part("area", "Rectangle#1"), part("kama_symbol", "KamaSymbol#0")]);
    let mut sets: Vec<(String, String)> =
        (0..SET_PLACES).map(|n| part(&format!("slot{n}"), &format!("_ctr{n}"))).collect();
    // the rows: the icon at the left and the name after it (the second column of labels, wider than the first)
    let icons = ["@33", "@23", "@24", "@19", "@22", "@20", "@21", "@26", "@30", "@28", "@32"];
    let names = ["@81", "@72", "@73", "@71", "@76", "@74", "@75", "@77", "@79", "@78", "@80"];
    let firsts = ["@34", "@14", "@15", "@13", "@18", "@16", "@17", "@25", "@29", "@27", "@31"];
    for n in 0..SET_ROWS {
        sets.push(part(&format!("row_icon{n}"), icons[n]));
        sets.push(part(&format!("row_name{n}"), names[n]));
        sets.push(part(&format!("row_first{n}"), firsts[n]));
    }
    sets.extend([
        part("save", "_btnSave"),
        part("load", "_btnLoad"),
        part("edit", "_btnEdit"),
        part("title", "_lblCustomSet"),
    ]);
    vec![
        Spec { screen: Screen::Sheet, template: "UI_ItemViewer", parts: sheet, hidden: viewer_hidden("ItemViewer#0/") },
        Spec { screen: Screen::SheetLite, template: "ItemViewerLite", parts: lite, hidden: viewer_hidden("") },
        Spec { screen: Screen::SheetTall, template: "ItemViewerBigLite", parts: tall, hidden: viewer_hidden("") },
        Spec {
            screen: Screen::Search,
            template: "UI_InventorySearch",
            parts: vec![
                part("close", "_btnClose"),
                part("close2", "_btnClose2"),
                part("view", "_btnView"),
                part("items", "_lstItems"),
                part("input", "_tiSearch"),
                part("title", "Label#0"),
                part("count", "Label#1"),
            ],
            hidden: vec![],
        },
        Spec {
            screen: Screen::Bag,
            template: "GridInventoryViewer",
            parts: grid,
            hidden: vec!["KamaSymbol#0".to_owned(), "KamaSymbol#1".to_owned()],
        },
        Spec {
            screen: Screen::BagList,
            template: "ListInventoryViewer",
            parts: list,
            hidden: vec!["KamaSymbol#0".to_owned()],
        },
        Spec { screen: Screen::Sets, template: "UI_CustomSet", parts: sets, hidden: vec![] },
        Spec {
            screen: Screen::SetEdit,
            template: "UI_CustomSetEdit",
            parts: vec![
                part("close", "_btnClose"),
                part("save", "_btnSave"),
                part("delete", "@10"),
                part("grid", "_cgGrid"),
                part("input", "TextInput#0"),
                part("title", "@12"),
                part("icon_label", "_lblIcon"),
            ],
            hidden: vec![],
        },
        Spec {
            screen: Screen::Found,
            template: "UI_ItemFound",
            parts: vec![part("icon", "_ldrItem"), part("text", "TextArea#0")],
            hidden: vec![],
        },
    ]
}

// ---------------------------------------------------------------- measured screens

/// A screen measured from its template at an origin: where each part is.
#[derive(Debug, Clone)]
pub struct Place<S = Screen> {
    pub screen: S,
    pub template: &'static str,
    pub origin: (f32, f32),
    placed: Vec<Placed>,
    parts: Vec<(String, String)>,
    hidden: Vec<String>,
}

impl<S: Copy> Place<S> {
    pub(crate) fn measure(rec: &mut Resources, spec: &Spec<S>, origin: (f32, f32)) -> Option<Place<S>> {
        let placed = template::measure(rec, spec.template, origin, &Fills::default())?;
        let parts = spec
            .parts
            .iter()
            .filter_map(|(k, sel)| Some((k.clone(), template::resolve(rec, spec.template, sel)?)))
            .collect();
        let hidden = spec.hidden.iter().filter_map(|sel| template::resolve(rec, spec.template, sel)).collect();
        Some(Place { screen: spec.screen, template: spec.template, origin, placed, parts, hidden })
    }

    /// Path of a part in the template.
    pub fn path(&self, key: &str) -> Option<&str> {
        self.parts.iter().find(|(k, _)| k == key).map(|(_, p)| p.as_str())
    }

    /// Box of a part.
    pub fn rect(&self, key: &str) -> Option<(f32, f32, f32, f32)> {
        let path = self.path(key)?;
        self.placed.iter().find(|p| p.path == path).map(|p| p.rect)
    }

    pub(crate) fn is_hidden(&self, path: &str) -> bool {
        self.hidden.iter().any(|h| path == h || path.starts_with(&format!("{h}/")))
    }

    /// The part under a point, the topmost one; what the screen hides does not answer.
    pub fn part_at(&self, x: f32, y: f32) -> Option<&str> {
        self.placed.iter().rev().filter(|p| p.contains(x, y)).find_map(|p| {
            if self.is_hidden(&p.path) {
                return None;
            }
            self.parts
                .iter()
                .find(|(_, q)| p.path == *q || p.path.starts_with(&format!("{q}/")))
                .map(|(k, _)| k.as_str())
        })
    }

    /// Whether the point is inside the screen's own box (its mold, parts included).
    pub(crate) fn contains(&self, x: f32, y: f32) -> bool {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (px, py, w, h) in self.placed.iter().map(|p| p.rect).filter(|r| r.2 > 0.0 && r.3 > 0.0) {
            (x0, y0, x1, y1) = (x0.min(px), y0.min(py), x1.max(px + w), y1.max(py + h));
        }
        x >= x0 && x < x1 && y >= y0 && y < y1
    }

    pub(crate) fn base_fills(&self) -> Fills {
        let mut f = Fills::default();
        for h in &self.hidden {
            f.set(h, Fill::Hidden);
        }
        f
    }

    pub(crate) fn set(&self, f: &mut Fills, key: &str, fill: Fill) {
        if let Some(p) = self.path(key) {
            f.set(p, fill);
        }
    }
}

/// The origin that centres a screen's measured box on the screen.
pub(crate) fn centred(rec: &mut Resources, template: &str) -> (f32, f32) {
    let placed = template::measure(rec, template, (0.0, 0.0), &Fills::default()).unwrap_or_default();
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y, w, h) in placed.iter().map(|p| p.rect).filter(|r| r.2 > 0.0 && r.3 > 0.0) {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + w), y1.max(y + h));
    }
    if x0 > x1 {
        return (0.0, 0.0);
    }
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    ((w - (x1 - x0)) / 2.0 - x0, ((h - (y1 - y0)) / 2.0).max(0.0) - y0)
}

// ---------------------------------------------------------------- item facts

/// The lines an item's effects read as: `id#value#value#value#text` separated by `,`, the ids and values in
/// hexadecimal; the text of each comes from the effects lang (`#1`, `#2`, `#3` take the values).
pub fn effect_lines(effects: &str, texts_by_id: &BTreeMap<u32, String>) -> Vec<String> {
    effects
        .split(',')
        .filter(|e| !e.is_empty())
        .filter_map(|e| {
            let mut f = e.split('#');
            let id = u32::from_str_radix(f.next()?, 16).ok()?;
            let values: Vec<String> = f
                .take(3)
                .map(|v| match i64::from_str_radix(v, 16) {
                    Ok(0) | Err(_) => String::new(),
                    Ok(n) => n.to_string(),
                })
                .collect();
            let template = texts_by_id.get(&id).cloned().unwrap_or_default();
            let line = texts::effect_text(&template, id, &values);
            let value = |i: usize| values.get(i).map(String::as_str).unwrap_or("");
            Some(line.replace("#2", value(1)).replace("#3", value(2)))
        })
        .collect()
}

/// The name of an item model (the lang's, or the unknown mark).
fn item_name(items: &Items, model: u32) -> String {
    items.items.get(&model).map_or_else(|| texts::unknown_text(model), |m| m.name.clone())
}

/// The items of the bag that a filter keeps, in the order of the bag grid; every item with no filter.
pub fn visible_items(game: &GameState, filter: Option<Group>) -> Vec<&CarriedItem> {
    bag_order(game)
        .into_iter()
        .filter(|i| filter.is_none_or(|g| game.item_kinds.get(&i.model).copied().map(group_of) == Some(g)))
        .collect()
}

// ---------------------------------------------------------------- state: sheet, bag, search, sets, notice

/// The open item sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sheet {
    pub item: u32,
    pub tab: Tab,
}

/// The bag viewer: grid or list, the filter on, the picked item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BagView {
    pub list: bool,
    pub filter: Option<Group>,
    pub picked: Option<u32>,
}

/// The search of the bag by name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Search {
    pub text: String,
    pub focus: bool,
    pub picked: Option<usize>,
}

impl Search {
    /// The items whose name holds the text (any case), the worn ones too, by item number.
    pub fn matches<'g>(&self, game: &'g GameState, items: &Items) -> Vec<&'g CarriedItem> {
        let needle = self.text.to_lowercase();
        game.items
            .values()
            .filter(|i| needle.is_empty() || item_name(items, i.model).to_lowercase().contains(&needle))
            .collect()
    }
}

/// A set of equipment saved by the player: its name, its icon (the model of one of its items) and where each piece
/// goes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedSet {
    pub name: String,
    pub icon: Option<u32>,
    /// `(position, item model)`.
    pub pieces: Vec<(u8, u32)>,
}

/// The editor of one set: the name being typed, the icon picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditSet {
    pub place: usize,
    pub name: String,
    pub icon: Option<u32>,
}

/// The custom sets: ten places, the one picked, the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomSets {
    pub places: Vec<Option<SavedSet>>,
    pub picked: Option<usize>,
    pub edit: Option<EditSet>,
}

impl Default for CustomSets {
    fn default() -> Self {
        CustomSets { places: vec![None; SET_PLACES], picked: None, edit: None }
    }
}

impl CustomSets {
    /// Saves what is worn now in the picked place (or the first free one), with the default name when it is new.
    /// Returns the place used, or `None` when every place is taken and none is picked.
    pub fn save_worn(&mut self, game: &GameState) -> Option<usize> {
        let place = self.picked.or_else(|| self.places.iter().position(Option::is_none))?;
        let mut pieces: Vec<(u8, u32)> = game.items.values().filter_map(|i| Some((i.position?, i.model))).collect();
        pieces.sort_unstable();
        let old = self.places[place].take();
        self.places[place] = Some(SavedSet {
            name: old.as_ref().map_or_else(|| texts::custom_set_default_name(place + 1), |s| s.name.clone()),
            icon: old
                .and_then(|s| s.icon)
                .filter(|m| pieces.iter().any(|(_, x)| x == m))
                .or(pieces.first().map(|p| p.1)),
            pieces,
        });
        self.picked = Some(place);
        Some(place)
    }

    /// The requests that wear the picked set: each piece that is not worn yet is taken from the bag to its position.
    pub fn load_picked(&self, game: &GameState) -> Vec<C> {
        let Some(set) = self.picked.and_then(|p| self.places.get(p)).and_then(Option::as_ref) else {
            return Vec::new();
        };
        let mut taken: Vec<u32> = Vec::new();
        let mut out = Vec::new();
        for (position, model) in &set.pieces {
            if game.items.values().any(|i| i.position == Some(*position) && i.model == *model) {
                continue;
            }
            let found =
                game.items.values().find(|i| i.position.is_none() && i.model == *model && !taken.contains(&i.id));
            if let Some(i) = found {
                taken.push(i.id);
                out.push(C::MoveItem { id: i.id, position: i32::from(*position), quantity: None });
            }
        }
        out
    }

    /// Erases the set in a place.
    pub fn delete(&mut self, place: usize) -> bool {
        let there = self.places.get(place).is_some_and(Option::is_some);
        if there {
            self.places[place] = None;
            if self.picked == Some(place) {
                self.picked = None;
            }
        }
        there
    }

    /// Opens the editor on the picked set.
    pub fn open_edit(&mut self) -> bool {
        let Some((place, set)) = self.picked.and_then(|p| Some((p, self.places.get(p)?.as_ref()?))) else {
            return false;
        };
        self.edit = Some(EditSet { place, name: set.name.clone(), icon: set.icon });
        true
    }

    /// Keeps what the editor holds in the set.
    pub fn commit_edit(&mut self) -> bool {
        let Some(e) = self.edit.take() else { return false };
        match self.places.get_mut(e.place).and_then(Option::as_mut) {
            Some(set) => {
                if !e.name.trim().is_empty() {
                    set.name = e.name.trim().to_owned();
                }
                set.icon = e.icon;
                true
            }
            None => false,
        }
    }
}

/// A won item shown for a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub model: u32,
    pub quantity: u32,
    pub at_ms: u64,
}

/// What the draw needs besides the game: the clock, the exchange window (it changes the slot art of the bag viewer) and
/// the inventory window with the item picked in it (it gets the sheet inline).
#[derive(Debug, Clone, Copy, Default)]
pub struct Context {
    pub now_ms: u64,
    pub exchange: bool,
    /// The origin of the inventory window, when it is open, and the item picked in it.
    pub inventory: Option<((f32, f32), Option<u32>)>,
    /// Where the pointer is: the name of the item under it in the inventory window gets a tooltip.
    pub pointer: Option<(f32, f32)>,
}

/// The screens of this module, measured, with their state.
#[derive(Debug, Clone, Default)]
pub struct ItemsUi {
    pub sheet: Sheet,
    pub bag: BagView,
    pub search: Search,
    pub sets: CustomSets,
    pub found: Option<Found>,
    /// The size the open sheet is drawn in.
    sheet_screen: Option<Screen>,
    open: Vec<Screen>,
    places: Vec<Place>,
    items: Items,
    effect_texts: BTreeMap<u32, String>,
}

impl ItemsUi {
    /// Measures the screens in the pack. A screen the pack lacks is just not drawn.
    pub fn from_pack(rec: &mut Resources) -> Self {
        let specs = specs();
        let mut places = Vec::new();
        for spec in &specs {
            let origin = match spec.screen {
                // the bag viewer sits at the right edge, the notice at the top
                Screen::Bag | Screen::BagList => (WIDTH as f32 - 232.0, 30.0),
                Screen::Found => ((WIDTH as f32 - 215.0) / 2.0, 36.0),
                _ => centred(rec, spec.template),
            };
            if let Some(p) = Place::measure(rec, spec, origin) {
                places.push(p);
            }
        }
        ItemsUi {
            places,
            items: rec.lang.items.clone(),
            effect_texts: rec.lang.effect_texts.clone(),
            sets: CustomSets::default(),
            ..ItemsUi::default()
        }
    }

    pub fn place(&self, screen: Screen) -> Option<&Place> {
        self.places.iter().find(|p| p.screen == screen)
    }

    pub fn is_open(&self, screen: Screen) -> bool {
        self.open.contains(&screen)
    }

    pub fn any_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// Opens a screen on top (a screen the pack has no mold for does not open); the sheets are opened by
    /// [`Self::open_sheet`].
    pub fn open(&mut self, screen: Screen) {
        if screen == Screen::Found || self.place(screen).is_none() {
            return;
        }
        match screen {
            Screen::Search => self.search = Search { focus: true, ..Search::default() },
            Screen::Sets => self.sets.edit = None,
            _ => {}
        }
        self.close(screen);
        self.open.push(screen);
    }

    pub fn close(&mut self, screen: Screen) {
        self.open.retain(|s| *s != screen);
        if screen == Screen::Sets {
            self.close(Screen::SetEdit);
        }
    }

    pub fn toggle(&mut self, screen: Screen) {
        if self.is_open(screen) {
            self.close(screen);
        } else {
            self.open(screen);
        }
    }

    /// Opens the sheet of an item in the window variant `size` (`Sheet`, `SheetLite` or `SheetTall`).
    pub fn open_sheet(&mut self, item: u32, size: Screen) {
        if !matches!(size, Screen::Sheet | Screen::SheetLite | Screen::SheetTall) {
            return;
        }
        for s in [Screen::Sheet, Screen::SheetLite, Screen::SheetTall] {
            self.close(s);
        }
        self.sheet = Sheet { item, tab: Tab::Effects };
        self.sheet_screen = Some(size);
        self.open(size);
    }

    /// A won item: the notice shows for [`FOUND_MS`].
    pub fn item_won(&mut self, model: u32, quantity: u32, at_ms: u64) {
        self.found = Some(Found { model, quantity, at_ms });
    }

    /// Takes what the server said about the bag: a new item shows the notice.
    pub fn message(&mut self, message: &retro_protocol::ServerMessage, at_ms: u64) {
        if let retro_protocol::ServerMessage::ItemsAdded(items) = message {
            if let Some(i) = items.first() {
                self.item_won(i.model, i.quantity, at_ms);
            }
        }
    }

    /// Whether the keys go to the search field now.
    pub fn wants_keys(&self) -> bool {
        (self.is_open(Screen::Search) && self.search.focus)
            || (self.is_open(Screen::SetEdit) && self.sets.edit.is_some())
    }

    pub fn type_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        if self.is_open(Screen::SetEdit) {
            if let Some(e) = self.sets.edit.as_mut().filter(|e| e.name.chars().count() < 30) {
                e.name.push(c);
            }
        } else if self.search.text.chars().count() < 40 {
            self.search.text.push(c);
            self.search.picked = None;
        }
    }

    pub fn backspace(&mut self) {
        if self.is_open(Screen::SetEdit) {
            if let Some(e) = self.sets.edit.as_mut() {
                e.name.pop();
            }
        } else {
            self.search.text.pop();
            self.search.picked = None;
        }
    }

    // ------------------------------------------------------------ drawing

    fn icon(&self, rec: &mut Resources, model: u32, side: f32) -> Vec<Piece> {
        crate::windows::item_icon(rec, model, side).into_iter().collect()
    }

    /// The fills of an item viewer (any variant) for the item `id` on `tab`.
    fn sheet_fills(&self, place: &Place, rec: &mut Resources, game: &GameState, id: u32, tab: Tab) -> Fills {
        let mut f = place.base_fills();
        let item = game.items.get(&id);
        let model = item.map(|i| i.model);
        let name = model.map_or_else(|| texts::PICK_AN_ITEM.to_owned(), |m| item_name(&self.items, m));
        place.set(&mut f, "name", Fill::Text(name));
        if let Some(m) = model {
            let lang = self.items.items.get(&m);
            let kind = lang.and_then(|l| self.items.kinds.get(&l.kind)).cloned().unwrap_or_default();
            place.set(&mut f, "kind", Fill::Text(kind));
            place.set(&mut f, "level", Fill::Text(lang.map_or_else(String::new, |l| texts::level(l.level))));
            place.set(&mut f, "description", Fill::Text(lang.map(|l| l.description.clone()).unwrap_or_default()));
            let side = place.rect("icon").map_or(60.0, |r| r.2.min(r.3));
            place.set(&mut f, "icon", Fill::Pieces(self.icon(rec, m, side)));
        }
        let action = InventoryPanel::build(game, &self.items).find(id).map(|i| i.action);
        let label = match action {
            Some(ItemAction::Wear(_)) => texts::ITEM_WEAR,
            Some(ItemAction::TakeOff) => texts::ITEM_TAKE_OFF,
            _ => texts::ITEM_USE,
        };
        place.set(&mut f, "action", Fill::Text(label.to_owned()));
        for (n, t) in [Tab::Effects, Tab::Characteristics, Tab::Conditions].into_iter().enumerate() {
            place.set(&mut f, &format!("tab{n}"), if t == tab { Fill::Pressed } else { Fill::Released });
        }
        // the list is drawn by its own molds below (the effects panel and its rows)
        place.set(&mut f, "list", Fill::Hidden);
        f
    }

    /// The lines of the picked tab: the effects, the kind and level, or the conditions.
    fn sheet_lines(&self, game: &GameState, id: u32, tab: Tab) -> Vec<String> {
        let Some(item) = game.items.get(&id) else { return Vec::new() };
        match tab {
            Tab::Effects => effect_lines(&item.effects, &self.effect_texts),
            Tab::Characteristics => {
                let lang = self.items.items.get(&item.model);
                let kind = lang.and_then(|l| self.items.kinds.get(&l.kind)).cloned().unwrap_or_default();
                let mut v = vec![texts::item_kind_row(&kind)];
                if let Some(l) = lang {
                    v.push(texts::level(l.level));
                }
                if item.quantity > 1 {
                    v.push(format!("x{}", item.quantity));
                }
                v
            }
            Tab::Conditions => vec![texts::NO_CONDITIONS.to_owned()],
        }
    }

    /// Draws the sheet in `place` and, over the room of its list, the part molds: the effects panel on the first tab, the
    /// rows of the others.
    fn draw_sheet(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place, depth: i64) {
        let fills = self.sheet_fills(place, rec, game, self.sheet.item, self.sheet.tab);
        template::draw(c, rec, place.template, place.origin, &fills, depth);
        self.draw_sheet_list(c, rec, game, place, self.sheet, depth + 1);
    }

    fn draw_sheet_list(
        &self,
        c: &mut Scene,
        rec: &mut Resources,
        game: &GameState,
        place: &Place,
        Sheet { item: id, tab }: Sheet,
        depth: i64,
    ) {
        let Some(r) = place.rect("list") else { return };
        let lines = self.sheet_lines(game, id, tab);
        if tab == Tab::Effects {
            let mut f = Fills::default();
            if let Some(p) = template::resolve(rec, "ItemViewerEffects", "List#0") {
                f.set(&p, Fill::Lines { lines, selected: None });
            }
            template::draw(c, rec, "ItemViewerEffects", (r.0, r.1), &f, depth);
            return;
        }
        for (i, line) in lines.into_iter().enumerate() {
            let mut f = Fills::default();
            for hidden in ["_btn", "_ldr"] {
                if let Some(p) = template::resolve(rec, "ItemViewerItem", hidden) {
                    f.set(&p, Fill::Hidden);
                }
            }
            if let Some(p) = template::resolve(rec, "ItemViewerItem", "_lbl") {
                f.set(&p, Fill::Text(line));
            }
            template::draw(c, rec, "ItemViewerItem", (r.0 + 4.0, r.1 + 2.0 + i as f32 * 16.0), &f, depth);
        }
    }

    /// The cells of the bag grid for the filter and the item picked.
    fn bag_cells(&self, rec: &mut Resources, game: &GameState, side: f32) -> Vec<Cell> {
        visible_items(game, self.bag.filter)
            .into_iter()
            .map(|i| Cell {
                pieces: self.icon(rec, i.model, side),
                label: if i.quantity > 1 { i.quantity.to_string() } else { String::new() },
                selected: self.bag.picked == Some(i.id),
            })
            .collect()
    }

    fn draw_bag(
        &self,
        c: &mut Scene,
        rec: &mut Resources,
        game: &GameState,
        screen: Screen,
        exchange: bool,
        depth: i64,
    ) {
        let Some(place) = self.place(screen) else { return };
        let panel = InventoryPanel::build(game, &self.items);
        let kamas = game.stats.as_ref().and_then(|s| s.kamas()).unwrap_or_default();
        let (back, high) = if exchange {
            ("UI_ExchangeGridBackground", "UI_ExchangeGridHighlight")
        } else {
            ("UI_InventoryGridBackground", "UI_InventoryGridHighlight")
        };
        let items = visible_items(game, self.bag.filter);
        let mut f = place.base_fills();
        for (n, (group, _)) in FILTER_BUTTONS.iter().enumerate() {
            let fill = if self.bag.filter == Some(*group) { Fill::Pressed } else { Fill::Released };
            place.set(&mut f, &format!("filter{n}"), fill);
        }
        place.set(&mut f, "kamas", Fill::Text(kamas.to_string()));
        if screen == Screen::Bag {
            let g = place.rect("grid").unwrap_or_default();
            let columns = template::grid_columns(g.2, g.3).max(1) as usize;
            let side = g.2 / columns as f32;
            place.set(&mut f, "grid", Fill::Cells(self.bag_cells(rec, game, side - 6.0)));
            template::draw(c, rec, place.template, place.origin, &f, depth);
            // the slot art: the background under every cell of the list, the highlight over the picked one
            for (i, item) in items.iter().enumerate() {
                let at = (g.0 + (i % columns) as f32 * side, g.1 + (i / columns) as f32 * side);
                template::draw(c, rec, back, at, &Fills::default(), depth - 1);
                if self.bag.picked == Some(item.id) {
                    template::draw(c, rec, high, at, &Fills::default(), depth + 2);
                }
            }
        } else {
            template::draw(c, rec, place.template, place.origin, &f, depth);
            let (x, y, _, h) = place.rect("area").unwrap_or_default();
            for (i, item) in items.iter().enumerate() {
                let at_y = y + i as f32 * ITEM_ROW;
                if at_y + ITEM_ROW > y + h {
                    break;
                }
                let mut r = Fills::default();
                if let Some(p) = template::resolve(rec, "ListInventoryViewerItemNoPrice", "_ldrIcon") {
                    r.set(&p, Fill::Pieces(self.icon(rec, item.model, 14.0)));
                }
                if let Some(p) = template::resolve(rec, "ListInventoryViewerItemNoPrice", "Label#0") {
                    let text = texts::item_row(&item_name(&self.items, item.model), item.quantity, false);
                    r.set(&p, Fill::Text(text));
                    if self.bag.picked == Some(item.id) {
                        r.set(&p, Fill::Selected);
                    }
                }
                template::draw(c, rec, "ListInventoryViewerItemNoPrice", (x + 2.0, at_y), &r, depth + 1);
            }
        }
        if let Some(r) = place.rect("kama_symbol") {
            template::draw(c, rec, "KamaSymbol", (r.0, r.1), &Fills::default(), depth + 1);
        }
        // the weight bar under the viewer's list
        let mut w = Fills::default();
        if let Some(p) = template::resolve(rec, "PlayerWeight", "ProgressBar#0") {
            w.set(&p, Fill::Gauge(panel.load()));
        }
        let below = if screen == Screen::Bag { 278.0 } else { 232.0 };
        template::draw(c, rec, "PlayerWeight", (place.origin.0 + 2.0, place.origin.1 + below), &w, depth + 1);
    }

    fn draw_search(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place, depth: i64) {
        let matches = self.search.matches(game, &self.items);
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::ITEM_SEARCH_TITLE.to_owned()));
        place.set(&mut f, "count", Fill::Text(texts::item_search_count(matches.len())));
        place.set(&mut f, "input", Fill::Text(self.search.text.clone()));
        if self.search.focus {
            place.set(&mut f, "input", Fill::Focused);
        }
        let lines = matches
            .iter()
            .map(|i| texts::item_row(&item_name(&self.items, i.model), i.quantity, i.position.is_some()))
            .collect();
        place.set(&mut f, "items", Fill::Lines { lines, selected: self.search.picked });
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_sets(&self, c: &mut Scene, rec: &mut Resources, place: &Place, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::CUSTOM_SET_TITLE.to_owned()));
        let picked = self.sets.picked.and_then(|p| self.sets.places.get(p)).and_then(Option::as_ref);
        for n in 0..SET_ROWS {
            place.set(&mut f, &format!("row_first{n}"), Fill::Hidden);
            let piece = picked.and_then(|s| s.pieces.get(n));
            match piece {
                Some((_, model)) => {
                    place.set(&mut f, &format!("row_name{n}"), Fill::Text(item_name(&self.items, *model)));
                    place.set(&mut f, &format!("row_icon{n}"), Fill::Pieces(self.icon(rec, *model, 14.0)));
                }
                None => {
                    place.set(&mut f, &format!("row_name{n}"), Fill::Hidden);
                    place.set(&mut f, &format!("row_icon{n}"), Fill::Hidden);
                }
            }
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
        // the containers: the art under, the icon of the set, the border over, the highlight on the picked one
        for n in 0..SET_PLACES {
            let Some(r) = place.rect(&format!("slot{n}")) else { continue };
            template::draw(c, rec, "UI_CustomSetContainerBackground", (r.0, r.1), &Fills::default(), depth + 1);
            if let Some(model) = self.sets.places[n].as_ref().and_then(|s| s.icon) {
                for p in self.icon(rec, model, 20.0) {
                    c.push(
                        crate::scene::DrawOrder { layer: crate::scene::layer::UI, depth: depth + 2 },
                        crate::scene::Drawing::Piece(Piece { x: p.x + r.0 + r.2 / 2.0, y: p.y + r.1 + 12.5, ..p }),
                    );
                }
            }
            template::draw(c, rec, "UI_CustomSetContainerBorder", (r.0, r.1), &Fills::default(), depth + 3);
            if self.sets.picked == Some(n) {
                template::draw(c, rec, "UI_CustomSetContainerHighLight", (r.0, r.1), &Fills::default(), depth + 4);
            }
        }
    }

    fn draw_set_edit(&self, c: &mut Scene, rec: &mut Resources, place: &Place, depth: i64) {
        let Some(e) = &self.sets.edit else { return };
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::CUSTOM_SET_EDIT_TITLE.to_owned()));
        place.set(&mut f, "icon_label", Fill::Text(texts::CUSTOM_SET_ICON.to_owned()));
        place.set(&mut f, "input", Fill::Text(e.name.clone()));
        place.set(&mut f, "input", Fill::Focused);
        let set = self.sets.places.get(e.place).and_then(Option::as_ref);
        let cells = set
            .map(|s| s.pieces.iter().map(|(_, m)| *m).collect::<Vec<u32>>())
            .unwrap_or_default()
            .into_iter()
            .map(|m| Cell { pieces: self.icon(rec, m, 28.0), label: String::new(), selected: e.icon == Some(m) })
            .collect();
        place.set(&mut f, "grid", Fill::Cells(cells));
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_found(&self, c: &mut Scene, rec: &mut Resources, place: &Place, found: Found, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "icon", Fill::Pieces(self.icon(rec, found.model, 40.0)));
        let name = item_name(&self.items, found.model);
        place.set(&mut f, "text", Fill::Text(texts::item_found(&name, found.quantity)));
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    /// Draws the open screens, the sheet inline in the inventory window and the notice.
    pub fn draw(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, ctx: Context) {
        if let Some((window, picked)) = ctx.inventory {
            self.draw_inline(c, rec, game, window, picked);
        }
        if let (Some((window, _)), Some(pointer)) = (ctx.inventory, ctx.pointer) {
            draw_item_tip(c, rec, game, window, pointer);
        }
        for (i, screen) in self.open.iter().enumerate() {
            let Some(place) = self.place(*screen) else { continue };
            let depth = DEPTH + i as i64 * 6;
            match screen {
                Screen::Sheet | Screen::SheetLite | Screen::SheetTall => self.draw_sheet(c, rec, game, place, depth),
                Screen::Search => self.draw_search(c, rec, game, place, depth),
                Screen::Bag | Screen::BagList => self.draw_bag(c, rec, game, *screen, ctx.exchange, depth),
                Screen::Sets => self.draw_sets(c, rec, place, depth),
                Screen::SetEdit => self.draw_set_edit(c, rec, place, depth),
                Screen::Found => {}
            }
        }
        if let (Some(found), Some(place)) = (self.found, self.place(Screen::Found)) {
            if ctx.now_ms.saturating_sub(found.at_ms) < FOUND_MS {
                self.draw_found(c, rec, place, found, DEPTH + 40);
            }
        }
        // the highlight of the slot where the picked bag item goes, over the inventory window
        if let Some((window, Some(picked))) = ctx.inventory {
            self.draw_target_slot(c, rec, game, window, picked);
        }
    }

    /// The viewer of the inventory window: its own mold at the place of the nested viewer, filled with the picked item.
    fn draw_inline(
        &self,
        c: &mut Scene,
        rec: &mut Resources,
        game: &GameState,
        window: (f32, f32),
        picked: Option<u32>,
    ) {
        let Some(id) = picked.filter(|id| game.items.contains_key(id)) else { return };
        let Some(origin) = nested_origin(rec, "UI_Inventory", "ItemViewer#0", window) else { return };
        let spec = Spec {
            screen: Screen::Sheet,
            template: "ItemViewer",
            parts: {
                let mut v = viewer_parts("");
                v.push(part("description", "TextArea#0"));
                v
            },
            hidden: viewer_hidden(""),
        };
        let Some(place) = Place::measure(rec, &spec, origin) else { return };
        let fills = self.sheet_fills(&place, rec, game, id, self.sheet.tab);
        template::draw(c, rec, "ItemViewer", origin, &fills, INVENTORY_DEPTH);
        self.draw_sheet_list(c, rec, game, &place, Sheet { item: id, tab: self.sheet.tab }, INVENTORY_DEPTH + 1);
    }

    /// The container art over the worn slot the picked bag item would take: the plain highlight for a free slot, the
    /// quick one (the item there is swapped) for an occupied slot.
    fn draw_target_slot(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, window: (f32, f32), picked: u32) {
        let Some(item) = game.items.get(&picked).filter(|i| i.position.is_none()) else { return };
        let ItemAction::Wear(position) = character::item_action(game, item) else { return };
        let Some(path) = template::resolve(rec, "UI_Inventory", &format!("_ctr{position}")) else { return };
        let Some(r) = template::measure(rec, "UI_Inventory", window, &Fills::default())
            .and_then(|v| v.into_iter().find(|p| p.path == path))
            .map(|p| p.rect)
        else {
            return;
        };
        let taken = game.items.values().any(|i| i.position == Some(position));
        let mold =
            if taken { "UI_InventoryContainerHighlight_TripleFramerate" } else { "UI_InventoryContainerHighlight" };
        template::draw(c, rec, mold, (r.0, r.1), &Fills::default(), INVENTORY_DEPTH + 2);
    }

    // ------------------------------------------------------------ clicks

    fn screen_at(&self, x: f32, y: f32) -> Option<(Screen, String)> {
        for screen in self.open.iter().rev() {
            let Some(place) = self.place(*screen) else { continue };
            if let Some(key) = place.part_at(x, y) {
                return Some((*screen, key.to_owned()));
            }
            // an open popup takes every click inside its box
            if place.contains(x, y) {
                return Some((*screen, String::new()));
            }
        }
        None
    }

    /// Whether a click at the point lands on one of the open screens.
    pub fn takes_click(&self, x: f32, y: f32) -> bool {
        self.screen_at(x, y).is_some()
    }

    /// A click: the part under it answers; the requests it makes for the server come back.
    pub fn click(&mut self, x: f32, y: f32, game: &GameState) -> Vec<C> {
        let Some((screen, key)) = self.screen_at(x, y) else { return Vec::new() };
        let place = self.place(screen).cloned();
        let row_of = |part: &str, p: Option<&Place>| {
            let r = p?.rect(part)?;
            (y >= r.1 && y < r.1 + r.3).then(|| ((y - r.1) / ITEM_ROW) as usize)
        };
        match (screen, key.as_str()) {
            (Screen::Sheet | Screen::SheetLite | Screen::SheetTall, "close") => self.close(screen),
            (Screen::Sheet | Screen::SheetLite | Screen::SheetTall, k) if k.starts_with("tab") => {
                self.sheet.tab = match k {
                    "tab1" => Tab::Characteristics,
                    "tab2" => Tab::Conditions,
                    _ => Tab::Effects,
                };
            }
            (Screen::Sheet | Screen::SheetLite | Screen::SheetTall, "action") => {
                let m = InventoryPanel::build(game, &self.items).activate(self.sheet.item);
                self.close(screen);
                return m.into_iter().collect();
            }
            (Screen::Search, "close" | "close2") => self.close(Screen::Search),
            (Screen::Search, "input") => self.search.focus = true,
            (Screen::Search, "items") => {
                let n = self.search.matches(game, &self.items).len();
                self.search.picked = row_of("items", place.as_ref()).filter(|r| *r < n);
            }
            (Screen::Search, "view") => {
                let id = self.search.picked.and_then(|r| self.search.matches(game, &self.items).get(r).map(|i| i.id));
                if let Some(id) = id {
                    self.open_sheet(id, Screen::SheetLite);
                }
            }
            (Screen::Bag | Screen::BagList, k) if k.starts_with("filter") => {
                let n: usize = k[6..].parse().unwrap_or(usize::MAX);
                if let Some((group, _)) = FILTER_BUTTONS.get(n) {
                    self.bag.filter = if self.bag.filter == Some(*group) { None } else { Some(*group) };
                    self.bag.picked = None;
                }
            }
            (Screen::Bag, "grid") => {
                let r = place.as_ref().and_then(|p| p.rect("grid")).unwrap_or_default();
                let cell = template::grid_cell(r.2, r.3, x - r.0, y - r.1);
                return self.bag_pick(visible_items(game, self.bag.filter).get(cell).map(|i| i.id), game);
            }
            (Screen::BagList, "area") => {
                let items = visible_items(game, self.bag.filter);
                let row = row_of("area", place.as_ref());
                return self.bag_pick(row.and_then(|r| items.get(r)).map(|i| i.id), game);
            }
            (Screen::Sets, k) if k.starts_with("slot") => {
                let n: usize = k[4..].parse().unwrap_or(usize::MAX);
                self.sets.picked = (n < SET_PLACES).then_some(n);
            }
            (Screen::Sets, "save") => {
                self.sets.save_worn(game);
            }
            (Screen::Sets, "load") => return self.sets.load_picked(game),
            (Screen::Sets, "edit") => {
                if self.sets.open_edit() {
                    self.open(Screen::SetEdit);
                }
            }
            (Screen::SetEdit, "close") => {
                self.sets.edit = None;
                self.close(Screen::SetEdit);
            }
            (Screen::SetEdit, "save") => {
                self.sets.commit_edit();
                self.close(Screen::SetEdit);
            }
            (Screen::SetEdit, "delete") => {
                if let Some(e) = self.sets.edit.take() {
                    self.sets.delete(e.place);
                }
                self.close(Screen::SetEdit);
            }
            (Screen::SetEdit, "grid") => {
                let r = place.as_ref().and_then(|p| p.rect("grid")).unwrap_or_default();
                let cell = template::grid_cell(r.2, r.3, x - r.0, y - r.1);
                if let Some(e) = self.sets.edit.as_mut() {
                    let model = self
                        .sets
                        .places
                        .get(e.place)
                        .and_then(Option::as_ref)
                        .and_then(|s| s.pieces.get(cell))
                        .map(|p| p.1);
                    if model.is_some() {
                        e.icon = model;
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }

    /// The first click on an item of the bag viewer picks it; the second one on it wears it or uses it.
    fn bag_pick(&mut self, id: Option<u32>, game: &GameState) -> Vec<C> {
        let Some(id) = id else {
            self.bag.picked = None;
            return Vec::new();
        };
        if self.bag.picked != Some(id) {
            self.bag.picked = Some(id);
            return Vec::new();
        }
        self.bag.picked = None;
        InventoryPanel::build(game, &self.items).activate(id).into_iter().collect()
    }
}

/// Where a template nested in another one starts, when the other is drawn at `window`.
/// The item under the pointer in the inventory window: a cell of the bag grid, or a worn slot.
fn item_under(rec: &mut Resources, game: &GameState, window: (f32, f32), pointer: (f32, f32)) -> Option<u32> {
    let placed = template::measure(rec, "UI_Inventory", window, &Fills::default())?;
    let rect_of = |rec: &mut Resources, selector: &str| {
        let path = template::resolve(rec, "UI_Inventory", selector)?;
        placed.iter().find(|p| p.path == path).map(|p| p.rect)
    };
    let inside = |r: (f32, f32, f32, f32)| {
        pointer.0 >= r.0 && pointer.0 < r.0 + r.2 && pointer.1 >= r.1 && pointer.1 < r.1 + r.3
    };
    let grid = rect_of(rec, "_cgGrid")?;
    if inside(grid) {
        let cell = template::grid_cell(grid.2, grid.3, pointer.0 - grid.0, pointer.1 - grid.1);
        return bag_order(game).get(cell).map(|i| i.id);
    }
    for position in 0..=retro_protocol::inventory::slot::LAST_WORN {
        let Some(r) = rect_of(rec, &format!("_ctr{position}")) else { continue };
        if inside(r) {
            return game.items.values().find(|i| i.position == Some(position)).map(|i| i.id);
        }
    }
    None
}

/// The tooltip of the item under the pointer in the inventory window: its name and level, by the pointer.
fn draw_item_tip(c: &mut Scene, rec: &mut Resources, game: &GameState, window: (f32, f32), pointer: (f32, f32)) {
    let Some(item) = item_under(rec, game, window, pointer).and_then(|id| game.items.get(&id)) else { return };
    let Some(model) = rec.lang.items.items.get(&item.model) else { return };
    let text = texts::item_tip(&model.name, model.level);
    let width = text.chars().count() as f32 * TIP_CHAR_WIDTH + 2.0 * TIP_PADDING;
    // beside the pointer, on the left of it when the right side has no room
    let x = if pointer.0 + TIP_OFFSET + width > WIDTH as f32 {
        pointer.0 - TIP_OFFSET - width
    } else {
        pointer.0 + TIP_OFFSET
    };
    let y = pointer.1 + TIP_OFFSET;
    let depth = INVENTORY_DEPTH + 3;
    let order = DrawOrder { layer: layer::UI, depth };
    c.push(order, Drawing::Rect { x, y, width, height: TIP_HEIGHT, color: TIP_BACKGROUND });
    c.push(
        order,
        Drawing::Label {
            rect: (x + TIP_PADDING, y, width - 2.0 * TIP_PADDING, TIP_HEIGHT),
            text,
            color: [255, 255, 255, 255],
            align: 0,
            face: String::new(),
            size: 11,
        },
    );
}

fn nested_origin(rec: &mut Resources, outer: &str, selector: &str, window: (f32, f32)) -> Option<(f32, f32)> {
    let t = rec.template(outer)?;
    let path = template::resolve(rec, outer, selector)?;
    let c = t.components.iter().find(|c| template::segment(c) == path)?;
    Some((window.0 + c.x as f32, window.1 + c.y as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_lines_read_hex_ids_and_values() {
        let mut t = BTreeMap::new();
        t.insert(0x7c, "#1{~1~2 a #2} Vitalidade".to_owned());
        t.insert(0x6e, "+#1 PA".to_owned());
        let v = effect_lines("7c#a#14#0#0d0+10,6e#1#0#0#0d0+1,zz#1", &t);
        assert_eq!(v, vec!["10 a 20 Vitalidade".to_owned(), "+1 PA".to_owned()]);
    }

    #[test]
    fn the_kinds_fall_in_the_filter_groups() {
        assert_eq!(group_of(1), Group::Equipment);
        assert_eq!(group_of(6), Group::Equipment);
        assert_eq!(group_of(15), Group::Resources);
        assert_eq!(group_of(38), Group::Resources);
        assert_eq!(group_of(83), Group::Soul);
        assert_eq!(group_of(78), Group::Runes);
        assert_eq!(group_of(120), Group::Cards);
        assert_eq!(group_of(24), Group::Quest);
        assert_eq!(group_of(12), Group::Other);
    }

    fn set_game() -> GameState {
        let mut g = GameState::new(1);
        let it = |id, model, position| CarriedItem { id, model, quantity: 1, position, effects: String::new() };
        for i in [it(1, 100, Some(1)), it(2, 200, Some(6)), it(3, 100, None), it(4, 300, None)] {
            g.items.insert(i.id, i);
        }
        g
    }

    #[test]
    fn a_set_saves_what_is_worn_loads_it_back_and_is_erased() {
        let mut g = set_game();
        let mut s = CustomSets::default();
        assert_eq!(s.save_worn(&g), Some(0));
        assert_eq!(s.places[0].as_ref().unwrap().pieces, vec![(1, 100), (6, 200)]);
        // take the weapon off: loading wears the other one of the same model back
        g.items.get_mut(&1).unwrap().position = None;
        let load = s.load_picked(&g);
        assert_eq!(load, vec![C::MoveItem { id: 1, position: 1, quantity: None }]);
        assert!(s.delete(0) && s.places[0].is_none() && s.picked.is_none());
        assert!(!s.delete(0));
    }

    #[test]
    fn a_full_page_of_sets_refuses_a_new_one() {
        let g = set_game();
        let mut s = CustomSets { places: vec![Some(SavedSet::default()); SET_PLACES], ..CustomSets::default() };
        assert_eq!(s.save_worn(&g), None);
        s.picked = Some(3);
        assert_eq!(s.save_worn(&g), Some(3));
    }
}
