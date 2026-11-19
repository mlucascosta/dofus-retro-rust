//! Framing: where each packet ends.
//!
//! Server → client: each packet ends with the zero byte.
//! Client → server: each packet ends with the zero byte and may carry several lines separated by `\n`
//! (the last line also ends with `\n`). Each line is one message.

use crate::error::ProtocolError;
use std::collections::VecDeque;

/// Who wrote the bytes being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Bytes the server (login or game) sends.
    FromServer,
    /// Bytes the client sends.
    FromClient,
}

/// Default limit of an unfinished packet (1 MiB).
pub const DEFAULT_LIMIT: usize = 1 << 20;

/// Incremental reader: takes bytes in arbitrary chunks and returns whole messages.
///
/// A multi-byte character split between two reads breaks nothing, because the text is only assembled when the whole
/// packet has arrived. Bytes that are not valid UTF-8 become the replacement character.
#[derive(Debug)]
pub struct FrameReader {
    flow: Flow,
    pending: Vec<u8>,
    ready: VecDeque<String>,
    limit: usize,
}

impl FrameReader {
    pub fn new(flow: Flow) -> Self {
        Self::with_limit(flow, DEFAULT_LIMIT)
    }

    pub fn with_limit(flow: Flow, limit: usize) -> Self {
        FrameReader { flow, pending: Vec::new(), ready: VecDeque::new(), limit }
    }

    /// Appends received bytes. Fails if a packet goes over the limit without ending (what was pending is discarded).
    pub fn feed(&mut self, bytes: &[u8]) -> Result<(), ProtocolError> {
        for part in bytes.split_inclusive(|b| *b == 0) {
            if let Some((&0, body)) = part.split_last() {
                self.pending.extend_from_slice(body);
                let pack = std::mem::take(&mut self.pending);
                self.keep(&pack);
            } else {
                self.pending.extend_from_slice(part);
                if self.pending.len() > self.limit {
                    self.pending.clear();
                    return Err(ProtocolError::FrameTooLarge { limit: self.limit });
                }
            }
        }
        Ok(())
    }

    fn keep(&mut self, pack: &[u8]) {
        let text = String::from_utf8_lossy(pack);
        match self.flow {
            Flow::FromServer => {
                if !text.is_empty() {
                    self.ready.push_back(text.into_owned());
                }
            }
            Flow::FromClient => {
                for line in text.split('\n') {
                    let line = line.strip_suffix('\r').unwrap_or(line);
                    if !line.is_empty() {
                        self.ready.push_back(line.to_owned());
                    }
                }
            }
        }
    }

    /// The next whole message, if any.
    pub fn next_message(&mut self) -> Option<String> {
        self.ready.pop_front()
    }

    /// How many bytes of a still-unfinished packet are kept.
    pub fn pending_bytes(&self) -> usize {
        self.pending.len()
    }
}

/// Bytes of a packet the server sends.
pub fn server_frame(text: &str) -> Vec<u8> {
    let mut v = Vec::with_capacity(text.len() + 1);
    v.extend_from_slice(text.as_bytes());
    v.push(0);
    v
}

/// Bytes of a client packet with one or more lines.
pub fn client_frame<S: AsRef<str>>(lines: &[S]) -> Vec<u8> {
    let mut v = Vec::new();
    for l in lines {
        v.extend_from_slice(l.as_ref().as_bytes());
        v.push(b'\n');
    }
    v.push(0);
    v
}
