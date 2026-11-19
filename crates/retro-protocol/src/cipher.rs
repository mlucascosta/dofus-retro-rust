//! Password cipher. The login sends a key (`HC` + key); the client answers with the password encrypted with it.
//!
//! For each password character, at position i, with code c and k = code of character i of the key:
//! two alphabet symbols come out, the one at index (c / 16 + k) mod 64 and the one at index (c mod 16 + k) mod 64.
//! The result gets the `#1` prefix.

use crate::error::ProtocolError;
use crate::path::{alphabet_index, ALPHABET};

/// Encrypted password prefix.
pub const PREFIX: &str = "#1";

pub fn encrypt_password(password: &str, key: &str) -> Result<String, ProtocolError> {
    let key: Vec<u32> = key.chars().map(u32::from).collect();
    let n = password.chars().count();
    if key.len() < n {
        return Err(ProtocolError::ShortKey { password: n, key: key.len() });
    }
    let mut out = String::with_capacity(2 + 2 * n);
    out.push_str(PREFIX);
    for (c, k) in password.chars().map(u32::from).zip(&key) {
        out.push(ALPHABET[((c / 16 + k) % 64) as usize] as char);
        out.push(ALPHABET[((c % 16 + k) % 64) as usize] as char);
    }
    Ok(out)
}

/// The inverse, for the server side (and for tests). Only exact for characters with code below 1024.
pub fn decrypt_password(encrypted: &str, key: &str) -> Result<String, ProtocolError> {
    let body = encrypted
        .strip_prefix(PREFIX)
        .ok_or_else(|| ProtocolError::malformed(encrypted, "encrypted password without the #1 prefix"))?;
    let symbols: Vec<char> = body.chars().collect();
    if symbols.len() % 2 != 0 {
        return Err(ProtocolError::malformed(encrypted, "odd number of symbols"));
    }
    let key: Vec<u32> = key.chars().map(u32::from).collect();
    if key.len() < symbols.len() / 2 {
        return Err(ProtocolError::ShortKey { password: symbols.len() / 2, key: key.len() });
    }
    let mut out = String::new();
    for (pair, k) in symbols.chunks(2).zip(&key) {
        let a = alphabet_index(pair[0]).ok_or(ProtocolError::OutOfAlphabet(pair[0]))? as u32;
        let b = alphabet_index(pair[1]).ok_or(ProtocolError::OutOfAlphabet(pair[1]))? as u32;
        let high = (a + 64 * 16 - k % 64) % 64;
        let low = (b + 64 * 16 - k % 64) % 64;
        if low >= 16 {
            return Err(ProtocolError::malformed(encrypted, "pair that did not come from this key"));
        }
        let c = high * 16 + low;
        out.push(char::from_u32(c).ok_or_else(|| ProtocolError::malformed(encrypted, "invalid character code"))?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_computed_example() {
        // 'A' = 65: 65/16 = 4, 65%16 = 1; key 'a' = 97 → (4+97)%64 = 37 → 'L'; (1+97)%64 = 34 → 'I'
        assert_eq!(encrypt_password("A", "a").unwrap(), "#1LI");
    }

    #[test]
    fn round_trip() {
        let key = "kqjxzwbvnmplrtsdgfhcueyoaiKQJXZW";
        for password in ["tester", "test", "Senha-Com_Simbolos!9", "ção"] {
            let c = encrypt_password(password, key).unwrap();
            assert_eq!(decrypt_password(&c, key).unwrap(), password);
        }
    }

    #[test]
    fn short_key() {
        assert!(matches!(encrypt_password("comprida", "abc"), Err(ProtocolError::ShortKey { .. })));
    }
}
