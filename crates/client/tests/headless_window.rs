//! The whole application without a window (C17 and the game on the map), against the fake server and the synthetic
//! data pack: log in with account and password, pick a server, create and pick a character, see the map with the
//! sprites, click to walk, change map through the edge, talk in the chat, and the sound commands. It is what the
//! window does, only driven by the test.

use client::app::{App, SoundPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig};
use retro_game::resources::Resources;
use retro_game::sound::SoundCommand;
use retro_game::synthetic;
use retro_game::ui::{Event, Role, Screen};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Heard(Arc<Mutex<Vec<SoundCommand>>>);
impl SoundPlayer for Heard {
    fn play(&mut self, c: &SoundCommand) {
        self.0.lock().unwrap().push(c.clone());
    }
}

/// Runs steps until the condition holds (or fails after 10 s).
fn until(app: &mut App, clock: &mut u64, what: &str, cond: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !cond(app) {
        assert!(Instant::now() < end, "waiting for {what}; screen {:?}, notice {:?}", app.ui.screen, app.ui.notice);
        *clock += 16;
        app.step(*clock);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn type_text(app: &mut App, t: &str) {
    for c in t.chars() {
        app.event(Event::Text(c));
    }
}

fn click_role(app: &mut App, p: Role, line: usize) {
    let c = app.ui.layout(app.ui.screen).widget(p).expect("role in layout");
    app.event(Event::Click { x: c.x + 5.0, y: c.y + 5.0 + line as f32 * 18.0 });
}

#[test]
fn log_in_create_play_walk_change_map_and_talk() {
    let pack = std::env::temp_dir().join(format!("cliente-sem-janela-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let srv =
        FakeServer::start(WorldConfig { stroll: Some(Duration::from_millis(300)), ..Default::default() }).unwrap();
    let sounds = Arc::new(Mutex::new(Vec::new()));
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(Heard(sounds.clone())));
    assert!(app.ui.layout(Screen::Input).from_pack, "the synthetic pack layout was used");
    assert_eq!(app.ui.layout(Screen::Input).template.map(|t| t.0), Some("UI_Login"), "drawn from the pack template");
    let mut t = 0u64;

    // login: wrong password first
    click_role(&mut app, Role::Account, 0);
    type_text(&mut app, "conta");
    app.event(Event::NextField);
    type_text(&mut app, "errada");
    app.event(Event::Confirm);
    until(&mut app, &mut t, "password refusal", |a| a.ui.notice.as_deref() == Some("Conta ou senha erradas."));
    for _ in 0..6 {
        app.event(Event::Backspace);
    }
    type_text(&mut app, "segredo");
    click_role(&mut app, Role::Enter, 0);
    until(&mut app, &mut t, "server list", |a| a.ui.screen == Screen::Servers);
    assert_eq!(app.ui.servers.len(), 1);
    click_role(&mut app, Role::Enter, 0);
    until(&mut app, &mut t, "character list", |a| a.ui.screen == Screen::Characters);
    assert!(app.ui.characters.is_empty());

    // creation
    click_role(&mut app, Role::Create, 0);
    assert_eq!(app.ui.screen, Screen::Creation);
    click_role(&mut app, Role::Breeds, 1);
    assert_eq!(app.ui.breed, 2);
    click_role(&mut app, Role::Name, 0);
    type_text(&mut app, "Quadrado");
    click_role(&mut app, Role::Create, 0);
    until(&mut app, &mut t, "character created", |a| a.ui.characters.iter().any(|p| p.name == "Quadrado"));
    let frame = app.frame().clone();
    let slot = app.ui.layout(Screen::Characters).widget(Role::Slot(0)).expect("character slot from the pack");
    assert_eq!(
        frame.point(slot.x as u32, (slot.y + slot.h / 2.0) as u32),
        Some([255, 230, 140, 255]),
        "the selected slot is framed"
    );

    // play
    click_role(&mut app, Role::Enter, 0);
    until(&mut app, &mut t, "map and actors", |a| {
        a.ui.screen == Screen::Game && a.game.map.is_some() && a.game.own_actor().is_some()
    });
    assert_eq!(app.game.map.as_ref().unwrap().id, 1001);
    assert!(app.game.actors.len() >= 2, "me and the NPC");
    assert!(app.game.stats.is_some() && !app.game.spells.is_empty());
    {
        let s = sounds.lock().unwrap();
        assert!(s.iter().any(|c| matches!(c, SoundCommand::Music { id, .. } if id == "musica/1")), "{s:?}");
    }
    // the frame has map and sprite: the avatar (light gray, no colors) on the entry cell
    let me = app.game.own_actor().unwrap().cell;
    let (x, y) = app.game.map.as_ref().unwrap().grid.center(me);
    let img = app.frame().clone();
    // to look at the synthetic image: DOFUS_RETRO_QUADROS=<folder>
    let write = |name: &str, img: &retro_data::png::Image| {
        if let Some(p) = std::env::var_os("DOFUS_RETRO_QUADROS") {
            std::fs::write(std::path::Path::new(&p).join(name), retro_data::png::write(img)).unwrap();
        }
    };
    write("jogo-1001.png", &img);
    assert_eq!(img.point(x as u32, (y - 31.0) as u32), Some([200, 200, 200, 255]), "avatar torso");

    // click the east exit: walks, changes map
    let m = &synthetic::maps()[0];
    let east = *m.exits.keys().max().unwrap();
    let (cx, cy) = app.game.map.as_ref().unwrap().grid.center(east);
    app.event(Event::Click { x: cx, y: cy + 2.0 });
    assert!(!app.game.shown_path.is_empty(), "the path shows up");
    until(&mut app, &mut t, "andando", |a| a.game.own_actor().is_some_and(|e| e.movement.is_some()));
    let walking = app.game.own_actor().unwrap().action.clone();
    assert!(walking == "walk" || walking == "run");
    until(&mut app, &mut t, "changes to map 1002", |a| {
        a.game.map.as_ref().is_some_and(|m| m.id == 1002) && a.game.own_actor().is_some()
    });
    {
        let s = sounds.lock().unwrap();
        assert!(s.iter().any(|c| matches!(c, SoundCommand::Effect { id, .. } if id == "efeito_sonoro/1")), "passos");
        assert!(s.iter().any(|c| matches!(c, SoundCommand::Music { id, .. } if id == "musica/2")));
    }
    let img = app.frame().clone();
    write("jogo-1002.png", &img);
    // on map 1002 the monster group strolls
    until(&mut app, &mut t, "monsters walking", |a| a.game.actors.get(&-2).is_some_and(|g| g.movement.is_some()));

    // chat
    app.event(Event::Click { x: 100.0, y: 540.0 });
    type_text(&mut app, "olá, blocos");
    app.event(Event::Confirm);
    until(&mut app, &mut t, "chat", |a| a.game.chat.iter().any(|l| l.text == "olá, blocos" && l.name == "Quadrado"));
    let _ = app.frame();
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn shot_writes_frames_without_server() {
    let exe = env!("CARGO_BIN_EXE_client");
    let pack = std::env::temp_dir().join(format!("cliente-quadros-pacote-{}", std::process::id()));
    let out = std::env::temp_dir().join(format!("cliente-quadros-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let pack_arg = pack.display().to_string();
    let out_arg = out.display().to_string();
    let r = std::process::Command::new(exe)
        .args(["--pack", &pack_arg, "--shot", &out_arg, "--map", "1001", "--fight"])
        .output()
        .unwrap();
    assert_eq!(r.status.code(), Some(0), "{}", String::from_utf8_lossy(&r.stderr));
    for name in [
        "tela-entrada.png",
        "tela-personagens.png",
        "mapa-1001.png",
        "luta-1001-posicionamento.png",
        "luta-1001-turno.png",
    ] {
        let img = retro_data::png::read(&std::fs::read(out.join(name)).unwrap()).unwrap();
        assert_eq!((img.width, img.height), (742, 556), "{name}");
    }
    let bad = std::process::Command::new(exe).args(["--pack", &pack_arg, "--shot", &out_arg]).output().unwrap();
    assert_eq!(bad.status.code(), Some(2), "--shot without --map");
    let _ = std::fs::remove_dir_all(&pack);
    let _ = std::fs::remove_dir_all(&out);
}
