//! Small generator for the cipher key and the tickets. Seeded from the standard library's random state; it is not
//! cryptographic, and the login only runs on 127.0.0.1.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Random {
    state: u64,
}

impl Random {
    pub fn from_entropy() -> Self {
        let mut h = RandomState::new().build_hasher();
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        h.write_u128(nanos);
        Random { state: h.finish() | 1 }
    }

    pub fn with_seed(seed: u64) -> Self {
        Random { state: seed | 1 }
    }

    /// xorshift64*.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// `len` symbols picked from `alphabet`.
    pub fn text(&mut self, len: usize, alphabet: &[u8]) -> String {
        (0..len).map(|_| alphabet[(self.next_u64() % alphabet.len() as u64) as usize] as char).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_protocol::path::ALPHABET;

    #[test]
    fn text_uses_only_the_alphabet_and_has_the_length() {
        let mut r = Random::with_seed(7);
        let t = r.text(40, ALPHABET);
        assert_eq!(t.chars().count(), 40);
        assert!(t.bytes().all(|b| ALPHABET.contains(&b)));
    }

    #[test]
    fn same_seed_same_sequence_and_different_seeds_differ() {
        assert_eq!(Random::with_seed(3).next_u64(), Random::with_seed(3).next_u64());
        assert_ne!(Random::with_seed(3).next_u64(), Random::with_seed(4).next_u64());
    }

    #[test]
    fn entropy_keys_differ() {
        let a = Random::from_entropy().text(32, ALPHABET);
        let b = Random::from_entropy().text(32, ALPHABET);
        assert_ne!(a, b);
    }
}
