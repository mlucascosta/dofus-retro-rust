//! The questions, the quantity and hexadecimal popups, the parts of the banner, the cards, the quest tracker, the
//! knowledge base, the tips, Temporis, the tutorial, the cinematic and the documents in the [`crate::ui::Ui`] (C18,
//! spec 16 §13): each one is drawn by [`template::draw`] from its mold (and the part molds of it: the icons, the clock
//! and the compass, the slots of the banner, the rows of the lists), its text comes from the state the client keeps
//! (the invitations, the typed quantity, the knowledge search, the open document, the compass of the map) and a click
//! goes back to the state model of the screen and turns into a request. Pure data and draw list: no pixel logic, no
//! window.
//!
//! The [`crate::extra_panels`] models (the question, the quantity, the search, the document, the tabs) are the ones
//! that answer here; this module places them. Which control is which was read from the names in the pack and is **to be
//! confirmed** by the author.

use crate::extra_panels::{self, Quantity, TemporisTab};
use crate::items_ui::{centred, part, Place, Spec};
use crate::quest_journal::QuestJournal;
use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Scene};
use crate::state::GameState;
use crate::template::{self, Fill, Fills};
use crate::texts;
use crate::ui::{HEIGHT, WIDTH};
use crate::ui_roles;
use retro_data::typed_lang::KnowledgeBase;
use retro_protocol::ids::CharacterId;
use retro_protocol::ClientMessage as C;

/// Depth of the screens of this module (above the shops and the lists of travel of [`crate::travel_ui`]).
const DEPTH: i64 = 200;

/// Depth of the parts drawn over the banner.
const BANNER_DEPTH: i64 = 1;
/// Depth of what the banner circle shows (compass, clock, face): over the bar's own chrono disk, which the bar draws
/// over the chat (depth 3 in `ui.rs`).
const CIRCLE_DEPTH: i64 = 4;
/// Part of the circle placer's side that the dark disk takes: the face fits in it.
const FACE_IN_CIRCLE: f32 = 0.6;

/// Height of the title bar of a window the content hangs from.
const TITLE_BAR: f32 = 20.0;

/// Row heights of the lists of the knowledge base (the `rowHeight` of the molds).
const CATEGORY_ROW: f32 = 50.0;
const ARTICLE_ROW: f32 = 25.0;

/// How many cells of the card grids are drawn, and how many families the second grid holds.
const CARD_CELLS: usize = 48;
const FAMILY_CELLS: usize = 3;

/// Where the quest tracker sits and how high its rows are.
const TRACKER_AT: (f32, f32) = (WIDTH as f32 - 340.0, 8.0);
const TRACKER_ROW: f32 = 20.0;

/// How many characters of a book page the page box takes.
const PAGE_CHARS: usize = 700;

/// Every template this module calls by name (the screens, their windows and their part molds), checked against the
/// pack by `tests/help_ui.rs`.
pub const MOLDS: [&str; 78] = [
    // the questions
    "UI_AskAlertServer",
    "UI_AskAlertServerContent",
    "UI_AskCancel",
    "UI_AskCancelContent",
    "UI_AskChooseNickName",
    "UI_AskChooseNickNameContent",
    "UI_AskCustomShortcut",
    "UI_AskCustomShortcutContent",
    "UI_AskGameBegin",
    "UI_AskLinkWarning",
    "UI_AskMainMenu",
    "UI_AskMainMenuContent",
    "UI_AskOk",
    "UI_AskOkContent",
    "UI_AskOkWait",
    "UI_AskPayZoneInfosContent",
    "UI_AskPrivateChat",
    "UI_AskPrivateChatContent",
    "UI_AskReportMessage",
    "UI_AskSecretAnswer",
    "UI_AskSecretAnswerContent",
    "UI_AskYesNo",
    "UI_AskYesNoContent",
    "UI_AskYesNoIgnore",
    "UI_AskYesNoIgnoreContent",
    // the popups
    "UI_PopupHexa",
    "UI_PopupHexaContent",
    "UI_PopupQuantity",
    "UI_PopupQuantityOk",
    "UI_PopupQuantityWithDescription",
    "UI_PopupQuantityWithDescriptionContent",
    "UI_PopupQuatityContent",
    // the banner
    "UI_BannerBookIcon",
    "UI_BannerChatCommandAll",
    "UI_BannerClockArrowHours",
    "UI_BannerClockArrowMinutes",
    "UI_BannerClockBack",
    "UI_BannerCompassArrow",
    "UI_BannerCompassBack",
    "UI_BannerCompassNoArrow",
    "UI_BannerContainerBackground",
    "UI_BannerContainerBorder",
    "UI_BannerContainerHighLight",
    "UI_BannerFriendsIcon",
    "UI_BannerGuildIcon",
    "UI_BannerInventoryIcon",
    "UI_BannerMapIcon",
    "UI_BannerMountIcon",
    "UI_BannerPvpIcon",
    "UI_BannerSpellIcon",
    "UI_BannerStatsIcon",
    "UI_BannerTemporisIcon",
    // the cards
    "UI_CardGridBackground",
    "UI_CardGridHighlight",
    "UI_CardsCollection",
    "UI_CardsCollectionContainerBackground",
    "UI_CardsCollectionContainerHighlight",
    "UI_CardsRecycler",
    "UI_CardsUpgrader",
    // the quest tracker
    "UI_QuestsAccount",
    "UI_QuestsBubble",
    "UI_QuestsObjectivetItem",
    "UI_QuestsRepeatable",
    "UI_QuestsStepItem",
    // help and tips
    "Help",
    "HelpWithBack",
    "UI_FloatingTips",
    "UI_KnownledgeBase",
    "UI_KnownledgeBaseCategory",
    "UI_KnownledgeBaseItem",
    "UI_Tips",
    // the story windows
    "UI_Cinematic",
    "UI_DocumentBook",
    "UI_DocumentParchment",
    "UI_DocumentRoadSignLeft",
    "UI_DocumentRoadSignRight",
    "UI_Temporis",
    "UI_Tutorial",
];

// ---------------------------------------------------------------- the screens

/// The screens of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    AskYesNo,
    AskYesNoIgnore,
    AskOk,
    AskOkWait,
    AskCancel,
    AskMainMenu,
    AskPrivateChat,
    AskNickname,
    AskSecret,
    AskShortcut,
    AskAlert,
    AskPayZone,
    AskBegin,
    AskLink,
    AskReport,
    Quantity,
    QuantityText,
    Hexa,
    Knowledge,
    Tips,
    FloatingTips,
    Temporis,
    Tutorial,
    Cinematic,
    Book,
    Parchment,
    SignLeft,
    SignRight,
    Cards,
    Recycler,
    Upgrader,
    /// The quest tracker: the parts of the quest book on a small panel.
    Tracker,
}

impl Screen {
    /// The screens that take every click while they are open (a question must be answered).
    fn modal(self) -> bool {
        use Screen::*;
        matches!(
            self,
            AskYesNo
                | AskYesNoIgnore
                | AskOk
                | AskOkWait
                | AskCancel
                | AskMainMenu
                | AskPrivateChat
                | AskNickname
                | AskSecret
                | AskShortcut
                | AskAlert
                | AskPayZone
                | AskBegin
                | AskLink
                | AskReport
                | Quantity
                | QuantityText
                | Hexa
                | Cinematic
        )
    }

    /// The screens a [`Prompt`] holds.
    fn asks(self) -> bool {
        use Screen::*;
        self.modal() && !matches!(self, Quantity | QuantityText | Cinematic)
    }
}

/// How the player leaves the game from the main menu: the shell does it (the screens only say it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// Back to the login: the connection closes.
    Disconnect,
    /// Back to the list of characters of the account.
    ChangeCharacter,
    /// Closes the program.
    Quit,
}

/// The keys the player gave to the slots that have a custom shortcut, by slot name: the label of the key typed.
pub type CustomKeys = std::collections::BTreeMap<String, String>;

/// How a screen sits on the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frame {
    /// The content hangs in the window of a wrapper mold, centred on the display.
    Window(&'static str),
    /// The mold carries absolute places (the screens of the original are made for the 742 by 556 display).
    Absolute,
    /// Centred on the display.
    Centred,
}

/// One screen: its mold, its controls and what it hides always.
struct Def {
    screen: Screen,
    content: &'static str,
    frame: Frame,
    parts: &'static [(&'static str, &'static str)],
    hidden: &'static [&'static str],
}

const DEFS: [Def; 31] = [
    Def {
        screen: Screen::AskYesNo,
        content: "UI_AskYesNoContent",
        frame: Frame::Window("UI_AskYesNo"),
        parts: &[("yes", "_btnYes"), ("no", "_btnNo"), ("text", "_txtText")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskYesNoIgnore,
        content: "UI_AskYesNoIgnoreContent",
        frame: Frame::Window("UI_AskYesNoIgnore"),
        parts: &[("yes", "_btnYes"), ("no", "_btnNo"), ("text", "_txtText"), ("note", "TextArea#1")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskOk,
        content: "UI_AskOkContent",
        frame: Frame::Window("UI_AskOk"),
        parts: &[("ok", "_btnOk"), ("text", "_txtText")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskOkWait,
        content: "UI_AskOkContent",
        frame: Frame::Window("UI_AskOkWait"),
        parts: &[("ok", "_btnOk"), ("text", "_txtText")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskCancel,
        content: "UI_AskCancelContent",
        frame: Frame::Window("UI_AskCancel"),
        parts: &[("cancel", "_btnCancel"), ("text", "_txtText")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskMainMenu,
        content: "UI_AskMainMenuContent",
        frame: Frame::Window("UI_AskMainMenu"),
        parts: &[
            ("cancel", "_btnCancel"),
            ("disconnect", "_btnDisconnect"),
            ("change", "_btnChange"),
            ("quit", "_btnQuit"),
        ],
        hidden: &[],
    },
    Def {
        screen: Screen::AskPrivateChat,
        content: "UI_AskPrivateChatContent",
        frame: Frame::Window("UI_AskPrivateChat"),
        parts: &[
            ("send", "_btnSend"),
            ("add_friend", "_btnAddFriend"),
            ("cancel", "_btnCancel"),
            ("input", "TextArea#0"),
        ],
        hidden: &[],
    },
    Def {
        screen: Screen::AskNickname,
        content: "UI_AskChooseNickNameContent",
        frame: Frame::Window("UI_AskChooseNickName"),
        parts: &[("ok", "_btnOk"), ("cancel", "_btnCancel"), ("text", "TextArea#0"), ("input", "TextInput#0")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskSecret,
        content: "UI_AskSecretAnswerContent",
        frame: Frame::Window("UI_AskSecretAnswer"),
        parts: &[("ok", "_btnOk"), ("cancel", "_btnCancel"), ("text", "TextArea#0"), ("input", "TextInput#0")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskShortcut,
        content: "UI_AskCustomShortcutContent",
        frame: Frame::Window("UI_AskCustomShortcut"),
        parts: &[
            ("ok", "_btnOk"),
            ("cancel", "_btnCancel"),
            ("none", "_btnNone"),
            ("reset", "_btnReset"),
            ("text", "TextArea#0"),
            ("key", "Label#0"),
        ],
        hidden: &[],
    },
    Def {
        screen: Screen::AskAlert,
        content: "UI_AskAlertServerContent",
        frame: Frame::Window("UI_AskAlertServer"),
        parts: &[("text", "_txtText"), ("close", "_btnClose"), ("hide_next", "_btnHideNext"), ("note", "Label#0")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskPayZone,
        content: "UI_AskPayZoneInfosContent",
        frame: Frame::Centred,
        parts: &[("text", "_txtText"), ("close", "_btnClose")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskBegin,
        content: "UI_AskGameBegin",
        frame: Frame::Absolute,
        parts: &[("ok", "_btnOk"), ("title", "_lblTitle"), ("line1", "@5"), ("line2", "@6"), ("line3", "@7")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskLink,
        content: "UI_AskLinkWarning",
        frame: Frame::Absolute,
        parts: &[("ok", "_btnOk"), ("text", "_txtText")],
        hidden: &[],
    },
    Def {
        screen: Screen::AskReport,
        content: "UI_AskReportMessage",
        frame: Frame::Absolute,
        parts: &[("ok", "_btnOk"), ("cancel", "_btnCancel"), ("title", "@3"), ("input", "@4")],
        hidden: &[],
    },
    Def {
        screen: Screen::Quantity,
        content: "UI_PopupQuatityContent",
        frame: Frame::Window("UI_PopupQuantity"),
        parts: &[("min", "_btnMin"), ("ok", "_btnOk"), ("max", "_btnMax"), ("input", "TextInput#0")],
        hidden: &[],
    },
    Def {
        screen: Screen::QuantityText,
        content: "UI_PopupQuantityWithDescriptionContent",
        frame: Frame::Window("UI_PopupQuantityWithDescription"),
        parts: &[
            ("min", "_btnMin"),
            ("ok", "_btnOk"),
            ("max", "_btnMax"),
            ("input", "TextInput#0"),
            ("text", "Label#0"),
        ],
        hidden: &[],
    },
    Def {
        screen: Screen::Hexa,
        content: "UI_PopupHexaContent",
        frame: Frame::Window("UI_PopupHexa"),
        parts: &[("ok", "_btnOk"), ("input", "TextInput#0")],
        hidden: &[],
    },
    Def {
        screen: Screen::Knowledge,
        content: "UI_KnownledgeBase",
        frame: Frame::Absolute,
        parts: &[
            ("close", "_btnClose"),
            ("categories", "_lstCategories"),
            ("articles", "_lstArticles"),
            ("search_box", "_tiSearch"),
            ("search_list", "_lstSearch"),
            ("minimize", "_btnMinimize"),
            ("maximize", "_btnMaximize"),
            ("search_label", "@13"),
            ("title", "@16"),
            ("body", "TextArea#0"),
            ("header", "@21"),
        ],
        hidden: &[],
    },
    Def {
        screen: Screen::Tips,
        content: "UI_Tips",
        frame: Frame::Absolute,
        parts: &[
            ("close", "_btnClose"),
            ("close2", "_btnClose2"),
            ("text", "TextArea#0"),
            ("on_start", "_btnTipsOnStart"),
            ("on_start_label", "@6"),
            ("next", "_btnNext"),
            ("previous", "_btnPrevious"),
        ],
        hidden: &[],
    },
    Def {
        screen: Screen::FloatingTips,
        content: "UI_FloatingTips",
        frame: Frame::Centred,
        parts: &[
            ("close", "_btnClose"),
            ("text", "_taTipsContent"),
            ("learn", "_mcLearnMoreButton"),
            ("learn_label", "@2"),
        ],
        hidden: &[],
    },
    Def {
        screen: Screen::Temporis,
        content: "UI_Temporis",
        frame: Frame::Absolute,
        parts: &[
            ("tab_general", "_btnTabGeneral"),
            ("tab_drop", "_btnTabDrop"),
            ("tab_challenge", "_btnTabChallenge"),
            ("tab_dofus", "_btnTabDofus"),
            ("close", "_btnClose"),
            ("tempotons", "_lblTempotons"),
            ("welcome", "_lblWelcome"),
            ("min", "_lblMin"),
            ("gauge", "_pbTempotons"),
        ],
        hidden: &[],
    },
    Def {
        screen: Screen::Tutorial,
        content: "UI_Tutorial",
        frame: Frame::Absolute,
        parts: &[("cancel", "_btnCancel")],
        hidden: &[],
    },
    Def {
        screen: Screen::Cinematic,
        content: "UI_Cinematic",
        frame: Frame::Absolute,
        parts: &[("cancel", "_btnCancel"), ("text", "Label#0")],
        hidden: &[],
    },
    Def {
        screen: Screen::Book,
        content: "UI_DocumentBook",
        frame: Frame::Absolute,
        parts: &[
            ("next", "_btnNext"),
            ("previous", "_btnPrevious"),
            ("close", "_btnClose"),
            ("left_number", "@14"),
            ("right_number", "@5"),
            ("left_page", "@6"),
            ("right_page", "@8"),
        ],
        hidden: &["_btnAskPageLeft", "_btnAskPageRight"],
    },
    Def {
        screen: Screen::Parchment,
        content: "UI_DocumentParchment",
        frame: Frame::Absolute,
        parts: &[("close", "_btnClose"), ("title", "_lblTitle"), ("body", "texto_editavel#0")],
        hidden: &[],
    },
    Def {
        screen: Screen::SignLeft,
        content: "UI_DocumentRoadSignLeft",
        frame: Frame::Absolute,
        parts: &[("close", "_btnClose"), ("title", "_lblTitle"), ("body", "texto_editavel#0")],
        hidden: &[],
    },
    Def {
        screen: Screen::SignRight,
        content: "UI_DocumentRoadSignRight",
        frame: Frame::Absolute,
        parts: &[("close", "_btnClose"), ("title", "_lblTitle"), ("body", "texto_editavel#0")],
        hidden: &[],
    },
    Def {
        screen: Screen::Cards,
        content: "UI_CardsCollection",
        frame: Frame::Absolute,
        parts: &[
            ("grid", "_cgCardsGrid"),
            ("families", "_cgFamiliesGrid"),
            ("search", "_btnSearch"),
            ("input", "_tiSearch"),
            ("close", "_btnCloseBook"),
            ("owner", "_lblCollectionOwner"),
            ("page_title", "_lblCardsPageTitle"),
            ("cards_owned", "_lblTotalCardsOwned"),
            ("foil_owned", "_lblTotalFoilCardsOwned"),
            ("families_done", "_lblTotalFamiliesCompleted"),
            ("families_label", "_lblFamilies"),
            ("bar_cards", "_pbCard"),
            ("bar_foil", "_pbFoilCard"),
            ("bar_families", "_pbFamily"),
        ],
        hidden: &[],
    },
    Def {
        screen: Screen::Recycler,
        content: "UI_CardsRecycler",
        frame: Frame::Absolute,
        parts: &[
            ("grid", "_cgGrid"),
            ("ok", "_btnOK"),
            ("recycle", "_btnRecycle"),
            ("close", "_btnClose"),
            ("title", "@11"),
        ],
        hidden: &[],
    },
    Def {
        screen: Screen::Upgrader,
        content: "UI_CardsUpgrader",
        frame: Frame::Absolute,
        parts: &[("upgrade", "Button#0"), ("reset", "_btnReset"), ("close", "_btnClose"), ("title", "@14")],
        hidden: &[],
    },
];

// ---------------------------------------------------------------- state of the screens

/// An open question to the player: what the text says and what each answer sends.
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    pub screen: Screen,
    pub text: String,
    /// What the yes (or the ok) sends, and what the no sends.
    pub on_yes: Option<C>,
    pub on_no: Option<C>,
    /// What the line under the question sends (the ignore of an invitation).
    pub on_ignore: Option<C>,
    /// The text typed (private message, nickname, answer, the hexadecimal of the popup).
    pub input: String,
    /// Who the private message goes to.
    pub target: String,
    /// The box "do not show again" of the server alert.
    pub hide_next: bool,
    /// The question comes from an invitation the state of the game keeps (it follows it).
    pub invitation: bool,
}

impl Prompt {
    fn new(screen: Screen, text: impl Into<String>) -> Self {
        Prompt {
            screen,
            text: text.into(),
            on_yes: None,
            on_no: None,
            on_ignore: None,
            input: String::new(),
            target: String::new(),
            hide_next: false,
            invitation: false,
        }
    }

    /// A notice with one button.
    pub fn notice(text: impl Into<String>) -> Self {
        Prompt::new(Screen::AskOk, text)
    }

    /// A question with two answers.
    pub fn confirm(text: impl Into<String>, yes: Option<C>, no: Option<C>) -> Self {
        Prompt { on_yes: yes, on_no: no, ..Prompt::new(Screen::AskYesNo, text) }
    }

    /// A box with only a cancel button, for an invitation that waits for the answer.
    pub fn waiting(text: impl Into<String>, cancel: Option<C>) -> Self {
        Prompt { on_yes: cancel, ..Prompt::new(Screen::AskCancel, text) }
    }

    /// A private message to a character.
    pub fn whisper(name: &str) -> Self {
        Prompt { target: name.to_owned(), ..Prompt::new(Screen::AskPrivateChat, texts::ask_private_chat(name)) }
    }

    /// The answer to the secret question that lets a character of high level be erased.
    pub fn secret(character: i64) -> Self {
        Prompt { target: character.to_string(), ..Prompt::new(Screen::AskSecret, texts::ASK_SECRET_DELETE) }
    }

    /// The ask of the key of a slot with a custom shortcut: the key it holds now is shown.
    pub fn shortcut(slot: &str, current: &str) -> Self {
        Prompt {
            target: slot.to_owned(),
            input: current.to_owned(),
            ..Prompt::new(Screen::AskShortcut, texts::ASK_SHORTCUT_PROMPT)
        }
    }

    /// The question of a kind of screen (the text is the one the player reads).
    pub fn of(screen: Screen, text: impl Into<String>) -> Self {
        Prompt::new(screen, text)
    }
}

/// What the number of the quantity popup is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantityFor {
    Drop(u32),
    Destroy(u32),
    Buy(u32),
    Sell(u32),
}

impl QuantityFor {
    fn message(self, quantity: u32) -> C {
        match self {
            QuantityFor::Drop(id) => C::DropItem { id, quantity },
            QuantityFor::Destroy(id) => C::DestroyItem { id, quantity },
            QuantityFor::Buy(model) => C::ShopBuy { model, quantity },
            QuantityFor::Sell(item) => C::ShopSell { item, quantity },
        }
    }
}

/// The quantity popup: the number held between its bounds, what it is for, and what is typed.
#[derive(Debug, Clone, PartialEq)]
pub struct QuantityAsk {
    pub purpose: QuantityFor,
    pub quantity: Quantity,
    pub text: String,
    pub typed: String,
}

/// The knowledge base: the search typed, the category and the article open.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KnowledgeView {
    pub query: String,
    pub category: Option<u32>,
    pub article: Option<u32>,
    pub maximized: bool,
}

/// The collection of cards: what the server has not told yet stays at zero.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CardsView {
    pub query: String,
    pub picked: Option<usize>,
    pub family: Option<usize>,
    pub owned: u32,
    pub total: u32,
}

/// A document the pack holds (`documentos/<language>_<number>_*.json`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DocView {
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub pages: Vec<String>,
}

/// Reads a document of the pack by its number.
pub fn load_document(root: &std::path::Path, id: u32) -> Option<DocView> {
    let folder = root.join("documentos");
    let prefix = format!("pt_{id}_");
    let file = std::fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .find(|e| e.file_name().to_string_lossy().starts_with(&prefix))?;
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file.path()).ok()?).ok()?;
    let vars = v.get("variaveis")?;
    let text = |k: &str| vars.get(k).and_then(|x| x.as_str()).unwrap_or_default().trim_start_matches('/').to_owned();
    let pages = vars
        .get("pages")
        .and_then(|p| p.as_array())
        .map(|p| p.iter().filter_map(|x| x.as_str()).map(texts::without_tags).collect())
        .unwrap_or_default();
    Some(DocView {
        kind: text("type"),
        title: text("title"),
        subtitle: text("subtitle"),
        author: text("author"),
        pages,
    })
}

/// Where the banner parts sit: the icons on the buttons, the markers of the slots and the circle of the clock.
#[derive(Debug, Clone, Default)]
struct BannerSpots {
    icons: Vec<(&'static str, (f32, f32))>,
    help: Option<(f32, f32)>,
    slots: Vec<(f32, f32)>,
    circle: Option<(f32, f32)>,
    /// Side of the circle's placer: the face drawn in it fits this.
    circle_side: f32,
}

/// The icon molds of the banner and the button each one sits on.
const BANNER_BUTTONS: [(&str, &str); 10] = [
    ("UI_BannerInventoryIcon", "_btnInventory"),
    ("UI_BannerSpellIcon", "_btnSpells"),
    ("UI_BannerStatsIcon", "_btnStatsJob"),
    ("UI_BannerBookIcon", "_btnQuests"),
    ("UI_BannerMapIcon", "_btnMap"),
    ("UI_BannerFriendsIcon", "_btnFriends"),
    ("UI_BannerGuildIcon", "_btnGuild"),
    ("UI_BannerMountIcon", "_btnMount"),
    ("UI_BannerPvpIcon", "_btnPvP"),
    ("UI_BannerTemporisIcon", "_btnTemporis"),
];

/// The markers of the five spell slots of the banner.
const BANNER_SLOTS: [&str; 5] = ["_ctrCC", "_ctr1", "_ctr2", "_ctr3", "_ctr4"];

/// Side of a slot of the banner.
const SLOT: f32 = 25.0;

/// What a key goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Prompt,
    /// The key of a custom shortcut: the last one pressed is the one kept.
    Key,
    Hex,
    Quantity,
    Query,
    CardQuery,
}

/// The screens of this module, measured, with their state.
#[derive(Debug, Clone, Default)]
pub struct HelpUi {
    pub prompt: Option<Prompt>,
    pub quantity: Option<QuantityAsk>,
    pub knowledge: KnowledgeView,
    pub temporis: TemporisTab,
    pub cards: CardsView,
    /// The tip shown and whether the tips open at the start.
    pub tip: usize,
    pub tips_on_start: bool,
    /// The text of the cinematic and of the tutorial.
    pub story: String,
    /// The ways out the main menu asked for and the shell did not take yet.
    pub exits: Vec<Exit>,
    /// The custom shortcuts the player set (kept on the client side, see `client_store`).
    pub keys: CustomKeys,
    /// The hour and the minute the clock of the banner shows (none: the arrows stand at the top).
    pub clock: Option<(u32, u32)>,
    open: Vec<Screen>,
    places: Vec<Place<Screen>>,
    wrappers: Vec<(Screen, &'static str, (f32, f32))>,
    banner: BannerSpots,
    base: KnowledgeBase,
    root: std::path::PathBuf,
    document: Option<(u32, DocView)>,
    /// The text of an invitation the player answered (the state of the game still holds it until the server closes it).
    answered: Option<String>,
}

/// The box of a measured mold (the union of its parts that have a size).
fn bounds(rec: &mut Resources, mold: &str) -> Option<(f32, f32, f32, f32)> {
    let placed = template::measure(rec, mold, (0.0, 0.0), &Fills::default())?;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y, w, h) in placed.iter().map(|p| p.rect).filter(|r| r.2 > 0.0 && r.3 > 0.0) {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + w), y1.max(y + h));
    }
    (x0 <= x1).then_some((x0, y0, x1 - x0, y1 - y0))
}

impl HelpUi {
    /// Measures the screens in the pack. A screen the pack lacks is just not drawn.
    pub fn from_pack(rec: &mut Resources) -> Self {
        let mut me = HelpUi {
            base: rec.lang.knowledge.clone(),
            root: rec.root.clone(),
            tips_on_start: true,
            ..HelpUi::default()
        };
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        for def in &DEFS {
            let origin = match def.frame {
                Frame::Absolute => (0.0, 0.0),
                Frame::Centred => centred(rec, def.content),
                Frame::Window(wrapper) => {
                    let Some(path) = template::resolve(rec, wrapper, "_winBackground") else { continue };
                    let Some(win) = template::measure(rec, wrapper, (0.0, 0.0), &Fills::default())
                        .and_then(|v| v.into_iter().find(|p| p.path == path))
                        .map(|p| p.rect)
                    else {
                        continue;
                    };
                    let (left, top) = ((w - win.2) / 2.0, ((h - win.3) / 2.0).max(0.0));
                    me.wrappers.push((def.screen, wrapper, (left - win.0, top - win.1)));
                    let Some(c) = bounds(rec, def.content) else { continue };
                    (left + (win.2 - c.2) / 2.0 - c.0, top + TITLE_BAR - c.1)
                }
            };
            let spec = Spec {
                screen: def.screen,
                template: def.content,
                parts: def.parts.iter().map(|(k, s)| part(k, s)).collect(),
                hidden: def.hidden.iter().map(|s| (*s).to_owned()).collect(),
            };
            if let Some(p) = Place::measure(rec, &spec, origin) {
                me.places.push(p);
            }
        }
        me.banner = Self::measure_banner(rec);
        me
    }

    fn measure_banner(rec: &mut Resources) -> BannerSpots {
        let banner = &ui_roles::GAME;
        let placed = template::measure(rec, banner.template, banner.origin, &Fills::default()).unwrap_or_default();
        let rect = |rec: &mut Resources, name: &str| {
            let path = template::resolve(rec, banner.template, name)?;
            placed.iter().find(|p| p.path == path).map(|p| p.rect)
        };
        let mut spots = BannerSpots::default();
        for (mold, button) in BANNER_BUTTONS {
            if let Some(r) = rect(rec, button) {
                spots.icons.push((mold, (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)));
            }
        }
        spots.help = rect(rec, "_btnHelp").map(|r| (r.0 + 8.0, r.1 + 8.0));
        spots.slots = BANNER_SLOTS.iter().filter_map(|n| rect(rec, n)).map(|r| (r.0, r.1)).collect();
        if let Some(r) = rect(rec, "_mcCircleXtraPlacer") {
            spots.circle = Some((r.0 + r.2 / 2.0, r.1 + r.3 / 2.0));
            spots.circle_side = r.2.min(r.3);
        }
        spots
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

    /// The screens open, the bottom one first.
    pub fn screens(&self) -> &[Screen] {
        &self.open
    }

    /// Opens a screen on top (a screen the pack has no mold for does not open, except the tracker).
    pub fn open(&mut self, screen: Screen) {
        if screen != Screen::Tracker && self.place(screen).is_none() {
            return;
        }
        match screen {
            Screen::Knowledge => self.knowledge = KnowledgeView::default(),
            Screen::Cards => self.cards.query.clear(),
            Screen::Temporis => self.temporis = TemporisTab::default(),
            _ => {}
        }
        self.close_screen(screen);
        self.open.push(screen);
    }

    fn close_screen(&mut self, screen: Screen) {
        self.open.retain(|s| *s != screen);
    }

    /// Closes a screen and what it held.
    pub fn close(&mut self, screen: Screen) {
        self.close_screen(screen);
        if self.prompt.as_ref().is_some_and(|p| p.screen == screen) {
            self.prompt = None;
        }
        if matches!(screen, Screen::Quantity | Screen::QuantityText) {
            self.quantity = None;
        }
    }

    pub fn toggle(&mut self, screen: Screen) {
        if self.is_open(screen) {
            self.close(screen);
        } else {
            self.open(screen);
        }
    }

    /// Asks a question (it replaces the one open).
    pub fn ask(&mut self, prompt: Prompt) {
        if let Some(old) = self.prompt.take() {
            self.close_screen(old.screen);
        }
        if self.place(prompt.screen).is_none() {
            return;
        }
        let screen = prompt.screen;
        self.prompt = Some(prompt);
        self.close_screen(screen);
        self.open.push(screen);
    }

    /// Opens the quantity popup: the number is held in `min..=max`, and `text` (when it has any) describes what for.
    pub fn ask_quantity(&mut self, purpose: QuantityFor, min: u32, max: u32, text: &str) {
        let screen = if text.is_empty() { Screen::Quantity } else { Screen::QuantityText };
        if self.place(screen).is_none() {
            return;
        }
        self.close(Screen::Quantity);
        self.close(Screen::QuantityText);
        let quantity = Quantity::new(min, max);
        self.quantity =
            Some(QuantityAsk { purpose, typed: quantity.value.to_string(), quantity, text: text.to_owned() });
        self.open.push(screen);
    }

    /// Opens the cinematic with its text.
    pub fn play_cinematic(&mut self, text: &str) {
        text.clone_into(&mut self.story);
        self.open(Screen::Cinematic);
    }

    /// The document the state of the game has open, read from the pack once.
    fn document_for(&mut self, id: u32) -> Option<&DocView> {
        if self.document.as_ref().map(|(n, _)| *n) != Some(id) {
            self.document = load_document(&self.root, id).map(|d| (id, d));
        }
        self.document.as_ref().map(|(_, d)| d)
    }

    /// The screen a kind of document opens.
    fn screen_of(kind: &str) -> Screen {
        match kind {
            "book" => Screen::Book,
            "roadsignleft" => Screen::SignLeft,
            "roadsignright" => Screen::SignRight,
            _ => Screen::Parchment,
        }
    }

    /// Opens what the state of the game says is open and closes what it says is not: the question of an invitation and
    /// the document. Call before drawing and before a click.
    pub fn sync(&mut self, game: &GameState) {
        let ask = extra_panels::ask_from(game);
        match (&ask, self.answered.as_ref()) {
            (Some(a), Some(text)) if a.text == *text => {}
            (Some(a), _) => {
                self.answered = None;
                if !self.prompt.as_ref().is_some_and(|p| p.invitation && p.text == a.text) {
                    let mut p = if a.waiting {
                        Prompt::waiting(a.text.clone(), Some(a.yes.clone()))
                    } else {
                        Prompt::confirm(a.text.clone(), Some(a.yes.clone()), Some(a.no.clone()))
                    };
                    p.invitation = true;
                    self.ask(p);
                }
            }
            (None, _) => {
                self.answered = None;
                if self.prompt.as_ref().is_some_and(|p| p.invitation) {
                    if let Some(p) = self.prompt.take() {
                        self.close_screen(p.screen);
                    }
                }
            }
        }
        let wanted = if game.document.open {
            let kind = self.document_for(game.document.id).map(|d| d.kind.clone()).unwrap_or_default();
            Some(Self::screen_of(&kind))
        } else {
            None
        };
        for screen in [Screen::Book, Screen::Parchment, Screen::SignLeft, Screen::SignRight] {
            let want = wanted == Some(screen);
            if want && !self.is_open(screen) {
                self.open(screen);
            } else if !want && self.is_open(screen) {
                self.close_screen(screen);
            }
        }
    }

    // ------------------------------------------------------------ typing

    /// The field the keys go to: the one of the topmost open screen with one.
    fn typing(&self) -> Option<Field> {
        match self.open.last()? {
            Screen::AskPrivateChat | Screen::AskNickname | Screen::AskSecret | Screen::AskReport => Some(Field::Prompt),
            Screen::AskShortcut => Some(Field::Key),
            Screen::Hexa => Some(Field::Hex),
            Screen::Quantity | Screen::QuantityText => Some(Field::Quantity),
            Screen::Knowledge => Some(Field::Query),
            Screen::Cards => Some(Field::CardQuery),
            _ => None,
        }
    }

    /// Whether the keys go to a field of these screens now.
    pub fn wants_keys(&self) -> bool {
        self.typing().is_some()
    }

    pub fn type_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        match self.typing() {
            Some(Field::Prompt) => {
                if let Some(p) = self.prompt.as_mut().filter(|p| p.input.chars().count() < 200) {
                    p.input.push(c);
                }
            }
            Some(Field::Key) => {
                if let (Some(p), Some(_)) = (self.prompt.as_mut(), crate::shortcut_keys::KeyPress::from_char(c)) {
                    p.input = c.to_ascii_uppercase().to_string();
                }
            }
            Some(Field::Hex) => {
                if let Some(p) = self.prompt.as_mut().filter(|p| p.input.len() < 8 && c.is_ascii_hexdigit()) {
                    p.input.push(c.to_ascii_uppercase());
                }
            }
            Some(Field::Quantity) => {
                if let Some(q) = self.quantity.as_mut().filter(|q| c.is_ascii_digit() && q.typed.len() < 9) {
                    q.typed.push(c);
                    let typed = q.typed.clone();
                    q.quantity.type_text(&typed);
                }
            }
            Some(Field::Query) if self.knowledge.query.chars().count() < 40 => {
                self.knowledge.query.push(c);
                self.knowledge.article = None;
            }
            Some(Field::CardQuery) if self.cards.query.chars().count() < 40 => self.cards.query.push(c),
            _ => {}
        }
    }

    pub fn backspace(&mut self) {
        match self.typing() {
            Some(Field::Prompt | Field::Hex | Field::Key) => {
                if let Some(p) = self.prompt.as_mut() {
                    p.input.pop();
                }
            }
            Some(Field::Quantity) => {
                if let Some(q) = self.quantity.as_mut() {
                    q.typed.pop();
                    let typed = q.typed.clone();
                    q.quantity.type_text(&typed);
                }
            }
            Some(Field::Query) => {
                self.knowledge.query.pop();
                self.knowledge.article = None;
            }
            Some(Field::CardQuery) => {
                self.cards.query.pop();
            }
            None => {}
        }
    }

    // ------------------------------------------------------------ what the lists hold

    /// The articles the screen lists: the ones of the category open, or those whose title or keywords hold every word
    /// of the search.
    pub fn listed_articles(&self) -> Vec<u32> {
        let k = &self.knowledge;
        let words: Vec<String> = k.query.split_whitespace().map(str::to_lowercase).collect();
        self.base
            .articles
            .iter()
            .filter(|a| {
                if !words.is_empty() {
                    let haystack = format!("{} {}", a.title, a.keywords.join(" ")).to_lowercase();
                    return words.iter().all(|w| haystack.contains(w.as_str()));
                }
                Some(a.category) == k.category
            })
            .map(|a| a.id)
            .collect()
    }

    /// The categories of the knowledge base, in the order the list shows them.
    pub fn categories(&self) -> Vec<(u32, &str)> {
        self.base.categories.iter().map(|c| (c.id, c.name.as_str())).collect()
    }

    /// The tips, in the order of their numbers.
    fn tips(&self) -> Vec<&str> {
        self.base.tips.values().map(String::as_str).collect()
    }

    // ------------------------------------------------------------ drawing

    fn dim(f: &mut Fills, place: &Place<Screen>, keys: &[&str]) {
        for k in keys {
            place.set(f, k, Fill::Hidden);
        }
    }

    /// The window of a screen that hangs in one (drawn first, below the content).
    fn draw_wrapper(&self, c: &mut Scene, rec: &mut Resources, screen: Screen, depth: i64) {
        if let Some((_, mold, origin)) = self.wrappers.iter().find(|(s, _, _)| *s == screen) {
            template::draw(c, rec, mold, *origin, &Fills::default(), depth);
        }
    }

    fn draw_prompt(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, prompt: &Prompt, depth: i64) {
        let mut f = place.base_fills();
        let mut text = |key: &str, t: &str| place.set(&mut f, key, Fill::Text(t.to_owned()));
        match place.screen {
            Screen::AskYesNo | Screen::AskYesNoIgnore => {
                text("text", &prompt.text);
                text("yes", texts::YES);
                text("no", texts::NO);
                if place.screen == Screen::AskYesNoIgnore {
                    text("note", texts::ASK_IGNORE);
                }
            }
            Screen::AskOk | Screen::AskOkWait => {
                text("text", &prompt.text);
                text("ok", texts::OK);
            }
            Screen::AskCancel => {
                text("text", &prompt.text);
                text("cancel", texts::CANCEL);
            }
            Screen::AskMainMenu => {
                text("cancel", texts::CANCEL);
                text("disconnect", texts::ASK_DISCONNECT);
                text("change", texts::ASK_CHANGE_CHARACTER);
                text("quit", texts::ASK_QUIT);
            }
            Screen::AskPrivateChat => {
                // the mold has no line for the addressee: it is written over the message box
                if let Some((x, y, w, _)) = place.rect("input") {
                    let order = DrawOrder { layer: layer::UI, depth: depth + 2 };
                    let rect = (x, y - 14.0, w, 14.0);
                    let label = Drawing::Label {
                        rect,
                        text: prompt.text.clone(),
                        color: [255, 230, 170, 255],
                        align: 0,
                        face: String::new(),
                        size: 11,
                    };
                    c.push(order, label);
                }
                text("input", &prompt.input);
                text("send", texts::ASK_SEND);
                text("add_friend", texts::ADD_FRIEND);
                text("cancel", texts::CANCEL);
                place.set(&mut f, "input", Fill::Focused);
            }
            Screen::AskNickname | Screen::AskSecret => {
                text("text", &prompt.text);
                text("input", &prompt.input);
                text("ok", texts::OK);
                text("cancel", texts::CANCEL);
                place.set(&mut f, "input", Fill::Focused);
            }
            Screen::AskShortcut => {
                text("text", &prompt.text);
                text("key", &prompt.input);
                text("ok", texts::OK);
                text("cancel", texts::CANCEL);
                text("none", texts::ASK_NO_KEY);
                text("reset", texts::ASK_RESET);
            }
            Screen::AskAlert => {
                text("text", &prompt.text);
                text("close", texts::CLOSE_BUTTON);
                text("note", texts::ASK_HIDE_NEXT);
                if prompt.hide_next {
                    place.set(&mut f, "hide_next", Fill::Pressed);
                }
            }
            Screen::AskPayZone => {
                text("text", texts::PAY_ZONE_CONTENT);
                text("close", texts::CLOSE_BUTTON);
            }
            Screen::AskBegin => {
                text("title", texts::ASK_BEGIN_TITLE);
                text("line1", &prompt.text);
                text("ok", texts::OK);
            }
            Screen::AskLink => {
                text("text", if prompt.text.is_empty() { texts::ASK_LINK_WARNING } else { &prompt.text });
                text("ok", texts::OK);
            }
            Screen::AskReport => {
                text("title", texts::ASK_REPORT_TITLE);
                text("input", &prompt.input);
                text("ok", texts::OK);
                text("cancel", texts::CANCEL);
                place.set(&mut f, "input", Fill::Focused);
            }
            Screen::Hexa => {
                text("input", &prompt.input);
                text("ok", texts::OK);
                place.set(&mut f, "input", Fill::Focused);
            }
            _ => {}
        }
        template::draw(c, rec, place.template, place.origin, &f, depth + 1);
    }

    fn draw_quantity(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, ask: &QuantityAsk, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "input", Fill::Text(ask.quantity.value.to_string()));
        place.set(&mut f, "input", Fill::Focused);
        place.set(&mut f, "min", Fill::Text(texts::QUANTITY_MIN.to_owned()));
        place.set(&mut f, "max", Fill::Text(texts::QUANTITY_MAX.to_owned()));
        place.set(&mut f, "text", Fill::Text(ask.text.clone()));
        template::draw(c, rec, place.template, place.origin, &f, depth + 1);
        // the small check mark sits on the confirm button
        if let Some((x, y, w, h)) = place.rect("ok") {
            template::draw(
                c,
                rec,
                "UI_PopupQuantityOk",
                (x + w / 2.0 - 7.0, y + h / 2.0 - 6.0),
                &Fills::default(),
                depth + 2,
            );
        }
    }

    fn draw_knowledge(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        let k = &self.knowledge;
        let searching = !k.query.trim().is_empty();
        let article = k.article.and_then(|id| self.base.articles.iter().find(|a| a.id == id));
        let mut f = place.base_fills();
        place.set(&mut f, "search_box", Fill::Text(k.query.clone()));
        place.set(&mut f, "search_box", Fill::Focused);
        place.set(&mut f, "search_label", Fill::Text(texts::KNOWLEDGE_SEARCH.to_owned()));
        if article.is_some() || searching || k.category.is_some() {
            place.set(&mut f, "header", Fill::Text(texts::KNOWLEDGE_TITLE.to_owned()));
        } else {
            place.set(&mut f, "header", Fill::Hidden);
        }
        let row = |text: &str| {
            let mut r = Fills::default();
            r.set("@1", Fill::Text(text.to_owned()));
            r
        };
        let category_name = |id: u32| self.base.categories.iter().find(|c| c.id == id).map(|c| c.name.clone());
        if let Some(a) = article {
            Self::dim(&mut f, place, &["categories", "articles", "search_list"]);
            place.set(&mut f, "title", Fill::Text(a.title.clone()));
            place.set(&mut f, "body", Fill::Text(a.body.clone()));
        } else if searching {
            Self::dim(&mut f, place, &["categories", "articles", "title", "body"]);
            let rows = self
                .listed_articles()
                .iter()
                .filter_map(|id| self.base.articles.iter().find(|a| a.id == *id))
                .map(|a| row(&a.title))
                .collect();
            place.set(&mut f, "search_list", Fill::Rows(rows));
        } else if let Some(cat) = k.category {
            Self::dim(&mut f, place, &["categories", "search_list", "body"]);
            place.set(&mut f, "title", Fill::Text(category_name(cat).unwrap_or_default()));
            let rows = self
                .listed_articles()
                .iter()
                .filter_map(|id| self.base.articles.iter().find(|a| a.id == *id))
                .map(|a| row(&a.title))
                .collect();
            place.set(&mut f, "articles", Fill::Rows(rows));
        } else {
            Self::dim(&mut f, place, &["articles", "search_list", "title", "body"]);
            let rows = self.base.categories.iter().map(|cat| row(&cat.name)).collect();
            place.set(&mut f, "categories", Fill::Rows(rows));
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_tips(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        let tips = self.tips();
        let tip = tips.get(self.tip % tips.len().max(1)).copied().unwrap_or(texts::TIPS_EMPTY);
        let mut f = place.base_fills();
        place.set(&mut f, "text", Fill::Text(tip.to_owned()));
        place.set(&mut f, "close2", Fill::Text(texts::CLOSE_BUTTON.to_owned()));
        place.set(&mut f, "on_start_label", Fill::Text(texts::TIPS_ON_START.to_owned()));
        place.set(&mut f, "next", Fill::Text(texts::TIPS_NEXT.to_owned()));
        place.set(&mut f, "previous", Fill::Text(texts::TIPS_PREVIOUS.to_owned()));
        if self.tips_on_start {
            place.set(&mut f, "on_start", Fill::Pressed);
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
        if let Some((x, y, _, _)) = place.rect("on_start_label") {
            template::draw(c, rec, "HelpWithBack", (x - 4.0, y + 6.0), &Fills::default(), depth + 1);
        }
    }

    fn draw_floating_tips(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        let tips = self.tips();
        let tip = tips.get(self.tip % tips.len().max(1)).copied().unwrap_or(texts::TIPS_EMPTY);
        let mut f = place.base_fills();
        place.set(&mut f, "text", Fill::Text(tip.to_owned()));
        place.set(&mut f, "learn_label", Fill::Text(texts::TIPS_LEARN_MORE.to_owned()));
        template::draw(c, rec, place.template, place.origin, &f, depth);
        if let Some((x, y, _, _)) = place.rect("learn") {
            template::draw(c, rec, "Help", (x + 12.0, y + 6.0), &Fills::default(), depth + 1);
        }
    }

    fn draw_temporis(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "welcome", Fill::Text(texts::TEMPORIS_WELCOME.to_owned()));
        place.set(&mut f, "tempotons", Fill::Text(texts::temporis_tempotons(0)));
        place.set(&mut f, "min", Fill::Text(texts::TEMPORIS_MIN.to_owned()));
        place.set(&mut f, "gauge", Fill::Gauge(0.0));
        for (key, tab) in [
            ("tab_general", TemporisTab::General),
            ("tab_drop", TemporisTab::Drop),
            ("tab_challenge", TemporisTab::Challenge),
            ("tab_dofus", TemporisTab::Dofus),
        ] {
            place.set(&mut f, key, Fill::Text(tab.title().to_owned()));
            place.set(&mut f, key, if tab == self.temporis { Fill::Pressed } else { Fill::Released });
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_document(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let doc = self.document.as_ref().filter(|(id, _)| *id == game.document.id).map(|(_, d)| d);
        let mut f = place.base_fills();
        let title = doc.map(|d| d.title.clone()).unwrap_or_default();
        place.set(&mut f, "title", Fill::Text(title));
        if place.screen == Screen::Book {
            let pages = doc.map_or(0, |d| d.pages.len());
            let at = game.document.page.min(pages.saturating_sub(1));
            place.set(&mut f, "left_number", Fill::Text(texts::book_page(at + 1)));
            place.set(&mut f, "right_number", Fill::Text(texts::book_page(at + 2)));
            template::draw(c, rec, place.template, place.origin, &f, depth);
            let order = DrawOrder { layer: layer::UI, depth: depth + 1 };
            // the mold has no line for the title: it is written on the top of the left page
            if let (Some((x, y, w, _)), Some(d)) = (place.rect("left_page"), doc) {
                let rect = (x, y - 18.0, w, 16.0);
                let text =
                    if d.subtitle.is_empty() { d.title.clone() } else { format!("{} - {}", d.title, d.subtitle) };
                c.push(
                    order,
                    Drawing::Label { rect, text, color: [60, 40, 20, 255], align: 1, face: String::new(), size: 12 },
                );
            }
            for (key, n) in [("left_page", at), ("right_page", at + 1)] {
                let (Some(rect), Some(d)) = (place.rect(key), doc) else { continue };
                let text: String = d.pages.get(n).map(|p| p.chars().take(PAGE_CHARS).collect()).unwrap_or_default();
                let text = if text.is_empty() && n == 0 { texts::BOOK_NO_PAGES.to_owned() } else { text };
                c.push(
                    order,
                    Drawing::Label { rect, text, color: [60, 40, 20, 255], align: 0, face: String::new(), size: 11 },
                );
            }
        } else {
            let body = doc.map(|d| d.pages.join("\n")).unwrap_or_default();
            place.set(&mut f, "body", Fill::Text(body));
            template::draw(c, rec, place.template, place.origin, &f, depth);
        }
    }

    fn draw_cards(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        let v = &self.cards;
        place.set(&mut f, "input", Fill::Text(v.query.clone()));
        place.set(&mut f, "input", Fill::Focused);
        place.set(&mut f, "search", Fill::Text(texts::CARDS_SEARCH.to_owned()));
        place.set(
            &mut f,
            "owner",
            Fill::Text(game.stats.as_ref().map_or_else(String::new, |_| texts::CARDS_TITLE.to_owned())),
        );
        place.set(&mut f, "families_label", Fill::Text(texts::CARDS_FAMILIES.to_owned()));
        place.set(&mut f, "cards_owned", Fill::Text(texts::cards_owned(v.owned, v.total)));
        place.set(&mut f, "foil_owned", Fill::Text(texts::cards_owned(0, v.total)));
        place.set(&mut f, "families_done", Fill::Text(texts::cards_owned(0, FAMILY_CELLS as u32)));
        let share = if v.total > 0 { v.owned as f32 / v.total as f32 } else { 0.0 };
        place.set(&mut f, "bar_cards", Fill::Gauge(share));
        place.set(&mut f, "bar_foil", Fill::Gauge(0.0));
        place.set(&mut f, "bar_families", Fill::Gauge(0.0));
        template::draw(c, rec, place.template, place.origin, &f, depth);
        // the slots of the grids: one background each, and the frame on the picked one
        if let Some((x, y, w, h)) = place.rect("grid") {
            let columns = ((w / 45.0) as usize).max(1);
            for n in 0..CARD_CELLS.min(columns * ((h / 46.0) as usize)) {
                let at = (x + (n % columns) as f32 * 45.0, y + (n / columns) as f32 * 46.0);
                template::draw(c, rec, "UI_CardGridBackground", at, &Fills::default(), depth + 1);
                if v.picked == Some(n) {
                    template::draw(c, rec, "UI_CardGridHighlight", at, &Fills::default(), depth + 2);
                }
            }
        }
        if let Some((x, y, _, _)) = place.rect("families") {
            for n in 0..FAMILY_CELLS {
                let at = (x + n as f32 * 85.0, y);
                template::draw(c, rec, "UI_CardsCollectionContainerBackground", at, &Fills::default(), depth + 1);
                if v.family == Some(n) {
                    template::draw(c, rec, "UI_CardsCollectionContainerHighlight", at, &Fills::default(), depth + 2);
                }
            }
        }
    }

    fn draw_recycler(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::CARDS_RECYCLER_TITLE.to_owned()));
        place.set(&mut f, "ok", Fill::Text(texts::CARDS_RECYCLE.to_owned()));
        place.set(&mut f, "recycle", Fill::Hidden);
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_upgrader(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::CARDS_UPGRADER_TITLE.to_owned()));
        place.set(&mut f, "upgrade", Fill::Text(texts::CARDS_UPGRADE.to_owned()));
        place.set(&mut f, "reset", Fill::Text(texts::CARDS_RESET.to_owned()));
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    /// The quest tracker: the first quest in progress, drawn with the part molds of the quest book, row by row.
    fn draw_tracker(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, depth: i64) {
        let order = DrawOrder { layer: layer::UI, depth };
        let journal = {
            let first = game.quests.iter().find(|q| !q.finished).map(|q| q.id);
            QuestJournal::build(&game.quests, &game.quest_status, &rec.lang.quests, &rec.lang.npcs, first)
        };
        let (x, mut y) = TRACKER_AT;
        let Some(first) = game.quests.iter().find(|q| !q.finished) else {
            c.push(
                order,
                Drawing::Text { x, y, text: texts::TRACKER_NONE.to_owned(), color: [255, 255, 255, 255], scale: 1 },
            );
            return;
        };
        let name = journal.in_progress.iter().find(|q| q.id == first.id).map(|q| q.name.clone()).unwrap_or_default();
        // the markers before the title: bound to the account, repeatable, and the speech bubble of a dialog step
        let flags: Vec<&str> = first.rest.split(';').collect();
        let marked = |n: usize| flags.get(n).is_some_and(|f| *f == "1");
        let mut at = x;
        if marked(1) {
            template::draw(c, rec, "UI_QuestsAccount", (at + 6.0, y + 8.0), &Fills::default(), depth);
            at += 14.0;
        }
        if marked(2) {
            template::draw(c, rec, "UI_QuestsRepeatable", (at + 6.0, y + 8.0), &Fills::default(), depth);
            at += 16.0;
        }
        let status = game.quest_status.get(&first.id);
        if status.is_some_and(|s| s.rest.iter().any(|r| !r.is_empty())) {
            template::draw(c, rec, "UI_QuestsBubble", (at + 6.0, y + 8.0), &Fills::default(), depth);
            at += 14.0;
        }
        c.push(order, Drawing::Text { x: at, y, text: name, color: [255, 230, 170, 255], scale: 1 });
        y += TRACKER_ROW;
        let Some(detail) = journal.detail else { return };
        let mut step = Fills::default();
        step.set("@5", Fill::Text(detail.step_name));
        template::draw(c, rec, "UI_QuestsStepItem", (x, y), &step, depth);
        y += TRACKER_ROW;
        for o in detail.objectives {
            let mut r = Fills::default();
            r.set("@3", Fill::Text(o.text));
            if !o.done {
                r.set("@1", Fill::Hidden);
            } else {
                r.set("@4", Fill::Hidden);
            }
            template::draw(c, rec, "UI_QuestsObjectivetItem", (x, y), &r, depth);
            y += TRACKER_ROW + 10.0;
        }
    }

    /// The parts drawn over the banner: the icons on the buttons, the slots, the clock or the compass.
    fn draw_banner(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, pointer: Option<(f32, f32)>) {
        let plain = Fills::default();
        let spots = &self.banner;
        for (mold, at) in &spots.icons {
            template::draw(c, rec, mold, *at, &plain, BANNER_DEPTH);
        }
        if let Some(at) = spots.help {
            template::draw(c, rec, "UI_BannerChatCommandAll", at, &plain, BANNER_DEPTH);
        }
        for (x, y) in &spots.slots {
            template::draw(c, rec, "UI_BannerContainerBackground", (*x, *y), &plain, BANNER_DEPTH);
            template::draw(c, rec, "UI_BannerContainerBorder", (*x, *y), &plain, BANNER_DEPTH);
            if pointer.is_some_and(|(px, py)| px >= *x && px < x + SLOT && py >= *y && py < y + SLOT) {
                template::draw(c, rec, "UI_BannerContainerHighLight", (*x, *y), &plain, BANNER_DEPTH + 1);
            }
        }
        let Some(centre) = spots.circle else { return };
        let here = game.map.as_ref().and_then(|m| rec.lang.maps.describe(m.id)).map(|(_, x, y)| (x, y));
        match (game.compass, here) {
            (Some((tx, ty)), Some((x, y))) => {
                template::draw(c, rec, "UI_BannerCompassBack", centre, &plain, CIRCLE_DEPTH);
                // the arrow points to the dominant side of the target (quarter turns; the mold points up)
                let (dx, dy) = (tx - x, ty - y);
                let quarters: u8 = if dx.abs() >= dy.abs() {
                    if dx > 0 {
                        1
                    } else {
                        3
                    }
                } else if dy > 0 {
                    2
                } else {
                    0
                };
                self.draw_turned(c, rec, "UI_BannerCompassArrow", centre, quarters);
            }
            (Some(_), None) => {
                template::draw(c, rec, "UI_BannerCompassBack", centre, &plain, CIRCLE_DEPTH);
            }
            (None, _) => {
                if game.compass.is_none() && self.clock.is_none() {
                    template::draw(c, rec, "UI_BannerCompassBack", centre, &plain, CIRCLE_DEPTH);
                    // the circle shows the character's face by default (its "artwork" mode, `artworks/faces/<gfx>`)
                    let face =
                        game.own_actor().and_then(|a| face_art(rec, a.sprite, &a.colors, centre, spots.circle_side));
                    match face {
                        Some(p) => c.push(
                            crate::scene::DrawOrder { layer: crate::scene::layer::UI, depth: CIRCLE_DEPTH + 1 },
                            Drawing::Piece(p),
                        ),
                        None => {
                            template::draw(c, rec, "UI_BannerCompassNoArrow", centre, &plain, CIRCLE_DEPTH);
                        }
                    }
                } else {
                    let (h, m) = self.clock.unwrap_or((0, 0));
                    template::draw(c, rec, "UI_BannerClockBack", centre, &plain, CIRCLE_DEPTH);
                    self.draw_turned(c, rec, "UI_BannerClockArrowHours", centre, ((h % 12) / 3) as u8);
                    self.draw_turned(c, rec, "UI_BannerClockArrowMinutes", centre, (m % 60 / 15) as u8);
                }
            }
        }
    }

    /// A mold drawn apart and turned by quarter turns around its origin.
    fn draw_turned(&self, c: &mut Scene, rec: &mut Resources, mold: &str, at: (f32, f32), quarters: u8) {
        let mut apart = Scene::new(c.width, c.height, [0, 0, 0, 0]);
        template::draw(&mut apart, rec, mold, at, &Fills::default(), CIRCLE_DEPTH + 2);
        c.absorb(apart, |d| match d {
            Drawing::Piece(mut p) => {
                p.rotation = (p.rotation + quarters) % 4;
                Drawing::Piece(p)
            }
            other => other,
        });
    }

    /// Draws the banner parts and the open screens, each over the one opened before.
    pub fn draw(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, pointer: Option<(f32, f32)>) {
        self.draw_banner(c, rec, game, pointer);
        for (i, screen) in self.open.iter().enumerate() {
            let depth = DEPTH + i as i64 * 8;
            if *screen == Screen::Tracker {
                self.draw_tracker(c, rec, game, depth);
                continue;
            }
            let Some(place) = self.place(*screen) else { continue };
            self.draw_wrapper(c, rec, *screen, depth);
            match screen {
                s if s.asks() => {
                    if let Some(p) = self.prompt.as_ref().filter(|p| p.screen == *s) {
                        self.draw_prompt(c, rec, place, p, depth);
                    }
                }
                Screen::Quantity | Screen::QuantityText => {
                    if let Some(q) = &self.quantity {
                        self.draw_quantity(c, rec, place, q, depth);
                    }
                }
                Screen::Hexa => {
                    if let Some(p) = self.prompt.as_ref().filter(|p| p.screen == Screen::Hexa) {
                        self.draw_prompt(c, rec, place, p, depth);
                    }
                }
                Screen::Knowledge => self.draw_knowledge(c, rec, place, depth),
                Screen::Tips => self.draw_tips(c, rec, place, depth),
                Screen::FloatingTips => self.draw_floating_tips(c, rec, place, depth),
                Screen::Temporis => self.draw_temporis(c, rec, place, depth),
                Screen::Tutorial => {
                    let mut f = place.base_fills();
                    place.set(&mut f, "cancel", Fill::Text(texts::TUTORIAL_STOP.to_owned()));
                    template::draw(c, rec, place.template, place.origin, &f, depth);
                }
                Screen::Cinematic => {
                    let mut f = place.base_fills();
                    place.set(&mut f, "text", Fill::Text(self.story.clone()));
                    place.set(&mut f, "cancel", Fill::Text(texts::CINEMATIC_SKIP.to_owned()));
                    template::draw(c, rec, place.template, place.origin, &f, depth);
                }
                Screen::Book | Screen::Parchment | Screen::SignLeft | Screen::SignRight => {
                    self.draw_document(c, rec, game, place, depth);
                }
                Screen::Cards => self.draw_cards(c, rec, game, place, depth),
                Screen::Recycler => self.draw_recycler(c, rec, place, depth),
                Screen::Upgrader => self.draw_upgrader(c, rec, place, depth),
                _ => {}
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
            // a question takes every click; the other windows only the ones inside their box
            if screen.modal() || place.contains(x, y) {
                return Some((*screen, String::new()));
            }
        }
        None
    }

    /// Whether a click at the point lands on one of the open screens.
    pub fn takes_click(&self, x: f32, y: f32) -> bool {
        self.screen_at(x, y).is_some()
    }

    fn row_in(place: &Place<Screen>, key: &str, y: f32, height: f32) -> Option<usize> {
        let r = place.rect(key)?;
        (y >= r.1 && y < r.1 + r.3).then(|| ((y - r.1) / height) as usize)
    }

    /// The click on a control of a question; what it sends comes back.
    fn click_prompt(&mut self, screen: Screen, key: &str) -> Vec<C> {
        let Some(p) = self.prompt.clone().filter(|p| p.screen == screen) else { return Vec::new() };
        let mut out: Vec<C> = Vec::new();
        let mut close = true;
        match (screen, key) {
            (Screen::AskYesNo | Screen::AskYesNoIgnore, "yes") => out.extend(p.on_yes.clone()),
            (Screen::AskYesNo | Screen::AskYesNoIgnore, "no") => out.extend(p.on_no.clone()),
            (Screen::AskYesNoIgnore, "note") => {
                out.extend(p.on_ignore.clone());
                out.extend(p.on_no.clone());
            }
            (Screen::AskOk | Screen::AskOkWait | Screen::AskLink | Screen::AskBegin | Screen::Hexa, "ok") => {
                out.extend(p.on_yes.clone());
            }
            (Screen::AskCancel, "cancel") | (Screen::AskAlert | Screen::AskPayZone, "close") => {
                out.extend(p.on_yes.clone());
            }
            (Screen::AskMainMenu, "disconnect") => self.exits.push(Exit::Disconnect),
            (Screen::AskMainMenu, "change") => self.exits.push(Exit::ChangeCharacter),
            (Screen::AskMainMenu, "quit") => self.exits.push(Exit::Quit),
            (Screen::AskPrivateChat, "send") => {
                let text = p.input.trim();
                if !text.is_empty() && !p.target.is_empty() {
                    out.push(C::Whisper { name: p.target.clone(), text: text.to_owned() });
                } else {
                    close = false;
                }
            }
            (Screen::AskPrivateChat, "add_friend") => {
                if !p.target.is_empty() {
                    out.push(C::FriendAdd { enemy: false, name: p.target.clone() });
                }
            }
            (Screen::AskNickname, "ok") => {
                if p.input.trim().is_empty() {
                    close = false;
                } else {
                    out.push(C::ChooseNickname(p.input.trim().to_owned()));
                }
            }
            (Screen::AskSecret, "ok") => match p.target.parse::<i64>() {
                Ok(id) if !p.input.trim().is_empty() => {
                    out.push(C::DeleteCharacter { id: CharacterId(id), answer: p.input.trim().to_owned() });
                }
                _ => close = false,
            },
            (Screen::AskShortcut, "ok") => {
                let taken = !p.input.is_empty() && self.keys.iter().any(|(slot, k)| *slot != p.target && *k == p.input);
                if taken {
                    close = false;
                } else if p.input.is_empty() {
                    self.keys.remove(&p.target);
                } else {
                    self.keys.insert(p.target.clone(), p.input.clone());
                }
            }
            (Screen::AskShortcut, "none" | "reset") => {
                if let Some(p) = self.prompt.as_mut() {
                    p.input.clear();
                }
                close = false;
            }
            (Screen::AskAlert, "hide_next") => {
                if let Some(p) = self.prompt.as_mut() {
                    p.hide_next = !p.hide_next;
                }
                close = false;
            }
            (_, "cancel") | (Screen::AskReport, "ok") => {}
            _ => close = false,
        }
        if close {
            if p.invitation {
                self.answered = Some(p.text.clone());
            }
            self.prompt = None;
            self.close_screen(screen);
        }
        out
    }

    /// A click: the part under it answers; the requests it makes for the server come back.
    pub fn click(&mut self, x: f32, y: f32, game: &mut GameState) -> Vec<C> {
        let Some((screen, key)) = self.screen_at(x, y) else { return Vec::new() };
        let place = self.place(screen).cloned();
        let key = key.as_str();
        match screen {
            s if s.asks() || s == Screen::Hexa => return self.click_prompt(s, key),
            Screen::Quantity | Screen::QuantityText => {
                let Some(q) = self.quantity.as_mut() else { return Vec::new() };
                if q.quantity.click(key) {
                    let message = q.purpose.message(q.quantity.value);
                    self.close(screen);
                    return vec![message];
                }
                q.typed = q.quantity.value.to_string();
            }
            Screen::Knowledge => {
                let Some(place) = place else { return Vec::new() };
                let k = &self.knowledge;
                // the three lists and the title share the box: what is on the screen now takes the click
                let list = match (k.article, k.query.trim().is_empty(), k.category) {
                    (Some(_), _, _) => "",
                    (None, false, _) => "search_list",
                    (None, true, Some(_)) => "articles",
                    (None, true, None) => "categories",
                };
                let listing = matches!(key, "categories" | "articles" | "search_list")
                    || (key == "header" && list == "categories");
                let key = if listing { list } else { key };
                match key {
                    "close" => self.close(screen),
                    "maximize" | "minimize" => self.knowledge.maximized = !self.knowledge.maximized,
                    "categories" => {
                        let row = Self::row_in(&place, "categories", y, CATEGORY_ROW);
                        self.knowledge.category = row.and_then(|r| self.base.categories.get(r)).map(|c| c.id);
                    }
                    "header" => {
                        // one step back: the article to its list, the list to the categories
                        if self.knowledge.article.is_some() {
                            self.knowledge.article = None;
                        } else {
                            self.knowledge.category = None;
                            self.knowledge.query.clear();
                        }
                    }
                    "articles" | "search_list" => {
                        let row = Self::row_in(&place, key, y, ARTICLE_ROW);
                        let listed = self.listed_articles();
                        self.knowledge.article = row.and_then(|r| listed.get(r)).copied();
                    }
                    _ => {}
                }
            }
            Screen::Tips => match key {
                "close" | "close2" => self.close(screen),
                "next" => self.tip = (self.tip + 1) % self.tips().len().max(1),
                "previous" => self.tip = (self.tip + self.tips().len().max(1) - 1) % self.tips().len().max(1),
                "on_start" => self.tips_on_start = !self.tips_on_start,
                _ => {}
            },
            Screen::FloatingTips => match key {
                "close" => self.close(screen),
                "learn" | "learn_label" => {
                    self.close(screen);
                    self.open(Screen::Knowledge);
                }
                _ => {}
            },
            Screen::Temporis => match key {
                "close" => self.close(screen),
                k => {
                    if let Some(tab) = TemporisTab::of(k) {
                        self.temporis = tab;
                    }
                }
            },
            Screen::Tutorial | Screen::Cinematic => {
                if key == "cancel" {
                    self.close(screen);
                }
            }
            Screen::Book | Screen::Parchment | Screen::SignLeft | Screen::SignRight => {
                let pages = self.document.as_ref().map_or(0, |(_, d)| d.pages.len());
                // the numbers of the pages sit over the turning buttons: a click on one is the button's
                let key = match key {
                    "left_number" | "left_page" => "previous",
                    "right_number" | "right_page" => "next",
                    k => k,
                };
                let sent = game.document.click(key, pages);
                if sent.is_some() {
                    game.document = extra_panels::Document::default();
                    self.close_screen(screen);
                }
                return sent.into_iter().collect();
            }
            Screen::Cards => {
                let Some(place) = place else { return Vec::new() };
                match key {
                    "close" => self.close(screen),
                    "grid" => {
                        let r = place.rect("grid").unwrap_or_default();
                        let columns = ((r.2 / 45.0) as usize).max(1);
                        let (col, row) = (((x - r.0) / 45.0) as usize, ((y - r.1) / 46.0) as usize);
                        self.cards.picked = Some(row * columns + col.min(columns - 1)).filter(|n| *n < CARD_CELLS);
                    }
                    "families" => {
                        let r = place.rect("families").unwrap_or_default();
                        self.cards.family = Some(((x - r.0) / 85.0) as usize).filter(|n| *n < FAMILY_CELLS);
                    }
                    _ => {}
                }
            }
            Screen::Recycler | Screen::Upgrader => match key {
                "close" => self.close(screen),
                "reset" | "ok" | "recycle" | "upgrade" => self.cards.picked = None,
                _ => {}
            },
            _ => {}
        }
        Vec::new()
    }
}

impl HelpUi {
    /// The top left corners of the slots of the banner (to place the pointer in tests and in the highlight).
    pub fn banner_slots(&self) -> &[(f32, f32)] {
        &self.banner.slots
    }
}

/// The face of a figure (`ilustracoes/faces/<gfx>`, frame 0 of its `raiz` animation) in the character's colors, centred on
/// `centre`, fitted inside the dark disk of the circle (the original masks a larger face to the disk; this keeps it whole). None without a face in the pack.
fn face_art(
    rec: &mut Resources,
    gfx: u32,
    colors: &[retro_protocol::ids::Color; 3],
    centre: (f32, f32),
    side: f32,
) -> Option<crate::scene::Piece> {
    let sheet = rec.sheet_at(&format!("ilustracoes/faces/{gfx}"))?;
    let anim = rec.sheet(sheet).animations.iter().position(|a| a.name == "raiz").unwrap_or(0);
    let mut p = rec.piece(sheet, anim, 0)?;
    let (w, h) = rec.art_size(sheet, anim)?;
    let z = p.zoom.max(1.0);
    let s = if w.max(h) > 0.0 && side > 0.0 { side * FACE_IN_CIRCLE / w.max(h) } else { 1.0 };
    p.scale = (s, s);
    p.x = centre.0 - w * s / 2.0 + p.anchor.0 / z * s;
    p.y = centre.1 - h * s / 2.0 + p.anchor.1 / z * s;
    p.colors = crate::scene::slot_colors(colors);
    Some(p)
}
