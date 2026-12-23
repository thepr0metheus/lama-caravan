import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
import { MachineTrain } from "./machine-train.js";
import { AliasCatalog } from "./alias-catalog.js";
import { AliasRoles } from "./alias-roles.js";
import { AliasCatalogReader, BuildAliasValues, PlannedBuild } from "./build-values.js";
import { AliasSettings } from "./alias-settings.js";
import { BuildIdGrid } from "./build-id-grid.js";
import { CELL_CHAT } from "./cell-chat.js";
import { NewCellDefaults } from "./cell-defaults.js";
import { SetOnEngine } from "./launch-sets.js";
import { Qwen4Build } from "./cell-config.js";
import { DefaultCard, LaunchCards } from "./launch-cards.js";
import { LaunchSettingsPanel } from "./launch-settings.js";
import { LaunchPreferences } from "./launch-preferences.js";
import { EngineIdGrid } from "./engine-id-grid.js";
import { EngineNote } from "./engine-note.js";
import { EngineStep } from "./engine-step.js";
import { OwnLine } from "./own-line.js";
import { LaunchEngineVerdict } from "./launch-engine-verdict.js";
import { LaunchAssembly } from "./launch-safety.js";
import { SwitchState } from "./launch-switch-state.js";
import { LaunchPath } from "./launch-path.js";
import { PathPhase, PlaceEstimate, PowerChecks } from "./launch-path-state.js";
import { LaunchStage } from "./launch-stage.js";
import { LaunchTrust } from "./launch-trust.js";
import { CellStage } from "./launch-cell-stage.js";
import { QUANT_CARD } from "./quant-card.js";
import { QUANT_PLACE } from "./quant-place.js";
import { QuantRow } from "./quant-row.js";
import { ModelCopy, ModelLoad } from "./model-copy.js";
// #104, #651. A launch owns its settings by alias ID until Start assigns a cell ID and the scout leases a port.
// A fixed launch and an open saved build each have a train. It shares the rack drag with the Place step.
import { modelFields } from "./constants.js";
import { lang, t } from "./i18n.js";
import { LibraryLack } from "./library-lack.js";
import { LibraryPath } from "./library-path.js";
import { CellFit, MachineMap } from "./machine-head.js";
import { MACHINE_PLAN } from "./machine-plan.js";
import { cellRunnerId } from "./model-jobs.js";
import { PartCarry, PartLine, PartPlanAsk, PartRows } from "./part-places.js";
import { CardRoom } from "./placement.js";
import { escapeHtml, toast } from "./utils.js";
/** The mockups' three marks (var/mockups/launch-turbine-variants.html, the owner's «турбина — движок, картридж — квант, ползунки —
 *  сохранённые параметры»), drawn in the line's colour. */
const ICONS = {
  engine: '<circle cx="23" cy="24" r="15"/><circle cx="23" cy="24" r="4"/><path d="M23 9c7 4 8 9 3 12M38 24c-4 7-9 8-12 3M23 39c-7-4-8-9-3-12M8 24c4-7 9-8 12-3M39 18h4v12h-4"/>',
  quant: '<path d="M9 8h30v29H9zM13 8v8h22V8M14 37v4h20v-4M16 21h16M16 25h12M17 40v-3m5 3v-3m5 3v-3m5 3v-3"/>',
  params: '<rect x="6" y="7" width="36" height="34" rx="5"/><path d="M15 13v22m9-22v22m9-22v22"/><rect x="12" y="18" width="6" height="5" rx="1"/>'
    + '<rect x="21" y="26" width="6" height="5" rx="1"/><rect x="30" y="16" width="6" height="5" rx="1"/>',
};
export class MachineBuild {
  /** The key the launch stands under on the map, in its plan and in what the board's builder says of it (topology-nodes.js `LaunchFacts`),
   *  while it is no cell: not a cellId — one is `c` and digits — and never sent to the controller, which names the cell its Start makes. */
  static KEY = "new";

  /** The three steps, in the order they are taken: what runs it, which file, which settings. */
  static COLUMNS = ["engine", "quant", "params"];

  /** The words of each step, and of its place when nothing stands there. */
  static TITLES = { engine: "machineBuildEngine", quant: "machineBuildQuant", params: "machineBuildParams" };
  static EMPTY = { engine: "machineBuildNoEngine", quant: "machineBuildNoQuant", params: "machineBuildNoParams" };

  /** Fields a set taken from a cell never carries beside the files of its model (constants.js `modelFields`: the quant picks the file, and
   *  the form takes its companions with it) and the map's own (CellFit.FIELDS): the engine, which is the engine step's; what names the
   *  cell and where it answers — two cells by one name would be one model twice to a client, and a port is its scout's to lease at a start;
   *  and which card leads, how the layers are cut and the threads the place gives the processor (placement.js LaunchThreads, issue #127),
   *  which are where it lies. The assembly is laid by the map, and a place copied from another cell would be a placement nobody chose. */
  static NOT_A_SETTING = ["RUNNER", "CELL_KIND", "MODEL_NAME", "PORT", "ALIAS", "API_PREFIX", "MAIN_GPU", "SPLIT_MODE", "PLACE_THREADS", "LAZY_MODE", "OFFLOAD_MMPROJ", "SPEC_DRAFT_MODEL_FILE", "VLLM_MODEL", "STRATA_ENGRAM_FILE", "STRATA_META_FILE"];

  /** Whether a field of a cell's config is a setting another launch may take (`NOT_A_SETTING`). Asked at a press, not when the module is
   *  read: CellFit is machine-head.js's, which reads this module. Which saved assembly a launch is the page does not work out: the controller
   *  says it, by its one rule (issue #122; launch-target.js, ServerCells::same_assembly), of the very config a start keeps (`kept`). */
  static setting(key) {
    return !MachineBuild.NOT_A_SETTING.includes(key) && !modelFields.includes(key) && !CellFit.FIELDS.includes(key);
  }

  /** The config a start keeps of `launch`, out of the one the cell form made of it (`config`). A launch of exact settings (`settings`) runs
   *  with those and no other: a setting its set does not carry is no value, whatever the form's defaults or the boxes it states itself put
   *  there — a set taken from an assembly is that assembly's, and Power on it with that assembly's engine and quant starts that very
   *  assembly (issue #122). Any other launch keeps the form's config, the caravan's defaults standing under its set. */
  static kept(config, launch) {
    if (!launch?.exact) return config;
    const fields = launch.fields || {};
    const out = {};
    for (const [key, value] of Object.entries(config || {})) out[key] = MachineBuild.setting(key) ? String(fields[key] ?? "") : value;
    for (const [key, value] of Object.entries(fields)) if (MachineBuild.setting(key)) out[key] = String(value ?? "");
    return out;
  }

  /** How far a press may move and still be a press, px. */
  static SLOP = 5;

  /** Nothing revealed yet in the path's own scroll, or its room gone from the page: the next room is read as a path of its own (`reveal`). */
  static UNREVEALED = Object.freeze({ path: "", step: "", waits: "" });

  /** What a press that moves does on a card of the stage, by its first move past the slop: a mouse carries the card towards the path at the
   *  stage's left, where it is let go on its step; a finger is the browser's own scroll of the stage — the cards let only that through
   *  (launch-path.css `touch-action: pan-y`), so a finger that swipes never picks a card up. "carry" or "" (nothing of the builder's). The
   *  shelf the cards were swiped along sideways is gone (issue #104): the cards are a grid now, and no move drags it. */
  static gesture(mouse) {
    return mouse ? "carry" : "";
  }

  constructor() {
    this.preferences = new LaunchPreferences();
    this.assembly = new LaunchAssembly();
    this._panel = null;   // no settings panel yet: `reset` below is asked before there is one to close
    this.reset();
    // What the controller keeps (GET /api/launch-sets): read once a page, kept as it came. `read` is "", "asking", "read" or
    // "failed", so the settings' step says which absence it is. The values of a set are by alias ID, placed on the aliases of the
    // launch's engine ID (`launchAliases`): the page reads no dictionary of meanings (#651 step 5.4c).
    this.engineCatalog = null;
    this.sets = [];
    this.makerNow = {};
    // The maker's flags no alias of the engine ID its values are placed on takes, by folder, and that ID (#651 step 5.4c): its card names
    // them. Read with the sets; none before.
    this.makerSkipped = {};
    this.makerEngineId = "";
    // What the caravan sets at a new start (#651 step 5.4d): `caravan` (launch) → the start's own computation (main.js →
    // launch-config.js LaunchConfig.caravan); `favorites` () → the stars of /params (alias-favorites.js), which order its card. None before
    // the page binds them: the aliases are then unread, and no value is starred.
    this.caravan = () => null;
    this.favorites = () => null;
    // `aliases` (fresh) → the page's reading of the aliases (build-values.js AliasCatalogReader.PAGE), which that card names its values by:
    // asked beside the sets (`readOnce`). None before the page binds it.
    this.aliases = async () => null;
    this.flags = {};
    this.fallback = null;
    this.defaults = () => ({});
    this.trained = () => null;
    this.notes = () => ({ texts: null, unread: false });
    this.warnings = null; // Unknown until the controller's per-model choices have been read.
    this.unread = 0;
    this.read = "";
    this.bound = false;
    this.carry = null;
    this.returning = null;
    // Whether anything was picked since the page opened, and, said until then, the assembly its link names and this machine lacks (issue #652).
    this.everPicked = false;
    this.absent = null;
    // The node the last drawing showed in the stage, so that another node starts at the top of the stage and the same one stays scrolled.
    this.shown = "";
    // What the path's own scroll showed when it was last looked at (`reveal`): the path (`pathKey`), the node the stage shows and what waits
    // for the operator. Another path is read from its top (`leaveRoom`), another node or another thing that waits is brought into sight, and
    // the same ones are left where the operator scrolled them.
    this.revealed = MachineBuild.UNREVEALED;
    // The node each saved assembly's stage shows, by its cell's id: the one pressed last for it, kept past every drawing (`nodeOf`).
    this.nodes = new Map();
    // What the last drawing showed — the model's line, the board's word on each cell, the engines it was told (`runners`: the
    // registry's rows and `gate(row)`, the machine's trial gate of an engine's version, #223) and the cell inspected, if any — so that a
    // press acts on the cards it was pressed on, not on a list worked out again since.
    this.drawn = { line: null, cells: new Map(), runners: null, inspection: null };
    // What `bind` gives: the page's ways to read, to choose, to draw, and its plan.
    this.doc = null;
    this.ask = async () => null;
    this.choose = () => {};
    // The way back of `choose` (issue #171): the builder chooses its launch on the rack, and the builder is the one who has to let that
    // choice go — a page that guessed it would keep a choice nobody made after a press the operator never pressed.
    this.unchoose = () => {};
    this.redraw = () => {};
    // Ask once per bound page, even if the alias catalog fails.
    this.idsAsked = null;
    this.plan = null;
    // The model list's choice (machine-models.js MachineModelsChoice): an assembly shown picks its model there (`inspect`, issue #152), and so
    // does a released configuration, so the builder keeps building it across drawings. Null until bound: a detached builder picks nothing.
    this.models = null;
    // The whole row of the model's quants (issue #263): the files that are here and the ones the hub has but the machine lacks, ordered
    // worst-first by the one table of bits. It owns its reading of the hub and its fetches; the page's redraw, admin gate and toast are
    // wired in `bind`, as the panel's are. A detached builder (the tests) reads nothing and offers no fetch. Made on first use, not here:
    // quant-row.js stands in the ring of imports that leads back to this module (by hf-repo-view.js) — the trap of the panel below (issue #206).
    this.admin = () => false;
    // What is said of a saved assembly's start over its conversation (on-demand-cell.js): written by the on-demand screen, which this module does
    // not import (its graph reaches the page's whole state). A builder with no page says nothing of it.
    this.startWords = () => "";
    // The start line a build makes (POST /api/llama-command-preview): (config, values, engineId), `values` null for a build that keeps none,
    // `engineId` "" for none said — for what a plan that moves a part of the model changes in it (issue #504; the review's point 3 on !1149: the
    // build as it is, by its values and its engine ID). The page's own way to the controller, wired in `bind`; a builder with no page shows no line.
    this.preview = async () => null;
    // The rows of the parts the Place node drew last, by the assembly they are of: the part a press on a row's grip takes is read here
    // (`carryOf`), so the drag carries what the operator sees. Null until a saved assembly's Place node is drawn.
    this.partsDrawn = null;
    // The quant step's viewed absent quant (issue #268, `focusQuant`): a view, not a build pick — `picked.quant` stays a file that is here, so
    // nothing absent is ever locked or started. "" when the step follows the build pick; cleared whenever a file is picked or let go.
    this.quantView = "";
    this.quantViewName = "";
  }

  /** The row of the model's quants, made once on first use and kept — see the constructor's note on the ring (issue #263, issue #206). */
  get quantRow() { return this._quantRow ??= new QuantRow(); }

  /** The panel of the launch's settings (launch-settings.js): its own state — which card is open, what it asked the controller for,
   *  where its window stands — so it is made once, on the first use, and kept. Not while this module evaluates: `MACHINE_BUILD` is
   *  built as machine-build.js runs, `LaunchSettingsPanel` belongs to a module of the ring that leads back here, and a page that
   *  enters the ring from that side dies at "Cannot access 'LaunchSettingsPanel' before initialization" — the trap that killed the
   *  board on 2026-11-20 (93d2bcae, issue #206). The late answer is the same panel the early one would have been. */
  get panel() { return this._panel ??= new LaunchSettingsPanel(this); }

  /** The asking of the parts of the assembly shown (part-places.js PartPlanAsk), made on first use and kept, as the panel is. */
  get partAsk() { return this._partAsk ??= new PartPlanAsk(); }

  /** The grid of the engine IDs in the Engine node (build-id-grid.js, issue #720): its filter and its search, the marks, the cards' faces —
   *  made on first use and kept, as the panel is, and for its reason: a page that enters the ring from build-id-grid.js runs this module
   *  before that class exists. */
  get ids() { return this._ids ??= new BuildIdGrid(this); }

  /** The operator's trust in the launch model's own code (launch-trust.js, issue #703): what wants it, and the press that gives it. */
  get trust() { return this._trust ??= new LaunchTrust(this); }

  /** The start line's change a plan that moves a part makes (part-places.js PartLine), made on first use and kept. */
  get partLine() {
    return this._partLine ??= new PartLine({ preview: (asked) => this.preview(asked.config, asked.values, asked.engineId) });
  }

  trainLaunch() { return this.assembly.fixed && !this.inspected && !this.drawn.inspection ? this.launch() : null; }

  mountTrain(doc = this.doc) {
    this.train?.mountBuild(this, doc);
  }

  carryOf(cellId, kind) {
    if (kind.startsWith("train:")) return this.train?.carry(cellId, kind.slice(6)) || null;
    const drawn = this.partsDrawn;
    if (!drawn || drawn.cellId !== String(cellId)) return null;
    const row = (drawn.rows || []).find((one) => one.part?.kind === String(kind));
    return row ? new PartCarry({ cellId, row }) : null;
  }

  /** Nothing picked: the model's three steps empty, nothing locked, the stage on the first step. `held` keeps each card as it was picked —
   *  its name, its file, its fields — so the launch is read from what was chosen, not worked out again from a list that may have moved since.
   *  `step` is the node of the path the stage shows (LaunchPath.STEPS): a step of the build, or the model, the place, the power, the talk. */
  reset() {
    if (this.plan?.cellId === MachineBuild.KEY && !this.starting()) this.plan.clear();
    this.assembly?.release();
    // Nothing is picked, so the map has no launch of mine to lay — and the choice it was laid under goes with it (issue #171). Called from
    // the constructor too, before the page is bound: a builder with no page has no page to let go of.
    this.unchoose?.(MachineBuild.KEY);
    // A new draft: its path is another list of nodes than the last draft's, read from its top (`pathKey`, `reveal`).
    this.round = (this.round || 0) + 1;
    this.edits = {};
    // The panel is closed through the field, not the accessor: `reset` runs from the constructor too, and the accessor would
    // build a panel the builder has no need of yet — in the very moment its class may not be read yet (see `get panel`).
    // No panel made yet is the absence it names: nothing is open, so there is nothing to close.
    this._panel?.close();
    this.model = "";
    this.host = "";
    this.picked = { engine: "", quant: "", params: "" };
    this.held = { engine: null, quant: null, params: null };
    this.quantView = "";
    this.quantViewName = "";
    this.step = "engine";
    this.inspected = "";
  }

  /** The step the stage goes to once a card is put: the first of the engine and the quant still missing, else the settings — which a launch
   *  may go without, so the stage stays there with them. */
  nextStep() {
    return ["engine", "quant"].find((kind) => !this.picked[kind]) || "params";
  }

  /** The step still to choose, framed on the path (issue #88, the owner's variant Б): the first of the three with nothing in its place, the
   *  settings too — "" once all three are chosen. Not `nextStep`, which is where the stage goes and stays on the settings, chosen or not. Once
   *  the assembly is locked no step of the three is to choose: the place is, while no plan lays it (`pathView`). */
  upcoming() {
    return MachineBuild.COLUMNS.find((kind) => !this.picked[kind]) || "";
  }

  // ── what each step offers ────────────────────────────────────────────────────────────────────────────

  /** The registry's row of a runner, as the drawing was told it. */
  row(id) {
    return (this.drawn.runners?.rows || []).find((r) => r.id === id) || null;
  }

  /** The row the launch's engine runs by: the registry's, or the stand-in of the picked engine ID's own line for an engine the registry
   *  has no row of (own-line.js OwnLine, #721): the controller starts such a build by the line. null while no engine is picked. The same of
   *  engine `runner` on ID `number`: a saved build's. */
  engineRow(runner = this.runner, number = this.picked.engine) {
    return this.row(runner) || (runner ? OwnLine.rowOf(this.aliasesRead().data, number, runner) : null);
  }

  /** The engine the picked engine ID runs by (`picked.engine` is the ID's number since issue #720): the runner of the card it was picked
   *  with, "" while none is picked. Every rule of the engine — its row, its sets, its drafts, the owner's block — reads this. */
  get runner() {
    return this.picked.engine ? String(this.held.engine?.runner || "") : "";
  }

  /** A missing observation is not permission to choose an engine. The same choice gates picks and an already assembled launch. */
  engineState(model, runner) {
    return this.warnings === null ? "unread" : this.warnings[model]?.[runner] ? "blocked" : "allowed";
  }

  /** Whether the engine of row `engine` runs no file of the model picked: it is blocked for it, or nobody read which are. */
  barred(engine) {
    return !!engine && this.engineState(this.model, engine.id) !== "allowed";
  }

  /** The engine IDs the launch may run by (issue #720, the owner's variant Б): a card for each ID with an engine of the page's one reading
   *  of the aliases, in the order the model's marks put them (EngineIdGrid.cards) — seen working, said, the rest; on this machine before
   *  the others —, each with the window's verdict on it (LaunchEngineVerdict, #721). None while the aliases are not read. */
  engines() {
    const runners = this.drawn.runners?.rows || [];
    const verdict = new LaunchEngineVerdict(this);
    return EngineIdGrid.cards(this.aliasesRead().data?.engineIds, { marks: this.ids.marks(), host: this.host, runners, catalog: this.engineCatalog, words: t, language: lang })
      .map((card) => verdict.of(card));
  }

  /** The card of the engine ID picked, as the cards are now (`engines`): null while none is picked, or the ID is gone from the table. */
  engineCard() {
    return this.picked.engine ? this.engines().find((card) => card.key === this.picked.engine) || null : null;
  }

  /** The legacy warning API stores the owner's choice. Blocking an engine already picked removes its launch immediately;
   *  the file stays picked, so another engine can be chosen. Existing cells are not changed or stopped. */
  engineBlock(model, runner, blocked) {
    const marks = { ...this.warnings?.[model] };
    if (blocked) marks[runner] = true; else delete marks[runner];
    this.warnings = { ...this.warnings, [model]: marks };
    if (model === this.model && blocked && this.runner === runner && !this.starting()) {
      this.assembly.release();
      this.unpick("engine");
      this.step = "engine";
    }
    this.changed();
  }

  /** The model's builds as the list reads them (machine-models.js MachineModels.build), each by its quant and what it weighs. No file is
   *  refused for the engine ID picked (issue #720: the refusals by a file's name or kind went — an engine that cannot read a file says so
   *  at its start, in its log and in the loads that failed, #155) — but by the weight formats an engine ID of its own line declares (#721,
   *  own-line.js OwnLine.formatWhy): the operator's word of what that engine reads, where the caravan's code describes no engine. A build the library holds only some parts of (issue #136: one part of
   *  nine was a card like any other, to be picked, locked and placed, and its start would fail) is dim and refused: under its name, where a
   *  size stands, how many of its parts lie there — a size it has none — and in its hover where the rest is fetched; so is a file its header
   *  shows cut short (issue #155). The verdict is the build's own with the engine picked (LibraryLack.of, given the engine's row: the parts
   *  the list counts and the header the controller read, then a load of it with that engine that failed on this machine the last time, said
   *  with the engine's name and the version it runs as there, #429), worded by LibraryLack, never worked out again here. A failed load is
   *  dim too and refuses nothing (`failed`): the operator may pick the file on purpose, and its start asks once, naming the error. A file
   *  nobody checked or tried is no verdict, and is offered. The owner's block of the engine picked for this model refuses every file. A split
   *  file whose first part is not here is one of parts missing too, though the list knows no build of it (QuantRow.headless, issue #749); and one
   *  the library lacks is offered where the machine starts from a copy of its own (QuantRow.copied).
   *  `line`, `engine` and `barred`: another model's and engine's, a saved build's, which no later block takes apart. */
  quants(line = this.drawn.line, engine = this.engineRow(), barred = this.barred(engine)) {
    return [...(line?.builds || []), ...QuantRow.headless(this.drawn.rows, line?.name), ...this.quantRow.copied(line, this.drawn, (server) => this.fileOf(server))].map((build) => {
      const file = build.file;
      const size = Number(build.gb);
      // The build's own verdict (machine-models.js `build`): parts missing (issue #136), a file cut short or a failed load (issue #155).
      const lack = LibraryLack.of(build, engine);
      // An engine ID's own line whose ID declares the weight formats its engine reads is offered the files of those alone (#721).
      const off = OwnLine.formatWhy(engine, build);
      // What its folder says of the model's own code (issue #154) rides the card as it was picked: the Settings step and the start read it.
      // A cache folder is named by what it holds (LibraryPath.cacheRepo), not by the markup of its name (#168).
      const at = String(file).split("/").pop();
      return { kind: "quant", key: file, name: new LibraryPath(file).quant() || LibraryPath.cacheRepo(at) || at,
               sizeGb: size > 0 ? size : 0,
               customCode: build.customCode ?? null, lack, failed: lack?.state === "failed",
               detail: lack ? LibraryLack.short(lack) : size > 0 ? MachineSize.compact(size) : "", foreign: off,
               ok: !off && !LibraryLack.refuses(lack) && !barred,
               why: off || LibraryLack.words(lack) };
    });
  }

  /** The whole row of the quant step (issue #263): the model's files that are here (`quants`) and the ones its repositories have but the
   *  machine lacks, merged and ordered worst-first by the one table of bits. The hub is asked for the model's repositories as the step is
   *  drawn (`QuantRow.ensure`) — for all of its files', which a file picked does not narrow (machine-models.js `shownLine` names the one of
   *  that file); until an answer lands the row is the files that are here, and the reading's own state says what is still asked or what
   *  failed (`sources`: of whom), never a row that pretends the model has no other files. An entry says what is wrong with it for the engine:
   *  `foreign`, its format is none the engine's ID reads; `barred`, the engine is blocked for the model, or nobody read which are. */
  quantRowView(line = this.drawn.line, engine = this.engineRow(), barred = this.barred(engine)) {
    const sources = QuantRow.sources(line);
    this.quantRow.ensure(sources);
    const entries = QuantRow.merge(this.quants(line, engine, barred), this.quantRow.readFiles(sources))
      .map((entry) => ({ ...entry, barred, foreign: entry.here ? entry.card.foreign : OwnLine.formatWhy(engine, entry.file) }));
    return { entries, state: this.quantRow.stateOf(sources), sources };
  }

  /** The file a saved build's record names, by the field its engine keeps it in. */
  fileOf({ slotConfig, engineId }) { return String(slotConfig?.[this.engineRow(cellRunnerId(slotConfig), engineId)?.modelField || "MODEL_FILE"] ?? "").trim(); }

  /** The machine's cards as the quant step measures its files by them: each named as its lane names it, its memory in GiB, null where it says none. */
  cardRooms() {
    return (this.drawn.gpus || []).map((gpu) => ({ name: MachineMap.cardName(gpu?.name), gib: CardRoom.said(gpu?.memoryTotalMiB) / 1024 || null }));
  }

  /** The aliases of the engine ID the launch is put on — the one picked (BuildAliasValues.onPage, issue #720) — from the page's one reading of the
   *  aliases (`aliasesRead`): what a set's values are placed on (`applySet`), what the Settings step draws its rows by, and what the
   *  caravan's defaults are said in (`roleDefaults`). null while they are not read, or no engine is picked. */
  launchAliases() {
    return this.runner ? BuildAliasValues.onPage(this.picked.engine, this.runner, this.aliasesRead().data) : null;
  }

  params() {
    const { line, cells } = this.drawn;
    const engine = this.runner;
    if (!engine) return [];
    const maker = this.makerSet(line, engine);
    const saved = this.sets.filter((set) => set.source === "owner" && SetOnEngine.matches(set, engine)).sort((a, b) => String(b.changed).localeCompare(String(a.changed))).map((set) => ({ ...set, kind: "params", key: `set:${set.id}`, ok: true }));
    const own = (line?.launches || []).filter((server) => MachineMap.idOf(server) && cellRunnerId(server.slotConfig) === engine).map((server) => {
      const cellId = MachineMap.idOf(server);
      return { kind: "params", key: `cell:${cellId}`, name: "", source: "cell", runner: engine, cellId,
        detail: String(cells.get(cellId)?.quant || ""), ...this.ownCard(server, engine) };
    });
    const kept = this.preferences.draft(this.model, engine);
    const draft = kept || (this.held.params?.source === "draft" ? this.snapshot() : null);
    const caravan = this.caravanSet();
    const before = [maker, ...(draft ? [{ ...draft, kind: "params", key: "draft", source: "draft", ok: true }] : []),
      { kind: "params", key: "defaults", name: "", source: "caravan", values: this.defaultValues(), atStart: caravan, detail: DefaultCard.empty(caravan),
        ok: true }, ...saved];
    return [...before, ...MachineBuild.distinct(own, before, (card) => MachineBuild.named(card, this))];
  }

  /** What the card of saved build `server` of engine `engine` holds (#651 step 5.4c, the remainder's R3): its settings (`fields`,
   *  `fieldsOfCell`), the ones of them it says (`omitted`: every field the card counts beside its values), its values by alias ID, and
   *  whether a launch can be taken from it (`ok`, else `why`). A build that keeps values, on an engine ID that starts from them, is its
   *  values and its fields: a launch of it runs with those (SetOnEngine.exact). A build of such an ID that still stands on its fields
   *  says no values, and its card is unavailable, its words naming the way onto values: the build's own Settings, where the form shows
   *  what the controller's move makes of its fields and applies it (BuildDraft) — the page makes up no values out of fields. A build of an
   *  ID that starts from its fields is its fields alone, as it runs. While the aliases are not read, which of these it is is not known,
   *  and the card says so. */
  ownCard(server, engine) {
    const fields = MachineBuild.fieldsOfCell(server?.slotConfig || {});
    const omitted = Object.keys(fields).filter((field) => fields[field] !== "");
    const aliases = BuildAliasValues.onPage(String(server?.engineId || ""), engine, this.aliasesRead().data);
    if (!aliases) return { fields, omitted, values: {}, ok: false, why: AliasCatalogReader.PAGE.unreadWords() };
    if (!aliases.fromCommands) return { fields, omitted, values: {}, ok: true };
    const values = server?.slotValues && typeof server.slotValues === "object" && !Array.isArray(server.slotValues) ? server.slotValues : null;
    if (!values) return { fields, omitted, values: {}, ok: false, why: t("launchCardOnFields", { id: aliases.number }) };
    return { fields, omitted, values: { ...values }, ok: true };
  }

  /** The words a set is told by: its values, by meaning, in one order. Two sets of the same values are one set on a card. */
  static setKey(values) {
    return JSON.stringify(Object.entries(values || {}).sort(([a], [b]) => a.localeCompare(b)));
  }

  /** The sets of saved assemblies, one card per distinct set (the live page, 2026-11-15: three pairs of cards from assemblies with the same
   *  values, none told apart): an assembly whose fields repeat another's offers nothing more; one whose values a card before it — the maker's,
   *  a draft, the caravan's defaults, a saved set — already says, with no field beyond them, is that card; a card left that reads as another
   *  card reads — its name (`label`, the card's own words) and what it says under it — says whose it is, the assembly's own number, so no two
   *  cards on the stage read alike. */
  static distinct(own, before, label = (card) => MachineBuild.setKey(card.values)) {
    const said = new Set(before.filter(Boolean).map((card) => MachineBuild.setKey(card.values)));
    const fieldsSeen = new Set();
    const kept = [];
    for (const card of own) {
      // Two builds of the same fields are one card only where their values are the same too: builds on values differ by their values.
      const fields = JSON.stringify([Object.entries(card.fields || {}).filter(([, value]) => String(value ?? "") !== "").sort(([a], [b]) => a.localeCompare(b)),
        MachineBuild.setKey(card.values)]);
      if (fieldsSeen.has(fields)) continue;
      fieldsSeen.add(fields);
      if (!card.omitted?.length && said.has(MachineBuild.setKey(card.values))) continue;
      kept.push(card);
    }
    const reads = (card) => `${label(card)}\n${card.detail || ""}`;
    const shown = new Map();
    for (const card of [...before.filter(Boolean), ...kept]) shown.set(reads(card), (shown.get(reads(card)) || 0) + 1);
    return kept.map((card) => (shown.get(reads(card)) > 1
      ? { ...card, detail: [card.detail, t("machineCellIdWord", { id: card.cellId })].filter(Boolean).join(" · ") } : card));
  }

  /** What the card «По умолчанию» applies when it is picked: the caravan's defaults by role (`roleDefaults`), with the window the model
   *  was trained for (0) where the launch's engine ID has an alias that holds the window and the defaults say none. None for an engine
   *  outside llama.cpp's config: the caravan's defaults are that config's, and another engine reads a window of 0 as said
   *  (Runner::zero_window) — a vLLM line of `--max-model-len 0`. What the card shows is another fact (`caravanSet`, the card's
   *  `atStart`): a set computed for one model, held with the picked card, would ride into a launch of another model. */
  defaultValues() {
    const values = this.roleDefaults();
    const aliases = this.launchAliases();
    const window = aliases && this.row(this.runner)?.llamaConfig ? AliasRoles.holderOf(aliases.catalog, aliases.number, AliasRoles.CONTEXT) : null;
    if (window && !Object.hasOwn(values, window.id)) values[window.id] = 0;
    return values;
  }

  /** The caravan's defaults of a new build said as values by alias ID (#651 step 5.4c, the remainder's R2): each of the roles the caravan
   *  says (NewCellDefaults.ROLES), in the word its table of defaults gives the role, put into the alias that holds the role on the launch's
   *  engine ID (BuildAliasValues.placeRoles) — no flag of the page's own, no switch of an alias without a role. A role its table says
   *  nothing of, or no alias holds there, is no value. None for an engine outside llama.cpp's config, whose defaults the table is not, and
   *  while the aliases are not read. */
  roleDefaults() {
    const row = this.row(this.runner), aliases = this.launchAliases();
    if (!row?.llamaConfig || !aliases) return {};
    const { writes } = aliases.placeRoles(NewCellDefaults.roleWords(row, this.defaults()));
    return Object.fromEntries(Object.entries(writes).filter(([, value]) => value !== ""));
  }

  /** What the caravan sets at a new start of the launch built here (#651 step 5.4d, the card «По умолчанию», mock-up variant 3): its
   *  values by alias ID out of the start's own computation (`caravan`: LaunchConfig.caravan) — the launch with no values of its own, as no
   *  assembly's own, the caravan's defaults under it —, whatever card is picked. `{ state, id, values }`; "none" while no launch is whole,
   *  "unread" where nothing is bound to ask. The card shows it (`atStart`, in its own order: launch-cards.js DefaultCard) and never
   *  applies it (`defaultValues`). */
  caravanSet() {
    const launch = this.launch();
    if (!launch) return { state: "none", id: "", values: {} };
    return this.caravan({ ...launch, exact: false, values: {}, under: this.underValues() }) || { state: "unread", id: "", values: {} };
  }

  snapshot() {
    const card = this.held.params;
    return { values: { ...(card?.values || {}), ...this.edits }, fields: { ...(card?.fields || {}) }, omitted: [...(card?.omitted || [])],
      runner: card?.runner || this.runner, baseId: card?.baseId || (card?.source === "owner" ? card.id : "") };
  }

  makeDraft() {
    if (this.held.params?.source === "draft") return;
    const snapshot = this.snapshot();
    this.picked.params = "draft";
    this.held.params = { ...snapshot, kind: "params", key: "draft", source: "draft", ok: true };
    this.edits = {};
  }

  rememberDraft() {
    if (this.held.params?.source === "draft") this.preferences.remember(this.model, this.runner, this.snapshot());
  }

  addParameters(values) {
    if (!this.editable()) return false;
    this.makeDraft();
    Object.assign(this.edits, values);
    this.rememberDraft(); this.inspected = ""; this.panel.invalidate(); this.changed(); this.panel.paint();
    return true;
  }

  removeParameter(id) {
    if (!this.editable()) return false;
    this.makeDraft();
    // A value is the alias's alone (#651 step 5.4c): taking it out takes no field of the build with it.
    delete this.held.params.values[id]; delete this.edits[id];
    this.rememberDraft(); this.panel.invalidate(); this.changed(); this.panel.paint();
    return true;
  }

  makerSet(line, engine) {
    const set = this.sets.find((set) => set.source === "maker" && set.model === line?.name);
    const values = set?.values || this.makerNow[line?.name] || {};
    const notes = this.notes();
    const text = String(notes.texts?.[line?.name] || "").trim();
    const numbers = Object.keys(values).length > 0;
    const state = numbers ? "numbers" : notes.unread ? "unread" : notes.texts === null ? "reading" : text ? "text" : "none";
    const detail = numbers ? "" : t({ unread: "launchMakerUnread", reading: "machineBuildSetsReading", text: "launchMakerText", none: "launchMakerNone" }[state]);
    // The flags of the maker's table no alias of the ID they were placed on takes (`makerSkipped`): its card names them, a set of them never.
    const skipped = Array.isArray(this.makerSkipped[line?.name]) ? this.makerSkipped[line.name] : [];
    return { ...set, kind: "params", key: "maker", source: "maker", name: `${t("machineBuildMaker")}${set?.edited ? ` · ${t("launchEdited")}` : ""}`, model: line?.name,
      values, text, state, detail, ok: numbers, skipped, engineId: this.makerEngineId };
  }

  /** What the engine leaves to be decided where alias `alias` of the launch says no value (alias-settings.js, the one rule): this builder
   *  brings what only it knows — the window the model was trained for, and the engine's name. */
  defaultWord(alias) {
    const trained = Number(this.trained(this.picked.quant) || this.drawn.line?.window?.hi || this.drawn.line?.contextLength);
    return AliasSettings.defaultWord(alias, { engine: this.row(this.runner)?.id || "", trained });
  }

  /** `set` as this launch takes it (SetOnEngine.apply): its values on the aliases of the launch's engine ID (`launchAliases`), less what
   *  the model of the launch takes none of — by the rule the parameter picker offers by (Qwen4Build.takes, #561), which names roles: an
   *  alias is asked by the role it holds. Before a file is picked there is no model to ask. The settings, a set's card and a set's name
   *  all read this one answer. */
  applySet(set) {
    const engine = this.runner, row = this.row(engine), file = this.picked.quant, aliases = this.launchAliases();
    const takes = file && aliases ? (id) => Qwen4Build.takes(aliases.catalog.alias(id)?.role || "", row, file) : undefined;
    return SetOnEngine.apply(set, engine, aliases, takes);
  }

  /** What the picked card and the edits say (#651 step 5.4c): `values` by alias ID — the card's for the launch's engine, the edits over
   *  them —, the answer of `applySet` for them (`applied`, `skipped`), and `exact` with `fields`: a saved build's own card (or a draft made
   *  of one) for its own engine carries that build's settings (SetOnEngine.own), and a launch of it runs with them and nothing under them
   *  (`settings`, issue #122). A value the launch's model takes none of is in `skipped`; `values` keeps it, for a save of the set and for
   *  another model. No field of an alias is written: a value goes to the start as a value (`launchValues`). */
  application() {
    const card = this.held.params, engine = this.runner;
    const values = { ...(SetOnEngine.matches(card, engine) ? card?.values : {}), ...this.edits };
    return { ...this.applySet({ values }), values, fields: { ...SetOnEngine.own(card, engine) }, exact: SetOnEngine.exact(card, engine) };
  }

  /** The values the Settings step draws a field for (the review's Important F on 0558c3771): each one the card and the edits put on the
   *  launch's engine ID (`application`'s `applied`), and each edit not sent while the ID has a command for its alias — a word its template
   *  refuses (`refusal`, AliasValueCheck's answer), or a model that takes none of it —, with why (`why`, a key of the page's words). An
   *  edit is the operator's: its field and its ✕ stay while it is an edit, so it is fixed or taken out where it was typed, «Add to this
   *  run» does not offer it again, and a word refused stops the start (`refusal`). A card's value the ID does not take is said below the
   *  fields, as before (#561). In the order of /params; none while the aliases are not read. */
  fields(applied = this.application()) {
    const aliases = this.launchAliases();
    if (!aliases) return [];
    const held = applied.skipped.filter((one) => Object.hasOwn(this.edits, one.id) && SetOnEngine.FIELDED.has(one.why)).map((one) => {
      const alias = aliases.catalog.alias(one.id);
      const refusal = one.why === "launchNoValue" ? aliases.refusal(alias, BuildAliasValues.stored({ [one.id]: one.value })[one.id]) : null;
      return { ...one, alias, command: aliases.command(alias), refusal };
    });
    const rows = [...applied.applied, ...held];
    return BuildAliasValues.inOrder(aliases.catalog, rows.map((row) => row.alias)).map((alias) => rows.find((row) => row.id === alias.id));
  }

  /** The settings the launch's start keeps beside its values (`launch`): a saved build's own card its fields alone (`application`), any
   *  other the caravan's defaults for an engine of llama.cpp's config — where its engine ID starts from alias commands, only the service
   *  fields of them reach the save (launch-config.js LaunchConfig.of): the rest the values say. */
  settings() {
    const applied = this.application();
    const under = !applied.exact && this.row(this.runner)?.llamaConfig ? MachineBuild.fieldsOfCell(NewCellDefaults.fields(this.defaults())) : {};
    return { fields: { ...under, ...applied.fields }, exact: applied.exact };
  }

  /** The values the launch's build keeps by alias ID, beside its fields (#651 step 5.4c): `values`, what its card and the edits say
   *  (`application`), and `under`, the caravan's defaults said by role (`underValues`), which stand under them for a launch of llama.cpp's
   *  config that is no saved build's own. The engine ID of the build to be takes them or names why not (launch-config.js `LaunchConfig.of`).
   *  A value the launch's model takes none of (`launchNotForModel`, Qwen4Build.takes) is not sent: the start refuses it (the reader's
   *  Important 2 on !1149: Loop of a set went with a Flash-Next pack). It is said, and the set keeps it (`application`). */
  launchValues() {
    const applied = this.application();
    const untaken = new Set(applied.skipped.filter((one) => one.why === "launchNotForModel").map((one) => one.id));
    const values = Object.fromEntries(Object.entries(applied.values).filter(([id]) => !untaken.has(id)));
    return { values, under: applied.exact ? {} : this.underValues() };
  }

  /** The caravan's defaults under a launch, by alias ID (`roleDefaults`, the remainder's R2): for a launch of llama.cpp's config. */
  underValues() {
    return this.roleDefaults();
  }

  edit(id, value) {
    if (!this.editable()) return false;
    this.makeDraft();
    this.edits[id] = value;
    this.rememberDraft();
    this.changed();
    this.panel.invalidate();
    return true;
  }

  resetEdit(id) { if (!this.editable()) return false; delete this.edits[id]; this.rememberDraft(); this.changed(); this.panel.invalidate(); }

  /** A saved set as config fields: the controller keeps numbers and booleans, a cell's config holds words (a box as "1" or "0"). */
  static fieldsOfSet(fields) {
    return Object.fromEntries(Object.entries(fields || {}).map(([key, value]) => [key, typeof value === "boolean" ? (value ? "1" : "0") : String(value)]));
  }

  /** A cell's settings: everything it keeps but its name, its files and its place (`setting`) — and the role words the controller lays on
   *  the config of a build on values (AliasRoles.KEY), a view of its values, never a field of it. */
  static fieldsOfCell(config) {
    return Object.fromEntries(Object.entries(config || {}).filter(([key]) => key !== AliasRoles.KEY && MachineBuild.setting(key))
      .map(([k, v]) => [k, String(v ?? "")]));
  }

  // ── picking ──────────────────────────────────────────────────────────────────────────────────────────

  /** The model the builder shows: picking another one empties the places, because nothing picked for one model goes with another. The
   *  board's builder asks it too, with the model picked, before it tells the map of the launch (topology-nodes.js), so that the map never
   *  draws a launch the builder is about to let go. */
  follow(line, host) {
    const name = String(line?.name || "");
    if (name !== this.model || String(host || "") !== this.host) {
      this.reset();
      this.model = name;
      this.everPicked ||= !!name;
      this.host = String(host || "");
    }
  }

  /** The cards of one step, for what was drawn. */
  cards(kind) {
    return kind === "engine" ? this.engines() : kind === "quant" ? this.quants() : this.params();
  }

  resume(choice, host) {
    const selection = this.preferences.takeReturn(host);
    if (!selection || choice.picked) return false;
    choice.pick(selection.model);
    this.returning = { ...selection, host: String(host) };
    return true;
  }

  /** The launch the person left the page with, put back once the sets are read, the model is drawn and the engine IDs read (issue #720):
   *  only a return asks them, and waits for them. A return kept before #720 names a runner, no ID: its quant is put back, its engine not. */
  restore() {
    const saved = this.returning;
    if (!saved || this.read !== "read" || !this.drawn.line || this.model !== saved.model || this.host !== saved.host) return;
    const ids = this.aliasesRead();
    if (!ids.data && ids.asking) return;
    this.returning = null;
    for (const kind of MachineBuild.COLUMNS) if (saved.picked[kind]) this.pick(kind, saved.picked[kind]);
    if (saved.view) Object.assign(this, saved.view);
    this.step = saved.step;
    // The rack collected its facts before this drawing restored the launch; collect again once the drawing ends.
    queueMicrotask(() => this.redraw());
  }

  rememberReturn() {
    this.rememberDraft();
    // The file looked at too (issue #749): it is fetched on /hf, and the person comes back to it.
    const { quantView, quantViewName } = this;
    return this.preferences.returnTo(this.host, { model: this.model, picked: { ...this.picked }, step: this.step, view: { quantView, quantViewName } });
  }

  /** A card put in its place: a blocked or unread card is refused; engine changes retain portable values and name unsupported meanings. An
   *  engine's card is put by its engine ID (`picked.engine`, issue #720); the draft of the settings is the engine's, whichever of its IDs. */
  pick(kind, key) {
    if (!this.editable()) return false;
    const card = this.cards(kind).find((c) => c.key === key);
    if (!card || !card.ok) return false;
    if (kind === "engine" && card.runner !== this.runner && this.held.params?.source === "draft") {
      this.rememberDraft();
      const draft = this.preferences.draft(this.model, card.runner);
      if (draft) {
        this.held.params = { ...draft, kind: "params", key: "draft", source: "draft", ok: true };
        this.edits = {};
      }
    }
    if (kind === "params") this.edits = {};
    this.picked[kind] = key;
    this.held[kind] = card;
    // A file put in the quant's place is the step's selection: the viewed absent quant (issue #268) goes, the line follows the pick.
    if (kind === "quant") { this.quantView = ""; this.quantViewName = ""; }
    return true;
  }

  /** A place emptied. Without an engine there is no set either. */
  unpick(kind) {
    if (!this.editable()) return false;
    this.picked[kind] = "";
    this.held[kind] = null;
    if (kind === "params") this.edits = {};
    if (kind === "engine") this.unpick("params");
    if (kind === "quant") { this.quantView = ""; this.quantViewName = ""; }
  }

  /** Whether the cards standing in the steps make a launch: an engine ID and a file, the engine ID's card one that may be picked now —
   *  asked again here and not guessed from the pick: the owner's block put on its engine since, or the machine's trial gate closed on its
   *  version, takes the launch apart (issue #168: «there is nothing to start» is said before the start, not by it). The file's card is
   *  asked again the same way (`quants`, with the engine ID standing now): an ID of its own line takes the files of the weight formats it
   *  declares alone (#721), so a file picked for another ID stays picked, its card dim and saying why, and makes no launch until a file
   *  that ID reads, or an ID that reads the file, stands (the review of !1202, finding 3). A file the step shows no card of is judged by
   *  none here: no other refusal of a file by its engine was ever the window's (issue #720). The lock, the state line, the start list and
   *  the switch all read this one answer. */
  whole() {
    if (!this.picked.quant || !this.engineCard()?.ok) return false;
    return this.quants().find((card) => card.key === this.picked.quant)?.ok !== false;
  }

  /** What the builder is at, as its drawing says (`data-t-state`): "none" — no model picked, so nothing can stand in its places yet;
   *  "building"; "whole" — an engine ID and a quant stand there, and the launch may be locked (`whole`). */
  state() {
    if (!this.drawn.line) return "none";
    return this.whole() ? "whole" : "building";
  }

  /** The set this launch is taken from, as the mark a save keeps (issue #205): the saved set standing in the settings step —
   *  the owner's or the maker's, by its id and the name the controller keeps now. null when the launch is not from a saved set
   *  (the caravan's defaults, a draft — even one made of a set, for a draft is the operator's own edit — or a cell's snapshot):
   *  such a launch writes no mark, and the cell keeps the mark of the last set it was launched from. A set the page no longer
   *  holds (deleted since the read) names nothing: the mark is of a set that is there. */
  setMark() {
    const card = this.held.params;
    if (!card || !["owner", "maker"].includes(card.source) || !card.id) return null;
    const live = this.sets.find((set) => set.id === card.id);
    return live && SetOnEngine.matches(live, this.runner) ? { id: live.id, name: String(live.name || "") } : null;
  }

  /** The launch as a cell to be: its machine, engine and engine ID (`engineId`, the one picked, issue #720), file, what the file weighs, and the settings (`settings`: `fields`, and `exact` for a
   *  set that is a saved assembly's own, which a start keeps as they are — `kept`). `set`: the mark of the saved set the launch is taken
   *  from (`setMark`), which the save keeps beside the cell's config (issue #205) — null when it is taken from none. No cellId and no port:
   *  its Start makes the cell, and the cell's scout leases a port when it runs. null while it is not whole or no machine is shown. */
  launch() {
    if (!this.whole() || !this.host) return null;
    if (this.assembly.fixed) return this.assembly.read();
    const quant = this.held.quant || {};
    // A file that lies straight in the library has no quant's folder: its card is named by the file, which is the model's name too, and
    // "x · x" was the name the start was asked about (seen on the stand).
    const build = String(quant.name || "");
    const { fields, exact } = this.settings();
    const { values, under } = this.launchValues();
    // The verdict its quant's card says now (`quants`): a file that did not load last time is started on purpose, its start asking once.
    const lack = this.quants().find((card) => card.key === this.picked.quant)?.lack || null;
    return { host: this.host, runner: this.runner, engineId: this.picked.engine, file: this.picked.quant,
             name: build && build !== this.model ? `${this.model} · ${build}` : this.model,
             sizeGb: Number(quant.sizeGb) || 0, fields, exact, values, under, laid: this.laid(values, under), lack, set: this.setMark() };
  }

  /** The role words of a launch on values (#651 step 5.4c), as the controller lays them on a saved build (AliasRoles.laidOf): what the
   *  readers of a role read the launch by — the trust of the model's code (`trust`), the map's facts of it (`config`) —, its values by alias
   *  ID over the caravan's defaults under them. null where its engine ID starts from its fields, or the aliases are not read: the readers
   *  read its fields then. A view, never saved (PlannedBuild drops it). */
  laid(values, under) {
    const aliases = this.launchAliases();
    if (!aliases?.fromCommands) return null;
    return AliasRoles.laidOf(aliases.catalog, aliases.number, BuildAliasValues.written(BuildAliasValues.stored(under), BuildAliasValues.stored(values)));
  }

  /** Why a start of the launch is refused before anything is saved. A word the operator typed that its alias's template refuses (`fields`):
   *  the start would go without it, and without the caravan's value under it (the review's Important F on 0558c3771), so it is said with the
   *  alias, the word and the reason that stands beside its field. Then a model that loads with its own code that `config` — what the
   *  start keeps of the launch — does not trust: the last gate, for the page offers no start of such a launch at all (`trust`); the
   *  controller refuses that start too (rust/crates/admin/src/domain/own_code.rs), by the same table of cases. "" when nothing here
   *  refuses it. */
  refusal(config) {
    const launch = this.launch();
    if (!launch) return "";
    const wrong = this.fields().find((row) => row.refusal);
    if (wrong) return t("launchValueRefused", { alias: String(wrong.alias.name || wrong.id), word: LaunchCards.value(wrong.value, wrong.alias), why: AliasSettings.why(wrong) });
    return this.trust.code(config).refused ? this.trust.words(launch) : "";
  }

  /** The locked assembly as the map reads a cell (MachineMap `launch`): one that stands, under the builder's key, which no list of the machine
   *  holds. */
  server() {
    return this.assembly.fixed && this.launch() ? { cellId: MachineBuild.KEY, phase: "stopped", virtual: true } : null;
  }

  /** The config the assembly's facts are worked out from: the engine, the file and the settings — what the form makes of it at Start —,
   *  with the role words of a launch on values laid on it (`laid`, AliasRoles.KEY), so a reader of a role reads its values. */
  static config(launch) {
    if (!launch) return {};
    return { ...launch.fields, RUNNER: launch.runner, MODEL_FILE: launch.file, ...(launch.laid ? { [AliasRoles.KEY]: launch.laid } : {}) };
  }

  /** Whether `cellId` — a key of the map, the plan or the choice — is the locked assembly's cell to be. */
  owns(cellId) {
    return String(cellId ?? "") === MachineBuild.KEY && !!this.server();
  }

  // ── drawing ──────────────────────────────────────────────────────────────────────────────────────────

  static icon(kind) {
    return `<svg class="machine-build-icon is-${kind}" viewBox="0 0 48 48" aria-hidden="true">${ICONS[kind]}</svg>`;
  }

  /** The name is plain text; a card draws its one identifying mark separately, and the path needs no second engine icon. */
  static named(card, builder = null) {
    return card.kind === "params" ? LaunchCards.name(card, builder) : card.name;
  }

  /** A card's state as the step's drawings say it — one rule for the grid's card and the carousel's short card (issue #268): an engine the
   *  owner blocked for the model is blocked, a card not ok is dim, the picked one is on, a last load that failed is failed (still taken),
   *  else ok. */
  static cardState(card, on) {
    return card.unwanted ? "blocked" : !card.ok ? "dim" : on ? "on" : card.failed ? "failed" : "ok";
  }

  /** A card of a step in the stage's grid (an engine's ID is drawn in its engine's tile: engine-tile.js): pressed or carried to the path it is put
   *  in its place, pressed again it leaves it. A set's "…" opens its values in the settings' room; a quant's card has the quant's chip and card
   *  instead (issue #73): what its name means, read as /quants reads it. `on` overrides which card stands picked (a saved assembly marks its
   *  own quant, issue #263); `pressable:false` draws the same card as a still thing — a saved assembly's row is read, its quant changed by
   *  the lock, not by a press here — so it carries no pick hook and is not taken into the hand. */
  cardHtml(card, { on = this.picked[card.kind] === card.key, pressable = true } = {}) {
    const title = [card.why, card.kind === "params" ? LaunchCards.detail(card, this) : ""].filter(Boolean).join(" · ");
    // A quant whose last load here failed (issue #155) is dim and still taken: "failed", its words under its name and in its hover.
    const state = MachineBuild.cardState(card, on);
    // Under its name a card says what it weighs: in the grid there is room for it, where the shelf had it in the hover only.
    // A set of a saved assembly says under its values which quant that assembly loads, and, where another card reads the same, whose it is
    // (`distinct`): two cards that read alike were one fact said twice (the live page, 2026-11-15). The card «По умолчанию» says up to three
    // of the values the caravan sets and «+N», or why it says none (#651 step 5.4d, launch-cards.js DefaultCard.summary: escaped there).
    // A saved build's card that no launch can be taken from says why under its name (#651 step 5.4c, R3: a build on its fields on an engine
    // ID of values names the way onto values).
    const detail = card.kind === "params" ? (card.key === "defaults" ? DefaultCard.summary(card, this)
      : card.source === "cell" ? escapeHtml([card.detail, card.ok ? "" : card.why].filter(Boolean).join(" · ")) : "")
      : escapeHtml(card.detail || "");
    const more = card.kind !== "quant" ? `<button type="button" class="launch-card-more" data-launch-more="${escapeHtml(card.key)}" data-t="machine-build-card-more" data-t-id="${escapeHtml(`${card.kind}:${card.key}`)}" aria-label="${escapeHtml(t("launchDetails"))}" aria-expanded="${this.panel.card === card.key}">${CaravanIcon.html("more")}</button>` : "";
    const quant = card.kind === "quant" ? QUANT_CARD.pieces(card.name, `quant:${card.key}`) : { chip: "", card: "" };
    // A quant that cannot be put in its place says so to a screen reader and is not taken into the hand (`down`): a quant of parts missing
    // (issue #136). A set that is no set of numbers stays a press — it opens its words (`press`).
    const refused = !card.ok && card.kind !== "params";
    const cls = `machine-build-card is-${escapeHtml(card.kind)}${on ? " is-on" : ""}${card.ok && card.failed ? " is-failed" : ""}${card.ok ? "" : " is-dim"}`;
    const id = escapeHtml(`${card.kind}:${card.key}`);
    const open = pressable
      ? `<button type="button" class="${cls}" data-build-card="${escapeHtml(card.kind)}" data-build-key="${escapeHtml(card.key)}" data-t="machine-build-card" data-t-id="${id}" data-t-state="${state}"${title ? ` title="${escapeHtml(title)}"` : ""} aria-pressed="${on}"${refused ? ' aria-disabled="true"' : ""}>`
      : `<div class="${cls}" data-t="machine-build-card" data-t-id="${id}" data-t-state="${state}"${title ? ` title="${escapeHtml(title)}"` : ""}${on ? ' aria-current="true"' : ""}>`;
    const close = pressable ? "</button>" : "</div>";
    return `<div class="launch-card-wrap is-${escapeHtml(card.kind)}${card.key === "maker" ? " is-maker" : ""}${card.source === "draft" ? " is-draft" : ""}">${open}${MachineBuild.icon(card.kind)}`
      + `<span class="machine-build-words"><strong>${escapeHtml(MachineBuild.named(card, this))}</strong>`
      + (detail ? `<small>${detail}</small>` : "")
      + `</span>`
      + `${on ? `<span class="machine-build-tick" aria-hidden="true">${CaravanIcon.html("done")}</span>` : ""}${close}${more}${quant.chip}${quant.card}</div>`;
  }

  /** What a step says when it has no card: which absence it is. A set is known to be missing only once the sets were read. */
  noneWords(kind) {
    if (kind === "engine") return t("machineBuildNoEngines");
    if (kind === "quant") return t("machineBuildNoFiles");
    if (!this.picked.engine) return t("machineBuildEngineFirst");
    return this.read === "read" ? t("machineBuildNoSets") : "";
  }

  /** What the settings' step says of the saved sets beside its cards: that they are being read, that they could not be, that some rows
   *  could not — never left out, or a grid of the cells' settings alone would read as "no set is saved". */
  setsWords() {
    const words = this.read === "failed" ? [t("machineBuildSetsUnread")] : this.read === "read" ? [] : [t("machineBuildSetsReading")];
    if (this.read === "read" && this.unread > 0) words.push(t("machineBuildSetsSkipped", { n: String(this.unread) }));
    return words;
  }

  /** What the assembly being built is now, read once a drawing: what the two switches (`switches`), the state line (PathPhase) and the
   *  list of what a start waits for (PowerChecks) are decided from, so the four never tell two stories. `canStart` and `where` are the map's
   *  verdict on its place; `estimate` what it takes there in words. The trust its model's code wants (LaunchTrust) comes before the kept copy
   *  and its group: a launch the start would refuse is not asked about. */
  draftFacts({ canStart = false, where = "", estimate = "" } = {}) {
    const planned = !!this.plan?.on && this.plan.cellId === MachineBuild.KEY;
    const { waiting, uncertainty } = PathPhase.forecast(planned && this.train && this.plan);
    const placed = planned && !this.starting();
    const trust = placed ? this.trust.wanted() : null;
    const group = placed && !waiting && !trust ? this.launchGroup?.preview(this.plan, this.launch(), where) : null;
    return { trust, group, absent: this.everPicked ? null : this.absent, model: !!this.drawn.line, whole: this.whole(), picked: { ...this.picked }, fixed: this.assembly.fixed,
             planned, uncertainty, canStart: !!canStart && !waiting, admin: !!this.panel.deps.admin?.(),
             busy: this.starting(), where: String(where || ""), estimate: String(estimate || "") };
  }

  /** The two switches' states (launch-switch-state.js SwitchState), for the launch being built or the cell inspected: the full page and the
   *  live rack patch both read them from the same plan verdict, cell facts and phase. `where`: where a start puts it, in the map's words. */
  switches({ canStart = false, inspection = null, where = "" } = {}) {
    if (inspection) {
      const { id, server } = inspection, cell = inspection.cell || {};
      const busy = !!this.plan?.busy && this.plan.cellId === id;
      // How far its start has read its model, while its scout measures it (ModelLoad): the switch's line says it as the card's does.
      const load = ModelLoad.now(server);
      return {
        // A stopped assembly's lock may be released into an editable draft (issue #49); a working cell keeps its cover shut.
        fix: SwitchState.lockOfCell({ releasable: this.releasable(inspection), busy }),
        // The board's word of a stop or a start asked of it rides its facts (topology-nodes.js `motion`): a stop holds "stopping…" until the
        // topology says the cell let go (remote-cells.js CellStopHold), so the switch never flips back on in between (issue #87).
        // A model the library lacks (issue #149) offers no start, a plan's neither: the switch says why (machine-models.js `inspection`). A file
        // that did not load last time (issue #155) refuses nothing: its start is offered, and asks once, naming the error.
        power: SwitchState.powerOfCell({ phase: MachineMap.phase(server), stopping: cell.motion === "stop", starting: cell.motion === "start", busy,
          planned: !!this.plan?.on && this.plan.cellId === id, canStart, planStart: `data-machine-plan-start="${escapeHtml(id)}"`,
          stop: cell.stop || "", launch: cell.launch || "", stopWhy: cell.stopTitle || "", playWhy: cell.playTitle || "", where,
          load: load ? { pct: load.pct, left: ModelCopy.left(load) } : null,
          // What the scout's watchdog owes this cell (issue #162): while a restart is owed, the press the switch offers is Stop, not Start.
          retry: SwitchState.retryOf(server),
          lacks: LibraryLack.refuses(inspection.facts?.lack) ? inspection.facts.lackWords || "" : "",
          // A model the engine will not load until the assembly trusts its own code (issue #167): the board's ▶ already withheld that start,
          // and the switch withholds it too, saying where the trust is turned on.
          code: inspection.facts?.code?.refused ? inspection.facts.codeWords || "" : "" }),
      };
    }
    const facts = this.draftFacts({ canStart, where });
    return {
      fix: SwitchState.lockOfDraft({ whole: facts.whole, fixed: facts.fixed, busy: facts.busy }),
      power: SwitchState.powerOfDraft({ uncertainty: facts.uncertainty, trust: facts.trust, group: facts.group, admin: facts.admin, fixed: facts.fixed, planned: facts.planned, canStart: facts.canStart, busy: facts.busy,
        start: `data-machine-plan-start="${MachineBuild.KEY}"`, where: facts.where }),
    };
  }

  /** The repository of the build this block shows, for the model it draws (issue #165, asked by `MachineModels.shownLine`): a saved assembly
   *  shows the file it runs, and the board has read that file's repository off its path; a launch being built shows the quant the operator
   *  picked, which is a file of the library. "" while the block shows no build — no quant picked, one picked for another model, or a runner
   *  whose model is no file of the library — and then the model is named by what all its files say (`ModelSources`), which for a folder of two
   *  authors is «2 sources» and not one of them. */
  shownRepo(line) {
    const cell = this.inspected ? this.drawn?.cells?.get(this.inspected) : null;
    if (cell) return String(cell.repo || "").trim();
    const file = this.picked.quant;
    return file && (line?.files || []).includes(file) ? new LibraryPath(file).hfRepo() : "";
  }

  /** What each step of the path says (launch-path.js LaunchPath.nodeHtml): what stands there or what it waits for, whether it is done, the
   *  next one to take, a place that does not hold the assembly. The next step: the engine, then the quant, then the settings while none is
   *  chosen; once locked, the place while no plan lays it. */
  nodeValues(facts) {
    const line = this.drawn.line;
    const value = (kind) => (this.picked[kind] && this.held[kind] ? MachineBuild.named(this.held[kind], this) : t(MachineBuild.EMPTY[kind]));
    const quant = this.picked.quant ? this.held.quant : null;
    const missing = ["engine", "quant"].find((kind) => !this.picked[kind]);
    const next = !line ? "" : missing || (facts.fixed ? (facts.planned ? "" : "place") : this.picked.params ? "" : "params");
    return {
      model: { words: line ? String(line.name) : t("pathModelNone"), done: !!line },
      engine: this.picked.engine ? this.engineStep({ runner: value("engine"), runnerId: this.runner }, { engineId: this.picked.engine })
        : { words: value("engine"), next: next === "engine" },
      quant: { words: quant ? [MachineBuild.named(quant, this), quant.detail].filter(Boolean).join(" · ") : t(MachineBuild.EMPTY.quant), done: !!quant, next: next === "quant" },
      params: { words: value("params"), done: !!this.picked.params, next: next === "params" },
      place: !facts.fixed ? { words: t("pathPlaceAfterLock"), dim: true }
        : !facts.planned ? { words: t("pathPlaceDrag"), next: next === "place" }
          : facts.uncertainty ? { words: facts.uncertainty }
          : !facts.canStart ? { words: t("pathPlaceTooSmall", { where: facts.where }), bad: true }
            : { words: facts.where || t("machineFitUnknown"), done: true },
      talk: { words: t("pathTalkWhen"), dim: true },
    };
  }

  /** What the path and its stage draw for the assembly being built, read once a drawing (launch-path.js, launch-stage.js): the node shown,
   *  each step's value, the switches, the state line, what a start waits for, what it takes where it is laid. `place` is where the map lays
   *  it (null while it is not locked), `unweighed` whether a share of it in RAM is weighed by nothing here, `gb` the map's figure; `choice`
   *  the map's plan line for it, `on` whether it is chosen on the map; `notes`, `engineRows` and `modelFacts` the model's texts, the engines'
   *  notes and the model's facts as the list reads them. */
  pathView({ choice = "", on = false, canStart = false, where = "", place = null, unweighed = false, gb = undefined, notes = null, engineRows = null,
             modelFacts = [] } = {}) {
    const line = this.drawn.line;
    const estimate = new PlaceEstimate(place, { unweighed, gb });
    const facts = this.draftFacts({ canStart, where, estimate: estimate.words() });
    const switches = this.switches({ canStart, where });
    return { builder: this, line, key: MachineBuild.KEY, open: !!line, shown: line ? this.step : "howto", number: "", tools: "",
             facts, fix: switches.fix, power: switches.power, phase: PathPhase.ofDraft(facts), checks: PowerChecks.ofDraft(facts), estimate,
             nodes: this.nodeValues(facts), choice, on, notes, engineRows, modelFacts };
  }

  /** What the path and its stage draw for a saved assembly (issue #104, stage 2; launch-path.js, launch-cell-stage.js): its node shown (`nodeOf`),
   *  what stands at each step — its model, its engine, its quant, its settings, where it lies, whether it can be talked to — its two switches
   *  (`switches`), its state line read off its power (PathPhase.ofCell), its one number — the record's own, `c…` (issue #110: the hash of its
   *  settings is not said) — and its ⋯. `inspection` is the list's word on it (machine-models.js `inspection`): its cell's facts, its model's
   *  line, what the map says of it; `choice` its plan's line, `place` where a plan lays it, `on` whether it is chosen on the map. */
  cellView({ inspection, choice = "", on = false, canStart = false, where = "", place = null, unweighed = false, gb = undefined, notes = null,
             engineRows = null, modelFacts = [] } = {}) {
    const { id, server } = inspection;
    const cell = inspection.cell || {};
    const details = cell.details || null;
    const switches = this.switches({ canStart, inspection, where });
    const planned = !!this.plan?.on && this.plan.cellId === id;
    const running = MachineMap.phase(server) === "running";
    const held = MachineMap.groupOf(MachineMap.phase(server)) === "holds";
    const talkable = !!details?.talkable;
    const trial = talkable && OwnLine.of(server)?.trial;
    // One of a switched-on on-demand group is written to while it stands: the caravan puts it on its card for the message (issue #746).
    const member = !!CELL_CHAT.talk(id), writes = member && !running && !!details?.chat;
    const unsaid = t("pathCellUnsaid");
    const facts = inspection.facts || {};
    // The parts of its model (issue #504): the files its engine reads with the parts the controller names in them, asked of the controller by
    // its saved config on this machine while its Place node is shown — an administrator's question, so a viewer sees the files alone. A plan
    // laid for a part of it (MachinePlan `part`) marks that part's row, and its line says what it changes in the start line.
    const config = server?.slotConfig || {};
    const asks = this.admin?.() && this.nodeOf(id) === "place";
    const partPlan = asks ? this.partAsk.of(id, config, this.host, () => this.redraw()) : PartPlanAsk.UNASKED;
    const partRows = PartRows.of(facts.parts ?? null, partPlan.parts);
    this.partsDrawn = { cellId: String(id), rows: partRows || [] };
    const partMove = planned && this.plan.part ? this.plan.part : null;
    const partLine = partMove ? this.partLine.of(this.keptBuild(server, inspection.title || id), server?.engineId, this.plan.fields, () => this.redraw()) : null;
    return {
      builder: this, line: inspection.line, key: id, title: inspection.title, open: true, shown: this.nodeOf(id),
      number: t("machineCellIdWord", { id }), numberTip: t("machineCellIdTip"), tools: details ? details.moreHtml() : "",
      fix: switches.fix, power: switches.power,
      // A stopped one says since when (issue #158): the list's word on it, by the one rule its row says it by (MachineMap.lastStopOf).
      phase: PathPhase.ofCell({ power: switches.power, planned, reason: cell.reason || "", where, since: facts.lastStop ? facts.lastStop.since() : "" }),
      nodes: {
        model: { words: String(inspection.name || "") || unsaid, done: !!inspection.name },
        engine: this.engineStep(cell, server),
        // A file the library lacks (issue #149) is said beside its quant while the assembly holds nothing, with the ✕ of a step that does not
        // hold; one that did not load last time (issue #155), dim, for a start of it may still be tried.
        quant: facts.lack && !held ? { words: [String(facts.quant || "") || unsaid, facts.lackShort].join(" · "), ...(LibraryLack.refuses(facts.lack) ? { bad: true } : { dim: true }) }
          : { words: String(facts.quant || "") || unsaid, done: !!facts.quant },
        params: { words: String(facts.sets || ""), done: true },   // nothing to name is no words: a saved assembly has its set (#737)
        place: planned && !canStart ? { words: t("pathPlaceTooSmall", { where }), bad: true }
          : planned ? { words: `→ ${where}`, next: true } : { words: String(facts.verdict || "") || unsaid, done: held },
        talk: { words: t(!talkable ? "pathTalkNone" : writes ? "pathTalkWrite" : !running ? "pathTalkWhen" : trial ? "pathTryChat" : "pathTalkNow"), done: talkable && running && !trial, dim: !(talkable && running) && !writes },
      },
      details, startHtml: this.startWords(id), facts, choice, on, running, member, writes, releasable: this.releasable(inspection), notes, engineRows, modelFacts,
      config, partPlan, partRows, partMove, partLine,
      // The window its model is set to, as the card and the tile say it (topology-nodes.js ctxFacts, card-rows.js CellContext): the summary
      // line of the Summary & talk node reads it (issue #264), never a second rule. Null for a cell whose window is no token count (a speech cell).
      ctx: cell.ctx || null,
      // What it takes where a plan lays it; one it holds and no plan moves says what it holds on the map's line instead.
      estimate: new PlaceEstimate(planned || !held ? place : null, { unweighed, gb }),
    };
  }

  /** What a build runs on, one answer for the path and for the stage (engine-step.js, issue #748). */
  engineStep(cell, server) { return new EngineStep(this).of(cell, server); }

  /** The owner's note of an engine written where it is read, on that step (EngineStep.writeNote). */
  writeEngineNote(runner, note, put) { return new EngineStep(this).writeNote(runner, note, put); }

  /** Both readers can await the same catalog, and the step of the IDs their marks (#748). Keep the train mounted under the pointer (#694). */
  catalogChanged = () => this.inspected && this.train ? this.patch() : this.redraw();

  aliasesRead() {
    const reader = AliasCatalogReader.PAGE;
    if (!reader.data && this.bound && !this.idsAsked) this.idsAsked = reader.read().then(this.catalogChanged, this.catalogChanged);
    return reader;
  }

  /** The same PlannedBuild as Start. Wait for the catalog to decide how the engine starts. */
  keptBuild(server, cell) {
    const reader = this.aliasesRead();
    if (!reader.data && reader.asking) return null;
    let catalog = null;
    try { catalog = reader.data ? new AliasCatalog(reader.data) : null; } catch { catalog = null; }
    const runner = cellRunnerId(server?.slotConfig);
    return PlannedBuild.of({ server, row: this.row(runner) || { id: runner }, catalog, cell: String(cell || "") });
  }

  /** Another path drawn than the room shows: the room drawn now starts at its top. The page keeps the room where it was across a drawing
   *  (machine-head.js MachinePanes, machine-models.js `patchBuild`), which is right for the same path and wrong for another one — on the live
   *  page a new draft's first step stood hidden above a room left scrolled to its end by the draft before it (the owner's note 2636 on issue
   *  #104) — so the old room is put at its top before the page reads where it stood, as `leave` does for the stage. */
  leaveRoom(doc = this.doc) {
    if (!this.revealed.path || this.revealed.path === this.pathKey()) return;
    const nodes = doc?.querySelector?.("[data-build-nodes]");
    if (nodes) nodes.scrollTop = 0;
  }

  /** Another node shown than the last drawing showed: the stage drawn now starts at its top. The page keeps a scrolled stage where it was
   *  across a drawing (machine-head.js MachinePanes), which is right for the same node and wrong for another one, so the old stage is put at
   *  its top before the page reads where it stood — the drawing is made before the page is written. */
  leave(node) {
    if (this.shown !== node) {
      const stage = LaunchStage.scroller(this.doc?.querySelector?.("[data-build-stage]"));
      if (stage) stage.scrollTop = 0;
    }
    this.shown = node;
  }

  /** The block for the model picked (`line`) on machine `host` (issue #104, the owner's form 2 «Путь сбоку»): the path at its left — the
   *  state line, the nodes, the two switches among them, the foot — and the stage at its right, as high in every state, with the node shown.
   *  With no model picked the path's steps are shut and the stage says how a launch is made (issue #86). `cells` is what the board's builder
   *  said of each cell; the rest is `pathView`'s. Drawn three parts apart — the block's own tag, the path, the stage — so the live patch
   *  writes again only the part that changed (machine-models.js `patchBuild`): a stage holding the settings panel or a scrolled grid is not
   *  written under the operator for a word of the path. A saved assembly shown is drawn the same way, with its own path and stage
   *  (`cellView`, launch-cell-stage.js): its shell carries its live figures (`data-cell-details-live`), which the board's tick writes in place. */
  html(line, host, { cells = new Map(), choice = "", on = false, runners = null, canStart = false, inspection = null, where = "", place = null,
                     unweighed = false, gb = undefined, notes = null, engineRows = null, modelFacts = [], gpus = [], rows = [], copies = [] } = {}) {
    // Drawn only where the board's builder told the engines: a builder that knew none would say that no engine runs the model.
    if (!runners) return "";
    // Asked of the page as it stands, before this drawing takes its place: which bar of the quant step stays where it is (quant-place.js).
    QUANT_PLACE.hold();
    // The inspection is kept as drawn, so a press on the cell's lock acts on the cell the drawing showed (`releaseInspected`).
    this.drawn = { line: line || null, cells, runners, inspection: inspection || null, gpus, rows, copies };
    // A model that is not picked any more, or no model, takes what was picked for it away.
    this.follow(line, host);
    this.restore();
    const title = escapeHtml(t("machineBuildTitle"));
    const said = { choice, on, canStart, where, place, unweighed, gb, notes, engineRows: EngineNote.rows(engineRows, this.engineCatalog), modelFacts };
    const view = inspection ? this.cellView({ inspection, ...said }) : this.pathView(said);
    this.drawn.estimate = view.estimate;
    this.leave(inspection ? `${inspection.id}:${view.shown}` : view.shown);
    this.leaveRoom();
    const shell = inspection
      ? `<section class="machine-build is-path is-cell" aria-label="${escapeHtml(inspection.title || inspection.id)}" data-t="machine-build"`
        + ` data-t-id="${escapeHtml(inspection.id)}" data-t-state="cell" data-cell-details-live data-cell-id="${escapeHtml(inspection.id)}"`
        // What its nodes hold, said to the page's listeners before the node is drawn: settings edited here (cell-settings.js fills its form
        // when the Settings node is pressed) and a server log of its own (cell-log.js reads it when the Power node is pressed).
        + `${view.details?.footSlot ? " data-cell-edits" : ""}${view.details?.logTail ? " data-cell-log" : ""}>`
      : `<section class="machine-build is-path${this.assembly.fixed ? " is-fixed" : ""}" aria-label="${title}" data-t="machine-build"`
        + `${line ? ` data-t-id="${escapeHtml(line.name)}"` : ""} data-t-state="${this.state()}">`;
    const stage = `<div class="launch-stage${inspection ? " cw" : ""}" data-build-stage data-t="machine-build-stage" data-t-id="${escapeHtml(view.shown)}" role="region"`
      + ` aria-label="${escapeHtml(t("pathStage"))}">${inspection ? CellStage.html(view) : LaunchStage.html(view)}</div>`;
    this.parts = { shell, path: LaunchPath.html(view), stage };
    this.rendered = `${shell}${this.parts.path}${stage}</section>`;
    return this.rendered;
  }

  // ── the controller's sets ────────────────────────────────────────────────────────────────────────────

  /** Read sets and aliases together. Failure of one still leaves the other available (#651). */
  async readOnce(fresh = false) {
    if (this.read !== "" && !fresh) return;
    this.read = "asking";
    const aliases = (async () => this.aliases(fresh))().catch(() => null);
    try {
      const said = await this.ask(fresh);
      if (!said || !Array.isArray(said.sets) || !said.warnings || typeof said.warnings !== "object" || Array.isArray(said.warnings)) throw new Error("unread launch sets");
      this.engineCatalog = Array.isArray(said.engineCatalog) ? said.engineCatalog : null;
      this.sets = said.sets;
      this.makerNow = said.makerNow || {};
      this.makerSkipped = said.makerSkipped && typeof said.makerSkipped === "object" && !Array.isArray(said.makerSkipped) ? said.makerSkipped : {};
      this.makerEngineId = String(said.makerEngineId || "");
      this.flags = said.flags || {};
      this.fallback = said.fallback || null;
      this.warnings = said?.warnings || {};
      if (this.warnings[this.model]?.[this.runner]) this.engineBlock(this.model, this.runner, true);
      this.unread = Number(said?.unread) || 0;
      this.read = "read";
    } catch {
      this.read = "failed";
    }
    await aliases;
    this.catalogChanged();
  }

  // ── presses and carrying ─────────────────────────────────────────────────────────────────────────────

  /** @param ask () → what the controller keeps (GET /api/launch-sets); @param choose (key) → the assembly to be chosen on the map, by
   *  the builder's key, and @param unchoose (key) → that choice let go again (issue #171); @param redraw () → the page drawn again;
   *  @param plan the map's plan (machine-plan.js); @param models the list's choice (machine-models.js), which an assembly shown and a
   *  released configuration pick their model on; @param caravan (launch) → what the caravan sets at a new start of the launch, @param
   *  favorites () → the stars of /params, and @param aliases (fresh) → the page's reading of the aliases: the card «По умолчанию»
   *  (#651 step 5.4d, `caravanSet`, launch-cards.js DefaultCard) */
  bind(doc, { ask = async () => null, choose = () => {}, unchoose = () => {}, redraw = () => {}, patch = redraw, plan = MACHINE_PLAN, trained = () => null, defaults = () => ({}), notes = () => ({ texts: null, unread: false }), config = async () => null, preview = async () => null, write = async () => null, admin = () => false, models = null, startWords = () => "", caravan = () => null, favorites = () => null, aliases = async () => null, trainNode = null, saved = null } = {}) {
    if (this.bound || !doc?.addEventListener) return;
    this.bound = true;
    Object.assign(this, { doc, ask, choose, unchoose, redraw, patch, plan, defaults, notes, trained, models, preview, startWords, caravan, favorites, aliases });
    this.admin = admin;
    if (trainNode) {
      this.trainNode = trainNode;
      // «Apply» under the map asks for the board and answers to what it brought, whether the page draws it now or later (MachineTrain.held).
      this.train = new MachineTrain({ write, config, saved: async () => { await saved(); this.mountTrain(); } });
    }
    // The quant row reads the hub through the page's own way (issue #263): over a saved build its answer writes the block alone, as the
    // aliases' does. Where the row stands is quant-place.js's, bound once on the document by the page's entry (main.js).
    this.quantRow.redraw = this.catalogChanged;
    this.panel.bind(doc, { config, preview, write, admin });
    doc.addEventListener("click", event => {
      const cell = event.target?.closest?.("[data-machine-pick]");
      // The card in the Place node is the assembly shown, carried onto a lane; a press on it is no row's press that shows or hides one.
      if (!cell || event.target?.closest?.("[data-machine-own], [data-build-stage]") || event.target?.closest?.("[data-train-target]") || cell.dataset.machinePick === MachineBuild.KEY) return;
      this.inspect(this.inspected === cell.dataset.machinePick ? "" : cell.dataset.machinePick);
      Promise.resolve().then(() => this.redraw());
    }, true);
    doc.addEventListener("click", (e) => this.clicked(e));
    // A word typed into the engine IDs' search filters the cards in place (EngineIdGrid.typed): the search keeps its caret.
    doc.addEventListener("input", (e) => this.ids.grid.typed(e.target));
    doc.addEventListener("click", e => {
      if (e.target?.closest?.("a[data-launch-catalog]")) this.rememberReturn();
    });
    // A node the keyboard reaches is in sight in the path's room (`bring`), as the node the stage shows is.
    doc.addEventListener("focusin", (e) => {
      const node = e.target?.closest?.("[data-build-nodes] [data-build-step]");
      if (node) MachineBuild.bring(node.closest("[data-build-nodes]"), node);
    });
    doc.addEventListener("pointerdown", (e) => this.down(e));
    doc.addEventListener("pointermove", (e) => this.moving(e));
    doc.addEventListener("pointerup", (e) => this.up(e));
    doc.addEventListener("pointercancel", () => this.drop());
    globalThis.addEventListener?.("resize", () => this.mounted());
    globalThis.addEventListener?.("pageshow", e => { if (e.persisted) this.readOnce(true); });
  }

  /** A saved assembly shown in the block (its row pressed, a block on a lane, the band's count of cells in error, a link that opens it, a drag
   *  that laid it, a start that made it), on node `node` when one is named, else on the node it showed last; the builder's key, or nothing,
   *  shows the assembly being built again. An assembly shown picks its model on the list (`pickModelOf`, issue #152): every way of showing one
   *  comes through here, so none of them leaves the list framed on another model. `cells` is the board's word on the cells, by cellId: what the
   *  last drawing showed, unless the caller holds a fresher one — a link opens its assembly before the builder's first drawing. */
  inspect(cellId, node = "", cells = this.drawn.cells) {
    const id = cellId === MachineBuild.KEY ? "" : String(cellId || "");
    if (id) { this.everPicked = true; this.pickModelOf(cells?.get?.(id)); }
    if (id && this.plan?.cellId === MachineBuild.KEY && !this.starting()) this.plan.clear();
    this.inspected = id;
    if (this.inspected && LaunchPath.STEPS.includes(node)) this.nodes.set(this.inspected, node);
    this.panel.close();
  }

  /** The model of an assembly shown picked on the list (issue #152, the owner: a press on an assembly among the running «чтобы он выделял модель
   *  внизу именно нужную»): the list's name for the model its cell runs (`listed`), or none when the list has no row for it — the path, the lanes
   *  and the list speak of one model, or of none. The builder follows the pick at once, as a drawing would (`follow`): what was picked for
   *  another model goes, as it goes when another row is pressed, and the drawing after it keeps the assembly shown. A cell the board did not
   *  tell of (one a start has just made, of the model picked), or told of without a word on its model, says nothing of it and moves no pick:
   *  not known is not "no row". While the launch's own start is being made the pick stays as it was asked (`starting`): the cell that start
   *  makes is shown under its own model's pick. A builder with no list (the tests' detached one) picks nothing. */
  pickModelOf(facts) {
    if (typeof facts?.listed !== "string" || !this.models || this.starting()) return;
    const name = facts.listed;
    if (name ? this.models.pick(name) : this.models.drop()) this.follow({ name }, this.host);
  }

  /** The node the stage shows for the saved assembly `cellId`: the one pressed last for it, else the Summary & talk node (issue #264) — a click
   *  on any assembly in the list opens its summary and its conversation, whatever its state. A node named explicitly (a link's `?tab=`, a drag
   *  that laid it on Place) is remembered and kept; the default is only the landing node of an assembly opened without one. */
  nodeOf(cellId) {
    return this.nodes.get(String(cellId)) || "talk";
  }

  /** A press on the builder: the lock locks or releases, «✕ Clear the pick» empties a step, a card goes
   *  to its place or out of it, and a node of the path shows its content in the stage. The click that ends a carry is none of these. */
  clicked(e) {
    if (this.carry?.moved) return undefined;
    if (e.target?.closest?.("[data-build-fix]")) return this.fix();
    if (e.target?.closest?.("[data-build-trust]")) return this.trust.press();
    // The step of the engine IDs (issues #720, #748): a filter, «Show all», a star, the engine's note opened.
    const ids = this.ids.clicked(e.target);
    if (ids !== null) return ids;
    if (this.panel.clicked(e)) return true;
    const x = e.target?.closest?.("[data-build-empty]");
    if (x) return this.starting() ? false : this.empty(x.dataset.buildEmpty);
    // A file that is not here, or not whole, pressed to look at it (issue #268): the step says what it is and where it is fetched. It is a
    // view, not a pick.
    const focus = e.target?.closest?.("[data-quant-focus]");
    if (focus) return this.focusQuant(focus.dataset.quantFocus, focus.dataset.quantName);
    const card = e.target?.closest?.("[data-build-card]");
    if (card) return this.press(card.dataset.buildCard, card.dataset.buildKey);
    const step = e.target?.closest?.("[data-build-step]");
    if (step) return this.show(step.dataset.buildStep);
    return undefined;
  }

  /** Whether the launch's start is being made now: then it stays as it was asked. */
  starting() {
    return !!(this.plan?.busy && this.plan.cellId === MachineBuild.KEY);
  }

  /** Fixing only makes a launch movable. Its power switch still needs an explicit, valid placement plan. Locked, the stage shows the place,
   *  where the assembly is carried onto a lane; released, it stays on the node it showed. While a cell is inspected the switch is that cell's
   *  lock: a stopped one's may be released into an editable draft (issue #49), a running one's stays shut. */
  fix() {
    if (this.starting()) return false;
    if (this.inspected) return this.releaseInspected();
    if (this.assembly.fixed) {
      this.assembly.release();
      if (this.plan?.cellId === MachineBuild.KEY) this.plan.clear();
      // The launch is no longer a fixed assembly on the rack: its choice goes with it (issue #171). `fix` took that choice when it locked
      // the launch; nothing else is asked to notice the lock coming off.
      this.unchoose(MachineBuild.KEY);
    } else {
      if (!this.assembly.fix(this.launch())) return false;
      this.step = "place";
      this.choose(MachineBuild.KEY);
    }
    this.panel.invalidate(); this.redraw();
    return true;
  }

  /** Whether the inspected cell's lock may be released: only a STOPPED ready configuration, and not while an action of its own is being
   *  made. A running cell's configuration is what runs, so its lock stays (issue #49). One rule, read by the drawing (`canFix`) and the press. */
  releasable(inspection) {
    return !!inspection && MachineMap.phase(inspection.server) === "stopped"
      && !(this.plan?.busy && this.plan.cellId === inspection.id);
  }

  /** The inspected stopped cell's lock released (issue #49): its saved assembly goes into the builder as a draft to edit, and the
   *  builder is the normal editable one again. The released state is the draft's own (the assembly not fixed) — one fact in LaunchAssembly,
   *  not a second switch beside it. The cell itself is untouched: its configuration stays saved as it was, and its row re-inspects locked.
   *  The model list picks the cell's model so the builder keeps it across drawings (`follow`). Re-locking fixes the draft; re-inspecting the
   *  row returns to the locked cell. A part the library no longer offers is left for a fresh pick, never invented. */
  releaseInspected() {
    const inspection = this.drawn.inspection;
    if (!inspection || inspection.id !== this.inspected || !this.releasable(inspection)) return false;
    const config = inspection.server.slotConfig || {};
    const host = this.host, engine = cellRunnerId(config);
    this.rememberDraft();
    this.reset();
    this.model = String(inspection.line?.name || inspection.name || "");
    this.host = host;
    this.models?.pick(this.model);
    this.drawn = { ...this.drawn, line: inspection.line || this.drawn.line, inspection: null };
    // The build's own engine ID (issue #720), as its record names it while that ID is of its engine — else its engine's first.
    this.pick("engine", new EngineStep(this).idOf(engine, inspection.server.engineId)?.number || "");
    this.pick("quant", String(config.MODEL_FILE || ""));
    // The cell's own settings card where the settings' step offers it, made a draft; otherwise the settings still go into a draft, never
    // dropped — its fields and its values, as its card holds them (`ownCard`), the card's verdict aside: a build on its fields on an engine
    // ID of values (#651 step 5.4c, R3) is the build released to be edited, and its start is the controller's to decide by its fields.
    if (this.pick("params", `cell:${inspection.id}`)) this.makeDraft();
    else {
      const card = this.ownCard(inspection.server, engine);
      if (Object.keys(card.fields).length) {
        this.picked.params = "draft";
        this.held.params = { kind: "params", key: "draft", source: "draft", ok: true, runner: engine, fields: card.fields, values: card.values,
                             omitted: card.omitted };
      }
    }
    this.step = this.nextStep();
    this.panel.invalidate(); this.redraw();
    return true;
  }

  editable() { return !this.assembly.fixed && !this.starting(); }

  /** A card pressed: put in its place, or taken out of it when it stands there already (its pressed state says so). */
  press(kind, key) {
    if (!this.editable()) return false;
    if (kind === "params" && !this.cards(kind).find((card) => card.key === key)?.ok) { this.panel.showCard(key); return true; }
    return this.picked[kind] === key ? this.empty(kind) : this.put(kind, key);
  }

  /** A card put in its place, pressed or carried there; the stage moves on to the next step. Not while the launch's start is being made: the
   *  cell that start makes is the launch as it was asked. */
  put(kind, key) {
    if (!this.editable() || !this.pick(kind, key)) return false;
    this.step = this.nextStep();
    this.changed();
    if (kind === "params") this.panel.open();
    return true;
  }

  /** A step emptied; the stage shows what may stand there instead. */
  empty(kind) {
    if (!this.editable()) return false;
    this.unpick(kind);
    this.step = kind;
    this.changed();
    return true;
  }

  /** A file the machine lacks, or holds not whole, pressed to look at it (issue #268): the step names it and has the link that opens /hf.
   *  Pressed again it lets the view go. It is a view, not a build pick — viewing it lets any file go from the quant's place, so the step has
   *  one selection, and nothing absent is ever locked or started (`whole` reads a file that is here). */
  focusQuant(key, name) {
    if (!this.editable()) return false;
    const k = String(key || "");
    if (QuantRow.find(this.quantRowView().entries, this.quantView)?.key === k) {
      this.quantView = "";
      this.quantViewName = "";
    } else {
      this.picked.quant = "";
      this.held.quant = null;
      this.quantView = k;
      this.quantViewName = String(name || "");
    }
    this.changed();
    return true;
  }

  /** A node of the path shown in the stage (LaunchPath.STEPS): a step's cards, the model, the place, the power, the talk — of the assembly
   *  being built, or of the saved one shown, whose node is kept for it (`nodes`). */
  show(kind) {
    if (!LaunchPath.STEPS.includes(kind)) return false;
    if (this.inspected) {
      if (this.nodeOf(this.inspected) === kind) return false;
      this.nodes.set(this.inspected, kind);
    } else {
      if (kind === this.step) return false;
      this.step = kind;
    }
    this.panel.close();
    this.redraw();
    return true;
  }

  /** What is picked changed. A plan laid for the launch was laid for another cell, and goes (a plan belongs to its cell, MachinePick). The
   *  launch, whole, is chosen on the map, so its places and where it would lie show at once; not whole, the map has no launch to lay. */
  changed() {
    this.assembly.release();
    this.inspected = "";
    if (this.plan?.cellId === MachineBuild.KEY) this.plan.clear();
    if (this.server()) this.choose(MachineBuild.KEY);
    this.redraw();
  }

  /** The page drawn by the board (topology-render.js), or the window resized: the settings panel in its room of the stage, the node shown in
   *  sight in the path, and the conversation of this moment over the words of the drawing (cell-chat-page.js). */
  mounted(doc = this.doc) {
    this.mountTrain(doc);
    this.panel.mounted(doc);
    this.reveal(doc);
    QUANT_PLACE.mounted(doc);
    CELL_CHAT.page.mounted(doc);
  }

  /** Whose path the block shows: a saved assembly's, by its record, or the draft's, by its round — a new round begins whenever the places are
   *  emptied: another model picked, a start made, a lock released (`reset`). Two paths are two lists of nodes, each read from its top. */
  pathKey() {
    return this.inspected ? `cell:${this.inspected}` : `draft:${this.round}`;
  }

  /** The node the stage shows and what waits for the operator — the switch the state line asks to turn (`data-build-waits`, PathPhase
   *  `waits`), else the next step to take — in sight in the path's own scroll (`data-build-nodes`, launch-path.js; the block is low and its
   *  nodes scroll under the state line), the list read top-down (the owner, 2026-11-15, note 2636 on issue #104: «список — давай сверху вниз
   *  делать»): another path stands at its top (`leaveRoom`), and the room moves only for what is out of sight (`sight`). What waits comes
   *  into sight so far as the node shown stays in sight there; the node shown comes into sight in any case — so a node pressed is never
   *  scrolled away for what waits, and what waits stands beside it when the room holds both. Issue #133: on «Ready» the stage still showed
   *  the place, and the «Power» switch the line asked for stood under the room's edge — nothing that waited had a say while a node was shown.
   *  The key is whose path it is, not the step's name alone: a new draft's first step had the name of the last draft's and was taken for the
   *  node already brought there. The same node and the same wait of the same path leave the room where the operator scrolled it, drawing
   *  after drawing. Only the room scrolls, never the page, and once a drawing. True when the room scrolled. */
  reveal(doc = this.doc) {
    const nodes = doc?.querySelector?.("[data-build-nodes]");
    if (!nodes) {
      this.revealed = MachineBuild.UNREVEALED;
      return false;
    }
    const node = nodes.querySelector?.('[data-build-step][aria-pressed="true"]') || null;
    const waits = nodes.querySelector?.("[data-build-waits]") || nodes.querySelector?.(".is-next[data-build-step]") || null;
    const shown = { path: this.pathKey(), step: node?.dataset?.buildStep || "", waits: waits?.dataset?.buildWaits || waits?.dataset?.buildStep || "" };
    const another = shown.path !== this.revealed.path || shown.step !== this.revealed.step || shown.waits !== this.revealed.waits;
    this.revealed = shown;
    const room = nodes.getBoundingClientRect?.();
    if (!another || !room) return false;
    // The power's node is the button at the end of its switch's row: the row is what is brought into sight, whole.
    const boxOf = (one) => (one ? (one.closest?.(".launch-path-switch") || one).getBoundingClientRect?.() || null : null);
    const [shownBox, waitsBox] = [boxOf(node), boxOf(waits)];
    const now = nodes.scrollTop;
    // A box as it would stand with the room scrolled to `top`.
    const at = (box, top) => ({ top: box.top - (top - now), bottom: box.bottom - (top - now) });
    let top = now;
    if (waitsBox) {
      const there = MachineBuild.sight(room, waitsBox, now);
      if (!shownBox || MachineBuild.sight(room, at(shownBox, there), there) === there) top = there;
    }
    if (shownBox) top = MachineBuild.sight(room, at(shownBox, top), top);
    return MachineBuild.scroll(nodes, top);
  }

  /** Where a room scrolled to `top` stands to hold `box` in sight (`room` and `box` are rects in the viewport), read top-down: where it is
   *  when the box is in sight; else as low as it holds the box, so as many of the nodes before it as fit stay above it (the room at its top
   *  when the box fits there), never with the nodes before it scrolled away above it. A rule of numbers alone: `bring` and `reveal` scroll
   *  by it. */
  static sight(room, box, top) {
    if (box.top >= room.top && box.bottom <= room.bottom) return top;
    // A point of the viewport is this far down the room's content.
    const at = top - room.top;
    return Math.max(0, Math.min(box.top + at, box.bottom + at - (room.bottom - room.top)));
  }

  /** The room `nodes` scrolled to `top`, unless it stands there already. True when it scrolled. */
  static scroll(nodes, top) {
    if (Math.abs(top - nodes.scrollTop) < 1) return false;
    nodes.scrollTop = top;
    return true;
  }

  /** `node` in sight within the scroll of `nodes` (`sight`) — the room alone, so the page does not move. True when the room scrolled. */
  static bring(nodes, node) {
    const room = nodes?.getBoundingClientRect?.();
    const box = node?.getBoundingClientRect?.();
    if (!room || !box) return false;
    return MachineBuild.scroll(nodes, MachineBuild.sight(room, box, nodes.scrollTop));
  }

  // ── a card carried ───────────────────────────────────────────────────────────────────────────────────

  /** A card in hand: the board does not draw the page anew under it (topology-render.js). */
  get busy() {
    return !!this.carry?.mode;
  }

  /** A card pressed in the stage: what the press does is decided by its first move past the slop (`gesture`). */
  down(e) {
    if (e.button) return;
    const card = e.target?.closest?.("[data-build-card]");
    if (e.target?.closest?.("[data-launch-more]")) return;
    if (!card || card.getAttribute?.("aria-disabled") === "true") return;
    this.carry = { kind: card.dataset.buildCard, key: card.dataset.buildKey, x: e.clientX, y: e.clientY, moved: false, mode: "",
                   mouse: !e.pointerType || e.pointerType === "mouse", card, ghost: null, over: false };
  }

  moving(e) {
    const carry = this.carry;
    if (!carry || carry.done) return undefined;
    if (!e.buttons) return this.drop();
    if (!carry.mode) {
      if (Math.abs(e.clientX - carry.x) + Math.abs(e.clientY - carry.y) < MachineBuild.SLOP) return undefined;
      // A mouse carries the card onto the path, or an engine between its groups; a finger's swipe is the stage's own scroll.
      carry.mode = MachineBuild.gesture(carry.mouse);
      if (!carry.mode) {
        this.carry = null;
        return undefined;
      }
      carry.moved = true;
      this.lift(carry);
    }
    e.preventDefault?.();
    this.carryTo(carry, e.clientX, e.clientY);
    return undefined;
  }

  /** The card taken into the hand: its copy goes under the pointer, the card itself steps back, the path lights and its step for this card
   *  in it (launch-path.css, `data-carrying`). */
  lift(carry) {
    const panel = this.doc.querySelector?.("[data-t=\"machine-build\"]");
    panel?.classList?.add?.("is-carrying");
    if (panel) panel.dataset.carrying = carry.kind;
    const box = carry.card?.getBoundingClientRect?.();
    // The copy keeps the place the card was taken by, under the pointer.
    carry.grab = box ? { x: carry.x - box.left, y: carry.y - box.top } : { x: 0, y: 0 };
    const ghost = carry.card?.cloneNode?.(true);
    if (ghost) {
      ghost.removeAttribute?.("data-t");
      ghost.setAttribute?.("aria-hidden", "true");
      ghost.classList?.add?.("machine-build-ghost");
      if (box && ghost.style) ghost.style.width = `${Math.round(box.width)}px`;
      // A bar of the quant step is as high as its row makes it, and its copy lies outside that row.
      if (box && ghost.style && carry.kind === "quant") ghost.style.height = `${Math.round(box.height)}px`;
      this.doc.body?.appendChild?.(ghost);
      carry.ghost = ghost;
    }
    carry.card?.classList?.add?.("is-lifted");
  }

  /** The card's copy where the pointer is, and the path lit while the pointer is over it: let go there, the card goes to its own step. */
  carryTo(carry, x, y) {
    if (carry.ghost?.style) carry.ghost.style.transform = `translate(${Math.round(x - carry.grab.x)}px, ${Math.round(y - carry.grab.y)}px)`;
    carry.over = !!this.doc.elementFromPoint?.(x, y)?.closest?.("[data-build-rail]");
    this.doc.querySelector?.("[data-build-rail]")?.classList?.toggle?.("is-over", carry.over);
  }

  /** A card let go over the path goes to its own step there; anywhere else nothing happens. The engines' groups a card was carried
   *  between are gone (issue #720): the marks order the engine IDs. */
  up(e) {
    const carry = this.carry;
    if (!carry || carry.done) return;
    if (!carry.moved) {
      this.carry = null;
      return;
    }
    if (carry.mode === "carry") this.carryTo(carry, e.clientX, e.clientY);
    const put = carry.mode === "carry" && carry.over && this.picked[carry.kind] !== carry.key;
    this.drop();
    if (put) this.put(carry.kind, carry.key);
    // The click that ends a carry is no press on the card.
    this.carry = { moved: true, done: true };
    globalThis.setTimeout?.(() => { this.carry = null; }, 0);
  }

  /** The hand emptied: the copy gone, the card and the path as they were. A carry the browser took over (a finger's scroll) or a button let
   *  go out of the window ends here, and no click follows it. */
  drop() {
    const carry = this.carry;
    carry?.ghost?.remove?.();
    carry?.card?.classList?.remove?.("is-lifted");
    const panel = this.doc?.querySelector?.("[data-t=\"machine-build\"]");
    panel?.classList?.remove?.("is-carrying");
    if (panel) delete panel.dataset.carrying;
    this.doc?.querySelector?.("[data-build-rail]")?.classList?.remove?.("is-over");
    this.carry = null;
  }

  /** After the launch's Start made its cell (machine-plan.js MachinePlanStart, `made`): it is a cell now, with a row and a name of its own,
   *  whatever its start does next, and the places are empty again for the next launch — a second Start of this one would make a second cell. */
  made() {
    const { model, host } = this;
    this.reset();
    Object.assign(this, { model, host });
  }
}

export const MACHINE_BUILD = new MachineBuild();
