//! The lock of the answers: a pair of keys. The open one shuts, and stands in the file as it is. The one that opens stands beside it under the password.
//!
//! The box is libsodium's sealed box whole, as `crypto_box` makes it. Nothing here puts a lock together of parts.

use super::Refusal;
use crate::common::under_password::UnderPassword;
use crypto_box::aead::OsRng;
use crypto_box::{PublicKey, SecretKey};
use net::Base64Std;
use serde_json::{Value, json};

/// The lock as the file holds it.
pub(super) struct Lock {
    open: PublicKey,
    shut: Value,
}

impl Lock {
    /// A new pair, the key that opens under `password`.
    pub(super) fn made(password: &str) -> Result<Self, Refusal> {
        Self::around(&SecretKey::generate(&mut OsRng), password)
    }

    /// The same pair under `password`. What was shut stays as it is, and opens as before.
    pub(super) fn around(key: &SecretKey, password: &str) -> Result<Self, Refusal> {
        let shut = UnderPassword::shut(&key.to_bytes(), password).ok_or_else(|| Refusal::unshut("the key"))?;
        Ok(Self { open: key.public_key(), shut })
    }

    /// The lock a file holds; none where its words are no lock.
    pub(super) fn read(said: &Value) -> Option<Self> {
        let open = PublicKey::from_slice(&Base64Std::decode(said["open"].as_str()?)?).ok()?;
        said.get("shut").filter(|shut| UnderPassword::holds(shut)).map(|shut| Self { open, shut: shut.clone() })
    }

    /// How the file holds it.
    pub(super) fn json(&self) -> Value {
        json!({"open": self.name(), "shut": self.shut})
    }

    /// What tells this lock from one made after it was forgotten: its open key.
    pub(super) fn name(&self) -> String {
        Base64Std::encode(self.open.as_bytes())
    }

    /// The key that opens. It takes a password's count (`UnderPassword`). An open key that is not its pair was put there by somebody else, who then reads what
    /// was shut since: that is said, and nothing opens.
    pub(super) fn key(&self, password: &str) -> Result<SecretKey, Refusal> {
        let bytes = UnderPassword::open(&self.shut, password).ok_or(Refusal::Wrong)?;
        let key = SecretKey::from_slice(&bytes).map_err(|_| Refusal::Wrong)?;
        if key.public_key() != self.open {
            return Err(Refusal::Unread("the two keys of the lock are not a pair".to_string()));
        }
        Ok(key)
    }

    /// `said` in a box of its own, with what it was shut for. No password is needed, and the box does not open without one.
    #[cfg(test)]
    pub(super) fn boxed(&self, purpose: &str, said: &Value) -> Result<String, Refusal> {
        let words = json!({"for": purpose, "said": said}).to_string();
        let sealed = self.open.seal(&mut OsRng, words.as_bytes()).map_err(|_| Refusal::unshut("the words"))?;
        Ok(Base64Std::encode(&sealed))
    }

    /// What a box shut for `purpose` holds. None for a box of another purpose or another lock, and for one somebody changed.
    pub(super) fn unboxed(key: &SecretKey, purpose: &str, sealed: &str) -> Option<Value> {
        let mut words: Value = serde_json::from_slice(&key.unseal(&Base64Std::decode(sealed)?).ok()?).ok()?;
        (words["for"] == purpose).then(|| words["said"].take())
    }
}
