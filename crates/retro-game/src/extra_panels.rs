//! The last third of the screens (spec 16 §11): the ask and popup windows, the banner parts, the cards, the quest
//! rows, the knowledge base, Temporis, the tutorial and cinematic windows, the end of fight windows and the small
//! helpers. Here is the table of the templates of the pack these windows use (the remaining ones after
//! [`crate::window_panels`]), the controls each main window names, and the small models that bind them to what the
//! client already keeps (the guild and party invitations, the open document, the typed quantity, the knowledge search).
//! No pixels: the screen draws it. Which control is which was read from the names in the pack and is to be confirmed
//! by the author.

use crate::state::GameState;
use crate::texts;
use crate::window_panels::Screen;
use retro_protocol::ClientMessage as C;
use retro_protocol::ServerMessage as S;

/// The ask windows and their contents.
pub const ASK: [&str; 26] = [
    "UI_AskAlertServer",
    "UI_AskAlertServerContent",
    "UI_AskCancel",
    "UI_AskCancelContent",
    "UI_AskChooseNickName",
    "UI_AskChooseNickNameContent",
    "UI_AskCustomShortcut",
    "UI_AskCustomShortcutContent",
    "UI_AskGameBegin",
    "UI_AskGameBegin_TripleFramerate",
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
];

/// The quantity and hexadecimal popups.
pub const POPUP: [&str; 7] = [
    "UI_PopupHexa",
    "UI_PopupHexaContent",
    "UI_PopupQuantity",
    "UI_PopupQuantityOk",
    "UI_PopupQuantityWithDescription",
    "UI_PopupQuantityWithDescriptionContent",
    "UI_PopupQuatityContent",
];

/// The parts of the bottom banner.
pub const BANNER: [&str; 20] = [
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
];

/// The card collection, recycler and upgrader.
pub const CARDS: [&str; 8] = [
    "UI_CardGridBackground",
    "UI_CardGridHighlight",
    "UI_CardsCollection",
    "UI_CardsCollectionContainerBackground",
    "UI_CardsCollectionContainerHighlight",
    "UI_CardsRecycler",
    "UI_CardsUpgrader",
    "UI_CardsUpgrader_TripleFramerate",
];

/// The quest rows, bubble and reward symbols.
pub const QUESTS: [&str; 8] = [
    "UI_QuestKamaSymbol",
    "UI_QuestXP",
    "UI_QuestsAccount",
    "UI_QuestsBubble",
    "UI_QuestsObjectivetItem",
    "UI_QuestsRepeatable",
    "UI_QuestsStepItem",
    "UI_QuestsStepRewardItem",
];

/// The knowledge base, help and tips.
pub const HELP: [&str; 7] = [
    "Help",
    "HelpWithBack",
    "UI_FloatingTips",
    "UI_KnownledgeBase",
    "UI_KnownledgeBaseCategory",
    "UI_KnownledgeBaseItem",
    "UI_Tips",
];

/// Temporis, tutorial, cinematic, documents, NPC dialog and rewards.
pub const STORY: [&str; 11] = [
    "UI_ChooseFeed",
    "UI_ChooseReward",
    "UI_ChooseReward_TripleFramerate",
    "UI_Cinematic",
    "UI_DocumentBook",
    "UI_DocumentParchment",
    "UI_DocumentRoadSignLeft",
    "UI_DocumentRoadSignRight",
    "UI_NpcDialog",
    "UI_Temporis",
    "UI_Tutorial",
];

/// The end of fight windows.
pub const RESULTS: [&str; 12] = [
    "UI_GameOver",
    "UI_GameResult",
    "UI_GameResultLight",
    "UI_GameResultPlayer",
    "UI_GameResultPlayerLight",
    "UI_GameResultPlayerLightPVP",
    "UI_GameResultPlayerPVP",
    "UI_GameResultSeparator",
    "UI_GameResultTeam",
    "UI_GameResultTeamLight",
    "UI_GameResultTeamLightPVP",
    "UI_GameResultTeamPVP",
];

/// The spell, buff, rank and player information parts.
pub const SPELLS: [&str; 26] = [
    "ClassInfosViewerSpellContainerHighlight",
    "RankViewerPvpActive",
    "RankViewerPvpInactive",
    "SpellBoostViewer",
    "SpellFullInfosViewer",
    "SpellFullInfosViewerItem",
    "SpellInfosViewer",
    "StarBorder",
    "StarSymbol",
    "StarsDisplayer",
    "UI_Buff",
    "UI_BuffHighlight",
    "UI_BuffInfos",
    "UI_PlayerInfos",
    "UI_PlayerInfosEffectsItem",
    "UI_SpellForget",
    "UI_SpellForgetItem",
    "UI_SpellInfos",
    "UI_SpellViewerOnCreate",
    "UI_SpellsBoostContainerBackground",
    "UI_SpellsBoostContainerBorder",
    "UI_SpellsBoostContainerHighLight",
    "UI_SpellsContainerBackground",
    "UI_SpellsContainerBorder",
    "UI_SpellsContainerHighLight",
    "UI_TitleDisplayer",
];

/// The login, server and waiting parts.
pub const LOGIN: [&str; 22] = [
    "ChooseCharacterSpriteSelect",
    "ChooseServerListItem",
    "DeathCounter",
    "UI_AutomaticServer",
    "UI_AutomaticServer_TripleFramerate",
    "UI_CharactersMigration",
    "UI_CharactersMigrationItem",
    "UI_FriendsDisconnectedItem",
    "UI_JoinFriend",
    "UI_JoinFriend_TripleFramerate",
    "UI_LoginAdvencedBack",
    "UI_LoginAlertIcon",
    "UI_LoginNewsItem",
    "UI_Login_TripleFramerate",
    "UI_Login_flagsMask",
    "UI_Register",
    "UI_ServerInformations",
    "UI_ServerList",
    "UI_ServersManagerRetry",
    "UI_Waiting",
    "UI_WaitingMessage",
    "UI_Waiting_TripleFramerate",
];

/// Small helpers: indicators, zoom, debug, party rows and the rest.
pub const MISC: [&str; 35] = [
    "Bonhomme",
    "ColorSelector",
    "DefaultCellRenderer",
    "DirectionChooserArrows",
    "DirectionChooserShadow",
    "Locate",
    "MountViewer",
    "SpriteViewer",
    "UI_CenterInfo",
    "UI_CenterText",
    "UI_ChallengeMenu",
    "UI_Debug",
    "UI_DirectionChooser",
    "UI_Dragger",
    "UI_EditPlayer",
    "UI_HistoryViewerOnCreate",
    "UI_Indicator",
    "UI_IndicatorArrow",
    "UI_IndicatorArrow_TripleFramerate",
    "UI_IndicatorLight",
    "UI_InventoryContainerBackground",
    "UI_MakeReport",
    "UI_MapExplorerFlag",
    "UI_MapExplorerRectangle",
    "UI_MapExplorerSelectRectangle",
    "UI_MapInfos",
    "UI_Misc",
    "UI_MonsterAndLookSelector",
    "UI_MovableContainerBar",
    "UI_PartyItem",
    "UI_PartyItemInfo",
    "UI_StringCourse",
    "UI_StringCourse_TripleFramerate",
    "UI_Zoom",
    "pic_IN_MULTI",
];

/// The families of templates (the sum of their lengths is [`COUNT`]).
pub const FAMILIES: [(&str, &[&str]); 11] = [
    ("ask", &ASK),
    ("popup", &POPUP),
    ("banner", &BANNER),
    ("cards", &CARDS),
    ("quests", &QUESTS),
    ("help", &HELP),
    ("story", &STORY),
    ("results", &RESULTS),
    ("spells", &SPELLS),
    ("login", &LOGIN),
    ("misc", &MISC),
];

/// How many templates this module brings into use.
pub const COUNT: usize = 182;

/// Every template of the families, in order.
pub fn molds() -> impl Iterator<Item = &'static str> {
    FAMILIES.iter().flat_map(|(_, list)| list.iter().copied())
}

pub const ASK_YES_NO: Screen =
    Screen { mold: "UI_AskYesNoContent", controls: &[("yes", "_btnYes"), ("no", "_btnNo"), ("text", "_txtText")] };
pub const ASK_YES_NO_IGNORE: Screen = Screen {
    mold: "UI_AskYesNoIgnoreContent",
    controls: &[("yes", "_btnYes"), ("no", "_btnNo"), ("text", "_txtText")],
};
pub const ASK_OK: Screen = Screen { mold: "UI_AskOkContent", controls: &[("ok", "_btnOk"), ("text", "_txtText")] };
pub const ASK_CANCEL: Screen =
    Screen { mold: "UI_AskCancelContent", controls: &[("cancel", "_btnCancel"), ("text", "_txtText")] };
pub const ASK_MAIN_MENU: Screen = Screen {
    mold: "UI_AskMainMenuContent",
    controls: &[
        ("cancel", "_btnCancel"),
        ("disconnect", "_btnDisconnect"),
        ("change", "_btnChange"),
        ("quit", "_btnQuit"),
    ],
};
pub const ASK_PRIVATE_CHAT: Screen = Screen {
    mold: "UI_AskPrivateChatContent",
    controls: &[("send", "_btnSend"), ("add_friend", "_btnAddFriend"), ("cancel", "_btnCancel")],
};
pub const ASK_NICKNAME: Screen =
    Screen { mold: "UI_AskChooseNickNameContent", controls: &[("ok", "_btnOk"), ("cancel", "_btnCancel")] };
pub const ASK_SHORTCUT: Screen = Screen {
    mold: "UI_AskCustomShortcutContent",
    controls: &[("ok", "_btnOk"), ("cancel", "_btnCancel"), ("none", "_btnNone"), ("reset", "_btnReset")],
};
pub const ASK_ALERT: Screen = Screen {
    mold: "UI_AskAlertServerContent",
    controls: &[("text", "_txtText"), ("close", "_btnClose"), ("hide_next", "_btnHideNext")],
};
pub const POPUP_QUANTITY: Screen =
    Screen { mold: "UI_PopupQuatityContent", controls: &[("min", "_btnMin"), ("ok", "_btnOk"), ("max", "_btnMax")] };
pub const POPUP_QUANTITY_TEXT: Screen = Screen {
    mold: "UI_PopupQuantityWithDescriptionContent",
    controls: &[("min", "_btnMin"), ("ok", "_btnOk"), ("max", "_btnMax")],
};
pub const POPUP_HEXA: Screen = Screen { mold: "UI_PopupHexaContent", controls: &[("ok", "_btnOk")] };
pub const KNOWLEDGE_BASE: Screen = Screen {
    mold: "UI_KnownledgeBase",
    controls: &[
        ("close", "_btnClose"),
        ("categories", "_lstCategories"),
        ("articles", "_lstArticles"),
        ("search_box", "_tiSearch"),
        ("search_list", "_lstSearch"),
        ("minimize", "_btnMinimize"),
        ("maximize", "_btnMaximize"),
    ],
};
pub const TEMPORIS: Screen = Screen {
    mold: "UI_Temporis",
    controls: &[
        ("tab_general", "_btnTabGeneral"),
        ("tab_drop", "_btnTabDrop"),
        ("tab_challenge", "_btnTabChallenge"),
        ("tab_dofus", "_btnTabDofus"),
        ("close", "_btnClose"),
        ("tempotons", "_lblTempotons"),
    ],
};
pub const TUTORIAL: Screen = Screen { mold: "UI_Tutorial", controls: &[("cancel", "_btnCancel")] };
pub const CINEMATIC: Screen = Screen { mold: "UI_Cinematic", controls: &[("cancel", "_btnCancel")] };
pub const CHOOSE_REWARD: Screen =
    Screen { mold: "UI_ChooseReward", controls: &[("validate", "_btnValidate"), ("hide", "_btnHide")] };
pub const CHOOSE_FEED: Screen =
    Screen { mold: "UI_ChooseFeed", controls: &[("grid", "_cgGrid"), ("close", "_btnClose")] };
pub const DOCUMENT_BOOK: Screen = Screen {
    mold: "UI_DocumentBook",
    controls: &[("next", "_btnNext"), ("previous", "_btnPrevious"), ("close", "_btnClose")],
};
pub const SPELL_FORGET: Screen = Screen {
    mold: "UI_SpellForget",
    controls: &[("validate", "_btnValidate"), ("cancel", "_btnCancel"), ("close", "_btnClose")],
};
pub const GAME_RESULT: Screen =
    Screen { mold: "UI_GameResult", controls: &[("close", "_btnClose"), ("minimize", "_btnMinimize")] };
pub const CARDS_SCREEN: Screen = Screen {
    mold: "UI_CardsCollection",
    controls: &[
        ("grid", "_cgCardsGrid"),
        ("families", "_cgFamiliesGrid"),
        ("search", "_btnSearch"),
        ("close", "_btnCloseBook"),
    ],
};
pub const NPC_DIALOG: Screen = Screen { mold: "UI_NpcDialog", controls: &[("artwork", "_ldrArtwork")] };

/// The main windows of this module, to check their controls against the pack.
pub const SCREENS: [Screen; 23] = [
    ASK_YES_NO,
    ASK_YES_NO_IGNORE,
    ASK_OK,
    ASK_CANCEL,
    ASK_MAIN_MENU,
    ASK_PRIVATE_CHAT,
    ASK_NICKNAME,
    ASK_SHORTCUT,
    ASK_ALERT,
    POPUP_QUANTITY,
    POPUP_QUANTITY_TEXT,
    POPUP_HEXA,
    KNOWLEDGE_BASE,
    TEMPORIS,
    TUTORIAL,
    CINEMATIC,
    CHOOSE_REWARD,
    CHOOSE_FEED,
    DOCUMENT_BOOK,
    SPELL_FORGET,
    GAME_RESULT,
    CARDS_SCREEN,
    NPC_DIALOG,
];

// ---------------------------------------------------------------- ask windows

/// An open question to the player: what the text says and what each answer sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub text: String,
    pub yes: C,
    pub no: C,
    /// The invitation is mine and the other has not answered: the box has only a cancel button (`yes` sends it).
    pub waiting: bool,
}

impl Ask {
    /// The click of a button of [`ASK_YES_NO`] (`yes`, `no`); the message it sends.
    pub fn click(&self, control: &str) -> Option<C> {
        match control {
            "yes" => Some(self.yes.clone()),
            "no" => Some(self.no.clone()),
            _ => None,
        }
    }
}

/// The question open now, from the invitations the client keeps: the guild one first, then the group one.
pub fn ask_from(game: &GameState) -> Option<Ask> {
    if let Some(i) = &game.guild_invite {
        return Some(Ask {
            text: texts::guild_invited(&i.name, &i.guild),
            yes: C::GuildAnswer { accept: true, inviter: i.inviter },
            no: C::GuildAnswer { accept: false, inviter: i.inviter },
            waiting: false,
        });
    }
    let (from, to) = game.party_invite.as_ref()?;
    if game.own_actor().is_some_and(|a| a.name == *from) {
        return Some(Ask { text: texts::party_waiting(to), yes: C::PartyRefuse, no: C::PartyRefuse, waiting: true });
    }
    Some(Ask { text: texts::party_invited(from), yes: C::PartyAccept, no: C::PartyRefuse, waiting: false })
}

// ---------------------------------------------------------------- quantity popup

/// The quantity popup: the typed number held between the bounds the window was opened with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quantity {
    pub min: u32,
    pub max: u32,
    pub value: u32,
}

impl Quantity {
    pub fn new(min: u32, max: u32) -> Self {
        let max = max.max(min);
        Quantity { min, max, value: min }
    }

    /// Keeps what was typed: only digits count, an empty field is the minimum, and the number is held in the bounds.
    pub fn type_text(&mut self, typed: &str) {
        let digits: String = typed.chars().filter(char::is_ascii_digit).collect();
        let n = digits.parse::<u64>().unwrap_or(0).min(u64::from(u32::MAX)) as u32;
        self.value = n.clamp(self.min, self.max);
    }

    /// The click of `min`, `max` or `ok`; true when the click confirms the value.
    pub fn click(&mut self, control: &str) -> bool {
        match control {
            "min" => self.value = self.min,
            "max" => self.value = self.max,
            "ok" => return true,
            _ => {}
        }
        false
    }
}

// ---------------------------------------------------------------- knowledge base

/// The articles whose title holds the search words (all of them, ignoring case); an empty search lists all.
pub fn search_articles<'a>(titles: &'a [String], query: &str) -> Vec<&'a String> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    titles
        .iter()
        .filter(|t| {
            let t = t.to_lowercase();
            words.iter().all(|w| t.contains(w.as_str()))
        })
        .collect()
}

// ---------------------------------------------------------------- Temporis

/// The tabs of the Temporis window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemporisTab {
    #[default]
    General,
    Drop,
    Challenge,
    Dofus,
}

impl TemporisTab {
    /// The tab a control of [`TEMPORIS`] opens.
    pub fn of(control: &str) -> Option<Self> {
        Some(match control {
            "tab_general" => Self::General,
            "tab_drop" => Self::Drop,
            "tab_challenge" => Self::Challenge,
            "tab_dofus" => Self::Dofus,
            _ => return None,
        })
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::General => texts::TEMPORIS_GENERAL,
            Self::Drop => texts::TEMPORIS_DROP,
            Self::Challenge => texts::TEMPORIS_CHALLENGE,
            Self::Dofus => texts::TEMPORIS_DOFUS,
        }
    }
}

// ---------------------------------------------------------------- documents

/// The document (a sign or a book) the server opened (`dCK`, `dV`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    pub open: bool,
    pub id: u32,
    pub date: String,
    /// The page shown (books).
    pub page: usize,
}

impl Document {
    /// Keeps what a message says; true when it was about the document.
    pub fn apply(&mut self, message: &S) -> bool {
        match message {
            S::DocumentOpen { id, date } => *self = Document { open: true, id: *id, date: date.clone(), page: 0 },
            S::DocumentClosed => *self = Document::default(),
            _ => return false,
        }
        true
    }

    /// The click of a control of [`DOCUMENT_BOOK`] on a document of `pages` pages; the close sends the message.
    pub fn click(&mut self, control: &str, pages: usize) -> Option<C> {
        match control {
            "next" if self.page + 1 < pages => self.page += 1,
            "previous" => self.page = self.page.saturating_sub(1),
            "close" => return Some(C::DocumentClose),
            _ => {}
        }
        None
    }
}

// ---------------------------------------------------------------- banner

/// The window each icon of the banner opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerTarget {
    Inventory,
    Spells,
    Stats,
    Quests,
    Map,
    Friends,
    Guild,
    Mount,
    Pvp,
    Temporis,
}

/// The icon (template of [`BANNER`]) and the window it opens.
pub const BANNER_ICONS: [(&str, BannerTarget); 10] = [
    ("UI_BannerInventoryIcon", BannerTarget::Inventory),
    ("UI_BannerSpellIcon", BannerTarget::Spells),
    ("UI_BannerStatsIcon", BannerTarget::Stats),
    ("UI_BannerBookIcon", BannerTarget::Quests),
    ("UI_BannerMapIcon", BannerTarget::Map),
    ("UI_BannerFriendsIcon", BannerTarget::Friends),
    ("UI_BannerGuildIcon", BannerTarget::Guild),
    ("UI_BannerMountIcon", BannerTarget::Mount),
    ("UI_BannerPvpIcon", BannerTarget::Pvp),
    ("UI_BannerTemporisIcon", BannerTarget::Temporis),
];

/// The window an icon opens.
pub fn banner_target(icon: &str) -> Option<BannerTarget> {
    BANNER_ICONS.iter().find(|(m, _)| *m == icon).map(|(_, t)| *t)
}

/// Keeps in the game state what these windows show; true when the message was about them.
pub fn apply(game: &mut GameState, message: &S) -> bool {
    game.document.apply(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::MapActor;
    use retro_protocol::ids::{CellId, Color, SpriteId};
    use retro_protocol::map::Actor;

    /// The invitation I sent waits for the answer in a box with only the cancel button, not in the reserve panel.
    #[test]
    fn my_own_invitation_is_a_waiting_box_that_cancels() {
        let mut g = GameState::new(1);
        let me = Actor::character(1, "ana", 1, 0, CellId(200), 1, SpriteId(10), [Color(None); 3], &[]);
        g.actors.insert(1, MapActor::from_protocol(&me, 0).unwrap());
        g.me = Some(1);
        g.party_invite = Some(("ana".into(), "bia".into()));
        let a = ask_from(&g).unwrap();
        assert!(a.waiting);
        assert_eq!(a.text, texts::party_waiting("bia"));
        assert_eq!(a.click("yes"), Some(C::PartyRefuse));
        // an invitation someone else sent is still the question with two answers
        g.party_invite = Some(("bia".into(), "ana".into()));
        let b = ask_from(&g).unwrap();
        assert!(!b.waiting);
        assert_eq!(b.click("yes"), Some(C::PartyAccept));
    }
}
