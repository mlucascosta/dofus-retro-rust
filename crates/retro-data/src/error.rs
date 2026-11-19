use std::fmt;

#[derive(Debug)]
pub enum DataError {
    Io(std::io::Error),
    /// Does not start with FWS or CWS.
    NotSwf,
    /// File compressed with LZMA (ZWS): not used by client 1.39.8.
    UnsupportedCompression,
    Decompression(String),
    /// Ran out of bytes in the middle of a structure.
    Truncated(&'static str),
    /// Code instruction the data reader does not execute.
    UnsupportedInstruction(u8),
    EmptyStack,
    MissingConstant(u16),
    /// Field the file should have and does not.
    MissingField(&'static str),
    /// Text that should be hexadecimal and is not.
    NotHex(usize),
    EmptyKey,
    /// The decrypted text has a character outside the cell alphabet (wrong key).
    OutOfAlphabet {
        position: usize,
    },
    /// The cell text length is not a multiple of 10.
    CellCount(usize),
    /// Target format file not as expected.
    Format(String),
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use DataError as E;
        match self {
            E::Io(e) => write!(f, "read error: {e}"),
            E::NotSwf => write!(f, "not a Flash file (no FWS/CWS at the start)"),
            E::UnsupportedCompression => write!(f, "LZMA-compressed Flash file is not supported"),
            E::Decompression(e) => write!(f, "decompression failed: {e}"),
            E::Truncated(place) => write!(f, "file truncated at {place}"),
            E::UnsupportedInstruction(op) => write!(f, "instruction 0x{op:02x} is not supported by the data reader"),
            E::EmptyStack => write!(f, "code popped from an empty stack"),
            E::MissingConstant(i) => write!(f, "constant {i} outside the table"),
            E::MissingField(c) => write!(f, "missing field: {c}"),
            E::NotHex(p) => write!(f, "non-hexadecimal text at position {p}"),
            E::EmptyKey => write!(f, "empty map key"),
            E::OutOfAlphabet { position } => {
                write!(f, "character outside the cell alphabet at position {position} (wrong key?)")
            }
            E::CellCount(n) => write!(f, "{n} characters do not form 10-symbol cells"),
            E::Format(m) => write!(f, "target format: {m}"),
        }
    }
}

impl std::error::Error for DataError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DataError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for DataError {
    fn from(e: std::io::Error) -> Self {
        DataError::Io(e)
    }
}
