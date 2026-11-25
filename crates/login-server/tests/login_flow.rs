//! The headless client's login library function against the login server, on 127.0.0.1 with a free port.

use headless_client::{login, ClientError, GameEntry, Options};
use login_server::{Accounts, Config, Grant, ServerEntry, Shared};
use retro_protocol::ids::ServerId;
use retro_protocol::CLIENT_VERSION;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

/// Starts the login with one account (`conta` / `password`) and one server (601 at 127.0.0.1:5555).
fn start() -> (String, Arc<Shared>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::parse("conta:password:Nick").unwrap(),
        servers: vec![ServerEntry::parse("601@127.0.0.1:5555").unwrap()],
    };
    let shared = Arc::new(Shared::new(config));
    let served = shared.clone();
    std::thread::spawn(move || login_server::serve(listener, served));
    (address, shared)
}

fn options(address: &str, password: &str) -> Options {
    Options {
        login: address.into(),
        account: "conta".into(),
        password: password.into(),
        timeout: Duration::from_secs(5),
        ..Options::default()
    }
}

/// The refusal text of a login that must fail.
fn refusal(result: Result<GameEntry, ClientError>) -> String {
    match result.expect_err("the login should be refused") {
        ClientError::Refused(text) => text,
        _ => panic!("expected a refusal"),
    }
}

#[test]
fn client_reaches_server_choice_and_gets_the_ticket() {
    let (address, shared) = start();
    let mut steps = Vec::new();
    let entry = login(&options(&address, "password"), &mut |text| steps.push(text)).unwrap();
    assert_eq!((entry.host.as_str(), entry.port), ("127.0.0.1", 5555));
    assert_eq!(steps.len(), 2, "account accepted and game address: {steps:?}");
    let grant = shared.tickets().take(&entry.ticket.0);
    assert_eq!(grant, Some(Grant { account: "conta".into(), server: ServerId(601) }));
    assert_eq!(shared.tickets().take(&entry.ticket.0), None, "a ticket works once");
}

#[test]
fn wrong_password_is_refused() {
    let (address, _) = start();
    let text = refusal(login(&options(&address, "errada"), &mut |_| {}));
    assert!(text.contains("AlEf"), "{text}");
}

#[test]
fn other_client_version_is_refused() {
    let (address, _) = start();
    let o = Options { version: "0.0.1".into(), ..options(&address, "password") };
    assert!(refusal(login(&o, &mut |_| {})).contains("AlEv"));
}

#[test]
fn server_not_in_the_list_is_refused() {
    let (address, shared) = start();
    let o = Options { server: ServerId(999), ..options(&address, "password") };
    assert!(refusal(login(&o, &mut |_| {})).contains("AXEr"));
    assert_eq!(shared.tickets().pending(), 0);
}
