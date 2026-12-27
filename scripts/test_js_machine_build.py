#!/usr/bin/env python3
"""Value snapshot: static/js/machine-build.js — the launch block under the map of a machine's page (the owner, 2026-11-06), drawn since issue
#104 as the owner's form 2 «Путь сбоку» (2026-11-14): a path at the left — Model → 1 Engine → 2 Quant → 3 Settings → the «Lock assembly»
switch → 4 Place → the «Power» switch → Talk — and the stage at the right, one height in every state, with the node pressed.

The owner: a launch is built of three parts — the engine (a turbine), the carrier · quant (a cartridge), the setting (sliders). Each part is
a step of the path, its cards a grid in the stage; a card is pressed, or carried to the path, and the stage moves on to the next step. Once an
engine and a quant stand there, the lock makes the launch movable: the Place node holds it as a card carried onto a lane as a cell is. The
builder decides nothing a cell decides: the engine step is the grid of the engine IDs (issue #720, the owner's variant Б: engine-id-grid.js),
the marks of the model — ran, marked, each with its icon — put first (model-fits.js), and no file is refused for its name or kind: the engine reads the file at
its start and says what it says in the assembly's log; what refuses a card is what the controller refuses too — no engine in the registry, the
owner's block of the engine for the model, the machine's gate of the engine (#223, #760, as the board tells it). Which engines take
no file of the library is RunnerOffer's (runner-offer.js): such a card says so and is not refused. The locked assembly is a cell that is not made
yet: no cellId and no port, laid on the map under the builder's own key (2026-11-08: a cell is named when it is made and holds a port only
while it runs). What the path says beside its switches is decided in launch-path-state.js and pinned by scripts/test_js_launch_path.py.

Pinned by value, each claim with its negative:
  * nothing is drawn when no engines were told; with no model picked, every step is shut and the stage says how a launch is made;
  * the path: its steps in order, numbered, each with its value, the first step shown; the stage holds the node shown and no other;
  * every engine ID with an engine stands in one grid, an engine a tile (issue #748): marked first, then those on the machine, then the rest;
    three filters with their counts, a filter with nothing saying so, a word typed hiding the IDs it does not find; the star of an ID marks the
    model for it at the controller and the grid stands in the new order; a viewer has no star; quants by their folder and weight, none refused
    for the engine ID; settings only after an engine;
  * a node pressed shows its content, the model, the place, the power too; a node nobody named is refused;
  * a card put in its place moves the stage on to the next step not done; a card refused is dim, says why in its reason's place, and is
    not taken; the owner's per-model block refuses selection and keeps the card visible in red;
  * the choice of the launch on the rack is the builder's: the press that fixes takes it, the press that releases the lock and the drawing
    that leaves the block with nothing picked give it back (issue #171);
  * engine + quant make the launch whole; locked, it is chosen on the map under the builder's key, the stage on the place, the card carried
    onto a lane with its handle and the map's last line beside it; no port number anywhere; the steps stay on the path, buttons of their own;
  * «✕ Clear the pick» empties its step, a press on the card in its place too; while the launch's start is being made, nothing changes —
    a card carried onto the path neither;
  * a cell's settings carry no name, no files, no place, no engine, no port; its card names the cell by its cellId, and a row that names
    no cell is offered nothing; a saved set's numbers and switches become the config's words;
  * what the model's maker stated once is the first set (the preset a default cell became, 2026-11-07): its numbers as the config's words,
    named per field;
  * the sets are read once; reading, failed, rows left out — each said, never drawn as "none saved";
  * a change of what is picked drops a plan laid for the launch, and a plan for another cell stays; the cell its Start made empties the
    steps and the stage starts again, and the builder's key names nothing more;
  * a mouse carries a card — its copy under the pointer, the path lit — and let go over the path it is put; a finger is the stage's own
    scroll; the click that ends a carry is no press; a carry the browser takes over leaves nothing behind;
  * another node starts at the top of the stage, the same node stays where it was scrolled; the block has no ⤢ that makes it taller (issue #497);
  * the path's room brings into sight the switch the state line asks for — «Power» on «Ready», the lock on «Assembled» (issue #133) — so
    far as the node the stage shows stays in sight beside it; the same state again, or the operator's own scroll, moves nothing;
  * the block is written a part at a time by the live patch: the path when its words change, the stage when its content does, the requests
    the operator opened staying open;
  * a stopped inspected configuration's lock releases through the press into an editable draft carrying the cell's settings (issue #49);
    the saved assembly is not lost; a running cell's lock stays shut and its press does nothing;
  * a saved assembly is drawn in the block with its own path and stage (issue #104, stage 2): its shell carries its live figures, its one
    number is the record's (issue #110), its ⋯ stands at the foot; its state line is read off its power switch — running, starting,
    stopping, stopped, failed, not answering; each node says what it stands on and the place it lies on; the stage opens on its Power
    node (its facts over its conversation and its log, issue #676) and keeps the node pressed for that assembly; the Engine, Quant,
    Settings and Place nodes draw its note, its quant's chip and card, its settings with what is not applied and its command, its card
    carried onto a lane with the plan's line and its Start — each absence said; no window stands under the block.

The module is loaded FOR REAL; i18n (the English words) is a stand-in, and the document is one.

Run: python3 scripts/test_js_machine_build.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r'''
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const en = (await import("../static/js/i18n/en.js")).default;
globalThis.__stubReturns = { "i18n.t": (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, n) => (vars[n] === undefined ? `{${n}}` : vars[n])) };
const B = await import("../static/js/machine-build.js");
const P = await import("../static/js/machine-plan.js");
const { MachineModels } = await import("../static/js/machine-models.js");
const { LibraryLack } = await import("../static/js/library-lack.js");
const { RunnerOffer } = await import("../static/js/runner-offer.js");
const out = {};
// The page's timers are the harness's and do not keep node alive: a wait is node's own.
const pause = (await import("node:timers/promises")).setTimeout;

// The registry as the board's builder tells it, and the machine's gate of an engine (#223, #760; engine-gate.js
// EngineGate.takes is pinned on its own): it holds nothing back here, a scenario that closes it says so. No rule of which file an engine
// takes (issue #720): an engine ID is refused by no file's name — PQ2_0 is a file like another under llama.cpp.
// llama.cpp's row says the fields of its roles as the program does (contract/controller.json `roleFields`): a card of a build on fields
// is named by its window field, read by the role (#651 step 5.4c).
const LLAMA_ROLES = JSON.parse((await import("node:fs")).readFileSync(new URL("../contract/controller.json", import.meta.url), "utf8"))
  .runners.find((row) => row.id === "llama-server").roleFields;
const ROWS = [
  { id: "llama-server", icon: "🦙", labelKey: "runnerLlama", artifacts: ["gguf"], roleFields: LLAMA_ROLES },
  { id: "vllm", icon: "⚡", labelKey: "runnerVllm", artifacts: ["safetensors"] },
  { id: "strata", labelKey: "runnerStrata", artifacts: ["gguf"] },
  { id: "voice-clone", labelKey: "runnerWhisper", artifacts: ["*"], sharedPicker: "ignored" },
  { id: "ollama", labelKey: "runnerWhisper", artifacts: ["*"], editorTab: false },
  { id: "whisper", labelKey: "runnerWhisper", artifacts: ["whisper-size"] },
];
const gate = () => ({ ok: true });
const runners = { rows: ROWS, gate };
const Q4 = "Zeta-GGUF/unsloth/Q4_K_M/zeta-Q4_K_M.gguf";
const Q8 = "Zeta-GGUF/unsloth/Q8_0/zeta-Q8_0.gguf";
const PQ = "Zeta-GGUF/unsloth/PQ2_0/zeta-PQ2_0.gguf";
// A model's line as the list hands it (machine-models.js `lines`): its builds read off the library's rows by the list's own rule
// (MachineModels.build) — what the quant cards read, each with its parts' verdict (issue #136) — and their files and sizes in the same order.
const lineOf = (name, rows, rest = {}) => {
  const builds = rows.map((row) => MachineModels.build(row));
  return { name, rated: true, builds, files: builds.map((build) => build.file), sizes: builds.map((build) => build.gb), launches: [], ...rest };
};
// The model's cells by their names (cellId): stopped, so none holds a port. The first one's config still names a PORT, as a config saved
// before 2026-11-07 may: a port is no setting another launch takes. A row that names no cell is none of them.
const LINE = lineOf("Zeta-GGUF", [{ path: Q4, sizeGb: 17.6 }, { path: Q8, sizeGb: 30.24 }, { path: PQ, sizeGb: 0 }], {
  launches: [
    { cellId: "c22011", port: null, slotConfig: { RUNNER: "llama-server", MODEL_FILE: Q8, LLAMA_MODELS_DIR: "/m", MMPROJ_FILE: "mm.gguf", MODEL_NAME: "zeta", ALIAS: "z", PORT: "22011",
                                 CTX_SIZE: "65536", PARALLEL: "2", TEMPERATURE: "0.6", DEVICE: "CUDA0", N_GPU_LAYERS: "99", MAIN_GPU: "0", SPLIT_MODE: "row", ENV: "X=1" } },
    { cellId: "c22012", port: null, slotConfig: { RUNNER: "vllm", CTX_SIZE: "8192" } },
    { cellId: "c3f9a02b1", port: null, slotConfig: { CTX_SIZE: "4096" } },
    { port: 22014, slotConfig: { RUNNER: "llama-server", CTX_SIZE: "2048" } },
  ],
});
const CELLS = new Map([["c22011", { quant: "Q8_0" }]]);

// An element of the page as far as the builder touches it: its classes, its data, what it sits in.
const element = (dataset = {}, inside = {}) => {
  const el = { classes: new Set(), dataset, attrs: {}, style: {}, removed: false };
  el.classList = { add: (c) => el.classes.add(c), remove: (c) => el.classes.delete(c), toggle: (c, on) => (on ? el.classes.add(c) : el.classes.delete(c)), contains: (c) => el.classes.has(c) };
  el.closest = (sel) => (inside[sel] === "self" ? el : inside[sel] || null);
  el.remove = () => { el.removed = true; };
  el.getAttribute = (a) => el.attrs[a] ?? null;
  el.setAttribute = (a, v) => { el.attrs[a] = String(v); };
  el.removeAttribute = (a) => { delete el.attrs[a]; };
  return el;
};

// The page around a builder: a document that keeps its listeners, an element under the pointer, the block, the path's rail, the stage, a
// plan, a log. Every scenario below has a page of its own, so that what one does cannot make another pass or fail.
// The aliases the page has read (GET /api/aliases, #651 step 5.4c): the contract's catalog, each role held by the alias of its name. Every
// engine ID starts from its fields here (`ON_FIELDS`), as before the move: a build is its fields, a set's values are named and not sent; a
// scenario of llama.cpp moved onto values says so (`ON_VALUES`). The launch sets answer says no dictionary: the page reads none.
const { AliasCatalogReader: PAGE_ALIASES } = await import("../static/js/build-values.js");
const BV = JSON.parse((await import("node:fs")).readFileSync(new URL("../contract/build_values.json", import.meta.url), "utf8"));
// The engine IDs as /api/aliases says them (issue #720): the contract's four, each with the version it resolves to and the machines that
// lack it — vLLM's is not on "box". Basalt's engine is none the registry of this page knows: its card is no launch.
const ENGINE_IDS = BV.engineIds.map((row) => ({ ...row, name: null, missingMachines: row.engine === "vllm" ? [{ hostId: "box", name: "Box" }] : [],
  resolvedVersion: { "llama-server": "v1.1.1", vllm: "0.30.0", basalt: "0.8.0", strata: "v0.2.33" }[row.engine] || null }));
const ON_FIELDS = { groups: BV.groups, aliases: BV.aliases, unread: 0, engineIds: ENGINE_IDS,
                    roles: BV.aliases.filter((alias) => alias.role).map((alias) => ({ id: alias.role, holder: alias.id })) };
const ON_VALUES = { ...ON_FIELDS, engineIds: ENGINE_IDS.map((row) => ({ ...row, fromCommands: row.number === "E1" })) };
PAGE_ALIASES.PAGE.data = ON_FIELDS;
// The marks of the models (GET /api/model-fits, issue #720), read for the page: none of Zeta's at first — the cards stand in the table's
// order, the ones on the machine first. A word on a mark is the controller's answer (`FITS.post`).
const { ModelFitsReading } = await import("../static/js/model-fits.js");
const FITS = ModelFitsReading.PAGE;
Object.assign(FITS, { fits: {}, state: "read" });
const fitsSaid = [];
FITS.post = async (path, body) => { fitsSaid.push([path, body]); const marks = { ...(FITS.fits[body.model] || {}) };
  if (body.fit) marks[body.engineId] = { source: "manual", at: 1797552000 }; else delete marks[body.engineId];
  return { ok: true, model: body.model, engineId: body.engineId, fit: body.fit, fits: marks }; };
let answer = { sets: [{ id: 'cool', name: 'cool', source: 'owner', values: { temperature: 0.2, 'prompt-cache': true, 'top-k': 40 } }], warnings: { "Zeta-GGUF": { strata: true } }, unread: 2 };
const page = ({ ask = null, models = null, admin = false } = {}) => {
  const listeners = {};
  const log = [];
  const plan = new P.MachinePlan();
  const at = { under: null, asked: 0 };
  const panel = element();
  const rail = element({}, { "[data-build-rail]": "self" });
  const stage = { scrollTop: 0 };
  const ghosts = [];
  const doc = {
    addEventListener: (type, fn) => { (listeners[type] ||= []).push(fn); },
    querySelector: (sel) => (sel === '[data-t="machine-build"]' ? panel : sel === "[data-build-rail]" ? rail : sel === "[data-build-stage]" ? stage : null),
    elementFromPoint: () => at.under,
    body: { appendChild: (el) => ghosts.push(el) },
  };
  const b = new B.MachineBuild();
  b.warnings = {}; // This fixture knows the choices; first-read and failed-read absence are pinned separately.
  b.bind(doc, { ask: ask || (async () => { at.asked += 1; if (answer instanceof Error) throw answer; return answer; }),
                choose: (key) => log.push(["choose", key]), unchoose: (key) => log.push(["unchoose", key]),
                redraw: () => log.push(["redraw"]), plan, models, admin: () => admin });
  const fire = (type, e) => (listeners[type] || []).forEach((fn) => fn(e));
  const draw = (line = LINE, extra = {}) => b.html(line, "box", { cells: CELLS, runners, ...extra });
  // A card of the stage: a press on it, or a press that moves.
  const card = (kind, key, { dim = false } = {}) => {
    const el = element({ buildCard: kind, buildKey: key }, { "[data-build-card]": "self" });
    if (dim) el.attrs["aria-disabled"] = "true";
    el.getBoundingClientRect = () => ({ left: 90, top: 80, width: 150, height: 44 });
    el.cloneNode = () => { const copy = element({ buildCard: kind, buildKey: key }); copy.attrs["data-t"] = "machine-build-card"; return copy; };
    return el;
  };
  const step = (kind) => element({ buildStep: kind }, { "[data-build-step]": "self" });
  const x = (kind) => element({ buildEmpty: kind }, { "[data-build-empty]": "self" });
  const click = (target) => fire("click", { target });
  // A launch made whole by presses, as the operator would: the sets read, the engine, the quant.
  const whole = async () => { await b.readOnce(); draw(); click(card("engine", "E1")); draw(); click(card("quant", Q4)); draw(); log.length = 0; };
  return { b, log, plan, at, panel, rail, stage, ghosts, listeners, doc, fire, draw, whole, card, step, x, click };
};
// The engine IDs a typed word hides (issue #720): the node each stands in says it, by the words the search finds it by.
const hiddenOf = (html) => [...html.matchAll(/<span class="engine-version-box" data-fit-words="[^"]*" hidden><button[^>]*data-build-key="([^"]+)"/g)].map((m) => m[1]);
const attr = (tag, name) => (new RegExp(` ${name}="([^"]*)"`).exec(tag) || [])[1] ?? "";
const cardsOf = (html, kind) => [...html.matchAll(new RegExp(`data-build-card="${kind}" data-build-key="([^"]*)"[^>]*>`, "g"))].map((m) => [m[1], attr(m[0], "data-t-state"), attr(m[0], "title")]);
// The tiles of the engines (issue #748), each `[engine, its name as it is drawn, its state, what stands at the right of the name, the IDs in it]`.
const tilesOf = (html) => html.split(/<div class="engine-tile(?=[" ])/).slice(1).map((one) => [attr(one, "data-t-id"),
  one.split('data-t="engine-tile-name"')[1].split(">").slice(1).join(">").split("</b></span>")[0].replace(/<[^>]*>/g, ""), attr(one, "data-t-state"),
  unescape((one.match(/data-t="engine-tile-said"[^>]*>([^<]*)</) || [])[1] || ""), [...one.matchAll(/data-build-key="([^"]*)"/g)].map((m) => m[1])]);
// The bars of the files on the quant step (issue #749), each `[the words over its name and the name, what stands under it, what a press does, its
// state]`: "put" — into the build, "look" — shown, not put, "" — nothing. A saved build's are no presses.
const barsOf = (html) => html.split('class="launch-quant-bar ').slice(1).map((one) => [[...one.split("</button>")[0].matchAll(/<(?:small|b)>([^<]*)</g)].map((m) => m[1]).join(" "),
  unescape((one.match(/class="launch-quant-size[^>]*>([^<]*)</) || [])[1] || ""), /^[^>]* data-build-card="quant"/.test(one) ? "put" : /^[^>]* data-quant-focus="/.test(one) ? "look" : "",
  attr(one.slice(0, one.indexOf(">")), "data-t-state")]);
// The whole line a bar's hover says of its file, by the file.
const barTitle = (html, file) => unescape(attr((html.split('class="launch-quant-bar ').find((one) => one.includes(` data-quant-key="${file}"`)) || "").split(">")[0], "title"));
// The facts over a step — the ID picked (issue #748), what a saved assembly does now (issue #676) —, as they are read: which one and its value.
const factsOf = (html) => [...html.matchAll(/data-t="machine-build-fact" data-t-id="([a-z]+)"[^>]*><dt><bdi>[^<]*<\/bdi><\/dt><dd>([\s\S]*?)<\/dd>/g)].map((m) => [m[1], unescape(m[2].replace(/<[^>]*>/g, ""))]);
const words = (html, id) => [...html.matchAll(new RegExp(`data-t="machine-build-none" data-t-id="${id}(?:-\\d+)?">(?:<div>(?:<svg.*?</svg>)?<span>)?([^<]*)<`, "g"))].map((m) => m[1]);
// What the line over the bars says (issue #749).
const quantLine = (html) => [...html.matchAll(/data-t="machine-build-quant-line" data-t-state="[a-z]+">([^<]*)</g)].map((m) => unescape(m[1]));
const unescape = (s) => String(s).replace(/&#39;/g, "'").replace(/&quot;/g, '"').replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
// A step of the path: its kind, its mark, whether the stage shows it, its state, what it says.
const steps = (html) => [...html.matchAll(/<button type="button" class="launch-path-node is-([a-z]+)[^"]*" data-build-step="[a-z]+" data-machine-own aria-pressed="(true|false)"( disabled)? data-t="machine-build-step" data-t-id="[a-z]+" data-t-state="([a-z]+)" title="[^"]*">[\s\S]*?<\/small>(?:<strong[^>]*>(?:<span>)?([^<]*)(?:<\/span>)?<\/strong>)?<\/span><b class="launch-path-mark" aria-hidden="true">([^<]*)<\/b>/g)]
  .map((m) => [m[1], m[6], m[2] === "true", m[4], unescape(m[5])]);
const shut = (html) => [...html.matchAll(/ disabled data-t="machine-build-step" data-t-id="([a-z]+)"/g)].map((m) => m[1]);
const stageOf = (html) => (html.match(/data-t="machine-build-stage" data-t-id="([a-z]+)"/) || [])[1] || null;
// The steps framed as the step still to choose (issue #88, variant Б): by kind, in the path's order.
const nexts = (html) => [...html.matchAll(/class="launch-path-node is-([a-z]+)[^"]* is-next/g)].map((m) => m[1]);
// The switches marked as what waits for the operator (issue #133): the row's kind and what its mark names, in the path's order.
const waitsOf = (html) => [...html.matchAll(/<div class="launch-path-switch is-([a-z]+)[^"]*" data-build-waits="([a-z]+)">/g)].map((m) => `${m[1]}:${m[2]}`);
const cargo = (html) => (html.match(/<button type="button" class="launch-cargo[^"]*"[^>]*data-t="machine-build-cargo"[^>]*>/) || [""])[0];

// Nothing told, nothing drawn; nothing picked, said; the first drawing of a model: the steps, the engines' stage; the sets read once.
{
  const A = page();
  out.untold = A.b.html(LINE, "box", { cells: CELLS });
  // The page hands no wizard while no model is picked; one handed all the same is not drawn: there is no model to make a cell of.
  const none = A.b.html(null, "box", { runners, fresh: '<button type="button" class="ui-btn" data-machine-model-new="">New cell from this model</button>' });
  out.noModel = { state: /data-t="machine-build" data-t-state="none"/.test(none), stage: stageOf(none), how: /data-t="machine-build-how"/.test(none),
                  shut: shut(none), showShut: /data-build-step="power" data-machine-own aria-pressed="false" disabled data-t="machine-build-show-power"/.test(none),
                  steps: steps(none), next: nexts(none), wizard: /data-machine-model-new/.test(none), cards: /data-build-card/.test(none), x: /data-build-empty/.test(none),
                  phase: (none.match(/data-t="machine-build-phase" data-t-state="([a-z]+)"/) || [])[1], switches: (none.match(/data-t="launch-safety-toggle"/g) || []).length };
  const bound = () => Object.fromEntries(Object.entries(A.listeners).map(([type, list]) => [type, list.length])), once = bound();
  A.b.bind(A.doc, { redraw: () => A.log.push(["second bind"]) });
  out.binds = [once, bound()];
  const html = A.draw();
  const partsSame = html === `${A.b.parts.shell}${A.b.parts.path}${A.b.parts.stage}</section>`;
  // The engine IDs (issue #720, the owner's variant Б): one grid of every engine ID with an engine — the ones whose version is on the
  // machine first —, its filters with how many each shows, a filter that shows nothing saying so, «Show all», a word typed, and a press in
  // another grid's box, which is not this one's.
  const grid = (h) => ({ cards: cardsOf(h, "engine").map(([key, state]) => [key, state]), hidden: hiddenOf(h),
    pills: [...h.matchAll(/data-fit-filter="([a-z]+)" aria-pressed="(true|false)" data-t="fit-grid-filter" data-t-id="[a-z]+">([^<]*) <i>(\d+)<\/i></g)].map((m) => [m[1], m[2] === "true", m[3], Number(m[4])]),
    empty: (h.match(/data-t="fit-grid-empty" data-t-state="([a-z]+)"( data-fit-none)?( hidden)?/) || []).slice(1).map((one) => one || "") });
  const inGrid = (data, at, id = "build") => element(data, { "[data-fit-grid]": { dataset: { fitGrid: id } }, [at]: "self" });
  const seen = { first: grid(html) };
  A.log.length = 0;
  A.click(inGrid({ fitFilter: "host" }, "[data-fit-filter]"));
  seen.host = { ...grid(A.draw()), log: A.log.splice(0) };
  A.click(inGrid({ fitFilter: "fit" }, "[data-fit-filter]"));
  seen.fit = { ...grid(A.draw()), log: A.log.splice(0) };
  A.click(inGrid({}, "[data-fit-reset]"));
  seen.reset = { ...grid(A.draw()), log: A.log.splice(0), filter: A.b.ids.grid.filter };
  A.b.ids.grid.search("strata");
  seen.typed = grid(A.draw());
  A.b.ids.grid.reset();
  A.click(inGrid({ fitFilter: "fit" }, "[data-fit-filter]", "c22011"));
  seen.other = { filter: A.b.ids.grid.filter, log: A.log.splice(0) };
  out.grid = seen;
  const all = A.draw();
  out.fresh = { steps: steps(html), stage: stageOf(html), engines: cardsOf(all, "engine"), tiles: tilesOf(all), facts: factsOf(all), quantCards: cardsOf(html, "quant").length, paramCards: cardsOf(html, "params").length,
                state: (html.match(/data-t="machine-build" data-t-id="[^"]*" data-t-state="([a-z]+)"/) || [])[1], next: nexts(html), shut: shut(html), cargo: cargo(html) !== "",
                path: /<nav class="launch-path" aria-label="The launch path" data-t="machine-build-path"/.test(html), workspace: /data-launch-workspace/.test(html),
                parts: partsSame, wizard: /data-machine-model-new/.test(A.draw(LINE, { fresh: '<button data-machine-model-new="">x</button>' })) };
  await A.b.readOnce();
  await A.b.readOnce();
  out.readOnce = { asked: A.at.asked, read: A.b.read, redraws: A.log.filter((l) => l[0] === "redraw").length };
}
// #651 step 5.4d: the aliases the card «По умолчанию» names what the caravan sets by are asked beside the sets, once a page, and the page is
// drawn once both have answered; an alias read that fails leaves the sets read (the card says the aliases are not read); a page come back
// from the cache asks them afresh, as it asks the sets.
{
  const Z = page();
  const seen = [];
  let answer = null;
  const gate = new Promise((resolve) => { answer = resolve; });
  Z.b.aliases = async (fresh) => { seen.push(["aliases", fresh]); await gate; Z.log.push(["aliases answered"]); };
  const reading = Z.b.readOnce();
  await new Promise((resolve) => setImmediate(resolve));
  const early = Z.log.map((l) => l[0]);
  answer();
  await reading;
  await Z.b.readOnce();
  const once = { seen, early, order: Z.log.map((l) => l[0]), read: Z.b.read };
  const F = page();
  F.b.aliases = async () => { throw new Error("no aliases"); };
  await F.b.readOnce();
  const failed = { read: F.b.read, redraws: F.log.filter((l) => l[0] === "redraw").length };
  const R = page();
  const fresh = [];
  R.b.aliases = async (one) => { fresh.push(one); };
  await R.b.readOnce();
  await R.b.readOnce(true);
  out.readAliases = { once, failed, fresh };
}
// The nodes pressed: the quants before an engine, the settings before an engine, the model, the place, the power; the talk is none (issue #676).
{
  const S = page();
  S.draw();
  S.log.length = 0;
  S.click(S.step("quant"));
  let html = S.draw();
  out.quantStep = { stage: stageOf(html), quants: cardsOf(html, "quant").map((card) => card[0]), bars: barsOf(html), engines: cardsOf(html, "engine").length, log: S.log.splice(0) };
  // Issue #168: на полке и в наведении колонки размера кэш назван моделью, которую держит, — а не размеченным именем папки и не «snapshots».
  const T = page();
  const tr = { name: "translate", builds: [{ file: "translate/models--facebook--nllb-200-distilled-600M", gb: 2.4, parts: 1, found: 1 }],
               files: ["translate/models--facebook--nllb-200-distilled-600M"], sizes: [2.4], launches: [] };
  T.draw(tr);
  T.b.step = "quant";
  const trHtml = T.draw(tr);
  out.translateBuild = { card: (cardsOf(trHtml, "quant")[0] || []).slice(0, 2), bars: barsOf(trHtml), name: T.b.quants()[0].name, title: MachineModels.sizesTitle(tr) };
  out.sameStep = { pressed: S.b.show("quant"), log: S.log.splice(0) };
  S.click(S.step("params"));
  html = S.draw();
  out.paramsStep = { stage: stageOf(html), words: words(html, "params"), cards: cardsOf(html, "params").length };
  S.log.length = 0;
  S.click(S.step("engine"));
  out.stepShows = { step: S.b.step, picked: { ...S.b.picked }, log: S.log.splice(0) };
  out.otherNodes = ["model", "place", "power"].map((node) => { S.click(S.step(node)); return [node, S.b.step, stageOf(S.draw())]; });
  out.unknownStep = [S.b.show("nope"), S.b.show("talk"), S.b.step];
}
// Issue #217: the UD- variant and the plain scheme are two builds of one model — two bars, named apart. The library holds both
// folders (`…/unsloth/Q4_K_XL` and `…/unsloth/UD-Q4_K_XL`); the owner: «Хочу видеть их отдельными». The bar's name is the quant
// folder's own (LibraryPath.quant), and the size hover names each build by its folders — neither reads one label for the two.
{
  const U = page();
  const plain = "Qwen3.8-Flash-Next-GGUF/unsloth/Q4_K_XL/Qwen3.8-Flash-Next-Q4_K_XL-00001-of-00004.gguf";
  const ud = "Qwen3.8-Flash-Next-GGUF/unsloth/UD-Q4_K_XL/Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf";
  const pair = lineOf("Qwen3.8-Flash-Next-GGUF", [{ path: plain, sizeGb: 20, parts: 4, partsFound: 4 }, { path: ud, sizeGb: 21, parts: 4, partsFound: 4 }]);
  U.draw(pair);
  U.b.step = "quant";
  const html = U.draw(pair);
  out.udPair = { cards: cardsOf(html, "quant").map((c) => [c[0], c[1]]), names: U.b.quants().map((c) => c.name),
                 bars: barsOf(html),
                 title: MachineModels.sizesTitle(pair) };
}
// The main way: an engine ID, the stage on to the quants, no file refused, the quant — whole, the stage on to the settings; a set; another
// engine ID.
{
  const C = page();
  await C.b.readOnce();
  C.draw();
  C.log.length = 0;
  C.click(C.card("engine", "E1"));
  let html = C.draw();
  out.engine = { picked: { ...C.b.picked }, launch: C.b.launch(), server: C.b.server(), step: C.b.step, log: C.log.splice(0), stage: stageOf(html), quants: cardsOf(html, "quant"),
                 steps: steps(html), next: nexts(html) };
  // Issue #720: no file is refused for an engine ID — PQ2_0 is taken under llama.cpp and the launch is whole with it; the engine reads the
  // file at its start, and its log and the loads that failed (#155) say what it says.
  out.dimPress = [C.b.press("quant", PQ), C.b.picked.quant, C.b.state()];
  // Issue #168, as #720 leaves it: a file taken while no engine ID stood there keeps its place, and an engine ID put beside it makes the
  // launch whole.
  C.b.unpick("engine");
  C.draw();
  C.log.length = 0;
  C.b.press("engine", "E1");
  html = C.draw();
  out.engineAfterQuant = { picked: { ...C.b.picked }, state: C.b.state(), launch: C.b.launch(), server: C.b.server(), log: C.log.splice(0),
                           phase: (html.match(/data-t="machine-build-phase" data-t-state="([a-z]+)"/) || [])[1],
                           says: unescape((html.match(/launch-path-says" title="[^"]*">([^<]*)/)||[])[1] || ""),
                           lock: (html.match(/data-t="launch-safety-toggle" data-t-id="new:fix" data-t-state="([a-z]+)"/) || [])[1] || null };
  C.b.unpick("quant");
  C.click(C.step("engine"));
  html = C.draw();
  out.engineAgain = { unwanted: cardsOf(html, "engine").find(([key]) => key === "E4"), llama: cardsOf(html, "engine").find(([key]) => key === "E1")?.[1],
                      pressed: [...html.matchAll(/data-build-card="engine" data-build-key="([^"]*)"[^>]* aria-pressed="true"/g)].map((m) => m[1]),
                      facts: factsOf(html), tile: tilesOf(html).find(([engine]) => engine === "strata"),
                      press: (html.match(/<button type="button" class="stage-link" data-build-empty="engine" data-machine-own title="Clear the pick" data-t="machine-build-empty" data-t-id="engine">([\s\S]*?)<\/button>/) || [])[1] ?? null };
  // Issue #132: what the press over a step's cards says in each language, beside the two things its old words were taken for — the «4 · Place»
  // node of the path and the disk clean-up's «Free up space…».
  out.pressWords = {};
  for (const code of ["en", "zh", "es", "de", "ru", "ar"]) {
    const words = (await import(`../static/js/i18n/${code}.js`)).default;
    out.pressWords[code] = { press: words.machineBuildEmptyIt, place: words.pathNodePlace, cleanUp: words.sysFreeOpen };
  }
  C.log.length = 0;
  C.click(C.card("quant", Q4));
  const choice = '<div class="machine-pick" data-machine-panel="new" data-machine-own data-t="machine-pick" data-t-id="new"></div>';
  const editableHtml = C.draw(LINE, { choice, on: true });
  out.unfixed = { server: C.b.server(), movable: editableHtml.includes('data-machine-pick="new"'), stage: stageOf(editableHtml) };
  // Issue #88: an engine and a quant stand there, the settings are what is still to choose; all three chosen, no step is framed.
  out.nextAfterQuant = nexts(editableHtml);
  { const all = C.b.picked; out.upcomingAll = (() => { const kept = { ...all }; Object.assign(C.b.picked, { params: "x" }); const said = C.b.upcoming(); Object.assign(C.b.picked, kept); return said; })(); }
  C.log.length = 0; C.b.fix();
  html = C.draw(LINE, { choice, on: true });
  if (C.b.drawn.inspection || C.b.trainLaunch()?.file !== C.b.launch().file) throw Error("fixed model missing from draft train");
  out.whole = { step: C.b.step, log: C.log.splice(0), launch: C.b.launch(), server: C.b.server(), key: B.MachineBuild.KEY,
                owns: [C.b.owns("new"), C.b.owns("c22011"), C.b.owns(""), C.b.owns("22077")], stage: stageOf(html), cargo: cargo(html),
                grip: html.includes('<span class="launch-cargo-grip" aria-hidden="true">⟦grip⟧</span>'),
                facts: (html.match(/<span class="launch-cargo-words"><strong>([^<]*)<\/strong><span>([\s\S]*?)<\/span><\/span><\/button>/) || []).slice(1).map(unescape),
                // No number of a port anywhere on the block: the launch has none, and the cells of its settings none either.
                ports: html.match(/:\d{4,5}\b|\b22\d{3}\b/g) || [],
                cellSetName: (editableHtml.match(/data-build-key="cell:c22011"[\s\S]*?<strong[^>]*><span>([^<]*)<\/span><\/strong>/) || [])[1] || null,
                choiceAfter: html.indexOf(choice) > html.indexOf('data-t="machine-build-cargo"'), state: /data-t-state="whole"/.test(html), fixedClass: /class="machine-build is-path is-fixed"/.test(html),
                steps: steps(html), next: nexts(html), placeNone: (html.match(/data-t="machine-build-place" data-t-state="([a-z]+)"/) || [])[1] };
  out.sets = { cards: cardsOf(editableHtml, "params"), words: words(editableHtml, "params") };
  C.b.fix();
  if (C.b.trainLaunch()) throw Error("unlocked train");
  C.click(C.step("params"));
  C.log.length = 0;
  C.click(C.card("params", "cell:c22011"));
  out.cellSet = { fields: C.b.launch().fields, step: C.b.step, log: C.log.splice(0) };
  C.click(C.card("params", "set:cool"));
  out.savedSet = { fields: C.b.launch().fields, values: C.b.launch().values, skipped: C.b.application().skipped.map((row) => [row.id, row.why]) };
  C.log.length = 0;
  C.click(C.step("engine"));
  out.stepKeeps = { picked: { ...C.b.picked }, step: C.b.step, log: C.log.splice(0) };
  C.click(C.step("params"));
  C.log.length = 0;
  C.click(C.x("params"));
  out.emptyParams = { picked: { ...C.b.picked }, server: C.b.server(), step: C.b.step, log: C.log.splice(0) };
  C.click(C.step("engine"));
  C.b.engineBlock("Zeta-GGUF", "strata", false);
  C.log.length = 0;
  C.click(C.card("engine", "E4"));
  html = C.draw();
  out.otherEngine = { picked: { ...C.b.picked }, server: C.b.server(), step: C.b.step, log: C.log.splice(0) };
}
// Issue #171: the choice of the launch on the rack. `fix` takes it under the builder's key; whoever stops the launch being a fixed assembly
// gives it back — the press that takes the lock off, and the drawing that leaves the block with nothing picked (the model let go, another one
// come in: `follow`). Kept, a page with no model picked still held a cell chosen — nothing shows it today, and the next rule that reads the
// choice would draw a choice nobody made.
{
  const C = page();
  await C.whole();
  C.log.length = 0; C.b.fix(); const fixed = C.log.splice(0);
  C.log.length = 0; C.b.fix(); const letGo = C.log.splice(0);
  C.b.fix(); C.log.length = 0; C.draw(null); const noModel = C.log.splice(0);
  C.draw(); C.b.fix(); C.log.length = 0; C.b.follow({ name: "Gemma-GGUF" }, "box"); const otherModel = C.log.splice(0);
  out.draftChoice = { fixed, letGo, noModel, otherModel };
}
// The maker's set: offered first for an engine that writes sampling flags, its numbers the config's words; none for another engine, none
// for a model the table does not name. The settings' stage is shown by its step, as the operator would press it.
{
  // llama.cpp's E1 starts from its values here: the maker's numbers go on as values (#651 step 5.4c).
  PAGE_ALIASES.PAGE.data = ON_VALUES;
  const M = page({ ask: async () => ({ ...answer, makerNow: { "Zeta-GGUF": { temperature: 1.0, "top-k": 64 }, "Other-GGUF": { "top-p": 0.9 } } }) });
  const llama = { rows: ROWS.map((r) => (r.id === "llama-server" ? { ...r, llamaConfig: true } : r)), gate };
  const drawn = (line = LINE) => M.draw(line, { runners: llama });
  const paramsStage = (line = LINE) => { drawn(line); M.click(M.step("params")); return drawn(line); };
  await M.b.readOnce();
  drawn();
  M.click(M.card("engine", "E1"));
  let html = paramsStage();
  const offered = cardsOf(html, "params").map(([key]) => key);
  const words = M.b.params().find((card) => card.key === "maker").values;
  M.click(M.card("quant", Q4));
  drawn();
  M.click(M.card("params", "maker"));
  drawn();
  out.maker = { offered, words, picked: M.b.picked.params, fields: M.b.launch()?.fields, values: M.b.launch()?.values, mark: M.b.launch()?.set };
  // Another model picked empties the steps (follow): its engine is picked again, and its settings read.
  const other = { ...LINE, name: "Nameless-GGUF" };
  drawn(other);
  M.click(M.card("engine", "E1"));
  out.makerOtherModel = cardsOf(paramsStage(other), "params").map(([key]) => key);
  const plain = page({ ask: async () => ({ ...answer, makerNow: { "Zeta-GGUF": { temperature: 1.0 } } }) });
  await plain.b.readOnce();
  plain.draw();
  plain.click(plain.card("engine", "E1"));
  plain.draw();
  plain.click(plain.step("params"));
  out.makerNoFlags = cardsOf(plain.draw(), "params").map(([key]) => key);
  PAGE_ALIASES.PAGE.data = ON_FIELDS;
}
// Issue #122: a set taken from an assembly is that assembly's settings, whole. On an engine of llama.cpp's config nothing stands under it —
// a switch it leaves to the engine stays empty, a field it does not keep is not the caravan's — and its card says what it carries past
// the values it names. A set of values alone stands over the caravan's defaults, and its card says so; the caravan's own card is them.
{
  const SET = { ...LINE, launches: [{ cellId: "c22007", port: null, slotConfig: { RUNNER: "llama-server", MODEL_FILE: Q4, MODEL_NAME: "zeta", MAIN_GPU: "0",
    CTX_SIZE: "5000", PARALLEL: "3", TEMPERATURE: "1.0", TOP_K: "040", CACHE_PROMPT: "", ENABLE_THINKING: "", MMAP: "", ENABLE_WEBUI: "0" } }] };
  const llama = { rows: ROWS.map((r) => (r.id === "llama-server" ? { ...r, llamaConfig: true } : r)), gate };
  const W = page();
  const drawn = () => W.draw(SET, { runners: llama });
  await W.b.readOnce();
  drawn(); W.click(W.card("engine", "E1")); drawn(); W.click(W.card("quant", Q4)); drawn(); W.click(W.step("params"));
  const hovers = Object.fromEntries(cardsOf(drawn(), "params").map(([key, , title]) => [key, unescape(title)]));
  W.click(W.card("params", "cell:c22007"));
  const own = W.b.launch();
  W.click(W.card("params", "set:cool"));
  const portable = W.b.launch();
  const portableSkipped = W.b.application().skipped.map((row) => [row.id, row.why]);
  // A draft made of the assembly's set by an edit keeps its fields whole; one made of a set of values alone does not.
  W.click(W.card("params", "cell:c22007"));
  W.b.edit("temperature", 0.7);
  const draft = W.b.launch();
  const draftSkipped = W.b.application().skipped.map((row) => [row.id, row.why]);
  // Issue #128: an edit to the value the assembly has already ("1.0" is 1) is no change, and leaves the word as the assembly wrote it.
  W.b.edit("temperature", 1);
  const same = W.b.launch();
  out.exactSet = { own: { exact: own.exact, fields: own.fields }, draft: { exact: draft.exact, temperature: draft.fields.TEMPERATURE, topK: draft.fields.TOP_K,
                   cache: draft.fields.CACHE_PROMPT, metrics: draft.fields.ENABLE_METRICS ?? null, values: draft.values, skipped: draftSkipped }, same: same.fields.TEMPERATURE,
                   portable: { exact: portable.exact, metrics: portable.fields.ENABLE_METRICS, thinking: portable.fields.ENABLE_THINKING, cache: portable.fields.CACHE_PROMPT,
                               parallel: portable.fields.PARALLEL, temperature: portable.fields.TEMPERATURE ?? null, topK: portable.fields.TOP_K ?? null,
                               values: portable.values, skipped: portableSkipped },
                   hovers };
}
// Issue #205: the launch carries the mark of the set it was taken from — the saved set card standing in the settings step, by its id and
// the name the controller keeps now. The caravan's defaults, a cell's snapshot and a draft (even one made of a set) are no saved set and
// carry none; a locked assembly keeps the mark of its locking; a rename is survived (the live name rides the id); a set the page no longer
// holds names nothing.
{
  const K = page();
  await K.whole();
  K.click(K.card("params", "set:cool"));
  const fromSet = K.b.launch().set;
  K.click(K.card("params", "defaults"));
  const fromDefaults = K.b.launch().set;
  K.click(K.card("params", "cell:c22011"));
  const fromCell = K.b.launch().set;
  K.click(K.card("params", "set:cool"));
  K.b.edit("temperature", 0.9);
  const fromDraft = K.b.launch().set;
  K.click(K.card("params", "set:cool"));
  K.b.fix();
  const locked = K.b.launch().set;
  K.b.sets = K.b.sets.map((set) => (set.id === "cool" ? { ...set, name: "Renamed" } : set));
  const renamed = K.b.setMark();
  K.b.sets = K.b.sets.filter((set) => set.id !== "cool");
  const deleted = K.b.setMark();
  out.setMark = { fromSet, fromDefaults, fromCell, fromDraft, locked, renamed, deleted };
  // The maker's own saved set is a set too; the maker's numbers with no saved set behind them are not.
  const MK = page({ ask: async () => ({ ...answer, sets: [...answer.sets, { id: "mk", name: "", source: "maker", model: "Zeta-GGUF", values: { temperature: 0.3 }, edited: true, seed: {} }] }) });
  await MK.whole();
  MK.click(MK.card("params", "maker"));
  out.setMarkMaker = MK.b.launch().set;
}
// A plan laid for the launch goes when the launch changes; one for another cell stays.
{
  const D = page();
  await D.whole();
  D.plan.set("new", { how: "plan", fields: { DEVICE: "CUDA1" } });
  D.click(D.card("params", "set:cool"));
  out.planGoes = { on: D.plan.on, params: D.b.picked.params };
  // Issue #88: all three chosen and drawn, no step is framed — the stage stays on the settings, but nothing is left to choose.
  const assembled = D.draw();
  out.nextAllDrawn = nexts(assembled);
  // Issue #133: what waits then is the lock, which the line asks to turn — marked so that the path brings it into sight.
  out.waitsAssembled = waitsOf(assembled);
  D.plan.set("c22011", { how: "plan", fields: { DEVICE: "CUDA1" } });
  D.click(D.card("params", "cell:c22011"));
  out.otherPlanStays = { on: D.plan.on, cellId: D.plan.cellId, params: D.b.picked.params };
}
// Locked and laid: the place is framed as the next step until a plan lays it; laid where it fits, the place is done; where it does not, bad.
{
  const L = page();
  await L.whole();
  L.b.panel.deps.admin = () => true;
  L.b.fix();
  const place = { verdict: "spill", cards: [{ index: "1", gb: 31 }], ramGb: 41, needGb: 72 };
  const locked = L.draw(LINE, { place, where: "GPU 1 · RAM", gb: (v) => v.toFixed(1) });
  L.plan.set("new", { how: "plan", fields: { DEVICE: "CUDA1" } });
  const ready = L.draw(LINE, { place, where: "GPU 1 · RAM", canStart: true, gb: (v) => v.toFixed(1) });
  const small = L.draw(LINE, { place: { verdict: "none", cards: [], ramGb: 0, needGb: 72 }, where: "GPU 0", canStart: false, gb: (v) => v.toFixed(1) });
  const at = (html) => ({ place: steps(html).find(([kind]) => kind === "place"), next: nexts(html), phase: (html.match(/data-t="machine-build-phase" data-t-state="([a-z]+)"/) || [])[1],
                          power: (html.match(/data-t-id="new:power" data-t-state="([a-z]+)"/) || [])[1], estimate: (html.match(/data-t="machine-build-estimate" data-t-state="([a-z]+)"><b>Estimate<\/b> <span>([^<]*)</) || []).slice(1),
                          hint: (html.match(/data-t="machine-build-place-hint" data-t-id="([a-zA-Z]+)"/) || [])[1] ?? null, waits: waitsOf(html) });
  out.laid = { locked: at(locked), ready: at(ready), small: at(small) };
  L.plan.clear();
  L.b.fix();
  out.laid.released = at(L.draw(LINE, { gb: (v) => v.toFixed(1) }));
}
// While the launch's start is being made, nothing changes: neither another card, pressed or carried onto the path, nor «✕ Clear the pick».
{
  const E = page();
  await E.whole(); E.b.fix(); E.log.length = 0;
  E.plan.set("new", { how: "plan", fields: { DEVICE: "CUDA1" } });
  E.plan.begin(null);
  E.click(E.card("quant", Q8));
  E.click(E.card("quant", Q4));
  E.click(E.x("engine"));
  E.at.under = E.rail;
  E.fire("pointerdown", { button: 0, pointerType: "mouse", clientX: 100, clientY: 100, target: E.card("quant", Q8) });
  E.fire("pointermove", { buttons: 1, clientX: 100, clientY: 180, preventDefault() {} });
  E.fire("pointerup", { clientX: 100, clientY: 180 });
  out.busy = { quant: E.b.picked.quant, engine: E.b.picked.engine, whole: !!E.b.server(), on: E.plan.on, busy: E.plan.busy, log: E.log.splice(0),
               emptyShown: /data-build-empty/.test(E.draw()) };
  // The press that empties a step is offered only while the assembly may be changed (`editable`): a start being made, nothing is offered,
  // whatever else stands; the start ended, it is offered again.
  const E2 = page();
  await E2.whole();
  E2.plan.set("new", { how: "plan", fields: {} });
  E2.plan.begin(null);
  E2.b.show("engine");
  const during = /data-build-empty="engine"/.test(E2.draw());
  E2.plan.end();
  out.busyEmpty = { during, after: /data-build-empty="engine"/.test(E2.draw()) };
}
// A card pressed again empties its step, and so does «✕ Clear the pick»; a node pressed while the launch is being built shows it and empties nothing.
{
  const F = page();
  await F.whole();
  F.click(F.card("quant", Q4));
  const html = F.draw();
  out.emptied = { picked: { ...F.b.picked }, owns: F.b.owns("new"), step: F.b.step, launch: F.b.launch(), server: F.b.server(), movable: /data-machine-pick=/.test(html), log: F.log.splice(0) };
  F.click(F.step("engine"));
  out.nodeKeeps = { picked: { ...F.b.picked }, step: F.b.step, log: F.log.splice(0) };
  F.click(F.x("engine"));
  out.xEmpties = { picked: { ...F.b.picked }, step: F.b.step, log: F.log.splice(0) };
}
// Carried: past the slop a mouse takes the card — its copy under the pointer, the path lit — and over the path it is put; the click that
// ends it is no press. Let go off the path, nothing. A dim card is not taken. A finger is the stage's own scroll.
{
  const G = page();
  await G.b.readOnce();
  G.draw();
  G.log.length = 0;
  const llama = G.card("engine", "E1");
  G.fire("pointerdown", { button: 0, pointerType: "mouse", clientX: 100, clientY: 100, target: llama });
  G.fire("pointermove", { buttons: 1, clientX: 102, clientY: 101 });
  out.carrySlop = { carrying: G.panel.classes.has("is-carrying"), ghosts: G.ghosts.length, busy: G.b.busy };
  G.at.under = G.rail;
  // Towards the path at the stage's left.
  G.fire("pointermove", { buttons: 1, clientX: 108, clientY: 30, preventDefault() {} });
  const ghost = G.ghosts[0] || null;
  out.carryOver = { carrying: G.panel.classes.has("is-carrying"), kind: G.panel.dataset.carrying, rail: [...G.rail.classes], lifted: [...llama.classes], busy: G.b.busy,
                    ghost: ghost && { cls: [...ghost.classes], t: ghost.attrs["data-t"] ?? null, hidden: ghost.attrs["aria-hidden"], at: ghost.style.transform, width: ghost.style.width } };
  G.fire("pointerup", { clientX: 108, clientY: 30 });
  G.click(llama);
  out.carried = { picked: G.b.picked.engine, step: G.b.step, carrying: G.panel.classes.has("is-carrying"), kind: G.panel.dataset.carrying ?? null, rail: [...G.rail.classes],
                  lifted: [...llama.classes], ghostGone: !!ghost?.removed, busy: G.b.busy, log: G.log.splice(0) };
  await pause(5);
  // The card that stands in its place, carried onto the path again: nothing changes, and the plan of the launch is not dropped for it.
  G.at.under = G.rail;
  G.fire("pointerdown", { button: 0, pointerType: "mouse", clientX: 100, clientY: 100, target: llama });
  G.fire("pointermove", { buttons: 1, clientX: 100, clientY: 180, preventDefault() {} });
  G.fire("pointerup", { clientX: 100, clientY: 180 });
  out.sameAgain = { picked: G.b.picked.engine, log: G.log.splice(0) };
  await pause(5);
  G.draw();
  G.at.under = null;
  G.fire("pointerdown", { button: 0, pointerType: "mouse", clientX: 100, clientY: 100, target: G.card("quant", Q8) });
  G.fire("pointermove", { buttons: 1, clientX: 110, clientY: 300, preventDefault() {} });
  G.fire("pointerup", { clientX: 110, clientY: 300 });
  out.offPath = { quant: G.b.picked.quant, log: G.log.splice(0) };
  await pause(5);
  // The quant step asked the hub for the model's files (issue #749), and its answer drew the page again: no doing of a carry's.
  G.log.length = 0;
  // A dim card — Basalt's engine ID, whose engine this page's registry does not know (issue #720: no file is dim for its name any more).
  G.fire("pointerdown", { button: 0, pointerType: "mouse", clientX: 100, clientY: 100, target: G.card("engine", "E3", { dim: true }) });
  G.at.under = G.rail;
  G.fire("pointermove", { buttons: 1, clientX: 100, clientY: 200, preventDefault() {} });
  G.fire("pointerup", { clientX: 100, clientY: 200 });
  out.dimCarry = { engine: G.b.picked.engine, quant: G.b.picked.quant, carrying: G.panel.classes.has("is-carrying"), ghosts: G.ghosts.length, log: G.log.splice(0) };
  // Sideways a mouse carries too: the shelf it once dragged along is a grid now, and a move in any way is the card's.
  const q4 = G.card("quant", Q4);
  G.at.under = null;
  G.fire("pointerdown", { button: 0, pointerType: "mouse", clientX: 300, clientY: 100, target: q4 });
  G.fire("pointermove", { buttons: 1, clientX: 240, clientY: 104, preventDefault() {} });
  out.sideways = { busy: G.b.busy, carrying: G.panel.classes.has("is-carrying"), ghosts: G.ghosts.length };
  G.fire("pointerup", { clientX: 240, clientY: 104 });
  G.click(q4);
  out.sidewaysEnd = { quant: G.b.picked.quant, busy: G.b.busy, log: G.log.splice(0) };
  await pause(5);
  // A finger that swipes is the stage's own scroll: the builder lets go, and the press after it is a press.
  G.fire("pointerdown", { button: 0, pointerType: "touch", clientX: 300, clientY: 100, target: q4 });
  G.fire("pointermove", { buttons: 1, clientX: 300, clientY: 40, preventDefault() {} });
  out.fingerSwipe = { carry: G.b.carry, busy: G.b.busy, ghosts: G.ghosts.length };
  G.click(q4);
  out.fingerPress = { quant: G.b.picked.quant, step: G.b.step };
}
// A carry the browser takes over (pointercancel) leaves nothing behind, and the next press is a press.
{
  const K = page();
  K.draw();
  const llama = K.card("engine", "E1");
  K.at.under = K.rail;
  K.fire("pointerdown", { button: 0, pointerType: "mouse", clientX: 100, clientY: 100, target: llama });
  K.fire("pointermove", { buttons: 1, clientX: 101, clientY: 160, preventDefault() {} });
  const during = { carrying: K.panel.classes.has("is-carrying"), ghosts: K.ghosts.length };
  K.fire("pointercancel", {});
  K.click(K.step("quant"));
  out.cancelled = { during, carrying: K.panel.classes.has("is-carrying"), rail: [...K.rail.classes], lifted: [...llama.classes], ghostGone: !!K.ghosts[0]?.removed,
                    carry: K.b.carry, step: K.b.step, picked: K.b.picked.engine };
}
// The stage: another node starts at its top, the same one stays where it was scrolled. The ⤢ that made the block taller is gone (issue #497,
// the owner, 2026-12-05): since #492 the block stands at the window's bottom, and its press made it no taller — nothing draws it, and a press
// where it stood does nothing.
{
  const W = page();
  W.draw();
  W.stage.scrollTop = 120;
  W.draw();
  const same = W.stage.scrollTop;
  W.click(W.step("quant"));
  W.draw();
  out.scroll = { same, other: W.stage.scrollTop };
  // The settings of a saved assembly scroll in their own list, over the launch command and the bar of what is not applied (issues #652, #752): the list
  // is what is kept and what starts at its top.
  const list = { scrollTop: 90 }, room = { scrollHeight: 0, clientHeight: 0, querySelector: (sel) => (sel === "[data-setting-list]" ? list : null) };
  W.stage.querySelector = (sel) => (sel === "[data-setting-room]" ? room : null);
  W.draw();
  out.scroll.list = [list.scrollTop];
  W.click(W.step("engine"));
  W.draw();
  out.scroll.list.push(list.scrollTop);
  // So does the list under the facts of its Power step (issue #676): what scrolls there is no stage either.
  const under = { scrollTop: 70 };
  W.stage.querySelector = (sel) => (sel === "[data-stage-list]" ? under : null);
  W.draw();
  out.scroll.power = [under.scrollTop];
  W.click(W.step("quant"));
  W.draw();
  out.scroll.power.push(under.scrollTop);
  delete W.stage.querySelector;
  W.log.length = 0;
  const before = W.draw();
  W.click(element({}, { "[data-build-wide]": "self" }));
  const after = W.draw();
  out.wide = { log: W.log.splice(0), drawn: [before, after].map((html) => ["is-wide", "data-build-wide", "machine-build-wide", "⟦expand⟧"].filter((mark) => html.includes(mark))),
               same: before === after, widen: "widen" in W.b };
  out.mounted = new B.MachineBuild().mounted({ querySelector: () => null }) ?? null;
}
// The settings of a saved assembly on the stage (issue #752), on a small page. The board's drawing is laid over them: the field under the hand is the very same
// field after it. The block written whole — the assembly started — gives their list its scroll back, once its second half, the one editor of the page, is put
// back into it by what binds the part (#750): before that the list is shorter than the place it stood at.
{
  const { Page } = await import("./_js_dom.mjs");
  const LIST = "[data-setting-list]", BOX = "#bv-u-1", PATH = '<nav data-t="machine-build-path" data-t-id="c1"><div data-build-nodes></div></nav>';
  const rows = (word) => `<section class="settings-room" data-setting-room data-cell-settings-view="c1"><div class="setting-list" data-setting-list><div data-setting-row="u-1"><span class="sf-box">`
    + `<input id="bv-u-1" data-cell-settings-value="u-1" value="${word}"></span></div></div></section><div class="cw-foot"></div>`;
  const block = (state, node, inside, path = PATH) => {
    const stage = `<div class="launch-stage" data-build-stage data-t="machine-build-stage" data-t-id="${node}">${inside}</div>`;
    return { html: `<section data-t="machine-build" data-t-id="c1" data-t-state="${state}">${path}${stage}</section>`, parts: { shell: state, path, stage } };
  };
  /** The page drawn as `first`, a hand on it, and the board's drawing `next`: what is the same element after it, where the keyboard and the scroll are. */
  const drawn = (first, next, hand = () => {}, what = LIST) => {
    const doc = new Page(first.html), build = { rendered: first.html, parts: first.parts, mounted() {}, reveal() {} }, seen = { bound: 0 };
    doc.placed = () => ({});
    const list = () => doc.querySelector(what), short = (el) => { if (el) el.scrollHeight = 300; };
    short(doc.querySelector("[data-setting-room]"));
    const models = Object.assign(Object.create(MachineModels.prototype), { build, map: {}, buildRailHtml() { build.parts = next.parts; return (build.rendered = next.html); } });
    hand(doc);
    const was = { stage: doc.querySelector("[data-build-stage]"), box: doc.querySelector(BOX) }, top = list()?.scrollTop ?? 0;
    models.patchBuild(doc.body, () => {
      seen.bound += 1;
      short(doc.querySelector("[data-setting-room]"));
      seen.before = list()?.scrollTop ?? null;
    });
    return { stage: doc.querySelector("[data-build-stage]") === was.stage, box: !!was.box && doc.querySelector(BOX) === was.box, keyboard: doc.activeElement === was.box && !!was.box, value: doc.querySelector(BOX)?.value ?? null,
             scroll: [top, list()?.scrollTop ?? null], ...seen };
  };
  const at = (doc) => { doc.hit(LIST).scrollTop = 41; };
  const typing = (doc) => { at(doc); const box = doc.hit(BOX); box.focus(); box.value = "8192"; box.setSelectionRange(2, 2); };
  out.settingsLaid = drawn(block("stopped", "params", rows("4096")), block("stopped", "params", rows("8192")), typing);
  out.settingsSaid = drawn(block("stopped", "params", rows("4096")), block("stopped", "params", rows("16384")), at);
  out.settingsWhole = drawn(block("stopped", "params", rows("4096")), block("starting", "params", rows("4096")), at);
  out.settingsLeft = drawn(block("stopped", "params", rows("4096")), block("stopped", "engine", "<p>engines</p>"), at);
  // The Power step's list (issue #676) holds a conversation or a log: a word of it drawn anew leaves the person where they read, and another step is read from its top.
  const said = (word) => `<div class="stage-facts"></div><div class="launch-stage-list" data-stage-list><p>${word}</p></div>`, LOG = "[data-stage-list]";
  const reading = (doc) => { doc.hit(LOG).scrollTop = 52; };
  out.powerSaid = drawn(block("running", "power", said("one line")), block("running", "power", said("two lines")), reading, LOG).scroll;
  // What the hand holds stays, whichever part is written (issue #764): the «⋯» of the build stands open with the keyboard on it, and so does a request a person unfolded.
  const tools = (words) => `<nav data-t="machine-build-path" data-t-id="c1"><b>${words}</b><div data-build-nodes></div><button data-cell-window-more="c1" data-t="cell-details-more" data-t-id="c1" aria-haspopup="menu" aria-expanded="false"></button>`
    + '<div class="cwh-menu" role="menu" hidden></div></nav>', asked = (word) => `<b>${word}</b>${["r1", "r2"].map((id) => `<details data-reasoning-request="${id}"></details>`).join("")}`;
  const kept = (first, next) => {
    let page;
    drawn(first, next, (doc) => {
      page = doc;
      const more = doc.hit("[data-cell-window-more]");
      more.nextElementSibling.hidden = false; more.setAttribute("aria-expanded", "true"); more.focus();
      doc.hit('[data-reasoning-request="r1"]').setAttribute("open", "");
    });
    const more = page.hit("[data-cell-window-more]");
    return { keyboard: page.activeElement.dataset.t ?? null, list: [more.nextElementSibling.hidden, more.getAttribute("aria-expanded")], rows: page.querySelectorAll("details[open]").map((row) => row.dataset.reasoningRequest) };
  };
  const was = block("running", "power", asked("one"), tools("one"));
  out.patchHeld = { path: kept(was, block("running", "power", asked("one"), tools("two"))), stage: kept(was, block("running", "power", asked("two"), tools("one"))), whole: kept(was, block("failed", "power", asked("two"), tools("two"))),
                    laid: kept(block("running", "params", rows("4096") + asked("one"), tools("one")), block("running", "params", rows("8192") + asked("two"), tools("two"))) };
  out.powerLeft = drawn(block("running", "power", said("one line")), block("running", "talk", said("another step")), reading, LOG).scroll;
}
// A previous run is a forecast, not a veto (#712, #772). Read the plan button and Power from the same drawing.
{
  const { MachineMap, CellFit } = await import("../static/js/machine-head.js");
  const { PeakMark } = await import("../static/js/peak-mark.js");
  const server = { cellId: "c1", phase: "stopped", slotConfig: { RUNNER: "my-engine", MODEL_FILE: "m.gguf" } };
  const node = { id: "box", servers: [server], gpus: [24576, 32768].map((memoryTotalMiB, index) => ({ index, memoryTotalMiB, memoryUsedMiB: 0 })) };
  const buttons = (cards, block = "") => {
    const ran = cards && PeakMark.of({ checked: true, state: "measured", cards: cards.map(([card, mib]) => ({ card, mib })) }).ran;
    const fit = CellFit.facts({ how: "card", family: "pinned", bytes: (block === "large" ? 28 : 10) * 2 ** 30, config: server.slotConfig, ran });
    const plan = new P.MachinePlan(), build = new B.MachineBuild();
    plan.set("c1", cards?.length === 2 ? { fields: {} } : P.CellMove.of(fit).to("0"), { target: "0" });
    if (block === "busy") plan.begin(node);
    if (block === "engine") plan.forecast = { layout: { cards: [0] }, memory: { cards: [{ card: 0, shortGiB: 2 }] } };
    if (block === "unconfirmed") plan.trainBase = {};
    const cell = { fullName: "Model", fit, group: "bench", launch: "start", lack: block === "file" ? { state: "absent" } : null };
    const map = new MachineMap(node, { cells: new Map([["c1", cell]]), plan, chosen: "c1" });
    build.inspected = "c1";
    build.plan = plan;
    build.panel.deps.admin = () => true;
    build.html = (_, host, options) => {
      const start = options.choice.match(/<button[^>]*data-machine-plan-start[^>]*>/)?.[0];
      const power = build.switches(options).power;
      return [options.place.verdict, !!start && !start.includes("disabled"), power.live, options.choice.includes("machine-pick--bad")];
    };
    return new MachineModels({ map, build, runners }).buildRailHtml(null);
  };
  const peak = [[1, 31949]];
  out.peakStart = [buttons(null), buttons(peak), buttons([[0, 20480], [1, 33000]]), buttons([[0, 20480], [1, 10240]]),
                   buttons(null, "large"), ...["busy", "engine", "unconfirmed", "file"].map(block => buttons(peak, block))];
}
// The live patch writes the block a part at a time: the path when its words change, the stage when its content does — a stage that holds
// the settings panel or a scrolled grid is not written under the operator for a word of the path, and written again it keeps its scroll.
{
  const build = new B.MachineBuild();
  build.warnings = {};
  const writes = [];
  // What the motion of the switches (launch-safety.js) was given to carry: a path or a block just written, asked for its switches (issue #753).
  const settled = [], switches = (part) => (sel) => { if (sel === ".launch-safety-switch") settled.push(part); return []; };
  // Every part written since the start, as the page holds it: a part written once stays the written one.
  const ever = new Set();
  const node = (name, extra = {}) => ({ name, set outerHTML(html) { writes.push([name, html.slice(0, 60)]); ever.add(name); }, ...extra });
  let stage = node("stage", { dataset: { tId: "engine" }, scrollTop: 77, querySelectorAll: () => [] });
  // The path's room of nodes, scrolled by the operator: a path written again keeps it, and so does a block written whole (the low block,
  // 2026-11-15) — each write a room of its own, as the page's.
  const oldNodes = { scrollTop: 33, scrollLeft: 75 }, writtenNodes = { scrollTop: 0 }, wholeNodes = { scrollTop: 0 };
  let path = node("path", { querySelector: (sel) => (sel === "[data-build-nodes]" ? oldNodes : null) });
  let section = node("section", { querySelector: (sel) => (sel === '[data-t="machine-build-path"]' ? path : sel === "[data-build-stage]" ? stage : null) });
  const written = { stage: { scrollTop: 0, dataset: { tId: "engine" }, querySelectorAll: () => [] },
                   path: { querySelector: (sel) => (sel === "[data-build-nodes]" ? writtenNodes : null), querySelectorAll: switches("path") } };
  const wrote = (part) => writes.some(([w]) => w === part);
  section.querySelector = (sel) => (sel === '[data-t="machine-build-path"]' ? (wrote("path") ? written.path : path)
    : sel === "[data-build-stage]" ? (wrote("stage") ? written.stage : stage)
    : sel === "[data-build-nodes]" ? (ever.has("section") ? wholeNodes : ever.has("path") ? writtenNodes : oldNodes) : null);
  const root = { ownerDocument: { defaultView: null }, querySelector: (sel) => (sel === '[data-t="machine-build"]' ? section : null) };
  const map = { launch: null, plan: null, node: { id: "box" }, cells: CELLS, chosen: "", fit: () => null, planWhere: () => "", choiceHtml: () => "", ramUnweighed: () => false };
  const models = new MachineModels({ map, build, runners, choice: { picked: "Zeta-GGUF", descriptions: null, texts: null, comments: null, descriptionUnread: false, engineRows: null } });
  const { ModelFacts } = await import("../static/js/model-facts.js");
  models.pickedLine = () => ({ ...LINE, repo: "", shownJobs: ["llm"], window: ModelFacts.blank() });
  models.inspection = () => null;
  const bindings = [];
  // An assembly whole and drawn, the stage on its engines.
  models.buildRailHtml();
  build.picked = { engine: "E1", quant: Q4, params: "" };
  build.held = { engine: build.cards("engine").find((c) => c.key === "E1"), quant: build.cards("quant").find((c) => c.key === Q4), params: null };
  build.step = "engine";
  models.buildRailHtml();
  // Nothing changed: nothing written.
  models.patchBuild(root, (el) => bindings.push(el));
  out.patchSame = writes.length;
  // A word of the path changed (an administrator now: the power asks for the lock, where it said «administrator only»): the path alone is
  // written, the stage — which may hold the settings panel — is not.
  build.panel.deps.admin = () => true;
  writes.length = 0;
  models.patchBuild(root, (el) => bindings.push(el));
  out.patchPath = { writes: writes.map(([w]) => w), bound: bindings.length, nodesTop: writtenNodes.scrollTop, nodesLeft: writtenNodes.scrollLeft, settled: settled.splice(0) };
  // The stage's content changed on the same node: the stage is written again and keeps its scroll.
  writes.length = 0; bindings.length = 0;
  // A note alone: an engine's own name is said by the path too (issue #748), and both would be written.
  build.engineCatalog = [{ id: "llama-server", note: "fast", labelKey: "runnerLlama", registered: true }];
  models.patchBuild(root, (el) => bindings.push(el));
  out.patchStage = { writes: writes.map(([w]) => w), scroll: written.stage.scrollTop, bound: bindings.length, settled: settled.splice(0) };
  // A box of the model's comment is open in the stage and holds the keyboard (issue #186): the board's beat writes the stage
  // again under the operator's hands, and the keyboard and the caret come back to the box that was drawn.
  writes.length = 0;
  const typed = { focused: 0, caret: [] };
  const freshBox = { dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" },
                     focus() { typed.focused += 1; }, setSelectionRange: (a, b) => typed.caret.push(a, b) };
  written.stage.querySelectorAll = (sel) => (sel === "[data-model-text-input]" ? [freshBox] : []);
  root.ownerDocument.activeElement = { matches: (sel) => sel === "[data-model-text-input]", dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" },
                                       selectionStart: 5, selectionEnd: 5 };
  build.engineCatalog = [{ id: "llama-server", note: "fast", labelKey: "runnerLlama", registered: true },
                         { id: "vllm", name: "vLLM", note: "batches", labelKey: "runnerVllm", registered: true }];
  models.patchBuild(root, () => {});
  out.patchTyped = { writes: writes.map(([w]) => w), ...typed };
  // Issue #703: the press that trusts a model's code holds the keyboard, and the beat writes the stage again: the press drawn anew takes it.
  writes.length = 0;
  let trusted = 0;
  const bySelector = section.querySelector;
  section.querySelector = (sel) => (sel === "[data-build-trust]" ? { focus() { trusted += 1; } } : bySelector(sel));
  root.ownerDocument.activeElement = { matches: (sel) => sel === "[data-build-trust]" };
  build.engineCatalog = [{ id: "llama-server", note: "slow", labelKey: "runnerLlama", registered: true }];
  models.patchBuild(root, () => {});
  out.patchTrust = { writes: writes.map(([w]) => w), focused: trusted };
  // The block's own tag changed (now locked): the block is written whole, its room where the operator left it, and the node that held the
  // keyboard holds it again.
  writes.length = 0;
  writtenNodes.scrollTop = 51;
  const held = [];
  section.querySelector = (sel) => (/data-build-step="/.test(sel) ? { focus() { held.push([sel, writes.map(([w]) => w)]); } } : bySelector(sel));
  root.ownerDocument.activeElement = { matches: (sel) => sel === "[data-build-nodes] [data-build-step]", dataset: { buildStep: "quant" } };
  section.querySelectorAll = switches("section");
  build.fix();
  models.patchBuild(root, (el) => bindings.push(el));
  out.patchWhole = { writes: writes.map(([w]) => w), nodesTop: wholeNodes.scrollTop, nodesLeft: wholeNodes.scrollLeft, held, settled };
  section.querySelector = bySelector;
  root.ownerDocument.activeElement = null;
}
// Issue #750: the block written whole for the same saved build at the same step — another hand changed its name — is the same list under the operator:
// it stands where it was, and the field of the engine's editor, which goes back into the list last, has the keyboard again.
{
  const run = (id, step) => {
    const build = new B.MachineBuild(), said = [], doc = {}, stageOf = (node) => `<div data-build-stage data-t="machine-build-stage" data-t-id="${node}">`;
    const models = new MachineModels({ map: { plan: null }, build, runners, choice: {} });
    let back = false, whole = false;
    const block = (tId, node, list) => ({ dataset: { tId }, querySelector: (sel) => (sel === "[data-build-stage]" ? { dataset: { tId: node }, querySelector: () => ({ scrollHeight: 0, clientHeight: 0, querySelector: () => list }) } : null), querySelectorAll: () => [] });
    const old = block("c1", "params", { scrollTop: 41 });
    const list = { top: 0, get scrollTop() { return this.top; }, set scrollTop(at) { this.top = back ? at : 0; } };
    Object.defineProperty(old, "outerHTML", { set() { whole = true; } });
    doc.activeElement = { id: "tr-ALIAS", dataset: {}, isConnected: true, matches: () => false, closest: (sel) => (["[data-setting-room]", "#cellEditor"].includes(sel) ? {} : null), focus() { said.push(`focus ${back}`); doc.activeElement = this; } };
    const fresh = block(id, step, list), field = doc.activeElement;
    fresh.ownerDocument = doc;
    Object.assign(build, { rendered: "old", parts: { shell: "c1 old", path: "", stage: stageOf("params") }, mounted: () => {} });
    models.buildRailHtml = () => { Object.assign(build, { rendered: "new", parts: { shell: `${id} new`, path: "", stage: stageOf(step) } }); field.isConnected = false; doc.activeElement = null; return "new"; };
    models.patchBuild({ ownerDocument: doc, querySelector: () => (whole ? fresh : old) }, () => { back = true; field.isConnected = true; });
    return [list.top, said];
  };
  out.patchSameBuild = [run("c1", "params"), run("c2", "params")[0], run("c1", "talk")[0]];
}
// The cell the launch's Start made empties the steps and the stage starts again; another model empties what was picked.
{
  const H = page();
  await H.whole();
  H.b.made();
  out.made = { picked: { ...H.b.picked }, launch: H.b.launch(), server: H.b.server(), owns: H.b.owns("new"), model: H.b.model, host: H.b.host, step: H.b.step };
  H.click(H.card("engine", "E1"));
  const alpha = lineOf("Alpha", []);
  H.b.html(alpha, "box", { cells: CELLS, runners });
  out.otherModel = { picked: { ...H.b.picked }, model: H.b.model, step: H.b.step };
  const engineWords = words(H.b.html(alpha, "box", { cells: CELLS, runners }), "engine");
  H.b.show("quant");
  const quantWords = quantLine(H.b.html(alpha, "box", { cells: CELLS, runners }));
  out.noFiles = { engines: engineWords, quants: quantWords };
}
// issue #52: the owner's engine note rides on the catalog rows; the tile of an engine is named as the catalog names it — the owner's own
// name first — and its hover says that name, the ID and the note; no note is the name alone. An engine with no icon of its own has none before
// its name (issue #748: the tile keeps no empty place for one).
{
  const N = page();
  N.b.engineCatalog = [
    { id: "llama-server", name: "My llama", note: "Runs on the GPU", labelKey: "runnerLlama", registered: true },
    { id: "vllm", name: null, labelKey: "runnerVllm", registered: true },
    { id: "basalt", name: "Basalt", note: "A group of my own", registered: false },
  ];
  const html = N.draw();
  out.engineNotes = cardsOf(html, "engine");
  out.engineNames = tilesOf(html).map(([engine, name, , , ids]) => [engine, name, ids]);
}
// Issue #720 over #482 and #484: the engine IDs stand in the order of the table and the marks — whatever the order of the registry and
// whatever the model's header says —, and the Qwen4 file of #484 is taken under llama.cpp: no engine is refused for a file.
{
  const { setState } = await import("../static/js/state.js");
  const registry = JSON.parse((await import("node:fs")).readFileSync(new URL("../contract/controller.json", import.meta.url), "utf8")).runners;
  const qwen = "Qwen4-35B-A3B-GGUF/unsloth/UD-Q3_K_XL/Qwen4-35B-A3B-UD-Q3_K_XL-00001-of-00002.gguf";
  const meta = { path: qwen, kind: "model", sizeGb: 16, parts: 2, partsFound: 2, ggufMeta: { architecture: "qwen4exp", sttVariant: "" } };
  const line = lineOf("architecture-offers", [meta]);
  const rows = registry.filter(({ id }) => ["llama-server", "strata"].includes(id));
  setState({ runners: rows, models: [meta], artifacts: [] });
  const N = page();
  const keys = (order) => cardsOf(N.draw(line, { runners: { rows: order, gate } }), "engine").map(([key, state]) => [key, state]);
  const ordered = keys(rows), reversed = keys([...rows].reverse());
  N.click(N.card("engine", "E1"));
  const quants = cardsOf(N.draw(line, { runners: { rows, gate } }), "quant").map(([key, state]) => [key, state]);
  N.click(N.card("quant", qwen));
  out.anyFile = { ordered, reversed, quants, picked: N.b.picked.quant, state: N.b.state() };
  setState({ runners: [], models: [], artifacts: [] });
}
// The machine's gate of an engine (#223, #760) refuses an ID, saying why in its engine's tile. Its button is shut and it is not picked.
{
  const G2 = page();
  const closed = { rows: ROWS, gate: (row) => (row.id === "strata" ? { ok: false, reason: "Strata is held back here" } : { ok: true }) };
  const html = G2.draw(LINE, { runners: closed });
  out.gated = { card: cardsOf(html, "engine").find(([key]) => key === "E4"), tile: tilesOf(html).find(([engine]) => engine === "strata"),
                pick: G2.b.pick("engine", "E4"), picked: G2.b.picked.engine };
}
// Issue #720: the star of an ID marks the model for it at the controller (POST /api/model-fits) and the grid stands in the order
// the marks put it now — the marked ID first; the star again takes the mark off. A viewer has no star to press.
{
  const S2 = page({ admin: true });
  const first = S2.draw();
  const stars = (h) => [...h.matchAll(/class="fit-card-star( is-on)?" data-fit-set="([^"]+)" data-fit-for="([^"]+)" data-fit-to="(on|off)"/g)].map((m) => [m[2], m[3], m[4]]);
  const star = (number, to) => element({ fitSet: number, fitFor: "Zeta-GGUF", fitTo: to }, { '[data-fit-grid="build"] [data-fit-set]': "self" });
  S2.log.length = 0;
  S2.click(star("E2", "on"));
  await pause(0);
  const after = S2.draw();
  out.star = { first: stars(first), said: fitsSaid.splice(0), log: S2.log.splice(0), order: cardsOf(after, "engine").map(([key]) => key), stars: stars(after),
               marked: [...after.matchAll(/class="engine-version is-fit[^"]*" data-build-card="engine" data-build-key="([^"]*)"/g)].map((m) => m[1]),
               called: cardsOf(after, "engine").find(([key]) => key === "E2")?.[2] };
  S2.click(star("E2", "off"));
  await pause(0);
  out.starOff = { said: fitsSaid.splice(0), order: cardsOf(S2.draw(), "engine").map(([key]) => key) };
  out.starViewer = stars(page().draw()).length;
  Object.assign(FITS, { fits: {} });
}
// A file straight in the library: its card is named by the file, which is the model's name — the launch is not called "x · x".
{
  const flat = "stand-small-8B-Q4_K_M.gguf";
  const L = page();
  await L.b.readOnce();
  const line = lineOf(flat, [{ path: flat, sizeGb: 5 }]);
  L.draw(line);
  L.click(L.card("engine", "E1"));
  L.draw(line);
  L.click(L.card("quant", flat));
  out.flatName = L.b.launch()?.name ?? null;
}
// Issue #136: unsloth's Q8_K_XL of DeepSeek-V4.1-Flash on the live page, one part of nine in the library, was a card like any other — `ok`,
// with no size — to be picked, locked and placed, and its start would fail. A build of parts missing is dim, says how many parts lie there
// and where the rest is fetched, and is refused: by a press, by `pick`, by a carry (its card says aria-disabled). The whole build beside it is
// a card like any other, and so is one whose parts its row does not count: not known is never taken for missing. The verdict is the build's
// own (MachineModels.build `partsMissing`), the one the list's size hover reads, so the two say the same parts.
{
  const WHOLE = "Deep-GGUF/mrfakename/Q8_0/deep-Q8_0-00001-of-00010.gguf";
  const SHORT = "Deep-GGUF/unsloth/Q8_K_XL/deep-UD-Q8_K_XL-00001-of-00009.gguf";
  const UNCOUNTED = "Deep-GGUF/bartowski/Q4_K_M/deep-Q4_K_M-00001-of-00002.gguf";
  const deep = lineOf("Deep-GGUF", [{ path: WHOLE, sizeGb: 473.1, parts: 10, partsFound: 10 }, { path: SHORT, sizeGb: 0.01, parts: 9, partsFound: 1 },
                                    { path: UNCOUNTED, sizeGb: 30 }]);
  const D = page();
  await D.b.readOnce();
  D.draw(deep);
  D.click(D.step("quant"));
  const before = D.draw(deep);
  D.log.length = 0;
  // Pressed as a card that is put — a page drawn before the file was found short would still hold one.
  D.click(D.card("quant", SHORT));
  const press = { picked: D.b.picked.quant, step: D.b.step, log: D.log.splice(0) };
  const pick = D.b.pick("quant", SHORT);
  // Another engine ID: the card says its parts alone — no engine refuses a file (issue #720) — and stays dim for them.
  D.click(D.card("engine", "E2"));
  D.click(D.step("quant"));
  const vllm = D.draw(deep);
  D.click(D.card("engine", "E1"));
  D.click(D.step("quant"));
  D.draw(deep);
  D.click(D.card("quant", WHOLE));
  // Issue #155: a file its header shows cut short is the build's verdict too — dim, refused, its words under its name and in its hover;
  // negative: one whose header says its tensors fit, and one whose header said nothing (not checked), are cards like any other.
  const CUT = "Deep-GGUF/x/F16/deep-F16.gguf", FIT = "Deep-GGUF/x/BF16/deep-BF16.gguf", UNREAD = "Deep-GGUF/x/Q6_K/deep-Q6_K.gguf";
  const heads = lineOf("Deep-GGUF", [{ path: CUT, sizeGb: 1.1, ggufMeta: { fits: false } }, { path: FIT, sizeGb: 16, ggufMeta: { fits: true } },
                                     { path: UNREAD, sizeGb: 7 }]);
  const H = page();
  await H.b.readOnce();
  H.draw(heads);
  H.click(H.step("quant"));
  const cut = H.draw(heads);
  H.click(H.card("quant", CUT));
  out.cutShort = { bars: barsOf(cut), title: barTitle(cut, CUT), picked: H.b.picked.quant, pick: H.b.pick("quant", CUT) };
  // Issue #155, part 2: a file that did not load on this machine with the engine picked, the last time (the machine's `loadFailures`, read
  // into the builds by the list: MachineModels.build `failures`, as LibraryLack.failures reads them) — dim, «failed», its words under its
  // name and in its hover, and still taken: a press puts it, and the launch carries its verdict for the start's question; negative: with
  // no engine picked, and with another engine, it is a card like any other, and a file never tried beside it as well. Issue #429: the
  // record says the version it was kept by (`version`) and no engine; the words name the engine by its row and the version by the
  // machine's line of it — the version of llama.cpp's package in use there.
  const TRIED = "Deep-GGUF/x/F16/deep-F16.gguf", FINE = "Deep-GGUF/x/BF16/deep-BF16.gguf";
  const FAIL = { file: TRIED, runner: "llama-server", version: "b12854", error: "wrong number of tensors",
                 line: "llama_model_load: error loading model: done_getting_tensors: wrong number of tensors", at: 1794830400 };
  const failedOn = { loadFailures: [FAIL], enginePackages: { "llama-server": { versions: ["b12854"], use: { state: "pin", version: "b12854", chosen: null }, pin: "b12854" } } };
  const triedBuilds = [{ path: TRIED, sizeGb: 1.1, ggufMeta: { fits: true } }, { path: FINE, sizeGb: 16 }]
    .map((row) => MachineModels.build(row, LibraryLack.failures(failedOn)));
  const tried = { name: "Deep-GGUF", builds: triedBuilds, files: triedBuilds.map((build) => build.file), sizes: triedBuilds.map((build) => build.gb), launches: [] };
  const F = page();
  await F.b.readOnce();
  F.draw(tried);
  F.click(F.step("quant"));
  const noEngine = F.draw(tried);
  F.click(F.card("engine", "E4"));
  F.click(F.step("quant"));
  const strata = F.draw(tried);
  F.click(F.card("engine", "E1"));
  F.click(F.step("quant"));
  const llama = F.draw(tried);
  F.click(F.card("quant", TRIED));
  const picked = F.b.picked.quant;
  F.click(F.step("quant"));
  const failedHtml = F.draw(tried);
  out.loadFailed = { bars: barsOf(llama), title: barTitle(llama, TRIED), mark: (llama.match(/class="launch-quant-failed" title="([^"]*)" aria-hidden="true">([^<]*)</) || []).slice(1), picked,
                     on: cardsOf(failedHtml, "quant").find(([key]) => key === TRIED) ?? null,
                     launch: F.b.launch()?.lack || null, noEngine: [barsOf(noEngine), noEngine.includes("launch-quant-failed")], strata: [barsOf(strata), strata.includes("launch-quant-failed")] };
  out.partsMissing = { bars: barsOf(before), title: barTitle(before, SHORT), press, pick,
                       vllm: [barsOf(vllm), barTitle(vllm, SHORT)], whole: D.b.picked.quant, hover: MachineModels.sizesTitle(deep).split("\n"),
                       verdicts: deep.builds.map((build) => build.partsMissing) };
}
// The saved sets: being read, not read, read with nothing for the engine — each said, and the cells' settings still offered.
{
  const strataWords = async (read) => {
    const R = page({ ask: read === "failed" ? async () => { throw new Error("down"); } : async () => answer });
    if (read !== "") await R.b.readOnce();
    R.draw();
    R.b.warnings = {};
    R.click(R.card("engine", "E4"));
    R.click(R.step("params"));
    return words(R.draw(), "params");
  };
  out.strataReading = await strataWords("");
  out.strataFailed = await strataWords("failed");
  out.noSets = await strataWords("read");
  const f = page({ ask: async () => { throw new Error("down"); } });
  await f.b.readOnce();
  f.draw();
  f.click(f.card("engine", "E1"));
  f.click(f.step("params"));
  const h = f.draw();
  out.failed = { read: f.b.read, words: words(h, "params"), cards: cardsOf(h, "params").map(([k]) => k), maker: cardsOf(h, "params")[0].slice(1) };
}
// Issue #49: a stopped inspected configuration's lock releases into an editable draft through the press itself; the saved assembly
// is not lost, and a running cell's lock stays shut.
{
  const U = page();
  await U.b.readOnce();
  const server = { ...LINE.launches[0], phase: "stopped" };
  const savedConfig = JSON.stringify(server.slotConfig);
  const insp = { id: "c22011", name: "Zeta-GGUF", line: LINE, server, cell: CELLS.get("c22011"), title: "c22011 name" };
  const lockedHtml = U.draw(LINE, { inspection: insp });
  // The row is pressed once the page stands drawn for the model: a first drawing of a model empties what was inspected for another.
  U.b.inspected = "c22011";
  const fixButton = lockedHtml.split('data-t-id="c22011:fix"')[0].split("<button").pop();
  const releasable = fixButton.includes("data-build-fix") && !fixButton.includes("disabled");
  const lockedStage = lockedHtml.includes('data-t="machine-build-stage"');
  U.click(element({}, { "[data-build-fix]": "self" }));
  const releasedHtml = U.draw(LINE);
  out.unlock = { releasable, lockedStage, released: U.b.inspected === "" && U.b.editable(), picked: { ...U.b.picked },
                 draftFields: U.b.held.params?.fields, configIntact: JSON.stringify(server.slotConfig) === savedConfig,
                 stage: stageOf(releasedHtml), cellState: releasedHtml.includes('data-t-state="cell"') };
  const running = { ...LINE.launches[1], phase: "running" };
  const runInsp = { id: "c22012", name: "Zeta-GGUF", line: LINE, server: running, cell: {}, title: "c22012 name" };
  U.b.inspected = "c22012";
  const runHtml = U.draw(LINE, { inspection: runInsp });
  const runFix = runHtml.split('data-t-id="c22012:fix"')[0].split("<button").pop();
  U.click(element({}, { "[data-build-fix]": "self" }));
  out.unlock.runningLocked = runFix.includes("disabled") && !runFix.includes("data-build-fix");
  out.unlock.runningRefused = U.b.inspected === "c22012";
}
// Issue #104, stage 2: a saved assembly in the block — its own path and stage, its node kept for it, no window under the block.
{
  const { CellDetails } = await import("../static/js/cell-details.js");
  const S = page({ admin: true });
  await S.b.readOnce();
  S.draw();
  const NOTES = { texts: { "Zeta-GGUF": "the note" }, params: {}, comments: {}, unread: false };
  const ENGINES = [{ id: "llama-server", note: "My llama" }];
  const details = (over = {}) => new CellDetails({ key: "c22011", name: "unsloth/Zeta-GGUF · Q8_0", runner: "llama-server",
    menu: { boot: { attrs: 'data-node-cell-boot="box"', supported: true, on: false }, del: 'data-node-slot-del="c22011"', delTitle: "" },
    overview: { facts: [{ id: "speed", word: "Speed", text: "41 t/s", state: "known" }] },
    settings: () => "<ROOM>", footSlot: true, foot: () => "<FOOT>",
    log: [], logTail: "<TAIL>", chat: "<CHAT>", talk: "", ...over });
  const insp = (phase, { server = {}, cell = {}, facts = {}, id = "c22011" } = {}) => ({
    id, name: "Zeta-GGUF", line: LINE, title: "unsloth/Zeta-GGUF · Q8_0",
    server: { ...LINE.launches[0], cellId: id, phase, ...server },
    cell: { quant: "Q8_0", runner: "🦙 llama.cpp", stop: `data-node-cell-stop="box" data-cell-id="${id}"`, launch: `data-node-cell-launch="box" data-cell-id="${id}"`,
            stopTitle: "Stop server", playTitle: "Start server", details: details({ key: id }), requests: "<REQ>", ...cell },
    facts: { quant: "Q8_0", sets: "parallel 2 · ctx 65536", verdict: phase === "running" ? "GPU 0" : "fits on GPU 0", bench: `<BENCH ${id}>`, requests: "<REQ>", ...facts } });
  const drawCell = (inspection, extra = {}) => S.draw(LINE, { inspection, notes: NOTES, engineRows: ENGINES, modelFacts: [{ id: "author", word: "Author", text: "<acme>", tip: "acme/Zeta-GGUF", state: "known" }],
    choice: `<PLAN ${inspection.id}>`, place: { verdict: "card", cards: [{ index: "0", gb: 30.24 }], ramGb: 0, needGb: 30.24 }, gb: (v) => Number(v).toFixed(1), ...extra });
  for (const phase of ["stopped","running"]) {
    const own = drawCell(insp(phase,{server:{engineId:"E34",ownLine:{modelField:"MODEL_FILE"}},cell:{runner:"",runnerId:"external"}}));
    if (!own.includes(">E34<")) throw Error("missing own-line ID: "+phase);
  }
  const phaseOf = (h) => { const m = h.match(/data-t="machine-build-phase" data-t-state="([a-z]+)" role="status"><span class="launch-path-lamp(?: is-([a-z]+))?" aria-hidden="true"><\/span><b>([^<]*)<\/b>(?:<span class="launch-path-says" title="[^"]*">([^<]*)<\/span>)?<\/div>/);
    return m ? [m[1], m[2] || "", m[3], m[4]] : null; };
  const sw = (h, kind) => (h.match(new RegExp(`data-t="launch-safety-toggle" data-t-id="c22011:${kind}" data-t-state="([a-z]+)"`)) || [])[1] || null;
  const panels = (h) => [...h.matchAll(/data-cell-window-panel="([a-z]+)" data-t="cell-details-panel" data-t-id="c22011:[a-z]+"/g)].map((m) => m[1]);
  const run = drawCell(insp("running"));
  // The Power node (issue #676): one row of facts, what is to be known of it, one card of two parts — the conversation, open first, and the log.
  S.b.nodes.set("c22011", "power");
  const powerRun = drawCell(insp("running"));
  S.b.inspected = "c22011";
  S.click(element({ buildTab: "log" }, { "[data-build-tab]": "self" }));
  const powerLog = drawCell(insp("running"));
  S.b.inspected = ""; S.b.nodes.delete("c22011"); S.b.tabs.delete("c22011");
  const tabsOf = (h) => [...h.matchAll(/role="tab" class="ui-tab" aria-selected="(true|false)" data-build-tab="([a-z]+)"/g)].map((m) => `${m[2]}${m[1] === "true" ? " open" : ""}`);
  out.cells = {
    shell: (run.match(/<section class="machine-build is-path is-cell" aria-label="([^"]*)" data-t="machine-build" data-t-id="c22011" data-t-state="cell" data-cell-details-live data-cell-id="c22011">/) || []).slice(1),
    stage: [stageOf(run), /<div class="launch-stage cw" data-build-stage data-t="machine-build-stage" data-t-id="power"/.test(run)],
    phase: phaseOf(run), switches: [sw(run, "fix"), sw(run, "power")],
    steps: steps(run), shut: shut(run), nexts: nexts(run),
    foot: [run.includes(`<span class="launch-path-number" data-t="machine-build-number" title="${en.machineCellIdTip.replace(/'/g, "&#39;")}">${en.machineCellIdWord.replace("{id}", "c22011")}</span><span class="cell-details-name">unsloth/Zeta-GGUF · Q8_0</span>`),
           run.includes('data-cell-window-more="c22011"') && run.includes('data-t="cell-details-menu" data-t-id="c22011"')],
    power: [powerRun, powerLog].map((h) => [factsOf(h), tabsOf(h), panels(h), h.includes("<REQ>"), h.includes("<CHAT>"), h.includes("<TAIL>")]),
    gone: [run.includes("data-launch-workspace"), run.includes("launch-text-tabs"), run.includes("data-cell-window-tab"), run.includes('data-t="machine-build-cell"'), /#[0-9a-f]{8}\b/.test(run)],
  };
  // #650: the engine step of a saved assembly says its engine ID, the engine and the version that ID runs on (the owner's mockup of
  // 2026-12-12: «E1 · llama.cpp v1.1.0»), titled «Engine ID», from the page's one reader of the aliases. The ID is the one its record keeps
  // while that ID is of its engine, else the first ID of its engine; unread aliases — the engine as the board says it, as before.
  {
    const { AliasCatalogReader } = await import("../static/js/build-values.js");
    const reader = AliasCatalogReader.PAGE;
    const capOf = (h) => (h.match(/data-build-step="engine"[^>]*>[\s\S]*?<small>([^<]*)<\/small>/) || [])[1] ?? null;
    const engineOf = (h) => (steps(h).find(([kind]) => kind === "engine") || []).slice(1);
    const kept = { cell: { runnerId: "llama-server" }, server: { engineId: "E2" } };
    const pageData = reader.data;
    reader.data = { groups: [], aliases: [], roles: [], unread: 0, engineIds: [
      { number: "E1", name: "", engine: "llama-server", version: { kind: "package" }, resolvedVersion: "v1.1.0" },
      { number: "E2", name: "probe", engine: "llama-server", version: { kind: "exact" }, resolvedVersion: "b12854" },
      { number: "E3", name: "", engine: "vllm", version: { kind: "package" } }] };
    const onE2 = drawCell(insp("running", kept));
    const strayId = drawCell(insp("running", { cell: { runnerId: "llama-server" }, server: { engineId: "E3" } }));
    reader.data = null;
    const unread = drawCell(insp("running", kept));
    // The page's reading as the scenarios after this one know it — the builder's engine IDs are its cards (issue #720) —, once the reading
    // the unread drawing asked for has answered (it would write over it).
    await reader.asking?.catch(() => null);
    reader.data = pageData;
    out.cells.engineId = { onE2: [engineOf(onE2), capOf(onE2)], stray: engineOf(strayId), unread: [engineOf(unread), capOf(unread)] };
  }
  // Issue #149: a saved assembly whose model the library lacks — the board said so once a cell (`lack`, MachineModels.lack, the Quant
  // step's verdict of issue #136; its ▶ withheld) and the list carried it into its facts in words — is offered no start: its Quant node
  // says what is lacking, with ✕; its power stands with the reason as its line, and the state line says it; a plan that lays it where it
  // fits offers no start either. Negative: running, the same lack changes nothing; nothing lacking, it is ready to start as before.
  {
    const LACK = { lack: { state: "absent" }, lackWords: en.machineBuildFileMissing, lackShort: en.machineModelsNotHere };
    const withheld = { launch: "", playTitle: en.machineBuildFileMissing };
    const said = (h) => [(steps(h).find(([kind]) => kind === "quant") || []).slice(1), sw(h, "power"),
                         (h.match(/data-t="launch-safety-state" data-t-id="c22011:power">([^<]*)</) || [])[1] || null, phaseOf(h)];
    const gone = said(drawCell(insp("stopped", { facts: LACK, cell: withheld })));
    S.plan.set("c22011", { how: "plan", fields: { DEVICE: "CUDA0" } });
    const goneLaid = said(drawCell(insp("stopped", { facts: LACK, cell: withheld }), { canStart: true, where: "GPU 0" }));
    const wholeLaid = said(drawCell(insp("stopped"), { canStart: true, where: "GPU 0" }));
    S.plan.clear();
    out.cells.lack = { gone, goneLaid, wholeLaid, running: said(drawCell(insp("running", { facts: LACK }))), whole: said(drawCell(insp("stopped"))) };
    // Issue #155, part 2: a saved assembly whose file did not load last time with its engine on this machine — the board said so (its
    // `lack`, a failed load, its ▶ kept with the error to ask) — says it on its Quant node, dim, and is still offered its start: the start
    // asks once, naming the error. A plan that lays it where it fits starts it as well.
    const FAILED = { lack: { state: "failed", error: "wrong number of tensors", engine: "llama.cpp", version: "b12854", at: 1794830400, line: "x" },
                     lackWords: "did not load last time: …", lackShort: "did not load last time: wrong number of tensors (llama.cpp b12854, 11/16)" };
    const kept = { launch: 'data-node-cell-launch="box" data-cell-id="c22011" data-node-cell-warn="Last time …"', playTitle: "Start server · did not load last time: …" };
    const dimQuant = (h) => /<button type="button" class="launch-path-node is-quant[^"]* is-dim"/.test(h);
    const triedHtml = drawCell(insp("stopped", { facts: FAILED, cell: kept }));
    const tried = said(triedHtml);
    S.plan.set("c22011", { how: "plan", fields: { DEVICE: "CUDA0" } });
    const triedLaid = said(drawCell(insp("stopped", { facts: FAILED, cell: kept }), { canStart: true, where: "GPU 0" }));
    S.plan.clear();
    out.cells.failed = { tried, triedLaid, dim: [dimQuant(triedHtml), dimQuant(drawCell(insp("stopped", { facts: LACK, cell: withheld })))],
                         running: said(drawCell(insp("running", { facts: FAILED, cell: kept }))) };
    // Issue #170: the same assembly whose file the library has never heard of, while the machine that holds the cell keeps the file itself — its start
    // reads that copy, so the start is offered and the path says where the model comes from. The verdict is the board's one answer (`lack`).
    const COPY = { lack: { state: "cached" }, lackWords: en.machineBuildCacheCopy, lackShort: en.machineBuildCacheCopyShort };
    const copyHtml = drawCell(insp("stopped", { facts: COPY }));
    out.cells.copy = { said: said(copyHtml), dim: dimQuant(copyHtml), launch: (copyHtml.match(/data-node-cell-launch="[^"]*"/) || [""])[0] };
  }
  // Issue #753: whose hand it is, is asked at every drawing, by the word the launch being built asks. Rights taken and given back while the page is open reach
  // the power, the board's own press and a plan's, with no other word of the machine. Negative: the lock opens the assembly as a draft and sends nothing — anybody's.
  {
    let admin = true;
    S.b.panel.deps.admin = () => admin;
    const tile = (h, id, kind) => (h.match(new RegExp(`<button [^>]*data-t-id="${id}:${kind}"[^>]*>`)) || [""])[0];
    const press = (html) => (/ (data-(?:node-cell-stop|node-cell-launch|machine-plan-start|build-fix))/.exec(html) || [])[1] || "";
    const hands = (drawn, id = "c22011") => [true, false, true].map((now) => { admin = now; const h = drawn(), power = tile(h, id, "power");
      return [attr(power, "data-t-state"), press(power), press(tile(h, id, "fix")), phaseOf(h)[3]]; });
    const stood = () => drawCell(insp("stopped"));
    const hand = { stopped: hands(stood), running: hands(() => drawCell(insp("running"))), draft: hands(() => S.draw(), "new").map(([state]) => state) };
    S.plan.set("c22011", { how: "plan", fields: { DEVICE: "CUDA0" } });
    hand.laid = hands(() => drawCell(insp("stopped"), { canStart: true, where: "GPU 0" }));
    S.plan.clear();
    delete S.b.panel.deps.admin;   // nobody told the page who looks: a viewer does
    hand.untold = [attr(tile(stood(), "c22011", "power"), "data-t-state"), press(tile(stood(), "c22011", "power"))];
    S.b.panel.deps.admin = () => true;
    out.cells.hand = hand;
  }
  // The node pressed is kept for that assembly; another opens on its own; the draft's step is not touched.
  const draftStep = S.b.step;
  S.b.inspect("c22011");
  S.log.length = 0;
  S.click(S.step("engine"));
  const kept = S.b.nodes.get("c22011");
  const again = S.b.show("engine");
  const engine = drawCell(insp("running"));
  S.b.inspect("c22012", "nonsense");
  const other = drawCell(insp("stopped", { id: "c22012" }));
  S.b.inspect("c22011", "quant");
  out.cells.nodes = { kept, redraw: S.log.filter(([w]) => w === "redraw").length, again, engineStage: stageOf(engine),
                      other: stageOf(other), otherKept: S.b.nodes.has("c22012"), named: S.b.nodeOf("c22011"), draftStep: S.b.step === draftStep };
  // What each node of a working one says.
  const at = (node, inspection = insp("running"), extra = {}) => { S.b.nodes.set(inspection.id, node); return drawCell(inspection, extra); };
  const llama = { cell: { runnerId: "llama-server" } };
  const eng = at("engine", insp("running", llama));
  const stoppedEngine = at("engine", insp("stopped", llama));
  const noRunner = at("engine", insp("running", { cell: { details: details({ runner: "" }), runner: "", runnerId: "" } }));
  out.cells.engine = [(eng.match(/data-t="machine-build-change-words" data-t-state="([a-z]+)">([^<]*)</) || []).slice(1), eng.includes("My llama"),
                      (stoppedEngine.match(/data-t="machine-build-change-words" data-t-state="([a-z]+)"/) || [])[1],
                      noRunner.includes(`<dd><bdi>${en.pathCellUnsaid}</bdi></dd>`) && !noRunner.includes('data-t="machine-build-engine-note"') && !noRunner.includes("My llama")];
  const quant = at("quant");
  // Its record says no quant, and no file either: a build of an engine that takes a folder, or the voice of a server.
  const unsaid = at("quant", insp("running", { facts: { quant: "" }, server: { slotConfig: { RUNNER: "llama-server" } } }));
  const ownBar = (html) => html.split('class="launch-quant-bar ').slice(1).filter((one) => /^[^>]* aria-current="true"/.test(one)).map((one) => attr(one.slice(0, one.indexOf(">")), "data-quant-key"));
  out.cells.quant = [barsOf(quant), ownBar(quant), barsOf(unsaid).length, ownBar(unsaid)];
  // #737 remark 7 (the owner, 2026-12-22): a saved assembly with no setting to name — its Settings step is the title and the tick alone, no
  // «No set», no empty value; the Place card's line of what it stands on drops that part with its separator.
  const bareButton = (at("params", insp("running", { facts: { sets: "" } })).match(/<button type="button" class="launch-path-node is-params[\s\S]*?<\/button>/) || [""])[0];
  const bareParts = (at("place", insp("running", { facts: { sets: "" } })).match(/data-t="machine-build-place-parts">([\s\S]*?)<\/span><div class="launch-place-acts">/) || [])[1] ?? "";
  out.cells.bare = [(bareButton.match(/title="([^"]*)"/) || [])[1], bareButton.includes("<strong"), bareButton.includes(en.machineBuildNoParams),
                    (bareButton.match(/data-t-state="([a-z]+)"/) || [])[1], bareButton.includes("⟦done⟧"), bareParts.replace(/<[^>]*>/g, ""), bareParts.includes("<span></span>")];
  const params = at("params");
  let rooms = 0;
  const counted = insp("running", { cell: { details: details({ settings: () => { rooms += 1; return "<ROOM>"; } }) } });
  for (const node of ["model", "engine", "quant", "place", "power", "talk"]) at(node, counted);
  const elsewhere = rooms;
  at("params", counted);
  out.cells.params = [panels(params), params.includes("<ROOM>") && params.indexOf("<FOOT>") > params.indexOf("<ROOM>"), elsewhere, rooms];
  // The step of a new build has a room and a bar of its own names (launch-settings.js): no node of a saved assembly has either.
  out.cells.ownStep = ["model", "engine", "quant", "params", "place", "power", "talk"].filter((node) => /data-launch-settings|data-launch-foot/.test(at(node)));
  const place = at("place");
  // Issue #281, variant B: the Place node is one dense card — the cargo carried, its parts, the presses (a RAM move of its own and the plan's
  // line), the volume (the map's line, which cards, the machine's RAM whole and free) and the service line (the lock's note, id, kind, file, ⋯).
  const moveBtn = (h) => (h.match(/<button type="button" class="launch-place-move"[^>]*>/) || [""])[0];
  const said = at("place", insp("running", { facts: { where: "GPU 0 + GPU 1", ramRoom: { total: "60.5", free: "9.6" }, kind: "⟦text⟧ LLM", fileSize: "105.4 GiB" } }));
  const stoppedPlace = at("place", insp("stopped"));
  out.cells.place = { cargo: cargo(place), bench: place.includes("<BENCH c22011>"), plan: place.includes("<PLAN c22011>"),
                      parts: place.includes('data-t="machine-build-place-parts"') && place.includes("parallel 2 · ctx 65536"),
                      move: [moveBtn(place).includes("disabled"), moveBtn(place).includes(`data-t-state="shut"`),
                             moveBtn(place).includes(en.pathCellStopFirst.replace("{power}", en.launchSafetyPower).replace("{fix}", en.launchSafetyFix).replace(/'/g, "&#39;")),
                             moveBtn(stoppedPlace).includes(`data-t-state="open"`) && !moveBtn(stoppedPlace).includes("disabled")],
                      volume: place.includes('data-t="machine-build-place-volume"') && place.includes(en.pathCellRamUnknown),
                      ramSaid: [said.includes(en.pathCellRamRoom.replace("{total}", "60.5").replace("{free}", "9.6")), said.includes("GPU 0 + GPU 1"),
                                !said.includes(en.pathCellRamUnknown)],
                      ramFreeUnsaid: at("place", insp("running", { facts: { ramRoom: { total: "60.5", free: null } } })).includes(en.pathCellRamFreeUnknown),
                      service: [place.includes('data-t="machine-build-place-service"') && place.includes(en.pathCellHeaderPower),
                                place.includes(en.machineCellIdShort.replace("{id}", "c22011")),
                                said.includes(en.pathCellFile.replace("{size}", "105.4 GiB")) && said.includes("⟦text⟧ LLM"),
                                !(place.match(/<div class="launch-place-service"[^>]*>([\s\S]*?)<\/div>/) || ["", ""])[1].includes("file"),
                                place.includes('data-cell-window-more="c22011"')],
                      estimate: place.includes('data-t="machine-build-estimate"'),
                      stoppedEstimate: (stoppedPlace.match(/data-t="machine-build-estimate" data-t-state="([a-z]+)"><b>[^<]*<\/b> <span>([^<]*)</) || []).slice(1) };
  S.plan.set("c22011", { how: "plan", fields: {} });
  const planned = at("place", insp("running"), { canStart: true, where: "RAM" });
  const small = at("place", insp("running"), { canStart: false, where: "GPU 1" });
  S.plan.clear();
  out.cells.planned = [steps(planned).find((s) => s[0] === "place"), planned.includes('data-t="machine-build-estimate" data-t-state="known"'), steps(small).find((s) => s[0] === "place")];
  const talk = at("power");
  const later = at("power", insp("stopped"));
  const none = at("power", insp("running", { cell: { details: details({ chat: "" }) } }));
  out.cells.talk = [(talk.match(/data-t="machine-build-talk" data-t-state="([a-z]+)"/) || [])[1], talk.includes("<CHAT>"),
                    (later.match(/data-t="machine-build-talk" data-t-state="([a-z]+)"/) || [])[1], later.includes(en.pathTalkLater) && later.includes("<CHAT>"),
                    (none.match(/data-t="machine-build-talk" data-t-state="([a-z]+)"/) || [])[1], none.includes("<CHAT>")];
  // Issue #676: what it is made of — model, engine, quant — stands on its path at the left, and is not said again over its conversation. A stopped
  // one that does not fit says the reason in numbers (the place estimate's own) and keeps the start line (issue #264).
  const seenOf = (h) => h.slice(h.indexOf("data-build-stage")).replace(/<[^>]*>/g, " ");
  const noFit = at("power", insp("stopped"), { place: { verdict: "none", cards: [], ramGb: 0, needGb: 72.8 } });
  const startBtn = (h) => (h.match(/<button[^>]*data-t="machine-build-talk-start"[^>]*>/) || [""])[0];
  out.cells.again = [talk, later, none, noFit].map((h) => ["Zeta-GGUF", "llama.cpp", "Q8_0"].filter((word) => seenOf(h).includes(word)));
  out.cells.start = [noFit.includes('data-t="machine-build-talk-fit"') && noFit.includes(en.pathEstimateNeeds.replace("{gb}", "72.8")),
                     (noFit.match(/data-t="machine-build-talk" data-t-state="([a-z]+)"/) || [])[1],
                     startBtn(noFit).includes("disabled") && !startBtn(noFit).includes("data-node-cell-launch"),
                     !startBtn(later).includes("disabled") && startBtn(later).includes("data-node-cell-launch")];
  // Issue #746: an assembly of a switched-on on-demand group (`CELL_CHAT.talk` says it is one) is written to while it stands — the caravan puts it
  // on its card for the message —: its chat, no start of it here and no word of one, and what fits is the caravan's to say, over the field. One
  // that only talks by voice is not written to. Running, it is as any other.
  const { CELL_CHAT } = await import("../static/js/cell-chat.js");
  const nobodys = CELL_CHAT.talk;
  CELL_CHAT.talk = (id) => (id === "c22011" ? {} : null);
  const talkState = (h) => (h.match(/data-t="machine-build-talk" data-t-state="([a-z]+)"/) || [])[1];
  const saidOf = (h) => ({ state: talkState(h), chat: h.includes("<CHAT>"), start: startBtn(h) !== "", startWords: h.includes(en.pathTalkLater), fit: h.includes('data-t="machine-build-talk-fit"') });
  out.cells.write = { stands: saidOf(at("power", insp("stopped"))), loads: saidOf(at("power", insp("loading"))), tight: saidOf(at("power", insp("stopped"), { place: { verdict: "none", cards: [], ramGb: 0, needGb: 72.8 } })),
                      runs: saidOf(at("power", insp("running"))), voice: saidOf(at("power", insp("stopped", { cell: { details: details({ chat: "", talk: "<VOICE>" }) } }))),
                      other: saidOf(at("power", insp("stopped", { id: "c22012" }))) };
  CELL_CHAT.talk = nobodys;
  out.cells.write.nobodys = saidOf(at("power", insp("stopped")));
  // Issue #746, T11: what the page says of the assembly's start — written by the on-demand screen (`startWords`, bound by the page) — stands between
  // its facts and the card of its conversation, whether the assembly runs or not and whichever tab is open; a builder with nothing bound draws
  // none, and no other node has it.
  const none0 = at("power", insp("running"));
  S.b.startWords = (...said) => `<div data-g="${said.join(":")}"></div>`;
  const rowed = at("power", insp("running")); const rowedStopped = at("power", insp("stopped"));
  const rowedNoChat = at("power", insp("running", { cell: { details: details({ chat: "" }) } }));
  S.b.tabs.set("c22011", "log");
  const rowedLog = at("power", insp("running"));
  S.b.tabs.delete("c22011");
  const between = (h) => { const facts = h.indexOf('class="stage-facts"'), row = h.indexOf('<div data-g='), card = h.indexOf('class="stage-card is-tabs"'); return facts > 0 && facts < row && row < card; };
  out.cells.startWords = [none0.includes("data-g="), rowed.includes('<div data-g="c22011"></div>'), between(rowed),
                          rowedStopped.includes('<div data-g="c22011"></div>') && between(rowedStopped),
                          rowedNoChat.includes('<div data-g="c22011"></div>') && between(rowedLog),
                          ["model", "engine", "quant", "params", "place"].map((node) => at(node).includes("data-g="))];
  S.b.startWords = () => "";
  // The block drawn, whole or a part of it, has the words of its last drawing: the conversation of this moment is laid over them.
  const brought = CELL_CHAT.page.mounted, page0 = { querySelector: () => null, querySelectorAll: () => [] }, seenBy = [];
  CELL_CHAT.page.mounted = (doc) => seenBy.push(doc === page0);
  S.b.mounted(page0);
  CELL_CHAT.page.mounted = brought;
  out.cells.talkMounted = seenBy;
  const model = at("model");
  out.cells.model = [model.includes('data-t="machine-build-model" data-t-id="Zeta-GGUF"') && model.includes('title="acme/Zeta-GGUF"><dt><bdi>Author</bdi></dt><dd><bdi>&lt;acme&gt;</bdi></dd>'), model.includes("the note"),
                     (model.match(/class="stage-link"/g) || []).length];
  // Its life: on its way in or out, stopped, failed, not answering — the line read off its power switch.
  const life = (phase, over = {}) => { S.b.nodes.set("c22011", "power"); const h = drawCell(insp(phase, over)); return [phaseOf(h), sw(h, "power"), sw(h, "fix")]; };
  // Issue #158: the list's word on when it last stopped (machine-models.js `inspection`, MachineMap.lastStopOf) rides into its line.
  const stop = { since: () => "since November 16, 2026 at 11:42 AM" };
  out.cells.life = {
    starting: life("loading"), stopping: life("running", { cell: { motion: "stop" } }), stopped: life("stopped"),
    standing: life("stopped", { cell: { launch: "", playTitle: "no model yet" } }), error: life("error", { cell: { reason: "out of memory" } }),
    broken: life("broken"), since: life("stopped", { facts: { lastStop: stop } }), runningSince: life("running", { facts: { lastStop: stop } }),
    // Issue #778: the board's word on a check of the nominations (`check`) rides into the line; the switch says and does what it did.
    checked: life("running", { server: { check: { passes: 3 } } }), checkComes: life("loading", { server: { check: { passes: null } } }), unchecked: life("running"),
  };
  // A press on the card of the Place node carries the assembly shown: it is no row's press that shows or hides one.
  S.b.inspect("c22011");
  const inStage = element({ machinePick: "c22011" }, { "[data-machine-pick]": "self", "[data-machine-own], [data-build-stage]": {} });
  S.fire("click", { target: inStage });
  const keptInspected = S.b.inspected;
  const row = element({ machinePick: "c22011" }, { "[data-machine-pick]": "self" });
  S.fire("click", { target: row });
  out.cells.press = [keptInspected, S.b.inspected];
  // A draft has no number, no tools, no live shell: what a saved assembly's block says, the one being built's does not.
  S.b.inspected = "";
  const draft = S.draw();
  out.cells.draft = [draft.includes("data-cell-details-live"), draft.includes('data-t="machine-build-number"'), draft.includes("cell-details-more"), draft.includes("launch-stage cw")];
}
// The low block (issue #104; the owner, 2026-11-15): the node the stage shows — else the next step — is brought into sight in the path's own
// room of nodes, the room alone, and only when it is another node than the one last brought there; a node the keyboard reaches is too. The
// room reads top-down (note 2636 on #104, «список — давай сверху вниз делать»): another path from its top, a node out of sight as low as the
// room holds it, and no drawing moves it — the live page left a new draft's first step above a room scrolled to its end by the draft before.
{
  const R = page();
  const ROOM = { top: 100, height: 186 };
  let nodes = null, list = [], intoView = 0;
  // A room as the page writes it: carried where the drawing carries it (machine-head.js MachinePanes, the live patch's path), else at its top.
  const room = (scrollTop = 0) => {
    nodes = { scrollTop, getBoundingClientRect: () => ({ top: ROOM.top, bottom: ROOM.top + ROOM.height }) };
    nodes.querySelector = (sel) => (sel === '[data-build-step][aria-pressed="true"]' ? list.find((n) => n.pressed) || null
      : sel === ".is-next[data-build-step]" ? list.find((n) => n.next) || null : null);
    return nodes;
  };
  const node = (step, at) => {
    const el = { dataset: { buildStep: step }, pressed: false, next: false,
                 scrollIntoView: () => { intoView += 1; },
                 getBoundingClientRect: () => ({ top: ROOM.top + at - nodes.scrollTop, bottom: ROOM.top + at + 36 - nodes.scrollTop }) };
    el.closest = (sel) => (sel === "[data-build-nodes] [data-build-step]" ? el : sel === "[data-build-nodes]" ? nodes : null);
    return el;
  };
  const doc = { querySelector: (sel) => (sel === "[data-build-nodes]" ? nodes : null) };
  const step = (pressed, next = "") => { list = [node("model", 0), node("engine", 38), node("quant", 76), node("params", 114), node("place", 210), node("power", 300)];
    for (const n of list) { n.pressed = n.dataset.buildStep === pressed; n.next = n.dataset.buildStep === next; } };
  // A drawing: another path's room is put at its top before the page reads it (`leaveRoom`), then the page writes the room anew, carrying
  // where the old one stood (machine-head.js MachinePanes, machine-models.js `patchBuild`).
  const drawn = () => { R.b.leaveRoom(doc); return room(nodes.scrollTop); };
  const out_ = [];
  room(0);
  step("place");
  out_.push(["place below", R.b.reveal(doc), nodes.scrollTop]);
  nodes.scrollTop = 0;
  out_.push(["same again, the operator's scroll kept", R.b.reveal(doc), nodes.scrollTop]);
  nodes.scrollTop = 200;
  step("quant");
  out_.push(["quant above, the nodes before it kept above it", R.b.reveal(doc), nodes.scrollTop]);
  nodes.scrollTop = 120;
  step("model");
  out_.push(["model above", R.b.reveal(doc), nodes.scrollTop]);
  step("", "params");
  out_.push(["none shown, the next one", R.b.reveal(doc), nodes.scrollTop]);
  step("engine");
  out_.push(["one in sight already", R.b.reveal(doc), nodes.scrollTop]);
  nodes.scrollTop = 142;
  drawn();
  out_.push(["the same path drawn again, its room carried", R.b.reveal(doc), nodes.scrollTop]);
  nodes.scrollTop = 40;
  out_.push(["the window resized, the operator's scroll kept", R.b.reveal(doc), nodes.scrollTop]);
  nodes.scrollTop = 142;
  R.b.follow({ name: "another-model" }, "box");
  drawn();
  out_.push(["another model, its draft from the top", R.b.reveal(doc), nodes.scrollTop]);
  R.b.inspected = "c22011";
  drawn();
  step("power");
  out_.push(["another assembly's node", R.b.reveal(doc), nodes.scrollTop]);
  R.b.inspected = "";
  drawn();
  step("engine");
  out_.push(["back to the draft, from the top", R.b.reveal(doc), nodes.scrollTop]);
  nodes.scrollTop = 150;
  R.b.inspected = "c22012";
  drawn();
  step("place");
  out_.push(["another assembly, the room left at its end", R.b.reveal(doc), nodes.scrollTop]);
  R.b.inspected = "";
  out_.push(["no room on the page", R.b.reveal({ querySelector: () => null }), nodes.scrollTop]);
  nodes.scrollTop = 0;
  step("power");
  R.fire("focusin", { target: list.find((n) => n.dataset.buildStep === "power") });
  out_.push(["the keyboard on a hidden node", null, nodes.scrollTop]);
  R.fire("focusin", { target: { closest: () => null } });
  out_.push(["the keyboard elsewhere", null, nodes.scrollTop]);
  // The power's node is a press beside its switch (issue #676): what the keyboard brings into sight is the row of the two, 60 px here, not the press's 36.
  nodes.scrollTop = 0;
  const power = list.find((n) => n.dataset.buildStep === "power"), alone = power.closest;
  power.closest = (sel) => (sel === ".launch-path-switch"
    ? { getBoundingClientRect: () => ({ top: ROOM.top + 288 - nodes.scrollTop, bottom: ROOM.top + 348 - nodes.scrollTop }) } : alone(sel));
  R.fire("focusin", { target: power });
  out_.push(["the keyboard on the power, its whole row", null, nodes.scrollTop]);
  room(0);
  Object.assign(nodes, { scrollLeft: 0, clientWidth: 300, scrollWidth: 900,
    getBoundingClientRect: () => ({ left: 25, right: 325, top: 100, bottom: 150 }) });
  step("place");
  for (const [i, el] of list.entries()) el.getBoundingClientRect = () =>
    ({ left: 25 + i * 130 - nodes.scrollLeft, right: 145 + i * 130 - nodes.scrollLeft, top: 100, bottom: 150 });
  const phone = [R.b.reveal(doc), nodes.scrollLeft, nodes.scrollTop];
  nodes.scrollLeft = 400;
  phone.push(R.b.reveal(doc), nodes.scrollLeft);
  R.fire("focusin", { target: list[0] });
  phone.push(nodes.scrollLeft);
  out.reveal = { steps: out_, intoView, phone };
}
// The Power node's room is higher than the others' (launch-path.css, issue #676). In a window of 1120 × 713 its row, pressed at 620, was drawn at
// 690–736, under the window's edge at 713: the page moves by what is missing, and by nothing where the row is in sight. A drawing nobody pressed for
// leaves the page where it is.
{
  const R = page(), body = { scrollTop: 75, getBoundingClientRect: () => ({ top: 145, bottom: 713 }) };
  let top = 690;
  const row = { getBoundingClientRect: () => ({ top: top - (body.scrollTop - 75), bottom: top + 46 - (body.scrollTop - 75) }) };
  const node = { closest: (sel) => (sel === ".launch-path-switch" ? row : null), getBoundingClientRect: () => ({ top: 0, bottom: 10 }) };
  const { querySelector } = R.doc;
  R.doc.querySelector = (sel) => (sel === P.MachineDrag.PAGE ? body : sel === '[data-build-nodes] [data-build-step="power"]' ? node : querySelector(sel));
  const pressed = (from) => { R.b.nodes.set("c22011", from); R.click(R.step("power")); return body.scrollTop; };
  R.b.inspected = "c22011";
  out.pressedRow = [pressed("params"), (body.scrollTop = 75, top = 500, pressed("params")), (top = 690, pressed("power")), (R.b.mounted(R.doc), body.scrollTop)];
}
// What the person opens has its whole path in the page's window (issue #676). At 1120 × 713 the path of an assembly opened by its row stood at 549–812
// over an edge at 713, and «Place» and «Power» were not seen. A step's own room may be lower than the path (the settings': 549–733): what that room cuts
// off no scroll of the page brings, so the page moves for what the room shows. `then` is what comes after: a report drawn, a drag, the row pressed again.
{
  const row = { closest: (sel) => (sel === "[data-machine-pick]" ? { dataset: { machinePick: "c22011" } } : null) };
  const drawn = async () => { for (let i = 0; i < 5; i += 1) await null; }; // A press on a row draws a step later.
  // `down`: how far the words over the path push it; `inner`: how far its nodes are scrolled in their own room; `edge`: the window's room.
  const opened = async (press, { edge = [145, 713], room = 895, then = () => {} } = {}) => {
    const sizes = [], here = globalThis.addEventListener;
    globalThis.addEventListener = (type, fn) => { if (type === "resize") sizes.push(fn); };
    const R = page(), at = { edge, down: 0, inner: 0 }, body = { scrollTop: 0, getBoundingClientRect: () => ({ top: at.edge[0], bottom: at.edge[1] }) };
    if (here) globalThis.addEventListener = here; else delete globalThis.addEventListener;
    const box = (top, bottom, inner) => ({ getBoundingClientRect: () => { const up = body.scrollTop - at.down + (inner ? at.inner : 0); return { top: top - up, bottom: bottom - up }; } });
    const nodes = { ...box(549, room), scrollTop: 0, querySelector: () => null, querySelectorAll: () => Array.from({ length: 6 }, (_, i) => box(549 + 44 * i, 549 + 44 * i + 43, true)) };
    const { querySelector } = R.doc;
    R.doc.querySelector = (sel) => (sel === P.MachineDrag.PAGE ? body : sel === "[data-build-nodes]" ? nodes : querySelector(sel));
    Object.assign(R, { body, at,
      // The words over the path took `down` px more, and the page was drawn: where it stands now.
      said: (down) => { at.down = down; R.b.mounted(R.doc); return body.scrollTop; },
      // A person scrolled the page to `to`; no `to` — the page is told of a scroll that left it where it was, a drawing's or another room's.
      rolled: (to = body.scrollTop) => { body.scrollTop = to; R.fire("scroll", { target: body }); return to; },
      resized: (...edge) => { at.edge = edge; for (const fn of sizes) fn(); return body.scrollTop; } });
    await press(R);
    await drawn();
    const stands = [body.scrollTop];
    return [...stands, ...((await then(R)) || []), body.scrollTop];
  };
  const pressed = (R) => R.click(row);
  out.openedPath = {
    row: await opened(pressed, { then: (R) => { R.rolled(0); R.b.mounted(R.doc); } }),
    cut: await opened(pressed, { room: 733 }),
    seen: await opened(pressed, { edge: [145, 900] }),
    low: await opened(pressed, { edge: [106, 300], room: 733 }),
    drag: await opened((R) => { R.b.inspect("c22011", "place"); R.b.mounted(R.doc); }),
    letGo: await opened(pressed, { then: async (R) => { R.rolled(0); R.click(row); await drawn(); } }),
    again: await opened(pressed, { then: async (R) => { R.rolled(0); R.click(row); await drawn(); R.click(row); await drawn(); return [R.body.scrollTop, R.said(34)]; } }),
    none: await opened((R) => { R.doc.querySelector = () => null; R.click(row); }),
  };
  // The path that stood whole in the window stands whole after a drawing (PathSight): the words of a state push it down by 34 px, those of an assembly
  // that stands by 51, and in a laptop's window the «Power» they ask for went under the edge. A page the person scrolled is theirs.
  const HIGH = [145, 800];
  out.keptPath = {
    // It loads, it stands, the same report again, it runs with no words. A path in sight moves nothing.
    says: await opened(pressed, { then: (R) => [R.said(34), R.said(51), R.said(51), R.said(0), R.said(51)] }),
    // 12 px by hand: the path's end is out. It stays there through the states, through one that shows the path whole (−20) as well.
    byHand: await opened(pressed, { then: (R) => [R.rolled(87), R.said(34), R.said(51), R.said(-20), R.said(51)] }),
    // Scrolled back by hand till all of it is seen, it is kept again.
    back: await opened(pressed, { then: (R) => [R.rolled(87), R.said(51), R.rolled(150), R.said(60)] }),
    // What is before the path — the field a person writes in — left the page where it was: no hand scrolled it. Seen whole again, the path is kept.
    writes: await opened(pressed, { then: (R) => { const plain = R.b.pathSight.before; R.b.pathSight.before = (scroll) => { scroll(); R.body.scrollTop = 99; };
      return [R.said(34), R.rolled(), R.said(0), (R.b.pathSight.before = plain, R.said(34))]; } }),
    // Nothing moves under a card or an assembly in hand; let go, the path is whole again.
    carried: await opened(pressed, { then: (R) => { R.b.carry = { mode: "drag" }; const held = R.said(34); R.b.carry = null; return [held, R.said(34)]; } }),
    dragged: await opened(pressed, { then: (R) => { R.b.plan.dragging = true; const held = R.said(34); R.b.plan.dragging = false; return [held, R.said(34)]; } }),
    // Nothing is opened: the empty path stands whole in a window to 815 by chance, and the map over it grows. A model picked, it is the path of what is being built.
    nothing: await opened(() => {}, { edge: [145, 815], then: (R) => [R.said(0), R.said(34)] }),
    draft: await opened((R) => { R.b.model = "Zeta-GGUF"; }, { edge: [145, 815], then: (R) => [R.said(0), R.said(34)] }),
    // The window is lower than the path: it stands where it stood.
    low: await opened(pressed, { edge: [106, 300], room: 733, then: (R) => [R.said(34), R.said(51)] }),
    // The nodes scrolled in their own room to its end, and the page by hand to 50: the first of them is over the page's edge, and what their room shows is whole.
    inner: await opened(pressed, { edge: [450, 720], room: 733, then: (R) => { R.at.inner = 79; return [R.rolled(50), R.said(0), R.said(60)]; } }),
    // A lower window: the path is kept whole. A higher one shows whole what a hand had scrolled away, with no scroll: it is kept from then on.
    lower: await opened(pressed, { then: (R) => [R.resized(145, 680), R.said(34)] }),
    higher: await opened(pressed, { then: (R) => [R.rolled(87), R.resized(...HIGH), R.said(120)] }),
  };
}
// Issue #133: on «Ready» — locked, laid on GPU 0 where it fits — the path left the «Power» switch under its room. The live page at 1800 × 972:
// the room 304–491 (clientHeight 186, scrollHeight 308, scrollTop 36), the switch 500–533, «4 · Place ✓» the last node in sight; the stage
// still showed the place, and nothing else was brought into sight. The switch the state line asks to turn (data-build-waits) comes into
// sight as the step still to choose does, so far as the node the stage shows stays in sight beside it.
{
  const W = page();
  const TOP = 304, HEIGHT = 186;
  let nodes = null, items = [];
  const room = (scrollTop) => {
    nodes = { scrollTop, getBoundingClientRect: () => ({ top: TOP, bottom: TOP + HEIGHT }) };
    nodes.querySelector = (sel) => (sel === '[data-build-step][aria-pressed="true"]' ? items.find((one) => one.pressed) || null
      : sel === "[data-build-waits]" ? items.find((one) => one.waits) || null
        : sel === ".is-next[data-build-step]" ? items.find((one) => one.next) || null : null);
    return nodes;
  };
  // The path's nodes and switch rows where the live page laid them in the room's content: the power's row at 232–265 (500 − 304 + 36), the
  // talk last, 308 px in all.
  const AT = { model: [0, 36], engine: [38, 74], quant: [76, 112], params: [114, 150], fix: [152, 190], place: [192, 228], power: [232, 265], talk: [270, 308] };
  const item = (name) => {
    const row = name === "fix" || name === "power";
    const el = { name, pressed: false, next: false, waits: false, dataset: row ? {} : { buildStep: name },
                 getBoundingClientRect: () => ({ top: TOP + AT[name][0] - nodes.scrollTop, bottom: TOP + AT[name][1] - nodes.scrollTop }) };
    el.closest = (sel) => (sel === ".launch-path-switch" && row ? el : null);
    return el;
  };
  const doc = { querySelector: (sel) => (sel === "[data-build-nodes]" ? nodes : null) };
  // A drawing in a state: the node the stage shows, the step framed as the next one, the switch the line asks for.
  const state = ({ pressed = "", next = "", waits = "" }) => {
    items = Object.keys(AT).map(item);
    for (const one of items) {
      Object.assign(one, { pressed: one.name === pressed, next: one.name === next, waits: one.name === waits });
      if (one.waits) one.dataset.buildWaits = waits;
    }
  };
  const seen = (name) => { const box = items.find((one) => one.name === name).getBoundingClientRect(); return box.top >= TOP && box.bottom <= TOP + HEIGHT; };
  const box = (name) => { const b = items.find((one) => one.name === name).getBoundingClientRect(); return [b.top, b.bottom]; };
  const steps = [];
  room(36);
  // Locked, no plan yet: the place is the next step and the stage shows it; no switch waits, and the power is not brought.
  state({ pressed: "place", next: "place" });
  steps.push(["locked: the place in sight", W.b.reveal(doc), nodes.scrollTop, seen("place"), seen("power")]);
  // The room where the live page left it; then laid on GPU 0 where it fits: «Ready», the line asks for the power, the stage shows the place.
  nodes.scrollTop = 36;
  W.b.leaveRoom(doc);
  room(nodes.scrollTop);
  state({ pressed: "place", waits: "power" });
  const before = box("power");
  steps.push(["ready: the power in sight, the place beside it", W.b.reveal(doc), nodes.scrollTop, seen("place"), seen("power")]);
  const after = box("power");
  // Drawn again in the same state: the room as it stands; scrolled by the operator: left there.
  room(nodes.scrollTop);
  state({ pressed: "place", waits: "power" });
  steps.push(["ready, drawn again", W.b.reveal(doc), nodes.scrollTop, seen("place"), seen("power")]);
  nodes.scrollTop = 0;
  steps.push(["ready, the operator's scroll kept", W.b.reveal(doc), nodes.scrollTop, seen("place"), seen("power")]);
  // The model shown while the power waits: the two do not fit the room together, and the node shown is not scrolled away for what waits.
  nodes.scrollTop = 120;
  state({ pressed: "model", waits: "power" });
  steps.push(["the model shown while the power waits", W.b.reveal(doc), nodes.scrollTop, seen("model"), seen("power")]);
  // Assembled: the stage on the settings, the line asks for the lock, a few pixels under the room's edge — brought in beside the settings.
  nodes.scrollTop = 0;
  state({ pressed: "params", waits: "fix" });
  steps.push(["assembled: the lock in sight beside the settings", W.b.reveal(doc), nodes.scrollTop, seen("params"), seen("fix")]);
  // The place pressed before an engine is chosen: the engine, the next step, does not fit the room beside the place, so the room stays.
  nodes.scrollTop = 100;
  state({ pressed: "place", next: "engine" });
  steps.push(["the place shown while the engine is next", W.b.reveal(doc), nodes.scrollTop, seen("place"), seen("engine")]);
  out.waitsReveal = { steps, before, after };
}
// One card per distinct set (the live page, 2026-11-15: three pairs of cards from saved assemblies with the same values, none told apart).
{
  const set = (cellId, values, fields, omitted = [], detail = "Q5_K_M") => ({ kind: "params", key: `cell:${cellId}`, source: "cell", cellId, detail, values, fields, omitted });
  const before = [{ key: "maker", values: { temperature: 1 } }, { key: "defaults", values: {} }, { key: "set:cool", values: { context: 5000, parallel: 3 } }];
  const own = [set("c1", { context: 131072, temperature: 1 }, { CTX_SIZE: "131072", TEMPERATURE: "1" }),
               set("c2", { context: 131072, temperature: 1 }, { CTX_SIZE: "131072", TEMPERATURE: "1" }),
               set("c3", { context: 28000 }, { CTX_SIZE: "28000" }),
               set("c4", { context: 28000 }, { CTX_SIZE: "28000", EXTRA_ARGS: "--x" }, ["EXTRA_ARGS"]),
               set("c5", { context: 5000, parallel: 3 }, { CTX_SIZE: "5000", PARALLEL: "3" }),
               set("c6", { temperature: 1 }, { TEMPERATURE: "1", EXTRA_ARGS: "--y" }, ["EXTRA_ARGS"])];
  out.distinct = B.MachineBuild.distinct(own, before).map((card) => [card.key, card.detail]);
  out.distinctNames = B.MachineBuild.distinct(own, before).map((card) => B.MachineBuild.named(card));
  // The stage runs it (`params`): a saved assembly whose settings repeat another's — another port, the same fields — is no second card.
  const W = page();
  await W.b.readOnce();
  const twin = { ...LINE, launches: [...LINE.launches, { cellId: "c5a5a5a5a", port: null, slotConfig: { ...LINE.launches[0].slotConfig, PORT: "22013" } }] };
  W.draw(twin);
  W.click(W.card("engine", "E1"));
  W.draw(twin);
  out.distinctWired = W.b.cards("params").map((card) => card.key).filter((key) => key.startsWith("cell:"));
  out.setKey = [B.MachineBuild.setKey({ b: 1, a: 2 }) === B.MachineBuild.setKey({ a: 2, b: 1 }), B.MachineBuild.setKey({ a: 1 }) === B.MachineBuild.setKey({ a: 2 })];
}
// Issue #152: an assembly shown picks its model on the list — every way of showing one comes through `inspect` — and the builder follows that
// pick at once, so the drawing after it keeps the assembly. The cells as the board tells them: `listed` is the list's name for a cell's model.
{
  const { MachineModelsChoice } = await import("../static/js/machine-models.js");
  const { CellDetailsControl } = await import("../static/js/cell-details-control.js");
  const told = new Map([["c22011", { quant: "Q8_0", listed: "Zeta-GGUF", group: "bench" }], ["c22021", { quant: "Q5_K_M", listed: "Gemma-GGUF", group: "holds" }],
                        ["c22050", { name: "ollama-qwen", listed: "", group: "holds" }], ["c22060", { name: "Reserved assembly", group: "bench" }]]);
  const GEMMA = lineOf("Gemma-GGUF", [{ path: "Gemma-GGUF/bartowski/Q5_K_M/gemma-Q5_K_M.gguf", sizeGb: 11.7 }]);
  const list = new MachineModelsChoice();
  // The operator's filters on the list: a work, 👍 and words typed — none of them names Gemma-GGUF's row.
  list.pick("Zeta-GGUF"); list.only = "like"; list.job = "asr"; list.query = "zet";
  const M = page({ models: list });
  await M.b.readOnce();
  const drawFor = (line) => M.b.html(line, "box", { cells: told, runners });
  drawFor(LINE);
  M.click(M.card("engine", "E1")); drawFor(LINE);
  M.click(M.card("quant", Q4)); drawFor(LINE);
  const draft = { ...M.b.picked };
  // An assembly of the model picked: the pick stays, and so does its draft.
  M.b.inspect("c22011");
  const same = [list.picked, { ...M.b.picked }, M.b.inspected];
  // An assembly of another model: its model is picked, the draft of the last one goes as another row's press takes it, the filters stay.
  M.b.inspect("c22021", "power");
  const other = [list.picked, { ...M.b.picked }, M.b.model, M.b.inspected, M.b.nodeOf("c22021"), [list.only, list.job, list.query]];
  // The drawing after it — the page's own follow of the pick, then the block for the model now picked — keeps the assembly shown.
  M.b.follow({ name: list.picked }, "box");
  drawFor(GEMMA);
  const kept = M.b.inspected;
  // A cell whose model the list has no row for (outside the library): nothing is picked, so no row stands framed for another model.
  M.b.inspect("c22050");
  const none = [list.picked, M.b.model, M.b.inspected];
  // A cell told of with no word on its model, and one not told of at all (a start has just made it): no pick moves — not known is no "no row".
  list.pick("Zeta-GGUF"); M.b.follow({ name: "Zeta-GGUF" }, "box");
  M.b.inspect("c22060");
  const unsaid = list.picked;
  M.b.inspect("c99999");
  const untold = list.picked;
  // The builder's key, or nothing, shows the assembly being built again: no pick moves.
  M.b.inspect(B.MachineBuild.KEY);
  M.b.inspect("");
  const back = [list.picked, M.b.inspected];
  // While the launch's own start is being made, the pick stays as it was asked.
  M.plan.set(B.MachineBuild.KEY, { how: "spread", fields: {} });
  M.plan.begin();
  M.b.inspect("c22021");
  const starting = [list.picked, M.b.inspected];
  M.plan.end(); M.plan.clear();
  // Through the page's own press on a row beside the rack (data-machine-pick), as the builder's listener hears it.
  M.b.inspect("");
  M.fire("click", { target: element({ machinePick: "c22021" }, { "[data-machine-pick]": "self" }) });
  const pressed = [list.picked, M.b.inspected];
  // A link opens its assembly before the builder's first drawing: the cells the board has just told of pick its model; with none told, nothing.
  const fresh = new MachineModelsChoice();
  const L = page({ models: fresh });
  const opened = new CellDetailsControl().arrive({ id: "box", online: true }, told, L.b, "http://local/machine?host=box&cell=c22021&tab=overview");
  const link = [opened, fresh.picked, L.b.inspected, L.b.nodeOf("c22021")];
  // Issue #652: a link to an assembly the machine does not have. The path says it while nothing was picked since the page opened: a model picked or an
  // assembly shown ends it for good, let go again or not; the builder shown again, or nothing, is no pick.
  const absent = { cell: "cdead0001", host: "Box" };
  const saidOf = (html) => { const [, state, word, says] = html.match(/data-t="machine-build-phase" data-t-state="([a-z]+)"[^>]*>.*?<b>([^<]*)<\/b>(?:<span class="launch-path-says" title="[^"]*">([^<]*))?/) || [];
    return [state, word, says ?? ""]; };
  const lost = (pick) => {
    const N = page({ models: new MachineModelsChoice() });
    const read = (line = null, extra = {}) => { N.b.absent = absent; const html = N.b.html(line, "box", { cells: told, runners, ...extra }); return [...saidOf(html), html.match(/data-build-step="[a-z]+"[^>]* disabled/g)?.length || 0]; };
    const before = [read(), (N.b.inspect(""), N.b.inspect(B.MachineBuild.KEY), read())];
    return [...before, pick(N.b, read), (N.b.inspect(""), N.b.models.drop(), read())];
  };
  out.linkAbsent = { model: lost((b, read) => read(LINE)), assembly: lost((b) => { b.inspect("c22050"); return b.inspected; }) };
  const blind = new MachineModelsChoice();
  page({ models: blind }).b.inspect("c22021");
  out.followsPick = { draft, same, other, kept, none, unsaid, untold, back, starting, pressed, link, blind: blind.picked };
}
const nb = new B.MachineBuild();
out.nextStep = [[{}, ""], [{ engine: "x" }, ""], [{ quant: "q" }, ""], [{ engine: "x", quant: "q" }, ""], [{ engine: "x", quant: "q", params: "s" }, ""]].map(([picked]) => {
  nb.picked = { engine: "", quant: "", params: "", ...picked };
  return nb.nextStep();
});
out.gesture = [true, false].map((mouse) => B.MachineBuild.gesture(mouse));
out.offered = [RunnerOffer.offered(ROWS[0]), RunnerOffer.offered(ROWS[3]), RunnerOffer.offered(ROWS[4]), RunnerOffer.offered(null), RunnerOffer.offered({ id: "x" })];
out.fieldsOfSet = B.MachineBuild.fieldsOfSet({ TEMPERATURE: 0.2, CACHE_PROMPT: true, CONTEXT_SHIFT: false, TOP_K: 40 });
out.setting = ["CTX_SIZE", "TEMPERATURE", "RUNNER", "MODEL_FILE", "MMPROJ_FILE", "DEVICE", "ENV", "FIT", "MODEL_NAME", "MAIN_GPU", "SPLIT_MODE"].map((k) => [k, B.MachineBuild.setting(k)]);
// The review's point 3 on !1149: the line of a part's move is asked of the build the plan's Start saves — the page's one rule (PlannedBuild.of)
// over the page's one reading of the aliases: its values, the plan's roles laid in them; none while the aliases are being read; refused in
// its words where they could not be read.
{
  const { AliasCatalogReader } = await import("../static/js/build-values.js");
  const reader = AliasCatalogReader.PAGE;
  const kept = { data: reader.data, asking: reader.asking };
  const kb = new B.MachineBuild();
  kb.drawn = { ...kb.drawn, runners: { rows: [{ id: "llama-server", roleFields: { context: ["CTX_SIZE"] } }], gate } };
  const server = { cellId: "c1", engineId: "E1", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m.gguf" }, slotValues: { "u-window": "16384" } };
  reader.data = { groups: [{ id: "g", label: "G" }], unread: 0, roles: [{ id: "context", holder: "u-window" }],
    aliases: [{ id: "u-window", name: "u-window", group: "g", place: 1, template: { type: "number", integer: true, min: 0 }, commands: { E1: { words: ["--ctx-size", "{v}"] } } }],
    engineIds: [{ number: "E1", engine: "llama-server", fromCommands: true }] };
  reader.asking = null;
  const read = kb.keptBuild(server, "gemma");
  const laid = read.laid({ CTX_SIZE: "8192", DEVICE: "CUDA1" });
  reader.data = null;
  reader.asking = new Promise(() => {});
  const reading = kb.keptBuild(server, "gemma");
  reader.asking = null;
  const unread = kb.keptBuild(server, "gemma");
  Object.assign(reader, kept);
  out.keptBuild = { values: read.values, laid: { config: laid.config, values: laid.values }, reading, unread: unread.refusal };
}
// The review of !1202, findings 1 and 2: what the window of page `L` sends for its launch, its configs made by `deps`, read off the calls
// themselves — the plan's Start as the page wires it (main.js: LaunchTarget asks the controller which kept assembly it is, MachinePlanStart
// saves and starts it), the place's ENV laid by the plan, and the line of the Settings step (launch-line.js `ask`). Each dep writes
// down what it was handed, no more.
const sentBy = async (L, deps) => {
  const { LaunchConfig } = await import("../static/js/launch-config.js");
  const { LaunchTarget } = await import("../static/js/launch-target.js");
  const said = [], same = [], saved = [], acted = [], previews = [];
  const plan = new P.MachinePlan();
  plan.set("new", { how: "card", fields: { ENV: "CUDA_VISIBLE_DEVICES=0" } });
  if (L.b.assembly.fixed) {
    // The gate's actual E34 launch (contract/engine_gate.json), through the same builder and admission as the rack.
    const {MachineTrain}=await import("../static/js/machine-train.js");
    const config=async one=>LaunchConfig.of(one,deps);
    for(const legacy of [true,false]){
      const train=new MachineTrain({config,write:async(path,body)=>{
        if(path!=="/api/cell-ram-plan" || body.cellId || body.engineId!=="E34" || body.config.ENV!=="CUDA_VISIBLE_DEVICES=0")
          throw Error("wrong custom preview");
        if(legacy)throw {status:400,data:{error:"plan missing parts"}};
        return {trainUnsupported:"E34",needVsBound:{said:"needUnweighed"}};
      }});
      const root={querySelector:s=>s==="[data-machine-train]"?{}:null,querySelectorAll:()=>[]};
      Object.assign(L.b,{plan,trainNode:()=>({id:"box",gpus:[]})});
      await train.mountBuild(L.b,root);
      if(!train.ready(plan) || plan.forecast || plan.train) throw Error("E34 first start refused: "+train.failure);
    }
  }
  const target = await new LaunchTarget({ launch: () => L.b.launch(), config: async (one) => LaunchConfig.of(one, deps),
    same: async (hostId, config, values, engineId) => { same.push({ hostId, engineId, ENV: config?.ENV ?? null, values }); return { ok: true, hostId, cellId: null }; },
    map: () => ({ node: {}, launch: {}, planQuestion: () => "make it?" }), seen: () => null, notify: (words) => said.push(words),
    refused: (config) => L.b.refusal(config) }).of(plan);
  if (target) {
    await new P.MachinePlanStart({ save: async (body) => { saved.push({ hostId: body.hostId, engineId: body.engineId, ENV: body.config?.ENV ?? null,
      RUNNER: body.config?.RUNNER, MODEL_FILE: body.config?.MODEL_FILE, values: body.values ?? null }); return { ok: true, cellId: "c3f9a02b1" }; },
    act: async (cell, action) => { acted.push([action, String(cell)]); return true; }, phase: async () => "starting", pause: async () => {}, now: () => 0 }).run({ plan, ...target });
  }
  L.b.panel.deps.config = async (one) => LaunchConfig.of(one, deps);
  L.b.panel.deps.preview = async (...args) => { const [config, values, engineId, hostId] = args;
    previews.push({ hostId: hostId ?? null, engineId: engineId ?? null, MODEL_FILE: config?.MODEL_FILE ?? null, values: values ?? null }); return { ok: true, tokens: ["serve"], owners: [null] }; };
  await L.b.panel.line.ask(L.b.launch(), () => {});
  return { said, same, saved, acted, previews };
};
// Issue #721: an engine ID that starts by its own line (#719) — of an engine the page's registry has no row of — is offered by what the
// controller says of the line (`ownLine` of its row of GET /api/aliases; own-line.js OwnLine): read and marked, its card is open and the
// window goes all the way — engine, quant, a launch whose config is made on the line's row (LaunchConfig.of), its values kept beside the
// fields the controller names; refused, the card is dim and says why in the line's words, a refusal the page has no words of included;
// an ID with no line is no launch, as before. The owner's block is offered for an engine of the registry alone. The Quant step offers
// such an ID every file of the model while the ID declares no weight formats, and the files of its formats alone once it does (#719 step 4).
{
  const { setState } = await import("../static/js/state.js");
  const { LaunchConfig } = await import("../static/js/launch-config.js");
  const { PlannedBuild } = await import("../static/js/build-values.js");
  const lined = (number, ownLine) => ({ number, engine: "lineengine", name: null, missingMachines: [], resolvedVersion: "v1.0",
    launch: { command: "bash {adapter}/run.sh --model {model} -- {commands}", health: "/health" }, fromCommands: true,
    serviceFields: ["MODEL_FILE", "RUNNER", "CELL_KIND", "MODEL_NAME", "ALIAS", "ENV", "LLAMA_MODELS_DIR"], ownLine });
  // The line as the controller says it since the review of !1202 (finding 1): with the fields its runner keeps each role in (`roleFields`,
  // OwnLine::form — the rule of a registry row's). E10 is the word of a controller before it: no `roleFields`.
  const read = { refusal: null, modelField: "MODEL_FILE", roleFields: { context: ["CTX_SIZE"] } };
  const STRATA = "Zeta-GGUF/unsloth/strata/zeta.strata";
  // The Temperature alias has a command on E5 (the commands of the ID's aliases go into its line, `{commands}`); no default of the caravan
  // stands under it, so a launch with no edit keeps no value.
  const aliases = ON_FIELDS.aliases.map((alias) => (alias.id === "temperature" ? { ...alias, commands: { ...alias.commands, E5: { words: ["--temp", "{v}"] } } } : alias));
  PAGE_ALIASES.PAGE.data = { ...ON_FIELDS, aliases, engineIds: [...ENGINE_IDS, lined("E5", read), lined("E6", { ...read, refusal: "unreviewed" }),
    lined("E7", { ...read, refusal: "noAdapter" }), lined("E8", { modelField: "MODEL_FILE" }), { ...lined("E9", read), weightFormats: ["strata"] },
    lined("E10", { refusal: null, modelField: "MODEL_FILE" })] };
  setState({ runners: ROWS, models: [{ path: Q4, kind: "model", sizeGb: 17.6, format: "gguf" }, { path: STRATA, kind: "model", sizeGb: 9.1, format: "strata" }],
             artifacts: [] });
  // The model's line with a build of the ID's declared format beside the GGUF one: the Quant step reads the builds of the line it is drawn.
  const OWN = lineOf("Zeta-GGUF", [{ path: Q4, sizeGb: 17.6, format: "gguf" }, { path: STRATA, sizeGb: 9.1, format: "strata" }]);
  const L = page({ admin: true });
  const draw = () => L.draw(OWN);
  await L.b.readOnce();
  draw();
  const engines = L.b.engines();
  const cards = Object.fromEntries(engines.map((card) => [card.key, [card.ok, card.blockable, card.refusal]]));
  // What the tile of an engine offers: its IDs' buttons as they stand — open or shut — and the items of its «⋯» (issue #748).
  const drawn = draw();
  const offers = (engine) => { const tile = drawn.split('data-t="engine-tile" ').find((one) => one.startsWith(`data-t-id="${engine}"`)) || "";
    return { ids: Object.fromEntries([...tile.matchAll(/data-build-key="([^"]*)"[^>]*>/g)].map((m) => [m[1], !/aria-disabled/.test(m[0])])),
             menu: [...tile.matchAll(/role="menuitem"[^>]* data-t="engine-menu-([a-z]+)"/g)].map((m) => m[1]) }; };
  const quantsOf = () => Object.fromEntries(cardsOf(draw(), "quant").map(([key, state, title]) => [key, [state, unescape(title)]]));
  L.click(L.card("engine", "E5"));
  draw();
  const quantsE5 = quantsOf();
  const quant = cardsOf(draw(), "quant").find(([key]) => key === Q4) || null;
  L.click(L.card("quant", Q4));
  draw();
  const launch = L.b.launch();
  const [picked, state] = [L.b.picked.engine, L.b.state()];
  let made = null;
  const deps = { ...LaunchConfig.deps(), runners: () => ROWS, rowOf: () => null, artifactOf: () => null, defaults: () => ({}) };
  try {
    const config = launch && LaunchConfig.of(launch, deps);
    made = config && { RUNNER: config.config.RUNNER, MODEL_FILE: config.config.MODEL_FILE, values: config.values, keys: Object.keys(config.config).sort() };
  } catch (error) { made = { error: String(error.message || error) }; }
  const sent = () => sentBy(L, deps);
  const sentEmpty = await sent();
  L.b.edit("temperature", 0.6);
  const sentFilled = await sent();
  // Finding 3: the engine ID changed while a file stands picked — E9 reads .strata alone: the GGUF stays picked, its card dim, and the
  // launch is not whole until a file E9 reads, or an ID that reads the GGUF, stands. A file the new ID reads stays picked, and is whole.
  L.click(L.card("engine", "E9"));
  draw();
  const switched = { engine: L.b.picked.engine, file: L.b.picked.quant, state: L.b.state(), launch: !!L.b.launch() };
  L.click(L.card("engine", "E5"));
  draw();
  L.click(L.card("quant", STRATA));
  draw();
  L.click(L.card("engine", "E9"));
  draw();
  const fits = L.b.launch();
  const switchedFit = { engine: L.b.picked.engine, file: L.b.picked.quant, state: L.b.state(), launch: fits && { engineId: fits.engineId, file: fits.file } };
  // Finding 1, the kept half: a saved build on the ID re-placed by a plan (PlannedBuild.of — the builder's `keptBuild`, and the page's
  // reading, main.js plannedBuild, which hands `{ id }` where the registry has no row): placed by the stand-in of its ID's line, its values
  // kept, the plan's ENV in its config. A line the controller says no `roleFields` of (E10, a controller before the review) stays refused.
  const keptOn = (engineId) => ({ cellId: "c3f9a02b1", engineId, slotConfig: { RUNNER: "lineengine", MODEL_FILE: Q4 }, slotValues: { temperature: "0.6" } });
  const laidOf = (build) => { if (!build) return null; if (build.refusal) return { refusal: build.refusal };
    const laid = build.laid({ ENV: "CUDA_VISIBLE_DEVICES=1" }); return { ENV: laid.config.ENV ?? null, values: laid.values }; };
  const keptBuilds = { builder: laidOf(L.b.keptBuild(keptOn("E5"), "Zeta · Q4")),
                       page: laidOf(await PlannedBuild.read({ server: keptOn("E5"), row: { id: "lineengine" }, cell: "Zeta · Q4" })),
                       old: laidOf(L.b.keptBuild(keptOn("E10"), "Zeta · Q4")) };
  // The same model on the ID that declares its weight formats (`weightFormats: ["strata"]`).
  L.b.unpick("quant");
  L.b.unpick("engine");
  draw();
  L.click(L.card("engine", "E9"));
  draw();
  const quantsE9 = quantsOf(), foreign = [barsOf(L.b.parts.stage), barTitle(L.b.parts.stage, Q4)];
  out.ownLine = { cards, offers: { line: offers("lineengine"), llama: offers("llama-server") }, quant: quant && quant.slice(0, 2), picked, state,
                  launch: launch && { runner: launch.runner, engineId: launch.engineId, file: launch.file }, made, quantsE5, quantsE9, foreign, e9: L.b.picked.engine,
                  sentEmpty, sentFilled, switched, switchedFit, keptBuilds };
  PAGE_ALIASES.PAGE.data = ON_FIELDS;
  setState({ runners: [], models: [], artifacts: [] });
}
// Issues #721 and #760, the gate: a machine as the live caravan said it — PolyStrata's version installed whole, its engine ID starting by its
// own `{commands}` line with a reviewed adapter —, the gate the controller builds of it (`EngineGate::annotate`) and the ID's row of
// GET /api/aliases, all three from contract/engine_gate.json, which the program is held to as well (rust/crates/admin/tests/contract.rs).
// The window asks the machine's gate as the board wires it (machine-lane.js: EngineGate.takes over the machine's record). While an engine ID
// names the engine, the ID's card is open and says no refusal, its package added by link or not, and the window goes through the Quant,
// Settings and Place steps to the body of the save. The ID gone from the caravan while the page still shows it, the card is dim and says so.
{
  const { setState } = await import("../static/js/state.js");
  const { LaunchConfig } = await import("../static/js/launch-config.js");
  const { EngineGate } = await import("../static/js/engine-gate.js");
  const TG = JSON.parse((await import("node:fs")).readFileSync(new URL("../contract/engine_gate.json", import.meta.url), "utf8"));
  const ID = TG.idRow;
  // The Temperature alias has a command on the ID, as the aliases of the live one have: its line takes them (`{commands}`).
  const aliases = ON_FIELDS.aliases.map((alias) => (alias.id === "temperature" ? { ...alias, commands: { ...alias.commands, [ID.number]: { words: ["--temp", "{v}"] } } } : alias));
  PAGE_ALIASES.PAGE.data = { ...ON_FIELDS, aliases, engineIds: [...ENGINE_IDS, ID] };
  setState({ runners: ROWS, models: [{ path: Q4, kind: "model", sizeGb: 17.6, format: "gguf" }], artifacts: [] });
  const OWN = lineOf("Zeta-GGUF", [{ path: Q4, sizeGb: 17.6, format: "gguf" }]);
  const G = page({ admin: true });
  const choice = '<div class="machine-pick" data-machine-panel="new" data-machine-own data-t="machine-pick" data-t-id="new"></div>';
  let host = null;
  const draw = () => G.draw(OWN, { runners: { rows: ROWS, gate: (row) => EngineGate.takes(host, row, { ok: true }) }, choice, on: true });
  const onCase = (gateCase) => { host = { ...TG.record, ...(gateCase.gate ? { engineGate: gateCase.gate } : {}) }; return draw(); };
  const verdict = () => { const card = G.b.engines().find((one) => one.key === ID.number); return card ? [card.ok, card.blockable, card.refusal] : null; };
  const faceOf = (html) => unescape((html.match(new RegExp(`<button[^>]*data-build-key="${ID.number}"[\\s\\S]*?</button>`)) || [""])[0]);
  await G.b.readOnce();
  const cases = TG.cases.map((gateCase) => { const html = onCase(gateCase); return { say: gateCase.say, gate: gateCase.gate, card: verdict(), face: faceOf(html) }; });
  const html = onCase(TG.cases[0]);
  const stages = [];
  G.click(G.card("engine", ID.number));
  stages.push(stageOf(draw()));
  G.click(G.card("quant", Q4));
  stages.push(stageOf(draw()));
  G.b.edit("temperature", 0.6);
  G.b.fix();
  const placed = draw();
  stages.push(stageOf(placed));
  const deps = { ...LaunchConfig.deps(), runners: () => ROWS, rowOf: () => null, artifactOf: () => null, defaults: () => ({}) };
  out.gate = { cases, tile: tilesOf(html).find(([engine]) => engine === ID.engine),
                    stages, picked: { ...G.b.picked }, state: G.b.state(), cargo: /data-machine-pick="new"/.test(cargo(placed)), sent: await sentBy(G, deps) };
  PAGE_ALIASES.PAGE.data = ON_FIELDS;
  setState({ runners: [], models: [], artifacts: [] });
}
''' + emit("out")

Q4 = "Zeta-GGUF/unsloth/Q4_K_M/zeta-Q4_K_M.gguf"
Q8 = "Zeta-GGUF/unsloth/Q8_0/zeta-Q8_0.gguf"
#: A build of the same model in a format an engine ID declares its own (#719 step 4): the Quant step of issue #721 offers it by the ID's word.
STRATA = "Zeta-GGUF/unsloth/strata/zeta.strata"


def section_drawing(got):
    print("что нарисовано:")
    check(got["untold"] == "", "negative: движки не сказаны — сборки нет: иначе она сказала бы, что модель не запускает ни один движок")
    n = got["noModel"]
    check(n["state"] and n["stage"] == "howto" and n["how"] and n["phase"] == "none",
          f"модель не выбрана — блок стоит целиком: путь и сцена той же высоты, в сцене три шага (issue #86), строка состояния «модель не выбрана» "
          f"(получено {n['stage']}, {n['phase']})")
    check(n["shut"] == ["model", "engine", "quant", "params", "place"] and n["showShut"] and n["switches"] == 2,
          "все шаги пути закрыты, слова питания тоже: выбрать и показать нечего; тумблеры стоят, их состояния — свои (получено " + str(n["shut"]) + ")")
    check([s[4] for s in n["steps"]] == ["Pick a model", "Select engine ID", "Select quant", "No set", "after the lock"] and n["next"] == [],
          f"шаги названы словами, пустые; negative: ни один не обведён — выбрать в них нечего (получено {n['steps']}, {n['next']})")
    check(not n["wizard"] and not n["cards"] and not n["x"],
          "negative: «New cell from this model» нет, даже если страница его дала, — модели нет; ни карточек, ни «✕ Убрать выбор»")
    check(got["binds"][0]["click"] > 0 and got["binds"][0] == got["binds"][1], f"negative: второй bind ничего не добавляет (получено {got['binds']})")
    f = got["fresh"]
    check([s[0] for s in f["steps"]] == ["model", "engine", "quant", "params", "place"] and [s[2] for s in f["steps"]] == [False, True, False, False, False]
          and f["stage"] == "engine" and f["shut"] == [] and f["path"],
          f"путь: модель, 1 движок, 2 квант, 3 настройки, 4 место — по порядку; показан первый шаг, его карточки в сцене; ни один не закрыт "
          f"(получено {f['steps']}, {f['stage']})")
    check([s[4] for s in f["steps"]] == ["Zeta-GGUF", "Select engine ID", "Select quant", "No set", "after the lock"]
          and [s[3] for s in f["steps"]] == ["done", "next", "open", "open", "open"],
          f"узел модели называет модель; шаги говорят, что не выбрано; негатив: место «после фиксации» (получено {f['steps']})")
    check(f["engines"] == [["E1", "ok", "E1 · llama.cpp v1.1.1 · not marked"], ["E3", "dim", "E3 · basalt 0.8.0 · not marked · Launch is not connected"],
                           ["E4", "ok", "E4 · Strata v0.2.33 · not marked"], ["E2", "ok", "E2 · vLLM 0.30.0 · not marked · not on box"]],
          "issue #720: в сцене — единая сетка всех айдишников с движком, без групп и сворачивания; сначала те, чья версия есть на машине, "
          "айдишник без движка в реестре закрыт и говорит почему; наведение называет айдишник, движок, версию, отметку и машину, где версии нет "
          f"(получено {f['engines']})")
    check(f["tiles"] == [["llama-server", "🦙 llama.cpp", "open", "", ["E1"]], ["basalt", "basalt", "refused", "Launch is not connected", ["E3"]],
                         ["strata", "Strata", "open", "", ["E4"]], ["vllm", "⚡ vLLM", "open", "", ["E2"]]] and f["facts"] == [["engine", "not picked"]],
          "issue #748: движок — плитка со своим именем и айдишниками; у закрытой причина стоит в ней самой; negative: у открытых её нет; "
          f"над плитками сказано, что айдишник не выбран (получено {f['tiles']}, {f['facts']})")
    g = got["grid"]
    check(g["first"]["cards"] == [["E1", "ok"], ["E3", "dim"], ["E4", "ok"], ["E2", "ok"]] and g["first"]["hidden"] == []
          and g["first"]["pills"] == [["all", True, "All", 4], ["fit", False, "Fitting", 0], ["host", False, "On box", 3]],
          "issue #720: над сеткой три фильтра со счётом — «все», «подходят», «на машине»; сначала «все» "
          f"(получено {g['first']})")
    check(g["host"]["cards"] == [["E1", "ok"], ["E3", "dim"], ["E4", "ok"]] and g["host"]["log"] == [["redraw"]]
          and [one[1] for one in g["host"]["pills"]] == [False, False, True],
          f"issue #720: фильтр «на машине» оставляет айдишники, чья версия на машине есть, — vLLM нет на box (получено {g['host']})")
    check(g["fit"]["cards"] == [] and g["fit"]["empty"][0] == "filter" and g["fit"]["log"] == [["redraw"]],
          f"issue #720: фильтр без единого айдишника говорит это словами и предлагает «Показать все» (получено {g['fit']})")
    check(g["reset"]["cards"] == g["first"]["cards"] and g["reset"]["filter"] == "all" and g["reset"]["log"] == [["redraw"]],
          f"issue #720: «Показать все» возвращает фильтр «все» и все айдишники (получено {g['reset']})")
    check(g["typed"]["hidden"] == ["E1", "E3", "E2"] and [one[0] for one in g["typed"]["cards"]] == ["E1", "E3", "E4", "E2"],
          "issue #720: набранное слово прячет айдишники, что под него не подходят, — по словам самого айдишника; они остаются в разметке, "
          f"чтобы поиск работал на месте без перерисовки (получено {g['typed']})")
    check(g["other"] == {"filter": "all", "log": []},
          f"negative: нажатие в сетке другого окна (настроек сборки c22011) этой сетки не трогает (получено {g['other']})")
    check(f["quantCards"] == 0 and f["paramCards"] == 0, "negative: в сцене карточки одного шага — квантов и настроек там нет")
    check(f["state"] == "building" and f["next"] == ["engine"] and not f["cargo"] and not f["workspace"] and not f["wizard"],
          f"сборка идёт, в рамке движок — следующий шаг (issue #88); negative: груза ещё нет — нечего нести, отдельной области под блоком нет, мастера нет "
          f"(получено {f['state']}, {f['next']})")
    check(f["parts"], "блок — три части: его тег, путь, сцена; живой патч пишет их по отдельности")
    r = got["readOnce"]
    check(r == {"asked": 1, "read": "read", "redraws": 1}, f"наборы читаются один раз на страницу, после — перерисовка; negative: второй раз не спрашивает (получено {r})")
    ra = got.get("readAliases")
    check(ra == {"once": {"seen": [["aliases", False]], "early": [], "order": ["aliases answered", "redraw"], "read": "read"},
                 "failed": {"read": "read", "redraws": 1}, "fresh": [False, True]},
          f"#651 шаг 5.4d: алиасы для карточки «По умолчанию» читаются вместе с наборами, один раз на страницу, перерисовка — когда ответили оба; "
          f"negative: отказ алиасов не роняет наборы; страница из кэша спрашивает их заново (получено {ra})")


class StepsLook:
    """The steps as the owner chose them on 2026-11-14 (issue #88, variant Б), on the path since issue #104, read from launch-path.css and the
    tokens: one calm colour for every label with a dot of its category's colour, the step still to choose framed in the action's colour, the
    steps not dimmed with no model, and the words that say nothing is chosen readable — at least 4.5:1 on the path and on the node shown, in
    each theme, worked out from the tokens as the browser mixes them; «Select engine ID» at 10:1 or more."""
    MIN = 4.5

    def __init__(self, css, ui, base):
        self.css, self.ui = re.sub(r"/\*.*?\*/", "", css, flags=re.S), re.sub(r"/\*.*?\*/", "", ui, flags=re.S)
        base = re.sub(r"/\*.*?\*/", "", base, flags=re.S)
        root = re.search(r":root\s*\{([^}]*)\}", base).group(1)
        llm = re.search(r'html\[data-theme="llm"\]\s*\{([^}]*)\}', base).group(1)
        self.themes = {"dark": self.names(root), "llm": {**self.names(root), **self.names(llm)}}
        self.tokens = self.names(re.search(r":root\s*\{([^}]*)\}", self.ui).group(1))

    @staticmethod
    def names(block):
        return {name: value.strip() for name, value in re.findall(r"(--[\w-]+):\s*([^;]+);", block)}

    def rule(self, sel):
        found = re.search(r"(?:^|\})\s*" + re.escape(sel) + r"\s*\{([^}]*)\}", self.css)
        return found.group(1) if found else ""

    def colour(self, value, theme):
        """An sRGB colour (0–255 each) of a value made of the theme's colours, the ui tokens and color-mix in srgb — the browser's own mix."""
        value = value.strip()
        named = re.fullmatch(r"var\((--[\w-]+)\)", value)
        if named:
            name = named.group(1)
            said = self.themes[theme].get(name) or self.tokens.get(name)
            if said is None:
                raise ValueError(f"{name} is no token of the theme nor of ui.css")
            return self.colour(said, theme)
        mix = re.fullmatch(r"color-mix\(in srgb,\s*(.+?)\s+([\d.]+)%,\s*(.+)\)", value)
        if mix:
            first, share, second = self.colour(mix.group(1), theme), float(mix.group(2)) / 100, self.colour(mix.group(3), theme)
            return tuple(a * share + b * (1 - share) for a, b in zip(first, second))
        hexed = re.fullmatch(r"#([0-9a-fA-F]{6})", value)
        if hexed:
            return tuple(int(hexed.group(1)[i:i + 2], 16) for i in (0, 2, 4))
        raise ValueError(f"not a colour I can read: {value}")

    @staticmethod
    def contrast(one, two):
        def lum(rgb):
            lin = [(c / 255) / 12.92 if c / 255 <= 0.04045 else ((c / 255 + 0.055) / 1.055) ** 2.4 for c in rgb]
            return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]
        high, low = sorted((lum(one), lum(two)), reverse=True)
        return (high + 0.05) / (low + 0.05)

    def declared(self, sel, prop):
        found = re.search(r"(?<![-\w])" + re.escape(prop) + r":\s*([^;]+)", self.rule(sel))
        return found.group(1).strip() if found else ""

    def ratios(self):
        """{(theme, what, on): ratio} for the placeholder and the label, on the path and on the node shown; None where a colour is not one the
        tokens say, so its contrast is not known — never guessed."""
        grounds = {"path": self.declared(".launch-path", "background"), "shown": self.declared(".launch-path-node.is-shown", "background")}
        inks = {"placeholder": self.declared(".launch-path-words strong", "color"), "label": self.declared(".launch-path-words small", "color")}
        said = {}
        for theme in self.themes:
            for what, ink in inks.items():
                for on, ground in grounds.items():
                    try:
                        said[(theme, what, on)] = self.contrast(self.colour(ink, theme), self.colour(ground, theme))
                    except (ValueError, KeyError, AttributeError):
                        said[(theme, what, on)] = None
        return said

    def problems(self):
        bad = []
        if self.declared(".launch-path-words small", "color") != "var(--ui-muted)":
            bad.append("the steps' labels are not one calm colour: each took its category's ink, and «Quant» stood out in yellow (issue #88)")
        dot = self.rule(".launch-path-dot")
        if "border: 2px solid var(--path-kind)" not in dot or "border-radius: 50%" not in dot or "var(--path-kind)" not in self.declared(".launch-path-node.is-done .launch-path-dot", "background"):
            bad.append("no dot of the category's colour on a step, filled once it is done (variant Б)")
        if "var(--ui-act)" not in self.declared(".launch-path-node.is-next:not(.is-shown)", "border-color"):
            bad.append("the step still to choose is not framed in the action's colour (variant Б)")
        if "opacity" in self.rule(".launch-path-node:disabled"):
            bad.append("the steps are dimmed with no model picked: at half opacity «Select engine» read at 2.8:1, «barely seen»")
        for (theme, what, on), ratio in self.ratios().items():
            if ratio is None:
                bad.append(f"the contrast of the {what} on the {on} in the {theme} theme cannot be worked out from the tokens")
            elif ratio < self.MIN:
                bad.append(f"the {what} reads at {ratio:.2f}:1 on the {on} in the {theme} theme, under {self.MIN}:1")
        return bad


def section_steps_look():
    print("шаги пути — вариант Б (issue #88), на пути (issue #104):")
    read = lambda name: (ROOT / "static" / "css" / name).read_text(encoding="utf-8")  # noqa: E731
    look = StepsLook(read("launch-path.css"), read("ui.css"), read("base.css"))
    got = look.problems()
    ratios = look.ratios()
    check(got == [], "подписи шагов одного спокойного цвета с точкой цвета категории, следующий шаг в рамке цвета действия, без модели шаги не приглушены, "
          "подсказки и подписи читаются: " + ", ".join(f"{t}/{w}/{o} {r:.1f}" for (t, w, o), r in sorted(ratios.items()) if r is not None) + (f" — {'; '.join(got)}" if got else ""))
    check(all(r is not None and r >= 10 for (t, w, o), r in ratios.items() if w == "placeholder"), "«Select engine ID» — не меньше 10:1 в обеих темах, на пути и на показанном шаге")

    def broken(old, new, *parts):
        assert old in look.css, old
        twin = StepsLook(read("launch-path.css"), read("ui.css"), read("base.css"))
        twin.css = look.css.replace(old, new)
        said = twin.problems()
        return len(said) >= 1 and all(any(part in line for line in said) for part in parts)

    check(broken("letter-spacing: .06em; text-transform: uppercase; color: var(--ui-muted);\n  white-space: nowrap",
                 "letter-spacing: .06em; text-transform: uppercase; color: var(--path-kind);\n  white-space: nowrap", "one calm colour", "yellow"),
          "negative: подписи снова цветом категории — «Quant» жёлтый — названо (сама заявка)")
    check(broken("border: 2px solid var(--path-kind); border-radius: 50%; background: var(--ui-well); }", "border: 2px solid var(--ui-line); border-radius: 50%; background: var(--ui-well); }", "no dot"),
          "negative: точки категории нет — названо")
    check(broken(".launch-path-node.is-next:not(.is-shown) { border-color: color-mix(in srgb, var(--ui-act) 60%, transparent); }",
                 ".launch-path-node.is-next:not(.is-shown) { border-color: var(--ui-line); }", "not framed"),
          "negative: следующий шаг без рамки — названо")
    check(broken(".launch-path-node:disabled { cursor: default; }", ".launch-path-node:disabled { cursor: default; opacity: .5; }", "dimmed"),
          "negative: без модели шаги снова приглушены наполовину — названо")
    check(broken("font: 600 var(--ui-fs-body)/1.25 var(--ui-font); color: var(--ui-text-dim);", "font: 600 var(--ui-fs-body)/1.25 var(--ui-font); color: color-mix(in srgb, var(--ui-muted) 40%, var(--ui-well));", "placeholder reads at"),
          "negative: подсказка тусклее 4.5:1 — названо с числом и темой")


class PathRoom:
    """The path in the low block (issue #104; the owner, 2026-11-15: «сделаем со скролом, чтобы меньше занимало по высоте весь блок»;
    issue #276, the owner's variant 1: 274 px where it was 310 — the Model node's texts are a list of rows, an empty one a single line): the
    block's floor is 260–290 px, its state line and its foot stand whole in it and leave its nodes a room of their own of at least three nodes'
    height, which scrolls (the six steps and two switches are taller than it). Worked out from launch-path.css and the tokens. Measured on the
    stand at 1956 × 866: a block of 310 px, the state line 51 px at its top, the foot 37 px at its bottom, a room of 186 px over 312 px of nodes."""

    def __init__(self, css, ui):
        self.css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
        self.sizes = {name: float(px) for name, px in re.findall(r"(--ui-fs-[\w-]+):\s*([\d.]+)px", ui)}
        self.spaces = {name: float(px) for name, px in re.findall(r"(--ui-s\d):\s*([\d.]+)px", ui)}

    def rule(self, sel):
        found = re.search(r"(?:^|\})\s*" + re.escape(sel) + r"\s*\{([^}]*)\}", self.css)
        return found.group(1) if found else ""

    def length(self, value):
        value = value.strip()
        if value in self.spaces or value.startswith("var(--ui-s"):
            return self.spaces[re.search(r"--ui-s\d", value).group(0)]
        found = re.fullmatch(r"([\d.]+)px", value)
        return float(found.group(1)) if found else 0.0

    def box(self, sel, prop):
        """The two ends of a padding (block start and end), px."""
        found = re.search(r"(?<![-\w])" + re.escape(prop) + r":\s*([^;]+)", self.rule(sel))
        parts = found.group(1).split() if found else ["0"]
        return 2 * self.length(parts[0])

    def line(self, sel):
        found = re.search(r"font:\s*\d+\s+var\((--ui-fs-[\w-]+)\)/([\d.]+)", self.rule(sel))
        return self.sizes[found.group(1)] * float(found.group(2)) if found else 0.0

    def height(self):
        phase = self.line(".launch-path-phase > b") + 2.7 * self.sizes["--ui-fs-fact"] + 1
        node = self.box(".launch-path-node", "padding") + 2 + self.line(".launch-path-words small") + self.line(".launch-path-words strong")
        tile = self.length(re.search(r"(?<![-\w])height:\s*([\d.]+px)", self.rule(".launch-safety-switch > .launch-safety-toggle")).group(1))
        switch = self.box(".launch-path-switch", "padding") + 2 + tile
        rail = 6 * node + 2 * switch + 7 * 2
        foot = self.length("var(--ui-s2)") + 1 + 28
        return phase + rail + foot + self.box(".launch-path", "padding") + 2 * self.length("var(--ui-s2)")

    def stage(self):
        return self.length(re.search(r"--stage-height:\s*([\d.]+px)", self.rule(".machine-build.is-path")).group(1))

    def node(self):
        return self.box(".launch-path-node", "padding") + 2 + self.line(".launch-path-words small") + self.line(".launch-path-words strong")

    def room(self):
        """What the nodes' room is left: the stage's height less the path's padding, its state line, its foot and the two gaps between them."""
        phase = self.line(".launch-path-phase > b") + 2.7 * self.sizes["--ui-fs-fact"] + 1
        foot = self.length("var(--ui-s2)") + 1 + 28
        return self.stage() - self.box(".launch-path", "padding") - phase - foot - 2 * self.length("var(--ui-s2)")


class QuantBarFit:
    """The words of a bar on the Quant step (issue #749; before it the chip of a quant's short card, issues #131 and #268): the bar stands them one
    under another, each kept to one line inside the bar — a long one is cut with an ellipsis, never wraps, never reaches the bar beside it —, and
    a bar is no lower and no higher than what it holds. Read from launch-quant.css by value — a browser is not in CI."""

    #: The words of a bar: what stands over its quant's name, and the name.
    WORDS = (".launch-quant-bar small", ".launch-quant-bar b")

    def __init__(self, css):
        self.rules = CssRules.rules(css)

    def rule(self, sel):
        """The declarations of the rules that name exactly `sel`, the later ones over the earlier."""
        out = {}
        for selector, declarations in self.rules:
            if selector == sel:
                out.update(declarations)
        return out

    def problems(self):
        bad, bar, slot = [], self.rule(".launch-quant-bar"), self.rule(".launch-quant-slot")
        if bar.get("display") != "flex" or bar.get("flex-direction") != "column":
            bad.append("the bar does not stand its words one under another")
        for sel in self.WORDS:
            words = self.rule(sel)
            if words.get("white-space") != "nowrap" or words.get("overflow") != "hidden" or words.get("text-overflow") != "ellipsis":
                bad.append(f"{sel} is not kept to one line inside the bar")
        if bar.get("width") != "100%" or bar.get("min-width") != "0":
            bad.append("the bar may reach over the one beside it")
        if bar.get("min-height") != "0":
            bad.append("the bar keeps the 34 px every button keeps (cards.css `button`)")
        if (CssRules.px(slot.get("min-width")), CssRules.px(slot.get("max-width"))) != (54, 92):
            bad.append("a bar is not 54 to 92 px wide (issue #749)")
        return bad


def section_quant_bar():
    print("слова столбика кванта (issue #131, #268, #749):")
    css = (ROOT / "static" / "css" / "launch-quant.css").read_text(encoding="utf-8")
    got = QuantBarFit(css).problems()
    check(got == [], "слова столбика стоят друг под другом, каждое в одну строку: длинное обрезано многоточием и не лежит на соседнем столбике; "
          f"столбик шириной 54–92 px и высотой в свои слова, не в 34 px кнопки{f' — {got}' if got else ''}")

    def named(old, new, part):
        return old in css and any(part in line for line in QuantBarFit(css.replace(old, new, 1)).problems())

    check(named("flex-direction: column; box-sizing: border-box; width: 100%;", "box-sizing: border-box; width: 100%;", "one under another"),
          "negative: слова столбика встали в один ряд — названо")
    check(named("display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;", "display: block; overflow: hidden; text-overflow: ellipsis;", "one line"),
          "negative: длинное имя снова переносится на две строки и сдвигает столбик — названо")
    check(named("width: 100%; min-width: 0; min-height: 0;", "min-height: 0;", "beside it"), "negative: столбик шире своего места, на соседнем — названо")
    check(named("min-width: 0; min-height: 0; margin: 0;", "min-width: 0; margin: 0;", "34 px"), "negative: столбик снова не ниже 34 px кнопки — названо")
    check(named("min-width: 54px; max-width: 92px;", "min-width: 40px; max-width: 92px;", "54 to 92"), "negative: столбик уже 54 px — названо")


def section_room():
    print("одна высота блока:")
    # The path's own sheet and the switch's, whose tile is a switch row's height.
    css = "\n".join((ROOT / "static" / "css" / name).read_text(encoding="utf-8") for name in ("launch-path.css", "launch-safety.css"))
    ui = (ROOT / "static" / "css" / "ui.css").read_text(encoding="utf-8")
    room = PathRoom(css, ui)
    check(260 <= room.stage() <= 290 and room.room() >= 3 * room.node(),
          f"пол блока низкий — {room.stage():g} px (владелец, 2026-11-15: вдвое ниже 440; issue #276, вариант 1: 274 вместо 310): строка состояния и подвал целиком, узлам остаётся своя комната "
          f"{room.room():.1f} px — не меньше трёх узлов ({3 * room.node():.1f} px)")
    check(room.height() > room.stage(),
          f"negative: все узлы и тумблеры в неё не входят ({room.height():.1f} px против {room.stage():g}) — поэтому комната узлов листается")
    tall = PathRoom(css.replace("--stage-height: 274px;", "--stage-height: 440px;", 1), ui)
    check(not 260 <= tall.stage() <= 290, "negative: прежние 440 px — не низкий блок, и счёт это видит")
    # The how-to of a block with no model (issue #86): its three cards and the line under them in the low stage, with no scroll.
    howto = re.search(r"min-height:\s*([\d.]+)(?:px)?", room.rule(".launch-stage .launch-workspace-how"))
    inner = room.stage() - room.box(".launch-stage", "padding") - room.length("var(--ui-s3)") - room.line(".launch-stage-note")
    check(howto is not None and float(howto.group(1)) <= inner,
          f"три шага «как собрать» и строка под ними входят в низкую сцену без прокрутки: не выше {inner:.1f} px (на стенде 310 из 310)")
    # A saved assembly's Power node is one column (issue #676, the owner, 2026-12-22: «нет, мне нравится как оно друг над другом было. не надо
    # вариантов где с боку есть новые колонки»): its facts in a row that wraps, then what is to be known of it, then the card, one under another.
    stack = room.rule(".launch-stage > .launch-stage-list")
    parts = PathRoom((ROOT / "static" / "css" / "stage-parts.css").read_text(encoding="utf-8"), ui)
    check("flex-direction: column" in stack and "grid" not in stack and "flex-wrap: wrap" in parts.rule(".stage-facts") and "flex-wrap: wrap" in parts.rule(".stage-facts dl")
          and not re.search(r"\.launch-cell-(?:power|column)\b|\.cw-tiles\b", room.css),
          "«Питание» — одна колонка: строка фактов переносится, под ней всё друг под другом; negative: ни двух колонок «обзор | журнал», ни плиток")
    path, nodes, phase, foot = room.rule(".launch-path"), room.rule(".launch-path-nodes"), room.rule(".launch-path-phase"), room.rule(".launch-path-foot")
    check("overflow: hidden" in path and "overflow-y: auto" in nodes and "flex: 1 1 auto" in nodes and "min-height: 0" in nodes
          and "overscroll-behavior: contain" in nodes and "flex: none" in phase and "flex: none" in foot and "overflow" not in phase + foot,
          "листается только комната узлов: строка состояния наверху и подвал внизу стоят на месте, и прокрутка комнаты не уходит в страницу; "
          "negative: сам путь не листается — строку состояния не унести вверх")
    says = room.rule(".launch-path-says")
    check("overflow-wrap: anywhere" in says and "max-height: 5.4em" in says and "overflow: auto" in says and "minmax(0, 1fr)" in phase,
          "#652: имя сборки из адреса любой длины не ломает колонку: слово рвётся где угодно, пояснение выше 4 строк крутится внутри себя, узлы под ним остаются")
    block = room.rule(".machine-build.is-path")
    check("grid-template-columns: 272px minmax(0, 1fr)" in block and "grid-template-rows: minmax(var(--stage-height), 1fr)" in block
          and "contain: size" in room.rule(".launch-stage") and "contain: size" in room.rule(".launch-path")
          and "overflow: auto" in room.rule(".launch-stage") and "flex: none" in room.rule(".launch-stage > *"),
          "путь — колонка 272 px, сцена — остальное; ряд блока — пол сцены, выше него комната окна; ни путь, ни сцена не задают блоку высоту "
          "своими текстами; сцена листается внутри, её части не сжимаются друг в друга")
    sized = [sel for sel, body in re.findall(r"([^{}]+)\{([^{}]*)\}", room.css) if "data-t-state" in sel and re.search(r"(?<![-\w])(--stage-height|height|grid-template-rows):", body)]
    # The floor is the block's own or the one of a step shown in it (`data-t-id`): no press and no state has another.
    floors = [sel.strip() for sel, body in re.findall(r"([^{}]+)\{([^{}]*)\}", re.sub(r"/\*.*?\*/", "", room.css, flags=re.S)) if "--stage-height:" in body]
    of_a_step = r"\.machine-build\.is-path(\.is-cell)?(:has\(\.launch-stage\[data-t-id=\"\w+\"\]\))?"
    versions = '.machine-build.is-path.is-cell:has(.launch-stage[data-t-id="engine"] .engine-versions > :nth-child(3))'
    check(floors.count(versions) == 1 and "--stage-height: 259px" in room.rule(versions),
          "The saved engine step reserves one more 34 px line from the third version on.")
    check(not re.search(r"\.is-wide(?![\w-])", room.css) and len(floors) > 4 and all(re.fullmatch(of_a_step, sel) or sel == versions for sel in floors) and sized == [],
          "пол блока не поднимает ничто, кроме шага, который в нём открыт: правила ⤢ (`.is-wide`) нет (#497); negative: ни нажатие, ни состояние блока не задаёт свою высоту — выбор модели "
          f"ничего не двигает (правила высоты: {floors})")


def section_steps(got):
    print("узлы пути:")
    q = got["quantStep"]
    check(q["stage"] == "quant" and q["engines"] == 0 and q["log"] == [["redraw"]], "шаг нажат — сцена на его карточках; negative: движков в сцене больше нет")
    check(q["quants"] == [Q4, "Zeta-GGUF/unsloth/Q8_0/zeta-Q8_0.gguf", "Zeta-GGUF/unsloth/PQ2_0/zeta-PQ2_0.gguf"]
          and q["bars"] == [["Q4_K_M", "17.6", "put", "ok"], ["Q8_0", "30.2", "put", "ok"], ["PQ2_0", "", "put", "ok"]],
          f"кванты все годны, пока движка нет: каждый файл — столбик с именем кванта и размером под ним, нажатие берёт его в запуск (issue #749); "
          f"negative: у файла без веса нет цифры, не «0.0» (получено {q['bars']})")
    t = got["translateBuild"]
    check(t["card"] == ["translate/models--facebook--nllb-200-distilled-600M", "ok"] and t["bars"] == [["facebook/nllb-200-distilled-600M", "2.4", "put", "ok"]] and t["name"] == "facebook/nllb-200-distilled-600M"
          and t["title"] == "facebook/nllb-200-distilled-600M · 2.4 GiB",
          "issue #168: кэш на полке — один столбик, названный моделью, которую он держит, а не «snapshots» из хозяйства и не именем папки "
          f"с разметкой хаба; в наведении колонки размера — то же слово (получено {t})")
    check(got["sameStep"] == {"pressed": False, "log": []}, "negative: узел, который уже показан, — без перерисовки")
    u = got["udPair"]
    check(u["names"] == ["Q4_K_XL", "UD-Q4_K_XL"] and u["bars"] == [["Q4_K_XL", "20.0", "put", "ok"], ["UD Q4_K_XL", "21.0", "put", "ok"]]
          and u["cards"] == [["Qwen3.8-Flash-Next-GGUF/unsloth/Q4_K_XL/Qwen3.8-Flash-Next-Q4_K_XL-00001-of-00004.gguf", "ok"],
                             ["Qwen3.8-Flash-Next-GGUF/unsloth/UD-Q4_K_XL/Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf", "ok"]],
          "issue #217: UD-вариант и обычный квант — два столбика с разными именами (Q4_K_XL и UD над Q4_K_XL), каждый со своим файлом; "
          f"владелец хочет видеть их отдельными (получено {u})")
    check(u["title"] == "unsloth/Q4_K_XL · 20.0 GiB\nunsloth/UD-Q4_K_XL · 21.0 GiB",
          "issue #217: наведение колонки размера называет обе сборки их папками — автор/квант, UD- не теряется")
    p = got["paramsStep"]
    check(p["stage"] == "params" and p["cards"] == 0 and p["words"] == ["Pick an engine ID first: a set belongs to its engine."],
          f"настройки — после движка: одна фраза, без плиток; о чтении наборов — ни слова, пока движок не выбран (#752) (получено {p['words']})")
    check(got["stepShows"] == {"step": "engine", "picked": {"engine": "", "quant": "", "params": ""}, "log": [["redraw"]]},
          f"шаг нажат — сцена на нём; negative: ничего не выбрано и не освобождено (получено {got['stepShows']})")
    check(got["otherNodes"] == [["model", "model", "model"], ["place", "place", "place"], ["power", "power", "power"]],
          f"узлы модели, места и питания показываются в сцене так же (получено {got['otherNodes']})")
    check(got["unknownStep"] == [False, False, "power"],
          "negative: узла, которого нет, не показать — сцена остаётся на своём; шага разговора нет с #676: он — часть «Питания»")


def section_picking(got):
    print("выбор:")
    e = got["engine"]
    check(e["picked"] == {"engine": "E1", "quant": "", "params": ""} and e["launch"] is None and e["server"] is None and e["log"] == [["redraw"]],
          "айдишник движка встал на место — выбран номером (issue #720); negative: без кванта запуск не целый — карте нечего класть, на ней ничего не выбрано")
    check(e["step"] == "quant" and e["stage"] == "quant", "сцена сама перешла к следующему шагу — квантам")
    check([st[1] for st in e["steps"]][1:4] == ["⟦done⟧", "⟦next⟧", ""] and [st[2] for st in e["steps"]][1:4] == [False, True, False],
          f"выбранный движок отмечен галочкой, квант — показан и следующий (→) (получено {e['steps']})")
    check([one[:2] for one in e["quants"]] == [[Q4, "ok"], [Q8, "ok"], ["Zeta-GGUF/unsloth/PQ2_0/zeta-PQ2_0.gguf", "ok"]],
          "issue #720: ни один квант не отвергнут по имени файла — PQ2_0 под llama.cpp годен, как остальные; файл читает движок при старте, "
          f"а его отказ виден в журнале сборки (получено {e['quants']})")
    check(e["steps"][1][4] == "E1 · llama.cpp v1.1.1" and e["steps"][2][4] == "Select quant", f"шаг движка называет выбранный айдишник с версией, шаг кванта — что он не выбран (получено {e['steps']})")
    check(e["next"] == ["quant"] and got["nextAfterQuant"] == ["params"] and got["upcomingAll"] == "" and got["nextAllDrawn"] == [],
          f"issue #88: рамка идёт за выбором — после движка квант, после кванта настройки (их можно не выбирать, но выбрать дальше — их); "
          f"negative: всё выбрано — рамки нет (получено {e['next']}, {got['nextAfterQuant']}, {got['upcomingAll']!r})")
    ea = got["engineAgain"]
    check(ea["unwanted"] == ["E4", "blocked", "E4 · Strata v0.2.33 · not marked · blocked for this model"] and ea["tile"] == ["strata", "Strata", "blocked", "blocked for this model", ["E4"]],
          "ручная блокировка запрещает выбор: плитка движка остаётся в сетке красной и говорит причину, подсказка закрытой кнопки называет айдишник, движок и причину "
          f"(получено {ea['unwanted']}, {ea['tile']})")
    check(ea["llama"] == "on" and ea["pressed"] == ["E1"],
          f"выбранный айдишник отмечен и глазу, и читалке экрана; negative: нажатым назван он один (получено {ea['llama']!r}, {ea['pressed']})")
    check(ea["facts"] == [["engine", "E1 🦙 llama.cpp"], ["version", "v1.1.1"], ["fit", "not marked"]],
          f"над плитками — что выбрано: айдишник, движок, версия, отметка (получено {ea['facts']})")
    check(ea["press"] == '<span aria-hidden="true">⟦close⟧</span> <b>Clear the pick</b>',
          f"issue #132: кнопка над плитками говорит, что она делает с выбором, — «✕ Clear the pick» (получено {ea['press']!r})")
    press_words = got["pressWords"]

    def place_noun(lang, place):
        # The Arabic noun stands with its article («المكان»); the bare «مكان» is the same word.
        noun = place.casefold()
        return noun[2:] if lang == "ar" and noun.startswith("ال") else noun

    names_place = sorted(lang for lang, w in press_words.items() if place_noun(lang, w["place"]) in w["press"].casefold())
    says_cleanup = sorted(lang for lang, w in press_words.items()
                          if set(w["press"].casefold().split()) & set(w["cleanUp"].rstrip("…").casefold().split()))
    check(sorted(press_words) == ["ar", "de", "en", "es", "ru", "zh"] and all(w["press"].strip() for w in press_words.values())
          and not names_place and not says_cleanup,
          "issue #132: на всех шести языках кнопка, снимающая выбор шага, не называет узел «4 · Место» и не говорит словами очистки диска "
          "(«Освободить место…», sysFreeOpen); negative: прежние «Освободить место», «Empty this place», «清空此位置», «Vaciar este sitio», "
          f"«Diesen Platz leeren», «تفريغ هذا المكان» называли место (называет место: {names_place}, слова очистки: {says_cleanup})")
    check(got["dimPress"] == [True, "Zeta-GGUF/unsloth/PQ2_0/zeta-PQ2_0.gguf", "whole"],
          "issue #720: квант PQ2_0 под llama.cpp берётся, и сборка с ним целая — запрета по имени файла больше нет "
          f"(получено {got['dimPress']})")
    q = got["engineAfterQuant"]
    check(q["picked"] == {"engine": "E1", "quant": "Zeta-GGUF/unsloth/PQ2_0/zeta-PQ2_0.gguf", "params": ""}
          and q["state"] == "whole" and (q["launch"] or {}).get("file") == "Zeta-GGUF/unsloth/PQ2_0/zeta-PQ2_0.gguf" and q["launch"].get("engineId") == "E1"
          and q["server"] is None and q["log"] == [["redraw"]] and q["phase"] == "building" and q["says"].startswith("step 3") and q["lock"] == "lockable",
          "issue #168, как его оставил #720: файл, взятый раньше движка, остаётся на месте, и айдишник рядом с ним делает сборку целой — "
          "её можно зафиксировать; negative: до фиксации на карте её нет "
          f"(получено {q})")
    check(got["unfixed"] == {"server": None, "movable": False, "stage": "params"}, "готовая, но не зафиксированная сборка не появляется на карте и не перетаскивается")
    w = got["whole"]
    check(w["key"] == "new" and w["log"] == [["choose", "new"], ["redraw"]],
          "зафиксированная сборка выбрана на карте под ключом сборки: ни имени ячейки, ни порта у него нет, пока Start её не создаст")
    d = got["draftChoice"]
    check(d["fixed"] == [["choose", "new"], ["redraw"]] and d["letGo"] == [["unchoose", "new"], ["redraw"]]
          and d["noModel"] == [["unchoose", "new"]] and d["otherModel"] == [["unchoose", "new"]],
          "issue #171: выбор запуска на стойке берёт и отдаёт сборщик: фиксация берёт, снятие фиксации отдаёт, и рисунок без выбранной модели "
          "(список отпустил модель) и с другой моделью отдают; negative: отдавая, сборщик всегда называет свой ключ — чужого выбора не трогает")
    check(w["step"] == "place" and w["stage"] == "place" and w["fixedClass"] and w["state"],
          "после фиксации сцена на месте: оттуда сборку несут на дорожку")
    check([s[0] for s in w["steps"]] == ["model", "engine", "quant", "params", "place"] and [s[4] for s in w["steps"]][1:4] == ["E1 · llama.cpp v1.1.1", "Q4_K_M · 17.6\u00a0GiB", "No set"]
          and w["next"] == ["place"],
          f"шаги остаются на пути во всех состояниях, со значениями; в рамке — место, пока план её не положит (получено {w['steps']}, {w['next']})")
    check(w["launch"] == {"host": "box", "runner": "llama-server", "engineId": "E1", "file": Q4, "name": "Zeta-GGUF · Q4_K_M", "sizeGb": 17.6, "fields": {}, "exact": False,
                          "values": {}, "under": {}, "laid": None, "lack": None, "set": None},
          f"запуск: машина, движок и его айдишник (issue #720), файл, вес; настроек нет — настройки движка по умолчанию, не точный набор сборки, и значений по ID "
          f"алиаса нет (#651 шаг 5.4c): ни своих, ни умолчаний каравана — в словаре этой страницы их нет; у кванта нет вердикта "
          f"(issue #155: ни недостающего, ни неудачной загрузки); набор не выбран — метки набора нет (issue #205); negative: ни порта, ни имени ячейки "
          f"(получено {w['launch']})")
    check(got["flatName"] == "stand-small-8B-Q4_K_M.gguf",
          f"defect-history (стенд, 2026-11-07): файл прямо в библиотеке — запуск зовётся именем модели, не «x · x» (получено {got['flatName']})")
    check(w["server"] == {"cellId": "new", "phase": "stopped", "virtual": True} and w["owns"] == [True, False, False, False],
          "для карты — ячейка, которая стоит, под ключом сборки, не ячейка машины; negative: имя другой ячейки, пустота и номер порта — не её")
    check('data-machine-pick="new" aria-pressed="true"' in w["cargo"] and 'class="launch-cargo is-fixed is-on"' in w["cargo"] and w["grip"]
          and w["facts"] == ["Zeta-GGUF", "<span class=\"is-engine\">llama.cpp</span><span aria-hidden=\"true\"> · </span><span class=\"is-quant\">Q4_K_M</span><span aria-hidden=\"true\"> · </span><span class=\"is-params\">No set</span>"],
          f"груз в узле места: берётся как ячейка (data-machine-pick — ключ сборки), выбран, с ручкой ⟦grip⟧, называет модель и три шага (получено {w['cargo']}, {w['facts']})")
    check(w["ports"] == [], f"negative: ни одного номера порта на блоке — ни у запуска, ни у ячеек в настройках (получено {w['ports']})")
    check(w["choiceAfter"] and w["placeNone"] == "unplaced",
          "рядом с грузом — последняя строка карты, а пока плана нет — слова «ещё не поставлено», которые строка плана прячет, став планом")
    s = got["sets"]
    check([k for k, _, _ in s["cards"]] == ["maker", "defaults", "set:cool", "cell:c22011", "cell:c3f9a02b1", "draft"],
          f"настройки движка: сохранённый набор и ячейки этой модели на нём, по их именам, ячейка без RUNNER — llama.cpp, последней — черновик (#752); "
          f"negative: ячейка vLLM не предложена, строка без имени ячейки — не ячейка (получено {s['cards']})")
    check(w["cellSetName"] == "From assembly Q8_0 · c22011",
          f"#752: карточка сборки на полях названа своей сборкой, квантом и номером, как и сборка на значениях (получено {w['cellSetName']!r})")
    check(s["words"] == ["Saved sets that could not be read, left out: 2."], "непрочитанные строки наборов названы числом, не пропущены молча")
    check(got["cellSet"]["fields"] == {"CTX_SIZE": "65536", "PARALLEL": "2", "TEMPERATURE": "0.6"} and got["cellSet"]["step"] == "params",
          f"настройки ячейки — без имени, файлов, места и движка; сцена остаётся на настройках (получено {got['cellSet']['fields']})")
    check(got["savedSet"] == {"fields": {}, "values": {"temperature": 0.2, "prompt-cache": True, "top-k": 40},
                              "skipped": [["temperature", "launchSetOnFields"], ["prompt-cache", "launchSetOnFields"], ["top-k", "launchSetOnFields"]]},
          f"#651 R1: сохранённый набор на ID, что стоит на полях, — значения запуска, каждое названо и не уходит; поля из набора не пишутся "
          f"(получено {got['savedSet']})")
    check(got["stepKeeps"] == {"picked": {"engine": "E1", "quant": Q4, "params": "set:cool"}, "step": "engine", "log": [["redraw"]]},
          f"шаг нажат — сцена на нём; negative: ничего не освобождено и сборка не выбрана заново (получено {got['stepKeeps']})")
    x = got["emptyParams"]
    check(x["picked"]["params"] == "" and x["picked"]["quant"] == Q4 and x["server"] is None and x["step"] == "params" and x["log"] == [["redraw"]],
          "«✕ Убрать выбор» освобождает свой шаг; без фиксации запуска на карте нет")
    o = got["otherEngine"]
    check(o["picked"]["params"] == "" and o["picked"]["engine"] == "E4" and o["server"] is None and o["step"] == "params",
          f"другой айдишник движка уносит набор прежнего; перенос требует фиксации (получено {o})")
    mk = got["maker"]
    check(mk["offered"] == ["maker", "defaults", "set:cool", "cell:c22011", "cell:c3f9a02b1", "draft"], f"числа создателей модели — первый набор, перед сохранёнными и настройками ячеек (получено {mk['offered']})")
    check(mk["words"] == {"temperature": 1.0, "top-k": 64}, f"карточка называет каждое число своим полем (получено {mk['words']})")
    check(mk["picked"] == "maker" and mk["values"] == {"temperature": 1.0, "top-k": 64} and "TEMPERATURE" not in mk["fields"] and "TOP_K" not in mk["fields"],
          f"выбранная — её числа идут в запуск значениями по ID алиаса (#651 шаг 5.4c), и только они; полей из них нет (получено {mk['values']})")
    check(got["makerOtherModel"] == ["maker", "defaults", "set:cool", "cell:c22011", "cell:c3f9a02b1", "draft"], "negative: maker card remains when numbers are absent; no values are invented")
    check(got["makerNoFlags"] == ["maker", "defaults", "set:cool", "cell:c22011", "cell:c3f9a02b1", "draft"], "maker card is offered for every engine; unsupported values are explained")
    ex = got["exactSet"]
    check(ex["own"] == {"exact": True, "fields": {"CTX_SIZE": "5000", "PARALLEL": "3", "TEMPERATURE": "1.0", "TOP_K": "040", "CACHE_PROMPT": "", "ENABLE_THINKING": "",
                                                    "MMAP": "", "ENABLE_WEBUI": "0"}},
          f"issue #122: набор из сборки — её настройки целиком, точный набор: переключатель, который она оставила движку, пуст; ни имени, ни места, ни файла; "
          f"issue #128: и её значения теми словами, какими их записала сборка — TEMPERATURE «1.0», TOP_K «040», а не «1» и «40» (получено {ex['own']})")
    check("ENABLE_METRICS" not in ex["own"]["fields"] and "BATCH_SIZE" not in ex["own"]["fields"],
          "negative (issue #122): под набором сборки нет умолчаний каравана — поля, которого сборка не держит, нет и в запуске (не «1» и не 1024)")
    check(ex["draft"] == {"exact": True, "temperature": "1.0", "topK": "040", "cache": "", "metrics": None, "values": {"temperature": 0.7},
                          "skipped": [["temperature", "launchSetOnFields"]]},
          f"черновик из набора сборки на полях (правка температуры) — тоже точный: её поля целиком своими словами (TEMPERATURE «1.0», TOP_K «040»), "
          f"пустой переключатель пуст, умолчаний каравана нет; #651 R1: правка — значение, оно названо и не уходит на ID на полях (получено {ex['draft']})")
    check(ex["same"] == "1.0",
          f"issue #128: правка на то же значение (1 — это «1.0») — не перемена: слово сборки остаётся (получено {ex['same']!r})")
    check(ex["portable"] == {"exact": False, "metrics": "1", "thinking": "1", "cache": "1", "parallel": "1", "temperature": None, "topK": None,
                             "values": {"temperature": 0.2, "prompt-cache": True, "top-k": 40},
                             "skipped": [["temperature", "launchSetOnFields"], ["prompt-cache", "launchSetOnFields"], ["top-k", "launchSetOnFields"]]},
          f"negative: набор значений (сохранённый) стоит поверх умолчаний каравана — порядок docs/launch-settings.md; своих полей у него нет, и "
          f"на ID на полях его значения названы и не пишутся в поля (#651 R1) (получено {ex['portable']})")
    hv = ex["hovers"]
    check(hv["cell:c22007"] == "From assembly c22007: more fields of the assembly: 5" and "Prompt cache" not in hv["cell:c22007"],
          f"issue #122: подсказка набора сборки на полях называет, сколько полей сборки он несёт (#651: сборка на полях значений не называет — "
          f"все её 5 непустых полей); о переключателе, оставленном движку, — ни слова (получено {hv['cell:c22007']!r})")
    check(hv["set:cool"].endswith(" · the rest: the caravan's defaults"),
          f"issue #122: подсказка набора значений говорит, что остальное — умолчания каравана: ничего не добавляется молча (получено {hv['set:cool']!r})")
    check("the rest" not in hv["defaults"] and "more fields" not in hv["defaults"],
          f"negative: карточка умолчаний каравана и есть они — хвоста нет (получено {hv['defaults']!r})")
    print("метка набора, из которого взят запуск (issue #205):")
    sm = got["setMark"]
    check(sm["fromSet"] == {"id": "cool", "name": "cool"},
          f"запуск из сохранённого набора несёт его метку: id и живое имя набора (получено {sm['fromSet']})")
    check(sm["fromDefaults"] is None and sm["fromCell"] is None and sm["fromDraft"] is None,
          "negative: умолчания каравана, снимок настроек сборки и черновик (даже сделанный из набора) — не сохранённый набор: метки нет, "
          "и прежняя метка ячейки остаётся при ней (получено "
          f"{[sm['fromDefaults'], sm['fromCell'], sm['fromDraft']]})")
    check(sm["locked"] == {"id": "cool", "name": "cool"},
          f"фиксация запоминает метку набора на момент взятия: запуск фиксированной сборки несёт её (получено {sm['locked']})")
    check(sm["renamed"] == {"id": "cool", "name": "Renamed"},
          f"переименование набора метку не ломает: id — факт, имя берётся из живого набора (получено {sm['renamed']})")
    check(sm["deleted"] is None,
          "negative: набор удалён — страница его больше не держит, метка ничего не называет: выдуманного имени нет")
    check(got["setMarkMaker"] == {"id": "mk", "name": ""},
          f"сохранённый набор производителя — тоже набор: метка есть, имя может быть пустым (его называют значения, как карточку) (получено {got['setMarkMaker']})")
    check(mk["mark"] is None,
          "negative: числа производителя без сохранённого набора за ними — не набор: метки нет")
    check(got["planGoes"] == {"on": False, "params": "set:cool"}, "план, положенный для запуска, уходит, когда запуск меняется: он был для другой ячейки")
    check(got["otherPlanStays"] == {"on": True, "cellId": "c22011", "params": "cell:c22011"}, "negative: план другой ячейки остаётся")
    check(got["busy"] == {"quant": Q4, "engine": "E1", "whole": True, "on": True, "busy": True, "log": [], "emptyShown": False},
          "пока запуск запускается, сборка не меняется — ни другим квантом, нажатым или перенесённым на путь, ни снятием этого, ни «✕»; кнопки «✕» и нет; "
          "defect-history: перенесённая карточка меняла запуск и снимала план, который старт ещё выполнял")
    check(got["busyEmpty"] == {"during": False, "after": True},
          f"«✕ Убрать выбор» — только пока сборку можно менять: идёт старт — кнопки нет; старт кончился — снова есть (получено {got['busyEmpty']})")
    m = got["emptied"]
    check(m["picked"]["quant"] == "" and m["owns"] is False and m["launch"] is None and m["server"] is None and not m["movable"] and m["step"] == "quant",
          "квант нажат ещё раз — шаг пуст, груза нет, ключ сборки больше ничего не называет, сцена на квантах")
    check(got["nodeKeeps"] == {"picked": {"engine": "E1", "quant": "", "params": ""}, "step": "engine", "log": [["redraw"]]},
          f"занятый шаг нажат, пока запуск собирается, — сцена на нём; negative: шаг не освобождён (это делает «✕») (получено {got['nodeKeeps']})")
    check(got["xEmpties"]["picked"] == {"engine": "", "quant": "", "params": ""} and got["xEmpties"]["step"] == "engine" and got["xEmpties"]["log"] == [["redraw"]],
          "«✕» движка освобождает шаг; без движка нет и набора; сцена на движках")


def section_laid(got):
    print("место (issue #104, issue #100):")
    lk, rd, sm, rl = got["laid"]["locked"], got["laid"]["ready"], got["laid"]["small"], got["laid"]["released"]
    check(lk["place"][3] == "next" and lk["place"][4] == "drag onto a lane" and lk["next"] == ["place"] and lk["phase"] == "locked" and lk["power"] == "place" and lk["hint"] is None,
          f"зафиксирована, плана нет: место — следующий шаг, «перетащите на дорожку»; питание просит дорожку; подсказки плана нет (получено {lk})")
    check(lk["estimate"] == ["known", "≈31.0\u00a0GiB on GPU 1 + ≈41.0\u00a0GiB in RAM"], f"оценка — карта и RAM, не одна карта (issue #100) (получено {lk['estimate']})")
    check(rd["place"][3] == "done" and rd["place"][4] == "GPU 1 · RAM" and rd["place"][1] == "⟦done⟧" and rd["phase"] == "ready" and rd["power"] == "ready" and rd["hint"] == "pathPlaceReadyHint",
          f"план кладёт, место держит: шаг места сделан и называет дорожки, строка — «готово», питание готово, подсказка — включить «Питание» (получено {rd})")
    check(sm["place"][3] == "bad" and sm["place"][1] == "⟦error⟧" and sm["place"][4] == "GPU 0 · too small" and sm["phase"] == "nofit" and sm["power"] == "room"
          and sm["hint"] == "pathPlaceNoFitHint" and sm["estimate"] == ["known", "needs ≈72.0\u00a0GiB"],
          f"план кладёт, место не держит: шаг места красный с ✕, строка — «не помещается», питание — «туда не влезет», оценка — сколько нужно (получено {sm})")
    check(rl["place"][4] == "after the lock" and rl["estimate"] == ["none", "known once it is locked"] and rl["phase"] in ("building", "assembled"),
          f"negative: снята фиксация — места нет, оценка ждёт фиксации, а не рисует нули (получено {rl})")
    check(rd["waits"] == ["power:power"] and lk["waits"] == [] and sm["waits"] == [] and rl["waits"] == [] and got["waitsAssembled"] == ["fix:fix"],
          f"«Готово» помечает тумблер «Питание» как то, что ждёт оператора (issue #133), «Собрано» — «Зафиксировать сборку»; negative: пока плана "
          f"нет (ждёт место), место не держит, фиксация снята — ни один тумблер не помечен (получено {[lk['waits'], rd['waits'], sm['waits'], rl['waits'], got['waitsAssembled']]})")


def section_carry(got):
    print("перенос карточки:")
    check(got["carrySlop"] == {"carrying": False, "ghosts": 0, "busy": False}, "negative: сдвиг меньше порога — ещё нажатие")
    co = got["carryOver"]
    check(co["carrying"] and co["kind"] == "engine" and co["rail"] == ["is-over"] and co["lifted"] == ["is-lifted"] and co["busy"],
          "мышью — карточка в руке: путь подсвечен под указателем, карточка в сцене отступила, доска не перерисует под рукой")
    check(co["ghost"] == {"cls": ["machine-build-ghost"], "t": None, "hidden": "true", "at": "translate(98px, 10px)", "width": "150px"},
          f"под указателем — копия карточки, там, где её взяли, без своего data-t и скрыта от чтения экрана (получено {co['ghost']})")
    c = got["carried"]
    check(c["picked"] == "E1" and c["step"] == "quant" and not c["carrying"] and c["kind"] is None and c["rail"] == [] and c["lifted"] == [] and c["ghostGone"] and not c["busy"]
          and c["log"] == [["redraw"]],
          "отпущена над путём — поставлена, сцена на следующем шаге; копия и подсветка сняты; negative: клик в конце переноса не второе нажатие (иначе снял бы её)")
    check(got["sameAgain"] == {"picked": "E1", "log": []}, "negative: карточка, что уже стоит на месте, перенесена снова — ничего не меняется и не перерисовано")
    check(got["offPath"] == {"quant": "", "log": []}, "negative: отпущена не над путём — ничего")
    check(got["dimCarry"] == {"engine": "E1", "quant": "", "carrying": False, "ghosts": 3, "log": []},
          f"negative: тусклую не берут в руку — и новой копии нет (три — от трёх прежних переносов) (получено {got['dimCarry']})")
    check(got["sideways"] == {"busy": True, "carrying": True, "ghosts": 4} and got["sidewaysEnd"] == {"quant": "", "busy": False, "log": []},
          f"мышью вбок — тоже перенос: полки, которую тянули вбок, больше нет, сетка не едет; отпущена не над путём — ничего, и клик после — не нажатие "
          f"(получено {got['sideways']}, {got['sidewaysEnd']})")
    fs = got["fingerSwipe"]
    check(fs == {"carry": None, "busy": False, "ghosts": 4}, f"палец — прокрутка сцены браузером: сборка отпускает нажатие, копии нет (получено {fs})")
    check(got["fingerPress"]["quant"] == Q4, "negative: после свайпа пальцем следующее нажатие — нажатие")
    k = got["cancelled"]
    check(k["during"] == {"carrying": True, "ghosts": 1} and not k["carrying"] and k["rail"] == [] and k["lifted"] == [] and k["ghostGone"] and k["carry"] is None
          and k["step"] == "quant" and k["picked"] == "",
          "перенос, который забрал браузер, ничего не оставляет; defect-history: прежде такой перенос глушил все клики сборки до следующего нажатия на карточку")


def section_stage(got):
    print("сцена и живой патч:")
    check((got["scroll"]["same"], got["scroll"]["other"]) == (120, 0), f"тот же узел — сцена там, куда её пролистали; другой узел — сцена с начала (получено {got['scroll']})")
    check(got["scroll"]["list"] == [90, 0], f"#652: у настроек сборки крутится свой список: тот же узел — он на месте, другой — с начала (получено {got['scroll']['list']})")
    check(got["scroll"]["power"] == [70, 0], f"#676: и у шага «Питание» — список под строкой фактов: тот же узел — он на месте, другой — с начала (получено {got['scroll']['power']})")
    wd = got["wide"]
    check(wd == {"log": [], "drawn": [[], []], "same": True, "widen": False},
          f"кнопки ⤢ нет (#497): блок её не рисует, нажатие на её прежнем месте ничего не перерисовывает и ничего не меняет (получено {wd})")
    check(got["mounted"] is None, "negative: страницы без блока — mounted ничего не делает и не падает")
    check(got["patchSame"] == 0, "живой патч без перемен ничего не пишет")
    check(got["patchPath"] == {"writes": ["path"], "bound": 1, "nodesTop": 33, "nodesLeft": 75, "settled": ["path"]},
          f"сменилось слово пути — переписан путь, и только он: сцену с панелью настроек не пишут под рукой; комната узлов, пролистанная "
          f"оператором, осталась на месте (получено {got['patchPath']})")
    check(got["patchStage"]["writes"] == ["stage"] and got["patchStage"]["scroll"] == 77 and got["patchStage"]["bound"] == 1,
          f"сменилось содержимое сцены того же узла — переписана сцена, прокрутка сохранена (получено {got['patchStage']})")
    check([got["patchPath"]["settled"], got["patchWhole"]["settled"], got["patchStage"]["settled"]] == [["path"], ["section"], []],
          "#753: каждый записанный путь — один или со всем блоком — отдан движению тумблеров: плашка едет от прежнего места, мигание идёт дальше; "
          "negative: переписана одна сцена, тумблеров в ней нет — движению отдавать нечего")
    held = {"keyboard": "cell-details-more", "list": [False, "true"], "rows": ["r1"]}
    check(got["patchHeld"] == {"path": held, "stage": held, "whole": held, "laid": held},
          f"#764: блок переписан — путь, сцена, целиком или на месте, — а меню «⋯» сборки стоит открытым, клавиатура на нём, раскрытые человеком запросы раскрыты; negative: нераскрытый не раскрылся (получено {got['patchHeld']})")
    laid = got["settingsLaid"]
    check((laid["stage"], laid["box"], laid["keyboard"], laid["value"], laid["scroll"], laid["bound"]) == (True, True, True, "8192", [41, 41], 1),
          f"#752: доска переписала шаг «Настройки», пока человек печатает: поле, клавиатура, набранное и место списка — те же, ни одного нового элемента (получено {laid})")
    check((got["settingsSaid"]["box"], got["settingsSaid"]["value"]) == (True, "16384"), f"и число, которое сохранил другой, встаёт в то же поле (получено {got['settingsSaid']})")
    check((got["settingsWhole"]["stage"], got["settingsWhole"]["scroll"], got["settingsWhole"]["before"]) == (False, [41, 41], 0),
          f"#652, #750: блок записан целиком — список настроек возвращается туда, куда его пролистали, и только когда вторая половина вернулась в него (получено {got['settingsWhole']})")
    check((got["settingsLeft"]["stage"], got["settingsLeft"]["value"]) == (False, None), f"negative: открыли другой узел — сцена новая (получено {got['settingsLeft']})")
    check([got["powerSaid"], got["powerLeft"]] == [[52, 52], [52, 0]],
          f"#676: журнал и разговор шага «Питание» после записи доски стоят там, где их читали; negative: другой шаг — с начала (получено {[got['powerSaid'], got['powerLeft']]})")
    check(got["patchTyped"] == {"writes": ["stage"], "focused": 1, "caret": [5, 5]},
          "в сцене стоит поле комментария с клавиатурой — переписанная сцена живого патча вернула ему и клавиатуру, и место каретки "
          "(побитие доски не рвёт набранное) (получено {got['patchTyped']})")
    check(got["patchTrust"] == {"writes": ["stage"], "focused": 1},
          f"#703: живой патч пишет сцену заново под клавиатурой на «Доверять коду модели» — новая кнопка получает клавиатуру (получено {got['patchTrust']})")
    check(got["patchSameBuild"] == [[41, ["focus true"]], 0, 0],
          "#750: блок той же сборки записан целиком (другой человек сменил ей имя) — список настроек стоит, где стоял, каретка в поле второй половины; "
          f"negative: другая сборка и другой шаг начинаются сверху (получено {got['patchSameBuild']})")
    check(got["patchWhole"] == {"writes": ["section"], "nodesTop": 51, "nodesLeft": 75, "held": [['[data-build-nodes] [data-build-step][data-build-step="quant"]', ["section"]]],
                                "settled": ["section"]},
          f"negative: сменился тег самого блока (фиксация) — блок переписан целиком, и комната узлов того же пути стоит, где её оставил оператор, "
          f"а не у верха; узел, что держал клавиатуру, держит её снова (#703) (получено {got['patchWhole']})")


def section_life(got):
    print("созданная ячейка, другая модель, наборы, правила:")
    st = got["made"]
    check(st == {"picked": {"engine": "", "quant": "", "params": ""}, "launch": None, "server": None, "owns": False, "model": "Zeta-GGUF", "host": "box", "step": "engine"},
          "старт создал ячейку — у неё своя строка и своё имя, шаги пусты для следующего, сцена снова на движках, модель та же; "
          "negative: ключ сборки больше ничего не называет — второй Start создал бы вторую ячейку")
    check(got["otherModel"] == {"picked": {"engine": "", "quant": "", "params": ""}, "model": "Alpha", "step": "engine"},
          "другая модель — выбранное для прежней не переносится, сцена с начала")
    check(got["noFiles"] == {"engines": ["The library holds no file of this model."], "quants": ["The library holds no file of this model."]},
          "у модели нет файлов в библиотеке — об этом сказано на обоих шагах, движки остаются видны")
    check(got["engineNotes"] == [["E1", "ok", "E1 · My llama v1.1.1 · not marked\nRuns on the GPU"],
                                 ["E3", "dim", "E3 · Basalt 0.8.0 · not marked · Launch is not connected\nA group of my own"],
                                 ["E4", "ok", "E4 · Strata v0.2.33 · not marked"],
                                 ["E2", "ok", "E2 · vLLM 0.30.0 · not marked · not on box"]],
          "issue #52 и #720: подсказка айдишника — номер, имя движка, как его назвал владелец в каталоге, версия и пометка владельца с новой строки; "
          "negative: без пометки — только имя и айдишник, причина отказа остаётся рядом "
          f"(получено {got['engineNotes']})")
    check(got["engineNames"] == [["llama-server", "🦙 My llama", ["E1"]], ["basalt", "Basalt", ["E3"]], ["strata", "Strata", ["E4"]], ["vllm", "⚡ vLLM", ["E2"]]],
          "issue #720 и #748: на плитке — значок движка реестра и имя движка из каталога (своё имя владельца первым, иначе слово реестра); "
          f"negative: у движка без значка перед именем нет ни знака, ни пустого места (получено {got['engineNames']})")
    fl = got["failed"]
    check(fl["read"] == "failed" and fl["words"] == ["The saved sets could not be read."] and fl["cards"] == ["maker", "defaults", "cell:c22011", "cell:c3f9a02b1", "draft"],
          f"наборы не прочитались — сказано рядом с настройками ячеек; negative: сетка с одними ячейками не читается как «наборов нет» (получено {fl})")
    check(fl["maker"] == ["dim", "Recommended by the maker: The saved sets could not be read."],
          f"#752: и плитка производителя говорит, что наборы не прочитаны; negative: «ничего не рекомендует» не сказано — этого никто не знает (получено {fl['maker']})")
    check(got["noSets"] == ["Saved sets that could not be read, left out: 2."],
          f"наборы прочитаны, у движка ничего нет — тогда и только тогда «нет»; непрочитанные строки названы и здесь (получено {got['noSets']})")
    check(got["strataReading"] == ["Reading the saved sets…"] and got["strataFailed"] == ["The saved sets could not be read."],
          f"negative: наборы читаются или не прочитались — «нет» не сказано, сказано, что с ними (получено {got['strataReading']}, {got['strataFailed']})")
    check(got["nextStep"] == ["engine", "quant", "engine", "params", "params"],
          f"следующий шаг — первая недостающая часть, движок или квант, а когда обе на местах — настройки (получено {got['nextStep']})")
    check(got["gesture"] == ["carry", ""], f"жест: мышь несёт карточку, палец — прокрутка сцены браузером (получено {got['gesture']})")
    check(got["offered"] == [True, False, False, False, True], "мастер предлагает раннер; negative: клон голоса, свой движок, пустота")
    check(got["fieldsOfSet"] == {"TEMPERATURE": "0.2", "CACHE_PROMPT": "1", "CONTEXT_SHIFT": "0", "TOP_K": "40"}, "false — это «0», а не пропуск")
    check(got["setting"] == [["CTX_SIZE", True], ["TEMPERATURE", True], ["RUNNER", False], ["MODEL_FILE", False], ["MMPROJ_FILE", False], ["DEVICE", False], ["ENV", False],
                             ["FIT", False], ["MODEL_NAME", False], ["MAIN_GPU", False], ["SPLIT_MODE", False]],
          "что берётся из настроек ячейки; negative: движок, файлы, место, имя, ведущая карта и разрез слоёв — нет")


def section_unlock(got):
    print("разблокировка остановленной конфигурации (issue #49):")
    u = got["unlock"]
    q8 = "Zeta-GGUF/unsloth/Q8_0/zeta-Q8_0.gguf"
    check(u["releasable"] and u["lockedStage"],
          "замок остановленной сборки снимается: переключатель живой; сборка нарисована в блоке своим путём и сценой (issue #104, этап 2)")
    check(u["released"] and u["picked"] == {"engine": "E1", "quant": q8, "params": "cell:c22011"} and u["stage"] == "params" and not u["cellState"],
          f"снятие фиксации кладёт сохранённую конфигурацию в новую сборку её же набором «Из сборки …» (#752: черновик — только изменённое): шаги заняты, "
          f"сцена на настройках (получено {u['picked']}, {u['stage']})")
    check(u["draftFields"] == {"CTX_SIZE": "65536", "PARALLEL": "2", "TEMPERATURE": "0.6"},
          f"настройки ячейки — в наборе словами конфига, без имени, файлов и места (получено {u['draftFields']})")
    check(u["configIntact"], "сохранённая конфигурация не потеряна: снятие фиксации её не трогает")
    check(u["runningLocked"] and u["runningRefused"],
          "negative: у работающей ячейки замок закрыт, нажатие ничего не делает — её конфигурация работает")


def section_follows_pick(got):
    print("сборка на показе выбирает свою модель в списке (issue #152):")
    f = got["followsPick"]
    q4 = "Zeta-GGUF/unsloth/Q4_K_M/zeta-Q4_K_M.gguf"
    check(f["draft"]["engine"] == "E1" and f["draft"]["quant"] == q4, f"черновик Zeta-GGUF собран: движок и квант (получено {f['draft']})")
    check(f["same"] == ["Zeta-GGUF", f["draft"], "c22011"],
          f"сборка выбранной модели: выбор модели тот же, черновик цел, на показе — она (получено {f['same']})")
    check(f["other"] == ["Gemma-GGUF", {"engine": "", "quant": "", "params": ""}, "Gemma-GGUF", "c22021", "power", ["like", "asr", "zet"]],
          "сборка другой модели: в списке выбрана её модель, черновик прежней ушёл, как при нажатии другой строки, сборщик — за новой моделью, "
          f"на показе — она, на узле «Питание»; фильтры, работа и слова оператора не тронуты (получено {f['other']})")
    check(f["kept"] == "c22021", f"рисунок после — follow страницы и блок новой модели — сборку на показе не отпускает (получено {f['kept']!r})")
    check(f["none"] == ["", "", "c22050"],
          f"сборка, у модели которой нет строки в списке: ничего не выбрано — ни одна строка не в рамке за другую модель; на показе — она (получено {f['none']})")
    check(f["unsaid"] == "Zeta-GGUF" and f["untold"] == "Zeta-GGUF",
          "negative: ячейка без слова о модели и ячейка, о которой доска ещё не сказала (только что сделанная стартом), выбор модели не двигают — "
          "«не известно» не значит «нет строки»")
    check(f["back"] == ["Zeta-GGUF", ""], f"negative: ключ сборщика и пустота показывают собираемый запуск и выбор модели не трогают (получено {f['back']})")
    check(f["starting"] == ["Zeta-GGUF", "c22021"],
          f"negative: пока идёт старт собираемого запуска, выбор модели как был — сделанная им ячейка покажется под своей моделью (получено {f['starting']})")
    check(f["pressed"] == ["Gemma-GGUF", "c22021"], f"нажатие на строку у полос (слушатель сборщика) выбирает модель сборки (получено {f['pressed']})")
    check(f["link"] == [True, "Gemma-GGUF", "c22021", "power"],
          f"ссылка на сборку до первого рисунка сборщика выбирает её модель по ячейкам, о которых доска только что сказала (получено {f['link']})")
    check(f["blind"] == "", "negative: без этих ячеек сборщик, ничего не рисовавший, модель не выбирает — ячейки ссылки нужны")
    a = got["linkAbsent"]
    gone = ["absent", "No such assembly here", "Box has no assembly cdead0001. It may have been deleted.", 6]
    none = ["none", "No model picked", "", 6]   # the word alone: its hint is gone (#676)
    check(a["model"][:2] == [gone, gone] and a["assembly"][:2] == [gone, gone],
          "#652: ссылка на сборку, которой на машине нет, — строка состояния говорит об этом вместо «модель не выбрана», остальные шаги закрыты, как и были; "
          f"показ сборщика (пусто или его ключ) выбором не считается (получено {a})")
    check(a["model"][2][:2] == ["building", "Building"] and a["model"][3] == none and a["assembly"][2:] == ["c22050", none],
          f"#652: выбрана модель или показана сборка — слова ушли; выбор снят — «модель не выбрана», слова не возвращаются (получено {a})")


def section_distinct(got):
    print("одна карточка на набор (живая страница, 2026-11-15):")
    d = got["distinct"]
    check(d == [["cell:c1", "Q5_K_M"], ["cell:c3", "Q5_K_M"], ["cell:c4", "Q5_K_M"], ["cell:c6", "Q5_K_M"]],
          f"сборка, чьи поля повторяют другую, — не вторая карточка (c2); сборка, чьи значения уже говорит карточка выше (набор cool), без своих полей, — "
          f"та карточка (c5); negative: сборки со своими полями сверх тех же значений остаются карточками (c4, c6) (получено {d})")
    names = got["distinctNames"]
    check(names == [f"From assembly Q5_K_M · {cell}" for cell in ("c1", "c3", "c4", "c6")],
          f"#752: наборы сборок одного кванта читаются по-разному: номер сборки стоит в имени каждого, и у тех, чьи значения одинаковы (c3, c4) (получено {names})")
    check(got["setKey"] == [True, False], "набор узнаётся по значениям в одном порядке; negative: другие значения — другой набор")
    check(got["distinctWired"] == ["cell:c22011", "cell:c3f9a02b1"],
          f"сцена шага настроек считает это сама: сборка с теми же полями на другом порту — не вторая карточка (negative: c5a5a5a5a не стоит рядом "
          f"с c22011; получено {got['distinctWired']})")


def section_cut_short(got):
    print("файл, обрезанный по заголовку, на шаге «Квант» (issue #155, часть 1):")
    c = got["cutShort"]
    whole = "the file is cut short: tensors its header lists lie past its end — fetch it again on /hf"
    check(c["bars"] == [["Q6_K", "7.0", "put", "ok"], ["F16", "cut short", "look", "dim"], ["BF16", "16.0", "put", "ok"]] and whole in c["title"],
          f"файл, тензоры которого по заголовку лежат за его концом: под столбиком «обрезан», в подсказке — что скачать заново; "
          f"negative: файл, чей заголовок говорит, что тензоры в нём, и файл, заголовка которого никто не прочёл (не проверен), — обычные "
          f"столбики; ряд — от худшего к лучшему (issue #263): Q6_K, затем F16 и BF16 одной глубины в порядке библиотеки (получено {c['bars']}, {c['title']})")
    check(c["picked"] == "" and c["pick"] is False,
          f"обрезанный не ставится ни нажатием, ни `pick`: его столбик только показывает файл, в руку его не берут (получено {c})")


def section_load_failed(got):
    print("файл, который в прошлый раз не загрузился на этой машине с этим движком, на шаге «Квант» (issue #155, часть 2):")
    c = got["loadFailed"]
    tried = "Deep-GGUF/x/F16/deep-F16.gguf"
    short = "did not load last time: wrong number of tensors (llama.cpp b12854, 11/16)"
    whole = (short + ". The log said: “llama_model_load: error loading model: done_getting_tensors: wrong number of tensors”")
    check(c["bars"] == [["F16", "1.1", "put", "failed"], ["BF16", "16.0", "put", "ok"]] and c["mark"] == [short, "!"] and whole in c["title"],
          f"с выбранным llama.cpp у файла состояние «failed» и «!» под столбиком: в подсказке знака — причина, движок с версией в работе (#429) и день, "
          f"в подсказке столбика — ещё и строка журнала; "
          f"negative: файл, который здесь не пробовали, — обычный столбик, и «!» один (получено {c['bars']}, {c['mark']}, {c['title']})")
    check(c["picked"] == tried and c["on"] is not None and c["on"][1] == "on",
          f"и его всё же берут: нажатие ставит его — оператор пробует его сознательно (получено {c['picked']}, {c['on']})")
    check(c["launch"] == {"state": "failed", "error": "wrong number of tensors", "engine": "llama.cpp", "version": "b12854",
                          "at": 1794830400, "line": "llama_model_load: error loading model: done_getting_tensors: wrong number of tensors"},
          f"сборка запуска несёт вердикт своего кванта — вопрос запуска назовёт ошибку (получено {c['launch']})")
    check(c["noEngine"] == c["strata"] == [[["F16", "1.1", "put", "ok"], ["BF16", "16.0", "put", "ok"]], False],
          f"negative: без движка — загрузки, о которой говорить, нет; с другим движком (Strata) отказ llama.cpp не его — обычные столбики без «!» "
          f"(получено {c['noEngine']}, {c['strata']})")


def section_lack(got):
    print("сохранённая сборка, файла модели которой нет в библиотеке (issue #149):")
    lack = got["cells"]["lack"]
    gone_words = "the library has no file of this model — fetch it on /hf first"
    check(lack["gone"] == [["⟦error⟧", False, "bad", "Q8_0 · not in the library"], "standing", gone_words,
                           ["stopped", "", "Stopped", gone_words]],
          f"остановленная сборка, файла которой нет: узел «Квант» с ✕ говорит «нет в библиотеке», «Питание» не «готово к пуску», а стоит с "
          f"причиной, и строка состояния говорит её — до пуска, а не после «the controller has no …» (получено {lack['gone']})")
    check(lack["goneLaid"][1:3] == ["standing", gone_words] and lack["goneLaid"][0][2] == "bad",
          f"и план, который кладёт её туда, где она помещается, старта не даёт (получено {lack['goneLaid']})")
    check(lack["wholeLaid"][1] == "ready" and lack["whole"][1] == "ready" and lack["whole"][0] == ["⟦done⟧", False, "done", "Q8_0"],
          f"negative: файл в библиотеке — «готово к пуску», и с планом, и без; квант без ✕ (получено {lack['whole']}, {lack['wholeLaid']})")
    check(lack["running"][1] == "running" and lack["running"][0] == ["⟦done⟧", False, "done", "Q8_0"],
          f"negative: работающая сборка с тем же вердиктом — работает, её квант не помечен: модель уже в памяти (получено {lack['running']})")
    copy = got["cells"]["copy"]
    check(copy["said"][0] == ["", False, "open", "Q8_0 · copy on the machine"] and copy["said"][1] == "ready" and copy["dim"] and copy["launch"],
          f"issue #170: файла нет в библиотеке, но копия лежит на машине, которая держит ячейку, — узел «Квант» говорит «копия на машине» тускло, без ✕, "
          f"«Питание» — «готово к пуску», и пуск предлагается: скаут читает свою копию, а не идёт в библиотеку (получено {copy['said']}, {copy['dim']}, "
          f"{copy['launch']})")
    failed = got["cells"]["failed"]
    short = "did not load last time: wrong number of tensors (llama.cpp b12854, 11/16)"
    check(failed["tried"][0] == ["", False, "open", f"Q8_0 · {short}"] and failed["tried"][1] == "ready" and failed["dim"] == [True, False],
          f"issue #155: сборка файла, который в прошлый раз не загрузился с её движком, говорит это на узле «Квант» — тускло (is-dim), без ✕ и "
          f"без ✓; «Питание» — «готово к пуску»: запуск остаётся, он спросит, назвав ошибку; negative: файл, которого нет, — ✕, не тускло "
          f"(получено {failed['tried']}, {failed['dim']})")
    check(failed["triedLaid"][1] == "ready" and failed["triedLaid"][0][2] == "open",
          f"и план, который кладёт её туда, где она помещается, запуск даёт (получено {failed['triedLaid']})")
    check(failed["running"][1] == "running" and failed["running"][0] == ["⟦done⟧", False, "done", "Q8_0"],
          f"negative: работающая сборка с тем же вердиктом — работает, её квант не помечен (получено {failed['running']})")


def section_waits(got):
    print("на «Готово» путь сам листается к тумблеру, который ждёт оператора (issue #133):")
    w = got["waitsReveal"]
    check(w["steps"][1] == ["ready: the power in sight, the place beside it", True, 79, True, True] and w["before"] == [500, 533] and w["after"] == [457, 490],
          f"живой случай заявки: комната 304–490, «Питание» 500–533 при прокрутке 36 — после отрисовки «Готово» комната на 79, тумблер 457–490 "
          f"целиком виден, «4 · Место», показанное в сцене, видно рядом (получено {w['steps'][1]}, {w['before']} → {w['after']})")
    check(w["steps"][0] == ["locked: the place in sight", True, 42, True, False],
          f"negative: зафиксировано, плана нет — ждёт место, тумблер «Питание» не тянут в комнату (получено {w['steps'][0]})")
    check(w["steps"][2] == ["ready, drawn again", False, 79, True, True] and w["steps"][3] == ["ready, the operator's scroll kept", False, 0, False, False],
          f"negative: то же «Готово», нарисованное снова, комнату не трогает; прокрученную оператором — тоже (получено {w['steps'][2:4]})")
    check(w["steps"][4] == ["the model shown while the power waits", True, 0, True, False]
          and w["steps"][6] == ["the place shown while the engine is next", False, 100, True, False],
          f"negative: узел, показанный в сцене, не уводят из вида ради того, что ждёт: «Модель» и «Питание» в комнату вместе не входят — видна "
          f"«Модель»; «Место», нажатое до выбора движка, и следующий шаг «Движок» вместе не входят — комната стоит, где стояла (получено "
          f"{[w['steps'][4], w['steps'][6]]})")
    check(w["steps"][5] == ["assembled: the lock in sight beside the settings", True, 4, True, True],
          f"«Собрано»: тумблер фиксации, ушедший под край на 4 px, виден рядом с настройками (получено {w['steps'][5]})")


def section_parts_missing(got):
    print("недокачанный квант на шаге «Квант» (issue #136):")
    m = got["partsMissing"]
    whole = "Deep-GGUF/mrfakename/Q8_0/deep-Q8_0-00001-of-00010.gguf"
    bars = [["Q4_K_M", "", "put", "ok"], ["Q8_0", "473.1", "put", "ok"], ["Q8_K_XL", "1 of 9", "look", "dim"]]
    said = "1 of 9 parts in the library — fetch the rest on /hf first"
    check(m["bars"] == bars and said in m["title"],
          f"квант, у которого в библиотеке 1 часть из 9: под столбиком «1 of 9» вместо веса, в подсказке — сколько частей и где докачать, нажатие "
          f"только показывает файл, в руку его не берут; negative: целый квант из 10 частей и квант, части которого строка не считает (не известно "
          f"— не значит «не хватает»), берутся, и у несчитанного нет цифры; ряд — от худшего к лучшему (issue #263): Q4_K_M, Q8_0, затем Q8_K_XL "
          f"(получено {m['bars']}, {m['title']})")
    check(m["press"] == {"picked": "", "step": "quant", "log": []} and m["pick"] is False,
          f"нажатие на недокачанный квант ничего не ставит и не перерисовывает, `pick` его отказывает — до фиксации и места дело не дойдёт "
          f"(получено {m['press']}, pick {m['pick']})")
    check(m["vllm"][0] == bars and said in m["vllm"][1],
          "issue #720: под другим айдишником (vLLM) столбики те же и говорят только о частях — ни один движок не отвергает файл по виду "
          f"(получено {m['vllm']})")
    check(m["whole"] == whole, "negative: целый квант рядом с ним ставится как прежде")
    check(m["hover"] == ["mrfakename/Q8_0 · 473.1 GiB", "unsloth/Q8_K_XL · 1 of 9 parts in the library — size not known", "bartowski/Q4_K_M · size not known"]
          and m["verdicts"] == [False, True, False],
          f"один факт в одном месте: подсказка размера в списке моделей и карточки читают один вердикт сборки (MachineModels.build `partsMissing`) "
          f"— те же части; negative: несчитанные части — «размер неизвестен», а не «не хватает» (получено {m['hover']}, {m['verdicts']})")


def section_reveal(got):
    print("низкий блок: узел в поле зрения комнаты узлов, список сверху вниз (владелец, 2026-11-15, заметка 2636 к #104):")
    r = got["reveal"]
    check(r["phone"] == [True, 340, 0, False, 400, 0], "The phone strip shows the opened step, keeps a manual turn, and follows the keyboard.")
    check(r["steps"] == [["place below", True, 60], ["same again, the operator's scroll kept", False, 0],
                         ["quant above, the nodes before it kept above it", True, 0], ["model above", True, 0],
                         ["none shown, the next one", False, 0], ["one in sight already", False, 0],
                         ["the same path drawn again, its room carried", False, 142],
                         ["the window resized, the operator's scroll kept", False, 40], ["another model, its draft from the top", False, 0],
                         ["another assembly's node", True, 150], ["back to the draft, from the top", False, 0],
                         ["another assembly, the room left at its end", True, 60], ["no room on the page", False, 60],
                         ["the keyboard on a hidden node", None, 150], ["the keyboard elsewhere", None, 150],
                         ["the keyboard on the power, its whole row", None, 162]],
          f"показанный узел (иначе следующий шаг) приводится в поле зрения своей комнаты, только когда его не видно, и так низко, как комната его "
          f"держит: над ним — столько прежних узлов, сколько влезает (квант сверху — комната в самом верху, а не квант у верхнего края); другой путь — "
          f"черновик другой модели, другая сборка, возврат к черновику — стоит с верха (комнату прежнего пути ставят наверх до того, как страница "
          f"прочтёт, где она стояла, `leaveRoom`); тот же путь, нарисованный заново, стоит где стоял; negative: тот же узел снова не листает комнату, "
          f"пролистанную оператором, и смена размера окна её не трогает; страница без комнаты, фокус вне узлов — ничего (получено {r['steps']})")
    check(r["steps"][8] == ["another model, its draft from the top", False, 0],
          "живой случай владельца: черновик другой модели на шаге 1 не наследует комнату, пролистанную до конца прежним черновиком — «Модель» и "
          "«1 · Движок» видны сверху (негатив — мутант без круга черновика в ключе пути: комната остаётся внизу)")
    check(r["intoView"] == 0, "negative: scrollIntoView не зовётся — листается только комната узлов, страница не двигается")
    check(got["pressedRow"] == [98, 75, 75, 75],
          "issue #676: блок на «Питании» выше, чем на других шагах, и в низком окне нажатая строка уходила под край окна — страница сдвигается на недостающие "
          f"23 px; negative: строка на виду, шаг уже открыт, рисование без нажатия — страница стоит (получено {got['pressedRow']})")
    check(got["openedPath"] == {"row": [99, 0], "cut": [20, 20], "seen": [0, 0], "low": [0, 0], "drag": [0, 0], "letGo": [99, 0], "again": [99, 99, 133, 133], "none": [0, 0]},
          "сборку открыли в окне 1120 × 713, а путь стоит на 549–812 при крае 713: страница один раз сдвигается на недостающие 99 px, и весь путь, от «Модели»"
          " до «Питания», виден; место пути на другом шаге ниже самого пути — виден весь его кусок; прокрутил вверх и открыл ещё раз — путь снова в окне и дальше держится; negative:"
          " человек прокрутил страницу вверх, пришёл новый отчёт — страница стоит; путь и так виден, путь выше окна, сборку положили на дорожку, отпустили строку,"
          f" пути нет — страница стоит (получено {got['openedPath']})")
    kept = got["keptPath"]
    check(kept["says"] == [99, 133, 150, 150, 150, 150, 150],
          "issue #676, после «Стоп»: слова состояния опускают путь на 34 и 51 px — путь, что стоял в окне целиком, стоит целиком: страница сдвигается на недостающее;"
          f" negative: тот же отчёт ещё раз и состояние без слов (путь и так виден) — страница стоит (получено {kept['says']})")
    check(kept["byHand"] == [99, 87, 87, 87, 87, 87, 87] and kept["back"] == [99, 87, 87, 150, 159, 159],
          "negative: человек увёл часть пути из окна — страница его, что бы ни пришло, и после состояния, при котором путь виден целиком; вернул путь в окно сам —"
          f" он снова держится (получено {kept['byHand']}, {kept['back']})")
    check(kept["writes"] == [99, 99, 99, 99, 133, 133],
          f"поле, в котором пишут, важнее пути: страница осталась у поля, и это не рука человека — стал путь виден целиком, он снова держится (получено {kept['writes']})")
    check(kept["carried"] == [99, 99, 133, 133] and kept["dragged"] == [99, 99, 133, 133],
          f"negative: карточка или сборка в руке — страница под ней стоит; отпустили — путь снова целиком (получено {kept['carried']}, {kept['dragged']})")
    check(kept["nothing"] == [0, 0, 0, 0] and kept["draft"] == [0, 0, 31, 31],
          "negative: ничего не открыто, внизу стоит пустой путь, карта над ним выросла — страница стоит, иначе дорожки карт уходили из-под рук; у собираемого"
          f" запуска путь держится (получено {kept['nothing']}, {kept['draft']})")
    check(kept["low"] == [0, 0, 0, 0], f"negative: окно ниже пути — страница стоит, как и до правки (получено {kept['low']})")
    check(kept["inner"] == [13, 50, 50, 73, 73],
          f"путь прокручен в своём месте до конца: целым считается то, что его место показывает, и страница не прыгает к спрятанным шагам (получено {kept['inner']})")
    check(kept["lower"] == [99, 132, 166, 166] and kept["higher"] == [99, 87, 87, 132, 132],
          "окно стало ниже — путь держится целиком; стало выше и показало путь, который человек увёл, — с этой минуты он держится"
          f" (получено {kept['lower']}, {kept['higher']})")


def section_cells(got):
    print("сохранённая сборка в блоке (issue #104, этап 2):")
    c = got["cells"]
    check(c["shell"] == ["unsloth/Zeta-GGUF · Q8_0"],
          "блок сборки — её собственный: назван ею, по её номеру, в состоянии cell, с живыми цифрами (data-cell-details-live); ни о журнале, ни о "
          "настройках блок ничего не говорит: журнал читают, а форму настроек берут, когда они на странице (#676, #752)")
    check(c["stage"] == ["power", True], "открывается сразу на узле «Питание» — что она делает и её разговор (issue #676); сцена — с правилами панелей (cw)")
    check(c["phase"] == ["running", "on", "Running", None] and c["switches"] == ["locked", "running"],
          "строка состояния — с её тумблера питания: работает, зелёная лампа без повторной подсказки; замок закрыт, питание — «работает»")
    check(c["steps"] == [["model", "", False, "done", "Zeta-GGUF"], ["engine", "⟦done⟧", False, "done", "🦙 llama.cpp"],
                         ["quant", "⟦done⟧", False, "done", "Q8_0"], ["params", "⟦done⟧", False, "done", "parallel 2 · ctx 65536"],
                         ["place", "⟦done⟧", False, "done", "GPU 0"]]
          and c["shut"] == [] and c["nexts"] == [],
          f"узлы говорят, на чём она стоит: модель, движок, квант, настройки, где лежит; negative: ни один не закрыт, "
          f"следующего шага нет (получено {c['steps']})")
    check(c["bare"] == ["3 · Settings", False, False, "done", True, "🦙 llama.cpp · Q8_0", False],
          f"#737 замечание 7: настроек назвать нечего — в шаге «3 · Настройки» заголовок и галочка: без «Без набора», без пустого значения и без "
          f"хвоста в подсказке; строка карточки «4 · Место» — без этой части и без её разделителя (получено {c['bare']})")
    ei = c["engineId"]
    check(ei["onE2"] == [["⟦done⟧", False, "done", "E2 · probe · llama.cpp b12854"], "1 · Engine ID"],
          f"#650: шаг 1 сохранённой сборки — её айдишник движка, движок и версия этого айдишника словами его плитки (#748), и назван «Айдишник движка» (получено {ei['onE2']})")
    check(ei["stray"] == ["⟦done⟧", False, "done", "E1 · llama.cpp v1.1.0"],
          f"запись держит айдишник другого движка — шаг называет первый айдишник движка сборки, как контроллер (получено {ei['stray']})")
    check(ei["unread"] == [["⟦done⟧", False, "done", "🦙 llama.cpp"], "1 · Engine ID"],
          f"negative: алиасы не прочитаны — шаг называет движок, как раньше, и не выдумывает айдишник (получено {ei['unread']})")
    check(c["foot"] == [True, True],
          "внизу пути — один номер, номер записи, с подсказкой, что это, и имя сборки для чтеца; ⋯ с её меню")
    facts = [["state", "⟦done⟧ running"], ["speed", "41 t/s"]]
    check(c["power"] == [[facts, ["talk open", "log"], ["talk"], True, True, False], [facts, ["talk", "log open"], ["log"], True, False, True]],
          "узел «Питание» (issue #676): строка фактов и запросы сборки — над карточкой при обеих вкладках; в карточке первой открыта «Разговор», "
          f"по нажатию — «Журнал»; negative: содержимое закрытой вкладки не рисуется (получено {c['power']})")
    check(c["gone"] == [False, False, False, False, False],
          "negative: ни окна под блоком, ни полосы вкладок, ни прежнего хука окна, ни хэша сборки на экране (issue #110)")
    n = c["nodes"]
    check(n["kept"] == "engine" and n["redraw"] == 1 and n["again"] is False and n["engineStage"] == "engine",
          "узел, нажатый у сборки, показан и держится за ней; negative: нажатие на показанный узел ничего не рисует")
    check(n["other"] == "power" and not n["otherKept"] and n["named"] == "quant" and n["draftStep"],
          "другая сборка открывается на своём узле «Питание» (а не на узле первой, issue #676); узел по ссылке — тот, что назван; negative: имя не узла не держится, "
          "шаг собираемой сборки не тронут")
    e = c["engine"]
    check(e[0] == ["running", "stop the assembly first, then release it"] and e[1] and e[2] == "releasable" and e[3],
          "узел «Движок»: как менять (работающую — остановить и снять фиксацию; остановленную — снять фиксацию) и заметка о её движке из одного "
          "хранилища; negative: сборка без движка говорит, что он не назван, и чужой заметки не показывает (весь узел — test_js_engine_step.py)")
    row = [["Q4_K_M", "17.6", "", "ok"], ["Q8_0", "30.2", "", "on"], ["PQ2_0", "", "", "ok"]]
    check(c["quant"] == [row, ["Zeta-GGUF/unsloth/Q8_0/zeta-Q8_0.gguf"], 3, []],
          "узел «Квант» сохранённой сборки рисует весь ряд столбиков, нажать в нём нечего, свой файл отмечен (issue #263, #749); "
          f"negative: сборка не называет ни кванта, ни файла — столбики те же, не отмечен ни один (получено {c['quant']})")
    check(c["params"] == [[], True, 0, 1],
          "узел «Настройки»: шаг настроек (cell-settings-step.js), под ним, а не в нём, «Не применено»; шаг рисуют, только когда узел показан: "
          f"у машины сто сборок, а смотрят на одну (получено {c['params']})")
    check(c["ownStep"] == [], f"negative: шаг «Настройки» новой сборки не стоит ни над одним узлом сохранённой (получено {c['ownStep']})")
    pl = c["place"]
    check(pl["cargo"].startswith('<button type="button" class="launch-cargo is-fixed" data-machine-pick="c22011" aria-pressed="false"')
          and pl["bench"] and pl["plan"] and pl["parts"] and not pl["estimate"],
          "узел «Место» — плотная карточка (issue #281, вариант B): сама сборка карточкой, которую несут на полосу (тем же жестом, что строку), "
          "её части, строка карты, строка плана; negative: у работающей без плана оценки нет — что она держит, говорит строка карты")
    check(pl["move"] == [True, True, True, True],
          "кнопка «Перенести в RAM»: у работающей закрыта и в подсказке сказано, чем её освободить (стоп питанием, затем фиксация); "
          "negative: у остановленной открыта (получено {})".format(pl["move"]))
    check(pl["volume"] and pl["ramSaid"] == [True, True, True] and pl["ramFreeUnsaid"],
          "строка объёма: строка карты, на каких картах лежит, RAM машины всего и свободно; не сказанный объём назван «не сказан», не нулём; "
          "не сказанное свободное — своим словом (получено {}, {})".format(pl["ramSaid"], pl["ramFreeUnsaid"]))
    check(pl["service"] == [True, True, True, True, True],
          "служебная строка: запуск и остановка — в шапке машины, свой id, род модели и размер файла как у соседних шагов, ⋯ карточки; "
          "negative: род или размер, которых библиотека не назвала, не выдуманы (получено {})".format(pl["service"]))
    check(pl["stoppedEstimate"] == ["known", "≈30.2\u00a0GiB on GPU 0"], "у остановленной — оценка, куда ляжет и сколько займёт")
    pc = c["planned"]
    check(pc[0] == ["place", "⟦next⟧", True, "next", "→ RAM"] and pc[1] and pc[2] == ["place", "⟦error⟧", True, "bad", "GPU 1 · too small"],
          f"план перестановки: узел «Место» — следующий шаг «→ RAM» с оценкой; мало места — красный ✕ (получено {pc})")
    t = c["talk"]
    check(t[0] == "now" and t[1] and t[2] == "later" and t[3] and t[4] == "none" and not t[5],
          "разговор на «Питании»: у работающей — чат; у остановленной — её чат и что нужно запустить; negative: говорить не с чем — так и сказано, без панели")
    check(c["again"] == [[], [], [], []],
          f"issue #676: имени модели, движка и кванта над разговором нет — они стоят на пути слева — ни у работающей, ни у стоящей, ни там, где говорить не с чем (получено {c['again']})")
    st = c["start"]
    check(st[0] and st[1] == "later" and st[2],
          "issue #264: остановленная, что не влезает, — причина числами (оценка места: «нужно ≈72.8 ГБ»), запуск выключен и без действия "
          "старта; negative: состояние «когда заработает», не «можно говорить»")
    check(st[3], "issue #264: готовая к запуску — кнопка старта включена и несёт действие тумблера питания (data-node-cell-launch), тот же механизм, "
          "не второй старт")
    w = c["write"]
    said = lambda state, chat, start, words, fit: {"state": state, "chat": chat, "start": start, "startWords": words, "fit": fit}
    check(w["stands"] == w["loads"] == w["tight"] == said("write", True, False, False, False),
          "#746 Т8: стоит, грузится или не помещается модель включённой группы — на «Питании» её чат, кнопки «Старт» и слов «запустите сборку» нет, места по "
          "оценке страницы нет: его говорит Караван над полем (получено {})".format(w))
    check(w["voice"] == said("later", False, False, True, False),
          "#746 Т8: сборка группы, которая говорит только голосом, — без кнопки «Старт»: писать ей нечем (получено {})".format(w["voice"]))
    check(w["runs"] == said("now", True, False, False, False),
          "#746: работающая сборка группы — как любая работающая (получено {})".format(w["runs"]))
    check(w["other"] == w["nobodys"] == said("later", True, True, True, False),
          "#746 Т10: сборка вне групп и сборка выключенной группы — как раньше: «Старт» и «запустите сборку» (получено {})".format(w["other"]))
    gr = c["startWords"]
    check(gr[0] is False and gr[1] and gr[2] and gr[3] and gr[4],
          "#746 Т11: слова о старте сборки стоят между фактами и карточкой, при обеих вкладках, — у работающей, у остановленной и там, где говорить не с чем, "
          "с её id; negative: строитель, которому их не привязали, не рисует ничего (получено {})".format(gr))
    check(gr[5] == [False] * 5, "#746: слова о старте — на «Питании», где со сборкой говорят (issue #676); модель, движок, квант, настройки и место их не несут")
    check(c["talkMounted"] == [True], "#746: блок нарисован — разговор этой минуты кладётся поверх слов прошлой отрисовки (получено {})".format(c["talkMounted"]))
    check(c["model"] == [True, True, 1], "узел «Модель»: факты её модели, её тексты и ссылка на /models (у модели без репозитория ссылки на HF нет)")
    lf = c["life"]
    check(lf["starting"] == [["starting", "moving", "Starting", "the start is being made"], "starting", "locked"]
          and lf["stopping"] == [["stopping", "moving", "Stopping", "it is letting its memory go"], "stopping", "locked"],
          "запуск и остановка: жёлтая мигающая лампа, тумблер говорит то же")
    check(lf["stopped"] == [["stopped", "", "Stopped", "turn on “Power” to start it, or drag it onto another lane"], "ready", "locked"]
          and lf["standing"] == [["stopped", "", "Stopped", "no model yet"], "standing", "locked"],
          "остановленная: как запустить; доска не даёт старта — её причина; negative: «готова» — только с планом")
    check(lf["since"][0] == ["stopped", "", "Stopped", "since November 16, 2026 at 11:42 AM · turn on “Power” to start it, or drag it onto another lane"]
          and lf["runningSince"][0][3] is None,
          f"issue #158: путь остановленной сборки говорит после «Stopped», с какого времени она стоит, — словом списка; negative: путь работающей "
          f"об остановке молчит (получено {lf['since']!r}, {lf['runningSince']!r})")
    check(lf["checked"] == [["running", "on", "Running", "a check is running: loop × 3"], *lf["unchecked"][1:]] and lf["unchecked"][0][3] is None
          and lf["checkComes"] == [["starting", "moving", "Starting", "a check is running"], "starting", "locked"],
          f"#778: сборку занимает проверка номинаций — строка состояния так и говорит, тумблеры прежние; negative: без проверки строка молчит (получено {lf['checked']!r}, {lf['checkComes']!r})")
    check(lf["error"] == [["error", "trouble", "Failed", None], "failed", "locked"]
          and lf["broken"] == [["broken", "trouble", "Not answering", "its process runs but does not answer"], "broken", "locked"],
          "сбой — красная лампа и слово «Failed», под ним ничего, даже если доска назвала причину (#737); не отвечает — красная лампа и что это значит")
    ha, mine, theirs = c["hand"], "turn on “Power” to start it, or drag it onto another lane", "only an administrator can start it"
    own, shut = lambda state, power, fix, says: [state, power, fix, says], lambda state, fix, says: [state, "", fix, says]
    check(ha["stopped"] == [own("ready", "data-node-cell-launch", "data-build-fix", mine), shut("admin", "data-build-fix", theirs), own("ready", "data-node-cell-launch", "data-build-fix", mine)]
          and ha["running"] == [own("running", "data-node-cell-stop", "", None), shut("running", "", None), own("running", "data-node-cell-stop", "", None)],
          f"#753: права сменились, пока страница открыта, — «Питание» сохранённой сборки закрывается и открывается вместе с ними: стоит — «только администратор», работает — слово прежнее, нажатия нет; "
          f"negative: снять фиксацию со стоящей может каждый — это черновик, он ничего не посылает (получено {ha['stopped']}, {ha['running']})")
    check([state for state, *_ in ha["laid"]] == ["ready", "admin", "ready"] and [press for _, press, *_ in ha["laid"]] == ["data-machine-plan-start", "", "data-machine-plan-start"]
          and ha["laid"][1][3] == theirs,
          f"#753: и план, который кладёт её на карту, старт даёт только администратору (получено {ha['laid']})")
    check(ha["draft"][1] == "admin" and ha["draft"][0] == ha["draft"][2] != "admin" and ha["untold"] == ["admin", ""],
          f"#753: собираемая сборка идёт за тем же словом; кто смотрит, не сказано — смотрит гость (получено {ha['draft']}, {ha['untold']})")
    check(c["press"] == ["c22011", ""],
          "нажатие на карточку узла «Место» несёт показанную сборку и не прячет её; negative: нажатие на её строку списка — прячет, как прежде")
    check(c["draft"] == [False, False, False, False],
          "negative: у собираемой сборки нет ни живого номера, ни номера записи, ни ⋯, ни правил панелей сохранённой")


def section_own_line(got):
    """Issue #721: an engine ID with its own start line, of an engine the page's registry has no row of."""
    ready, short, shut = ["card", True, True, False], ["none", True, True, True], ["none", False, False, True]
    check(got["peakStart"] == [ready, short, short, ["cards", True, True, False], shut, shut, shut, shut, shut],
          f"#772: moving a build or using two cards keeps both starts available on a peak warning alone ({got['peakStart']})")
    ol = got["ownLine"]
    c = ol["cards"]
    check(c["E5"] == [True, False, ""],
          "#721: айдишник со строкой запуска без строки реестра — открыт (ok), причины нет, блокировки владельца нет "
          f"(получено {c['E5']})")
    check(c["E6"] == [False, False, "The adapter awaits review by another agent. Assemblies on this engine ID will not start until reviewed."],
          f"#721 negative: переходник без отметки «проверено» — айдишник закрыт и говорит причину словами строки (получено {c['E6']})")
    check(c["E7"][:2] == [False, False] and "has none" in c["E7"][2],
          f"#721 negative: строка берёт переходник, а его нет — айдишник закрыт, причина своя (получено {c['E7']})")
    check(c["E8"] == [False, False, "The controller refuses a start by the launch command of this engine ID."],
          f"#721 negative: контроллер не сказал о строке ничего — это не старт, а отказ (получено {c['E8']})")
    check(c["E3"] == [False, False, "Launch is not connected"],
          f"#721 negative: айдишник без строки запуска и без строки реестра — закрыт, «Launch is not connected», как раньше (получено {c['E3']})")
    check(c["E1"] == [True, True, ""],
          f"#721: движок с описанием в коде — как раньше: открыт, блокировку владельца предлагает (получено {c['E1']})")
    check(ol["offers"] == {"line": {"ids": {"E10": True, "E9": True, "E8": False, "E7": False, "E6": False, "E5": True}, "menu": ["params"]},
                           "llama": {"ids": {"E1": True}, "menu": ["params", "block"]}},
          "#721: у движка со строкой открыт каждый айдишник, который стартует, закрыт каждый, которому отказано; в меню «⋯» плитки параметры на /params и нет "
          f"блокировки; negative: у движка реестра в меню есть и она (получено {ol['offers']})")
    check(ol["quant"] == [Q4, "ok"] and ol["picked"] == "E5" and ol["state"] == "whole",
          f"#721: окно проходит шаги «Айдишник» и «Квант», сборка целая (получено {ol['quant']}, {ol['picked']!r}, {ol['state']!r})")
    check(ol["launch"] == {"runner": "lineengine", "engineId": "E5", "file": Q4},
          f"#721: запуск несёт движок, айдишник строки и файл (получено {ol['launch']})")
    made = ol["made"] or {}
    allowed = {"MODEL_FILE", "RUNNER", "CELL_KIND", "MODEL_NAME", "ALIAS", "ENV", "LLAMA_MODELS_DIR"}
    check(made.get("RUNNER") == "lineengine" and made.get("MODEL_FILE") == Q4 and made.get("values") == {}
          and set(made.get("keys", [])) <= allowed and made.get("keys"),
          "#721: конфиг сборки строится на строке айдишника: движок, файл модели в поле строки, значения алиасов рядом и только поля, "
          f"которые назвал контроллер (получено {made})")
    e5 = {key: state for key, (state, _) in ol["quantsE5"].items()}
    check(e5 == {Q4: "ok", STRATA: "ok"},
          f"#721: айдишник строки без «Форматов весов» — шаг «Квант» даёт все файлы модели, как с #720 (получено {ol['quantsE5']})")
    e9 = ol["quantsE9"]
    check(ol["e9"] == "E9" and e9.get(STRATA, [None])[0] == "ok",
          f"#721: айдишник строки с «Форматами весов» [strata] — файл .strata предложен (получено {ol['e9']!r}, {e9})")
    bars, title = ol["foreign"]
    check(Q4 not in e9 and [bar for bar in bars if bar[0] == "Q4_K_M"][0][2:] == ["", "dim"] and ".strata" in title,
          f"#721 negative: файл GGUF айдишнику с форматами [strata] не предложен: столбик не нажимается, а его подсказка называет форматы (получено {bars}, {title})")
    section_own_line_sent(ol)


def section_own_line_sent(ol):
    """The review of !1202: what the window sends for a build on an engine ID with its own `{commands}` line (findings 1 and 2), a file
    picked for another ID (finding 3), and a kept build on such an ID re-placed by a plan (finding 1, the kept half)."""
    place = "CUDA_VISIBLE_DEVICES=0"
    for name, values in (("sentEmpty", {}), ("sentFilled", {"temperature": "0.6"})):
        got = ol[name]
        check(got["said"] == [] and got["acted"] == [["start", "c3f9a02b1"]],
              f"!1202 находка 1 ({name}): старт плана не отказывает сборке на строке айдишника и запускает её (получено {got['said']}, {got['acted']})")
        check(got["same"] == [{"hostId": "box", "engineId": "E5", "ENV": place, "values": values}],
              f"!1202 находка 1 ({name}): вопрос «та же сборка?» несёт машину, айдишник, ENV места и значения окна (получено {got['same']})")
        check(got["saved"] == [{"hostId": "box", "engineId": "E5", "ENV": place, "RUNNER": "lineengine", "MODEL_FILE": Q4, "values": values}],
              f"!1202 находка 1 ({name}): тело сохранения несёт машину, айдишник, ENV места, движок, файл и значения окна (получено {got['saved']})")
        check(got["previews"] == [{"hostId": "box", "engineId": "E5", "MODEL_FILE": Q4, "values": values}],
              f"!1202 находка 2 ({name}): предпросмотр строки в шаге настроек несёт машину и айдишник окна (получено {got['previews']})")
    sw = ol["switched"]
    check(sw == {"engine": "E9", "file": Q4, "state": "building", "launch": False},
          "!1202 находка 3: айдишник сменили на E9 (читает только .strata) при выбранном GGUF — файл остаётся выбранным, сборка не готова, "
          f"запуска нет (получено {sw})")
    fit = ol["switchedFit"]
    check(fit == {"engine": "E9", "file": STRATA, "state": "whole", "launch": {"engineId": "E9", "file": STRATA}},
          f"!1202 находка 3 negative: подходящий файл .strata при смене на E9 остаётся выбранным, сборка готова (получено {fit})")
    kept = ol["keptBuilds"]
    laid = {"ENV": "CUDA_VISIBLE_DEVICES=1", "values": {"temperature": "0.6"}}
    check(kept["builder"] == laid and kept["page"] == laid,
          "!1202 находка 1: сохранённую сборку на строке айдишника план размещает (окно и чтение страницы): значения на месте, ENV плана "
          f"в конфиге (получено {kept['builder']}, {kept['page']})")
    check("lineengine" in str((kept["old"] or {}).get("refusal", "")),
          f"!1202 находка 1 negative: строка без roleFields (контроллер до правки) — план по-прежнему отказывает словами (получено {kept['old']})")


def section_gate(got):
    """Issues #721 and #760, the gate: the live machine of contract/engine_gate.json, its gate as the controller builds it, its engine ID with
    its own line as GET /api/aliases says it — the window offers the ID and goes to the body of the save."""
    tg = got["gate"]
    alone, linked, gone, other = tg["cases"]
    for open_case in (alone, linked, other):
        check(open_case["gate"] is None and open_case["card"] == [True, False, ""],
              f"#721, #760: {open_case['say']} — айдишник E34 открыт, причины нет (получено {open_case['gate']}, {open_case['card']})")
    face = alone["face"]
    words = ["added by link", "Launch is not connected", "does not run this file", "adapter", "refuses a start", "Blocked for this model"]
    check(face and not [word for word in words if word in face] and 'aria-disabled' not in face,
          "#721: на кнопке E34 и в её подсказке нет слов отказа и «добавлен по ссылке» — как у Strata и Basalt "
          f"(получено {face!r})")
    check(tg["tile"] == ["polystrata", "polystrata", "open", "", ["E34"]],
          f"#721: плитка движка E34 открыта и причины не называет — как у любого другого без отметки (получено {tg['tile']!r})")
    check(gone["gate"] == {"polystrata": {"offered": False, "version": "v0.2.20-poly.15"}} and gone["card"][:2] == [False, False]
          and "is added by link and has no engine ID" in gone["card"][2] and "v0.2.20-poly.15" in gone["card"][2],
          f"#760 negative: пакет по ссылке остался без айдишника — кнопка закрыта и говорит причину (получено {gone['gate']}, {gone['card']})")
    check(tg["stages"] == ["quant", "params", "place"] and tg["picked"].get("engine") == "E34" and tg["picked"].get("quant") == Q4
          and tg["state"] == "whole" and tg["cargo"],
          "#721: окно проходит шаги «Квант», «Настройки», «Место»: сборка целая, её карточку несут на линию "
          f"(получено {tg['stages']}, {tg['picked']}, {tg['state']!r}, груз {tg['cargo']})")
    sent = tg["sent"]
    values = {"temperature": "0.6"}
    check(sent["previews"] == [{"hostId": "box", "engineId": "E34", "MODEL_FILE": Q4, "values": values}],
          f"#721: строка шага «Настройки» спрошена для машины и айдишника окна (получено {sent['previews']})")
    check(sent["said"] == [] and sent["same"] == [{"hostId": "box", "engineId": "E34", "ENV": "CUDA_VISIBLE_DEVICES=0", "values": values}]
          and sent["acted"] == [["start", "c3f9a02b1"]],
          f"#721: старт плана не отказывает и запускает сборку на E34 (получено {sent['said']}, {sent['same']}, {sent['acted']})")
    check(sent["saved"] == [{"hostId": "box", "engineId": "E34", "ENV": "CUDA_VISIBLE_DEVICES=0", "RUNNER": "polystrata", "MODEL_FILE": Q4, "values": values}],
          f"#721: тело сохранения несёт машину, E34, ENV места, движок polystrata, файл и значения окна (получено {sent['saved']})")


def main():
    node = find_node()
    if node is None:
        print("js machine-build: SKIPPED — node не найден")
        return 0
    probe = ROOT / "scripts" / ".probe_machine_build.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js machine-build: FAILED — харнесс не отработал")
        print(proc.stdout[-2000:])
        print(proc.stderr[-2000:])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    af = got["anyFile"]
    qwen = "Qwen4-35B-A3B-GGUF/unsloth/UD-Q3_K_XL/Qwen4-35B-A3B-UD-Q3_K_XL-00001-of-00002.gguf"
    check(af["ordered"] == [["E1", "ok"], ["E3", "dim"], ["E4", "ok"], ["E2", "dim"]] and af["reversed"] == af["ordered"],
          "issue #720 поверх #482/#484: айдишники стоят по таблице и отметкам — сначала те, что есть на машине, — при любом порядке реестра и "
          "что бы ни говорил заголовок модели; айдишник без движка в реестре страницы — тусклый, но в сетке "
          f"(получено {af['ordered']}, {af['reversed']})")
    check(af["quants"] == [[qwen, "ok"]] and af["picked"] == qwen and af["state"] == "whole",
          "issue #720: файл Qwen4 #484 под llama.cpp берётся — ни один движок не отвергает файл по имени или виду; "
          f"сборка целая (получено {af['quants']}, {af['picked']!r}, {af['state']!r})")
    gd = got["gated"]
    check(gd["card"] == ["E4", "dim", "E4 · Strata v0.2.33 · not marked · Strata is held back here"]
          and gd["tile"] == ["strata", "Strata", "refused", "Strata is held back here", ["E4"]] and gd["pick"] is False and gd["picked"] == "",
          "#223, #760: ворота машины отказывают движку айдишника — кнопка айдишника закрыта, причина стоит в плитке движка и в подсказке, "
          f"выбрать его нельзя (получено {gd})")
    st = got["star"]
    check(len(st["first"]) == 4 and all(to == "on" and model == "Zeta-GGUF" for _, model, to in st["first"]),
          f"issue #720: у администратора звёздочка у каждого айдишника, все погашены (получено {st['first']})")
    check(st["said"] == [["/api/model-fits", {"model": "Zeta-GGUF", "engineId": "E2", "fit": True}]] and ["redraw"] in st["log"],
          f"issue #720: звёздочка отмечает модель для айдишника у контроллера (POST /api/model-fits) и перерисовывает сетку (получено {st['said']}, {st['log']})")
    check(st["order"] == ["E2", "E1", "E3", "E4"] and ["E2", "Zeta-GGUF", "off"] in st["stars"] and st["marked"] == ["E2"]
          and st["called"] == "E2 · vLLM 0.30.0 · marked · not on box",
          "issue #720: отмеченный айдишник встаёт первым — даже тот, которого нет на машине; его звёздочка горит и снимает отметку, "
          f"рамка его кнопки — отмеченного, подсказка говорит «marked» (получено {st['order']}, {st['stars']}, {st['marked']}, {st['called']!r})")
    so = got["starOff"]
    check(so["said"] == [["/api/model-fits", {"model": "Zeta-GGUF", "engineId": "E2", "fit": False}]] and so["order"] == ["E1", "E3", "E4", "E2"],
          f"issue #720: звёздочка ещё раз снимает отметку, айдишник уходит на своё место (получено {so})")
    check(got["starViewer"] == 0, f"negative: у зрителя звёздочки нажать нечем (получено {got['starViewer']})")
    section_drawing(got)
    section_room()
    section_quant_bar()
    section_steps_look()
    section_steps(got)
    section_picking(got)
    section_laid(got)
    section_carry(got)
    section_stage(got)
    section_life(got)
    section_unlock(got)
    section_cells(got)
    section_lack(got)
    section_parts_missing(got)
    section_cut_short(got)
    section_load_failed(got)
    section_reveal(got)
    section_waits(got)
    section_distinct(got)
    section_follows_pick(got)
    section_own_line(got)
    section_gate(got)
    kb = got["keptBuild"]
    check(kb["values"] == {"u-window": "16384"} and kb["laid"]["values"] == {"u-window": "8192"}
          and kb["laid"]["config"] == {"RUNNER": "llama-server", "MODEL_FILE": "m.gguf", "DEVICE": "CUDA1"}
          and kb["reading"] is None and "could not be read" in kb["unread"] and "gemma" in kb["unread"],
          "строка переноса части спрошена о сборке, которую сохранит старт плана: её значения, роль плана — в значении держателя, место — в "
          f"конфиге; пока алиасы читаются — сборки нет; не прочитаны — отказ словами старта; получено {kb}")
    if _fail:
        print(f"\njs machine-build FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  -", msg)
        return 1
    print("\njs machine-build OK: путь и сцена, шаги и узлы, место с оценкой, груз, наборы, перенос на путь, прокрутка сцены, живой патч по частям, созданная ячейка — значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
