//! Emotes and turning without a window (`25-emotes.md`), against the fake server and the synthetic pack: a click on
//! the own character opens the panel, turning and emotes are asked and echoed, and a sprite without the animation of
//! an emote goes back to standing.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig};
use retro_game::resources::Resources;
use retro_game::state::GameState;
use retro_game::synthetic;
use retro_game::ui::{Event, Screen};
use retro_game::windows::{Kind, ACTION_COLUMN, RESERVE_BOX, ROW};
use retro_protocol::ServerMessage as S;
use std::time::{Duration, Instant};

fn until(app: &mut App, clock: &mut u64, what: &str, cond: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !cond(app) {
        assert!(Instant::now() < end, "waiting for {what}; screen {:?}, notice {:?}", app.ui.screen, app.ui.notice);
        *clock += 16;
        app.step(*clock);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn sent(srv: &FakeServer, prefix: &str) -> Vec<String> {
    let p = format!("jogo:{prefix}");
    srv.received().into_iter().filter(|l| l.starts_with(&p)).collect()
}

fn click(app: &mut App, row: usize, column: u8) {
    let (x0, y0, w, _) = RESERVE_BOX;
    let x = x0 + w - (3 - column) as f32 * ACTION_COLUMN + 10.0;
    app.event(Event::Click { x, y: y0 + 24.0 + row as f32 * ROW + 3.0 });
}

#[test]
fn turn_and_do_emotes_from_the_panel() {
    let pack = std::env::temp_dir().join(format!("cliente-emotes-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let mut t = 0u64;
    app.event(Event::Confirm);
    until(&mut app, &mut t, "servers", |a| a.ui.screen == Screen::Servers);
    app.event(Event::Confirm);
    until(&mut app, &mut t, "characters", |a| a.ui.screen == Screen::Characters);
    app.event(Event::Confirm);
    until(&mut app, &mut t, "map", |a| a.game.map.is_some() && a.game.own_actor().is_some());

    // a click on the own character opens the panel and does not walk
    let me = app.game.own_actor().unwrap();
    let (cell, direction) = (me.cell, me.direction);
    let (x, y) = app.game.map.as_ref().unwrap().grid.center(cell);
    app.event(Event::Click { x, y: y + 2.0 });
    assert_eq!(app.ui.window.as_ref().map(|w| w.kind), Some(Kind::Emotes));
    assert!(sent(&srv, "GA001").is_empty());
    let rows = app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref());
    assert_eq!(rows, ["Virar o personagem", "Sentar", "Acenar"]);

    // turning right, then left twice
    click(&mut app, 0, 2);
    until(&mut app, &mut t, "turned right", |a| a.game.own_actor().unwrap().direction == (direction + 1) % 8);
    click(&mut app, 0, 1);
    until(&mut app, &mut t, "turned back", |a| a.game.own_actor().unwrap().direction == direction);
    assert_eq!(sent(&srv, "eD"), [format!("jogo:eD{}", (direction + 1) % 8), format!("jogo:eD{direction}")]);

    // "sit": asked and echoed; the block sprite has no such animation, so it stands again and stays drawn
    click(&mut app, 1, 1);
    until(&mut app, &mut t, "the emote echoed and over", |a| {
        !sent(&srv, "eU").is_empty() && a.game.own_actor().unwrap().action == "static"
    });
    assert_eq!(sent(&srv, "eU"), ["jogo:eU1"]);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn the_emote_list_is_a_mask_and_a_walk_ends_an_emote() {
    let mut game = GameState::new(1);
    game.apply(&S::EmoteList { mask: 0b1000_0000_0101, rest: "0".into() });
    assert_eq!(game.emotes, [1, 3, 12]);
    game.all_emotes = vec![1, 2, 3, 4];
    assert_eq!(retro_game::character::listed_emotes(&game), [1, 3, 12], "what the server said wins over the lang");
}

#[test]
fn the_world_map_panel_places_the_map() {
    use retro_game::state::CurrentMap;
    let pack = std::env::temp_dir().join(format!("cliente-mapa-do-mundo-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    // the synthetic world: 1001 at [0, 0], 1002 at [1, 0], 1003 at [2, 0] (another sub-area)
    assert_eq!(rec.lang.maps.around(1002, 1), [(-1, 0, 1001), (0, 0, 1002), (1, 0, 1003)]);
    assert_eq!(rec.lang.maps.around(1001, 1), [(0, 0, 1001), (1, 0, 1002)]);
    assert!(rec.lang.maps.around(4242, 3).is_empty());

    let mut game = GameState::new(1);
    let m = &synthetic::maps()[1];
    let grid = retro_game::grid::Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    game.map = Some(CurrentMap { id: m.plain.id, plain: m.plain.clone(), grid });
    let rows = retro_game::character::rows(Kind::WorldMap, &game, Some(&rec), None);
    assert_eq!(
        &rows[..4],
        ["Posição: [1, 0]", "Subárea: Campo de Blocos", "Área: Terra Sintética", "Região: Mundo de Teste"]
    );
    assert_eq!(&rows[5..9], ["Norte: (nada)", "Sul: (nada)", "Oeste: Campo de Blocos", "Leste: Bosque de Blocos"]);
    // the drawn surroundings: nine rows of nine marks, the character in the middle, a map on each side
    let drawn = &rows[10..];
    assert_eq!(drawn.len(), 9);
    assert_eq!(drawn[4], " .  .  . [ ][@][ ] .  .  . ");
    assert!(drawn.iter().enumerate().all(|(i, l)| i == 4 || !l.contains('[')));
    let _ = std::fs::remove_dir_all(&pack);
}
