import { AliasRoles } from "./alias-roles.js";
import { t } from "./i18n.js";
import { KvCache } from "./kv-cache.js";
import { runnerRegistry, usesLlamaConfig } from "./llama-edit.js";
import { cellRunnerId } from "./model-jobs.js";

// What a config is saved as, or why it is not: the rules said before a save asks anything — a command needs its command, a model server its model
// (an engine the shared picker aims at — its package's `shared_picker = "aim"`, vLLM's — takes the model picked, `picked`, into its own model
// field), llama.cpp a pair of cache types it starts with. One reading for the settings' Apply (remote-cells.js) and for a launch built on a machine's
// page (machine-build.js), which is saved as the form would save it.
export class CellConfigCheck {
  /** {config, refused}: `refused` the words, "" when nothing stops it. */
  static of(config, picked = "", roles = config) {
    // Command-path runners (custom/vllm/whisper) carry no MODEL_FILE — their
    // artifact lives in COMMAND/VLLM_MODEL/WHISPER_MODEL respectively.
    const runnerId = (config.RUNNER || "").trim() || cellRunnerId({ CELL_KIND: config.CELL_KIND });
    const isCommandPath = !usesLlamaConfig(runnerId);
    if (runnerId === "custom") return { config, refused: (config.COMMAND || "").trim() ? "" : t("enterCommand") };
    const row = runnerRegistry().find((r) => r.id === runnerId.toLowerCase());
    if (row?.sharedPicker === "aim" && row.modelField) {
      // A model picked in the list names its place among the controller's models, on any machine: only with nothing picked is there nothing to serve.
      const field = row.modelField;
      if (String(config[field] || "").trim()) return { config, refused: "" };
      const model = String(picked || "").trim();
      return model ? { config: { ...config, [field]: model }, refused: "" } : { config, refused: t("selectModel") };
    }
    if (!isCommandPath && !(config.MODEL_FILE || "").trim()) return { config, refused: t("selectModel") };
    // A pair llama.cpp does not start with is said now, with the way out — not after the cell
    // has crashed four times and given up (the fields of the llama form mean nothing to the others).
    // The draft's V cache is held to the same rule (issue #202), and its refusal names the draft's
    // cache: the way out is that cache's to take, not the model's own V cache. The build is read by
    // role (#650 step 3): the fields its row names for each role, or the role words laid on it — `roles`, the config with the role words of
    // the values the form holds laid over it (CellForm.rolesOf, #651 step 5); the config itself for a build read from its fields.
    const said = AliasRoles.of(row, roles);
    const kv = isCommandPath ? "" : KvCache.refusedType(said);
    const kvRole = isCommandPath ? "" : KvCache.refusedRole(said);
    const kvRefusal = kvRole === AliasRoles.DRAFT_KV_CACHE ? t("kvDraftCacheNeedsFlash", { type: kv }) : t("kvCacheNeedsFlash", { type: kv });
    return { config, refused: kv ? kvRefusal : "" };
  }
}
