//! The windows of the bag, items, sets, trades of the job, guild, house, mount, travel and shops (the second third of
//! the screens, spec 16 §9): the table of the templates of the pack these windows use, the controls each main window
//! names, and the small models that keep what the server said (the zaap and zaapi lists, the houses of the guild, the
//! sale of a house). No pixels: the screen draws it. Which control is which was read from the names in the pack and is
//! to be confirmed by the author.

use crate::state::GameState;
use crate::texts;
use retro_protocol::ClientMessage as C;
use retro_protocol::ServerMessage as S;

/// The bag, the item sheets, the lists of items and the exchange grids.
pub const INVENTORY: [&str; 31] = [
    "BuffViewer",
    "ChooseItemSkin",
    "GridInventoryViewer",
    "ItemViewer",
    "ItemViewerBigLite",
    "ItemViewerEffects",
    "ItemViewerItem",
    "ItemViewerLite",
    "KamaSymbol",
    "ListInventoryViewer",
    "ListInventoryViewerItemNoPrice",
    "LivingItemsViewer",
    "PlayerWeight",
    "UI_ChooseItemSkin",
    "UI_ExchangeGridBackground",
    "UI_ExchangeGridHighlight",
    "UI_Gifts",
    "UI_GiftsSprite",
    "UI_InventoryContainerHighlight",
    "UI_InventoryContainerHighlight_TripleFramerate",
    "UI_InventoryGridBackground",
    "UI_InventoryGridHighlight",
    "UI_InventoryMountIcon",
    "UI_InventorySearch",
    "UI_Inventory_TripleFramerate",
    "UI_ItemFound",
    "UI_ItemSelector",
    "UI_ItemSummoner",
    "UI_ItemUtility",
    "UI_ItemViewer",
    "UI_MakeMimibiote",
];

/// The saved equipment sets.
pub const CUSTOM_SET: [&str; 5] = [
    "UI_CustomSet",
    "UI_CustomSetContainerBackground",
    "UI_CustomSetContainerBorder",
    "UI_CustomSetContainerHighLight",
    "UI_CustomSetEdit",
];

/// The crafters list, the secure craft, the rune windows and the job rows.
pub const JOBS: [&str; 13] = [
    "CraferListItem",
    "CraftViewerCraftItem",
    "UI_CrafterCard",
    "UI_CrafterList",
    "UI_ForgemagusContainerBackground",
    "UI_ForgemagusContainerHighlight",
    "UI_ForgemagusCraft",
    "UI_SecureCraft",
    "UI_SecureCraftGridBackground",
    "UI_SecureCraftGridHighlight",
    "UI_StatsJobContainerBackground",
    "UI_StatsJobContainerBackground2",
    "UI_StatsJobContainerHighlight",
];

/// The guild windows, the emblem and the collector chest.
pub const GUILD: [&str; 5] =
    ["Emblem", "UI_CreateGuild", "UI_GuildHouseRights", "UI_GuildMemberInfos", "UI_TaxCollectorStorage"];

/// The house windows.
pub const HOUSE: [&str; 2] = ["UI_HouseIndoor", "UI_HouseSale"];

/// The extra mount parts.
pub const MOUNT: [&str; 2] = ["MountStorageMountItem", "MountWeight"];

/// The zaap, subway and pay-zone windows.
pub const TRAVEL: [&str; 11] = [
    "UI_PayZone",
    "UI_PayZoneDialog",
    "UI_PayZoneDialog2",
    "UI_PayZoneIcon",
    "UI_PayZoneIcon_TripleFramerate",
    "UI_Subway",
    "UI_SubwayItem",
    "UI_WaypointItemArrow",
    "UI_WaypointItemLocate",
    "UI_Waypoints",
    "UI_WaypointsItem",
];

/// The market and the player shop windows.
pub const SHOPS: [&str; 9] = [
    "UI_BigStoreBuy",
    "UI_BigStoreBuy_TripleFramerate",
    "UI_BigStoreCategories",
    "UI_BigStorePriceItem",
    "UI_BigStoreSearch",
    "UI_BigStoreSearchFullSoul",
    "UI_BigStoreSell",
    "UI_PlayerShop",
    "UI_PlayerShopModifier",
];

/// The families of templates and the number of templates in each (the sum is [`COUNT`]).
pub const FAMILIES: [(&str, &[&str]); 8] = [
    ("inventory", &INVENTORY),
    ("custom_set", &CUSTOM_SET),
    ("jobs", &JOBS),
    ("guild", &GUILD),
    ("house", &HOUSE),
    ("mount", &MOUNT),
    ("travel", &TRAVEL),
    ("shops", &SHOPS),
];

/// How many templates this module brings into use.
pub const COUNT: usize = 78;

/// Every template of the families, in order.
pub fn molds() -> impl Iterator<Item = &'static str> {
    FAMILIES.iter().flat_map(|(_, list)| list.iter().copied())
}

/// A main window and the controls the models name, by role: the selector of each inside the template.
#[derive(Debug, Clone, Copy)]
pub struct Screen {
    pub mold: &'static str,
    pub controls: &'static [(&'static str, &'static str)],
}

pub const WAYPOINTS: Screen = Screen {
    mold: "UI_Waypoints",
    controls: &[("close", "_btnClose"), ("close_bottom", "_btnClose2"), ("list", "_lstWaypoints")],
};
pub const WAYPOINT_ROW: Screen =
    Screen { mold: "UI_WaypointsItem", controls: &[("locate", "_btnLocate"), ("current", "_mcCurrent")] };
pub const SUBWAY: Screen =
    Screen { mold: "UI_Subway", controls: &[("close", "_btnClose"), ("close_bottom", "_btnClose2")] };
pub const SUBWAY_ROW: Screen = Screen { mold: "UI_SubwayItem", controls: &[("locate", "_btnLocate")] };
pub const HOUSE_SALE: Screen = Screen {
    mold: "UI_HouseSale",
    controls: &[("price", "_txtPrice"), ("validate", "_btnValidate"), ("cancel", "_btnCancel"), ("close", "_btnClose")],
};
pub const GUILD_SCREEN: Screen = Screen {
    mold: "UI_Guild",
    controls: &[
        ("close", "_btnClose"),
        ("tab_members", "_btnTabMembers"),
        ("tab_boosts", "_btnTabBoosts"),
        ("tab_collectors", "_btnTabTaxCollectors"),
        ("tab_paddocks", "_btnTabMountParks"),
        ("tab_houses", "_btnTabGuildHouses"),
        ("emblem", "_eEmblem"),
        ("experience", "_pbXP"),
    ],
};
pub const GUILD_HOUSE_RIGHTS: Screen = Screen {
    mold: "UI_GuildHouseRights",
    controls: &[("validate", "_btnValidate"), ("cancel", "_btnCancel"), ("close", "_btnClose")],
};
pub const GUILD_MEMBER: Screen = Screen {
    mold: "UI_GuildMemberInfos",
    controls: &[("close", "_btnClose"), ("modify", "_btnModify"), ("cancel", "_btnCancel")],
};
pub const INVENTORY_SCREEN: Screen = Screen {
    mold: "UI_Inventory",
    controls: &[
        ("close", "_btnClose"),
        ("grid", "_cgGrid"),
        ("types", "_cbTypes"),
        ("custom_set", "_btnCustomSet"),
        ("filter_equipment", "_btnFilterEquipement"),
        ("filter_other", "_btnFilterNonEquipement"),
        ("filter_resources", "_btnFilterRessoureces"),
        ("filter_quest", "_btnFilterQuest"),
    ],
};
pub const CUSTOM_SET_SCREEN: Screen = Screen {
    mold: "UI_CustomSet",
    controls: &[("save", "_btnSave"), ("load", "_btnLoad"), ("edit", "_btnEdit"), ("title", "_lblCustomSet")],
};
pub const SECURE_CRAFT: Screen = Screen {
    mold: "UI_SecureCraft",
    controls: &[
        ("local", "_cgLocal"),
        ("remote", "_cgGrid"),
        ("validate", "_btnValidate"),
        ("close", "_btnClose"),
        ("message", "_btnPrivateMessage"),
        ("pay", "_cgPay"),
        ("pay_if_success", "_cgPayIfSuccess"),
    ],
};
pub const FORGEMAGUS: Screen = Screen {
    mold: "UI_ForgemagusCraft",
    controls: &[
        ("grid", "_cgGrid"),
        ("local", "_cgLocal"),
        ("close", "_btnClose"),
        ("item", "_ctrItem"),
        ("signature", "_ctrSignature"),
        ("rune", "_ctrRune"),
    ],
};
pub const CRAFTERS: Screen = Screen {
    mold: "UI_CrafterList",
    controls: &[("close", "_btnClose"), ("close_bottom", "_btnClose2"), ("job", "_lblJob")],
};

/// The main windows, to check their controls against the pack.
pub const SCREENS: [Screen; 13] = [
    WAYPOINTS,
    WAYPOINT_ROW,
    SUBWAY,
    SUBWAY_ROW,
    HOUSE_SALE,
    GUILD_SCREEN,
    GUILD_HOUSE_RIGHTS,
    GUILD_MEMBER,
    INVENTORY_SCREEN,
    CUSTOM_SET_SCREEN,
    SECURE_CRAFT,
    FORGEMAGUS,
    CRAFTERS,
];

// ---------------------------------------------------------------- zaap and zaapi

/// Which list of destinations is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TravelKind {
    #[default]
    Zaap,
    Zaapi,
}

/// A destination of the list: the map and the price of the trip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Destination {
    pub map: u32,
    pub cost: u32,
}

/// What the server said about the zaap and zaapi lists (`WC`, `WV`, `WUE`, `Wc`, `Wv`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Waypoints {
    pub open: bool,
    pub kind: TravelKind,
    /// The save point (zaap list) or the map where the character stands (zaapi list).
    pub current: u32,
    pub destinations: Vec<Destination>,
    /// The last trip was refused (`WUE`), until the next list.
    pub refused: bool,
    /// The menu of the prisms (the subway, `Wp`).
    pub subway: Subway,
}

/// A prism of the subway menu: the map and the price of the trip (none for a prism that is in a fight, which the server
/// writes `*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prism {
    pub map: u32,
    pub cost: Option<u32>,
}

/// The menu of the prisms of the side of the character (`Wp<map>|<map>;<cost>|...`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Subway {
    pub open: bool,
    /// The map the character stands on.
    pub current: u32,
    pub prisms: Vec<Prism>,
}

impl Subway {
    /// Keeps the menu the server sent.
    pub fn open_list(&mut self, text: &str) {
        let mut parts = text.split('|');
        self.current = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        self.prisms = parts
            .filter_map(|p| {
                let (map, cost) = p.split_once(';')?;
                Some(Prism { map: map.parse().ok()?, cost: cost.parse().ok() })
            })
            .collect();
        self.open = true;
    }

    /// The click on row `index`: a trip to the prism (`Wp`), unless it is in a fight.
    pub fn go(&self, index: usize) -> Option<C> {
        let p = self.prisms.get(index).filter(|p| p.cost.is_some())?;
        Some(C::PrismUse(p.map))
    }
}

impl Waypoints {
    /// Keeps what a message says; true when it was about the lists.
    pub fn apply(&mut self, message: &S) -> bool {
        match message {
            S::ZaapList(text) => self.open_list(TravelKind::Zaap, text),
            S::ZaapiList(text) => self.open_list(TravelKind::Zaapi, text),
            S::ZaapClosed | S::ZaapiClosed => {
                self.open = false;
                self.destinations.clear();
            }
            S::ZaapRefused => self.refused = true,
            S::PrismMenu(text) => self.subway.open_list(text),
            _ => return false,
        }
        true
    }

    fn open_list(&mut self, kind: TravelKind, text: &str) {
        let mut parts = text.split('|');
        self.current = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        self.destinations = parts
            .filter_map(|p| {
                let (map, cost) = p.split_once(';')?;
                Some(Destination { map: map.parse().ok()?, cost: cost.parse().ok()? })
            })
            .collect();
        self.kind = kind;
        self.open = true;
        self.refused = false;
    }

    /// The text of a row, given the name of its map.
    pub fn row_text(&self, index: usize, map_name: &str) -> Option<String> {
        self.destinations.get(index).map(|d| texts::waypoint_row(map_name, d.cost))
    }

    /// The click on the row `index` travels to it.
    pub fn go(&self, index: usize) -> Option<C> {
        let d = self.destinations.get(index)?;
        Some(match self.kind {
            TravelKind::Zaap => C::ZaapUse(d.map),
            TravelKind::Zaapi => C::ZaapiUse(d.map),
        })
    }

    /// The click on a close button.
    pub fn close(&self) -> C {
        match self.kind {
            TravelKind::Zaap => C::ZaapLeave,
            TravelKind::Zaapi => C::ZaapiLeave,
        }
    }
}

// ---------------------------------------------------------------- houses of the guild

/// A house of the guild: its number, the owner, the coordinates of the inside map (may be empty) and the rights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildHouse {
    pub house: u32,
    pub owner: String,
    pub coordinates: String,
    pub rights: u32,
}

/// The houses of the guild panel (`gIH`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildHouses {
    pub houses: Vec<GuildHouse>,
}

impl GuildHouses {
    /// Keeps the list of `gIH`: `+<house>;<owner>;<x,y>;0;<rights>|...` (a bare `+` is an empty list).
    pub fn apply(&mut self, message: &S) -> bool {
        let S::GuildHouses(list) = message else { return false };
        self.houses = list
            .trim_start_matches('+')
            .split('|')
            .filter_map(|row| {
                let f: Vec<&str> = row.split(';').collect();
                if f.len() < 5 {
                    return None;
                }
                Some(GuildHouse {
                    house: f[0].parse().ok()?,
                    owner: f[1].to_owned(),
                    coordinates: f[2].to_owned(),
                    rights: f[4].parse().ok()?,
                })
            })
            .collect();
        true
    }

    pub fn row_text(&self, index: usize) -> Option<String> {
        self.houses.get(index).map(|h| texts::guild_house_row(&h.owner, &h.coordinates))
    }

    /// The click on a row goes to the house (`gh`).
    pub fn teleport(&self, index: usize) -> Option<C> {
        self.houses.get(index).map(|h| C::GuildHouseTeleport(h.house))
    }
}

// ---------------------------------------------------------------- house sale

/// What a click on the sale window of a house does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HouseClick {
    Ask(C),
    Nothing,
}

/// The price typed in the sale window: only digits count; empty is zero (off sale).
pub fn house_price(typed: &str) -> Option<i64> {
    let digits: String = typed.chars().filter(|c| !c.is_whitespace() && *c != '.').collect();
    if digits.is_empty() {
        return Some(0);
    }
    digits.parse::<i64>().ok().filter(|p| *p >= 0)
}

/// The click of `control` (a role of [`HOUSE_SALE`]) with `typed` in the price field.
pub fn on_house_sale(control: &str, typed: &str) -> HouseClick {
    match control {
        "validate" => house_price(typed).map_or(HouseClick::Nothing, |p| HouseClick::Ask(C::HouseSell(p))),
        "cancel" | "close" => HouseClick::Ask(C::HouseClose),
        _ => HouseClick::Nothing,
    }
}

/// The click of the buy button of the house the character stands at.
pub fn house_buy() -> C {
    C::HouseBuy
}

// ---------------------------------------------------------------- house, guild panels

/// The panel of a house of the guild (`hG<house>[;<guild>;<emblem>;<rights>]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HouseGuildPanel {
    pub house: u32,
    pub guild: String,
    pub emblem: String,
    pub rights: u32,
}

/// What the server said about the house the character stands at (`h` packets, spec 54): the sale or purchase window
/// (`hCK<house>|<price>`, closed by `hV`) and the guild panel of the house.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HouseInfo {
    /// The house and its price, while its window is open.
    pub open: Option<(u32, i64)>,
    pub panel: Option<HouseGuildPanel>,
}

impl HouseInfo {
    pub fn apply(&mut self, message: &S) -> bool {
        let S::House(text) = message else { return false };
        if let Some(r) = text.strip_prefix("CK").or_else(|| text.strip_prefix("SK")) {
            if let Some((house, price)) = r.split_once('|') {
                if let (Ok(h), Ok(p)) = (house.parse(), price.parse()) {
                    self.open = Some((h, p));
                }
            }
        } else if text == "V" {
            self.open = None;
        } else if let Some(r) = text.strip_prefix('G') {
            let f: Vec<&str> = r.split(';').collect();
            self.panel = f.first().and_then(|h| h.parse().ok()).map(|house| HouseGuildPanel {
                house,
                guild: f.get(1).map_or_else(String::new, |x| (*x).to_owned()),
                emblem: f.get(2).map_or_else(String::new, |x| (*x).to_owned()),
                rights: f.get(3).and_then(|x| x.parse().ok()).unwrap_or(0),
            });
        }
        true
    }
}

/// The boosts panel of the guild (`gIB`): collectors allowed and placed, level, pods, prospecting, wisdom and the points
/// left.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildBoosts {
    pub collectors_allowed: u32,
    pub collectors_placed: u32,
    pub pods: u32,
    pub prospecting: u32,
    pub wisdom: u32,
    pub points: u32,
}

/// One collector of the guild (`gITM`): its number, who put it, the map in base 36 and the coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collector {
    pub id: i64,
    pub placed_by: String,
    pub map: String,
    pub coordinates: (i32, i32),
}

/// What the server said about the guild panels besides the members and the houses.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildPanels {
    pub boosts: Option<GuildBoosts>,
    pub collectors: Vec<Collector>,
    pub paddocks: Vec<GuildPaddock>,
}

/// One paddock of the guild (`gIE`): the map number, the mounts in it and how many it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildPaddock {
    pub map: u32,
    pub mounts: u32,
    pub capacity: u32,
}

impl GuildPanels {
    pub fn apply(&mut self, message: &S) -> bool {
        match message {
            S::GuildBoosts(text) => {
                let f: Vec<u32> = text.split('|').map(|x| x.parse().unwrap_or(0)).collect();
                let at = |i: usize| f.get(i).copied().unwrap_or(0);
                self.boosts = Some(GuildBoosts {
                    collectors_allowed: at(0),
                    collectors_placed: at(1),
                    pods: at(4),
                    prospecting: at(5),
                    wisdom: at(6),
                    points: at(8),
                });
                true
            }
            S::GuildCollectors(text) => {
                self.collectors = text
                    .trim_start_matches('+')
                    .split('|')
                    .filter_map(|row| {
                        let f: Vec<&str> = row.split(';').collect();
                        let who = f.get(1)?.split(',').nth(2).unwrap_or("").to_owned();
                        let place: Vec<&str> = f.get(2)?.split(',').collect();
                        Some(Collector {
                            id: f.first()?.parse().ok()?,
                            placed_by: who,
                            map: (*place.first()?).to_owned(),
                            coordinates: (place.get(1)?.parse().ok()?, place.get(2)?.parse().ok()?),
                        })
                    })
                    .collect();
                true
            }
            S::GuildPaddocks(text) => {
                self.paddocks = text
                    .trim_start_matches('+')
                    .split('|')
                    .filter_map(|row| {
                        let f: Vec<&str> = row.split(';').collect();
                        Some(GuildPaddock {
                            map: f.first()?.parse().ok()?,
                            mounts: f.get(1).and_then(|x| x.parse().ok()).unwrap_or(0),
                            capacity: f.get(2).and_then(|x| x.parse().ok()).unwrap_or(0),
                        })
                    })
                    .collect();
                true
            }
            _ => false,
        }
    }
}

/// Keeps in the game state what these windows show; true when the message was about them.
pub fn apply(game: &mut GameState, message: &S) -> bool {
    game.waypoints.apply(message)
        || game.guild_houses.apply(message)
        || game.house.apply(message)
        || game.guild_panels.apply(message)
}

#[cfg(test)]
mod subway_tests {
    use super::*;

    /// A row of the prism menu asks the prism trip (`Wp`), not the zaapi one; a prism in a fight does not answer.
    #[test]
    fn the_subway_row_travels_by_the_prism_request() {
        let mut s = Subway::default();
        s.open_list("10|10;0|20;45|30;*");
        assert_eq!(s.go(1), Some(C::PrismUse(20)));
        assert_eq!(s.go(2), None);
    }
}
