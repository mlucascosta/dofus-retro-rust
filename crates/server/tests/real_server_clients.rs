//! The windowless clients against the Rust server with the whole data pack, on 127.0.0.1, in one process: the probe of
//! `headless-client` (login, character, map, walk over an exit) and the `client` application driven by its script
//! (inventory window, wear an item). The server is built as the binary builds it (`server::build_game`).
//! Does nothing without `DOFUS_RETRO_DADOS` (the pack folder); the pack is only read.

use client::app::{App, SilentPlayer};
use client::script::{item_script, Outcome, Script};
use game_server::{persist, Shared as GameShared};
use headless_client::{probe, Options, StepTarget};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::resources::Resources;
use retro_game::ui::{Event, Screen};
use retro_protocol::ids::ServerId;
use retro_protocol::CLIENT_VERSION;
use server::{build_game, Tables};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use store::Store;

const TIMEOUT: Duration = Duration::from_secs(10);
/// A map of the pack whose exit on cell 226 leads to map 6824 (arrival cell 311), and a cell to start on.
const FROM: (u32, i32) = (6825, 240);
const EXIT: (i32, u32) = (226, 6824);
/// A level 1 hat of the pack, worn on the head (position 6).
const HAT: u32 = 940;

struct Running {
    login: String,
    game: Arc<GameShared>,
    dir: PathBuf,
}

/// The pack folder, when the variable names it.
fn pack() -> Option<PathBuf> {
    std::env::var_os("DOFUS_RETRO_DADOS").map(PathBuf::from)
}

/// Builds the game from the pack, starting every character on `start`, and serves login and game on free ports.
fn serve(pack: &Path, start: (u32, i32), tag: &str) -> Running {
    let dir = std::env::temp_dir().join(format!("server-real-clients-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let tickets = new_shared_tickets();
    let loaded = persist::load(store).unwrap();
    let tables = Tables { pack: Some(pack.to_path_buf()), start: Some(start), ..Tables::default() };
    let game = Arc::new(build_game(ServerId(601), loaded, tickets.clone(), &tables).expect("the tables load"));
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let shared = game.clone();
    std::thread::spawn(move || game_server::serve(game_listener, shared));
    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let login = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::parse("smoke:pass:Tester\n").unwrap(),
        servers: vec![ServerEntry { id: ServerId(601), host: "127.0.0.1".into(), port: game_port }],
    };
    let login_state = Arc::new(LoginShared::with_tickets(config, tickets));
    std::thread::spawn(move || login_server::serve(login_listener, login_state));
    Running { login, game, dir }
}

fn options(running: &Running, pack: &Path, name: &str) -> Options {
    Options {
        login: running.login.clone(),
        account: "smoke".into(),
        password: "pass".into(),
        name: name.into(),
        timeout: TIMEOUT,
        wait_before_game: Duration::ZERO,
        pack: Some(pack.to_path_buf()),
        ..Options::default()
    }
}

#[test]
fn the_probe_enters_and_walks_over_an_exit() {
    let Some(pack) = pack() else { return };
    let running = serve(&pack, FROM, "walk");
    let mut o = options(&running, &pack, "Passo");
    o.targets = vec![StepTarget::Cell(EXIT.0 as u16)];
    let mut out = Vec::new();
    let report = probe(&o, &mut out).unwrap_or_else(|e| panic!("{e}\n{}", String::from_utf8_lossy(&out)));
    let text = String::from_utf8_lossy(&out);
    assert_eq!(report.maps, [FROM.0, EXIT.1], "entry on the start map, then the exit's map: {text}");
    assert!(report.unknown.is_empty(), "every message the server sends is known: {:?}", report.unknown);
    let _ = std::fs::remove_dir_all(&running.dir);
}

#[test]
fn the_client_script_opens_the_inventory_and_wears_a_hat() {
    let Some(pack) = pack() else { return };
    let running = serve(&pack, FROM, "wear");
    // the character is made by the probe, the hat goes in its bag before it is selected again
    let o = options(&running, &pack, "Chapeu");
    probe(&o, &mut Vec::new()).expect("the character is created and enters the map");
    {
        let mut inventories = running.game.inventories.lock().unwrap();
        let id = inventories.create(&running.game.items, "Chapeu", HAT, 1, false, 0);
        assert!(id > 0);
    }
    let resources = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(resources), running.login.clone(), Box::new(SilentPlayer::default()));
    app.ui.account = "smoke".into();
    app.ui.password = "pass".into();
    let mut script = Script::new(item_script(&format!("inventory+wear:{HAT}:6")).unwrap());
    let mut t = 0u64;
    let end = Instant::now() + Duration::from_secs(60);
    let mut outcome = Outcome::Running;
    let mut entered = None;
    while outcome == Outcome::Running {
        assert!(Instant::now() < end, "script stuck: {}", script.log.join("\n"));
        t += 16;
        app.step(t);
        if entered != Some(app.ui.screen) && app.ui.screen != Screen::Game {
            entered = Some(app.ui.screen);
            app.event(Event::Confirm);
        }
        if app.ui.screen == Screen::Game && app.game.map.is_some() {
            outcome = script.tick(&mut app, t);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let log = script.log.join("\n");
    assert_eq!(outcome, Outcome::Finished, "{log}");
    let hat = app.game.items.values().find(|i| i.model == HAT).expect("the hat is in the bag");
    assert_eq!(hat.position, Some(6), "the hat is worn on the head: {log}");
    assert!(app.unknown.is_empty(), "every message the server sends is known: {:?}", app.unknown);
    let _ = std::fs::remove_dir_all(&running.dir);
}
