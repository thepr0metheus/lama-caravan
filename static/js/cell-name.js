import { BoardEngines } from "./board-engines.js";
import { Qwen4Build } from "./cell-config.js";
import { EngineWords } from "./engine-words.js";
import { modelsByPath } from "./form.js";
import { HiddenWords } from "./hidden-words.js";
import { lang, t } from "./i18n.js";
import { LibraryPath, ModelTable } from "./library-path.js";
import { runnerRegistry, usesLlamaConfig } from "./llama-edit.js";
import { MachineBuild } from "./machine-build.js";
import { CellFit, MachineMap } from "./machine-head.js";
import { CardShare, runnerDeviceCaps, ServedModel } from "./memory.js";
import { parseModelName } from "./model-meta.js";
import { ON_DEMAND } from "./on-demand-view.js";
import { SplitMode } from "./split-mode.js";
import { state, topology } from "./state.js";

// Known safetensors format folder names (mirror of _ST_FORMAT_HINTS in
// rust/crates/admin/src/models/mod.rs) — used to read <Model>/<author>/<FORMAT> paths.
// NOT "ST": that is the badge the backend shows when it recognises none of
// these, never a directory anyone writes. Listing it here made the mirror
// strip a segment the backend would have kept, so the two would have disagreed
// about the model's own name. check_command_mirrors keeps the lists equal.
const _ST_FMT = new Set(["NVFP4", "MXFP4", "AWQ", "GPTQ", "AUTOROUND", "FP8",
                         "INT4", "W4A16", "BNB", "BF16", "FP16", "FP32"]);

/**
 * What the board calls a cell, by what it runs: the model as its engine names it, the model's own name, a vLLM checkpoint's, the row
 * of its package's table of models (whisper's size, Moonshine's language, NLLB's checkpoint, the voice clone's engine), a command
 * line — "" for a cell that names none yet (a reserved one). The card's blocks, its
 * folded line, its window and the confirms of its start and stop take their name here, and so do the GPU and CPU rows of its
 * machine, which said a cell by its port until a cell held a port only while it runs (2026-11-08, Papyrus
 * caravan-scout-port-lease): one reading, so a row and a card cannot call one cell two names. Where nothing names it, the cell's
 * own id does (`title`), as its window is titled (cell-details.js).
 */
export class CellName {
  // The runner of a cell whose model runs inside an engine next to it (Ollama,
  // LM Studio; 2026-09-25) — the registry says which runners those are — or
  // null for a cell the caravan runs itself. The card, the machine's CPU line
  // and its chips all ask this one question.
  static engineOf(srv) {
    const id = String(srv?.slotConfig?.RUNNER || "").trim().toLowerCase();
    return id ? runnerRegistry().find((r) => r.id === id && r.engineCell === true) || null : null;
  }

  constructor(s = {}) {
    const cfg = s?.slotConfig || {};
    const runner = String(cfg.RUNNER || "").toLowerCase();
    this.cellId = String(s?.cellId || "");
    // A cell whose model runs inside an engine next to it: its model as the engine names it, verbatim.
    this.engine = CellName.engineOf(s);
    this.engineModel = this.engine ? String(cfg.ENGINE_MODEL || "").trim() : "";
    this.model = String(s?.model || "");
    this.parsed = parseModelName(s?.model) || {};
    // A command cell: the line it runs, without its exec. The controller shows the line of a saved build with its keys hidden (`savedCommand`), and a
    // name takes it so. A name is also written past the markup, into hovers and questions, so what of the line is hidden from its reader is said
    // here (issue #772).
    this.command = String(cfg.CELL_KIND || "").toLowerCase() === "command";
    const own = cfg.COMMAND || "";
    this.commandText = HiddenWords.said((own && s?.savedCommand) || own).replace(/^\s*exec\s+/, "").trim();
    // A vLLM cell has no MODEL_FILE — the artifact lives in VLLM_MODEL: the library's row for it, else <…>/<Model>/<author>/<FORMAT>
    // read as Model, else a bare HF repo id's last part, else its ALIAS, else the runner's own name.
    this.isVllm = BoardEngines.isVllm(runner);
    this.vllmModel = String(cfg.VLLM_MODEL || "").trim().replace(/\/+$/, "");
    this.vllmAlias = String(cfg.ALIAS || "").trim();
    this.vllmArt = this.vllmModel
      ? (state.artifacts || []).find((a) => this.vllmModel === a.path || this.vllmModel.endsWith("/" + a.path)) || null : null;
    // The artifacts know folders only (safetensors checkpoints); a vLLM cell may name a GGUF file of the library — the models
    // list knows files. A cell whose model the library holds is shelved in it, not "outside" (issue #3).
    this.vllmFile = this.isVllm && !this.vllmArt ? LibraryPath.ggufFile(this.vllmModel, state.models) : null;
    this.vllmName = this.vllmArt?.name || "";
    this.vllmFmt = this.vllmArt?.format || "";
    if (!this.vllmName && this.vllmModel) {
      const segs = this.vllmModel.split("/").filter(Boolean);
      const last = segs[segs.length - 1] || "";
      if (_ST_FMT.has(last.toUpperCase()) && segs.length >= 3) {
        this.vllmFmt = last.toUpperCase();
        this.vllmName = segs[segs.length - 3];
      } else {
        this.vllmName = last;
      }
    }
    if (!this.vllmName) this.vllmName = this.vllmAlias || "vLLM";
    // A cell of a runner whose package keeps a table of models (`table`, ModelTable): its field's word — the table's default for an
    // empty field —, the row of the table that word names (`tableEntry`; a word the table does not take names none), what the card
    // calls it (the row's label, else the word or the operator's directory as said) and the row's folder of the library when the
    // library's list holds it (`tableRef`: the card's links and signature). Issue #440: whisper and Moonshine by their ids, whisper's
    // folder by a catalog of the page's own, NLLB and the voice clone not named at all.
    this.table = ModelTable.of(runnerRegistry().find((row) => row.id === runner));
    const said = this.table ? String(cfg[this.table.field] ?? "").trim() || this.table.default : "";
    const chosen = this.table ? this.table.choose(said) : null;
    this.tableEntry = chosen?.entry || null;
    this.tableWord = this.tableEntry?.word || said;
    this.tableName = this.tableEntry?.label || chosen?.directory || said;
    const folder = this.tableEntry?.path || "";
    this.tableRef = folder && (state.artifacts || []).some((row) => row.path === folder) ? new LibraryPath(folder) : null;
  }

  /** The cell's name, by the precedence of the card's blocks; "" for a cell that names none. */
  get shown() {
    return this.engine ? this.engineModel : this.model ? (this.parsed.label || this.model)
      : this.isVllm ? this.vllmName
        : this.table ? this.tableName
          : this.command ? (this.commandText || t("commandCellFallback")) : "";
  }

  /** The name, else the cell's id: what a place that names every cell says. */
  get title() {
    return this.shown || this.cellId;
  }

  /** The assembly the controller marks «machine:cellId» in a list over all machines (`ModelGc::owner_of`, rust/crates/admin/src/models/gc.rs), by a name
   *  a person knows it by (issue #772): `own` (cellId) → as the page shown calls an assembly of its machine, "" for any other — that one is said by what
   *  it runs and by its machine. A mark no machine has an assembly for stays as it came. */
  static ofMark(mark, own) {
    const cellId = mark.slice(mark.lastIndexOf(":") + 1);
    const node = (topology?.nodes || []).find((one) => one.servers?.some((server) => server.cellId === cellId));
    return own(cellId) || (node ? `${new CellName(node.servers.find((server) => server.cellId === cellId)).title} (${node.name || node.id})` : mark);
  }

  /** The parts of a model's storage signature (issue #16, MachineMap.fullName) as the library's paths give them: the repository
   *  (vendor/model) of the path its runner's field names (`repoRef`), and the folder, the model and the quant of the path that names it
   *  (`nameRef`); "" for each a path does not give, never a guess. One rule for a cell of the list and for the launch being built
   *  (LaunchFacts), so a start names the cell it makes as the page will show it (issue #102). */
  static storage(repoRef, nameRef) {
    return { repo: repoRef ? repoRef.hfRepo() : "", listed: nameRef ? nameRef.listed() : "", model: nameRef ? nameRef.model() : "",
             quant: nameRef ? nameRef.quant() : "" };
  }
}

/** How a cell is laid, by its runner — one rule for a cell of the list and the launch being built: the way CellFit lays it, its family
 *  of runners (where the rack may lay it, machine-plan.js CellMove) and how it lies on a card. An engine's own cell has none. An engine
 *  that takes a share of each card is told by its registry row's rule (CardShare.said: `vramPlan.share`), not by its id (issue #417). */
export class CellWay {
  static how({ runner, engine = false, cpu = false, row = {} }) {
    if (engine) return "";
    if (cpu) return "ram";
    return usesLlamaConfig(runner) ? "spread" : CardShare.said(row) !== null ? "asks" : row?.vramPlan?.takesFree ? "free" : "card";
  }

  static family({ runner, engine = false, row = {} }) {
    return engine ? "" : usesLlamaConfig(runner) ? "llama" : CardShare.said(row) !== null ? "share" : "pinned";
  }

  static onCard(row = {}) {
    return row.vramPlan?.takesFree ? "free" : "card";
  }
}

/** The registry row a machine's page lays an assembly by. Strata's row is one for two kinds of start (#574): a Flash-Next pack takes its
 *  card's free memory (`vramPlan.takesFree`), a Qwen4 build — Qwen4Build, the cell form's own rule — the figures of its start: on its card
 *  (`vramPlan`) and in the machine's memory (`ramPlan`, #578). For a build the row's rules give way to those figures, as fixed ones, and to no
 *  rule at all while nobody has said them: the page then says neither the free memory's figure nor the file's size, no «fits», and its share
 *  of RAM is not known. */
export class LaidRow {
  /** `reserve` () → what the start of `config` reserves, `{ card, ram }` (OnDemandCeilings.reserve), or null; asked of a build alone. `row` —
   *  what to lay it by; `build` — whether it is one; `words` — whose the card's figure is and out of what, "" with none. */
  static of(row, config, reserve) {
    if (!Qwen4Build.of(row, config?.MODEL_FILE)) return { row, build: false, words: "" };
    const { card = null, ram = null } = reserve() || {};
    return { row: { ...row, vramPlan: card && { fixedMiB: card.reserveMiB }, ramPlan: ram && { fixedMiB: ram.reserveMiB } },
             build: true, words: card?.words || "" };
  }
}

/** What the board's builder says of the launch being built on a machine's page (machine-build.js): a cell that is not made yet, standing
 *  under the builder's own key (MachineBuild.KEY) — it has no cellId until its Start makes it, and no port until it runs — told by the
 *  same CellFit.facts the stopped cells below are told by, from its engine's registry row, its file and its settings, so the map's
 *  drag, places, plan and Start lay it as they lay any stopped cell. It names no model of the list (`listed` empty) and is marked
 *  `virtual`: the list of models has no row for a cell that does not exist. */
export class LaunchFacts {
  static GIB = 2 ** 30;

  static of(launch, node) {
    const config = MachineBuild.config(launch);
    // A Qwen4 build being built is laid by the figure of its start, as a saved one is (LaidRow): its question names no cell.
    const laid = LaidRow.of(runnerRegistry().find((r) => r.id === launch.runner) || {}, config, () => ON_DEMAND.reserveOf(node, "", config, launch));
    const row = laid.row;
    const llama = usesLlamaConfig(launch.runner);
    const fixedGb = Number(row.vramPlan?.fixedMiB || 0) / 1024;
    const how = CellWay.how({ runner: launch.runner, row });
    // LaunchModel.config binds the picked file to the engine's model field over any saved setting. Keep its cache facts on moves too.
    const checkpoint = how === "asks" ? (launch.file ? ServedModel.at(launch.file)
      : ServedModel.resolve(row, config[row.modelField], () => null)) : null;
    const shareAt = (cfg) => CardShare.from(row, cfg, node.gpus || [], launch.sizeGb || checkpoint?.sizeGb, checkpoint || {});
    const cardShare = how === "asks" ? shareAt(config) : null;
    const bytes = fixedGb > 0 ? fixedGb * LaunchFacts.GIB : !laid.build && launch.sizeGb > 0 ? launch.sizeGb * LaunchFacts.GIB : null;
    // The cell its start makes is named as every cell of the page is, by its storage signature (CellName.storage), and the question the
    // start asks says that name (issue #102): "Make cell Qwen3.8-…-Basalt · IQ3_XXS" asked of what the page then showed as
    // "Shockem/Qwen3.8-…-Basalt · IQ3_XXS". Read off the launch's file as a made cell's is off its runner's field — for a runner whose model
    // the library holds; any other keeps the builder's words. The parts stay off `repo`, `model`, `quant` and `listed`: the list of models
    // has no row for a cell that does not exist.
    const ref = llama || row.sharedPicker === "source" ? new LibraryPath(launch.file) : null;
    const signed = { name: launch.name, ...CellName.storage(ref, ref) };
    return {
      host: String(node.id), key: MachineBuild.KEY, name: launch.name, window: false, group: "bench", stop: "", launch: "1",
      fullName: MachineMap.fullName(signed, MachineBuild.KEY), fullBase: MachineMap.fullBase(signed, MachineBuild.KEY),
      reason: "", crashed: 0, jobs: [], runner: EngineWords.label(row, lang, t) || launch.runner, ctx: null, repo: "",
      model: "", quant: "", listed: "", rating: 0, virtual: true,
      // The quant's verdict as its card said it (machine-build.js `launch`): a start of a file that did not load last time asks once, naming
      // the error, as a saved assembly's does (issue #155).
      lack: launch.lack || null,
      // A launch not pinned yet is laid where it fits best (CellFit.defaultCard, issue #100): its Start pins the card it is laid on.
      fit: CellFit.facts({ how, bytes, planned: fixedGb > 0, config, defaults: state.config || {}, row, cardShare, pickCard: true,
                           mode: new SplitMode(config.SPLIT_MODE).value === "tensor" ? "tensor" : "layer",
                           models: llama ? modelsByPath() : null, family: CellWay.family({ runner: launch.runner, row }),
                           caps: runnerDeviceCaps(launch.runner), onCard: CellWay.onCard(row),
                           asksFor: cardShare ? (fields) => { const at = shareAt({ ...config, ...fields });
                             return { asks: CellFit.asksOf(at), over: at.weightsOver || at.kvOver, ridesGb: at.ridesGb, offloadNeededGb: at.offloadNeededGb, weightsGb: at.weightsGb / at.tp, speed: at.speed }; } : null }),
    };
  }
}
