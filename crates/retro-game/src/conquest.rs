//! The conquest window (`UI_Conquest`): the alignment of the character (side, grade, honor, dishonor, wings) and what
//! the server says about the conquest (balance, bonus, world map, prism). A model built from the game state: three tabs
//! (statistics, zones, join), the lines each one shows and the clicks that ask the server. No pixels; the window draws it.
//! Which control is which was read from the names of the template (`_btnTabStats`, `_btnTabZones`, `_btnTabJoin`,
//! `_btnClose`, `_lblTitle`, `_ctrAlignment`) and is to be confirmed by the author.

use crate::state::GameState;
use crate::texts;
use retro_protocol::map::SheetAlignment;
use retro_protocol::ClientMessage as C;

/// The template of the window in the pack.
pub const MOLD: &str = "UI_Conquest";

/// The controls of the template this model uses, by the name of the component.
pub const TAB_STATS: &str = "_btnTabStats";
pub const TAB_ZONES: &str = "_btnTabZones";
pub const TAB_JOIN: &str = "_btnTabJoin";
pub const CLOSE: &str = "_btnClose";
pub const TITLE: &str = "_lblTitle";
pub const ALIGNMENT_ICON: &str = "_ctrAlignment";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Stats,
    Zones,
    Join,
}

/// What a click on the window does: change the tab, close it, or ask the server something.
#[derive(Debug, Clone, PartialEq)]
pub enum Click {
    Tab(Tab),
    Close,
    Ask(Vec<C>),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConquestWindow {
    pub tab: Tab,
    pub alignment: SheetAlignment,
    /// The share of the world and of the area held by the side (`Cb`).
    pub balance: Option<(i32, i32)>,
    /// The bonus of the alignment: world share and grade share (`CB`).
    pub bonus: Option<(i32, i32)>,
    /// The world maps of the two cities as the server wrote them (`CW`).
    pub worlds: Vec<String>,
    /// The state of the prism of the subarea (`CIJ`).
    pub prism: Option<String>,
}

impl ConquestWindow {
    /// The window as the game state has it now, on the tab asked.
    pub fn from_state(state: &GameState, tab: Tab) -> Self {
        ConquestWindow {
            tab,
            alignment: state.stats.as_ref().and_then(|s| s.alignment()).unwrap_or_default(),
            balance: state.conquest.balance,
            bonus: state.conquest.bonus,
            worlds: state.conquest.worlds.clone(),
            prism: state.conquest.prism.clone(),
        }
    }

    pub fn is_aligned(&self) -> bool {
        self.alignment.side != 0
    }

    /// The text lines of the tab, in order.
    pub fn lines(&self) -> Vec<String> {
        let a = &self.alignment;
        match self.tab {
            Tab::Stats if !self.is_aligned() => vec![texts::conquest_neutral().to_owned()],
            Tab::Stats => vec![
                texts::conquest_side(a.side),
                texts::conquest_grade(a.grade),
                texts::conquest_honor(a.honor),
                texts::conquest_dishonor(a.dishonor),
                texts::conquest_wings(a.wings).to_owned(),
            ],
            Tab::Zones => {
                let mut v = Vec::new();
                match self.balance {
                    Some((world, area)) => {
                        v.push(texts::conquest_world_share(world));
                        v.push(texts::conquest_area_share(area));
                    }
                    None => v.push(texts::conquest_unknown().to_owned()),
                }
                if let Some((world, rank)) = self.bonus {
                    v.push(texts::conquest_bonus(world, rank));
                }
                v
            }
            Tab::Join => match self.prism.as_deref() {
                Some("-3") => vec![texts::conquest_no_prism().to_owned()],
                Some("-1") => vec![texts::conquest_prism_standing().to_owned()],
                Some("-2") => vec![texts::conquest_prism_fighting().to_owned()],
                Some(_) => vec![texts::conquest_prism_placement().to_owned()],
                None => vec![texts::conquest_unknown().to_owned()],
            },
        }
    }

    /// A click on the control called `name` in the template. A tab opens at once and asks the server what it shows: the
    /// statistics ask the bonus, the zones the balance and the world map, the join tab the prism.
    pub fn on_control(&self, name: &str) -> Option<Click> {
        match name {
            TAB_STATS => Some(Click::Tab(Tab::Stats)),
            TAB_ZONES => Some(Click::Tab(Tab::Zones)),
            TAB_JOIN => Some(Click::Tab(Tab::Join)),
            CLOSE => Some(Click::Close),
            _ => None,
        }
    }

    /// What the server is asked when `tab` opens.
    pub fn questions(tab: Tab) -> Vec<C> {
        match tab {
            Tab::Stats => vec![C::ConquestBonus],
            Tab::Zones => vec![C::ConquestBalance, C::ConquestWorld('V')],
            Tab::Join => vec![C::PrismInfo],
        }
    }
}
