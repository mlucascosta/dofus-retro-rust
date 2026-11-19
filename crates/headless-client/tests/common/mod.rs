//! Fake login and game server, to test the client without the real server.
//! Answers the known protocol sequence with synthetic data and checks what the client sends.

use retro_protocol::frame::{server_frame, Flow, FrameReader};
use retro_protocol::ids::*;
use retro_protocol::map::ActorChange;
use retro_protocol::server::{CharacterSummary, CreationRefusal, SelectedCharacter, ServerStatus};
use retro_protocol::{cipher, ClientMessage as C, ClientPhase, ServerMessage as S};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

pub const LOGIN_KEY: &str = "abcdefghijklmnopqrstuvwxyzABCDEF";
pub const TICKET: &str = "bilhete-sintetico-1";

#[derive(Clone)]
pub struct Config {
    pub account: String,
    pub password: String,
    /// Characters that already exist on the account.
    pub existing: Vec<String>,
    /// How many times to answer "server unavailable" before letting through.
    pub unavailable_times: u32,
    pub refuse_creation: bool,
    pub map: (u32, String, String),
}

impl Default for Config {
    fn default() -> Self {
        Config {
            account: "conta".into(),
            password: "segredo".into(),
            existing: vec![],
            unavailable_times: 1,
            refuse_creation: false,
            map: (777, "0101010101".into(), "4b2531243a7e".into()),
        }
    }
}

pub struct FakeServer {
    pub login_port: u16,
    /// Lines received from the client, in order, prefixed with "login:" or "jogo:".
    pub received: Arc<Mutex<Vec<String>>>,
    threads: Vec<JoinHandle<()>>,
}

struct Peer {
    stream: TcpStream,
    reader: FrameReader,
    name: &'static str,
    received: Arc<Mutex<Vec<String>>>,
}

impl Peer {
    fn sends(&mut self, m: &S) {
        let _ = self.stream.write_all(&server_frame(&m.write()));
    }
    fn line(&mut self) -> Option<String> {
        let mut buf = [0u8; 4096];
        loop {
            if let Some(l) = self.reader.next_message() {
                self.received.lock().unwrap().push(format!("{}:{l}", self.name));
                return Some(l);
            }
            match self.stream.read(&mut buf) {
                Ok(0) | Err(_) => return None,
                Ok(n) => self.reader.feed(&buf[..n]).ok()?,
            }
        }
    }
}

fn accept_msg(l: &TcpListener, name: &'static str, received: &Arc<Mutex<Vec<String>>>) -> Option<Peer> {
    let (stream, _) = l.accept().ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(20))).ok()?;
    Some(Peer { stream, reader: FrameReader::new(Flow::FromClient), name, received: received.clone() })
}

impl FakeServer {
    pub fn start(cfg: Config) -> Self {
        let login = TcpListener::bind("127.0.0.1:0").unwrap();
        let game = TcpListener::bind("127.0.0.1:0").unwrap();
        let login_port = login.local_addr().unwrap().port();
        let game_port = game.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let (r1, r2, c1, c2) = (received.clone(), received.clone(), cfg.clone(), cfg);
        let f1 = std::thread::spawn(move || {
            if let Some(p) = accept_msg(&login, "login", &r1) {
                login_side(p, &c1, game_port);
            }
        });
        let f2 = std::thread::spawn(move || {
            if let Some(p) = accept_msg(&game, "jogo", &r2) {
                game_side(p, &c2);
            }
        });
        FakeServer { login_port, received, threads: vec![f1, f2] }
    }

    pub fn shut_down(self) -> Vec<String> {
        // if the client stopped before the game, the game thread keeps waiting for a connection: it is detached, not joined
        for f in self.threads {
            if f.is_finished() {
                let _ = f.join();
            }
        }
        let v = self.received.lock().unwrap().clone();
        v
    }
}

fn login_side(mut p: Peer, cfg: &Config, game_port: u16) {
    p.sends(&S::LoginKey(LOGIN_KEY.into()));
    let version = p.line().unwrap_or_default();
    assert_eq!(C::read(&version, ClientPhase::AwaitingVersion).unwrap(), C::Version("1.39.8".into()));
    let account = p.line().unwrap_or_default();
    let password = p.line().unwrap_or_default();
    let C::Account(account) = C::read(&account, ClientPhase::AwaitingAccount).unwrap() else {
        panic!("expected the account")
    };
    let C::Password(password) = C::read(&password, ClientPhase::AwaitingAccount).unwrap() else {
        panic!("expected the password")
    };
    let accepted =
        account == cfg.account && cipher::decrypt_password(&password, LOGIN_KEY).ok().as_deref() == Some(&cfg.password);
    let mut unavailable = cfg.unavailable_times;
    while let Some(l) = p.line() {
        match C::read(&l, ClientPhase::Normal).unwrap() {
            C::RequestQueue if !accepted => {
                p.sends(&S::AccountRefused { reason: 'f', detail: String::new() });
                return;
            }
            C::RequestQueue => {
                p.sends(&S::Queue(vec!["0".into(), "0".into(), "0".into(), "1".into(), "-1".into()]));
                p.sends(&S::Nickname("apelido".into()));
                p.sends(&S::Community(0));
                p.sends(&S::ServerStatuses(vec![ServerStatus {
                    id: ServerId(601),
                    state: 1,
                    completeness: 110,
                    can_enter: true,
                }]));
                p.sends(&S::AccountAccepted { moderator: false });
                p.sends(&S::SecretQuestion("pergunta".into()));
            }
            C::RequestServers => p.sends(&S::AccountServers {
                subscription_ms: 0,
                servers: vec![(ServerId(601), cfg.existing.len() as u32)],
            }),
            C::SelectServer(ServerId(601)) if unavailable > 0 => {
                unavailable -= 1;
                p.sends(&S::ServerRefused("d".into()));
            }
            C::SelectServer(ServerId(601)) => {
                p.sends(&S::GameAddress { host: "127.0.0.1".into(), port: game_port, ticket: Ticket(TICKET.into()) })
            }
            C::SelectServer(_) => p.sends(&S::ServerRefused("r".into())),
            _ => {}
        }
    }
}

fn summary(id: i64, name: &str) -> CharacterSummary {
    CharacterSummary {
        id: CharacterId(id),
        name: name.into(),
        level: 1,
        sprite: SpriteId(80),
        colors: [Color::NONE; 3],
        equipment: ",,,,".into(),
        merchant: false,
        server: ServerId(601),
        rest: vec!["0".into()],
    }
}

fn game_side(mut p: Peer, cfg: &Config) {
    p.sends(&S::GameHello);
    let mut characters: Vec<CharacterSummary> =
        cfg.existing.iter().enumerate().map(|(i, n)| summary(100 + i as i64, n)).collect();
    let list = |ps: &Vec<CharacterSummary>| S::CharacterList { subscription_ms: 86400000, characters: ps.clone() };
    while let Some(l) = p.line() {
        match C::read(&l, ClientPhase::Normal).unwrap() {
            C::SendTicket(b) if b.0 == TICKET => p.sends(&S::TicketAccepted("0".into())),
            C::SendTicket(_) => p.sends(&S::TicketRefused),
            C::RequestRegionalVersion => p.sends(&S::RegionalVersion("0".into())),
            C::RequestCharacters => p.sends(&list(&characters)),
            C::CreateCharacter { .. } if cfg.refuse_creation => p.sends(&S::CreationRefused(CreationRefusal::Failed)),
            C::CreateCharacter { name, .. } => {
                characters.push(summary(200, &name));
                p.sends(&S::CreationAccepted);
                p.sends(&S::Info { code: "189".into(), params: None }); // noise in between, as the real server does
                p.sends(&list(&characters));
            }
            C::SelectCharacter(id) => match characters.iter().find(|x| x.id == id) {
                Some(x) => p.sends(&S::SelectedCharacter(SelectedCharacter {
                    id,
                    name: x.name.clone(),
                    level: 1,
                    breed: 8,
                    gender: 0,
                    sprite: SpriteId(80),
                    colors: [Color::NONE; 3],
                    inventory: String::new(),
                })),
                None => p.sends(&S::SelectionRefused),
            },
            C::CreateGame(1) => {
                p.sends(&S::GameCreated { state: 1, name: "x".into() });
                p.sends(&S::Unknown("XYZ1000|0|100".into()));
                let (id, data, key) = cfg.map.clone();
                p.sends(&S::MapData { map: MapId(id), data: MapDate(data), key: MapKey(key) });
            }
            C::RequestMapContent => {
                p.sends(&S::MapActors(vec![ActorChange::read("+300;1;0;200;Ator;8;80^100;0")]));
                p.sends(&S::MapComplete);
            }
            _ => {}
        }
    }
}
