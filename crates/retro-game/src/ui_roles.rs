//! Which template draws each screen and which component plays each role: **data**, one table, read by
//! [`crate::ui`]. Specification: `ESPECIFICACOES/16-interface-do-pacote.md` §2.
//!
//! Template names and instance names are the ones of the screen templates in the data pack (`leiaute-1`), read from
//! the structure of the original program; components without a readable name are chosen by kind and order
//! (`TextInput#0` = the first text field). Everything here is **to be checked** by the author with the real pack.

use crate::ui::{Role, Screen};

/// Template of one screen and its roles.
#[derive(Debug, Clone, Copy)]
pub struct ScreenTemplate {
    pub screen: Screen,
    /// File name of the template in the pack (`moldes/<name>.json`).
    pub template: &'static str,
    /// Template origin on the screen (the screen templates are in screen coordinates).
    pub origin: (f32, f32),
    pub roles: &'static [(Role, &'static str)],
    /// Components the screen hides when it opens (selectors as in the roles). Behavior of the original screens:
    /// panels of other states (details, alerts, test server), masks and helpers.
    pub hidden: &'static [&'static str],
    /// Fixed texts: selector, key in the loose texts of the pack lang, and our own text when the lang lacks the key.
    pub labels: &'static [(&'static str, &'static str, &'static str)],
    /// When the template has a list with one row per entry: the row template and the roles inside it (the list
    /// itself is the component with the role [`Role::Rows`]).
    pub rows: Option<RowTemplate>,
}

#[derive(Debug, Clone, Copy)]
pub struct RowTemplate {
    pub template: &'static str,
    pub roles: &'static [(Role, &'static str)],
}

/// Number of server and character slots of the choice screens.
pub const SLOTS: u8 = 5;
/// Spell bar slots (two rows of 7).
pub const SHORTCUTS: u8 = 14;
/// Size of a tab button of the bar (the template leaves it at zero; the game sets it by code). The visible part of a tab
/// is a strip on the right of the seventh column of slots (bar x 193 to 214); the two tabs stack in it, one under the other.
pub const SHORTCUT_TAB_SIZE: (f32, f32) = (21.0, 30.0);
/// Scale of the character standing on its pedestal in the choice screen (as the original screen sets it).
pub const PEDESTAL_SCALE: f32 = 1.8;
/// Parts of a character slot: the "no character" mark, the selection highlight, and what only special servers show.
pub const SLOT_UNKNOWN: &str = "_mcUnknown";
pub const SLOT_HIGHLIGHT: &str = "clipe#1";
pub const SLOT_SPECIAL: [&str; 2] = ["_btnReset", "DeathCounter#0"];
/// Offset of the "Registrar" band: its anchor (52.5, 11) scaled by 0.8074 is not verified, so the band is drawn with its
/// origin at its top left (191.85, 295) instead of 42.39 px left and 8.89 px up of that; this centres it on its label.
pub const REGISTER_BAND_SHIFT: (f32, f32) = (42.39, 8.89);
/// Template of one server card. Its parts: the population mark and its text (always hidden), and the selection
/// highlight `clipe#1`, a colored box around the server illustration that only the chosen card shows, as the original
/// screen does. The illustration comes from the pack (`ilustracoes/servers/<id>`, in the card's loader).
pub const SERVER_SLOT: &str = "ChooseServerSprite";
pub const SERVER_SLOT_HIDDEN: [&str; 2] = ["Bonhomme#0", "Label#2"];
pub const SERVER_SLOT_HIGHLIGHT: &str = "clipe#1";

/// Parts of a server card that stay hidden: the population mark and its text, and the highlight unless the card is the
/// chosen one.
pub fn server_card_hides(chosen: bool) -> Vec<&'static str> {
    let mut hides = SERVER_SLOT_HIDDEN.to_vec();
    if !chosen {
        hides.push(SERVER_SLOT_HIGHLIGHT);
    }
    hides
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_inventory_window_writes_the_pods_number_on_the_weight_label() {
        // the number goes on the weight label (`Label#2`); it has no fixed caption, which would paint over the number
        assert!(INVENTORY_WINDOW.roles.contains(&(Role::Value(text::PODS), "Label#2")));
        assert!(!INVENTORY_WINDOW.labels.iter().any(|(sel, _, _)| *sel == "Label#2"));
    }

    #[test]
    fn the_banner_has_the_spells_and_the_items_tabs_of_the_bar() {
        assert!(GAME.roles.contains(&(Role::TabSpells, "_msShortcuts/_btnTabSpells")));
        assert!(GAME.roles.contains(&(Role::TabItems, "_msShortcuts/_btnTabItems")));
    }

    #[test]
    fn chosen_server_card_shows_the_highlight_and_the_others_hide_it() {
        assert!(!server_card_hides(true).contains(&SERVER_SLOT_HIGHLIGHT));
        assert!(server_card_hides(false).contains(&SERVER_SLOT_HIGHLIGHT));
        // the population parts stay hidden on every card
        for chosen in [true, false] {
            assert!(SERVER_SLOT_HIDDEN.iter().all(|p| server_card_hides(chosen).contains(p)));
        }
    }
}
/// Template of one character slot.
pub const CHARACTER_SLOT: &str = "ChooseCharacterSprite";

pub const LOGIN: ScreenTemplate = ScreenTemplate {
    screen: Screen::Input,
    template: "UI_Login",
    origin: (0.0, 0.0),
    roles: &[
        (Role::Account, "TextInput#0"),
        (Role::Password, "TextInput#1"),
        (Role::Enter, "_btnOK"),
        (Role::Register, "_mcSubscribe"),
    ],
    // plain login: no automatic connection, no test server, no alert, advanced options closed, news list showing.
    // "Registrar" (the orange band `_mcSubscribe` and its label) stays: the account creation button of the site. The
    // band's anchor is not verified by the pack (`ancora_conferida` false); the offset that centres it on its label is
    // `REGISTER_BAND_SHIFT` (the shot shows it), and the click on the band keeps the intention (no site offline yet).
    hidden: &[
        "_mcGoToStatus",
        "Label#12",
        "_mcMask",
        "Label#10",
        "_mcAutoconnect",
        "_cbPorts",
        "Label#9",
        "_btnRememberMe",
        "Rectangle#2",
        "_btnTestServer",
        "Label#5",
        "Label#6",
        "BackgroundHidder#0",
        "clipe#11",
        "clipe#12",
        "Label#11",
        "TextArea#0",
        "_btnBackToNews",
        "_btnShowLastAlert",
        "UI_LoginAlertIcon#0",
        "clipe#9",
        "clipe#10",
    ],
    labels: &[
        ("Label#1", "LOGIN_ACCOUNT", crate::texts::ACCOUNT_LABEL),
        ("Label#2", "LOGIN_PASSWORD", crate::texts::PASSWORD_LABEL),
        ("Label#7", "LOGIN_FORGET", crate::texts::FORGOT_PASSWORD),
        ("Label#3", "ADVANCED_LOGIN", crate::texts::ADVANCED_OPTIONS),
        ("Label#8", "LOGIN_SUBSCRIBE", crate::texts::SUBSCRIBE),
        ("_btnMembers", "LOGIN_MEMBERS", crate::texts::MEMBERS),
    ],
    rows: None,
};

pub const SERVERS: ScreenTemplate = ScreenTemplate {
    screen: Screen::Servers,
    template: "UI_ChooseServer",
    origin: (0.0, 0.0),
    roles: &[
        (Role::Slot(0), "_css0"),
        (Role::Slot(1), "_css1"),
        (Role::Slot(2), "_css2"),
        (Role::Slot(3), "_css3"),
        (Role::Slot(4), "_css4"),
        (Role::SlotName(0), "_css0/Label#0"),
        (Role::SlotName(1), "_css1/Label#0"),
        (Role::SlotName(2), "_css2/Label#0"),
        (Role::SlotName(3), "_css3/Label#0"),
        (Role::SlotName(4), "_css4/Label#0"),
        (Role::SlotInfo(0), "_css0/_lblState"),
        (Role::SlotInfo(1), "_css1/_lblState"),
        (Role::SlotInfo(2), "_css2/_lblState"),
        (Role::SlotInfo(3), "_css3/_lblState"),
        (Role::SlotInfo(4), "_css4/_lblState"),
        (Role::SlotEmpty(0), "_mcServerEmpty0"),
        (Role::SlotEmpty(1), "_mcServerEmpty1"),
        (Role::SlotEmpty(2), "_mcServerEmpty2"),
        (Role::SlotEmpty(3), "_mcServerEmpty3"),
        (Role::SlotEmpty(4), "_mcServerEmpty4"),
        (Role::SlotPicture(0), "_css0/GAPILoader#0"),
        (Role::SlotPicture(1), "_css1/GAPILoader#0"),
        (Role::SlotPicture(2), "_css2/GAPILoader#0"),
        (Role::SlotPicture(3), "_css3/GAPILoader#0"),
        (Role::SlotPicture(4), "_css4/GAPILoader#0"),
        (Role::Enter, "_btnSelect"),
        (Role::Create, "_btnCreate"),
    ],
    // manual choice, no subscription offer, no page arrows (up to five servers)
    hidden: &["_btnSubscribe", "clipe#5", "clipe#6", "TextArea#0", "_btnAutomaticSelection"],
    labels: &[
        ("_lblTitle", "CHOOSE_SERVER", crate::texts::CHOOSE_SERVER),
        ("_btnSelect", "SELECT", crate::texts::SELECT),
        ("_btnCreate", "CREATE_CHARACTER", crate::texts::CREATE_CHARACTER),
    ],
    rows: None,
};

pub const CHARACTERS: ScreenTemplate = ScreenTemplate {
    screen: Screen::Characters,
    template: "UI_ChooseCharacter",
    origin: (0.0, 0.0),
    roles: &[
        (Role::Slot(0), "_cciSprite0"),
        (Role::Slot(1), "_cciSprite1"),
        (Role::Slot(2), "_cciSprite2"),
        (Role::Slot(3), "_cciSprite3"),
        (Role::Slot(4), "_cciSprite4"),
        (Role::SlotName(0), "_cciSprite0/Label#0"),
        (Role::SlotName(1), "_cciSprite1/Label#0"),
        (Role::SlotName(2), "_cciSprite2/Label#0"),
        (Role::SlotName(3), "_cciSprite3/Label#0"),
        (Role::SlotName(4), "_cciSprite4/Label#0"),
        (Role::SlotInfo(0), "_cciSprite0/Label#1"),
        (Role::SlotInfo(1), "_cciSprite1/Label#1"),
        (Role::SlotInfo(2), "_cciSprite2/Label#1"),
        (Role::SlotInfo(3), "_cciSprite3/Label#1"),
        (Role::SlotInfo(4), "_cciSprite4/Label#1"),
        (Role::SlotPicture(0), "_cciSprite0/GAPILoader#0"),
        (Role::SlotPicture(1), "_cciSprite1/GAPILoader#0"),
        (Role::SlotPicture(2), "_cciSprite2/GAPILoader#0"),
        (Role::SlotPicture(3), "_cciSprite3/GAPILoader#0"),
        (Role::SlotPicture(4), "_cciSprite4/GAPILoader#0"),
        (Role::SlotDelete(0), "_cciSprite0/Button#0"),
        (Role::SlotDelete(1), "_cciSprite1/Button#0"),
        (Role::SlotDelete(2), "_cciSprite2/Button#0"),
        (Role::SlotDelete(3), "_cciSprite3/Button#0"),
        (Role::SlotDelete(4), "_cciSprite4/Button#0"),
        (Role::Enter, "_btnPlay"),
        (Role::Create, "_btnCreate"),
        (Role::Back, "_btnBack"),
    ],
    // no subscription offer, no page arrows (up to five characters)
    hidden: &["_btnSubscribe", "clipe#2", "clipe#3"],
    labels: &[
        ("_lblTitle", "CHOOSE_TITLE", crate::texts::CHOOSE_CHARACTER),
        ("_btnPlay", "MENU_PLAY", crate::texts::PLAY),
        ("_btnCreate", "CREATE_CHARACTER", crate::texts::CREATE_CHARACTER),
        ("_btnBack", "CHANGE_SERVER", crate::texts::CHANGE_SERVER),
    ],
    rows: None,
};

pub const CREATION: ScreenTemplate = ScreenTemplate {
    screen: Screen::Creation,
    template: "UI_CreateCharacter",
    origin: (0.0, 0.0),
    roles: &[
        (Role::Name, "_itCharacterName"),
        (Role::Create, "_btnValidate"),
        (Role::Back, "_btnBack"),
        // the class being created: its name and its figure in the viewer
        (Role::SlotName(0), "Label#4"),
        (Role::SlotPicture(0), "SpriteViewer#0"),
    ],
    // no event class passive, name not checked yet
    hidden: &["_lblTitlePassiveTemporis", "_txtPassiveTemporis", "_ldrClassPassive", "forma#4"],
    labels: &[
        ("_lblTitle", "CREATE_TITLE", crate::texts::CREATE_CHARACTER),
        ("Label#3", "SPRITE_COLORS", crate::texts::SPRITE_COLORS),
        ("Label#1", "CREATE_CHARACTER_NAME", crate::texts::CHARACTER_NAME),
        ("_btnBack", "BACK", crate::texts::BACK),
        ("_btnValidate", "VALIDATE", crate::texts::VALIDATE),
        ("Label#6", "HISTORY_CLASS_WORD", crate::texts::CLASS_HISTORY),
        ("Label#8", "SPELLS_SHORTCUT", crate::texts::SPELLS),
    ],
    rows: None,
};

pub const NICKNAME: ScreenTemplate = ScreenTemplate {
    screen: Screen::Nickname,
    template: "UI_ChooseNickName",
    origin: (0.0, 0.0),
    roles: &[(Role::Name, "TextInput#0"), (Role::Enter, "_btnOk"), (Role::Back, "_btnCancel")],
    // first try: no "already used" warning, no confirmation text
    hidden: &["Label#1", "TextArea#1"],
    labels: &[
        ("_lblTitle", "CHOOSE_NICKNAME", crate::texts::CHOOSE_NICKNAME),
        ("TextArea#0", "CHOOSE_NICKNAME_HELP", crate::texts::CHOOSE_A_NICKNAME),
        ("_btnOk", "OK", crate::texts::OK),
        ("_btnCancel", "CANCEL_SMALL", crate::texts::CANCEL),
    ],
    rows: None,
};

pub const QUEUE: ScreenTemplate = ScreenTemplate {
    screen: Screen::Queue,
    template: "UI_WaitingQueue",
    origin: (0.0, 0.0),
    // the position text, and its four dark copies one pixel around it (the outline)
    roles: &[
        (Role::Info, "Label#12"),
        (Role::Info, "Label#0"),
        (Role::Info, "Label#1"),
        (Role::Info, "Label#2"),
        (Role::Info, "_lblBlackBR"),
        (Role::Back, "_btnLeaveQueue"),
    ],
    hidden: &["_btnSubscribe"],
    labels: &[("_btnLeaveQueue", "WAIT_QUEUE_LEAVE", crate::texts::LEAVE_QUEUE)],
    rows: None,
};

pub const GAME: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_Banner",
    origin: (0.0, 0.0),
    roles: &[
        (Role::ChatInput, "_txtConsole"),
        (Role::ChatLog, "_cChat/ChatArea#0"),
        (Role::Life, "_hHeart/texto_editavel#0"),
        (Role::Gauge(gauge::LIFE), "_hHeart/@5"),
        (Role::Ap, "_pvAP/texto_editavel#0"),
        (Role::Mp, "_pvMP/texto_editavel#0"),
        (Role::Chrono, "CircleChrono#0"),
        (Role::EndTurn, "_btnNextTurn"),
        (Role::GiveUp, "_btnGiveUp"),
        (Role::OpenStats, "_btnStatsJob"),
        (Role::OpenSpells, "_btnSpells"),
        (Role::OpenInventory, "_btnInventory"),
        (Role::OpenQuests, "_btnQuests"),
        (Role::OpenMap, "_btnMap"),
        (Role::OpenFriends, "_btnFriends"),
        (Role::OpenGuild, "_btnGuild"),
        (Role::OpenPvp, "_btnPvP"),
        (Role::OpenMount, "_btnMount"),
        (Role::Shortcut(1), "_msShortcuts/_ctr1"),
        (Role::Shortcut(2), "_msShortcuts/_ctr2"),
        (Role::Shortcut(3), "_msShortcuts/_ctr3"),
        (Role::Shortcut(4), "_msShortcuts/_ctr4"),
        (Role::Shortcut(5), "_msShortcuts/_ctr5"),
        (Role::Shortcut(6), "_msShortcuts/_ctr6"),
        (Role::Shortcut(7), "_msShortcuts/_ctr7"),
        (Role::Shortcut(8), "_msShortcuts/_ctr8"),
        (Role::Shortcut(9), "_msShortcuts/_ctr9"),
        (Role::Shortcut(10), "_msShortcuts/_ctr10"),
        (Role::Shortcut(11), "_msShortcuts/_ctr11"),
        (Role::Shortcut(12), "_msShortcuts/_ctr12"),
        (Role::Shortcut(13), "_msShortcuts/_ctr13"),
        (Role::Shortcut(14), "_msShortcuts/_ctr14"),
        (Role::Weapon, "_msShortcuts/_ctrCC"),
        (Role::TabSpells, "_msShortcuts/_btnTabSpells"),
        (Role::TabItems, "_msShortcuts/_btnTabItems"),
    ],
    // outside special servers and events
    hidden: &["_btnFights", "_btnTemporis", "_cChat/_sSmileys", "_cChat/_btnHelpForPanel"],
    labels: &[],
    rows: None,
};

/// Fight turn order, drawn over the map during a fight (its items are placed by the engine, see the spec).
pub const TIMELINE: &str = "UI_Timeline";
/// The challenges of a fight: the template (its open and close button) and the marks of a challenge met or lost.
pub const FIGHT_CHALLENGE: &str = "UI_FightChallenge";
/// The open and close button of that template (its only component), which shows or hides the column.
pub const CHALLENGE_BUTTON: &str = "_btnOpenClose";
pub const CHALLENGE_MET: &str = "ChallengeOK";
pub const CHALLENGE_LOST: &str = "ChallengeKO";
/// Art of one entry of the turn order and of the arrow on the current fighter.
pub const TIMELINE_ITEM: &str = "TimelineItem";
pub const TIMELINE_POINTER: &str = "TimelinePointer";

pub const SCREENS: [ScreenTemplate; 7] = [LOGIN, SERVERS, CHARACTERS, CREATION, NICKNAME, QUEUE, GAME];

pub fn for_screen(s: Screen) -> Option<&'static ScreenTemplate> {
    SCREENS.iter().find(|t| t.screen == s)
}

/// The stats window (`UI_StatsJob`): the right panel with the character sheet. The job panel on the left opens from
/// the job slots (not done) and starts hidden.
pub const STATS_WINDOW: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_StatsJob",
    origin: (0.0, 0.0),
    roles: &[
        (Role::WindowPanel, "Window#0"),
        (Role::CloseWindow, "_btnClose"),
        (Role::Raise(10), "_btn10"),
        (Role::Raise(11), "_btn11"),
        (Role::Raise(12), "_btn12"),
        (Role::Raise(13), "_btn13"),
        (Role::Raise(14), "_btn14"),
        (Role::Raise(15), "_btn15"),
        (Role::Value(text::NAME), "Label#16"),
        (Role::Value(text::LEVEL), "Label#0"),
        (Role::Value(text::LIFE), "Label#20"),
        (Role::Value(text::LIFE_MAX), "Label#30"),
        (Role::Value(text::AP), "Label#21"),
        (Role::Value(text::MP), "Label#22"),
        (Role::Value(text::INITIATIVE), "Label#31"),
        (Role::Value(text::PROSPECTING), "Label#32"),
        (Role::Value(text::CAPITAL), "Label#29"),
        (Role::Value(10), "Label#23"),
        (Role::Value(11), "Label#24"),
        (Role::Value(12), "Label#25"),
        (Role::Value(13), "Label#26"),
        (Role::Value(14), "Label#27"),
        (Role::Value(15), "Label#28"),
        (Role::OpenJobs, "Label#13"),
        (Role::JobBox(0), "_ctrJob0"),
        (Role::JobBox(1), "_ctrJob1"),
        (Role::JobBox(2), "_ctrJob2"),
        (Role::Gauge(gauge::EXPERIENCE), "_pbXP"),
        (Role::Gauge(gauge::ENERGY), "ProgressBar#1"),
    ],
    hidden: &["Rectangle#11", "_btnClosePanel"],
    labels: &[
        ("Label#15", "ENERGY", crate::texts::ENERGY),
        ("Label#1", "EXPERIMENT", crate::texts::EXPERIENCE),
        ("Label#2", "LIFEPOINTS", crate::texts::LIFE),
        ("Label#3", "ACTIONPOINTS", crate::texts::ACTION_POINTS),
        ("Label#4", "MOVEPOINTS", crate::texts::MOVEMENT_POINTS),
        ("Label#17", "INITIATIVE", crate::texts::INITIATIVE),
        ("Label#18", "DISCERNMENT", crate::texts::PROSPECTING),
        ("Label#12", "CHARACTERISTICS", crate::texts::STATS_TITLE),
        ("Label#5", "FORCE", "Strength"),
        ("Label#6", "VITALITY", "Vitality"),
        ("Label#7", "WISDOM", "Wisdom"),
        ("Label#8", "CHANCE", "Luck"),
        ("Label#9", "AGILITY", "Agility"),
        ("Label#10", "INTELLIGENCE", "Intelligence"),
        ("Label#11", "CHARACTERISTICS_POINTS", crate::texts::CAPITAL),
        ("Label#13", "MY_JOBS", crate::texts::MY_JOBS),
        ("Label#19", "SPECIALIZATIONS", crate::texts::SPECIALIZATIONS),
    ],
    rows: None,
};

/// The spells window : the list of spells, one row each, and the spell points left. The
/// side viewers (spell details, raising in steps) and the type filter are not done and start hidden.
pub const SPELLS_WINDOW: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_Spells",
    origin: (0.0, 0.0),
    roles: &[
        (Role::WindowPanel, "_winBackground"),
        (Role::CloseWindow, "_btnClose"),
        (Role::Rows, "DataGrid#0"),
        (Role::Value(text::SPELL_POINTS), "Label#1"),
        (Role::Value(text::TITLE), "_winBackground"),
    ],
    hidden: &[
        "Rectangle#0",
        "SpellBoostViewer#0",
        "SpellInfosViewer#0",
        "ComboBox#0",
        "Label#2",
        "_btnBoost",
        "_cgGrid",
    ],
    labels: &[("Label#0", "SPELL_BOOST_POINT", crate::texts::SPELL_POINTS)],
    rows: Some(RowTemplate {
        template: "SpellsItem",
        roles: &[
            (Role::RowPicture, "_ldrIcon"),
            (Role::RowText(row::NAME), "Label#0"),
            (Role::RowText(row::LEVEL), "Label#1"),
            (Role::RowText(row::COST), "Label#2"),
            (Role::RowText(row::RANGE), "Label#3"),
            (Role::RowText(row::TO_RAISE), "Label#4"),
            (Role::RowRaise, "_btnBoost"),
        ],
    }),
};

/// The inventory window (`UI_Inventory`): the worn items in their slots, the bag in a grid, kamas and load. The
/// character preview, the living-item panel, the item details and the mount slot start hidden; the type filters are
/// drawn but do nothing yet (the grid shows the whole bag).
pub const INVENTORY_WINDOW: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_Inventory",
    origin: (0.0, 0.0),
    roles: &[
        (Role::WindowPanel, "Window#0"),
        (Role::CloseWindow, "_btnClose"),
        (Role::Worn(0), "_ctr0"),
        (Role::Worn(1), "_ctr1"),
        (Role::Worn(2), "_ctr2"),
        (Role::Worn(3), "_ctr3"),
        (Role::Worn(4), "_ctr4"),
        (Role::Worn(5), "_ctr5"),
        (Role::Worn(6), "_ctr6"),
        (Role::Worn(7), "_ctr7"),
        (Role::Worn(8), "_ctr8"),
        (Role::Worn(9), "_ctr9"),
        (Role::Worn(10), "_ctr10"),
        (Role::Worn(11), "_ctr11"),
        (Role::Worn(12), "_ctr12"),
        (Role::Worn(13), "_ctr13"),
        (Role::Worn(14), "_ctr14"),
        (Role::Worn(15), "_ctr15"),
        (Role::Bag, "_cgGrid"),
        (Role::Value(text::KAMAS), "Label#1"),
        (Role::Value(text::PICKED), "Label#0"),
        (Role::Value(text::PODS), "Label#2"),
        (Role::Gauge(gauge::LOAD), "PlayerWeight#0/ProgressBar#0"),
    ],
    hidden: &[
        "Container#0",
        "Window#1",
        "SpriteViewer#0",
        "_winLivingItems",
        "LivingItemsViewer#0",
        "ItemViewer#0",
        "Rectangle#1",
        "Rectangle#3",
        "Rectangle#4",
        "Rectangle#5",
        "clipe#0",
        "clipe#2",
        "clipe#3",
        "clipe#4",
        "_ctr16",
        "_cbTypes",
    ],
    labels: &[
        ("Window#0", "INVENTORY", crate::texts::INVENTORY_TITLE),
        ("Label#3", "INVENTORY", crate::texts::INVENTORY_TITLE),
    ],
    rows: None,
};

/// The shop of an NPC (`UI_NpcShop`): what the NPC sells on the left, the bag on the right, the picked item in the
/// middle with the button that buys or sells it. The lists are made by the original at run time inside the box of
/// each list viewer; here they are drawn in that box. The type filters and the NPC picture are not done.
pub const SHOP_WINDOW: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_NpcShop",
    origin: (0.0, 0.0),
    roles: &[
        (Role::WindowPanel, "Window#0"),
        (Role::WindowPanel, "Window#1"),
        (Role::WindowPanel, "Window#2"),
        (Role::CloseWindow, "_btnClose"),
        (Role::ItemList(0), "_livInventory2/Rectangle#1"),
        (Role::ItemList(1), "_livInventory/Rectangle#1"),
        (Role::Value(text::KAMAS), "_livInventory/Label#0"),
        (Role::Viewer, "ItemViewer#0"),
        (Role::Picture, "ItemViewer#0/_ldrIcon"),
        (Role::Value(text::NAME), "ItemViewer#0/Label#1"),
        (Role::Value(text::LEVEL), "ItemViewer#0/Label#2"),
        (Role::Value(text::KIND), "ItemViewer#0/Label#0"),
        (Role::Value(text::DESCRIPTION), "ItemViewer#0/TextArea#1"),
        (Role::Value(text::PRICE), "ItemViewer#0/_txtPriceLabel"),
        (Role::Buy, "_btnBuy"),
        (Role::Buy, "_mcBuyArrow"),
        (Role::Sell, "_btnSell"),
        (Role::Sell, "_mcSellArrow"),
        (Role::Gauge(gauge::LOAD), "PlayerWeight#0/ProgressBar#0"),
    ],
    hidden: &[
        "_ldrArtwork",
        "_livInventory2/Label#0",
        "_livInventory2/KamaSymbol#0",
        "_livInventory2/_cbTypes",
        "_livInventory/_cbTypes",
        "ItemViewer#0/_ldrMoneyIcon",
        "ItemViewer#0/_btnTabEffects",
        "ItemViewer#0/_btnTabCharacteristics",
        "ItemViewer#0/_btnTabConditions",
        "ItemViewer#0/_pbEthereal",
        "ItemViewer#0/_ldrTwoHanded",
        "ItemViewer#0/_btnAction",
        "ItemViewer#0/List#0",
    ],
    labels: &[("_btnBuy", "BUY", crate::texts::BUY), ("_btnSell", "SELL", crate::texts::SELL)],
    rows: None,
};

/// The bank (`UI_Storage`): what the bank holds on the left, the bag on the right, each in a grid with its kamas
/// under it, and the picked item in the viewer in the middle. The type filters are drawn but do nothing; the mount
/// load is hidden.
pub const BANK_WINDOW: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_Storage",
    origin: (0.0, 0.0),
    roles: &[
        (Role::WindowPanel, "Window#0"),
        (Role::WindowPanel, "Window#1"),
        (Role::WindowPanel, "Window#2"),
        (Role::CloseWindow, "_btnClose"),
        (Role::ItemGrid(0), "_ivInventoryViewer2/_cgGrid"),
        (Role::ItemGrid(1), "_ivInventoryViewer/_cgGrid"),
        (Role::KamasOf(0), "_ivInventoryViewer2/Label#0"),
        (Role::KamasOf(1), "_ivInventoryViewer/Label#0"),
        (Role::Viewer, "ItemViewer#0"),
        (Role::Picture, "ItemViewer#0/_ldrIcon"),
        (Role::Value(text::NAME), "ItemViewer#0/Label#1"),
        (Role::Value(text::LEVEL), "ItemViewer#0/Label#2"),
        (Role::Value(text::KIND), "ItemViewer#0/Label#0"),
        (Role::Value(text::DESCRIPTION), "ItemViewer#0/TextArea#1"),
        (Role::Value(text::PRICE), "ItemViewer#0/_txtPriceLabel"),
        (Role::Gauge(gauge::LOAD), "PlayerWeight#0/ProgressBar#0"),
    ],
    hidden: &[
        "MountWeight#0",
        "_ivInventoryViewer/_cbTypes",
        "_ivInventoryViewer2/_cbTypes",
        "ItemViewer#0/KamaSymbol#0",
        "ItemViewer#0/_ldrMoneyIcon",
        "ItemViewer#0/_btnTabEffects",
        "ItemViewer#0/_btnTabCharacteristics",
        "ItemViewer#0/_btnTabConditions",
        "ItemViewer#0/_pbEthereal",
        "ItemViewer#0/_ldrTwoHanded",
        "ItemViewer#0/_btnAction",
        "ItemViewer#0/List#0",
    ],
    labels: &[],
    rows: None,
};

/// A trade with another player (`UI_Exchange`), once it is open: the picked item in the viewer on the top left, the
/// other side's offer under it with their kamas, my bag on the top right with what is left of my kamas, my offer under
/// it with the kamas I put, and the button that confirms. The private chat button, the blinking frame and the type
/// filters are not done.
pub const TRADE_WINDOW: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_Exchange",
    origin: (0.0, 0.0),
    roles: &[
        (Role::WindowPanel, "Window#0"),
        (Role::WindowPanel, "Window#1"),
        (Role::WindowPanel, "Window#2"),
        (Role::WindowPanel, "Window#3"),
        (Role::CloseWindow, "_btnClose"),
        (Role::ItemGrid(0), "ContainerGrid#0"),
        (Role::ItemGrid(2), "_cgLocal"),
        (Role::ItemGrid(1), "_cgGrid"),
        (Role::KamasOf(2), "Label#0"),
        (Role::KamasOf(0), "Label#1"),
        (Role::KamasOf(1), "Label#2"),
        (Role::Ready, "_btnValidate"),
        (Role::Viewer, "ItemViewer#0"),
        (Role::Picture, "ItemViewer#0/_ldrIcon"),
        (Role::Value(text::NAME), "ItemViewer#0/Label#1"),
        (Role::Value(text::LEVEL), "ItemViewer#0/Label#2"),
        (Role::Value(text::KIND), "ItemViewer#0/Label#0"),
        (Role::Value(text::DESCRIPTION), "ItemViewer#0/TextArea#1"),
        (Role::Value(text::PRICE), "ItemViewer#0/_txtPriceLabel"),
        (Role::Gauge(gauge::LOAD), "PlayerWeight#0/ProgressBar#0"),
    ],
    hidden: &[
        "_btnPrivateChat",
        "_mcBlink",
        "_mcBlink_TripleFramerate",
        "_cbTypes",
        "ItemViewer#0/KamaSymbol#0",
        "ItemViewer#0/_ldrMoneyIcon",
        "ItemViewer#0/_btnTabEffects",
        "ItemViewer#0/_btnTabCharacteristics",
        "ItemViewer#0/_btnTabConditions",
        "ItemViewer#0/_pbEthereal",
        "ItemViewer#0/_ldrTwoHanded",
        "ItemViewer#0/_btnAction",
        "ItemViewer#0/List#0",
    ],
    labels: &[],
    rows: None,
};

/// A workbench (`UI_Craft`): the skill on the top right, the bag under it, the item viewer on the left, the
/// ingredients in the long one-row grid at the bottom, and the slot of what they make at the bottom left with how the
/// last attempt went. The recipe book (the big panel that covers the left), the repeat buttons and the type filters
/// are not done.
pub const CRAFT_WINDOW: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_Craft",
    origin: (0.0, 0.0),
    roles: &[
        (Role::WindowPanel, "Window#0"),
        (Role::WindowPanel, "Window#1"),
        (Role::WindowPanel, "Window#2"),
        (Role::WindowPanel, "Window#3"),
        (Role::WindowPanel, "Window#4"),
        (Role::CloseWindow, "_btnClose"),
        (Role::ItemGrid(0), "ContainerGrid#0"),
        (Role::ItemGrid(2), "_cgLocal"),
        (Role::ItemGrid(1), "_cgGrid"),
        (Role::Value(text::RESULT), "Label#0"),
        (Role::Value(text::TITLE), "Label#1"),
        (Role::KamasOf(1), "Label#2"),
        (Role::Ready, "_btnValidate"),
        (Role::EmptyMark, "_mcFiligrane"),
        (Role::Viewer, "ItemViewer#0"),
        (Role::Picture, "ItemViewer#0/_ldrIcon"),
        (Role::Value(text::NAME), "ItemViewer#0/Label#1"),
        (Role::Value(text::LEVEL), "ItemViewer#0/Label#2"),
        (Role::Value(text::KIND), "ItemViewer#0/Label#0"),
        (Role::Value(text::DESCRIPTION), "ItemViewer#0/TextArea#1"),
        (Role::Value(text::PRICE), "ItemViewer#0/_txtPriceLabel"),
        (Role::Gauge(gauge::LOAD), "PlayerWeight#0/ProgressBar#0"),
    ],
    hidden: &[
        "Button#1",
        "Button#2",
        "Button#3",
        "Button#11",
        "Button#12",
        "_cbTypes",
        "ItemViewer#0/KamaSymbol#0",
        "ItemViewer#0/_ldrMoneyIcon",
        "ItemViewer#0/_btnTabEffects",
        "ItemViewer#0/_btnTabCharacteristics",
        "ItemViewer#0/_btnTabConditions",
        "ItemViewer#0/_pbEthereal",
        "ItemViewer#0/_ldrTwoHanded",
        "ItemViewer#0/_btnAction",
        "ItemViewer#0/List#0",
    ],
    labels: &[],
    rows: None,
};

/// The quest book (`UI_Quests`): the quests on the right, one row each (`UI_QuestsQuestItem`: a mark and the name),
/// how many there are under them, and on the left the picked quest: its name in the title, its step, the description
/// and the objectives. The tabs of the step panel, its close button and the "show finished" check are not done.
pub const QUESTS_WINDOW: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_Quests",
    origin: (0.0, 0.0),
    roles: &[
        (Role::WindowPanel, "Window#0"),
        (Role::WindowPanel, "Window#1"),
        (Role::CloseWindow, "_btnClose"),
        (Role::Rows, "_dgQuests"),
        (Role::Value(text::COUNT), "Label#0"),
        (Role::Viewer, "Window#1"),
        (Role::Viewer, "Rectangle#1"),
        (Role::Value(text::TITLE), "Window#1"),
        (Role::Details, "Rectangle#1"),
    ],
    hidden: &["_btnTabCurrent", "_btnTabAll", "_btnCloseStep", "_btnFinished", "Label#1"],
    labels: &[("Window#0", "QUESTS", crate::texts::QUESTS_TITLE)],
    rows: Some(RowTemplate {
        template: "UI_QuestsQuestItem",
        roles: &[
            (Role::RowText(row::NAME), "Label#0"),
            (Role::RowMark(mark::CURRENT), "_mcCurrent"),
            (Role::RowMark(mark::FINISHED), "clipe#5"),
            (Role::RowMark(mark::OTHER), "_mcCurrentRepeatableAccount"),
            (Role::RowMark(mark::OTHER), "_mcCurrentAccount"),
            (Role::RowMark(mark::OTHER), "_mcCurrentRepeatable"),
        ],
    }),
};

/// Friends and enemies (`UI_Friends`): two tabs, the field to add a name with its button, the line that says which
/// list it is, and the list, one row each (`UI_FriendsConnectedItem`: the remove button, the name and the level). The
/// list of the disconnected ones on the right, the ignored tab, the warning check and the join panel are not done;
/// everybody goes in the one list, the connected ones with their character and level.
pub const FRIENDS_WINDOW: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_Friends",
    origin: (0.0, 0.0),
    roles: &[
        (Role::WindowPanel, "Window#0"),
        (Role::CloseWindow, "_btnClose"),
        (Role::Tab(0), "_btnTabFriends"),
        (Role::Tab(1), "_btnTabEnemies"),
        (Role::NameInput, "TextInput#0"),
        (Role::Add, "_btnAdd"),
        (Role::Value(text::NAME), "Label#2"),
        (Role::Value(text::TITLE), "Label#5"),
        (Role::Value(text::COUNT), "Label#0"),
        (Role::Value(text::DESCRIPTION), "Label#4"),
        (Role::Rows, "DataGrid#0"),
    ],
    hidden: &[
        "_btnTabIgnore",
        "DataGrid#1",
        "Rectangle#3",
        "Rectangle#5",
        "Rectangle#7",
        "Label#1",
        "Label#6",
        "Button#2",
        "Label#3",
    ],
    labels: &[
        ("Window#0", "FRIENDS", crate::texts::FRIENDS_TITLE),
        ("_btnTabFriends", "FRIENDS", crate::texts::FRIENDS_TITLE),
        ("_btnTabEnemies", "ENEMIES", crate::texts::ENEMIES),
        ("_btnAdd", "ADD", crate::texts::ADD),
    ],
    rows: Some(RowTemplate {
        template: "UI_FriendsConnectedItem",
        roles: &[
            (Role::RowRaise, "_btnRemove"),
            (Role::RowText(row::NAME), "Label#0"),
            (Role::RowText(row::LEVEL), "Label#1"),
            (Role::RowMark(mark::OTHER), "GAPILoader#0"),
            (Role::RowMark(mark::OTHER), "GAPILoader#1"),
            (Role::RowMark(mark::OTHER), "pic_IN_MULTI#0"),
        ],
    }),
};

/// The guild (`UI_Guild`): its name, level and experience gauge on top, the tabs, and the members drawn in the box
/// of the tab content (the original makes the member list at run time), with how many are connected under it. Only
/// the members tab works; the emblem, the boosts, the tax collectors, the paddocks and the houses are not done.
pub const GUILD_WINDOW: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_Guild",
    origin: (0.0, 0.0),
    roles: &[
        (Role::WindowPanel, "Window#0"),
        (Role::CloseWindow, "_btnClose"),
        (Role::Value(text::NAME), "Label#0"),
        (Role::Value(text::LEVEL), "Label#1"),
        (Role::Gauge(gauge::EXPERIENCE), "_pbXP"),
        (Role::Value(text::COUNT), "Label#2"),
        (Role::Tab(0), "_btnTabMembers"),
        (Role::Tab(1), "_btnTabBoosts"),
        (Role::Tab(2), "_btnTabTaxCollectors"),
        (Role::Tab(3), "_btnTabMountParks"),
        (Role::Tab(4), "_btnTabGuildHouses"),
        (Role::ItemList(0), "Rectangle#0"),
    ],
    // the second content box is a key-colored piece the original paints by code; the first one, under it, holds the list
    hidden: &["_eEmblem", "Rectangle#1", "clipe#0"],
    labels: &[
        ("Window#0", "GUILD", crate::texts::GUILD_TITLE),
        ("_btnTabMembers", "GUILD_MEMBERS", crate::texts::GUILD_TITLE),
        ("_btnTabBoosts", "GUILD_BOOSTS", crate::texts::GUILD_TITLE),
        ("_btnTabTaxCollectors", "GUILD_TAXCOLLECTORS", crate::texts::GUILD_TITLE),
        ("_btnTabMountParks", "MOUNT_PARK", crate::texts::GUILD_TITLE),
        ("_btnTabGuildHouses", "HOUSES_WORD", crate::texts::GUILD_TITLE),
    ],
    rows: None,
};

/// Numbers of the marks of a row.
pub mod mark {
    /// A quest in progress, a finished one, and the kinds not done yet (repeatable, of the account).
    pub const CURRENT: u8 = 0;
    pub const FINISHED: u8 = 1;
    pub const OTHER: u8 = 2;
}

/// Numbers of the texts of a row.
pub mod row {
    pub const NAME: u8 = 0;
    pub const LEVEL: u8 = 1;
    pub const COST: u8 = 2;
    pub const RANGE: u8 = 3;
    pub const TO_RAISE: u8 = 4;
}

/// Numbers of the value texts of the windows (the base stats use their own numbers, 10 to 15).
pub mod text {
    pub const NAME: u8 = 0;
    pub const LEVEL: u8 = 1;
    pub const LIFE: u8 = 2;
    pub const LIFE_MAX: u8 = 3;
    pub const AP: u8 = 4;
    pub const MP: u8 = 5;
    pub const INITIATIVE: u8 = 6;
    pub const PROSPECTING: u8 = 7;
    pub const CAPITAL: u8 = 8;
    pub const SPELL_POINTS: u8 = 20;
    pub const KAMAS: u8 = 22;
    /// Name of the picked item (or the invitation to pick one).
    pub const PICKED: u8 = 23;
    /// Of the item shown in a viewer: its kind, what it is, and its price.
    pub const KIND: u8 = 24;
    pub const DESCRIPTION: u8 = 25;
    pub const PRICE: u8 = 26;
    /// How the last attempt at a workbench went.
    pub const RESULT: u8 = 27;
    /// How many entries a list has.
    pub const COUNT: u8 = 28;
    /// The title of the window panel.
    pub const TITLE: u8 = 21;
    /// The pods of the character as `used/max` (from `Ow`), on the weight label of the inventory window.
    pub const PODS: u8 = 29;
}

/// Numbers of the gauges of the windows.
pub mod gauge {
    pub const EXPERIENCE: u8 = 0;
    pub const ENERGY: u8 = 1;
    pub const LOAD: u8 = 2;
    /// The red fill of the heart of the game bar: its height is the share of life left.
    pub const LIFE: u8 = 3;
}

/// Game windows that have their roles in a pack template.
pub const WINDOWS: &[(crate::windows::Kind, &ScreenTemplate)] = &[
    (crate::windows::Kind::Stats, &STATS_WINDOW),
    // the jobs open the sheet, with the job viewer in its left panel
    (crate::windows::Kind::Jobs, &STATS_WINDOW),
    (crate::windows::Kind::Spells, &SPELLS_WINDOW),
    (crate::windows::Kind::Inventory, &INVENTORY_WINDOW),
    (crate::windows::Kind::Shop, &SHOP_WINDOW),
    (crate::windows::Kind::Bank, &BANK_WINDOW),
    (crate::windows::Kind::Trade, &TRADE_WINDOW),
    (crate::windows::Kind::Craft, &CRAFT_WINDOW),
    (crate::windows::Kind::Quests, &QUESTS_WINDOW),
    (crate::windows::Kind::Friends, &FRIENDS_WINDOW),
    (crate::windows::Kind::Guild, &GUILD_WINDOW),
];
