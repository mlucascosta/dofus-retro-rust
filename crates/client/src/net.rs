//! Shell network: one connection at a time (login, then game), read on a thread that delivers messages over a
//! channel. The core never touches a socket.

use retro_game::texts;
use retro_protocol::frame::{client_frame, Flow, FrameReader};
use retro_protocol::{ClientMessage as C, ServerMessage as S};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

/// What arrives from the reader thread.
#[derive(Debug)]
pub enum Incoming {
    Message(S),
    Closed(String),
}

pub struct Connection {
    writer: TcpStream,
    pub arrivals: Receiver<Incoming>,
}

impl Connection {
    pub fn open(address: &str) -> std::io::Result<Self> {
        let addr = address
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, texts::address_without_ip(address)))?;
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(10))?;
        stream.set_nodelay(true)?;
        let mut reader_stream = stream.try_clone()?;
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let mut reader = FrameReader::new(Flow::FromServer);
            let mut buf = [0u8; 65536];
            loop {
                match reader_stream.read(&mut buf) {
                    Ok(0) => {
                        let _ = tx.send(Incoming::Closed(texts::SERVER_CLOSED_CONNECTION.into()));
                        return;
                    }
                    Ok(n) => {
                        if let Err(e) = reader.feed(&buf[..n]) {
                            let _ = tx.send(Incoming::Closed(texts::protocol_error(&e)));
                            return;
                        }
                        while let Some(t) = reader.next_message() {
                            if tx.send(Incoming::Message(S::read_or_raw(&t))).is_err() {
                                return;
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Incoming::Closed(texts::network_error(&e)));
                        return;
                    }
                }
            }
        });
        Ok(Connection { writer: stream, arrivals: rx })
    }

    pub fn send(&mut self, m: &C) -> std::io::Result<()> {
        self.writer.write_all(&client_frame(&[m.write()]))
    }

    pub fn close(&self) {
        let _ = self.writer.shutdown(std::net::Shutdown::Both);
    }
}

/// A connection that goes away (the application is closed, or its player drops) closes the socket for good: the reader
/// thread holds a second handle to it, so letting go of the writer alone would leave the server's end open.
impl Drop for Connection {
    fn drop(&mut self) {
        self.close();
    }
}
