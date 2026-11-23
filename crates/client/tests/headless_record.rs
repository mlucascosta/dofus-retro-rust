//! Windowless recording (`31-tutorial.md` §6), against the fake server and the synthetic pack: one PNG per step
//! (entry, servers, characters, map, dialog question) and one more each interval, all readable images of the window
//! size; nothing is opened on the screen.

use client::app::{App, SilentPlayer};
use client::record::{step_name, Recorder};
use headless_client::fake_server::{FakeServer, WorldConfig, NPC_ID};
use retro_game::resources::Resources;
use retro_game::synthetic;
use retro_game::ui::{Event, Screen};
use std::time::{Duration, Instant};

fn until(app: &mut App, rec: &mut Recorder, clock: &mut u64, what: &str, cond: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !cond(app) {
        assert!(Instant::now() < end, "waiting for {what}; screen {:?}, notice {:?}", app.ui.screen, app.ui.notice);
        *clock += 16;
        app.step(*clock);
        rec.tick(app, *clock).unwrap();
        std::thread::sleep(Duration::from_millis(2));
    }
    rec.tick(app, *clock).unwrap();
}

fn names(rec: &Recorder) -> Vec<String> {
    rec.written.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

#[test]
fn one_frame_per_step_and_per_interval() {
    let base = std::env::temp_dir().join(format!("cliente-gravacao-{}", std::process::id()));
    let pack = base.join("pacote");
    let frames = base.join("quadros");
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let res = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(res), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let mut rec = Recorder::new(&frames, 500);
    let mut t = 0u64;

    rec.tick(&mut app, t).unwrap();
    assert_eq!(names(&rec), ["0001-input.png"]);
    // same step, before the interval: nothing new
    rec.tick(&mut app, 100).unwrap();
    assert_eq!(rec.written.len(), 1);
    // the interval passed: one more frame of the same step
    rec.tick(&mut app, 600).unwrap();
    assert_eq!(names(&rec)[1], "0002-input.png");
    t = 600;

    app.event(Event::Confirm);
    until(&mut app, &mut rec, &mut t, "servers", |a| a.ui.screen == Screen::Servers);
    app.event(Event::Confirm);
    until(&mut app, &mut rec, &mut t, "characters", |a| a.ui.screen == Screen::Characters);
    app.event(Event::Confirm);
    until(&mut app, &mut rec, &mut t, "the NPC on the map", |a| a.game.actors.contains_key(&NPC_ID));
    let map = app.game.map.as_ref().unwrap().id;
    let cell = app.game.actors[&NPC_ID].cell;
    let (x, y) = app.game.map.as_ref().unwrap().grid.center(cell);
    app.event(Event::Click { x, y: y + 2.0 });
    until(&mut app, &mut rec, &mut t, "the first question", |a| {
        a.game.dialog.as_ref().is_some_and(|d| d.question.is_some())
    });
    assert_eq!(step_name(&app), format!("game-mapa{map}-pergunta1"));

    let all = names(&rec);
    for step in
        ["-servers.png", "-characters.png", &format!("-game-mapa{map}.png"), &format!("-game-mapa{map}-pergunta1.png")]
    {
        assert!(all.iter().any(|n| n.ends_with(step)), "no frame for {step} in {all:?}");
    }
    // numbered in order, and every file is a PNG of the window size
    for (i, f) in rec.written.iter().enumerate() {
        assert!(names(&rec)[i].starts_with(&format!("{:04}-", i + 1)));
        let img = retro_data::png::read(&std::fs::read(f).unwrap()).unwrap();
        assert_eq!((img.width, img.height), (742, 556));
    }
    let _ = std::fs::remove_dir_all(&base);
}
