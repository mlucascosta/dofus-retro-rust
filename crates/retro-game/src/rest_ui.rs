//! The rest of the molds of the pack in the [`crate::ui::Ui`] (C18, spec 16 §15): the login parts (the server list and
//! its details, the automatic server, the friend to join, the migration, the waiting messages, the gifts), the item
//! tools (the skin, the selector, the summoner, the utility, the mimibiote, the feeding, the reward), the spell and
//! buff cards, the fight tools (the challenge menu, the buffs, the effects of a player), the small HUD parts (the
//! centre texts, the title, the course, the map infos, the zoom, the indicators, the direction chooser, the debug
//! console), the editing and report windows and the NPC dialog frame. Each one is drawn by [`template::draw`] from its
//! mold (and the part molds of it), its text comes from the state the client keeps (the lists of the login, the bag,
//! the learned spells, the effects of the fight, the gifts, the friends, the map) and a click goes back to the state
//! of the screen and turns into a request. Pure data and draw list: no pixel logic, no window.
//!
//! Which control is which was read from the names in the pack and is **to be confirmed** by the author. The variants
//! of the pack made for the triple framerate are drawn in place of the plain ones when [`RestUi::triple`] is on.

use crate::items_ui::{centred, part, Place, Spec};
use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Scene};
use crate::state::GameState;
use crate::template::{self, Cell, Fill, Fills};
use crate::texts;
use retro_protocol::server::{CharacterSummary, ServerStatus};
use retro_protocol::{ClientMessage as C, ServerMessage as S};

/// Depth of the screens of this module (above the end of the fight of [`crate::result_ui`]).
const DEPTH: i64 = 400;

/// How many rows the lists of this module hold at most (a row is 20 high).
const ROW: f32 = 20.0;
const GRID_ROW: f32 = 25.0;

/// How many buffs the bar shows.
const BUFF_SLOTS: usize = 17;

/// How many slots of the class preview are inside its frame.
const CLASS_SLOTS: usize = 3;

/// Every template this module calls by name (the screens, their variants and their part molds), checked against the
/// pack by `tests/rest_ui.rs`.
pub const MOLDS: [&str; 96] = [
    "UI_Register",
    "UI_ServerList",
    "ChooseServerListItem",
    "UI_ServerInformations",
    "UI_AutomaticServer",
    "UI_AutomaticServer_TripleFramerate",
    "UI_JoinFriend",
    "UI_JoinFriend_TripleFramerate",
    "UI_FriendsDisconnectedItem",
    "UI_CharactersMigration",
    "UI_CharactersMigrationItem",
    "UI_Waiting",
    "UI_Waiting_TripleFramerate",
    "UI_WaitingMessage",
    "UI_ServersManagerRetry",
    "UI_Gifts",
    "UI_GiftsSprite",
    "ChooseCharacterSpriteSelect",
    "DeathCounter",
    "UI_Login_TripleFramerate",
    "UI_LoginAdvencedBack",
    "UI_LoginAlertIcon",
    "UI_LoginNewsItem",
    "UI_Login_flagsMask",
    "UI_AskGameBegin_TripleFramerate",
    "UI_ChooseItemSkin",
    "ChooseItemSkin",
    "UI_ItemSelector",
    "UI_ItemSummoner",
    "UI_ItemUtility",
    "UI_MakeMimibiote",
    "UI_Inventory_TripleFramerate",
    "LivingItemsViewer",
    "UI_InventoryMountIcon",
    "UI_InventoryContainerBackground",
    "UI_StatsJobContainerBackground",
    "UI_StatsJobContainerBackground2",
    "UI_StatsJobContainerHighlight",
    "UI_ChooseFeed",
    "UI_ChooseReward",
    "UI_ChooseReward_TripleFramerate",
    "UI_QuestsStepRewardItem",
    "UI_CardsUpgrader_TripleFramerate",
    "UI_BigStoreBuy_TripleFramerate",
    "UI_PayZoneIcon_TripleFramerate",
    "UI_SpellInfos",
    "SpellFullInfosViewer",
    "SpellFullInfosViewerItem",
    "SpellInfosViewer",
    "SpellBoostViewer",
    "UI_SpellsBoostContainerBackground",
    "UI_SpellsBoostContainerBorder",
    "UI_SpellsBoostContainerHighLight",
    "UI_SpellForget",
    "UI_SpellForgetItem",
    "UI_SpellViewerOnCreate",
    "UI_HistoryViewerOnCreate",
    "UI_SpellsContainerBackground",
    "UI_SpellsContainerBorder",
    "UI_SpellsContainerHighLight",
    "ClassInfosViewerSpellContainerHighlight",
    "UI_Buff",
    "UI_BuffHighlight",
    "UI_BuffInfos",
    "BuffViewer",
    "UI_PlayerInfos",
    "UI_PlayerInfosEffectsItem",
    "UI_TitleDisplayer",
    "UI_MovableContainerBar",
    "UI_Dragger",
    "UI_CenterInfo",
    "UI_CenterText",
    "UI_StringCourse",
    "UI_StringCourse_TripleFramerate",
    "UI_MapInfos",
    "Locate",
    "UI_ChallengeMenu",
    "UI_Debug",
    "UI_DirectionChooser",
    "DirectionChooserArrows",
    "DirectionChooserShadow",
    "Bonhomme",
    "UI_EditPlayer",
    "ColorSelector",
    "SpriteViewer",
    "UI_MakeReport",
    "UI_MonsterAndLookSelector",
    "UI_Zoom",
    "UI_Indicator",
    "UI_IndicatorArrow",
    "UI_IndicatorArrow_TripleFramerate",
    "UI_IndicatorLight",
    "UI_NpcDialog",
    "MountViewer",
    "UI_Misc",
    "DefaultCellRenderer",
];

/// The screens of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Register,
    ServerList,
    ServerInfo,
    AutoServer,
    JoinFriend,
    Migration,
    Waiting,
    Retry,
    Gifts,
    LoginTriple,
    GameBegin,
    SkinChoice,
    ItemSelector,
    ItemSummoner,
    ItemUtility,
    Mimibiote,
    InventoryTriple,
    Feed,
    Reward,
    UpgraderTriple,
    MarketTriple,
    PayZoneTriple,
    SpellInfos,
    SpellCard,
    BoostCard,
    SpellForget,
    ClassPreview,
    HistoryPreview,
    Buffs,
    BuffInfos,
    PlayerInfos,
    Title,
    CenterInfo,
    CenterText,
    Course,
    MapInfos,
    Challenge,
    Debug,
    Direction,
    EditPlayer,
    Report,
    Monster,
    Zoom,
    Indicator,
    NpcDialog,
    MountCard,
}

/// All the screens, in the order of their definitions.
pub const SCREENS: [Screen; 46] = [
    Screen::Register,
    Screen::ServerList,
    Screen::ServerInfo,
    Screen::AutoServer,
    Screen::JoinFriend,
    Screen::Migration,
    Screen::Waiting,
    Screen::Retry,
    Screen::Gifts,
    Screen::LoginTriple,
    Screen::GameBegin,
    Screen::SkinChoice,
    Screen::ItemSelector,
    Screen::ItemSummoner,
    Screen::ItemUtility,
    Screen::Mimibiote,
    Screen::InventoryTriple,
    Screen::Feed,
    Screen::Reward,
    Screen::UpgraderTriple,
    Screen::MarketTriple,
    Screen::PayZoneTriple,
    Screen::SpellInfos,
    Screen::SpellCard,
    Screen::BoostCard,
    Screen::SpellForget,
    Screen::ClassPreview,
    Screen::HistoryPreview,
    Screen::Buffs,
    Screen::BuffInfos,
    Screen::PlayerInfos,
    Screen::Title,
    Screen::CenterInfo,
    Screen::CenterText,
    Screen::Course,
    Screen::MapInfos,
    Screen::Challenge,
    Screen::Debug,
    Screen::Direction,
    Screen::EditPlayer,
    Screen::Report,
    Screen::Monster,
    Screen::Zoom,
    Screen::Indicator,
    Screen::NpcDialog,
    Screen::MountCard,
];

impl Screen {
    /// The name the fixed texts are filed under ([`texts::rest_label`]).
    pub fn name(self) -> &'static str {
        match self {
            Screen::Register => "Register",
            Screen::ServerList => "ServerList",
            Screen::ServerInfo => "ServerInfo",
            Screen::AutoServer => "AutoServer",
            Screen::JoinFriend => "JoinFriend",
            Screen::Migration => "Migration",
            Screen::Waiting => "Waiting",
            Screen::Retry => "Retry",
            Screen::Gifts => "Gifts",
            Screen::LoginTriple => "LoginTriple",
            Screen::GameBegin => "GameBegin",
            Screen::SkinChoice => "SkinChoice",
            Screen::ItemSelector => "ItemSelector",
            Screen::ItemSummoner => "ItemSummoner",
            Screen::ItemUtility => "ItemUtility",
            Screen::Mimibiote => "Mimibiote",
            Screen::InventoryTriple => "InventoryTriple",
            Screen::Feed => "Feed",
            Screen::Reward => "Reward",
            Screen::UpgraderTriple => "UpgraderTriple",
            Screen::MarketTriple => "MarketTriple",
            Screen::PayZoneTriple => "PayZoneTriple",
            Screen::SpellInfos => "SpellInfos",
            Screen::SpellCard => "SpellCard",
            Screen::BoostCard => "BoostCard",
            Screen::SpellForget => "SpellForget",
            Screen::ClassPreview => "ClassPreview",
            Screen::HistoryPreview => "HistoryPreview",
            Screen::Buffs => "Buffs",
            Screen::BuffInfos => "BuffInfos",
            Screen::PlayerInfos => "PlayerInfos",
            Screen::Title => "Title",
            Screen::CenterInfo => "CenterInfo",
            Screen::CenterText => "CenterText",
            Screen::Course => "Course",
            Screen::MapInfos => "MapInfos",
            Screen::Challenge => "Challenge",
            Screen::Debug => "Debug",
            Screen::Direction => "Direction",
            Screen::EditPlayer => "EditPlayer",
            Screen::Report => "Report",
            Screen::Monster => "Monster",
            Screen::Zoom => "Zoom",
            Screen::Indicator => "Indicator",
            Screen::NpcDialog => "NpcDialog",
            Screen::MountCard => "MountCard",
        }
    }

    /// The screens that follow the state of the game by themselves (they are not opened by the player).
    fn automatic(self) -> bool {
        matches!(self, Screen::MapInfos | Screen::Challenge | Screen::Buffs | Screen::NpcDialog)
    }

    /// The screens that take the keys while they are open (they hold a text field).
    fn typing(self) -> bool {
        matches!(
            self,
            Screen::ServerList
                | Screen::JoinFriend
                | Screen::ItemSelector
                | Screen::ItemSummoner
                | Screen::Debug
                | Screen::EditPlayer
                | Screen::Report
        )
    }
}

/// How a screen sits on the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frame {
    /// The mold carries absolute places (the screens of the original are made for the 742 by 556 display).
    Absolute,
    /// Centred on the display (the cards and the viewers, made to hang from another mold).
    Centred,
}

/// One screen: its mold (and the one of the triple framerate), its frame and its controls.
struct Def {
    screen: Screen,
    mold: &'static str,
    alt: Option<&'static str>,
    frame: Frame,
    parts: &'static [(&'static str, &'static str)],
}

const fn def(
    screen: Screen,
    mold: &'static str,
    alt: Option<&'static str>,
    frame: Frame,
    parts: &'static [(&'static str, &'static str)],
) -> Def {
    Def { screen, mold, alt, frame, parts }
}

const DEFS: [Def; 46] = [
    def(
        Screen::Register,
        "UI_Register",
        None,
        Frame::Absolute,
        &[("close", "_btnClose"), ("title", "@45"), ("terms", "@50"), ("accept_label", "@49"), ("user", "@48")],
    ),
    def(
        Screen::ServerList,
        "UI_ServerList",
        None,
        Frame::Absolute,
        &[
            ("search", "_btnSearch"),
            ("input", "_tiSearch"),
            ("grid", "@9"),
            ("back", "_btnClose"),
            ("ok", "@11"),
            ("note", "@12"),
            ("head1", "@6"),
            ("head2", "@8"),
        ],
    ),
    def(
        Screen::ServerInfo,
        "UI_ServerInformations",
        None,
        Frame::Absolute,
        &[("title", "@44"), ("subtitle", "@45"), ("name", "@57"), ("text", "@54"), ("state", "@46"), ("fill", "@47")],
    ),
    def(
        Screen::AutoServer,
        "UI_AutomaticServer",
        Some("UI_AutomaticServer_TripleFramerate"),
        Frame::Absolute,
        &[("title", "_lblTitle"), ("l1", "@380"), ("l2", "@381"), ("l3", "@382"), ("text", "@385")],
    ),
    def(
        Screen::JoinFriend,
        "UI_JoinFriend",
        Some("UI_JoinFriend_TripleFramerate"),
        Frame::Absolute,
        &[("title", "_lblTitle"), ("input", "_tiSearch"), ("l1", "@59"), ("l2", "@58"), ("l3", "@60")],
    ),
    def(
        Screen::Migration,
        "UI_CharactersMigration",
        None,
        Frame::Absolute,
        &[("skip", "_btnSkip"), ("grid", "@44"), ("text", "@45"), ("head", "@46"), ("l1", "@18"), ("l2", "@19")],
    ),
    def(Screen::Waiting, "UI_Waiting", Some("UI_Waiting_TripleFramerate"), Frame::Absolute, &[]),
    def(Screen::Retry, "UI_ServersManagerRetry", None, Frame::Absolute, &[("text", "@1"), ("shadow", "@2")]),
    def(
        Screen::Gifts,
        "UI_Gifts",
        None,
        Frame::Absolute,
        &[
            ("close", "_btnClose"),
            ("select", "_btnSelect"),
            ("title", "_lblTitle"),
            ("items", "_lblItems"),
            ("text", "@139"),
            ("head", "@111"),
            ("sub", "@141"),
            ("slot0", "_ccs0"),
            ("slot1", "_ccs1"),
            ("slot2", "_ccs2"),
            ("slot3", "_ccs3"),
            ("slot4", "_ccs4"),
        ],
    ),
    def(
        Screen::LoginTriple,
        "UI_Login_TripleFramerate",
        None,
        Frame::Absolute,
        &[("news", "_lstNews"), ("advanced", "@11"), ("alert", "_btnShowLastAlert")],
    ),
    def(
        Screen::GameBegin,
        "UI_AskGameBegin_TripleFramerate",
        None,
        Frame::Absolute,
        &[("ok", "_btnOk"), ("title", "_lblTitle"), ("l1", "@5"), ("l2", "@6"), ("l3", "@7")],
    ),
    def(
        Screen::SkinChoice,
        "UI_ChooseItemSkin",
        None,
        Frame::Absolute,
        &[("close", "_btnClose"), ("ok", "@5"), ("grid", "@3/_cgGrid")],
    ),
    def(
        Screen::ItemSelector,
        "UI_ItemSelector",
        None,
        Frame::Absolute,
        &[
            ("close", "_btnClose"),
            ("select", "_btnSelect"),
            ("cancel", "_btnCancel"),
            ("list", "@10"),
            ("input", "_tiSearch"),
            ("l1", "@14"),
            ("l2", "@11"),
        ],
    ),
    def(
        Screen::ItemSummoner,
        "UI_ItemSummoner",
        None,
        Frame::Absolute,
        &[
            ("close", "_btnClose"),
            ("select", "_btnSelect"),
            ("cancel", "_btnCancel"),
            ("list", "@11"),
            ("input", "_tiSearch"),
            ("l1", "@15"),
            ("l2", "@12"),
            ("grid", "_cgGrid"),
        ],
    ),
    def(
        Screen::ItemUtility,
        "UI_ItemUtility",
        None,
        Frame::Absolute,
        &[("close", "_btnClose"), ("list", "@10"), ("sources", "@13"), ("l1", "@8"), ("l2", "@12"), ("l3", "@14")],
    ),
    def(
        Screen::Mimibiote,
        "UI_MakeMimibiote",
        None,
        Frame::Absolute,
        &[
            ("close", "_btnClose"),
            ("validate", "_btnValidate"),
            ("keep", "_cgItemToAttach"),
            ("eat", "_cgItemToEat"),
            ("text", "@40"),
        ],
    ),
    def(
        Screen::InventoryTriple,
        "UI_Inventory_TripleFramerate",
        None,
        Frame::Absolute,
        &[("close", "_btnClose"), ("living", "@31"), ("kamas", "@70"), ("mount", "_ctr8")],
    ),
    def(
        Screen::Feed,
        "UI_ChooseFeed",
        None,
        Frame::Absolute,
        &[("close", "_btnClose"), ("feed", "@10"), ("text", "@8"), ("grid", "_cgGrid")],
    ),
    def(
        Screen::Reward,
        "UI_ChooseReward",
        Some("UI_ChooseReward_TripleFramerate"),
        Frame::Absolute,
        &[
            ("validate", "_btnValidate"),
            ("hide", "_btnHide"),
            ("tonic0", "_lblTonic0"),
            ("tonic1", "_lblTonic1"),
            ("tonic2", "_lblTonic2"),
            ("slot0", "_ctr0"),
            ("slot1", "_ctr1"),
            ("slot2", "_ctr2"),
            ("l1", "@7"),
            ("l2", "@10"),
        ],
    ),
    def(Screen::UpgraderTriple, "UI_CardsUpgrader_TripleFramerate", None, Frame::Absolute, &[("upgrade", "Button#0")]),
    def(Screen::MarketTriple, "UI_BigStoreBuy_TripleFramerate", None, Frame::Absolute, &[("close", "_btnClose")]),
    def(Screen::PayZoneTriple, "UI_PayZoneIcon_TripleFramerate", None, Frame::Absolute, &[]),
    def(
        Screen::SpellInfos,
        "UI_SpellInfos",
        None,
        Frame::Absolute,
        &[
            ("name", "_sfivSpellFullInfosViewer/@14"),
            ("kind", "_sfivSpellFullInfosViewer/@15"),
            ("text", "_sfivSpellFullInfosViewer/@17"),
            ("list", "_sfivSpellFullInfosViewer/@21"),
            ("tab_normal", "_sfivSpellFullInfosViewer/_btnTabNormal"),
            ("tab_crit", "_sfivSpellFullInfosViewer/_btnTabCritical"),
            ("ap", "_sfivSpellFullInfosViewer/@18"),
            ("range", "_sfivSpellFullInfosViewer/@19"),
        ],
    ),
    def(
        Screen::SpellCard,
        "SpellInfosViewer",
        None,
        Frame::Centred,
        &[("name", "@6"), ("kind", "@7"), ("text", "@9"), ("ap", "@11"), ("range", "@12")],
    ),
    def(
        Screen::BoostCard,
        "SpellBoostViewer",
        None,
        Frame::Centred,
        &[("name", "@6"), ("kind", "@7"), ("text", "@8"), ("icon", "_ldrIcon")],
    ),
    def(
        Screen::SpellForget,
        "UI_SpellForget",
        None,
        Frame::Absolute,
        &[
            ("close", "_btnClose"),
            ("validate", "_btnValidate"),
            ("cancel", "_btnCancel"),
            ("list", "@8"),
            ("head", "@9"),
            ("head2", "@10"),
        ],
    ),
    def(
        Screen::ClassPreview,
        "UI_SpellViewerOnCreate",
        None,
        Frame::Absolute,
        &[
            ("close", "_btnClose"),
            ("name", "@14"),
            ("l2", "@15"),
            ("slot0", "_ctr0"),
            ("slot1", "_ctr1"),
            ("slot2", "_ctr2"),
        ],
    ),
    def(
        Screen::HistoryPreview,
        "UI_HistoryViewerOnCreate",
        None,
        Frame::Absolute,
        &[("close", "_btnClose"), ("name", "@7"), ("l2", "@8"), ("text", "@10")],
    ),
    def(
        Screen::Buffs,
        "UI_Buff",
        None,
        Frame::Absolute,
        &[
            ("slot0", "_ctr20"),
            ("slot1", "_ctr21"),
            ("slot2", "_ctr22"),
            ("slot3", "_ctr23"),
            ("slot4", "_ctr24"),
            ("slot5", "_ctr25"),
            ("slot6", "_ctr26"),
            ("slot7", "_ctr27"),
            ("slot8", "_ctr74"),
            ("slot9", "_ctr73"),
            ("slot10", "_ctr72"),
            ("slot11", "_ctr71"),
            ("slot12", "_ctr70"),
            ("slot13", "_ctr69"),
            ("slot14", "_ctr68"),
            ("slot15", "_ctr67"),
            ("slot16", "_ctr66"),
        ],
    ),
    def(
        Screen::BuffInfos,
        "UI_BuffInfos",
        None,
        Frame::Absolute,
        &[("close", "_btnClose"), ("close2", "_btnClose2"), ("name", "@2/@5"), ("text", "@2/@4"), ("list", "@2/@6")],
    ),
    def(
        Screen::PlayerInfos,
        "UI_PlayerInfos",
        None,
        Frame::Absolute,
        &[("close", "_btnClose"), ("list", "@2"), ("window", "_winBackground")],
    ),
    def(Screen::Title, "UI_TitleDisplayer", None, Frame::Absolute, &[("title", "_txtTitle"), ("sub", "@2")]),
    def(Screen::CenterInfo, "UI_CenterInfo", None, Frame::Absolute, &[("text", "@3"), ("sub", "@4")]),
    def(
        Screen::CenterText,
        "UI_CenterText",
        None,
        Frame::Absolute,
        &[("t0", "@3"), ("t1", "@4"), ("t2", "@5"), ("t3", "_lblBlackBR"), ("t4", "@7")],
    ),
    def(
        Screen::Course,
        "UI_StringCourse",
        Some("UI_StringCourse_TripleFramerate"),
        Frame::Absolute,
        &[("title", "@4"), ("sub", "@5")],
    ),
    def(
        Screen::MapInfos,
        "UI_MapInfos",
        None,
        Frame::Absolute,
        &[("coords", "@1"), ("name", "@2"), ("shadow", "@3"), ("area", "@4")],
    ),
    def(Screen::Challenge, "UI_ChallengeMenu", None, Frame::Absolute, &[("ready", "_lblReady"), ("time", "@16")]),
    def(
        Screen::Debug,
        "UI_Debug",
        None,
        Frame::Absolute,
        &[("close", "_btnClose"), ("minimize", "_btnMinimize"), ("lines", "@3"), ("input", "@4"), ("title", "@6")],
    ),
    def(Screen::Direction, "UI_DirectionChooser", None, Frame::Absolute, &[("arrows", "@2")]),
    def(
        Screen::EditPlayer,
        "UI_EditPlayer",
        None,
        Frame::Absolute,
        &[
            ("close", "_btnClose"),
            ("validate", "_btnValidate"),
            ("cancel", "_btnCancel"),
            ("input", "_itCharacterName"),
            ("name", "@48"),
        ],
    ),
    def(
        Screen::Report,
        "UI_MakeReport",
        None,
        Frame::Absolute,
        &[
            ("close", "_btnClose"),
            ("hide", "_btnHide"),
            ("ok", "_btnOk"),
            ("cancel", "_btnCancel"),
            ("input", "@17"),
            ("title", "@12"),
        ],
    ),
    def(
        Screen::Monster,
        "UI_MonsterAndLookSelector",
        None,
        Frame::Absolute,
        &[
            ("close", "_btnClose"),
            ("select", "_btnSelect"),
            ("cancel", "_btnCancel"),
            ("input", "_tiSearch"),
            ("search", "_btnSearch"),
        ],
    ),
    def(Screen::Zoom, "UI_Zoom", None, Frame::Absolute, &[("slider", "@3"), ("cancel", "_btnCancel")]),
    def(Screen::Indicator, "UI_IndicatorArrow", Some("UI_IndicatorArrow_TripleFramerate"), Frame::Absolute, &[]),
    def(
        Screen::NpcDialog,
        "UI_NpcDialog",
        None,
        Frame::Absolute,
        &[("artwork", "_ldrArtwork"), ("window", "_winBackground"), ("window_up", "_winBackgroundUp")],
    ),
    def(
        Screen::MountCard,
        "MountViewer",
        None,
        Frame::Centred,
        &[("name", "@13"), ("level", "@11"), ("tab_general", "_btnTabGeneral"), ("tab_stats", "_btnTabStats")],
    ),
];

/// The lists the login screens read, handed by the [`crate::ui::Ui`] (the game state does not hold them).
#[derive(Debug, Clone, Copy, Default)]
pub struct Context<'a> {
    pub servers: &'a [ServerStatus],
    pub characters: &'a [CharacterSummary],
    pub queue: Option<(u32, u32)>,
}

/// The gifts of the account (`Ag`), as the server sent them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GiftsView {
    pub title: String,
    pub text: String,
    pub gifts: Vec<retro_protocol::server::GiftEntry>,
}

/// What a click on a part of an open screen is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Hit {
    Part(Screen, String),
    Inside(Screen),
}

/// The screens of this module, measured, with their state.
#[derive(Debug, Clone, Default)]
pub struct RestUi {
    /// Draw the variants made for the triple framerate where the pack has them.
    pub triple: bool,
    open: Vec<Screen>,
    places: Vec<(Place<Screen>, Option<Place<Screen>>)>,
    /// The row, the cell or the slot picked on the open screens.
    pub picked: usize,
    /// The text typed in the open field.
    pub typed: String,
    /// The tab of the spell card: the normal effects or the critical ones.
    pub critical: bool,
    /// The lines the centre screens show, the title and the course.
    pub messages: Vec<(Screen, String, String)>,
    /// The spell, the object (and its place on the character) and the two objects the tools work on.
    pub spell: Option<u32>,
    pub object: Option<(u32, i32)>,
    pub keep_eat: (Option<u32>, Option<u32>),
    /// The player the effects card is for, and the fighter whose buffs are open.
    pub fighter: Option<i64>,
    /// Where an indicator points, and the direction the chooser picked (0 to 7).
    pub indicator: Option<(f32, f32)>,
    pub direction: Option<u8>,
    /// The zoom of the map (1.0 to 3.0).
    pub zoom: f32,
    /// The gifts of the account.
    pub gifts: Option<GiftsView>,
    /// The lines of the console.
    pub console: Vec<String>,
}

impl RestUi {
    /// Measures the screens in the pack. A screen the pack lacks is just not drawn.
    pub fn from_pack(rec: &mut Resources) -> Self {
        let mut me = RestUi { zoom: 1.0, ..RestUi::default() };
        for d in &DEFS {
            let spec = |template: &'static str| Spec {
                screen: d.screen,
                template,
                parts: d.parts.iter().map(|(k, s)| part(k, s)).collect(),
                hidden: Vec::new(),
            };
            let origin = |rec: &mut Resources, mold: &'static str| match d.frame {
                Frame::Absolute => (0.0, 0.0),
                Frame::Centred => centred(rec, mold),
            };
            let o = origin(rec, d.mold);
            let Some(main) = Place::measure(rec, &spec(d.mold), o) else { continue };
            let alt = d.alt.and_then(|m| {
                let o = origin(rec, m);
                Place::measure(rec, &spec(m), o)
            });
            me.places.push((main, alt));
        }
        me
    }

    /// The place of a screen: the one of the triple framerate when it is on and the pack has it.
    pub fn place(&self, screen: Screen) -> Option<&Place<Screen>> {
        let (main, alt) = self.places.iter().find(|(p, _)| p.screen == screen)?;
        Some(if self.triple { alt.as_ref().unwrap_or(main) } else { main })
    }

    pub fn is_open(&self, screen: Screen) -> bool {
        self.open.contains(&screen)
    }

    pub fn any_open(&self) -> bool {
        self.open.iter().any(|s| !s.automatic())
    }

    /// The screens open, the bottom one first.
    pub fn screens(&self) -> &[Screen] {
        &self.open
    }

    /// Opens a screen on top (a screen the pack has no mold for does not open). What the screen asks the server comes
    /// back: the gifts of the account.
    pub fn open(&mut self, screen: Screen) -> Vec<C> {
        if self.place(screen).is_none() {
            return Vec::new();
        }
        self.open.retain(|s| *s != screen);
        self.open.push(screen);
        self.picked = 0;
        self.typed.clear();
        if screen == Screen::Gifts {
            return vec![C::Gifts("pt".to_owned())];
        }
        Vec::new()
    }

    pub fn close(&mut self, screen: Screen) {
        self.open.retain(|s| *s != screen);
    }

    pub fn toggle(&mut self, screen: Screen) -> Vec<C> {
        if self.is_open(screen) {
            self.close(screen);
            Vec::new()
        } else {
            self.open(screen)
        }
    }

    /// Shows a line in the centre of the display (and the line under it).
    pub fn show_info(&mut self, text: &str, sub: &str) {
        self.say(Screen::CenterInfo, text, sub);
    }

    fn say(&mut self, screen: Screen, text: &str, sub: &str) {
        self.messages.retain(|(s, ..)| *s != screen);
        self.messages.push((screen, text.to_owned(), sub.to_owned()));
        self.open(screen);
    }

    fn line(&self, screen: Screen) -> (String, String) {
        self.messages.iter().find(|(s, ..)| *s == screen).map(|(_, a, b)| (a.clone(), b.clone())).unwrap_or_default()
    }

    /// Shows a large text in the centre of the display (the shadowed one).
    pub fn show_text(&mut self, text: &str) {
        self.say(Screen::CenterText, text, "");
    }

    /// Shows the title of a place (and the line under it).
    pub fn show_title(&mut self, title: &str, sub: &str) {
        self.say(Screen::Title, title, sub);
    }

    /// Shows the course of a name (the area the character walked into) and its line.
    pub fn show_course(&mut self, title: &str, sub: &str) {
        self.say(Screen::Course, title, sub);
    }

    /// Opens the card of a spell.
    pub fn show_spell(&mut self, spell: u32) {
        self.spell = Some(spell);
        self.critical = false;
        self.open(Screen::SpellInfos);
    }

    /// Opens the window of the skins of an obvijevan (the object and its place on the character).
    pub fn choose_skin(&mut self, object: u32, position: i32) {
        self.object = Some((object, position));
        self.open(Screen::SkinChoice);
    }

    /// Opens the window that feeds an obvijevan.
    pub fn choose_feed(&mut self, object: u32, position: i32) {
        self.object = Some((object, position));
        self.open(Screen::Feed);
    }

    /// Points the indicator at a place of the display.
    pub fn point_at(&mut self, x: f32, y: f32) {
        self.indicator = Some((x, y));
        self.open(Screen::Indicator);
    }

    /// Follows the state of the game: the information of the map, the menu of the challenges in the placement, the
    /// buffs on the character and the frame of the dialog open and close with what they show.
    pub fn sync(&mut self, game: &GameState) {
        let placement = game.fight.as_ref().is_some_and(|f| f.phase == crate::fight::FightPhase::Placement);
        let buffs = game.fight.as_ref().is_some_and(|f| f.effects_on.iter().any(|(who, ..)| *who == f.me));
        let wants = [
            (Screen::MapInfos, game.map.is_some() && game.fight.is_none()),
            (Screen::Challenge, placement),
            (Screen::Buffs, buffs),
            (Screen::NpcDialog, game.dialog.is_some()),
        ];
        for (screen, on) in wants {
            if on && !self.is_open(screen) && self.place(screen).is_some() {
                self.open.push(screen);
            }
            if !on {
                self.close(screen);
            }
        }
    }

    /// The server messages that feed a screen of this module: the gifts of the account.
    pub fn message(&mut self, m: &S) {
        match m {
            S::Gifts { title, text, gifts, .. } => {
                self.gifts = Some(GiftsView { title: title.clone(), text: text.clone(), gifts: gifts.clone() });
            }
            S::GiftsDone => self.gifts = None,
            _ => {}
        }
    }

    // ------------------------------------------------------------ text

    pub fn wants_keys(&self) -> bool {
        self.open.last().is_some_and(|s| s.typing())
    }

    pub fn type_char(&mut self, c: char) {
        if !c.is_control() && self.typed.chars().count() < 60 {
            self.typed.push(c);
        }
    }

    pub fn backspace(&mut self) {
        self.typed.pop();
    }

    // ------------------------------------------------------------ content

    fn label(screen: Screen, key: &str) -> Fill {
        Fill::Text(texts::rest_label(screen.name(), key).to_owned())
    }

    fn set_labels(place: &Place<Screen>, f: &mut Fills, keys: &[&str]) {
        for k in keys {
            place.set(f, k, Self::label(place.screen, k));
        }
    }

    /// The names of the bag items, in the order of the bag grid, filtered by the typed text.
    fn bag_names(&self, rec: &Resources, game: &GameState, filter: bool) -> Vec<(u32, String)> {
        let query = self.typed.to_lowercase();
        crate::inventory_panel::bag_order(game)
            .into_iter()
            .map(|i| {
                let name =
                    rec.lang.items.items.get(&i.model).map_or_else(|| texts::item_model(i.model), |m| m.name.clone());
                (i.id, name)
            })
            .filter(|(_, n)| !filter || query.is_empty() || n.to_lowercase().contains(&query))
            .collect()
    }

    fn cells(names: &[(u32, String)], picked: usize) -> Vec<Cell> {
        names
            .iter()
            .enumerate()
            .map(|(i, (_, n))| Cell { pieces: Vec::new(), label: n.clone(), selected: i == picked })
            .collect()
    }

    fn fighter_lines(rec: &Resources, game: &GameState, fighter: i64) -> Vec<String> {
        let Some(f) = game.fight.as_ref() else { return Vec::new() };
        f.effects_on
            .iter()
            .filter(|(who, ..)| *who == fighter)
            .map(|(_, effect, fields)| {
                let template = rec.lang.effect_texts.get(effect).cloned().unwrap_or_default();
                let turns = fields.get(crate::fight::EFFECT_TURNS).and_then(|t| t.parse::<i64>().ok());
                texts::fighter_effect(&texts::effect_text(&template, *effect, fields), turns)
            })
            .collect()
    }

    /// The fills of a screen: the fixed texts, then what the state says.
    fn content(&self, rec: &Resources, game: &GameState, ctx: &Context, place: &Place<Screen>) -> Fills {
        let mut f = place.base_fills();
        let set = |f: &mut Fills, k: &str, t: String| place.set(f, k, Fill::Text(t));
        let screen = place.screen;
        match screen {
            Screen::Register => Self::set_labels(place, &mut f, &["title", "accept_label"]),
            Screen::ServerList => {
                Self::set_labels(place, &mut f, &["head1", "head2", "ok", "back"]);
                let query = self.typed.to_lowercase();
                let rows: Vec<Fills> = ctx
                    .servers
                    .iter()
                    .filter(|s| query.is_empty() || texts::server_label(s.id.0).to_lowercase().contains(&query))
                    .map(|s| {
                        let mut r = Fills::default();
                        r.set("@9", Fill::Text(texts::server_label(s.id.0)));
                        r.set("@10", Fill::Text(texts::server_completeness(s.completeness)));
                        r.set("@11", Fill::Text(texts::server_status_text(s.state).to_owned()));
                        r.set("@12", Fill::Text(String::new()));
                        r
                    })
                    .collect();
                place.set(&mut f, "grid", Fill::Rows(rows));
                set(&mut f, "input", self.typed.clone());
            }
            Screen::ServerInfo => {
                Self::set_labels(place, &mut f, &["title", "subtitle"]);
                if let Some(s) = ctx.servers.get(self.picked) {
                    set(&mut f, "name", texts::server_label(s.id.0));
                    set(&mut f, "state", texts::server_status_text(s.state).to_owned());
                    set(&mut f, "fill", texts::server_completeness(s.completeness));
                }
            }
            Screen::AutoServer => Self::set_labels(place, &mut f, &["title", "l1"]),
            Screen::JoinFriend => {
                Self::set_labels(place, &mut f, &["title", "l1"]);
                set(&mut f, "input", self.typed.clone());
            }
            Screen::Migration => {
                Self::set_labels(place, &mut f, &["head", "skip"]);
                let rows: Vec<Fills> = ctx
                    .characters
                    .iter()
                    .map(|c| {
                        let mut r = Fills::default();
                        r.set("@1", Fill::Text(texts::migration_row(&c.name)));
                        r.set("@3", Fill::Text(c.level.to_string()));
                        r
                    })
                    .collect();
                place.set(&mut f, "grid", Fill::Rows(rows));
            }
            Screen::Retry => {
                set(&mut f, "text", texts::rest_label("Retry", "text").to_owned());
                set(&mut f, "shadow", texts::rest_label("Retry", "text").to_owned());
            }
            Screen::Gifts => {
                Self::set_labels(place, &mut f, &["title", "items", "select", "close", "head"]);
                if let Some(g) = &self.gifts {
                    set(&mut f, "sub", g.title.clone());
                    set(&mut f, "text", g.text.clone());
                }
            }
            Screen::GameBegin => Self::set_labels(place, &mut f, &["title", "ok"]),
            Screen::SkinChoice => {
                Self::set_labels(place, &mut f, &["ok"]);
                let cells: Vec<Cell> = (1..=20)
                    .map(|n| Cell { pieces: Vec::new(), label: n.to_string(), selected: n == self.picked + 1 })
                    .collect();
                place.set(&mut f, "grid", Fill::Cells(cells));
            }
            Screen::ItemSelector | Screen::ItemSummoner => {
                Self::set_labels(place, &mut f, &["select", "cancel", "l1"]);
                let names = self.bag_names(rec, game, true);
                let lines = names.iter().map(|(_, n)| n.clone()).collect();
                place.set(&mut f, "list", Fill::Lines { lines, selected: Some(self.picked) });
                set(&mut f, "input", self.typed.clone());
            }
            Screen::ItemUtility => {
                Self::set_labels(place, &mut f, &["l1"]);
                let lines = self.bag_names(rec, game, false).into_iter().map(|(_, n)| n).collect();
                place.set(&mut f, "list", Fill::Lines { lines, selected: None });
            }
            Screen::Mimibiote => {
                Self::set_labels(place, &mut f, &["validate"]);
                let name = |id: Option<u32>| {
                    id.and_then(|i| game.items.get(&i))
                        .map(|i| {
                            rec.lang
                                .items
                                .items
                                .get(&i.model)
                                .map_or_else(|| texts::item_model(i.model), |m| m.name.clone())
                        })
                        .unwrap_or_default()
                };
                set(&mut f, "text", format!("{} / {}", name(self.keep_eat.0), name(self.keep_eat.1)));
            }
            Screen::InventoryTriple => {
                set(
                    &mut f,
                    "kamas",
                    game.stats.as_ref().map(|s| s.kamas().unwrap_or(0).to_string()).unwrap_or_default(),
                );
            }
            Screen::Feed => {
                Self::set_labels(place, &mut f, &["feed", "text"]);
                let names = self.bag_names(rec, game, false);
                place.set(&mut f, "grid", Fill::Cells(Self::cells(&names, self.picked)));
            }
            Screen::Reward => {
                Self::set_labels(place, &mut f, &["validate", "l1", "l2"]);
                for n in 0..3 {
                    place.set(
                        &mut f,
                        &format!("slot{n}"),
                        if n == self.picked { Fill::Selected } else { Fill::Released },
                    );
                }
            }
            Screen::UpgraderTriple => set(&mut f, "upgrade", texts::CARDS_UPGRADE.to_owned()),
            Screen::SpellInfos | Screen::SpellCard | Screen::BoostCard => {
                if let Some(s) = self.spell.and_then(|id| rec.lang.spells.get(&id)) {
                    let level = game.spells.iter().find(|l| l.id == s.id).map_or(1, |l| l.level);
                    set(&mut f, "name", s.name.clone());
                    set(&mut f, "kind", texts::spell_level_line(level));
                    set(&mut f, "text", s.description.clone());
                    if let Some(l) = s.level(level) {
                        set(&mut f, "ap", texts::spell_ap(l.ap_cost));
                        set(&mut f, "range", texts::spell_range(l.range_min, l.range_max));
                    }
                }
                if screen == Screen::SpellInfos {
                    Self::set_labels(place, &mut f, &["tab_normal", "tab_crit"]);
                    place.set(&mut f, "tab_normal", if self.critical { Fill::Released } else { Fill::Pressed });
                    place.set(&mut f, "tab_crit", if self.critical { Fill::Pressed } else { Fill::Released });
                }
            }
            Screen::SpellForget => {
                Self::set_labels(place, &mut f, &["validate", "cancel", "head", "head2"]);
                let rows: Vec<Fills> = game
                    .spells
                    .iter()
                    .map(|l| {
                        let mut r = Fills::default();
                        let name = rec.lang.spells.get(&l.id).map_or_else(|| l.id.to_string(), |s| s.name.clone());
                        r.set("@3", Fill::Text(name));
                        r.set("@4", Fill::Text(l.level.to_string()));
                        r
                    })
                    .collect();
                place.set(&mut f, "list", Fill::Rows(rows));
            }
            Screen::ClassPreview | Screen::HistoryPreview => {
                if let Some(b) = rec.lang.breeds.get(&(self.picked as u32 + 1)) {
                    set(&mut f, "name", b.long_name.clone());
                    set(&mut f, "l2", b.short_name.clone());
                    set(&mut f, "text", b.description.clone());
                }
            }
            Screen::BuffInfos => {
                Self::set_labels(place, &mut f, &["close2"]);
                if let Some(who) = self.fighter.or(game.fight.as_ref().map(|x| x.me)) {
                    let lines = Self::fighter_lines(rec, game, who);
                    set(&mut f, "name", lines.get(self.picked).cloned().unwrap_or_default());
                    place.set(&mut f, "list", Fill::Lines { lines, selected: Some(self.picked) });
                }
            }
            Screen::PlayerInfos => {
                let who = self.fighter.or(game.fight.as_ref().map(|x| x.me)).unwrap_or(0);
                let rows: Vec<Fills> = Self::fighter_lines(rec, game, who)
                    .into_iter()
                    .map(|line| {
                        let mut r = Fills::default();
                        r.set("@1", Fill::Text(line));
                        r
                    })
                    .collect();
                place.set(&mut f, "list", Fill::Rows(rows));
            }
            Screen::Title => {
                let (a, b) = self.line(screen);
                set(&mut f, "title", a);
                set(&mut f, "sub", b);
            }
            Screen::CenterInfo => {
                let (a, b) = self.line(screen);
                set(&mut f, "text", a);
                set(&mut f, "sub", b);
            }
            Screen::CenterText => {
                for n in 0..5 {
                    set(&mut f, &format!("t{n}"), self.line(screen).0);
                }
            }
            Screen::Course => {
                let (a, b) = self.line(screen);
                set(&mut f, "title", a);
                set(&mut f, "sub", b);
            }
            Screen::MapInfos => {
                if let Some(m) = game.map.as_ref() {
                    let (name, coords) = map_label(rec, m.id);
                    set(&mut f, "coords", coords.clone());
                    set(&mut f, "name", name.clone());
                    set(&mut f, "shadow", name);
                    set(&mut f, "area", coords);
                }
            }
            Screen::Challenge => {
                let ready = game.fight.as_ref().and_then(|x| x.my_fighter()).is_some_and(|x| x.ready);
                let key = if ready { "waiting" } else { "ready" };
                set(&mut f, "ready", texts::rest_label("Challenge", key).to_owned());
                let left =
                    game.fight.as_ref().and_then(|x| x.turn_ends_ms).map(|e| e.saturating_sub(game.now_ms) / 1000);
                set(&mut f, "time", left.map(texts::challenge_seconds).unwrap_or_default());
            }
            Screen::Debug => {
                Self::set_labels(place, &mut f, &["title"]);
                let mut lines = self.console.clone();
                lines.extend(game.infos.iter().cloned());
                place.set(&mut f, "lines", Fill::Lines { lines, selected: None });
                set(&mut f, "input", self.typed.clone());
            }
            Screen::EditPlayer => {
                Self::set_labels(place, &mut f, &["validate", "cancel", "name"]);
                set(&mut f, "input", self.typed.clone());
            }
            Screen::Report => {
                Self::set_labels(place, &mut f, &["ok", "cancel", "title"]);
                set(&mut f, "input", self.typed.clone());
            }
            Screen::Monster => {
                Self::set_labels(place, &mut f, &["select", "cancel"]);
                set(&mut f, "input", self.typed.clone());
            }
            Screen::Zoom => place.set(&mut f, "slider", Fill::Gauge(((self.zoom - 1.0) / 2.0).clamp(0.0, 1.0))),
            Screen::MountCard => {
                if let Some(m) = game.mounts.equipped.as_deref() {
                    let name = m.split(':').nth(1).unwrap_or_default();
                    set(&mut f, "name", name.to_owned());
                }
            }
            Screen::Waiting | Screen::LoginTriple | Screen::PayZoneTriple | Screen::MarketTriple | Screen::Buffs => {}
            Screen::Direction | Screen::Indicator | Screen::NpcDialog => {}
        }
        f
    }

    // ------------------------------------------------------------ drawing

    fn push_label(c: &mut Scene, depth: i64, rect: (f32, f32, f32, f32), text: String, color: [u8; 4]) {
        let order = DrawOrder { layer: layer::UI, depth };
        c.push(order, Drawing::Label { rect, text, color, align: 0, face: String::new(), size: 11 });
    }

    /// The parts that hang from a screen, drawn over it at the place of a control.
    fn adorn(
        &self,
        c: &mut Scene,
        rec: &mut Resources,
        game: &GameState,
        ctx: &Context,
        place: &Place<Screen>,
        depth: i64,
    ) {
        let at = |key: &str| place.rect(key).map(|r| (r.0, r.1));
        let plain = Fills::default();
        match place.screen {
            Screen::Waiting => {
                let text = match ctx.queue {
                    Some((p, n)) => texts::queue_line(p, n),
                    None => texts::WAITING_PLAIN.to_owned(),
                };
                let mut f = Fills::default();
                for k in ["@2", "@3", "@4", "_lblBlackBR", "@6"] {
                    f.set(k, Fill::Text(text.clone()));
                }
                template::draw(c, rec, "UI_WaitingMessage", place.origin, &f, depth + 1);
            }
            Screen::ServerList => {
                if let Some((x, y)) = at("grid") {
                    let rows = ctx.servers.len();
                    for (i, server) in ctx.servers.iter().take(8).enumerate() {
                        let mut r = Fills::default();
                        r.set("@9", Fill::Text(texts::server_label(server.id.0)));
                        template::draw(c, rec, "ChooseServerListItem", (x, y + i as f32 * ROW + 200.0), &r, depth + 1);
                    }
                    template::draw(c, rec, "DefaultCellRenderer", (x, y + rows as f32 * ROW), &plain, depth + 1);
                }
            }
            Screen::JoinFriend => {
                if let Some((x, y)) = at("input") {
                    let offline = game.friends.iter().filter(|f| f.details.is_empty());
                    for (i, friend) in offline.take(8).enumerate() {
                        let mut r = Fills::default();
                        r.set("@1", Fill::Text(friend.nickname.clone()));
                        template::draw(
                            c,
                            rec,
                            "UI_FriendsDisconnectedItem",
                            (x, y + 30.0 + i as f32 * ROW),
                            &r,
                            depth + 1,
                        );
                    }
                }
            }
            Screen::Migration => {
                if let Some((x, y)) = at("grid") {
                    for (i, ch) in ctx.characters.iter().take(6).enumerate() {
                        let mut r = Fills::default();
                        r.set("@1", Fill::Text(texts::migration_row(&ch.name)));
                        r.set("@3", Fill::Text(ch.level.to_string()));
                        template::draw(
                            c,
                            rec,
                            "UI_CharactersMigrationItem",
                            (x + 300.0, y + i as f32 * ROW),
                            &r,
                            depth + 1,
                        );
                    }
                }
            }
            Screen::Gifts => {
                for (n, ch) in ctx.characters.iter().take(5).enumerate() {
                    let Some((x, y)) = at(&format!("slot{n}")) else { continue };
                    let mut r = Fills::default();
                    r.set("@5", Fill::Text(ch.name.clone()));
                    r.set("@7", Fill::Text(ch.level.to_string()));
                    template::draw(c, rec, "UI_GiftsSprite", (x, y), &r, depth + 1);
                    template::draw(c, rec, "DeathCounter", (x + 4.0, y + 4.0), &plain, depth + 2);
                    if n == self.picked {
                        template::draw(c, rec, "ChooseCharacterSpriteSelect", (x + 34.0, y + 60.0), &plain, depth + 2);
                    }
                }
                if let (Some(g), Some((x, y))) = (&self.gifts, at("text")) {
                    for (i, gift) in g.gifts.iter().take(6).enumerate() {
                        Self::push_label(
                            c,
                            depth + 2,
                            (x, y + 74.0 + i as f32 * 14.0, 260.0, 14.0),
                            texts::gift_row(gift.model, gift.quantity),
                            [255, 255, 255, 255],
                        );
                    }
                }
            }
            Screen::LoginTriple => {
                template::draw(c, rec, "UI_Login_flagsMask", place.origin, &plain, depth + 1);
                template::draw(
                    c,
                    rec,
                    "UI_LoginAdvencedBack",
                    (place.origin.0 + 72.0, place.origin.1 + 281.0),
                    &plain,
                    depth + 1,
                );
                template::draw(
                    c,
                    rec,
                    "UI_LoginAlertIcon",
                    (place.origin.0 + 100.0, place.origin.1 + 310.0),
                    &plain,
                    depth + 2,
                );
                if let Some((x, y)) = at("news") {
                    let mut r = Fills::default();
                    r.set("@3", Fill::Text(texts::WAITING_PLAIN.to_owned()));
                    template::draw(c, rec, "UI_LoginNewsItem", (x, y), &r, depth + 1);
                }
            }
            Screen::SkinChoice => {
                template::draw(
                    c,
                    rec,
                    "ChooseItemSkin",
                    (place.origin.0 + 271.0, place.origin.1 + 113.0),
                    &plain,
                    depth + 1,
                );
            }
            Screen::Mimibiote => {
                for (n, key) in ["keep", "eat"].into_iter().enumerate() {
                    let Some((x, y)) = at(key) else { continue };
                    let mold =
                        if n == 0 { "UI_StatsJobContainerBackground" } else { "UI_StatsJobContainerBackground2" };
                    template::draw(c, rec, mold, (x, y), &plain, depth + 1);
                    template::draw(c, rec, "UI_InventoryContainerBackground", (x, y), &plain, depth + 1);
                    if (n == 0 && self.keep_eat.0.is_some()) || (n == 1 && self.keep_eat.1.is_some()) {
                        template::draw(c, rec, "UI_StatsJobContainerHighlight", (x, y), &plain, depth + 2);
                    }
                }
            }
            Screen::InventoryTriple => {
                if let Some((x, y)) = at("mount") {
                    template::draw(c, rec, "UI_InventoryMountIcon", (x, y), &plain, depth + 1);
                }
                if let Some((x, y)) = at("living") {
                    let mut r = Fills::default();
                    r.set("@5", Fill::Text(game.level.to_string()));
                    template::draw(c, rec, "LivingItemsViewer", (x, y), &r, depth + 1);
                }
            }
            Screen::Reward => {
                if let Some((x, y)) = at("l1") {
                    for (i, line) in
                        [texts::rest_label("Reward", "l1"), texts::rest_label("Reward", "l2")].iter().enumerate()
                    {
                        let mut r = Fills::default();
                        r.set("@1", Fill::Text((*line).to_owned()));
                        template::draw(
                            c,
                            rec,
                            "UI_QuestsStepRewardItem",
                            (x, y + 24.0 + i as f32 * 14.0),
                            &r,
                            depth + 1,
                        );
                    }
                }
            }
            Screen::MarketTriple => {
                Self::push_label(
                    c,
                    depth + 1,
                    (place.origin.0 + 40.0, place.origin.1 + 6.0, 200.0, 16.0),
                    texts::rest_label("MarketTriple", "title").to_owned(),
                    [255, 255, 255, 255],
                );
            }
            Screen::PayZoneTriple => {
                template::draw(c, rec, "UI_PayZoneIcon_TripleFramerate", place.origin, &plain, depth);
            }
            Screen::SpellInfos => {
                let mut lines: Vec<String> = Vec::new();
                if let Some(s) = self.spell.and_then(|id| rec.lang.spells.get(&id)) {
                    let level = game.spells.iter().find(|l| l.id == s.id).map_or(1, |l| l.level);
                    if let Some(l) = s.level(level) {
                        let effects = if self.critical { &l.critical_effects } else { &l.effects };
                        for e in effects.iter().take(6) {
                            let template = rec.lang.effect_texts.get(&e.effect).cloned().unwrap_or_default();
                            let values: Vec<String> =
                                e.params.iter().map(|p| p.map(|n| n.to_string()).unwrap_or_default()).collect();
                            lines.push(texts::effect_text(&template, e.effect, &values));
                        }
                    }
                }
                if let Some((x, y)) = at("list") {
                    for (i, line) in lines.into_iter().enumerate() {
                        let mut r = Fills::default();
                        r.set("_lbl", Fill::Text(line));
                        template::draw(c, rec, "SpellFullInfosViewerItem", (x, y + i as f32 * 24.0), &r, depth + 1);
                    }
                }
            }
            Screen::BoostCard => {
                if let Some((x, y)) = at("icon") {
                    template::draw(c, rec, "UI_SpellsBoostContainerBackground", (x, y), &plain, depth + 1);
                    template::draw(c, rec, "UI_SpellsBoostContainerBorder", (x, y), &plain, depth + 2);
                    template::draw(c, rec, "UI_SpellsBoostContainerHighLight", (x, y), &plain, depth + 3);
                }
            }
            Screen::SpellForget => {
                if let Some((x, y)) = at("list") {
                    for (i, l) in game.spells.iter().take(10).enumerate() {
                        let name = rec.lang.spells.get(&l.id).map_or_else(|| l.id.to_string(), |s| s.name.clone());
                        let mut r = Fills::default();
                        r.set("@3", Fill::Text(name));
                        r.set("@4", Fill::Text(l.level.to_string()));
                        template::draw(c, rec, "UI_SpellForgetItem", (x + 400.0, y + i as f32 * ROW), &r, depth - 1);
                    }
                }
            }
            Screen::ClassPreview => {
                for n in 0..CLASS_SLOTS {
                    let Some((x, y)) = at(&format!("slot{n}")) else { continue };
                    template::draw(c, rec, "UI_SpellsContainerBackground", (x, y), &plain, depth + 1);
                    template::draw(c, rec, "UI_SpellsContainerBorder", (x, y), &plain, depth + 2);
                    if n == self.picked {
                        template::draw(c, rec, "UI_SpellsContainerHighLight", (x, y), &plain, depth + 3);
                        template::draw(c, rec, "ClassInfosViewerSpellContainerHighlight", (x, y), &plain, depth + 3);
                    }
                }
            }
            Screen::Buffs => {
                let who = game.fight.as_ref().map_or(0, |f| f.me);
                let count = Self::fighter_lines(rec, game, who).len().min(BUFF_SLOTS);
                for n in 0..count {
                    if let Some((x, y)) = at(&format!("slot{n}")) {
                        if n == self.picked {
                            template::draw(c, rec, "UI_BuffHighlight", (x, y), &plain, depth + 1);
                        }
                    }
                }
            }
            Screen::BuffInfos => {
                let who = self.fighter.or(game.fight.as_ref().map(|x| x.me)).unwrap_or(0);
                let lines = Self::fighter_lines(rec, game, who);
                let mut r = Fills::default();
                r.set("@5", Fill::Text(lines.get(self.picked).cloned().unwrap_or_default()));
                template::draw(
                    c,
                    rec,
                    "BuffViewer",
                    (place.origin.0 + 222.0, place.origin.1 + 140.0 - 20.0),
                    &r,
                    depth - 1,
                );
            }
            Screen::PlayerInfos => {
                let who = self.fighter.or(game.fight.as_ref().map(|x| x.me)).unwrap_or(0);
                if let Some((x, y)) = at("list") {
                    for (i, line) in Self::fighter_lines(rec, game, who).iter().take(8).enumerate() {
                        let mut r = Fills::default();
                        r.set("@1", Fill::Text(line.clone()));
                        template::draw(c, rec, "UI_PlayerInfosEffectsItem", (x, y + i as f32 * 30.0), &r, depth + 1);
                    }
                }
            }
            Screen::Title => {
                template::draw(
                    c,
                    rec,
                    "UI_MovableContainerBar",
                    (place.origin.0 + 20.0, place.origin.1 + 100.0),
                    &plain,
                    depth - 1,
                );
            }
            Screen::MapInfos => {
                template::draw(c, rec, "Locate", (place.origin.0 + 2.0, place.origin.1 + 12.0), &plain, depth + 1);
            }
            Screen::Debug => {
                template::draw(
                    c,
                    rec,
                    "UI_MovableContainerBar",
                    (place.origin.0 + 20.0, place.origin.1 + 4.0),
                    &plain,
                    depth + 1,
                );
                template::draw(c, rec, "UI_Dragger", (place.origin.0 + 20.0, place.origin.1 + 4.0), &plain, depth + 1);
            }
            Screen::Direction => {
                if let Some((x, y)) = at("arrows") {
                    template::draw(c, rec, "Bonhomme", (x + 63.0, y + 79.0), &plain, depth + 1);
                    template::draw(c, rec, "DirectionChooserShadow", (x + 63.0, y + 79.0), &plain, depth + 1);
                }
            }
            Screen::EditPlayer => {
                template::draw(
                    c,
                    rec,
                    "SpriteViewer",
                    (place.origin.0 + 452.0, place.origin.1 + 139.0),
                    &plain,
                    depth + 1,
                );
                template::draw(
                    c,
                    rec,
                    "ColorSelector",
                    (place.origin.0 + 165.0, place.origin.1 + 231.0),
                    &plain,
                    depth + 1,
                );
            }
            Screen::Indicator => {
                if let Some((x, y)) = self.indicator {
                    let alt = if self.triple { "UI_IndicatorArrow_TripleFramerate" } else { "UI_IndicatorArrow" };
                    template::draw(c, rec, alt, (x, y), &plain, depth + 1);
                    template::draw(c, rec, "UI_Indicator", (x, y), &plain, depth + 1);
                    template::draw(c, rec, "UI_IndicatorLight", (x, y), &plain, depth + 1);
                }
            }
            Screen::Zoom => {
                template::draw(c, rec, "UI_Misc", place.origin, &plain, depth);
            }
            Screen::NpcDialog => {
                let question = game.dialog.as_ref().and_then(|d| d.question.as_ref());
                if let (Some(q), Some((x, y, w, _))) = (question, place.rect("window")) {
                    let text = rec
                        .lang
                        .dialogs
                        .questions
                        .get(&q.id)
                        .map(|t| crate::dialog::fill(t, &q.params))
                        .unwrap_or_default();
                    Self::push_label(c, depth + 1, (x + 12.0, y + 10.0, w - 24.0, 80.0), text, [60, 40, 20, 255]);
                }
            }
            _ => {}
        }
    }

    /// Draws the open screens, each over the one opened before.
    pub fn draw(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, ctx: &Context) {
        for (i, screen) in self.open.iter().enumerate() {
            let Some(place) = self.place(*screen) else { continue };
            let depth = DEPTH + i as i64 * 8;
            let fills = self.content(rec, game, ctx, place);
            template::draw(c, rec, place.template, place.origin, &fills, depth);
            self.adorn(c, rec, game, ctx, place, depth);
        }
    }

    // ------------------------------------------------------------ clicks

    fn hit_at(&self, x: f32, y: f32) -> Option<Hit> {
        for screen in self.open.iter().rev().filter(|s| !s.automatic()) {
            let Some(place) = self.place(*screen) else { continue };
            if let Some(key) = place.part_at(x, y) {
                return Some(Hit::Part(*screen, key.to_owned()));
            }
            if place.contains(x, y) {
                return Some(Hit::Inside(*screen));
            }
        }
        None
    }

    /// Whether a click at the point lands on one of the screens.
    pub fn takes_click(&self, x: f32, y: f32) -> bool {
        self.hit_at(x, y).is_some()
    }

    fn row_in(&self, screen: Screen, key: &str, y: f32, height: f32) -> Option<usize> {
        let r = self.place(screen)?.rect(key)?;
        (y >= r.1 && y < r.1 + r.3).then(|| ((y - r.1) / height) as usize)
    }

    fn cell_in(&self, screen: Screen, key: &str, x: f32, y: f32, columns: usize, cell: f32) -> Option<usize> {
        let r = self.place(screen)?.rect(key)?;
        let (col, row) = (((x - r.0) / cell) as usize, ((y - r.1) / cell) as usize);
        (col < columns).then_some(row * columns + col)
    }

    /// A click: the part under it answers; the requests it makes for the server come back.
    pub fn click(&mut self, x: f32, y: f32, game: &GameState, ctx: &Context) -> Vec<C> {
        let Some(Hit::Part(screen, key)) = self.hit_at(x, y) else { return Vec::new() };
        let key = key.as_str();
        if matches!(key, "close" | "cancel" | "close2" | "skip" | "back" | "hide") {
            self.close(screen);
            return Vec::new();
        }
        match (screen, key) {
            (Screen::ServerList, "grid") => {
                if let Some(r) = self.row_in(screen, "grid", y, GRID_ROW).filter(|r| *r < ctx.servers.len()) {
                    self.picked = r;
                }
            }
            (Screen::ServerList, "ok") => {
                self.close(screen);
                self.open(Screen::ServerInfo);
            }
            (Screen::Gifts, k) if k.starts_with("slot") => {
                if let Some(n) = k[4..].parse::<usize>().ok().filter(|n| *n < ctx.characters.len()) {
                    self.picked = n;
                }
            }
            (Screen::Gifts, "select") => {
                let gift = self.gifts.as_ref().and_then(|g| g.gifts.first());
                if let (Some(g), Some(ch)) = (gift, ctx.characters.get(self.picked)) {
                    return vec![C::GiftAttribute { model: g.model, character: ch.id }];
                }
            }
            (Screen::SkinChoice, "grid") => {
                if let Some(n) = self.cell_in(screen, "grid", x, y, 4, 33.0).filter(|n| *n < 20) {
                    self.picked = n;
                }
            }
            (Screen::SkinChoice, "ok") => {
                if let Some((id, position)) = self.object {
                    let skin = self.picked as u32 + 1;
                    self.close(screen);
                    return vec![C::ObviSkin { id, position, skin }];
                }
            }
            (Screen::ItemSelector | Screen::ItemSummoner, "list") => {
                if let Some(r) = self.row_in(screen, "list", y, ROW) {
                    self.picked = r;
                }
            }
            (Screen::Feed, "grid") => {
                if let Some(n) = self.cell_in(screen, "grid", x, y, 4, 33.0) {
                    self.picked = n;
                }
            }
            (Screen::Feed, "feed") => {
                let names = crate::inventory_panel::bag_order(game);
                if let (Some((id, position)), Some(victim)) = (self.object, names.get(self.picked)) {
                    let victim = victim.id;
                    self.close(screen);
                    return vec![C::ObviFeed { id, position, victim }];
                }
            }
            (Screen::Mimibiote, "validate") => {
                if let (Some(keep), Some(eat)) = self.keep_eat {
                    self.close(screen);
                    return vec![C::MimibioteAssociate { keep, eat }];
                }
            }
            (Screen::Reward, k) if k.starts_with("slot") => {
                if let Ok(n) = k[4..].parse::<usize>() {
                    self.picked = n;
                }
            }
            (Screen::Reward, "validate") => self.close(screen),
            (Screen::SpellInfos, "tab_normal") => self.critical = false,
            (Screen::SpellInfos, "tab_crit") => self.critical = true,
            (Screen::SpellForget, "list") => {
                if let Some(r) = self.row_in(screen, "list", y, ROW).filter(|r| *r < game.spells.len()) {
                    self.picked = r;
                }
            }
            (Screen::SpellForget, "validate") => self.close(screen),
            (Screen::ClassPreview, k) if k.starts_with("slot") => {
                if let Ok(n) = k[4..].parse::<usize>() {
                    self.picked = n;
                }
            }
            (Screen::Buffs, k) if k.starts_with("slot") => {
                if let Ok(n) = k[4..].parse::<usize>() {
                    self.picked = n;
                    self.fighter = game.fight.as_ref().map(|f| f.me);
                    self.open(Screen::BuffInfos);
                    self.picked = n;
                }
            }
            (Screen::Direction, "arrows") => {
                if let Some(r) = self.place(screen).and_then(|p| p.rect("arrows")) {
                    // eight sectors around the centre of the arrows, from the north
                    let (cx, cy) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
                    let angle = (x - cx).atan2(cy - y).to_degrees().rem_euclid(360.0);
                    self.direction = Some((((angle + 22.5) / 45.0) as u8) % 8);
                }
            }
            (Screen::Zoom, "slider") => {
                if let Some(r) = self.place(screen).and_then(|p| p.rect("slider")) {
                    self.zoom = 1.0 + 2.0 * ((x - r.0) / r.2.max(1.0)).clamp(0.0, 1.0);
                }
            }
            (Screen::EditPlayer, "validate") | (Screen::Report, "ok") | (Screen::Monster, "select") => {
                self.close(screen);
            }
            (Screen::GameBegin, "ok") => self.close(screen),
            _ => {}
        }
        Vec::new()
    }
}

/// The name and the coordinates of a map.
fn map_label(rec: &Resources, map: u32) -> (String, String) {
    let maps = &rec.lang.maps;
    match maps.maps.get(&map) {
        Some(m) => (
            maps.subareas.get(&m.subarea).map_or_else(|| texts::unknown_text(map), |s| s.name.clone()),
            texts::map_coordinates(m.x, m.y),
        ),
        None => (texts::unknown_text(map), String::new()),
    }
}
