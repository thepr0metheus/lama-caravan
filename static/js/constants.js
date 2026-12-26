import { NewCellDefaults } from "./cell-defaults.js";
// Launch-form field definitions (shared by the config form and edit modals).
// No PORT among them: a cell's port is leased by its scout at each start (Papyrus caravan-scout-port-lease), so no form shows
// one, and a config the form makes carries none. No HOST either: a cell listens on its machine's loopback, the caravan's word
// (step 7 of the same plan, 2026-11-08).
// The memory ceiling of a build, GiB: kept by a build of every engine (the controller reads it from any), shown by field-slots.js. The two lists
// below name it as a literal, as scripts/check_field_homes.py reads them; test_js_form.py holds that the three agree.
export const MEMORY_CEILING_FIELD = "MEMORY_CEILING_GB";
// The file of the chat template a build names, on the disk of its machine.
export const CHAT_TEMPLATE_FIELD = "CHAT_TEMPLATE_FILE";
export const numericFields = [
  "CTX_SIZE", "THREADS", "THREADS_BATCH", "PLACE_THREADS", "BATCH_SIZE",
  "UBATCH_SIZE", "PARALLEL", "N_GPU_LAYERS", "CACHE_TYPE_K", "CACHE_TYPE_V",
  "N_PREDICT", "KEEP", "CPU_RANGE", "POLL", "ROPE_SCALING", "ROPE_SCALE",
  "ROPE_FREQ_BASE", "ROPE_FREQ_SCALE", "NUMA", "DEVICE", "SPLIT_MODE",
  "TENSOR_SPLIT", "MAIN_GPU", "FIT_TARGET", "FIT_CTX", "ALIAS", "API_PREFIX",
  "TIMEOUT", "THREADS_HTTP", "CACHE_REUSE", "CACHE_RAM", "SLEEP_IDLE_SECONDS",
  "API_KEY", "SSL_CERT_FILE", "SSL_KEY_FILE",
  "IMAGE_MIN_TOKENS",
  "IMAGE_MAX_TOKENS", "REASONING", "REASONING_FORMAT", "REASONING_BUDGET",
  "TEMPERATURE", "TOP_K", "TOP_P", "MIN_P",
  "CHAT_TEMPLATE", "CHAT_TEMPLATE_FILE", "CHAT_TEMPLATE_KWARGS",
  "SPEC_TYPE", "SPEC_DRAFT_MODEL_FILE",
  "SPEC_DRAFT_N_GPU_LAYERS", "SPEC_DRAFT_N_MAX", "SPEC_DRAFT_N_MIN",
  "SPEC_DRAFT_CACHE_TYPE_K", "SPEC_DRAFT_CACHE_TYPE_V", "SPEC_DRAFT_P_MIN",
  "POOLING", "EMBD_NORMALIZE",
  "LOAD_MODE", "LAZY_MODE", "N_CPU_MOE", "MOE_CACHE_MIB", "MOE_CACHE_CPU_SHARE", "MTMD_BATCH_MAX_TOKENS", "CTX_CHECKPOINTS",
  "LOG_VERBOSITY", "CORS_ORIGINS", "TOOLS_RUNTIME", "API_KEY_FILE",
  "CHECKPOINT_MIN_STEP", "SLOT_PROMPT_SIMILARITY", "SLOT_SAVE_PATH",
  "SSE_PING_INTERVAL", "PRIO", "YARN_ORIG_CTX", "YARN_EXT_FACTOR",
  "YARN_ATTN_FACTOR", "YARN_BETA_FAST", "YARN_BETA_SLOW",
  "SPEC_DRAFT_P_SPLIT", "CORS_METHODS", "CORS_HEADERS",
  "EXTRA_ARGS",
  "MEMORY_CEILING_GB"
];
export const toggleFields = [
  "ENABLE_JINJA", "ENABLE_THINKING", "ENABLE_FLASH_ATTN", "ENABLE_MLOCK", "ENABLE_METRICS",
  "ENABLE_CONT_BATCHING", "ENABLE_WEBUI", "OFFLOAD_MMPROJ", "CPU_STRICT",
  "KV_OFFLOAD", "MMAP", "FIT", "CACHE_PROMPT", "ENABLE_PROPS", "ENABLE_SLOTS",
  "SKIP_CHAT_PARSING", "ENABLE_TOOLS", "ENABLE_AGENT", "ENABLE_MCP_PROXY",
  "ENABLE_EMBEDDINGS",
  "CONTEXT_SHIFT", "KV_UNIFIED", "REASONING_PRESERVE", "CACHE_IDLE_SLOTS", "MMPROJ_AUTO",
  "SWA_FULL", "ENABLE_RERANK", "CORS_CREDENTIALS",
  "CPU_MOE", "CPU_MOE_DRAFT", "OP_OFFLOAD", "REPACK", "WARMUP", "CHECK_TENSORS"
];
export const advancedGroups = [
  { titleKey: "grpEndpoint", fields: ["ALIAS", "API_PREFIX"] },
  { titleKey: "grpRuntime", fields: ["CTX_SIZE", "N_GPU_LAYERS", "PARALLEL", "ENABLE_JINJA", "ENABLE_WEBUI"] },
  { titleKey: "grpBatching", fields: ["THREADS", "THREADS_BATCH", "BATCH_SIZE", "UBATCH_SIZE", "ENABLE_CONT_BATCHING", "ENABLE_FLASH_ATTN"] },
  { titleKey: "grpThroughput", fields: ["THREADS_HTTP", "TIMEOUT", "SLEEP_IDLE_SECONDS", "SSE_PING_INTERVAL"] },
  { titleKey: "grpCpu", fields: ["CPU_RANGE", "CPU_STRICT", "POLL", "NUMA", "PRIO"] },
  { titleKey: "advancedSpeculative", fields: ["SPEC_TYPE", "SPEC_DRAFT_N_GPU_LAYERS", "SPEC_DRAFT_N_MAX", "SPEC_DRAFT_N_MIN", "SPEC_DRAFT_P_MIN", "SPEC_DRAFT_P_SPLIT", "SPEC_DRAFT_CACHE_TYPE_K", "SPEC_DRAFT_CACHE_TYPE_V", "CPU_MOE_DRAFT"] },
  { titleKey: "grpScope", fields: ["MEMORY_CEILING_GB"] },
  { titleKey: "grpKvCache", fields: ["CACHE_TYPE_K", "CACHE_TYPE_V", "KV_OFFLOAD", "KV_UNIFIED", "CTX_CHECKPOINTS", "CHECKPOINT_MIN_STEP", "SWA_FULL"] },
  { titleKey: "advancedCache", fields: ["CACHE_PROMPT", "CACHE_REUSE", "CACHE_RAM", "CACHE_IDLE_SLOTS", "SLOT_PROMPT_SIMILARITY", "SLOT_SAVE_PATH"] },
  { titleKey: "advancedLoading", fields: ["LOAD_MODE", "LAZY_MODE", "MMAP", "ENABLE_MLOCK", "REPACK", "WARMUP", "CHECK_TENSORS"] },
  { titleKey: "grpDevices", fields: ["DEVICE", "MAIN_GPU", "SPLIT_MODE", "TENSOR_SPLIT", "N_CPU_MOE", "CPU_MOE", "MOE_CACHE_MIB", "MOE_CACHE_CPU_SHARE", "OP_OFFLOAD"] },
  { titleKey: "grpAutofit", fields: ["FIT", "FIT_TARGET", "FIT_CTX"] },
  { titleKey: "advancedRope", fields: ["ROPE_SCALING", "ROPE_SCALE", "ROPE_FREQ_BASE", "ROPE_FREQ_SCALE", "YARN_ORIG_CTX", "YARN_EXT_FACTOR", "YARN_ATTN_FACTOR", "YARN_BETA_FAST", "YARN_BETA_SLOW"] },
  { titleKey: "grpGeneration", fields: ["N_PREDICT", "KEEP", "CONTEXT_SHIFT"] },
  { titleKey: "grpChatTemplate", fields: ["CHAT_TEMPLATE", "CHAT_TEMPLATE_KWARGS", "SKIP_CHAT_PARSING"] },
  // Sampling DEFAULTS. A request that sends its own temperature still wins —
  // these decide what happens for the callers that send none, which is where
  // llama.cpp's 0.80 quietly replaces whatever the model was tuned for.
  { titleKey: "grpSampling", fields: ["TEMPERATURE", "TOP_K", "TOP_P", "MIN_P"] },
  { titleKey: "advancedReasoning", fields: ["ENABLE_THINKING", "REASONING", "REASONING_FORMAT", "REASONING_BUDGET", "REASONING_PRESERVE"] },
  { titleKey: "advancedVision", fields: ["IMAGE_MIN_TOKENS", "IMAGE_MAX_TOKENS", "MTMD_BATCH_MAX_TOKENS", "MMPROJ_AUTO"] },
  { titleKey: "advancedEmbeddings", fields: ["ENABLE_EMBEDDINGS", "ENABLE_RERANK", "POOLING", "EMBD_NORMALIZE"] },
  { titleKey: "advancedNetwork", fields: ["API_KEY", "API_KEY_FILE", "SSL_CERT_FILE", "SSL_KEY_FILE"] },
  { titleKey: "advancedCors", fields: ["CORS_ORIGINS", "CORS_METHODS", "CORS_HEADERS", "CORS_CREDENTIALS"] },
  { titleKey: "advancedTools", fields: ["ENABLE_TOOLS", "ENABLE_AGENT", "ENABLE_MCP_PROXY", "TOOLS_RUNTIME"] },
  { titleKey: "grpDiagnostics", fields: ["ENABLE_METRICS", "ENABLE_PROPS", "ENABLE_SLOTS", "LOG_VERBOSITY"] },
];

export const advancedTabDefs = [
  { key: "tabBasics", groups: ["grpEndpoint", "grpRuntime"] },
  { key: "tabPerformance", groups: ["grpBatching", "grpThroughput", "grpCpu"] },
  { key: "tabSpeculation", groups: ["advancedSpeculative"] },
  { key: "tabMemory", groups: ["grpScope", "grpKvCache", "advancedCache", "advancedLoading"] },
  { key: "tabPlacement", groups: ["grpDevices", "grpAutofit"] },
  { key: "tabContext", groups: ["advancedRope", "grpGeneration"] },
  { key: "tabChat", groups: ["grpChatTemplate", "grpSampling", "advancedReasoning"] },
  { key: "tabVision", groups: ["advancedVision"] },
  { key: "tabEmbeddings", groups: ["advancedEmbeddings"] },
  { key: "tabAccess", groups: ["advancedNetwork", "advancedCors"] },
  { key: "tabToolsService", groups: ["advancedTools", "grpDiagnostics"] },
];
// EXTRA_ARGS (manual raw-flags escape hatch) is rendered separately on the
// default Params tab for visibility — see renderFields().
// Toggles that stay UNSTATED until the operator touches them: the binary
// already has a default, and writing our own would turn a default into a
// decision nobody made. ENABLE_METRICS is the one whose default is the
// caravan's: the binary keeps no metrics, and the builder starts a cell with
// them unless its box says off (config_builder.py) — the caravan reads speed,
// queue and context use there. Its box came from the controller's own config,
// empty since the move to the NAS, and every cell made since started without.
// The five of #667 are unstated too: a build that keeps nothing of jinja, flash attention, continuous batching, the web UI or the projector's
// offload shows them off and writes nothing, rather than «0» — «0» is a choice (--flash-attn off, --no-jinja), no word is the engine's.
export const optionalToggleFields = ["CPU_STRICT", "KV_OFFLOAD", "MMAP", "FIT", "CACHE_PROMPT", "ENABLE_PROPS", "ENABLE_SLOTS", "SKIP_CHAT_PARSING", "ENABLE_THINKING", "OP_OFFLOAD", "REPACK", "WARMUP", "ENABLE_METRICS",
  "ENABLE_JINJA", "ENABLE_FLASH_ATTN", "ENABLE_CONT_BATCHING", "ENABLE_WEBUI", "OFFLOAD_MMPROJ"];
export const defaultOnOptionalToggles = NewCellDefaults.OPTIONAL_ON;
// Fields whose words are a secret: the form draws them by dots (an input of type password), and so does a copy of one among the
// Favorites. The key still comes to the page in the build's config — the form saves it back — but no screen shows it in plain text;
// ShownLine masks it in command previews, including the expanded words of an engine ID (#650, #772).
export const secretFields = ["API_KEY"];
// Closed value sets rendered as a <datalist> beside the plain input: they stay
// free text (an unknown future value must remain typeable) while every legal
// value is discoverable. SPEC_TYPE is the field the whole speculative-decoding
// story hangs on, and six of its eleven values were unnameable from the UI.
export const fieldChoices = {
  SPEC_TYPE: ["none", "draft-simple", "draft-eagle3", "draft-mtp", "draft-dflash",
    "draft-dspark", "ngram-simple", "ngram-map-k", "ngram-map-k4v", "ngram-mod", "ngram-cache"],
  LOAD_MODE: ["none", "mmap", "mlock", "mmap+mlock", "dio"],
  // The three words of --lazy-mode (#503), the engine's own; the dictionary's carrier holds the same three.
  LAZY_MODE: ["on", "auto", "off"],
  // The four ways a model is divided between cards. SplitMode (split-mode.js)
  // reads this list — the values live here with every other field's value set,
  // what they MEAN lives there.
  SPLIT_MODE: ["none", "layer", "row", "tensor"],
  N_GPU_LAYERS: ["auto", "all", "0"],
  // The five levels --prio names, spelled the way llama-server prints them.
  PRIO: ["-1", "0", "1", "2", "3"],
};

export const modelFields = ["LLAMA_MODELS_DIR", "MODEL_FILE", "MMPROJ_FILE", CHAT_TEMPLATE_FIELD];
// The fields of the runner panels, keyed by the field's own id (the ids exist for every runner, hidden panel included): vLLM's sizes, the
// voice runners' languages, Strata's and GR00T's and a voice clone's own. One list for the form that fills them, the config that keeps them
// (cell-config.js), and the cell's values read back by the editor (llama-edit.js applyConfigToForm) — it was written out twice there and
// both copies forgot a panel the day it arrived.
export const runnerPanelFields = [
  "VLLM_MODEL", "MAX_MODEL_LEN", "GPU_MEMORY_UTILIZATION", "QUANTIZATION", "DTYPE", "TENSOR_PARALLEL",
  "MAX_NUM_SEQS", "KV_CACHE_DTYPE", "BASALT_VISION", "BASALT_RESIDENT_GIB", "REASONING_PARSER", "CPU_OFFLOAD_GB", "WHISPER_MODEL", "MOONSHINE_MODEL", "SEAMLESS_TGT_LANG",
  "TRANSLATE_MODEL", "TRANSLATE_SRC_LANG", "TRANSLATE_TGT_LANG",
  "STRATA_CONTEXT", "STRATA_KV", "STRATA_DRAFT_VOCAB", "STRATA_VRAM_RESERVE_MIB", "STRATA_ENGRAM_FILE", "STRATA_META_FILE",
  "STRATA_DEVICES",
  "GR00T_BACKBONE", "GR00T_EMBODIMENT", "GR00T_DENOISING_STEPS", "TTS_ENGINE",
];
export const memoryEstimateFields = ["CTX_SIZE", "CACHE_TYPE_K", "CACHE_TYPE_V", "BATCH_SIZE", "UBATCH_SIZE"];
export const dirtyOptionalToggles = new Set();
