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
}

/// Number of server and character slots of the choice screens.
pub const SLOTS: u8 = 5;
/// Spell bar slots (two rows of 7).
pub const SHORTCUTS: u8 = 14;
/// Scale of the character standing on its pedestal in the choice screen (as the original screen sets it).
pub const PEDESTAL_SCALE: f32 = 1.8;
/// Parts of a character slot: the "no character" mark, the selection highlight, and what only special servers show.
pub const SLOT_UNKNOWN: &str = "_mcUnknown";
pub const SLOT_HIGHLIGHT: &str = "clipe#1";
pub const SLOT_SPECIAL: [&str; 2] = ["_btnReset", "DeathCounter#0"];
/// Template of one server card and the parts it hides as it opens: the population mark and its text, and the
/// selection highlight — a colored box that only shows as a border around the server illustration, which the pack
/// does not have yet (the selected card gets a frame instead).
pub const SERVER_SLOT: &str = "ChooseServerSprite";
pub const SERVER_SLOT_HIDDEN: [&str; 3] = ["Bonhomme#0", "Label#2", "clipe#1"];
/// Template of one character slot.
pub const CHARACTER_SLOT: &str = "ChooseCharacterSprite";

pub const LOGIN: ScreenTemplate = ScreenTemplate {
    screen: Screen::Input,
    template: "UI_Login",
    origin: (0.0, 0.0),
    roles: &[(Role::Account, "TextInput#0"), (Role::Password, "TextInput#1"), (Role::Enter, "_btnOK")],
    // plain login: no automatic connection, no test server, no alert, advanced options closed, news list showing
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
        (Role::Enter, "_btnSelect"),
    ],
    // manual choice, no subscription offer, no page arrows (up to five servers)
    hidden: &["_btnSubscribe", "clipe#5", "clipe#6", "TextArea#0", "_btnAutomaticSelection"],
    labels: &[
        ("_lblTitle", "CHOOSE_SERVER", crate::texts::CHOOSE_SERVER),
        ("_btnSelect", "SELECT", crate::texts::SELECT),
        ("_btnCreate", "CREATE_CHARACTER", crate::texts::CREATE_CHARACTER),
    ],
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
};

pub const GAME: ScreenTemplate = ScreenTemplate {
    screen: Screen::Game,
    template: "UI_Banner",
    origin: (0.0, 0.0),
    roles: &[
        (Role::ChatInput, "_txtConsole"),
        (Role::ChatLog, "_cChat/ChatArea#0"),
        (Role::Life, "_hHeart/texto_editavel#0"),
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
    ],
    // outside special servers and events; the PvP and mount buttons come with the character level (not done)
    hidden: &["_btnFights", "_btnTemporis", "_btnPvP", "_btnMount", "_cChat/_sSmileys", "_cChat/_btnHelpForPanel"],
    labels: &[],
};

/// Fight turn order, drawn over the map during a fight (its items are placed by the engine, see the spec).
pub const TIMELINE: &str = "UI_Timeline";
/// Art of one entry of the turn order and of the arrow on the current fighter.
pub const TIMELINE_ITEM: &str = "TimelineItem";
pub const TIMELINE_POINTER: &str = "TimelinePointer";

pub const SCREENS: [ScreenTemplate; 7] = [LOGIN, SERVERS, CHARACTERS, CREATION, NICKNAME, QUEUE, GAME];

pub fn for_screen(s: Screen) -> Option<&'static ScreenTemplate> {
    SCREENS.iter().find(|t| t.screen == s)
}
