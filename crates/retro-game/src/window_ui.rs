//! The artisans' list and card, the recipe card, the craft with a player, the forgemagus bench, the creation of a guild,
//! the card of a member, the rights of a house of the guild, the chest of the collectors, the sale of a house, the mount
//! sheet, the stable and the sale of a paddock in the [`crate::ui::Ui`] (C18, spec 16 §8.3): each one is drawn by
//! [`template::draw`] from its mold (and the part molds of it: the artisan row, the slot art, the weight bar, the mount
//! row, the emblem), its text and icons come from the state the client keeps (the book of artisans, jobs, recipes, the
//! trade, the guild, its members, its houses and collectors, the house panel, the mount packets), and a click goes back
//! to the state model of the screen and turns into a request. Pure data and draw list: no pixel logic, no window.
//!
//! Which control is which was read from the names in the pack and is **to be confirmed** by the author.

use crate::craft_panel::CraftPanel;
use crate::inventory_panel::bag_order;
use crate::items_ui::{centred, part, Place, Spec};
use crate::mount_panels::{self, MountSheet};
use crate::resources::Resources;
use crate::scene::{Piece, Scene};
use crate::state::GameState;
use crate::template::{self, Cell, Fill, Fills};
use crate::texts;
use crate::ui::HEIGHT;
use crate::window_panels;
use retro_protocol::inventory::{GuildMember, TradeItem};
use retro_protocol::ClientMessage as C;
use retro_protocol::ServerMessage as S;

/// Depth of the windows of this module (above the item screens of [`crate::items_ui`]).
const DEPTH: i64 = 100;

/// Height of a row of the artisans' list and of the lists of the stable.
const ROW: f32 = 20.0;

/// Every template this module calls by name (the screens and their part molds), checked against the pack by
/// `tests/window_ui.rs`.
pub const MOLDS: [&str; 24] = [
    "UI_CrafterList",
    "CraferListItem",
    "UI_CrafterCard",
    "CraftViewerCraftItem",
    "UI_SecureCraft",
    "UI_SecureCraftGridBackground",
    "UI_SecureCraftGridHighlight",
    "UI_ForgemagusCraft",
    "UI_ForgemagusContainerBackground",
    "UI_ForgemagusContainerHighlight",
    "UI_CreateGuild",
    "Emblem",
    "UI_GuildMemberInfos",
    "UI_GuildHouseRights",
    "UI_TaxCollectorStorage",
    "UI_HouseSale",
    "UI_HouseIndoor",
    "UI_Mount",
    "MountWeight",
    "UI_MountStorage",
    "MountStorageMountItem",
    "UI_MountParkSale",
    "UI_MountViewer",
    "UI_MountAncestorsViewer",
];

// ---------------------------------------------------------------- the screens

/// The screens of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Crafters,
    CrafterCard,
    Recipe,
    SecureCraft,
    Forge,
    GuildCreate,
    GuildMember,
    HouseRights,
    Collector,
    HouseSale,
    Mount,
    MountStorage,
    MountSale,
    MountViewer,
    MountAncestors,
}

/// The twelve rights of a member, in the order of the rows of the card, with their bits (spec 53 §1.2) and the control
/// of each.
pub const MEMBER_RIGHTS: [(u32, &str, &str); 12] = [
    (2, "_btnRBoost", "@32"),
    (4, "_btnRRights", "@33"),
    (8, "_btnRInvit", "@34"),
    (16, "_btnRBann", "@35"),
    (32, "_btnRPercentXP", "@36"),
    (256, "_btnROwnPercentXP", "@57"),
    (64, "_btnRRank", "@37"),
    (128, "_btnRHireTax", "@38"),
    (512, "_btnRCollect", "@40"),
    (4096, "_bntRCanUseMountPark", "@50"),
    (8192, "_btnRCanArrangeMountPark", "@52"),
    (16384, "_btnRCanManageOtherMount", "@55"),
];

/// The eight rights of a house of the guild (spec 54 §1.9), the button of each, and the label of its row.
pub const HOUSE_RIGHTS: [(u32, &str, &str); 8] = [
    (2, "@29", "@11"),
    (4, "@30", "@10"),
    (8, "@21", "@13"),
    (16, "@22", "@14"),
    (32, "@23", "@16"),
    (64, "@24", "@17"),
    (128, "@25", "@19"),
    (256, "@26", "@20"),
];

/// The three conditions of an artisan's service: the bit in the options of the book and the key of the button.
pub const CRAFTER_OPTIONS: [(u32, &str); 3] = [(1, "not_free"), (2, "free_if_failed"), (4, "resources")];

/// Every right a member can hold; the leader (bit 1) has them all.
pub const ALL_MEMBER_RIGHTS: u32 = 2 | 4 | 8 | 16 | 32 | 64 | 128 | 256 | 512 | 4096 | 8192 | 16384;

fn specs() -> Vec<Spec<Screen>> {
    let spec = |screen, template, parts: Vec<(String, String)>, hidden: &[&str]| Spec {
        screen,
        template,
        parts,
        hidden: hidden.iter().map(|s| (*s).to_owned()).collect(),
    };
    let keys = |v: &[(&str, &str)]| -> Vec<(String, String)> { v.iter().map(|(k, s)| part(k, s)).collect() };
    let mut secure = keys(&[
        ("close", "_btnClose"),
        ("validate", "_btnValidate"),
        ("message", "_btnPrivateMessage"),
        ("local", "_cgLocal"),
        ("bag", "_cgGrid"),
        ("theirs", "@39"),
        ("ready", "@43"),
        ("cancel", "@38"),
        ("title", "@42"),
        ("kamas", "@54"),
        ("types", "_cbTypes"),
    ]);
    secure.extend(crate::items_ui::viewer_parts("@11/"));
    let mut forge = keys(&[
        ("close", "_btnClose"),
        ("bag", "_cgGrid"),
        ("local", "_cgLocal"),
        ("item", "_ctrItem"),
        ("signature", "_ctrSignature"),
        ("rune", "_ctrRune"),
        ("title", "@35"),
        ("item_label", "@38"),
        ("rune_label", "@39"),
        ("result", "@40"),
        ("make", "@41"),
        ("clear", "@44"),
        ("kamas", "@53"),
    ]);
    forge.extend(crate::items_ui::viewer_parts("@16/"));
    let guild_create = keys(&[
        ("close", "_btnClose"),
        ("create", "_btnCreate"),
        ("cancel", "_btnCancel"),
        ("grid", "_cgGrid"),
        ("tab_back", "_btnTabBack"),
        ("tab_up", "_btnTabUp"),
        ("emblem", "_eEmblem"),
        ("input", "TextInput#0"),
        ("name_label", "@16"),
        ("emblem_label", "@17"),
        ("colors_label", "@13"),
        ("colors", "ColorPicker#0"),
    ]);
    let mut member = keys(&[
        ("close", "_btnClose"),
        ("modify", "_btnModify"),
        ("cancel", "_btnCancel"),
        ("share", "_btnPercentXP"),
        ("rank", "ComboBox#0"),
        ("name", "@24"),
        ("share_label", "@25"),
        ("share_value", "@28"),
        ("rights_label", "@26"),
    ]);
    for (n, (_, button, label)) in MEMBER_RIGHTS.iter().enumerate() {
        member.push(part(&format!("right{n}"), button));
        member.push(part(&format!("right_label{n}"), label));
    }
    let mut rights = keys(&[
        ("validate", "_btnValidate"),
        ("cancel", "_btnCancel"),
        ("close", "_btnClose"),
        ("title", "@27"),
        ("text", "@28"),
        ("group0", "@9"),
        ("group1", "@12"),
        ("group2", "@15"),
        ("group3", "@18"),
    ]);
    for (n, (_, button, label)) in HOUSE_RIGHTS.iter().enumerate() {
        rights.push(part(&format!("right{n}"), button));
        rights.push(part(&format!("right_label{n}"), label));
    }
    let mut collector = keys(&[
        ("close", "_btnClose"),
        ("take", "_btnGetItem"),
        ("list", "_livInventory2/@7"),
        ("bag", "_livInventory/@7"),
        ("collector_kamas", "_livInventory2/@6"),
        ("kamas", "_livInventory/@6"),
    ]);
    collector.push(part("weight", "@68"));
    let mut mount = keys(&[
        ("close", "_btnClose"),
        ("bag", "_btnInventory"),
        ("ride", "_btnAction"),
        ("name", "@84"),
        ("name_label", "@89"),
        ("input", "@86"),
        ("rename", "@88"),
        ("share_label", "@79"),
        ("share_value", "@81"),
        ("share", "@80"),
        ("level", "@7/@11"),
        ("sheet_name", "@7/@13"),
        ("energy_label", "@7/@15"),
        ("energy", "@7/@16"),
        ("experience_label", "@7/@12"),
        ("experience", "@7/_pbXP"),
        ("maturity_label", "@7/@26"),
        ("maturity", "@7/@27"),
        ("love", "@7/@28"),
    ]);
    mount.push(part("sex", "@7/@17"));
    let mut storage = keys(&[
        ("close", "_btnClose"),
        ("title", "_lblTitle"),
        ("stable", "@114"),
        ("pen", "@115"),
        ("to_pen", "@17"),
        ("to_stable", "@18"),
        ("stable_count", "@131"),
        ("pen_count", "@132"),
    ]);
    storage.push(part("other", "@15"));
    let viewer = keys(&[
        ("close", "_btnClose"),
        ("name", "@3/@13"),
        ("level", "@3/@11"),
        ("energy_label", "@3/@15"),
        ("energy", "@3/@16"),
        ("experience_label", "@3/@12"),
        ("experience", "@3/_pbXP"),
        ("maturity_label", "@3/@26"),
        ("maturity", "@3/@27"),
        ("love", "@3/@28"),
    ]);
    vec![
        spec(
            Screen::Crafters,
            "UI_CrafterList",
            keys(&[
                ("close", "_btnClose"),
                ("close2", "_btnClose2"),
                ("job_label", "_lblJob"),
                ("grid", "DataGrid#0"),
                ("combo", "ComboBox#0"),
            ]),
            &[],
        ),
        spec(
            Screen::CrafterCard,
            "UI_CrafterCard",
            keys(&[
                ("close", "_btnClose"),
                ("close2", "_btnClose2"),
                ("message", "_btnPrivateMessage"),
                ("locate", "_btnLocate"),
                ("options", "_lblJobOptions"),
                ("job_label", "_lblJob"),
                ("title", "@23"),
                ("name_label", "@27"),
                ("level_label", "@29"),
                ("name", "@37"),
                ("job", "@38"),
                ("level", "@39"),
                ("map_label", "@24"),
                ("workshop_label", "@25"),
                ("places_label", "@43"),
                ("map", "@40"),
                ("workshop", "@41"),
                ("places", "@44"),
                ("not_free", "_btnNotFree"),
                ("free_if_failed", "_btnFreeIfFailed"),
                ("resources", "_btnRessourcesNeeded"),
                ("not_free_label", "@33"),
                ("free_if_failed_label", "@31"),
                ("resources_label", "@35"),
            ]),
            &["@26", "@42"],
        ),
        spec(
            Screen::Recipe,
            "CraftViewerCraftItem",
            {
                let mut v = keys(&[("name", "@5"), ("summary", "@21"), ("result", "_ctrItemIcon")]);
                for n in 0..8 {
                    v.push(part(&format!("ingredient{n}"), &format!("_ctr{n}")));
                }
                v
            },
            &[],
        ),
        spec(
            Screen::SecureCraft,
            "UI_SecureCraft",
            secure,
            &[
                "@59",
                "@60",
                "@62",
                "_cgPay",
                "@67",
                "@70",
                "@71",
                "@72",
                "_cgPayIfSuccess",
                "@78",
                "@81",
                "@84",
                "@85",
                "@11/_pbEthereal",
                "@11/_ldrTwoHanded",
                "_mcFiligrane",
                "@29",
                "@30",
            ],
        ),
        spec(
            Screen::Forge,
            "UI_ForgemagusCraft",
            forge,
            &[
                "@16/_pbEthereal",
                "@16/_ldrTwoHanded",
                "@57",
                "_btnFilterNonEquipement",
                "_btnFilterEquipement",
                "_btnFilterRessoureces",
                "_btnFilterSoul",
                "_btnFilterRunes",
                "_btnFilterCards",
                "_cbTypes",
            ],
        ),
        spec(Screen::GuildCreate, "UI_CreateGuild", guild_create, &[]),
        spec(Screen::GuildMember, "UI_GuildMemberInfos", member, &["@27", "@39", "@48"]),
        spec(Screen::HouseRights, "UI_GuildHouseRights", rights, &["@8"]),
        spec(Screen::Collector, "UI_TaxCollectorStorage", collector, &["@40"]),
        spec(
            Screen::HouseSale,
            "UI_HouseSale",
            keys(&[
                ("price", "_txtPrice"),
                ("validate", "_btnValidate"),
                ("cancel", "_btnCancel"),
                ("close", "_btnClose"),
                ("label", "@11"),
                ("text", "@16"),
            ]),
            &[],
        ),
        spec(
            Screen::Mount,
            "UI_Mount",
            mount,
            &["@7/_btnTabGeneral", "@7/_btnTabStats", "@7/_btnTabCapacities", "@7/_btnTabEffects"],
        ),
        spec(Screen::MountStorage, "UI_MountStorage", storage, &["@19", "@43", "@133", "@134", "@139", "@14"]),
        spec(
            Screen::MountSale,
            "UI_MountParkSale",
            keys(&[
                ("price", "_txtPrice"),
                ("validate", "_btnValidate"),
                ("cancel", "_btnCancel"),
                ("close", "_btnClose"),
                ("label", "@40"),
                ("text", "@46"),
            ]),
            &[],
        ),
        spec(Screen::MountViewer, "UI_MountViewer", viewer, &[]),
        spec(Screen::MountAncestors, "UI_MountAncestorsViewer", keys(&[]), &[]),
    ]
}

// ---------------------------------------------------------------- the book of artisans

/// An artisan of the book (`EJ+<job>;<id>;<name>;<level>;<map>;<in workshop>;<class>;<sex>;<colors>;<accessories>;
/// <options>,<places>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crafter {
    pub job: u32,
    pub id: i64,
    pub name: String,
    pub level: u32,
    pub map: String,
    pub in_workshop: bool,
    pub options: u32,
    pub places: u32,
}

/// Reads a line of the book; none when it is not one.
pub fn crafter(line: &str) -> Option<Crafter> {
    let f: Vec<&str> = line.trim_start_matches('+').split(';').collect();
    let (options, places) = f.get(10)?.split_once(',').unwrap_or((f.get(10)?, "0"));
    Some(Crafter {
        job: f.first()?.parse().ok()?,
        id: f.get(1)?.parse().ok()?,
        name: (*f.get(2)?).to_owned(),
        level: f.get(3)?.parse().ok()?,
        map: (*f.get(4)?).to_owned(),
        in_workshop: *f.get(5)? == "1",
        options: options.parse().unwrap_or(0),
        places: places.parse().unwrap_or(0),
    })
}

/// The list of artisans: the job the combo keeps (all when none), the row picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CraftersView {
    pub job: Option<u32>,
    pub picked: Option<usize>,
}

/// The artisans of the book the combo lets through.
pub fn visible_crafters(game: &GameState, job: Option<u32>) -> Vec<Crafter> {
    game.book.iter().filter_map(|l| crafter(l)).filter(|c| job.is_none_or(|j| c.job == j)).collect()
}

/// The jobs of the book, ascending: what the combo goes through.
pub fn book_jobs(game: &GameState) -> Vec<u32> {
    let mut v: Vec<u32> = game.book.iter().filter_map(|l| crafter(l)).map(|c| c.job).collect();
    v.sort_unstable();
    v.dedup();
    v
}

// ---------------------------------------------------------------- state of the screens

/// The creation of a guild: the name typed, the four numbers of the emblem (background, its color, symbol, its color)
/// and the tab of the list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildCreateForm {
    pub name: String,
    pub emblem: [u32; 4],
    pub symbols: bool,
}

/// The card of a member being edited: who, the rank, the share of the experience and the rights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberEdit {
    pub member: i64,
    pub rank: u32,
    pub share: u32,
    pub rights: u32,
}

/// How many emblems a list holds at most.
pub const EMBLEMS: usize = 16;

/// The sheet of the mount shown (the worn one, or the one asked) and what is being typed on it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MountView {
    pub name: String,
    pub focus: bool,
    /// The share of the experience that goes to the mount, in percent.
    pub share: u32,
    pub picked_stable: Option<usize>,
    pub picked_pen: Option<usize>,
}

/// The screens of this module, measured, with their state.
#[derive(Debug, Clone, Default)]
pub struct WindowUi {
    pub crafters: CraftersView,
    /// The recipe the card shows, in the list of the open workbench.
    pub recipe: usize,
    pub guild_create: GuildCreateForm,
    pub member: Option<MemberEdit>,
    pub house_rights: u32,
    pub collector_picked: Option<usize>,
    pub price: String,
    pub mount: MountView,
    /// The sale panel of the state has been opened here (it opens again only after the state closed it).
    sale_seen: bool,
    open: Vec<Screen>,
    places: Vec<Place<Screen>>,
}

impl WindowUi {
    /// Measures the screens in the pack. A screen the pack lacks is just not drawn.
    pub fn from_pack(rec: &mut Resources) -> Self {
        let mut places = Vec::new();
        for spec in &specs() {
            let origin = match spec.screen {
                // the card of a recipe sits above the bottom of the screen, at the left
                Screen::Recipe => (20.0, HEIGHT as f32 - 80.0),
                _ => centred(rec, spec.template),
            };
            if let Some(p) = Place::measure(rec, spec, origin) {
                places.push(p);
            }
        }
        WindowUi { places, ..WindowUi::default() }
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

    /// Opens a screen on top (a screen the pack has no mold for does not open).
    pub fn open(&mut self, screen: Screen) {
        if self.place(screen).is_none() {
            return;
        }
        match screen {
            Screen::GuildCreate => self.guild_create = GuildCreateForm::default(),
            Screen::HouseSale | Screen::MountSale => self.price.clear(),
            Screen::Collector => self.collector_picked = None,
            _ => {}
        }
        self.close(screen);
        self.open.push(screen);
    }

    pub fn close(&mut self, screen: Screen) {
        self.open.retain(|s| *s != screen);
    }

    pub fn toggle(&mut self, screen: Screen) {
        if self.is_open(screen) {
            self.close(screen);
        } else {
            self.open(screen);
        }
    }

    /// Opens the card of a member for editing: the rank, the share and the rights as the guild list holds them.
    pub fn open_member(&mut self, member: &GuildMember) {
        let field = |n: usize| member.fields.get(n).and_then(|x| x.parse::<u32>().ok()).unwrap_or(0);
        self.member =
            Some(MemberEdit { member: member.id().unwrap_or(0), rank: field(4), share: field(6), rights: field(7) });
        self.open(Screen::GuildMember);
    }

    /// Opens the card of the recipe in row `index` of the workbench.
    pub fn open_recipe(&mut self, index: usize) {
        self.recipe = index;
        self.open(Screen::Recipe);
    }

    /// What the server says opens or closes: the house window, the rights of a house of the guild, the stable, the
    /// description of a mount and the sale of a paddock.
    pub fn message(&mut self, message: &S, game: &GameState) {
        match message {
            S::House(t) if t.starts_with("CK") || t.starts_with("SK") => self.open(Screen::HouseSale),
            S::House(t) if t == "V" => self.close(Screen::HouseSale),
            S::House(t) if t.starts_with('G') => {
                // `G<house>;<guild>;<emblem>;<rights>`
                self.house_rights = t.split(';').nth(3).and_then(|r| r.parse().ok()).unwrap_or(0);
                self.open(Screen::HouseRights);
            }
            S::StableOpened(_) => self.open(Screen::MountStorage),
            S::ExchangeEnded(_) => {
                self.close(Screen::MountStorage);
                self.close(Screen::SecureCraft);
                self.close(Screen::Forge);
                self.close(Screen::Collector);
            }
            S::MountDescription(_) => self.open(Screen::MountViewer),
            S::MountPanelClosed => self.close(Screen::MountSale),
            S::GuildCreateAnswer(_) | S::GuildPanelClose => self.close(Screen::GuildCreate),
            _ => {}
        }
        self.sync(game);
    }

    /// Opens what the state says is open and no message told: the sale of a paddock.
    pub fn sync(&mut self, game: &GameState) {
        if !game.mounts.sale_open {
            self.sale_seen = false;
        } else if !self.sale_seen {
            self.sale_seen = true;
            self.open(Screen::MountSale);
        }
    }

    /// The screen the keys go to: the topmost one with a field to type in.
    fn typing(&self) -> Option<Screen> {
        self.open.iter().rev().copied().find(|s| match s {
            Screen::GuildCreate | Screen::HouseSale | Screen::MountSale => true,
            Screen::Mount => self.mount.focus,
            _ => false,
        })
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
            Some(Screen::GuildCreate) if self.guild_create.name.chars().count() < 24 => self.guild_create.name.push(c),
            Some(Screen::HouseSale | Screen::MountSale) if c.is_ascii_digit() && self.price.len() < 12 => {
                self.price.push(c)
            }
            Some(Screen::Mount) if self.mount.name.chars().count() < 24 => self.mount.name.push(c),
            _ => {}
        }
    }

    pub fn backspace(&mut self) {
        match self.typing() {
            Some(Screen::GuildCreate) => {
                self.guild_create.name.pop();
            }
            Some(Screen::HouseSale | Screen::MountSale) => {
                self.price.pop();
            }
            Some(Screen::Mount) => {
                self.mount.name.pop();
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ drawing helpers

    fn icon(rec: &mut Resources, model: u32, side: f32) -> Vec<Piece> {
        crate::windows::item_icon(rec, model, side).into_iter().collect()
    }

    fn model_of(game: &GameState, t: &TradeItem) -> Option<u32> {
        t.model.or_else(|| game.items.get(&t.item).map(|i| i.model))
    }

    fn offer_cells(rec: &mut Resources, game: &GameState, items: &[TradeItem], side: f32) -> Vec<Cell> {
        items
            .iter()
            .map(|t| Cell {
                pieces: Self::model_of(game, t).map(|m| Self::icon(rec, m, side)).unwrap_or_default(),
                label: if t.quantity > 1 { t.quantity.to_string() } else { String::new() },
                selected: false,
            })
            .collect()
    }

    fn bag_cells(rec: &mut Resources, game: &GameState, side: f32) -> Vec<Cell> {
        bag_order(game)
            .into_iter()
            .map(|i| Cell {
                pieces: Self::icon(rec, i.model, side),
                label: if i.quantity > 1 { i.quantity.to_string() } else { String::new() },
                selected: false,
            })
            .collect()
    }

    /// What I put on the bench: the ingredients of the workbench or, in a trade, what I offer.
    fn mine(game: &GameState) -> Vec<TradeItem> {
        match (&game.craft, &game.trade) {
            (Some(c), _) => c.ingredients.clone(),
            (None, Some(t)) => t.mine.clone(),
            _ => Vec::new(),
        }
    }

    fn job_name(rec: &Resources, job: u32) -> String {
        rec.lang.jobs.get(&job).cloned().unwrap_or_else(|| texts::unknown_text(job))
    }

    fn bar(f: &mut Fills, place: &Place<Screen>, key: &str, (now, max): (i64, i64)) {
        place.set(f, key, Fill::Gauge(if max > 0 { now as f32 / max as f32 } else { 0.0 }));
    }

    /// The fills of a mount sheet (the worn mount, or the one described), under `prefix`-less keys of the place.
    fn sheet_fills(f: &mut Fills, place: &Place<Screen>, sheet: Option<&MountSheet>) {
        place.set(f, "energy_label", Fill::Text(texts::MOUNT_ENERGY.to_owned()));
        place.set(f, "experience_label", Fill::Text(texts::MOUNT_EXPERIENCE.to_owned()));
        place.set(f, "maturity_label", Fill::Text(texts::MOUNT_MATURITY.to_owned()));
        let Some(s) = sheet else {
            place.set(f, "name", Fill::Text(texts::MOUNT_NONE.to_owned()));
            place.set(f, "sheet_name", Fill::Text(texts::MOUNT_NONE.to_owned()));
            return;
        };
        place.set(f, "name", Fill::Text(s.name.clone()));
        place.set(f, "sheet_name", Fill::Text(s.name.clone()));
        place.set(f, "level", Fill::Text(texts::mount_level(s.level)));
        Self::bar(f, place, "energy", s.energy);
        Self::bar(f, place, "maturity", s.maturity);
        Self::bar(f, place, "love", s.love);
        let (now, floor, ceiling) = s.experience;
        Self::bar(f, place, "experience", (now - floor, ceiling - floor));
    }

    // ------------------------------------------------------------ drawing

    fn draw_crafters(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let rows = visible_crafters(game, self.crafters.job);
        let mut f = place.base_fills();
        place.set(&mut f, "job_label", Fill::Text(texts::CRAFTERS_JOB.to_owned()));
        if let Some(j) = self.crafters.job {
            place.set(&mut f, "combo", Fill::Text(Self::job_name(rec, j)));
        }
        let cells: Vec<Fills> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let texts_of_row = [
                    ("@13", r.name.clone()),
                    ("@15", r.level.to_string()),
                    ("@16", Self::job_name_of(&rec.lang.jobs, r.job)),
                    ("@17", texts::crafter_map(&r.map)),
                    ("@14", (if r.in_workshop { texts::YES } else { texts::NO }).to_owned()),
                    ("@18", r.options.to_string()),
                    ("@19", r.places.to_string()),
                ];
                let mut row = Fills::default();
                for (sel, t) in texts_of_row {
                    if let Some(p) = template::resolve(rec, "CraferListItem", sel) {
                        row.set(&p, Fill::Text(t));
                    }
                }
                if self.crafters.picked == Some(i) {
                    if let Some(p) = template::resolve(rec, "CraferListItem", "@13") {
                        row.set(&p, Fill::Selected);
                    }
                }
                row
            })
            .collect();
        place.set(&mut f, "grid", Fill::Rows(cells));
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn job_name_of(jobs: &std::collections::BTreeMap<u32, String>, job: u32) -> String {
        jobs.get(&job).cloned().unwrap_or_else(|| texts::unknown_text(job))
    }

    fn picked_crafter(&self, game: &GameState) -> Option<Crafter> {
        visible_crafters(game, self.crafters.job).into_iter().nth(self.crafters.picked?)
    }

    fn draw_card(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        let who = self.picked_crafter(game);
        place.set(&mut f, "title", Fill::Text(texts::CRAFTER_CARD_TITLE.to_owned()));
        place.set(&mut f, "options", Fill::Text(texts::CRAFTER_OPTIONS.to_owned()));
        place.set(&mut f, "job_label", Fill::Text(texts::CRAFTERS_JOB.to_owned()));
        place.set(&mut f, "name_label", Fill::Text(texts::CRAFTER_NAME.to_owned()));
        place.set(&mut f, "level_label", Fill::Text(texts::CRAFTER_LEVEL.to_owned()));
        place.set(&mut f, "map_label", Fill::Text(texts::CRAFTER_MAP.to_owned()));
        place.set(&mut f, "workshop_label", Fill::Text(texts::CRAFTER_WORKSHOP.to_owned()));
        place.set(&mut f, "places_label", Fill::Text(texts::CRAFTER_PLACES.to_owned()));
        place.set(&mut f, "message", Fill::Text(texts::CRAFTER_MESSAGE.to_owned()));
        place.set(&mut f, "locate", Fill::Text(texts::CRAFTER_LOCATE.to_owned()));
        place.set(&mut f, "close2", Fill::Text(texts::CLOSE_BUTTON.to_owned()));
        let labels = [texts::CRAFTER_NOT_FREE, texts::CRAFTER_FREE_IF_FAILED, texts::CRAFTER_RESOURCES_NEEDED];
        for ((bit, key), text) in CRAFTER_OPTIONS.iter().zip(labels) {
            place.set(&mut f, &format!("{key}_label"), Fill::Text(text.to_owned()));
            let on = who.as_ref().is_some_and(|w| w.options & bit != 0);
            place.set(&mut f, key, if on { Fill::Pressed } else { Fill::Released });
        }
        if let Some(w) = &who {
            place.set(&mut f, "name", Fill::Text(w.name.clone()));
            place.set(&mut f, "job", Fill::Text(Self::job_name(rec, w.job)));
            place.set(&mut f, "level", Fill::Text(w.level.to_string()));
            place.set(&mut f, "map", Fill::Text(texts::crafter_map(&w.map)));
            place.set(&mut f, "workshop", Fill::Text((if w.in_workshop { texts::YES } else { texts::NO }).to_owned()));
            place.set(&mut f, "places", Fill::Text(w.places.to_string()));
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_recipe(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let Some(panel) = CraftPanel::build(game, &rec.lang) else { return };
        let Some(recipe) = panel.recipes.get(self.recipe) else { return };
        let mut f = place.base_fills();
        place.set(&mut f, "name", Fill::Text(recipe.name.clone()));
        place.set(&mut f, "summary", Fill::Text(texts::recipe_card(recipe.ingredients.len())));
        place.set(&mut f, "result", Fill::Pieces(Self::icon(rec, recipe.item, 18.0)));
        for n in 0..8 {
            let key = format!("ingredient{n}");
            match recipe.ingredients.get(n) {
                Some(i) => {
                    place.set(&mut f, &key, Fill::Pieces(Self::icon(rec, i.model, 20.0)));
                }
                None => {
                    place.set(&mut f, &key, Fill::Hidden);
                    if n > 0 {
                        if let Some(p) = template::resolve(rec, place.template, &format!("_lblPlus{n}")) {
                            f.set(&p, Fill::Hidden);
                        }
                    }
                }
            }
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    /// The art under every cell of a grid and over the picked ones.
    fn grid_art(c: &mut Scene, rec: &mut Resources, mold: &str, r: (f32, f32, f32, f32), cells: usize, depth: i64) {
        let columns = template::grid_columns(r.2, r.3).max(1) as usize;
        let side = r.2 / columns as f32;
        for i in 0..cells {
            let at = (r.0 + (i % columns) as f32 * side, r.1 + (i / columns) as f32 * side);
            template::draw(c, rec, mold, at, &Fills::default(), depth);
        }
    }

    fn draw_secure(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::SECURE_CRAFT_TITLE.to_owned()));
        place.set(&mut f, "ready", Fill::Text(texts::SECURE_CRAFT_READY.to_owned()));
        place.set(&mut f, "validate", Fill::Text(texts::SECURE_CRAFT_READY.to_owned()));
        place.set(&mut f, "cancel", Fill::Text(texts::CANCEL.to_owned()));
        place.set(&mut f, "message", Fill::Text(texts::CRAFTER_MESSAGE.to_owned()));
        let kamas = game.stats.as_ref().and_then(|s| s.kamas()).unwrap_or_default();
        place.set(&mut f, "kamas", Fill::Text(kamas.to_string()));
        let (mine, theirs) = (Self::mine(game), game.trade.as_ref().map(|t| t.theirs.clone()).unwrap_or_default());
        place.set(&mut f, "local", Fill::Cells(Self::offer_cells(rec, game, &mine, 28.0)));
        place.set(&mut f, "theirs", Fill::Cells(Self::offer_cells(rec, game, &theirs, 28.0)));
        place.set(&mut f, "bag", Fill::Cells(Self::bag_cells(rec, game, 24.0)));
        // the viewer inside the window holds nothing here: its list is hidden
        place.set(&mut f, "list", Fill::Hidden);
        template::draw(c, rec, place.template, place.origin, &f, depth);
        if let Some(r) = place.rect("local") {
            Self::grid_art(c, rec, "UI_SecureCraftGridBackground", r, mine.len().max(1), depth - 1);
            Self::grid_art(c, rec, "UI_SecureCraftGridHighlight", r, mine.len(), depth + 1);
        }
        if let Some(r) = place.rect("bag") {
            Self::grid_art(c, rec, "UI_SecureCraftGridBackground", r, bag_order(game).len(), depth - 1);
        }
    }

    fn draw_forge(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        let mine = Self::mine(game);
        place.set(&mut f, "title", Fill::Text(texts::FORGE_TITLE.to_owned()));
        place.set(&mut f, "item_label", Fill::Text(texts::FORGE_ITEM.to_owned()));
        place.set(&mut f, "rune_label", Fill::Text(texts::FORGE_RUNE.to_owned()));
        place.set(&mut f, "make", Fill::Text(texts::FORGE_MAKE.to_owned()));
        place.set(&mut f, "clear", Fill::Text(texts::FORGE_CLEAR.to_owned()));
        let kamas = game.stats.as_ref().and_then(|s| s.kamas()).unwrap_or_default();
        place.set(&mut f, "kamas", Fill::Text(kamas.to_string()));
        if let Some(last) = game.craft.as_ref().and_then(|c| c.last) {
            place.set(&mut f, "result", Fill::Text(texts::craft_notice(last).to_owned()));
        }
        // the first thing on the bench is the item; the second is the rune
        let at = |n: usize| mine.get(n).and_then(|t| Self::model_of(game, t));
        if let Some(m) = at(0) {
            place.set(&mut f, "item", Fill::Pieces(Self::icon(rec, m, 44.0)));
            if let Some(name) = rec.lang.items.items.get(&m).map(|i| i.name.clone()) {
                place.set(&mut f, "name", Fill::Text(name));
            }
        }
        if let Some(m) = at(1) {
            place.set(&mut f, "rune", Fill::Pieces(Self::icon(rec, m, 44.0)));
        }
        place.set(&mut f, "local", Fill::Cells(Self::offer_cells(rec, game, &mine, 28.0)));
        place.set(&mut f, "bag", Fill::Cells(Self::bag_cells(rec, game, 28.0)));
        place.set(&mut f, "list", Fill::Hidden);
        template::draw(c, rec, place.template, place.origin, &f, depth);
        for (key, picked) in [("item", at(0).is_some()), ("rune", at(1).is_some()), ("signature", false)] {
            let Some(r) = place.rect(key) else { continue };
            template::draw(c, rec, "UI_ForgemagusContainerBackground", (r.0, r.1), &Fills::default(), depth + 1);
            if picked {
                template::draw(c, rec, "UI_ForgemagusContainerHighlight", (r.0, r.1), &Fills::default(), depth + 2);
            }
        }
    }

    fn draw_guild_create(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        let g = &self.guild_create;
        let mut f = place.base_fills();
        place.set(&mut f, "name_label", Fill::Text(texts::GUILD_NAME.to_owned()));
        place.set(&mut f, "emblem_label", Fill::Text(texts::GUILD_EMBLEM.to_owned()));
        place.set(&mut f, "colors_label", Fill::Text(texts::GUILD_COLORS.to_owned()));
        place.set(&mut f, "create", Fill::Text(texts::GUILD_CREATE.to_owned()));
        place.set(&mut f, "cancel", Fill::Text(texts::CANCEL.to_owned()));
        place.set(&mut f, "tab_back", Fill::Text(texts::GUILD_BACK.to_owned()));
        place.set(&mut f, "tab_up", Fill::Text(texts::GUILD_SYMBOL.to_owned()));
        place.set(&mut f, "tab_back", if g.symbols { Fill::Released } else { Fill::Pressed });
        place.set(&mut f, "tab_up", if g.symbols { Fill::Pressed } else { Fill::Released });
        place.set(&mut f, "input", Fill::Text(g.name.clone()));
        place.set(&mut f, "input", Fill::Focused);
        let picked = g.emblem[if g.symbols { 2 } else { 0 }] as usize;
        let cells =
            (1..=EMBLEMS).map(|n| Cell { pieces: Vec::new(), label: n.to_string(), selected: picked == n }).collect();
        place.set(&mut f, "grid", Fill::Cells(cells));
        template::draw(c, rec, place.template, place.origin, &f, depth);
        if let Some(r) = place.rect("emblem") {
            template::draw(c, rec, "Emblem", (r.0, r.1), &Fills::default(), depth + 1);
        }
    }

    fn draw_member(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let Some(e) = &self.member else { return };
        let who = game.guild.as_ref().and_then(|g| g.members.iter().find(|m| m.id() == Some(e.member)));
        let mut f = place.base_fills();
        place.set(&mut f, "name", Fill::Text(who.map_or_else(String::new, |m| m.name().to_owned())));
        place.set(&mut f, "rank", Fill::Text(texts::member_rank(e.rank)));
        place.set(&mut f, "share_label", Fill::Text(texts::MEMBER_SHARE.to_owned()));
        place.set(&mut f, "share_value", Fill::Text(texts::member_share(e.share)));
        place.set(&mut f, "rights_label", Fill::Text(texts::MEMBER_RIGHTS.to_owned()));
        place.set(&mut f, "modify", Fill::Text(texts::MEMBER_MODIFY.to_owned()));
        place.set(&mut f, "cancel", Fill::Text(texts::CANCEL.to_owned()));
        for (n, (bit, _, _)) in MEMBER_RIGHTS.iter().enumerate() {
            place.set(&mut f, &format!("right_label{n}"), Fill::Text(texts::MEMBER_RIGHT_NAMES[n].to_owned()));
            let on = e.rights & 1 != 0 || e.rights & bit != 0;
            place.set(&mut f, &format!("right{n}"), if on { Fill::Pressed } else { Fill::Released });
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_house_rights(
        &self,
        c: &mut Scene,
        rec: &mut Resources,
        game: &GameState,
        place: &Place<Screen>,
        depth: i64,
    ) {
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::HOUSE_RIGHTS_TITLE.to_owned()));
        let guild = game.house.panel.as_ref().map(|p| p.guild.clone()).unwrap_or_default();
        place.set(
            &mut f,
            "text",
            Fill::Text(if guild.is_empty() { texts::HOUSE_RIGHTS_TEXT.to_owned() } else { guild }),
        );
        place.set(&mut f, "validate", Fill::Text(texts::OK.to_owned()));
        place.set(&mut f, "cancel", Fill::Text(texts::CANCEL.to_owned()));
        for (n, g) in texts::HOUSE_RIGHT_GROUPS.iter().enumerate() {
            place.set(&mut f, &format!("group{n}"), Fill::Text((*g).to_owned()));
        }
        for (n, (bit, _, _)) in HOUSE_RIGHTS.iter().enumerate() {
            place.set(&mut f, &format!("right_label{n}"), Fill::Text(texts::HOUSE_RIGHT_ROWS[n].to_owned()));
            place.set(
                &mut f,
                &format!("right{n}"),
                if self.house_rights & bit != 0 { Fill::Pressed } else { Fill::Released },
            );
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_collector(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "take", Fill::Text(texts::COLLECTOR_TAKE.to_owned()));
        let kamas = game.stats.as_ref().and_then(|s| s.kamas()).unwrap_or_default();
        place.set(&mut f, "kamas", Fill::Text(kamas.to_string()));
        place.set(&mut f, "collector_kamas", Fill::Text("0".to_owned()));
        template::draw(c, rec, place.template, place.origin, &f, depth);
        // the left list holds the collectors of the guild; the right one, the bag
        if let Some((x, y, _, h)) = place.rect("list") {
            for (i, col) in game.guild_panels.collectors.iter().enumerate() {
                let at_y = y + i as f32 * template::ITEM_ROW;
                if at_y + template::ITEM_ROW > y + h {
                    break;
                }
                let mut r = Fills::default();
                if let Some(p) = template::resolve(rec, "ListInventoryViewerItemNoPrice", "_ldrIcon") {
                    r.set(&p, Fill::Hidden);
                }
                if let Some(p) = template::resolve(rec, "ListInventoryViewerItemNoPrice", "Label#0") {
                    r.set(&p, Fill::Text(texts::collector_row(&col.placed_by, col.coordinates.0, col.coordinates.1)));
                    if self.collector_picked == Some(i) {
                        r.set(&p, Fill::Selected);
                    }
                }
                template::draw(c, rec, "ListInventoryViewerItemNoPrice", (x + 2.0, at_y), &r, depth + 1);
            }
        }
        if let Some((x, y, _, h)) = place.rect("bag") {
            for (i, item) in bag_order(game).iter().enumerate() {
                let at_y = y + i as f32 * template::ITEM_ROW;
                if at_y + template::ITEM_ROW > y + h {
                    break;
                }
                let mut r = Fills::default();
                if let Some(p) = template::resolve(rec, "ListInventoryViewerItemNoPrice", "_ldrIcon") {
                    r.set(&p, Fill::Pieces(Self::icon(rec, item.model, 14.0)));
                }
                if let Some(p) = template::resolve(rec, "ListInventoryViewerItemNoPrice", "Label#0") {
                    let name = rec
                        .lang
                        .items
                        .items
                        .get(&item.model)
                        .map_or_else(|| texts::unknown_text(item.model), |m| m.name.clone());
                    r.set(&p, Fill::Text(texts::item_row(&name, item.quantity, false)));
                }
                template::draw(c, rec, "ListInventoryViewerItemNoPrice", (x + 2.0, at_y), &r, depth + 1);
            }
        }
        if let Some(r) = place.rect("weight") {
            let mut w = Fills::default();
            if let Some(p) = template::resolve(rec, "PlayerWeight", "ProgressBar#0") {
                w.set(&p, Fill::Gauge(crate::inventory_panel::InventoryPanel::build(game, &rec.lang.items).load()));
            }
            template::draw(c, rec, "PlayerWeight", (r.0, r.1), &w, depth + 1);
        }
    }

    fn draw_house_sale(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let (house, price) = game.house.open.unwrap_or((0, 0));
        let mut f = place.base_fills();
        place.set(&mut f, "label", Fill::Text(texts::SALE_PRICE.to_owned()));
        place.set(&mut f, "text", Fill::Text(texts::house_sale_text(house, price)));
        place.set(&mut f, "price", Fill::Text(self.price.clone()));
        place.set(&mut f, "price", Fill::Focused);
        place.set(&mut f, "validate", Fill::Text(texts::OK.to_owned()));
        place.set(&mut f, "cancel", Fill::Text(texts::CANCEL.to_owned()));
        // the indoor panel of the house stands behind the window
        template::draw(c, rec, "UI_HouseIndoor", place.origin, &Fills::default(), depth - 1);
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_mount(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let sheet = game.mounts.equipped.as_deref().and_then(mount_panels::sheet);
        let mut f = place.base_fills();
        Self::sheet_fills(&mut f, place, sheet.as_ref());
        place.set(&mut f, "name_label", Fill::Text(texts::MOUNT_NAME.to_owned()));
        place.set(&mut f, "input", Fill::Text(self.mount.name.clone()));
        if self.mount.focus {
            place.set(&mut f, "input", Fill::Focused);
        }
        place.set(&mut f, "share_label", Fill::Text(texts::MOUNT_SHARE.to_owned()));
        place.set(&mut f, "share_value", Fill::Text(texts::member_share(self.mount.share)));
        place.set(&mut f, "ride", Fill::Text(texts::MOUNT_RIDE.to_owned()));
        template::draw(c, rec, place.template, place.origin, &f, depth);
        // the weight bar of the mount under its sheet
        if let Some(r) = place.rect("bag") {
            let mut w = Fills::default();
            if let Some(p) = template::resolve(rec, "MountWeight", "ProgressBar#0") {
                w.set(&p, Fill::Gauge(sheet.as_ref().map_or(0.0, |s| s.energy.0 as f32 / s.energy.1.max(1) as f32)));
            }
            template::draw(c, rec, "MountWeight", (r.0 - 80.0, r.1 + 6.0), &w, depth + 1);
        }
    }

    fn mount_rows(
        rec: &mut Resources,
        packets: &[String],
        picked: Option<usize>,
        at: (f32, f32),
        depth: i64,
        c: &mut Scene,
    ) {
        for (i, p) in packets.iter().enumerate() {
            let Some(s) = mount_panels::sheet(p) else { continue };
            let mut r = Fills::default();
            if let Some(path) = template::resolve(rec, "MountStorageMountItem", "_lbl") {
                r.set(&path, Fill::Text(texts::mount_row(&s.name, s.level)));
                if picked == Some(i) {
                    r.set(&path, Fill::Selected);
                }
            }
            template::draw(c, rec, "MountStorageMountItem", (at.0, at.1 + i as f32 * ROW), &r, depth);
        }
    }

    fn draw_storage(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::MOUNT_STABLE.to_owned()));
        place.set(&mut f, "to_pen", Fill::Text(texts::MOUNT_TO_PEN.to_owned()));
        place.set(&mut f, "to_stable", Fill::Text(texts::MOUNT_TO_STABLE.to_owned()));
        place.set(&mut f, "stable_count", Fill::Text(format!("{} {}", texts::MOUNT_STABLE, game.mounts.stable.len())));
        place.set(&mut f, "pen_count", Fill::Text(format!("{} {}", texts::MOUNT_PEN, game.mounts.pen.len())));
        template::draw(c, rec, place.template, place.origin, &f, depth);
        if let Some(r) = place.rect("stable") {
            Self::mount_rows(rec, &game.mounts.stable, self.mount.picked_stable, (r.0, r.1), depth + 1, c);
        }
        if let Some(r) = place.rect("pen") {
            Self::mount_rows(rec, &game.mounts.pen, self.mount.picked_pen, (r.0, r.1), depth + 1, c);
        }
    }

    fn draw_sale(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "label", Fill::Text(texts::SALE_PRICE.to_owned()));
        place.set(&mut f, "text", Fill::Text(texts::PADDOCK_SALE_TEXT.to_owned()));
        place.set(&mut f, "price", Fill::Text(self.price.clone()));
        place.set(&mut f, "price", Fill::Focused);
        place.set(&mut f, "validate", Fill::Text(texts::OK.to_owned()));
        place.set(&mut f, "cancel", Fill::Text(texts::CANCEL.to_owned()));
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_viewer(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let sheet = game.mounts.viewed.as_deref().and_then(mount_panels::sheet);
        let mut f = place.base_fills();
        Self::sheet_fills(&mut f, place, sheet.as_ref());
        place.set(&mut f, "close", Fill::Text(texts::CLOSE_BUTTON.to_owned()));
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    /// Draws the open screens, each over the one opened before.
    pub fn draw(&self, c: &mut Scene, rec: &mut Resources, game: &GameState) {
        for (i, screen) in self.open.iter().enumerate() {
            let Some(place) = self.place(*screen) else { continue };
            let depth = DEPTH + i as i64 * 8;
            match screen {
                Screen::Crafters => self.draw_crafters(c, rec, game, place, depth),
                Screen::CrafterCard => self.draw_card(c, rec, game, place, depth),
                Screen::Recipe => self.draw_recipe(c, rec, game, place, depth),
                Screen::SecureCraft => self.draw_secure(c, rec, game, place, depth),
                Screen::Forge => self.draw_forge(c, rec, game, place, depth),
                Screen::GuildCreate => self.draw_guild_create(c, rec, place, depth),
                Screen::GuildMember => self.draw_member(c, rec, game, place, depth),
                Screen::HouseRights => self.draw_house_rights(c, rec, game, place, depth),
                Screen::Collector => self.draw_collector(c, rec, game, place, depth),
                Screen::HouseSale => self.draw_house_sale(c, rec, game, place, depth),
                Screen::Mount => self.draw_mount(c, rec, game, place, depth),
                Screen::MountStorage => self.draw_storage(c, rec, game, place, depth),
                Screen::MountSale => self.draw_sale(c, rec, place, depth),
                Screen::MountViewer => self.draw_viewer(c, rec, game, place, depth),
                Screen::MountAncestors => {
                    template::draw(c, rec, place.template, place.origin, &place.base_fills(), depth);
                }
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
            // an open window takes every click inside its box
            if place.contains(x, y) {
                return Some((*screen, String::new()));
            }
        }
        None
    }

    /// Whether a click at the point lands on one of the open screens.
    pub fn takes_click(&self, x: f32, y: f32) -> bool {
        self.screen_at(x, y).is_some()
    }

    fn row_in(place: Option<&Place<Screen>>, key: &str, y: f32) -> Option<usize> {
        let r = place?.rect(key)?;
        (y >= r.1 && y < r.1 + r.3).then(|| ((y - r.1) / ROW) as usize)
    }

    fn cell_in(place: Option<&Place<Screen>>, key: &str, x: f32, y: f32) -> usize {
        let r = place.and_then(|p| p.rect(key)).unwrap_or_default();
        template::grid_cell(r.2, r.3, x - r.0, y - r.1)
    }

    /// What a click on a bench grid asks: a bag cell puts one of the item, an offered cell takes it back.
    fn bench_click(&self, key: &str, cell: usize, game: &GameState) -> Vec<C> {
        match key {
            "bag" => bag_order(game)
                .get(cell)
                .map_or_else(Vec::new, |i| vec![C::TradeItem { add: true, item: i.id, quantity: 1 }]),
            "local" => Self::mine(game)
                .get(cell)
                .map_or_else(Vec::new, |t| vec![C::TradeItem { add: false, item: t.item, quantity: t.quantity }]),
            _ => Vec::new(),
        }
    }

    /// A click: the part under it answers; the requests it makes for the server come back.
    pub fn click(&mut self, x: f32, y: f32, game: &GameState) -> Vec<C> {
        let Some((screen, key)) = self.screen_at(x, y) else { return Vec::new() };
        let place = self.place(screen).cloned();
        let key = key.as_str();
        match (screen, key) {
            // the lists of artisans and the card
            (Screen::Crafters, "close" | "close2") => self.close(screen),
            (Screen::Crafters, "combo") => {
                let jobs = book_jobs(game);
                let next = match self.crafters.job.and_then(|j| jobs.iter().position(|x| *x == j)) {
                    Some(i) => jobs.get(i + 1).copied(),
                    None => jobs.first().copied(),
                };
                self.crafters = CraftersView { job: next, picked: None };
            }
            (Screen::Crafters, "grid") => {
                let n = visible_crafters(game, self.crafters.job).len();
                let row = Self::row_in(place.as_ref(), "grid", y).filter(|r| *r < n);
                let again = row.is_some() && row == self.crafters.picked;
                self.crafters.picked = row;
                if again {
                    self.open(Screen::CrafterCard);
                }
            }
            (Screen::CrafterCard, "close" | "close2") => self.close(screen),
            (Screen::CrafterCard, "message") => {
                self.close(screen);
            }
            (Screen::Recipe, _) => self.close(screen),
            // the bench with a player and the forgemagus bench
            (Screen::SecureCraft | Screen::Forge, "close" | "cancel") => {
                self.close(screen);
                return vec![C::ExchangeLeave];
            }
            (Screen::SecureCraft, "validate" | "ready") | (Screen::Forge, "make") => return vec![C::TradeReady],
            (Screen::Forge, "clear") => {
                return Self::mine(game)
                    .into_iter()
                    .map(|t| C::TradeItem { add: false, item: t.item, quantity: t.quantity })
                    .collect();
            }
            (Screen::SecureCraft | Screen::Forge, "bag" | "local") => {
                let cell = Self::cell_in(place.as_ref(), key, x, y);
                return self.bench_click(key, cell, game);
            }
            // the creation of a guild
            (Screen::GuildCreate, "close" | "cancel") => {
                self.close(screen);
                return vec![C::GuildPanelClose];
            }
            (Screen::GuildCreate, "tab_back") => self.guild_create.symbols = false,
            (Screen::GuildCreate, "tab_up") => self.guild_create.symbols = true,
            (Screen::GuildCreate, "grid") => {
                let cell = Self::cell_in(place.as_ref(), "grid", x, y);
                if cell < EMBLEMS {
                    self.guild_create.emblem[if self.guild_create.symbols { 2 } else { 0 }] = cell as u32 + 1;
                }
            }
            (Screen::GuildCreate, "colors") => {
                let r = place.as_ref().and_then(|p| p.rect("colors")).unwrap_or_default();
                let fraction = if r.2 > 0.0 { ((x - r.0) / r.2).clamp(0.0, 1.0) } else { 0.0 };
                self.guild_create.emblem[if self.guild_create.symbols { 3 } else { 1 }] =
                    (fraction * 16_777_215.0) as u32;
            }
            (Screen::GuildCreate, "create") => {
                let g = self.guild_create.clone();
                if g.name.trim().chars().count() >= 3 && g.emblem[0] > 0 && g.emblem[2] > 0 {
                    self.close(screen);
                    return vec![C::GuildCreate { emblem: g.emblem, name: g.name.trim().to_owned() }];
                }
            }
            // the card of a member
            (Screen::GuildMember, "close" | "cancel") => {
                self.member = None;
                self.close(screen);
            }
            (Screen::GuildMember, "rank") => {
                if let Some(e) = self.member.as_mut() {
                    e.rank = if e.rank >= 9 { 2 } else { e.rank.max(1) + 1 };
                }
            }
            (Screen::GuildMember, "share") => {
                if let Some(e) = self.member.as_mut() {
                    e.share = if e.share >= 90 { 0 } else { e.share + 10 };
                }
            }
            (Screen::GuildMember, k) if k.starts_with("right") && !k.starts_with("right_") => {
                let n: usize = k[5..].parse().unwrap_or(usize::MAX);
                if let (Some(e), Some((bit, _, _))) = (self.member.as_mut(), MEMBER_RIGHTS.get(n)) {
                    let held = if e.rights & 1 != 0 { ALL_MEMBER_RIGHTS } else { e.rights };
                    e.rights = held ^ bit;
                }
            }
            (Screen::GuildMember, "modify") => {
                let Some(e) = self.member.take() else { return Vec::new() };
                self.close(screen);
                return vec![C::GuildPromote {
                    member: e.member,
                    rank: e.rank as i32,
                    share: e.share as i32,
                    rights: e.rights as i32,
                }];
            }
            // the rights of a house of the guild
            (Screen::HouseRights, "close" | "cancel") => self.close(screen),
            (Screen::HouseRights, k) if k.starts_with("right") && !k.starts_with("right_") => {
                let n: usize = k[5..].parse().unwrap_or(usize::MAX);
                if let Some((bit, _, _)) = HOUSE_RIGHTS.get(n) {
                    self.house_rights ^= bit;
                }
            }
            (Screen::HouseRights, "validate") => {
                self.close(screen);
                return vec![C::HouseGuild(self.house_rights.to_string())];
            }
            // the chest of the collectors
            (Screen::Collector, "close") => {
                self.close(screen);
                return vec![C::ExchangeLeave];
            }
            (Screen::Collector, "list") => {
                let n = game.guild_panels.collectors.len();
                self.collector_picked = Self::row_in(place.as_ref(), "list", y).filter(|r| *r < n);
            }
            (Screen::Collector, "take") => {
                let id = self.collector_picked.and_then(|i| game.guild_panels.collectors.get(i)).map(|c| c.id);
                return id.map(C::GuildRemoveCollector).into_iter().collect();
            }
            // the sale of a house
            (Screen::HouseSale, "validate" | "cancel" | "close") => {
                self.close(screen);
                return match window_panels::on_house_sale(key, &self.price) {
                    window_panels::HouseClick::Ask(m) => vec![m],
                    window_panels::HouseClick::Nothing => Vec::new(),
                };
            }
            // the mount sheet
            (Screen::Mount, "close") => self.close(screen),
            (Screen::Mount, "input") => self.mount.focus = true,
            (Screen::Mount, "rename") => {
                self.mount.focus = false;
                let name = std::mem::take(&mut self.mount.name);
                if !name.trim().is_empty() {
                    return vec![C::MountRename(name.trim().to_owned())];
                }
            }
            (Screen::Mount, "ride") => return vec![C::MountRide],
            (Screen::Mount, "share") => {
                self.mount.share = if self.mount.share >= 90 { 0 } else { self.mount.share + 10 };
                return vec![C::MountShare(self.mount.share)];
            }
            // the stable and the pen
            (Screen::MountStorage, "close") => {
                self.close(screen);
                return vec![C::ExchangeLeave];
            }
            (Screen::MountStorage, "stable") => {
                let n = game.mounts.stable.len();
                self.mount.picked_stable = Self::row_in(place.as_ref(), "stable", y).filter(|r| *r < n);
            }
            (Screen::MountStorage, "pen") => {
                let n = game.mounts.pen.len();
                self.mount.picked_pen = Self::row_in(place.as_ref(), "pen", y).filter(|r| *r < n);
            }
            (Screen::MountStorage, "to_pen" | "to_stable") => {
                let to_pen = key == "to_pen";
                let (list, picked) = if to_pen {
                    (&game.mounts.stable, self.mount.picked_stable)
                } else {
                    (&game.mounts.pen, self.mount.picked_pen)
                };
                let id = picked.and_then(|i| list.get(i)).and_then(|p| mount_panels::sheet(p)).map(|s| s.id);
                self.mount.picked_stable = None;
                self.mount.picked_pen = None;
                return id.map(|id| mount_panels::move_mount(to_pen, id)).into_iter().collect();
            }
            // the sale of a paddock
            (Screen::MountSale, "validate" | "cancel" | "close") => {
                self.close(screen);
                let price: u32 = self.price.parse().unwrap_or(0);
                return match mount_panels::on_sale_control(
                    match key {
                        "validate" => mount_panels::SALE_VALIDATE,
                        "cancel" => mount_panels::SALE_CANCEL,
                        _ => mount_panels::CLOSE,
                    },
                    price,
                ) {
                    mount_panels::Click::Ask(m) => vec![m],
                    mount_panels::Click::Close(m) => m.into_iter().collect(),
                    mount_panels::Click::None => Vec::new(),
                };
            }
            (Screen::MountViewer, "close") => self.close(screen),
            _ => {}
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_the_book_reads_job_name_options_and_places() {
        let c = crafter("+2;11;Ana;50;(4,5);1;3;0;;;5,2").unwrap();
        assert_eq!((c.job, c.id, c.name.as_str(), c.level), (2, 11, "Ana", 50));
        assert!(c.in_workshop);
        assert_eq!((c.options, c.places), (5, 2));
        assert!(crafter("+2;11").is_none());
    }

    #[test]
    fn the_book_jobs_are_sorted_and_without_repeats() {
        let mut g = GameState::new(1);
        g.book = ["+11;1;A;1;m;0;0;0;;;0,0", "+2;2;B;1;m;0;0;0;;;0,0", "+11;3;C;1;m;0;0;0;;;0,0"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        assert_eq!(book_jobs(&g), vec![2, 11]);
        assert_eq!(visible_crafters(&g, Some(11)).len(), 2);
        assert_eq!(visible_crafters(&g, None).len(), 3);
    }

    #[test]
    fn the_house_panel_collectors_and_boosts_are_read_from_their_packets() {
        let mut house = window_panels::HouseInfo::default();
        assert!(house.apply(&S::House("CK7|1200".to_owned())));
        assert_eq!(house.open, Some((7, 1200)));
        house.apply(&S::House("G7;Lume;3;10".to_owned()));
        assert_eq!(house.panel.as_ref().map(|p| (p.house, p.rights, p.guild.as_str())), Some((7, 10, "Lume")));
        house.apply(&S::House("G7".to_owned()));
        assert_eq!(house.panel.as_ref().map(|p| p.rights), Some(0));
        house.apply(&S::House("V".to_owned()));
        assert_eq!(house.open, None);
        assert!(!house.apply(&S::MountOff));
        let mut g = window_panels::GuildPanels::default();
        g.apply(&S::GuildCollectors("+5;1,2,Ana,0,,-1,0;abc,3,-4;0;0;45000;7;".to_owned()));
        assert_eq!(g.collectors.len(), 1);
        assert_eq!((g.collectors[0].id, g.collectors[0].coordinates), (5, (3, -4)));
        g.apply(&S::GuildCollectors("null".to_owned()));
        assert!(g.collectors.is_empty());
        g.apply(&S::GuildBoosts("5|2|500|5|1000|100|50|5|12|1000".to_owned()));
        let b = g.boosts.unwrap();
        assert_eq!((b.collectors_allowed, b.collectors_placed, b.pods, b.points), (5, 2, 1000, 12));
    }

    #[test]
    fn a_mount_packet_gives_the_sheet() {
        let s = mount_panels::sheet(
            "7:0:0:,,0:Bix:1:100,0,200:5:1:100:0:100,10000:50,100:80,100:0,-10000,10000:60,10000:-1:0:0:0,240:0,20:",
        )
        .unwrap();
        assert_eq!((s.id, s.name.as_str(), s.level), (7, "Bix", 5));
        assert_eq!((s.experience, s.maturity, s.energy, s.love), ((100, 0, 200), (50, 100), (80, 100), (60, 10000)));
        assert!(mount_panels::sheet("x").is_none());
    }
}
