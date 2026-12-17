//! Alias ID generator (`u-<uuid>`, issue #648 step 2): Caravan mints new alias IDs on the server (`POST /api/aliases/put` and
//! `POST /api/agent/aliases/save` without `id`); tests and frozen-answer runs inject a deterministic sequential generator so snapshots
//! stay reproducible from run to run.

use crate::paths::Environment;
use crate::store::base::Document;
use net::Randomness;
use rules::AppError;
use std::sync::atomic::{AtomicU64, Ordering};

/// Server-side generator of `u-<uuid>` identifiers for newly created aliases.
pub struct AliasIdMint {
    sequential: Option<AtomicU64>,
}

impl AliasIdMint {
    const ENV_KEY: &'static str = "CARAVAN_TEST_ALIAS_IDS";
    const DRAWS: usize = 16;

    /// Production generator backed by OS CSPRNG (`Randomness::bytes(16)` formatted as UUIDv4).
    pub fn random() -> Self {
        Self { sequential: None }
    }

    /// Deterministic sequential generator for unit tests and frozen conformance runs.
    pub fn sequential() -> Self {
        Self { sequential: Some(AtomicU64::new(1)) }
    }

    /// Choose `sequential()` when `CARAVAN_TEST_ALIAS_IDS=1`, `random()` otherwise.
    pub fn from_env(env: &Environment) -> Self {
        if env.get(Self::ENV_KEY).is_some_and(|v| v == "1") { Self::sequential() } else { Self::random() }
    }

    /// Mint a fresh `u-<uuid>` ID that does not collide with any entry in `doc["paramEntries"]`.
    pub fn next(&self, doc: &Document) -> Result<String, AppError> {
        let taken = |candidate: &str| {
            doc.get("paramEntries").and_then(serde_json::Value::as_object).is_some_and(|entries| entries.contains_key(candidate))
        };
        if let Some(counter) = &self.sequential {
            loop {
                let n = counter.fetch_add(1, Ordering::SeqCst);
                let id = format!("u-00000000-0000-4000-8000-{n:012x}");
                if !taken(&id) {
                    return Ok(id);
                }
            }
        }
        for _ in 0..Self::DRAWS {
            let mut bytes = Randomness::bytes(16)
                .ok_or_else(|| AppError::with_status("the system gave no randomness for a new alias id", 500))?;
            if let Some(b6) = bytes.get_mut(6) {
                *b6 = (*b6 & 0x0f) | 0x40;
            }
            if let Some(b8) = bytes.get_mut(8) {
                *b8 = (*b8 & 0x3f) | 0x80;
            }
            let id = Self::format_uuid(&bytes);
            if !taken(&id) {
                return Ok(id);
            }
        }
        Err(AppError::with_status("no free id for a new alias", 500))
    }

    fn format_uuid(bytes: &[u8]) -> String {
        let hex = |slice: &[u8]| slice.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let p1 = hex(bytes.get(0..4).unwrap_or(&[]));
        let p2 = hex(bytes.get(4..6).unwrap_or(&[]));
        let p3 = hex(bytes.get(6..8).unwrap_or(&[]));
        let p4 = hex(bytes.get(8..10).unwrap_or(&[]));
        let p5 = hex(bytes.get(10..16).unwrap_or(&[]));
        format!("u-{p1}-{p2}-{p3}-{p4}-{p5}")
    }
}
