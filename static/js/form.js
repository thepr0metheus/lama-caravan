import { MachineSize } from "./machine-size.js";
import { PeakMark } from "./peak-mark.js";
import { RamPlan } from "./ram-plan.js";
import { CaravanIcon } from "./caravan-icons.js";
import { EngineWords } from "./engine-words.js";
import { EngineMark } from "./engine-mark.js";
// Launch-config form: fields, comboboxes, model insight, autofill, readConfigForm.
import { renderCommandPreview } from "./command-preview.js";
import { AdviceValues, AdviceWrites, AliasCatalogReader, OwnWordsMove } from "./build-values.js";
import { AliasRoles } from "./alias-roles.js";
import { DraftFile } from "./draft-file.js";
import { CompanionTaking } from "./companion-taking.js";
import { FieldSlots } from "./field-slots.js";
import { CellConfig, ModelCompanions, ModelPick, Qwen4Build, ToldWindow, YarnAdvice, YarnHeld } from "./cell-config.js";
import {
  advancedGroups,
  advancedTabDefs,
  dirtyOptionalToggles,
  MEMORY_CEILING_FIELD,
  fieldChoices,
  modelFields,
  numericFields,
  optionalToggleFields,
  runnerPanelFields,
  secretFields,
  toggleFields,
} from "./constants.js";
import {
  attachFavStar,
  getFavFields,
  refreshFavoritesPanel,
  syncFavoriteMirrors,
  updateStarStates,
} from "./favorites.js";
import { CellDraft, CellFields } from "./cell-plan.js";
import { bindCommandLocator, renderConfigSearch } from "./config-locator.js";
import { fieldHelp, labelWithTip, lang, t } from "./i18n.js";
import { Counting, Dating } from "./i18n-data.js";
import { AskedWindow } from "./asked-window.js";
import { effectiveRunnerId, gpuComputeCap, renderCellPreviews, runnerAvailability, runnerRegistry, stOwner, usesLlamaConfig } from "./llama-edit.js";
import { ModelTable } from "./library-path.js";
import { ModelCopy } from "./model-copy.js";
import {
  applyComputeTarget,
  computeIsCpu,
  computeSelectedGpuIdx,
  currentComputeMode,
  shortGpuName,
  computeTargetGpus,
  estimateRuntimeMemoryGb,
  gpuFreeMiB,
  ramFit,
  ramFitForPfx,
  refreshComputeTarget,
  refreshPlacementMap,
  selectedModelRows,
  vramFit,
  offloadSplit,
  refreshAsidePanels,
  vramFitForPfx,
  cellHolds,
} from "./memory.js";
import { JOB_LABELS, JOB_MARKS, jobsForArtifact, jobsOfRunner } from "./model-jobs.js";
import { _modelBenchKey, fetchPickerBenchBatch, repoOnlyWords, serverBenchCache } from "./model-meta.js";
import { CELL_FORM, formConfigOf } from "./remote-cells.js";
import { ModelRating } from "./model-rating.js";
import { state, topology } from "./state.js";
import { $, api, escapeHtml, formatCtxTokens, toast } from "./utils.js";
import { PackageFields } from "./package-fields.js";
export function syncToggleLabel(input) {
  const span = input?.closest(".check-row")?.querySelector("span");
  if (!span) return;
  // Stamp the state-matching key so applyLanguage() re-translates the label
  // in place when the language switches while the editor stays open.
  span.dataset.i18n = input.checked ? "enabled" : "disabled";
  span.textContent = t(span.dataset.i18n);
}

export function syncCompanionMuting(pfx = "") {
  const mmprojOn = $(pfx + "OFFLOAD_MMPROJ")?.checked;
  const specOn   = $(pfx + "SPEC_ENABLED")?.checked;
  const mmprojWrap = $(pfx + "MMPROJ_FILE")?.previousElementSibling;
  if (mmprojWrap?.classList.contains("mc-wrap"))
    mmprojWrap.classList.toggle("is-muted", !mmprojOn);
  const draftWrap = $(pfx + "SPEC_DRAFT_MODEL_FILE")?.previousElementSibling;
  if (draftWrap?.classList.contains("mc-wrap"))
    draftWrap.classList.toggle("is-muted", effectiveRunnerId(pfx) !== "strata" && !specOn);
}

// A box of a config: what it says, or unsaid, the optional toggles' default — CellFields' rule (cell-plan.js), which the
// machine page reads a stored config by.
export function toggleChecked(field, config = state.config) {
  return CellFields.toggle(field, config);
}

export function syncAllToggleLabels(pfx = "") {
  toggleFields.forEach((field) => {
    const input = $(pfx + field);
    if (input) syncToggleLabel(input);
  });
}

export function option(path, label, selected) {
  const opt = document.createElement("option");
  opt.value = path;
  opt.textContent = label || path;
  opt.selected = selected;
  return opt;
}

// Re-run the tab bar's overflow bookkeeping for a form. Exported because the
// bar has no width until the modal holding it is actually shown: at build time
// the subtree is display:none, so the initial rAF measures zeros and the
// ResizeObserver does not fire for it either. The open path calls this.
export function syncConfigTabs(pfx) {
  const bar = $(pfx + "dynamicFields")?.querySelector(".advanced-tab-bar");
  if (!bar) return;
  bar.dispatchEvent(new Event("scroll"));      // drives the edge fades
  // Instant, not smooth: this is the opening frame, not a user gesture.
  bar.querySelector(".advanced-tab-btn.active")
    ?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

// The line under CTX_SIZE that warns of a window past the training and offers
// YaRN (YarnChip): the field value against the model's trained window.
// Self-sufficient: it resolves the native window from the MODEL_FILE field
// itself (and repairs the placeholder while at it), because an editor opened
// on an EXISTING cell never fires the model-change autofill that used to be
// the placeholder's only writer.
// The window the selected model's weights were trained with, for the CTX_SIZE
// field: the GGUF header of the file the catalogue knows, else the figure the
// editor stashed from a RUNNING cell's model card (a loaded model need not
// have its file in this host's catalogue), else the placeholder an earlier
// pass wrote. Zero when nothing knows.
export function ctxNativeFor(pfx) {
  const ctxEl = $(pfx + "CTX_SIZE");
  const modelVal = $(pfx + "MODEL_FILE")?.value || "";
  return Number(modelsByPath().get(modelVal)?.ggufMeta?.contextLength || 0)
    || Number(ctxEl?.dataset?.trained || 0)
    || Number(ctxEl?.placeholder || 0);
}

// What the 🎓 button beside CTX_SIZE shows: the trained window as a label, and
// whether the field already holds exactly that number.
export function ctxNativeButtonState(native, value) {
  const n = Number(native || 0);
  if (!(n > 0)) return { hidden: true, label: "", title: "", active: false };
  return {
    hidden: false,
    label: formatCtxTokens(n),
    title: t("ctxNativeBtnTitle", { value: String(n) }),
    active: Number(value || 0) === n,
  };
}

function syncCtxNativeButton(field, native, value) {
  const btn = field?.querySelector?.("[data-ctx-native]");
  if (!btn) return;
  const stt = ctxNativeButtonState(native, value);
  btn.hidden = stt.hidden;
  CaravanIcon.paint(btn, "trained", stt.label);
  btn.title = stt.title;
  btn.dataset.value = stt.hidden ? "" : String(native);
  btn.classList.toggle("active", stt.active);
}

// One press puts the trained window into CTX_SIZE and fires the same input
// event the halve/double buttons do, so the YaRN chip, the memory estimate
// and the command preview all re-read. Returns the number written, 0 if none.
export function applyCtxNative(pfx) {
  const ctxEl = $(pfx + "CTX_SIZE");
  const native = ctxNativeFor(pfx);
  if (!ctxEl || !(native > 0)) return 0;
  ctxEl.value = String(native);
  if (typeof ctxEl.dispatchEvent === "function") ctxEl.dispatchEvent(new Event("input", { bubbles: true }));
  return native;
}

export function updateCtxYarnHint(pfx) {
  const ctxEl = $(pfx + "CTX_SIZE");
  const field = ctxEl?.closest(".field");
  const hint = field?.querySelector(".ctx-yarn-hint");
  const chip = field?.querySelector(".yarn-chip");
  if (!ctxEl || !hint) return;
  const native = ctxNativeFor(pfx);
  if (native > 0) ctxEl.placeholder = String(native);
  syncCtxNativeButton(field, native, ctxEl.value);
  YarnChip.draw(pfx, hint, chip);
}

/**
 * The YaRN chip of the window field (#651). The caravan stretches no window by itself any more: a window past the model's training is
 * warned — llama-server cuts it down to the trained one —, and the chip writes YaRN's whole recipe into the build when the operator presses
 * it, as the move of the builds and the line of fields before it did (cell-config.js YarnAdvice): its three flags by the one rule of advice
 * (build-values.js AdviceWrites), each into the fields of the alias of the build's engine ID that writes it, and the window told to the
 * model into the build's own words (ToldWindow). The words work only together — stretched positions in a window cut down, or a window told
 * with no stretch, are each worse than none —: a press writes the whole recipe or nothing, and the field names each word it has no place
 * for, as an advice of the model not written is. Its aliases are no roles, so no field of theirs is named here. What the build holds is read
 * by the same rule and against the window (YarnHeld): set, a press takes the three values away with the told window as written, and leaves
 * every other own word; written for another window — the recipe lies in the build, and no start derives it again —, the field says so and
 * a press writes the window's recipe.
 */
export class YarnChip {
  /** The field of the build's own words, where the told window goes. */
  static OWN = "EXTRA_ARGS";

  /** The architecture of the form's model, as the library's row of it says it: the key its window is told by; "" where no row says it. */
  static arch(pfx) {
    return String(modelsByPath().get($(pfx + "MODEL_FILE")?.value || "")?.ggufMeta?.architecture || "");
  }

  /** The words the build's aliases hold for the three flags of YaRN, each alias found by the one rule of advice, a word its template
   *  refuses as held: "" where no alias of the engine ID takes the flag, or its alias holds nothing. A build on fields by the fields of its
   *  aliases (`words`); a build on values (`values`, by alias ID) by its values (#651 step 5). */
  static held(aliases, words, values = null) {
    if (!aliases) return { scaling: "", scale: "", orig: "" };
    const said = values ? null : aliases.read(words);
    const [scaling, scale, orig] = YarnAdvice.FLAGS.map((group) => {
      const id = YarnChip.aliasOf(group, aliases, !!values);
      if (id === undefined) return "";
      if (values) return AliasRoles.valueWord(values[id]) ?? "";
      return Object.hasOwn(said.values, id) ? String(said.values[id]) : String(said.refused?.[id]?.word ?? "");
    });
    return { scaling, scale, orig };
  }

  /** Where advice `advice` goes in the build: the fields of the aliases of a build on fields (AdviceWrites), the values of a build on values
   *  by alias ID (AdviceValues) — each by the one rule of advice. Their `writes` are keyed so: by field, by alias ID. */
  static places(advice, aliases, onValues) {
    return onValues ? new AdviceValues(advice, aliases) : new AdviceWrites(advice, aliases);
  }

  /** The ID of the alias advice group `group` goes to by the one rule of advice, undefined where none: on a build on values any alias the
   *  rule places it on (AdviceValues `writes`), on a build on fields one whose fields hold it (AdviceWrites `values`: its `writes` are
   *  fields, no alias IDs). */
  static aliasOf(group, aliases, onValues) {
    const placed = onValues ? new AdviceValues([group], aliases).writes : new AdviceWrites([group], aliases).values;
    return Object.keys(placed)[0];
  }

  /** What the chip of form `pfx` stands on: what the build holds of YaRN against its window (`yarn`, cell-config.js YarnHeld), the
   *  told window (`told`, a ToldWindow of the model), the field it is told in (`own`) and whether that field holds the pair as written
   *  (`stands`), where the press's recipe goes (`place`), the words of the recipe with no place (`missing`: each an AdviceWrites
   *  `unplaced`, or the told window of a model whose architecture is unknown), and the build's aliases. */
  static of(pfx) {
    const aliases = FormAliases.of(pfx);
    // A build on values (#651 step 5): what it holds of YaRN in its values, against the window its values give the role `context` — 0,
    // not known, while the aliases are not read: no window is judged then, and the chip says nothing —; a press writes the values.
    const onValues = pfx === "tr-" && !!CELL_FORM.values;
    const told = new ToldWindow(YarnChip.arch(pfx));
    const own = $(pfx + YarnChip.OWN);
    const held = { ...YarnChip.held(aliases, onValues ? null : FormAliases.words(pfx, aliases), onValues ? CELL_FORM.valuesNow() : null),
                   told: told.in(own?.value) };
    const window = Number((onValues ? CELL_FORM.roleWord(AliasRoles.CONTEXT) : $(pfx + "CTX_SIZE")?.value) || 0);
    const yarn = new YarnHeld({ window, trained: ctxNativeFor(pfx), held });
    const place = YarnChip.places(yarn.fresh.advice, aliases, onValues);
    const id = aliases?.number || "";
    const missing = [...place.unplaced.map((one) => AdviceWrites.said(one, id)),
      ...(yarn.fresh.told !== null && !told.arch ? [t("yarnToldUnknown")] : [])];
    return { yarn, told, own, stands: told.stands(own?.value), aliases, place, missing, onValues };
  }

  /** Whether a press writes the recipe: every word of it has its place — the told window too: the form draws EXTRA_ARGS with its fields
   *  always (renderFields), so a form without it has no window field either, and no word names that. */
  static whole(said) {
    return !said.missing.length && Object.keys(said.place.writes).length > 0 && (said.yarn.fresh.told === null || !!said.own);
  }

  /** The words of the recipe a press writes, the told window's pair after the advice where the model's architecture is known. */
  static freshWords(said) {
    const { advice, told } = said.yarn.fresh;
    return [...advice.flat(), ...(told !== null && said.told.arch ? said.told.words(told) : [])].join(" ");
  }

  /** The words under the field: what the window lacks or holds against it, then each word of the recipe with no place (`missing`) — the
   *  reason a press writes nothing. Nothing for "set" and none. */
  static lines(said) {
    const { yarn } = said;
    const missing = said.missing.map((words) => `${t("yarnUnplaced")} ${words}`);
    const held = () => yarn.heldWords((window) => said.told.words(window)).join(" ");
    if (yarn.state === "unset") return [t("ctxYarnHint", { native: String(yarn.trained), factor: String(yarn.factor) }), ...missing];
    if (yarn.state !== "stale") return [];
    if (yarn.off) return [t("yarnStaleOff", { window: String(yarn.window), native: String(yarn.base), held: held() })];
    return [t("yarnStale", { window: String(yarn.window), held: held(), fresh: YarnChip.freshWords(said) }),
      ...(yarn.cut && yarn.held.told === null ? [t("yarnUntold", { native: String(yarn.trained) })] : []), ...missing];
  }

  /** The chip's title: what a press writes, or what it takes away — the three values, and the told window where the own words hold it as
   *  written (`stands`); their other words stay. */
  static title(said) {
    const { yarn } = said;
    if (yarn.off) {
      const flags = t("yarnChipSetTitle", { flags: YarnAdvice.FLAGS.map(([flag]) => flag).join(", ") });
      return said.stands ? `${flags} ${t("yarnToldTake", { told: said.told.words(yarn.held.told).join(" ") })}` : flags;
    }
    const { advice, told } = yarn.fresh;
    const words = advice.flat().join(" ");
    const head = yarn.state === "unset" ? t("yarnChipUnsetTitle", { factor: String(yarn.factor), words })
      : t("yarnChipStaleTitle", { words });
    return told !== null && said.told.arch ? `${head} ${t("yarnToldPut", { told: said.told.words(told).join(" ") })}` : head;
  }

  /** Draws the chip and the hint under the field (`lines`). A chip whose press would write no recipe (`whole`) is drawn disabled, and
   *  the hint says why. With the page's aliases not read yet, asks for them once and draws again when they come (FormSpeculation.write
   *  does the same for the draft's depth). */
  static draw(pfx, hint, chip) {
    const said = YarnChip.of(pfx);
    const { yarn } = said;
    const lines = YarnChip.lines(said);
    hint.textContent = lines.join(" ");
    hint.hidden = !lines.length;
    if (yarn.state && !said.aliases && !AliasCatalogReader.PAGE.data) {
      AliasCatalogReader.PAGE.read().then(() => updateCtxYarnHint(pfx), () => null);
    }
    if (!chip) return;
    chip.hidden = !yarn.state;
    chip.disabled = !!yarn.state && !yarn.off && !YarnChip.whole(said);
    chip.dataset.tState = yarn.state || "none";
    chip.className = `yarn-chip${yarn.state ? ` ${yarn.state}` : ""}`;
    chip.textContent = { set: t("yarnChipSet"), unset: t("yarnChipUnset"), stale: t("yarnChipStale") }[yarn.state] || "";
    chip.title = yarn.state ? YarnChip.title(said) : "";
  }

  /** The writes of a press: `build`, where the build keeps the three flags — the fields of their aliases on a build on fields, the values
   *  by alias ID on a build on values ("" takes one away) —, and `own`, the build's own words after it (undefined: unchanged). Taking YaRN
   *  away empties the three and takes the told window out of the own words where it stands as written; writing it puts the recipe's
   *  advice where the build's aliases put it and tells the window in the own words — the model's key already there, alone or in a list,
   *  gets the number, and no second is written. A press with a word of the recipe that has no place writes nothing (`whole`). */
  static writes(said) {
    const { yarn, told, own } = said;
    const text = own ? String(own.value ?? "") : null;
    if (yarn.off) {
      const empty = Object.fromEntries(Object.keys(YarnChip.places(YarnAdvice.FLAGS, said.aliases, said.onValues).writes).map((key) => [key, ""]));
      const kept = text === null ? text : told.without(text);
      return { build: empty, own: kept === text ? undefined : kept };
    }
    if (!YarnChip.whole(said)) return { build: {}, own: undefined };
    const window = yarn.fresh.told;
    const toldText = text === null || window === null ? text : told.with(text, window);
    return { build: { ...said.place.writes }, own: toldText === text ? undefined : toldText };
  }

  /** The press: the writes (`writes`). A build on values takes the three into its values in one write (CellForm.write); a field is written
   *  as the form's own write is (CellForm.set): its input and change are heard — the fields of a build on fields, then the own words. */
  static press(pfx) {
    const said = YarnChip.of(pfx);
    if (!said.yarn.state) return;
    const { build, own } = YarnChip.writes(said);
    const fields = said.onValues ? {} : build;
    if (said.onValues && Object.keys(build).length) CELL_FORM.write({ values: build });
    for (const [field, word] of Object.entries(own === undefined ? fields : { ...fields, [YarnChip.OWN]: own })) {
      const el = $(pfx + field);
      if (!el) continue;
      el.value = word;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
    }
    updateCtxYarnHint(pfx);
    renderCommandPreview(pfx);
  }
}

/** The runner the form with this prefix is on: its registry row, or null while the form names none. */
function runnerRow(pfx = "") {
  return runnerRegistry().find((r) => r.id === effectiveRunnerId(pfx)) || null;
}

export function modelsByPath() {
  return new Map((state.models || []).map((row) => [row.path, row]));
}

// The most the form's model takes: the window it was trained for, from the library's list — a GGUF's header (ggufMeta) or a
// checkpoint's config (contextLength) — of the field its runner reads the model from (MODEL_FILE, vLLM's VLLM_MODEL); 0 when
// the list does not know the model. A field a window is typed into shows it as its placeholder, whatever the field holds (the
// owner, 2026-10-26: "always the most the model supports"), and an empty one asks for it (AskedWindow).
export function modelWindowFor(pfx) {
  const field = runnerRow(pfx)?.modelField || "MODEL_FILE";
  const row = modelsByPath().get(($(pfx + field)?.value || "").trim());
  return AskedWindow.positive(row?.ggufMeta?.contextLength ?? row?.contextLength) || 0;
}

export function isQwenModelPath(path) {
  return /qwen/i.test(String(path || ""));
}

export function openClawQwenTemplatePath() {
  const templates = state.chatTemplates || [];
  const exact = templates.find((row) => /openclaw.*qwen|qwen.*openclaw/i.test(row.name || row.path));
  if (exact) return exact.path;
  return `${state.paths?.llamaHome || "~/llama.cpp"}/models/templates/openclaw-qwen.jinja`;
}

export function openClawQwenTemplateExists() {
  const wanted = openClawQwenTemplatePath();
  return (state.chatTemplates || []).some((row) => row.path === wanted);
}

export function badge(text, kind) {
  return `<span class="badge ${kind || ""}">${text}</span>`;
}

// `testId` stamps data-t on badges a test needs to find. Most badges describe a
// model and are asserted through the card that holds them; the ones that report
// a FAULT are the ones worth locating directly — see docs/testability.md.
//: Test hooks spelled out rather than composed, so `grep data-t` still finds
//: every one of them — the contract in docs/testability.md is only worth what a
//: reader can locate in the source.
const JOB_HOOKS = { llm: "model-job-llm", embed: "model-job-embed", asr: "model-job-asr", tts: "model-job-tts",
                    translate: "model-job-translate",
                    "speech-translate": "model-job-speech-translate",
                    "voice-chat": "model-job-voice-chat",
                    "robot-policy": "model-job-robot-policy" };

// What the model DOES, said in words at the head of its row.
//
// The icons to its right name the ENGINE — a different question, and one the
// row already answered. Reading the job out of them required knowing that
// moonshine recognizes speech and that NLLB translates, and the commonest row
// answered nothing at all: an LLM was whatever carried no speech badge. A job
// this list cannot name draws NO chip rather than a guessed one.
export function jobChips(jobs) {
  return (jobs || []).map((job) => {
    const key = JOB_LABELS[job];
    if (!key) return "";
    return `<span class="mbadge mbadge-job" data-t="${JOB_HOOKS[job]}">${
      JOB_MARKS[job] || ""} ${escapeHtml(t(key))}</span>`;
  }).join("");
}

export function mbadge(type, text, title, testId) {
  return `<span class="mbadge mbadge-${type}"${title ? ` title="${escapeHtml(title)}"` : ""}${
    testId ? ` data-t="${escapeHtml(testId)}"` : ""}>${text}</span>`;
}

// Format a model file's on-disk mtime (epoch seconds) as a short date in the page's language (i18n-data.js Dating).
// Returns "" when unknown so callers can skip rendering.
export function mcFormatMtime(mtime) {
  const sec = Number(mtime);
  if (!sec || sec <= 0) return "";
  return Dating.of(lang).dayYear(sec);
}

export function modelOptionLabel(row) {
  const tags = [];
  if (row.capability === "vision_likely") tags.push(t("visionLikelyBadge"));
  else tags.push(t("textBadge"));
  if (row.suggestedMmproj) tags.push(t("projectorFoundBadge"));
  return `${row.path} (${row.sizeGb} ${MachineSize.pageUnit}) - ${tags.join(" / ")}`;
}

// ── Model combobox ────────────────────────────────────────────────────────────
// Replaces native <select> for MODEL_FILE / MMPROJ_FILE with a searchable
// custom dropdown showing filename prominently, path dimmed, and status badges.

export function makeModelCombobox(selectEl) {
  if (!selectEl || selectEl.previousElementSibling?.classList.contains("mc-wrap")) return;

  const wrap = document.createElement("div");
  wrap.className = "mc-wrap";

  const trigger = document.createElement("div");
  trigger.className = "mc-trigger";
  // The native <select> stays in the DOM as the value carrier but is hidden
  // under this widget, so a hook on it can report a value and can never be
  // clicked or seen. The visible thing gets its own name: "<select's hook>-picker".
  // A hook that points at plumbing is a trap — the natural test to write
  // against it is one that cannot pass.
  if (selectEl.dataset.t) trigger.dataset.t = `${selectEl.dataset.t}-picker`;
  trigger.tabIndex = 0;
  trigger.setAttribute("aria-haspopup", "listbox");
  trigger.setAttribute("aria-expanded", "false");
  trigger.setAttribute("role", "combobox");
  // The SAME trap one level down. <label for="te-MODEL_FILE"> names the select
  // we are about to hide, so the name went with it and the thing that actually
  // takes focus had none. Point the trigger at that very label rather than
  // inventing a second string: the label is the name a sighted user reads, and
  // it stays correct on its own.
  const label = selectEl.id
    ? document.querySelector(`label[for="${CSS.escape(selectEl.id)}"]`)
    : null;
  if (label) {
    if (!label.id) label.id = `${selectEl.id}-label`;
    trigger.setAttribute("aria-labelledby", label.id);
  }

  const panel = document.createElement("div");
  panel.className = "mc-panel";
  panel.hidden = true;

  const search = document.createElement("input");
  search.type = "text";
  search.className = "mc-search";
  search.placeholder = t("filterPlaceholder");
  search.setAttribute("aria-label", t("a11yFilterModels"));
  search.setAttribute("autocomplete", "off");

  const list = document.createElement("div");
  list.className = "mc-list";
  list.setAttribute("role", "listbox");

  panel.appendChild(search);
  panel.appendChild(list);
  wrap.appendChild(trigger);
  wrap.appendChild(panel);
  selectEl.parentNode.insertBefore(wrap, selectEl);
  selectEl.style.display = "none";
  // Whoever writes the select says so with `change`: a press in the list, the form (remote-cells.js CellForm.set), somebody else's save. The button and the
  // marked row are what the person sees of it.
  selectEl.addEventListener("change", () => {
    wrap.querySelectorAll(".mc-item").forEach((el) => el.classList.toggle("selected", el.dataset.value === selectEl.value));
    mcUpdateTrigger(selectEl);
  });

  const openPanel = () => {
    panel.hidden = false;
    trigger.setAttribute("aria-expanded", "true");
    search.value = "";
    mcFilterList(list, "");
    const sel = list.querySelector(".mc-item.selected");
    if (sel) requestAnimationFrame(() => sel.scrollIntoView({ block: "nearest" }));
    requestAnimationFrame(() => search.focus());
  };
  const closePanel = () => {
    panel.hidden = true;
    trigger.setAttribute("aria-expanded", "false");
  };

  trigger.addEventListener("click", () => (panel.hidden ? openPanel() : closePanel()));
  trigger.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); panel.hidden ? openPanel() : closePanel(); }
    if (e.key === "ArrowDown") { e.preventDefault(); openPanel(); }
    if (e.key === "Escape") closePanel();
  });
  search.addEventListener("input", () => mcFilterList(list, search.value));
  search.addEventListener("keydown", (e) => {
    if (e.key === "Escape") { closePanel(); trigger.focus(); }
    if (e.key === "ArrowDown") {
      e.preventDefault();
      Array.from(list.children).find((el) => !el.hidden)?.focus();
    }
  });
  list.addEventListener("keydown", (e) => {
    const items = Array.from(list.children).filter((el) => !el.hidden);
    const idx = items.indexOf(document.activeElement);
    if (e.key === "ArrowDown") { e.preventDefault(); items[idx + 1]?.focus(); }
    if (e.key === "ArrowUp") { e.preventDefault(); idx > 0 ? items[idx - 1].focus() : search.focus(); }
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); document.activeElement?.click(); }
    if (e.key === "Escape") { closePanel(); trigger.focus(); }
  });
  document.addEventListener("click", (e) => { if (!wrap.contains(e.target) && !panel.hidden) closePanel(); }, true);
}

export function mcFilterList(list, query) {
  const q = (query || "").toLowerCase();
  Array.from(list.children).forEach((item) => {
    item.hidden = !!q && !(item.dataset.search || "").toLowerCase().includes(q);
  });
}

export function mcSelectItem(selectEl, value) {
  if (!selectEl) return;
  selectEl.value = value;
  selectEl.dispatchEvent(new Event("change", { bubbles: true }));
  const wrap = selectEl.previousElementSibling;
  if (!wrap?.classList.contains("mc-wrap")) return;
  wrap.querySelector(".mc-panel").hidden = true;
  wrap.querySelector(".mc-trigger").setAttribute("aria-expanded", "false");
}

export function mcUpdateTrigger(selectEl) {
  if (!selectEl) return;
  const wrap = selectEl.previousElementSibling;
  if (!wrap?.classList.contains("mc-wrap")) return;
  const trigger = wrap.querySelector(".mc-trigger");
  const value = selectEl.value;
  const itemEl = value ? wrap.querySelector(`.mc-item[data-value="${CSS.escape(value)}"]`) : null;

  trigger.innerHTML = "";
  const inner = document.createElement("span");
  inner.className = "mc-trigger-inner";

  if (!value) {
    const emptyItem = wrap.querySelector(".mc-item[data-value='']");
    const txt = emptyItem?.querySelector(".mc-item-name")?.textContent || "—";
    inner.innerHTML = `<span class="mc-item-name muted">${escapeHtml(txt)}</span>`;
  } else if (itemEl) {
    const main = itemEl.querySelector(".mc-item-main");
    const path = itemEl.querySelector(".mc-item-path");
    if (main) inner.appendChild(main.cloneNode(true));
    if (path) { const p2 = path.cloneNode(true); p2.style.display = "block"; inner.appendChild(p2); }
  } else {
    const fname = value.split("/").pop();
    inner.innerHTML = `<span class="mc-item-name">${escapeHtml(fname)}</span>`;
  }

  const caret = document.createElement("span");
  caret.className = "mc-caret";
  caret.innerHTML = CaravanIcon.html("down");
  trigger.appendChild(inner);
  trigger.appendChild(caret);

  if (value && selectEl.id?.endsWith("MODEL_FILE")) {
    const parts = value.split("/");
    if (parts.length >= 2) {
      const repoId = parts[1] + "/" + parts[0];
      const hfBtn = document.createElement("a");
      hfBtn.className = "mc-hf-link";
      hfBtn.href = `/hf?q=${encodeURIComponent(repoId)}`;
      hfBtn.title = `Open ${repoId} in HF Browser`;
      hfBtn.textContent = "HF";
      hfBtn.addEventListener("click", e => e.stopPropagation());
      trigger.appendChild(hfBtn);
    }
  }
}

export function updateModelComboboxItems(selectEl, items, currentValue) {
  const wrap = selectEl?.previousElementSibling;
  if (!wrap?.classList.contains("mc-wrap")) return;
  const list = wrap.querySelector(".mc-list");
  list.innerHTML = "";

  items.forEach((item) => {
    const el = document.createElement("div");
    el.className = "mc-item" + (item.value === currentValue ? " selected" : "");
    el.dataset.value = item.value ?? "";
    el.dataset.search = (item.value || "") + " " + (item.label || "");
    el.tabIndex = -1;
    el.setAttribute("role", "option");

    if (!item.value) {
      el.innerHTML = `<div class="mc-item-main"><span class="mc-item-name muted">${escapeHtml(item.label || "—")}</span></div>`;
    } else {
      const parts = (item.value || "").split("/");
      let fname = parts.pop();
      let dir = parts.join("/");
      // Safetensors artifact: the value is a directory (<model>/<author>/<FORMAT>);
      // show the model folder as the name and the full dir underneath.
      if (item.kind === "st") { fname = item.stName || fname; dir = item.value; }
      // A row of a package's table of models (ModelChoices.items): named by the table and the row, its folder of the library under it,
      // dimmed while the controller's library does not hold its word whole.
      if (item.kind === "table") {
        fname = item.label;
        dir = item.value;
        if (!item.onDisk) el.classList.add("mc-dim");
      }
      // Runner icons LEFT of the name — which engines can launch this artifact:
      // gguf → llama.cpp (native) + vLLM (experimental, dimmed); safetensors →
      // vLLM, dimmed when NO fleet GPU meets the format's compute requirement.
      let runnerIcons = "";
      const stRunner = item.kind === "st" ? stOwner(item.stArch) : null;
      if (stRunner) {
        // This branch exists because the one below assumes safetensors means
        // vLLM — true when ST arrived, and now wrong for two families. vLLM
        // loads neither SeamlessM4T nor GR00T, so a ⚡ named an engine that
        // cannot start the thing, which is worse than naming none.
        runnerIcons = `<span class="mc-runners" title="${escapeHtml(EngineWords.label(stRunner, lang, t))}">${EngineMark.from(stRunner).html()}</span>`;
      } else if (item.kind === "st") {
        const reqs = (state.runners || []).find((r) => r.id === "vllm")?.formatRequirements || {};
        const need = reqs[String(item.stFormat || "").toLowerCase()];
        let blocked = false;
        if (need) {
          let maxCap = null;
          (topology?.nodes || []).forEach((n) => (n.gpus || []).forEach((g) => {
            const c = gpuComputeCap(g.name);
            if (c != null && (maxCap == null || c > maxCap)) maxCap = c;
          }));
          blocked = maxCap != null && maxCap < need;
        }
        runnerIcons = blocked
          ? `<span class="mc-runners" title="${escapeHtml(`${item.stFormat} · ${t("runnerNeedsCompute", { n: need })}`)}"><span class="mc-run-exp">⚡</span></span>`
          : `<span class="mc-runners" title="vLLM">⚡</span>`;
      } else if (item.runner) {
        // A model of a runner's table, a folder of it or a build kept as one file (#562): the runner it names, by its registry row —
        // its mark and its name in the package's words.
        const mark = EngineMark.of(runnerRegistry(), item.runner, "", { label: (row) => EngineWords.label(row, lang, t) });
        runnerIcons = `<span class="mc-runners" title="${escapeHtml(mark.title)}">${mark.html()}</span>`;
      } else if (item.kind === "model" && item.sttVariant && !item.missing) {
        // An ASR gguf is NOT a llama artifact: llama-server cannot load it, so
        // it must not wear the llama icon that every other gguf row wears.
        runnerIcons = `<span class="mc-runners" title="transcribe.cpp (${escapeHtml(item.sttVariant)})">${EngineMark.of(runnerRegistry(), "transcribe").html()}</span>`;
      } else if (item.kind === "model" && !item.missing) {
        runnerIcons = `<span class="mc-runners" title="llama.cpp · vLLM (experimental)">${EngineMark.of(runnerRegistry(), "llama-server").html()}<span class="mc-run-exp">${EngineMark.of(runnerRegistry(), "vllm").html()}</span></span>`;
      }
      // The picker is shared by every runner, so a row that the CURRENT runner
      // cannot launch is dimmed rather than hidden — the operator still sees
      // the file is there, and sees why it is not the one to pick. The flag is
      // stamped by the caller: this renderer has no idea which form it serves.
      if (item.wrongRunner) el.classList.add("mc-dim");
      let badges = "";
      // Diverged from Hugging Face — said HERE, on the file's own row. A
      // cell's card names the role ("⇪ · mmproj"), but which file exactly,
      // and by how much, is only visible where the files are listed one by
      // one. The icon rides onto the selected row too: it's assembled from
      // this same markup.
      if (item.fresh === "size" || item.fresh === "date") {
        badges += mbadge("stale-model", CaravanIcon.html("stale"), t("cellModelStaleTip"), "model-file-stale");
      }
      // Only a library holds this file: said on its row, with the library's
      // name — the cell will read it from there, not from this disk.
      if (item.libraryOnly) {
        const libName = (item.store && item.store.name) || "";
        badges += mbadge("lib", `${CaravanIcon.html("library")} ${escapeHtml(libName)}`, t("mdlInLibrary", { name: libName }), "model-in-library");
      }
      if (item.kind === "st") badges += mbadge("st", item.stFormat || "safetensors", "safetensors");
      if (item.cached) badges += mbadge("cached", `${CaravanIcon.html("cached")} ${escapeHtml(t("cachedOnHost"))}`);
      if (item.missing) {
        el.dataset.missing = "1";
        badges += mbadge("missing", `${CaravanIcon.html("warn")} not found`);
      } else if (item.kind === "model" && item.sttVariant) {
        // What it recognizes and in which languages — the two facts that decide
        // whether this is the file you want, both read out of the gguf.
        badges += mbadge("embed", `${CaravanIcon.html("speech-variant")} ` + escapeHtml(item.sttVariant));
        if (item.langs && item.langs.length) badges += mbadge("it", item.langs.join(" "));
      } else if (item.kind === "model") {
        if (/[_-](it|instruct|chat|instruction)(?:[_-]|$)/i.test(fname)) badges += mbadge("it", `${CaravanIcon.html("instruct")} it`);
        // A word only the repository's name carries (model-meta.js): the chip's tip is the repository.
        for (const word of repoOnlyWords(item.value)) badges += mbadge("repo", `${CaravanIcon.html("repository")} ${escapeHtml(word)}`, parts[0]);
        if (item.capability === "vision_likely" || item.suggestedMmproj) badges += mbadge("mmproj", `${CaravanIcon.html("projector")} mmproj`);
        if (item.suggestedDraft || item.hasMtpBuiltin) badges += mbadge("mtp", `${CaravanIcon.html("mtp")} mtp`);
        if (item.aaScore != null) badges += mbadge("bench", `${CaravanIcon.html("score")} ${item.aaScore}`);
      }
      const dateStr = mcFormatMtime(item.mtime);
      // The job goes FIRST, before the engine: "what is this" is read before
      // "what starts it". A row we cannot classify (a file that is not on disk,
      // so nothing read its metadata) gets no chip — the same rule the engine
      // icons already follow, for the same reason.
      // What a folder or a row of a runner's table does is its runner's package's word, read off the registry rows (#363, #440).
      const jobHtml = item.missing ? "" : jobChips(item.kind === "table" ? jobsOfRunner(item.runner, state.runners)
        : jobsForArtifact(item.kind, item.sttVariant, item.stArch, item.detectedFamily, state.runners));
      el.innerHTML = `
        <div class="mc-item-main">
          ${jobHtml}${runnerIcons}<span class="mc-item-name">${escapeHtml(fname)}</span>${ModelRating.markHtml(item.rating, t)}
          ${item.sizeLabel ? `<span class="mc-item-size">${escapeHtml(item.sizeLabel)}</span>` : item.sizeGb ? `<span class="mc-item-size">${item.sizeGb} ${MachineSize.pageUnit}</span>` : ""}
          ${item.window ? `<span class="mc-item-ctx" title="${escapeHtml(t("mdlWindowTip"))}">${escapeHtml(t("mcWindow", { n: Counting.of(lang).figure(Number(item.window)) }))}</span>` : ""}
          ${badges}
          ${dateStr ? `<span class="mc-item-date" title="${t("addedOnDisk")}">${dateStr}</span>` : ""}
        </div>
        ${dir ? `<div class="mc-item-path">${escapeHtml(dir)}/</div>` : ""}`;
    }

    el.addEventListener("mousedown", (e) => e.preventDefault()); // keep search focused
    el.addEventListener("click", () => mcSelectItem(selectEl, item.value ?? ""));
    list.appendChild(el);
  });

  mcUpdateTrigger(selectEl);
}
// ── End model combobox ────────────────────────────────────────────────────────

// The files a form's three lists hold. A filling puts the record's own words into them (llama-edit.js applyConfigToForm), so an empty list is a choice: text
// only, no draft, no model yet. Read as a list not filled yet, it stood for the config behind the form: the projector a person had taken away came back with the
// next drawing of the lists, and Apply kept it (#750); so did the controller's default model, and a start copied a file nobody asked for (2026-11-01).
export function modelChoiceOf(pfx = "") {
  const held = (field) => $(pfx + field)?.value || "";
  return { model: held("MODEL_FILE"), mmproj: held("MMPROJ_FILE"), draft: held("SPEC_DRAFT_MODEL_FILE") };
}

/**
 * The models a cell's form offers (`pfx`): the library's GGUF files (a split one as its first part), the safetensors
 * folders and the rows of the packages' tables of models (whisper's sizes, Moonshine's languages, NLLB's checkpoints) — one
 * list for the picker's rows and the launch builder, so each offers exactly what the form can save. Each item says its kind, its size
 * and, where the model states it, the window its weights were trained with (`window`: a GGUF's header, a folder's
 * config.json; absent where nothing states one). What only the picker draws — its bench scores, which rows the current
 * runner cannot launch, the field's own value missing from the list — stays with the picker.
 */
export class ModelChoices {
  static window(value) {
    const n = Number(value);
    return Number.isFinite(n) && n > 0 ? n : null;
  }

  static items(pfx = "", models = state.models || []) {
    // A later part of a split GGUF is not a choice: an engine loads the first
    // part and opens the rest beside it, and a scout brings them with it. Listed,
    // Strata's second part sat in the picker as a llama.cpp model of its own.
    const laterPart = (path) => (ModelCopy.part(path)?.index || 0) > 1;
    const strata = effectiveRunnerId(pfx) === "strata";
    const modelItems = models
      .filter((row) => row.kind === "model" && !laterPart(row.path))
      .map((row) => ({
        value: row.path,
        sizeGb: row.sizeGb,
        rating: ModelRating.ofPath(topology?.modelRatings, row.path),
        // A split model is ONE choice, its first part, and says how big the whole is and how many parts it has: "93.68 GB ×3". A
        // part the list did not find is said too ("×2/3"): that model cannot start, and it must not look whole.
        sizeLabel: row.parts > 1
          ? `${row.sizeGb} ${MachineSize.pageUnit} ×${Number(row.partsFound) < Number(row.parts) ? `${row.partsFound}/` : ""}${row.parts}` : undefined,
        mtime: row.mtime,
        kind: row.kind,
        // A table's model kept as one file names its runner (a Qwen4 build, #554): the row's mark is that runner's.
        runner: row.runner,
        capability: row.capability,
        suggestedMmproj: row.suggestedMmproj,
        suggestedDraft: strata ? row.compatibleStrataDrafts?.[0] : row.suggestedDraft,
        hasMtpBuiltin: !strata && row.hasMtpBuiltin,
        detectedFamily: row.detectedFamily,
        // Speech weights, straight from the file's own stt.* metadata — the only
        // thing that separates the recognizer from forty chat models that look
        // exactly like it in a list of filenames.
        sttVariant: (row.ggufMeta || {}).sttVariant || "",
        langs: (row.ggufMeta || {}).languages || [],
        // The window the weights were trained with, as the file's header states it.
        window: ModelChoices.window((row.ggufMeta || {}).contextLength),
        cached: pfx === "tr-" && CELL_FORM.cachedModels.has(row.path),
        // A file only a library holds: offered like any other — the cell can
        // start from there — but it says where it is.
        libraryOnly: !!row.libraryOnly,
        store: row.store || null,
      }));
    // Safetensors artifacts (vLLM and the like launch them), on every machine: a scout brings a model through
    // the controller, or shows it, by its place among the models. Offered only with a share mounted, a cell
    // on a machine with none could read no checkpoint (the owner, 2026-11-02: the share is optional).
    // A folder a package's table names is that same model the picker lists below by its row — the word its runner's field
    // carries —, so it stands there once, not again as a checkpoint another engine would be offered (issue #168 drew a cache onto
    // the shelf as a file; issue #440: by the tables, not by a kind word a runner each).
    const runners = runnerRegistry();
    const inventory = state.artifacts || [];
    inventory
      .filter((row) => !ModelTable.owning(runners, row.path))
      .forEach((row) => modelItems.push({
        value: row.path,
        sizeGb: row.sizeGb,
        rating: ModelRating.ofPath(topology?.modelRatings, row.path),
        mtime: row.mtime,
        kind: "st",
        stName: row.name,
        stFormat: row.format,
        stArch: row.arch || "",
        // As the folder's config.json states it (models.py checkpoint_facts).
        window: ModelChoices.window(row.contextLength),
      }));
    // The rows of every package with a table (issue #440: whisper's sizes, Moonshine's languages and NLLB's checkpoints each had code of
    // their own, and Moonshine's was a copy of its languages, every one «on the disk»): a row a word of the table, standing on its folder of
    // the library, which a pick reads back into the runner and the word (llama-edit.js wireModelRunnerFollow). Its size is the library's
    // row of that folder; a word whose folders the controller's library does not hold whole (`onDisk`) is dimmed — a start hands the
    // scout what that library holds. A runner that ignores the picker (`sharedPicker: "ignored"`: the voice clone's engines) offers its
    // table nowhere.
    for (const runner of runners) {
      const table = runner.sharedPicker === "ignored" ? null : ModelTable.of(runner);
      for (const entry of table?.rows || []) {
        const copy = inventory.find((row) => row.path === entry.path);
        modelItems.push({ value: entry.path, kind: "table", runner: runner.id, word: entry.word, label: `${table.name} · ${entry.label}`,
                          sizeGb: copy?.sizeGb, mtime: copy?.mtime, onDisk: table.held(entry.word, state.onDisk) });
      }
    }
    return modelItems;
  }
}

export function renderModelSelects(pfx = "") {
  const draft = $(pfx + "SPEC_DRAFT_MODEL_FILE");
  const previous = draft?.value;
  if (!drawModelPickers(pfx)) return;
  renderChatTemplateOptions(pfx);
  renderChatTemplateHint(pfx);
  syncCompanionMuting(pfx);

  if (effectiveRunnerId(pfx) === "strata" && draft?.value !== previous) renderCellPreviews(pfx);
  renderModelInsight(pfx);
}

// The model, projector and draft pickers drawn for the model the form holds: its options first, then each field's value. False for a form without them.
function drawModelPickers(pfx = "") {
  const models = state.models || [];
  // What the lists hold is kept over the drawing (e.g. when the machine's cached list arrives).
  const modelEl = $(pfx + "MODEL_FILE");
  const mmprojEl = $(pfx + "MMPROJ_FILE");
  const draftEl = $(pfx + "SPEC_DRAFT_MODEL_FILE");
  const choice = modelChoiceOf(pfx);
  const currentModel = choice.model;
  let currentMmproj = choice.mmproj;
  let currentDraft = choice.draft;
  if (!modelEl || !mmprojEl) return false;

  // Init custom dropdowns (idempotent — wraps once, updates on subsequent calls)
  makeModelCombobox(modelEl);
  makeModelCombobox(mmprojEl);
  if (draftEl) makeModelCombobox(draftEl);

  // Model items: the choices of this form (ModelChoices), the picker's own marks on top.
  const modelItems = ModelChoices.items(pfx, models);
  if (currentModel && !modelItems.find((i) => i.value === currentModel)) {
    modelItems.unshift({ value: currentModel, kind: "model", label: currentModel, missing: true });
  }
  // Attach cached bench scores and trigger background fetch for the rest
  modelItems.forEach(item => {
    if (item.kind !== "model" || !item.value) return;
    const key = _modelBenchKey(item.value);
    if (!key) return;
    const cached = serverBenchCache.get(key);
    if (cached?.scores?.aa_intelligence != null) item.aaScore = cached.scores.aa_intelligence;
  });
  fetchPickerBenchBatch(modelItems, pfx);
  // The picker and runner tabs use the same compatibility check.
  const runner = runnerRow(pfx);
  const byPath = modelsByPath();
  if (runner) {
    const checkpoints = new Map((state.artifacts || []).map((row) => [row.path, row]));
    const rowOf = (path) => byPath.get(path) || checkpoints.get(path);
    for (const item of modelItems) {
      if (!item.missing) item.wrongRunner = !runnerAvailability(runner, pfx, item.value, rowOf).ok;
    }
  }
  // Keep hidden <select> in sync for .value reads and option checks elsewhere
  modelEl.innerHTML = "";
  modelItems.forEach((item) => modelEl.appendChild(option(item.value, item.value, item.value === currentModel)));
  modelEl.value = currentModel;   // a browser chooses the first model of a list that has no row for none
  updateModelComboboxItems(modelEl, modelItems, currentModel);

  // The companions this model may launch with (ModelCompanions): the server's lists.
  const selectedRow = models.find((row) => row.kind === "model" && row.path === currentModel);
  const companions = new ModelCompanions(selectedRow, currentModel, runner, (path) => byPath.get(path));
  const takes = (kind) => CompanionTaking.takes(runner, ModelCompanions.FIELD[kind]);

  // Auto-correct stale companions: files that are not this model's companions — a companion the runner names itself is not stale, one it takes
  // none of is not put right at all (CompanionTaking, issue #712), and one the build is saved with beside this model is the build's own (#750).
  const saved = formConfigOf(pfx);
  const own = (kind, word) => !!saved && String(saved.MODEL_FILE || "") === currentModel && String(saved[ModelCompanions.FIELD[kind]] || "") === word;
  if (currentModel) {
    if (currentMmproj && takes("mmproj") && !own("mmproj", currentMmproj) && !companions.keeps("mmproj", currentMmproj)) {
      currentMmproj = selectedRow?.suggestedMmproj || "";
      if (mmprojEl) mmprojEl.value = currentMmproj;
    }
    if (takes("draft") && !own("draft", currentDraft) && (currentDraft ? !companions.keeps("draft", currentDraft) : companions.strata)) {
      currentDraft = companions.suggestedDraft();
      if (draftEl) draftEl.value = currentDraft;
    }
  }
  // The runner's own companion is offered by its name where the library has it, not as a file outside the list.
  const offered = (kind, path, current) => companions.allows(kind, path) || (companions.owned(kind) && path === current);

  // Mmproj items
  const mmprojItems = [
    { value: "", label: t("textOnlyOption"), kind: "mmproj" },
    ...models
      .filter((row) => row.kind === "mmproj" && offered("mmproj", row.path, currentMmproj))
      .map((row) => ({ value: row.path, sizeGb: row.sizeGb, kind: "mmproj", libraryOnly: !!row.libraryOnly, store: row.store || null })),
  ];
  if (currentMmproj && !mmprojItems.find((i) => i.value === currentMmproj)) {
    mmprojItems.push({ value: currentMmproj, kind: "mmproj", label: `${currentMmproj} (${t("currentNotFiltered")})` });
  }
  mmprojEl.innerHTML = "";
  mmprojItems.forEach((item) =>
    mmprojEl.appendChild(option(item.value, item.label || item.value || t("textOnlyOption"), item.value === currentMmproj))
  );
  updateModelComboboxItems(mmprojEl, mmprojItems, currentMmproj);

  // Spec draft items
  if (draftEl) {
    const draftItems = [
      ...(!companions.strata || !companions.suggestedDraft() || !currentDraft
        ? [{ value: "", label: t("noDraftOption"), kind: "draft" }] : []),
      ...models
        .filter((row) => row.kind === "draft" && offered("draft", row.path, currentDraft))
        .map((row) => ({ value: row.path, sizeGb: row.sizeGb, kind: "draft", libraryOnly: !!row.libraryOnly, store: row.store || null })),
    ];
    if (currentDraft && !draftItems.find((i) => i.value === currentDraft)) {
      draftItems.push({ value: currentDraft, kind: "draft", label: `${currentDraft} (${t("currentNotFiltered")})` });
    }
    draftEl.innerHTML = "";
    draftItems.forEach((item) =>
      draftEl.appendChild(option(item.value, item.label || item.value || "—", item.value === currentDraft))
    );
    updateModelComboboxItems(draftEl, draftItems, currentDraft);
  }
  return true;
}

export function renderChatTemplateOptions(pfx = "") {
  const datalist = $(pfx + "chatTemplateFileOptions");
  if (!datalist) return;
  const current = $(pfx + "CHAT_TEMPLATE_FILE")?.value || "";
  const suggested = openClawQwenTemplatePath();
  const paths = [suggested, ...(state.chatTemplates || []).map((row) => row.path)].filter(Boolean);
  const unique = [...new Set(paths)];
  datalist.innerHTML = unique.map((path) => `<option value="${escapeHtml(path)}">${escapeHtml(path === current ? `${path} (${t("currentNotFiltered")})` : path)}</option>`).join("");
}


export function renderChatTemplateHint(pfx = "") {
  const box = $(pfx + "chatTemplateHint");
  if (!box) return;
  const { selected } = selectedModelRows(pfx);
  if (!selected || !isQwenModelPath(selected.path)) {
    box.innerHTML = "";
    return;
  }
  const suggested = openClawQwenTemplatePath();
  const missing = openClawQwenTemplateExists() ? "" : `<span class="insight-warn">${t("templateMissing")}</span>`;
  box.innerHTML = `
    <span>${t("templateSuggestion")}:</span>
    <button class="link-button" type="button">${escapeHtml(suggested)}</button>
    ${missing}
  `;
  box.querySelector("button.link-button")?.addEventListener("click", () => {
    $(pfx + "CHAT_TEMPLATE_FILE").value = suggested;
    renderChatTemplateOptions(pfx);
    renderChatTemplateHint(pfx);
    renderCommandPreview(pfx);
  });
}

// Where the machine picture of a form lives: its two pool bars, and the machine the form plans on ("" where it names none — a
// parked cell's form, which has no machine to ask). One place, because a plan of RAM asked for a pool that is never drawn is an
// ask nobody reads, and a ceiling of a machine the form did not name would be the controller's guess of one.
export function asidePools(pfx = "") {
  return $(pfx + "asideVramBar");
}

// allowEmpty: draw the pool bar even with nothing to estimate (a custom command
// is an opaque process — its host still has a use/free picture worth seeing).
// A runtimeSizeGb of null is a size nobody knows (memory.js computeFitRuntimeGb: the
// library holds no size of the cell's model, #418): the bar says so above the pools
// rather than draw it as 0, a cell that takes nothing. unknown: the words that say why,
// where the library's reason is not the one (a Qwen4 build, whose card the start weighs, #547).
// hard, cards, vramNote: a start with an exact rule (placement.js FreeVramStart) —
// it overflows at the first MiB short, not past the 1 GB grace an estimate gets;
// it lands on these cards alone; and the VRAM pool says how it takes memory.
// ramPlan (ram-plan.js RamPlan): what the runner promises of the machine's memory, whatever its runner — its promise is drawn on the
// RAM pool as the VRAM's is on the VRAM pool, by the scout's own rule: no more than what is free less the room the scout leaves the
// system — and under it the ceiling the machine will hold that promise to, which is what the assembly may keep there once it runs.
// A cell that runs already holds it, in the used figure.
// peak (peak-mark.js PeakMark.scales, issue #712): the most this build's runs held, drawn beside the plan; it only warns, and stops no start.
export function renderAsideVramBar(pfx, runtimeSizeGb, allowEmpty = false, { hard = false, cards = null, vramNote = "", ramPlan = null,
                                                                             unknown = "", peak = null } = {}) {
  const el = asidePools(pfx);
  if (!el) return;
  if (!runtimeSizeGb && !allowEmpty) {
    el.innerHTML = `<span class="aside-vram-empty">${escapeHtml(t("selectModelEstimate"))}</span>`;
    return;
  }
  // BOTH pools are drawn. The cell's runtime lands on exactly one of them —
  // whichever the unified compute target points at (llama's N_GPU_LAYERS is not
  // consulted: moonshine is CPU-only, so its weight belongs on RAM) — and the
  // other pool is still shown, with its current use but no cell segment, so the
  // whole memory picture of the host is visible while planning.
  const onCpu = currentComputeMode(pfx) === "cpu";
  const clientRam = (pfx === "tr-" && CELL_FORM.held.cpu && CELL_FORM.held.cpu.ram) || {};
  const ramTotal = pfx === "tr-" ? Number(clientRam.totalGb || 0)
    : Number(state.memory?.totalMiB || 0) / 1024;
  const ramFree = pfx === "tr-" ? Math.max(0, ramTotal - Number(clientRam.usedGb || 0))
    : Number(state.memory?.availableMiB || 0) / 1024;
  const allGpus = computeTargetGpus(pfx);
  const selIdx = cards || computeSelectedGpuIdx(pfx);
  const gs = (selIdx && selIdx.length) ? allGpus.filter((g) => selIdx.includes(Number(g.index))) : allGpus;
  const vramTotal = gs.reduce((sum, g) => sum + Number(g.memoryTotalMiB || 0) / 1024, 0);
  const vramFree = gs.reduce((sum, g) => sum + gpuFreeMiB(g) / 1024, 0);

  // Stacked segments over TOTAL: [already in use] + [this cell] + [free].
  // Two different questions, depending on whether the cell already runs:
  //   parked  → "starting this WILL COST x" — a planned segment appended past
  //             the pool's current use, with the won't-fit check.
  //   running → "this cell IS COSTING x" — its share is ALREADY inside the used
  //             figure, so it gets carved out of that block and highlighted
  //             rather than added; appending it would count the cell twice.
  const pool = (icon, label, totalGb, freeGb, addGb, ownGb, note = "", { exact = false, plan = "", ceiling = null, holds = null, headroomGb = 0, peakScale = null } = {}) => {
    if (!totalGb) return "";
    const usedGb = Math.max(0, totalGb - freeGb);
    const mine = Math.min(ownGb, usedGb);            // never wider than the used block
    const othersPct = Math.min(100, ((usedGb - mine) / totalGb) * 100);
    const minePct = Math.min(100 - othersPct, (mine / totalGb) * 100);
    // headroomGb: what the scout leaves the system beyond a promise — it refuses at the first MiB past free less this.
    const overflow = addGb > freeGb - headroomGb + (exact ? 0 : 1);
    const addPct = Math.min(100 - othersPct - minePct, (addGb / totalGb) * 100);
    const marks = peakScale?.({ totalGb, othersGb: usedGb - mine }) ?? { tick: "", line: "" };   // the peak's second mark and line (issue #712)
    const kind = overflow ? "bad" : (freeGb - headroomGb - addGb < 1 ? "warn" : "good");
    const head = mine
      ? `<span class="aside-pool-mine">this cell <strong>${MachineSize.pageGb(mine)}</strong></span>`
      : (addGb ? `<span>≈ <strong>${MachineSize.pageGb(addGb)}</strong>${overflow ? `<span class="aside-vram-overflow"> ${CaravanIcon.html("error")} won't fit</span>` : ""}</span>` : "");
    return `
      <div class="aside-pool">
        <div class="aside-pool-head">
          <span class="aside-pool-name">${icon} ${label}${note ? ` <span class="aside-pool-note">· ${escapeHtml(note)}</span>` : ""}</span>
          ${head}
        </div>
        <div class="aside-vram-scale">${marks.tick}<div class="aside-vram-track" title="${MachineSize.pageGb(usedGb)} in use${mine ? ` (${MachineSize.pageGb(mine)} of it this cell)` : ""}${addGb ? ` · ${MachineSize.pageGb(addGb)} this cell would add` : ""} · ${MachineSize.pageGb(totalGb)} total ${label}">
          <div class="aside-vram-fill used" style="width:${othersPct.toFixed(1)}%"></div>
          ${mine ? `<div class="aside-vram-fill mine" style="width:${minePct.toFixed(1)}%"></div>` : ""}
          ${addGb ? `<div class="aside-vram-fill ${kind}" style="width:${addPct.toFixed(1)}%"></div>` : ""}
        </div></div>
        <div class="aside-vram-label">
          <span>${usedGb > 0.05 ? `${MachineSize.pageGb(usedGb)} used · ` : ""}${MachineSize.pageGb(freeGb)} free / ${MachineSize.pageGb(totalGb)}</span>
        </div>
        ${marks.line}${plan ? `<div class="aside-vram-plan">${escapeHtml(plan)}</div>` : ""}
        ${holds ? `<div class="aside-vram-plan aside-pool-holds" title="${escapeHtml(holds.title)}">${escapeHtml(holds.text)}</div>` : ""}
        ${ceiling ? `<div class="aside-vram-plan aside-pool-ceiling" title="${escapeHtml(ceiling.title)}">${escapeHtml(ceiling.text)}</div>` : ""}
      </div>`;
  };
  // Name the card on the VRAM row — the standalone GPU panel is gone, and this
  // is the only place left that says WHICH card the free/total belongs to.
  const cardNote = gs.length === 1 ? shortGpuName(gs[0].name) : (gs.length > 1 ? `${gs.length} GPUs` : "");
  // A live cell reports what it ACTUALLY holds: gpuMem is per-process GPU memory
  // (nvidia-smi compute-apps, summed over the cell's PIDs, so a forked vLLM
  // worker counts too). RAM has no equally honest source — llama.cpp mmaps its
  // weights, so RSS tracks page cache more than the cell's own cost — hence RAM
  // keeps the estimate, only moved inside the used block once the cell is live.
  const { live, totalGb: ownVram } = cellHolds(pfx);
  // A promised weight on the RAM pool: the GPU runners that keep their weights in memory (a CPU target's own figure is the sum above).
  const planned = !live ? ramPlan : null;
  const promised = planned?.reserveMiB > 0 && !onCpu ? planned : null;
  const ramOpts = RamPlan.poolOptions(planned, promised);
  // A size nobody knows adds nothing to either pool, and says so above them.
  const sizeGb = runtimeSizeGb ?? 0;
  const unknownLine = runtimeSizeGb === null
    ? `<div class="aside-vram-empty" data-t="cell-remote-estimate-unknown">${escapeHtml(unknown || t("estimateUnknown"))}</div>` : "";
  const peaks = PeakMark.scales(peak, { ramPlan, sizeGb, onCpu, cards: gs.map((g) => Number(g.index)) });
  el.innerHTML = unknownLine + pool(CaravanIcon.html("ram"), "RAM", ramTotal, ramFree, (onCpu && !live) ? sizeGb : (promised ? promised.addGb : 0),
                                (onCpu && live) ? sizeGb : 0, "", { ...ramOpts, peakScale: peaks.ram })
    + pool(CaravanIcon.html("gpu"), "VRAM", vramTotal, vramFree, (!onCpu && !live) ? sizeGb : 0, ownVram, cardNote,
           { exact: hard, plan: vramNote, peakScale: peaks.cards }) + peaks.warn;
}

export function renderModelInsight(pfx = "") {
  const box = $(pfx + "modelInsight");
  if (!box) return;
  refreshPlacementMap(pfx);
  const selectedMmproj = $(pfx + "MMPROJ_FILE")?.value;
  const { selected, selectedMmprojRow } = selectedModelRows(pfx);
  if (!selected) {
    box.innerHTML = "";
    refreshAsidePanels(pfx);   // no model, no estimate — the bar says so
    return;
  }

  const badges = [];
  if (selected.capability === "vision_likely" || selected.suggestedMmproj) badges.push(mbadge("mmproj", `${CaravanIcon.html("projector")} mmproj`));
  if (selected.suggestedDraft || selected.hasMtpBuiltin) badges.push(mbadge("mtp", `${CaravanIcon.html("mtp")} mtp`));
  if (selected.capability === "embedding_likely") badges.push(mbadge("embed", `${CaravanIcon.html("embedding")} embed`));

  const { modelSize, mmprojSize, draft, draftSize, fileTotalSize, kvSize, batchSize, batchUnknown, runtimeSize } = estimateRuntimeMemoryGb(pfx);
  const unknown = batchUnknown ? escapeHtml(t(batchUnknown)) : "";
  const buffers = unknown ? t("unknown") : batchSize ? MachineSize.pageGb(batchSize) : "n/a";
  // The draft has a dash for a missing file and a note about placement and uncounted weights (CellDraft).
  const draftFigure = draft ? (draftSize === null ? "—" : MachineSize.pageGb(draftSize)) : "";
  const draftHook = draft ? `data-t="cell-remote-draft" data-t-state="${draft.state}"` : "";
  const draftWords = draft?.describe(MachineSize.pageGb);
  const draftNote = draftWords ? escapeHtml(t(draftWords.key, draftWords.args)) : "";
  const cpuMode = computeIsCpu(pfx);
  // Judge each pool by its share when the split is known.
  const split = offloadSplit(pfx);
  const vramNeed = split.known ? split.vramGb : runtimeSize;
  const ramNeed = split.known && split.ramGb > 0 ? split.ramGb : runtimeSize;
  const fit = cpuMode
    ? ramFitForPfx(runtimeSize, pfx)
    : (pfx ? vramFitForPfx(vramNeed, pfx) : vramFit(vramNeed));
  const ram = ramFit(cpuMode ? runtimeSize : ramNeed);
  const splitChip = (!cpuMode && split.partial)
    ? `<div class="size-chip estimate split-chip"><span>${t("offloadSplit")}</span><strong>${
        t("offloadSplitValue", { n: split.layersGpu, total: split.layers,
                                 vram: split.vramGb > 0.05 ? MachineSize.pageGb(split.vramGb) : `0 ${MachineSize.pageUnit}`,
                                 ram: split.ramGb > 0.05 ? MachineSize.pageGb(split.ramGb) : `0 ${MachineSize.pageUnit}` })
      }</strong></div>`
    : "";
  const sizeChips = `
    <div class="size-grid">
      <div class="size-chip"><span>${t("modelSize")}</span><strong>${MachineSize.pageGb(modelSize)}</strong></div>
      <div class="size-chip"><span>${t("mmprojSize")}</span><strong>${selectedMmprojRow ? MachineSize.pageGb(mmprojSize) : "none"}</strong></div>
      ${draft ? `<div class="size-chip"><span>${t("draftSize")}</span><strong>${draftFigure}</strong></div>` : ""}
      <div class="size-chip"><span>${t("fileTotalSize")}</span><strong>${MachineSize.pageGb(fileTotalSize)}</strong></div>
      <div class="size-chip estimate"><span>${t("kvCacheSize")}</span><strong>${kvSize ? MachineSize.pageGb(kvSize) : "n/a"}</strong></div>
      <div class="size-chip estimate"><span>${t("batchBufferSize")}</span><strong>${buffers}</strong></div>
      <div class="size-chip estimate runtime-total ${fit.kind}"><span>${t("runtimeSize")}</span><strong>${unknown || (kvSize ? MachineSize.pageGb(runtimeSize) : "n/a")}</strong></div>
      <div class="size-chip estimate ${fit.kind}"><span>${cpuMode ? t("ramFit") : t("vramFit")}</span><strong>${fit.html}</strong></div>
      <div class="size-chip estimate ram-fit ${ram.kind}"><span>${t("ramFit")}</span><strong>${ram.html}</strong></div>
      ${splitChip}
    </div>
  `;

  const warning = selected.capability === "vision_likely" && !selectedMmproj
    ? `<div class="insight-warn">${t("chooseProjectorHint")}</div>`
    : "";

  const mtpBuiltinLine = (selected.hasMtpBuiltin && !selected.suggestedDraft)
    ? `<div class="insight-mtp-builtin">${CaravanIcon.html("mtp")} ${t("mtpBuiltinBadge")} — ${t("mtpBuiltinExplain")}</div>`
    : "";
  const draftLine = (px) => (draft ? `<div class="insight-draft" style="font-size:${px}px;color:var(--muted)">${CaravanIcon.html("mtp")} ${draftNote}</div>` : "");
  // The depth of the held draft the build's aliases do not take (cell-config.js DraftDepth): named here, where the draft is said.
  const depth = FormSpeculation.of(pfx);
  const depthLine = (px) => depth.unplaced.map((one) => `<div class="insight-warn" style="font-size:${px}px"`
    + ` data-t="cell-remote-draft-depth" data-t-state="${escapeHtml(one.why)}">${escapeHtml(t("draftDepthUnplaced"))}`
    + ` ${escapeHtml(AdviceWrites.said(one, depth.aliases?.number || ""))}</div>`).join("")
    // The type and the layers a build on values could not take (#651 step 5): no alias holds the role on its engine ID, or its holder
    // refuses the word — named where the depth is.
    + AliasRoles.unwritten(depth, depth.aliases?.number || "", t).map((one) => `<div class="insight-warn" style="font-size:${px}px"`
      + ` data-t="cell-remote-draft-role" data-t-state="${escapeHtml(one.state)}">${escapeHtml(one.words)}</div>`).join("");

  if (pfx) {
    // Compact layout for edit modals (te-, tr-)
    const fmt = (v) => v ? MachineSize.pageGb(v) : "n/a";
    const vramPill = fit.kind ? `<span class="size-chip-inline ${fit.kind}">${fit.html}</span>` : "";
    const ramPill = (pfx !== "tr-" && ram.kind)
      ? `<span class="size-chip-inline ${ram.kind}" style="border-style:dashed">${ram.html}</span>`
      : "";
    const warnLine = warning ? `<div class="insight-warn" style="font-size:11px">${t("chooseProjectorHint")}</div>` : "";
    const mtpBuiltinCompact = (selected.hasMtpBuiltin && !selected.suggestedDraft)
      ? `<div style="font-size:11px;color:var(--muted)">${CaravanIcon.html("mtp")} ${t("mtpBuiltinBadge")} — ${t("mtpBuiltinExplain")}</div>`
      : "";

    box.innerHTML = `
      <div style="display:flex;align-items:center;flex-wrap:wrap;gap:6px">
        ${badges.join("")}
      </div>
      <div style="display:flex;align-items:center;flex-wrap:wrap;gap:4px 10px;font-size:12px;color:var(--muted)">
        <span>${t("modelSize")} <strong style="color:var(--text)">${fmt(modelSize)}</strong></span>
        ${selectedMmprojRow ? `<span style="color:var(--line)">${CaravanIcon.html("add")}</span>
        <span>${t("mmprojSize")} <strong style="color:var(--text)">${fmt(mmprojSize)}</strong></span>` : ""}
        ${draft ? `<span style="color:var(--line)">${CaravanIcon.html("add")}</span>
        <span ${draftHook}>${t("draftSize")} <strong style="color:var(--text)">${draftFigure}</strong></span>` : ""}
        ${selectedMmprojRow || draft ? `<span style="color:var(--line)">=</span>
        <span>${t("fileTotalSize")} <strong style="color:var(--text)">${fmt(fileTotalSize)}</strong></span>` : ""}
        <span style="color:var(--line)">|</span>
        <span>KV≈<strong style="color:var(--text)">${fmt(kvSize)}</strong></span>
        <span>${t("batchBufferSize")} <strong style="color:var(--text)">${buffers}</strong></span>
        <span style="color:var(--line)">|</span>
        <span>${t("runtimeSize")} <strong style="color:var(--text);font-size:13px">${unknown || fmt(runtimeSize)}</strong></span>
        ${vramPill}
        ${ramPill}
      </div>
      ${split.partial ? `<div class="insight-split" style="font-size:11px">${CaravanIcon.html("size")} ${
        t("offloadSplitValue", { n: split.layersGpu, total: split.layers,
                                 vram: split.vramGb > 0.05 ? MachineSize.pageGb(split.vramGb) : `0 ${MachineSize.pageUnit}`,
                                 ram: split.ramGb > 0.05 ? MachineSize.pageGb(split.ramGb) : `0 ${MachineSize.pageUnit}` })
      }</div>` : ""}
      ${draftLine(11)}
      ${depthLine(11)}
      ${mtpBuiltinCompact}
      ${warnLine}
    `;
    refreshAsidePanels(pfx, split.known && !cpuMode ? split.vramGb : runtimeSize, batchUnknown);
  } else {
    // Full tile layout
    box.innerHTML = `
      <div class="badge-row">${badges.join("")}</div>
      ${sizeChips}
      ${draftLine(12)}
      ${depthLine(12)}
      ${mtpBuiltinLine}
      ${warning}
    `;
  }
}

export function renderField(field, pfx = "") {
  const div = document.createElement("div");
  div.className = "field";
  // Every field is addressable by name. The config search and the
  // hover-a-flag-find-its-input link both resolve through this one attribute,
  // so a field added later is covered by having been rendered at all — there is
  // no second registry that could quietly omit it.
  div.dataset.field = field;
  const help = fieldHelp(field);
  const fid = pfx + field;
  const labelRow = pfx
    ? `<div class="label-row"><label for="${fid}">${field}</label><button class="tip-trigger" type="button" data-fieldhelp="${field}" aria-label="${field}: ${escapeHtml(help)}">${CaravanIcon.html("help")}<span class="tooltip" role="tooltip">${escapeHtml(help)}</span></button></div>`
    : labelWithTip(field);

  if (toggleFields.includes(field)) {
    const checked = toggleChecked(field);
    div.innerHTML = `
      ${labelRow}
      <label class="check-row" for="${fid}">
        <input id="${fid}" name="${field}" type="checkbox" ${checked ? "checked" : ""}>
        <span>${checked ? t("enabled") : t("disabled")}</span>
      </label>
      <p>${help}</p>
    `;
    const input = div.querySelector("input");
    syncToggleLabel(input);
    input.addEventListener("change", () => {
      if (optionalToggleFields.includes(field)) dirtyOptionalToggles.add(field);
      syncToggleLabel(input);
      renderModelInsight(pfx);
    });
  } else if (field === "BATCH_SIZE" || field === "UBATCH_SIZE") {
    div.innerHTML = `
      ${labelRow}
      <div class="batch-combo">
        <input id="${fid}" name="${field}" type="number" min="1" value="${escapeHtml(state.config[field] || "")}">
        <button class="batch-scale-btn" type="button" data-scale="0.5">÷2</button>
        <button class="batch-scale-btn" type="button" data-scale="2">×2</button>
      </div>
      <p>${help}</p>
    `;
    const input = div.querySelector("input");
    input.addEventListener("input", () => renderModelInsight(pfx));
    div.querySelectorAll(".batch-scale-btn").forEach(btn => {
      btn.addEventListener("click", () => {
        const v = Math.max(1, Math.round(Number(input.value || 0) * Number(btn.dataset.scale)));
        input.value = v;
        input.dispatchEvent(new Event("input", { bubbles: true }));
      });
    });
  } else if (field === "CTX_SIZE") {
    // Wider than a normal field, with a live YaRN chip beside the input: the
    // fine-print hint alone was invisible in this dense grid — the operator
    // typed 300000 and saw nothing change. The caravan stretches no window by
    // itself (#651): past the training the chip writes YaRN into the build when
    // pressed, and once set, a press takes its values away (YarnChip).
    div.classList.add("ctx-size-field");
    div.innerHTML = `
      ${labelRow}
      <div class="ctx-size-row">
        <div class="batch-combo">
          <input id="${fid}" name="${field}" value="${escapeHtml(state.config[field] || "")}">
          <button class="batch-scale-btn" type="button" data-scale="0.5">÷2</button>
          <button class="batch-scale-btn" type="button" data-scale="2">×2</button>
          <button class="batch-scale-btn ctx-native-btn" type="button" data-ctx-native="1" data-t="cell-ctx-native" hidden>${CaravanIcon.html("trained")}</button>
        </div>
        <button type="button" class="yarn-chip" id="${fid}-yarn-chip" data-t="cell-yarn-chip" hidden></button>
      </div>
      <p class="ctx-yarn-hint" data-t="cell-ctx-yarn-hint" hidden></p>
      <p>${help}</p>
    `;
    const input = div.querySelector("input");
    input.addEventListener("input", () => { updateCtxYarnHint(pfx); renderModelInsight(pfx); });
    div.querySelector(".yarn-chip").addEventListener("click", () => YarnChip.press(pfx));
    // Same halve/double affordance the batch fields carry — context is the
    // other number an operator walks up and down by powers of two, and it is
    // the one where the next step may cross the model's trained window, where
    // the chip offers YaRN, so the chip has to re-read after every press.
    div.querySelectorAll(".batch-scale-btn[data-scale]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const v = Math.max(1, Math.round(Number(input.value || 0) * Number(btn.dataset.scale)));
        input.value = v;
        input.dispatchEvent(new Event("input", { bubbles: true }));
      });
    });
    // 🎓 — the trained window in one press (see applyCtxNative). Shown only
    // while something knows the number; the label IS the number.
    div.querySelector("[data-ctx-native]").addEventListener("click", () => applyCtxNative(pfx));
  } else {
    // Fields with a closed value set get a datalist: every legal value becomes
    // discoverable without taking away free text, so a value llama.cpp adds
    // tomorrow is still typeable today.
    const choices = fieldChoices[field];
    const listId = choices ? `${fid}-choices` : "";
    // A secret (the engine's API key) is drawn by dots, and the browser is asked not to offer or keep it as a password.
    const secret = secretFields.includes(field) ? ` type="password" autocomplete="off" spellcheck="false"` : "";
    div.innerHTML = `
      ${labelRow}
      <input id="${fid}" name="${field}"${secret} value="${escapeHtml(state.config[field] || "")}"${
        listId ? ` list="${escapeHtml(listId)}"` : ""}>
      ${choices ? `<datalist id="${escapeHtml(listId)}">${
        choices.map((v) => `<option value="${escapeHtml(v)}"></option>`).join("")}</datalist>` : ""}
      <p>${help}</p>
    `;
    div.querySelector("input")?.addEventListener("input", () => {
      // The chip reads whether YaRN is set from the fields of the aliases it goes to (YarnChip), whichever fields they are.
      updateCtxYarnHint(pfx);
      renderModelInsight(pfx);
    });
  }
  attachFavStar(div, field, pfx);
  return div;
}

/** The aliases of the engine ID the form's build is on — the one the form saves, else its engine's first (build-values.js
 *  AdviceWrites.aliasesOf) — where the advice the form writes by itself goes, with the fields of their roles by the runner's registry row;
 *  null while the page has not read them. */
class FormAliases {
  static of(pfx) {
    return AdviceWrites.aliasesOf(pfx === "tr-" ? CELL_FORM.engineId?.() : "", effectiveRunnerId(pfx), runnerRow(pfx));
  }

  /** What the form's inputs hold for the fields the aliases read. */
  static words(pfx, aliases) {
    return Object.fromEntries((aliases ? [...aliases.carried] : []).map((field) => [field, $(pfx + field)?.value]));
  }
}

/**
 * The speculation of the draft the form's field HOLDS (cell-config.js ModelPick.speculation), asked of the form as it stands: the type
 * goes into the field of the role `draft-type`, the switch says whether the start speculates, and the depth goes into the fields of the
 * alias the build's aliases put it on (build-values.js AdviceWrites). The pick writes it (`write`), and writes it again when the page's
 * aliases come after a pick that found them unread — then only into a field that holds nothing or what our own pick wrote
 * (data-auto-advice): a value the operator typed stays. The insight names the depth the aliases do not take from the same asking (`of`).
 *
 * A build on values (#651 step 5, the coordinator's variant 1: the form works only on values) takes all of it into its values, never into
 * the fields its move left: the type and the draft's layers into the values of the aliases that hold the roles `draft-type` and
 * `draft-layers` on its engine ID, the depth by the rule of advice onto the alias whose command writes its flag (build-values.js
 * AdviceValues), what our own pick wrote held by the form (CellForm `advised`). A role no alias holds there is named, not written.
 */
export class FormSpeculation {
  /** The asking for the form with prefix `pfx`: `{ aliases, unplaced, unheld, refused, said, onValues }`, `said` null for a form with no
   *  draft field; `unheld` and `refused` the roles of a build on values its aliases do not take (CellForm.placeRoles). `draftChanged`: the
   *  pick has just put another draft file into the field. */
  static of(pfx, draftChanged = false) {
    const draftEl = $(pfx + "SPEC_DRAFT_MODEL_FILE");
    const aliases = FormAliases.of(pfx);
    const onValues = pfx === "tr-" && !!CELL_FORM.values;
    if (!draftEl) return { aliases, unplaced: [], unheld: [], refused: [], said: null, onValues };
    const current = onValues ? { values: CELL_FORM.valuesNow(), auto: { ...CELL_FORM.advised } } : {
      values: FormAliases.words(pfx, aliases),
      auto: Object.fromEntries((aliases ? [...aliases.carried] : []).map((field) => [field, $(pfx + field)?.dataset?.autoAdvice])),
    };
    const said = ModelPick.speculation({
      held: draftEl.value, row: modelsByPath().get($(pfx + "MODEL_FILE")?.value || "") || null, runner: runnerRow(pfx),
      rowOf: (path) => modelsByPath().get(path), current, draftChanged,
      places: (advice) => (onValues ? new AdviceValues(advice, aliases) : new AdviceWrites(advice, aliases)),
    });
    const placed = onValues ? CELL_FORM.placeRoles(said.roles) : null;
    return { aliases, unplaced: said.unplaced, unheld: placed?.unheld || [], refused: placed?.refused || [], said, onValues };
  }

  /** Writes the speculation into the form. With the aliases not read yet, asks for them once and writes again when they come. */
  static write(pfx, draftChanged = false) {
    const { aliases, said, onValues } = FormSpeculation.of(pfx, draftChanged);
    if (!said) return;
    if (onValues) {
      FormSpeculation.writeValues(pfx, said, draftChanged);
      return;
    }
    const typeEl = said.type.field ? $(pfx + said.type.field) : null;
    if (typeEl) {
      if (typeEl.value !== said.type.word) typeEl.value = said.type.word;
      const specEnabledEl = $(pfx + "SPEC_ENABLED");
      if (specEnabledEl) { specEnabledEl.checked = said.spec; syncToggleLabel(specEnabledEl); }
    }
    for (const [field, word] of Object.entries(said.writes)) {
      const el = field === said.type.field ? null : $(pfx + field);
      if (el) { el.value = word; el.dataset.autoAdvice = word; }
    }
    // A reading that came and failed to make a catalog is not asked again: the form names the advice unread, as the Settings tab does.
    if (!aliases && said.unplaced.length && !AliasCatalogReader.PAGE.data) {
      AliasCatalogReader.PAGE.read().then(() => FormSpeculation.write(pfx), () => null)
        .then(() => { renderModelInsight(pfx); renderCellPreviews(pfx); });
    }
  }

  /** The speculation `said` written into the values of a build on values (CellForm.write), and the switch set where an alias holds the
   *  role `draft-type`, as a build on fields sets it where it has the type's field. With the aliases not read, nothing is written: the
   *  form asks for them once and writes the pick again when they come — the layers of a new draft among it (`draftChanged`). */
  static writeValues(pfx, said, draftChanged) {
    const wrote = CELL_FORM.write({ roles: said.roles, values: said.advised, advised: true });
    if (wrote?.unread) {
      if (AliasCatalogReader.PAGE.data) return;
      AliasCatalogReader.PAGE.read().then(() => FormSpeculation.write(pfx, draftChanged), () => null)
        .then(() => { renderModelInsight(pfx); renderCellPreviews(pfx); });
      return;
    }
    const specEnabledEl = $(pfx + "SPEC_ENABLED");
    if (specEnabledEl && CELL_FORM.holdsRole(AliasRoles.DRAFT_TYPE)) { specEnabledEl.checked = said.spec; syncToggleLabel(specEnabledEl); }
  }

  /** The switch above the speculation turned `on` or off. On: the type the draft file the field holds is for, as the pick writes it —
   *  the family's type alone went over a DFlash sidecar, which then starts as an MTP head and drafts nothing. Off: the builder's "none"
   *  (CellDraft.OFF), the draft file kept for the switch turned on again — off wrote an empty type until 2026-11-07, and the builder
   *  launches a file named with no type by the file's own: a switched-off draft still loaded. A build on values takes the type into the
   *  value of the alias that holds the role `draft-type` (CellForm.write: its answer, for the switch to name what it did not write); a
   *  build on fields into the role's field, and the answer is null. */
  static switch(pfx, on) {
    const word = on ? DraftFile.cellType($(pfx + "SPEC_DRAFT_MODEL_FILE")?.value || "") : CellDraft.OFF;
    if (pfx === "tr-" && CELL_FORM.values) return CELL_FORM.write({ roles: { [AliasRoles.DRAFT_TYPE]: word } });
    const field = AliasRoles.field(runnerRow(pfx), AliasRoles.DRAFT_TYPE);
    const el = field ? $(pfx + field) : null;
    if (el) el.value = word;
    return null;
  }
}

/**
 * Prefixed version — works for any form prefix (e.g. "tr-" for remote modal).
 * Writes what the model pick writes beside the model — the alias, the projector, the draft and the speculation (cell-config.js
 * ModelPick.writes, the rule the launch builder writes the same fields with) — all but those the cell's runner names itself
 * (ModelCompanions.owned) — then draws the previews from them (renderCellPreviews) — writing the fields and drawing from them are one
 * call, so neither can be reordered away from the other. Called on MODEL_FILE change, on form open and on a backup load.
 * `saved`: the form opens on a saved build. It shows what the record says and writes nothing of its own over it (#750).
 */
export function maybeAutofillModelHelpersPfx(pfx, opts = {}) {
  const modelVal = $(pfx + "MODEL_FILE")?.value || "";
  const selected = modelsByPath().get(modelVal);
  const aliasEl = $(pfx + "ALIAS");
  const draftEl = $(pfx + "SPEC_DRAFT_MODEL_FILE");
  // What the fields hold, and what our own last pick wrote into them (a value the operator typed is neither of these). The speculation is
  // asked again below of the draft the field kept (FormSpeculation): what this pick's own says of it, the form does not write.
  const current = {
    values: { ALIAS: aliasEl?.value, MMPROJ_FILE: $(pfx + "MMPROJ_FILE")?.value, SPEC_DRAFT_MODEL_FILE: draftEl?.value },
    autoAlias: aliasEl?.dataset?.autoAlias,
  };
  const { writes } = opts.saved ? { writes: {} } : ModelPick.writes({
    model: modelVal, row: selected, runner: runnerRow(pfx), rowOf: (path) => modelsByPath().get(path),
    artifact: (state.artifacts || []).find((a) => a.path === modelVal), current, follow: !!opts.aliasFollow,
    keepDraft: !opts.aliasFollow,
  });

  // CTX_SIZE placeholder — the model's own native window, read from the GGUF header. Not a value: the field stays whatever the operator
  // set, but an emptied field now says what the model itself was trained to (and going past it is a conscious YaRN decision, not a guess).
  const ctxEl = $(pfx + "CTX_SIZE");
  if (ctxEl) {
    const nativeCtx = Number(selected?.ggufMeta?.contextLength || 0);
    ctxEl.placeholder = nativeCtx > 0 ? String(nativeCtx) : "";
    updateCtxYarnHint(pfx);
  }

  // The pickers' options are those of the model the form held a moment ago: a <select> drops a value it has no
  // option for, so the companions are written only after the options of THIS model are drawn.
  drawModelPickers(pfx);

  if (aliasEl && writes.ALIAS !== undefined) { aliasEl.value = writes.ALIAS; aliasEl.dataset.autoAlias = writes.ALIAS; }
  const mmprojEl = $(pfx + "MMPROJ_FILE");
  if (mmprojEl && writes.MMPROJ_FILE !== undefined && mmprojEl.value !== writes.MMPROJ_FILE) {
    mmprojEl.value = writes.MMPROJ_FILE;
    mcUpdateTrigger(mmprojEl);
  }
  // OFFLOAD_MMPROJ — the projector offloaded when there is one to offload. Only the operator's pick writes it, and what a pick writes it STATES (as a
  // press does): a box ticked and not stated is read «» and builds --no-mmproj-offload under a ticked box. A form opened, or a backup loaded, shows its config.
  const offloadEl = $(pfx + "OFFLOAD_MMPROJ");
  if (offloadEl && writes.OFFLOAD_MMPROJ !== undefined && opts.aliasFollow) {
    const wantOffload = writes.OFFLOAD_MMPROJ === "1";
    if (offloadEl.type === "checkbox") {
      if (offloadEl.checked !== wantOffload) offloadEl.checked = wantOffload;
      syncToggleLabel(offloadEl);
    } else if (offloadEl.value !== writes.OFFLOAD_MMPROJ) offloadEl.value = writes.OFFLOAD_MMPROJ;
    if (optionalToggleFields.includes("OFFLOAD_MMPROJ")) dirtyOptionalToggles.add("OFFLOAD_MMPROJ");
  }
  if (draftEl && !opts.saved) {
    const draftWas = draftEl.value;
    if (writes.SPEC_DRAFT_MODEL_FILE !== undefined && draftEl.value !== writes.SPEC_DRAFT_MODEL_FILE) {
      draftEl.value = writes.SPEC_DRAFT_MODEL_FILE;
      mcUpdateTrigger(draftEl);
    }
    // What the field HOLDS is the fact: a picker's <select> drops a value it has no option for, so the type, the depth and the switch
    // follow the file the field kept, not the one the pick asked for (cell-config.js ModelPick.speculation, the same rule the builder
    // applies to the file it writes itself).
    FormSpeculation.write(pfx, draftWas !== draftEl.value);
  }

  // Embedding models default to CPU (light & bursty — keep VRAM for chat); otherwise just sync the compute-target cards to the current fields.
  if (!opts.saved && selected?.capability === "embedding_likely" && computeTargetGpus(pfx).length) {
    applyComputeTarget(pfx, { mode: "cpu" });
  } else {
    refreshComputeTarget(pfx);
  }

  renderModelSelects(pfx); // re-filter companion dropdowns for the newly selected model
  renderChatTemplateHint(pfx);
  syncFavoriteMirrors(pfx);
  renderModelInsight(pfx);
  // The previews come LAST, after every write above: each runner's command is built from fields this function has just rewritten (ALIAS,
  // the draft, and the pick's own MODEL_FILE). Drawn earlier — by the runner switch that runs before this on a pick, or by
  // applyConfigToForm on an opening — a preview names what these writes replaced. Whichever runner the form is on.
  renderCellPreviews(pfx);
}

// Auto-parse EXTRA_ARGS: pull any flag that has a dedicated form field out of the
// raw box and into its field, leaving only truly-extra flags. The flag→field map
// lives on the controller (single source of truth, inverse of build_llama_args).
// A build on values takes its flags into its values instead (hoistIntoValues).
export async function hoistExtraArgs(pfx = "") {
  const el = $(pfx + "EXTRA_ARGS");
  const runner = runnerRow(pfx);
  if (!el || (runner && !usesLlamaConfig(runner.id))) return;
  const text = (el.value || "").trim();
  if (!text) return;
  if (pfx === "tr-" && CELL_FORM.values) return hoistIntoValues(pfx, el, text);
  let res;
  try {
    res = await api("/api/parse-extra-args", { method: "POST", body: JSON.stringify({ extraArgs: text }) });
  } catch { return; }
  const rec = res.recognized || {};
  const applied = [];
  for (const [field, value] of Object.entries(rec)) {
    const f = $(pfx + field);
    // A flag with no field of the form stays in the box as typed (`--port`: a cell's port is its scout's to lease at each start,
    // and no form has one); a locked field is not written either.
    if (!f || f.readOnly || f.disabled) continue;
    if (f.type === "checkbox") {
      f.checked = (String(value) === "1");
      if (optionalToggleFields.includes(field)) dirtyOptionalToggles.add(field);
      syncToggleLabel(f);
    } else {
      f.value = value;
      if (f.tagName === "SELECT") mcUpdateTrigger(f);
    }
    applied.push(field);
  }
  if (!applied.length) return;  // nothing we could hoist → leave EXTRA_ARGS as typed
  el.value = res.remaining || "";
  try { syncCompanionMuting(pfx); } catch {}
  renderModelInsight(pfx);
  refreshComputeTarget(pfx);
  renderCommandPreview(pfx);
  toast(`EXTRA_ARGS → ${applied.join(", ")}`);
}

/** The hoist of a build on values (#651 step 5, the coordinator's variant 1, point 3): the flags of its own words go into its values by
 *  the one rule of advice (OwnWordsMove) in one write — no field between, so the fields a move left stay its way back —, the rest stays in
 *  the box. What moved is said with what did not: a flag no alias on the engine ID writes, two aliases write, or a template refuses. A box
 *  of words no alias writes stays as typed and says nothing: own words are their place (the YaRN pair is one), and a word at every leaving
 *  of the box would be noise. While the aliases are not read nothing moves, and that is said. */
function hoistIntoValues(pfx, el, text) {
  const aliases = FormAliases.of(pfx);
  if (!aliases) {
    toast(CELL_FORM.unwrittenWords({ unread: true }));
    return;
  }
  const move = new OwnWordsMove(text, aliases);
  const unplaced = move.unplaced.filter((one) => move.moved || one.why !== "none").map((one) => AdviceWrites.said(one, aliases.number));
  if (move.moved) {
    el.value = move.kept;
    CELL_FORM.write({ values: move.writes });
    renderModelInsight(pfx);
    refreshComputeTarget(pfx);
  }
  const names = Object.keys(move.writes).map((id) => aliases.catalog.alias(id)?.name || id);
  const said = [...(names.length ? [`EXTRA_ARGS → ${names.join(", ")}.`] : []), ...unplaced].join(" ");
  if (said) toast(said);
}

export function renderFields(pfx = "") {
  const wrap = $(pfx + "dynamicFields");
  if (!wrap) return;
  // Save panels before clearing (they may already live inside dynamicFields from a previous call)
  const ctPanel = document.getElementById((pfx || "") + "chatTemplatePanel");
  wrap.innerHTML = "";
  // The previous render may have moved this input outside the tabs to a package panel.
  FieldSlots.clear(pfx);

  const tabsEl = document.createElement("div");
  tabsEl.className = "advanced-tabs";

  const bar = document.createElement("div");
  bar.className = "advanced-tab-bar";

  const body = document.createElement("div");
  body.className = "advanced-tab-body";

  // Favorites tab (first): aggregates the fields the user starred elsewhere.
  // Active by default only when non-empty, so an empty Favorites doesn't hijack
  // the form. Uses the panel id "fav" (not a number) so the numeric indices of
  // the other tabs — and the chat-template transplant into panel "3" — are
  // unaffected.
  const favActive = getFavFields().filter((f) => f !== "EXTRA_ARGS").length > 0;
  const favBtn = document.createElement("button");
  favBtn.className = "advanced-tab-btn" + (favActive ? " active" : "");
  favBtn.type = "button";
  CaravanIcon.paint(favBtn, "favorite", t("tabFavorites"));
  favBtn.dataset.i18n = "tabFavorites";   // refreshed in place on language switch
  favBtn.dataset.advTab = "fav";
  bar.appendChild(favBtn);

  const favPanel = document.createElement("div");
  favPanel.className = "advanced-tab-panel" + (favActive ? " active" : "");
  favPanel.dataset.advPanel = "fav";
  // Pinned first row: the manual extra-args box lives here (its canonical input,
  // full-width). It is always present and cannot be un-starred.
  const favExtraSection = document.createElement("section");
  favExtraSection.className = "advanced-group extra-args-group";
  favExtraSection.innerHTML = `<h3 data-i18n="advancedExtraArgs">${t("advancedExtraArgs")}</h3><div class="advanced-grid extra-args-grid"></div>`;
  const favExtraField = renderField("EXTRA_ARGS", pfx);
  favExtraField.querySelector(".fav-star")?.remove();
  // Auto-hoist known flags into their fields on blur / paste.
  const extraInput = favExtraField.querySelector("input, textarea");
  if (extraInput) {
    extraInput.addEventListener("blur", () => hoistExtraArgs(pfx));
    extraInput.addEventListener("paste", () => setTimeout(() => hoistExtraArgs(pfx), 0));
  }
  favExtraSection.querySelector(".advanced-grid").appendChild(favExtraField);
  favPanel.appendChild(favExtraSection);
  // Dynamic area for the starred field mirrors.
  const favMirrors = document.createElement("div");
  favMirrors.className = "fav-mirrors";
  favPanel.appendChild(favMirrors);
  body.appendChild(favPanel);

  // Tabs 0-10: every field lives in a group now, and every group in a tab.
  // The old hardcoded "Params" tab (a flat basicFields list) is gone — its
  // fields were dissolved into Basics / Performance / Memory / Tools&Service,
  // so a field has exactly one home and the tab bar reads as a list of
  // questions rather than three catch-alls.
  // EXTRA_ARGS stays pinned at the top of the Favorites tab (built above).
  advancedTabDefs.forEach((tab, i) => {
    const idx = i;
    const btn = document.createElement("button");
    btn.className = "advanced-tab-btn" + (!favActive && idx === 0 ? " active" : "");
    btn.type = "button";
    btn.textContent = t(tab.key);
    btn.dataset.i18n = tab.key;
    btn.dataset.advTab = String(idx);
    // Literal data-t so the contract scanner (scripts/testability_names.py,
    // which greps for data-t="…") sees it — a dataset assignment is invisible
    // to it, and an unseen hook is one the E2E suite cannot rely on.
    btn.setAttribute("data-t", "cell-config-tab");
    btn.setAttribute("data-t-id", tab.key);
    bar.appendChild(btn);

    const panel = document.createElement("div");
    panel.className = "advanced-tab-panel" + (!favActive && idx === 0 ? " active" : "");
    panel.dataset.advPanel = String(idx);

    // A dot on the tab when any of its fields carries a value: with eleven tabs
    // the operator must see WHERE this cell differs from a vanilla one without
    // opening each in turn.
    const tabFields = tab.groups.flatMap((gk) =>
      advancedGroups.find((g) => g.titleKey === gk)?.fields || []);
    if (tabFields.some((f) => String(state.config[f] ?? "").trim() !== "")) {
      btn.classList.add("has-values");
    }

    tab.groups.forEach((groupKey) => {
      const group = advancedGroups.find((g) => g.titleKey === groupKey);
      if (!group) return;
      const section = document.createElement("section");
      section.className = "advanced-group";
      section.innerHTML = `<h3 data-i18n="${group.titleKey}">${t(group.titleKey)}</h3><div class="advanced-grid"></div>`;
      const grid = section.querySelector(".advanced-grid");
      group.fields.forEach((field) => {
        const home = FieldSlots.homeFor(field, pfx);
        if (home) grid.appendChild(home);
        grid.appendChild(renderField(field, pfx));
      });
      panel.appendChild(section);
    });

    body.appendChild(panel);
  });

  // ── overflow plumbing ────────────────────────────────────────────────────
  // Twelve tabs overflow a narrow modal. The bar scrolls; these keep the edge
  // fades honest about which direction still has tabs, and let a trackpad's
  // vertical gesture drive it (a horizontal-only scroller is otherwise
  // unreachable on a mouse with no tilt wheel).
  const syncTabFades = () => {
    const max = bar.scrollWidth - bar.clientWidth;
    tabsEl.classList.toggle("scroll-left", bar.scrollLeft > 1);
    tabsEl.classList.toggle("scroll-right", bar.scrollLeft < max - 1);
  };
  bar.addEventListener("scroll", syncTabFades, { passive: true });
  bar.addEventListener("wheel", (e) => {
    if (Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    if (bar.scrollWidth <= bar.clientWidth) return;
    e.preventDefault();
    bar.scrollLeft += e.deltaY;
    syncTabFades();
  }, { passive: false });
  // The bar has no width until it is in the DOM and the modal is laid out.
  // Bring the active tab into view at the same moment: an active tab parked
  // past the right edge would look like no tab is active at all.
  requestAnimationFrame(() => {
    syncTabFades();
    bar.querySelector(".advanced-tab-btn.active")
      ?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });
  new ResizeObserver(syncTabFades).observe(bar);

  bar.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-adv-tab]");
    if (!btn) return;
    const idx = btn.dataset.advTab;
    // A tab clicked at the clipped edge should finish the journey itself.
    btn.scrollIntoView({ block: "nearest", inline: "nearest" });
    // Called outright rather than waiting on the scroll event: a programmatic
    // scroll does not reliably deliver one here, and a stale fade is a lie
    // about which direction still has tabs.
    syncTabFades();
    bar.querySelectorAll(".advanced-tab-btn").forEach((b) => b.classList.toggle("active", b.dataset.advTab === idx));
    body.querySelectorAll(".advanced-tab-panel").forEach((p) => p.classList.toggle("active", p.dataset.advPanel === idx));
    // Refresh the favorite mirrors from their canonical inputs when shown.
    if (idx === "fav") syncFavoriteMirrors(pfx);
  });

  tabsEl.appendChild(bar);
  tabsEl.appendChild(body);
  // Search above the bar: with eleven tabs, knowing a setting exists is no
  // longer the same as being able to find it. It sits outside .advanced-tabs
  // because the edge fades there are positioned from that box's top — inside,
  // they would drift down onto the search row instead of the tabs.
  wrap.appendChild(renderConfigSearch(pfx));
  wrap.appendChild(tabsEl);
  // Hovering a flag in the command preview lights up its tab and input.
  bindCommandLocator(pfx);

  // Fill the Favorites panel now that the canonical inputs exist in the DOM
  // (the mirrors bind to them by id).
  refreshFavoritesPanel(pfx);

  // Transplant the chat-template panel into the Server tab (last panel) and
  // give its field the same label-row treatment as the rest (? help + ★ star).
  if (ctPanel) {
    const serverPanel = body.querySelector('[data-adv-panel="3"]');
    if (serverPanel) serverPanel.appendChild(ctPanel);
    enhanceChatTemplatePanel(ctPanel, pfx);
  }
  // The chat-template star is built once (panel persists across renders), so
  // re-sync all canonical stars to the current favorite set after each render.
  updateStarStates(pfx);

}

// Give the custom chat-template panel the same label-row as renderField fields:
// a "?" help tip and a ★ favorite star, plus a plain help line below. Works for
// all form prefixes and is idempotent.
export function enhanceChatTemplatePanel(panel, pfx = "") {
  if (!panel || panel.querySelector(".label-row")) return;
  const field = "CHAT_TEMPLATE_FILE";
  const help = fieldHelp(field);
  const input = panel.querySelector("input");
  if (!input) return;
  // Drop any pre-existing bare label (main form had one).
  panel.querySelectorAll("label").forEach((l) => {
    if (l.getAttribute("for") === input.id) l.remove();
  });
  const row = document.createElement("div");
  row.className = "label-row";
  row.innerHTML = `<label for="${input.id}">${field}</label>` +
    `<button class="tip-trigger" type="button" data-fieldhelp="${field}" aria-label="${field}: ${escapeHtml(help)}">${CaravanIcon.html("help")}<span class="tooltip" role="tooltip">${escapeHtml(help)}</span></button>`;
  input.parentNode.insertBefore(row, input);
  attachFavStar(panel, field, pfx);
  // Help line below the input, matching other fields.
  let p = panel.querySelector('p[data-help], p.ct-help');
  if (!p) {
    p = document.createElement("p");
    p.className = "ct-help";
    input.insertAdjacentElement("afterend", p);
  }
  p.dataset.fieldhelpText = field;   // refreshed in place on language switch
  p.textContent = help;
}

/**
 * The config as the form's fields hold it: every field a cell keeps, read out of its input — a box as "1" or "0", an optional box its
 * config does not state as nothing at all. What those words MEAN is one rule (cell-config.js CellConfig.of): the launch builder assembles a
 * cell not made yet by the same reading, no form open (issue #198). With `over`, the config it would hold with those fields written over
 * its own: the fields a runner's choice writes, said before it (llama-edit.js `runnerChoiceWrites`, CellForm.readAs), the runner's among them.
 */
export function readConfigForm(pfx = "", over = {}) {
  const row = Object.hasOwn(over, "RUNNER") ? runnerRegistry().find((r) => r.id === over.RUNNER) || null : runnerRow(pfx);
  if (CellConfig.packageStart(row)) {
    const values = { ...PackageFields.at(pfx)?.values(), RUNNER: row.id };
    for (const field of ["LLAMA_MODELS_DIR", "MODEL_NAME", "ENV", "HEALTH_PATH", MEMORY_CEILING_FIELD, row.page?.field]) {
      const input = field && $(pfx + field);
      if (input && (field !== "HEALTH_PATH" || !Object.hasOwn(values, field))) values[field] = input.value;
    }
    const pickedField = PackageFields.pickedField(row);
    if (pickedField) values[pickedField] = over.MODEL_FILE ?? $(pfx + "MODEL_FILE")?.value ?? "";
    return CellConfig.of(values, runnerRegistry());
  }
  const values = {};
  [...modelFields, ...numericFields, ...runnerPanelFields,
    "CELL_KIND", "RUNNER", "COMMAND", "HEALTH_PATH", "ENV", "WORKDIR", "MODEL_NAME", "PAGE_URL"].forEach((field) => {
    values[field] = $(pfx + field)?.value ?? "";
  });
  Object.assign(values, over);
  // An optional toggle is stated only while it is marked so: the config filling the form marks the ones it states (llama-edit.js
  // applyConfigToForm), a press marks one, and a write of no value leaves it unmarked (remote-cells.js CellForm.set).
  toggleFields.forEach((field) => {
    values[field] = optionalToggleFields.includes(field) && !dirtyOptionalToggles.has(field)
      ? "" : $(pfx + field)?.checked ? "1" : "0";
  });
  values.TRUST_REMOTE_CODE = $(pfx + "TRUST_REMOTE_CODE")?.checked ? "1" : "0";
  // The Loop switch of a Qwen4 build (#547), read as the box it is: whether the config keeps it is the config's rule (CellConfig.of).
  const loopField = Qwen4Build.loopField(row);
  if (loopField) values[loopField] = $(pfx + loopField)?.checked ? "1" : "0";
  return CellConfig.of(values, runnerRegistry());
}

