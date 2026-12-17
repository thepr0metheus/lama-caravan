//! Historical llama.cpp field bindings frozen at 0bc5ae06277ee5a897f83858a6cf6088a83a2027 on 2026-12-14.
use super::{AliasRole, Map, RoleWords, Value};

/// The fields llama.cpp's builder keeps each role in (`LlamaArgs`): where a build on fields of a llama.cpp fork says a role its
/// package names no field for, as the rules read it before the roles. B11 takes it away with the fields.
pub struct LlamaRoleFields;

impl LlamaRoleFields {
    /// llama.cpp's field of the role `expert-layers-in-ram`: how many expert layers stay in the machine's memory.
    pub const EXPERT_LAYERS: &'static str = "N_CPU_MOE";
    /// llama.cpp's field of the role `all-experts-in-ram`: its switch of every expert into the machine's memory.
    pub const EXPERT_SWITCH: &'static str = "CPU_MOE";
    /// llama.cpp's field of the role `primary-gpu`: its main card.
    pub const MAIN_GPU: &'static str = "MAIN_GPU";

    /// The fields of `role`; none for a role llama.cpp keeps in no field.
    pub const fn of(role: AliasRole) -> &'static [&'static str] {
        match role {
            AliasRole::Context => &["CTX_SIZE"],
            AliasRole::Parallel => &["PARALLEL"],
            AliasRole::Jinja => &["ENABLE_JINJA"],
            AliasRole::KvCache => &["CACHE_TYPE_K", "CACHE_TYPE_V"],
            AliasRole::ExpertLayersInRam => &[Self::EXPERT_LAYERS],
            AliasRole::AllExpertsInRam => &[Self::EXPERT_SWITCH],
            AliasRole::LazyMode => &["LAZY_MODE"],
            AliasRole::CacheRam => &["CACHE_RAM"],
            AliasRole::Batch => &["BATCH_SIZE"],
            AliasRole::Ubatch => &["UBATCH_SIZE"],
            AliasRole::SwaFull => &["SWA_FULL"],
            AliasRole::UnifiedCache => &["KV_UNIFIED"],
            AliasRole::FlashAttention => &["ENABLE_FLASH_ATTN"],
            AliasRole::LoadMode => &["LOAD_MODE"],
            AliasRole::DraftType => &["SPEC_TYPE"],
            AliasRole::DraftLayers => &["SPEC_DRAFT_N_GPU_LAYERS"],
            AliasRole::DraftExpertsInRam => &["CPU_MOE_DRAFT"],
            AliasRole::DraftKvCache => &["SPEC_DRAFT_CACHE_TYPE_K", "SPEC_DRAFT_CACHE_TYPE_V"],
            AliasRole::PrimaryGpu => &[Self::MAIN_GPU],
            AliasRole::GpuSplitMode => &["SPLIT_MODE"],
            AliasRole::GpuSplitProportions => &["TENSOR_SPLIT"],
            AliasRole::KvOffload => &["KV_OFFLOAD"],
            AliasRole::Threads => &["THREADS"],
            AliasRole::BatchThreads => &["THREADS_BATCH"],
            AliasRole::EmbeddingMode => &["ENABLE_EMBEDDINGS"],
            AliasRole::DraftDevice
            | AliasRole::GpuMemory
            | AliasRole::CpuOffload
            | AliasRole::TensorParallel
            | AliasRole::VramReserve
            | AliasRole::ExpertsInRamGib
            | AliasRole::TrustModelCode
            | AliasRole::Loop
            | AliasRole::DraftLanguage
            | AliasRole::TargetLanguage => &[],
        }
    }

    /// A build of llama.cpp's line as the rules weigh it, where no engine's row is at hand: its words laid on it, a build on values;
    /// else every role by its llama.cpp field. The cases of `contract/llama_memory.json` are builds of both kinds (#651 step 5).
    pub fn words(config: &Map<String, Value>) -> RoleWords {
        RoleWords::laid(config).unwrap_or_else(|| RoleWords::of_fields(config, |role| Self::of(role).to_vec()))
    }
}
