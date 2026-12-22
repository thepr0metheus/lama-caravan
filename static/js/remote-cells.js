import { CaravanIcon } from "./caravan-icons.js";
import { NewCellDefaults } from "./cell-defaults.js";
// Remote cell lifecycle: reserve/start/stop, tr- edit form, remote backups.
import { CARD_FOLD } from "./card-fold.js";
import { CellFields } from "./cell-plan.js";
import { CellStop } from "./cell-stop.js";
import { dirtyOptionalToggles, optionalToggleFields } from "./constants.js";
import { appConfirm, appConfirmTyped, appPrompt } from "./dialogs.js";
import { refreshFavoritesPanel } from "./favorites.js";
import { KvCache } from "./kv-cache.js";
import { AliasRoles } from "./alias-roles.js";
import { AliasCatalog } from "./alias-catalog.js";
import { AliasCatalogReader, BuildAliasValues } from "./build-values.js";
import {
  badge,
  FormSpeculation,
  hoistExtraArgs,
  maybeAutofillModelHelpersPfx,
  modelWindowFor,
  readConfigForm,
  renderChatTemplateHint,
  renderFields,
  renderModelInsight,
  renderModelSelects,
  syncCompanionMuting,
  syncConfigTabs,
  syncToggleLabel,
} from "./form.js";
import { errorWords, t } from "./i18n.js";
import { saveRouters } from "./routers.js";
import {
  applyConfigToForm,
  chooseRunner,
  effectiveRunnerId,
  renderCellPreviews,
  runnerContextField,
  runnerChoiceWrites,
  runnerRegistry,
  SavedCommand,
  usesLlamaConfig,
  setEditCurrentCommand,
  suggestedSnapshotName,
  wireCellKindToggle,
} from "./llama-edit.js";
import { MachinePlanStart } from "./machine-plan.js";
import { PeakMark } from "./peak-mark.js";
import { machineGpuLabel, mountPlacementMap, refreshComputeTarget } from "./memory.js";
import { startMonitor, TOPOLOGY_PACE } from "./polling.js";
import { setTopology, state, topology, ui } from "./state.js";
import { topologyAssignmentsByAgent } from "./topology-activity.js";
import {
  engineSizeText, hostAgeText, hostPowerTextKey, isControllerMachine, machineAt, openNodeServerDetail,
} from "./topology-nodes.js";
import { markTopologyRenderPending, refreshTopology, renderTopology, topologyInteractionActive } from "./topology-render.js";
import { $, api, escapeHtml, toast } from "./utils.js";
import { TalkCell, TalkWindow } from "./voice-talk.js";
import { cellRunnerId } from "./model-jobs.js";
import { LiveCell, LiveWindow } from "./voice-live.js";
import { PackageFields } from "./package-fields.js";
import { SettingsRun } from "./settings-run.js";

// The machine a scout reports, by its id: GPUs, CPU, address, liveness. Its
// own record (topology.hosts) — not the client that may share the id, which
// is the operator's and carries agents, no hardware (docs/scout-split.md).
// null when no scout reported for the id: an absence, not an empty machine.
export function topologyHost(hostId) {
  return (topology?.hosts || []).find((h) => h.id === hostId) || null;
}

// The board's row of cell `cellId` (topology.nodes[].servers — what the machines' cards draw), found by the cell's id alone:
// it is unique across the fleet. null for an id no machine's row names.
export function boardCell(cellId) {
  const id = String(cellId || "");
  if (!id) return null;
  for (const node of topology?.nodes || []) {
    const row = (node.servers || []).find((s) => String(s.cellId || "") === id);
    if (row) return row;
  }
  return null;
}

// ── Remote llama-server start tracking ───────────────────────────────────────
// A remote model can take a while to download + load into VRAM: while a scout reports a start under way, the board polls the
// topology until it ends (startRemoteStartWatch). The board's own optimistic "starting" record went on 2026-11-08: the cell form's
// Apply only saves (a new cell too), and a start is the cell's own ▶ (cellServiceAction), its state the cell's (_pendingCellActions).
export const _stoppingHosts = new Set(); // hostIds currently in the process of stopping
// A cell is keyed by its id (cellId) alone, unique across the fleet: it holds a port only while it runs, the one its scout
// leased for that run, so no port keys anything here.
export const _deletingSlots = new Set(); // cellIds currently being deleted
// hostId -> { startedAt }: a machine making a cell. Keyed by the machine: the cell has no id until the controller answers.
export const _reservingCells = new Map();
export const _newReservedCells = new Set(); // cellIds that should flash after creation
export const _stoppingCells = new Set();   // cellIds currently being stopped
// Any in-flight cell action (cellId -> "start"|"stop"|...): renders as a
// busy card and is part of the structure fingerprint, so poll renders can't
// skip the transition. Cleared in cellServiceAction's finally.
export const _pendingCellActions = new Map();

/**
 * A cell's button as the board draws it (topology-nodes.js, cell-window.js): the cell it acts on, by `data-cell-id` — the
 * board's one address of a cell — and the name the board shows for it (`data-node-cell-model`), which a question about the
 * cell says. A cell the board gives no name is named by its id: it has a port only while it runs, and no question names one.
 */
export class CellButton {
  constructor(el) {
    this.el = el;
  }

  /** The selector of the button that does `attr` (a data attribute's name) to cell `cellId`. */
  static selector(attr, cellId) {
    const id = String(cellId);
    const quoted = globalThis.CSS?.escape ? globalThis.CSS.escape(id) : id.replace(/["\\]/g, "\\$&");
    return `[${attr}][data-cell-id="${quoted}"]`;
  }

  get cellId() {
    return String(this.el?.dataset?.cellId || "");
  }

  /** The board's name for the cell, "" where it shows none. */
  get name() {
    return String(this.el?.dataset?.nodeCellModel || "");
  }

  /** What a question names the cell by: the board's name, else its id. */
  get shown() {
    return this.name || this.cellId;
  }

  /** What the start has to know before its question (`data-node-cell-warn`): the error the last load of its file met with its engine on
   *  its machine (issue #155, library-lack.js LibraryLack.asked); "" for none. */
  get warning() {
    return String(this.el?.dataset?.nodeCellWarn || "");
  }

  /** The question a start asks, once: what its file's last load met first, where it failed (`warning`), then the start itself.
   *  `loadsModel`: the cell starts by loading its model (llama.cpp's, an engine's), not by running a command — for a command cell the shown
   *  name is its command line, so the model's words would promise a load that is not. */
  startQuestion(loadsModel) {
    const asked = !loadsModel ? t("dlgStartCommand", { cell: this.shown })
      : this.name ? t("dlgStartModel", { model: this.name }) : t("dlgStartCell", { cell: this.cellId });
    return this.warning ? `${this.warning} ${asked}` : asked;
  }

  stopQuestion() {
    return this.name ? t("dlgStopModel", { model: this.name }) : t("dlgStopCell", { cell: this.cellId });
  }

  deleteQuestion() {
    return t("dlgDeleteCell", { cell: this.shown });
  }
}

/**
 * A stop asked of a cell holds the board's word that the cell is stopping (`_stoppingCells`, `_pendingCellActions`) until the topology
 * says it let go of its memory — stopped, failed, a reserved place, or gone from the board (machine-plan.js MachinePlanStart.letGo) — and
 * its machine's readings say that memory is free (issue #124, cell-stop.js CellStop: "stopped" came ~4 s before the card let go of 31 GB),
 * or that another run began in it (`began`, issue #652) — not a fixed beat after the controller answered. That beat was 1.2 s: the topology
 * still said "running" for ~7 s, and every switch of the cell flipped back on before it went off (issue #87). The topology is read anew
 * every TICK_MS while it waits (the plan's own beat), and the hold lets go after WAIT_MS whatever the topology says: a stop the scout never
 * reports must not keep the cell "stopping" for good. What each cell held when its stop was asked is kept (`stops`) for the machine's page,
 * which draws the machine as the stops leave it (`over`); each record leaves on every way out — done, timed out, refused, failed. All it
 * touches is handed in, so a test drives it without a page or a clock.
 */
export class CellStopHold {
  /** @param refresh () → the topology read anew; @param phaseOf (cellId) → the cell's phase as the board holds it, "" for a cell it does
   *  not hold; @param nodeOf (cellId) → the machine the board holds the cell on, null for none; @param pause (ms) → a wait; @param now () → ms */
  constructor({ refresh, phaseOf, nodeOf = () => null, pause = (ms) => new Promise((resolve) => { setTimeout(resolve, ms); }), now = () => Date.now() } = {}) {
    Object.assign(this, { refresh, phaseOf, nodeOf, pause, now });
    this.stops = new Map();
  }

  /** A stop about to be asked of `cellId`: what the cell holds is taken now, before its process goes and its figures with it. */
  begin(cellId) {
    const id = String(cellId);
    this.stops.set(id, CellStop.taken(this.nodeOf(id), id));
  }

  /** A stop that was refused, or never reached its machine: nothing stops, nothing is held. */
  end(cellId) {
    this.stops.delete(String(cellId));
  }

  /** Until the topology says the cell let go and its machine's readings say its memory is free, or that it runs again; or the time is up. True
   *  when they said so; false when the time ran out. A stop asked without `begin` is taken at the first reading. */
  async until(cellId) {
    const id = String(cellId);
    const end = this.now() + MachinePlanStart.WAIT_MS;
    try {
      for (;;) {
        try { await this.refresh(); } catch { /* a reading that failed says nothing of the cell: the next one is asked */ }
        const node = this.nodeOf(id);
        const gone = MachinePlanStart.letGo(this.phaseOf(id));
        const stop = (this.stops.get(id) || CellStop.taken(node, id)).moved(node, { gone });
        this.stops.set(id, stop);
        if (gone ? stop.freed(node, { gone }) : stop.began(node)) return true;
        if (this.now() >= end) return false;
        await this.pause(MachinePlanStart.TICK_MS);
      }
    } finally {
      this.stops.delete(id);
    }
  }

  /** Machine `node` as the stops under way leave it (CellStop.over): what the machine's page reads. */
  over(node, how = {}) {
    return CellStop.over(node, this.stops, how);
  }
}

// The phase of cell `cellId` as the board holds it — its row on its machine's card, read as the card reads it — or "" for a cell no
// machine's row names any more.
function boardPhase(cellId) {
  const row = boardCell(cellId);
  return row ? String(row.phase || row.status?.phase || "stopped") : "";
}

// The machine whose row names cell `cellId` on the board, null for a cell no machine names.
function boardNode(cellId) {
  const id = String(cellId || "");
  return (id && (topology?.nodes || []).find((node) => (node.servers || []).some((s) => String(s.cellId || "") === id))) || null;
}

export const CELL_STOP_HOLD = new CellStopHold({ refresh: () => refreshTopology(), phaseOf: boardPhase, nodeOf: boardNode });

// 0 ms feedback without waiting for a render: disable the card's action row
// and put a spinner on the clicked button. The next full render recreates the
// buttons from _pendingCellActions, so the state carries over. Only a card's
// own action button (`.node-action-btn`): a switch that carries the same
// attributes — a cell's folded line, the machine page's power switch — draws
// its own "stopping" from the same word, and a spinner written into it wiped
// its lever until the next drawing (issue #87).
function _patchCellButtonsBusy(cellId, actionName) {
  const attr = actionName === "stop" ? "data-node-cell-stop"
    : actionName === "start" ? "data-node-cell-launch" : "data-node-cell-boot";
  const btn = document.querySelector(`.node-action-btn${CellButton.selector(attr, cellId)}`);
  if (!btn) return;
  const row = btn.parentElement;
  row?.querySelectorAll("button").forEach((b) => { b.disabled = true; b.classList.add("muted"); b.classList.remove("ok", "warn", "del"); });
  const lbl = btn.querySelector(".nab-lbl");
  btn.innerHTML = `<span class="topology-spinner stopping-spinner" aria-hidden="true"></span>` + (lbl ? lbl.outerHTML : "");
}
export let _remoteStartWatchTimer = null;

// True while a scout reports a cell coming up: resolving, downloading or loading. The cells are read on their machines, where
// each stands once (issue #85: `server.llamaServers` carried them all a second time, and is gone).
export function remoteStartupInFlight() {
  const startup = ["resolving", "downloading", "loading"];
  return (topology?.nodes || []).flatMap((n) => n.servers || [])
    .some((s) => startup.includes(s.phase));
}

export function startRemoteStartWatch() {
  if (_remoteStartWatchTimer) return;
  _remoteStartWatchTimer = setInterval(() => {
    if (!remoteStartupInFlight()) {
      // Nothing loading anymore — stop polling.
      clearInterval(_remoteStartWatchTimer);
      _remoteStartWatchTimer = null;
      if (topologyInteractionActive()) markTopologyRenderPending();
      else renderTopology();
      return;
    }
    TOPOLOGY_PACE.poll(refreshTopology).catch(() => {}); // the picture's pace (polling.js, #735): one reading at a time, longer waits after failures
  }, 2000);
}

/**
 * The cell editor's form — the one editor of a cell's settings, standing in the Settings tab of its block
 * (cell-settings.js). The tab edits the very inputs the form holds — filled for the cell (`fill`), read (`read`),
 * written as typing (`set`), saved by the tab's Apply (`save`) — so the checks, the placement map and the command
 * previews stay the form's, in one place. One form, one cell at a time: `holds` says whose inputs it has. What is
 * done to the form by other hands — filled for a cell, saved, its editor moved — is heard by `on`.
 *
 * A cell is held under its key: its id (cellId), or `new:<machine>` (`CellForm.newKey`) for a cell not made yet.
 * A cell has no id until its first save: the controller makes it and names it in its answer, and the form holds it
 * by that id from then on (`cellId`), so a second Apply saves the same cell rather than making another.
 */
export class CellForm {
  /** "moved" carries the host the editor came to and the one it left — a tab that lost it redraws its button at once
   *  (cell-settings.js), not at the next drawing of the board. */
  static EVENTS = ["filled", "saved", "moved"];
  /** What the key of a cell not made yet begins with; the machine's id follows. */
  static NEW = "new:";

  constructor() {
    this.listeners = Object.fromEntries(CellForm.EVENTS.map((kind) => [kind, []]));
    // What the form holds, and what it was opened on. Fields of the object, not of the module: two hands fill this one
    // form — the cell's Settings tab (cell-settings.js) and its own Discard — and module state outlives what the form
    // forgets, so one cell's figure could be read as another's. `held.gpus` and `held.cpu` are what the machine's last
    // report said when the form was filled; empty means it said nothing, which is not the same as a machine of no cards.
    this.held = { cellId: "", hostId: "", gpuName: "", gpus: [], cpu: {}, startRefusal: null };
    // `held.startRefusal` is the wait of a build the controller could not restore (`buildAdoptRefused`, with its `version`), as the board's row said it
    // at the filling — null for any other filling. The Settings tab asks it (cell-settings.js), `saveRecovery` returns its condition to the controller.
    // The engine ID the build is kept on (#650 step 4: a build picks an engine ID, not an engine), with the runner it was kept or picked
    // for: the board's row says it at a filling, the Settings tab's picker changes it. "" is no ID said: the controller keeps the build's
    // or gives the engine's first (EngineIds::resolve_for_slot).
    this.engine = { number: "", runner: "" };
    // The build's values by alias ID as the form holds them (#651 step 5, the coordinator's variant 1: the form works only on values): the
    // board's at a filling (`slotValues`), edited by the Settings tab, saved as they are. null is none held — a build whose engine starts
    // from its fields, a build still on its fields until its draft is read (cell-settings.js), a cell not made yet —, and Apply sends none.
    this.values = null;
    // What the form's own advice wrote into those values, by alias ID: a value still equal to it is the form's to write again — the depth
    // of another draft —, any other is the operator's and stays (on a build on fields the field's `data-auto-advice` says the same).
    this.advised = {};
    this.openedOn = null;
    // renderFields and the runner tabs are wired once for the page, not once per cell.
    this.wired = false;
    // The model files the machine keeps on its disk, as its answer named them; empty until it answers.
    this.cachedModels = new Set();
    // A cache purge in flight: Apply is refused while it runs.
    this.purging = false;
    // Where the editor's DOM stands (the id of the element that holds `#cellEditor`). The Settings tab holds it
    // while it shows the fields, and `mount` is the only hand that places it; "" is the absence named — nothing
    // has said where it stands, which is not the same as its hidden home being that place.
    this.host = "";
    // The node itself, held from the first place: a drawing of the lanes can replace the host around it, and a
    // detached node is no longer findable by id while it is one node, moved, never copied (cell-settings.js `mounted`).
    this.node = null;
  }

  /** The key a cell not made yet on machine `hostId` is held under. */
  static newKey(hostId) {
    return `${CellForm.NEW}${hostId}`;
  }

  /** {cellId, hostId} of a key: a new cell's machine, or a kept cell with the machine of its row on the board. A key of no cell
   *  the board shows names no machine (hostId ""): there is nothing to fill the form for. */
  static place(key) {
    const k = String(key ?? "");
    if (k.startsWith(CellForm.NEW)) return { cellId: "", hostId: k.slice(CellForm.NEW.length) };
    return { cellId: k, hostId: String(boardCell(k)?.clientId || "") };
  }

  /** The key of the cell the form holds; "" while it was filled for none. */
  key() {
    if (this.held.cellId) return this.held.cellId;
    return this.held.hostId ? CellForm.newKey(this.held.hostId) : "";
  }

  holds(key) {
    const mine = this.key();
    return !!mine && mine === String(key ?? "");
  }

  /** The engine ID the form saves the build on: the one kept or picked while the form's runner is still the one it was for; "" when no
   *  ID is said — a new build, or a runner changed by another hand —, and then the controller decides. */
  engineId() {
    return this.engine.number && this.engine.runner === this.runner() ? this.engine.number : "";
  }

  /** The build put on engine ID `number` of engine `runner`: the form's runner follows the ID's engine (its fields, its tabs, its
   *  previews), and the next Apply saves the ID. */
  pick(number, runner) {
    const engine = String(runner || "");
    if (!number || !engine) return false;
    if (this.runner() !== engine) chooseRunner("tr-", engine);
    this.engine = { number: String(number), runner: engine };
    this.element()?.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }

  /** The id of the cell the form holds; "" while it holds one not made yet. After the first save of a new cell, the new id. */
  cellId() {
    return this.held.cellId;
  }

  /** The form filled with the cell's saved config — a new cell's with the form's defaults. The filling shows no screen of
   *  its own (issue #195): the editor stands where `mount` places it, in the Settings tab. False for a key of no cell the
   *  board shows: the form is left as it was. */
  fill(key) {
    const { cellId, hostId } = CellForm.place(key);
    if (!hostId) return false;
    const host = topologyHost(hostId) || {};
    fillCellForm(hostId, (host.gpus && host.gpus[0] && host.gpus[0].name) || "", host.gpus || [], cellId);
    return true;
  }

  read() {
    return readConfigForm("tr-");
  }

  /** The values the form holds, a copy; null where it holds none. */
  valuesNow() {
    return this.values ? { ...this.values } : null;
  }

  /** The values the form holds from now on (`next`, by alias ID; null: none), and the form's own listeners told, as an edit of a field
   *  tells them: the previews, the estimate and the Settings tab read the values again. */
  putValues(next) {
    this.values = next && typeof next === "object" && !Array.isArray(next) ? { ...next } : null;
    this.element()?.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }

  /** The engine ID whose aliases the values are for: the one the form saves the build on, else its engine's first — the one the controller
   *  gives a build that says none (AliasCatalog.buildId). "" while the aliases are not read, or the engine has no ID. */
  aliasesId(catalog) {
    return catalog?.buildId(this.engineId(), this.runner()) || "";
  }

  /** The aliases the values the form holds are read by (`rolesOf`), asked where the page has not read them, and the form's listeners told
   *  when the answer comes or does not (`change`, as `putValues` tells them): the estimate, the previews and the Settings tab read the
   *  roles again, or say that the aliases did not come. Nothing is asked for a form that holds no values, or once the aliases are read. */
  readAliases() {
    if (!this.values || AliasCatalogReader.PAGE.data) return false;
    const told = () => { this.element()?.dispatchEvent(new Event("change", { bubbles: true })); };
    AliasCatalogReader.PAGE.read().then(told, told);
    return true;
  }

  /** `config` with the role words of the values the form holds laid over it (AliasRoles.laidOf, the controller's `words_of`): every reader
   *  of a role reads the build the form holds as it reads a saved build on values. `config` as it is where the form holds no values; null
   *  where it holds values and the aliases are not read: no role can be said then. */
  rolesOf(config) {
    if (!this.values) return config;
    const catalog = this.catalog();
    if (!catalog) return null;
    return { ...config, [AliasRoles.KEY]: AliasRoles.laidOf(catalog, this.aliasesId(catalog), this.values) };
  }

  /** The page's one reading of the aliases as a catalog; null while it holds none, or a reading that makes none. */
  catalog() {
    const data = AliasCatalogReader.PAGE.data;
    if (!data) return null;
    try { return new AliasCatalog(data); } catch { return null; }
  }

  /** Where role words `roles` (role ID → word; "" takes the value away) go in the values the form holds, on the build's engine ID: the
   *  one placing of a role's word (BuildAliasValues.placeRoles) — `{ writes, unheld, refused, id }`. Null while the aliases are not read:
   *  no role can be placed. */
  placeRoles(roles, catalog = this.catalog()) {
    return catalog ? new BuildAliasValues(catalog, this.aliasesId(catalog)).placeRoles(roles) : null;
  }

  /** The word the values the form holds give `role`, as every reader of a role reads a build on values (`rolesOf`, AliasRoles): "" where
   *  they give none or no alias holds the role on the build's engine ID; null while the aliases are not read, and for a form that holds no
   *  values — its role is in a field. */
  roleWord(role) {
    const laid = this.values ? this.rolesOf({}) : null;
    return laid ? AliasRoles.of(null, laid).word(role) : null;
  }

  /** Whether an alias holds `role` on the engine ID of the build the form holds; false while the aliases are not read. */
  holdsRole(role) {
    const catalog = this.catalog();
    return !!catalog && !!AliasRoles.holderOf(catalog, this.aliasesId(catalog), role);
  }

  /** A writer's words put into the values the form holds, the form's listeners told once (`putValues`): `roles` where `placeRoles` puts
   *  them, `values` (alias ID → value) as they come — `advised` when the form's own advice wrote them. "" takes a value away. Nothing goes
   *  into a field: the fields a build on values keeps are its way back. `{ unread, unheld, refused, id }`: what was not written, on engine
   *  ID `id`, for the writer to name (`unwrittenWords`). Null where the form holds no values: its writer writes the fields of a build on
   *  fields. `unread` where the aliases are not read: no role can be placed, and nothing is written. */
  write({ roles = {}, values = {}, advised = false } = {}) {
    if (!this.values) return null;
    const placed = this.placeRoles(roles);
    if (!placed) return { unread: true, unheld: [], refused: [] };
    const next = BuildAliasValues.written(BuildAliasValues.written(this.values, placed.writes), values);
    if (advised) Object.assign(this.advised, values);
    this.putValues(next);
    return { unread: false, unheld: placed.unheld, refused: placed.refused, id: placed.id };
  }

  /** What a write into the values (`write`'s answer `said`) left unwritten, in the reader's words, for its writer to say: the aliases being
   *  read or not come (`unread`), the roles no alias holds on the engine ID the write placed them on and the words their holder refuses
   *  (AliasRoles.unwritten). The one saying of the form's writers — the switch of the speculation, the split tile, the compute tiles, the
   *  map of the cards (memory.js PlacementForm). "" where everything was written, or there was no write. */
  unwrittenWords(said) {
    if (said?.unread) return AliasCatalogReader.PAGE.unreadWords();
    return AliasRoles.unwritten(said, said?.id ?? "", t).map((one) => one.words).join(" ");
  }

  /** The config `read` gives after `pick` puts the form on engine `runner`, said before the pick (the build settings' trial asks the save's
   *  basis on it, note 18165): the form's own for its runner, and for another the fields the runner's choice writes over it; null when
   *  that choice writes what the fields cannot say before it (`runnerChoiceWrites`), or no runner is named. */
  readAs(runner) {
    const engine = String(runner || "");
    if (!engine) return null;
    if (engine === this.runner()) return this.read();
    const writes = runnerChoiceWrites("tr-", engine);
    return writes ? readConfigForm("tr-", writes) : null;
  }

  /** Writes `value` into a field as typing would (a box as "1"/"0"), and lets the form's own listeners draw again what reads it
   *  — the placement map, the previews, the optional toggle marked as stated. An empty value is no value (`unstate`): written as an
   *  unticked box it was read back "0", and a set taken from an assembly whose switches the engine decided started with them off
   *  (issue #122). False for a field the form has not. */
  set(field, value) {
    const el = PackageFields.at("tr-")?.input(field) ?? $(`tr-${field}`);
    if (!el) return false;
    if (el.type === "checkbox" && String(value ?? "").trim() === "") return this.unstate(field, el);
    if (el.type === "checkbox") el.checked = String(value) === "1";
    else el.value = String(value ?? "");
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }

  /** The projector's switch is the one optional switch the page holds in its own markup (index.html) rather than draws (form.js renderField), so
   *  its listener is bound here and does what the drawn ones do: a press states the switch (`dirtyOptionalToggles`, else the box ticked again is read
   *  as «» and the command is built --no-mmproj-offload under a ticked box), turns the label, and the muting of the projector's list. `CellForm.set`
   *  reaches it by the same `change`. */
  bindOffload() {
    $("tr-OFFLOAD_MMPROJ")?.addEventListener("change", (e) => {
      if (optionalToggleFields.includes("OFFLOAD_MMPROJ")) dirtyOptionalToggles.add("OFFLOAD_MMPROJ");
      syncToggleLabel(e.target);
      syncCompanionMuting("tr-");
    });
  }

  /** A box written no value (`set`) says nothing of it. An optional toggle is left unstated: unmarked, drawn as the form draws one its
   *  config does not state, read back as "" — the engine decides; the previews are drawn again, and no `change` is sent, which marks a
   *  toggle stated as a press does. Any other box keeps what the form put there: the form states it itself. */
  unstate(field, el) {
    if (!this.unsettable(field)) return true;
    dirtyOptionalToggles.delete(field);
    el.checked = CellFields.toggle(field, {});
    syncToggleLabel(el);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }

  /** Whether `field` can say no value, «not set»: a box the form states itself — a toggle that is not optional — reads "1" or "0"
   *  whatever is written (`unstate` leaves it), so it cannot. False for a field the form has not. */
  unsettable(field) {
    const el = PackageFields.at("tr-")?.input(field) ?? $(`tr-${field}`);
    return !!el && (el.type !== "checkbox" || optionalToggleFields.includes(field));
  }

  /** The box as the form draws it: an optional toggle its config does not state shows the server's default. */
  checked(field) {
    const input = PackageFields.at("tr-")?.input(field);
    return input ? input.value === "1" : !!$(`tr-${field}`)?.checked;
  }

  /** A field the form does not let be typed in now: read-only or switched off (a health path while its check is off). */
  locked(field) {
    const el = PackageFields.at("tr-")?.input(field) ?? $(`tr-${field}`);
    return !!(el && (el.readOnly || el.disabled));
  }

  /** What leaving a field does in the editor: EXTRA_ARGS hands the flags that have fields of their own to those fields. */
  settle(field) {
    return field === "EXTRA_ARGS" ? hoistExtraArgs("tr-") : Promise.resolve();
  }

  /** The field a window is typed into for the form's runner (CTX_SIZE, vLLM's MAX_MODEL_LEN, Strata's STRATA_CONTEXT). */
  windowField() {
    return runnerContextField(effectiveRunnerId("tr-"));
  }

  /** The most the form's model takes (form.js modelWindowFor): what its window field shows as the placeholder; 0 unknown. */
  modelWindow() {
    return modelWindowFor("tr-");
  }

  /** The editor's Apply (the Settings tab's foot). `confirmed`: the question Apply asks was answered by the button that
   *  called it, and is not asked twice. */
  save({ confirmed = false } = {}) {
    return submitRemoteLlamaStart({ confirmed });
  }

  /** The Apply of a build the controller could not restore (#651 step 5.5): the save the Settings tab holds for it, its condition `{ id, hostId,
   *  version }` — the cell, its machine and the version of the wait the filling said — sent whole as `cellId`, so a controller that does not know
   *  the condition refuses the body instead of saving it plainly. A condition that is not the filled build's is refused on the page, in the words of
   *  a build that changed, and nothing is sent. True only where the controller saved. */
  async saveRecovery(condition, { confirmed = false } = {}) {
    const one = (word) => typeof word === "string" && word !== "";
    const mine = !!condition && typeof condition === "object" && one(condition.version) && one(condition.id) && one(condition.hostId)
      && condition.id === this.held.cellId && condition.hostId === this.held.hostId;
    if (!mine) {
      toast(t("buildRecoveryChanged"));
      return false;
    }
    return submitRemoteLlamaStart({ confirmed, recovery: { id: condition.id, hostId: condition.hostId, version: condition.version } });
  }

  /** The map of the cards and RAM drawn from the form in `box` (memory.js); false for a cell that has none. */
  placeMap(box) {
    return mountPlacementMap("tr-", box);
  }

  /** The board was read again (`refreshTopology`): what the editor's aside says of the cell's SAVED command — the «Current command» and the history
   *  of its commands, and the llama.cpp panel «Command (on client)» with the baseline of «New command (on client)» — is drawn from the cell's row
   *  as it stands now (llama-edit.js `SavedCommand.follow`), and not as it stood when a field was last typed in or the form opened. Until #377 only
   *  a typed field drew the first two, and until #388 only the open drew the third: after an Apply they kept the old line until the page was
   *  reloaded. False, and nothing drawn, for a form that holds no kept cell and for a cell the board shows no row of: a row that is not shown is not
   *  a command that was never saved, so the aside keeps what it says. */
  followBoard() {
    if (!formCell("tr-")) return false;
    new SavedCommand("tr-").follow();
    return true;
  }

  /** The form itself, for a listener of its edits. */
  element() {
    return $("llamaRemoteEditForm");
  }

  /** The id of the element that holds the editor's DOM; "" while nothing has placed it. */
  hostId() {
    return this.host;
  }

  /** Places the editor's DOM (`#cellEditor`) in the element of `hostId`, taking it from wherever it stood;
   *  false with nothing moved when there is no editor or no host to hold it.
   *
   *  One node, several hosts, moved rather than copied: copied into two tabs it would be two live editors of
   *  one cell — two sets of `tr-` fields with the same ids, and `wired` wires only the one it met first. A node
   *  moved within the DOM keeps the listeners it was given, so the fields, the runner tabs and the previews
   *  come along. */
  mount(hostId) {
    const node = $("cellEditor") || this.node;
    const host = $(hostId);
    if (!node || !host) return false;
    this.node = node;
    const left = this.host;
    if (node.parentElement !== host) host.appendChild(node);
    this.host = hostId;
    // The host the editor left is empty now and shows its own way to ask for it again; the hearing is immediate,
    // because a tab taking the editor is not followed by a drawing of the board.
    if (left !== hostId) this.emit("moved", hostId, left);
    return true;
  }

  /** The runner this config is written for: whose carriers of the dictionary a meaning layer must read when the form,
   *  not the board, is the authority on what the cell is (cell-settings.js). */
  runner() {
    return effectiveRunnerId("tr-");
  }

  on(kind, fn) {
    this.listeners[kind]?.push(fn);
  }

  /** "filled" carries nothing; "saved" carries the config sent; "moved" the host the editor came to and the one it left. */
  emit(kind, ...args) {
    for (const fn of this.listeners[kind] || []) fn(...args);
  }
}

export const CELL_FORM = new CellForm();

// A cell with a model of an engine, from the "+" on its line under the
// engine's strip (2026-09-26, the operator's choice B): the line says the
// engine and the model already, so nothing is asked. The cell has no port
// until it starts — its scout leases one then. One reserve at a time on a
// machine: a second "+" before the first cell came back would make a second cell.
export async function reserveEngineCell(hostId, kind, model, hooks = {}) {
  const hostKey = String(hostId || "");
  if (!hostKey || !kind || !model || _reservingCells.has(hostKey)) return;
  await postReserve(hostKey, { engine: String(kind), model: String(model) }, hooks);
}

// The "+" on a model's line, as its markup says it (shelfLineHtml in
// topology-nodes.js). `hooks`: the page the line stands on draws and reads itself
// after the answer — the board by default, /engines its own section (machine-engines.js).
export function reserveEngineButton(btn, hooks) {
  const d = btn.dataset;
  return reserveEngineCell(d.engineReserve, d.engineKind, d.engineModel, hooks);
}

// A cell just made or saved pulses on the board for `ms`, so the eye lands where it is. By its id: an answer that names
// no cell has nothing to pulse, and none is made up for it.
function flashCell(cellId, ms, draw = renderTopology) {
  const id = String(cellId || "");
  if (!id) return;
  _newReservedCells.add(id);
  setTimeout(() => {
    _newReservedCells.delete(id);
    if (!topologyInteractionActive()) draw();
  }, ms);
}

// What a reserve sends and shows, once for every way into it: the machine's
// spinner until the new cell is on the board, the new cell's flash, and the
// controller's refusal in its own words. `draw`/`read`: the page's own drawing and
// reading of the picture — the board's by default; /engines hands in its own, for
// it has no board to render (machine-engines.js).
async function postReserve(hostId, plan, { draw = renderTopology, read = refreshTopology } = {}) {
  _reservingCells.set(hostId, { startedAt: Date.now() });
  draw();
  try {
    const result = await api("/api/topology/server-slot/add", {
      method: "POST",
      body: JSON.stringify({ hostId, ...plan }),
    });
    // The new cell, by the id the controller gave it ({ok, slot, cell: {id, hostId, …}}).
    flashCell(result?.cell?.id, 1400, draw);
    // Keep the spinner up until the new cell is actually ON the board —
    // clearing it on the API reply left a dead gap while the heavier
    // /api/topology refetch was still in flight ("the UI hung").
    try {
      await read();
    } catch { /* poll will catch up */ }
    _reservingCells.delete(hostId);
    if (!topologyInteractionActive()) draw();
  } catch (e) {
    _reservingCells.delete(hostId);
    draw();
    toast(String(e));
  }
}

// `force`: start a cell in an engine whose model would not fit into the
// cards' free memory anyway — sent only after the operator said so. The cell
// is named by its id alone: a start leases its port on its scout, which
// answers with it, and nothing here asks for one.
/** @returns whether the cell was asked to do it: false when the action was refused or failed, the reason already said to the operator. */
export async function cellServiceAction(cellId, actionName, { force = false } = {}) {
  const cellKey = String(cellId || "");
  // A button that names no cell is a board drawn wrong: nothing is sent for it, and the operator hears that nothing was done.
  if (!cellKey) {
    toast(t("cellActionFailed"), "warn");
    return false;
  }
  _pendingCellActions.set(cellKey, actionName);
  _patchCellButtonsBusy(cellKey, actionName);
  if (actionName === "stop") {
    // What it holds is taken before the stop is asked: its figures leave the topology before its memory does (issue #124).
    CELL_STOP_HOLD.begin(cellKey);
    _stoppingCells.add(cellKey);
    if (!topologyInteractionActive()) renderTopology();
  }
  try {
    const res = await api("/api/topology/server-cell/action", {
      method: "POST",
      body: JSON.stringify({ cellId: cellKey, action: actionName, ...(force ? { force: true } : {}) }),
      signal: AbortSignal.timeout(60000),
    });
    // A cell in an engine whose model would not fit into the cards' free
    // memory is not started (2026-09-26): asked about with the numbers — "≥"
    // when the need is the model's file alone — and started anyway only when
    // the operator says so.
    if (res?.short) {
      _pendingCellActions.delete(cellKey);
      if (!topologyInteractionActive()) renderTopology();
      const s = res.short;
      const need = `${s.basis === "weights" ? "≥" : "≈"} ${engineSizeText(s.needBytes)}`;
      if (await appConfirm(t("cellEngineShort", { model: s.model, need, free: engineSizeText(s.freeBytes) }),
        { confirmLabel: t("cellStartAnyway"), scene: "start" })) {
        return cellServiceAction(cellKey, actionName, { force: true });
      }
      return false;
    }
    // The request can succeed (HTTP 200) but the agent may reject the action —
    // e.g. a client has a single server slot and another cell is still
    // starting/downloading. Surface that instead of silently doing nothing.
    const refused = !!res && res.ok === false;
    if (refused) {
      const raw = String((res.result && res.result.error) || res.error || t("cellActionFailed"));
      const busy = /already|in progress|already running/i.test(raw);
      toast(busy ? `${raw} — ${t("cellSlotBusyHint")}` : raw, "warn");
    } else PeakMark.warn(res?.peak, actionName, toast);   // a start whose peak may not fit goes all the same, and says so (issue #712)
    if (actionName === "stop") {
      // Refused, nothing stops: the word goes at once. Asked, it stays until the topology says the cell let go and its memory is free
      // (CellStopHold), so the cell's switches go off once and do not flip back on while the scout is still stopping it. Not awaited: the
      // stop is asked now.
      if (refused) CELL_STOP_HOLD.end(cellKey);
      (refused ? Promise.resolve(true) : CELL_STOP_HOLD.until(cellKey)).then(() => {
        _stoppingCells.delete(cellKey);
        if (_pendingCellActions.get(cellKey) === "stop") _pendingCellActions.delete(cellKey);
        if (topologyInteractionActive()) markTopologyRenderPending();
        else renderTopology();
      });
    } else {
      _pendingCellActions.delete(cellKey);
      refreshTopology().catch(() => {});
    }
    return !refused;
  } catch (e) {
    _stoppingCells.delete(cellKey);
    if (actionName === "stop") CELL_STOP_HOLD.end(cellKey);
    _pendingCellActions.delete(cellKey);
    if (!topologyInteractionActive()) renderTopology();
    // A start the controller refuses never reaches the scout (issue #167: the operator pressed ▶ and got the controller's English
    // sentence in a toast): a refusal the answer names by a key the page has words for is said in the reader's language, and everything
    // else — a gateway's page, a 500 with no answer — as it was said, without the "Error:" of the plumbing in front of it.
    toast(errorWords(e), "warn");
    return false;
  }
}

// The operator's context limit for one role of one agent. Both fields travel
// together because on the server they are one state: a missing field means
// "clear", not "leave as is" — so the switch is re-sent with the number here,
// and the number with the switch in setRouteContextPrefer.
export async function editRouteContext(hostId, agentId, role, current, prefer) {
  const answer = await appPrompt(t("dlgRouteContext"), {
    value: current || "",
    confirmLabel: t("topologySave"),
  });
  if (answer === null) return;
  const text = String(answer).trim();
  // A typo is not "clear". The server accepts anything and reads any value it
  // cannot parse as absence, so "8k" or "81 92" SILENTLY dropped the limit
  // while the board reported success: the operator asked for a window and got
  // its removal without hearing of it. Ask to say it plainly — and send nothing.
  const clearing = text === "";
  if (!clearing && !/^[1-9]\d*$/.test(text)) {
    toast(t("routeContextNotANumber"));
    return;
  }
  await saveRouteContext({
    hostId, agentId, role,
    ...(clearing ? {} : { contextLength: text }),
    ...(prefer ? { contextAuto: true } : {}),
  });
}

// The "model if larger" switch of one role. The limit stays what it is: it is
// re-sent because a missing field would clear it (see editRouteContext).
export async function setRouteContextPrefer(hostId, agentId, role, current, prefer) {
  const value = String(current || "").trim();
  await saveRouteContext({
    hostId, agentId, role,
    ...(value ? { contextLength: value } : {}),
    ...(prefer ? { contextAuto: true } : {}),
  });
}

async function saveRouteContext(body) {
  try {
    await api("/api/topology/agent-route/context", { method: "POST", body });
    refreshTopology().catch(() => {});
  } catch (e) { toast(String(e)); }
}

// Rename an agent's block. Via an alias, not by editing the record: the
// scout's report replaces the agent list wholesale, and an edit inside the
// record would only last until the next poll and vanish silently.
export async function renameTopologyAgent(clientId, agentId, current) {
  const answer = await appPrompt(t("dlgRenameAgent"), {
    value: current || "",
    confirmLabel: t("topologySave"),
  });
  if (answer === null) return;
  try {
    await api("/api/topology/client/agent-alias", {
      method: "POST",
      body: { hostId: clientId, agentId, name: String(answer).trim() },
    });
    refreshTopology().catch(() => {});
  } catch (e) { toast(String(e)); }
}

// A route's wait budget. Edited HERE, on the client's card: the field used
// to live only in Routing, while the card showed a different number —
// from the agent's config — and a client created by hand has no config, so
// the row didn't exist at all.
export async function editRouteWait(proxyId, current) {
  const answer = await appPrompt(t("dlgRouteWait"), {
    value: current || "",
    confirmLabel: t("topologySave"),
  });
  if (answer === null) return;
  const text = String(answer).trim();
  if (text !== "" && !/^\d+$/.test(text)) { toast(t("routeWaitNotANumber")); return; }
  const val = text === "" ? 0 : Math.max(0, Math.min(86400, parseInt(text, 10)));
  try {
    await saveRouters((routers) => {
      for (const r of routers) {
        r.graph = r.graph || { nodes: [], edges: [] };
        r.graph.inputs = r.graph.inputs || {};
        // Empty means CLEAR its own budget: then whatever's synced from the
        // client's config takes over again. Zero doesn't mean "wait for
        // nothing" here.
        if (val > 0) r.graph.inputs[proxyId] = { ...(r.graph.inputs[proxyId] || {}), clientTimeoutSeconds: val };
        else if (r.graph.inputs[proxyId]) delete r.graph.inputs[proxyId];
      }
    });
    refreshTopology().catch(() => {});
  } catch (e) { toast(String(e)); }
}

// The model name a port advertises itself under. Empty clears it: then
// whatever the upstream calls itself is published. A separate dialog, not
// bundled with the window: these are different decisions, and one form
// would mean editing one erases the other.
export async function editRouteModel(hostId, agentId, role, current, auto) {
  const answer = await appPrompt(t("dlgRouteModel"), {
    value: current || "",
    confirmLabel: t("topologySave"),
  });
  if (answer === null) return;
  await saveRouteModel({ hostId, agentId, role, modelName: String(answer).trim(), auto });
}

// Open/close the lock on the name. The name travels together with the
// lock's state: the server accepts both fields at once (a missing one =
// "clear"), and the lock must leave the name sitting there — otherwise
// closing it again would need the name retyped.
export async function setRouteModelLock(hostId, agentId, role, current, auto) {
  await saveRouteModel({ hostId, agentId, role, modelName: String(current || "").trim(), auto });
}

async function saveRouteModel({ hostId, agentId, role, modelName, auto }) {
  try {
    await api("/api/topology/agent-route/model", {
      method: "POST",
      body: { hostId, agentId, role, modelName, ...(auto ? { modelNameAuto: true } : {}) },
    });
    refreshTopology().catch(() => {});
  } catch (e) { toast(String(e)); }
}

// Let go of a machine: when its scout answers, it forgets this controller and
// stops reporting; either way the machine's record goes. The dialog says which
// of the two will happen — a silent scout can only be forgotten here, and
// comes back with its next report if it returns still paired. The cells
// running there keep running: stopping them is a decision of its own.
export async function disconnectScout(hostId) {
  const host = topologyHost(hostId);
  const name = host?.name || hostId;
  const silent = !!host && host.state !== "online";
  const question = silent
    ? t("dlgForgetSilentScout", { name, ago: hostAgeText(host) })
    : t("dlgDisconnectScout", { name });
  // Not a click: the machine's name is typed. It leaves the board and its scout forgets the controller; getting it
  // back is the pairing again, by hand (the owner, 2026-10-14).
  if (!(await appConfirmTyped(question, name, { confirmLabel: t("nodeDisconnectScout"), detail: name }))) return;
  try {
    const res = await api("/api/topology/scout/disconnect", { method: "POST", body: JSON.stringify({ hostId }) });
    toast(res?.unpaired ? t("scoutDisconnected", { name }) : t("scoutForgottenSilent", { name }));
    refreshTopology().catch(() => {});
  } catch (e) { toast(String(e)); }
}

// The ports an agent's saved routes go through. Its delete leaves them free,
// and the dialog names them, so the operator knows what stays behind.
export function savedAgentPorts(clientId, agentId) {
  const rows = topology?.assignments?.[clientId]?.assignments || [];
  const routes = topologyAssignmentsByAgent(rows).get(agentId) || new Map();
  const ports = [...routes.values()].map((r) => String(r?.proxyId || "").split(":").pop()).filter(Boolean);
  return [...new Set(ports)];
}

export async function deleteTopologyClientAgent(clientId, agentId) {
  const client = (topology?.clients || []).find((c) => c.id === clientId);
  const agent = (client?.agents || []).find((a) => a.id === agentId);
  const name = agent?.name || agentId;
  const ports = savedAgentPorts(clientId, agentId);
  const question = ports.length > 1
    ? t("dlgDeleteAgentPorts", { name, ports: ports.map((p) => ":" + p).join(" ") })
    : ports.length ? t("dlgDeleteAgentPort", { name, port: ":" + ports[0] }) : t("dlgDeleteAgent", { name });
  if (!(await appConfirm(question, { title: t("dlgDeleteAgentTitle"), confirmLabel: t("deleteAction") }))) return;
  try {
    const res = await api("/api/topology/client/agent/delete", {
      method: "POST",
      body: JSON.stringify({ clientId, agentId }),
    });
    const freed = (res && res.freedPorts) || [];
    toast(freed.length ? t("agentRemovedPorts", { id: name, ports: freed.map((p) => ":" + p).join(" ") })
                       : t("agentRemoved", { id: name }));
    refreshTopology().catch(() => {});
  } catch (e) { toast(String(e)); }
}

export async function deleteServerSlot(cellId) {
  const key = String(cellId || "");
  if (!key) return;
  _deletingSlots.add(key);
  renderTopology();
  try {
    await api("/api/topology/server-slot/delete", {
      method: "POST",
      body: JSON.stringify({ cellId: key }),
    });
    _deletingSlots.delete(key);
    refreshTopology().catch(() => {});
  } catch (e) {
    _deletingSlots.delete(key);
    renderTopology();
    toast(String(e));
  }
}

// ── VRAM share on hover ─────────────────────────────────────────────────────
// Hovering a running cell lights up its own slice of the node's VRAM bar, so
// "how much of the card is this model?" is answerable without reading numbers.
function _vramClaims(card) {
  return String(card?.dataset?.cellVram || "").split(",").filter(Boolean)
    .map((pair) => { const [i, mib] = pair.split(":"); return { i, mib: Number(mib) || 0 }; });
}

function _clearVramSlices() {
  document.querySelectorAll(".node-vram-slice:not([hidden])").forEach((el) => { el.hidden = true; });
}

function _showVramSlice(card) {
  _clearVramSlices();
  const nodeId = card.dataset.cellNode || "";
  if (!nodeId) return;
  // Cells sharing this node, in the order the machine lists them (the order they were made) — used to stack bands
  // left-to-right so the hovered one sits after the cells before it, not always at zero. A port ordered them once; a cell
  // has one only while it runs.
  const peers = [...document.querySelectorAll("[data-cell-vram][data-cell-node]")]
    .filter((p) => p.dataset.cellNode === nodeId);
  const earlier = peers.slice(0, Math.max(0, peers.indexOf(card)));
  _vramClaims(card).forEach(({ i, mib }) => {
    const bar = document.querySelector(`[data-gpu-row="${CSS.escape(`${nodeId}:${i}`)}"] .node-vram-bar`);
    const slice = bar?.querySelector(".node-vram-slice");
    const total = Number(bar?.dataset.vramTotal || 0);
    if (!slice || !(total > 0) || !(mib > 0)) return;
    const before = earlier
      .reduce((a, p) => a + (_vramClaims(p).find((c) => c.i === i)?.mib || 0), 0);
    slice.style.left = `${Math.min(100, (before / total) * 100)}%`;
    slice.style.width = `${Math.min(100, (mib / total) * 100)}%`;
    slice.hidden = false;
  });
}

// Delegated on document and bound once: the board rebuilds itself on every
// structure change, so listeners living on the cards themselves come unstuck.
function bindVramHoverOnce() {
  if (document.body.dataset.vramHoverBound) return;
  document.body.dataset.vramHoverBound = "1";
  document.addEventListener("mouseover", (e) => {
    const card = e.target?.closest?.("[data-cell-vram]");
    if (card) _showVramSlice(card);
  });
  document.addEventListener("mouseout", (e) => {
    const card = e.target?.closest?.("[data-cell-vram]");
    if (card && !card.contains(e.relatedTarget)) _clearVramSlices();
  });
}

// Bind a cell's buttons within a root element (scoped to the root just rendered, so a repaint does not bind a button twice).
// Every one names its cell by `data-cell-id` (CellButton): a cell is known by its id alone.
export function bindServerSlotControls(root) {
  if (!root) return;
  bindVramHoverOnce();
  // ⚙ the cell's settings: the machine's page with the Settings node of this assembly (issue #195) — there the tab
  // is the full editor; the dialog these buttons used to open is gone.
  root.querySelectorAll("[data-node-cell-start]").forEach((b) =>
    b.addEventListener("click", () => {
      openNodeServerDetail(new CellButton(b).cellId);
    }));
  // Launch a configured cell directly (no modal — model already set)
  root.querySelectorAll("[data-node-cell-launch]").forEach((b) =>
    b.addEventListener("click", async () => {
      // The name the card shows comes with the button: the folded line's
      // switch carries the card's ▶ attributes and has no card around it.
      const cell = new CellButton(b);
      // For a command-path cell that shown name is the command line,
      // so the model wording announced "bash ~/run_tts.sh $PORT cosyvoice" as a
      // model and promised it would load into memory — neither is true. (A
      // model in a library was asked "disk or library?" here, for the
      // controller's own cells; a scout reads it where it is, and the answer
      // was ignored once those cells moved to it — step 6.9.)
      // A cell in an engine starts by loading its model into the engine: a
      // model's start, as llama's is, not a command's.
      const runner = b.dataset.nodeCellRunner || cellRunnerId({});
      const loadsModel = usesLlamaConfig(runner)
        || runnerRegistry().some((r) => r.id === runner && r.engineCell === true);
      if (!(await appConfirm(cell.startQuestion(loadsModel), { danger: false, confirmLabel: t("dlgStartLabel"), scene: "start" }))) return;
      cellServiceAction(cell.cellId, "start");
    }));
  root.querySelectorAll("[data-node-cell-stop]").forEach((b) =>
    b.addEventListener("click", async () => {
      const cell = new CellButton(b);
      if (!(await appConfirm(cell.stopQuestion(), { confirmLabel: t("stop"), scene: "stop" }))) return;
      cellServiceAction(cell.cellId, "stop");
    }));
  root.querySelectorAll("[data-node-cell-boot]").forEach((b) =>
    b.addEventListener("click", () => cellServiceAction(new CellButton(b).cellId, b.dataset.nodeCellBootAction)));
  // 🎙 the voice window over the running cell (voice-talk.js): its own element, so the board's repaints keep the talk.
  root.querySelectorAll("[data-cell-talk]").forEach((b) =>
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      TalkWindow.open(TalkCell.fromButton(b));
    }));
  // 📞 the live window over the running cell (voice-live.js): its own element too, and its line outlives a repaint.
  root.querySelectorAll("[data-cell-live]").forEach((b) =>
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      LiveWindow.open(LiveCell.fromButton(b));
    }));
  // 🌐 the page the cell serves itself (cell-page.js): a link, followed in this tab; the card under it hears nothing.
  root.querySelectorAll("[data-cell-page]").forEach((a) =>
    a.addEventListener("click", (e) => e.stopPropagation()));
  root.querySelectorAll("[data-node-slot-del]").forEach((b) =>
    b.addEventListener("click", () => {
      const cell = new CellButton(b);
      appConfirm(cell.deleteQuestion(), { confirmLabel: t("deleteAction") })
        .then((ok) => { if (ok) deleteServerSlot(cell.cellId); });
    }));
  // Drill into the full server detail modal
  root.querySelectorAll("[data-node-detail]").forEach((b) =>
    b.addEventListener("click", () => {
      openNodeServerDetail(new CellButton(b).cellId);
    }));
}

// The server of an engine next to a machine's cells started or stopped from
// its strip's switch (step 3г, scout 2.16+). A stop is confirmed like stopping a cell —
// its loaded models go with it; a start is not: it takes memory only when a
// model loads. The server answers with the board as it is now, the engine
// already marked as starting or stopping.
export async function serveEngine(hostId, kind, label, machine, op, draw = renderTopology) {
  if (op === "stop" && !(await appConfirm(t("nodeEngineStopConfirm", { engine: label, machine }),
    { confirmLabel: t("nodeEngineStop"), scene: "stop" }))) {
    return;
  }
  try {
    const res = await api(`/api/engines/${op}`, { method: "POST", body: JSON.stringify({ hostId, kind }) });
    if (res.topology) setTopology(res.topology);
    draw();
  } catch (err) {
    toast(err.message);
  }
}

// The switch on an engine's strip, as its markup says it (engineLeverHtml in
// topology-nodes.js). `draw`: the page the strip stands on draws itself after the
// answer — the board by default, /engines its own section (machine-engines.js).
export function serveEngineButton(btn, draw) {
  const d = btn.dataset;
  return serveEngine(d.engineHost, d.engineKind, d.engineLabel, d.engineMachine, d.engineServe, draw);
}

// An unload or delete on a model's line, as its markup says it (shelfActsHtml
// in topology-nodes.js): which machine, engine and model, and the act.
export function actOnEngineButton(btn, draw) {
  const d = btn.dataset;
  return actOnEngineModel(d.engineHost, d.engineKind, d.engineLabel, d.engineModel, d.engineAct, d.engineMachine, draw);
}

// Unload a model of an engine next to a machine's cells, or delete its files
// (step 3): an unload is confirmed like stopping a cell, a delete with the
// danger look and the machine named. Loading is not the board's any more: a
// model is reached through a cell in its engine, which loads it when the cell
// starts (2026-09-26); any other act is not sent. The server answers with the
// board as it is now — the model already marked as being acted on.
export async function actOnEngineModel(hostId, kind, label, model, op, machine = "", draw = renderTopology) {
  if (op === "delete") {
    // Its files go from the disk: the danger look, and the machine named.
    if (!(await appConfirm(t("nodeEngineDeleteConfirm", { model, engine: label, machine: machine || hostId }),
      { confirmLabel: t("nodeEngineDelete") }))) {
      return;
    }
  } else if (op === "unload") {
    if (!(await appConfirm(t("nodeEngineUnloadConfirm", { model, engine: label }),
      { confirmLabel: t("nodeEngineUnload"), scene: "stop" }))) {
      return;
    }
  } else {
    return;
  }
  try {
    const res = await api(`/api/engines/${op}`, { method: "POST", body: JSON.stringify({ hostId, kind, model }) });
    if (res.topology) setTopology(res.topology);
    draw();
  } catch (err) {
    toast(err.message);
  }
}

// ── nvidia-smi source selector (drawer panel) ────────────────────────────────
export let _nvidiaSmiSource = "local"; // "local" = the controller, or a client hostId

//: Which source survives a topology change: the chosen one if it is still
//: listed, otherwise the controller. A rule rather than a line inside the
//: renderer, because the renderer returns early when only one source is left
//: and the repair used to sit past that return.
export function surviving_nvidiaSmiSource(sources, current) {
  return (sources || []).some((s) => s.id === current) ? current : "local";
}

// The machines whose GPUs the drawer can watch: the controller's own machine first (it runs
// nvidia-smi itself), then the other machines whose scouts answer and report a GPU. The
// controller's machine is named as the board names it, by its node (machineAt) — not by the
// controller's old display name — and its scout is not listed again: the same machine, twice,
// under two names. The controller's machine is a source only while it can read its GPU: in a
// container with no scout of its machine (the NAS) its reading says it cannot, and a drawer
// with nothing to watch stood on the board's edge over the cards (2026-10-08). No reading
// yet — it stays, as it was.
export function nvidiaSmiSources(top, monitor, localName = () => machineAt("127.0.0.1").name) {
  const sources = monitor?.latest?.gpu?.ok === false ? [] : [{ id: "local", label: localName() }];
  for (const host of (top?.hosts || [])) {
    if (host.state !== "online") continue;
    if (!(host.gpus || []).length) continue;
    if (isControllerMachine(host.id)) continue;
    const gpu = host.gpus[0] || {};
    sources.push({ id: host.id, label: host.name || host.id, gpu: gpu.name || "" });
  }
  return sources;
}

export function renderNvidiaSmiSourceButtons() {
  const container = $("nvidiaSmiSources");
  if (!container) return;
  const sources = nvidiaSmiSources(topology, ui.latestSystemMonitor);
  const drawer = document.querySelector?.(".monitor-drawer");
  if (drawer) drawer.hidden = !sources.length;

  // Repair the selection BEFORE the early return below. This used to come
  // after it, so when the selected client was the one that vanished (leaving
  // only the controller) the buttons were erased while _nvidiaSmiSource still
  // named the departed host, and polling.js went on asking
  // /api/topology/client-monitor for it — with no control left to switch back.
  _nvidiaSmiSource = surviving_nvidiaSmiSource(sources, _nvidiaSmiSource);

  // Only show buttons when there's more than one source
  if (sources.length <= 1) { container.innerHTML = ""; return; }

  container.innerHTML = sources.map((s) => {
    const active = _nvidiaSmiSource === s.id;
    const label = s.gpu ? `${s.label} · ${s.gpu.replace("NVIDIA GeForce ", "").replace("NVIDIA ", "")}` : s.label;
    return `<button type="button"
      class="mini-link${active ? "" : ""}"
      data-smi-source="${escapeHtml(s.id)}"
      style="font-size:11px;padding:2px 8px;border-radius:3px;
        background:${active ? "var(--accent,#4f8ef7)" : "var(--bg-card,#222)"};
        color:${active ? "#fff" : "inherit"};border:1px solid var(--border,#444)">
      ${escapeHtml(label)}
    </button>`;
  }).join("");

  container.querySelectorAll("[data-smi-source]").forEach((btn) => {
    btn.addEventListener("click", () => {
      _nvidiaSmiSource = btn.dataset.smiSource;

      // Update active styles WITHOUT rebuilding DOM — rebuilding would destroy
      // the focused button, causing focusout on the drawer section which stops
      // the monitor interval.
      container.querySelectorAll("[data-smi-source]").forEach((b) => {
        const isActive = b.dataset.smiSource === _nvidiaSmiSource;
        b.style.background = isActive ? "var(--accent,#4f8ef7)" : "var(--bg-card,#222)";
        b.style.color = isActive ? "#fff" : "inherit";
      });

      const target = $("monitorNvidia");
      if (target) target.textContent = t("loadingEllipsis");
      // Restart interval so it uses the new source immediately
      startMonitor("nvidia-smi");
    });
  });
}

// ── Remote llama server — the cell editor's form (tr- prefix) ──
// The board's row of the kept cell the form `pfx` holds — its saved config, schedule, phase, saved command and history; null for
// a cell not made yet, one the board keeps no record of, and a form of no cell (only the tr- form edits cells).
export function formCell(pfx) {
  if (pfx !== "tr-" || !CELL_FORM.held.cellId) return null;
  const row = boardCell(CELL_FORM.held.cellId);
  return row?.isSlot ? row : null;
}

// Is the machine this cell form targets the controller's own? Then its files
// are the controller's: the models tree the controller lists and the home it
// reads scripts from. Any other scout machine has neither, so the choices only
// that tree backs are held back from it — a safetensors folder in the picker,
// the seamless runner and its language, a vLLM path derived from the picked
// folder — and a script its command names is not read. Since step 6.8 the
// controller's machine runs its cells through its scout and they are edited in
// this form; before, the controller's own form (te-) offered them, and holding
// them back here left that machine's seamless and vLLM cells uneditable.
export function formOnControllerMachine(pfx) {
  return pfx === "tr-" && isControllerMachine(CELL_FORM.held.hostId);
}

// What an empty model field of this form stands for (form.js modelChoiceOf): the config it was opened on; null for a form that has none.
export function formConfigOf(pfx) {
  return pfx === "tr-" ? CELL_FORM.openedOn : null;
}

// ── Per-cell schedule panel (right rail of the cell editor) ──────────────────
const SCHED_DAY_KEYS = ["dayMo", "dayTu", "dayWe", "dayTh", "dayFr", "daySa", "daySu"];
let _schedSaveTimer = 0;
const _schedWired = new Set();
let _schedCtx = { pfx: "tr", cellId: "" };

function _schedRead(pfx) {
  const days = [...document.querySelectorAll(`#${pfx}-schedDays [data-day]`)]
    .filter((b) => b.classList.contains("on"))
    .map((b) => Number(b.dataset.day));
  return {
    enabled: $(`${pfx}-schedEnabled`).checked,
    start: $(`${pfx}-schedStart`).value || "22:00",
    stop: $(`${pfx}-schedStop`).value || "08:00",
    days,
  };
}

function _schedQueueSave() {
  const { pfx, cellId } = _schedCtx;
  clearTimeout(_schedSaveTimer);
  _schedSaveTimer = setTimeout(async () => {
    try {
      const res = await api("/api/topology/server-cell/schedule", {
        method: "POST",
        body: JSON.stringify({ cellId, schedule: _schedRead(pfx) }),
      });
      const sc = res.schedule || {};
      $(`${pfx}-schedStatus`).textContent = sc.enabled
        ? t("schedSaved", { start: sc.start, stop: sc.stop })
        : t("schedOff");
      refreshTopology().catch(() => {});
    } catch (e) { toast(String(e)); }
  }, 450);
}

export function renderSchedulePanel(pfx, cellId, schedule) {
  const panel = $(`${pfx}-schedulePanel`);
  if (!panel) return;
  // The panel only makes sense for a saved cell (the slot exists): a cell not made yet has no id to keep a schedule by.
  panel.hidden = !cellId;
  if (!cellId) return;
  _schedCtx = { pfx, cellId: String(cellId) };
  const sc = schedule || {};
  $(`${pfx}-schedEnabled`).checked = !!sc.enabled;
  $(`${pfx}-schedStart`).value = sc.start || "22:00";
  $(`${pfx}-schedStop`).value = sc.stop || "08:00";
  const daysOn = new Set((sc.days || []).map(Number));
  $(`${pfx}-schedDays`).innerHTML = SCHED_DAY_KEYS.map((k, i) =>
    `<button type="button" class="sched-day${daysOn.size === 0 || daysOn.has(i) ? " on" : ""}${daysOn.size === 0 ? " implicit" : ""}" data-day="${i}" data-i18n="${k}">${escapeHtml(t(k))}</button>`).join("");
  $(`${pfx}-schedStatus`).textContent = sc.enabled ? t("schedSaved", { start: sc.start, stop: sc.stop }) : "";
  if (!_schedWired.has(pfx)) {
    _schedWired.add(pfx);
    $(`${pfx}-schedEnabled`).addEventListener("change", _schedQueueSave);
    $(`${pfx}-schedStart`).addEventListener("change", _schedQueueSave);
    $(`${pfx}-schedStop`).addEventListener("change", _schedQueueSave);
    $(`${pfx}-schedDays`).addEventListener("click", (ev) => {
      const b = ev.target.closest("[data-day]");
      if (!b) return;
      // The first click on the "implicitly every day" state locks in an
      // explicit choice of one day.
      const implicit = $(`${pfx}-schedDays`).querySelector(".implicit");
      if (implicit) {
        document.querySelectorAll(`#${pfx}-schedDays [data-day]`).forEach((x) => x.classList.remove("on", "implicit"));
        b.classList.add("on");
      } else {
        b.classList.toggle("on");
      }
      _schedQueueSave();
    });
  }
}

// Scheduled poweroff editor for a host. Built from JS as a one-off overlay
// rather than markup, because it lives only on the board and only opens on a
// deliberate ⏰ click — no reason to carry it in every page's HTML. Reuses the
// shared modal look; resolves when the operator saves or dismisses.
export function openHostPowerScheduleModal(hostId, sched) {
  const s = sched || {};
  const overlay = document.createElement("div");
  overlay.className = "modal-overlay hps-overlay";
  overlay.innerHTML = `
    <div class="modal" data-tone="ask" role="dialog" aria-modal="true" aria-labelledby="hpsTitle" data-t="host-power-schedule-modal">
      <h2 id="hpsTitle">${escapeHtml(t("hostPowerSchedModalTitle", { host: hostId }))}</h2>
      <p class="hps-warn">${escapeHtml(t(hostPowerTextKey(hostId, "schedule")))}</p>
      <label class="hps-row"><input type="checkbox" id="hpsEnabled" data-t="host-power-schedule-enabled"${s.enabled ? " checked" : ""}> <span>${escapeHtml(t("hostPowerSchedEnable"))}</span></label>
      <div class="hps-row"><label for="hpsAt">${escapeHtml(t("hostPowerSchedAt"))}</label>
        <input type="time" id="hpsAt" data-t="host-power-schedule-at" value="${escapeHtml(s.at || "03:00")}"></div>
      <label class="hps-row"><input type="checkbox" id="hpsDaily" data-t="host-power-schedule-daily"${s.daily === false ? "" : " checked"}> <span>${escapeHtml(t("hostPowerSchedDailyLabel"))}</span></label>
      <p class="hps-next" id="hpsNext" data-t="host-power-schedule-next"></p>
      <div class="hps-actions">
        <button type="button" class="mini-link" id="hpsCancel" data-t="host-power-schedule-cancel">${escapeHtml(t("cancel"))}</button>
        <button type="button" class="primary" id="hpsSave" data-t="host-power-schedule-save">${escapeHtml(t("save"))}</button>
      </div>
    </div>`;
  const close = () => overlay.remove();
  overlay.addEventListener("click", (e) => { if (e.target === overlay) close(); });
  document.addEventListener("keydown", function esc(e) {
    if (e.key === "Escape" && document.body.contains(overlay)) { close(); document.removeEventListener("keydown", esc); }
  });
  overlay.querySelector("#hpsCancel").addEventListener("click", close);
  overlay.querySelector("#hpsSave").addEventListener("click", async () => {
    const schedule = {
      enabled: overlay.querySelector("#hpsEnabled").checked,
      at: overlay.querySelector("#hpsAt").value || "03:00",
      daily: overlay.querySelector("#hpsDaily").checked,
    };
    try {
      const res = await api("/api/host/power-schedule", {
        method: "POST", body: JSON.stringify({ hostId, schedule }),
      });
      const sc = res?.schedule || schedule;
      toast(sc.enabled
        ? t("hostPowerSchedSaved", { host: hostId, at: sc.at, when: sc.daily ? t("hostPowerSchedDaily") : t("hostPowerSchedOnce") })
        : t("hostPowerSchedCleared", { host: hostId }));
      close();
      refreshTopology();
    } catch (err) { toast(err.message); }
  });
  const nextLine = () => {
    const el = overlay.querySelector("#hpsNext");
    if (!overlay.querySelector("#hpsEnabled").checked) { el.textContent = ""; return; }
    const at = overlay.querySelector("#hpsAt").value || "03:00";
    const [ah, am] = at.split(":").map(Number);
    const now = new Date();
    // A time still ahead today fires today; a time already past waits for the
    // next day — the very rule the operator could not see before.
    const past = ah * 60 + am <= now.getHours() * 60 + now.getMinutes();
    el.textContent = t(past ? "hostPowerSchedNextTomorrow" : "hostPowerSchedNextToday", { at });
  };
  overlay.querySelector("#hpsEnabled").addEventListener("change", nextLine);
  overlay.querySelector("#hpsAt").addEventListener("input", nextLine);
  nextLine();
  document.body.appendChild(overlay);
  overlay.querySelector("#hpsAt").focus();
}

// The form's title says which cell it sets up — a new one, or the one already
// configured — and not which engine: the runner is a choice made inside the
// form. It said "Add llama server" for every cell, a Strata cell already
// configured included (live check, 2026-10-13).
// "<machine> · <its cards>", what the form's title names: every card of the machine, not the first one's name.
export function cellFormMachine(hostId, gpus, fallbackName = "") {
  const cards = machineGpuLabel(gpus) || String(fallbackName || "");
  return `${hostId}${cards ? " · " + cards : ""}`;
}

// The machine the form with this prefix plans on, "" where it names none. What a cell will take of the machine's memory, what of it
// stays off the cards, and what ceiling the machine will hold it to are the machine's answers, so the form's questions carry this id
// (issue #181).
export function formMachine(pfx = "") {
  return pfx === "tr-" ? String(CELL_FORM.held.hostId || "") : "";
}

// The engine ID and the values of the build the form `pfx` holds (#651 step 5): what the controller builds its line from with its fields.
// Only the tr- form holds a build; any other says neither.
export function formBuild(pfx = "") {
  if (pfx !== "tr-") return {};
  const engineId = CELL_FORM.engineId();
  const values = CELL_FORM.valuesNow();
  return { ...(engineId ? { engineId } : {}), ...(values ? { values } : {}) };
}

// `cell`: what names the configured cell — its model as the board shows it, else its id; never a port, which a cell has only
// while it runs. A cell that is not configured yet — not made, or kept with no model — is a new cell's form.
export function cellFormTitle(host, cell, existing) {
  return existing && cell ? t("remoteCellTitle", { cell, host }) : t("remoteNewCellTitle", { host });
}

/** Fills the cell editor's form for a machine and a cell ("" — a cell not made yet): the machine's figures, the saved
 *  config over the defaults, the selects, the previews, the schedule, the backups. Shows no screen of its own (issue #195):
 *  the editor's node stands where `CellForm.mount` places it — the Settings tab of the cell's block. */
export function fillCellForm(hostId, gpuName, clientGpus, cellId = "") {
  CELL_FORM.held.hostId = hostId;
  CELL_FORM.held.gpus = Array.isArray(clientGpus) ? clientGpus : [];
  CELL_FORM.held.gpuName = String(gpuName || CELL_FORM.held.gpus[0]?.name || "");
  CELL_FORM.held.cpu = (topologyHost(hostId) || {}).cpu || {};
  CELL_FORM.held.cellId = cellId ? String(cellId) : "";
  CELL_FORM.held.startRefusal = null;
  // The tab bar's overflow state is only measurable once the editor is actually on screen; a filling for a tab
  // not yet shown measures nothing, and the showing measures again.
  setTimeout(() => syncConfigTabs("tr-"), 0);

  // One-time form field injection
  if (!CELL_FORM.wired) {
    renderFields("tr-");
    wireCellKindToggle("tr-");
    // MODEL_FILE change: auto-fill mmproj + refresh insight + preview
    $("tr-MODEL_FILE")?.addEventListener("change", () => {
      maybeAutofillModelHelpersPfx("tr-", { aliasFollow: true });
    });
    CELL_FORM.bindOffload();
    $("tr-SPEC_ENABLED")?.addEventListener("change", (e) => {
      // The type goes where the build keeps the role `draft-type`, as the pick writes it (form.js FormSpeculation.switch): the value of its
      // alias on a build on values, its field on a build on fields. A build on values whose aliases are not read takes no type: the switch
      // goes back and says why; a type no alias of the build's engine ID takes is named.
      const said = FormSpeculation.switch("tr-", e.target.checked);
      if (said?.unread) e.target.checked = !e.target.checked;
      const unwritten = CELL_FORM.unwrittenWords(said);
      if (unwritten) toast(unwritten);
      syncToggleLabel(e.target);
      syncCompanionMuting("tr-");
    });
    // MMPROJ / other fields: refresh insight + preview
    $("llamaRemoteEditForm")?.addEventListener("change", (e) => {
      if (e.target.id === "tr-MODEL_FILE") return; // handled above
      const bareId = (e.target?.id || "").replace(/^tr-/, "");
      // A change of the whole build is told on the form itself — its values put by the Settings tab, the aliases they are read by come
      // (CellForm.putValues, readAliases; #651 step 5): the compute target reads the build's split and its share of the cards from them.
      const whole = e.target === e.currentTarget;
      if (whole || ["N_GPU_LAYERS", "DEVICE", "THREADS", "TENSOR_PARALLEL", "ENV"].includes(bareId)) refreshComputeTarget("tr-");
      renderModelInsight("tr-");
      renderCellPreviews("tr-");
      renderChatTemplateHint("tr-");
    });
    // Every edit of every field draws every preview (renderCellPreviews): this listener is the one
    // place that does not have to know which runner's command reads which field. A fixed list of
    // fields in llama-edit.js did know, and had no ALIAS (GR00T's --name, vLLM's served name), no
    // draft file and no language field: typing there left "New command" on the old text.
    $("llamaRemoteEditForm")?.addEventListener("input", () => {
      renderCellPreviews("tr-");
    });
    CELL_FORM.wired = true;
  }

  // The kept cell's row on the board: what it saved, and its schedule. None for a cell not made yet.
  const slot = formCell("tr-");
  renderSchedulePanel("tr", CELL_FORM.held.cellId, slot?.schedule);

  // Populate model dropdowns (same models as the controller since admin serves them)
  CELL_FORM.cachedModels = new Set(); // reset until the async fetch arrives
  renderModelSelects("tr-");

  const remoteDefaults = NewCellDefaults.opening(state?.config || {}, slot?.slotConfig);

  // 4: for an existing cell, the authoritative config is the slotConfig the
  // controller persisted for this cell — the form opens on it alone (NewCellDefaults.opening), so it shows what
  // the cell was actually configured with, not the defaults of a new one (#667).
  // This is the single source of truth (serverSlots on the controller); we no
  // longer keep a per-host localStorage copy that could drift from it.
  let slotHasConfig = false;
  let slotCache = false;
  if (slot?.slotConfig && Object.keys(slot.slotConfig).length) {
    slotHasConfig = true;
    slotCache = slot.cacheModels === true;
  }
  // The cache switch shows the cell's own value. It opened checked for every
  // cell, a saved "off" included, and the next Apply turned the cache back on:
  // the form's default presented as the cell's setting. A new cell keeps the
  // models (the owner, 2026-10-13: written once, not at every start).
  const cacheEl = $("tr-cacheModels");
  if (cacheEl) cacheEl.checked = slotHasConfig ? !!slotCache : NewCellDefaults.CACHE_MODELS;

  // The engine ID the board says the build is kept on, for the runner the filling writes into the form (CellForm.engineId; `cellRunnerId`
  // is the rule `effectiveRunnerId` reads the written fields by), and the values it keeps — held before anything of the form is drawn:
  // every reader of a role reads the build by them (CellForm.rolesOf, #651 step 5), the estimate the filling draws among them. The aliases
  // they are read by are asked for here where the page has not read them yet (CellForm.readAliases).
  //
  // A build the controller could not restore (#651 step 5.5) is filled with the wait the row says and with no pick of its own: not the engine ID its
  // pending request named, no model, no value — the operator picks them in the Settings tab, and Apply sends what they picked.
  const waiting = slot?.startRefusal?.key === "buildAdoptRefused" ? { ...slot.startRefusal } : null;
  CELL_FORM.held.startRefusal = waiting;
  CELL_FORM.engine = { number: waiting ? "" : String(slot?.engineId || ""), runner: cellRunnerId(remoteDefaults) };
  const kept = waiting ? null : slot?.slotValues;
  CELL_FORM.values = kept && typeof kept === "object" && !Array.isArray(kept) ? { ...kept } : null;
  CELL_FORM.advised = {};
  CELL_FORM.readAliases();

  CELL_FORM.openedOn = remoteDefaults;
  applyConfigToForm(remoteDefaults, "tr-");

  // Set hidden LLAMA_MODELS_DIR so command preview shows ~remote path
  const trMdEl = $("tr-LLAMA_MODELS_DIR");
  if (trMdEl) trMdEl.value = NewCellDefaults.REMOTE_MODELS_DIR;

  // Auto-correct mmproj on form open: localStorage may have a stale/wrong mmproj
  // from a previous host config. Re-run autofill so the right projector is selected
  // for the current MODEL_FILE (same logic as when the user changes the model).
  maybeAutofillModelHelpersPfx("tr-");

  // Current command + New-command diff baseline: an existing cell shows its own current command; a cell not made yet has none.
  const existingCell = !!(CELL_FORM.held.cellId && slotHasConfig);
  setEditCurrentCommand("tr-", existingCell ? "cell" : "new");
  renderModelInsight("tr-");
  renderChatTemplateHint("tr-");
  refreshFavoritesPanel("tr-");  // reflect the latest global favorites order/set

  // The result of the last purge belongs to the host it was run on: not to the form that opens next.
  const purgeStatus = $("tr-purgeCacheStatus");
  if (purgeStatus) purgeStatus.textContent = "";

  // 5: fetch cached model list from remote host asynchronously
  const cacheListEl = $("tr-cacheList");
  if (cacheListEl) cacheListEl.innerHTML = `<span class="topology-muted" style="font-size:11px">${t("cacheListing")}</span>`;
  api(`/api/topology/client-llama/list-cache?hostId=${encodeURIComponent(hostId)}`)
    .then((res) => {
      if (res?.models?.length) {
        CELL_FORM.cachedModels = new Set(res.models.map((m) => m.path));
        renderModelSelects("tr-"); // re-render with ✓ cached labels
      }
      if (cacheListEl) {
        const models = res?.models || [];
        if (!models.length) {
          cacheListEl.innerHTML = `<span class="topology-muted" style="font-size:11px">${t("cacheEmpty")}</span>`;
        } else {
          const totalGb = models.reduce((s, m) => s + (m.sizeBytes || 0), 0) / 1e9;
          cacheListEl.innerHTML = `<div class="tr-cache-list">${
            models.map((m) => {
              const gb = ((m.sizeBytes || 0) / 1e9).toFixed(2);
              const name = (m.path || "").split("/").pop();
              return `<div class="tr-cache-item" title="${escapeHtml(m.path || "")}">
                <span class="tr-cache-name">${escapeHtml(name)}</span>
                <span class="tr-cache-size">${gb} GB</span>
              </div>`;
            }).join("")
          }<div class="tr-cache-total">${escapeHtml(t("cacheTotal", { n: models.length, gb: totalGb.toFixed(2) }))}</div></div>`;
        }
      }
    })
    .catch(() => {
      if (cacheListEl) cacheListEl.innerHTML = "";
    }); // non-fatal — old route-agents won't have this endpoint

  const remTitleEl = $("llamaRemoteEditTitle");
  if (remTitleEl) {
    remTitleEl.textContent = cellFormTitle(cellFormMachine(hostId, CELL_FORM.held.gpus, gpuName), slot?.model || CELL_FORM.held.cellId, existingCell);
  }
  CELL_FORM.emit("filled");

  // Load backups asynchronously
  fetchAndRenderRemoteBackups(hostId).catch(() => {});
}

// What a config the form holds is saved as, or why it is not: the rules the
// form's Apply says before it asks anything — a command needs its command, a
// model server its model (an engine the shared picker aims at — its package's
// `shared_picker = "aim"`, vLLM's — takes the model picked, `picked`, into its
// own model field), llama.cpp a pair of cache types it starts with. One reading for the Apply and for a launch
// built on a machine's page (machine-build.js), which is saved as the form
// would save it. {config, refused}: `refused` the words, "" when nothing stops it.
export function cellConfigChecked(config, picked = "", roles = config) {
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

/** Apply: the cell's config saved — true when it was; a refusal said before asking, a confirm declined and a failed save are
 *  false, and the Settings tab waits on that answer (cell-settings.js). The Apply only saves: the start is the cell's own ▶.
 *  A kept cell is saved by its id; a cell not made yet by its machine — the controller makes it and names it in its answer,
 *  and the form holds it by that id from then on (CellForm.cellId). Neither carries a port: a cell's scout leases one at each
 *  start. The busy signal while the save is on its way is the tab's foot's (its buttons disabled, cell-settings.js `apply`). */
export async function submitRemoteLlamaStart({ confirmed = false, recovery = null } = {}) {
  if (CELL_FORM.purging) { toast(t("topologyPurgeCacheBlocksStart")); return false; }
  const cacheModels = !!$("tr-cacheModels")?.checked;
  // What is missing is said before anything is asked: "Apply?" and then
  // "select a model" was two dialogs for nothing (an empty model is what
  // "+ Add model" opens with).
  const read = readConfigForm("tr-");
  // The values the form holds are read by role as a saved build's are: the aliases are read for it first, and without them the build's
  // roles cannot be said — the check is not skipped, the Apply is refused with why.
  const values = CELL_FORM.valuesNow();
  if (values && !AliasCatalogReader.PAGE.data) await AliasCatalogReader.PAGE.read().catch(() => null);
  const roles = CELL_FORM.rolesOf(read);
  if (!roles) { toast(t("bvCatalogUnread")); return false; }
  const { config, refused } = cellConfigChecked(read, $("tr-MODEL_FILE")?.value || "", roles);
  if (refused) { toast(refused); return false; }
  // An Apply only saves the config, so it must not promise a start — it used to
  // ask "Start the server on :N?" and then just save, which reads as a failed start.
  if (!confirmed && !(await appConfirm(t("dlgApplyCellConfig"), { danger: false, confirmLabel: "OK", scene: "start" }))) return false;

  let saved = false;
  const cellId = CELL_FORM.held.cellId, sent = { config: read, values, engineId: CELL_FORM.engineId() };   // by the answer the form may hold another cell
  try {
    const res = await api("/api/topology/server-cell/save-config", {
      method: "POST",
      body: JSON.stringify({
        // A recovery names the build by its whole condition and no machine beside it (CellForm.saveRecovery); any other save, by the cell's id.
        ...(recovery ? { cellId: recovery } : CELL_FORM.held.cellId ? { cellId: CELL_FORM.held.cellId } : { hostId: CELL_FORM.held.hostId }),
        config, cacheModels,
        // The engine ID picked in the Settings tab (#650 step 4); none said, the controller keeps the build's or gives the engine's first.
        ...(CELL_FORM.engineId() ? { engineId: CELL_FORM.engineId() } : {}),
        // The values the form holds, as they are (#651 step 5): the controller keeps them and writes none of the fields from them.
        ...(values ? { values } : {}),
      }),
    });
    // A new cell is held by the id the controller gave it: the next Apply saves it again rather than making another.
    if (!CELL_FORM.held.cellId && res?.cellId) CELL_FORM.held.cellId = String(res.cellId);
    // Saved is not applied: a running cell keeps the settings it started with (2026-10-17: a split mode picked on the running 70B, nothing
    // happened). The Settings tab says so for as long as it is so (settings-run.js); the short word is for a save nothing waits for.
    if (!SettingsRun.saved(cellId, sent)) toast(t("saved"));
    // A cell this editor saves is the caravan's: a chip that hides the caravan's cells gives way, or a cell just made from a shelf's "+"
    // would be saved out of sight.
    CARD_FOLD.reveal(CELL_FORM.held.hostId, "caravan");
    // Pulse the cell card so the eye lands where the chip flips to CONFIGURED.
    flashCell(CELL_FORM.held.cellId, 2600);
    refreshTopology().catch(() => {});
    saved = true;
    // What the controller saved is no longer waiting for a recovery: the next filling says what the row says then.
    CELL_FORM.held.startRefusal = null;
    CELL_FORM.emit("saved", config, values);
  } catch (e) {
    // A refusal that has a key (a build that changed, values that are missing) is said in the reader's language, as every page says one.
    toast(e?.data?.key ? errorWords(e) : String(e));
  }
  return saved;
}

export async function purgeRemoteModelCache() {
  if (!CELL_FORM.held.hostId) return;
  if (!(await appConfirm(t("topologyPurgeCacheConfirm", { host: CELL_FORM.held.hostId })))) return;
  const btn = $("tr-purgeCache");
  const info = $("tr-purgeCacheStatus");

  // Block Apply (the purging flag refuses it with its own words) and show indeterminate progress while purging
  CELL_FORM.purging = true;
  if (btn) { btn.disabled = true; btn.textContent = t("topologyPurgeCacheProgress"); }
  if (info) info.innerHTML = `<span class="topology-spinner" aria-hidden="true"></span> ${escapeHtml(t("topologyPurgeCacheDeleting"))}`;

  try {
    const res = await api("/api/topology/client-llama/purge-cache", {
      method: "POST",
      body: JSON.stringify({ hostId: CELL_FORM.held.hostId }),
    });
    const r = res?.result || {};
    const freedGb = (Number(r.freedBytes || 0) / 1e9).toFixed(2);
    const msg = `${t("topologyPurgeCacheDone")}: ${t("topologyPurgeCacheResult", { n: r.removed || 0, gb: freedGb })}`;
    if (info) CaravanIcon.paint(info, "done", msg);
    toast(msg, "done");
    // Refresh cache list to show it's now empty
    const cacheListEl = $("tr-cacheList");
    if (cacheListEl) cacheListEl.innerHTML = `<span class="topology-muted" style="font-size:11px">${t("cacheEmpty")}</span>`;
    CELL_FORM.cachedModels = new Set();
    renderModelSelects("tr-");
  } catch (e) {
    if (info) CaravanIcon.paint(info, "warn", String(e));
    toast(String(e));
  } finally {
    CELL_FORM.purging = false;
    if (btn) { btn.disabled = false; btn.textContent = t("topologyPurgeCacheBtn"); }
  }
}

// ── Remote llama-node config backups ─────────────────────────────────────────

// Save the current tr- form config as a named backup for this host, stored on the
// controller under <host>/<gpu-or-CPU>/. The list, the save, the restore and the
// delete stand in the editor's Backups panel (tr-backups), which the Settings tab mounts.
export async function snapshotRemoteConfig(hostId) {
  const name = await appPrompt(t("snapshotNamePrompt"), { value: suggestedSnapshotName("tr-"), confirmLabel: t("save"), scene: "create" });
  if (name === null) return;
  const trimmed = name.trim();
  if (!trimmed) { toast(t("snapshotNameRequired")); return; }
  // Same busy treatment as the controller editor: the prompt is already gone,
  // so the save button carries the "working…" signal until the API returns.
  const snapBtn = $("tr-backups")?.querySelector("[data-snapshot-remote]");
  snapBtn?.classList.add("btn-busy");
  if (snapBtn) snapBtn.disabled = true;
  toast(t("snapshotSaving"));
  try {
    await api("/api/topology/client-llama/configs/save", {
      method: "POST",
      body: JSON.stringify({
        hostId,
        gpuName: CELL_FORM.held.gpuName,
        name: trimmed,
        config: readConfigForm("tr-"),
      }),
    });
    await fetchAndRenderRemoteBackups(hostId);
    toast(`${t("snapshotSaved")}: ${trimmed}`);
  } catch (err) {
    toast(err.message || String(err));
  } finally {
    snapBtn?.classList.remove("btn-busy");
    if (snapBtn) snapBtn.disabled = false;
  }
}

export async function fetchAndRenderRemoteBackups(hostId) {
  const infoEl = $("tr-backupInfo");
  const listEl = $("tr-backups");
  if (!infoEl || !listEl) return;
  infoEl.textContent = t("loadingEllipsis");
  listEl.innerHTML = "";
  const saveCurrentHtml = `
    <button class="backup-save-current" type="button" data-snapshot-remote title="${escapeHtml(t("saveSnapshotHint"))}">
      + ${escapeHtml(t("saveSnapshot"))}
    </button>`;
  try {
    const data = await api(`/api/topology/client-llama/configs?hostId=${encodeURIComponent(hostId)}`);
    const configs = data?.configs || [];
    infoEl.textContent = configs.length ? t("clickBackupHint") : t("noBackups");
    listEl.innerHTML = saveCurrentHtml + configs.map((cfg) => {
      const modelShort = (cfg.modelName || cfg.modelPath || "").split("/").pop();
      // Named snapshots lead with the user's name (the timestamp moves into the
      // meta line); legacy no-name entries keep the old timestamp label.
      const label = cfg.name ? `${cfg.name} — ${modelShort}` : `${cfg.savedAt} — ${modelShort}`;
      // No port: a backup is the settings of a model's start, and a cell's port is its scout's to lease at each start.
      const meta = `${cfg.name ? cfg.savedAt + " · " : ""}${cfg.target || "?"} · ctx ${cfg.ctxSize} · ${cfg.gpuLayers} layers`;
      return `
        <div class="backup-row" title="${escapeHtml(meta)}">
          <button class="backup-item" type="button" data-remote-backup="${escapeHtml(cfg.filename)}">
            <span>${escapeHtml(label)}</span>
            <code>${escapeHtml(meta)}</code>
          </button>
          <button class="backup-delete" type="button"
            data-remote-backup-delete="${escapeHtml(cfg.filename)}"
            aria-label="${escapeHtml(t("deleteBackup"))}">${CaravanIcon.html("close")}</button>
        </div>`;
    }).join("");

    // Click: load the full saved config into the form (model, ctx, flags…); a port an older backup kept has no field to go to.
    listEl.querySelectorAll("[data-remote-backup]").forEach((btn) => {
      const cfg = configs.find((c) => c.filename === btn.dataset.remoteBackup);
      if (!cfg) return;
      btn.addEventListener("click", () => {
        applyConfigToForm(cfg.config || {}, "tr-");
        maybeAutofillModelHelpersPfx("tr-");
        refreshComputeTarget("tr-");
        toast(`${t("loadedBackup")}: ${cfg.savedAt}`);
        if ($("tr-backupInfo")) $("tr-backupInfo").textContent = `${t("loadedBackup")}: ${cfg.savedAt}`;
      });
    });

    // Delete button
    listEl.querySelectorAll("[data-remote-backup-delete]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        if (!(await appConfirm(t("dlgDeleteBackupName", { name: btn.dataset.remoteBackupDelete }), { confirmLabel: t("deleteAction") }))) return;
        try {
          await api("/api/topology/client-llama/configs/delete", {
            method: "POST",
            body: JSON.stringify({ hostId, filename: btn.dataset.remoteBackupDelete }),
          });
          await fetchAndRenderRemoteBackups(hostId);
        } catch (e) { toast(String(e)); }
      });
    });
  } catch (err) {
    // Even on a list error, keep the Save button usable.
    listEl.innerHTML = saveCurrentHtml;
    if (infoEl) infoEl.textContent = `Error: ${err.message}`;
  }
  const saveBtn = listEl.querySelector("[data-snapshot-remote]");
  if (saveBtn) saveBtn.addEventListener("click", () => snapshotRemoteConfig(hostId));
}

