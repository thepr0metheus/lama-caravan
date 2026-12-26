//! What a judge proves itself by: a key of its own, said once, in the text its agent is given.
//!
//! The file holds two things made of a key, each by a way of its own. The fingerprint a key is known by stands there as it is. What opens the judge's way to
//! the answers stands nowhere: it is made anew of the key each time the judge says it, and the fingerprint does not lead to it.

use net::{Base64Std, Pbkdf2, Randomness, SealedBytes, Sha256};
use serde_json::Value;

/// Words shut with 32 bytes of key: the nonce, and what it shut.
pub(super) struct Shut;

impl Shut {
    const KEY: usize = 32;
    const NONCE: usize = 12;

    /// A key for one use; none where the system gives no random bytes.
    pub(super) fn key() -> Option<Vec<u8>> {
        Randomness::bytes(Self::KEY)
    }

    pub(super) fn of(key: &[u8], said: &Value) -> Option<Vec<u8>> {
        let nonce = Randomness::bytes(Self::NONCE)?;
        let sealed = SealedBytes::seal(key, &nonce, said.to_string().as_bytes())?;
        Some([nonce, sealed].concat())
    }

    /// What was shut. None for another key, and for bytes somebody changed.
    pub(super) fn read(key: &[u8], bytes: &[u8]) -> Option<Value> {
        let (nonce, sealed) = bytes.split_at_checked(Self::NONCE)?;
        serde_json::from_slice(&SealedBytes::open(key, nonce, sealed)?).ok()
    }
}

/// A key as somebody says it.
pub(super) struct JudgeKey<'said>(&'said str);

impl<'said> JudgeKey<'said> {
    const START: &'static str = "judge-";
    const BYTES: usize = 32;

    /// A new key; none where the system gives no random bytes.
    pub(super) fn made() -> Option<String> {
        Randomness::token_urlsafe(Self::BYTES).map(|word| format!("{}{word}", Self::START))
    }

    pub(super) fn of(said: &'said str) -> Self {
        Self(said)
    }

    /// The fingerprint the file knows the key by.
    pub(super) fn mark(&self) -> String {
        Sha256::of(format!("a judge's key\n{}", self.0).as_bytes())
    }

    /// One count will do: a key is 256 random bits, and nobody goes through them as through passwords.
    fn opener(&self) -> [u8; 32] {
        Pbkdf2::derive(self.0.as_bytes(), b"a judge's way to the answers", 1)
    }

    /// `said` shut so that this key alone opens it.
    pub(super) fn shut(&self, said: &Value) -> Option<String> {
        Shut::of(&self.opener(), said).map(|bytes| Base64Std::encode(&bytes))
    }

    pub(super) fn read(&self, line: &str) -> Option<Value> {
        Shut::read(&self.opener(), &Base64Std::decode(line)?)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed test stops at the violated invariant")]

    use super::{JudgeKey, Shut};
    use net::{Base64Std, Pbkdf2, Sha256};
    use serde_json::json;

    #[test]
    fn a_key_opens_its_own_line_and_no_other() {
        let (one, other) = (JudgeKey::made().unwrap(), JudgeKey::made().unwrap());
        assert_ne!(one, other);
        assert_eq!(one.len(), "judge-".len() + 43, "32 random bytes");
        let line = JudgeKey::of(&one).shut(&json!({"deck": "way"})).unwrap();
        assert_eq!(JudgeKey::of(&one).read(&line), Some(json!({"deck": "way"})));
        assert_eq!(JudgeKey::of(&other).read(&line), None);
        assert_eq!(JudgeKey::of(&one).read(&line[4..]), None);
        assert_ne!(JudgeKey::of(&one).shut(&json!({"deck": "way"})).unwrap(), line, "each line has a nonce of its own");
    }

    /// Whoever read the file has the fingerprint. Neither its letters nor its bytes, nor what the way of a key makes of them, nor a digest of the key made
    /// without a purpose, open anything.
    #[test]
    fn the_fingerprint_opens_nothing() {
        let key = JudgeKey::made().unwrap();
        let (key, said) = (JudgeKey::of(&key), key.clone());
        let line = key.shut(&json!("way")).unwrap();
        let mark = key.mark();
        assert_eq!(mark, JudgeKey::of(&said).mark(), "one key, one fingerprint");
        assert!(!line.contains(&mark) && !mark.contains(&said));
        let bytes = Base64Std::decode(&line).unwrap();
        let unhex = |hex: &str| -> Vec<u8> {
            (0..hex.len() / 2).map(|at| u8::from_str_radix(&hex[at * 2..at * 2 + 2], 16).unwrap()).collect()
        };
        let onward = Pbkdf2::derive(mark.as_bytes(), b"a judge's way to the answers", 1).to_vec();
        for guess in [unhex(&mark), mark.as_bytes()[..32].to_vec(), onward, unhex(&Sha256::of(said.as_bytes()))] {
            assert_eq!(guess.len(), 32);
            assert_eq!(Shut::read(&guess, &bytes), None);
        }
        assert_eq!(JudgeKey::of(&mark).read(&line), None, "nor does it pass for the key");
    }
}
