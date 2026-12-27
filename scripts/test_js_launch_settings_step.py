#!/usr/bin/env python3
"""The «Settings» step of a new build (issue #752): its sets as tiles, its draft, where each value came from, the facts over the table, the bar under it.

The builder is the page's own (static/js/machine-build.js) with a made-up model, three made-up engines and the English words; the page it is laid into is a
small one (_js_dom.mjs). What a row, a field and the command look like is pinned by test_js_settings_step.py, for a saved build and for a new one alike;
here is what the step makes of a build that is not saved yet. Every alias has an ID as the controller gives it («u-…»): nothing may know a setting by its
ID. What a real browser alone can say — widths, a drag, a real key — is test_js_settings_step_chrome.py's.

Run: python3 scripts/test_js_launch_settings_step.py
"""
import json
import sys

from _js_pins import run as js_run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { setTimeout as later } from "node:timers";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { Page, seen, seenIn } from "./_js_dom.mjs";
import { bar, command, facts, groups, ids, read, says } from "./_js_settings_table.mjs";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const { setLang } = await j("i18n.js");
const S = await j("state.js");
const { AliasCatalogReader, BuildAliasValues } = await j("build-values.js");
const { AliasFavorites } = await j("alias-favorites.js");
const { LaunchConfig, LaunchValues } = await j("launch-config.js");
const { MachineBuild } = await j("machine-build.js");
const { MachinePanes } = await j("machine-head.js");
const { MachineModels } = await j("machine-models.js");
const { LaunchSetNames } = await j("launch-set-names.js");
const { LaunchRows } = await j("launch-rows.js");
const { SetTile, SetTiles } = await j("settings-set-tiles.js");
const { LaunchKeys } = await j("launch-path.js");
const { SettingsBar } = await j("settings-bar.js");
const { SETTINGS_FIT } = await j("settings-fit.js");
const { SETTINGS_HANDS } = await j("settings-hands.js");
const { SettingsPaint } = await j("settings-paint.js");
const { ValueCombo } = await j("value-combo.js");
const { UI_MENUS } = await j("ui-menus.js");
const { CellLines } = await j("cell-lines.js");
const { LaunchLine } = await j("launch-line.js");
const { LaunchFlags } = await j("launch-flags.js");
const { RamPlanAsk } = await j("ram-plan.js");
const { settleAppConfirm } = await j("dialogs.js");
/** The window of a question, as the page has it. */
const QUESTION = readFileSync(process.env.JS_ROOT + "/../index.html", "utf8").match(/<div id="confirmOverlay"[^]*?\n  <\/div>/)[0];
/** Lets the page go on: so many turns of its timers. By the clock it would be another number on a busy machine. */
const settle = async (turns = 3) => { for (let at = 0; at < turns; at++) await new Promise((done) => later(done, 1)); };

// ── the aliases, the engines, the model ──

const num = (min, max, integer = true) => ({ type: "number", min, max, integer });
const flag = { type: "boolean" };
const both = (words, more = {}) => ({ E3: { words, ...more }, E9: { words: words.map((word) => word.replace("--temp", "--temperature")), ...more } });
const ALIASES = [
  { id: "u-01", name: "Context window", group: "g-a", place: 0, role: "context", template: num(0, 2097152), commands: { E3: { words: ["--ctx-size", "{v}"] }, E9: { words: ["--max-model-len", "{v}"] } }, comment: "How much the model keeps in mind. More takes memory." },
  { id: "u-02", name: "Parallel requests", group: "g-a", place: 1, role: "parallel", template: num(1, 64), commands: { E3: { words: ["--parallel", "{v}"] } }, comment: "How many people are answered at once." },
  { id: "u-03", name: "Batch size", group: "g-a", place: 2, role: "batch", template: num(1, 999999), commands: { E3: { words: ["--batch-size", "{v}"] } }, comment: "Tokens read at once." },
  { id: "u-04", name: "Micro batch", group: "g-a", place: 3, role: "ubatch", template: num(1, 999999), commands: { E3: { words: ["--ubatch-size", "{v}"] } }, comment: "" },
  { id: "u-05", name: "KV cache type", group: "g-b", place: 0, role: "kv-cache", template: { type: "list" }, commands: { E3: { words: ["-ctk", "{v}", "-ctv", "{v}"], choices: ["f32", "f16", "q8_0"] } }, comment: "Numbers of the cache." },
  { id: "u-06", name: "Flash attention", group: "g-b", place: 1, role: "flash-attention", template: flag, commands: { E3: { on: ["--flash-attn", "on"], off: ["--flash-attn", "off"] } }, comment: "" },
  { id: "u-07", name: "KV on the card", group: "g-b", place: 2, role: "kv-offload", template: flag, commands: { E3: { on: ["--kv-offload"], off: ["--no-kv-offload"] } }, comment: "" },
  { id: "u-08", name: "Temperature", group: "g-c", place: 0, role: "", template: num(0, 2, false), commands: both(["--temp", "{v}"]), comment: "How bold the words are." },
  { id: "u-09", name: "Nucleus", group: "g-c", place: 1, role: "", template: num(0, 1, false), commands: both(["--top-p", "{v}"]), comment: "" },
  { id: "u-10", name: "First words", group: "g-c", place: 2, role: "", template: num(0, 999), commands: both(["--top-k", "{v}"]), comment: "" },
  { id: "u-11", name: "Chat template", group: "g-c", place: 3, role: "jinja", template: flag, commands: { E3: { on: ["--jinja"], off: ["--no-jinja"] } }, comment: "" },
  { id: "u-12", name: "Continuous batching", group: "g-c", place: 4, role: "", template: flag, commands: { E3: { on: ["--cont-batching"], off: ["--no-cont-batching"] } }, comment: "" },
  { id: "u-13", name: "Repeat penalty", group: "g-c", place: 5, role: "", template: num(0, 5, false), commands: { E3: { words: ["--repeat-penalty", "{v}"] } }, comment: "" },
  { id: "u-14", name: "Trust the model's code", group: "g-d", place: 0, role: "trust-model-code", template: flag, commands: { E9: { on: ["--trust-remote-code"], off: [] } }, comment: "" },
];
const roleHolders = () => ALIASES.filter((one) => one.role).map((one) => ({ id: one.role, holder: one.id }));
const answer = () => ({ unread: 0, aliases: structuredClone(ALIASES), roles: roleHolders(),
  groups: [["g-a", "Work"], ["g-b", "Memory"], ["g-c", "Words"], ["g-d", "Security"]].map(([id, label], order) => ({ id, label, order })),
  engineIds: [["E3", "llama-server", true, "v1.1.1"], ["E9", "vllm", true, "0.30.0"], ["E4", "strata", false, "v0.2.33"], ["E8", "whisper", true, "1.2.1"]]
    .map(([number, engine, fromCommands, resolvedVersion]) => ({ number, engine, name: "", fromCommands, resolvedVersion, missingMachines: [] })) });
const ROLE_FIELDS = { context: ["CTX_SIZE"], parallel: ["PARALLEL"], "kv-cache": ["CACHE_TYPE_K", "CACHE_TYPE_V"], "flash-attention": ["ENABLE_FLASH_ATTN"], jinja: ["ENABLE_JINJA"],
  batch: ["BATCH_SIZE"], ubatch: ["UBATCH_SIZE"], "kv-offload": ["KV_OFFLOAD"] };
const RUNNERS = [{ id: "llama-server", labelKey: "runnerLlama", llamaConfig: true, modelField: "MODEL_FILE", artifacts: ["llm-gguf"], roleFields: ROLE_FIELDS },
  { id: "vllm", labelKey: "runnerVllm", modelField: "VLLM_MODEL", artifacts: ["*"], roleFields: { context: ["VLLM_MAX_MODEL_LEN"], "trust-model-code": ["TRUST_REMOTE_CODE"] } },
  { id: "strata", llamaConfig: true, modelField: "MODEL_FILE", artifacts: ["llm-gguf"], roleFields: {} }, { id: "whisper", modelField: "MODEL_FILE", artifacts: ["*"], roleFields: {} }];
const Q5 = "Loom-30B/acme/Q5_K_M/Loom-30B-Q5_K_M.gguf", Q4 = "Loom-30B/acme/Q4_K_M/Loom-30B-Q4_K_M.gguf";
const WINDOW = 1048576;
const built = [MachineModels.build({ path: Q5, sizeGb: 21 }), MachineModels.build({ path: Q4, sizeGb: 18 })];
/** Saved build `id` of the model: its engine ID, its values and the fields beside them. */
const saved = (id, values, { engineId = "E3", runner = "llama-server", file = Q5, fields = {} } = {}) => ({ cellId: id, engineId, slotValues: values,
  slotConfig: { RUNNER: runner, MODEL_FILE: file, ...fields } });
const C1 = saved("c22019", { "u-01": "200576", "u-02": "4", "u-12": false });
const C2 = saved("c057f0b21", { "u-01": "8192", "u-08": "0.5" }, { file: Q4, fields: { EXTRA_ARGS: "--keep 1" } });
const OWN = { id: "s-1", name: "262144", source: "owner", values: { "u-01": 262144, "u-08": 0.6, "u-12": true }, changed: "2026-12-01" };
const MAKER = { "u-08": 0.7, "u-09": 0.8, "u-10": 20 };
const defaults = { CTX_SIZE: "", CACHE_TYPE_K: "q8_0", CACHE_TYPE_V: "q8_0", ENABLE_FLASH_ATTN: "1", ENABLE_JINJA: "1" };
/** What the caravan sets under a launch on E3: by the roles, never a window. */
const UNDER = { "u-02": "1", "u-03": "1024", "u-04": "1024", "u-05": "q8_0", "u-06": true, "u-07": true, "u-11": true };

/** The browser's store of one person. */
class Store {
  constructor(rows = {}) { this.rows = new Map(Object.entries(rows)); this.shut = false; }
  getItem(key) { if (this.shut) throw new Error("shut"); return this.rows.get(key) ?? null; }
  setItem(key, value) { if (this.shut) throw new Error("shut"); this.rows.set(key, value); }
}

let store = new Store();
/** The build window over the made-up model, its sets read, on engine ID `engine` with file `file`. */
const window_ = ({ engine = "E3", file = Q5, sets = [structuredClone(OWN)], launches = [C1, C2], maker = structuredClone(MAKER), texts = { "Loom-30B": "Say it slowly." }, owner = "ann",
                   admin = true, runners = RUNNERS, line = {} } = {}) => {
  const b = new MachineBuild();
  Object.assign(b, { read: "read", warnings: {}, sets, makerNow: maker ? { "Loom-30B": maker } : {}, makerEngineId: "E3" });
  b.defaults = () => defaults;
  b.notes = () => ({ texts, unread: false });
  b.trained = (path) => S.state.models.find((row) => row.path === path)?.ggufMeta?.contextLength;
  b.caravan = (launch) => LaunchConfig.caravan(launch);
  b.preferences.attach(owner, () => store);
  b.admin = b.panel.deps.admin = () => admin;
  b.line = { name: "Loom-30B", builds: built, files: built.map((one) => one.file), sizes: built.map((one) => one.gb), launches, window: { hi: WINDOW }, ...line };
  b.cells = new Map(launches.map((server) => [server.cellId, { quant: server.slotConfig.MODEL_FILE.includes("Q5_K_M") ? "Q5_K_M" : "Q4_K_M" }]));
  b.paintIt = () => b.html(b.line, "box", { cells: b.cells, runners: { rows: runners, gate: () => ({ ok: true }) } });
  b.paintIt();
  if (engine) b.pick("engine", engine);
  if (file) b.pick("quant", file);
  return b;
};
const reset = () => {
  store = new Store();
  CellLines.WAIT = 0;
  Object.assign(AliasCatalogReader.PAGE, { data: answer(), asking: null });
  SETTINGS_FIT.lists.clear();
  ValueCombo.state = { id: "", active: -1 };
  S.setState({ config: {}, runners: RUNNERS, artifacts: [], paths: { modelsDir: "/srv" },
             models: [Q5, Q4].map((path) => ({ path, kind: "model", ggufMeta: { architecture: "loom", contextLength: WINDOW } })) });
};
const card = (b, key) => b.cards("params").find((one) => one.key === key);
const names = (b) => b.cards("params").map((one) => LaunchSetNames.of(one, b));
/** The second line of the tile of set `key`, as it is read. */
const under = (b, key) => new SetTile(card(b, key), b).words;
/** The same of a person's own set of `values`. */
const line = (values, more = {}) => under(window_({ sets: [{ ...OWN, values }], ...more }), "set:s-1");
/** The tile of the draft: its second line, or what it says without one. */
const drafted = (b) => new SetTiles(b).cards.filter((one) => one.key === "draft").map((one) => new SetTile(one, b).words).join();
/** The row of tiles as the page has it, and the tile of set `key` in it. */
const tiles = (b) => new Page(new SetTiles(b).html());
const tile = (b, key) => tiles(b).hit(`[data-t-id="params:${key}"]`);
const tip = (b, key) => tile(b, key).getAttribute("title");
/** What the menu of the tile of set `key` offers, in words; null for a tile with no menu. */
const menu = (b, key) => { const list = tile(b, key).closest(".set-tile").querySelector(".ui-menu-list"); return list && [...list.querySelectorAll('[role="menuitem"]')].map((one) => seen(one)); };
/** The maker's set as its owner has changed it. */
const MINE = { id: "m-1", source: "maker", model: "Loom-30B", name: "Loom-30B", values: { "u-08": 0.4 }, edited: true, editedAt: "2026-12-01", seed: { "u-08": 0.7 } };
/** The build window after set `key` was taken ("" for none) and setting `id` changed to `value`. */
const edited = (key, id, value, more = {}) => { const b = window_(more); if (key) b.pick("params", key); b.edit(id, value); return b; };
/** A draft as the browser keeps it, for E3 and the made-up model. */
const keeps = (draft) => { store.rows.set("caravan.launch.v1:ann", JSON.stringify({ version: 1, order: [], groups: {}, names: {}, drafts: { [JSON.stringify(["Loom-30B", "llama-server"])]: draft } })); };
const kept = () => JSON.parse(store.rows.get("caravan.launch.v1:ann") || '{"drafts":{}}').drafts[JSON.stringify(["Loom-30B", "llama-server"])] ?? null;
/** `n` more settings of the engine, u-51 and on, each a number. */
const more = (n) => { for (let at = 0; at < n; at++) AliasCatalogReader.PAGE.data.aliases.push({ id: `u-${51 + at}`, name: `Extra ${at + 1}`, group: "g-c", place: 10 + at, role: "", template: num(0, 9), comment: "",
  commands: { E3: { words: [`--extra-${at + 1}`, "{v}"] } } }); };
/** One more setting of the engines, beside the ones of ALIASES. */
const adds = (alias) => { const { aliases, roles } = AliasCatalogReader.PAGE.data; aliases.push({ group: "g-a", place: 9, role: "", template: flag, comment: "", ...alias }); if (alias.role) roles.push({ id: alias.role, holder: alias.id }); };
/** A setting the model of the launch takes none of: a Loop is a Strata build's alone (cell-config.js Qwen4Build). */
const LOOP = { id: "u-40", name: "Loop", role: "loop", commands: { E3: { on: ["--loop"], off: ["--no-loop"] } } };
/** What the launch starts with, row by row: the name, the value in words, whose it is. */
const told = (b) => new LaunchRows(b).rows.filter((row) => row.said).map((row) => [row.alias.name, row.shown, row.from]);
/** How many of the values are the person's, the set's, the caravan's, and how many of the set do not go. */
const counts = (b) => { const { counts: { edit, set, caravan }, lost } = new LaunchRows(b); return [edit, set, caravan, lost.length]; };
const lost = (b) => new LaunchRows(b).lost.map(({ name, value, why }) => [name, value, why]);
/** Whether the values of the rows are the ones the start sends. The window of 0 it sends says no window: the row says the model's. */
const agrees = (b) => {
  const sorted = (values) => JSON.stringify(Object.entries(values).sort()), sent = { ...LaunchConfig.of(b.launch()).values };
  if (sent["u-01"] === "0") delete sent["u-01"];
  const said = Object.fromEntries(new LaunchRows(b).rows.filter((row) => row.value !== undefined).map((row) => [row.id, row.value]));
  return sorted(said) === sorted(sent) || [said, sent];
};
/** The controller, made up: the command it builds of a build's values — each alias's words by its command —, the memory it weighs, and what it was asked. */
class Controller {
  constructor() {
    Object.assign(this, { asks: [], weighs: [], reply: null, refuses: "", memory: { ram: { reserveMiB: 40960, who: "llama.cpp" }, ceiling: { highMiB: 47104, totalMiB: 65536, needMiB: 45056, measured: true, raised: true } } });
    this.ram = new RamPlanAsk({ delay: 0, call: async (path, { body }) => { this.weighs.push(JSON.parse(body)); return this.weigh(); } });
    this.deps = { config: (launch) => this.config(launch), preview: (...said) => this.preview(...said) };
  }

  weigh() { if (!this.memory) throw new Error("down"); return this.memory; }

  /** What a start keeps of the launch, or why it would not start (main.js launchConfig). */
  async config(launch) {
    if (this.refuses) throw new Error(this.refuses);
    return LaunchConfig.of(launch);
  }

  async preview(config, values, engineId, hostId) {
    this.asks.push({ values, engineId, hostId, file: config.MODEL_FILE });
    if (this.reply) return this.reply();
    const line = [["/srv/bin/engine", "service", null], ["--model", "service", null], [config.MODEL_FILE, "service", null]];
    for (const { id, commands } of ALIASES) {
      const of = commands[engineId], value = values?.[id];
      for (const word of !of || value === undefined ? [] : typeof value === "boolean" ? of[value ? "on" : "off"] : of.words) line.push([word.replace("{v}", value), "alias", id]);
    }
    return { ok: true, tokens: line.map(([word]) => word), command: line.map(([word]) => word).join(" "), basis: "values", sources: line.map(([, source]) => source), aliases: line.map(([, , id]) => id) };
  }
}
/** What the controller says of the launch of build window `b`: the asking, the controller, and `go()` — a drawing of the step, which asks. */
const lined = (b = window_()) => {
  const c = new Controller(), line = new LaunchLine(() => c.deps, { ram: c.ram }), at = { b, c, line, drawn: 0, go: () => line.follow(b.launch(), () => { at.drawn += 1; }) };
  at.words = (id) => CellLines.of(line.said(b.launch()), id);
  at.state = () => line.said(b.launch()).state;
  at.ceiling = () => { const { state, text } = line.ceiling(b.launch()); return [state, text]; };
  return at;
};
/** What the step says of the flags the launch of build window `b` sends: those nobody has heard of, and what they were held against. `report`: what the machine's scout read of the engine's
 *  help; `checked`: the help of the build the caravan was checked with. */
const flagged = (b, report = null, checked = null) => { Object.assign(b, { flags: report ? { box: { [b.runner]: report } } : {}, fallback: checked && { flags: checked } });
  const { warning, source } = new LaunchFlags(b, new LaunchRows(b).rows); return [warning, source]; };
/** Every flag of the made-up engine E3, less `gone`. */
const help = (...gone) => ALIASES.flatMap(({ commands: { E3: { words = [], on = [], off = [] } = {} } }) => [...words, ...on, ...off]).filter((word) => word.startsWith("-") && !gone.includes(word));
/** The «Settings» step of the build window on a page of its own, bound as the page binds it. The whole drawing (topology-render.js) and the writing in place (machine-models.js `patchBuild`)
 *  are the page's own; the controller is made up, and so are the windows of a set: what they are opened with is kept in `calls`. With `asks` they are the page's own as well, and
 *  so is the question they put first. */
class Desk {
  constructor({ key = "", stars = [], step = "params", asks = false, ...more } = {}) {
    this.b = with_(key, more);
    this.b.step = step;
    this.c = new Controller();
    this.calls = [];
    this.drawn = [];
    this.doc = new Page(`<main></main><div id="toast"></div>${asks ? QUESTION : ""}`);
    this.main = this.doc.hit("main");
    this.stars = new AliasFavorites(async (_, { id, starred }) => { if (this.down) throw new Error("The controller is away"); return { paramFavorites: [...this.stars.ids.filter((one) => one !== id), ...(starred ? [id] : [])] }; });
    this.stars.ids = stars;
    globalThis.document = this.doc;
    Object.assign(SETTINGS_HANDS, { hosts: [], doc: null, due: null, lit: null, pressed: false, finger: false, thrown: false, touches: new Map() });
    const { b } = this, { defaults, notes, trained, caravan, admin } = b;
    b.bind(this.doc, { ...this.c.deps, ask: async () => this.sets?.(), aliases: async (fresh) => this.aliases?.(fresh), defaults, notes, trained, caravan, admin, favorites: () => this.stars,
      write: async () => ({}), redraw: () => this.draw(), patch: () => this.patch() });
    b.panel._line = new LaunchLine(() => b.panel.deps, { ram: this.c.ram });
    for (const act of asks ? [] : ["open", "rename", "remove", "restore"]) b.panel.editor[act] = (...said) => { this.calls.push([act, ...said]); };
    // The page binds the first two with the step of a saved build (cell-settings.js), and the menus after both (main.js).
    ValueCombo.bind(this.doc);
    SettingsBar.bind(this.doc);
    Object.assign(UI_MENUS, { doc: this.doc, bound: false }).bind();
    this.draw();
  }
  /** The step drawn, and what it asked of the controller answered. */
  static async at(given) { const desk = new Desk(given); await settle(8); return desk; }

  /** The board draws the page whole. */
  draw() { this.drawn.push("page"); MachinePanes.replace(this.main, this.b.paintIt(), () => {}); this.b.mounted(this.doc); return this; }
  /** What says the launch is written where it stands. */
  patch() { this.drawn.push("place"); MachineModels.prototype.patchBuild.call({ build: this.b, map: { plan: null }, buildRailHtml: () => this.b.paintIt() }, this.main, () => {}); return this; }

  get room() { return this.doc.querySelector("[data-launch-settings]"); }
  get foot() { return this.doc.hit("[data-launch-foot]"); }
  get toast() { return seen(this.doc.hit("#toast")); }
  row(id) { return this.doc.hit(`[data-setting-row="${id}"]`); }
  box(id) { return this.row(id).querySelector(".sf-box input") || this.row(id).querySelector(".vc-input"); }
  /** A person's typing in the field of a setting: the keyboard comes, and the field holds `word`. */
  type(id, word) { const box = this.box(id); box.focus(); box.value = word; this.doc.fire("input", { target: box }); return this; }
  /** The keyboard leaves the field it is in. */
  async away() { const box = this.doc.activeElement; this.doc.holds = null; this.doc.fire("focusout", { target: box, relatedTarget: null }); await settle(); await settle(); return this; }
  press(selector) { const el = this.doc.hit(selector); el.focus(); this.doc.fire("click", { target: el }); return this; }
  word(id, word) { return this.press(`[data-launch-set="${id}"][data-launch-word="${word}"]`); }
  tab(id) { return this.press(`[data-setting-tab="${id}"]`); }
  find(words) { const box = this.doc.hit("[data-setting-find]"); box.focus(); box.value = words; this.doc.fire("input", { target: box }); return this; }
  tile(key) { return this.press(`[data-t="machine-build-card"][data-t-id="params:${key}"]`); }
  /** What the «⋯» of the tile of set `key` offers, chosen by its hook. */
  act(key, act) { this.press(`[data-t="machine-build-set-menu"][data-t-id="${key}"]`); return this.press(`[data-t="machine-build-set-act"][data-t-id="${key}:${act}"]`); }
  /** The control that has the keyboard, by what it is of: its setting and its hook. */
  get hand() { const el = this.doc.activeElement; return el === this.doc.body ? "" : [el.closest("[data-setting-row]")?.dataset.settingRow, el.id || el.dataset.t || el.getAttribute("title") || el.tag].filter(Boolean).join(" "); }
}
/** The presses over the table, each with whether it is shut. */
const acts = (at) => at.querySelectorAll(".setting-act").map((one) => seen(one) + (one.disabled ? " (shut)" : ""));
/** The facts with their tips. */
const tips = (at) => at.querySelectorAll('[data-t="machine-build-fact"]').map((one) => [one.dataset.tId, one.dataset.tState, one.getAttribute("title")]);
/** What the step says of itself, in short: its groups with how many rows stand in each. */
const parts = (at) => groups(at).map(([name, rows]) => `${name}: ${rows.length}`);
/** The build window with set `key` taken. */
const with_ = (key, more = {}) => { const b = window_(more); if (key) b.pick("params", key); return b; };
"""

PINS = []


def pin(name, expr, expected, message):
    PINS.append((name, "", expr, expected, message))


def flow(body):
    """An expression that does `body` and answers what it returns."""
    return "await (async () => {" + body + "})()"


# ── the names of the sets ─────────────────────────────────────────────────────────────────────────────────

pin("names", "names(window_())",
    ["Recommended by the maker", "Defaults of the caravan", "262144", "From assembly Q5_K_M · c22019", "From assembly Q4_K_M · c057f0b21"],
    "набор каравана называется «Умолчания Каравана», набор из сборки — «Из сборки», её квант и её номер: не окно и не первые два значения")
pin("names_given", flow("const b = window_(); b.preferences.rename('Loom-30B', 'defaults', 'As always'); b.preferences.rename('Loom-30B', 'cell:c22019', 'For the evening'); return names(b)"),
    ["Recommended by the maker", "As always", "262144", "For the evening", "From assembly Q4_K_M · c057f0b21"],
    "набор переименовали — стоит имя, которое дал человек")
pin("names_ru", flow("await setLang('ru'); try { return names(window_()).slice(0, 4); } finally { await setLang('en'); }"),
    ["Рекомендует производитель", "Умолчания Каравана", "262144", "Из сборки Q5_K_M · c22019"],
    "те же имена словами макета")
pin("names_unbuilt", "[{ key: 'defaults', source: 'caravan', values: { 'u-01': 0 } }, { source: 'cell', cellId: 'c5', detail: '', values: { 'u-01': 8192 } }, { source: 'owner', name: '', values: { 'u-01': 8192 } }]"
    ".map((one) => LaunchSetNames.of(one))",
    ["Defaults of the caravan", "From assembly c5", "window 8k"],
    "имя то же и там, где сборщика рядом нет; квант сборки не известен — остаётся её номер; набор владельца без имени называется по окну, как раньше")
pin("names_apart", flow("const b = window_({ launches: [C1, saved('c22020', { 'u-01': '200576', 'u-02': '4', 'u-12': false }, { fields: { EXTRA_ARGS: '--x' } })] }); return names(b).slice(3)"),
    ["From assembly Q5_K_M · c22019", "From assembly Q5_K_M · c22020"],
    "две сборки одного кванта с разными словами различает номер в имени")


# ── the second line of a tile ─────────────────────────────────────────────────────────────────────────────

pin("tile_words", """[{}, { "u-01": 262144 }, { "u-10": 20, "u-09": 0.8, "u-08": 0.7 }, { "u-10": 20, "u-08": 0.7, "u-02": 4, "u-01": 131072 }, { "u-12": true, "u-11": false },
  { "u-12": true, "u-08": 0.6, "u-01": 262144 }, { "u-12": true, "u-13": 1.1, "u-08": 0.6, "u-01": 262144 }, { "u-05": "q8_0", "u-03": 16384 }, { "u-01": 0, "u-02": 1 }].map((values) => line(values))""",
    ["Not one value is set", "window 262 144", "temperature 0.7 · top-p 0.8 · top-k 20", "window 131 072 · requests 4 · 2 more", "Chat template off · Continuous batching on",
     "window 262 144 · temperature 0.6 · Continuous batching on", "window 262 144 · temperature 0.6 · 2 more", "KV q8_0 · batch 16 384", "window 1 048 576 · requests 1"],
    "вторая строка плитки: окно, запросы, KV, температура, Top-p, Top-k, потом остальные как на /params, короткими именами; до 3 значений видны все, больше 3 — первые 2 и «ещё N»; "
    "переключатели стоят, только если других значений меньше 3; окно 0 — число окна модели; тысячи отделены с 5 цифр")
pin("tile_words_24", flow("more(22); return line({ 'u-02': 2, 'u-08': 0.7, ...Object.fromEntries(Array.from({ length: 22 }, (_, at) => [`u-${51 + at}`, 1])) })"),
    "requests 2 · temperature 0.7 · 22 more", "24 значения: видны 2 и «ещё 22»")
pin("tile_words_switch", flow("more(1); return line({ 'u-01': 262144, 'u-06': true, 'u-13': 1.1, 'u-51': 3 });"), "window 262 144 · Repeat penalty 1.1 · 2 more",
    "чисел хватает — переключатель их места не занимает и тогда, когда на /params он стоит раньше числа: он среди «ещё N»")
pin("context_from_file", """[Q5, "Loom-30B/acme/other/weights.safetensors"].map(file => {
        const b = window_({file, line: { builds: [{ file, gb: 3 }], files: [file] }});
        const row = new LaunchRows(b).rows.find(one => one.id === "u-01");
        return [b.picked.quant === file, row.auto?.word ?? null];
    })""", [[True,"1048576"],[True,None]],
    "The model's window is no automatic argument for a non-GGUF file on this engine.")
pin("tile_words_edges", """[line({ "u-01": 0 }, { file: "", line: { window: null } }), line({ "u-08": "", "u-01": 8192 }), line({ "u-14": true, "u-08": 0.5 }), line({ "u-08": 7 })]""",
    ["window Auto", "window 8192", "temperature 0.5", "This engine does not accept this value"],
    "окно модели не известно — «авто», а не 0; пустое значение не названо; значение, которого запуск не возьмёт, во второй строке не стоит; не войдёт ни одно — стоит причина")
pin("tile_words_fields", "line({ 'u-01': 8192 }, { engine: 'E4' })", "This engine ID starts from its fields, not from alias values", "движок стартует по полям — на плитке причина, а не «ни одного значения»")
pin("tile_words_caravan", """[["E3", Q5], ["E3", ""], ["E9", Q5]].map(([engine, file]) => under(window_({ engine, file }), "defaults"))""",
    ["window 1 048 576 · requests 1 · 6 more", "window 1 048 576 · requests 1 · 6 more", "The caravan sets nothing for this engine"],
    "плитка «Умолчания Каравана» называет то, что Караван поставит сам, вместе с окном модели; движку, которому Караван не задаёт ничего, так и сказано")
pin("tile_words_maker", """[{}, { maker: null }, { maker: null, texts: {} }, { maker: null, texts: null }].map((more) => under(window_(more), "maker"))""",
    ["temperature 0.7 · top-p 0.8 · top-k 20", "Text only", "The maker gives no recommendations", "Reading the saved sets…"],
    "производитель: его числа; есть только текст; не советует ничего; ещё читается — это 4 разных слова")
pin("tile_words_build", """[under(window_(), "cell:c22019"), under(window_({ launches: [saved("c5", null)] }), "cell:c5").slice(0, 34)]""",
    ["window 200 576 · requests 4 · Continuous batching off", "The assembly stands on its fields:"],
    "набор из сборки: её значения; сборка на полях — причина, по которой её взять нельзя")
pin("tile_words_moved", flow("""
        const at = (now) => { const b = window_({ sets: [structuredClone(MINE)], maker: now }), one = card(b, "maker"); return [LaunchSetNames.of(one, b), new SetTile(one, b).words, new SetTile(one, b).warns]; };
        return [at({ "u-08": 0.7 }), at({ "u-08": 1 })];"""),
    [["Recommended by the maker", "changed by you · temperature 0.4", False], ["Recommended by the maker", "the maker changed the numbers", True]],
    "числа производителя менял владелец — строка начинается с «изменено вами», в имени слова «Изменено» нет; производитель с тех пор сменил числа — об этом говорит вся строка, жёлтая")
pin("tile_words_ar", flow("await setLang('ar'); try { return new SetTile(card(window_(), 'set:s-1'), window_()).wordsHtml.match(/<bdi>[^<]*<bdi>262 144<\\/bdi><\\/bdi>/g).length; } finally { await setLang('en'); }"),
    1, "число с пробелом стоит отдельным отрезком: на арабском его половины не меняются местами")


# ── the row of tiles ──────────────────────────────────────────────────────────────────────────────────────

pin("tiles_row", flow("""const b = with_("set:s-1"), all = [...tiles(b).querySelectorAll('[data-t="machine-build-card"]')];
        return all.map((one) => [one.dataset.buildKey, one.dataset.tState, one.getAttribute("aria-pressed"), one.getAttribute("aria-disabled"), one.querySelector("strong").textContent]);"""),
    [["maker", "ok", "false", None, "Recommended by the maker"], ["defaults", "ok", "false", None, "Defaults of the caravan"], ["set:s-1", "on", "true", None, "262144"],
     ["cell:c22019", "ok", "false", None, "From assembly Q5_K_M · c22019"], ["cell:c057f0b21", "ok", "false", None, "From assembly Q4_K_M · c057f0b21"], ["draft", "dim", "false", "true", "Draft"]],
    "ряд плиток по порядку: производитель, Караван, наборы владельца, наборы из сборок, последним «Черновик» — без правок он тусклый и нажать его нельзя; выбранная плитка нажата")
pin("tiles_read", flow("""const none = seen(tile(window_(), "draft")), b = edited("set:s-1", "u-01", 131072); return [seen(tile(b, "maker")), seen(tile(b, "draft")), none, tile(b, "draft").dataset.tState,
        tiles(b).querySelector(".set-tiles").getAttribute("aria-label"), tile(b, "draft").closest(".set-tile").classList.contains("is-draft")];"""),
    ["Recommended by the maker temperature 0.7 · top-p 0.8 · top-k 20", "Draft from “262144” · changed 1", "Draft no changes", "on", "Sets", True],
    "на плитке две строки: имя и главное о наборе; у черновика — из чего он вырос и сколько изменено")
pin("tiles_none", """[seen(tiles(window_({ engine: "" })).body), new SetTiles(window_({ engine: "" })).html()]""", ["", ""], "движок не выбран — наборов нет, и ряда нет")
pin("tiles_tip", flow("""const b = window_(); return ["maker", "defaults", "set:s-1", "cell:c057f0b21", "draft"].map((key) => tip(b, key));"""),
    ["Recommended by the maker: Temperature: 0.7 · Nucleus: 0.8 · First words: 20 · the rest: the caravan's defaults",
     "Defaults of the caravan: Context window: Trained window: 1 048 576 tokens · Parallel requests: 1 · KV cache type: q8_0 · Batch size: 1024 · Micro batch: 1024 · Flash attention: On · KV on the card: On · Chat template: On",
     "262144: Context window: 262 144 · Temperature: 0.6 · Continuous batching: On · the rest: the caravan's defaults",
     "From assembly Q4_K_M · c057f0b21: Context window: 8192 · Temperature: 0.5 · more fields of the assembly: 1", "Draft: no changes"],
    "подсказка плитки называет имя и все значения набора, тысячи отделены; что встанет под набор — тоже сказано")
pin("tiles_tip_lost", flow("""const sets = [{ ...structuredClone(OWN), values: { "u-14": true, "u-02": 4 } }]; return tip(window_({ sets }), "set:s-1");"""),
    "262144: Parallel requests: 4 · Trust the model's code: On (Not available in this engine) · the rest: the caravan's defaults", "значение, которое в запуск не войдёт, названо в подсказке с причиной")
pin("tiles_tip_draft", flow("""const b = edited("set:s-1", "u-01", 131072); return tip(b, "draft");"""),
    "Draft: from “262144” · changed 1 · Context window: 131 072 · Temperature: 0.6 · Continuous batching: On · the rest: the caravan's defaults", "подсказка черновика говорит, из чего он вырос, и называет все его значения")
pin("tiles_tip_maker", flow("""const at = (now) => tip(window_({ sets: [structuredClone(MINE)], maker: now }), "maker"); return [at({ "u-08": 0.7 }), at({ "u-08": 1, "u-01": 131072 })];"""),
    ["Recommended by the maker: Temperature: 0.4 · the rest: the caravan's defaults · Edited by the owner: 2026-12-01",
     "Recommended by the maker: Temperature: 0.4 · the rest: the caravan's defaults · Edited by the owner: 2026-12-01 · The maker now recommends different values: Context window: 131 072 · Temperature: 1"],
    "числа производителя менял владелец — подсказка говорит когда; производитель с тех пор сменил числа — названы новые, по именам настроек, а не ID")
pin("tiles_dim", flow("""const b = window_({ maker: null, texts: {}, launches: [saved("c5", null, { fields: { EXTRA_ARGS: "--x" } })] }); return ["maker", "cell:c5"].map((key) => { const one = tile(b, key); return [one.dataset.tState, one.getAttribute("aria-disabled"), tip(b, key).slice(0, 62)]; });"""),
    [["dim", "true", "Recommended by the maker: The maker gives no recommendations"], ["dim", "true", "From assembly Q5_K_M · c5: The assembly stands on its fields: "]],
    "набор взять нельзя — плитка тусклая и не нажимается, причина на ней и в подсказке")
pin("tiles_warn", flow("""const at = (now) => { const b = window_({ sets: [structuredClone(MINE)], maker: now }); return tile(b, "maker").querySelector("small").classList.contains("is-warn"); }; return [at({ "u-08": 0.7 }), at({ "u-08": 1 })];"""),
    [False, True], "производитель сменил числа — вторая строка плитки жёлтая")
pin("tiles_across", "[2, 3, 5, 6, 7, 8, 9, 12].map((n) => { const { narrow, wide } = SetTiles.across(n); return [narrow, wide]; })",
    [[2, 2], [3, 3], [5, 5], [3, 6], [4, 7], [4, 7], [4, 7], [4, 7]],
    "сколько плиток в ряду: в широком блоке все, но не больше 7; уже — до 5 в один ряд, 6–8 в два, больше — по 4")
pin("tiles_across_said", flow("const b = window_(); return tiles(b).querySelector('.set-tiles').getAttribute('style');"), "--tiles:3;--tiles-wide:6", "ряд знает свои числа вместе с плиткой «Черновик»")
pin("tiles_menu", flow("""const moved = window_({ sets: [structuredClone(OWN), structuredClone(MINE)], maker: { "u-08": 1 } }), none = window_({ maker: null, texts: {} }), text = window_({ maker: null });
        return [menu(window_(), "maker"), menu(moved, "maker"), menu(none, "maker"), menu(text, "maker"), menu(moved, "defaults"), menu(moved, "set:s-1"), menu(moved, "cell:c22019"), menu(moved, "draft"), menu(edited("maker", "u-08", 1), "draft")];"""),
    [["Edit set", "The maker's text", "Rename"], ["Restore the maker’s values", "Edit set", "The maker's text", "Rename"], ["Fill in…"], ["Fill in…", "The maker's text"], ["Rename"],
     ["Rename", "Edit set", "Delete"], ["Save as a set…", "Rename"], None, ["Save as a set…", "Discard draft"]],
    "меню «⋯» плитки — те же дела, что были кнопками окна набора; у пустого черновика дел нет")
pin("tiles_menu_bare", flow("""const b = window_({ launches: [saved("c5", null)] }); return menu(b, "cell:c5");"""), ["Rename"], "сборка на полях не держит значений: сохранять набором нечего")
pin("tiles_menu_viewer", flow("""const more = { admin: false }, b = edited("set:s-1", "u-01", 8192, more); return [...["maker", "defaults", "set:s-1", "cell:c22019", "draft"].map((key) => menu(b, key)), menu(window_({ admin: false, maker: null, texts: {} }), "maker")];"""),
    [["The maker's text", "Rename"], ["Rename"], ["Rename"], ["Rename"], ["Discard draft"], None],
    "без прав администратора: имя для себя, текст производителя и свой черновик; наборы, общие для всех, не меняются")
pin("tiles_menu_hooks", flow("""const at = tile(window_(), "set:s-1").closest(".set-tile"), toggle = at.querySelector("[data-ui-menu-toggle]"), last = [...at.querySelectorAll('[role="menuitem"]')].at(-1);
        return [toggle.getAttribute("aria-label"), toggle.dataset.t, toggle.dataset.tId, last.dataset.setAct, last.dataset.setOf, last.dataset.t, last.dataset.tId, at.querySelector(".ui-menu-list").getAttribute("popover"), at.querySelector("button").querySelector("[data-ui-menu-toggle]")];"""),
    ["What to do with the set “262144”", "machine-build-set-menu", "set:s-1", "remove", "set:s-1", "machine-build-set-act", "set:s-1:remove", "manual", None],
    "кнопка «⋯» называет свой набор; пункт знает дело и набор; список открывается поверх страницы; «⋯» стоит рядом с плиткой, а не внутри её кнопки")
pin("tiles_menu_stays", flow("""const b = window_(), room = `<section data-setting-room>${new SetTiles(b).html()}</section>`, at = new Page(`<main>${room}</main>`), of = (key, what) => at.hit(`[data-t-id="params:${key}"]`).closest(".set-tile").querySelector(what);
        const toggle = of("set:s-1", "[data-ui-menu-toggle]"), list = of("set:s-1", ".ui-menu-list"), told = () => [list.hidden, toggle.getAttribute("aria-expanded"), of("maker", ".ui-menu-list").hidden, at.activeElement === toggle];
        toggle.focus(); UI_MENUS.show(list, toggle); const open = told(); SettingsPaint.write(at, at.hit("[data-setting-room]"), room); const drawn = told();
        const other = new Page(`<main>${room}</main>`), keys = LaunchKeys.held(at); LaunchKeys.resume(other.body, keys); const again = other.hit('[data-t="machine-build-set-menu"][data-t-id="set:s-1"]');
        return [open, drawn, [again.getAttribute("aria-expanded"), again.closest(".ui-menu").querySelector(".ui-menu-list").hidden]];"""),
    [[False, "true", True, True], [False, "true", True, True], ["true", False]], "меню плитки открыто, а шаг перерисовали — на месте или заново: оно остаётся открытым, другие закрыты, клавиатура на той же кнопке")
pin("tiles_fixed", flow("""const b = with_("set:s-1"); b.fix(); return [[...tiles(b).querySelectorAll('[data-t="machine-build-card"]')].map((one) => one.getAttribute("aria-disabled")), tile(b, "set:s-1").dataset.tState, menu(b, "set:s-1")];"""),
    [["true"] * 6, "on", None], "сборка зафиксирована: плитки на месте, выбранная видна, но нажать нельзя, и меню нет")


# ── the draft and the set it grew from ────────────────────────────────────────────────────────────────────

KINDS = """[["set:s-1", "u-01", 131072], ["maker", "u-08", 0.9], ["defaults", "u-03", 2048], ["cell:c22019", "u-01", 8192], ["", "u-03", 2048]]"""
pin("draft_from", KINDS + """.map(([key, id, value]) => { const b = edited(key, id, value); return [b.picked.params, drafted(b), b.draft.was(id), b.launch().values[id]]; })""",
    [["draft", "from “262144” · changed 1", "262144", 131072], ["draft", "from “Recommended by the maker” · changed 1", "0.7", 0.9], ["draft", "from “Defaults of the caravan” · changed 1", "1024", 2048],
     ["draft", "from “From assembly Q5_K_M · c22019” · changed 1", "200576", 8192], ["draft", "no set · changed 1", "1024", 2048]],
    "изменили значение — выбран «Черновик»: он называет набор, из которого вырос, любого вида, и сколько изменено; «было» — значение того набора, а нет его — Каравана")
pin("draft_undo", KINDS + """.map(([key, id, value]) => { const b = edited(key, id, value); b.draft.undo(); return [b.picked.params, drafted(b), kept(), b.launch().values[id] === value]; })""",
    [["set:s-1", "no changes", None, False], ["maker", "no changes", None, False], ["defaults", "no changes", None, False], ["cell:c22019", "no changes", None, False], ["", "no changes", None, False]],
    "«Отменить» возвращает набор, из которого вырос черновик: любого вида, а без набора — «без набора»; черновика больше нет, плитка говорит «правок нет»")
pin("draft_undo_fixed", flow("""const b = edited("set:s-1", "u-01", 131072); b.fix(); return [b.draft.undo(), b.picked.params, drafted(b), kept()?.values["u-01"]];"""),
    [False, "draft", "from “262144” · changed 1", 131072], "сборка зафиксирована: черновик не отменить")
pin("draft_back", flow("""const b = edited("set:s-1", "u-01", 131072); b.edit("u-08", 0.9); const two = drafted(b); b.edit("u-08", 0.6); const one = drafted(b); b.edit("u-01", 262144);
        return [two, one, drafted(b), b.picked.params, kept()];"""),
    ["from “262144” · changed 2", "from “262144” · changed 1", "no changes", "set:s-1", None],
    "вернули прежнее число руками — это больше не правка; правок не осталось — снова стоит сам набор")
pin("draft_stays", flow("""const b = edited("set:s-1", "u-01", 131072); b.pick("params", "maker"); const away = [b.picked.params, drafted(b), b.launch().values["u-01"]];
        b.pick("params", "draft"); return [...away, b.launch().values["u-01"], b.sets[0].values["u-01"]];"""),
    ["maker", "from “262144” · changed 1", None, 131072, 262144],
    "взяли другой набор — черновик остаётся на своей плитке; нажали его — правки вернулись; сам набор не менялся")
pin("draft_reload", flow("""edited("set:s-1", "u-01", 131072); const b = window_(); const before = [b.picked.params, drafted(b)]; b.pick("params", "draft"); b.draft.undo(); return [...before, b.picked.params];"""),
    ["", "from “262144” · changed 1", "set:s-1"], "страницу открыли заново: черновик на своей плитке и помнит, из чего вырос")
pin("draft_gone", flow("""edited("set:s-1", "u-01", 131072).edit("u-08", 0.9); const b = window_({ sets: [] }); b.pick("params", "draft"); const said = [drafted(b), b.draft.was("u-08")]; b.draft.undo(); return [...said, b.picked.params];"""),
    ["its set is gone · changed 2", "0.6", ""], "набора, из которого вырос черновик, больше нет: черновик остаётся и говорит об этом, считает по прежним числам набора; «Отменить» — «без набора»")
pin("draft_gone_back", flow("""edited("set:s-1", "u-01", 131072); const b = window_({ sets: [] }); b.pick("params", "draft"); b.edit("u-01", 262144); return [b.picked.params, drafted(b).split(" · ")[0], b.launch().values["u-08"], kept()?.values["u-01"]];"""),
    ["draft", "its set is gone", 0.6, 262144], "правку поверх пропавшего набора вернули к прежнему числу: черновик остаётся — кроме него, эти значения не помнит никто")
pin("draft_unread", flow("""edited("set:s-1", "u-01", 131072); const said = []; for (const read of ["asking", "failed"]) { const b = window_({ sets: [] }); Object.assign(b, { read, everRead: false }); b.pick("params", "draft"); said.push([drafted(b), b.draft.was("u-01")]); b.edit("u-01", 262144); said.at(-1).push(b.picked.params, kept()?.values["u-01"]); b.edit("u-01", 131072); }
        const b = edited("cell:c22019", "u-01", 8192), other = window_({ sets: [], launches: [C2] }); Object.assign(other, { read: "asking", everRead: false }); return [...said, drafted(other)];"""),
    [["Reading the saved sets…", "262144", "draft", 262144], ["The saved sets could not be read.", "262144", "draft", 262144], "its set is gone · changed 1"],
    "наборы ещё читаются или не прочитались — плитка черновика так и говорит, а не «набора больше нет»; вернули прежнее число — черновик остаётся: набора, который встал бы на его место, страница не знает; negative: сборка, из которой он вырос, пропала — доска её знает и без наборов")
pin("draft_old", """[{ baseId: "" }, { baseId: "s-1" }, { baseId: "s-9" }, { baseId: "s-1", base: { key: 5 } }].map((more) => { keeps({ values: { "u-01": 131072, "u-08": 0.6, "u-12": true }, fields: {}, omitted: [], runner: "llama-server", ...more });
        const b = window_(); b.pick("params", "draft"); const said = [b.preferences.state, drafted(b)]; b.draft.undo(); return [...said, b.picked.params]; })""",
    [["read", "changed 3", ""], ["read", "from “262144” · changed 1", "set:s-1"], ["read", "its set is gone · changed 3", ""], ["read", "from “262144” · changed 1", "set:s-1"]],
    "черновики прежних версий читаются: база не записана — «изменено N» без имени; записан набор владельца — он и назван; его больше нет — сказано; испорченная база не мешает прочитать черновик")
pin("draft_other_hand", flow("""edited("set:s-1", "u-01", 131072); const sets = [{ ...structuredClone(OWN), values: { "u-01": 8192, "u-08": 0.6, "u-12": true } }], b = window_({ sets }); b.pick("params", "draft");
        const said = [drafted(b), b.draft.was("u-01")]; b.draft.undo(); return [...said, b.launch().values["u-01"]];"""),
    ["from “262144” · changed 1", "262144", 8192], "набор тем временем сменил другой человек: «было» говорит то, что видел автор правки; «Отменить» ставит набор, какой он сейчас")
pin("draft_taken_away", flow("""const b = edited("set:s-1", "u-08", ""); const own = [drafted(b), "u-08" in b.launch().values, "u-08" in kept().values]; const c = edited("", "u-03", "");
        const sent = LaunchConfig.of(c.launch()).values; return [...own, drafted(c), "u-03" in sent, "u-04" in sent];"""),
    ["from “262144” · changed 1", False, False, "no set · changed 1", False, True],
    "«×» убирает значение: из набора его больше нет, и записи о нём тоже; значение Каравана убрано — запуск его не шлёт, решит движок")
pin("draft_window_zero", """[["", 0], ["defaults", 0], ["set:s-1", 0]].map(([key, value]) => { const b = edited(key, "u-01", value); return [b.picked.params, drafted(b)]; })""",
    [["", "no changes"], ["defaults", "no changes"], ["draft", "from “262144” · changed 1"]], "пустое окно — окно модели: где его никто не задавал, это не правка")
pin("draft_shut", flow("""store.shut = true; const b = edited("set:s-1", "u-01", 131072); const said = [b.preferences.state, b.picked.params, drafted(b)]; b.draft.undo(); return [...said, b.picked.params];"""),
    ["failed", "draft", "from “262144” · changed 1", "set:s-1"], "хранилище браузера закрыто: черновик живёт в этом сеансе и так же возвращает свой набор")
pin("draft_one", flow("""const b = edited("set:s-1", "u-01", 131072); b.pick("params", "maker"); b.edit("u-08", 0.9); return [drafted(b), b.launch().values["u-01"] ?? null];"""),
    ["from “Recommended by the maker” · changed 1", None], "черновик один на модель и движок: правка поверх другого набора заменяет прежний")


# ── what the launch starts with, setting by setting ───────────────────────────────────────────────────────

CARAVAN = [["Parallel requests", "1", "caravan"], ["Batch size", "1024", "caravan"], ["Micro batch", "1024", "caravan"], ["KV cache type", "q8_0", "caravan"],
           ["Flash attention", "on", "caravan"], ["KV on the card", "on", "caravan"], ["Chat template", "on", "caravan"]]
pin("rows_none", "[told(window_()), counts(window_())]", [[["Context window", "1 048 576", "caravan"], *CARAVAN], [0, 0, 8, 0]],
    "набор не выбран: в запуске стоит то, что добавит Караван, и окно модели — 8 значений, а не «значения не заданы»")
pin("rows_maker", "[told(with_('maker')), counts(with_('maker'))]",
    [[["Context window", "1 048 576", "caravan"], *CARAVAN[:-1], ["Temperature", "0.7", "set"], ["Nucleus", "0.8", "set"], ["First words", "20", "set"], CARAVAN[-1]], [0, 3, 8, 0]],
    "числа производителя: 3 из набора и 8 от Каравана — 11 значений")
pin("rows_kinds", """["set:s-1", "defaults", "cell:c22019"].map((key) => [counts(with_(key)), told(with_(key))[0]])""",
    [[[0, 3, 7, 0], ["Context window", "262 144", "set"]], [[0, 0, 8, 0], ["Context window", "1 048 576", "caravan"]], [[0, 3, 0, 0], ["Context window", "200 576", "set"]]],
    "набор владельца стоит поверх Каравана; у «Умолчаний Каравана» всё от Каравана; под набор из сборки Караван не добавляет ничего: сборка стартует своими значениями")
pin("rows_draft", flow("""const b = edited("set:s-1", "u-01", 131072); b.edit("u-03", 2048); const row = (id) => { const one = new LaunchRows(b).rows.find((row) => row.id === id); return [one.shown, one.from, one.changed, one.was]; };
        return [counts(b), row("u-01"), row("u-03"), row("u-08"), row("u-02")];"""),
    [[2, 2, 6, 0], ["131 072", "edit", True, "262 144"], ["2048", "edit", True, "1024"], ["0.6", "set", False, "not set"], ["1", "caravan", False, "not set"]],
    "черновик: изменённое стоит как «изменено вами» и помнит прежнее число — из набора или от Каравана; остальное — из набора, из которого он вырос, и от Каравана")
pin("rows_draft_kinds", """[["defaults", "u-03", 2048], ["cell:c22019", "u-01", 8192], ["", "u-01", 8192]].map(([key, id, value]) => { const b = edited(key, id, value), row = new LaunchRows(b).rows.find((row) => row.id === id); return [counts(b), row.was]; })""",
    [[[1, 0, 7, 0], "1024"], [[1, 2, 0, 0], "200 576"], [[1, 0, 7, 0], "1 048 576"]],
    "правка поверх «Умолчаний Каравана», набора из сборки и без набора: счёт делит значения по источнику; окно никто не задавал — «было» называет окно модели")
pin("rows_agree", """["E3", "E9"].flatMap((engine) => ["", "maker", "defaults", "set:s-1", ...(engine === "E3" ? ["cell:c22019"] : [])].flatMap((key) => [agrees(with_(key, { engine })), agrees(edited(key, "u-08", 0.9, { engine })), agrees(edited(key, "u-01", "", { engine }))]))""",
    [True] * 27, "значения строк — ровно те, что уйдут в запуск: на каждом движке, с каждым набором, с правкой и без неё, с убранным значением")
pin("rows_away", flow("""const b = edited("", "u-03", ""), row = new LaunchRows(b).rows.find((one) => one.id === "u-03"); const c = edited("set:s-1", "u-01", 0), window = new LaunchRows(c).rows[0];
        return [[row.shown, row.from, row.changed, row.was], counts(b), agrees(b), [window.shown, window.from, window.was], counts(c)];"""),
    [["", "edit", True, "1024"], [0, 0, 7, 0], True, ["1 048 576", "edit", "262 144"], [1, 2, 7, 0]],
    "значение убрали: строка остаётся среди изменённых, говорит «было», а в счёте её нет — решит движок; окно убрали — в запуск идёт окно модели, и оно в счёте")
pin("rows_wrong", flow("""const b = edited("set:s-1", "u-08", 9), { rows, wrong } = new LaunchRows(b), row = rows.find((one) => one.id === "u-08");
        return [[row.word, row.from, row.why], wrong?.id, counts(b), "u-08" in LaunchConfig.of(b.launch()).values, new LaunchRows(with_("set:s-1")).wrong];"""),
    [["9", "edit", "Out of range: 0–2."], "u-08", [0, 2, 7, 0], False, None], "число вне границ остаётся в поле с причиной, в запуск не идёт и в счёт не входит")
pin("rows_wrong_window", flow("""const b = edited("set:s-1", "u-01", -5), [row] = new LaunchRows(b).rows; return [row.word, row.from, row.why, counts(b)];"""),
    ["-5", "edit", "Out of range: 0–2 097 152.", [0, 2, 7, 0]], "негодное окно в счёт не входит, хотя у модели есть своё: с этим числом не запустится ничего")
pin("rows_lost", flow("""const sets = [{ ...structuredClone(OWN), values: { "u-14": true, "u-08": 7, "u-77": "x", "u-02": 4 } }], b = with_("set:s-1", { sets });
        const row = new LaunchRows(b).rows.find((one) => one.id === "u-08"); b.edit("u-02", 5); return [lost(with_("set:s-1", { sets })), [row.shown, row.refusal, row.from], counts(with_("set:s-1", { sets })), lost(b).length, agrees(b), lost(with_("set:s-1", { engine: "E4", sets: [{ ...structuredClone(OWN), values: { "u-01": 0 } }] }))];"""),
    [[["Trust the model's code", "on", "Not available in this engine"], ["Temperature", "7", "Out of range: 0–2."], ["u-77", "x", "The caravan has no such alias"]], ["", None, ""], [0, 1, 7, 3], 3, True, [["Context window", "Trained window", "This engine ID starts from its fields, not from alias values"]]],
    "значения набора, которые не войдут в запуск, названы с именем, числом и причиной — и тогда, когда поверх набора есть правка; строка такой настройки пуста, а не красная; окно 0 — словами «окно модели», а не нулём")
pin("rows_fields_engine", """(() => { const b = with_("set:s-1", { engine: "E4" }), at = new LaunchRows(b); return [at.rows.filter((row) => row.value !== undefined || row.auto).length, counts(b).slice(0, 3), at.lost.length]; })()""",
    [0, [0, 0, 0], 3], "движок стартует по полям: ни одно значение в запуск не идёт, значения набора названы как те, что не войдут")
pin("rows_unread", flow("AliasCatalogReader.PAGE.data = null; const b = window_(); return [new LaunchRows(b).rows, new LaunchRows(b).wrong];"), [[], None], "алиасы не прочитаны — строк нет, и ничего не выдумано")


# ── what the controller says of the launch: its command and its memory ceiling ────────────────────────────

pin("line_asked", flow("""const at = lined(with_("set:s-1")), first = [at.go(), at.go(), at.state(), at.ceiling()]; await settle(8);
        return [first, at.go(), at.state(), at.words("u-01"), at.words("u-13"), at.ceiling(), [at.c.asks.length, at.c.weighs.length, at.c.asks[0].engineId, at.c.asks[0].hostId, at.c.asks[0].values["u-01"], at.c.weighs[0].engineId, at.c.weighs[0].values["u-01"]]];"""),
    [[True, False, "asking", ["asking", "counting…"]], False, "ready", ["--ctx-size", "262144"], [], ["ceiling", "46\u00a0GiB"], [1, 1, "E3", "box", "262144", "E3", "262144"]],
    "команда и предел памяти спрошены один раз на запуск: с его айдишником, машиной и значениями; ответ называет слова каждой настройки")
pin("line_stays", flow("""const at = lined(with_("set:s-1")); at.go(); await settle(8); const values = [131072, 65536, 32768], burst = values.map((value) => { at.b.edit("u-01", value); return at.go(); });
        const moving = [at.state(), at.words("u-01"), at.words("u-13"), at.ceiling()]; await settle(8); return [burst, moving, at.state(), at.words("u-01"), at.c.asks.map((one) => one.values["u-01"]), at.c.weighs.length];"""),
    [[True, True, True], ["asking", ["--ctx-size", "262144"], None, ["asking", "counting…"]], "ready", ["--ctx-size", "32768"], ["262144", "32768"], 2],
    "значение ведут по ползунку: спрошено только последнее; прежние слова команды стоят, пока нет новых, а прежний предел памяти — нет")
pin("line_other", flow("""const at = lined(with_("set:s-1")), said = []; for (const [kind, key] of [["quant", Q4], ["engine", "E9"]]) { at.go(); await settle(8); at.b.pick(kind, key); const { state, words } = at.line.said(at.b.launch()); at.go();
          said.push([state, words, at.state(), at.line.said(at.b.launch()).words]); await settle(8); said.push([at.state(), at.words("u-01")]); } return said;"""),
    [["asking", [], "asking", []], ["ready", ["--ctx-size", "262144"]], ["asking", [], "asking", []], ["ready", ["--max-model-len", "262144"]]],
    "выбран другой файл или айдишник: слова прежней команды не стоят — это команда другого запуска")
pin("line_other_machine", flow("""const at = lined(with_("set:s-1")); at.go(); await settle(8); const there = { ...at.b.launch(), host: "shelf" }, { state, words } = at.line.said(there); return [at.state(), state, words];"""),
    ["ready", "asking", []], "выбрана другая машина: слова команды прежней машины не стоят")
pin("line_refused", flow("""const at = lined(with_("set:s-1")); at.c.refuses = "There is no room for the projector."; at.go(); await settle(8); const said = at.line.said(at.b.launch()), local = [said.state, CellLines.gap(said), at.ceiling(), at.go()];
        const own = lined(with_("set:s-1")); own.c.reply = () => { throw Object.assign(new Error("400"), { data: { ok: false, error: "No such version on this machine." } }); }; own.go(); await settle(8); const theirs = own.line.said(own.b.launch());
        return [local, [theirs.state, CellLines.gap(theirs), own.ceiling()]];"""),
    [["refused", "There is no room for the projector.", ["failed", "unknown"], False], ["refused", "No such version on this machine.", ["ceiling", "46\u00a0GiB"]]],
    "запуску отказали — страница или контроллер: на месте команды стоит причина; предел памяти известен там, где его взвесили")
pin("line_down", flow("""const at = lined(with_("set:s-1")); let now = 0; at.line.lines.now = () => now; at.c.reply = () => { throw new Error("no network"); }; at.go(); await settle(8); const said = at.line.said(at.b.launch()), first = [said.state, CellLines.gap(said), at.go()];
        at.c.reply = null; now = CellLines.PATIENCE + 1; const again = at.go(); await settle(8); return [first, again, at.state()];"""),
    [["unavailable", "The controller did not return a command.", False], True, "ready"], "контроллер не ответил: так и сказано, и рисование позже спрашивает снова")
pin("line_late", flow("""const at = lined(with_("set:s-1")), waits = []; at.c.reply = () => new Promise((done) => waits.push(done)); at.go(); await settle(8); at.b.edit("u-01", 8192); at.go(); await settle(8);
        const reply = (word) => ({ ok: true, tokens: ["--ctx-size", word], command: "", sources: ["alias", "alias"], aliases: ["u-01", "u-01"] }); waits[1](reply("8192")); await settle(8); const drawn = at.drawn; waits[0](reply("262144")); await settle(8); return [at.words("u-01"), at.state(), at.drawn - drawn];"""),
    [["--ctx-size", "8192"], "ready", 0], "ответ на прежний вопрос пришёл после нового: он не показан, и страница не перерисована")
pin("line_late_launch", flow("""const at = lined(with_("set:s-1")); let filled; const wait = new Promise((done) => { filled = done; }); at.c.config = async (launch) => { if (launch.values["u-01"] === 262144) await wait; return LaunchConfig.of(launch); };
        at.go(); await settle(8); at.b.edit("u-01", 8192); at.go(); await settle(8); filled(); await settle(8); return [at.c.weighs.map((one) => one.values["u-01"]), at.ceiling()];"""),
    [["8192"], ["ceiling", "46\u00a0GiB"]], "прежний запуск собран позже нового: память взвешивают только у нового, и его ответ остаётся")
pin("line_again", flow("""const at = lined(with_("set:s-1")); at.go(); await settle(8); at.line.again(); const stands = [at.state(), at.words("u-01"), at.ceiling()], asks = at.go(); await settle(8); return [stands, asks, at.state(), at.c.asks.length];"""),
    [["asking", ["--ctx-size", "262144"], ["asking", "counting…"]], True, "ready", 2], "алиасы прочитаны заново: команду того же запуска спрашивают ещё раз, прежние слова стоят")
pin("line_none", flow("""const at = lined(window_({ file: "" })); return [at.go(), at.line.said(null), at.line.ceiling(null)];"""),
    [False, {"state": "none", "words": [], "named": False}, {"state": "none", "text": "once a file is picked", "tip": "The ceiling appears once the engine and its file stand in the assembly."}],
    "запуска ещё нет: ничего не спрошено, предел памяти — «после выбора файла»")
pin("line_unsent", flow("""const at = lined(with_("set:s-1")), kept = LaunchConfig.of; at.c.config = async (launch) => ({ ...LaunchConfig.of(launch), unplaced: ["--spec-type draft: no setting takes it"] }); at.go(); const asking = at.line.unsent(at.b.launch()); await settle(8);
        const said = at.line.unsent(at.b.launch()); at.b.edit("u-01", 8192); at.go(); const again = at.line.unsent(at.b.launch()); at.b.pick("quant", Q4); at.go();
        return [asking, said, again, at.line.unsent(at.b.launch()), at.line.unsent(null)];"""),
    [[], ["--spec-type draft: no setting takes it"], ["--spec-type draft: no setting takes it"], [], []],
    "что выбор модели пишет в запуск, а ни одна настройка не берёт, названо; пока спрашивают заново, эти слова стоят; у другого файла свои слова — прежних там нет")
pin("memory_without_total", flow("""const at = lined(with_("set:s-1"));
        at.c.memory = { need: { cacheMiB: 2048 } }; at.go(); await settle(8);
        const { state, tip } = at.line.ceiling(at.b.launch()); return [state, tip.includes("by. What it holds there"), tip.includes("conversation cache")];"""),
    ["memory", True, True], "A missing memory total and the cache description are separated by one full stop.")
pin("line_ceilings", """await (async () => { const said = []; for (const memory of [{ ram: { reserveMiB: 40960 }, ceiling: { highMiB: 47104, totalMiB: 65536, measured: true, raised: true, needMiB: 45056 } }, { need: { cacheMiB: 2048 }, ceiling: { highMiB: 47104, totalMiB: 65536 } }, { ram: { reserveMiB: 40960 } }, {}, null])
        { const at = lined(with_("set:s-1")); at.c.memory = memory; at.go(); await settle(8); const { state, text, tip } = at.line.ceiling(at.b.launch()); said.push([state, text, tip.slice(0, 60), tip.split("depends on available RAM").length - 1, tip.split("conversation cache").length - 1]); } return said; })()""",
    [["ceiling", "46\u00a0GiB", "memory ceiling 46.0\u00a0GB. The machine will let its assembly ho", 0, 0], ["ceiling", "depends on RAM", "The memory ceiling depends on available RAM at launch. Its p", 1, 1],
     ["memory", "unknown", "The machine has not told of its memory: there is no share to", 0, 0], ["none", "not weighed", "Its need in the machine's memory is weighed by nothing: ther", 0, 0], ["failed", "unknown", "The machine did not answer: the ceiling is not known.", 0, 0]],
    "каждое состояние предела памяти — коротким словом в факте и целой фразой в подсказке, и ничего в ней не сказано дважды")


# ── what the engine is asked to know ──────────────────────────────────────────────────────────────────────

pin("flags_read", """[flagged(with_("set:s-1"), { state: "read", flags: help() }), flagged(with_("set:s-1"), { state: "read", flags: help("--temp", "--cont-batching", "--repeat-penalty") })]""",
    [["", "flags checked against the engine's help on box"],
     ["The engine on box does not know --temp, --cont-batching. The assembly may fail to start.", "flags checked against the engine's help on box"]],
    "справка движка на машине прочитана: названы только те флаги, которые запуск пошлёт и которых в справке нет, — с именем машины")
pin("flags_checked", """[flagged(with_("set:s-1"), null, help("--temp")), flagged(with_("set:s-1"), { state: "failed" }, help()), flagged(with_("set:s-1")), flagged(with_("set:s-1", { engine: "E9" }), null, help())]""",
    [["The checked build does not know --temp. The assembly may fail to start.", "Using the last checked build’s help, not this machine’s"], ["", "Using the last checked build’s help, not this machine’s"],
     ["", "This machine has not reported its build flags"], ["", "This machine has not reported its build flags"]],
    "справку машины не прочитали: сверено со справкой проверенной сборки, и это сказано; не с чем сверить — сказано и это, а флаги не объявлены неизвестными")
pin("flags_words", flow("""const read = (b, ...gone) => flagged(b, { state: "read", flags: help(...gone) })[0], off = edited("set:s-1", "u-12", false), away = edited("set:s-1", "u-08", ""), wrong = edited("set:s-1", "u-08", 9);
        ALIASES.push({ id: "u-60", name: "Experts", group: "g-b", place: 9, role: "moe-layers", template: num(1, 32), comment: "", commands: { E3: { places: { ram: ["--n-cpu-moe", "{v}"], card: ["--moe-on-card"] } } } });
        try { AliasCatalogReader.PAGE.data = answer(); return [read(off, "--cont-batching", "--no-cont-batching"), read(off, "--cont-batching"), read(away, "--temp"), read(wrong, "--temp"), read(edited("", "u-60", { place: "ram", value: "8" }))]; }
        finally { ALIASES.pop(); }"""),
    ["The engine on box does not know --no-cont-batching. The assembly may fail to start.", "", "", "", "The engine on box does not know --n-cpu-moe. The assembly may fail to start."],
    "сверены слова, которые значение напишет: у выключенного переключателя — его слова «выкл», у значения с местом — слова этого места; у убранного и у неверного значения сверять нечего")
pin("flags_none", """[flagged(window_({ engine: "E9" }), { state: "read", flags: [] }), flagged(with_("set:s-1", { engine: "E4" }), { state: "read", flags: [] })]""", [["", ""], ["", ""]],
    "запуск не посылает ни одного флага настроек — о справке не сказано ничего")


# ── the step as a person reads it ─────────────────────────────────────────────────────────────────────────


def step(given, body):
    """The step of a new build drawn on a page of its own, what it asks answered: `d`, the desk made with `given`; `body` returns what is looked at."""
    return flow(f"const d = await Desk.at({given}); {body}")


CARAVAN = ["Added by the caravan", ["u-03", "u-04", "u-06", "u-07", "u-11"]]
MAIN = ["Main", ["u-01", "u-02", "u-05", "u-08", "u-09", "u-10"]]
ACTS = ["Save as set", "New set", "Clear the pick"]
# The drawing of «Save as set» on the accepted pictures of #752: a pile. It is the same on both builds.
PILE = "M3 9H21V20H3ZM5 6H19M8 3H16"

pin("step_none", step("{}", "return [facts(d.room), tips(d.room), acts(d.room), groups(d.room), command(d.room).state, says(d.room), seen(d.foot)];"),
    [["Set not picked", "Starts with 8 values", "Memory ceiling 46 GiB"],
     [["set", "none", "not picked"], ["starts", "known", "added by the caravan 8"],
      ["ceiling", "known", "memory ceiling 46.0\u00a0GB. The machine will let its assembly hold 46.0\u00a0GB of memory: the 44.0\u00a0GB it will hold there, part by part, and room above that a measurement leaves."]],
     ["Save as set (shut)", "New set", "Clear the pick (shut)"], [MAIN, CARAVAN], "ready", [], ""],
    "набор не выбран: видно, сколько значений поставит Караван и сколько памяти дадут; «Убрать выбор» стоит закрытой, а не пропадает; сохранять нечего; нижней строки нет")
pin("step_set", step('{ key: "set:s-1" }', """return [facts(d.room).slice(0, 2), tips(d.room)[1][2], acts(d.room), groups(d.room), ["u-01", "u-02", "u-12", "u-03"].map((id) => read(d.room, id)), d.room.querySelector(".set-fact").getAttribute("title"), seen(d.foot), d.room.querySelector("[data-launch-save] path").getAttribute("d")];"""),
    [["Set 262144", "Starts with 10 values"], "from the set 3, added by the caravan 7", ACTS, [MAIN, ["From the set", ["u-12"]], CARAVAN],
     [["262 144", "From the set. How much the model keeps in mind.", "--ctx-size 262144", "set"], ["1", "Set by the caravan. How many people are answered at once.", "--parallel 1", "caravan"],
      ["on", "", "--cont-batching", "set"], ["1024", "Tokens read at once.", "--batch-size 1024", "caravan"]], None, "", PILE],
    "взят набор: счёт делит значения между набором и Караваном, строки под «Главным» стоят по источнику; в «Главном» пояснение начинается с источника, в других группах источник назвала сама группа")
pin("step_maker", step('{ key: "maker" }', 'return [facts(d.room).slice(0, 2), tips(d.room)[1][2], read(d.room, "u-08"), read(d.room, "u-01"), read(d.room, "u-05")];'),
    [["Set Recommended by the maker", "Starts with 11 values"], "from the set 3, added by the caravan 8", ["0.7", "From the set. How bold the words are.", "--temp 0.7", "set"],
     ["(1 048 576)", "The model's window. How much the model keeps in mind.", "", "caravan"], ["q8_0", "Set by the caravan. Numbers of the cache.", "-ctk q8_0 -ctv q8_0", "caravan"]],
    "набор производителя: 11 значений, 3 из набора и 8 от Каравана; окна никто не задал — поле показывает окно модели и называет источник")
pin("step_draft", step('{ key: "set:s-1" }', """d.type("u-01", "131072"); await settle(8); return [facts(d.room).slice(0, 2), tips(d.room).slice(0, 2).map((one) => one[2]), read(d.room, "u-01"), groups(d.room), bar(d), under(d.b, "draft"), under(d.b, "set:s-1"),
        d.doc.hit('[data-t="machine-build-card"][data-t-id="params:draft"]').getAttribute("aria-pressed"), d.b.sets[0].values["u-01"]];"""),
    [["Set Draft", "Starts with 10 values"], ["A draft from the set “262144”", "from the set 2, changed by you 1, added by the caravan 7"], ["131072", "was 262 144", "--ctx-size 131072", "changed"], [MAIN, ["From the set", ["u-12"]], CARAVAN],
     {"words": "Changed by you: Context window. The launch takes it without saving too.", "presses": ["Discard", "Save as set"]}, "from “262144” · changed 1", "window 262 144 · temperature 0.6 · Continuous batching on", "true", 262144],
    "значение поверх набора поменяли: выбран «Черновик», подсказка факта называет набор, из которого он вырос; строка говорит «было …»; сам набор прежний")
pin("step_edited_group", step('{ key: "set:s-1" }', """d.type("u-03", "2048"); await settle(8); const under = groups(d.room); await d.away(); await settle(8); return [under, groups(d.room), read(d.room, "u-03"), tips(d.room)[1][2]];"""),
    [[MAIN, ["From the set", ["u-12"]], CARAVAN], [MAIN, ["Changed by you", ["u-03"]], ["From the set", ["u-12"]], ["Added by the caravan", ["u-04", "u-06", "u-07", "u-11"]]], ["2048", "was 1024", "--batch-size 2048", "changed"], "from the set 3, changed by you 1, added by the caravan 6"],
    "значение Каравана меняют — строка стоит, где стояла, а не уходит из-под руки; клавиатура ушла — строка перешла в первую группу после «Главного», «Изменено вами»")
pin("step_lost", step('{ key: "set:s-1", sets: [{ ...OWN, values: { "u-01": 262144, "u-08": 9 } }] }', """return [facts(d.room)[1], d.room.querySelector(".setting-fact-more") && seen(d.room.querySelector(".setting-fact-more")), d.room.querySelectorAll(".setting-group").map((one) => seen(one.querySelector(".setting-group-head"))),
        seen(d.doc.hit('[data-t="machine-build-missed"]')), read(d.room, "u-08")];"""),
    ["Starts with 8 values · will not get in 1", "· will not get in 1", ["Main", "Will not get into the launch 1", "Added by the caravan"], "Temperature 9 Out of range: 0–2.", ["(—)", "How bold the words are.", "", "empty"]],
    "значение набора не войдёт в запуск: наверху «не войдёт 1», сразу после «Главного» — группа с именем, числом и причиной; строка настройки пуста")
pin("step_no_use", flow("""adds(LOOP); const d = await Desk.at({ key: "set:s-1", file: "" }), said = [], at = () => said.push([read(d.room, "u-40"), d.row("u-40").querySelectorAll(".sr-field :is(input, button, select)").length, tips(d.room)[1][2], bar(d), acts(d.room)[0], d.b.launch() && "u-40" in LaunchConfig.of(d.b.launch()).values]);
        d.tab("all"); at(); d.word("u-40", "1"); await settle(4); at(); d.b.pick("quant", Q5); d.draw(); await settle(8); at(); d.press("[data-launch-undo]"); await settle(8); at(); return said;"""),
    [[["—", "", "", "empty"], 3, "from the set 3, added by the caravan 7", {"words": "", "presses": []}, "Save as set", None],
     [["on", "was not set", "--loop", "changed"], 3, "from the set 3, changed by you 1, added by the caravan 7", {"words": "Changed by you: Loop. The launch takes it without saving too.", "presses": ["Discard", "Save as set"]}, "Save as set", None],
     [["on", "Does not apply to the model of this assembly", "", "refused"], 3, "from the set 3, added by the caravan 7", {"words": "Changed by you: Loop. Does not apply to the model of this assembly", "presses": ["Discard", "Save as set"]}, "Save as set", False],
     [["—", "Does not apply to the model of this assembly", "", "empty"], 0, "from the set 3, added by the caravan 7", {"words": "", "presses": []}, "Save as set", False]], "настройка, которая к модели не применяется: без кнопок и со словами об этом; человек включил её до выбора файла — строка называет причину и держит кнопки, чтобы убрать правку; значение не уходит в запуск, а старт и набор не закрыты")
pin("step_unplaced", step('{ key: "maker" }', """d.b.makerSkipped = { "Loom-30B": [{ why: "none", flag: "--min-p", words: ["--min-p", "0.05"] }] }; const said = [], at = () => said.push(d.room.querySelectorAll('[data-setting-place="unplaced"]').map((one) => seen(one)));
        d.draw(); at(); d.type("u-08", "1.1"); await d.away(); await settle(4); at(); d.tile("set:s-1"); await settle(4); at(); return said;"""),
    [["Advice with no setting 1 --min-p 0.05 no alias on E3 has the flag --min-p. Add alias"], ["Advice with no setting 1 --min-p 0.05 no alias on E3 has the flag --min-p. Add alias"], []], "у флага из чисел производителя нет настройки: пока стоит его набор или черновик из него, внизу группа «Совет без настройки»; под чужим набором её нет")
pin("step_alone", step('{ engine: "E9" }', "return [facts(d.room).slice(0, 2), tips(d.room)[1], groups(d.room)];"),
    [["Set not picked", "Starts as the engine decides"], ["starts", "none", "Not one value is set"], [["Main", ["u-01", "u-08", "u-09", "u-10"]]]],
    "ни одного значения: «Запустится — как решит движок», а не «0 значений»")
pin("step_no_engine", step('{ engine: "", file: "" }', """const said = [facts(d.room), acts(d.room), groups(d.room), says(d.room), d.room.querySelectorAll(".set-tile").length, d.room.querySelectorAll(".setting-command").length, seen(d.foot), d.room.querySelector(".setting-card").children.map((one) => [one.classes[0], one.children.length])]; d.press('[data-t="machine-build-to-engine"]'); return [said, d.b.step];"""),
    [[["Set not picked"], [], [], [{"words": "Pick an engine ID first: a set belongs to its engine. To step 1", "tone": "", "state": "", "press": "To step 1"}], 0, 0, "", [["setting-say", 1], ["setting-list", 0]]], "engine"],
    "айдишник не выбран: сказано, что сделать, и кнопка ведёт на шаг 1; ни плиток, ни таблицы, ни команды: карточка — одна строка над пустым списком, и по этому стили снимают вторую черту")
pin("step_no_file", step('{ file: "" }', "return [facts(d.room), tips(d.room)[2], groups(d.room), command(d.room), d.room.querySelectorAll('.set-tile').length];"),
    [["Set not picked", "Starts with 8 values", "Memory ceiling once a file is picked"], ["ceiling", "none", "The ceiling appears once the engine and its file stand in the assembly."], [MAIN, CARAVAN], {"state": "none", "words": [], "gap": "A launch needs an engine and a quant."}, 6],
    "квант не выбран: на месте команды сказано, чего не хватает, предел памяти — «после выбора файла»; таблица и наборы работают")
pin("step_unread", flow("""const d = await Desk.at({ key: "set:s-1" }), page = AliasCatalogReader.PAGE, at = () => [facts(d.room), tips(d.room).at(-1), seen(d.doc.hit(".setting-nothing")), command(d.room), groups(d.room), d.room.querySelectorAll(".set-tile").length, seen(d.foot)];
        Object.assign(page, { data: null, call: async () => { throw new Error("down"); } }); d.draw(); await settle(4); const failed = at(); page.asking = new Promise(() => {}); d.draw(); return [failed, at()];"""),
    [[["Set 262144", "Memory ceiling unknown"], ["ceiling", "unread", "The aliases could not be read: the values of this assembly cannot be shown."], "The aliases could not be read: the values of this assembly cannot be shown. Try again",
      {"state": "none", "words": [], "gap": "The aliases could not be read: the values of this assembly cannot be shown."}, [], 0, ""],
     [["Set 262144", "Memory ceiling counting…"], ["ceiling", "unread", "Reading the aliases…"], "Reading the aliases… Try again", {"state": "none", "words": [], "gap": "Reading the aliases…"}, [], 0, ""]],
    "алиасы не прочитаны или ещё читаются: так и сказано на месте таблицы, команды и предела памяти — не «нужны движок и квант», ведь они выбраны")
pin("step_fields", step('{ engine: "E4" }', """const at = () => [facts(d.room), d.room.querySelectorAll('[data-setting-tab], [data-setting-find], [data-setting-row]').length, d.room.querySelectorAll('[data-t="machine-build-missed"]').map((one) => seen(one)), command(d.room).state, seen(d.foot)];
        const none = at(); d.tile("set:s-1"); await settle(4); return [says(d.room), none, at()];"""),
    [[{"words": "strata starts its assemblies by their fields: alias values do not make its line.", "tone": "", "state": "", "press": ""}], [["Set not picked", "Memory ceiling 46 GiB"], 0, [], "ready", ""],
     [["Set 262144", "Memory ceiling 46 GiB"], 0, [f"{name} {value} This engine ID starts from its fields, not from alias values" for name, value in (("Context window", "262 144"), ("Temperature", "0.6"), ("Continuous batching", "on"))], "ready", ""]],
    "движок стартует только по полям: это сказано словами, таблицы и поиска нет, команда есть; значения взятого набора названы как те, что не войдут в запуск")
pin("step_bare", step('{ engine: "E8" }', """const add = d.doc.hit(".setting-nothing a"), said = [facts(d.room).slice(0, 2), seen(d.doc.hit(".setting-nothing")), add.getAttribute("href"), "launchCatalog" in add.dataset, add.classes.includes("ui-btn"), groups(d.room), command(d.room).state]; const guest = await Desk.at({ engine: "E8", admin: false });
        return [said, seen(guest.doc.hit(".setting-nothing"))];"""),
    [[["Set not picked", "Starts as the engine decides"], "The engine whisper has no settings. One can be added on the /params page. Add alias", "/params", True, True, [], "ready"], "The engine whisper has no settings. One can be added on the /params page."],
    "у движка нет ни одной настройки: это сказано, и там же дорога на /params — у администратора")
pin("step_outline", step('{ key: "set:s-1" }', """const card = d.doc.hit(".setting-card"), list = card.querySelector("[data-setting-list]"); d.type("u-01", "8192"); await settle(4);
        return [d.room.children.map((one) => one.classes[0]), card.children.map((one) => one.classes[0]), list.children.map((one) => one.classes.slice(0, 2).join(" ")), d.foot.parentElement.classes[0], d.foot.closest("[data-launch-settings]")];"""),
    [["stage-facts", "setting-card"], ["setting-list", "setting-command"], ["set-tiles", "setting-group is-main", "setting-group is-plain", "setting-group is-plain"], "launch-stage", None],
    "плитки — первая часть того, что листают, над «Главным»; команда — последняя часть карточки и с таблицей не уезжает; нижняя строка стоит под карточкой")
pin("step_fixed", step('{ key: "set:s-1" }', """d.b.assembly.fix(d.b.launch()); d.draw(); await settle(4); const shut = [says(d.room), acts(d.room), facts(d.room).slice(0, 2), groups(d.room), read(d.room, "u-01"), read(d.room, "u-06"), d.room.querySelectorAll(".sr-field input, .sr-field button").length,
          d.room.querySelectorAll('[data-t="machine-build-card"]').map((one) => one.getAttribute("aria-disabled")), d.room.querySelectorAll(".ui-menu-list").length, command(d.room).state, seen(d.foot), d.room.dataset.tState];
        const b = d.b; b.assembly.release(); b.plan = { busy: true, cellId: MachineBuild.KEY }; d.draw(); return [shut, says(d.room), acts(d.room), seen(d.foot)];"""),
    [[[{"words": "The assembly is fixed. Release it with the first switch to change the settings.", "tone": "", "state": "", "press": ""}], [], ["Set 262144", "Starts with 10 values"], [MAIN, ["From the set", ["u-12"]], CARAVAN],
      ["262 144", "From the set. How much the model keeps in mind.", "--ctx-size 262144", "set"], ["on", "", "--flash-attn on", "caravan"], 0, ["true"] * 6, 0, "ready", "", "shut"],
     [{"words": "The assembly is starting. The settings cannot be changed now.", "tone": "", "state": "", "press": ""}], [], ""],
    "сборка зафиксирована или стартует: первая строка говорит почему, значения стоят словами, плитки видны и закрыты, правящих кнопок нет; команда на месте")
pin("step_viewer", step('{ key: "set:s-1", admin: false }', """d.type("u-01", "131072"); await settle(4); return [acts(d.room), bar(d), menu(d.b, "maker"), menu(d.b, "set:s-1"), menu(d.b, "cell:c22019"), menu(d.b, "draft"), d.room.querySelectorAll("[data-launch-star]").length, seen(d.room).includes("Add alias")];"""),
    [["Clear the pick"], {"words": "Changed by you: Context window. The launch takes it without saving too.", "presses": ["Discard"]}, ["The maker's text", "Rename"], ["Rename"], ["Rename"], ["Discard draft"], 0, False],
    "человек без прав администратора правит запуск, но не наборы: ни «Сохранить как набор», ни «Новый набор», ни звёзд, ни «Добавить алиас»")

# ── the lines about the whole step ──

NEEDS = "This model runs its own Python code. Without your trust vLLM will not start it. Trust it only if you trust the model's authors. Trust model code"
UNKNOWN = ("Whether this model loads with its own Python code is not known: one of the files that name it (config.json, tokenizer_config.json, the processor's) gave no answer. If vLLM asks for it at the start, "
           "turn the trust on here. Trust model code")
TRUSTED = {"words": "The assembly trusts the model's code. vLLM will run it on this machine.", "tone": "is-good", "state": "trusted", "press": ""}

pin("say_code", flow("""const said = []; for (const customCode of [true, null, false]) { store = new Store(); const d = await Desk.at({ engine: "E9", line: { builds: [MachineModels.build({ path: Q5, sizeGb: 21, customCode })] } }), was = says(d.room), press = !!d.doc.querySelector("[data-launch-trust]");
          if (press) { d.press("[data-launch-trust]"); await settle(4); } said.push([was, press && [says(d.room), read(d.room, "u-14"), bar(d).words, d.b.launch().values["u-14"]]]); } return said;"""),
    [[[{"words": NEEDS, "tone": "is-warn", "state": "needs", "press": "Trust model code"}], [[TRUSTED], ["on", "was not set", "--trust-remote-code", "changed"], "Changed by you: Trust the model's code. The launch takes it without saving too.", True]],
     [[{"words": UNKNOWN, "tone": "", "state": "unknown", "press": "Trust model code"}], [[], ["on", "was not set", "--trust-remote-code", "changed"], "Changed by you: Trust the model's code. The launch takes it without saving too.", True]],
     [[], False]],
    "у модели свой код: жёлтая строка и кнопка доверия; доверили — спокойная строка, а в таблице стоит настройка с доверием; неизвестно — так и сказано, с той же кнопкой; кода нет — строки нет")
pin("say_sets", step("{}", """const said = [], { b } = d, { sets, makerNow } = b, tiles = () => d.room.querySelectorAll(".set-tile-press").map((one) => seen(one).split(" ").slice(0, 3).join(" ") + (one.getAttribute("aria-disabled") ? " (shut)" : ""));
        for (const [read, everRead, unread] of [["asking", false, 0], ["failed", false, 0], ["read", true, 2], ["asking", true, 0]]) { Object.assign(b, { read, everRead, unread }, everRead ? { sets, makerNow } : { sets: [], makerNow: {} }); d.draw(); said.push([says(d.room), tiles(), under(b, "maker"), groups(d.room).length]); }
        Object.assign(b, { read: "failed", everRead: false, sets: [], makerNow: {} }); d.draw(); d.tile("cell:c22019"); return [said, b.picked.params, facts(d.room)[0]];"""),
    [[[[{"words": "Reading the saved sets… Try again", "tone": "", "state": "", "press": "Try again"}], ["Recommended by the (shut)", "Defaults of the", "From assembly Q5_K_M", "From assembly Q4_K_M", "Draft no changes (shut)"], "Reading the saved sets…", 2],
      [[{"words": "The saved sets could not be read. Try again", "tone": "is-warn", "state": "", "press": "Try again"}], ["Recommended by the (shut)", "Defaults of the", "From assembly Q5_K_M", "From assembly Q4_K_M", "Draft no changes (shut)"], "The saved sets could not be read.", 2],
      [[{"words": "Saved sets that could not be read, left out: 2.", "tone": "is-warn", "state": "", "press": ""}], ["Recommended by the", "Defaults of the", "262144 window 262", "From assembly Q5_K_M", "From assembly Q4_K_M", "Draft no changes (shut)"], "temperature 0.7 · top-p 0.8 · top-k 20", 2],
      [[], ["Recommended by the", "Defaults of the", "262144 window 262", "From assembly Q5_K_M", "From assembly Q4_K_M", "Draft no changes (shut)"], "temperature 0.7 · top-p 0.8 · top-k 20", 2]], "cell:c22019", "Set From assembly Q5_K_M · c22019"],
    "наборы читаются или не прочитаны: так и сказано, и на плитке производителя тоже — не «ничего не рекомендует»; умолчания Каравана и наборы сборок берутся; часть не прочитана — сказано сколько; перечитывают после сохранения — ничего не сказано")
pin("say_retry", step('{ key: "set:s-1" }', """const { b } = d; let asked = 0; d.sets = () => { asked += 1; return { sets: [structuredClone(OWN), { ...structuredClone(OWN), id: "s-2", name: "Second" }], warnings: {}, makerNow: { "Loom-30B": MAKER }, makerEngineId: "E3" }; };
        const said = []; for (const fixed of [false, true]) { if (fixed) b.assembly.fix(b.launch()); Object.assign(b, { read: "failed", everRead: false }); d.draw(); d.press("[data-launch-retry]"); await settle(6); said.push([asked, says(d.room).map((one) => one.words), names(b).includes("Second"), b.picked.params, b.assembly.fixed]); } return said;"""),
    [[1, [], True, "set:s-1", False], [2, ["The assembly is fixed. Release it with the first switch to change the settings."], True, "set:s-1", True]],
    "«Попробовать снова» читает наборы ещё раз и запуск не трогает: набор выбран, зафиксированная сборка остаётся зафиксированной")

# ── the command ──

pin("cmd_step", step('{ key: "set:s-1" }', """const at = () => seen(d.room.querySelector(".setting-command")), shut = at(); d.press("[data-setting-command]"); await settle(2); const open = at(); d.draw(); await settle(4); const kept = at(); d.type("u-01", "8192"); await settle(8); return [shut, open, kept === open, at()];"""),
    ["Launch command … --ctx-size 262144 --parallel 1 --batch-size 1024 --ubatch-size 1024 -ctk q8_0 -ctv q8_0 --flash-attn on --kv-offload --temp 0.6 --jinja --cont-batching Show all",
     "Launch command /srv/bin/engine --model Loom-30B/acme/Q5_K_M/Loom-30B-Q5_K_M.gguf --ctx-size 262144 --parallel 1 --batch-size 1024 --ubatch-size 1024 -ctk q8_0 -ctv q8_0 --flash-attn on --kv-offload --temp 0.6 --jinja --cont-batching Collapse "
     "service part assembly fields alias commands This machine has not reported its build flags", True,
     "New command /srv/bin/engine --model Loom-30B/acme/Q5_K_M/Loom-30B-Q5_K_M.gguf --ctx-size 8192 --parallel 1 --batch-size 1024 --ubatch-size 1024 -ctk q8_0 -ctv q8_0 --flash-attn on --kv-offload --temp 0.6 --jinja --cont-batching Collapse "
     "service part assembly fields alias commands This machine has not reported its build flags"],
    "свёрнутая команда говорит слова настроек, раскрытая — всю, с тем, с чем сверены флаги; доска перерисовала страницу — она так же раскрыта; после правки это «Новая команда»")
pin("cmd_warns", step('{ key: "set:s-1" }', """Object.assign(d.b, { flags: { box: { "llama-server": { state: "read", flags: help("--temp") } } } }); d.c.config = async (launch) => ({ ...LaunchConfig.of(launch), unplaced: ["--spec-type draft: no setting takes it"] }); d.b.panel.line.again(); d.draw(); await settle(8);
        const warns = () => d.room.querySelectorAll('[data-t="machine-build-flags"], [data-t="machine-build-not-sent"]').map((one) => seen(one)), shut = warns(); d.press("[data-setting-command]"); await settle(2); return [shut, warns(), seen(d.room.querySelector(".setting-command")).endsWith("flags checked against the engine's help on box")];"""),
    [["The engine on box does not know --temp. The assembly may fail to start.", "--spec-type draft: no setting takes it"]] * 2 + [True],
    "движок не знает флаг, или выбор модели пишет то, что не берёт ни одна настройка: сказано под командой, и под свёрнутой тоже; раскрытая говорит, с чем сверены флаги")
pin("cmd_gaps", step('{ key: "set:s-1" }', """const said = [], at = async () => { d.b.panel.line.again(); d.draw(); await settle(8); const { state, gap } = command(d.room); said.push([state, gap, groups(d.room).length, facts(d.room)[2]]); };
        d.c.refuses = "There is no room for the projector."; await at(); d.c.refuses = ""; d.c.reply = () => { throw new Error("no network"); }; await at(); d.c.reply = () => new Promise(() => {}); await at(); return said;"""),
    [["refused", "There is no room for the projector.", 3, "Memory ceiling unknown"], ["unavailable", "The controller did not return a command.", 3, "Memory ceiling 46 GiB"], ["asking", "Building the line…", 3, "Memory ceiling 46 GiB"]],
    "команды нет — на её месте причина, а таблица работает; ответ ещё в пути, и прежних слов нет — «Собираю строку…»; предел памяти, который уже известен, команды не ждёт")

# ── the bar ──

pin("foot_names", step('{ key: "set:s-1" }', """const said = []; for (const [id, word] of [["u-01", "8192"], ["u-03", "2048"], ["u-08", "1.2"], ["u-09", "0.5"], ["u-10", "40"]]) { d.type(id, word); await settle(4); said.push(bar(d).words); } return said;"""),
    [f"Changed by you: {names}. The launch takes it without saving too." for names in ("Context window", "Context window, Batch size", "Context window, Temperature, Batch size", "Context window, Temperature, Nucleus and 1 more", "Context window, Temperature, Nucleus and 2 more")],
    "нижняя строка называет до трёх настроек, дальше — «и ещё N»; имена стоят в порядке таблицы: сначала «Главное»")
pin("foot_wrong", step('{ key: "set:s-1" }', """d.type("u-08", "9"); await settle(4); const one = [bar(d), acts(d.room), read(d.room, "u-08"), d.doc.hit('[data-t="machine-build-dirty"]').dataset.tState]; d.type("u-01", "8192"); await settle(4); return [one, bar(d).words, facts(d.room)[1]];"""),
    [[{"words": "Changed by you: Temperature. Out of range: 0–2.", "presses": ["Discard", "Save as set (shut)"]}, ["Save as set (shut)", "New set", "Clear the pick"], ["9", "Out of range: 0–2.", "", "refused"], "refused"],
     "Changed by you: Context window, Temperature. Temperature — Out of range: 0–2.", "Starts with 9 values"],
    "число вне границ: причина стоит в строке и внизу, «Сохранить как набор» закрыта и внизу, и наверху; изменённых несколько — причина названа с именем настройки")
pin("foot_store", step('{ key: "set:s-1" }', """d.type("u-01", "8192"); store.shut = true; d.type("u-01", "4096"); await settle(4); return bar(d);"""),
    {"words": "Changed by you: Context window. The launch takes it without saving too. Browser storage is unavailable. Changes are kept for this session only.", "presses": ["Discard", "Save as set"]},
    "браузер черновик не хранит: внизу сказано и это")
pin("foot_undo", step('{ key: "maker" }', """d.type("u-08", "1.1"); await settle(4); const said = [d.b.picked.params, command(d.room).words.includes("alias: --temp 1.1")]; d.press("[data-launch-undo]"); await settle(8); return [said, d.b.picked.params, d.b.edits, read(d.room, "u-08"), command(d.room).words.includes("alias: --temp 0.7"), seen(d.room.querySelector(".setting-command")).slice(0, 14), seen(d.foot), facts(d.room)[0], kept()];"""),
    [["draft", True], "maker", {}, ["0.7", "From the set. How bold the words are.", "--temp 0.7", "set"], True, "Launch command", "", "Set Recommended by the maker", None],
    "«Отменить» возвращает набор, из которого вырос черновик, его числа и команду; нижней строки больше нет")
pin("foot_save", step('{ key: "set:s-1" }', """const look = ([act, { base, ...rest }]) => [act, { ...rest, base: base?.id ?? null }]; d.type("u-01", "8192"); d.type("u-08", ""); await settle(4); d.press('[data-t="machine-build-save-changed"]'); d.press('[data-t="machine-build-save-set"]'); const both = d.calls.splice(0).map(look);
        d.press('[data-t="machine-build-new-set"]'); const fresh = d.calls.splice(0).map(look); d.press('[data-t="machine-build-save-changed"]'); d.calls[0][1].saved(); const gone = kept(); d.type("u-01", "4096"); d.calls[0][1].saved(); return [both, fresh, gone, !!kept()];"""),
    [[["open", {"values": {"u-01": 8192, "u-12": True}, "runner": "llama-server", "name": "262144", "omitted": [], "base": "s-1"}]] * 2, [["open", {"runner": "llama-server", "base": None}]], None, True],
    "«Сохранить как набор» внизу и наверху открывают одно окно: числа запуска без убранных, поверх своего набора; «Новый набор» — пустое; набор сохранён — черновик забыт, а изменённый за это время остаётся")

# ── the tabs and the search ──

pin("step_tabs", step('{ key: "set:s-1" }', """const at = () => d.room.querySelectorAll("[data-setting-tab]").map((one) => [seen(one), one.getAttribute("aria-pressed"), one.getAttribute("title")]), first = at(); d.tab("all"); const all = [at().map((one) => one[1]), groups(d.room), read(d.room, "u-13"), read(d.room, "u-06")];
        d.find("--top"); const found = [groups(d.room), d.hand]; d.find("zebra"); const none = [groups(d.room), seen(d.doc.hit(".setting-nothing"))]; d.find("KEEPS in mind"); const words = groups(d.room); d.tab("set"); return [first, all, found, none, words, at().map((one) => one[1]), d.doc.hit("[data-setting-find]").value, groups(d.room), d.drawn];"""),
    [[["In the launch", "true", "Everything the model will start with"], ["All 13", "false", "All settings that have a command on this engine ID. An empty field writes nothing into the command"]],
     [["false", "true"], [MAIN, ["Work", ["u-03", "u-04"]], ["Memory", ["u-06", "u-07"]], ["Words", ["u-11", "u-12", "u-13"]]], ["(not set)", "", "", "empty"], ["on", "", "--flash-attn on", "caravan"]],
     [[["Words", ["u-09", "u-10"]]], "lv-query"], [[], "No setting matches “zebra”. Add alias"], [["Work", ["u-01"]]], ["true", "false"], "", [MAIN, ["From the set", ["u-12"]], CARAVAN], ["page"]],
    "первая вкладка — «В запуске», строки делит источник; «Все 13» и поиск раскладывают их по группам /params; ищут по имени, пояснению и флагам, «Главного» при поиске нет; «В запуске» очищает поиск; страницу целиком никто не рисует")
pin("step_tab_of_model", step("{}", """const said = [], at = (name) => { d.b.line = { ...d.b.line, name }; d.draw(); if (!d.b.picked.engine) d.b.pick("engine", "E3"); d.b.step = "params"; d.draw(); said.push([name, seen(d.doc.hit('[data-setting-tab][aria-pressed="true"]'))]); }; d.tab("all"); at("Loom-30B"); at("Weft-8B"); at("Loom-30B"); return said;"""), [["Loom-30B", "All 13"], ["Weft-8B", "In the launch"], ["Loom-30B", "All 13"]], "у каждой модели своя вкладка: «Все N», открытые у одной, у другой не открыты")


# ── the step under a person's hands ───────────────────────────────────────────────────────────────────────

pin("press_words", step('{ key: "set:s-1" }', """const said = []; for (const [id, word] of [["u-05", "f16"], ["u-05", ""], ["u-06", "0"], ["u-06", "1"], ["u-12", "0"], ["u-12", ""]]) { d.word(id, word); await settle(4); said.push([d.hand, ...read(d.room, id), d.b.launch().values[id] ?? null]); } return [said, d.drawn];"""),
    [[["u-05 button", "f16", "was q8_0", "-ctk f16 -ctv f16", "changed", "f16"], ["u-05 Not set: the engine decides", "(—)", "was q8_0", "", "changed", ""], ["u-06 button", "off", "was on", "--flash-attn off", "changed", False],
      ["u-06 button", "on", "", "--flash-attn on", "caravan", True], ["u-12 button", "off", "was on", "--no-cont-batching", "changed", False], ["u-12 Not set: the engine decides", "—", "was on", "", "changed", None]], ["page"] + ["place"] * 6],
    "слово из ряда кнопок ставит себя: у списка — своё слово, у переключателя — вкл и выкл, «—» убирает значение; клавиатура остаётся на нажатой кнопке, страницу целиком никто не рисует")
pin("press_placed", flow("""adds({ id: "u-41", name: "Experts", template: num(1, 32), commands: { E3: { words: ["--experts", "{v}"], places: { ram: ["--experts-ram", "{v}"], ssd: ["--experts-ssd", "{v}"] } } } });
        const d = await Desk.at({ key: "set:s-1", sets: [{ ...structuredClone(OWN), values: { "u-41": { place: "ram", value: "30" } } }] }), said = () => read(d.room, "u-41").slice(0, 2), was = said(); d.type("u-41", "12"); await settle(4); return [was, said(), d.b.launch().values["u-41"]];"""),
    [["30", ""], ["12", "was 30"], {"place": "ram", "value": "12"}], "значение, у которого есть место (ОЗУ или диск): человек меняет число, место остаётся")
pin("press_beside", step('{ key: "set:s-1" }', """const said = [], look = (id) => said.push([d.hand, ...read(d.room, id), d.b.launch().values[id] ?? null]); d.press('[data-setting-row="u-02"] [data-setting-nudge="1"]'); await settle(4); look("u-02"); d.press('[data-setting-row="u-01"] [data-setting-clear]'); await settle(4); look("u-01");
        const slide = d.doc.hit('[data-setting-row="u-01"] [data-setting-slide]'); slide.focus(); for (const at of ["3", "4"]) { slide.value = at; d.doc.fire("input", { target: slide }); } await settle(4); look("u-01"); return [said, d.doc.hit('[data-setting-row="u-01"] [data-setting-slide]') === slide];"""),
    [[["u-02 More", "2", "was 1", "--parallel 2", "changed", 2], ["u-01 lv-u-01", "(1 048 576)", "was 262 144", "--ctx-size 0", "changed", 0], ["u-01 input", "65 536", "was 262 144", "--ctx-size 65536", "changed", 65536]], True],
    "«+», «×» и ползунок рядом с полем: число в поле, «было …» и команда меняются на месте; «×» отдаёт клавиатуру полю; ползунок под рукой — тот же самый")
pin("finger_scrolls", step('{ key: "set:s-1" }', """const said = [], slide = (id) => `[data-setting-row="${id}"] [data-setting-slide]`; d.type("u-08", "1.1"); await settle(8);
        for (const key of ["maker", "draft"]) { d.tile(key); await settle(8); const look = () => JSON.stringify([d.b.picked.params, d.b.edits, kept(), seen(d.room), seen(d.foot), read(d.room, "u-01"), read(d.room, "u-08"), d.hand, d.drawn.length, d.c.asks.length, d.c.weighs.length]), was = look();
          for (const id of ["u-01", "u-08"]) { const finger = d.doc.finger(slide(id)); finger.down("0.3"); finger.go(2, -30); finger.taken(); await settle(8); } said.push([d.b.picked.params, drafted(d.b), look() === was]); }
        d.tile("maker"); await settle(8); const finger = d.doc.finger(slide("u-08")); finger.down("0.3"); finger.up(); await settle(8); return [said, d.b.picked.params, read(d.room, "u-08").slice(0, 2)];"""),
    [[["maker", "from “262144” · changed 1", True], ["draft", "from “262144” · changed 1", True]], "draft", ["0.3", "was 0.7"]],
    "палец пролистал таблицу с ползунка: набор и черновик прежние — и тот черновик, что ждал на своей плитке, пока стоит другой набор, —, страница не перерисована, контроллер ни о чём не спрошен; палец коснулся и поднялся — это правка")
pin("focus_spaced_text", flow("""adds({ id: "u-41", name: "Label", template: { type: "text" }, commands: both(["--label", "{v}"]) });
        const d = await Desk.at({ key: "set:s-1", stars: ["u-41"] });
        d.type("u-41", "100 200"); await settle(4); await d.away();
        const box = d.box("u-41"); box.focus();
        const shown = box.value;
        d.type("u-41", shown + "3"); await settle(4);
        return [shown, d.b.launch().values["u-41"]];"""),
    ["100 200", "100 2003"], "Returning to a starred text setting preserves its spaces before the next keystroke.")
pin("hand_spaced_text", flow("""adds({ id: "u-41", name: "Label", template: { type: "text" }, commands: both(["--label", "{v}"]) });
        const d = await Desk.at({key:"set:s-1"});
        d.tab("all"); d.type("u-41", " 100 200 "); await settle(4);
        d.type("u-01", "100 200"); await settle(4);
        const values = d.b.launch().values; return [values["u-41"],values["u-01"]];"""),
    ["100 200", 100200], "A launch preserves spaces inside text and accepts grouped digits in a number.")
pin("hand_typing", flow("""const d = await Desk.at({ key: "set:s-1" }), box = d.box("u-08"), said = []; for (const word of ["0", "0.", "0.6", "0.60", "0.605", "0.60"]) { d.type("u-08", word); await settle(); said.push([box === d.box("u-08") && d.hand, box.value, read(d.room, "u-08")[1], seen(d.foot.querySelector(".cw-dirty-text"))]); }
        await d.away(); return [said, d.box("u-08").value, d.b.edits];"""),
    [[["u-08 lv-u-08", "0", "was 0.6", "Changed by you: Temperature. The launch takes it without saving too."], ["u-08 lv-u-08", "0.", "was 0.6", "Changed by you: Temperature. The launch takes it without saving too."],
      ["u-08 lv-u-08", "0.6", "From the set. How bold the words are.", ""], ["u-08 lv-u-08", "0.60", "From the set. How bold the words are.", ""],
      ["u-08 lv-u-08", "0.605", "was 0.6", "Changed by you: Temperature. The launch takes it without saving too."], ["u-08 lv-u-08", "0.60", "From the set. How bold the words are.", ""]], "0.6", {}],
    "число набирают по знаку: поле то же самое и держит набранное — «0.» не становится «0», «0.60» не становится «0.6»; клавиатура ушла — число стоит как обычно")
pin("hand_typing_drawn", flow("""const d = await Desk.at({ key: "set:s-1" }), said = []; for (const word of ["0.", "0.60", "1.50"]) { d.type("u-08", word); d.box("u-08").setSelectionRange(1, 1); d.draw(); await settle(); const box = d.box("u-08"); said.push([box.value, d.doc.activeElement === box, box.selectionStart]); } return said;"""),
    [["0.", True, 1], ["0.60", True, 1], ["1.50", True, 1]], "доска перерисовала страницу посреди набора: набранное, клавиатура и место каретки те же")


# ── the tiles under a person's hands ──

PLACES = """const list = () => d.doc.hit("[data-setting-list]"), at = () => [list(), ...list().children.slice(0, 2), ...d.row("u-01").parentElement.children, ...d.doc.querySelectorAll('[data-t="machine-build-card"]')]; """
pin("tile_takes", step("{}", PLACES + """const was = at(); list().scrollTop = 30; d.drawn.length = 0; const said = []; for (const key of ["set:s-1", "maker", "cell:c22019", "defaults", "defaults"]) { d.tile(key); await settle(4); said.push([d.b.picked.params, facts(d.room)[0], d.hand, at().every((one, n) => one === was[n]), list().scrollTop, d.b.step]); } return [said, d.drawn];"""),
    [[["set:s-1", "Set 262144", "machine-build-card", True, 30, "params"], ["maker", "Set Recommended by the maker", "machine-build-card", True, 30, "params"],
      ["cell:c22019", "Set From assembly Q5_K_M · c22019", "machine-build-card", True, 30, "params"], ["defaults", "Set Defaults of the caravan", "machine-build-card", True, 30, "params"], ["", "Set not picked", "machine-build-card", True, 30, "params"]], ["place"] * 5],
    "набор взяли, взяли другой, нажали ещё раз — набор снят: плитки и строки «Главного» те же и на тех же местах, список не прокрутился, клавиатура на плитке, шаг тот же (#13)")
pin("path_name", step("{}", """const said = [], at = () => { const words = d.doc.hit('[data-build-nodes] [data-build-step="params"] strong'); said.push([seen(words), words.classes.includes("launch-path-line")]); }; at(); d.tile("cell:c22019"); await settle(4); at();
        d.type("u-01", "8192"); await d.away(); at(); return said;"""), [["No set", False], ["From assembly Q5_K_M · c22019", True], ["Draft", True]],
    "имя набора слева, под «3 · Настройки», — одна строка и едет под мышью, как имя модели (#747); «Без набора» — не имя, его читают целиком")
pin("tile_draft", step('{ key: "set:s-1" }', """const said = [], at = () => said.push([d.b.picked.params, facts(d.room)[0], read(d.room, "u-01").slice(0, 2), under(d.b, "draft"), seen(d.foot) !== ""]); d.type("u-01", "131072"); await d.away(); at(); d.tile("maker"); await settle(4); at(); d.tile("draft"); await settle(4); at(); d.tile("draft"); await settle(4); at();
        d.tile("draft"); d.act("draft", "discard"); await settle(4); return [said, d.b.picked.params, facts(d.room)[0], read(d.room, "u-01").slice(0, 2), drafted(d.b), `${d.hand} ${d.doc.activeElement.dataset.tId}`];"""),
    [[["draft", "Set Draft", ["131 072", "was 262 144"], "from “262144” · changed 1", True], ["maker", "Set Recommended by the maker", ["(1 048 576)", "The model's window. How much the model keeps in mind."], "from “262144” · changed 1", False],
      ["draft", "Set Draft", ["131 072", "was 262 144"], "from “262144” · changed 1", True], ["", "Set not picked", ["(1 048 576)", "The model's window. How much the model keeps in mind."], "from “262144” · changed 1", False]],
     "set:s-1", "Set 262144", ["262 144", "From the set. How much the model keeps in mind."], "no changes", "machine-build-card params:draft"],
    "другой набор взяли — правки остались на плитке черновика, нажали её — вернулись; «Удалить черновик» возвращает набор, из которого он вырос, плитка говорит «правок нет», и клавиатура на ней: меню у неё больше нет")
pin("tile_gone", step("{}", """d.sets = () => ({ sets: [], warnings: {}, makerNow: { "Loom-30B": MAKER }, makerEngineId: "E3" }); d.tile("set:s-1"); d.press('[data-t="machine-build-set-menu"][data-t-id="set:s-1"]'); await d.b.panel.reload(); await settle(4); return [names(d.b).includes("262144"), facts(d.room)[0], `${d.hand} ${d.doc.activeElement.dataset.tId}`];"""),
    [False, "Set not picked", "machine-build-card params:maker"], "взятый набор удалили: его не выбрано, клавиатура на первой плитке, а не на странице")
pin("tile_dim", step("{ maker: null, texts: {} }", """const said = []; for (const key of ["maker", "draft"]) { d.tile(key); await settle(2); said.push([d.b.picked.params, seen(d.doc.hit(`[data-t="machine-build-card"][data-t-id="params:${key}"]`))]); } return said;"""),
    [["", "Recommended by the maker The maker gives no recommendations"], ["", "Draft no changes"]], "плитку, которую не взять, нажали: ничего не изменилось, причина на ней написана")
pin("tile_clear", step('{ key: "set:s-1" }', """d.press('[data-build-empty="params"]'); await settle(4); return [d.b.picked.params, facts(d.room)[0], acts(d.room), d.hand, d.drawn];"""),
    ["", "Set not picked", ["Save as set (shut)", "New set", "Clear the pick (shut)"], "machine-build-settings-tab", ["page", "place"]], "«Убрать выбор» снимает набор и остаётся на месте закрытой; клавиатура не падает на страницу")

# ── the «⋯» of a tile ──

pin("menu_acts", step("{ sets: [structuredClone(OWN), structuredClone(MINE)] }", """const look = ([act, one]) => [act, one.key ?? Object.fromEntries(Object.entries(one).filter(([, said]) => typeof said !== "function").map(([name, said]) => [name, said?.key ?? said]))], said = {};
        for (const [key, act] of [["maker", "restore"], ["maker", "edit"], ["defaults", "rename"], ["set:s-1", "edit"], ["set:s-1", "remove"], ["cell:c22019", "save"]]) { d.act(key, act); said[`${key} ${act}`] = [d.calls.splice(0).map(look), d.hand, d.doc.querySelectorAll(".ui-menu-list").filter((one) => !one.hidden).length]; } return said;"""),
    {act: [[done], "machine-build-set-menu", 0] for act, done in {"maker restore": ["restore", "maker"], "maker edit": ["open", {"set": "maker", "values": {"u-08": 0.4}, "maker": True, "model": "Loom-30B"}], "defaults rename": ["rename", {"name": ""}],
      "set:s-1 edit": ["open", {"set": "set:s-1", "values": {"u-01": 262144, "u-08": 0.6, "u-12": True}, "maker": False, "model": "Loom-30B"}], "set:s-1 remove": ["remove", "set:s-1"],
      "cell:c22019 save": ["open", {"values": {"u-01": "200576", "u-02": "4", "u-12": False}, "runner": "llama-server", "name": "", "omitted": []}]}.items()}, "каждый пункт меню плитки открывает своё окно со своим набором, меню закрывается, клавиатура возвращается на «⋯»")
pin("menu_asks", step('{ sets: [structuredClone(OWN), structuredClone(MINE), { ...structuredClone(OWN), id: "s-2", name: "Second" }], asks: true }', """const at = () => [d.hand, d.doc.activeElement.dataset.tId ?? ""].join(" ").trim(), editor = d.b.panel.editor;
        const ask = async (key, act, yes, typed = "") => { d.act(key, act); await settle(4); const words = [seen(d.doc.hit("#confirmText")), at()]; d.doc.hit("#confirmInput").value = typed; settleAppConfirm(yes); await settle(8); return [...words, at()]; };
        d.sets = () => ({ sets: [structuredClone(OWN), structuredClone(MINE)], warnings: {}, makerNow: { "Loom-30B": MAKER }, makerEngineId: "E3" });
        const said = [await ask("set:s-2", "remove", false), await ask("maker", "restore", false), await ask("maker", "edit", false), await ask("maker", "edit", true, "Loom-30B")];
        editor.dirty = true; const left = editor.close(); await settle(4); const words = seen(d.doc.hit("#confirmText")); settleAppConfirm(true); await left; said.push([words, at(), d.doc.querySelectorAll("dialog").length]);
        return [...said, await ask("set:s-2", "remove", true), names(d.b).includes("Second")];"""),
    [["Delete “Second”? This set is shared by all machines.", "confirmCancel", "machine-build-set-menu set:s-2"], ["Restore the maker’s values", "confirmCancel", "machine-build-set-menu maker"],
     *[["These are the maker’s values. Enter Loom-30B to change them.", "confirmInput", after] for after in ("machine-build-set-menu maker", "launch-set-name")],
     ["Discard the unsaved draft?", "machine-build-set-menu maker", 0], ["Delete “Second”? This set is shared by all machines.", "confirmCancel", "machine-build-card params:maker"], False],
    "вопрос перед делом с набором отдаёт клавиатуру обратно на «⋯» его плитки — и после «Отмена», и перед окном набора; набора больше нет — на первую плитку")
pin("menu_fill", step("{ maker: null }", """d.act("maker", "fill"); return d.calls;"""), [["open", {"set": None, "values": {}, "maker": True, "model": "Loom-30B"}]], "производитель чисел не дал: «Заполнить…» открывает его набор пустым")
pin("menu_rename", step('{ key: "set:s-1" }', """d.act("set:s-1", "rename"); const [, { name, apply }] = d.calls[0]; apply("For the evening"); await settle(2); return [name, facts(d.room)[0], names(d.b)[2], seen(d.doc.hit('[data-t="machine-build-card"][data-t-id="params:set:s-1"] .path-line, [data-t="machine-build-card"][data-t-id="params:set:s-1"]')), d.drawn.at(-1)];"""),
    ["", "Set For the evening", "For the evening", "For the evening window 262 144 · temperature 0.6 · Continuous batching on", "place"], "набор переименовали: новое имя сразу на плитке, в факте и в пути, страницу целиком никто не рисует")
pin("menu_text", step('{ texts: { "Loom-30B": "Say it slowly.\\n\\nAnd <b>twice</b>." } }', """d.act("maker", "text"); const box = d.doc.hit("dialog"), said = [seen(box), box.open, box.querySelectorAll("b").length, box.getAttribute("aria-label") ?? box.getAttribute("aria-labelledby")]; d.press("[data-maker-text-close]"); return [said, d.doc.querySelectorAll("dialog").length];"""),
    [["The maker's text Say it slowly. And <b>twice</b> .", True, 0, "The maker's text"], 0], "«Текст производителя» открывает окно с текстом целиком, разметка в нём — слова; окно закрыли — его на странице нет")

# ── what stays under the hand ──

pin("star_moves", step('{ key: "set:s-1" }', """d.tab("all"); const list = d.doc.hit("[data-setting-list]"); list.scrollTop = 55; const said = [], press = async () => { d.press('[data-launch-star="u-13"]'); await settle(4); said.push([groups(d.room)[0][1].includes("u-13"), d.hand, d.doc.activeElement.getAttribute("aria-pressed"), list.scrollTop]); };
        await press(); await press(); d.down = true; await press(); return [said, d.toast, d.drawn, d.stars.ids];"""),
    [[[True, "u-13 machine-build-star", "true", 55], [False, "u-13 machine-build-star", "false", 55], [False, "u-13 machine-build-star", "false", 55]], "The controller is away", ["page"], []],
    "звезда переносит строку в «Главное» и обратно: клавиатура на звезде, список не прокрутился; контроллер не ответил — сказано, и звезда прежняя")
pin("star_taken_off", step('{ key: "set:s-1", stars: ["u-03"] }', """const was = groups(d.room)[0][1].includes("u-03"); d.press('[data-launch-star="u-03"]'); await settle(4); const [main, ...rest] = groups(d.room); return [was, main[1].includes("u-03"), rest.find(([, rows]) => rows.includes("u-03"))?.[0] ?? "", d.hand];"""),
    [True, False, "Added by the caravan", "u-03 machine-build-star"], "клавиатура пришла на звезду строки, которая уже стоит в «Главном», и сняла её: строка стоит в своей группе, а не пропала")
pin("hand_page", step('{ key: "set:s-1" }', """const said = []; d.tab("all"); d.find("temp"); d.doc.hit("[data-setting-list]").scrollTop = 40; d.draw(); await settle(4); said.push([d.doc.hit("[data-setting-find]").value, d.hand, groups(d.room), d.doc.hit("[data-setting-list]").scrollTop]);
        d.find(""); d.press('[data-t="machine-build-set-menu"][data-t-id="set:s-1"]'); d.draw(); await settle(4); said.push([d.doc.querySelectorAll(".ui-menu-list").filter((one) => !one.hidden).map((one) => seen(one)), d.hand, d.room.querySelectorAll("[data-setting-tab]").map((one) => one.getAttribute("aria-pressed"))]);
        const slide = d.doc.hit('[data-setting-row="u-01"] [data-setting-slide]'); slide.focus(); d.patch(); await settle(2); said.push([d.hand, d.doc.activeElement === slide]); return said;"""),
    [["temp", "lv-query", [["Words", ["u-08", "u-11"]]], 40], [["Rename Edit set Delete"], "machine-build-set-menu", ["false", "true"]], ["u-01 input", True]],
    "доска перерисовала страницу: поиск и его слово, вкладка, прокрутка, клавиатура и открытое меню «⋯» те же; рисование на месте не трогает и сам ползунок под рукой")
pin("hand_opened", step('{ key: "set:s-1" }', """d.press("[data-setting-command]"); d.find("temp"); d.press('[data-build-nodes] [data-build-step="engine"]'); const away = !!d.room; d.press('[data-build-nodes] [data-build-step="params"]'); await settle(2); const first = [d.doc.hit("[data-setting-find]").value, parts(d.room), command(d.room).words.length > 0 && seen(d.room.querySelector(".setting-command")).includes("Collapse")];
        d.tab("all"); d.press('[data-build-nodes] [data-build-step="engine"]'); d.press('[data-build-nodes] [data-build-step="params"]'); await settle(2); return [away, first, parts(d.room)];"""),
    [False, ["", ["Main: 6", "From the set: 1", "Added by the caravan: 5"], True], ["Main: 6", "Work: 2", "Memory: 2", "Words: 3"]],
    "ушли на другой шаг и вернулись: поиск пуст, раскрытая команда и выбранная вкладка те же")

# ── a start that is refused by a word ──

pin("start_refused", step('{ key: "set:s-1" }', """d.type("u-08", "9"); await settle(2); const said = d.b.refusal(LaunchConfig.of(d.b.launch())); d.press("[data-launch-undo]"); await settle(2); return [said, d.b.refusal(LaunchConfig.of(d.b.launch()))];"""),
    ["Temperature = 9: Out of range: 0–2. Fix the value at the Settings step or remove it, then start again.", ""], "число, которое шаблон не берёт, не пускает и старт: названы настройка, слово и причина")


if __name__ == "__main__":
    sys.exit(js_run("the settings of a new build", "_tmp_launch_settings_step.mjs", PREAMBLE, [(*one[:3], json.dumps(one[3], ensure_ascii=False), one[4]) for one in PINS]))
