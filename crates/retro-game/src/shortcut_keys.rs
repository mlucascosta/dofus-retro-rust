//! The keys that open the screens of the game (C18): the shortcuts of the reference client, read from the `shortcuts`
//! lang of the pack (`SSK`: the key code of each action on each keyboard, and the name of the key with its modifiers),
//! and a screen browser for the screens the reference opens only on an event of the server. Windowless: a key press is
//! plain data, and what it opens goes through the same state models the clicks use (`Ui::toggle`, `Ui::toggle_items`...).
//! Specification: `ESPECIFICACOES/16-interface-do-pacote.md` §7.

use crate::{help_ui, items_ui, menus, rest_ui, result_ui, travel_ui, window_ui, windows};
use retro_data::typed_lang::Shortcuts;

/// The key codes of the original client (the codes of the system the lang was written on).
pub mod code {
    pub const ESCAPE: u32 = 27;
    pub const LEFT: u32 = 37;
    pub const UP: u32 = 38;
    pub const RIGHT: u32 = 39;
    pub const DOWN: u32 = 40;
    pub const F1: u32 = 112;
    pub const F12: u32 = 123;
    pub const ENTER: u32 = 13;
}

/// One press of a key: the code of the key and the modifiers held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub code: u32,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl KeyPress {
    pub fn plain(code: u32) -> Self {
        KeyPress { code, ctrl: false, shift: false, alt: false }
    }

    pub fn with(mut self, ctrl: bool, shift: bool, alt: bool) -> Self {
        self.ctrl = ctrl;
        self.shift = shift;
        self.alt = alt;
        self
    }

    /// The press of the key that writes `c` without any modifier (a letter, a digit or the signs the lang uses); `None`
    /// for what has no key code. A letter is the same key in either case.
    pub fn from_char(c: char) -> Option<KeyPress> {
        let code = match c {
            'a'..='z' => u32::from(c.to_ascii_uppercase()),
            'A'..='Z' | '0'..='9' => u32::from(c),
            '`' => 192,
            '+' => 107,
            '-' => 109,
            ' ' => 32,
            _ => return None,
        };
        Some(KeyPress::plain(code))
    }

    /// The press of the function key `n` (1 to 12).
    pub fn function(n: u32) -> Option<KeyPress> {
        (1..=12).contains(&n).then(|| KeyPress::plain(code::F1 + n - 1))
    }
}

/// A screen of any family that a key can open: the same as `Ui::toggle` and the `toggle_*` of each family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Window(windows::Kind),
    Menu(menus::Kind),
    Items(items_ui::Screen),
    Help(help_ui::Screen),
    Results(result_ui::Screen),
    Rest(rest_ui::Screen),
    Travel(travel_ui::Screen),
    Panel(window_ui::Screen),
}

impl Target {
    /// Every screen the key browser goes through, family by family, in the order of the families' own lists.
    pub fn all() -> Vec<Target> {
        use help_ui::Screen as H;
        use items_ui::Screen as I;
        use menus::Kind as M;
        use rest_ui::Screen as R;
        use result_ui::Screen as E;
        use travel_ui::Screen as T;
        use window_ui::Screen as P;
        use windows::Kind as W;
        let windows = [
            W::Stats,
            W::Spells,
            W::Inventory,
            W::Quests,
            W::WorldMap,
            W::Friends,
            W::Shop,
            W::Trade,
            W::Bank,
            W::Craft,
            W::Jobs,
            W::Party,
            W::Emotes,
            W::Guild,
        ];
        let menus = [M::Chat, M::Smileys, M::Options, M::MainMenu, M::Shortcuts, M::KeyCode, M::SlotBar];
        let items = [I::Sheet, I::SheetLite, I::SheetTall, I::Search, I::Bag, I::BagList, I::Sets, I::SetEdit];
        let help = [
            H::AskYesNo,
            H::AskYesNoIgnore,
            H::AskOk,
            H::AskOkWait,
            H::AskCancel,
            H::AskMainMenu,
            H::AskPrivateChat,
            H::AskNickname,
            H::AskSecret,
            H::AskShortcut,
            H::AskAlert,
            H::AskPayZone,
            H::AskBegin,
            H::AskLink,
            H::AskReport,
            H::Quantity,
            H::QuantityText,
            H::Hexa,
            H::Knowledge,
            H::Tips,
            H::FloatingTips,
            H::Temporis,
            H::Tutorial,
            H::Cinematic,
            H::Book,
            H::Parchment,
            H::SignLeft,
            H::SignRight,
            H::Cards,
            H::Recycler,
            H::Upgrader,
            H::Tracker,
        ];
        let results = [E::Result, E::ResultLight, E::GameOver, E::Options, E::Fights, E::Conquest];
        let rest = [
            R::Register,
            R::ServerList,
            R::ServerInfo,
            R::AutoServer,
            R::JoinFriend,
            R::Migration,
            R::Waiting,
            R::Retry,
            R::Gifts,
            R::LoginTriple,
            R::GameBegin,
            R::SkinChoice,
            R::ItemSelector,
            R::ItemSummoner,
            R::ItemUtility,
            R::Mimibiote,
            R::InventoryTriple,
            R::Feed,
            R::Reward,
            R::UpgraderTriple,
            R::MarketTriple,
            R::PayZoneTriple,
            R::SpellInfos,
            R::SpellCard,
            R::BoostCard,
            R::SpellForget,
            R::ClassPreview,
            R::HistoryPreview,
            R::Buffs,
            R::BuffInfos,
            R::PlayerInfos,
            R::Title,
            R::CenterInfo,
            R::CenterText,
            R::Course,
            R::MapInfos,
            R::Challenge,
            R::Debug,
            R::Direction,
            R::EditPlayer,
            R::Report,
            R::Monster,
            R::Zoom,
            R::Indicator,
            R::NpcDialog,
            R::MountCard,
        ];
        let travel = [
            T::Waypoints,
            T::Subway,
            T::PayZone,
            T::PayZoneInfo,
            T::PayZoneDialog,
            T::MarketBuy,
            T::MarketSell,
            T::MarketSearch,
            T::MarketSoul,
            T::Stand,
            T::StandOwn,
            T::Party,
            T::Map,
        ];
        let panels = [
            P::Crafters,
            P::CrafterCard,
            P::Recipe,
            P::SecureCraft,
            P::Forge,
            P::GuildCreate,
            P::GuildMember,
            P::HouseRights,
            P::Collector,
            P::HouseSale,
            P::Mount,
            P::MountStorage,
            P::MountSale,
            P::MountViewer,
            P::MountAncestors,
        ];
        let mut out = Vec::new();
        out.extend(windows.map(Target::Window));
        out.extend(menus.map(Target::Menu));
        out.extend(items.map(Target::Items));
        out.extend(help.map(Target::Help));
        out.extend(results.map(Target::Results));
        out.extend(rest.map(Target::Rest));
        out.extend(travel.map(Target::Travel));
        out.extend(panels.map(Target::Panel));
        out
    }
}

/// The screen an action of the `shortcuts` lang opens; `None` for the actions that do something else (the spell bar,
/// the chat, the turn).
pub fn target_of_action(name: &str) -> Option<Target> {
    Some(match name {
        "CHARAC" => Target::Window(windows::Kind::Stats),
        "SPELLS" => Target::Window(windows::Kind::Spells),
        "INVENTORY" => Target::Window(windows::Kind::Inventory),
        "QUESTS" => Target::Window(windows::Kind::Quests),
        "MAP" => Target::Window(windows::Kind::WorldMap),
        "FRIENDS" => Target::Window(windows::Kind::Friends),
        "GUILD" => Target::Window(windows::Kind::Guild),
        "GUILD_TAX_COLLECTOR" => Target::Panel(window_ui::Screen::Collector),
        "MOUNT" => Target::Panel(window_ui::Screen::Mount),
        "MOUNT_INVENTORY" => Target::Panel(window_ui::Screen::MountStorage),
        "CONQUEST_AND_HUNT" => Target::Results(result_ui::Screen::Conquest),
        "MAINMENU" => Target::Menu(menus::Kind::MainMenu),
        "OPTIONS" => Target::Menu(menus::Kind::Options),
        "SHORTCUTS" => Target::Menu(menus::Kind::Shortcuts),
        _ => return None,
    })
}

/// The actions of the lang that open a screen, each with the keys the reference gives it on the default keyboard. These are
/// the values the pack carries; they stand in when the pack has no `shortcuts` file (tests, a run without data).
const BUILT_IN: &[(&str, u32, [bool; 3])] = &[
    ("CHARAC", 67, [false, false, false]),
    ("SPELLS", 83, [false, false, false]),
    ("INVENTORY", 73, [false, false, false]),
    ("QUESTS", 81, [false, false, false]),
    ("MAP", 77, [false, false, false]),
    ("FRIENDS", 70, [false, false, false]),
    ("GUILD", 71, [false, false, false]),
    ("GUILD_TAX_COLLECTOR", 71, [true, false, false]),
    ("MOUNT", 68, [false, false, false]),
    ("MOUNT_INVENTORY", 68, [true, false, false]),
    ("CONQUEST_AND_HUNT", 80, [false, false, false]),
];

/// The modifiers a key name carries as prefixes (`Ctrl+G`, `Shift+d`, `Alt+x`): (ctrl, shift, alt).
pub fn modifiers_of(label: &str) -> (bool, bool, bool) {
    let mut parts: Vec<&str> = label.split('+').collect();
    // the last part is the key itself (a `+` key leaves an empty last part)
    parts.pop();
    let has = |m: &str| parts.iter().any(|p| p.eq_ignore_ascii_case(m));
    (has("ctrl"), has("shift"), has("alt"))
}

/// The key that opens the next screen of the browser, and the one that opens the previous one (with Shift).
pub const BROWSE: KeyPress = KeyPress { code: code::F12, ctrl: false, shift: false, alt: false };

/// The keys of the screens and the place of the browser.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyMap {
    entries: Vec<(KeyPress, Target)>,
    browsing: Option<usize>,
}

impl Default for KeyMap {
    fn default() -> Self {
        KeyMap::built_in()
    }
}

impl KeyMap {
    /// The reference keys without the pack.
    pub fn built_in() -> Self {
        let entries = BUILT_IN
            .iter()
            .filter_map(|(name, code, [ctrl, shift, alt])| {
                target_of_action(name).map(|t| (KeyPress::plain(*code).with(*ctrl, *shift, *alt), t))
            })
            .collect();
        KeyMap { entries, browsing: None }
    }

    /// The keys the `shortcuts` lang gives on `keyboard`: both keys of each action that opens a screen. A lang without
    /// keys for that keyboard gives the built-in ones.
    pub fn from_lang(lang: &Shortcuts, keyboard: u32) -> Self {
        let mut entries = Vec::new();
        for ((kb, action), keys) in &lang.keys {
            let (true, Some(target)) = (*kb == keyboard, target_of_action(action)) else { continue };
            for k in 0..2 {
                let Some(code) = keys.codes[k] else { continue };
                let (ctrl, shift, alt) = modifiers_of(&keys.labels[k]);
                entries.push((KeyPress::plain(code).with(ctrl, shift, alt), target));
            }
        }
        if entries.is_empty() {
            return KeyMap::built_in();
        }
        KeyMap { entries, browsing: None }
    }

    /// What the press opens: the screen bound to it.
    pub fn target(&self, key: KeyPress) -> Option<Target> {
        self.entries.iter().find(|(k, _)| *k == key).map(|(_, t)| *t)
    }

    /// Every key bound to a screen.
    pub fn bound(&self) -> &[(KeyPress, Target)] {
        &self.entries
    }

    /// The screen the browser stands on, if it has been used.
    pub fn browsing(&self) -> Option<Target> {
        self.browsing.and_then(|i| Target::all().get(i).copied())
    }

    /// Moves the browser one screen (`forward` or back) and gives the one it lands on; it wraps around the list.
    pub fn browse(&mut self, forward: bool) -> Target {
        let all = Target::all();
        let n = all.len();
        let next = match (self.browsing, forward) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.browsing = Some(next);
        all[next]
    }

    /// The browser is at the screen `target` (the next press goes on from there).
    pub fn browse_to(&mut self, target: Target) {
        self.browsing = Target::all().iter().position(|t| *t == target);
    }
}

/// Whether the press is one of the browser: `Some(true)` for the next screen, `Some(false)` for the previous one.
pub fn browse_direction(key: KeyPress) -> Option<bool> {
    (key.code == BROWSE.code && !key.ctrl && !key.alt).then_some(!key.shift)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_gives_its_modifiers() {
        assert_eq!(modifiers_of("Ctrl+G"), (true, false, false));
        assert_eq!(modifiers_of("Shift+d"), (false, true, false));
        assert_eq!(modifiers_of("Ctrl+Shift+Alt+x"), (true, true, true));
        assert_eq!(modifiers_of("c"), (false, false, false));
        assert_eq!(modifiers_of("+"), (false, false, false), "a plus key is not a modifier");
        assert_eq!(modifiers_of("Ctrl++"), (true, false, false));
    }

    #[test]
    fn a_character_is_the_key_that_writes_it() {
        assert_eq!(KeyPress::from_char('i'), Some(KeyPress::plain(73)));
        assert_eq!(KeyPress::from_char('I'), Some(KeyPress::plain(73)));
        assert_eq!(KeyPress::from_char('5'), Some(KeyPress::plain(53)));
        assert_eq!(KeyPress::from_char('é'), None);
        assert_eq!(KeyPress::function(1), Some(KeyPress::plain(code::F1)));
        assert_eq!(KeyPress::function(13), None);
    }

    #[test]
    fn the_built_in_keys_are_the_ones_of_the_reference() {
        let map = KeyMap::built_in();
        assert_eq!(map.target(KeyPress::plain(73)), Some(Target::Window(windows::Kind::Inventory)));
        assert_eq!(map.target(KeyPress::plain(67)), Some(Target::Window(windows::Kind::Stats)));
        assert_eq!(
            map.target(KeyPress::plain(71).with(true, false, false)),
            Some(Target::Panel(window_ui::Screen::Collector))
        );
        assert_eq!(map.target(KeyPress::plain(71)), Some(Target::Window(windows::Kind::Guild)));
        assert_eq!(map.target(KeyPress::plain(90)), None);
    }

    #[test]
    fn the_lang_keys_replace_the_built_in_ones() {
        let mut lang = Shortcuts::default();
        let keys = |code, label: &str| retro_data::typed_lang::ShortcutKeys {
            codes: [Some(code), None],
            labels: [label.to_owned(), String::new()],
        };
        lang.keys.insert((3, "INVENTORY".into()), keys(66, "Ctrl+b"));
        lang.keys.insert((3, "SPACE_BAR".into()), keys(32, "Space"));
        lang.keys.insert((1, "SPELLS".into()), keys(65, "a"));
        let map = KeyMap::from_lang(&lang, 3);
        assert_eq!(map.bound().len(), 1, "only the actions that open a screen, only the keyboard asked");
        assert_eq!(
            map.target(KeyPress::plain(66).with(true, false, false)),
            Some(Target::Window(windows::Kind::Inventory))
        );
        assert_eq!(map.target(KeyPress::plain(66)), None, "the modifier counts");
        assert_eq!(KeyMap::from_lang(&Shortcuts::default(), 3), KeyMap::built_in());
    }

    #[test]
    fn the_browser_goes_through_every_screen_and_wraps() {
        let all = Target::all();
        assert!(all.len() > 100, "{}", all.len());
        let mut seen = std::collections::HashSet::new();
        for (i, t) in all.iter().enumerate() {
            assert!(seen.insert(format!("{t:?}")), "{t:?} twice (at {i})");
        }
        let mut map = KeyMap::built_in();
        assert_eq!(map.browse(true), all[0]);
        assert_eq!(map.browse(true), all[1]);
        assert_eq!(map.browse(false), all[0]);
        assert_eq!(map.browse(false), all[all.len() - 1], "back from the first wraps to the last");
        assert_eq!(map.browse(true), all[0]);
        assert_eq!(browse_direction(BROWSE), Some(true));
        assert_eq!(browse_direction(BROWSE.with(false, true, false)), Some(false));
        assert_eq!(browse_direction(BROWSE.with(true, false, false)), None);
    }
}
