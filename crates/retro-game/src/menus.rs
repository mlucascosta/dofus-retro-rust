//! Chat, main menu, options, keyboard shortcuts, door code and the mobile shortcut bar (C18): the screens that are not
//! windows of the character. Each one is a **data table** (template of the pack, controls by selector), a **layout**
//! measured from the template, and a **state** that answers a control with an [`Action`]; nothing here opens a window
//! or draws. Specification: `ESPECIFICACOES/16-interface-do-pacote.md` §8.
//!
//! Which control is which, the options of each tab and their default values are **to be checked** by the author
//! (the template gives the places and the lang gives the names; the rest was not confirmed).

use crate::resources::Resources;
use crate::template::{self, Fill, Fills, ItemRow, Placed, ITEM_ROW};
use crate::texts;
use retro_data::typed_lang::Shortcuts;
use std::collections::BTreeMap;

/// A box on the screen: x, y, width, height.
pub type Rect = (f32, f32, f32, f32);

/// Every template of the pack these screens use, whole screens and parts (34). Checked against the pack by
/// `tests/menus.rs` (each one opens and measures).
pub const MOLDS: [&str; 34] = [
    "Chat",
    "ChatFilters",
    "Smileys",
    "UI_ChatCautionIcon",
    "FilterIcon0",
    "MouseShortcuts",
    "UI_Options",
    "UI_MainMenu",
    "UI_MainMenuBugs",
    "UI_MainMenuCross",
    "UI_MainMenuHelp",
    "UI_MainMenuOptions",
    "UI_MainMenuSubscribe",
    "UI_Shortcuts",
    "UI_ShortcutsItem",
    "UI_ShortcutsChatReplacementPanelEffectsItem",
    "UI_ShortcutsPanelContainerBackground",
    "UI_ShortcutsPanelContainerBorder",
    "UI_ShortcutsPanelContainerHighlight",
    "UI_KeyCode",
    "UI_KeyCodeContainer",
    "UI_KeyCodeHighlight",
    "UI_KeyCodeSymbol0",
    "UI_KeyCodeSymbol1",
    "UI_KeyCodeSymbol2",
    "UI_KeyCodeSymbol3",
    "UI_KeyCodeSymbol4",
    "UI_KeyCodeSymbol5",
    "UI_KeyCodeSymbol6",
    "UI_KeyCodeSymbol7",
    "UI_KeyCodeSymbol8",
    "UI_KeyCodeSymbol9",
    "UI_KeyCodeSymbolContainer",
    "UI_KeyCodeSymbolHighlight",
];

/// The screens of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Chat,
    Smileys,
    Options,
    MainMenu,
    Shortcuts,
    KeyCode,
    SlotBar,
}

/// What can be clicked on these screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// Chat: open or close, the smiley panel, sit down, a filter (by its number), a special button (1 or 2), the
    /// command help, the text area, the panel of smileys inside it.
    ChatToggle,
    ChatSmileys,
    ChatSitDown,
    ChatFilter(u8),
    ChatSpecial(u8),
    ChatHelp,
    ChatLines,
    SmileyPanel,
    /// Smileys: the two grids.
    SmileyGrid,
    EmoteGrid,
    /// Options and shortcuts: tabs, close (the cross), the confirm button, the default button, the list, the bar.
    Tab(u8),
    Close,
    Confirm,
    Default,
    List,
    Scroll,
    /// Shortcuts: the keyboard choice.
    Keyboards,
    /// Main menu.
    MenuOptions,
    MenuQuit,
    MenuHelp,
    MenuBugs,
    MenuSubscribe,
    /// Door code: a symbol (0 to 9), validate, no code, the line of the typed code, the question.
    Symbol(u8),
    Validate,
    NoCode,
    Display,
    Question,
    /// The line the eight cells of the typed code sit in.
    CodeLine,
    /// Mobile shortcut bar: a slot (1 to 14), a tab (0 spells, 1 items), the slot of the close-combat weapon.
    Slot(u8),
    SlotTab(u8),
    SlotWeapon,
}

/// One screen: its template, its controls by selector, and what the screen hides when it opens.
#[derive(Debug, Clone, Copy)]
pub struct MenuScreen {
    pub kind: Kind,
    pub template: &'static str,
    pub controls: &'static [(Control, &'static str)],
    pub hidden: &'static [&'static str],
}

pub const CHAT: MenuScreen = MenuScreen {
    kind: Kind::Chat,
    template: "Chat",
    controls: &[
        (Control::ChatToggle, "_btnOpenClose"),
        (Control::ChatSmileys, "_btnSmileys"),
        (Control::ChatSitDown, "_btnSitDown"),
        (Control::ChatSpecial(1), "_btnSpecialItem1"),
        (Control::ChatSpecial(2), "_btnSpecialItem2"),
        (Control::ChatHelp, "_btnHelpForPanel"),
        (Control::ChatLines, "ChatArea#0"),
        (Control::SmileyPanel, "_sSmileys"),
        (Control::ChatFilter(0), "_chatFilters/_btnFilter0"),
        (Control::ChatFilter(2), "_chatFilters/_btnFilter2"),
        (Control::ChatFilter(3), "_chatFilters/_btnFilter3"),
        (Control::ChatFilter(4), "_chatFilters/_btnFilter4"),
        (Control::ChatFilter(5), "_chatFilters/_btnFilter5"),
        (Control::ChatFilter(6), "_chatFilters/_btnFilter6"),
        (Control::ChatFilter(7), "_chatFilters/_btnFilter7"),
        (Control::ChatFilter(8), "_chatFilters/_btnFilter8"),
        (Control::ChatFilter(10), "_chatFilters/_btnFilter10"),
    ],
    // the smileys open on demand; the special buttons only exist for the items that name them; the help for the
    // command panel shows with the panel; the mask covers the panel that replaces the chat in a fight
    hidden: &[
        "_sSmileys",
        "_btnSpecialItem1",
        "_btnSpecialItem2",
        "_ldrSpecialItem1",
        "_ldrSpecialItem2",
        "_btnHelpForPanel",
        "_mcReplacementPanelMask",
    ],
};

pub const SMILEYS: MenuScreen = MenuScreen {
    kind: Kind::Smileys,
    template: "Smileys",
    controls: &[(Control::SmileyGrid, "_cgSmileys"), (Control::EmoteGrid, "_cgEmotes")],
    hidden: &[],
};

pub const OPTIONS: MenuScreen = MenuScreen {
    kind: Kind::Options,
    template: "UI_Options",
    controls: &[
        (Control::Tab(0), "_btnTabGeneral"),
        (Control::Tab(1), "_btnTabSound"),
        (Control::Tab(2), "_btnTabDisplay"),
        (Control::Close, "_btnClose"),
        (Control::Confirm, "_btnClose2"),
        (Control::Default, "_btnDefault"),
        (Control::List, "_mcMask"),
        (Control::Scroll, "_sbOptions"),
    ],
    hidden: &[],
};

pub const MAIN_MENU: MenuScreen = MenuScreen {
    kind: Kind::MainMenu,
    template: "UI_MainMenu",
    controls: &[
        (Control::MenuOptions, "_btnOptions"),
        (Control::MenuQuit, "_btnQuit"),
        (Control::MenuHelp, "_btnHelp"),
        (Control::MenuBugs, "Button#3"),
        (Control::MenuSubscribe, "_btnSubscribe"),
    ],
    // the bug button and the subscribe button sit in the same place: the original shows one of them
    hidden: &["_btnSubscribe"],
};

pub const SHORTCUTS: MenuScreen = MenuScreen {
    kind: Kind::Shortcuts,
    template: "UI_Shortcuts",
    controls: &[
        (Control::Close, "_btnClose"),
        (Control::Confirm, "_btnClose2"),
        (Control::Default, "_btnApplyDefault"),
        (Control::List, "List#0"),
        (Control::Keyboards, "ComboBox#0"),
    ],
    hidden: &[],
};

pub const KEY_CODE: MenuScreen = MenuScreen {
    kind: Kind::KeyCode,
    template: "UI_KeyCode",
    controls: &[
        (Control::Symbol(0), "_ctrSymbol0"),
        (Control::Symbol(1), "_ctrSymbol1"),
        (Control::Symbol(2), "_ctrSymbol2"),
        (Control::Symbol(3), "_ctrSymbol3"),
        (Control::Symbol(4), "_ctrSymbol4"),
        (Control::Symbol(5), "_ctrSymbol5"),
        (Control::Symbol(6), "_ctrSymbol6"),
        (Control::Symbol(7), "_ctrSymbol7"),
        (Control::Symbol(8), "_ctrSymbol8"),
        (Control::Symbol(9), "_ctrSymbol9"),
        (Control::Validate, "_btnValidate"),
        (Control::NoCode, "_btnNoCode"),
        (Control::Close, "_btnClose"),
        (Control::Display, "Rectangle#0"),
        (Control::Question, "TextArea#0"),
        (Control::CodeLine, "StylizedRectangle#1"),
    ],
    hidden: &[],
};

/// The two tab buttons of the bar measure zero in the template (their size is set by code), so they have no place in
/// this table; [`SlotBar::on_control`] still takes the tab from [`Control::SlotTab`].
pub const SLOT_BAR: MenuScreen = MenuScreen {
    kind: Kind::SlotBar,
    template: "MouseShortcuts",
    controls: &[
        (Control::Slot(1), "_ctr1"),
        (Control::Slot(2), "_ctr2"),
        (Control::Slot(3), "_ctr3"),
        (Control::Slot(4), "_ctr4"),
        (Control::Slot(5), "_ctr5"),
        (Control::Slot(6), "_ctr6"),
        (Control::Slot(7), "_ctr7"),
        (Control::Slot(8), "_ctr8"),
        (Control::Slot(9), "_ctr9"),
        (Control::Slot(10), "_ctr10"),
        (Control::Slot(11), "_ctr11"),
        (Control::Slot(12), "_ctr12"),
        (Control::Slot(13), "_ctr13"),
        (Control::Slot(14), "_ctr14"),
        (Control::SlotWeapon, "_ctrCC"),
    ],
    hidden: &[],
};

/// All the screens of this module.
pub const SCREENS: [&MenuScreen; 7] = [&CHAT, &SMILEYS, &OPTIONS, &MAIN_MENU, &SHORTCUTS, &KEY_CODE, &SLOT_BAR];

/// Templates of the parts: the row of the shortcuts list, the frame of a slot of the shortcut bar, the cells of the
/// door code (a typed digit, a symbol, and the frame of the picked one), the mark of a chat line that carries a
/// warning, the icon of the first chat filter, the row of the effects panel that replaces the chat in a fight.
pub const SHORTCUT_ROW: &str = "UI_ShortcutsItem";
pub const SLOT_BACKGROUND: &str = "UI_ShortcutsPanelContainerBackground";
pub const SLOT_BORDER: &str = "UI_ShortcutsPanelContainerBorder";
pub const SLOT_HIGHLIGHT: &str = "UI_ShortcutsPanelContainerHighlight";
pub const CODE_CELL: &str = "UI_KeyCodeContainer";
pub const CODE_CELL_PICKED: &str = "UI_KeyCodeHighlight";
pub const SYMBOL_CELL: &str = "UI_KeyCodeSymbolContainer";
pub const SYMBOL_CELL_PICKED: &str = "UI_KeyCodeSymbolHighlight";
pub const CHAT_CAUTION: &str = "UI_ChatCautionIcon";
pub const FILTER_ICON: &str = "FilterIcon0";
pub const EFFECT_ROW: &str = "UI_ShortcutsChatReplacementPanelEffectsItem";
/// Template of the symbol `n` of the door code (the art of the button).
pub fn symbol_template(n: u8) -> String {
    format!("UI_KeyCodeSymbol{}", n.min(9))
}
/// Icons of the main menu buttons, in the order options, quit, help, bugs, subscribe.
pub const MENU_ICONS: [&str; 5] =
    ["UI_MainMenuOptions", "UI_MainMenuCross", "UI_MainMenuHelp", "UI_MainMenuBugs", "UI_MainMenuSubscribe"];

// ---------------------------------------------------------------- layout

/// A screen measured from its template: where each control is.
#[derive(Debug, Clone)]
pub struct MenuLayout {
    pub kind: Kind,
    pub template: &'static str,
    pub origin: (f32, f32),
    placed: Vec<Placed>,
    controls: Vec<(Control, String)>,
    hidden: Vec<String>,
}

impl MenuLayout {
    /// The screen `screen` with its origin at `origin`; `None` when the pack lacks its template.
    pub fn from_pack(rec: &mut Resources, screen: &MenuScreen, origin: (f32, f32)) -> Option<Self> {
        let placed = template::measure(rec, screen.template, origin, &Fills::default())?;
        let controls = screen
            .controls
            .iter()
            .filter_map(|(c, sel)| Some((*c, template::resolve(rec, screen.template, sel)?)))
            .collect();
        let hidden = screen.hidden.iter().filter_map(|sel| template::resolve(rec, screen.template, sel)).collect();
        Some(MenuLayout { kind: screen.kind, template: screen.template, origin, placed, controls, hidden })
    }

    fn is_hidden(&self, path: &str) -> bool {
        self.hidden.iter().any(|h| path == h || path.starts_with(&format!("{h}/")))
    }

    /// Path of a control in the template.
    pub fn path(&self, c: Control) -> Option<&str> {
        self.controls.iter().find(|(k, _)| *k == c).map(|(_, p)| p.as_str())
    }

    /// Box of a control (also when the screen hides it).
    pub fn rect(&self, c: Control) -> Option<Rect> {
        let path = self.path(c)?;
        self.placed.iter().find(|p| p.path == path).map(|p| p.rect)
    }

    /// The control under a point, the topmost one; what the screen hides does not answer.
    pub fn control_at(&self, x: f32, y: f32) -> Option<Control> {
        self.placed.iter().rev().filter(|p| p.contains(x, y)).find_map(|p| {
            if self.is_hidden(&p.path) {
                return None;
            }
            self.controls.iter().find(|(_, q)| p.path == *q || p.path.starts_with(&format!("{q}/"))).map(|(c, _)| *c)
        })
    }

    /// Fills that hide what the screen hides.
    pub fn base_fills(&self) -> Fills {
        self.fills_showing(&[])
    }

    /// Fills that hide what the screen hides, except the controls in `shown` (a part the screen shows on demand).
    pub fn fills_showing(&self, shown: &[Control]) -> Fills {
        let keep: Vec<&str> = shown.iter().filter_map(|c| self.path(*c)).collect();
        let mut f = Fills::default();
        for h in self.hidden.iter().filter(|h| !keep.contains(&h.as_str())) {
            f.set(h, Fill::Hidden);
        }
        f
    }

    /// Every control the layout found a box for.
    pub fn controls(&self) -> impl Iterator<Item = Control> + '_ {
        self.controls.iter().map(|(c, _)| *c)
    }
}

/// What a screen asks of the game when the player acts on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Chat: expand or shrink the box, open or close the smileys, do the sit down emote, a filter changed, a
    /// smiley or an emote was picked, the help of the commands.
    ChatExpand(bool),
    ChatSmileys(bool),
    Emote(u32),
    Filter {
        filter: u8,
        on: bool,
    },
    Smiley(u32),
    ChatHelp,
    /// Main menu: open the options, leave to the character choice or the disconnect (the quit panel), the manual, the
    /// bug report, the subscription.
    OpenOptions,
    Quit,
    OpenManual,
    ReportBug,
    Subscribe,
    /// Options: an option changed, the defaults came back, the window closed.
    Option {
        key: &'static str,
        on: bool,
    },
    OptionsReset,
    Close(Kind),
    /// Shortcuts: a key was bound (action, slot 0 or 1), it was refused, the defaults are asked, they were applied.
    Bound {
        action: String,
        slot: usize,
    },
    Refused(String),
    AskDefaults(String),
    DefaultsApplied {
        keyboard: u32,
    },
    /// Door code: the code to send (`None`: no code).
    Code(Option<String>),
    /// Shortcut bar: use the slot of the tab.
    UseSlot {
        tab: u8,
        slot: u8,
    },
}

// ---------------------------------------------------------------- chat

/// The kinds of message the chat filters by (the number is the one of the filter button).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Information = 0,
    Error = 1,
    Common = 2,
    Private = 3,
    Guild = 4,
    Alignment = 5,
    Recruitment = 6,
    Trade = 7,
    Newbies = 8,
    Event = 10,
}

/// The filter buttons of the chat, left to right by their numbers (the error messages have no button).
pub const FILTER_BUTTONS: [u8; 9] = [0, 2, 3, 4, 5, 6, 7, 8, 10];

impl Filter {
    /// The filter that governs a chat channel (the character before the text of `BM` and `cM`). A channel the chat
    /// does not know counts as common.
    pub fn of_channel(channel: char) -> Filter {
        match channel {
            '#' | '$' | 'F' | 'T' => Filter::Private,
            '%' => Filter::Guild,
            '!' => Filter::Alignment,
            '?' => Filter::Recruitment,
            ':' => Filter::Trade,
            '^' => Filter::Newbies,
            _ => Filter::Common,
        }
    }
}

/// The chat box: open and expanded, the smiley panel, and which kinds of message show. At the start everything shows
/// but the trade messages (the defaults of the lang).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatBox {
    pub expanded: bool,
    pub smileys_open: bool,
    /// The option that closes the smiley panel by itself after a pick.
    pub auto_hide_smileys: bool,
    shown: [bool; 11],
}

/// The sit down emote.
pub const SIT_EMOTE: u32 = 1;

impl Default for ChatBox {
    fn default() -> Self {
        let mut shown = [true; 11];
        shown[Filter::Trade as usize] = false;
        ChatBox { expanded: false, smileys_open: false, auto_hide_smileys: false, shown }
    }
}

impl ChatBox {
    pub fn shows(&self, filter: Filter) -> bool {
        self.shown[filter as usize]
    }

    /// Whether a line from `channel` shows (errors and information are lines without a channel, the caller says which).
    pub fn shows_channel(&self, channel: char) -> bool {
        self.shows(Filter::of_channel(channel))
    }

    pub fn on_control(&mut self, c: Control) -> Vec<Action> {
        match c {
            Control::ChatToggle => {
                self.expanded = !self.expanded;
                vec![Action::ChatExpand(self.expanded)]
            }
            Control::ChatSmileys => {
                self.smileys_open = !self.smileys_open;
                vec![Action::ChatSmileys(self.smileys_open)]
            }
            Control::ChatSitDown => vec![Action::Emote(SIT_EMOTE)],
            Control::ChatHelp => vec![Action::ChatHelp],
            Control::ChatFilter(n) if FILTER_BUTTONS.contains(&n) => {
                let i = usize::from(n);
                self.shown[i] = !self.shown[i];
                vec![Action::Filter { filter: n, on: self.shown[i] }]
            }
            _ => Vec::new(),
        }
    }

    /// A smiley or an emote picked in the panel: it goes out, and the panel closes when the option says so.
    pub fn pick(&mut self, c: Control, index: usize) -> Vec<Action> {
        if !self.smileys_open {
            return Vec::new();
        }
        let action = match c {
            Control::SmileyGrid => Action::Smiley(index as u32 + 1),
            Control::EmoteGrid => Action::Emote(index as u32 + 1),
            _ => return Vec::new(),
        };
        let mut out = vec![action];
        if self.auto_hide_smileys {
            self.smileys_open = false;
            out.push(Action::ChatSmileys(false));
        }
        out
    }

    /// Fills of the chat: the smiley panel when it is open, the filter buttons drawn pressed when they are on.
    pub fn fills(&self, layout: &MenuLayout) -> Fills {
        let mut f = if self.smileys_open { layout.fills_showing(&[Control::SmileyPanel]) } else { layout.base_fills() };
        for control in layout.controls() {
            let (Control::ChatFilter(n), Some(path)) = (control, layout.path(control)) else { continue };
            f.set(path, if self.shows_filter_number(n) { Fill::Pressed } else { Fill::Released });
        }
        f
    }

    fn shows_filter_number(&self, n: u8) -> bool {
        self.shown.get(usize::from(n)).copied().unwrap_or(true)
    }
}

/// The row of the effects panel that replaces the chat in a fight: the name and the value on the first line, the
/// description under them.
pub fn effect_row(rec: &mut Resources, name: &str, value: &str, description: &str) -> Fills {
    let mut f = Fills::default();
    for (selector, text) in [("Label#0", name), ("Label#1", value), ("Label#2", description)] {
        if let Some(p) = template::resolve(rec, EFFECT_ROW, selector) {
            f.set(&p, Fill::Text(text.to_owned()));
        }
    }
    f
}

// ---------------------------------------------------------------- main menu

/// The five buttons in the corner: options, quit, help, bugs, and subscribe (which takes the place of the bug button
/// for an account that is not a subscriber; the port has no such accounts, so it stays out).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MainMenu {
    pub subscriber: bool,
}

impl MainMenu {
    pub fn on_control(&self, c: Control) -> Vec<Action> {
        match c {
            Control::MenuOptions => vec![Action::OpenOptions],
            Control::MenuQuit => vec![Action::Quit],
            Control::MenuHelp => vec![Action::OpenManual],
            Control::MenuBugs if self.subscriber => vec![Action::ReportBug],
            Control::MenuSubscribe if !self.subscriber => vec![Action::Subscribe],
            _ => Vec::new(),
        }
    }

    /// Which of the two buttons that share a place shows.
    pub fn fills(&self, layout: &MenuLayout) -> Fills {
        let (shown, hidden) = if self.subscriber {
            (Control::MenuBugs, Control::MenuSubscribe)
        } else {
            (Control::MenuSubscribe, Control::MenuBugs)
        };
        let mut f = layout.fills_showing(&[shown]);
        if let Some(p) = layout.path(hidden) {
            f.set(p, Fill::Hidden);
        }
        f
    }

    /// The tip of a button, from the lang (`MAIN_MENU_*`) or ours.
    pub fn tip(c: Control, lang: &BTreeMap<String, String>) -> Option<String> {
        let (key, own) = match c {
            Control::MenuOptions => ("MAIN_MENU_OPTIONS", texts::MENU_OPTIONS_TIP),
            Control::MenuQuit => ("MAIN_MENU_QUIT", texts::MENU_QUIT_TIP),
            Control::MenuHelp => ("MAIN_MENU_HELP", texts::MENU_HELP_TIP),
            Control::MenuBugs => ("MAIN_MENU_BUGS", texts::MENU_BUGS_TIP),
            Control::MenuSubscribe => ("MAIN_MENU_SUBSCRIBE", texts::MENU_SUBSCRIBE_TIP),
            _ => return None,
        };
        Some(lang.get(key).cloned().unwrap_or_else(|| own.to_owned()))
    }
}

// ---------------------------------------------------------------- options

/// The three tabs of the options window, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionTab {
    General,
    Audio,
    Display,
}

/// One option that is on or off: the end of its lang key (`OPTION_<key>`), the tab and the value it starts with.
#[derive(Debug, Clone, Copy)]
pub struct OptionDef {
    pub key: &'static str,
    pub tab: OptionTab,
    pub default: bool,
}

const fn opt(key: &'static str, tab: OptionTab, default: bool) -> OptionDef {
    OptionDef { key, tab, default }
}

/// The options that are a check. Tabs and defaults are **to be checked**. Left out (they take a number or a choice,
/// not a check): `DISPLAYSTYLE`, `POINTS_STYLE`, `CREATURESMODE`, `MOVABLEBARSIZE`, `DEFAULTQUALITY`, the cache and
/// the quality ones.
pub const OPTION_DEFS: [OptionDef; 33] = [
    opt("TIPSONSTART", OptionTab::General, true),
    opt("TUTORIALTIPS", OptionTab::General, true),
    opt("CONFIRM_DROPITEM", OptionTab::General, true),
    opt("WRONG_CRAFT_CONFIRM", OptionTab::General, true),
    opt("CENSORSHIP_FILTER", OptionTab::General, true),
    opt("CHATSELECTABLE", OptionTab::General, true),
    opt("CHATEFFECTS", OptionTab::General, true),
    opt("USE_CHATTIMESTAMP", OptionTab::General, false),
    opt("AUTOHIDESMILEYS", OptionTab::General, true),
    opt("BANNERSHORTCUTS", OptionTab::General, true),
    opt("REMINDTURN", OptionTab::General, true),
    opt("ANONYMOUSEVENT", OptionTab::General, false),
    opt("USE_SPEAKINGITEMS", OptionTab::General, true),
    opt("STARTTURNSOUND", OptionTab::Audio, true),
    opt("GUILDMESSAGESOUND", OptionTab::Audio, true),
    opt("GRID", OptionTab::Display, false),
    opt("MAPINFOS", OptionTab::Display, true),
    opt("TRANSPARENCY", OptionTab::Display, false),
    opt("AURA", OptionTab::Display, true),
    opt("BUFF", OptionTab::Display, true),
    opt("LINEOFSIGHT", OptionTab::Display, true),
    opt("SPRITEMOVE", OptionTab::Display, true),
    opt("SPRITEINFOS", OptionTab::Display, true),
    opt("POINTSOVERHEAD", OptionTab::Display, true),
    opt("REGROUP_DAMAGE", OptionTab::Display, true),
    opt("ANIMATE_HP_BAR", OptionTab::Display, true),
    opt("VIEW_HP_AS_BAR", OptionTab::Display, false),
    opt("NIGHT_MODE", OptionTab::Display, true),
    opt("COLORFULTACTIC", OptionTab::Display, false),
    opt("VIEWALLMONSTERINGROUP", OptionTab::Display, false),
    opt("CHARACTERPREVIEW", OptionTab::Display, true),
    opt("STRINGCOURSE", OptionTab::Display, true),
    opt("MOVABLEBAR", OptionTab::Display, false),
];

/// The options window: the tab, how far the list is scrolled, and the value of each option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub tab: OptionTab,
    pub scroll: usize,
    values: Vec<bool>,
}

impl Default for Options {
    fn default() -> Self {
        Options { tab: OptionTab::General, scroll: 0, values: OPTION_DEFS.iter().map(|d| d.default).collect() }
    }
}

impl Options {
    /// The value of the option whose key is `key`; an unknown key is off.
    pub fn get(&self, key: &str) -> bool {
        OPTION_DEFS.iter().position(|d| d.key == key).is_some_and(|i| self.values[i])
    }

    pub fn set(&mut self, key: &str, on: bool) -> bool {
        match OPTION_DEFS.iter().position(|d| d.key == key) {
            Some(i) => {
                self.values[i] = on;
                true
            }
            None => false,
        }
    }

    /// The options of the open tab, as indexes into [`OPTION_DEFS`].
    pub fn visible(&self) -> Vec<usize> {
        OPTION_DEFS.iter().enumerate().filter(|(_, d)| d.tab == self.tab).map(|(i, _)| i).collect()
    }

    /// How many rows the list box shows.
    pub fn page(list: Rect) -> usize {
        ((list.3 / ITEM_ROW).floor() as usize).max(1)
    }

    pub fn scroll_by(&mut self, rows: isize, list: Rect) {
        let most = self.visible().len().saturating_sub(Self::page(list));
        self.scroll = self.scroll.saturating_add_signed(rows).min(most);
    }

    pub fn on_control(&mut self, c: Control) -> Vec<Action> {
        match c {
            Control::Tab(n) => {
                self.tab = match n {
                    0 => OptionTab::General,
                    1 => OptionTab::Audio,
                    _ => OptionTab::Display,
                };
                self.scroll = 0;
                Vec::new()
            }
            Control::Default => {
                self.values = OPTION_DEFS.iter().map(|d| d.default).collect();
                vec![Action::OptionsReset]
            }
            Control::Close | Control::Confirm => vec![Action::Close(Kind::Options)],
            _ => Vec::new(),
        }
    }

    /// A click on row `row` of the list (counted from the first one shown): the option flips.
    pub fn click_row(&mut self, row: usize) -> Vec<Action> {
        let Some(&i) = self.visible().get(self.scroll + row) else { return Vec::new() };
        self.values[i] = !self.values[i];
        vec![Action::Option { key: OPTION_DEFS[i].key, on: self.values[i] }]
    }

    /// The row under a point of the list box.
    pub fn row_at(list: Rect, y: f32) -> Option<usize> {
        (y >= list.1 && y < list.1 + list.3).then(|| ((y - list.1) / ITEM_ROW) as usize)
    }

    /// The text of an option: from the lang or ours.
    pub fn name(def: &OptionDef, lang: &BTreeMap<String, String>) -> String {
        lang.get(&format!("OPTION_{}", def.key)).cloned().unwrap_or_else(|| texts::OPTION_UNNAMED.to_owned())
    }

    /// The window: the list rows (name and how it reads), the pressed tab, the texts of the tabs.
    pub fn fills(&self, layout: &MenuLayout, lang: &BTreeMap<String, String>) -> Fills {
        let mut f = layout.base_fills();
        let rows = self
            .visible()
            .into_iter()
            .skip(self.scroll)
            .map(|i| ItemRow {
                name: Self::name(&OPTION_DEFS[i], lang),
                right: if self.values[i] { texts::OPTION_ON } else { texts::OPTION_OFF }.to_owned(),
                ..ItemRow::default()
            })
            .collect();
        if let Some(p) = layout.path(Control::List) {
            f.set(p, Fill::ItemRows(rows));
        }
        for (n, tab, key, own) in [
            (0, OptionTab::General, "OPTIONS_GENERAL", texts::OPTIONS_TAB_GENERAL),
            (1, OptionTab::Audio, "OPTIONS_AUDIO", texts::OPTIONS_TAB_AUDIO),
            (2, OptionTab::Display, "OPTIONS_DISPLAY", texts::OPTIONS_TAB_DISPLAY),
        ] {
            let Some(p) = layout.path(Control::Tab(n)) else { continue };
            f.set(p, Fill::Text(lang.get(key).map_or_else(|| own.to_owned(), |t| t.trim().to_owned())));
            f.set(p, if tab == self.tab { Fill::Pressed } else { Fill::Released });
        }
        for (c, text) in [(Control::Default, texts::OPTIONS_DEFAULT), (Control::Confirm, texts::OK)] {
            if let Some(p) = layout.path(c) {
                f.set(p, Fill::Text(text.to_owned()));
            }
        }
        f
    }
}

// ---------------------------------------------------------------- keyboard shortcuts

/// A key the player pressed: the code of the original client (letters are the capital), and the modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyPress {
    pub code: u32,
    pub ctrl: bool,
    pub shift: bool,
}

/// The key of an action as a binding: the code and the modifiers its name carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub key: KeyPress,
    pub label: String,
}

impl Binding {
    fn from_label(code: u32, label: &str) -> Binding {
        let label = if label.is_empty() { texts::key_name(code) } else { label.to_owned() };
        Binding { key: KeyPress { code, ctrl: label.starts_with("Ctrl+"), shift: label.starts_with("Shift+") }, label }
    }

    fn from_press(key: KeyPress) -> Binding {
        let mut label = String::new();
        if key.ctrl {
            label.push_str("Ctrl+");
        }
        if key.shift {
            label.push_str("Shift+");
        }
        label.push_str(&texts::key_name(key.code));
        Binding { key, label }
    }
}

/// One line of the shortcuts list: a heading with the name of a group, or an action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutRow {
    Heading(String),
    Action(String),
}

/// A row of the page of the shortcuts list, as the row mold shows it: a heading, or the description with the main and the
/// second key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShortcutLine {
    pub heading: bool,
    pub name: String,
    pub main: String,
    pub alt: String,
    pub selected: bool,
}

/// The shortcuts window: the keyboard, the list grouped as the lang orders it, and the keys bound now.
#[derive(Debug, Clone)]
pub struct ShortcutsWindow {
    pub keyboard: u32,
    pub scroll: usize,
    /// The row and slot (0 main key, 1 second key) that wait for a key.
    pub capturing: Option<(String, usize)>,
    rows: Vec<ShortcutRow>,
    descriptions: BTreeMap<String, String>,
    keys: BTreeMap<String, [Option<Binding>; 2]>,
    defaults: BTreeMap<(u32, String), [Option<Binding>; 2]>,
    keyboards: BTreeMap<u32, String>,
    /// The keyboard the player asked for and has not confirmed.
    pending: Option<u32>,
}

/// The keyboard type the lang makes the default.
pub const DEFAULT_KEYBOARD: u32 = 3;

impl ShortcutsWindow {
    pub fn new(sh: &Shortcuts, keyboard: u32) -> Self {
        let mut order: Vec<(&u32, &(String, u32))> = sh.categories.iter().collect();
        order.sort_by_key(|(id, (_, pos))| (*pos, **id));
        let mut rows = Vec::new();
        for (id, (name, _)) in order {
            let mut names: Vec<&str> =
                sh.actions.values().filter(|a| a.category == *id).map(|a| a.name.as_str()).collect();
            if names.is_empty() {
                continue;
            }
            names.sort_unstable();
            rows.push(ShortcutRow::Heading(name.clone()));
            rows.extend(names.into_iter().map(|n| ShortcutRow::Action(n.to_owned())));
        }
        let defaults = sh
            .keys
            .iter()
            .map(|((kb, name), k)| {
                let slot = |i: usize| k.codes[i].map(|c| Binding::from_label(c, &k.labels[i]));
                ((*kb, name.clone()), [slot(0), slot(1)])
            })
            .collect();
        let descriptions = sh.actions.iter().map(|(n, a)| (n.clone(), a.description.clone())).collect();
        let mut w = ShortcutsWindow {
            keyboard,
            scroll: 0,
            capturing: None,
            rows,
            descriptions,
            keys: BTreeMap::new(),
            defaults,
            keyboards: sh.keyboards.clone(),
            pending: None,
        };
        w.load_defaults(keyboard);
        w
    }

    fn load_defaults(&mut self, keyboard: u32) {
        self.keyboard = keyboard;
        self.keys = self
            .descriptions
            .keys()
            .map(|n| (n.clone(), self.defaults.get(&(keyboard, n.clone())).cloned().unwrap_or([None, None])))
            .collect();
        self.capturing = None;
    }

    pub fn rows(&self) -> &[ShortcutRow] {
        &self.rows
    }

    pub fn keyboards(&self) -> &BTreeMap<u32, String> {
        &self.keyboards
    }

    /// The text of a key of an action (empty when none).
    pub fn key_text(&self, action: &str, slot: usize) -> String {
        if self.capturing.as_ref().is_some_and(|(a, s)| a == action && *s == slot) {
            return texts::SHORTCUT_WAITING.to_owned();
        }
        self.keys.get(action).and_then(|k| k[slot.min(1)].as_ref()).map(|b| b.label.clone()).unwrap_or_default()
    }

    /// What the description of an action reads.
    pub fn description(&self, action: &str) -> &str {
        self.descriptions.get(action).map_or("", String::as_str)
    }

    /// The action a key press triggers, when no key is being bound.
    pub fn action_for(&self, key: KeyPress) -> Option<&str> {
        if self.capturing.is_some() {
            return None;
        }
        self.keys.iter().find(|(_, k)| k.iter().flatten().any(|b| b.key == key)).map(|(n, _)| n.as_str())
    }

    /// A click on the main (0) or second (1) key of row `row`: the row waits for a key.
    pub fn click_key(&mut self, row: usize, slot: usize) -> Vec<Action> {
        let Some(ShortcutRow::Action(name)) = self.rows.get(row) else { return Vec::new() };
        self.capturing = Some((name.clone(), slot.min(1)));
        Vec::new()
    }

    /// The key press of a row that waits: Esc gives up, a key another action has is refused, any other is bound.
    pub fn press(&mut self, key: KeyPress) -> Vec<Action> {
        let Some((name, slot)) = self.capturing.clone() else { return Vec::new() };
        if key.code == 27 && !key.ctrl && !key.shift {
            self.capturing = None;
            return Vec::new();
        }
        let taken = self.keys.iter().any(|(n, k)| *n != name && k.iter().flatten().any(|b| b.key == key));
        if taken {
            self.capturing = None;
            return vec![Action::Refused(texts::SHORTCUT_USED.to_owned())];
        }
        if let Some(k) = self.keys.get_mut(&name) {
            k[slot] = Some(Binding::from_press(key));
        }
        self.capturing = None;
        vec![Action::Bound { action: name, slot }]
    }

    /// The window controls. The default button and the keyboard choice ask first.
    pub fn on_control(&mut self, c: Control) -> Vec<Action> {
        match c {
            Control::Default => {
                self.pending = Some(self.keyboard);
                vec![Action::AskDefaults(texts::SHORTCUTS_RESET_ASK.to_owned())]
            }
            Control::Close | Control::Confirm => vec![Action::Close(Kind::Shortcuts)],
            _ => Vec::new(),
        }
    }

    /// Asks to take the keys of another keyboard type; nothing changes until [`Self::confirm_defaults`].
    pub fn pick_keyboard(&mut self, keyboard: u32) -> Vec<Action> {
        if !self.keyboards.contains_key(&keyboard) {
            return Vec::new();
        }
        self.pending = Some(keyboard);
        vec![Action::AskDefaults(texts::SHORTCUTS_RESET_ASK.to_owned())]
    }

    /// The player said yes: the keys of the asked keyboard replace the own ones.
    pub fn confirm_defaults(&mut self) -> Vec<Action> {
        let Some(keyboard) = self.pending.take() else { return Vec::new() };
        self.load_defaults(keyboard);
        vec![Action::DefaultsApplied { keyboard }]
    }

    pub fn scroll_by(&mut self, rows: isize, list: Rect) {
        let most = self.rows.len().saturating_sub(Options::page(list));
        self.scroll = self.scroll.saturating_add_signed(rows).min(most);
    }

    /// The rows of the page the list box shows, from the scroll on.
    pub fn page_rows(&self, list: Rect) -> Vec<ShortcutLine> {
        self.rows
            .iter()
            .skip(self.scroll)
            .take(Options::page(list))
            .map(|r| match r {
                ShortcutRow::Heading(t) => ShortcutLine { heading: true, name: t.clone(), ..ShortcutLine::default() },
                ShortcutRow::Action(n) => ShortcutLine {
                    heading: false,
                    name: self.description(n).to_owned(),
                    main: self.key_text(n, 0),
                    alt: self.key_text(n, 1),
                    selected: self.capturing.as_ref().is_some_and(|(a, _)| a == n),
                },
            })
            .collect()
    }

    /// The lines of the list box (heading or description, with the main key at the right end).
    pub fn fills(&self, layout: &MenuLayout) -> Fills {
        let mut f = layout.base_fills();
        let list = layout.rect(Control::List).unwrap_or((0.0, 0.0, 0.0, 0.0));
        let page = Options::page(list);
        let rows = self
            .rows
            .iter()
            .skip(self.scroll)
            .take(page)
            .map(|r| match r {
                ShortcutRow::Heading(t) => ItemRow { name: t.clone(), ..ItemRow::default() },
                ShortcutRow::Action(n) => ItemRow {
                    name: self.description(n).to_owned(),
                    right: self.key_text(n, 0),
                    selected: self.capturing.as_ref().is_some_and(|(a, _)| a == n),
                    ..ItemRow::default()
                },
            })
            .collect();
        if let Some(p) = layout.path(Control::List) {
            f.set(p, Fill::ItemRows(rows));
        }
        f
    }
}

// ---------------------------------------------------------------- door code

/// How many digits a door code has.
pub const CODE_LENGTH: usize = 8;

/// The window that asks the code of a door or a chest: eight places, a symbol button for each digit, a cursor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyCode {
    digits: [Option<u8>; CODE_LENGTH],
    pub cursor: usize,
    /// The symbol pressed last (its cell is drawn highlighted).
    pub last: Option<u8>,
}

impl KeyCode {
    /// What is typed so far, the empty places as `_`.
    pub fn shown(&self) -> String {
        self.digits.iter().map(|d| d.map_or('_', |d| char::from(b'0' + d))).collect()
    }

    /// A symbol (a digit) picked: it goes in the place of the cursor, and the cursor moves on.
    pub fn press_symbol(&mut self, digit: u8) {
        if digit > 9 {
            return;
        }
        self.digits[self.cursor] = Some(digit);
        self.last = Some(digit);
        self.cursor = (self.cursor + 1).min(CODE_LENGTH - 1);
    }

    /// The shortcuts of the window: next place, previous place, clear this place.
    pub fn next(&mut self) {
        self.cursor = (self.cursor + 1).min(CODE_LENGTH - 1);
    }

    pub fn previous(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn clear_place(&mut self) {
        self.digits[self.cursor] = None;
    }

    pub fn on_control(&mut self, c: Control) -> Vec<Action> {
        match c {
            Control::Symbol(d) => {
                self.press_symbol(d);
                Vec::new()
            }
            Control::Validate => match self.digits.iter().copied().collect::<Option<Vec<u8>>>() {
                Some(d) => vec![Action::Code(Some(d.iter().map(|d| char::from(b'0' + d)).collect()))],
                None => vec![Action::Refused(texts::KEYCODE_INCOMPLETE.to_owned())],
            },
            Control::NoCode => vec![Action::Code(None)],
            Control::Close => vec![Action::Close(Kind::KeyCode)],
            _ => Vec::new(),
        }
    }

    pub fn fills(&self, layout: &MenuLayout) -> Fills {
        let mut f = layout.base_fills();
        for (c, text) in [
            (Control::Question, texts::KEYCODE_ASK),
            (Control::NoCode, texts::KEYCODE_NO_CODE),
            (Control::Validate, texts::VALIDATE),
        ] {
            if let Some(p) = layout.path(c) {
                f.set(p, Fill::Text(text.to_owned()));
            }
        }
        if let Some(p) = layout.path(Control::Display) {
            f.set(p, Fill::Text(self.shown()));
        }
        f
    }
}

// ---------------------------------------------------------------- shortcut bar

/// The bar of shortcuts that floats over the map: two rows of seven slots, the tab of spells and the tab of items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SlotBar {
    pub tab: u8,
    /// The slot used last (its frame is drawn highlighted).
    pub used: Option<u8>,
}

impl SlotBar {
    pub fn on_control(&mut self, c: Control) -> Vec<Action> {
        match c {
            Control::SlotTab(t) if t <= 1 => {
                self.tab = t;
                Vec::new()
            }
            Control::Slot(slot) => {
                self.used = Some(slot);
                vec![Action::UseSlot { tab: self.tab, slot }]
            }
            _ => Vec::new(),
        }
    }
}
