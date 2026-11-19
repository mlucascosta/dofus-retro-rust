use std::fmt;

/// Protocol errors. A message with a known prefix but malformed content becomes [`ProtocolError::Malformed`],
/// keeping the original text for whoever wants to treat it as raw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    /// Known prefix, content that does not follow the format.
    Malformed { text: String, reason: String },
    /// The login key is shorter than the password.
    ShortKey { password: usize, key: usize },
    /// Character outside the protocol's 64-symbol alphabet.
    OutOfAlphabet(char),
    /// The packet went over the size limit without ending.
    FrameTooLarge { limit: usize },
}

impl ProtocolError {
    pub(crate) fn malformed(text: &str, reason: impl Into<String>) -> Self {
        ProtocolError::Malformed { text: text.to_owned(), reason: reason.into() }
    }
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtocolError::Malformed { text, reason } => write!(f, "malformed message ({reason}): {text:?}"),
            ProtocolError::ShortKey { password, key } => {
                write!(f, "the key has {key} characters and the password {password}; the key must be at least as long as the password")
            }
            ProtocolError::OutOfAlphabet(c) => write!(f, "character outside the protocol alphabet: {c:?}"),
            ProtocolError::FrameTooLarge { limit } => write!(f, "packet went over {limit} bytes without ending"),
        }
    }
}

impl std::error::Error for ProtocolError {}
