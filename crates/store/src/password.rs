//! Password hashes for the accounts (spec 49, section 12): Argon2id with a random salt, kept as a PHC string.

use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::Argon2;

/// The prefix every hash made here has; used to tell a hash from a clear text.
pub const PREFIX: &str = "$argon2id$";

/// Hashes `clear` with a new random salt. The result is the PHC string (algorithm, cost, salt and hash).
pub fn hash(clear: &str) -> Result<String, String> {
    Argon2::default()
        .hash_password(clear.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| format!("store: the password could not be hashed: {e}"))
}

/// Whether `clear` is the password behind `stored`. A `stored` that is not a valid hash never matches.
pub fn verify(clear: &str, stored: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored) else {
        return false;
    };
    Argon2::default().verify_password(clear.as_bytes(), &parsed).is_ok()
}

/// Whether `text` looks like a hash made by [`hash`] (and can be kept in an account).
pub fn is_hash(text: &str) -> bool {
    text.starts_with(PREFIX) && PasswordHash::new(text).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_checks_only_its_own_password_and_has_a_salt() {
        let a = hash("segredo").unwrap();
        let b = hash("segredo").unwrap();
        assert!(a.starts_with(PREFIX) && is_hash(&a));
        assert_ne!(a, b, "a new salt each time");
        assert!(verify("segredo", &a) && verify("segredo", &b));
        assert!(!verify("Segredo", &a));
        assert!(!verify("", &a));
    }

    #[test]
    fn what_is_not_a_hash_never_matches() {
        for stored in ["", "segredo", "$argon2id$", "$argon2id$v=19$m=1$x", "$2b$12$abc"] {
            assert!(!verify("segredo", stored), "{stored}");
            assert!(!is_hash(stored), "{stored}");
        }
    }
}
