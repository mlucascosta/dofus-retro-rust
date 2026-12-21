//! Game windows opened from the game bar (C18 and on): stats, spells, inventory, and the rest. Each window is drawn
//! from its pack template when there is one (`UI_StatsJob`, `UI_Spells`, `UI_Inventory`...), with the reserve panel
//! otherwise. Specification: `ESPECIFICACOES/16-interface-do-pacote.md` §4 and `17-personagem.md`.

use crate::fight::FightState;
use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Piece, Scene};
use crate::state::GameState;
use crate::template::{self, Fills};
use crate::texts;
use crate::ui::{Event, Request};
use retro_protocol::ids::Color;
use retro_protocol::ServerMessage as S;

/// Which window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Stats,
    Spells,
    Inventory,
    Quests,
    WorldMap,
    Friends,
    /// The shop of an NPC (opens when the server starts the exchange).
    Shop,
    /// A trade with another player (opens with the request).
    Trade,
    /// The bank of the account (opens when the server starts the exchange).
    Bank,
    /// A workbench (opens when the server answers a crafting skill).
    Craft,
    /// The jobs of the character (opens from the stats window).
    Jobs,
    /// The group: the open invitation, or the members (opens with the invitation).
    Party,
    /// Emotes and turning (opens with a click on the own character).
    Emotes,
    /// The guild: the invitation, or the guild and its members.
    Guild,
}

impl Kind {
    /// Template of the window in the pack.
    pub fn template(self) -> &'static str {
        match self {
            Kind::Stats => "UI_StatsJob",
            Kind::Spells => "UI_Spells",
            Kind::Inventory => "UI_Inventory",
            Kind::Quests => "UI_Quests",
            Kind::WorldMap => "UI_MapExplorer",
            Kind::Friends => "UI_Friends",
            Kind::Shop => "UI_NpcShop",
            Kind::Trade => "UI_Exchange",
            Kind::Bank => "UI_Storage",
            Kind::Craft => "UI_Craft",
            Kind::Jobs => "UI_StatsJob",
            Kind::Party => "UI_Party",
            Kind::Emotes => "UI_Emotes",
            Kind::Guild => "UI_Guild",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Stats => texts::STATS_TITLE,
            Kind::Spells => texts::SPELLS_TITLE,
            Kind::Inventory => texts::INVENTORY_TITLE,
            Kind::Quests => texts::QUESTS_TITLE,
            Kind::WorldMap => texts::WORLD_MAP_TITLE,
            Kind::Friends => texts::FRIENDS_TITLE,
            Kind::Shop => texts::SHOP_TITLE,
            Kind::Trade => texts::TRADE,
            Kind::Bank => texts::BANK_TITLE,
            Kind::Craft => texts::CRAFT_TITLE,
            Kind::Jobs => texts::MY_JOBS,
            Kind::Party => texts::PARTY_TITLE,
            Kind::Emotes => texts::EMOTES_TITLE,
            Kind::Guild => texts::GUILD_TITLE,
        }
    }
}

/// What a window did with an event.
#[derive(Debug, Default)]
pub struct WindowOutput {
    /// Another window to open in the place of this one.
    pub open: Option<Kind>,
    pub close: bool,
    pub requests: Vec<Request>,
}

/// Reserve window box (when the pack has no template).
pub const RESERVE_BOX: (f32, f32, f32, f32) = (150.0, 40.0, 440.0, 380.0);
/// Height of a reserve row.
pub const ROW: f32 = 14.0;

#[derive(Debug, Clone)]
pub struct Window {
    pub kind: Kind,
    /// Selected row (spell, item...).
    pub selected: Option<usize>,
    /// Quest picked in the quest window (by number: the list is sorted in sections, the rows are not stable).
    pub picked_quest: Option<u32>,
    /// Item whose destroy column was clicked once (the second click destroys it).
    pub pending_destroy: Option<u32>,
    /// Item picked in the bag grid (the next click on it wears or uses it).
    pub picked_item: Option<u32>,
    /// In a window with sides, the grid the item was picked in (the same item can be on two sides).
    pub picked_side: Option<u8>,
    /// The tab shown, in a window with tabs (friends: 0 the friends, 1 the enemies).
    pub tab: u8,
    /// The text field of a window drawn from the pack, and whether it has the keyboard.
    pub input: String,
    pub input_focus: bool,
    /// Workbench: the recipe filter, one bit per number of ingredients (bit 0: one ingredient); all on at first.
    pub recipe_filter: u8,
    /// Workbench: the ingredients (model, quantity) of each recipe row as last drawn, for the clicks.
    pub recipe_rows: std::cell::RefCell<Vec<Vec<(u32, u32)>>>,
    /// Job viewer, options tab: the options (bits) and the least ingredients being set, before they are sent.
    pub job_draft: Option<(u32, u32)>,
}

/// Whether a window with a pack template is drawn from it now. A trade is only from the pack once it is open: while
/// it is being asked, the reserve panel shows the question (the original shows a small box of its own).
pub fn from_pack_now(kind: Kind, game: &GameState) -> bool {
    match kind {
        Kind::Trade => game.trade.as_ref().is_some_and(|t| t.open),
        // an invitation to a guild is asked in the reserve panel; the book of the guild is for who is in one
        Kind::Guild => game.guild.is_some() && game.guild_invite.is_none(),
        _ => true,
    }
}

/// Colors of the reserve panel, those of the game's windows (dark taupe title bar, beige body, dark text, orange
/// actions and picked row), so a window without a mold of its own still looks like one of the game's.
const PANEL_BODY: [u8; 4] = [214, 207, 174, 250];
const PANEL_TITLE_BAR: [u8; 4] = [88, 80, 66, 255];
const PANEL_TITLE_TEXT: [u8; 4] = [255, 255, 255, 255];
const PANEL_TEXT: [u8; 4] = [81, 74, 60, 255];
const PANEL_ACTION: [u8; 4] = [204, 92, 20, 255];
const PANEL_PICKED: [u8; 4] = [238, 160, 80, 255];

/// Width of each of the two action columns of the reserve panel, at its right edge.
pub const ACTION_COLUMN: f32 = 80.0;

impl Window {
    pub fn open(kind: Kind, game: &mut GameState) -> (Window, Vec<Request>) {
        // the quest window asks for the list every time it opens
        use retro_protocol::ClientMessage as C;
        let ask = match kind {
            Kind::Quests => vec![C::QuestList],
            // the friends window asks for both lists every time it opens
            // the guild window asks for the guild in general and its members
            Kind::Guild if game.guild.is_some() => vec![C::GuildInfo('G'), C::GuildInfo('M')],
            Kind::Friends => vec![C::FriendList { enemy: false }, C::FriendList { enemy: true }],
            _ => vec![],
        };
        let ask = ask.into_iter().map(Request::Send).collect();
        let w = Window {
            kind,
            selected: None,
            picked_quest: None,
            pending_destroy: None,
            picked_item: None,
            picked_side: None,
            tab: 0,
            input: String::new(),
            input_focus: false,
            recipe_filter: u8::MAX,
            recipe_rows: Default::default(),
            job_draft: None,
        };
        (w, ask)
    }

    /// Rows shown by the reserve panel and clickable.
    pub fn rows(&self, game: &GameState, rec: Option<&Resources>) -> Vec<String> {
        crate::character::rows(self.kind, game, rec, self.picked_quest)
    }

    /// Handles an event; `None` when the event is not for the window (outside it).
    pub fn event(
        &mut self,
        e: &Event,
        game: &mut GameState,
        layout: Option<&crate::ui::ScreenLayout>,
    ) -> Option<WindowOutput> {
        use crate::ui::Role;
        // the recipe panel of the workbench (drawn beside the template): its filter boxes and its rows
        if let (Some(_), Event::Click { x, y }, Kind::Craft) = (layout, e, self.kind) {
            if let Some(out) = crate::character::recipe_panel_click(self, game, *x, *y) {
                return Some(out);
            }
        }
        // the job viewer drawn in the sheet: its tabs, the recipe filter and the options
        if let (Some(_), Event::Click { x, y }, Kind::Jobs) = (layout, e, self.kind) {
            if let Some(out) = crate::character::job_viewer_click(self, game, *x, *y) {
                return Some(out);
            }
        }
        // a window drawn from the pack: the click goes to the topmost role under it
        if let (Some(l), Event::Click { x, y }) = (layout, e) {
            // a click on the list: the row, and inside it the "+" or the row itself
            let list = l.widgets.iter().find(|(r, _)| *r == Role::Rows).map(|(_, w)| *w);
            if let (Some(g), Some(rows)) = (list.filter(|g| g.contains(*x, *y)), &l.row) {
                let row = ((*y - g.y) / rows.height.max(1.0)).floor() as usize;
                let (rx, ry) = (*x - g.x, *y - g.y - row as f32 * rows.height);
                let raise = rows.widgets.iter().any(|(r, w)| *r == Role::RowRaise && w.contains(rx, ry));
                if self.kind == Kind::Friends {
                    return Some(crate::character::friend_list_click(self, game, row, raise));
                }
                return Some(crate::character::row_click(self, game, row, u8::from(raise)));
            }
            // the buttons come before the panel and the texts they sit on
            let under = |pick: &dyn Fn(Role) -> bool| {
                l.widgets.iter().rev().find(|(r, w)| pick(*r) && w.contains(*x, *y)).map(|(r, _)| *r)
            };
            let button = |r: Role| {
                matches!(
                    r,
                    Role::CloseWindow
                        | Role::Raise(_)
                        | Role::Worn(_)
                        | Role::Bag
                        | Role::OpenJobs
                        | Role::JobBox(_)
                        | Role::ItemList(_)
                        | Role::ItemGrid(_)
                        | Role::KamasOf(_)
                        | Role::Ready
                        | Role::Tab(_)
                        | Role::NameInput
                        | Role::Add
                        | Role::Buy
                        | Role::Sell
                )
            };
            let role = under(&button).or_else(|| under(&|_| true))?;
            if let Role::Bag = role {
                let g = l.widget(Role::Bag)?;
                let cell = crate::template::grid_cell(g.w, g.h, *x - g.x, *y - g.y);
                return Some(crate::character::bag_click(self, game, cell));
            }
            if let Role::ItemGrid(which) = role {
                let g = l.widget(role)?;
                let cell = crate::template::grid_cell(g.w, g.h, *x - g.x, *y - g.y);
                return Some(crate::character::item_grid_click(self, game, which, cell));
            }
            if let Role::KamasOf(which) = role {
                return Some(crate::character::kamas_click(game, self.kind, which));
            }
            if let Role::ItemList(side) = role {
                let g = l.widgets.iter().find(|(r, w)| *r == role && w.contains(*x, *y)).map(|(_, w)| *w)?;
                let row = ((*y - g.y) / crate::template::ITEM_ROW).floor() as usize;
                if self.kind == Kind::Guild {
                    // the right end of the picked row is its action
                    let action = *x > g.x + g.w * 0.75;
                    return Some(crate::character::guild_member_click(self, game, row, action));
                }
                return Some(crate::character::item_list_click(self, game, side, row));
            }
            return Some(match role {
                // leaving an exchange tells the server
                Role::CloseWindow => {
                    let leave = matches!(self.kind, Kind::Shop | Kind::Trade | Kind::Bank | Kind::Craft)
                        .then_some(Request::Send(retro_protocol::ClientMessage::ExchangeLeave));
                    WindowOutput { open: None, close: true, requests: leave.into_iter().collect() }
                }
                // a workbench without ingredients has no button (it is hidden, and does nothing)
                Role::Ready
                    if self.kind == Kind::Craft && game.craft.as_ref().is_none_or(|c| c.ingredients.is_empty()) =>
                {
                    WindowOutput::default()
                }
                Role::Ready => WindowOutput {
                    requests: vec![Request::Send(retro_protocol::ClientMessage::TradeReady)],
                    ..Default::default()
                },
                Role::Tab(t) => {
                    let changed = self.tab != t;
                    self.tab = t;
                    self.selected = None;
                    // a tab of the guild asks the server for its content when it is opened
                    let ask = if self.kind == Kind::Guild && changed {
                        crate::character::guild_tab_requests(t).into_iter().map(Request::Send).collect()
                    } else {
                        Vec::new()
                    };
                    WindowOutput { requests: ask, ..Default::default() }
                }
                Role::NameInput => {
                    self.input_focus = true;
                    WindowOutput::default()
                }
                Role::Add => self.add_from_input(game),
                Role::Buy | Role::Sell => crate::character::shop_button(self, game, role == Role::Buy),
                Role::Raise(n) => crate::character::raise_click(game, n),
                Role::Worn(p) => crate::character::worn_click(self, game, p),
                Role::OpenJobs => WindowOutput { open: Some(Kind::Jobs), ..Default::default() },
                // a job box shows its job in the viewer of the left panel (the sheet stays)
                Role::JobBox(n) if usize::from(n) < game.jobs.len() => {
                    self.kind = Kind::Jobs;
                    self.selected = Some(usize::from(n));
                    self.job_draft = None;
                    WindowOutput::default()
                }
                _ => WindowOutput::default(),
            });
        }
        // the text field of a window drawn from the pack takes the keyboard while it has the focus
        if layout.is_some() && self.input_focus {
            match e {
                Event::Text(c) if self.input.chars().count() < 40 => {
                    self.input.push(*c);
                    return Some(WindowOutput::default());
                }
                Event::Text(_) => return Some(WindowOutput::default()),
                Event::Backspace => {
                    self.input.pop();
                    return Some(WindowOutput::default());
                }
                Event::Confirm => return Some(self.add_from_input(game)),
                _ => {}
            }
        }
        if layout.is_some() {
            return None;
        }
        let (x0, y0, w, h) = RESERVE_BOX;
        match e {
            Event::Click { x, y } if *x >= x0 && *y >= y0 && *x < x0 + w && *y < y0 + h => {
                // close box, top right (leaving a shop tells the server)
                if *x > x0 + w - 20.0 && *y < y0 + 20.0 {
                    let leave = matches!(self.kind, Kind::Shop | Kind::Trade | Kind::Bank | Kind::Craft)
                        .then_some(Request::Send(retro_protocol::ClientMessage::ExchangeLeave));
                    return Some(WindowOutput { open: None, close: true, requests: leave.into_iter().collect() });
                }
                let row = ((*y - y0 - 24.0) / ROW).floor();
                if row < 0.0 {
                    return Some(WindowOutput::default());
                }
                let row = row as usize;
                let column = if *x >= x0 + w - ACTION_COLUMN {
                    2
                } else if *x >= x0 + w - 2.0 * ACTION_COLUMN {
                    1
                } else {
                    0
                };
                Some(crate::character::row_click(self, game, row, column))
            }
            _ => None,
        }
    }

    pub fn message(&mut self, _m: &S, _game: &GameState) {}

    /// The "add" of a window with a text field: the friends window adds the typed name to the list of its tab.
    fn add_from_input(&mut self, _game: &GameState) -> WindowOutput {
        let name = self.input.trim().to_owned();
        if self.kind != Kind::Friends || name.is_empty() {
            return WindowOutput::default();
        }
        self.input.clear();
        self.input_focus = false;
        let m = retro_protocol::ClientMessage::FriendAdd { enemy: self.tab == 1, name };
        WindowOutput { requests: vec![Request::Send(m)], ..Default::default() }
    }

    pub fn draw(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, layout: Option<&crate::ui::ScreenLayout>) {
        // a window with its roles in the pack is drawn whole from its template
        if let Some((l, (name, origin))) = layout.and_then(|l| Some((l, l.template?))) {
            let mut fills = Fills::default();
            l.fixed_fills(&mut fills);
            crate::character::window_fills(self.kind, game, rec, l, &mut fills, Some(self));
            // the left panel of the workbench holds the recipes of its skill, under its own title
            if self.kind == Kind::Craft {
                if let Some(p) = template::resolve(rec, name, "Window#5") {
                    fills.set(&p, crate::template::Fill::Text(texts::RECIPES_WINDOW.to_owned()));
                }
            }
            if template::draw(c, rec, name, origin, &fills, 100).is_some() {
                if self.kind == Kind::Craft {
                    let at = (origin.0 + crate::character::RECIPE_PANEL.0, origin.1 + crate::character::RECIPE_PANEL.1);
                    let rows = crate::character::draw_recipes(c, rec, game, at, self.recipe_filter, 101);
                    *self.recipe_rows.borrow_mut() = rows;
                }
                if self.kind == Kind::Jobs {
                    let at = (origin.0 + crate::character::JOB_PANEL.0, origin.1 + crate::character::JOB_PANEL.1);
                    let rows = crate::character::draw_job_viewer(c, rec, game, at, self, 100);
                    *self.recipe_rows.borrow_mut() = rows;
                }
                return;
            }
        }
        let order = DrawOrder { layer: layer::UI, depth: 100 };
        let (x0, y0, w, h) = RESERVE_BOX;
        // a window without its roles in the pack is the reserve panel alone: its raw template, with nothing hidden or
        // filled, would only get in the way of the rows
        let from_pack = false;
        if !from_pack {
            c.push(order, Drawing::Rect { x: x0, y: y0, width: w, height: h, color: PANEL_BODY });
            c.push(order, Drawing::Rect { x: x0, y: y0, width: w, height: 20.0, color: PANEL_TITLE_BAR });
        }
        let text = |c: &mut Scene, x: f32, y: f32, t: String, color: [u8; 4]| {
            c.push(DrawOrder { layer: layer::UI, depth: 101 }, Drawing::Text { x, y, text: t, color, scale: 1 })
        };
        text(c, x0 + 6.0, y0 + 6.0, self.kind.title().to_owned(), PANEL_TITLE_TEXT);
        text(c, x0 + w - 14.0, y0 + 6.0, "x".into(), [255, 255, 255, 255]);
        for (i, r) in self.rows(game, Some(rec)).iter().enumerate() {
            let y = y0 + 24.0 + i as f32 * ROW;
            if y + ROW > y0 + h {
                break;
            }
            if crate::character::row_picked(self, game, i) {
                c.push(
                    DrawOrder { layer: layer::UI, depth: 101 },
                    Drawing::Rect { x: x0 + 2.0, y: y - 2.0, width: w - 4.0, height: ROW, color: PANEL_PICKED },
                );
            }
            text(c, x0 + 8.0, y, r.clone(), PANEL_TEXT);
            let actions = crate::character::row_actions(self.kind, game, i, self.pending_destroy);
            for (k, a) in actions.iter().enumerate() {
                if let Some(a) = a {
                    let x = x0 + w - (2 - k) as f32 * ACTION_COLUMN + 4.0;
                    text(c, x, y, (*a).to_owned(), PANEL_ACTION);
                }
            }
        }
    }
}

/// Static first frame of a sprite (facing the screen), with its colors, anchored at (0, 0) — for viewers and slots.
pub fn sprite_preview(rec: &mut Resources, sprite: u32, colors: &[Color; 3]) -> Option<Piece> {
    let sheet = rec.sprite(sprite)?;
    let f = rec.sheet(sheet);
    let anim = f
        .animations
        .iter()
        .position(|a| a.action == "static" && a.direction == "S")
        .or_else(|| f.animations.iter().position(|a| a.action == "static"))
        .unwrap_or(0);
    let mut p = rec.piece(sheet, anim, 0)?;
    p.colors = crate::scene::slot_colors(colors);
    // the piece is centered on its box by the template: put its feet a little below the center
    p.y += 20.0;
    Some(p)
}

/// The same first frame with the feet on (0, 0) and a scale — the content of a sprite loader of a screen.
pub fn sprite_standing(rec: &mut Resources, sprite: u32, colors: &[Color; 3], scale: f32) -> Option<Piece> {
    let mut p = sprite_preview(rec, sprite, colors)?;
    p.y -= 20.0;
    p.scale = (scale, scale);
    Some(p)
}

/// Illustration of a server card (`ilustracoes/servers/<id>`: frame 0 of its `raiz` animation), with its origin on the
/// origin of the card's loader, without centering or scaling, as the original loader draws it. None when the pack has
/// no illustration for the server (the card then shows no picture).
pub fn server_art(rec: &mut Resources, server: u16) -> Option<Piece> {
    let sheet = rec.sheet_at(&format!("ilustracoes/servers/{server}"))?;
    let anim = rec.sheet(sheet).animations.iter().position(|a| a.name == "raiz").unwrap_or(0);
    rec.piece(sheet, anim, 0)
}

/// Icon of an item (`itens/<kind>/<gfx>`, by its model in the items lang), centered on (0, 0), fitted to `side`.
pub fn item_icon(rec: &mut Resources, model: u32, side: f32) -> Option<Piece> {
    let (kind, gfx) = rec.lang.items.items.get(&model).map(|i| (i.kind, i.gfx))?;
    let sheet = rec.sheet_at(&format!("itens/{kind}/{gfx}"))?;
    let anim = rec.sheet(sheet).animations.iter().position(|a| a.name == "raiz").unwrap_or(0);
    let mut p = rec.piece(sheet, anim, 0)?;
    let (w, h) = rec.art_size(sheet, anim)?;
    let z = p.zoom.max(1.0);
    let s = if w.max(h) > 0.0 { (side / w.max(h)).min(1.0) } else { 1.0 };
    p.scale = (s, s);
    p.x = -w * s / 2.0 + p.anchor.0 / z * s;
    p.y = -h * s / 2.0 + p.anchor.1 / z * s;
    Some(p)
}

/// Icon of a job (`interface/clips/jobs/<id>`), centered on (0, 0), fitted to `side`.
pub fn job_icon(rec: &mut Resources, job: u32, side: f32) -> Option<Piece> {
    fitted_art(rec, &format!("interface/clips/jobs/{job}"), side)
}

/// The art at `path` (animation `raiz`), shrunk to fit in `side` and centered on (0, 0).
pub fn fitted_art(rec: &mut Resources, path: &str, side: f32) -> Option<Piece> {
    let sheet = rec.sheet_at(path)?;
    let anim = rec.sheet(sheet).animations.iter().position(|a| a.name == "raiz").unwrap_or(0);
    let mut p = rec.piece(sheet, anim, 0)?;
    let (w, h) = rec.art_size(sheet, anim)?;
    let z = p.zoom.max(1.0);
    let s = if w.max(h) > 0.0 { (side / w.max(h)).min(1.0) } else { 1.0 };
    p.scale = (s, s);
    p.x = -w * s / 2.0 + p.anchor.0 / z * s;
    p.y = -h * s / 2.0 + p.anchor.1 / z * s;
    Some(p)
}

/// Icon of a spell (`feiticos/icons/<id>`), centered on (0, 0), scaled to about 24 pixels.
pub fn spell_icon(rec: &mut Resources, spell: u32) -> Option<Piece> {
    let sheet = rec.sheet_at(&format!("feiticos/icons/{spell}"))?;
    let mut p = rec.piece(sheet, 0, 0)?;
    let (w, h) = rec.art_size(sheet, 0)?;
    let z = p.zoom.max(1.0);
    let s = if w.max(h) > 0.0 { 24.0 / w.max(h) } else { 1.0 };
    p.scale = (s, s);
    p.x = -w * s / 2.0 + p.anchor.0 / z * s;
    p.y = -h * s / 2.0 + p.anchor.1 / z * s;
    Some(p)
}

/// Fight turn order (`17-personagem.md`, `ESPECIFICACOES/16` timeline section): one portrait per living fighter, in turn
/// order, side by side, the last one ending at the timeline component; the current one framed by the pointer. Each
/// portrait: the entry art, the fighter seen from the side and mirrored at 80%, cut to the portrait, and its life as a
/// vertical bar in the team color on the right strip.
pub fn timeline(c: &mut Scene, rec: &mut Resources, game: &GameState, f: &FightState) {
    let fills = Fills::default();
    let _ = template::draw(c, rec, crate::ui_roles::TIMELINE, (0.0, 0.0), &fills, 2);
    let order: Vec<i64> = if f.order.is_empty() { f.fighters.keys().copied().collect() } else { f.order.clone() };
    let alive: Vec<i64> = order.into_iter().filter(|id| f.fighters.get(id).is_some_and(|x| !x.dead)).collect();
    let n = alive.len();
    for (i, id) in alive.iter().enumerate() {
        let (x, y) = timeline_place(i, n);
        let at = |depth: i64| DrawOrder { layer: layer::UI, depth };
        if f.current == Some(*id) {
            if let Some(mut p) = rec.ui_art(crate::ui_roles::TIMELINE_POINTER).and_then(|(s, a)| rec.piece(s, a, 0)) {
                (p.x, p.y) = (x, y);
                c.push(at(3), Drawing::Piece(p));
            }
        }
        match rec.ui_art(crate::ui_roles::TIMELINE_ITEM).and_then(|(s, a)| rec.piece(s, a, 0)) {
            Some(mut p) => {
                (p.x, p.y) = (x, y);
                c.push(at(4), Drawing::Piece(p));
            }
            None => c.push(at(4), Drawing::Rect { x, y, width: 30.0, height: 35.0, color: [60, 50, 40, 230] }),
        }
        if let Some(a) = game.actors.get(id) {
            if let Some(mut p) = sprite_side(rec, a.sprite, &a.colors) {
                p.scale = (-TIMELINE_SPRITE_SCALE, TIMELINE_SPRITE_SCALE);
                (p.x, p.y) = (x + 15.0, y + 32.0);
                let (px, py, pw, ph) = TIMELINE_PORTRAIT;
                p.clip = Some((x + px, y + py, x + px + pw, y + py + ph));
                c.push(at(5), Drawing::Piece(p));
            }
        }
        if let Some(fx) = f.fighters.get(id) {
            let frac = if fx.max_life > 0 { (fx.life as f32 / fx.max_life as f32).clamp(0.0, 1.0) } else { 0.0 };
            let (bx, by, bw, bh) = TIMELINE_LIFE;
            c.push(at(5), Drawing::Rect { x: x + bx, y: y + by, width: bw, height: bh, color: [60, 44, 28, 255] });
            let team = fx.team.unwrap_or(0).min(1) as usize;
            let filled = (bh * frac).round();
            c.push(
                at(6),
                Drawing::Rect {
                    x: x + bx,
                    y: y + by + bh - filled,
                    width: bw,
                    height: filled,
                    color: TEAM_COLORS[team],
                },
            );
        }
    }
}

/// The challenges of the fight, top left: the template with its open and close button, and, when `open`, under it one
/// icon per challenge in a column, with the mark of met or lost over it once decided. Nothing when the fight has none.
/// Returns the box of the button (x, y, width, height), for its clicks.
pub fn challenges(c: &mut Scene, rec: &mut Resources, f: &FightState, open: bool) -> Option<(f32, f32, f32, f32)> {
    if f.challenges.is_empty() {
        return None;
    }
    let fills = Fills::default();
    let button = template::draw(c, rec, crate::ui_roles::FIGHT_CHALLENGE, (0.0, 0.0), &fills, 2)
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.path.rsplit('/').next() == Some(crate::ui_roles::CHALLENGE_BUTTON))
        .map(|p| p.rect);
    if !open {
        return button;
    }
    for (i, (id, state)) in f.challenges.iter().enumerate() {
        let (x, y) = challenge_place(i);
        let at = |depth: i64| DrawOrder { layer: layer::UI, depth };
        let icon = rec.lang.challenges.get(id).map_or(*id, |ch| ch.icon);
        match rec.sheet_at(&format!("interface/clips/challenges/{icon}")).and_then(|s| rec.piece(s, 0, 0)) {
            Some(mut p) => {
                (p.x, p.y) = (x, y);
                c.push(at(3), Drawing::Piece(p));
            }
            None => c.push(
                at(3),
                Drawing::Rect { x, y, width: CHALLENGE_SIDE, height: CHALLENGE_SIDE, color: [60, 50, 40, 230] },
            ),
        }
        let mark = match state {
            Some(true) => Some(crate::ui_roles::CHALLENGE_MET),
            Some(false) => Some(crate::ui_roles::CHALLENGE_LOST),
            None => None,
        };
        if let Some(mut p) = mark.and_then(|m| rec.ui_art(m)).and_then(|(s, a)| rec.piece(s, a, 0)) {
            (p.x, p.y) = (x, y);
            c.push(at(4), Drawing::Piece(p));
        }
    }
    button
}

/// The card of the fighter under the pointer (on its cell of the map, or on its portrait in the timeline): its name,
/// life, AP and MP, and the lasting effects on it, each with the text of the effects lang and the turns left. Drawn by
/// code next to the pointer, like the original does.
pub fn fighter_card(c: &mut Scene, rec: &mut Resources, game: &GameState, f: &FightState, (px, py): (f32, f32)) {
    let order: Vec<i64> = if f.order.is_empty() { f.fighters.keys().copied().collect() } else { f.order.clone() };
    let alive: Vec<i64> = order.into_iter().filter(|id| f.fighters.get(id).is_some_and(|x| !x.dead)).collect();
    let on_portrait = alive.iter().enumerate().find_map(|(i, id)| {
        let (x, y) = timeline_place(i, alive.len());
        (px >= x && px < x + TIMELINE_STEP && py >= y && py < y + 35.0).then_some(*id)
    });
    let on_cell = || {
        let cell = game.map.as_ref()?.grid.cell_at_point(px, py)?;
        f.fighters.values().find(|x| !x.dead && x.cell == cell).map(|x| x.id)
    };
    let Some(id) = on_portrait.or_else(on_cell) else { return };
    let Some(x) = f.fighters.get(&id) else { return };
    // a monster carries the number of its kind in the name field: its name comes from the monsters lang
    let name = game.actors.get(&id).map_or_else(
        || id.to_string(),
        |a| match a.kind {
            Some(retro_protocol::map::ActorKind::Fighter(_)) => a
                .name
                .parse::<u32>()
                .ok()
                .and_then(|n| rec.lang.monsters.monsters.get(&n))
                .map_or_else(|| a.name.clone(), |m| m.name.clone()),
            _ => a.name.clone(),
        },
    );
    let mut lines = vec![name, texts::fighter_life(x.life, x.max_life), texts::ap_mp(x.ap, x.mp)];
    for (_, effect, fields) in f.effects_on.iter().filter(|(who, ..)| *who == id) {
        let template = rec.lang.effect_texts.get(effect).cloned().unwrap_or_default();
        let turns = fields.get(crate::fight::EFFECT_TURNS).and_then(|t| t.parse::<i64>().ok());
        lines.push(texts::fighter_effect(&texts::effect_text(&template, *effect, fields), turns));
    }
    draw_card(c, lines, (px, py));
}

/// The card of the challenge under the pointer (on its icon of the column, top left): its name, what it asks (in
/// lines of the card) and the state once decided. False, and nothing drawn, when the pointer is over no icon.
pub fn challenge_card(c: &mut Scene, rec: &Resources, f: &FightState, (px, py): (f32, f32)) -> bool {
    let under = f.challenges.iter().enumerate().find_map(|(i, (id, state))| {
        let (x, y) = challenge_place(i);
        (px >= x && px < x + CHALLENGE_SIDE && py >= y && py < y + CHALLENGE_SIDE).then_some((*id, *state))
    });
    let Some((id, state)) = under else { return false };
    let (name, description) = match rec.lang.challenges.get(&id) {
        Some(ch) => (texts::without_tags(&ch.name), texts::without_tags(&ch.description)),
        None => (id.to_string(), String::new()),
    };
    let mut lines = vec![name];
    lines.extend(crate::dialog::wrap(&description, 36).into_iter().filter(|l| !l.is_empty()));
    match state {
        Some(true) => lines.push(texts::CHALLENGE_MET.to_owned()),
        Some(false) => lines.push(texts::CHALLENGE_LOST.to_owned()),
        None => {}
    }
    draw_card(c, lines, (px, py));
    true
}

/// A card next to the pointer, kept on the screen: its lines, the first one in gold.
fn draw_card(c: &mut Scene, lines: Vec<String>, (px, py): (f32, f32)) {
    let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 8.0 + 12.0;
    let height = lines.len() as f32 * 12.0 + 8.0;
    let x0 = (px + 14.0).min(742.0 - width - 2.0).max(2.0);
    let y0 = (py + 14.0).min(432.0 - height - 2.0).max(2.0);
    let at = |depth: i64| DrawOrder { layer: layer::UI, depth };
    c.push(at(20), Drawing::Rect { x: x0, y: y0, width, height, color: [30, 26, 20, 225] });
    for (i, l) in lines.into_iter().enumerate() {
        let color = if i == 0 { [255, 220, 140, 255] } else { [235, 235, 225, 255] };
        c.push(at(21), Drawing::Text { x: x0 + 6.0, y: y0 + 5.0 + i as f32 * 12.0, text: l, color, scale: 1 });
    }
}

/// Side of a challenge icon, and where the column starts (under the open and close button) and its gap.
pub const CHALLENGE_SIDE: f32 = 40.0;
pub const CHALLENGE_TOP: (f32, f32) = (9.5, 49.0 + 15.0);
pub const CHALLENGE_GAP: f32 = 6.0;

/// Top left corner of the challenge icon `i`.
pub fn challenge_place(i: usize) -> (f32, f32) {
    (CHALLENGE_TOP.0, CHALLENGE_TOP.1 + (CHALLENGE_GAP + CHALLENGE_SIDE) * i as f32)
}

/// Width of a portrait of the timeline (the next one starts there) and the point where the row ends.
pub const TIMELINE_STEP: f32 = 34.0;
pub const TIMELINE_END: (f32, f32) = (727.0, 390.0);
/// Scale of the fighter in its portrait; box of the portrait and of the life strip, inside the entry art.
pub const TIMELINE_SPRITE_SCALE: f32 = 0.8;
pub const TIMELINE_PORTRAIT: (f32, f32, f32, f32) = (2.0, 2.0, 22.0, 31.0);
pub const TIMELINE_LIFE: (f32, f32, f32, f32) = (24.0, 2.0, 4.0, 31.0);
/// Colors of the two teams (life bars).
pub const TEAM_COLORS: [[u8; 4]; 2] = [[255, 0, 0, 255], [0, 0, 255, 255]];

/// Top left corner of the portrait `i` of `n` in the timeline.
pub fn timeline_place(i: usize, n: usize) -> (f32, f32) {
    (TIMELINE_END.0 - TIMELINE_STEP * (n - i) as f32, TIMELINE_END.1)
}

/// The fighter seen from the side (the static animation facing right), feet on (0, 0).
fn sprite_side(rec: &mut Resources, sprite: u32, colors: &[Color; 3]) -> Option<Piece> {
    let sheet = rec.sprite(sprite)?;
    let f = rec.sheet(sheet);
    let anim = f.animations.iter().position(|a| a.action == "static" && a.direction == "R");
    let Some(anim) = anim else { return sprite_standing(rec, sprite, colors, 1.0) };
    let mut p = rec.piece(sheet, anim, 0)?;
    p.colors = crate::scene::slot_colors(colors);
    Some(p)
}
