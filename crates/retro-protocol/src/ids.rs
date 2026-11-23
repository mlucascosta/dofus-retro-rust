//! Strong types for the identifiers that travel in the protocol.

use std::fmt;
use std::str::FromStr;

macro_rules! number {
    ($(#[$doc:meta])* $name:ident, $kind:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub $kind);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl FromStr for $name {
            type Err = std::num::ParseIntError;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                s.trim().parse().map($name)
            }
        }
    };
}

number!(
    /// Character number.
    CharacterId,
    i64
);
number!(
    /// Map number.
    MapId,
    u32
);
number!(
    /// Index of a cell inside the map (0 to 4095 fits in two symbols).
    CellId,
    u16
);
number!(
    /// Game server number, as the login lists it.
    ServerId,
    u16
);
number!(
    /// Character breed (1 to 12 in Dofus; a private server may send higher numbers).
    BreedId,
    u16
);
number!(
    /// Sprite (look) number of a character.
    SpriteId,
    u32
);

/// Character gender; 0 or 1 in the protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gender {
    Male,
    Female,
}

impl Gender {
    pub fn number(self) -> u8 {
        match self {
            Gender::Male => 0,
            Gender::Female => 1,
        }
    }

    pub fn from_number(n: u8) -> Option<Self> {
        match n {
            0 => Some(Gender::Male),
            1 => Some(Gender::Female),
            _ => None,
        }
    }
}

/// Color chosen by the player (0xRRGGBB) or none (-1 in the protocol).
///
/// Mind the base: in the creation request the color goes in decimal; in the lists the server sends, in hexadecimal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Color(pub Option<u32>);

impl Color {
    pub const NONE: Color = Color(None);

    pub fn decimal(&self) -> String {
        self.0.map_or_else(|| "-1".to_owned(), |c| c.to_string())
    }

    pub fn hexadecimal(&self) -> String {
        self.0.map_or_else(|| "-1".to_owned(), |c| format!("{c:x}"))
    }

    pub fn from_decimal(s: &str) -> Option<Color> {
        if s == "-1" {
            return Some(Color(None));
        }
        s.parse().ok().map(|c| Color(Some(c)))
    }

    pub fn from_hex(s: &str) -> Option<Color> {
        if s == "-1" {
            return Some(Color(None));
        }
        u32::from_str_radix(s, 16).ok().map(|c| Color(Some(c)))
    }
}

/// Ticket the login hands out to enter the game.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Ticket(pub String);

/// Decryption key of the map file (hexadecimal text), which the game sends when entering the map.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MapKey(pub String);

/// Date stamp of the map file (part of the file name in the client).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MapDate(pub String);
