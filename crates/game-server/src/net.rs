//! TCP side of the game server: one thread per connection, framing with `retro-protocol`. The caller chooses the
//! listener; the binaries always bind 127.0.0.1.

use crate::characters::Characters;
use crate::maps::{MapIndex, DEFAULT_START};
use crate::session::{Places, Session, World};
use retro_protocol::frame::{server_frame, Flow, FrameReader};
use retro_protocol::ids::ServerId;
use retro_protocol::ServerMessage;
use server_common::SharedTickets;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

/// Longest wait for the client's next bytes before the connection is dropped.
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);

/// What all connections share.
pub struct Shared {
    pub server: ServerId,
    pub characters: Characters,
    /// Tickets handed out by the login. Shared with the login when both run in the same process.
    pub tickets: SharedTickets,
    /// Date and key of each map (empty without a data pack: then no map is sent).
    pub maps: MapIndex,
    /// Map and cell of a character whose line has no place.
    pub start: (u32, i32),
    /// Where each character stands after its last walk (kept while the process runs).
    pub places: Places,
}

impl Shared {
    pub fn new(server: ServerId, characters: Characters, tickets: SharedTickets) -> Self {
        Shared {
            server,
            characters,
            tickets,
            maps: MapIndex::default(),
            start: DEFAULT_START,
            places: Places::default(),
        }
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
    let mut session = Session::new(shared.server);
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
            let reply = {
                let mut tickets = shared.tickets.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                let world = World {
                    characters: &shared.characters,
                    maps: &shared.maps,
                    start: shared.start,
                    places: &shared.places,
                };
                session.handle(&line, &world, &mut tickets)
            };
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
