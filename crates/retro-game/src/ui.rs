//! Functional UI (C17 and the minimum of C18): login with account and password, server choice, character list,
//! creation and selection, and the game on the map with chat, stats and spell bar. It is a windowless state machine:
//! it receives clicks, keys and server messages, and returns what the shell must do. Specification:
//! `ESPECIFICACOES/14-interface-minima.md`.
//!
//! With the data pack, each screen is **drawn from the pack**: its template (`leiaute-1`), the program art (skins,
//! icons, static pieces) and the style table, through [`crate::template`]; which component plays each role is the data
//! table [`crate::ui_roles`] (`ESPECIFICACOES/16-interface-do-pacote.md`). Without the pack (or without a template),
//! the **reserve** draws plain panels with the embedded font — only for tests and for running without data. Every text
//! shown to the player comes from [`crate::texts`].

use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Scene};
use crate::state::{GameState, Output};
use crate::template::{self, Fill, Fills};
use crate::texts;
use crate::ui_roles::{self, ScreenTemplate};
use retro_protocol::ids::{BreedId, CharacterId, Color, Gender, ServerId, Ticket};
use retro_protocol::server::{CharacterSummary, ServerStatus};
use retro_protocol::{cipher, ClientMessage as C, ServerMessage as S};

/// Original client screen size, in pixels; the map takes the top part (742 × 432).
pub const WIDTH: u32 = 742;
pub const HEIGHT: u32 = 556;
pub const MAP_HEIGHT: f32 = 432.0;
/// Left edge of the map name line in a fight: past the row of map controls at the top left.
const MAP_NAME_X: f32 = 150.0;
/// Depth of the parts of the game bar that sit over the chat mold (the chat is drawn at depth 2).
const BAR_OVER_CHAT_DEPTH: i64 = 3;

/// Template name of each screen in the pack. **To be checked** against the 295 real templates.
pub const LOGIN_TEMPLATE: &str = "Login";
pub const SERVERS_TEMPLATE: &str = "ServerList";
pub const CHARACTERS_TEMPLATE: &str = "ChooseCharacter";
pub const CREATION_TEMPLATE: &str = "CreateCharacter";

/// State of a server that is up (the protocol's `state` value).
const ONLINE: u8 = 1;
/// Two clicks on the same server card this close (in milliseconds) are a double click.
pub const DOUBLE_CLICK_MS: u64 = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Input,
    Servers,
    Characters,
    Creation,
    /// The login asks for a nickname (first connection of the account).
    Nickname,
    /// Waiting in the login queue.
    Queue,
    Game,
}

/// What the shell must do with the network (besides the messages).
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Open a connection to the login.
    ConnectLogin,
    /// Close the login and open the game at this address.
    ConnectGame {
        host: String,
        port: u16,
    },
    Send(C),
    /// Close the connection (leaving the queue).
    Disconnect,
    /// Close the connection and the program (the quit of the main menu).
    Quit,
    /// The rest (map, sound) comes from the game state.
    Game(Output),
}

/// Player input event, in pixels of the 742 × 556 screen.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Click {
        x: f32,
        y: f32,
    },
    /// The pointer moved to this point of the screen (nothing pressed).
    Pointer {
        x: f32,
        y: f32,
    },
    Text(char),
    Backspace,
    Confirm,
    NextField,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Widget {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Widget {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// Roles of the components the minimal UI uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Account,
    Password,
    Enter,
    List,
    Create,
    /// The "Register" band of the login (the account creation offer of the site).
    Register,
    Name,
    Breeds,
    Back,
    /// Server or character slot (0 to 4) of the choice screens, and its parts.
    Slot(u8),
    SlotName(u8),
    SlotInfo(u8),
    SlotPicture(u8),
    SlotDelete(u8),
    SlotEmpty(u8),
    /// Text of the queue screen.
    Info,
    // game bar
    ChatInput,
    ChatLog,
    Life,
    Ap,
    Mp,
    Chrono,
    EndTurn,
    GiveUp,
    /// Spell bar slot (1 to 14).
    Shortcut(u8),
    /// The weapon place of the spell bar: strikes with the worn weapon (the fist without one).
    Weapon,
    /// The tabs of the bar: the page of the spells (combat) and the page of the items (standard objects).
    TabSpells,
    TabItems,
    OpenStats,
    OpenSpells,
    OpenInventory,
    OpenQuests,
    OpenMap,
    OpenFriends,
    OpenGuild,
    /// The alignment and conquest screen (the crossed swords of the bar).
    OpenPvp,
    /// The mount of the character (the last button of the bar).
    OpenMount,
    // game windows drawn from the pack
    /// The close button of a window.
    CloseWindow,
    /// The panel of a window: a click on it stays in the window.
    WindowPanel,
    /// The "+" of a base stat (its number, 10 to 15).
    Raise(u8),
    /// A value text of a window (the numbers are in [`crate::character::text`]).
    Value(u8),
    /// A gauge of a window (the numbers are in [`crate::character::gauge`]).
    Gauge(u8),
    /// The list or grid of a window that has one row per entry.
    Rows,
    /// Inside a row: a text (numbers in [`crate::ui_roles::row`]), the picture, and the "+".
    RowText(u8),
    RowPicture,
    RowRaise,
    /// The slot of a worn item (the position number), and the grid of the bag.
    Worn(u8),
    Bag,
    /// In the stats window: the heading of the jobs, which opens the jobs panel.
    OpenJobs,
    /// In the stats window: job box `n` (`_ctrJob<n>`), which shows that job in the job viewer.
    JobBox(u8),
    /// An item list of a window (0: what the other side has, 1: the bag), the picture of the picked item, the viewer
    /// that shows it, and the buttons that buy and sell it.
    ItemList(u8),
    /// An item grid of a window with two sides (0: the other side, 1: the bag) and the kamas of each side.
    ItemGrid(u8),
    KamasOf(u8),
    /// The button that confirms (or takes back the confirmation of) a trade.
    Ready,
    /// The mark drawn over an empty slot (hidden when the slot has something).
    EmptyMark,
    /// Inside a row: a mark (numbers in [`crate::ui_roles::mark`]).
    RowMark(u8),
    /// A box of text lines filled by code (the step of a quest).
    Details,
    /// A tab of a window (its number), a text field to type a name, and the button that adds it.
    Tab(u8),
    NameInput,
    Add,
    Picture,
    Viewer,
    Buy,
    Sell,
}

/// Layout of a screen: box of each role.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScreenLayout {
    pub widgets: Vec<(Role, Widget)>,
    /// Came from the pack (true) or is our own (false).
    pub from_pack: bool,
    /// Template drawn from the pack, its origin and the path of each role in it.
    pub template: Option<(&'static str, (f32, f32))>,
    pub paths: Vec<(Role, String)>,
    /// Paths hidden when the screen opens, and fixed texts by path (from the role table).
    pub hidden: Vec<String>,
    pub labels: Vec<(String, String)>,
    /// Rows of the list of a window: their height and the box and path of each role inside one row.
    pub row: Option<RowLayout>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RowLayout {
    pub height: f32,
    /// Boxes relative to the top left of the row.
    pub widgets: Vec<(Role, Widget)>,
    pub paths: Vec<(Role, String)>,
}

impl ScreenLayout {
    pub fn widget(&self, p: Role) -> Option<Widget> {
        self.widgets.iter().find(|(x, _)| *x == p).map(|(_, c)| *c)
    }

    /// The fixed part of the screen: what it hides when it opens and its fixed texts.
    pub fn fixed_fills(&self, f: &mut Fills) {
        for h in &self.hidden {
            f.set(h, Fill::Hidden);
        }
        for (p, t) in &self.labels {
            f.set(p, Fill::Text(t.clone()));
        }
    }

    pub fn path(&self, p: Role) -> Option<&str> {
        self.paths.iter().find(|(x, _)| *x == p).map(|(_, c)| c.as_str())
    }

    /// The layout of a screen drawn from a pack template: each role gets the box of its component; roles the template
    /// lacks (or whose component has no size) keep the reserve box.
    pub fn from_pack_template(rec: &mut Resources, t: &ScreenTemplate) -> Option<Self> {
        Self::from_pack(rec, t, Some(own_layout(t.screen)))
    }

    /// The layout of a game window drawn from a pack template: only the boxes of its roles (no reserve boxes).
    pub fn window_from_pack(rec: &mut Resources, t: &ScreenTemplate) -> Option<Self> {
        Self::from_pack(rec, t, None)
    }

    fn from_pack(rec: &mut Resources, t: &ScreenTemplate, own: Option<ScreenLayout>) -> Option<Self> {
        let placed = template::measure(rec, t.template, t.origin, &Fills::default())?;
        let own = own.unwrap_or_default();
        let mut widgets = Vec::new();
        let mut paths = Vec::new();
        for (role, sel) in t.roles {
            let Some(path) = template::resolve(rec, t.template, sel) else { continue };
            if let Some(p) = placed.iter().find(|p| p.path == path) {
                let (x, y, w, h) = p.rect;
                if w > 0.5 && h > 0.5 {
                    widgets.push((*role, Widget { x, y, w, h }));
                }
            }
            paths.push((*role, path));
        }
        let has_slots = paths.iter().any(|(r, _)| matches!(r, Role::Slot(_)));
        for (role, w) in own.widgets {
            // the slots replace the reserve list
            if role == Role::List && has_slots {
                continue;
            }
            if !widgets.iter().any(|(r, _)| *r == role) {
                widgets.push((role, w));
            }
        }
        let hidden = t.hidden.iter().filter_map(|sel| template::resolve(rec, t.template, sel)).collect();
        let labels = t
            .labels
            .iter()
            .filter_map(|(sel, key, own)| {
                let text = rec.lang.texts.get(*key).map_or_else(|| (*own).to_owned(), |t| crate::texts::fixed_label(t));
                Some((template::resolve(rec, t.template, sel)?, text))
            })
            .collect();
        // rows: the row height is a parameter of the list; the roles are measured in the row template
        let row = t.rows.and_then(|r| {
            let list = paths.iter().find(|(role, _)| *role == Role::Rows).map(|(_, p)| p.clone())?;
            let layout = rec.template(t.template)?;
            let c = layout.components.iter().find(|c| template::segment(c) == list)?;
            let height = c.param("rowHeight").and_then(|p| p.number()).map_or(20.0, |n| n as f32);
            let placed = template::measure(rec, r.template, (0.0, 0.0), &Fills::default())?;
            let mut widgets = Vec::new();
            let mut row_paths = Vec::new();
            for (role, sel) in r.roles {
                let Some(path) = template::resolve(rec, r.template, sel) else { continue };
                if let Some(p) = placed.iter().find(|p| p.path == path) {
                    let (x, y, w, h) = p.rect;
                    widgets.push((*role, Widget { x, y, w, h }));
                }
                row_paths.push((*role, path));
            }
            Some(RowLayout { height, widgets, paths: row_paths })
        });
        Some(ScreenLayout {
            widgets,
            from_pack: true,
            template: Some((t.template, t.origin)),
            paths,
            hidden,
            labels,
            row,
        })
    }

    /// Binds the template components to the roles: by name when it matches the role (synthetic layouts), otherwise by
    /// the order of the kinds (text fields, buttons, lists).
    pub fn from_template(l: &retro_data::layout::Layout, roles: &[Role]) -> Self {
        let widget = |c: &retro_data::layout::LayoutComponent| match c.bounds {
            Some([x0, y0, x1, y1]) => Widget { x: x0 as f32, y: y0 as f32, w: (x1 - x0) as f32, h: (y1 - y0) as f32 },
            None => Widget { x: c.x as f32, y: c.y as f32, w: c.width as f32, h: c.height as f32 },
        };
        let role_name = |p: Role| match p {
            Role::Account => "conta",
            Role::Password => "senha",
            Role::Enter => "entrar",
            Role::List => "lista",
            Role::Create => "criar",
            Role::Name => "nome",
            Role::Breeds => "classes",
            _ => "",
        };
        let mut widgets = Vec::new();
        let (mut texts, mut buttons, mut lists) = (
            l.components.iter().filter(|c| c.kind.starts_with("texto_editavel")),
            l.components.iter().filter(|c| c.kind.contains("Button")),
            l.components.iter().filter(|c| c.kind.contains("List")),
        );
        for &p in roles {
            let by_name = l.components.iter().find(|c| c.name.as_deref() == Some(role_name(p)));
            let found = by_name.or_else(|| match p {
                Role::Account | Role::Password | Role::Name => texts.next(),
                Role::Enter | Role::Create => buttons.next(),
                Role::List | Role::Breeds => lists.next(),
                _ => None,
            });
            if let Some(c) = found {
                widgets.push((p, widget(c)));
            }
        }
        ScreenLayout { widgets, from_pack: true, template: None, paths: Vec::new(), ..Default::default() }
    }
}

fn widget(x: f32, y: f32, w: f32, h: f32) -> Widget {
    Widget { x, y, w, h }
}

/// Our own layout of each screen (when the pack lacks the template, or some role is missing in it).
pub fn own_layout(t: Screen) -> ScreenLayout {
    let widgets = match t {
        Screen::Input => vec![
            (Role::Account, widget(271.0, 230.0, 200.0, 22.0)),
            (Role::Password, widget(271.0, 270.0, 200.0, 22.0)),
            (Role::Enter, widget(321.0, 310.0, 100.0, 26.0)),
        ],
        Screen::Servers => {
            vec![(Role::List, widget(221.0, 150.0, 300.0, 200.0)), (Role::Enter, widget(321.0, 370.0, 100.0, 26.0))]
        }
        Screen::Characters => vec![
            (Role::List, widget(221.0, 150.0, 300.0, 200.0)),
            (Role::Enter, widget(251.0, 370.0, 100.0, 26.0)),
            (Role::Create, widget(391.0, 370.0, 100.0, 26.0)),
        ],
        Screen::Creation => vec![
            (Role::Breeds, widget(221.0, 120.0, 300.0, 160.0)),
            (Role::Name, widget(271.0, 300.0, 200.0, 22.0)),
            (Role::Create, widget(321.0, 340.0, 100.0, 26.0)),
        ],
        Screen::Nickname => {
            vec![(Role::Name, widget(271.0, 250.0, 200.0, 22.0)), (Role::Enter, widget(321.0, 300.0, 100.0, 26.0))]
        }
        Screen::Queue => vec![(Role::Back, widget(321.0, 330.0, 100.0, 26.0))],
        Screen::Game => vec![],
    };
    ScreenLayout { widgets, from_pack: false, template: None, paths: Vec::new(), ..Default::default() }
}

const LINE_HEIGHT: f32 = 18.0;
/// The class symbol and the class description of the creation screen (paths of `UI_CreateCharacter`).
const CREATION_SYMBOL: &str = "@109";
const CREATION_DESCRIPTION: &str = "@113";
/// Side of the class symbol in its loader.
const CREATION_SYMBOL_SIDE: f32 = 46.0;

/// Spell bar slot (1 to 10) under a screen point, if any (same boxes as the game panel draws).
/// The page of the shortcut bar a tab opens; None for the other roles.
pub fn tab_page(role: Role) -> Option<crate::state::ShortcutTab> {
    match role {
        Role::TabSpells => Some(crate::state::ShortcutTab::Spells),
        Role::TabItems => Some(crate::state::ShortcutTab::Items),
        _ => None,
    }
}

pub fn spell_slot_at(x: f32, y: f32) -> Option<u8> {
    let y0 = MAP_HEIGHT + 84.0;
    if !(y0..y0 + 30.0).contains(&y) || x < 400.0 {
        return None;
    }
    let i = ((x - 400.0) / 33.0) as u8;
    (i < 10 && (x - 400.0) - f32::from(i) * 33.0 < 30.0).then_some(i + 1)
}

/// Breeds offered on the creation screen when there is no pack (tests and runs without data): the numbers 1 to 12.
pub const BREEDS: u16 = 12;

/// The breeds of the creation screen as `(number, name)`: the ones the lang of the pack lists, in number order, each
/// with its own name; without a pack (or with a lang that has none) the numbers 1 to [`BREEDS`] by number.
pub fn breed_list(rec: Option<&Resources>) -> Vec<(u16, String)> {
    let listed: Vec<(u16, String)> = rec
        .map(|r| {
            r.lang
                .breeds
                .values()
                .filter_map(|b| {
                    let name = if b.long_name.is_empty() { texts::breed_by_number(b.id) } else { b.long_name.clone() };
                    Some((u16::try_from(b.id).ok()?, name))
                })
                .collect()
        })
        .unwrap_or_default();
    if listed.is_empty() {
        (1..=BREEDS).map(|n| (n, texts::breed_by_number(n))).collect()
    } else {
        listed
    }
}

pub struct Ui {
    pub screen: Screen,
    pub account: String,
    pub password: String,
    pub new_name: String,
    /// The three colours chosen for the character being made (none: the colours of the class), and the one being set.
    pub new_colors: [Color; 3],
    pub color_slot: usize,
    pub chat: String,
    pub focus: Option<Role>,
    pub chat_focused: bool,
    pub notice: Option<String>,
    pub servers: Vec<ServerStatus>,
    pub characters: Vec<CharacterSummary>,
    pub selected: usize,
    pub breed: u16,
    /// The breeds offered at creation, from the lang of the pack (see [`breed_list`]).
    pub breeds: Vec<(u16, String)>,
    pub gender: Gender,
    pub version: String,
    pub preferred_server: Option<ServerId>,
    /// Queue position and size, while waiting.
    pub queue: Option<(u32, u32)>,
    /// Character whose delete button was clicked once (the second click deletes).
    pub pending_delete: Option<CharacterId>,
    /// The "Register" band was clicked (no site in the offline game: the intention is kept for a later decision).
    pub register_requested: bool,
    /// "Create a character" was pressed on the server list: the creation screen opens when the list arrives.
    pub create_after_select: bool,
    /// Last click on a server card: its index and the time in milliseconds (a second one soon after enters).
    last_server_click: Option<(usize, u64)>,
    started: std::time::Instant,
    /// Open game window (C18), if any.
    pub window: Option<crate::windows::Window>,
    /// Layout of each game window the pack has a template for.
    pub window_layouts: Vec<(crate::windows::Kind, ScreenLayout)>,
    /// Where the pointer is (it opens the card of the fighter under it).
    pub pointer: Option<(f32, f32)>,
    /// Click boxes of the dialog bubble as it was last drawn (the player clicks what is on screen).
    pub dialog_boxes: std::cell::RefCell<crate::dialog::Boxes>,
    /// Click boxes of the NPC action menu as it was last drawn.
    pub menu_boxes: std::cell::RefCell<Vec<(u32, Widget)>>,
    /// Click box of each skill of the menu of an object as it was last drawn.
    pub gather_boxes: std::cell::RefCell<Vec<(u32, Widget)>>,
    /// Click box of the OK button of the new-level box as it was last drawn.
    pub level_up_ok: std::cell::RefCell<Option<Widget>>,
    /// The column of the challenges of a fight is closed (only its button shows).
    pub challenges_closed: bool,
    /// Box of the challenges button as it was last drawn, in the fight.
    pub challenge_button: std::cell::RefCell<Option<(f32, f32, f32, f32)>>,
    /// Chat, main menu, options, shortcuts and door code (C18), drawn from their molds.
    pub menus: crate::menu_ui::MenuUi,
    /// The item sheet, the bag viewers, the search and the custom sets (C18), drawn from their molds.
    pub items: crate::items_ui::ItemsUi,
    /// The artisans, the bench, the guild, house and mount screens (C18), drawn from their molds.
    pub panels: crate::window_ui::WindowUi,
    /// The lists of travel, the market, the stands, the group strip and the explorer of the world (C18).
    pub travel: crate::travel_ui::TravelUi,
    /// The questions, popups, banner parts, cards, help and documents (C18).
    pub help: crate::help_ui::HelpUi,
    /// The end of the fight, the options and the list of fights, the conquest (C18).
    pub results: crate::result_ui::ResultUi,
    /// The login parts, the item tools, the spell and buff cards and the small parts of the HUD (C18).
    pub rest: crate::rest_ui::RestUi,
    /// The keys that open the screens of the game (the reference shortcuts of the pack) and the place of the browser.
    pub keys: crate::shortcut_keys::KeyMap,
    /// What the client keeps between sessions (the equipment sets and the custom keys), by character.
    pub store: crate::client_store::ClientStore,
    store_for: Option<i64>,
    store_text: String,
    layouts: Vec<(Screen, ScreenLayout)>,
    key: Option<String>,
    ticket: Option<Ticket>,
}

impl Ui {
    /// The UI; with the pack, every screen that has a template there is drawn from it.
    pub fn new(mut rec: Option<&mut Resources>) -> Self {
        let keys = rec
            .as_deref()
            .map(|r| crate::shortcut_keys::KeyMap::from_lang(&r.lang.shortcuts, crate::menus::DEFAULT_KEYBOARD))
            .unwrap_or_default();
        let mut breeds = breed_list(rec.as_deref());
        // with the class art of the pack, only the classes that have it (the game's twelve) are offered
        if let Some(r) = rec.as_deref_mut() {
            let with_art: Vec<(u16, String)> = breeds
                .iter()
                .filter(|b| r.sheet_at(&format!("ilustracoes/breeds/back/{}", b.0)).is_some())
                .cloned()
                .collect();
            if !with_art.is_empty() {
                breeds = with_art;
            }
        }
        let mut layouts = Vec::new();
        for (t, template, roles) in [
            (Screen::Input, LOGIN_TEMPLATE, &[Role::Account, Role::Password, Role::Enter][..]),
            (Screen::Servers, SERVERS_TEMPLATE, &[Role::List, Role::Enter, Role::Create][..]),
            (Screen::Characters, CHARACTERS_TEMPLATE, &[Role::List, Role::Enter, Role::Create][..]),
            (Screen::Creation, CREATION_TEMPLATE, &[Role::Breeds, Role::Name, Role::Create][..]),
            (Screen::Nickname, "", &[][..]),
            (Screen::Queue, "", &[][..]),
            (Screen::Game, "", &[][..]),
        ] {
            let from_pack = match (rec.as_deref_mut(), ui_roles::for_screen(t)) {
                (Some(r), Some(st)) => ScreenLayout::from_pack_template(r, st),
                _ => None,
            };
            let l = from_pack.unwrap_or_else(|| {
                rec.as_deref()
                    .filter(|_| !template.is_empty())
                    .and_then(|r| r.layout(template))
                    .map(|l| ScreenLayout::from_template(&l, roles))
                    .filter(|l| roles.iter().all(|p| l.widget(*p).is_some()))
                    .unwrap_or_else(|| own_layout(t))
            });
            layouts.push((t, l));
        }
        let mut window_layouts = Vec::new();
        let mut menus = crate::menu_ui::MenuUi::default();
        let mut items = crate::items_ui::ItemsUi::default();
        let mut panels = crate::window_ui::WindowUi::default();
        let mut travel = crate::travel_ui::TravelUi::default();
        let mut help = crate::help_ui::HelpUi::default();
        let mut results = crate::result_ui::ResultUi::default();
        let mut rest = crate::rest_ui::RestUi::default();
        if let Some(r) = rec {
            results = crate::result_ui::ResultUi::from_pack(r);
            rest = crate::rest_ui::RestUi::from_pack(r);
            menus = crate::menu_ui::MenuUi::from_pack(r);
            items = crate::items_ui::ItemsUi::from_pack(r);
            panels = crate::window_ui::WindowUi::from_pack(r);
            travel = crate::travel_ui::TravelUi::from_pack(r);
            help = crate::help_ui::HelpUi::from_pack(r);
            for (kind, t) in ui_roles::WINDOWS {
                if let Some(l) = ScreenLayout::window_from_pack(r, t) {
                    window_layouts.push((*kind, l));
                }
            }
        }
        Ui {
            keys,
            store: Default::default(),
            store_for: None,
            store_text: crate::client_store::ClientStore::default().write(),
            pointer: None,
            dialog_boxes: Default::default(),
            menu_boxes: Default::default(),
            gather_boxes: Default::default(),
            level_up_ok: Default::default(),
            challenges_closed: false,
            challenge_button: Default::default(),
            window_layouts,
            menus,
            items,
            panels,
            travel,
            help,
            results,
            rest,
            screen: Screen::Input,
            account: String::new(),
            password: String::new(),
            new_name: String::new(),
            new_colors: [Color::NONE; 3],
            color_slot: 0,
            chat: String::new(),
            focus: Some(Role::Account),
            chat_focused: false,
            notice: None,
            servers: Vec::new(),
            characters: Vec::new(),
            selected: 0,
            breed: breeds.first().map_or(1, |b| b.0),
            breeds,
            gender: Gender::Male,
            version: retro_protocol::CLIENT_VERSION.into(),
            preferred_server: None,
            queue: None,
            pending_delete: None,
            register_requested: false,
            create_after_select: false,
            last_server_click: None,
            started: std::time::Instant::now(),
            window: None,
            layouts,
            key: None,
            ticket: None,
        }
    }

    /// Takes the text a past session kept (see [`crate::client_store`]); the character that plays gets its part when
    /// [`Self::sync_store`] sees who it is.
    pub fn load_store(&mut self, text: &str) {
        self.store = crate::client_store::ClientStore::read(text);
        self.store_text = self.store.write();
        self.store_for = None;
    }

    /// Follows the character: when it changes, its sets and keys come in; otherwise what it has now is kept. Returns
    /// the text to write when something changed since the last time.
    pub fn sync_store(&mut self, game: &GameState) -> Option<String> {
        let me = game.me?;
        if self.store_for != Some(me) {
            self.store.restore(me, &mut self.items.sets, &mut self.help.keys);
            self.store_for = Some(me);
            return None;
        }
        self.store.capture(me, &self.items.sets, &self.help.keys);
        let text = self.store.write();
        (text != self.store_text).then(|| {
            self.store_text.clone_from(&text);
            text
        })
    }

    /// What leaving through the main menu asks of the shell.
    fn exit_requests(&mut self) -> Vec<Request> {
        self.help
            .exits
            .drain(..)
            .map(|e| match e {
                crate::help_ui::Exit::Disconnect => Request::Disconnect,
                crate::help_ui::Exit::ChangeCharacter => Request::Send(C::SwitchCharacter),
                crate::help_ui::Exit::Quit => Request::Quit,
            })
            .collect()
    }

    pub fn layout(&self, t: Screen) -> ScreenLayout {
        self.layouts.iter().find(|(x, _)| *x == t).map(|(_, l)| l.clone()).unwrap_or_else(|| own_layout(t))
    }

    fn layout_ref(&self, t: Screen) -> Option<&ScreenLayout> {
        self.layouts.iter().find(|(x, _)| *x == t).map(|(_, l)| l)
    }

    fn field(&mut self, p: Role) -> Option<&mut String> {
        match p {
            Role::Account => Some(&mut self.account),
            Role::Password => Some(&mut self.password),
            Role::Name => Some(&mut self.new_name),
            _ => None,
        }
    }

    /// Role of the game bar under a point (template mode), if any.
    fn game_role_at(&self, x: f32, y: f32) -> Option<Role> {
        let l = self.layout_ref(Screen::Game)?;
        l.widgets.iter().rev().find(|(_, w)| w.contains(x, y)).map(|(r, _)| *r)
    }

    /// Centre of the widget of this role in the game bar (template mode), for a script that clicks it.
    pub fn game_widget_centre(&self, role: Role) -> Option<(f32, f32)> {
        let w = self.layout_ref(Screen::Game)?.widget(role)?;
        Some((w.x + w.w / 2.0, w.y + w.h / 2.0))
    }

    /// Whether the window of this kind is open.
    pub fn window_is(&self, k: crate::windows::Kind) -> bool {
        self.window.as_ref().is_some_and(|w| w.kind == k)
    }

    // ------------------------------------------------------------ player input

    pub fn event(&mut self, e: Event, game: &mut GameState) -> Vec<Request> {
        let at_ms = self.started.elapsed().as_millis() as u64;
        self.event_at(e, game, at_ms)
    }

    /// An event at a time in milliseconds (the clock of the double click; `event` uses the real one).
    pub fn event_at(&mut self, e: Event, game: &mut GameState, at_ms: u64) -> Vec<Request> {
        if let Event::Pointer { x, y } = e {
            self.pointer = Some((x, y));
            return Vec::new();
        }
        if let (Screen::Game, true, Event::Click { x, y }) = (self.screen, game.level_up.is_some(), &e) {
            // the box of a new level closes with its OK button; the click on anything else goes on as usual
            if self.level_up_ok.borrow().is_some_and(|w| w.contains(*x, *y)) {
                game.level_up = None;
                return Vec::new();
            }
        }
        if let (Screen::Game, Some((cell, _)), Event::Click { x, y }) = (self.screen, game.gather_menu.clone(), &e) {
            // the menu of an object takes the click: a skill goes to the object, anything else closes the menu
            game.gather_menu = None;
            let picked = self.gather_boxes.borrow().iter().find(|(_, w)| w.contains(*x, *y)).map(|(s, _)| *s);
            return match picked {
                Some(skill) => game.use_skill_on(cell, skill).into_iter().map(Request::Game).collect(),
                None => Vec::new(),
            };
        }
        if let (Screen::Game, Some(m), Event::Click { x, y }) = (self.screen, game.npc_menu.clone(), &e) {
            // an open action menu takes the click: an action that is done asks the server, anything else closes it
            game.npc_menu = None;
            let boxes = self.menu_boxes.borrow().clone();
            let picked = boxes.iter().find(|(_, w)| w.contains(*x, *y)).map(|(a, _)| *a);
            let name = game.actors.get(&m.npc).map(|a| a.name.clone()).unwrap_or_default();
            let request = picked.and_then(|a| {
                crate::dialog::action_request(m.npc, a).or_else(|| crate::dialog::named_action_request(&name, a))
            });
            return request.map(Request::Send).into_iter().collect();
        }
        if let (Screen::Game, Some(d), Event::Click { x, y }) = (self.screen, &game.dialog, &e) {
            // an open dialog takes every click: an answer, the close mark, or nothing
            let boxes = self.dialog_boxes.borrow().clone();
            if boxes.close.is_some_and(|w| w.contains(*x, *y)) {
                return vec![Request::Send(C::DialogEnd)];
            }
            let answer = boxes.answers.iter().find(|(_, w)| w.contains(*x, *y)).map(|(a, _)| *a);
            return match (answer, &d.question) {
                (Some(answer), Some(q)) => vec![Request::Send(C::DialogAnswer { question: q.id, answer })],
                _ => vec![],
            };
        }
        if let (Screen::Game, Event::Click { x, y }) = (self.screen, &e) {
            self.rest.sync(game);
            if self.rest.takes_click(*x, *y) {
                let (servers, characters, queue) = (self.servers.clone(), self.characters.clone(), self.queue);
                let ctx = crate::rest_ui::Context { servers: &servers, characters: &characters, queue };
                return self.rest.click(*x, *y, game, &ctx).into_iter().map(Request::Send).collect();
            }
            self.results.sync(game);
            if self.results.takes_click(game, *x, *y) {
                return self.results.click(*x, *y, game).into_iter().map(Request::Send).collect();
            }
            self.help.sync(game);
            if self.help.takes_click(*x, *y) {
                let mut out: Vec<Request> = self.help.click(*x, *y, game).into_iter().map(Request::Send).collect();
                out.extend(self.exit_requests());
                return out;
            }
            self.travel.sync(game);
            if self.travel.takes_click(*x, *y) {
                return self.travel.click(*x, *y, game).into_iter().map(Request::Send).collect();
            }
            self.panels.sync(game);
            if self.panels.takes_click(*x, *y) {
                return self.panels.click(*x, *y, game).into_iter().map(Request::Send).collect();
            }
            if self.items.takes_click(*x, *y) {
                return self.items.click(*x, *y, game).into_iter().map(Request::Send).collect();
            }
            if self.menus.takes_click(*x, *y) {
                let actions = self.menus.click(*x, *y);
                return self.menu_requests(actions, game);
            }
        }
        if self.screen == Screen::Game {
            if let Some(w) = &mut self.window {
                let layout = self.window_layouts.iter().find(|(k, _)| *k == w.kind).map(|(_, l)| l);
                let layout = layout.filter(|_| crate::windows::from_pack_now(w.kind, game));
                if let Some(out) = w.event(&e, game, layout) {
                    if out.close {
                        self.window = None;
                    }
                    if let Some(kind) = out.open {
                        self.window = Some(crate::windows::Window::open(kind, game).0);
                    }
                    return out.requests;
                }
            }
        }
        if self.screen == Screen::Game && self.rest.wants_keys() {
            match e {
                Event::Text(c) => {
                    self.rest.type_char(c);
                    return Vec::new();
                }
                Event::Backspace => {
                    self.rest.backspace();
                    return Vec::new();
                }
                _ => {}
            }
        }
        if self.screen == Screen::Game && self.help.wants_keys() {
            match e {
                Event::Text(c) => {
                    self.help.type_char(c);
                    return Vec::new();
                }
                Event::Backspace => {
                    self.help.backspace();
                    return Vec::new();
                }
                _ => {}
            }
        }
        if self.screen == Screen::Game && self.travel.wants_keys() {
            match e {
                Event::Text(c) => {
                    self.travel.type_char(c);
                    return Vec::new();
                }
                Event::Backspace => {
                    self.travel.backspace();
                    return Vec::new();
                }
                _ => {}
            }
        }
        if self.screen == Screen::Game && self.panels.wants_keys() {
            match e {
                Event::Text(c) => {
                    self.panels.type_char(c);
                    return Vec::new();
                }
                Event::Backspace => {
                    self.panels.backspace();
                    return Vec::new();
                }
                _ => {}
            }
        }
        if self.screen == Screen::Game && self.items.wants_keys() {
            match e {
                Event::Text(c) => {
                    self.items.type_char(c);
                    return Vec::new();
                }
                Event::Backspace => {
                    self.items.backspace();
                    return Vec::new();
                }
                _ => {}
            }
        }
        match (self.screen, e) {
            (Screen::Game, Event::Click { x, y }) => self.game_click(x, y, game),
            (Screen::Game, Event::Text(c)) => {
                self.chat_focused = true;
                if self.chat.chars().count() < 200 {
                    self.chat.push(c);
                }
                vec![]
            }
            (Screen::Game, Event::Backspace) => {
                self.chat.pop();
                vec![]
            }
            (Screen::Game, Event::Confirm) if self.chat.trim().is_empty() && game.fight.is_some() => {
                game.fight_confirm().into_iter().map(Request::Game).collect()
            }
            (Screen::Game, Event::Confirm) => {
                let t = std::mem::take(&mut self.chat);
                game.speak(&t).into_iter().map(Request::Game).collect()
            }
            (Screen::Game, Event::NextField) => vec![],
            (_, Event::Click { x, y }) => self.click_timed(x, y, at_ms),
            (_, Event::Text(c)) => {
                if let Some(f) = self.focus.and_then(|p| self.field(p)) {
                    if f.chars().count() < 40 && !c.is_control() {
                        f.push(c);
                    }
                }
                vec![]
            }
            (_, Event::Backspace) => {
                if let Some(f) = self.focus.and_then(|p| self.field(p)) {
                    f.pop();
                }
                vec![]
            }
            (_, Event::NextField) => {
                self.focus = match self.focus {
                    Some(Role::Account) => Some(Role::Password),
                    Some(Role::Password) => Some(Role::Account),
                    o => o,
                };
                vec![]
            }
            (_, Event::Confirm) => self.press(match self.screen {
                Screen::Creation => Role::Create,
                _ => Role::Enter,
            }),
            // (taken at the top)
            (_, Event::Pointer { .. }) => vec![],
        }
    }

    /// Whether the screen is open, in whichever family it lives.
    pub fn is_target_open(&self, target: crate::shortcut_keys::Target) -> bool {
        use crate::shortcut_keys::Target as T;
        match target {
            T::Window(k) => {
                self.window_is(k)
                    || (k == crate::windows::Kind::WorldMap && self.travel.is_open(crate::travel_ui::Screen::Map))
                    || (k == crate::windows::Kind::Emotes && self.menus.chat.smileys_open)
            }
            T::Menu(k) => self.menus.is_open(k),
            T::Items(s) => self.items.is_open(s),
            T::Help(s) => self.help.is_open(s),
            T::Results(s) => self.results.is_open(s),
            T::Rest(s) => self.rest.is_open(s),
            T::Travel(s) => self.travel.is_open(s),
            T::Panel(s) => self.panels.is_open(s),
        }
    }

    /// Opens the screen, or closes it when it is open: the same call a click on its button makes.
    pub fn toggle_target(&mut self, target: crate::shortcut_keys::Target, game: &mut GameState) -> Vec<Request> {
        use crate::shortcut_keys::Target as T;
        // the explorer covers the screen: another screen opening closes it, or it would open behind it
        if !matches!(target, T::Window(crate::windows::Kind::WorldMap) | T::Travel(crate::travel_ui::Screen::Map)) {
            self.travel.close(crate::travel_ui::Screen::Map);
        }
        match target {
            T::Window(k) => self.toggle(k, game),
            T::Menu(k) => {
                self.toggle_menu(k);
                vec![]
            }
            T::Items(s) => {
                self.toggle_items(s);
                vec![]
            }
            T::Help(s) => {
                self.toggle_help(s);
                vec![]
            }
            T::Results(s) => self.toggle_results(s),
            T::Rest(s) => self.toggle_rest(s),
            T::Travel(s) => {
                self.toggle_travel(s);
                vec![]
            }
            T::Panel(s) => {
                self.toggle_panel(s);
                vec![]
            }
        }
    }

    /// A key pressed in the game. `None` when it is not a shortcut of the screens (the shell goes on with it as a typed
    /// character): outside the game, or while the player types in the chat without a modifier. `Escape` closes the open
    /// window and leaves the chat; the browser key opens the next screen of the list (Shift: the previous one) that the pack
    /// has a mold for; any other key opens the screen the pack binds to it, or closes it when it is open.
    pub fn shortcut(&mut self, key: crate::shortcut_keys::KeyPress, game: &mut GameState) -> Option<Vec<Request>> {
        use crate::shortcut_keys as keys;
        if self.screen != Screen::Game {
            return None;
        }
        if key == keys::KeyPress::plain(keys::code::ESCAPE) {
            self.window = None;
            self.chat_focused = false;
            return Some(vec![]);
        }
        if self.chat_focused && !key.ctrl && !key.alt && keys::browse_direction(key).is_none() {
            return None;
        }
        if let Some(forward) = keys::browse_direction(key) {
            return Some(self.browse(forward, game));
        }
        let target = self.keys.target(key)?;
        Some(self.toggle_target(target, game))
    }

    /// Closes the screen the browser stands on and opens the next one the pack has a mold for (a lap of the list at
    /// most); with no mold anywhere nothing opens.
    fn browse(&mut self, forward: bool, game: &mut GameState) -> Vec<Request> {
        if let Some(current) = self.keys.browsing().filter(|t| self.is_target_open(*t)) {
            self.toggle_target(current, game);
        }
        for _ in 0..crate::shortcut_keys::Target::all().len() {
            let target = self.keys.browse(forward);
            let requests = self.toggle_target(target, game);
            if self.is_target_open(target) {
                return requests;
            }
        }
        vec![]
    }

    /// Opens a screen of the menus (or closes it when it is open): main menu, options, shortcuts, door code.
    pub fn toggle_menu(&mut self, kind: crate::menus::Kind) {
        self.menus.toggle(kind);
    }

    /// Opens an item screen (or closes it when it is open): the bag viewer, the search, the custom sets.
    pub fn toggle_items(&mut self, screen: crate::items_ui::Screen) {
        self.items.toggle(screen);
    }

    /// Opens a question, popup, card, help or story screen (or closes it when it is open).
    pub fn toggle_help(&mut self, screen: crate::help_ui::Screen) {
        self.help.toggle(screen);
    }

    /// Opens the end of the fight, the list of the fights of the map or the conquest window (or closes it when it is
    /// open); what the window asks the server comes back.
    pub fn toggle_results(&mut self, screen: crate::result_ui::Screen) -> Vec<Request> {
        self.results.toggle(screen).into_iter().map(Request::Send).collect()
    }

    /// Opens a screen of the rest of the molds (or closes it when it is open); what it asks the server comes back.
    pub fn toggle_rest(&mut self, screen: crate::rest_ui::Screen) -> Vec<Request> {
        self.rest.toggle(screen).into_iter().map(Request::Send).collect()
    }

    /// Draws the variants of the pack made for the triple framerate where it has them.
    pub fn set_triple_framerate(&mut self, on: bool) {
        self.rest.triple = on;
        self.results.triple = on;
    }

    /// Opens a screen of travel, shops or the world (or closes it when it is open).
    pub fn toggle_travel(&mut self, screen: crate::travel_ui::Screen) {
        self.travel.toggle(screen);
    }

    /// Opens an artisan, guild, house or mount screen (or closes it when it is open).
    pub fn toggle_panel(&mut self, screen: crate::window_ui::Screen) {
        self.panels.toggle(screen);
    }

    /// What the shell does with the actions of a menu screen: a chat filter turns the channel on or off, an emote
    /// goes to the server, the quit button leaves; the rest (options, keys) is state the screens keep.
    fn menu_requests(&mut self, actions: Vec<crate::menus::Action>, game: &mut GameState) -> Vec<Request> {
        use crate::menus::Action;
        let mut out = Vec::new();
        for a in actions {
            match a {
                Action::Filter { filter, on } => {
                    let channel = match filter {
                        4 => '%',
                        5 => '!',
                        6 => '?',
                        7 => ':',
                        8 => '^',
                        _ => continue,
                    };
                    out.extend(game.set_channel(on, channel).into_iter().map(Request::Game));
                }
                Action::Emote(n) => out.push(Request::Send(C::UseEmote(n))),
                Action::Quit => out.push(Request::Disconnect),
                _ => {}
            }
        }
        out
    }

    fn game_click(&mut self, x: f32, y: f32, game: &mut GameState) -> Vec<Request> {
        // the open and close button of the challenges, top left, in a fight: it flips the column
        let on_button = self
            .challenge_button
            .borrow()
            .is_some_and(|(bx, by, bw, bh)| x >= bx && y >= by && x < bx + bw && y < by + bh);
        if game.fight.is_some() && on_button {
            self.challenges_closed = !self.challenges_closed;
            return vec![];
        }
        let templated = self.layout_ref(Screen::Game).is_some_and(|l| l.template.is_some());
        let role = if templated { self.game_role_at(x, y) } else { None };
        if let Some(page) = role.and_then(tab_page) {
            game.shortcut_tab = page;
            return vec![];
        }
        let slot = match role {
            Some(Role::Shortcut(n)) => Some(n),
            Some(Role::Weapon) => {
                game.select_weapon();
                return vec![];
            }
            Some(_) => None,
            None if !templated => spell_slot_at(x, y),
            None => None,
        };
        if let Some(slot) = slot {
            // the items page: a click uses the object of the place, as the bag's use does
            if game.shortcut_tab == crate::state::ShortcutTab::Items {
                return game
                    .shortcut_use(u32::from(slot))
                    .map(|id| Request::Send(C::UseItem(id)))
                    .into_iter()
                    .collect();
            }
            // with a spell picked in the spells window, a click on a place of the bar puts the spell there
            let picked = self
                .window
                .as_ref()
                .filter(|w| w.kind == crate::windows::Kind::Spells)
                .and_then(|w| w.selected)
                .and_then(|row| game.spells.get(row));
            if let (Some(sp), None) = (picked, &game.fight) {
                return vec![Request::Send(C::MoveSpell { spell: sp.id, position: i32::from(slot) })];
            }
            // spell bar: in a fight, picks the spell for the next cell click
            if let Some(f) = game.spells.iter().find(|f| f.in_bar() == Some(slot)) {
                game.select_spell(f.id);
            }
            return vec![];
        }
        match role {
            Some(Role::EndTurn) if game.fight.is_some() => {
                return game.fight_confirm().into_iter().map(Request::Game).collect();
            }
            Some(Role::OpenStats) => return self.toggle(crate::windows::Kind::Stats, game),
            Some(Role::OpenSpells) => return self.toggle(crate::windows::Kind::Spells, game),
            Some(Role::OpenInventory) => return self.toggle(crate::windows::Kind::Inventory, game),
            Some(Role::OpenQuests) => return self.toggle(crate::windows::Kind::Quests, game),
            Some(Role::OpenMap) => return self.toggle(crate::windows::Kind::WorldMap, game),
            Some(Role::OpenFriends) => return self.toggle(crate::windows::Kind::Friends, game),
            Some(Role::OpenGuild) => return self.toggle(crate::windows::Kind::Guild, game),
            Some(Role::OpenPvp) => {
                return self
                    .toggle_target(crate::shortcut_keys::Target::Results(crate::result_ui::Screen::Conquest), game);
            }
            Some(Role::OpenMount) => {
                return self.toggle_target(crate::shortcut_keys::Target::Panel(crate::window_ui::Screen::Mount), game);
            }
            Some(Role::ChatInput) | Some(Role::ChatLog) => {
                self.chat_focused = true;
                return vec![];
            }
            _ => {}
        }
        if y < MAP_HEIGHT {
            self.chat_focused = false;
            // outside a fight, a click on the own character opens the emotes panel
            let own_cell = game.own_actor().filter(|a| a.movement.is_none()).map(|a| a.cell);
            let clicked = game.map.as_ref().and_then(|m| m.grid.cell_at_point(x, y));
            if game.fight.is_none() && own_cell.is_some() && own_cell == clicked {
                return self.toggle(crate::windows::Kind::Emotes, game);
            }
            game.click(x, y).into_iter().map(Request::Game).collect()
        } else {
            self.chat_focused = true;
            vec![]
        }
    }

    /// Opens a game window, or closes it when it is the open one.
    pub fn toggle(&mut self, k: crate::windows::Kind, game: &mut GameState) -> Vec<Request> {
        // the explorer covers the screen: another window opening closes it, or it would open behind it
        if k != crate::windows::Kind::WorldMap {
            self.travel.close(crate::travel_ui::Screen::Map);
        }
        // the explorer and the emotes have a mold in the pack: they open there, not in the reserve panel
        match k {
            crate::windows::Kind::WorldMap if self.travel.place(crate::travel_ui::Screen::Map).is_some() => {
                self.travel.toggle(crate::travel_ui::Screen::Map);
                return vec![];
            }
            crate::windows::Kind::Emotes if self.menus.layout(crate::menus::Kind::Smileys).is_some() => {
                self.menus.chat.smileys_open = !self.menus.chat.smileys_open;
                return vec![];
            }
            _ => {}
        }
        if self.window.as_ref().is_some_and(|w| w.kind == k) {
            self.window = None;
            return vec![];
        }
        let (w, out) = crate::windows::Window::open(k, game);
        self.window = Some(w);
        out
    }

    fn click_timed(&mut self, x: f32, y: f32, at_ms: u64) -> Vec<Request> {
        let l = self.layout(self.screen);
        // the class carousel of the creation drawn from the pack: arrows, portraits and gender buttons
        if self.screen == Screen::Creation && l.template.is_some() {
            if let Some((breed, gender)) = crate::creation_ui::click(&self.breeds, self.breed, self.gender, x, y) {
                self.breed = breed;
                self.gender = gender;
                return vec![];
            }
            if crate::creation_ui::color_click(&mut self.new_colors, &mut self.color_slot, x, y) {
                return vec![];
            }
        }
        // the topmost widget under the point (template widgets come in depth order)
        for (p, c) in l.widgets.iter().rev() {
            if !c.contains(x, y) {
                continue;
            }
            match p {
                Role::Account | Role::Password | Role::Name => {
                    self.focus = Some(*p);
                    return vec![];
                }
                Role::List | Role::Breeds => {
                    let i = ((y - c.y) / LINE_HEIGHT) as usize;
                    if *p == Role::Breeds {
                        if let Some(b) = self.breeds.get(i).or(self.breeds.last()) {
                            self.breed = b.0;
                        }
                    } else {
                        self.selected = i;
                    }
                    return vec![];
                }
                Role::SlotDelete(i) => return self.delete_click(usize::from(*i)),
                Role::Slot(i) | Role::SlotName(i) | Role::SlotInfo(i) | Role::SlotPicture(i) => {
                    if self.screen == Screen::Servers {
                        return self.server_click(usize::from(*i), at_ms);
                    }
                    self.selected = usize::from(*i);
                    self.pending_delete = None;
                    return vec![];
                }
                Role::Enter | Role::Create | Role::Back | Role::Register => return self.press(*p),
                _ => {}
            }
        }
        vec![]
    }

    /// A click on a server card: a closed server or an empty card is not chosen (the choice stays); a click on an
    /// open one marks it, and a second one on the same card within `DOUBLE_CLICK_MS` enters it, as "Selecionar" does.
    fn server_click(&mut self, i: usize, at_ms: u64) -> Vec<Request> {
        let Some(s) = self.servers.get(i) else { return vec![] };
        if s.state != ONLINE {
            self.last_server_click = None;
            return vec![];
        }
        let double =
            matches!(self.last_server_click, Some((j, t)) if j == i && at_ms.saturating_sub(t) <= DOUBLE_CLICK_MS);
        self.last_server_click = Some((i, at_ms));
        self.selected = i;
        if double {
            self.last_server_click = None;
            return self.press(Role::Enter);
        }
        vec![]
    }

    /// The first server that is up (the list is sorted so that they come first), or the first card.
    fn first_online(&self) -> usize {
        self.servers.iter().position(|s| s.state == ONLINE).unwrap_or(0)
    }

    fn delete_click(&mut self, i: usize) -> Vec<Request> {
        let Some(c) = self.characters.get(i) else { return vec![] };
        if self.pending_delete == Some(c.id) {
            self.pending_delete = None;
            self.notice = None;
            return vec![Request::Send(C::DeleteCharacter { id: c.id, answer: String::new() })];
        }
        self.pending_delete = Some(c.id);
        self.selected = i;
        self.notice = Some(texts::confirm_delete(&c.name));
        vec![]
    }

    /// Asks the server for the marked card, if it is up (a closed one is not asked for).
    fn select_server(&mut self) -> Vec<Request> {
        match self.servers.get(self.selected) {
            Some(s) if s.state == ONLINE => vec![Request::Send(C::SelectServer(s.id))],
            Some(_) => {
                self.notice = Some(texts::SERVER_CLOSED.into());
                vec![]
            }
            None => vec![],
        }
    }

    fn press(&mut self, p: Role) -> Vec<Request> {
        self.notice = None;
        match (self.screen, p) {
            (Screen::Input, Role::Enter) => {
                if self.account.is_empty() || self.password.is_empty() {
                    self.notice = Some(texts::TYPE_ACCOUNT_AND_PASSWORD.into());
                    return vec![];
                }
                self.notice = Some(texts::CONNECTING.into());
                vec![Request::ConnectLogin]
            }
            (Screen::Input, Role::Register) => {
                self.register_requested = true;
                vec![]
            }
            (Screen::Servers, Role::Enter) => {
                self.create_after_select = false;
                self.select_server()
            }
            (Screen::Servers, Role::Create) => {
                // only an open server is asked for, and then the creation screen opens when the list arrives
                self.create_after_select = self.servers.get(self.selected).is_some_and(|s| s.state == ONLINE);
                self.select_server()
            }
            (Screen::Characters, Role::Enter) => match self.characters.get(self.selected) {
                Some(p) => vec![Request::Send(C::SelectCharacter(p.id))],
                None => {
                    self.notice = Some(texts::CREATE_A_CHARACTER.into());
                    vec![]
                }
            },
            (Screen::Characters, Role::Create) => {
                self.screen = Screen::Creation;
                self.focus = Some(Role::Name);
                vec![]
            }
            (Screen::Characters, Role::Back) | (Screen::Queue, Role::Back) => {
                self.screen = Screen::Input;
                self.focus = Some(Role::Password);
                self.queue = None;
                vec![Request::Disconnect]
            }
            (Screen::Creation, Role::Back) => {
                self.screen = Screen::Characters;
                vec![]
            }
            (Screen::Creation, Role::Create) => {
                if self.new_name.trim().len() < 2 {
                    self.notice = Some(texts::TYPE_A_NAME.into());
                    return vec![];
                }
                vec![Request::Send(C::CreateCharacter {
                    name: self.new_name.trim().to_owned(),
                    breed: BreedId(self.breed),
                    gender: self.gender,
                    colors: self.new_colors,
                })]
            }
            (Screen::Nickname, Role::Enter) => {
                let n = self.new_name.trim().to_owned();
                if n.len() < 2 {
                    self.notice = Some(texts::TYPE_A_NICKNAME.into());
                    return vec![];
                }
                vec![Request::Send(C::ChooseNickname(n))]
            }
            (Screen::Nickname, Role::Back) => {
                self.screen = Screen::Input;
                vec![Request::Disconnect]
            }
            _ => vec![],
        }
    }

    // ------------------------------------------------------------ server messages

    /// One server message (login or game).
    pub fn message(&mut self, m: &S, game: &mut GameState) -> Vec<Request> {
        let mut out = Vec::new();
        let at_ms = self.started.elapsed().as_millis() as u64;
        self.items.message(m, at_ms);
        self.panels.message(m, game);
        self.travel.message(m, game);
        self.help.sync(game);
        self.results.message(m, game);
        self.rest.message(m);
        // the shop window follows the exchange: the server opens and closes it
        match m {
            S::ExchangeStarted { kind, .. } if *kind == retro_protocol::inventory::EXCHANGE_NPC_SHOP => {
                self.window = Some(crate::windows::Window::open(crate::windows::Kind::Shop, game).0);
            }
            S::ExchangeStarted { kind, .. } if *kind == retro_protocol::inventory::EXCHANGE_BANK => {
                self.window = Some(crate::windows::Window::open(crate::windows::Kind::Bank, game).0);
            }
            S::CraftStarted { .. } => {
                self.window = Some(crate::windows::Window::open(crate::windows::Kind::Craft, game).0);
            }
            // the group panel opens with an invitation and goes away when the invitation is refused or the group left
            // the guild panel opens with an invitation to a guild
            S::GuildInvited { .. } => {
                self.window = Some(crate::windows::Window::open(crate::windows::Kind::Guild, game).0);
            }
            S::PartyInvited { .. } => {
                self.window = Some(crate::windows::Window::open(crate::windows::Kind::Party, game).0);
            }
            S::PartyInviteClosed | S::PartyLeft(_)
                if self.window.as_ref().is_some_and(|w| w.kind == crate::windows::Kind::Party) =>
            {
                self.window = None;
            }
            S::ExchangeAsked { kind, .. } if *kind == retro_protocol::inventory::EXCHANGE_PLAYER => {
                self.window = Some(crate::windows::Window::open(crate::windows::Kind::Trade, game).0);
            }
            S::ExchangeEnded(_) | S::ExchangeRefused(_)
                if self.window.as_ref().is_some_and(|w| {
                    use crate::windows::Kind;
                    matches!(w.kind, Kind::Shop | Kind::Trade | Kind::Bank | Kind::Craft)
                }) =>
            {
                self.window = None;
            }
            _ => {}
        }
        match m {
            S::LoginKey(k) => {
                self.key = Some(k.clone());
                match cipher::encrypt_password(&self.password, k) {
                    Ok(password) => {
                        out.push(Request::Send(C::Version(self.version.clone())));
                        out.push(Request::Send(C::Account(self.account.clone())));
                        out.push(Request::Send(C::Password(password)));
                        out.push(Request::Send(C::RequestQueue));
                    }
                    Err(e) => self.notice = Some(texts::password_error(&e)),
                }
            }
            S::AccountRefused { reason: 'r', .. } => {
                // the account has no nickname yet (or the one sent is the account name)
                if self.screen == Screen::Nickname {
                    self.notice = Some(texts::NICKNAME_EQUALS_ACCOUNT.into());
                } else {
                    self.screen = Screen::Nickname;
                    self.new_name.clear();
                    self.focus = Some(Role::Name);
                    self.notice = Some(texts::CHOOSE_A_NICKNAME.into());
                }
            }
            S::AccountRefused { reason: 's', .. } if self.screen == Screen::Nickname => {
                self.notice = Some(texts::NICKNAME_REFUSED.into());
            }
            S::AccountRefused { reason, detail } => {
                self.screen = Screen::Input;
                self.queue = None;
                self.notice = Some(texts::login_refusal(*reason, detail));
            }
            S::Queue(v) => {
                let n = |i: usize| v.get(i).and_then(|x| x.parse::<u32>().ok()).unwrap_or(0);
                let (pos, total) = (n(0), n(1));
                if pos > 0 {
                    self.queue = Some((pos, total));
                    self.screen = Screen::Queue;
                }
            }
            S::ServerStatuses(v) => {
                // the screen has few slots: the servers that are up come first (stable), so they are seen and the
                // default choice is one that accepts the entry
                self.servers = v.clone();
                self.servers.sort_by_key(|s| s.state != 1);
            }
            S::AccountAccepted { .. } => out.push(Request::Send(C::RequestServers)),
            S::AccountServers { .. } => {
                self.screen = Screen::Servers;
                self.queue = None;
                self.notice = None;
                // the saved server if it is up, else the first one that is up
                self.selected = self
                    .preferred_server
                    .and_then(|p| self.servers.iter().position(|s| s.id == p && s.state == ONLINE))
                    .unwrap_or_else(|| self.first_online());
                if let (Some(_), 1) = (self.preferred_server, self.servers.len()) {
                    out.extend(self.press(Role::Enter));
                }
            }
            S::ServerRefused(m) => {
                self.notice = Some(if m == "d" { texts::SERVER_STARTING.into() } else { texts::server_refused(m) })
            }
            S::GameAddress { host, port, ticket } => {
                self.ticket = Some(ticket.clone());
                out.push(Request::ConnectGame { host: host.clone(), port: *port });
            }
            S::GameHello => {
                if let Some(b) = self.ticket.clone() {
                    out.push(Request::Send(C::SendTicket(b)));
                }
            }
            S::TicketAccepted(_) => out.push(Request::Send(C::RequestRegionalVersion)),
            S::TicketRefused => {
                self.create_after_select = false;
                self.screen = Screen::Input;
                self.notice = Some(texts::TICKET_REFUSED.into());
            }
            S::RegionalVersion(_) => out.push(Request::Send(C::RequestCharacters)),
            S::CharacterList { characters, .. } => {
                self.characters = characters.clone();
                self.selected = self.characters.iter().position(|p| p.name == self.new_name).unwrap_or(0);
                if std::mem::take(&mut self.create_after_select) {
                    self.screen = Screen::Creation;
                    self.focus = Some(Role::Name);
                } else {
                    self.screen = Screen::Characters;
                }
            }
            S::CreationRefused(r) => self.notice = Some(texts::creation_refused(r)),
            S::DeletionRefused => self.notice = Some(texts::DELETION_REFUSED.into()),
            S::SelectedCharacter(_) => {
                self.screen = Screen::Game;
                out.extend(game.apply(m).into_iter().map(Request::Game));
                out.push(Request::Send(C::CreateGame(1)));
            }
            S::SelectionRefused => self.notice = Some(texts::SELECTION_REFUSED.into()),
            _ => {
                out.extend(game.apply(m).into_iter().map(Request::Game));
                if let Some(w) = &mut self.window {
                    w.message(m, game);
                }
            }
        }
        out
    }

    // ------------------------------------------------------------ drawing

    /// The whole scene: the current screen (with the map, in game).
    pub fn scene(&self, game: &GameState, rec: Option<&mut Resources>) -> Scene {
        let mut rec = rec;
        let mut c = match (self.screen, rec.as_deref_mut()) {
            (Screen::Game, Some(r)) => {
                let mut c = game.scene(r, WIDTH, HEIGHT, (0.0, 0.0));
                crate::effects::draw(&mut c, r, game);
                if !self.game_bar_from_pack(&mut c, game, r) {
                    self.game_panel(&mut c, game, r);
                }
                self.menus.draw(&mut c, r, game);
                let inventory =
                    self.window.as_ref().filter(|w| w.kind == crate::windows::Kind::Inventory).and_then(|w| {
                        let origin = self.window_layouts.iter().find(|(k, _)| *k == w.kind)?.1.template?.1;
                        Some((origin, w.picked_item))
                    });
                let exchange = self.window.as_ref().is_some_and(|w| {
                    use crate::windows::Kind;
                    matches!(w.kind, Kind::Shop | Kind::Trade | Kind::Bank | Kind::Craft)
                });
                let now_ms = self.started.elapsed().as_millis() as u64;
                self.items.draw(
                    &mut c,
                    r,
                    game,
                    crate::items_ui::Context { now_ms, exchange, inventory, pointer: self.pointer },
                );
                self.panels.draw(&mut c, r, game);
                self.travel.draw(&mut c, r, game);
                self.help.draw(&mut c, r, game, self.pointer);
                self.results.draw(&mut c, r, game);
                let ctx =
                    crate::rest_ui::Context { servers: &self.servers, characters: &self.characters, queue: self.queue };
                self.rest.draw(&mut c, r, game, &ctx);
                if let Some(w) = &self.window {
                    let layout = self.window_layouts.iter().find(|(k, _)| *k == w.kind).map(|(_, l)| l);
                    let layout = layout.filter(|_| crate::windows::from_pack_now(w.kind, game));
                    w.draw(&mut c, r, game, layout);
                }
                *self.dialog_boxes.borrow_mut() = crate::dialog::draw(&mut c, r, game);
                *self.menu_boxes.borrow_mut() = crate::dialog::draw_menu(&mut c, r, game);
                *self.gather_boxes.borrow_mut() = crate::dialog::draw_gather_menu(&mut c, r, game);
                crate::dialog::draw_gather_bar(&mut c, game);
                *self.level_up_ok.borrow_mut() = crate::dialog::draw_level_up(&mut c, game);
                c
            }
            _ => Scene::new(WIDTH, HEIGHT, [24, 28, 36, 255]),
        };
        let ui = |depth| DrawOrder { layer: layer::UI, depth };
        let text = |c: &mut Scene, x: f32, y: f32, t: &str, color: [u8; 4], p: i64| {
            c.push(ui(p), Drawing::Text { x, y, text: t.to_owned(), color, scale: 1 })
        };
        if self.screen != Screen::Game {
            let l = self.layout(self.screen);
            let (drawn, carousel) = match (l.template, rec) {
                (Some((name, origin)), Some(r)) => {
                    let fills = self.login_fills(&l, r);
                    let drawn = template::draw(&mut c, r, name, origin, &fills, 0).is_some();
                    // the classes of the creation turn in the carousel of the original, not in a list
                    let carousel = drawn
                        && self.screen == Screen::Creation
                        && crate::creation_ui::draw(&mut c, r, &self.breeds, self.breed, self.gender, &self.new_colors);
                    (drawn, carousel)
                }
                _ => (false, false),
            };
            self.reserve_screen(&mut c, &l, drawn, carousel);
        }
        if let Some(a) = &self.notice {
            text(&mut c, 20.0, HEIGHT as f32 - 20.0, a, [255, 200, 120, 255], 20);
        }
        c
    }

    /// What goes into the components of the login screens drawn from the pack.
    fn login_fills(&self, l: &ScreenLayout, rec: &mut Resources) -> Fills {
        let mut f = Fills::default();
        l.fixed_fills(&mut f);
        let mut also_hidden: Vec<String> = Vec::new();
        // fills by template path, set after the role fills
        let mut extra: Vec<(&str, Fill)> = Vec::new();
        let mut set = |r: Role, x: Fill| {
            for (_, p) in l.paths.iter().filter(|(role, _)| *role == r) {
                f.set(p, x.clone());
            }
        };
        let focused = |r: Role| self.focus == Some(r);
        match self.screen {
            Screen::Input => {
                set(Role::Account, Fill::Text(self.account.clone()));
                set(Role::Password, Fill::Text("*".repeat(self.password.chars().count())));
                set(Role::Register, Fill::Shift(ui_roles::REGISTER_BAND_SHIFT.0, ui_roles::REGISTER_BAND_SHIFT.1));
                for r in [Role::Account, Role::Password] {
                    if focused(r) {
                        set(r, Fill::Focused);
                    }
                }
            }
            Screen::Servers => {
                for i in 0..ui_roles::SLOTS {
                    match self.servers.get(usize::from(i)) {
                        Some(s) => {
                            if let Some(slot) = l.path(Role::Slot(i)) {
                                // the highlight (`clipe#1`) shows on the chosen card only
                                for part in ui_roles::server_card_hides(usize::from(i) == self.selected) {
                                    if let Some(p) = template::resolve(rec, ui_roles::SERVER_SLOT, part) {
                                        also_hidden.push(format!("{slot}/{p}"));
                                    }
                                }
                            }
                            set(Role::SlotEmpty(i), Fill::Hidden);
                            set(Role::SlotName(i), Fill::Text(texts::server_name(s.id)));
                            set(Role::SlotInfo(i), Fill::Text(texts::server_state(s.state == 1)));
                            if let Some(art) = crate::windows::server_art(rec, s.id.0) {
                                set(Role::SlotPicture(i), Fill::PiecesAtOrigin(vec![art]));
                            }
                        }
                        None => {
                            set(Role::Slot(i), Fill::Hidden);
                        }
                    }
                }
            }
            Screen::Characters => {
                // parts of a slot, by their path inside the slot template
                let part = |rec: &mut Resources, sel: &str| template::resolve(rec, ui_roles::CHARACTER_SLOT, sel);
                let unknown = part(rec, ui_roles::SLOT_UNKNOWN);
                let highlight = part(rec, ui_roles::SLOT_HIGHLIGHT);
                let special: Vec<String> = ui_roles::SLOT_SPECIAL.iter().filter_map(|s| part(rec, s)).collect();
                for i in 0..ui_roles::SLOTS {
                    let slot = l.path(Role::Slot(i)).map(str::to_owned);
                    let mut hide = |part: &Option<String>| {
                        if let (Some(s), Some(p)) = (&slot, part) {
                            f.set(&format!("{s}/{p}"), Fill::Hidden);
                        }
                    };
                    for s in &special {
                        hide(&Some(s.clone()));
                    }
                    let ch = self.characters.get(usize::from(i));
                    if ch.is_some() {
                        hide(&unknown);
                    }
                    if ch.is_none() || usize::from(i) != self.selected {
                        hide(&highlight);
                    }
                    let mut set = |r: Role, x: Fill| {
                        if let Some(p) = l.path(r) {
                            f.set(p, x);
                        }
                    };
                    match ch {
                        Some(ch) => {
                            set(Role::SlotName(i), Fill::Text(ch.name.clone()));
                            set(Role::SlotInfo(i), Fill::Text(texts::level(ch.level)));
                            let scale = ui_roles::PEDESTAL_SCALE;
                            if let Some(p) = crate::windows::sprite_standing(rec, ch.sprite.0, &ch.colors, scale) {
                                set(Role::SlotPicture(i), Fill::PiecesAtOrigin(vec![p]));
                            }
                            // the slot's own highlight shows the selection; without one in the template, a frame
                            if usize::from(i) == self.selected && highlight.is_none() {
                                set(Role::Slot(i), Fill::Selected);
                            }
                            if self.pending_delete == Some(ch.id) {
                                set(Role::SlotDelete(i), Fill::Pressed);
                            }
                        }
                        None => {
                            set(Role::SlotDelete(i), Fill::Hidden);
                        }
                    }
                }
            }
            Screen::Creation | Screen::Nickname => {
                if self.screen == Screen::Creation {
                    if let Some(b) = rec.lang.breeds.get(&u32::from(self.breed)) {
                        set(Role::SlotName(0), Fill::Text(b.long_name.clone()));
                        // the short description of the class under its name, and its symbol beside it
                        extra.push((CREATION_DESCRIPTION, Fill::Text(b.short_description.clone())));
                        for (i, p) in crate::creation_ui::COLOR_BUTTONS.iter().enumerate() {
                            extra.push((p, if i == self.color_slot { Fill::Pressed } else { Fill::Released }));
                        }
                    }
                    let symbol = format!("ilustracoes/symbols/{}", self.breed);
                    if let Some(p) = crate::windows::fitted_art(rec, &symbol, CREATION_SYMBOL_SIDE) {
                        extra.push((CREATION_SYMBOL, Fill::Pieces(vec![p])));
                    }
                    // the figure of a breed: ten times its number, plus one for the female one
                    let sprite = u32::from(self.breed) * 10 + u32::from(self.gender == Gender::Female);
                    let colors = self.new_colors;
                    if let Some(mut p) = crate::windows::sprite_standing(rec, sprite, &colors, ui_roles::PEDESTAL_SCALE)
                    {
                        // the viewer centers its content: the feet go a little below the center of the box
                        p.y += 32.0;
                        set(Role::SlotPicture(0), Fill::Pieces(vec![p]));
                    }
                }
                set(Role::Name, Fill::Text(self.new_name.clone()));
                if focused(Role::Name) {
                    set(Role::Name, Fill::Focused);
                }
            }
            Screen::Queue => {
                if let Some((p, t)) = self.queue {
                    set(Role::Info, Fill::Text(texts::queue_position(p, t)));
                }
            }
            Screen::Game => {}
        }
        for p in &also_hidden {
            f.set(p, Fill::Hidden);
        }
        for (p, x) in extra {
            f.set(p, x);
        }
        f
    }

    /// The reserve: plain panels (all of them without a template; only what the template lacks with one).
    fn reserve_screen(&self, c: &mut Scene, l: &ScreenLayout, template_drawn: bool, carousel: bool) {
        let ui = |depth| DrawOrder { layer: layer::UI, depth };
        let text = |c: &mut Scene, x: f32, y: f32, t: &str, color: [u8; 4], p: i64| {
            c.push(ui(p), Drawing::Text { x, y, text: t.to_owned(), color, scale: 1 })
        };
        let title = match self.screen {
            Screen::Input => texts::LOGIN_TITLE,
            Screen::Servers => texts::SERVERS_TITLE,
            Screen::Characters => texts::CHARACTERS_TITLE,
            Screen::Creation => texts::CREATION_TITLE,
            Screen::Nickname => texts::NICKNAME_TITLE,
            Screen::Queue => texts::QUEUE_TITLE,
            Screen::Game => "",
        };
        if !template_drawn {
            text(c, 271.0, 80.0, title, [240, 220, 160, 255], 3);
            if let (Screen::Queue, Some((p, t))) = (self.screen, self.queue) {
                text(c, 271.0, 250.0, &texts::queue_position(p, t), [255, 255, 255, 255], 3);
            }
        }
        for (p, k) in &l.widgets {
            // with a template, the reserve only draws the roles the template does not have
            if template_drawn && l.path(*p).is_some() {
                continue;
            }
            if !matches!(p, Role::Account | Role::Password | Role::Name | Role::Enter | Role::Create | Role::Back)
                && !matches!(p, Role::List | Role::Breeds)
            {
                continue;
            }
            if carousel && *p == Role::Breeds {
                continue;
            }
            let focus = self.focus == Some(*p);
            let background = match p {
                Role::Enter | Role::Create | Role::Back => [90, 110, 60, 255],
                _ if focus => [70, 70, 90, 255],
                _ => [48, 50, 62, 255],
            };
            c.push(ui(1), Drawing::Rect { x: k.x, y: k.y, width: k.w, height: k.h, color: background });
            let (label, value) = match p {
                Role::Account => (texts::ACCOUNT_LABEL, self.account.clone()),
                Role::Password => (texts::PASSWORD_LABEL, "*".repeat(self.password.chars().count())),
                Role::Name => (texts::NAME_LABEL, self.new_name.clone()),
                Role::Enter => (
                    "",
                    if self.screen == Screen::Characters {
                        texts::PLAY_BUTTON.into()
                    } else {
                        texts::ENTER_BUTTON.into()
                    },
                ),
                Role::Create => ("", texts::CREATE_BUTTON.into()),
                Role::Back => ("", texts::BACK_BUTTON.into()),
                _ => ("", String::new()),
            };
            if !label.is_empty() {
                text(c, k.x - 60.0, k.y + 7.0, label, [200, 200, 210, 255], 2);
            }
            let cursor = if focus { "_" } else { "" };
            text(c, k.x + 6.0, k.y + (k.h - 8.0) / 2.0, &format!("{value}{cursor}"), [255, 255, 255, 255], 2);
            if matches!(p, Role::List | Role::Breeds) {
                let lines: Vec<String> = match (self.screen, p) {
                    (Screen::Servers, _) => {
                        self.servers.iter().map(|s| texts::server_row(s.id, s.state == 1)).collect()
                    }
                    (Screen::Characters, _) => {
                        self.characters.iter().map(|p| texts::character_row(&p.name, p.level)).collect()
                    }
                    _ => self.breeds.iter().map(|b| b.1.clone()).collect(),
                };
                let sel = if *p == Role::Breeds {
                    self.breeds.iter().position(|b| b.0 == self.breed).unwrap_or(0)
                } else {
                    self.selected
                };
                for (i, t) in lines.iter().enumerate() {
                    let y = k.y + i as f32 * LINE_HEIGHT;
                    if y + LINE_HEIGHT > k.y + k.h {
                        break;
                    }
                    if i == sel {
                        c.push(
                            ui(2),
                            Drawing::Rect { x: k.x, y, width: k.w, height: LINE_HEIGHT, color: [90, 90, 130, 255] },
                        );
                    }
                    text(c, k.x + 6.0, y + 5.0, t, [235, 235, 235, 255], 3);
                }
            }
        }
    }

    /// Game bar drawn from the pack (`UI_Banner`, and `UI_Timeline` in a fight). False when the pack lacks it.
    fn game_bar_from_pack(&self, c: &mut Scene, game: &GameState, rec: &mut Resources) -> bool {
        let Some(l) = self.layout_ref(Screen::Game) else { return false };
        let Some((name, origin)) = l.template else { return false };
        let mut f = Fills::default();
        l.fixed_fills(&mut f);
        // the chat mold is drawn on its own by the menus, with the filters of the chat box
        if self.menus.draws_chat() {
            f.set("_cChat", Fill::Hidden);
        }
        let mut set = |r: Role, x: Fill| {
            for (_, p) in l.paths.iter().filter(|(role, _)| *role == r) {
                f.set(p, x.clone());
            }
        };
        // chat: last lines, and the speech field
        // the newest lines; the chat box breaks the long ones into rows, so keep more lines than fit on one row each
        let lines: Vec<String> = game.chat.iter().rev().take(20).rev().map(crate::state::ChatLine::shown).collect();
        set(Role::ChatLog, Fill::Lines { lines, selected: None });
        set(Role::ChatInput, Fill::Text(self.chat.clone()));
        if self.chat_focused {
            set(Role::ChatInput, Fill::Focused);
        }
        // life, AP, MP (in a fight, the fighter's)
        let me = game.fight.as_ref().and_then(|f| f.my_fighter());
        // the life number sits in the heart, whose text box is wider than the heart art: a four-digit life would spill
        // over the heart, so the number takes the width of the art and shrinks to fit it
        if let Some(w) = crate::template::art_width(rec, "Heart") {
            set(Role::Life, Fill::Width(w));
        }
        // the heart fills from its bottom with the share of life left (in a fight, the fighter's; out of it, the stats')
        let life = me.map(|m| (m.life, m.max_life)).or_else(|| game.stats.as_ref().and_then(|a| a.life()));
        if let Some((now, max)) = life.filter(|(_, max)| *max > 0) {
            set(Role::Gauge(crate::ui_roles::gauge::LIFE), Fill::Gauge(now as f32 / max as f32));
        }
        if let Some(m) = me {
            set(Role::Life, Fill::Text(m.life.to_string()));
            set(Role::Ap, Fill::Text(m.ap.to_string()));
            set(Role::Mp, Fill::Text(m.mp.to_string()));
        } else if let Some(a) = &game.stats {
            if let Some((v, _)) = a.life() {
                set(Role::Life, Fill::Text(v.to_string()));
            }
            if let (Some(pa), Some(pm)) = (a.ap(), a.mp()) {
                set(Role::Ap, Fill::Text(pa.value().to_string()));
                set(Role::Mp, Fill::Text(pm.value().to_string()));
            }
        }
        // fight buttons only in a fight
        match &game.fight {
            Some(fs) => {
                // the skins of these two buttons carry their own drawing (arrows, flag): no text over them
                if let (Some(end), true) = (fs.turn_ends_ms, fs.my_turn()) {
                    let left = end.saturating_sub(game.now_ms) as f32;
                    set(Role::Chrono, Fill::Gauge(left / 30_000.0));
                }
            }
            None => {
                set(Role::EndTurn, Fill::Hidden);
                set(Role::GiveUp, Fill::Hidden);
            }
        }
        // spell bar: the spell icon (or the first letters of its name) in each slot
        let selected = game.fight.as_ref().and_then(|f| f.selected_spell);
        // the weapon place: the icon of the worn weapon (empty for the fist, as in the game)
        let weapon = game.items.values().find(|i| i.position == Some(retro_protocol::inventory::slot::WEAPON));
        if let Some(icon) = weapon.and_then(|w| crate::windows::item_icon(rec, w.model, 24.0)) {
            set(Role::Weapon, Fill::Pieces(vec![icon]));
        }
        if selected == Some(crate::fight::WEAPON) {
            set(Role::Weapon, Fill::Selected);
        }
        // the two tabs: the page in view is pressed; their size is set here, the template leaves it at zero
        // the tabs are a strip on the right of the seventh column of slots: the box starts where the slots end
        let (tab_w, tab_h) = ui_roles::SHORTCUT_TAB_SIZE;
        for role in [Role::TabSpells, Role::TabItems] {
            set(role, Fill::Shift(-tab_w, 0.0));
            set(role, Fill::Size(tab_w, tab_h));
        }
        let items_page = game.shortcut_tab == crate::state::ShortcutTab::Items;
        set(Role::TabSpells, if items_page { Fill::Released } else { Fill::Pressed });
        set(Role::TabItems, if items_page { Fill::Pressed } else { Fill::Released });
        for slot in 1..=ui_roles::SHORTCUTS {
            // the items page shows the model of each item place, the spells page the spell of each slot
            if items_page {
                if let Some((model, _)) = game.shortcuts.get(&u32::from(slot)) {
                    if let Some(p) = crate::windows::item_icon(rec, *model, 24.0) {
                        set(Role::Shortcut(slot), Fill::Pieces(vec![p]));
                    }
                }
                continue;
            }
            if let Some(sp) = game.spells.iter().find(|f| f.in_bar() == Some(slot)) {
                match crate::windows::spell_icon(rec, sp.id) {
                    Some(p) => set(Role::Shortcut(slot), Fill::Pieces(vec![p])),
                    None => {
                        let name = rec.lang.spells.get(&sp.id).map_or_else(|| sp.id.to_string(), |x| x.name.clone());
                        set(Role::Shortcut(slot), Fill::Text(name.chars().take(3).collect()));
                    }
                }
                if Some(sp.id) == selected {
                    set(Role::Shortcut(slot), Fill::Selected);
                }
            }
        }
        // the chat mold sits in the bar at its own depth: the parts of the bar that are above it (the heart, the AP and MP
        // circle, the chrono) must be drawn over the chat, which the menus draw at depth 2
        let above: Vec<String> = match (self.menus.draws_chat(), rec.template(name)) {
            (true, Some(t)) => {
                let chat = t.components.iter().find(|x| x.name.as_deref() == Some("_cChat")).map(|x| x.depth);
                chat.map_or_else(Vec::new, |d| {
                    t.components.iter().filter(|x| x.depth > d).map(template::segment).collect()
                })
            }
            _ => Vec::new(),
        };
        let mut under = f.clone();
        for path in &above {
            under.set(path, Fill::Hidden);
        }
        if template::draw(c, rec, name, origin, &under, 0).is_none() {
            return false;
        }
        if !above.is_empty() {
            let mut over = f.clone();
            for x in rec.template(name).iter().flat_map(|t| t.components.iter()) {
                let path = template::segment(x);
                if !above.contains(&path) {
                    over.set(&path, Fill::Hidden);
                }
            }
            template::draw(c, rec, name, origin, &over, BAR_OVER_CHAT_DEPTH);
        }
        if let Some(fs) = &game.fight {
            crate::windows::timeline(c, rec, game, fs);
            *self.challenge_button.borrow_mut() = crate::windows::challenges(c, rec, fs, !self.challenges_closed);
            if let Some(p) = self.pointer {
                // the card of a challenge under the pointer comes first (none while the column is closed); a fighter
                // card otherwise
                if self.challenges_closed || !crate::windows::challenge_card(c, rec, fs, p) {
                    crate::windows::fighter_card(c, rec, game, fs, p);
                }
            }
        }
        // map name over the map, top left; out of a fight the `UI_MapInfos` mold already shows it, and in a fight the
        // line starts past the row of map controls so that none of them covers its first letters
        if let Some(m) = game.map.as_ref().filter(|_| game.fight.is_some()) {
            let place = rec
                .lang
                .maps
                .describe(m.id)
                .map(|(n, x, y)| format!("{n} [{x},{y}]"))
                .unwrap_or_else(|| texts::map_by_number(m.id));
            c.push(
                DrawOrder { layer: layer::UI, depth: 1 },
                Drawing::Text { x: MAP_NAME_X, y: 6.0, text: place, color: [255, 255, 255, 255], scale: 1 },
            );
        }
        true
    }

    /// Reserve bottom panel in game (no pack template): chat, speech field, stats and spell bar.
    fn game_panel(&self, c: &mut Scene, game: &GameState, rec: &Resources) {
        let ui = |depth| DrawOrder { layer: layer::UI, depth };
        let y0 = MAP_HEIGHT;
        c.push(
            ui(0),
            Drawing::Rect { x: 0.0, y: y0, width: WIDTH as f32, height: HEIGHT as f32 - y0, color: [30, 30, 38, 255] },
        );
        for (i, l) in game.chat.iter().rev().take(6).enumerate() {
            c.push(
                ui(1),
                Drawing::Text {
                    x: 8.0,
                    y: y0 + 88.0 - i as f32 * 12.0,
                    text: l.shown(),
                    color: [220, 220, 220, 255],
                    scale: 1,
                },
            );
        }
        let field_color = if self.chat_focused { [60, 60, 80, 255] } else { [44, 44, 54, 255] };
        c.push(ui(1), Drawing::Rect { x: 4.0, y: y0 + 102.0, width: 380.0, height: 16.0, color: field_color });
        c.push(
            ui(2),
            Drawing::Text {
                x: 8.0,
                y: y0 + 106.0,
                text: format!("> {}_", self.chat),
                color: [255, 255, 255, 255],
                scale: 1,
            },
        );
        let mut lines = Vec::new();
        if let Some(a) = &game.stats {
            if let Some((v, m)) = a.life() {
                lines.push(texts::life(v, m));
            }
            if let (Some(pa), Some(pm)) = (a.ap(), a.mp()) {
                lines.push(texts::ap_mp(pa.value(), pm.value()));
            }
            if let Some(k) = a.kamas() {
                lines.push(texts::kamas(k));
            }
        }
        if let Some((u, m)) = game.pods {
            lines.push(texts::pods(u, m));
        }
        if let Some(m) = &game.map {
            let place = rec
                .lang
                .maps
                .describe(m.id)
                .map(|(n, x, y)| format!("{n} [{x},{y}]"))
                .unwrap_or_else(|| texts::map_by_number(m.id));
            lines.insert(0, place);
        }
        // fight: phase or turn, time left, my AP/MP and the fighters with their life replace the stat lines (C19)
        if let Some(f) = &game.fight {
            let name = |id: i64| game.actors.get(&id).map_or_else(|| id.to_string(), |a| a.name.clone());
            let head = match f.phase {
                crate::fight::FightPhase::Placement => texts::FIGHT_PLACEMENT.to_owned(),
                crate::fight::FightPhase::Ended => texts::FIGHT_ENDED.to_owned(),
                _ if f.my_turn() => texts::FIGHT_MY_TURN.to_owned(),
                _ => f.current.map(|c| texts::fight_turn_of(&name(c))).unwrap_or_default(),
            };
            let left = f.turn_ends_ms.map(|e| texts::fight_seconds_left(e.saturating_sub(game.now_ms) / 1000));
            let mut rows = vec![head];
            rows.extend(left);
            // the end of the fight: my experience (the bar of my level) and kamas, from the server's end text
            if let Some(mine) = f.end.as_ref().and_then(|e| e.entries.iter().find(|x| x.id == f.me)) {
                rows.push(texts::fight_xp_won(mine.xp_won, mine.xp, mine.xp_min, mine.xp_max));
                rows.push(texts::fight_kamas_won(mine.kamas_won));
            }
            // the winners and losers with what each won (C19)
            if let Some(end) = crate::fight_panel::FightPanel::build(f, None, None, game.now_ms).end {
                rows.extend(
                    end.lines(|m| {
                        rec.lang.items.items.get(&m).map_or_else(|| texts::item_model(m), |x| x.name.clone())
                    }),
                );
            }
            if let Some(me) = f.my_fighter() {
                rows.push(texts::ap_mp(me.ap, me.mp));
            }
            let order: Vec<i64> =
                if f.order.is_empty() { f.fighters.keys().copied().collect() } else { f.order.clone() };
            for id in order {
                if let Some(x) = f.fighters.get(&id).filter(|x| !x.dead) {
                    rows.push(texts::fighter_row(&name(id), x.life, x.max_life, f.current == Some(id)));
                }
            }
            lines = rows;
        }
        for (i, l) in lines.iter().enumerate() {
            c.push(
                ui(1),
                Drawing::Text {
                    x: 400.0,
                    y: y0 + 8.0 + i as f32 * 12.0,
                    text: l.clone(),
                    color: [230, 230, 180, 255],
                    scale: 1,
                },
            );
        }
        let selected = game.fight.as_ref().and_then(|f| f.selected_spell);
        for slot in 1..=10u8 {
            let x = 400.0 + f32::from(slot - 1) * 33.0;
            let y = y0 + 84.0;
            if game.spells.iter().any(|f| f.in_bar() == Some(slot) && Some(f.id) == selected) {
                c.push(
                    ui(1),
                    Drawing::Rect { x: x - 2.0, y: y - 2.0, width: 34.0, height: 34.0, color: [240, 200, 80, 255] },
                );
            }
            c.push(ui(1), Drawing::Rect { x, y, width: 30.0, height: 30.0, color: [56, 56, 70, 255] });
            if let Some(f) = game.spells.iter().find(|f| f.in_bar() == Some(slot)) {
                let name = rec.lang.spells.get(&f.id).map_or_else(|| f.id.to_string(), |x| x.name.clone());
                let short: String = name.chars().take(3).collect();
                c.push(
                    ui(2),
                    Drawing::Text { x: x + 3.0, y: y + 11.0, text: short, color: [255, 255, 255, 255], scale: 1 },
                );
            }
        }
    }
}

#[cfg(test)]
mod breed_tests {
    use super::*;

    /// Without a pack the creation screen offers the numbers 1 to 12; the list is the one the screen draws and clicks.
    #[test]
    fn the_creation_list_without_data_is_the_numbered_range() {
        let ui = Ui::new(None);
        assert_eq!(ui.breeds.len(), usize::from(BREEDS));
        assert_eq!(ui.breeds[0], (1, texts::breed_by_number(1)));
        assert_eq!(ui.breed, 1);
        assert_eq!(breed_list(None), ui.breeds);
    }
}

#[cfg(test)]
mod shortcut_tab_tests {
    use super::*;

    #[test]
    fn each_tab_of_the_bar_opens_its_page_and_the_other_roles_open_none() {
        use crate::state::ShortcutTab;
        assert_eq!(tab_page(Role::TabSpells), Some(ShortcutTab::Spells));
        assert_eq!(tab_page(Role::TabItems), Some(ShortcutTab::Items));
        assert_eq!(tab_page(Role::Shortcut(3)), None, "a slot is not a tab");
    }
}
