//! Headless client: does over the network what the game client does until it stands still on the first map.
//!
//! Steps: login (version, account, encrypted password, queue), server list, server selection (retrying while the game
//! server has not yet announced itself to the login), entering the game with the ticket, character list, creation if
//! the character does not exist, selection, game creation, map and map content. With the client folder, opens the map
//! file and decrypts the cells with the received key. With step targets (C6), walks on the map like the step probe:
//! requests the path, waits for the server notice, reports the end of the action and follows the map change.
//!
//! [`fake_server`] has the synthetic world for the tests and for the window demo.

pub mod fake_server;

use retro_data::destination::PlainMap;
use retro_data::map::{Cell, MapFile};
use retro_game::grid::Grid;
use retro_game::pathfinding::{compress, find_path, PathOptions};
use retro_game::texts;
use retro_protocol::frame::{client_frame, Flow, FrameReader};
use retro_protocol::ids::CellId;
use retro_protocol::ids::{BreedId, Color, Gender, ServerId, Ticket};
use retro_protocol::map::ActorChange;
use retro_protocol::path::{Direction, MovePath, Step};
use retro_protocol::{cipher, ClientMessage as C, ServerMessage as S};
use std::fmt;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Options {
    /// Login address, `host:port`.
    pub login: String,
    pub account: String,
    pub password: String,
    pub name: String,
    pub breed: BreedId,
    pub gender: Gender,
    pub server: ServerId,
    pub version: String,
    /// Client folder (with `data/maps`), to check and decrypt the map file.
    pub client_dir: Option<PathBuf>,
    /// How many times to request the server while it answers "unavailable".
    pub server_attempts: u32,
    pub retry_delay: Duration,
    /// Wait before opening the game (the login tells the game through another channel).
    pub wait_before_game: Duration,
    pub timeout: Duration,
    /// Whether the game host returned by the login should be replaced by the login host (useful behind a redirect).
    pub use_login_host: bool,
    /// Data pack (`mapas/<id>_<date>.txt`), to know the cells and find the path.
    pub pack: Option<PathBuf>,
    /// Steps to take after entering the map, in order.
    pub targets: Vec<StepTarget>,
    /// How long to wait per walked cell before reporting the end of the action (the original client waits for the
    /// animation).
    pub time_per_cell: Duration,
    /// How long to wait, after the end of the action, for a map change.
    pub change_wait: Duration,
    /// After the steps: walk onto a monster group of the map, be ready, pass the turns until the fight ends.
    pub fight: bool,
    /// Longest a fight may last before the probe gives up.
    pub fight_time: Duration,
    /// Lines sent to the administrator console once on the map (`--admin`), each followed by a short wait.
    pub admin: Vec<String>,
}

/// A step requested from the headless client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepTarget {
    /// Walks to the cell along the shortest path (needs the map cells).
    Cell(u16),
    /// Sends a straight segment as given, without checking (like the step probe: direction and cell).
    Straight { direction: u8, cell: u16 },
}

impl StepTarget {
    /// `300` (cell) or `b300` (direction and cell, like the probe).
    pub fn read(s: &str) -> Option<Self> {
        let mut cs = s.chars();
        match cs.next()? {
            c @ 'a'..='h' => Some(StepTarget::Straight { direction: c as u8 - b'a', cell: cs.as_str().parse().ok()? }),
            _ => Some(StepTarget::Cell(s.parse().ok()?)),
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Options {
            login: "127.0.0.1:450".into(),
            account: "conta".into(),
            password: "senha".into(),
            name: "Provador".into(),
            breed: BreedId(8),
            gender: Gender::Male,
            server: ServerId(601),
            version: retro_protocol::CLIENT_VERSION.into(),
            client_dir: None,
            server_attempts: 15,
            retry_delay: Duration::from_secs(2),
            wait_before_game: Duration::from_secs(2),
            timeout: Duration::from_secs(30),
            use_login_host: false,
            pack: None,
            targets: Vec::new(),
            time_per_cell: Duration::from_millis(300),
            change_wait: Duration::from_millis(1500),
            fight: false,
            fight_time: Duration::from_secs(240),
            admin: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub enum ClientError {
    Net(std::io::Error),
    Protocol(retro_protocol::ProtocolError),
    /// The server closed the connection while waiting for something.
    Closed {
        expected: &'static str,
        recent: Vec<String>,
    },
    TimedOut {
        expected: &'static str,
        recent: Vec<String>,
    },
    /// The server refused a step (the text says which and why).
    Refused(String),
    /// Failure opening or decrypting the map file.
    Map(String),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClientError::Net(e) => f.write_str(&texts::probe_network_error(e)),
            ClientError::Protocol(e) => f.write_str(&texts::probe_protocol_error(e)),
            ClientError::Closed { expected, recent } => f.write_str(&texts::probe_closed(expected, recent)),
            ClientError::TimedOut { expected, recent } => f.write_str(&texts::probe_timed_out(expected, recent)),
            ClientError::Refused(m) => f.write_str(m),
            ClientError::Map(m) => f.write_str(&texts::probe_map_file(m)),
        }
    }
}

impl std::error::Error for ClientError {}

impl From<std::io::Error> for ClientError {
    fn from(e: std::io::Error) -> Self {
        ClientError::Net(e)
    }
}

impl From<retro_protocol::ProtocolError> for ClientError {
    fn from(e: retro_protocol::ProtocolError) -> Self {
        ClientError::Protocol(e)
    }
}

/// A connection to the login or game server, reading typed messages.
pub struct Connection {
    stream: TcpStream,
    reader: FrameReader,
    /// Last received messages that were not the expected ones (for diagnostics).
    pub recent: Vec<String>,
    /// Received messages that were not the expected ones, since the last time they were taken.
    pub seen: Vec<S>,
    /// Messages the client does not understand, by their first letters: how many came and the first one, as it came.
    pub unknown: std::collections::BTreeMap<String, (usize, String)>,
    /// Every message read, the expected ones too, copied here in the order they came (a graphical client fed from a
    /// socket reads this).
    pub tap: Option<std::sync::mpsc::Sender<S>>,
}

impl Connection {
    pub fn connect(address: SocketAddr, time: Duration) -> Result<Self, ClientError> {
        let stream = TcpStream::connect_timeout(&address, time)?;
        stream.set_nodelay(true)?;
        Ok(Connection {
            stream,
            reader: FrameReader::new(Flow::FromServer),
            recent: Vec::new(),
            seen: Vec::new(),
            unknown: Default::default(),
            tap: None,
        })
    }

    /// Sends the messages in a single packet (one line each).
    pub fn send(&mut self, messages: &[C]) -> Result<(), ClientError> {
        let lines: Vec<String> = messages.iter().map(C::write).collect();
        self.stream.write_all(&client_frame(&lines))?;
        Ok(())
    }

    /// Waits for the first message for which `accept` returns true; the others go to `recent`.
    pub fn wait_for(
        &mut self,
        expected: &'static str,
        time: Duration,
        accepted: impl Fn(&S) -> bool,
    ) -> Result<S, ClientError> {
        let end = Instant::now() + time;
        let mut buf = [0u8; 65536];
        loop {
            while let Some(t) = self.reader.next_message() {
                let m = S::read_or_raw(&t);
                if let S::Unknown(raw) = &m {
                    let head: String = raw.chars().take_while(|c| c.is_ascii_alphabetic()).take(3).collect();
                    let e = self.unknown.entry(head).or_insert_with(|| (0, raw.chars().take(120).collect()));
                    e.0 += 1;
                }
                if let Some(tap) = &self.tap {
                    let _ = tap.send(m.clone());
                }
                if accepted(&m) {
                    return Ok(m);
                }
                if self.seen.len() < 4096 {
                    self.seen.push(m);
                }
                self.recent.push(t.chars().take(60).collect());
                if self.recent.len() > 12 {
                    self.recent.remove(0);
                }
            }
            let now = Instant::now();
            if now >= end {
                return Err(ClientError::TimedOut { expected, recent: self.recent.clone() });
            }
            self.stream.set_read_timeout(Some((end - now).max(Duration::from_millis(50))))?;
            match self.stream.read(&mut buf) {
                Ok(0) => return Err(ClientError::Closed { expected, recent: self.recent.clone() }),
                Ok(n) => self.reader.feed(&buf[..n])?,
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
}

fn resolve(address: &str) -> Result<SocketAddr, ClientError> {
    address.to_socket_addrs()?.next().ok_or_else(|| {
        ClientError::Net(std::io::Error::new(std::io::ErrorKind::NotFound, texts::address_without_ip(address)))
    })
}

/// What the probe gathered, besides the printed steps.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub steps: Vec<String>,
    pub character: Option<i64>,
    pub map: Option<u32>,
    pub cells: Option<usize>,
    /// Maps visited, in order (the first one is the entry map).
    pub maps: Vec<u32>,
    /// Cell where it ended.
    pub final_cell: Option<i32>,
    /// Messages of the game server the client did not understand (first letters, count, the first one as it came).
    pub unknown: Vec<(String, usize, String)>,
    /// How the fight ended, when there was one: the turns it took and whether the result came.
    pub fight: Option<FightReport>,
}

/// What the probe saw of a fight.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FightReport {
    pub group: i64,
    pub my_turns: u32,
    pub ended: bool,
    /// Spells cast and steps asked in my turns.
    pub casts: u32,
    pub moves: u32,
    /// Whether every fighter of the other team was dead at the end.
    pub won: bool,
    /// Life the other team lost (their maximum life less what was left), and my life at the end.
    pub enemy_damage: i64,
    pub my_life: Option<(i64, i64)>,
}

/// Where the login sent the client: the game address and the ticket to enter with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameEntry {
    pub host: String,
    pub port: u16,
    pub ticket: Ticket,
    /// Messages of the login the client does not understand (kept for the probe report).
    pub unknown: std::collections::BTreeMap<String, (usize, String)>,
}

/// Logs in and chooses the server, stopping at the game address and ticket (before the game is opened). `step`
/// receives the text of each step, as the probe prints it.
pub fn login(o: &Options, step: &mut dyn FnMut(String)) -> Result<GameEntry, ClientError> {
    let time = o.timeout;
    let end_login = resolve(&o.login)?;
    let mut login = Connection::connect(end_login, time)?;
    let key = match login.wait_for("HC", time, |m| matches!(m, S::LoginKey(_)))? {
        S::LoginKey(k) => k,
        _ => unreachable!(),
    };
    login.send(&[C::Version(o.version.clone())])?;
    login.send(&[C::Account(o.account.clone()), C::Password(cipher::encrypt_password(&o.password, &key)?)])?;
    login.send(&[C::RequestQueue])?;
    match login.wait_for("AlK/AlE", time, |m| matches!(m, S::AccountAccepted { .. } | S::AccountRefused { .. }))? {
        S::AccountRefused { reason, detail } => {
            return Err(ClientError::Refused(texts::probe_account_refused(&reason, &detail)))
        }
        _ => step(texts::probe_account_accepted(&o.account)),
    }
    login.send(&[C::RequestServers])?;
    login.wait_for("AxK", time, |m| matches!(m, S::AccountServers { .. }))?;
    let mut reply = None;
    for attempt in 0..o.server_attempts.max(1) {
        login.send(&[C::SelectServer(o.server)])?;
        let m = login.wait_for("AYK/AXE", time, |m| matches!(m, S::GameAddress { .. } | S::ServerRefused(_)))?;
        if matches!(&m, S::ServerRefused(x) if x == "d") && attempt + 1 < o.server_attempts {
            std::thread::sleep(o.retry_delay);
            continue;
        }
        reply = Some(m);
        break;
    }
    let (host, port, ticket) = match reply {
        Some(S::GameAddress { host, port, ticket }) => (host, port, ticket),
        Some(S::ServerRefused(x)) => return Err(ClientError::Refused(texts::probe_server_refused(&o.server, &x))),
        _ => return Err(ClientError::Refused(texts::PROBE_NO_SERVER_REPLY.into())),
    };
    let host = if o.use_login_host { end_login.ip().to_string() } else { host };
    step(texts::probe_game_address(&host, port));
    Ok(GameEntry { host, port, ticket, unknown: login.unknown })
}

/// Enters the game server with the ticket, asks for the character list and chooses `o.name`. Stops at the selection
/// (`ASK`), as the S2 step of the game server does. Returns the list and the selected character.
pub fn choose_character(
    o: &Options,
    entry: &GameEntry,
    step: &mut dyn FnMut(String),
) -> Result<(Vec<retro_protocol::server::CharacterSummary>, retro_protocol::server::SelectedCharacter), ClientError> {
    let time = o.timeout;
    let mut game = Connection::connect(resolve(&format!("{}:{}", entry.host, entry.port))?, time)?;
    game.wait_for("HG", time, |m| matches!(m, S::GameHello))?;
    game.send(&[C::SendTicket(entry.ticket.clone())])?;
    if let S::TicketRefused =
        game.wait_for("ATK/ATE", time, |m| matches!(m, S::TicketAccepted(_) | S::TicketRefused))?
    {
        return Err(ClientError::Refused(texts::PROBE_TICKET_REFUSED.into()));
    }
    game.send(&[C::RequestRegionalVersion])?;
    game.wait_for("AV", time, |m| matches!(m, S::RegionalVersion(_)))?;
    game.send(&[C::RequestCharacters])?;
    let characters = match game.wait_for("ALK", time, |m| matches!(m, S::CharacterList { .. }))? {
        S::CharacterList { characters, .. } => characters,
        _ => unreachable!(),
    };
    step(texts::probe_character_list(characters.len()));
    let id = characters
        .iter()
        .find(|p| p.name == o.name)
        .map(|p| p.id)
        .ok_or_else(|| ClientError::Refused(texts::probe_missing_after_creation(&o.name)))?;
    game.send(&[C::SelectCharacter(id)])?;
    match game.wait_for("ASK/ASE", time * 2, |m| matches!(m, S::SelectedCharacter(_) | S::SelectionRefused))? {
        S::SelectedCharacter(selected) => {
            step(texts::probe_character_existed(&o.name));
            Ok((characters, selected))
        }
        _ => Err(ClientError::Refused(texts::PROBE_SELECTION_REFUSED.into())),
    }
}

/// Runs the whole probe, writing each step to `out`.
pub fn probe(o: &Options, out: &mut dyn Write) -> Result<Report, ClientError> {
    let mut r = Report::default();
    let mut ok = |r: &mut Report, text: String| {
        let _ = writeln!(out, "{}", texts::probe_ok(&text));
        let _ = out.flush();
        r.steps.push(text);
    };
    let time = o.timeout;

    let GameEntry { host, port, ticket, unknown: login_unknown } = login(o, &mut |text| ok(&mut r, text))?;

    // ----- game -----
    std::thread::sleep(o.wait_before_game);
    let mut game = Connection::connect(resolve(&format!("{host}:{port}"))?, time)?;
    game.wait_for("HG", time, |m| matches!(m, S::GameHello))?;
    game.send(&[C::SendTicket(ticket)])?;
    if let S::TicketRefused =
        game.wait_for("ATK/ATE", time, |m| matches!(m, S::TicketAccepted(_) | S::TicketRefused))?
    {
        return Err(ClientError::Refused(texts::PROBE_TICKET_REFUSED.into()));
    }
    game.send(&[C::RequestRegionalVersion])?;
    game.wait_for("AV", time, |m| matches!(m, S::RegionalVersion(_)))?;
    game.send(&[C::RequestCharacters])?;
    let list = |m: &S| matches!(m, S::CharacterList { .. });
    let mut characters = match game.wait_for("ALK", time, list)? {
        S::CharacterList { characters, .. } => characters,
        _ => unreachable!(),
    };
    ok(&mut r, texts::probe_character_list(characters.len()));
    if !characters.iter().any(|p| p.name == o.name) {
        game.send(&[C::CreateCharacter {
            name: o.name.clone(),
            breed: o.breed,
            gender: o.gender,
            colors: [Color::NONE; 3],
        }])?;
        if let S::CreationRefused(reason) =
            game.wait_for("AAK/AAE", time, |m| matches!(m, S::CreationAccepted | S::CreationRefused(_)))?
        {
            return Err(ClientError::Refused(texts::probe_creation_refused(&o.breed, &reason)));
        }
        characters = match game.wait_for("ALK", time, list)? {
            S::CharacterList { characters, .. } => characters,
            _ => unreachable!(),
        };
        ok(&mut r, texts::probe_character_created(&o.name, &o.breed));
    } else {
        ok(&mut r, texts::probe_character_existed(&o.name));
    }
    let p = characters
        .iter()
        .find(|p| p.name == o.name)
        .ok_or_else(|| ClientError::Refused(texts::probe_missing_after_creation(&o.name)))?;
    ok(&mut r, texts::probe_character_level(&p.name, &p.level, &p.sprite));
    r.character = Some(p.id.0);
    game.send(&[C::SelectCharacter(p.id)])?;
    let long = time * 2;
    if let S::SelectionRefused =
        game.wait_for("ASK/ASE", long, |m| matches!(m, S::SelectedCharacter(_) | S::SelectionRefused))?
    {
        return Err(ClientError::Refused(texts::PROBE_SELECTION_REFUSED.into()));
    }
    game.send(&[C::CreateGame(1)])?;
    let (map, data, key) = match game.wait_for("GDM", long, |m| matches!(m, S::MapData { .. }))? {
        S::MapData { map, data, key } => (map, data, key),
        _ => unreachable!(),
    };
    ok(&mut r, texts::probe_entered_map(&p.name, &map));
    r.map = Some(map.0);
    // the spells of the character came with the selection
    let spells: Vec<retro_protocol::map::LearnedSpell> = game
        .seen
        .iter()
        .rev()
        .find_map(|m| if let S::Spells(v) = m { Some(v.clone()) } else { None })
        .unwrap_or_default();
    game.send(&[C::RequestMapContent])?;
    game.seen.clear();
    game.wait_for("GDK", long, |m| matches!(m, S::MapComplete))?;
    ok(&mut r, texts::PROBE_MAP_CONTENT.into());
    r.maps.push(map.0);
    let mut my_cell = actor_cell(&game.seen, p.id.0);
    let mut grid = o.pack.as_ref().and_then(|pack| grid_from_pack(pack, map.0, &data.0));

    if let Some(folder) = &o.client_dir {
        let prefix = format!("{}_{}", map.0, data.0);
        let dir = folder.join("data").join("maps");
        let found = std::fs::read_dir(&dir)
            .map_err(|e| ClientError::Map(format!("{}: {e}", dir.display())))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .find(|p| {
                p.file_name().is_some_and(|n| {
                    let n = n.to_string_lossy();
                    n.starts_with(&prefix) && n.ends_with(".swf")
                })
            })
            .ok_or_else(|| ClientError::Map(texts::probe_no_map_file(&prefix)))?;
        let file = MapFile::open(&found).map_err(|e| ClientError::Map(e.to_string()))?;
        let cells = file.cells(&key.0).map_err(|e| ClientError::Map(texts::probe_not_decrypted(&e)))?;
        let walkable = cells.iter().filter(|c| c.walkable()).count();
        ok(
            &mut r,
            texts::probe_map_decrypted(
                &found.file_name().unwrap_or_default().to_string_lossy(),
                file.width,
                file.height,
                cells.len(),
                walkable,
            ),
        );
        r.cells = Some(cells.len());
        grid = Some(Grid::from_cells(file.width, file.height, &cells));
    }

    // ----- administrator console (only for a character the server allows) -----
    for line in &o.admin {
        game.send(&[C::AdminCommand(line.clone())])?;
        std::thread::sleep(Duration::from_millis(800));
        ok(&mut r, texts::probe_admin(line));
    }

    // ----- steps (C6) -----
    for target in &o.targets {
        let from = my_cell.ok_or_else(|| ClientError::Refused(texts::PROBE_UNKNOWN_CELL.into()))?;
        let path = match *target {
            StepTarget::Straight { direction, cell } => MovePath(vec![Step {
                direction: Direction::new(direction)
                    .ok_or_else(|| ClientError::Refused(texts::PROBE_BAD_DIRECTION.into()))?,
                cell: CellId(cell),
            }]),
            // already there: nothing to ask (the server drops the connection on an empty path)
            StepTarget::Cell(c) if i32::from(c) == from => {
                ok(&mut r, texts::probe_already_there(from));
                continue;
            }
            StepTarget::Cell(c) => {
                let g = grid.as_ref().ok_or_else(|| ClientError::Map(texts::PROBE_NEEDS_CELLS.into()))?;
                let cells = find_path(g, from, i32::from(c), &PathOptions::default())
                    .ok_or_else(|| ClientError::Refused(texts::probe_no_path(from, c)))?;
                compress(g, from, &cells, false)
                    .ok_or_else(|| ClientError::Refused(texts::PROBE_PATH_NOT_COMPRESSED.into()))?
            }
        };
        // a fight that started on the way ends the walk
        if game.seen.iter().any(|m| matches!(m, S::FightJoined(_))) {
            ok(&mut r, texts::PROBE_FIGHT_ON_THE_WAY.into());
            break;
        }
        game.send(&[C::RequestMove(path.clone())])?;
        let reply = game.wait_for("GA", time, |m| match m {
            S::Movement { actor, .. } => *actor == p.id.0,
            S::ActionRefused => true,
            _ => false,
        })?;
        let S::Movement { action, path: notice, .. } = reply else {
            ok(&mut r, texts::probe_path_refused(&path.to_string(), from));
            continue;
        };
        let walked_cells = grid
            .as_ref()
            .and_then(|g| {
                retro_game::pathfinding::expand(g, from, &MovePath(notice.0.iter().skip(1).copied().collect()), false)
            })
            .map_or(1, |v| v.len().max(1));
        std::thread::sleep(o.time_per_cell * walked_cells as u32);
        let end = notice.destination().map_or(from, |c| i32::from(c.0));
        game.send(&[C::ActionFinished(action)])?;
        my_cell = Some(end);
        ok(&mut r, texts::probe_walked(from, end, &path.to_string(), action));
        match game.wait_for("GDM", o.change_wait, |m| matches!(m, S::MapData { .. } | S::FightJoined(_))) {
            Ok(j @ S::FightJoined(_)) => {
                // put back the fight start: the fight part reads it from what was seen
                game.seen.push(j);
            }
            Ok(S::MapData { map: new_map, data, .. }) => {
                game.seen.clear();
                game.send(&[C::RequestMapContent])?;
                game.wait_for("GDK", long, |m| matches!(m, S::MapComplete))?;
                my_cell = actor_cell(&game.seen, p.id.0);
                grid = o.pack.as_ref().and_then(|pack| grid_from_pack(pack, new_map.0, &data.0));
                let previous = r.maps.last().copied().unwrap_or_default();
                r.maps.push(new_map.0);
                ok(
                    &mut r,
                    texts::probe_changed_map(previous, new_map.0, &my_cell.map_or("?".into(), |c| c.to_string())),
                );
            }
            Ok(_) | Err(ClientError::TimedOut { .. }) => {}
            Err(e) => return Err(e),
        }
    }
    // ----- a fight against a monster group of the map -----
    if o.fight {
        // a fight may already have started on the way (an aggressive group, a scripted cell)
        let mut group = 0;
        let mut joined: Option<retro_protocol::fight::FightJoin> =
            game.seen.iter().find_map(|m| if let S::FightJoined(j) = m { Some(j.clone()) } else { None });
        if joined.is_none() {
            let groups = monster_groups(&game.seen);
            let from = my_cell.ok_or_else(|| ClientError::Refused(texts::PROBE_UNKNOWN_CELL.into()))?;
            let g = grid.as_ref().ok_or_else(|| ClientError::Map(texts::PROBE_NEEDS_CELLS.into()))?;
            let Some((id, cell, path)) = groups.iter().find_map(|(id, cell)| {
                let cells = find_path(g, from, *cell, &PathOptions::default())?;
                Some((*id, *cell, compress(g, from, &cells, false)?))
            }) else {
                return Err(ClientError::Refused(texts::PROBE_NO_MONSTERS.into()));
            };
            group = id;
            game.send(&[C::RequestMove(path)])?;
            let reply = game.wait_for("GA", time, |m| match m {
                S::Movement { actor, .. } => *actor == p.id.0,
                S::ActionRefused => true,
                _ => false,
            })?;
            if let S::Movement { action, .. } = reply {
                std::thread::sleep(o.time_per_cell * g.distance(from, cell).max(1) as u32);
                game.send(&[C::ActionFinished(action)])?;
            }
            if let S::FightJoined(j) = game.wait_for("GJK", long, |m| matches!(m, S::FightJoined(_)))? {
                joined = Some(j);
            }
            ok(&mut r, texts::probe_fight_joined(group, cell));
        } else {
            ok(&mut r, texts::PROBE_FIGHT_ON_THE_WAY.into());
        }
        // the fight as the game keeps it: started from the join, then every message of the fight
        let join = joined.clone().unwrap_or(retro_protocol::fight::FightJoin {
            state: 2,
            cancel_button: false,
            duel: false,
            spectator: false,
            time_ms: 0,
            kind: 4,
        });
        let mut fs = retro_game::fight::FightState::new(join, p.id.0);
        let after_join = game.seen.iter().position(|m| matches!(m, S::FightJoined(_))).map_or(0, |i| i + 1);
        for m in &game.seen[after_join..] {
            fs.apply(m, 0);
        }
        if !game.seen.iter().any(|m| matches!(m, S::FightPlaces(_))) {
            let places = game.wait_for("GP", time, |m| matches!(m, S::FightPlaces(_)))?;
            fs.apply(&places, 0);
        }
        game.send(&[C::Ready(true)])?;
        game.wait_for("GS", long, |m| matches!(m, S::FightStarted))?;
        ok(&mut r, texts::PROBE_FIGHT_STARTED.into());
        let levels: Vec<(u32, retro_data::typed_lang::SpellLevel)> = match &o.pack {
            Some(pack) => {
                let lang = retro_data::typed_lang::GameLang::open(pack, "pt").unwrap_or_default();
                spells.iter().filter_map(|s| Some((s.id, lang.spells.get(&s.id)?.level(s.level)?.clone()))).collect()
            }
            None => Vec::new(),
        };
        let mut report = FightReport { group, ..Default::default() };
        let end = Instant::now() + o.fight_time;
        let mut clock = 0u64;
        while Instant::now() < end {
            let m = match game.wait_for("GE", end.saturating_duration_since(Instant::now()), |_| true) {
                Ok(m) => m,
                Err(ClientError::TimedOut { .. }) => break,
                Err(e) => return Err(e),
            };
            clock += 1;
            fs.apply(&m, clock);
            match m {
                S::TurnStarted { id, .. } if id == p.id.0 => {
                    report.my_turns += 1;
                    if let Some(g) = &grid {
                        let (casts, moves, over) =
                            play_turn(&mut game, &mut fs, g, &levels, o.time_per_cell, &mut clock)?;
                        report.casts += casts;
                        report.moves += moves;
                        if over {
                            report.ended = true;
                            break;
                        }
                    }
                    game.send(&[C::PassTurn])?;
                }
                // the moves and actions of the fight are acknowledged once seen, like the client does after the
                // animation
                S::Movement { action, .. } => game.send(&[C::ActionFinished(action)])?,
                S::GameAction { action: Some(a), .. } if a > 0 => game.send(&[C::ActionFinished(a)])?,
                S::FightEnded { .. } => {
                    report.ended = true;
                    break;
                }
                _ => {}
            }
        }
        let my_team = fs.fighters.get(&p.id.0).and_then(|f| f.team);
        let enemies = fs.fighters.values().filter(|f| f.team.is_some() && f.team != my_team);
        report.enemy_damage = enemies.map(|f| f.max_life - if f.dead { 0 } else { f.life.max(0) }).sum();
        report.my_life = fs.fighters.get(&p.id.0).map(|f| (f.life, f.max_life));
        report.won = report.ended
            && fs.fighters.values().filter(|f| f.team.is_some() && f.team != my_team).all(|f| f.dead || f.life <= 0);
        ok(&mut r, texts::probe_fight_over(report.my_turns, report.ended));
        ok(&mut r, texts::probe_fight_play(report.casts, report.moves, report.won));
        ok(&mut r, texts::probe_fight_damage(report.enemy_damage, report.my_life));
        r.fight = Some(report);
    }
    r.final_cell = my_cell;
    let mut unknown: Vec<(String, usize, String)> = login_unknown.into_iter().map(|(k, (n, s))| (k, n, s)).collect();
    for (k, (n, sample)) in game.unknown {
        match unknown.iter_mut().find(|(x, ..)| *x == k) {
            Some(e) => e.1 += n,
            None => unknown.push((k, n, sample)),
        }
    }
    r.unknown = unknown;
    Ok(r)
}

/// My turn in a fight: while there are AP, cast the first spell that reaches the nearest living enemy; when none
/// reaches, walk towards it with the MP left; stops when nothing more can be done. Returns the casts and moves asked.
fn play_turn(
    game: &mut Connection,
    fs: &mut retro_game::fight::FightState,
    grid: &Grid,
    levels: &[(u32, retro_data::typed_lang::SpellLevel)],
    time_per_cell: Duration,
    clock: &mut u64,
) -> Result<(u32, u32, bool), ClientError> {
    let (mut casts, mut moves) = (0, 0);
    for _ in 0..8 {
        let Some(me) = fs.my_fighter().cloned() else { break };
        let my_team = me.team;
        let target = fs
            .fighters
            .values()
            .filter(|f| !f.dead && f.life > 0 && f.team.is_some() && f.team != my_team)
            .min_by_key(|f| grid.distance(me.cell, f.cell))
            .map(|f| f.cell);
        let Some(target) = target else { break };
        let cast = levels.iter().find_map(|(id, l)| fs.cast(grid, *id, l, target).ok());
        let asked = match cast {
            Some(c) => {
                casts += 1;
                c
            }
            None if me.mp > 0 => {
                // the reachable cell nearest to the enemy, if it is nearer than where I stand
                let best = fs
                    .reachable(grid)
                    .into_iter()
                    .filter(|c| grid.distance(*c, target) >= 1)
                    .min_by_key(|c| grid.distance(*c, target));
                match best.filter(|c| grid.distance(*c, target) < grid.distance(me.cell, target)) {
                    Some(cell) => match fs.move_to(grid, cell) {
                        Ok(m) => {
                            moves += 1;
                            m
                        }
                        Err(_) => break,
                    },
                    None => break,
                }
            }
            None => break,
        };
        game.send(&[asked])?;
        if settle(game, fs, time_per_cell, clock)? {
            return Ok((casts, moves, true));
        }
    }
    Ok((casts, moves, false))
}

/// Reads the answers to an action of mine for a short while: applies them to the fight and acknowledges the moves
/// and actions (after the walk takes its time). True when the fight ended meanwhile.
fn settle(
    game: &mut Connection,
    fs: &mut retro_game::fight::FightState,
    time_per_cell: Duration,
    clock: &mut u64,
) -> Result<bool, ClientError> {
    let end = Instant::now() + Duration::from_millis(1200);
    while Instant::now() < end {
        let m = match game.wait_for("GAF", end.saturating_duration_since(Instant::now()), |_| true) {
            Ok(m) => m,
            Err(ClientError::TimedOut { .. }) => break,
            Err(e) => return Err(e),
        };
        *clock += 1;
        fs.apply(&m, *clock);
        match m {
            S::Movement { action, path, .. } => {
                std::thread::sleep(time_per_cell * path.0.len().max(1) as u32);
                game.send(&[C::ActionFinished(action)])?;
            }
            S::GameAction { action: Some(a), .. } if a > 0 => game.send(&[C::ActionFinished(a)])?,
            S::FightEnded { .. } => return Ok(true),
            S::ActionFinishedBy { .. } | S::ActionRefused => break,
            _ => {}
        }
    }
    Ok(false)
}

/// Monster groups standing on the map, by the actor messages seen (the last word of each actor wins).
pub fn monster_groups(seen: &[S]) -> Vec<(i64, i32)> {
    let mut v: Vec<(i64, i32)> = Vec::new();
    for m in seen {
        let S::MapActors(changes) = m else { continue };
        for c in changes {
            match c {
                ActorChange::Enter(a) | ActorChange::Change(a) => {
                    if let (Some(retro_protocol::map::ActorKind::MonsterGroup), Some(id), Some(cell)) =
                        (a.kind(), a.id(), a.cell())
                    {
                        v.retain(|(x, _)| *x != id);
                        v.push((id, i32::from(cell.0)));
                    }
                }
                ActorChange::Leave(id) => v.retain(|(x, _)| x != id),
                ActorChange::Raw(_) => {}
            }
        }
    }
    v
}

/// The cell of actor `id` in its last entry in the actor messages.
pub fn actor_cell(seen: &[S], id: i64) -> Option<i32> {
    seen.iter().rev().find_map(|m| match m {
        S::MapActors(v) => v.iter().rev().find_map(|x| match x {
            ActorChange::Enter(a) | ActorChange::Change(a) if a.id() == Some(id) => a.cell().map(|c| i32::from(c.0)),
            _ => None,
        }),
        _ => None,
    })
}

/// Map grid from the data pack (`mapas/<id>_<date>.txt`).
pub fn grid_from_pack(pack: &std::path::Path, map: u32, data: &str) -> Option<Grid> {
    let text = std::fs::read_to_string(pack.join("mapas").join(format!("{map}_{data}.txt"))).ok()?;
    let m = PlainMap::read(&text).ok()?;
    let cells: &[Cell] = &m.cells;
    Some(Grid::from_cells(m.width, m.height, cells))
}
