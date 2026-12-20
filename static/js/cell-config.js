// A cell's config as data, with no form open.
//
// The form and the launch builder write the same config: the form reads its inputs and saves them (form.js readConfigForm), the builder of a
// machine assembles what a cell not made yet would be saved with (launch-config.js). Until issue #198 the builder had no way to ask that
// question of the data — it filled the cell editor's form hidden and read the inputs back, so a cell could only be made by borrowing the
// window of another cell's edits. The rules below are those inputs' rules moved out of the DOM: the fields a config keeps and how a value
// stands in it, the alias and the companions a model pick writes beside the model. Both hands call these; neither has an opinion of its own.
import { MEMORY_CEILING_FIELD, modelFields, numericFields, toggleFields, optionalToggleFields, runnerPanelFields } from "./constants.js";
import { CellDraft, CellFields } from "./cell-plan.js";
import { DraftFile } from "./draft-file.js";
import { LibraryPath, ModelTable } from "./library-path.js";
import { state } from "./state.js";
import { cellRunnerId } from "./model-jobs.js";
import { AliasRoles } from "./alias-roles.js";
import { CompanionTaking } from "./companion-taking.js";

/**
 * The alias a cell's model gets while the operator gives none — what its server answers with and, unless the operator names the model, what
 * the machine's entry lists it by (caravan-scout, entry.ModelName). The model's own name, in lower case: a GGUF file without `.gguf` and
 * without the part a split adds; a safetensors artifact by its model folder, not by the format folder its path ends in ("nvfp4"); a folder
 * of a package's table of models by its model folder too — the library lays it out `<model>/<author>/<variant>`, and its variant
 * ("default", a quantization's date) is no model's name (issues #228, #440); a folder of HF's cache by its repository's name —
 * `models--Systran--faster-whisper-large-v3-turbo` is how HF lays its files out, not the model's name, and it stood in the machine's list of
 * models as one (2026-10-25).
 */
export class ModelAlias {
  static HF_CACHE = /^models--[^/]+?--(.+)$/;

  static of(path, artifact) {
    if (artifact) return String(artifact.name || "").toLowerCase();
    if (ModelTable.owning(state.runners, path)) return new LibraryPath(path).model().toLowerCase();
    const last = String(path || "").split("/").pop().replace(/\.gguf$/i, "").replace(/-\d{5}-of-\d{5}$/i, "");
    const cached = ModelAlias.HF_CACHE.exec(last);
    return (cached ? cached[1] : last).toLowerCase();
  }
}

/**
 * The projector and the speculative draft a model may launch with — one rule for what the pickers offer, for which saved companion is stale,
 * and for what a pick writes beside the model, so nothing can offer a file it then drops.
 *
 * The catalog names them (ModelListing: the model's own quant folder, then default/, then the repository's other quant folders — an HF repository
 * ships ONE projector and ONE sidecar for the whole model, and the downloader files each under the quant folder it was named for — and, for a
 * draft, last, the drafts whose header says they are made for the model's architecture wherever the library keeps them). Strata's
 * catalog list additionally requires its packed MTP format. For other runners, a model the server does not list falls back to its own folder.
 *
 * Until 2026-10-17 the pickers kept only the model's own folder while the server suggested from the others: the suggested draft had no option,
 * a <select> drops such a value, the field stayed empty and the type stayed "draft-mtp" — MTP layers the model does not have (gemma-4-12B Q5_K_M).
 */
export class ModelCompanions {
  /** The config field each kind of companion is kept in. */
  static FIELD = { mmproj: "MMPROJ_FILE", draft: "SPEC_DRAFT_MODEL_FILE" };

  constructor(row, model, runner = null, rowOf = () => null) {
    this.row = row || null;
    const parts = String(model || "").split("/");
    this.folder = parts.length >= 2 ? `${parts.slice(0, -1).join("/")}/` : "";
    this.own = new Set(runner?.ownCompanions || []);
    this.strata = runner?.id === "strata";
    this.build = !!Qwen4Build.of(runner, model);
    this.rowOf = rowOf;
  }

  /** Whether the cell's runner names this kind of companion itself (Strata's DeepSeek sets: the controller finds the drafter and the picture
   *  reader by Strata's names when the cell is saved). Then the file the cell names is the cell's, whatever the model list pairs with the
   *  model: the DSpark drafter lies in another repository, the list pairs none, and the form drew the cell's drafter as none (2026-11-03). */
  owned(kind) {
    return this.own.has(ModelCompanions.FIELD[kind]);
  }

  /** Whether the file the cell names stays: one the model list allows, or one the runner names itself. */
  keeps(kind, path) {
    // A saved path outside the catalog can be a manual path on the scout. A listed file must pass Strata's catalog test. A Qwen4 build's
    // draft stays whatever it is: its start refuses it, and the form must show what it refuses (#557).
    if (kind === "draft" && this.strata && (this.build || !this.rowOf(path))) return true;
    return this.owned(kind) || this.allows(kind, path);
  }

  /** The server's list of `kind` ("mmproj" or "draft") for this model, or null when it gave none. */
  listed(kind) {
    if (kind === "draft" && this.strata) return (!this.build && this.row?.compatibleStrataDrafts) || [];
    const list = this.row?.[kind === "mmproj" ? "compatibleMmprojs" : "compatibleDrafts"];
    return Array.isArray(list) ? list : null;
  }

  suggestedDraft() {
    return this.strata ? this.listed("draft")[0] || "" : this.row?.suggestedDraft || "";
  }

  allows(kind, path) {
    const list = this.listed(kind);
    if (list) return list.includes(path);
    return !this.folder || String(path).startsWith(this.folder);
  }
}

/**
 * How deep a held draft drafts, as an advice in llama.cpp's flags (#651). A block-diffusion drafter proposes a whole block per pass, so
 * the default 3 wastes most of it (measured: 157 tok/s at 3 against 227 at a 16-block file's 15); upstream's own ceiling is the block for
 * dspark and one less for dflash (the block's first slot holds the last real token, not a draft) — asking for the full block starts fine
 * but logs "exceeds the trained block size -- clamping", which reads like a misconfiguration. A file whose header says no block takes the
 * model's own advice of a depth (its row's `advice`: its family's, rust/crates/admin/src/models/family_advice.rs).
 *
 * The alias of the depth, `draft-tokens`, is no role (the addendum of plan #627 counts it among the aliases that are not), so the depth
 * names no field: it is an advice, and the build's aliases say where it goes (build-values.js AdviceWrites). The tables advise llama.cpp's
 * builds only, so a build of another engine is advised no depth.
 */
export class DraftDepth {
  /** llama.cpp's flag of the depth (scripts/check_llama_flags.py holds it to the build's help). */
  static FLAG = "--spec-draft-n-max";

  /** The advice for draft file `held` launched as `type`, of model row `row` on registry row `runner`; null where none is given. */
  static advice({ held = "", type = "", row = null, rowOf = () => null, runner = null } = {}) {
    if (!held || runner?.llamaConfig !== true) return null;
    const block = Number(rowOf(held)?.ggufMeta?.specBlockSize || 0);
    const usable = type === "draft-dspark" ? block : block - 1;
    if (usable > 1) return [DraftDepth.FLAG, String(usable)];
    const own = (Array.isArray(row?.advice) ? row.advice : []).find((words) => Array.isArray(words) && words[0] === DraftDepth.FLAG);
    return own && own.length > 1 ? own.map(String) : null;
  }
}

/**
 * YaRN for a window longer than the model's training (#651): the whole recipe the line of fields added by itself before
 * (rust/crates/admin/src/config/args/switches.rs `auto_yarn_args`) and the move wrote into the saved builds (move_fields.rs `yarn`) — the
 * scaling, the factor of the window over the trained one rounded up to hundredths, the trained window, and the window the model is told it
 * has (`ToldWindow`). Without the told window llama-server cuts a window past the training down to the trained one (docs/why.md: 300000
 * became 262144). The caravan stretches no window by itself any more (plan #627): the form's YaRN chip writes the recipe into the build
 * when the operator presses it (form.js YarnChip). The first three are advice in llama.cpp's flags, and the build's aliases say where they
 * go (build-values.js AdviceWrites); no alias says the told window, and it goes into the build's own words.
 */
export class YarnAdvice {
  /** The group whose alias says whether YaRN is set: its alias holds yarn. */
  static SCALING = ["--rope-scaling", "yarn"];
  /** The three flags of YaRN, each with a value the templates of their ready aliases take (contract/ready_aliases.json): what the chip
   *  finds the aliases of by the rule of advice, to read what they hold and to empty their fields. A template edited to refuse its value
   *  leaves that field as it is. */
  static FLAGS = [["--rope-scaling", "yarn"], ["--rope-scale", "1"], ["--yarn-orig-ctx", "0"]];

  /** The factor of window `window` over the trained `trained`; 0 where the window is no longer than the training or either is unknown. */
  static factor(window, trained) {
    return trained > 0 && window > trained ? Math.ceil((window / trained) * 100) / 100 : 0;
  }

  /** The advice for window `window` of a model trained for `trained` tokens; none where the factor is 0. */
  static of(window, trained) {
    const factor = YarnAdvice.factor(window, trained);
    if (!factor) return [];
    return [[...YarnAdvice.SCALING], ["--rope-scale", String(factor)], ["--yarn-orig-ctx", String(trained)]];
  }
}

/**
 * The pair of a build's own words that tells llama-server the model's window: `--override-kv <arch>.context_length=int:<window>`, the
 * fourth word of YaRN's recipe (YarnAdvice), which no alias says (#651). The move wrote it after the build's own words, and the chip writes
 * it there too. llama.cpp takes several keys in one `--override-kv`, comma-separated (contract/llama-server-help.txt): the window is told
 * wherever the model's key stands, alone or in a list, and the chip changes its number there rather than write a second. It takes away
 * only a pair that stands as written — the flag and the model's key alone, the value quoted or not —: a key inside a list of keys is the
 * operator's, as is the key of another architecture.
 */
export class ToldWindow {
  static FLAG = "--override-kv";
  /** Each `--override-kv` of own words with the space before it: [whole, space, joint, quote, value]. Global: made new for each use. */
  static #flags() {
    return new RegExp(`(^|\\s+)${ToldWindow.FLAG}(\\s+|=)(['"]?)([^\\s'"]+)\\3(?=\\s|$)`, "g");
  }

  /** The pair of a model of architecture `arch`, the key of its window in its header; "" where it is unknown: then no pair is found or
   *  written. */
  constructor(arch) {
    this.arch = String(arch || "");
  }

  /** The key's word telling window `window`. */
  item(window) {
    return `${this.arch}.context_length=int:${window}`;
  }

  /** The words of the pair telling window `window`. */
  words(window) {
    return [ToldWindow.FLAG, this.item(window)];
  }

  /** The window item `item` of a list tells, null where it is not the model's key. */
  #told(item) {
    const prefix = `${this.arch}.context_length=int:`;
    return item.startsWith(prefix) && /^\d+$/.test(item.slice(prefix.length)) ? Number(item.slice(prefix.length)) : null;
  }

  /** The window own words `text` tell the model, the first where they tell it twice; null where they tell none, or the architecture is
   *  unknown. */
  in(text) {
    if (!this.arch) return null;
    for (const [, , , , value] of String(text ?? "").matchAll(ToldWindow.#flags())) {
      const told = value.split(",").map((item) => this.#told(item)).find((one) => one !== null);
      if (told !== undefined) return told;
    }
    return null;
  }

  /** Whether own words `text` hold the pair as written: the flag with the model's key alone. */
  stands(text) {
    return !!this.arch && [...String(text ?? "").matchAll(ToldWindow.#flags())].some(([, , , , value]) => this.#told(value) !== null);
  }

  /** Own words `text` telling window `window`: the model's key given the number wherever it stands, or the pair put last where they
   *  tell none. */
  with(text, window) {
    const said = String(text ?? "");
    if (!this.arch) return said;
    if (this.in(said) === null) return [said.trimEnd(), ...this.words(window)].filter(Boolean).join(" ");
    return said.replace(ToldWindow.#flags(), (_, space, joint, quote, value) => {
      const items = value.split(",").map((item) => (this.#told(item) === null ? item : this.item(window)));
      return `${space}${ToldWindow.FLAG}${joint}${quote}${items.join(",")}${quote}`;
    });
  }

  /** Own words `text` without the pairs that stand as written; every other word as it stands, a list holding the key among them. */
  without(text) {
    const said = String(text ?? "");
    if (!this.stands(said)) return said;
    return said.replace(ToldWindow.#flags(), (whole, _space, _joint, _quote, value) => (this.#told(value) === null ? whole : "")).trim();
  }
}

/**
 * What a build holds of YaRN against its window — the state of the window field's chip and what its press writes (#651, the
 * coordinator's note of 13.12.2026). The recipe lies in the build since #651 step 1, and no start derives it again: a window changed after
 * it was written leaves the numbers of another window, and the form says so.
 *
 * `held`: what the build says — `scaling`, `scale` and `orig`, the words its aliases of `--rope-scaling`, `--rope-scale` and
 * `--yarn-orig-ctx` hold ("" for none), and `told`, the window its own words tell the model (ToldWindow), null where they tell none.
 * `window` and `trained`: its window and its model's trained one, 0 where unknown.
 *
 * `state`: "" — no YaRN held and the window past no training, nothing to offer; "unset" — no YaRN held, the window past the training;
 * "set" — YaRN held, its numbers the window's; "stale" — YaRN held, its numbers another window's (the factor, or the window told), or the
 * window told nowhere though it passes the training. The factor of a held YaRN is measured from the build's own `--yarn-orig-ctx`, else
 * from the model's trained window: a recipe written against another original window is still the window's. A press on "set" takes YaRN
 * away, and so does one on "stale" where the window needs none (`off`); any other press writes the window's recipe (`fresh`).
 */
export class YarnHeld {
  constructor({ window = 0, trained = 0, held = {} } = {}) {
    this.window = window > 0 ? window : 0;
    this.trained = trained > 0 ? trained : 0;
    this.held = { scaling: String(held.scaling ?? ""), scale: String(held.scale ?? ""), orig: String(held.orig ?? ""),
                  told: Number.isFinite(held.told) ? held.told : null };
    const yarn = this.held.scaling === YarnAdvice.SCALING[1];
    this.base = yarn && Number(this.held.orig) > 0 ? Number(this.held.orig) : this.trained;
    this.factor = YarnAdvice.factor(this.window, this.base);
    // llama-server cuts a window past the model's trained one down to it, unless the build's own words tell it the window.
    this.cut = this.trained > 0 && this.window > this.trained;
    this.state = yarn ? this.#heldState() : this.factor ? "unset" : "";
  }

  #heldState() {
    // Nothing to measure the held YaRN against — no window said, no original window known: it is said set, not judged.
    if (!this.base || !this.window) return "set";
    if (!this.factor) return "stale";
    const told = this.held.told === null ? !this.cut : this.held.told === this.window;
    return Number(this.held.scale) === this.factor && told ? "set" : "stale";
  }

  /** Whether a press takes YaRN away: it is set, or held for a window that needs none. */
  get off() {
    return this.state === "set" || (this.state === "stale" && !this.factor);
  }

  /** The recipe a press writes: the advice of the three flags, and the window to tell — null where none is told: the window passes no
   *  training and the build's own words told none before. Nothing for a press that takes YaRN away. */
  get fresh() {
    if (!this.state || this.off) return { advice: [], told: null };
    const advice = [[...YarnAdvice.SCALING], ["--rope-scale", String(this.factor)], ["--yarn-orig-ctx", String(this.base)]];
    return { advice, told: this.cut || this.held.told !== null ? this.window : null };
  }

  /** The words of YaRN the build holds, as the form names them; `told` says the pair of a window (ToldWindow.words). */
  heldWords(told) {
    const { scaling, scale, orig } = this.held;
    return [...(scaling ? ["--rope-scaling", scaling] : []), ...(scale ? ["--rope-scale", scale] : []),
      ...(orig ? ["--yarn-orig-ctx", orig] : []), ...(this.held.told !== null ? told(this.held.told) : [])];
  }
}

/**
 * What a model pick writes beside the model — the alias, the projector, the draft and the speculation the draft asks for. One rule for the
 * form's pick (form.js `maybeAutofillModelHelpersPfx`, which writes these into its inputs) and for the launch builder's model
 * (launch-config.js, which writes them into the config it assembles), so a model cannot pick companions the form would not have picked.
 *
 * `current` are the fields as they stand when the model is picked: `values` is the config the cell has, or the launch's fields; `autoAlias`
 * is what our own last pick wrote into the alias, and `auto` what it wrote into each field of an advice (data-auto-advice) — a value the
 * operator typed is neither of these and survives (data-auto-alias).
 * `follow` is an explicit model change: then the alias ALWAYS follows the new model, even over a custom value.
 * `row` is the model's row of the model list; `rowOf` reads the row of any other file — the drafter is this rule's own choice, so the caller
 * can only say where to look it up. `places` is how the build takes an advice in llama.cpp's flags — `(advice) => AdviceWrites` over the
 * aliases of its engine ID (build-values.js), which the caller reads; none while they are unread. `roles` and `advised` are what a build
 * on values takes of the speculation (`speculation`): the launch builder asks the same pick of the values of a cell to be (launch-config.js
 * LaunchValues, #651 step 5.4c).
 */
export class ModelPick {
  static writes({ model, row = null, runner = null, rowOf = () => null, artifact = null, current = {}, follow = false, keepDraft = false,
                  places = null } = {}) {
    const values = current.values || {};
    const companions = new ModelCompanions(row, model, runner, rowOf);
    const writes = {};

    if (model) {
      const derived = ModelAlias.of(model, artifact);
      const cur = String(values.ALIAS || "").trim();
      if (follow || !cur || cur === current.autoAlias) writes.ALIAS = derived;
    }

    // MMPROJ — always overwrite (clear if none found), unless the runner names it itself or takes none (#712). OFFLOAD_MMPROJ follows the suggestion.
    if (!companions.owned("mmproj") && CompanionTaking.takes(runner, ModelCompanions.FIELD.mmproj)) writes.MMPROJ_FILE = row?.suggestedMmproj || "";
    writes.OFFLOAD_MMPROJ = row?.suggestedMmproj ? "1" : "0";

    // SPEC_DRAFT_MODEL_FILE and the draft's type — always written together; a drafter the runner names itself stays, and the type follows it.
    const previous = String(values.SPEC_DRAFT_MODEL_FILE || "");
    const keepStrata = companions.strata && keepDraft && previous && companions.keeps("draft", previous);
    const taken = CompanionTaking.takes(runner, ModelCompanions.FIELD.draft);
    const held = companions.owned("draft") || keepStrata || !taken ? previous : companions.suggestedDraft();
    const draftChanged = previous !== held;
    writes.SPEC_DRAFT_MODEL_FILE = held;
    const speculation = ModelPick.speculation({ held, row, runner, rowOf, current, draftChanged, places });
    return { writes: { ...writes, ...speculation.writes }, spec: speculation.spec, draftChanged, unplaced: speculation.unplaced,
             roles: speculation.roles, advised: speculation.advised };
  }

  /**
   * What the fields of the speculation say about the draft file the field HOLDS — the type it asks llama.cpp for, how deep it drafts, and
   * whether the start speculates at all. Held, not asked for: a picker's <select> drops a value it has no option for, and a type set from
   * the wish alone left the cell asking for MTP layers its model does not have (gemma-4-12B Q5_K_M, 2026-10-17). The form asks this a
   * second time after it has written the field, with what the field kept (form.js `maybeAutofillModelHelpersPfx`).
   *
   * `{ writes, spec, draftChanged, type, unplaced, roles, advised }`: `type` is the field the type went into and its word, `unplaced` the
   * advice of the depth not written, named (build-values.js AdviceWrites `said`). `writes` says it all in the fields of a build on fields;
   * a build on values takes `roles` — the words of the roles `draft-type` and `draft-layers` of a llama.cpp build, for the aliases that hold
   * them — and `advised`, the depth `places` put, keyed as it keys them (#651 step 5, the coordinator's variant 1).
   */
  static speculation({ held = "", row = null, runner = null, rowOf = () => null, current = {}, draftChanged = false, places = null } = {}) {
    const values = current.values || {};
    const writes = {};
    const roles = {};
    const llama = runner?.llamaConfig === true;
    const hasMtp = !!(held || row?.hasMtpBuiltin);
    // The type must come from the SIDECAR: a DFlash sidecar launched as draft-mtp starts happily and drafts nothing, which is how a cell
    // ends up at a third of its throughput while the panel looks correct. It goes where the build keeps the role `draft-type`
    // (AliasRoles), and a build of an engine that keeps it nowhere is written no type.
    const type = { field: AliasRoles.field(runner, AliasRoles.DRAFT_TYPE), word: hasMtp ? DraftFile.cellType(held) : "" };
    if (type.field) writes[type.field] = type.word;
    if (llama) roles[AliasRoles.DRAFT_TYPE] = type.word;

    // Draft depth follows the sidecar's own block size, and goes where the build's aliases put an advice of it (DraftDepth). The depth
    // belongs to the SIDECAR, not to the operator, so it is rewritten whenever a different sidecar is attached — same rule MMPROJ already
    // follows. Without that, a stale value inherited from whichever model the form last held wins and silently caps the new drafter.
    let unplaced = [];
    let advised = {};
    const advice = DraftDepth.advice({ held, type: type.word, row, rowOf, runner });
    if (advice) {
      const placed = places ? places([advice]) : { writes: {}, unplaced: [{ words: advice, why: "unread" }] };
      unplaced = placed.unplaced;
      const ours = Object.keys(placed.writes).every((field) => {
        const cur = String(values[field] ?? "").trim();
        return !cur || cur === current.auto?.[field];
      });
      if (draftChanged || ours) { Object.assign(writes, placed.writes); advised = { ...placed.writes }; }
    }
    // The draft's layers on the cards (#651, the review of step 1, point 2): the line of fields gave every draft file
    // `--gpu-layers-draft 999`, and llama.cpp's own default is `auto` (contract/llama-server-help.txt). The role `draft-layers` keeps the
    // number now: a pick of a draft file writes every layer where the build keeps the role, as the type goes where it keeps `draft-type`,
    // so a new build starts as the line of fields started it, and the caravan reads the number by the role. A pick that takes the file
    // away takes the number with it, as the move does; a number typed for the file the field still holds stays.
    const layers = AliasRoles.field(runner, AliasRoles.DRAFT_LAYERS);
    const every = held ? String(CellDraft.EVERY) : "";
    if (layers && draftChanged) writes[layers] = every;
    if (llama && draftChanged) roles[AliasRoles.DRAFT_LAYERS] = every;
    // The switch above the fields of the speculation: the pick decides whether the start speculates; the box says it, and no config field does.
    return { writes, spec: hasMtp, draftChanged, type, unplaced, roles, advised };
  }
}

/**
 * A Qwen4-35B-A3B build of Strata's table (#546): its model field names the build's `.strata` file, in any case. The program's rule is
 * `Qwen4Builds::named` (rust/crates/admin/src/domain/runner/strata/qwen4.rs) with the ending `StrataRunner::BUILD_ENDING` (strata.rs); the
 * page copies the ending because no answer of the controller names a build's files — the table of builds rides with Strata's runner, in no
 * registry row (rust/crates/admin/src/models/checkpoints.rs `st_artifacts`). scripts/test_js_llama_edit.py holds the copy to that line.
 *
 * Three things on the form follow from a build. Its Loop switch (#547): Strata builds Loop into its Qwen4 builds alone, and the controller
 * refuses Loop for a Flash-Next pack in words (#530), so the switch is offered for a build and for nothing else — and the runner whose row
 * carries the meaning `loop` is the runner of the builds. The same answer says whether the parameter picker offers Loop (`takes`, #556),
 * and whether the launch builder applies a set's Loop (#561).
 * Its card: a build holds its weights whole there by its table's figure for its
 * window and Loop, which the controller says in the answer of the memory plan (`vram`) and the form draws (memory.js refreshAsidePanels).
 * And what it takes none of (#557), as the program's lines of a start say (strata/line.rs: `StrataRunner::build_refusals`, `build_words`,
 * `pack_words`): a draft layer and a reserve of its card, which its start refuses on its fields and on its values alike, and the draft's
 * vocabulary, which its line never says. The page copies this too, for no answer of the controller names it; scripts/test_js_llama_edit.py
 * holds the copy to those lines.
 */
export class Qwen4Build {
  /** The ending of a build's file. */
  static ENDING = ".strata";
  /** The role the switch writes (contract/alias_roles.json). */
  static LOOP = AliasRoles.LOOP;
  /** The roles of the draft's vocabulary, and of the reserve of a card (the controller reads them by role, #650). */
  static VOCAB = AliasRoles.DRAFT_LANGUAGE;
  static RESERVE = AliasRoles.VRAM_RESERVE;
  /** The roles a build takes none of. The draft layer has no role: it is ModelCompanions' field. */
  static UNTAKEN = [Qwen4Build.VOCAB, Qwen4Build.RESERVE];

  /** The field a build on fields of registry row `row` keeps role `id` in (AliasRoles), "" for a row that keeps it in none. */
  static field(row, id) {
    return AliasRoles.field(row, id);
  }

  /** The field a registry row keeps the role `loop` in — Strata's STRATA_LOOP —, "" for a row that keeps it in none. */
  static loopField(row) {
    return Qwen4Build.field(row, Qwen4Build.LOOP);
  }

  /** Whether a start reads `word` of the reserve's field as a reserve: anything but nothing and zeros — a word that is no number is
   *  refused as well (`VramReserve::mib`). */
  static reserves(word) {
    return !/^0*$/.test(String(word ?? "").trim());
  }

  /** The build a cell of registry row `row` whose model is `model` runs, or null: a model of another ending — a Flash-Next pack, a file
   *  beside a build —, no model, or a runner that carries no Loop. */
  static of(row, model) {
    const loopField = Qwen4Build.loopField(row);
    const named = String(model ?? "").trim().toLowerCase().endsWith(Qwen4Build.ENDING);
    return loopField && named ? new Qwen4Build(row) : null;
  }

  /** Whether a cell of registry row `row` whose model is `model` takes the meaning `id`: `loop` only while it runs a build (`of`), the
   *  meanings of `UNTAKEN` only while it does not, every other whatever the model. Both hosts of the parameter picker ask it: the config
   *  drops Loop for any other model, so a Loop offered there was a choice lost without a word (#556), and a reserve offered to a build
   *  was a start refused (#557). The launch builder asks it of a set's values too (machine-build.js `applySet`), for a set is picked by
   *  engine and brought the same two to a launch (#561). */
  static takes(id, row, model) {
    if (id === Qwen4Build.LOOP) return !!Qwen4Build.of(row, model);
    return !Qwen4Build.UNTAKEN.includes(id) || !Qwen4Build.of(row, model);
  }

  constructor(row) {
    /** The field the form's Loop switch writes for this build. */
    this.loopField = Qwen4Build.loopField(row);
    this.vocabField = Qwen4Build.field(row, Qwen4Build.VOCAB);
    this.reserveField = Qwen4Build.field(row, Qwen4Build.RESERVE);
  }

  /** `config` less what this build neither reads nor refuses: the draft's vocabulary, and a reserve of nothing. A reserve and a draft the
   *  start refuses stay: the form shows them, and a choice is not lost without a word. */
  kept(config) {
    const out = { ...config };
    delete out[this.vocabField];
    if (!Qwen4Build.reserves(out[this.reserveField])) delete out[this.reserveField];
    return out;
  }
}

/**
 * The config a cell is saved with: every field it keeps, and how a value stands in it. The form reads these out of its inputs and writes them
 * back (form.js readConfigForm); the launch builder assembles them from data (launch-config.js). `of` is the same reading either way — the
 * fields of one vocabulary, a box as "1" or "0", an optional box its config does not state as nothing at all.
 */
export class CellConfig {
  /** Whether the engine of registry row `row` keeps the conversation cache in RAM: it keeps the role `cache-ram` in a field, whatever the
   *  name its operator chose for the alias. */
  static carriesCache(row) {
    return AliasRoles.fields(row, AliasRoles.CACHE_RAM).length > 0;
  }

  /** The words a box reads as ticked; anything else — "0", "", "no" — is not. The loop read any text as yes, and
   *  TRUST_REMOTE_CODE saved as "0" opened ticked: the next Apply would have run the model's own code unasked. */
  static TICKED = new Set(["1", "true", "yes", "on"]);

  /** The panel fields a config keeps only for a runner whose start line reads them (its registry row's `start.fields`): Basalt's image
   *  input, and its budget of experts in RAM (#328, #337). The line is the engine's own word for what it reads; a meaning of the
   *  dictionary is no part of the rule since #651. A table, so the next such field is a row and not a second copy of the rule. */
  static CARRIED = ["BASALT_VISION", "BASALT_RESIDENT_GIB"];

  /** A migrated start supplies the command. The launcher key (#399) or the registry's built-in form marker (#400) keeps the existing
   *  panel. A new package without a built-in form draws its inputs from its start line. */
  static packageStart(row) {
    return row?.llamaConfig || row?.launcher || row?.start?.builtInForm ? null : row?.start ?? null;
  }

  static startFields(start) {
    const fields = (start.fields ?? []).filter((field) => field !== "EXTRA_ARGS");
    return start.extra ? [...fields, "EXTRA_ARGS"] : fields;
  }

  /** Whether a cell of the runner of registry row `row` keeps its model in a field of its own that the shared picker does not hold, by
   *  how its package says the engine stands to the picker (`sharedPicker`): "aim" — vLLM's checkpoint, which a pick aims the field at —
   *  and "carrier" — whisper's size, NLLB's repository, Moonshine's language, the word a pick of its table's row writes. The shared
   *  picker's MODEL_FILE is no model of such a cell. A runner whose model the picker is ("source": its `modelField`, MODEL_FILE or a field
   *  its package names, is what the picker holds) keeps it, and one that ignores the picker is its callers' to tell. One rule for what a
   *  cell keeps (`of`) and for what the picker shows of a saved cell (`pickerModel`); until issue #440 each was a list of runners' ids,
   *  and the two lists differed (the translate runner's cell kept a MODEL_FILE). A row nobody read says nothing. */
  static ownModelField(row) {
    return (row?.sharedPicker === "aim" || row?.sharedPicker === "carrier") && !!row.modelField;
  }

  /** What the shared picker shows of a saved cell whose runner keeps its model in a field of its own (`ownModelField`), from that field
   *  as its registry row names it (`modelField`, not a field by a runner's id): the folder the field's word names by the runner's table of
   *  models (ModelTable.choose: a row's folder, a repository no row lists in its folder by the library's rule; a directory of the
   *  operator's own is no folder of the list); else the library's folder the field names by its place among the models or by the path
   *  under them on the controller's machine (`modelsDir`), where the library holds it (`artifacts`). "" for anything else — an HF
   *  repository's id, a path of another disk —: the picker then shows nothing, never a model the cell does not run. */
  static pickerModel(row, config = {}, artifacts = [], modelsDir = "") {
    const said = String(config?.[row?.modelField] ?? "").trim().replace(/\/+$/, "");
    const table = ModelTable.of(row);
    if (table) return table.choose(said)?.entry?.path || "";
    if (!said) return "";
    const base = String(modelsDir || "").replace(/\/+$/, "");
    const place = base && said.startsWith(`${base}/`) ? said.slice(base.length + 1) : said;
    return (Array.isArray(artifacts) ? artifacts : []).some((one) => one?.path === place) ? place : "";
  }

  /** The fields a cell's config keeps: the vocabulary the form's Save writes, and the builder the cell is saved with. A field outside it is
   *  not a cell's setting; a field of it missing is a cell that says nothing of that setting. STRATA_LOOP is the Loop switch of a Qwen4
   *  build (Qwen4Build), kept by its own rule in `of`. */
  static FIELDS = [...new Set([...modelFields, ...numericFields, ...toggleFields, ...runnerPanelFields,
    "CELL_KIND", "RUNNER", "COMMAND", "HEALTH_PATH", "ENV", "WORKDIR", "MODEL_NAME", "PAGE_URL", "TRUST_REMOTE_CODE", "STRATA_LOOP"])];

  /** How a write of `value` lands on a field a config holds — the rule of CellForm.set (remote-cells.js), where the launch builder's fields
   *  and an operator's typing are written: an empty value is no value. A box written nothing says nothing of itself — an optional toggle is
   *  left unstated (the engine decides), any other box keeps what the cell was opened with (issue #122). */
  static write(values, field, value) {
    const words = String(value ?? "");
    if (!words.trim() && (toggleFields.includes(field) || field === "TRUST_REMOTE_CODE")) {
      return optionalToggleFields.includes(field) ? { ...values, [field]: "" } : values;
    }
    return { ...values, [field]: words };
  }

  /** The models directory the config names, or where the controller keeps its models when it names none. Said here once: the form's preview
   *  and a cell's command read this one answer (command-preview.js `effectiveModelsDir`). */
  static modelsDir(config = {}) {
    return String(config.LLAMA_MODELS_DIR || state.paths?.modelsDir || state.config?.LLAMA_MODELS_DIR || "").replace(/\/+$/, "");
  }

  /** The config of a cell whose fields stand as `values`: a saved config, the form's inputs, or the fields a launch set wrote — words, a box
   *  as "1"/"0", an optional box left unstated by the key missing or empty. `runners` is the registry: what the runner keeps its model in,
   *  whether it serves a page, whether it reads the shared picker at all. */
  static of(values = {}, runners = []) {
    const text = (field) => String(values[field] ?? "");
    const trimmed = (field) => text(field).trim();
    const runner = trimmed("RUNNER") || cellRunnerId({ CELL_KIND: text("CELL_KIND") });
    const row = runners.find((one) => one.id === runner);
    const start = CellConfig.packageStart(row);
    if (start && !start.unreadable) {
      const config = { RUNNER: runner, CELL_KIND: "", LLAMA_MODELS_DIR: CellConfig.modelsDir(values),
        MODEL_NAME: trimmed("MODEL_NAME"), HEALTH_PATH: trimmed("HEALTH_PATH"), ENV: text("ENV") };
      // The model and the served page have their own bindings. Every engine setting comes from the line's own fields.
      for (const field of [...CellConfig.startFields(start), MEMORY_CEILING_FIELD, row.modelField, row.page?.field]) {
        if (field && !Object.hasOwn(config, field) && Object.hasOwn(values, field)) config[field] = trimmed(field);
      }
      return config;
    }
    const config = {};
    modelFields.forEach((field) => { config[field] = text(field); });
    numericFields.forEach((field) => { config[field] = trimmed(field); });
    // An optional toggle is stated only while it is marked so: the config filling the form marks the ones it states (llama-edit.js
    // applyConfigToForm), a press marks one, and a write of no value leaves it unmarked (remote-cells.js CellForm.set). The controller's own
    // config stated them as well — its start script's toggles read into every cell whose config said nothing of them (issue #122).
    toggleFields.forEach((field) => {
      // A switch the config does not state has no key: a save replaces the cell's config as sent, and an empty word kept on disk is a word the
      // build never said (#667, note 19102). The controller reads a missing key and an empty one the same.
      if (optionalToggleFields.includes(field) && !text(field).trim()) return;
      config[field] = CellFields.toggle(field, values) ? "1" : "0";
    });
    // Generic command cell (CELL_KIND="command"): raw COMMAND instead of a model.
    config.CELL_KIND = text("CELL_KIND");
    config.RUNNER = runner;
    config.COMMAND = trimmed("COMMAND");
    config.HEALTH_PATH = trimmed("HEALTH_PATH");
    config.ENV = text("ENV");
    config.WORKDIR = trimmed("WORKDIR");
    // The model's name at the machine's entry (1.3.507): every runner's, not a flag of any.
    config.MODEL_NAME = trimmed("MODEL_NAME");
    runnerPanelFields.forEach((field) => { config[field] = trimmed(field); });
    // The page a cell serves itself: kept only by a runner that serves one (its registry row's `page`) — another
    // runner's cell keeps no address of a page it has not.
    if (!config.STRATA_DEVICES || row?.vramPlan?.deviceField !== "STRATA_DEVICES") delete config.STRATA_DEVICES;
    // A hidden cache field must not follow a switch to a runner that has no conversation cache.
    if (row && !row.llamaConfig && !CellConfig.carriesCache(row)) delete config.CACHE_RAM;
    // A field of one runner's panel: kept only while it says something and the runner's start line reads it — a cell of another
    // engine keeps no stray image mode or experts' budget, and an empty budget is no value (the caravan weighs it).
    for (const field of CellConfig.CARRIED) {
      if (!config[field] || !row?.start?.fields?.includes(field)) delete config[field];
    }
    config.PAGE_URL = row?.page?.field === "PAGE_URL" ? trimmed("PAGE_URL") : "";
    // vLLM's --trust-remote-code: "1" when ticked, "" when not (a cell of another runner keeps no stray "0").
    config.TRUST_REMOTE_CODE = CellConfig.TICKED.has(text("TRUST_REMOTE_CODE").trim().toLowerCase()) ? "1" : "";
    // A runner that ignores the model picker keeps no file of it either: a voice-clone cell names its engine. Nor does a runner whose
    // model lives in a field of its own (ownModelField): the picker's file is no model of its.
    if (config.CELL_KIND === "command" || row?.sharedPicker === "ignored" || CellConfig.ownModelField(row)) {
      // Not a llama-server — don't carry a stale model/mmproj/draft into the slot.
      config.MODEL_FILE = "";
      config.MMPROJ_FILE = "";
      config.SPEC_DRAFT_MODEL_FILE = "";
    }
    // The Loop switch (#547): "1" while the form offers it — the cell's model is a Qwen4 build of a runner that carries Loop — and it
    // is ticked; no key otherwise. A box left ticked under a switch the form hides (a Flash-Next pack, another engine) is no Loop of the
    // cell's: the controller would refuse the start for it, in words about a setting the operator cannot see.
    const build = Qwen4Build.of(row, config.MODEL_FILE);
    if (build && CellConfig.TICKED.has(trimmed(build.loopField).toLowerCase())) config[build.loopField] = "1";
    config.LLAMA_MODELS_DIR = CellConfig.modelsDir(config);
    return build ? build.kept(config) : config;
  }
}
