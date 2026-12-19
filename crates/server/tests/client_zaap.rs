//! The windowless client application (`client::app::App`) using the zaap against the Rust server with the whole data
//! pack, on 127.0.0.1, in one process: the application opens the zaap of the real map 7411, picks a destination from the
//! list it shows and travels; the test checks the map, the cell and the kamas against what the server holds. Does
//! nothing without `DOFUS_RETRO_DADOS` (the pack folder); the pack is only read.
//!
//! Run: `cargo test -q -p server --test client_zaap`

use client::app::{App, SilentPlayer};
use game_server::persist;
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::ui::{Event, Screen};
use retro_protocol::ids::{CellId, ServerId};
use retro_protocol::ClientMessage as C;
use retro_protocol::CLIENT_VERSION;
use server::{build_game, Tables};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use store::Store;

const TIMEOUT: Duration = Duration::from_secs(10);

/// A character row for the test account.
fn character(account: &str, name: &str, map: u32, cell: i32) -> store::CharacterRow {
    store::CharacterRow {
        number: 1,
        account: account.into(),
        name: name.into(),
        breed: 8,
        gender: 0,
        level: 1,
        colors: [-1; 3],
        place: Some((map, cell)),
        xp: None,
        kamas: 500,
        life: None,
        energy: 10000,
        save_point: None,
        group: 0,
        mount_share: 0,
        quests: Vec::new(),
        spells: Vec::new(),
        traits: [0; 6],
        capital: 0,
        spell_points: 0,
        alignment: Default::default(),
    }
}

/// Builds the game from the pack with these characters in the store; every account's password is `pass`.
fn serve(pack: &Path, tag: &str, characters: Vec<store::CharacterRow>, zaaps: Vec<(u64, Vec<u32>)>) -> Running {
    let dir = std::env::temp_dir().join(format!("server-client-zaap-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let mut characters = characters;
    for (n, c) in characters.iter_mut().enumerate() {
        c.number = n as u64 + 1;
    }
    let accounts: String = characters.iter().map(|c| format!("{}:pass:Nick{}\n", c.account, c.name)).collect();
    store.save_players(&store::Players { characters, zaaps, ..store::Players::default() }).unwrap();
    let tickets = new_shared_tickets();
    let loaded = persist::load(store).unwrap();
    let tables = Tables { pack: Some(pack.to_path_buf()), start: None, ..Tables::default() };
    let game = Arc::new(build_game(ServerId(601), loaded, tickets.clone(), &tables).expect("the tables load"));
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let _shared = game.clone();
    std::thread::spawn(move || game_server::serve(game_listener, _shared));
    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let login = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::parse(&accounts).unwrap(),
        servers: vec![ServerEntry { id: ServerId(601), host: "127.0.0.1".into(), port: game_port }],
    };
    let login_state = Arc::new(LoginShared::with_tickets(config, tickets));
    std::thread::spawn(move || login_server::serve(login_listener, login_state));
    Running { login, dir }
}

struct Running {
    login: String,
    dir: PathBuf,
}

fn pack() -> Option<PathBuf> {
    std::env::var_os("DOFUS_RETRO_DADOS").map(PathBuf::from)
}

/// One application with its own clock.
struct Player {
    app: App,
    t: u64,
}

impl Player {
    fn new(pack: &Path, running: &Running, account: &str) -> Player {
        let resources = retro_game::resources::Resources::open(pack, "pt").unwrap();
        let mut app = App::new(Some(resources), running.login.clone(), Box::new(SilentPlayer::default()));
        app.ui.account = account.into();
        app.ui.password = "pass".into();
        Player { app, t: 0 }
    }

    /// One tick of the application, 16 ms of its clock.
    fn pump(&mut self) {
        self.t += 16;
        self.app.step(self.t);
    }

    /// Pumps until `ready` gives a value; panics with `what` after the timeout.
    fn pump_until<T>(&mut self, what: &str, ready: impl Fn(&Player) -> Option<T>) -> T {
        let end = Instant::now() + TIMEOUT;
        loop {
            self.pump();
            if let Some(v) = ready(self) {
                return v;
            }
            assert!(Instant::now() < end, "{what} did not come");
            std::thread::sleep(Duration::from_millis(16));
        }
    }

    /// The map the character stands on.
    fn map(&self) -> u32 {
        self.app.game.map.as_ref().map(|m| m.id).unwrap_or(0)
    }
}

/// The cell of the zaap object on the real map 7411 (skill 114 opens the list), as in the socket tests of the server.
const ZAAP_OBJECT: u16 = 297;

/// The application of a character on 7411 that knows the zaap of 9454 opens the zaap, picks 9454 in the list it shows
/// (the row a click chooses, `Waypoints::go`) and travels: the map changes to 9454, the character stands on its zaap
/// cell 268, the list closes and the 140 kamas of the trip are taken (spec 41 §24).
#[test]
fn the_client_opens_the_zaap_picks_a_destination_and_travels() {
    let Some(pack) = pack() else { return };
    let running = serve(&pack, "zaap", vec![character("alfa", "Alfa", 7411, 262)], vec![(1, vec![9454])]);
    let mut alfa = Player::new(&pack, &running, "alfa");
    let mut entered = None;
    let end = Instant::now() + TIMEOUT;
    while !(alfa.app.ui.screen == Screen::Game && alfa.map() == 7411) {
        alfa.pump();
        if entered != Some(alfa.app.ui.screen) && alfa.app.ui.screen != Screen::Game {
            entered = Some(alfa.app.ui.screen);
            alfa.app.event(Event::Confirm);
        }
        assert!(Instant::now() < end, "the application did not enter the map 7411: {}", alfa.map());
        std::thread::sleep(Duration::from_millis(16));
    }
    assert!(!alfa.app.game.waypoints.open, "no zaap list before the object is used");
    alfa.app.send([C::UseSkill { cell: CellId(ZAAP_OBJECT), skill: 114 }]);
    let row = alfa.pump_until("the zaap list", |p| {
        let w = &p.app.game.waypoints;
        if w.open {
            w.destinations.iter().position(|d| d.map == 9454)
        } else {
            None
        }
    });
    let go: Vec<C> = alfa.app.game.waypoints.go(row).into_iter().collect();
    assert!(matches!(go.as_slice(), [C::ZaapUse(9454)]), "the row of 9454 asks for the trip: {go:?}");
    alfa.app.send(go);
    alfa.pump_until("the map 9454", |p| (p.map() == 9454 && !p.app.game.waypoints.open).then_some(()));
    let cell = alfa.pump_until("the actor on its cell", |p| p.app.game.own_actor().map(|a| a.cell));
    assert_eq!(cell, 268, "on the zaap cell of the destination");
    alfa.pump_until("the sheet with 360 kamas", |p| {
        (p.app.game.stats.as_ref().and_then(|s| s.kamas()) == Some(360)).then_some(())
    });
    let _ = std::fs::remove_dir_all(&running.dir);
}
