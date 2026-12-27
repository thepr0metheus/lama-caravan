#!/usr/bin/env python3
"""Snapshot of static/js/topology-nodes.js — a cell's card on the board.

nodeServerCardHtml is 491 lines of pure string building, and 14 of the
module's 19 fix commits: an error on the health path is broken, not green
(02578ac); an unexplained failure says "reason not in the log" instead of
nothing at all (7897108); the stale ⇪ chip goes only by cellMeta.sourceState
(0036c42); a GPU pin in ENV/COMMAND overrides "no VRAM = CPU" while the cell
hasn't allocated memory yet (f253e32); a CPU cell runs warm "in RAM", not "in
VRAM" (75b2195); seamless is a speech cell with a 🌐 chip (a58497e); the card
names the model the cell is ACTUALLY running (61022e0); a command assembly's
Start button confirms the command, not a model (961e953). Plus small
helpers: formatUptime, firewallBadge, classifyLlamaError,
parseLlamaBuildVersion, serverLifecycleBar, nodeGpuRowHtml.

As-is: data-node-role="undefined" for a node with no role; title="undefined"
for an error block with no lastError — in that exact commit, 7897108.

Pins live as data in PINS: (id, setup, expression, expected JSON, message).
Each pin runs in its own try/catch after reset(): an exception becomes the
value {"__threw": "..."}. Time is frozen (Date.now = 1700000100s). The module
is loaded FOR REAL together with remote-cells (its state sets drive the
card's phases), charts, llama-edit, form, model-meta, memory,
topology-activity, topology-proxies, polling; the remaining neighbors are stubs.

Run: python3 scripts/test_js_topology_nodes.py
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402
from _contract import Contract  # noqa: E402


def _table(code):
    """Every one-string line of a language file — a pin quotes the page's own words, not a copy of them that can drift."""
    out = {}
    for key, raw in re.findall(r'^  (\w+): (".*"),$', (ROOT / f"static/js/i18n/{code}.js").read_text(encoding="utf-8"), re.M):
        try:
            out[key] = json.loads(raw)
        except ValueError:
            continue
    return out


EN = _table("en")


def esc(text):
    """The page escapes a hover the same way (utils.js escapeHtml)."""
    for raw, said in (("&", "&amp;"), ("<", "&lt;"), (">", "&gt;"), ('"', "&quot;"), ("'", "&#39;")):
        text = text.replace(raw, said)
    return text


def en(key, **kw):
    text = EN[key]
    for name, value in kw.items():
        text = text.replace("{" + name + "}", str(value))
    return text


STUBS = ("topology-render,topology-modals,cables,routers,cloud,history,dialogs,favorites,config-locator,"
         "onboarding,topology-dnd,usage-stats,dialog-llamas,models-page,system-page,onboarding-tours")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
import { pathToFileURL } from "node:url";
import { readFileSync } from "node:fs";
// What an engine does is its package's word (`engine.jobs`, #363), carried on its registry row. A row a pin writes by hand is the
// program's row cut down to what the pin is about: it is given its jobs as the program says them (contract/controller.json), unless it
// says its own. The board before /api/state lands draws the registry's stand-in pair (llama-edit.js runnerRegistry): the pins draw it as
// the program's rows would say it.
const PACKAGE_ROWS = JSON.parse(readFileSync(process.env.JS_ROOT + "/../../contract/controller.json", "utf8")).runners;
const PACKAGE_JOBS = Object.fromEntries(PACKAGE_ROWS.filter((row) => Array.isArray(row.jobs)).map((row) => [row.id, row.jobs]));
// A package's table of models (`table`, #437) and the field of the cell it is read into, likewise (#440): a hand-written row of whisper,
// Moonshine, NLLB or the voice clone names its cell by its table's row, as the program's row does.
const PACKAGE_TABLES = Object.fromEntries(PACKAGE_ROWS.filter((row) => row.table).map((row) => [row.id, { table: row.table, modelField: row.modelField }]));
const withPackage = (row) => {
  if (!row) return row;
  const jobs = !("jobs" in row) && PACKAGE_JOBS[row.id] ? { jobs: PACKAGE_JOBS[row.id] } : {};
  const table = !("table" in row) && PACKAGE_TABLES[row.id] ? PACKAGE_TABLES[row.id] : {};
  return { ...row, ...jobs, ...table, ...(row.modelField ? { modelField: row.modelField } : {}) };
};
const withJobs = (next) => Array.isArray(next?.runners) ? { ...next, runners: next.runners.map(withPackage) } : next;
const stModule = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
const st = new Proxy(stModule, { get: (module, key) => (key === "setState" ? (next) => module.setState(withJobs(next)) : module[key]) });
st.setState({ config: {}, runners: [{ id: "llama-server", icon: "🦙", labelKey: "runnerLlama", benefitsKey: "runnerLlamaBenefits", formats: ["gguf"] },
  { id: "custom", icon: "🛠️", labelKey: "runnerCustom", benefitsKey: "runnerCustomBenefits", formats: ["*"], autoDevice: true }], artifacts: [], models: [], paths: {} });
st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [] });
Date.now = () => 1_700_000_100_000;
const rc = await import(pathToFileURL(process.env.JS_ROOT + "/remote-cells.js").href);
const m = await import(pathToFileURL(process.env.JS_ROOT + "/topology-nodes.js").href);
const { CellName, CellWay, LaunchFacts } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-name.js").href);
const cf = await import(pathToFileURL(process.env.JS_ROOT + "/card-fold.js").href);
const { currentComputeMode } = await import(pathToFileURL(process.env.JS_ROOT + "/memory.js").href);
const mh = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href);
const mb = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href);
// Who looks (#753): an administrator at a saved assembly, the presses of whose path the pins read. At a launch being built nobody is named: a viewer reads it.
const LOOKS = () => !!mb.MACHINE_BUILD.inspected;
mb.MACHINE_BUILD.panel.deps.admin = LOOKS;
const mp = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href);
// A launch on the rack is explicitly fixed; engine + quant alone remain an editable draft. A scenario names the launch's engine by its
// runner; the launch is put on that engine's one engine ID, as the build window picks it (issue #720), read for the page until `reset`.
const PAGE_IDS = (await import(pathToFileURL(process.env.JS_ROOT + "/build-values.js").href)).AliasCatalogReader.PAGE;
const fixBuild = () => {
  const b = mb.MACHINE_BUILD, runner = b.held.engine?.runner || b.picked.engine;
  PAGE_IDS.data = { groups: [], aliases: [], roles: [], unread: 0, engineIds: [{ number: "E1", engine: runner }] };
  b.picked = { ...b.picked, engine: "E1" };
  b.held = { ...b.held, engine: { key: "E1", runner, name: runner } };
  b.drawn.runners = { rows: [{ id: runner }], gate: () => ({ ok: true }) };
  b.fix();
};
const mmods = await import(pathToFileURL(process.env.JS_ROOT + "/machine-models.js").href);
const od = await import(pathToFileURL(process.env.JS_ROOT + "/on-demand-view.js").href);
const lps = await import(pathToFileURL(process.env.JS_ROOT + "/launch-path-state.js").href);
const cst = await import(pathToFileURL(process.env.JS_ROOT + "/constants.js").href);
const ui = st.ui;
const norm = (s) => IconSnapshot.text(s).replace(/\s+/g, " ").trim();
// The board gets its runner marks with state. These rows stand in for that response — with the words of the devices its packages say
// (`gpuOnly`, `cpuOnly`, `autoDevice`: engines/*/engine.toml `[devices]`), which are all the page reads of where a cell computes (#416).
const marks = [
  { id: "llama-server", icon: "🦙" }, { id: "vllm", icon: "⚡", gpuOnly: true },
  { id: "whisper", icon: "🎙️", words: { name: { en: "whisper" } }, gpuOnly: true },
  { id: "moonshine", icon: "🌙", words: { name: { en: "moonshine" } }, cpuOnly: true },
  { id: "transcribe", icon: "📝", words: { name: { en: "transcribe.cpp" } } }, { id: "seamless", icon: "🌐" },
  { id: "translate", icon: "🔄" }, { id: "custom", icon: "🛠️", autoDevice: true },
];
const reset = () => { st.setState({ config: {}, runners: marks, artifacts: [], models: [], paths: {} });
  st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [] });
  ui.latestSystemMonitor = null;
  cf.CARD_FOLD.pinned.clear(); cf.CARD_FOLD.densities = {}; cf.CARD_FOLD.peekKey = ""; cf.CARD_FOLD.openKey = ""; cf.CARD_FOLD.hideIdle.clear(); cf.CARD_FOLD.launchers = {};

  mh.MACHINE_PICK.cellId = ""; mh.MACHINE_PICK.know(new Map()); mb.MACHINE_BUILD.reset(); mb.MACHINE_BUILD.warnings = {}; mp.MACHINE_PLAN.clear(); mmods.MACHINE_MODELS.picked = "";
  PAGE_IDS.data = null; PAGE_IDS.asking = null;
  for (const c of [rc._stoppingHosts, rc._stoppingCells, rc._deletingSlots, rc._newReservedCells, rc._pendingCellActions, rc._reservingCells]) c?.clear?.(); };
const node = { id: "h1", name: "Host", ip: "10.0.0.5", role: "host", gpus: [{ index: 0, name: "RTX", memoryTotalMiB: 24576 }] };
// A cell of the board (2026-11-08): known by its id; it holds a port only while it runs (its run's lease) — a parked one has none.
const RUNS = new Set(["running", "starting", "loading", "warming", "downloading", "broken", "stopping", "resolving"]);
const mk = (extra) => ({ cellId: "c22001", port: RUNS.has(extra?.phase) ? 22001 : null, isSlot: true, model: "a.gguf",
  slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf" }, ...extra });
// #733: read only the pick button. A menu, a tooltip or a neighbour can repeat the same words and icon.
class BuildPick {
  constructor(html, id) {
    const buttons = norm(html).matchAll(/<button ([^>]*\bbuild-pick\b[^>]*)>(.*?)<\/button>/g);
    const rows = [...buttons].filter(([, attrs]) => BuildPick.attr(attrs, "data-machine-pick") === id);
    if (rows.length !== 1) throw new Error(id + ": expected one pick, got " + rows.length);
    [, this.attrs, this.body] = rows[0];
  }

  static attr(attrs, key) {
    return attrs?.match(new RegExp('(?:^| )' + key + '="([^"]*)"'))?.[1];
  }

  stop() {
    const meta = this.body.match(/<span ([^>]*data-t="machine-map-stopped"[^>]*)>([^<]*)<\/span>/);
    const facts = ["data-t-id", "data-t-state", "data-at"].map(key => BuildPick.attr(meta?.[1], key));
    // All that stands at the right of the row (#737): its size, which these builds have none of.
    return [[...facts, meta?.[2]], this.body.split('<span class="build-data">')[1].replace(/<[^>]*>/g, ""), BuildPick.attr(this.attrs, "aria-label"),
      this.body.match(/class="build-number">([^<]*)</)?.[1]];
  }

  engine() {
    const icon = this.body.match(/^<span class="build-icon"><span ([^>]*data-t="machine-map-engine"[^>]*)>([^<]*)<\/span><i><\/i><\/span>/);
    const mark = ["class", "role", "title", "aria-label", "data-t-id", "data-t-state", "data-engine"].map(key => BuildPick.attr(icon?.[1], key));
    return [[...mark, icon?.[2]], this.body.match(/class="build-name">([^<]*)</)?.[1]];
  }
}
// The two memory badges of a card or a line (cell-memory.js): [which, class, state, text] each.
const MEM = (h) => [...String(h).matchAll(/<span class="mbadge mbadge-([\w-]+)" data-t="cell-(ram|gpu)" data-t-state="(\w+)" title="[^"]*">([^<]*)<\/span>/g)].map((x) => [x[2], x[1], x[3], x[4]]);
// An engine next to the cells (scout 2.12+) and one of its models, as the
// host record keeps them (rust/crates/admin/src/domain/engine.rs).
const ENG = (extra = {}) => ({ kind: "ollama", label: "Ollama", port: 11434, listen: "network", state: "ok", version: "0.12.3",
  api: "", models: [], pids: [5100], ramBytes: 1288490189, ...extra });
const MDL = (extra = {}) => ({ name: "qwen3:8b", type: "", format: "gguf", family: "qwen3", params: "8.2B", quant: "Q4_K_M",
  fileBytes: 5225388164, remote: false, loaded: false, memBytes: null, vramBytes: null, contextLength: null,
  maxContextLength: null, expiresAt: "", instances: null, ...extra });
const SOON = new Date(1_700_000_100_000 + 600_000).toISOString();
// What the launch block shows of a folded cell (issue #104, stage 2: the window and its tabs are gone), read back as values: the row of facts of
// its Power node with what is to be known under it (issue #676), its panels as the stage's nodes draw them — the log, the talk only where there is a
// way to talk (launch-cell-stage.js) —, the settings' own room with what is not applied (cell-settings.js, #752), the "⋯" of its path, and, as a mark
// of the test's own, the runner the panels are of. A pin of the builder compares these, not markup.
const { StageParts } = await import(pathToFileURL(process.env.JS_ROOT + "/stage-parts.js").href);
const drawDetails = (node, server, options = {}) => {
  const picks = new Map();
  m.nodeServerCardHtml(node, server, {...options, fold:true, picks});
  const d = picks.get(String(server.cellId))?.details;
  if (!d) return "";
  const { facts, notice, alerts, slots, empty } = d.overview;
  return StageParts.factsHtml(facts) + notice + alerts + slots + (empty && `<p class="cw-empty" data-details-empty>${empty}</p>`)
    + d.panel("log") + (d.talkable ? d.panel("talk") : "") + d.settings() + d.footHtml() + d.moreHtml()
    + `<i data-details-runner="${d.runner}"></i>`;
};
const drawPair = (node, server, options={}) => m.nodeServerCardHtml(node, server, options) + drawDetails(node, server, options);
const CW = (html) => {
  const h = norm(html);
  const strip = (x) => String(x || "").replace(/<[^>]*>/g, "").replace(/\s+/g, " ").trim();
  const seg = (id) => { const at = h.indexOf(`data-cell-window-panel="${id}"`); if (at < 0) return null;
    const next = [h.indexOf("data-cell-window-panel=", at + 10), h.indexOf("data-setting-room", at)].filter((i) => i > 0); return h.slice(at, next.length ? Math.min(...next) : h.length); };
  const pairs = (x) => [...String(x || "").matchAll(/<dt>([^<]*)<\/dt><dd>([^<]*)<\/dd>/g)].map((m) => [m[1], m[2]]);
  const band = h.match(/<div class="cw-band ([a-z]+)" role="status" data-t="cell-window-band" data-t-id="[^"]*" data-t-state="([a-z]+)">/) || [];
  const sub = h.match(/<div class="cw-band-sub">(.*?)<\/div>(?:<button|<\/div>)/) || [];
  const act = h.match(/<button type="button" class="cw-act ([a-z]+)"([^>]*?) data-t="cell-window-action" data-t-id="[^"]*" data-t-state="([a-z]+)">(.*?)<\/button>/);
  const items = Object.fromEntries([...h.matchAll(/<button type="button" role="[a-z]+"(?: aria-checked="(?:true|false)")? class="cwm-item[^"]*" (.*?) data-t="cell-details-item" data-t-id="[^"]*:([a-z]+)"(?: title="([^"]*)")?>/g)]
    .map((m) => [m[2], [m[1].trim() !== "disabled", m[3] ?? ""]]));
  // The facts a person sees: each its figure and the words said after it (the first line of its hover).
  const facts = Object.fromEntries([...h.matchAll(/data-t="machine-build-fact" data-t-id="([a-z]+)" data-t-state="[a-z]+" title="[^"]*"><dt><bdi>[^<]*<\/bdi><\/dt><dd>(?:<bdi>)?([^<]*)(?:<\/bdi>)?(?:<span class="sr-only">, ([^<]*)<\/span>)?<\/dd>/g)]
    .map((m) => [m[1], [m[2], m[3] ?? ""]]));
  const buttons = (x) => [...String(x || "").matchAll(/data-t="cell-details-button" data-t-id="[^"]*:([a-z]+)"/g)].map((m) => m[1]);
  const log = seg("log");
  return {
    band: { tone: band[1] ?? null, state: band[2] ?? null, title: (h.match(/<strong class="cw-band-title">([^<]*)</) || [])[1] ?? null, sub: strip(sub[1]) },
    action: act ? { cls: act[1], state: act[3], words: strip(act[4]), shut: / disabled\b/.test(act[2]),
                    title: (act[2].match(/ title="([^"]*)"/) || [])[1] ?? "" } : null,
    panels: [...h.matchAll(/data-cell-window-panel="([a-z]+)" data-t="cell-details-panel" data-t-id="[^"]*">/g)].map((m) => m[1]),
    strip: /data-cell-window-tab=|launch-text-tabs/.test(h),
    runner: (h.match(/data-details-runner="([^"]*)"/) || [])[1] ?? null,
    facts, items,
    place: (h.match(/<span class="cwh-place">([^<]*)<\/span>/) || [])[1] ?? "",
    address: (h.match(/data-cell-window-copy="([^"]*)" data-t="cell-window-copy"/) || [])[1] ?? "",
    log: log === null ? null : { titles: [...log.matchAll(/<strong class="cw-ev-title">([^<]*)<\/strong>/g)].map((m) => m[1]),
                                  details: [...log.matchAll(/<span class="cw-ev-detail">([^<]*)<\/span>/g)].map((m) => m[1]),
                                  empty: log.split('<section class="cw-sec cw-tail"')[0].includes('<p class="cw-empty">') },
    overviewEmpty: (h.match(/<p class="cw-empty" data-details-empty>([^<]*)<\/p>/) || [])[1] ?? null,
    tail: (h.match(/data-cell-log-view="([^"]*)" data-cell-log-live="([^"]*)" data-cell-log-fell="([^"]*)"/) || []).slice(1),
    chat: (h.match(/data-cell-chat-view="([^"]*)" data-cell-chat-carried="([^"]*)" data-t="cell-chat" data-t-id="[^"]*" data-t-state="([a-z]+)"/) || []).slice(1),
    chatPage: (h.match(/class="cw-chat-page" href="([^"]*)"/) || [])[1] ?? "",
    chatModel: (h.match(/data-cell-chat-model="([^"]*)"/) || [])[1] ?? null,
    // The settings edited in the block (cell-settings.js): the step's room, the map's place and the foot's slot, [key, state] each; the lines about the
    // whole step.
    editor: (h.match(/data-cell-settings-view="([^"]*)" data-t="cell-settings" data-t-id="[^"]*" data-t-state="([a-z]+)"/) || []).slice(1),
    says: [...h.matchAll(/class="setting-say[^"]*"[^>]*><div>.*?<span>([^<]*)<\/span>/g)].map((x) => x[1].replace(/&#39;/g, "'")),
    map: (h.match(/data-cell-window-place="([^"]*)" data-t="cell-window-place" data-t-id="[^"]*" data-t-state="([a-z]+)"/) || []).slice(1),
    foot: (h.match(/<div class="cw-foot" data-cell-window-foot="([^"]*)" data-running="([^"]*)"[^>]*>/) || []).slice(1),
    memory: { cards: [...String(seg("memory") || "").matchAll(/<span class="cw-mem-name">([^<]*)<\/span><span class="cw-mem-figure"[^>]*>([^<]*)<\/span><span class="cw-mem-sub">([^<]*)<\/span>/g)].map((m) => [m[1], m[2], m[3]]),
              rows: pairs(seg("memory")), buttons: buttons(seg("memory")) },
  };
};
const out = {};
"""

# Issue #450: what a cell's window is measured in, where the board draws it — the card's 🪟 chip (its value, or null), the 🎓
# badge of the trained window, the folded line's window, and which of the speed, context and window facts its Power node has.
_SPEECH_WIN = (
    'const win = (srv) => { const h = norm(m.nodeServerCardHtml(node, srv));'
    ' return [(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null, h.includes("mbadge-trained"),'
    ' norm(m.nodeServerCardHtml(node, srv, { fold: true })).includes(\'data-t="cell-row-ctx"\'),'
    ' Object.keys(CW(drawDetails(node, { ...srv, phase: "running" })).facts).filter((id) => ["speed", "context", "window"].includes(id))]; };'
)

# Issue #417: a share of each card is the rule of an engine's registry row (`vramPlan.share`), not of the id "vllm". vLLM's own row as the program
# tells the page (contract/controller.json); an engine the operator linked, of other names, by the same rule and its fields by meaning.
_VLLM_ROW = json.dumps(next(row for row in Contract.table("controller")["runners"] if row["id"] == "vllm"))
# llama.cpp's own row as the program tells the page: the fields it keeps each role in (`roleFields`), by which the page reads a build on values
# (#651 step 5, cell-plan.js CellFields.byRoles).
_LLAMA_ROW = json.dumps({**next(row for row in Contract.table("controller")["runners"] if row["id"] == "llama-server"), "tokenContext": True})
_SHARER_ROW = json.dumps({"id": "x-share", "words": {"name": {"en": "Sharer"}}, "modelField": "X_MODEL", "vramPlan": {"share": 0.5}, "keepsRam": True,
                          "gpuOnly": True, "paramCarriers": {"gpu-memory": {"fields": ["MEM_FRACTION"]}, "tensor-parallel": {"fields": ["TP_SIZE"]},
                                                             "cpu-offload": {"fields": ["OFFLOAD_GIB"]}},
                          "roleFields": {"gpu-memory": ["MEM_FRACTION"], "tensor-parallel": ["TP_SIZE"], "cpu-offload": ["OFFLOAD_GIB"]}})

# (id, setup, expression, expected JSON string, message). Filled from the pin
# workflow; see the OOP-rewrite journal (private), phase 7, snapshot 6.
PINS = [
    # ── card_phases ──
    ('card_anchor_stopped_configured_full',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))',
     '"<article class=\\"node-server configured-cell\\" data-t=\\"cell-card\\" data-t-id=\\"c22001\\" aria-label=\\"Assembly a\\" data-topology-llama=\\"1\\" data-cell-id=\\"c22001\\" data-llama-host=\\"10.0.0.5\\" > <span class=\\"topology-handle server-input \\" data-topology-llama-input=\\"1\\" data-cell-id=\\"c22001\\" data-llama-host=\\"10.0.0.5\\" title=\\"Proxy upstream target\\"></span> <div class=\\"node-ctrl-row\\"> <button class=\\"node-action-btn ok\\" type=\\"button\\" data-t=\\"cell-start\\" data-t-id=\\"c22001\\" data-node-cell-launch=\\"h1\\" data-cell-id=\\"c22001\\" data-node-cell-runner=\\"llama-server\\" data-node-cell-model=\\"a\\" data-node-cell-word=\\"a.gguf\\" title=\\"Start server\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not running\\">⟦stop⟧<span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn del\\" type=\\"button\\" data-t=\\"cell-delete\\" data-t-id=\\"c22001\\" data-node-slot-del=\\"c22001\\" data-cell-id=\\"c22001\\" data-node-cell-model=\\"a\\" title=\\"Remove assembly\\">⟦delete⟧<span class=\\"nab-lbl\\">Delete</span></button> </div> <div class=\\"node-server-lc\\"><span class=\\"lc-node done lc-done\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">reserved</span></span><span class=\\"lc-rail done\\"></span><button class=\\"lc-node lc-cfg-btn active lc-configured\\" type=\\"button\\" data-t=\\"cell-configure\\" data-t-id=\\"c22001\\" aria-label=\\"Configure: a\\" data-node-cell-start=\\"h1\\" data-cell-id=\\"c22001\\" data-node-role=\\"host\\" title=\\"Configure\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">configured</span></button><span class=\\"lc-rail future\\"></span><span class=\\"lc-node future lc-future\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">starting</span></span><span class=\\"lc-rail future\\"></span><span class=\\"lc-node future lc-future\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">running</span></span></div> <div class=\\"node-server-body\\"> <div class=\\"node-model-block\\" role=\\"button\\" tabindex=\\"0\\" data-node-detail=\\"c22001\\" data-cell-id=\\"c22001\\" title=\\"Open full model info\\"> <div class=\\"node-model-ident\\"> <strong class=\\"node-model-name\\" title=\\"a.gguf\\"><span>a</span></strong> </div> <div class=\\"node-model-row2\\"><span class=\\"model-chips\\"><span class=\\"mbadge mbadge-job node-job-chip\\" data-t=\\"cell-job-llm\\">⟦text⟧ LLM</span><span class=\\"mbadge mbadge-cmd node-runner-chip\\">🦙 llama.cpp</span><span class=\\"mbadge mbadge-gpu\\" title=\\"Configured to launch on the GPU — the actual device shows once running.\\">⟦gpu⟧ GPU</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-ram\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">RAM —</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-gpu\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">GPU —</span></span></div> </div> <div class=\\"topology-runtime-panel llama\\" data-topology-runtime-panel=\\"__cell__:c22001\\"> <div class=\\"topology-runtime-slots-head\\"> <strong>Slots <span class=\\"topology-muted\\">1</span></strong> </div> <div class=\\"topology-runtime-slots slot-chips-row\\"><span class=\\"slot-chip idle\\" title=\\"Slot 1\\"></span></div> </div> </div> </article>"',
     'positive: Якорь: полная карточка остановленной сконфигурированной ячейки (Start активен, ⟦settings⟧ configure активна); ячейка названа своим именем — data-t-id, data-cell-id у карточки, ручки и каждой кнопки, aria-label по имени модели; кнопки смены порта и «:22001» нет (2026-11-08)'),
    ('card_anchor_running_full',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "running" })))',
     '"<article class=\\"node-server running cpu-cell\\" data-t=\\"cell-card\\" data-t-id=\\"c22001\\" aria-label=\\"Assembly a\\" data-topology-llama=\\"1\\" data-cell-id=\\"c22001\\" data-llama-host=\\"10.0.0.5\\" > <span class=\\"cell-beam\\" aria-hidden=\\"true\\"></span> <span class=\\"topology-handle server-input running\\" data-topology-llama-input=\\"1\\" data-cell-id=\\"c22001\\" data-llama-host=\\"10.0.0.5\\" title=\\"Proxy upstream target\\"></span> <div class=\\"node-ctrl-row\\"> <button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not stopped\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn warn\\" type=\\"button\\" data-t=\\"cell-stop\\" data-t-id=\\"c22001\\" data-node-cell-stop=\\"h1\\" data-cell-id=\\"c22001\\" data-node-cell-model=\\"a\\" title=\\"Stop server\\">⟦stop⟧<span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Cannot remove while active\\">⟦delete⟧<span class=\\"nab-lbl\\">Delete</span></button> </div> <div class=\\"node-server-lc\\"><span class=\\"lc-node done lc-done\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">reserved</span></span><span class=\\"lc-rail done\\"></span><button class=\\"lc-node lc-cfg-btn done lc-done lc-cfg-live\\" type=\\"button\\" data-t=\\"cell-configure\\" data-t-id=\\"c22001\\" aria-label=\\"Configure: a\\" data-node-cell-start=\\"h1\\" data-cell-id=\\"c22001\\" data-node-role=\\"host\\" title=\\"Configure\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">configured</span></button><span class=\\"lc-rail done\\"></span><span class=\\"lc-node done lc-done\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">starting</span></span><span class=\\"lc-rail done\\"></span><span class=\\"lc-node active lc-running\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">running</span></span></div> <div class=\\"node-server-body\\"> <div class=\\"node-model-block\\" role=\\"button\\" tabindex=\\"0\\" data-node-detail=\\"c22001\\" data-cell-id=\\"c22001\\" title=\\"Open full model info\\"> <div class=\\"node-model-ident\\"> <strong class=\\"node-model-name\\" title=\\"a.gguf\\"><span>a</span></strong> </div> <div class=\\"node-model-row2\\"><span class=\\"model-chips\\"><span class=\\"mbadge mbadge-job node-job-chip\\" data-t=\\"cell-job-llm\\">⟦text⟧ LLM</span><span class=\\"mbadge mbadge-cmd node-runner-chip\\">🦙 llama.cpp</span><span class=\\"mbadge mbadge-cpu\\" title=\\"These assemblies compute on the CPU — no VRAM used, so they never appear next to a GPU.\\">⟦cpu⟧ CPU</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-ram\\" data-t-state=\\"unknown\\" title=\\"Not told: this machine&#39;s scout (before 2.35), its card reading or the engine does not report it. A dash, not a zero — a zero would say the assembly holds none.\\">RAM —</span><span class=\\"mbadge mbadge-mem-zero\\" data-t=\\"cell-gpu\\" data-t-state=\\"none\\" title=\\"VRAM held by this assembly&#39;s processes (live)\\">GPU 0</span><span class=\\"mbadge mbadge-mem-limit\\" data-t=\\"cell-mem-limit\\" data-t-state=\\"unknown\\" title=\\"This assembly&#39;s memory ceiling is not known.\\">⟦limit⟧ <span>—/—</span></span></span></div> </div> <div class=\\"topology-runtime-panel llama\\" data-topology-runtime-panel=\\"__cell__:c22001\\"> <div class=\\"topology-runtime-slots-head\\"> <strong>Slots <span class=\\"topology-muted\\">1</span></strong> </div> <div class=\\"topology-runtime-slots slot-chips-row\\"><span class=\\"slot-chip idle\\" title=\\"Slot 1\\"></span></div> </div> </div> </article>"',
     'as-is: Якорь: полная карточка running без gpuIndexes — as-is получает класс cpu-cell и чип 🧮 CPU; uptime в lifecycle-баре не передаётся никогда'),
    # A model's default cell is no cell since 2026-11-07: the maker's numbers are the launch builder's set, and the controller
    # retires the slots at its start. A mark an older controller left on a cell changes nothing on its card: it is removed and put
    # on autostart as any stopped cell is.
    ('cell_delete_old_default_mark_changes_nothing',
     'const DEL = (h) => { const b = norm(h).match(/<button class="node-action-btn ([a-z]+)" type="button"([^>]*?)>⟦delete⟧/);'
     ' return [b[1], (b[2].match(/title="([^"]*)"/) || [, ""])[1], /data-node-slot-del=/.test(b[2])]; };',
     '[DEL(m.nodeServerCardHtml(node, mk({ phase: "stopped", defaultFor: "Zeta-GGUF" }))), DEL(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))]',
     '[["del", "Remove assembly", true], ["del", "Remove assembly", true]]',
     "positive: остановленную ячейку убрать можно; negative: старая метка дефолтной ячейки ничего не закрывает"),
    # A deletion asks nothing of the machine (issue #772), and one that says nothing cannot be told to stop its assembly first: whatever its last report said
    # of the assembly, the card and the machine's page offer the deletion. A machine that answers keeps the rule of before: what runs there is stopped first.
    # Two waits hold the button on any machine: the deletion under way and this page's own start or stop.
    ('cell_delete_on_a_machine_that_says_nothing',
     'const SILENT = { online: false }, AWAITED = { online: false, waiting: true };'
     ' const may = (said, phase) => { const at = { ...node, online: true, ...said }, server = mk({ phase });'
     ' return [m.nodeServerCardHtml(at, server).includes("data-node-slot-del="), CW(drawDetails(at, server)).items.delete[0]]; };'
     ' const all = (said, phases) => Object.fromEntries(phases.map((phase) => [phase, may(said, phase)]));'
     ' const waits = { stop: () => rc._stoppingCells.add("c22001"), start: () => rc._pendingCellActions.set("c22001", "start"),'
     ' deletion: () => rc._deletingSlots.add("c22001") };'
     ' const held = (said) => Object.fromEntries(Object.entries(waits).map(([wait, begin]) => { begin();'
     ' try { return [wait, may(said, "running")]; } finally { for (const c of [rc._stoppingCells, rc._pendingCellActions, rc._deletingSlots]) c.clear(); } }));',
     '({ answers: all({}, ["running", "starting", "stopped"]),'
     ' silent: all(SILENT, ["running", "starting", "warming", "downloading", "stopping", "broken", "stopped"]),'
     ' awaited: all(AWAITED, ["running", "starting"]), held: held(SILENT) })',
     '{"answers": {"running": [false, false], "starting": [false, false], "stopped": [true, true]},'
     ' "silent": {"running": [true, true], "starting": [true, true], "warming": [true, true], "downloading": [true, true], "stopping": [true, true],'
     ' "broken": [true, true], "stopped": [true, true]},'
     ' "awaited": {"running": [true, true], "starting": [true, true]},'
     ' "held": {"stop": [false, false], "start": [false, false], "deletion": [false, false]}}',
     "positive: сборку молчащей машины можно удалить при любом слове её последнего доклада, и пока ждут первый доклад после перезапуска; negative: машина на связи —"
     " работающую сначала останавливают, а своё удаление, «Старт» и «Стоп» этой страницы держат кнопку везде (#772)"),
    ('cell_autostart_old_default_mark_changes_nothing',
     'const BOOT = (h) => { const b = norm(h).match(/<button class="node-action-btn ([a-z]+)" type="button"([^>]*?)>⟦boot-off⟧/);'
     ' return [b[1], (b[2].match(/title="([^"]*)"/) || [, ""])[1], /data-node-cell-boot=/.test(b[2])]; };',
     '[BOOT(m.nodeServerCardHtml(node, mk({ phase: "stopped", bootSupported: true, defaultFor: "Zeta-GGUF" }))),'
     ' BOOT(m.nodeServerCardHtml(node, mk({ phase: "stopped", bootSupported: true })))]',
     '[["off", "Enable autostart on boot", true], ["off", "Enable autostart on boot", true]]',
     "positive: переключатель автозапуска работает; negative: старая метка дефолтной ячейки его не закрывает"),
    ('card_cls_stopped_configured',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1];',
     'CLS(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))',
     '"node-server configured-cell"',
     'positive: phase stopped → класс configured-cell (не stopped: isConfiguredCell всегда истинен для stopped)'),
    ('card_cls_reserved',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1];',
     'CLS(m.nodeServerCardHtml(node, { cellId: "c22001", port: null, isSlot: true, phase: "reserved" }))',
     '"node-server stopped reserved-cell"',
     'positive: phase reserved → классы stopped + reserved-cell (единственный путь к классу stopped)'),
    ('card_cls_error',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1];',
     'CLS(m.nodeServerCardHtml(node, mk({ phase: "error" })))',
     '"node-server error"',
     'positive: phase error → класс error'),
    ('card_cls_broken',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1];',
     'CLS(m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: "engine init failed" } })))',
     '"node-server error"',
     'defect-history: 02578ac: phase broken → класс error (как у error, но управление другое)'),
    ('card_cls_running_with_gpu',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1];',
     'CLS(m.nodeServerCardHtml(node, mk({ phase: "running", gpuIndexes: [0], gpuMem: { "0": 2048 } })))',
     '"node-server running"',
     'negative: running с gpuIndexes и VRAM → чистый класс running, без cpu-cell'),
    ('card_cls_starting',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1];',
     'CLS(m.nodeServerCardHtml(node, mk({ phase: "starting" })))',
     '"node-server loading"',
     'positive: phase starting → класс loading'),
    ('card_cls_stopping_host',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; rc._stoppingHosts.add("h1");',
     'CLS(m.nodeServerCardHtml(node, mk({ phase: "running" })))',
     '"node-server stopping"',
     'positive: _stoppingHosts содержит хост → класс stopping (cpu-cell не добавляется: running=false)'),
    ('card_cls_deleting',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; rc._deletingSlots.add("c22001");',
     'CLS(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))',
     '"node-server deleting"',
     'positive: _deletingSlots содержит slotKey → класс deleting'),
    ('card_cls_new_reserved_flash',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; rc._newReservedCells.add("c22001");',
     'CLS(m.nodeServerCardHtml(node, { cellId: "c22001", port: null, isSlot: true, phase: "reserved" }))',
     '"node-server stopped reserved-cell reserved-new"',
     'positive: _newReservedCells содержит slotKey → вспышка reserved-new'),
    ('card_cls_new_reserved_other_port_negative',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; rc._newReservedCells.add("c22002");',
     'CLS(m.nodeServerCardHtml(node, { cellId: "c22001", port: null, isSlot: true, phase: "reserved" }))',
     '"node-server stopped reserved-cell"',
     'negative: _newReservedCells с именем другой ячейки → без reserved-new'),
    ('card_cls_cell_stopping_keeps_running_class',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; rc._stoppingCells.add("c22001");',
     'CLS(m.nodeServerCardHtml(node, mk({ phase: "running" })))',
     '"node-server running cpu-cell"',
     'as-is: as-is: остановка ЯЧЕЙКИ (_stoppingCells) меняет статус-строку, но класс article остаётся running (isStopping — только host-level)'),
    ('card_phase_default_slot_stopped',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1];',
     'CLS(m.nodeServerCardHtml(node, mk({})))',
     '"node-server configured-cell"',
     'positive: без phase и status у не-контроллера фаза по умолчанию stopped'),
    ('card_phase_status_phase_fallback',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1];',
     'CLS(m.nodeServerCardHtml(node, mk({ status: { phase: "running" } })))',
     '"node-server running cpu-cell"',
     'positive: s.status.phase используется, когда s.phase отсутствует'),
    ('card_phase_s_phase_wins_over_status_phase',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1];',
     'CLS(m.nodeServerCardHtml(node, mk({ phase: "stopped", status: { phase: "running" } })))',
     '"node-server configured-cell"',
     'negative: приоритет: s.phase побеждает s.status.phase'),
    ('card_handle_broken',
     'const HANDLE = (h) => norm(h).match(/<span class="topology-handle server-input ([^"]*)"/)[1];',
     'HANDLE(m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: "x" } })))',
     '"error"',
     'positive: healthCls рукоятки: broken → error'),
    ('card_handle_starting',
     'const HANDLE = (h) => norm(h).match(/<span class="topology-handle server-input ([^"]*)"/)[1];',
     'HANDLE(m.nodeServerCardHtml(node, mk({ phase: "starting" })))',
     '"loading"',
     'positive: healthCls рукоятки: starting → loading'),
    ('card_handle_stopped_empty',
     'const HANDLE = (h) => norm(h).match(/<span class="topology-handle server-input ([^"]*)"/)[1];',
     'HANDLE(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))',
     '""',
     'as-is: as-is: у stopped healthCls пустой — в class остаётся висящий пробел «server-input »'),
    ('card_broken_row',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: "engine init failed" } })))',
     '"<div class=\\"node-model-row2 model-status-line msl-err\\"><span class=\\"msl-err-icon\\" aria-hidden=\\"true\\">⟦failure⟧</span><span class=\\"msl-text\\" data-t=\\"cell-broken-error\\" data-t-id=\\"c22001\\" title=\\"engine init failed\\">failed: engine init failed</span></div>"',
     'defect-history: 02578ac: broken → строка с ⟦failure⟧, data-t=cell-broken-error, data-t-id=c22001, текст «failed: <error>»'),
    ('card_broken_row_cut_141',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: "x".repeat(141) } }))).match(/failed: (x*)(…?)<\\/span>/).slice(1)',
     '["xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx","…"]',
     'boundary: broken: ошибка 141 символ → обрезана до 140 и добавлено «…»'),
    ('card_broken_row_cut_140_boundary',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: "x".repeat(140) } }))).match(/failed: (x*)(…?)<\\/span>/).slice(1)',
     '["xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",""]',
     'boundary: broken: ровно 140 символов — целиком, без «…»'),
    ('card_broken_row_no_error_string',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "broken" })))',
     '"<div class=\\"node-model-row2 model-status-line msl-err\\"><span class=\\"msl-err-icon\\" aria-hidden=\\"true\\">⟦failure⟧</span><span class=\\"msl-text\\" data-t=\\"cell-broken-error\\" data-t-id=\\"c22001\\" title=\\"\\">failed: </span></div>"',
     'as-is: as-is: broken без status.error рисует «failed: » с пустым хвостом и пустым title'),
    ('card_broken_controls_stop_not_start',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     'CTRL(m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: "x" } })))',
     '"<button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not stopped\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn warn\\" type=\\"button\\" data-t=\\"cell-stop\\" data-t-id=\\"c22001\\" data-node-cell-stop=\\"h1\\" data-cell-id=\\"c22001\\" data-node-cell-model=\\"a\\" title=\\"Stop server\\">⟦stop⟧<span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Cannot remove while active\\">⟦delete⟧<span class=\\"nab-lbl\\">Delete</span></button>"',
     'defect-history: 02578ac: broken — процесс живой: Stop предлагается (cell-stop), Start и Delete заблокированы'),
    ('card_error_controls_start_not_stop',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     'CTRL(m.nodeServerCardHtml(node, mk({ phase: "error" })))',
     '"<button class=\\"node-action-btn ok\\" type=\\"button\\" data-t=\\"cell-start\\" data-t-id=\\"c22001\\" data-node-cell-launch=\\"h1\\" data-cell-id=\\"c22001\\" data-node-cell-runner=\\"llama-server\\" data-node-cell-model=\\"a\\" data-node-cell-word=\\"a.gguf\\" title=\\"Start server\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not running\\">⟦stop⟧<span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn del\\" type=\\"button\\" data-t=\\"cell-delete\\" data-t-id=\\"c22001\\" data-node-slot-del=\\"c22001\\" data-cell-id=\\"c22001\\" data-node-cell-model=\\"a\\" title=\\"Remove assembly\\">⟦delete⟧<span class=\\"nab-lbl\\">Delete</span></button>"',
     'negative: контраст к broken: error ведёт себя как stopped — Start и Delete активны, Stop заблокирован'),
    # Issue #162: the scout's watchdog brings a crashed assembly back. In the gap between a death and the restart the scout had already
    # scheduled, the topology calls the cell `error`, and the card offered «Start» with no Stop — so the operator pressed Start over a start
    # already coming, and had no press that would take the attempts away. The scout's note (`crash.retryTry`) tells the two cases apart.
    ('card_error_retry_controls_stop_not_start',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     'CTRL(m.nodeServerCardHtml(node, mk({ phase: "error", crash: { count: 2, retryTry: 2 } })))',
     '"<button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"the scout is restarting it by itself — stop it first · try 2\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn warn\\" type=\\"button\\" data-t=\\"cell-stop\\" data-t-id=\\"c22001\\" data-node-cell-stop=\\"h1\\" data-cell-id=\\"c22001\\" data-node-cell-model=\\"a\\" title=\\"Stop: the scout is restarting it by itself · try 2\\">⟦stop⟧<span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn del\\" type=\\"button\\" data-t=\\"cell-delete\\" data-t-id=\\"c22001\\" data-node-slot-del=\\"c22001\\" data-cell-id=\\"c22001\\" data-node-cell-model=\\"a\\" title=\\"Remove assembly\\">⟦delete⟧<span class=\\"nab-lbl\\">Delete</span></button>"',
     'positive: попытка на очереди: Stop активен и говорит, что снимает попытки, Start выключен и говорит почему (issue #162)'),
    ('card_error_retry_line',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "error", crash: { count: 2, retryTry: 2 } })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-text\\">restarting… · try 2</span></div>"',
     'positive: строка карточки между смертью и перезапуском — спиннер и «restarting… · try 2», а не пустота под блоком ошибки'),
    ('card_retry_chip_names_the_attempt',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming", crash: { count: 2, retryTry: 3 }, status: { lastError: { detail: "died of SIGSEGV" } } })))',
     '\"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>loading model into VRAM…</span><span class=\\"msl-prev-err\\" title=\\"Previous attempt failed: Reason not in the log died of SIGSEGV\\">⟦warn⟧ try 3</span></div>\"',
     'positive: ⚠ прошлой попытки на старте говорит, какой по счёту это запуск (issue #162), и причину берёт ту же, что блок ошибки карточки'),
    # Issue #787: the watchdog looks every 2 s. Till then the scout says that the process fell and not which start it brings (`justFell`), and the card said «failed» with a
    # «Start» on it over the start that was coming. The number is the scout's to say: without it the words are the same and name none.
    ('card_just_fell_controls_stop_not_start',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     '[{}, { crash: { count: 1, at: "T1" } }].map((said) => CTRL(m.nodeServerCardHtml(node, mk({ phase: "error", justFell: true, ...said }))).match(/title="[^"]*"/g).slice(0, 2))',
     '[["title=\\"the scout is restarting it by itself — stop it first\\"","title=\\"Stop: the scout is restarting it by itself\\""],["title=\\"the scout is restarting it by itself — stop it first\\"","title=\\"Stop: the scout is restarting it by itself\\""]]',
     'positive: упала только что — Start выключен, Stop активен, оба говорят, что скаут поднимет её сам, и номера попытки не называют (issue #787)'),
    ('card_just_fell_line',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     '[ROW(m.nodeServerCardHtml(node, mk({ phase: "error", justFell: true }))), ROW(m.nodeServerCardHtml(node, mk({ phase: "error", crash: { count: 5, gaveUp: true } })))]',
     '["<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-text\\">restarting…</span></div>",null]',
     'positive: строка карточки в первые секунды после падения — «restarting…» без номера; negative: скаут её оставил — строки нет (issue #787)'),
    ('card_error_no_note_keeps_start',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     'CTRL(m.nodeServerCardHtml(node, mk({ phase: "error", crash: { count: 3, gaveUp: true } }))) === CTRL(m.nodeServerCardHtml(node, mk({ phase: "error" })))',
     'true',
     'negative: скаут отказался перезапускать — карточка остаётся «не запустилась»: Start активен, Stop нет'),
    ('card_broken_no_llama_err_block',
     'const ERRBLK = (h) => (norm(h).match(/<div class="topology-remote-unreachable llama-err-block".*?<\\/span> <\\/div>/) || [null])[0];',
     'ERRBLK(m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: "x" } })))',
     'null',
     'negative: broken НЕ рисует блок llama-err-block (он только для isError)'),
    ('card_error_block_no_reason_title_undefined',
     'const ERRBLK = (h) => (norm(h).match(/<div class="topology-remote-unreachable llama-err-block".*?<\\/span> <\\/div>/) || [null])[0];',
     'ERRBLK(m.nodeServerCardHtml(node, mk({ phase: "error" })))',
     '"<div class=\\"topology-remote-unreachable llama-err-block\\" title=\\"undefined\\"> <span class=\\"llama-err-icon\\">⟦warn⟧</span> <span class=\\"llama-err-body\\"> <span class=\\"llama-err-friendly\\">Reason not in the log</span> <span class=\\"llama-err-hint\\">The assembly died without writing an error line. Open the assembly log on the host for the full tail.</span> </span> </div>"',
     'defect-history: 7897108: error без status.error и lastError → блок «Reason not in the log» + подсказка; as-is title="undefined", raw-span нет'),
    ('card_error_block_with_lastError_raw',
     'const ERRBLK = (h) => (norm(h).match(/<div class="topology-remote-unreachable llama-err-block".*?<\\/span> <\\/div>/) || [null])[0];',
     'ERRBLK(m.nodeServerCardHtml(node, mk({ phase: "error", lastError: "CUDA out of memory" })))',
     '"<div class=\\"topology-remote-unreachable llama-err-block\\" title=\\"CUDA out of memory\\"> <span class=\\"llama-err-icon\\">⟦warn⟧</span> <span class=\\"llama-err-body\\"> <span class=\\"llama-err-friendly\\">Not enough VRAM</span> <span class=\\"llama-err-hint\\">Try a lower quantization, reduce CTX_SIZE, or enable CPU offload.</span> <span class=\\"llama-err-raw\\">CUDA out of memory</span> </span> </div>"',
     'positive: error с lastError → классификация OOM, title=raw, появляется span llama-err-raw'),
    ('card_error_block_names_the_cause_found_in_the_crash_lines',
     'const ERRBLK = (h) => (norm(h).match(/<div class="topology-remote-unreachable llama-err-block".*?<\\/span> <\\/div>/) || [null])[0];',
     '(() => { const last = "E srv llama_server: exiting due to model loading error";'
     ' const tail = "0.00.39 E llama_init_from_model: quantized V cache requires flash_attn to be enabled\\n0.01.67 " + last;'
     ' const withTail = ERRBLK(m.nodeServerCardHtml(node, mk({ phase: "error", lastError: last, crash: { tail } })));'
     ' const noTail = ERRBLK(m.nodeServerCardHtml(node, mk({ phase: "error", lastError: last })));'
     ' return [withTail.includes(">Quantized V cache needs flash attention<"), withTail.includes("llama-err-raw\\">" + last), withTail.includes("title=\\"" + last),'
     ' noTail.includes(">Model loading failed<"), noTail.includes("Quantized")]; })()',
     '[true,true,true,true,false]',
     '2026-10-14: ячейка упала на «quantized V cache requires flash_attn», карточка писала «Model loading failed» и последнюю строку; с последними строками лога прогона (скаут 2.6+) карточка называет причину, строка скаута остаётся как raw; negative: без строк лога — как прежде'),
    ('card_error_no_status_error_no_row',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "error" })))',
     'null',
     'negative: error без status.error — статус-строки внутри модельного блока нет'),
    ('card_stopped_no_err_block',
     'const ERRBLK = (h) => (norm(h).match(/<div class="topology-remote-unreachable llama-err-block".*?<\\/span> <\\/div>/) || [null])[0];',
     'ERRBLK(m.nodeServerCardHtml(node, mk({ phase: "stopped", lastError: "CUDA out of memory" })))',
     'null',
     'negative: stopped даже с lastError не рисует блок ошибки'),
    ('card_stray_controller_flag_is_an_ordinary_cell',
     'const a = norm(m.nodeServerCardHtml(node, mk({ phase: "running", isSlot: false, isController: true, gpuIndexes: [0], clientIp: "10.9.9.9" })));'
     ' const b = norm(m.nodeServerCardHtml(node, mk({ phase: "running", isSlot: false, gpuIndexes: [0], clientIp: "10.9.9.9" })));',
     '[a === b, a.includes("data-node-ctrl-"), a.includes("topology-addr-link"), (a.match(/data-t-id="([^"]*)"/) || [])[1]]',
     '[true,false,false,"c22001"]',
     'negative: флаг isController (ячейка контроллера до шага 6.9) больше ничего не меняет — та же карточка ячейки машины: без легаси-шапки с адресом и ✎/⏹, ключ по id узла'),
    ('card_stray_status_error_draws_nothing',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     '[ROW(m.nodeServerCardHtml(node, mk({ phase: "error", status: { error: { kind: "oom", detail: "d", tail: "t" }, errorAt: 1700000040 } }))), ROW(m.nodeServerCardHtml(node, mk({ phase: "error", status: { error: "broken-style string" } })))]',
     '[null,null]',
     'negative: status.error (объект с errorAt или строка) при phase error — разбор журнала юнита контроллера (ушёл в шаге 6.9); такое поле больше не рисует строку ⚠ «Start failed · 60s», упавшая ячейка скаута говорит своим lastError'),
    ('card_prev_err_says_the_cause_of_its_own_lines',
     'const TIP = (h) => norm(h).match(/<span class="msl-prev-err" title="([^"]*)">/)[1];',
     '''[{ detail: "0.02.308.140 E llama_model_load: error loading model: error loading model architecture: unknown model architecture: 'qwen4exp-mtp'" }, { detail: "Failed to locate executable /x/run.sh" }, { detail: "Address already in use" }].map((e) => TIP(m.nodeServerCardHtml(node, mk({ phase: "warming", status: { lastError: e } }))))''',
     '["Previous attempt failed: The engine does not know this model&#39;s architecture 0.02.308.140 E llama_model_load: error loading model: error loading model architecture: unknown model architecture: &#39;qwen4exp-mtp&#39;", "Previous attempt failed: The start command could not be run Failed to locate executable /x/run.sh", "Previous attempt failed: The port is already in use Address already in use"]',
     'positive (issue #161): ⚠ прошлой попытки называет то, что названо в её собственных строках, — неизвестную архитектуру, незапущенную '
     'команду, занятый порт; до этого за любой отказ загрузить модель отвечала одна фраза «файл модели не найден или не читается — '
     'перекачайте», и по ней перекачивали целый файл'),
    ('card_prev_err_kind_words_nothing',
     'const TIP = (h) => norm(h).match(/<span class="msl-prev-err" title="([^"]*)">/)[1];',
     'TIP(m.nodeServerCardHtml(node, mk({ phase: "warming", status: { lastError: { kind: "model", detail: "exited (code 1)" } } })))',
     '"Previous attempt failed: Reason not in the log exited (code 1)"',
     'negative (issue #161): kind больше не подбирает фразу — строка, где причины нет, говорит, что её нет в логе (ведро причин уехало из '
     'контроллера вместе с kind: rust/crates/admin/src/fleet/cell_words.rs)'),
    ('card_err_status_ignored_when_phase_running',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "running", status: { error: { kind: "oom" } } })))',
     'null',
     'negative: status.error при phase running не рисуется (ветка только для isError)'),
    ('card_pending_start_turns_stopped_into_starting',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; rc._pendingCellActions.set("c22001", "start");',
     '[CLS(m.nodeServerCardHtml(node, mk({ phase: "stopped" }))), ROW(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))]',
     '["node-server loading","<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>starting</span></div>"]',
     'defect-history: 87f5ea7: pending action start на stopped-ячейке → класс loading и строка «starting»'),
    ('card_pending_start_controls_all_busy',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1]; rc._pendingCellActions.set("c22001", "start");',
     'CTRL(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))',
     '"<button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not stopped\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not running\\">⟦stop⟧<span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Cannot remove while active\\">⟦delete⟧<span class=\\"nab-lbl\\">Delete</span></button>"',
     'positive: pending start → isCellBusy: все четыре кнопки muted/disabled (нельзя нажать Start второй раз)'),
    ('card_pending_start_does_not_touch_error_phase',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; rc._pendingCellActions.set("c22001", "start");',
     '[CLS(m.nodeServerCardHtml(node, mk({ phase: "error" }))), ROW(m.nodeServerCardHtml(node, mk({ phase: "error" })))]',
     '["node-server error",null]',
     'negative: pending start переводит в starting ТОЛЬКО rawPhase stopped — error остаётся error'),
    ('card_pending_stop_row_and_stop_spinner',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1]; const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; rc._pendingCellActions.set("c22001", "stop");',
     '[ROW(m.nodeServerCardHtml(node, mk({ phase: "running" }))), CTRL(m.nodeServerCardHtml(node, mk({ phase: "running" })))]',
     '["<div class=\\"node-model-row2 model-status-line msl-stop\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate msl-bar-stop\\"><span></span></span><span class=\\"msl-text\\">STOPPING…</span></div>","<button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not stopped\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Stopping…\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Cannot remove while active\\">⟦delete⟧<span class=\\"nab-lbl\\">Delete</span></button>"]',
     'defect-history: 87f5ea7: pending action stop → строка STOPPING… и кнопка Stop со спиннером (disabled, title Stopping…)'),
    ('card_pending_start_is_the_cells',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     '[CLS(m.nodeServerCardHtml(node, mk({ phase: "stopped" }))),'
     ' (rc._pendingCellActions.set("c22001", "start"), CLS(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))),'
     ' ROW(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))]',
     '["node-server configured-cell","node-server loading","<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>starting</span></div>"]',
     'defect-history (d1256f3, 2026-11-08): запись машины о «старте» (по хосту) больше не делает её стоящие ячейки стартующими — она держала '
     'их все в starting, и её больше никто не ставит; стартующей стоящую ячейку делает её собственный старт (по её имени) — спиннер и «starting»'),
    # ── what the cell DOES, beside what runs it ──
    # ── the identity line: the name owns its own row ──
    ('card_name_owns_its_own_row',
     '',
     '(h => { const n = norm(h); return [n.includes("node-model-ident"), n.includes("node-model-row1"),'
     ' /<div class="node-model-ident"> <strong class="node-model-name"[^>]*><span>/.test(n)]; })'
     '(m.nodeServerCardHtml(node, mk({ phase: "running" })))',
     '[true,false,true]',
     'positive: имя стоит в СВОЕЙ строке и первым в ней — раньше делило строку с тремя чипами и получало 38-72px, отчего 20 имён из 31 переносились на две строки'),
    ('card_name_is_a_marquee_track',
     '',
     '(h => (norm(h).match(/<strong class="node-model-name"[^>]*><span>[^<]*<\\/span><\\/strong>/g) || []).length)'
     '(m.nodeServerCardHtml(node, mk({ phase: "running" })))',
     '1',
     'имя завёрнуто в дорожку, по которой оно едет при наведении: без внутреннего span бежать нечему, а сам css-ход равен «ширина коробки − ширина текста», то есть ноль для короткого имени'),
    ('card_chip_row_order_is_fixed',
     '',
     '(h => { const row = norm(h).match(/<span class="model-chips">(.*?)<\\/span><\\/div>/); '
     ' return (row ? row[1] : "").match(/mbadge-(job|cmd node-runner-chip|gpu|cpu|dev|vram|vram-est|quant|size|it)/g) || []; })'
     '(m.nodeServerCardHtml(node, mk({ phase: "stopped", model: "Qwen3-27B-it-Q4_K_M.gguf", modelSizeBytes: 17600000000 })))',
     '["mbadge-job","mbadge-cmd node-runner-chip","mbadge-gpu","mbadge-vram","mbadge-size"]',
     'positive: порядок ряда задан и постоянен — работа, движок, устройство, память, потом факты о файле; он и делает доску просматриваемой'),
    ('card_job_chip_from_runner',
     'const JOB = (h) => (norm(h).match(/data-t="cell-job-[a-z-]+"/g) || []);',
     'JOB(m.nodeServerCardHtml(node, mk({ phase: "running" })))',
     '["data-t=\\"cell-job-llm\\""]',
     'positive: работа названа СЛОВОМ и до движка — раньше «LLM» выражалось тем, что про строку молчат'),
    ('card_job_chip_tts_named_by_the_cell_itself',
     'const JOB = (h) => (norm(h).match(/data-t="cell-job-[a-z-]+"/g) || []);',
     'JOB(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { CELL_KIND: "command", COMMAND: "bash run_tts.sh" }, cellMeta: { kinds: ["tts", "tts.cosyvoice"] } })))',
     '["data-t=\\"cell-job-tts\\""]',
     'positive: синтезатор живёт КОМАНДНОЙ ячейкой — раннер про неё не знает, и назвать её работой может только её собственный отчёт'),
    ('card_job_chip_embedding_is_not_chat',
     'const JOB = (h) => (norm(h).match(/data-t="cell-job-[a-z-]+"/g) || []);',
     'JOB(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { ENABLE_EMBEDDINGS: "1" } })))',
     '["data-t=\\"cell-job-embed\\""]',
     'positive: эмбеддинговый сервер отдаёт ВЕКТОРЫ, а не чат — раннер у него всё тот же llama-server, и по одной таблице раннеров живая Qwen3-Embedding ходила с 💬 LLM'),
    ('card_job_chip_embeddings_off_is_chat',
     'const JOB = (h) => (norm(h).match(/data-t="cell-job-[a-z-]+"/g) || []);',
     'JOB(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { ENABLE_EMBEDDINGS: "0" } })))',
     '["data-t=\\"cell-job-llm\\""]',
     'negative: галка снята — обычная языковая модель; «0» это выключено, а не «поле присутствует»'),
    ('card_job_chip_two_jobs',
     'const JOB = (h) => (norm(h).match(/data-t="cell-job-[a-z-]+"/g) || []);',
     'JOB(m.nodeServerCardHtml(node, mk({ phase: "running", cellMeta: { kinds: ["tts", "asr"] } })))',
     '["data-t=\\"cell-job-asr\\"","data-t=\\"cell-job-tts\\""]',
     'две работы — два чипа, в порядке словаря, а не в порядке отчёта'),
    ('card_voice_runners_have_a_job_and_a_runner_chip',
     'const REG = [{ id: "personaplex", labelKey: "runnerPersonaplex", icon: "🗣️", gpuOnly: true }, { id: "qwen3-omni", labelKey: "runnerQwen3Omni", icon: "🎭", gpuOnly: true },'
     ' { id: "lfm-audio", labelKey: "runnerLfmAudio", icon: "🔊", gpuOnly: true }];'
     ' st.setState({ config: {}, runners: REG, artifacts: [], models: [], paths: {} });'
     ' const one = (runner, extra = {}) => norm(m.nodeServerCardHtml(node, mk({ phase: "stopped", slotConfig: { RUNNER: runner, MODEL_FILE: "personaplex-7b-v1/nvidia/SAFETENSORS" }, ...extra })));'
     ' globalThis.__one = one;',
     '(() => { const one = globalThis.__one; const jobs = (h) => (h.match(/data-t="cell-job-[a-z-]+"/g) || []).map((x) => x.slice(8, -1));'
     ' const runner = (h) => (h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null;'
     ' const dev = (h) => (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null;'
     ' const a = one("personaplex"), b = one("qwen3-omni"), c = one("lfm-audio", { cellMeta: { kinds: ["tts", "tts.lfm-audio"] } });'
     ' return [jobs(a), runner(a), dev(a), jobs(b), runner(b), jobs(c), runner(c), a.includes("⟦context-window⟧")]; })()',
     '[["cell-job-voice-chat"],"🗣️ PersonaPlex","⟦gpu⟧ GPU",["cell-job-llm","cell-job-voice-chat"],"🎭 Qwen3-Omni",["cell-job-tts"],"🔊 LFM2.5-Audio",false]',
     'positive: ячейка PersonaPlex — «речь → речь» и своя метка движка, карточка говорит ⚡ GPU до старта (у раннера нет CPU-режима) и не рисует окно в токенах; '
     'Qwen3-Omni — и чат, и голос, в порядке словаря; LFM2.5-Audio называет себя сама (tts). Метка движка — из реестра (иконка и ключ слов): таблицы в браузере для неё нет'),
    ('card_job_chip_silent_when_unknown',
     'const JOB = (h) => (norm(h).match(/data-t="cell-job-[a-z-]+"/g) || []);',
     'JOB(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })))',
     '[]',
     'negative: командная сборка, которая про себя не сказала — чипа НЕТ; выдуманная работа хуже неназванной'),
    ('card_pending_other_port_negative',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; rc._pendingCellActions.set("c22002", "start");',
     'CLS(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))',
     '"node-server configured-cell"',
     'negative: pending action другой ячейки (по её имени) не затрагивает эту'),
    ('card_stopping_host_row',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; rc._stoppingHosts.add("h1");',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "running" })))',
     '"<div class=\\"node-model-row2 model-status-line msl-stop\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate msl-bar-stop\\"><span></span></span><span class=\\"msl-text\\">STOPPING…</span></div>"',
     'positive: _stoppingHosts → строка msl-stop со спиннером и «STOPPING…»'),
    ('card_cell_stopping_row_and_ctrl',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1]; const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; rc._stoppingCells.add("c22001");',
     '[ROW(m.nodeServerCardHtml(node, mk({ phase: "running" }))), CTRL(m.nodeServerCardHtml(node, mk({ phase: "running" })))]',
     '["<div class=\\"node-model-row2 model-status-line msl-stop\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate msl-bar-stop\\"><span></span></span><span class=\\"msl-text\\">STOPPING…</span></div>","<button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not stopped\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Stopping…\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Cannot remove while active\\">⟦delete⟧<span class=\\"nab-lbl\\">Delete</span></button>"]',
     'positive: _stoppingCells с именем ячейки (cellId) → строка STOPPING… и Stop-кнопка со спиннером'),
    ('card_cell_stopping_requires_isSlot',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; rc._stoppingCells.add("c22001");',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "running", isSlot: false })))',
     'null',
     'negative: _stoppingCells учитывается в статус-строке только при s.isSlot (isSlot:false → строки нет)'),
    ('card_deleting_row_and_ctrl',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1]; const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; rc._deletingSlots.add("c22001");',
     '[ROW(m.nodeServerCardHtml(node, mk({ phase: "stopped" }))), CTRL(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))]',
     '["<div class=\\"node-model-row2 model-status-line msl-stop\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate msl-bar-stop\\"><span></span></span><span class=\\"msl-text\\">Removing…</span></div>","<button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not stopped\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not running\\">⟦stop⟧<span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Removing…\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"nab-lbl\\">Delete</span></button>"]',
     'positive: _deletingSlots → строка «Removing…» и Delete-кнопка со спиннером; Start заблокирован'),
    ('card_downloading_row_50pct',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "downloading", downloadedBytes: 1.5 * 2 ** 30, totalBytes: 3 * 2 ** 30 })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"msl-bar\\"><span style=\\"width:50%\\"></span></span><span class=\\"msl-text\\" data-live-dl>downloading model · 1.5/3.0 GB · 50%</span></div>"',
     'positive: скачивание 1.5/3 GB (двоичных, как в списке моделей) → width:50%, текст «downloading model · 1.5/3.0 GB · 50%»'),
    ('card_downloading_total0_width0_no_pct',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "downloading", downloadedBytes: 1.5 * 2 ** 30, totalBytes: 0 })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"msl-bar\\"><span style=\\"width:0%\\"></span></span><span class=\\"msl-text\\" data-live-dl>downloading model · 1.5 GB</span></div>"',
     'boundary: totalBytes 0 → width:0% и без процента; целое не известно — его и не сказано: «1.5 GB», а не «1.5/0.0 GB» (1.3.662)'),
    ('card_downloading_file_name',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "downloading", downloadingFile: "m.gguf", downloadedBytes: 3 * 2 ** 30, totalBytes: 3 * 2 ** 30 })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"msl-bar\\"><span style=\\"width:100%\\"></span></span><span class=\\"msl-text\\" data-live-dl>m.gguf · 3.0/3.0 GB · 100%</span></div>"',
     'positive: downloadingFile заменяет метку «downloading model»; 100% при равных байтах'),
    ('card_warming_vram',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming" })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>loading model into VRAM…</span></div>"',
     'defect-history: 75b2195: warming без CPU-признаков → «loading model into VRAM…»'),
    ('card_warming_measured_load',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming", readBytes: 12 * 2 ** 30, modelBytes: 42 * 2 ** 30, readBytesPerSec: 480 * 2 ** 20 })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar\\"><span style=\\"width:29%\\"></span></span><span class=\\"msl-text\\" data-live-load>loading model into VRAM… · 12.0/42.0 GB · 29% · 480 MB/s · ~2 min left</span></div>"',
     '1.3.662 (владелец, 2026-10-26: «с какой скоростью это загружается в память — делай, хочу чтобы работало»): скаут мерит чтение — '
     'строка загрузки говорит, сколько прочитано из всей модели, долю, скорость и остаток, полоса стоит на доле'),
    ('card_starting_measured_load',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "starting", readBytes: 3 * 2 ** 30, readBytesPerSec: 2 ** 30 })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>starting · 3.0 GB · 1.0 GB/s</span></div>"',
     'старт, чей процесс уже читает модель (движок Strata до того, как порт слушает), — то же; вес не измерен — без доли, полоса бежит'),
    ('card_warming_ram_ngl0',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming", slotConfig: { RUNNER: "llama-server", N_GPU_LAYERS: " 0 " } })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>loading model into RAM…</span></div>"',
     'defect-history: 75b2195: N_GPU_LAYERS «0» (с пробелами, trim) → «loading model into RAM…»'),
    ('card_warming_ram_moonshine',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming", slotConfig: { RUNNER: "Moonshine" } })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>loading model into RAM…</span></div>"',
     'defect-history: 75b2195: RUNNER moonshine (регистронезависимо) → RAM-текст'),
    ('card_warming_ram_cpu_only_row_any_name',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; st.setState({ config: {}, runners: [{ id: "x-ear", cpuOnly: true }], artifacts: [], models: [], paths: {} });',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming", slotConfig: { RUNNER: "x-ear" } })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>loading model into RAM…</span></div>"',
     'positive: #416: загружающийся движок, у которого в строке cpuOnly, — «into RAM», как бы он ни назывался'),
    ('card_warming_vram_gpu_only_row_any_name',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; st.setState({ config: {}, runners: [{ id: "x-ear", gpuOnly: true }], artifacts: [], models: [], paths: {} });',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming", slotConfig: { RUNNER: "x-ear" } })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>loading model into VRAM…</span></div>"',
     'negative: #416: загружающийся движок с gpuOnly — «into VRAM»; одно слово cpuOnly и ни одно имя не ведёт в RAM'),
    ('card_stray_load_progress_ignored',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];'
     ' const LP = { stage: "reading", read: 2 * 2 ** 30, total: 11 * 2 ** 30, files: [{ role: "model", name: "m.gguf", size: 10 * 2 ** 30, read: 2 * 2 ** 30, state: "reading" }] };',
     '[ROW(m.nodeServerCardHtml(node, mk({ phase: "warming", loadProgress: LP }))) === ROW(m.nodeServerCardHtml(node, mk({ phase: "warming" }))),'
     ' ROW(m.nodeServerCardHtml(node, mk({ phase: "starting", loadProgress: LP }))) === ROW(m.nodeServerCardHtml(node, mk({ phase: "starting" }))),'
     ' norm(m.nodeServerCardHtml(node, mk({ phase: "warming", loadProgress: LP }))).includes(\'data-t="cell-load"\')]',
     '[true,true,false]',
     'negative: loadProgress — замер загрузки ячейки контроллера по /proc (ушёл в шаге 6.9); такое поле ничего не меняет: та же строка, что без него, и хука cell-load нет'),
    ('card_warming_ngl1_stays_vram',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming", slotConfig: { RUNNER: "llama-server", N_GPU_LAYERS: "1" } })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>loading model into VRAM…</span></div>"',
     'negative: N_GPU_LAYERS «1» — не CPU, остаётся VRAM-текст'),
    ('card_warming_prev_err_chip',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming", status: { lastError: { detail: "CUDA error: out of memory", tail: "boom" } } }))).match(/<span class="msl-prev-err"[^>]*>⟦warn⟧<\\/span>/)[0]',
     '\"<span class=\\"msl-prev-err\\" title=\\"Previous attempt failed: Not enough VRAM boom\\">⟦warn⟧</span>\"',
     'defect-history: 75b2195: status.lastError при warming → чип ⟦warn⟧ с title «Previous attempt failed: <причина> <tail>» (переводы строк '
     'схлопнуты norm); с 2026-11-18 чип берёт ту же причину, что и блок ошибки карточки — classifyLlamaError по строкам прошлой попытки, '
     'а не фразу из таблицы её видов отказа'),
    ('card_warming_prev_err_chip_says_nothing_it_does_not_know',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming", status: { lastError: { detail: "dt" } } }))).match(/<span class="msl-prev-err"[^>]*>⟦warn⟧<\\/span>/)[0]',
     '\"<span class=\\"msl-prev-err\\" title=\\"Previous attempt failed: Model loading failed dt\\">⟦warn⟧</span>\"',
     'negative: строка, по которой ничего не узнать, — общее «загрузка не удалась», а не выдуманный вид отказа: там, где причина не названа,'
     'страница этого и не говорит (ср. пин err_undefined: пустая строка — «причины нет в логе»); без tail подсказка берёт detail'),
    ('card_warming_no_prev_err_chip',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "warming" }))).includes("msl-prev-err")',
     'false',
     'negative: warming без status.lastError — чипа ⚠ нет'),
    ('card_starting_row',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "starting" })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>starting</span></div>"',
     'positive: phase starting → спиннер и «starting»'),
    ('card_loading_row_with_progress_note',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "loading", status: { progressNote: "compiling 3/9" } })))',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>loading model · compiling 3/9</span></div>"',
     'positive: phase loading → «loading model» + « · <progressNote>» из журнала'),
    ('card_stopped_no_row',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0];',
     '[ROW(m.nodeServerCardHtml(node, mk({ phase: "stopped" }))), ROW(m.nodeServerCardHtml(node, mk({ phase: "running" })))]',
     '[null,null]',
     'negative: stopped и running без pending/stopping-сетов — статус-строки нет'),
    ('card_prec_deleting_row_over_stopping_but_class_stopping',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; rc._deletingSlots.add("c22001"); rc._stoppingHosts.add("h1");',
     '[CLS(m.nodeServerCardHtml(node, mk({ phase: "running" }))), ROW(m.nodeServerCardHtml(node, mk({ phase: "running" })))]',
     '["node-server stopping","<div class=\\"node-model-row2 model-status-line msl-stop\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate msl-bar-stop\\"><span></span></span><span class=\\"msl-text\\">Removing…</span></div>"]',
     'as-is: as-is расхождение приоритетов: deleting+stopping → строка говорит «Removing…» (isDeleting первее), а класс article — «stopping» (isStopping первее)'),
    ('card_prec_stopping_over_downloading',
     'const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; rc._stoppingHosts.add("h1");',
     'ROW(m.nodeServerCardHtml(node, mk({ phase: "downloading", downloadedBytes: 1, totalBytes: 2 })))',
     '"<div class=\\"node-model-row2 model-status-line msl-stop\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate msl-bar-stop\\"><span></span></span><span class=\\"msl-text\\">STOPPING…</span></div>"',
     'positive: приоритет: stopping побеждает downloading (rawPhase становится stopping)'),
    ('card_prec_cell_stopping_over_broken',
     'const CLS = (h) => norm(h).match(/<article class="([^"]*)"/)[1]; const ROW = (h) => (norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/) || [null])[0]; rc._stoppingCells.add("c22001");',
     '[CLS(m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: "x" } }))), ROW(m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: "x" } })))]',
     '["node-server error","<div class=\\"node-model-row2 model-status-line msl-stop\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate msl-bar-stop\\"><span></span></span><span class=\\"msl-text\\">STOPPING…</span></div>"]',
     'positive: приоритет строки: cell-stopping побеждает broken (💔 не рисуется), класс остаётся error'),
    ('card_lc_reserved_idx0',
     'const LC = (h) => (norm(h).match(/class="lc-node[^"]*"/g) || []).map((x) => x.slice(7, -1));',
     'LC(m.nodeServerCardHtml(node, { cellId: "c22001", port: null, isSlot: true, phase: "reserved" }))',
     '["lc-node active lc-reserved","lc-node lc-cfg-btn future lc-future","lc-node future lc-future","lc-node future lc-future"]',
     'positive: reserved: lcIdx 0 — шаг reserved активен; кнопкой смены порта он больше не бывает (2026-11-08: порт у ячейки только на прогон), configure — кнопка future'),
    ('card_lc_stopped_idx1',
     'const LC = (h) => (norm(h).match(/class="lc-node[^"]*"/g) || []).map((x) => x.slice(7, -1));',
     'LC(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))',
     '["lc-node done lc-done","lc-node lc-cfg-btn active lc-configured","lc-node future lc-future","lc-node future lc-future"]',
     'positive: stopped: lcIdx 1 — configured активен (lc-configured), reserved — пройденный шаг'),
    ('card_lc_error_idx1',
     'const LC = (h) => (norm(h).match(/class="lc-node[^"]*"/g) || []).map((x) => x.slice(7, -1));',
     'LC(m.nodeServerCardHtml(node, mk({ phase: "error" })))',
     '["lc-node done lc-done","lc-node lc-cfg-btn active lc-error","lc-node future lc-future","lc-node future lc-future"]',
     'positive: error: lcIdx 1, активный шаг configured окрашен lc-error'),
    ('card_lc_starting_idx2_no_cfg_no_port_btn',
     'const LC = (h) => (norm(h).match(/class="lc-node[^"]*"/g) || []).map((x) => x.slice(7, -1));',
     'LC(m.nodeServerCardHtml(node, mk({ phase: "starting" })))',
     '["lc-node done lc-done","lc-node done lc-done lc-cfg-live lc-cfg-starting","lc-node active lc-loading","lc-node future lc-future"]',
     'positive: starting: lcIdx 2 — configured пульсирует (lc-cfg-starting), ⚙ не кнопка (canConfigure false); кнопки порта нет вовсе'),
    ('card_lc_running_idx3',
     'const LC = (h) => (norm(h).match(/class="lc-node[^"]*"/g) || []).map((x) => x.slice(7, -1));',
     'LC(m.nodeServerCardHtml(node, mk({ phase: "running" })))',
     '["lc-node done lc-done","lc-node lc-cfg-btn done lc-done lc-cfg-live","lc-node done lc-done","lc-node active lc-running"]',
     'positive: running: lcIdx 3 — running активен, configured зелёный (lc-cfg-live) и остаётся кнопкой ⚙'),
    ('card_lc_broken_idx3_error',
     'const LC = (h) => (norm(h).match(/class="lc-node[^"]*"/g) || []).map((x) => x.slice(7, -1));',
     'LC(m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: "x" } })))',
     '["lc-node done lc-done","lc-node lc-cfg-btn done lc-done lc-cfg-live","lc-node done lc-done","lc-node active lc-error"]',
     'defect-history: 02578ac: broken — lcIdx 3 (шаг running активен), но окрашен lc-error'),
    ('card_lc_stopping_idx3',
     'const LC = (h) => (norm(h).match(/class="lc-node[^"]*"/g) || []).map((x) => x.slice(7, -1)); rc._stoppingHosts.add("h1");',
     'LC(m.nodeServerCardHtml(node, mk({ phase: "running" })))',
     '["lc-node done lc-done","lc-node lc-cfg-btn done lc-done lc-cfg-live","lc-node done lc-done","lc-node active lc-stopping"]',
     'positive: stopping: lcIdx 3, активный шаг окрашен lc-stopping'),
    ('card_lc_no_port_step',
     '',
     '["running", "stopped", "reserved", "error"].map((ph) => (h => h.includes("data-cell-port-reassign") || h.includes("lc-port") || h.includes(":22001"))(norm(m.nodeServerCardHtml(node, mk({ phase: ph })))))',
     '[false,false,false,false]',
     'negative (2026-11-08): ни в одном состоянии нет ни кнопки смены порта, ни «:22001» на шаге reserved — ячейка держит порт только '
     'на прогон, а переносить её на другой нечего (до 2026-11-08 у стоящей шаг был кнопкой порта)'),
    ('card_ctrl_reserved',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     'CTRL(m.nodeServerCardHtml(node, { cellId: "c22001", port: null, isSlot: true, phase: "reserved" }))',
     '"<button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Configure first\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not running\\">⟦stop⟧<span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn del\\" type=\\"button\\" data-t=\\"cell-delete\\" data-t-id=\\"c22001\\" data-node-slot-del=\\"c22001\\" data-cell-id=\\"c22001\\" title=\\"Remove assembly\\">⟦delete⟧<span class=\\"nab-lbl\\">Delete</span></button>"',
     'positive: reserved: Start заблокирован с title «Configure first», Delete активен'),
    ('card_ctrl_starting',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     'CTRL(m.nodeServerCardHtml(node, mk({ phase: "starting" })))',
     '"<button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Server not stopped\\">⟦start⟧<span class=\\"nab-lbl\\">Start</span></button><button class=\\"node-action-btn warn\\" type=\\"button\\" data-t=\\"cell-stop\\" data-t-id=\\"c22001\\" data-node-cell-stop=\\"h1\\" data-cell-id=\\"c22001\\" data-node-cell-model=\\"a\\" title=\\"Stop server\\">⟦stop⟧<span class=\\"nab-lbl\\">Stop</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Autostart needs scout 2.4 or newer on this machine\\">⟦boot-off⟧<span class=\\"nab-lbl\\">Autostart</span></button><button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Cannot remove while active\\">⟦delete⟧<span class=\\"nab-lbl\\">Delete</span></button>"',
     'positive: starting (без pending-сета): Stop активен, Start/Delete заблокированы'),
    ('card_ctrl_runner_from_cfg_vllm',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     '[CTRL(m.nodeServerCardHtml(node, mk({ phase: "stopped", slotConfig: { RUNNER: "vLLM" } }))).match(/data-node-cell-runner="([^"]*)"/)[1], CTRL(m.nodeServerCardHtml(node, mk({ phase: "stopped", slotConfig: { CELL_KIND: "command", COMMAND: "run.sh" } }))).match(/data-node-cell-runner="([^"]*)"/)[1]]',
     '["vllm","custom"]',
     'positive: data-node-cell-runner: RUNNER приводится к нижнему регистру (vLLM→vllm); command-ячейка → custom'),
    ('card_ctrl_role_undefined_asis',
     '',
     'norm(m.nodeServerCardHtml({ id: "h1", ip: "10.0.0.5" }, mk({ phase: "stopped" }))).match(/data-node-role="([^"]*)"/)[1]',
     '"undefined"',
     'as-is: as-is: узел без role → data-node-role="undefined" (escapeHtml(undefined) даёт строку «undefined»)'),
    ('card_ctrl_role_host',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "stopped" }))).match(/data-node-role="([^"]*)"/)[1]',
     '"host"',
     'negative: узел хоста (role host) → data-node-role="host", не controller'),
    ('card_ctrl_client_boot_unsupported',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     'CTRL(m.nodeServerCardHtml(node, mk({ phase: "stopped", bootEnabled: true }))).match(/<button class="node-action-btn (\\w+)" type="button" disabled title="([^"]*)">(⟦boot-off⟧)<span class="nab-lbl">Autostart/).slice(1)',
     '["muted","Autostart needs scout 2.4 or newer on this machine","⟦boot-off⟧"]',
     'negative: ячейка скаута старше 2.4 (bootSupported не сказан): автостарт muted, title говорит, что нужно, bootEnabled игнорируется (глиф ↥)'),
    ('card_ctrl_scout_boot_on',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     'CTRL(m.nodeServerCardHtml(node, mk({ phase: "stopped", bootSupported: true, bootEnabled: true }))).match(/<button class="node-action-btn (\\w+)" type="button"\\s+data-node-cell-boot="([^"]*)" data-cell-id="([^"]*)" data-node-cell-boot-action="(\\w+)"\\s+title="([^"]*)">(⟦boot-on⟧)/).slice(1)',
     '["ok","h1","c22001","disable","Disable autostart on boot","⟦boot-on⟧"]',
     'сборка скаута 2.4+ с автозапуском: «ok», кликабельна, action disable, глиф ↟ — как у ячейки контроллера'),
    ('card_ctrl_failed_cell_boot_can_be_taken_off',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     'CTRL(m.nodeServerCardHtml(node, mk({ phase: "error", bootSupported: true, bootEnabled: true }))).match(/<button class="node-action-btn (\\w+)" type="button"\\s+data-node-cell-boot="([^"]*)" data-cell-id="([^"]*)" data-node-cell-boot-action="(\\w+)"\\s+title="([^"]*)">(⟦boot-on⟧)/).slice(1)',
     '["ok","h1","c22001","disable","Disable autostart on boot","⟦boot-on⟧"]',
     'ячейка, которая не запустилась, с автозапуском: переключатель есть, иначе галку не снять и она запустится при следующей загрузке машины (2026-11-01)'),
    ('card_ctrl_scout_boot_off',
     'const CTRL = (h) => (norm(h).match(/<div class="node-ctrl-row"> (.*?) <\\/div>/) || [null, null])[1];',
     'CTRL(m.nodeServerCardHtml(node, mk({ phase: "stopped", bootSupported: true, bootEnabled: false }))).match(/<button class="node-action-btn (\\w+)" type="button"\\s+data-node-cell-boot="([^"]*)" data-cell-id="([^"]*)" data-node-cell-boot-action="(\\w+)"/).slice(1)',
     '["off","h1","c22001","enable"]',
     'сборка скаута 2.4+ без автозапуска: «off», кликабельна, action enable'),
    ('card_vram_claim_running',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "running", gpuIndexes: [0, 1], gpuMem: { "0": 2048, "1": 0 } }))).match(/data-cell-node="([^"]*)" data-cell-vram="([^"]*)"/).slice(1)',
     '["h1","0:2048"]',
     'positive: running с VRAM → data-cell-node/data-cell-vram «idx:MiB», GPU с 0 MiB не входит'),
    ('card_vram_claim_absent_stopped',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "stopped", gpuIndexes: [0], gpuMem: { "0": 2048 } }))).includes("data-cell-vram")',
     'false',
     'negative: stopped даже с gpuMem — атрибута data-cell-vram нет'),
    ('card_progress_panel_bare_starting',
     '',
     '(norm(m.nodeServerCardHtml(node, { cellId: "c22001", port: 22001, isSlot: true, phase: "starting" })).match(/<div class="topology-runtime-panel node-progress-panel">.*?<\\/div><\\/div>/) || [null])[0]',
     '"<div class=\\"topology-runtime-panel node-progress-panel\\"><div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>starting</span></div></div>"',
     'positive: ячейка без модели/команды (нет bodyBlock) при starting → статус-строка падает в node-progress-panel под карточкой'),
    ('card_cell_stopping_no_isSlot_row_null_but_stop_spinner_asis',
     'rc._stoppingCells.add("c22001"); const h = m.nodeServerCardHtml(node, mk({ phase: "running", isSlot: false }));',
     '[norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/)?.[0] ?? null, norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/)[1].split("</button>")[1] + "</button>"]',
     '[null,"<button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Stopping…\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"nab-lbl\\">Stop</span></button>"]',
     "as-is: AS-IS: isSlot:false + _stoppingCells → строка статуса null (line 255 требует isSlot), но кнопка Stop уже крутит спиннер (line 591 без guard'а)"),
    ('card_cell_stopping_isSlot_row_and_stop_spinner_agree',
     'rc._stoppingCells.add("c22001"); const h = m.nodeServerCardHtml(node, mk({ phase: "running" }));',
     '[norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/)?.[0] ?? null, norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/)[1].split("</button>")[1] + "</button>"]',
     '["<div class=\\"node-model-row2 model-status-line msl-stop\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate msl-bar-stop\\"><span></span></span><span class=\\"msl-text\\">STOPPING…</span></div>","<button class=\\"node-action-btn muted\\" type=\\"button\\" disabled title=\\"Stopping…\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"nab-lbl\\">Stop</span></button>"]',
     'negative: isSlot:true + _stoppingCells → строка STOPPING… и спиннер на Stop согласованы (контраст к as-is без isSlot)'),
    ('card_lc_pending_start_no_cfg_no_port_btn',
     'rc._pendingCellActions.set("c22001", "start"); const h = m.nodeServerCardHtml(node, mk({ phase: "stopped" }));',
     '[...norm(h).matchAll(/class="(lc-node[^"]*)"/g)].map((x) => x[1])',
     '["lc-node done lc-done","lc-node done lc-done lc-cfg-live lc-cfg-starting","lc-node active lc-loading","lc-node future lc-future"]',
     'positive: Ожидающий start (pendingCellActions) → лайфцикл starting (idx 2), configured пульсирует, ни lc-cfg-btn, ни lc-port-btn'),
    ('card_lc_deleting_idx1_configured_not_a_button',
     'rc._deletingSlots.add("c22001"); const h = m.nodeServerCardHtml(node, mk({ phase: "stopped" }));',
     '[...norm(h).matchAll(/class="(lc-node[^"]*)"/g)].map((x) => x[1])',
     '["lc-node done lc-done","lc-node active lc-configured","lc-node future lc-future","lc-node future lc-future"]',
     'positive: Удаление остановленной ячейки: lcIdx остаётся 1, шаг configured активен, но НЕ кнопка (canConfigure/canReassign false)'),
    ('card_lc_stopped_not_deleting_has_cfg_button',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "stopped" }));',
     '[...norm(h).matchAll(/class="(lc-node[^"]*)"/g)].map((x) => x[1])',
     '["lc-node done lc-done","lc-node lc-cfg-btn active lc-configured","lc-node future lc-future","lc-node future lc-future"]',
     'negative: остановленная ячейка без удаления → шаг-кнопка конфигурации на месте; шаг reserved — просто шаг, не кнопка порта'),
    ('card_starting_prev_err_chip_port',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "starting", status: { lastError: { detail: "Address already in use" } } }));',
     'norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/)[0]',
     '\"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>starting</span><span class=\\"msl-prev-err\\" title=\\"Previous attempt failed: The port is already in use Address already in use\\">⟦warn⟧</span></div>\"',
     'positive: Чип ⚠ прошлой ошибки цепляется и к обычной строке starting, не только к warming, и называет занятый порт своими словами'),
    ('card_starting_no_prev_err_chip_negative',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "starting", status: {} }));',
     'norm(h).includes("msl-prev-err")',
     'false',
     'negative: Без status.lastError строка starting не несёт чип ⚠'),
    ('card_loading_prev_err_chip_title_trimmed_no_tail_no_detail',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "loading", status: { lastError: { detail: "" } } }));',
     'norm(h).match(/<span class="msl-prev-err" title="([^"]*)">/)[1]',
     '"Previous attempt failed: Reason not in the log"',
     "boundary: Чип ⟦warn⟧ без tail и detail: title обрезан trim'ом до «Previous attempt failed: <причина>» без хвостовых пробелов"),
    ('card_loading_prev_err_chip_title_with_tail',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "loading", status: { lastError: { detail: "CUDA error: out of memory", tail: "T1\\nT2" } } }));',
     'norm(h).match(/<span class="msl-prev-err" title="([^"]*)">/)[1]',
     '"Previous attempt failed: Not enough VRAM T1 T2"',
     'positive: Чип ⚠ с tail: tail побеждает detail (err.tail || err.detail), хвост журнала в title'),
    ('card_legacy_ctrl_error_no_lastError_title_undefined_asis',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "error", isSlot: false, isController: true }));',
     'norm(h).match(/<div class="topology-remote-unreachable llama-err-block"[^>]*>.*?<\\/div>/)?.[0] ?? null',
     '"<div class=\\"topology-remote-unreachable llama-err-block\\" title=\\"undefined\\"> <span class=\\"llama-err-icon\\">⟦warn⟧</span> <span class=\\"llama-err-body\\"> <span class=\\"llama-err-friendly\\">Reason not in the log</span> <span class=\\"llama-err-hint\\">The assembly died without writing an error line. Open the assembly log on the host for the full tail.</span> </span> </div>"',
     'defect-history: 7897108 на легаси-пути: error без lastError всё равно объясняет («Reason not in the log» + hint), AS-IS title="undefined", raw-span отсутствует'),
    ('card_phase_literal_stopping_reads_as_loading_asis',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "stopping" }));',
     '[norm(h).match(/<article class="([^"]*)"/)[1], norm(h).match(/<span class="msl-text"(?: data-live-load)?>([^<]*)<\\/span>/)[1], [...norm(h).matchAll(/class="(lc-node[^"]*)"/g)].map((x) => x[1])]',
     '["node-server loading","starting",["lc-node done lc-done","lc-node lc-cfg-btn done lc-done lc-cfg-live lc-cfg-starting","lc-node active lc-loading","lc-node future lc-future"]]',
     'as-is: AS-IS: s.phase="stopping" буквально (без _stoppingHosts) не распознаётся — класс loading, строка «starting», лайфцикл на шаге starting; stopping существует только через реестры'),
    ('card_phase_unknown_foo_reads_as_loading_asis',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "foo" }));',
     '[norm(h).match(/<article class="([^"]*)"/)[1], norm(h).match(/<span class="msl-text"(?: data-live-load)?>([^<]*)<\\/span>/)[1], norm(h).match(/<span class="topology-handle server-input ([^"]*)"/)[1]]',
     '["node-server loading","starting","loading"]',
     'as-is: AS-IS: любая неизвестная фаза ("foo") → класс loading, строка «starting», handle loading — неизвестное рисуется как «загружается»'),
    ('card_cls_deleting_over_running_cpu_cell',
     'rc._deletingSlots.add("c22001"); const h = m.nodeServerCardHtml(node, mk({ phase: "running" }));',
     'norm(h).match(/<article class="([^"]*)"/)[1]',
     '"node-server deleting cpu-cell"',
     'positive: Прецедент класса: deleting побеждает running; cpu-cell всё равно добавлен (running без GPU)'),
    ('card_cls_running_not_deleting_negative',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "running" }));',
     'norm(h).match(/<article class="([^"]*)"/)[1]',
     '"node-server running cpu-cell"',
     'negative: Без _deletingSlots тот же running даёт класс running cpu-cell'),
    ('card_deleting_reserved_cls_row_in_empty_block_lc_no_buttons',
     'rc._deletingSlots.add("c22001"); const h = m.nodeServerCardHtml(node, mk({ phase: "reserved", model: "", slotConfig: {} })); const n = norm(h);',
     '[n.match(/<article class="([^"]*)"/)[1], n.match(/<div class="node-model-block node-model-block-empty">.*?<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/)?.[0] ?? null, [...n.matchAll(/class="(lc-node[^"]*)"/g)].map((x) => x[1])]',
     '["node-server deleting reserved-cell", "<div class=\\"node-model-block node-model-block-empty\\"> <div class=\\"node-model-ident\\"> ⟦models⟧ <strong class=\\"node-model-name\\"><span>c22001</span></strong> <span class=\\"node-reserved-tag\\">Reserved assembly</span> </div> <div class=\\"node-model-row2 model-status-line msl-stop\\"><span class=\\"topology-spinner stopping-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate msl-bar-stop\\"><span></span></span><span class=\\"msl-text\\">Removing…</span></div>", ["lc-node active lc-reserved", "lc-node future lc-future", "lc-node future lc-future", "lc-node future lc-future"]]',
     'positive: Удаление зарезервированной ячейки: класс deleting reserved-cell, строка Removing… внутри node-model-block-empty, лайфцикл теряет cfg-кнопку; имя пустой ячейки — её id, не «:22001»'),
    ('card_reserved_not_deleting_no_row_lc_cfg_negative',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "reserved", model: "", slotConfig: {} })); const n = norm(h);',
     '[n.match(/<article class="([^"]*)"/)[1], n.includes("model-status-line"), [...n.matchAll(/class="(lc-node[^"]*)"/g)].map((x) => x[1])]',
     '["node-server stopped reserved-cell",false,["lc-node active lc-reserved","lc-node lc-cfg-btn future lc-future","lc-node future lc-future","lc-node future lc-future"]]',
     'negative: зарезервированная без удаления: класс stopped reserved-cell, строки статуса нет, кнопка конфигурации на месте'),
    ('card_note_block_escaped',
     'st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [], cellNotes: { "c22001": "a <b> note" } }); const h = m.nodeServerCardHtml(node, mk({ phase: "stopped" }));',
     'norm(h).match(/<div class="node-server-note"[^>]*>.*?<\\/div>/)?.[0] ?? null',
     '"<div class=\\"node-server-note\\" title=\\"a &lt;b&gt; note\\">⟦note⟧ a &lt;b&gt; note</div>"',
     'positive: Заметка ячейки из topology.cellNotes[slotKey] рисуется блоком 💬 с экранированием в title и тексте'),
    ('card_note_block_absent_negative',
     'st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [], cellNotes: { "c22002": "other port" } }); const h = m.nodeServerCardHtml(node, mk({ phase: "stopped" }));',
     'norm(h).includes("node-server-note")',
     'false',
     'negative: заметка другой ячейки (c22002) не попадает на карточку c22001'),
    # Step 7 of the owner's plan (2026-11-08): a cell listens on its machine's loopback and the controller reaches it through the
    # scout's door, so a card says nothing of the cell's own port. The words a board of before carried draw nothing.
    ('card_says_no_port_unreachable',
     'st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [], server: { ip: "10.0.0.20" }, cellPortRange: { from: 22001, to: 22999 } }); const h = m.nodeServerCardHtml(node, mk({ phase: "running", reachable: false, firewall: { state: "blocked" } })); st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [] });',
     '[norm(h).includes("topology-remote-unreachable\\">"), norm(h).includes("ufw"), norm(h).includes("firewall-cmd"), norm(h).includes("unreachable from server")]',
     '[false,false,false,false]',
     'negative (2026-11-08): работает, reachable=false, blocked — блока недостижимости и команды ufw нет: ячейка слушает петлю своей '
     'машины, контроллер доходит до неё через скаут; до шага 7 карточка просила открыть контроллеру диапазон ячеек'),
    ('card_broken_object_body_object_Object_asis',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "broken", status: { error: { kind: "oom" } } }));',
     'norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/)[0]',
     '"<div class=\\"node-model-row2 model-status-line msl-err\\"><span class=\\"msl-err-icon\\" aria-hidden=\\"true\\">⟦failure⟧</span><span class=\\"msl-text\\" data-t=\\"cell-broken-error\\" data-t-id=\\"c22001\\" title=\\"[object Object]\\">failed: [object Object]</span></div>"',
     'as-is: AS-IS зеркало: phase broken со status.error-ОБЪЕКТОМ → String(obj) → «failed: [object Object]» в тексте и title'),
    ('card_loading_row_no_progress_note',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "loading", status: {} }));',
     'norm(h).match(/<div class="node-model-row2 model-status-line[^"]*">.*?<\\/div>/)[0]',
     '"<div class=\\"node-model-row2 model-status-line\\"><span class=\\"topology-spinner\\" aria-hidden=\\"true\\"></span><span class=\\"msl-bar indeterminate\\"><span></span></span><span class=\\"msl-text\\" data-live-load>loading model</span></div>"',
     'negative: phase loading без progressNote → текст ровно «loading model», без суффикса « · note» и без чипа'),
    ('card_lc_warming_still_offers_cfg_btn_asis',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "warming" }));',
     '[...norm(h).matchAll(/class="(lc-node[^"]*)"/g)].map((x) => x[1])',
     '["lc-node done lc-done","lc-node lc-cfg-btn done lc-done lc-cfg-live lc-cfg-starting","lc-node active lc-loading","lc-node future lc-future"]',
     'as-is: AS-IS: canConfigure исключает только phase==="starting" — при warming шаг configured всё ещё кнопка lc-cfg-btn (конфиг предлагается пока модель грузится)'),
    ('card_lc_downloading_still_offers_cfg_btn_asis',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "downloading" }));',
     '[...norm(h).matchAll(/class="(lc-node[^"]*)"/g)].map((x) => x[1])',
     '["lc-node done lc-done","lc-node lc-cfg-btn done lc-done lc-cfg-live lc-cfg-starting","lc-node active lc-loading","lc-node future lc-future"]',
     'as-is: AS-IS: то же для downloading — lc-cfg-btn присутствует (контраст к card_lc_starting_idx2_no_cfg_no_port_btn)'),
    ('card_handle_error_empty_cls',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "error" }));',
     'norm(h).match(/<span class="topology-handle server-input ([^"]*)"/)[1]',
     '""',
     'positive: healthCls для phase error пустой (isStopped включает isError) — тот же висячий пробел в классе handle, что и у stopped'),
    ('card_handle_reserved_empty_cls',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "reserved", model: "", slotConfig: {} }));',
     'norm(h).match(/<span class="topology-handle server-input ([^"]*)"/)[1]',
     '""',
     'positive: healthCls для reserved пустой (isStopped включает isReserved)'),
    ('card_handle_running_cls',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "running" }));',
     'norm(h).match(/<span class="topology-handle server-input ([^"]*)"/)[1]',
     '"running"',
     'negative: healthCls running → «running» (контраст к пустым error/reserved)'),
    ('card_pending_start_reserved_not_promoted',
     'rc._pendingCellActions.set("c22001", "start"); const h = m.nodeServerCardHtml(node, mk({ phase: "reserved", model: "", slotConfig: {} }));',
     '[norm(h).match(/<article class="([^"]*)"/)[1], norm(h).includes("model-status-line")]',
     '["node-server stopped reserved-cell",false]',
     'negative: Ожидающий start НЕ повышает reserved до starting (только rawPhase==="stopped") — класс stopped reserved-cell, строки нет'),
    ('card_cls_stopping_host_over_error',
     'rc._stoppingHosts.add("h1"); const h = m.nodeServerCardHtml(node, mk({ phase: "error", lastError: "boom" }));',
     '[norm(h).match(/<article class="([^"]*)"/)[1], norm(h).includes("llama-err-block"), [...norm(h).matchAll(/class="(lc-node[^"]*)"/g)].map((x) => x[1])]',
     '["node-server stopping",false,["lc-node done lc-done","lc-node lc-cfg-btn done lc-done lc-cfg-live","lc-node done lc-done","lc-node active lc-stopping"]]',
     'positive: Host-level stopping побеждает phase error: класс stopping, блок ошибки исчезает (isError false), лайфцикл idx 3 lc-stopping'),
    ('card_ctrl_runner_default_llama_server',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "stopped", slotConfig: {} }));',
     'norm(h).match(/data-node-cell-runner="([^"]*)"/)[1]',
     '"llama-server"',
     'positive: slotConfig без RUNNER и CELL_KIND → data-node-cell-runner по умолчанию llama-server'),
    ('card_ctrl_runner_cmd_cell_custom',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "stopped", model: "", slotConfig: { CELL_KIND: "command", COMMAND: "exec ./run.sh", RUNNER: "whisper" } }));',
     'norm(h).match(/data-node-cell-runner="([^"]*)"/)[1]',
     '"custom"',
     'positive: CELL_KIND command → data-node-cell-runner=custom даже при заданном RUNNER (isCmdCell побеждает)'),
    ('card_ctrl_runner_absent_when_running_negative',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "running" }));',
     'norm(h).includes("data-node-cell-runner")',
     'false',
     'negative: running → Start заглушён, атрибут data-node-cell-runner не эмитится'),
    ('card_copy_counts_the_whole_model',
     'const P1 = 29608446496, P2 = 28800138432, W = P1 + P2;\nconst ROWS = (first = {}, second = {}) => [\n  { path: "S/IQ1/s-00001-of-00002.gguf", kind: "model", size: P1 + P2, parts: 2, partsFound: 2, ...first },\n  { path: "S/IQ1/s-00002-of-00002.gguf", kind: "model", size: P2, ...second }];\nconst LINE = (extra, models = ROWS()) => {\n  st.setState({ ...st.state, models });\n  const n = norm(m.nodeServerCardHtml(node, { port: 22001, isSlot: true, model: "s", slotConfig: { RUNNER: "strata", MODEL_FILE: "S/IQ1/s-00001-of-00002.gguf" }, phase: "downloading", ...extra }));\n  return [n.match(/<span class="msl-bar"><span style="width:([^"]*)"/)[1], n.match(/<span class="msl-text" data-live-dl>([^<]*)<\\/span>/)[1]]; };',
     '[LINE({ downloadingFile: "s-00001-of-00002.gguf", downloadedBytes: 28500000000, totalBytes: W }),\n  LINE({ downloadingFile: "s-00002-of-00002.gguf (2/2)", downloadedBytes: P1 + 25920124589, totalBytes: W }),\n  LINE({ downloadingFile: "s-00001-of-00002.gguf", downloadedBytes: 28500000000, totalBytes: W }, ROWS({ partsFound: 1 })),\n  LINE({ downloadingFile: "s-00001-of-00002.gguf", downloadedBytes: 28500000000, totalBytes: W }, ROWS({ size: P1 + P2 + 1000 })),\n  LINE({ downloadingFile: "s-00001-of-00002.gguf", downloadedBytes: 28500000000, totalBytes: W }, []),\n  LINE({ downloadingFile: "mmproj-s.gguf (3/3)", downloadedBytes: W + 104857600, totalBytes: W + 209715200 }),\n  LINE({ downloadedBytes: 28500000000, totalBytes: W })]',
     '[["49%","s-00001-of-00002.gguf · 26.5/54.4 GB · 49%"],["95%","s-00002-of-00002.gguf (2/2) · 51.7/54.4 GB · 95%"],["49%","s-00001-of-00002.gguf · 26.5/54.4 GB · 49%"],["49%","s-00001-of-00002.gguf · 26.5/54.4 GB · 49%"],["49%","s-00001-of-00002.gguf · 26.5/54.4 GB · 49%"],["100%","mmproj-s.gguf (3/3) · 54.5/54.6 GB · 100%"],["49%","downloading model · 26.5/54.4 GB · 49%"]]',
     'карточка при копировании: скаут шлёт ВЕСЬ объём старта (все части, проектор, черновик) и сколько его здесь (issue #262); страница показывает эти цифры как есть и ничего не складывает сама: первая часть 28.5 ГБ из 54.4 — «26.5/54.4 GB · 49%», вторая на 90 % — «51.7/54.4 GB · 95%», проектор поверх частей — «54.5/54.6 GB · 100%»; negative: список знает не все части (partsFound 1) / размер строки не сходится (список устарел) / списка нет вовсе — цифры те же, скаутовы, страница от списка не зависит; скаут имени не назвал — «downloading model» и те же цифры'),
    ('card_downloading_33pct_rounding',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "downloading", downloadedBytes: 2 ** 30, totalBytes: 3 * 2 ** 30 })); const n = norm(h);',
     '[n.match(/<span class="msl-bar"><span style="width:([^"]*)"/)[1], n.match(/<span class="msl-text" data-live-dl>([^<]*)<\\/span>/)[1]]',
     '["33%","downloading model · 1.0/3.0 GB · 33%"]',
     'boundary: Скачивание 1/3: Math.round(33.33) → width 33% и «· 33%»'),
    ('card_downloading_67pct_rounding_up',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "downloading", downloadedBytes: 2 * 2 ** 30, totalBytes: 3 * 2 ** 30 })); const n = norm(h);',
     '[n.match(/<span class="msl-bar"><span style="width:([^"]*)"/)[1], n.match(/<span class="msl-text" data-live-dl>([^<]*)<\\/span>/)[1]]',
     '["67%","downloading model · 2.0/3.0 GB · 67%"]',
     'boundary: Скачивание 2/3: Math.round(66.67) округляет вверх → 67%'),
    ('card_slot_card_has_no_legacy_head_negative',
     'const h = m.nodeServerCardHtml(node, mk({ phase: "running", gpuIndexes: [0], gpuMem: { "0": 2048 } }));',
     '[norm(h).includes("node-server-head"), norm(h).includes("node-gpu-badge")]',
     '[false,false]',
     'negative: Слот-карточка (isSlot) не имеет легаси-шапки: gpuBadges вычислены, но не эмитятся'),
    # ── card_chips ──
    ('card_name_from_s_model_not_model_file',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "models/Qwen3-8B-Q4_K_M.gguf", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "other-model.gguf" } })));',
     'h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3)',
     '["models/Qwen3-8B-Q4_K_M.gguf","Qwen3-8B"]',
     'defect-history: 61022e0: имя на карточке берётся из s.model (label parseModelName), slotConfig.MODEL_FILE не участвует'),
    ('card_name_title_prefers_model_path',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "Qwen3-8B-Q4_K_M.gguf", modelPath: "/srv/models/Qwen3-8B-Q4_K_M.gguf" })));',
     'h.match(/<strong class="node-model-name" title="([^"]*)">/)[1]',
     '"/srv/models/Qwen3-8B-Q4_K_M.gguf"',
     'positive: title имени модели: s.modelPath побеждает s.model'),
    ('card_name_absent_when_no_s_model',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "other-model.gguf" } })));',
     'h.includes("node-model-name")',
     'false',
     'negative: без s.model блок модели не рисуется вовсе — MODEL_FILE из конфига имя не даёт'),
    ('chip_llama',
     'const h = norm(m.nodeServerCardHtml(node, mk({})));',
     '(h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"🦙 llama.cpp"',
     'positive: RUNNER llama-server → чип 🦙 llama.cpp'),
    ('chip_default_runner_missing',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { MODEL_FILE: "a.gguf" } })));',
     '(h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"🦙 llama.cpp"',
     'positive: RUNNER отсутствует и CELL_KIND не command → по умолчанию llama-server → 🦙'),
    ('chip_vllm',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "vllm" } })));',
     '(h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"⚡ vLLM"',
     'positive: RUNNER vllm → чип ⚡ vLLM'),
    ('chip_whisper',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "whisper" } })));',
     '(h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"🎙️ whisper"',
     'positive: RUNNER whisper → чип 🎙️ whisper'),
    ('chip_moonshine',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "moonshine" } })));',
     '(h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"🌙 moonshine"',
     'positive: RUNNER moonshine → чип 🌙 moonshine'),
    ('chip_transcribe',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "transcribe" } })));',
     '(h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"📝 transcribe.cpp"',
     'positive: RUNNER transcribe → чип 📝 transcribe.cpp'),
    ('chip_seamless',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "seamless" } })));',
     '(h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"🌐 seamless"',
     'defect-history: a58497e: RUNNER seamless получает чип 🌐 seamless'),
    ('chip_translate',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "translate" } })));',
     '(h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"🔄 nllb"',
     'positive: RUNNER translate → чип 🔄 nllb'),
    ('chip_custom_command_cell',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     '(h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"🛠️ command"',
     'positive: CELL_KIND command без RUNNER → чип 🛠️ command'),
    ('chip_resolved_image',
     'st.setState({ ...st.state, runners: [{ id: "vllm", iconImage: "data:image/webp;base64,AAAA" }] }); const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "vllm" } })));',
     r'h.includes("<img class=\"engine-mark-image\" src=\"data:image/webp;base64,AAAA\"")',
     'true',
     'issue #235: значок движка приходит из состояния и рисуется как img'),
    ('chip_unknown_runner_none',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "foo-engine" } })));',
     '(h.match(/<span class="mbadge mbadge-cmd node-runner-chip">([^<]*)<\\/span>/) || [])[1] ?? null',
     'null',
     'negative: неизвестный RUNNER → чипа раннера нет (runnerChipHtml вернул пустую строку)'),
    # ── trained window: a 🎓 badge right after the model's name ──
    ('trained_badge_after_name',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "vllm", tokenContext: true }, { id: "seamless" }, { id: "translate" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ ctxTrained: 131072 })));',
     '(h.match(/<\\/strong><span class="mbadge mbadge-trained"[^>]*>⟦trained⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     '"131k"',
     'positive: обученное окно — бейдж 🎓 сразу после имени модели, в том же формате, что 🪟'),
    ('trained_badge_absent',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "vllm", tokenContext: true }, { id: "seamless" }, { id: "translate" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({})));',
     'h.includes("mbadge-trained")',
     'false',
     'negative: обученного числа нет — бейджа нет вовсе, а не прочерк'),
    ('trained_never_the_window',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "vllm", tokenContext: true }, { id: "seamless" }, { id: "translate" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ ctxTrained: 131072 })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     'null',
     'defect-class: обученное число НЕ становится чипом 🪟 — окно ячейки без ctxMax остаётся неизвестным'),
    ('trained_badge_tip',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "vllm", tokenContext: true }, { id: "seamless" }, { id: "translate" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ ctxTrained: 131072 })));',
     '(h.match(/mbadge-trained" title="([^"]*)"/) || [])[1] ?? null',
     '"Trained context — the window the weights were trained with, as the running server&#39;s model card or the GGUF header reports it. Not the window this assembly serves: that one is CTX_SIZE."',
     'positive: подсказка называет это обученным окном и отсылает к 🪟 за обслуживаемым'),
    ('trained_badge_not_on_speech',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "vllm", tokenContext: true }, { id: "seamless" }, { id: "translate" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ ctxTrained: 131072, slotConfig: { RUNNER: "seamless" } })));',
     'h.includes("mbadge-trained")',
     'false',
     'negative: речевая ячейка не носит токенное обученное окно'),
    ('speech_seamless_stopped_no_token_window',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "vllm", tokenContext: true }, { id: "seamless" }, { id: "translate" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ ctxMax: 4096, slotConfig: { RUNNER: "seamless", CTX_SIZE: "100000" } })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     'null',
     'defect-history: a58497e: остановленный seamless — речевая ячейка: ни ctxMax, ни CTX_SIZE не дают чип 🪟'),
    ('speech_translate_is_not_speech',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "vllm", tokenContext: true }, { id: "seamless" }, { id: "translate" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ ctxMax: 4096, slotConfig: { RUNNER: "translate" } })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     '"4.1k"',
     'negative: перевод (работа translate) меряет окно токенами, а не звуком — не ячейка речи: s.ctxMax 4096 даёт чип 🪟 4.1k'),
    ('speech_audio_ms_window',
     'const h = norm(m.nodeServerCardHtml(node, mk({ ctxMax: 4096, cellMeta: { maxAudioMs: 25000 } })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     '"25 s"',
     'positive: cellMeta.maxAudioMs>0 делает ячейку речевой даже у llama: окно ⟦context-window⟧ 25 s побеждает ctxMax'),
    ('speech_audio_ms_zero_falls_to_ctx',
     'const h = norm(m.nodeServerCardHtml(node, mk({ ctxMax: 4096, cellMeta: { maxAudioMs: 0 } })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     '"4.1k"',
     'boundary: maxAudioMs=0 — граница: не речевая, показывается токенное окно 4.1k'),
    ('speech_whisper_no_audio_ms_no_chip',
     'const h = norm(m.nodeServerCardHtml(node, mk({ ctxMax: 4096, slotConfig: { RUNNER: "whisper", CTX_SIZE: "8192" } })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     'null',
     'negative: whisper без maxAudioMs: окна нет вовсе (ни ctxMax, ни CTX_SIZE)'),
    # ── issue #450: a speech cell by its work (model-jobs.js windowInSound), not by a list of four engine ids ──
    ('speech_window_said_asr_no_tokens',
     _SPEECH_WIN + ' st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }, { id: "custom" }] });'
     ' const cmd = { CELL_KIND: "command", COMMAND: "exec ./hear.sh" };',
     '[win(mk({ ctxMax: 4096, ctxTrained: 131072, cellMeta: { kinds: ["asr"] }, slotConfig: cmd })),'
     ' win(mk({ ctxMax: 4096, ctxTrained: 131072, cellMeta: { kinds: ["asr"] }, slotConfig: {} })),'
     ' win(mk({ ctxMax: 4096, ctxTrained: 131072, slotConfig: cmd })), win(mk({ ctxMax: 4096, ctxTrained: 131072, slotConfig: {} }))]',
     json.dumps([[None, False, False, []], [None, False, False, []], ["4.1k", False, False, []], ["4.1k", True, True, ["speed", "context"]]]),
     'issue #450: ячейка-команда и ячейка без настроек, что сказали asr, без maxAudioMs окна в токенах не носят — ни 🪟 4.1k, ни 🎓, '
     'ни окна на строке, ни скорости и контекста в фактах (по списку id обе носили); negative: те же ячейки без слов о себе — окно как было, '
     'у ячейки без настроек — токенное: её раннер по умолчанию llama-server'),
    ('speech_window_whisper_said_tts',
     _SPEECH_WIN,
     '[win(mk({ ctxMax: 4096, ctxTrained: 131072, cellMeta: { kinds: ["tts"] }, slotConfig: { RUNNER: "whisper" } })),'
     ' win(mk({ ctxMax: 4096, ctxTrained: 131072, slotConfig: { RUNNER: "whisper" } }))]',
     json.dumps([["4.1k", False, False, []], [None, False, False, []]]),
     'issue #450: ячейка whisper, чей живой отчёт сказал tts, — не ячейка речи: окно 🪟 4.1k, как у прочих (🎓, окна строки и фактов нет: '
     'whisper — не токенный раннер); negative: whisper без слов о себе — работа его пакета asr, окна в токенах нет'),
    # The stand-in's setState gives a row its package's jobs when it says none (withJobs, the preamble): the original setState keeps
    # the whisper row without them, as the program sends the row of a runner no package speaks for.
    ('speech_window_row_without_jobs',
     _SPEECH_WIN + ' stModule.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }, { id: "whisper" }, { id: "seamless", jobs: [] }] });',
     '[win(mk({ ctxMax: 4096, slotConfig: { RUNNER: "whisper" } })), win(mk({ ctxMax: 4096, slotConfig: { RUNNER: "seamless" } })),'
     ' win(mk({ ctxMax: 4096, cellMeta: { maxAudioMs: 20000 }, slotConfig: { RUNNER: "whisper" } }))]',
     json.dumps([["4.1k", False, False, []], ["4.1k", False, False, []], ["20 s", False, False, ["window"]]]),
     'issue #450: строка раннера без jobs (ключа нет) и с пустым jobs — не ячейка речи, догадки по id нет: окно 🪟 4.1k, как у прочих; '
     'negative: ячейка сама сказала окно звуком (maxAudioMs) — 🪟 20 s и длина звука в фактах, что бы ни сказала строка'),
    # #651 step 5 (a review finding at #673, the coordinator's letter of 2026-12-13): a build on values keeps the fields its move left for
    # the way back, the old window field among them, and no start reads them. The page says the window the controller says (`ctxMax`, and
    # `ctxServed` while the server runs): null is a window the engine decides, and no chip, line or fact says a number for it then; the
    # trained window's 🎓 stays. The card's 🪟, its 🎓, the folded line's window, the window among the Power node's facts. The window in the table of
    # the settings is held by test_js_cell_settings.py (idle_rows, window_of_the_model).
    ('window_is_the_controller_s_and_never_the_field_a_move_left',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} });'
     ' const look = (srv) => { const card = norm(m.nodeServerCardHtml(node, srv)); const line = norm(m.nodeServerCardHtml(node, srv, { fold: true }));'
     ' const chip = (h) => (h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null;'
     ' return [chip(card), card.includes("mbadge-trained"), (line.match(/data-t="cell-row-ctx"[^>]*>([^<]*)</) || [])[1] ?? null,'
     ' CW(drawDetails(node, { ...srv, phase: "running" })).facts.context?.[0] ?? null]; };'
     ' const kept = { RUNNER: "llama-server", MODEL_FILE: "a.gguf", CTX_SIZE: "32768" };',
     '[look(mk({ ctxMax: null, ctxTrained: 131072, slotConfig: { ...kept, roleWords: { context: null } } })),'
     ' look(mk({ ctxMax: 65536, ctxTrained: 131072, slotConfig: { ...kept, roleWords: { context: "65536" } } })),'
     ' look(mk({ ctxMax: null, ctxTrained: 131072, slotConfig: kept }))]',
     json.dumps([[None, True, "⟦trained⟧ 131k", "not reported"], ["65.5k", True, "⟦context-window⟧ 65.5k / ⟦trained⟧ 131k", "65.5k of 131k"],
                 [None, True, "⟦trained⟧ 131k", "not reported"]], ensure_ascii=False),
     '#651 шаг 5 (находка ревью к #673): окно сборки — слово контроллера (ctxMax): сборка на значениях со старым полем окна, '
     'которое перенос оставил для отката, его не показывает ни на карточке, ни в строке, ни в фактах «Питания»; '
     'ctxMax null — окно решает движок: числа окна нет, 🎓 остаётся; negative: окно значений показано везде одним числом; '
     'сборка на полях без ctxMax тоже не берёт число из поля'),
    ('ctx_999',
     'const h = norm(m.nodeServerCardHtml(node, mk({ ctxMax: 999 })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     '"999"',
     'boundary: formatCtxTokens: 999 печатается как есть (ниже порога 1000)'),
    ('ctx_1000',
     'const h = norm(m.nodeServerCardHtml(node, mk({ ctxMax: 1000 })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     '"1k"',
     'boundary: formatCtxTokens: ровно 1000 → 1k'),
    ('ctx_99950',
     'const h = norm(m.nodeServerCardHtml(node, mk({ ctxMax: 99950 })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     '"100k"',
     'boundary: formatCtxTokens: 99950 округляется до 100k (toFixed(1) даёт 100.0)'),
    ('ctx_131072',
     'const h = norm(m.nodeServerCardHtml(node, mk({ ctxMax: 131072 })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     '"131k"',
     'positive: formatCtxTokens: ≥100k без дроби → 131k'),
    ('ctx_token_cell_window_is_the_controller_s',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} });'
     ' const ctx = (extra) => (norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "llama-server", CTX_SIZE: "32768" }, ...extra }))).match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null;',
     '[ctx({ ctxMax: 32768 }), ctx({})]',
     '["32.8k",null]',
     'positive: токенная ячейка (runner с tokenContext в state.runners) говорит окно контроллера — ctxMax, который он читает из её роли; '
     'negative (#651 шаг 5): без ctxMax окна нет — поле CTX_SIZE страница не читает: у сборки на значениях это поле отката'),
    ('ctx_slot_runner_own_field',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true, roleFields: { context: ["CTX_SIZE"] } }, { id: "vllm", tokenContext: true, roleFields: { context: ["MAX_MODEL_LEN"] } }, { id: "strata", tokenContext: true, roleFields: { context: ["STRATA_CONTEXT"] } }], artifacts: [], models: [], paths: {} });'
     ' const ctx = (cfg, ctxMax = null) => (norm(m.nodeServerCardHtml(node, mk({ slotConfig: cfg, ctxMax }))).match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null;'
     ' const strata = { RUNNER: "strata", CTX_SIZE: "4096", STRATA_CONTEXT: "131072" }, vllm = { RUNNER: "vllm", CTX_SIZE: "4096", MAX_MODEL_LEN: "65536" };',
     '[ctx(strata, 131072), ctx(vllm, 65536), ctx({ RUNNER: "vllm", CTX_SIZE: "4096" }), ctx(strata), ctx(vllm)]',
     '["131k","65.5k",null,null,null]',
     'defect-history: окно ячейки без отчёта машины — из поля самого раннера (Strata — STRATA_CONTEXT, vLLM — MAX_MODEL_LEN), '
     'а не из CTX_SIZE, который наследует каждый конфиг: это поле читает контроллер (ctxMax), страница говорит его число; '
     'negative: у vLLM без MAX_MODEL_LEN окна нет, а не чужие 4096; #651 шаг 5: без ctxMax страница не читает ни одного поля окна'),
    ('ctx_slot_cfg_no_runner_registry_asis',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "llama-server", CTX_SIZE: "32768" } })));',
     '(h.match(/<span class="mbadge mbadge-ctx"[^>]*>⟦context-window⟧ ([^<]*)<\\/span>/) || [])[1] ?? null',
     'null',
     'as-is: КАК ЕСТЬ: при пустом state.runners дефолтный реестр llama-edit без tokenContext → llama-ячейка не токенная, CTX_SIZE-чипа нет'),
    ('crash_chip_says_how_many',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", crash: { count: 3, at: "2026-09-06T21:52:16+0400", kind: "gpu-hang", reason: "CUDA error: the launch timed out" }, slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     '[(h.match(/<span class="mbadge mbadge-crashed"[^>]*data-t="cell-crashed">([^<]*)<\\/span>/) || [])[1] ?? null, (h.match(/<span class="mbadge mbadge-crashed" title="([^"]*)"/) || [])[1] ?? null]',
     '["⟦crash⟧ 3×","This assembly crashed 3 times since it was last started by hand. Last one at 2026-09-06T21:52:16+0400: CUDA error: the launch timed out"]',
     'positive: ячейка падала — на карточке чип ⟦crash⟧ 3× с data-t=cell-crashed, а в подсказке время и слова самой смерти: systemd поднимает её обратно, и без этого чипа вечер с тремя падениями выглядит ровной работой'),
    ('crash_chip_carries_the_log_tail',
     'const h = m.nodeServerCardHtml(node, mk({ model: "", crash: { count: 1, at: "2026-09-24T21:00:00+0400", kind: "gpu-oom", reason: "CUDA error: out of memory", tail: "I load_model: loading\\nE ggml_cuda: CUDA error: out of memory" }, slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } }));',
     '(h.match(/<span class="mbadge mbadge-crashed" title="([^"]*)"/) || [])[1] ?? null',
     '"This assembly crashed 1 time since it was last started by hand. Last one at 2026-09-24T21:00:00+0400: CUDA error: out of memory\\n\\nI load_model: loading\\nE ggml_cuda: CUDA error: out of memory"',
     'positive: скаут (2.6+) прислал последние строки лога упавшего запуска — они в подсказке 💥 после причины, через пустую строку, как у ячейки контроллера её журнал'),
    ('crash_note_says_why_it_does_not_come_back',
     'const crash = { count: 1, at: "12:00", kind: "gpu-oom", reason: "CUDA error: out of memory", tail: "L1" };'
     ' const refused = { error: "the on-demand group g1a2b3c4d has no place for c1 now", key: "onDemandStartAfterFall", params: { cell: "c1", group: "g1a2b3c4d" } };'
     ' const says = (over) => { const srv = mk({ phase: "error", model: "", crash: { ...crash, ...over }, slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } });'
     ' const tip = (m.nodeServerCardHtml(node, srv).match(/<span class="mbadge mbadge-crashed" title="([^"]*)"/) || [])[1] ?? null, { details } = CW(drawDetails(node, srv)).log;'
     ' return [tip?.split("\\n\\n").slice(1), details.slice(details.indexOf("last at 12:00: CUDA error: out of memory"))]; };',
     '[says({ refused }), says({ refused: { error: "package rejected" } }), says({})]',
     '[[["The machine does not start c1 again by itself: the on-demand group g1a2b3c4d has no place for it now. A new request starts it in its turn.", "L1"],'
     ' ["last at 12:00: CUDA error: out of memory", "The machine does not start c1 again by itself: the on-demand group g1a2b3c4d has no place for it now. A new request starts it in its turn."]],'
     ' [["package rejected", "L1"], ["last at 12:00: CUDA error: out of memory", "package rejected"]], [["L1"], ["last at 12:00: CUDA error: out of memory"]]]',
     '#755: группа не дала машине поднять упавшую модель. Причина падения стоит как стояла, а рядом — в подсказке и в журнале окна — сказано, почему машина её не поднимает и кто запустит. '
     'Отказ без ключа сказан словами машины. negative: отказа нет — только причина и строки лога'),
    ('error_block_title_carries_the_log_tail',
     '',
     '(m.nodeServerCardHtml(node, mk({ phase: "error", lastError: "CUDA out of memory", crash: { count: 4, gaveUp: true, reason: "CUDA out of memory", tail: "L1\\nL2" } })).match(/llama-err-block" title="([^"]*)"/) || [])[1] ?? null',
     '"CUDA out of memory\\n\\nL1\\nL2"',
     'positive: ячейка скаута лежит — при наведении на блок ошибки причина и последние строки её лога'),
    ('error_block_title_without_a_tail',
     '',
     '(m.nodeServerCardHtml(node, mk({ phase: "error", lastError: "CUDA out of memory", crash: { count: 1, reason: "CUDA out of memory" } })).match(/llama-err-block" title="([^"]*)"/) || [])[1] ?? null',
     '"CUDA out of memory"',
     'negative: строк нет (скаут старше 2.6, пустой лог) — подсказка та же, что была: одна причина, без пустых строк'),
    ('crash_chip_absent_when_never',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", crash: { count: 0 }, slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     'h.includes("mbadge-crashed")',
     'false',
     'negative: не падала — чипа нет; ноль падений это не «падала ноль раз»'),
    ('crash_chip_absent_without_the_field',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     'h.includes("mbadge-crashed")',
     'false',
     'negative: клиентская ячейка поля не несёт вовсе (systemd контроллера про неё не знает) — и чипа не появляется'),
    ('stale_cmd_stopped',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", cellMeta: { sourceState: "stale" }, slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     '(h.match(/<span class="mbadge mbadge-stale-src"[^>]*data-t="cell-source-stale">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"⟦newer⟧ old server"',
     'defect-history: 0036c42: cellMeta.sourceState=stale на остановленной command-ячейке → чип ⟦newer⟧ old server с data-t=cell-source-stale'),
    # The model was re-issued on HF — the same ⇪, but about the WEIGHTS, and
    # only on a llama cell: vLLM and whisper get their weights differently.
    ('model_stale_size',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelFresh: "size" })));',
     '(h.match(/<span class="mbadge mbadge-stale-model"[^>]*data-t="cell-model-stale">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"⟦newer⟧ model re-issued"',
     'positive: размер разошёлся с HF → чип ⇪ на карточке ячейки'),
    ('model_stale_date',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelFresh: "date" })));',
     'h.includes("mbadge-stale-model")',
     'true',
     'и коммит новее нашего файла — тоже'),
    # The file on disk has already been swapped, but the process is still
    # running the old weights: it holds the INODE, not the name. Silence
    # here would read as "already updated".
    ('model_disk_newer',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelDiskNewer: true })));',
     '(h.match(/<span class="mbadge mbadge-disk-newer"[^>]*data-t="cell-model-disk-newer">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"⟦pending⟧ file updated"',
     'positive: файл новее запуска ячейки → чип «перезапусти, когда удобно»'),
    ('model_disk_newer_absent',
     'const a = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelDiskNewer: false }))).includes("mbadge-disk-newer");'
     ' const b = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf" }))).includes("mbadge-disk-newer");',
     '[a, b]',
     '[false,false]',
     'negative: файл не новее — молчим; поля нет вовсе (клиентская ячейка, остановленная) — тоже молчим'),
    ('model_disk_newer_and_hf_differs_are_two_facts',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelDiskNewer: true, modelFresh: "size" })));',
     '[h.includes("mbadge-disk-newer"), h.includes("mbadge-stale-model")]',
     '[true,true]',
     '«на диске новее, чем крутится» и «на HF другой файл» — разные утверждения и два разных чипа'),
    # Up to three files take part in a launch: the weights, mmproj, and the
    # draft. All from HF, all get re-issued — the chip must speak about any
    # of them AND name which one.
    ('launch_stale_names_the_file',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelFresh: "same",'
     ' launchFresh: [{ role: "mmproj", file: "mmproj-BF16.gguf", state: "size" }] })));'
     ' const chip = (h.match(/data-t="cell-model-stale">([^<]*)<\\/span>/) || [])[1] ?? null;'
     ' const tip = (h.match(/mbadge mbadge-stale-model" title="([^"]*)"/) || [])[1] ?? "";',
     '[chip, tip.includes("mmproj-BF16.gguf"), tip.includes("mmproj")]',
     '["⟦newer⟧ model re-issued \u00b7 mmproj",true,true]',
     'positive: перевыпустили mmproj, а не веса — чип есть, и он НАЗЫВАЕТ файл; без этого оператор идёт искать обновление модели, которого нет'),
    ('launch_stale_model_alone_says_nothing_extra',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf",'
     ' launchFresh: [{ role: "model", file: "m.gguf", state: "date" }] })));',
     '(h.match(/data-t="cell-model-stale">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"⟦newer⟧ model re-issued"',
     'дело в весах — приписки нет: чип и так про модель, уточнять нечего'),
    ('launch_stale_lists_every_file',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", launchFresh: ['
     ' { role: "model", file: "m.gguf", state: "size" },'
     ' { role: "draft", file: "mtp.gguf", state: "date" }] })));'
     ' const tip = (h.match(/mbadge mbadge-stale-model" title="([^"]*)"/) || [])[1] ?? "";',
     '[(h.match(/data-t="cell-model-stale">([^<]*)<\\/span>/) || [])[1] ?? null, tip.includes("m.gguf"), tip.includes("mtp.gguf")]',
     '["⟦newer⟧ model re-issued \u00b7 draft",true,true]',
     'разошлись двое — в подсказке оба, а в чипе назван тот, о ком без уточнения не догадаться'),
    ('launch_stale_ignores_same_and_unknown',
     'const a = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", launchFresh: [] }))).includes("mbadge-stale-model");'
     ' const b = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf",'
     ' launchFresh: [{ role: "mmproj", file: "p.gguf", state: "unknown" }] }))).includes("mbadge-stale-model");',
     '[a, b]',
     '[false,false]',
     'negative: всё сошлось — молчим; «не знаем» — тоже молчим, ⇪ над непроверенным файлом и есть исходный дефект'),
    ('launch_disk_newer_names_the_file',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelDiskNewer: false, launchDiskNewer: ["draft"] })));'
     ' const tip = (h.match(/mbadge mbadge-disk-newer" title="([^"]*)"/) || [])[1] ?? "";',
     '[(h.match(/data-t="cell-model-disk-newer">([^<]*)<\\/span>/) || [])[1] ?? null, tip.includes("draft")]',
     '["⟦pending⟧ file updated \u00b7 draft",true]',
     'positive: подменили черновик, а не веса — «перезапусти» сказано и названо, что именно обновилось'),
    # The weights moved to a library: the cell still starts — from there — and
    # the card says so, instead of looking like a cell whose files are local.
    ('library_chip_names_the_store',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelStore: { stores: [{ id: "lib-a", name: "NAS" }], roles: ["model"] } })));'
     ' const tip = (h.match(/mbadge mbadge-lib" title="([^"]*)"/) || [])[1] ?? "";',
     '[(h.match(/data-t="cell-model-in-library">([^<]*)<\\/span>/) || [])[1] ?? null, tip.startsWith("In the library NAS, not on this disk")]',
     '["⟦library⟧ NAS",true]',
     'positive: веса лежат только в библиотеке — на карточке чип 📚 с её именем, в подсказке «не на этом диске»'),
    ('library_chip_names_the_file',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelStore: { stores: [{ id: "lib-a", name: "NAS" }], roles: ["mmproj"] } })));'
     ' const tip = (h.match(/mbadge mbadge-lib" title="([^"]*)"/) || [])[1] ?? "";',
     '[(h.match(/data-t="cell-model-in-library">([^<]*)<\\/span>/) || [])[1] ?? null, tip.includes("mmproj")]',
     '["⟦library⟧ NAS · mmproj",true]',
     'в библиотеке не веса, а проектор — чип называет файл, как ⇪ и ⟳'),
    ('library_chip_names_every_library',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelStore: { stores: [{ id: "a", name: "NAS" }, { id: "b", name: "RO" }], roles: ["model", "draft"] } })));',
     '(h.match(/data-t="cell-model-in-library">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"⟦library⟧ NAS, RO · draft"',
     'файлы в двух библиотеках — названы обе, а не первая за всех'),
    ('library_chip_escapes_the_name',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelStore: { stores: [{ id: "x", name: "N<AS" }], roles: ["model"] } })));',
     '(h.match(/data-t="cell-model-in-library">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"⟦library⟧ N&lt;AS"',
     'имя библиотеки задаёт оператор — в тексте чипа оно экранировано (mbadge текст не экранирует)'),
    ('library_cell_start_asks_nothing',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "stopped", model: "m.gguf", modelStore: { stores: [{ id: "lib-a", name: "NAS" }], roles: ["model", "mmproj"] } })));',
     '[(h.match(/<button[^>]*data-t="cell-start"[^>]*>/) || [""])[0].includes("data-node-cell-launch"), h.includes("data-node-cell-library")]',
     '[true,false]',
     'negative: ▶ ячейки с моделью в библиотеке несёт только старт — без имени библиотеки и списка файлов для вопроса «с диска или из библиотеки»: скаут читает модель на месте'),
    # The review of !1202, finding 4: a build on an engine ID that starts by its own line (#721) whose start the controller refuses now — no
    # adapter, or one nobody else has read (`ownLine` of its row, OwnLine::form) — has the ▶ withheld, saying why in the build window's
    # words; the next reading after the adapter is marked as read says no refusal, and the ▶ is back. The last refused start (`startRefusal`,
    # history) withholds nothing: it is the group row's to say.
    ('own_line_refusal_withholds_the_start',
     'const start = (extra) => { const h = norm(m.nodeServerCardHtml(node, mk({ phase: "stopped", model: "m.gguf", engineId: "E34", ...extra })));'
     '   const b = (h.match(/<button[^>]*>⟦start⟧/) || [""])[0]; return [b.includes("data-node-cell-launch"), (b.match(/title="([^"]*)"/) || [])[1] ?? null]; };',
     '[start({ ownLine: { refusal: "noAdapter", modelField: "MODEL_FILE" } }), start({ ownLine: { refusal: "unreviewed", modelField: "MODEL_FILE" } }),'
     ' start({ ownLine: { refusal: null, modelField: "MODEL_FILE" } }), start({}),'
     ' start({ ownLine: { refusal: null, modelField: "MODEL_FILE" }, startRefusal: { error: "refused", key: "", params: {}, at: 1 } })]',
     '[[false,"The launch command uses an adapter, and this engine ID has none. Add one on the “Engines” page."],'
     '[false,"The adapter awaits review by another agent. Assemblies on this engine ID will not start until reviewed."],'
     '[true,"Start server"],[true,"Start server"],[true,"Start server"]]',
     '!1202 находка 4: у сборки на айдишнике со своей строкой старт, который контроллер сейчас отклонит (нет переходника, переходник не '
     'проверен), не предлагается: ▶ закрыт и говорит причину словами окна сборки; после отметки «проверено» причины нет — ▶ снова открыт; '
     'negative: сборка без своей строки — как раньше; прошлый отказ старта (startRefusal) ▶ не закрывает — это история, её говорит строка группы'),
    ('library_chip_absent',
     'const a = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf" }))).includes("mbadge-lib");'
     ' const b = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelStore: null }))).includes("mbadge-lib");'
     ' const c = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelStore: { stores: [{ id: "x", name: "NAS" }], roles: [] } }))).includes("mbadge-lib");',
     '[a, b, c]',
     '[false,false,false]',
     'negative: файлы на этом диске (поля нет, null, пустой список) — чипа нет; клиентская ячейка поля не несёт вовсе'),
    ('model_stale_same_and_unknown_and_absent',
     'const a = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelFresh: "same" }))).includes("mbadge-stale-model");'
     ' const b = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", modelFresh: "unknown" }))).includes("mbadge-stale-model");'
     ' const c = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf" }))).includes("mbadge-stale-model");',
     '[a, b, c]',
     '[false,false,false]',
     'negative: сходится — молчим; «не знаем» — молчим (это не расхождение); поля НЕТ (не проверяли) — молчим тоже'),
    ('stale_current_none',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", cellMeta: { sourceState: "current" }, slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     '(h.match(/<span class="mbadge mbadge-stale-src"[^>]*data-t="cell-source-stale">([^<]*)<\\/span>/) || [])[1] ?? null',
     'null',
     'negative: sourceState=current → stale-чипа нет'),
    ('stale_missing_none',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     '(h.match(/<span class="mbadge mbadge-stale-src"[^>]*data-t="cell-source-stale">([^<]*)<\\/span>/) || [])[1] ?? null',
     'null',
     'negative: cellMeta отсутствует → stale-чипа нет'),
    ('stale_cmd_running',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", phase: "running", cellMeta: { sourceState: "stale" }, slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     '(h.match(/<span class="mbadge mbadge-stale-src"[^>]*data-t="cell-source-stale">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"⟦newer⟧ old server"',
     'defect-history: 0036c42: на РАБОТАЮЩЕЙ command-ячейке stale-чип тоже рисуется (statusRow пуст)'),
    ('stale_cmd_warming_hidden_by_status',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", phase: "warming", cellMeta: { sourceState: "stale" }, slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     '(h.match(/<span class="mbadge mbadge-stale-src"[^>]*data-t="cell-source-stale">([^<]*)<\\/span>/) || [])[1] ?? null',
     'null',
     'negative: в фазе warming строка статуса вытесняет ряд чипов — stale-чип не виден'),
    ('stale_llama_model_card_never',
     'const h = norm(m.nodeServerCardHtml(node, mk({ cellMeta: { sourceState: "stale" } })));',
     '(h.match(/<span class="mbadge mbadge-stale-src"[^>]*data-t="cell-source-stale">([^<]*)<\\/span>/) || [])[1] ?? null',
     'null',
     'defect-history: 0036c42: у llama-карточки с s.model stale-чипа нет — modelBlock его не подставляет (только vllm/whisper/moonshine/command блоки)'),
    ('stale_vllm_card',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", cellMeta: { sourceState: "stale" }, slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3-8B" } })));',
     '(h.match(/<span class="mbadge mbadge-stale-src"[^>]*data-t="cell-source-stale">([^<]*)<\\/span>/) || [])[1] ?? null',
     '"⟦newer⟧ old server"',
     'positive: vLLM-карточка (без s.model) несёт stale-чип'),
    ('mtp_spectype_draft_mtp',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ specType: "draft-mtp" })));',
     'h.includes(\'<span class="mbadge mbadge-mtp">⟦mtp⟧ mtp</span>\')',
     'true',
     'defect-history: c69346b/0c4b908: s.specType=draft-mtp → чип ⚡ mtp (токенная ячейка)'),
    ('mtp_spectype_draft_simple_none',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ specType: "draft-simple" })));',
     'h.includes(\'<span class="mbadge mbadge-mtp">⟦mtp⟧ mtp</span>\')',
     'false',
     'negative: specType=draft-simple без specDraft → чипа mtp нет'),
    ('mtp_specdraft_path',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ specDraft: "draft.gguf" })));',
     'h.includes(\'<span class="mbadge mbadge-mtp">⟦mtp⟧ mtp</span>\')',
     'true',
     'positive: файл черновика без типа сборщик грузит по типу самого файла — чип ⚡ mtp'),
    # The chip says what the start does, by the builder's rule (cell-plan.js CellDraft.drafts, 2026-11-07).
    ('mtp_chip_follows_the_start',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} });',
     '(() => { const chip = (o) => norm(m.nodeServerCardHtml(node, mk(o))).includes(\'<span class="mbadge mbadge-mtp">⟦mtp⟧ mtp</span>\');'
     ' const file = "m/mtp-q.gguf";'
     ' return [chip({ specType: "draft-dflash", specDraft: "/home/caravan/llama.cpp/models/m/dflash-x.gguf" }),'
     ' chip({ specType: "none", specDraft: file }), chip({ specType: "ngram-mod", specDraft: file }),'
     ' chip({ specType: "draft-mtp", specDraft: file, slotConfig: { ENABLE_EMBEDDINGS: "1" } })]; })()',
     '[true,false,false,false]',
     'positive: работающая ячейка с черновиком DFlash — чип; negative (дефект 2026-11-07): выключенная спекуляция (none) при '
     'названном файле — чипа нет, раньше любой файл его зажигал; ngram-* черновика не грузит; ячейка эмбеддингов не спекулирует'),
    ('mtp_chip_reads_a_build_on_values_by_its_roles',
     'st.setState({ config: {}, runners: [' + _LLAMA_ROW + '], artifacts: [], models: [], paths: {} });',
     '(() => { const chip = (o) => norm(m.nodeServerCardHtml(node, mk(o))).includes(\'<span class="mbadge mbadge-mtp">⟦mtp⟧ mtp</span>\');'
     ' const of = (stale, embeddings) => ({ specType: "draft-mtp", specDraft: "m/mtp-q.gguf",'
     ' slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf", ENABLE_EMBEDDINGS: stale, roleWords: { "draft-type": "draft-mtp", "embedding-mode": embeddings } } });'
     ' return [chip(of("0", "true")), chip(of("1", "false")), chip(of("1", null))]; })()',
     '[false,true,true]',
     '#651 шаг 5: чип ⚡ mtp сборки на значениях читает роль «эмбеддинги» из её значений: значения включили эмбеддинги — '
     'черновика нет, хотя поле переноса ENABLE_EMBEDDINGS=0; negative: значения выключили или оставили роль пустой — черновик есть, '
     'хотя поле переноса ENABLE_EMBEDDINGS=1'),
    ('mtp_builtin_model_path',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "qwen3.6-27b-mtp/x.gguf" })));',
     'h.includes(\'<span class="mbadge mbadge-mtp">⟦mtp⟧ mtp</span>\')',
     'false',
     'negative (2026-11-07): -mtp в пути модели говорит, что модель умеет, а не что ячейка запускает: без draft-mtp сборщик '
     'головы не просит, и чипа нет (раньше был — по имени)'),
    ('mtp_builtin_suffix_mtpx_none',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "qwen-mtpx.gguf" })));',
     'h.includes(\'<span class="mbadge mbadge-mtp">⟦mtp⟧ mtp</span>\')',
     'false',
     'negative: -mtpx не считается MTP (регекс требует не-алфанумерик после -mtp)'),
    ('mtp_hidden_without_runner_registry_asis',
     'const h = norm(m.nodeServerCardHtml(node, mk({ specType: "draft-mtp" })));',
     'h.includes(\'<span class="mbadge mbadge-mtp">⟦mtp⟧ mtp</span>\')',
     'false',
     'as-is: КАК ЕСТЬ: при пустом state.runners llama-ячейка не токенная → чип mtp скрыт даже при draft-mtp'),
    ('mtp_hidden_non_token_runner',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "translate" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ specType: "draft-mtp", slotConfig: { RUNNER: "translate" } })));',
     'h.includes(\'<span class="mbadge mbadge-mtp">⟦mtp⟧ mtp</span>\')',
     'false',
     'negative: нетокенный раннер translate не получает чип mtp даже с draft-mtp'),
    ('dev_running_gpu0',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", gpuIndexes: [0], gpuMem: { "0": 4096 } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server running","⟦gpu⟧ GPU0"]',
     'positive: работает на GPU0 → чип ⚡ GPU0, класс без cpu-cell'),
    ('dev_running_two_gpus',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", gpuIndexes: [0, 1], gpuMem: { "0": 4096, "1": 2048 } })));',
     '[(h.match(/<span class="mbadge mbadge-gpu"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null, h.match(/<span class="mbadge mbadge-vram" data-t="cell-gpu" data-t-state="held" title="([^"]*)">([^<]*)<\\/span>/).slice(1, 3), h.match(/data-cell-vram="([^"]*)"/)[1]]',
     '["⟦gpu⟧ GPU0 · GPU1",["VRAM held by this assembly&#39;s processes (live) — GPU0: 4.0 GiB · GPU1: 2.0 GiB","GPU 6.0G"],"0:4096,1:2048"]',
     'positive: две GPU: чип «GPU0 · GPU1», значок GPU суммирует «GPU 6.0G» с раскладкой в title (по картам), data-cell-vram перечисляет claim'),
    ('dev_running_nogpu_nopin_cpu',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running" })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server running cpu-cell","⟦cpu⟧ CPU"]',
     'defect-history: f253e32: работает без VRAM и без пина → cpu-cell + чип 🧮 CPU'),
    ('dev_running_pinned_tts_device_cuda',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "llama-server", ENV: "TTS_DEVICE=cuda" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server running",null]',
     'defect-history: f253e32: ENV TTS_DEVICE=cuda — пин на GPU: без VRAM карточка НЕ cpu-cell и device-чипа нет вовсе'),
    ('dev_running_pinned_device_gpu',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "llama-server", ENV: "FOO=1;DEVICE=gpu" } })));',
     'h.match(/<article class="([^"]*)"/)[1]',
     '"node-server running"',
     'positive: DEVICE=gpu после «;» — пин распознан, не cpu-cell'),
    ('dev_running_pinned_cmd_device_cuda',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "llama-server", COMMAND: "python srv.py --device cuda" } })));',
     'h.match(/<article class="([^"]*)"/)[1]',
     '"node-server running"',
     'positive: COMMAND «--device cuda» — пин распознан в команде, не cpu-cell'),
    ('dev_running_pinned_cmd_device_eq_gpu',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "llama-server", COMMAND: "python srv.py --device=gpu" } })));',
     'h.match(/<article class="([^"]*)"/)[1]',
     '"node-server running"',
     'positive: COMMAND «--device=gpu» — форма со знаком равенства тоже пин'),
    ('dev_running_device_cpu_not_pinned',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "llama-server", ENV: "DEVICE=cpu" } })));',
     'h.match(/<article class="([^"]*)"/)[1]',
     '"node-server running cpu-cell"',
     'negative: DEVICE=cpu — не пин на GPU → cpu-cell'),
    ('dev_running_cmd_device_cpu_not_pinned',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "llama-server", COMMAND: "srv --device cpu" } })));',
     'h.match(/<article class="([^"]*)"/)[1]',
     '"node-server running cpu-cell"',
     'negative: «--device cpu» — не пин → cpu-cell'),
    ('dev_running_device_cudart_not_pinned',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "llama-server", ENV: "DEVICE=cudart" } })));',
     'h.match(/<article class="([^"]*)"/)[1]',
     '"node-server running cpu-cell"',
     'negative: DEVICE=cudart — граница слова \\b не совпадает → не пин → cpu-cell'),
    ('dev_running_mydevice_cuda_not_pinned',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "llama-server", ENV: "MYDEVICE=cuda" } })));',
     'h.match(/<article class="([^"]*)"/)[1]',
     '"node-server running cpu-cell"',
     'negative: MYDEVICE=cuda — имя должно стоять в начале или после пробела/;/, → не пин → cpu-cell'),
    ('dev_stopped_ngl0_cpu',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "llama-server", N_GPU_LAYERS: "0" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell cpu-cell","⟦cpu⟧ CPU"]',
     'positive: остановлена, N_GPU_LAYERS="0" (cfgSaysCpu) → cpu-cell + 🧮 CPU'),
    ('dev_stopped_ngl1_gpu',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "llama-server", N_GPU_LAYERS: "1" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell","⟦gpu⟧ GPU"]',
     'boundary: N_GPU_LAYERS="1" — граница: не CPU, llama по умолчанию GPU → чип ⚡ GPU'),
    ('dev_stopped_strata_gpu',
     'st.setState({ config: {}, runners: [{ id: "strata", labelKey: "runnerStrata", icon: "🪨", tokenContext: true, gpuOnly: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "strata", MODEL_FILE: "q-00001-of-00002.gguf" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell","⟦gpu⟧ GPU"]',
     'остановленная ячейка Strata — ⚡ GPU: без видеокарты Strata не работает; до 1.3.512 её команда рисовалась «⚙ auto», '
     'а работающая — «🧮 CPU» при 31 ГБ видеопамяти'),
    ('dev_stopped_cuda_visible_empty_cpu',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "llama-server", ENV: \'CUDA_VISIBLE_DEVICES=""\' } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell cpu-cell","⟦cpu⟧ CPU"]',
     'positive: ENV CUDA_VISIBLE_DEVICES="" — жёсткий CPU → cpu-cell'),
    ('dev_reserved_ngl0_not_cpu',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", phase: "reserved", slotConfig: { RUNNER: "llama-server", N_GPU_LAYERS: "0" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server stopped reserved-cell",null]',
     'negative: reserved с N_GPU_LAYERS=0 — НЕ cpu-cell и без device-чипа (isReserved исключает)'),
    ('dev_stopped_moonshine_cpu',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "moonshine" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell cpu-cell","⟦cpu⟧ CPU"]',
     'defect-history: f553bbb: остановленный moonshine без пина — runnerCpuOnly → cpu-cell + 🧮 CPU'),
    ('dev_stopped_custom_auto',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell","⟦settings⟧ auto"]',
     'positive: остановленная command-ячейка без пина → чип ⚙ auto'),
    ('dev_stopped_custom_pinned_gpu',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py", ENV: "TTS_DEVICE=cuda" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell","⟦gpu⟧ GPU"]',
     'positive: остановленная command-ячейка с TTS_DEVICE=cuda → чип ⚡ GPU (cfgSaysGpu)'),
    ('dev_stopped_translate_gpu',
     'st.setState({ config: {}, runners: [{ id: "llama-server" }, { id: "translate", icon: "🔄" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", slotConfig: { RUNNER: "translate" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell","⟦gpu⟧ GPU"]',
     'defect-history: #416: остановленная ячейка translate — ⚡ GPU: её сервер берёт карту, когда видит её, а строка реестра не говорит ни cpuOnly, ни autoDevice; раньше она была «⚙ auto» из-за того, что id нет в списке на странице'),
    ('dev_stopped_cpu_only_row_any_name',
     'st.setState({ config: {}, runners: [{ id: "x-ear", cpuOnly: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", slotConfig: { RUNNER: "x-ear" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell cpu-cell","⟦cpu⟧ CPU"]',
     'positive: #416: остановленный движок, у которого в строке реестра cpuOnly, — cpu-cell + 🧮 CPU, как бы он ни назывался (страница читает строку, а не id)'),
    ('dev_stopped_gpu_only_row_any_name',
     'st.setState({ config: {}, runners: [{ id: "x-ear", gpuOnly: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", slotConfig: { RUNNER: "x-ear" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell","⟦gpu⟧ GPU"]',
     'positive: #416: остановленный движок с gpuOnly в строке — ⚡ GPU, как бы он ни назывался'),
    ('dev_stopped_auto_device_row_any_name',
     'st.setState({ config: {}, runners: [{ id: "x-ear", autoDevice: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", slotConfig: { RUNNER: "x-ear" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell","⟦settings⟧ auto"]',
     'positive: #416: движок, у которого строка говорит autoDevice (сам выберет при старте), — ⚙ auto, а не карта по умолчанию'),
    ('dev_stopped_moonshine_name_without_word',
     'st.setState({ config: {}, runners: [{ id: "moonshine" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "moonshine" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell","⟦gpu⟧ GPU"]',
     'negative: #416: строка с именем moonshine, но без cpuOnly, — не процессор: одно имя больше ничего не говорит (раньше id moonshine делал ячейку cpu-cell)'),
    ('dev_stopped_runner_not_in_registry_auto',
     'st.setState({ config: {}, runners: [{ id: "llama-server" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "m.gguf", slotConfig: { RUNNER: "x-ear" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server configured-cell","⟦settings⟧ auto"]',
     'negative: #416: раннера нет в реестре страницы — устройство не сказано, и карточка говорит «⚙ auto», а не карту по догадке'),
    ('dev_running_moonshine_with_gpu_asis',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", phase: "running", gpuIndexes: [0], gpuMem: { "0": 512 }, slotConfig: { RUNNER: "moonshine" } })));',
     '[h.match(/<article class="([^"]*)"/)[1], (h.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null]',
     '["node-server running cpu-cell","⟦gpu⟧ GPU0"]',
     'as-is: КАК ЕСТЬ: работающий moonshine с замеренной VRAM — класс cpu-cell (runnerCpuOnly), но чип ⚡ GPU0 (devGpuTxt побеждает в deviceChip) — противоречие'),
    ('mem_stopped_estimate',
     'const h = norm(m.nodeServerCardHtml(node, mk({ modelSizeBytes: 8e9 })));',
     '(h.match(/<span class="mbadge mbadge-vram-est"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null',
     '"GPU ≈7.5G"',
     'positive: остановлена с modelSizeBytes 8e9 → оценка ≈7.5G (GiB, одна цифра)'),
    ('mem_stopped_no_size_none',
     'const h = norm(m.nodeServerCardHtml(node, mk({})));',
     'h.includes("mbadge-vram")',
     'false',
     'negative: без modelSizeBytes и без VRAM — ни vram, ни vram-est бэйджа'),
    ('gpub_slot_card_never',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running", gpuIndexes: [0], gpuMem: { "0": 4096 } })));',
     '(h.match(/<span class="node-gpu-badge[^"]*"[^>]*>[^<]*<\\/span>/g) || []).join("")',
     '""',
     'negative: слот-карточка (isSlot/клиент) GPU-бэйджи заголовка не рисует — только легаси-ветка контроллера'),
    ('fw_slot_card_never',
     'const h = norm(m.nodeServerCardHtml(node, mk({ firewall: { state: "blocked" } })));',
     '(h.match(/<span class="node-fw-badge[^>]*>[^<]*<\\/span>/) || [])[0] ?? null',
     'null',
     'negative: слот-карточка firewall-бэйдж не рисует (он только в заголовке легаси-ветки)'),
    ('hours_of_a_release_before_say_nothing',
     'const h = norm(m.nodeServerCardHtml(node, mk({ schedule: { enabled: true, start: "08:00", stop: "20:00" } }))) + norm(m.nodeServerCardHtml(node, mk({ model: "", phase: "reserved", schedule: { enabled: true, start: "22:00", stop: "06:00" } })));',
     '[h.includes("⟦schedule⟧"), /\\d\\d:\\d\\d/.test(h), h.includes("mbadge-sched")]',
     '[false,false,false]',
     'negative: #766: часы старта и остановки, которые прежняя версия держала у сборки, карточка не показывает — ни значка, ни времени, ни у резервной'),
    ('boot_client_unsupported',
     'const h = norm(m.nodeServerCardHtml(node, mk({ bootEnabled: true })));',
     '(h.match(/<button class="node-action-btn( ok| off| muted)" type="button" (?:data-node-cell-boot="[^"]*" data-node-cell-port="[^"]*" data-node-cell-boot-action="([^"]*)"|disabled) title="([^"]*)">(⟦boot-on⟧|⟦boot-off⟧)<span/) || []).slice(1, 5)',
     '[" muted",null,"Autostart needs scout 2.4 or newer on this machine","⟦boot-off⟧"]',
     'negative: клиентская ячейка: автостарт не поддержан → muted/disabled даже при bootEnabled=true'),
    ('vllm_stats_running_waiting_tps',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", phase: "running", vllmStats: { requestsRunning: 2, requestsWaiting: 3, genTps: 45.678 }, slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3-8B" } })));',
     '(h.match(/<span class="model-chips">(.*?)<\\/span><\\/div>/) || [])[1] ?? null',
     '"<span class=\\"mbadge mbadge-job node-job-chip\\" data-t=\\"cell-job-llm\\">⟦text⟧ LLM</span><span class=\\"mbadge mbadge-cmd node-runner-chip\\">⚡ vLLM</span><span class=\\"mbadge mbadge-cpu\\" title=\\"These assemblies compute on the CPU — no VRAM used, so they never appear next to a GPU.\\">⟦cpu⟧ CPU</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-ram\\" data-t-state=\\"unknown\\" title=\\"Not told: this machine&#39;s scout (before 2.35), its card reading or the engine does not report it. A dash, not a zero — a zero would say the assembly holds none.\\">RAM —</span><span class=\\"mbadge mbadge-mem-zero\\" data-t=\\"cell-gpu\\" data-t-state=\\"none\\" title=\\"VRAM held by this assembly&#39;s processes (live)\\">GPU 0</span><span class=\\"mbadge mbadge-mem-limit\\" data-t=\\"cell-mem-limit\\" data-t-state=\\"unknown\\" title=\\"This assembly&#39;s memory ceiling is not known.\\">⟦limit⟧ <span>—/—</span></span><span class=\\"mbadge mbadge-cmd\\" title=\\"running / queued requests\\">⟦active⟧ 2 ⟦queue⟧3</span><span class=\\"mbadge mbadge-bench\\">45.68 t/s</span><span class=\\"mbadge mbadge-cmd\\">⟦health⟧ /v1/models</span>"',
     'positive: vLLM работает: тот же порядок ряда, дальше свои чипы — ▶ 2 ⏳3, 45.68 t/s, ❤ /v1/models (и 🧮 CPU, т.к. VRAM не замерена); чипа «:22001» нет — порт ячейки не на экране'),
    ('vllm_stats_no_waiting_no_tps',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", phase: "running", vllmStats: { requestsRunning: 0, requestsWaiting: 0, genTps: null }, slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3-8B" } })));',
     '(h.match(/<span class="model-chips">(.*?)<\\/span><\\/div>/) || [])[1] ?? null',
     '"<span class=\\"mbadge mbadge-job node-job-chip\\" data-t=\\"cell-job-llm\\">⟦text⟧ LLM</span><span class=\\"mbadge mbadge-cmd node-runner-chip\\">⚡ vLLM</span><span class=\\"mbadge mbadge-cpu\\" title=\\"These assemblies compute on the CPU — no VRAM used, so they never appear next to a GPU.\\">⟦cpu⟧ CPU</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-ram\\" data-t-state=\\"unknown\\" title=\\"Not told: this machine&#39;s scout (before 2.35), its card reading or the engine does not report it. A dash, not a zero — a zero would say the assembly holds none.\\">RAM —</span><span class=\\"mbadge mbadge-mem-zero\\" data-t=\\"cell-gpu\\" data-t-state=\\"none\\" title=\\"VRAM held by this assembly&#39;s processes (live)\\">GPU 0</span><span class=\\"mbadge mbadge-mem-limit\\" data-t=\\"cell-mem-limit\\" data-t-state=\\"unknown\\" title=\\"This assembly&#39;s memory ceiling is not known.\\">⟦limit⟧ <span>—/—</span></span><span class=\\"mbadge mbadge-cmd\\" title=\\"running / queued requests\\">⟦active⟧ 0</span><span class=\\"mbadge mbadge-cmd\\">⟦health⟧ /v1/models</span>"',
     'negative: requestsWaiting=0 → без ⏳; genTps=null → без t/s-чипа'),
    ('vllm_no_stats_stopped_row',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3-8B", MAX_MODEL_LEN: "32768" } })));',
     '(h.match(/<span class="model-chips">(.*?)<\\/span><\\/div>/) || [])[1] ?? null',
     '"<span class=\\"mbadge mbadge-job node-job-chip\\" data-t=\\"cell-job-llm\\">⟦text⟧ LLM</span><span class=\\"mbadge mbadge-cmd node-runner-chip\\">⚡ vLLM</span><span class=\\"mbadge mbadge-gpu\\" title=\\"Configured to launch on the GPU — the actual device shows once running.\\">⟦gpu⟧ GPU</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-ram\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">RAM —</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-gpu\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">GPU —</span><span class=\\"mbadge mbadge-cmd\\">⟦health⟧ /v1/models</span><span class=\\"mbadge mbadge-ctx\\">⟦context-window⟧ 32.8k</span>"',
     'positive: остановленный vLLM: ⚡ GPU по умолчанию, MAX_MODEL_LEN → 🪟 32.8k, без stats-чипов'),
    ('vllm_name_hf_repo_last',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3-8B" } })));',
     'h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3)',
     '["Qwen/Qwen3-8B","Qwen3-8B"]',
     'positive: VLLM_MODEL как HF repo id → имя = последний сегмент, title = полный путь'),
    ('vllm_name_fmt_folder_awq',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "/models/Foo-7B/author/AWQ/" } })));',
     '[h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3), (h.match(/<span class="mbadge mbadge-quant">([^<]*)<\\/span>/) || [])[1] ?? null]',
     '[["/models/Foo-7B/author/AWQ","Foo-7B"],"⟦quant⟧ AWQ"]',
     'defect-history: 5140fce: путь <Model>/<author>/<FORMAT> из _ST_FMT → имя Model, чип ⟦quant⟧ AWQ; хвостовой / срезан'),
    ('vllm_name_fmt_folder_st_not_stripped',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "/models/Foo-7B/author/ST" } })));',
     '[h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3), h.includes("mbadge-quant")]',
     '[["/models/Foo-7B/author/ST","ST"],false]',
     'defect-history: 5140fce: «ST» не в зеркале форматов — сегмент НЕ срезается, имя = ST, quant-чипа нет'),
    ('table_cell_named_by_its_row',
     'st.setState({ ...st.state, runners: [...st.state.runners, { id: "voice-clone" }, { id: "x-ear", modelField: "X_MODEL" }] });'
     ' const named = (cfg) => { const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: cfg })));'
     ' return h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/)?.slice(1, 3) ?? null; };',
     '[named({ RUNNER: "whisper", WHISPER_MODEL: "small" }), named({ RUNNER: "whisper" }), named({ RUNNER: "moonshine", MOONSHINE_MODEL: "ES" }),'
     ' named({ RUNNER: "translate", TRANSLATE_MODEL: "facebook/nllb-200-3.3B" }), named({ RUNNER: "translate", TRANSLATE_MODEL: "someone/nllb-finetune" }),'
     ' named({ RUNNER: "translate", TRANSLATE_MODEL: "~/my nllb" }), named({ RUNNER: "whisper", WHISPER_MODEL: "huge" }),'
     ' named({ RUNNER: "voice-clone", TTS_ENGINE: "f5" }), named({ RUNNER: "x-ear", X_MODEL: "big" })]',
     json.dumps([["Whisper small", "small"], ["Whisper large-v3", "large-v3"], ["Moonshine es", "es"], ["NLLB facebook/nllb-200-3.3B", "3.3B"],
                 ["NLLB someone/nllb-finetune", "someone/nllb-finetune"], ["NLLB ~/my nllb", "~/my nllb"], ["Whisper huge", "huge"],
                 ["Voice clone f5", "F5-TTS"], None]),
     '#440: остановленная ячейка движка с таблицей моделей названа строкой таблицы, которую называет её поле, — одним правилом для '
     'whisper, Moonshine (в любом регистре), NLLB и клона голоса (раньше NLLB и клон голоса имени не имели вовсе); пустое поле — слово '
     'по умолчанию; подсказка — имя таблицы и слово; negative: слово не из таблицы и каталог оператора — как сказаны; движок без таблицы '
     'блока таблицы не получает'),
    ('table_cell_chips_by_its_row',
     'st.setState({ ...st.state, runners: st.state.runners.map((row) => (row.id === "translate" ? { ...row, health: "/health" } : row)) });'
     ' const chips = (cfg) => norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: cfg })));',
     '[chips({ RUNNER: "translate" }), chips({ RUNNER: "moonshine" })].map((h) => [h.includes(\'data-t="cell-job-translate"\'), h.includes("🔄 nllb"), h.includes("🌙 moonshine"), h.includes("⟦health⟧ /health")])',
     json.dumps([[True, True, False, True], [False, False, True, False]]),
     '#440: блок ячейки движка с таблицей — его работа, его чип и проверка жизни, которую называет строка реестра; negative: строка, '
     'что пути проверки не называет, ❤ не получает — раньше блок Moonshine говорил «/health» сам'),
    ('vllm_name_fmt_folder_too_short',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "author/AWQ" } })));',
     'h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3)',
     '["author/AWQ","AWQ"]',
     'boundary: формат в конце, но сегментов <3 → правило форматной папки не срабатывает, имя = AWQ'),
    ('vllm_artifact_match_endswith',
     'st.setState({ config: {}, runners: [], artifacts: [{ path: "Foo-7B/author/AWQ", name: "Foo Seven", format: "awq-int4" }], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "/models/Foo-7B/author/AWQ" } })));',
     '[h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3), (h.match(/<span class="mbadge mbadge-quant">([^<]*)<\\/span>/) || [])[1] ?? null]',
     '[["/models/Foo-7B/author/AWQ","Foo Seven"],"⟦quant⟧ awq-int4"]',
     'positive: state.artifacts: VLLM_MODEL заканчивается на «/»+path артефакта → имя и format из артефакта побеждают разбор пути'),
    ('vllm_artifact_no_match_substring',
     'st.setState({ config: {}, runners: [], artifacts: [{ path: "Foo-7B/author/AWQ", name: "Foo Seven", format: "awq-int4" }], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "/models/xFoo-7B/author/AWQ" } })));',
     'h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3)',
     '["/models/xFoo-7B/author/AWQ","xFoo-7B"]',
     'negative: артефакт не совпадает (нет границы «/» перед path) → разбор пути даёт xFoo-7B'),
    ('vllm_alias_fallback',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "vllm", ALIAS: "chatty" } })));',
     'h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3)',
     '["chatty · served as chatty","chatty"]',
     'as-is: КАК ЕСТЬ: без VLLM_MODEL имя = ALIAS, а title дублирует «chatty · served as chatty»'),
    ('vllm_bare_fallback',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "vllm" } })));',
     'h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3)',
     '["vLLM","vLLM"]',
     'negative: ни VLLM_MODEL, ни ALIAS → имя и title «vLLM»'),
    ('play_runner_custom_cmd',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     '(h.match(/data-node-cell-runner="([^"]*)"/) || [])[1] ?? null',
     '"custom"',
     'defect-history: 961e953: кнопка ⟦start⟧ остановленной command-ячейки несёт data-node-cell-runner=custom (confirm про команду, не модель)'),
    ('play_runner_llama',
     'const h = norm(m.nodeServerCardHtml(node, mk({})));',
     '(h.match(/data-node-cell-runner="([^"]*)"/) || [])[1] ?? null',
     '"llama-server"',
     'negative: 961e953: llama-ячейка → data-node-cell-runner=llama-server'),
    ('play_runner_default_missing',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { MODEL_FILE: "a.gguf" } })));',
     '(h.match(/data-node-cell-runner="([^"]*)"/) || [])[1] ?? null',
     '"llama-server"',
     'positive: RUNNER отсутствует → кнопка ▶ подставляет llama-server'),
    ('play_runner_running_absent',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "running" })));',
     '(h.match(/data-node-cell-runner="([^"]*)"/) || [])[1] ?? null',
     'null',
     'negative: работающая ячейка: ▶ disabled, атрибута runner нет'),
    ('play_runner_cmdkind_wins_over_runner',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", RUNNER: "seamless", COMMAND: "x" } })));',
     '(h.match(/data-node-cell-runner="([^"]*)"/) || [])[1] ?? null',
     '"custom"',
     'positive: прецедент: CELL_KIND=command побеждает RUNNER в атрибуте кнопки ▶'),
    ('mods_props_win_over_mmproj',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ mmproj: "mm.gguf", modalities: { vision: true, audio: true, video: false } })));',
     '(h.match(/<span class="mbadge mbadge-(?:vision|audio|video|mmproj)">[^<]*<\\/span>/g) || []).join("")',
     '"<span class=\\"mbadge mbadge-vision\\">⟦vision⟧ vision</span><span class=\\"mbadge mbadge-audio\\">⟦audio⟧ audio</span>"',
     'positive: s.modalities из /props побеждает эвристику mmproj: 👁 vision + 🎙 audio, чипа 📷 mmproj нет'),
    ('mods_all_false_no_chips',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ mmproj: "mm.gguf", modalities: { vision: false, audio: false, video: false } })));',
     '(h.match(/<span class="mbadge mbadge-(?:vision|audio|video|mmproj)">[^<]*<\\/span>/g) || []).join("")',
     '""',
     'negative: modalities заданы, но все false → ни модальностей, ни mmproj (объект modalities блокирует fallback)'),
    ('mmproj_heuristic_token_cell',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ mmproj: "mm.gguf" })));',
     '(h.match(/<span class="mbadge mbadge-(?:vision|audio|video|mmproj)">[^<]*<\\/span>/g) || []).join("")',
     '"<span class=\\"mbadge mbadge-mmproj\\">⟦projector⟧ mmproj</span>"',
     'positive: без modalities: s.mmproj у токенной ячейки → чип 📷 mmproj'),
    ('mmproj_non_token_runner_none',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "translate" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ mmproj: "mm.gguf", slotConfig: { RUNNER: "translate" } })));',
     '(h.match(/<span class="mbadge mbadge-(?:vision|audio|video|mmproj)">[^<]*<\\/span>/g) || []).join("")',
     '""',
     'negative: 61022e0: у нетокенного раннера унаследованный mmproj чипа не даёт'),
    ('chips_quant_size_variant_token',
     'st.setState({ config: {}, runners: [{ id: "llama-server", icon: "🦙", tokenContext: true }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "gemma-3-27B-it-Q4_K_M.gguf" })));',
     '(h.match(/<span class="model-chips">(.*?)<\\/span><\\/div>/) || [])[1] ?? null',
     '"<span class=\\"mbadge mbadge-job node-job-chip\\" data-t=\\"cell-job-llm\\">⟦text⟧ LLM</span><span class=\\"mbadge mbadge-cmd node-runner-chip\\">🦙 llama.cpp</span><span class=\\"mbadge mbadge-gpu\\" title=\\"Configured to launch on the GPU — the actual device shows once running.\\">⟦gpu⟧ GPU</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-ram\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">RAM —</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-gpu\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">GPU —</span><span class=\\"mbadge mbadge-quant\\">⟦quant⟧ Q4_K_M</span><span class=\\"mbadge mbadge-size\\">⟦size⟧ 27B</span><span class=\\"mbadge mbadge-it\\">⟦instruct⟧ it</span>"',
     'positive: токенная llama-ячейка: один ряд в ПОСТОЯННОМ порядке — работа, движок, устройство, память, затем факты о файле (🎛 квант, ⚖ размер, 🤖 вариант). Две карточки одного вида читаются одинаково, иначе доску не просмотреть глазами'),
    ('chips_size_only_non_token',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "translate", icon: "🔄" }], artifacts: [], models: [], paths: {} }); const h = norm(m.nodeServerCardHtml(node, mk({ model: "gemma-3-27B-it-Q4_K_M.gguf", slotConfig: { RUNNER: "translate" } })));',
     '(h.match(/<span class="model-chips">(.*?)<\\/span><\\/div>/) || [])[1] ?? null',
     '"<span class=\\"mbadge mbadge-job node-job-chip\\" data-t=\\"cell-job-translate\\">⟦translation⟧ translation</span><span class=\\"mbadge mbadge-cmd node-runner-chip\\">🔄 nllb</span><span class=\\"mbadge mbadge-gpu\\" title=\\"Configured to launch on the GPU — the actual device shows once running.\\">⟦gpu⟧ GPU</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-ram\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">RAM —</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-gpu\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">GPU —</span><span class=\\"mbadge mbadge-size\\">⟦size⟧ 27B</span>"',
     'defect-history: 61022e0: нетокенный translate с тем же именем — только ⚡ GPU и ⚖ 27B; quant/variant скрыты; с #416 устройство — из строки реестра (translate не cpuOnly и не autoDevice), а не «⚙ auto» от того, что id нет в списке'),
    ('chips_lang_from_cellmeta',
     'const h = norm(m.nodeServerCardHtml(node, mk({ cellMeta: { targetLang: "rus_Cyrl" }, slotConfig: { RUNNER: "translate" } })));',
     '(h.match(/<span class="mbadge mbadge-it"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null',
     '"⟦language-target⟧ rus_Cyrl"',
     'positive: cellMeta.targetLang → чип 🌐 rus_Cyrl'),
    ('chips_lang_not_from_cfg',
     'const h = norm(m.nodeServerCardHtml(node, mk({ slotConfig: { RUNNER: "translate", SEAMLESS_TGT_LANG: "rus_Cyrl" } })));',
     'h.includes("⟦public⟧ rus")',
     'false',
     'negative: 61022e0: SEAMLESS_TGT_LANG из конфига языковой чип больше не даёт'),
    ('cmd_health_path_chip',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "exec python srv.py", HEALTH_PATH: "/healthz" } })));',
     '(h.match(/<span class="model-chips">(.*?)<\\/span><\\/div>/) || [])[1] ?? null',
     '"<span class=\\"mbadge mbadge-cmd node-runner-chip\\">🛠️ command</span><span class=\\"mbadge mbadge-dev\\" title=\\"Device resolves at start: GPU if enough free VRAM, else CPU.\\">⟦settings⟧ auto</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-ram\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">RAM —</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-gpu\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">GPU —</span><span class=\\"mbadge mbadge-cmd\\">⟦health⟧ /healthz</span>"',
     'positive: command-ячейка с HEALTH_PATH → чип ❤ /healthz после устройства, в том же общем порядке ряда; чипа порта нет'),
    ('cmd_no_health_path',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "python srv.py" } })));',
     '(h.match(/<span class="model-chips">(.*?)<\\/span><\\/div>/) || [])[1] ?? null',
     '"<span class=\\"mbadge mbadge-cmd node-runner-chip\\">🛠️ command</span><span class=\\"mbadge mbadge-dev\\" title=\\"Device resolves at start: GPU if enough free VRAM, else CPU.\\">⟦settings⟧ auto</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-ram\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">RAM —</span><span class=\\"mbadge mbadge-mem-unknown\\" data-t=\\"cell-gpu\\" data-t-state=\\"idle\\" title=\\"Not running: it holds nothing now, and nothing says how much it will.\\">GPU —</span>"',
     'negative: без HEALTH_PATH — только ⚙ auto; и чипа порта нет'),
    ('cmd_name_strips_exec',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "  exec python srv.py --x" } })));',
     'h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3)',
     '["python srv.py --x","python srv.py --x"]',
     'positive: имя command-ячейки = COMMAND без ведущего exec и пробелов'),
    ('cmd_empty_command_fallback',
     'const h = norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "" } })));',
     'h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)<\\/span>/).slice(1, 3)',
     '["","command assembly"]',
     'negative: пустая COMMAND → имя «command assembly» (i18n commandCellFallback), title пустой'),
    ('ugly_role_undefined',
     'const h = norm(m.nodeServerCardHtml({ id: "h1", name: "Host", ip: "10.0.0.5", gpus: [] }, mk({})));',
     '(h.match(/data-node-role="([^"]*)"/) || [])[1] ?? null',
     '"undefined"',
     'as-is: КАК ЕСТЬ: узел без role → data-node-role="undefined" (escapeHtml(undefined) печатает строку undefined)'),
    ('ugly_role_present',
     'const h = norm(m.nodeServerCardHtml(node, mk({})));',
     '(h.match(/data-node-role="([^"]*)"/) || [])[1] ?? null',
     '"host"',
     'positive: role задан → data-node-role=host'),
    ('ugly_error_title_undefined',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "error" })));',
     '(h.match(/<div class="topology-remote-unreachable llama-err-block" title="([^"]*)">/) || [])[1] ?? null',
     '"undefined"',
     'as-is: КАК ЕСТЬ: phase=error без s.lastError → блок ошибки с title="undefined"'),
    ('ugly_error_title_present',
     'const h = norm(m.nodeServerCardHtml(node, mk({ phase: "error", lastError: "boom <x>" })));',
     '(h.match(/<div class="topology-remote-unreachable llama-err-block" title="([^"]*)">/) || [])[1] ?? null',
     '"boom &lt;x&gt;"',
     'positive: phase=error с lastError → title экранирован'),
    # ── helpers ──
    ('up_zero',
     '',
     'm.formatUptime(0)',
     '"0s"',
     'boundary: formatUptime(0) → "0s"'),
    ('up_59',
     '',
     'm.formatUptime(59)',
     '"59s"',
     'boundary: formatUptime(59) — последняя секунда до минуты → "59s"'),
    ('up_60',
     '',
     'm.formatUptime(60)',
     '"1m"',
     'boundary: formatUptime(60) — порог минуты → "1m"'),
    ('up_3599',
     '',
     'm.formatUptime(3599)',
     '"59m"',
     'boundary: formatUptime(3599) — последняя секунда до часа → "59m"'),
    ('up_3600',
     '',
     'm.formatUptime(3600)',
     '"1h"',
     'boundary: formatUptime(3600) — ровно час, минуты не печатаются → "1h"'),
    ('up_3660',
     '',
     'm.formatUptime(3660)',
     '"1h 1m"',
     'positive: formatUptime(3660) → "1h 1m" (часы и минуты через пробел)'),
    ('up_7200',
     '',
     'm.formatUptime(7200)',
     '"2h"',
     'negative: formatUptime(7200) — при 0 минут хвост " 0m" НЕ печатается → "2h"'),
    ('up_undefined',
     '',
     'm.formatUptime(undefined)',
     '"0s"',
     'positive: formatUptime(undefined) → "0s" (sec||0)'),
    ('up_negative',
     '',
     'm.formatUptime(-5)',
     '"-5s"',
     'as-is: formatUptime(-5) → "-5s" — отрицательный аптайм печатается как есть, без клампа'),
    ('up_string90',
     '',
     'm.formatUptime("90")',
     '"1m"',
     'positive: formatUptime("90") — строка приводится Math.floor → "1m"'),
    ('up_fraction',
     '',
     'm.formatUptime(59.9)',
     '"59s"',
     'boundary: formatUptime(59.9) — дробь округляется вниз, минута не наступает → "59s"'),
    ('up_nan',
     '',
     'm.formatUptime(NaN)',
     '"0s"',
     'positive: formatUptime(NaN) → "0s" (NaN||0)'),
    ('up_bad_string',
     '',
     'm.formatUptime("abc")',
     '"NaNh"',
     'as-is: formatUptime("abc") → "NaNh" — нечисловая строка проходит ||0 (truthy) и течёт в ветку часов'),
    ('pv_null',
     '',
     'm.parseLlamaBuildVersion(null)',
     'null',
     'negative: parseLlamaBuildVersion(null) → null'),
    ('pv_empty',
     '',
     'm.parseLlamaBuildVersion("")',
     'null',
     'negative: parseLlamaBuildVersion("") → null'),
    ('pv_nomatch',
     '',
     'm.parseLlamaBuildVersion("llama-server b9947")',
     'null',
     'negative: parseLlamaBuildVersion без «version: N (hex)» → null'),
    ('pv_ok',
     '',
     'm.parseLlamaBuildVersion("version: 9947 (abc123)")',
     '{"build":9947,"commit":"abc123","release":""}',
     'positive: parseLlamaBuildVersion("version: 9947 (abc123)") → build 9947, commit abc123'),
    ('pv_case',
     '',
     'm.parseLlamaBuildVersion("Version: 1 (ABC)")',
     '{"build":1,"commit":"ABC","release":""}',
     'positive: parseLlamaBuildVersion регистронезависим (флаг i): «Version:», коммит ABC сохраняет регистр'),
    ('pv_extra',
     '',
     'm.parseLlamaBuildVersion("llama-server version: 362 (3ac3c20) built with gcc")',
     '{"build":362,"commit":"3ac3c20","release":""}',
     'positive: parseLlamaBuildVersion находит паттерн внутри строки с текстом по краям'),
    ('pv_nonhex',
     '',
     'm.parseLlamaBuildVersion("version: 362 (xyz)")',
     'null',
     'negative: parseLlamaBuildVersion: не-hex коммит (xyz) → null'),
    ('pv_nospace',
     '',
     'm.parseLlamaBuildVersion("version:362(3ac3c20)")',
     '{"build":362,"commit":"3ac3c20","release":""}',
     'positive: parseLlamaBuildVersion: пробелы вокруг числа необязательны (\\s*)'),
    ('pv_new_line',
     '',
     'm.parseLlamaBuildVersion("version: 0.8.0-dev (build 2744, commit 8642541b2)")',
     '{"build":2744,"commit":"8642541b2","release":"0.8.0-dev"}',
     'positive: the newer line of llama.cpp 0.8.0-dev on — «version: 0.8.0-dev (build 2744, commit …)» — reads its build, commit and release word (issue #306: the chip and its ⟦newer⟧ had vanished)'),
    ('pv_new_line_multiline',
     '',
     'm.parseLlamaBuildVersion("ggml_cuda_init: found 2 CUDA devices\\nversion: 0.8.0-dev (build 2744, commit 8642541b2)\\nbuilt with GNU 13.3.0 for Linux x86_64")',
     '{"build":2744,"commit":"8642541b2","release":"0.8.0-dev"}',
     'positive: the newer line inside the real multi-line --version output is read'),
    ('pv_number_input',
     '',
     'm.parseLlamaBuildVersion(12345)',
     'null',
     'negative: parseLlamaBuildVersion(12345) — число приводится String(), паттерна нет → null'),
    ('fw_all',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "all" }))',
     '"<span class=\\"node-fw-badge fw-all\\" title=\\"Port open to all (Anywhere)\\">⟦public⟧</span>"',
     'positive: firewallBadge state=all → 🌐 с подсказкой «Port open to all (Anywhere)»'),
    ('fw_open',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "open" }))',
     '"<span class=\\"node-fw-badge fw-open\\" title=\\"ufw inactive — port open to all\\">⟦unlocked⟧</span>"',
     'positive: firewallBadge state=open → ⟦unlocked⟧ «ufw inactive — port open to all»'),
    ('fw_restricted',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "restricted", allowedFrom: ["10.0.0.0/24", "172.16.0.7"] }))',
     '"<span class=\\"node-fw-badge fw-restricted\\" title=\\"Restricted: 10.0.0.0/24, 172.16.0.7 + localhost\\">⟦locked⟧</span>"',
     'positive: firewallBadge restricted: allowedFrom через «, » плюс « + localhost»'),
    ('fw_restricted_empty',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "restricted" }))',
     '"<span class=\\"node-fw-badge fw-restricted\\" title=\\"Restricted:  + localhost\\">⟦locked⟧</span>"',
     'as-is: firewallBadge restricted без allowedFrom → «Restricted:  + localhost» с двойным пробелом (пустой список не обрабатывается)'),
    ('fw_blocked',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "blocked" }))',
     '"<span class=\\"node-fw-badge fw-blocked\\" title=\\"Blocked — no firewall rule allows this port\\">⟦blocked⟧</span>"',
     'positive: firewallBadge state=blocked → ⟦blocked⟧'),
    ('fw_unknown',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "unknown" }))',
     '""',
     'negative: firewallBadge state=unknown → пустая строка'),
    ('fw_missing',
     '',
     'IconSnapshot.text(m.firewallBadge(undefined))',
     '""',
     'negative: firewallBadge(undefined) → пустая строка'),
    ('fw_nostate',
     '',
     'IconSnapshot.text(m.firewallBadge({ allowedFrom: ["1.2.3.4"] }))',
     '""',
     'negative: firewallBadge без state → пустая строка даже при allowedFrom'),
    ('fw_unlisted',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "weird" }))',
     '""',
     'negative: firewallBadge с неизвестным state → пустая строка (icon пуст)'),
    ('fw_malicious',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "restricted", allowedFrom: [\'<img src=x onerror="alert(1)">\'] }))',
     '"<span class=\\"node-fw-badge fw-restricted\\" title=\\"Restricted: &lt;img src=x onerror=&quot;alert(1)&quot;&gt; + localhost\\">⟦locked⟧</span>"',
     'positive: firewallBadge экранирует вредоносный allowedFrom в title'),
    ('fw_all_ignores_from',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "all", allowedFrom: ["1.2.3.4"] }))',
     '"<span class=\\"node-fw-badge fw-all\\" title=\\"Port open to all (Anywhere)\\">⟦public⟧</span>"',
     'negative: firewallBadge state=all игнорирует allowedFrom (список только у restricted)'),
    ('err_empty',
     '',
     'm.classifyLlamaError("")',
     '{"friendly":"Reason not in the log","hint":"The assembly died without writing an error line. Open the assembly log on the host for the full tail.","raw":""}',
     'positive: classifyLlamaError("") → unknown с подсказкой, raw пуст'),
    ('err_undefined',
     '',
     'm.classifyLlamaError(undefined)',
     '{"friendly":"Reason not in the log","hint":"The assembly died without writing an error line. Open the assembly log on the host for the full tail.","raw":""}',
     'positive: classifyLlamaError(undefined) → unknown с подсказкой, raw "" (не undefined)'),
    # Issue #772: what a process wrote is an administrator's to read. A viewer's page has a mark in its place, says who sees it, and guesses nothing from it.
    ('err_hidden_from_a_viewer',
     'const H = "‹hidden›";',
     '[m.classifyLlamaError(H), m.classifyLlamaError(H, H), m.classifyLlamaError("", H), m.classifyLlamaError("hidden").friendly]',
     '[{"friendly":"Only an administrator sees this","hint":"","raw":"","hidden":true},{"friendly":"Only an administrator sees this","hint":"","raw":"","hidden":true},'
     '{"friendly":"Only an administrator sees this","hint":"","raw":"","hidden":true},"Model loading failed"]',
     '#772: слова сбоя закрыты от зрителя — страница говорит, кто их видит, и причины не выдумывает; negative: обычное слово «hidden» в журнале — слово журнала'),
    ('a_failure_hidden_from_a_viewer_is_said_once_wherever_it_stands',
     'const H = "‹hidden›", crash = { count: 2, at: "12:00", reason: H, tail: H };'
     ' const words = (html) => [html.split("Only an administrator sees this").length - 1, /hidden›|Model loading failed|Reason not in the log/.test(html)];'
     ' const card = (over) => m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { CELL_KIND: "command", COMMAND: "python ‹hidden›" }, ...over }));'
     ' const block = (html) => (html.match(/<div class="topology-remote-unreachable llama-err-block"[\\s\\S]*?<\\/span>\\s*<\\/div>/) || [""])[0];'
     ' const title = (html) => (html.match(/<span class="mbadge mbadge-crashed" title="([^"]*)"/) || [])[1] ?? null;'
     ' const fell = card({ phase: "error", lastError: H, crash }), raised = card({ phase: "warming", crash: { ...crash, retryTry: 3 }, status: { phase: "warming", lastError: { detail: H, tail: H } } });'
     ' const broken = card({ phase: "broken", status: { phase: "broken", error: H } });',
     '[words(block(fell)), title(fell)?.split("\\n\\n"), (raised.match(/<span class="msl-prev-err" title="([^"]*)"/) || [])[1] ?? null, words(raised)[1],'
     ' (broken.match(/data-t="cell-broken-error"[^>]*>([^<]*)</) || [])[1] ?? null, words(broken)[1],'
     ' CW(drawDetails(node, mk({ model: "", phase: "error", lastError: H, crash }))).log.details]',
     json.dumps([[2, False], ["This assembly crashed 2 times since it was last started by hand. Last one at 12:00: hidden\u2063", "Only an administrator sees this"],
                 "Previous attempt failed: Only an administrator sees this", False, "failed: Only an administrator sees this", False,
                 ["Only an administrator sees this", "last at 12:00: hidden\u2063"]], ensure_ascii=False),
     '#772: упавшая, поднимаемая и сломанная сборка у зрителя — в блоке ошибки, в его подсказке, у чипа падений, у прежней попытки и в журнале шага — говорят, кто видит слова сбоя. '
     'negative: самой пометки на странице нет, и причина не выдумана'),
    ('err_scout_exit_words',
     '',
     '["died of SIGSEGV", "exited (code 1)", "exited (code -999)", "ended with an unknown exit code (adopted after a scout restart)"].map((w) => [m.classifyLlamaError(w).friendly, m.classifyLlamaError(w).raw])',
     '[["Reason not in the log","died of SIGSEGV"],["Reason not in the log","exited (code 1)"],["Reason not in the log","exited (code -999)"],["Reason not in the log","ended with an unknown exit code (adopted after a scout restart)"]]',
     'defect-history (живая проверка 2026-09-24): скаут говорит, как кончился процесс, когда лог молчит (Watchdog.how) — это «причины нет в логе», а не «Model loading failed» про ячейку, отработавшую часы; сами слова остаются строкой raw'),
    ('err_scout_exit_words_only_at_the_start',
     '',
     '[m.classifyLlamaError("llama_model_load: error loading model; then died of SIGSEGV").friendly, m.classifyLlamaError("cudaMalloc failed: out of memory").friendly]',
     '["Model loading failed","Not enough VRAM"]',
     'negative: строка лога, где эти слова внутри, — классифицируется как прежде; причины из лога по-прежнему сильнее'),
    ('err_cause_in_the_crash_lines',
     '',
     '[m.classifyLlamaError("E srv  llama_server: exiting due to model loading error", "0.00.391.781 E llama_init_from_model: quantized V cache requires flash_attn to be enabled\\n0.01.678.400 E srv  llama_server: exiting due to model loading error"), m.classifyLlamaError("", "E llama_init_from_model: QUANTIZED V CACHE REQUIRES FLASH_ATTN to be enabled"), m.classifyLlamaError("died of SIGSEGV", "quantized V cache requires flash_attn to be enabled").friendly]',
     '[{"friendly":"Quantized V cache needs flash attention","hint":"Flash attention is off, but the V cache is quantized: llama.cpp does not start with that pair. Turn flash attention on in the assembly\'s settings, or set the V cache type to f16.","raw":"E srv  llama_server: exiting due to model loading error"},'
     '{"friendly":"Quantized V cache needs flash attention","hint":"Flash attention is off, but the V cache is quantized: llama.cpp does not start with that pair. Turn flash attention on in the assembly\'s settings, or set the V cache type to f16.","raw":""},"Quantized V cache needs flash attention"]',
     '2026-10-14: ячейка Qwen3-Omni упала 4 раза с «quantized V cache requires flash_attn…»; карточка показывала последнюю строку лога («exiting due to model loading error»). Причина названа по последним строкам лога прогона, в любом регистре, и сильнее и пустого reason, и «died of SIGSEGV»'),
    ('err_cause_not_in_the_crash_lines',
     '',
     '[m.classifyLlamaError("E srv  llama_server: exiting due to model loading error", "E llama_init_from_model: something else entirely").friendly, m.classifyLlamaError("E srv  llama_server: exiting due to model loading error", "").friendly, m.classifyLlamaError("E srv  llama_server: exiting due to model loading error").friendly, m.classifyLlamaError("cudaMalloc failed: out of memory", "").friendly]',
     '["Model loading failed","Model loading failed","Model loading failed","Not enough VRAM"]',
     'negative: чужие последние строки, пустые и отсутствующие — всё как прежде (общий отказ); прежний разбор по строке reason не тронут'),
    ('err_split_buffers_in_the_crash_lines',
     '',
     '[m.classifyLlamaError("0.00.752.674 E srv  llama_server: exiting due to model loading error", "0.00.592.165 E llama_model_load: error loading model: device CUDA0 does not support split buffers\\n0.00.592.183 E llama_model_load_from_file_impl: failed to load model\\n0.00.752.299 E cmn  common_init_: failed to load model\\n0.00.752.674 E srv  llama_server: exiting due to model loading error"), m.classifyLlamaError("device CUDA0 does not support split buffers").friendly, m.classifyLlamaError("E llama_model_load: error loading model: DEVICE CUDA1 DOES NOT SUPPORT SPLIT BUFFERS").friendly]',
     '[{"friendly":"This llama.cpp cannot split a model by rows","hint":"The \\"Tensor\\" split (--split-mode row) does not start on this machine: its CUDA build has no split buffers. Under \\"Split across cards\\" pick \\"Pipeline\\" (starts everywhere) or \\"Tensor + KV\\" (experimental, faster on two cards), then start again.","raw":"0.00.752.674 E srv  llama_server: exiting due to model loading error"},"This llama.cpp cannot split a model by rows","This llama.cpp cannot split a model by rows"]',
     'defect-history (2026-10-17, :22027): «Tensor» (--split-mode row) было умолчанием формы для двух карт, а llama.cpp b1141 на машине с 3090 и 5090 отвечал «device CUDA0 does not support split buffers» '
     'и умирал на «exiting due to model loading error»; карточка называла только последнее. Причина — в строках упавшего запуска (и в самой причине), регистр не важен; подсказка называет плитки как на экране: «Pipeline» и «Tensor + KV»'),
    ('err_split_buffers_only_that_phrase',
     '',
     '[m.classifyLlamaError("E srv  llama_server: exiting due to model loading error", "E llama_model_load: error loading model: device CUDA0 does not support flash attention").friendly, m.classifyLlamaError("E srv  llama_server: exiting due to model loading error", "E split buffers are fine").friendly, m.classifyLlamaError("E srv  llama_server: exiting due to model loading error", "").friendly]',
     '["Model loading failed","Model loading failed","Model loading failed"]',
     'negative: другой отказ устройства, фраза без «does not support» и пустой хвост — общий «Model loading failed», как прежде'),
    ('err_corrupt_a',
     '',
     'm.classifyLlamaError("tensor data is not within the file bounds")',
     '{"friendly":"Model file corrupted or incomplete","hint":"Re-download the model — the .gguf file was truncated or damaged during transfer.","raw":"tensor data is not within the file bounds"}',
     'positive: classifyLlamaError «not within the file bounds» → corrupted'),
    ('err_corrupt_b',
     '',
     'm.classifyLlamaError("file is CORRUPTED or INCOMPLETE")',
     '{"friendly":"Model file corrupted or incomplete","hint":"Re-download the model — the .gguf file was truncated or damaged during transfer.","raw":"file is CORRUPTED or INCOMPLETE"}',
     'positive: classifyLlamaError «CORRUPTED or INCOMPLETE» в верхнем регистре → corrupted (регистронезависимо)'),
    ('err_corrupt_c',
     '',
     'm.classifyLlamaError("unexpected end of file")',
     '{"friendly":"Model file corrupted or incomplete","hint":"Re-download the model — the .gguf file was truncated or damaged during transfer.","raw":"unexpected end of file"}',
     'positive: classifyLlamaError «unexpected end of file» → corrupted'),
    ('err_oom_a',
     '',
     'm.classifyLlamaError("CUDA error: out of memory")',
     '{"friendly":"Not enough VRAM","hint":"Try a lower quantization, reduce CTX_SIZE, or enable CPU offload.","raw":"CUDA error: out of memory"}',
     'positive: classifyLlamaError «out of memory» → OOM с подсказкой'),
    ('err_oom_b',
     '',
     'm.classifyLlamaError("cudaErrorMemoryAllocation")',
     '{"friendly":"Model loading failed","hint":"","raw":"cudaErrorMemoryAllocation"}',
     'as-is: classifyLlamaError «cudaErrorMemoryAllocation» → GENERIC, а не OOM: в исходнике опечатка «cudaerrOromemoryallocation» (лишняя o), фраза никогда не совпадёт'),
    ('err_oom_c',
     '',
     'm.classifyLlamaError("ggml_backend_cuda_buffer_type_alloc_buffer: failed to allocate 100 MiB")',
     '{"friendly":"Not enough VRAM","hint":"Try a lower quantization, reduce CTX_SIZE, or enable CPU offload.","raw":"ggml_backend_cuda_buffer_type_alloc_buffer: failed to allocate 100 MiB"}',
     'positive: classifyLlamaError «failed to allocate» → OOM'),
    ('err_oom_d',
     '',
     'm.classifyLlamaError("Not Enough Memory")',
     '{"friendly":"Not enough VRAM","hint":"Try a lower quantization, reduce CTX_SIZE, or enable CPU offload.","raw":"Not Enough Memory"}',
     'positive: classifyLlamaError «Not Enough Memory» (смешанный регистр) → OOM'),
    ('err_mmproj_a',
     '',
     'm.classifyLlamaError("mismatch between text model and mmproj")',
     '{"friendly":"Wrong mmproj for this model","hint":"The vision projector embedding size does not match the model. Select the correct mmproj.","raw":"mismatch between text model and mmproj"}',
     'positive: classifyLlamaError «mismatch between text model» → mmproj с подсказкой'),
    ('err_mmproj_b',
     '',
     'm.classifyLlamaError("Wrong mmproj file")',
     '{"friendly":"Wrong mmproj for this model","hint":"The vision projector embedding size does not match the model. Select the correct mmproj.","raw":"Wrong mmproj file"}',
     'positive: classifyLlamaError «Wrong mmproj» → mmproj'),
    ('err_mmproj_c',
     '',
     'm.classifyLlamaError("mtmd_init_from_file: failed")',
     '''{"friendly":"The vision projector could not be loaded","hint":"The file chosen as mmproj is damaged, is not a vision projector, or belongs to another model. Choose the mmproj of this model's own repository, or clear the field to run text-only.","raw":"mtmd_init_from_file: failed"}''',
     'positive: classifyLlamaError «mtmd_init_from_file» → проектор не загрузился (не «размер эмбеддинга не тот»: это другая поломка, 2026-10-17)'),
    ('err_clip_failed_to_load',
     '',
     '[m.classifyLlamaError("0.01.050.051 E mtmd_init_from_file: error: Failed to load CLIP model from /m/x-projector-F16.gguf").friendly, m.classifyLlamaError("Failed to load CLIP model").friendly]',
     '["The vision projector could not be loaded","The vision projector could not be loaded"]',
     'positive: «Failed to load CLIP model» — проектор не загрузился, с именем файла и без'),
    ('err_mmproj_mismatch_stays_embedding_size',
     '',
     '[m.classifyLlamaError("mismatch between text model and mmproj").friendly, m.classifyLlamaError("wrong mmproj").friendly]',
     '["Wrong mmproj for this model","Wrong mmproj for this model"]',
     'negative: «mismatch between text model» и «wrong mmproj» — по-прежнему «не тот mmproj» с подсказкой про размер эмбеддинга'),
    ('err_mtp_without_layers',
     '',
     '[m.classifyLlamaError("0.02.308.140 E srv  llama_server: exiting due to model loading error", "0.02.308.145 W llama_init_from_model: context type MTP requested but model doesn\'t contain MTP layers\\n0.02.308.149 E srv    load_model: failed to create MTP context").friendly,'
     ' m.classifyLlamaError("context type MTP requested but model doesn\'t contain MTP layers").friendly, m.classifyLlamaError("failed to create MTP context").hint,'
     ' m.classifyLlamaError("exiting due to model loading error", "").friendly, m.classifyLlamaError("exiting due to model loading error", "0.01 I main: loading model").friendly]',
     '["This model has no MTP layers","This model has no MTP layers","Speculative decoding (MTP) is on, but the model has no MTP layers and no draft file is chosen. Turn it off, or choose the model\'s mtp-*.gguf as the draft file.","Model loading failed","Model loading failed"]',
     'positive: MTP у модели без слоёв MTP — причина стоит в последних строках лога (строка, на которой упало, говорит лишь «exiting due to model loading error»), и в самой причине; '
     'negative: без этих слов в хвосте — прежнее общее «Model loading failed», а не догадка про MTP'),
    ('err_notfound_a',
     '',
     'm.classifyLlamaError("No such file or directory")',
     '''{"friendly": "Model file not found", "hint": "The file the assembly names is not where it says: check the model's path in the assembly's settings, or download the file to that place.", "raw": "No such file or directory"}''',
     'positive: classifyLlamaError «No such file» → не найден, и подсказка есть: путь и что с ним делать (совет перекачать остался там, где '
     'он правдив — у обрезанного файла, пин err_corrupt_a)'),
    ('err_notfound_b',
     '',
     'm.classifyLlamaError("failed to open /x/y.gguf")',
     '''{"friendly": "Model file not found", "hint": "The file the assembly names is not where it says: check the model's path in the assembly's settings, or download the file to that place.", "raw": "failed to open /x/y.gguf"}''',
     'positive: classifyLlamaError «failed to open» → не найден'),
    # Issue #772 (Н390): the path of the chat template goes to the machine now, and a file that is not there was called the model's.
    ('err_template',
     'const T = "/srv/my templates/gar\'den.jinja", FORK = `error: failed to open file \'${T}\'`, NOW = `error while handling argument "--chat-template-file": ${FORK}`;'
     ' const reason = (said, path) => m.classifyLlamaError(said, "", { CHAT_TEMPLATE_FILE: path }), words = (...asked) => reason(...asked).friendly;',
     '[reason(NOW, T), words(FORK, ` ${T} `), words(NOW, "/srv/other.jinja"), words(FORK, "/srv/other.jinja"), m.classifyLlamaError(FORK).friendly, words("failed to open /x/y.gguf", T)]',
     json.dumps([{"friendly": en("llamaErrTemplate", path="/srv/my templates/gar'den.jinja"), "hint": "",
                  "raw": "error while handling argument \"--chat-template-file\": error: failed to open file '/srv/my templates/gar'den.jinja'"}]
                + [en("llamaErrTemplate", path="/srv/my templates/gar'den.jinja")] * 2 + [en("llamaErrNotFound")] * 3),
     'issue #772: строка журнала называет файл шаблона чата из настроек сборки — причина называет этот файл, а не файл модели. llama.cpp сама пишет, чей это аргумент: '
     'причина остаётся верной и после того, как путь в настройках сменили. negative: другой файл и пропавшая модель — прежние слова'),
    ('err_notfound_c',
     '',
     '[m.classifyLlamaError("Failed To Load Model").friendly, m.classifyLlamaError("0.00.592.183 E llama_model_load_from_file_impl: failed to load model").friendly]',
     '["Model loading failed", "Model loading failed"]',
     'negative (issue #161; до 2026-11-18 этот пин ждал обратного): «failed to load model» — строка, которой llama.cpp заканчивает ЛЮБОЙ непрогруженный прогон, и звать её «файл не найден — перекачайте» значило отправить перекачивать целый файл. О файле говорят «No such file» и «failed to open»; о прочем — общее «Model loading failed»'),
    ('err_arch_from_the_reason_line',
     '',
     '''m.classifyLlamaError("0.02.308.140 E llama_model_load: error loading model: error loading model architecture: unknown model architecture: 'qwen4exp-mtp'")''',
     '''{"friendly": "The engine does not know this model's architecture", "hint": "Nothing is wrong with the file — re-downloading it changes nothing: this build of llama.cpp cannot load that architecture. Update llama.cpp on this machine, or do not start the file with it. When a draft file (mtp-*.gguf) fails this way, its MTP head is newer than the engine: drop the draft, or update llama.cpp.", "raw": "0.02.308.140 E llama_model_load: error loading model: error loading model architecture: unknown model architecture: 'qwen4exp-mtp'"}''',
     'positive (issue #161, журнал сборки Qwen3.8-Flash-Next GGUF · IQ3_S — «unknown model architecture: qwen4exp-mtp» при загрузке черновика MTP): неизвестная архитектура головы и названа; файл цел, и слов про перекачку в этих нет'),
    ('err_arch_from_the_crash_lines',
     '',
     '''[m.classifyLlamaError("0.02.308.140 E srv  llama_server: exiting due to model loading error", "0.02.308.140 E llama_model_load: error loading model: error loading model architecture: unknown model architecture: 'qwen4exp-mtp'").friendly, m.classifyLlamaError("unknown MODEL architecture: qwen4exp-mtp").friendly]''',
     '''["The engine does not know this model's architecture", "The engine does not know this model's architecture"]''',
     'positive: причина стоит на строку выше той, на которой процесс умер (последние строки прогона приносит скаут 2.6+), и в самой причине; регистр не важен'),
    ('err_arch_beats_the_file_guess',
     '',
     '''m.classifyLlamaError("failed to open /x/mtp-q2_0.gguf", "0.02.308.140 E llama_model_load: error loading model: error loading model architecture: unknown model architecture: 'qwen4exp-mtp'").friendly''',
     '''"The engine does not know this model's architecture"''',
     'positive: названная причина сильнее догадки о файле, к которой привела бы строка «failed to open»'),
    ('err_arch_unknown_tokenizer_is_not_named',
     '',
     'm.classifyLlamaError("llama_model_load: error loading model: error loading model vocabulary: unknown tokenizer: plamo3").friendly',
     '"Model loading failed"',
     'negative: «unknown tokenizer» и «unknown pre-tokenizer type» — двоюродные той же семьи (таблица LoadErrors контроллера их называет), но страница про них молчит и говорит общее «Model loading failed»: догадка там, где «не знаю», — тот же дефект, что #161'),
    ('err_exec_and_port',
     '',
     '[m.classifyLlamaError("Failed to locate executable /x/run.sh"), m.classifyLlamaError("exited", "0.00.001 E main: error: failed to bind to 127.0.0.1:8080: address already in use")]',
     '''[{"friendly": "The start command could not be run", "hint": "The machine could not begin the program: its path is wrong, the file is not executable, or the file is not there. Check the assembly's command and the file on that machine.", "raw": "Failed to locate executable /x/run.sh"}, {"friendly": "The port is already in use", "hint": "Another process answers on this port. Find it on the machine, or give the assembly another port.", "raw": "exited"}]''',
     'positive: старт, который машина не смогла начать, и порт, который занят, — названы по своим строкам (в reason и в хвосте прогона); раньше блок ошибки карточки говорил за них общее «Model loading failed», а чип ⚠ — ведро «model» с советом перекачать модель'),
    ('err_exec_not_from_permission_denied',
     '',
     '[m.classifyLlamaError("Permission denied: /home/x/.cache/vllm").friendly, m.classifyLlamaError("failed to bind socket").friendly]',
     '["Model loading failed", "The port is already in use"]',
     'negative: «permission denied» страница в руки не берёт (ведро exec контроллера брало): эти слова приходят и от каталога, и от файла, и угадать по ним «команду не выполнить» — значит повторить дефект #161; «failed to bind» без «address already in use» — это порт'),
    ('err_port_the_engine_says_it_himself',
     '',
     'm.classifyLlamaError("0.00.001 E srv  llama_server: couldn\'t bind HTTP server socket, hostname: 127.0.0.1, port: 8080")',
     json.dumps({"friendly": en("llamaErrPort"), "hint": en("llamaErrPortHint"),
                 "raw": "0.00.001 E srv  llama_server: couldn't bind HTTP server socket, hostname: 127.0.0.1, port: 8080"},
                ensure_ascii=False),
     'positive (issue #587): llama.cpp говорит о занятом порте своими словами — «couldn\'t bind HTTP server socket, hostname: …, '
     'port: …» (b12774, tools/server/server-http.cpp:640; сборку b12774 закрепляет пакет engines/llama-server). В этой строке нет '
     'ни «address already in use», ни «failed to bind», и держит её один только «couldn\'t bind»: снять это слово из выражения '
     'доски — пин красный, порт снова не назван'),
    ('err_generic',
     '',
     'm.classifyLlamaError("segfault at 0x0")',
     '{"friendly":"Model loading failed","hint":"","raw":"segfault at 0x0"}',
     'negative: classifyLlamaError неизвестная фраза → generic «Model loading failed», hint пуст'),
    ('err_prec_corrupt_over_oom',
     '',
     'm.classifyLlamaError("out of memory; unexpected end of file")',
     '{"friendly":"Model file corrupted or incomplete","hint":"Re-download the model — the .gguf file was truncated or damaged during transfer.","raw":"out of memory; unexpected end of file"}',
     'positive: classifyLlamaError приоритет: corrupted побеждает OOM при совпадении обеих фраз'),
    ('err_prec_oom_over_mmproj',
     '',
     'm.classifyLlamaError("wrong mmproj: out of memory")',
     '{"friendly":"Not enough VRAM","hint":"Try a lower quantization, reduce CTX_SIZE, or enable CPU offload.","raw":"wrong mmproj: out of memory"}',
     'positive: classifyLlamaError приоритет: OOM побеждает mmproj'),
    ('err_prec_mmproj_over_notfound',
     '',
     'm.classifyLlamaError("mtmd_init_from_file: no such file")',
     '''{"friendly":"The vision projector could not be loaded","hint":"The file chosen as mmproj is damaged, is not a vision projector, or belongs to another model. Choose the mmproj of this model's own repository, or clear the field to run text-only.","raw":"mtmd_init_from_file: no such file"}''',
     'positive: classifyLlamaError приоритет: проектор, который не загрузился, побеждает not-found'),
    ('err_prec_notfound_over_generic',
     '',
     'm.classifyLlamaError("segfault: failed to open").friendly',
     '"Model file not found"',
     'positive: classifyLlamaError приоритет: не найден побеждает generic'),
    ('err_raw_echo_lowercased',
     '',
     'm.classifyLlamaError("SEGFAULT Here").raw',
     '"SEGFAULT Here"',
     'positive: classifyLlamaError возвращает raw в исходном регистре (lowercase только для поиска)'),
    ('err_generic_hint_empty',
     '',
     'm.classifyLlamaError("zzz").hint',
     '""',
     'negative: classifyLlamaError generic: hint — пустая строка, не undefined'),
    ('lc_full_ghost',
     '',
     'norm(m.serverLifecycleBar(-1, "stopped"))',
     '"<div class=\\"node-server-lc\\"><span class=\\"lc-node future lc-future\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">reserved</span></span><span class=\\"lc-rail future\\"></span><span class=\\"lc-node future lc-future\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">configured</span></span><span class=\\"lc-rail future\\"></span><span class=\\"lc-node future lc-future\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">starting</span></span><span class=\\"lc-rail future\\"></span><span class=\\"lc-node future lc-future\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">running</span></span></div>"',
     'positive: serverLifecycleBar(-1) — призрачная карточка: полная строка, все 4 шага future, 3 рельсы future, у reserved точка на месте'),
    ('lc_nodes_m1',
     'const lcNodes = (h) => [...norm(h).matchAll(/<(span|button) class="lc-node ([^"]*)"/g)].map((x) => x[2]);',
     'lcNodes(m.serverLifecycleBar(-1, "stopped"))',
     '["future lc-future","future lc-future","future lc-future","future lc-future"]',
     'boundary: serverLifecycleBar lcIdx=-1: все точки future, lcActiveStep не применяется'),
    ('lc_rails_m1',
     'const lcRails = (h) => [...norm(h).matchAll(/<span class="lc-rail ?([^"]*)"><\\/span>/g)].map((x) => x[1]);',
     'lcRails(m.serverLifecycleBar(-1, "stopped"))',
     '["future","future","future"]',
     'boundary: serverLifecycleBar lcIdx=-1: все 3 рельсы future'),
    ('lc_nodes_0',
     'const lcNodes = (h) => [...norm(h).matchAll(/<(span|button) class="lc-node ([^"]*)"/g)].map((x) => x[2]);',
     'lcNodes(m.serverLifecycleBar(0, "stopped"))',
     '["active lc-stopped","future lc-future","future lc-future","future lc-future"]',
     'boundary: serverLifecycleBar lcIdx=0: reserved active с цветом lc-stopped, остальные future'),
    ('lc_rails_0',
     'const lcRails = (h) => [...norm(h).matchAll(/<span class="lc-rail ?([^"]*)"><\\/span>/g)].map((x) => x[1]);',
     'lcRails(m.serverLifecycleBar(0, "stopped"))',
     '["future","future","future"]',
     'boundary: serverLifecycleBar lcIdx=0: рельса done только при i<=lcIdx, т.е. ни одной'),
    ('lc_nodes_1',
     'const lcNodes = (h) => [...norm(h).matchAll(/<(span|button) class="lc-node ([^"]*)"/g)].map((x) => x[2]);',
     'lcNodes(m.serverLifecycleBar(1, "error"))',
     '["done lc-done","active lc-error","future lc-future","future lc-future"]',
     'positive: serverLifecycleBar lcIdx=1 error: reserved done, configured active lc-error, без cfg-live'),
    ('lc_rails_1',
     'const lcRails = (h) => [...norm(h).matchAll(/<span class="lc-rail ?([^"]*)"><\\/span>/g)].map((x) => x[1]);',
     'lcRails(m.serverLifecycleBar(1, "error"))',
     '["done","future","future"]',
     'positive: serverLifecycleBar lcIdx=1: первая рельса done, остальные future'),
    ('lc_nodes_2',
     'const lcNodes = (h) => [...norm(h).matchAll(/<(span|button) class="lc-node ([^"]*)"/g)].map((x) => x[2]);',
     'lcNodes(m.serverLifecycleBar(2, "loading"))',
     '["done lc-done","done lc-done lc-cfg-live lc-cfg-starting","active lc-loading","future lc-future"]',
     'positive: serverLifecycleBar lcIdx=2 loading: configured пульсирует (lc-cfg-live lc-cfg-starting), starting active lc-loading'),
    ('lc_rails_2',
     'const lcRails = (h) => [...norm(h).matchAll(/<span class="lc-rail ?([^"]*)"><\\/span>/g)].map((x) => x[1]);',
     'lcRails(m.serverLifecycleBar(2, "loading"))',
     '["done","done","future"]',
     'positive: serverLifecycleBar lcIdx=2: две рельсы done, последняя future'),
    ('lc_nodes_3',
     'const lcNodes = (h) => [...norm(h).matchAll(/<(span|button) class="lc-node ([^"]*)"/g)].map((x) => x[2]);',
     'lcNodes(m.serverLifecycleBar(3, "running"))',
     '["done lc-done","done lc-done lc-cfg-live","done lc-done","active lc-running"]',
     'positive: serverLifecycleBar lcIdx=3 running: configured сплошной зелёный (lc-cfg-live без starting), running active'),
    ('lc_rails_3',
     'const lcRails = (h) => [...norm(h).matchAll(/<span class="lc-rail ?([^"]*)"><\\/span>/g)].map((x) => x[1]);',
     'lcRails(m.serverLifecycleBar(3, "running"))',
     '["done","done","done"]',
     'positive: serverLifecycleBar lcIdx=3: все 3 рельсы done'),
    ('lc_full_running_uptime',
     '',
     'norm(m.serverLifecycleBar(3, "running", "1h 5m"))',
     '"<div class=\\"node-server-lc\\"><span class=\\"lc-node done lc-done\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">reserved</span></span><span class=\\"lc-rail done\\"></span><span class=\\"lc-node done lc-done lc-cfg-live\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">configured</span></span><span class=\\"lc-rail done\\"></span><span class=\\"lc-node done lc-done\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">starting<span class=\\"lc-uptime\\">1h 5m</span></span></span><span class=\\"lc-rail done\\"></span><span class=\\"lc-node active lc-running\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">running</span></span></div>"',
     'positive: serverLifecycleBar(3, running, "1h 5m") — полная строка: uptime вложен в лейбл шага starting'),
    ('lc_uptime_on_step2_only',
     '',
     '(norm(m.serverLifecycleBar(3, "running", "1h 5m")).match(/<span class="lc-uptime">[^<]*<\\/span>/g) || [])',
     '["<span class=\\"lc-uptime\\">1h 5m</span>"]',
     'positive: serverLifecycleBar: lc-uptime печатается ровно один раз (только на шаге 2)'),
    ('lc_uptime_absent_when_empty',
     '',
     'norm(m.serverLifecycleBar(3, "running", "")).includes("lc-uptime")',
     'false',
     'negative: serverLifecycleBar: пустой uptimeTxt → lc-uptime отсутствует'),
    ('lc_uptime_escaped',
     '',
     'norm(m.serverLifecycleBar(2, "loading", "<b>")).match(/<span class="lc-uptime">([^<]*)<\\/span>/)[1]',
     '"&lt;b&gt;"',
     'positive: serverLifecycleBar экранирует uptimeTxt'),
    ('lc_old_port_arguments_draw_nothing',
     '',
     "(() => { const a = norm(m.serverLifecycleBar(0, \"stopped\", \"\", \"\", 22001, 'data-p=\"1\"')); return [a === norm(m.serverLifecycleBar(0, \"stopped\", \"\", \"\")), a.includes(\"22001\"), a.includes(\"lc-port\"), a.includes(\"data-p\"), a.includes('<span class=\"lc-dot\"></span><span class=\"lc-lbl\">reserved</span>')]; })()",
     '[true,false,false,false,true]',
     'negative (2026-11-08): бар больше не берёт порта — старые пятый и шестой аргументы (порт и атрибуты кнопки порта) ничего не рисуют: '
     'ни «:22001», ни lc-port, ни кнопки; у шага reserved, как у всех, своя точка'),
    ('lc_reserved_no_port_keeps_dot',
     '',
     'norm(m.serverLifecycleBar(0, "stopped")).match(/<span class="lc-node active lc-stopped">(.*?)<\\/span><span class="lc-rail/)[1]',
     '"<span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">reserved</span>"',
     'negative: serverLifecycleBar без reservedPort: точка lc-dot на месте, lc-port нет'),
    ('lc_cfg_button',
     '',
     'norm(m.serverLifecycleBar(1, "stopped", "", \'data-x="1"\')).match(/<button[^>]*lc-cfg-btn[^>]*>/)[0]',
     '"<button class=\\"lc-node lc-cfg-btn active lc-stopped\\" type=\\"button\\" data-x=\\"1\\" title=\\"Configure\\">"',
     'positive: serverLifecycleBar cfgAttrs: шаг 1 становится кнопкой lc-cfg-btn с атрибутами как есть и title «Configure»'),
    ('lc_cfg_button_absent',
     '',
     'norm(m.serverLifecycleBar(1, "stopped")).includes("<button")',
     'false',
     'negative: serverLifecycleBar без cfgAttrs: кнопок нет вообще'),
    ('lc_port_button_absent',
     '',
     'norm(m.serverLifecycleBar(0, "stopped", "", "", 22001)).includes("lc-port-btn")',
     'false',
     'negative: serverLifecycleBar: порт, переданный по-старому, кнопки lc-port-btn не делает'),
    ('lc_cfg_live_pulsing_at_2',
     'const lcNodes = (h) => [...norm(h).matchAll(/<(span|button) class="lc-node ([^"]*)"/g)].map((x) => x[2]);',
     'lcNodes(m.serverLifecycleBar(2, "loading"))[1]',
     '"done lc-done lc-cfg-live lc-cfg-starting"',
     'boundary: serverLifecycleBar lcIdx=2: configured пульсирует (lc-cfg-starting)'),
    ('lc_cfg_live_solid_at_3',
     'const lcNodes = (h) => [...norm(h).matchAll(/<(span|button) class="lc-node ([^"]*)"/g)].map((x) => x[2]);',
     'lcNodes(m.serverLifecycleBar(3, "running"))[1]',
     '"done lc-done lc-cfg-live"',
     'boundary: serverLifecycleBar lcIdx=3: configured сплошной (lc-cfg-live без lc-cfg-starting)'),
    ('lc_cfg_live_none_at_1',
     'const lcNodes = (h) => [...norm(h).matchAll(/<(span|button) class="lc-node ([^"]*)"/g)].map((x) => x[2]);',
     'lcNodes(m.serverLifecycleBar(1, "stopped"))[1]',
     '"active lc-stopped"',
     'negative: serverLifecycleBar lcIdx=1: configured активен, cfg-live НЕ навешивается'),
    ('lc_cfg_btn_live_at_3',
     '',
     'norm(m.serverLifecycleBar(3, "running", "", \'data-x="1"\')).match(/<button class="([^"]*)"/)[1]',
     '"lc-node lc-cfg-btn done lc-done lc-cfg-live"',
     'positive: serverLifecycleBar: cfg-кнопка при lcIdx=3 несёт done + lc-cfg-live'),
    ('lc_active_colour_key_raw',
     '',
     'norm(m.serverLifecycleBar(2, \'"><b>\')).match(/<span class="lc-node active lc-[^]*?<span class="lc-dot">/)[0]',
     '"<span class=\\"lc-node active lc-\\"><b>\\"><span class=\\"lc-dot\\">"',
     'as-is: serverLifecycleBar НЕ экранирует lcActiveStep: кавычка в ключе цвета вырывается из атрибута class (инъекция разметки)'),
    ('lc_active_colour_undefined',
     'const lcNodes = (h) => [...norm(h).matchAll(/<(span|button) class="lc-node ([^"]*)"/g)].map((x) => x[2]);',
     'lcNodes(m.serverLifecycleBar(2))[2]',
     '"active lc-undefined"',
     'as-is: serverLifecycleBar без lcActiveStep → активная точка получает класс lc-undefined'),
    ('lc_labels_en',
     '',
     '[...norm(m.serverLifecycleBar(-1, "stopped")).matchAll(/<span class="lc-lbl">([^<]*)</g)].map((x) => x[1])',
     '["reserved","configured","starting","running"]',
     'positive: serverLifecycleBar: английские лейбы шагов из i18n lcReserved/lcConfigured/lcStarting/lcRunning'),
    ('lc_idx_4_all_done',
     'const lcNodes = (h) => [...norm(h).matchAll(/<(span|button) class="lc-node ([^"]*)"/g)].map((x) => x[2]);',
     'lcNodes(m.serverLifecycleBar(4, "running"))',
     '["done lc-done","done lc-done lc-cfg-live","done lc-done","done lc-done"]',
     'boundary: serverLifecycleBar lcIdx=4 (за пределом): все done, активной точки нет'),
    ('gpu_full',
     '',
     'norm(m.nodeGpuRowHtml({ ...node, servers: [mk({ phase: "running", gpuIndexes: [0] }), { ...mk({ phase: "running", gpuIndexes: [0], model: "b.gguf" }), cellId: "c22002", port: 22002 }, mk({ phase: "stopped" })] }, { index: 0, name: "RTX 3090", memoryTotalMiB: 24576, memoryUsedMiB: 12288, utilizationGpuPct: 42, temperatureC: 61, powerDrawW: 210, serverPorts: [22001, null, 22002] }))',
     '"<div class=\\"node-gpu-row\\" data-gpu-row=\\"h1:0\\"> <div class=\\"node-gpu-head\\"> <strong>GPU 0</strong> <span class=\\"node-gpu-name\\">RTX 3090</span> <span class=\\"node-gpu-util\\" data-live-gpuutil>42% · 61°C · 210W</span> </div> <div class=\\"node-vram-bar\\" data-live-gpuvrambar data-vram-total=\\"24576\\" title=\\"12.0 / 24.0 GB\\"><span style=\\"width:50%\\"></span><b class=\\"node-vram-outsides\\" data-live-gpuoutside data-key=\\"24576|0|\\"></b><i class=\\"node-vram-slice\\" hidden></i></div> <div class=\\"node-gpu-meta\\"> <span data-live-gpuvram>VRAM 12.0 / 24.0 GB</span> <span data-live-gpuwho></span> <span data-live-gpuspark></span> </div> </div>"',
     'positive: nodeGpuRowHtml полная строка: 50% VRAM, util/temp/power; строка «кто держит карту» пуста — имена ячеек с неё сняты (issue #188, '
     'владелец: «давай все же уберем с этого места перепись запущенных моделей»; список работающего — на странице машины и на /engines), и '
     'слова «idle» там тоже нет: карта занята, это говорят цифры; ни портов контроллера (22001, 22002), ни имён — ничего из этого на экран '
     'не идёт; чужих нет — полос outside нет, спарклайн пуст без history'),
    ('gpu_missing_fields',
     '',
     'norm(m.nodeGpuRowHtml(node, {}))',
     '"<div class=\\"node-gpu-row\\" data-gpu-row=\\"h1:undefined\\"> <div class=\\"node-gpu-head\\"> <strong>GPU ?</strong> <span class=\\"node-gpu-name\\">GPU</span> <span class=\\"node-gpu-util\\" data-live-gpuutil>?% · ?°C · ?W</span> </div> <div class=\\"node-vram-bar\\" data-live-gpuvrambar data-vram-total=\\"0\\" title=\\"0.0 / 0.0 GB\\"><span style=\\"width:0%\\"></span><b class=\\"node-vram-outsides\\" data-live-gpuoutside data-key=\\"0|0|\\"></b><i class=\\"node-vram-slice\\" hidden></i></div> <div class=\\"node-gpu-meta\\"> <span data-live-gpuvram>VRAM 0.0 / 0.0 GB</span> <span data-live-gpuwho><span class=\\"topology-muted\\">idle</span></span> <span data-live-gpuspark></span> </div> </div>"',
     'as-is: nodeGpuRowHtml пустой GPU: «GPU ?», «?% · ?°C · ?W», 0%, idle — но data-gpu-row="h1:undefined" (index без ?? в ключе)'),
    ('gpu_outside_at_floor',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 1, memoryTotalMiB: 1024, memoryUsedMiB: 64, nonFleetUsedMiB: 64 })).match(/<span data-live-gpuwho>(.*?)<\\/span> <span data-live-gpuspark>/)[1]',
     '"<span class=\\"node-gpu-outside\\" title=\\"VRAM held by a process outside the fleet (e.g. a training run)\\">⟦active⟧ outside · 0.1 GB</span>"',
     'boundary: nodeGpuRowHtml nonFleet=64 MiB (ровно порог) → «▶ outside · 0.1 GB»'),
    ('gpu_outside_below_floor',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 1, memoryTotalMiB: 1024, memoryUsedMiB: 63, nonFleetUsedMiB: 63 })).match(/<span data-live-gpuwho>(.*?)<\\/span> <span data-live-gpuspark>/)[1]',
     '"<span class=\\"topology-muted\\">idle</span>"',
     'boundary: nodeGpuRowHtml nonFleet=63 MiB (ниже порога) → idle'),
    ('gpu_outside_bar_hidden',
     '',
     '(norm(m.nodeGpuRowHtml(node, { index: 1, memoryTotalMiB: 1024, nonFleetUsedMiB: 63 })).match(/<i class="node-vram-outside/g) || []).length',
     '0',
     'negative: nodeGpuRowHtml: чужое ниже порога (63 МиБ) — полосы нет вовсе (раньше — спрятанная полоса 6%)'),
    ('gpu_outside_bar_shown',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 1, memoryTotalMiB: 1024, nonFleetUsedMiB: 512 })).match(/<i class="node-vram-outside"[^>]*>/)[0]',
     '"<i class=\\"node-vram-outside\\" style=\\"left:0.0%;width:50.0%\\" title=\\"outside · 0.5 GB\\">"',
     'positive: nodeGpuRowHtml: без разбивки по владельцам (старый бэкенд) — одна безымянная полоса на весь nonFleet, 50%'),
    ('gpu_cells_and_outside_both',
     '',
     'norm(m.nodeGpuRowHtml({ ...node, servers: [mk({ phase: "running", gpuIndexes: [1] })] }, { index: 1, memoryTotalMiB: 1024, nonFleetUsedMiB: 512, serverPorts: [22001] })).match(/<span data-live-gpuwho>([\\s\\S]*?)<\\/span> <span data-live-gpuspark>/)[1]',
     '"<span class=\\"node-gpu-outside\\" title=\\"VRAM held by a process outside the fleet (e.g. a training run)\\">⟦active⟧ outside · 0.5 GB</span>"',
     'positive: чужая память названа и тогда, когда на карте стоит ячейка каравана, — свои имена рядом с ней больше не стоят (issue #188). '
     'Раньше ячейки прятали чужое, и карта с Ollama рядом читалась «только наша»; то, что чужое не прячется, остаётся пином, и имена своих '
     'ячеек его не вытесняют'),
    ('gpu_pct_capped_100',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 0, memoryTotalMiB: 1000, memoryUsedMiB: 1500 })).match(/<span style="width:(\\d+)%"><\\/span>/)[1]',
     '"100"',
     'boundary: nodeGpuRowHtml: used > total → ширина клампится на 100%'),
    ('gpu_name_maker_apart',
     '',
     '["NVIDIA GeForce RTX 5090", "NVIDIA Tesla P40", "AMD Radeon RX 7900 XTX", "Intel Arc A770", "RTX 3090", "", "NVIDIA"].map((n) => m.gpuNameHtml(n))',
     '["<span class=\\"node-gpu-maker\\">NVIDIA GeForce </span>RTX 5090","<span class=\\"node-gpu-maker\\">NVIDIA </span>Tesla P40",'
     '"<span class=\\"node-gpu-maker\\">AMD Radeon </span>RX 7900 XTX","<span class=\\"node-gpu-maker\\">Intel Arc </span>A770","RTX 3090","GPU","NVIDIA"]',
     'имя карты: слова производителя отдельно — главная доска показывает одну модель (2026-10-12), окно машины имя целиком; '
     'negative: имя без производителя — как есть; пустое — «GPU»; одно слово производителя без модели не отрезается в пустоту'),
    ('gpu_row_sets_the_maker_apart',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 0, name: "NVIDIA GeForce RTX 5090" })).includes(\'<span class="node-gpu-name"><span class="node-gpu-maker">NVIDIA GeForce </span>RTX 5090</span>\')',
     'true',
     'строка карты в машине несёт слова производителя отдельно — главная доска их прячет, окно машины показывает'),
    ('gpu_name_escaped',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 0, name: "<b>&" })).match(/<span class="node-gpu-name">([^<]*)<\\/span>/)[1]',
     '"&lt;b&gt;&amp;"',
     'positive: nodeGpuRowHtml экранирует имя GPU'),
    ('gpu_row_key',
     '',
     'norm(m.nodeGpuRowHtml({ id: "a&b" }, { index: 2 })).match(/data-gpu-row="([^"]*)"/)[1]',
     '"a&amp;b:2"',
     'positive: nodeGpuRowHtml data-gpu-row = nodeId:index, экранирован'),
    ('gpu_util_zero_kept',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 0, utilizationGpuPct: 0, temperatureC: 0, powerDrawW: 0 })).match(/<span class="node-gpu-util" data-live-gpuutil>([^<]*)<\\/span>/)[1]',
     '"0% · 0°C · 0W"',
     'negative: nodeGpuRowHtml: нули util/temp/power НЕ заменяются на «?» (оператор ??)'),
    ('spark_empty',
     '',
     'm.nodeSparklineSvg([], 1, "red", 0)',
     '""',
     'negative: nodeSparklineSvg пустая история → ""'),
    ('spark_undefined',
     '',
     'm.nodeSparklineSvg(undefined, 1, "red", 0)',
     '""',
     'negative: nodeSparklineSvg(undefined) → "" (history||[])'),
    ('spark_one_point',
     '',
     'm.nodeSparklineSvg([[0, 5]], 1, "red", 0)',
     '""',
     'boundary: nodeSparklineSvg одна точка (<2) → ""'),
    ('spark_two_points',
     '',
     'norm(m.nodeSparklineSvg([[0, 0], [0, 10]], 1, "red", 0))',
     '"<svg class=\\"node-spark\\" width=\\"120\\" height=\\"28\\" viewBox=\\"0 0 120 28\\" preserveAspectRatio=\\"none\\"> <polyline points=\\"0.0,28.0 120.0,0.0\\" fill=\\"none\\" stroke=\\"red\\" stroke-width=\\"1.5\\"/></svg>"',
     'boundary: nodeSparklineSvg две точки (минимум) → полный svg 120x28, 0→низ, max→верх'),
    ('spark_several',
     '',
     'norm(m.nodeSparklineSvg([[0, 1], [0, 2], [0, 3], [0, 4]], 1, "#0f0", 0))',
     '"<svg class=\\"node-spark\\" width=\\"120\\" height=\\"28\\" viewBox=\\"0 0 120 28\\" preserveAspectRatio=\\"none\\"> <polyline points=\\"0.0,21.0 40.0,14.0 80.0,7.0 120.0,0.0\\" fill=\\"none\\" stroke=\\"#0f0\\" stroke-width=\\"1.5\\"/></svg>"',
     'positive: nodeSparklineSvg 4 точки: шаг по x = 120/3 = 40, y от максимума данных'),
    ('spark_max_zero_uses_data_max',
     '',
     'norm(m.nodeSparklineSvg([[0, 2], [0, 8]], 1, "red", 0)).match(/points="([^"]*)"/)[1]',
     '"0.0,21.0 120.0,0.0"',
     'positive: nodeSparklineSvg max=0 → шкала по максимуму данных (8)'),
    ('spark_max_given',
     '',
     'norm(m.nodeSparklineSvg([[0, 2], [0, 8]], 1, "red", 16)).match(/points="([^"]*)"/)[1]',
     '"0.0,24.5 120.0,14.0"',
     'positive: nodeSparklineSvg max=16 → шкала по заданному максимуму'),
    ('spark_all_zero',
     '',
     'norm(m.nodeSparklineSvg([[0, 0], [0, 0]], 1, "red", 0)).match(/points="([^"]*)"/)[1]',
     '"0.0,28.0 120.0,28.0"',
     'boundary: nodeSparklineSvg все нули → hi=1 (Math.max(...,1)), линия по низу, без деления на 0'),
    ('spark_idx_out_of_range',
     '',
     'm.nodeSparklineSvg([[0, 1], [0, 2]], 5, "red", 0)',
     '""',
     'negative: nodeSparklineSvg idx вне диапазона → все undefined отфильтрованы → ""'),
    ('spark_nulls_filtered',
     '',
     'norm(m.nodeSparklineSvg([[0, null], [0, 4], [0, undefined], [0, 8]], 1, "red", 0)).match(/points="([^"]*)"/)[1]',
     '"0.0,14.0 120.0,0.0"',
     'positive: nodeSparklineSvg null/undefined выбрасываются, остаются 2 точки'),
    ('spark_over_max',
     '',
     'norm(m.nodeSparklineSvg([[0, 0], [0, 20]], 1, "red", 10)).match(/points="([^"]*)"/)[1]',
     '"0.0,28.0 120.0,-28.0"',
     'as-is: nodeSparklineSvg значение выше max → отрицательный y (-28.0), клампа нет, точка вылетает за viewBox'),
    ('spark_color_unescaped',
     '',
     'norm(m.nodeSparklineSvg([[0, 0], [0, 1]], 1, \'"><x\', 0)).match(/stroke="(.*?)" stroke-width/)[1]',
     '"\\"><x"',
     'as-is: nodeSparklineSvg НЕ экранирует color — вставляется в stroke как есть'),
    ('card_role_undefined',
     '',
     'norm(m.nodeServerCardHtml({ id: "h1", name: "Host", ip: "10.0.0.5", gpus: [] }, mk({ phase: "stopped" }))).match(/data-node-role="([^"]*)"/)[1]',
     '"undefined"',
     'as-is: карточка без node.role → data-node-role="undefined" (escapeHtml(undefined) печатает слово)'),
    ('card_role_host',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "stopped" }))).match(/data-node-role="([^"]*)"/)[1]',
     '"host"',
     'positive: карточка с node.role=host → data-node-role="host"'),
    ('card_errblock_title_undefined',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "error" }))).match(/<div class="topology-remote-unreachable llama-err-block" title="([^"]*)">/)[1]',
     '"undefined"',
     'as-is: error-блок карточки без s.lastError → title="undefined"'),
    ('card_errblock_title_set',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "error", lastError: "out of memory" }))).match(/<div class="topology-remote-unreachable llama-err-block" title="([^"]*)">/)[1]',
     '"out of memory"',
     'positive: error-блок карточки с lastError → title = сырой текст ошибки'),
    ('card_errblock_body_unknown',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "error" }))).match(/<span class="llama-err-body">(.*?)<\\/span> <\\/div>/)[1]',
     '" <span class=\\"llama-err-friendly\\">Reason not in the log</span> <span class=\\"llama-err-hint\\">The assembly died without writing an error line. Open the assembly log on the host for the full tail.</span> "',
     'positive: error-блок без lastError: friendly «Reason not in the log» + hint, raw-спана нет'),
    ('card_errblock_body_oom',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "error", lastError: "out of memory" }))).match(/<span class="llama-err-body">(.*?)<\\/span> <\\/div>/)[1]',
     '" <span class=\\"llama-err-friendly\\">Not enough VRAM</span> <span class=\\"llama-err-hint\\">Try a lower quantization, reduce CTX_SIZE, or enable CPU offload.</span> <span class=\\"llama-err-raw\\">out of memory</span> "',
     'positive: error-блок с lastError=OOM: friendly + hint + raw-спан'),
    ('card_no_errblock_when_stopped',
     '',
     'norm(m.nodeServerCardHtml(node, mk({ phase: "stopped", lastError: "out of memory" }))).includes("llama-err-block")',
     'false',
     'negative: phase=stopped с lastError → error-блока нет (только при isError)'),
    ('up_null',
     '',
     'm.formatUptime(null)',
     '"0s"',
     'boundary: formatUptime(null) → «0s» (та же ветка, что undefined: sec||0)'),
    ('up_86400',
     '',
     'm.formatUptime(86400)',
     '"24h"',
     'as-is: as-is: formatUptime(86400) → «24h» — единицы «дней» нет, часы не ограничены сверху (в отличие от _agoShort)'),
    ('up_90000',
     '',
     'm.formatUptime(90000)',
     '"25h"',
     'as-is: as-is: 90000 с → «25h», часы растут без перехода в дни'),
    ('up_3601',
     '',
     'm.formatUptime(3601)',
     '"1h"',
     'boundary: boundary: 3601 с (час + 1 с) → «1h» — секунды молча отброшены, m=0'),
    ('up_3659',
     '',
     'm.formatUptime(3659)',
     '"1h"',
     'boundary: boundary: 3659 с (на 1 с меньше 1h 1m) → «1h»; минуты появляются только с 3660'),
    ('pv_leading_zeros',
     '',
     'm.parseLlamaBuildVersion("version: 007 (ab)")',
     '{"build":7,"commit":"ab","release":""}',
     'positive: ведущие нули «007» → build 7 (parseInt base 10)'),
    ('pv_empty_parens',
     '',
     'm.parseLlamaBuildVersion("version: 5 ()")',
     'null',
     'negative: пустые скобки «()» → null (квантификатор [0-9a-f]+ требует хотя бы один символ)'),
    ('pv_single_hex_ok',
     '',
     'm.parseLlamaBuildVersion("version: 5 (a)")',
     '{"build":5,"commit":"a","release":""}',
     'boundary: boundary: одна hex-буква в скобках уже достаточна → commit «a»'),
    ('pv_multiline',
     '',
     'm.parseLlamaBuildVersion("llama-server\\nversion: 12 (ab)\\n")',
     '{"build":12,"commit":"ab","release":""}',
     'positive: настоящий многострочный вывод --version (паттерн на 2-й строке) разбирается'),
    ('pv_first_match_wins',
     '',
     'm.parseLlamaBuildVersion("version: 1 (aa) version: 2 (bb)")',
     '{"build":1,"commit":"aa","release":""}',
     'as-is: as-is: две записи version в строке — побеждает первая (build 1 / aa)'),
    ('fw_state_case_sensitive',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "All" }))',
     '""',
     'negative: negative: state «All» (с заглавной) → «» — таблица состояний регистрозависима'),
    ('fw_state_lower_ok',
     '',
     'IconSnapshot.text(m.firewallBadge({ state: "all" }))',
     '"<span class=\\"node-fw-badge fw-all\\" title=\\"Port open to all (Anywhere)\\">⟦public⟧</span>"',
     'positive: positive-пара к fw_state_case_sensitive: «all» в нижнем регистре даёт бейдж 🌐'),
    ('err_number_throws',
     '',
     'm.classifyLlamaError(123)',
     '{"__threw":"raw.toLowerCase is not a function"}',
     'as-is: as-is: truthy не-строка (123) бросает «raw.toLowerCase is not a function» — нет String()-приведения'),
    ('err_zero_is_unknown',
     '',
     'm.classifyLlamaError(0)',
     '{"friendly":"Reason not in the log","hint":"The assembly died without writing an error line. Open the assembly log on the host for the full tail.","raw":""}',
     'negative: negative к err_number_throws: falsy число 0 не бросает, уходит в ветку «unknown» с raw «»'),
    ('err_null',
     '',
     'm.classifyLlamaError(null)',
     '{"friendly":"Reason not in the log","hint":"The assembly died without writing an error line. Open the assembly log on the host for the full tail.","raw":""}',
     'positive: null (обычная форма «нет ошибки» из API) → unknown + hint, raw «»'),
    ('err_oom_typo_phrase_matches',
     '',
     'm.classifyLlamaError("cudaerroromemoryallocation").friendly',
     '"Not enough VRAM"',
     'as-is: as-is: буквальная опечатка «cudaerroromemoryallocation» (лишняя «o») СОВПАДАЕТ и даёт OOM — опечатка задокументирована с обеих сторон'),
    ('err_oom_real_cuda_name_generic',
     '',
     'm.classifyLlamaError("cudaErrorMemoryAllocation").friendly',
     '"Model loading failed"',
     'as-is: as-is: настоящее имя CUDA-ошибки «cudaErrorMemoryAllocation» НЕ опознаётся как OOM (из-за опечатки в паттерне) → generic'),
    ('err_corrupt_neg_missing_not',
     '',
     'm.classifyLlamaError("within the file bounds").friendly',
     '"Model loading failed"',
     'negative: negative: «within the file bounds» без «not» не считается повреждённым файлом → generic'),
    ('err_corrupt_pos_with_not',
     '',
     'm.classifyLlamaError("not within the file bounds").friendly',
     '"Model file corrupted or incomplete"',
     'positive: positive-пара: полная фраза «not within the file bounds» → corrupted'),
    ('err_mmproj_neg_partial',
     '',
     'm.classifyLlamaError("mtmd_init").friendly',
     '"Model loading failed"',
     'negative: negative: усечённое «mtmd_init» (без _from_file) не даёт mmproj → generic'),
    ('err_notfound_neg_partial',
     '',
     'm.classifyLlamaError("failed to load").friendly',
     '"Model loading failed"',
     'negative: negative: «failed to load» без « model» не даёт not-found → generic'),
    ('lc_cfg_at_0',
     'const classes = (h) => [...norm(h).matchAll(/<(?:span|button) class="(lc-node[^"]*)"/g)].map((x) => x[1]);',
     'classes(m.serverLifecycleBar(0, "stopped", "", \'data-c="1"\'))',
     '["lc-node active lc-stopped","lc-node lc-cfg-btn future lc-future","lc-node future lc-future","lc-node future lc-future"]',
     'positive: cfgAttrs при lcIdx=0: кнопка конфигурации рендерится (future), шаг 0 — обычный шаг'),
    ('lc_cfg_future_button_full',
     '',
     'norm(m.serverLifecycleBar(0, "stopped", "", \'data-c="1"\')).match(/<button class="lc-node lc-cfg-btn[^>]*>.*?<\\/button>/)[0]',
     '"<button class=\\"lc-node lc-cfg-btn future lc-future\\" type=\\"button\\" data-c=\\"1\\" title=\\"Configure\\"><span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">configured</span></button>"',
     'positive: cfg-кнопка в состоянии future (lcIdx=0): полная строка, точка и подпись «configured» сохранены, без cfg-live'),
    ('lc_cfg_btn_pulsing_at_2',
     '',
     'norm(m.serverLifecycleBar(2, "loading", "", \'data-c="1"\')).match(/<button class="([^"]*)"/)[1]',
     '"lc-node lc-cfg-btn done lc-done lc-cfg-live lc-cfg-starting"',
     'positive: cfg-КНОПКА при lcIdx=2 несёт пульсирующие классы lc-cfg-live lc-cfg-starting'),
    ('lc_cfg_btn_pulsing_neg_at_1',
     '',
     'norm(m.serverLifecycleBar(1, "stopped", "", \'data-c="1"\')).match(/<button class="([^"]*)"/)[1]',
     '"lc-node lc-cfg-btn active lc-stopped"',
     'negative: negative: cfg-кнопка при lcIdx=1 — active, без lc-cfg-live'),

    ('lc_uptime_on_ghost_bar',
     '',
     'norm(m.serverLifecycleBar(-1, "stopped", "5s")).includes(\'<span class="lc-uptime">5s</span>\')',
     'true',
     'as-is: as-is: uptime печатается и на «призрачном» баре (lcIdx=-1) — гейт только i===2, не lcIdx'),
    ('lc_uptime_on_ghost_bar_neg',
     '',
     'norm(m.serverLifecycleBar(-1, "stopped", "")).includes("lc-uptime")',
     'false',
     'negative: negative к lc_uptime_on_ghost_bar: пустой uptimeTxt на призрачном баре — span lc-uptime отсутствует'),
    ('lc_reserved_done_step_inner',
     '',
     'norm(m.serverLifecycleBar(3, "running", "", "")).match(/<span class="lc-node done lc-done">(.*?)<\\/span><\\/span>/)[1]',
     '"<span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">reserved"',
     'positive: пройденный шаг reserved (lcIdx=3, running) — точка и подпись, как у всех шагов: порта в нём нет'),
    ('lc_reserved_done_step_no_port_inner',
     '',
     'norm(m.serverLifecycleBar(3, "running")).match(/<span class="lc-node done lc-done">(.*?)<\\/span><\\/span>/)[1]',
     '"<span class=\\"lc-dot\\"></span><span class=\\"lc-lbl\\">reserved"',
     'negative: negative: DONE-шаг reserved без reservedPort сохраняет точку lc-dot'),
    ('lc_idx_undefined_all_future',
     'const classes = (h) => [...norm(h).matchAll(/<(?:span|button) class="(lc-node[^"]*)"/g)].map((x) => x[1]);',
     'classes(m.serverLifecycleBar(undefined, "loading"))',
     '["lc-node future lc-future","lc-node future lc-future","lc-node future lc-future","lc-node future lc-future"]',
     'as-is: as-is: lcIdx=undefined ведёт себя как -1 — все сравнения false, все узлы future (lcActiveStep не применяется)'),
    ('lc_idx_null_all_future',
     'const classes = (h) => [...norm(h).matchAll(/<(?:span|button) class="(lc-node[^"]*)"/g)].map((x) => x[1]);',
     'classes(m.serverLifecycleBar(null, "loading"))',
     '["lc-node future lc-future","lc-node future lc-future","lc-node future lc-future","lc-node future lc-future"]',
     'as-is: as-is: lcIdx=null тоже даёт «все future» (null<0 ложно, null===0 ложно)'),
    ('lc_cfg_attrs_raw_unescaped',
     '',
     'norm(m.serverLifecycleBar(1, "stopped", "", "<b>")).match(/<button.*?<b>/)[0]',
     '"<button class=\\"lc-node lc-cfg-btn active lc-stopped\\" type=\\"button\\" <b>"',
     'as-is: as-is: cfgAttrs вставляется в тег сырым (неэкранируемый sink — по замыслу, вызывающий обязан давать безопасные атрибуты)'),

    ('gpu_used_without_total_bar',
     '',
     '[norm(m.nodeGpuRowHtml(node, { index: 0, memoryUsedMiB: 500 })).match(/title="([^"]*)"/)[1], norm(m.nodeGpuRowHtml(node, { index: 0, memoryUsedMiB: 500 })).match(/<span style="width:([^"]*)"/)[1], norm(m.nodeGpuRowHtml(node, { index: 0, memoryUsedMiB: 500 })).match(/data-live-gpuvram>([^<]*)</)[1]]',
     '["0.5 / 0.0 GB","0%","VRAM 0.5 / 0.0 GB"]',
     'as-is: as-is: used=500 без total — подпись «0.5 / 0.0 GB», а полоса 0% (guard total>0 обнуляет pct, used > total)'),
    ('gpu_outside_without_total',
     'const h = norm(m.nodeGpuRowHtml(node, { index: 0, nonFleetUsedMiB: 500 }));',
     '[h.match(/<span data-live-gpuwho>(.*?)<\\/span><\\/span>/)[1], (h.match(/<i class="node-vram-outside/g) || []).length]',
     '["<span class=\\"node-gpu-outside\\" title=\\"VRAM held by a process outside the fleet (e.g. a training run)\\">⟦active⟧ outside · 0.5 GB",0]',
     'boundary: nonFleet=500 без total — подпись «▶ outside · 0.5 GB» есть, а полосы нет: нарисовать долю от неизвестного нельзя'),
    ('gpu_outside_pct_capped_100',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 0, memoryTotalMiB: 100, nonFleetUsedMiB: 500 })).match(/<i class="node-vram-outside"[^>]*>/)[0]',
     '"<i class=\\"node-vram-outside\\" style=\\"left:0.0%;width:100.0%\\" title=\\"outside · 0.5 GB\\">"',
     'boundary: полоса чужого ограничена 100% (500/100 МиБ → width:100%)'),
    ('gpu_outside_pct_uncapped_neg',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 0, memoryTotalMiB: 1000, nonFleetUsedMiB: 500 })).match(/<i class="node-vram-outside"[^>]*>/)[0]',
     '"<i class=\\"node-vram-outside\\" style=\\"left:0.0%;width:50.0%\\" title=\\"outside · 0.5 GB\\">"',
     'negative: к ограничению: 500/1000 → width:50%, без обрезки'),
    ('gpu_owners_named_who',
     '',
     'norm(m.nodeGpuRowHtml({ ...node, servers: [mk({ phase: "running", gpuIndexes: [0] })] }, { index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 16000, fleetUsedMiB: 8000, nonFleetUsedMiB: 7063, serverPorts: [22001], outside: [{ name: "Ollama", engine: "ollama", mib: 6000 }, { name: "python3", engine: "", mib: 900 }, { name: "", engine: "", mib: 100 }, { name: "Xorg", engine: "", mib: 63 }] })).match(/<span data-live-gpuwho>([\\s\\S]*?)<\\/span> <span data-live-gpuspark>/)[1]',
     '"<span class=\\"node-gpu-outside engine\\" title=\\"An engine on this machine that is not a caravan assembly — its models are under “Other engines”\\">⟦active⟧ Ollama · 5.9 GB</span> <span class=\\"node-gpu-outside\\" title=\\"VRAM held by a process outside the fleet (e.g. a training run)\\">⟦active⟧ python3 · 0.9 GB</span> <span class=\\"node-gpu-outside\\" title=\\"VRAM held by a process outside the fleet (e.g. a training run)\\">⟦active⟧ outside · 0.1 GB</span>"',
     'positive: чужая память названа владельцем: движок машины (свой класс и подсказка), процесс по имени, безымянный — «outside»; меньше 64 МиБ (Xorg) — не работа, не показан. '
     'Свои ячейки карты (gpuIndexes [0]) не названы ни одним словом: карточка держит цифры, список — на странице машины и на /engines (issue #188)'),
    ("gpu_owners_bands_after_fleet",
     "",
     "norm(m.nodeGpuRowHtml(node, { index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 16000, fleetUsedMiB: 8000, nonFleetUsedMiB: 7063, serverPorts: [22001], outside: [{ name: \"Ollama\", engine: \"ollama\", mib: 6000 }, { name: \"python3\", engine: \"\", mib: 900 }, { name: \"\", engine: \"\", mib: 100 }, { name: \"Xorg\", engine: \"\", mib: 63 }] })).match(/<b class=\"node-vram-outsides\"[^>]*>(.*?)<\\/b>/)[1]",
     "\"<i class=\\\"node-vram-outside engine\\\" style=\\\"left:32.6%;width:24.4%\\\" title=\\\"Ollama · 5.9 GB\\\"></i><i class=\\\"node-vram-outside\\\" style=\\\"left:57.0%;width:3.7%\\\" title=\\\"python3 · 0.9 GB\\\"></i><i class=\\\"node-vram-outside\\\" style=\\\"left:60.6%;width:0.4%\\\" title=\\\"outside · 0.1 GB\\\"></i>\"",
     "positive: полосы чужих — после доли флота (8000 МиБ = 32.6%) и друг за другом; полосы ячеек при наведении идут от нуля и их не накрывают"),
    ("gpu_owners_key",
     "",
     "m.gpuOutsideBar({ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 16000, fleetUsedMiB: 8000, nonFleetUsedMiB: 7063, serverPorts: [22001], outside: [{ name: \"Ollama\", engine: \"ollama\", mib: 6000 }, { name: \"python3\", engine: \"\", mib: 900 }, { name: \"\", engine: \"\", mib: 100 }, { name: \"Xorg\", engine: \"\", mib: 63 }] })[1]",
     "\"24576|8000|Ollama:ollama:6000,python3::900,::100\"",
     "ключ полос — объём, доля флота и владельцы: живое обновление переписывает полосы только когда он сменился"),
    ("gpu_owners_floor_each",
     "",
     "m.gpuOutsideOwners({ outside: [{ name: \"a\", mib: 64 }, { name: \"b\", mib: 63 }] }).map((o) => o.name)",
     "[\"a\"]",
     "boundary: порог 64 МиБ — у каждого владельца свой: 64 — показан, 63 — нет"),
    ("gpu_owners_fallback",
     "",
     "[m.gpuOutsideOwners({ nonFleetUsedMiB: 300 }), m.gpuOutsideOwners({ nonFleetUsedMiB: 300, outside: [] }), m.gpuOutsideOwners({})]",
     "[[{\"name\": \"\", \"engine\": \"\", \"mib\": 300}], [], []]",
     "negative: без поля outside — весь nonFleet одним безымянным владельцем; пустой outside — никого (не выдуманный владелец)"),
    ('gpu_util_null_is_question',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 0, utilizationGpuPct: null, temperatureC: null, powerDrawW: null })).match(/data-live-gpuutil>([^<]*)</)[1]',
     '"?% · ?°C · ?W"',
     'positive: null для util/temp/power → «?» через ?? (как и undefined)'),
    ('gpu_ports_all_null_idle',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 0, serverPorts: [null, undefined] })).match(/<span data-live-gpuwho>(.*?)<\\/span><\\/span>/)[1]',
     '"<span class=\\"topology-muted\\">idle"',
     'negative: карту не держит ни одна ячейка машины (порты контроллера — одни null/undefined) → «idle»'),
    ('gpu_cells_hold_it_no_words',
     '',
     '(() => { const who = (n, g) => norm(m.nodeGpuRowHtml(n, g)).match(/<span data-live-gpuwho>([\\s\\S]*?)<\\/span> <span data-live-gpuspark>/)[1];'
     ' const n = { ...node, servers: [mk({ phase: "running", gpuIndexes: [0] }), { ...mk({ phase: "running", gpuIndexes: [1] }), cellId: "c22002", port: 22002 },'
     ' { ...mk({ phase: "running" }), cellId: "c22003", port: 22003 }, { cellId: "c22004", port: 22004, phase: "running", model: "", gpuIndexes: ["0"] }] };'
     ' return [who(n, { index: 0, serverPorts: [null, 22001, undefined] }), who(n, { index: 1 }), who(n, { index: 2 }), who({ ...node, servers: [] }, { index: 0, serverPorts: [22001] })]; })()',
     '["", "", "<span class=\\"topology-muted\\">idle</span>", "<span class=\\"topology-muted\\">idle</span>"]',
     'positive (issue #188): карту держат ячейки каравана — строка пуста: ни переписи имён (ячейка без имени модели называлась своим id, '
     'теперь не назван никто; карта 1 — той же машины), ни слова «idle», которое там было бы ложью, — карта занята, и это сказано цифрами; '
     'negative: карту, которую не держит ни одна ячейка (карта 2 той же машины), и те же порты контроллера (22001) без ячеек называют «idle», а не «▶ 22001»'),
    ('gpu_spark_total_zero_uses_data_max',
     '',
     'norm(m.nodeGpuRowHtml(node, { index: 0, history: [[0, 50], [0, 100]] })).match(/points="([^"]*)"/)[1]',
     '"0.0,14.0 120.0,0.0"',
     'negative: negative-пара: total отсутствует (0) → max падает на максимум данных (100): 100→0.0'),
    ('spark_nan_poisons',
     '',
     'norm(m.nodeSparklineSvg([[0, NaN], [0, 8], [0, 4]], 1, "red", 0)).match(/points="([^"]*)"/)[1]',
     '"0.0,NaN 60.0,NaN 120.0,NaN"',
     'as-is: as-is: NaN проходит фильтр null/undefined и отравляет Math.max и все y → «NaN» в points'),
    ('spark_negative_below_box',
     '',
     'norm(m.nodeSparklineSvg([[0, -5], [0, 5]], 1, "red", 0)).match(/points="([^"]*)"/)[1]',
     '"0.0,56.0 120.0,0.0"',
     'as-is: as-is: отрицательное значение уходит ниже viewBox (y=56 при h=28) — зеркало spark_over_max'),
    ('spark_sub1_floor_scales_to_1',
     '',
     'norm(m.nodeSparklineSvg([[0, 0.2], [0, 0.5]], 1, "red", 0)).match(/points="([^"]*)"/)[1]',
     '"0.0,22.4 120.0,14.0"',
     'as-is: as-is: пол «,1» в Math.max масштабирует данные <1 относительно 1, а не максимума данных (0.5 → 14.0, не 0.0)'),
    ('spark_sub1_explicit_max_neg',
     '',
     'norm(m.nodeSparklineSvg([[0, 0.2], [0, 0.5]], 1, "red", 0.5)).match(/points="([^"]*)"/)[1]',
     '"0.0,16.8 120.0,0.0"',
     'negative: negative-пара: явный max=0.5 обходит пол «1» — 0.5 достигает верха (0.0)'),
    ('spark_color_missing_prints_undefined',
     '',
     'norm(m.nodeSparklineSvg([[0, 0], [0, 1]], 1)).match(/stroke="([^"]*)"/)[1]',
     '"undefined"',
     'as-is: as-is: без color печатается слово «undefined» в stroke'),
    # ── fold: the lane's folded line (card-fold.js, card-rows.js) ──
    ("fold_default_unchanged",
     "",
     "[m.nodeServerCardHtml(node, mk({ phase: \"stopped\" })) === m.nodeServerCardHtml(node, mk({ phase: \"stopped\" }), {}), m.nodeServerCardHtml(node, mk({ phase: \"running\" })) === m.nodeServerCardHtml(node, mk({ phase: \"running\" }), { fold: false })]",
     "[true,true]",
     "positive: без fold карточка та же до байта — снимки выше и детальные виды не меняются"),
    ("fold_stopped_line",
     "",
     "(h => [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : \"?\"), (h.match(/data-topology-llama-input/g) || []).length, h.indexOf(\"data-topology-llama-input\") < h.indexOf('data-t=\"cell-window\"'), /<button type=\"button\" class=\"fr-switch\" role=\"switch\" aria-checked=\"false\" data-node-cell-launch=\"h1\" data-cell-id=\"c22001\" data-node-cell-runner=\"llama-server\" data-node-cell-model=\"a\" data-node-cell-word=\"a.gguf\" data-t=\"cell-row-start\" data-t-id=\"c22001\"/.test(h), (h.match(/<span class=\"fr-name\">([^<]*)</) || [])[1], /data-node-cell-launch=\"h1\" data-cell-id=\"c22001\" data-node-cell-runner=\"llama-server\" data-node-cell-model=\"a\" data-node-cell-word=\"a.gguf\" data-t=\"cell-window-action\" data-t-id=\"c22001\" data-t-state=\"start\"/.test(h), h.includes('data-t=\"fold-pin\"')])(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\" }), { fold: true })))",
     '["line", 1, false, true, "a", false, false]',
     "positive: стоящая в свёрнутой ленте — строка; ручка каната одна и на строке, в окне её нет; выключенный тумблер строки несёт те же data-node-cell-*, что главная кнопка окна «Запустить», — с именем модели для вопроса; ⟦pin⟧ у ячейки нет — она открывается окном"),
    ("fold_running_line",
     "",
     "(h => [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : \"?\"), (h.match(/<div class=\"(fold-row cell-row[^\"]*)\"/) || [])[1], /<button type=\"button\" class=\"fr-switch\" role=\"switch\" aria-checked=\"true\" data-node-cell-stop=\"h1\" data-cell-id=\"c22001\" data-node-cell-model=\"a\" data-t=\"cell-row-stop\" data-t-id=\"c22001\"/.test(h), (h.match(/data-topology-llama-input/g) || []).length])(norm(m.nodeServerCardHtml(node, mk({ phase: \"running\" }), { fold: true })))",
     "[\"line\",\"fold-row cell-row running cpu\",true,1]",
     "positive: работающая — строка с точкой, без ▶; CPU-ячейка — класс cpu, как акцент карточки"),
    # The owner, 2026-10-24: "on the lines of the models write the context set AND the most the model supports".
    ("fold_line_context",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", tokenContext: true }, { id: \"whisper\" }] }); ",
     "(h => [(h.match(/<span class=\"fr-ctx[^\"]*\" data-t=\"cell-row-ctx\" data-t-state=\"([a-z]+)\"[^>]*>([^<]*)</) || []).slice(1)])"
     "(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\", ctxMax: 131072, ctxTrained: 131072 }), { fold: true })))",
     "[[\"both\",\"⟦context-window⟧ 131k / ⟦trained⟧ 131k\"]]",
     "a stopped token cell's line says the window set (the config's) / the most its model was trained for"),
    ("fold_line_context_parked_config",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", tokenContext: true }, { id: \"whisper\" }] }); ",
     "(h => (h.match(/data-t=\"cell-row-ctx\" data-t-state=\"([a-z]+)\"[^>]*>([^<]*)</) || []).slice(1))"
     "(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\", slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"a.gguf\", CTX_SIZE: \"262144\" }, ctxMax: 262144, ctxTrained: 131072 }), { fold: true })))",
     "[\"over\",\"⟦context-window⟧ 262k / ⟦trained⟧ 131k\"]",
     "no served window yet: the controller's window of the build (ctxMax) is the one set; past the training, the part says so"),
    ("fold_line_context_speech",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", tokenContext: true }, { id: \"whisper\" }] }); ",
     "(h => [h.includes('data-t=\"cell-row-ctx\"'), (h.match(/<span class=\"fr-name\">([^<]*)</) || [])[1] !== undefined])"
     "(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\", ctxMax: 100000, ctxTrained: 131072, slotConfig: { RUNNER: \"whisper\", MODEL_FILE: \"a.gguf\" } }), { fold: true })))",
     "[false,true]",
     "negative: a speech cell's window is a length of audio — its line names no token window, whatever its config carries"),
    ("fold_running_request_class",
     "",
     "(h => [(h.match(/<div class=\"(fold-row cell-row[^\"]*)\"/) || [])[1], (h.match(/data-live-rowtps>([^<]*)</) || [])[1]])(norm(m.nodeServerCardHtml(node, mk({ phase: \"running\", genTps: 41.7, requestsProcessing: 1 }), { fold: true })))",
     "[\"fold-row cell-row running cpu busy\",\"41.70 t/s\"]",
     "positive: a request runs — busy, and the speed written by the same formatTps as the card's (the cases of the table follow, below)"),
    # 2026-10-17, the owner, shown the big card of a cell that failed to load its projector: "red, but thin, like the usual
    # one — and the description of the error when the window opens". A failed cell is a red line; the window opens on
    # the reason, over the card, and the card inside leaves its own copy out.
    ("fold_error_red_line",
     "",
     "(h => { const win = h.slice(h.indexOf('<div class=\"cell-window')); return [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : \"?\"),"
     " (h.match(/<div class=\"(fold-row cell-row[^\"]*)\"/) || [])[1], /data-t=\"cell-row-failed\"/.test(h), /data-t-state=\"failed\"/.test(h),"
     " (h.match(/data-topology-llama-input/g) || []).length, (h.match(/llama-err-block/g) || []).length,"
     " win.indexOf(\"llama-err-block\") > 0 && win.indexOf(\"llama-err-block\") < win.indexOf('data-t=\"cell-window-tile\"'),"
     " /<article[^>]*>(?:(?!<\\/article>).)*llama-err-block/.test(win), /llama-err-raw\">boom</.test(win)]; })(norm(m.nodeServerCardHtml(node, mk({ phase: \"error\", lastError: \"boom\" }), { fold: true })))",
     '["line", "fold-row cell-row parked failed", true, true, 1, 0, false, false, false]',
     "positive: ошибка в свёрнутой ленте — тонкая красная строка (класс failed, метка «failed», data-t-state=failed), ручка каната одна, на строке; "
     "блок ошибки ОДИН — в окне, первым во вкладке «Обзор», над её цифрами, с сырой причиной; negative: копии внутри карточки нет — карточки в окне больше нет"),
    ("fold_starting_full",
     "",
     "(h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"line\" : \"?\"))(norm(m.nodeServerCardHtml(node, mk({ phase: \"starting\" }), { fold: true })))",
     "\"line\"",
     "positive: обычный запуск остаётся компактной строкой со спиннером"),
    ("fold_broken_red_line",
     "",
     "(h => { const win = h.slice(h.indexOf('<div class=\"cell-window')); return [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : \"?\"),"
     " (h.match(/<div class=\"(fold-row cell-row[^\"]*)\"/) || [])[1], /aria-checked=\"true\" data-node-cell-stop=/.test(h),"
     " win.indexOf(\"llama-err-block\") > 0 && win.indexOf(\"llama-err-block\") < win.indexOf('data-t=\"cell-window-tile\"'), ((win.match(/llama-err-raw\">(x+)</) || [])[1] || \"\").length,"
     " /cell-broken-error/.test(win)]; })(norm(m.nodeServerCardHtml(node, mk({ phase: \"broken\", status: { error: \"x\".repeat(200) } }), { fold: true })))",
     '["line", "fold-row cell-row running failed", true, false, 0, false]',
     "positive: сломанная (процесс жив, движок нет) — тоже красная строка; её переключатель ВКЛЮЧЁН и несёт ⏹ (процесс жив: выключить можно, запустить нельзя); "
     "окно открывается на причине целиком — первой во вкладке «Обзор» (200 знаков в видимой строке, не только в подсказке; строка состояния режет на 140), а строка состояния остаётся — на полосе статуса"),
    ("fold_crashed_full",
     "",
     "(h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : \"?\"))(norm(m.nodeServerCardHtml(node, mk({ phase: \"running\", crash: { count: 2, at: \"12:00\", reason: \"Xid 8\" } }), { fold: true })))",
     "\"card\"",
     "negative: работает, но падала — полная карточка со счётчиком падений"),
    ("fold_unreachable_word_folds_as_any_running",
     "",
     "(f => [f(mk({ phase: \"running\", reachable: false })), f(mk({ phase: \"running\" }))])((cell) => (h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : \"?\"))(norm(m.nodeServerCardHtml(node, cell, { fold: true }))))",
     "[\"line\",\"line\"]",
     "negative (2026-11-08): слово reachable=false ушло — ячейка слушает петлю своей машины, контроллер доходит через скаут; "
     "работающая с этим словом сворачивается, как любая работающая (до шага 7 — полная карточка с подсказкой про файрвол)"),
    ("fold_stop_switch_locked_spinning",
     "rc._pendingCellActions.set(\"c22001\", \"stop\");",
     "(h => [h.includes('disabled aria-busy=\"true\"'), h.includes('topology-spinner stopping-spinner'), h.includes('class=\"fr-knob\"')])(norm(m.nodeServerCardHtml(node, mk({ phase: \"running\" }), { fold: true })))",
     "[true,true,false]",
     "positive: компактный стоп блокирует повторный клик и крутит тумблер"),
    ("fold_pending_stop_full",
     "rc._pendingCellActions.set(\"c22001\", \"stop\");",
     "(h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"line\" : \"?\"))(norm(m.nodeServerCardHtml(node, mk({ phase: \"running\" }), { fold: true })))",
     "\"line\"",
     "positive: остановка сохраняет компактную строку со спиннером"),
    ("fold_pin_ignored",
     "cf.CARD_FOLD.pinned.add(\"c22001\");",
     "(h => [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : \"?\"), (h.match(/data-topology-llama-input/g) || []).length, h.indexOf(\"data-topology-llama-input\") > h.indexOf('data-t=\"cell-window\"'), h.includes(\"fold-row\"), h.includes('data-t=\"fold-unpin\"')])(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\" }), { fold: true })))",
     '["line", 1, true, true, false]',
     "negative: булавка, сохранённая в браузере до окна, у ячейки не рисуется — строка с ручкой каната, без ▴"),
    ("fold_full_lane",
     "cf.CARD_FOLD.densities = { cells: \"full\" };",
     "(h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : \"?\"))(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\" }), { fold: true })))",
     "\"card\"",
     "positive: лента «full» — полная карточка, как раньше"),

    ("fold_peek_not_for_cells",
     "cf.CARD_FOLD.peekKey = \"c22001\";",
     "norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\" }), { fold: true })).includes(\" peek\\\"\")",
     "false",
     "negative: всплытия у ячейки больше нет — чужой peekKey ей класс peek не ставит"),


    ("hide_off_shows",
     "",
     "(h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : h.startsWith(\"<span hidden\") ? \"hidden\" : \"?\"))(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\" }), { fold: true })))",
     "\"line\"",
     "positive: глаз не включён — стоящая стоит строкой, как была"),
    ("hide_on_marks_stopped",
     "cf.CARD_FOLD.hideIdle.add(\"h1\");",
     "norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\" }), { fold: true }))",
     '"<span hidden data-cell-hidden=\\"c22001\\" data-cell-hidden-by=\\"idle\\"></span>"',
     "positive: глаз машины включён — стоящая убрана, на её месте метка с именем ячейки и правилом (idle), без порта: без ручки "
     "каната, но не бесследно"),
    ("hide_on_keeps_what_matters",
     "cf.CARD_FOLD.hideIdle.add(\"h1\");",
     "[mk({ phase: \"running\" }), mk({ phase: \"error\" }), mk({ phase: \"stopped\", crash: { count: 1, at: \"12:00\", reason: \"Xid 8\" } })].map((c) => (h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : h.startsWith(\"<span hidden\") ? \"hidden\" : \"?\"))(norm(m.nodeServerCardHtml(node, c, { fold: true }))))",
     "[\"line\",\"line\",\"card\"]",
     "negative: работающая, в ошибке, падавшая — не прячутся; в ошибке теперь красная строка, не карточка (2026-10-17), но на виду"),
    ("hide_on_keeps_fresh_reserved",
     "cf.CARD_FOLD.hideIdle.add(\"h1\"); rc._newReservedCells.add(\"c22001\");",
     "(h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : h.startsWith(\"<span hidden\") ? \"hidden\" : \"?\"))(norm(m.nodeServerCardHtml(node, { cellId: \"c22001\", port: null, isSlot: true, phase: \"reserved\" }, { fold: true })))",
     "\"line\"",
     "negative: только что зарезервированная не прячется — с ней сейчас работают"),

    ("hide_is_per_machine",
     "cf.CARD_FOLD.hideIdle.add(\"h2\");",
     "(h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : h.startsWith(\"<span hidden\") ? \"hidden\" : \"?\"))(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\" }), { fold: true })))",
     "\"line\"",
     "negative: глаз другой машины эту не трогает"),
    ("hide_only_in_the_lane",
     "cf.CARD_FOLD.hideIdle.add(\"h1\");",
     "(h => (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : h.startsWith(\"<span hidden\") ? \"hidden\" : \"?\"))(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\" }))))",
     "\"card\"",
     "negative: без просьбы ленты (fold) карточка рисуется как есть — глаз живёт в ленте"),
    ("hide_lane_eye_and_count",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, servers: [mk({ phase: \"stopped\" }), { ...mk({ phase: \"running\" }), cellId: \"c22002\", port: 22002 }, { ...mk({ phase: \"stopped\" }), cellId: \"c22003\", port: null }] }] });",
     "[(h => [(h.match(/data-cell-eye=\"h1\"[^>]*aria-pressed=\"(true|false)\"/) || [])[1], (h.match(/<span class=\"node-eye-count\">(\\d+)</) || [])[1] ?? null, (h.match(/data-cell-hidden=/g) || []).length, (h.match(/data-fold-mode=\"line\"/g) || []).length])(m.nodesLaneHtml()), (cf.CARD_FOLD.hideIdle.add(\"h1\"), (h => [(h.match(/data-cell-eye=\"h1\"[^>]*aria-pressed=\"(true|false)\"/) || [])[1], (h.match(/<span class=\"node-eye-count\">(\\d+)</) || [])[1] ?? null, (h.match(/data-cell-hidden=/g) || []).length, (h.match(/data-fold-mode=\"line\"/g) || []).length])(m.nodesLaneHtml()))]",
     "[[\"false\",null,0,3],[\"true\",\"2\",2,1]]",
     "positive: глаз у списка машины; выключен — три строки, счётчика нет; включён — две стоящие убраны, глаз говорит «2», осталась работающая"),
    ("fold_window_no_address",
     "",
     "norm(m.nodeServerCardHtml({ ...node, ip: \"\" }, mk({ phase: \"stopped\" }), { fold: true })).includes(\"cwh-addr\")",
     "false",
     "negative: адреса ячейки в заголовке окна нет — ни «:22001», ни адреса машины под видом её адреса"),
    ("fold_reserved_line",
     "",
     "(h => [(h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : \"?\"), (h.match(/<div class=\"(fold-row cell-row[^\"]*)\"/) || [])[1], (h.match(/<span class=\"fr-name\">([^<]*)</) || [])[1], /class=\"fr-switch\" role=\"switch\" aria-checked=\"false\" disabled /.test(h)])(norm(m.nodeServerCardHtml(node, { cellId: \"c22001\", port: null, isSlot: true, phase: \"reserved\" }, { fold: true })))",
     "[\"line\",\"fold-row cell-row reserved\",\"Reserved assembly\",true]",
     "positive: зарезервированная без модели — строка со словом Reserved assembly, тумблер выключен и недоступен (сперва настроить)"),
    ("fold_vram_estimate_chip",
     "",
     "(h => (h.match(/<div class=\"fold-row[^>]*>.*?<\\/div>/) || [\"\"])[0].includes(\"≈16.2G\"))(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\", modelSizeBytes: 17394617958 }), { fold: true })))",
     "true",
     "positive: у стоящей в строке — тот же чип ≈VRAM, что у карточки"),
    ("fold_warn_stale_source",
     "",
     "(h => [(h.match(/<div class=\"fold-row[^>]*>.*?<\\/div>/) || [\"\"])[0].includes(\"fr-warn\"), (h.match(/data-fold-mode=\"([a-z]+)\"/) || [])[1] || (h.startsWith(\"<article\") ? \"card\" : \"?\")])(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\", cellMeta: { sourceState: \"stale\" } }), { fold: true })))",
     "[true,\"line\"]",
     "positive: устаревший исходник — строка остаётся строкой, но с ⚠"),
    ("fold_command_cell_name",
     "",
     "(h => (h.match(/<span class=\"fr-name\">([^<]*)</) || [])[1])(norm(m.nodeServerCardHtml(node, mk({ phase: \"stopped\", model: \"\", slotConfig: { CELL_KIND: \"command\", COMMAND: \"exec python3 tts.py\" } }), { fold: true })))",
     "\"python3 tts.py\"",
     "positive: командная сборка — в строке её команда без exec, как на карточке"),
    ("fold_lane_asks_for_folding",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, servers: [mk({ phase: \"stopped\" }), { ...mk({ phase: \"running\" }), cellId: \"c22002\", port: 22002 }] }] });",
     "[(m.nodesLaneHtml().match(/data-fold-mode=\"line\"/g) || []).length, (cf.CARD_FOLD.densities = { cells: \"full\" }, (m.nodesLaneHtml().match(/data-fold-mode=/g) || []).length), (m.nodesLaneHtml().match(/data-t=\"cell-card\"/g) || []).length]",
     "[2,0,2]",
     "positive: лента ячеек просит сворачивание — две тихие ячейки стоят строками; лента «full» — ни одной строки, те же две карточки"),
    # #651, #752: the launch command is the controller's, and it is asked for the one build whose Settings step stands on the page
    # (test_js_cell_settings.py command, command_order, command_gaps, command_asked). The board's drawing asks for nobody's: a machine has a hundred builds,
    # and to name the source of a word the controller goes over every field of a build.
    ("settings_command_is_asked_by_no_drawing",
     "",
     "await (async () => { const asked = () => globalThis.__fetchCalls.filter((c) => c.path === \"/api/llama-command-preview\").length, before = asked();"
     " const rows = [mk({ phase: \"stopped\", engineId: \"E1\" }), { ...mk({ phase: \"running\" }), cellId: \"c22002\" }]; st.setTopology({ ...st.topology, nodes: [{ ...node, servers: rows }] });"
     " m.nodesLaneHtml(); m.nodesLaneHtml(\"h1\"); const drawn = rows.map((row) => CW(drawDetails(node, row, { fold: true })).editor[0]);"
     " await new Promise((done) => { setTimeout(done, 20).ref?.(); }); return [drawn, asked() - before]; })()",
     '[["c22001","c22002"],0]',
     "negative: доска нарисована, и шаг «Настройки» двух сборок тоже — контроллер ни о чьей команде не спрошен: спрашивает шаг, который стоит на странице, "
     "и только о своей сборке (#651, #752)"),
    ("settings_tab_gets_the_build_s_values_from_the_board",
     "",
     "await (async () => { const cs = await import(pathToFileURL(process.env.JS_ROOT + \"/cell-settings.js\").href);"
     " const drawn = (extra) => { drawDetails(node, mk({ phase: \"stopped\", engineId: \"E1\", slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"a.gguf\" }, ...extra }),"
     " { fold: true }); const cell = cs.CELL_SETTINGS.cells.get(\"c22001\"); return cell ? cell.values : \"no cell\"; };"
     " return [drawn({ slotValues: { context: \"8192\" } }), drawn({ slotValues: [\"8192\"] }), drawn({})]; })()",
     '[{"context":"8192"},null,null]',
     "#651 шаг 5: вкладка «Настройки» получает значения сборки из строки доски (`slotValues`) вместе с её конфигом; negative: "
     "значения списком и сборка без значений — вкладка значений не держит (null)"),

    # ── the voice window's 🎙 on a cell's card (voice-talk.js TalkCell.buttonHtml) ──
    ('talk_button_running_voice_cell',
     'const TR = [{ id: "lfm-audio", talk: { modes: ["spoken-chat", "speech"], system: "", voices: {}, turns: 1 } }, { id: "llama-server", talk: { modes: ["heard-chat"], system: "", voices: {}, turns: 8 } }]; const TM = [{ id: "spoken-chat", takes: "voice", gives: ["voice", "text"], needsHearing: false }, { id: "speech", takes: "text", gives: ["voice"], needsHearing: false }, { id: "heard-chat", takes: "voice", gives: ["text"], needsHearing: true }]; st.setState({ config: {}, runners: TR, talkModes: TM, artifacts: [], models: [], paths: {} }); const TALK = (h) => { const row = (norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/) || [])[1] || ""; const on = row.match(/<button class="node-action-btn ok talk"[^>]*>/); if (on) { const a = (n) => (on[0].match(new RegExp(" " + n + \'="([^"]*)"\')) || [])[1] ?? null; return { t: a("data-t"), cell: a("data-cell-talk"), tId: a("data-t-id"), port: a("data-node-cell-port"), runner: a("data-cell-talk-runner"), hears: a("data-cell-talk-hears"), beforeDelete: row.indexOf("cell-talk") < row.lastIndexOf("⟦delete⟧") }; } const off = row.match(/<button class="node-action-btn muted" type="button" disabled title="([^"]*)">⟦audio⟧/); return off ? { off: off[1] } : null; };',
     'TALK(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "lfm-audio", MODEL_FILE: "LFM2.5-Audio-1.5B/LiquidAI/SAFETENSORS" } })))',
     '{"t": "cell-talk", "cell": "c22001", "tId": "c22001", "port": null, "runner": "lfm-audio", "hears": "", "beforeDelete": true}',
     'positive: a running cell of a runner that talks (2026-10-21) gets the ⟦audio⟧ in its control row, naming the cell by its id and its runner; '
     'negative (2026-11-08): no port on it — a cell holds one only while it runs, and the talk asks the controller by the id'),
    ('talk_button_stopped_voice_cell',
     'const TR = [{ id: "lfm-audio", talk: { modes: ["spoken-chat", "speech"], system: "", voices: {}, turns: 1 } }, { id: "llama-server", talk: { modes: ["heard-chat"], system: "", voices: {}, turns: 8 } }]; const TM = [{ id: "spoken-chat", takes: "voice", gives: ["voice", "text"], needsHearing: false }, { id: "speech", takes: "text", gives: ["voice"], needsHearing: false }, { id: "heard-chat", takes: "voice", gives: ["text"], needsHearing: true }]; st.setState({ config: {}, runners: TR, talkModes: TM, artifacts: [], models: [], paths: {} }); const TALK = (h) => { const row = (norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/) || [])[1] || ""; const on = row.match(/<button class="node-action-btn ok talk"[^>]*>/); if (on) { const a = (n) => (on[0].match(new RegExp(" " + n + \'="([^"]*)"\')) || [])[1] ?? null; return { t: a("data-t"), cell: a("data-cell-talk"), tId: a("data-t-id"), port: a("data-node-cell-port"), runner: a("data-cell-talk-runner"), hears: a("data-cell-talk-hears"), beforeDelete: row.indexOf("cell-talk") < row.lastIndexOf("⟦delete⟧") }; } const off = row.match(/<button class="node-action-btn muted" type="button" disabled title="([^"]*)">⟦audio⟧/); return off ? { off: off[1] } : null; };',
     'TALK(m.nodeServerCardHtml(node, mk({ phase: "stopped", slotConfig: { RUNNER: "lfm-audio", MODEL_FILE: "LFM2.5-Audio-1.5B/LiquidAI/SAFETENSORS" } })))',
     '{"off": "Start the assembly to talk to it"}',
     'negative: the same cell stopped: the ⟦audio⟧ shut, saying why, with nothing to press'),
    ('talk_llama_hears',
     'const TR = [{ id: "lfm-audio", talk: { modes: ["spoken-chat", "speech"], system: "", voices: {}, turns: 1 } }, { id: "llama-server", talk: { modes: ["heard-chat"], system: "", voices: {}, turns: 8 } }]; const TM = [{ id: "spoken-chat", takes: "voice", gives: ["voice", "text"], needsHearing: false }, { id: "speech", takes: "text", gives: ["voice"], needsHearing: false }, { id: "heard-chat", takes: "voice", gives: ["text"], needsHearing: true }]; st.setState({ config: {}, runners: TR, talkModes: TM, artifacts: [], models: [], paths: {} }); const TALK = (h) => { const row = (norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/) || [])[1] || ""; const on = row.match(/<button class="node-action-btn ok talk"[^>]*>/); if (on) { const a = (n) => (on[0].match(new RegExp(" " + n + \'="([^"]*)"\')) || [])[1] ?? null; return { t: a("data-t"), cell: a("data-cell-talk"), tId: a("data-t-id"), port: a("data-node-cell-port"), runner: a("data-cell-talk-runner"), hears: a("data-cell-talk-hears"), beforeDelete: row.indexOf("cell-talk") < row.lastIndexOf("⟦delete⟧") }; } const off = row.match(/<button class="node-action-btn muted" type="button" disabled title="([^"]*)">⟦audio⟧/); return off ? { off: off[1] } : null; };',
     'TALK(m.nodeServerCardHtml(node, mk({ phase: "running", modalities: { vision: false, audio: true } })))',
     '{"t": "cell-talk", "cell": "c22001", "tId": "c22001", "port": null, "runner": "llama-server", "hears": "true", "beforeDelete": true}',
     'positive: a llama.cpp cell whose server said it hears (/props modalities.audio) gets the ⟦audio⟧'),
    ('talk_llama_deaf',
     'const TR = [{ id: "lfm-audio", talk: { modes: ["spoken-chat", "speech"], system: "", voices: {}, turns: 1 } }, { id: "llama-server", talk: { modes: ["heard-chat"], system: "", voices: {}, turns: 8 } }]; const TM = [{ id: "spoken-chat", takes: "voice", gives: ["voice", "text"], needsHearing: false }, { id: "speech", takes: "text", gives: ["voice"], needsHearing: false }, { id: "heard-chat", takes: "voice", gives: ["text"], needsHearing: true }]; st.setState({ config: {}, runners: TR, talkModes: TM, artifacts: [], models: [], paths: {} }); const TALK = (h) => { const row = (norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/) || [])[1] || ""; const on = row.match(/<button class="node-action-btn ok talk"[^>]*>/); if (on) { const a = (n) => (on[0].match(new RegExp(" " + n + \'="([^"]*)"\')) || [])[1] ?? null; return { t: a("data-t"), cell: a("data-cell-talk"), tId: a("data-t-id"), port: a("data-node-cell-port"), runner: a("data-cell-talk-runner"), hears: a("data-cell-talk-hears"), beforeDelete: row.indexOf("cell-talk") < row.lastIndexOf("⟦delete⟧") }; } const off = row.match(/<button class="node-action-btn muted" type="button" disabled title="([^"]*)">⟦audio⟧/); return off ? { off: off[1] } : null; };',
     'TALK(m.nodeServerCardHtml(node, mk({ phase: "running", modalities: { vision: true, audio: false } })))',
     'null',
     'negative: a llama.cpp cell that said it does not hear gets none'),
    ('talk_llama_unsaid',
     'const TR = [{ id: "lfm-audio", talk: { modes: ["spoken-chat", "speech"], system: "", voices: {}, turns: 1 } }, { id: "llama-server", talk: { modes: ["heard-chat"], system: "", voices: {}, turns: 8 } }]; const TM = [{ id: "spoken-chat", takes: "voice", gives: ["voice", "text"], needsHearing: false }, { id: "speech", takes: "text", gives: ["voice"], needsHearing: false }, { id: "heard-chat", takes: "voice", gives: ["text"], needsHearing: true }]; st.setState({ config: {}, runners: TR, talkModes: TM, artifacts: [], models: [], paths: {} }); const TALK = (h) => { const row = (norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/) || [])[1] || ""; const on = row.match(/<button class="node-action-btn ok talk"[^>]*>/); if (on) { const a = (n) => (on[0].match(new RegExp(" " + n + \'="([^"]*)"\')) || [])[1] ?? null; return { t: a("data-t"), cell: a("data-cell-talk"), tId: a("data-t-id"), port: a("data-node-cell-port"), runner: a("data-cell-talk-runner"), hears: a("data-cell-talk-hears"), beforeDelete: row.indexOf("cell-talk") < row.lastIndexOf("⟦delete⟧") }; } const off = row.match(/<button class="node-action-btn muted" type="button" disabled title="([^"]*)">⟦audio⟧/); return off ? { off: off[1] } : null; };',
     'TALK(m.nodeServerCardHtml(node, mk({ phase: "running" })))',
     'null',
     'negative: a llama.cpp cell that said nothing of hearing gets none — not said is not yes'),
    ('talk_llama_stopped',
     'const TR = [{ id: "lfm-audio", talk: { modes: ["spoken-chat", "speech"], system: "", voices: {}, turns: 1 } }, { id: "llama-server", talk: { modes: ["heard-chat"], system: "", voices: {}, turns: 8 } }]; const TM = [{ id: "spoken-chat", takes: "voice", gives: ["voice", "text"], needsHearing: false }, { id: "speech", takes: "text", gives: ["voice"], needsHearing: false }, { id: "heard-chat", takes: "voice", gives: ["text"], needsHearing: true }]; st.setState({ config: {}, runners: TR, talkModes: TM, artifacts: [], models: [], paths: {} }); const TALK = (h) => { const row = (norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/) || [])[1] || ""; const on = row.match(/<button class="node-action-btn ok talk"[^>]*>/); if (on) { const a = (n) => (on[0].match(new RegExp(" " + n + \'="([^"]*)"\')) || [])[1] ?? null; return { t: a("data-t"), cell: a("data-cell-talk"), tId: a("data-t-id"), port: a("data-node-cell-port"), runner: a("data-cell-talk-runner"), hears: a("data-cell-talk-hears"), beforeDelete: row.indexOf("cell-talk") < row.lastIndexOf("⟦delete⟧") }; } const off = row.match(/<button class="node-action-btn muted" type="button" disabled title="([^"]*)">⟦audio⟧/); return off ? { off: off[1] } : null; };',
     'TALK(m.nodeServerCardHtml(node, mk({ phase: "stopped" })))',
     'null',
     'negative: a stopped llama.cpp cell gets no shut ⟦audio⟧ either: most of its models do not hear'),
    # ── the live window's 📞 on a cell's card (voice-live.js LiveCell.buttonHtml, 1.3.612) ──
    ('live_button_running_minicpm',
     'const TR = [{ id: "minicpm-omni", live: { protocol: "minicpm-omni" } }, { id: "qwen3-tts", talk: { modes: ["speech"], system: "", voices: {}, turns: 8, asksVoices: true, clone: true } }]; st.setState({ config: {}, runners: TR, talkModes: [{ id: "speech", takes: "text", gives: ["voice"], needsHearing: false }], artifacts: [], models: [], paths: {} }); const LIVE = (h) => { const row = (norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/) || [])[1] || ""; const on = row.match(/<button class="node-action-btn ok live"[^>]*>/); if (on) { const a = (n) => (on[0].match(new RegExp(" " + n + \'="([^"]*)"\')) || [])[1] ?? null; return { t: a("data-t"), cell: a("data-cell-live"), tId: a("data-t-id"), port: a("data-node-cell-port"), runner: a("data-cell-live-runner"), afterTalk: row.indexOf("cell-live") > row.indexOf("node-action-btn"), beforeDelete: row.indexOf("cell-live") < row.lastIndexOf("⟦delete⟧") }; } const off = row.match(/<button class="node-action-btn muted" type="button" disabled title="([^"]*)">⟦call⟧/); return off ? { off: off[1] } : null; };',
     'LIVE(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "minicpm-omni", MODEL_FILE: "MiniCPM-o-4_5-gguf/openbmb/Q4_K_M/MiniCPM-o-4_5-Q4_K_M.gguf" } })))',
     '{"t": "cell-live", "cell": "c22001", "tId": "c22001", "port": null, "runner": "minicpm-omni", "afterTalk": true, "beforeDelete": true}',
     'positive: a running cell of a runner that talks live gets ⟦call⟧ in its control row, naming the cell by its id and its runner; '
     'negative (2026-11-08): no port on it — the live socket is asked for by the cell (/api/cell-live?cell=)'),
    ('live_button_stopped_minicpm',
     'const TR = [{ id: "minicpm-omni", live: { protocol: "minicpm-omni" } }, { id: "qwen3-tts", talk: { modes: ["speech"], system: "", voices: {}, turns: 8, asksVoices: true, clone: true } }]; st.setState({ config: {}, runners: TR, talkModes: [{ id: "speech", takes: "text", gives: ["voice"], needsHearing: false }], artifacts: [], models: [], paths: {} }); const LIVE = (h) => { const row = (norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/) || [])[1] || ""; const on = row.match(/<button class="node-action-btn ok live"[^>]*>/); if (on) { const a = (n) => (on[0].match(new RegExp(" " + n + \'="([^"]*)"\')) || [])[1] ?? null; return { t: a("data-t"), cell: a("data-cell-live"), tId: a("data-t-id"), port: a("data-node-cell-port"), runner: a("data-cell-live-runner"), afterTalk: row.indexOf("cell-live") > row.indexOf("node-action-btn"), beforeDelete: row.indexOf("cell-live") < row.lastIndexOf("⟦delete⟧") }; } const off = row.match(/<button class="node-action-btn muted" type="button" disabled title="([^"]*)">⟦call⟧/); return off ? { off: off[1] } : null; };',
     'LIVE(m.nodeServerCardHtml(node, mk({ phase: "stopped", slotConfig: { RUNNER: "minicpm-omni", MODEL_FILE: "MiniCPM-o-4_5-gguf/openbmb/Q4_K_M/MiniCPM-o-4_5-Q4_K_M.gguf" } })))',
     json.dumps({"off": "Start the assembly to talk with it live"}),
     'negative: the same cell stopped: ⟦call⟧ shut, saying why'),
    ('live_button_not_for_tts',
     'const TR = [{ id: "minicpm-omni", live: { protocol: "minicpm-omni" } }, { id: "qwen3-tts", talk: { modes: ["speech"], system: "", voices: {}, turns: 8, asksVoices: true, clone: true } }]; st.setState({ config: {}, runners: TR, talkModes: [{ id: "speech", takes: "text", gives: ["voice"], needsHearing: false }], artifacts: [], models: [], paths: {} }); const LIVE = (h) => { const row = (norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/) || [])[1] || ""; const on = row.match(/<button class="node-action-btn ok live"[^>]*>/); if (on) { const a = (n) => (on[0].match(new RegExp(" " + n + \'="([^"]*)"\')) || [])[1] ?? null; return { t: a("data-t"), cell: a("data-cell-live"), tId: a("data-t-id"), port: a("data-node-cell-port"), runner: a("data-cell-live-runner"), afterTalk: row.indexOf("cell-live") > row.indexOf("node-action-btn"), beforeDelete: row.indexOf("cell-live") < row.lastIndexOf("⟦delete⟧") }; } const off = row.match(/<button class="node-action-btn muted" type="button" disabled title="([^"]*)">⟦call⟧/); return off ? { off: off[1] } : null; };',
     'LIVE(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "qwen3-tts", MODEL_FILE: "Qwen3-TTS-12Hz-1.7B-Base/Qwen/BF16" } })))',
     'null',
     'negative: a cell whose runner does not talk live gets no ⟦call⟧ (it has the voice window instead)'),
    ("machinepage_head",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [{ ...mk({ phase: \"running\" }), gpuMem: { 0: 2048 } }] }] });",
     "(h => [h.includes('class=\"node-card machine-page'), h.includes('data-machine-head'), h.includes('data-machine-map'), h.includes('data-machine-band'), h.includes('class=\"node-head\"'), h.includes('data-gpu-row'), h.includes('data-t=\"machine-side-activity\"'), h.includes('data-node-collapse'), h.includes('node-servers'), h.includes('node-servers-head'), h.includes('machine-grid'), !h.includes('data-t=\"node-caravan\"'), h.includes('class=\"node-body machine-cells\"')])(norm(m.nodesLaneHtml(\"h1\")))",
     "[true,true,true,true,false,false,true,false,true,false,true,true,true]",
     "positive: страница машины (1.3.630, колонка 1.3.636) — голова из частей: паспорт, полоса, карта памяти, справа колонка с диском и активностью; "
     "список ячеек остаётся (их окна); negative: ни старой шапки, ни строк GPU, ни свёртки, ни заголовка «Серверы» с полосами запуска; движки переехали "
     "на /engines (владелец, 2026-11-17) — полосы каравана на странице машины нет"),
    ("machinepage_side_parts",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [mk({ phase: \"stopped\" })] }] });",
     "(h => { const side = h.slice(h.indexOf('data-t=\"machine-side\"'), h.indexOf('</aside>', h.indexOf('data-t=\"machine-side\"'))); const at = (k) => side.indexOf(`data-t=\"machine-side-${k}\"`); return [!side.includes('data-t=\"machine-side-engines\"'), !side.includes('data-t=\"node-caravan\"'), !side.includes('data-t=\"machine-side-incidents\"'), !side.includes('machine-incidents'), at(\"disk\") > 0, at(\"disk\") < at(\"activity\"), at(\"ondemand\") === -1, !side.includes(\"Reading the groups\"), side.includes(\"The scout does not report its model cache\")];})(norm(m.nodesLaneHtml(\"h1\")))",
     "[true,true,true,true,true,true,true,true,true]",
     "В панели диска идут диск моделей и активность. Чтение групп не добавляет секцию. "
     "Если скаут не сообщил о кэше, раздел диска сообщает об этом. Движки и инциденты находятся на /engines."),
    ("machinepage_side_cache",
     "ui.latestSystemMonitor = { incidents: [{ kind: \"failed\", time: 1700000000 }, { kind: \"fallback_active\", time: 1700000000 }, { kind: \"failed\", time: 1600000000 }] }; st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, modelCache: { keep: 2, managedBytes: 2 ** 30 }, servers: [mk({ phase: \"stopped\" })] }] });",
     "(h => [h.includes('data-t=\"node-cache\" data-t-id=\"h1\"'), h.includes('machine-incidents'), h.includes(\"The scout does not report its model cache\"), h.includes('data-live-cachefigures'), /data-(?:cache-keep|cache-budget|disk-choose|disk-check)/.test(h)])(norm(m.nodesLaneHtml(\"h1\")))",
     "[true,false,false,true,false]",
     "кэш моделей скаут сообщил — его строка в колонке; negative: инциденты страница машины больше не рисует, даже когда монитор о них сказал — "
     "их блок на /engines (владелец, 2026-11-17)"),
    ("machinepage_no_incidents_block",
     "ui.latestSystemMonitor = { incidents: [] }; st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [mk({ phase: \"stopped\" })] }] });",
     "!norm(m.nodesLaneHtml(\"h1\")).includes('machine-incidents')",
     "true",
     "монитор ответил, инцидентов нет — страница машины их и не рисует: блок инцидентов на /engines (владелец, 2026-11-17)"),
    ("machinepage_side_stats",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, controllerMachine: true, servers: [mk({ phase: \"stopped\" })] }] });",
     "(h => { const side = h.slice(h.indexOf('data-t=\"machine-side\"'), h.indexOf('</aside>', h.indexOf('data-t=\"machine-side\"'))); return [side.includes('data-ctrl-stats-toggle'), side.includes('data-ctrl-server-stats'), h.indexOf('data-ctrl-stats-toggle') > h.indexOf('data-t=\"machine-side\"')]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[true,true,true]",
     "машина, на которой стоит контроллер: её статистика сервера с переключателем — в колонке, под активностью"),
    ("incidents_modal_ways_out",
     "globalThis.__fields = { incidentsModalOverlay: { hidden: false } };",
     "(() => { const mk = () => { const ls = []; return { dataset: {}, ls, addEventListener: (t, fn) => ls.push([t, fn]) }; };"
     " const close = mk(), overlay = mk();"
     " const doc = { getElementById: (id) => (id === 'incidentsModalClose' ? close : id === 'incidentsModalOverlay' ? overlay : null) };"
     " m.bindIncidentsModal(doc); m.bindIncidentsModal(doc);"
     " const fire = (el, target) => el.ls.forEach(([t, fn]) => t === 'click' && fn({ target }));"
     " fire(close, close); const afterX = globalThis.__fields.incidentsModalOverlay.hidden;"
     " globalThis.__fields.incidentsModalOverlay.hidden = false; fire(overlay, {}); const afterContent = globalThis.__fields.incidentsModalOverlay.hidden;"
     " fire(overlay, overlay); const afterBackdrop = globalThis.__fields.incidentsModalOverlay.hidden;"
     " return [close.ls.length, overlay.ls.length, afterX, afterContent, afterBackdrop]; })()",
     "[1,1,true,false,true]",
     "выходы модала инцидентов — один binder на доску и /engines (владелец, 2026-11-17): × закрывает, подложка закрывает; "
     "negative: клик по содержимому не закрывает, повторная привязка (доска зовёт binder на каждой перерисовке) не удваивает слушателей"),
    ("machinepage_main_board_unchanged",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [mk({ phase: \"running\" })] }] });",
     "(h => [h.includes('class=\"node-head\"'), h.includes('data-gpu-row'), h.includes('data-machine-head')])(norm(m.nodesLaneHtml()))",
     "[true,true,false]",
     "negative: без машины в адресе (все машины) — прежняя карточка: шапка и строки GPU, головы страницы нет"),
    ("machinepage_calls_size_a_build_on_values_by_its_roles",
     "st.setState({ ...st.state, runners: [" + _LLAMA_ROW + "] }); const srv = { cellId: \"c22001\", isSlot: true, phase: \"running\", requestsProcessing: 1,"
     " promptTps: 8, slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"a.gguf\", PARALLEL: \"4\", BATCH_SIZE: \"2048\", UBATCH_SIZE: \"512\","
     " roleWords: { parallel: \"2\", batch: \"1024\", ubatch: null } } };"
     " st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [srv] }] });",
     "(c => [c.slots, c.batchWords])(m.machineHeadOf({ ...node, online: true, servers: [srv] }).map.calls.get(\"c22001\"))",
     '[2,"×2 1024"]',
     "#651 шаг 5: строка вызова на странице машины читает размеры сборки на значениях по строке реестра её движка: 2 слота, пакет "
     "1024; negative: поля, что оставил перенос (4, 2048/512), не показаны"),
    ("machinepage_no_add_button",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [] }] }); rc._reservingCells.set(\"h1\", { startedAt: 1 });",
     "(h => [h.includes('data-t=\"machine-add\"'), h.includes(\"data-caravan-add\")])(norm(m.machineHeadOf({ ...node, online: true, servers: [] }).html()))",
     "[false,false]",
     "negative: кнопки «Добавить модель» в шапке страницы машины нет — она удалена вместе с визардом (issue #11), и при резерве тоже"),
    # ── the launch builder (machine-build.js): how a cell is laid, by its runner, for a cell of the list and a launch alike ──
    ("card_module_exports",
     "",
     '["CellWay", "LaidRow", "LaunchFacts"].filter(name => name in m)',
     "[]",
     "the board does not publish the cell name module's helpers"),
    ("cellway_rules",
     "",
     "[CellWay.how({ runner: \"llama-server\" }), CellWay.how({ runner: \"x\", engine: true }), CellWay.how({ runner: \"x\", cpu: true }),"
     " CellWay.how({ runner: \"x-share\", row: { vramPlan: { share: 0.5 } } }),"
     " CellWay.how({ runner: \"strata\", row: { vramPlan: { takesFree: true } } }), CellWay.how({ runner: \"whisper\" }), CellWay.how({ runner: \"vllm\" }),"
     " CellWay.family({ runner: \"llama-server\" }), CellWay.family({ runner: \"x-share\", row: { vramPlan: { share: 0.5 } } }), CellWay.family({ runner: \"whisper\" }),"
     " CellWay.family({ runner: \"x\", engine: true }), CellWay.family({ runner: \"vllm\" }),"
     " CellWay.onCard({ vramPlan: { takesFree: true } }), CellWay.onCard({})]",
     "[\"spread\",\"\",\"ram\",\"asks\",\"free\",\"card\",\"card\",\"llama\",\"share\",\"pinned\",\"\",\"pinned\",\"free\",\"card\"]",
     "как ячейка ложится по раннеру — одно правило для ячеек списка и собранного запуска; доля каждой карты и её семья — по правилу строки "
     "(vramPlan.share), а не по id (issue #417); negative: у ячейки движка — никак; id «vllm» без правила строки — обычная карта"),
    ("machinepage_launch_facts",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [] }] }); mmods.MACHINE_MODELS.picked = \"a\"; mb.MACHINE_BUILD.host = \"h1\"; mb.MACHINE_BUILD.model = \"a\"; mb.MACHINE_BUILD.picked = { engine: \"llama-server\", quant: \"a/x/Q4/a-Q4.gguf\", params: \"\" }; mb.MACHINE_BUILD.held = { engine: null, quant: { name: \"Q4\", sizeGb: 4 }, params: { fields: { CTX_SIZE: \"8192\" } } }; fixBuild();",
     "(() => { m.nodesLaneHtml(\"h1\"); const f = mh.MACHINE_PICK.cells.get(mb.MachineBuild.KEY) || {}; return [f.host, f.key, f.group, f.launch, f.virtual, f.listed, f.name, f.window, f.fit?.how, f.fit?.family, f.fit?.fields?.N_GPU_LAYERS !== undefined]; })()",
     "[\"h1\",\"new\",\"bench\",\"1\",true,\"\",\"a · Q4\",false,\"spread\",\"llama\",true]",
     "собранный запуск сказан карте как стоящая ячейка под ключом сборщика (MachineBuild.KEY — у него нет ни имени ячейки, ни порта, "
     "пока его Start не сделает ячейку): можно запустить, окна нет, ни одной строке списка не принадлежит, ложится по правилу своего движка"),
    ("machinepage_launch_ghost",
     "const roomy = { ...node, online: true, servers: [], gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0, memoryFreeMiB: 24576 }], cpu: { ram: { totalGb: 64, usedGb: 8 } } };"
     " st.setTopology({ ...st.topology, nodes: [roomy] }); mmods.MACHINE_MODELS.picked = \"a\"; mb.MACHINE_BUILD.host = \"h1\"; mb.MACHINE_BUILD.model = \"a\"; mb.MACHINE_BUILD.picked = { engine: \"llama-server\", quant: \"a/x/Q4/a-Q4.gguf\", params: \"\" }; mb.MACHINE_BUILD.held = { engine: null, quant: { name: \"Q4\", sizeGb: 4 }, params: { fields: { CTX_SIZE: \"8192\" } } }; fixBuild(); mh.MACHINE_PICK.cellId = mb.MachineBuild.KEY;",
     "[norm(m.nodesLaneHtml(\"h1\")).includes(\"ui-lane-blk--estimate\"), (mb.MACHINE_BUILD.reset(), norm(m.nodesLaneHtml(\"h1\")).includes(\"ui-lane-blk--estimate\"))]",
     "[true,false]",
     "собранный и выбранный — пунктир на полосах; negative: сборка пуста — пунктира нет"),
    ("machinepage_launch_other_machine",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [] }] }); mmods.MACHINE_MODELS.picked = \"a\"; mb.MACHINE_BUILD.host = \"h1\"; mb.MACHINE_BUILD.model = \"a\"; mb.MACHINE_BUILD.picked = { engine: \"llama-server\", quant: \"a/x/Q4/a-Q4.gguf\", params: \"\" }; mb.MACHINE_BUILD.held = { engine: null, quant: { name: \"Q4\", sizeGb: 4 }, params: { fields: { CTX_SIZE: \"8192\" } } }; fixBuild(); mb.MACHINE_BUILD.host = \"h2\";",
     "(() => { m.nodesLaneHtml(\"h1\"); return [mh.MACHINE_PICK.cells.has(mb.MachineBuild.KEY), m.machineHeadOf({ ...node, servers: [] }).map.launch]; })()",
     "[false,null]",
     "negative: запуск, собранный на другой машине, этой карте не сказан"),
    ("machinepage_launch_other_model",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [] }] }); mmods.MACHINE_MODELS.picked = \"a\"; mb.MACHINE_BUILD.host = \"h1\"; mb.MACHINE_BUILD.model = \"a\"; mb.MACHINE_BUILD.picked = { engine: \"llama-server\", quant: \"a/x/Q4/a-Q4.gguf\", params: \"\" }; mb.MACHINE_BUILD.held = { engine: null, quant: { name: \"Q4\", sizeGb: 4 }, params: { fields: { CTX_SIZE: \"8192\" } } }; fixBuild(); mmods.MACHINE_MODELS.picked = \"b\";",
     "(() => { m.nodesLaneHtml(\"h1\"); return [mh.MACHINE_PICK.cells.has(mb.MachineBuild.KEY), m.machineHeadOf({ ...node, servers: [] }).map.launch, mb.MACHINE_BUILD.server(), mb.MACHINE_BUILD.model]; })()",
     "[false,null,null,\"b\"]",
     "negative: в списке выбрана другая модель — запуск прежней отпущен до того, как карта его нарисует: ни сведений, ни пунктира"),
    ("machinepage_launch_and_a_cell_apart",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [mk({ cellId: \"c22077\", port: 22077, phase: \"starting\" })] }] }); mmods.MACHINE_MODELS.picked = \"a\"; mb.MACHINE_BUILD.host = \"h1\"; mb.MACHINE_BUILD.model = \"a\"; mb.MACHINE_BUILD.picked = { engine: \"llama-server\", quant: \"a/x/Q4/a-Q4.gguf\", params: \"\" }; mb.MACHINE_BUILD.held = { engine: null, quant: { name: \"Q4\", sizeGb: 4 }, params: { fields: { CTX_SIZE: \"8192\" } } }; fixBuild();",
     "(() => { m.nodesLaneHtml(\"h1\"); const f = mh.MACHINE_PICK.cells.get(mb.MachineBuild.KEY) || {}; return [f.virtual ?? null, mh.MACHINE_PICK.cells.get(\"c22077\")?.listed ?? null, [...mh.MACHINE_PICK.cells.keys()].sort()]; })()",
     "[true,\"a.gguf\",[\"c22077\",\"new\"]]",
     "сборка машины и собранный запуск — разные: запуск стоит под ключом сборщика, ячейка — под своим именем, и ни того, ни другого "
     "порт не называет (до 2026-11-08 ячейка на «порту запуска» прятала запуск: теперь у запуска порта нет, а ячейка держит свой лишь на прогон)"),
    ("machinepage_launch_keeps_its_plan",
     "mmods.MACHINE_MODELS.picked = \"a\"; mb.MACHINE_BUILD.host = \"h1\"; mb.MACHINE_BUILD.model = \"a\"; mb.MACHINE_BUILD.picked = { engine: \"llama-server\", quant: \"a/x/Q4/a-Q4.gguf\", params: \"\" }; mb.MACHINE_BUILD.held = { engine: null, quant: { name: \"Q4\", sizeGb: 4 }, params: { fields: { CTX_SIZE: \"8192\" } } }; fixBuild(); mp.MACHINE_PLAN.set(mb.MachineBuild.KEY, { how: \"spread\", fields: { DEVICE: \"CUDA0\" } });",
     "[(m.machineHeadOf({ ...node, servers: [] }), mp.MACHINE_PLAN.on), (mb.MACHINE_BUILD.reset(), m.machineHeadOf({ ...node, servers: [] }), mp.MACHINE_PLAN.on)]",
     "[true,false]",
     "план для собранного запуска переживает рисунок, пока запуск собран; negative: сборки нет — план ни о чём, снят"),
    # Issue #124: the head reads the machine as the board's stop hold leaves it (machinePageView): a cell whose stop is under way is "stopping",
    # holding what its card has not freed yet, after the topology already says "stopped".
    ("machinepage_reads_a_stop_under_way",
     "globalThis.__at = (used, row) => ({ ...node, online: true, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: used }],"
     " cpu: { ram: { totalGb: 64, usedGb: 8 } }, servers: [mk(row)] });"
     " st.setTopology({ ...st.topology, nodes: [globalThis.__at(2100, { phase: \"running\", pid: 7, gpuMem: { 0: 2048 } })] });",
     "(() => { const at = globalThis.__at; rc.CELL_STOP_HOLD.begin(\"c22001\"); const later = at(2100, { phase: \"stopped\" });"
     " const row = m.machinePageView(later).servers[0]; const head = m.machineHeadOf(later);"
     " const out = [row.phase, row.gpuMem, row.stopping.places, head.band.title(), head.map.lanes()[0].blocks.map((b) => [b.cellId || b.kind, b.freeing === true])];"
     " rc.CELL_STOP_HOLD.end(\"c22001\"); return [...out, m.machinePageView(later) === later, m.machineHeadOf(later).band.title()]; })()",
     "[\"stopping\",{\"0\":2048},[{\"cardIndex\":\"0\",\"ram\":false}],\"Stopping c22001 · running 0 of 1\",[[\"c22001\",true]],true,\"No assembly is running\"]",
     "issue #124: голова страницы читает машину так, как её оставляет стоп доски: топология уже «stopped», карта ещё держит 2 ГБ — ячейка "
     "«останавливается», её блок — её, с пометкой «освобождается», шапка — «Stopping»; negative: стопа нет — страница читает сам замер, "
     "тот же объект, и «No assembly is running»"),
    # Issue #652: an on-demand group starts the model again by itself after a Stop. The reports are the stand's (2026-12-22, a real controller and
    # scout): pid 18999 stopped, its card still full, pid 22083 on its way 2.4 s later, then up. The page is read after every reading of the
    # board, by the words a person sees on it: the head's band, the path, the power switch with whether it may be pressed, and the cell's card.
    ("machinepage_a_build_started_again_after_a_stop",
     "globalThis.__put = (used, row) => st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, lastSeen: globalThis.__beat = (globalThis.__beat || 0) + 5,"
     " gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: used }], cpu: { ram: { totalGb: 64, usedGb: 8 } }, servers: [mk(row)] }] });"
     " globalThis.__put(816, { phase: \"running\", pid: 18999, startedAt: 1797941877, gpuMem: { 0: 816 } });"
     " mb.MACHINE_BUILD.follow({ name: mmods.MACHINE_MODELS.picked }, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"power\");",
     r'''await (async () => {
       const text = (html) => String(html || "").replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();
       const said = (html, re) => text((html.match(re) || [])[1]) || null;
       const read = () => {
         const page = norm(m.nodesLaneHtml("h1")), card = norm(m.nodeServerCardHtml(st.topology.nodes[0], st.topology.nodes[0].servers[0]));
         const power = (page.match(/<button[^>]*data-t-id="c22001:power"[^>]*>/) || [""])[0];
         return [m.machineHeadOf(st.topology.nodes[0]).band.title(), said(page, /data-t="machine-build-phase"[^>]*>(.*?)<\/div>/),
           (power.match(/aria-label="([^"]*)"/) || [])[1] ?? null, !/ disabled| aria-disabled="true"/.test(power), said(card, /<div class="node-model-row2 model-status-line[^"]*">(.*?)<\/div>/)];
       };
       let report = () => {};
       const hold = { refresh: rc.CELL_STOP_HOLD.refresh, pause: rc.CELL_STOP_HOLD.pause };
       const landed = async () => { for (let i = 0; i < 40; i++) await Promise.resolve(); };
       try {
         Object.assign(rc.CELL_STOP_HOLD, { refresh: () => new Promise((done) => { report = done; }), pause: async () => {} });
         await rc.cellServiceAction("c22001", "stop"); await landed();
         const seen = [read()];
         for (const [used, row] of [[816, { phase: "running", pid: 18999, startedAt: 1797941877, gpuMem: { 0: 816 } }], [816, { phase: "stopped", pid: null }],
           [816, { phase: "starting", pid: 22083, startedAt: 1797941898, gpuMem: {} }], [1632, { phase: "running", pid: 22083, startedAt: 1797941898, gpuMem: { 0: 816 } }]]) {
           globalThis.__put(used, row); report(); await landed(); seen.push(read());
         }
         return seen;
       } finally { Object.assign(rc.CELL_STOP_HOLD, hold); rc.CELL_STOP_HOLD.stops.clear(); }
     })()''',
     json.dumps([["Stopping a.gguf · running 0 of 1", "Stopping it is letting its memory go", "Power: stopping…", False, "STOPPING…"]] * 3
                + [["Starting a.gguf · running 0 of 1", "Starting the start is being made", "Power: starting…", True, "starting"],
                   ["Assemblies running: 1 of 1", "Running", "Power: running", True, None]], ensure_ascii=False),
     "issue #652: сборку остановили, а группа «По запросу» запустила её снова. Пока процесс прежний и карта полна, шапка, путь, «Питание» и карточка сборки "
     "говорят «останавливается»; первое же чтение с новым процессом — «запускается», потом «работает», счёт верный, и «Питание» снова нажимается; "
     "negative: раньше слово и счёт «0 из 1» стояли 120 с над работающей моделью"),
    # Issue #652: the machine page opened by a link to an assembly that is not there, read as a person reads it, drawing after drawing: the state line
    # of the path, what stage stands beside it, which assembly the block shows, whether the path's first step may be pressed. The names in the link
    # and the machine's are anybody's words.
    ("machinepage_a_link_to_a_build_that_is_not_here",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", llamaConfig: true, artifacts: [\"llm-gguf\"] }], models: [{ kind: \"model\", path: \"a/x/Q4/a-Q4.gguf\", sizeGb: 4 }] });",
     r'''await (async () => {
       const { CELL_DETAILS: link } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-details-control.js").href);
       const was = globalThis.location, build = mb.MACHINE_BUILD;
       const text = (html) => String(html || "").replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();
       const draw = (ids, over = {}) => {
         st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, ...over, servers: ids.map((cellId) => mk({ cellId, phase: "stopped" })) }] });
         const page = norm(m.nodesLaneHtml("h1"));
         return [text((page.match(/data-t="machine-build-phase"[^>]*>(.*?)<\/div>/) || [])[1]), (page.match(/data-t="machine-build-stage" data-t-id="([a-z]*)"/) || [])[1],
           (page.match(/data-cell-details-live data-cell-id="([^"]*)"/) || [])[1] || null, !/data-build-step="model"[^>]* disabled/.test(page)];
       };
       const open = (cell) => { globalThis.location = { ...was, href: `http://localhost/machine?host=h1&cell=${encodeURIComponent(cell)}` };
         Object.assign(link, { arrived: false, sought: false }); Object.assign(build, { everPicked: false, absent: null }); build.inspect(""); mmods.MACHINE_MODELS.drop(); };
       try {
         open("cdead0001");
         const waits = [draw(["c22001"], { online: false, waiting: true }), draw(["c22001"], { online: false }), draw(["c22001"]), draw(["c22001", "cdead0001"])];
         open("cdead0001");
         const picks = [draw(["c22001"]), (mmods.MACHINE_MODELS.press("a"), draw(["c22001"])), (mmods.MACHINE_MODELS.press("a"), draw(["c22001"])), draw(["c22001", "cdead0001"])];
         open("<img src=x onerror=1>");
         draw(["c22001"], { name: "<b id=x>" });
         const page = m.nodesLaneHtml("h1");
         return { waits, picks, words: [page.includes("<img src=x"), page.includes("<b id=x>"), text((norm(page).match(/data-t="machine-build-phase"[^>]*>(.*?)<\/div>/) || [])[1])] };
       } finally { globalThis.location = was; Object.assign(link, { arrived: false, sought: false }); Object.assign(build, { everPicked: false, absent: null }); build.inspect(""); mmods.MACHINE_MODELS.drop(); }
     })()''',
     json.dumps({"waits": [["No model picked", "howto", None, False]] * 2
                 + [["No such assembly here Host has no assembly cdead0001. It may have been deleted.", "howto", None, False],
                    ["Stopped time not known · turn on “Power” to start it, or drag it onto another lane", "power", "cdead0001", True]],
                 "picks": [["No such assembly here Host has no assembly cdead0001. It may have been deleted.", "howto", None, False],
                           ["Building step 1 of 3 · choose an engine ID", "engine", None, True],
                           ["No model picked", "howto", None, False], ["No model picked", "howto", None, False]],
                 "words": [False, False, "No such assembly here &lt;b id=x&gt; has no assembly &lt;img src=x onerror=1&gt;. It may have been deleted."]}, ensure_ascii=False),
     "issue #652: ссылка на сборку, которой на машине нет. Машина не на связи или ещё не отчиталась — страница этого не знает и говорит «модель не выбрана»; "
     "машина ответила — «такой сборки здесь нет», остальное слева прежнее; сборка появилась, а никто ничего не выбирал — открылась; выбрали модель — слова ушли, "
     "выбор снят — не вернулись, и сборка, появившаяся позже, ничего не открывает; negative: имена из адреса и имя машины — только слова, тегов нет"),
    # Issue #142: the stopping cell's process gone between two reads — nvidia-smi names it nothing, so the controller lists it outside the
    # cells — while its card still holds its memory. The head, with the board's own owners (gpuOutsideOwners), draws it as the cell's block.
    ("machinepage_stop_keeps_nameless_memory",
     "globalThis.__at = (used, row, outside) => ({ ...node, online: true, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: used, outside }],"
     " cpu: { ram: { totalGb: 64, usedGb: 8 } }, servers: [mk(row)] });"
     " st.setTopology({ ...st.topology, nodes: [globalThis.__at(2100, { phase: \"running\", pid: 7, gpuMem: { 0: 2048 } }, [])] });",
     "(() => { const at = globalThis.__at; rc.CELL_STOP_HOLD.begin(\"c22001\");"
     " const later = at(2100, { phase: \"running\", pid: 7, gpuMem: {} }, [{ name: \"\", engine: \"\", mib: 1536 }]);"
     " const lanes = (n) => m.machineHeadOf(n).map.lanes()[0].blocks.map((b) => [b.cellId || b.kind, b.value, b.freeing === true]);"
     " const out = [lanes(later)]; rc.CELL_STOP_HOLD.end(\"c22001\"); return [...out, lanes(later)]; })()",
     "[[[\"c22001\",2048,true]],[[\"other\",1536,false],[\"other\",564,false]]]",
     "issue #142: процесс останавливаемой ушёл между двумя чтениями (nvidia-smi не называет его, контроллер кладёт его в «outside»), карта ещё "
     "держит 2 ГБ — голова с владельцами доски рисует их блоком ячейки «освобождается», без «других процессов»; negative: стопа нет — "
     "безымянные 1,5 ГБ и остаток — «другие процессы»"),
    # Issue #145: the stopping cell's row names no process (a stop ended between the report's card sample and its cell sample), while the
    # card's list still names the process holding the cell's memory — the controller lists it outside under its program's name. The head
    # draws it as the cell's block, not the program's; a row that still names its process keeps the named owner outside.
    ("machinepage_stop_keeps_named_memory",
     "globalThis.__at = (used, row, outside) => ({ ...node, online: true, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: used, outside }],"
     " cpu: { ram: { totalGb: 64, usedGb: 8 } }, servers: [mk(row)] });"
     " st.setTopology({ ...st.topology, nodes: [globalThis.__at(2355, { phase: \"running\", pid: 7, gpuMem: { 0: 2355 } }, [])] });",
     "(() => { const at = globalThis.__at; rc.CELL_STOP_HOLD.begin(\"c22001\");"
     " const gap = at(2355, { phase: \"running\", pid: 0, gpuMem: {} }, [{ name: \"llama-server\", engine: \"\", mib: 2355 }]);"
     " const keepPid = at(2355, { phase: \"running\", pid: 7, gpuMem: {} }, [{ name: \"llama-server\", engine: \"\", mib: 2355 }]);"
     " const lanes = (n) => m.machineHeadOf(n).map.lanes()[0].blocks.map((b) => [b.cellId || b.kind, b.name, b.value, b.freeing === true]);"
     " const out = [lanes(gap), lanes(keepPid)]; rc.CELL_STOP_HOLD.end(\"c22001\"); return [...out, lanes(gap)]; })()",
     "[[[\"c22001\",\"c22001\",2355,true]],[[\"other\",\"llama-server\",2355,false]],[[\"other\",\"llama-server\",2355,false]]]",
     "issue #145: строка останавливаемой больше не называет процесс (pid 0), а список карты ещё называет его держащим её 2,3 ГБ — голова "
     "рисует блок ячейки «c22001» «освобождается», не «llama-server»; negative: строка ещё называет свой процесс — названный чужой держит "
     "свой кусок под именем программы; стопа нет — тем более"),
    # ── variant В (1.3.632): a cell chosen on the machine's map — what its panel acts with comes from the builder ──
    ("machinepage_pick_facts",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [{ ...mk({ phase: \"running\" }), gpuMem: { 0: 2048 } }] }] }); mh.MACHINE_PICK.cellId = \"c22001\";"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"place\");",
     "(h => { const f = mh.MACHINE_PICK.cells.get(\"c22001\") || {}; const shown = (h.match(/<span class=\"fr-name\">([^<]*)<\\/span>/) || [])[1]; return [f.key, f.window, String(f.stop).startsWith('data-node-cell-stop=\"h1\" data-cell-id=\"c22001\"'), f.name === shown && !!shown, /data-cell-window-open=\"c22001\" data-t=\"machine-model-window\" data-t-id=\"c22001\"/.test(h), /data-node-cell-stop=\"h1\" data-cell-id=\"c22001\"[^>]*data-t=\"launch-safety-toggle\" data-t-id=\"c22001:power\"/.test(h) && !h.includes('data-t=\"machine-model-stop\"'), h.includes('data-machine-panel=\"c22001\" data-machine-own data-t=\"machine-pick\" data-t-id=\"c22001\">'), (h.match(/<button [^>]*data-machine-pick=\"c22001\" data-t=\"machine-map-block\" data-t-id=\"c22001\">/) || [\"\"])[0].includes('aria-label=\"' + f.fullName + ' · 2.0 GiB') && h.includes('data-t=\"machine-build\" data-t-id=\"c22001\" data-t-state=\"cell\"') && !h.includes(':22001'), f.fullName]; })(norm(m.nodesLaneHtml(\"h1\")))",
     '["c22001", true, true, true, false, true, true, true, "a.gguf"]',
     "positive: строитель страницы машины отдаёт строке ячейки ключ её окна, её «Остановить» (атрибуты переключателя строки) и короткое имя, что "
     "показывает строка; «Остановить» на странице — тумблер питания с теми же атрибутами (issue #87), negative: своей кнопки «Остановить» в окне нет; "
     "выбранная показана в блоке сборки своим путём (issue #104, этап 2), её узел «Место» — с последней строкой плана; на строке списка — подпись хранилища (fullName, issue #16: модель как лежит в хранилище — здесь файл a.gguf без папки и кванта), без «:22001»"),
    ("machinepage_pick_motion",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [{ ...mk({ phase: \"running\" }), gpuMem: { 0: 2048 } }, mk({ cellId: \"c22002\", port: null, phase: \"stopped\" })] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\");",
     "[(m.nodesLaneHtml(\"h1\"), [mh.MACHINE_PICK.cells.get(\"c22001\")?.motion, mh.MACHINE_PICK.cells.get(\"c22002\")?.motion]),"
     " (rc._stoppingCells.add(\"c22001\"), rc._pendingCellActions.set(\"c22002\", \"start\"), m.nodesLaneHtml(\"h1\"), [mh.MACHINE_PICK.cells.get(\"c22001\")?.motion, mh.MACHINE_PICK.cells.get(\"c22002\")?.motion, mh.MACHINE_PICK.cells.get(\"c22001\")?.stop])]",
     '[["", ""], ["stop", "start", ""]]',
     "issue #87: строитель страницы машины отдаёт строке ячейки слово доски о стопе или старте, которые топология ещё не сказала (motion строки): "
     "тумблер питания говорит «останавливается…», пока стоп держится (CellStopHold), и «запускается…» по старту; negative: ничего не просили — слова нет, "
     "а у останавливаемой нет и «Остановить»"),
    ("machinepage_pick_ctx",
     "mmods.MACHINE_MODELS.picked = \"a.gguf\"; st.setState({ ...st.state, runners: [{ id: \"llama-server\", tokenContext: true }, { id: \"whisper\" }] }); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [mk({ phase: \"stopped\", ctxMax: 32768, ctxTrained: 131072, slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"a.gguf\", CTX_SIZE: \"32768\" } }), mk({ cellId: \"c22002\", port: null, phase: \"stopped\", slotConfig: { RUNNER: \"whisper\", MODEL_FILE: \"w.bin\" } })] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"power\");",
     "(h => [mh.MACHINE_PICK.cells.get(\"c22001\")?.ctx, mh.MACHINE_PICK.cells.get(\"c22002\")?.ctx ?? null, CW(h).facts])(norm(m.nodesLaneHtml(\"h1\")))",
     '[{"set":32768,"max":131072,"served":false},null,{"state":["stopped",""]}]',
     "1.3.648: строитель страницы машины отдаёт строке ячейки контекст стоящей ячейки — заданный в её настройке и окно обучения модели; "
     "issue #134: стоящей сервер окна не говорил — served false; issue #676: в «Питании» у стоящей показателей нет, из фактов — одно "
     "«Состояние»; negative: у речи (whisper) контекста нет"),
    ("machinepage_pick_full_card",
     "cf.CARD_FOLD.densities = { cells: \"full\" }; st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [{ ...mk({ phase: \"running\" }), gpuMem: { 0: 2048 } }] }] }); mh.MACHINE_PICK.cellId = \"c22001\";"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspected = \"c22001\";",
     "[(h => [mh.MACHINE_PICK.cells.get(\"c22001\")?.window, h.includes(\"data-cell-window-open\"), h.includes('class=\"fold-slot cells-fold')])(norm(m.nodesLaneHtml(\"h1\"))), norm(m.nodesLaneHtml()).includes('class=\"fold-slot cells-fold')]",
     '[[true, false, true], false]',
     "страница машины сворачивает спокойную ячейку, даже когда лента доски «полностью» (1.3.634): строк у неё нет, и окно ячейки "
     "открывает панель; negative: на главной доске плотность «полностью» по-прежнему рисует полную карточку"),
    ("machinepage_trouble_gets_its_window",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [{ ...mk({ phase: \"running\", reachable: false }), gpuMem: { 0: 2048 } },"
     " { ...mk({ cellId: \"c22002\", port: 22002, phase: \"running\", crash: { count: 2, at: \"13:07\", reason: \"killed\", tail: \"\" } }), gpuMem: { 0: 2048 } }] }] });"
     " mh.MACHINE_PICK.cellId = \"c22001\";"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspected = \"c22001\";",
     "(h => { const cell = (port) => [mh.MACHINE_PICK.cells.get(port)?.window, h.includes(`data-cell-window-open=\"${port}\"`),"
     " h.includes(`data-fold-key=\"${port}\"`), new RegExp(`data-node-cell-stop=\"h1\" data-cell-id=\"${port}\"[^>]*data-t=\"launch-safety-toggle\" data-t-id=\"${port}:power\"`).test(h)];"
     " return [cell(\"c22001\"), cell(\"c22002\"), mh.MACHINE_PICK.cells.get(\"c22001\")?.unreachable, mh.MACHINE_PICK.cells.get(\"c22002\")?.crashed,"
     " h.includes('<article'), norm(m.nodesLaneHtml()).includes('data-fold-key=\"c22001\"')]; })(norm(m.nodesLaneHtml(\"h1\")))",
     '[[true, false, true, true], [true, false, true, false], null, 2, false, true]',
     "defect-history (2026-10-26): ячейка в беде — она падала и сторож скаута её поднял — на странице машины тоже окно, с кнопкой "
     "на панели (была полная карточка без окна: к вкладке Talk поднятой ячейки Strata не дойти); беду строитель отдаёт панели "
     "(crashed); negative (2026-11-08): слова «контроллер не достаёт» нет — ячейка слушает петлю своей машины, контроллер доходит "
     "через скаут; работающая с reachable=false на главной доске сворачивается, как любая работающая"),
    ("machinepage_hides_no_cell",
     "cf.CARD_FOLD.hideIdle.add(\"h1\"); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [mk({ phase: \"stopped\" })] }] });",
     "[(mh.MACHINE_PICK.cellId = \"c22001\", norm(m.nodesLaneHtml(\"h1\")).includes('data-cell-hidden=\"c22001\"')), (mh.MACHINE_PICK.cellId = \"\", norm(m.nodesLaneHtml(\"h1\")).includes('data-cell-hidden=\"c22001\"')), (mh.MACHINE_PICK.cellId = \"c22001\", norm(m.nodesLaneHtml()).includes('data-cell-hidden=\"c22001\"'))]",
     "[false,false,true]",
     "страница машины (1.3.634) не прячет глазом ни одной ячейки, выбрана она или нет: карта и список моделей показывают все, и окно каждой "
     "должно быть в странице; negative: на главной доске глаз прячет стоящую, как прятал"),
    ("machinepage_list_plain",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [mk({ phase: \"stopped\" })] }] });",
     "(h => [h.includes('node-cells-divider'), h.includes('data-cell-eye'), h.includes('data-t=\"cell-row\"'), h.includes('data-t=\"machine-models\"'), h.includes('class=\"fold-slot cells-fold')])(norm(m.nodesLaneHtml(\"h1\")))",
     "[false,false,true,true,true]",
     "список ячеек доски на странице машины — без разделителя, фильтров и глаза: ячейки на карте и в списке моделей; строки и окна в странице "
     "остаются (строки прячет machine.css, окна открываются оттуда)"),
    # ── variant В, part 2 (1.3.634): what the list of models draws of a stopped cell comes from the builder ──
    ("machinepage_bench_facts",
     "mmods.MACHINE_MODELS.picked = \"a.gguf\"; st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }], servers: [{ ...mk({ phase: \"stopped\" }), modelSizeBytes: 8 * 2 ** 30 }] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"place\");",
     "(h => { const f = mh.MACHINE_PICK.cells.get(\"c22001\") || {}; return [f.group, String(f.launch).startsWith('data-node-cell-launch=\"h1\" data-cell-id=\"c22001\"'), f.fit.how, f.fit.bytes / 2 ** 30, f.fit.source, f.fit.mode, f.jobs, h.includes('data-t=\"machine-map-config\" data-t-id=\"c22001\"'), h.includes('data-machine-bench-fit=\"c22001\" data-t-state=\"card\">fits on GPU 0</span>'), /data-node-cell-launch=\"h1\" data-cell-id=\"c22001\"[^>]*data-t=\"launch-safety-toggle\" data-t-id=\"c22001:power\"/.test(h) && !h.includes('data-t=\"machine-model-start\"')]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[\"bench\",true,\"spread\",8,\"files\",\"layer\",[\"llm\"],true,true,true]",
      "стоящая ячейка llama.cpp выбранной модели — остановленная готовая конфигурация в списке у стойки (вариант Б, 2026-11-08; issue #5): строитель отдаёт её «Запустить» (атрибуты кнопки "
      "карточки), способ «по картам», размер файлов, работу; узел «Место» её пути говорит, куда ляжет; запускает её тумблер питания (issue #87) — negative: своей кнопки «Запустить» в блоке нет"),
    ("machinepage_bench_split_mode_of_a_build_on_values",
     "st.setState({ ...st.state, runners: [" + _LLAMA_ROW + "] });"
     " const modeOf = (config) => { const srv = { ...mk({ phase: \"stopped\" }), slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"a.gguf\", ...config } };"
     " st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [srv] }] }); m.nodesLaneHtml(\"h1\");"
     " return mh.MACHINE_PICK.cells.get(\"c22001\")?.fit?.mode ?? null; };",
     "[modeOf({ SPLIT_MODE: \"layer\", roleWords: { \"gpu-split-mode\": \"tensor\" } }), modeOf({ SPLIT_MODE: \"tensor\", roleWords: { \"gpu-split-mode\": null } }),"
     " modeOf({ SPLIT_MODE: \"tensor\" })]",
     '["tensor","layer","tensor"]',
     "#651 шаг 5: стенд страницы машины раскладывает сборку на значениях по её режиму разделения из значений: tensor, хотя поле "
     "переноса SPLIT_MODE=layer; роль пуста — слои (layer), хотя поле переноса tensor; negative: сборка на полях — по своему полю"),
    # #158, #733: without a date the two copies show the same author. Their accessible names must still tell their histories apart.
    ("machinepage_last_stop",
     "mmods.MACHINE_MODELS.picked = \"a.gguf\"; st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }],"
     ' servers: [mk({ phase: "stopped", lastStop: { state: "known", at: 1794829320 } }), mk({ phase: "stopped", cellId: "c22002" }),'
     ' ...["c22003", "c22004"].map(cellId => mk({ phase: "stopped", cellId, slotConfig: { RUNNER: "llama-server", MODEL_FILE: "Ice/Lab/Q4/a.gguf" },'
     ' lastStop: cellId === "c22003" ? { state: "never" } : undefined }))] }] });',
     '(h => ["c22001", "c22002", "c22003", "c22004"].map(id => new BuildPick(h, id).stop()))(m.nodesLaneHtml("h1"))',
     json.dumps([
         [["c22001", "known", "1794829320", "Nov 16, 2026 · 11:42 AM"], "",
          "a.gguf · c22001 · Stopped · Nov 16, 2026 · 11:42 AM · Stopped since November 16, 2026 at 11:42 AM", None],
         [["c22002", "unknown", None, ""], "", "a.gguf · c22002 · Stopped · When it was last stopped is not known", None],
         [["c22003", "never", None, "Lab"], "", "Lab/Ice · Q4 · c22003 · Stopped · Lab · not started yet", "c22003"],
         [["c22004", "unknown", None, "Lab"], "", "Lab/Ice · Q4 · c22004 · Stopped · Lab · When it was last stopped is not known", "c22004"],
     ], ensure_ascii=False),
     "#158, #733, #737: строка показывает дату и время остановки. Без даты виден известный автор. "
     "У копий видны номера, а доступное имя отличает отсутствие сведений от отсутствия запусков. "
     "Слово «Stopped» справа не стоит (#737, замечание 9): его говорит доступное имя."),
    # Issue #156: the builder says which runner each cell starts with — the registry's id its start sends — and the machine's list draws the
    # mark of that engine from the registry's rows at the left of its row.
    ("machinepage_engine_mark",
     r'st.setState({ config: {}, runners: [{ id: "llama-server", icon: "🦙", labelKey: "runnerLlama", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true },'
     r' { id: "vllm", icon: "⚡", labelKey: "runnerVllm", modelField: "VLLM_MODEL" }], artifacts: [], models: [], paths: {} });'
     r' st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: ['
     r'{ ...mk({ phase: "running" }), gpuMem: { 0: 2048 } },'
     r' { ...mk({ phase: "stopped", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Q/x" } }), cellId: "c22002", port: null },'
     r' { ...mk({ phase: "stopped", slotConfig: { CELL_KIND: "command", COMMAND: "exec run" } }), cellId: "c22003", port: null },'
     r' { ...mk({ phase: "stopped", slotConfig: { RUNNER: "nonesuch", MODEL_FILE: "a.gguf" } }), cellId: "c22004", port: null }] }] });',
     '(h => [["c22001", "c22002", "c22003", "c22004"].map((p) => mh.MACHINE_PICK.cells.get(p)?.runnerId),'
     ' new BuildPick(h, "c22001").engine(), new BuildPick(h, "c22002").engine()])(m.nodesLaneHtml("h1"))',
     json.dumps([["llama-server", "vllm", "custom", "nonesuch"],
                 [["ui-legend-mark", "img", "llama.cpp", "llama.cpp", "c22001", "icon", "llama-server", "🦙"], "a.gguf"],
                 [["ui-legend-mark", "img", "vLLM", "vLLM", "c22002", "icon", "vllm", "⚡"], "a"]], ensure_ascii=False),
     "issue #156: строитель доски говорит, каким раннером стартует каждая ячейка (id реестра, тот, что шлёт её старт): llama.cpp, vLLM, "
     "команда — custom, раннер, которого реестр не знает, — как записан; в начале строки перед названием стоит значок движка из реестра "
     "с доступным именем и индикатором состояния (#733)"),
    ("machinepage_bench_rating",
     r'st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true }], artifacts: [], models: [], paths: {} });'
     r' const LAID = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/Hermes-4-70B-Q4_K_M.gguf";'
     r' st.setTopology({ ...st.topology, modelRatings: { "Hermes-4-70B-GGUF": -4, "Other-GGUF": 2 }, nodes: [{ ...node, online: true, servers: ['
     r'{ ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: LAID } }) },'
     r' { ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "Unrated-GGUF/a/Q4/u.gguf" } }), cellId: "c22002", port: null },'
     r' { ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "/home/u/" + LAID } }), cellId: "c22003", port: null }] }] });',
     "(h => [[\"c22001\", \"c22002\", \"c22003\"].map((p) => { const f = mh.MACHINE_PICK.cells.get(p); return [f?.model, f?.rating]; }),"
     " h.split('data-t=\"machine-models\"').map((part) => [...part.matchAll(/data-model-rate=\"(like|dislike)\" data-model-rate-for=\"([^\"]*)\"/g)].length),"
     " /aria-pressed=\"true\" data-model-rate=\"dislike\" data-model-rate-for=\"Hermes-4-70B-GGUF\"/.test(h), h.includes('data-t=\"model-mark-count\" data-t-state=\"dislike\" data-t-score=\"-4\">×4<')])(norm(m.nodesLaneHtml(\"h1\")))",
     json.dumps([[["Hermes-4-70B-GGUF", -4], ["Unrated-GGUF", 0], ["", 0]], [0, 4], True, True], ensure_ascii=False),
     "владелец, 2026-10-31 («лайки или дизлайки моделям на странице машины»): строитель отдаёт странице машины модель ячейки по её пути и оценку этой модели из topology.modelRatings (issue #180: число нажатий), "
     "и строка модели в списке рисует две кнопки с нажатой и её числом, больше нигде; negative: у модели без оценки её нет, а путь с чужого диска модели не называет: нет и кнопок"),
    # A model the library holds is shelved in it, not "outside" (issue #3): a vLLM GGUF file — by the models list's row (the
    # artifacts know folders only), a row of a package's table of models — by its folder the library's list holds (#440).
    ("machinepage_vllm_gguf_shelved",
     r'st.setState({ config: {}, runners: [{ id: "vllm", sharedPicker: "aim", modelField: "VLLM_MODEL" }], artifacts: [], models: [{ path: "Nemotron-GGUF/nvidia/default/N.gguf", kind: "model", sizeGb: 21.6 }], paths: {} });'
     r' st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: ['
     r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "/mnt/lib/Nemotron-GGUF/nvidia/default/N.gguf" } }) },'
     r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Nemotron-GGUF/nvidia/default/N.gguf" } }), cellId: "c22002", port: null },'
     r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3-8B" } }), cellId: "c22003", port: null }] }] });',
     '(h => ["c22001", "c22002", "c22003"].map((p) => { const f = mh.MACHINE_PICK.cells.get(p); return [f?.model, f?.quant, f?.listed]; }))(norm(m.nodesLaneHtml("h1")))',
     json.dumps([["Nemotron-GGUF", "default", "Nemotron-GGUF"], ["Nemotron-GGUF", "default", "Nemotron-GGUF"], ["", "", ""]], ensure_ascii=False),
     "issue #3: vLLM-ячейка с GGUF-файлом библиотеки — модель, сборка и имя для списка из строки списка моделей, и когда путь "
     "относительный, и когда это путь монтирования библиотеки на машине; negative: HF repo id, которого нет в списке, остаётся вне библиотеки"),
    ("machinepage_whisper_shelved",
     r'st.setState({ config: {}, runners: [{ id: "whisper", sharedPicker: "carrier", modelField: "WHISPER_MODEL" }, { id: "translate", sharedPicker: "carrier", modelField: "TRANSLATE_MODEL" }],'
     r' artifacts: [{ path: "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default", name: "faster-whisper-large-v3-turbo", kind: "whisper", runner: "whisper", word: "large-v3-turbo" },'
     r' { path: "nllb-200-3.3B/facebook/default", name: "nllb-200-3.3B", kind: "translate", runner: "translate", word: "facebook/nllb-200-3.3B" }],'
     r' models: [], onDisk: { whisper: ["large-v3-turbo", "small"], translate: ["facebook/nllb-200-3.3B"] }, whisperOnDisk: ["large-v3-turbo", "small"], paths: {} });'
     r' st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: ['
     r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "whisper", WHISPER_MODEL: "large-v3-turbo" } }) },'
     r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "whisper", WHISPER_MODEL: "large-v3" } }), cellId: "c22002", port: null },'
     r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "translate", TRANSLATE_MODEL: "facebook/nllb-200-3.3B" } }), cellId: "c22003", port: null },'
     r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "whisper", WHISPER_MODEL: "small" } }), cellId: "c22004", port: null }] }] });',
     '(h => ["c22001", "c22002", "c22003", "c22004"].map((p) => { const f = mh.MACHINE_PICK.cells.get(p); return [f?.model, f?.quant, f?.listed]; }))(norm(m.nodesLaneHtml("h1")))',
     json.dumps([["faster-whisper-large-v3-turbo", "", "faster-whisper-large-v3-turbo"], ["", "", ""], ["nllb-200-3.3B", "", "nllb-200-3.3B"], ["", "", ""]],
                ensure_ascii=False),
     "issue #3, #440: ячейка движка с таблицей моделей — whisper и NLLB одним правилом — в списке под папкой строки своей таблицы, "
     "которую держит список библиотеки (раньше NLLB не было в списке вовсе); negative: размер, папки которого в списке нет («large-v3»), "
     "остаётся вне библиотеки, и старые слова whisperOnDisk («small») папку больше не подставляют: папка кэша прежних лет («whisper») "
     "не строка списка с #436"),
    # An assembly with no file names no model: nothing is invented for it. A mark of a default cell an older controller left changes that
    # in nothing — the page has no rule of a default cell any more (2026-11-07).
    ("machinepage_old_default_mark_names_nothing",
     'st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: ['
     ' { ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server" }, defaultFor: "Zeta-GGUF" }) },'
     ' { ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server" } }), cellId: "c22002", port: null }] }] });',
     '(h => ["c22001", "c22002"].map((p) => { const f = mh.MACHINE_PICK.cells.get(p); return [f?.model, f?.quant, f?.listed, "defaultFor" in (f || {})]; }))(norm(m.nodesLaneHtml("h1")))',
     "[[\"\", \"\", \"\", false], [\"\", \"\", \"\", false]]",
     "positive: ячейка без файла модели не называет; negative: старая метка дефолтной ячейки не делает из папки модель"),
    ("machinepage_bench_repo",
     r'st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true },'
     r' { id: "vllm", sharedPicker: "aim", modelField: "VLLM_MODEL" }], artifacts: [], models: [], paths: {} });'
     r' const LAID = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/Hermes-4-70B-Q4_K_M.gguf";'
     r' st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: ['
     r'{ ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: LAID } }) },'
     r' { ...mk({ phase: "stopped" }), cellId: "c22002", port: null },'
     r' { ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "/home/u/" + LAID } }), cellId: "c22003", port: null },'
     r' { ...mk({ phase: "stopped", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3-8B", MODEL_FILE: LAID } }), cellId: "c22004", port: null },'
     r' { ...mk({ phase: "reserved", slotConfig: { RUNNER: "llama-server", MODEL_FILE: LAID } }), cellId: "c22005", port: null }] }] });',
     "(h => [[\"c22001\", \"c22002\", \"c22003\", \"c22004\", \"c22005\"].map((p) => mh.MACHINE_PICK.cells.get(p)?.repo),"
     " (h.match(/data-t=\"machine-model-repo\" data-t-id=\"([^\"]+)\" title=\"([^\"]*)\">([^<]*)</g) || [])])(norm(m.nodesLaneHtml(\"h1\")))",
     json.dumps([["lmstudio-community/Hermes-4-70B-GGUF", "", "", "", ""],
                 ['data-t="machine-model-repo" data-t-id="Hermes-4-70B-GGUF" title="lmstudio-community/Hermes-4-70B-GGUF">lmstudio-community/<']],
                ensure_ascii=False),
     "1.3.677 (владелец, 2026-10-27: «на ячейках самих мелким текстом — ISTA-DASLab и Qwen3.8-Flash-Next-GSQ-RCO-Coder-GGUF»): "
     "строитель отдаёт странице машины репозиторий модели по тому же пути, что ссылка окна на /hf, и строка модели пишет его под именем; "
     "negative: файл не по раскладке, путь диска машины, vLLM (его модель — не из библиотеки, хоть поле файла и заполнено), "
     "порт без модели — репозитория нет, автор не угадан"),
     # The model's storage signature (issue #16, the owner: «производитель/модель … еще и квант пиши»): the builder computes it once into the
     # cell's facts, and every display label of the machine's page reads it. Absence is left out, never guessed.
     ("machinepage_storage_signature",
      r'st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true },'
      r' { id: "vllm", sharedPicker: "aim", modelField: "VLLM_MODEL" }], artifacts: [], models: [], paths: {} });'
      r' const LAID = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/Hermes-4-70B-Q4_K_M.gguf";'
      r' st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: ['
      r'{ ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: LAID } }) },'
      r' { ...mk({ phase: "stopped" }), cellId: "c22002", port: null },'
      r' { ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "/home/u/" + LAID } }), cellId: "c22003", port: null },'
      r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3-8B", MODEL_FILE: LAID } }), cellId: "c22004", port: null },'
      r' { ...mk({ phase: "reserved", slotConfig: { RUNNER: "llama-server", MODEL_FILE: LAID } }), cellId: "c22005", port: null }] }] });',
      '(h => ["c22001", "c22002", "c22003", "c22004", "c22005"].map((p) => { const f = mh.MACHINE_PICK.cells.get(p); return [f?.fullName, f?.fullBase]; }))(norm(m.nodesLaneHtml("h1")))',
      json.dumps([["lmstudio-community/Hermes-4-70B-GGUF · Q4_K_M", "lmstudio-community/Hermes-4-70B-GGUF"],
                  ["a.gguf", "a.gguf"], ["a", "a"], ["Qwen3-8B", "Qwen3-8B"], ["Reserved assembly", "Reserved assembly"]], ensure_ascii=False),
      "issue #16: подпись хранилища — производитель/модель · квант, как модель лежит в библиотеке (fullName и её основа fullBase). "
      "negative: файл прямо в библиотеке — его имя без кванта и автора; путь диска машины — не библиотеки, показанное имя; vLLM HF id — "
      "своё имя, автор и квант не выдуманы; ячейка без модели — её слово «Reserved assembly», а не папка из поля файла"),
     # Issue #102: the questions of a stop, a delete and a start named one cell three ways. On a machine's page the name the cell's buttons
     # carry (data-node-cell-model, what CellButton asks by) is the name that page shows — its storage signature; on the board, the card's own.
     ("machinepage_asked_name",
      r'const LAID = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/Hermes-4-70B-Q4_K_M.gguf";'
      r' st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true }], artifacts: [],'
      r' models: [{ path: LAID, kind: "model", sizeGb: 40 }], paths: {} });'
      r' st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: ['
      r'{ ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: LAID } }) },'
      r' { ...mk({ phase: "running", slotConfig: { RUNNER: "llama-server", MODEL_FILE: LAID } }), cellId: "c22002", port: 22002 },'
      r' { ...mk({ phase: "reserved", slotConfig: { RUNNER: "llama-server" } }), cellId: "c22005", port: null }] }] });',
      '(h => { const f = (p) => mh.MACHINE_PICK.cells.get(p) || {}; const said = (s) => (String(s || "").match(/data-node-cell-model="([^"]*)"/) || [0, null])[1];'
      ' const board = norm(m.nodeServerCardHtml(st.topology.nodes[0], st.topology.nodes[0].servers[0], {}));'
      ' return [f("c22001").launch.includes(`data-node-cell-word="${LAID}"`), said(f("c22001").launch), said(f("c22001").details?.moreHtml()), said(f("c22002").stop), said(f("c22005").details?.moreHtml()),'
      ' [...board.matchAll(/data-node-cell-model="([^"]*)"/g)].map((x) => x[1])]; })(norm(m.nodesLaneHtml("h1")))',
      json.dumps([True, "lmstudio-community/Hermes-4-70B-GGUF · Q4_K_M", "lmstudio-community/Hermes-4-70B-GGUF · Q4_K_M",
                  "lmstudio-community/Hermes-4-70B-GGUF · Q4_K_M", "a", ["a", "a"]], ensure_ascii=False),
      "issue #102: на странице машины старт, удаление (⋯ окна) и стоп ячейки спрашивают её именем, которым её показывает страница — подписью "
      "хранилища (производитель/модель · квант); negative: на доске те же кнопки — именем карточки («a»), как и было; ячейка без модели "
      "(reserved) — именем карточки, а не словом-заглушкой «Reserved assembly», которым её зовёт страница"),
     ("missing_file_no_start",
      r'st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true },'
      r' { id: "vllm", sharedPicker: "aim", modelField: "VLLM_MODEL" }], artifacts: [], paths: {},'
      r' models: [{ path: "a.gguf", kind: "model", sizeGb: 4 }, { path: "D/u/Q8_K_XL/d-00001-of-00009.gguf", kind: "model", sizeGb: 0.01, parts: 9, partsFound: 1 }] });'
      r' const play = (extra) => { const h = norm(m.nodeServerCardHtml(node, mk(extra))); const b = (h.match(/<button class="node-action-btn [a-z]+" type="button"[^>]*>⟦start⟧/) || [""])[0];'
      r' return [b.includes("data-node-cell-launch"), (b.match(/title="([^"]*)"/) || [0, null])[1]]; };'
      r' const gone = { RUNNER: "llama-server", MODEL_FILE: "G/o/Q4_0/gone-Q4_0.gguf" };',
      '[play({ phase: "stopped" }), play({ phase: "stopped", slotConfig: gone }), play({ phase: "error", slotConfig: gone }),'
      ' play({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "D/u/Q8_K_XL/d-00001-of-00009.gguf" } }),'
      ' play({ phase: "running", slotConfig: gone }), play({ phase: "stopped", slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3-8B" } }),'
      ' (st.setState({ ...st.state, models: undefined }), play({ phase: "stopped", slotConfig: gone }))]',
      json.dumps([[True, "Start server"], [False, "the library has no file of this model — fetch it on /hf first"],
                  [False, "the library has no file of this model — fetch it on /hf first"],
                  [False, "1 of 9 parts in the library — fetch the rest on /hf first"], [False, "Server not stopped"], [True, "Start server"],
                  [True, "Start server"]], ensure_ascii=False),
      "issue #149: ячейка, файла модели которой нет в библиотеке, — без ▶, и он говорит почему (ответ одного правила библиотеки, "
      "MachineModels.lack — вердикт шага «Квант» из #136): остановленная и упавшая; недокачанная — сколько частей; negative: файл в "
      "библиотеке — ▶ как был; работающая — «не остановлена», а не слова о файле; vLLM по своему имени и библиотека, ещё не прочитанная, — "
      "ничего не запрещают по догадке"),
     # Issue #167: the same for a model that loads with its own Python code (issue #154) — the controller refused such a start before the
     # scout was asked, and the operator got its English sentence in a toast. The card's ▶ asks the page's copy of that rule once, here.
     ("own_code_no_start",
      r'st.setState({ config: {}, runners: [{ id: "vllm", sharedPicker: "aim", modelField: "VLLM_MODEL",'
      r' paramCarriers: { "trust-model-code": { fields: ["TRUST_REMOTE_CODE"] } }, roleFields: { "trust-model-code": ["TRUST_REMOTE_CODE"] } }],'
      r' artifacts: [{ path: "M/o/AWQ", kind: "safetensors", name: "MiniCPM", customCode: true },'
      r' { path: "M/o/BF16", kind: "safetensors", name: "MiniCPM", customCode: false }], models: [], paths: { modelsDir: "/srv/models" } });'
      r' const vllm = (model, trust) => ({ RUNNER: "vllm", VLLM_MODEL: model, ...(trust ? { TRUST_REMOTE_CODE: trust } : {}) });'
      r' const play = (extra) => { const h = norm(m.nodeServerCardHtml(node, mk(extra)));'
      r' const b = (h.match(/<button class="node-action-btn [a-z]+" type="button"[^>]*>⟦start⟧/) || [""])[0];'
      r' return [b.includes("data-node-cell-launch"), (b.match(/title="([^"]*)"/) || [0, null])[1]]; };',
      '[play({ phase: "stopped", slotConfig: vllm("M/o/AWQ") }), play({ phase: "error", slotConfig: vllm("M/o/AWQ") }),'
      ' play({ phase: "stopped", slotConfig: vllm("M/o/AWQ", "1") }), play({ phase: "stopped", slotConfig: vllm("M/o/BF16") }),'
      ' play({ phase: "stopped", slotConfig: vllm("nvidia/Qwen3.6-27B-NVFP4") }),'
      ' play({ phase: "stopped", slotConfig: vllm("/srv/models/M/o/AWQ") }), play({ phase: "running", slotConfig: vllm("M/o/AWQ") })]',
      json.dumps([[False, esc(en("startCodeRefused", model="a", field="TRUST_REMOTE_CODE"))],
                  [False, esc(en("startCodeRefused", model="a", field="TRUST_REMOTE_CODE"))],
                  [True, "Start server"], [True, "Start server"], [True, "Start server"],
                  [False, esc(en("startCodeRefused", model="a", field="TRUST_REMOTE_CODE"))],
                  [False, "Server not stopped"]], ensure_ascii=False),
      "issue #167: сборка vLLM, чья модель грузится своим кодом на Python (auto_map) и которой сборка не доверяет, — без ▶, и его hover говорит "
      "эти слова по-языку страницы, с моделью и полем доверия (то же слово, что и в отказе контроллера: rules::AppError::said); negative: "
      "доверие включено, модель своего кода не требует, HF repo id (не файл библиотеки — не знаю, и ничего не запрещаю) — ▶ как был; "
      "путь под каталогом моделей — та же строка; работающая — «не остановлена», а не слова про код"),
     # Issue #170: the file the library has never heard of, while the machine that holds the cell keeps it — the start the rule withholds for a file
     # that is nowhere belongs to a file that lies in the machine's own cache, and the machine says which names it holds.
     ("machine_copy_starts",
      r'st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true }], artifacts: [], paths: {},'
      r' models: [{ path: "a.gguf", kind: "model", sizeGb: 4 }] });'
      r' const gone = { RUNNER: "llama-server", MODEL_FILE: "G/o/Q4_0/gone-Q4_0.gguf" };'
      r' const play = (cache, cacheModels = true) => { const h = norm(m.nodeServerCardHtml({ ...node, online: true, modelCache: cache },'
      r' mk({ phase: "stopped", slotConfig: gone, cacheModels })));'
      r' const b = (h.match(/<button class="node-action-btn [a-z]+" type="button"[^>]*>⟦start⟧/) || [""])[0];'
      r' return [b.includes("data-node-cell-launch"), (b.match(/title="([^"]*)"/) || [0, null])[1]]; };'
      r' const has = (copies, off = false) => ({ copies: { files: ["G/o/Q4_0/gone-Q4_0.gguf"], ...copies }, off });',
      '[play(has({})), play({ copies: { files: ["G/o/Q4_0"] }, off: false }), play(has({ more: true })), play(has({}, true)),'
      ' play(has({}), false), play(undefined), play({ copies: { files: ["other.gguf"] }, off: false })]',
      json.dumps([[True, "Start server · no copy in the library — this machine starts from its own copy"],
                  [True, "Start server · no copy in the library — this machine starts from its own copy"],
                  [False, "the library has no file of this model — fetch it on /hf first"],
                  [False, "the library has no file of this model — fetch it on /hf first"],
                  [False, "the library has no file of this model — fetch it on /hf first"],
                  [False, "the library has no file of this model — fetch it on /hf first"],
                  [False, "the library has no file of this model — fetch it on /hf first"]], ensure_ascii=False),
      "issue #170: файла модели нет в библиотеке, а копия лежит на машине, которая держит ячейку, — ▶ есть и в hover говорит, откуда модель (скаут "
      "запускает со своей копии, а не идёт в библиотеку); папка, принесённая целиком, отвечает за то, что под ней; negative: список, который не влез в доклад "
      "(more), машина с выключенным кэшем, "
      "ячейка, читающая модели по сети, скаут без слова о кэше и чужое имя в списке — ▶ нет, как и было"),
     ("cut_short_no_start",
      r'st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true }], artifacts: [], paths: {},'
      r' models: [{ path: "cut.gguf", kind: "model", sizeGb: 1.1, ggufMeta: { fits: false } }, { path: "fit.gguf", kind: "model", sizeGb: 4, ggufMeta: { fits: true } },'
      r' { path: "unread.gguf", kind: "model", sizeGb: 4, ggufMeta: {} }] });'
      r' const play = (file) => { const h = norm(m.nodeServerCardHtml(node, mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: file } })));'
      r' const b = (h.match(/<button class="node-action-btn [a-z]+" type="button"[^>]*>⟦start⟧/) || [""])[0];'
      r' return [b.includes("data-node-cell-launch"), (b.match(/title="([^"]*)"/) || [0, null])[1]]; };',
      '[play("cut.gguf"), play("fit.gguf"), play("unread.gguf")]',
      json.dumps([[False, "the file is cut short: tensors its header lists lie past its end — fetch it again on /hf"], [True, "Start server"],
                  [True, "Start server"]], ensure_ascii=False),
      "issue #155: ячейка, файл которой по заголовку обрезан, — без ▶, с причиной (тот же вердикт библиотеки, MachineModels.lack); negative: "
      "файл, чьи тензоры в нём, и файл, заголовок которого не прочитан (не проверен), — ▶ как был"),
     ("load_failed_start_asks",
      r'st.setState({ config: {}, runners: [{ id: "llama-server", labelKey: "runnerLlama", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true },'
      r' { id: "prism", labelKey: "runnerPrism", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true }], artifacts: [], paths: {},'
      r' models: [{ path: "tried.gguf", kind: "model", sizeGb: 1.1, ggufMeta: { fits: true } }, { path: "fine.gguf", kind: "model", sizeGb: 4 }] });'
      r' const failed = [{ file: "tried.gguf", runner: "llama-server", version: "version: 9947 (abc1234)", error: "wrong number of tensors",'
      r' line: "llama_model_load: error loading model: done_getting_tensors: wrong number of tensors", at: 1794830400 }];'
      r' const play = (file, runner = "llama-server", phase = "stopped") => { const h = norm(m.nodeServerCardHtml({ ...node, llamaBinaryVersion: "version: 9947 (abc1234)", loadFailures: failed },'
      r' mk({ phase, slotConfig: { RUNNER: runner, MODEL_FILE: file } })));'
      r' const b = (h.match(/<button class="node-action-btn [a-z]+" type="button"[^>]*>⟦start⟧/) || [""])[0];'
      r' return [b.includes("data-node-cell-launch"), (b.match(/data-node-cell-warn="([^"]*)"/) || [0, null])[1], (b.match(/title="([^"]*)"/) || [0, null])[1]]; };'
      r' const bare = norm(m.nodeServerCardHtml(node, mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "tried.gguf" } })));',
      '[play("tried.gguf"), play("tried.gguf", "llama-server", "error"), play("fine.gguf"), play("tried.gguf", "prism"), bare.includes("data-node-cell-warn")]',
      json.dumps([[True, "Last time this file did not load: wrong number of tensors (llama.cpp b9947, 11/16).",
                   "Start server · did not load last time: wrong number of tensors (llama.cpp b9947, 11/16). The log said: "
                   "“llama_model_load: error loading model: done_getting_tensors: wrong number of tensors”"],
                  [True, "Last time this file did not load: wrong number of tensors (llama.cpp b9947, 11/16).",
                   "Start server · did not load last time: wrong number of tensors (llama.cpp b9947, 11/16). The log said: "
                   "“llama_model_load: error loading model: done_getting_tensors: wrong number of tensors”"],
                  [True, None, "Start server"], [True, None, "Start server"], False], ensure_ascii=False),
      "issue #155, часть 2: ячейка, файл которой в прошлый раз не загрузился на этой машине с её движком (`loadFailures` машины), ▶ "
      "сохраняет — остановленная и упавшая, — а её запуск несёт ошибку, чтобы спросить один раз, и подсказка ▶ её называет; #429: с движком "
      "по его строке реестра и версией в работе — прежней сборкой llama.cpp по её номеру, как на значке; negative: "
      "другой файл, тот же файл на другом движке (PrismML) и машина, которая ничего не помнит, — ▶ как был, без вопроса об ошибке"),
     # Issue #429: the version a failed load names is the one the machine's chip of llama.cpp says — a version of its package in use, or,
     # with no version of the package there, its build of before —, so the card cannot say one version beside a chip that says another;
     # where the chip says no version in use (a chosen version lost, none in use, a choice unread) the words say the one the controller
     # kept the failure by.
     ("load_failed_names_the_chips_version",
      r'st.setState({ config: {}, runners: [{ id: "llama-server", labelKey: "runnerLlama", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true }],'
      r' artifacts: [], paths: {}, models: [{ path: "tried.gguf", kind: "model", sizeGb: 1.1, ggufMeta: { fits: true } }],'
      r' llamaCpp: { version: "version: 9947 (abc1234)", git: { head: "abc1234" } } });'
      r' const LINE = "version: 9947 (abc1234)";'
      r' const P = (use) => ({ "llama-server": { versions: ["b12854", "b13000"], use, pin: "b12854" } });'
      r' const at = (packages, version) => ({ ...node, llamaBinaryVersion: LINE, enginePackages: packages,'
      r' loadFailures: [{ file: "tried.gguf", runner: "llama-server", version, error: "wrong number of tensors", line: "x", at: 1794830400 }] });'
      r' const chip = (n) => (norm(m.llamaBuildChipHtml(n, {})).match(/class="llama-ver-chip[^"]*"[^>]*>([^<]*)/) || [])[1] ?? null;'
      r' const said = (n) => (norm(m.nodeServerCardHtml(n, mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "tried.gguf" } })))'
      r'.match(/data-node-cell-warn="[^"]*\(llama\.cpp ([^,]*), /) || [])[1] ?? null;'
      r' const both = (n) => [chip(n), said(n)];',
      '[both(at(P({ state: "pin", version: "b12854", chosen: null }), "b12854")), both(at(P({ state: "chosen", version: "b13000", chosen: "b13000" }), "b13000")),'
      ' both(at(P({ state: "none", version: null, chosen: null }), "b13000")), both(at({}, LINE)),'
      ' both(at(P({ state: "chosen", version: "b13000", chosen: "b13000" }), "b12854")),'
      ' both(at(P({ state: "missing", version: null, chosen: "b13100" }), "b12854")), both(at(P({ state: "unreadable", why: "x" }), "b12854"))]',
      json.dumps([["b12854", "b12854"], ["b13000", "b13000"], ["⟦warn⟧ b12854", "b13000"], ["b9947", "b9947"], ["b13000", "b13000"],
                  ["⟦warn⟧ b13100", "b12854"], ["?", "b12854"]], ensure_ascii=False),
      "issue #429: сбой загрузки называет ту версию, что на значке llama.cpp этой машины: версию пакета в работе (свою пакета или выбранную), "
      "а без версий пакета на машине — прежнюю сборку по номеру; запись и значок говорят разное — верна строка "
      "машины; negative: значок не называет версии в работе (выбранной нет целиком, ни одна не в работе, выбор не читается) — версия, по "
      "которой контроллер запомнил сбой"),
     ("missing_file_machine_page",
      r'st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true }], artifacts: [], paths: {},'
      r' models: [{ path: "a.gguf", kind: "model", sizeGb: 4 }] });'
      r' st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: ['
      r'{ ...mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "G/o/Q4_0/gone-Q4_0.gguf" } }) },'
      r' { ...mk({ phase: "stopped" }), cellId: "c22002", port: null }] }] });',
      '(h => { const f = (p) => mh.MACHINE_PICK.cells.get(p) || {};'
      ' return [f("c22001").lack, f("c22001").launch, f("c22001").playTitle, f("c22002").lack, !!f("c22002").launch]; })(norm(m.nodesLaneHtml("h1")))',
      json.dumps([{"state": "absent"}, "", "the library has no file of this model — fetch it on /hf first", None, True], ensure_ascii=False),
      "issue #149: на странице машины то же: ячейка несёт ответ библиотеки (`lack`), старта её строки нет, и его слова — почему; эти факты "
      "читают узел «Квант» и «Питание» сохранённой сборки; negative: ячейка, файл которой в библиотеке, — без вердикта, со стартом"),
     ("machinepage_launch_named_as_its_cell",
      r'st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true }, { id: "basalt", modelField: "MODEL_FILE" }], artifacts: [], models: [], paths: {} });'
      r' const LAID = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/Hermes-4-70B-Q4_K_M.gguf";'
      r' const of = (runner, file, name) => LaunchFacts.of({ host: "h1", runner, file, name, sizeGb: 0, fields: {} }, node);',
      '[of("llama-server", LAID, "Hermes-4-70B-GGUF · Q4_K_M").fullName, of("llama-server", LAID, "Hermes-4-70B-GGUF · Q4_K_M").listed,'
      ' of("llama-server", "a.gguf", "a").fullName, of("basalt", LAID, "Hermes · Q4_K_M").fullName, of("llama-server", "/home/u/x.gguf", "x").fullName]',
      json.dumps(["lmstudio-community/Hermes-4-70B-GGUF · Q4_K_M", "", "a.gguf", "Hermes · Q4_K_M", "x"], ensure_ascii=False),
      "issue #102: сборка, которой ещё нет, названа так, как страница назовёт сделанную ячейку (производитель/модель · квант из её файла), — "
      "этим именем её старт и спрашивает; negative: список моделей её не считает (listed пуст); файл прямо в библиотеке — его имя; раннер, "
      "чья ячейка не берёт модель из библиотеки, и путь диска машины — слова сборщика, автор и квант не выдуманы"),
     # Issue #100: a launch not pinned yet is laid where it fits best (machine-head.js CellFit.defaultCard); a kept cell where its pin says.
     ("machinepage_launch_picks_its_card",
      r'st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true }], artifacts: [], models: [], paths: {} });'
      r' st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: [{ ...mk({ phase: "stopped" }) }] }] });',
      '(h => [LaunchFacts.of({ host: "h1", runner: "llama-server", file: "a.gguf", name: "a", sizeGb: 1, fields: {} }, node).fit.pickCard,'
      ' mh.MACHINE_PICK.cells.get("c22001")?.fit?.pickCard, mh.MACHINE_PICK.cells.get("c22001")?.fit?.file])(norm(m.nodesLaneHtml("h1")))',
      json.dumps([True, False, "a.gguf"]),
      "issue #100: сборка, которой ещё нет, ложится по умолчанию туда, где влезает лучше (pickCard); negative: ячейка, которая есть, — нет: "
      "её старт пойдёт туда, куда велит её закреп; файл её модели строитель передаёт — по нему сборка узнаёт, где он работал"),
     ("machinepage_storage_signature_whisper",
      r'st.setState({ config: {}, runners: [{ id: "whisper", sharedPicker: "carrier", modelField: "WHISPER_MODEL" }],'
      r' artifacts: [{ path: "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default", name: "faster-whisper-large-v3-turbo", kind: "whisper", runner: "whisper", word: "large-v3-turbo" }],'
      r' models: [], onDisk: { whisper: ["large-v3-turbo", "small"] }, whisperOnDisk: ["large-v3-turbo", "small"], paths: {} });'
      r' st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, servers: ['
      r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "whisper", WHISPER_MODEL: "large-v3-turbo" } }) },'
      r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "whisper", WHISPER_MODEL: "large-v3" } }), cellId: "c22002", port: null },'
      r' { ...mk({ phase: "stopped", model: "", slotConfig: { RUNNER: "whisper", WHISPER_MODEL: "small" } }), cellId: "c22003", port: null }] }] });',
      '(h => ["c22001", "c22002", "c22003"].map((p) => { const f = mh.MACHINE_PICK.cells.get(p); return [f?.fullName, f?.listed]; }))(norm(m.nodesLaneHtml("h1")))',
      json.dumps([["mobiuslabsgmbh/faster-whisper-large-v3-turbo", "faster-whisper-large-v3-turbo"], ["large-v3", ""], ["small", ""]], ensure_ascii=False),
      "issue #16, #440: у размера whisper своя папка библиотеки (#437) — подпись хранилища, как у любой модели, — репозиторий, что "
      "называет папка; negative: размер, папки которого в списке библиотеки нет, — своё имя, и папка кэша прежних лет («whisper») его "
      "больше не подписывает"),
    ("machinepage_bench_exact",
     "mmods.MACHINE_MODELS.picked = \"a.gguf\"; st.setState({ ...st.state, config: { CTX_SIZE: \"8192\" }, models: [{ path: \"a.gguf\", sizeGb: 8, ggufMeta: { blockCount: 32, headCount: 32, headCountKv: 8, keyLength: 128, embeddingLength: 4096 } }] }); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }], servers: [{ ...mk({ phase: \"stopped\", slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"a.gguf\", CTX_SIZE: \"\", CACHE_TYPE_K: \"q8_0\", CACHE_TYPE_V: \"q8_0\", PARALLEL: \"1\", BATCH_SIZE: \"512\", UBATCH_SIZE: \"512\" } }), modelSizeBytes: 8 * 2 ** 30 }] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"place\");",
     "(h => { const f = mh.MACHINE_PICK.cells.get(\"c22001\")?.fit || {}; return [f.how, f.source, Math.round(f.bytes / 2 ** 30 * 1000) / 1000, f.model?.layers, h.includes('≈8.9 GiB with the cache'), h.includes('data-machine-bench-fit=\"c22001\" data-t-state=\"card\">fits on GPU 0</span>')]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[\"plan\",\"plan\",8.859,32,true,true]",
     "модель ячейки есть в библиотеке с заголовком — строитель отдаёт её строке точный план: 8 ГБ весов, 0.53 кэша (8192 токена q8_0 "
     "на 32 слоях — контекст из настроек контроллера, раз ячейка его не сказала, как читает форма) и 0.33 буферов — «≈8.9 ГБ с "
     "кэшем», план окна ячейки кладёт её на GPU 0"),
    ("machinepage_bench_cpu",
     "mmods.MACHINE_MODELS.picked = \"a.gguf\"; st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }], servers: [{ ...mk({ phase: \"stopped\", slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"a.gguf\", N_GPU_LAYERS: \"0\" } }), modelSizeBytes: 8 * 2 ** 30 }] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"place\");",
     "(h => [mh.MACHINE_PICK.cells.get(\"c22001\")?.fit.how, h.includes('data-machine-bench-fit=\"c22001\" data-t-state=\"ram\">in RAM</span>')])(norm(m.nodesLaneHtml(\"h1\")))",
     "[\"ram\",true]",
     "сборка на CPU (N_GPU_LAYERS=0) — в RAM, а не на карту"),
    ("machinepage_bench_vllm",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", llamaConfig: true }, " + _VLLM_ROW + "] }); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, name: \"RTX\", memoryTotalMiB: 32607, memoryUsedMiB: 0 }], servers: [{ ...mk({ phase: \"stopped\", slotConfig: { RUNNER: \"vllm\", VLLM_MODEL: \"q\", GPU_MEMORY_UTILIZATION: \"0.5\", ENV: \"CUDA_VISIBLE_DEVICES=1\" } }), modelSizeBytes: 9 * 2 ** 30 }] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"place\");",
     "(h => { const f = mh.MACHINE_PICK.cells.get(\"c22001\")?.fit || {}; return [f.how, (f.asks || []).map((a) => [a.index, Math.round(a.mib)]), f.source, h.includes('data-t-state=\"card\">fits on GPU 1</span>'), h.includes('≈15.9 GiB, what its runner takes')]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[\"asks\",[[\"1\",16304]],\"runner\",true,true]",
     "vLLM — доля карты, что закреплена в ENV (0.5 × 31.8 ГБ — правило формы, CardShare по строке vLLM из реестра): размер «столько берёт раннер», а не файлы"),
    ("machinepage_bench_vllm_checkpoint",
     "st.setState({ ...st.state, artifacts: [{ path: \"big\", name: \"big\", sizeGb: 40 }], runners: [{ id: \"llama-server\", llamaConfig: true }, " + _VLLM_ROW + "] }); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, name: \"RTX\", memoryTotalMiB: 32768, memoryUsedMiB: 0 }], servers: [{ ...mk({ phase: \"stopped\", slotConfig: { RUNNER: \"vllm\", VLLM_MODEL: \"/models/big\", ENV: \"CUDA_VISIBLE_DEVICES=1\" } }), modelSizeBytes: 0 }] }] });",
     "(h => { const f = mh.MACHINE_PICK.cells.get(\"c22001\")?.fit || {}; const at = (fields) => { const a = f.asksFor(fields); return [a.over, a.ridesGb, a.offloadNeededGb, a.weightsGb, a.asks.map((x) => [x.index, Math.round(x.weightsMib)])]; }; return [f.over, f.ridesGb, f.keepsRam, f.fields.CPU_OFFLOAD_GB, at({ CPU_OFFLOAD_GB: \"\" }), at({ CPU_OFFLOAD_GB: \"12.5\" }), at({ ENV: \"CUDA_VISIBLE_DEVICES=0\", CPU_OFFLOAD_GB: \"\" })[2], h.includes('data-t-state=\"none\"')]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[true,0,false,\"\",[true,0,12.5,40,[[\"1\",29491]]],[false,12.5,12.5,40,[[\"1\",28160]]],19.5,true]",
     "defect-history (стенд): чекпойнт vLLM — папка: его вес знает строка библиотеки, а не размер файла (0): 40 ГБ не влезают в долю карты и это сказано; строитель отвечает плану, сколько оставить в RAM"),
    ("machinepage_share_launch_cache",
     'const file = "a/x/Q4"; const machine = { ...node, online: true, gpus: [0,1].map(index => ({ index, name: "RTX",'
     ' memoryTotalMiB: 24576, memoryUsedMiB: 0 })), servers: [mk({ phase: "stopped", slotConfig: { RUNNER: "x-share", X_MODEL: file } })] };'
     ' st.setState({ ...st.state, runners: [' + _SHARER_ROW + '], artifacts: [{ path: file, sizeGb: 8, kvPerToken: 1048576, contextLength: 4096 }] });'
     ' st.setTopology({ ...st.topology, nodes: [machine] }); mmods.MACHINE_MODELS.picked = "a";'
     ' const b = mb.MACHINE_BUILD; b.host = "h1"; b.model = "a"; b.picked = { engine: "x-share", quant: file, params: "" };'
     ' b.held = { engine: null, quant: { name: "Q4", sizeGb: 8 }, params: { fields: {} } }; fixBuild();'
     ' const read = key => { const f = mh.MACHINE_PICK.cells.get(key).fit; const move = mp.CellMove.of(f).to("1");'
     ' return [mh.CellFit.of(f).place(machine).share.short, f.over, move.asks[0].index, move.over]; };',
     '(() => { m.nodesLaneHtml("h1"); return [read("c22001"), read(mb.MachineBuild.KEY)]; })()',
     '[["over",true,"1",true],["over",true,"1",true]]',
     '#655: stopped and new assemblies exceed the 12 GiB share on either GPU (8 GiB weights + 4 GiB cache + 1 GiB margin)'),
    ("machinepage_share_destination_size",
     'const file = "a/x/Q4"; const machine = { ...node, online: true, gpus: [32,24,20].map((gb,index) => ({ index, name: "RTX",'
     ' memoryTotalMiB: gb * 1024, memoryUsedMiB: 0 })) };'
     ' const read = (row, field) => { const fields = { [field]: "0.5" };'
     ' st.setState({ ...st.state, runners: [row], artifacts: [{ path: file, sizeGb: 8, kvPerToken: 1048576, contextLength: 4096 }] });'
     ' const stopped = mk({ phase: "stopped", slotConfig: { RUNNER: row.id, [row.modelField]: file, ...fields } });'
     ' st.setTopology({ ...st.topology, nodes: [{ ...machine, servers: [stopped] }] }); m.nodesLaneHtml("h1");'
     ' const launch = LaunchFacts.of({ runner: row.id, file, sizeGb: 8, fields }, machine);'
     ' const cells = new Map(mh.MACHINE_PICK.cells); cells.set(launch.key, launch);'
     ' const move = server => { const plan = new mp.MachinePlan(); const id = server.cellId;'
     ' return ["1","2","0"].map(target => { plan.set(id, mp.CellMove.of(cells.get(id).fit).to(target), { target });'
     ' const map = new mh.MachineMap(machine, { cells, plan }); const place = map.fit(server);'
     ' const words = new lps.PlaceEstimate(place).words(); const gb = plan.asks[0].mib / 1024;'
     ' return [gb, place.needGb, place.verdict, words.includes("≈" + gb.toFixed(1) + "\u00a0GiB"),'
     ' map.sizeWords(server).includes("≈" + gb.toFixed(1) + "\u00a0GiB"), words.includes("(" + field + ")"),'
     ' words.includes("raise " + field + " in Settings")]; }); };'
     ' return [move(stopped), move({ cellId: launch.key })]; };',
     '[...read(' + _SHARER_ROW + ', "MEM_FRACTION"), ...read(' + _VLLM_ROW + ', "GPU_MEMORY_UTILIZATION")]',
     json.dumps([[[12,12,"none",True,True,True,True], [10,10,"none",True,True,True,True], [16,16,"card",True,True,True,False]]] * 4),
     '#655: after a move the estimate and tooltip use the destination share for stopped and new assemblies, including a refusal'),
    ("machinepage_share_launch_sources",
     'st.setState({ ...st.state, runners: [' + _VLLM_ROW + '], models: [{ path: "a.gguf", sizeGb: 8, kvPerToken: 1048576, contextLength: 4096 }],'
     ' artifacts: [{ path: "folder", sizeGb: 8 }] });'
     ' const machine = { ...node, gpus: [{ ...node.gpus[0], memoryUsedMiB: 0 }] };'
     ' const read = (file, value, sizeGb) => { const f = LaunchFacts.of({ runner: "vllm", file, sizeGb,'
     ' fields: { VLLM_MODEL: value, GPU_MEMORY_UTILIZATION: "0.5" } }, node).fit;'
     ' return [f.share.weightsGb, f.over, mh.CellFit.of(f).place(machine).share.weightsGb]; };',
     '[read("a.gguf","folder",8), read("folder","a.gguf",8), read("","/models/a.gguf/",8), read("missing","",0), read("a.gguf","",0)]',
     '[[8,true,8],[8,false,8],[8,true,8],[0,false,null],[8,true,8]]',
     '#655: launch file wins over stale settings as at Start. The model field also resolves absolute paths. No cache or weight is invented'),
    ("machinepage_share_checkpoint",
     'st.setState({ ...st.state, runners: [' + _SHARER_ROW + '], artifacts: [{ path: "big", sizeGb: 40 },'
     ' { path: "cache", sizeGb: 8, kvPerToken: 1048576, contextLength: 4096 }] });'
     ' const machine = { ...node, online: true, gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 0 } ] };'
     ' const fit = path => { st.setTopology({ ...st.topology, nodes: [{ ...machine, servers: [{ ...mk({ phase: "stopped",'
     ' slotConfig: { RUNNER: "x-share", X_MODEL: "/models/" + path + "/", VLLM_MODEL: "big" } }), modelSizeBytes: 0 }] }] });'
     ' m.nodesLaneHtml("h1"); const f = mh.MACHINE_PICK.cells.get("c22001").fit;'
     ' return [mh.CellFit.of(f).place(machine).share.weightsGb, f.over, f.asksFor({}).over]; };',
     '["big", "cache", "missing"].map(fit)',
     '[[40,true,true],[8,true,true],[null,false,false]]',
     '#655: the stopped cell and its move use X_MODEL for weights and cache. A missing folder stays unweighed despite VLLM_MODEL'),
    ("machinepage_bench_share_linked",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", llamaConfig: true }, " + _SHARER_ROW + "] }); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, name: \"RTX\", memoryTotalMiB: 32607, memoryUsedMiB: 0 }], servers: [{ ...mk({ phase: \"stopped\", slotConfig: { RUNNER: \"x-share\", X_MODEL: \"q\", MEM_FRACTION: \"0.25\", ENV: \"CUDA_VISIBLE_DEVICES=1\" } }), modelSizeBytes: 4 * 2 ** 30 }] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"place\");",
     "(h => { const f = mh.MACHINE_PICK.cells.get(\"c22001\")?.fit || {}; return [f.how, f.family, (f.asks || []).map((a) => [a.index, Math.round(a.mib)]), f.source, f.share?.engine, f.fields?.OFFLOAD_GIB, f.asksFor?.({ OFFLOAD_GIB: \"2\" }).ridesGb, f.asksFor?.({ CPU_OFFLOAD_GB: \"2\" }).ridesGb, h.includes('data-t-state=\"card\">fits on GPU 1</span>')]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[\"asks\",\"share\",[[\"1\",8152]],\"runner\",\"Sharer\",\"\",2,0,true]",
     "issue #417: движок, связанный оператором, с долей каждой карты под другими именами полей: доля своего поля MEM_FRACTION (0.25 × 31.8 ГБ), "
     "семья «share», движок назван; веса в ОЗУ — в его OFFLOAD_GIB; negative: поле vLLM CPU_OFFLOAD_GB этому движку ничего не говорит"),
    ("machinepage_bench_share_by_id",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", llamaConfig: true }, { id: \"vllm\" }] }); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, name: \"RTX\", memoryTotalMiB: 32607, memoryUsedMiB: 0 }], servers: [{ ...mk({ phase: \"stopped\", slotConfig: { RUNNER: \"vllm\", VLLM_MODEL: \"q\", GPU_MEMORY_UTILIZATION: \"0.5\", ENV: \"CUDA_VISIBLE_DEVICES=1\" } }), modelSizeBytes: 9 * 2 ** 30 }] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"place\");",
     "(h => { const f = mh.MACHINE_PICK.cells.get(\"c22001\")?.fit || {}; return [f.how, f.family, (f.asks || []).length, f.share ?? null]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[\"card\",\"pinned\",0,null]",
     "negative (issue #417): строка с id «vllm», что доли не говорит, — не доля карты: id движка ничего не решает"),
    ("machinepage_bench_strata",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", llamaConfig: true }, { id: \"strata\", gpuOnly: true, oneCard: true, keepsRam: true, vramPlan: { takesFree: true, floorMiB: 6144, reserveField: \"STRATA_VRAM_RESERVE_MIB\" } }] }); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, name: \"RTX\", memoryTotalMiB: 32607, memoryUsedMiB: 0 }], servers: [{ ...mk({ phase: \"stopped\", slotConfig: { RUNNER: \"strata\", MODEL_FILE: \"k\", ENV: \"CUDA_VISIBLE_DEVICES=1\", STRATA_VRAM_RESERVE_MIB: \"4096\" } }), modelSizeBytes: 90 * 2 ** 30 }] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"place\");",
     "(h => { const f = mh.MACHINE_PICK.cells.get(\"c22001\")?.fit || {}; return [f.how, f.floorMiB, f.reserve, f.keepsRam, h.includes('data-machine-bench-fit=\"c22001\" data-t-state=\"free\">fits on GPU 1</span>'), h.includes(\"plus its share of RAM: not known before it runs\")]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[\"free\",6144,\"4096\",true,true,true]",
     "Strata — на свободное своей карты: порог и резерв (по имени поля из реестра) приходят от строителя; сказано, что её доля RAM не учтена"),
    # Issue #144: InferSSD's registry row says the rule its launcher takes the RAM by; the board's builder hands it to the cell's facts, and the
    # Place node lays the RAM by it — the free RAM less 0.5 GB — where it said «≈31.0 GB · fits on GPU 1» alone.
    ("machinepage_bench_inferssd_ram",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", llamaConfig: true }, { id: \"inferssd\", gpuOnly: true, oneCard: true, keepsRam: true, vramPlan: { fixedMiB: 31744 }, ramPlan: { takesFree: true, reserveMiB: 512, floorMiB: 512 } }] }); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 60.5, usedGb: 9.1 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, name: \"RTX\", memoryTotalMiB: 32607, memoryUsedMiB: 400 }], servers: [{ ...mk({ phase: \"stopped\", slotConfig: { RUNNER: \"inferssd\", MODEL_FILE: \"q\", ENV: \"CUDA_VISIBLE_DEVICES=1\" } }), modelSizeBytes: 150 * 2 ** 30 }] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"place\");",
     "(h => { const f = mh.MACHINE_PICK.cells.get(\"c22001\")?.fit || {}; return [f.how, f.ramPlan, h.includes(\"its RAM: the machine&#39;s free RAM at its start, less 0.5 GiB\") || h.includes(\"its RAM: the machine's free RAM at its start, less 0.5 GiB\"), h.includes(\"+ ≈50.9 GiB in RAM\"), h.includes(\"plus its share of RAM: not known before it runs\")]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[\"card\",{\"takesFree\":true,\"reserveMiB\":512,\"floorMiB\":512},true,true,false]",
     "issue #144: строитель отдаёт ячейке InferSSD правило RAM из строки реестра; узел «Место» — «+ ≈50.9 GB in RAM» и правило; negative: "
     "не «доля RAM не известна» — правило её взвешивает"),
    # Issue #130: a stopped assembly of model a.gguf chosen (its dashes «≈8.0» and «≈16.0 free» on GPU 0), then b.gguf picked in the list —
    # the dashes, the room and the plan of the first one stood on the lanes through the new draft's steps. The head lets them go.
    ("machinepage_pick_belongs_to_its_model",
     "mmods.MACHINE_MODELS.picked = \"a.gguf\"; st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 2048 }],"
     " servers: [{ ...mk({ phase: \"stopped\" }), modelSizeBytes: 8 * 2 ** 30 }, { ...mk({ cellId: \"c22002\", phase: \"running\", model: \"w.gguf\", slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"w.gguf\" } }), gpuMem: { 0: 2048 } }] }] });"
     " m.nodesLaneHtml(\"h1\"); mh.MACHINE_PICK.cellId = \"c22001\";",
     "(() => { const look = () => { const lane = m.machineHeadOf(st.topology.nodes[0]).map.lanes()[0]; return [lane.blocks.filter((b) => b.ghostOf).map((b) => b.ghostOf), lane.free]; };"
     " look(); const same = look(); mp.MACHINE_PLAN.set(\"c22001\", { how: \"spread\", fields: { DEVICE: \"CUDA0\" } });"
     " mmods.MACHINE_MODELS.picked = \"b.gguf\"; const other = look(); const after = [mh.MACHINE_PICK.cellId, mp.MACHINE_PLAN.on];"
     " mh.MACHINE_PICK.cellId = \"c22002\"; look(); const running = mh.MACHINE_PICK.cellId;"
     " mmods.MACHINE_MODELS.picked = \"a.gguf\"; mh.MACHINE_PICK.cellId = \"c22001\"; mp.MACHINE_PLAN.set(\"c22001\", { how: \"spread\", fields: { DEVICE: \"CUDA0\" } }); mp.MACHINE_PLAN.busy = true;"
     " mmods.MACHINE_MODELS.picked = \"\"; look(); const busy = [mh.MACHINE_PICK.cellId, mp.MACHINE_PLAN.on]; mp.MACHINE_PLAN.clear();"
     " return [same, other, after, running, busy]; })()",
     "[[[\"c22001\"],\"22.0 free\"],[[],\"22.0 free\"],[\"\",false],\"c22002\",[\"\",true]]",
     "issue #130: выбрана остановленная сборка модели a.gguf — её пунктир на GPU 0 стоит (та же модель, рисунок за рисунком — пунктир стоит); "
     "выбрана модель b.gguf — пунктира нет, выбор и план сборки a.gguf отпущены; свобода дорожки — число машины в обоих случаях: оценка "
     "стоящей сборки её не отнимает (issue #163: «≈14.0 left» на карте, где сборка не стоит, читались как занятое место); negative: выбранная "
     "работающая сборка остаётся выбранной при смене модели; план, чей старт уже идёт, остаётся и когда модель снята — старт идёт дальше"),
    # Issue #152 with the band's count of cells in error (issue #95): its press goes to both of the page's listeners — the builder's, which shows the
    # assembly in error and so picks its model in the list, and the map's, which chooses it — and the drawing after it keeps all three on that cell:
    # the path, the lanes and the list, whether another model was picked before or none was.
    ("machinepage_band_error_press_picks_its_model",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 2048 }],"
     " servers: [mk({ phase: \"error\" }), { ...mk({ cellId: \"c22002\", phase: \"running\", model: \"w.gguf\", slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"w.gguf\" } }), gpuMem: { 0: 2048 } }] }] });",
     "(() => { const ls = []; const doc = { addEventListener: (type, fn, capture) => ls.push({ type, fn, capture: capture === true || !!capture?.capture }), querySelector: () => null, querySelectorAll: () => [] };"
     " const click = (target) => { for (const capture of [true, false]) for (const l of ls) if (l.type === \"click\" && l.capture === capture) l.fn({ target, preventDefault() {} }); };"
     " for (const one of [mb.MACHINE_BUILD, mh.MACHINE_PICK]) one.bound = false;"
     " try { mb.MACHINE_BUILD.bind(doc, { models: mmods.MACHINE_MODELS, redraw: () => {}, admin: LOOKS }); mh.MACHINE_PICK.bind(doc, { redraw: () => {} });"
     "   const press = (picked) => { mmods.MACHINE_MODELS.picked = picked; mb.MACHINE_BUILD.inspect(\"\"); mh.MACHINE_PICK.cellId = \"\"; m.nodesLaneHtml(\"h1\");"
     "     const id = (m.machineHeadOf(st.topology.nodes[0]).band.errorsHtml().match(/data-machine-pick=\"([^\"]*)\"/) || [])[1] || \"\";"
     "     const band = { dataset: { machinePick: id, t: \"machine-band-errors\" } }; band.closest = (sel) => (sel === \"[data-machine-pick]\" ? band : null); click(band);"
     "     const models = m.machineHeadOf(st.topology.nodes[0]).models();"
     "     const framed = [...models.listHtml().matchAll(/aria-pressed=\"true\" data-machine-model-choose=\"([^\"]+)\"/g)].map((x) => x[1]);"
     "     const block = (models.buildHtml().match(/data-t=\"machine-build\" data-t-id=\"([^\"]*)\" data-t-state=\"([a-z]+)\"/) || []).slice(1);"
     "     return [id, mb.MACHINE_BUILD.inspected, mh.MACHINE_PICK.cellId, mmods.MACHINE_MODELS.picked, framed, block]; };"
     "   return [press(\"w.gguf\"), press(\"\")];"
     " } finally { for (const one of [mb.MACHINE_BUILD, mh.MACHINE_PICK]) one.bound = false; mb.MACHINE_BUILD.models = null; } })()",
     "[[\"c22001\",\"c22001\",\"c22001\",\"a.gguf\",[\"a.gguf\"],[\"c22001\",\"cell\"]],[\"c22001\",\"c22001\",\"c22001\",\"a.gguf\",[\"a.gguf\"],[\"c22001\",\"cell\"]]]",
     "issue #152 и issue #95: нажатие «N с ошибкой» показывает сборку с ошибкой в блоке, выбирает её на стойке и её модель в списке (рамка — "
     "на её строке), и рисунок после этого всё это держит — была ли выбрана другая модель (w.gguf) или никакая; negative: правило рисунка "
     "(issue #130, `MachinePick.unseen`) её не отпускает — она на показе, и её модель выбрана"),
    # Issue #130's first rule let a cell that stands go whenever its model was not the one picked, and so a cell in error chosen from the
    # count beside the band (issue #95) went at the drawing its own press asked for: the count opened nothing. The press shows it in the launch
    # block (the builder's listener) and chooses it on the page (MachinePick.pressed); it stays while the launch block shows it.
    ("machinepage_band_error_stays_chosen",
     "st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 2048 }],"
     " servers: [{ ...mk({ phase: \"error\" }), modelSizeBytes: 8 * 2 ** 30 }, { ...mk({ cellId: \"c22002\", phase: \"running\", model: \"w.gguf\", slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"w.gguf\" } }), gpuMem: { 0: 2048 } },"
     " { ...mk({ cellId: \"c22003\", phase: \"stopped\" }), modelSizeBytes: 8 * 2 ** 30 },"
     " { ...mk({ cellId: \"c22005\", phase: \"stopped\", model: \"x.gguf\", slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"/srv/x.gguf\" } }), modelSizeBytes: 8 * 2 ** 30 }] }] });"
     " m.nodesLaneHtml(\"h1\");",
     "(() => { const head = () => m.machineHeadOf(st.topology.nodes[0]);"
     " const ghost = () => head().map.lanes()[0].blocks.filter((b) => b.ghostOf).map((b) => b.ghostOf);"
     " const press = () => { const next = head().band.errorNext(); mb.MACHINE_BUILD.inspect(next); mh.MACHINE_PICK.choose(next); return next; };"
     " const band = [];"
     " for (const picked of [\"\", \"b.gguf\", \"a.gguf\"]) { mmods.MACHINE_MODELS.picked = picked; head(); const next = press(); head();"
     " band.push([picked, next, mh.MACHINE_PICK.cellId, ghost()]); mh.MACHINE_PICK.letGo(); mb.MACHINE_BUILD.inspect(\"\"); }"
     " mmods.MACHINE_MODELS.picked = \"b.gguf\"; head(); press(); mp.MACHINE_PLAN.set(\"c22001\", { how: \"spread\", fields: { DEVICE: \"CUDA0\" } });"
     " mmods.MACHINE_MODELS.picked = \"z.gguf\"; const other = [ghost(), mh.MACHINE_PICK.cellId, mp.MACHINE_PLAN.on, mb.MACHINE_BUILD.inspected];"
     " mmods.MACHINE_MODELS.picked = \"b.gguf\"; head(); mb.MACHINE_BUILD.inspect(\"c22003\"); mh.MACHINE_PICK.cellId = \"c22003\"; head(); const shown = mh.MACHINE_PICK.cellId;"
     " mb.MACHINE_BUILD.inspect(\"\"); mh.MACHINE_PICK.know(new Map()); head(); const unknown = mh.MACHINE_PICK.cellId;"
     " m.nodesLaneHtml(\"h1\"); head(); const known = mh.MACHINE_PICK.cellId;"
     " mmods.MACHINE_MODELS.picked = \"\"; head(); mh.MACHINE_PICK.cellId = \"c22005\"; head(); const outside = [mh.MACHINE_PICK.cells.get(\"c22005\")?.listed, mh.MACHINE_PICK.cellId];"
     " return [band, other, shown, unknown, known, outside]; })()",
     "[[[\"\",\"c22001\",\"c22001\",[\"c22001\"]],[\"b.gguf\",\"c22001\",\"c22001\",[\"c22001\"]],[\"a.gguf\",\"c22001\",\"c22001\",[\"c22001\"]]],"
     "[[],\"\",false,\"\"],\"c22003\",\"c22003\",\"\",[\"\",\"\"]]",
     "issue #130, правка: сборка с ошибкой, выбранная счётчиком у полосы (#95), остаётся выбранной и с пунктиром, пока её показывает блок "
     "запуска, — когда модель не выбрана, выбрана чужая и её собственная (negative: правило «чужая модель» отпускало её на рисунке, о котором "
     "просило само нажатие); выбрана другая модель — блок запуска пуст, сборка и её план отпущены, пунктира нет; остановленная сборка чужой "
     "модели, которую показывает блок запуска, — остаётся; о сборке ничего не сказано — не трогаем, сказано и не показана — отпущена; "
     "остановленная сборка вне библиотеки (список не называет её модель), модель не выбрана, блок запуска её не показывает — отпущена"),
    # The phase the choice is judged by is the page's (machinePageView): the topology says "stopped" while the card still holds the cell's memory,
    # and the page keeps it "stopping" on the lanes (issue #124) — chosen, though what the board's builder said of it (`group`) already stands.
    ("machinepage_stopping_stays_chosen",
     "globalThis.__at = (used, row) => ({ ...node, online: true, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: used, outside: [] }],"
     " cpu: { ram: { totalGb: 64, usedGb: 8 } }, servers: [mk({ cellId: \"c22004\", model: \"w.gguf\", slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"w.gguf\" }, ...row })] });"
     " st.setTopology({ ...st.topology, nodes: [globalThis.__at(2100, { phase: \"running\", pid: 7, gpuMem: { 0: 2048 } })] }); m.nodesLaneHtml(\"h1\");",
     "(() => { const at = globalThis.__at; mmods.MACHINE_MODELS.picked = \"b.gguf\"; m.machineHeadOf(st.topology.nodes[0]);"
     " mh.MACHINE_PICK.cellId = \"c22004\"; rc.CELL_STOP_HOLD.begin(\"c22004\");"
     " const later = at(2100, { phase: \"stopped\", gpuMem: {} }); st.setTopology({ ...st.topology, nodes: [later] }); m.nodesLaneHtml(\"h1\");"
     " m.machineHeadOf(later); const held = [m.machinePageView(later).servers[0].phase, mh.MACHINE_PICK.cells.get(\"c22004\")?.group, mh.MACHINE_PICK.cellId];"
     " rc.CELL_STOP_HOLD.end(\"c22004\"); m.machineHeadOf(later); return [held, mh.MACHINE_PICK.cellId]; })()",
     "[[\"stopping\",\"bench\",\"c22004\"],\"\"]",
     "issue #130, правка: выбранная работающая сборка чужой модели остановлена — топология уже говорит «stopped», карта ещё держит её 2 ГБ, "
     "страница держит её «stopping» на полосах — сборка остаётся выбранной (negative: по слову сборщика доски `group` она уже «стоит»); "
     "память отпущена, стоп кончился — не показана нигде, отпущена"),
    # Issue #151: the row picked pressed again lets the pick go, as a switch — through the list's own listener, with `leave` as the page wires it
    # (main.js): the draft of that model and its preview on the lanes go, and the path says no model is picked. The row framed because an assembly
    # of its model is shown (issue #152) lets go of that assembly and of its choice on the rack as well. After it, the band's count of cells in
    # error still opens the assembly in error (issue #95), with its model picked.
    ("machinepage_second_press_drops_the_pick",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", llamaConfig: true, artifacts: [\"llm-gguf\"] }], models: [{ kind: \"model\", path: \"a/x/Q4/a-Q4.gguf\", sizeGb: 4 }] });"
     " st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 2048, memoryFreeMiB: 22528 }],"
     " servers: [mk({ phase: \"error\" }), { ...mk({ cellId: \"c22002\", phase: \"running\", model: \"w.gguf\", slotConfig: { RUNNER: \"llama-server\", MODEL_FILE: \"w.gguf\" } }), gpuMem: { 0: 2048 } }] }] });"
     " mmods.MACHINE_MODELS.picked = \"a\"; mb.MACHINE_BUILD.host = \"h1\"; mb.MACHINE_BUILD.model = \"a\"; mb.MACHINE_BUILD.picked = { engine: \"llama-server\", quant: \"a/x/Q4/a-Q4.gguf\", params: \"\" };"
     " mb.MACHINE_BUILD.held = { engine: null, quant: { name: \"Q4\", sizeGb: 4 }, params: { fields: { CTX_SIZE: \"8192\" } } }; fixBuild(); mh.MACHINE_PICK.cellId = mb.MachineBuild.KEY;",
     "(() => { const ls = []; const doc = { addEventListener: (type, fn, capture) => ls.push({ type, fn, capture: capture === true || !!capture?.capture }), querySelector: () => null, querySelectorAll: () => [] };"
     " const click = (target) => { for (const capture of [true, false]) for (const l of ls) if (l.type === \"click\" && l.capture === capture) l.fn({ target, preventDefault() {} }); };"
     " const row = (name) => ({ closest: (sel) => (sel === \"[data-machine-model-choose]\" ? { dataset: { machineModelChoose: name } } : null) });"
     " const pressOn = (id, t) => { const el = { dataset: { machinePick: id, t } }; el.closest = (sel) => (sel === \"[data-machine-pick]\" ? el : null); return el; };"
     " const look = () => { m.nodesLaneHtml(\"h1\"); const head = m.machineHeadOf(st.topology.nodes[0]); const models = head.models();"
     "   return [mmods.MACHINE_MODELS.picked, mb.MACHINE_BUILD.inspected, mh.MACHINE_PICK.cellId,"
     "     [...models.listHtml().matchAll(/aria-pressed=\"true\" data-machine-model-choose=\"([^\"]+)\"/g)].map((x) => x[1]),"
     "     (models.buildHtml().match(/data-t=\"machine-build\"(?: data-t-id=\"([^\"]*)\")? data-t-state=\"([a-z]+)\"/) || []).slice(2).concat((models.buildHtml().match(/data-t=\"machine-build\" data-t-id=\"([^\"]*)\"/) || [\"\", \"\"])[1]),"
     "     !!head.map.launch, head.map.lanes().some((lane) => lane.blocks.some((b) => b.ghostOf))]; };"
     " for (const one of [mb.MACHINE_BUILD, mh.MACHINE_PICK, mmods.MACHINE_MODELS]) one.bound = false;"
     " try { mb.MACHINE_BUILD.bind(doc, { models: mmods.MACHINE_MODELS, redraw: () => {}, admin: LOOKS }); mh.MACHINE_PICK.bind(doc, { redraw: () => {} });"
     "   mmods.MACHINE_MODELS.bind(doc, { redraw: () => {}, read: async () => ({}), leave: () => { const shown = mb.MACHINE_BUILD.inspected; mb.MACHINE_BUILD.inspect(\"\"); mh.MACHINE_PICK.release(shown); } });"
     "   const locked = look(); click(row(\"a\")); const dropped = look();"
     "   click(pressOn(\"c22002\", \"machine-map-legend\")); const running = look(); click(row(\"w.gguf\")); const runningDropped = look();"
     "   click(pressOn(m.machineHeadOf(st.topology.nodes[0]).band.errorNext(), \"machine-band-errors\")); const error = look();"
     "   const noKey = (seen) => seen.filter((_, at) => at !== 2); return [noKey(locked), noKey(dropped), running, runningDropped, error];"
     " } finally { for (const one of [mb.MACHINE_BUILD, mh.MACHINE_PICK, mmods.MACHINE_MODELS]) one.bound = false; mb.MACHINE_BUILD.models = null; } })()",
     "[[\"a\",\"\",[\"a\"],[\"whole\",\"a\"],true,true],[\"\",\"\",[],[\"none\",\"\"],false,false],"
     "[\"w.gguf\",\"c22002\",\"c22002\",[\"w.gguf\"],[\"cell\",\"c22002\"],false,false],[\"\",\"\",\"\",[],[\"none\",\"\"],false,false],"
     "[\"a.gguf\",\"c22001\",\"c22001\",[\"a.gguf\"],[\"cell\",\"c22001\"],false,false]]",
     "issue #151: собранный и зафиксированный запуск модели a, её строка в рамке — второе нажатие на строку снимает выбор: ни рамки, путь "
     "«модель не выбрана», черновик и его пунктир на полосах ушли; сборка c22002 показана нажатием в «Запущенные» — в рамке её модель "
     "(issue #152); второе нажатие на эту строку снимает и выбор модели, и сборку на показе, и её выбор на стойке; после этого «N с ошибкой» "
     "всё так же показывает сборку с ошибкой, выбирает её и её модель (issue #95)"),
    ("machinepage_bench_one_card",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", llamaConfig: true }, { id: \"gr00t\", gpuOnly: true, oneCard: true, vramPlan: { fixedMiB: 7168 } }] }); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, name: \"RTX\", memoryTotalMiB: 32607, memoryUsedMiB: 0 }], servers: [{ ...mk({ phase: \"stopped\", slotConfig: { RUNNER: \"gr00t\", MODEL_FILE: \"p\" } }), modelSizeBytes: 3 * 2 ** 30 }] }] });"
     " mb.MACHINE_BUILD.follow({name:mmods.MACHINE_MODELS.picked}, \"h1\"); mb.MACHINE_BUILD.inspect(\"c22001\", \"place\");",
     "(h => { const f = mh.MACHINE_PICK.cells.get(\"c22001\")?.fit || {}; return [f.how, f.bytes / 2 ** 30, f.source, h.includes('data-t-state=\"card\">fits on GPU 0</span>'), h.includes(\"≈7.0 GiB, what its runner takes\")]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[\"card\",7,\"runner\",true,true]",
     "раннер на одной карте со своим замером (GR00T, 7 ГБ) — на карту 0, куда ляжет без закрепления, его цифрой, а не файлами (3 ГБ); "
     "negative: не «самая свободная» карта 1"),
    ("machinepage_running_weighed_by_what_it_holds",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", llamaConfig: true }, { id: \"transcribe\", oneCard: true }] }); st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 614 }, { index: 1, name: \"RTX\", memoryTotalMiB: 32607, memoryUsedMiB: 0 }], servers: [{ ...mk({ phase: \"running\", slotConfig: { RUNNER: \"transcribe\", MODEL_FILE: \"p\" } }), gpuIndexes: [0], gpuMem: { 0: 614 }, modelSizeBytes: 3 * 2 ** 20 }, { ...mk({ phase: \"stopped\", slotConfig: { RUNNER: \"transcribe\", MODEL_FILE: \"q\" } }), cellId: \"c22002\", port: 22002 }] }] });",
     "(h => { const at = (p) => mh.MACHINE_PICK.cells.get(p)?.fit || {}; const place = (p) => mh.CellFit.of(at(p)).place(st.topology.nodes[0]); return [Math.round(at(\"c22001\").bytes / 2 ** 20), at(\"c22001\").source, place(\"c22001\").verdict, place(\"c22001\").cards.map((c) => [c.index, Math.round(c.gb * 1024)]), at(\"c22002\").bytes, place(\"c22002\").verdict]; })(norm(m.nodesLaneHtml(\"h1\")))",
     "[614,\"runner\",\"card\",[[\"0\",614]],null,\"unsized\"]",
     "работающая ячейка без своего расчёта памяти весит столько, сколько измерено у неё на карте: план рисует её на карте, а не «place not known» (замечено 2026-11-01 на gigaam); negative: стоящая без цифры размера не получает выдуманного"),
]



def _en(key):
    """A string the pins expect, read out of static/js/i18n/en.js."""
    text = (ROOT / "static" / "js" / "i18n" / "en.js").read_text(encoding="utf-8")
    m = re.search(r'^\s*' + re.escape(key) + r':\s*(".*"),\s*$', text, re.M)
    return json.loads(m.group(1))


def _en_count(key, figure):
    """The en counting string with its number written: the other branch (issue #267), the rest of the sentence stays."""
    w = _en(key)
    m = re.search(r"\{n, plural,.*?other\s*\{([^{}]*)\}\s*\}", w)
    return w.replace(m.group(0), m.group(1).replace("#", figure)) if m else w.replace("{n}", figure)


def _ago(age):
    return _en("nodeScoutLastReport").replace("{ago}", age)


# «Build details» of the Settings step as values: the rows of a build the board has (server-detail.js).
_DETAIL = ('const { ServerDetail } = await import(pathToFileURL(process.env.JS_ROOT + "/server-detail.js").href);'
           ' const board = (servers, more = {}) => st.setTopology({ ...st.topology, ...more, nodes: [{ ...node, servers }] });')


# The window of variant Г (1.3.621) as the board builds it: what each part is drawn from, read back by CW(). The words come out of en.js.
def _j(value):
    return json.dumps(value, ensure_ascii=False)


_TRAINED = " · " + _en("cellRowCtxMax").replace("{n}", "131,072")
# llama.cpp's and InferSSD's rows as the program tells the page (contract/controller.json), for the pins of issue #139.
_PROGRAM_ROWS = json.dumps([row for row in Contract.table("controller")["runners"] if row["id"] in ("llama-server", "inferssd")])
# The model's links used to be drawn in the window's Description tab (1.3.660). Issue #41 moved the ONE pair to the selected-model
# block's header (launch-workspace.js jumps), in both states, so the window draws no duplicate: these read back as [id, href] by the
# old hook and must now find nothing. The pair itself is pinned in test_js_machine_models.py.
_LINKS = r"(h => [...norm(h).matchAll(/<a class=\"cw-btn cw-link\" href=\"([^\"]*)\"[^>]*data-t-id=\"[^\"]*:([a-z]+)\">/g)].map((x) => [x[2], x[1]]))"
_LAID = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/Hermes-4-70B-Q4_K_M.gguf"
PINS += [
    ("win_model_links",
     "",
     f'{_LINKS}(drawDetails(node, mk({{ phase: "stopped", slotConfig: {{ RUNNER: "llama-server", MODEL_FILE: "{_LAID}" }} }}), {{ fold: true }}))',
     _j([]),
     "issue #41: пара ссылок на модель теперь одна — в шапке блока выбранной модели (launch-workspace.js jumps, закреплена в "
     "test_js_machine_models.py); negative: в окне ячейки дубля нет"),
    ("win_model_links_not_laid_out",
     "",
     f'{_LINKS}(drawDetails(node, mk({{ phase: "stopped" }}), {{ fold: true }}))',
     _j([]),
     "issue #41: и для файла не по раскладке /hf окно не рисует ссылок — пара одна, в шапке блока; negative: дубля нет"),
    ("win_model_links_by_runner",
     r'st.setState({ config: {}, runners: [{ id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE", llamaConfig: true },'
     r' { id: "vllm", sharedPicker: "aim", modelField: "VLLM_MODEL" }, { id: "whisper", sharedPicker: "carrier", modelField: "WHISPER_MODEL" },'
     r' { id: "voice-clone", sharedPicker: "ignored", modelField: "TTS_ENGINE" }, { id: "qwen3-omni", sharedPicker: "source", modelField: "MODEL_FILE" }],'
     r' artifacts: [], models: [], paths: {} });',
     f'[{_LINKS}(drawDetails(node, mk({{ phase: "stopped", slotConfig: {{ RUNNER: "qwen3-omni", MODEL_FILE: "Qwen3-Omni-30B-A3B-Instruct-AWQ-4bit/cyankiwi/AWQ" }} }}), {{ fold: true }})),'
     f' {_LINKS}(drawDetails(node, mk({{ phase: "stopped", slotConfig: {{ RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3-8B", MODEL_FILE: "" }} }}), {{ fold: true }})),'
     f' {_LINKS}(drawDetails(node, mk({{ phase: "stopped", slotConfig: {{ RUNNER: "whisper", WHISPER_MODEL: "large-v3-turbo" }} }}), {{ fold: true }})),'
     f' {_LINKS}(drawDetails(node, mk({{ phase: "stopped", slotConfig: {{ RUNNER: "voice-clone", TTS_ENGINE: "xtts" }} }}), {{ fold: true }}))]',
     _j([[], [], [], []]),
     "issue #41: ни один раннер не рисует ссылки в окне — пара одна, в шапке блока выбранной модели; negative: дубля нет ни у кого"),
    ("win_model_links_none",
     "",
     f'[{_LINKS}(drawDetails(node, mk({{ phase: "reserved", slotConfig: {{ RUNNER: "llama-server", MODEL_FILE: "{_LAID}" }} }}), {{ fold: true }})),'
     f' {_LINKS}(drawDetails(node, mk({{ phase: "stopped", slotConfig: {{ RUNNER: "custom", CELL_KIND: "command", COMMAND: "serve" }} }}), {{ fold: true }})),'
     f' {_LINKS}(drawDetails(node, mk({{ phase: "stopped", slotConfig: {{ RUNNER: "llama-server", MODEL_FILE: "/home/u/{_LAID}" }} }}), {{ fold: true }}))]',
     "[[],[],[]]",
     "negative: ячейка без модели, командная сборка, путь диска машины — ссылок нет"),
    ("win_panels_no_tabs",
     'const detailControl = await import(pathToFileURL(process.env.JS_ROOT + "/cell-details-control.js").href);',
     '(w => [w.panels, w.editor, w.strip, typeof detailControl.CELL_DETAILS.tabs])(CW(drawDetails(node, mk({ phase: "stopped" }), { fold: true })))',
     '[["log"],["c22001","idle"],false,"undefined"]',
     "issue #104, этап 2: у сборки — панель узла сцены (журнал) и свой шаг настроек (#752), без чата у ячейки, с которой не говорят; negative: ни "
     "полосы вкладок, ни вкладки, которую держало бы окно, — узел, показанный сцене, держит сам блок сборки (machine-build.js nodes)"),


    ("win_failed_log_and_band",
     "",
     '(w => [w.log])(CW(drawDetails(node, mk({ phase: "error", lastError: "CUDA error: out of memory" }), { fold: true })))',
     '[{"titles": ["The last start failed"], "details": ["Not enough VRAM", "Try a lower quantization, reduce CTX_SIZE, or enable CPU offload."], "empty": false}]',
     "positive: не запустилась — полоса красная с причиной словами карточки, в журнале запись о старте: причина и совет — двумя строками "
     "(defect-history 1.3.621, до выкладки: склеивались без точки); главная кнопка «Start again» жива"),
    ("win_stopped_log_empty_in_words",
     "",
     '(w => [w.log])(CW(drawDetails(node, mk({ phase: "stopped" }), { fold: true })))',
     '[{"titles": [], "details": [], "empty": true}]',
     "negative: стоящая без сбоев — журнал говорит словами, что записей нет, а не пустое место; вторая строка полосы — что память свободна"),
    ("win_parked_figures",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }] });',
     '(h => [CW(h).facts, MEM(h).map((badge) => badge[3])])(drawPair(node, mk({ phase: "stopped", modelSizeBytes: 5368709120, bootSupported: true, bootEnabled: true }), { fold: true }))',
     '[{}, ["RAM —", "GPU ≈5.0G"]]',
     "issue #676: стоящая — показателей нет: ни прочерка, ни «сборка не работает» под каждым; ожидаемая видеопамять «≈» — на значке её строки"),
    # Issue #99: while the cell loads, its Speed and RAM said "the assembly is not running" beside "loading model · 46.0/105.4 GB". A start is its
    # own state: the Power node says it in a word and shows no figure (issue #676), the line's badges what its process holds so far, or the
    # estimate while nothing is measured.
    ("win_loading_figures",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }] });',
     '[mk({ phase: "loading", modelSizeBytes: 5368709120, gpuIndexes: [0], gpuMem: { "0": 3072 }, ramBytes: 1073741824 }), mk({ phase: "starting", modelSizeBytes: 5368709120 }),'
     ' mk({ phase: "downloading", modelSizeBytes: 5368709120 })].map((server) => drawPair(node, server, { fold: true })).map((h) => [CW(h).facts, MEM(h).map((badge) => badge[3])])',
     json.dumps([[{}, ["RAM 1.0G", "GPU 3.0G"]], [{}, ["RAM —", "GPU ≈5.0G"]], [{}, ["RAM —", "GPU ≈5.0G"]]], ensure_ascii=False),
     "issue #99: грузится — в строке память, сколько процесс держит на сей момент; запускается или копирует модель — ожидаемая видеопамять «≈» "
     "остаётся оценкой; issue #676: в «Питании» показателей пока нет — негде сказать «the assembly is not running» про запуск"),
    ("win_running_figures_and_cards",
     "",
     'CW(drawDetails(node, mk({ phase: "running", genTps: 41.7, requestsProcessing: 1, gpuIndexes: [0], gpuMem: { "0": 10240 }, ramBytes: 2147483648 }), { fold: true })).facts',
     _j({"speed": ["41.7 t/s", ""], "gpu": ["10.0 GB", _en("cwMemHeld")], "ram": ["2.0 GB", f"{_en('cwMemHeld')} · {_en('cellMemLimitUnknown')}".replace("'", "&#39;")], "slots": ["1", ""]}),
     "positive: работающая — с какой скоростью отвечает, держит 10.0 на карте и 2.0 RAM, а предел памяти не назван — причина словами, а не прочерком; "
     "negative: у замеренной скорости нет слов «ни один запрос ещё не измерен»"),

    ("win_settings_editor_of_llama",
     "",
     '(w => [w.says, w.editor, w.map, w.foot, w.memory.rows, w.memory.buttons])(CW(drawDetails(node, mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf", CTX_SIZE: "32768", PARALLEL: "2", THREADS: "8" } }), { fold: true })))',
     _j([[_en("bvIdle")], ["c22001", "idle"], [], ["c22001", ""], [], []]),
     "positive: ячейка llama.cpp, которую можно настраивать, — редактор её настроек в узле «Настройки» (idle, пока форма не заполнена для неё: значения "
     "открыты для чтения, так и сказано); кнопки в диалог нет — шаг и есть полный редактор, второй двери к тем же полям нет (issue #195); "
     "в «Памяти» — место карты вместо сводки сохранённого размещения; подвал есть, пуст, сборка не работает"),
    # Edits are shut (#752): the values stand in words in the same table (test_js_cell_settings.py shut, idle_rows, threads_of_the_start), and the first line
    # says why. Here: which reason the board tells the step.
    ("win_settings_say_why_they_are_shut",
     "",
     '(() => { const look = (server) => (w => [w.says[0], w.editor, w.foot])(CW(drawDetails(node, server, { fold: true })));'
     ' const at = (put, extra = {}) => { put?.(); const seen = look(mk({ phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf", CTX_SIZE: "32768" }, ...extra }));'
     ' for (const kept of [rc._pendingCellActions, rc._deletingSlots]) kept.clear(); return seen; };'
     ' return [at(() => rc._pendingCellActions.set("c22001", "start")), at(() => rc._pendingCellActions.set("c22001", "stop"), { phase: "running" }), at(() => rc._deletingSlots.add("c22001")),'
     ' at(null)]; })()',
     _j([[_en("bvShutStart"), ["c22001", "idle"], []], [_en("bvShutStop"), ["c22001", "idle"], []], [_en("bvShutDelete"), ["c22001", "idle"], []],
         [_en("bvIdle"), ["c22001", "idle"], ["c22001", ""]]]),
     "сборку запускают, останавливают, удаляют — первая строка шага «Настройки» называет причину, и места для «Применить» под ним нет; negative: с ней ничего не делают — "
     "настройки открыты для чтения, пока их не взяла форма, и место для «Применить» есть"),
    ("win_editor_for_a_cell_with_no_model",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }] });',
     '(w => [w.editor, w.map, w.foot, w.action && w.action.state])(CW(drawDetails(node, { cellId: "c22001", port: null, isSlot: true, phase: "reserved" }, { fold: true })))',
     '[["c22001", "idle"], [], ["c22001", ""], null]',
     "positive (issue #195): ячейка без модели — вкладка «Настройки» есть и у неё (idle): модель выбирают в том же редакторе, "
     "что встаёт во вкладку, а не в отдельном диалоге; подвал есть, пуст; карты размещения нет, пока нет модели"),
    ("win_foot_says_running",
     "",
     '[CW(drawDetails(node, mk({ phase: "running" }), { fold: true })).foot, CW(drawDetails(node, mk({ phase: "warming" }), { fold: true })).foot]',
     _j([["c22001", "1"], ["c22001", "1"]]),
     "positive: работающая и прогревающаяся держат настройки, с которыми запущены, — подвал знает это (скажет «до перезапуска»)"),
    # Between two whole drawings of the lanes the block is written over itself with the details it has (machine-models.js `patchBuild`): what a person has changed
    # meanwhile was in the table and not in the bar under it, and «Discard» and «Apply» went from under the hand for a second (#752).
    ("win_foot_is_of_the_moment",
     "",
     'await (async () => { const { CELL_SETTINGS } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-settings.js").href), picks = new Map(); let changed = "";'
     ' CELL_SETTINGS.footHtml = (key, { running }) => changed && `${key} ${running} ${changed}`;'
     ' try { m.nodeServerCardHtml(node, mk({ phase: "running" }), { fold: true, picks }); const said = () => /role="group"[^>]*>(.*)<\\/div>$/.exec(picks.get("c22001").details.footHtml())[1];'
     ' return [said(), (changed = "Not applied: Batch size.", said()), (changed = "", said())]; } finally { delete CELL_SETTINGS.footHtml; } })()',
     _j(["", "c22001 true Not applied: Batch size.", ""]),
     "positive (issue #752): строка «Не применено» под таблицей — на миг рисования, как и сама таблица: полоса машины нарисована до правки, а блок пишется поверх себя "
     "после неё — строка на месте; negative: правку отменили — и её нет, хотя полоса машины не перерисована"),
    ("win_settings_editor_for_whisper_too",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }, { id: "whisper" }] });',
     '(w => [w.editor, w.map, w.foot, w.says])(CW(drawDetails(node, mk({ phase: "stopped", model: "ggml-large.bin", slotConfig: { RUNNER: "whisper", MODEL_FILE: "ggml-large.bin", THREADS: "8" } }), { fold: true })))',
     _j([["c22001", "idle"], [], ["c22001", ""], [_en("bvIdle")]]),
     "issue #195: шаг «Настройки» — полный редактор всякой настраиваемой ячейки, а не только llama.cpp: у whisper он есть (idle), с теми же словами и местом "
     "для «Применить»"),
    ("win_busy_settings_and_menu",
     'rc._pendingCellActions.set("c22001", "start");',
     '(w => [w.foot, w.says[0], w.memory.buttons, w.items.delete, w.items.port ?? null])(CW(drawDetails(node, mk({ phase: "stopped" }), { fold: true })))',
     _j([[], _en("bvShutStart"), [], [False, "Cannot remove while active"], None]),
     "negative: ячейка в движении — настроек и размещения не открыть (сказано почему), удалить нельзя (пункт закрыт с причиной); "
     "пункта «сменить порт» нет вовсе (2026-11-08): порт у ячейки есть только пока она работает"),

    ("win_reserved_overview_in_words",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }] });',
     '(w => [w.facts, w.overviewEmpty])(CW(drawDetails(node, { cellId: "c22001", port: null, isSlot: true, phase: "reserved" }, { fold: true })))',
     _j([{}, _en("cwOverviewNoModel")]),
     "negative: ячейка без модели — ни одного факта с прочерком; «Питание» говорит словами, что чисел нет и почему"),
    ("win_speech_cell_no_speed_tile",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }, { id: "whisper" }] });',
     'Object.keys(CW(drawDetails(node, mk({ phase: "running", model: "ggml-large.bin", cellMeta: { maxAudioMs: 30000 }, slotConfig: { RUNNER: "whisper", MODEL_FILE: "ggml-large.bin" } }), { fold: true })).facts)',
     '["window","gpu","ram","slots"]',
     "negative: ячейка речи скорость в токенах не сообщает — факта «Скорость» нет (а не вечное «не измерена»); вместо контекста — длина звука"),
    ("win_speech_cell_speed_when_told",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }, { id: "whisper" }] });',
     'CW(drawDetails(node, mk({ phase: "running", genTps: 12.5, model: "ggml-large.bin", cellMeta: { maxAudioMs: 30000 }, slotConfig: { RUNNER: "whisper", MODEL_FILE: "ggml-large.bin" } }), { fold: true })).facts.speed',
     _j(["12.5 t/s", f"{_en('tpsLastLabel')} 12.50 t/s"]),
     "positive: скорость всё же пришла — факт есть и говорит её, как строка"),
    ("win_embedding_cell_no_speed_tile",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }] });',
     'Object.keys(CW(drawDetails(node, mk({ phase: "running", requestsProcessing: 0, ctxMax: 32768, slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf", ENABLE_EMBEDDINGS: "1", CTX_SIZE: "32768" } }), { fold: true })).facts)',
     '["context","gpu","ram","slots"]',
     "defect-history (1.3.622, живая доска 2026-10-25): ячейка эмбеддингов возвращает векторы и скорости не скажет — факта «Скорость» нет; "
     "negative: не вечное «не измерена» у ячейки, которая на запросы отвечает"),
    ("win_chat_cell_keeps_speed_tile",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }] });',
     'Object.keys(CW(drawDetails(node, mk({ phase: "running", requestsProcessing: 0, ctxMax: 32768, slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf", CTX_SIZE: "32768" } }), { fold: true })).facts)',
     '["speed","context","gpu","ram","slots"]',
     "positive: та же ячейка без эмбеддингов (чат) — факт «Скорость» есть, со словами, что замера ещё не было"),
    # Issue #139: an InferSSD assembly said only its two memory figures, beside a Talk tab that measured 4–6 t/s. Its row in the
    # controller's registry says it counts tokens now (launcher.rs): the rows are the program's own table (contract/controller.json, which
    # rust/crates/admin/tests/contract.rs holds equal to the program), and the page reads the row, with no word of InferSSD of its own.
    ("win_inferssd_speed_and_window",
     f'st.setState({{ ...st.state, runners: {_PROGRAM_ROWS} }});'
     ' const IS = { RUNNER: "inferssd", MODEL_FILE: "DeepSeek-V4.1-Flash-1017-GGUF/mrfakename/Q8_0/DeepSeek-V4.1-Flash-1017-Q8_0-00001-of-00010.gguf" };',
     '[(f => [Object.keys(f), f.speed, f.prompt, f.context[0]])(CW(drawDetails(node, mk({ phase: "running", genTps: 5.21, promptTps: 8.4, requestsProcessing: 0,'
     ' ctxMax: 32768, ctxServed: 32768, ctxTrained: 1048576, slotConfig: IS }), { fold: true })).facts),'
     ' CW(drawDetails(node, mk({ phase: "running", noMetrics: true, ctxMax: 32768, ctxTrained: 1048576, slotConfig: IS }), { fold: true })).facts.speed]',
     _j([[["speed", "prompt", "context", "gpu", "ram", "slots"], ["5.21 t/s", f"{_en('tpsLastLabel')} 5.21 t/s"], ["8.4 t/s", ""], "32.8k of 1049k"],
         [_en("cwSpeedUnread"), _en("cwSpeedNoMetrics").replace("'", "&#39;")]]),
     "issue #139: у сборки InferSSD — скорость (последний запрос, держится между запросами), чтение запроса и контекст (окно из обученного), как у "
     "llama.cpp; сервер без метрик — «не измерена» и слова почему; negative: не ноль и не прочерк"),
    # Issue #134: a gemma assembly of 5000 for 3 requests read «5k / 131k · set / trained» after its start and «1.8k / 131k» under the
    # same words once its server said its window — two «set» of one assembly. One rule, said in words: the window of one request as the
    # running server says it (ctxServed), else the window its settings ask for; the words say which.
    ("win_context_says_whose_window",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }] });'
     ' const G = { RUNNER: "llama-server", MODEL_FILE: "gemma-4-12B-Q5_K_M.gguf", CTX_SIZE: "5000", PARALLEL: "3" };',
     '[CW(drawDetails(node, mk({ phase: "running", ctxMax: 1792, ctxServed: 1792, ctxTrained: 131072, slotConfig: G }), { fold: true })).facts.context,'
     ' CW(drawDetails(node, mk({ phase: "running", ctxMax: 5000, ctxServed: null, ctxTrained: 131072, slotConfig: G }), { fold: true })).facts.context,'
     ' CW(drawDetails(node, mk({ phase: "stopped", ctxMax: 5000, ctxServed: null, ctxTrained: 131072, slotConfig: G }), { fold: true })).facts.context ?? null,'
     ' CW(drawDetails(node, mk({ phase: "running", ctxMax: 5000, ctxServed: 0, ctxTrained: 131072, slotConfig: G }), { fold: true })).facts.context,'
     ' CW(drawDetails(node, mk({ phase: "running", ctxMax: 5000, ctxServed: -1, ctxTrained: 131072, slotConfig: G }), { fold: true })).facts.context]',
     _j([["1.8k of 131k", _en_count("cellRowCtxServed", "1,792") + _TRAINED], ["5k of 131k", _en_count("cellRowCtxSet", "5,000") + _TRAINED], None,
         ["5k of 131k", _en_count("cellRowCtxSet", "5,000") + _TRAINED], ["5k of 131k", _en_count("cellRowCtxSet", "5,000") + _TRAINED]]),
     "issue #134: окно, которое сказал работающий сервер, — «на запрос, так говорит сервер»; окно настроек (сервер ещё не сказал) — «задан»; "
     "и у обоих названо, на сколько модель обучена; negative: 0 или не окно (-1) от сервера — не его слово и не прячет окно настроек; "
     "у стоящей показателей нет (issue #676)"),
    ("win_inferssd_row_decides",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }, { id: "inferssd" }] });',
     'Object.keys(CW(drawDetails(node, mk({ phase: "running", requestsProcessing: 0, ctxMax: 32768, ctxTrained: 1048576,'
     ' slotConfig: { RUNNER: "inferssd", MODEL_FILE: "D/m/Q8_0/D-00001-of-00010.gguf" } }), { fold: true })).facts)',
     '["gpu","ram","slots"]',
     "issue #139, negative: факты решает строка реестра контроллера — строка без tokenContext (реестр до правки) не даёт ни скорости, ни "
     "окна, у страницы нет своего особого случая для InferSSD"),
    ("win_stopped_overview_has_figures",
     "",
     'CW(drawDetails(node, mk({ phase: "stopped" }), { fold: true })).overviewEmpty',
     'null',
     "negative: у стоящей ячейки с моделью слов «чисел нет: нет модели» нет — её состояние говорит «Состояние»"),
    ("win_log_tail_running_and_parked",
     "",
     '[CW(drawDetails(node, mk({ phase: "running" }), { fold: true })).tail, CW(drawDetails(node, mk({ phase: "stopped" }), { fold: true })).tail, '
     'CW(drawDetails(node, mk({ phase: "error", crash: { count: 2, at: "2026-12-24T13:09:32+0400", reason: "E oom" } }), { fold: true })).tail]',
     '[["c22001","1",""],["c22001","",""],["c22001","","2026-12-24T13:09:32+0400"]]',
     "positive: во вкладке «Журнал» — журнал сервера с машины (cell-log.js); у работающей он помечен живым — тик его перечитывает, "
     "у стоящей — нет; у упавшей назван момент падения: новое падение — журнал читается снова (#764)"),
    ("win_log_tail_not_for_reserved_or_engine",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }, { id: "ollama", engineCell: true, labelKey: "engineOllama", icon: "🟠" }] }); const withEngine = { ...node, engines: [ENG({ models: [MDL({ loaded: true })] })] };',
     '[CW(drawDetails(node, { cellId: "c22001", port: null, isSlot: true, phase: "reserved" }, { fold: true })).tail, (h => [CW(h).runner, CW(h).tail])(drawDetails(withEngine, mk({ phase: "running", slotConfig: { RUNNER: "ollama", ENGINE_MODEL: "qwen3:8b", ENGINE_PORT: "11434" } }), { fold: true }))]',
     '[[],["ollama",[]]]',
     "negative: у ячейки без модели журнала нет; у ячейки движка (её панели — ollama) — тоже: журнал её модели — журнал движка, не её"),
    ("win_chat_running_llama",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true, talk: { modes: ["heard-chat", "text-chat"], turns: 8 } }] });',
     '(w => [w.chat, w.chatPage, w.panels])(CW(drawDetails(node, mk({ phase: "running" }), { fold: true })))',
     '[["c22001", "8", "idle"], "", ["log", "talk"]]',
     "positive (1.3.624): работающая ячейка-чат llama.cpp — во вкладке «Разговор» текстовый чат, ход разговора на 8 сообщений; "
     "negative (2026-11-08): своей страницы llama.cpp нет — ячейка слушает петлю своей машины, браузер до неё не дойдёт"),
    ("win_chat_held_with_the_cells_model",
     'st.setState({ ...st.state, runners: ["llama-server", "vllm"].map((id) => ({ id, tokenContext: true, modelField: id === "vllm" ? "VLLM_MODEL" : "MODEL_FILE", talk: { modes: ["text-chat"], turns: 8 } })) });',
     '''await (async () => { const { CELL_CHAT } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-chat.js").href); const talk = () => { const s = CELL_CHAT.of("c22001"); return [s.turns.length, s.draft]; };
        const draw = (phase, file, more = {}) => CW(drawDetails(node, mk({ phase, model: file.split("/").pop(), modelPath: file, slotConfig: { RUNNER: "llama-server", MODEL_FILE: file }, ...more }), { fold: true })).chatModel;
        const states = (file, onDisk) => [...new Set([["stopped"], ["warming", { modelPath: onDisk }], ["running", { modelPath: onDisk }], ["error", { modelPath: onDisk }], ["stopped"]].map(([phase, more]) => draw(phase, file, more)))];
        CELL_CHAT.cells.delete("c22001"); CELL_CHAT.keep("c22001", { turns: [{ role: "user", text: "2+2?" }, { role: "assistant", text: "4" }], draft: "half a word" });
        const said = { library: states("Qwen3.8/basalt/IQ3_XXS/Qwen3.8-IQ3_XXS.gguf", "/home/u/models/Qwen3.8/basalt/IQ3_XXS/Qwen3.8-IQ3_XXS.gguf"), kept: talk() }; said.other = [draw("stopped", "Hermes-4/nous/Q4/Hermes-4-Q4.gguf"), talk()];
        said.own = states("/srv/own/Qwen3.8.gguf", "/mnt/disk/own/Qwen3.8.gguf"); said.field = draw("running", "/hub/snapshots/1f/m", { slotConfig: { RUNNER: "vllm", VLLM_MODEL: "Qwen/Qwen3.8-9B" } });
        CELL_CHAT.cells.delete("c22001"); return said; })()''',
     '{"library":["Qwen3.8/basalt/IQ3_XXS/Qwen3.8-IQ3_XXS.gguf"],"kept":[2,"half a word"],"other":["Hermes-4/nous/Q4/Hermes-4-Q4.gguf",[0,""]],"own":["/srv/own/Qwen3.8.gguf"],"field":"Qwen/Qwen3.8-9B"}',
     "разговор держится с моделью, которую называют настройки сборки, и это имя одно во всех её состояниях (#746): у стоящей запись называет файл как настройки, "
     "у живой — полным путём на диске машины, и разговор с набранным текстом пропадал, когда модель запускалась, отвечала или уходила с карты; "
     "defect-history (2026-10-26): сборке дали другую модель — её разговор начинается заново (cell-chat.js heldWith)"),
    ("win_chat_stopped_llama",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true, talk: { modes: ["heard-chat", "text-chat"], turns: 8 } }] });',
     '(w => [w.chat, w.chatPage])(CW(drawDetails(node, mk({ phase: "stopped" }), { fold: true })))',
     '[["c22001","8","off"],""]',
     "стоящая — чат есть, но выключен (сказано, что запустить); negative: ссылки на страницу, которой сейчас нет, нет"),
    ("win_chat_not_for_embeddings",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true, talk: { modes: ["heard-chat", "text-chat"], turns: 8 } }] });',
     '(w => [w.chat, w.panels])(CW(drawDetails(node, mk({ phase: "running", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf", ENABLE_EMBEDDINGS: "1" } }), { fold: true })))',
     '[[], ["log"]]',
     "negative: сервер эмбеддингов того же раннера — не чат: ни чата, ни панели вкладки «Разговор»"),
    ("win_chat_running_engine",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }, { id: "ollama", engineCell: true, labelKey: "engineOllama", icon: "🟠", talk: { modes: ["text-chat"], turns: 8 } }] }); const withEngine = { ...node, engines: [ENG({ models: [MDL({ loaded: true })] })] }; const eng = (kinds, phase = "running") => CW(drawDetails(withEngine, mk({ phase, model: "", modelPath: "", cellMeta: kinds ? { engine: "ollama", kinds } : {}, slotConfig: { RUNNER: "ollama", ENGINE_MODEL: "qwen3:8b", ENGINE_PORT: "11434" } }), { fold: true }));',
     '(w => [w.chat, w.chatPage, w.chatModel, w.panels.includes("talk")])(eng(["llm"]))',
     '[["c22001","8","idle"],"","qwen3:8b",true]',
     "positive (1.3.643, просьба владельца 2026-10-26): работающая ячейка Ollama с моделью-чатом — во вкладке «Разговор» "
     "текстовый чат; negative: своей страницы, как у llama.cpp, у неё нет. defect-history (1.3.646, живая проверка "
     "2026-10-26): запись ячейки движка модели не называет (model и modelPath пусты, как здесь) — разговор держится с "
     "ENGINE_MODEL; был пустым, и разговор пережил бы ячейку на этом порту"),
    ("win_chat_not_for_engine_embeddings",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }, { id: "ollama", engineCell: true, labelKey: "engineOllama", icon: "🟠", talk: { modes: ["text-chat"], turns: 8 } }] }); const withEngine = { ...node, engines: [ENG({ models: [MDL({ loaded: true })] })] }; const eng = (kinds, phase = "running") => CW(drawDetails(withEngine, mk({ phase, model: "", modelPath: "", cellMeta: kinds ? { engine: "ollama", kinds } : {}, slotConfig: { RUNNER: "ollama", ENGINE_MODEL: "qwen3:8b", ENGINE_PORT: "11434" } }), { fold: true }));',
     '(w => [w.chat, w.panels.includes("talk")])(eng(["embed"]))',
     '[[],false]',
     "negative: модель векторов в движке (ячейка сказала kinds embed) — не чат: ни чата, ни панели узла «Разговор»"),
    ("win_chat_engine_job_not_said",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true }, { id: "ollama", engineCell: true, labelKey: "engineOllama", icon: "🟠", talk: { modes: ["text-chat"], turns: 8 } }] }); const withEngine = { ...node, engines: [ENG({ models: [MDL({ loaded: true })] })] }; const eng = (kinds, phase = "running") => CW(drawDetails(withEngine, mk({ phase, model: "", modelPath: "", cellMeta: kinds ? { engine: "ollama", kinds } : {}, slotConfig: { RUNNER: "ollama", ENGINE_MODEL: "qwen3:8b", ENGINE_PORT: "11434" } }), { fold: true }));',
     '[eng(null), eng(null, "stopped")].map((w) => [w.chat, w.panels.includes("talk")])',
     '[[[],false],[[],false]]',
     "negative: ячейка движка не сказала, что делает её модель — работающая без kinds в отчёте и стоящая (её работу движок "
     "называет при загрузке): работа не названа, и чата нет — не сказано не значит «чат»"),
    ("win_chat_page_for_no_firewall",
     'st.setState({ ...st.state, runners: [{ id: "llama-server", tokenContext: true, talk: { modes: ["heard-chat", "text-chat"], turns: 8 } }] });',
     '[{ state: "restricted", allowedFrom: ["10.0.0.20"] }, { state: "blocked" }, { state: "all", allowedFrom: ["Anywhere"] }, { state: "unknown" }, undefined]'
     '.map((fw) => CW(drawDetails(node, mk({ phase: "running", firewall: fw }), { fold: true })).chatPage)',
     '["","","","",""]',
     "negative (2026-11-08): ссылки на свою страницу llama.cpp нет при любом слове о брандмауэре — ячейка слушает петлю своей "
     "машины; до шага 7 ссылка была там, где порт открыт всем или брандмауэр не прочитан"),
    ("win_address_only_with_ip",
     "",
     '(w => [w.address, "copy" in w.items])(CW(m.nodeServerCardHtml({ ...node, ip: "" }, mk({ phase: "stopped" }), { fold: true })))',
     '["",false]',
     "negative: адрес машины не известен — ни адреса под именем, ни пункта «скопировать» (один «:22001» читался бы как адрес)"),
]


def _esc(text):
    """What escapeHtml (utils.js) makes of a text inside an element or an attribute."""
    return (text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")
            .replace("'", "&#39;"))


# ── the page a cell serves itself, linked from its card's control row (cell-page.js PageCell.buttonHtml, 1.3.613). The
# runner's row and its pattern are the program's own (contract/controller.json): the card reads the form the save checks. ──

_PAGE_TR = json.dumps([{"id": "personaplex", "page": {"field": "PAGE_URL", "pattern": Contract.table("controller")["pagePattern"]}},
                       {"id": "minicpm-omni", "live": {"protocol": "minicpm-omni"}}])
_PAGE_SETUP = ('const TR = ' + _PAGE_TR + '; st.setState({ config: {}, runners: TR, talkModes: [], artifacts: [], models: [], paths: {} });'
               ' const PAGE = (h) => { const row = (norm(h).match(/<div class="node-ctrl-row">(.*?)<\\/div>/) || [])[1] || "";'
               ' const on = row.match(/<a class="node-action-btn ok page"[^>]*>/);'
               ' if (on) { const a = (n) => (on[0].match(new RegExp(" " + n + \'="([^"]*)"\')) || [])[1] ?? null;'
               ' return { t: a("data-t"), id: a("data-t-id"), href: a("href"), target: a("target"),'
               ' afterStop: row.indexOf("cell-page") > row.indexOf("cell-stop"), beforeDelete: row.indexOf("cell-page") < row.lastIndexOf("⟦delete⟧") }; }'
               ' const off = row.match(/<button class="node-action-btn muted" type="button" disabled title="([^"]*)">⟦page⟧/);'
               ' return off ? { off: off[1] } : null; };')
_PP_CFG = 'RUNNER: "personaplex", MODEL_FILE: "personaplex-7b-v1/nvidia/BF16"'
PINS += [
    ('page_link_running_personaplex', _PAGE_SETUP,
     'PAGE(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { ' + _PP_CFG + ', PAGE_URL: "https://personaplex.example.org" } })))',
     json.dumps({"t": "cell-page", "id": "c22001", "href": "https://personaplex.example.org", "target": None,
                 "afterStop": True, "beforeDelete": True}),
     'positive: a running cell of a runner that serves a page links it from its control row — at the address its own '
     'config names, in this tab'),
    ('page_link_stopped_personaplex', _PAGE_SETUP,
     'PAGE(m.nodeServerCardHtml(node, mk({ phase: "stopped", slotConfig: { ' + _PP_CFG + ', PAGE_URL: "https://personaplex.example.org" } })))',
     json.dumps({"off": _esc(_en("pageOpenStopped"))}),
     'negative: the same cell stopped: ⟦public⟧ shut, saying why'),
    ('page_link_needs_address', _PAGE_SETUP,
     'PAGE(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { ' + _PP_CFG + ' } })))',
     json.dumps({"off": _esc(_en("pageNeedsUrl").replace("{field}", "PAGE_URL"))}),
     "negative: a running cell whose config names no address: ⟦public⟧ shut, saying where to write one — no link to the "
     "cell's own plain http"),
    ('page_link_not_for_minicpm', _PAGE_SETUP,
     'PAGE(m.nodeServerCardHtml(node, mk({ phase: "running", slotConfig: { RUNNER: "minicpm-omni", '
     'MODEL_FILE: "MiniCPM-o-4_5-gguf/openbmb/Q4_K_M/MiniCPM-o-4_5-Q4_K_M.gguf", PAGE_URL: "https://personaplex.example.org" } })))',
     'null',
     'negative: a runner that serves no page gets no ⟦public⟧, whatever its config holds'),
]


# The start of a cell in its folded line (2026-10-18, the owner: "when I start a cell, do not widen it by itself — only in the same thin
# line say the same as the card says, without the name of the model, so it comes out shorter"). A copy, a load and a warm-up used to open
# the full card; the line keeps the cell, a strip under its name carries the card's own status line, and the window holds the card whole.
STRIP_OF = (' const mode = (h) => (h.match(/data-fold-mode="([a-z]+)"/) || [])[1] || (h.startsWith("<article") ? "card" : "?");'
            ' const lineOf = (h) => h.slice(h.indexOf(\'<div class="fold-row cell-row\'), h.indexOf(\'<div class="cell-window-backdrop"\'));'
            ' const winOf = (h) => h.slice(h.indexOf(\'<div class="cell-window\'));')

PINS += [
    ("fold_downloading_strip",
     STRIP_OF,
     '(h => [mode(h), (lineOf(h).match(/<span class="msl-text" data-live-rowdl[^>]*>([^<]*)</) || [])[1], (lineOf(h).match(/<span class="msl-bar"><span style="width:([^"]*)"/) || [])[1],'
     ' (winOf(h).match(/<span class="msl-text" data-live-dl>([^<]*)</) || [])[1], (h.match(/class="fr-strip/g) || []).length,'
     ' (lineOf(h).match(/data-strip-name="([^"]*)"/) || [])[1]])'
     '(norm(m.nodeServerCardHtml(node, mk({ phase: "downloading", downloadingFile: "a-Q4_K_M-00001-of-00002.gguf (1/2)", downloadedBytes: 1.5 * 2 ** 30, totalBytes: 3 * 2 ** 30 }), { fold: true })))',
     '["line", "Q4_K_M-00001-of-00002.gguf (1/2) · 1.5/3.0 GB · 50%", "50%", null, 1, "a"]',
     "positive: копируемая модель в свёрнутой ленте остаётся СТРОКОЙ, а не раскрывается сама; под её именем — полоса и слова карточки без имени модели "
     "(«Q4_K_M-00001-of-00002.gguf (1/2) · 1.5/3.0 GB · 50%», ширина полосы 50%); окно хранит карточку с полной подписью файла; полоска одна"),
    ("fold_downloading_strip_whole_model",
     STRIP_OF + ' const GB = 2 ** 30;',
     '(h => (lineOf(h).match(/<span class="msl-text" data-live-rowdl[^>]*>([^<]*)</) || [])[1])'
     '(norm(m.nodeServerCardHtml(node, mk({ phase: "downloading", downloadingFile: "a-Q4_K_M-00002-of-00002.gguf (2/2)", downloadedBytes: 4.5 * GB, totalBytes: 6 * GB,'
     ' slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a/a-Q4_K_M-00001-of-00002.gguf" } }), { fold: true })))',
     json.dumps("Q4_K_M-00002-of-00002.gguf (2/2) · 4.5/6.0 GB · 75%"),
     "positive (issue #262): скаут шлёт ВЕСЬ объём старта и сколько его здесь — лента показывает эти цифры как есть (4.5 из 6.0 ГБ, 75%), не складывает части сама и от списка моделей не зависит; имя модели опущено"),
    ("fold_warming_strip",
     STRIP_OF,
     '(h => [mode(h), (lineOf(h).match(/<div class="fr-strip model-status-line" data-t="cell-row-strip">(.*?)<\\/div>/) || [])[1], lineOf(h).includes("msl-bar indeterminate"), (h.match(/class="fr-strip/g) || []).length])'
     '(norm(m.nodeServerCardHtml(node, mk({ phase: "warming" }), { fold: true })))',
     json.dumps(["line", '<span class="topology-spinner" aria-hidden="true"></span><span class="msl-bar indeterminate"><span></span></span><span class="msl-text" data-live-load>loading model into VRAM…</span>', True, 1]),
     "positive: прогрев (модель грузится в память) — строка, под ней те же слова карточки «loading model into VRAM…» со спиннером и бегущей полосой"),
    ("fold_loading_strip",
     STRIP_OF,
     '(h => [mode(h), (lineOf(h).match(/<span class="msl-text"(?: data-live-load)?>([^<]*)</) || [])[1], (h.match(/class="fr-strip/g) || []).length])'
     '(norm(m.nodeServerCardHtml(node, mk({ phase: "loading" }), { fold: true })))',
     json.dumps(["line", _en("topologyRemoteLoading"), 1]),
     "positive: загрузка (не копирование и не прогрев) — тоже строка со словами карточки"),
    ("fold_no_strip_when_quiet",
     STRIP_OF,
     '["running", "stopped", "reserved"].map((phase) => { const h = norm(m.nodeServerCardHtml(node, mk({ phase }), { fold: true })); return [mode(h), h.includes("fr-strip"), h.includes("data-live-rowdl")]; })',
     json.dumps([["line", False, False], ["line", False, False], ["line", False, False]]),
     "negative: работает, стоит, зарезервирована — строка прежняя, без полоски: ей нечего сказать"),
    ("fold_no_strip_when_starting_line",
     STRIP_OF,
     '(h => [mode(h), h.includes("fr-strip"), h.includes(\'disabled aria-busy="true"\')])(norm(m.nodeServerCardHtml(node, mk({ phase: "starting" }), { fold: true })))',
     json.dumps(["line", False, True]),
     "negative: «starting» уже сказан самой строкой — её заблокированный тумблер крутится; полоски со вторым спиннером нет (она — для того, ради чего "
     "раскрывалась полная карточка: копирование, загрузка, прогрев)"),
    ("fold_no_strip_when_failed",
     STRIP_OF,
     '["error", "broken"].map((phase) => { const h = norm(m.nodeServerCardHtml(node, mk({ phase, lastError: "boom", status: { error: "dead" } }), { fold: true })); return [mode(h), (lineOf(h).match(/<div class="(fold-row cell-row[^"]*)"/) || [])[1], h.includes("fr-strip")]; })',
     json.dumps([["line", "fold-row cell-row parked failed", False], ["line", "fold-row cell-row running failed", False]]),
     "negative: упавшая и сломанная — красная строка, как была, без полоски запуска"),
    ("fold_downloading_crashed_full",
     STRIP_OF,
     '(h => [mode(h), h.includes("fr-strip")])(norm(m.nodeServerCardHtml(node, mk({ phase: "downloading", crash: { count: 2, at: "12:00", reason: "Xid 8" } }), { fold: true })))',
     json.dumps(["card", False]),
     "negative: копируется, но падала — полная карточка со счётчиком падений: беда не сворачивается в строку"),
    ("fold_downloading_deleting_full",
     STRIP_OF + ' rc._deletingSlots.add("c22001");',
     '(h => [mode(h), h.includes("fr-strip")])(norm(m.nodeServerCardHtml(node, mk({ phase: "downloading" }), { fold: true })))',
     json.dumps(["card", False]),
     "negative: удаляется — это движение со своей строкой «Removing…» в карточке: полоски запуска нет, карточка полная"),
    ("fold_downloading_unfolded_lane_same_card",
     STRIP_OF,
     '(h => [mode(h), h.includes("fr-strip"), (h.match(/<span class="msl-text" data-live-dl>([^<]*)</) || [])[1]])'
     '(norm(m.nodeServerCardHtml(node, mk({ phase: "downloading", downloadingFile: "a-Q4_K_M-00001-of-00002.gguf (1/2)", downloadedBytes: 1.5 * 2 ** 30, totalBytes: 3 * 2 ** 30 }), { fold: false })))',
     json.dumps(["card", False, "a-Q4_K_M-00001-of-00002.gguf (1/2) · 1.5/3.0 GB · 50%"]),
     "negative: лента «full» (или автотест) — карточка та же, что была: с полной подписью файла, без полоски"),
    ("fold_machine_eye_keeps_starting_cell",
     STRIP_OF + ' cf.CARD_FOLD.hideIdle.add("h1");',
     '(h => [h.includes("data-cell-hidden"), h.includes("fr-strip")])(norm(m.nodeServerCardHtml(node, mk({ phase: "downloading" }), { fold: true })))',
     json.dumps([False, True]),
     "positive: глаз машины («прятать не запущенные») запускаемую ячейку не прячет — она в движении, и строка с полоской видна"),
]

# The chip of a STOPPED cell says how much memory a start takes. llama.cpp-omni's GGUF weighs 4.7 GB and its cell takes
# 12.5 (the audio, speech and vision parts, the engine's own memory): the chip sized it by the file, the form's bar beside
# it said 12.5. The registry holds the measured figure (vramPlan.fixedMiB); the chip reads it, and only a runner that has
# one: a plain llama.cpp cell, and a runner with no fixed plan, still say "≈ the file's size".
_PLAN_SETUP = (
    r'st.setState({ config: {}, runners: [{ id: "llama-server" }, { id: "minicpm-omni", gpuOnly: true, vramPlan: { fixedMiB: 12800 } },'
    r' { id: "personaplex", gpuOnly: true, vramPlan: { fixedMiB: 20480 } }, { id: "gr00t", gpuOnly: true }], artifacts: [], models: [], paths: {} });'
    r' const chip = (h) => { const x = h.match(/<span class="mbadge mbadge-(vram-est|vram)" data-t="cell-gpu" data-t-state="\w+"(?: title="([^"]*)")?>([^<]*)<\/span>/); return x ? [x[1], x[3], x[2] ?? null] : null; };'
    r' globalThis.__card = (extra) => chip(norm(m.nodeServerCardHtml(node, mk({ phase: "stopped", ...extra }))));'
    r' globalThis.__line = (extra) => { const row = (norm(m.nodeServerCardHtml(node, mk({ phase: "stopped", ...extra }), { fold: true })).match(/<div class="fold-row[^>]*>.*?<\/div>/) || [""])[0];'
    r' const x = row.match(/<span class="mbadge mbadge-([a-z-]+)" data-t="cell-gpu"[^>]*>([^<]*)<\/span>/); return x ? [x[1], x[2]] : null; };'
)
_PLAN_GGUF = (r'{ slotConfig: { RUNNER: "minicpm-omni", MODEL_FILE: "MiniCPM-o-4_5-gguf/openbmb/Q4_K_M/MiniCPM-o-4_5-Q4_K_M.gguf" },'
              r' modelSizeBytes: 5025725440 }')

PINS += [
    ("plan_chip_stopped_cell_wears_the_registry_figure",
     _PLAN_SETUP,
     r'(() => { const gguf = ' + _PLAN_GGUF + r', folder = { slotConfig: { RUNNER: "personaplex", MODEL_FILE: "personaplex-7b-v1/nvidia/SAFETENSORS" } };'
     r' return [globalThis.__card(gguf), globalThis.__card(folder), globalThis.__line(gguf), globalThis.__line(folder)]; })()',
     json.dumps([["vram-est", "GPU ≈12.5G", _esc(_en("vramPlanChipTitle"))], ["vram-est", "GPU ≈20.0G", _esc(_en("vramPlanChipTitle"))],
                 ["vram-est", "GPU ≈12.5G"], ["vram-est", "GPU ≈20.0G"]], ensure_ascii=False),
     "positive: стоящая ячейка llama.cpp-omni — значок GPU ≈12.5G из плана реестра, а не ≈4.7G по файлу в 4,7 ГБ; ячейка PersonaPlex (папка, размера файла нет) — "
     "≈20.0G вместо одного «⚡ GPU»; в строке тот же значок; подсказка называет замер, а не размер файла"),
    ("plan_chip_only_where_the_registry_has_a_plan",
     _PLAN_SETUP,
     r'(() => { const size = 5025725440; return [globalThis.__card({ modelSizeBytes: size }),'
     r' globalThis.__card({ phase: "running", gpuIndexes: [0], gpuMem: { "0": 13000 }, modelSizeBytes: size, slotConfig: { RUNNER: "minicpm-omni" } }).slice(0, 2),'
     r' globalThis.__card({ modelSizeBytes: size, slotConfig: { RUNNER: "gr00t" } }), globalThis.__line({ modelSizeBytes: size }),'
     r' globalThis.__card({ phase: "running", modelSizeBytes: size, slotConfig: { RUNNER: "minicpm-omni" } })]; })()',
     json.dumps([["vram-est", "GPU ≈4.7G", _esc(_en("vramEstChipTitle"))], ["vram", "GPU 12.7G"], ["vram-est", "GPU ≈4.7G", _esc(_en("vramEstChipTitle"))],
                 ["vram-est", "GPU ≈4.7G"], None], ensure_ascii=False),
     "negative: обычная ячейка llama.cpp и раннер без фиксированного плана — по-прежнему ≈ размер файла со старой подсказкой; "
     "работающая ячейка со своим планом показывает ЖИВУЮ видеопамять (12.7G), а не план; boundary: работающая, у которой память ещё не замерена, — "
     "значка «≈» нет: GPU 0 без оценки (план — оценка до старта, а не замена замера)"),
]

# A stopped Strata cell takes its card's free memory, as the bench lays it (CellFit "free"): its line's badge said the
# pack's files — "≈87.2G" of video memory for an 87 GB pack on a 32 GB card (2026-10-26).
_FREE_SETUP = (
    r'st.setState({ ...st.state, runners: [{ id: "llama-server", llamaConfig: true }, { id: "strata", gpuOnly: true, oneCard: true, keepsRam: true,'
    r' vramPlan: { takesFree: true, floorMiB: 6144, reserveField: "STRATA_VRAM_RESERVE_MIB" } }] });'
    r' globalThis.__box = (gpus, extra) => { const n = { ...node, gpus };'
    r' const h = drawPair(n, mk({ phase: "stopped", modelSizeBytes: 87.2 * 2 ** 30, ...extra }), { fold: true });'
    r' const row = (norm(h).match(/<div class="fold-row[^>]*>.*?<\/div>/) || [""])[0];'
    r' return (MEM(row).find((b) => b[0] === "gpu") || []).slice(1); };'
    r' globalThis.__cards = [{ index: 0, name: "RTX", memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, name: "RTX", memoryTotalMiB: 32607, memoryUsedMiB: 447 }];'
)
_STRATA = r'{ RUNNER: "strata", MODEL_FILE: "U/k-00001-of-00003.gguf", ENV: "CUDA_VISIBLE_DEVICES=1"'

PINS += [
    ("free_runner_expects_its_cards_room",
     _FREE_SETUP,
     r'[globalThis.__box(globalThis.__cards, { slotConfig: ' + _STRATA + r' } }),'
     r' globalThis.__box(globalThis.__cards, { slotConfig: { ...' + _STRATA + r' }, STRATA_VRAM_RESERVE_MIB: "4096" } })]',
     json.dumps([["vram-est", "expected", "GPU ≈31.4G"], ["vram-est", "expected", "GPU ≈27.4G"]], ensure_ascii=False),
     "defect-history (2026-10-26): стоящая ячейка Strata в строке ждёт свободное своей карты (32 607 − 447 МиБ = 31,4 ГиБ) "
     "за вычетом запаса (4096 МиБ → 27,4 ГиБ) — как её кладёт страница машины; было ≈87.2G — размер файлов пакета на карте в 32 ГБ"),
    ("free_runner_says_no_figure_it_does_not_have",
     _FREE_SETUP,
     r'[globalThis.__box([{ index: 1, name: "RTX" }], { slotConfig: ' + _STRATA + r' } }),'
     r' globalThis.__box([{ index: 0, name: "RTX", memoryTotalMiB: 24576, memoryUsedMiB: 0 }], { slotConfig: ' + _STRATA + r' } }),'
     r' globalThis.__box(globalThis.__cards, { slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf" }, modelSizeBytes: 7.5 * 2 ** 30 })]',
     json.dumps([["mem-unknown", "idle", "GPU —"], ["mem-unknown", "idle", "GPU —"], ["vram-est", "expected", "GPU ≈7.5G"]], ensure_ascii=False),
     "negative: свободное место её карты не сказано, или карты 1 на машине нет — прочерк, а не размер файлов и не 0; "
     "сборка llama.cpp по-прежнему ждёт размер своего файла"),
]

PINS += [
    ("mem_running_says_ram_and_gpu",
     "",
     'MEM(norm(drawPair(node, mk({ phase: "running", gpuIndexes: [0], gpuMem: { "0": 4096 }, ramBytes: 3e9 }))))',
     json.dumps([["ram", "ram", "held", "RAM 2.8G"], ["gpu", "vram", "held", "GPU 4.0G"]]),
     "positive: работающая ячейка говорит память двумя значками — сколько держит в RAM (то, что сказал скаут: 3e9 байт = 2.8G) и сколько на карте (4096 МиБ = 4.0G); RAM первым"),
    ("mem_running_old_scout_has_no_ram",
     "",
     'MEM(norm(drawPair(node, mk({ phase: "running", gpuIndexes: [0], gpuMem: { "0": 4096 } }))))',
     json.dumps([["ram", "mem-unknown", "unknown", "RAM —"], ["gpu", "vram", "held", "GPU 4.0G"]]),
     "negative: скаут старше 2.35 не говорит память ячейки — «RAM —», прочерк, а не 0 (ноль сказал бы, что ячейка ничего не держит); GPU это не трогает"),
    ("mem_running_cards_not_read",
     "",
     'MEM(norm(drawPair({ ...node, gpus: [] }, mk({ phase: "running", ramBytes: 3e9 }))))',
     json.dumps([["ram", "ram", "held", "RAM 2.8G"], ["gpu", "mem-unknown", "unknown", "GPU —"]]),
     "negative: машина, у которой карты не прочитаны (нет драйвера NVIDIA, macOS), не даёт GPU-цифры — «GPU —», а не 0, который сказал бы «на карте ничего»"),
    ("mem_running_cpu_cell_holds_zero_on_the_card",
     "",
     'MEM(norm(drawPair(node, mk({ phase: "running", ramBytes: 13e9 }))))',
     json.dumps([["ram", "ram", "held", "RAM 12.1G"], ["gpu", "mem-zero", "none", "GPU 0"]]),
     "positive: работающая CPU-ячейка на машине с прочитанными картами — «GPU 0» без цвета (замер: на карте ничего), RAM 12.1G"),
    ("mem_parked_cpu_cell_expects_ram",
     "",
     'MEM(norm(drawPair(node, mk({ modelSizeBytes: 13e9, slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf", N_GPU_LAYERS: "0" } }))))',
     json.dumps([["ram", "ram-est", "expected", "RAM ≈12.1G"], ["gpu", "mem-zero", "none", "GPU 0"]]),
     "positive: стоящая CPU-ячейка (N_GPU_LAYERS=0): веса лягут в RAM — оценка по размеру файла «RAM ≈12.1G» (пунктир), на карте ничего — «GPU 0»; а не «≈12.1G» без слова, куда"),
    ("mem_line_of_a_warming_cell_holds_what_the_process_holds",
     "",
     'MEM(norm(drawPair(node, mk({ phase: "warming", gpuIndexes: [0], gpuMem: { "0": 2048 }, ramBytes: 1e9, modelSizeBytes: 8e9 }), { fold: true })))',
     '[["ram", "ram", "held", "RAM 0.9G"], ["gpu", "vram", "held", "GPU 2.0G"]]',
     "positive: строка ячейки, что прогревается (процесс уже держит память: видеокарта и RAM растут), и вкладка «Память» её окна говорят замеры, "
     "а не оценку по файлу (≈7.5G): процесс есть — это то, что он держит сейчас"),
    ("mem_reserved_port_has_no_badges",
     "",
     'MEM(norm(drawPair(node, { cellId: "c22001", port: null, isSlot: true, phase: "reserved" }, { fold: true })))',
     "[]",
     "negative: зарезервированная ячейка без модели — ни RAM, ни GPU: нечего сказать (ни «—», ни нуля)"),
]

PINS += [
    ("fold_switch_words",
     "",
     "[\"stopped\", \"running\"].map((ph) => (norm(drawPair(node, mk({ phase: ph }), { fold: true })).match(/class=\"fr-switch\"[^>]* title=\"([^\"]*)\" aria-label=\"([^\"]*)\"/) || []).slice(1)).concat([(norm(drawPair(node, { cellId: \"c22001\", port: null, isSlot: true, phase: \"reserved\" }, { fold: true })).match(/class=\"fr-switch\"[^>]* title=\"([^\"]*)\"/) || [])[1]])",
     json.dumps([[_en("nodeStartServer")] * 2, [_en("nodeStopServer")] * 2, _en("nodeConfigureFirst")], ensure_ascii=False),
     "positive: тумблер говорит то же, что кнопки карточки — «запустить», «остановить», у зарезервированной «сперва настроить»"),
]

PINS += [
    ('age_short_boundaries',
     '',
     '[30, 89, 90, 7200, 3 * 86400, 36 * 3600, 35 * 3600 + 1800, 90 * 60, 89 * 60 + 59, -3600, "30", 47 * 3600, 48 * 3600].map((a) => m.hostAgeText({ lastSeen: typeof a === "string" ? String(1_700_000_100 - Number(a)) : 1_700_000_100 - a }))',
     json.dumps([_en("nodeScoutLastReport").replace("{ago}", a) for a in
                 ("30s", "89s", "1m", "2h", "3d", "1d", "35h", "1h", "89m", "0s", "30s", "1d", "2d")]),
     'boundary: короткий возраст (_ageShort) через возраст отчёта скаута — 89 с ещё секунды, 90 с уже «1m»; 89 мин 59 с ещё минуты, 90 мин «1h»; 35,5 ч ещё часы, 36 ч «1d», 47 ч «1d», 48 ч «2d»; будущее клампится в «0s»; строка — число. Раньше те же пороги пинились через ⚠ ячейки контроллера, ушедшую в шаге 6.9'),
]


# The machine a scout reports is a node of its own (docs/scout-split.md): it
# is drawn with or without GPUs, called a host, and says when its scout went
# silent — with the one action that is the operator's, forgetting it.
HOST = '{ id: "h2", name: "Box", ip: "10.0.0.6", role: "host", gpus: [], servers: [] }'
PINS += [
    ("host_age_text",
     "",
     "[null, undefined, 0, 45, 600, 7200, 200000].map((a) => m.hostAgeText({ lastSeen: a == null ? a : 1_700_000_100 - a }))",
     json.dumps([_en("nodeScoutNeverReported"), _en("nodeScoutNeverReported"), _ago("0s"), _ago("45s"),
                 _ago("10m"), _ago("2h"), _ago("2d")]),
     "boundary: нет отчёта — так и сказано; ноль секунд — настоящий отчёт прямо сейчас, а не отсутствие; дальше 45s / 10m / 2h / 2d"),
    ("host_age_text_without_a_node",
     "",
     "[m.hostAgeText(null), m.hostAgeText({}), m.hostAgeText({ ageSeconds: \"x\" })]",
     json.dumps([_en("nodeScoutNeverReported")] * 3),
     "negative: без узла, без возраста, с мусором вместо числа — «не отвечал», а не «NaNs»"),
    ("silent_host_says_so",
     "",
     f"(h => [h.includes('data-t=\"node-scout-silent\"'), h.includes('data-scout-disconnect'), "
     f"h.includes('data-live-hostage>' + m.hostAgeText({{ ageSeconds: 600 }}) + '<')])"
     f"(norm(m.hostSilenceHtml({{ ...{HOST}, online: false, ageSeconds: 600 }})))",
     "[true,false,true]",
     "positive: скаут молчит — у узла баннер с возрастом отчёта; negative: ✕ в баннере больше нет — он один, в шапке узла"),
    ("host_node_has_one_disconnect_cross",
     f"st.setTopology({{ ...st.topology, nodes: [{HOST}, {{ id: \"controller\", role: \"controller\", name: \"Ctl\", online: true }}] }});",
     "(h => [(h.match(/data-scout-disconnect=\"h2\"/g) || []).length, h.includes('data-scout-disconnect=\"controller\"'), "
     "h.includes('data-t=\"node-disconnect\"')])(m.nodesLaneHtml())",
     "[1,false,true]",
     "positive: у машины со скаутом ровно один ✕ — «отключить скаут», в шапке; negative: у контроллера его нет — он не скаут"),
    ("incidents_button_left_the_controller_node",
     f"st.setTopology({{ ...st.topology, nodes: [{HOST}, {{ id: \"controller\", role: \"controller\", name: \"Ctl\", online: true }}] }});",
     "(h => [h.includes('data-ctrl-incidents'), h.includes('data-board-incidents'), h.includes('node-incidents-btn')])(m.nodesLaneHtml())",
     "[false,false,false]",
     "кнопки инцидентов в шапках узлов нет — она у всей доски, в строке Model servers: узел контроллера уходит, "
     "когда ячейки его машины переезжают к её скауту"),
    ("server_stats_on_the_controller_machine",
     f"st.setTopology({{ ...st.topology, nodes: [{{ id: \"controller\", role: \"controller\", name: \"Ctl\", online: true, gpus: [], servers: [] }}, {HOST}, {{ ...{HOST}, id: \"h3\", name: \"Own\", controllerMachine: true }}] }});",
     "(h => { const at = (id) => h.slice(h.indexOf('data-node-id=\"' + id + '\"')); const own = at('h3'); const ctl = h.slice(h.indexOf('data-node-id=\"controller\"'), h.indexOf('data-node-id=\"h2\"')); "
     "const box = h.slice(h.indexOf('data-node-id=\"h2\"'), h.indexOf('data-node-id=\"h3\"')); "
     "return [(h.match(/data-ctrl-server-stats/g) || []).length, own.includes('data-ctrl-server-stats'), own.includes('data-ctrl-stats-toggle'), "
     "ctl.includes('data-ctrl-server-stats'), box.includes('data-ctrl-server-stats'), box.includes('data-ctrl-stats-toggle')]; })(m.nodesLaneHtml())",
     "[1,true,true,false,false,false]",
     "панель Server stats (процессор, память, сеть, диск, процессы машины контроллера) — у узла машины контроллера, "
     "с переключателем «Servers ▸»; negative: у узла контроллера её больше нет, у чужой машины — никогда"),
    ("controller_machine_by_its_node",
     f"st.setTopology({{ ...st.topology, nodes: [{HOST}, {{ ...{HOST}, id: \"h3\", controllerMachine: true }}] }});",
     "[m.isControllerMachine(\"h3\"), m.isControllerMachine(\"h2\"), m.isControllerMachine(\"ghost\"), m.isControllerMachine(\"controller\")]",
     "[true,false,false,false]",
     "машина контроллера — по метке её узла; negative: чужая машина, неизвестный id и старое слово «controller» — нет"),
    ("power_words_for_the_controller_machine",
     f"st.setTopology({{ ...st.topology, nodes: [{HOST}, {{ ...{HOST}, id: \"h3\", controllerMachine: true }}] }});",
     "[\"reboot\", \"poweroff\", \"schedule\"].flatMap((w) => [m.hostPowerTextKey(\"h3\", w), m.hostPowerTextKey(\"h2\", w)])",
     '["hostRebootConfirmController","hostRebootConfirmClient","hostPowerOffConfirmController","hostPowerOffConfirmClient","hostPowerSchedWarnController","hostPowerSchedWarnClient"]',
     "перезагрузка, выключение и его расписание машины контроллера — со словами «доска уйдёт вместе с ней»; "
     "negative: у чужой машины — обычные слова (раньше решало имя хоста — controller или старый id контроллера, — которого у узла больше нет)"),
    ("machine_at_an_address",
     'st.setTopology({ ...st.topology, server: { name: "Ctl-Display", ip: "10.0.0.5", hostname: "ctl-host" }, nodes: [{ id: "box-a", name: "box-a", ip: "10.0.0.5", controllerMachine: true }, { id: "box-b", name: "Box B", ip: "10.0.0.9" }] });',
     '["127.0.0.1", "localhost", "", "10.0.0.5", "10.0.0.9", "10.0.0.77"].map((a) => m.machineAt(a))',
     '[{"key":"box-a","name":"box-a","address":"10.0.0.5"},{"key":"box-a","name":"box-a","address":"10.0.0.5"},{"key":"box-a","name":"box-a","address":"10.0.0.5"},{"key":"box-a","name":"box-a","address":"10.0.0.5"},{"key":"box-b","name":"Box B","address":"10.0.0.9"},{"key":"10.0.0.77","name":"10.0.0.77","address":"10.0.0.77"}]',
     "машина по адресу — её узел и его имя (как называет её скаут): петля, пустой адрес и адрес контроллера — машина контроллера; "
     "адрес другой машины — её узел; незнакомый адрес — сам адрес, имя не придумывается; адрес — узла (где её ячейки), и у петли тоже; "
     "negative: старое имя контроллера «Ctl-Display» — нигде"),
    ("machine_at_without_its_scout",
     'st.setTopology({ ...st.topology, server: { name: "Ctl-Display", ip: "10.0.0.5", hostname: "ctl-host" }, nodes: [{ id: "box-b", name: "Box B", ip: "10.0.0.9" }] });',
     '[m.machineAt("127.0.0.1"), m.machineAt("10.0.0.5")]',
     '[{"key":"controller","name":"ctl-host","address":"10.0.0.5"},{"key":"controller","name":"ctl-host","address":"10.0.0.5"}]',
     "у машины контроллера нет скаута — имя компьютера, на котором работает контроллер (topology.server.hostname), а не его старое отображаемое имя"),
    ("machine_at_with_nothing_known",
     'st.setTopology({ ...st.topology, server: undefined, nodes: undefined });',
     '[m.machineAt("127.0.0.1"), m.machineAt("10.0.0.9")]',
     '[{"key":"controller","name":"127.0.0.1","address":"127.0.0.1"},{"key":"10.0.0.9","name":"10.0.0.9","address":"10.0.0.9"}]',
     "boundary: доски и имени ещё нет — адрес, без догадок"),
    ("controller_machine_without_a_board",
     "st.setTopology({ ...st.topology, nodes: undefined });",
     "[m.isControllerMachine(\"h3\"), m.hostPowerTextKey(\"h3\", \"reboot\")]",
     '[false,"hostRebootConfirmClient"]',
     "boundary: доски ещё нет — обычные слова, без исключения"),
    ("disconnect_cross_only_for_hosts",
     "",
     "[m.scoutDisconnectBtnHtml({ id: \"controller\", role: \"controller\" }), m.scoutDisconnectBtnHtml({ id: \"c\", role: \"client\" }), m.scoutDisconnectBtnHtml(null)]",
     '["","",""]',
     "negative: контроллер, старое слово роли и пустота — без ✕"),
    ("live_host_has_no_banner",
     "",
     f"[m.hostSilenceHtml({{ ...{HOST}, online: true, ageSeconds: 30 }}), "
     f"m.hostSilenceHtml({{ id: \"skynet\", role: \"controller\", online: false }}), "
     f"m.hostSilenceHtml({{ id: \"x\", role: \"client\", online: false }}), m.hostSilenceHtml(null)]",
     '["","","",""]',
     "negative: живой скаут — баннера нет; контроллер не хост; старое слово роли не хост"),
    ("gpuless_host_is_on_the_board",
     f"st.setTopology({{ ...st.topology, nodes: [{HOST}] }});",
     "(h => [h.includes('data-node-id=\"h2\"'), (h.match(/<span class=\"node-role\">([^<]*)</) || [])[1]])(m.nodesLaneHtml())",
     json.dumps([True, _en("nodeRoleHost")]),
     "defect-history: машину без видеокарт и ячеек лента пропускала — её показывала карточка хоста у клиентов, "
     "а та ушла; без узла машины не было бы ни на одном экране, и первую ячейку на ней не заказать"),
    ("old_scout_says_it_is_old",
     "",
     f"(h => [h.includes('data-t=\"node-scout-old\"'), h.includes('{_en('nodeScoutOld')}')])(m.scoutOldChipHtml({HOST}))",
     "[true,true]",
     "positive: хост, чей скаут не назвал версии (1.x), помечен «скаут 1.x — обновите»"),
    ("new_scout_and_controller_have_no_chip",
     "",
     f"[m.scoutOldChipHtml({{ ...{HOST}, scoutVersion: \"2.0.0\" }}), m.scoutOldChipHtml({{ id: \"c\", role: \"controller\" }}), m.scoutOldChipHtml(null)]",
     '["","",""]',
     "negative: скаут назвал версию — плашки нет; у контроллера скаута нет вовсе"),
    ("old_scout_chip_is_on_the_node",
     f"st.setTopology({{ ...st.topology, nodes: [{HOST}] }});",
     "(h => h.indexOf('node-scout-old') > h.indexOf('node-head') && h.indexOf('node-scout-old') < h.indexOf('</header>'))(norm(m.nodesLaneHtml()))",
     "true",
     "плашка стоит в шапке узла машины"),
    ("silent_host_node_is_dimmed_and_says_why",
     f"st.setTopology({{ ...st.topology, nodes: [{{ ...{HOST}, gpus: [{{ index: 0, name: \"RTX\", memoryTotalMiB: 24576 }}], online: false, ageSeconds: 90 }}] }});",
     "(h => [/class=\"node-card offline/.test(h), h.includes('node-scout-silent'), h.indexOf('node-scout-silent') > h.indexOf('</header>')])(norm(m.nodesLaneHtml()))",
     "[true,true,true]",
     "positive: молчащий хост приглушён, и баннер стоит сразу под его шапкой"),
]

# Model servers is one list of machines and cloud providers in the operator's order
# (server-order.js, 2026-10-04): a machine's card carries its key and its place, and
# the grip it is moved by leads its head. The order is module state: the pin sets it
# and leaves it empty.
PINS += [
    ("node_card_is_one_of_the_list",
     f"st.setTopology({{ ...st.topology, nodes: [{HOST}, {{ ...{HOST}, id: \"h3\", name: \"Other\" }}] }});"
     ' globalThis.__so = (await import(pathToFileURL(process.env.JS_ROOT + "/server-order.js").href)).SERVER_ORDER;',
     '(() => { const so = globalThis.__so; const places = (h) => [...h.matchAll(/<section class="node-card[^\\n]*?data-server-card="([^"]+)" style="order:(\\d+)"/g)].map((x) => x[1] + "@" + x[2]);'
     ' try { const h = norm(m.nodesLaneHtml()); const none = places(h);'
     ' so.held = { order: ["cloud:p", "node:h3"], rev: 1 }; const kept = places(norm(m.nodesLaneHtml()));'
     ' return [none, kept, /<header class="node-head">\\s*<span class="server-order"><button type="button" class="server-step" data-server-step="up" data-t="server-step-up" data-t-id="node:h2"[^\\n]*?data-server-step="down"[^\\n]*?<\\/button><\\/span>\\s*<button class="node-collapse"/.test(h),'
     ' (h.match(/data-server-step="up"/g) || []).length]; } finally { so.held = { order: [], rev: -1 }; } })()',
     '[["node:h2@0","node:h3@0"],["node:h2@2","node:h3@1"],true,2]',
     "карточка машины — одна в списке Model servers: ключ node:<id> и место; ничего не сохранено — место одно на всех "
     "(порядок полос, как раньше), сохранено — индекс, а не названная — после всех названных; первыми в шапке — кнопки ↑ ↓, "
     "одна пара на машину"),
]

# The main board shows each machine at a glance; its whole card lives in the machine's own window
# (board-view.js; the owner, 2026-10-11).
GLANCE = ('{ ...' + HOST + ', online: true, platform: "linux", cpu: { loadPct: 7, ram: { usedGb: 3, totalGb: 16 } },'
          ' servers: [{ cellId: "c22001", port: 22001, phase: "running" }] }')
PINS += [
    ("machine_glance_head_and_compute",
     f"st.setTopology({{ ...st.topology, nodes: [{GLANCE}] }});",
     "(h => [h.includes('<section class=\"node-card machine-glance online\" data-node-id=\"h2\" data-t=\"machine-glance\" data-t-id=\"h2\"'),"
     f" h.includes('title=\"{_esc(_en("machineOpenTitle").replace("{name}", "Box"))}\">'),"
     " h.includes('<a class=\"machine-name\" href=\"/machine?host=h2\" data-machine-open=\"h2\" data-t=\"machine-open\" data-t-id=\"h2\">Box</a>')"
     " && h.includes('<span class=\"topology-muted\">10.0.0.6</span>') && !h.includes('data-live-nodemeta'),"
     f" h.includes(norm(m.nodeComputeHtml({GLANCE}))) && h.includes('⟦active⟧ c22001') && !h.includes('⟦active⟧ 22001'),"
     " ['⟦external⟧', 'class=\"machine-open\"', 'data-scout-disconnect', 'node-disconnect', 'node-servers', 'data-server-card', 'node-reboot', 'data-node-cell-port', 'node-caravan', 'node-collapse'].filter((x) => h.includes(x))])"
     "(norm(m.machinesLaneHtml()))",
     "[true,true,true,true,[]]",
     "главная доска: машина одним взглядом — шапка (имя — ссылка в её окно, адрес) и панель Compute — та же, что в карточке "
     "(ячейки на процессоре видны — по имени, а без имени модели по id, не портом); вся карточка открывает окно машины и так и подписана (2026-10-12); negative: ни кнопки "
     "↗ Open, ни ✕ скаута — машину отпускают в её окне, ни ячеек, ни запуска, ни питания, ни сворачивания, ни места в списке "
     "пулов, ни слова системы — это окно машины"),
    # Issue #341: the hottest sensor stands in the head of the machine's glance, one chip, drawn by the class (machine-heat.js).
    ("machine_glance_head_hottest_sensor",
     "st.setTopology({ ...st.topology, nodes: [{ ...%s, temperatures: [{ sensor: \"k10temp@0000:00:18.3\", part: \"processor\", tempC: 75.5 },"
     " { sensor: \"nvme@nvme0\", part: \"disk\", tempC: 49.9 }] }, { ...%s, id: \"h3\", name: \"Mac\", temperatures: [], temperaturesUnread: \"root-only\" },"
     " { ...%s, id: \"h4\", name: \"Old\" }, { ...%s, id: \"h5\", name: \"Older\", temperatures: [] }] });" % (GLANCE, GLANCE, GLANCE, GLANCE),
     "(h => ['h2', 'h3', 'h4', 'h5'].map((id) => { const card = h.split('<section ').find((c) => c.includes('data-node-id=\"' + id + '\"')) || '';"
     " const head = (card.match(/<header class=\"node-head\">.*?<\\/header>/) || [''])[0];"
     " const chip = head.match(/data-t-state=\"([^\"]*)\"[^>]*>([^<]*)<\\/span>/);"
     " return [(head.match(/data-live-heat/g) || []).length, chip && chip[1], chip && chip[2]]; }))(norm(m.machinesLaneHtml()))",
     '[[1,"reading","⟦temperature⟧ 76 \\u00b0C \\u00b7 processor"],[1,"unread","⟦temperature⟧ needs root"],[1,"silent","⟦temperature⟧ not reported"],'
     '[1,"unexplained","⟦temperature⟧ reason not said"]]',
     "issue #341, #371: в шапке карточки машины на главной доске — один значок (data-live-heat) с самым горячим датчиком; пустой список говорит "
     "причину скаута (Mac — «needs root»), пустой без причины — «reason not said», без списка — «not reported»: каждый ответ — своё слово"),
    # Issue #359: the machine's own page asks the same class for the same chip — its passport, not a second heat engine.
    ("machine_page_head_hottest_sensor",
     "st.setTopology({ ...st.topology, nodes: [{ ...%s, temperatures: [{ sensor: \"k10temp@0000:00:18.3\", part: \"processor\", tempC: 75.5 },"
     " { sensor: \"nvme@nvme0\", part: \"disk\", tempC: 49.9 }] }] });" % GLANCE,
     "(page => { const chip = page.match(/<span class=\"node-heat[^\"]*\" data-live-heat[^>]* data-t-state=\"([^\"]*)\"[^>]*>([^<]*)<\\/span>/) || [];"
     " return [(page.match(/data-live-heat/g) || []).length, chip[1], chip[2], chip[0]?.includes('aria-label=\"76 °C · processor\"'),"
     " page.indexOf('data-live-heat') > page.indexOf('class=\"ui-win-title\"') && page.indexOf('data-live-heat') < page.indexOf('class=\"machine-top\"')];"
     " })(norm(m.nodesLaneHtml(\"h2\")))",
     json.dumps([1, "reading", "⟦temperature⟧ 76 °C", True, True], ensure_ascii=False),
     "issue #359 и #694: источник в доступном имени, в строке только температура. Окно машины рисует тот же значок в своём паспорте — один, тем же классом (machine-heat.js), после имени и до карты памяти; "
     "negative: шапка страницы датчики не пересчитывает — своего числа и своих лимитов в ней нет"),
    ("machine_window_holds_one_card",
     f"st.setTopology({{ ...st.topology, nodes: [{HOST}, {{ ...{HOST}, id: \"h3\", name: \"Other\" }}] }});",
     "[(h => [h.includes('data-node-id=\"h3\"'), h.includes('data-node-id=\"h2\"')])(m.nodesLaneHtml(\"h3\")),"
     " (h => [h.includes('data-node-id=\"h3\"'), h.includes('data-node-id=\"h2\"')])(m.nodesLaneHtml())]",
     "[[true,false],[true,true]]",
     "окно машины рисует её одну, целой карточкой; negative: без имени машины — все, как раньше"),
    ("machine_window_without_its_machine",
     f"st.setTopology({{ ...st.topology, nodes: [{HOST}] }});",
     "[norm(m.nodesLaneHtml(\"gone\")), norm(m.nodesLaneHtml(\"\"))]",
     json.dumps([f'<div class="machine-missing" data-t="machine-missing">{_esc(_en("machineNotOnBoard").replace("{id}", "gone"))}'
                 f' <a href="/board" data-t="machine-missing-back">{_esc(_en("machineBackToBoard"))}</a></div>',
                 f'<div class="machine-missing" data-t="machine-missing">{_esc(_en("machineNotNamed"))}'
                 f' <a href="/board" data-t="machine-missing-back">{_esc(_en("machineBackToBoard"))}</a></div>'], ensure_ascii=False),
     "negative: окно машины, которой нет на доске (скаут отпущен, не добавляли), — так и сказано, с дорогой на главную доску; "
     "окно без имени машины — тоже сказано, а не пустая страница «ещё грузится»"),
    ("machine_glance_compute_is_the_cards",
     f"st.setTopology({{ ...st.topology, nodes: [{GLANCE}] }});",
     f"[norm(m.nodesLaneHtml()).includes(norm(m.nodeComputeHtml({GLANCE}))), (norm(m.nodesLaneHtml()).match(/class=\"node-gpus\"/g) || []).length]",
     "[true,1]",
     "панель Compute одна на обе карточки: целая карточка в окне машины несёт её ровно такой же, ровно один раз"),
    ("machine_glance_escapes_its_id",
     f"st.setTopology({{ ...st.topology, nodes: [{{ ...{HOST}, id: \"a&b <c>\", name: \"Odd\" }}] }});",
     "(h => [h.includes('href=\"/machine?host=a%26b%20%3Cc%3E\"'), h.includes('target='), h.includes('data-machine-open=\"a&amp;b &lt;c&gt;\"'),"
     " h.includes('<c>')])(m.machinesLaneHtml())",
     "[true,false,true,false]",
     "negative: странное имя машины не ломает ни адрес страницы, ни разметку; у ссылки нет target — страница машины открывается в этой же вкладке, "
     "а не в окне с именем (2026-10-17)"),
]

# Issue #105: a machine read from the controller's file holds no figure until its first report since the start (`waiting`): the glance says
# so and draws no number, the banner says it waits rather than that the scout is silent.
WAITING = ('{ ...' + HOST + ', online: false, waiting: true, ageSeconds: null, platform: "linux", cpu: { ncpu: 8, ram: { totalGb: 16 } },'
           ' gpus: [{ index: 0, name: "RTX", memoryTotalMiB: 24576 }], servers: [] }')
PINS += [
    ("waiting_machine_says_it_waits_and_draws_no_figure",
     f"st.setTopology({{ ...st.topology, nodes: [{WAITING}] }});",
     "(h => [h.includes('data-t=\"node-scout-waiting\"'), h.includes('data-t=\"node-compute-waiting\"'),"
     f" h.includes('{_esc(_en("nodeScoutWaiting"))}'), h.includes('{_esc(_en("nodeComputeWaiting"))}'),"
     " ['node-scout-silent', 'data-live-cpu', 'node-vram', 'RTX', '0%', 'topologyNoGpu'].filter((x) => h.includes(x))])"
     "(norm(m.machinesLaneHtml()))",
     "[true,true,true,true,[]]",
     "машина из файла ждёт отчёта: баннер «ждём отчёта», панель Compute словами; negative: ни «скаут не отвечает», ни строки "
     "процессора, ни полосы карты, ни 0% — машина, о которой ничего не сказано, не нарисована простаивающей"),
    ("waiting_machine_age_is_said_in_words",
     "",
     f"[m.hostAgeText({WAITING}), m.hostAgeText({{ ...{WAITING}, waiting: false }})]",
     json.dumps([_en("nodeScoutWaitingAge"), _en("nodeScoutNeverReported")], ensure_ascii=False),
     "сколько молчит машина из файла — «отчётов не было с запуска контроллера», а не «не отвечал» и не «0s»; negative: без метки — как было"),
]

# The engines next to the cells (scout 2.12+) and the memory their processes
# hold (docs/foreign-engines.md, step 1): the helpers the strip and the live
# patch share.
PINS += [
    ("engine_ram_text",
     "",
     "[m.engineRamText({ ramBytes: null }), m.engineRamText({}), m.engineRamText({ ramBytes: 1288490189 }), m.engineRamText(null), m.engineRamText({ ramBytes: 20611072 }), m.engineRamText({ ramBytes: 1073741823 }), m.engineRamText({ ramBytes: 1073741824 }), m.engineRamText({ ramBytes: 0 })]",
     "[\"\", \"\", \"RAM 1.2 GB\", \"\", \"RAM 20 MB\", \"RAM 1024 MB\", \"RAM 1.0 GB\", \"RAM 0 MB\"]",
     "negative: RAM процессов движка — только когда сказана; null, нет поля, нет движка — пусто. boundary: меньше гигабайта — в МБ (20 МБ, а не «0.0 GB», что читалось как ноль; живая проверка 2026-09-25), от 1 ГиБ — в GB; сказанный ноль — «0 MB»"),
    ("engines_no_download_line",
     "",
     "typeof m.engineDownloadText",
     json.dumps("undefined"),
     "defect-guard: строки «скачивается в движок» нет — скачивания через караван нет (оператор, 2026-09-27)"),
    ("engines_vram_from_the_card_owners",
     "",
     "(() => { const n = { id: \"h1\", gpus: [{ outside: [{ name: \"LM Studio\", engine: \"lmstudio\", mib: 900 }, { name: \"python\", engine: \"\", mib: 900 }] }, { outside: [{ name: \"LM Studio\", engine: \"lmstudio\", mib: 100 }, { name: \"Ollama\", engine: \"ollama\", mib: 400 }, { name: \"LM Studio\", engine: \"lmstudio\", mib: 60 }] }] }; return [m.engineVramText(n, { kind: \"lmstudio\" }), m.engineVramText(n, { kind: \"ollama\" }), m.engineVramText(n, { kind: \"vllm\" }), m.engineVramText({ id: \"h2\" }, { kind: \"lmstudio\" }), m.engineVramText(n, null)]; })()",
     "[\"VRAM 1000 MB\", \"VRAM 400 MB\", \"\", \"\", \"\"]",
     "память движка на картах — те же владельцы, что на полосе видеокарты, сумма по картам (меньше 64 MiB не считается, как и на полосе); чужой процесс не его; нет карт — пусто, а не «0»"),
]

# While an engine's chip is pressed, its server is a strip over its cells and
# its models with no cell are dashed lines under them, each with "+" that
# makes one (2026-09-26, the operator's choice B — in place of the engine's
# card and its ▾ panel). The registry names the runners of engine cells.
ENGINE_REG = ('st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true },'
              ' { id: "ollama", engineCell: true, icon: "🟠", labelKey: "runnerOllama" },'
              ' { id: "lmstudio", engineCell: true, icon: "🟣", labelKey: "runnerLmStudio" }], artifacts: [], models: [], paths: {} });')
STRIP = (ENGINE_REG
         + ' const strip = (e, n = node) => norm(m.nodeEngineStripHtml(n, e));'
         ' const shelf = (e, servers = [], n = node) => norm(m.nodeEngineShelfHtml(n, e, servers));'
         ' const lever = (h) => (h.match(/<button type="button" class="fr-switch"[^>]*>/) || ["none"])[0];'
         ' const plus = (h) => (h.match(/<button type="button" class="sl-plus"[^>]*>/) || ["none"])[0];'
         r' const names = (h) => [...h.matchAll(/<span class="sl-name" title="[^"]*">([^<]*)</g)].map((x) => x[1]);'
         ' const cell = (runner, model) => ({ cellId: "c22031", port: null, isSlot: true, slotConfig: { RUNNER: runner, ENGINE_MODEL: model } });')
GPU_OLLAMA = '{ ...node, gpus: [{ outside: [{ name: "Ollama", engine: "ollama", mib: 1190 }] }] }'

PINS += [
    ("strip_ok_full",
     STRIP,
     f'strip(ENG({{ controls: ["unload", "stop", "pull", "delete"], runBy: "user", autostart: true }}), {GPU_OLLAMA})',
     json.dumps("<div class=\"engine-strip engine-ollama\" data-t=\"node-engine\" data-t-id=\"h1:ollama:11434\" data-t-state=\"ok\" title=\"Loads models on demand: it can take memory after an assembly has started\">"
                "<div class=\"es-main\">"
                "<button type=\"button\" class=\"fr-switch\" role=\"switch\" aria-checked=\"true\" data-t=\"node-engine-stop\" data-t-id=\"h1:ollama:11434\" data-engine-serve=\"stop\" data-engine-host=\"h1\" data-engine-kind=\"ollama\" data-engine-label=\"Ollama\" data-engine-machine=\"Host\" title=\"Stop this engine&#39;s server on its machine\" aria-label=\"Stop this engine&#39;s server on its machine\">"
                "<span class=\"fr-knob\" aria-hidden=\"true\"></span></button>"
                "<strong class=\"es-name\">Ollama</strong><span class=\"es-ver\">0.12.3</span>"
                "<span class=\"es-fill\"></span><span class=\"es-boot\" title=\"starts with the machine\">⟦boot-on⟧</span>"
                "<span class=\"node-engine-ram\" data-t=\"node-engine-vram\" data-live-engine-vram title=\"Video memory the engine&#39;s processes hold on this machine&#39;s cards (nvidia-smi)\">VRAM 1.2 GB</span>"
                "<span class=\"node-engine-ram\" data-live-engine-ram title=\"Memory held by the engine&#39;s processes\">RAM 1.2 GB</span>"
                "</div><div class=\"es-sub\"><code class=\"es-addr\">:11434</code></div></div>", ensure_ascii=False),
     "positive: Якорь: полоса Ollama — тумблер «работает» (остановит сервер), имя, версия, ↟ «с машиной», VRAM на картах "
     "и RAM процессов; второй строкой — где слушает (порт в сети, без бейджа: ufw не прочитан); подсказка — "
     "«грузит модели по требованию»; negative: скаут предлагает «pull» — ⤓ нет (скачивания через караван нет, 2026-09-27)"),
    ("strip_lever_by_controls",
     STRIP,
     '[ENG({ controls: ["stop"] }), ENG({ controls: ["start"], state: "stopped" }), ENG({ controls: ["start", "stop"] }),'
     ' ENG({ controls: [], runBy: "other" }), ENG({ controls: undefined }), ENG({ controls: undefined, state: "stopped" }),'
     ' ENG({ controls: ["reboot"], state: "unreachable" })].map((e) => (b => [(b.match(/aria-checked="([^"]*)"/) || [])[1],'
     ' (b.match(/data-engine-serve="([^"]*)"/) || [0, "none"])[1], / disabled /.test(b), (b.match(/ title="([^"]*)"/) || [])[1]])(lever(strip(e))))',
     json.dumps([["true", "stop", False, _esc(_en("nodeEngineStopTitle"))],
                 ["false", "start", False, _esc(_en("nodeEngineStartTitle"))],
                 ["true", "stop", False, _esc(_en("nodeEngineStopTitle"))],
                 ["true", "none", True, _esc(_en("nodeEngineRunByOther"))],
                 ["true", "none", True, _esc(_en("engineServerFixed"))],
                 ["false", "none", True, _esc(_en("engineServerFixed"))],
                 ["false", "none", True, _esc(_en("engineServerFixed"))]], ensure_ascii=False),
     "тумблер делает то, что скаут предлагает: работает — остановить, стоит — запустить, предложены оба — остановить "
     "(работающий побеждает); negative: не предложено ничего — тумблер заперт и говорит почему (чужая служба; скаут не "
     "умеет), а его положение — состояние движка, а не выдумка"),
    ("strip_lever_busy",
     STRIP,
     '[ENG({ controls: ["stop"], serverAction: { op: "stop", since: 1 } }), ENG({ controls: ["start"], state: "stopped", serverAction: { op: "start", since: 1 } })]'
     '.map((e) => (h => [/ disabled /.test(lever(h)), h.includes("data-engine-serve"), (h.match(/data-t="node-engine-server-busy"[^>]*>.*?<\\/span> ([^<]*)</) || [0, "none"])[1]])(strip(e)))',
     json.dumps([[True, False, _en("nodeEngineStopping")], [True, False, _en("nodeEngineStarting")]], ensure_ascii=False),
     "пока идёт остановка или пуск — тумблер заперт, рядом «stopping…»/«starting…»: второй раз не предлагается"),
    ("strip_where",
     STRIP,
     '[ENG({ listen: "loopback" }), ENG({ kind: "lmstudio", label: "LM Studio", port: 1234, listen: "loopback" }),'
     ' ENG({ firewall: { state: "blocked", allowedFrom: [] } }), ENG({ firewall: { state: "restricted", allowedFrom: ["10.0.0.0/24"] } }),'
     ' ENG({ firewall: null }), ENG({ listen: "", firewall: { state: "blocked", allowedFrom: [] } }),'
     ' ENG({ listen: "loopback", firewall: { state: "blocked", allowedFrom: [] } })].map((e) => (h => [(h.match(/<code class="es-addr">([^<]*)</) || [])[1],'
     ' h.includes("node-engine-listen"), (h.match(/node-fw-badge ([a-z-]+)/) || [0, "none"])[1]])(strip(e)))',
     json.dumps([["127.0.0.1:11434", True, "none"], ["127.0.0.1:1234", True, "none"], [":11434", False, "fw-blocked"],
                 [":11434", False, "fw-restricted"], [":11434", False, "none"], [":11434", False, "none"],
                 ["127.0.0.1:11434", True, "none"]]),
     "где слушает: только 127.0.0.1 — плашка и адрес петли (изоляция, путь внутрь — ячейка); в сети — порт и бейдж "
     "файрвола, как у порта ячейки; negative: ufw не прочитан — без бейджа; «не знаю, где слушает» — не петля и не "
     "бейдж; у петли бейджа нет"),
    ("strip_loopback_words",
     STRIP,
     '(strip(ENG({ listen: "loopback" })).match(/<span class="node-engine-listen"[^>]*>[^<]*<\\/span>/) || ["none"])[0]',
     json.dumps(f'<span class="node-engine-listen" title="{_esc(_en("nodeEngineLoopbackHint"))}">{_esc(_en("nodeEngineLoopback"))}</span>',
                ensure_ascii=False),
     "плашка петли говорит, что это изоляция и что путь внутрь — ячейка в движке (а не «откройте в сеть»)"),
    ("strip_states",
     STRIP,
     '[ENG({ state: "stopped", models: null }), ENG({ state: "auth", models: null }), ENG({ state: "unreachable", models: null, version: "" }), ENG()]'
     '.map((e) => (h => [(h.match(/data-t-state="([^"]*)"/) || [])[1], (h.match(/<span class="(node-engine-state[^"]*)">([^<]*)</) || [0, "none", ""]).slice(1)])(strip(e)))',
     json.dumps([["stopped", ["node-engine-state", _en("nodeEngineStopped")]],
                 ["auth", ["node-engine-state warn", _en("nodeEngineAuth")]],
                 ["unreachable", ["node-engine-state err", _en("nodeEngineUnreachable")]],
                 ["ok", ["none", ""]]], ensure_ascii=False),
     "не работает, просит токен, молчит — своё состояние словами под полосой и в data-t-state; negative: работает — "
     "ничего не сказано"),
    ("strip_notes_in_order",
     STRIP,
     '(h => [...h.slice(h.indexOf(\'<div class="es-sub">\')).matchAll(/<span class="(node-engine-[a-z-]+)[^"]*"[^>]*>([^<]*)</g)].map((x) => [x[1], x[2]]))'
     '(strip(ENG({ controls: ["start"], state: "stopped", models: null, runBy: "other", serverError: { op: "start", error: "it did not answer on port 11434 in 60 s", at: 5 },'
     ' downloading: { model: "qwen3:4b", since: 1, doneBytes: null, totalBytes: null }, downloadError: { model: "qwen3:8b", error: "max retries exceeded", at: 5 } })))',
     json.dumps([["node-engine-state", _en("nodeEngineStopped")],
                 ["node-engine-act-error", "⟦warn⟧ " + _en("nodeEngineStartFailed").replace("{error}", "it did not answer on port 11434 in 60 s")],
                 ["node-engine-note", _en("nodeEngineRunByOther")]], ensure_ascii=False),
     "под полосой по порядку: состояние, отказ сервера его словами, «запускает другой пользователь»; negative: скачивание "
     "и отказ скачать, о которых скаут ещё сообщает, не рисуются"),
    ("strip_download_not_drawn",
     STRIP,
     '[strip(ENG({ downloading: { model: "qwen3:4b", since: 1, doneBytes: 1, totalBytes: 2 }, downloadError: { model: "x", error: "e", at: 1 } }))'
     '.match(/node-engine-download|data-live-engine-download|qwen3:4b|⟦download⟧/g) || []]',
     json.dumps([[]]),
     "negative: скаут, что ещё сообщает о скачивании или его отказе, на полосе ничего не рисует — ни строки, ни ⤓"),
    ("strip_autostart_mark",
     STRIP,
     '[true, "yes", false, undefined].map((a) => (strip(ENG({ autostart: a })).match(/<span class="es-boot" title="([^"]*)">⟦boot-on⟧<\\/span>/) || [0, "none"])[1])',
     json.dumps([_esc(_en("nodeEngineAutostart")), "none", "none", "none"], ensure_ascii=False),
     "↟ «поднимается с машиной» — только на настоящее true, как у ячеек"),
    ("strip_memory",
     STRIP,
     f'[strip(ENG({{ ramBytes: null }})), strip(ENG({{ kind: "lmstudio", label: "LM Studio" }}), {{ ...node, gpus: [{{ outside: [{{ name: "LM Studio", engine: "lmstudio", mib: 1190 }}] }}] }})]'
     '.map((h) => [(h.match(/data-live-engine-vram[^>]*>([^<]*)</) || [0, "none"])[1], (h.match(/data-live-engine-ram[^>]*>([^<]*)</) || [0, "none"])[1]])',
     json.dumps([["", "none"], ["VRAM 1.2 GB", "RAM 1.2 GB"]]),
     "память: место под VRAM есть всегда — живой патч заполнит его, когда движок займёт карту (у LM Studio нет памяти "
     "по моделям — полоса говорит, сколько он держит, то же число, что полоса видеокарты); negative: RAM не сказана — "
     "её нет, а не «RAM 0»"),
    ("strip_version",
     STRIP,
     '[strip(ENG({ version: "" })).includes("es-ver"), (strip(ENG()).match(/<span class="es-ver">([^<]*)</) || [])[1]]',
     '[false, "0.12.3"]',
     "negative: движок без версии (LM Studio её не говорит) — пустой версии нет; positive: сказана — после имени"),
    ("strip_no_pull",
     STRIP,
     '[strip(ENG({ controls: ["pull"] })).includes("data-engine-pull"), strip(ENG({ controls: ["pull", "stop"] })).includes("node-engine-serve")]',
     json.dumps([False, False]),
     "defect-guard: скаут всё ещё предлагает «pull» — кнопки «⤓ download» нет: модель попадает в Ollama и LM Studio "
     "их собственными средствами (оператор, 2026-09-27)"),
    ("strip_output_without_a_cell",
     STRIP,
     '(h => [[...h.matchAll(/<span class="node-engine-note es-output">([^<]*)</g)].map((x) => x[1]), h.match(/<button class="node-engine-expose[^>]*>[^<]*<\\/button>/g) || []])'
     '(strip(ENG({ models: [MDL({ outputId: "eng:1", exposed: true }), MDL({ name: "b", outputId: "eng:2", exposed: false }), MDL({ name: "c", exposed: true })] })))',
     json.dumps([["⟦output⟧ " + _esc(_en("engineOutputNote").replace("{model}", "qwen3:8b"))],
                 ['<button class="node-engine-expose on" type="button" data-t="node-engine-expose" data-t-id="eng:1" '
                  'data-engine-expose="h1" data-engine-kind="ollama" data-engine-model="qwen3:8b" data-engine-exposed="1" '
                  f'aria-pressed="true" title="{_esc(_en("nodeEngineUnexposeTitle"))}">⟦output⟧ {_en("nodeEngineExposed")}</button>']],
                ensure_ascii=False),
     "модель, сделанная выходом раньше (без ячейки), названа на полосе, и её выход здесь снимается; negative: "
     "невыведенная модель и модель без id выхода — ни строки, ни переключателя (новые выходы с доски не делают)"),
    ("strip_escaped",
     STRIP,
     '(h => [h.includes("&lt;b&gt;x"), h.includes("<b>x")])(strip(ENG({ label: "<b>x", version: "<b>x" })))',
     '[true, false]',
     "имя и версия движка экранируются"),
    ("shelf_full",
     STRIP,
     'shelf(ENG({ controls: ["unload", "delete"], models: [MDL({ name: "llama3.2:3b", params: "3.2B", loaded: true, memBytes: 6591830464, vramBytes: 5333539264, contextLength: 4096, expiresAt: SOON }),'
     ' MDL(), MDL({ name: "gpt-oss:120b-cloud", params: "116.8B", quant: "MXFP4", fileBytes: 384, remote: true })] }))',
     '"<div class=\\"engine-shelf engine-ollama\\" data-t=\\"engine-shelf\\" data-t-id=\\"h1:ollama\\"><div class=\\"engine-shelf-caption\\"><span class=\\"ncf-dot up\\" aria-hidden=\\"true\\"></span>In Ollama, no assembly yet<span class=\\"ncf-count\\">3</span></div><div class=\\"shelf-line engine-ollama loaded\\" data-t=\\"engine-model\\" data-t-id=\\"h1:ollama:llama3.2:3b\\"><button type=\\"button\\" class=\\"sl-plus\\" data-t=\\"engine-model-reserve\\" data-t-id=\\"h1:ollama:llama3.2:3b\\" data-engine-reserve=\\"h1\\" data-engine-kind=\\"ollama\\" data-engine-model=\\"llama3.2:3b\\" title=\\"An assembly with llama3.2:3b\\" aria-label=\\"An assembly with llama3.2:3b\\">⟦add⟧</button><span class=\\"sl-name\\" title=\\"llama3.2:3b\\">llama3.2:3b</span><span class=\\"sl-params\\">3.2B</span><button class=\\"node-engine-act unload\\" type=\\"button\\" data-t=\\"node-engine-unload\\" data-t-id=\\"h1:ollama:llama3.2:3b\\" data-engine-act=\\"unload\\" data-engine-host=\\"h1\\" data-engine-kind=\\"ollama\\" data-engine-label=\\"Ollama\\" data-engine-model=\\"llama3.2:3b\\" title=\\"Unload this model from the engine&#39;s memory\\" aria-label=\\"Unload this model from the engine&#39;s memory\\">⟦unload⟧</button><span class=\\"mbadge mbadge-vram\\" title=\\"VRAM 5.0 GB · RAM 1.2 GB · 4.1k · unloads at 10:25 PM\\">5.0G</span></div><div class=\\"shelf-line engine-ollama\\" data-t=\\"engine-model\\" data-t-id=\\"h1:ollama:qwen3:8b\\"><button type=\\"button\\" class=\\"sl-plus\\" data-t=\\"engine-model-reserve\\" data-t-id=\\"h1:ollama:qwen3:8b\\" data-engine-reserve=\\"h1\\" data-engine-kind=\\"ollama\\" data-engine-model=\\"qwen3:8b\\" title=\\"An assembly with qwen3:8b\\" aria-label=\\"An assembly with qwen3:8b\\">⟦add⟧</button><span class=\\"sl-name\\" title=\\"qwen3:8b\\">qwen3:8b</span><span class=\\"sl-params\\">8.2B</span><button class=\\"node-engine-act delete sl-del\\" type=\\"button\\" data-t=\\"node-engine-delete\\" data-t-id=\\"h1:ollama:qwen3:8b\\" data-engine-act=\\"delete\\" data-engine-host=\\"h1\\" data-engine-kind=\\"ollama\\" data-engine-label=\\"Ollama\\" data-engine-model=\\"qwen3:8b\\" data-engine-machine=\\"Host\\" title=\\"Delete this model&#39;s files from the engine&#39;s disk\\" aria-label=\\"Delete this model&#39;s files from the engine&#39;s disk\\">⟦delete⟧</button><span class=\\"mbadge mbadge-vram-est\\" title=\\"Estimated from the model file size on disk — actual VRAM adds context/KV overhead\\">≈4.9G</span></div><div class=\\"shelf-line engine-ollama\\" data-t=\\"engine-model\\" data-t-id=\\"h1:ollama:gpt-oss:120b-cloud\\"><button type=\\"button\\" class=\\"sl-plus\\" data-t=\\"engine-model-reserve\\" data-t-id=\\"h1:ollama:gpt-oss:120b-cloud\\" data-engine-reserve=\\"h1\\" data-engine-kind=\\"ollama\\" data-engine-model=\\"gpt-oss:120b-cloud\\" title=\\"An assembly with gpt-oss:120b-cloud\\" aria-label=\\"An assembly with gpt-oss:120b-cloud\\">⟦add⟧</button><span class=\\"sl-name\\" title=\\"gpt-oss:120b-cloud\\">gpt-oss:120b-cloud</span><span class=\\"node-engine-cloud\\" title=\\"Runs on Ollama&#39;s servers, not on this machine\\">⟦cloud⟧</span><span class=\\"sl-params\\">116.8B</span><button class=\\"node-engine-act delete sl-del\\" type=\\"button\\" data-t=\\"node-engine-delete\\" data-t-id=\\"h1:ollama:gpt-oss:120b-cloud\\" data-engine-act=\\"delete\\" data-engine-host=\\"h1\\" data-engine-kind=\\"ollama\\" data-engine-label=\\"Ollama\\" data-engine-model=\\"gpt-oss:120b-cloud\\" data-engine-machine=\\"Host\\" title=\\"Delete this model&#39;s files from the engine&#39;s disk\\" aria-label=\\"Delete this model&#39;s files from the engine&#39;s disk\\">⟦delete⟧</button></div></div>"',
     "positive: Якорь: модели Ollama без ячейки — подпись с их числом; загруженная первой (⏏, память, которую держит, с "
     "подробностями в подсказке), установленная — ≈размер файла и 🗑 под указателем, облачная — ☁ без размера; у каждой "
     "«+» — ячейка с ней (без порта: он у ячейки только на прогон)"),
    ("shelf_skips_models_with_cells",
     STRIP,
     '[names(shelf(ENG({ models: [MDL(), MDL({ name: "b" }), MDL({ name: "c" })] }), [cell("ollama", "qwen3:8b"), cell("llama-server", "b"), cell("lmstudio", "c")])),'
     ' names(shelf(ENG({ models: [MDL(), MDL({ name: "b" }), MDL({ name: "c" })] }), [cell("OLLAMA", " c ")]))]',
     '[["b", "c"], ["qwen3:8b", "b"]]',
     "модель, у которой есть ячейка в этом движке, на полке не стоит — её строка — ячейка; negative: ячейка каравана "
     "с тем же именем и ячейка в другом движке её не прячут; boundary: раннер заглавными и имя с пробелами — та же ячейка"),
    ("shelf_order_and_cap",
     STRIP,
     '(h => [names(h), (h.match(/<div class="node-engine-more topology-muted">([^<]*)</) || [])[1], (h.match(/<span class="ncf-count">(\\d+)</) || [])[1]])'
     '(shelf(ENG({ models: [...Array(9)].map((_, i) => MDL({ name: `m${i}`, loaded: i === 8, outputId: `eng:${i}`, exposed: i === 7 })) })))',
     json.dumps([["m8", "m7", "m0", "m1", "m2", "m3", "m4"], _en("nodeEngineMoreInstalled").replace("{n}", "2"), "9"],
                ensure_ascii=False),
     "boundary: сперва загруженная (держит память сейчас), потом модель-выход (девятая по списку), потом остальные — "
     "шесть незагруженных, остальные «+2»; подпись считает все модели без ячейки (9)"),
    ("shelf_said_instead_of_blank",
     STRIP,
     '[shelf(ENG({ models: [] })), shelf(ENG({ models: [], installedKnown: false })), shelf(ENG({ models: [MDL()] }), [cell("ollama", "qwen3:8b")]),'
     ' shelf(ENG({ installedKnown: false, models: [MDL({ loaded: true })] }))].map((h) => [[...h.matchAll(/<div class="node-engine-state[^"]*">([^<]*)</g)].map((x) => x[1]),'
     ' (h.match(/data-t="engine-model"/g) || []).length, h.includes("engine-shelf-caption")])',
     json.dumps([[[_en("nodeEngineNoModels")], 0, False], [[_en("nodeEngineInstalledUnknown")], 0, False],
                 [[_esc(_en("shelfAllHaveCells").replace("[[download|Download]]", "⟦download⟧").replace("{engine}", "Ollama"))], 0, False],
                 [[_en("nodeEngineInstalledUnknown")], 1, True]], ensure_ascii=False),
     "пустая полка говорит почему: моделей нет; список не ответил (а не «моделей нет»); у каждой модели есть ячейка; "
     "список не ответил, а загруженная видна"),
    ("shelf_nothing_when_not_answering",
     STRIP,
     '[ENG({ state: "stopped", models: null }), ENG({ state: "auth", models: null }), ENG({ state: "unreachable", models: [MDL()] }), ENG({ models: null })].map((e) => shelf(e))',
     '["", "", "", ""]',
     "negative: движок не работает, просит токен или молчит — полки нет (почему — говорит полоса), даже со старым "
     "списком; работает, но списка нет — тоже"),
    ("shelf_plus_reserves",
     STRIP,
     'plus(shelf(ENG({ models: [MDL()] })))',
     json.dumps('<button type="button" class="sl-plus" data-t="engine-model-reserve" data-t-id="h1:ollama:qwen3:8b" '
                'data-engine-reserve="h1" data-engine-kind="ollama" data-engine-model="qwen3:8b" '
                f'title="{_esc(_en("shelfReserveTitle").replace("{model}", "qwen3:8b"))}" '
                f'aria-label="{_esc(_en("shelfReserveTitle").replace("{model}", "qwen3:8b"))}">', ensure_ascii=False),
     "«+» несёт машину, движок и модель — то, что уходит в резерв без вопросов; подсказка говорит, что будет"),
    ("shelf_plus_waits_for_a_reserve",
     STRIP + ' rc._reservingCells.set("h1", { startedAt: 1 });',
     '[shelf(ENG({ models: [MDL()] })), shelf(ENG({ models: [MDL()] }), [], { ...node, id: "h9" })].map((h) => (b => [/ disabled /.test(b), b.includes("data-engine-reserve"), (b.match(/ title="([^"]*)"/) || [])[1], (b.match(/data-t="engine-model-reserve" data-t-id="([^"]*)"/) || [0, "none"])[1]])(plus(h)))',
     json.dumps([[True, False, _esc(_en("shelfReserveBusy")), "h1:ollama:qwen3:8b"],
                 [False, True, _esc(_en("shelfReserveTitle").replace("{model}", "qwen3:8b")), "h9:ollama:qwen3:8b"]],
                ensure_ascii=False),
     "пока на машине резервируется ячейка — «+» заперт и говорит почему (второй сделал бы вторую ячейку), а хук теста у "
     "него остаётся; negative: резерв на другой машине этой не мешает"),
    ("shelf_plus_waits_for_an_act",
     STRIP,
     '(h => [(b => [/ disabled /.test(b), (b.match(/ title="([^"]*)"/) || [])[1]])(plus(h)), (h.match(/data-t="node-engine-busy"[^>]*>.*?<\\/span> ([^<]*)</) || [0, "none"])[1], h.includes("data-engine-act")])'
     '(shelf(ENG({ controls: ["unload", "delete"], models: [MDL({ loaded: true, action: { op: "unload", since: 1 } })] })))',
     json.dumps([[True, _en("nodeEngineUnloading")], _en("nodeEngineUnloading"), False], ensure_ascii=False),
     "пока модель выгружается — «+» заперт, вместо кнопок «unloading…»: второе действие над ней не предлагается"),
    ("shelf_acts",
     STRIP + r' const acts = (mm, controls) => (shelf(ENG({ controls, models: [mm] })).match(/<button class="node-engine-act[^>]*>[^<]*<\/button>/g) || []);',
     '[acts(MDL({ loaded: true }), ["unload", "delete"]), acts(MDL({ loaded: false }), ["unload", "delete"]), acts(MDL({ loaded: false }), ["unload"]),'
     ' acts(MDL({ loaded: null }), ["unload", "delete"]), acts(MDL({ loaded: true }), ["delete"]), acts(MDL({ loaded: true }), undefined)]',
     json.dumps([['<button class="node-engine-act unload" type="button" data-t="node-engine-unload" data-t-id="h1:ollama:qwen3:8b" '
                  'data-engine-act="unload" data-engine-host="h1" data-engine-kind="ollama" data-engine-label="Ollama" '
                  f'data-engine-model="qwen3:8b" title="{_esc(_en("nodeEngineUnloadTitle"))}" '
                  f'aria-label="{_esc(_en("nodeEngineUnloadTitle"))}">⟦unload⟧</button>'],
                 ['<button class="node-engine-act delete sl-del" type="button" data-t="node-engine-delete" data-t-id="h1:ollama:qwen3:8b" '
                  'data-engine-act="delete" data-engine-host="h1" data-engine-kind="ollama" data-engine-label="Ollama" '
                  'data-engine-model="qwen3:8b" data-engine-machine="Host" '
                  f'title="{_esc(_en("nodeEngineDeleteTitle"))}" aria-label="{_esc(_en("nodeEngineDeleteTitle"))}">⟦delete⟧</button>'],
                 [], [], [], []], ensure_ascii=False),
     "загруженную без ячейки можно выгрузить (⏏), лежащую на диске — удалить (🗑, с именем машины для окна); "
     "negative: движок не умеет (LM Studio не удаляет), «загружена ли» не сказано, скаут не прислал controls — кнопки "
     "нет; загрузки нет вовсе — путь к модели через «+»"),
    ("shelf_act_errors",
     STRIP,
     '[...shelf(ENG({ controls: ["unload", "delete"], models: [MDL({ loaded: false, actionError: { op: "delete", error: "model \'b\' not found", at: 2 } }),'
     ' MDL({ name: "u", loaded: true, actionError: { op: "unload", error: "busy", at: 3 } })] }))'
     '.matchAll(/<span class="node-engine-act-error" title="([^"]*)">([^<]*)</g)].map((x) => [x[1], x[2]])',
     json.dumps([["busy", "⟦warn⟧ " + _en("nodeEngineUnloadFailed").replace("{error}", "busy")],
                 ["model &#39;b&#39; not found", "⟦warn⟧ " + _esc(_en("nodeEngineDeleteFailed").replace("{error}", "model 'b' not found"))]],
                ensure_ascii=False),
     "отказ движка остаётся на строке его словами (в подсказке — целиком)"),
    ("shelf_memory_chip",
     STRIP + r' const chip = (mm) => (h => [(h.match(/class="mbadge mbadge-([a-z-]+)"/) || [0, "none"])[1], (h.match(/class="mbadge[^"]*"(?: title="([^"]*)")?>([^<]*)</) || [0, "", ""]).slice(1)])(shelf(ENG({ models: [mm] })));',
     '[chip(MDL({ loaded: true, vramBytes: 5333539264, memBytes: 6591830464, contextLength: 4096, expiresAt: SOON })), chip(MDL({ loaded: true, memBytes: 6591830464 })),'
     ' chip(MDL()), chip(MDL({ loaded: true })), chip(MDL({ remote: true, fileBytes: 384 })), chip(MDL({ fileBytes: null }))]',
     json.dumps([["vram", ["VRAM 5.0 GB · RAM 1.2 GB · 4.1k · " + _en("nodeEngineUnloadsAt").replace("{t}", "10:25 PM"), "5.0G"]],
                 ["vram", [None, "6.1G"]],
                 ["vram-est", [_esc(_en("vramEstChipTitle")), "≈4.9G"]],
                 ["vram-est", [_esc(_en("vramEstChipTitle")), "≈4.9G"]],
                 ["none", ["", ""]], ["none", ["", ""]]], ensure_ascii=False),
     "память на строке: загруженная — сколько держит (видеопамять, иначе вся память; подробности в подсказке); "
     "установленная — ≈размер файла, как у стоящей ячейки; boundary: загружена, но память не сказана — оценка с «≈», а не "
     "«0»; negative: облачная и без размера — чипа нет"),
    ("shelf_held_bits",
     STRIP + r' const held = (mm) => (shelf(ENG({ models: [MDL({ loaded: true, vramBytes: 1073741824, ...mm })] })).match(/class="mbadge mbadge-vram" title="([^"]*)"/) || [0, "none"])[1];',
     '[held({ expiresAt: "2318-08-01T00:00:00Z" }), held({ expiresAt: "2020-01-01T00:00:00Z" }), held({ expiresAt: "garbage" }), held({ expiresAt: SOON }),'
     ' held({ expiresAt: "", staysLoaded: true }), held({ expiresAt: "", staysLoaded: false }),'
     ' held({ vramBytes: 5333539264, memBytes: 5333539264 + 67108864 }), held({ vramBytes: 5333539264, memBytes: 5333539264 + 67108863 })]',
     json.dumps(["VRAM 1.0 GB · " + _en("nodeEngineStaysLoaded"), "VRAM 1.0 GB", "VRAM 1.0 GB",
                 "VRAM 1.0 GB · " + _en("nodeEngineUnloadsAt").replace("{t}", "10:25 PM"),
                 "VRAM 1.0 GB · " + _en("nodeEngineStaysLoaded"), "VRAM 1.0 GB",
                 "VRAM 5.0 GB · RAM 64 MB", "VRAM 5.0 GB"], ensure_ascii=False),
     "boundary: срок через век (Ollama, keep_alive -1) и «держит, пока не выгрузят» (LM Studio, staysLoaded) — «stays "
     "loaded»; прошедший и нечитаемый — ничего; ближний — время часов; часть в RAM — от 64 МиБ (ровно — да, на байт "
     "меньше — нет)"),
    ("shelf_job_chip",
     STRIP,
     '["embedding", "llm", "vlm", "", "sorcery"].map((type) => (shelf(ENG({ models: [MDL({ type })] })).match(/data-t="node-engine-job" data-t-id="([^"]*)">([^<]*)</) || [0, "none", ""]).slice(1).join("|"))',
     json.dumps(["embed|⟦embedding⟧ " + _en("jobEmbed"), "none|", "none|", "none|", "none|"], ensure_ascii=False),
     "строка говорит только то, что отличает: эмбеддинги помечены (их выход — слот эмбеддингов); чат-модель (llm, vlm) "
     "— обычное дело строки, без чипа; тип не сказан (Ollama) или непонятен — без догадки"),
    ("shelf_cloud_mark",
     STRIP,
     '(h => [(h.match(/<span class="node-engine-cloud" title="([^"]*)">([^<]*)</) || [0, "none", ""]).slice(1), h.includes("mbadge")])'
     '(shelf(ENG({ models: [MDL({ name: "gpt-oss:120b-cloud", remote: true, fileBytes: 384 })] })))',
     json.dumps([[_esc(_en("nodeEngineCloudModelHint")), "⟦cloud⟧"], False], ensure_ascii=False),
     "облачная модель Ollama — ☁ с подсказкой «на серверах Ollama», без размера на диске"),
    ("shelf_escaped",
     STRIP,
     '(h => [h.includes("&lt;b&gt;x"), h.includes("<b>x")])(shelf(ENG({ label: "<b>x", controls: ["unload", "delete"], models: [MDL({ name: "<b>x", params: "<b>x" })] })))',
     '[true, false]',
     "имя модели, её параметры и имя движка экранируются — и в тексте, и в атрибутах кнопок"),
    ("shelf_engine_colour",
     STRIP,
     '[ENG(), ENG({ kind: "lmstudio", label: "LM Studio" }), ENG({ kind: "Bad Kind" })].map((e) => (h => [(h.match(/<div class="(engine-shelf[^"]*)"/) || [])[1], (h.match(/<div class="(shelf-line[^"]*)"/) || [])[1]])(shelf({ ...e, models: [MDL()] })))',
     json.dumps([["engine-shelf engine-ollama", "shelf-line engine-ollama"],
                 ["engine-shelf engine-lmstudio", "shelf-line engine-lmstudio"],
                 ["engine-shelf", "shelf-line"]]),
     "полка и её строки — в цвет движка; negative: вид, который не годится в имя класса, цвета не получает"),
    ("view_shelf_under_its_strip",
     STRIP + r' const view = (n, servers = []) => [...m.nodeEngineGroupsHtml(n, servers).matchAll(/<div class="node-launcher-group">|data-t="(node-engine(?:-missing)?|engine-shelf)" data-t-id="([^"]*)"/g)].map((x) => x[1] ? x[1] + " " + x[2] : "group");',
     '[view({ ...node, engines: [ENG({ models: [MDL()] }), ENG({ kind: "lmstudio", label: "LM Studio", port: 1234, models: [MDL({ name: "g" })] })] }),'
     ' view({ ...node, engines: [ENG({ kind: "foo", models: [MDL()] })] }),'
     ' view({ ...node, engines: [ENG({ state: "stopped", models: null })] }), view({ ...node, engines: [ENG({ kind: "llama-server" })] })]',
     json.dumps([["group", "node-engine h1:ollama:11434", "engine-shelf h1:ollama", "group", "node-engine h1:lmstudio:1234", "engine-shelf h1:lmstudio"],
                 [], ["group", "node-engine h1:ollama:11434"], []]),
     "полка движка — сразу под его полосой, в одной группе, до следующего движка (выбор оператора, 2026-09-26: модель "
     "без ячейки видна, её не надо искать под чипом); negative: движок, в котором ячейки не живут (foo), и раннер "
     "каравана — ни полосы, ни полки; стоящий движок — полоса без полки"),
    ("view_missing_says_so",
     STRIP,
     'norm(m.nodeEngineGroupsHtml({ ...node, engines: null }, [cell("lmstudio", "google/gemma-4-e4b")]))',
     json.dumps('<div class="node-launcher-group"><div class="engine-strip missing engine-lmstudio" data-t="node-engine-missing" data-t-id="h1:lmstudio">'
                + _esc(_en("engineNotReported").replace("{engine}", "LM Studio")) + '</div></div>', ensure_ascii=False),
     "negative: у машины есть ячейка в LM Studio, а её скаут движка не сообщает — так и сказано над чипами, при любом "
     "чипе (её ячейки не запустятся), имя из реестра; пустое место не рисуется"),
    ("view_order_follows_the_chips",
     STRIP,
     '[...m.nodeEngineGroupsHtml({ ...node, engines: [ENG({ kind: "lmstudio", label: "LM Studio", port: 1234, state: "stopped", models: null }), ENG()] }, [])'
     '.matchAll(/data-t="node-engine" data-t-id="([^"]*)" data-t-state="([^"]*)"/g)].map((x) => x[1] + " " + x[2])',
     '["h1:ollama:11434 ok", "h1:lmstudio:1234 stopped"]',
     "полосы — в порядке чипов (реестр: Ollama, потом LM Studio), а не в порядке отчёта скаута; стоящий движок — тоже "
     "полоса: его тумблер и есть способ запустить"),
    ("view_needs_the_registry",
     '',
     'm.nodeEngineGroupsHtml({ ...node, engines: [ENG({ models: [MDL()] })] }, [])',
     '""',
     "negative: реестр не называет раннеров ячеек движка (старый контроллер) — ни полосы, ни полки"),
]

PINS += [
    # ── a machine's llama.cpp build (2026-09-27: moved from its header to the caravan's strip) ──
    ('llama_build_chip_in_sync',
     'st.setState({ ...st.state, llamaCpp: { version: "version: 9947 (abc1234)", git: { head: "abc1234" } } });',
     'norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", llamaBinaryMtime: "2026-08-11T12:00:00", servers: [] }))',
     json.dumps('<span class="llama-ver-chip" title="version: 9947 (abc1234) · 2026-08-11T12:00:00">b9947<span class="llama-ver-date"> 2026-08-11</span></span>'
                '<button class="llama-ver-refresh" type="button" data-update-client-llama="h1" title="' + _esc(_en("updateClientLlama"))
                + '" aria-label="' + _esc(_en("updateClientLlama")) + '">⟦update⟧</button>', ensure_ascii=False),
     'сборка машины та же, что у контроллера: номер и дата (полная версия — в подсказке), ⇪ — обновить; negative: ни ⬆, ни «устарел»'),
    ('llama_build_chip_outdated_and_building',
     'st.setState({ ...st.state, llamaCpp: { version: "version: 9950 (def5678)", git: { head: "def5678" } } });',
     '[norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", llamaBinaryMtime: "", servers: [] })).startsWith(\'<span class="llama-ver-chip outdated"\'),'
     ' norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", servers: [] })).includes("b9947 ⟦newer⟧</span>"),'
     ' (norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", servers: [], llamaUpdate: { running: true, lastLine: "[ 40%] ggml" } })).match(/<span class="llama-ver-building" title="([^"]*)">([^<]*)</) || []).slice(1),'
     ' norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", servers: [], llamaUpdate: { running: true } })).includes("data-update-client-llama"),'
     ']',
     json.dumps([True, True, ["[ 40%] ggml", "⟦queue⟧ " + _en("clientLlamaBuilding")], False], ensure_ascii=False),
     'другой коммит, чем у контроллера, — ⬆ и оранжевый значок; идёт сборка — ⏳ с последней строкой в подсказке вместо ⇪'),
    ('llama_build_chip_same_commit_other_length',
     'st.setState({ ...st.state, llamaCpp: { version: "version: 9947 (abc1234)" } });',
     '[norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc123456)", servers: [] })).includes("outdated"),'
     ' norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9901 (abc12)", servers: [] })).includes("outdated")]',
     '[false, false]',
     'boundary: хеш того же коммита другой длины (клоны сокращают по-разному) — не «устарел», и номер сборки тогда не в счёт; '
     'сравнение по началу, строгое равенство красило синхронный флот'),
    ('llama_build_chip_stale_and_absent',
     'st.setState({ ...st.state, llamaCpp: { version: "version: 9947 (abc1234)" } });',
     '[norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", llamaBinaryMtime: "2023-11-14T22:10:00",'
     ' servers: [{ port: 22001, startedAt: 1_699_999_500 }] })).includes(\'<span class="llama-ver-stale" title="\'),'
     ' norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", llamaBinaryMtime: "2023-11-14T22:10:00",'
     ' servers: [{ port: 22001, startedAt: 1_700_000_040 }] })).includes("llama-ver-stale"),'
     ' m.llamaBuildChipHtml({ id: "h1", servers: [] }), m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "garbage", servers: [] })]',
     '[true, false, "", ""]',
     'сборка запущена раньше, чем пересобран бинарь на диске, — ⟳ «устарел»; negative: запущена после — метки нет; машина '
     'не сообщает сборку (или сообщает мусор) — значка нет вовсе, а не пустой'),
    # ⇪ says what it installs (1.3.570): the controller's commit is what it sends, and an empty one means "the latest release"
    ('llama_build_chip_controller_without_commit',
     'st.setState({ ...st.state, llamaCpp: { binaryExists: false, version: "llama-server binary not found", git: { branch: "", head: "" } } });',
     '(h => [(h.match(/<button class="llama-ver-refresh" type="button" data-update-client-llama="([^"]*)" title="([^"]*)" aria-label="([^"]*)">([^<]*)</) || []).slice(1),'
     ' h.includes("outdated"), h.includes("⟦newer⟧")])'
     '(norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", llamaBinaryMtime: "2026-08-11T12:00:00", servers: [] })))',
     json.dumps([["h1", _esc(_en("updateClientLlamaLatest")), _esc(_en("updateClientLlamaLatest")), "⟦update⟧"], False, False], ensure_ascii=False),
     "контроллер без своей сборки llama.cpp (в контейнере, как на NAS): ⇪ есть и говорит, что ставит последний релиз, а не «сборку контроллера», "
     "которой нет (раньше слова обещали сборку, а уходил пустой тег); negative: ни ⬆, ни «устарел» — сравнивать машине не с чем"),
    ('llama_build_chip_controller_not_read',
     'st.setState({ ...st.state, llamaCpp: null });',
     '(() => { const chip = (n) => norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", servers: [], ...n }));'
     ' const none = chip({}); st.setState({ ...st.state, llamaCpp: { version: "version: 9947 (abc1234)" } }); const noGit = chip({});'
     ' st.setState({ ...st.state, llamaCpp: { version: "version: 9947 (abc1234)", git: {} } }); const emptyGit = chip({});'
     ' return [none.includes("b9947"), none.includes("data-update-client-llama"), noGit.includes("data-update-client-llama"),'
     ' emptyGit.includes(\'title="\' + ' + json.dumps(_esc(_en("updateClientLlamaLatest")), ensure_ascii=False) + ' + \'"\'),'
     ' norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", servers: [], llamaUpdate: { running: true } })).includes("llama-ver-building")]; })()',
     '[true, false, false, true, true]',
     "пока контроллер не сказал, что у него за llama.cpp (нет чтения, нет блока git), ⇪ не рисуется — слов подобрать не к чему; "
     "значок сборки машины и ⏳ при сборке остаются; boundary: блок git без коммита — контроллер СКАЗАЛ, что коммита нет: ⇪ есть, слова про последний релиз"),
    # llama.cpp from its package (#229): the chip says the version in use, and nothing of the build of before's ⇪, ⬆ or ⟳
    ('llama_build_chip_package',
     'st.setState({ ...st.state, llamaCpp: { version: "version: 9950 (def5678)", git: { head: "def5678" } } });',
     '(() => { const P = (use) => ({ versions: ["v1.1.0", "b12854"], use, pin: "v1.1.0" });'
     ' const chip = (pkg, n = {}) => norm(m.llamaBuildChipHtml({ id: "h1", llamaBinaryVersion: "version: 9947 (abc1234)", llamaBinaryMtime: "2023-11-14T22:10:00",'
     ' servers: [{ port: 22001, startedAt: 1_699_999_500 }], enginePackages: { "llama-server": pkg }, ...n }));'
     ' const pin = chip(P({ state: "pin", version: "v1.1.0", chosen: null }));'
     ' const label = (h) => (h.match(/data-t="llama-package-chip" data-t-state="([^"]*)" title="[^"]*">([^<]*)</) || []).slice(1);'
     ' return [label(pin), pin.includes("data-update-client-llama") || pin.includes("⟦newer⟧") || pin.includes("llama-ver-stale") || pin.includes("outdated"),'
     ' label(chip(P({ state: "chosen", version: "b12854", chosen: "b12854" }))), label(chip(P({ state: "missing", version: null, chosen: "b12900" }))),'
     ' label(chip(P({ state: "none", version: null, chosen: null }))), label(chip(P({ state: "none", version: null, chosen: null }), { llamaBinaryVersion: "" })),'
     ' label(chip(P({ state: "unreadable", why: "x" }))), chip({ versions: [] }).includes("data-update-client-llama")]; })()',
     json.dumps([["pin", "v1.1.0"], False, ["chosen", "b12854"], ["missing", "⟦warn⟧ b12900"], ["none", "⟦warn⟧ v1.1.0"], ["none", "⟦warn⟧ v1.1.0"], ["unreadable", "?"], True],
                ensure_ascii=False),
     "машина держит версию пакета llama.cpp: значок — версия, на которой стартуют сборки (выбранная или версия пакета); negative: ни ⇪, ни ⬆, "
     "ни ⟳ прежней установки — её обновление там отказывает; потерянный выбор — ⚠ с его именем; версии есть, ни одна не в работе — ⚠ с версией "
     "пакета, с прежней сборкой на машине и без неё; выбор не читается — «?»; machine без версий пакета — прежний значок с ⇪"),
]

# The caravan on a machine's card (2026-09-27, round 10: the operator chose A):
# the strip, and under it one line, "+ Add model" — not the list of models. It
# counts the models the cell editor offers less the ones a cell of this
# machine names, carries the machine to the editor and makes nothing itself.
CARAVAN = (STRIP
           + ' const MM = (path, extra = {}) => ({ path, name: path.split("/").pop(), kind: "model", sizeGb: 1.5, mtime: 100,'
           ' capability: "text", ggufMeta: {}, detectedFamily: "", ...extra });'
           ' const cv = (n, servers, models) => norm(m.nodeCaravanGroupHtml(n, servers, models));'
           r' const addOf = (h) => (h.match(/<button type="button" class="caravan-add"[^>]*>/) || ["none"])[0];'
           r' const countOf = (h) => (h.match(/<span class="caravan-add-count">([^<]*)</) || [0, "none"])[1];'
           ' const EIGHT = () => Array.from({ length: 8 }, (_, i) => MM(`m${i}/q/model-${i}.gguf`, { mtime: 100 + i }));')

PINS += [
    ("caravan_models_which_and_order",
     CARAVAN,
     '[m.caravanModelsWithoutCell(node, [{ slotConfig: { MODEL_FILE: "a/b.gguf" } }, { slotConfig: {} }], [MM("a/b.gguf", { mtime: 300 }),'
     ' MM("c/d.gguf", { mtime: 100 }), MM("g/h.gguf", { mtime: 200 }), MM("e/f.gguf", { mtime: 200 }), MM("x/mmproj.gguf", { kind: "mmproj", mtime: 999 }),'
     ' null, { kind: "model" }]).map((x) => x.path), m.caravanModelsWithoutCell(node, [], null), m.caravanModelsWithoutCell(node, [], "x"),'
     ' (() => { st.setState({ ...st.state, models: [MM("s/q/page.gguf")] }); const r = m.caravanModelsWithoutCell(node, []).map((x) => x.path);'
     ' st.setState({ ...st.state, models: [] }); return r; })()]',
     json.dumps([["e/f.gguf", "g/h.gguf", "c/d.gguf"], None, None, ["s/q/page.gguf"]]),
     "без ячейки — модели редактора, которых не называет ячейка этой машины, новые первыми (при равном времени — по пути); "
     "без списка — список страницы (state.models, тот же, что у редактора); negative: модель, которую называет ячейка "
     "машины, проектор (mmproj), запись без пути — не в счёт; список ещё не пришёл — null, а не «моделей нет»"),
    ("caravan_strip_without_list",
     CARAVAN + ' st.setState({ ...st.state, llamaCpp: { version: "version: 9947 (abc1234)", git: { head: "abc1234" } } });',
     '(h => [(h.match(/data-t="(node-caravan)" data-t-id="([^"]*)"/) || []).slice(1), (h.match(/<span class="es-ver">([^<]*)</) || [0, "none"])[1],'
     ' (h.match(/<span class="llama-ver-chip" title="[^"]*">([^<]*)</) || [0, "none"])[1], h.includes("data-update-client-llama=\\"h1\\""),'
     ' h.includes("href="), h.includes("es-sub"), h.includes("models-bar-arrow"),'
     ' h.includes("node-caravan-download"), h.includes("node-engine-serve"), h.includes("fr-switch"), addOf(h).includes("data-caravan-add"),'
     ' countOf(h), h.includes("node-engine-state")])'
     '(cv({ ...node, llamaBinaryVersion: "version: 9947 (abc1234)" }, [], null))',
     json.dumps([["node-caravan", "h1:caravan"], "llama.cpp", "b9947", True,
                 False, False, False,
                 False, False, False, False, "none", False]),
     "полоса каравана (2026-09-27, перенос оператора): llama.cpp и значок сборки машины с ⇪ (он ушёл из шапки); "
     "negative: ни ссылок, ни второй строки — 📦 Models и 🤗 Hugging Face теперь в шапке каждой страницы (владелец, "
     "2026-10-24), «download» больше нет, тумблера нет (караван запускает ячейки, а не сервер); «＋ Add model» нет (issue #11)"),
    ("caravan_strip_without_build",
     CARAVAN,
     '(h => [h.includes("es-ver"), h.includes("llama-ver-chip"), h.includes("node-caravan")])(cv(node, [], []))',
     '[false, false, true]',
     "boundary: машина не сообщает сборку llama.cpp — ни «llama.cpp», ни пустого значка; полоса на месте"),
    ("caravan_no_add_button",
     CARAVAN,
     '(h => [addOf(h), (h.match(/<span class="caravan-add-label">([^<]*)</) || [0, "none"])[1], countOf(h),'
     ' h.includes("engine-shelf"), h.includes(\'data-t="engine-model"\'), h.includes("node-engine-more"), h.includes("node-engine-state")])'
     '(cv(node, [], EIGHT()))',
     json.dumps(["none", "none", "none", False, False, False, False], ensure_ascii=False),
     "negative: строки «＋ Add model» под полосой нет — визард удалён (issue #11), счёт моделей без ячейки больше не рисуется; "
     "полки, строк моделей и «ещё N» тоже нет"),
    ("caravan_busy_and_said",
     CARAVAN + ' const said = (h) => (h.match(/node-engine-state topology-muted">([^<]*)</) || [0, "none"])[1];',
     '[(() => { rc._reservingCells.set("h1", { startedAt: 1 }); const h = cv(node, [], [MM("a/q/x.gguf")]); rc._reservingCells.clear();'
     ' return [addOf(h), addOf(h).includes("data-caravan-add")]; })(),'
     ' said(cv(node, [], [])), said(cv(node, [], [MM("x/q/mmproj.gguf", { kind: "mmproj" })])),'
     ' [said(cv(node, [{ slotConfig: { MODEL_FILE: "a/q/x.gguf" } }], [MM("a/q/x.gguf")])),'
     ' countOf(cv(node, [{ slotConfig: { MODEL_FILE: "a/q/x.gguf" } }], [MM("a/q/x.gguf")]))], said(cv(node, [], [MM("a/q/x.gguf")]))]',
     json.dumps([["none", False], _esc(_en("shelfCaravanNoModels").replace("[[download|Download]]", "⟦download⟧")), _esc(_en("shelfCaravanNoModels").replace("[[download|Download]]", "⟦download⟧")),
                 [_esc(_en("shelfCaravanAllHaveCells").replace("[[download|Download]]", "⟦download⟧")), "none"], "none"], ensure_ascii=False),
     "кнопки «＋ Add model» нет и при резерве (issue #11); моделей нет (или только "
     "проекторы) — так и сказано под полосой; у каждой модели есть ячейка на этой машине — сказано, и счёта «0» нет; "
     "negative: есть что добавить — ничего не сказано"),
]

# What a machine's next boot does to its NVIDIA card (2026-09-26): the
# controller's DriverOutlook concludes, the card only words it — at the head
# of the Compute column.
DRV = ' const warn = (w, n = node) => norm(m.nodeDriverWarningsHtml({ ...n, driverWarnings: w }));'

PINS += [
    ("driver_warning_untrusted",
     DRV,
     'warn([{ kind: "nextBootNoDriver", reason: "untrusted-key", kernel: "7.0.0-34-generic", package: "linux-modules-nvidia-610-open-7.0.0-34-generic" }])',
     json.dumps('<div class="node-driver-warning" role="status" data-t="node-driver-warning" data-t-id="h1:nextBootNoDriver">'
                '<span aria-hidden="true">⟦warn⟧</span> '
                + _esc(_en("driverNextBootUntrusted").replace("{kernel}", "7.0.0-34-generic") + " "
                       + _en("driverInstallPackage").replace("{package}", "linux-modules-nvidia-610-open-7.0.0-34-generic"))
                + '</div>', ensure_ascii=False),
     "утро 26 сентября словами: у нового ядра только сборка DKMS с ключом машины, которому Secure Boot не доверяет, — "
     "и что поставить до перезагрузки; хук с машиной и видом предупреждения"),
    ("driver_warning_reasons",
     DRV + r' const text = (h) => (h.match(/<\/span> ([^<]*)<\/div>/) || [0, "none"])[1];',
     '["missing", "unsigned"].map((r) => text(warn([{ kind: "nextBootNoDriver", reason: r, kernel: "K", package: null }])))',
     json.dumps([_esc(_en("driverNextBootMissing").replace("{kernel}", "K") + " " + _en("driverInstallGeneric")),
                 _esc(_en("driverNextBootUnsigned").replace("{kernel}", "K") + " " + _en("driverInstallGeneric"))],
                ensure_ascii=False),
     "нет модуля и неподписанный модуль — свои слова; пакет неизвестен — общий совет, без выдуманного имени"),
    ("driver_warning_reboot",
     DRV + r' const text = (h) => (h.match(/<\/span> ([^<]*)<\/div>/) || [0, "none"])[1];',
     '[text(warn([{ kind: "rebootForDriver", installed: "610.57.04", loaded: "610.43.02" }])),'
     ' (warn([{ kind: "rebootForDriver", installed: "610.57.04", loaded: "610.43.02" }]).match(/data-t-id="([^"]*)"/) || [])[1]]',
     json.dumps([_esc(_en("driverRebootNeeded").replace("{installed}", "610.57.04").replace("{loaded}", "610.43.02")),
                 "h1:rebootForDriver"], ensure_ascii=False),
     "драйвер установлен новый, а в памяти старый — новые ячейки не откроют карту до перезагрузки"),
    ("driver_warning_nothing",
     DRV,
     '[warn([]), warn(null), warn("x"), warn([{ kind: "nextBootNoDriver", reason: "other", kernel: "K" }]), warn([{ kind: "unknown" }]),'
     ' warn([null])]',
     json.dumps(["", "", "", "", "", ""]),
     "negative: предупреждений нет, не список, причина или вид, которых доска не знает, пустая запись — ничего не "
     "рисуется, а не пустая рамка"),
    ("driver_warning_escaped",
     DRV,
     'warn([{ kind: "nextBootNoDriver", reason: "missing", kernel: "<b>k", package: "<i>p" }]).includes("<b>")',
     'false',
     "ядро и пакет из отчёта скаута экранированы"),
]

# #183: a cell whose charge has passed the soft ceiling of its own systemd scope gets its pages taken back by the kernel in
# the middle of a request — the Basalt build on the GPU machine ran 20×–50× slower for an evening this way, and the board said nothing.
# The squeeze is decided once (cell-memory.js), the page only shows it: on the machine's warning line, in the cell's name, on
# the card's chip, and in the window — its tile of the charge and its «worth knowing» line.
# #204 (the owner, 2026-11-20: «кроме текущей подписи пиши там "что это значит"»): where there is room, the same line says
# in words what the digits mean — above the ceiling the kernel takes back the pages a disk can hand over again, the engine's
# code among them, and reading and generation fall together — and what the operator can do. The words are cell-memory.js's;
# a line that wrote its own sentence would be a second place a squeeze is explained, and the two would drift.
SQUEEZE_LINE = ". ".join([_en("machineDoingSqueezed").replace("{charge}", "46.0G").replace("{ceiling}", "45.0G"),
                          _en("cwScopeSqueezedMeans"), _en("cwScopeSqueezedFix")])
MEM_SQ = (' const MEMS = { chargeBytes: 46 * 1024 ** 3, highBytes: 45 * 1024 ** 3, maxBytes: 48 * 1024 ** 3, highEvents: 9, stallMicros: 7 * 10 ** 6 };'
          ' const MEMR = { ...MEMS, chargeBytes: 38 * 1024 ** 3 };'
          ' const CHIP = (h, want) => (norm(h).match(/class="([^"]*)" data-t="cell-mem-limit" data-t-state="(\\w+)"/) || [0]).slice(1)'
          '.concat([...norm(h).matchAll(/data-t="cell-mem-limit" data-t-state="(\\w+)"/g)].filter((x) => x[1] === want).length);'
          ' const WARN = (h) => (norm(h).match(/class="fr-warn" title="([^"]*)"/) || [])[1] ?? null;'
          ' const TIP = (h) => (norm(h).match(/data-t="cell-mem-limit" data-t-state="squeezed" title="([^"]*)"/) || [])[1] || "";'
          ' const LOUD = (h) => /<div class="is-warn" data-t="machine-build-fact" data-t-id="ram"/.test(norm(h));'
          ' const PICKS = new Map([["c22001", true]]);')

PINS += [
    ("memory_squeeze_machine_line",
     MEM_SQ,
     '[norm(m.nodeMemorySqueezeHtml([{ cellId: "c22001", model: "Qwen3-14B", memory: MEMS }])),'
     ' m.nodeMemorySqueezeHtml([{ cellId: "c22001", memory: MEMR }]), m.nodeMemorySqueezeHtml([{ cellId: "c22001" }]), m.nodeMemorySqueezeHtml("x")]',
     json.dumps([
         '<div class="node-driver-warning" role="status" data-t="node-memory-squeeze" data-t-id="c22001"><span aria-hidden="true">⟦limit⟧</span> '
         + "Qwen3-14B: " + _esc(SQUEEZE_LINE) + "</div>",
         "", "", ""], ensure_ascii=False),
     "сжатую сборку машина называет своей строкой — именем, цифрами и словами о том, что они значат и что с этим сделать (issue #183, #204); "
     "negative: есть запас, предела нет, не список — строк нет, и объяснения задавленной сборки никто не рисует заранее"),
    ("memory_squeeze_folded_line_hover",
     MEM_SQ,
     '[WARN(m.nodeServerCardHtml(node, mk({ phase: "running", memory: MEMS }), { fold: true, picks: PICKS })),'
     ' WARN(m.nodeServerCardHtml(node, mk({ phase: "running", memory: MEMR }), { fold: true, picks: PICKS }))]',
     json.dumps([_esc(_en("cwScopeSqueezedMeans")), None], ensure_ascii=False),
     "значок у свёрнутой строки запущенной сборки коротко говорит, что на неё давит (issue #204) — полная версия там, где есть место; "
     "negative: сборка с запасом не получает ни значка, ни объяснения"),
    ("memory_squeeze_card_chip",
     MEM_SQ,
     'CHIP(m.nodeServerCardHtml(node, mk({ phase: "running", memory: MEMS })), "squeezed")'
     ' .concat(CHIP(m.nodeServerCardHtml(node, mk({ phase: "running", memory: MEMR })), "squeezed"))',
     json.dumps(["mbadge mbadge-mem-limit mbadge-mem-squeezed", "squeezed", 1, "mbadge mbadge-mem-limit", "room", 0], ensure_ascii=False),
     "карточка сжатой сборки — чип янтарный и в своём состоянии; у сборки с запасом — тот же чип спокойный (число видно заранее, не только беда)"),
    ("memory_squeeze_fact_and_alert",
     MEM_SQ,
     ('((h) => [CW(h).facts.ram, LOUD(h), (norm(h).match(/data-t="cell-mem-limit" data-t-state="squeezed"/g) || []).length,'
      ' TIP(h).includes(%s) && TIP(h).includes(%s)])'
      '(drawDetails(node, mk({ phase: "running", genTps: 10, ramBytes: 44 * 1024 ** 3, memory: MEMS }), { fold: true }))'
      ' .concat(((h) => [CW(h).facts.ram, LOUD(h), (norm(h).match(/data-t="cell-mem-limit" data-t-state="squeezed"/g) || []).length,'
      ' TIP(h).includes(%s) && TIP(h).includes(%s)])'
      '(drawDetails(node, mk({ phase: "running", genTps: 10, ramBytes: 36 * 1024 ** 3, memory: MEMR }), { fold: true })))'
      % (_j(_esc(_en("cwScopeSqueezedMeans"))), _j(_esc(_en("cwScopeSqueezedFix"))),
         _j(_esc(_en("cwScopeSqueezedMeans"))), _j(_esc(_en("cwScopeSqueezedFix"))))),
     json.dumps([["44.0 of 45 GB", f"{_en('cwMemHeld')} · {_en('cwScopeSqueezed').replace('{ceiling}', '45.0G')}"], True, 1, True,
                 ["36.0 of 45 GB", f"{_en('cwMemHeld')} · {_en('cwScopeRoom').replace('{ceiling}', '45.0G')}"], False, 0, False], ensure_ascii=False),
     "сжатая сборка: в фактах RAM — сколько держит и свой предел, цветом предупреждения и словами «сверх предела», и в «стоит знать» он же — его "
     "подсказка говорит, что это значит и что сделать (issue #204); negative: с запасом — тот же предел спокойными словами, «знать» не о чем, и "
     "никто не объясняет задавливание, которого нет"),
]

# A cell reserved in an engine (2026-09-25): the registry names the engine
# runners (engineCell), the machine's report names the engine and its model.
ENGINE_CELL = (
    ENGINE_REG
    + ' const EC = (extra = {}, cfg = {}) => ({ cellId: "c22031", port: null, isSlot: true, model: "qwen3:8b", phase: "stopped", bootSupported: true, ...extra,'
    ' slotConfig: { RUNNER: "ollama", CELL_KIND: "command", ENGINE_MODEL: "qwen3:8b", ENGINE_PORT: "11434", ...cfg } });'
    ' const EN = (mdl = {}) => ({ ...node, engines: [ENG({ models: [MDL({ type: "llm", ...mdl })] })] });'
    r' const chipsOf = (h) => [...((h.match(/<span class="model-chips">(.*?)<\/span><\/div>/) || [0, ""])[1]).matchAll(/>([^<]+)</g)].map((x) => x[1]);'
    ' const clsOf = (h) => (h.match(/<article class="([^"]*)"/) || [])[1];'
)

PINS += [
    ("enginecell_stopped_card",
     ENGINE_CELL,
     '(h => [clsOf(h), chipsOf(h), h.includes(\'data-t="cell-configure"\'), (h.match(/data-node-cell-runner="([^"]*)"/) || [])[1]])(norm(m.nodeServerCardHtml(EN(), EC())))',
     '["node-server configured-cell engine-cell engine-ollama", ["⟦text⟧ LLM", "🟠 Ollama", "RAM —", "GPU —", "⟦size⟧ 8.2B", "⟦quant⟧ Q4_K_M"], false, "ollama"]',
     "positive: ячейка в Ollama — класс запускающего (оранжевый), работа модели по отчёту движка, значок движка из реестра, "
     "значки памяти с прочерком (стоит: где её загрузит движок, не знаем — не «≈размер файла» на чужую карту), её параметры и квант; "
     "шестерёнки редактора нет — ячейку движка делают на шаге резерва; старт знает раннер (ollama), а не «command»"),
    ("enginecell_running_memory",
     ENGINE_CELL,
     '(h => [clsOf(h), chipsOf(h), (h.match(/title="([^"]*)">GPU 5.6G/) || [])[1]])(norm(m.nodeServerCardHtml(EN({ loaded: true, vramBytes: 6000000000, memBytes: 6500000000, contextLength: 8192 }), EC({ phase: "running" }))))',
     '["node-server running engine-cell engine-ollama", ["⟦text⟧ LLM", "🟠 Ollama", "RAM 0.5G", "GPU 5.6G", "⟦limit⟧ ", "—/—", "⟦size⟧ 8.2B", "⟦quant⟧ Q4_K_M", "⟦context-window⟧ 8.2k"], "Memory Ollama holds for this model, as the engine reports it."]',
     "positive: работает — память та, что движок держит под модель: на карте (VRAM из его отчёта, GPU 5.6G) и остаток от общей в RAM (6,5 ГБ минус 6,0: RAM 0.5G), "
     "и окно модели; negative: без gpuIndexes она НЕ «CPU» — процесс ячейки модели не держит"),
    ("enginecell_name_verbatim",
     ENGINE_CELL,
     '(h => [clsOf(h), (h.match(/<strong class="node-model-name" title="([^"]*)"><span>([^<]*)</) || []).slice(1), chipsOf(h)])(norm(m.nodeServerCardHtml({ ...node, engines: [ENG({ kind: "lmstudio", label: "LM Studio", port: 1234, models: [MDL({ name: "google/gemma-4-e4b", type: "vlm", params: "4B", fileBytes: 3000000000 })] })] }, EC({ model: "gemma-4-e4b" }, { RUNNER: "lmstudio", ENGINE_MODEL: "google/gemma-4-e4b", ENGINE_PORT: "1234" }))))',
     '["node-server configured-cell engine-cell engine-lmstudio", ["google/gemma-4-e4b", "google/gemma-4-e4b"], ["⟦text⟧ LLM", "🟣 LM Studio", "RAM —", "GPU —", "⟦size⟧ 4B", "⟦quant⟧ Q4_K_M"]]',
     "positive: LM Studio — фиолетовый класс; имя модели дословно, как его зовёт движок (google/gemma-4-e4b), а не "
     "выжатое из него имя файла (gemma-4-e4b)"),
    ("enginecell_line_and_window",
     ENGINE_CELL,
     '(h => [(h.match(/<div class="(fold-row cell-row[^"]*)"/) || [])[1], (h.match(/<span class="fr-name">([^<]*)</) || [])[1], CW(h).runner])(norm(drawPair(EN(), EC(), { fold: true })))',
     '["fold-row cell-row parked engine-ollama", "qwen3:8b", "ollama"]',
     "The engine cell row and the selected inline details keep the same engine theme and model name."),
    ("enginecell_stopped_but_engine_holds_it",
     ENGINE_CELL,
     'chipsOf(norm(m.nodeServerCardHtml(EN({ loaded: true, vramBytes: 6000000000 }), EC())))',
     '["⟦text⟧ LLM", "🟠 Ollama", "RAM —", "GPU —", "⟦size⟧ 8.2B", "⟦quant⟧ Q4_K_M"]',
     "boundary: ячейка стоит, а движок держит её модель (загрузил кто-то другой) — у стоящей ячейки прочерки, "
     "как у любой стоящей, а не чужая загрузка"),
    ("enginecell_line_name_verbatim",
     ENGINE_CELL,
     '(norm(m.nodeServerCardHtml(EN(), EC({ model: "gemma-4-e4b" }, { ENGINE_MODEL: "google/gemma-4-e4b" }), { fold: true })).match(/<span class="fr-name">([^<]*)</) || [])[1]',
     '"google/gemma-4-e4b"',
     "positive: и в строке имя модели дословно, как в карточке и в окне"),
    ("enginecell_engine_not_reported",
     ENGINE_CELL,
     '(h => [clsOf(h), chipsOf(h)])(norm(m.nodeServerCardHtml({ ...node, engines: [] }, EC())))',
     '["node-server configured-cell engine-cell engine-ollama", ["🟠 Ollama", "RAM —", "GPU —"]]',
     "negative: движка в отчёте машины нет — ячейка всё равно названа ячейкой Ollama, а работы модели и памяти нет: "
     "их не у кого спросить, и вместо чисел прочерки, а не догадки"),
    ("enginecell_line_without_report_has_no_device",
     ENGINE_CELL,
     '(h => { const line = h.slice(0, h.indexOf("cell-window-backdrop")); return [line.includes("fr-name"), (line.match(/class="mbadge[^"]*"[^>]*>([^<]*)</) || [0, "none"])[1]]; })(norm(m.nodeServerCardHtml({ ...node, engines: [] }, EC(), { fold: true })))',
     '[true, "RAM —"]',
     "negative: движка в отчёте нет — в строке значки памяти с прочерком (первый — «RAM —»), и не подставлен чип устройства (⚙ auto): "
     "где считает движок, говорит движок"),

    ("line_switch_carries_the_card_name",
     ENGINE_CELL,
     '[norm(m.nodeServerCardHtml(EN(), EC({}, { ENGINE_MODEL: "google/gemma-4-e4b" }), { fold: true })),'
     ' norm(m.nodeServerCardHtml(node, mk({ model: "", slotConfig: { RUNNER: "custom", CELL_KIND: "command", COMMAND: "exec bash ~/run_tts.sh $PORT" } }), { fold: true })),'
     ' norm(m.nodeServerCardHtml(node, mk({ phase: "running", model: "x\\"<b>.gguf" }), { fold: true })),'
     ' norm(m.nodeServerCardHtml(node, { cellId: "c22001", port: null, isSlot: true, phase: "reserved" }, { fold: true }))]'
     '.map((h) => (h.match(/class="fr-switch"[^>]*?data-node-cell-model="([^"]*)"/) || [0, "none"])[1])',
     json.dumps(["google/gemma-4-e4b", "bash ~/run_tts.sh $PORT", "x&quot;&lt;b&gt;", "none"]),
     "тумблер строки несёт имя, которое показывает карточка, — для вопроса «запустить/остановить …?»: модель движка "
     "дословно, у командной ячейки — её команда без exec, странное имя экранировано; negative: зарезервированная — "
     "тумблер заперт, имени нет"),
    ("enginecell_needs_engine_cell_in_registry",
     ENGINE_CELL + ' st.setState({ config: {}, runners: [{ id: "llama-server" }, { id: "ollama" }], artifacts: [], models: [], paths: {} });',
     'clsOf(norm(m.nodeServerCardHtml(EN(), EC({ phase: "running" }))))',
     '"node-server running cpu-cell"',
     "as-is: реестр без engineCell (старый контроллер) — прежняя командная сборка: без gpuIndexes её зовут CPU; признак "
     "ячейки движка — только в реестре"),
]

# A machine with a caravan cell (:22001) and a cell in Ollama (:22031), both
# parked; the lane is drawn as the board draws it.
LANE = (ENGINE_CELL
        + ' const laneRaw = (engines, servers) => { st.setTopology({ ...st.topology, nodes: [{ ...node, engines, servers }] }); return m.nodesLaneHtml(); };'
        ' const lane = (engines, servers) => norm(laneRaw(engines, servers));'
        r' const chips = (h) => [...h.matchAll(/data-t-id="(h1:[a-z]+)" aria-pressed="(true|false)" title="[^"]*">(<span class="ncf-dot( up)?" aria-hidden="true"><\/span>)?([^<]*)<span class="ncf-count">(\d+)</g)].map((x) => [x[1], x[2] === "true", x[3] ? (x[4] ? "up" : "down") : "", x[5], Number(x[6])]);'
        r' const marks = (h) => [...h.matchAll(/data-cell-hidden="([^"]*)" data-cell-hidden-by="([^"]*)"/g)].map((x) => [x[1], x[2]]);'
        ' const shown = (h) => [...new Set([...h.matchAll(/data-t="cell-(?:row|card)" data-t-id="([^"]*)"/g)].map((x) => x[1]))];'
        ' const TWO = () => [mk({ phase: "stopped" }), EC()];')

PINS += [
    ("lane_chips_offered",
     LANE,
     'chips(lane([ENG({ models: [MDL({ type: "llm" })] })], TWO()))',
     json.dumps([["h1:all", True, "", _en("cellsFilterAll"), 2], ["h1:caravan", False, "", _en("launcherCaravan"), 1],
                 ["h1:ollama", False, "up", "Ollama", 1]], ensure_ascii=False),
     "positive: у машины есть Ollama — чипы: все (нажат), караван, Ollama с точкой «работает»; счётчики — ячейки "
     "каждого; LM Studio не предложен: его нет ни в отчёте, ни в ячейках"),
    ("lane_chip_narrows",
     LANE + ' cf.CARD_FOLD.setLauncher("h1", "ollama");',
     '(h => [marks(h), shown(h), chips(h).filter((c) => c[1]).map((c) => c[0]), h.includes("node-eye-count")])(lane([ENG()], TWO()))',
     '[[["c22001", "launcher"]], ["c22031"], ["h1:ollama"], false]',
     "positive: выбран Ollama — ячейка каравана убрана меткой «launcher» (её кабель уберётся с ней), ячейка Ollama "
     "видна; глаз не считает убранное чипом"),
    ("lane_chip_and_eye_count_apart",
     LANE + ' cf.CARD_FOLD.setLauncher("h1", "caravan"); cf.CARD_FOLD.hideIdle.add("h1");',
     r'(h => [marks(h), (h.match(/<span class="node-eye-count">(\d+)</) || [])[1]])(lane([ENG()], TWO()))',
     '[[["c22001", "idle"], ["c22031", "launcher"]], "1"]',
     "positive: чип и глаз вместе — каждая метка называет своё правило; глаз считает только свои (1), а не все скрытые (2)"),
    ("lane_stale_choice_shows_all",
     LANE + ' cf.CARD_FOLD.setLauncher("h1", "lmstudio");',
     '(h => [marks(h), chips(h).filter((c) => c[1]).map((c) => c[0])])(lane([ENG()], TWO()))',
     '[[], ["h1:all"]]',
     "negative: выбран движок, которого у машины больше нет — видны все ячейки и нажат «все»: список не сужен до "
     "пустоты без чипа, которым его расширить"),
    ("lane_no_choice_no_chips",
     LANE + ' cf.CARD_FOLD.setLauncher("h1", "ollama");',
     '(h => [h.includes("node-cell-filter"), marks(h)])(lane([], [mk({ phase: "stopped" })]))',
     '[false, []]',
     "negative: у машины ни движка, ни ячейки в движке — чипов нет, и старый выбор ничего не прячет"),
    ("lane_cell_without_report_offers_its_engine",
     LANE,
     'chips(lane([], TWO()))',
     json.dumps([["h1:all", True, "", _en("cellsFilterAll"), 2], ["h1:caravan", False, "", _en("launcherCaravan"), 1],
                 ["h1:ollama", False, "", "Ollama", 1]], ensure_ascii=False),
     "boundary: движка в отчёте нет, а ячейка в нём есть — чип предложен (имя из реестра), без точки: работает ли "
     "движок, неизвестно, и это не рисуется как «не работает»"),
    ("lane_engine_chip_titles",
     LANE,
     '(h => [...h.matchAll(/data-t-id="h1:(ollama|lmstudio)" aria-pressed="false" title="([^"]*)"/g)].map((x) => [x[1], x[2]]))(laneRaw([ENG(), ENG({ kind: "lmstudio", label: "LM Studio", port: 1234, state: "stopped" })], TWO()))',
     json.dumps([["ollama", _en("cellsFilterOnly").replace("{launcher}", "Ollama") + "\n" + _en("cellsFilterEngineUp").replace("{engine}", "Ollama")],
                 ["lmstudio", _en("cellsFilterOnly").replace("{launcher}", "LM Studio") + "\n" + _en("cellsFilterEngineDown").replace("{engine}", "LM Studio")]],
                ensure_ascii=False),
     "подсказка чипа движка — что он покажет и работает ли движок на этой машине"),
    ("lane_engine_shelf_under_its_strip_over_the_chips",
     LANE + ' cf.CARD_FOLD.setLauncher("h1", "ollama");',
     '(h => { const at = (x) => h.indexOf(x); const cellAt = at(\'data-t="cell-row" data-t-id="c22031"\');'
     ' const shelfAt = at(\'data-t="engine-shelf" data-t-id="h1:ollama"\');'
     ' return [at(\'class="node-subtitle\') < at(\'data-t="node-engine"\'), at(\'data-t="node-engine"\') < shelfAt,'
     ' shelfAt < at(\'data-t="node-cell-filter"\'), at(\'data-t="node-cell-filter"\') < cellAt,'
     ' (h.match(/data-t="engine-shelf" data-t-id="h1:ollama"/g) || []).length,'
     ' [...h.matchAll(/data-t="engine-model" data-t-id="([^"]*)"/g)].map((x) => x[1]), h.includes("node-engine-panel"), h.includes("data-engine-menu")]; })'
     '(lane([ENG({ models: [MDL(), MDL({ name: "b" })] })], TWO()))',
     '[true, true, true, true, 1, ["h1:ollama:b"], false, false]',
     "positive: заголовок списка, полоса сервера, под ней модели без ячейки (qwen3:8b уже в ячейке c22031 — её на полке "
     "нет), потом чипы и ячейки — полка над чипами, чтобы её было видно; negative: под ячейками второй полки нет, ни "
     "панели, ни ▾ больше нет"),
    ("lane_engine_strips_and_shelves_always",
     LANE,
     '["", "caravan", "lmstudio"].map((c) => { cf.CARD_FOLD.setLauncher("h1", c); const h = lane([ENG({ models: [MDL({ name: "b" })] }), ENG({ kind: "lmstudio", label: "LM Studio", port: 1234, models: [MDL({ name: "g" })] })], TWO());'
     ' return [...h.matchAll(/data-t="(node-engine|engine-shelf|engine-model|node-cell-filter)" data-t-id="([^"]*)"/g)].map((x) => x[1] + " " + x[2]); })',
     json.dumps([["node-engine h1:ollama:11434", "engine-shelf h1:ollama", "engine-model h1:ollama:b",
                  "node-engine h1:lmstudio:1234", "engine-shelf h1:lmstudio", "engine-model h1:lmstudio:g",
                  "node-cell-filter h1:all", "node-cell-filter h1:caravan", "node-cell-filter h1:ollama", "node-cell-filter h1:lmstudio"]] * 3),
     "при любом чипе — «все», «караван», другого движка — над чипами оба движка, и под полосой каждого его модели без "
     "ячейки (выбор оператора: чтобы их было видно); у каравана полки нет — у него «＋ Add model» (раунд 10); negative: "
     "нажатый чип ни полос, ни полок не прячет и не двигает"),
    ("lane_engine_missing_line",
     LANE + ' cf.CARD_FOLD.setLauncher("h1", "ollama");',
     '(h => [(h.match(/data-t="node-engine-missing"[^>]*>([^<]*)</) || [0, "none"])[1], h.includes(\'data-t="engine-shelf" data-t-id="h1:ollama"\'), shown(h)])(lane([], TWO()))',
     json.dumps([_esc(_en("engineNotReported").replace("{engine}", "Ollama")), False, ["c22031"]], ensure_ascii=False),
     "boundary: машина движок не сообщает, а ячейка в нём есть — чип нажат, над ячейкой строка «не сообщает» (её "
     "ячейки не запустятся), полки нет — спросить не у кого"),
    ("lane_output_anchors_at_chips",
     LANE + ' cf.CARD_FOLD.setLauncher("h1", "ollama");',
     '(h => { const chipsRow = (h.match(/<div class="node-cell-filter"[^>]*>(.*?)<button/) || [0, ""])[1]; return [(h.match(/data-topology-engine-input="1"/g) || []).length, [...chipsRow.matchAll(/data-output-id="([^"]*)" title="([^"]*)"/g)].map((x) => [x[1], x[2]])]; })(lane([ENG({ models: [MDL({ outputId: "eng:1", exposed: true }), MDL({ name: "b", outputId: "eng:2", exposed: false })] })], TWO()))',
     '[1, [["eng:1", "qwen3:8b · Ollama"]]]',
     "positive: кабель выхода модели садится у края строки чипов (якорь назван моделью и движком); якорь один — строка "
     "полки, что называет выход, своего не рисует; у невыведенной модели якоря нет"),
    ("lane_caravan_without_engines",
     LANE,
     '(h => [h.includes(\'data-t="node-caravan" data-t-id="h1:caravan"\'), h.indexOf(\'data-t="node-caravan"\') < h.indexOf(\'data-t="cell-row"\'),'
     ' h.includes("node-cell-filter"), h.includes(\'data-t="node-engine"\')])(lane([], [mk()]))',
     '[true, true, false, false]',
     "машина без движков и без ячеек в них — полоса каравана и «＋ Add model» всё равно над списком: модели каравана "
     "запускает любая машина; negative: чипов и полос движков нет — выбирать не из чего"),
    ("lane_build_on_the_caravan_strip",
     LANE + ' st.setState({ ...st.state, llamaCpp: { version: "version: 9947 (abc1234)" } });'
     ' st.setTopology({ ...st.topology, nodes: [{ ...node, llamaBinaryVersion: "version: 9947 (abc1234)", engines: [], servers: [mk()] }] });',
     '(h => { const head = h.slice(0, h.indexOf(\'data-t="node-caravan"\')); return [head.includes("llama-ver-chip"),'
     ' head.includes("node-power-ctl"), (h.match(/llama-ver-chip/g) || []).length, h.indexOf("llama-ver-chip") > h.indexOf(\'data-t="node-caravan"\')]; })(norm(m.nodesLaneHtml()))',
     '[false, true, 1, true]',
     "сборка llama.cpp — одна, в полосе каравана, а не в шапке машины; negative: в шапке остались кнопки питания"),
    ("lane_cells_divider",
     LANE,
     '[(h => [(h.match(/<div class="node-cells-divider" role="separator"><span>([^<]*)</) || [0, "none"])[1],'
     ' h.indexOf("node-cells-divider") > h.lastIndexOf("node-launcher-group"), h.indexOf("node-cells-divider") < h.indexOf("node-cell-filter"),'
     ' h.indexOf("node-cells-divider") < h.indexOf(\'data-t="cell-row"\'), (h.match(/node-cells-divider/g) || []).length])(lane([ENG({ models: [MDL()] })], TWO())),'
     ' (h => [h.includes("node-cells-divider"), h.indexOf("node-cells-divider") < h.indexOf(\'data-t="cell-row"\'), h.includes("node-cell-filter")])(lane([], [mk()]))]',
     json.dumps([[_en("cellsDividerLabel"), True, True, True, 1], [True, True, False]], ensure_ascii=False),
     "просьба оператора (2026-09-27): между верхними блоками (караван, движки, их полки) и созданными ячейками — "
     "разделитель «Ячейки», один на машину, над чипами и строками ячеек; boundary: у машины без движков чипов нет, "
     "разделитель всё равно над ячейками"),
    ("lane_no_reserve_stub",
     LANE,
     '[(h => [h.includes(\'data-t="board-cell-add"\'), h.includes("ghost-server"), h.includes("data-node-reserve"),'
     ' (h.match(/data-t="node-caravan-add"/g) || []).length])(lane([ENG({ models: [MDL()] })], TWO())),'
     ' (h => [h.includes("ghost-server"), (h.match(/data-t="node-caravan-add"/g) || []).length])(lane([], []))]',
     '[[false, false, false, 0], [false, 0]]',
     "решение оператора (2026-09-27): заглушки «Reserve cell» под ячейками больше нет; «＋ Add model» тоже нет (issue #11) — "
     "остановленная конфигурация со Start запускает модель снова; boundary: и у машины без ячеек нет ни заглушки, ни кнопки"),
    ("lane_driver_warning_heads_compute",
     LANE,
     '(h => { const col = (h.match(/<div class="node-gpus">(.*)$/) || [0, ""])[1];'
     ' return [col.indexOf(\'data-t="node-driver-warning"\') > col.indexOf(\'class="node-subtitle"\'),'
     ' col.indexOf(\'data-t="node-driver-warning"\') < col.indexOf("node-cpu-row"), h.includes(\'data-t="node-driver-warning"\')]; })'
     '(norm((() => { st.setTopology({ ...st.topology, nodes: [{ ...node, servers: [mk()], driverWarnings: [{ kind: "rebootForDriver", installed: "2.0", loaded: "1.0" }] }] }); return m.nodesLaneHtml(); })()))',
     '[true, true, true]',
     "предупреждение — в голове колонки Compute: под её заголовком, над строкой процессора и картами, где карту "
     "хватятся"),
    ('lane_cpu_line_skips_engine_cells',
     LANE,
     '(h => (h.match(/<div class="node-gpu-row node-cpu-row">.*?<span class="node-gpu-ports"[^>]*>⟦active⟧ ([^<]*)</) || [0, "none"])[1])(lane([ENG()], [mk({ phase: "running" }), EC({ phase: "running" })]))',
     '"a"',
     'negative: строка CPU машины не зовёт работающую ячейку движка «ячейкой на CPU» — её процесс модели не держит; ячейка каравана без карт '
     'там, как прежде, — по имени (a), не портом'),
    # Issue #82 (2026-11-14): the RAM's bar stood under "CPU 0.9%" on the main board and read as the processor's load.
    ('machine_compute_cpu_row_is_the_classs',
     f"st.setTopology({{ ...st.topology, nodes: [{GLANCE}] }}); globalThis.__mc = (await import(pathToFileURL(process.env.JS_ROOT + \"/machine-cpu.js\").href)).MachineCpu;",
     f'(n => {{ const h = norm(m.nodeComputeHtml(n)); const row = norm(globalThis.__mc.of(n).rowHtml(["c22001"]));'
     ' const head = (h.match(/<div class="node-gpu-row node-cpu-row">\\s*<div class="node-gpu-head">(.*?)<\\/div>/) || [0, ""])[1];'
     ' return [h.includes(row), (h.match(/node-cpu-row/g) || []).length, head.includes("node-ram-bar"),'
     ' (h.match(/<div class="node-ram-line"[^>]*> <span class="node-ram-word">RAM<\\/span> <div class="node-ram-bar"[^>]*><span style="width:19%"><\\/span><\\/div> <span class="node-ram-figures" data-live-cpuram>3\\/16 GB<\\/span>/) || []).length]; })'
     f'({GLANCE})',
     '[true,1,false,1]',
     "issue #82: строку процессора панели Compute рисует один класс (machine-cpu.js) — та же, что его rowHtml, ровно одна; полоса RAM — в своей строке "
     "со словом RAM и цифрами (3 из 16 GB → 19%); negative: в голове строки, где «CPU» и его загрузка, полосы нет"),
]

# 2026-10-19 (the owner): the comment on a model — one for all its quants, written on /models — stands in the cell's comments.
PINS += [
    ("card_model_note_block",
     'st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [], cellModelNotes: { "c22001": "A <i>MoE</i> of 176B" } }); const h = m.nodeServerCardHtml(node, mk({ phase: "stopped" }));',
     'norm(h).match(/<div class="node-server-note model"[^>]*>.*?<\\/div>/)?.[0] ?? null',
     json.dumps('<div class="node-server-note model" data-t="cell-model-note" data-t-id="c22001" title="' + _esc(_en("cellModelNoteTip"))
                + '&#10;&#10;A &lt;i&gt;MoE&lt;/i&gt; of 176B">⟦book⟧ A &lt;i&gt;MoE&lt;/i&gt; of 176B</div>', ensure_ascii=False),
     "positive: the comment on the cell's model (topology.cellModelNotes by the cell's key) is a ⟦book⟧ line on the card, escaped in the text and in the tooltip, "
     "which says what it is and where it is written before the words"),
    ("card_model_note_follows_the_cells_own_note",
     'st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [], cellNotes: { "c22001": "mine" }, cellModelNotes: { "c22001": "the model\'s" } });'
     ' const n = norm(m.nodeServerCardHtml(node, mk({ phase: "stopped" })));',
     '[n.includes("⟦note⟧ mine"), n.indexOf("⟦book⟧ the model") > n.indexOf("⟦note⟧ mine"), (n.match(/class="node-server-note/g) || []).length]',
     "[true,true,2]",
     "a cell with a note of its own and a commented model shows both, the cell's own first: neither hides the other"),
    ("card_model_note_same_words_said_once",
     'st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [], cellNotes: { "c22001": "same words" }, cellModelNotes: { "c22001": "same words" } });'
     ' const n = norm(m.nodeServerCardHtml(node, mk({ phase: "stopped" })));',
     '[(n.match(/class="node-server-note/g) || []).length, n.includes("⟦note⟧ same words"), n.includes("⟦book⟧")]',
     "[1,true,false]",
     "boundary: the same words on the cell and on its model are said once, as the cell's own (a note that was copied into the cell before the model had a comment)"),
    ("card_model_note_absent_negative",
     'st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [], cellModelNotes: { "c22002": "another cell\'s model" } });'
     ' const h = m.nodeServerCardHtml(node, mk({ phase: "stopped" }));',
     'norm(h).includes("node-server-note")',
     "false",
     "negative: a comment on the model of another cell (c22002) is not on the card of c22001, and a card with none has no line"),
    ("server_detail_reads_the_model_comment_whole",
     _DETAIL + ' const at = (notes) => { board([mk({ phase: "stopped" })], { cellModelNotes: notes, cellNotes: { c22001: "of <mine>" } }); return ServerDetail.rows("c22001"); };'
     ' const whole = at({ c22001: "Whole <b>text</b>, all of it." }), bare = at({});',
     '[whole.map(({ id }) => id), whole[2].html.replace(/^<span data-t="cell-model-note-full" title="[^"]*">|<\\/span>$/g, ""), /<textarea class="nsd-note-input"[^>]*>\\n([^<]*)</.exec(whole[1].html)[1],'
     ' whole[1].html.includes("data-cell-note-save"), bare.map(({ id }) => id)]',
     json.dumps([["state", "note", "model"], "Whole &lt;b&gt;text&lt;/b&gt;, all of it.", "of &lt;mine&gt;", True, ["state", "note"]]),
     "positive: the details of a build read the model's comment whole (not two lines), escaped, after the build's own note, which is still there to write in; "
     "negative: a build whose model has no comment has no such row"),
    ("server_detail_names_no_firewall_and_no_address",
     _DETAIL,
     '[["running", { state: "restricted", allowedFrom: ["10.0.0.20"] }], ["running", { state: "all", allowedFrom: ["Anywhere"] }], ["running", undefined], ["stopped", undefined]].map(([phase, firewall]) => {'
     ' board([mk({ phase, firewall })]); const h = ServerDetail.rows("c22001").map(({ html }) => html).join(""); return [h.includes("node-fw-badge"), /10\\.0\\.0\\.5/.test(h), /22001/.test(h), h.includes("<a ")]; })',
     json.dumps([[False] * 4] * 4),
     "negative (2026-11-08, шаг 7): ячейка слушает петлю своей машины — в подробностях сборки нет ни значка брандмауэра, ни её адреса, ни порта, ни ссылки: порт у неё "
     "только на прогон, а запросы приходят к ней через модель машины"),
    ("server_detail_says_the_state_in_words",
     _DETAIL + ' const at = (extra, settle) => { board([mk(extra)]); return norm(ServerDetail.rows("c22001", settle)[0].html).replace(/<[^>]*>/g, " ").replace(/\\s+/g, " ").trim(); };',
     '[at({ phase: "stopped" }), at({ phase: "running", gpuIndexes: [0], gpuMem: { 0: 10240 }, service: "caravan-c22001", pid: 41 }), at({ phase: "running" }), at({ phase: "stopped" }, { motion: "start" }),'
     ' at({ phase: "stopped" }, { deleting: true })]',
     json.dumps([_en("pathPhaseStopped"), _en("pathPhaseRunning") + " GPU0 10.0/24G caravan-c22001 · PID 41", _en("pathPhaseRunning") + " CPU", _en("pathPhaseStarting"), _en("cwStateDeleting")]),
     "«Состояние» в подробностях сборки — словами: стоит; работает, сколько держит на карте из её объёма, служба и номер процесса; без карты — CPU; запускают и "
     "удаляют — так и сказано, хотя доска ещё говорит «стоит»"),
    ("server_detail_says_why_it_fell",
     _DETAIL + ' const html = (extra, settle) => { board([mk(extra)]); return ServerDetail.rows("c22001", settle)[0].html; };'
     ' const says = (...one) => norm(html(...one)).replace(/<[^>]*>/g, " ").replace(/\\s+/g, " ").trim(); const tail = "E load: quantized V cache requires flash_attn";'
     ' const fell = { phase: "error", lastError: "CUDA error: out of memory <24G>", crash: { count: 1, tail: "L1" } };'
     ' const refused = { error: "the on-demand group g1 has no place for c1 now", key: "onDemandStartAfterFall", params: { cell: "c1", group: "g1" } };',
     '[says(fell), /<code dir="ltr">([^<]*)<\\/code>/.exec(html(fell))?.[1] ?? null, says({ ...fell, crash: { count: 1, refused } }), says({ ...fell, crash: { count: 1, refused: { error: "package <rejected>" } } }),'
     ' says({ ...fell, crash: { count: 1, tail } }), [says({ phase: "error" }), html({ phase: "error" }).includes("<code")],'
     ' [[{ ...fell, phase: "stopped" }], [{ ...fell, phase: "running" }], [fell, { motion: "start" }], [fell, { deleting: true }]].map((one) => says(...one))]',
     json.dumps([
         " ".join([_en("pathPhaseError"), _en("llamaErrOOM"), "CUDA error: out of memory &lt;24G&gt;"]), "CUDA error: out of memory &lt;24G&gt;",
         " ".join([_en("pathPhaseError"), _en("llamaErrOOM"), _en("onDemandStartAfterFall").replace("{cell}", "c1").replace("{group}", "g1"), "CUDA error: out of memory &lt;24G&gt;"]),
         " ".join([_en("pathPhaseError"), _en("llamaErrOOM"), "package &lt;rejected&gt;", "CUDA error: out of memory &lt;24G&gt;"]),
         " ".join([_en("pathPhaseError"), _en("llamaErrKvCache"), "CUDA error: out of memory &lt;24G&gt;"]), [" ".join([_en("pathPhaseError"), _en("llamaErrUnknown")]), False],
         [_en("pathPhaseStopped"), _en("pathPhaseRunning") + " CPU", _en("pathPhaseStarting"), _en("cwStateDeleting")]]),
     "упавшая сборка говорит в «Состоянии», отчего она упала: причину словами читателя (их даёт CellError, и строку лога, которая называет её точнее, он читает тоже), и слова самой машины "
     "без разметки. Группа не дала машине поднять модель — сказано и это; отказ без ключа — словами контроллера. Причины в логе нет — так и сказано. "
     "negative: стоит, работает, запускают, удаляют — о прошлом падении ни слова"),
    # Issue #772 (Н050): why the start after a fall made no process stood in the place of what the assembly died of, and the cause was nowhere on the page.
    ("a_start_that_failed_after_a_fall_is_said_beside_its_cause",
     _DETAIL + ' const died = "illegal instruction", why = "no such file <m>", crash = { count: 1, at: "T1", reason: died, tail: "L1", startFailed: why };'
     ' const row = mk({ phase: "error", lastError: `${died} — its last start failed: ${why}`, crash }), words = (html) => norm(html).replace(/<[^>]*>/g, " ").replace(/\\s+/g, " ").trim(); board([row]);'
     ' const lone = (one) => (/<span class="mbadge mbadge-crashed" title="([^"]*)"/.exec(m.nodeServerCardHtml(node, mk({ phase: "error", lastError: died, crash: { ...crash, ...one } }))) || [])[1]?.split("\\n\\n").slice(1);'
     ' const { CellError } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-error.js").href), refused = { error: "no place for it" };',
     '[words(ServerDetail.rows("c22001")[0].html), lone({}), lone({ startFailed: undefined }), lone({ refused }), norm(drawDetails(node, row)).split('
     + json.dumps(_en("cellStartFailed").replace("{error}", "no such file &lt;m&gt;")) + ').length - 1,'
     ' CellError.fell(row).friendly, CellError.fell({ ...row, crash: { ...crash, reason: "" } }).friendly]',
     json.dumps([
         " ".join([_en("pathPhaseError"), _en("llamaErrGeneric"), _en("cellStartFailed").replace("{error}", "no such file &lt;m&gt;"), "illegal instruction"]),
         [_en("cellStartFailed").replace("{error}", "no such file &lt;m&gt;"), "L1"], ["L1"], ["no place for it", "L1"], 2, _en("llamaErrGeneric"), _en("llamaErrNotFound")]),
     "issue #772: сборка упала, а следующий её пуск не создал процесса. Причина падения названа по ней самой, причина неудачного пуска стоит рядом: в «Состоянии», в подсказке чипа падений и в журнале. "
     "negative: следующий пуск удался — о нём ни слова; группа отказала — сказан отказ группы; причины падения машина не назвала — разбирается то, что она сказала"),
    # Issue #772 (Н390): every place that says the cause names the template the machine does not have, its path escaped.
    ("a_template_the_machine_lacks_is_named_wherever_the_cause_is_said",
     _DETAIL + ' const T = "/t/<a>.jinja", died = `error: failed to open file \'${T}\'`, slotConfig = { RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", CHAT_TEMPLATE_FILE: T };'
     ' const fell = mk({ phase: "error", lastError: died, crash: { count: 1, at: "T1", reason: died, tail: "" }, slotConfig });'
     ' const again = mk({ phase: "warming", slotConfig, status: { phase: "warming", lastError: { detail: died, tail: "" } } });'
     ' const says = (row, html) => norm(html).split(' + json.dumps(esc(en("llamaErrTemplate", path="/t/<a>.jinja"))) + ').length - 1;',
     '[fell, again].map((row) => { board([row]); return [m.nodeServerCardHtml(node, row), drawDetails(node, row), ServerDetail.rows("c22001")[0].html].map((html) => says(row, html)); })',
     "[[1, 2, 1], [1, 1, 0]]",
     "issue #772: файла шаблона чата нет на машине. Причину с путём называют карточка, шаг «Питание», журнал и «Состояние» упавшей сборки, а у сборки, которую машина поднимает снова, — карточка и журнал"),
    # Issue #764: the board draws a card anew when its fingerprint moves. A word of a failure the fingerprint does not know stays the last one's on the page.
    ("a_failure_and_its_fingerprint_move_together",
     _DETAIL + ' const { CellError } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-error.js").href);'
     ' const says = (row) => { board([row]); return drawPair(node, row) + m.nodeServerCardHtml(node, row, { fold: true }) + ServerDetail.rows("c22001").map((one) => one.html).join(""); };'
     ' const both = (was, now) => { const a = mk({ model: "", ...was }), b = mk({ model: "", ...was, ...now }); return [says(a) !== says(b), CellError.fingerprint(a) !== CellError.fingerprint(b)]; };'
     ' const crash = { count: 1, at: "T1", reason: "r1", tail: "l1", kind: "gpu-oom" }, fell = { phase: "error", lastError: "out of memory", crash }, fallen = (over) => both(fell, { crash: { ...crash, ...over } });'
     ' const raised = { phase: "warming", crash: { ...crash, retryTry: 2 }, status: { phase: "warming", lastError: { detail: "d1", tail: "t1" } } }, before = (over) => both(raised, { status: { phase: "warming", lastError: { ...raised.status.lastError, ...over } } });'
     ' globalThis.__both = { why: both(fell, { lastError: "died of SIGSEGV" }), count: fallen({ count: 2 }), at: fallen({ at: "T2" }), reason: fallen({ reason: "r2" }), tail: fallen({ tail: "l2" }), refused: fallen({ refused: { error: "no place" } }), startFailed: fallen({ startFailed: "no memory" }),'
     ' template: both({ ...fell, lastError: "failed to open /t/a.jinja", crash: null, slotConfig: { CHAT_TEMPLATE_FILE: "/t/a.jinja" } }, { slotConfig: { CHAT_TEMPLATE_FILE: "/t/b.jinja" } }),'
     ' retry: fallen({ retryTry: 2 }), attempt: both(raised, { crash: { ...crash, retryTry: 3 } }), detail: before({ detail: "out of memory" }), lines: before({ tail: "t2" }), broken: both({ phase: "broken", status: { phase: "broken", error: "e1" } }, { status: { phase: "broken", error: "e2" } }),'
     ' runs: both({ phase: "running", crash }, { crash: null }), kind: fallen({ kind: "gpu-hang" }), gaveUp: fallen({ gaveUp: true }), inRow: fallen({ failedInRow: 4 }), note: both({ ...raised, phase: "starting" }, { status: { ...raised.status, progressNote: "loading 7 of 9" } }), same: fallen({}) };',
     '__both',
     json.dumps({**{name: [True, True] for name in ("why", "count", "at", "reason", "tail", "refused", "startFailed", "template", "retry", "attempt", "detail", "lines", "broken", "runs")},
                 **{name: [False, False] for name in ("kind", "gaveUp", "inRow")}, "note": [True, False], "same": [False, False]}),
     "issue #764: каждое слово о сбое, которое видно в карточке, в строке, на шаге «Питание», в журнале и в «Подробностях сборки», двигает отпечаток доски: причина, её время, счёт, строки лога, отказ "
     "поднимать дальше, номер следующей попытки, чем кончилась прежняя, слова сломанной сборки, удачный запуск. negative: чего страница не говорит, отпечаток не двигает. Ход запуска меняется "
     "с каждым опросом: его страница пишет на месте, и в отпечатке его нет"),
]


# 2026-11-08 (Papyrus caravan-scout-port-lease, steps 2–3): a cell is known by its own name, cellId, and holds a port only while it runs.
# The board names it by its model (CellName) or its id, keys and addresses it by the id (data-cell-id), and draws no port for it.
PINS += [
    ("cell_names_no_port_in_any_phase",
     "",
     "(() => { const PH = [\"reserved\", \"stopped\", \"error\", \"starting\", \"downloading\", \"warming\", \"running\", \"broken\"]; const bad = [];"
     " for (const phase of PH) for (const fold of [false, true]) { const s = { ...mk({ phase }), port: 22011 };"
     " const h = m.nodeServerCardHtml(node, s, { fold }); const text = h.replace(/<[^>]*>/g, \" \");"
     " if (/:\\d{4,5}\\b/.test(text)) bad.push([phase, fold, \"port in the words\", text.match(/:\\d{4,5}\\b/)[0]]);"
     " if (/data-llama-port|data-node-cell-port|data-cell-port-reassign|data-cell-hidden-port|lc-port|fr-port/.test(h)) bad.push([phase, fold, \"a port's mark\"]);"
     " for (const tag of h.match(/<[a-z]+\\b[^>]*>/g) || []) if ((tag.match(/ data-cell-id=/g) || []).length > 1) bad.push([phase, fold, \"two ids\", tag.slice(0, 60)]);"
     " const ids = [...h.matchAll(/ data-cell-id=\"([^\"]*)\"/g)].map((x) => x[1]); if (!ids.length || ids.some((id) => id !== \"c22001\")) bad.push([phase, fold, \"ids\", [...new Set(ids)]]); }"
     " return bad; })()",
     "[]",
     "negative: ни в одном состоянии — стоящая, зарезервированная, упавшая, стартующая, качающая, греющаяся, работающая, сломанная, карточкой и "
     "строкой с окном — ячейка не называет порта: ни «:22011» в словах (даже если ряд контроллера его несёт), ни метки порта (data-llama-port, "
     "data-node-cell-port, кнопки смены порта, lc-port, fr-port); positive: её адрес везде один — data-cell-id её имени, и ни один элемент не "
     "несёт его дважды"),
    ("cell_name_by_what_it_runs",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\", tokenContext: true }, { id: \"ollama\", engineCell: true, labelKey: \"runnerOllama\" }, { id: \"vllm\" }, { id: \"whisper\" }, { id: \"moonshine\" }, { id: \"custom\" }],"
     " artifacts: [{ path: \"Qwen3-8B/Qwen/AWQ\", name: \"Qwen3-8B\", format: \"AWQ\" }] });",
     "[{ model: \"Qwen3.6-35B-A3B-UD-Q4_K_M.gguf\", slotConfig: { RUNNER: \"llama-server\" } },"
     " { model: \"\", slotConfig: { RUNNER: \"ollama\", ENGINE_MODEL: \"google/gemma-4-e4b\" } },"
     " { model: \"\", slotConfig: { RUNNER: \"vllm\", VLLM_MODEL: \"/models/Qwen3-8B/Qwen/AWQ/\" } },"
     " { model: \"\", slotConfig: { RUNNER: \"vllm\", VLLM_MODEL: \"/m/Other/author/FP8\" } },"
     " { model: \"\", slotConfig: { RUNNER: \"whisper\", WHISPER_MODEL: \"medium\" } },"
     " { model: \"\", slotConfig: { RUNNER: \"moonshine\", MOONSHINE_MODEL: \"ES\" } },"
     " { model: \"\", slotConfig: { CELL_KIND: \"command\", COMMAND: \"exec python srv.py --port $PORT\" } },"
     " { model: \"\", slotConfig: {} }]"
     ".map((x, i) => { const n = new CellName({ cellId: \"c\" + i, port: 22011, ...x }); return [n.shown, n.title]; })",
     json.dumps([["Qwen3.6-35B-A3B", "Qwen3.6-35B-A3B"], ["google/gemma-4-e4b", "google/gemma-4-e4b"], ["Qwen3-8B", "Qwen3-8B"],
                 ["Other", "Other"], ["medium", "medium"], ["es", "es"], ["python srv.py --port $PORT", "python srv.py --port $PORT"], ["", "c7"]]),
     "positive: одно правило имени ячейки (CellName) для её блоков, строки, окна, вопросов старта и строк GPU/CPU машины: модель движка дословно, "
     "имя модели, контрольная точка vLLM по строке библиотеки или по папке <Model>/<author>/<FORMAT>, размер whisper, язык moonshine, команда без exec; "
     "issue #217: UD-вариант (…-UD-Q4_K_M) назван квантом UD-Q4_K_M в чипе 🎛, а имя модели обрезано до основы — префикс не теряется и не висит в имени; "
     "boundary: ячейка без модели имени не имеет (\"\"), и там, где её надо назвать, её называет её id — не порт, который несёт её ряд"),
    ("cell_name_of_a_mark",
     "st.setState({ ...st.state, runners: [{ id: \"llama-server\" }], artifacts: [] }); st.setTopology({ ...st.topology, nodes: [{ id: \"h1\", name: \"Box\", servers: [{ cellId: \"c1\", model: \"Tern-9B-Q4_K_M.gguf\", slotConfig: { RUNNER: \"llama-server\" } }] },"
     " { id: \"h2\", servers: [{ cellId: \"c2\", model: \"Finch-4B-Q8_0.gguf\", slotConfig: { RUNNER: \"llama-server\" } }, { cellId: \"c3\", slotConfig: {} }] }] });",
     "[\"h1:c1\", \"h2:c2\", \"h2:c3\", \"?:c1\", \"h2:c9\", \"legacy\"].map((mark) => CellName.ofMark(mark, (cellId) => (cellId === \"c2\" ? \"acme/Finch-4B · Q8_0\" : \"\")))",
     json.dumps(["Tern-9B (Box)", "acme/Finch-4B · Q8_0", "c3 (h2)", "Tern-9B (Box)", "h2:c9", "legacy"], ensure_ascii=False),
     "positive: сборка по метке контроллера «машина:номер» названа именем (#772): своя — как её зовёт страница, чужой машины — по модели и имени машины, без "
     "модели — своим номером; negative: метка, которой нет ни на одной машине, стоит как пришла"),
    ("server_detail_by_its_cell_alone",
     _DETAIL + ' st.setTopology({ ...st.topology, nodes: [{ ...node, servers: [mk({ phase: "stopped" })] }, { ...node, id: "h2", name: "Other", servers: [{ ...mk({ phase: "running" }), cellId: "c22002", port: 22001 }] }] });'
     ' const at = (...args) => { const found = ServerDetail.find(...args); return found ? [found.id, found.node.id] : null; };',
     '[at("c22002"), at("c22001"), at("c9999"), at("h1", 22001), at(""), at(), ServerDetail.rows("c9999").length]',
     '[["c22002","h2"],["c22001","h1"],null,null,null,null,0]',
     "positive: подробности ячейки находят её по имени на любой машине — c22002 на второй машине, где её прогон держит тот же номер порта, что "
     "был у первой; negative: имя, которого нет, ничего не открывает, и старый вызов (машина, порт) — тоже, как и пустое имя"),
]

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


# 1.3.588 — what the folded line says of work and speed, from the table (cell_speed_cases.py) the class's and the live patch's snapshots read.
from cell_speed_cases import CASES  # noqa: E402

PINS += [
    (f"fold_cell_speed_{name}",
     "",
     "(h => { const row = (h.match(/<div class=\"fold-row cell-row([^\"]*)\"/) || [])[1] || \"\";"
     " const sp = h.match(/<span class=\"fr-tps( held)?\" data-live-rowtps(?: title=\"([^\"]*)\")?>([^<]*)<\\/span>/) || [];"
     " return { busy: row.split(\" \").includes(\"busy\"), held: !!sp[1], text: sp[3] ?? null, title: sp[2] || \"\" }; })"
     f"(norm(m.nodeServerCardHtml(node, mk({{ phase: {json.dumps('running' if running else 'stopped')}, ...{json.dumps(server)} }}), {{ fold: true }})))",
     json.dumps({**want, "text": want["text"].replace("\u00a0", " "), "title": _esc(want["title"])}),
     f"the line from the builder — {name}: {why}")
    for name, server, running, want, why in CASES
]

# 1.3.668 — a stopped one-card cell names its card, as a running one does: the owner asked how to start two models on the 3090,
# and the chip said only "GPU" (whisper) or "auto" (seamless), while the start went to card 0 all along.
PINS += [
    ('card_one_card_runner_names_its_card',
     'st.setState({ config: {}, runners: [{ id: "llama-server", tokenContext: true }, { id: "whisper", oneCard: true }, { id: "seamless", oneCard: true }], artifacts: [], models: [], paths: {} });'
     ' const two = { ...node, gpus: [{ index: 0, name: "RTX 3090", memoryTotalMiB: 24576 }, { index: 1, name: "RTX 5090", memoryTotalMiB: 32607 }] };'
     ' const DEV = (h) => (norm(h).match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\\/span>/) || [])[1] ?? null;'
     ' globalThis.__oc = (runner, env) => DEV(m.nodeServerCardHtml(two, mk({ phase: "stopped",'
     ' slotConfig: { RUNNER: runner, MODEL_FILE: "x", ...(env === undefined ? {} : { ENV: env }) } })));',
     '(() => { const one = globalThis.__oc; return [one("whisper"), one("whisper", "CUDA_VISIBLE_DEVICES=1"), one("seamless"),'
     ' one("seamless", "TTS_DEVICE=cpu\\nCUDA_VISIBLE_DEVICES="), one("whisper", "CUDA_VISIBLE_DEVICES=GPU-5d1c"), one("llama-server")]; })()',
     json.dumps(["⟦gpu⟧ GPU0", "⟦gpu⟧ GPU1", "⟦gpu⟧ GPU0", "⟦cpu⟧ CPU", "⟦gpu⟧ GPU", "⟦gpu⟧ GPU"], ensure_ascii=False),
     'positive: whisper без пина — ⚡ GPU0 (старт идёт на карту 0), с пином 1 — ⚡ GPU1; seamless — ⚡ GPU0, а не ⚙ auto (он берёт CUDA, '
     'когда видит карту); negative: seamless с пином CPU — 🧮 CPU; пин, который не называет одну карту (UUID), — просто ⚡ GPU; llama-server '
     'не на одной карте (делит слои) — ⚡ GPU без номера'),
]


# #656: read the same saved ENV through the stopped cell, its placement and a form that allows both CPU and GPU.
PINS += [
    ("card_cuda_" + name,
     'st.setState({ ...st.state, runners: PACKAGE_ROWS });'
     ' const two = { ...node, gpus: [0, 1].map(index => ({ index, memoryTotalMiB: 24576, memoryUsedMiB: 0 })) };'
     ' const ENV = ' + json.dumps(env) + ';'
     ' const config = { RUNNER: "seamless", ENV };'
     ' const html = norm(m.nodeServerCardHtml(two, mk({ phase: "stopped", slotConfig: config })));'
     ' const fit = (RUNNER) => { const picks = new Map();'
     '   m.nodeServerCardHtml(two, mk({ phase: "stopped", slotConfig: { RUNNER, ENV, STRATA_VRAM_RESERVE_MIB: "4096" } }), { picks });'
     '   const facts = picks.get("c22001").fit;'
     '   return [facts.how, mh.CellFit.of(facts).place(two).cards.map(c => [c.index, c.gb])]; };'
     ' const before = globalThis.__fields;'
     ' globalThis.__fields = { "tr-RUNNER": { value: config.RUNNER }, "tr-ENV": { value: ENV } };'
     ' const mode = currentComputeMode("tr-");'
     ' const kept = globalThis.__fields["tr-ENV"].value === ENV && config.ENV === ENV;'
     ' globalThis.__fields = before;',
     r'[(html.match(/<span class="mbadge mbadge-(?:gpu|cpu|dev)"[^>]*>([^<]*)<\/span>/) || [])[1], mode, fit("strata"), fit("vllm"), kept]',
     json.dumps(["⟦cpu⟧ CPU", "cpu", ["ram", []], ["ram", []], True] if card is None else
                ["⟦gpu⟧ GPU" + card, "gpu", ["free", [[card, 20]] if card else []], ["asks", [[card, 21.6]] if card else []], True]),
     f"#656: карточка, форма и размещение Strata и vLLM при ENV {env!r}")
    for name, env, card in [
        ("absent", "X=1", "0"),
        ("zero", "CUDA_VISIBLE_DEVICES=0", "0"),
        ("one", "CUDA_VISIBLE_DEVICES= 1", "1"),
        ("space", "CUDA_VISIBLE_DEVICES= 01", "1"),
        ("last_card", "CUDA_VISIBLE_DEVICES=\nCUDA_VISIBLE_DEVICES=01", "1"),
        ("last_empty", "CUDA_VISIBLE_DEVICES=01\nCUDA_VISIBLE_DEVICES=", None),
        ("quoted", 'CUDA_VISIBLE_DEVICES=, CUDA_VISIBLE_DEVICES = "00"', "0"),
        ("quoted_empty", 'CUDA_VISIBLE_DEVICES=1, CUDA_VISIBLE_DEVICES = ""', None),
        ("invalid", "CUDA_VISIBLE_DEVICES=\nCUDA_VISIBLE_DEVICES=two", ""),
        ("comment", "CUDA_VISIBLE_DEVICES=1\n# CUDA_VISIBLE_DEVICES=", "1"),
        ("cpu", "TTS_DEVICE=cpu\nCUDA_VISIBLE_DEVICES=01", None),
    ]
]

# Issue #574: Strata's registry row is one for two kinds of start. A Flash-Next pack takes its card's free memory; a Qwen4 build takes the
# figure of its start, which the memory plan says (`vram` of POST /api/cell-ram-plan, #555) and the machine's page asks for. The page drew
# «≈31.6 GB · takes its card's free memory · fits on GPU 1» for a build whose start reserves 13 374 MiB. The plan answers a pack `vram` too
# (6144 MiB, its smallest card), so the two are told apart by the cell form's rule (Qwen4Build) and not by the answer.
_QWEN4_WHY = "Qwen4-35B-A3B Compact and its Loop file whole on its card with a window of 32768 tokens, by Strata's estimate"
_QWEN4_SETUP = (
    # A pin before this one may leave a question on its timer: let it go out before the calls are counted.
    r'await new Promise((done) => { setTimeout(done, 400).ref?.(); });'
    r' st.setState({ ...st.state, runners: [{ id: "llama-server", llamaConfig: true }, { id: "vllm", gpuOnly: true, vramPlan: { share: 0.9 } },'
    r' { id: "strata", gpuOnly: true, oneCard: true, keepsRam: true, paramCarriers: { loop: { fields: ["STRATA_LOOP"] } },'
    r' roleFields: { loop: ["STRATA_LOOP"] }, vramPlan: { takesFree: true, floorMiB: 6144, reserveField: "STRATA_VRAM_RESERVE_MIB" } }] });'
    r' ui.accountRole = "admin"; od.ON_DEMAND._ceilings = undefined; globalThis.__redraws = 0; od.ON_DEMAND.redraw = () => { globalThis.__redraws += 1; };'
    r' const strata = (cellId, file, extra) => mk({ cellId, phase: "stopped", model: file, modelSizeBytes: 20 * 2 ** 30,'
    r' slotConfig: { RUNNER: "strata", MODEL_FILE: file, ENV: "CUDA_VISIBLE_DEVICES=1", ...extra } });'
    r' globalThis.__qbox = (free1 = 32160, config = {}) => st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 64, usedGb: 8 } },'
    r' gpus: [{ index: 0, name: "RTX", memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, name: "RTX", memoryTotalMiB: 32607, memoryUsedMiB: 32607 - free1 }],'
    r' servers: [strata("c22001", "Q/Qwen4-35B-A3B-Compact.strata", config), strata("c22002", "U/k-00001-of-00002.gguf", {}),'
    r' mk({ cellId: "c22003", phase: "stopped", modelSizeBytes: 8 * 2 ** 30 }),'
    r' mk({ cellId: "c22004", phase: "stopped", modelSizeBytes: 8 * 2 ** 30, slotConfig: { RUNNER: "vllm", MODEL_FILE: "v" } })] }] });'
    r' globalThis.__plan = (mib = 13374) => ({ body }) => ({ ok: true, vram: { device: 1, reserveMiB: JSON.parse(body).cellId === "c22002" ? 6144 : mib,'
    r' who: "Strata", why: ' + json.dumps(_QWEN4_WHY) + r' }, ram: { reserveMiB: 12011, who: "Strata", why: "its PLE table stays in memory" } });'
    r' globalThis.__fetchReply = { "/api/cell-ram-plan": __plan() }; globalThis.__fetchCalls.length = 0; __qbox();'
    r' globalThis.__asked = () => globalThis.__fetchCalls.filter((c) => c.path === "/api/cell-ram-plan").map((c) => JSON.parse(c.body).cellId);'
    r' globalThis.__draw = () => m.nodesLaneHtml("h1");'
    r' globalThis.__wait = () => new Promise((done) => { setTimeout(done, 400).ref?.(); });'
    r' globalThis.__said = (f) => { const box = st.topology.nodes[0], p = mh.CellFit.of(f).place(box);'
    r' return [f.how, f.onCard, p.verdict, p.cards.map((c) => [c.index, c.gb.toFixed(1)]), mh.MachineMap.sizeOf(f), mh.MachineMap.fitWords(p)]; };'
    r' globalThis.__look = (id) => { __draw(); return __said(mh.MACHINE_PICK.cells.get(id).fit); };'
    r' globalThis.__badge = (at) => { const box = st.topology.nodes[0];'
    r' const h = norm(drawPair(box, box.servers[at], { fold: true }));'
    r' return (h.match(/data-t="cell-gpu" data-t-state="(\w+)" title="([^"]*)">([^<]*)</) || []).slice(1); };'
)
_RAM = " · " + _en("machineSizeRam")
_RESERVE_WORDS = _en("machineRamReserved").replace("{gb}", "11.7")
_SHARE = " · " + _RESERVE_WORDS
_BUILD_FITS = ["card", "card", "card", [["1", "13.1"]], _en("machineSizePlanned").replace("{gb}", "13.1") + _SHARE, _en("machineFitCard").replace("{index}", "1")]
_BUILD_UNKNOWN = ["card", "card", "unsized", [["1", "0.0"]], _en("machineSizeUnknown") + _RAM, _en("machineFitUnsized").replace("{index}", "1")]
_PACK = ["free", "free", "free", [["1", "31.4"]], _en("machineSizeFree") + _RAM, _en("machineFitCard").replace("{index}", "1")]
_IDLE = ["idle", _esc(_en("cellMemIdleTitle")), "GPU —"]

# Issue #772: a build whose engine has no rule of its own for its memory (the controller says it by `peak.checked`: an engine ID's own line is one) is weighed by what its runs
# held on the cards, as the check of its start is, not by the size of its file.
_RAN_SETUP = r"""
  globalThis.__peak = (cards, more = {}) => ({ state: "measured", checked: true, ram: { mib: 60000, at: 1700000000 }, cards: cards.map(([card, mib]) => ({ card, mib, at: 1700000000 })), warn: false, ...more });
  globalThis.__row = (id, gib, peak, more = {}) => ({ ...mk({ phase: "stopped", slotConfig: { RUNNER: "my-engine", MODEL_FILE: `${id}.gguf` }, model: `${id}.gguf`, ...more }), cellId: id, modelSizeBytes: gib * 2 ** 30, peak });
  globalThis.__ran = (...servers) => { st.setTopology({ ...st.topology, nodes: [{ ...node, online: true, cpu: { ram: { totalGb: 128, usedGb: 8 } },
    gpus: [{ index: 0, name: "RTX", memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, name: "RTX", memoryTotalMiB: 32768, memoryUsedMiB: 668 }], servers }] }); m.nodesLaneHtml("h1"); };
  globalThis.__laid = (id, move = {}) => { const f = { ...mh.MACHINE_PICK.cells.get(id).fit, ...move }, p = mh.CellFit.of(f).place(st.topology.nodes[0]);
    return [p.verdict, p.cards.map((c) => [c.index, c.gb.toFixed(1)]), mh.MachineMap.sizeOf(f)]; };
"""
_RAN_SIZE = _en("machineSizeRan").replace("{gb}", "31.2")
_FILE_SIZE = _en("machineSizeFiles").replace("{gb}", "47.2")
PINS += [
    ("own_line_laid_by_what_its_runs_held",
     _RAN_SETUP + r' __ran(__row("c1", 47.2, __peak([[1, 31949]])), __row("c2", 5, __peak([[0, 20480], [1, 10240]])), __row("c3", 20, __peak([[1, 33000]])));',
     r'(() => { const box = st.topology.nodes[0], badge = (at) => (norm(drawPair(box, box.servers[at], { fold: true })).match(/data-t="cell-gpu" data-t-state="(\w+)" title="([^"]*)">([^<]*)</) || []).slice(1);'
     r' const away = mp.CellMove.of(mh.MACHINE_PICK.cells.get("c1").fit).to("0"); return [__laid("c1"), badge(0), __laid("c2"), __laid("c3").slice(0, 2), away.how, __laid("c1", away).slice(0, 2), mh.MACHINE_PICK.cells.get("c1").modelWord]; })()',
     json.dumps([["card", [["1", "31.2"]], _RAN_SIZE], ["expected", _esc(_RAN_SIZE).replace("\u00a0", " "), "GPU ≈31.2G"], ["cards", [["0", "20.0"], ["1", "10.0"]], _en("machineSizeRan").replace("{gb}", "30.0")],
                 ["none", []], "card", ["none", []], "c1.gguf"], ensure_ascii=False),
     "defect-history (#772): сборка со своей строкой запуска, файл 47,2 ГиБ, прошлые запуски держали на карте 1 31,2 ГиБ, свободно 31,3: лежит на карте 1 своим замером, и размер, и значок говорят о замере, а не о файле; "
     "держала две карты — лежит на обеих; файл 20 ГиБ, а держала 32,2 — «сейчас не влезет»; перенос на карту 0 несёт тот же замер, и 24 ГиБ его не вмещают"),
    ("own_line_with_no_figure_of_its_runs",
     _RAN_SETUP + r' __ran(...[["c1", __peak([[1, 31949]], { state: "stale" })], ["c2", __peak([[1, 31949]], { checked: false })], ["c3", { state: "unmeasured", checked: true, ram: null, cards: null, warn: false }],'
     r' ["c4", __peak([])], ["c5", __peak([[1, 0]])], ["c6", undefined]].map(([id, peak]) => __row(id, 47.2, peak)));',
     r'["c1", "c2", "c3", "c4", "c5", "c6"].map((id) => __laid(id))',
     json.dumps([["none", [], _FILE_SIZE]] * 6, ensure_ascii=False),
     "negative (#772): замер от прежних настроек, у движка своё правило памяти, замера нет, запуск не держал карт или держал ноль, контроллер о замере молчит — размер по файлу, как раньше"),
    ("own_line_at_work_weighs_what_it_holds",
     _RAN_SETUP + r' __ran({ ...__row("c1", 47.2, __peak([[1, 31949]]), { phase: "running", pid: 7 }), port: 22001, gpuIndexes: [1], gpuMem: { 1: 20480 } });',
     r'__laid("c1").slice(1)',
     json.dumps([[["0", "20.0"]], _en("machineSizePlanned").replace("{gb}", "20.0")], ensure_ascii=False),
     "negative (#772): работающая сборка весит столько, сколько держит сейчас, а не свой пик"),
]

PINS += [
    ("reserve_follows_saved_values",
     _QWEN4_SETUP,
     r'await (async () => { const server = st.topology.nodes[0].servers[0]; server.engineId = "e5";'
     r' for (const n of ["1", "1", "2"]) { server.slotValues = { a1: n }; __draw(); await __wait(); }'
     r' return __fetchCalls.filter(c => c.path === "/api/cell-ram-plan").map(c => { const b = JSON.parse(c.body); return [b.cellId,b.engineId,b.values]; }); })()',
     '[["c22001","e5",{"a1":"1"}],["c22001","e5",{"a1":"2"}]]',
     "#772: the reserve includes the saved engine ID and values, and a change of values alone invalidates it"),
    ("qwen4_laid_by_the_figure_of_its_start",
     _QWEN4_SETUP,
     r'await (async () => { __draw(); await __wait(); const out = [__look("c22001"), __badge(0), __look("c22002"), __badge(1)[2],'
     r' mh.MACHINE_PICK.cells.get("c22003").fit.how, mh.MACHINE_PICK.cells.get("c22004").fit.how];'
     r' __draw(); await __wait(); return [...out, __asked(), globalThis.__redraws]; })()',
     json.dumps([_BUILD_FITS, ["expected", _esc("Strata: " + _QWEN4_WHY), "GPU ≈13.1G"], _PACK, "GPU ≈31.4G", "spread", "asks", ["c22001"], 1],
                ensure_ascii=False),
     "defect-history (#574): сборка Qwen4 лежит по цифре своего старта — 13 374 МиБ на карте 1, слова контроллера в подсказке значка; "
     "пак Flash-Next, хотя план отвечает и ему vram 6144, — по свободной памяти карты, как раньше; спрошена только сборка Qwen4, один раз: "
     "ни пак, ни llama.cpp, ни vLLM не спрашивают, повторная отрисовка не спрашивает"),
    ("qwen4_card_with_less_than_its_figure_says_no_fits",
     _QWEN4_SETUP + r' __qbox(10000);',
     r'await (async () => { __draw(); await __wait(); return [__look("c22001").slice(2), __look("c22002")[2]]; })()',
     json.dumps([["none", [], _en("machineSizePlanned").replace("{gb}", "13.1") + _SHARE, _en("machineFitNone")], "free"], ensure_ascii=False),
     "negative (#574): на карте свободно 10 000 МиБ, меньше цифры сборки, — «won't fit now», а не «fits» (порог пака 6144 тут проходит: "
     "пак на той же карте по-прежнему «free»)"),
    ("qwen4_unknown_until_the_answer_comes",
     _QWEN4_SETUP,
     r'[__look("c22001"), __badge(0)]',
     json.dumps([_BUILD_UNKNOWN, _IDLE], ensure_ascii=False),
     "negative (#574): пока ответа нет, сборка Qwen4 — «size not known · goes to GPU 1», значок «GPU —»: ни «fits», ни цифры свободной "
     "памяти, ни размера файла сборки"),
    ("qwen4_viewer_asks_nothing",
     _QWEN4_SETUP + r' ui.accountRole = "viewer";',
     r'await (async () => { __draw(); await __wait(); return [__look("c22001"), __badge(0), __look("c22002")[2], __asked()]; })()',
     json.dumps([_BUILD_UNKNOWN, _IDLE, "free", []], ensure_ascii=False),
     "negative (#574): учётке viewer вопрос не положен — запросов нет, у сборки Qwen4 «неизвестно», пак лежит по-прежнему"),
    ("qwen4_refusal_403_is_not_asked_by_every_drawing",
     _QWEN4_SETUP + r' globalThis.__fetchReply["/api/cell-ram-plan"] = { __status: 403, error: "forbidden" };',
     r'await (async () => { __draw(); await __wait(); __draw(); await __wait(); __draw(); await __wait();'
     r' return [__look("c22001"), __asked(), globalThis.__redraws]; })()',
     json.dumps([_BUILD_UNKNOWN, ["c22001"], 0], ensure_ascii=False),
     "negative (#574): отказ 403 — один запрос на три отрисовки, и «неизвестно»"),
    ("qwen4_lost_question_is_asked_by_the_next_drawing",
     _QWEN4_SETUP + r' let lost = true; globalThis.__fetchReply["/api/cell-ram-plan"] = (r) => { if (lost) { lost = false; throw new TypeError("network"); } return __plan()(r); };',
     r'await (async () => { __draw(); await __wait(); await __wait(); const first = [__asked().length, globalThis.__redraws];'
     r' __draw(); await __wait(); return [first, __asked().length, globalThis.__redraws, __look("c22001")[5]]; })()',
     json.dumps([[1, 0], 2, 1, _en("machineFitCard").replace("{index}", "1")], ensure_ascii=False),
     "(#574) сбой сети: сам по себе сбой страницу не перерисовывает и не зацикливает запросы; следующая отрисовка спрашивает снова, "
     "и ответ ложится"),
    ("qwen4_new_settings_forget_the_old_figure",
     _QWEN4_SETUP,
     r'await (async () => { __draw(); await __wait(); __qbox(32160, { STRATA_CONTEXT: "65536" }); globalThis.__fetchReply["/api/cell-ram-plan"] = __plan(15000);'
     r' const between = __look("c22001")[2]; await __wait(); return [between, __look("c22001")[3], __asked().length]; })()',
     json.dumps(["unsized", [["1", "14.6"]], 2], ensure_ascii=False),
     "negative (#574): после смены настроек старая цифра под новыми не стоит — «неизвестно», потом новая цифра; на новые настройки один вопрос"),
    ("qwen4_answer_with_no_figure",
     _QWEN4_SETUP + r' globalThis.__fetchReply["/api/cell-ram-plan"] = { ok: true, vram: null };',
     r'await (async () => { __draw(); await __wait(); __draw(); await __wait(); return [__look("c22001"), __asked()]; })()',
     json.dumps([_BUILD_UNKNOWN, ["c22001"]], ensure_ascii=False),
     "negative (#574): план не называет карту (окно вне таблицы) — «неизвестно», и вопрос не повторяется"),
    ("qwen4_launch_being_built_is_laid_by_the_figure",
     _QWEN4_SETUP + r' globalThis.__launch = (file) => __said(LaunchFacts.of({ runner: "strata", file, fields: {}, name: "q", sizeGb: 20 }, st.topology.nodes[0]).fit);',
     r'await (async () => { const before = __launch("Q/Qwen4-35B-A3B-Compact.strata"); await __wait(); const after = __launch("Q/Qwen4-35B-A3B-Compact.strata");'
     r' const pack = __launch("U/k.gguf"); await __wait(); return [before.slice(2, 5), after.slice(0, 4), pack.slice(0, 3), __asked()]; })()',
     json.dumps([["unsized", [["0", "0.0"]], _BUILD_UNKNOWN[4]], ["card", "card", "card", [["1", "13.1"]]], ["free", "free", "free"], [""]],
                ensure_ascii=False),
     "(#574) собираемый запуск сборки Qwen4: до ответа без цифры (а не размер файла), после — 13,1 ГиБ на карте, где больше места; "
     "вопрос без cellId; пак по-прежнему «free» и не спрашивает"),
]


# Issue #578: the same answer says the RAM the build's start reserves (`ram`, 12 011 MiB of Compact), which its scout refuses a start by,
# and the page said «its share of RAM: not known before it runs». It is one fact: every line of the page that spoke of that share — the
# size, the plan's words, the Place node, the RAM lane — says the answer's figure, and «not known» only while nobody has said it.
_SHARE_SETUP = _QWEN4_SETUP + (
    r' globalThis.__ram = (id) => { __draw(); const box = st.topology.nodes[0];'
    r' const map = new mh.MachineMap(box, { cells: mh.MACHINE_PICK.cells, chosen: id });'
    r' const server = box.servers.find((one) => one.cellId === id), place = map.fit(server), lane = map.lanes().at(-1);'
    r' return [map.ramUnweighed(id), map.ramNote(server), new lps.PlaceEstimate(place, { unweighed: map.ramUnweighed(id), gb: (v) => mh.MachineMap.gb(v) }).words(),'
    r' lane.foot, lane.blocks.filter((b) => b.ghostOf === id).map((b) => b.value.toFixed(1)), mh.MachineMap.sizeOf(mh.MACHINE_PICK.cells.get(id).fit)]; };'
)
_ON_CARD = _en("pathEstimateCard").replace("{gb}", "13.1").replace("{index}", "1")
_SIZE = _en("machineSizePlanned").replace("{gb}", "13.1")

PINS += [
    ("qwen4_ram_badge_follows_plan",
     _QWEN4_SETUP,
     r'await (async () => { const badge = () => { const box = st.topology.nodes[0];'
     r' const html = norm(drawPair(box, box.servers[0], { fold: true }));'
     r' return [html.match(/data-t="cell-ram" data-t-state="(\w+)" title="([^"]*)">([^<]*)</).slice(1), CW(html).facts]; };'
     r' const before = badge(); await __wait(); return [before, badge(), __asked()]; })()',
     json.dumps([[["idle", _esc(_en("cellMemIdleTitle")), "RAM —"], {}],
                 [["expected", _esc(_RESERVE_WORDS).replace("\u00a0", " "), "RAM ≈11.7G"], {}], ["c22001"]], ensure_ascii=False),
     "#662: a stopped build shows the RAM reserved at start as soon as the plan arrives"),
    ("qwen4_ram_is_not_a_card_size",
     _QWEN4_SETUP + r' globalThis.__fetchReply["/api/cell-ram-plan"] = { ok: true, vram: null, ram: { reserveMiB: 12011 } };',
     r'await (async () => { __draw(); await __wait(); const fit = __look("c22001"), box = st.topology.nodes[0];'
     r' return [fit.slice(2, 5), MEM(m.nodeServerCardHtml(box, box.servers[0])).map(x => x[3])]; })()',
     json.dumps([["unsized", [["1", "0.0"]], _en("machineSizeUnknown") + _SHARE], ["RAM ≈11.7G", "GPU —"]], ensure_ascii=False),
     "#662: a RAM-only plan leaves the card unsized for a move"),
    ("qwen4_ram_share_is_the_figure_of_the_answer",
     _SHARE_SETUP,
     r'await (async () => { __draw(); await __wait(); const out = __ram("c22001"); return [...out.slice(0, 3), out[3], out[4], out[5], __asked()]; })()',
     json.dumps([False, "", _ON_CARD + " + " + _en("pathEstimateRam").replace("{gb}", "11.7"), "", ["11.7"], _SIZE + _SHARE, ["c22001"]],
                ensure_ascii=False),
     "defect-history (#578): у сборки Qwen4 с ответом плана строка размера называет 11,7 ГиБ ОЗУ, которые резервирует её старт; узел Place "
     "пишет их рядом с картой, дорожка RAM рисует их пунктиром; ни одна строка не говорит «not known», и вопрос один на карту и ОЗУ"),
    ("qwen4_ram_share_not_known_until_the_answer_comes",
     _SHARE_SETUP,
     r'__ram("c22001")',
     json.dumps([True, _en("machineNoteRamUnknown"), _en("machineFitUnsized").replace("{index}", "1"),
                 _en("machineGhostRamUnknown").replace("{cell}", "Qwen4-35B-A3B-Compact.strata"), [], _en("machineSizeUnknown") + _RAM],
                ensure_ascii=False),
     "negative (#578): пока ответа нет, страница пишет «не известно», как раньше, и на дорожке RAM пунктира нет"),
    ("qwen4_answer_that_names_no_ram",
     _SHARE_SETUP + r' globalThis.__fetchReply["/api/cell-ram-plan"] = { ok: true, ram: null, vram: { device: 1, reserveMiB: 13374, who: "Strata", why: "w" } };',
     r'await (async () => { __draw(); await __wait(); const out = __ram("c22001"); return [out[0], out[1], out[2], out[4], out[5]]; })()',
     json.dumps([True, _en("machineNoteRamUnknown"), _ON_CARD + " · " + _en("machineNoteRamUnknown"), [], _SIZE + _RAM], ensure_ascii=False),
     "negative (#578): ответ без `ram` — карта по цифре, а доля ОЗУ «не известно», не ноль"),
    ("qwen4_ram_share_is_said_where_the_card_is_not",
     _SHARE_SETUP + r' globalThis.__fetchReply["/api/cell-ram-plan"] = { ok: true, vram: null, ram: { reserveMiB: 12011, who: "Strata", why: "w" } };',
     r'await (async () => { __draw(); await __wait(); return __ram("c22001")[5]; })()',
     json.dumps(_en("machineSizeUnknown") + _SHARE, ensure_ascii=False),
     "(#578) план не назвал карту (окно вне таблицы), а ОЗУ назвал: строка размера всё равно называет долю"),
    ("flash_next_pack_ram_share_as_before",
     _SHARE_SETUP,
     r'await (async () => { __draw(); await __wait(); const out = __ram("c22002"); return [out[0], out[1], out[4], out[5]]; })()',
     json.dumps([True, _en("machineNoteRamUnknown"), [], _en("machineSizeFree") + _RAM], ensure_ascii=False),
     "negative (#578): пак Flash-Next той же машины — как раньше: доля ОЗУ «не известно»"),
    ("qwen4_launch_being_built_says_its_ram_share",
     _QWEN4_SETUP + r' globalThis.__launch = () => mh.MachineMap.sizeOf(LaunchFacts.of({ runner: "strata", file: "Q/Qwen4-35B-A3B-Compact.strata", fields: {}, name: "q", sizeGb: 20 }, st.topology.nodes[0]).fit);',
     r'await (async () => { const before = __launch(); await __wait(); return [before, __launch()]; })()',
     json.dumps([_en("machineSizeUnknown") + _RAM, _SIZE + _SHARE], ensure_ascii=False),
     "(#578) собираемый запуск сборки Qwen4: до ответа «не известно», после — доля ОЗУ из ответа"),
]


def main():
    if len(PINS) < 40:
        print(f"js topology-nodes FAILED: всего {len(PINS)} пинов — снимок пуст или урезан")
        return 1
    node = find_node()
    if node is None:
        print("js topology-nodes: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    ids = [p[0] for p in PINS]
    dup = {i for i in ids if ids.count(i) > 1}
    if dup:
        print(f"js topology-nodes FAILED: повторяющиеся id пинов: {sorted(dup)}")
        return 1
    body = []
    for pid, setup, expr, _exp, _msg in PINS:
        body.append(f"try {{ reset(); {setup}\n  out[{json.dumps(pid)}] = {expr}; }} catch (e) {{ out[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}")
    probe = PREAMBLE + "\n".join(body) + emit("out")
    harness = ROOT / "scripts" / "_js_harness.mjs"
    probe_path = ROOT / "scripts" / ".probe_js_topology_nodes.tmp.mjs"
    probe_path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS,
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(
            probe_args(node, harness, probe_path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        probe_path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout); print(run.stderr)
        print("js topology-nodes FAILED: node вышел с кодом %d" % run.returncode)
        return 1
    got = json.loads(run.stdout.strip().splitlines()[-1])
    section = ""
    for pid, _setup, _expr, expected, msg in PINS:
        head = pid.split("_", 1)[0]
        if head != section:
            section = head
            print(f"{section}:")
        want = json.loads(expected)
        have = got.get(pid, {"__missing": True})
        ok = have == want
        check(ok, msg if ok else f"{pid}: {msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:300]}\n        получено  {json.dumps(have, ensure_ascii=False)[:300]}")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for f in _fail:
            print("  - " + f.splitlines()[0])
        return 1
    print(f"js topology-nodes OK: настоящий модуль в node, {len(PINS)} пинов карточки ячейки значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
