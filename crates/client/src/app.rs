//! The windowless application: ties together UI, game state, resources, network and sound. The windowed shell only
//! calls [`App::step`], [`App::event`] and [`App::frame`]; the tests do the same, without a window.

use crate::net::{Connection, Incoming};
use retro_data::destination::PlainMap;
use retro_data::png::Image;
use retro_game::compositor::{CpuCompositor, Painter};
use retro_game::resources::Resources;
use retro_game::sound::SoundCommand;
use retro_game::state::{GameState, Output};
use retro_game::texts;
use retro_game::ui::{Event, Request, Ui};

/// Who plays sound (the shell with audio); without the `sound` feature, nobody.
pub trait SoundPlayer {
    fn play(&mut self, c: &SoundCommand);
}

/// Keeps the commands (for tests and for running without audio).
#[derive(Default)]
pub struct SilentPlayer {
    pub heard: Vec<SoundCommand>,
}

impl SoundPlayer for SilentPlayer {
    fn play(&mut self, c: &SoundCommand) {
        if self.heard.len() < 10_000 {
            self.heard.push(c.clone());
        }
    }
}

pub struct App {
    pub ui: Ui,
    pub game: GameState,
    pub resources: Option<Resources>,
    pub login: String,
    pub player: Box<dyn SoundPlayer>,
    connection: Option<Connection>,
    compositor: CpuCompositor,
    /// Original client folder (with `data/maps`), to open maps the data pack does not have.
    pub client_dir: Option<std::path::PathBuf>,
    /// Server messages the core did not understand: by their first two letters, how many and one sample.
    pub unknown: std::collections::BTreeMap<String, (usize, String)>,
    /// Every message sent and received, in order (`>` sent, `<` received), up to [`TRAFFIC_LIMIT`] lines.
    pub traffic: Vec<String>,
    /// The player asked to leave the program (the shell closes the window).
    pub quit: bool,
    /// Where the client keeps what the server does not (the equipment sets and the custom keys); none: nowhere.
    pub store_path: Option<std::path::PathBuf>,
}

/// Most lines kept in [`App::traffic`].
pub const TRAFFIC_LIMIT: usize = 100_000;

impl App {
    pub fn new(resources: Option<Resources>, login: String, player: Box<dyn SoundPlayer>) -> Self {
        let mut resources = resources;
        let mut game = GameState::new(0x5eed);
        // what a characteristic point costs, from the table the pack carries beside the server tables
        if let Some(r) = &resources {
            let table = std::fs::read_to_string(r.root.join("servidor").join("custos-capital.txt")).unwrap_or_default();
            game.boost_costs = retro_game::boost_cost::BoostCosts::read(&table);
        }
        App {
            ui: Ui::new(resources.as_mut()),
            game,
            resources,
            login,
            player,
            connection: None,
            compositor: CpuCompositor::default(),
            client_dir: None,
            unknown: std::collections::BTreeMap::new(),
            traffic: Vec::new(),
            quit: false,
            store_path: None,
        }
    }

    fn notify(&mut self, t: impl Into<String>) {
        self.ui.notice = Some(t.into());
    }

    fn run(&mut self, requests: Vec<Request>) {
        let mut queue = std::collections::VecDeque::from(requests);
        while let Some(p) = queue.pop_front() {
            match p {
                Request::ConnectLogin => {
                    let login = self.login.clone();
                    self.connect(&login);
                }
                Request::ConnectGame { host, port } => {
                    if let Some(c) = self.connection.take() {
                        c.close();
                    }
                    self.connect(&format!("{host}:{port}"));
                }
                Request::Send(m) => {
                    if self.traffic.len() < TRAFFIC_LIMIT {
                        self.traffic.push(format!("> {}", m.write()));
                    }
                    if let Some(c) = &mut self.connection {
                        if let Err(e) = c.send(&m) {
                            self.notify(texts::network_error(&e));
                        }
                    }
                }
                Request::Disconnect => {
                    if let Some(c) = self.connection.take() {
                        c.close();
                    }
                }
                Request::Quit => {
                    if let Some(c) = self.connection.take() {
                        c.close();
                    }
                    self.quit = true;
                }
                Request::Game(Output::Send(m)) => queue.push_back(Request::Send(m)),
                Request::Game(Output::Sound(c)) => self.player.play(&c),
                Request::Game(Output::LoadMap { map, data, key }) => {
                    let plain = self.open_map(map.0, &data.0, &key.0);
                    match (plain, &self.resources) {
                        (Some(plain), Some(rec)) => {
                            let s = self.game.map_loaded(rec, plain);
                            queue.extend(s.into_iter().map(Request::Game));
                        }
                        _ => self.notify(texts::map_not_in_pack(i64::from(map.0))),
                    }
                }
            }
        }
    }

    /// The map from the data pack (plain) or, without it, the original file decrypted with the key.
    fn open_map(&self, id: u32, data: &str, key: &str) -> Option<PlainMap> {
        if let Some(m) = self.resources.as_ref().and_then(|r| r.map(id, Some(data))) {
            return Some(m);
        }
        let folder = self.client_dir.as_ref()?.join("data").join("maps");
        let prefix = format!("{id}_{data}");
        let file = std::fs::read_dir(&folder)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefix)))?;
        let a = retro_data::map::MapFile::open(file).ok()?;
        PlainMap::from_file(&a, key).ok()
    }

    fn connect(&mut self, address: &str) {
        match Connection::open(address) {
            Ok(c) => self.connection = Some(c),
            Err(e) => self.notify(texts::could_not_connect(address, &e)),
        }
    }

    /// Reads the network and advances the game clock.
    pub fn step(&mut self, now_ms: u64) {
        let mut arrivals = Vec::new();
        if let Some(c) = &self.connection {
            while let Ok(x) = c.arrivals.try_recv() {
                arrivals.push(x);
            }
        }
        for x in arrivals {
            match x {
                Incoming::Message(m) => {
                    if self.traffic.len() < TRAFFIC_LIMIT {
                        self.traffic.push(format!("< {}", m.write()));
                    }
                    if let retro_protocol::ServerMessage::Unknown(t) = &m {
                        let e = self.unknown.entry(t.chars().take(2).collect()).or_insert((0, t.clone()));
                        e.0 += 1;
                    }
                    let p = self.ui.message(&m, &mut self.game);
                    self.run(p);
                }
                Incoming::Closed(reason) => {
                    // the login closes after sending the game address: only report it if nobody opened another connection
                    if self.ui.screen == retro_game::ui::Screen::Game {
                        self.notify(reason);
                    }
                }
            }
        }
        if let Some(rec) = &mut self.resources {
            self.game.sync_spell_levels(&rec.lang);
            let s = self.game.advance(rec, now_ms);
            self.run(s.into_iter().map(Request::Game).collect());
        }
        self.keep_store();
    }

    /// Reads what a past session kept for the characters (equipment sets, custom keys) from the file at `path` and
    /// keeps writing it there. A missing or unreadable file is a new player.
    pub fn use_store(&mut self, path: std::path::PathBuf) {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        self.ui.load_store(&text);
        self.store_path = Some(path);
    }

    /// Writes the store when the character changed a set or a key (a failure is told to the player, not hidden).
    fn keep_store(&mut self) {
        let Some(path) = self.store_path.clone() else { return };
        let Some(text) = self.ui.sync_store(&self.game) else { return };
        if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Err(e) = std::fs::write(&path, text) {
            self.notify(texts::store_error(&e));
        }
    }

    /// Asks to add a friend by name, as the friends window does.
    pub fn add_friend(&mut self, name: &str) {
        self.run(vec![Request::Send(retro_protocol::ClientMessage::FriendAdd { enemy: false, name: name.to_owned() })]);
    }

    /// Moves an item of the bag to a position (wears it there, as the inventory window does).
    pub fn move_item(&mut self, id: u32, position: u8) {
        self.run(vec![Request::Send(retro_protocol::ClientMessage::MoveItem {
            id,
            position: i32::from(position),
            quantity: None,
        })]);
    }

    /// Buys one unit of the shop offer of this model, as the shop window does.
    pub fn buy_one(&mut self, model: u32) {
        self.run(vec![Request::Send(retro_protocol::ClientMessage::ShopBuy { model, quantity: 1 })]);
    }

    /// Sells one unit of the bag item of this number, as the shop window does.
    pub fn sell_one(&mut self, item: u32) {
        self.run(vec![Request::Send(retro_protocol::ClientMessage::ShopSell { item, quantity: 1 })]);
    }

    /// Leaves the exchange (the shop goes when the server answers), as the shop window's close box does.
    pub fn leave_exchange(&mut self) {
        self.run(vec![Request::Send(retro_protocol::ClientMessage::ExchangeLeave)]);
    }

    /// Accepts the trade someone asked for, as the trade window's button does.
    pub fn accept_trade(&mut self) {
        self.run(vec![Request::Send(retro_protocol::ClientMessage::ExchangeAccept)]);
    }

    /// Puts `quantity` of the bag item of this number in the open trade (`EMO+`).
    pub fn trade_item(&mut self, item: u32, quantity: u32) {
        self.run(vec![Request::Send(retro_protocol::ClientMessage::TradeItem { add: true, item, quantity })]);
    }

    /// Sets the kamas offered in the open trade (`EMG`).
    pub fn trade_kamas(&mut self, kamas: i64) {
        self.run(vec![Request::Send(retro_protocol::ClientMessage::TradeKamas(kamas))]);
    }

    /// Says the open trade is fine as it is (`EK`), as the trade window's confirm button does.
    pub fn trade_ready(&mut self) {
        self.run(vec![Request::Send(retro_protocol::ClientMessage::TradeReady)]);
    }

    /// Sends messages as the application would (a click on a boost button, say).
    pub fn send(&mut self, messages: impl IntoIterator<Item = retro_protocol::ClientMessage>) {
        self.run(messages.into_iter().map(Request::Send).collect());
    }

    /// Sends a line to the administrator console (only a character the server allows gets an answer).
    pub fn admin(&mut self, line: &str) {
        self.run(vec![Request::Send(retro_protocol::ClientMessage::AdminCommand(line.to_owned()))]);
    }

    pub fn event(&mut self, e: Event) {
        let p = self.ui.event(e, &mut self.game);
        self.run(p);
    }

    /// A key pressed in the game: true when it is a shortcut of a screen (it opens or closes it, through the same state
    /// models the clicks use) and the shell must not type it; false when it goes on as a typed character.
    pub fn key(&mut self, key: retro_game::shortcut_keys::KeyPress) -> bool {
        match self.ui.shortcut(key, &mut self.game) {
            Some(requests) => {
                self.run(requests);
                true
            }
            None => false,
        }
    }

    /// The current frame, in pixels (742 × 556).
    pub fn frame(&mut self) -> &Image {
        let scene = self.ui.scene(&self.game, self.resources.as_mut());
        match &mut self.resources {
            Some(r) => self.compositor.draw(&scene, r),
            None => self.compositor.draw(&scene, &mut NoPages),
        }
    }
}

struct NoPages;

impl retro_game::resources::PageSource for NoPages {
    fn page(&mut self, _: retro_game::resources::SheetId, _: usize) -> Option<&retro_game::resources::Pages> {
        None
    }
    fn keys(&self, _: retro_game::resources::SheetId) -> Vec<(u8, [u8; 3])> {
        Vec::new()
    }
}
