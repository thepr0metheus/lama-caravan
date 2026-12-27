#!/usr/bin/env python3
"""The «Quant» step of a machine's page, as a person reads it (issue #749, the owner's choice of 2026-12-22, «3 · Столбики»): the row of facts and the
card around the bars. The library's rows, as the controller answers them, and the files of Hugging Face go in; the page's own modules draw the
block in node, in the page's own Russian words; the test reads the words on it, what a screen reader calls each press and whether it can be
pressed (scripts/_page_tree.py), never the code's attributes alone. The bars themselves are test_js_quant_bars.py's, their height
test_js_quant_scale.py's, which files there are test_js_quant_row.py's.

A new build:
  * the facts before a pick — no quant, how many the model has, how many files are here — and after it: the quant, its size, bits, grade, share of
    F16, its file; what is wrong with a file is red; what nobody knows yet says so, and is never «no files»;
  * the card's first line, the first of these that is so: the launch is locked; nobody read which engines are blocked for the model; the engine is
    blocked; it reads none of the files; what the file picked or looked at is, with the press that fetches it; else how to choose;
  * at the line's right what the signs mean, or that Hugging Face has not answered: once, and in the same line;
  * a file on the machine is picked by its bar and the launch goes on to its next step; one that is not, or not whole, is only looked at, and the
    path at the left still asks for a quant; the same bar pressed again, or «Clear the pick», lets it go;
  * a file fetched while it is looked at — on /hf, or with the page open — is the same file: the step says that it is here, whole or in part, and a press
    on its bar picks it, or lets it go; while the library is not read nobody says that it is missing;
  * a person who is not an administrator reads and picks the same.

A saved build:
  * the same facts, line and bars; its own file is marked, found by its file and not by its quant's name; the others are seen, not pressed;
  * a file the library lacks is red, and the line has the press that fetches it, once Hugging Face says where it is;
  * the last part of the card, «Change the quant», says what «Change the engine» says in every state of the build (test_js_engine_step.py has the table),
    and that the model has only this one, where it has;
  * a build that names no quant, or one nobody has, says so, and marks no other's bar.

Run: python3 scripts/test_js_quant_step.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import emit  # noqa: E402
from _node import find_node, probe_args  # noqa: E402
from _page_tree import Tree  # noqa: E402
from test_js_engine_step import Saved as EngineSaved  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const { LANG_KEY } = await import("../static/js/i18n-data.js");
localStorage.setItem(LANG_KEY, "ru");
const { initLanguage, setLang } = await import("../static/js/i18n.js");
await initLanguage();
const { setState, setTopology } = await import("../static/js/state.js");
const { MachineBuild } = await import("../static/js/machine-build.js");
const { MachineModels } = await import("../static/js/machine-models.js");
const { AliasCatalogReader } = await import("../static/js/build-values.js");
const { ModelFitsReading } = await import("../static/js/model-fits.js");
const { CellDetails } = await import("../static/js/cell-details.js");
const { LibraryLack } = await import("../static/js/library-lack.js");
const { LibraryPath } = await import("../static/js/library-path.js");

const NAME = "Zeta-GGUF", REPO = "acme/Zeta-GGUF", OTHER = "beta/Zeta-GGUF", GIB = 2 ** 30;
const GPUS = [{ index: 0, name: "NVIDIA GeForce RTX 3090", memoryTotalMiB: 24576 }, { index: 1, name: "NVIDIA GeForce RTX 5090", memoryTotalMiB: 32607 }];
const engine = (id, labelKey, icon) => ({ id, labelKey, icon, editorTab: true, sharedPicker: "source", registered: true, package: "catalog", name: null, jobs: ["llm"] });
const ENGINES = [engine("llama-server", "runnerLlama", "🦙"), engine("basalt", "runnerBasalt", "🌋"), { ...engine("ollama", "engineOllama", "🟠"), engineCell: true }];
const id = (number, engine, resolvedVersion, over = {}) => ({ number, rowId: `row-${number}`, name: null, engine, version: null, resolvedVersion, place: null, assemblies: 1, commands: 3,
  missingMachines: [], commandOffers: 0, reservedFlags: [], fromCommands: true, serviceFields: [], ...over });
// E90 starts by its own line and says which files it reads.
const IDS = [id("E3", "llama-server", "v1.1.1"), id("E33", "basalt", "0.8.0"), id("E90", "lineengine", "v0.2.20", { name: "LineEngine", ownLine: { refusal: null, modelField: "MODEL_FILE" }, weightFormats: ["safetensors"] })];
setState({ runners: ENGINES, models: [], artifacts: [] });
setTopology({ nodes: [{ id: "box", name: "studio" }] });

/** A file of the library as /api/models/rows tells it, in the folder of its quant; `far`: a file of the repository as /api/hf/files does. */
const mine = (quant, sizeGb, { name = `Zeta-${quant}.gguf`, folder = quant, author = "acme", ...over } = {}) => ({ kind: "model", format: "gguf", path: `${NAME}/${author}/${folder}/${name}`, sizeGb, ...over });
const far = (quant, gib, name = `Zeta-${quant}.gguf`) => ({ kind: "model", quant, path: name, size: gib === null ? null : gib * GIB });
const MINE = [mine("Q4_K_M", 17.3), mine("Q5_K_M", 20.2)];
const THERE = [far("UD-IQ1_S", 8.3), far("Q4_K_M", 17.3), far("Q5_K_M", 20.2), far("Q8_0", 30.3), far("UD-Q8_K_XL", 33.5), far("BF16", 56.9)];
// Of two parts one is here; a file whose header names more than it holds; one that did not load the last time.
const PARTLY = mine("IQ3_S", 6, { name: "Zeta-IQ3_S-00001-of-00002.gguf", parts: 2, partsFound: 1 }), CUT = mine("Q6_K", 24.5, { ggufMeta: { fits: false } });
const PARTS = [far("IQ3_S", 6, "Zeta-IQ3_S-00001-of-00002.gguf"), far("IQ3_S", 6, "Zeta-IQ3_S-00002-of-00002.gguf")];
const FAILURE = { file: MINE[0].path, runner: "llama-server", version: "v1.1.1", error: "out of memory", line: "alloc: out of memory", at: Date.UTC(2026, 11, 21, 12) / 1000 };
const EMPTY = { name: NAME, files: [], builds: [], launches: [], sizes: [], sources: [], shownJobs: ["llm"], window: {}, rated: true, mark: 0 };
const settled = async () => { for (let i = 0; i < 8; i += 1) await new Promise((done) => setImmediate(done)); };

/** The machine's page with a new build of the model, its «Quant» step shown: `rows` the library's rows (null: not read), `hub` what each repository
 *  answers (null: it refuses, none: it has not answered), `copies` the names in the machine's cache it starts from, `failures` the loads that failed here, `engineId` the ID picked, `gone` the engine the owner
 *  blocks after that; `look` what happens then: what the person does, and the `library` read anew with other rows. */
const opened = async ({ rows = MINE, hub = { [REPO]: THERE }, failures = [], gpus = GPUS, engineId = "", gone = "", warnings = {}, read = "read", admin = true, sources = [], copies = [], look = () => {} } = {}) => {
  Object.assign(AliasCatalogReader.PAGE, { data: { ok: true, groups: [], aliases: [], roles: [], unread: 0, engineIds: IDS }, asking: null });
  Object.assign(ModelFitsReading.PAGE, { fits: {}, state: "read" });
  const map = { node: { id: "box", name: "studio", servers: [], gpus, loadFailures: failures }, cells: new Map() };
  let held, line;
  const library = (now) => { held = now; line = new MachineModels({ map, rows: now, engineRows: ENGINES }).lines().find((one) => one.name === NAME) || { ...EMPTY, sources }; };
  library(rows);
  const b = new MachineBuild(), asked = [];
  b.trainNode = () => ({ id: "h1", gpus: GPUS, servers: [] });
  Object.assign(b, { host: "box", engineCatalog: ENGINES, warnings, read, admin: () => admin });
  b.panel.deps.admin = b.admin;
  b.quantRow.ask = async (url) => {
    const repo = new URL(url, "http://caravan").searchParams.get("repo");
    asked.push(repo);
    if (hub[repo] === undefined) return new Promise(() => {});
    if (!hub[repo]) throw new Error("no answer");
    return { ok: true, files: hub[repo] };
  };
  const drawn = () => b.html(line, "box", { runners: { rows: ENGINES, gate: () => ({ ok: true }) }, cells: new Map(), engineRows: ENGINES, gpus, rows: held, copies,
    notes: { texts: {}, params: {}, comments: {}, unread: false, editing: null, limits: { comment: 1000 } } });
  drawn();
  if (engineId && !b.pick("engine", engineId)) throw new Error(`${engineId} is not picked`);
  if (gone) b.warnings = { [NAME]: { [gone]: true } };
  b.step = "quant";
  drawn();
  await settled();
  look(b, drawn, library);
  return { b, drawn, asked };
};
/** A press on the page as it is drawn: on the element whose mark-up holds `what` — a bar by the words its accessible name begins with —, told of by the
 *  attributes that stand there. The answer is the builder's. */
const hit = (b, html, what) => {
  const tag = [...html.matchAll(/<(?:button|a|span)\b[^>]*>/g)].map(([one]) => one).find((one) => one.includes(what));
  if (!tag) throw new Error(`nothing on the page has ${what}`);
  const read = Object.fromEntries([...tag.matchAll(/ data-([\w-]+)(?:="([^"]*)")?/g)].map(([, name, value = ""]) => [name.replace(/-(\w)/g, (_, one) => one.toUpperCase()), value]));
  const at = (sel) => { const name = /^\[data-([\w-]+)\]$/.exec(sel)?.[1]?.replace(/-(\w)/g, (_, one) => one.toUpperCase()); return name && name in read ? { dataset: read } : null; };
  return b.clicked({ target: { closest: at, matches: () => false } });
};
const bar = (quant) => `aria-label="${quant} · `;
/** A press on the bar of `quant`; the step stays the one read. */
const press = (quant) => (b, drawn) => { hit(b, drawn(), bar(quant)); b.step = "quant"; };
const draft = async (over) => (await opened(over)).drawn();
const at = (quant) => `${NAME}/acme/${quant}/Zeta-${quant}.gguf`;
/** Back from /hf: what was looked at there is looked at again, by the key Hugging Face's file had. */
const back = (b) => { b.quantView = `hf:${REPO}:zeta-ud-q8_k_xl`; b.quantViewName = "UD-Q8_K_XL"; };
// The same file once /hf has put it into the library: its folder is called by the quant without the maker's prefix. Whole, and the first of its two parts.
const CAME = mine("UD-Q8_K_XL", 33.5, { folder: "Q8_K_XL" }), CAME_PART = mine("UD-Q8_K_XL", 16.7, { folder: "Q8_K_XL", name: "Zeta-UD-Q8_K_XL-00001-of-00002.gguf", parts: 2, partsFound: 1 });
const CAME_WHOLE = { ...CAME_PART, sizeGb: 33.5, partsFound: 2 };
const IN_PARTS = [...THERE.filter(({ quant }) => quant !== "UD-Q8_K_XL"), far("UD-Q8_K_XL", 16.7, CAME_PART.path.split("/").at(-1)), far("UD-Q8_K_XL", 16.8, "Zeta-UD-Q8_K_XL-00002-of-00002.gguf")];
/** No way through /hf: the page stands open, the file is looked at, and the library has it at its next reading. */
const comes = (row) => (b, drawn, library) => { press("UD-Q8_K_XL")(b, drawn); library([...MINE, row]); };

const DRAFTS = {
  fresh: {},
  viewer: { admin: false },
  picked: { look: press("Q5_K_M") },
  viewed: { look: press("UD-Q8_K_XL") },
  // What is here, and what is not.
  none: { rows: [], sources: [REPO] },
  noneWhole: { rows: [PARTLY], hub: { [REPO]: [...PARTS, far("Q8_0", 30.3)] } },
  noneCut: { rows: [CUT], hub: { [REPO]: [far("Q6_K", 24.5), far("Q8_0", 30.3)] } },
  one: { rows: [MINE[0]], hub: { [REPO]: [far("Q4_K_M", 17.3)] } },
  all: { hub: { [REPO]: [far("Q4_K_M", 17.3), far("Q5_K_M", 20.2)] } },
  // They lie straight in the model's folder: nobody says whose they are, and there is no repository to ask.
  noRepo: { rows: [mine("Q4_K_M", 17.3, { path: `${NAME}/Zeta-Q4_K_M.gguf` }), mine("Q5_K_M", 20.2, { path: `${NAME}/Zeta-Q5_K_M.gguf` })] },
  noFiles: { rows: [], hub: {} },
  libraryUnread: { rows: null },
  // Hugging Face.
  asking: { hub: {} },
  refused: { hub: { [REPO]: null } },
  partly: { rows: [...MINE, mine("Q6_K", 24.5, { author: "beta" })], hub: { [REPO]: THERE, [OTHER]: null } },
  askingNone: { rows: [], sources: [REPO], hub: {} },
  askingOne: { rows: [MINE[0]], hub: {} },
  // What is wrong with a file, each looked at or picked.
  parts: { rows: [...MINE, PARTLY], hub: { [REPO]: [...THERE, ...PARTS] }, look: press("IQ3_S") },
  cut: { rows: [...MINE, CUT], hub: { [REPO]: [...THERE, far("Q6_K", 24.5)] }, look: press("Q6_K") },
  failed: { failures: [FAILURE], engineId: "E3", look: press("Q4_K_M") },
  noGrade: { rows: [...MINE, mine("NVFP4", 21, { name: "Zeta-NVFP4.gguf" })], look: press("NVFP4") },
  unnamed: { rows: [...MINE, mine("default", 21, { name: "Zeta.gguf" })], look: press("default") },
  unsized: { rows: [...MINE, mine("Q2_K", 0)], look: press("Q2_K") },
  absentUnsized: { hub: { [REPO]: [...THERE, far("Q2_K", null)] }, look: press("Q2_K") },
  reference: { rows: [...MINE, mine("BF16", 56.9)], look: press("BF16") },
  twins: { rows: [mine("NVFP4", 17, { name: "Zeta-26B-A4B-NVFP4.gguf" }), mine("NVFP4", 21, { name: "Zeta-31B-NVFP4.gguf" })], hub: { [REPO]: [] }, look: press("NVFP4 · 31B") },
  folder: { rows: [mine("UD-Q4_K_XL", 22, { folder: "Q4_K_XL" })], hub: { [REPO]: [far("UD-Q4_K_XL", 22), far("Q8_0", 30)] }, look: press("Q4_K_XL") },
  // The library lacks a file, and the machine keeps a copy of it.
  copy: { copies: [at("Q8_0")], look: press("Q8_0") },
  copyFresh: { copies: [at("Q8_0")] },
  // The engine: it reads other files, is blocked for the model, nobody read whether it is; and the launch.
  foreign: { engineId: "E90" },
  foreignSome: { rows: [...MINE, mine("BF16", 56.9, { name: "Zeta-BF16.safetensors", format: "safetensors" })], hub: { [REPO]: [] }, engineId: "E90" },
  foreignPicked: { rows: [...MINE, mine("BF16", 56.9, { name: "Zeta-BF16.safetensors", format: "safetensors" })], hub: { [REPO]: [] }, look: (b, drawn) => { press("Q4_K_M")(b, drawn); b.pick("engine", "E90"); } },
  blocked: { engineId: "E33", gone: "basalt" },
  blocksReading: { engineId: "E33", look: (b) => { b.warnings = null; b.read = "asking"; } },
  blocksUnread: { engineId: "E33", look: (b) => { b.warnings = null; b.read = "failed"; } },
  noEngineUnread: { warnings: null, read: "failed" },
  locked: { engineId: "E3", look: (b, drawn) => { press("Q5_K_M")(b, drawn); b.assembly.fix({ fields: {} }); } },
  starting: { engineId: "E3", look: (b, drawn) => { press("Q5_K_M")(b, drawn); b.plan = { on: true, busy: true, cellId: "new", evict: [] }; } },
  // Back from /hf, before Hugging Face has answered: the file is not here; the library is not read yet; it is here, whole or in part, Hugging Face having answered or not.
  returned: { hub: {}, look: back }, returnedUnread: { rows: null, look: back },
  came: { rows: [...MINE, CAME], look: back }, cameAsking: { rows: [...MINE, CAME], hub: {}, look: back },
  camePart: { rows: [...MINE, CAME_PART], hub: { [REPO]: IN_PARTS }, look: back }, camePartAsking: { rows: [...MINE, CAME_PART], hub: {}, look: back },
  comes: { look: comes(CAME) }, comesPart: { hub: { [REPO]: IN_PARTS }, look: comes(CAME_PART) },
  // The other way: a part of a file is looked at, and is deleted from the library.
  goes: { rows: [...MINE, CAME_PART], hub: { [REPO]: IN_PARTS }, look: (b, drawn, library) => { press("Q8_K_XL")(b, drawn); library(MINE); } },
  // The file picked is deleted from the library, before the launch is locked and after it; one of its two parts is; the library is read anew and has not answered.
  pickedGone: { engineId: "E3", look: (b, drawn, library) => { press("Q5_K_M")(b, drawn); library([MINE[0]]); } },
  lockedGone: { engineId: "E3", look: (b, drawn, library) => { press("Q5_K_M")(b, drawn); if (!b.fix()) throw new Error("it is not locked"); b.step = "quant"; library([MINE[0]]); } },
  pickedLess: { engineId: "E3", rows: [...MINE, CAME_WHOLE], hub: { [REPO]: IN_PARTS }, look: (b, drawn, library) => { press("Q8_K_XL")(b, drawn); library([...MINE, CAME_PART]); } },
  pickedUnread: { engineId: "E3", look: (b, drawn, library) => { press("Q5_K_M")(b, drawn); library(null); } },
};

/** The block of a saved build of the model that runs `file`, its «Quant» step shown. What the library lacks of it, and the states of the build, are told as
 *  the board tells them (cell-controls.js, server-line.js). */
const Q4 = MINE[0].path;
const kept = async ({ rows = MINE, hub = { [REPO]: THERE }, file = Q4, failures = [], copies = [], number = "E3", runnerId = "llama-server", phase = "running", motion = "", retry = 0, stop = true, launch = false,
                      busy = false, planned = null, admin = true, repo = "" } = {}) => {
  Object.assign(AliasCatalogReader.PAGE, { data: { ok: true, groups: [], aliases: [], roles: [], unread: 0, engineIds: IDS }, asking: null });
  Object.assign(ModelFitsReading.PAGE, { fits: {}, state: "read" });
  const config = { RUNNER: runnerId, ...(file ? { MODEL_FILE: file } : {}) }, place = new LibraryPath(file), quant = place.quant();
  const server = { cellId: "c1", engineId: number, phase, slotConfig: config, ...(retry ? { crash: { retryTry: retry } } : {}) };
  const node = { id: "box", name: "studio", servers: [server], gpus: GPUS, loadFailures: failures };
  const lack = MachineModels.lack(config, ENGINES.find((one) => one.id === runnerId), rows, [], LibraryLack.failures(node), { copies, cacheModels: true });
  const cell = { runner: "llama.cpp", runnerId, motion, stop: stop ? 'data-node-cell-stop="box" data-cell-id="c1"' : "", stopTitle: "Остановить сервер", launch: launch ? 'data-node-cell-launch="box" data-cell-id="c1"' : "",
    playTitle: "Запустить сервер", quant, lack, listed: NAME, model: NAME, repo: place.hfRepo() || repo, details: new CellDetails({ key: "c1", name: NAME, runner: runnerId }) };
  const cells = new Map([["c1", cell]]), line = new MachineModels({ map: { node, cells }, rows, engineRows: ENGINES }).lines().find((one) => one.name === NAME);
  const b = new MachineBuild();
  Object.assign(b, { host: "box", model: NAME, inspected: "c1", engineCatalog: ENGINES, warnings: {}, read: "read", admin: () => admin });
  b.panel.deps.admin = b.admin;
  if (busy || planned) b.plan = { on: !!planned, cellId: "c1", busy, evict: [] };
  b.nodes.set("c1", "quant");
  b.quantRow.ask = async (url) => {
    const repo = new URL(url, "http://caravan").searchParams.get("repo");
    if (hub[repo] === undefined) return new Promise(() => {});
    if (!hub[repo]) throw new Error("no answer");
    return { ok: true, files: hub[repo] };
  };
  const drawn = () => b.html(line, "box", { runners: { rows: ENGINES, gate: () => ({ ok: true }) }, cells, canStart: !!planned?.fits, engineRows: ENGINES, gpus: GPUS, rows, copies,
    notes: { texts: {}, params: {}, comments: {}, unread: false, editing: null, limits: { comment: 1000 } },
    inspection: { id: "c1", name: NAME, line, server, cell, title: NAME, facts: { quant, sets: "", verdict: "GPU 0", lack, lackWords: LibraryLack.words(lack), lackShort: LibraryLack.short(lack) } } });
  drawn();
  await settled();
  return { b, drawn };
};
const STILL = { phase: "stopped", stop: false, launch: true };
const SAVED = {
  running: {},
  // Each state of a build, as the board tells it (test_js_engine_step.py has the same).
  starting: { phase: "loading" }, stopping: { motion: "stop" }, stopped: STILL, broken: { phase: "broken" }, retry: { phase: "error", retry: 2 }, failed: { phase: "error", stop: false, launch: true },
  unknown: { phase: "cooking" }, reserved: { phase: "reserved", stop: false }, failedPlanned: { phase: "error", stop: false, launch: true, planned: { fits: true } }, startMade: { ...STILL, busy: true },
  noStop: { stop: false }, unknownNoStop: { phase: "cooking", stop: false }, viewer: { admin: false }, viewerStopped: { ...STILL, admin: false },
  insideFailed: { runnerId: "ollama", phase: "error", stop: false, launch: true }, insideReserved: { runnerId: "ollama", phase: "reserved", stop: false }, insideRunning: { runnerId: "ollama" },
  // Its file: as the machine mounts the library; the second of two of one quant's name; gone; gone while Hugging Face is asked, or was not reached; nowhere; a copy of the machine's own.
  mounted: { file: `/mnt/library/${Q4}` },
  authors: { rows: [MINE[0], mine("Q4_K_M", 18, { author: "beta" })], file: `/mnt/library/${NAME}/beta/Q4_K_M/Zeta-Q4_K_M.gguf` },
  twin: { rows: [mine("NVFP4", 17, { name: "Zeta-26B-A4B-NVFP4.gguf" }), mine("NVFP4", 21, { name: "Zeta-31B-NVFP4.gguf" })], hub: { [REPO]: [] }, file: `${NAME}/acme/NVFP4/Zeta-31B-NVFP4.gguf` },
  gone: { ...STILL, file: at("Q8_0") },
  goneAsking: { ...STILL, file: at("Q8_0"), hub: {} },
  goneSilent: { ...STILL, file: at("Q8_0"), hub: { [REPO]: null } },
  goneNowhere: { ...STILL, file: at("Q3_K_L") },
  copy: { ...STILL, file: at("Q8_0"), copies: [at("Q8_0")] },
  copyAsking: { ...STILL, file: at("Q8_0"), copies: [at("Q8_0")], hub: {} },
  // What is wrong with it.
  parts: { ...STILL, rows: [...MINE, PARTLY], hub: { [REPO]: [...THERE, ...PARTS] }, file: PARTLY.path },
  cut: { ...STILL, rows: [...MINE, CUT], hub: { [REPO]: [...THERE, far("Q6_K", 24.5)] }, file: CUT.path },
  loadFailed: { ...STILL, failures: [FAILURE] },
  // The model has one quant: this one; this one, not here; one, while Hugging Face is asked; one, and the build runs another.
  one: { rows: [MINE[0]], hub: { [REPO]: [far("Q4_K_M", 17.3)] } },
  oneGone: { ...STILL, rows: [], hub: { [REPO]: [far("Q8_0", 30.3)] }, file: at("Q8_0") },
  oneAsking: { rows: [MINE[0]], hub: {} },
  oneOther: { ...STILL, rows: [MINE[0]], hub: { [REPO]: [far("Q4_K_M", 17.3)] }, file: at("Q3_K_L") },
  // Its record names no file: of several, of one, of none.
  unsaid: { file: "" },
  unsaidOne: { rows: [MINE[0]], hub: { [REPO]: [far("Q4_K_M", 17.3)] }, file: "" },
  unsaidNone: { rows: [], hub: {}, file: "" },
  unread: { rows: null },
};

/** What a press does, one after another in one page: the pick, the view, the step the page goes to. */
const hands = async () => {
  const { b, drawn, asked } = await opened({ engineId: "E3" }), said = [];
  const now = (what) => { said.push([what, b.picked.quant.split("/").at(-1), b.quantViewName, b.step]); b.step = "quant"; };
  hit(b, drawn(), bar("Q5_K_M")); now("a file here");
  hit(b, drawn(), bar("Q5_K_M")); now("the same again");
  hit(b, drawn(), bar("UD-Q8_K_XL")); now("a file that is not here");
  hit(b, drawn(), 'data-build-empty="quant"'); now("the pick cleared");
  hit(b, drawn(), bar("Q8_0")); hit(b, drawn(), bar("Q4_K_M")); now("one looked at, then one picked");
  hit(b, drawn(), bar("Q8_0")); now("and back");
  hit(b, drawn(), bar("Q8_0")); now("looked at no more");
  const other = await opened();
  hit(other.b, other.drawn(), bar("Q5_K_M")); said.push(["no engine yet", other.b.picked.quant.split("/").at(-1), "", other.b.step]);
  // The bar of the file that has come since it was looked at: a whole one is picked by the first press, a part of one is looked at no more.
  for (const [what, row] of [["came whole", CAME], ["came in part", CAME_PART]]) {
    const page = await opened({ engineId: "E3", hub: { [REPO]: row === CAME ? THERE : IN_PARTS }, look: comes(row) });
    hit(page.b, page.drawn(), bar("Q8_K_XL")); said.push([what, page.b.picked.quant.split("/").at(-1), page.b.quantView, page.b.step]);
  }
  return { said, asked };
};

const out = { draft: {}, saved: {}, langs: {} };
for (const [name, over] of Object.entries(DRAFTS)) out.draft[name] = await draft(over);
for (const [name, over] of Object.entries(SAVED)) out.saved[name] = (await kept(over)).drawn();
out.hands = await hands();
// A neighbour can take time to stop. What does the page send if the file goes away in the meantime? (#772)
const { MachinePlan, MachinePlanStart } = await import("../static/js/machine-plan.js");
const { LaunchTarget, LaunchGroup } = await import("../static/js/launch-target.js");
const { PlannedBuild } = await import("../static/js/build-values.js");
const { MachineMap } = await import("../static/js/machine-head.js");
const { DraftTrain } = await import("../static/js/place-preview.js");
out.stops = [];
for (const reuse of [false, true]) for (const during of ["gone", "changed", "unread", "cached", "present"]) {
  let reload, click;
  const { b, drawn } = await opened({ engineId: "E3", copies: during === "cached" ? [at("Q5_K_M")] : [],
    look: (build, draw, library) => { press("Q5_K_M")(build, draw); reload = library; } });
  if (!b.fix()) throw Error("the file was not locked");
  const plan = b.plan = new MachinePlan(), log = [];
  plan.set("new", { how: "plan", fields: { DEVICE: "CUDA1" } }, { evict: ["neighbour"] });
  const config = PlannedBuild.onFields({ ...MachineBuild.config(b.launch()), DEVICE: "CUDA1" }, "E3").config;
  plan.forecast = { config, values: null, engineId: "E3", layout: { cards: [1], primary: 1 }, memory: { cards: [{ card: 1 }] } };
  const target = new LaunchTarget({
    launch: () => b.launch(), changed: () => b.releaseChanged(), notify: words => log.push(words),
    config: async launch => ({ config: MachineBuild.config(launch), build: PlannedBuild.onFields(MachineBuild.config(launch), "E3") }),
    same: async () => ({ cellId: reuse ? "copy" : null }), seen: () => ({ cellId: "copy", phase: "stopped", engineId: "E3", slotConfig: config }),
    map: p => new MachineMap({ gpus: GPUS }, { cells: new Map([["copy", { fullName: "Zeta Q5", modelWord: config.MODEL_FILE }]]), launch: b.server(), plan: p }),
    build: server => PlannedBuild.onFields(server.slotConfig, "E3"), read: async () => { drawn(); },
  });
  const group = new LaunchGroup({ match: p => target.match(p), redraw: drawn, demand: {
    admin: () => true, read: () => ({ answer: { groups: [] } }), groups: () => ({ forHost: () => [] }), refresh: async () => true } });
  const start = new MachinePlanStart({
    save: async body => { log.push("save"); return { ok: true, cellId: body.cellId || "created" }; },
    act: async (id, action) => {
      log.push(action);
      if (action === "stop") {
        if (during === "changed") b.assembly.current.fields.CTX_SIZE = "8192";
        else if (during !== "present") reload(during === "unread" ? null : [MINE[0]]);
        drawn();
      }
      return true;
    }, phase: async id => id === "neighbour" ? "stopped" : "starting",
  });
  start.bind({ addEventListener: (_, fn) => { click = fn; } }, { plan, target: async p => group.allow(p, await target.of(p)),
    confirm: async () => true, notify: words => log.push(words), redraw: drawn });
  await click({ target: { closest: sel => sel === "[data-machine-plan-start]" ? {} : null } });
  out.stops.push({ reuse, during, log, busy: plan.busy, fixed: b.assembly.fixed });
}

// The board can be newer than its last drawing. A question about a copy must name the file that will actually start.
// A package may keep a word for a folder. Use the same registry and configuration as the page.
const { LaunchConfig } = await import("../static/js/launch-config.js");
const { CellMake } = await import("../static/js/cell-make.js");
const { CellName } = await import("../static/js/cell-name.js");
const { readFileSync } = await import("node:fs");
const registry = JSON.parse(readFileSync(new URL("../contract/controller.json", import.meta.url))).runners;
setState({ config: {}, runners: registry, models: [], artifacts: [], paths: {} });
out.catalog = [];
for (const runner of ["whisper", "moonshine", "translate"]) {
  const row = registry.find(r => r.id === runner);
  const entry = runner === "whisper" ? row.table.rows.find(e => e.word === "large-v3") : row.table.rows[0];
  const draft = { host: "box", runner, file: entry.path, engineId: "E5" };
  const config = LaunchConfig.of(draft).config;
  if (config[row.modelField] !== entry.word || entry.path === entry.word) throw Error("wrong model fixture");
  for (const when of ["same", "label", "record", "confirm", "unmatched", "read", "cancel"]) {
    const plan = new MachinePlan(), log = [], id = "c22020";
    plan.set("new", { how: "card", fields: {} }, { target: "0" });
    const copy = { cellId: id, phase: "stopped", engineId: draft.engineId, slotConfig: config };
    const node = { id: draft.host, gpus: GPUS, servers: [copy] };
    const cells = new Map([[id, { fullName: new CellName(copy).shown, modelWord: CellMake.modelWord(copy) }]]);
    const other = row.table.rows.find(e => e.word !== entry.word);
    const change = () => {
      copy.slotConfig = { ...config, [row.modelField]: other.word };
      cells.set(id, { fullName: other.label, modelWord: other.word });
    };
    if (when === "label") cells.set(id, { fullName: other.label, modelWord: other.word });
    if (when === "record") change();
    let click, exists = true;
    const target = new LaunchTarget({
      launch: () => draft, config: async l => LaunchConfig.of(l), notify: text => log.push(text),
      same: async () => ({ cellId: exists ? id : null }), seen: () => copy,
      map: p => new MachineMap(node, { cells, plan: p, launch: { cellId: "new", phase: "stopped", virtual: true } }),
      build: s => PlannedBuild.onFields(s.slotConfig, s.engineId), read: async () => { if (when === "read") change(); },
    });
    const group = new LaunchGroup({ match: p => target.match(p), redraw: () => {}, demand: {
      admin: () => true, read: () => ({ answer: { groups: [] } }), groups: () => ({ forHost: () => [] }), refresh: async () => true } });
    const start = new MachinePlanStart({
      save: async body => { log.push(["save", body.cellId, body.config[row.modelField]]); return { ok: true, cellId: id }; },
      act: async (key, action) => { log.push([action, key]); return true; }, phase: async () => "starting",
    });
    start.bind({ addEventListener: (_, fn) => { click = fn; } }, { plan, target: async p => {
      const found = await target.of(p);
      return found && group.allow(p, found);
    }, confirm: async q => {
      log.push(q);
      if (when === "confirm") change();
      if (when === "unmatched") exists = false;
      return when !== "cancel";
    } });
    await click({ target: { closest: sel => sel === "[data-machine-plan-start]" ? {} : null } });
    out.catalog.push({ runner, when, log, word: entry.word, name: entry.label, file: entry.path });
  }
}
setState({ runners: ENGINES, models: [], artifacts: [] });

out.copies = [];
for (const stop of [false, true]) for (const when of ["fresh", "late", "missing", "different", "building", "read", "refused", "refusedAfterRead", "stop", "deleted"]) {
  if (!stop && ["stop", "deleted"].includes(when)) continue;
  const { b } = await opened({ engineId: "E3", look: press("Q5_K_M") });
  if (!b.fix()) throw Error("the file was not locked");
  const plan = b.plan = new MachinePlan(), log = [], id = "c22020", neighbour = "c22007";
  plan.set("new", { how: "plan", fields: { DEVICE: "CUDA1" } }, { target: "1", evict: stop ? [neighbour] : [] });
  const config = PlannedBuild.onFields({ ...MachineBuild.config(b.launch()), DEVICE: "CUDA1" }, "E3").config;
  plan.forecast = { config, values: null, engineId: "E3", layout: { cards: [1], primary: 1 }, ramShortGiB: 0,
    memory: { cards: [{ card: 1, totalBytes: 20 * GIB, freeMiB: 26000, shortGiB: 0 }] } };
  const copy = { cellId: id, phase: "stopped", engineId: "E3", slotConfig: config };
  const node = { id: b.launch().host, gpus: GPUS, servers: [copy, { cellId: neighbour, phase: "running", pid: 125 }] };
  b.trainNode = () => node;
  b.admin = () => true;
  const owner = new DraftTrain(b, b.launch());
  const train = { local: owner, current: { train: plan.forecast }, dirty: new Set(), report: 1, latest: 1,
    ready: p => owner.ready(train, p), refresh: async () => { train.report = train.latest; } };
  const current = { fullName: "Zeta Q5", modelWord: config.MODEL_FILE };
  const cells = new Map([[id, current], [neighbour, { fullName: "Neighbour" }]]);
  const change = () => {
    copy.slotConfig = { ...config, MODEL_FILE: "other.gguf" };
    cells.set(id, { fullName: "Other", modelWord: "other.gguf" });
  };
  if (when === "late") cells.set(id, { fullName: "old.gguf", modelWord: "old.gguf" });
  if (when === "missing") cells.delete(id);
  if (when === "different") change();
  const refuse = () => { copy.ownLine = { refusal: "noAdapter", modelField: "MODEL_FILE" }; };
  if (when === "refused") refuse();
  const target = new LaunchTarget({
    launch: () => b.launch(), changed: () => b.releaseChanged(), notify: words => log.push(words),
    config: async launch => ({ config: MachineBuild.config(launch), build: PlannedBuild.onFields(MachineBuild.config(launch), "E3") }),
    same: async (host, fields) => {
      if (fields.MODEL_FILE !== config.MODEL_FILE) throw Error("wrong proposal");
      return { cellId: id };
    },
    seen: () => node.servers[0], map: p => new MachineMap(node, { cells, plan: p, launch: b.server() }),
    build: async server => {
      const kept = PlannedBuild.onFields(server.slotConfig, "E3");
      if (when === "building") change();
      return kept;
    },
    read: async () => { cells.set(id, current); if (when === "read") change(); if (when === "refusedAfterRead") refuse(); log.push("read"); },
  });
  const group = new LaunchGroup({ match: p => target.match(p), redraw: () => {}, demand: {
    admin: () => true, read: () => ({ answer: { groups: [] } }), groups: () => ({ forHost: () => [] }), refresh: async () => true } });
  const start = new MachinePlanStart({
    save: async body => { log.push(["save", body.config.MODEL_FILE]); return { ok: true, cellId: id }; },
    act: async (key, action) => {
      log.push([action, key]);
      if (action === "stop" && when === "stop") change();
      if (action === "stop" && when === "deleted") node.servers = [];
      return true;
    }, phase: async key => key === id ? "starting" : "stopped",
  });
  let click;
  start.bind({ addEventListener: (_, fn) => { click = fn; } }, { plan, target: async p => {
    const key = p.key();
    if (!train.ready(p)) throw Error("preflight");
    const found = await target.of(p);
    if (!found || !train.ready(p) || p.key() !== key) return null;
    const allowed = await group.allow(p, found);
    return { ...allowed, verify: async () => train.ready(p) && await allowed.verify() && train.local === owner && owner.verifyStops(train, p) };
  }, confirm: async q => { log.push(q); return true; }, notify: words => log.push(words) });
  await click({ target: { closest: sel => sel === "[data-machine-plan-start]" ? {} : null } });
  out.copies.push({ stop, when, log, busy: plan.busy || start.asking, file: config.MODEL_FILE });
}

{
  // A stopped build that runs a copy of the machine's own is released into a draft: it keeps its file, though Hugging Face has not answered whose the name is.
  const { b, drawn } = await kept(SAVED.copyAsking);
  out.released = [b.releaseInspected(), b.inspected, b.picked.quant, b.launch()?.file ?? null, b.launch()?.lack ?? null];
}
for (const code of ["en", "zh", "es", "de", "ar"]) {
  await setLang(code);
  out.langs[code] = {};
  for (const [name, over] of Object.entries(DRAFTS)) out.langs[code][name] = await draft(over);
  for (const [name, over] of Object.entries(SAVED)) out.langs[code][`saved ${name}`] = (await kept(over)).drawn();
}
await setLang("ru");
""" + emit("out")


class Step:
    """The step of one scene: its facts, the card's first line, its bars, and what the path says at the left."""

    def __init__(self, html):
        page = Tree.of(html)
        self.path, self.stage = page.one("machine-build-step", "quant"), page.one("machine-build-stage")
        assert self.stage["data-t-id"] == "quant", self.stage
        self.row, self.card = self.stage.one("machine-build-quant-facts"), self.stage.one("machine-build-quant-card")

    @property
    def facts(self):
        """Caption → the words under it, in the order they stand."""
        return [(fact.tags("dt")[0].says, fact.tags("dd")[0].says) for fact in self.row.all("machine-build-fact")]

    def fact(self, key):
        return self.row.one("machine-build-fact", key)

    @property
    def parts(self):
        return [part["data-t-id"] for part in self.card.children if part.tag == "section"]

    @property
    def line(self):
        """The card's first line."""
        return self.card.one("machine-build-part", "line")

    #: The words of the line: the step's own, and the engine's step's while nothing can be picked: the launch is locked, nobody read which engines are blocked.
    WORDS = ("machine-build-quant-line", "machine-build-locked", "machine-build-engine-hint")

    @property
    def words(self):
        found = [one for hook in self.WORDS for one in self.line.all(hook)]
        assert len(found) == 1, ("the line says one thing", found)
        return found[0]

    @property
    def said(self):
        """What stands there: the quant it speaks of, its words, and the press."""
        return (" ".join(one.says for one in self.line.tags("b")), self.words.says, " ".join(one.says for one in self.line.all("launch-quant-load")))

    @property
    def legend(self):
        """What stands at the line's right."""
        return [one.says for one in self.line.all("launch-quant-legend")]

    @property
    def change(self):
        """«Change the quant»: what it says, and its presses by their words."""
        part = self.card.one("machine-build-part", "change")
        assert [one.says for one in part.tags("b")] == ["Сменить квант"], part
        return part.one("machine-build-change-words").says, {press.says: press for press in part.tags("button")}

    @property
    def bars(self):
        return self.card.all("machine-build-card")

    @property
    def own(self):
        """The bars marked as the build's own: the quant of each, and what stands under it."""
        return [(one.name.split(" · ")[0], [under.says for under in self.card.all(None, **{"class": "launch-quant-own"})]) for one in self.bars if one["aria-current"] == "true"]

    def bar(self, quant):
        found = [one for one in self.bars if one.name.split(" · ")[0] == quant]
        assert len(found) == 1, (quant, [one.name for one in self.bars])
        return found[0]


class Draft:
    """What the step says of a new build, scene by scene."""

    #: The library is not read: there is no card.
    UNREAD = ("libraryUnread", "returnedUnread", "pickedUnread")
    #: The file looked at has come to the machine, whole or in part, by every way it may.
    CAME, PART = ("came", "cameAsking", "comes"), ("camePart", "camePartAsking", "comesPart")
    SIGNS = ["размер в ГиБ ⟦done⟧ на машине ⟦download⟧ скачать"]
    ASKS, SILENT = "Сверяю остальные кванты с Hugging Face…", "Hugging Face не ответил, видны только файлы машины."
    #: The facts of each scene.
    FACTS = {
        "fresh": [("Квант", "не выбран"), ("У модели", "6 квантов"), ("На машине", "2 файла")],
        "picked": [("Квант", "Q5_K_M"), ("Размер", "20,2 ГиБ"), ("Бит на вес", "5,3"), ("Качество", "хороший"), ("От F16", "≈33 %"), ("Файл на машине", "⟦done⟧ Zeta-Q5_K_M.gguf")],
        "viewed": [("Квант", "UD-Q8_K_XL"), ("Размер", "33,5 ГиБ"), ("Бит на вес", "8,5"), ("Качество", "почти без потерь"), ("От F16", "≈53 %"), ("Файл", "нет на машине")],
        "none": [("Квант", "не выбран"), ("У модели", "6 квантов"), ("На машине", "нет файлов")],
        "noneWhole": [("Квант", "не выбран"), ("У модели", "2 кванта"), ("На машине", "нет целых файлов")],
        "noneCut": [("Квант", "не выбран"), ("У модели", "2 кванта"), ("На машине", "нет целых файлов")],
        "one": [("Квант", "не выбран"), ("У модели", "1 квант"), ("На машине", "1 файл")],
        "noRepo": [("Квант", "не выбран"), ("У модели", "2 кванта"), ("На машине", "2 файла")],
        # There is no file at all: nothing is counted.
        "noFiles": [("Квант", "не выбран"), ("На машине", "нет файлов")],
        # Not read is not «none», and a number nobody knows is not written.
        "libraryUnread": [("Квант", "не выбран"), ("На машине", "читаем…")],
        "asking": [("Квант", "не выбран"), ("У модели", "читаем…"), ("На машине", "2 файла")],
        "refused": [("Квант", "не выбран"), ("У модели", "не прочитано"), ("На машине", "2 файла")],
        "partly": [("Квант", "не выбран"), ("У модели", "не прочитано"), ("На машине", "3 файла")],
        "askingNone": [("Квант", "не выбран"), ("У модели", "читаем…"), ("На машине", "нет файлов")],
        # A file that cannot be started: what is wrong is red, a size nobody knows is not there.
        "parts": [("Квант", "IQ3_S"), ("Бит на вес", "2,8"), ("Качество", "не первый выбор"), ("От F16", "≈18 %"), ("Файл", "1 из 2 частей")],
        "cut": [("Квант", "Q6_K"), ("Размер", "24,5 ГиБ"), ("Бит на вес", "6"), ("Качество", "хороший"), ("От F16", "≈38 %"), ("Файл", "обрезан")],
        "failed": [("Квант", "Q4_K_M"), ("Размер", "17,3 ГиБ"), ("Бит на вес", "4,5"), ("Качество", "обычный баланс"), ("От F16", "≈28 %"), ("Файл на машине", "Zeta-Q4_K_M.gguf")],
        "noGrade": [("Квант", "NVFP4"), ("Размер", "21,0 ГиБ"), ("Бит на вес", "4"), ("Качество", "нет оценки"), ("Файл на машине", "⟦done⟧ Zeta-NVFP4.gguf")],
        "unnamed": [("Квант", "default"), ("Размер", "21,0 ГиБ"), ("Качество", "нет оценки"), ("Файл на машине", "⟦done⟧ Zeta.gguf")],
        "unsized": [("Квант", "Q2_K"), ("Бит на вес", "2"), ("Качество", "не первый выбор"), ("От F16", "≈13 %"), ("Файл на машине", "⟦done⟧ Zeta-Q2_K.gguf")],
        "absentUnsized": [("Квант", "Q2_K"), ("Бит на вес", "2"), ("Качество", "не первый выбор"), ("От F16", "≈13 %"), ("Файл", "нет на машине")],
        "twins": [("Квант", "NVFP4 · 31B"), ("Размер", "21,0 ГиБ"), ("Бит на вес", "4"), ("Качество", "нет оценки"), ("Файл на машине", "⟦done⟧ Zeta-31B-NVFP4.gguf")],
        # Called by its folder on the machine, its file by its own name.
        "folder": [("Квант", "Q4_K_XL"), ("Размер", "22,0 ГиБ"), ("Бит на вес", "4,9"), ("Качество", "обычный баланс"), ("От F16", "≈31 %"), ("Файл на машине", "⟦done⟧ Zeta-UD-Q4_K_XL.gguf")],
        # The library lacks it, the machine has it.
        "copy": [("Квант", "Q8_0"), ("Размер", "30,3 ГиБ"), ("Бит на вес", "8"), ("Качество", "почти без потерь"), ("От F16", "≈50 %"), ("Файл на машине", "⟦done⟧ Zeta-Q8_0.gguf")],
        "copyFresh": [("Квант", "не выбран"), ("У модели", "6 квантов"), ("На машине", "3 файла")],
        # Nobody has said yet what the file is: only what is known of it.
        "returned": [("Квант", "UD-Q8_K_XL"), ("Файл", "нет на машине")],
        # Nor whether it is here.
        "returnedUnread": [("Квант", "UD-Q8_K_XL"), ("На машине", "читаем…")],
        # It is here now, called by its folder.
        **dict.fromkeys(CAME, [("Квант", "Q8_K_XL"), ("Размер", "33,5 ГиБ"), ("Бит на вес", "8,5"), ("Качество", "почти без потерь"), ("От F16", "≈53 %"), ("Файл на машине", "⟦done⟧ Zeta-UD-Q8_K_XL.gguf")]),
        **dict.fromkeys(PART, [("Квант", "Q8_K_XL"), ("Бит на вес", "8,5"), ("Качество", "почти без потерь"), ("От F16", "≈53 %"), ("Файл", "1 из 2 частей")]),
        "goes": [("Квант", "UD-Q8_K_XL"), ("Размер", "33,5 ГиБ"), ("Бит на вес", "8,5"), ("Качество", "почти без потерь"), ("От F16", "≈53 %"), ("Файл", "нет на машине")],
        **dict.fromkeys(("pickedGone", "lockedGone"), [("Квант", "Q5_K_M"), ("Файл", "нет на машине")]),
        "pickedLess": [("Квант", "Q8_K_XL"), ("Бит на вес", "8,5"), ("Качество", "почти без потерь"), ("От F16", "≈53 %"), ("Файл", "1 из 2 частей")],
        "pickedUnread": [("Квант", "Q5_K_M"), ("На машине", "читаем…")],
    }
    #: The card's first line of each scene: the quant it speaks of, its words, its press.
    LINES = {
        "fresh": ("", "Выберите файл. Пунктирная рамка: файл ещё не скачан.", ""),
        "viewer": ("", "Выберите файл. Пунктирная рамка: файл ещё не скачан.", ""),
        "partly": ("", "Выберите файл. Пунктирная рамка: файл ещё не скачан.", ""),
        "foreignSome": ("", "Выберите файл. Все они уже на машине.", ""),
        "none": ("", "На машине нет файлов этой модели. Сначала скачайте любой квант.", ""),
        "askingNone": ("", "На машине нет файлов этой модели. Сначала скачайте любой квант.", ""),
        "noneWhole": ("", "Целого файла на машине нет. Докачайте IQ3_S или скачайте другой.", ""),
        "noneCut": ("", "Целого файла на машине нет. Скачайте Q6_K заново или скачайте другой.", ""),
        "one": ("", "У модели один квант, он уже на машине. Выберите его.", ""),
        "all": ("", "Выберите файл. Все они уже на машине.", ""),
        "noRepo": ("", "Выберите файл. Все они уже на машине.", ""),
        "asking": ("", "Выберите файл. Это файлы на машине.", ""),
        "askingOne": ("", "Выберите файл. Это файлы на машине.", ""),
        "refused": ("", "Выберите файл. Это файлы на машине.", ""),
        "noFiles": ("", "В библиотеке нет файлов этой модели.", ""),
        "picked": ("Q5_K_M", "классический, K-квант, средний. Хранит больше качества, занимает больше места.", ""),
        "reference": ("BF16", "bfloat16. Полная точность — эталон.", ""),
        "folder": ("Q4_K_XL", "классический, K-квант, очень большой. Обычный баланс размера и качества.", ""),
        "unsized": ("Q2_K", "классический, K-квант. Теряет много — не первый выбор.", ""),
        "viewed": ("UD-Q8_K_XL", "Файла нет на машине. Кнопка откроет /hf.", "⟦download⟧ Скачать"),
        "absentUnsized": ("Q2_K", "Файла нет на машине. Кнопка откроет /hf.", "⟦download⟧ Скачать"),
        # Hugging Face has not said yet where it is fetched: there is no press, and no words of one.
        "returned": ("UD-Q8_K_XL", "нет на машине", ""),
        # It is here and nothing is picked: the line says what is to be done, not what the name means.
        **dict.fromkeys(CAME, ("Q8_K_XL", "Файл уже на машине. Выберите его.", "")),
        **dict.fromkeys(PART, ("Q8_K_XL", "в библиотеке 1 из 2 частей, запустить нельзя", "⟦download⟧ Докачать")),
        "goes": ("UD-Q8_K_XL", "Файла нет на машине. Кнопка откроет /hf.", "⟦download⟧ Скачать"),
        **dict.fromkeys(("pickedGone", "lockedGone"), ("Q5_K_M", "нет на машине", "")),
        "pickedLess": ("Q8_K_XL", "в библиотеке 1 из 2 частей, запустить нельзя", "⟦download⟧ Докачать"),
        "parts": ("IQ3_S", "в библиотеке 1 из 2 частей, запустить нельзя", "⟦download⟧ Докачать"),
        "cut": ("Q6_K", "файл обрезан, запустить нельзя", "⟦download⟧ Скачать заново"),
        "failed": ("Q4_K_M", "не загрузился в прошлый раз: out of memory (llama.cpp v1.1.1, 21.12). Запустить можно.", ""),
        "copy": ("Q8_0", "файла нет в библиотеке — машина запустит со своей копии", ""),
        "copyFresh": ("", "Выберите файл. Пунктирная рамка: файл ещё не скачан.", ""),
        "noGrade": ("NVFP4", "Таблица бит Каравана не знает этого имени, поэтому оценки качества нет.", ""),
        "unnamed": ("default", "В имени файла квант не назван, поэтому оценки качества нет.", ""),
        "twins": ("NVFP4 · 31B", "Таблица бит Каравана не знает этого имени, поэтому оценки качества нет.", ""),
        "foreign": ("", "E90 читает только файлы .safetensors. Выберите другой айдишник движка.", ""),
        "foreignPicked": ("Q4_K_M", "Этот айдишник читает только файлы .safetensors: так сказано в его «Форматах весов» на странице «Движки».", ""),
        "blocked": ("E33 · Basalt", "заблокирован для модели", ""),
        "blocksReading": ("", "Читаются разрешения движков для модели…", ""),
        "blocksUnread": ("", "Разрешения движков не прочитаны.", ""),
        # No engine is picked: nothing is said of engines here.
        "noEngineUnread": ("", "Выберите файл. Пунктирная рамка: файл ещё не скачан.", ""),
        "locked": ("", "Сборка зафиксирована: чтобы её менять, снимите фиксацию тумблером «Зафиксировать».", ""),
        "starting": ("Q5_K_M", "классический, K-квант, средний. Хранит больше качества, занимает больше места.", ""),
    }
    #: What stands at the right of that line, where it is not the three signs.
    LEGENDS = {"all": ["размер в ГиБ"], "noRepo": ["размер в ГиБ"], "foreignSome": ["размер в ГиБ"], "foreignPicked": ["размер в ГиБ"], "twins": ["размер в ГиБ"], "one": [], "noFiles": [],
               "asking": [ASKS], "askingOne": [ASKS], "askingNone": [ASKS], "returned": [ASKS], "cameAsking": [ASKS], "camePartAsking": [ASKS], "refused": [SILENT],
               "partly": ["Hugging Face не ответил о beta/Zeta-GGUF, видны не все файлы."]}

    def __init__(self, got):
        self.stops = got["stops"]
        self.catalog = got["catalog"]
        self.copies = got["copies"]
        self.html = got["draft"]
        self.at = {name: Step(html) for name, html in self.html.items() if name not in self.UNREAD}
        self.hands_said, self.langs = got["hands"], got["langs"]

    def facts(self):
        at = self.at
        for name, want in self.FACTS.items():
            if name in at:
                assert at[name].facts == want, (name, at[name].facts)
        # What is known is told from what is not, and what is wrong is red.
        states = {(name, key): at[name].fact(key)["data-t-state"] for name, key in (("fresh", "quant"), ("fresh", "model"), ("fresh", "here"), ("none", "here"), ("noneWhole", "here"), ("asking", "model"), ("refused", "model"), ("noGrade", "grade"), ("picked", "grade"))}
        assert states == {("fresh", "quant"): "none", ("fresh", "model"): "known", ("fresh", "here"): "known", ("none", "here"): "none", ("noneWhole", "here"): "none",
                          ("asking", "model"): "reading", ("refused", "model"): "unread", ("noGrade", "grade"): "none", ("picked", "grade"): "known"}, states
        tones = {name: at[name].fact("file")["class"].split() for name in ("picked", "viewed", "parts", "cut", "failed", "returned")}
        assert {name: next((one for one in tone if one != "is-cut"), "") for name, tone in tones.items()} == {"picked": "", "viewed": "is-warn", "parts": "is-bad", "cut": "is-bad", "failed": "", "returned": "is-warn"}, tones
        # A long name is cut in its place, and whole in its hover; the grade that is not there says why.
        assert "is-cut" in tones["picked"] and at["picked"].fact("file")["title"] == "Zeta-Q5_K_M.gguf", at["picked"].fact("file").attrs
        assert at["noGrade"].fact("grade")["title"] == "Таблица бит Каравана этот квант не весит." and at["parts"].fact("file")["title"] == "в библиотеке 1 из 2 частей — сначала докачайте остальные на /hf", at["parts"].fact("file").attrs
        assert at["picked"].fact("grade").all(None, **{"class": "launch-quant-dot is-high"}), ("the colour of its grade stands by the word", at["picked"].fact("grade"))
        assert [name for name, step in at.items() if re.search(r"\b0,0 ГиБ|NaN|undefined|null", step.stage.says)] == [], "negative: a number nobody knows is not written"

    def ends(self):
        """At the right of the row: what a quant is, always; the way to undo the pick, while there is one and it may be undone."""
        for name, step in self.at.items():
            link = step.row.one("machine-build-quant-help")
            assert (link.says, link["href"]) == ("⟦help⟧ Что это значит?", "/quants") and "data-launch-catalog" in link.attrs and "target" not in link.attrs, (name, link.attrs)
        clears = {name for name, step in self.at.items() if step.row.all("machine-build-empty")}
        shown = {name for name in self.LINES if self.LINES[name][0] and name != "blocked"}
        assert clears == shown - {"starting"} and "picked" in clears and "viewed" in clears, ("with nothing picked, locked or starting there is nothing to undo", clears ^ shown)
        press = self.at["picked"].row.one("machine-build-empty", "quant")
        assert (press.says, press["data-build-empty"], press.shut) == ("⟦close⟧ Убрать выбор", "quant", False), press.attrs

    def line(self):
        for name, want in self.LINES.items():
            step = self.at[name]
            assert step.said == want, (name, step.said)
            assert step.parts == (["line", "bars"] if step.bars else ["line"]), (name, step.parts)
            assert step.legend == self.LEGENDS.get(name, self.SIGNS), (name, step.legend)
        assert set(self.LINES) == set(self.at), ("every scene is read", set(self.LINES) ^ set(self.at))
        # Words cut on the page are whole in their hover, and the reason of a failed load says there what its log said.
        whole = {name: self.at[name].words["title"] for name in ("picked", "failed", "foreign", "viewed")}
        assert whole["picked"] == self.LINES["picked"][1] and "В журнале: «alloc: out of memory»" in whole["failed"], whole
        assert whole["foreign"] == "Так сказано в «Форматах весов» этого айдишника на странице «Движки».", whole["foreign"]
        states = {name: self.at[name].words["data-t-state"] for name in ("fresh", "picked", "viewed", "parts", "cut", "failed", "noGrade", "foreign", "foreignPicked", "blocked", "blocksReading", "blocksUnread", "locked")}
        assert states == {"fresh": "hint", "picked": "here", "viewed": "absent", "parts": "parts", "cut": "broken", "failed": "failed", "noGrade": "here", "foreign": "foreign", "foreignPicked": "foreign",
                          "blocked": "blocked", "blocksReading": "reading", "blocksUnread": "unread", "locked": "locked"}, states
        again = self.at["blocksUnread"].line.tags("button")
        assert [press.says for press in again] == ["Попробовать снова"] and "data-launch-retry" in again[0].attrs and not self.at["blocksReading"].line.tags("button"), again

    def fetched(self):
        """The press opens /hf with the file ticked, named with its quant (#772: a repository may hold two models of one quant), and says that nothing is
        downloaded by itself."""
        press = {name: self.at[name].line.one("launch-quant-load") for name in ("viewed", "parts", "cut")}
        assert {name: one["href"] for name, one in press.items()} == {name: f"/hf?repo=acme%2FZeta-GGUF&file=Zeta-{quant}{part}.gguf&pick={quant}"
                                                                     for name, quant, part in (("viewed", "UD-Q8_K_XL", ""), ("parts", "IQ3_S", "-00001-of-00002"), ("cut", "Q6_K", ""))}, press
        assert press["viewed"]["title"] == "Откроет /hf и отметит файлы UD-Q8_K_XL. Скачивание не начнётся само.", press["viewed"].attrs
        for name, one in press.items():
            assert one.tag == "a" and "data-launch-catalog" in one.attrs and "target" not in one.attrs and "tabindex" not in one.attrs, (name, "the keyboard comes to it, and the launch is there when the person is back", one.attrs)
            assert one["href"] == self.at[name].card.one("launch-quant-fetch", next(bar["data-quant-key"] for bar in self.at[name].bars if bar["aria-pressed"] == "true"))["href"], (name, "the sign under the bar does the same")

    def path(self):
        """The path at the left keeps its words: the quant picked, and for one that is only looked at still what is to be done."""
        said = {name: step.path.tags("strong")[0].says for name, step in self.at.items()}
        only = ("fresh", "viewed", "parts", "cut", "none", "returned", "goes", *self.CAME, *self.PART)
        assert {name: said[name] for name in only} == dict.fromkeys(only, "Выбрать квант"), said
        assert (said["picked"], said["failed"].split(" · ")[0], said["twins"].split(" · ")[0]) == ("Q5_K_M · 20 ГиБ", "Q4_K_M", "NVFP4") or said["picked"].startswith("Q5_K_M"), said

    def catalog_question(self):
        assert len(self.catalog) == 21
        for row in self.catalog:
            log, when = row["log"], row["when"]
            if when in ("label", "record"):
                assert len(log) == 1 and "изменилась" in log[0], row
                continue
            assert f'c22020 ({row["name"]})' in log[0], row
            if when == "same":
                assert log[1:] == [["save", "c22020", row["word"]], ["start", "c22020"]], row
            elif when == "cancel":
                assert len(log) == 1, row
            else:
                assert len(log) == 2 and "изменилась" in log[1], row

    def copy_question(self):
        assert len(self.copies) == 18
        for row in self.copies:
            log, when = row["log"], row["when"]
            assert not row["busy"], row
            if when.startswith("refused"):
                assert isinstance(log[-1], str) and "переходник" in log[-1], row
                if when == "refused":
                    assert len(log) == 1, row
                else:
                    assert "c22020 (Zeta Q5)" in log[0] and log[1:-1] == ["read"], row
                continue
            if when in ("late", "missing", "different", "building"):
                assert len(log) == 1 and "изменилась" in log[0], row
                continue
            assert "c22020 (Zeta Q5)" in log[0] and ("Neighbour" in log[0]) == row["stop"], row
            reads = ["read"]
            if row["stop"] and when != "read":
                reads += [["stop", "c22007"], "read"]
            if when == "fresh":
                assert log[1:] == reads + [["save", row["file"]], ["start", "c22020"]], row
            else:
                assert log[1:-1] == reads and "изменилась" in log[-1], row

    def during_stop(self):
        assert len(self.stops) == 10
        for row in self.stops:
            assert not row["busy"], row
            if row["during"] in ("gone", "changed"):
                assert not row["fixed"] and len(row["log"]) == 2 and row["log"][0] == "stop", row
                assert ("нет в библиотеке" if row["during"] == "gone" else "изменилась") in row["log"][1], row
            else:
                assert row["log"] == ["stop", "save", "start"], row

    def gone(self):
        """A file deleted since it was picked, or a part of it, is no quant of a launch (#772): the path says what is wrong with it and asks for a quant, there is nothing to lock, and a
        lock that stood is off, so that another file may be picked. While the library is not read nobody knows, and the pick stands."""
        at = {name: Tree.of(self.html[name]) for name in ("picked", "pickedGone", "lockedGone", "pickedLess", "pickedUnread")}
        said = {name: (page.one("machine-build-step", "quant").tags("strong")[0].says, page.one("machine-build-step", "quant")["data-t-state"], page.one("machine-build-phase").says,
                       page.one("launch-safety-toggle", "new:fix")["data-t-state"], page.one("launch-safety-toggle", "new:fix").shut) for name, page in at.items()}
        first, second, third = (f"Собирается шаг {n} из 3 · {what}" for n, what in ((1, "выберите айдишник движка"), (2, "выберите квант"), (3, "настройки по желанию")))
        assert said == {"picked": ("Q5_K_M · 20,2 ГиБ", "done", first, "missing", True),
                        "pickedGone": ("Q5_K_M · нет на машине", "bad", second, "missing", True), "lockedGone": ("Q5_K_M · нет на машине", "bad", second, "missing", True),
                        "pickedLess": ("Q8_K_XL · 1 из 2 частей", "bad", second, "missing", True), "pickedUnread": ("Q5_K_M · 20,2 ГиБ", "done", third, "lockable", False)}, said

    def pressed(self):
        """What may be pressed: a whole file is picked, one that is not here or not whole is looked at, one the engine cannot take is neither."""
        at = self.at
        assert [(one.name.split(" · ")[0], "data-build-card" in one.attrs, one.shut) for one in at["parts"].bars] == [
            ("UD-IQ1_S", False, False), ("IQ3_S", False, False), ("Q4_K_M", True, False), ("Q5_K_M", True, False), ("Q8_0", False, False), ("UD-Q8_K_XL", False, False), ("BF16", False, False)], at["parts"].bars
        assert all(one.shut for name in ("foreign", "blocked", "blocksReading", "blocksUnread") for one in at[name].bars), "none of these can be taken"
        assert [one.name.split(" · ")[0] for one in at["foreignSome"].bars if not one.shut] == ["BF16"], at["foreignSome"].bars
        assert {name: [one.name.split(" · ")[0] for one in step.bars if one["aria-pressed"] == "true"] for name, step in at.items() if name in ("fresh", "picked", "viewed", "failed", "folder")} == {
            "fresh": [], "picked": ["Q5_K_M"], "viewed": ["UD-Q8_K_XL"], "failed": ["Q4_K_M"], "folder": ["Q4_K_XL"]}
        assert (at["viewer"].stage.says, [one.attrs for one in at["viewer"].bars]) == (at["fresh"].stage.says, [one.attrs for one in at["fresh"].bars]), "who is not an administrator reads and picks the same, as before #749"
        said = [tuple(one) for one in self.hands_said["said"]]
        assert said == [("a file here", "Zeta-Q5_K_M.gguf", "", "params"), ("the same again", "", "", "quant"), ("a file that is not here", "", "UD-Q8_K_XL", "quant"), ("the pick cleared", "", "", "quant"),
                        ("one looked at, then one picked", "Zeta-Q4_K_M.gguf", "", "params"), ("and back", "", "Q8_0", "quant"), ("looked at no more", "", "", "quant"), ("no engine yet", "Zeta-Q5_K_M.gguf", "", "engine"),
                        ("came whole", "Zeta-UD-Q8_K_XL.gguf", "", "params"), ("came in part", "", "", "quant")], said
        # The bar of the file that has come is the one marked, the only one of that file; it is not said to be picked, for it is not.
        for name in (*self.CAME, *self.PART):
            bars = [one for one in at[name].bars if "UD-Q8_K_XL" in one.name]
            assert [(one["aria-pressed"], one["data-t-state"], one.shut) for one in bars] == [("true", "ok" if name in self.CAME else "dim", False)], (name, [(one.name, one["data-t-state"]) for one in bars])
        assert self.hands_said["asked"] == ["acme/Zeta-GGUF"], ("Hugging Face is asked once, however many drawings there are", self.hands_said["asked"])

    def unread(self):
        """The library has not been read: no chart, and never «no files», nor that the file looked at is not here."""
        for name in self.UNREAD:
            stage = Tree.of(self.html[name]).one("machine-build-stage")
            facts = [(fact.tags("dt")[0].says, fact.tags("dd")[0].says) for fact in stage.all("machine-build-fact")]
            assert facts == self.FACTS[name] and not re.search("нет (?:файлов|на машине)", stage.says) and not stage.all("machine-build-card") and not stage.all("machine-build-quant-card"), (name, stage.says)

    def tongues(self):
        """Every language has every word, its own; in Arabic a phrase with a number in it is laid out by itself, or the number stands on its wrong side."""
        for code, scenes in self.langs.items():
            for name, html in scenes.items():
                stage = Tree.of(html).one("machine-build-stage")
                assert not re.search(r"undefined|NaN|\{\w+\}|\b(?:quant|machine|path|launch|engine)[A-Z]\w+", stage.says), (code, name, stage.says)
                assert not re.search("[А-Яа-я]", stage.says), (code, name, "a word of another language", stage.says)
                if code != "ar":
                    continue
                for one in stage.walk():
                    text = "".join(child for child in one.children if isinstance(child, str))
                    if re.search(r"[؀-ۿ]", text) and re.search(r"\d", text):
                        assert one.tag == "bdi" or one["dir"] == "auto", (name, "a phrase with a number in it", one, text)
        en = Step(self.langs["en"]["picked"])
        assert en.facts[:3] == [("Quant", "Q5_K_M"), ("Size", "20.2 GiB"), ("Bits per weight", "5.3")] and en.said[1] == "classic, K-quant, medium. Keeps more quality, costs more space.", (en.facts, en.said)


class Saved:
    """What the step says of a saved build, scene by scene."""

    SIGNS, ASKS, SILENT = Draft.SIGNS, Draft.ASKS, Draft.SILENT
    MEANT = "классический, K-квант, средний. Обычный баланс размера и качества."
    GONE = [("Квант", "Q8_0"), ("Размер", "30,3 ГиБ"), ("Бит на вес", "8"), ("Качество", "почти без потерь"), ("От F16", "≈50 %"), ("Файл", "нет в библиотеке")]
    FACTS = {
        "running": [("Квант", "Q4_K_M"), ("Размер", "17,3 ГиБ"), ("Бит на вес", "4,5"), ("Качество", "обычный баланс"), ("От F16", "≈28 %"), ("Файл на машине", "⟦done⟧ Zeta-Q4_K_M.gguf")],
        "twin": [("Квант", "NVFP4 · 31B"), ("Размер", "21,0 ГиБ"), ("Бит на вес", "4"), ("Качество", "нет оценки"), ("Файл на машине", "⟦done⟧ Zeta-31B-NVFP4.gguf")],
        "gone": GONE, "oneGone": GONE,
        # Nobody has said what the file is: its name is the record's.
        "goneAsking": [("Квант", "Q8_0"), ("Файл", "нет в библиотеке")], "goneSilent": [("Квант", "Q8_0"), ("Файл", "нет в библиотеке")],
        "goneNowhere": [("Квант", "Q3_K_L"), ("Файл", "нет в библиотеке")], "oneOther": [("Квант", "Q3_K_L"), ("Файл", "нет в библиотеке")],
        # The machine has it, the library does not.
        "copy": Draft.FACTS["copy"],
        "copyAsking": [("Квант", "Q8_0"), ("Бит на вес", "8"), ("Качество", "почти без потерь"), ("От F16", "≈50 %"), ("Файл на машине", "⟦done⟧ Zeta-Q8_0.gguf")],
        "parts": Draft.FACTS["parts"], "cut": Draft.FACTS["cut"], "loadFailed": Draft.FACTS["failed"],
        "unsaid": [("Квант", "не сказано"), ("У модели", "6 квантов"), ("На машине", "2 файла")],
        "unsaidOne": [("Квант", "не сказано"), ("У модели", "1 квант"), ("На машине", "1 файл")],
        "unsaidNone": [("Квант", "не сказано"), ("На машине", "нет файлов")],
        "unread": [("Квант", "Q4_K_M"), ("На машине", "читаем…")],
    }
    #: The card's first line; None: it has nothing to say of a quant, only what the signs mean, or it is not there.
    LINES = {
        "running": ("Q4_K_M", MEANT, ""), "mounted": ("Q4_K_M", MEANT, ""), "one": ("Q4_K_M", MEANT, ""), "oneAsking": ("Q4_K_M", MEANT, ""),
        "twin": ("NVFP4 · 31B", Draft.LINES["twins"][1], ""),
        "gone": ("Q8_0", "Файла нет в библиотеке. Кнопка откроет /hf.", "⟦download⟧ Скачать"), "oneGone": ("Q8_0", "Файла нет в библиотеке. Кнопка откроет /hf.", "⟦download⟧ Скачать"),
        # Nobody has said where it is fetched: no press, and no words of one.
        "goneAsking": ("Q8_0", "Файла нет в библиотеке.", ""), "goneSilent": ("Q8_0", "Файла нет в библиотеке.", ""),
        "goneNowhere": ("Q3_K_L", "Файла нет в библиотеке.", ""), "oneOther": ("Q3_K_L", "Файла нет в библиотеке.", ""),
        "copy": Draft.LINES["copy"], "copyAsking": Draft.LINES["copy"],
        "parts": Draft.LINES["parts"], "cut": Draft.LINES["cut"], "loadFailed": Draft.LINES["failed"],
        "unsaid": None, "unsaidOne": None, "unsaidNone": ("", "В библиотеке нет файлов этой модели.", ""), "unread": None,
    }
    LEGENDS = {"twin": ["размер в ГиБ"], "one": [], "oneGone": [], "oneOther": [], "unsaidOne": [], "unsaidNone": [], "unread": [], "goneAsking": [ASKS], "copyAsking": [ASKS], "oneAsking": [ASKS], "goneSilent": [SILENT]}
    #: What stands under the bar of the build's own, by its quant; None: no bar is marked.
    OWN = {**dict.fromkeys(("running", "mounted", "oneAsking", "loadFailed"), ("Q4_K_M", ["эта сборка"])), "twin": ("NVFP4", ["эта сборка"]), "gone": ("Q8_0", ["эта сборка"]), **dict.fromkeys(("copy", "copyAsking"), ("Q8_0", ["⟦done⟧ эта сборка"])),
           "parts": ("IQ3_S", ["эта сборка"]), "cut": ("Q6_K", ["эта сборка"]), "goneAsking": None, "goneSilent": None, "goneNowhere": None, "oneOther": None, "unsaid": None}
    #: With no file to choose from there is no chart.
    BARE = {"one", "oneGone", "unsaidOne", "unsaidNone", "unread"}

    def __init__(self, got):
        self.at, self.released_said = {name: Step(html) for name, html in got["saved"].items()}, got["released"]

    def facts(self):
        at = self.at
        for name, want in self.FACTS.items():
            assert at[name].facts == want, (name, at[name].facts)
        tones = {name: [one for one in at[name].fact("file")["class"].split() if one != "is-cut"] for name in ("running", "gone", "goneNowhere", "copy", "parts")}
        assert tones == {"running": [], "gone": ["is-bad"], "goneNowhere": ["is-bad"], "copy": [], "parts": ["is-bad"]}, tones
        for name, step in at.items():
            assert [one.says for one in step.row.all("machine-build-quant-help")] == ["⟦help⟧ Что это значит?"] and not step.row.all("machine-build-empty"), (name, "nothing is picked here, so nothing is undone")

    def line(self):
        for name, want in self.LINES.items():
            step = self.at[name]
            if want is None:
                assert not step.card.all("machine-build-quant-line"), (name, step.card)
                assert ("line" in step.parts) is bool(self.LEGENDS.get(name, self.SIGNS)), (name, step.parts)
            else:
                assert step.said == want, (name, step.said)
            assert [one.says for one in step.card.all("launch-quant-legend")] == self.LEGENDS.get(name, self.SIGNS), (name, step.card)
        press = self.at["gone"].line.one("launch-quant-load")
        assert press["href"] == "/hf?repo=acme%2FZeta-GGUF&file=Zeta-Q8_0.gguf&pick=Q8_0", press.attrs

    def bars(self):
        for name, want in self.OWN.items():
            step = self.at[name]
            assert step.own == ([want] if want else []), (name, step.own)
        own = [one["data-t-id"] for one in self.at["authors"].bars if one["aria-current"] == "true"]
        assert own == ["quant:Zeta-GGUF/beta/Q4_K_M/Zeta-Q4_K_M.gguf"], ("the saved path distinguishes two authors' files of one name", own)
        assert [one.name for one in self.at["twin"].bars if one["aria-current"] == "true"][0].endswith("Zeta-31B-NVFP4.gguf"), "of two files of one name, the build's"
        assert "is-absent" in self.at["gone"].bar("Q8_0")["class"].split() and "is-own" in self.at["gone"].bar("Q8_0")["class"].split(), "a red frame (launch-quant.css)"
        for name, step in self.at.items():
            assert bool(step.bars) is (name not in self.BARE), (name, step.parts)
            assert not [one for one in step.bars if one.tag == "button" or "data-build-card" in one.attrs or "data-quant-focus" in one.attrs], (name, "seen, not pressed")
            assert all("tabindex" not in one.attrs for one in step.card.all("launch-quant-fetch")), (name, "the keyboard comes to «download» here: nothing else has it")
        view = self.at["running"].card.one("launch-quant-viewport")
        assert (view["tabindex"], view.name) == ("0", "Квант"), ("the keys turn the row", view.attrs)

    def change(self):
        for name, (words, stops, frees) in EngineSaved.STATES.items():
            said, presses = self.at[name].change
            assert (said, list(presses)) == (words, (["Остановить"] if stops else []) + ["Снять фиксацию"]), (name, said, list(presses))
            assert ("data-build-fix" in presses["Снять фиксацию"].attrs, presses["Снять фиксацию"].shut) == (frees, not frees), (name, presses)
            if stops:
                assert {attr: presses["Остановить"][attr] for attr in EngineSaved.STOP} == EngineSaved.STOP, (name, presses)
        for name, step in self.at.items():
            alone = name in ("one", "oneGone", "unsaidOne")
            assert step.parts[-1] == "change" and step.parts[:-1] == [part for part, there in (("line", self.LINES.get(name, 1) or self.LEGENDS.get(name, 1)), ("bars", name not in self.BARE)) if there], (name, step.parts)
            assert (step.change == ("у модели он один", {})) is alone, (name, step.change)
        assert all("тумблер" not in step.stage.says for step in self.at.values()), "the line over the step that named the two switches is gone"

    def released(self):
        file = "Zeta-GGUF/acme/Q8_0/Zeta-Q8_0.gguf"
        assert self.released_said == [True, "", file, file, {"state": "cached"}], self.released_said

    def path(self):
        said = {name: self.at[name].path.tags("strong")[0].says for name in ("running", "gone", "goneNowhere", "copy", "parts", "unsaid")}
        assert said == {"running": "Q4_K_M", "gone": "Q8_0 · нет в библиотеке", "goneNowhere": "Q3_K_L · нет в библиотеке", "copy": "Q8_0 · копия на машине", "parts": "IQ3_S · 1 из 2 частей", "unsaid": "не сказано"}, said


def scenes():
    node = find_node()
    if node is None:
        return None
    path = ROOT / "scripts" / ".probe_quant_step.tmp.mjs"
    path.write_text(PROBE, encoding="utf-8")
    try:
        done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path), capture_output=True, text=True, cwd=ROOT, timeout=120,
                              env={**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "", "TZ": "UTC"})
    finally:
        path.unlink(missing_ok=True)
    if done.returncode:
        sys.exit(f"quant step: the probe failed\n{done.stdout[-3000:]}{done.stderr[-3000:]}")
    return json.loads(done.stdout)


def main():
    got = scenes()
    if got is None:
        print("quant step: SKIPPED — no node")
        return 0
    failed = 0
    for kind in (Draft, Saved):
        whole = kind(got)
        for name in [one for one in vars(kind) if not one.startswith("_") and callable(getattr(kind, one))]:
            try:
                getattr(whole, name)()
            except (AssertionError, KeyError, IndexError) as wrong:
                failed += 1
                print(f"FAIL {kind.__name__}.{name}: {wrong!r}"[:1600])
    print(f"quant step: {'FAILED, ' + str(failed) + ' of the claims' if failed else 'OK — the facts, the first line, what may be pressed, in six languages'}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
