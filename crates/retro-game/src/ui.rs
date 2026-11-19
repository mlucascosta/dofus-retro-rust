//! Functional UI (C17 and the minimum of C18): login with account and password, server choice, character list,
//! creation and selection, and the game on the map with chat, stats and spell bar. It is a windowless state machine:
//! it receives clicks, keys and server messages, and returns what the shell must do. Specification:
//! `ESPECIFICACOES/14-interface-minima.md`.
//!
//! Where each thing goes comes from the screen layout in the pack (`leiaute-1`, `UI_<screen>.json`) when it exists;
//! otherwise from our own layout. The screen names and the component → role binding are assumptions **to be checked**
//! against the real layout (see the specification). Every text shown to the player comes from [`crate::texts`].

use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Scene};
use crate::state::{GameState, Output};
use crate::texts;
use retro_protocol::ids::{BreedId, Color, Gender, ServerId, Ticket};
use retro_protocol::server::{CharacterSummary, ServerStatus};
use retro_protocol::{cipher, ClientMessage as C, ServerMessage as S};

/// Original client screen size, in pixels; the map takes the top part (742 × 432).
pub const WIDTH: u32 = 742;
pub const HEIGHT: u32 = 556;
pub const MAP_HEIGHT: f32 = 432.0;

/// Template name of each screen in the pack. **To be checked** against the 295 real templates.
pub const LOGIN_TEMPLATE: &str = "Login";
pub const SERVERS_TEMPLATE: &str = "ServerList";
pub const CHARACTERS_TEMPLATE: &str = "ChooseCharacter";
pub const CREATION_TEMPLATE: &str = "CreateCharacter";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Input,
    Servers,
    Characters,
    Creation,
    Game,
}

/// What the shell must do with the network (besides the messages).
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Open a connection to the login.
    ConnectLogin,
    /// Close the login and open the game at this address.
    ConnectGame {
        host: String,
        port: u16,
    },
    Send(C),
    /// The rest (map, sound) comes from the game state.
    Game(Output),
}

/// Player input event, in pixels of the 742 × 556 screen.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Click { x: f32, y: f32 },
    Text(char),
    Backspace,
    Confirm,
    NextField,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Widget {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Widget {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// Roles of the components the minimal UI uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Account,
    Password,
    Enter,
    List,
    Create,
    Name,
    Breeds,
}

/// Layout of a screen: box of each role.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScreenLayout {
    pub widgets: Vec<(Role, Widget)>,
    /// Came from the pack (true) or is our own (false).
    pub from_pack: bool,
}

impl ScreenLayout {
    pub fn widget(&self, p: Role) -> Option<Widget> {
        self.widgets.iter().find(|(x, _)| *x == p).map(|(_, c)| *c)
    }

    /// Binds the template components to the roles: by name when it matches the role (synthetic layouts), otherwise by
    /// the order of the kinds (text fields, buttons, lists).
    pub fn from_template(l: &retro_data::layout::Layout, roles: &[Role]) -> Self {
        let widget = |c: &retro_data::layout::LayoutComponent| match c.bounds {
            Some([x0, y0, x1, y1]) => Widget { x: x0 as f32, y: y0 as f32, w: (x1 - x0) as f32, h: (y1 - y0) as f32 },
            None => Widget { x: c.x as f32, y: c.y as f32, w: c.width as f32, h: c.height as f32 },
        };
        let role_name = |p: Role| match p {
            Role::Account => "conta",
            Role::Password => "senha",
            Role::Enter => "entrar",
            Role::List => "lista",
            Role::Create => "criar",
            Role::Name => "nome",
            Role::Breeds => "classes",
        };
        let mut widgets = Vec::new();
        let (mut texts, mut buttons, mut lists) = (
            l.components.iter().filter(|c| c.kind.starts_with("texto_editavel")),
            l.components.iter().filter(|c| c.kind.contains("Button")),
            l.components.iter().filter(|c| c.kind.contains("List")),
        );
        for &p in roles {
            let by_name = l.components.iter().find(|c| c.name.as_deref() == Some(role_name(p)));
            let found = by_name.or_else(|| match p {
                Role::Account | Role::Password | Role::Name => texts.next(),
                Role::Enter | Role::Create => buttons.next(),
                Role::List | Role::Breeds => lists.next(),
            });
            if let Some(c) = found {
                widgets.push((p, widget(c)));
            }
        }
        ScreenLayout { widgets, from_pack: true }
    }
}

fn widget(x: f32, y: f32, w: f32, h: f32) -> Widget {
    Widget { x, y, w, h }
}

/// Our own layout of each screen (when the pack lacks the template, or some role is missing in it).
pub fn own_layout(t: Screen) -> ScreenLayout {
    let widgets = match t {
        Screen::Input => vec![
            (Role::Account, widget(271.0, 230.0, 200.0, 22.0)),
            (Role::Password, widget(271.0, 270.0, 200.0, 22.0)),
            (Role::Enter, widget(321.0, 310.0, 100.0, 26.0)),
        ],
        Screen::Servers => {
            vec![(Role::List, widget(221.0, 150.0, 300.0, 200.0)), (Role::Enter, widget(321.0, 370.0, 100.0, 26.0))]
        }
        Screen::Characters => vec![
            (Role::List, widget(221.0, 150.0, 300.0, 200.0)),
            (Role::Enter, widget(251.0, 370.0, 100.0, 26.0)),
            (Role::Create, widget(391.0, 370.0, 100.0, 26.0)),
        ],
        Screen::Creation => vec![
            (Role::Breeds, widget(221.0, 120.0, 300.0, 160.0)),
            (Role::Name, widget(271.0, 300.0, 200.0, 22.0)),
            (Role::Create, widget(321.0, 340.0, 100.0, 26.0)),
        ],
        Screen::Game => vec![],
    };
    ScreenLayout { widgets, from_pack: false }
}

const LINE_HEIGHT: f32 = 18.0;

pub struct Ui {
    pub screen: Screen,
    pub account: String,
    pub password: String,
    pub new_name: String,
    pub chat: String,
    pub focus: Option<Role>,
    pub chat_focused: bool,
    pub notice: Option<String>,
    pub servers: Vec<ServerStatus>,
    pub characters: Vec<CharacterSummary>,
    pub selected: usize,
    pub breed: u16,
    pub gender: Gender,
    pub version: String,
    pub preferred_server: Option<ServerId>,
    layouts: Vec<(Screen, ScreenLayout)>,
    key: Option<String>,
    ticket: Option<Ticket>,
}

impl Ui {
    pub fn new(rec: Option<&Resources>) -> Self {
        let mut layouts = Vec::new();
        for (t, template, roles) in [
            (Screen::Input, LOGIN_TEMPLATE, &[Role::Account, Role::Password, Role::Enter][..]),
            (Screen::Servers, SERVERS_TEMPLATE, &[Role::List, Role::Enter][..]),
            (Screen::Characters, CHARACTERS_TEMPLATE, &[Role::List, Role::Enter, Role::Create][..]),
            (Screen::Creation, CREATION_TEMPLATE, &[Role::Breeds, Role::Name, Role::Create][..]),
        ] {
            let own = own_layout(t);
            let l = rec
                .and_then(|r| r.layout(template))
                .map(|l| ScreenLayout::from_template(&l, roles))
                .filter(|l| roles.iter().all(|p| l.widget(*p).is_some()))
                .unwrap_or(own);
            layouts.push((t, l));
        }
        Ui {
            screen: Screen::Input,
            account: String::new(),
            password: String::new(),
            new_name: String::new(),
            chat: String::new(),
            focus: Some(Role::Account),
            chat_focused: false,
            notice: None,
            servers: Vec::new(),
            characters: Vec::new(),
            selected: 0,
            breed: 1,
            gender: Gender::Male,
            version: retro_protocol::CLIENT_VERSION.into(),
            preferred_server: None,
            layouts,
            key: None,
            ticket: None,
        }
    }

    pub fn layout(&self, t: Screen) -> ScreenLayout {
        self.layouts.iter().find(|(x, _)| *x == t).map(|(_, l)| l.clone()).unwrap_or_else(|| own_layout(t))
    }

    fn field(&mut self, p: Role) -> Option<&mut String> {
        match p {
            Role::Account => Some(&mut self.account),
            Role::Password => Some(&mut self.password),
            Role::Name => Some(&mut self.new_name),
            _ => None,
        }
    }

    // ------------------------------------------------------------ player input

    pub fn event(&mut self, e: Event, game: &mut GameState) -> Vec<Request> {
        match (self.screen, e) {
            (Screen::Game, Event::Click { x, y }) => {
                if y < MAP_HEIGHT {
                    self.chat_focused = false;
                    game.click(x, y).into_iter().map(Request::Game).collect()
                } else {
                    self.chat_focused = true;
                    vec![]
                }
            }
            (Screen::Game, Event::Text(c)) => {
                self.chat_focused = true;
                if self.chat.chars().count() < 200 {
                    self.chat.push(c);
                }
                vec![]
            }
            (Screen::Game, Event::Backspace) => {
                self.chat.pop();
                vec![]
            }
            (Screen::Game, Event::Confirm) => {
                let t = std::mem::take(&mut self.chat);
                game.speak(&t).into_iter().map(Request::Game).collect()
            }
            (_, Event::Click { x, y }) => self.click(x, y),
            (_, Event::Text(c)) => {
                if let Some(f) = self.focus.and_then(|p| self.field(p)) {
                    if f.chars().count() < 40 && !c.is_control() {
                        f.push(c);
                    }
                }
                vec![]
            }
            (_, Event::Backspace) => {
                if let Some(f) = self.focus.and_then(|p| self.field(p)) {
                    f.pop();
                }
                vec![]
            }
            (_, Event::NextField) => {
                self.focus = match self.focus {
                    Some(Role::Account) => Some(Role::Password),
                    Some(Role::Password) => Some(Role::Account),
                    o => o,
                };
                vec![]
            }
            (_, Event::Confirm) => self.press(match self.screen {
                Screen::Creation => Role::Create,
                _ => Role::Enter,
            }),
        }
    }

    fn click(&mut self, x: f32, y: f32) -> Vec<Request> {
        let l = self.layout(self.screen);
        for (p, c) in &l.widgets {
            if !c.contains(x, y) {
                continue;
            }
            match p {
                Role::Account | Role::Password | Role::Name => self.focus = Some(*p),
                Role::List | Role::Breeds => {
                    let i = ((y - c.y) / LINE_HEIGHT) as usize;
                    if *p == Role::Breeds {
                        self.breed = (i as u16 + 1).min(self.available_breeds().max(1));
                    } else {
                        self.selected = i;
                    }
                }
                Role::Enter | Role::Create => return self.press(*p),
            }
        }
        vec![]
    }

    fn available_breeds(&self) -> u16 {
        12
    }

    fn press(&mut self, p: Role) -> Vec<Request> {
        self.notice = None;
        match (self.screen, p) {
            (Screen::Input, Role::Enter) => {
                if self.account.is_empty() || self.password.is_empty() {
                    self.notice = Some(texts::TYPE_ACCOUNT_AND_PASSWORD.into());
                    return vec![];
                }
                self.notice = Some(texts::CONNECTING.into());
                vec![Request::ConnectLogin]
            }
            (Screen::Servers, Role::Enter) => match self.servers.get(self.selected) {
                Some(s) => vec![Request::Send(C::SelectServer(s.id))],
                None => vec![],
            },
            (Screen::Characters, Role::Enter) => match self.characters.get(self.selected) {
                Some(p) => vec![Request::Send(C::SelectCharacter(p.id))],
                None => {
                    self.notice = Some(texts::CREATE_A_CHARACTER.into());
                    vec![]
                }
            },
            (Screen::Characters, Role::Create) => {
                self.screen = Screen::Creation;
                self.focus = Some(Role::Name);
                vec![]
            }
            (Screen::Creation, Role::Create) => {
                if self.new_name.trim().len() < 2 {
                    self.notice = Some(texts::TYPE_A_NAME.into());
                    return vec![];
                }
                vec![Request::Send(C::CreateCharacter {
                    name: self.new_name.trim().to_owned(),
                    breed: BreedId(self.breed),
                    gender: self.gender,
                    colors: [Color::NONE; 3],
                })]
            }
            _ => vec![],
        }
    }

    // ------------------------------------------------------------ server messages

    /// One server message (login or game).
    pub fn message(&mut self, m: &S, game: &mut GameState) -> Vec<Request> {
        let mut out = Vec::new();
        match m {
            S::LoginKey(k) => {
                self.key = Some(k.clone());
                match cipher::encrypt_password(&self.password, k) {
                    Ok(password) => {
                        out.push(Request::Send(C::Version(self.version.clone())));
                        out.push(Request::Send(C::Account(self.account.clone())));
                        out.push(Request::Send(C::Password(password)));
                        out.push(Request::Send(C::RequestQueue));
                    }
                    Err(e) => self.notice = Some(texts::password_error(&e)),
                }
            }
            S::AccountRefused { reason, .. } => {
                self.screen = Screen::Input;
                self.notice = Some(match reason {
                    'f' => texts::WRONG_CREDENTIALS.into(),
                    'v' => texts::VERSION_REFUSED.into(),
                    'b' => texts::ACCOUNT_BANNED.into(),
                    'd' => texts::ACCOUNT_ALREADY_CONNECTED.into(),
                    o => texts::login_refused(*o),
                });
            }
            S::ServerStatuses(v) => self.servers = v.clone(),
            S::AccountAccepted { .. } => out.push(Request::Send(C::RequestServers)),
            S::AccountServers { .. } => {
                self.screen = Screen::Servers;
                self.notice = None;
                self.selected =
                    self.preferred_server.and_then(|p| self.servers.iter().position(|s| s.id == p)).unwrap_or(0);
                if let (Some(_), 1) = (self.preferred_server, self.servers.len()) {
                    out.extend(self.press(Role::Enter));
                }
            }
            S::ServerRefused(m) => {
                self.notice = Some(if m == "d" { texts::SERVER_STARTING.into() } else { texts::server_refused(m) })
            }
            S::GameAddress { host, port, ticket } => {
                self.ticket = Some(ticket.clone());
                out.push(Request::ConnectGame { host: host.clone(), port: *port });
            }
            S::GameHello => {
                if let Some(b) = self.ticket.clone() {
                    out.push(Request::Send(C::SendTicket(b)));
                }
            }
            S::TicketAccepted(_) => out.push(Request::Send(C::RequestRegionalVersion)),
            S::TicketRefused => {
                self.screen = Screen::Input;
                self.notice = Some(texts::TICKET_REFUSED.into());
            }
            S::RegionalVersion(_) => out.push(Request::Send(C::RequestCharacters)),
            S::CharacterList { characters, .. } => {
                self.characters = characters.clone();
                self.screen = Screen::Characters;
                self.selected = self.characters.iter().position(|p| p.name == self.new_name).unwrap_or(0);
            }
            S::CreationRefused(r) => self.notice = Some(texts::creation_refused(r)),
            S::SelectedCharacter(_) => {
                self.screen = Screen::Game;
                out.extend(game.apply(m).into_iter().map(Request::Game));
                out.push(Request::Send(C::CreateGame(1)));
            }
            S::SelectionRefused => self.notice = Some(texts::SELECTION_REFUSED.into()),
            _ => out.extend(game.apply(m).into_iter().map(Request::Game)),
        }
        out
    }

    // ------------------------------------------------------------ drawing

    /// The whole scene: the current screen (with the map, in game).
    pub fn scene(&self, game: &GameState, rec: Option<&mut Resources>) -> Scene {
        let mut c = match (self.screen, rec) {
            (Screen::Game, Some(r)) => {
                let mut c = game.scene(r, WIDTH, HEIGHT, (0.0, 0.0));
                self.game_panel(&mut c, game, r);
                c
            }
            _ => Scene::new(WIDTH, HEIGHT, [24, 28, 36, 255]),
        };
        let ui = |depth| DrawOrder { layer: layer::UI, depth };
        let text = |c: &mut Scene, x: f32, y: f32, t: &str, color: [u8; 4], p: i64| {
            c.push(ui(p), Drawing::Text { x, y, text: t.to_owned(), color, scale: 1 })
        };
        let title = match self.screen {
            Screen::Input => texts::LOGIN_TITLE,
            Screen::Servers => texts::SERVERS_TITLE,
            Screen::Characters => texts::CHARACTERS_TITLE,
            Screen::Creation => texts::CREATION_TITLE,
            Screen::Game => "",
        };
        if self.screen != Screen::Game {
            text(&mut c, 271.0, 80.0, title, [240, 220, 160, 255], 3);
            let l = self.layout(self.screen);
            for (p, k) in &l.widgets {
                let focus = self.focus == Some(*p);
                let background = match p {
                    Role::Enter | Role::Create => [90, 110, 60, 255],
                    _ if focus => [70, 70, 90, 255],
                    _ => [48, 50, 62, 255],
                };
                c.push(ui(1), Drawing::Rect { x: k.x, y: k.y, width: k.w, height: k.h, color: background });
                let (label, value) = match p {
                    Role::Account => (texts::ACCOUNT_LABEL, self.account.clone()),
                    Role::Password => (texts::PASSWORD_LABEL, "*".repeat(self.password.chars().count())),
                    Role::Name => (texts::NAME_LABEL, self.new_name.clone()),
                    Role::Enter => (
                        "",
                        if self.screen == Screen::Characters {
                            texts::PLAY_BUTTON.into()
                        } else {
                            texts::ENTER_BUTTON.into()
                        },
                    ),
                    Role::Create => ("", texts::CREATE_BUTTON.into()),
                    Role::List | Role::Breeds => ("", String::new()),
                };
                if !label.is_empty() {
                    text(&mut c, k.x - 60.0, k.y + 7.0, label, [200, 200, 210, 255], 2);
                }
                let cursor = if focus { "_" } else { "" };
                text(&mut c, k.x + 6.0, k.y + (k.h - 8.0) / 2.0, &format!("{value}{cursor}"), [255, 255, 255, 255], 2);
                if matches!(p, Role::List | Role::Breeds) {
                    let lines: Vec<String> = match (self.screen, p) {
                        (Screen::Servers, _) => {
                            self.servers.iter().map(|s| texts::server_row(s.id, s.state == 1)).collect()
                        }
                        (Screen::Characters, _) => {
                            self.characters.iter().map(|p| texts::character_row(&p.name, p.level)).collect()
                        }
                        _ => (1..=self.available_breeds()).map(texts::breed_by_number).collect(),
                    };
                    let sel =
                        if *p == Role::Breeds { usize::from(self.breed.saturating_sub(1)) } else { self.selected };
                    for (i, t) in lines.iter().enumerate() {
                        let y = k.y + i as f32 * LINE_HEIGHT;
                        if y + LINE_HEIGHT > k.y + k.h {
                            break;
                        }
                        if i == sel {
                            c.push(
                                ui(2),
                                Drawing::Rect { x: k.x, y, width: k.w, height: LINE_HEIGHT, color: [90, 90, 130, 255] },
                            );
                        }
                        text(&mut c, k.x + 6.0, y + 5.0, t, [235, 235, 235, 255], 3);
                    }
                }
            }
        }
        if let Some(a) = &self.notice {
            text(&mut c, 20.0, HEIGHT as f32 - 20.0, a, [255, 200, 120, 255], 20);
        }
        c
    }

    /// Bottom panel in game: chat, speech field, stats and spell bar.
    fn game_panel(&self, c: &mut Scene, game: &GameState, rec: &Resources) {
        let ui = |depth| DrawOrder { layer: layer::UI, depth };
        let y0 = MAP_HEIGHT;
        c.push(
            ui(0),
            Drawing::Rect { x: 0.0, y: y0, width: WIDTH as f32, height: HEIGHT as f32 - y0, color: [30, 30, 38, 255] },
        );
        // chat: last lines
        for (i, l) in game.chat.iter().rev().take(6).enumerate() {
            c.push(
                ui(1),
                Drawing::Text {
                    x: 8.0,
                    y: y0 + 88.0 - i as f32 * 12.0,
                    text: format!("{}: {}", l.name, l.text),
                    color: [220, 220, 220, 255],
                    scale: 1,
                },
            );
        }
        let field_color = if self.chat_focused { [60, 60, 80, 255] } else { [44, 44, 54, 255] };
        c.push(ui(1), Drawing::Rect { x: 4.0, y: y0 + 102.0, width: 380.0, height: 16.0, color: field_color });
        c.push(
            ui(2),
            Drawing::Text {
                x: 8.0,
                y: y0 + 106.0,
                text: format!("> {}_", self.chat),
                color: [255, 255, 255, 255],
                scale: 1,
            },
        );
        // stats (minimal C18)
        let mut lines = Vec::new();
        if let Some(a) = &game.stats {
            if let Some((v, m)) = a.life() {
                lines.push(texts::life(v, m));
            }
            if let (Some(pa), Some(pm)) = (a.ap(), a.mp()) {
                lines.push(texts::ap_mp(pa.value(), pm.value()));
            }
            if let Some(k) = a.kamas() {
                lines.push(texts::kamas(k));
            }
        }
        if let Some((u, m)) = game.pods {
            lines.push(texts::pods(u, m));
        }
        if let Some(m) = &game.map {
            let place = rec
                .lang
                .maps
                .describe(m.id)
                .map(|(n, x, y)| format!("{n} [{x},{y}]"))
                .unwrap_or_else(|| texts::map_by_number(m.id));
            lines.insert(0, place);
        }
        for (i, l) in lines.iter().enumerate() {
            c.push(
                ui(1),
                Drawing::Text {
                    x: 400.0,
                    y: y0 + 8.0 + i as f32 * 12.0,
                    text: l.clone(),
                    color: [230, 230, 180, 255],
                    scale: 1,
                },
            );
        }
        // spell bar: positions 1 to 10
        for slot in 1..=10u8 {
            let x = 400.0 + f32::from(slot - 1) * 33.0;
            let y = y0 + 84.0;
            c.push(ui(1), Drawing::Rect { x, y, width: 30.0, height: 30.0, color: [56, 56, 70, 255] });
            if let Some(f) = game.spells.iter().find(|f| f.in_bar() == Some(slot)) {
                let name = rec.lang.spells.get(&f.id).map_or_else(|| f.id.to_string(), |x| x.name.clone());
                let short: String = name.chars().take(3).collect();
                c.push(
                    ui(2),
                    Drawing::Text { x: x + 3.0, y: y + 11.0, text: short, color: [255, 255, 255, 255], scale: 1 },
                );
            }
        }
    }
}
