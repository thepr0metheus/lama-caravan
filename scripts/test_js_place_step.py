#!/usr/bin/env python3
"""The step «Place» of a machine's page as a person reads it (issue #753, the owner's choice of 2026-12-27, «места строками»): the row of facts, what is to be known
first, a row a place, the parts of the build, and the plan under them. The page's own modules draw the launch block in node over a controller made up here, wired as
main.js wires them, in the page's own Russian words; the test reads the words on it and what may be pressed (scripts/_page_tree.py). What the step asks and when is
test_js_places_ask.py's; the figures themselves are the controller's (rust/crates/admin/src/fleet/ram_plan/train/places).

  * the 22 fillings of the accepted mock-up, thirteen of a saved build and nine of a new one, word for word, and the plans «Положить сюда» lays on them;
  * a place where the start would be refused has no press, one nobody refuses has it and a warning, and the controller's word alone decides which;
  * the plan says whether it goes, then what stops for it; its start is the one «Power» makes, and the controller's word on it opens and shuts it;
  * a guest reads the same rows and is given nothing that starts or writes: what holds the start back from everybody is said first, then whose it is; an administrator
    the caravan names after the first drawing is given the presses at the next one;
  * nothing is promised before an answer, and none is told apart from «it does not go»;
  * the bars of all the places are drawn to one scale, and who holds a place stands on its bar;
  * nothing is left unsaid in any of the six languages.

Run: python3 scripts/test_js_place_step.py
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

ROOT = Path(__file__).resolve().parent.parent
PROBE = r"""
import "./_js_globals.mjs";
import { readFileSync } from "node:fs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const { LANG_KEY } = await import("../static/js/i18n-data.js");
localStorage.setItem(LANG_KEY, "ru");
const I18N = await import("../static/js/i18n.js");
await I18N.initLanguage();
const { setState, setTopology } = await import("../static/js/state.js");
const { AliasCatalogReader, PlannedBuild } = await import("../static/js/build-values.js");
const { CellDetails } = await import("../static/js/cell-details.js");
const { CellFit } = await import("../static/js/cell-fit.js");
const { LaunchGroup } = await import("../static/js/launch-target.js");
const { LibraryLack } = await import("../static/js/library-lack.js");
const { ModelCode } = await import("../static/js/model-code.js");
const { MachineBuild } = await import("../static/js/machine-build.js");
const { MachineMap } = await import("../static/js/machine-head.js");
const { MachineModels } = await import("../static/js/machine-models.js");
const { MachinePlan } = await import("../static/js/machine-placement.js");
const { ModelFitsReading } = await import("../static/js/model-fits.js");
const { OnDemand } = await import("../static/js/on-demand.js");
const { PartPlanAsk } = await import("../static/js/part-places.js");
const { RamPlanAsk } = await import("../static/js/ram-plan.js");

const settled = async () => { for (let i = 0; i < 12; i += 1) await new Promise((done) => setImmediate(done)); };
const GIB = 2 ** 30;
/** MiB of a figure in GiB: the controller answers with MiB. */
const M = (gib) => Math.round(gib * 1024);

// ── the machine and its engines ──────────────────────────────────────────────────────────────────────
const CARDS = [{ index: 0, name: "NVIDIA GeForce RTX 3090", available: true, memoryTotalMiB: 24576, memoryFreeMiB: 21238 },
  { index: 1, name: "NVIDIA GeForce RTX 5090", available: true, memoryTotalMiB: 32607, memoryFreeMiB: M(8.8) }];
const RAM = { totalGb: 60.5, usedGb: 33.4 };
/** Who runs there: two small models on GPU 0, a large one over GPU 1 and the RAM. */
const FINCH = { cellId: "finch", name: "Finch-ASR", gpuMem: { 0: M(2.3) }, ram: 0.3 }, WREN = { cellId: "wren", name: "Wren-ASR", gpuMem: { 0: 24576 - 21238 - M(2.3) }, ram: 0.3 };
const HERON = { cellId: "heron", name: "Heron-35B", gpuMem: { 1: 32607 - M(8.8) }, ram: 24.4 };
const ENGINES = JSON.parse(readFileSync(new URL("../contract/controller.json", import.meta.url))).runners.map((row) => ({ ...row, registered: true, package: "catalog" }));
const CATALOG = [...ENGINES, { id: "whisper", name: "whisper" }];
const id = (number, engine, resolvedVersion) => ({ number, rowId: `row-${number}`, name: null, engine, version: null, resolvedVersion, place: null, assemblies: 1, commands: 3, missingMachines: [], commandOffers: 0, reservedFlags: [], fromCommands: false, serviceFields: [] });
const IDS = [id("E3", "llama-server", "v1.1.1"), id("E5", "llama-server", "v1.2.0"), id("E21", "vllm", "0.11.0"), id("E33", "basalt", "0.8.0"), id("E40", "whisper", "1.8.0")];
setState({ runners: ENGINES, models: [], artifacts: [] });
setTopology({ nodes: [{ id: "box", name: "studio" }] });

// ── what the controller answers ──────────────────────────────────────────────────────────────────────
const BLANK = { here: false, freed: false, fit: "unsized", starts: true, byPeak: false, sizeMiB: null, takesMiB: null, leavesMiB: null, spillsMiB: null, ramMiB: null, needMiB: null, shortMiB: null, percent: null, modelMiB: null, refusal: null };
const card = (n, fit = "unsized", over = {}) => ({ ...BLANK, place: "card", card: n, name: CARDS[n].name, totalMiB: CARDS[n].memoryTotalMiB, freeMiB: CARDS[n].memoryFreeMiB, fit, ...over });
const ram = (fit = "unsized", over = {}) => ({ ...BLANK, place: "ram", totalMiB: M(60.5), freeMiB: M(27.1), roomMiB: M(20.7), partMiB: null, fit, ...over });
/** A build of `size` MiB on card `n`: whole, or as much of it as there is room for. */
const laid = (n, size, over = {}) => {
  const free = over.freeMiB ?? CARDS[n].memoryFreeMiB;
  return size <= free ? card(n, "whole", { sizeMiB: size, takesMiB: size, leavesMiB: free - size, ...over }) : card(n, "spills", { sizeMiB: size, takesMiB: free, spillsMiB: size - free, ...over });
};
/** An engine that takes `percent` of a card, whatever its model of `model` GiB. */
const share = (n, percent, model) => { const takes = Math.round(CARDS[n].memoryTotalMiB * percent / 100); return card(n, "cardShort", { starts: false, sizeMiB: takes, takesMiB: takes, needMiB: takes, shortMiB: takes - CARDS[n].memoryFreeMiB, percent, modelMiB: M(model) }); };
const slow = (size) => ram("processor", { sizeMiB: size, takesMiB: size, leavesMiB: M(20.7) - size });
const ramShort = (size, need, over = {}) => ram("ramShort", { starts: false, sizeMiB: size, takesMiB: size, needMiB: M(need), shortMiB: M(need) - (over.roomMiB ?? M(20.7)), ...over });
const never = (row, refusal, over = {}) => ({ ...row, fit: "never", starts: false, refusal, ...over });
const NEEDS_CARD = (engine) => ({ error: `${engine} requires a GPU`, key: "trainGpu", params: { engine } }), FIRST = { error: "the first GPU must be sm_120, e.g. RTX 5090", key: "trainFirst", params: {} };
const GROUPED = (cards) => ({ error: `its on-demand group puts it on ${cards}`, key: "onDemandPicksPlace", params: { cards } });
const now = (cards, over = {}) => ({ cards, running: false, confirmed: true, starts: true, refusal: null, sizeMiB: null, takesMiB: null, spillsMiB: null, ramMiB: null, ...over });
const answer = (places, stands, over = {}) => ({ ok: true, hostId: "box", cellId: "c1", running: !!stands?.running, group: null, now: stands, places, best: null, ...over });
/** The same with a build that stands at the row `n`: what it takes there is what it takes as it is kept. */
const stood = (rows, n, over = {}) => {
  const { card: at, place, sizeMiB, takesMiB, spillsMiB, ramMiB, starts, refusal } = Object.assign(rows[n], { here: true });
  return answer(rows, now(place === "ram" ? [] : [at], { sizeMiB, takesMiB, spillsMiB, ramMiB, starts, refusal }), over);
};
const at = (place) => (place === "ram" ? { place: "ram", card: null } : { place: "card", card: place });
const OPEN = { starts: true, card: null, ram: null, refusal: null };
/** The controller's candidate of a build laid at `place`, `over` MiB of it past the card, and its word on the start. */
const candidate = (place, { config = {}, over = 0, totalMiB = 0, start = OPEN, engineId = "E3" } = {}) => ({ ok: true, parts: null, start,
  train: { config: { ...config, DEVICE: place === "ram" ? "" : `CUDA${place}` }, values: {}, engineId, argv: [], changes: [], changedBytes: 0, ramShortGiB: 0,
    layout: { cards: place === "ram" ? [] : [place], primary: place === "ram" ? null : place, modes: [], mode: "none", adjustable: false, shares: [], partners: [], yields: true },
    memory: { cards: place === "ram" ? [] : [{ card: place, totalBytes: totalMiB * 2 ** 20, freeMiB: CARDS[place].memoryFreeMiB, shortGiB: over / 1024, releaseMiB: 0, weightsBytes: 0, cacheBytes: 0, partsBytes: 0 }],
      modelBytes: 0, weightsBytes: 0, ramWeightsBytes: 0, ramCacheBytes: 0, ramLowerBytes: 0, residentExpertsBytes: 0, ramDenseBytes: 0, inWeights: [], diskParts: [] } } });
const part = (kind, field, gib, over = {}) => ({ kind, role: null, fileField: field, bytes: gib === null ? null : Math.round(gib * GIB), now: null, recommend: null,
  places: [{ place: "ram", card: null, may: true, error: null, key: null, params: null, fields: { [`${kind.toUpperCase()}_AT`]: "ram" } }], ...over });
const byRule = (n) => ({ place: "card", card: n, by: "rule", field: null });
/** A refusal as the page's own calls throw it (utils.js `api`), and an answer that did not come. */
const refusal = (key, error, params = {}) => Object.assign(new Error(error), { data: { ok: false, key, error, params }, status: 502 });
const SILENT = Object.assign(new Error("no answer"), { data: null });

// ── the library ──────────────────────────────────────────────────────────────────────────────────────
const file = (path, gib, over = {}) => ({ path, format: "gguf", kind: "model", size: Math.round(gib * GIB), sizeGb: gib, ...over });
/** A pack: its sections by their sizes in GiB, and `more` of them, `left` GiB together. */
const pack = (path, named, more, left) => {
  const gib = { ...named, ...Object.fromEntries(Array.from({ length: more }, (_, i) => [`s${i}`, left / more])) };
  return file(path, Object.values(gib).reduce((a, b) => a + b, 0), { format: "basalt", sections: Object.fromEntries(Object.entries(gib).map(([name, size]) => [name, Math.round(size * GIB)])) });
};
const at_ = (name, quant, of = `${name}-${quant}`) => `${name}/acme/${quant}/${of}.gguf`;
const MINI = at_("Zeta-Mini", "UD-Q4_K_XL"), MINI_SEES = at_("Zeta-Mini", "BF16", "mmproj-Zeta-Mini-BF16"), MINI_DRAFT = at_("Zeta-Mini", "Q8_0", "draft-Zeta-Mini-Q8_0");
const BIG = at_("Zeta-35B", "Q4_K_S"), EIGHT = at_("Zeta-8B", "Q8_0"), EIGHT_SEES = at_("Zeta-8B", "F16", "mmproj-Zeta-8B-F16"), VOICE = at_("Zeta-Voice-3B", "Q4_K_M"), VOICE_HEARS = at_("Zeta-Voice-3B", "Q8_0", "mmproj-Zeta-Voice-3B-Q8_0");
const GONE = at_("Zeta-E4B", "Q4_0"), GONE_SEES = at_("Zeta-E4B", "Q8_0", "mmproj-Zeta-E4B-Q8_0"), OMNI_FILE = at_("Zeta-Omni-7B", "Q8_0"), OMNI_HEARS = at_("Zeta-Omni-7B", "Q8_0", "mmproj-Zeta-Omni-7B-Q8_0");
const PACK = "Heron-35B/acme/pack/heron-35b.basalt", GRAND = "Zeta-Grand/acme/pack/zeta-grand.basalt", SPLIT = "Zeta-70B/acme/Q4_K_M/Zeta-70B-Q4_K_M-00001-of-00003.gguf", ASR = "Zeta-ASR/acme/default/Zeta-ASR.bin", OWN_CODE = "Zeta-VL/acme/default/Zeta-VL.safetensors";
const LIBRARY = [file(MINI_SEES, 0.6), file(MINI_DRAFT, 0.47), file(BIG, 19.93), file(EIGHT, 8.11), file(EIGHT_SEES, 1.08), file(VOICE, 2.3), file(VOICE_HEARS, 0.67), file(OMNI_FILE, 7.54), file(OMNI_HEARS, 1.44, { kind: "mmproj" }),
  pack(PACK, { experts: 16.9, gguf: 11.2, dense_i8: 1.3 }, 15, 2.6), pack(GRAND, { experts: 46.2, gguf: 8.9 }, 6, 0.03), file(ASR, 2.9, { format: "bin" }), file(SPLIT, 26, { parts: 3, partsFound: 2, splitParts: [1, 2].map((index) => ({ index, bytes: 13 * GIB })) }), file(OWN_CODE, 9.1, { format: "safetensors", customCode: true })];

// ── the page ─────────────────────────────────────────────────────────────────────────────────────────
/** The machine's page with its step «Place» shown, wired as main.js wires it, over a controller made up here.
 *  `build`: a saved one, `c1` — its record, `name` and `cell` what the board says of it, `weighs` its size by the board, GiB; or `launch`: a new one — the model `name`, the ID and the file picked, the `companions` the
 *  caravan adds to it, `lock` whether it is locked. `places`: what the controller says of its places — an answer, a refusal thrown, or (body) → either; "never": it does not answer; `parts` what it says of the parts;
 *  `laying` (body) → its answer to «Положить сюда»; `groups` the groups «On demand» of the machine, and `keeps` the kept build a new one repeats. `admin`: whether an administrator looks, as far as
 *  the page knows. `look`: what the person does then. */
const opened = async ({ build = null, launch = null, admin = true, gpus = CARDS, memory = RAM, others = [FINCH, WREN, HERON], copies = [], rows = LIBRARY, places = SILENT, parts = [], laying = null, groups = null, keeps = "", aliases = [],
                        preview = async () => null, look = async () => {} }) => {
  Object.assign(AliasCatalogReader.PAGE, { data: { ok: true, groups: [{ id: "g-1", name: "Main", place: 0 }], aliases, roles: aliases.map(({ id, role }) => ({ id: role, holder: id })), unread: 0, engineIds: IDS }, asking: null });
  Object.assign(ModelFitsReading.PAGE, { fits: {}, state: "read" });
  const cells = new Map(others.map(({ cellId, name }) => [cellId, { name, runnerId: "llama-server", stop: "stop" }]));
  const servers = others.map(({ cellId, gpuMem, ram }) => ({ cellId, pid: 100 + cellId.length, phase: "running", engineId: "E3", slotConfig: { RUNNER: "llama-server" }, gpuMem, ramBytes: ram * GIB }));
  const node = { id: "box", name: "studio", online: true, gpus, cpu: { ram: memory }, servers, modelCache: { keep: 1, copies: { files: copies, more: false } } };
  if (build) {
    const { name = "Zeta", weighs = null, cell = {}, phase = "stopped", config, ...record } = build, runnerId = config.RUNNER, row = ENGINES.find((one) => one.id === runnerId), group = MachineMap.groupOf(phase);
    servers.unshift({ cellId: "c1", phase, engineId: "E3", slotConfig: config, ...record });
    const fit = CellFit.facts({ how: row.llamaConfig ? "spread" : "", bytes: weighs === null ? null : weighs * GIB, config, row });
    // The board weighs a model with a draft without the draft's own cache.
    if (config.SPEC_DRAFT_MODEL_FILE) fit.model = { draft: { gb: 0.47 } };
    cells.set("c1", { name, runner: runnerId, runnerId, motion: "", stop: group === "bench" ? "" : 'data-node-cell-stop="box" data-cell-id="c1"', launch: group === "bench" ? 'data-node-cell-launch="box" data-cell-id="c1"' : "", stopTitle: "", playTitle: "", quant: "",
      lack: MachineModels.lack(config, row, rows, [], LibraryLack.failures(node), { copies, cacheModels: true }), listed: "", model: name, repo: "", jobs: ["llm"], details: new CellDetails({ key: "c1", name, runner: runnerId }), fit, ...cell });
  }
  const said = async (one, body) => {
    const it = typeof one === "function" ? await one(body) : one;
    if (it === "never") return new Promise(() => {});
    if (it instanceof Error) throw it;
    return JSON.parse(JSON.stringify(it));
  };
  const plan = new MachinePlan(), b = new MachineBuild(), sent = [], drawings = { block: 0, page: 0 }, looks = { admin };
  b.bind({ addEventListener: () => {}, querySelector: () => null }, { plan, admin: () => looks.admin, trainNode: () => node, saved: async () => {}, aliases: async () => null, preview,
    patch: () => { drawings.block += 1; }, redraw: () => { drawings.page += 1; },
    write: async (url, body) => { sent.push([url, JSON.parse(JSON.stringify(body))]); return said(url === "/api/cell-places" ? places : laying, body); },
    config: async (one) => { const config = { ...MachineBuild.config(one), ...launch?.companions }; return { config, build: PlannedBuild.onFields(config, one.engineId) }; } });
  Object.assign(b, { host: "box", engineCatalog: CATALOG, warnings: {}, read: "read", inspected: build ? "c1" : "" });
  b.nodes.set("c1", "place");
  b.quantRow.ask = async () => ({ ok: true, files: [] });
  b.placeStep.partsAsked = new PartPlanAsk({ asking: () => new RamPlanAsk({ call: async () => said(parts === "never" || parts instanceof Error ? parts : { ok: true, parts }), delay: 0, timers: { setTimeout: (fn) => { queueMicrotask(fn); return 1; }, clearTimeout: () => {} } }) });
  if (groups) {
    const demand = { admin: () => looks.admin, read: () => ({ answer: { groups } }), groups: () => OnDemand.of({ groups }), switchRefusal: () => "" };
    b.launchGroup = new LaunchGroup({ demand, match: async () => ({ launch: { host: "box" }, sameId: keeps }), redraw: () => {} });
  }
  const draw = () => new MachineModels({ map: new MachineMap(node, { cells, plan, chosen: build ? "c1" : "", launch: build ? null : b.server(), when: { lang: I18N.lang, now: Date.UTC(2026, 11, 27, 12), timeZone: "UTC" } }), build: b, rows, engineRows: CATALOG,
    runners: { rows: ENGINES, gate: () => ({ ok: true }) }, choice: { picked: launch?.name || null, descriptions: {}, texts: {}, comments: {}, descriptionUnread: false, engineRows: CATALOG } }).buildRailHtml();
  if (launch) {
    draw();
    for (const [kind, key] of [["engine", launch.engineId || "E3"], ["quant", launch.file]]) { if (!b.pick(kind, key)) throw new Error(`the ${kind} ${key} is not picked`); draw(); }
    if (launch.lock !== false && !b.fix()) throw new Error("the launch is not locked");
    b.step = "place";
  }
  // The parts of a new build are the ones its train is drawn of (machine-train.js), and an administrator alone has one.
  const trained = () => { if (launch && launch.lock !== false && looks.admin) Object.assign(b.train, { inspection: { id: "new" }, local: { active: true }, current: { train: candidate(0).train, parts } }); };
  // The page draws the block again for each answer that came.
  const drawn = async () => { trained(); for (let i = 0; i < 2; i += 1) { draw(); await settled(); } return draw(); };
  const page = { b, plan, node, cells, looks, draw, drawn, sent, drawings };
  await drawn();
  await look(page);
  return { ...page, html: await drawn() };
};
/** A press on the page as it is drawn, on the element whose mark-up holds `what`. The answer is the builder's: whether the press was the step's own. */
const hit = (b, html, what) => {
  const tag = [...html.matchAll(/<(?:button|a|span)\b[^>]*>/g)].map(([one]) => one).find((one) => one.includes(what));
  if (!tag) throw new Error(`nothing on the page has ${what}`);
  if (/ disabled(?=[ >])/.test(tag)) throw new Error(`${what} is shut`);
  const camel = (name) => name.replace(/-(\w)/g, (_, one) => one.toUpperCase());
  const dataset = Object.fromEntries([...tag.matchAll(/ data-([\w-]+)(?:="([^"]*)")?/g)].map(([, name, value = ""]) => [camel(name), value]));
  const el = { dataset, getAttribute: (name) => new RegExp(` ${name}="([^"]*)"`).exec(tag)?.[1] ?? null };
  const closest = (sel) => (sel.split(",").some((one) => { const name = /^\s*\[data-([\w-]+)\]\s*$/.exec(one)?.[1]; return name && camel(name) in dataset; }) ? el : null);
  return b.clicked({ target: { closest, matches: () => false }, preventDefault: () => {} });
};
const lay = (place) => async ({ b, draw }) => { hit(b, draw(), `data-place-lay="${place}"`); await settled(); };

// ── the builds, and what the controller says of them: the fillings of the accepted mock-up ───────────
const LLAMA = (MODEL_FILE, DEVICE, over = {}) => ({ RUNNER: "llama-server", MODEL_FILE, DEVICE, N_GPU_LAYERS: "auto", ...over });
const WHISPER = { RUNNER: "whisper", WHISPER_MODEL: "zeta-asr", DEVICE: "CUDA0" }, VLLM = { RUNNER: "vllm", VLLM_MODEL: "acme/Zeta-TTS", GPU_MEMORY_UTILIZATION: "0.9", DEVICE: "CUDA0" };
const peak = (n, vram, inRam) => ({ state: "measured", checked: false, ram: { mib: M(inRam), at: Date.UTC(2026, 11, 20, 9) / 1000 }, cards: [{ card: n, mib: M(vram), at: Date.UTC(2026, 11, 20, 9) / 1000 }], warn: false });
const runs = (n, takes, inRam) => card(n, "runs", { here: true, takesMiB: M(takes), ramMiB: M(inRam), sizeMiB: M(takes) + M(inRam) });
const running = (cards, takes, inRam) => now(cards, { running: true, takesMiB: M(takes), ramMiB: M(inRam), sizeMiB: M(takes) + M(inRam) });
const mini = () => stood([laid(0, M(19.7)), laid(1, M(19.7)), ramShort(M(19.7), 29.1)], 1, { best: at(0) });
const large = (stands, over) => { const rows = [laid(0, M(22.86)), laid(1, M(22.86)), ramShort(M(22.86), 32.3, { roomMiB: M(21.5) })]; return stands === null ? answer(rows, null, over) : stood(rows, stands, over); };
const unsized = (stands) => { const rows = [card(0), card(1), never(ram(), NEEDS_CARD("whisper"))]; return stands === null ? answer(rows, null, { cellId: null }) : stood(rows, stands); };
const voice = (size = 10.9) => stood([laid(0, M(size)), laid(1, M(size)), slow(M(10.9))], 0);
const omni = () => answer([laid(0, M(9.9)), laid(1, M(9.9)), slow(M(9.9))], null, { cellId: null, best: at(0) });
const grandRow = card(1, "ramShort", { here: true, starts: false, sizeMiB: M(42.5), takesMiB: M(8.5), leavesMiB: M(0.3), ramMiB: M(34), needMiB: M(36), shortMiB: M(15.8) });
const TIGHT = { freeMiB: M(26.3), roomMiB: M(19.9) };
const ADVISED = part("projector", "MMPROJ_FILE", 0.67, { now: byRule(0), recommend: { place: "ram", card: null, why: "ramShort", params: null } });

const MINI_KEPT = LLAMA(MINI, "CUDA1", { MMPROJ_FILE: MINI_SEES, SPEC_DRAFT_MODEL_FILE: MINI_DRAFT }), MINI_AT = (place, over) => candidate(place, { config: MINI_KEPT, totalMiB: M(19.7), ...over });
const S1 = { build: { config: MINI_KEPT, weighs: 19.7 }, copies: [MINI, MINI_SEES, MINI_DRAFT],
  parts: [part("experts", "MODEL_FILE", null), part("projector", "MMPROJ_FILE", 0.6, { now: byRule(1) })], places: mini, laying: MINI_AT(0) };
const S3 = { build: { config: WHISPER, engineId: "E40", phase: "running", name: "Finch-ASR", pid: 7, gpuMem: { 0: M(2.3) }, ramBytes: 0.3 * GIB, peak: peak(0, 2.3, 3.2) }, others: [WREN, HERON], parts: null, laying: candidate(1, { config: WHISPER, engineId: "E40", totalMiB: M(2.3) }),
  places: answer([runs(0, 2.3, 0.3), card(1, "whole", { byPeak: true, sizeMiB: M(5.5), takesMiB: M(2.3), leavesMiB: M(6.5), ramMiB: M(3.2) }), never(ram(), NEEDS_CARD("whisper"), { partMiB: M(0.3) })], running([0], 2.3, 0.3)) };
const S4 = { build: { config: LLAMA(BIG, "CUDA1"), weighs: 22.86 }, parts: [part("experts", "MODEL_FILE", 17.4)], places: large(1, { best: at(0) }), laying: candidate(0, { totalMiB: M(22.86), over: M(2.12) }) };
const S6 = { build: { config: WHISPER, engineId: "E40" }, parts: null, places: unsized(0), laying: candidate(1, { config: WHISPER, engineId: "E40" }) };
const S12 = { build: { config: LLAMA(VOICE, "CUDA0", { MMPROJ_FILE: VOICE_HEARS }), weighs: 10.9 }, parts: [ADVISED], places: voice() };
const OMNI = { launch: { name: "Zeta-Omni-7B", file: OMNI_FILE, companions: { MMPROJ_FILE: OMNI_HEARS } }, parts: [part("projector", "MMPROJ_FILE", 1.44)], places: omni() };
/** The plan a gesture lays, with the controller's word on its start. */
const gesture = (fields, over, start = OPEN) => async ({ plan }) => { plan.set("c1", { how: "", fields }, over); plan.start = start; };
/** «Положить сюда» of a new build: its plan is weighed as soon as it is laid. */
const put = (place) => async (page) => { await lay(place)(page); page.plan.forecast = page.plan.train; page.plan.checking = false; };
const TRUST = { id: "u-trust", name: "Trust the model's code", group: "g-1", place: 0, role: "trust-model-code", template: { type: "boolean" }, commands: { E21: { on: ["--trust-remote-code"], off: [] } }, comment: "" };
const CODE = { launch: { name: "Zeta-VL", file: OWN_CODE, engineId: "E21" }, parts: null, aliases: [TRUST], laying: candidate(0, { engineId: "E21", totalMiB: 14746 }),
  places: answer([card(0, "whole", { sizeMiB: 14746, takesMiB: 14746, leavesMiB: 21238 - 14746, percent: 60, modelMiB: M(9.1) }), share(1, 60, 9.1), never(ram(), NEEDS_CARD("vLLM"))], null, { cellId: null }) };
const KEPT = (on) => ({ keeps: "c9", groups: [{ id: "g1", hostId: "box", on, cards: [1], cells: [{ cellId: "c9", name: "Zeta-Omni" }, { cellId: "c8", name: "Zeta-35B" }] }] });

const FILLINGS = {
  s1: S1,
  s2: { build: { config: { RUNNER: "basalt", MODEL_FILE: PACK, DEVICE: "CUDA1" }, engineId: "E33", phase: "running", name: "Heron-35B", pid: 7, gpuMem: { 1: M(22.6) }, ramBytes: 24.4 * GIB, peak: peak(1, 28.3, 24.5) }, others: [FINCH, WREN],
    places: answer([never(card(0), FIRST), runs(1, 22.6, 24.4), never(ram(), NEEDS_CARD("Basalt"), { partMiB: M(24.4) })], running([1], 22.6, 24.4)) },
  s3: S3, s4: S4,
  s5: { build: { config: VLLM, engineId: "E21" }, parts: null, places: stood([share(0, 90, 2.3), share(1, 90, 2.3), never(ram(), NEEDS_CARD("vLLM"))], 0) },
  s6: S6,
  s7: { build: { config: { RUNNER: "basalt", MODEL_FILE: GRAND, DEVICE: "CUDA1", BASALT_RESIDENT_GIB: "34" }, engineId: "E33", peak: peak(1, 30.7, 35.4) }, places: stood([never(card(0), FIRST), grandRow, never(ram(), NEEDS_CARD("Basalt"), { roomMiB: M(20.2), partMiB: M(34) })], 1) },
  s8: { ...S1, places: (body) => (body.evict ? stood([laid(0, M(19.7)), laid(1, M(19.7), { freeMiB: M(31.4), freed: true }), ramShort(M(19.7), 29.1)], 1) : mini()), look: gesture({ DEVICE: "CUDA1" }, { evict: ["heron"], target: "1" }) },
  s9: { ...S1, build: { ...S1.build, phase: "error", lastError: "CUDA out of memory", crash: { count: 1, tail: "loading model\nCUDA out of memory" }, lastStop: { state: "known", at: Date.UTC(2026, 11, 22, 20, 14) / 1000 } } },
  s10: { build: { config: LLAMA(GONE, "CUDA0", { MMPROJ_FILE: GONE_SEES }) }, parts: [part("projector", "MMPROJ_FILE", null, { now: byRule(0) })], places: stood([card(0), card(1), ram()], 0) },
  s11: { ...S1, places: refusal("engineMachineSilent", "the machine is silent") },
  s12: S12,
  s13: { build: { config: LLAMA(EIGHT, "CUDA0,CUDA1", { MMPROJ_FILE: EIGHT_SEES }), engineId: "E5" }, memory: { totalGb: 60.5, usedGb: 34.2 }, parts: [part("projector", "MMPROJ_FILE", 1.08)],
    places: answer([laid(0, M(13.7)), laid(1, M(13.7)), ramShort(M(13.7), 23.1, TIGHT)], now([0, 1], { confirmed: false }), { best: at(0) }) },
  n1: { ...OMNI, launch: { ...OMNI.launch, lock: false } },
  n2: OMNI,
  n3: { ...OMNI, laying: candidate(0, { totalMiB: M(9.9) }), look: put(0) },
  n4: { launch: { name: "Zeta-35B", file: BIG }, parts: S4.parts, places: large(null, { cellId: null, best: at(0) }), laying: S4.laying, look: put(0) },
  n5: { launch: { name: "Zeta-ASR", file: ASR, engineId: "E40" }, parts: null, places: unsized(null) },
  n6: { ...OMNI, ...KEPT(false), laying: candidate(1, { totalMiB: M(9.9), over: M(1.1) }), look: put(1) },
  n7: { ...CODE, look: put(0) },
  n8: { ...OMNI, admin: false, look: async ({ plan }) => { plan.set("new", { how: "", fields: { DEVICE: "CUDA0" } }, { target: "0" }); } },
  n9: { ...OMNI, places: "never" },
};
/** «Положить сюда» and the plan it lays, and a part of the model moved. */
const PLANS = {
  "s1 GPU 0": { ...S1, look: lay(0) }, "s3 GPU 1": { ...S3, look: lay(1) }, "s4 GPU 0": { ...S4, look: lay(0) }, "s6 GPU 1": { ...S6, look: lay(1) },
  "s12 RAM": { ...S12, laying: candidate("ram"), look: lay("ram") },
  "s12 projector": { ...S12, places: (body) => voice(body.config ? 10.2 : 10.9), look: async ({ b, plan }) => {
    const carry = b.carryOf("c1", "projector");
    plan.set("c1", carry.lay("ram"), { target: "ram", part: carry.planned("ram") });
    plan.start = OPEN;
  } },
};

// ── the rules ────────────────────────────────────────────────────────────────────────────────────────
const small = { build: { config: LLAMA(VOICE, "CUDA0"), weighs: 4 } }, whisper = { ...S6.build }, pair = { build: { config: LLAMA(BIG, "CUDA0,CUDA1") } };
const short = (row, need, lack, over = {}) => ({ ...row, needMiB: M(need), shortMiB: M(lack), ...over });
/** The rows of a build that stands on GPU 0, with the row under the rule on GPU 1. */
const beside = (row, inRam = slow(M(4))) => stood([laid(0, M(4)), row, inRam], 0);
const IDLE = { gpus: [CARDS[0], { index: 1, name: "NVIDIA GeForce RTX 5090", available: false }, { index: 2, name: "NVIDIA GeForce RTX 4060 Ti", available: true, memoryTotalMiB: 16380, memoryFreeMiB: 16380 }], others: [FINCH, WREN] };
const GUEST = { admin: false }, ONTO = (n, evict = []) => gesture({ DEVICE: `CUDA${n}` }, { evict, target: String(n) }, null);
/** The answer about a member of the group on GPU 1: the group picks the place, and a start by hand is refused while the group is off. */
const grouped = (on) => {
  const [first, second, last] = large(null).places, refusal = GROUPED("GPU 1");
  const said = stood([never(card(0), refusal), { ...second }, never({ ...ram(), roomMiB: last.roomMiB }, refusal)], 1, { group: { id: "g1", cards: [1], on } });
  if (!on) Object.assign(said.now, { starts: false, refusal: { error: "Zeta is in the on-demand group GPU 1, which is off", key: "onDemandStartGroupOff", params: { cell: "Zeta", group: "GPU 1" } } });
  return said;
};
/** A member of the group on GPU 1 whose engine takes `percent` of the card, while the group's other one, Heron, runs there: the row counts Heron gone, and a start by hand does not. */
const turn = (percent) => {
  const size = Math.round(CARDS[1].memoryTotalMiB * percent / 100), free = 31011, fits = size <= free;
  const row = card(1, fits ? "whole" : "cardShort", { here: true, freed: true, starts: fits, freeMiB: free, sizeMiB: size, takesMiB: size, percent, modelMiB: M(9.1), ...(fits ? { leavesMiB: free - size } : { needMiB: size, shortMiB: size - free }) });
  return { build: { config: { ...VLLM, DEVICE: "CUDA1" }, engineId: "E21" }, parts: null,
    places: answer([never(card(0), GROUPED("GPU 1")), row, never(ram(), GROUPED("GPU 1"))], now([1], { sizeMiB: size, takesMiB: size, starts: false }), { group: { id: "g1", cards: [1], on: true } }) };
};
/** A saved build on vLLM, dropped on Heron: nothing refuses the place, and `over` says what refuses the start wherever it lies. */
const dropped = ({ config = {}, ...over } = {}, start = OPEN) => ({ build: { config: { ...VLLM, ...config }, engineId: "E21", ...over }, parts: null, look: gesture({ DEVICE: "CUDA1" }, { evict: ["heron"], target: "1" }, start),
  places: answer([card(0, "whole", { here: true, sizeMiB: 14746, takesMiB: 14746, leavesMiB: 21238 - 14746, percent: 60, modelMiB: M(9.1) }), card(1, "whole", { freed: true, freeMiB: 32000, sizeMiB: 19564, takesMiB: 19564, leavesMiB: 32000 - 19564, percent: 60, modelMiB: M(9.1) }),
    never(ram(), NEEDS_CARD("vLLM"))], now([0], { sizeMiB: 14746, takesMiB: 14746 })) });
const OWN = { VLLM_MODEL: OWN_CODE }, TRUSTED = { ...OWN, TRUST_REMOTE_CODE: "1" };
const coded = (config) => dropped({ config, cell: { code: ModelCode.ofConfig({ ...VLLM, ...config }, ENGINES.find((one) => one.id === "vllm"), LIBRARY, [], "") } });
const REFUSED = { starts: false, card: null, ram: null, refusal: { error: "this scout is old", key: "startScoutOld", params: { host: "studio", have: "2.40.0", need: "2.48.0" } } };
/** The caravan says who looks after the page was drawn, and the page is drawn again (main.js `bindUserChip`). */
const SIGNED = (before = async () => {}) => async (page) => { await before(page); page.was = await page.drawn(); page.looks.admin = true; };
const RULES = {
  // a shortage nobody refuses is a warning, and its place may be chosen
  peakCard: { build: whisper, parts: null, places: beside(short(card(1, "cardShort", { byPeak: true, sizeMiB: M(12.3), takesMiB: M(12) }), 12, 3.2), never(ram(), NEEDS_CARD("whisper"))) },
  peakRam: { build: whisper, parts: null, places: beside(short(card(1, "ramShort", { byPeak: true, sizeMiB: M(36), takesMiB: M(6), leavesMiB: M(2.8), ramMiB: M(30) }), 32, 11.3), never(ram(), NEEDS_CARD("whisper"))) },
  peakOnRam: { ...small, places: beside(laid(1, M(4)), short(ram("ramShort", { byPeak: true, sizeMiB: M(25), takesMiB: M(25) }), 27, 6.3)) },
  layers: { ...small, places: beside(short(card(1, "cardShort", { sizeMiB: M(15), takesMiB: M(15) }), 15, 6.2)) },
  overShare: { build: FILLINGS.s5.build, parts: null, places: stood([short(card(0, "cardShort", { sizeMiB: M(14.4), takesMiB: M(14.4), percent: 60, modelMiB: M(16) }), 19, 5.6), share(1, 60, 16), never(ram(), NEEDS_CARD("vLLM"))], 0) },
  leastOpen: { ...small, places: beside(short(card(1, "cardShort"), 9.5, 0.7)) },
  // one the start would refuse is closed
  leastShut: { ...small, places: beside(short(card(1, "cardShort", { starts: false }), 9.5, 0.7)) },
  noShare: { ...small, places: beside(short(card(1, "cardShort", { starts: false, sizeMiB: M(15), takesMiB: M(15) }), 15, 6.2)) },
  spillsShort: { ...S4, places: stood([short(card(0, "ramShort", { starts: false, sizeMiB: M(50), takesMiB: 21238, spillsMiB: M(50) - 21238 }), 31.3, 10.6), laid(1, M(4)), ramShort(M(50), 52)], 0) },
  huge: { ...small, places: beside(laid(1, M(4)), ramShort(M(300), 310)) },
  hair: { ...small, places: beside(short(card(1, "cardShort", { starts: false, sizeMiB: 9012, takesMiB: 9012 }), 9031 / 1024, 20 / 1024)) },
  // where it stands
  whole: { build: { config: { RUNNER: "basalt", MODEL_FILE: PACK, DEVICE: "CUDA1" }, engineId: "E33" }, places: stood([never(card(0), FIRST), card(1, "whole", { sizeMiB: M(33), takesMiB: M(8.5), leavesMiB: M(0.3), ramMiB: M(24.5) }), never(ram(), NEEDS_CARD("Basalt"), { partMiB: M(24.5) })], 1) },
  keptInRam: { ...small, build: { ...small.build, config: LLAMA(VOICE, "") }, places: stood([laid(0, M(4)), laid(1, M(4)), slow(M(4))], 2) },
  runsInRam: { ...small, build: { ...small.build, config: LLAMA(VOICE, ""), phase: "running", pid: 7, gpuMem: {}, ramBytes: 4 * GIB }, places: answer([laid(0, M(4)), laid(1, M(4)), ram("runs", { here: true, takesMiB: M(4), partMiB: M(4) })], running([], 4, 0)) },
  runsOnTwo: { ...pair, build: { ...pair.build, phase: "running", pid: 7, gpuMem: { 0: M(9), 1: M(9) }, ramBytes: GIB }, places: answer([card(0, "runs", { takesMiB: M(9) }), card(1, "runs", { takesMiB: M(9) }), slow(M(18))], running([0, 1], 18, 1)) },
  confirmed: { ...pair, places: answer([laid(0, M(13.7)), laid(1, M(13.7)), slow(M(13.7))], now([0, 1], { sizeMiB: M(13.7), takesMiB: M(13.7) })) },
  unsaidPlace: { ...small, places: answer([laid(0, M(4)), laid(1, M(4)), slow(M(4))], now(null)) },
  // the machine
  noCards: { ...small, gpus: [], others: [], places: stood([ram("processor", { sizeMiB: M(4), takesMiB: M(4), leavesMiB: M(16.7) })], 0) },
  third: { ...small, ...IDLE, places: stood([laid(0, M(25)), { ...card(1), name: "NVIDIA GeForce RTX 5090", totalMiB: null, freeMiB: null }, { ...card(1, "whole", { sizeMiB: M(4), takesMiB: M(4), leavesMiB: 16380 - M(4) }), card: 2, name: "NVIDIA GeForce RTX 4060 Ti", totalMiB: 16380, freeMiB: 16380 }, slow(M(4))], 0, { best: at(2) }) },
  // what is known of it
  asking: { ...S1, places: "never" },
  gone: { ...S1, places: SILENT },
  asked: { ...S1, places: refusal("trainReload", "the assembly has changed") },
  parted: { build: { config: LLAMA(SPLIT, "CUDA0") }, places: stood([card(0), card(1), ram()], 0) },
  partsAsking: { ...S4, parts: "never" }, partsFailed: { ...S4, parts: SILENT }, noLibrary: { ...S4, rows: null },
  refusedStart: { build: FILLINGS.s5.build, parts: null, places: answer([share(0, 60, 2.3), card(1), never(ram(), NEEDS_CARD("vLLM"))].map((row, i) => (i ? row : { ...laid(0, M(14.4)), percent: 60, modelMiB: M(2.3), here: true })),
    now([0], { sizeMiB: M(14.4), takesMiB: M(14.4), starts: false, refusal: { error: "the library has no acme/Zeta-TTS" } })) },
  // no place may be chosen while it is on its way, and none for a member of a group
  starting: { ...S1, build: { ...S1.build, phase: "starting" } }, stopping: { ...S1, build: { ...S1.build, phase: "stopping" } },
  groupOn: { ...S4, places: grouped(true) }, groupOff: { ...S4, places: grouped(false) }, groupTurn: turn(60), groupTight: turn(98),
  // what refuses the start wherever the build lies shuts the start of a plan too, before anybody is stopped for it
  planCode: coded(OWN), planTrusted: coded(TRUSTED), planRefused: dropped({}, REFUSED), planNoFile: { ...dropped(), build: { config: LLAMA(GONE, "CUDA0") }, places: stood([card(0), card(1, "unsized", { freed: true, freeMiB: 32000 }), ram()], 0) },
  draftRefused: { ...OMNI, laying: candidate(0, { totalMiB: M(9.9), start: REFUSED }), look: put(0) },
  // the step is folded: nobody asks it, and «Power» is what it was
  folded: { ...FILLINGS.s5, look: async ({ b }) => { b.nodes.set("c1", "engine"); } },
  failedShort: { ...FILLINGS.s5, build: { ...FILLINGS.s5.build, phase: "error" } }, guestShort: { ...FILLINGS.s5, ...GUEST },
  keptOn: { ...FILLINGS.n6, ...KEPT(true) },
  // a guest reads the step and starts nothing
  guest: { ...S1, ...GUEST }, guestRuns: { ...S3, ...GUEST }, guestGroup: { ...S4, ...GUEST, places: grouped(false) }, guestNoFile: { ...FILLINGS.s10, ...GUEST },
  guestPlan: { ...S1, ...GUEST, look: ONTO(0) }, guestRam: { ...S1, ...GUEST, look: gesture({ DEVICE: "", N_GPU_LAYERS: "0" }, { target: "ram" }, null) }, guestStops: { ...S1, ...GUEST, look: ONTO(1, ["heron"]) }, guestMoves: { ...S3, ...GUEST, look: gesture({ DEVICE: "CUDA1" }, { target: "1", moved: true }, null) },
  guestUnlocked: { ...FILLINGS.n1, ...GUEST }, guestDraft: FILLINGS.n8, guestCode: { ...CODE, ...GUEST, look: FILLINGS.n8.look },
  // the caravan says late who looks
  latePlan: { ...S1, ...GUEST, look: SIGNED(ONTO(0)) }, lateStops: { ...FILLINGS.s8, ...GUEST, look: SIGNED(ONTO(1, ["heron"])) }, lateDraft: { ...OMNI, ...GUEST, look: SIGNED() },
};

const out = { drawn: {}, before: {}, sent: {}, pressed: {}, tongues: {}, shapes: { row: Object.keys(card(0)), ram: Object.keys(ram()), now: Object.keys(now([])) } };
for (const [name, over] of Object.entries({ ...FILLINGS, ...PLANS, ...RULES })) {
  const page = await opened(over);
  Object.assign(out, { drawn: { ...out.drawn, [name]: page.html }, sent: { ...out.sent, [name]: page.sent } });
  if (page.was) out.before[name] = page.was;
}

// ── the presses ──────────────────────────────────────────────────────────────────────────────────────
const pressed = out.pressed;
{
  // «Положить сюда» while the controller answers, and when it refuses
  let say = null;
  const page = await opened({ ...S1, laying: () => new Promise((done) => { say = done; }) });
  await lay(0)(page);
  pressed.waits = await page.drawn();
  say(refusal("trainReload", "the assembly has changed"));
  await settled();
  pressed.refused = await page.drawn();
  await lay(0)(page);
  say(SILENT);
  await settled();
  pressed.unheard = await page.drawn();
  await lay(0)(page);
  say(MINI_AT(0));
  await settled();
  pressed.laid = await page.drawn();
  pressed.asked = page.sent;
}
{
  // the controller's word on the start of the plan, against what the row of the place says
  const word = (start) => ({ ...S1, laying: MINI_AT(0, { start }), look: lay(0) }), lacks = { needMiB: M(12), roomMiB: M(10), shortMiB: M(2) };
  const RAM_ROW = { DEVICE: "", N_GPU_LAYERS: "0" };
  for (const [name, over] of Object.entries({
    shortOfRam: word({ starts: false, card: null, ram: lacks, refusal: null }), shortOfCard: word({ starts: false, card: { card: 0, ...lacks }, ram: null, refusal: null }),
    inWords: word({ starts: false, card: null, ram: null, refusal: { error: "the first GPU must be sm_120", key: "trainFirst", params: {} } }),
    allowed: { ...S1, look: gesture(RAM_ROW, { target: "ram" }) }, notSaid: { ...S1, look: gesture(RAM_ROW, { target: "ram" }, null) }, running: { ...S1, look: async (page) => { await lay(0)(page); page.plan.busy = true; } },
    overTwo: { ...S4, look: async ({ plan }) => {
      const { train } = candidate(0, { totalMiB: M(14) });
      Object.assign(train.layout, { cards: [0, 1], primary: 0, mode: "layer" });
      train.memory.cards.push(candidate(1, { totalMiB: M(8) }).train.memory.cards[0]);
      plan.applyTrain("c1", train, { start: OPEN });
    } },
  })) pressed[name] = (await opened(over)).html;
}
{
  // what is unfolded, and folded back
  const page = await opened(FILLINGS.s2), after = async (what) => { hit(page.b, page.draw(), what); await settled(); return page.drawn(); };
  pressed.unfolded = await after('data-place-fold="parts"');
  pressed.folded = await after('data-place-fold="parts"');
  // the peak is forgotten by a press of its own (peak-mark.js), and the next report has none
  pressed.forgets = !!hit(page.b, page.draw(), 'data-machine-peak-forget="c1"');
  page.node.servers[0].peak = null;
  pressed.forgotten = await page.drawn();
}
{
  // the sections of a pack that are too small for a figure
  const page = await opened(FILLINGS.s7), after = async (what) => { hit(page.b, page.draw(), what); await settled(); return page.drawn(); };
  pressed.sections = await after('data-place-fold="parts"');
  pressed.sectionsAll = await after('data-place-fold="small"');
}
{
  // no answer, and the press that asks again
  let answers = false;
  const page = await opened({ ...S1, places: () => (answers ? mini() : SILENT) });
  answers = true;
  hit(page.b, page.draw(), "data-place-again");
  await settled();
  pressed.again = await page.drawn();
}
{
  // «Что изменится в команде»: the two lines are the controller's
  const tokens = ({ DEVICE, MMPROJ_FILE }) => [`CUDA_VISIBLE_DEVICES=${DEVICE.replace("CUDA", "")}`, "HF_TOKEN=…", "llama-server", "--device", DEVICE, ...(DEVICE === "CUDA0" ? ["--threads", "1"] : []), "--mmproj", MMPROJ_FILE];
  const line = (say) => async (config) => { if (say === "never") return new Promise(() => {}); return say(config); };
  for (const [name, say] of Object.entries({ command: (config) => ({ ok: true, tokens: tokens(config) }), same: () => ({ ok: true, tokens: ["llama-server"] }), refusedLine: () => ({ ok: false, key: "trainGpu", error: "needs a GPU", params: { engine: "Basalt" }, tokens: [] }),
    noLine: () => null, lineAsked: "never" })) {
    pressed[name] = (await opened({ ...S1, preview: line(say), look: async (page) => { await lay(0)(page); hit(page.b, page.draw(), 'data-place-fold="command"'); await settled(); } })).html;
  }
}
{
  // The engine is asked about by the first word that names it. Nothing names it while no model is picked: the question would draw the page once more.
  let asked = 0;
  await opened({ look: async ({ b }) => { const of = b.engineStep.bind(b); b.engineStep = (...one) => { asked += 1; return of(...one); }; } });
  pressed.engineAsked = asked;
  // A plan nobody has weighed yet names it, whether or not the line of the model is drawn.
  const { b, node } = await opened({ ...OMNI, look: FILLINGS.n8.look });
  b.drawn.line = null;
  pressed.unlined = b.pathView({ canStart: true, room: { node, taken: () => ({}) } }).nodes.place;
}
// ── six languages ────────────────────────────────────────────────────────────────────────────────────
const SAID = { ...FILLINGS, ...PLANS, guestRam: RULES.guestRam, guestUnlocked: RULES.guestUnlocked, layers: RULES.layers, peakRam: RULES.peakRam, overShare: RULES.overShare, leastShut: RULES.leastShut, spillsShort: RULES.spillsShort, parted: RULES.parted, groupOff: RULES.groupOff, groupOn: RULES.groupOn, runsOnTwo: RULES.runsOnTwo, runsInRam: RULES.runsInRam };
for (const lang of ["en", "de", "es", "zh", "ar"]) {
  await I18N.setLang(lang);
  out.tongues[lang] = {};
  for (const [name, over] of Object.entries(SAID)) out.tongues[lang][name] = (await opened(over)).html;
}
"""

#: The fillings of the accepted mock-up, s1–s13 of a saved build and n1–n9 of a new one, as the page says them (`Shown.lines`).
FILLINGS = """
── s1
Место сейчас: GPU 1 и RAM · Займёт: ≈19,7 ГиБ с кэшем · Из них в RAM: <warn> 10,9 ГиБ · [✓ Перетащить на дорожку]
Где запустить: занято, эта сборка, не помещается
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком {лучшее место} | займёт 19,7, останется 1,0 ГиБ | [Положить сюда]
• GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 10,9 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | Место сейчас
RAM | можно занять 20,7 из 60,5 ГиБ | <bad> Не хватает 8,4 ГиБ | нужно 29,1 с кэшем и запасом
Части: собственный кэш черновика не посчитан [Свернуть ▾]
  часть | файл | размер | файл лежит | в памяти | двигать отдельно
  эксперты | Zeta-Mini-UD-Q4_K_XL.gguf | — | Кэш | движок не сказал | можно перетащить
  проектор | mmproj-Zeta-Mini-BF16.gguf | 0,60 ГиБ | Кэш | GPU 1 по правилу | можно перетащить
  черновик | draft-Zeta-Mini-Q8_0.gguf | 0,47 ГиБ | Кэш | движок не сказал | вместе со сборкой
  слои и прочее | Zeta-Mini-UD-Q4_K_XL.gguf | — | Кэш | движок не сказал | вместе со сборкой
Путь: 10,9 ГиБ уйдёт в RAM
── s2
Работает на: GPU 1 и RAM · Занимает: 22,6 ГиБ на карте и 24,4 в RAM · Пик за всё время: 28,3 + 24,5 ГиБ [Забыть]
Где работает: занято, эта сборка
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Сюда нельзя | Basalt нужна карта с sm_120, например RTX 5090
• GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <good> Работает здесь | на карте 22,6, ещё 24,4 в RAM
RAM | можно занять 20,7 из 60,5 ГиБ | Часть сборки: 24,4 ГиБ | целиком сюда нельзя: Basalt считает только на видеокарте
Части: experts 16,9 · gguf 11,2 · dense_i8 1,3 · ещё 15 разделов 2,6 ГиБ · всего 32,0 ГиБ [Показать ▸]
Путь: GPU 1 и RAM <done>
── s3
Работает на: GPU 0 · Занимает: 2,3 ГиБ на карте и 0,3 в RAM · Пик за всё время: 2,3 + 3,2 ГиБ [Забыть] · [✓ Перетащить на дорожку]
Где работает: занято, эта сборка
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Работает здесь | на карте 2,3, ещё 0,3 в RAM
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <good> Войдёт целиком | займёт 2,3, останется 6,5 ГиБ | [Перенести сюда]
RAM | можно занять 20,7 из 60,5 ГиБ | Сюда нельзя | whisper считает только на видеокарте
Части: не известны: движок не называет файлов, которые читает
Путь: GPU 0 <done>
── s4
Место сейчас: GPU 1 и RAM · Займёт: ≈22,9 ГиБ с кэшем · Из них в RAM: <warn> 14,1 ГиБ · [✓ Перетащить на дорожку]
Где запустить: занято, эта сборка, не помещается
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <warn> 2,1 ГиБ уйдёт в RAM {лучшее место} | на карту ляжет 20,7, ответы будут медленнее | [Положить сюда]
• GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 14,1 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | Место сейчас
RAM | можно занять 21,5 из 60,5 ГиБ | <bad> Не хватает 10,8 ГиБ | нужно 32,3 с кэшем и запасом
Части: всего 19,9 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | двигать отдельно
  эксперты | Zeta-35B-Q4_K_S.gguf | 17,4 ГиБ | в библиотеке | можно перетащить
  слои и прочее | Zeta-35B-Q4_K_S.gguf | 2,53 ГиБ | в библиотеке | вместе со сборкой
Путь: 14,1 ГиБ уйдёт в RAM
── s5
Место сейчас: <bad> не влезет · Займёт: ≈21,6 ГиБ · Сама модель: 2,3 ГиБ
! <warn> Сама модель занимает 2,3 ГиБ, но vLLM берёт 90% карты. Уменьшите GPU_MEMORY_UTILIZATION в «Настройках» или выберите другой движок. [К настройкам]
Где запустить: занято, эта сборка, не помещается
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <bad> Не влезет | займёт 21,6, это 90% карты, свободно 20,7 | Место сейчас
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <bad> Не влезет | займёт 28,7, это 90% карты, свободно 8,8
RAM | можно занять 20,7 из 60,5 ГиБ | Сюда нельзя | vLLM считает только на видеокарте
Части: не известны: движок не называет файлов, которые читает
Путь: не влезет <bad>
── s6
Место сейчас: GPU 0 · Займёт: не известно · [✓ Перетащить на дорожку]
Где запустить: занято
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Размер не известен | сколько займёт, покажет первый запуск | Место сейчас
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | Размер не известен | сколько займёт, покажет первый запуск | [Положить сюда]
RAM | можно занять 20,7 из 60,5 ГиБ | Сюда нельзя | whisper считает только на видеокарте
Части: не известны: движок не называет файлов, которые читает
Путь: пойдёт на GPU 0
── s7
Место сейчас: GPU 1 и RAM · Займёт: 8,5 ГиБ на карте и 34,0 в RAM · Пик за всё время: 30,7 + 35,4 ГиБ [Забыть]
! <warn> RAM занимает Heron-35B: 24,4 ГиБ. Остановите её или уменьшите «Эксперты в RAM, ГиБ» в «Настройках». [К настройкам]
Где запустить: занято, эта сборка, не помещается
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Сюда нельзя | Basalt нужна карта с sm_120, например RTX 5090
• GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <bad> Не хватает 15,8 ГиБ RAM | на карту войдёт, в RAM нужно 36,0 с запасом | Место сейчас
RAM | можно занять 20,2 из 60,5 ГиБ | Часть сборки: 34,0 ГиБ | целиком сюда нельзя: Basalt считает только на видеокарте
Части: experts 46,2 · gguf 8,9 ГиБ · ещё 6 разделов · всего 55,1 ГиБ [Показать ▸]
Путь: не хватает RAM <bad>
── s8
Место сейчас: GPU 1 и RAM · Займёт: ≈19,7 ГиБ с кэшем · Из них в RAM: <warn> 10,9 ГиБ · [✓ Перетащить на дорожку]
Где запустить: занято, эта сборка, не помещается
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком | займёт 19,7, останется 1,0 ГиБ | [Положить сюда]
• ▸ GPU 1 RTX 5090 | станет свободно 31,4 из 31,8 ГиБ | <good> Войдёт целиком | займёт 19,7, останется 11,7 ГиБ | [✓ Выбрано]
RAM | можно занять 20,7 из 60,5 ГиБ | <bad> Не хватает 8,4 ГиБ | нужно 29,1 с кэшем и запасом
Части: собственный кэш черновика не посчитан [Свернуть ▾]
  часть | файл | размер | файл лежит | в памяти | двигать отдельно
  эксперты | Zeta-Mini-UD-Q4_K_XL.gguf | — | Кэш | движок не сказал | можно перетащить
  проектор | mmproj-Zeta-Mini-BF16.gguf | 0,60 ГиБ | Кэш | GPU 1 по правилу | можно перетащить
  черновик | draft-Zeta-Mini-Q8_0.gguf | 0,47 ГиБ | Кэш | движок не сказал | вместе со сборкой
  слои и прочее | Zeta-Mini-UD-Q4_K_XL.gguf | — | Кэш | движок не сказал | вместе со сборкой
План: GPU 1. Сначала остановится Heron-35B. [Что изменится в команде ▸] [Отменить] [Запустить на GPU 1]
Путь: → GPU 1 <next>
── s9
Место сейчас: GPU 1 и RAM · Займёт: ≈19,7 ГиБ с кэшем · Из них в RAM: <warn> 10,9 ГиБ · [✓ Перетащить на дорожку]
! <bad> Не запустилась 22 декабря 2026 г. в 20:14. Недостаточно VRAM: CUDA out of memory
Где запустить: занято, эта сборка, не помещается
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком {лучшее место} | займёт 19,7, останется 1,0 ГиБ | [Положить сюда]
• GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 10,9 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | Место сейчас
RAM | можно занять 20,7 из 60,5 ГиБ | <bad> Не хватает 8,4 ГиБ | нужно 29,1 с кэшем и запасом
Части: собственный кэш черновика не посчитан [Свернуть ▾]
  часть | файл | размер | файл лежит | в памяти | двигать отдельно
  эксперты | Zeta-Mini-UD-Q4_K_XL.gguf | — | Кэш | движок не сказал | можно перетащить
  проектор | mmproj-Zeta-Mini-BF16.gguf | 0,60 ГиБ | Кэш | GPU 1 по правилу | можно перетащить
  черновик | draft-Zeta-Mini-Q8_0.gguf | 0,47 ГиБ | Кэш | движок не сказал | вместе со сборкой
  слои и прочее | Zeta-Mini-UD-Q4_K_XL.gguf | — | Кэш | движок не сказал | вместе со сборкой
Путь: 10,9 ГиБ уйдёт в RAM
── s10
Место сейчас: GPU 0 · Займёт: не известно
! <warn> Файла этой модели нет в библиотеке, поэтому размер не посчитать. Сначала скачайте файл. [Скачать файл]
Где запустить: занято
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Размер не известен | файла нет в библиотеке | Место сейчас
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | Размер не известен | файла нет в библиотеке
RAM | можно занять 20,7 из 60,5 ГиБ | Размер не известен | файла нет в библиотеке
Части: [Свернуть ▾]
  часть | файл | размер | файл лежит | в памяти | двигать отдельно
  модель | Zeta-E4B-Q4_0.gguf | — | файла нет | движок не сказал | вместе со сборкой
  проектор | mmproj-Zeta-E4B-Q8_0.gguf | — | файла нет | GPU 0 по правилу | можно перетащить
Путь: место не известно
── s11
Место сейчас: GPU 1 · Займёт: не известно
! <warn> Машина не ответила на расчёт. Войдёт ли сборка, пока не известно. [Посчитать снова]
Где запустить: занято
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Не посчитано
• GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | Не посчитано | Место сейчас
RAM | свободно 27,1 из 60,5 ГиБ | Не посчитано
Части: собственный кэш черновика не посчитан [Свернуть ▾]
  часть | файл | размер | файл лежит | в памяти | двигать отдельно
  эксперты | Zeta-Mini-UD-Q4_K_XL.gguf | — | Кэш | движок не сказал | можно перетащить
  проектор | mmproj-Zeta-Mini-BF16.gguf | 0,60 ГиБ | Кэш | GPU 1 по правилу | можно перетащить
  черновик | draft-Zeta-Mini-Q8_0.gguf | 0,47 ГиБ | Кэш | движок не сказал | вместе со сборкой
  слои и прочее | Zeta-Mini-UD-Q4_K_XL.gguf | — | Кэш | движок не сказал | вместе со сборкой
Путь: не посчитано
── s12
Место сейчас: GPU 0 · Займёт: ≈10,9 ГиБ с кэшем · [✓ Перетащить на дорожку]
Где запустить: занято, эта сборка, не помещается
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком | займёт 10,9, останется 9,8 ГиБ | Место сейчас
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 2,1 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | [Положить сюда]
RAM | можно занять 20,7 из 60,5 ГиБ | <warn> Войдёт, но медленно | займёт 10,9 ГиБ, считает процессор | [Положить сюда]
Части: всего 3,0 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | в памяти | двигать отдельно
  модель | Zeta-Voice-3B-Q4_K_M.gguf | 2,30 ГиБ | в библиотеке | движок не сказал | вместе со сборкой
  проектор | mmproj-Zeta-Voice-3B-Q8_0.gguf | 0,67 ГиБ | в библиотеке | GPU 0 по правилу | в RAM Положить так
Путь: GPU 0
── s13
Место сейчас: GPU 0 и GPU 1 · Займёт: ≈13,7 ГиБ с кэшем · [✓ Перетащить на дорожку]
! <warn> Сейчас модель делят 2 карты. Для llama.cpp v1.2.0 такой запуск не подтверждён, поэтому лучше одно место.
Где запустить: занято, эта сборка, не помещается
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком {лучшее место} | займёт 13,7, останется 7,0 ГиБ | [Положить сюда]
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 4,9 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | [Положить сюда]
RAM | можно занять 19,9 из 60,5 ГиБ | <bad> Не хватает 3,2 ГиБ | нужно 23,1 с кэшем и запасом
Части: всего 9,2 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | двигать отдельно
  модель | Zeta-8B-Q8_0.gguf | 8,11 ГиБ | в библиотеке | вместе со сборкой
  проектор | mmproj-Zeta-8B-F16.gguf | 1,08 ГиБ | в библиотеке | можно перетащить
Путь: GPU 0 и GPU 1
── n1
Место: не выбрано · Займёт: узнаем после фиксации
! Сначала зафиксируйте сборку тумблером слева. После этого Караван посчитает, куда она войдёт.
Куда положить: занято
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ
RAM | свободно 27,1 из 60,5 ГиБ
Путь: после фиксации <dim>
── n2
Место: не выбрано · Займёт: ≈9,9 ГиБ с кэшем · [Перетащить на дорожку]
Куда положить: занято, эта сборка, не помещается
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком {лучшее место} | займёт 9,9, останется 10,8 ГиБ | [Положить сюда]
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 1,1 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | [Положить сюда]
RAM | можно занять 20,7 из 60,5 ГиБ | <warn> Войдёт, но медленно | займёт 9,9 ГиБ, считает процессор | [Положить сюда]
Части: всего 9,0 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | двигать отдельно
  модель | Zeta-Omni-7B-Q8_0.gguf | 7,54 ГиБ | в библиотеке | вместе со сборкой
  проектор | mmproj-Zeta-Omni-7B-Q8_0.gguf | 1,44 ГиБ | в библиотеке | можно перетащить
Путь: выберите место <next>
── n3
Место: GPU 0 · Займёт: ≈9,9 ГиБ с кэшем · [✓ Перетащить на дорожку]
Куда положить: занято, эта сборка, не помещается
▸ GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком | займёт 9,9, останется 10,8 ГиБ | [✓ Выбрано]
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 1,1 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | [Положить сюда]
RAM | можно занять 20,7 из 60,5 ГиБ | <warn> Войдёт, но медленно | займёт 9,9 ГиБ, считает процессор | [Положить сюда]
Части: всего 9,0 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | двигать отдельно
  модель | Zeta-Omni-7B-Q8_0.gguf | 7,54 ГиБ | в библиотеке | вместе со сборкой
  проектор | mmproj-Zeta-Omni-7B-Q8_0.gguf | 1,44 ГиБ | в библиотеке | можно перетащить
Место: GPU 0. Войдёт целиком, останется 10,8 ГиБ. Чтобы запустить, включите «Питание» слева. [Отменить]
Путь: GPU 0 <done>
── n4
Место: GPU 0 и RAM · Займёт: ≈22,9 ГиБ с кэшем · [✓ Перетащить на дорожку]
Куда положить: занято, эта сборка, не помещается
▸ GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <warn> 2,1 ГиБ уйдёт в RAM | на карту ляжет 20,7, ответы будут медленнее | [✓ Выбрано]
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 14,1 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | [Положить сюда]
RAM | можно занять 21,5 из 60,5 ГиБ | <bad> Не хватает 10,8 ГиБ | нужно 32,3 с кэшем и запасом
Части: всего 19,9 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | двигать отдельно
  эксперты | Zeta-35B-Q4_K_S.gguf | 17,4 ГиБ | в библиотеке | можно перетащить
  слои и прочее | Zeta-35B-Q4_K_S.gguf | 2,53 ГиБ | в библиотеке | вместе со сборкой
Место: GPU 0 и RAM. В RAM уйдёт 2,1 ГиБ, отвечать будет медленнее. Чтобы запустить, включите «Питание» слева. [Отменить]
Путь: GPU 0 и RAM <done>
── n5
Место: не выбрано · Займёт: не известно · [Перетащить на дорожку]
Куда положить: занято
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Размер не известен | сколько займёт, покажет первый запуск | [Положить сюда]
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | Размер не известен | сколько займёт, покажет первый запуск | [Положить сюда]
RAM | можно занять 20,7 из 60,5 ГиБ | Сюда нельзя | whisper считает только на видеокарте
Части: не известны: движок не называет файлов, которые читает
Путь: выберите место <next>
── n6
Место: GPU 1 и RAM · Займёт: ≈9,9 ГиБ с кэшем · [✓ Перетащить на дорожку]
! <warn> Такая сборка уже есть в группе «По запросу» на GPU 1, а группа выключена. Включите группу, и она сама запустит сборку. [К моделям] [Включить группу]
Куда положить: занято, эта сборка, не помещается
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком {лучшее место} | займёт 9,9, останется 10,8 ГиБ | [Положить сюда]
▸ GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 1,1 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | [✓ Выбрано]
RAM | можно занять 20,7 из 60,5 ГиБ | <warn> Войдёт, но медленно | займёт 9,9 ГиБ, считает процессор | [Положить сюда]
Части: всего 9,0 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | двигать отдельно
  модель | Zeta-Omni-7B-Q8_0.gguf | 7,54 ГиБ | в библиотеке | вместе со сборкой
  проектор | mmproj-Zeta-Omni-7B-Q8_0.gguf | 1,44 ГиБ | в библиотеке | можно перетащить
Место: GPU 1 и RAM. В RAM уйдёт 1,1 ГиБ, отвечать будет медленнее. [Отменить]
Путь: GPU 1 и RAM <done>
── n7
Место: GPU 0 · Займёт: ≈14,4 ГиБ · Сама модель: 9,1 ГиБ · [✓ Перетащить на дорожку]
! <warn> Эта модель запускает свой код на Python. Без вашего доверия vLLM её не запустит. Код работает на этой машине: доверяйте, только если доверяете авторам модели. [Доверять коду модели]
Куда положить: занято, эта сборка, не помещается
▸ GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком | займёт 14,4, останется 6,3 ГиБ | [✓ Выбрано]
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <bad> Не влезет | займёт 19,1, это 60% карты, свободно 8,8
RAM | можно занять 20,7 из 60,5 ГиБ | Сюда нельзя | vLLM считает только на видеокарте
Части: не известны: движок не называет файлов, которые читает
Место: GPU 0. Войдёт целиком, останется 6,3 ГиБ. [Отменить]
Путь: GPU 0 <done>
── n8
Место: GPU 0 · Займёт: не известно · [✓ Перетащить на дорожку]
! Запускать модели может только администратор, поэтому места для новой сборки не посчитаны.
Куда положить: занято
▸ GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | [✓ Выбрано]
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ
RAM | свободно 27,1 из 60,5 ГиБ
Части: [Свернуть ▾]
  часть | файл | размер | файл лежит
  модель | Zeta-Omni-7B-Q8_0.gguf | 7,54 ГиБ | в библиотеке
Место: GPU 0. Запускать модели может только администратор. [Отменить]
Путь: GPU 0
── n9
Место: не выбрано · Займёт: Считаю… · [Перетащить на дорожку]
Куда положить: занято
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Считаю… | ответ придёт через секунду
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | Считаю… | ответ придёт через секунду
RAM | свободно 27,1 из 60,5 ГиБ | Считаю… | ответ придёт через секунду
Части: всего 9,0 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | двигать отдельно
  модель | Zeta-Omni-7B-Q8_0.gguf | 7,54 ГиБ | в библиотеке | вместе со сборкой
  проектор | mmproj-Zeta-Omni-7B-Q8_0.gguf | 1,44 ГиБ | в библиотеке | можно перетащить
Путь: выберите место <next>
"""
#: «Положить сюда» on a filling, and a part of its model moved: the plan that is laid.
PLANS = """
── s1 GPU 0
Место сейчас: GPU 1 и RAM · Займёт: ≈19,7 ГиБ с кэшем · Из них в RAM: <warn> 10,9 ГиБ · [✓ Перетащить на дорожку]
Где запустить: занято, эта сборка, не помещается
▸ GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком | займёт 19,7, останется 1,0 ГиБ | [✓ Выбрано]
• GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 10,9 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | Место сейчас
RAM | можно занять 20,7 из 60,5 ГиБ | <bad> Не хватает 8,4 ГиБ | нужно 29,1 с кэшем и запасом
Части: собственный кэш черновика не посчитан [Свернуть ▾]
  часть | файл | размер | файл лежит | в памяти | двигать отдельно
  эксперты | Zeta-Mini-UD-Q4_K_XL.gguf | — | Кэш | движок не сказал | можно перетащить
  проектор | mmproj-Zeta-Mini-BF16.gguf | 0,60 ГиБ | Кэш | GPU 1 по правилу | можно перетащить
  черновик | draft-Zeta-Mini-Q8_0.gguf | 0,47 ГиБ | Кэш | движок не сказал | вместе со сборкой
  слои и прочее | Zeta-Mini-UD-Q4_K_XL.gguf | — | Кэш | движок не сказал | вместе со сборкой
План: GPU 0. Войдёт целиком, останется 1,0 ГиБ. [Что изменится в команде ▸] [Отменить] [Запустить на GPU 0]
Путь: → GPU 0 <next>
── s3 GPU 1
Работает на: GPU 0 · Занимает: 2,3 ГиБ на карте и 0,3 в RAM · Пик за всё время: 2,3 + 3,2 ГиБ [Забыть] · [✓ Перетащить на дорожку]
Где работает: занято, эта сборка
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Работает здесь | на карте 2,3, ещё 0,3 в RAM
▸ GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <good> Войдёт целиком | займёт 2,3, останется 6,5 ГиБ | [✓ Выбрано]
RAM | можно занять 20,7 из 60,5 ГиБ | Сюда нельзя | whisper считает только на видеокарте
Части: не известны: движок не называет файлов, которые читает
План: GPU 1. Войдёт целиком, останется 6,5 ГиБ. Сборка остановится и запустится там. [Что изменится в команде ▸] [Отменить] [Перезапустить на GPU 1]
Путь: → GPU 1 <next>
── s4 GPU 0
Место сейчас: GPU 1 и RAM · Займёт: ≈22,9 ГиБ с кэшем · Из них в RAM: <warn> 14,1 ГиБ · [✓ Перетащить на дорожку]
Где запустить: занято, эта сборка, не помещается
▸ GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <warn> 2,1 ГиБ уйдёт в RAM | на карту ляжет 20,7, ответы будут медленнее | [✓ Выбрано]
• GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 14,1 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | Место сейчас
RAM | можно занять 21,5 из 60,5 ГиБ | <bad> Не хватает 10,8 ГиБ | нужно 32,3 с кэшем и запасом
Части: всего 19,9 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | двигать отдельно
  эксперты | Zeta-35B-Q4_K_S.gguf | 17,4 ГиБ | в библиотеке | можно перетащить
  слои и прочее | Zeta-35B-Q4_K_S.gguf | 2,53 ГиБ | в библиотеке | вместе со сборкой
План: GPU 0 и RAM. В RAM уйдёт 2,1 ГиБ, отвечать будет медленнее. [Что изменится в команде ▸] [Отменить] [Запустить на GPU 0]
Путь: → GPU 0 и RAM <next>
── s6 GPU 1
Место сейчас: GPU 0 · Займёт: не известно · [✓ Перетащить на дорожку]
Где запустить: занято
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Размер не известен | сколько займёт, покажет первый запуск | Место сейчас
▸ GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | Размер не известен | сколько займёт, покажет первый запуск | [✓ Выбрано]
RAM | можно занять 20,7 из 60,5 ГиБ | Сюда нельзя | whisper считает только на видеокарте
Части: не известны: движок не называет файлов, которые читает
План: GPU 1. Хватит ли места, покажет первый запуск. [Что изменится в команде ▸] [Отменить] [Запустить на GPU 1]
Путь: → GPU 1 <next>
── s12 RAM
Место сейчас: GPU 0 · Займёт: ≈10,9 ГиБ с кэшем · [✓ Перетащить на дорожку]
Где запустить: занято, эта сборка, не помещается
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком | займёт 10,9, останется 9,8 ГиБ | Место сейчас
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 2,1 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | [Положить сюда]
▸ RAM | можно занять 20,7 из 60,5 ГиБ | <warn> Войдёт, но медленно | займёт 10,9 ГиБ, считает процессор | [✓ Выбрано]
Части: всего 3,0 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | в памяти | двигать отдельно
  модель | Zeta-Voice-3B-Q4_K_M.gguf | 2,30 ГиБ | в библиотеке | движок не сказал | вместе со сборкой
  проектор | mmproj-Zeta-Voice-3B-Q8_0.gguf | 0,67 ГиБ | в библиотеке | GPU 0 по правилу | в RAM Положить так
План: RAM. Считать будет процессор, это медленно. [Что изменится в команде ▸] [Отменить] [Запустить в RAM]
Путь: → RAM <next>
── s12 projector
Место сейчас: GPU 0 · Займёт: ≈10,9 ГиБ с кэшем · [✓ Перетащить на дорожку]
Где запустить: занято, эта сборка, не помещается
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком | займёт 10,2, останется 10,5 ГиБ | Место сейчас
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 1,4 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | [Положить сюда]
RAM | можно занять 20,7 из 60,5 ГиБ | <warn> Войдёт, но медленно | займёт 10,9 ГиБ, считает процессор | [Положить сюда]
Части: всего 3,0 ГиБ [Свернуть ▾]
  часть | файл | размер | файл лежит | в памяти | двигать отдельно
  модель | Zeta-Voice-3B-Q4_K_M.gguf | 2,30 ГиБ | в библиотеке | движок не сказал | вместе со сборкой
  проектор | mmproj-Zeta-Voice-3B-Q8_0.gguf | 0,67 ГиБ | в библиотеке | GPU 0 по правилу | → RAM
План: проектор в RAM. На GPU 0 останется 10,5 ГиБ вместо 9,8. [Что изменится в команде ▸] [Отменить] [Запустить на GPU 0]
Путь: GPU 0, проектор в RAM <next>
"""
#: The rules, a scene each: what stands on the page among the rest, in this order. «= » begins all the presses of the step.
RULES = """
── peakCard: a peak of past runs over the card's room warns, and the place may be chosen
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> Может не хватить 3,2 ГиБ | по прошлым запускам нужно 12,0 с запасом, доступно 8,8 | [Положить сюда]
── peakRam: so does one over the machine's memory
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> Может не хватить 11,3 ГиБ RAM | по прошлым запускам нужно 32,0 с запасом, доступно 20,7 | [Положить сюда]
── peakOnRam
RAM | можно занять 20,7 из 60,5 ГиБ | <warn> Может не хватить 6,3 ГиБ | по прошлым запускам нужно 27,0 с запасом, доступно 20,7 | [Положить сюда]
── layers: layers laid by the hand are tried as they are
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> Может не хватить 6,2 ГиБ | слои расставлены вручную: нужно 15,0, свободно 8,8 | [Положить сюда]
── overShare: a model larger than its engine's share of the card is tried, and one whose card has no such share is not
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <warn> Может не хватить 5,6 ГиБ | модели с кэшем нужно 19,0, а vLLM берёт 60% карты | Место сейчас
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <bad> Не влезет | займёт 19,1, это 60% карты, свободно 8,8
── leastOpen: an engine that takes whatever is free names the least it starts on
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> Может не хватить 0,7 ГиБ | нужно хотя бы 9,5, свободно 8,8 | [Положить сюда]
── leastShut
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <bad> Не влезет | нужно хотя бы 9,5, свободно 8,8
── noShare
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <bad> Не влезет | займёт 15,0, свободно 8,8
── spillsShort: what does not go on the card has no room in the RAM
Место сейчас: GPU 0 и RAM · Займёт: ≈50,0 ГиБ с кэшем · Из них в RAM: <warn> 29,3 ГиБ · [✓ Перетащить на дорожку]
! <warn> RAM занимает Heron-35B: 24,4 ГиБ. Остановите её.
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <bad> Не хватает 10,6 ГиБ RAM | на карту ляжет 20,7, в RAM нужно 31,3 с запасом | Место сейчас
Путь: не хватает RAM <bad>
── huge: a hundred GiB and more are written whole
RAM | можно занять 20,7 из 60,5 ГиБ | <bad> Не хватает 289 ГиБ | нужно 310 с кэшем и запасом
── hair: a need and a room less than a tenth apart are never written alike
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <bad> Не влезет | займёт 8,82, свободно 8,80
── whole: an engine that keeps a part in the RAM by design goes in whole
Место сейчас: GPU 1 и RAM · Займёт: 8,5 ГиБ на карте и 24,5 в RAM
• GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <good> Войдёт целиком | займёт 8,5 на карте и 24,5 ГиБ в RAM | Место сейчас
RAM | можно занять 20,7 из 60,5 ГиБ | Часть сборки: 24,5 ГиБ | целиком сюда нельзя: Basalt считает только на видеокарте
Путь: GPU 1 и RAM
── keptInRam: a build kept in the RAM
Место сейчас: RAM · Займёт: ≈4,0 ГиБ с кэшем · [✓ Перетащить на дорожку]
• RAM | можно занять 20,7 из 60,5 ГиБ | <warn> Войдёт, но медленно | займёт 4,0 ГиБ, считает процессор | Место сейчас
Путь: RAM
── runsInRam
Работает на: RAM · Занимает: 4,0 ГиБ · [✓ Перетащить на дорожку]
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком | займёт 4,0, останется 16,7 ГиБ | [Перенести сюда]
• RAM | можно занять 20,7 из 60,5 ГиБ | <good> Работает здесь | занимает 4,0 ГиБ
Путь: RAM <done>
── runsOnTwo: a pair that runs stands on both of its cards, and neither is a place to move it to
Работает на: GPU 0, GPU 1 и RAM · Занимает: 18,0 ГиБ на картах и 1,0 в RAM · [✓ Перетащить на дорожку]
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Работает здесь | на карте 9,0 ГиБ
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <good> Работает здесь | на карте 9,0 ГиБ
Путь: GPU 0, GPU 1 и RAM <done>
── confirmed: a pair the engine is known to start on is no warning
Место сейчас: GPU 0 и GPU 1 · Займёт: ≈13,7 ГиБ с кэшем · [✓ Перетащить на дорожку]
Где запустить: занято, эта сборка, не помещается
── unsaidPlace: settings that name no place
Место сейчас: не известно · Займёт: ≈4,0 ГиБ с кэшем · [✓ Перетащить на дорожку]
Путь: место не известно
── noCards: a machine with no card has one place
Место сейчас: RAM · Займёт: ≈4,0 ГиБ с кэшем
Где запустить: занято, эта сборка
• RAM | можно занять 20,7 из 60,5 ГиБ | <warn> Войдёт, но медленно | займёт 4,0 ГиБ, считает процессор | Место сейчас
── third: a card that says nothing of its memory, and an empty one after it, the best
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <warn> 4,3 ГиБ уйдёт в RAM | на карту ляжет 20,7, ответы будут медленнее | Место сейчас
GPU 1 RTX 5090 | сколько свободно, машина не говорит | Размер не известен | сколько займёт, покажет первый запуск | [Положить сюда]
GPU 2 RTX 4060 Ti | свободно 16,0 из 16,0 ГиБ | <good> Войдёт целиком {лучшее место} | займёт 4,0, останется 12,0 ГиБ | [Положить сюда]
RAM | можно занять 20,7 из 60,5 ГиБ | <warn> Войдёт, но медленно | займёт 4,0 ГиБ, считает процессор | [Положить сюда]
── asking: the first answer is on its way
Место сейчас: GPU 1 · Займёт: Считаю… · [✓ Перетащить на дорожку]
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Считаю… | ответ придёт через секунду
• GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | Считаю… | ответ придёт через секунду | Место сейчас
── gone: the controller did not answer
Место сейчас: GPU 1 · Займёт: не известно
! <warn> Машина не ответила на расчёт. Войдёт ли сборка, пока не известно. [Посчитать снова]
Путь: не посчитано
── asked: it refused, in words of its own
! <warn> Размещение изменилось. Откройте сборку заново. Войдёт ли сборка, пока не известно. [Посчитать снова]
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Не посчитано
── parted: a model of which the library holds two files of three does not start anywhere
! <warn> В библиотеке 2 из 3 частей — сначала докачайте остальные на /hf [Скачать файл]
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Размер не известен | 2 из 3 частей | Место сейчас
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | Размер не известен | 2 из 3 частей
Части: [Свернуть ▾]
  часть 2 из 3 | Zeta-70B-Q4_K_M-00002-of-00003.gguf | 13,0 ГиБ | в библиотеке | вместе со сборкой
  часть 3 из 3 | Zeta-70B-Q4_K_M-00003-of-00003.gguf | — | файла нет | вместе со сборкой
── partsAsking: the parts, before and without the controller's word on where they lie
Части: Спрашиваю контроллер, где лежат части… [Свернуть ▾]
  модель | Zeta-35B-Q4_K_S.gguf | 19,9 ГиБ | в библиотеке
── partsFailed
Части: Контроллер не сказал, где лежат части. [Свернуть ▾]
── noLibrary
Части: не известны: библиотека ещё не прочитана
── refusedStart: a start refused for what is no memory
! <bad> The library has no acme/Zeta-TTS
Путь: GPU 0
── starting: no place may be chosen while it is on its way
Место сейчас: GPU 1 и RAM · Займёт: ≈19,7 ГиБ с кэшем · Из них в RAM: <warn> 10,9 ГиБ
= [Свернуть ▾]
── stopping
= [Свернуть ▾]
── groupOn: the group picks the place of its member
! Группа «По запросу» на GPU 1 включена. Она сама запустит сборку, когда придёт запрос.
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Сюда нельзя | место выбирает группа «По запросу»: GPU 1
RAM | можно занять 21,5 из 60,5 ГиБ | Сюда нельзя | место выбирает группа «По запросу»: GPU 1
= [Свернуть ▾]
Путь: 14,1 ГиБ уйдёт в RAM
── groupOff: one that is off starts nothing, and that is no fault of the place
! <warn> Сборка в группе «По запросу» на GPU 1, а группа выключена. Включите группу, и она сама запустит сборку. [Включить группу]
= [Включить группу] [Свернуть ▾]
Путь: 14,1 ГиБ уйдёт в RAM
── groupTurn: a group that is on stops its other one first: the row of its card counts that stop
! Группа «По запросу» на GPU 1 включена. Она сама запустит сборку, когда придёт запрос.
• GPU 1 RTX 5090 | станет свободно 30,3 из 31,8 ГиБ | <good> Войдёт целиком | займёт 19,1, останется 11,2 ГиБ | Место сейчас
Путь: GPU 1
── groupTight: and what does not go in then does not go at all
• GPU 1 RTX 5090 | станет свободно 30,3 из 31,8 ГиБ | <bad> Не влезет | займёт 31,2, это 98% карты, свободно 30,3 | Место сейчас
Путь: не влезет <bad>
── planCode: nobody is stopped for a model whose own code is not trusted
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком | займёт 14,4, останется 6,3 ГиБ | Место сейчас
▸ GPU 1 RTX 5090 | станет свободно 31,3 из 31,8 ГиБ | <good> Войдёт целиком | займёт 19,1, останется 12,1 ГиБ | [✓ Выбрано]
План: GPU 1. Сначала остановится Heron-35B. Запуск не пройдёт: Zeta загружается своим кодом на Python, а сборка ему не доверяет: пуск отменён. Включите доверие в настройках сборки полем TRUST_REMOTE_CODE — и только для авторов, которым доверяете: этот код выполняется на машине. [Что изменится в команде ▸] [Отменить] (Запустить на GPU 1)
Путь: → GPU 1
── planTrusted
План: GPU 1. Сначала остановится Heron-35B. [Что изменится в команде ▸] [Отменить] [Запустить на GPU 1]
Путь: → GPU 1 <next>
── planRefused: nor for a start the controller refuses
План: GPU 1. Сначала остановится Heron-35B. Запуск не пройдёт: studio: скаут 2.40.0 слишком старый для этого запуска. Обновите его до 2.48.0. [Что изменится в команде ▸] [Отменить] (Запустить на GPU 1)
Путь: → GPU 1 <bad>
── planNoFile: nor for a file nobody has
• GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | Размер не известен | файла нет в библиотеке | Место сейчас
План: GPU 1. Сначала остановится Heron-35B. Запуск не пройдёт: файла модели нет в библиотеке — сначала скачайте его на /hf [Что изменится в команде ▸] [Отменить] (Запустить на GPU 1)
── draftRefused: a new build is told the same
▸ GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком | займёт 9,9, останется 10,8 ГиБ | [✓ Выбрано]
Место: GPU 0. Запуск не пройдёт: studio: скаут 2.40.0 слишком старый для этого запуска. Обновите его до 2.48.0. [Отменить]
── keptOn: a new build that a group keeps already, and is on
! Группа «По запросу» на GPU 1 включена. Она сама запустит сборку, когда придёт запрос. [К моделям]
── guest: a guest reads the same, and is given no press that writes
Место сейчас: GPU 1 и RAM · Займёт: ≈19,7 ГиБ с кэшем · Из них в RAM: <warn> 10,9 ГиБ
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком {лучшее место} | займёт 19,7, останется 1,0 ГиБ
= [Свернуть ▾]
── guestRuns
Работает на: GPU 0 · Занимает: 2,3 ГиБ на карте и 0,3 в RAM · Пик за всё время: 2,3 + 3,2 ГиБ
GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <good> Войдёт целиком | займёт 2,3, останется 6,5 ГиБ
=
── guestGroup
! <warn> Сборка в группе «По запросу» на GPU 1, а группа выключена. Включите группу, и она сама запустит сборку.
= [Свернуть ▾]
── guestNoFile
! <warn> Файла этой модели нет в библиотеке, поэтому размер не посчитать. Сначала скачайте файл.
= [Свернуть ▾]
── guestPlan: a plan a guest dragged onto a lane says whether it goes, then whose the start is
План: GPU 0. Войдёт целиком, останется 1,0 ГиБ. Запускать модели может только администратор. [Отменить]
= [✓ Выбрано] [Свернуть ▾] [Отменить]
── guestRam: what holds the start back from everybody stands first
План: RAM. Не хватает 8,4 ГиБ, запуск не пройдёт. Выберите другое место или меньшее окно контекста. Запускать модели может только администратор. [Отменить]
= [✓ Выбрано] [Свернуть ▾] [Отменить]
── guestStops: a guest's question knows no plan: the rows are of the machine as it is
• ▸ GPU 1 RTX 5090 | свободно 8,8 из 31,8 ГиБ | <warn> 10,9 ГиБ уйдёт в RAM | на карту ляжет 8,8, ответы будут медленнее | [✓ Выбрано]
План: GPU 1. Сначала остановится Heron-35B. Запускать модели может только администратор. [Отменить]
Путь: → GPU 1 <next>
── guestMoves
План: GPU 1. Войдёт целиком, останется 6,5 ГиБ. Сборка остановится и запустится там. Запускать модели может только администратор. [Отменить]
= [✓ Выбрано] [Отменить]
── guestUnlocked: a guest puts a new build together as before
Место: не выбрано · Займёт: не известно
! Сначала зафиксируйте сборку тумблером слева. Запускать модели может только администратор, поэтому места для новой сборки не посчитаны.
=
── guestDraft
! Запускать модели может только администратор, поэтому места для новой сборки не посчитаны.
Место: GPU 0. Запускать модели может только администратор. [Отменить]
= [✓ Перетащить на дорожку] [✓ Выбрано] [Свернуть ▾] [Отменить]
── guestCode
! <warn> Эта модель запускает свой код на Python. Без вашего доверия vLLM её не запустит. Код работает на этой машине: доверяйте, только если доверяете авторам модели. Запускать модели может только администратор, поэтому места для новой сборки не посчитаны. [Доверять коду модели]
── latePlan: an administrator the caravan names late is given the presses as soon as the page is drawn again
Место сейчас: GPU 1 и RAM · Займёт: ≈19,7 ГиБ с кэшем · Из них в RAM: <warn> 10,9 ГиБ · [✓ Перетащить на дорожку]
План: GPU 0. Войдёт целиком, останется 1,0 ГиБ. [Что изменится в команде ▸] [Отменить] [Запустить на GPU 0]
── lateStops: and the answer that knows the plan
• ▸ GPU 1 RTX 5090 | станет свободно 31,4 из 31,8 ГиБ | <good> Войдёт целиком | займёт 19,7, останется 11,7 ГиБ | [✓ Выбрано]
План: GPU 1. Сначала остановится Heron-35B. [Что изменится в команде ▸] [Отменить] [Запустить на GPU 1]
── lateDraft
Место: не выбрано · Займёт: ≈9,9 ГиБ с кэшем · [Перетащить на дорожку]
GPU 0 RTX 3090 | свободно 20,7 из 24,0 ГиБ | <good> Войдёт целиком {лучшее место} | займёт 9,9, останется 10,8 ГиБ | [Положить сюда]
"""


class Shown:
    """The step «Place» as a page shows it: what a person reads there, from the top. A press is «[its words]», a shut one «(its words)»; a pressed one begins with ✓, one that
    unfolds something ends with ▸, or ▾ while it is open. A tone stands before its words, <good>, <warn>, <bad>."""

    def __init__(self, html):
        self.page = Tree.of(html)

    @property
    def room(self):
        """The step itself, for a page where it is open."""
        return self.page.one("machine-build-place")

    @staticmethod
    def words(node):
        return " ".join(re.sub("⟦[^⟧]*⟧", " ", node.says).split())

    @classmethod
    def press(cls, node):
        fold = {"true": " ▾", "false": " ▸"}.get(node["aria-expanded"], "")
        words = f"{'✓ ' if node['aria-pressed'] == 'true' else ''}{cls.words(node)}{fold}"
        return f"({words})" if node.shut else f"[{words}]"

    @classmethod
    def presses(cls, node):
        return [cls.press(one) for one in node.tags("button")]

    @staticmethod
    def tone(node):
        return next((f"<{word[3:]}> " for word in node["class"].split() if word in ("is-good", "is-warn", "is-bad")), "")

    @property
    def facts(self):
        shown = [one for one in self.room.all("machine-build-fact") if not one.hidden]
        return " · ".join([" ".join([f"{self.words(one.tags('dt')[0])}: {self.tone(one)}{self.words(one.tags('dd')[0].tags('bdi')[0])}", *self.presses(one)]) for one in shown]
                          + [self.press(one) for one in self.room.all("machine-build-cargo")])

    def tip(self, key):
        """The hover of a fact, "" for one that only repeats its words."""
        fact = self.room.one("machine-build-fact", key)
        return "" if fact["title"] == self.words(fact.tags("dd")[0].tags("bdi")[0]) else " ".join(fact["title"].split())

    @property
    def note(self):
        return "".join(f"! {self.tone(one)}{' '.join([self.words(one.tags('p')[0]), *self.presses(one)])}" for one in self.room.all("machine-build-place-note"))

    @property
    def head(self):
        places = self.room.one("machine-build-part", "places")
        legend = next(one for one in places.walk() if one["class"] == "place-marks")
        return f"{places.tags('b')[0].says}: {', '.join(one.says for one in legend.children)}"

    def row(self, key):
        """• stands before the place where the build is, ▸ before the one the plan lays it at."""
        row = self.room.one("machine-build-place-row", key)
        name, memory, says, act = row.children
        kind = row["class"].split()
        words, small = ([one for one in says.children if one.tag == tag] for tag in ("b", "span"))
        best = [one.says for one in says.walk() if one["class"] == "place-best"]
        said = " ".join(one.tags("span")[0].says for one in words) + "".join(f" {{{one}}}" for one in best)
        free = next(one.says for one in memory.walk() if one["class"] == "place-free")
        marks = ("• " if "is-here" in kind else "") + ("▸ " if "is-planned" in kind else "")
        return " | ".join(one for one in [marks + name.says, free, self.tone(says) + said, " ".join(one.says for one in small), " ".join(self.presses(act)) or act.says] if one.strip())

    @property
    def rows(self):
        return [self.row(one["data-t-id"]) for one in self.room.all("machine-build-place-row")]

    def held(self, key):
        """Who is named on the bar of a place, and what its hover says; None where there is no bar."""
        bar = next((one for one in self.room.one("machine-build-place-row", key).walk() if one["class"] == "place-bar"), None)
        return bar and (" ".join(one.says for one in bar.tags("em")), bar["title"])

    #: GiB of the machine's memory: the end of its bar, by which the pieces of every bar are read back.
    RAM_GIB = 60.5

    def bar(self, key):
        """The pieces of the bar of a place, in GiB from its left end."""
        def at(row):
            pieces = [one for one in self.room.one("machine-build-place-row", row).walk() if one.tag == "i" and one["style"].startswith("--x")]
            return {one["class"][3:]: [float(figure) for figure in re.findall(r"[\d.]+(?=%)", one["style"])] for one in pieces}
        pieces, whole = at(key), at("ram")["end"][0]
        gib = lambda share: f"{share * self.RAM_GIB / whole:.1f}".replace("0.0", "0")
        if any(sum(piece) > 100.02 for piece in pieces.values()):
            return f"past the bar: {pieces}"
        said = [f"{name} {gib(pieces[name][0])}–{gib(sum(pieces[name]))}" for name in ("used", "own", "kept", "over") if name in pieces]
        return f"{', '.join(said)} of {gib(pieces['end'][0])}" if pieces else ""

    @property
    def parts(self):
        out = []
        for one in self.room.all("machine-build-part", "parts"):
            out.append(" ".join(["Части:", self.words(one.one("machine-build-place-parts-line")), *[self.press(fold) for fold in one.all("machine-build-place-parts-fold")]]).replace(":  ", ": "))
            for table in one.all("machine-build-place-partlist"):
                out += ["  " + " | ".join(self.words(cell) for cell in line.children) for line in table.all(role="row")]
            out += [f"  {self.press(more)}" for more in one.all("machine-build-place-parts-small")]
        return out

    @property
    def foot(self):
        return "".join(" ".join([self.words(one.tags("p")[0]), *self.presses(one)]) for one in self.room.all("machine-build-place-plan"))

    @property
    def path(self):
        step = self.page.one("machine-build-step", "place")
        marks = [word[3:] for word in step["class"].split() if word in ("is-done", "is-bad", "is-next", "is-dim")]
        return " ".join(["Путь:", self.words(step).replace("4 · Место", "", 1).strip(), *[f"<{one}>" for one in marks]])

    @property
    def power(self):
        """«Power» and the line over the path, without the time of the stop."""
        switch, words = (next(one for one in self.page.all(name) if one["data-t-id"].endswith(":power")) for name in ("launch-safety-toggle", "launch-safety-state"))
        line = next((self.words(one) for one in self.page.walk() if one["class"] == "launch-path-says"), "")
        return " | ".join([switch["data-t-state"], self.words(words), line.replace("время не известно · ", "")])

    @property
    def lines(self):
        return [one for one in [self.facts, self.note, self.head, *self.rows, *self.parts, self.foot, self.path] if one]


def told(text):
    """The scenes of a text by their names: the lines under «── name: what it is»."""
    return {head.split(":")[0].strip(): lines.splitlines() for head, _, lines in (one.partition("\n") for one in text.strip().removeprefix("── ").split("\n── "))}


class Test:
    HERE = "Сюда сборка запустится, если включить «Питание»"
    ON_GPU0, ON_GPU1 = ("Finch-ASR и Wren-ASR", "Занято 3,3\u00a0ГиБ: Finch-ASR и Wren-ASR"), ("Heron-35B", "Занято 23,0\u00a0ГиБ: Heron-35B")
    IN_RAM = ("система и Heron-35B", "Свободно 27,1\u00a0ГиБ. Из них 6,4 Караван держит про запас, чтобы машине хватило памяти")

    def __init__(self):
        self.failures = []

    def same(self, got, want, what):
        if got != want:
            self.failures.append(f"{what}\n    got:  {json.dumps(got, ensure_ascii=False, default=str)}\n    want: {json.dumps(want, ensure_ascii=False, default=str)}")

    # ── what is read ─────────────────────────────────────────────────────────────────────────────────

    def fillings(self, out):
        """The whole step in each of them, from the facts to the word in the path."""
        for name, want in {**told(FILLINGS), **told(PLANS)}.items():
            got = Shown(out["drawn"][name]).lines
            for one in [f"- {line}" for line in want if line not in got] + [f"+ {line}" for line in got if line not in want] or ([] if got == want else ["the lines stand in another order"]):
                self.failures.append(f"{name}: {one}")

    def rules(self, out):
        for name, want in told(RULES).items():
            shown = Shown(out["drawn"][name])
            got, at = shown.lines, 0
            for line in want:
                if line.startswith("="):
                    self.same(" ".join(shown.presses(shown.room)), line[1:].strip(), f"{name}: all the presses of the step")
                elif line in got[at:]:
                    at = got.index(line, at) + 1
                else:
                    self.failures.append(f"{name}: not on the page: {line}\n    " + "\n    ".join(got))

    NO_ROOM, OLD, GROUP_OFF = "туда не влезет", "studio: скаут 2.40.0 слишком старый для этого запуска. Обновите его до 2.48.0.", \
        "Zeta — сборка группы по запросу GPU 1, а группа выключена: включите группу, и она сама выведет свои сборки на карты."
    TURN_ON = "включите «Питание», чтобы запустить, или перенесите её на другую полосу"

    def power(self, out):
        """«Power» and the line over the path say what the open step says of the start: `state | the switch's words | the line's`. What only wants room is «no room», what is refused
        for another reason says it, and nobody is told to turn on what the controller would refuse."""
        want = {
            "s1": f"ready | готово к пуску · GPU 1 · RAM | {self.TURN_ON}", "s5": f"room | {self.NO_ROOM} | {self.NO_ROOM}", "s7": f"room | {self.NO_ROOM} | {self.NO_ROOM}",
            # nobody answered, or nobody asked: «Power» is what it was
            "s11": f"ready | готово к пуску · GPU 1 · RAM | {self.TURN_ON}", "folded": f"ready | готово к пуску | {self.TURN_ON}",
            "refusedStart": "standing | the library has no acme/Zeta-TTS | the library has no acme/Zeta-TTS", "failedShort": f"failed | {self.NO_ROOM} | ",
            # the other one of the group is named where it is all that stands in the way
            "groupOff": f"standing | {self.GROUP_OFF} | {self.GROUP_OFF}", "n6": f"unknown | Включить группу | {self.GROUP_OFF.replace('Zeta', 'Zeta-Omni')}",
            "groupTurn": "standing | карту занимает Heron-35B | карту занимает Heron-35B", "groupTight": f"room | {self.NO_ROOM} | {self.NO_ROOM}",
            "planTrusted": "ready | готово к пуску · GPU 1 | запустится на GPU 1", "planRefused": f"standing | {self.OLD} | {self.OLD}", "draftRefused": f"standing | {self.OLD} | {self.OLD}",
            # what keeps the start from everybody stands before whose the start is
            "guest": "admin | только администратор | запустить может только администратор", "guestShort": f"room | {self.NO_ROOM} | {self.NO_ROOM}",
        }
        self.same({name: Shown(out["drawn"][name]).power for name in want}, want, "the switch «Power» and the line over the path")

    def late(self, out):
        """What an administrator is shown before the caravan said who looks is a guest's."""
        before = {name: Shown(html) for name, html in out["before"].items()}
        self.same([before["latePlan"].foot, before["lateStops"].foot, before["lateDraft"].note, before["lateDraft"].presses(before["lateDraft"].room)],
                  [Shown(out["drawn"]["guestPlan"]).foot, Shown(out["drawn"]["guestStops"]).foot, "! Запускать модели может только администратор, поэтому места для новой сборки не посчитаны.",
                   ["[Перетащить на дорожку]", "[Свернуть ▾]"]], "before the caravan says who looks")
        plain = {"hostId": "box", "cellId": "c1"}
        self.same(out["sent"]["latePlan"], [["/api/cell-places", plain]], "a plan with nothing that stops is the same question, whoever asks it")
        self.same(out["sent"]["lateStops"], [["/api/cell-places", plain], ["/api/cell-places", {**plain, "placement": {"kind": "model", "cards": [1]}, "evict": [{"cellId": "heron", "pid": 105}]}]],
                  "what stops before the start is asked once an administrator looks")
        self.same([len(out["sent"][name]) for name in ("n1", "n8", "guestCode", "lateDraft", "guestStops")], [0, 0, 0, 1, 1], "how often the places are asked: of a build not locked, of a guest's new one, of one late")

    def hovers(self, out):
        """Who holds a place stands on its bar and in its hover: never the build itself on its own bar, and of the RAM what is kept of what is free."""
        for name, want in {"s1": {"0": self.ON_GPU0, "1": self.ON_GPU1, "ram": self.IN_RAM}, "s2": {"0": self.ON_GPU0, "1": ("", self.ON_GPU1[1]), "ram": ("система", self.IN_RAM[1])},
                           "s3": {"0": ("Wren-ASR", self.ON_GPU0[1]), "1": self.ON_GPU1, "ram": self.IN_RAM}, "s8": {"0": self.ON_GPU0, "1": ("", ""), "ram": self.IN_RAM},
                           "s11": {"0": self.ON_GPU0, "1": self.ON_GPU1, "ram": (self.IN_RAM[0], "Занято 33,4\u00a0ГиБ: система, Finch-ASR, Wren-ASR и Heron-35B")},
                           "third": {"0": self.ON_GPU0, "1": None, "2": ("", ""), "ram": ("система", self.IN_RAM[1])}}.items():
            shown = Shown(out["drawn"][name])
            self.same({key: shown.held(key) for key in want}, want, f"{name}: who is on the bar of a place, and what its hover says")
        tips = {"s1 place": self.HERE, "s1 size": "собственный кэш черновика не посчитан", "s13 place": "Сборка делит модель между этими картами", "guest place": self.HERE,
                "s2 peak": "Пик от 20.12.2026 09:00: ОЗУ 24,5 ГиБ, карта 1 — 28,3 ГиБ.", "s3 place": "",
                # A start that would be refused, or is on its way, or is a group's to make, is no promise of «Power».
                "s7 place": "", "s10 place": "", "refusedStart place": "", "starting place": "", "groupOn place": "", "spillsShort place": ""}
        self.same({key: Shown(out["drawn"][key.split()[0]]).tip(key.split()[1]) for key in tips}, tips, "the hovers of the facts")
        self.same([one["title"] for one in Shown(out["drawn"]["s3"]).room.one("machine-build-place-row", "1").walk() if "place-says" in one["class"]],
                  ["Посчитано по прошлым запускам: своего правила памяти у движка нет"], "a place weighed by past runs says so")
        self.same(Shown(out["drawn"]["s9"]).room.one("machine-build-place-note").tags("p")[0]["title"].splitlines()[-1], "CUDA out of memory", "the last lines of the log are in the hover of a start that failed")

    def bars(self, out):
        """GiB from the left end of the bar, read back by the end of the RAM's: one scale for every place, and nothing past the bar."""
        ram = "used 0–33.4, own 33.4–54.1, kept 54.1–60.5"
        for name, want in {
            "s1": {"0": "used 0–3.3, own 3.3–23.0 of 24.0", "1": "used 0–23.0, own 23.0–31.8, over 31.8–42.7 of 31.8", "ram": f"{ram}, over 54.1–62.5 of 60.5"},
            "s2": {"0": "used 0–3.3 of 24.0", "1": "used 0–0.4, own 0.4–23.0 of 31.8", "ram": "used 0–9.0, own 9.0–33.4, kept 54.1–60.5 of 60.5"},
            "s5": {"0": "used 0–3.3, own 3.3–24.0, over 24.0–24.9 of 24.0", "1": "used 0–23.0, own 23.0–31.8, over 31.8–51.7 of 31.8", "ram": "used 0–33.4, kept 54.1–60.5 of 60.5"},
            # The build stands on the card, and the RAM is what it is short of.
            "s7": {"1": "used 0–23.0, own 23.0–31.5 of 31.8", "ram": "used 0–33.4, own 33.4–53.6, kept 53.6–60.5, over 53.6–69.4 of 60.5"},
            "s8": {"1": "used 0–0.4, own 0.4–20.1 of 31.8"}, "n1": {"0": "used 0–3.3 of 24.0", "ram": "used 0–33.4 of 60.5"},
            "overShare": {"0": "used 0–3.3, own 3.3–17.7 of 24.0"}, "third": {"1": "", "2": "own 0–4.0 of 16.0"},
            "huge": {"ram": f"{ram}, over 54.1–90.7 of 60.5"},
        }.items():
            shown = Shown(out["drawn"][name])
            self.same({key: shown.bar(key) for key in want}, want, f"{name}: what is drawn on the bars")

    # ── what is pressed ──────────────────────────────────────────────────────────────────────────────

    def presses(self, out):
        """Whose press each of them is, by the attribute its listener reads; and a thing that is dragged is no press of the stage."""
        def one(name, words):
            found = [node for node in Shown(out["drawn"][name]).room.tags("button") if Shown.words(node) == words]
            return {key: value for key, value in found[0].attrs.items() if key.startswith("data-") and key not in ("data-t", "data-t-id", "data-t-state", "data-machine-own")} if len(found) == 1 else found
        for (name, words), want in {
            ("s1", "Положить сюда"): {"data-place-lay": "0", "data-place-build": "c1"}, ("s1 GPU 0", "Выбрано"): {"data-machine-plan-cancel": ""}, ("s1 GPU 0", "Отменить"): {"data-machine-plan-cancel": "c1"},
            ("s1 GPU 0", "Запустить на GPU 0"): {"data-machine-plan-start": "c1"}, ("s3 GPU 1", "Перезапустить на GPU 1"): {"data-machine-plan-start": "c1"}, ("n3", "Отменить"): {"data-machine-plan-cancel": "new"},
            ("s5", "К настройкам"): {"data-build-step": "params"}, ("s10", "Скачать файл"): {"data-build-step": "quant"}, ("s2", "Забыть"): {"data-machine-peak-forget": "c1"},
            ("s12", "Положить так"): {"data-part-lay": "c1", "data-part-kind": "projector", "data-part-place": "ram"}, ("s1", "Перетащить на дорожку"): {"data-machine-pick": "c1"},
            ("groupOff", "Включить группу"): {"data-od-enable": "c1", "data-od-group": "g1"}, ("n6", "Включить группу"): {"data-enable-launch-group": "g1"}, ("n6", "К моделям"): {"data-launch-models": ""},
            ("n7", "Доверять коду модели"): {"data-build-trust": ""},
        }.items():
            self.same(one(name, words), want, f"{name}: «{words}»")
        for name, html in out["drawn"].items():
            for node in (one for room in Shown(html).page.all("machine-build-place") for one in room.walk()):
                dragged = "data-machine-pick" in node.attrs or "data-machine-part" in node.attrs
                if (node.tag == "button" and not dragged) != ("data-machine-own" in node.attrs):
                    self.failures.append(f"{name}: {node!r} is {'dragged and has a press of its own' if dragged else 'a press the drag would take'}")
        self.same([node["data-machine-part-kind"] for name in ("s1", "n2") for node in Shown(out["drawn"][name]).room.all("machine-build-place-part-grip")], ["experts", "projector", "train:projector"],
                  "a part of a new build is taken off its train")
        named = Shown(out["drawn"]["s1 GPU 0"]).room
        self.same([one.name for one in named.all("machine-build-place-lay") + named.all("machine-build-place-parts-fold")], ["Выбрано: GPU 0", "Свернуть: Части сборки"], "what a screen reader calls a press of a row")
        self.same([Shown(out["drawn"][name]).room.one("machine-build-place-note")["role"] for name in ("s9", "groupOn")], ["alert", "status"], "a warning is said aloud, a word is not")

    def lays(self, out):
        """«Положить сюда» chooses a place and starts nothing."""
        said = {name: Shown(html) for name, html in out["pressed"].items() if isinstance(html, str)}
        waits = said["waits"].room.one("machine-build-place-lay", "0")
        self.same([said["waits"].row("0").split(" | ")[-1], waits["aria-busy"], said["waits"].foot], ["(Положить сюда)", "true", ""], "while the controller answers the press waits, and no plan is there")
        self.same([said["refused"].note, said["refused"].foot, said["refused"].row("0").split(" | ")[-1]],
                  ["! <bad> GPU 0: положить не получилось. Размещение изменилось. Откройте сборку заново.", "", "[Положить сюда]"], "a refusal lays nothing, says why and leaves the press")
        self.same(said["unheard"].note, "! <bad> GPU 0: положить не получилось. Машина не ответила на расчёт. Войдёт ли сборка, пока не известно.", "no answer is said as none")
        self.same([said["laid"].note, said["laid"].foot], ["", told(PLANS)["s1 GPU 0"][-2]], "the plan, and nothing of what was refused before it")
        self.same([path for path, _ in out["pressed"]["asked"]], ["/api/cell-places"] + ["/api/cell-ram-plan"] * 3, "the controller is only asked: nothing is saved and nothing starts")

    def starts(self, out):
        """The controller's word on the start of the plan is the first, whatever the row of the place says."""
        for name, state, foot, path in [
            ("shortOfRam", "refused", "План: GPU 0. Не хватает 2,0 ГиБ RAM, запуск не пройдёт. Выберите другое место или меньшее окно контекста. [Что изменится в команде ▸] [Отменить] (Запустить на GPU 0)", "Путь: GPU 0 · мало места <bad>"),
            ("shortOfCard", "refused", "План: GPU 0. Не хватает 2,0 ГиБ, запуск не пройдёт. Выберите другое место или меньшее окно контекста. [Что изменится в команде ▸] [Отменить] (Запустить на GPU 0)", "Путь: GPU 0 · мало места <bad>"),
            ("inWords", "refused", "План: GPU 0. Запуск не пройдёт: Основная карта должна поддерживать sm_120, например RTX 5090. [Что изменится в команде ▸] [Отменить] (Запустить на GPU 0)", "Путь: → GPU 0 <bad>"),
            ("allowed", "ready", "План: RAM. Может не хватить 8,4 ГиБ. [Что изменится в команде ▸] [Отменить] [Запустить в RAM]", "Путь: → RAM <next>"),
            ("notSaid", "refused", "План: RAM. Не хватает 8,4 ГиБ, запуск не пройдёт. Выберите другое место или меньшее окно контекста. [Что изменится в команде ▸] [Отменить] (Запустить в RAM)", "Путь: RAM · мало места <bad>"),
            ("running", "ready", "План: GPU 0. Войдёт целиком, останется 1,0 ГиБ. [Что изменится в команде ▸] (Отменить) (Запустить на GPU 0)", "Путь: → GPU 0 <next>"),
            ("overTwo", "ready", "План: GPU 0 и GPU 1. [Что изменится в команде ▸] [Отменить] [Запустить на GPU 0 и GPU 1]", "Путь: → GPU 0 и GPU 1 <next>"),
        ]:
            shown = Shown(out["pressed"][name])
            self.same([shown.room.one("machine-build-place-plan")["data-t-state"], shown.foot, shown.path], [state, foot, path], f"the plan, {name}")

    def folds(self, out):
        self.same([out["pressed"]["engineAsked"], out["pressed"]["unlined"]], [0, {"words": "Размещение на картах не подтверждено."}], "the engine is asked about by the first word that names it")
        said = {name: Shown(out["pressed"][name]) for name in ("unfolded", "folded", "forgotten", "again")}
        parts = said["unfolded"].parts
        self.same([parts[0], len(parts), *parts[1:5], parts[-1]], ["Части: всего 32,0 ГиБ [Свернуть ▾]", 20, "  раздел файла | размер | файл лежит", "  experts | 16,9 ГиБ | в библиотеке", "  gguf | 11,2 ГиБ | в библиотеке",
                   "  dense_i8 | 1,30 ГиБ | в библиотеке", "  s14 | 0,17 ГиБ | в библиотеке"], "a pack unfolded names its sections, the largest first")
        self.same([said["folded"].parts, out["pressed"]["forgets"]], [told(FILLINGS)["s2"][-2:-1], False], "folded again; and the peak's press is not the step's to make")
        self.same(said["forgotten"].facts, "Работает на: GPU 1 и RAM · Занимает: 22,6 ГиБ на карте и 24,4 в RAM · Пик за всё время: забыт", "the peak is said to be forgotten")
        self.same(said["again"].lines, told(FILLINGS)["s1"], "the press asks again, and the answer is drawn")
        grand = Shown(out["pressed"]["sections"]).parts
        self.same([len(grand), grand[-1], len(Shown(out["pressed"]["sectionsAll"]).parts)], [5, "  [Ещё 6 разделов меньше 0,05 ГиБ ▸]", 11], "the sections too small for a figure stand behind a press of their own")

    def command(self, out):
        """What the plan changes in the start line, a name a line: only what differs, and a line nobody said is no line that stays."""
        def said(name):
            block = Shown(out["pressed"][name]).room.one("machine-build-place-command")
            return [block["data-t-state"], *[Shown.words(one) for one in block.children if not isinstance(one, str)]] if block.tags("span") else [block["data-t-state"], Shown.words(block)]
        self.same(said("command"), ["said", "CUDA_VISIBLE_DEVICES=1 → CUDA_VISIBLE_DEVICES=0", "--device CUDA1 → --device CUDA0", "--threads не задан → --threads 1"], "the words that differ")
        self.same([said(name) for name in ("same", "refusedLine", "noLine", "lineAsked")], [["said", "Команда не изменится."], ["refused", "Для Basalt нужна видеокарта."],
                  ["failed", "Контроллер не показал строку запуска"], ["asking", "Строка запуска: спрашиваю контроллер…"]], "the same line, one refused, none, and one on its way")

    # ── the whole of it ──────────────────────────────────────────────────────────────────────────────

    def tongues(self, out):
        """In every language each scene says as much as in Russian, with no word of another and no hole in it."""
        for lang, pages in out["tongues"].items():
            for name, html in pages.items():
                room, russian = Shown(html).room, Shown(out["drawn"][name]).room
                said = " ".join([room.says, *[one[attr] for one in room.walk() for attr in ("title", "aria-label")]])
                bad = re.findall(r"undefined|NaN|null|\[object|[{}]|[а-яёА-ЯЁ]+|placeStep\w+|trainGib", said)
                self.same([bad[:5], len(list(room.walk()))], [[], len(list(russian.walk()))], f"{lang}, {name}: what must not be read, and as many things on the page as in Russian")

    def shapes(self, out):
        """The rows made up here are the ones the controller answers with: the same names, none of them left out."""
        spec = json.loads((ROOT / "rust/crates/admin/src/routes/openapi.json").read_text(encoding="utf-8"))
        said = spec["paths"]["/api/cell-places"]["post"]["responses"]["200"]["content"]["application/json"]["schema"]["properties"]
        row, now = said["places"]["items"], said["now"]
        self.same([sorted(out["shapes"]["now"]), sorted(out["shapes"]["row"]), sorted(out["shapes"]["ram"])],
                  [sorted(now["required"]), sorted([*row["required"], "card", "name"]), sorted([*row["required"], "roomMiB", "partMiB"])], "the names of an answer")

    def names(self, _out):
        """The classes the step's own sheet styles are the step's alone. The map of the cards in the form of a build (placement.js) has a head, a legend and a foot of its own, and under
        one name each sheet changed the other's."""
        sheets = {path.name: set(re.findall(r"\.(place-[\w-]+)", re.sub(r"/\*.*?\*/", "", path.read_text(encoding="utf-8"), flags=re.S))) for path in (ROOT / "static/css").glob("*.css")}
        own = sheets.pop("launch-place.css")
        assert "place-row" in own, sorted(own)
        self.same({name: sorted(own & said) for name, said in sheets.items() if own & said}, {}, "a class of the step that another sheet styles too")

    # ── the run ──────────────────────────────────────────────────────────────────────────────────────

    @staticmethod
    def drawn(icons=False):
        """Every scene as the page draws it: the answer of the probe in node, or None where there is no node. test_js_place_step_chrome.py shows the same ones to Chrome, with
        their `icons` and not the names of them."""
        node = find_node()
        if not node:
            return None
        probe = ROOT / "scripts" / f".probe_place_step_{os.getpid()}.tmp.mjs"
        probe.write_text((PROBE.replace("IconSnapshot.useNames();", "") if icons else PROBE) + emit("out"), encoding="utf-8")
        try:
            said = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, timeout=240, check=False,
                                  env={**os.environ, "JS_ROOT": str(ROOT), "JS_STUBS": "{}", "TZ": "UTC"})
        finally:
            probe.unlink(missing_ok=True)
        assert not said.returncode, said.stderr[-3000:]
        return json.loads(said.stdout[said.stdout.index("{"):])

    def run(self):
        out = self.drawn()
        if out is None:
            print("test_js_place_step: SKIPPED (no node)")
            return 0
        for claim in (self.fillings, self.rules, self.power, self.late, self.hovers, self.bars, self.presses, self.lays, self.starts, self.folds, self.command, self.tongues, self.shapes, self.names):
            try:
                claim(out)
            except (AssertionError, KeyError, IndexError, StopIteration, ValueError) as wrong:
                self.failures.append(f"{claim.__name__}: {wrong!r}"[:1200])
        for one in self.failures:
            print(f"✗ {one}")
        print(f"test_js_place_step: {'FAILED, ' + str(len(self.failures)) if self.failures else 'OK'}")
        return 1 if self.failures else 0


if __name__ == "__main__":
    sys.exit(Test().run())
