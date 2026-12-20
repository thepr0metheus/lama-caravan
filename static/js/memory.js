import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
// VRAM/RAM estimation for the launch form (KV cache, buffers, compute target).
import { renderCommandPreview } from "./command-preview.js";
import { syncFavoriteMirrors } from "./favorites.js";
// Device-in-ENV helpers for command-path runners. Imported for use inside
// functions only (llama-edit.js also imports this module) — the runtime cycle
// is safe because nothing here runs at module load.
import { _applyDeviceToEnv, _commandCellSlot, _envDeviceState, runnerFixedVramGb, runnerRegistry, usesLlamaConfig } from "./llama-edit.js";
import { asidePools, modelChoiceOf, modelsByPath, readConfigForm, renderAsideVramBar, renderModelInsight } from "./form.js";
import { lang, t } from "./i18n.js";
import { cellRunnerId } from "./model-jobs.js";
import { EngineWords } from "./engine-words.js";
import { ModelTable } from "./library-path.js";
import { Qwen4Build } from "./cell-config.js";
import { AliasRoles } from "./alias-roles.js";
import { AliasCatalogReader } from "./build-values.js";
import { BatchBuffers, CellFields, CellModel, KvCache } from "./cell-plan.js";
import { CardPin, CardRoom, ComputeFields, FreeVramStart, GpuSelection, PlacementPanel, PlacementPlan } from "./placement.js";
import { DecodeSpeed } from "./decode-speed.js";
import { CardReserve, RamPlanAsk } from "./ram-plan.js";
import { CELL_FORM, formBuild, formMachine } from "./remote-cells.js";
import { SplitMode } from "./split-mode.js";
import { state, topology } from "./state.js";
import { toggleFields } from "./constants.js";
import { $, escapeHtml, pill, toast } from "./utils.js";

// The rules the machine page's bench shares with this form live with the placement (placement.js) and the formatter with the
// others (utils.js); their old names stay importable from here.
export { CardPin, FreeVramStart } from "./placement.js";
export { formatSizeGb } from "./utils.js";

// The KV cache, the compute buffers and the reading of a cell's fields live in cell-plan.js since 1.3.635 — the machine page's
// bench sizes a stopped cell by the same rule from its stored config. Their old names stay here, read off this form.
export const AUTO_SLOTS = KvCache.AUTO_SLOTS;
export const RECURRENT_BY_INTERVAL = KvCache.RECURRENT_BY_INTERVAL;
export function cacheBytesPerElement(cacheType) { return KvCache.bytesPerElement(cacheType); }
export function kvLayout(meta) { return KvCache.layout(meta); }
export function recurrentLayers(meta, layers) { return KvCache.recurrent(meta, layers); }
export function kvCells(ctx, window, opts) { return KvCache.cells(ctx, window, opts); }

/** The form's fields as the estimate reads them (cell-plan.js CellFields): a box as "1"/"0", an empty field with the
 *  controller's default behind it; a build on values by the words of its values (CellFields.byRoles, #651 step 5) — the fields its move
 *  left for the way back are read by no estimate. null while those words cannot be said (`_formRoles`): the fields would be another
 *  build's figures. */
export function formFields(pfx = "") {
  const laid = _formRoles(pfx);
  if (laid === null) return null;
  return CellFields.byRoles(new CellFields({
    text: (key) => {
      const el = $(pfx + key);
      if (!el) return "";
      return el.type === "checkbox" ? (el.checked ? "1" : "0") : String(el.value ?? "");
    },
    value: (key) => $(pfx + key)?.value || state.config?.[key] || "",
    checked: (key) => !!$(pfx + key)?.checked,
  }), _formRow(pfx), laid);
}

/** The KV cache of model `row` under the form's fields, GB; 0 — drawn as not known — while the form's build cannot be read (`formFields`). */
export function estimateKvCacheGb(row, pfx = "") {
  const fields = formFields(pfx);
  return fields ? KvCache.gb(row?.ggufMeta, fields) : 0;
}

/** The compute buffers of model `row` under the form's fields, GB; null when not known. */
export function estimateBatchBuffersGb(row, pfx = "") {
  const fields = formFields(pfx);
  return fields ? BatchBuffers.gb(row?.ggufMeta, fields) : null;
}

export function selectedModelRows(pfx = "") {
  const byPath = modelsByPath();
  // The form's own word on what is chosen: a pick awaited by "+ Add model" is
  // no model. Reading the field with the config behind it estimated the
  // config's model instead — the editor opened on the default model's 29.8 GB
  // "won't fit" and its projector hint with nothing chosen (live check,
  // 2026-09-27).
  const choice = modelChoiceOf(pfx);
  return { selected: byPath.get(choice.model), selectedMmprojRow: byPath.get(choice.mmproj), draftFile: choice.draft,
           draftRow: byPath.get(choice.draft) || null };
}

/** What the form's cell takes, as the machine page weighs a stored cell (cell-plan.js CellModel): its model and projector, its
 *  draft, its KV cache and buffers under the form's fields — null with no model chosen, and while the form's build cannot be read
 *  (`formFields`: what its cache and its draft take is not known then). The estimate, the placement map and the line above the tabs
 *  all read this one sum; the draft was in none of them until 2026-11-07. */
export function cellModelOf(pfx = "") {
  const fields = formFields(pfx);
  if (!fields) return null;
  const { selected, selectedMmprojRow, draftFile, draftRow } = selectedModelRows(pfx);
  return CellModel.of({ row: selected, mmprojRow: selectedMmprojRow, draftFile, draftRow, fields });
}

/** The figures of the form's estimate: the files one by one (the draft's size null when the library has not its file — said, not
 *  0), what they weigh together, the KV cache and the buffers, and the whole (CellModel.totalGb). `draft` is the CellDraft the start
 *  loads, or null. Every figure 0 — drawn as not known — with no model chosen and while the form's build cannot be read (`cellModelOf`). */
export function estimateRuntimeMemoryGb(pfx = "") {
  const { selected, selectedMmprojRow } = selectedModelRows(pfx);
  const model = cellModelOf(pfx);
  if (!model) {
    return { modelSize: 0, mmprojSize: 0, draft: null, draftSize: 0, fileTotalSize: 0, kvSize: 0, batchSize: 0, runtimeSize: 0 };
  }
  return {
    modelSize: Number(selected.sizeGb || 0),
    mmprojSize: Number(selectedMmprojRow?.sizeGb || 0),
    draft: model.draft,
    draftSize: model.draft ? model.draft.gb : 0,
    fileTotalSize: model.filesGb,
    kvSize: model.kvGb,
    batchSize: model.batchGb, batchUnknown: model.batchUnknown,
    runtimeSize: model.totalGb,
  };
}

// How the weights divide between the cards and RAM — the figures the line above the tabs says and the placement map draws.
//
// The estimate above sums the WHOLE model and compares it to VRAM, which is only true when every layer is on a card.
// With a part in RAM — the thing that makes a 70B start on two cards — it reads "over" for a configuration that fits, and
// never says how much lands in RAM. llama.cpp decides that at load time from its own accounting; PlacementPlan
// (placement.js) predicts the same shape, and this reads it in the form's words. One plan for both: the map and the line
// above the tabs once kept two estimates of the same split, and they drifted.
export function offloadSplit(pfx = "") {
  const { selected } = selectedModelRows(pfx);
  const est = estimateRuntimeMemoryGb(pfx);
  // blockCount lives in ggufMeta, not on the row — reading it off the row gave 0, which this function treats as "layer count
  // unknown", so the split simply never appeared. A quiet nothing rather than a visible wrong number, which is the harder kind
  // to notice.
  const layers = Number(selected?.ggufMeta?.blockCount || 0);
  const raw = String(($(pfx + "N_GPU_LAYERS")?.value ?? state.config?.N_GPU_LAYERS ?? "").trim() || "auto").toLowerCase();
  const out = { layers, layersGpu: layers, vramGb: est.runtimeSize, ramGb: 0,
                mode: raw, partial: false, known: layers > 0, perGpu: [], autoLayers: layers };
  if (!selected || !layers || est.batchUnknown) return { ...out, known: false };
  // The plan the placement map draws, read from the same build by the same panel (placementPanelOf): one estimate of one split. The
  // room of each card is what it has FOR THIS CELL — what the cell already holds, if it runs, counts as free. The form's build cannot
  // be read (`cellModelOf`, placementPanelOf): what lands where is not known, and no split is claimed.
  const panel = cellModelOf(pfx) ? placementPanelOf(pfx) : null;
  if (!panel) return { ...out, known: false };
  const plan = panel.plan();
  // No card to place it on: every layer is the CPU's.
  if (!plan.cards.length) {
    return { ...out, layersGpu: 0, vramGb: 0, ramGb: est.fileTotalSize + est.kvSize, partial: true, autoLayers: 0 };
  }
  // An expert override the plan cannot count: no claim, rather than "0 layers on the cards".
  if (!plan.counted) return { ...out, known: false };
  // Where "auto" lands: llama.cpp's fitting, by the margins the cell names — and in a tensor split every layer, since llama.cpp
  // does not fit there ("llama_params_fit is not implemented for SPLIT_MODE_TENSOR"; measured, 42.5 GB of the 70B on two cards).
  out.autoLayers = panel.with(plan, { held: null, fixedLayers: null, parts: [] }).placed().layersOnCards;
  // "0" is the CPU: every layer in RAM. A number or "all" fixes the layers; "auto" is the fitting, unless something holds it.
  const placed = plan.placed();
  out.layersGpu = placed.layersOnCards;
  // Anything short of "every layer on the card" is worth saying, INCLUDING the case where nothing fits and the whole model
  // runs from RAM — which is the difference between fast and very slow.
  out.partial = out.layersGpu < layers;
  out.vramGb = placed.cards.reduce((sum, c) => sum + c.totalGb, 0);
  out.ramGb = placed.ram.totalGb;
  // Which card holds what: a card's GB is its weights PLUS its share of the cache and its part of the buffers.
  out.perGpu = placed.cards.map((c) => ({ index: c.index, name: c.name, layers: c.layers, gb: c.totalGb }));
  return out;
}

/** What the placement map knows of the model and the machine — the facts the map and offloadSplit both read: the model as the
 *  estimate weighs it (cellModelOf: its files, its KV cache and buffers, the layer and expert counts of its header and what its
 *  experts weigh — the bytes of its expert tensors, summed over a split model's parts by the controller — and its draft's part on
 *  the cards and in RAM), the picked cards with the room each has for this cell, the machine's RAM and cores, and the split mode. */
export function placementFacts(pfx = "") {
  const cpu = computeTargetCpu(pfx);
  const ramTotalGb = pfx === "tr-" ? Number(cpu?.ram?.totalGb || 0) : Number(state.memory?.totalMiB || 0) / 1024;
  const ramFreeGb = computeTargetRamGb(pfx);
  return {
    // No model chosen: nothing to place, and the map draws nothing.
    model: cellModelOf(pfx) || {},
    cards: computeSelectedGpus(pfx).map((g) => ({ index: Number(g.index), name: shortGpuName(g.name),
                                                  freeGb: cellFreeMiB(pfx, g) / 1024, totalGb: Number(g.memoryTotalMiB || 0) / 1024 })),
    // 0 is a machine that has not reported its RAM: not known, and no shortage is claimed of it.
    ramFreeGb: ramFreeGb > 0 ? ramFreeGb : null, ramTotalGb, cores: computeTargetCores(pfx),
    mode: new SplitMode(_roleText(pfx, AliasRoles.GPU_SPLIT_MODE)).value === "tensor" ? "tensor" : "layer",
  };
}

/** The build of form `pfx` as the placement reads and writes it — the map of the cards and RAM (PlacementPanel), the compute tiles
 *  (applyComputeTarget) and the split tile (applySplitMode): one hand for the three (#651 step 5, the coordinator's variant 1, point 3).
 *  A field as the form holds it: a box as "1"/"0", an input as its text. On the cell form's build on values a field its runner keeps a
 *  role in (`roleFields`) is the role's: read by the word of the values the form holds (`formFields`, CellFields.byRoles) and written into
 *  the value of the alias that holds the role (CellForm.write), never into the field the move left for the way back; the cards, the
 *  layers, the place's threads and the margins stay fields. A field is written as typing would be, its `input` and `change` told, or
 *  quietly for a writer that draws the form again itself (`quiet`). The roles written wait here until `flush` puts them into the values in
 *  one write — the form's listeners told once — and says what was not written (CellForm.unwrittenWords). A class, not the object of three
 *  functions it was: the roles waiting are its state, and `flush` takes them all on its way out. */
export class PlacementForm {
  constructor(pfx, { quiet = false } = {}) {
    this.pfx = pfx;
    this.quiet = quiet;
    this.roles = {};
    this.kept = CellFields.roleByField(_formRow(pfx));
  }

  /** Whether the build stands on values: the cell form holding values. */
  onValues() {
    return this.pfx === "tr-" && !!CELL_FORM.values;
  }

  /** The role field `key` keeps on a build on values; "" for any other field, and for every field of a build on fields. */
  roleOf(key) {
    return this.onValues() ? this.kept.get(key) || "" : "";
  }

  /** Why nothing can be written now, in the reader's words: the form holds values and the page has not read the aliases they are read by.
   *  No role can be said or placed then, and a writer writes nothing — not the fields alone, which would start another build than the
   *  one drawn: the cards picked, and their main card and split left as they were. "" when it can write. */
  blocked() {
    return this.onValues() && !CELL_FORM.catalog() ? CELL_FORM.unwrittenWords({ unread: true }) : "";
  }

  /** What field `key` says: a role written and not yet put into the values as written, a box by the controller's reading of one
   *  (CellFields.toggle); any other role by the values; a field by its input. A role is refused, not read, while the aliases are not
   *  read: an empty word there would say «the engine decides» of a build whose word is not known. No caller asks then —
   *  placementPanelOf gives no panel, and the tiles stop at `blocked` —, and one that would is told loudly. */
  get(key) {
    const role = this.roleOf(key);
    if (role && Object.hasOwn(this.roles, role)) {
      const word = this.roles[role];
      return toggleFields.includes(key) ? (CellFields.toggle(key, { [key]: word }) ? "1" : "0") : word;
    }
    if (role) {
      const fields = formFields(this.pfx);
      if (!fields) throw new Error(`PlacementForm: the role ${role} is read while the aliases are not read`);
      return fields.text(key);
    }
    const el = $(this.pfx + key);
    if (!el) return "";
    return el.type === "checkbox" ? (el.checked ? "1" : "0") : String(el.value ?? "");
  }

  /** Field `key` written `value`: a role's word kept for `flush` ("" takes the value away), a field's input written. */
  set(key, value) {
    const role = this.roleOf(key);
    if (role) {
      this.roles[role] = String(value ?? "");
      return;
    }
    const el = $(this.pfx + key);
    if (!el) return;
    if (el.type === "checkbox") el.checked = value === "1";
    else el.value = value;
    if (this.quiet) return;
    el.dispatchEvent?.(new Event("input", { bubbles: true }));
    el.dispatchEvent?.(new Event("change", { bubbles: true }));
  }

  /** The roles written put into the values the form holds in one write, and what was not written said (a toast). CellForm.write's
   *  answer; null with no role written. */
  flush() {
    const roles = this.roles;
    this.roles = {};
    if (!Object.keys(roles).length) return null;
    const said = CELL_FORM.write({ roles });
    const words = CELL_FORM.unwrittenWords(said);
    if (words) toast(words);
    return said;
  }

  /** A placement written (PlacementPanel): its roles put into the values (`flush`), and the parts of the form that read the build drawn
   *  again. */
  changed() {
    this.flush();
    syncFavoriteMirrors(this.pfx);
    renderModelInsight(this.pfx);
    renderCommandPreview(this.pfx);
  }
}

/** The placement panel of form `pfx`: its build read and written by its one hand (PlacementForm) over what the form knows of the model and
 *  the machine (placementFacts) — the plan the map draws and the split the line above the tabs says (offloadSplit), one reading. Null while
 *  the build cannot be read (`_formRoles`): what it takes and how it splits are not known then. A function, as this module's readings of
 *  the form are (scripts/check_oop_contract.py keeps memory.js on functions, under scripts/test_js_memory.py). */
export function placementPanelOf(pfx = "") {
  if (_formRoles(pfx) === null) return null;
  return new PlacementPanel({ form: new PlacementForm(pfx), facts: placementFacts(pfx) });
}

// FREE VRAM on a GPU (accounts for memory already in use by other processes): CardRoom's rule, which the machine page's
// bench reads too; a card that says nothing has nothing to give here.
export function gpuFreeMiB(row) {
  return CardRoom.freeMiB(row) ?? 0;
}

// What the cell this form edits holds on each card right now, MiB by card index (its slot's per-process GPU memory), and
// nothing while it does not run — a stopped cell's memory is already free. A change is applied by a restart, which gives
// that memory back before the cell asks again; so a cell that holds 41.7 GB of 55.8 is not "over VRAM" with 13.3 GB free
// (2026-10-17: the form of the running 70B said "won't fit" and planned 19 of its 80 layers for the very weights it held).
export function cellHolds(pfx) {
  const slot = _commandCellSlot(pfx);
  const live = !!slot && ["running", "warming"].includes(String(slot.phase || ""));
  const byCard = live
    ? Object.fromEntries(Object.entries(slot.gpuMem || {}).map(([index, mib]) => [String(index), Number(mib) || 0])) : {};
  return { live, byCard, totalGb: Object.values(byCard).reduce((a, mib) => a + mib, 0) / 1024 };
}

// The room a card has for THIS cell at its next start: what the card reports free, plus what the cell holds on it.
export function cellFreeMiB(pfx, gpu) {
  return gpuFreeMiB(gpu) + (cellHolds(pfx).byCard[String(gpu.index)] || 0);
}

// The cards the form's compute target picks (all of them while none is picked), as rows of the machine's report.
export function computeSelectedGpus(pfx) {
  const gpus = computeTargetGpus(pfx);
  const field = runnerRegistry().find((r) => r.id === _runnerOf(pfx))?.vramPlan?.deviceField;
  if (field) return new GpuSelection($(pfx + field)?.value, gpus).cards || [];
  const sel = computeSelectedGpuIdx(pfx);
  return (sel && sel.length) ? gpus.filter((g) => sel.includes(Number(g.index))) : gpus;
}

// `back(card)`: MiB to count as free on top of what the card reports — what the edited cell itself holds.
export function _vramFitFrom(gpus, runtimeSizeGb, back = () => 0) {
  const totalMiB = gpus.reduce((sum, g) => sum + Number(g.memoryTotalMiB || 0), 0);
  if (!runtimeSizeGb || !totalMiB) return { kind: "", html: `<b>n/a</b>` };
  // Compare against FREE VRAM, not total — a card may already host another model.
  const freeGb = gpus.reduce((sum, g) => sum + gpuFreeMiB(g) + back(g), 0) / 1024;
  const headroom = freeGb - runtimeSizeGb;
  const kind = headroom < -1 ? "bad" : headroom < 1 ? "warn" : "good";
  const label = headroom < -1 ? t("vramOver") : headroom < 1 ? t("vramNear") : t("vramOk");
  return {
    kind,
    html: `${pill(label, kind)} <b>${MachineSize.pageGb(runtimeSizeGb)}</b> / ${MachineSize.pageGb(freeGb)} free`,
  };
}

export function vramFit(runtimeSizeGb) {
  return _vramFitFrom(state.gpu?.gpus || [], runtimeSizeGb);
}

export function vramFitForPfx(runtimeSizeGb, pfx) {
  const held = cellHolds(pfx).byCard;
  return _vramFitFrom(computeSelectedGpus(pfx), runtimeSizeGb, (g) => held[String(g.index)] || 0);
}

export function ramFit(runtimeSizeGb) {
  const availableGb = Number(state.memory?.availableMiB || 0) / 1024;
  if (!runtimeSizeGb || !availableGb) return { kind: "", html: `<b>n/a</b>` };
  const headroom = availableGb - runtimeSizeGb;
  const kind = headroom < -1 ? "bad" : headroom < 1 ? "warn" : "good";
  const label = headroom < -1 ? t("ramOver") : headroom < 1 ? t("ramNear") : t("ramOk");
  return {
    kind,
    html: `${pill(label, kind)} <b>${MachineSize.pageGb(runtimeSizeGb)}</b> / ${MachineSize.pageGb(availableGb)}`,
  };
}

// ── Compute target (CPU vs GPU) ──────────────────────────────────────────────
// Friendly card view over the raw N_GPU_LAYERS / DEVICE / SPLIT_MODE / PLACE_THREADS
// fields. Multi-GPU ready: selected GPUs map to a CUDA device list (+ split-mode
// "layer"); CPU sets n-gpu-layers 0 and the place's threads to the host's available
// cores (placement.js ComputeFields — never THREADS, the operator's setting: issue #127).
// The cards edit the config's own fields, so the command builder, persistence and the
// remote payload read them as any other; a role of a build on values — the split, its
// proportions, the main card — goes into its values instead (PlacementForm, #651 step 5).
export function computeTargetGpus(pfx) {
  if (pfx === "tr-") return CELL_FORM.held.gpus || [];
  return (topology?.server?.gpus && topology.server.gpus.length) ? topology.server.gpus : (state.gpu?.gpus || []);
}
export function computeTargetCpu(pfx) {
  return pfx === "tr-" ? (CELL_FORM.held.cpu || {}) : (state.cpu || {});
}
export function computeTargetCores(pfx) {
  return ComputeFields.cores(computeTargetCpu(pfx));
}
export function computeTargetRamGb(pfx) {
  if (pfx === "tr-") {
    const ram = (CELL_FORM.held.cpu && CELL_FORM.held.cpu.ram) || {};
    const avail = Number(ram.totalGb || 0) - Number(ram.usedGb || 0);
    return avail > 0 ? avail : Number(ram.totalGb || 0);
  }
  return Number(state.memory?.availableMiB || 0) / 1024;
}
export function computeIsCpu(pfx) {
  const el = $(pfx + "N_GPU_LAYERS");
  const v = el ? el.value : (state.config?.N_GPU_LAYERS ?? "");
  return String(v).trim() === "0";
}
// Selected GPU indexes parsed from the DEVICE field ("CUDA0,CUDA1"). Empty
// DEVICE in GPU mode = all GPUs; CPU mode = none.
export function computeSelectedGpuIdx(pfx) {
  if (computeIsCpu(pfx)) return [];
  return PlacementPlan.devices($(pfx + "DEVICE")?.value, computeTargetGpus(pfx).map((g) => Number(g.index)));
}
export function applyComputeTarget(pfx, sel) {
  // The tiles write quietly and draw the form again themselves, below. A role of a build on values goes into its values, and while the
  // aliases they are read by are not read the tiles write nothing and say why (PlacementForm).
  const form = new PlacementForm(pfx, { quiet: true });
  const blocked = form.blocked();
  if (blocked) {
    toast(blocked);
    return;
  }
  if (sel.mode === "cpu") {
    for (const [key, value] of Object.entries(ComputeFields.cpu(computeTargetCores(pfx)))) form.set(key, value);
  } else {
    const all = computeTargetGpus(pfx).map((g) => Number(g.index));
    const idx = (sel.gpuIdx && sel.gpuIdx.length ? sel.gpuIdx : all).slice().sort((a, b) => a - b);
    // Writing 999 here meant "all layers on the GPU": every cell this tile touched had the engine's own spill-to-RAM turned off,
    // and an oversized model failed instead of running slowly. An exact number still works for pinning the split by hand.
    for (const [key, value] of Object.entries(ComputeFields.cards(idx, all))) form.set(key, value);
    // Pipeline by default on two cards or more (SplitMode.DEFAULT); a mode the
    // operator already chose survives re-picking a card, and brings its split
    // by the cards' sizes along when it cuts equal parts without one.
    const row = _formRow(pfx);
    const mode = new SplitMode(new SplitMode(_roleText(pfx, AliasRoles.GPU_SPLIT_MODE)).forCards(idx.length));
    form.set(AliasRoles.field(row, AliasRoles.GPU_SPLIT_MODE), mode.value);
    form.set(AliasRoles.field(row, AliasRoles.GPU_SPLIT_PROPORTIONS), mode.suggestedSplit(computeTargetGpus(pfx).filter((g) => idx.includes(Number(g.index)))
      .sort((a, b) => Number(a.index) - Number(b.index))));
  }
  form.flush();
  refreshComputeTarget(pfx);
  syncFavoriteMirrors(pfx);
  renderModelInsight(pfx);
  renderCommandPreview(pfx);
}
/** The split tile pressed on mode `split`: the mode written where the build keeps the role `gpu-split-mode`, and the split by the cards'
 *  sizes following it as long as the split is the one written for the mode before — an equal-parts mode gets it, the mode after it takes
 *  it back. A split the operator typed is theirs and stays whatever the tile says. A build on values by its roles (PlacementForm). False,
 *  nothing written and the reason said, while the aliases its values are read by are not read. A function beside applyComputeTarget, as
 *  the module's other writers of the form are. */
export function applySplitMode(pfx, split) {
  const form = new PlacementForm(pfx, { quiet: true });
  const blocked = form.blocked();
  if (blocked) {
    toast(blocked);
    return false;
  }
  const row = _formRow(pfx);
  const before = new SplitMode(_roleText(pfx, AliasRoles.GPU_SPLIT_MODE));
  const next = new SplitMode(split);
  form.set(AliasRoles.field(row, AliasRoles.GPU_SPLIT_MODE), next.value);
  const cards = computeSelectedGpus(pfx).slice().sort((a, b) => Number(a.index) - Number(b.index));
  const share = AliasRoles.field(row, AliasRoles.GPU_SPLIT_PROPORTIONS);
  if (share && ["", before.suggestedSplit(cards)].includes(String(_roleText(pfx, AliasRoles.GPU_SPLIT_PROPORTIONS) ?? "").trim())) {
    form.set(share, next.suggestedSplit(cards));
  }
  form.flush();
  refreshComputeTarget(pfx);
  syncFavoriteMirrors(pfx);
  renderCommandPreview(pfx);
  return true;
}
export function shortGpuName(name) {
  return String(name || "GPU").replace(/NVIDIA\s+GeForce\s+/i, "").replace(/NVIDIA\s+/i, "").trim() || "GPU";
}

// The machine's cards for a title: the card's name on a one-card machine (as it always was), "2 × RTX 3090" for
// twins and "RTX 3090 + RTX 5090" for two kinds — never the first card alone, which named a two-card machine
// after one of them (2026-10-17: the form of a machine with a 3090 and a 5090 said "NVIDIA GeForce RTX 3090").
export function machineGpuLabel(gpus) {
  const named = (gpus || []).filter((g) => g && g.name);
  if (named.length <= 1) return String(named[0]?.name || "");
  const counts = new Map();
  named.forEach((g) => counts.set(shortGpuName(g.name), (counts.get(shortGpuName(g.name)) || 0) + 1));
  return [...counts].map(([name, n]) => (n > 1 ? `${n} × ${name}` : name)).join(" + ");
}

// ── Unified compute target: one CPU/GPU/auto control for EVERY runner ─────────
// The launch device used to have two separate widgets — llama's rich CPU/GPU
// cards (writing N_GPU_LAYERS) and the command tab's auto/GPU/CPU tiles (writing
// ENV). They are one control now, sitting above MODEL_FILE. What each runner can
// target differs, so the unavailable tiles are disabled rather than hidden. The registry's row says which, by the words its package
// says (`[devices]`); no runner is named here — a list of ids was one more thing to forget, and a package added by a link is in no list:
//   gpuOnly      : GPU only  (Strata's one CUDA card, GR00T's CUDA policy, the voice servers, vLLM — it reserves VRAM by utilization —
//                  and whisper, whose server hardcodes device=cuda)
//   cpuOnly      : CPU only  (moonshine: its ONNX models have no GPU build)
//   autoDevice   : CPU + GPU + auto  (a custom command, the voice-clone TTS cell, which picks the card when it has the room and
//                  else the CPU)
//   the rest     : CPU + GPU  (what a package says when it says none of these: either device, the one the form pins — llama.cpp,
//                  transcribe.cpp's ggml, SeamlessM4T and NLLB, which take CUDA when they see a card; issue #363)
function _runnerOf(pfx) {
  const explicit = ($(pfx + "RUNNER")?.value || "").trim();
  if (explicit) return explicit;
  return cellRunnerId({ CELL_KIND: $(pfx + "CELL_KIND")?.value });
}
/** The input of form `pfx` the role `role` is typed into: the field its runner's row names for the role (AliasRoles, #650 step 3), the
 *  form's builds standing on fields. Null where its runner keeps the role in no field. A function beside `_runnerOf`, as the rest of
 *  this module's readings of the form are. */
function _roleInput(pfx, role) {
  const field = AliasRoles.field(_formRow(pfx), role);
  return field ? $(pfx + field) : null;
}
/** The registry row of the runner of form `pfx`; null for a runner the registry does not list. */
function _formRow(pfx) {
  return runnerRegistry().find((r) => r.id === _runnerOf(pfx)) || null;
}
/** `config` as every reader of a role in this module reads the build of form `pfx` (#651 step 5): the cell form's build on values with
 *  the role words of the values it holds laid over it (CellForm.rolesOf, the controller's `words_of`), any other build and any other form
 *  as it is. null while the cell form holds values and the page has not read the aliases: no role can be said then, and nothing is
 *  estimated — the form asks for them when it is filled and is drawn again when they come (CellForm.readAliases). */
function _formRoles(pfx, config = {}) {
  return pfx === "tr-" ? CELL_FORM.rolesOf(config) : config;
}
/** What the build of form `pfx` says for `role`: the word of its values on a build on values, the text of the input its runner keeps the
 *  role in on a build on fields ("" for none); null while no role of it can be said (`_formRoles`). */
function _roleText(pfx, role) {
  const laid = _formRoles(pfx);
  if (laid === null) return null;
  const roles = AliasRoles.of(_formRow(pfx), laid);
  return roles.onValues() ? roles.word(role) : String(_roleInput(pfx, role)?.value ?? "");
}
export function runnerDeviceCaps(runner) {
  const row = runnerRegistry().find((r) => r.id === runner);
  if (row?.gpuOnly) return { cpu: false, gpu: true, auto: false };
  if (row?.cpuOnly) return { cpu: true, gpu: false, auto: false };
  if (row?.autoDevice) return { cpu: true, gpu: true, auto: true };
  return { cpu: true, gpu: true, auto: false };
}
/** Where a stopped cell of `runner` computes when its config pins nothing: "gpu", "cpu" or "auto" — or "" for a runner the registry
 *  does not list, which is not told (a cell of an unknown runner is no GPU cell by guess). The board's card, its chip and its
 *  accent read it here, from the same row as the caps above: llama.cpp offloads, so a card; a package that says `devices.cpu_only`
 *  is the processor; one that says `devices.auto_device` picks at the start; any other package takes the card when it sees one
 *  (whisper, vLLM, transcribe.cpp, SeamlessM4T, NLLB — the translate cell was "auto" for want of its id in a list of ids, #416). */
export function runnerDefaultDevice(runner) {
  if (usesLlamaConfig(runner)) return "gpu";
  const row = runnerRegistry().find((r) => r.id === runner);
  if (!row) return "";
  if (row.cpuOnly) return "cpu";
  if (row.autoDevice) return "auto";
  return "gpu";
}
// llama edits N_GPU_LAYERS; the command-path runners pin the device in ENV,
// read through the caps above — so a runner with one device reports it whatever
// its ENV says. The caps are the one list of them: this function kept a second, and Strata was in neither.
export function currentComputeMode(pfx) {
  const runner = _runnerOf(pfx);
  const caps = runnerDeviceCaps(runner);
  if (usesLlamaConfig(runner)) return computeIsCpu(pfx) ? "cpu" : "gpu";
  // custom (and any other command runner): read the ENV pin
  const st = _envDeviceState($(pfx + "ENV")?.value || "", $(pfx + "COMMAND")?.value || "");
  return caps[st] ? st : (caps.auto ? "auto" : caps.gpu ? "gpu" : "cpu");
}
/** Where form `pfx` computes — the compute target's tiles and the new-cell wizard (add-model.js): {mode: "cpu" | "gpu",
 *  gpuIdx}. A llama.cpp form writes its layers, devices and split; any other runner its ENV pin. */
export function applyComputeMode(pfx, sel) {
  const runner = _runnerOf(pfx);
  if (usesLlamaConfig(runner)) { applyComputeTarget(pfx, sel); return; }
  const field = runnerRegistry().find((r) => r.id === runner)?.vramPlan?.deviceField;
  if (field) {
    if (pfx === "tr-" && sel.mode === "gpu") {
      CELL_FORM.set(field, GpuSelection.field((sel.gpuIdx || []).slice().sort((a, b) => a - b)));
    }
    refreshComputeTarget(pfx);
    return;
  }
  // command-path: device lives in ENV (TTS_DEVICE / CUDA_VISIBLE_DEVICES)
  const env = $(pfx + "ENV");
  if (env) env.value = _applyDeviceToEnv(env.value, sel.mode);
  const devSel = $(pfx + "CELL_DEVICE");
  if (devSel) devSel.value = sel.mode;
  refreshComputeTarget(pfx);
  renderCommandPreview(pfx);
}
// Keeps the multi-GPU dropdown open across the re-render each toggle triggers.
let _computeGpuDdOpen = false;

// ── Where the weights go when the model is bigger than the card ──────────────
// The layer split was a text field holding "auto", "all" or a number, in a tab,
// which is a fine place to keep a value and a poor place to make a decision:
// the operator had to know the model's layer count, do the division, and get no
// feedback until the cell either started or did not. This is the same three-tile
// shape as the compute target, plus a slider for the one case where a number is
// genuinely the answer — with both totals live, because the question people
// actually ask is "how much lands in RAM", not "how many layers".
//
// It appears only when the model does NOT fit the card: with room to spare the
// split is not a decision worth putting on screen.
// formatSizeGb renders 0 as "n/a" — right for a size nobody measured, wrong
// here, where zero layers on the card is a measured fact and the whole point of
// the line. "n/a VRAM + 28.3 GB RAM" reads as a gap in the estimate rather than
// as "none of it is on the GPU".
// The sentence under the bar. Two cards get named individually — "19.4 GB
// VRAM" across a 5090 and a 3090 is not an answer to "will it fit", since the
// halves are not interchangeable.
// The placement map of a llama.cpp cell on the cards (placement.js): where the model lives, a handle per card for how much of
// it the model may take, what that leaves in RAM. It replaced the "auto / all on GPU / manual" tiles (2026-10-24): those moved
// one layer count, and the owner asked for the cards and RAM by name — "fill the 5090, all or part of the 3090, something in
// RAM". Nothing for a CPU cell, another runner, or the row split, which this llama.cpp's NVIDIA build cannot start (the split
// tile says so).
export function refreshPlacementMap(pfx) {
  mountPlacementMap(pfx, $(pfx + "placementMap"));
}

/** The placement map of form `pfx` drawn in `box`: the dialog's own, or the cell window's Memory tab (cell-settings.js), each
 *  reading and writing the same fields. False, and the box emptied, for a cell that has none, and while the form's build cannot be read
 *  (`_roleText`: neither its split nor what it takes is known then). */
export function mountPlacementMap(pfx, box) {
  if (!box) return false;
  const runner = _runnerOf(pfx);
  const split = _roleText(pfx, AliasRoles.GPU_SPLIT_MODE);
  const panel = usesLlamaConfig(runner) && !computeIsCpu(pfx) && split !== null && new SplitMode(split).value !== "row"
    ? placementPanelOf(pfx) : null;
  if (!panel) {
    box.innerHTML = "";
    return false;
  }
  panel.mount(box);
  return true;
}

export function refreshComputeTarget(pfx) {
  const box = $(pfx + "computeTarget");
  if (!box) return;
  const runner = _runnerOf(pfx);
  const caps = runnerDeviceCaps(runner);
  const mode = currentComputeMode(pfx);
  const gpus = computeTargetGpus(pfx);
  const isLlama = usesLlamaConfig(runner);
  const row = runnerRegistry().find((r) => r.id === runner);
  const field = row?.vramPlan?.deviceField;
  const selection = field ? new GpuSelection($(pfx + field)?.value, gpus) : null;
  const unavailable = selection?.explicit && selection.indices === null;
  const sel = new Set(selection ? selection.indices || [] : isLlama && !computeIsCpu(pfx) ? computeSelectedGpuIdx(pfx) : []);
  const cores = computeTargetCores(pfx);
  const ramGb = computeTargetRamGb(pfx);
  const na = t("computeUnavailable");
  // One row: icon + NAME + the primary detail (cores/GB, card name, "probe at
  // start") + the secondary note, all inline; the check floats to the far right.
  // The full label goes on the button's title= so hovering reveals whatever the
  // one-line tile had to ellipsise (long specs, long translations).
  // Same repeated-element shape as the runner tabs: one hook, told apart by
  // data-t-id, and the `disabled` attribute left on the tiles this runner
  // cannot use — which is the state worth asserting, since it changes with
  // the runner.
  const tHook = "cell-remote-compute";
  const card = (active, disabled, attrs, icon, title, main, sub) =>
    `<button type="button" class="compute-card${active ? " active" : ""}${disabled ? " disabled" : ""}" ${disabled ? "disabled" : ""} title="${escapeHtml([title, main, sub].filter(Boolean).join(" · "))}" ${attrs}>
      <span class="compute-card-head"><span class="compute-card-icon" aria-hidden="true">${icon}</span><span class="compute-card-name">${escapeHtml(title)}</span>${main ? `<span class="compute-card-main">${escapeHtml(main)}</span>` : ""}${sub ? `<span class="compute-card-sub">${escapeHtml(sub)}</span>` : ""}${active ? `<span class="compute-card-check" aria-hidden="true">${CaravanIcon.html("selected")}</span>` : ""}</span>
    </button>`;
  const cpuCard = card(mode === "cpu" && caps.cpu, !caps.cpu, `data-compute="cpu" data-t="${tHook}" data-t-id="cpu"`,
    CaravanIcon.html("cpu"), "CPU", `${cores} ${t("computeCores")}${ramGb ? ` · ${ramGb.toFixed(0)} ${MachineSize.pageUnit}` : ""}`,
    caps.cpu ? t("computeCpuSub") : na);
  // GPU: ONE summary tile. A multi-GPU host picks its cards in the sub-picker
  // below (chips, or a checklist dropdown for many), keeping CPU/GPU/auto a clean
  // three-tile row. Off GPU-mode the tile previews "all cards" as the default.
  const multi = (isLlama && gpus.length > 1) || (selection && (gpus.length > 1 || selection.explicit));
  // A runner that runs on ONE card (the registry's oneCard) on a machine with several asks which one: the chips
  // below write the pin into its ENV, and the tile says the card the pin names. Without them the cell took card 0
  // whatever it needed, and a 31 GB server was refused by a 24 GB card with no way to choose the other (2026-10-17).
  const oneCardPick = !isLlama && gpus.length > 1 && !!row?.oneCard;
  const pinnedCard = oneCardPick ? CardPin.card($(pfx + "ENV")?.value || "") : "";
  const allIdx = gpus.map((g) => Number(g.index));
  const shownSel = mode === "gpu" ? [...sel].sort((a, b) => a - b) : allIdx;
  let gpuCards;
  if (multi) {
    const vramSel = gpus.filter((g) => shownSel.includes(Number(g.index)))
      .reduce((s, g) => s + Number(g.memoryTotalMiB || 0) / 1024, 0);
    const allOn = selection ? !selection.explicit : shownSel.length === gpus.length;
    gpuCards = card(mode === "gpu" && caps.gpu, !caps.gpu, `data-compute="gpu" data-t="${tHook}" data-t-id="gpu"`,
      CaravanIcon.html("gpu"), "GPU", unavailable ? t("computeGpuSelectionUnavailable") : `${shownSel.length}/${gpus.length} · ${vramSel.toFixed(1)} ${MachineSize.pageUnit}`,
      allOn ? t("computeGpuAll") : shownSel.map((i) => `GPU${i}`).join(" + "));
  } else if (gpus.length > 1 && CardShare.of(pfx)?.cards.length) {
    // An engine that takes a share of its cards has no chips: its field of cards (vLLM's TENSOR_PARALLEL) says how many, so the tile
    // says which ones that is — it named card 0 alone.
    const taken = CardShare.of(pfx).cards;
    const gb = taken.reduce((s, g) => s + Number(g.memoryTotalMiB || 0) / 1024, 0);
    gpuCards = card(mode === "gpu" && caps.gpu, !caps.gpu, `data-compute="gpu" data-t="${tHook}" data-t-id="gpu"`,
      CaravanIcon.html("gpu"), "GPU", `${taken.length}/${gpus.length} · ${gb.toFixed(1)} ${MachineSize.pageUnit}`,
      caps.gpu ? (taken.length === gpus.length ? t("computeGpuAll") : taken.map((g) => `GPU${g.index}`).join(" + ")) : na);
  } else {
    // A one-card runner's tile shows the card its pin names (card 0 while nothing is pinned, as the server reads it).
    const g0 = (oneCardPick && gpus.find((g) => String(g.index) === pinnedCard)) || gpus[0];
    const vram = Number(g0?.memoryTotalMiB || 0) / 1024;
    gpuCards = card(mode === "gpu" && caps.gpu, !caps.gpu, `data-compute="gpu" data-t="${tHook}" data-t-id="gpu"`,
      CaravanIcon.html("gpu"), "GPU", g0 ? shortGpuName(g0.name) : "GPU",
      caps.gpu ? (vram ? `${MachineSize.pageGb(vram)} VRAM` : t("computeGpuSub")) : na);
  }
  const autoCard = card(mode === "auto" && caps.auto, !caps.auto, `data-compute="auto" data-t="${tHook}" data-t-id="auto"`,
    CaravanIcon.html("auto"), t("computeAuto"), t("computeAutoMain"), caps.auto ? t("computeAutoSub") : na);
  // Sub-picker for which cards: chips up to 4, a custom checklist dropdown for 5+.
  // Only while GPU is the active mode. Each toggle edits the CUDA device set.
  let subPicker = "";
  if (multi && mode === "gpu") {
    const allOn = selection ? !selection.explicit : shownSel.length === gpus.length;
    const rows = gpus.map((g) => {
      const i = Number(g.index);
      const vram = Number(g.memoryTotalMiB || 0) / 1024;
      return { i, on: sel.has(i), spec: `${shortGpuName(g.name)}${vram ? ` · ${vram.toFixed(1)} ${MachineSize.pageUnit}` : ""}` };
    });
    if (gpus.length >= 5) {
      const summary = allOn ? t("computeGpuAll") : shownSel.map((i) => `GPU${i}`).join(" + ");
      subPicker = `<details class="compute-gpu-dd"${_computeGpuDdOpen ? " open" : ""}>`
        + `<summary class="compute-gpu-dd-sum">${escapeHtml(summary)}<span class="compute-gpu-dd-caret" aria-hidden="true">${CaravanIcon.html("down")}</span></summary>`
        + `<div class="compute-gpu-dd-panel">`
        + rows.map((r) => `<button type="button" class="compute-gpu-dd-row${r.on ? " on" : ""}" data-gpu="${r.i}"><span class="compute-gpu-box" aria-hidden="true">${r.on ? CaravanIcon.html("selected") : ""}</span><span class="compute-gpu-dd-name">GPU${r.i}</span><span class="compute-gpu-dd-vram">${escapeHtml(r.spec)}</span></button>`).join("")
        + `<div class="compute-gpu-dd-div"></div>`
        + `<button type="button" class="compute-gpu-dd-row${allOn ? " on" : ""}" data-gpu-all="1"><span class="compute-gpu-box" aria-hidden="true">${allOn ? CaravanIcon.html("selected") : ""}</span><span class="compute-gpu-dd-name">${escapeHtml(t("computeGpuAll"))}</span></button>`
        + `</div></details>`;
    } else {
      subPicker = `<div class="compute-gpu-chips">`
        + rows.map((r) => `<button type="button" class="compute-gpu-chip${r.on ? " on" : ""}" data-gpu="${r.i}">${r.on ? `${CaravanIcon.html("selected")} ` : ""}GPU${r.i}<span class="compute-gpu-chip-m">${escapeHtml(r.spec)}</span></button>`).join("")
        + `<button type="button" class="compute-gpu-chip${allOn ? " on" : ""}" data-gpu-all="1">${escapeHtml(t("computeGpuAll"))}</button>`
        + `</div>`;
    }
  }
  // One card to pick, not a set: the chips of a one-card runner, each writing its card as the pin.
  if (oneCardPick && mode === "gpu") {
    subPicker = `<div class="compute-gpu-chips">`
      + gpus.map((g) => {
        const i = Number(g.index);
        const vram = Number(g.memoryTotalMiB || 0) / 1024;
        const on = String(i) === pinnedCard;
        return `<button type="button" class="compute-gpu-chip${on ? " on" : ""}" data-pin-card="${i}" data-t="cell-remote-card" data-t-id="${i}">`
          + `${on ? `${CaravanIcon.html("selected")} ` : ""}GPU${i}<span class="compute-gpu-chip-m">${escapeHtml(`${shortGpuName(g.name)}${vram ? ` · ${vram.toFixed(1)} ${MachineSize.pageUnit}` : ""}`)}</span></button>`;
      }).join("")
      + `</div>`;
  }
  // How the picked cards divide the model — shown only once TWO or more are
  // actually selected. With one card there is nothing to divide and the flag
  // changes nothing, and a control that changes nothing is worse than none:
  // the operator reads it as a setting that did not take effect. Nor while the form's build cannot be read (`_roleText`): a mode lit
  // then would be a guess.
  const split = _roleText(pfx, AliasRoles.GPU_SPLIT_MODE);
  const splitRow = (isLlama && multi && mode === "gpu" && shownSel.length > 1 && split !== null)
    ? new SplitMode(split).html("cell-remote-split")
    : "";
  box.innerHTML = `<div class="compute-label">${t("computeTarget")}</div><div class="compute-cards">${cpuCard}${gpuCards}${autoCard}</div>${subPicker}${splitRow}`;
  refreshPlacementMap(pfx);
  box.querySelectorAll(".compute-card:not(.disabled)").forEach((btn) => btn.addEventListener("click", () => {
    const kind = btn.dataset.compute;
    if (kind === "gpu" && mode === "gpu") return;   // already GPU — the sub-picker owns the card choice
    applyComputeMode(pfx, { mode: kind });          // GPU (from cpu/auto) defaults to all cards
  }));
  // Sub-picker toggles: flip one card in/out of the CUDA device set (never empty).
  box.querySelectorAll("[data-gpu]").forEach((btn) => btn.addEventListener("click", (e) => {
    e.preventDefault();
    const gi = Number(btn.dataset.gpu);
    const cur = new Set(sel);
    if (cur.has(gi)) cur.delete(gi); else cur.add(gi);
    if (!cur.size) cur.add(gi);
    _computeGpuDdOpen = true;
    applyComputeMode(pfx, { mode: "gpu", gpuIdx: [...cur] });
  }));
  box.querySelectorAll("[data-gpu-all]").forEach((btn) => btn.addEventListener("click", (e) => {
    e.preventDefault();
    _computeGpuDdOpen = true;
    applyComputeMode(pfx, { mode: "gpu" });          // empty DEVICE = every card
  }));
  box.querySelectorAll("[data-pin-card]").forEach((btn) => btn.addEventListener("click", (e) => {
    e.preventDefault();
    const env = $(pfx + "ENV");
    if (env) env.value = CardPin.write(env.value, btn.dataset.pinCard);
    refreshComputeTarget(pfx);                       // the tile, the chips and the aside follow the pin
    renderCommandPreview(pfx);
  }));
  box.querySelectorAll("[data-split]").forEach((btn) => btn.addEventListener("click", (e) => {
    e.preventDefault();
    applySplitMode(pfx, btn.dataset.split);
  }));
  const dd = box.querySelector(".compute-gpu-dd");
  if (dd) dd.addEventListener("toggle", () => { _computeGpuDdOpen = dd.open; });
  // The aside's host picture depends on the same inputs (host, device, runner).
  refreshAsidePanels(pfx);
}
// VRAM/RAM headroom for the form's memory estimate, honoring the compute target.
export function ramFitForPfx(runtimeSizeGb, pfx) {
  const availableGb = computeTargetRamGb(pfx);
  if (!runtimeSizeGb || !availableGb) return { kind: "", html: `<b>n/a</b>` };
  const headroom = availableGb - runtimeSizeGb;
  const kind = headroom < -1 ? "bad" : headroom < 1 ? "warn" : "good";
  const label = headroom < -1 ? t("ramOver") : headroom < 1 ? t("ramNear") : t("ramOk");
  return { kind, html: `${pill(label, kind)} <b>${MachineSize.pageGb(runtimeSizeGb)}</b> / ${MachineSize.pageGb(availableGb)}` };
}

// What each runner puts on the shared estimate bar, GB, by what its registry row says — no runner is named here. llama sums its own
// files + KV + batch; the others cannot use that math, so each contributes the number that actually predicts ITS failure:
//   a fixed figure  the plan's (GR00T's policy and the voice servers, measured by their servers).
//   a share   an engine whose row says a share of each card (vLLM's GPU_MEMORY_UTILIZATION, CardShare) reserves it × the WHOLE card
//             at startup no matter what the model weighs — that reservation is what starves neighbouring cells, so it is what we plot.
//   the rest  what its model weighs in the library (ServedModel): whisper's folder of its size, NLLB's of its repository,
//             transcribe.cpp's GGUF, an engine added by link and its file. null where the library holds no size of it — a model it
//             has not, an engine that names none of it (a command of the operator's own) — which the bar says as not known: a 0 drew a
//             cell that takes nothing, and the page's own figures (whisper's table of sizes, moonshine's 250 MB) stood for models the
//             library may not hold at all (#418). The measure of the assembly's last run would come first, and the controller says none
//             (#415 was closed so).
// A runner whose plan takes the free VRAM of its card (Strata's, FreeVramStart, placement.js) is drawn from that plan in
// refreshAsidePanels; a start it cannot place — a pin to a card the machine has not — reserves nothing there: 0, never its model's size.
export function computeFitRuntimeGb(pfx = "") {
  const runner = _runnerOf(pfx);
  const fixedGb = runnerFixedVramGb(runner);
  if (fixedGb > 0) return fixedGb;
  // A build whose roles cannot be said (the aliases unread for the values the form holds, `_formRoles`) has no figure: null, not known.
  if (_formRoles(pfx) === null) return null;
  if (usesLlamaConfig(runner)) return estimateRuntimeMemoryGb(pfx).runtimeSize;
  const share = CardShare.of(pfx);
  if (share) return share.totalGb;
  const row = runnerRegistry().find((r) => r.id === runner) || null;
  if (row?.vramPlan?.takesFree) return 0;
  const gb = Number(ServedModel.of(pfx, row)?.sizeGb);
  return gb > 0 ? gb : null;
}

/** The library's row of the model the cell of form `pfx` serves, by its runner's registry row: one rule for every engine, the share's
 *  weights and the estimate of the rest. The row's model field says which model (`modelField`: vLLM's `VLLM_MODEL`, whisper's size).
 *  On another machine than the controller's `MODEL_FILE` may name anything: a check on the owner's machine said 36.6 GB of a 2 GB
 *  checkpoint, the weight of the first file in the list. */
export class ServedModel {
  /** The row, or null: no row of the library is it, or nothing names one. A field whose words its package's table of models lists
   *  (`table`, #437) names the folder its word names by the table's rule (ModelTable.choose, #440) — the table's default for an empty
   *  field; a repository it does not list, where the table says where such a one lies (NLLB's `unlistedVariant`); the directory said,
   *  where the field names one; nothing for a word the table does not take. Any other field names the file or the folder by its place
   *  among the models, or by the path under them on the controller's machine. An empty one leaves the form's pick, unless the engine
   *  ignores the picker (`sharedPicker: "ignored"`: a command of the operator's own, an engine of its own models) — what the hidden
   *  picker holds is no model of its. A runner the registry does not list is not told. */
  static of(pfx, row) {
    if (!row) return null;
    return ServedModel.resolve(row, row.modelField && $(pfx + row.modelField)?.value, () => selectedModelRows(pfx).selected || null);
  }

  /** The form and a stopped cell read the same model field, table and picker policy. */
  static resolve(row, value, picked) {
    const said = String(value || "").trim().replace(/\/+$/, "");
    const table = ModelTable.of(row);
    if (table) {
      const chosen = table.choose(said);
      return ServedModel.at(chosen?.entry?.path || chosen?.directory || "");
    }
    if (said) return ServedModel.at(said);
    return row.sharedPicker === "ignored" ? null : picked();
  }

  /** The row of the library at `place` — a folder (state.artifacts) or a file (the form's list of models) — or null. */
  static at(place) {
    if (!place) return null;
    const rows = [...(state.artifacts || []), ...modelsByPath().values()];
    return rows.find((one) => !!one?.path && (place === one.path || place.endsWith(`/${one.path}`))) || null;
  }
}
// An engine that takes a share of each card it uses: its package says `[memory] rule = "share"`, which the registry's row tells the page as
// `vramPlan.share` (#411) — vLLM's, and any engine linked so. Which cards it takes and what it asks of each, by one rule for every such
// engine (#417: the page knew it as vLLM's own class, by the id). The server's rule (runner.py vram_reservation) is the share × the card's
// memory on the ONE card a single-card start lands on (the ENV's pin, else card 0) and nothing for a start over several cards ("vLLM places
// itself"); the form drew the share × EVERY card of the machine for both. So a 25.7 GB checkpoint on the default TENSOR_PARALLEL of 1 showed
// a comfortable "50.3 GB of 55.8" for a start whose weights do not fit one 24 GB card at all (2026-10-17: the Qwen3-Omni AWQ the owner asked
// to see on two cards). Here the cards are the first of them its field of cards names (vLLM numbers the visible cards from 0), each asked the
// share × its memory, and the weights — when the picker names a checkpoint — are cut evenly over them and held against what a card may give.
// It reads a build by role (AliasRoles, #650 step 3): a build on fields in the fields its row names for each role (`roleFields`), a build on
// values in the role words laid on it. A role its engine keeps in no field, or no alias holds, says nothing — its own share, one card,
// nothing left in RAM, and words that name no field.
export class CardShare {
  /** What a card keeps for the activations and the CUDA graphs, GB: the weights must leave this much of the reservation. */
  static MARGIN_GB = 1;

  /** The roles it reads (contract/alias_roles.json), by the name each goes under here. */
  static ROLES = { share: AliasRoles.GPU_MEMORY, cards: AliasRoles.TENSOR_PARALLEL, offload: AliasRoles.CPU_OFFLOAD, window: AliasRoles.CONTEXT,
                   cache: AliasRoles.KV_CACHE };

  /** The share of each card its registry row says the engine takes, or null: a row that says none takes no share. */
  static said(row) {
    const share = Number(row?.vramPlan?.share);
    return share > 0 && share <= 1 ? share : null;
  }

  /** The field a build on fields of its row keeps each role in, "" where it keeps it in none: {share, cards, offload, window, cache}. */
  static fieldsOf(row) {
    return Object.fromEntries(Object.entries(CardShare.ROLES).map(([name, role]) => [name, AliasRoles.field(row, role)]));
  }

  /** Whether a type of the cache holds it in 8 bits (fp8 and its kinds): half of what the model's own 16-bit numbers take. */
  static isEightBit(cacheType) {
    return String(cacheType || "").trim().toLowerCase().startsWith("fp8");
  }

  /** The value of its cache's role that holds the cache in 8 bits: the first of the choices the alias holding the role lists on engine ID
   *  `number` of `catalog` (an AliasCatalog) that does — vLLM's `fp8`, another engine's `fp8_e5m2`. "" where no alias holds the role on
   *  the ID, its command there lists no values (a value of free text) or none of 8 bits, and while the aliases are not read: the page
   *  does not advise a value the engine may refuse. The role is the one link of a field and an alias (#651 step 5.4c): the meanings of
   *  the dictionary are no part of it. */
  static eightBitOf(catalog, number) {
    const choices = AliasRoles.holderOf(catalog, number, CardShare.ROLES.cache)?.commands?.[String(number || "")]?.choices;
    return String((Array.isArray(choices) ? choices : []).find((value) => CardShare.isEightBit(value)) || "");
  }

  /** The start the form `pfx` holds; null where its runner's row says no share, and while the form's build cannot be read. A build on
   *  values by the words of its values (`_formRoles`, #651 step 5), not by the fields its move left. */
  static of(pfx) {
    const row = _formRow(pfx);
    if (CardShare.said(row) === null) return null;
    const config = Object.fromEntries(Object.values(CardShare.fieldsOf(row)).filter(Boolean).map((key) => [key, $(pfx + key)?.value]));
    const laid = _formRoles(pfx, { ...config, ENV: $(pfx + "ENV")?.value });
    if (laid === null) return null;
    // The model it serves, as the library holds it (ServedModel): not in the library, no figures rather than another model's.
    const model = ServedModel.of(pfx, row);
    return CardShare.from(row, laid, computeTargetGpus(pfx), Number(model?.sizeGb || 0), model || {}, pfx === "tr-" ? CELL_FORM.engineId() : "");
  }

  /** The same out of a cell's config as it is stored, by its runner's registry row, the machine's cards and what its checkpoint weighs, GB:
   *  the machine page's bench reads a stopped cell so (topology-nodes.js), by one rule with the form. null where the row says no share.
   *  `number`: the engine ID the build is kept on; "" where it says none — a launch to be, a new build —, which goes on its engine's
   *  first ID, as the controller gives it (AliasCatalog.buildId). */
  static from(row, config, gpus, weightsGb = 0, model = {}, number = "") {
    const own = CardShare.said(row);
    if (own === null) return null;
    const fields = CardShare.fieldsOf(row);
    const roles = AliasRoles.of(row, config);
    const kept = (name) => roles.raw(CardShare.ROLES[name]);
    const raw = String(kept("cards") ?? "").trim();
    const tp = /^\d+$/.test(raw) && Number(raw) > 1 ? Number(raw) : 1;
    const util = Number(kept("share")) || own;
    const sorted = (gpus || []).slice().sort((a, b) => Number(a.index) - Number(b.index));
    const pin = CardPin.card(config?.ENV || "");
    const cards = tp > 1 ? sorted.slice(0, tp) : sorted.filter((g) => String(g.index) === pin);
    const offload = Number(kept("offload"));
    const place = new CardShare(tp, util, cards, sorted.length, Number(weightsGb) || 0, offload > 0 ? offload : 0);
    place.kvGb = CardShare.kvGbOf(kept("window"), kept("cache"), model, tp);
    // The checkpoint's config.json says how many experts a layer routes among (0: none); a row that does not say leaves it unknown.
    place.experts = Number.isInteger(model?.expertCount) ? model.expertCount : null;
    place.engine = EngineWords.label(row, lang, t);
    place.fields = fields;
    // The words name each role as the operator sees it, as the controller's refusals do (`BuildRoles::said_as`): its field on a build on
    // fields, its name on a build on values — whose form shows no field.
    place.said = roles.onValues()
      ? Object.fromEntries(Object.entries(CardShare.ROLES).map(([name, role]) => [name, roles.held(role) ? AliasRoles.name(role, t) : ""]))
      : fields;
    const catalog = CELL_FORM.catalog();
    place.eightBit = CardShare.eightBitOf(catalog, catalog?.buildId(number, row?.id) || "");
    // A role no alias holds on a build on values is reckoned as an empty field above and named under the bar (#650). On a build on fields
    // a role its engine keeps in no field is that engine's own lack, which the bar has always reckoned in silence.
    place.unheld = roles.onValues() ? roles.unheld(Object.values(CardShare.ROLES)) : [];
    return place;
  }

  /** What one request of the longest length takes of KV cache on each card, GB: the `length` its field of the window asks, else the one the
   *  model was trained with, which is what the engine takes then. 0 when the checkpoint does not say what a token weighs. An 8-bit cache (its
   *  field of the cache's type says fp8 or a kind of it) takes half of what the model's own 16-bit numbers would. */
  static kvGbOf(length, cacheType, model, tp) {
    const perToken = Number(model?.kvPerToken) || 0;
    const tokens = Number(length) || Number(model?.contextLength) || 0;
    const shrink = CardShare.isEightBit(cacheType) ? 2 : 1;
    return perToken > 0 && tokens > 0 ? (perToken * tokens) / shrink / tp / 2 ** 30 : 0;
  }

  constructor(tp, util, cards, machineCards, weightsGb, offloadGb = 0) {
    this.kvGb = 0;   // what the start's longest request takes on each card (CardShare.kvGbOf)
    this.experts = null;   // the experts a layer of its model routes among: 0 none, null not known
    this.engine = "";   // the engine's name, as its row says it (EngineWords)
    this.fields = CardShare.fieldsOf(null);   // the field of each meaning, "" where its row carries none
    this.said = this.fields;   // the word the line names each role by: its field, or its name on a build on values ("" for none)
    this.eightBit = "";   // the value of its cache's role that holds the cache in 8 bits, "" where its holder lists none (CardShare.eightBitOf)
    this.unheld = [];   // the roles it reckoned as an empty field, no alias holding them on a build on values (#650)
    this.tp = tp;
    this.util = util;
    this.cards = cards;
    this.machineCards = machineCards;
    this.weightsGb = weightsGb;
    this.offloadGb = offloadGb;   // its field of the weights in RAM: what of each card's weights stays there and comes to it for every pass
  }

  /** What it asks of each card it takes, GB. A single card is asked the share × its memory. Workers over several cards size ONE KV
   *  cache, the smallest any of them can hold, so every card takes what the smallest asks of it (measured on a 24.6 and a
   *  32.6 GB card at 0.9: 22.8 and 23.2 GB held — not 22.1 and 29.3). */
  get perCardGb() {
    const totals = this.cards.map((g) => Number(g.memoryTotalMiB || 0) / 1024);
    const basis = this.tp > 1 && totals.length ? Math.min(...totals) : null;
    return totals.map((gb) => this.util * (basis ?? gb));
  }
  get totalGb() { return this.perCardGb.reduce((sum, gb) => sum + gb, 0); }
  get indexes() { return this.cards.map((g) => Number(g.index)); }

  /** The weights one card holds at a time, GB: its cut of them less what stays in RAM. */
  get weightsOnCardGb() {
    return Math.max(0, this.weightsGb / this.tp - this.offloadGb);
  }

  /** What of the weights stays in RAM on all the cards it takes, GB. It offloads what there is: no more than the card's cut of the
   *  weights, when their size is known. */
  get ridesGb() {
    const each = this.weightsGb > 0 ? Math.min(this.offloadGb, this.weightsGb / this.tp) : this.offloadGb;
    return each * (this.tp > 1 ? this.tp : 1);
  }

  /** How much of the weights of a card must stay in RAM for the rest to fit its share, GB, in half gigabytes: 0 when they fit, or when
   *  their size or the card is not known. */
  get offloadNeededGb() {
    if (!(this.weightsGb > 0) || !this.cards.length) return 0;
    const over = this.weightsGb / this.tp - (Math.min(...this.perCardGb) - CardShare.MARGIN_GB);
    return over > 0 ? Math.ceil(over * 2) / 2 : 0;
  }

  /** Whether the weights, cut evenly over its cards, leave less than the margin on any card the start takes. Not known — false — while
   *  no checkpoint is named (a hand-typed repo id has no size here) or no card is. */
  get weightsOver() {
    if (!(this.weightsGb > 0) || !this.cards.length) return false;
    return this.perCardGb.some((budget) => this.weightsOnCardGb > budget - CardShare.MARGIN_GB);
  }

  /** Whether one request of the longest length does not fit what the weights leave: the engine refuses to start then, in its own words,
   *  after minutes of loading. Not known — false — while the checkpoint does not say what a token weighs or no card is named. */
  get kvOver() {
    if (!(this.kvGb > 0) || !this.cards.length) return false;
    return this.perCardGb.some((budget) => this.weightsOnCardGb + CardShare.MARGIN_GB + this.kvGb > budget);
  }

  /** How fast it can answer at best as laid out, and with every weight on its cards (DecodeSpeed); null when a figure is not known. */
  get speed() {
    return DecodeSpeed.of({ cards: this.cards, weightsGiB: this.weightsGb, ridesGiB: this.offloadGb, experts: this.experts });
  }

  /** The line under the estimate bar, when there is something to say: the verdict, and the roles it reckoned with no alias holding them. */
  note() {
    return [this.verdict(), AliasRoles.unheldWords(this.unheld, t)].filter(Boolean).join(" ");
  }

  /** The verdict of the line. It names the engine, and its advice names the fields its row carries and the value the holder of its cache's
   *  role lists on its engine ID: a build without the field or the value a piece of advice would name gets the fact alone, not a field
   *  or a value of another engine. */
  verdict() {
    const budget = Math.min(...this.perCardGb);
    if (this.weightsOver) {
      const said = { weights: MachineSize.pageGb(this.weightsOnCardGb * this.tp), budget: MachineSize.pageGb(budget), engine: this.engine };
      return this.said.cards ? t("shareWeightsOver", { ...said, field: this.said.cards }) : t("shareWeightsOverCard", said);
    }
    if (this.kvOver) {
      const said = { kv: MachineSize.pageGb(this.kvGb), left: MachineSize.pageGb(Math.max(0, budget - this.weightsOnCardGb - CardShare.MARGIN_GB)), engine: this.engine };
      const { window: context, share, cache } = this.said;
      const value = this.eightBit;
      return context && share && cache && value ? t("shareKvOver", { ...said, context, share, cache, value }) : t("shareKvOverBare", said);
    }
    if (!(this.ridesGb > 0)) return "";
    // What the trips cost, where the cards, their buses and the model say enough to count it; the old words where they do not.
    const speed = this.speed;
    return speed
      ? t("shareRidesSpeed", { gb: MachineSize.pageGb(this.ridesGb), now: DecodeSpeed.said(speed.now), slower: String(Math.round(speed.slower)), full: DecodeSpeed.said(speed.full) })
      : t("shareRides", { gb: MachineSize.pageGb(this.ridesGb) });
  }
}

// Keep insight's last figure OR its reason across the asynchronous RAM plan reply (#181, #679).
const _asideFigures = new Map();

// Only insight knows llama's split. Other runners use their own plans even when insight redraws.
export function refreshAsidePanels(pfx = "", llamaGb = undefined, batchUnknown = null) {
  const runner = _runnerOf(pfx);
  // The values the form holds with the aliases not read (#651 step 5): no role of the build can be said, so neither a figure nor a plan —
  // the bar says why, in the Settings tab's words: the aliases are being read, or they did not come (the form asks them, CellForm).
  if (_formRoles(pfx) === null) {
    _asideFigures.delete(pfx);
    renderAsideVramBar(pfx, null, true, { unknown: AliasCatalogReader.PAGE.unreadWords() });
    return;
  }
  // What this cell's runner promises of the machine's memory, and the ceiling the machine will hold that promise to: one answer of the
  // controller, asked once per config and machine (ram-plan.js). No gate here over who has a promise: a runner that promises nothing
  // answers with no plan, and that is the absence said out loud (issue #181 — llama.cpp kept a part of its model in memory and the form
  // never said how much, because asking was fenced behind a `keepsRam` flag of the registry).
  // The cell the editor holds, "" for one not made yet and on the main form: its running copy is no neighbour of its plan (issue #376).
  const cell = pfx === "tr-" ? String(CELL_FORM.held.cellId || "") : "";
  const asking = asidePools(pfx) ? RamPlanAsk.of(pfx) : null;
  // The build is asked of with the role words of the values the form holds laid over its fields (`_formRoles`): the controller reads them
  // as it reads a saved build on values (`BuildRoles`), and a change of the values is another question.
  // The build also says its values and its engine ID (`formBuild`): the controller keeps the peak by the build it was measured on, and a build on
  // values is another build without them — its peak was "stale" in its own window (issue #712).
  const ramPlan = asking
    ? asking.planFor(_formRoles(pfx, readConfigForm(pfx)), () => refreshAsidePanels(pfx), formMachine(pfx), cell, formBuild(pfx))
    : null;
  // What the controller says of the most this build's runs held, in the answer the plan came in (issue #712): the peak is shown beside the
  // plan, and only warns; an answer not here, or one of another config, is no peak.
  const peak = asking?.answer?.peak ?? null;
  const withPlan = (opts) => (ramPlan || peak ? { ...opts, ...(ramPlan ? { ramPlan } : {}), ...(peak ? { peak } : {}) } : opts);
  if (usesLlamaConfig(runner)) {
    if (!selectedModelRows(pfx).selected) {
      _asideFigures.delete(pfx);
      renderAsideVramBar(pfx, 0);
    } else {
      if (llamaGb !== undefined) _asideFigures.set(pfx, { gb: llamaGb, batchUnknown });
      const figure = _asideFigures.get(pfx);
      if (figure?.batchUnknown) renderAsideVramBar(pfx, null, true, withPlan({ unknown: t(figure.batchUnknown) }));
      else if (figure) renderAsideVramBar(pfx, figure.gb, false, withPlan({}));
    }
    return;
  }
  const share = CardShare.of(pfx);
  if (share) {
    // The cards it takes and what it asks of each; its start refuses at the first GB short, like the scout's exact rule.
    renderAsideVramBar(pfx, share.totalGb, true, withPlan({ hard: true, cards: share.indexes, vramNote: share.note() }));
    return;
  }
  const row = runnerRegistry().find((r) => r.id === runner);
  const plan = row?.vramPlan;
  // A Qwen4 build holds its weights whole on its card, by its table's figure for its window and its Loop (#546, #530). The controller
  // says that figure in the answer the RAM plan came in (`vram`, #555), and the bar draws it on that card as a start with an exact rule,
  // with the controller's words (#565); beside a running cell's own measure it draws no words of an estimate. Until the answer is here,
  // or where it says no card, the figure is not known and the bar says so (#547): the free-VRAM rule of the packs would draw another
  // model's figure.
  if (Qwen4Build.of(row, $(pfx + "MODEL_FILE")?.value)) {
    const reserve = CardReserve.from(asking?.answer, computeTargetGpus(pfx));
    if (!reserve) renderAsideVramBar(pfx, null, true, withPlan({ unknown: t("estimateBuildAtStart") }));
    else renderAsideVramBar(pfx, reserve.addGb, true, withPlan({ hard: true, cards: [reserve.device],
                                                                 vramNote: cellHolds(pfx).live ? "" : reserve.words }));
    return;
  }
  // The bar's options, with the plan only where the controller gave one: a runner that promises nothing is drawn exactly as before.
  if (plan?.takesFree) {
    // The reserve its start keeps on the card is the build's word for the role whose field the plan names (#651 step 5, P5): the value
    // of a build on values, the field of a build on fields (`_roleText`) — a field the move left says nothing of that start.
    const reserve = plan.reserveField ? _roleText(pfx, AliasRoles.VRAM_RESERVE) : "";
    const start = FreeVramStart.of(plan, { env: $(pfx + "ENV")?.value, reserve, devices: $(pfx + plan.deviceField)?.value,
                                         gpus: computeTargetGpus(pfx) });
    // An unreported card is not a card with zero free memory: do not draw a partial estimate as the whole start.
    if (start?.known) { renderAsideVramBar(pfx, start.addGb, true, withPlan(start.bar())); return; }
    if (start || plan.deviceField) { renderAsideVramBar(pfx, 0, true, withPlan({})); return; }
  }
  // A fixed figure on a one-card runner (GR00T, the voice servers) lands on the card its pin names and the scout
  // refuses it at the first MiB short (starts.py: free >= reserved) — so the bar draws it on that card alone, exactly.
  const card = row?.oneCard ? computeTargetGpus(pfx).find((g) => String(g.index) === CardPin.card($(pfx + "ENV")?.value || "")) : null;
  if (card) renderAsideVramBar(pfx, computeFitRuntimeGb(pfx), true, withPlan({ hard: true, cards: [Number(card.index)] }));
  else if (ramPlan || peak) renderAsideVramBar(pfx, computeFitRuntimeGb(pfx), true, withPlan({}));
  else renderAsideVramBar(pfx, computeFitRuntimeGb(pfx), true);
}

