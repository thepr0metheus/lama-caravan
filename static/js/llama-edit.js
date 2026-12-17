import { CaravanIcon } from "./caravan-icons.js";
// The cell editor (tr-): runner tabs, command presets, the command preview, the confirm modal.
import { AliasRoles } from "./alias-roles.js";
import { BuildLineSources } from "./build-values.js";
import { EngineWords } from "./engine-words.js";
import { EngineMark } from "./engine-mark.js";
import { settleAppConfirm } from "./dialogs.js";
import {
  _cmdBaselineTokens,
  controllerCommandOf,
  effectiveModelsDir,
  formatCmdline,
  renderCommandPreview,
} from "./command-preview.js";
import { dirtyOptionalToggles, modelFields, numericFields, optionalToggleFields, toggleFields } from "./constants.js";
import { NewCellDefaults } from "./cell-defaults.js";
import { CellConfig, Qwen4Build } from "./cell-config.js";
import { CellDraft, CellFields } from "./cell-plan.js";
import {
  maybeAutofillModelHelpersPfx,
  mcUpdateTrigger,
  modelWindowFor,
  readConfigForm,
  renderModelInsight,
  renderModelSelects,
  syncAllToggleLabels,
  syncToggleLabel,
  toggleChecked,
} from "./form.js";
import { fieldHelp, lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { ModelTable } from "./library-path.js";
import { ModelCode } from "./model-code.js";
import { cellRunnerId, stOwnerIn } from "./model-jobs.js";
import { RunnerOffer } from "./runner-offer.js";
import { currentComputeMode, refreshAsidePanels, refreshComputeTarget } from "./memory.js";
import { CardPin } from "./placement.js";
import { formCell, formMachine, formOnControllerMachine, topologyHost } from "./remote-cells.js";
import { TrialGate } from "./engine-trial-gate.js";
import { state, topology, ui } from "./state.js";
import { $, api, escapeHtml } from "./utils.js";
import { PackageFields } from "./package-fields.js";
// Runner tabs (labels + trade-off tooltips + the benefits line) and the
// command-aside preview are rebuilt purely from state/t() — safe to re-render
// on language switch while the cell editor is open. Form inputs live outside
// these subtrees, so no edits are lost.
window.addEventListener("caravan:langchange", () => {
  // The refusal «Command (on client)» says, in the new language (the review's finding 9б on !1149): its words alone, shown or not.
  ClientCommand.redraw("tr-");
  const node = _cellEditorRoot("tr-");
  // Re-render only while the editor is shown: in its home it waits hidden, and what it shows is redrawn when it next opens.
  if (!node || node.closest("[hidden]")) return;
  renderRunnerTabs("tr-");
  PackageFields.at("tr-")?.draw();
  refreshComputeTarget("tr-");
  renderCellPreviews("tr-");
});
export const _editCmdSeq = {};
// pfx → the saved config (SavedCommand.configKey) that the form's «Command (on client)» panel and its diff baseline were last drawn from; "" while
// they were drawn from none (a cell not made yet). Written at every open and every follow of the board, so no cell leaves its key to the next.
export const _editCmdKey = {};

// Fill a form's "current command" panel (<pfx>currentCmdline) and set the diff
// baseline for its New-Command preview, then (re)render the preview. The baseline
// is the form's CURRENT command, so editing a field highlights only what actually
// changed. Modes:
//   • "cell" — a configured cell: build its command from the form's initial
//     config via the canonical builder, so an unedited form shows "no changes"
//     and edits highlight precisely;
//   • "new"  — a freshly reserved / brand-new server: no prior command, every flag
//     reads as added.
// (A third, "main" — the controller's own running service — went with the
// controller's own cells in step 6.9.)
// This is the OPEN of the form. What the cell saved changes after it — «Apply» — and then the panel and the baseline are
// drawn again from the board's row of the cell (SavedCommand.drawClient, issue #388); they were drawn once, here, and kept the
// command the cell had when the form opened.
// Show a command line (or the localized "no command" placeholder) in the
// <pfx>currentCmdline panel. Stamps data-i18n on the placeholder so an open
// editor re-translates it on language switch; real cmdlines clear the marker.
function _showCurrentCmdline(cur, tokens) {
  if (!cur) return;
  if (tokens.length) {
    delete cur.dataset.i18n;
    cur.textContent = formatCmdline(tokens.join(" "));
  } else {
    cur.dataset.i18n = "noRunningCommand";
    cur.textContent = t("noRunningCommand");
  }
}

/**
 * The controller's own command for a saved config, as «Command (on client)» and the baseline of «New command (on client)» take it: the one
 * reader of it, for the open of the form and for the board's follow. Three answers, each its own (the review's finding 9б on !1149): the command's
 * words (`tokens`, [] for a command of none); the controller's refusal (`refusal`, its whole answer), which the panel says by its key in the
 * reader's language while the command shown before and its baseline go; and no answer at all (both null: lost on its way — no command and no
 * refusal), which draws nothing. `build`: the engine ID and the values the saved build keeps (SavedCommand.build, #651 step 5) — a build on
 * values starts from its values, not from its fields.
 */
export class ClientCommand {
  /** pfx → the refusal the form's panel says now, said again in a new language (`redraw`); none while it says a command. */
  static #shown = {};

  static async asked(config, build = {}) {
    const reply = await controllerCommandOf(config, undefined, build);
    if (reply?.ok === false) return new ClientCommand({ refusal: reply });
    return new ClientCommand({ tokens: Array.isArray(reply?.tokens) ? reply.tokens : null });
  }

  constructor({ tokens = null, refusal = null } = {}) {
    Object.assign(this, { tokens, refusal });
  }

  /** Whether the controller answered: with a command, or with its refusal. */
  get answered() {
    return Boolean(this.refusal) || Array.isArray(this.tokens);
  }

  /** The panel and the baseline of form `pfx`, drawn from the answer: the command and its words; the refusal in the reader's words, with no
   *  baseline — the command shown before is gone. No answer draws nothing: the caller keeps or blanks what it holds. */
  draw(pfx) {
    const cur = $(pfx + "currentCmdline");
    if (this.refusal) {
      ClientCommand.#shown[pfx] = this.refusal;
      _cmdBaselineTokens[pfx] = [];
      ClientCommand.#say(cur, this.refusal);
    } else if (Array.isArray(this.tokens)) {
      ClientCommand.forget(pfx);
      _cmdBaselineTokens[pfx] = this.tokens;
      _showCurrentCmdline(cur, this.tokens);
    }
  }

  /** The refusal form `pfx` says, said again: after a change of the language. */
  static redraw(pfx) {
    const refusal = ClientCommand.#shown[pfx];
    if (refusal) ClientCommand.#say($(pfx + "currentCmdline"), refusal);
  }

  /** Form `pfx` says no refusal any more: it opens anew. */
  static forget(pfx) {
    delete ClientCommand.#shown[pfx];
  }

  /** The panel says the refusal by the one rule of the line's blocks (BuildLineSources.refusalWords); no key of the page's own placeholder stays on
   *  it, or a change of language would write «no running command» over it. */
  static #say(cur, refusal) {
    if (!cur) return;
    delete cur.dataset.i18n;
    cur.textContent = BuildLineSources.refusalWords(refusal);
  }
}

export async function setEditCurrentCommand(pfx, mode) {
  const cur = $(pfx + "currentCmdline");
  const seq = (_editCmdSeq[pfx] = (_editCmdSeq[pfx] || 0) + 1);
  if (mode === "new") {
    _editCmdKey[pfx] = "";
    _cmdBaselineTokens[pfx] = [];
    ClientCommand.forget(pfx);
    _showCurrentCmdline(cur, []);
    renderCommandPreview(pfx);
    return;
  }
  // mode === "cell": fetch the canonical command for the form's initial config.
  const initialConfig = readConfigForm(pfx);
  const saved = new SavedCommand(pfx);
  _editCmdKey[pfx] = saved.configKey;
  _cmdBaselineTokens[pfx] = [];
  ClientCommand.forget(pfx);
  if (cur) cur.textContent = "";
  renderCommandPreview(pfx);
  const answer = await ClientCommand.asked(initialConfig, saved.build);
  if (seq !== _editCmdSeq[pfx]) return;  // a newer open() superseded us
  // No answer: leave an empty baseline — preview still renders, just without a diff. A refusal is said in the panel, with no baseline.
  answer.draw(pfx);
  renderCommandPreview(pfx);
}

/**
 * A field of a runner panel as the cell form opens on a cell: the cell's own value, or — where its config does not name
 * the field — the field's own default as the page draws it, never what the cell opened before left in it. The loader
 * passed over a field the config did not name, and a new cell (whose config names no panel field) opened on the last
 * cell's GR00T backbone, Strata KV cache and Seamless language: the next Apply saved them as the new cell's.
 *
 * The default is the markup's, so each lives in one place (static/index.html): the option marked selected —
 * moonshine's en, the voice-clone engine's xtts, Strata's int8 — a box as drawn, an input's value attribute,
 * which none has: its placeholder shows the launcher's own default.
 */
export class PanelField {
  /** The words a box reads as ticked — the config's own reading (cell-config.js `CellConfig.TICKED`), so a box cannot open ticked by one
   *  rule and be saved as unticked by another. */
  static TICKED = CellConfig.TICKED;

  constructor(el) {
    this.el = el;
  }

  /** The field as the cell saved it, or its default when the cell's config does not name it. */
  load(config, key) {
    if (!(key in config)) {
      this.restore(key);
      return;
    }
    if (this.el.type === "checkbox") this.el.checked = PanelField.TICKED.has(String(config[key] ?? "").trim().toLowerCase());
    else this.el.value = config[key] ?? "";
  }

  /** The field's own default: the words a new cell's defaults keep for it (cell-defaults.js `NewCellDefaults.PANEL`, the same words the
   *  launch builder writes beside a runner's panel), or, where they name nothing, the markup's own: a box as drawn, the option marked
   *  selected (else the first), an input's value attribute. */
  restore(key = "") {
    const el = this.el;
    const words = NewCellDefaults.PANEL[key];
    if (el.type === "checkbox") el.checked = !!el.defaultChecked;
    else if (el.tagName === "SELECT") el.value = words ?? ([...el.options].find((o) => o.defaultSelected) || el.options[0])?.value ?? "";
    else el.value = words ?? el.defaultValue ?? "";
  }
}

export function applyConfigToForm(config, pfx = "") {
  const row = runnerRegistry().find((entry) => entry.id === String(config.RUNNER ?? "").trim().toLowerCase());
  const pickedField = CellConfig.packageStart(row) && PackageFields.pickedField(row);
  modelFields.forEach((field) => {
    const el = $(pfx + field);
    if (!el) return;
    // A value the list does not offer yet (a checkpoint not offered on this machine): a select would take it as nothing at all, and the
    // field would read as empty. It stays what the config says; the pickers mark it (drawModelPickers, `missing`).
    const wanted = config[field === "MODEL_FILE" && pickedField ? pickedField : field] || "";
    if (el.tagName === "SELECT" && wanted && el.options && ![...el.options].some((one) => one.value === wanted)) {
      const kept = document.createElement("option");
      kept.value = wanted;
      kept.textContent = wanted;
      el.appendChild(kept);
    }
    el.value = wanted;
    // Refresh the searchable-combobox label; setting .value alone leaves the
    // trigger showing whatever renderModelSelects computed (often the stale
    // state.config model), even though the value/command preview are correct.
    if (el.tagName === "SELECT") mcUpdateTrigger(el);
  });
  numericFields.forEach((field) => {
    const el = $(pfx + field);
    if (el) el.value = config[field] ?? "";
  });
  toggleFields.forEach((field) => {
    const el = $(pfx + field);
    if (el) el.checked = toggleChecked(field, config);
  });
  // An optional toggle reads back as stated only while it is marked so (readConfigForm), and the marks were left from
  // whatever the page touched last: a cell saved with KV_OFFLOAD "0" lost it at its next Apply from a page just loaded,
  // and a toggle touched for one cell came stated into the next one opened. The config filling the form says which it states.
  optionalToggleFields.forEach((field) => {
    if (String(config[field] ?? "").trim() !== "") dirtyOptionalToggles.add(field);
    else dirtyOptionalToggles.delete(field);
  });
  syncAllToggleLabels(pfx);
  // The speculation switch says whether the start speculates, by the builder's rule (cell-plan.js CellDraft): a draft file named
  // with no type IS loaded, by the file's own type — the switch read the type alone and showed such a cell off (2026-11-07). A build on
  // values by the words of its values, by its runner's row (CellFields.byRoles, #651 step 5).
  const specEnabledEl = $(pfx + "SPEC_ENABLED");
  if (specEnabledEl) {
    const row = runnerRegistry().find((r) => r.id === cellRunnerId(config)) || null;
    specEnabledEl.checked = CellDraft.start(CellFields.ofConfig(config, {}, row)).spec !== null;
    syncToggleLabel(specEnabledEl);
  }
  renderModelInsight(pfx);
  renderCommandPreview(pfx);
  // Generic command cell fields + llama/command visibility.
  const ckEl = $(pfx + "CELL_KIND");
  if (ckEl) ckEl.value = config.CELL_KIND || "";
  const runEl = $(pfx + "RUNNER");
  if (runEl) runEl.value = config.RUNNER || "";
  const cmdEl = $(pfx + "COMMAND");
  if (cmdEl) cmdEl.value = config.COMMAND || "";
  const hpEl = $(pfx + "HEALTH_PATH");
  if (hpEl) hpEl.value = config.HEALTH_PATH || "";
  // The model's name at the machine's entry (1.3.507): the cell's own, never another's left over.
  const mnEl = $(pfx + "MODEL_NAME");
  if (mnEl) mnEl.value = config.MODEL_NAME || "";
  // Basalt's image input on a build on fields keeps the word the build says and offers no other (#651 step 5.4c): the words a build may
  // choose are its alias's on its engine ID, in the form's values once the build stands on them. The page reads no meaning of the
  // dictionary for them; PanelField below puts the build's word in.
  const basaltVision = $(pfx + "BASALT_VISION");
  if (basaltVision) {
    const word = String(config.BASALT_VISION ?? "");
    basaltVision.innerHTML = `<option value="" data-i18n="cwDefault">${escapeHtml(t("cwDefault"))}</option>`
      + (word.trim() ? `<option value="${escapeHtml(word)}">${escapeHtml(word)}</option>` : "");
  }
  // Every field inside a runner panel, keyed by the field's own id: the cell's value, or the field's own default when
  // its config does not name it (PanelField) — TRUST_REMOTE_CODE's box, whisper's size and moonshine's language among
  // them. This was a hand-written list and it went stale exactly as such lists do: the seamless and translate panels
  // were never added, so a cell saved with SEAMLESS_TGT_LANG=eng opened showing the select's default "rus" — the form
  // presenting its own default as the cell's setting, and Apply silently retargeting the cell. A new panel is now
  // populated by existing.
  ["commandFields", "vllmFields", "envFields", "whisperFields", "moonshineFields",
   "seamlessFields", "translateFields", "strataFields", "basaltFields", "gr00tFields", "voiceCloneFields", "pageFields"].forEach((panel) => {
    $(pfx + panel)?.querySelectorAll("input, select, textarea").forEach((el) => {
      const key = String(el.id || "").slice(pfx.length);
      if (key) new PanelField(el).load(config, key);
    });
  });
  // A voice-clone cell's engine as the launcher reads it: in its own case, and the launcher's default for an engine it
  // does not know — a list matches its options exactly, and an engine saved as "F5" would open on none.
  const ttsEl = $(pfx + "TTS_ENGINE");
  if (ttsEl) ttsEl.value = voiceCloneEngine(config.TTS_ENGINE);
  // The page's address as the cell saved it, without the spaces around it: the card links the trimmed address.
  const pageEl = $(pfx + "PAGE_URL");
  if (pageEl) pageEl.value = String(config.PAGE_URL ?? "").trim();
  // A cell whose runner keeps its model in a field of its own (CellConfig.ownModelField: vLLM's checkpoint, whisper's size, NLLB's
  // repository, Moonshine's language) clears MODEL_FILE on save, and merging with the global config would leak the main service's model
  // into the picker. So the picker ALWAYS shows what that field names, by the runner's registry row (CellConfig.pickerModel: a folder of
  // its table of models, a checkpoint of the library) or nothing — never the leak. Issue #440: the rule was a list of runners' ids, and
  // it read vLLM's field by its name.
  if (CellConfig.ownModelField(row)) {
    const mEl = $(pfx + "MODEL_FILE");
    if (mEl) {
      mEl.value = CellConfig.pickerModel(row, config, state.artifacts, state.paths?.modelsDir);
      if (mEl.tagName === "SELECT") mcUpdateTrigger(mEl);
    }
  }
  const envEl = $(pfx + "ENV");
  if (envEl) envEl.value = config.ENV || "";
  const devSel = $(pfx + "CELL_DEVICE");
  if (devSel) devSel.value = _envDeviceState(config.ENV || "", config.COMMAND || "");
  syncCmdExtras(pfx);
  const wdEl = $(pfx + "WORKDIR");
  if (wdEl) wdEl.value = config.WORKDIR || "";
  applyCellKindUI(pfx, config);
}

export function suggestedSnapshotName(pfx = "") {
  const modelFile = ($(pfx + "MODEL_FILE")?.value) || (state && state.config && state.config.MODEL_FILE) || "";
  const base = (modelFile.split("/").pop() || "config").replace(/\.gguf$/i, "");
  const d = new Date();
  const date = `${d.getFullYear()}${String(d.getMonth() + 1).padStart(2, "0")}${String(d.getDate()).padStart(2, "0")}`;
  return [base, date, "stable"].filter(Boolean).join("-");
}

export function closeConfirmModal() {
  settleAppConfirm(false);
  ui.pendingConfirm = null;
  $("confirmOverlay").hidden = true;
  // Reset button state so next caller starts clean (danger/non-danger).
  $("confirmDelete").classList.remove("danger");
}

// ── Generic command cell: toggle a cell config form between llama-server fields
// and a single raw COMMAND. The one cell form is the scout's (tr-); the
// controller's own (te-) went with its cells in step 6.9. ──
// The root the form's parts are found under: the editor node itself (`#cellEditor`), which moves between hosts
// (issue #195: the Settings tab holds it; the dialog these queries used to go through is gone). Querying the node,
// not its host, keeps the runner tabs, the tips and the beam working wherever the editor stands.
export function _cellEditorRoot(pfx) {
  return pfx === "tr-" ? $("cellEditor") : null;
}

// Runner metadata: prefer the backend registry (state.runners), fall back to
// the built-in pair so the form works before /api/state lands.
export function runnerRegistry() {
  const rs = state.runners;
  return (Array.isArray(rs) && rs.length) ? rs : [
    { id: "llama-server", icon: "🦙", labelKey: "runnerLlama", benefitsKey: "runnerLlamaBenefits", formats: ["gguf"] },
    { id: "custom", icon: "🛠️", labelKey: "runnerCustom", benefitsKey: "runnerCustomBenefits", formats: ["*"] },
  ];
}

// What a runner does where its cell says nothing of itself: the words its package says (`engine.jobs`), carried on its registry row
// (issue #363). A runner of no package — a typed command, the fallback pair before /api/state lands — does nothing the vocabulary names.
export function runnerJobs(runner) {
  const id = String(runner || "").trim().toLowerCase();
  const row = runnerRegistry().find((r) => r.id === id);
  return Array.isArray(row?.jobs) ? row.jobs : [];
}

// Native GGUF runners share placement, flags and memory estimates. Unknown ids
// never inherit these capabilities just because they are not command cells.
export function usesLlamaConfig(runner) {
  const row = runnerRegistry().find((r) => r.id === runner);
  return row?.llamaConfig === true || runner === "llama-server";
}

// The VRAM, in GB, that a start of this runner takes whatever its model files weigh: the registry's fixed plan
// (runner.py vram_plan — GR00T's measured policy, the voice servers' measured engines). 0 when the runner has no
// fixed figure. The form's estimate bar and the stopped cell's chip both read it here: the chip once sized
// llama.cpp-omni by its 4.7 GB GGUF while the bar beside it said 12.5.
export function runnerFixedVramGb(runner) {
  const mib = Number(runnerRegistry().find((r) => r.id === runner)?.vramPlan?.fixedMiB || 0);
  return mib > 0 ? mib / 1024 : 0;
}

export function effectiveRunnerId(pfx) {
  // Says what `runner_id` in rust/crates/admin/src/domain/runner/mod.rs says: same trim, same lower-case,
  // on both fields. It used to differ — RUNNER kept its case and CELL_KIND was
  // compared raw — so a config the SERVER runs as whisper was previewed here as
  // something else entirely, and " command " was drawn as a llama cell. The same
  // config must not mean two different cells depending on who reads it.
  const explicit = ($(pfx + "RUNNER")?.value || "").trim().toLowerCase();
  if (explicit) return explicit;
  const kind = ($(pfx + "CELL_KIND")?.value || "").trim().toLowerCase();
  return kind === "command" ? "custom" : "llama-server";
}

/** The carrier and architecture of a library model, by what the packages declare (issue #440: the page wrote four kinds of its own): a
 *  folder a package's table of models names is of the kind its package names first (`artifacts`), a file of an ending a package declares
 *  (`formats`) of that package's kind; a GGUF by its header; a checkpoint by its folder. `declared` says a package declared it
 *  so, and such a kind is read only by the runners that name it (runnerAvailability). The program's copy: ModelKinds::of_row
 *  (rust/crates/admin/src/domain/trial_models.rs), one table of cases for both (contract/model_artifact_kinds.json). A remote path absent
 *  from the library can still be entered manually. */
class ModelArtifact {
  /** The words of `formats` that declare no ending of one file: the library's own GGUF, any file at all, a checkpoint's folder. */
  static UNDECLARED = ["gguf", "*", "safetensors"];

  constructor(kind, architecture = "", header = null, declared = false) {
    this.kind = kind;
    this.architecture = architecture;
    /** The GGUF header's facts (`ggufMeta`), which the shape a runner's engine is built for is held to (#546). */
    this.header = header || {};
    this.declared = declared;
  }

  /** A model of a package's table: its runner's first kind, which the runners that name it read and no other. */
  static ofTable(runner) {
    return new ModelArtifact(runner?.artifacts?.[0] || "", "", null, true);
  }

  /** The kind a package declares for what lies at `path`, or null where none does: the package whose table names the folder, else the
   *  first in the registry's order that declares the file's ending — its first kind. A package that declares the ending and names no kind
   *  of its own (`*`) makes the file's kind not known, as the program reads it (`RunnerRegistry::format_kind`): nothing refuses it. */
  static declaredAt(runners, path) {
    const tabled = ModelTable.owning(runners, path);
    if (tabled) return ModelArtifact.ofTable(tabled.runner);
    const lower = path.toLowerCase();
    const ends = (word) => lower.endsWith(`.${word}`);
    if (ends("gguf")) return null;
    const owner = runners.find((row) => (row?.formats || []).some((said) => {
      const word = String(said ?? "").trim().toLowerCase();
      return word && !ModelArtifact.UNDECLARED.includes(word) && ends(word);
    }));
    if (!owner) return null;
    const kind = owner.artifacts?.[0];
    return kind && kind !== "*" ? new ModelArtifact(kind, "", null, true) : new ModelArtifact("");
  }

  static at(model, rowOf) {
    const path = String(model || "").trim();
    if (!path) return new ModelArtifact("");
    const declared = ModelArtifact.declaredAt(runnerRegistry(), path);
    if (declared) return declared;
    const listed = rowOf ? rowOf(path) : (state.models || []).find((r) => r.path === path);
    // A row of the models list that names its runner is a table's model kept as one file — a Qwen4 build's `.strata` (#554): no package
    // declares that ending and no table of the registry names the path (#562). A checkpoint's row names a runner too, and is of no
    // kind `model`.
    if (listed?.kind === "model" && listed.runner) return ModelArtifact.ofTable(runnerRegistry().find((r) => r.id === listed.runner));
    if (!path.toLowerCase().endsWith(".gguf")) {
      const row = rowOf ? listed : (state.artifacts || []).find((r) => r.path === path);
      // A checkpoint folder can itself contain dots. Without its row, only infer a folder from a path with no file suffix.
      if (listed?.kind === "model" || (!row && /[^/\\]\.[^./\\]+$/.test(path) && !/\.safetensors$/i.test(path))) {
        const unknown = new ModelArtifact("");
        unknown.unlistedFile = true;
        return unknown;
      }
      return new ModelArtifact("safetensors", row?.arch);
    }
    if (!listed) return new ModelArtifact("");
    return new ModelArtifact(ggufKind(listed.ggufMeta), listed.ggufMeta?.architecture, listed.ggufMeta);
  }

  declaredBy(runner) {
    if (!this.architecture) return false;
    if (this.kind === "llm-gguf") return (runner.ggufArchs || []).includes(this.architecture) && this.hasShapeOf(runner);
    if (this.kind === "safetensors") return (runner.stArchs || []).includes(this.architecture);
    return false;
  }

  /** Whether the header says no other value of a fact of the shape the runner's engine is built for (`ggufShape`, #546; the
   *  program's `ModelArchitecture::claimed_by`): Unsloth's GGUF of Qwen4-35B-A3B says Strata's architecture at another width. A fact
   *  the header does not say leaves the claim to the architecture. */
  hasShapeOf(runner) {
    return Object.entries(runner.ggufShape || {}).every(([key, said]) => !this.header[key] || this.header[key] === said);
  }
}

// These pure views expose the same carrier classification to the shared contract cases.
export function artifactKind(model) {
  return ModelArtifact.at(model).kind;
}

export function ggufKind(meta) {
  return meta?.sttVariant ? "asr-gguf" : "llm-gguf";
}

/** The job chip reads the first declared specialist, in id order. */
export function stOwner(arch) {
  return stOwnerIn(runnerRegistry(), arch);
}

/** The form, model picker and machine builder use one compatibility check. */
export function runnerAvailability(runner, pfx, model = null, rowOf = null) {
  // A directory checkpoint (seamless) was offered only on the controller's own
  // machine: a scout could not download a folder. It can since scout 2.30 and
  // lama-caravan 1.3.509 (GET /api/models/folder), and with the controller on
  // the NAS no form is on its machine — the tab stayed grey on every machine
  // while the scout ran the cell (2026-10-13).
  const path = model ?? ($(pfx + "MODEL_FILE")?.value || "");
  const artifact = ModelArtifact.at(path, rowOf);
  if (artifact.unlistedFile && runner.sharedPicker !== "ignored") return { ok: false, unlistedFile: true, reasonKey: "runnerBuildMissing" };
  if (runner.id === "llama-server" && /PQ2_0|PTQ1_0/i.test(path)) {
    return { ok: false, reasonKey: "llamaErrUnsupportedQuantHint" };
  }
  // `artifacts` is the current field; `formats` is what older registries carry.
  const accepts = runner.artifacts || null;
  if (!accepts) {
    const formats = runner.formats || [];
    if (formats.includes("*")) return { ok: true };
    if (!path) return { ok: true };
    const fmt = path.toLowerCase().endsWith(".gguf") ? "gguf" : "other";
    return formats.includes(fmt) ? { ok: true } : { ok: false, reasonKey: "runnerNeedsGguf" };
  }
  const kind = artifact.kind;
  // A kind a package declares — a folder of its table of models, a file of the ending it names — is read only by the runners that name
  // it: a wildcard catalog (vLLM's) supplies no reader for a dedicated container (issue #440: this was Basalt's kind alone, by its word).
  // A runner that ignores the shared picker is not judged by the picker's model.
  if (artifact.declared && !accepts.includes(kind) && runner.sharedPicker !== "ignored") return RunnerNeeds.refused(runner, "machineBuildCannotRun");
  // A named GGUF architecture needs an explicit carrier even when the specialist rejects this shape (#546).
  // Ordinary GGUF keeps the open picker. A claim gives priority, never exclusive access (#484).
  if (kind === "llm-gguf" && accepts.includes("*") && !accepts.includes(kind) && !runner.formats?.includes("gguf")
      && runner.sharedPicker !== "ignored" && artifact.architecture
      && runnerRegistry().some((row) => row.ggufArchs?.includes(artifact.architecture))) {
    return RunnerNeeds.refused(runner, "runnerNoGgufSupport");
  }
  if (artifact.declaredBy(runner)) return { ok: true, preferred: true };
  if (!kind || accepts.includes(kind) || accepts.includes("*")) return { ok: true };
  return RunnerNeeds.refused(runner, "runnerNeedsGguf");
}

/** Why a runner's tab is grey for a model it does not run: its package's own words (`words.needs`, #447), else the dictionary word its row
 *  names (`needsKey`); else, for a runner that reads checkpoint folders by their classes (`stArchs`), the one sentence every such package
 *  says — its name and the classes — made of its row, so that an engine added by link says it with no word of its own in the dictionaries
 *  (#363); else the caller's general word. */
export class RunnerNeeds {
  static refused(runner, fallbackKey) {
    const said = EngineWords.said(runner, "needs", lang);
    if (said !== null) return { ok: false, reason: said };
    if (runner.needsKey) return { ok: false, reasonKey: runner.needsKey };
    const archs = runner.stArchs || [];
    if (!archs.length) return { ok: false, reasonKey: fallbackKey };
    const engine = EngineWords.label(runner, lang, t);
    return { ok: false, reason: t("runnerNeedsCheckpoint", { engine, archs: archs.join(", ") }) };
  }
}

// CUDA compute capability by GPU marketing name — best-effort map used only to
// gate quant formats (formatRequirements). Unknown GPUs render as "?".
export function gpuComputeCap(name) {
  const n = String(name || "").toUpperCase();
  if (/RTX 50/.test(n)) return 12.0;                     // Blackwell consumer
  if (/\bB[12]00\b|\bGB[12]0/.test(n)) return 10.0;      // Blackwell datacenter
  if (/H100|H200|GH200/.test(n)) return 9.0;             // Hopper
  if (/RTX 40|\bL4\b|\bL40/.test(n)) return 8.9;         // Ada
  if (/RTX 30|\bA(40|10|16|2)\b|A[45]000|A6000/.test(n)) return 8.6;  // Ampere consumer/pro
  if (/\bA100\b|\bA30\b/.test(n)) return 8.0;            // Ampere datacenter
  if (/RTX 20|TITAN RTX|\bT4\b/.test(n)) return 7.5;     // Turing
  if (/\bV100\b/.test(n)) return 7.0;                    // Volta
  return null;
}

// "Which hosts can run this artifact's format?" — one line under the runner
// benefits, only when the format has a compute requirement (NVFP4/FP8).
function runnerHostGateHtml(pfx) {
  const runner = runnerRegistry().find((r) => r.id === effectiveRunnerId(pfx));
  const reqs = runner?.formatRequirements || {};
  const model = $(pfx + "MODEL_FILE")?.value || "";
  // vLLM does load GGUF (that's why the tab stays enabled) — but it's the
  // experimental path there; say so instead of silently allowing it.
  if (runner?.id === "vllm" && model.toLowerCase().endsWith(".gguf")) {
    return `<br><span class="runner-host-gate">${CaravanIcon.html("warn")} ${escapeHtml(t("runnerVllmGgufNote"))}</span>`;
  }
  const art = (state.artifacts || []).find((a) => a.path === model);
  const need = art ? reqs[String(art.format || "").toLowerCase()] : null;
  if (!need) return "";
  const rows = [];
  (topology?.nodes || []).forEach((n) => (n.gpus || []).forEach((g) => {
    const cap = gpuComputeCap(g.name);
    const ok = cap != null && cap >= need;
    const mark = CaravanIcon.html(cap == null ? "unknown" : ok ? "done" : "error");
    rows.push(`<span class="${ok ? "gate-ok" : "gate-no"}" title="${escapeHtml(String(g.name || ""))}${cap != null ? ` · compute ${cap}` : ""}">${escapeHtml(String(n.name || n.id))} ${mark}</span>`);
  }));
  if (!rows.length) return "";
  return `<br><span class="runner-host-gate">${escapeHtml(art.format)} · ${escapeHtml(t("runnerNeedsCompute", { n: need }))} → ${rows.join(" · ")}</span>`;
}

// The base the form writes a model field with, and so the base its own note about the model reads by: a path of the controller's models tree
// on the machine that tree lives on, a place among those models anywhere else — the same pair that writes `VLLM_MODEL` from the picked model.
function formModelsDir(pfx) {
  return formOnControllerMachine(pfx) ? (state.paths?.modelsDir || effectiveModelsDir(state.config) || "") : "";
}

/** What the model this form names says of its own Python code (issue #167, the rule of #154 the board asks before it offers a start
 *  — `ModelCode.ofConfig`), said above the field of the trust, since here that field is this very checkbox. The words are the Settings step's
 *  (`launchCodeNeeds`), which is what the task asked for: the form and the machine's path say the same thing about the same model. The step's
 *  other two states are left unsaid here on purpose — a box that is ticked says «trusted» by being ticked, and «nobody read what names it» is
 *  what the note under it already tells every vLLM assembly, known or not. Empty while nothing refuses the start, and an empty note is hidden
 *  by the CSS, so the panel says nothing it does not know. */
export function renderOwnCodeNote(pfx) {
  const el = $(pfx + "ownCodeNote");
  if (!el) return;
  const runner = runnerRegistry().find((r) => r.id === effectiveRunnerId(pfx));
  const field = String(runner?.modelField || "");
  const trust = ModelCode.field(runner);
  // The fields as they would be saved, read the way `readConfigForm` reads them: a ticked box is "1", an unticked one nothing.
  const code = ModelCode.ofConfig({ [field]: String($(pfx + field)?.value || ""),
                                     ...(trust ? { [trust]: $(pfx + trust)?.checked ? "1" : "" } : {}) },
                                    runner, state.models, state.artifacts, formModelsDir(pfx));
  if (code?.state === "needs") CaravanIcon.paint(el, "warn", t("launchCodeNeeds", { engine: EngineWords.label(runner, lang, t) }));
  else el.innerHTML = "";
}

// VLLM_MODEL derives from the model picker, so the raw field is noise while a
// model is picked — show it only for the hand-typed HF-repo-id or path case
// (empty picker).
function syncVllmModelVisibility(pfx) {
  const el = $(pfx + "VLLM_MODEL");
  if (!el) return;
  const hide = !!(($(pfx + "MODEL_FILE")?.value || "").trim());
  el.style.display = hide ? "none" : "";
  const lbl = el.previousElementSibling;
  if (lbl?.classList?.contains("label-row")) lbl.style.display = hide ? "none" : "";
}

// The runner panels (command/vLLM/whisper) are static HTML — give their field
// labels the SAME (?) tip-trigger the llama fields get from labelWithTip.
// Idempotent and re-run on every render so tooltips follow language switches.
// MODEL_NAME sits outside every runner's panel; its help line (p.ct-help) is a description the
// editor's CSS hides, so the tip is the only place its help is read.
const _STATIC_TIP_FIELDS = ["MODEL_NAME", "COMMAND", "ENV", "WORKDIR", "HEALTH_PATH",
  "VLLM_MODEL", "MAX_MODEL_LEN", "GPU_MEMORY_UTILIZATION", "QUANTIZATION",
  "DTYPE", "TENSOR_PARALLEL", "MAX_NUM_SEQS", "KV_CACHE_DTYPE", "REASONING_PARSER", "CPU_OFFLOAD_GB", "TRUST_REMOTE_CODE", "WHISPER_MODEL", "MOONSHINE_MODEL",
  "SEAMLESS_TGT_LANG", "TRANSLATE_MODEL", "TRANSLATE_SRC_LANG", "TRANSLATE_TGT_LANG",
  "STRATA_CONTEXT", "STRATA_KV", "STRATA_DRAFT_VOCAB", "STRATA_VRAM_RESERVE_MIB", "STRATA_ENGRAM_FILE", "STRATA_META_FILE",
  "GR00T_BACKBONE", "GR00T_EMBODIMENT", "GR00T_DENOISING_STEPS", "TTS_ENGINE", "PAGE_URL"];
function injectStaticFieldTips(pfx) {
  _STATIC_TIP_FIELDS.forEach((f) => {
    const label = _cellEditorRoot(pfx)?.querySelector(`label[for="${pfx}${f}"]`);
    if (!label) return;
    const help = fieldHelp(f);
    if (!help) return;
    let btn = label.parentElement?.querySelector(".tip-trigger");
    if (!btn) {
      btn = document.createElement("button");
      btn.className = "tip-trigger";
      btn.type = "button";
      btn.innerHTML = `${CaravanIcon.html("help")}<span class="tooltip" role="tooltip"></span>`;
      label.after(btn);
    }
    btn.setAttribute("aria-label", `${f}: ${help}`);
    btn.querySelector(".tooltip").textContent = help;
  });
}

export function renderRunnerTabs(pfx) {
  const node = _cellEditorRoot(pfx);
  const wrap = node?.querySelector(".runner-tabs");
  if (!wrap) return;
  syncVllmModelVisibility(pfx);
  injectStaticFieldTips(pfx);
  const current = effectiveRunnerId(pfx);
  // Each tab carries a (?) with the full trade-off story: what the runner is
  // good at (`words.benefits`, else benefitsKey) and what it costs (`words.minus`, else minusKey) — both the runner's own words, from the registry.
  // A runner that says editorTab: false has no tab: an engine cell (Ollama, LM
  // Studio) is made on the reserve step, choosing the engine and its model.
  // The machine the form plans on holds an engine back from a new assembly by the trial of its version there (issue #223, TrialGate);
  // the tab the form is on stays its own.
  const host = topologyHost(formMachine(pfx));
  const offers = runnerRegistry().filter((row) => row.editorTab !== false).map((r) => {
    const avail = TrialGate.takes(host, r, runnerAvailability(r, pfx), r.id === current);
    return { id: r.id, row: r, avail, preferred: avail.preferred };
  }).sort(RunnerOffer.byPreference);
  // A missing build disables every tab that could show the picker. Keep its editing context across
  // tabs that ignore the picker, without making the disabled tab an offer for this file.
  const active = offers.find(({ id }) => id === current);
  if (active?.avail.unlistedFile) node.dataset.pickerRunner = current;
  const canReturn = active?.row.sharedPicker === "ignored"
    && offers.some(({ id, avail }) => id === node.dataset.pickerRunner && avail.unlistedFile);
  wrap.innerHTML = offers.map(({ row: r, avail }) => {
    const label = EngineMark.from(r).html() + " " + escapeHtml(EngineWords.label(r, lang, t));
    const tipParts = [EngineWords.line(r, "benefits", lang, t), EngineWords.line(r, "minus", lang, t)];
    if (!avail.ok) tipParts.unshift(avail.reason || t(avail.reasonKey));
    else if (TrialGate.words(host, r)) tipParts.unshift(TrialGate.words(host, r));
    const tip = tipParts.filter(Boolean).join("\n\n");
    return `<button type="button" class="cell-kind-btn${r.id === current ? " is-active" : ""}"` +
      ` data-t="cell-remote-runner-tab" data-t-id="${escapeHtml(r.id)}"` +
      ` data-runner="${escapeHtml(r.id)}"${avail.ok ? "" : " disabled"} title="${escapeHtml(tip)}"` +
      ` style="flex:1;padding:6px 10px;cursor:pointer">${label}` +
      `<span class="runner-tab-help" title="${escapeHtml(tip)}">${CaravanIcon.html("help")}</span></button>`;
  }).join("") + (canReturn ? `<button type="button" class="cell-kind-btn" data-picker-return style="flex-basis:100%">${CaravanIcon.html("back")} ${escapeHtml(t("cwChooseModel"))}</button>` : "");
  const benefits = $(pfx + "runnerBenefits");
  if (benefits) {
    const meta = runnerRegistry().find((r) => r.id === current);
    const avail = active?.avail;
    const said = avail?.unlistedFile ? t(avail.reasonKey) : EngineWords.line(meta, "benefits", lang, t);
    benefits.innerHTML = (said === null ? "" : escapeHtml(said)) + runnerHostGateHtml(pfx);
  }
  // What the model says of its own Python code rides with the runner's own words: both are the panel's answer about the model it is being
  // shown, and both are redrawn here (open, picked model, switched runner, language) and on every edit (renderCellPreviews).
  renderOwnCodeNote(pfx);
}

export function applyCellKindUI(pfx, config) {
  const node = _cellEditorRoot(pfx);
  const kindEl = $(pfx + "CELL_KIND");
  if (!node || !kindEl) return;
  const runner = effectiveRunnerId(pfx);
  const isCommand = cellKindOf(runner) === "command";
  // Does this runner read anything from the shared picker? It is the runner's
  // own declaration (sharedPicker in the registry), not a list maintained here:
  // "ignored" means the field is dead weight for it. A new cell inherits the
  // controller's MODEL_FILE like every other default, so an NLLB cell — whose
  // model is a repo id in its own field — opened showing a 21 GB gemma GGUF
  // with its size, its chips and its HF link, directly above a runner that
  // cannot load it. Dimming was not enough: a dimmed model card is still a
  // model card. Runners that ignore the picker do not get one.
  const row = runnerRegistry().find((r) => r.id === runner);
  const _rmeta = row || {};
  const ignoresPicker = (_rmeta.sharedPicker || (isCommand ? "ignored" : "source")) === "ignored";
  if (config || !ignoresPicker) delete node.dataset.pickerRunner;
  const modelField = $(pfx + "MODEL_FILE")?.closest(".field");
  if (modelField) {
    modelField.style.display = ignoresPicker ? "none" : "";
    modelField.classList.remove("runner-ignores-model");
  }
  // Keep both hidden inputs coherent: RUNNER is the source of truth, CELL_KIND
  // stays populated for legacy readers (scout, old backups, start.sh blocks).
  const rEl = $(pfx + "RUNNER");
  if (rEl) rEl.value = runner;
  kindEl.value = cellKindOf(runner);
  renderRunnerTabs(pfx);
  const isVllm = runner === "vllm";
  // transcribe hides the llama flags like every other command-path runner, but
  // it is the only one that genuinely CONSUMES the shared model picker — its
  // model is a GGUF path, so nothing dims and nothing gets cleared on save.
  const isTranscribe = runner === "transcribe";
  // seamless behaves like transcribe: a command-path runner that genuinely
  // consumes the shared picker — its model is a downloaded ST directory.
  const isSeamless = runner === "seamless";
  // translate keeps its model in a field of its own (TRANSLATE_MODEL, a repository its table of models reads: the shared picker's row
  // writes it) and shows its languages in its panel.
  const isTranslate = runner === "translate";
  // Strata reads the shared picker like transcribe (its model is a GGUF), and
  // its own settings sit in its panel: the llama flags mean nothing to it.
  const isStrata = runner === "strata";
  // DeepSeek-V4.1-Flash on Strata shares its panel: the window, and the files its set reads beside its own parts in place of
  // the Qwen engine's settings (StrataDeepSeekRunner).
  const isStrataDs = runner === "strata-ds";
  // GR00T reads the shared picker too (its checkpoint is a library folder) and
  // its robot and backbone sit in its panel.
  const isGr00t = runner === "gr00t";
  // Every runner that is not llama.cpp's own: the registry says (llamaConfig), not a chain of ids that each new
  // runner had to be added to — and a runner left out of it showed llama.cpp's flags on a cell that has none.
  const nonLlama = !usesLlamaConfig(runner);
  // Use inline display, not the [hidden] attr: .field has a stylesheet `display`
  // rule that would otherwise keep the command fields visible in llama mode.
  const llamaFields = $(pfx + "llamaFields");
  if (llamaFields) llamaFields.style.display = nonLlama ? "none" : "";
  const cmdFields = $(pfx + "commandFields");
  if (cmdFields) cmdFields.style.display = isCommand ? "" : "none";
  const vllmFields = $(pfx + "vllmFields");
  if (vllmFields) vllmFields.style.display = isVllm ? "" : "none";
  PackageFields.at(pfx)?.show(row, runner, config, !!formCell(pfx));
  const start = CellConfig.packageStart(row);
  const envFields = $(pfx + "envFields");
  if (envFields) envFields.style.display = (isCommand || isVllm || (start && !start.unreadable)) ? "" : "none";
  // The whisper size is picked in the SHARED model picker on every form —
  // the container stays as the hidden carrier of the WHISPER_MODEL value.
  const whisperFields = $(pfx + "whisperFields");
  if (whisperFields) whisperFields.style.display = "none";
  // Same pattern for moonshine: the LANGUAGE is picked in the shared model
  // picker; the container stays as the hidden carrier of MOONSHINE_MODEL.
  const moonshineFields = $(pfx + "moonshineFields");
  if (moonshineFields) moonshineFields.style.display = "none";
  // Unlike whisper/moonshine, seamless has a real setting of its own — the
  // language it translates INTO — so its block is shown, not just carried.
  const seamlessFields = $(pfx + "seamlessFields");
  if (seamlessFields) seamlessFields.style.display = isSeamless ? "" : "none";
  const strataFields = $(pfx + "strataFields");
  if (strataFields) strataFields.style.display = isStrata || isStrataDs ? "" : "none";
  const strataQwenOnly = $(pfx + "strataQwenOnly");
  if (strataQwenOnly) strataQwenOnly.style.display = isStrataDs ? "none" : "";
  const strataDsFiles = $(pfx + "strataDsFiles");
  if (strataDsFiles) strataDsFiles.style.display = isStrataDs ? "" : "none";
  const basaltFields = $(pfx + "basaltFields");
  if (basaltFields) basaltFields.style.display = runner === "basalt" ? "" : "none";
  // One input and one value. Command runners hide the llama tabs, so move the field with its help.
  const slot = $(pfx + "conversationSlot");
  const home = $(pfx + "conversationHome");
  const cache = $(pfx + "CACHE_RAM");
  if (slot && home && cache) {
    const here = nonLlama && CellConfig.carriesCache(row);
    slot.style.display = here ? "" : "none";
    const field = cache.closest(".field");
    if (here) slot.append(field);
    else home.after(field);
  }
  // A runner that keeps its models in a folder of its own (the registry's workFolder: Strata, InferSSD, Basalt) keeps them by that folder's limit,
  // whatever the cell's switch says: the switch is not shown, and the words say where they are (the owner, 2026-11-03).
  const keepsByFolder = !!_rmeta.workFolder;
  const cacheRow = $(pfx + "cacheRow");
  if (cacheRow) cacheRow.style.display = keepsByFolder ? "none" : "";
  const cacheByFolder = $(pfx + "cacheByFolder");
  if (cacheByFolder) cacheByFolder.style.display = keepsByFolder ? "" : "none";
  // The same draft field is saved for either runner. Place it in the active panel so Strata can choose its own packed layer.
  const draftPicker = $(pfx + "draftPicker");
  const strataDraftPicker = $(pfx + "strataDraftPicker");
  const llamaDraftAnchor = $(pfx + "chatTemplatePanel");
  if (draftPicker && strataDraftPicker && llamaDraftAnchor) {
    if (isStrata && draftPicker.parentElement !== strataDraftPicker) strataDraftPicker.append(draftPicker);
    if (!isStrata && draftPicker.parentElement === strataDraftPicker) llamaDraftAnchor.before(draftPicker);
    draftPicker.querySelectorAll(".companion-check, .companion-hint").forEach((el) => {
      el.style.display = isStrata ? "none" : "";
    });
  }
  const gr00tFields = $(pfx + "gr00tFields");
  if (gr00tFields) gr00tFields.style.display = isGr00t ? "" : "none";
  // The voice-clone runner's engine: its one setting, in its panel.
  const voiceCloneFields = $(pfx + "voiceCloneFields");
  if (voiceCloneFields) voiceCloneFields.style.display = runner === "voice-clone" ? "" : "none";
  // Where the page a cell serves itself is reached over https: for a runner whose registry row says it serves one
  // (`page`, PersonaPlex's), not for a list of ids.
  const pageFields = $(pfx + "pageFields");
  if (pageFields) pageFields.style.display = _rmeta.page?.field ? "" : "none";
  const translateFields = $(pfx + "translateFields");
  if (translateFields) translateFields.style.display = isTranslate ? "" : "none";
  // TRANSLATE_MODEL is now picked in the SHARED picker (a 🔄 row per NLLB
  // checkpoint) — two inputs for one value is what made the editor able to
  // disagree with itself in the first place. The input stays in the DOM as the
  // carrier of the value, like whisper's size and moonshine's language.
  const trModelField = $(pfx + "TRANSLATE_MODEL")?.closest(".field");
  if (trModelField) trModelField.style.display = "none";
  // Aside: llama VRAM and token diff, or command preview and history.
  const llamaAside = $(pfx + "llamaAside");
  if (llamaAside) llamaAside.style.display = nonLlama ? "none" : "";
  const cmdAside = $(pfx + "commandAside");
  if (cmdAside) cmdAside.style.display = nonLlama ? "" : "none";
  if (nonLlama) renderCommandCellPreview(pfx);
  // The unified compute-target card sits above MODEL_FILE and serves EVERY
  // runner — repaint it so its available/disabled tiles follow the new runner.
  refreshComputeTarget(pfx);
  // The picker dims what the CURRENT runner cannot launch (a chat gguf under
  // transcribe, an ASR gguf under llama), so it has to be repainted here too —
  // otherwise the dimming still describes the runner you just left.
  renderModelSelects(pfx);
  if (isStrata) syncStrataDraftNote(pfx);
  // Runs on open and on every runner switch — the right beat to (re)decide
  // whether this window is editing something that is already live.
  syncRunningBeam(pfx);
}

export function wireCellKindToggle(pfx) {
  const node = _cellEditorRoot(pfx);
  if (!node || node.dataset.cellKindWired) return;
  // Delegated: the tab buttons are re-rendered on every model/runner change.
  node.querySelector(".runner-tabs")?.addEventListener("click", (e) => {
    if (e.target.closest("[data-picker-return]") && node.dataset.pickerRunner) {
      // Restore only the panel. Loading the saved config or autofilling would overwrite edits.
      $(pfx + "RUNNER").value = node.dataset.pickerRunner;
      applyCellKindUI(pfx);
      node.querySelector(".model-file-field .mc-trigger")?.focus();
      return;
    }
    const btn = e.target.closest("[data-runner]");
    if (!btn || btn.disabled) return;
    chooseRunner(pfx, btn.dataset.runner || "");
  });
  wireModelRunnerFollow(pfx);
  wireDeviceAndHealth(pfx);
  node.dataset.cellKindWired = "1";
}

/** A runner chosen for form `pfx` — by its tab or by the launch builder's headless fill (launch-config.js): the field set, the shared picker
 *  aimed where the runner's own field keeps its model by its table of models (whisper's size, Moonshine's language, NLLB's checkpoint:
 *  the folder that word names, CellConfig.pickerModel — the field's own select is hidden everywhere), and the form drawn for the
 *  runner. A runner whose field follows the picker (vLLM's) leaves the picker as it is. */
export function chooseRunner(pfx, runnerId) {
  const runner = String(runnerId || "");
  const wasStrata = effectiveRunnerId(pfx) === "strata";
  const rEl = $(pfx + "RUNNER");
  if (rEl) rEl.value = runner;
  const want = pickerAim(pfx, runnerRegistry().find((one) => one.id === runner));
  const mEl = $(pfx + "MODEL_FILE");
  if (want !== null && mEl && mEl.value !== want) {
    mEl.value = want;
    if (mEl.tagName === "SELECT") mcUpdateTrigger(mEl);
  }
  applyCellKindUI(pfx);
  if (runner === "strata" && !wasStrata) maybeAutofillModelHelpersPfx(pfx);
}

/** The model the shared picker of form `pfx` is aimed at when runner `row` is chosen: the folder the word of the runner's own field names
 *  by its table of models (CellConfig.pickerModel); null for a runner the choice leaves the picker alone for. */
function pickerAim(pfx, row) {
  return ModelTable.of(row) && row.sharedPicker !== "ignored" ? CellConfig.pickerModel(row, { [row.modelField]: $(pfx + row.modelField)?.value }) : null;
}

/** The CELL_KIND the form says for a runner (applyCellKindUI): "command" for the custom command, "" for any other — kept for its old
 *  readers, RUNNER being the fact. */
export function cellKindOf(runner) {
  return runner === "custom" ? "command" : "";
}

/** What choosing runner `runnerId` writes into the fields of form `pfx`, said before the choice (`chooseRunner`; the build settings'
 *  trial asks the save's basis on the config it leaves, note 18165): the runner, the kind it says, and the shared picker aimed by its
 *  table of models. Null when the choice writes what the fields cannot say before it: a package's start mounts the fields of its own
 *  line (PackageFields), and a choice of Strata fills its model's helpers. */
export function runnerChoiceWrites(pfx, runnerId) {
  const runner = String(runnerId || "");
  const row = runnerRegistry().find((one) => one.id === runner);
  if (CellConfig.packageStart(row) || (runner === "strata" && effectiveRunnerId(pfx) !== "strata")) return null;
  const writes = { RUNNER: runner, CELL_KIND: cellKindOf(runner) };
  const want = pickerAim(pfx, row);
  if (want !== null) writes.MODEL_FILE = want;
  return writes;
}

/** Choose a default only when the current runner cannot take the model. An exact carrier has precedence over a wildcard. */
export function runnerNaming(model) {
  const kind = artifactKind(model);
  const prismModel = /PQ2_0|PTQ1_0/i.test(String(model || ""));
  const offers = runnerRegistry().map((row) => ({ row, id: row.id, ...runnerAvailability(row, "", model) }))
    .filter((offer) => offer.ok);
  if (prismModel) return offers.find(({ id }) => id === "prism")?.row || null;
  return offers.filter(({ row, preferred }) => preferred || (row.artifacts || []).includes(kind))
    .sort(RunnerOffer.byPreference)[0]?.row || null;
}

// Model switch can change which runners fit the artifact — and picking a
// safetensors artifact aims the vLLM runner at its local path.
function wireModelRunnerFollow(pfx) {
  $(pfx + "MODEL_FILE")?.addEventListener("change", () => {
    const model = $(pfx + "MODEL_FILE")?.value || "";
    // A row of a package's table of models picked (form.js ModelChoices.items: its folder of the library): the runner whose table it is,
    // its field set to the row's word — whisper's size, Moonshine's language, NLLB's repository —, both by that runner's registry row
    // (issue #440: a branch a runner, by its id). The same pattern as st→vLLM below.
    const tabled = ModelTable.owning(runnerRegistry(), model);
    if (tabled && tabled.runner.sharedPicker !== "ignored") {
      const rEl = $(pfx + "RUNNER");
      if (rEl) rEl.value = tabled.runner.id;
      const fEl = $(pfx + tabled.table.field);
      if (fEl) fEl.value = tabled.entry.word;
      applyCellKindUI(pfx);
      return;
    }
    const stRow = (state.artifacts || []).find((a) => a.path === model);
    // VLLM_MODEL is DERIVED from the picked model (folder for safetensors,
    // file path for gguf) — the field stays editable only for HF repo ids
    // with no local copy. An explicit pick always rewrites it, like ALIAS.
    // On the controller's own machine it is a path of its models tree. Anywhere else it is the place among
    // those models: the scout brings the model, or shows it, and the line reads it from there.
    const vmEl = $(pfx + "VLLM_MODEL");
    if (vmEl && model) {
      const base = formOnControllerMachine(pfx) ? (state.paths?.modelsDir || effectiveModelsDir(state.config) || "").replace(/\/+$/, "") : "";
      const at = (rel) => (base ? `${base}/${rel}` : rel);
      if (stRow) vmEl.value = at(stRow.path);
      else if (model.toLowerCase().endsWith(".gguf")) vmEl.value = at(model);
    }
    const cur = runnerRegistry().find((r) => r.id === effectiveRunnerId(pfx));
    const availability = cur && runnerAvailability(cur, pfx);
    // Keep the picker visible for a replacement instead of switching to a runner that ignores it.
    if (availability && !availability.ok && !availability.unlistedFile) {
      // The active runner can't launch this artifact — jump to the preferred runner (runnerNaming), else the first that can.
      const named = runnerNaming($(pfx + "MODEL_FILE")?.value || "");
      const fit = named || runnerRegistry().find((r) => runnerAvailability(r, pfx).ok);
      const rEl = $(pfx + "RUNNER");
      if (fit && rEl) rEl.value = fit.id;
      applyCellKindUI(pfx);
    } else {
      // The runner stays. Its command is not drawn here: ALIAS and the draft
      // are written by the autofill that runs after this listener, and a draw
      // now would name what the pick is about to replace. That autofill ends
      // with renderCellPreviews, for this branch and the one above.
      renderRunnerTabs(pfx);
    }
  });
}

// The live preview on edit is not wired field by field here: the form's own input/change listeners
// (remote-cells.js) draw every preview after every edit. The command tab has no presets since 1.3.611: whisper
// and the TTS engines are runners of their own, and a server is a runner, not a preset (docs/adding-a-runner.md).
function wireDeviceAndHealth(pfx) {
  // Device pin: the unified compute-target card above MODEL_FILE writes ENV for
  // command-path runners (see applyComputeMode → _applyDeviceToEnv). A hand-typed
  // ENV pin feeds back into the card so the two never disagree.
  const devSel = $(pfx + "CELL_DEVICE");
  const envEl = $(pfx + "ENV");
  if (envEl) {
    envEl.addEventListener("input", () => {
      if (devSel) devSel.value = _envDeviceState(envEl.value, $(pfx + "COMMAND")?.value || "");
      refreshComputeTarget(pfx);
    });
  }
  // Health switch: off = clear the path (plain TCP probe), on = /health seed.
  const healthTog = $(pfx + "HEALTH_TOGGLE");
  const healthPath = $(pfx + "HEALTH_PATH");
  if (healthTog && healthPath) {
    healthTog.addEventListener("change", () => {
      healthPath.disabled = !healthTog.checked;
      if (!healthTog.checked) healthPath.value = "";
      else if (!healthPath.value.trim()) healthPath.value = "/health";
      healthPath.dispatchEvent(new Event("input", { bubbles: true }));
      if (healthTog.checked) healthPath.focus();
    });
  }
}

// Device pin selector (command/whisper/vLLM cells) — pure sugar over ENV so
// neither launcher (controller launch.py, scout) needs to change: cpu writes
// TTS_DEVICE=cpu + CUDA_VISIBLE_DEVICES= (hard, runner-agnostic), gpu writes
// TTS_DEVICE=cuda, auto removes both and leaves the runner's own probe.
export function _envDeviceState(envStr, cmdStr) {
  const all = `${envStr}\n${cmdStr}`;
  const visible = CardPin.written(envStr);
  // The device selector also accepts a pair of single quotes as an explicit CPU choice.
  if (/(?:^|[\s;,])(?:TTS_DEVICE|DEVICE)=cpu\b|--device[=\s]+cpu\b/i.test(all)
      || visible === "" || visible === "''") return "cpu";
  if (/(?:^|[\s;,])(?:TTS_DEVICE|DEVICE)=(?:cuda|gpu)\b|--device[=\s]+(?:cuda|gpu)\b/i.test(all)) return "gpu";
  return "auto";
}

export function _applyDeviceToEnv(envStr, mode) {
  if (mode === "cpu") return CardPin.offCards(envStr);
  const rows = CardPin.withoutDevice(envStr);
  if (mode === "gpu") rows.push("TTS_DEVICE=cuda");
  return rows.join("\n");
}


// Command-tab field sync: the device now lives in the unified compute-target
// card above MODEL_FILE (repaint it), and the health switch mirrors whether
// HEALTH_PATH is set (off = plain TCP port probe).
export function syncCmdExtras(pfx) {
  refreshComputeTarget(pfx);
  const hp = $(pfx + "HEALTH_PATH");
  const tog = $(pfx + "HEALTH_TOGGLE");
  if (hp && tog) {
    tog.checked = !!hp.value.trim();
    hp.disabled = !tog.checked;
  }
}


// The board's row of the kept cell the form holds (remote-cells.js formCell, by the cell's id): its phase, its saved
// command and history. A face, kept for its callers here and in memory.js.
export function _commandCellSlot(pfx) {
  return formCell(pfx);
}

// The engine a voice-clone cell runs: the one named, else the launcher's default — VoiceCloneRunner in
// rust/crates/admin/src/domain/runner/engines.rs, held to it by one table of cases (contract/runner_lines.json, run by test_js_llama_edit.py).
export function voiceCloneEngine(raw) {
  return String(raw ?? "").trim().toLowerCase() || "xtts";
}

// The field a runner's window is typed into — vLLM's MAX_MODEL_LEN, Strata's STRATA_CONTEXT, CTX_SIZE for the rest — the field its
// registry row names for the context role (AliasRoles, the row's `roleFields`). Read as CTX_SIZE, a vLLM or Strata card drew the window
// every config inherits.
export function runnerContextField(runnerId) {
  return AliasRoles.field(runnerRegistry().find((r) => r.id === runnerId), AliasRoles.CONTEXT) || "CTX_SIZE";
}

// The placeholder of the runner's window field says the most the model takes (modelWindowFor), whatever the field holds — the
// owner, 2026-10-26. Strata's said 131072 (its figure for a 32 GB card, which an empty field asked for until that day) and
// vLLM's "32768", a number of no model. CTX_SIZE has its own (updateCtxYarnHint), which also knows the window a running cell's
// model card states.
export function syncWindowPlaceholder(pfx) {
  const name = runnerContextField(effectiveRunnerId(pfx));
  const field = name === "CTX_SIZE" ? null : $(pfx + name);
  if (!field) return;
  const most = modelWindowFor(pfx);
  field.placeholder = most ? String(most) : "";
}

// The Loop switch of the Strata panel (#547): shown for a Qwen4 build alone — the rule is cell-config.js Qwen4Build's, the one the config
// keeps the switch by, so a switch the form hides keeps no Loop. Redrawn by renderCellPreviews alone: the form's final draw ends every
// open, pick, edit and switch into Strata (maybeAutofillModelHelpersPfx), so another model or runner shows or hides it at once.
export function syncLoopSwitch(pfx) {
  const box = $(pfx + "strataLoop");
  if (!box) return;
  const row = runnerRegistry().find((r) => r.id === effectiveRunnerId(pfx));
  box.style.display = Qwen4Build.of(row, $(pfx + "MODEL_FILE")?.value) ? "" : "none";
}

// The parts of the Strata panel a Qwen4 build takes none of (#557, cell-config.js Qwen4Build): the draft's picker and its line, the
// draft's vocabulary and the reserve of the card. A draft or a reserve the start would refuse stays in view, with words: a refusal must not
// name a field the operator cannot see. And the note under the panel (#563): the one of a pack and of a DeepSeek set says the draft layer
// their start brings, so a build has its own. Redrawn with the Loop switch (renderCellPreviews).
export function syncBuildFields(pfx) {
  const row = runnerRegistry().find((r) => r.id === effectiveRunnerId(pfx));
  const build = Qwen4Build.of(row, $(pfx + "MODEL_FILE")?.value);
  const draft = !!($(pfx + "SPEC_DRAFT_MODEL_FILE")?.value || "").trim();
  const reserve = Qwen4Build.reserves($(pfx + "STRATA_VRAM_RESERVE_MIB")?.value);
  const shown = { strataDraftPicker: !build || draft, strataDraft: !build || draft, strataVocab: !build,
    strataReserve: !build || reserve, strataReserveNote: !!build && reserve, strataPackNote: !build, strataBuildNote: !!build };
  for (const [id, on] of Object.entries(shown)) {
    const part = $(pfx + id);
    if (part) part.style.display = on ? "" : "none";
  }
}

// The selected packed draft, or the consequence of an empty selection for Q2_0 and IQ packs; under a Qwen4 build, that its start refuses
// the one chosen (#557).
export function syncStrataDraftNote(pfx) {
  const note = $(pfx + "strataDraft");
  if (!note) return;
  const draft = ($(pfx + "SPEC_DRAFT_MODEL_FILE")?.value || "").trim();
  const row = runnerRegistry().find((r) => r.id === effectiveRunnerId(pfx));
  const refused = !!draft && !!Qwen4Build.of(row, $(pfx + "MODEL_FILE")?.value);
  note.textContent = refused ? t("strataBuildNoDraft")
    : draft ? t("strataDraftOn", { file: draft.split("/").pop() }) : t("strataDraftOff");
  note.dataset.state = refused ? "refused" : draft ? "on" : "off";
  note.classList?.toggle("insight-warn", refused);
}

// A successful controller reply supplies shell words, including paths with spaces.
// This search stays a function because it has no state or I/O.
function _scriptTokenFromPreview(tokens) {
  const script = tokens.find((word) => !/^(?:-|[A-Za-z_][A-Za-z0-9_]*=)/.test(word) && /\.(sh|bash|py)$/i.test(word));
  return script?.replace(/^\$HOME/, "~") || "";
}

const _scriptPreviewRequests = new WeakMap();
export function drawScriptPreview(pfx, tokens) {
  const meta = $(pfx + "scriptMeta");
  const pre = $(pfx + "scriptPreview");
  if (!meta || !pre) return;
  const panel = pre.closest(".panel");
  const request = {};
  _scriptPreviewRequests.set(pre, request);
  const tok = effectiveRunnerId(pfx) === "vllm" ? "" : _scriptTokenFromPreview(tokens);
  if (!tok) { if (panel) panel.style.display = "none"; return; }
  if (panel) panel.style.display = "";
  if (!formOnControllerMachine(pfx)) {
    meta.textContent = tok;
    pre.dataset.i18n = "scriptClientNote";
    pre.textContent = t("scriptClientNote");
    return;
  }
  api("/api/script-preview?path=" + encodeURIComponent(tok)).then((res) => {
    if (_scriptPreviewRequests.get(pre) !== request) return;
    delete pre.dataset.i18n;
    meta.textContent = `${res.path} · ${res.size} B`;
    pre.textContent = res.content + (res.truncated ? "\n…" : "");
  }).catch((e) => {
    if (_scriptPreviewRequests.get(pre) !== request) return;
    delete pre.dataset.i18n;
    meta.textContent = tok;
    pre.textContent = String(e && e.message || e);
  });
}

// The board rings a live cell with a border comet. The editor wears the
// same one when the cell it edits is already running, so "this is live — edits
// land on something serving traffic" reads identically in both places. Colour
// follows the board's rule: CPU cells run blue, everything else green.
export function syncRunningBeam(pfx) {
  const modal = _cellEditorRoot(pfx);
  if (!modal) return;
  const slot = _commandCellSlot(pfx);
  const live = !!slot && ["running", "warming"].includes(String(slot.phase || ""));
  const beam = modal.querySelector(":scope > .cell-beam");
  if (!live) { beam?.remove(); modal.style.removeProperty("--cell-accent"); return; }
  modal.style.setProperty("--cell-accent", currentComputeMode(pfx) === "cpu" ? "#4593ff" : "var(--ok, #3fb950)");
  if (!beam) {
    const el = document.createElement("div");
    el.className = "cell-beam cell-beam-modal";
    el.setAttribute("aria-hidden", "true");
    modal.prepend(el);
  }
}

/**
 * The panels of the cell editor's aside that say what the cell has SAVED: «Current command» and the history of its commands (a command cell's), and «Command (on
 * client)» with the baseline of «New command (on client)» (a llama.cpp cell's, issue #388). All are read from the board's row of the cell (`_commandCellSlot`),
 * never from the form, so they follow the board — through `follow()`, the one call. The form's own preview draws them (renderCommandCellPreview: a typed field, a pick, the
 * language) and so does every reading of the board (CellForm.followBoard, which refreshTopology calls). Drawn only on a typed field they kept the line the cell had
 * before an Apply until the page was reloaded: on the live board (v2.1.140) the Apply was at 14:14, and at 14:26 the block still said `--resident-budget-gib auto`
 * while the controller served 30 (issue #377).
 *
 * A reading comes every 1.5–5 s, so a panel is written only when what it says has changed: a line written again at each one would take the selection of a command
 * that is being copied, and the history's ↺ button from under the pointer. What the history last drew is kept per panel in a WeakMap, because the element cannot give
 * its markup back as it was written (the browser serializes it its own way): the note goes with the element, so a panel that was replaced is drawn whole, and nothing
 * is left to clear on any exit.
 */
export class SavedCommand {
  static #drawn = new WeakMap();

  constructor(pfx) {
    this.pfx = pfx;
  }

  /** The board's row of the cell the form holds; null for a cell not made yet, or one the board shows no row of. */
  get slot() {
    return _commandCellSlot(this.pfx);
  }

  /**
   * The line the controller renders from the saved config, so runners that build their line from fields (vLLM, whisper, seamless, NLLB) show what they actually
   * run. COMMAND is the custom cell's copy of the same thing and stays as the fallback for an older payload. "" where the board names none.
   */
  get line() {
    const slot = this.slot;
    return String((slot && (slot.savedCommand || (slot.slotConfig && slot.slotConfig.COMMAND))) || "").trim();
  }

  /** The commands the cell was saved with before, newest first, as its row carries them. */
  get history() {
    return (this.slot && this.slot.commandHistory) || [];
  }

  /** What the row says the cell saved, as one word that changes when a saved setting does; "" for a cell with no row, or none saved yet. The board's
   *  JSON is written the same way at every reading, so an unchanged config is the same word. */
  get configKey() {
    const saved = this.slot?.slotConfig;
    return saved && Object.keys(saved).length ? JSON.stringify([saved, this.build]) : "";
  }

  /** The engine ID and the values the row says the build keeps (#651 step 5): its line is asked on them. Neither for a row that says none. */
  get build() {
    const engineId = String(this.slot?.engineId || "");
    const values = this.slot?.slotValues;
    return { ...(engineId ? { engineId } : {}), ...(values && typeof values === "object" && !Array.isArray(values) ? { values } : {}) };
  }

  /** Use the same opening values as fillCellForm: adding new-cell defaults here would change the baseline after Apply (#684). */
  get config() {
    return CellConfig.of(NewCellDefaults.opening(state?.config || {}, this.slot?.slotConfig), runnerRegistry());
  }

  /** Both panels, from the row as it stands now. */
  draw() {
    this.drawLine();
    this.drawHistory();
  }

  /**
   * Everything the aside says of what the cell saved, drawn from the row: «Current command», the history, and the llama.cpp panel — «Command (on
   * client)» and the baseline «New command (on client)» is compared with. One call, from the one place that hears of the board (CellForm.followBoard):
   * the panels are not fed by two ways of noticing that «Apply» saved something.
   */
  follow() {
    this.draw();
    return this.drawClient();
  }

  /**
   * «Command (on client)» and the baseline of «New command (on client)», from the config the row says is saved (issue #388). The form drew them once, at its
   * open (setEditCurrentCommand), so after «Apply» the panel kept the command the cell had before it, and «New command» marked as changed what was saved.
   * The controller is asked only when the saved config is not the one the panel was drawn from: a reading comes every 1.5–5 s, and a request at each would be
   * a cost for a panel that said the truth already. A cell with no saved config, or no row on the board, asks nothing — not shown is not unsaved.
   * Until the answer comes the panel and the baseline keep what they hold (the open blanks them; this is not an open, and a blank baseline would
   * mark every flag as added for the time of the request). No answer leaves them and asks again at the next reading; an answer outdated on its way
   * (a newer open or save) is dropped, as the open's is.
   * Resolves true when the panel was drawn from this call's answer.
   */
  async drawClient() {
    const pfx = this.pfx;
    const key = this.configKey;
    if (!key || _editCmdKey[pfx] === key) return false;
    _editCmdKey[pfx] = key;
    const seq = (_editCmdSeq[pfx] = (_editCmdSeq[pfx] || 0) + 1);
    const answer = await ClientCommand.asked(this.config, this.build);
    if (seq !== _editCmdSeq[pfx]) return false;
    if (!answer.answered) {
      _editCmdKey[pfx] = "";
      return false;
    }
    // A refusal is an answer (the review's finding 9б on !1149): the panel says it and the command before it goes, and the key stays — the same
    // refusal is not asked for at every reading; a new saved config asks again.
    answer.draw(pfx);
    renderCommandPreview(pfx);
    return true;
  }

  drawLine() {
    const panel = $(this.pfx + "cmdCurrent");
    if (!panel) return;
    const text = this.line || t("cmdNotSavedYet");
    if (panel.textContent !== text) panel.textContent = text;
  }

  drawHistory() {
    const panel = $(this.pfx + "cmdHistory");
    if (!panel) return;
    const items = this.history;
    const html = items.length
      ? items.map((h, i) => {
        const when = h.ts ? Dating.of(lang).dateTime(h.ts) : "";
        return `<div class="cmd-history-item"><code class="cmd-history-cmd">${escapeHtml(h.command || "")}</code>`
          + `<div class="cmd-history-row"><span class="cmd-history-when">${escapeHtml(when)}</span>`
          + `<button type="button" class="cmd-history-revert" data-cmd-revert="${i}">${CaravanIcon.html("undo")} ${escapeHtml(t("cmdHistoryRevert"))}</button></div></div>`;
      }).join("")
      : `<div class="cmd-history-empty">${t("cmdHistoryEmpty")}</div>`;
    if (SavedCommand.#drawn.get(panel) === html) return;
    panel.innerHTML = html;
    SavedCommand.#drawn.set(panel, html);
    // A panel that is not drawn again keeps its buttons, so a button reads its record from the row at the press, not from the list it was drawn with.
    panel.querySelectorAll("[data-cmd-revert]").forEach((b) => {
      b.addEventListener("click", () => this.revert(this.history[parseInt(b.dataset.cmdRevert, 10)]));
    });
  }

  /** ↺: the fields of the command tab take the values of the record, and the previews are drawn from them. */
  revert(record) {
    if (!record) return;
    const set = (k, v) => { const el = $(this.pfx + k); if (el) el.value = v || ""; };
    set("COMMAND", record.command); set("ENV", record.env); set("WORKDIR", record.workdir); set("HEALTH_PATH", record.healthPath);
    renderCommandCellPreview(this.pfx);
  }
}

export function renderCommandCellPreview(pfx) {
  // The aside panels ride the same refresh as the command preview, so they track
  // every edit: runner switch, model pick, device change, utilization tweak.
  refreshAsidePanels(pfx);
  renderCommandPreview(pfx);
  // What the cell has saved is the board's, not the form's: drawn here, and at every reading of the board.
  new SavedCommand(pfx).draw();
}

// The form's final draw follows the writes of the alias, projector and draft by maybeAutofillModelHelpersPfx.
// The preview asks with those fields already filled, including after a pick, open or backup load.
export function renderCellPreviews(pfx) {
  renderOwnCodeNote(pfx);
  const runner = effectiveRunnerId(pfx);
  if (runner === "strata") syncStrataDraftNote(pfx);
  syncLoopSwitch(pfx);
  syncBuildFields(pfx);
  syncWindowPlaceholder(pfx);
  if (usesLlamaConfig(runner)) renderCommandPreview(pfx);
  else renderCommandCellPreview(pfx);
}

