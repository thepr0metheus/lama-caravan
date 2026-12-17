//! What a config asks of speculative decoding, and what that means for the machine: a draft file is a second model whose
//! pages the cell's group also holds. The builder matches on this to push its switches, and the memory need asks it whether a
//! draft comes with the start before weighing it (issue #189) — the two must load and weigh the same file, so the decision is
//! made here once rather than twice and drifting apart.

use crate::common::draft::DraftFile;
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use rules::{AliasRole, RoleWords};

/// What the speculation fields of a config ask the start to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Speculation {
    /// No speculation: no `--spec-type`, and no second model to hold.
    None,
    /// An `ngram-*` type: it drafts from what the engine already has, so no file is loaded. Carries the word for `--spec-type`.
    FromPrompt(String),
    /// `draft-mtp` with no file of its own: the model's own head does the drafting.
    OwnHead,
    /// A draft model to load, under the speculative type its own name gives it where the cell named none.
    DraftFile(String),
}

impl Speculation {
    /// What `--gpu-layers-draft` says when the cell leaves the field empty: every layer on a card. The need weighs a draft by the
    /// same word, so what the builder asks for and what the ceiling pays for are one decision (issue #189).
    pub const EVERY_LAYER: &'static str = "999";

    /// What a build that says `roles` and keeps the files of `config` asks of speculation. An embedding cell speculates with nothing
    /// whatever its roles say, as the builder has always cleared the type for one.
    pub fn of(roles: &RoleWords, config: &BuildFields) -> Self {
        if roles.on(AliasRole::EmbeddingMode) {
            return Self::None;
        }
        // absent-ok: a build that names no type asks for none, or for its file's own.
        let said = roles.word(AliasRole::DraftType).unwrap_or_default().to_lowercase();
        let kind = if said == "mtp" { "draft-mtp".to_string() } else { said };
        if kind.starts_with("ngram-") {
            return Self::FromPrompt(kind);
        }
        let path = config.word(Field::SPEC_DRAFT_MODEL_FILE);
        if !path.is_empty() {
            let asked = if kind.is_empty() { Self::launch_type(&path).to_string() } else { kind };
            // A file of the type "none" is a file the cell keeps without drafting by it: nothing is loaded for speculation.
            return if asked == "none" { Self::None } else { Self::DraftFile(asked) };
        }
        if kind == "draft-mtp" {
            return Self::OwnHead;
        }
        Self::None
    }

    /// Whether the start loads a draft model of its own, whose weight belongs to the machine's memory.
    pub fn loads_a_draft(&self) -> bool {
        matches!(self, Self::DraftFile(_))
    }

    /// Whether `--spec-draft-cpu-moe` asks for a draft's experts to stay in memory: the switch is the engine's to refuse on an
    /// embedding cell, and the memory need weighs a draft by the same word (issue #189).
    pub fn draft_cpu_moe(roles: &RoleWords) -> bool {
        !roles.on(AliasRole::EmbeddingMode) && roles.on(AliasRole::DraftExpertsInRam)
    }

    /// The speculative type a cell with no type of its own launches this file with: the sidecar's own word, or a plain draft.
    pub fn launch_type(path: &str) -> &'static str {
        DraftFile::new(path).launch_type()
    }
}
