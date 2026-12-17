//! The options of a fight and the list of the fights of the map (`FightOption*` and `FightsInfos*` templates): what the
//! chief of a team may turn on (block joiners, party only, ask for help, block spectators), which template each state of
//! each button uses, what a click asks the server, and the text lines of the fights window. A model built from the game
//! state: no pixels; the screen draws it. Which template is which was read from the names in the pack and is to be
//! confirmed by the author.

use crate::state::GameState;
use crate::texts;
use retro_protocol::fight::FightListing;
use retro_protocol::ClientMessage as C;

/// Every template of the pack these screens use (19): the buttons (up and down), the two client-only toggles, the bar,
/// and the window of the fights of the map with its two row parts. Checked against the pack by the tests.
pub const MOLDS: [&str; 19] = [
    "UI_FightOptionBlockJoinerUp",
    "UI_FightOptionBlockJoinerDown",
    "UI_FightOptionBlockJoinerExceptPartyMemberUp",
    "UI_FightOptionBlockJoinerExceptPartyMemberDown",
    "UI_FightOptionBlockSpectatorUp",
    "UI_FightOptionBlockSpectatorDown",
    "UI_FightOptionNeedHelpUp",
    "UI_FightOptionNeedHelpUp_TripleFramerate",
    "UI_FightOptionNeedHelpDown",
    "UI_FightOptionNeedHelpDown_TripleFramerate",
    "UI_FightOptionTacticModeUp",
    "UI_FightOptionTacticModeDown",
    "UI_FightOptionToggleSpritesUp",
    "UI_FightOptionToggleSpritesDown",
    "UI_FightOptionButtons",
    "UI_FightOptionButtonCell",
    "UI_FightsInfos",
    "UI_FightsInfosFightItem",
    "UI_FightsInfosPlayerItem",
];

/// The window of the fights of the map and its row parts.
pub const FIGHTS_MOLD: &str = "UI_FightsInfos";

/// The four options the server keeps for a fight, with the letter `Go` carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Option4 {
    BlockJoiners,
    PartyOnly,
    AskHelp,
    BlockSpectators,
}

pub const OPTIONS: [Option4; 4] =
    [Option4::BlockJoiners, Option4::PartyOnly, Option4::AskHelp, Option4::BlockSpectators];

impl Option4 {
    /// The letter of the option in `Go`.
    pub fn letter(self) -> char {
        match self {
            Option4::BlockJoiners => 'A',
            Option4::PartyOnly => 'P',
            Option4::AskHelp => 'H',
            Option4::BlockSpectators => 'S',
        }
    }

    /// The template of the button with the option on (`down`) or off (`up`).
    pub fn mold(self, on: bool) -> &'static str {
        match (self, on) {
            (Option4::BlockJoiners, false) => MOLDS[0],
            (Option4::BlockJoiners, true) => MOLDS[1],
            (Option4::PartyOnly, false) => MOLDS[2],
            (Option4::PartyOnly, true) => MOLDS[3],
            (Option4::BlockSpectators, false) => MOLDS[4],
            (Option4::BlockSpectators, true) => MOLDS[5],
            (Option4::AskHelp, false) => MOLDS[6],
            (Option4::AskHelp, true) => MOLDS[8],
        }
    }

    /// What a click on the button asks the server.
    pub fn click(self) -> C {
        match self {
            Option4::BlockJoiners => C::FightBlockJoiners,
            Option4::PartyOnly => C::FightPartyOnly,
            Option4::AskHelp => C::FightAskHelp,
            Option4::BlockSpectators => C::FightBlockSpectators,
        }
    }

    /// The label of the button.
    pub fn label(self) -> &'static str {
        match self {
            Option4::BlockJoiners => texts::fight_option_block_joiners(),
            Option4::PartyOnly => texts::fight_option_party_only(),
            Option4::AskHelp => texts::fight_option_ask_help(),
            Option4::BlockSpectators => texts::fight_option_block_spectators(),
        }
    }
}

/// What the server said about the options and the fights of the map.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FightsState {
    /// The last list of the fights of the map (`fL`).
    pub list: Vec<FightListing>,
    /// The last details asked (`fD`): the fight, and who is in each team.
    pub details: Option<retro_protocol::fight::FightDetails>,
    /// The options that are on, by (chief, letter): the map hears each change (`Go`).
    on: std::collections::BTreeSet<(i64, char)>,
}

impl FightsState {
    pub(crate) fn set(&mut self, owner: i64, option: char, on: bool) {
        if on {
            self.on.insert((owner, option));
        } else {
            self.on.remove(&(owner, option));
        }
    }

    /// Whether `option` is on for the fight whose chief is `owner`.
    pub fn is_on(&self, owner: i64, option: Option4) -> bool {
        self.on.contains(&(owner, option.letter()))
    }
}

/// The buttons of the bar for the chief `owner`: each option with the template its state shows.
pub fn buttons(state: &FightsState, owner: i64) -> Vec<(Option4, &'static str)> {
    OPTIONS.iter().map(|&o| (o, o.mold(state.is_on(owner, o)))).collect()
}

/// The lines of the fights window, one per fight of the list: its number, whether it began and the size of each team.
pub fn fight_lines(state: &GameState) -> Vec<String> {
    state
        .fights
        .list
        .iter()
        .map(|f| texts::fight_listing(f.id, f.started.is_some(), f.teams[0].size, f.teams[1].size))
        .collect()
}

/// What the server is asked to fill the window: the list of the fights of the map.
pub fn questions() -> Vec<C> {
    vec![C::FightList]
}

/// A click on a row of the window asks who is in that fight.
pub fn details_of(fight: i64) -> C {
    C::FightDetails(fight)
}
