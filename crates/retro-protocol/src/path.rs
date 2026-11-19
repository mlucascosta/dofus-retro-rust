//! 64-symbol alphabet, cell and direction codes, and movement paths.
//!
//! Cell: two symbols, the first one is cell / 64 and the second cell mod 64.
//! Direction: one symbol, from `a` (0) to `h` (7).
//! Path: sequence of steps, each one with direction + cell (3 symbols).

use crate::error::ProtocolError;
use crate::ids::CellId;
use std::fmt;

pub const ALPHABET: &[u8; 64] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";

pub fn alphabet_index(c: char) -> Option<usize> {
    match c {
        'a'..='z' => Some(c as usize - 'a' as usize),
        'A'..='Z' => Some(c as usize - 'A' as usize + 26),
        '0'..='9' => Some(c as usize - '0' as usize + 52),
        '-' => Some(62),
        '_' => Some(63),
        _ => None,
    }
}

pub fn encode_cell(c: CellId) -> String {
    let n = c.0 as usize % 4096;
    let mut s = String::with_capacity(2);
    s.push(ALPHABET[n / 64] as char);
    s.push(ALPHABET[n % 64] as char);
    s
}

pub fn decode_cell(s: &str) -> Result<CellId, ProtocolError> {
    let mut it = s.chars();
    match (it.next(), it.next(), it.next()) {
        (Some(a), Some(b), None) => {
            let a = alphabet_index(a).ok_or(ProtocolError::OutOfAlphabet(a))?;
            let b = alphabet_index(b).ok_or(ProtocolError::OutOfAlphabet(b))?;
            Ok(CellId((a * 64 + b) as u16))
        }
        _ => Err(ProtocolError::malformed(s, "cell needs two symbols")),
    }
}

/// One of the 8 directions; on the diamond map, the even ones are diagonals of the screen grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Direction(u8);

impl Direction {
    pub fn new(n: u8) -> Option<Self> {
        (n < 8).then_some(Direction(n))
    }
    pub fn number(self) -> u8 {
        self.0
    }
    pub fn symbol(self) -> char {
        ALPHABET[self.0 as usize] as char
    }
    pub fn from_symbol(c: char) -> Result<Self, ProtocolError> {
        match alphabet_index(c) {
            Some(n) if n < 8 => Ok(Direction(n as u8)),
            _ => Err(ProtocolError::OutOfAlphabet(c)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Step {
    pub direction: Direction,
    pub cell: CellId,
}

/// Movement path. In the client request, the steps lead to the destination; in the server notice, the first step is
/// the start cell.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct MovePath(pub Vec<Step>);

impl MovePath {
    pub fn read(s: &str) -> Result<Self, ProtocolError> {
        let symbols: Vec<char> = s.chars().collect();
        if symbols.is_empty() || symbols.len() % 3 != 0 {
            return Err(ProtocolError::malformed(s, "path needs groups of 3 symbols"));
        }
        symbols
            .chunks(3)
            .map(|p| {
                Ok(Step {
                    direction: Direction::from_symbol(p[0])?,
                    cell: decode_cell(&p[1..].iter().collect::<String>())?,
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(MovePath)
    }

    pub fn destination(&self) -> Option<CellId> {
        self.0.last().map(|p| p.cell)
    }
}

impl fmt::Display for MovePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for p in &self.0 {
            write!(f, "{}{}", p.direction.symbol(), encode_cell(p.cell))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_round_trip() {
        for n in [0u16, 1, 63, 64, 300, 478, 4095] {
            assert_eq!(decode_cell(&encode_cell(CellId(n))).unwrap(), CellId(n));
        }
        assert_eq!(encode_cell(CellId(300)), "eS");
    }

    #[test]
    fn path_round_trip() {
        let c = MovePath::read("aeMbeNdfa").unwrap();
        assert_eq!(c.0.len(), 3);
        assert_eq!(c.0[1].direction.number(), 1);
        assert_eq!(c.destination(), Some(CellId(5 * 64)));
        assert_eq!(c.to_string(), "aeMbeNdfa");
        assert!(MovePath::read("aeMb").is_err());
        assert!(MovePath::read("ieMb").is_err());
    }
}
