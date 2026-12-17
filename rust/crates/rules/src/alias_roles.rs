//! The 35 system roles an alias may hold (`contract/alias_roles.json`, issue #648 step 3, plan #627 step B12).
//!
//! A role names what Caravan's own rules do with an alias's value — weighing memory, picking the context window for a start or a trial,
//! laying cards, or checking trust in a model's code. One role is held by at most one alias, and one alias holds at most one role. The
//! table is built into the program (`include_str!`) and held equal to `AliasRole::ALL` by `rules/tests/contract.rs` and
//! `scripts/check_alias_roles.py`.

use serde_json::Value;

/// One of the 35 system roles Caravan's rules read or write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AliasRole {
    /// Context window (`context`).
    Context,
    /// Parallel slots (`parallel`).
    Parallel,
    /// Jinja chat templates (`jinja`).
    Jinja,
    /// KV cache quantization (`kv-cache`).
    KvCache,
    /// Card VRAM share (`gpu-memory`).
    GpuMemory,
    /// Weights offloaded to RAM in GiB (`cpu-offload`).
    CpuOffload,
    /// Tensor-parallel card count (`tensor-parallel`).
    TensorParallel,
    /// Reserved VRAM in MiB (`vram-reserve`).
    VramReserve,
    /// Number of MoE expert layers in RAM (`expert-layers-in-ram`).
    ExpertLayersInRam,
    /// All MoE experts in RAM (`all-experts-in-ram`).
    AllExpertsInRam,
    /// Resident experts budget in GiB (`experts-in-ram-gib`).
    ExpertsInRamGib,
    /// N-gram table lazy reading from disk (`lazy-mode`).
    LazyMode,
    /// Trust custom model code (`trust-model-code`).
    TrustModelCode,
    /// Recurrent loop switch (`loop`).
    Loop,
    /// Draft head vocabulary restriction (`draft-language`).
    DraftLanguage,
    /// Target output language (`target-language`).
    TargetLanguage,
    /// Conversation cache RAM limit in MiB (`cache-ram`).
    CacheRam,
    /// Prompt batch size (`batch`).
    Batch,
    /// Micro-batch size (`ubatch`).
    Ubatch,
    /// Full-size sliding-window KV cache (`swa-full`).
    SwaFull,
    /// Unified KV cache across slots (`unified-cache`).
    UnifiedCache,
    /// Flash attention (`flash-attention`).
    FlashAttention,
    /// Model file loading mode (`load-mode`).
    LoadMode,
    /// Speculative decoding kind (`draft-type`).
    DraftType,
    /// Draft model GPU layers (`draft-layers`).
    DraftLayers,
    /// Physical selector of a separate draft model.
    DraftDevice,
    /// Draft model experts in RAM (`draft-experts-in-ram`).
    DraftExpertsInRam,
    /// Draft model KV cache quantization (`draft-kv-cache`).
    DraftKvCache,
    /// Primary GPU index (`primary-gpu`).
    PrimaryGpu,
    /// Multi-GPU split mode (`gpu-split-mode`).
    GpuSplitMode,
    /// Multi-GPU split proportions (`gpu-split-proportions`).
    GpuSplitProportions,
    /// KV cache offload to GPU (`kv-offload`).
    KvOffload,
    /// CPU generation threads (`threads`).
    Threads,
    /// CPU prompt-batch threads (`batch-threads`).
    BatchThreads,
    /// Embeddings mode (`embedding-mode`).
    EmbeddingMode,
}

impl AliasRole {
    /// Every role, in the exact order of `contract/alias_roles.json`.
    pub const ALL: [Self; 35] = [
        Self::Context,
        Self::Parallel,
        Self::Jinja,
        Self::KvCache,
        Self::GpuMemory,
        Self::CpuOffload,
        Self::TensorParallel,
        Self::VramReserve,
        Self::ExpertLayersInRam,
        Self::AllExpertsInRam,
        Self::ExpertsInRamGib,
        Self::LazyMode,
        Self::TrustModelCode,
        Self::Loop,
        Self::DraftLanguage,
        Self::TargetLanguage,
        Self::CacheRam,
        Self::Batch,
        Self::Ubatch,
        Self::SwaFull,
        Self::UnifiedCache,
        Self::FlashAttention,
        Self::LoadMode,
        Self::DraftType,
        Self::DraftLayers,
        Self::DraftDevice,
        Self::DraftExpertsInRam,
        Self::DraftKvCache,
        Self::PrimaryGpu,
        Self::GpuSplitMode,
        Self::GpuSplitProportions,
        Self::KvOffload,
        Self::Threads,
        Self::BatchThreads,
        Self::EmbeddingMode,
    ];

    /// The stable wire and package identifier of the role.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Context => "context",
            Self::Parallel => "parallel",
            Self::Jinja => "jinja",
            Self::KvCache => "kv-cache",
            Self::GpuMemory => "gpu-memory",
            Self::CpuOffload => "cpu-offload",
            Self::TensorParallel => "tensor-parallel",
            Self::VramReserve => "vram-reserve",
            Self::ExpertLayersInRam => "expert-layers-in-ram",
            Self::AllExpertsInRam => "all-experts-in-ram",
            Self::ExpertsInRamGib => "experts-in-ram-gib",
            Self::LazyMode => "lazy-mode",
            Self::TrustModelCode => "trust-model-code",
            Self::Loop => "loop",
            Self::DraftLanguage => "draft-language",
            Self::TargetLanguage => "target-language",
            Self::CacheRam => "cache-ram",
            Self::Batch => "batch",
            Self::Ubatch => "ubatch",
            Self::SwaFull => "swa-full",
            Self::UnifiedCache => "unified-cache",
            Self::FlashAttention => "flash-attention",
            Self::LoadMode => "load-mode",
            Self::DraftType => "draft-type",
            Self::DraftLayers => "draft-layers",
            Self::DraftDevice => "draft-device",
            Self::DraftExpertsInRam => "draft-experts-in-ram",
            Self::DraftKvCache => "draft-kv-cache",
            Self::PrimaryGpu => "primary-gpu",
            Self::GpuSplitMode => "gpu-split-mode",
            Self::GpuSplitProportions => "gpu-split-proportions",
            Self::KvOffload => "kv-offload",
            Self::Threads => "threads",
            Self::BatchThreads => "batch-threads",
            Self::EmbeddingMode => "embedding-mode",
        }
    }

    /// Look up a role by its wire identifier.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.id() == id)
    }

    /// The words a refusal names the role by where it names no field: the role of an alias, which the operator gives a build a value
    /// by — on a build on values (`BuildRoles::said_as`), and in a rule that reads the roles alone (`KvCache::check`).
    pub fn said(self) -> String {
        format!("alias role {}", self.id())
    }
}

/// What template shape and outer bounds a role requires of any alias that holds it.
#[derive(Debug, Clone, PartialEq)]
pub enum AliasRoleTemplate {
    /// On/off switch.
    Boolean,
    /// Free text value.
    Text,
    /// Choice list; `required_choices` names words Caravan writes itself (such as `on`/`off` for `lazy-mode`).
    List {
        /// Words every non-empty command of this role must include in its `choices`.
        required_choices: Vec<String>,
    },
    /// Numeric value within outer bounds `[min, max]`; an alias may narrow the bounds, never widen them.
    Number {
        /// Whether only integer numbers are accepted.
        integer: bool,
        /// Outer lower bound.
        min: f64,
        /// Outer upper bound.
        max: f64,
    },
}

impl AliasRoleTemplate {
    /// The rule as `contract/alias_roles.json` writes it (`type`, and `integer`, `min`, `max` or `requiredChoices` where the type has them).
    /// `GET /api/aliases` hands it to the page, so the page keeps no copy of the rule.
    pub fn json(&self) -> Value {
        match self {
            Self::Boolean => serde_json::json!({"type": "boolean"}),
            Self::Text => serde_json::json!({"type": "text"}),
            Self::List { required_choices } if required_choices.is_empty() => serde_json::json!({"type": "list"}),
            Self::List { required_choices } => serde_json::json!({"type": "list", "requiredChoices": required_choices}),
            Self::Number { integer, min, max } => {
                serde_json::json!({"type": "number", "integer": integer, "min": min, "max": max})
            }
        }
    }
}

/// One row of `contract/alias_roles.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct AliasRoleSpec {
    /// The role enum value.
    pub role: AliasRole,
    /// Key in `contract/ready_aliases.json` that receives this role upon migration or `POST /api/aliases/ready`.
    pub ready: String,
    /// Template and outer bounds required of any holder.
    pub template: AliasRoleTemplate,
}

/// Three-way answer when reading a role's value on an assembly (`AliasRoles::value`), naming absence out loud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoleAnswer {
    /// An alias holds the role and the assembly carries this non-empty value for it.
    Present(String),
    /// An alias holds the role, and the assembly leaves its value unset.
    Unset,
    /// No alias in Caravan currently holds this role.
    NoHolder,
}

/// The compiled-in table `contract/alias_roles.json`.
pub struct AliasRoleTable {
    specs: Vec<AliasRoleSpec>,
}

impl AliasRoleTable {
    /// `contract/alias_roles.json`, embedded at compile time so `rules` performs no file IO.
    pub const SOURCE: &'static str = include_str!("../../../../contract/alias_roles.json");

    /// Parse the compiled-in role table.
    #[allow(clippy::expect_used, reason = "built in at compile time and held equal to AliasRole::ALL by contract tests")]
    pub fn get() -> Self {
        let doc: Value = serde_json::from_str(Self::SOURCE).expect("contract/alias_roles.json is JSON");
        let rows = doc.get("roles").and_then(Value::as_array).expect("contract/alias_roles.json lists roles");
        let specs = rows.iter().map(Self::parse_row).collect();
        Self { specs }
    }

    #[allow(clippy::expect_used, reason = "built in at compile time and held equal to AliasRole::ALL by contract tests")]
    fn parse_row(row: &Value) -> AliasRoleSpec {
        let id = row.get("id").and_then(Value::as_str).expect("role row has id");
        let role = AliasRole::from_id(id).expect("role id in contract/alias_roles.json matches AliasRole");
        let ready = row.get("ready").and_then(Value::as_str).expect("role row has ready key").to_string();
        let tmpl = row.get("template").expect("role row has template");
        let kind = tmpl.get("type").and_then(Value::as_str).expect("role template has type");
        let template = match kind {
            "boolean" => AliasRoleTemplate::Boolean,
            "text" => AliasRoleTemplate::Text,
            "list" => {
                let required_choices = tmpl
                    .get("requiredChoices")
                    .and_then(Value::as_array)
                    .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default(); // absent-ok: list roles without Caravan-written words require no fixed choices
                AliasRoleTemplate::List { required_choices }
            }
            "number" => AliasRoleTemplate::Number {
                integer: tmpl.get("integer").and_then(Value::as_bool).expect("number role says integer"),
                min: tmpl.get("min").and_then(Value::as_f64).expect("number role has min"),
                max: tmpl.get("max").and_then(Value::as_f64).expect("number role has max"),
            },
            other => unreachable!("unknown role template type in contract/alias_roles.json: {other}"),
        };
        AliasRoleSpec { role, ready, template }
    }

    /// All 35 role specifications in table order.
    pub fn specs(&self) -> &[AliasRoleSpec] {
        &self.specs
    }

    /// Specification for a single `role`.
    #[allow(clippy::expect_used, reason = "every AliasRole variant has one entry in contract/alias_roles.json")]
    pub fn spec(&self, role: AliasRole) -> &AliasRoleSpec {
        self.specs.iter().find(|s| s.role == role).expect("every AliasRole has a spec")
    }
}
