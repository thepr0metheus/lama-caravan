// One source for a new cell's defaults, the launch builder and the cell form.
import { AliasRoles } from "./alias-roles.js";

export class NewCellDefaults {
  static OPTIONAL_ON = ["KV_OFFLOAD", "MMAP", "FIT", "CACHE_PROMPT", "ENABLE_SLOTS", "ENABLE_THINKING", "OP_OFFLOAD", "REPACK", "WARMUP", "ENABLE_METRICS"];

  /** No THREADS or THREADS_BATCH: the "1" they held here was the threads of a model wholly on the cards, which is where it lies, and
   *  the place says it now (placement.js LaunchThreads, PLACE_THREADS). Said here, it was a setting under every launch, and won over a
   *  part in RAM's cores at the start (issue #127). */
  static FIXED = { CHAT_TEMPLATE_FILE: "", PARALLEL: "1", BATCH_SIZE: "1024", UBATCH_SIZE: "1024", ENABLE_WEBUI: "1", LLAMA_MODELS_DIR: "" };
  static INHERITED = {
    MODEL_FILE: "", MMPROJ_FILE: "", CTX_SIZE: "", N_GPU_LAYERS: "999", CACHE_TYPE_K: "q8_0", CACHE_TYPE_V: "q8_0",
    ENABLE_FLASH_ATTN: "1", ENABLE_CONT_BATCHING: "", OFFLOAD_MMPROJ: "", ENABLE_JINJA: "1",
  };

  /** The library of a machine whose cell is not told where it lies (`LLAMA_MODELS_DIR` unset): this folder of its home, the scout's own,
   *  not the controller's models tree. The program says it once, MODELS_ROOT of rust/crates/admin/src/domain/runner/mod.rs, and the page
   *  once, here: scripts/check_models_root.py holds the two equal and holds that no other line of the page names the root (issue #214). */
  static MODELS_HOME_FOLDER = "llama-model-cache";
  /** The same folder as a cell of another machine is told it: written into the form's hidden field, and into the config of a cell the
   *  launch builder assembles for a machine that is not this one. */
  static REMOTE_MODELS_DIR = `~/${this.MODELS_HOME_FOLDER}`;
  /** The field of a build that says where its library lies. */
  static LIBRARY = "LLAMA_MODELS_DIR";
  /** The fields of a build as its machine starts it: with the machine's own library where the record names none. */
  static housed(fields) { return fields[this.LIBRARY] ? fields : { ...fields, [this.LIBRARY]: this.REMOTE_MODELS_DIR }; }
  /** A cell not made yet keeps the models it downloads (the owner, 2026-10-13: written once, not at every start). */
  static CACHE_MODELS = true;
  /** The fields a runner's panel holds by itself — the language, the size, the engine its panel marks as its default. A cell saved by the form
   *  carries them (its Save writes every field the form shows, this one included), so the launch builder writes them too; the markup's own
   *  `selected` option and these words are held to each other by scripts/test_js_launch_config.py, since both the form and the builder read them
   *  out of here. An empty field is not a default: the engine decides, and the field says so by being empty. */
  static PANEL = {
    MOONSHINE_MODEL: "en", SEAMLESS_TGT_LANG: "rus",
    TRANSLATE_MODEL: "facebook/nllb-200-distilled-600M", TRANSLATE_SRC_LANG: "eng_Latn", TRANSLATE_TGT_LANG: "rus_Cyrl",
    TTS_ENGINE: "xtts", STRATA_KV: "int8", STRATA_DRAFT_VOCAB: "cyrillic",
  };

  /** What the cell form opens on: a kept build opens on what it saved and nothing else — a field it keeps nothing of stays unsaid, since the
   *  form's Apply writes every field the form shows (#667); a build not made yet, or kept with no config, opens on the defaults. */
  static opening(config = {}, saved = null) {
    return saved && Object.keys(saved).length ? { ...saved } : this.form(config);
  }

  /** Keep the form's established inheritance; optional switches are resolved by CellPlan. */
  static form(config = {}) {
    return { ...Object.fromEntries(Object.entries(this.INHERITED).map(([field, fallback]) => [field, config[field] || fallback])), ...this.FIXED };
  }

  /** Explicit settings for display. An empty value means the engine decides, never a measured zero. */
  static fields(config = {}) {
    return { ...Object.fromEntries(this.OPTIONAL_ON.map((field) => [field, "1"])), ...this.form(config) };
  }

  /** The roles the caravan says a value for in a new build of llama.cpp's config that starts from alias commands (#651 step 5.4c, the
   *  remainder's R2, the coordinator's note 18482): the window, the slots, the KV cache, flash attention, the chat template, the two batches
   *  and the KV cache on the cards. A value goes into the alias that holds the role (machine-build.js `roleDefaults`), never into a flag the
   *  page writes itself: the code sets no flag of an alias (the owner, 2026-12-08). Every other switch of the table above stays the engine's
   *  — the prompt cache, the warmup, thinking —, or is a service field of the line (the slots endpoint, the metrics, the web UI, the layers). */
  static ROLES = [AliasRoles.CONTEXT, AliasRoles.PARALLEL, AliasRoles.KV_CACHE, AliasRoles.FLASH_ATTENTION, AliasRoles.JINJA,
    AliasRoles.BATCH, AliasRoles.UBATCH, AliasRoles.KV_OFFLOAD];

  /** The words `fields(config)` says for each of `ROLES`, read as every reader of the page reads a build of registry row `row`
   *  (AliasRoles.of: the row's `roleFields`): role → word, "" where the table says none — the window, unless the controller's own config
   *  names one. */
  static roleWords(row, config = {}) {
    const said = AliasRoles.of(row, this.fields(config));
    return Object.fromEntries(this.ROLES.map((role) => [role, said.word(role)]));
  }
}
