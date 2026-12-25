//! The architecture a model's weights or its checkpoint's config name, and which engines claim it (#484, #546): a package says the
//! architectures its engine is built for. The registry finds the claimants (`RunnerRegistry::arch_claimants`), and the library's list
//! asks it about a GGUF's header (`models/listing.rs`).

use super::runner::Runner;
use serde_json::Value;

/// An architecture read from weights or a checkpoint config. A package can claim support for it.
#[derive(Clone, Copy)]
pub enum ModelArchitecture<'a> {
    /// The `general.architecture` word in a non-speech GGUF header, with the header's facts (`ggufMeta`), which the shape its claimant's
    /// engine is built for is held to (#546).
    Gguf(&'a str, &'a Value),
    /// The architecture named in a checkpoint's config.
    Safetensors(&'a str),
}

impl ModelArchitecture<'_> {
    /// Whether this runner declares support for the architecture: its package claims it, and a GGUF's header says no other value of a
    /// fact of the shape its engine is built for (`Runner::gguf_shape`). A fact the header does not say leaves the claim to the
    /// architecture, as before any shape was said: a header read before it named its width.
    pub fn claimed_by(self, runner: &dyn Runner) -> bool {
        let row = runner.row();
        match self {
            Self::Gguf(name, header) => {
                let other =
                    |(key, said): &(&str, i64)| header.get(key).and_then(Value::as_i64).is_some_and(|is| is != 0 && is != *said);
                row.gguf_archs.contains(&name) && !runner.gguf_shape().iter().any(other)
            }
            Self::Safetensors(name) => row.st_archs.contains(&name),
        }
    }
}
