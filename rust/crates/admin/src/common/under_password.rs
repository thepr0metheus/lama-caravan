//! A secret under a password, as the caravan's files hold one: the accounts and the cloud keys of a settings file, and the key that opens the models'
//! answers. The password itself is in none of them.

use net::{Base64Std, Randomness, Scrypt, SealedBytes};
use rules::Coerce;
use serde_json::{Value, json};

/// The object a file holds such a secret as: what locked it, the salt and the nonce it was locked with, and the locked bytes.
pub struct UnderPassword;

impl UnderPassword {
    const MARK: &'static str = "aes-256-gcm/scrypt";
    /// How long a password is counted. A build for tests counts eighteen times slower, 1.6 s for one password, and the tests count dozens: theirs is a short
    /// count. `tests/golden.rs` holds the program's own.
    const COST: usize = if cfg!(test) { 1 << 8 } else { 1 << 15 };
    const SIZE: usize = 8;
    const PARALLEL: usize = 1;
    const KEY_BYTES: usize = 32;
    const SALT_BYTES: usize = 16;
    const NONCE_BYTES: usize = 12;

    /// The key a password is worth. It takes 32 MiB and up to a second on purpose, so that nobody tries passwords by the thousand: no lock is held
    /// meanwhile.
    fn key(password: &str, salt: &[u8]) -> Vec<u8> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("the count of a password");
        Scrypt::derive(password.as_bytes(), salt, Self::COST, Self::SIZE, Self::PARALLEL, Self::KEY_BYTES)
    }

    /// `plain` locked with `password`, each time with a salt and a nonce of its own. None where the system gives no random bytes.
    pub fn shut(plain: &[u8], password: &str) -> Option<Value> {
        let salt = Randomness::bytes(Self::SALT_BYTES)?;
        let nonce = Randomness::bytes(Self::NONCE_BYTES)?;
        let sealed = SealedBytes::seal(&Self::key(password, &salt), &nonce, plain)?;
        Some(json!({
            "enc": Self::MARK,
            "salt": Base64Std::encode(&salt),
            "nonce": Base64Std::encode(&nonce),
            "data": Base64Std::encode(&sealed),
        }))
    }

    /// Whether `said` is a secret locked so.
    pub fn holds(said: &Value) -> bool {
        Coerce::text(said.get("enc")) == Self::MARK
    }

    /// The secret. None for another password and for an object somebody changed: the lock does not tell one from the other.
    pub fn open(said: &Value, password: &str) -> Option<Vec<u8>> {
        let part = |name: &str| Base64Std::decode(&Coerce::text(said.get(name)));
        let (salt, nonce, data) = (part("salt")?, part("nonce")?, part("data")?);
        SealedBytes::open(&Self::key(password, &salt), &nonce, &data)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed test stops at the violated invariant")]

    use super::*;

    /// A salt met twice lets one count try a password on two files at once, and a nonce met twice under one key gives away what the key locks.
    #[test]
    fn the_same_secret_is_locked_differently_each_time() {
        let once = || UnderPassword::shut(b"the same words", "the same password").unwrap();
        let (one, other) = (once(), once());
        for part in ["salt", "nonce", "data"] {
            assert_ne!(one[part], other[part], "{part}");
        }
        let size = |part: &str| Base64Std::decode(one[part].as_str().unwrap()).unwrap().len();
        assert_eq!((size("salt"), size("nonce")), (UnderPassword::SALT_BYTES, UnderPassword::NONCE_BYTES));
        for said in [one.clone(), other] {
            assert_eq!(UnderPassword::open(&said, "the same password").unwrap(), b"the same words");
            assert_eq!(UnderPassword::open(&said, "another password"), None);
        }
    }
}
