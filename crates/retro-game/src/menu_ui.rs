//! The chat, main menu, options, shortcuts and door code screens in the [`crate::ui::Ui`] (C18): each one is drawn by
//! [`template::draw`] from its mold, its controls come from the [`menus`] tables and a click goes back to the state
//! model of the screen. The module builds the fills and the scene items only; no pixel logic here.
//! Specification: `ESPECIFICACOES/16-interface-do-pacote.md` §8.

use crate::menus::{
    self, Action, ChatBox, Control, Filter, KeyCode, Kind, MainMenu, MenuLayout, MenuScreen, Options, ShortcutsWindow,
    SlotBar,
};
use crate::resources::Resources;
use crate::scene::Scene;
use crate::state::{ChatLine, GameState};
use crate::template::{self, Fill, Fills, ITEM_ROW};
use crate::ui::{HEIGHT, MAP_HEIGHT, WIDTH};
use crate::ui_roles;

/// How many chat lines go to the text area (the area breaks the long ones into rows).
const CHAT_LINES: usize = 20;

/// Depth of the popups over the game bar.
const POPUP_DEPTH: i64 = 30;

/// State and layouts of the screens of [`menus`] that the game draws.
#[derive(Debug, Clone, Default)]
pub struct MenuUi {
    pub chat: ChatBox,
    pub options: Options,
    pub main_menu: MainMenu,
    pub shortcuts: Option<ShortcutsWindow>,
    pub key_code: KeyCode,
    pub slot_bar: SlotBar,
    /// Popups that are open, from the bottom one to the top one (never the chat, which is always there).
    open: Vec<Kind>,
    layouts: Vec<MenuLayout>,
    /// Where the chat mold sits (the place of the chat in the game bar).
    chat_origin: Option<(f32, f32)>,
    /// The shortcuts of the lang, for the window when it opens.
    shortcut_lang: retro_data::typed_lang::Shortcuts,
}

/// The origin that puts a screen's measured box at a place: `(x, y)` is the wished top left of the box.
fn origin_for(rec: &mut Resources, screen: &MenuScreen, at: impl Fn(f32, f32) -> (f32, f32)) -> (f32, f32) {
    let placed = template::measure(rec, screen.template, (0.0, 0.0), &Fills::default()).unwrap_or_default();
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y, w, h) in placed.iter().map(|p| p.rect).filter(|r| r.2 > 0.0 && r.3 > 0.0) {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + w), y1.max(y + h));
    }
    if x0 > x1 {
        return (0.0, 0.0);
    }
    let (wish_x, wish_y) = at(x1 - x0, y1 - y0);
    (wish_x - x0, wish_y - y0)
}

impl MenuUi {
    /// Measures the screens in the pack. A screen the pack lacks is just not drawn.
    pub fn from_pack(rec: &mut Resources) -> Self {
        let mut me = MenuUi { shortcut_lang: rec.lang.shortcuts.clone(), ..MenuUi::default() };
        let banner = &ui_roles::GAME;
        // the mold sits at the instance's own position: the box of the placed component also holds the smiley panel
        // that sticks out above it, so its top left is not the origin
        me.chat_origin = rec.template(banner.template).and_then(|t| {
            let c = t.components.iter().find(|c| c.name.as_deref() == Some("_cChat"))?;
            Some((banner.origin.0 + c.x as f32, banner.origin.1 + c.y as f32))
        });
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        for screen in menus::SCREENS {
            let origin = match screen.kind {
                Kind::Chat => me.chat_origin.unwrap_or((0.0, MAP_HEIGHT)),
                Kind::MainMenu => origin_for(rec, screen, |bw, _| (w - bw - 6.0, 6.0)),
                Kind::SlotBar => origin_for(rec, screen, |bw, bh| ((w - bw) / 2.0, MAP_HEIGHT - bh - 4.0)),
                Kind::Smileys => (0.0, 0.0),
                _ => origin_for(rec, screen, |bw, bh| ((w - bw) / 2.0, ((h - bh) / 2.0).max(0.0))),
            };
            if let Some(l) = MenuLayout::from_pack(rec, screen, origin) {
                me.layouts.push(l);
            }
        }
        // the smiley panel sits inside the chat: its mold is drawn where the chat's panel is
        if let Some((chat, panel)) = me
            .layout(Kind::Chat)
            .and_then(|c| c.rect(Control::SmileyPanel))
            .zip(me.layouts.iter().position(|l| l.kind == Kind::Smileys))
        {
            if let Some(l) = MenuLayout::from_pack(rec, &menus::SMILEYS, (chat.0, chat.1)) {
                me.layouts[panel] = l;
            }
        }
        me
    }

    pub fn layout(&self, kind: Kind) -> Option<&MenuLayout> {
        self.layouts.iter().find(|l| l.kind == kind)
    }

    /// Whether the chat mold is drawn by this module (the game bar then hides its own copy of the chat).
    pub fn draws_chat(&self) -> bool {
        self.layout(Kind::Chat).is_some()
    }

    pub fn is_open(&self, kind: Kind) -> bool {
        self.open.contains(&kind)
    }

    pub fn any_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// Opens the popup of `kind` on top (the chat and the smileys are not popups); the shortcuts and the door code
    /// start fresh. A kind the pack has no screen for does not open.
    pub fn open(&mut self, kind: Kind) {
        if matches!(kind, Kind::Chat | Kind::Smileys) || self.layout(kind).is_none() {
            return;
        }
        match kind {
            Kind::Shortcuts => {
                self.shortcuts = Some(ShortcutsWindow::new(&self.shortcut_lang, menus::DEFAULT_KEYBOARD))
            }
            Kind::KeyCode => self.key_code = KeyCode::default(),
            _ => {}
        }
        self.close(kind);
        self.open.push(kind);
    }

    pub fn close(&mut self, kind: Kind) {
        self.open.retain(|k| *k != kind);
    }

    pub fn toggle(&mut self, kind: Kind) {
        if self.is_open(kind) {
            self.close(kind);
        } else {
            self.open(kind);
        }
    }

    /// The chat lines the filters let through, the newest last.
    pub fn chat_lines(&self, game: &GameState) -> Vec<String> {
        let shown: Vec<String> =
            game.chat.iter().filter(|l| self.chat.shows(line_filter(l))).map(ChatLine::shown).collect();
        shown[shown.len().saturating_sub(CHAT_LINES)..].to_vec()
    }

    /// Draws the chat and the open popups over the game bar.
    pub fn draw(&self, c: &mut Scene, rec: &mut Resources, game: &GameState) {
        if let Some(l) = self.layout(Kind::Chat) {
            let mut f = self.chat.fills(l);
            if let Some(p) = l.path(Control::ChatLines) {
                f.set(p, Fill::Lines { lines: self.chat_lines(game), selected: None });
            }
            template::draw(c, rec, l.template, l.origin, &f, 2);
            // the icon of the first filter button sits over it
            if let Some(r) = l.rect(Control::ChatFilter(0)) {
                template::draw(c, rec, menus::FILTER_ICON, (r.0, r.1), &Fills::default(), 3);
            }
            if self.chat.smileys_open {
                if let Some(s) = self.layout(Kind::Smileys) {
                    template::draw(c, rec, s.template, s.origin, &s.base_fills(), 4);
                }
            }
        }
        for (i, kind) in self.open.iter().enumerate() {
            let Some(l) = self.layout(*kind) else { continue };
            let depth = POPUP_DEPTH + i as i64 * 2;
            let fills = match kind {
                Kind::MainMenu => self.main_menu.fills(l),
                Kind::Options => self.options.fills(l, &rec.lang.texts),
                // the rows of the list are drawn by their own mold below, not by the list's rows
                Kind::Shortcuts => l.base_fills(),
                Kind::KeyCode => self.key_code.fills(l),
                _ => l.base_fills(),
            };
            template::draw(c, rec, l.template, l.origin, &fills, depth);
            // the art of the buttons that are molds of their own, drawn over their boxes
            match kind {
                Kind::MainMenu => {
                    for (control, mold) in [
                        (Control::MenuOptions, menus::MENU_ICONS[0]),
                        (Control::MenuQuit, menus::MENU_ICONS[1]),
                        (Control::MenuHelp, menus::MENU_ICONS[2]),
                        (Control::MenuBugs, menus::MENU_ICONS[3]),
                        (Control::MenuSubscribe, menus::MENU_ICONS[4]),
                    ] {
                        let shown = if self.main_menu.subscriber {
                            control != Control::MenuSubscribe
                        } else {
                            control != Control::MenuBugs
                        };
                        if let (true, Some(r)) = (shown, l.rect(control)) {
                            template::draw(c, rec, mold, (r.0, r.1), &Fills::default(), depth + 1);
                        }
                    }
                }
                Kind::KeyCode => {
                    self.draw_code_cells(c, rec, l, depth + 1);
                    for d in 0..10u8 {
                        if let Some(r) = l.rect(Control::Symbol(d)) {
                            template::draw(
                                c,
                                rec,
                                &menus::symbol_template(d),
                                (r.0, r.1),
                                &Fills::default(),
                                depth + 1,
                            );
                        }
                    }
                }
                Kind::Shortcuts => self.draw_shortcut_rows(c, rec, l, depth + 1),
                Kind::SlotBar => {
                    for n in (1..=14u8).map(Control::Slot).chain([Control::SlotWeapon]) {
                        let Some(r) = l.rect(n) else { continue };
                        let at = (r.0, r.1);
                        template::draw(c, rec, menus::SLOT_BACKGROUND, at, &Fills::default(), depth + 1);
                        template::draw(c, rec, menus::SLOT_BORDER, at, &Fills::default(), depth + 2);
                        let used = matches!(n, Control::Slot(s) if self.slot_bar.used == Some(s));
                        if used {
                            template::draw(c, rec, menus::SLOT_HIGHLIGHT, at, &Fills::default(), depth + 3);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// The rows of the shortcuts list, each drawn by the row mold: the description, and the two keys on the buttons.
    fn draw_shortcut_rows(&self, c: &mut Scene, rec: &mut Resources, l: &MenuLayout, depth: i64) {
        let (Some(s), Some(list)) = (self.shortcuts.as_ref(), l.rect(Control::List)) else { return };
        let path = |rec: &mut Resources, sel: &str| template::resolve(rec, menus::SHORTCUT_ROW, sel);
        for (i, row) in s.page_rows(list).into_iter().enumerate() {
            let mut f = Fills::default();
            if let Some(p) = path(rec, "Label#0") {
                f.set(&p, Fill::Text(row.name.clone()));
            }
            for (sel, text) in [("_btnMain", &row.main), ("_btnAlt", &row.alt)] {
                if let Some(p) = path(rec, sel) {
                    f.set(&p, if row.heading { Fill::Hidden } else { Fill::Text(text.clone()) });
                }
            }
            if row.heading {
                if let Some(p) = path(rec, "Rectangle#0") {
                    f.set(&p, Fill::Hidden);
                }
            } else if row.selected {
                if let Some(p) = path(rec, "Rectangle#0") {
                    f.set(&p, Fill::Selected);
                }
            }
            template::draw(c, rec, menus::SHORTCUT_ROW, (list.0, list.1 + i as f32 * ITEM_ROW), &f, depth);
        }
    }

    /// The cells of the door code: the frame of each typed place and the cursor over one, and the frame of each symbol.
    fn draw_code_cells(&self, c: &mut Scene, rec: &mut Resources, l: &MenuLayout, depth: i64) {
        if let Some(line) = l.rect(Control::CodeLine) {
            let (cell, gap) = (30.0, 4.0);
            let width = menus::CODE_LENGTH as f32 * (cell + gap) - gap;
            let (x0, y) = (line.0 + (line.2 - width) / 2.0, line.1 + (line.3 - cell) / 2.0);
            for i in 0..menus::CODE_LENGTH {
                let at = (x0 + i as f32 * (cell + gap), y);
                template::draw(c, rec, menus::CODE_CELL, at, &Fills::default(), depth);
                if self.key_code.cursor == i {
                    template::draw(c, rec, menus::CODE_CELL_PICKED, at, &Fills::default(), depth + 1);
                }
            }
        }
        for d in 0..10u8 {
            let Some(r) = l.rect(Control::Symbol(d)) else { continue };
            template::draw(c, rec, menus::SYMBOL_CELL, (r.0, r.1), &Fills::default(), depth);
            if self.key_code.last == Some(d) {
                template::draw(c, rec, menus::SYMBOL_CELL_PICKED, (r.0, r.1), &Fills::default(), depth + 2);
            }
        }
    }

    /// The top screen under a point, with its control.
    fn control_at(&self, x: f32, y: f32) -> Option<(Kind, Control)> {
        for kind in self.open.iter().rev() {
            if let Some(c) = self.layout(*kind).and_then(|l| l.control_at(x, y)) {
                return Some((*kind, c));
            }
        }
        if self.chat.smileys_open {
            if let Some(c) = self.layout(Kind::Smileys).and_then(|l| l.control_at(x, y)) {
                return Some((Kind::Smileys, c));
            }
        }
        self.layout(Kind::Chat)?.control_at(x, y).map(|c| (Kind::Chat, c))
    }

    /// Whether a click at the point lands on one of these screens (an open popup takes every click inside its box).
    pub fn takes_click(&self, x: f32, y: f32) -> bool {
        self.control_at(x, y).is_some()
    }

    /// A click: the control under it answers with actions, and what is the screen's own (close, open another) is
    /// done here. The rest goes back to the caller.
    pub fn click(&mut self, x: f32, y: f32) -> Vec<Action> {
        let Some((kind, control)) = self.control_at(x, y) else { return Vec::new() };
        let list_row = |l: Option<&MenuLayout>| {
            let r = l.and_then(|l| l.rect(Control::List))?;
            Options::row_at(r, y)
        };
        let actions = match kind {
            Kind::Chat | Kind::Smileys => self.chat.on_control(control),
            Kind::MainMenu => self.main_menu.on_control(control),
            Kind::Options if control == Control::List => {
                let row = list_row(self.layout(Kind::Options));
                row.map(|r| self.options.click_row(r)).unwrap_or_default()
            }
            Kind::Options => self.options.on_control(control),
            Kind::Shortcuts if control == Control::List => {
                let row =
                    list_row(self.layout(Kind::Shortcuts)).map(|r| r + self.shortcuts.as_ref().map_or(0, |s| s.scroll));
                match (self.shortcuts.as_mut(), row) {
                    (Some(s), Some(row)) => s.click_key(row, 0),
                    _ => Vec::new(),
                }
            }
            Kind::Shortcuts => self.shortcuts.as_mut().map(|s| s.on_control(control)).unwrap_or_default(),
            Kind::KeyCode => self.key_code.on_control(control),
            Kind::SlotBar => self.slot_bar.on_control(control),
        };
        for a in &actions {
            match a {
                Action::Close(k) => self.close(*k),
                Action::OpenOptions => {
                    self.close(Kind::MainMenu);
                    self.open(Kind::Options);
                }
                Action::Code(_) => self.close(Kind::KeyCode),
                _ => {}
            }
        }
        actions
    }
}

/// The filter that governs a line of the chat: the channel of a spoken line, information for a notice of the game.
pub fn line_filter(l: &ChatLine) -> Filter {
    match (l.channel.chars().next(), l.name.is_empty()) {
        (Some(c), _) => Filter::of_channel(c),
        (None, true) => Filter::Information,
        (None, false) => Filter::Common,
    }
}
