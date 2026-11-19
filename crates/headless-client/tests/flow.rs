//! The headless client against the fake server: happy path and refusals.

mod common;

use common::{Config, FakeServer};
use headless_client::{probe, ClientError, Options};
use retro_data::map::{self, Cell, CellFields};
use retro_data::swf::writer::{build_swf, variables_code, Literal as L};
use retro_data::swf::TAG_DO_ACTION;
use std::path::PathBuf;
use std::time::Duration;

fn options(port: u16, cfg: &Config) -> Options {
    Options {
        login: format!("127.0.0.1:{port}"),
        account: cfg.account.clone(),
        password: cfg.password.clone(),
        name: "Provador".into(),
        retry_delay: Duration::from_millis(10),
        wait_before_game: Duration::from_millis(10),
        timeout: Duration::from_secs(10),
        ..Options::default()
    }
}

#[test]
fn creates_character_and_enters_map() {
    let cfg = Config::default();
    let srv = FakeServer::start(cfg.clone());
    let mut out = Vec::new();
    let r = probe(&options(srv.login_port, &cfg), &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(r.steps.len(), 7, "{text}");
    assert!(text.contains("personagem \"Provador\" criado na classe 8"), "{text}");
    assert!(text.contains("entrou no mapa 777"), "{text}");
    assert_eq!((r.character, r.map), (Some(200), Some(777)));
    let received = srv.shut_down();
    assert!(received.contains(&"jogo:AAProvador|8|0|-1|-1|-1".to_string()), "{received:?}");
    assert_eq!(received.iter().filter(|l| *l == "login:AX601").count(), 2, "one d refusal and one retry");
}

#[test]
fn uses_existing_character() {
    let cfg = Config { existing: vec!["Outro".into(), "Provador".into()], unavailable_times: 0, ..Config::default() };
    let srv = FakeServer::start(cfg.clone());
    let mut out = Vec::new();
    let r = probe(&options(srv.login_port, &cfg), &mut out).unwrap();
    assert!(String::from_utf8_lossy(&out).contains("já existia"));
    assert_eq!(r.character, Some(101));
    assert!(!srv.shut_down().iter().any(|l| l.starts_with("jogo:AA")));
}

#[test]
fn wrong_password_stops_at_login() {
    let cfg = Config::default();
    let srv = FakeServer::start(cfg.clone());
    let mut o = options(srv.login_port, &cfg);
    o.password = "errada".into();
    let e = probe(&o, &mut Vec::new()).unwrap_err();
    assert!(matches!(&e, ClientError::Refused(m) if m.contains("AlEf")), "{e}");
    srv.shut_down();
}

#[test]
fn refused_creation_becomes_error() {
    let cfg = Config { refuse_creation: true, unavailable_times: 0, ..Config::default() };
    let srv = FakeServer::start(cfg.clone());
    let e = probe(&options(srv.login_port, &cfg), &mut Vec::new()).unwrap_err();
    assert!(matches!(&e, ClientError::Refused(m) if m.contains("Failed")), "{e}");
    srv.shut_down();
}

fn temp_folder(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("cliente-sem-tela-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("data/maps")).unwrap();
    p
}

/// Writes a synthetic map file encrypted with the key the fake server sends.
fn write_map(folder: &std::path::Path, cfg: &Config) {
    let (id, data, key) = &cfg.map;
    let cells: String = (0..(5 * 4 + 4 * 3))
        .map(|i| {
            Cell::build(&CellFields {
                active: true,
                movement: if i % 2 == 0 { 4 } else { 0 },
                height: 7,
                ..Default::default()
            })
            .text()
        })
        .collect();
    let code = variables_code(&[
        ("id", L::Int(*id as i32)),
        ("width", L::Int(5)),
        ("height", L::Int(4)),
        ("mapData", L::Text(map::encrypt(&cells, key).unwrap())),
    ]);
    std::fs::write(folder.join(format!("data/maps/{id}_{data}X.swf")), build_swf(6, true, &[(TAG_DO_ACTION, code)]))
        .unwrap();
}

#[test]
fn decrypts_map_file_with_received_key() {
    let cfg = Config::default();
    let folder = temp_folder("mapa");
    write_map(&folder, &cfg);
    let srv = FakeServer::start(cfg.clone());
    let mut o = options(srv.login_port, &cfg);
    o.client_dir = Some(folder.clone());
    let mut out = Vec::new();
    let r = probe(&o, &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(r.cells, Some(32), "{text}");
    assert!(text.contains("5x4, 32 células, 16 andáveis"), "{text}");
    srv.shut_down();
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn binary_exits_with_0_and_1() {
    let exe = env!("CARGO_BIN_EXE_headless-client");
    let cfg = Config::default();
    let srv = FakeServer::start(cfg.clone());
    let port = srv.login_port.to_string();
    let base = ["--login", &format!("127.0.0.1:{port}"), "--account", "conta", "--wait", "0.01", "--timeout", "10"];
    let ok = std::process::Command::new(exe).args(base).args(["--password", "segredo"]).output().unwrap();
    let text = String::from_utf8_lossy(&ok.stdout);
    assert_eq!(ok.status.code(), Some(0), "{text}");
    assert!(text.contains("PROVA: 7 passos, todos passaram"), "{text}");
    srv.shut_down();

    let srv = FakeServer::start(cfg);
    let base = ["--login", &format!("127.0.0.1:{}", srv.login_port), "--account", "conta", "--wait", "0.01"];
    let failure = std::process::Command::new(exe).args(base).args(["--password", "x"]).output().unwrap();
    assert_eq!(failure.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&failure.stdout).contains("FALHOU"));
    srv.shut_down();

    let invalid = std::process::Command::new(exe).args(["--breed", "abc"]).output().unwrap();
    assert_eq!(invalid.status.code(), Some(2));
}
