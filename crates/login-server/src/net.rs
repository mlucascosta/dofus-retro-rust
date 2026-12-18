//! TCP side: one thread per connection, framing with `retro-protocol`. Only the caller decides the address; the binary
//! always uses 127.0.0.1.

use crate::config::Config;
use crate::random::Random;
use crate::session::Session;
use retro_protocol::frame::{server_frame, Flow, FrameReader};
use retro_protocol::path::ALPHABET;
use retro_protocol::ServerMessage;
use server_common::{new_shared_tickets, SharedTickets};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, MutexGuard};
use std::time::Duration;

/// Symbols in the cipher key. The client can send passwords up to this length.
pub const KEY_LENGTH: usize = 32;

/// Longest wait for the client's next bytes before the connection is dropped.
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);

/// What all connections share. The tickets sit in a store that the game server of the same process can take them out of.
pub struct Shared {
    pub config: Config,
    pub tickets: SharedTickets,
}

impl Shared {
    /// Login with its own tickets (nobody else can take them).
    pub fn new(config: Config) -> Self {
        Self::with_tickets(config, new_shared_tickets())
    }

    /// Login that puts its tickets in `tickets`, the same store the game server reads.
    pub fn with_tickets(config: Config, tickets: SharedTickets) -> Self {
        Shared { config, tickets }
    }

    pub fn tickets(&self) -> MutexGuard<'_, crate::tickets::TicketStore> {
        self.tickets.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Accepts connections forever, one thread each.
pub fn serve(listener: TcpListener, shared: Arc<Shared>) {
    for stream in listener.incoming().flatten() {
        let shared = shared.clone();
        std::thread::spawn(move || connection(stream, &shared));
    }
}

fn connection(mut stream: TcpStream, shared: &Shared) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(IDLE_TIMEOUT));
    let mut rng = Random::from_entropy();
    let key = rng.text(KEY_LENGTH, ALPHABET);
    let mut session = Session::new(key);
    if let Ok(peer) = stream.peer_addr() {
        session = session.from_address(&peer.ip().to_string());
    }
    if send(&mut stream, &session.greeting()).is_err() {
        return;
    }
    let mut reader = FrameReader::new(Flow::FromClient);
    let mut buf = [0u8; 4096];
    loop {
        let n = match stream.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        if reader.feed(&buf[..n]).is_err() {
            return;
        }
        while let Some(line) = reader.next_message() {
            let reply = session.handle(&line, &shared.config, &mut shared.tickets(), &mut rng);
            for message in &reply.messages {
                if send(&mut stream, message).is_err() {
                    return;
                }
            }
            if reply.close {
                let _ = stream.shutdown(Shutdown::Both);
                return;
            }
        }
    }
}

fn send(stream: &mut TcpStream, message: &ServerMessage) -> std::io::Result<()> {
    stream.write_all(&server_frame(&message.write()))
}
