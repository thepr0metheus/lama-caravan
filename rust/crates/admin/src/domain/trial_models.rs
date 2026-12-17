//! Model kinds come from the library row. Architecture declarations add evidence for each engine separately (#484).
//! The browser and the trial picker read the same cases in contract/model_artifact_kinds.json.
//!
//! A folder of the library a package's table of models names is its runner's kind, the one its package names (#228, #437): a whisper
//! size's CTranslate2 folder is `whisper-size`, an NLLB repository's checkpoint folder `nllb-repo`, a Moonshine language's folder
//! `moonshine-lang` (`ModelTables::at`). A trial starts the cell by the word the runner's field holds for it. A trial copies and
//! downloads nothing.

use super::runner::{Runner, RunnerRegistry};
use crate::models::model_tables::ModelTables;
use rules::{Coerce, WeightFormats};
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

/// The library's kinds and the runners that can use them for a trial.
pub struct ModelKinds<'a> {
    registry: &'a RunnerRegistry,
    /// The formats of one weight file its packages declare, read once.
    formats: WeightFormats,
}

impl<'a> ModelKinds<'a> {
    /// GGUF with no speech variant in its header.
    pub const LLM_GGUF: &'static str = "llm-gguf";
    /// A GGUF of a recognizer: its header says `stt.*`.
    pub const ASR_GGUF: &'static str = "asr-gguf";
    /// Any safetensors checkpoint.
    pub const SAFETENSORS: &'static str = "safetensors";

    /// The kinds of `registry`.
    pub fn of(registry: &'a RunnerRegistry) -> Self {
        Self { registry, formats: registry.weight_formats() }
    }

    /// The kind of one row of the library — a model's row of the GGUF listing, a folder's of the checkpoints —; none for a row that is no
    /// model a trial starts: a projector, a draft, a hub cache (`hf-cache`, the whisper/ and translate/ caches of before among them).
    pub fn of_row(&self, row: &Value) -> Option<&'static str> {
        let said = Coerce::text(row.get("path"));
        if let Some(folder) = ModelTables::new(self.registry).at(&said) {
            return folder.row.artifacts.first().copied();
        }
        match Coerce::text(row.get("kind")).as_str() {
            // The format by the ending of the file's name, in any case: GGUF's, or one a package declares, whose kind its package names.
            "model" => match self.formats.of_name(&said)? {
                WeightFormats::OWN if !Self::gguf_fact(row, "sttVariant").is_empty() => Some(Self::ASR_GGUF),
                WeightFormats::OWN => Some(Self::LLM_GGUF),
                declared => self.registry.format_kind(declared),
            },
            "safetensors" => Some(Self::SAFETENSORS),
            _ => None,
        }
    }

    fn gguf_fact(row: &Value, key: &str) -> String {
        Coerce::text(row.get("ggufMeta").and_then(|meta| meta.get(key)))
    }

    /// A package's architecture declaration applies only to the matching carrier.
    fn claim<'r>(row: &'r Value, kind: &str) -> Option<ModelArchitecture<'r>> {
        match kind {
            Self::LLM_GGUF => {
                let header = row.get("ggufMeta")?;
                header.get("architecture")?.as_str().map(|name| ModelArchitecture::Gguf(name, header))
            }
            Self::SAFETENSORS => row.get("arch")?.as_str().map(ModelArchitecture::Safetensors),
            _ => None,
        }
    }

    /// Whether the engine names this kind or explicitly supports the architecture. The latter never takes the kind away
    /// from another engine. Trials require a named kind because they must pick a model to run unattended.
    pub fn takes(&self, row: &Value, engine: &str, kinds: &[&str]) -> bool {
        let Some(kind) = self.of_row(row) else { return false };
        if kinds.contains(&kind) {
            return true;
        }
        let runner = self.registry.get(engine);
        kinds.iter().any(|kind| *kind != WeightFormats::ANY && runner.row().artifacts.contains(kind))
            && Self::claim(row, kind).is_some_and(|arch| arch.claimed_by(runner))
    }

    /// A generic carrier is enough to offer a manual launch. If its architecture has specialist declarations, a trial for another
    /// engine also needs evidence for the build it is about to judge.
    pub fn needs_build_proof(&self, row: &Value, engine: &str) -> bool {
        self.of_row(row)
            .and_then(|kind| Self::claim(row, kind))
            .is_some_and(|arch| !arch.claimed_by(self.registry.get(engine)) && !self.registry.arch_claimants(arch).is_empty())
    }

    /// Engine ids whose declarations give evidence of what the model does.
    /// A generic kind alone says nothing about the model's job.
    pub fn evidence(&self, row: &Value) -> Vec<&'static str> {
        let Some(kind) = self.of_row(row) else { return Vec::new() };
        if let Some(arch) = Self::claim(row, kind) {
            return self.registry.arch_claimants(arch);
        }
        self.registry
            .all_with_linked()
            .filter(|runner| runner.row().artifacts.first() == Some(&kind))
            .map(|runner| runner.row().id)
            .collect()
    }

    /// A row's size in bytes, as the library said it; none for a row of no size said, which is never the smallest.
    pub fn size(row: &Value) -> Option<i64> {
        row.get("size").and_then(Value::as_i64).filter(|size| *size > 0)
    }

    /// The smallest row the engine takes for `kinds`, by the size in bytes. Rows with no size are skipped.
    /// A trial also considers what the caravan knows of the model (#313,
    /// fleet/engine_trials/model_work.rs).
    pub fn smallest<'r>(&self, rows: &'r [Value], engine: &str, kinds: &[&str]) -> Option<&'r Value> {
        rows.iter()
            .filter(|row| self.takes(row, engine, kinds))
            .filter_map(|row| Self::size(row).map(|size| (size, row)))
            .min_by_key(|(size, _)| *size)
            .map(|(_, row)| row)
    }
}
