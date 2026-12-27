#!/usr/bin/env python3
"""The «Engine ID» step of a machine's page, as a person reads it (issue #748, the owner's choice of 2026-12-22: a saved build is «Б · И другие
версии», a new one «2 · Движок и его версии»). The page's own modules draw the block in node, in the page's own Russian words; the test reads the
words on it, what a screen reader calls each press and whether it can be pressed (scripts/_page_tree.py), never the code's attributes alone.

A saved build:
  * the row of its facts — the ID with the engine's mark and name, the version, the type, whether it ran with this model, a version the machine
    lacks, the address an engine answers at — and the link to the engine's parameters; what is not known says so, and what does not apply is absent;
  * one card: the versions of its engine on the machine when there are two or more, the newest first; the engine's note in every state it has;
    how the engine is changed;
  * «Change the engine» in each state of a saved build: what is said, which press stands there and what it does. «Stop» stands only where the
    press stops: never on a build that failed to start or is ready to, whose power switch starts it;
  * the path at the left says the same in one line; words with no ID in them are read whole;
  * the marks that come later draw the parts that changed, never the page whole: a wagon of the rack held at that moment is not lost (#694).

A new build:
  * the row says that no ID is picked, then the same facts with the ways to undo the pick; one line under it is the hint, the note of the engine
    picked, or why nothing can be picked — once, not on every tile;
  * a tile an engine, in the order the marks put its first ID; in it a button an ID, the newest version first, with the star beside it;
  * what a button is called: the number, the engine, the version, the type, the mark, that the machine lacks it, why it is shut; its hover ends with
    the engine's note (#52);
  * an engine that cannot be taken says why once on its tile, an ID of several by its number; the menu says it whole;
  * what a person who is not an administrator is not offered.

Run: python3 scripts/test_js_engine_step.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import emit  # noqa: E402
from _node import find_node, probe_args  # noqa: E402
from _page_tree import Tree  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const { LANG_KEY } = await import("../static/js/i18n-data.js");
localStorage.setItem(LANG_KEY, "ru");
const { initLanguage, t: words } = await import("../static/js/i18n.js");
await initLanguage();
const { setState, setTopology } = await import("../static/js/state.js");
const { MachineBuild } = await import("../static/js/machine-build.js");
const { AliasCatalogReader } = await import("../static/js/build-values.js");
const { ModelFitsReading } = await import("../static/js/model-fits.js");
const { CellDetails } = await import("../static/js/cell-details.js");

// What the controller answers, whole as it answers it: the registry's rows (/api/state), the engines' catalog (/api/launch-sets), the IDs of the
// engines (/api/aliases), the marks (/api/model-fits), the engines' notes (/api/model-notes).
const engine = (id, labelKey, icon, jobs, over = {}) => ({ id, labelKey, icon, editorTab: true, sharedPicker: "source", registered: true, package: "catalog", name: null, jobs, ...over });
const ENGINES = [engine("llama-server", "runnerLlama", "🦙", ["llm"]), engine("basalt", "runnerBasalt", "🌋", ["llm"]), engine("gr00t", "runnerGr00t", "🦾", ["robot-policy"]),
  engine("inferssd", "runnerInferssd", "💽", ["llm"], { noteKey: "runnerInferssdNote" }), engine("custom", "runnerCustom", "", [], { sharedPicker: "ignored" }),
  engine("ollama", "engineOllama", "🟠", ["llm"], { editorTab: false, engineCell: true, sharedPicker: "ignored" })];
const FAR = [{ hostId: "box", name: "studio" }];
const id = (number, engine, resolvedVersion, over = {}) => ({ number, rowId: `row-${number}`, name: null, engine, version: null, resolvedVersion, place: null, assemblies: 1, commands: 3,
  missingMachines: [], commandOffers: 0, reservedFlags: [], fromCommands: true, serviceFields: [], ...over });
const IDS = [id("E2", "llama-server", "v1.1.0", { missingMachines: FAR, name: "проба" }), id("E3", "llama-server", "v1.1.1"), id("E9", "inferssd", "v0.1.1"), id("E10", "gr00t", "n1.7-release-19-gd2b7e75"),
  id("E22", "basalt", "0.6.0"), id("E25", "custom", null), id("E33", "basalt", "0.8.0"),
  id("E34", "lineengine", "v0.2.20-poly.15", { name: "LineEngine v0.2.20-poly.15", ownLine: { refusal: null, modelField: "MODEL_FILE" } }), id("E21", "basalt", "0.10.0")];
const RAN = Date.UTC(new Date().getUTCFullYear(), 11, 21, 12) / 1000;
const LINE = { name: "Zeta-GGUF", files: ["Zeta-GGUF/acme/Q4/Zeta-Q4.gguf"], builds: [], launches: [], sizes: [], sources: [], shownJobs: ["llm"], window: {}, rated: true, mark: 0 };
const runners = { rows: ENGINES, gate: () => ({ ok: true }) };
setState({ runners: ENGINES, models: [], artifacts: [] });

/** The block of a saved build that stands on `number` of `engine`, its «Engine ID» step shown. `phase` and what the board gives for it are the
 *  board's (server-line.js): a stop while it works, a start while it does not. */
const saved = ({ number = "E33", runnerId = "basalt", runner = "Basalt", ownLine = null, phase = "running", motion = "", retry = 0, stop = true, launch = false, via = "", busy = false, planned = null,
                 marks = { E33: { source: "auto", at: RAN }, E22: { source: "manual", at: null } }, marksState = "read", ids = IDS, idsAsking = false, rows = ENGINES, catalog = ENGINES,
                 rated = true, admin = true, editing = null, version = null, read = "read", unread = false, look = () => {} } = {}) => {
  setTopology({ nodes: [{ id: "box", name: "studio" }] });
  Object.assign(AliasCatalogReader.PAGE, { data: ids && { ok: true, groups: [], aliases: [], roles: [], unread: 0, engineIds: ids.map((row) => (row.number === number && version ? { ...row, ...version } : row)) },
                                          asking: idsAsking ? new Promise(() => {}) : null });
  Object.assign(ModelFitsReading.PAGE, { fits: marksState === "read" ? { "Zeta-GGUF": marks } : null, state: marksState });
  const b = new MachineBuild();   // on the build's model already, as opening the build leaves it (MachineBuild `inspect`)
  Object.assign(b, { host: "box", model: LINE.name, inspected: "c1", engineCatalog: catalog, warnings: {}, read, admin: () => admin });
  b.panel.deps.admin = b.admin;
  if (busy || planned) b.plan = { on: !!planned, cellId: "c1", busy };
  b.nodes.set("c1", "engine");
  const cell = { runner, runnerId, motion, stop: stop ? 'data-node-cell-stop="box" data-cell-id="c1"' : "", stopTitle: "Остановить сервер", launch: launch ? 'data-node-cell-launch="box" data-cell-id="c1"' : "",
    playTitle: "Запустить сервер", quant: "Q4", details: new CellDetails({ key: "c1", name: "acme/Zeta-GGUF · Q4", runner: runnerId, via }) };
  const server = { cellId: "c1", engineId: number, phase, slotConfig: { RUNNER: runnerId, MODEL_FILE: LINE.files[0] }, ...(ownLine ? { ownLine } : {}), ...(retry ? { crash: { retryTry: retry } } : {}) };
  const line = { ...LINE, rated };
  look(b);
  return b.html(line, "box", { runners, cells: new Map([["c1", cell]]), canStart: !!planned?.fits, engineRows: rows, notes: { texts: {}, params: {}, comments: {}, unread, editing, limits: { comment: 1000 } },
    inspection: { id: "c1", name: line.name, line, server, cell, title: "acme/Zeta-GGUF · Q4", facts: { quant: "Q4", sets: "", verdict: "GPU 0" } } });
};
const noted = (note) => ENGINES.map((row) => (row.id === "basalt" ? { ...row, note } : row));

/** The block of a new build, its «Engine ID» step shown: `pick` the ID picked, `warnings` the engines blocked for a model (null: not read), `refused`
 *  the machine's gate by engine, `look` what the person does before the block is drawn. */
const MARKED = { E33: { source: "auto", at: RAN }, E22: { source: "manual", at: null } };
const opened = ({ pick = "", marks = MARKED, marksState = "read", ids = IDS, idsAsking = false, warnings = {}, read = "read", refused = {}, admin = true, rated = true, files = LINE.files, rows = ENGINES,
                 catalog = ENGINES, editing = null, starting = false, look = () => {} } = {}) => {
  setTopology({ nodes: [{ id: "box", name: "studio" }] });
  Object.assign(AliasCatalogReader.PAGE, { data: ids && { ok: true, groups: [], aliases: [], roles: [], unread: 0, engineIds: ids }, asking: idsAsking ? new Promise(() => {}) : null });
  Object.assign(ModelFitsReading.PAGE, { fits: marksState === "read" ? { "Zeta-GGUF": marks } : null, state: marksState });
  const b = new MachineBuild(), line = { ...LINE, rated, files };
  Object.assign(b, { host: "box", engineCatalog: catalog, warnings, read, admin: () => admin });
  b.panel.deps.admin = b.admin;
  const drawn = (now = rows) => b.html(line, "box", { runners: { rows: ENGINES, gate: (row) => (refused[row.id] ? { ok: false, reason: refused[row.id] } : { ok: true }) }, cells: new Map(), engineRows: now,
    notes: { texts: {}, params: {}, comments: {}, unread: false, editing, limits: { comment: 1000 } } });
  drawn();
  b.step = "engine";
  if (pick && !b.pick("engine", pick)) throw new Error(`${pick} is not picked`);
  if (starting) b.plan = { on: true, busy: true, cellId: "new" };
  look(b);
  return { b, drawn };
};
const draft = (over) => opened(over).drawn();
const HELD = words("engineGateLinked", { engine: "Basalt", version: "0.8.0" });
const unreviewed = (number) => IDS.map((row) => (row.number === number ? { ...row, ownLine: { refusal: "unreviewed", modelField: "MODEL_FILE" } } : row));
const boxed = (over = {}) => ({ model: "basalt", field: "engineNote", draft: "проверил на", ...over });
const INSIDE = { number: "", runnerId: "ollama", runner: "Ollama", marks: {} };
const E34 = { number: "E34", runnerId: "lineengine", runner: "", ownLine: { refusal: null, modelField: "MODEL_FILE" }, marks: {} };
// An engine the registry lacks has its note with its entry of the engines' catalog alone (engine_catalog.rs): an entry is there once somebody wrote one.
const LISTED = [...ENGINES, { id: "lineengine", name: "LineEngine", icon: "", registered: false, arguments: false, note: "Ставил сам.", comments: 0 }];
/** The note of `runner` written on the step of a new build that runs on ID `pick`: what is sent, what the box is answered, and the block after it. The
 *  controller keeps an entry's name and its note as they were sent, the note trimmed, and answers with the whole catalog; the registry's rows are
 *  read again after a save, with the notes of the engines it has. `now`: the catalog as another window has left it since this page read `catalog`. */
const written = async (runner, pick, catalog, { rows = ENGINES, now = catalog } = {}) => {
  const { b, drawn } = opened({ pick, catalog, rows }), sent = [];
  const answer = await b.writeEngineNote(runner, " Ставил сам. ", async (path, { method = "GET", body: entry } = {}) => {
    if (`${method} ${path}` === "GET /api/engine-catalog") return { ok: true, engines: now };
    if (`${method} ${path}` !== "POST /api/engine-catalog/put") throw new Error(`${method} ${path}`);
    sent.push(entry);
    const was = now.find((row) => row.id === entry.id) || { id: entry.id, icon: "", registered: false };
    return { ok: true, engines: [...now.filter((row) => row.id !== entry.id), { ...was, name: entry.name, note: entry.note.trim() }] };
  });
  return { sent, answer, html: drawn(rows.map((row) => (row.id === runner ? { ...row, note: answer.note } : row))) };
};

/** The same while the page has not read the engines' catalog: what it asks the controller for first answers with `catalog`, or does not answer (null). */
const writtenUnread = async (runner, pick, catalog) => {
  const asked = [], sent = [], { b } = opened({ pick, catalog: null, read: "failed" });
  const call = async (path, { method = "GET", body: entry } = {}) => {
    if (`${method} ${path}` === "POST /api/engine-catalog/put") {
      sent.push(entry);
      return { ok: true, engines: [{ id: entry.id, name: entry.name, note: entry.note }] };
    }
    asked.push(`${method} ${path}`);
    if (!catalog) throw new Error("offline");
    return { ok: true, engines: catalog };
  };
  const answer = await b.writeEngineNote(runner, "Ставил сам.", call).catch((why) => ({ refused: why.message }));
  return { asked, sent, answer };
};

const SCENES = {
  running: () => saved(),
  // The states of a saved build, each as the board tells it.
  starting: () => saved({ phase: "loading" }),
  stopping: () => saved({ motion: "stop" }),
  stopped: () => saved({ phase: "stopped", stop: false, launch: true }),
  broken: () => saved({ phase: "broken" }),
  retry: () => saved({ phase: "error", retry: 2 }),
  failed: () => saved({ phase: "error", stop: false, launch: true }),
  unknown: () => saved({ phase: "cooking" }),
  reserved: () => saved({ phase: "reserved", stop: false }),
  // Its place on the map asks for a start of its own: the power switch is ready, and what it does is a start.
  failedPlanned: () => saved({ phase: "error", stop: false, launch: true, planned: { fits: true } }),
  startMade: () => saved({ phase: "stopped", stop: false, launch: true, busy: true }),
  noStop: () => saved({ stop: false }),
  unknownNoStop: () => saved({ phase: "cooking", stop: false }),
  // The board gives its Stop and its Start whoever looks: the path's power is the one that does not (#753).
  viewer: () => saved({ admin: false }),
  viewerStopped: () => saved({ phase: "stopped", stop: false, launch: true, admin: false }),
  // Its model runs inside an engine next to it, which keeps its settings (#772): the page has no step to change them in.
  insideFailed: () => saved({ ...INSIDE, phase: "error", stop: false, launch: true }),
  insideReserved: () => saved({ ...INSIDE, phase: "reserved", stop: false }),
  insideRunning: () => saved(INSIDE),
  // The marks.
  marked: () => saved({ number: "E22" }),
  unmarked: () => saved({ marks: {} }),
  ranNoDay: () => saved({ marks: { E33: { source: "auto", at: null } } }),
  marksReading: () => saved({ marksState: "asking" }),
  marksUnread: () => saved({ marksState: "failed" }),
  rootFile: () => saved({ rated: false }),
  // The ID.
  one: () => saved({ number: "E3", runnerId: "llama-server", runner: "llama.cpp" }),
  own: () => saved({ number: "E2", runnerId: "llama-server", runner: "llama.cpp" }),
  far: () => saved({ version: { missingMachines: FAR } }),
  farAlone: () => saved({ ids: IDS.filter((row) => row.number !== "E22"), version: { missingMachines: FAR } }),
  long: () => saved({ number: "E10", runnerId: "gr00t", runner: "GR00T", marks: {} }),
  bare: () => saved({ number: "E25", runnerId: "custom", runner: "Своя команда", marks: {} }),
  nothing: () => saved({ number: "", runnerId: "", runner: "" }),
  idsReading: () => saved({ ids: null, idsAsking: true }),
  idsUnread: () => saved({ ids: null }),
  via: () => saved({ via: "127.0.0.1:11434" }),
  renamed: () => saved({ catalog: ENGINES.map((row) => (row.id === "basalt" ? { ...row, name: "Мой Basalt" } : row)) }),
  ownLine: () => saved(E34),
  ownLineUnread: () => saved({ ...E34, ids: null }),
  ownLineGone: () => saved({ ...E34, ids: IDS.filter((row) => row.number !== "E34") }),
  // Its record still names the engine it stood on before: the number of its ID says what it runs on, not that.
  ownLineOther: () => saved({ ...E34, runnerId: "llama-server", runner: "llama.cpp" }),
  ownLineOtherUnread: () => saved({ ...E34, runnerId: "llama-server", runner: "llama.cpp", ids: null }),
  ownLineNoted: () => saved({ ...E34, catalog: LISTED }),
  // The note.
  noted: () => saved({ rows: noted("Проверил на <Q4>.\nФлаг не ставить.") }),
  notesReading: () => saved({ rows: null }),
  notesUnread: () => saved({ rows: null, unread: true }),
  // The engines' catalog is not read: an engine the registry lacks has its note there alone, and nobody knows whether it has one.
  ownLineReading: () => saved({ ...E34, catalog: null, read: "asking" }),
  ownLineCatalogUnread: () => saved({ ...E34, catalog: null, read: "failed" }),
  notedCatalogUnread: () => saved({ rows: noted("Проверил."), catalog: null, read: "failed" }),
  emptyCatalogUnread: () => saved({ catalog: null, read: "failed" }),
  about: () => saved({ number: "E9", runnerId: "inferssd", runner: "InferSSD", marks: {} }),
  aboutViewer: () => saved({ number: "E9", runnerId: "inferssd", runner: "InferSSD", marks: {}, admin: false }),
  notedViewer: () => saved({ rows: noted("Проверил."), admin: false }),
  box: () => saved({ editing: boxed() }),
  boxNoted: () => saved({ rows: noted("Проверил."), editing: boxed({ draft: "Проверил." }) }),
  saving: () => saved({ editing: boxed({ saving: true }) }),
};
const DRAFTS = {
  fresh: () => draft(),
  noMarks: () => draft({ marks: {} }),
  marksReading: () => draft({ marksState: "asking" }),
  marksUnread: () => draft({ marksState: "failed" }),
  rootFile: () => draft({ rated: false }),
  noFiles: () => draft({ files: [] }),
  idsReading: () => draft({ ids: null, idsAsking: true }),
  idsUnread: () => draft({ ids: null }),
  // An engine picked: marked, of another version on the machine, one that picks its model itself, one of its own line, one with a description.
  picked: () => draft({ pick: "E33" }),
  pickedFar: () => draft({ pick: "E2" }),
  pickedOwnModel: () => draft({ pick: "E25" }),
  pickedLine: () => draft({ pick: "E34" }),
  pickedLineNoted: () => draft({ pick: "E34", catalog: LISTED }),
  about: () => draft({ pick: "E9" }),
  aboutOpen: () => draft({ pick: "E9", look: (b) => b.ids.openNote("inferssd") }),
  aboutOther: () => draft({ pick: "E9", look: (b) => b.ids.openNote("basalt") }),
  noted: () => draft({ pick: "E33", rows: noted("Проверил на <Q4>.\nФлаг не ставить.") }),
  notedOpen: () => draft({ pick: "E33", rows: noted("Проверил на <Q4>.\nФлаг не ставить."), look: (b) => b.ids.openNote("basalt") }),
  notedViewer: () => draft({ pick: "E33", rows: noted("Проверил."), admin: false }),
  notesReading: () => draft({ pick: "E33", rows: null }),
  box: () => draft({ pick: "E33", editing: boxed() }),
  hover: () => draft({ rows: noted("Проверил на <Q4>.\nФлаг не ставить.") }),
  renamed: () => draft({ catalog: ENGINES.map((row) => (row.id === "basalt" ? { ...row, name: "Мой Basalt" } : row)) }),
  // The engines blocked for the model: not read yet, not read, one of them.
  choicesReading: () => draft({ warnings: null, read: "asking" }),
  choicesUnread: () => draft({ warnings: null, read: "failed" }),
  blocked: () => draft({ warnings: { "Zeta-GGUF": { "llama-server": true } } }),
  blockedViewer: () => draft({ warnings: { "Zeta-GGUF": { "llama-server": true } }, admin: false }),
  // What else cannot be taken: a whole engine, one ID of several.
  refused: () => draft({ refused: { basalt: HELD } }),
  refusedOne: () => draft({ ids: unreviewed("E33") }),
  viewer: () => draft({ admin: false }),
  locked: () => draft({ pick: "E33", look: (b) => b.assembly.fix({ fields: {} }) }),
  starting: () => draft({ pick: "E33", starting: true }),
  onHost: () => draft({ look: (b) => b.ids.grid.choose("host") }),
  // An ID marked for the model whose version the machine lacks: seen with its engine's other ID, and hidden by the filter.
  markedFar: () => draft({ marks: { ...MARKED, E2: { source: "manual", at: null } } }),
  markedFarOnHost: () => draft({ marks: { ...MARKED, E2: { source: "manual", at: null } }, look: (b) => b.ids.grid.choose("host") }),
  marked: () => draft({ look: (b) => b.ids.grid.choose("fit") }),
  found: () => draft({ look: (b) => b.ids.grid.search("e33") }),
  foundNone: () => draft({ look: (b) => b.ids.grid.search("zzz") }),
  // Two IDs of an engine nobody knows, each with a name of its own.
  twoLines: () => draft({ ids: [...IDS, id("E35", "lineengine", "v0.2.21", { name: "запасной", ownLine: { refusal: null, modelField: "MODEL_FILE" } })] }),
};
/** The drawings the page is asked for once the marks are answered (`get`) while a saved build is shown with its rack: «parts», or «whole» — that one
 *  writes the rack's wagons anew, and a press begun on one is lost (issue #694). */
const marksCome = async (get) => {
  const drawings = [];
  ModelFitsReading.PAGE.get = get;
  saved({ marksState: "", look: (b) => Object.assign(b, { bound: true, train: {}, redraw: () => drawings.push("whole"), patch: () => drawings.push("parts") }) });
  for (let i = 0; i < 6; i += 1) await new Promise((done) => setImmediate(done));
  return drawings;
};
const MARKS = { read: await marksCome(async () => ({ ok: true, fits: {} })), refused: await marksCome(async () => { throw new Error("offline"); }) };
const RENAMED = ENGINES.map((row) => (row.id === "basalt" ? { ...row, name: "Мой Basalt" } : row));
const WRITTEN = { unknown: await written("lineengine", "E34", ENGINES), renamed: await written("basalt", "E33", RENAMED), renamedSince: await written("basalt", "E33", ENGINES, { now: RENAMED }) };
const UNREAD = { listed: await writtenUnread("lineengine", "E34", LISTED.map((row) => (row.id === "lineengine" ? { ...row, name: "Мой движок" } : row))), renamed: await writtenUnread("basalt", "E33", RENAMED),
                 offline: await writtenUnread("lineengine", "E34", null) };
""" + emit("({ ...Object.fromEntries(Object.entries({ saved: SCENES, draft: DRAFTS }).map(([kind, scenes]) => [kind, Object.fromEntries(Object.entries(scenes).map(([name, draw]) => [name, draw()]))])), written: WRITTEN, unread: UNREAD, marks: MARKS })")


class Step:
    """The step of one scene: its facts, the parts of its card, its presses, and what the path says at the left."""

    def __init__(self, html):
        page = Tree.of(html)
        self.path, self.stage = page.one("machine-build-step", "engine"), page.one("machine-build-stage")
        assert self.stage["data-t-id"] == "engine", self.stage
        self.row = self.stage.one("machine-build-engine-facts")

    @property
    def facts(self):
        """Caption → the words under it, in the order they stand."""
        return [(fact.tags("dt")[0].says, fact.tags("dd")[0].says) for fact in self.row.all("machine-build-fact")]

    def fact(self, key):
        return self.row.one("machine-build-fact", key)

    @property
    def parts(self):
        return [part for part in self.stage.one("machine-build-engine-card").children if part.tag == "section"]

    @property
    def heads(self):
        """The parts by the words they are headed with."""
        return [part.tags("b")[0].says for part in self.parts]

    def part(self, head):
        found = [part for part in self.parts if part.tags("b")[0].says == head]
        assert len(found) == 1, (head, self.heads)
        return found[0]

    @property
    def change(self):
        """«Сменить движок»: its words, and each press with what it is, whether it is shut, and its hover."""
        part = self.part("Сменить движок")
        return part.one("machine-build-change-words").says, {press.says: press for press in part.tags("button")}

    @property
    def versions(self):
        return [one.says for one in self.part("Версии Basalt на studio").all("machine-build-version")]


class Saved:
    """What the step says of a saved build, scene by scene."""

    STOP = {"data-node-cell-stop": "box", "data-cell-id": "c1"}
    #: Each state of a saved build: what «Change the engine» says, whether «Stop» stands there, whether the lock may be released.
    STATES = {
        "running": ("сначала остановите сборку, потом снимите фиксацию", True, False),
        "starting": ("сборка запускается: остановите её, потом снимите фиксацию", True, False),
        "stopping": ("сборка останавливается: дождитесь, потом снимите фиксацию", False, False),
        "stopped": ("снимите фиксацию, сборка откроется черновиком", False, True),
        "broken": ("сборка не отвечает: остановите её, потом снимите фиксацию", True, False),
        "retry": ("сборка ждёт повтора: остановите её, потом снимите фиксацию", True, False),
        "failed": ("сборка не запустилась, изменить её можно в шаге «Настройки»", False, False),
        "unknown": ("состояние сборки неизвестно: остановите её, потом снимите фиксацию", True, False),
        "reserved": ("изменить сборку можно в шаге «Настройки»", False, False),
        "failedPlanned": ("изменить сборку можно в шаге «Настройки»", False, False),
        "startMade": ("сборка запускается: остановите её, потом снимите фиксацию", False, False),
        "noStop": ("сначала остановите сборку, потом снимите фиксацию", False, False),
        "unknownNoStop": ("состояние сборки неизвестно: остановите её, потом снимите фиксацию", False, False),
        "viewer": ("сначала остановите сборку, потом снимите фиксацию", False, False),
        "viewerStopped": ("снимите фиксацию, сборка откроется черновиком", False, True),
        "insideFailed": ("Настройки этой сборки держит движок. Менять их здесь нельзя.", False, False),
        "insideReserved": ("Настройки этой сборки держит движок. Менять их здесь нельзя.", False, False),
        "insideRunning": ("сначала остановите сборку, потом снимите фиксацию", True, False),
    }

    #: What the lock itself says while it is shut: that the saved build is edited in its settings, that its engine keeps them, or that its start is being made.
    SAVED, LOCK = "Сборка сохранена. Изменить её можно во вкладке «Настройки».", {"startMade": "Дождитесь завершения текущего действия",
                                                                                 "insideRunning": "Настройки этой сборки держит движок. Менять их здесь нельзя."}

    def __init__(self, scenes, marks):
        self.at = {name: Step(html) for name, html in scenes.items()}
        self.marks = marks

    def facts(self):
        at = self.at
        assert at["running"].facts == [("Айдишник движка", "E33 🌋 Basalt"), ("Версия", "0.8.0"), ("Тип", "LLM"), ("С этой моделью", "⟦done⟧ запускалась 21.12")], at["running"].facts
        assert at["marked"].facts[-1] == ("С этой моделью", "⟦favorite⟧ отмечен") and at["marked"].facts[0][1] == "E22 🌋 Basalt", at["marked"].facts
        assert at["unmarked"].facts[-1] == ("С этой моделью", "не отмечен"), at["unmarked"].facts
        assert at["ranNoDay"].facts[-1] == ("С этой моделью", "⟦done⟧ запускалась"), at["ranNoDay"].facts
        # Not known is not «not marked»; a file that lies straight in the library has no marks at all.
        assert at["marksReading"].facts[-1] == ("С этой моделью", "читаем…") and at["marksUnread"].facts[-1] == ("С этой моделью", "не прочитано"), (at["marksReading"].facts, at["marksUnread"].facts)
        assert [word for word, _ in at["rootFile"].facts] == ["Айдишник движка", "Версия", "Тип"], at["rootFile"].facts
        # The engine that picks its model itself; an ID with no version has no fact of one.
        assert at["bare"].facts == [("Айдишник движка", "E25 Своя команда"), ("Модель", "выбирает сам")], at["bare"].facts
        assert at["bare"].fact("model")["title"] == "Этот движок выбирает модель сам, а не использует файл из этой библиотеки.", at["bare"].fact("model").attrs
        assert at["long"].facts[1:3] == [("Версия", "n1.7-release-19-gd2b7e75"), ("Тип", "картинки → действия робота")], at["long"].facts
        assert at["long"].fact("version")["title"] == "n1.7-release-19-gd2b7e75", "a long version is whole in its hover"
        assert at["own"].facts[:2] == [("Айдишник движка", "E2 · проба 🦙 llama.cpp"), ("Версия", "v1.1.0")], at["own"].facts
        # The machine lacks the version: its own fact, named as the board names the machine.
        assert at["far"].facts[3:4] == [("На studio", "версии нет")] and at["own"].facts[3:4] == [("На studio", "версии нет")], (at["far"].facts, at["own"].facts)
        assert not [word for word, _ in at["running"].facts if word == "На studio"], "negative: a version the machine has"
        tones = {(name, key): at[name].fact(key)["class"].split() for name, key in (("far", "host"), ("running", "fit"), ("marked", "fit"), ("bare", "model"), ("running", "engine"))}
        assert tones == {("far", "host"): ["is-bad"], ("running", "fit"): ["is-good"], ("marked", "fit"): [], ("bare", "model"): ["is-warn"], ("running", "engine"): []}, tones
        assert at["via"].facts[-1] == ("Адрес", "127.0.0.1:11434"), at["via"].facts
        assert at["renamed"].facts[0][1] == "E33 🌋 Мой Basalt" and at["renamed"].heads[0] == "Версии Мой Basalt на studio", "the owner's own name of the engine"
        # No ID, no list of them.
        assert at["nothing"].facts == [("Айдишник движка", "не сказано")] and at["nothing"].heads == ["Сменить движок"], (at["nothing"].facts, at["nothing"].heads)
        assert not at["nothing"].row.tags("a"), "negative: no engine, no page of its parameters"
        for name, words, state in (("idsReading", "читаем…", "reading"), ("idsUnread", "не прочитано", "unread")):
            assert at[name].facts == [("Айдишник движка", "🌋 Basalt"), ("Версия", words), ("Тип", "LLM"), ("С этой моделью", words)], at[name].facts
            assert at[name].fact("version")["data-t-state"] == state and at[name].heads == ["Заметка о движке", "Сменить движок"], at[name].heads
        # An engine of its own line, which neither the registry nor the catalog knows: named by its ID's own name, once the list is read.
        assert at["ownLine"].facts == [("Айдишник движка", "E34 LineEngine"), ("Версия", "v0.2.20-poly.15"), ("С этой моделью", "не отмечен")], at["ownLine"].facts
        assert at["ownLineUnread"].facts == [("Айдишник движка", "E34"), ("Версия", "не прочитано"), ("С этой моделью", "не прочитано")], at["ownLineUnread"].facts
        assert at["ownLineGone"].facts == [("Айдишник движка", "E34")], at["ownLineGone"].facts
        for name in ("ownLine", "ownLineUnread"):
            other = name.replace("Line", "LineOther")
            assert at[other].facts == at[name].facts and at[other].path.says == at[name].path.says, (other, at[other].facts, at[other].path.says)
        for name, step in at.items():
            for link in step.row.tags("a"):
                assert link.says == "⟦params⟧ На /params" and link["title"] == "Параметры движка на странице /params" and "data-launch-catalog" in link.attrs and "target" not in link.attrs, (name, link.attrs)
        assert {name: at[name].row.tags("a")[0]["href"] for name in ("running", "own", "ownLine", "idsUnread")} == {
            "running": "/params?engine=basalt", "own": "/params?engine=llama-server", "ownLine": "/params?engine=lineengine", "idsUnread": "/params?engine=basalt"}

    def versions(self):
        at = self.at
        assert at["running"].versions == ["E21 0.10.0", "E33 0.8.0 эта сборка", "E22 0.6.0"], at["running"].versions
        assert at["marked"].versions == ["E21 0.10.0", "E33 0.8.0", "E22 0.6.0 эта сборка"], at["marked"].versions
        shown = at["running"].part("Версии Basalt на studio")
        assert not shown.tags("button") and not shown.tags("a"), "the other versions are seen, not pressed"
        # The build's own version is not on the machine: the two that are stay, and none of them is this build's; one alone is no list.
        assert at["far"].versions == ["E21 0.10.0", "E22 0.6.0"], at["far"].versions
        for name in ("one", "own", "farAlone", "long", "bare", "ownLine", "idsUnread"):
            assert not [head for head in at[name].heads if head.startswith("Версии")], (name, at[name].heads)

    def note(self):
        at, head = self.at, "Заметка о движке"
        empty = at["running"].part(head)
        assert empty.says == "⟦note⟧ Заметка о движке не добавлена ⟦add⟧ Добавить", empty.says
        assert empty.tags("button")[0].name == "Заметка о движке: Добавить", empty.tags("button")[0].attrs
        said = at["noted"].part(head)
        assert [line.says for line in said.tags("p")] == ["Проверил на <Q4>.", "Флаг не ставить."], said.says
        assert [(press.name, press["title"]) for press in said.tags("button")] == [("Заметка о движке: изменить", "Заметка о движке: изменить")], said.says
        reading = at["notesReading"].part(head)
        assert reading.says == "⟦note⟧ Заметка о движке Читаем описание движка…" and not reading.tags("button"), reading.says
        # Not read is no «not added» (issue #772): a box opened empty over a note nobody read is saved over it. A note the registry's row has is known without the catalog.
        for name, words in (("notesUnread", "Не удалось прочитать описание движка."), ("ownLineReading", "Читаем описание движка…"), ("ownLineCatalogUnread", "Не удалось прочитать описание движка.")):
            unread = at[name].part(head)
            assert unread.says == f"⟦note⟧ Заметка о движке {words}" and not unread.tags("button"), (name, unread.says)
        assert [line.says for line in at["notedCatalogUnread"].part(head).tags("p")] == ["Проверил."] and at["notedCatalogUnread"].part(head).tags("button"), at["notedCatalogUnread"].part(head).says
        assert at["emptyCatalogUnread"].part(head).says == empty.says, at["emptyCatalogUnread"].part(head).says
        about = at["about"].part("Описание движка")
        assert about.tags("p")[0].says.startswith("Форк сервера llama.cpp") and len(about.tags("p")) > 3 and [press.says for press in about.tags("button")] == ["⟦add⟧ Добавить заметку"], about.says
        for name in ("box", "boxNoted", "saving"):
            box = at[name].part(head).tags("textarea")[0]
            assert (box["maxlength"], box["aria-label"], box["placeholder"]) == ("1000", head, "Одна заметка на все версии движка. Видна при наведении на движок."), box.attrs
            assert box.says == ("Проверил." if name == "boxNoted" else "проверил на"), box.says
            assert [(press.says, press.shut) for press in at[name].part(head).tags("button")] == [("Сохранить", name == "saving"), ("Отмена", False)], name
        # A person who may not write it is offered nothing to write.
        assert at["viewer"].part(head).says == "⟦note⟧ Заметка о движке не добавлена"
        for name, word in (("viewer", head), ("notedViewer", head), ("aboutViewer", "Описание движка")):
            assert not at[name].part(word).tags("button"), name
        assert at["notedViewer"].part(head).tags("p")[0].says == "Проверил."
        # The registry has no row of an engine only its ID names: its note is read where it is kept, with its entry of the engines' catalog.
        listed = at["ownLineNoted"]
        assert [line.says for line in listed.part(head).tags("p")] == ["Ставил сам."] and listed.part(head).tags("button")[0].name == "Заметка о движке: изменить", listed.part(head).says
        assert (listed.facts, listed.path.says) == (at["ownLine"].facts, at["ownLine"].path.says), ("and the engine is called as it was", listed.facts, listed.path.says)

    def change(self):
        for name, (words, stops, frees) in self.STATES.items():
            said, presses = self.at[name].change
            assert said == words, (name, said)
            assert list(presses) == (["Остановить"] if stops else []) + ["Снять фиксацию"], (name, list(presses))
            if stops:
                stop = presses["Остановить"]
                assert not stop.shut and {attr: stop[attr] for attr in self.STOP} == self.STOP and "Остановить сервер" in stop["title"], (name, stop.attrs)
                assert "is-on" not in stop["class"].split(), (name, "it is called by what it does, and wears no light of the switch", stop["class"])
            assert "data-node-cell-launch" not in "".join(" ".join(press.attrs) for press in presses.values()), f"{name}: no press of this part starts the build"
            free = presses["Снять фиксацию"]
            assert free.shut is not frees and ("data-build-fix" in free.attrs) is frees, (name, free.attrs)
            why = "Снять фиксацию сборки" if frees else f"{words}\n{self.LOCK.get(name, self.SAVED)}" if words.endswith("снимите фиксацию") else words
            assert free["title"].endswith(why), (name, "a shut press says why, an open one what it does", free["title"])
        assert all("тумблер" not in step.stage.says for step in self.at.values()), "the line over the step that named the two switches is gone"

    def path(self):
        words = {name: step.path.tags("strong")[0] for name, step in self.at.items()}
        for name, said in {"running": "E33 · Basalt 0.8.0", "own": "E2 · проба · llama.cpp v1.1.0", "long": "E10 · GR00T n1.7-release-19-gd2b7e75", "bare": "E25 · Своя команда без версии",
                           "ownLine": "E34 · LineEngine v0.2.20-poly.15", "ownLineUnread": "E34", "ownLineGone": "E34", "renamed": "E33 · Мой Basalt 0.8.0"}.items():
            assert words[name].says == said and "launch-path-line" in words[name]["class"], (name, words[name])
            assert self.at[name].path["title"] == f"1 · Айдишник движка · {said}", self.at[name].path.attrs
        # No number in them: words to read, not a name — whole, on two lines when they need them.
        for name, said in {"nothing": "не сказано", "idsUnread": "Basalt"}.items():
            assert words[name].says == said and "launch-path-line" not in words[name]["class"], (name, words[name])

    def steady(self):
        """The step asks for the marks (#748): when they come, or are refused, the parts that changed are drawn, and a wagon held stays under the hand."""
        assert self.marks == {"read": ["parts"], "refused": ["parts"]}, self.marks


class Tile:
    """An engine's tile: what it is called, the words at its right, its IDs' buttons and their stars, and its menu."""

    def __init__(self, drawn):
        self.node, self.name, self.state = drawn, drawn["aria-label"], drawn["data-t-state"]
        assert drawn["role"] == "group", drawn.attrs

    @property
    def words(self):
        """Its engine, and what stands at the right."""
        return self.node.one("engine-tile-name").says, " ".join(one.says for one in self.node.all("engine-tile-said"))

    @property
    def buttons(self):
        return {one["data-build-key"]: one for one in self.node.all("machine-build-card")}

    @property
    def versions(self):
        return [one.says for one in self.buttons.values()]

    @property
    def seen(self):
        """The IDs that are not hidden by the search."""
        return [key for key, one in self.buttons.items() if not one.parent.hidden]

    @property
    def stars(self):
        return {one["data-t-id"].split(":")[1]: one for one in self.node.all("model-fit-star")}

    @property
    def menu(self):
        """The presses of its «⋯», by their words — the menu is hidden while it is shut."""
        return menu_of(self.node)


def menu_of(node):
    """The «⋯» of `node`: what it is called, its items by their words, and its note — read as they are once it is opened."""
    lists = [one for one in node.walk() if one["role"] == "menu"]
    if not lists:
        return None
    assert len(lists) == 1 and lists[0].hidden, "one menu, shut until it is asked for"
    shut = lists[0].attrs.pop("hidden")
    toggle = [one for one in lists[0].parent.walk() if one["aria-haspopup"] == "menu"][0]
    menu = {"called": toggle.name, "items": {one.says: one for one in lists[0].walk() if one["role"] == "menuitem"}, "note": " ".join(one.says for one in lists[0].tags("p"))}
    lists[0].attrs["hidden"] = shut
    return menu


class Draft:
    """What the step says of a new build, scene by scene."""

    TILES = [("Basalt", "LLM", ["E21 0.10.0", "E33 0.8.0 ⟦done⟧ 21.12", "E22 0.6.0"]), ("llama.cpp", "LLM", ["E3 v1.1.1", "E2 · проба v1.1.0"]), ("InferSSD", "LLM", ["E9 v0.1.1"]),
             ("GR00T", "картинки → действия робота", ["E10 n1.7-release-19-gd2b7e75"]), ("LineEngine", "", ["E34 v0.2.20-poly.15"]), ("Своя команда", "модель своя", ["E25 без версии"])]
    OWN = "Этот движок выбирает модель сам, а не использует файл из этой библиотеки."

    def __init__(self, scenes, wrote, blind):
        self.at, self.wrote, self.blind = {name: Step(html) for name, html in scenes.items()}, wrote, blind

    def tiles(self, name):
        return {tile.name: tile for tile in map(Tile, self.at[name].stage.all("engine-tile"))}

    def line(self, name):
        """The one line over the search: its words, and its presses."""
        part = self.at[name].parts[0]
        assert not part.all("fit-grid"), (name, "the line is a part of its own", self.at[name].parts)
        return part

    def facts(self):
        at = self.at
        for name in ("fresh", "noMarks", "blocked", "choicesUnread", "viewer", "idsUnread"):
            assert at[name].facts == [("Айдишник движка", "не выбран")] and not at[name].row.tags("a") and not at[name].row.tags("button"), (name, at[name].facts, at[name].row)
        assert at["fresh"].fact("engine")["data-t-state"] == "none", at["fresh"].fact("engine").attrs
        assert at["picked"].facts == [("Айдишник движка", "E33 🌋 Basalt"), ("Версия", "0.8.0"), ("Тип", "LLM"), ("С этой моделью", "⟦done⟧ запускалась 21.12")], at["picked"].facts
        assert at["pickedFar"].facts == [("Айдишник движка", "E2 · проба 🦙 llama.cpp"), ("Версия", "v1.1.0"), ("Тип", "LLM"), ("На studio", "версии нет"), ("С этой моделью", "не отмечен")], at["pickedFar"].facts
        assert at["pickedOwnModel"].facts == [("Айдишник движка", "E25 Своя команда"), ("Модель", "выбирает сам")], at["pickedOwnModel"].facts
        assert at["pickedLine"].facts[:2] == [("Айдишник движка", "E34 LineEngine"), ("Версия", "v0.2.20-poly.15")], at["pickedLine"].facts
        assert at["renamed"].facts == at["fresh"].facts and at["picked"].path.says.startswith("1 · Айдишник движка E33 · Basalt 0.8.0"), at["picked"].path.says
        assert "Выбрать айдишник движка" in at["fresh"].path.says and "launch-path-line" not in at["fresh"].path.tags("strong")[0]["class"], "words with no ID are read whole"
        # What stands at the row's end once an ID is picked.
        row = at["picked"].row
        assert [link["href"] for link in row.tags("a")] == ["/params?engine=basalt"] and row.tags("a")[0].says == "⟦params⟧ На /params" and "data-launch-catalog" in row.tags("a")[0].attrs, row
        assert row.one("machine-build-empty", "engine").says == "⟦close⟧ Убрать выбор" and row.one("machine-build-empty", "engine")["data-build-empty"] == "engine", row
        more = menu_of(row)
        assert more["called"] == "Действия: Basalt" and list(more["items"]) == ["⟦blocked⟧ Заблокировать для модели"] and more["items"]["⟦blocked⟧ Заблокировать для модели"]["data-launch-warning"] == "basalt", more
        # An engine no block is kept of, a person who may not block; a launch that is locked, or starts, has nothing to undo.
        assert menu_of(at["pickedLine"].row) is None and at["pickedLine"].row.one("machine-build-empty", "engine"), at["pickedLine"].row
        assert menu_of(at["notedViewer"].row) is None and at["notedViewer"].row.one("machine-build-empty", "engine"), at["notedViewer"].row
        for name in ("locked", "starting"):
            assert at[name].facts == at["picked"].facts and not at[name].row.all("machine-build-empty"), (name, at[name].row)

    def hint(self):
        """The one line over the search, in every state it has."""
        said = {name: self.line(name).says for name in ("fresh", "noMarks", "marksReading", "marksUnread", "rootFile", "viewer", "blocked", "choicesReading", "choicesUnread")}
        marked, any_ = "Отмеченные для модели стоят первыми, выбрать можно любой.", "Выбрать можно любой айдишник."
        assert said == {"fresh": marked, "viewer": marked, "blocked": marked, "noMarks": "Отметок пока нет, выбрать можно любой. После удачного старта Караван отметит айдишник сам.",
                        # Not read is not «no marks», and a file straight in the library is never marked.
                        "marksReading": any_, "marksUnread": any_, "rootFile": any_,
                        "choicesReading": "Читаются разрешения движков для модели…", "choicesUnread": "Разрешения движков не прочитаны. Попробовать снова"}, said
        again = self.line("choicesUnread").tags("button")
        assert len(again) == 1 and "data-launch-retry" in again[0].attrs and not self.line("choicesReading").tags("button"), again
        assert self.line("locked").says == "Сборка зафиксирована: чтобы её менять, снимите фиксацию тумблером «Зафиксировать»." and not self.line("locked").tags("button"), self.line("locked").says

    def note(self):
        """The note of the engine picked stands in that line, cut to one; whole when it is asked for, and the page remembers that."""
        head, about = "Заметка о движке", self.line("about")
        assert self.line("picked").says == "⟦note⟧ Заметка о движке не добавлена ⟦add⟧ Добавить", self.line("picked").says
        assert about.says.startswith("⟦note⟧ Описание движка Форк сервера llama.cpp") and about.says.endswith("Показать всё") and "Первый старт меряет машину." in about.says, about.says
        assert not about.tags("p") and [(press.says, press["aria-expanded"]) for press in about.tags("button")] == [("Показать всё", "false")], about
        whole = self.line("aboutOpen")
        assert len(whole.tags("p")) > 3 and [press.says for press in whole.tags("button")] == ["⟦add⟧ Добавить заметку", "Свернуть"] and whole.tags("button")[1]["aria-expanded"] == "true", whole
        assert self.line("aboutOther").says == about.says, "the note of another engine that was opened opens nothing here"
        noted = self.line("noted")
        assert noted.says == "⟦note⟧ Заметка о движке Проверил на <Q4>. Флаг не ставить. Показать всё ⟦edit⟧" and noted.tags("button")[1].name == "Заметка о движке: изменить", noted.says
        opened = self.line("notedOpen")
        assert [line.says for line in opened.tags("p")] == ["Проверил на <Q4>.", "Флаг не ставить."] and [press.name for press in opened.tags("button")] == ["Заметка о движке: изменить", "Свернуть"], opened
        assert [press.says for press in self.line("notedViewer").tags("button")] == ["Показать всё"], self.line("notedViewer")
        assert self.line("notesReading").says == "⟦note⟧ Заметка о движке Читаем описание движка…" and not self.line("notesReading").tags("button"), self.line("notesReading")
        box = self.line("box").tags("textarea")[0]
        assert (box["maxlength"], box["aria-label"], box.says) == ("1000", head, "проверил на"), box.attrs
        assert self.line("pickedLineNoted").says == "⟦note⟧ Заметка о движке Ставил сам. Показать всё ⟦edit⟧", self.line("pickedLineNoted").says

    def written(self):
        """A note written is seen at once, and changes no engine's name: an entry of the catalog states its name with its note, and the name is the one it has now,
        not the one this page read before another window changed it (issue #772)."""
        said = {name: (one["sent"], one["answer"], Step(one["html"])) for name, one in self.wrote.items()}
        assert {name: (sent, answer) for name, (sent, answer, _) in said.items()} == {
            "unknown": ([{"id": "lineengine", "name": "LineEngine", "note": " Ставил сам. "}], {"ok": True, "note": "Ставил сам."}),
            **{name: ([{"id": "basalt", "name": "Мой Basalt", "note": " Ставил сам. "}], {"ok": True, "note": "Ставил сам."}) for name in ("renamed", "renamedSince")}}, said
        for name, engine, versions in (("unknown", "LineEngine", ["E34 v0.2.20-poly.15"]), *((name, "Мой Basalt", ["E21 0.10.0", "E33 0.8.0 ⟦done⟧ 21.12", "E22 0.6.0"]) for name in ("renamed", "renamedSince"))):
            step = said[name][2]
            tile = next(tile for tile in map(Tile, step.stage.all("engine-tile")) if tile.name == engine)
            assert (tile.versions, step.parts[0].says) == (versions, "⟦note⟧ Заметка о движке Ставил сам. Показать всё ⟦edit⟧"), (name, tile.versions, step.parts[0].says)

    def unread(self):
        """A note is written with the engine's name, and a name nobody read would be written over (issue #772): the page asks for the catalog first, and sends nothing where it does not come."""
        note, asked = "Ставил сам.", ["GET /api/engine-catalog"]
        assert self.blind == {
            "listed": {"asked": asked, "sent": [{"id": "lineengine", "name": "Мой движок", "note": note}], "answer": {"ok": True, "note": note}},
            "renamed": {"asked": asked, "sent": [{"id": "basalt", "name": "Мой Basalt", "note": note}], "answer": {"ok": True, "note": note}},
            "offline": {"asked": asked, "sent": [], "answer": {"refused": "Заметка не сохранена: не удалось прочитать список движков. Попробуйте ещё раз."}}}, self.blind

    def grid(self):
        """A tile an engine, a button an ID."""
        tiles = self.tiles("fresh")
        assert [(name, tile.words[1], tile.versions) for name, tile in tiles.items()] == self.TILES, [(name, tile.words[1], tile.versions) for name, tile in tiles.items()]
        assert [tile.words[0] for tile in tiles.values()] == ["🌋 Basalt", "🦙 llama.cpp", "💽 InferSSD", "🦾 GR00T", "LineEngine", "Своя команда"], "an engine with no icon has no empty place"
        assert list(self.tiles("noMarks")) == ["llama.cpp", "InferSSD", "GR00T", "Basalt", "LineEngine", "Своя команда"], ("by the first ID of each in the order of the marks", list(self.tiles("noMarks")))
        assert self.tiles("noMarks")["Basalt"].versions == ["E21 0.10.0", "E33 0.8.0", "E22 0.6.0"], self.tiles("noMarks")["Basalt"].versions
        for name in ("picked", "pickedFar", "aboutOpen", "blocked", "choicesUnread", "refused", "viewer", "locked"):
            assert [(tile.name, tile.versions) for tile in self.tiles(name).values()] == [(tile, versions) for tile, _, versions in self.TILES], (name, "nothing that is picked, blocked or refused moves a tile")
        marked = {tile.name: ("is-fit" in tile.node["class"].split(), [key for key, one in tile.buttons.items() if "is-fit" in one["class"].split()]) for tile in tiles.values()}
        assert marked == {"Basalt": (True, ["E33", "E22"]), **{tile: (False, []) for tile, _, _ in self.TILES[1:]}}, marked
        assert [key for tile in tiles.values() for key, one in tile.buttons.items() if "is-off" in one["class"].split()] == ["E2"], "a version the machine lacks: E25 has none, so nothing is known to be missing"
        page = self.at["fresh"].stage
        assert "не отмечен" not in page.says and "Можно выбрать" not in page.says and "Показать значения" not in page.says, page.says
        assert {name: list(self.tiles(name)["LineEngine"].versions) for name in ("fresh", "twoLines")} == {"fresh": ["E34 v0.2.20-poly.15"], "twoLines": ["E35 · запасной v0.2.21", "E34 v0.2.20-poly.15"]}
        assert "Мой Basalt" in self.tiles("renamed") and self.tiles("renamed")["Мой Basalt"].buttons["E33"].name.startswith("E33 · Мой Basalt 0.8.0"), list(self.tiles("renamed"))
        for name, words in (("idsReading", "Читаю алиасы…"), ("idsUnread", "Алиасы не прочитаны: значения этой сборки показать нечем.")):
            assert not self.tiles(name) and [one.says for one in self.at[name].stage.all("machine-build-none")] == [words] and not self.at[name].stage.all("fit-grid"), (name, self.at[name].stage)
        assert [one.says for one in self.at["noFiles"].stage.all("machine-build-none")] == ["В библиотеке нет файлов этой модели."] and len(self.tiles("noFiles")) == 6

    def names(self):
        """What a screen reader calls a button, and what the hover says."""
        tiles = self.tiles("fresh")
        named = {key: one["aria-label"] for tile in tiles.values() for key, one in tile.buttons.items()}
        assert named == {
            "E21": "E21 · Basalt 0.10.0 · LLM · не отмечен", "E33": "E33 · Basalt 0.8.0 · LLM · запускалась 21.12", "E22": "E22 · Basalt 0.6.0 · LLM · отмечен",
            "E3": "E3 · llama.cpp v1.1.1 · LLM · не отмечен", "E2": "E2 · проба · llama.cpp v1.1.0 · LLM · не отмечен · нет на studio",
            "E9": "E9 · InferSSD v0.1.1 · LLM · не отмечен", "E10": "E10 · GR00T n1.7-release-19-gd2b7e75 · картинки → действия робота · не отмечен",
            "E34": "E34 · LineEngine v0.2.20-poly.15 · не отмечен", "E25": f"E25 · Своя команда без версии · не отмечен · {self.OWN}"}, named
        assert tiles["Basalt"].buttons["E33"]["title"] == named["E33"] and tiles["InferSSD"].buttons["E9"]["title"].startswith(named["E9"] + "\nФорк сервера llama.cpp"), tiles["InferSSD"].buttons["E9"]["title"]
        assert self.tiles("hover")["Basalt"].buttons["E33"]["title"] == named["E33"] + "\nПроверил на <Q4>.\nФлаг не ставить.", self.tiles("hover")["Basalt"].buttons["E33"]["title"]
        assert self.tiles("picked")["Basalt"].buttons["E33"]["aria-pressed"] == "true", "the one picked says so"
        assert [key for name in ("fresh", "picked") for tile in self.tiles(name).values() for key, one in tile.buttons.items() if one["aria-pressed"] == "true"] == ["E33"]
        assert [key for tile in self.tiles("picked").values() for key, one in tile.buttons.items() if "is-on" in one["class"].split()] == ["E33"]
        # A mark nobody read, and one that is never kept, are not «not marked».
        for name in ("marksReading", "marksUnread", "rootFile"):
            assert {one["aria-label"] for one in self.tiles(name)["Basalt"].buttons.values()} == {"E21 · Basalt 0.10.0 · LLM", "E33 · Basalt 0.8.0 · LLM", "E22 · Basalt 0.6.0 · LLM"}, name
        # The numbers and the versions read left to right on the Arabic page too; the day beside them is a run of its own, read the way its language writes it (#772).
        runs = {key: [(one.says, one["dir"]) for one in button.tags("bdi")] for tile in tiles.values() for key, button in tile.buttons.items()}
        assert runs.pop("E33") == [("E33", "ltr"), ("0.8.0", "ltr"), ("21.12", "")], runs
        assert runs and all(len(said) == 2 and said[0][0].split()[0] == key and {way for _, way in said} == {"ltr"} for key, said in runs.items()), runs

    def shut(self):
        """What cannot be taken is shut and says why; what can stays open."""
        openly = {name: [key for tile in self.tiles(name).values() for key, one in tile.buttons.items() if not one.shut] for name in self.at if self.tiles(name)}
        every = ["E21", "E33", "E22", "E3", "E2", "E9", "E10", "E34", "E25"]
        assert openly["fresh"] == every and openly["viewer"] == every and openly["choicesReading"] == [] == openly["choicesUnread"], openly
        assert openly["blocked"] == [key for key in every if key not in ("E3", "E2")] and openly["refused"] == every[3:] and openly["refusedOne"] == [key for key in every if key != "E33"], openly
        blocked = self.tiles("blocked")["llama.cpp"]
        assert (blocked.words[1], blocked.state) == ("заблокирован для модели", "blocked") and "is-blocked" in blocked.node["class"].split(), (blocked.words, blocked.node.attrs)
        assert blocked.buttons["E3"]["aria-label"] == "E3 · llama.cpp v1.1.1 · LLM · не отмечен · заблокирован для модели", blocked.buttons["E3"].attrs
        assert [tile.state for tile in self.tiles("blocked").values() if tile is not blocked and tile.name != "llama.cpp"] == ["open"] * 5
        held = self.at["refused"].stage.says
        refused = self.tiles("refused")["Basalt"]
        why = refused.words[1]
        assert why.startswith("Basalt добавлен по ссылке, и айдишника у него нет: версия 0.8.0") and held.count(why) == 1 and refused.state == "refused", ("once on the tile, with no number: it is the engine's", refused.words)
        assert refused.menu["note"] == why and refused.buttons["E21"]["aria-label"].endswith(why) and refused.buttons["E21"]["title"].endswith(why), refused.menu
        one = self.tiles("refusedOne")["Basalt"]
        said = "E33: Переходник ждёт проверки другим агентом. До отметки о проверке сборка на этом айдишнике не стартует."
        assert (one.words[1], one.menu["note"], one.state) == (said, said, "open") and one.buttons["E33"]["aria-label"].endswith(said[5:]), one.words
        # Not read which engines are blocked: said once, in the line over the search, and by each button to a screen reader.
        unread = self.tiles("choicesUnread")
        assert [tile.words[1] for tile in unread.values()] == [words for _, words, _ in self.TILES] and self.at["choicesUnread"].stage.says.count("Разрешения движков не прочитаны") == 1, [tile.words for tile in unread.values()]
        assert unread["Basalt"].buttons["E33"]["aria-label"].endswith("Разрешения движков не прочитаны."), unread["Basalt"].buttons["E33"].attrs

    def menu(self):
        """«⋯» of a tile: two items, the block only where one is kept and for one who may set it."""
        go, block, free = "⟦params⟧ На /params", "⟦blocked⟧ Заблокировать для модели", "⟦restore⟧ Снять блокировку"
        items = {name: {tile.name: list(tile.menu["items"]) for tile in self.tiles(name).values()} for name in ("fresh", "blocked", "viewer", "choicesUnread")}
        assert items["fresh"] == {tile: [go] if tile == "LineEngine" else [go, block] for tile, _, _ in self.TILES}, items["fresh"]
        assert items["blocked"] == {tile: [go] if tile == "LineEngine" else [go, free if tile == "llama.cpp" else block] for tile, _, _ in self.TILES}, items["blocked"]
        assert {tuple(one) for name in ("viewer", "choicesUnread") for one in items[name].values()} == {(go,)}, (items["viewer"], items["choicesUnread"])
        menu = self.tiles("fresh")["llama.cpp"].menu
        link, press = menu["items"][go], menu["items"][block]
        assert menu["called"] == "Действия: llama.cpp" and link.tag == "a" and link["href"] == "/params?engine=llama-server" and "data-launch-catalog" in link.attrs and "target" not in link.attrs, link.attrs
        assert press.tag == "button" and press["data-launch-warning"] == "llama-server" and not press.shut and menu["note"] == "", press.attrs
        shut = self.tiles("starting")["llama.cpp"].menu["items"][block]
        assert shut.shut and shut["title"] == "Дождитесь завершения текущего действия", shut.attrs

    def stars(self):
        """A star beside each button, its own press; a viewer sees the lit ones and presses none."""
        stars = {key: star for tile in self.tiles("fresh").values() for key, star in tile.stars.items()}
        assert list(stars) == ["E21", "E33", "E22", "E3", "E2", "E9", "E10", "E34", "E25"] and [key for key, star in stars.items() if star["aria-pressed"] == "true"] == ["E33", "E22"], stars
        assert all(star.tag == "button" and star.parent.tag == "span" and star["data-fit-set"] == key and star.name for key, star in stars.items()), "a star stands beside the button, never in it"
        assert not any(tile.stars for tile in self.tiles("viewer").values()) and [one.says for one in self.at["viewer"].stage.walk() if "fit-card-star" in one["class"].split()] == ["⟦favorite⟧", "⟦favorite⟧"]
        assert not any("fit-card-star" in one["class"].split() for one in self.at["rootFile"].stage.walk()), "a file straight in the library keeps no marks"

    def filters(self):
        """A filter draws its own IDs, the search hides the ones it does not find; the numbers count IDs."""
        pills = {name: [one.says for one in self.at[name].stage.all("fit-grid-filter")] for name in ("fresh", "onHost", "found")}
        assert pills == dict.fromkeys(pills, ["Все 9", "Подходят 2", "На studio 7"]), pills
        assert [(tile.name, tile.seen) for tile in self.tiles("onHost").values()] == [("Basalt", ["E21", "E33", "E22"]), ("llama.cpp", ["E3"]), ("InferSSD", ["E9"]), ("GR00T", ["E10"]), ("LineEngine", ["E34"])]
        assert [(tile.name, tile.seen) for tile in self.tiles("marked").values()] == [("Basalt", ["E33", "E22"])]
        far = {name: self.tiles(name)["llama.cpp"] for name in ("markedFar", "markedFarOnHost")}
        assert {name: (tile.seen, "is-fit" in tile.node["class"].split()) for name, tile in far.items()} == {"markedFar": (["E3", "E2"], True), "markedFarOnHost": (["E3"], False)}, "a tile is framed as marked by an ID that is seen on it"
        assert [(tile.name, tile.seen) for tile in self.tiles("found").values()] == [("Basalt", ["E33"])] + [(tile, []) for tile, _, _ in self.TILES[1:]], "the search hides them where they stand"
        assert [one.says for one in self.at["foundNone"].stage.all("fit-grid-empty") if not one.hidden] == ["По текущему фильтру айдишников нет Сбросьте поиск или переключите фильтр на «Все», чтобы увидеть все айдишники движков. Показать все"], self.at["foundNone"].stage.all("fit-grid-empty")
        legend = [one for one in self.at["fresh"].stage.walk() if "fit-grid-legend" in one["class"].split()]
        assert len(legend) == 1 and legend[0].says == "⟦done⟧ запускалась нет на studio" and legend[0]["aria-hidden"] == "true", legend


def scenes():
    node = find_node()
    if node is None:
        return None
    path = ROOT / "scripts" / ".probe_engine_step.tmp.mjs"
    path.write_text(PROBE, encoding="utf-8")
    try:
        done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path), capture_output=True, text=True, cwd=ROOT, timeout=120,
                              env={**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "", "TZ": "UTC"})
    finally:
        path.unlink(missing_ok=True)
    if done.returncode:
        raise SystemExit(done.stdout[-2000:] + done.stderr[-4000:])
    return json.loads(done.stdout)


def main():
    drawn = scenes()
    if drawn is None:
        print("engine step: SKIPPED — no node")
        return 0
    failed, saved, draft = [], Saved(drawn["saved"], drawn["marks"]), Draft(drawn["draft"], drawn["written"], drawn["unread"])
    for check in (saved.facts, saved.versions, saved.note, saved.change, saved.path, saved.steady,
                  draft.facts, draft.hint, draft.note, draft.written, draft.unread, draft.grid, draft.names, draft.shut, draft.menu, draft.stars, draft.filters):
        try:
            check()
            print(f"  ok   {check.__self__.__class__.__name__.lower()} · {check.__name__}")
        except (AssertionError, IndexError, KeyError) as error:
            failed.append(f"{check.__self__.__class__.__name__.lower()} · {check.__name__}")
            print(f"  FAIL {check.__self__.__class__.__name__.lower()} · {check.__name__}: {error!r}"[:1500])
    print(f"engine step: {'FAILED ' + ', '.join(failed) if failed else 'OK — a saved build and a new one, read as a person reads them'}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
