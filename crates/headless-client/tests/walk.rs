//! C6: the headless client walks and changes map against the fake server with the synthetic world, like the step
//! probe does against the real server (there: 6825 → 6824; here: 1001 → 1002 → 1001).

use headless_client::fake_server::{FakeServer, WorldConfig};
use headless_client::{probe, Options, StepTarget};
use retro_game::synthetic;
use std::time::Duration;

fn options(port: u16, pack: &std::path::Path, targets: Vec<StepTarget>) -> Options {
    Options {
        login: format!("127.0.0.1:{port}"),
        account: "conta".into(),
        password: "segredo".into(),
        name: "Andarilho".into(),
        breed: retro_protocol::ids::BreedId(1),
        timeout: Duration::from_secs(10),
        retry_delay: Duration::from_millis(10),
        wait_before_game: Duration::from_millis(10),
        pack: Some(pack.to_owned()),
        targets,
        time_per_cell: Duration::from_millis(1),
        change_wait: Duration::from_millis(400),
        ..Options::default()
    }
}

#[test]
fn walks_changes_map_and_returns() {
    let pack = std::env::temp_dir().join(format!("no-screen-walk-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let srv = FakeServer::start(WorldConfig { stroll: None, ..Default::default() }).unwrap();
    let maps = synthetic::maps();
    let east = *maps[0].exits.keys().max().unwrap();
    let (destination, arrival) = maps[0].exits[&east];
    let west_of_2 = *maps[1].exits.keys().min().unwrap();
    let targets = vec![StepTarget::Cell(east as u16), StepTarget::Cell(west_of_2 as u16)];
    let mut out = Vec::new();
    let r = probe(&options(srv.login_port, &pack, targets), &mut out).unwrap_or_else(|e| {
        panic!("{e}\n{}", String::from_utf8_lossy(&out));
    });
    let text = String::from_utf8_lossy(&out);
    assert_eq!(r.maps, vec![1001, destination, 1001], "{text}");
    assert!(text.contains(&format!("trocou do mapa 1001 para o mapa {destination} na célula {arrival}")), "{text}");
    let received = srv.received();
    assert_eq!(received.iter().filter(|l| l.starts_with("jogo:GA001")).count(), 2);
    assert_eq!(received.iter().filter(|l| l.starts_with("jogo:GKK")).count(), 2);
    assert_eq!(received.iter().filter(|l| *l == "jogo:GI").count(), 3);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn straight_step_like_probe_and_refusal() {
    let pack = std::env::temp_dir().join(format!("no-screen-straight-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let srv = FakeServer::start(WorldConfig { stroll: None, ..Default::default() }).unwrap();
    let m = &synthetic::maps()[0];
    let g = retro_game::grid::Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    let target = g.neighbor(g.neighbor(m.input, 1, false), 1, false);
    // edge cell (not walkable): the server refuses
    let targets = vec![
        StepTarget::Straight { direction: 1, cell: target as u16 },
        StepTarget::Straight { direction: 1, cell: 1 },
    ];
    let mut out = Vec::new();
    let r = probe(&options(srv.login_port, &pack, targets), &mut out).unwrap();
    let text = String::from_utf8_lossy(&out);
    assert_eq!(r.final_cell, Some(target), "{text}");
    assert!(text.contains("recusou"), "{text}");
    assert_eq!(r.maps, vec![1001]);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn walks_to_the_monster_group_and_fights() {
    let pack = std::env::temp_dir().join(format!("no-screen-fight-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let srv = FakeServer::start(WorldConfig { stroll: None, ..Default::default() }).unwrap();
    let maps = synthetic::maps();
    let east = *maps[0].exits.keys().max().unwrap();
    let mut o = options(srv.login_port, &pack, vec![StepTarget::Cell(east as u16)]);
    o.fight = true;
    o.fight_time = Duration::from_secs(8);
    let mut out = Vec::new();
    let r = probe(&o, &mut out).unwrap_or_else(|e| panic!("{e}\n{}", String::from_utf8_lossy(&out)));
    let text = String::from_utf8_lossy(&out);
    let fight = r.fight.clone().expect("a fight");
    assert!(text.contains("entrou na luta contra o grupo"), "{text}");
    assert!(text.contains("a luta começou"), "{text}");
    assert!(fight.my_turns >= 1, "{text}");
    // it fights: casts on the monster (the fake one dies after two casts of 10) and wins
    assert!(fight.casts >= 2, "{text}");
    assert!(fight.ended && fight.won, "{text}");
    assert_eq!(fight.enemy_damage, headless_client::fake_server::MONSTER_LIFE, "{text}");
    assert!(text.contains("tirou 20 de vida dos inimigos"), "{text}");
    let received = srv.received();
    assert!(received.iter().any(|l| l == "jogo:GR1"), "ready");
    assert!(received.iter().any(|l| l.starts_with("jogo:GA300")), "cast a spell");
    // the fake server speaks only what the client knows
    assert!(r.unknown.is_empty(), "{:?}", r.unknown);
    let _ = std::fs::remove_dir_all(&pack);
}
