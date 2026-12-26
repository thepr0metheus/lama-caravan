#!/usr/bin/env python3
"""Value snapshot: the head of a machine's page (static/js/machine-head.js) — variant В «Карта памяти» (1.3.632; its cells in the list of models, Н1, 2026-11-02).

The owner, 2026-10-25: the machine's page is variant В of the redesign. Its head is the passport with, in the same line, what the
machine does now, its "⋯" of the rare and the irreversible and Add model; under it the map of where its memory goes — a lane per
card and one for the RAM, every cell that holds memory a block of its measured share in a colour of its own, named inside — the
cells on their way under the lanes, and the list of models with its cells under the map (scripts/test_js_machine_models.py pins the list;
here, what a cell says in it). A click on a block, a chip or a cell's row chooses the cell: its row says what it does and holds, and gives
its window and its Start or Stop (the strip under the rack went into the row, the owner, 2026-11-02); a chosen stopped
cell is drawn dashed on the lanes where it would go. Part 2 (the
owner, the same day): where it would go is estimated by its size first — its files, or what its runner takes — and said so ("without the
cache"); the exact plan comes later.

Pinned by value, each claim with its negative:
  * a card's lane: the cells that hold it by their measured share, in their colours, named; what else holds it hatched, by name where
    the scout names it; the card, its size and temperature beside the label; how much is free; a stopped cell drawn nowhere, a cell
    warming up drawn; the chosen cell's block ringed;
  * a lane whose size the scout does not report draws no bar — an empty one would read as a free card — and says why;
  * the RAM's lane: the cells that hold no card, by their RSS, never past what the machine says it uses; a cell on a card not drawn
    there; a running cell nobody measured named under the lanes, choosable — not missing from the map;
  * where a stopped cell would go (CellFit), a way per runner: llama.cpp over its DEVICE cards by the room past its --fit-target
    margin and the rest to RAM, a split set by hand on the cards or not at all, a hand-set layer count not guessed; a one-card
    runner on the card its ENV pins, whole or not at all (to RAM when it picks its device itself); Strata on its card's free room
    by its floor and reserve; vLLM by its share of each card; a CPU cell in RAM; unknown — never a guess — when a size, a card or
    the RAM is not said; a speculative draft the cell loads weighed with it and laid on top of the model, its own cache said not
    counted, a draft the library has not said not known (2026-11-07);
  * the cells in the list of models: every cell of the machine (1.3.659: the bench that stood there held the standing ones, and a cell
    started from it left it) — the rule's order the working ones first, then the ones on their way, then the standing ones, the largest
    first by what each would take, the unweighed last; a working one says what it holds and that it runs, loads its weights or is broken;
    one on its way what it does, the copy's figures included; a standing one what it weighs and by what, and where it would go; a failed
    one says so with its reason, a cell with no model says so; pills of the works with their counts narrow the list, and a work none of
    its cells does narrows nothing; a machine with no cells has no pills;
  * the pictures at the left of the lanes: a card at each card's, a stick at the RAM's, one box, no taller than a lane, also with six cards;
  * the dashed block of the chosen stopped cell on the lanes it would take; none for a running cell, none where it would not go;
  * the cells on their way named under the lanes with what they do — the copy's figures, stopping, starting;
  * a cell's row and what the launch block's nodes say of it through the map (issue #104, stage 2: the window and its facts are gone) — the
    settings, the size, the verdict, the note, the plan's line; the row in the list beside the rack is compact (issue #50): identity, size, a
    working cell's status and its Stop — the settings, note, placement verdict and Start are the block's, which a press on the row opens. Its last line is there for every cell and shown for the chosen one, with nothing
    chosen for none, and no strip says to choose; the trouble of a working cell and the reason of a failed one in words;
  * the band in the head's line: bad for a silent machine, busy while a cell is on its way (with how many run), good while one runs,
    idle; Add model with the card's own attributes, shut while a cell is reserved;
  * the passport: the page's heading, the facts, the "⋯" items with the attributes the board's listeners bind by, the hottest sensor's chip
    (issue #359 — the machine's own page asks `MachineHeat`, the class the board's glance card asks: its words, its colours, its dimness, and
    nothing about a sensor of its own; scripts/test_js_machine_heat.py pins what those words are);
  * the choice (MachinePick): chosen again lets go; shown without a drawing — blocks ringed, one row's last line; the board drawn again when
    the choice puts a stopped cell's dashes on the lanes or takes them off, or when the chosen cell's window is not in the page,
    and the keyboard given back to the same block, chip or row; a click anywhere on a cell's row chooses, a click on its Window, Start or
    Stop does not; bound once;
  * the live patch: the lanes' figures moved in place while their blocks stay the same, written whole when they change; the sizes of the rows
    and the windows, the verdicts where the page draws them (issue #50: the window's, and a working cell's status in its row) and the band's
    words in place; the band drawn whole when its tone changes;
  * every cell by its own name, its cellId (2026-11-08: a cell holds a port only while it runs): its blocks, rows, last line, choice, plan
    and the live patch's finds are keyed by it; no port number on screen — a cell is named as the board's builder names it, else by its
    cellId, and its row's chip says the cellId; the machine's cells stand in the order they were made (colours, rows of one size, the ones
    on their way), and a row with a port but no name is no cell; the number a cell was known by chooses nothing.

The module is loaded FOR REAL with ui-parts.js, cell-memory.js, placement.js, model-copy.js and utils.js; i18n (the English words)
is a stand-in.

Run: python3 scripts/test_js_machine_head.py
"""
import json
import os
import re
import subprocess
import sys
import unicodedata
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


# The rows of the working cells of the probe's machine, by the order the list keeps, with their call (the owner's pick B, 2026-11-08).
ROW_CALL = [
    ["c22020", True, "2 requests · 1 waiting · generating 41 t/s", "", 'data-legend-call="c22020" data-t="machine-map-call" data-t-id="c22020"'],
    ["c22010", False, "", "", 'data-legend-call="c22010" data-t="machine-map-call" data-t-id="c22010"'],
    ["c22001", False, "", "", 'data-legend-call="c22001" data-t="machine-map-call" data-t-id="c22001"'],
    ["c22003", False, "", "", 'data-legend-call="c22003" data-t="machine-map-call" data-t-id="c22003"'],
]
# The same rows of the same machine while its cell reads a prompt: the figure is the reading rate, and the hover spells out the sizes the line writes short (issue #182).
# The order is by size, and c22010 stands above c22001 since its RAM that is not weights joined its figure (issue #175).
ROW_READ = [
    ["c22020", True, "1 request · reading the prompt 8 t/s · ×4 2048/512", "Slots 4 · Batch / micro-batch 2048 / 512",
     'data-legend-call="c22020" data-t="machine-map-call" data-t-id="c22020"'],
    ["c22010", False, "", "", 'data-legend-call="c22010" data-t="machine-map-call" data-t-id="c22010"'],
    ["c22001", False, "", "", 'data-legend-call="c22001" data-t="machine-map-call" data-t-id="c22001"'],
    ["c22003", False, "", "", 'data-legend-call="c22003" data-t="machine-map-call" data-t-id="c22003"'],
]


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def _en(key):
    """A string the pins expect, read out of static/js/i18n/en.js — the pin says what the board says, not what it remembers."""
    text = (ROOT / "static" / "js" / "i18n" / "en.js").read_text(encoding="utf-8")
    found = re.search(r'^\s*' + re.escape(key) + r':\s*(".*"),\s*$', text, re.M)
    return json.loads(found.group(1))


PROBE = r'''
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const en = (await import("../static/js/i18n/en.js")).default;
(await import("../static/js/board-view.js")).BOARD_VIEW.machine = "h1";
const { Counting } = await import("../static/js/i18n-data.js");
globalThis.__stubReturns = { "i18n.t": (key, vars = {}) => { const w = String(en[key] ?? `?${key}`); return w.includes(", plural,") ? Counting.written("en", w, vars) : w.replace(/\{(\w+)\}/g, (_, n) => (vars[n] === undefined ? `{${n}}` : vars[n])); } };
const M = await import("../static/js/machine-head.js");
const MM = await import("../static/js/machine-models.js");
// What the launch block's nodes say of a saved assembly through the map (issue #104, stage 2; the window and its facts are gone): its identity
// as its row says it, the Settings node's words, the Place node's line of what it weighs and where it would go with the plan's line, the Power
// node's note. The row in the list beside the rack shows the assembly in the block instead of repeating it (issue #50) — rowsOf draws the
// block's parts, rowPanelsOf the compact row's.
const { CellNote } = await import("../static/js/cell-note.js");
const partsOf = (map, server) => {
  const sets = server.slotConfig?.BATCH_SIZE ? `batch ${server.slotConfig.BATCH_SIZE}` : "";
  return map.identityLineHtml(server) + `<div class="machine-model-line"><span class="machine-model-set" title="${sets}">${sets}</span></div>`
    + map.benchLineHtml(server) + CellNote.lineHtml(server.cellId, map.cellName(server)) + map.choiceHtml(server);
};
const rowsOf = (map) => map.bench().map((server) => `<div class="ui-legend-more" data-machine-more="${server.cellId}">${partsOf(map, server)}</div>`).join("");
const rowPanelsOf = (map) => map.bench().map((server) => `<div class="ui-legend-more" data-machine-more="${server.cellId}">${map.rowMoreHtml(server)}</div>`).join("");
// The board has its state before it draws a page; the copy's figures read the model list from it (model-copy.js).
const STATE = await import("../static/js/state.js");
STATE.setState({ models: [] });
const out = { en: { silent: en.nodeScoutSilent, busy: en.shelfReserveBusy, waiting: en.nodeScoutWaiting, computeWaiting: en.nodeComputeWaiting } };
const GIB = 2 ** 30;
// A cell by its own name, its cellId: "c" and the number it was known by before 2026-11-07 (a cell made then keeps that name). It holds a
// port only while its run holds one — its scout leases it at the start — and none while it stands.
const STANDS = new Set(["stopped", "reserved", "error"]);
const cell = (n, phase, extra = {}) => ({ cellId: `c${n}`, port: STANDS.has(phase) ? null : n, phase, ...extra });
const NODE = {
  id: "box", name: "Box <A>", role: "host", online: true, platform: "linux", ip: "10.0.0.5", scoutVersion: "2.37.0",
  powerSchedule: { enabled: true, at: "23:30", daily: true },
  cpu: { loadPct: 1.2, ram: { totalGb: 60.5, usedGb: 8.8 } },
  gpus: [
    { index: 0, name: "NVIDIA GeForce RTX 3090", memoryTotalMiB: "24576", memoryUsedMiB: "12288", utilizationGpuPct: "7", temperatureC: "52", powerDrawW: "30.77" },
    { index: 1, name: "NVIDIA GeForce RTX 5090", memoryTotalMiB: "32607", memoryUsedMiB: "8200", utilizationGpuPct: "0", temperatureC: "48", powerDrawW: "23.6" },
  ],
  // In the order the cells were made: the order the topology lists them, and the one the map colours and ranks them by (a pin below
  // shows a later cell with a smaller number taking no earlier colour).
  servers: [
    cell(22001, "running", { gpuMem: {}, ramBytes: 3 * GIB }),
    cell(22003, "running", { gpuMem: {}, ramBytes: null }),
    cell(22010, "warming", { gpuMem: { 0: 2048 }, ramBytes: 5 * GIB }),
    cell(22020, "running", { gpuMem: { 0: 8192, 1: 4096 }, ramBytes: 41 * GIB }),
    cell(22007, "stopped", { gpuMem: { 0: 9999 }, ramBytes: 9 * GIB }),
    cell(22014, "reserved"),
  ],
};
// The order a machine made its cells is the order the map keeps: a cell made later takes a later colour whatever its name or number, and a
// row with a port but no name is no cell of the map.
{
  const made = { cpu: { ram: { totalGb: 60.5, usedGb: 8 } }, gpus: [], servers: [cell(22050, "running", { ramBytes: GIB }), { cellId: "c3f9a02b1", port: 22041, phase: "running", ramBytes: GIB },
                                                                                 cell(22002, "running", { ramBytes: GIB }), { port: 22003, phase: "running", ramBytes: GIB }] };
  const mm = new M.MachineMap(made);
  out.madeOrder = { holders: mm.holders().map((h) => [h.server.cellId, h.series]), bench: mm.bench().map((s) => s.cellId), band: new M.MachineBand(made).counts().cells };
}
// What the board's builder says of each cell (topology-nodes.js, nodeServerCardHtml): its window's slot, its name, its stop.
const stop = (id) => `data-node-cell-stop="box" data-cell-id="${id}"`;
const CELLS = new Map([
  ["c22020", { key: "c22020", name: "Hermes-4-70B", stop: stop("c22020"), stopTitle: "Stop server", window: true }],
  ["c22010", { key: "c22010", name: "gemma-4-12B-it", stop: stop("c22010"), stopTitle: "Stop server", window: false }],
  ["c22001", { key: "c22001", name: "Qwen3-Embedding-0.6B", stop: stop("c22001"), stopTitle: "Stop server", window: true }],
  ["c22003", { key: "c22003", name: "gigaam <v3>", stop: "", stopTitle: "Not running", window: true }],
]);
// What holds a card that is no cell — topology-nodes.js's gpuOutsideOwners — as the board would say it for card 0.
const owners = (g) => (g.index === 0 ? [{ name: "Xorg", engine: "", mib: 1024 }] : []);
const map = new M.MachineMap(NODE, { owners, cells: CELLS, chosen: "c22020" });
const lanes = map.lanes();
const strip = (lane) => ({ ...lane, blocks: lane.blocks.map(({ pick, ...rest }) => (pick ? { ...rest, pick: true } : rest)) });
// The list beside the lanes is read through the map it belongs to: the same object that lays the lanes names the rows.
const lg = (m) => m.rack.legend(m.lanes());
// Only three groups stand there (issue #22): the data rows, and the shape of the groups that head them.
const lgRows = (m) => lg(m).filter((r) => r.t);
const lgShape = (m) => lg(m).map((r) => (r.caption ? ["caption", r.caption.key, r.caption.title || "", r.caption.words]
  : r.note !== undefined ? ["note", r.note] : ["row", r.tId]));
out.holders = map.holders().map((h) => [h.server.cellId, h.series]);
out.card0 = strip(lanes[0]);
// Issue #45: the stage a cell's request is in — prefill while it reads the prompt, decode while it writes the answer; none when neither moves.
out.stageOf = [M.MachineMap.stageOf({ promptTps: 120 }), M.MachineMap.stageOf({ genTps: 45 }), M.MachineMap.stageOf({ promptTps: 120, genTps: 45 }),
               M.MachineMap.stageOf({ promptTps: 0, genTps: 0 }), M.MachineMap.stageOf({}), M.MachineMap.stageOf(null)];
{
  const sn = { cpu: { ram: { totalGb: 60.5, usedGb: 8 } }, gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 4096 }],
    servers: [cell(22031, "running", { gpuMem: { 0: 2048 }, promptTps: 120 }), cell(22032, "running", { gpuMem: { 0: 1024 }, genTps: 45 })] };
  out.stageBlocks = new M.MachineMap(sn, { cells: CELLS }).lanes()[0].blocks.filter((b) => b.cellId).map((b) => [b.cellId, b.stage]);
}
out.card0Pick = lanes[0].blocks.find((b) => b.cellId === "c22020")?.pick;
out.card1 = strip(lanes[1]);
out.ram = strip(lanes[2]);
// Issue #281: the machine's RAM as a whole — its total and what is free, the figures the Place node's volume line says beside the cell's own
// piece. A figure nobody said stays null (named as not said, never a nought); used past total leaves nothing free, not a negative.
out.ramRoom = [map.ramRoom(), new M.MachineMap({ cpu: { ram: { totalGb: 60.5 } }, gpus: [], servers: [] }).ramRoom(),
               new M.MachineMap({ gpus: [], servers: [] }).ramRoom(),
               new M.MachineMap({ cpu: { ram: { totalGb: 8, usedGb: 20 } }, gpus: [], servers: [] }).ramRoom()];
out.legend = lgRows(map).map((r) => [r.name, r.figure, r.where, r.doing, r.t, r.tId, r.kind || r.series, r.pick ?? null, !!r.on, r.title, r.owner]);
out.legendShape = lgShape(map);
// #772. The drawer owns build times. Updating a plain legend figure never asks the row for a build timestamp.
out.timeReads = 0;
M.MachineHeadLive.fill({ querySelectorAll: s => s === ".ui-legend-row" ? [{dataset:{t:"sample"}}] : [] }, [],
  [{t:"sample", phase:"running", get when() { out.timeReads++; }}]);
// Issue #174 (the owner, 2026-11-18: «"в запущенных" уже та модель что слева видна как запускающаяся»): c22010 warms up — its process
// runs and its machine weighs what it holds, so its pieces are measured and lie on the lanes; its start is not over, so its row stands
// among the cells on their way, in their look, with the figure the machine says (no ≈: it is not an estimate).
out.warming = await (async () => {
  const { RackLegend } = await import("../static/js/ui-parts.js");
  const rows = lgRows(map);
  const row = rows.find((r) => r.tId === "c22010");
  const shape = lgShape(map);
  const at = shape.findIndex((s) => s[0] === "caption" && s[1] === "coming");
  return {
    group: shape[at] ? shape.slice(at) : null,
    kind: row.kind || null, series: row.series ?? null, look: RackLegend.lookOf(row),
    runningLook: RackLegend.lookOf(rows.find((r) => r.tId === "c22020")),
    figure: row.figure, where: row.where, doing: row.doing,
    // The lanes are not this issue: what a warming cell holds is measured, so its piece keeps its colour, its figure and no mark of a start to come.
    pieces: map.lanes().map((lane) => lane.blocks.filter((b) => b.cellId === "c22010").map((b) => [b.value, b.series, b.kind || null, !!b.loading])),
  };
})();
out.html = map.html() + map.rackListHtml();
out.words = ["c22020", "c22001", "c22003", "c22010"].map((p) => map.memoryWords(NODE.servers.find((s) => s.cellId === p)));
out.zeroRss = map.memoryWords(cell(1, "running", { ramBytes: 0 }));
{ const broken = cell(1, "broken", { gpuMem: { 0: 1024 } }); out.brokenSub = [map.benchVerdict(broken).words, map.benchSize(broken)]; }
out.panels = rowsOf(map);
// The row's own Stop (stopHtml), drawn where the page has no builder: the window draws no Start or Stop since issue #87.
out.rowStops = Object.fromEntries(map.bench().map((server) => [server.cellId, map.stopHtml(server)]));
// A cell in trouble that holds its memory: the machine's page draws it as its window only, so its row says the trouble.
{
  const TROUBLE = new Map([
    ["c22041", { key: "c22041", name: "Swift", stop: stop("c22041"), stopTitle: "Stop server", window: true, crashed: 2 }],
    ["c22042", { key: "c22042", name: "Far", stop: stop("c22042"), stopTitle: "Stop server", window: true, unreachable: true, crashed: 1 }],
    ["c22043", { key: "c22043", name: "Calm", stop: stop("c22043"), stopTitle: "Stop server", window: true, crashed: 0, unreachable: false }],
  ]);
  const tnode = { ...NODE, servers: ["c22041", "c22042", "c22043"].map((p) => cell(Number(p.slice(1)), "running", { gpuMem: { 0: 1024 } })) };
  const tmap = new M.MachineMap(tnode, { cells: TROUBLE, chosen: "c22041" });
  out.trouble = tnode.servers.map((s) => { const said = tmap.benchVerdict(s);
    return [said.tone, said.state, said.words, tmap.benchSize(s), tmap.stopHtml(s).includes('data-t="machine-model-window"')]; });
}
out.noChoice = rowsOf(new M.MachineMap(NODE, { cells: CELLS }));
// #183: the row of «Running» says the squeeze before the speed — the speed is the symptom, the ceiling is what the operator can
// change; a cell with room under its ceiling says only its speed.
{
  const sq = { ...cell(22031, "running", { genTps: 11.2 }), memory: { chargeBytes: 46 * GIB, highBytes: 45 * GIB, maxBytes: null, highEvents: null, stallMicros: null } };
  const rm = { ...cell(22032, "running", { genTps: 240, requestsProcessing: 1 }), memory: { chargeBytes: 38 * GIB, highBytes: 46 * GIB, maxBytes: null, highEvents: null, stallMicros: null } };
  const smap = new M.MachineMap({ cpu: { ram: { totalGb: 64, usedGb: 40 } }, gpus: [], servers: [sq, rm] });
  out.squeezeDoing = smap.rack.doingOf(sq);
  out.roomDoing = smap.rack.doingOf(rm);
  // Issue #204: the row's column is too narrow for the explanation, so it rides in the row's hover — and only on the
  // row of a cell that is actually pressed.
  out.squeezeHover = lgRows(smap).find((r) => r.tId === "c22031")?.title || "";
  out.roomHover = lgRows(smap).find((r) => r.tId === "c22032")?.title || "";
}
out.staleChoice = rowsOf(new M.MachineMap(NODE, { cells: CELLS, chosen: "c22999" }));
// #219: the system has 16 GiB before this cell. The filled block is its 32 GiB RSS;
// the kernel charges 36 GiB in its own scope, with ceilings at 40 and 44 GiB.
const ramCeilingHead = (memory, { totalGb = 64, usedGb = 48, ramBytes = 32 * GIB } = {}) => new M.MachineHead({
  ...NODE, cpu: { ram: { totalGb, usedGb } }, gpus: [NODE.gpus[0]],
  servers: [cell(22020, "running", { gpuMem: { 0: 8192 }, ramBytes, memory })],
}, { cells: new Map([["c22020", { name: "Basalt", fit: { keepsRam: true } }]]), chosen: "c22020" });
const scopeReport = (charge, high, max) => Object.fromEntries(
  [["chargeBytes", charge], ["highBytes", high], ["maxBytes", max]].map(([key, gb]) => [key, gb === null ? null : gb * GIB]));
const ramCeilingOf = (memory, options) => {
  const { map } = ramCeilingHead(memory, options);
  const lanes = map.lanes();
  const ram = lanes.at(-1);
  return { html: new UP_RAM.Lane(ram).html(), blocks: ram.blocks.map((b) => b.value), free: ram.free, links: ram.links.map((l) => l.from),
    title: ram.blocks.find((b) => b.cellId)?.title ?? "", row: lgRows(map).find((r) => r.tId === "c22020")?.title ?? "" };
};
const UP_RAM = await import("../static/js/ui-parts.js");
out.ramCeilings = {
  known: ramCeilingOf(scopeReport(36, 40, 44)),
  missing: ramCeilingOf(undefined),
  noCharge: ramCeilingOf(scopeReport(null, 40, 44)),
  noLimits: ramCeilingOf(scopeReport(36, null, null)),
  hardOnly: ramCeilingOf(scopeReport(36, null, 44)),
  equal: ramCeilingOf(scopeReport(36, 40, 40)),
  over: ramCeilingOf(scopeReport(42, 40, 52)),
  noScale: ramCeilingOf(scopeReport(36, 40, 44), { totalGb: null }),
  noBlock: ramCeilingOf(scopeReport(36, 40, 44), { ramBytes: null }),
};
out.stoppedChoice = rowsOf(new M.MachineMap(NODE, { cells: CELLS, chosen: "c22007" }));
out.unnamed = new M.MachineMap(NODE).lanes()[2].blocks.map((b) => b.name);
const seven = { servers: [1, 2, 3, 4, 5, 6, 7].map((i) => cell(22000 + i, "running")) };
out.seven = new M.MachineMap(seven).holders().map((h) => h.series);
// The colour a cell's pieces wear, or would wear (issue #185): `held`'s rank among those that hold memory, and for a cell that holds none
// yet the rank it would take among them in the order the machine made its cells — the plan's dashes are hatched in it, so a lane says whose
// memory it is before that cell has any. A cell the machine does not list (the launch being built) comes after them all.
{
  const pn = { cpu: { ram: { totalGb: 60, usedGb: 8 } }, gpus: [], servers: [cell(22070, "running"), cell(22071, "stopped"),
            cell(22072, "stopping"), cell(22073, "running"), cell(22074, "stopped")] };
  const pm = new M.MachineMap(pn);
  const sevenPlus = { ...seven, servers: [...seven.servers, cell(22075, "stopped")] };
  out.planColour = { held: pm.holders().map((h) => [h.server.cellId, h.series]), between: pm.seriesFor("c22071"), own: pm.seriesFor("c22072"),
                     after: pm.seriesFor("c22074"), newOne: pm.seriesFor("new"), cycled: new M.MachineMap(sevenPlus).seriesFor("c22075"),
                     none: new M.MachineMap({ cpu: pn.cpu, gpus: [], servers: [] }).seriesFor("c22071") };
}
const blind = new M.MachineMap({ gpus: [{ index: 2, name: "<b>", memoryUsedMiB: "", memoryTotalMiB: null }], cpu: {},
                                 servers: [cell(22002, "running", { gpuMem: { 2: 512 } })] });
out.blind = blind.lanes().map(strip);
out.blindHtml = blind.html() + blind.rackListHtml();
out.blindLegend = lgRows(blind).map((r) => [r.name, r.figure, r.where, r.doing, r.t, r.tId]);
const capped = new M.MachineMap({ cpu: { ram: { totalGb: 16, usedGb: 4 } }, servers: [cell(22001, "running", { ramBytes: 3 * GIB }), cell(22002, "running", { ramBytes: 3 * GIB })] });
out.capped = capped.lanes()[0].blocks.map((b) => [b.value, b.figure, b.kind || b.series]);
// Issue #98: a cell loading its model holds memory already — the topology gives its gpuMem from the 6th second — and the lanes drew it as other
// processes on its card and system in RAM, its row saying "≈0.3". Its pieces are its own now, marked a start's, and its row in the list says
// what it holds, with the cells on their way.
{
  const BASALT = { key: "c9427d2e2", name: "Qwen3.8", fullName: "Shockem/Qwen3.8 · IQ3_XXS", runner: "Basalt",
                   fit: { how: "free", keepsRam: true, family: "pinned", fields: {}, floorMiB: 256, reserve: "256" } };
  const LLAMA = { key: "c22030", name: "gemma", runner: "llama.cpp", fit: { how: "spread", family: "llama", fields: {} } };
  const lcells = new Map([["c22001", { key: "c22001", name: "Hermes" }], ["c9427d2e2", BASALT], ["c22030", LLAMA]]);
  const loadNode = (servers) => ({ id: "sky", role: "host", online: true, cpu: { ram: { totalGb: 125.5, usedGb: 52.1 } },
    gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 1100 }, { index: 1, memoryTotalMiB: 32607, memoryUsedMiB: 31900 }], servers });
  const LOADING = { cellId: "c9427d2e2", phase: "loading", gpuMem: { 1: 31636 }, ramBytes: 40.9 * GIB, modelBytes: 105.4 * GIB, readBytes: 46 * GIB, readBytesPerSec: 2.9 * GIB };
  const look = (m) => m.lanes().map((lane) => lane.blocks.map((b) => [b.cellId || b.kind, Math.round(b.value * 10) / 10, !!b.loading, b.series ?? null, b.kind ?? null]));
  const rows = (m) => lg(m).map((r) => (r.caption ? ["caption", r.caption.key] : [r.tId, r.figure, r.where, r.kind || r.series]));
  const loaded = new M.MachineMap(loadNode([cell(22001, "running", { gpuMem: { 0: 500 } }), LOADING]), { cells: lcells });
  const unmeasured = new M.MachineMap(loadNode([cell(22001, "running", { gpuMem: { 0: 500 } }), { cellId: "c9427d2e2", phase: "loading" }]), { cells: lcells });
  const copying = new M.MachineMap(loadNode([{ ...LOADING, phase: "downloading" }]), { cells: lcells });
  const llama = new M.MachineMap(loadNode([{ cellId: "c22030", phase: "loading", gpuMem: { 0: 600 }, ramBytes: 9 * GIB }]), { cells: lcells });
  out.loadingMemory = {
    lanes: look(loaded), rows: rows(loaded), doing: lgRows(loaded).find((r) => r.tId === "c9427d2e2")?.doing,
    blockTitle: loaded.lanes()[1].blocks.find((b) => b.cellId === "c9427d2e2")?.title,
    unmeasured: [look(unmeasured).flat().some((b) => b[0] === "c9427d2e2"), rows(unmeasured).find((r) => r[0] === "c9427d2e2")],
    copying: look(copying).flat().some((b) => b[0] === "c9427d2e2"),
    // A cell on its way nobody measured takes no colour: the next one measured has the colour after the cells that hold memory.
    pair: look(new M.MachineMap(loadNode([cell(22001, "running", { gpuMem: { 0: 500 } }), { cellId: "c22040", phase: "loading" }, LOADING]), { cells: lcells }))[1],
    llama: look(llama),
    // A start's piece reads as its own once the cell runs: the patch takes the mark off in place, the block kept (the same cell, the same block).
    fill: (() => {
      const b = { dataset: { machinePick: "c9427d2e2" }, cls: new Set(), style: {}, title: "", setAttribute() {}, removeAttribute() {}, _inner: "" };
      b.classList = { toggle: (c, on) => (on ? b.cls.add(c) : b.cls.delete(c)) };
      Object.defineProperty(b, "innerHTML", { get: () => b._inner, set: (v) => { b._inner = v; } });
      const laneEl = { querySelector: () => null, querySelectorAll: (sel) => (sel === ".ui-lane-blk" ? [b] : []) };
      const root = { querySelectorAll: (sel) => (sel === ".ui-lane" ? [laneEl] : []) };
      const lane = (loading) => ({ total: 32607, links: [], grips: [], blocks: [{ value: 31636, series: 2, cellId: "c9427d2e2", pick: "x", title: "t", ...(loading ? { loading } : {}) }] });
      M.MachineHeadLive.fill(root, [lane(true)], []);
      const during = b.cls.has("is-loading");
      M.MachineHeadLive.fill(root, [lane(false)], []);
      return [during, b.cls.has("is-loading")];
    })(),
    html: await (async () => { const P = await import("../static/js/ui-parts.js");
      return [P.Lane.block({ part: { value: 1, series: 2, loading: true, title: "t", cellId: "x" }, width: 50 }), P.Lane.block({ part: { value: 1, series: 2, title: "t" }, width: 50 })]; })(),
  };
}
// Issue #124: a stop asked of a cell. Its scout says it runs until it drops it, and its figures leave the topology before its memory does: on the
// live page (v2.1.14) Basalt's 31 GB on GPU 1 became other processes ~2 s in and the Place node said «RAM», its RAM block said 41.9 and was
// drawn ~10 GB wide, and "stopped", "ready to start", "no assembly runs" and "won't fit now" came ~4 s before the card let go. The board's stop
// hold keeps what it held (cell-stop.js CellStop), and the page reads the machine as the stop leaves it (CellStop.over) — the timeline of the
// issue, second by second, read both ways: the raw topology (the defect's picture) and the page's view.
{
  const CS = await import("../static/js/cell-stop.js");
  // A stopped Basalt is laid on its card by what it held (31 GB): a card that still holds it has no room for it — «won't fit now» on the live page.
  const BASALT = { key: "c9427d2e2", name: "Qwen3.8", fullName: "Shockem/Qwen3.8 · IQ3_XXS", runner: "Basalt", listed: "Qwen3.8",
                   fit: { how: "card", keepsRam: true, family: "pinned", fields: { ENV: "CUDA_VISIBLE_DEVICES=1" }, oneCard: true, bytes: 31 * GIB } };
  const LLAMA = { key: "c22030", name: "gemma", runner: "llama.cpp", fit: { how: "spread", family: "llama", fields: {} } };
  const HERMES = { key: "c22050", name: "Hermes", runner: "llama.cpp", fit: { how: "spread", family: "llama", fields: {} } };
  const scells = new Map([["c9427d2e2", BASALT], ["c22030", LLAMA], ["c22050", HERMES]]);
  const keepsRam = (s) => !!scells.get(String(s?.cellId))?.fit?.keepsRam;
  const sky = (cardUsed, ramUsed, servers, card0 = 1100) => ({ id: "sky", role: "host", online: true, cpu: { ram: { totalGb: 125.5, usedGb: ramUsed } },
    gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: card0 }, { index: 1, memoryTotalMiB: 32607, memoryUsedMiB: cardUsed }], servers });
  const RUN = { cellId: "c9427d2e2", phase: "running", pid: 7, gpuMem: { 1: 31636 }, ramBytes: 41.9 * GIB, slotConfig: { RUNNER: "basalt" } };
  const STOPPED = { cellId: "c9427d2e2", phase: "stopped", slotConfig: { RUNNER: "basalt" } };
  // 0 s: asked; ~2 s: still "running", its card's figure gone, its RSS stale, the machine's RAM let go; ~4.5 s: dropped by its scout, the card
  // full; ~8.5 s: the card let go. tX: the card let go while its process is still reported.
  const T = { t0: sky(31900, 52.1, [RUN]), t2: sky(31948, 10.5, [{ ...RUN, gpuMem: {} }]), t45: sky(31948, 10.5, [STOPPED]), t85: sky(0, 10.5, [STOPPED]),
              tX: sky(0, 10.5, [{ ...RUN, gpuMem: {} }]) };
  const stop = CS.CellStop.taken(T.t0, "c9427d2e2");
  const how = { phase: (s) => M.MachineMap.phase(s), keepsRam, owners: () => [] };
  const view = (node, s = stop) => CS.CellStop.over(node, new Map([["c9427d2e2", s.moved(node)]]), how);
  const gone = (node) => ["stopped", "error", "reserved", ""].includes(M.MachineMap.phase(CS.CellStop.row(node, "c9427d2e2")) );
  const look = (m) => m.lanes().map((lane) => lane.blocks.map((b) => [b.cellId || b.kind, Math.round(b.value * 10) / 10, !!b.freeing, b.series ?? null, b.figure]));
  const rowOf = (m) => lgRows(m).filter((r) => r.tId === "c9427d2e2").map((r) => [r.figure, r.where, r.doing, r.kind || r.series])[0] || null;
  const groupOf = (m) => { let at = ""; for (const r of lg(m)) { if (r.caption) at = r.caption.key; else if (r.tId === "c9427d2e2") return at; } return null; };
  const place = (node) => new MM.MachineModels({ map: new M.MachineMap(node, { cells: scells }), build: { inspected: "c9427d2e2" }, choice: new MM.MachineModelsChoice() }).inspection()?.facts.verdict;
  const band = (node) => { const b = new M.MachineBand(node, { nameOf: (s) => new M.MachineMap(node, { cells: scells }).cellName(s) }); return [b.tone(), b.title(), b.titleHtml(), b.hover()]; };
  const verdict = (node) => { const m = new M.MachineMap(node, { cells: scells }); const v = m.benchVerdict(CS.CellStop.row(node, "c9427d2e2")); return [v.state, v.tone, v.words]; };
  const size = (node) => new M.MachineMap(node, { cells: scells }).benchSize(CS.CellStop.row(node, "c9427d2e2"));
  const both = (fn) => Object.fromEntries(Object.entries(T).map(([k, node]) => [k, { raw: fn(node), page: fn(view(node)) }]));
  out.stopMemory = {
    left: Object.fromEntries(Object.entries(T).map(([k, node]) => { const s = stop.moved(node);
      return [k, [s.cardsLeft(node), s.ramLeft(node, { gone: gone(node), keepsRam }), s.freed(node, { gone: gone(node) })]]; })),
    row: (({ phase, gpuMem, ramBytes, stopping }) => ({ phase, gpuMem, ramBytes, stopping }))(CS.CellStop.row(view(T.t2), "c9427d2e2")),
    lanes: both((node) => look(new M.MachineMap(node, { cells: scells }))),
    rows: both((node) => rowOf(new M.MachineMap(node, { cells: scells }))),
    groups: both((node) => groupOf(new M.MachineMap(node, { cells: scells }))),
    place: both(place), band: both(band), verdict: both(verdict), size: both(size),
    // No stop under way: the reading itself, the same object.
    same: CS.CellStop.over(T.t0, new Map(), how) === T.t0 && CS.CellStop.over(T.t0, new Map([["c00000000", stop]]), how) === T.t0,
    // Nothing measured when it was asked: no piece, no place, freed by its process alone.
    blind: (() => { const s = CS.CellStop.taken(sky(31900, 52.1, [{ cellId: "c9427d2e2", phase: "starting" }]), "c9427d2e2");
      const row = CS.CellStop.row(CS.CellStop.over(T.t45, new Map([["c9427d2e2", s]]), how), "c9427d2e2");
      return [s.measured(keepsRam), s.places(keepsRam), s.freed(T.t45, { gone: false }), s.freed(T.t45, { gone: true }), row.stopping, size(CS.CellStop.over(T.t45, new Map([["c9427d2e2", s]]), how))]; })(),
    // A card that names nothing of its memory (no reading): not known, and freed only by the process being gone.
    unread: (() => { const node = { ...T.t45, gpus: [T.t45.gpus[0], { index: 1, memoryTotalMiB: 32607 }] };
      return [stop.cardsLeft(node), stop.freed(node, { gone: false }), stop.freed(node, { gone: true })]; })(),
    // What was nobody's cell's on the card when the stop was asked stays there after it: 312 MiB of a desktop is not the cell's.
    base: (() => { const t = sky(31948, 52.1, [RUN]); const s = CS.CellStop.taken(t, "c9427d2e2");
      return [s.cardsLeft(sky(312, 10.5, [STOPPED]))["1"].mib, s.cardsLeft(sky(312 + 200, 10.5, [STOPPED]))["1"].mib, s.cardsLeft(sky(312 + 300, 10.5, [STOPPED]))["1"].mib]; })(),
    // A card that still measures the cell says its figure, however small; a start that grew after the stop was asked raises what it held.
    live: (() => { const small = sky(300, 10.5, [{ ...RUN, gpuMem: { 1: 100 } }]); const grown = sky(32000, 52.1, [{ ...RUN, gpuMem: { 1: 31900 } }]);
      return [stop.cardsLeft(small), stop.moved(grown).cards, stop.moved(grown).moved(T.t2).cardsLeft(T.t2)]; })(),
    // A llama.cpp cell on a card maps its model file: its RSS is no piece of the RAM, during its stop either — even once its card let it go.
    llama: (() => { const run = { cellId: "c22030", phase: "running", pid: 9, gpuMem: { 0: 6000 }, ramBytes: 9 * GIB };
      const s = CS.CellStop.taken(sky(0, 20, [run], 7100), "c22030");
      const freedCard = sky(0, 20, [{ ...run, gpuMem: {} }], 1100);
      const row = CS.CellStop.row(CS.CellStop.over(freedCard, new Map([["c22030", s]]), how), "c22030");
      return [s.places(keepsRam), row.gpuMem, row.ramBytes, new M.MachineMap(CS.CellStop.over(freedCard, new Map([["c22030", s]]), how), { cells: scells }).lanes()[2].blocks.map((b) => b.cellId || b.kind)]; })(),
    // Two cells stopped on one card: what no name is on there is given once, in the order they were made — never drawn twice; and a process
    // the scout names keeps its own piece.
    two: (() => { const a = { cellId: "c22030", phase: "running", pid: 9, gpuMem: { 0: 8192 } }; const b = { cellId: "c22050", phase: "running", pid: 10, gpuMem: { 0: 8192 } };
      const at = sky(0, 20, [a, b], 1100 + 16384);
      const stops = new Map([["c22030", CS.CellStop.taken(at, "c22030")], ["c22050", CS.CellStop.taken(at, "c22050")]]);
      const after = sky(0, 20, [{ ...a, gpuMem: {} }, { ...b, gpuMem: {} }], 1100 + 10240);
      const rows = CS.CellStop.over(after, stops, how).servers.map((s) => [s.cellId, s.gpuMem]);
      const python = { ...after, gpus: [{ ...after.gpus[0], outside: [{ name: "python3", mib: 6144 }] }, after.gpus[1]] };
      const named = CS.CellStop.over(python, stops, { ...how, owners: (g) => g.outside || [] }).servers.map((s) => [s.cellId, s.gpuMem]);
      return { rows, named }; })(),
    // Colours: a cell made after the one being stopped keeps its colour, and so does the stopped one, until its memory is free.
    colours: (() => { const hermes = { cellId: "c22050", phase: "running", pid: 10, gpuMem: { 0: 4096 } };
      const at = sky(31948, 52.1, [RUN, hermes]); const s = CS.CellStop.taken(at, "c9427d2e2");
      const later = sky(31948, 10.5, [STOPPED, hermes]);
      const series = (node) => new M.MachineMap(node, { cells: scells }).held().map((h) => [h.server.cellId, h.series, !!h.freeing]);
      return { page: series(CS.CellStop.over(later, new Map([["c9427d2e2", s]]), how)), raw: series(later) }; })(),
    // What a stopping cell holds when its machine has freed it all, its process still reported: freed, not "not measured".
    freedWords: [size(view(T.tX)), (CS.CellStop.row(view(T.tX), "c9427d2e2") || {}).stopping],
    // A process's RAM goes with it: once it is gone, none is its, whatever a reading of the machine's RAM still says; while it is reported, what
    // the machine still uses of it.
    ramGone: [stop.ramLeft(sky(31948, 52.1, [STOPPED]), { gone: true, keepsRam }), stop.ramLeft(sky(31948, 52.1, [STOPPED]), { gone: false, keepsRam })],
    // A stopping cell whose stale reading still says it answers a request is stopping, not "41 t/s".
    doingSpeed: lgRows(new M.MachineMap(view(sky(31948, 10.5, [{ ...RUN, gpuMem: {}, requestsProcessing: 1, genTps: 41 }])), { cells: scells }))
      .find((r) => r.tId === "c9427d2e2")?.doing,
    blockTitle: new M.MachineMap(view(T.t2), { cells: scells }).lanes()[1].blocks.find((b) => b.cellId === "c9427d2e2")?.title,
    blockHtml: await (async () => { const P = await import("../static/js/ui-parts.js");
      return [P.Lane.block({ part: { value: 1, series: 2, freeing: true, title: "t", cellId: "x" }, width: 50 }), P.Lane.block({ part: { value: 1, series: 2, title: "t" }, width: 50 })]; })(),
    // The live patch: a running cell's piece reads as going in place the moment its stop is asked, the block kept.
    fill: (() => {
      const b = { dataset: { machinePick: "c9427d2e2" }, cls: new Set(), style: {}, title: "", setAttribute() {}, removeAttribute() {}, _inner: "" };
      b.classList = { toggle: (c, on) => (on ? b.cls.add(c) : b.cls.delete(c)) };
      Object.defineProperty(b, "innerHTML", { get: () => b._inner, set: (v) => { b._inner = v; } });
      const laneEl = { querySelector: () => null, querySelectorAll: (sel) => (sel === ".ui-lane-blk" ? [b] : []) };
      const root = { querySelectorAll: (sel) => (sel === ".ui-lane" ? [laneEl] : []) };
      const lane = (freeing) => ({ total: 32607, links: [], grips: [], blocks: [{ value: 31636, series: 1, cellId: "c9427d2e2", pick: "x", title: "t", ...(freeing ? { freeing } : {}) }] });
      M.MachineHeadLive.fill(root, [lane(false)], []);
      const before = b.cls.has("is-freeing");
      M.MachineHeadLive.fill(root, [lane(true)], []);
      return [before, b.cls.has("is-freeing")];
    })(),
    // Two stops at once: the band counts them, and names them in its hover; a start beside a stop is the one it names.
    bands: (() => { const two = sky(31948, 10.5, [{ cellId: "c22030", phase: "stopping" }, { cellId: "c22050", phase: "stopping" }]);
      const mixed = sky(31948, 10.5, [{ cellId: "c22030", phase: "stopping" }, { cellId: "c22050", phase: "loading" }]);
      return [band(two), band(mixed)]; })(),
  };
  // Issue #142 (the rest of #124): the scout reads the cards and their processes in one look, every 5 s, and a process frees its memory before
  // its card says so — on the live page (v2.1.16) Basalt's process said 6.3 GB ~3 s into its stop while its card still held 31.2, and the
  // map drew «other processes · 25.0 GB» beside «… · 6.3 GB»; InferSSD's said 22.2 while its card held 31.4 («other processes 9.2»), then
  // nothing while the card still held it all. And a process gone between two reads is one nvidia-smi cannot name: 25 GB of no name, no
  // cell's figure. Every lane as the map draws it with the owners the scout lists (topology-nodes.js gpuOutsideOwners reads `outside`).
  {
    const outsideOf = (g) => g.outside || [];
    const how142 = { ...how, owners: outsideOf };
    const card1 = (node, outside, card0 = []) => ({ ...node, gpus: [{ ...node.gpus[0], outside: card0 }, { ...node.gpus[1], outside }] });
    const lanes142 = (node) => look(new M.MachineMap(node, { cells: scells, owners: outsideOf }));
    const page142 = (node, s = stop) => CS.CellStop.over(node, new Map([[s.cellId, s.moved(node)]]), how142);
    const partial = sky(32051, 52.1, [{ ...RUN, gpuMem: { 1: 6451 } }]);
    const nameless = card1(sky(31948, 52.1, [{ ...RUN, gpuMem: {} }]), [{ name: "", engine: "", mib: 25600 }], [{ name: "", engine: "", mib: 300 }]);
    const python = card1(sky(31948, 52.1, [{ ...RUN, gpuMem: {} }]), [{ name: "python3", engine: "", mib: 25600 }]);
    const full = sky(32607, 52.1, [{ ...RUN, gpuMem: { 1: 6451 } }]);
    // A process nvidia-smi could not name stood on the card before the stop (a container's): it stays nobody's cell's after it, also once the
    // card has let part of the cell go and its process still says more.
    const before = card1(sky(31312, 52.1, [{ ...RUN, gpuMem: { 1: 29000 } }]), [{ name: "", engine: "", mib: 2048 }]);
    const beforeStop = CS.CellStop.taken(before, "c9427d2e2");
    const beforeLater = card1(sky(27312, 52.1, [{ ...RUN, gpuMem: { 1: 20000 } }]), [{ name: "", engine: "", mib: 2048 }]);
    // InferSSD on GPU 1, whole: asked at 0 s; ~2 s its process said 22.2 of the 31.1 its card held; ~7 s none, its card unchanged; ~9 s freed.
    const INFER = { cellId: "c7d71845e", phase: "running", pid: 11, gpuMem: { 1: 31846 }, ramBytes: 50.6 * GIB, slotConfig: { RUNNER: "inferssd" } };
    const I = { t0: sky(32150, 58.4, [INFER]), t2: sky(32150, 58.4, [{ ...INFER, gpuMem: { 1: 22729 } }]),
                t7: sky(32150, 58.4, [{ ...INFER, phase: "stopped", gpuMem: {} }]), t9: sky(304, 8.1, [{ ...INFER, phase: "stopped", gpuMem: {} }]) };
    const inferStop = CS.CellStop.taken(I.t0, "c7d71845e");
    // Two stops on one card, the first one's process still saying half of what it held: what no name is on is given once, its top-up first.
    const twoLive = (() => { const a = { cellId: "c22030", phase: "running", pid: 9, gpuMem: { 0: 8192 } }; const b = { cellId: "c22050", phase: "running", pid: 10, gpuMem: { 0: 8192 } };
      const at = sky(0, 20, [a, b], 1100 + 16384);
      const stops = new Map([["c22030", CS.CellStop.taken(at, "c22030")], ["c22050", CS.CellStop.taken(at, "c22050")]]);
      const after = sky(0, 20, [{ ...a, gpuMem: { 0: 4096 } }, { ...b, gpuMem: {} }], 1100 + 10240);
      return CS.CellStop.over(after, stops, how142).servers.map((s) => [s.cellId, s.gpuMem]); })();
    out.stopMemory.rest142 = {
      twoLive,
      partial: { raw: lanes142(partial)[1], page: lanes142(page142(partial))[1], row: rowOf(new M.MachineMap(page142(partial), { cells: scells })) },
      nameless: { raw: lanes142(nameless)[1], page: lanes142(page142(nameless))[1], outside: page142(nameless).gpus.map((g) => g.outside) },
      python: lanes142(page142(python))[1],
      full: lanes142(page142(full))[1],
      before: lanes142(page142(beforeLater, beforeStop))[1],
      infer: Object.fromEntries(Object.entries(I).map(([k, node]) => [k, { raw: lanes142(node)[1], page: lanes142(page142(node, inferStop))[1] }])),
      // No stop under way: a reading whose process says less than its card holds is the reading's own — nothing is moved.
      untouched: CS.CellStop.over(partial, new Map(), how142) === partial,
    };
  }
  // Issue #145 (the rest of #142): a report samples the card's processes before the cell's view (scout report.rs), and a stop that ends
  // between the two leaves the row with no pid while the list still names the process holding the cell's memory: the controller binds it
  // to no cell and lists it outside under its program's name. On the live page (v2.1.18) c22012's 2.3 GB on GPU 0 read «llama-server ·
  // 2.3 GB» for a second ~3.5 s into its stop, its own block back at ~4.4 s. The issue's timeline, second by second, raw and as the page
  // reads it; the hold lets go by its own rule (CellStopHold.until: the row let go AND the memory free), and the page then reads the reading.
  {
    const AUDIO = { key: "c22012", name: "LFM2.5-Audio", fullName: "LiquidAI/LFM2.5-Audio-1.5B-GGUF · Q8_0", runner: "llama.cpp",
                    fit: { how: "spread", family: "llama", fields: {} } };
    const acells = new Map([["c22012", AUDIO]]);
    const run12 = { cellId: "c22012", phase: "running", pid: 12, gpuMem: { 0: 2355 }, ramBytes: 3 * GIB, slotConfig: { RUNNER: "llama-server" } };
    const at12 = (card0, servers, outside0) => ({ id: "sky", role: "host", online: true, cpu: { ram: { totalGb: 125.5, usedGb: 20 } },
      gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: card0, ...(outside0 ? { outside: outside0 } : {}) },
             { index: 1, memoryTotalMiB: 32607, memoryUsedMiB: 0 }], servers });
    const outsideOf = (g) => g.outside || [];
    const how145 = { phase: (s) => M.MachineMap.phase(s), keepsRam: () => false, owners: outsideOf };
    // 0.35 s: asked, its figure live; 3.56 s: the row names no process, the card's list names it holding it all; 4.42 s: the list names it
    // no more, the card still holds it; 10.41 s: the card let go; 11.47 s: the scout dropped it, the hold lets go — «Stopped».
    const S = { s035: at12(2355, [run12]),
                s356: at12(2355, [{ ...run12, pid: 0, gpuMem: {} }], [{ name: "llama-server", engine: "", mib: 2355 }]),
                s442: at12(2355, [{ ...run12, pid: 0, gpuMem: {} }]),
                s1041: at12(0, [{ ...run12, pid: 0, gpuMem: {} }]),
                s1147: at12(0, [{ cellId: "c22012", phase: "stopped", slotConfig: { RUNNER: "llama-server" } }]) };
    const stop12 = CS.CellStop.taken(S.s035, "c22012");
    const view145 = (node) => { const s = stop12.moved(node);
      const gone = ["stopped", "error", "reserved", ""].includes(M.MachineMap.phase(CS.CellStop.row(node, "c22012")));
      return gone && s.freed(node, { gone }) ? CS.CellStop.over(node, new Map(), how145) : CS.CellStop.over(node, new Map([["c22012", s]]), how145); };
    const page145 = (node) => CS.CellStop.over(node, new Map([["c22012", stop12.moved(node)]]), how145);
    const look145 = (node) => new M.MachineMap(node, { cells: acells, owners: outsideOf }).lanes()[0].blocks.map((b) => [b.cellId || b.kind, b.name, b.figure, !!b.freeing]);
    const row145 = (node) => { const r = CS.CellStop.row(node, "c22012"); return r ? { phase: r.phase, gpuMem: r.gpuMem, stopping: r.stopping } : null; };
    out.stopMemory.rest145 = {
      timeline: Object.fromEntries(Object.entries(S).map(([k, node]) => [k, { raw: look145(node), page: look145(view145(node)),
        row: row145(view145(node)), outside: view145(node).gpus[0].outside ?? null }])),
      // negative: the row still names its process — the controller put only other pids outside, and a named one keeps its own piece.
      keepPid: (() => { const node = at12(2355, [{ ...run12, gpuMem: {} }], [{ name: "llama-server", engine: "", mib: 2355 }]);
        return { page: look145(page145(node)), outside: page145(node).gpus[0].outside }; })(),
      // negative: an engine's process is its engine's, never the cell's, even while the cell names no process.
      engine: (() => { const node = at12(2355 + 1024, [{ ...run12, pid: 0, gpuMem: {} }],
          [{ name: "Ollama", engine: "ollama", mib: 1024 }, { name: "llama-server", engine: "", mib: 2355 }]);
        return { page: look145(page145(node)), outside: page145(node).gpus[0].outside }; })(),
      // negative: the name was outside before the stop — somebody else's then, somebody else's now, the cell takes none of it.
      namedThen: (() => { const before = at12(4710, [run12], [{ name: "llama-server", engine: "", mib: 2355 }]);
        const s = CS.CellStop.taken(before, "c22012");
        const node = at12(4710, [{ ...run12, pid: 0, gpuMem: {} }], [{ name: "llama-server", engine: "", mib: 4710 }]);
        const v = CS.CellStop.over(node, new Map([["c22012", s]]), how145);
        return { page: look145(v), outside: v.gpus[0].outside }; })(),
      // Two unbound stops on one card, their processes one named owner: given once, in the order they were made, never drawn twice.
      twoUnbound: (() => { const a = { cellId: "c22030", phase: "running", pid: 9, gpuMem: { 0: 8192 } };
        const b = { cellId: "c22050", phase: "running", pid: 10, gpuMem: { 0: 8192 } };
        const at = at12(16384, [a, b]);
        const stops = new Map([["c22030", CS.CellStop.taken(at, "c22030")], ["c22050", CS.CellStop.taken(at, "c22050")]]);
        const after = at12(16384, [{ ...a, pid: 0, gpuMem: {} }, { ...b, pid: 0, gpuMem: {} }], [{ name: "llama-server", engine: "", mib: 16384 }]);
        const v = CS.CellStop.over(after, stops, how145);
        return { rows: v.servers.map((s) => [s.cellId, s.gpuMem]), outside: v.gpus[0].outside }; })(),
      // negative: the named process holds more than the cell held — the cell takes up to what it held, the rest stays the process's.
      moreThanHeld: (() => { const node = at12(2355 + 4096, [{ ...run12, pid: 0, gpuMem: {} }], [{ name: "llama-server", engine: "", mib: 2355 + 4096 }]);
        return { page: look145(page145(node)), outside: page145(node).gpus[0].outside }; })(),
      // No stop under way: the reading itself, the same object — a named process is its own.
      untouched: CS.CellStop.over(S.s356, new Map(), how145) === S.s356,
    };
  }
}
// Issue #138: a running InferSSD (the live page, v2.1.16) — its card 31.1 GB, its processes' RSS 50.6 GB, which its window says it holds, the
// machine's RAM 58.4 of 60.5. Its registry row says now that it keeps weights in RAM (keepsRam: its expert cache), so its RSS is its own piece
// of the RAM by the one rule of it (machine-plan.js CellRam); before, the lane drew all 58.4 as the system's and the list said 31.1. An RSS
// nobody said stays unknown and said — never a 0, never the system's.
{
  const PL = await import("../static/js/machine-plan.js");
  const inferFit = (keepsRam) => M.CellFit.facts({ how: "card", bytes: 31744 * 2 ** 20, planned: true, config: { ENV: "CUDA_VISIBLE_DEVICES=1" },
                                                   row: { keepsRam, oneCard: true, gpuOnly: true, vramPlan: { fixedMiB: 31744 } } });
  const icells = (keepsRam) => new Map([["c7d71845e", { key: "c7d71845e", name: "DeepSeek-V4.1-Flash", fullName: "mrfakename/DeepSeek-V4.1-Flash-1017-GGUF · Q8_0",
                                                      runner: "InferSSD", fit: inferFit(keepsRam) }]]);
  const sierra = (ramBytes) => ({ id: "sierra", role: "host", online: true, cpu: { ram: { totalGb: 60.5, usedGb: 58.4 } },
    gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 400 }, { index: 1, memoryTotalMiB: 32607, memoryUsedMiB: 32150 }],
    servers: [{ cellId: "c7d71845e", phase: "running", pid: 11, gpuMem: { 1: 31846 }, ramBytes, slotConfig: { RUNNER: "inferssd" } }] });
  const said = (keepsRam, ramBytes) => {
    const node = sierra(ramBytes);
    const map = new M.MachineMap(node, { cells: icells(keepsRam) });
    const ramLane = map.lanes()[2];
    const row = lgRows(map).find((r) => r.tId === "c7d71845e");
    return { ram: ramLane.blocks.map((b) => [b.cellId || b.kind, Math.round(b.value * 10) / 10, b.figure, b.kind ?? null]), title: ramLane.blocks[0]?.title, foot: ramLane.foot,
             row: [row.figure, row.where, row.doing], words: map.memoryWords(node.servers[0]) };
  };
  // Issue #144: a stopped InferSSD, as the live page laid it before its start — «≈31.0 GB · fits on GPU 1», nothing on the RAM lane, while the
  // assembly took 50 of the 51.4 GB free. Its registry row says the rule its launcher takes the RAM by (ramPlan: the free RAM less 512 MiB,
  // refused when that leaves no more than 512), and the place, the estimate, the size words and the RAM lane say it.
  {
    const LS = await import("../static/js/launch-path-state.js");
    const name = "mrfakename/DeepSeek-V4.1-Flash-1017-GGUF · Q8_0";
    const row = (ramPlan) => ({ keepsRam: true, oneCard: true, gpuOnly: true, vramPlan: { fixedMiB: 31744 }, ...(ramPlan ? { ramPlan } : {}) });
    const RULE = { takesFree: true, reserveMiB: 512, floorMiB: 512 };
    const cellsOf = (r) => new Map([["c7d71845e", { key: "c7d71845e", name: "DeepSeek-V4.1-Flash", fullName: name, runner: "InferSSD",
      fit: M.CellFit.facts({ how: "card", bytes: 31744 * 2 ** 20, planned: true, config: { ENV: "CUDA_VISIBLE_DEVICES=1" }, row: r }) }]]);
    const stopped = (usedGb) => ({ id: "sierra", role: "host", online: true, cpu: { ram: { totalGb: 60.5, usedGb } },
      gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 400 }, { index: 1, memoryTotalMiB: 32607, memoryUsedMiB: 400 }],
      servers: [{ cellId: "c7d71845e", phase: "stopped", slotConfig: { RUNNER: "inferssd" } }] });
    const r1 = (x) => (x === null || x === undefined ? x : Math.round(x * 10) / 10);
    const laid = (usedGb, r = row(RULE)) => {
      const node = stopped(usedGb);
      const map = new M.MachineMap(node, { cells: cellsOf(r), chosen: "c7d71845e" });
      const server = node.servers[0];
      const place = map.fit(server);
      const ramLane = map.lanes()[2];
      return { place: { verdict: place.verdict, cards: place.cards.map((c) => [c.index, r1(c.gb)]), ramGb: r1(place.ramGb), needGb: r1(place.needGb),
                        rule: place.ramRule ? r1(place.ramRule.reserveGb) : null, short: place.ramShort ? [r1(place.ramShort.freeGb), r1(place.ramShort.needGb)] : null,
                        unknown: !!place.ramUnknown },
               estimate: new LS.PlaceEstimate(place, { unweighed: map.ramUnweighed("c7d71845e"), gb: (v) => M.MachineMap.gb(v) }).words(),
               size: map.sizeWords(server), verdict: map.benchVerdict(server).words,
               ramLane: [ramLane.blocks.filter((b) => b.ghostOf).map((b) => [b.kind, r1(b.value), b.short]), ramLane.free, ramLane.foot], ramTitle: ramLane.freeTitle };
    };
    out.inferEstimate = { free: laid(9.1), short: laid(59.6), edge: laid(59.5), over: laid(59.4), blind: laid(null),
                          // negative: a one-card runner whose row says no rule of its RAM — PersonaPlex's, Basalt's.
                          plain: laid(9.1, { oneCard: true, vramPlan: { fixedMiB: 31744 } }), resident: laid(9.1, row(null)) };
  }
  const CASES = [
    // The one rule, case by case: on no card its RSS; on a card only for a runner that keeps weights in RAM; an RSS nobody said is no 0; a stop
    // says it itself — the RAM it held when asked (stopping.places), what is left of it (0 once freed) — whatever its cards let go.
    { gpuMem: {}, ramBytes: 3 * GIB },
    { gpuMem: { 0: 600 }, ramBytes: 9 * GIB },
    { gpuMem: { 1: 31846 }, ramBytes: 50.6 * GIB, keeps: true },
    { gpuMem: { 1: 31846 }, ramBytes: null, keeps: true },
    { gpuMem: {}, ramBytes: null },
    { gpuMem: { 1: 31636 }, ramBytes: 0, keeps: true, stopping: { places: [{ cardIndex: "1", ram: false }, { ram: true }] } },
    { gpuMem: {}, ramBytes: null, stopping: { places: [{ cardIndex: "0", ram: false }] } },
    // Issue #175: the same card cell whose runner keeps no weights there — `of` still gives it no piece a plan may count on, the lane gives it
    // its RSS, hatched: it is this cell's memory, it is not its weights.
    { gpuMem: { 1: 31846 }, ramBytes: 50.6 * GIB },
  ];
  out.inferRam = {
    kept: said(true, 50.6 * GIB), mapped: said(false, 50.6 * GIB), unsaid: said(true, null), zero: said(true, 0),
    rule: CASES.map((row) => PL.CellRam.of(row, (s) => !!s.keeps)),
    lane: CASES.map((row) => PL.CellRam.lane(row, (s) => !!s.keeps)),
  };
}
// Issue #105: a machine read from the controller's file waits for its first report — its lanes say so, and none of their figures stands for one.
{
  const waits = { role: "host", waiting: true, online: false, gpus: [{ index: 0, name: "RTX 5090", memoryTotalMiB: 32607 }],
                  cpu: { ram: { totalGb: 60.5 } }, servers: [cell(22020, "running")] };
  out.waitingLanes = new M.MachineMap(waits).lanes().map((lane) => [lane.label, lane.free, lane.foot, lane.attrs,
                                                                     lane.metrics.map((m) => m.word ?? null), lane.blocks.length]);
}

const band = (node) => new M.MachineBand(node, { age: () => "7 min" });
// The same machine once its warming cell has loaded: every cell that runs, runs.
const GOOD = { ...NODE, servers: NODE.servers.map((s) => (s.phase === "warming" ? { ...s, phase: "running" } : s)) };
const said = (b) => [b.tone(), b.title(), b.sub()];
out.band = {
  good: said(band(GOOD)),
  warming: said(band(NODE)),
  silent: said(band({ ...NODE, online: false })),
  // Issue #105: a machine read from the controller's file waits for its first report since the start — no silent one, and its cells unknown.
  waiting: [...said(band({ ...NODE, online: false, waiting: true })), band({ ...NODE, online: false, waiting: true }).html().includes('data-t-state="waiting"')],
  coming: said(band({ ...NODE, servers: [cell(1, "downloading"), cell(2, "running")] })),
  // 1.3.657: one cell on its way is named, by the head's own name of a cell; two are counted.
  named: new M.MachineHead({ ...NODE, servers: [cell(22020, "downloading"), cell(22001, "running")] }, { cells: CELLS }).band.title(),
  two: said(band({ ...NODE, servers: [cell(1, "downloading"), cell(3, "loading"), cell(2, "running")] })),
  idle: said(band({ ...NODE, servers: [cell(1, "stopped"), cell(2, "reserved")] })),
  empty: [band({ ...NODE, servers: [cell(2, "reserved")] }).title(), band({ ...NODE, servers: [] }).title()],
  controller: band({ ...NODE, role: "controller", online: false }).tone(),
  html: band(GOOD).html(),
  busyHtml: band({ ...NODE, servers: [cell(1, "downloading")] }).html(),
};
// Issue #97: from a Start until the cell runs the head said nothing — the band was a hidden anchor while a cell was on its way. It is drawn
// now: one cell named, its name in an element the head cuts (a long name wrapped the head, 2026-11-10), the words whole in its hover; several
// counted, their names in the hover; no hover in any other tone.
{
  const LONG = "Shockem/Qwen3.8-Flash-Next-UD-IQ3_XXS-Q8PLE-Basalt <x> · IQ3_XXS";
  const oneHead = new M.MachineHead({ ...NODE, servers: [cell(22060, "loading"), cell(22001, "running")] },
                                    { cells: new Map([["c22060", { key: "c22060", name: "Qwen3.8", fullName: LONG }]]) });
  out.bandBusy = {
    one: oneHead.band.html(), oneTitle: oneHead.band.title(), oneHover: oneHead.band.hover(),
    two: band({ ...NODE, servers: [cell(1, "downloading"), cell(3, "loading"), cell(2, "running")] }).html(),
    starting: band({ ...NODE, servers: [cell(1, "starting")] }).html(),
    quiet: [band(GOOD).hover(), band(GOOD).titleHtml(), band({ ...NODE, servers: [cell(1, "stopped")] }).html(), band({ ...NODE, online: false }).hover()],
  };
}
// The cells in error beside the band (issue #95: "Assemblies running: 1 of 51" said nothing of them): how many, a press leading to the next one, an
// empty anchor while none is; in the head between the band and the "⋯", there while a cell is on its way too; written again by the live patch
// only when what it says changed.
const ERR = { ...NODE, servers: [cell(22001, "running", { ramBytes: GIB }), cell(22031, "error"), cell(22007, "stopped"), cell(22040, "error"),
                                 cell(22014, "reserved"), cell(22050, "error")] };
const ERR_CELLS = new Map([["c22031", { key: "c22031", name: "Qwen <3>" }], ["c22040", { key: "c22040", name: "gemma" }]]);
{
  const of = (chosen) => new M.MachineBand(ERR, { chosen });
  out.bandErrors = {
    failed: of("").counts().failed.map((s) => s.cellId), cells: of("").counts().cells, title: of("").title(), tone: of("").tone(),
    next: ["", "c22031", "c22040", "c22050", "c22001", "nope"].map((chosen) => of(chosen).errorNext()),
    key: of("c22031").errorsKey(), html: of("").errorsHtml(),
    none: [band(GOOD).errorsHtml(), band(GOOD).errorsKey(), band(GOOD).errorNext()],
    head: new M.MachineHead(ERR, { cells: ERR_CELLS, chosen: "c22040" }).html(),
    busyHead: new M.MachineHead({ ...ERR, servers: [...ERR.servers, cell(22060, "loading")] }, { cells: ERR_CELLS }).html(),
    silent: new M.MachineBand({ ...ERR, online: false }).errorsKey(),
  };
}

const head = new M.MachineHead(GOOD, { owners, age: () => "7 min", oldScout: '<span class="node-scout-old">⟦warn⟧ old</span>',
                                       cells: CELLS, chosen: "c22020" });
out.head = { html: head.html(), facts: head.facts(), factsRelease: new M.MachineHead({ ...GOOD, scoutCommit: "33dbf22e" }).facts(),
             menu: head.menu(), addGone: typeof head.addButton !== "function", hardwareGone: typeof head.hardwareLink !== "function" };
out.noScoutMenu = new M.MachineHead({ ...NODE, role: "controller", powerSchedule: {} }).menu();

// The hottest sensor in the passport (issue #359): the machine's own page asks the same class the board's glance card asks, so its words, its
// colours and its dimness are the class's (scripts/test_js_machine_heat.py pins those). An id of its own per case: the colours are held per
// machine between drawings (HeatTones), and a pin must not read what a pin before it left there.
const heatCase = (id, more) => new M.MachineHead({ ...GOOD, id, lastSeen: Math.floor(Date.now() / 1000),
  temperatures: [{ sensor: "k10temp@0000:00:18.3", part: "processor", tempC: 75.5 }, { sensor: "nvme@nvme0", part: "disk", tempC: 49.9 }],
  ...more });
const MH = await import("../static/js/machine-heat.js");
out.heat = {
  reading: heatCase("box-heat-reading").heatHtml(),
  stale: heatCase("box-heat-stale", { lastSeen: undefined }).heatHtml(),   // no time of report: not fresh either
  none: heatCase("box-heat-none", { temperatures: [], temperaturesUnread: "no-sensors" }).heatHtml(),
  unread: heatCase("box-heat-unread", { temperatures: [], temperaturesUnread: "root-only" }).heatHtml(),
  unexplained: heatCase("box-heat-unexplained", { temperatures: [] }).heatHtml(),
  silent: heatCase("box-heat-silent", { temperatures: undefined }).heatHtml(),
  waiting: heatCase("box-heat-waiting", { waiting: true }).heatHtml(),
  warn: heatCase("box-heat-warn", { temperatures: [{ sensor: "k10temp@0", part: "processor", tempC: 88 }] }).heatHtml(),
  bad: heatCase("box-heat-bad", { temperatures: [{ sensor: "k10temp@0", part: "processor", tempC: 93 }] }).heatHtml(),
  head: heatCase("box-heat-head").html(),
  key: MH.MachineHeat.of(heatCase("box-heat-key").node).key(),
};

// The choice, on a page of stand-ins: blocks and rows' last lines that say what was written to them.
const pick = new M.MachinePick();
// A cell is chosen by its name; the number it was known by, or the port of its run, chooses nothing.
out.choose = [pick.choose("c22020"), pick.chosen("c22020"), pick.choose("c22020"), pick.chosen("c22020"), pick.choose("c22001"), pick.chosen(""),
              pick.chosen(22001), pick.chosen("22001"), (pick.know("x"), pick.cells.size), (pick.know(CELLS), pick.cells.size)];
const el = (dataset) => {
  const e = { dataset, on: new Set(), attrs: {}, hidden: false, setAttribute(k, v) { this.attrs[k] = v; } };
  e.classList = { toggle: (c, on) => (on ? e.on.add(c) : e.on.delete(c)) };
  return e;
};
const blocks = ["c22020", "c22001", "c22001"].map((p) => el({ machinePick: p }));
const panels = ["c22020", "c22001"].map((p) => el({ machinePanel: p }));
const page = { querySelectorAll: (sel) => (sel === "[data-machine-pick]" ? blocks : sel === "[data-machine-panel]" ? panels : []) };
const seen = () => ({ on: blocks.map((b) => [b.on.has("is-on"), b.attrs["aria-pressed"]]), shown: panels.filter((p) => !p.hidden).map((p) => p.dataset.machinePanel) });
pick.cellId = "";
pick.choose("c22001"); pick.show(page); out.show = { one: seen() };
pick.choose("c22001"); pick.show(page); out.show.letGo = seen();
pick.choose("c22007"); pick.show(page); out.show.stale = seen();
// A cell's row is no button: it is ringed with the chip of its name, and only the chip says it is pressed. The list of models hears of each choice shown.
{
  const rowLike = { ...el({ machinePick: "c22001", t: "machine-model-launch" }), hasAttribute: () => false };
  rowLike.classList = { toggle: (c, on) => (on ? rowLike.on.add(c) : rowLike.on.delete(c)) };
  rowLike.setAttribute = (k, v) => { rowLike.attrs[k] = v; };
  const portLike = { ...el({ machinePick: "c22001", t: "machine-model-cell" }), hasAttribute: () => true };
  portLike.classList = { toggle: (c, on) => (on ? portLike.on.add(c) : portLike.on.delete(c)) };
  portLike.setAttribute = (k, v) => { portLike.attrs[k] = v; };
  const heard = [];
  const rp = new M.MachinePick();
  rp.listed = (root) => heard.push(root.name);
  rp.cellId = "c22001";
  rp.show({ name: "the page", querySelectorAll: (sel) => (sel === "[data-machine-pick]" ? [rowLike, portLike] : []) });
  out.show.row = { row: [rowLike.on.has("is-on"), rowLike.attrs["aria-pressed"] ?? null], chip: [portLike.on.has("is-on"), portLike.attrs["aria-pressed"]], heard };
}
// Bound on a document: a click on a block chooses, and shows the choice — or draws the board when the cell's window is not in it.
const listeners = [];
let redraws = 0;
const slots = new Set(["c22020"]);
const focused = [];
const doc = {
  addEventListener: (type, fn) => listeners.push([type, fn]),
  querySelector: (sel) => {
    if ([...slots].some((k) => sel === `.fold-slot[data-fold-key="${k}"]`)) return {};
    const m = sel.match(/^\[data-t="([^"]+)"\]\[data-machine-pick="([^"]+)"\]$/);
    return m ? { focus: () => focused.push(`${m[1]}:${m[2]}`) } : null;
  },
  querySelectorAll: () => [],
};
const bound = new M.MachinePick();
bound.know(CELLS);
bound.bind(doc, { redraw: () => { redraws += 1; } });
bound.bind(doc, { redraw: () => { redraws += 100; } });
const click = (cellId, hook = "machine-map-block") => listeners.forEach(([, fn]) => fn({ target: { closest: (sel) => (sel === "[data-machine-pick]" && cellId
  ? { dataset: { machinePick: cellId, t: hook } } : null) }, preventDefault() {} }));
click("c22020"); const afterShown = [bound.cellId, redraws];
click("c22001"); const afterHidden = [bound.cellId, redraws, [...focused]];
click("c22010"); const afterFull = [bound.cellId, redraws];
click(null); const afterMiss = [bound.cellId, redraws];
out.bind = { listeners: listeners.length, afterShown, afterHidden, afterFull, afterMiss };
{
  const charts = [], chartListeners = [];
  const cp = new M.MachinePick();
  cp.bind({ addEventListener: (type, fn) => { if (type === "click") chartListeners.push(fn); }, querySelector: () => null, querySelectorAll: () => [] }, { openChart: (key) => charts.push(key) });
  chartListeners[0]({ preventDefault() {}, target: { closest: (sel) => (sel === "[data-machine-chart]" || sel === "[data-machine-pick]" ? { dataset: { machineChart: "node:h:gpu", machinePick: "c22020" } } : null) } });
  out.chartClick = [charts, cp.cellId];
}
{
  const owned = (owner) => { const e = { dataset: { laneOwner: owner }, on: new Set() }; e.classList = { toggle: (c, on) => (on ? e.on.add(c) : e.on.delete(c)) }; return e; };
  // A chosen cell's line is drawn, without a drawing of the board.
  const lines = ["c22020", "c22001"].map(owned);
  const sp = new M.MachinePick();
  sp.cellId = "c22001";
  sp.show({ querySelectorAll: (sel) => (sel === "i[data-lane-owner]" ? lines : []) });
  out.shownLines = lines.map((e) => e.on.has("is-shown"));
}
// The chosen cell's row is brought into sight, by as little as it takes; letting the cell go brings nothing.
{
  const asked = [];
  const rowDoc = { querySelector: (sel) => (sel === '[data-machine-more="c22020"]' ? { scrollIntoView: (how) => asked.push(how) } : null) };
  bound.bringRow(rowDoc, "c22020");
  bound.bringRow(rowDoc, "");
  bound.bringRow({}, "c22020");
  out.bind.brought = asked;
}
// In the list beside the rack, which scrolls inside its frame (2026-11-08): the row first — the list scrolls to it — and its open part moved
// with it, then the open part; a scroll heard on its way down moves the open part when it is the list's, and nothing else's.
{
  const order = [];
  const list = { scrollTop: 0, props: {}, matches: (q) => q === "[data-machine-legend]", style: { setProperty(k, v) { list.props[k] = v; } },
                 querySelector: (sel) => (sel === '[data-machine-pick="c22020"]' ? { scrollIntoView: () => { list.scrollTop = 40; order.push("row"); } } : null) };
  const more = { scrollIntoView: () => order.push(["more", list.props["--legend-scroll"] ?? null]) };
  bound.bringRow({ querySelector: (sel) => (sel === "[data-machine-legend]" ? list : sel === '[data-machine-more="c22020"]' ? more : null) }, "c22020");
  const scrolls = listeners.filter(([type]) => type === "scroll").map(([, fn]) => fn);
  list.scrollTop = 64;
  scrolls.forEach((fn) => fn({ target: list }));
  const pane = { scrollTop: 90, props: {}, matches: () => false, style: { setProperty(k, v) { pane.props[k] = v; } } };
  scrolls.forEach((fn) => fn({ target: pane }));
  scrolls.forEach((fn) => fn({ target: null }));
  out.bind.listBrought = { order, scrolled: list.props["--legend-scroll"] ?? null, pane: pane.props, scrollListeners: scrolls.length };
}

// The live patch, on elements that say what was written to them.
class El {
  constructor(attrs = {}) { this.dataset = attrs; this.writes = []; this.kids = {}; this._inner = ""; this._outer = null; this._text = ""; }
  get innerHTML() { return this._inner; }
  // The text of what was written, as the browser reads it back: tags gone, entities decoded.
  set innerHTML(v) {
    this._inner = v;
    this._text = String(v).replace(/<[^>]*>/g, "").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, "&");
    this.writes.push("inner");
  }
  get outerHTML() { return this._outer; }
  set outerHTML(v) { this._outer = v; this.writes.push("outer"); }
  get textContent() { return this._text; }
  set textContent(v) { this._text = v; this.writes.push("text"); }
  querySelector(sel) { return this.kids[sel] || null; }
}
const live = new M.MachineHeadLive();
{
  const overlay = new El();
  const lane = new El();
  lane.kids[".ui-lane-overlay"] = overlay;
  const root = { querySelectorAll: (sel) => (sel === ".ui-lane" ? [new El(), lane] : []) };
  const fill = (memory) => M.MachineHeadLive.fill(root, ramCeilingHead(memory).map.lanes(), []);
  fill(scopeReport(36, 40, 44));
  const before = overlay.innerHTML;
  fill(scopeReport(38, 41, 44));
  const changed = overlay.innerHTML;
  fill(scopeReport(38, 41, 44));
  const writes = overlay.writes.length;
  fill(undefined);
  out.liveRamCeilings = { before, changed, writes, gone: overlay.innerHTML, after: overlay.writes.length };
}
const lanesEl = new El();
const bandEl = new El({ tState: "good" });
const titleEl = new El();
titleEl._text = "old title";
bandEl.kids[".ui-band-title"] = titleEl;
const rowSize = new El();
rowSize._text = "9.9 GiB on the cards";
const factsEl = new El();
factsEl._text = "host · linux · 10.0.0.5 · scout an-old-release";
// Its hover (issue #117: the head's one line may cut the facts, and the hover says them whole), its writes counted apart from the words'.
factsEl.titleWrites = 0;
Object.defineProperty(factsEl, "title", { get() { return this._title ?? "host · linux · 10.0.0.5 · scout an-old-release"; }, set(v) { this._title = v; this.titleWrites++; } });
const root = { querySelector: (sel) => ({ "[data-machine-map]": lanesEl, "[data-machine-band]": bandEl, ".ui-win-facts": factsEl })[sel] || null,
               querySelectorAll: (sel) => (sel === '[data-machine-bench-size="c22020"]' ? [rowSize] : []) };
live.patch(root, head);
live.patch(root, head);
// Copies, not the live arrays: the next patch writes to the same ones.
out.live = { mapWrites: lanesEl.writes.length, bandWrites: [...bandEl.writes], title: titleEl.textContent, rowSize: rowSize.textContent,
             rowSizeWrites: rowSize.writes.length, facts: factsEl.textContent, factsWrites: factsEl.writes.length, factsHover: [factsEl.title, factsEl.titleWrites] };
bandEl.dataset.tState = "idle";
live.patch(root, head);
out.live.toneChange = [...bandEl.writes];
out.live.empty = (() => { try { live.patch({ querySelector: () => null }, head); return "quiet"; } catch (e) { return String(e); } })();
// Issue #676. What the patch writes stands over the path of an assembly — the count of errors, the band's tone and words —, so the builder is asked last, once,
// whether the path is whole in the window: what was written to the band and to its title by then.
{
  const { MACHINE_BUILD } = await import("../static/js/machine-build.js");
  const patched = (tState) => {
    const band = tState && new El({ tState }), title = new El(), asked = [];
    if (band) band.kids[".ui-band-title"] = title;
    MACHINE_BUILD.keepPath = () => asked.push([band ? band.writes.length : 0, title.writes.length]);
    try { new M.MachineHeadLive().patch({ querySelector: (sel) => (sel === "[data-machine-band]" ? band : null), querySelectorAll: () => [] }, head); } finally { delete MACHINE_BUILD.keepPath; }
    return asked;
  };
  out.live.kept = [patched(head.band.state()), patched("another"), patched("")];
}
// The count of cells in error, patched: written whole when what it says changed, left alone when not — the element the browser puts in its place
// carries the new word, as the drawn HTML says it — and back to the empty anchor when no cell is in error any more.
{
  const errorsHead = new M.MachineHead(ERR, { cells: ERR_CELLS });
  const errorsEl = new El({ machineBandErrors: "" });
  const errorsBand = new El({ tState: errorsHead.band.tone() });
  errorsBand.kids[".ui-band-title"] = new El();
  const errorsRoot = { querySelector: (sel) => ({ "[data-machine-band-errors]": errorsEl, "[data-machine-band]": errorsBand })[sel] || null, querySelectorAll: () => [] };
  const errorsLive = new M.MachineHeadLive();
  out.countFocus = 0;
  errorsRoot.ownerDocument = {activeElement: errorsEl};
  errorsEl.focus = ({preventScroll}) => { if (preventScroll) out.countFocus++; };
  errorsLive.patch(errorsRoot, errorsHead);
  const first = [...errorsEl.writes];
  const written = errorsEl.outerHTML;
  errorsEl.dataset.machineBandErrors = /data-machine-band-errors="([^"]*)"/.exec(written)?.[1].replaceAll("&lt;", "<").replaceAll("&gt;", ">") ?? "?";
  errorsLive.patch(errorsRoot, errorsHead);
  const again = errorsEl.writes.length;
  errorsLive.patch(errorsRoot, new M.MachineHead(GOOD, { cells: CELLS }));
  out.errorsLive = { first, written, again, gone: errorsEl.outerHTML, writes: errorsEl.writes.length, bandWrites: errorsBand.writes.filter((w) => w === "outer").length };
}
// Issue #97, the live patch while a cell is on its way: the words compared by their text and written as their markup — the one cell's name in
// its element — the hover set with them; the same words on the next tick write nothing; two on their way are counted and the hover names them.
{
  const named = (name) => new M.MachineHead({ ...NODE, servers: [cell(22060, "loading"), cell(22001, "running")] },
                                            { cells: new Map([["c22060", { key: "c22060", name: "Qwen", fullName: name }]]) });
  const busyEl = new El({ tState: "busy" });
  const busyTitle = new El();
  busyTitle._text = "Starting old · running 1 of 2";
  busyEl.kids[".ui-band-title"] = busyTitle;
  busyEl.attrs = { title: "Starting old · running 1 of 2" };
  busyEl.getAttribute = (k) => busyEl.attrs[k] ?? null;
  busyEl.setAttribute = (k, v) => { busyEl.attrs[k] = v; busyEl.writes.push(`attr:${k}`); };
  busyEl.removeAttribute = (k) => { delete busyEl.attrs[k]; busyEl.writes.push(`rm:${k}`); };
  const busyRoot = { querySelector: (sel) => ({ "[data-machine-band]": busyEl })[sel] || null, querySelectorAll: () => [] };
  const busyLive = new M.MachineHeadLive();
  busyLive.patch(busyRoot, named("Shockem/Qwen3.8 <x> · IQ3_XXS"));
  const first = { inner: busyTitle._inner, text: busyTitle.textContent, hover: busyEl.attrs.title, writes: [...busyTitle.writes], band: [...busyEl.writes] };
  busyLive.patch(busyRoot, named("Shockem/Qwen3.8 <x> · IQ3_XXS"));
  const again = [busyTitle.writes.length, busyEl.writes.length];
  busyLive.patch(busyRoot, new M.MachineHead({ ...NODE, servers: [cell(22060, "loading"), cell(22061, "starting"), cell(22001, "running")] }, { cells: new Map() }));
  out.bandBusyLive = { first, again, two: { inner: busyTitle._inner, hover: busyEl.attrs.title } };
  // A machine waiting for its first report (issue #105) is drawn in the idle tone and marked "waiting": the patch compares that mark, not the
  // tone, so the band is not written whole on every tick.
  const waitEl = new El({ tState: "waiting" });
  waitEl.kids[".ui-band-title"] = new El();
  waitEl.kids[".ui-band-title"]._text = en.nodeScoutWaiting;
  const waitRoot = { querySelector: (sel) => ({ "[data-machine-band]": waitEl })[sel] || null, querySelectorAll: () => [] };
  new M.MachineHeadLive().patch(waitRoot, new M.MachineHead({ ...NODE, online: false, waiting: true }, { cells: new Map() }));
  out.bandBusyLive.waiting = [waitEl.writes.length, waitEl.kids[".ui-band-title"].writes.length];
}

// The lanes drawn as the page has them — each block an element that says what was written to it — patched by a head whose figures
// moved (the RAM's use), and by heads whose blocks changed (a cell began to hold memory; a cell got measured).
const UP = await import("../static/js/ui-parts.js");
const {RackGauge} = await import("../static/js/rack-gauge.js");
const drawn = (h) => {
  const writes = { map: 0, inner: 0 };
  const lanes = h.map.lanes().map(RackGauge.display).map((lane) => {
    const blocks = (UP.Meter.cut(lane.total, lane.blocks) || []).map(({ part, width, share }) => {
      const b = { dataset: part.cellId ? { machinePick: part.cellId } : {}, cls: new Set([`ui-lane-blk--${part.kind || "s"}`]), attrs: {},
                  style: { width: `${width}%` }, title: UP.Lane.hover(part, share), _inner: UP.Lane.inner(part, width, lane.rack ? lane.rack.bar : null, share) };
      if (part.on) b.cls.add("is-on");
      b.classList = { contains: (c) => b.cls.has(c), toggle: (c, on) => (on ? b.cls.add(c) : b.cls.delete(c)) };
      b.setAttribute = (k, v) => { b.attrs[k] = v; };
      b.removeAttribute = (k) => { delete b.attrs[k]; };
      Object.defineProperty(b, "innerHTML", { get: () => b._inner, set: (v) => { b._inner = v; writes.inner += 1; } });
      return b;
    });
    const bar = lane.total ? { querySelectorAll: () => blocks } : null;
    const free = { textContent: lane.free, title: lane.freeTitle }, side = { textContent: lane.side };
    const leads = (lane.links || []).filter((l) => l.here).map(() => { const props = {}; return { props, style: { setProperty: (k, v) => { props[k] = v; } } }; });
    const attrs = Object.fromEntries([...lane.attrs.matchAll(/(data-machine-\w+)="(\w*)"/g)].map((m) => [m[1], m[2]]));
    return { blocks, leads, attrs, setAttribute: (k, v) => { attrs[k] = v; }, removeAttribute: (k) => { delete attrs[k]; },
             querySelector: (sel) => ({ ".ui-lane-bar": bar, ".ui-lane-free": free, ".ui-lane-side": side,
                                        "[data-lane-caption-key]": { dataset: { laneCaptionKey: UP.Lane.captionKey(lane) } },
                                        "[data-lane-say-key]": { dataset: { laneSayKey: UP.Lane.sayKey(lane) } } })[sel] || null,
             querySelectorAll: (sel) => (sel === ".ui-lane-blk" ? blocks : sel === ".ui-lane-lead" ? leads : []), free };
  });
  // The list beside the lanes, as drawn: a row per cell and per other holder. It has no head row since issue #92 (a figure says its unit after its name).
  const part = (value) => { const e = { writes: 0, _v: String(value) }; Object.defineProperty(e, "textContent", { get: () => e._v, set: (v) => { e._v = v; e.writes += 1; } }); return e; };
  // An element of a row's class that names no data-t is no row of data — the head row was one until issue #92: the patch must not write the first row's figure into it.
  const heads = { dataset: {}, cls: new Set(), attrs: {}, title: "", figure: part(""), where: part(""), doing: part("") };
  heads.querySelector = (sel) => (sel === ".ui-legend-figure" ? heads.figure : sel === ".ui-legend-where" ? heads.where : sel === ".ui-legend-doing" ? heads.doing : null);
  // The removed placement/activity columns are sentinels: no live patch may write them.
  // Only rows are rows: a group's caption and a group's words stand in the list as no row of data (RackLegend), and the patch writes none of them.
  const rows = [heads, ...lg(h.map).filter((r) => r.t).map((r) => {
    const figure = part(r.figure), where = part(r.where), doing = part(r.doing);
    const row = { dataset: { t: r.t, tId: r.tId, laneOwner: r.owner }, title: r.title, attrs: {}, cls: new Set(r.on ? ["is-on"] : []), figure, where, doing,
                  querySelector: (sel) => (sel === ".ui-legend-figure" ? figure : sel === ".ui-legend-where" ? where : sel === ".ui-legend-doing" ? doing : null), setAttribute: (k, v) => { row.attrs[k] = v; },
                  removeAttribute: (k) => { delete row.attrs[k]; } };
    row.classList = { toggle: (c, on) => (on ? row.cls.add(c) : row.cls.delete(c)) };
    if (r.call) {
      const line = part(r.call.words);
      line.cls = new Set(r.call.on ? ["is-on"] : []);
      line.attrs = {};
      line.classList = { toggle: (c, on) => (on ? line.cls.add(c) : line.cls.delete(c)) };
      line.setAttribute = (k, v) => { line.attrs[k] = v; };
      line.removeAttribute = (k) => { delete line.attrs[k]; };
      row.parentElement = { line, querySelector: (sel) => (sel === ".ui-legend-call" ? line : null) };
    }
    return row;
  })];
  const map = { writes, lanes, rows, heads, querySelectorAll: (sel) => (sel === ".ui-lane" ? lanes : sel === ".ui-legend-row" ? rows : []) };
  Object.defineProperty(map, "innerHTML", { get: () => "", set: () => { writes.map += 1; } });
  return map;
};
// The page's two parts as the live patch finds them on a real machine page: the column of lanes, written whole only when its shape changed,
// and the list beside them. A column written whole is drawn again from the head of that moment, as the browser would. `whole` counts those
// writes, `marks` reads each lane's [may it take what is in hand, the ring under the pointer].
const rackPage = (headNow) => {
  const h = headNow();
  const map = drawn(h);
  const whole = { lanes: 0 };
  const box = { querySelectorAll: (sel) => map.querySelectorAll(sel),
                set innerHTML(v) { whole.lanes += 1; map.lanes.splice(0, map.lanes.length, ...drawn(headNow()).lanes); } };
  const items = lg(h.map).map((row) => ({ dataset: { legendKey: UP.RackLegend.keyOf(row) } }));
  const list = { querySelectorAll: (sel) => (sel === "[data-legend-key]" ? items : []) };
  map.querySelector = (sel) => ({ ".machine-rack-lanes": box, "[data-machine-legend]": list })[sel] || null;
  return { root: { querySelector: (sel) => (sel === "[data-machine-map]" ? map : null) }, whole,
           marks: () => map.lanes.map((l) => [l.attrs["data-machine-target"] ?? "", l.attrs["data-machine-drop"] ?? ""]) };
};
const headOf = (node) => new M.MachineHead(node, { owners, cells: CELLS, chosen: "c22020" });
const page1 = drawn(head);
const freeTitleDrawn = page1.lanes[2].free.title;
const hatchedDrawn = page1.lanes[2].blocks.find((b) => b.dataset.machinePick === "c22020")?.style.width;
const live2 = new M.MachineHeadLive();
const at = { querySelector: (sel) => (sel === "[data-machine-map]" ? page1 : null) };
live2.patch(at, head);
const first = { ...page1.writes };
const moved = headOf({ ...GOOD, cpu: { ...GOOD.cpu, ram: { totalGb: 60.5, usedGb: 9.0 } } });
live2.patch(at, moved);
const ram = page1.lanes[2];
const ringed = () => page1.lanes[0].blocks.filter((b) => b.cls.has("is-on")).map((b) => [b.dataset.machinePick, b.attrs["aria-pressed"] ?? null]);
out.inPlace = { first, after: { ...page1.writes }, free: ram.free.textContent, freeTitle: [freeTitleDrawn, ram.free.title],
                hatched: [hatchedDrawn, ram.blocks.find((b) => b.dataset.machinePick === "c22020")?.style.width], chosen: ringed(),
                rowOn: page1.rows.filter((n) => n.cls.has("is-on")).map((n) => [n.dataset.laneOwner, n.attrs["aria-pressed"] ?? null]) };
// A card's figures move: the list's figure and hover and where a sewn piece ends follow, and the lanes are not written whole.
const page4 = drawn(head);
const live4 = new M.MachineHeadLive();
const at4 = { querySelector: (sel) => (sel === "[data-machine-map]" ? page4 : null) };
live4.patch(at4, head);
live4.patch(at4, headOf({ ...GOOD, gpus: GOOD.gpus.map((g) => (g.index === 0 ? { ...g, memoryUsedMiB: "11264" } : g)),
                          servers: GOOD.servers.map((s) => (s.cellId === "c22020" ? { ...s, gpuMem: { 0: 7168, 1: 4096 } } : s)) }));
live4.patch(at4, headOf({ ...GOOD, servers: GOOD.servers.map((s) => (s.cellId === "c22020" ? { ...s, genTps: 41.2, requestsProcessing: 1 } : s)) }));
out.inPlace.doing = page4.rows.find((n) => n.dataset.laneOwner === "c22020")?.doing.textContent;
// A cell that answers a request (cell-call.js): each of its blocks says how many (`data-calls`, what the drops along it are drawn by), written in
// place by the live patch and taken off when it answers none; a cell that answers none, and the other holders, say nothing.
const CC = await import("../static/js/cell-call.js");
const calling = new Map([["c22020", new CC.CellCall({ requests: 2, waiting: 1, stage: "decode", tps: 41 })]]);
// The same cell while it reads a prompt (issue #182): its figure is the reading rate, and the sizes it reads in ride the line.
const reading = new Map([["c22020", new CC.CellCall({ requests: 1, waiting: 0, stage: "prefill", tps: 8, slots: 4, batch: 2048, ubatch: 512 })]]);
const page5 = drawn(head);
const live5 = new M.MachineHeadLive();
const at5 = { querySelector: (sel) => (sel === "[data-machine-map]" ? page5 : null) };
live5.patch(at5, head);
const callsOn = () => page5.lanes.map((l) => l.blocks.filter((b) => b.attrs["data-calls"] !== undefined).map((b) => [b.dataset.machinePick, b.attrs["data-calls"]]));
const ringOn = () => page5.rows.filter((n) => n.cls.has("is-calling")).map((n) => [n.dataset.laneOwner, n.attrs["data-t-state"] ?? null,
  n.parentElement?.line.cls.has("is-on") ?? null, n.parentElement?.line.attrs["aria-hidden"] ?? null, n.parentElement?.line.textContent ?? null]);
const lineOf = (owner) => page5.rows.find((n) => n.dataset.laneOwner === owner)?.parentElement?.line;
const callsBefore = callsOn();
const ringBefore = ringOn();
live5.patch(at5, new M.MachineHead(GOOD, { owners, cells: CELLS, chosen: "c22020", calls: reading }));
const hoverReading = lineOf("c22020")?.attrs.title ?? null;
live5.patch(at5, new M.MachineHead(GOOD, { owners, cells: CELLS, chosen: "c22020", calls: calling }));
const callsDuring = callsOn();
const ringDuring = ringOn();
const hoverWriting = lineOf("c22020")?.attrs.title ?? null;
live5.patch(at5, new M.MachineHead(GOOD, { owners, cells: CELLS, chosen: "c22020" }));
const lineAfter = lineOf("c22020");
out.calls = {
  before: callsBefore, during: callsDuring, after: callsOn(), writes: page5.writes.map,
  parts: new M.MachineHead(GOOD, { owners, cells: CELLS, calls: calling }).map.lanes().map((l) => l.blocks.filter((b) => b.cellId).map((b) => [b.cellId, b.calls])),
  others: new M.MachineHead(GOOD, { owners, cells: CELLS, calls: calling }).map.lanes().flatMap((l) => l.blocks.filter((b) => !b.cellId).map((b) => b.calls ?? null)),
  html: UP.Lane.block({ part: { value: 1, series: 1, calls: 2, title: "t", pick: 'data-machine-pick="x"' }, width: 50 }, 50),
  idleHtml: UP.Lane.block({ part: { value: 1, series: 1, calls: 0, title: "t", pick: 'data-machine-pick="x"' }, width: 50 }, 50),
  words: [UP.Lane.calls({ calls: 3 }), UP.Lane.calls({ calls: 0 }), UP.Lane.calls({}), UP.Lane.calls({ calls: 1.5 }), UP.Lane.calls({ calls: -1 }), UP.Lane.calls(null)],
  ring: { before: ringBefore, during: ringDuring, after: ringOn(), line: [lineAfter?.cls.has("is-on"), lineAfter?.attrs["aria-hidden"], lineAfter?.textContent, page5.rows.find((n) => n.dataset.laneOwner === "c22020")?.attrs["data-t-state"] ?? null] },
  hover: [hoverReading, hoverWriting],
  rowCall: [calling, reading].map((calls) => { const h = new M.MachineHead(GOOD, { owners, cells: CELLS, calls });
    return h.map.rack.legend(h.map.lanes()).filter((r) => r.call).map((r) => [r.owner, r.call.on, r.call.words, r.call.hint, r.callAttrs]); }),
  lineWords: [new CC.CellCall({ requests: 1, waiting: 0, stage: "decode", tps: 41.6 }), new CC.CellCall({ requests: 3, waiting: 2, stage: "decode", tps: 0 }),
              new CC.CellCall({ requests: 2, waiting: null, stage: "prefill", tps: 59.4, slots: 4, batch: 2048, ubatch: 512 }), CC.CellCall.NONE].map((c) => c.words()),
};
live4.patch(at4, headOf({ ...GOOD, gpus: GOOD.gpus.map((g) => (g.index === 0 ? { ...g, memoryUsedMiB: "11264" } : g)),
                          servers: GOOD.servers.map((s) => (s.cellId === "c22020" ? { ...s, gpuMem: { 0: 7168, 1: 4096 } } : s)) }));
out.inPlace.notes = { writes: page4.writes.map, figures: page4.rows.map((n) => n.figure.textContent), title: page4.rows.find((n) => n.dataset.laneOwner === "c22020")?.title, lead: page4.lanes[0].leads[0]?.props["--lane-from"] };
live2.patch(at, new M.MachineHead({ ...GOOD, cpu: { ...GOOD.cpu, ram: { totalGb: 60.5, usedGb: 9.0 } } }, { owners, cells: CELLS, chosen: "" }));
out.inPlace.letGo = [ringed(), page1.lanes[0].blocks.find((b) => b.dataset.machinePick === "c22020")?.attrs["aria-pressed"], page1.writes.map];
out.inPlace.rowLetGo = page1.rows.filter((n) => n.dataset.laneOwner === "c22020").map((n) => [n.cls.has("is-on"), n.attrs["aria-pressed"]]);
const started = headOf({ ...GOOD, servers: GOOD.servers.map((s) => (s.cellId === "c22007" ? { ...s, phase: "running" } : s)) });
const page2 = drawn(head);
live2.patch({ querySelector: (sel) => (sel === "[data-machine-map]" ? page2 : null) }, started);
const measured = headOf({ ...GOOD, servers: GOOD.servers.map((s) => (s.cellId === "c22003" ? { ...s, ramBytes: GIB } : s)) });
const page3 = drawn(head);
live2.patch({ querySelector: (sel) => (sel === "[data-machine-map]" ? page3 : null) }, measured);
out.inPlace.reshaped = [page2.writes.map, page3.writes.map];

// The rack: how long its bars are (every rule of it: test_js_rack_scale.py), words beside each bar, one line sewing a cell's pieces together.
out.rack = { card0: { rack: lanes[0].rack, notes: lanes[0].notes, links: lanes[0].links },
             card1: { rack: lanes[1].rack, notes: lanes[1].notes, links: lanes[1].links },
             ram: { rack: lanes[2].rack, notes: lanes[2].notes, links: lanes[2].links },
             legend: lg(map),
             room: [M.LaneRoom.of(24, 0), M.LaneRoom.of(24, 20), M.LaneRoom.of(2, 20), M.LaneRoom.UNSAID].map((r) => [r.words, r.title]),
             where: [[["0"]], [["1"], ["2"], ["3"], ["4"]], [["0"], ["2"], ["3"], ["5"]], [["1"], ["ram"]], [["ram"]], []].map((ids) => M.MachineRack.whereWords(ids.map(([id]) => (id === "ram" ? { ram: true } : { cardIndex: id })))) };
{
  // A cell on the first and the last of three cards: its line passes the card it skips, with no piece and no note there.
  const three = { cpu: { ram: { totalGb: 60.5, usedGb: 8 } }, servers: [cell(22020, "running", { gpuMem: { 0: 4096, 2: 2048 } })],
                  gpus: [0, 1, 2].map((index) => ({ index, memoryTotalMiB: 8192, memoryUsedMiB: index === 1 ? 0 : 4096 })) };
  const tl = new M.MachineMap(three, { cells: CELLS }).lanes();
  out.rack.skip = tl.map((l) => [l.links, l.notes.map((n) => n.words)]);
  out.rack.skipHtml = new UP.Lane(tl[1]).html();
  // The list with a cell to come: on top of the others, its words its own; and when nothing holds anything, it says so.
  {
    const planned = { cpu: { ram: { totalGb: 60.5, usedGb: 8 } },
                      servers: [cell(22020, "running", { gpuMem: { 0: 4096 } }), cell(22001, "running", { gpuMem: { 0: 8192 } }), cell(22007, "stopped", { slotConfig: {}, modelSizeBytes: 12 * GIB })],
                      gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 12288 }, { index: 1, memoryTotalMiB: 24576, memoryUsedMiB: 0 }] };
    const fit = (facts) => new Map([...CELLS, ["c22007", { ...(CELLS.get("c22007") || {}), name: "gemma", fit: facts }]]);
    const chosen = new M.MachineMap(planned, { cells: fit({ how: "spread", bytes: 30 * GIB, source: "files", family: "llama", fields: {} }), chosen: "c22007" });
    const pl = chosen.lanes();
    out.rack.planned = { rows: lgRows(chosen).map((row) => [row.name, row.figure, row.where, row.doing, row.kind || row.series, !!row.pick, row.on]), html: chosen.lanesHtml(pl) + chosen.rackListHtml(),
                         lines: pl.map((l) => l.links.map((k) => [k.owner, k.slot, k.kind || "", k.shown])) };
    out.rack.emptyHtml = new M.MachineMap({ cpu: { ram: { totalGb: 8, usedGb: 1 } }, servers: [] }).rackListHtml();
    // A device's own figures on its row, as the monitor's tick will fill them; what nobody reported is a dash.
    const figures = new M.MachineMap({ id: "h1", cpu: { loadPct: 12.6, ram: { totalGb: 60.5, usedGb: 8 } }, servers: [], gpus: [{ index: 3, memoryTotalMiB: 24576, memoryUsedMiB: 6349, utilizationGpuPct: 33.6, powerDrawW: 117.72 }, { index: 4, memoryTotalMiB: 24576, memoryUsedMiB: null }] }).lanes();
    out.rack.metrics = figures.map((l) => l.metrics);
    out.rack.totals = new M.MachineMap({ id: "h1", gpus: [{ index: 0 }], servers: [] }).totalsHtml();
    out.rack.noTotals = new M.MachineMap({ id: "h1", gpus: [], servers: [] }).totalsHtml();
    // How fast a cell generates now: only while it answers a request; a held figure is no speed of now.
    out.rack.speed = [M.MachineRack.speedOf({ genTps: 38.4, requestsProcessing: 1 }), M.MachineRack.speedOf({ genTps: 38.4, requestsProcessing: 0 }), M.MachineRack.speedOf({ genTps: 0, requestsProcessing: 1 }), M.MachineRack.speedOf({})];
    const speedMap = new M.MachineMap({ cpu: { ram: { totalGb: 60.5, usedGb: 8 } }, servers: [cell(22020, "running", { gpuMem: { 0: 4096 }, genTps: 51.6, requestsProcessing: 2 })], gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 4096 }] }, { cells: CELLS });
    out.rack.speedRow = lgRows(speedMap)[0].doing;
    // What is to come is the smallest here, and a running cell lies on two cards too: it still stands first, its line in the first place.
    const small = { ...planned, servers: [cell(22020, "running", { gpuMem: { 0: 4096, 1: 4096 } }), cell(22007, "stopped", { slotConfig: {}, modelSizeBytes: 2 * GIB })] };
    const smallMap = new M.MachineMap(small, { cells: fit({ how: "spread", bytes: 2 * GIB, source: "files", family: "llama", fields: {} }), chosen: "c22007" });
    const smallLanes = smallMap.lanes();
    out.rack.smallPlan = { rows: lgRows(smallMap).map((row) => [row.owner, row.figure]), slots: smallLanes[0].links.map((k) => [k.owner, k.slot]) };
    // A largest cell that changes: the rows change order, and the map is written whole.
    const swapA = { ...planned, servers: planned.servers.slice(0, 2) };
    const swapB = { ...swapA, servers: [cell(22020, "running", { gpuMem: { 0: 9216 } }), cell(22001, "running", { gpuMem: { 0: 4096 } })] };
    out.rack.order = [lgRows(new M.MachineMap(swapA, { cells: CELLS })).map((row) => row.owner).slice(0, 2),
                      lgRows(new M.MachineMap(swapB, { cells: CELLS })).map((row) => row.owner).slice(0, 2)];
    // The price of RAM, said by the cell's row now that the lane has no words: llama.cpp computes it on the processor.
    const said = (family, ramGb, cards) => { const m = new M.MachineMap(planned, { cells: new Map([["c22007", { fit: { family } }]]) }); m.fit = () => ({ verdict: ramGb ? "spill" : "cards", cards, ramGb }); return m.fitSaid({ cellId: "c22007" }); };
    out.rack.price = [said("llama", 9, [{ index: "0" }]), said("llama", 0, [{ index: "0" }]), said("share", 9, [{ index: "0" }]), said("llama", 9, [])];
    // And its row says it, with where the cell would go.
    { const m = new M.MachineMap(planned, { cells: new Map([["c22007", { fit: { family: "llama" } }]]) }); m.fit = () => ({ verdict: "spill", cards: [{ index: "0" }], ramGb: 9 });
      out.rack.priceInRow = m.benchVerdict({ cellId: "c22007", phase: "stopped" }).words; }
  }
  // Unmeasured lane: no bar, so no note and no line on it, and a cell does not count it among its pieces.
  const blindLanes = new M.MachineMap({ cpu: {}, servers: [cell(22020, "running", { gpuMem: { 0: 1024, 1: 1024 } })],
                                       gpus: [{ index: 0, memoryTotalMiB: 8192, memoryUsedMiB: 2048 }, { index: 1, memoryTotalMiB: null }] }, { cells: CELLS }).lanes();
  out.rack.blind = blindLanes.map((l) => [l.rack, l.notes.length, l.links.length]);
  out.rack.blindWords = blindLanes[0].notes.find((n) => n.cellId === "c22020")?.words;
  out.rack.noCell = new M.MachineMap({ cpu: { ram: { totalGb: 8, usedGb: 1 } }, servers: [] }).lanes().map((l) => [l.rack, l.notes, l.links]);
  // Strata keeps its weights in RAM: its RSS is its own piece beside its card's, and neither is "a part" of the other.
  const keeps = (fit) => new M.MachineMap({ cpu: { ram: { totalGb: 60.5, usedGb: 50 } }, servers: [cell(22009, "running", { gpuMem: { 0: 30720 }, ramBytes: 39 * GIB })],
                                           gpus: [{ index: 0, memoryTotalMiB: 32768, memoryUsedMiB: 30720 }] },
                                         { cells: new Map([["c22009", { name: "Strata", runner: "Strata", fit }]]) }).lanes();
  const strataLanes = keeps({ how: "free", keepsRam: true });
  out.rack.strata = strataLanes.map((l) => [l.notes.map((n) => n.words), l.blocks.filter((b) => b.cellId).map((b) => b.figure), l.links.length]);
  out.rack.mapped = keeps({ how: "plan", keepsRam: false }).map((l) => [l.notes.map((n) => n.words), l.blocks.filter((b) => b.cellId).length]);
  // Basalt (#661): a build whose package keeps a RAM budget of experts (fit.fileSide) reads the rest from its file. It never says «all its
  // weights»; it says how many of the experts the engine sampled lie on the disk now, as the engine says it (`expertCells`), and «not
  // measured» where the engine says none. The same cell without the mark is Strata's, and says what it said before.
  {
    const basalt = (fit, extra = {}, phase = "running") => new M.MachineMap({ cpu: { ram: { totalGb: 60.5, usedGb: 50 } },
      servers: [cell(22009, phase, { gpuMem: { 0: 30720 }, ramBytes: 39 * GIB, ...extra })], gpus: [{ index: 0, memoryTotalMiB: 32768, memoryUsedMiB: 30720 }] },
      { cells: new Map([["c22009", { name: "Basalt", runner: "Basalt", fit }]]) }).lanes();
    const FILE = { how: "free", keepsRam: true, fileSide: true };
    const said = (lanes) => lanes.map((l) => l.notes.map((n) => [n.words, n.title]));
    out.rack.basalt = {
      measured: said(basalt(FILE, { expertCells: { total: 640, onDisk: 30 } })),
      none: said(basalt(FILE, { expertCells: { total: 640, onDisk: 0 } })),
      unmeasured: [{}, { expertCells: null }, { expertCells: { total: 640, onDisk: 700 } }, { expertCells: { total: 0, onDisk: 0 } },
                   { expertCells: { total: "640", onDisk: "30" } }, { expertCells: "30 of 640" }, { expertCells: { total: 640.5, onDisk: 3 } }]
        .map((extra) => said(basalt(FILE, extra))[1]),
      strata: said(basalt({ how: "free", keepsRam: true }, { expertCells: { total: 640, onDisk: 30 } })),
    };
  }
}
// A plan in hand (machine-plan.js): the map draws the machine as the plan would leave it.
{
  const PL = await import("../static/js/machine-plan.js");
  const pnode = { id: "box", cpu: { availableCores: 8, physicalCores: 8, ram: { totalGb: 60, usedGb: 10 } },
                  gpus: [{ index: 0, name: "RTX 3090", memoryTotalMiB: 24576, memoryUsedMiB: 12288, memoryFreeMiB: 12288 }, { index: 1, name: "RTX 5090", memoryTotalMiB: 32768, memoryUsedMiB: 0, memoryFreeMiB: 32768 }],
                  servers: [cell(22007, "running", { gpuMem: { 0: 12288 }, slotConfig: { DEVICE: "CUDA0" } }), cell(22020, "stopped", { slotConfig: { DEVICE: "", THREADS: "4", PLACE_THREADS: "1" } })] };
  const empty = { ENV: "", DEVICE: "", FIT_TARGET: "", TENSOR_SPLIT: "", FIT: "", N_GPU_LAYERS: "", N_CPU_MOE: "", CPU_MOE: "", KV_OFFLOAD: "" };
  const model = { weightsGb: 13, kvGb: 6, batchGb: 1, layers: 20, experts: 0, expertsGb: 0 };
  const fit = { how: "plan", family: "llama", bytes: 20 * GIB, source: "plan", model, mode: "layer", fields: empty, split: { weightsGb: 13, cacheGb: 7 } };
  const pcells = new Map([["c22007", { name: "gemma", stop: "data-s", launch: "", group: "holds", runner: "llama.cpp", fit: { ...fit, bytes: 12 * GIB } }],
                          ["c22020", { name: "Hermes", stop: "", launch: "data-y", group: "bench", runner: "llama.cpp", fit }]]);
  const plan = new PL.MachinePlan();
  const room = (leaving = []) => PL.MachineRoom.of(PL.MachineRoom.without(pnode, leaving));
  const lay = (cellId, target, opts = {}) => plan.set(cellId, PL.CellMove.of(pcells.get(String(cellId)).fit).to(target, room(opts.leaving || [])), opts);
  const drawn = () => {
    const m = new M.MachineMap(pnode, { cells: pcells, chosen: "", plan });
    const lanes = m.lanes();
    return { chosen: m.chosen, lanes: lanes.map((l) => ({ free: l.free, freeTitle: l.freeTitle, blocks: l.blocks.map((b) => [b.cellId || b.ghostOf || b.kind || "", b.kind || ""]), attrs: l.attrs,
                                                          grips: l.grips.map((g) => [g.on, g.at, g.title, g.attrs]), notes: l.notes.map((n) => n.words) })),
             panels: rowsOf(m), choice: m.bench().map((s) => m.choiceHtml(s)).join(""), bench: m.bench().map((s) => s.cellId), holders: m.holders().map((h) => h.server.cellId) };
  };
  out.planMap = { off: drawn() };
  lay("c22020", "1");
  out.planMap.on = drawn();
  // Issue #102: the question the plan's Start asks names the cell, and those that give way, as the page shows them — the storage signature
  // the builder computed (fullName), else worked out of its parts; never the short name, which the stop and the delete did not say.
  {
    const named = new Map([...pcells].map(([id, facts]) => [id, { ...facts, fullName: id === "c22020" ? "NousResearch/Hermes · Q4_K_M" : "" }]));
    named.set("c22007", { ...named.get("c22007"), repo: "google/gemma", quant: "Q8_0" });
    const ask = (opts, launch = null) => {
      const saved = plan.snapshot();
      plan.set("c22020", PL.CellMove.of(pcells.get("c22020").fit).to("1", room(opts.evict || [])), opts);
      const m = new M.MachineMap(pnode, { cells: named, plan, launch });
      const said = m.planQuestion(launch ? m.launch : m.serverOf("c22020"));
      plan.restore(saved);
      return said;
    };
    const pick = new M.MachinePick();
    pick.know(named);
    out.planMap.question = { start: ask({}), evict: ask({ evict: ["c22007"] }), moved: ask({ moved: true }),
                             shown: [pick.shownOf("c22020"), pick.shownOf("c22007"), pick.shownOf("nope"), pick.nameOf("c22020")] };
    // The launch being built: no cell yet, planned under the builder's key, named as the cell its start makes (topology-nodes.js LaunchFacts).
    const KEY = "__launch__";
    named.set(KEY, { ...pcells.get("c22020"), name: "Hermes · Q4_K_M", fullName: "NousResearch/Hermes · Q4_K_M" });
    const lsaved = plan.snapshot();
    plan.set(KEY, PL.CellMove.of(pcells.get("c22020").fit).to("1", room()), {});
    const lm = new M.MachineMap(pnode, { cells: named, plan, launch: { cellId: KEY, phase: "stopped", virtual: true } });
    out.planMap.question.launch = lm.planQuestion(lm.launch);
    plan.set(KEY, PL.CellMove.of(pcells.get("c22020").fit).to("1", room(["c22007"])), { evict: ["c22007"] });
    out.planMap.question.launchEvict = new M.MachineMap(pnode, { cells: named, plan, launch: { cellId: KEY, phase: "stopped", virtual: true } })
      .planQuestion({ cellId: KEY, phase: "stopped", virtual: true });
    // Issue #155, part 2: a file that did not load last time with its engine here — the verdict the board said of the cell, or of the launch
    // (LaunchFacts `lack`) — is named before the question, once; a verdict that refuses, and none, add nothing.
    const FAILED = { state: "failed", error: "wrong number of tensors", engine: "llama.cpp", version: "version: 9947 (abc1234)", at: 1794830400, line: "x" };
    named.set(KEY, { ...named.get(KEY), lack: FAILED });
    out.planMap.question.launchWarned = lm.planQuestion(lm.launch);
    out.planMap.question.sameWarned = lm.sameQuestion(lm.launch, "c22020");
    plan.restore(lsaved);
    named.set("c22020", { ...named.get("c22020"), lack: FAILED });
    out.planMap.question.warned = ask({});
    named.set("c22020", { ...named.get("c22020"), lack: { state: "absent" } });
    out.planMap.question.refusing = ask({});
  }
  plan.busy = true;
  out.planMap.busy = drawn().choice;
  plan.busy = false;
  // While a start carries the plan out, it is drawn on the machine the operator was shown: the stop reaches the topology before the cards' next reading.
  plan.begin(pnode);
  const liveFit = new M.MachineMap({ ...pnode, gpus: pnode.gpus.map((g) => (String(g.index) === "1" ? { ...g, memoryUsedMiB: 32000, memoryFreeMiB: 768 } : g)) }, { cells: pcells, plan });
  out.planMap.frozen = liveFit.fit(pnode.servers[1]);
  out.planMap.othersLive = JSON.stringify(liveFit.fit(pnode.servers[0])) === JSON.stringify(new M.MachineMap(liveFit.node, { cells: pcells }).fit(pnode.servers[0]));
  plan.end();
  out.planMap.unfrozen = liveFit.fit(pnode.servers[1]);
  // vLLM with weights left in RAM: its piece there is said to ride, its handle is the only one, and its row names the price.
  {
    // The share the builder says of it (CellFit.facts, issue #417): whose it is and the field its row carries the weights in RAM in.
    const vshare = { util: 0.9, weightsGb: 40, engine: "vLLM", fields: { share: "GPU_MEMORY_UTILIZATION", cards: "TENSOR_PARALLEL", offload: "CPU_OFFLOAD_GB", context: "MAX_MODEL_LEN", cache: "KV_CACHE_DTYPE" } };
    const vfit = { how: "asks", family: "share", share: vshare, bytes: 28 * GIB, asks: [], over: false, ridesGb: 0, fields: { ...empty, CPU_OFFLOAD_GB: "" }, asksFor: () => ({ asks: [], over: false, ridesGb: 0, offloadNeededGb: 0, weightsGb: 40 }) };
    const vcells = new Map([["c22007", pcells.get("c22007")], ["c22020", { name: "V", stop: "", launch: "data-y", group: "bench", runner: "vLLM", fit: vfit }]]);
    plan.set("c22020", { how: "asks", fields: { ENV: "CUDA_VISIBLE_DEVICES=1", CPU_OFFLOAD_GB: "12" }, asks: [{ index: "1", mib: 28 * 1024, weightsMib: 20 * 1024 }], over: false, ridesGb: 12 });
    const vm = new M.MachineMap(pnode, { cells: vcells, chosen: "", plan });
    const vl = vm.lanes();
    out.planMap.ridesSize = new M.MachineMap(pnode, { cells: new Map([["c22020", { fit: { ...vfit, keepsRam: true, ridesGb: 5 } }]]) }).sizeWords(pnode.servers[1]);
    out.planMap.rides = { lanes: vl.map((l) => ({ blocks: l.blocks.filter((b) => b.ghostOf).map((b) => [b.ghostOf, b.kind, Math.round(b.value)]), notes: l.notes.filter((n) => n.cellId === "c22020").map((n) => n.words), grips: l.grips.map((g) => [g.on, g.title]), links: l.links.length })),
                          panel: rowsOf(vm) };
    plan.clear();
    // Running, with its weights left in RAM: the RSS is its own piece there, and it rides all the same.
    const running = { ...pnode, cpu: { ...pnode.cpu, ram: { totalGb: 60, usedGb: 25 } }, servers: [cell(22020, "running", { gpuMem: { 1: 28 * 1024 }, ramBytes: 14 * GIB, slotConfig: {} })] };
    const rm = new M.MachineMap(running, { cells: new Map([["c22020", { name: "V", stop: "data-s", launch: "", group: "holds", runner: "vLLM", fit: { ...vfit, keepsRam: true } }]]), chosen: "", plan });
    out.planMap.ridesRunning = rm.lanes().map((l) => l.notes.filter((n) => n.cellId === "c22020").map((n) => n.words));
  }
  lay("c22020", "1");
  plan.dragging = true; plan.drop = "1"; plan.dropOk = true;
  out.planMap.dragging = drawn();
  plan.dropOk = false;
  out.planMap.draggingNo = drawn().lanes[1].attrs;
  plan.dragging = false; plan.drop = "";
  lay("c22020", "0", { evict: ["c22007"], leaving: ["c22007"] });
  out.planMap.evict = drawn();
  lay("c22007", "1", { moved: true, leaving: ["c22007"] });
  out.planMap.moved = drawn();
  plan.set("c22020", { how: "plan", fields: { ...empty, N_GPU_LAYERS: "99", FIT: "0", DEVICE: "CUDA0" } });
  const small = new M.MachineMap({ ...pnode, gpus: [{ index: 0, memoryTotalMiB: 2048, memoryUsedMiB: 2048, memoryFreeMiB: 0 }] }, { cells: pcells, plan });
  out.planMap.noFit = rowsOf(small);
  plan.clear();
  // The row's last line draws no place buttons (issue #20): a cell is laid across cards by dragging it on the map.
  const choiceOf = (cells, cellId) => new M.MachineMap(pnode, { cells, chosen: cellId, plan }).choiceHtml(pnode.servers.find((s) => s.cellId === cellId));
  out.planMap.noPlaces = { stopped: choiceOf(pcells, "c22020"), running: choiceOf(pcells, "c22007") };
  // A card with no room left offers no hollow handle.
  const fullCard = { ...pnode, gpus: [{ index: 0, name: "RTX 3090", memoryTotalMiB: 24576, memoryUsedMiB: 24300, memoryFreeMiB: 276 }, pnode.gpus[1]] };
  out.planMap.fullCard = new M.MachineMap(fullCard, { cells: pcells, chosen: "c22020", plan }).lanes().map((l) => l.grips.length);
  // Grips for a chosen stopped llama.cpp cell with no plan yet; none for a one-card runner.
  out.planMap.chosenNoPlan = new M.MachineMap(pnode, { cells: pcells, chosen: "c22020", plan }).lanes().map((l) => l.grips.length);
  const pinned = new Map([["c22020", { name: "Step", launch: "data-y", group: "bench", fit: { how: "card", family: "pinned", bytes: 10 * GIB, fields: empty } }]]);
  out.planMap.chosenPinned = new M.MachineMap(pnode, { cells: pinned, chosen: "c22020", plan }).lanes().map((l) => l.grips.length);
  // A row's last line written whole when the plan changes, and only then.
  const picks = { writes: 0, _html: "", set outerHTML(v) { this._html = v; this.writes += 1; }, get outerHTML() { return this._html; } };
  const block = { dataset: {} };
  const at = { querySelector: (sel) => ({ "[data-machine-legend]": block })[sel] || null,
               querySelectorAll: (sel) => (sel === '[data-machine-panel="c22020"]' ? [picks] : []) };
  const planLive = new M.MachineHeadLive();
  const headNow = () => new M.MachineHead(pnode, { cells: pcells, plan });
  planLive.patch(at, headNow());
  const quiet = picks.writes;
  lay("c22020", "1");
  planLive.patch(at, headNow());
  const laid = [picks.writes, picks._html.includes('data-t-state="planned"')];
  planLive.patch(at, headNow());
  const again = picks.writes;
  plan.clear();
  planLive.patch(at, headNow());
  out.planMap.live = { quiet, laid, again, cleared: [picks.writes, picks._html.includes("planned")] };
  // A click on another cell drops the plan with it.
  const docListeners = [];
  const pdoc = { addEventListener: (type, fn) => docListeners.push(fn), querySelector: () => null, querySelectorAll: () => [] };
  const pp = new M.MachinePick();
  pp.know(pcells);
  pp.bind(pdoc, { redraw: () => {} });
  const clickOn = (cellId) => docListeners.forEach((fn) => fn({ target: { closest: (sel) => (sel === "[data-machine-pick]" ? { dataset: { machinePick: cellId, t: "x" } } : null) }, preventDefault() {} }));
  PL.MACHINE_PLAN.set("c22020", { how: "plan", fields: { A: "1" } });
  pp.cellId = "c22020";
  clickOn("c22007");
  out.planMap.otherCell = [PL.MACHINE_PLAN.on, pp.cellId];
  PL.MACHINE_PLAN.set("c22020", { how: "plan", fields: { A: "1" } });
  pp.cellId = "";
  clickOn("c22020");
  out.planMap.sameCell = [PL.MACHINE_PLAN.on, pp.cellId];
  PL.MACHINE_PLAN.clear();
  // Issue #152: the assembly the launch block showed let go off the rack (a row of the list of models pressed): its choice goes, and a plan laid
  // for it and not carried out goes with it, on purpose; a plan whose start is under way stays; another cell chosen, or another cell's plan, is let be.
  {
    const rel = new M.MachinePick();
    const released = (chosen, shown, planned = "", busy = false) => {
      rel.cellId = chosen;
      PL.MACHINE_PLAN.clear();
      if (planned) PL.MACHINE_PLAN.set(planned, { how: "plan", fields: { A: "1" } });
      if (busy) PL.MACHINE_PLAN.begin();
      const said = rel.release(shown);
      const after = [said, rel.cellId, PL.MACHINE_PLAN.on];
      PL.MACHINE_PLAN.end();
      PL.MACHINE_PLAN.clear();
      return after;
    };
    out.planMap.release = { shown: released("c22020", "c22020"), planned: released("c22020", "c22020", "c22020"),
                            starting: released("c22020", "c22020", "c22020", true), otherPlan: released("c22020", "c22020", "c22007"),
                            otherChosen: released("c22007", "c22020", "c22007"), nothing: released("", "") };
  }
  // The launch being built under the map (machine-build.js): no cell of the machine yet, under the builder's key — its ghost while it is
  // chosen or planned, its last line, the lanes while a cell is carried, the builder's place on the page, the live patch.
  {
    const lcells = new Map([...pcells, ["new", { name: "Zeta · Q4", stop: "", launch: "1", group: "bench", runner: "llama.cpp", fit, virtual: true }]]);
    const launch = { cellId: "new", phase: "stopped", virtual: true };
    const ghostOf = (m) => { const g = m.ghost(); return g && [g.cellId, g.place.verdict, g.place.cards.map((c) => String(c.index))]; };
    const chosenMap = new M.MachineMap(pnode, { cells: lcells, chosen: "new", launch });
    out.launchMap = {
      ghost: ghostOf(chosenMap), dashes: chosenMap.lanes().map((l) => l.blocks.filter((b) => b.ghostOf === "new").length),
      untold: ghostOf(new M.MachineMap(pnode, { cells: lcells, chosen: "new" })),
      notChosen: ghostOf(new M.MachineMap(pnode, { cells: lcells, chosen: "", launch })),
      bench: chosenMap.bench().map((srv) => srv.cellId), choice: chosenMap.choiceHtml(chosenMap.launch),
    };
    plan.set("new", PL.CellMove.of(fit).to("1", room()));
    const planned = new M.MachineMap(pnode, { cells: lcells, chosen: "", plan, launch });
    out.launchMap.planned = { ghost: ghostOf(planned), chosen: planned.chosen, choice: planned.choiceHtml(planned.launch) };
    out.launchMap.plannedUntold = ghostOf(new M.MachineMap(pnode, { cells: lcells, chosen: "", plan }));
    plan.clear();
    const attrsOf = (re) => new M.MachineMap(pnode, { cells: lcells, plan }).lanes().map((l) => l.attrs.match(re)?.[1] ?? null);
    plan.dragging = true; plan.targets = { 0: false, 1: true, ram: true };
    out.launchMap.targets = attrsOf(/data-machine-target="(\w+)"/);
    plan.targets = null;
    out.launchMap.noTargets = attrsOf(/data-machine-target="(\w+)"/);
    plan.dragging = false; plan.targets = { 0: true, 1: true, ram: true };
    out.launchMap.notDragging = attrsOf(/data-machine-target="(\w+)"/);
    plan.targets = null;
    // A refused drop with no plan in hand rings its lane all the same.
    plan.dragging = true; plan.drop = "ram"; plan.dropOk = false;
    out.launchMap.ringNoPlan = attrsOf(/data-machine-drop="(\w+)"/);
    plan.dragging = false; plan.drop = ""; plan.dropOk = true;
    const told = { rows: [{ id: "llama-server", labelKey: "runnerLlama", artifacts: ["gguf"] }], takes: () => ({ ok: true }) };
    const page = new M.MachineHead(pnode, { cells: lcells, runners: told }).html();
    out.launchMap.page = [page.indexOf('data-t="machine-map"') < page.indexOf('data-t="machine-build"'),
                          page.indexOf('data-t="machine-build"') < page.indexOf('data-t="machine-models"'),
                          new M.MachineHead(pnode, { cells: lcells }).html().includes('data-t="machine-build"')];
    const line = { writes: 0, _html: "", set outerHTML(v) { this._html = v; this.writes += 1; }, get outerHTML() { return this._html; } };
    const block2 = { dataset: {} };
    const at2 = { querySelector: (sel) => ({ "[data-machine-legend]": block2 })[sel] || null,
                  querySelectorAll: (sel) => (sel === '[data-machine-panel="new"]' ? [line] : []) };
    const live3 = new M.MachineHeadLive();
    const headL = (told2 = true) => new M.MachineHead(pnode, { cells: lcells, plan, launch: told2 ? launch : null });
    live3.patch(at2, headL());
    const quiet3 = line.writes;
    plan.set("new", PL.CellMove.of(fit).to("1", room()));
    live3.patch(at2, headL());
    out.launchMap.live = [quiet3, line.writes, line._html.includes('data-t-state="planned"'), line._html.includes('data-machine-plan-start="new"')];
    plan.clear();
    live3.patch(at2, headL(false));
    out.launchMap.liveUntold = line.writes;
  }
  // Issue #513: a cell taken lights the lanes at once, though their blocks and captions stand as they were. The real drag
  // (machine-plan.js MachineDrag) and the live patch over the lanes as the page has them drawn.
  {
    const held = new PL.MachinePlan();
    const listeners = {};
    let under = null;
    const doc = { documentElement: { classList: { add() {}, remove() {} } }, addEventListener: (type, fn) => { (listeners[type] ||= []).push(fn); },
                  elementFromPoint: () => under, querySelector: () => null };
    const fire = (type, e) => (listeners[type] || []).forEach((fn) => fn(e));
    // A model that lies on one card or none (family "pinned"): GPU 0 has 12 GB free of the 20 it asks, GPU 1 has 32.
    const cells = new Map([...pcells, ["c22020", { ...pcells.get("c22020"), fit: { how: "card", family: "pinned", bytes: 20 * GIB, fields: empty, config: {}, pickCard: true, row: { oneCard: true } } }]]);
    const headNow = () => new M.MachineHead(pnode, { cells, plan: held });
    const page = rackPage(headNow);
    const live = new M.MachineHeadLive();
    live.patch(page.root, headNow());
    // A part of a model in hand (issue #504), as far as the drag asks it: a word on each lane, which no lane takes here.
    const part = { movable: true, tag: "table", targets: () => ({ 0: false, 1: false, ram: false }), says: () => ({ 0: { tone: "no", words: "no room" } }),
                   at: () => ({ may: false, words: "no room" }) };
    const drag = new PL.MachineDrag(held);
    drag.bind(doc, { cells: () => cells, node: () => pnode, place: (facts, node) => M.CellFit.of(facts).place(node), nextFrame: () => 0,
                     patch: () => live.patch(page.root, headNow()), parts: () => part });
    const press = (sel, dataset) => fire("pointerdown", { button: 0, clientX: 500, clientY: 500, target: { closest: (s) => (s === sel ? { dataset } : null) } });
    const moveTo = (el) => { under = el; fire("pointermove", { buttons: 1, clientX: 200, clientY: 100, preventDefault() {} }); };
    const lane = (id) => ({ closest: (s) => (s === '[data-t="machine-map-lane"]' ? { dataset: { tId: id } } : null) });
    const seen = () => ({ marks: page.marks(), whole: page.whole.lanes });
    out.take = { before: seen() };
    press("[data-machine-pick]", { machinePick: "c22020" });
    moveTo(null);
    out.take.taken = seen();
    moveTo(lane("gpu-0"));
    out.take.refused = seen();
    moveTo(null);
    out.take.away = seen();
    fire("pointerup", {});
    out.take.released = seen();
    press("[data-machine-pick]", { machinePick: "c22020" });
    moveTo(null);
    fire("keydown", { key: "Escape" });
    out.take.escaped = seen();
    // Over a lane that takes it the plan is drawn, so the column is written whole; let go away from the rack, it must not stay lit.
    press("[data-machine-pick]", { machinePick: "c22020" });
    moveTo(lane("gpu-1"));
    out.take.over = seen();
    moveTo(null);
    fire("pointerup", {});
    out.take.overReleased = seen();
    press("[data-machine-part]", { machinePart: "c22020", machinePartKind: "ple" });
    const partFrom = page.whole.lanes;
    moveTo(null);
    out.take.part = { marks: page.marks(), whole: page.whole.lanes - partFrom };
    fire("pointerup", {});
    out.take.partReleased = { marks: page.marks(), whole: page.whole.lanes - partFrom };
  }
}
// Where a stopped cell would go (CellFit), a way per runner, on a machine with two empty cards and 51.8 GB of RAM free.
const FN = { cpu: { ram: { totalGb: 60.5, usedGb: 8.7 } },
             gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 0 }, { index: 1, memoryTotalMiB: 32607, memoryUsedMiB: 0 }] };
const NOCARD = { cpu: FN.cpu, gpus: [] };
const r2 = (x) => (x === null || x === undefined ? null : Math.round(x * 100) / 100);
const placed = (facts, node = FN) => {
  const p = M.CellFit.of(facts).place(node);
  return [p.verdict, p.cards.map((c) => [c.index, r2(c.gb)]), r2(p.ramGb), r2(p.needGb)];
};
const F = (o) => M.CellFit.facts(o);
// Issue #100: a Basalt launch, locked, lay on GPU 0 («≈23.3 GB · 97% of the card», 0.6 GB left) where the same cell had run on GPU 1 with 31 GB
// VRAM + 41 GB RAM. A launch not pinned yet lies where it fits best — where a cell of its file ran, else with the most room; a kept cell where
// its pin says (card 0 with none). What it keeps in RAM, which nothing weighs before it runs, is said in words on the RAM lane and in the plan.
{
  const PLC = await import("../static/js/placement.js");
  const PLN = await import("../static/js/machine-plan.js");
  const sky = (servers = [], used0 = 600, used1 = 400) => ({ id: "sky", role: "host", online: true, cpu: { ram: { totalGb: 125.5, usedGb: 10 } },
    gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: used0 }, { index: 1, memoryTotalMiB: 32607, memoryUsedMiB: used1 }], servers });
  const PACK = "Qwen3.8-Next-Basalt/Shockem/IQ3_XXS/q.basalt";
  const basalt = (env = "", pickCard = true) => F({ how: "free", config: { ENV: env, MODEL_FILE: PACK }, pickCard,
    row: { keepsRam: true, vramPlan: { takesFree: true, floorMiB: 256, reserveMiB: 256 } } });
  const at = (facts, node) => { const p = M.CellFit.of(facts).place(node); return [p.verdict, p.cards.map((c) => [c.index, Math.round(c.gb * 10) / 10])]; };
  const sized = (gb, env = "", pickCard = true) => F({ how: "card", bytes: gb * GIB, config: { ENV: env, MODEL_FILE: "voice/x.bin" }, pickCard, row: { oneCard: true } });
  const ranOn = (card) => ({ cellId: "c9", phase: "stopped", slotConfig: { MODEL_FILE: PACK, ENV: `CUDA_VISIBLE_DEVICES=${card}` } });
  out.defaultCard = {
    pin: ["CUDA_VISIBLE_DEVICES=1", "", "A=1", "CUDA_VISIBLE_DEVICES=", "CUDA_VISIBLE_DEVICES=0", "A=1\nCUDA_VISIBLE_DEVICES=1,0"].map((e) => [PLC.CardPin.pin(e), PLC.CardPin.card(e)]),
    launch: at(basalt(), sky()), kept: at(basalt("", false), sky()), pinned: at(basalt("CUDA_VISIBLE_DEVICES=0"), sky()),
    ranBefore: at(basalt(), sky([ranOn(0)])), ranFull: at(basalt(), sky([ranOn(0)], 24500)), noneFits: at(basalt(), sky([], 24500, 32600)),
    card: [at(sized(10), sky()), at(sized(10, "", false), sky()), at(sized(30), sky()), at(sized(40), sky())],
  };
  // The map of the launch chosen: its dashes on GPU 1, the RAM lane says its share there is not known; the plan's line says it too.
  const cells = new Map([["__launch__", { key: "__launch__", name: "Qwen3.8 · IQ3_XXS", fullName: "Shockem/Qwen3.8 · IQ3_XXS", virtual: true, fit: basalt() }],
                         ["c22030", { key: "c22030", name: "gemma", fit: F({ how: "card", bytes: 4 * GIB, config: { ENV: "" }, row: { oneCard: true } }) }]]);
  const launchMap = new M.MachineMap(sky([{ cellId: "c22030", phase: "stopped", slotConfig: {} }]), { cells, chosen: "__launch__", launch: { cellId: "__launch__", phase: "stopped", virtual: true } });
  const lanes = launchMap.lanes();
  const plan = new PLN.MachinePlan();
  plan.set("__launch__", { how: "free", fields: { ENV: "CUDA_VISIBLE_DEVICES=1" } }, { target: "1" });
  const planned = new M.MachineMap(sky(), { cells, plan, launch: { cellId: "__launch__", phase: "stopped", virtual: true } });
  const plainMap = new M.MachineMap(sky([{ cellId: "c22030", phase: "stopped", slotConfig: {} }]), { cells, chosen: "c22030" });
  out.defaultCard.map = { ghost: lanes.map((l) => l.blocks.filter((b) => b.ghostOf).map((b) => b.ghostOf)), ramFoot: lanes[2].foot,
                          planWords: planned.planWords(planned.launch), plainFoot: plainMap.lanes()[2].foot,
                          plainWords: (() => { const p2 = new PLN.MachinePlan(); p2.set("c22030", { how: "card", fields: { ENV: "CUDA_VISIBLE_DEVICES=1" } }, { target: "1" });
                            const m2 = new M.MachineMap(sky([{ cellId: "c22030", phase: "stopped", slotConfig: {} }]), { cells, plan: p2 }); return m2.planWords(m2.serverOf("c22030")); })(),
                          // vLLM's share in RAM is set by its CPU_OFFLOAD_GB, and drawn: it is weighed, and no words say it is not.
                          weighed: [launchMap.ramUnweighed("__launch__"), new M.MachineMap(sky(), { cells: new Map([["v", { fit: { keepsRam: true, ridesGb: 5 } }]]) }).ramUnweighed("v"),
                                    launchMap.ramUnweighed("c22030")] };
}
const spread = (gb, config = {}, extra = {}) => F({ how: "spread", bytes: gb === null ? null : gb * GIB, config, ...extra });
const one = (gb, env = "", row = {}) => F({ how: "card", bytes: gb === null ? null : gb * GIB, config: { ENV: env }, row });
// A server that runs on one card (whisper, seamless, the voice ones): the registry's oneCard.
const ONE = { oneCard: true };
const strata = (config, floorMiB = 6144) => F({ how: "free", config, row: { vramPlan: { takesFree: true, floorMiB, reserveField: "STRATA_VRAM_RESERVE_MIB" } } });
// Strata's DeepSeek engine takes the free memory of the cards named by its placement field.
const strataDs = (config) => F({ how: "free", config, row: { keepsRam: true, vramPlan: { takesFree: true, everyCard: true, deviceField: "STRATA_DEVICES" } } });
const ridesCell = (ridesGb, extra = {}) => ({ how: "asks", family: "share", asks: [{ index: "1", mib: 28 * 1024, weightsMib: 20 * 1024 }], over: false, ridesGb, needGb: 28, bytes: 28 * GIB, fields: {}, ...extra });
const asks = (cards, perCardGb, over = false) => F({ how: "asks", cardShare: { cards: cards.map((index) => ({ index })), perCardGb,
                                                                       totalGb: perCardGb.reduce((a, b) => a + b, 0), weightsOver: over } });
// The ways live in cell-fit.js (#677) and machine-head.js exports them on: the class a reader takes from the head is the module's own, and each
// name of the board's builder gets its way.
const FitModule = await import("../static/js/cell-fit.js");
out.fitModule = { same: M.CellFit === FitModule.CellFit,
                  ways: ["ram", "spread", "plan", "card", "free", "asks", "", "nothing"].map((how) => FitModule.CellFit.of({ how }).constructor.name) };
out.fit = {
  spread: [placed(spread(39.6)), placed(spread(87.2)), placed(spread(140)), placed(spread(20, { DEVICE: "CUDA1" })),
           placed(spread(50, { FIT_TARGET: "4096" }))],
  tensor: [placed(spread(40, {}, { mode: "tensor" })), placed(spread(60, {}, { mode: "tensor" }))],
  held: [placed(spread(20, { N_GPU_LAYERS: "99" })), placed(spread(20, { CPU_MOE: "1" })), placed(spread(40, { N_GPU_LAYERS: "all" })),
         placed(spread(60, { N_GPU_LAYERS: "all" })), placed(spread(60, { FIT: "0" }))],
  spreadEdge: [placed(spread(2.8), NOCARD), placed(spread(60), NOCARD), placed(spread(null)), placed(spread(0)),
               placed(spread(20), { cpu: FN.cpu, gpus: [{ index: 0, memoryTotalMiB: null, memoryUsedMiB: 0 }] }),
               placed(spread(20, { DEVICE: "CUDA5" })), placed(spread(87.2), { gpus: FN.gpus, cpu: {} }),
               placed(one(2), { cpu: FN.cpu, gpus: [{ index: 0, memoryTotalMiB: 24576 }] }),
               placed(one(2), { cpu: FN.cpu, gpus: [{ index: 0, memoryFreeMiB: 3000 }] })],
  card: [placed(one(20)), placed(one(31, "CUDA_VISIBLE_DEVICES=1")), placed(one(32, "CUDA_VISIBLE_DEVICES=1")),
         placed(one(20, "CUDA_VISIBLE_DEVICES=0,1")), placed(one(20, "CUDA_VISIBLE_DEVICES=3")), placed(one(null)), placed(one(2), NOCARD),
         placed(one(null, "CUDA_VISIBLE_DEVICES=1", ONE)), placed(one(null, "CUDA_VISIBLE_DEVICES=3", ONE)), placed(one(null, "", ONE), NOCARD),
         placed(one(null, "", ONE))],
  auto: [placed(one(30, "", { autoDevice: true })), placed(one(2, "", { autoDevice: true }), NOCARD), placed(one(70, "", { autoDevice: true }))],
  padded: ["00", "01"].map((word) => placed(strata({ ENV: "CUDA_VISIBLE_DEVICES=" + word, STRATA_VRAM_RESERVE_MIB: "4096" }))),
  free: [placed(strata({ ENV: "CUDA_VISIBLE_DEVICES=1" })), placed(strata({ ENV: "CUDA_VISIBLE_DEVICES=1", STRATA_VRAM_RESERVE_MIB: "4096" })),
         placed(strata({ ENV: "CUDA_VISIBLE_DEVICES=1" }, 40000)), placed(strata({ ENV: "CUDA_VISIBLE_DEVICES=1", STRATA_VRAM_RESERVE_MIB: "abc" })),
         placed(strata({ ENV: "CUDA_VISIBLE_DEVICES=3" })), placed(strata({})),
         placed(strata({ ENV: "CUDA_VISIBLE_DEVICES=1" }), { gpus: [{ index: 1 }] })],
  freeEvery: [placed(strataDs({})), placed(strataDs({ ENV: "CUDA_VISIBLE_DEVICES=1" })),
              placed(strataDs({}), { cpu: FN.cpu, gpus: [FN.gpus[0], { index: 1 }] }), placed(strataDs({}), NOCARD),
              placed(strataDs({}), { cpu: FN.cpu, gpus: [FN.gpus[1]] }),
              placed(strataDs({ STRATA_DEVICES: "CUDA1" })), placed(strataDs({ STRATA_DEVICES: "CUDA1,CUDA7" }))],
  freeEveryWords: [M.MachineMap.sizeOf(strataDs({})), M.MachineMap.fitWords(M.CellFit.of(strataDs({})).place(FN)),
                   M.MachineMap.sizeOf(strata({})), M.MachineMap.fitWords(M.CellFit.of(strata({ ENV: "CUDA_VISIBLE_DEVICES=1" })).place(FN)),
                   M.MachineMap.fitWords(M.CellFit.of(strataDs({})).place({ cpu: FN.cpu, gpus: [FN.gpus[1]] }))],
  asks: [placed(asks([0], [21.6])), placed(asks([0, 1], [21.6, 21.6])), placed(asks([1], [32.23])), placed(asks([0], [21.6], true)),
         placed(asks([], [])), placed(asks([0], [21.6]), { gpus: [{ index: 0 }] })],
  ram: [placed(F({ how: "ram", bytes: 2.8 * GIB })), placed(F({ how: "ram", bytes: 60 * GIB })),
        placed(F({ how: "ram", bytes: 2.8 * GIB }), { gpus: [], cpu: { ram: { totalGb: 60.5 } } })],
  none: [placed(F({ how: "", bytes: 2 * GIB })), placed(F({ how: "zzz", bytes: 2 * GIB })), placed(undefined)],
};
out.facts = {
  free: F({ how: "free", bytes: 5, mode: "layer",
            config: { ENV: "A=1", DEVICE: "CUDA1", FIT_TARGET: "2048", TENSOR_SPLIT: "3,1", FIT: "1", N_GPU_LAYERS: "auto", N_CPU_MOE: "2",
                      CPU_MOE: "0", STRATA_VRAM_RESERVE_MIB: 4096 },
            row: { keepsRam: true, vramPlan: { takesFree: true, floorMiB: 6144, reserveField: "STRATA_VRAM_RESERVE_MIB" } } }),
  planned: [F({ how: "card", bytes: 5, planned: true }).source, F({ how: "card", bytes: 5 }).source, F({ row: { autoDevice: true } }).orRam],
  // #661: a package that keeps a RAM budget of experts (the role `experts-in-ram-gib`) reads the rest of them from its file; Strata's row, a row of
  // no roles and no row say no such thing.
  fileSide: [F({ how: "free", row: { keepsRam: true, roleFields: { "experts-in-ram-gib": ["BASALT_RESIDENT_GIB"], context: ["CTX_SIZE"] } } }).fileSide,
             F({ how: "free", row: { keepsRam: true, roleFields: { context: ["CTX_SIZE"], "expert-layers-in-ram": ["N_CPU_MOE"] } } }).fileSide,
             F({ how: "free", row: { keepsRam: true } }).fileSide, F({ how: "free", row: { roleFields: { "experts-in-ram-gib": [] } } }).fileSide, F().fileSide],
  vllm: (({ bytes, source, asks: a, over }) => ({ gb: r2(bytes / GIB), source, asks: a.map((x) => [x.index, r2(x.mib)]), over }))(asks([0, 1], [22.1, 22.1], true)),
  bare: F(),
  asksWeights: F({ how: "asks", cardShare: { cards: [{ index: 0 }, { index: 1 }], perCardGb: [22.1, 22.1], totalGb: 44.2, weightsOver: false, weightsGb: 30, tp: 2, weightsOnCardGb: 15, ridesGb: 0 } })
    .asks.map((a) => [a.index, r2(a.mib), r2(a.weightsMib)]),
};
// Issue #147: what a vLLM figure is — its share of each card it takes, whatever the model weighs — rides on the place, with what the model
// weighs and why it does not fit: a 1.1 GB model at 0.9 of a 24 GB card read «needs ≈21.6 GB».
const shareOf = (said, node = FN) => M.CellFit.of(F({ how: "asks", cardShare: { cards: [{ index: 0 }], perCardGb: [21.6], totalGb: 21.6, weightsOver: false,
                                                                            util: 0.9, weightsGb: 1.1, ...said } })).place(node).share ?? null;
out.share = {
  named: shareOf({ fields: { share: "FRACTION" } }),
  fits: shareOf({}),
  room: shareOf({}, { cpu: FN.cpu, gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 12000 }] }),
  over: shareOf({ weightsOver: true }),
  ram: shareOf({ ridesGb: 100 }),
  unweighed: shareOf({ weightsGb: 0 }),
  notVllm: M.CellFit.of(F({ how: "card", bytes: 2 * GIB })).place(FN).share ?? null,
  facts: F({ how: "asks", cardShare: { cards: [], perCardGb: [], totalGb: 0, util: 0.85, weightsGb: 1.1 } }).share,
};

// The exact plan (1.3.635): a llama.cpp cell whose model the library knows — its weights, its cache, its buffers — laid by the
// cell window's own plan (PlacementPlan.from) against the cards' free room now. A dense 70B of 80 layers, 8 KV heads of 128.
const DENSE = { blockCount: 80, headCount: 64, headCountKv: 8, keyLength: 128, embeddingLength: 8192 };
const MODELS = new Map([["70b.gguf", { path: "70b.gguf", sizeGb: 39.6, ggufMeta: DENSE }], ["bare.gguf", { path: "bare.gguf", sizeGb: 7 }],
                        ["mm.gguf", { path: "mm.gguf", sizeGb: 1.2 }]]);
const L70 = { MODEL_FILE: "70b.gguf", CTX_SIZE: "131072", CACHE_TYPE_K: "q8_0", CACHE_TYPE_V: "q8_0", PARALLEL: "1", BATCH_SIZE: "1024",
              UBATCH_SIZE: "512" };
const exact = (config, how = "spread", extra = {}) => F({ how, bytes: 39.6 * GIB, config: { ...L70, ...config }, models: MODELS, ...extra });
const full = (facts, node = FN) => {
  const p = M.CellFit.of(facts).place(node);
  return { verdict: p.verdict, cards: p.cards.map((c) => [c.index, r2(c.gb), r2(c.weightsGb), r2(c.cacheGb)]),
           ram: [r2(p.ramGb), r2(p.ramWeightsGb), r2(p.ramCacheGb)], need: r2(p.needGb) };
};
const big = exact({});
const told = ({ how, source, bytes, split }) => [how, source, r2(bytes / GIB), split ? [r2(split.weightsGb), r2(split.cacheGb)] : null];
out.exact = {
  facts: told(big), layers: big.model?.layers, noBatch: told(exact({ BATCH_SIZE: "", UBATCH_SIZE: "" })),
  spill: full(big), fits: full(exact({ CTX_SIZE: "4096" })),
  held999: full(exact({ N_GPU_LAYERS: "999" })), held999small: full(exact({ CTX_SIZE: "4096", N_GPU_LAYERS: "999" })),
  kvRam: full(exact({ KV_OFFLOAD: "0" })), ramShort: full(big, { ...FN, cpu: { ram: { totalGb: 16, usedGb: 11 } } }),
  noCard: full(big, NOCARD), noCardSmall: full(exact({ CTX_SIZE: "4096" }), NOCARD), device: full(exact({ CTX_SIZE: "4096", DEVICE: "CUDA1" })),
  silentCard: full(big, { cpu: FN.cpu, gpus: [{ index: 0, memoryTotalMiB: 24576 }, FN.gpus[1]] }), moe: full(exact({ CPU_MOE: "1" })),
  unknownModel: told(exact({ MODEL_FILE: "nope.gguf" })), headless: told(exact({ MODEL_FILE: "bare.gguf" }, "spread", { bytes: 7 * GIB })),
  cpu: told(exact({ CTX_SIZE: "4096" }, "ram")), cpuPlaced: full(exact({ CTX_SIZE: "4096" }, "ram")),
  noModels: told(F({ how: "spread", bytes: 39.6 * GIB, config: L70 })), projector: told(exact({ MMPROJ_FILE: "mm.gguf" })),
  asks: full(F({ how: "asks", cardShare: { cards: [{ index: 0 }, { index: 1 }], perCardGb: [22.1, 22.1], totalGb: 44.2, weightsOver: false, weightsGb: 30, tp: 2, weightsOnCardGb: 15, ridesGb: 0 } })),
};
// A speculative draft (2026-11-07): the exact plan weighs its file with the model's, lays it on top of what the model takes (weights,
// for the lanes' dashes), and the size says its own cache is not counted. The cell's own field names it — no controller default.
{
  const MD = new Map([...MODELS, ["mtp-70b.gguf", { path: "mtp-70b.gguf", kind: "draft", sizeGb: 1.28, ggufMeta: { blockCount: 80 } }]]);
  const drafted = (config, how = "spread", defaults = {}) => F({ how, bytes: 39.6 * GIB, models: MD, defaults,
    config: { ...L70, CTX_SIZE: "4096", SPEC_TYPE: "draft-mtp", SPEC_DRAFT_MODEL_FILE: "mtp-70b.gguf", ...config } });
  const plain = exact({ CTX_SIZE: "4096" });
  out.draft = {
    told: told(drafted({})), plain: told(plain), placed: full(drafted({})), placedPlain: full(plain), ram: full(drafted({ SPEC_DRAFT_N_GPU_LAYERS: "0" })),
    none: told(drafted({ SPEC_TYPE: "none" })), ngram: told(drafted({ SPEC_TYPE: "ngram-mod" })), unsized: told(drafted({ SPEC_DRAFT_MODEL_FILE: "nope-mtp.gguf" })),
    byDefault: told(drafted({ SPEC_DRAFT_MODEL_FILE: "" }, "spread", { SPEC_DRAFT_MODEL_FILE: "mtp-70b.gguf" })),
    cpu: full(drafted({}, "ram")), cpuPlain: full(exact({ CTX_SIZE: "4096" }, "ram")),
    words: [M.MachineMap.sizeOf(drafted({})), M.MachineMap.sizeOf(drafted({ SPEC_DRAFT_MODEL_FILE: "nope-mtp.gguf" })), M.MachineMap.sizeOf(plain),
            M.MachineMap.sizeOf(drafted({ SPEC_TYPE: "none" }))],
  };
}
// A build on values (#651 step 5, the coordinator's variant 1): the bench weighs it by the words of its values the controller laid on its
// config (`roleWords`), by llama.cpp's registry row, never by the fields its move left — its window, slots, caches, batches, its cache's
// place and its draft. A role whose holder changed is read by the word the controller lays for the new holder.
{
  const LLAMA_ROW = JSON.parse(process.env.LLAMA_ROW);
  const MD = new Map([...MODELS, ["mtp-70b.gguf", { path: "mtp-70b.gguf", kind: "draft", sizeGb: 1.28, ggufMeta: { blockCount: 80 } }]]);
  // The fields its move left say a long window, f16, three slots, a small batch, its cache on the cards and a draft. Its values say a short
  // window, q8_0, one slot, larger batches and no draft (`none`); the draft's file is a field of the build's own, which a value never says.
  const LEFT = { ...L70, CTX_SIZE: "131072", CACHE_TYPE_K: "f16", CACHE_TYPE_V: "f16", PARALLEL: "3", BATCH_SIZE: "256", UBATCH_SIZE: "256",
                 KV_OFFLOAD: "1", SPEC_TYPE: "draft-mtp", SPEC_DRAFT_MODEL_FILE: "mtp-70b.gguf" };
  const WORDS = { context: "4096", "kv-cache": "q8_0", parallel: "1", batch: "1024", ubatch: "512", "draft-type": "none" };
  const onValues = (words, how = "spread") => F({ how, bytes: 39.6 * GIB, models: MD, row: LLAMA_ROW, config: { ...LEFT, roleWords: words } });
  out.onValues = {
    words: told(onValues(WORDS)), asFields: told(exact({ CTX_SIZE: "4096" })),
    placed: full(onValues(WORDS)), placedFields: full(exact({ CTX_SIZE: "4096" })),
    // The holder of the window changed: the controller lays the word of the alias that holds it now.
    moved: told(onValues({ ...WORDS, context: "131072" })), movedFields: told(big),
    kvRam: full(onValues({ ...WORDS, "kv-offload": "false" })), kvRamFields: full(exact({ CTX_SIZE: "4096", KV_OFFLOAD: "0" })),
    draft: told(onValues({ ...WORDS, "draft-type": "draft-mtp" })),
    draftFields: told(F({ how: "spread", bytes: 39.6 * GIB, models: MD, config: { ...L70, CTX_SIZE: "4096", SPEC_TYPE: "draft-mtp", SPEC_DRAFT_MODEL_FILE: "mtp-70b.gguf" } })),
    // negative: a build on fields reads its fields with the row as without it.
    fields: told(F({ how: "spread", bytes: 39.6 * GIB, models: MD, row: LLAMA_ROW, config: L70 })), fieldsBare: told(big),
    // negative: the place's own fields are no role and stay the build's own — DEVICE pins a card on values as on fields.
    device: full(F({ how: "spread", bytes: 39.6 * GIB, models: MD, row: LLAMA_ROW, config: { ...LEFT, DEVICE: "CUDA1", roleWords: WORDS } })),
    deviceFields: full(exact({ CTX_SIZE: "4096", DEVICE: "CUDA1" })),
  };
}
out.rides = {
  fits: full(ridesCell(12)), none: full(ridesCell(0)), short: full(ridesCell(200)), blind: full(ridesCell(200), { ...FN, cpu: { ram: { totalGb: 60, usedGb: null } } }),
  over: full(ridesCell(12, { over: true })),
  words: M.MachineMap.fitWords(M.CellFit.of(ridesCell(12)).place(FN)), tone: M.MachineMap.fitTone("rides"),
  // What the trips cost (DecodeSpeed), where the start's placement could count it: said with the weights left in RAM, and only then.
  speedWords: M.MachineMap.fitWords(M.CellFit.of(ridesCell(12, { speed: { now: 4.77, full: 192, slower: 40.3 } })).place(FN)),
  speedNone: M.CellFit.of(ridesCell(0, { speed: { now: 192, full: 192, slower: 1 } })).place(FN).speed ?? null,
  speedFacts: [F({ how: "asks", cardShare: { cards: [], perCardGb: [], totalGb: 0, ridesGb: 3, speed: { now: 4.77, full: 192, slower: 40.3 } } }).speed,
               F({ how: "asks", cardShare: { cards: [], perCardGb: [], totalGb: 0, ridesGb: 3 } }).speed],
  keeps: [F({ how: "asks", row: { keepsRam: true }, cardShare: { cards: [], perCardGb: [], totalGb: 0, ridesGb: 0 } }).keepsRam, F({ how: "asks", row: { keepsRam: true }, cardShare: { cards: [], perCardGb: [], totalGb: 0, ridesGb: 5 } }).keepsRam,
          F({ how: "free", row: { keepsRam: true } }).keepsRam, F({ how: "asks", row: {}, cardShare: { cards: [], perCardGb: [], totalGb: 0, ridesGb: 5 } }).keepsRam],
  said: F({ how: "asks", cardShare: { cards: [], perCardGb: [], totalGb: 0, ridesGb: 7.5 } }).ridesGb,
  field: F({ how: "asks", config: { CPU_OFFLOAD_GB: "7.5" }, cardShare: { cards: [], perCardGb: [], totalGb: 0, fields: { offload: "CPU_OFFLOAD_GB" } } }).fields.CPU_OFFLOAD_GB,
};
// Issue #417: a share of each card is the rule of its engine's row (vramPlan.share), not of the id "vllm". The facts carry the engine that takes
// it and the fields it says it by (memory.js CardShare), and the field its weights in RAM are set by is read under that field's own name.
{
  const SHARER = { cards: [], perCardGb: [], totalGb: 0, util: 0.5, weightsGb: 2, engine: "Sharer",
                   fields: { share: "MEM_FRACTION", cards: "TP_SIZE", offload: "OFFLOAD_GIB", context: "", cache: "" } };
  const extra = (facts) => Object.keys(facts.fields).filter((key) => !M.CellFit.FIELDS.includes(key));
  const own = F({ how: "asks", config: { OFFLOAD_GIB: "7.5", CPU_OFFLOAD_GB: "3" }, cardShare: SHARER });
  const bare = F({ how: "asks", config: { OFFLOAD_GIB: "7.5" }, cardShare: { ...SHARER, fields: { ...SHARER.fields, offload: "" } } });
  const none = F({ how: "asks", config: { CPU_OFFLOAD_GB: "7.5" } });
  out.shareFacts = { share: own.share, offload: own.fields.OFFLOAD_GIB, extra: [extra(own), extra(bare), extra(none)] };
}
// The chosen stopped cell drawn on the lanes: its weights and, paler, its cache and buffers, where the plan lays each.
const XN = { ...FN, servers: [cell(22020, "stopped")] };
const xcell = (fit) => new Map([["c22020", { key: "x:22020", name: "Hermes", group: "bench", fit, jobs: ["llm"], launch: "a" }]]);
const dashes = (fit) => new M.MachineMap(XN, { cells: xcell(fit), chosen: "c22020" }).lanes()
  .map((lane) => lane.blocks.filter((b) => String(b.kind || "").startsWith("estimate")).map((b) => [b.kind, r2(b.value), b.name, b.figure, b.title]));
const xmap = new M.MachineMap(XN, { cells: xcell(big), chosen: "c22020" });
out.exactGhost = { spill: dashes(big), kvRam: dashes(exact({ KV_OFFLOAD: "0" })), byFiles: dashes(F({ how: "spread", bytes: 39.6 * GIB, config: L70 })),
                   words: [xmap.sizeWords(XN.servers[0]), M.MachineMap.fitWords(xmap.fit(XN.servers[0])), xmap.benchVerdict(XN.servers[0]).words],
                   kvRamWords: M.MachineMap.fitWords(new M.MachineMap(XN, { cells: xcell(exact({ KV_OFFLOAD: "0" })) }).fit(XN.servers[0])),
                   html: xmap.lanesHtml() };

// The cells in the list of models, on a machine whose first card holds 2 GB of something else.
const BN = {
  id: "bench", name: "Bench", role: "host", online: true, cpu: { ram: { totalGb: 60.5, usedGb: 8.7 } },
  gpus: [{ index: 0, name: "NVIDIA GeForce RTX 3090", memoryTotalMiB: 24576, memoryUsedMiB: 2048 },
         { index: 1, name: "NVIDIA GeForce RTX 5090", memoryTotalMiB: 32607, memoryUsedMiB: 0 }],
  servers: [
    cell(22001, "running", { gpuMem: {}, ramBytes: 0.6 * GIB }),
    cell(22017, "downloading", { downloadingFile: "voice.safetensors", downloadedBytes: 4 * GIB, totalBytes: 8 * GIB }),
    // Being stopped, as the page reads it (cell-stop.js CellStop.over, issue #124), and nobody measured what it held: no piece, no place.
    cell(22011, "stopping", { stopping: { places: [], measured: false, freed: false } }), cell(22012, "starting"),
    cell(22020, "stopped"), cell(22014, "stopped"), cell(22026, "stopped"), cell(22009, "stopped"), cell(22023, "stopped"),
    cell(22018, "error"), cell(22030, "reserved"), cell(22005, "stopped"),
  ],
};
const start = (id) => `data-node-cell-play="bench" data-cell-id="${id}"`;
const facts = (n, extra) => [`c${n}`, { key: `c${n}`, name: "", window: true, group: "bench", stop: "", stopTitle: "Not running",
                                                launch: start(`c${n}`), playTitle: "Start server", reason: "", jobs: [], runner: "llama.cpp", fit: {}, ...extra }];
const BCELLS = new Map([
  // A cell that runs has a size of its own too: it is drawn by what it holds, never dashed.
  facts(22001, { name: "Qwen3-Embedding-0.6B", group: "holds", stop: 'data-node-cell-stop="bench" data-cell-id="c22001"', stopTitle: "Stop server",
                 launch: "", jobs: ["embed"], fit: spread(0.6) }),
  facts(22017, { name: "voice-clone", group: "coming", launch: "", jobs: ["tts"] }),
  facts(22011, { name: "gemma", group: "holds", launch: "", jobs: ["llm"] }),
  facts(22012, { name: "", group: "coming", launch: "", jobs: ["llm"] }),
  facts(22020, { name: "Hermes-4-70B", jobs: ["llm"], fit: spread(39.6), ctx: { set: 32768, max: 131072 }, repo: "lmstudio-community/Hermes-4-70B-GGUF",
                 model: "Hermes-4-70B-GGUF", listed: "Hermes-4-70B-GGUF", rating: 8 }),
  facts(22014, { name: "Strata <Kimi>", jobs: ["llm"], runner: "Strata", ctx: { set: 65536, max: 0 }, repo: "  a&b/<c>  ", listed: "Strata-Kimi",
                 fit: F({ how: "free", bytes: 120 * GIB, config: { ENV: "CUDA_VISIBLE_DEVICES=1" },
                          row: { keepsRam: true, vramPlan: { takesFree: true, floorMiB: 6144, reserveField: "STRATA_VRAM_RESERVE_MIB" } } }) }),
  facts(22026, { name: "Qwen3-TTS", jobs: ["tts"], runner: "Qwen3-TTS", fit: F({ how: "card", bytes: 31 * GIB, planned: true }) }),
  facts(22009, { name: "Llama-3.3-70B", jobs: ["llm"], fit: spread(70.7), ctx: { set: 196608, max: 131072 } }),
  facts(22023, { name: "bge-m3", jobs: ["embed"], fit: F({ how: "ram", bytes: 0.3 * GIB }) }),
  facts(22018, { name: "whisper", jobs: ["asr"], runner: "whisper", reason: "exit 1: CUDA out of <memory>", fit: one(3) }),
  facts(22030, { name: "Reserved assembly", jobs: [], launch: "", playTitle: "Choose a model first", fit: spread(null) }),
  facts(22005, { name: "ollama-qwen", jobs: ["llm", "nonsense"], runner: "Ollama", fit: F({ how: "" }) }),
]);
const bmap = (chosen = "") => new M.MachineMap(BN, { cells: BCELLS, chosen });
const bm = bmap();
// The list beside the rack: only three groups (issue #22) — running, coming, and the picked model's stopped assemblies; each row opens
// with what it says and does; the list of models under it picks. To read a model's stopped configurations, pick it.
const listOf = (map, job = "", picked = "") => {
  const choice = new MM.MachineModelsChoice();
  choice.job = job;
  if (picked) choice.pick(picked);
  const shownMap = new M.MachineMap(map.node, { cells: map.cells, chosen: map.chosen, picked });
  const m = new MM.MachineModels({ map: shownMap, ratings: { "Hermes-4-70B-GGUF": 8 }, choice });
  return shownMap.lanesHtml() + shownMap.rackListHtml() + m.listHtml();
};
// The machine page as it is drawn with the builder (workspace): a row opens the cell window, not an inline part of its own (issue #69).
const listOfWs = (map, job = "", picked = "") => {
  const choice = new MM.MachineModelsChoice();
  choice.job = job;
  if (picked) choice.pick(picked);
  const shownMap = new M.MachineMap(map.node, { cells: map.cells, chosen: map.chosen, picked });
  shownMap.workspace = true;
  const m = new MM.MachineModels({ map: shownMap, ratings: { "Hermes-4-70B-GGUF": 8 }, choice });
  return shownMap.lanesHtml() + shownMap.rackListHtml() + m.listHtml();
};
out.bench = { order: bm.bench().map((s) => s.cellId), standing: bm.standing().map((s) => s.cellId), coming: bm.coming().map((s) => s.cellId),
              jobs: MM.MachineModels.works(new MM.MachineModels({ map: bm }).lines()), html: listOf(bm, "", "Hermes-4-70B-GGUF"), noPick: listOf(bm),
              cellJobs: bm.bench().map((s) => [s.cellId, (BCELLS.get(s.cellId)?.jobs || []).join(" ")]),
              every: bm.everyCell().map((s) => s.cellId),
              sizes: ["c22020", "c22014", "c22026", "c22005"].map((p) => bm.sizeWords(BN.servers.find((s) => s.cellId === p))) };
out.bench.tts = listOf(bm, "tts", "Hermes-4-70B-GGUF");
out.bench.stale = listOf(bm, "voice-chat", "Hermes-4-70B-GGUF");
out.bench.strata = listOf(bm, "", "Strata-Kimi");
out.bench.htmlWs = listOfWs(bm, "", "Hermes-4-70B-GGUF");
out.bench.strataWs = listOfWs(bm, "", "Strata-Kimi");
out.bench.ttsWs = listOfWs(bm, "tts", "Hermes-4-70B-GGUF");
// The config card keeps only the hash, the let-go and the plan's last line (issue #56): the identity and the context it used to repeat are the
// cell window's now — read them there, where the page draws them when the cell is inspected.
out.bench.hermesWindow = partsOf(bm, BN.servers.find((s) => s.cellId === "c22020"));
out.bench.strataWindow = partsOf(bm, BN.servers.find((s) => s.cellId === "c22014"));
out.bench.shown = ["llm", "tts", ""].map((job) => MM.MachineModels.workShown(new MM.MachineModels({ map: bm }).lines(), job));
out.bench.models = new MM.MachineModels({ map: bm }).lines().map((l) => [l.name, l.cells, l.shownJobs.join(" ")]);
out.bench.empty = listOf(new M.MachineMap({ ...BN, servers: [] }, { cells: BCELLS }));
// Every cell works or is on its way (1.3.659): the list shows them, with what they do — the bench said "nothing stands idle" and showed none.
out.bench.working = listOf(new M.MachineMap({ ...BN, servers: BN.servers.filter((s) => ["running", "downloading"].includes(s.phase)) }, { cells: BCELLS }));
// Issue #39: the downloading model's row carries the copy's share, and the legend renders it as a fill.
out.bench.fill = bm.rack.legend(bm.lanes()).filter((r) => r.owner === "c22017").map((r) => r.fill);
out.bench.fillHtml = listOf(bm, "", "Hermes-4-70B-GGUF");
// A cell that holds its memory and loads its weights, or whose engine does not answer: its row says that, not "running".
const WB = { ...BN, servers: [cell(22040, "warming", { gpuMem: { 0: 8192 } }), cell(22041, "broken", { gpuMem: { 1: 4096 } }), cell(22042, "running")] };
const wbm = new M.MachineMap(WB, { cells: new Map() });
out.bench.verdicts = WB.servers.map((s) => [wbm.benchVerdict(s), wbm.benchSize(s)]);
// A cell loading its weights, and one whose start reads its model, measured by their scout (2.43, 1.3.662): how far, how fast, how long.
const LB = { ...BN, servers: [cell(22050, "warming", { gpuMem: { 0: 8192 }, readBytes: 12 * GIB, modelBytes: 42 * GIB, readBytesPerSec: 480 * 2 ** 20 }),
                              cell(22051, "starting", { readBytes: 3 * GIB, readBytesPerSec: GIB }), cell(22052, "starting")] };
const lbm = new M.MachineMap(LB, { cells: new Map() });
out.bench.load = { warming: lbm.benchVerdict(LB.servers[0]).words, starting: lbm.comingWords(LB.servers[1]), still: lbm.comingWords(LB.servers[2]) };
out.bench.load.resolving = lbm.comingWords(cell(22053, "resolving"));
out.bench.groups = ["running", "warming", "broken", "downloading", "starting", "loading", "resolving", "stopping", "stopped", "error", "reserved", ""]
  .map((phase) => M.MachineMap.groupOf(phase));
const ghostOf = (cellId) => bmap(cellId).lanes().map((lane) => lane.blocks.filter((b) => b.kind === "estimate")
  .map((b) => [r2(b.value), b.figure, b.name, b.title]));
const freeOf = (chosen) => bmap(chosen).lanes().map((lane) => [lane.free, lane.freeTitle]);
out.ghost = { hermes: ghostOf("c22020"), spill: ghostOf("c22009"), strata: ghostOf("c22014"), none: ghostOf("c22026"), running: ghostOf("c22001"),
              reserved: ghostOf("c22030"), lanesHtml: bmap("c22020").lanesHtml(),
              free: { hermes: freeOf("c22020"), spill: freeOf("c22009"), none: freeOf("") } };
out.benchLegend = lgRows(bm).map((r) => [r.name, r.figure, r.where, r.doing, r.t, r.tId, r.title]);
out.benchLegendShape = lgShape(bm);
out.bpanels = rowsOf(bmap("c22020"));
out.bRowStops = Object.fromEntries(bm.bench().map((server) => [server.cellId, bm.stopHtml(server)]));
out.browPanels = rowPanelsOf(bmap("c22020"));
// The window keeps what the compact row no longer says (issue #50): the settings line, the note, the placement verdict and Start.
{
  const setNode = { id: "box", cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 0 }],
                    servers: [cell(22060, "stopped", { slotConfig: { PARALLEL: "1", BATCH_SIZE: "1024" } })] };
  const setCells = new Map([["c22060", { key: "c22060", name: "Set", runner: "llama.cpp", group: "bench", stop: "",
                                          launch: 'data-node-cell-play="box" data-cell-id="c22060"', playTitle: "Start server",
                                          fit: F({ how: "card", bytes: 2 * GIB }), listed: "Set-GGUF", quant: "Q4" }]]);
  STATE.setTopology({ cellNotes: { c22060: "signed by the owner" } });
  const setMap = new M.MachineMap(setNode, { cells: setCells, picked: "Set-GGUF" });
  setMap.workspace = true; // the machine page has the builder: the row opens the cell window, not an open part of its own (issue #69)
  out.dedupe = { window: partsOf(setMap, setNode.servers[0]), row: UP.RackLegend.item(setMap.rack.configRow(setNode.servers[0], new Map())), legend: setMap.rackListHtml() };
  // Issue #101, #110: the window's one number, said for what it is — the cell's own; a row of no cell names none.
  out.ids = { window: out.dedupe.window, none: M.MachineMap.cellIdHtml(""), line: setMap.identityLineHtml({ cellId: "" }) };
  // Issue #104, stage 2: the window's own helpers are gone with it — its facts, its lines, its × beside the number.
  out.gone = [typeof setMap.moreHtml, typeof setMap.cellLinesHtml, typeof setMap.configDeleteHtml];
  // Issue #110: a copy saved twice says which cell it repeats; the start of a launch the machine keeps already names the kept cell.
  // Issue #122: which cell a copy repeats is the controller's word on its row (`sameAs`), not a rule of the page: a row whose config reads
  // like another's but that the controller names nothing for is marked nothing.
  const twins = { ...setNode, servers: [cell(22060, "stopped", { slotConfig: { MODEL_FILE: "s.gguf", PARALLEL: "1", MODEL_NAME: "a" }, sameAs: "c22061" }),
                                       cell(22061, "stopped", { slotConfig: { MODEL_FILE: "s.gguf", PARALLEL: "1", MODEL_NAME: "b", MAIN_GPU: "0" }, sameAs: "c22060" }),
                                       cell(22062, "stopped", { slotConfig: { MODEL_FILE: "s.gguf", PARALLEL: "2" }, sameAs: null }),
                                       cell(22063, "stopped", { slotConfig: { MODEL_FILE: "s.gguf", PARALLEL: "1" }, sameAs: null })] };
  const twinMap = new M.MachineMap(twins, { cells: new Map([["c22060", { fullName: "acme/Set · Q4" }]]), picked: "Set-GGUF" });
  out.twins = { first: twinMap.twinOf(twins.servers[0]), second: twinMap.twinOf(twins.servers[1]), other: twinMap.twinOf(twins.servers[2]),
                unsaid: twinMap.twinOf(twins.servers[3]), unknown: twinMap.twinOf({ cellId: "c22064" }),
                row: twinMap.rack.configRow(twins.servers[1], new Map()).name, alone: twinMap.rack.configRow(twins.servers[2], new Map()).name,
                question: twinMap.sameQuestion({ cellId: "new", phase: "stopped", virtual: true }, "c22060"), runs: twinMap.sameRuns("c22060") };
  // The compact row of a saved assembly has no chip of its quant and no card of it (issue #73): the block's Quant step tells of it (issue #749,
  // test_js_quant_step.py).
  out.quantRowLines = setMap.rowLinesHtml(setNode.servers[0]);
  STATE.setTopology(null);
}
// The loaded quant's chip and card in the cell window (issue #73, the owner's choice «чип + карточка», 2026-11-14): the chip beside the
// quant's name, the card at the end of the line, shut until its chip is pressed. Which card is open is the page's QuantCard, not a drawing's.
{
  const QC = await import("../static/js/quant-card.js");
  const card = new QC.QuantCard();
  const of = (q, id = "c1") => card.pieces(q, id);
  const shut = of("IQ3_XXS");
  const opened = card.toggle("c1");
  const open = of("IQ3_XXS"), other = of("IQ3_XXS", "c2");
  const closed = card.toggle("c1");
  const again = of("IQ3_XXS");
  // A press on a chip, through the one listener on the document: its card opens where it stands, and the second press shuts it.
  const handlers = [];
  const cardEl = { hidden: true };
  const chipEl = { dataset: { quantCard: "c7" }, attrs: {}, setAttribute(k, v) { this.attrs[k] = v; },
                   getAttribute(k) { return k === "aria-controls" ? "quantCard-c7" : this.attrs[k]; } };
  const docFake = { addEventListener: (type, fn) => { if (type === "click") handlers.push(fn); },
                    getElementById: (id) => (id === "quantCard-c7" ? cardEl : null) };
  card.bind(docFake); card.bind(docFake);
  const press = (hit) => handlers.forEach((fn) => fn({ target: { closest: (sel) => (sel === "[data-quant-card]" ? hit : null) }, preventDefault() {} }));
  press(chipEl);
  const afterOne = { hidden: cardEl.hidden, expanded: chipEl.attrs["aria-expanded"], openFor: card.openFor };
  press(chipEl);
  const afterTwo = { hidden: cardEl.hidden, expanded: chipEl.attrs["aria-expanded"], openFor: card.openFor };
  press(null);
  const elsewhere = { hidden: cardEl.hidden, openFor: card.openFor };
  out.quantCard = { shut, opened, open, other, closed, again, listeners: handlers.length, afterOne, afterTwo, elsewhere,
                    ud: of("UD-IQ4_XS"), q4km: of("Q4_K_M"), f16: of("F16"), top: of("Q8_K_XL"), bare: of("Q4"),
                    unknown: of("NOT_A_QUANT"), empty: of(""), mxfp4: of("MXFP4") };
}
out.bsubs = Object.fromEntries(["c22017", "c22011", "c22012", "c22014", "c22009", "c22023", "c22018", "c22030", "c22005"]
  .map((p) => { const s = BN.servers.find((x) => x.cellId === p); return [p, [bm.benchSize(s), bm.benchVerdict(s).words].filter(Boolean).join(" · ")]; }));

// The choice, bound on a document: a stopped cell's choice draws the board again; a press on a cell's own button chooses nothing.
const blisteners = [];
let bredraws = 0;
const bfocused = [];
const bdoc = {
  addEventListener: (type, fn) => blisteners.push([type, fn]),
  querySelector: (sel) => {
    if (sel.startsWith(".fold-slot")) return {};
    const m = sel.match(/^\[data-t="([^"]+)"\]\[data-machine-pick="([^"]+)"\]$/);
    return m ? { focus: (how) => bfocused.push(`${m[1]}:${m[2]}${how?.preventScroll ? "" : ", the page scrolled to it"}`) } : null;
  },
  querySelectorAll: () => [],
};
const bpick = new M.MachinePick();
bpick.know(BCELLS);
const bsaved = [];
const bnotes = [];
let brefuse = false;
bpick.bind(bdoc, { redraw: () => { bredraws += 1; }, notify: (words) => bnotes.push(words),
                   save: async (model, rating) => { bsaved.push([model, rating]); if (brefuse) throw new Error("refused"); } });
const bclick = (target) => blisteners.forEach(([, fn]) => fn({ target: { closest: (sel) => target[sel] || null }, preventDefault() {} }));
const onPick = (cellId, hook) => ({ "[data-machine-pick]": { dataset: { machinePick: cellId, t: hook } } });
const onOwn = (cellId) => ({ "[data-machine-own]": {}, ...onPick(cellId, "machine-map-legend") });
bclick(onPick("c22020", "machine-map-legend"));
const chosenStopped = { cellId: bpick.cellId, redraws: bredraws, focus: [...bfocused] };
bclick(onPick("c22001", "machine-map-block"));
const leftStopped = { cellId: bpick.cellId, redraws: bredraws, focus: [...bfocused] };
bclick(onPick("c22011", "machine-map-legend"));
const runningToComing = { cellId: bpick.cellId, redraws: bredraws };
// A click anywhere on a cell's row chooses it, as the chip of its name does; on its Window, Start or Stop it only does that.
const beforeRow = bredraws;
bclick(onPick("c22026", "machine-map-legend"));
const rowChosen = { cellId: bpick.cellId, redraws: bredraws - beforeRow };
bclick(onOwn("c22009"));
const ownPressed = { cellId: bpick.cellId, redraws: bredraws - beforeRow };
bclick(onPick("c22026", "machine-map-legend"));
const rowLetGo = { cellId: bpick.cellId, redraws: bredraws - beforeRow };
out.bbind = { chosenStopped, leftStopped, runningToComing, rowChosen, ownPressed, rowLetGo,
              standing: ["c22020", "c22001", "c22011", "", "c22999"].map((p) => bpick.standing(p)) };
out.oldJob = [typeof bpick.narrow, typeof bpick.showJob, "job" in bpick];
// A like or a dislike of a model, counted (issue #180): a press moves the model's number, shown at once on every card of the model and
// kept by the controller; refused, the number goes back and the reason is said; it chooses nothing.
BCELLS.get("c22014").model = "strata"; BCELLS.get("c22001").model = "strata";
const rateEl = (kind, model) => { const e = { dataset: { modelRate: kind, modelRateFor: model }, attrs: {}, cls: new Set() };
  e.classList = { toggle: (c, on) => (on ? e.cls.add(c) : e.cls.delete(c)) }; e.setAttribute = (k, v) => { e.attrs[k] = v; }; return e; };
// The box a press writes (model-rating.js `mark`): the two buttons and their number of presses stand in one box.
const rateBox = (els, presses = 0) => {
  const count = { dataset: { tState: presses > 0 ? "like" : presses < 0 ? "dislike" : "", tScore: String(presses) }, hidden: Math.abs(presses) < 2, textContent: `×${Math.abs(presses)}` };
  const box = { count, querySelector: (sel) => (sel.includes("model-mark-count") ? count : null), querySelectorAll: () => els,
                closest: (sel) => (sel === ".model-mark-box" ? box : null) };
  for (const e of els) e.closest = (sel) => (sel === ".model-mark-box" ? box : null);
  return box;
};
const rateLook = (e) => [e.attrs["aria-pressed"], e.cls.has("is-on")];
const settled = async () => { for (let i = 0; i < 5; i += 1) await Promise.resolve(); };   // the harness holds the timers: microtasks only
const likeIt = rateEl("like", "strata"), dislikeIt = rateEl("dislike", "strata"), hermesOn = rateEl("like", "Hermes-4-70B-GGUF"), refusedEl = rateEl("dislike", "Hermes-4-70B-GGUF");
const strataBox = rateBox([likeIt, dislikeIt]), hermesBox = rateBox([hermesOn, refusedEl], 8);
bdoc.querySelectorAll = ((was) => (sel) => (sel === "[data-model-rate-for]" ? [likeIt, dislikeIt, hermesOn, refusedEl] : was ? was(sel) : []))(bdoc.querySelectorAll?.bind(bdoc));
const rateFacts = () => [BCELLS.get("c22014").rating, BCELLS.get("c22001").rating, BCELLS.get("c22020").rating];
const pickBefore = bpick.cellId;
const redrawsBefore = bredraws;
blisteners.forEach(([, fn]) => fn({ target: { closest: (sel) => (sel === "[data-model-rate]" ? likeIt : null) }, preventDefault() {} }));
await settled();
const pressed = { looks: [rateLook(likeIt), rateLook(dislikeIt)], number: strataBox.count.textContent, other: hermesOn.attrs["aria-pressed"] ?? null, saved: [...bsaved], facts: rateFacts(), cellId: bpick.cellId === pickBefore, redraws: bredraws - redrawsBefore };
const saver = { save: async (model, kind) => { bsaved.push([model, kind]); }, root: bdoc };
await bpick.rate(likeIt, saver);
const again = { looks: [rateLook(likeIt), rateLook(dislikeIt)], number: strataBox.count.textContent, saved: bsaved.slice(-1), facts: rateFacts() };
await bpick.rate(dislikeIt, saver);
const changed = { looks: [rateLook(likeIt), rateLook(dislikeIt)], number: strataBox.count.textContent, saved: bsaved.slice(-1), facts: rateFacts() };
await bpick.rate(dislikeIt, saver);
const balanced = { looks: [rateLook(likeIt), rateLook(dislikeIt)], hidden: strataBox.count.hidden, number: strataBox.count.textContent, facts: rateFacts() };
const refusedAnswer = await bpick.rate(refusedEl, { save: async () => { throw new Error("no such model"); }, notify: (w) => bnotes.push(w), root: bdoc });
const refused = { answer: refusedAnswer, look: rateLook(refusedEl), other: rateLook(hermesOn), number: hermesBox.count.textContent, facts: rateFacts(), notes: [...bnotes] };
out.singleMark = [];
for (const [score, kind] of [[1, "like"], [-1, "dislike"]]) {
  const button = rateEl(kind, "no-local-build");
  const box = rateBox([button], score);
  const marks = [];
  await bpick.rate(button, { save: async () => { throw Error("refused"); }, marked: (_, n) => marks.push(n) });
  out.singleMark.push([marks, rateLook(button), box.count.hidden, box.count.dataset.tScore]);
}
const sent = bsaved.length;
const unknown = [await bpick.rate(rateEl("like", ""), saver)];
out.rate = { pressed, again, changed, balanced, refused, unknown, sent: bsaved.length - sent };
// The rating test named two cells' model folder ("strata") to rate by it. The storage signature reads the model folder too (issue #16), so give
// the fixture back its model-less state for the tests that follow — a real cell's model folder and its listed name always agree.
delete BCELLS.get("c22014").model; delete BCELLS.get("c22001").model;

// The rows' sizes and verdicts and the chips of the cells on their way, kept current in place. What the patch finds is what the page drew: a
// span read off the head's own HTML, so that a row that stops writing the names the patch looks for has nothing to be found by.
// The block draws the cells of the model picked, so the page needs a pick to draw every cell once. Since issue #50 a working cell's row keeps
// its size and status; a standing cell's placement verdict is the launch block's. Since issue #56 a configuration's card draws no size at all —
// its only copy is the Place node's (issue #104: the block's parts, partsOf), drawn here beside the row as the page draws it when the assembly is
// shown; the patch keeps every copy the page drew current, and writes no copy it did not.
const bchoice = new MM.MachineModelsChoice();
bchoice.pick("Hermes-4-70B-GGUF");
const bhead = (node) => { const h = new M.MachineHead(node, { cells: BCELLS, chosen: "", choice: bchoice }); h.map.workspace = true; return h; };
const span = (cls, state, words) => {
  const e = { dataset: { tState: state }, className: cls, writes: 0, _text: words.replace(/&#39;/g, "'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&") };
  Object.defineProperty(e, "textContent", { get: () => e._text, set: (v) => { e._text = v; e.writes += 1; } });
  return e;
};
const FIT_SPAN = /<span class="(machine-bench-fit machine-bench-fit--\w+)" data-machine-bench-fit="([^"]+)" data-t-state="(\w+)"[^>]*>([^<]*)<\/span>/g;
const SIZE_SPAN = /<span class="machine-bench-size" data-machine-bench-size="([^"]+)">([^<]*)<\/span>/g;
const spansOf = (html) => Object.fromEntries([...html.matchAll(FIT_SPAN)].map(([, cls, id, state, words]) => [id, span(cls, state, words)]));
const sizesOf = (html) => Object.fromEntries([...html.matchAll(SIZE_SPAN)].map(([, id, words]) => [id, span("", "", words)]));
const drawnHtml = bhead(BN).html();
// The machine page has the builder (workspace): a row opens nothing inline, so the size and verdict are the launch block's (issue #69). Gather
// the running/coming cells' parts as the page draws them when shown — the patch keeps every copy the page drew current, and writes no other.
const rowCells = lg(bmap()).filter((r) => r.t === "machine-map-legend" && r.owner).map((r) => r.owner);
const rowWindows = rowCells.map((id) => partsOf(bmap(), BN.servers.find((s) => s.cellId === id))).join("");
const spans = spansOf(drawnHtml + rowWindows);
const sizes = sizesOf(drawnHtml + rowWindows);
const windowHtml = partsOf(bmap(), BN.servers.find((s) => s.cellId === "c22020"));
const winSpans = spansOf(windowHtml);
const winSizes = sizesOf(windowHtml);
const bpage = drawn(bhead(BN));
const broot = { querySelector: (sel) => (sel === "[data-machine-map]" ? bpage : null),
                querySelectorAll: (sel) => {
                  const m = sel.match(/^\[data-machine-bench-fit="([^"]+)"\]$/);
                  if (m) return [spans[m[1]], winSpans[m[1]]].filter(Boolean);
                  const z = sel.match(/^\[data-machine-bench-size="([^"]+)"\]$/);
                  return z ? [sizes[z[1]], winSizes[z[1]]].filter(Boolean) : [];
                } };
const blive = new M.MachineHeadLive();
const verdicts = () => Object.fromEntries(Object.entries(spans).map(([p, e]) => [p, [e.textContent, e.dataset.tState, e.className]]));
const winVerdicts = () => Object.fromEntries(Object.entries(winSpans).map(([p, e]) => [p, [e.textContent, e.dataset.tState, e.className]]));
blive.patch(broot, bhead(BN));
out.blive = { drawn: verdicts(), window: winVerdicts(), drawnWrites: bpage.writes.map,
              sizes: Object.fromEntries(["c22001", "c22017", "c22020"].map((p) => [p, sizes[p]?.textContent ?? null])),
              windowSizes: Object.fromEntries(Object.entries(winSizes).map(([p, e]) => [p, [e.textContent, e.writes]])),
              found: [Object.keys(spans).sort(), Object.keys(sizes).sort(), BN.servers.map((s) => s.cellId).sort()] };
// The RAM fills up and the copy moves on: the blocks stay the same — the chips' words and the verdicts move in place.
const RAMFULL = { ...BN, cpu: { ram: { totalGb: 60.5, usedGb: 45 } },
                  servers: BN.servers.map((s) => (s.cellId === "c22017" ? { ...s, downloadedBytes: 6 * GIB } : s)) };
blive.patch(broot, bhead(RAMFULL));
out.blive.ramFull = { verdicts: verdicts(), window: winVerdicts(), mapWrites: bpage.writes.map,
               rows: bpage.rows.map((r) => [r.dataset.tId, r.where.textContent, r.doing.textContent, r.doing.writes, r.title]) };
// The running cell's memory moved: its row says the new figure in place.
blive.patch(broot, bhead({ ...RAMFULL, servers: RAMFULL.servers.map((s) => (s.cellId === "c22001" ? { ...s, ramBytes: 0.9 * GIB } : s)) }));
out.blive.moved = { size: sizes["c22001"]?.textContent ?? null, writes: sizes["c22001"]?.writes ?? null, still: sizes["c22020"]?.writes ?? null,
                    windowStill: winSizes["c22020"]?.writes ?? null };
// The second card fills with something else: a block more on its lane — the lanes are written whole, the verdicts still move.
const CARDFULL = { ...BN, gpus: BN.gpus.map((g) => (g.index === 1 ? { ...g, memoryUsedMiB: 20000 } : g)) };
blive.patch(broot, bhead(CARDFULL));
out.blive.cardFull = { verdicts: verdicts(), window: winVerdicts(), mapWrites: bpage.writes.map };
// The size itself moves (the cell's fit is weighed anew): the window's copy is written — the config card draws no row copy (issue #56); one fact
// in every place it is drawn, and no copy the page did not draw.
const hermesFit = BCELLS.get("c22020").fit;
BCELLS.get("c22020").fit = spread(41.2);
blive.patch(broot, bhead(CARDFULL));
out.blive.sizeMoved = { row: [sizes["c22020"]?.textContent ?? null, sizes["c22020"]?.writes ?? null],
                        window: [winSizes["c22020"]?.textContent ?? null, winSizes["c22020"]?.writes ?? null] };
BCELLS.get("c22020").fit = hermesFit;

// The column at the right of the map (1.3.636): the parts the board's builder drew, framed, and what is not there said.
// The engines and incidents live on /engines. The group controls live in the list beside the lanes.
const sideOf = (o) => new M.MachineSide(o).html();
out.side = {
  full: sideOf({ warnings: '<div class="w">!</div>', engines: "<i>engines</i>", disk: "<i>disk</i>", onDemand: "<i>groups</i>", incidents: 2, activity: "<i>charts</i>", stats: "<i>stats</i>", machine: " gpu-box " }),
  empty: sideOf({}),
};
// The pictures at the left of the lanes, on a machine of six cards: one per lane, its own, by value.
{
  const six = { id: "six", cpu: { ram: { totalGb: 60.5, usedGb: 8 } }, servers: [], gpus: [0, 1, 2, 3, 4, 5].map((index) => ({ index, memoryTotalMiB: 24576, memoryUsedMiB: 0 })) };
  const sixHtml = new M.MachineMap(six).lanesHtml();
  const refused = (() => { try { return M.LanePicture.html("toaster"); } catch { return "refused"; } })();
  out.pictures = { lanes: [...sixHtml.matchAll(/data-t="machine-map-lane" data-t-id="([^"]+)"><div class="ui-lane-head">(?:<span class="machine-lane-pic" data-machine-lane-pic="(\w+)" aria-hidden="true">)?/g)].map(([, lane, pic]) => [lane, pic ?? null]),
                   count: (sixHtml.match(/class="machine-lane-pic"/g) || []).length,
                   card: M.LanePicture.html("card"), ram: M.LanePicture.html("ram"), refused,
                   plain: new UP.Lane({ label: "GPU 0", total: 10, rack: { bar: 50, slots: 0 } }).html(),
                   laneOfCard: new M.MachineMap(six).lanes()[0].pic === M.LanePicture.html("card"), laneOfRam: new M.MachineMap(six).lanes()[6].pic === M.LanePicture.html("ram") };
}
// The share of a lane a block is (issue #522), on a machine as the page lays it: a cell on a card of 24 GB and in a RAM of 64 GB, and a card whose
// size nobody said. The block that has the room says it after its figure, every block in its hover, and a lane with no whole says nothing.
{
  const SN = { id: "sharebox", role: "host", online: true, cpu: { ram: { totalGb: 64, usedGb: 50 } },
    gpus: [{ index: 0, name: "NVIDIA GeForce RTX 3090", memoryTotalMiB: 24576, memoryUsedMiB: 20480 }, { index: 1, name: "NVIDIA GeForce RTX 5090", memoryUsedMiB: 4096 }],
    servers: [cell(22020, "running", { gpuMem: { 0: 20480, 1: 4096 }, ramBytes: 40 * GIB })] };
  const smap = new M.MachineMap(SN, { cells: CELLS, chosen: "c22020" });
  out.shareLanes = { html: smap.lanesHtml(), lanes: smap.lanes().map((lane) => [lane.label, lane.total, lane.blocks.map((b) => [b.cellId || b.kind, b.figure, b.title])]) };
  // The live patch writes into the blocks already drawn the words the page draws them with: the hover and the face come from the same two calls.
  out.shareLive = (() => {
    const els = [];
    const lanesNow = smap.lanes();
    const laneEls = lanesNow.map((lane) => {
      const blocks = (UP.Meter.cut(lane.total, lane.blocks) || []).map(() => {
        const b = { cls: new Set(), attrs: {}, style: {}, title: "", _inner: "", setAttribute: (k, v) => { b.attrs[k] = v; }, removeAttribute() {} };
        b.classList = { toggle: (c, on) => (on ? b.cls.add(c) : b.cls.delete(c)) };
        Object.defineProperty(b, "innerHTML", { get: () => b._inner, set: (v) => { b._inner = v; } });
        els.push(b);
        return b;
      });
      return { blocks, querySelector: () => null, querySelectorAll: (sel) => (sel === ".ui-lane-blk" ? blocks : []) };
    });
    M.MachineHeadLive.fill({ querySelectorAll: (sel) => (sel === ".ui-lane" ? laneEls : []) }, lanesNow, []);
    return els.map((b) => [b.title, b.innerHTML, b.attrs["aria-label"] ?? null]);
  })();
}
// A stopped cell whose runner runs on one card and whose size nobody knows (whisper, seamless): the verdict names the pinned card
// or card 0. The GPU lanes stay without a footer or an estimated block (issue #466).
const UNSIZED = { ...NODE, servers: [...NODE.servers, cell(22005, "stopped", { gpuMem: {} }), cell(22008, "stopped", { gpuMem: {} })] };
const UCELLS = new Map([...CELLS,
  ["c22005", { key: "c22005", name: "large-v3-turbo", stop: "", window: true,
              fit: M.CellFit.facts({ how: "card", bytes: null, config: { ENV: "" }, row: { oneCard: true } }) }],
  ["c22008", { key: "c22008", name: "seamless", stop: "", window: true,
              fit: M.CellFit.facts({ how: "card", bytes: null, config: { ENV: "CUDA_VISIBLE_DEVICES=1" }, row: { oneCard: true } }) }]]);
const um = (chosen) => new M.MachineMap(UNSIZED, { owners, cells: UCELLS, chosen });
const us = (cellId) => UNSIZED.servers.find((x) => x.cellId === cellId);
const fill = (k, v) => String(en[k]).replace(/\{(\w+)\}/g, (_, n) => v[n]);
out.unsized = {
  panel: [um("").benchSize(us("c22005")), um("").benchSize(us("c22008"))],
  panelWant: [en.machineSizeUnknown, en.machineSizeUnknown],
  bench: [um("").benchVerdict(us("c22005")), um("").benchVerdict(us("c22008"))],
  benchWant: [0, 1].map((i) => fill("machineFitUnsized", { index: String(i) })),
  foot: um("c22005").lanes().map((lane) => lane.foot), foot8: um("c22008").lanes().map((lane) => lane.foot), footNone: um("").lanes().map((lane) => lane.foot),
  dashed: um("c22005").lanes().flatMap((lane) => lane.blocks).filter((b) => String(b.kind || "").startsWith("estimate")).length,
};
// The states a row's verdict says for a cell that works, is on its way, or failed: the row's tint and its dot read them (machine.css).
out.benchStates =Object.fromEntries(["running", "warming", "broken", "error", ...M.MachineMap.COMING]
  .map((phase) => [phase, um("").benchVerdict({ cellId: "c22005", phase, gpuMem: {} }).state]));
// Issue #162: a cell the scout's watchdog brings back is not a dead end. Its row in the list says which start is on its way, in the tint of
// a cell on its way; what the scout did not promise (it gave up, or the cell has a note without a start owed) stays the failure it was.
out.benchRetry = (() => { const m = um(""); const at = (crash) => m.benchVerdict({ cellId: "c22005", phase: "error", gpuMem: {}, crash });
  const owed = at({ count: 1, retryTry: 2 }), given = at({ count: 3, gaveUp: true }), bare = at({ count: 2 });
  return [[owed.state, owed.tone, owed.words === fill("launchPowerRetry") + " \u00b7 " + fill("launchRetryTry", { n: "2" })],
          [given.state, given.tone, given.words === fill("machinePickFailed")],
          [bare.state, bare.tone, bare.words === fill("machinePickFailed")]]; })();
// The panes of a machine's page stay where they were when the board draws it anew: the drawing makes new elements, which start at 0.
const PAGE_BODY = ".machine-page > .ui-win--page > .ui-win-body";
const LIST = "[data-machine-legend]";
const DISK_PANEL = '[data-t="machine-edge-panel"][data-t-id="disk"]';
const paneRoot = () => {
  const made = { ".machine-main": { scrollTop: 640, written: 0 }, [DISK_PANEL]: { scrollTop: 37, written: 0 }, [PAGE_BODY]: { scrollTop: 300, written: 0 },
                 [LIST]: { scrollTop: 23, written: 0 }, ".launch-model-prose": { scrollTop: 72, written: 0 }, ".launch-stage": { scrollTop: 88, written: 0 },
                 "[data-build-nodes]": { scrollTop: 61, scrollLeft: 171, written: 0 }, "[data-setting-list]": { scrollTop: 54, written: 0 }, "[data-stage-list]": { scrollTop: 58, written: 0 },
                 // In a small room the step of the settings scrolls whole, by its own room (#752).
                 "[data-setting-room]": { scrollTop: 45, written: 0 } };
  // The prose of the window that stood under the launch block is gone (issue #104, stage 2): a pane by that name, scrolled, is no pane of the page.
  const root = { drawn: "", querySelector: (sel) => made[sel] || null,
                 set innerHTML(html) { this.drawn = html;
                   for (const sel of Object.keys(made)) {
                     // The list beside the rack is what MachinePick.follow knows by its attribute; it keeps the property its open part is moved by.
                     const el = { top: 0, written: 0, props: {}, get scrollTop() { return this.top; }, set scrollTop(v) { this.top = v; this.written += 1; },
                                  matches: (q) => q === LIST && sel === LIST, style: { setProperty(k, v) { el.props[k] = v; } } };
                     made[sel] = el;
                   } } };
  return { root, made };
};
{
  const { root, made } = paneRoot();
  const tops = M.MachinePanes.read(root);
  M.MachinePanes.replace(root, "<new>");
  out.panes = { strip: made["[data-build-nodes]"].scrollLeft, tops, drawn: root.drawn, main: made[".machine-main"].scrollTop, side: made[DISK_PANEL].scrollTop, body: made[PAGE_BODY].scrollTop,
                list: [made[LIST].scrollTop, made[LIST].props["--legend-scroll"] ?? null], mainFollowed: made[".machine-main"].props["--legend-scroll"] ?? null,
                description: made[".launch-model-prose"].scrollTop, stage: made[".launch-stage"].scrollTop, nodes: made["[data-build-nodes]"].scrollTop, settings: made["[data-setting-list]"].scrollTop, room: made["[data-setting-room]"].scrollTop, power: made["[data-stage-list]"].scrollTop,
                noPage: M.MachinePanes.read({ querySelector: () => null }),
                noRoot: M.MachinePanes.read(null) };
  const bare = { drawn: "", querySelector: () => null, set innerHTML(html) { this.drawn = html; } };
  M.MachinePanes.replace(bare, "<cards>");
  out.panes.boardDrawn = bare.drawn;
  // What the drawing left out is put back before the panes stand where they were: a list is as long as it was only then (#750).
  const late = paneRoot(), order = [];
  M.MachinePanes.replace(late.root, "<new>", () => order.push([late.root.drawn, late.made["[data-setting-list]"].scrollTop]));
  out.panes.placed = [order, late.made["[data-setting-list]"].scrollTop];
}
{
  // Issues #33, #682, #752: the page is drawn whole while a person types into a setting — the board's answer does it. The fresh field takes the
  // keyboard back where the old one left it, with its caret, and what was typed since the drawing's own words is not lost.
  const { Page } = await import("./_js_dom.mjs");
  const stage = (value, rows = ["context", "slots"]) => `<div class="launch-stage"><div data-setting-room><div class="stage-card">${rows.map((id) => `<div data-setting-row="${id}" data-setting-type="number">`
    + `<button type="button" id="star-${id}" data-launch-star="${id}">★</button><span class="sr-field"><span class="sf-box"><input type="text" id="lv-${id}" data-launch-value="${id}" value="${value}"></span></span></div>`).join("")}</div></div></div>`;
  const drawnOver = (was, html) => {
    const page = new Page(`<main>${stage(was)}</main>`), root = page.hit("main"), old = page.hit("#lv-slots");
    old.focus();
    old.setSelectionRange(1, 1);
    M.MachinePanes.replace(root, html);
    const now = page.activeElement;
    return [now === old, now?.id || now?.tagName, now?.value ?? null, now?.selectionStart ?? null, now?.selectionEnd ?? null];
  };
  out.settingTyping = { kept: drawnOver("345", stage("345")), spaced: drawnOver("12345", stage("12 345")), gone: drawnOver("345", stage("345", ["context"])).slice(0, 2) };
  // Issue #764: a build falls again and again, and each fall draws the page: a list of «⋯» stands open under it, and the keyboard stays on the press it was on.
  const card = (said) => `<div class="node-card"><div class="ui-menu" data-t="machine-menu" data-t-id="box"><button data-ui-menu-toggle aria-haspopup="menu" aria-expanded="false"></button><div class="ui-menu-list" role="menu" hidden></div></div>`
    + `<button data-machine-chart="node:box:gpu" data-t="machine-map-total" data-t-id="gpu">${said}</button><input data-machine-models-find></div>`;
  const falls = (where) => {
    const page = new Page(`<main>${card("one")}</main>`), root = page.hit("main"), list = page.hit('[role="menu"]');
    list.hidden = false; list.previousElementSibling.setAttribute("aria-expanded", "true"); page.hit(where).focus();
    M.MachinePanes.replace(root, card("two"));
    return [page.activeElement.dataset.t ?? Object.keys(page.activeElement.dataset)[0] ?? null, page.hit("[data-machine-chart]").textContent, page.hit('[role="menu"]').hidden, page.hit("[data-ui-menu-toggle]").getAttribute("aria-expanded")];
  };
  out.fallsUnderHand = ["[data-machine-chart]", "[data-ui-menu-toggle]", "[data-machine-models-find]"].map(falls);
  const mk = (sel, id) => ({ dataset: { launchValue: id }, selectionStart: 4, selectionEnd: 4, focused: 0,
    matches: (s) => s === sel, focus() { this.focused += 1; }, setSelectionRange(a, b) { this.caret = [a, b]; } });
  const doc = { activeElement: null };
  const oldFind = mk("[data-machine-models-find]", "");
  oldFind.selectionStart = 2; oldFind.selectionEnd = 5;
  const freshFind = mk("[data-machine-models-find]", "");
  doc.activeElement = oldFind;
  const root2 = { ownerDocument: doc, querySelector: (s) => (s === "[data-machine-models-find]" ? freshFind : null), querySelectorAll: () => [] };
  const carried2 = M.MachinePanes.typing(root2);
  M.MachinePanes.resume(root2, carried2);
  out.findTyping = { caret: freshFind.caret, focused: freshFind.focused };
  const grid = mk("[data-fit-grid-search]", "");
  grid.matches = (s) => s.includes("[data-fit-grid-search]");
  grid.closest = (s) => s === "[data-fit-grid]" ? { dataset: { fitGrid: "engine" } } : null;
  doc.activeElement = grid;
  doc.querySelector = (s) => s.includes("data-ui-menu-toggle") ? { dataset: { t: "more", tId: "engine" } } : null;
  root2.querySelectorAll = (s) => s === "[data-fit-grid-search]" ? [grid] : [];
  const held = M.MachinePanes.typing(root2);
  M.MachinePanes.resume(root2, held);
  out.engineSearch = [held?.launch?.menu?.id, grid.caret];
  delete doc.querySelector;
  doc.activeElement = null;
  out.noTyping = M.MachinePanes.typing(root2);
  M.MachinePanes.resume(root2, null);
  // Issue #703: the press that trusts a model's code holds the keyboard while the page is drawn again; pressed, it is gone with its warning,
  // and the node of the path the stage shows takes the keyboard (launch-path.js LaunchKeys).
  const shut = { focus() { out.trustTyping.push("the press"); } }, shown = { closest: () => null, focus() { out.trustTyping.push("the node shown"); } };
  out.trustTyping = [];
  doc.activeElement = { matches: (s) => s === "[data-build-trust]" };
  for (const there of [true, false]) {
    const page = { ownerDocument: doc, querySelectorAll: () => [],
                   querySelector: (s) => (s === "[data-build-trust]" ? (there ? shut : null) : s.includes('[data-build-step][aria-pressed="true"]') ? shown : null) };
    M.MachinePanes.resume(page, M.MachinePanes.typing(page));
  }
  doc.activeElement = null;
}

// The list beside the rack: only three groups (the owner, issue #22) — running, coming, and the picked model's stopped assemblies.
// The launch being built, a cell with a plan, the picked model's failed/reserved cells and the cells outside the library are no longer rows here.
{
  const PLM = await import("../static/js/machine-plan.js");
  const LN = { id: "box", cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: "RTX", memoryTotalMiB: 24576, memoryUsedMiB: 4096 }],
               servers: [cell(22020, "running", { gpuMem: { 0: 4096 } }), cell(22007, "stopped"), cell(22008, "stopped"), cell(22009, "error"), cell(22014, "reserved")] };
  const sp2 = (gb) => ({ how: "spread", bytes: gb * GIB, source: "files", family: "llama", fields: {} });
  const fx = (extra) => ({ key: "k", name: "", window: true, group: "bench", stop: "", launch: 'data-node-cell-launch="box"', jobs: ["llm"], runner: "llama.cpp", fit: sp2(2), ...extra });
  const LC = new Map([
    ["c22020", fx({ key: "c22020", name: "Hermes", group: "holds", stop: 'data-node-cell-stop="box"', launch: "", listed: "Hermes-GGUF", quant: "Q4" })],
    ["c22007", fx({ key: "c22007", name: "Zeta", listed: "Zeta-GGUF", quant: "Q5_K_M" })],
    ["c22008", fx({ key: "c22008", name: "Zeta", listed: "Zeta-GGUF", quant: "Q8_0" })],
    ["c22009", fx({ key: "c22009", name: "whisper", runner: "whisper" })],
    ["c22014", fx({ key: "c22014", name: "", launch: "" })],
    ["new", { host: "box", key: "new", name: "Zeta-GGUF · Q4", window: false, group: "bench", stop: "", launch: "1", fit: sp2(3) }],
  ]);
  const said = (r) => (r.caption ? ["caption", r.caption.key, r.caption.title || "", r.caption.words, r.caption.toggle ?? null]
    : r.note !== undefined ? ["note", r.note] : [r.tId, r.name, r.doing, r.kind || r.series || (r.idle ? "idle" : ""), !!r.hidden, r.more !== undefined, !!r.open]);
  const listOf = (opts, node = LN) => lg(new M.MachineMap(node, { cells: LC, ...opts })).map(said);
  const launch = { cellId: "new", phase: "stopped", virtual: true };
  const plan = new PLM.MachinePlan(); plan.set("c22008", { how: "spread", fields: { DEVICE: "CUDA0" } });
  out.order = {
    full: listOf({ picked: "Zeta-GGUF", launch, plan, chosen: "c22008" }),
    folded: listOf({ picked: "Zeta-GGUF" }),
    chosen: listOf({ picked: "Zeta-GGUF", chosen: "c22007" }),
    none: listOf({ picked: "Nothing-GGUF" }),
    unpicked: listOf({}),
    bare: listOf({ picked: "Zeta-GGUF" }, { ...LN, gpus: [{ ...LN.gpus[0], memoryUsedMiB: 0 }], servers: [cell(22007, "stopped")] }),
    empty: listOf({}, { ...LN, gpus: [{ ...LN.gpus[0], memoryUsedMiB: 0 }], servers: [] }),
    html: new M.MachineMap(LN, { cells: LC, picked: "Zeta-GGUF", chosen: "c22007" }).rackListHtml(),
  };
}
// Only the picked model's STOPPED cells become configurations (issue #5, issue #22): its error and reserved cells are not rows here at all, and
// another model's stopped cell is not in the group (the column draws only the picked).
{
  const NN = { id: "box", cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: "RTX", memoryTotalMiB: 24576, memoryUsedMiB: 0 }],
               servers: [cell(22007, "stopped"), cell(22009, "error"), cell(22014, "reserved"), cell(22030, "stopped")] };
  const f = (n, extra) => ({ key: `c${n}`, name: "", window: true, group: "bench", stop: "", launch: 'data-node-cell-launch="box"', jobs: ["llm"], runner: "llama.cpp",
                             fit: { how: "spread", bytes: 2 * GIB, source: "files", family: "llama", fields: {} }, ...extra });
  const CC = new Map([
    ["c22007", f(22007, { listed: "Zeta-GGUF", quant: "Q5_K_M" })],
    ["c22009", f(22009, { listed: "Zeta-GGUF", quant: "Q4", reason: "exit 1" })],
    ["c22014", f(22014, { listed: "Zeta-GGUF", launch: "" })],
    ["c22030", f(22030, { listed: "Other-GGUF", quant: "Q8_0" })],
  ]);
  const mm = new M.MachineMap(NN, { cells: CC, picked: "Zeta-GGUF" });
  const rows = mm.rack.legend(mm.lanes());
  out.configOnly = rows.filter((r) => !r.caption && r.note === undefined).map((r) => [r.tId, r.key, r.t]);
  out.configCaps = rows.filter((r) => r.caption).map((r) => [r.caption.key, r.caption.words]);
}
// Issue #157 (the owner, 2026-11-16: «у остановленных пиши их ниже своей группы, как в "Running" — ниже подписи идут те модели, которые запущены.
// Аналогично для запускаемых»): every group of the list has one form — its caption alone on its line, and under it its rows, each naming its own
// model as it lies in storage. On v2.1.18 the stopped group put the model into its caption («Ornith-1.0-35B-GGUF STOPPED ASSEMBLIES · 1») and its
// row said only «○ Q4_K_M · llama.cpp ≈22.4 GB». Two assemblies of one model and one quant are told apart by their engine.
{
  const OF = { id: "box", cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: "RTX", memoryTotalMiB: 24576, memoryUsedMiB: 4096 }],
               servers: [cell(22020, "running", { gpuMem: { 0: 4096 } }), cell(22021, "starting"), cell(22007, "stopped"), cell(22008, "stopped")] };
  const of = (n, extra) => [`c${n}`, { key: `c${n}`, name: "", window: true, stop: "", launch: "", jobs: ["llm"], runner: "llama.cpp",
                                       fit: { how: "spread", bytes: 2 * GIB, source: "files", family: "llama", fields: {} }, ...extra }];
  const OC = new Map([
    of(22020, { group: "holds", repo: "ornith-ai/Ornith-1.5-122B-GGUF", listed: "Ornith-1.5-122B-GGUF", quant: "Q4_K_M" }),
    of(22021, { group: "coming", repo: "bartowski/gemma-4-12B-it-GGUF", listed: "gemma-4-12B-it-GGUF", quant: "Q5_K_M" }),
    of(22007, { group: "bench", repo: "unsloth/Ornith-1.0-35B-GGUF", listed: "Ornith-1.0-35B-GGUF", quant: "Q4_K_M" }),
    of(22008, { group: "bench", repo: "unsloth/Ornith-1.0-35B-GGUF", listed: "Ornith-1.0-35B-GGUF", quant: "Q4_K_M", runner: "vLLM" }),
  ]);
  const om = new M.MachineMap(OF, { cells: OC, picked: "Ornith-1.0-35B-GGUF" });
  out.oneForm = {
    rows: om.rack.legend(om.lanes()).map((r) => (r.caption ? ["caption", r.caption.key, Object.keys(r.caption).sort().join(","), r.caption.words] : [r.t, r.tId, r.name])),
    html: om.rackListHtml(),
  };
}
// Issue #156 (the owner, 2026-11-16: «слева показывать значок движка, на каком запущено или сборка сделана»): every cell's row in the list wears the
// mark of its engine between its dot and its name — the runner registry's icon, the very one the Движки column of the model list and the engine
// step's cards draw, by the runner the cell starts with (`runnerId`) — and its dot keeps saying its state. An engine whose row carries no icon, or
// that the registry does not name, wears the neutral mark with its name in the hover; one nobody named says that. Never another engine's icon.
{
  const EM = await import("../static/js/engine-mark.js");
  const REG = [{ id: "llama-server", icon: "🦙", labelKey: "runnerLlama" }, { id: "vllm", icon: "⚡", labelKey: "runnerVllm" },
               { id: "prism", icon: "🌱", labelKey: "runnerPrism" }, { id: "basalt", icon: "", labelKey: "runnerBasalt" }];
  const EN = { id: "box", cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: "RTX", memoryTotalMiB: 24576, memoryUsedMiB: 6144 }],
               servers: [cell(22020, "running", { gpuMem: { 0: 4096 } }), cell(22021, "starting"), cell(22007, "stopped"), cell(22008, "stopped"),
                         cell(22009, "stopped"), cell(22010, "stopped")] };
  const ef = (n, extra) => [`c${n}`, { key: `c${n}`, name: "", window: true, stop: "", launch: "", jobs: ["llm"], listed: "Ornith-GGUF", quant: "Q4_K_M",
                                       fit: { how: "spread", bytes: 2 * GIB, source: "files", family: "llama", fields: {} }, ...extra }];
  const ECELLS = new Map([
    ef(22020, { group: "holds", runner: "llama.cpp", runnerId: "llama-server" }),
    ef(22021, { group: "coming", runner: "vLLM", runnerId: "vllm" }),
    ef(22007, { group: "bench", runner: "PrismML", runnerId: "prism" }),
    // A registry row with no icon of its own, a runner the registry does not name, and a cell whose builder named no runner at all.
    ef(22008, { group: "bench", runner: "Basalt", runnerId: "basalt" }),
    ef(22009, { group: "bench", runner: "Gone engine", runnerId: "gone" }),
    ef(22010, { group: "bench" }),
  ]);
  const markOf = (r) => (r.mark ? [r.tId, r.mark.glyph, r.mark.title, r.mark.neutral, (r.mark.attrs.match(/data-t-state="([a-z]+)"/) || [])[1],
                                   (r.mark.attrs.match(/data-engine="([^"]*)"/) || [])[1]] : [r.tId || r.name, null]);
  const emap = new M.MachineMap(EN, { cells: ECELLS, picked: "Ornith-GGUF", engines: REG, owners: () => [{ name: "Xorg", mib: 2048 }] });
  const erows = emap.rack.legend(emap.lanes()).filter((r) => !r.caption);
  const bare = new M.MachineMap(EN, { cells: ECELLS, picked: "Ornith-GGUF" });
  out.engineMarks = {
    rows: erows.map(markOf),
    // The row's own state stays its dot's: the running row's colour, the coming row's estimate, the stopped row's hollow dot.
    looks: erows.filter((r) => r.owner).map((r) => [r.tId, UP.RackLegend.lookOf(r)]),
    html: emap.rackListHtml(),
    // No rows of the registry at all (a drawing before the board read it): every mark neutral, each named by what the builder said.
    bare: bare.rack.legend(bare.lanes()).filter((r) => r.owner).map(markOf),
    of: [EM.EngineMark.of(REG, "vllm").glyph, EM.EngineMark.of(REG, "VLLM", "x").glyph, EM.EngineMark.of(REG, "", "", { unnamed: "engine not known" }).title, EM.EngineMark.of(null, "vllm", "").title,
         EM.EngineMark.NEUTRAL],
  };
}
// Issue #158 (the owner, 2026-11-16: «а ещё у остановленных — хотел бы видеть дату "когда их последний раз останавливали"»): a stopped
// assembly's row says when its last run ended, as the controller heard it (a parked row's `lastStop`): the moment in the page's language and
// its way of writing it — short in the row, whole in its hover — that it never ran, or that nobody knows. Never a made-up date.
{
  const LS = await import("../static/js/last-stop.js");
  const AT = Date.UTC(2026, 10, 16, 11, 42) / 1000;
  const NOW = Date.UTC(2026, 10, 16, 18, 0);
  const clock = { lang: "en", now: NOW, timeZone: "UTC" };
  const said = (word, opts = clock) => { const s = new LS.LastStop(word, opts); return [s.state, s.at, s.short(), s.since(), s.whole()]; };
  out.lastStop = {
    known: said({ state: "known", at: AT }),
    ru: said({ state: "known", at: AT }, { ...clock, lang: "ru" }),
    de: said({ state: "known", at: AT }, { ...clock, lang: "de" }).slice(2, 3),
    lastYear: said({ state: "known", at: Date.UTC(2025, 2, 5, 9, 7) / 1000 }, { ...clock, lang: "ru" }).slice(2, 3),
    never: said({ state: "never" }),
    unknown: said({ state: "unknown" }),
    none: said(undefined),
    noAt: said({ state: "known" }),
    zeroAt: said({ state: "known", at: 0 }),
    otherWord: said({ state: "stopped", at: AT }),
    // The page's language a stand-in function, as the harness gives it, or none: English, as every word of the page falls back to.
    noLang: new LS.LastStop({ state: "known", at: AT }, { lang: () => "x", now: NOW, timeZone: "UTC" }).short(),
  };
  const ST = { id: "box", cpu: { ram: { totalGb: 64, usedGb: 8 } }, gpus: [{ index: 0, name: "RTX", memoryTotalMiB: 24576, memoryUsedMiB: 0 }],
               servers: [cell(22007, "stopped", { lastStop: { state: "known", at: AT } }), cell(22008, "stopped", { lastStop: { state: "never" } }),
                         cell(22009, "stopped", { lastStop: { state: "unknown" } }), cell(22010, "stopped")] };
  const sf = (n) => [`c${n}`, { key: `c${n}`, name: "", window: true, stop: "", launch: "", jobs: ["llm"], listed: "Ornith-GGUF", quant: "Q4_K_M",
                                group: "bench", runner: "llama.cpp", fit: { how: "spread", bytes: 2 * GIB, source: "files", family: "llama", fields: {} } }];
  const smap = new M.MachineMap(ST, { cells: new Map([sf(22007), sf(22008), sf(22009), sf(22010)]), picked: "Ornith-GGUF", when: clock });
  out.lastStop.rows = smap.rack.legend(smap.lanes()).filter((r) => r.owner)
    .map((r) => [r.tId, r.when?.words ?? null, r.when?.title ?? null, (r.when?.attrs.match(/data-t-state="([a-z]+)"/) || [])[1] ?? null,
                 (r.when?.attrs.match(/data-at="([0-9]+)"/) || [])[1] ?? null]);
  out.lastStop.html = smap.rackListHtml();
  out.lastStop.mapOf = smap.lastStopOf(ST.servers[0]).since();
}
// A row opened, shown in place; Escape closes the row open. (The outside-library fold is gone with its group, issue #22.)
{
  const el2 = (dataset, attrs = {}) => { const e = { dataset, hidden: false, attrs: { ...attrs }, cls: new Set(), parentElement: null };
    e.classList = { toggle: (c, on) => (on ? e.cls.add(c) : e.cls.delete(c)) }; e.setAttribute = (k, v) => { e.attrs[k] = String(v); }; e.hasAttribute = (k) => k in e.attrs; return e; };
  const rowA = el2({ machinePick: "c22007" }, { "aria-pressed": "false", "aria-expanded": "false" });
  const rowL = el2({ machinePick: "new" }, { "aria-pressed": "false" });
  const itemA = el2({});
  const moreA = el2({ machineMore: "c22007" }); moreA.parentElement = itemA; moreA.hidden = true;
  const page = { querySelectorAll: (sel) => ({ "[data-machine-pick]": [rowA, rowL], "[data-machine-more]": [moreA] })[sel] || [] };
  const sp = new M.MachinePick();
  const look = () => [rowA.attrs["aria-expanded"], moreA.hidden, itemA.cls.has("is-open"), rowL.attrs["aria-expanded"] ?? null];
  sp.cellId = "c22007"; sp.show(page); const opened = look();
  sp.cellId = "new"; sp.show(page); const launchChosen = look();
  sp.cellId = ""; sp.show(page); const letGo = look();
  out.openRows = { opened, launchChosen, letGo };
  // A stopped assembly's row stands open always (issue #5): whatever cell is chosen, its details stay visible and its button says
  // expanded; a plain cell's row still opens only for its own choice.
  {
    const el3 = (dataset, attrs = {}) => { const e = { dataset, hidden: false, attrs: { ...attrs }, cls: new Set(), parentElement: null };
      e.classList = { toggle: (c, on) => (on ? e.cls.add(c) : e.cls.delete(c)) }; e.setAttribute = (k, v) => { e.attrs[k] = String(v); }; e.hasAttribute = (k) => k in e.attrs; return e; };
    const cfgItem = el3({ machineConfigRow: "c22007" });
    const cfgRow = el3({ machinePick: "c22007" }, { "aria-pressed": "false", "aria-expanded": "false" }); cfgRow.parentElement = cfgItem;
    const cfgMore = el3({ machineMore: "c22007" }); cfgMore.parentElement = cfgItem; cfgMore.hidden = true;
    const plainItem = el3({});
    const plainRow = el3({ machinePick: "c22020" }, { "aria-pressed": "false", "aria-expanded": "false" }); plainRow.parentElement = plainItem;
    const plainMore = el3({ machineMore: "c22020" }); plainMore.parentElement = plainItem; plainMore.hidden = true;
    const page = { querySelectorAll: (sel) => ({ "[data-machine-pick]": [cfgRow, plainRow], "[data-machine-more]": [cfgMore, plainMore] })[sel] || [] };
    const sp = new M.MachinePick();
    const look = () => [cfgMore.hidden, cfgItem.cls.has("is-open"), cfgRow.attrs["aria-expanded"], cfgRow.attrs["aria-pressed"], plainMore.hidden, plainRow.attrs["aria-expanded"]];
    sp.cellId = "c22020"; sp.show(page); const otherChosen = look();
    sp.cellId = ""; sp.show(page); const noneChosen = look();
    sp.cellId = "c22007"; sp.show(page); const selfChosen = look();
    out.configOpen = { otherChosen, noneChosen, selfChosen };
  }
  const ls = {};
  let redraws = 0;
  const cls = new Set();
  const found = { '[data-machine-more="c22020"]': {}, '[data-machine-more="c22007"]': {} };
  const edoc = { documentElement: { classList: { contains: (c) => cls.has(c) } }, addEventListener: (type, fn) => { (ls[type] ||= []).push(fn); },
                 querySelector: (sel) => found[sel] || null, querySelectorAll: () => [] };
  const ep = new M.MachinePick();
  ep.know(new Map([["c22020", { group: "holds", key: "c22020", window: false }], ["c22007", { group: "bench", key: "c22007", window: false }]]));
  ep.bind(edoc, { redraw: () => { redraws += 1; } });
  const key = (k, target = { closest: () => null }) => { const e = { key: k, target, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; } }; ls.keydown.forEach((fn) => fn(e)); return e.defaultPrevented; };
  ep.cellId = "c22020";
  const esc = [key("Escape"), ep.cellId, redraws];
  ep.cellId = "c22007";
  const escStanding = [key("Escape"), ep.cellId, redraws];
  ep.cellId = "c22020";
  const other = [key("Enter"), ep.cellId];
  const inField = [key("Escape", { closest: (sel) => (sel.includes("input") ? {} : null) }), ep.cellId];
  const inDialog = [key("Escape", { closest: (sel) => (sel.includes("role='dialog'") ? {} : null) }), ep.cellId];
  cls.add("machine-dragging");
  const dragging = [key("Escape"), ep.cellId];
  cls.delete("machine-dragging");
  edoc.querySelectorAll = (sel) => (sel === M.FoldPeek?.LAYERS ? [] : sel.includes("modal-overlay") ? [{ hidden: false, getClientRects: () => [1] }] : []);
  const layer = [key("Escape"), ep.cellId];
  edoc.querySelectorAll = () => [];
  ep.cellId = "new";
  const launchKey = [key("Escape"), ep.cellId];
  ep.cellId = "c22099";
  const notDrawn = [key("Escape"), ep.cellId];
  out.escape = { esc, escStanding, other, inField, inDialog, dragging, layer, launchKey, notDrawn };
}
// The live patch keeps the list's elements: a relist moves them, writes their summaries anew and keeps their open parts (their buttons were bound at
// the board's drawing); a list with no row is written whole. The page's rack: its lanes written whole when their blocks change, its list relisted.
{
  const mk = (key, more = true) => { const item = { dataset: { legendKey: key }, hidden: false, cls: new Set(), removed: false, head: { outer: "" }, more: more ? { className: "ui-legend-more is-idle", bound: true } : null };
    item.classList = { toggle: (c, on) => (on ? item.cls.add(c) : item.cls.delete(c)) };
    item.remove = () => { item.removed = true; };
    Object.defineProperty(item, "firstElementChild", { get: () => ({ set outerHTML(v) { item.head.outer = v; } }) });
    item.querySelector = (sel) => (sel === "[data-machine-more]" ? item.more : null);
    return item; };
  const items = [mk("cell:c22020"), mk("group:picked-configs", false), mk("cell:c22007"), mk("cell:c22008"), mk("cell:c22099")];
  const list = { dataset: {}, appended: [], inserted: [], outer: null,
    querySelector: (sel) => (sel === "[data-legend-key]" ? items[0] : null),
    querySelectorAll: (sel) => (sel === "[data-legend-key]" ? items.filter((i) => !i.removed) : []),
    appendChild: (el) => { list.appended.push(el.dataset.legendKey); },
    insertAdjacentHTML: (where, html) => { list.inserted.push([where, html.slice(0, 70)]); } };
  const rows = [
    { key: "cell:c22020", name: "Hermes", figure: "4.0 GiB", owner: "c22020", series: 1, pick: "data-p", more: "", open: false, t: "machine-map-legend", tId: "c22020" },
    { key: "cell:c22008", name: "Zeta · c22008", figure: "≈2.0 GiB", owner: "c22008", kind: "estimate", pick: "data-p", more: "", open: true, t: "machine-map-legend", tId: "c22008" },
    { caption: { key: "picked-configs", words: "Stopped assemblies · 1" } },
    { key: "cell:c22007", name: "c22007 · Q5_K_M", owner: "c22007", idle: true, pick: "data-p", more: "", open: false, t: "machine-map-legend", tId: "c22007" },
    { name: "Xorg", figure: "1.0 GiB", kind: "other", attrs: "data-x", t: "machine-map-legend-other", tId: "Xorg" },
  ];
  M.MachineHeadLive.relist(list, rows, "<whole>");
  out.relist = { appended: list.appended, inserted: list.inserted, removed: items.filter((i) => i.removed).map((i) => i.dataset.legendKey),
                 heads: items.map((i) => i.head.outer.slice(0, 64)), looks: items.map((i) => i.more?.className ?? null), open: items.map((i) => i.cls.has("is-open")),
                 bound: items.every((i) => !i.more || i.more.bound) };
  const bare = { querySelector: () => null, set outerHTML(v) { this.outer = v; } };
  M.MachineHeadLive.relist(bare, rows, "<whole>");
  out.relist.whole = bare.outer;
  // The page's rack: a box of lanes drawn with no block, a list drawn with no row: the lanes are written whole, the list too, the map itself not.
  const box = { writes: 0, querySelectorAll: () => [], set innerHTML(v) { box.writes += 1; } };
  const legend = { dataset: {}, outer: null, querySelector: () => null, querySelectorAll: () => [], set outerHTML(v) { legend.outer = v; } };
  const rack = { mapWrites: 0, querySelector: (sel) => (sel === ".machine-rack-lanes" ? box : sel === "[data-machine-legend]" ? legend : null), querySelectorAll: () => [],
                 set innerHTML(v) { rack.mapWrites += 1; } };
  new M.MachineHeadLive().patch({ querySelector: (sel) => (sel === "[data-machine-map]" ? rack : sel === "[data-machine-legend]" ? legend : null) }, head);
  out.relist.page = { box: box.writes, map: rack.mapWrites, legend: (legend.outer || "").startsWith('<div class="ui-legend" data-machine-legend>') };
}
// Issue #455: the machine's on-demand groups in the list beside the lanes — a section each after the list's own, an assembly a group names in its
// group's section and in none of the three, the card named as its lane names it; the live patch relists a list whose keys changed with the lanes as
// they were, and leaves an item of a caller's markup alone while its sum is the same.
{
  const OD = await import("../static/js/on-demand.js");
  const OL = await import("../static/js/on-demand-list.js");
  const P = await import("../static/js/ui-parts.js");
  // The key of the place an assembly is dropped into a group ends with a sum of its markup (on-demand-list.js `dropItem`): read up to its state.
  const rawKeys = (rows) => rows.map((r) => P.RackLegend.keyOf(r));
  const keys = (rows) => rawKeys(rows).map((key) => key.replace(/^(od-drop:[^:]+:[a-z]+|od:[^:]+:\d+:\d+):.*$/, "$1"));
  const member = (id, over = {}) => ({ cellId: id, name: id, mark: "held", lastRun: { state: "unmeasured" }, queue: null, waits: null, ...over });
  const reading = (cells, holders = [{ cellId: "c22020", since: 900 }], card = 1) => {
    const swap = { state: "steady", holders, next: null, since: null };
    return { answer: { ok: true, groups: [{ id: "g1", hostId: "box", cards: [card], sliceMinutes: 5, waitSeconds: 10, on: true, cells,
      switch: { ...swap, lanes: [{ card, ...swap }] } }] } };
  };
  const listOf = (said, node = NODE) => new OL.OnDemandList({ groups: OD.OnDemand.of(said?.answer, 1000).forHost("box"), said, node, admin: true });
  const picked = new Map([...CELLS, ["c22007", { key: "c22007", name: "Zeta", listed: "Zeta-GGUF", window: false }]]);
  const three = [member("c22020", { mark: "open" }), member("c22007"), member("c99", { gone: "deleted" })];
  const plainMap = new M.MachineMap(NODE, { owners, cells: picked, picked: "Zeta-GGUF" });
  const withGroup = new M.MachineMap(NODE, { owners, cells: picked, picked: "Zeta-GGUF", groups: listOf(reading(three)) });
  const off = reading(three);
  off.answer.groups[0].on = false;
  const withOffGroup = new M.MachineMap(NODE, { owners, cells: picked, picked: "Zeta-GGUF", groups: listOf(off) });
  const rows = lg(withGroup);
  const idle = { ...NODE, gpus: NODE.gpus.map((g) => ({ ...g, memoryUsedMiB: "0" })), servers: [cell(22007, "stopped")] };
  out.groups = {
    plain: keys(lg(plainMap)),
    keys: keys(rows),
    members: rows.filter((r) => String(r.key || "").startsWith("od:g1:c")).map((r) => {
      const name = P.RackLegend.row(r).match(/<strong class="ui-legend-name">(.+?)<\/strong>/)?.[1] || "";
      const state = name.match(/data-t-state="(\w+)"/)?.[1] ?? null;
      return [r.key, r.t, r.tId, r.figure, !!r.pick, state, !!r.under, !!r.under?.includes('data-od-leave="c99"')];
    }),
    cards: [withGroup.cardLabel(0), withGroup.cardLabel(1), withGroup.cardLabel(7)],
    head: /<b class="ui-lane-c ui-lane-c--s4">GPU 1 · RTX 5090<\/b>/.test(rows.find((r) => String(r.key).startsWith("od:g1:5:10:"))?.html || ""),
    captions: [withGroup, withOffGroup, plainMap].map((map) => map.lanes().map((lane) => [lane.labelSeries ?? null, lane.badge || ""])),
    lanesRekeyed: JSON.stringify(M.MachineHeadLive.lanesOf(withGroup.lanes())) !== JSON.stringify(M.MachineHeadLive.lanesOf(withOffGroup.lanes())),
    idle: [keys(lg(new M.MachineMap(idle, { groups: listOf(reading([member("c22007")], []), idle) }))), keys(lg(new M.MachineMap(idle, {})))],
    reading: keys(lg(new M.MachineMap(NODE, { owners, cells: CELLS, groups: listOf(null) }))).slice(0, 2),
    none: keys(lg(new M.MachineMap(NODE, { owners, cells: CELLS }))).length === keys(lg(new M.MachineMap(NODE, { owners, cells: CELLS, groups: null }))).length,
  };
  // Issue #468: the reading names two residents of GPU 0 and one waiting for space. Keep the measured blocks and one caption.
  {
    const node = { ...NODE, servers: NODE.servers.map((server) => (
      ["c22001", "c22003"].includes(server.cellId) ? { ...server, gpuMem: { 0: 1024 } } : server)) };
    const holders = [{ cellId: "c22001", since: 900 }, { cellId: "c22003", since: 950 }];
    const cells = [member("c22003", { name: "Second", mark: "open" }), member("c22001", { name: "First <GPU>", mark: "open" }),
                   member("c22007", { waits: { reason: "no-room", card: 0 }, queue: { waiting: 1, waitingSince: 986, running: 0 } })];
    const mapOf = (residents) => new M.MachineMap(node, { owners, cells: picked, groups: listOf(reading(cells, residents, 0), node) });
    const map = mapOf(holders);
    const lane = map.lanes()[0];
    const markup = map.rackLanesHtml([lane]);
    const previous = mapOf(holders.slice(0, 1)).lanes()[0].side;
    const side = { textContent: previous, title: previous };
    const laneEl = { querySelector: (sel) => sel === ".ui-lane-side" ? side : null };
    M.MachineHeadLive.fill({ querySelectorAll: (sel) => sel === ".ui-lane" ? [laneEl] : [] }, [lane], []);
    out.groups.shared = {
      caption: markup.match(/<span class="ui-lane-side" title="([^"]*)">([^<]*)<\/span>/)?.slice(1),
      live: [side.textContent, side.title], empty: mapOf([]).lanes()[0].side,
      detail: markup.includes("Assemblies: 2 · First &lt;GPU&gt;"),
      bars: (markup.match(/class="ui-lane-bar"/g) || []).length,
      blocks: lane.blocks.filter((block) => holders.some((holder) => holder.cellId === block.cellId)).map((block) => [block.cellId, block.value]),
      rows: lg(map).filter((row) => row.key?.startsWith("od:g1:c")).map((row) => [
        row.tId, row.nameHtml?.match(/data-t-state="(\w+)"/)?.[1], row.nameHtml?.match(/data-od-list-words>([^<]*)/)?.[1], !!row.under,
      ]),
    };
  }
  // Issue #456: the rows of the machine's assemblies wear the grip of the drag into a group and out of it where the list takes one carried there —
  // an administrator's, its groups read —, and the row being carried stands faint; the list draws both, and the live patch turns the look in place.
  {
    const carrying = new OL.OnDemandList({ groups: OD.OnDemand.of(reading(three).answer, 1000).forHost("box"), said: reading(three), node: NODE, admin: true,
                                           carry: { cellId: "c22001", from: () => null, verdict: () => "ok", overs: () => false, inWords: () => "", inTitle: () => "" } });
    const viewer = new OL.OnDemandList({ groups: OD.OnDemand.of(reading(three).answer, 1000).forHost("box"), said: reading(three), node: NODE, admin: false });
    const marks = (map) => lg(map).filter((r) => r.pick).map((r) => [r.tId, !!r.grip, !!r.carried]);
    const drawn = P.RackLegend.row(lg(new M.MachineMap(NODE, { owners, cells: picked, picked: "Zeta-GGUF", groups: carrying })).find((r) => r.tId === "c22001"));
    const turned = [];
    const rowEl = { dataset: { t: "machine-map-legend", tId: "c22001" }, title: "", style: { setProperty() {}, removeProperty() {} }, setAttribute() {}, removeAttribute() {},
                    querySelector: () => null, parentElement: null, classList: { toggle: (cls, on) => turned.push([cls, on]) } };
    M.MachineHeadLive.fill({ querySelectorAll: (sel) => (sel === ".ui-legend-row" ? [rowEl] : []) }, [],
                           [{ t: "machine-map-legend", tId: "c22001", pick: "data-p", figure: "", title: "", carried: true }]);
    out.groups.carry = {
      admin: marks(withGroup), carrying: marks(new M.MachineMap(NODE, { owners, cells: picked, picked: "Zeta-GGUF", groups: carrying })),
      viewer: marks(new M.MachineMap(NODE, { owners, cells: picked, picked: "Zeta-GGUF", groups: viewer })), plain: marks(plainMap),
      drawn: [drawn.includes('<span class="ui-legend-grip" aria-hidden="true" title="'), drawn.includes(" is-carried"), drawn.indexOf("ui-legend-grip") < drawn.indexOf("ui-lane-dot")],
      turned: turned.filter(([cls]) => cls === "is-carried"),
    };
  }
  // The live patch on a page whose list is drawn as its rows say: a stopped assembly joins the group, the lanes stay as they were, and the list is
  // relisted; the same reading again relists nothing.
  const written = { appended: [], inserted: [] };
  let items = [];
  const mkItem = (key) => ({ dataset: { legendKey: key }, hidden: false, classList: { toggle: () => {} }, remove: () => {}, querySelector: () => null,
                             get firstElementChild() { return { set outerHTML(v) {} }; } });
  const legend = { dataset: {}, querySelector: (sel) => (sel === "[data-legend-key]" ? items[0] || null : null),
    querySelectorAll: (sel) => (sel === "[data-legend-key]" ? items : []), appendChild: (el) => written.appended.push(el.dataset.legendKey),
    insertAdjacentHTML: (where, html) => written.inserted.push((html.match(/data-legend-key="([^"]*)"/) || [])[1]) };
  const box = { querySelectorAll: () => [], set innerHTML(v) {} };
  const rack = { querySelector: (sel) => (sel === ".machine-rack-lanes" ? box : sel === "[data-machine-legend]" ? legend : null), querySelectorAll: () => [], set innerHTML(v) {} };
  const root = { querySelector: (sel) => (sel === "[data-machine-map]" ? rack : sel === "[data-machine-legend]" ? legend : null), querySelectorAll: () => [] };
  const headOf = (cells) => new M.MachineHead(NODE, { owners, cells: CELLS, groups: listOf(reading(cells)) });
  const live = new M.MachineHeadLive();
  const one = headOf([member("c22020", { mark: "open" })]);
  live.patch(root, one);
  items = rawKeys(lg(one.map)).map(mkItem);
  written.appended.length = 0; written.inserted.length = 0;
  const two = headOf([member("c22020", { mark: "open" }), member("c22007")]);
  live.patch(root, two);
  const relisted = { appended: [...written.appended], inserted: [...written.inserted] };
  items = rawKeys(lg(two.map)).map(mkItem);
  written.appended.length = 0; written.inserted.length = 0;
  live.patch(root, headOf([member("c22020", { mark: "open" }), member("c22007")]));
  out.groups.patch = { relisted, again: [...written.appended, ...written.inserted] };
  // An item of a caller's markup is written again only when its sum changed; a row is written again each time.
  const wrote = [];
  const own = (key, sum) => ({ dataset: { legendKey: key, ...(sum ? { legendSum: sum } : {}) }, hidden: false, classList: { toggle: () => {} }, remove: () => {},
                               querySelector: () => null, get firstElementChild() { return { set outerHTML(v) { wrote.push(v.slice(0, 22)); } }; } });
  const head = own("od:g1:5:10", P.RackLegend.sum("<div>head</div>"));
  const row = own("cell:c1");
  const list2 = { querySelector: () => head, querySelectorAll: () => [head, row], appendChild: () => {}, insertAdjacentHTML: () => {} };
  const rowOf = { key: "cell:c1", name: "c1", owner: "c1", series: 1, pick: "data-p" };
  M.MachineHeadLive.relist(list2, [{ key: "od:g1:5:10", html: "<div>head</div>" }, rowOf], "<whole>");
  const same = [...wrote];
  wrote.length = 0;
  M.MachineHeadLive.relist(list2, [{ key: "od:g1:5:10", html: "<div>new head</div>" }, rowOf], "<whole>");
  out.groups.sum = { same, changed: [...wrote], kept: head.dataset.legendSum === P.RackLegend.sum("<div>new head</div>") };
}
// The model's storage signature (issue #16): one rule for every display label of the machine's page — the parts in, the signature out, and
// absence left out rather than guessed. fullNamed reads the builder's computed fact; a fact without one is worked out from its parts.
{
  const F = M.MachineMap;
  const laid = { name: "DeepSeek-V4.1-Flash", repo: "ISTA-DASLab/DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF",
                 listed: "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF", model: "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF", quant: "Q8_0" };
  out.sig = {
    all: [F.fullName(laid, "c1"), F.fullBase(laid, "c1")],
    noRepo: F.fullName({ name: "Zeta", listed: "Zeta-GGUF", model: "Zeta-GGUF", quant: "IQ1_M" }, "c2"),
    noQuant: F.fullName({ name: "x", repo: "a/b", listed: "b", quant: "" }, "c3"),
    nameOnly: F.fullName({ name: "large-v3" }, "c4"),
    nothing: F.fullName({}, "c5"),
    nullFacts: F.fullName(null, "c6"),
    trim: F.fullName({ repo: "  a/b  ", quant: "  Q4  " }, "c7"),
    readFact: new M.MachineMap({ servers: [] }, { cells: new Map([["c1", { ...laid, fullName: "precomputed · Q8_0" }]]) }).fullNamed("c1"),
    fallback: new M.MachineMap({ servers: [] }, { cells: new Map([["c2", { listed: "Zeta-GGUF", quant: "Q8_0" }]]) }).fullNamed("c2"),
    absent: new M.MachineMap({ servers: [] }).fullNamed("c9"),
  };
}
// A plan laid, moved or let go writes every copy of its line anew (MachineHeadLive.patch): in the row, and in the Place node of the launch
// block — the assembly being built's without the Start (its Power starts it), a saved assembly's with its Start or Restart (issue #104, stage 2).
{
  const written = [];
  const line = (id, inBlock) => ({ closest: (sel) => (sel === '[data-t="machine-build"]' && inBlock ? {} : null),
                                   set outerHTML(html) { written.push([id, inBlock, html]); } });
  const lines = { new: [line("new", true)], c22020: [line("c22020", false), line("c22020", true)] };
  const legend = { dataset: {} };
  const root = { querySelector: (sel) => (sel === "[data-machine-legend]" ? legend : null),
                 querySelectorAll: (sel) => { const m = sel.match(/^\[data-machine-panel="([^"]+)"\]$/); return m ? lines[m[1]] || [] : []; } };
  const head = { facts: () => "", models: () => ({ patchBuild() {} }),
                 map: { plan: { key: () => "c22020:plan" }, bench: () => [{ cellId: "c22020" }], launch: { cellId: "new" },
                        choiceHtml: (server, o) => `<${server.cellId} start=${o.start}>`, benchSize: () => "", benchVerdict: () => ({ words: "", state: "" }) } };
  new M.MachineHeadLive().patch(root, head, () => {});
  out.planLines = written;
}
''' + emit("out")


def launch_of(html, cell_id):
    """One cell's row opened, out of the list's HTML, by the cell's name: from its open part's tag to the next one's, or to the end."""
    start = html.rindex('<div class="ui-legend-more', 0, html.index(f'data-machine-more="{cell_id}"'))
    following = html.find('<div class="ui-legend-more', start + 1)
    return html[start:following if following > 0 else len(html)]


def section_rack(got):
    print("стойка: длина полос, подписи, линия:")
    r = got["rack"]
    # Two cells lie on the cards and on the RAM's lane (issue #175), so the rack has two lines to sew, one per cell that lies on several lanes.
    check(r["card0"]["rack"] == {"bar": 75.37, "slots": 2} and r["card1"]["rack"] == {"bar": 100, "slots": 2},
          f"карта: длина по её объёму, линия каждой сборке, что лежит на нескольких полосах (получено {r['card0']['rack']})")
    check(r["ram"]["rack"] == {"bar": 100, "slots": 2}, "ОЗУ: брусок на всю строку")
    n0 = r["card0"]["notes"]
    check([n["name"] for n in n0] == ["Xorg", "other processes", "gemma-4-12B-it", "Hermes-4-70B"],
          f"подпись у каждой ячейки на карте в порядке блоков, названа, как её называет доска, без порта, и чужой процесс от 1 ГБ (получено {[n['name'] for n in n0]})")
    check(n0[0] == {"cellId": "", "name": "Xorg", "gb": 1, "words": "1.0 GiB", "title": "Xorg · 1.0 GiB", "kind": "other"},
          "чужой процесс — только имя и цифра; negative: имени ячейки у него нет")
    check(n0[3]["words"] == "8.0 GiB · part 1 of 3" and n0[3]["on"] is True and n0[3]["series"] == 4 and n0[3]["cellId"] == "c22020" and n0[3]["name"] == "Hermes-4-70B" and n0[3]["gb"] == 8
          and [n["words"] for n in r["card1"]["notes"] if n["cellId"] == "c22020"] == ["4.0 GiB · part 2 of 3"]
          and [n["words"] for n in r["ram"]["notes"] if n["cellId"] == "c22020"] == ["0.8 GiB · part 3 of 3"],
          "кусок ячейки на двух картах и в RAM говорит, какая он часть, своим цветом; выбранная помечена (#175: третий кусок — RAM не веса)")
    check(n0[2]["words"] == "2.0 GiB · part 1 of 2" and n0[2]["on"] is False
          and r["ram"]["notes"][0]["words"] == "3.0 GiB · 5% of RAM" and r["ram"]["notes"][1]["words"] == "5.0 GiB · part 2 of 2",
          "сборка целиком на одном устройстве — сколько его она занимает (Qwen3-Embedding: 5% RAM); сборка на карте, у которой ещё и RAM, — кусок из двух (#175)")
    print("  список рядом со стойкой:", [(row[0], row[1], row[2], row[3]) for row in got["legend"]])
    lg = got["legend"]
    check([(row[0], row[1], row[2], row[3]) for row in lg][:1] == [("Hermes-4-70B", "12.8 GiB", "GPU 0–1 + RAM", "running")],
          "список один для всех: ячейка один раз, сумма её кусков со всех полос с единицей (issue #92: ГБ рядом с числом), где она и что делает; "
          "самая большая первой; #175: к кускам на картах прибавляется её RAM не веса")
    check(lg[0][4:6] == ["machine-map-legend", "c22020"] and lg[0][7] == 'data-machine-pick="c22020" data-t="machine-map-legend" data-t-id="c22020"' and lg[0][10] == "c22020"
          and lg[0][8] is True and lg[0][6] == 4,
          "строка списка выбирает ячейку, как её блок, и связана с её кусками; это единственный выбор, и по нему блок наверху показывает модель")
    check(lg[0][9] == "Hermes-4-70B · 12.8 GiB\nGPU 0: 8.0 GiB · part 1 of 3\nGPU 1: 4.0 GiB · part 2 of 3\nRAM: 0.8 GiB · part 3 of 3\nScope readings unavailable."
          and lg[0][10] == "c22020",
          "в подсказке строки: имя ячейки и что лежит на каждой полосе, с её RAM не веса (#175); negative: без порта; строка связана с её кусками на полосах")
    check([row[0] for row in lg] == ["Hermes-4-70B", "Qwen3-Embedding-0.6B", "gigaam <v3>", "other processes", "Xorg", "gemma-4-12B-it"],
          "порядок группы запущенных: ячейки на картах по размеру, чужие процессы после всех ячеек, даже если больше какой-то из них (issue #22); "
          "прогревающаяся — за ними, в своей группе (issue #174)")
    check(got["squeezeDoing"] == "squeezed by its memory ceiling: 46.0 GiB of 45.0 GiB",
          "issue #183: a squeezed cell in the Running column is named by its ceiling, not by the slow speed it shows")
    ceilings = got["ramCeilings"]
    known = ceilings["known"]
    check('ui-lane-limit--soft" style="--limit-from: 81.25%; --limit-to: 87.5%"' in known["html"]
          and 'ui-lane-limit--hard" style="--limit-from: 81.25%; --limit-to: 93.75%"' in known["html"],
          "#219: the headroom runs from scope charge to each ceiling on the machine scale, after the system block")
    check(known["blocks"] == ceilings["missing"]["blocks"] == [16, 32] and known["free"] == ceilings["missing"]["free"] == "16.0 free"
          and known["links"] == [75] and "ui-lane-lead" in known["html"] and known["html"].count("ui-lane-blk ") == 2,
          "#219: ceilings never enter the occupancy, change free RAM or move the separate connector")
    check(all(part in known["title"] for part in ("36.0 GiB", "40.0 GiB", "4.0 GiB", "44.0 GiB", "8.0 GiB", "Other processes"))
          and all(part in known["row"] for part in ("MemoryHigh", "MemoryMax")),
          "#219: hover states charge, limits, headroom and that other processes can use the RAM")
    check(all("Scope readings unavailable" in ceilings[case]["title"] and "ui-lane-limit" not in ceilings[case]["html"]
              for case in ("missing", "noCharge"))
          and "MemoryHigh: unavailable" in ceilings["noLimits"]["title"] and "MemoryMax: unavailable" in ceilings["noLimits"]["title"]
          and "ui-lane-limit" not in ceilings["noLimits"]["html"],
          "#219: missing scope and missing limits have words and no zero marker")
    check("ui-lane-limit--hard" in ceilings["hardOnly"]["html"] and "ui-lane-limit--soft" not in ceilings["hardOnly"]["html"]
          and "ui-lane-limit--soft" in ceilings["equal"]["html"] and "ui-lane-limit--hard" not in ceilings["equal"]["html"],
          "#219: draw a hard-only limit and draw coincident limits once")
    check('ui-lane-limit--soft" style="--limit-from: 87.5%; --limit-to: 87.5%"' in ceilings["over"]["html"]
          and 'ui-lane-limit--hard is-off-scale" style="--limit-from: 90.63%; --limit-to: 100%"' in ceilings["over"]["html"]
          and "2.0 GiB over" in ceilings["over"]["title"] and "ui-lane-limit" not in ceilings["noScale"]["html"]
          and "40.0 GiB" in ceilings["noBlock"]["row"] and "ui-lane-limit" not in ceilings["noBlock"]["html"],
          "#219: an exceeded cap has no positive headroom; an off-scale cap has no false endpoint and absent measurements have no marker")
    live_ram = got["liveRamCeilings"]
    check("--limit-from: 81.25%; --limit-to: 87.5%" in live_ram["before"]
          and "--limit-from: 84.38%; --limit-to: 89.06%" in live_ram["changed"]
          and live_ram["writes"] == 2 and live_ram["gone"] == "" and live_ram["after"] == 3,
          "#219: scope-only live updates move the marks, skip unchanged frames and clear absent readings")
    ram_css = dict(CssRules.rules(CssRules.split((ROOT / "static" / "css" / "ui.css").read_text(encoding="utf-8"))[0]))
    check(ram_css.get(".ui-lane-overlay", {}).get("position") == "absolute"
          and ram_css.get(".ui-lane-overlay", {}).get("pointer-events") == "none"
          and ram_css.get(".ui-lane-limit--soft", {}).get("border-block-start-style") == "dashed"
          and ram_css.get(".ui-lane-limit--hard", {}).get("inset-block-end") == "2px"
          and ram_css.get(".ui-lane-limit.is-off-scale::after", {}).get("content") == "none",
          "#219: headroom is an overlay with distinct marks and no pointer interception")
    check("squeezed" not in got["roomDoing"] and got["roomDoing"] == "240",
          "negative: a cell under its ceiling says its speed here — the squeeze is news, the room is not")
    check(_en("cwScopeSqueezedMeans") in got["squeezeHover"],
          "issue #204: строка «Запущенные» узка для объяснения — в своей подсказке она говорит его коротко, теми же словами, что и плашка")
    check(_en("cwScopeSqueezedMeans") not in got["roomHover"] and _en("cwScopeSqueezedFix") not in got["roomHover"],
          "negative (issue #204): строка сборки с запасом не получает ни слова о задавливании — заранее не пугают")
    check(got["legendShape"] == [["caption", "running", "", "Running"], ["row", "c22020"], ["row", "c22001"], ["row", "c22003"],
                                 ["row", "other processes"], ["row", "Xorg"],
                                 ["caption", "coming", "", "Starting"], ["row", "c22010"]],
          "три группы (issue #22): запущенные под своей подписью, а та, что ещё грузит модель, — под подписью запускающихся (issue #174: «в "
          "запущенных уже та модель что слева видна как запускающаяся»); negative: ни конфигураций (модель не выбрана), ни «· its cells», "
          "ни «Outside the library»")
    wm = got["warming"]
    check(wm["group"] == [["caption", "coming", "", "Starting"], ["row", "c22010"]]
          and wm["kind"] == "estimate" and wm["series"] is None and wm["look"] == "ui-lane-c ui-lane-c--estimate",
          f"issue #174 (владелец: «\"в запущенных\" уже та модель что слева видна как запускающаяся»): сборка, чей процесс стоит и ещё читает "
          f"модель, — в списке под подписью запускающихся, их видом, а не зелёной работающей (получено {wm['group']}, {wm['look']!r})")
    check(wm["figure"] == "7.0 GiB" and wm["where"] == "GPU 0 + RAM" and wm["doing"] == "loading its weights",
          f"issue #174: цифра строки — та, что замерила машина (без «≈»), и строка говорит, где сборка и что она делает; #175: её RAM не веса — "
          f"уже её кусок на полосе (получено {wm['figure']!r}, "
          f"{wm['where']!r}, {wm['doing']!r})")
    check(wm["runningLook"] == "ui-lane-c ui-lane-c--s4",
          f"negative: работающая рядом осталась своим цветом серии (получено {wm['runningLook']!r})")
    check(wm["pieces"] == [[[2048, 3, None, False]], [], [[5, 3, "service", False]]],
          f"negative: полосы не тронуты — кусок прогревающейся сборки стоит своим цветом и своей цифрой, без пометки запуска, которую носят "
          f"те, у кого ещё ничего не замерено (issue #98); её RAM — заштрихованный кусок того же цвета (#175) (получено {wm['pieces']})")
    check(all(row[0] not in ("c22007", "c22014") for row in lg) and len(lg) == 6,
          "negative (issue #22): стоящая (c22007) и ячейка без модели (c22014) больше не строки этого списка — остановленные конфигурации видны, только "
          "когда выбрана их модель")
    check([row[3] for row in lg[:2]] == ["running", "running"] and lg[5][3] == "loading its weights",
          "что делает: скорость только когда ячейка отвечает; работающая без запроса — своё состояние, а та, что ещё грузит модель, — что грузит, "
          "и стоит она в своей группе (issue #174)")
    check(lg[2][1] == "" and lg[2][2] == "no place yet" and lg[2][3] == "memory not measured",
          "negative: ячейка без куска на полосе — всё равно строка; цифра не сказана — пусто, и слова говорят, что память не замерена и места нет")
    others = [row for row in lg if row[6] == "other"]
    check([row[0] for row in others] == ["other processes", "Xorg"] and all(row[7] is None and row[4] == "machine-map-legend-other" for row in others) and lg.index(others[-1]) == 4,
          "чужие процессы от 1 ГБ — в конце того, что на картах, и не кнопки")
    check(r["room"] == [["24.0 free", "24.0 GiB free now"], ["≈4.0 left", "≈4.0 GiB will be left after the start"],
                        ["≈0.0 left", "≈0.0 GiB will be left after the start"], ["", ""]],
          "место у полосы: без доли на ней — замер как есть, «свободно сейчас»; с долей плана или выбранной ячейки — остаток своим словом и "
          "знаком оценки, в подсказке целиком «останется после запуска» (issue #153: «≈23.7 своб.» под планом 25.1 ГБ в RAM прочли как "
          "свободное до плана); negative: без доли — не «останется»; доля больше свободного — не меньше нуля; машина цифр не сказала — "
          f"ни слов, ни подсказки, а не «0 своб.» (получено {r['room']})")
    check(r["where"] == ["GPU 0", "GPU 1–4", "GPU 0, 2–3, 5", "GPU 1 + RAM", "RAM", ""], "где лежит: карты подряд одним отрезком, с пропуском через запятую, и RAM")
    pl = r["planned"]
    print("  план в списке:", pl["rows"], pl["lines"])
    check(len(pl["rows"]) == 2 and all(row[0] != "gemma" for row in pl["rows"]),
          "negative (issue #22): выбранная стоящая (gemma, c22007) больше не строка списка — её пунктир на полосах остался (ниже), а строки у неё нет, "
          "пока не выбрана её модель; в списке только то, что держит память")
    check([row[1] for row in pl["rows"][:2]] == ["8.0 GiB", "4.0 GiB"], "работающие — самая большая первой")
    check(all(k[2] == "estimate" and k[1] == 0 and k[3] is True for lane in pl["lines"] for k in lane if k[0] == "c22007") and sum(1 for lane in pl["lines"] for k in lane if k[0] == "c22007") == 2,
          "линия того, что будет запущено, занимает первое место и рисуется всегда")
    check(pl["html"].startswith('<div class="machine-rack-lanes ui-lanes"><div class="rack-header">')
          and 'data-rack-name>Free</span>' in pl["html"] and 'data-rack-period' in pl["html"]
          and '</div><div class="machine-rack-list"><div class="ui-legend" data-machine-legend><div class="ui-legend-item" data-legend-key="group:running"><div class="ui-legend-cap" data-t="machine-map-group" data-t-id="running"><span>Running</span></div></div><div class="ui-legend-item" data-legend-key="cell:c22001"><button type="button" class="ui-legend-row ui-lane-c ui-lane-c--s2" aria-pressed="false" aria-expanded="false"' in pl["html"],
          "стойка: заголовки столбцов, полосы, рядом список с подписью группы запущенных — в рамке, которая не листается (в ней лежит раскрытая часть строки); "
          "negative (issue #92): над списком нет строки заголовков — «GB» стоял справа, вдали от чисел; единица теперь у каждого числа")
    check("ui-legend-heads" not in pl["html"] and '<strong class="ui-legend-name">' in pl["html"]
          and re.search(r'<strong class="ui-legend-name">[^<]*</strong><span class="ui-legend-figure">\d+\.\d GiB</span>', pl["html"]),
          "issue #92: число строки стоит сразу за её именем и говорит свою единицу («8.0 GiB»)")
    m3, m4, mr = r["metrics"]
    check([x["word"] for x in m3] == ["33.6%", "25.8%", "117.7 W"] and m3[0]["attrs"] == 'data-t="machine-map-metric" data-t-id="gpu-3:load" data-machine-chart="node:h1:gpu"'
          and m3[0]["valAttrs"] == 'data-node-metric-val="h1:gpu:3"' and m3[1]["sparkAttrs"] == 'data-node-metric-spark="h1:mem:3"' and m3[2]["valAttrs"] == 'data-node-metric-val="h1:power:3"',
          "у карты свои загрузка, память и мощность, с ключами монитора; нажатие открывает график машины")
    check([x["word"] for x in m4] == ["—", "—", "—"], "negative: что карта не сказала, то прочерк, а не ноль")
    check([x.get("word") for x in mr] == ["—", "13.2%", None] and mr[0]["valAttrs"] == 'data-node-metric-val="h1:cpu"' and mr[1]["valAttrs"] == 'data-node-metric-val="h1:ram"' and mr[2] == {} and "data-machine-chart" not in mr[0]["attrs"],
          "у RAM загрузка процессора и занятая память; negative: монитор её не измерил — прочерк, а не среднее за минуту (#653, test_js_cpu_load.py); "
          "мощности у неё нет, ячейка пустая")
    check('data-machine-chart="node:h1:vram" data-t="machine-map-total" data-t-id="vram"><span data-node-metric-val="h1:vram">—</span>' in r["totals"] and "All cards" in r["totals"], "итог по всем картам — в строке шапки страницы, с теми же ключами монитора, что и раньше")
    check(r["noTotals"] == "", "negative: карт нет — итога нет")
    check(r["speed"] == ["38", "", "", ""] and r["speedRow"] == "52", "скорость модели в её строке, только пока она отвечает; negative: удержанная скорость и не сказанная — пусто")
    check('<p class="ui-legend-empty">Nothing holds memory here</p>' in r["emptyHtml"], "negative: память никто не занимает — так и сказано, список не пуст молча")
    check(r["smallPlan"]["rows"] == [["c22020", "8.0 GiB"], ["", "8.0 GiB"]],
          "negative (issue #22): выбранная стоящая (c22007) не строка списка — только то, что на картах, и чужие процессы (без имени ячейки); её пунктир на полосах остался (ниже)")
    check(r["smallPlan"]["slots"] == [["c22007", 0], ["c22020", 1]], "линия того, что будет запущено, на первом месте и рядом с чужой линией")
    check(r["order"] == [["c22001", "c22020"], ["c22020", "c22001"]], "список по размеру: самая большая первой, и порядок идёт за цифрами")
    check(r["priceInRow"] == "9.0 GiB goes to RAM · the processor computes it", "цену RAM говорит и строка ячейки: полосы под стойкой больше нет")
    check(r["price"] == ["9.0 GiB goes to RAM · the processor computes it", "fits on the cards", "9.0 GiB goes to RAM", "9.0 GiB goes to RAM"],
          "цена RAM сказана на панели, раз на полосе слов нет: считает процессор — только у llama.cpp с частью на картах; negative: у vLLM и без карт этого не сказано")
    check([k["owner"] for k in r["card0"]["links"]] == ["c22010", "c22020"] and [k["owner"] for k in r["ram"]["links"]] == ["c22010", "c22020"]
          and r["card0"]["links"][1] == {"slot": 1, "up": False, "down": True, "here": True, "from": r["card0"]["links"][1]["from"], "owner": "c22020", "shown": True, "series": 4}
          and r["card1"]["links"][1] == {"slot": 1, "up": True, "down": True, "here": True, "from": r["card1"]["links"][1]["from"], "owner": "c22020", "shown": True, "series": 4}
          and r["ram"]["links"][1] == {"slot": 1, "up": True, "down": False, "here": True, "from": r["ram"]["links"][1]["from"], "owner": "c22020", "shown": True, "series": 4}
          and r["card0"]["links"][1]["from"] == 50 and r["card1"]["links"][1]["from"] == 25.15 and r["ram"]["links"][1]["from"] == 14.54,
          "линия идёт от первой карты до второй и до ОЗУ, где у сборки её заштрихованный кусок (#175), с начала свободной части бруска; "
          "в ОЗУ входят линии только тех сборок, что держат в ней память")
    skip = r["skip"]
    check(skip[0][0][0]["down"] is True and skip[1][0] == [{"slot": 0, "up": True, "down": True, "here": False, "from": 0, "owner": "c22020", "shown": False, "series": 1}]
          and skip[1][1] == [] and skip[2][0][0]["up"] is True and skip[2][0][0]["down"] is False,
          "сборка на 1-й и 3-й картах: линия проходит мимо 2-й, там ни куска, ни подписи")
    check('class="ui-lane-link ui-lane-c is-up is-down" data-lane-owner="c22020"' in r["skipHtml"] and "ui-lane-lead" not in r["skipHtml"],
          "negative: на пропущенной карте линия без точки и без отвода к бруску")
    check(r["blind"][1][1:] == [0, 0] and r["blindWords"] == "1.0 GiB · 13% of the card" and r["blind"][0][2] == 0,
          "negative: у карты без размера нет ни подписи, ни линии, и кусок на ней не считается частью")
    check(r["noCell"][0][1:] == [[], []], "negative: нет ячеек — нет подписей и линий")
    check(r["strata"] == [[["30.0 GiB · the most used weights · the card computes"], ["30.0 GiB"], 1],
                          [["39.0 GiB · all its weights · the processor computes the rest"], ["39.0 GiB"], 1]],
          f"Strata: кусок на карте и её RSS в ОЗУ — два куска, сшитых линией, и каждый говорит, что он такое, а не «часть 1 из 2» (получено {r['strata']})")
    b = r["basalt"]
    ram_words = lambda lanes: lanes[1][0][0]
    check(ram_words(b["measured"]) == "39.0 GiB · the experts that do not fit in RAM are read from the file · now 30 of 640 sampled experts are on the disk"
          and b["measured"][1][0][1].endswith(" · " + ram_words(b["measured"])),
          f"Basalt: подпись куска в ОЗУ и её подсказка называют долю экспертов на диске числами движка (получено {b['measured']})")
    check(ram_words(b["none"]).endswith("now 0 of 640 sampled experts are on the disk"),
          "Basalt: измеренный нуль сказан нулём: карту прочли, и на диске нет ни одной ячейки")
    check(all(w[0][0] == "39.0 GiB · the experts that do not fit in RAM are read from the file · share on the disk not measured" for w in b["unmeasured"]),
          f"negative: движок не назвал число, назвал не число или бессмыслицу (больше, чем всего, нуль ячеек, слово, дробь) — «не измерено», не 0 (получено {b['unmeasured']})")
    check("all its weights" not in json.dumps(b["measured"] + b["none"] + b["unmeasured"]) and "processor computes the rest" not in json.dumps(b["measured"]),
          "negative: у сборки с файловой стороной нет слов «все веса» (machineNoteAllRam)")
    check(b["measured"][0][0][0] == "30.0 GiB · the most used weights · the card computes",
          "Basalt: на карте лежат самые нужные эксперты: подпись куска на карте прежняя")
    check(ram_words(b["strata"]) == "39.0 GiB · all its weights · the processor computes the rest" and "sampled experts" not in json.dumps(b["strata"]),
          "negative: сборка без отметки файловой стороны (Strata) говорит прежнее, и число экспертов ей не приписано, даже если оно пришло")
    check(r["mapped"] == [[["30.0 GiB · part 1 of 2 · Strata"], 1], [["39.0 GiB · part 2 of 2 · Strata"], 1]],
          "issue #175 (прежде это было negative): у сборки на карте, что только отображает файл модели, её RSS в ОЗУ — второй её кусок, сшитый "
          "с картой линией; что это не веса, говорит подпись её куска в ОЗУ (её блок проверен выше), а не доля")


def section_rides(got):
    print("веса vLLM в RAM, едут на карту:")
    r = got["rides"]
    check(r["fits"] == {"verdict": "rides", "cards": [["1", 28, 20, 8]], "ram": [12, None, None], "need": 28},
          f"карта и её доля как всегда, на ней меньше весов и больше кэша; в RAM сказанное; вердикт свой (получено {r['fits']})")
    check(r["none"]["verdict"] == "card" and r["none"]["ram"][0] == 0, "negative: ничего не оставили: обычная ячейка на карте")
    check(r["short"]["verdict"] == "none", "negative: в RAM столько нет: не влезет, как и при нехватке карты")
    check(r["blind"]["verdict"] == "rides", "negative: машина не сказала, что занято в RAM: не отказ, а сказанное как есть")
    check(r["over"]["verdict"] == "none", "negative: и так не влезает на карту: не влезет")
    check(r["words"] == "12.0 GiB stays in RAM and comes to the card for every pass" and r["tone"] == "idle", "панель называет цену словами, и план не зелёный: будет медленнее")
    check(r["speedWords"] == "12.0 GiB stays in RAM and comes to the card for every pass: ≈ 4.8 tokens/s, 40× slower",
          f"оценка скорости (DecodeSpeed) — в тех же словах, когда её можно посчитать (получено {r['speedWords']!r})")
    check(r["speedNone"] is None, "negative: все веса на карте — вердикт не «rides», оценки в словах нет")
    check(r["speedFacts"][0] == {"now": 4.77, "full": 192, "slower": 40.3} and r["speedFacts"][1] is None,
          "факты ячейки берут оценку у размещения vLLM; нет оценки — null, а не выдуманное число")
    check(r["keeps"] == [False, True, True, False],
          "vLLM держит RAM только с весами в ней: реестр говорит за весь раннер, а ячейка без них рисуется как прежде; Strata как была; negative: реестр не сказал — нет")
    check(r["said"] == 7.5 and r["field"] == "7.5", "строитель читает поле и переносит то, что посчитало правило")
    q = got["planMap"]["question"]
    check(q["start"] == "Start NousResearch/Hermes · Q4_K_M on GPU 1?"
          and q["evict"] == "Stop google/gemma · Q8_0 and start NousResearch/Hermes · Q4_K_M on GPU 1?"
          and q["moved"] == "Restart NousResearch/Hermes · Q4_K_M on GPU 1?",
          f"issue #102: вопрос старта плана называет ячейку и тех, кто уступает, тем именем, которым их показывает страница (подпись хранилища: "
          f"посчитанная строителем, иначе собранная из частей) (получено {q['start']!r}, {q['evict']!r}, {q['moved']!r})")
    check(q["launch"] == "Make assembly NousResearch/Hermes · Q4_K_M and start it on GPU 1?"
          and q["launchEvict"] == "Stop google/gemma · Q8_0, make assembly NousResearch/Hermes · Q4_K_M and start it on GPU 1?",
          f"issue #102: сборка, которой ещё нет, спрошена именем ячейки, которую сделает старт, — как её покажет страница (получено {q['launch']!r})")
    check("Hermes on" not in q["start"] and "Hermes ·" not in q["launch"].replace("NousResearch/Hermes ·", "") and "gemma and" not in q["evict"],
          "negative (issue #102): ни короткого имени доски («Hermes», «gemma»), ни слов сборщика («Hermes · Q4_K_M») в вопросе")
    warned = "Last time this file did not load: wrong number of tensors (llama.cpp b9947, 11/16)."
    check(q["warned"] == f"{warned} Start NousResearch/Hermes · Q4_K_M on GPU 1?"
          and q["launchWarned"] == f"{warned} Stop google/gemma · Q8_0, make assembly NousResearch/Hermes · Q4_K_M and start it on GPU 1?"
          and q["sameWarned"].startswith(f"{warned} This machine already has this assembly: assembly c22020"),
          f"issue #155: старт плана сборки, чей файл в прошлый раз не загрузился с её движком, спрашивает один раз, сначала называя ошибку, — "
          f"и у сохранённой, и у той, что строится, и у той, что машина уже хранит (получено {q['warned']!r}, {q['launchWarned']!r}, {q['sameWarned']!r})")
    check(q["refusing"] == q["start"],
          f"negative: вердикт, который старт запрещает (файла нет), в вопрос не идёт — такого старта нет (получено {q['refusing']!r})")
    check(q["shown"] == ["NousResearch/Hermes · Q4_K_M", "google/gemma · Q8_0", "nope", "Hermes"],
          f"MachinePick.shownOf — имя, которым страница показывает ячейку (им же провал старта называет её); negative: неизвестная — своим номером, "
          f"короткое имя (nameOf) осталось только для ярлыка перетаскивания (получено {q['shown']})")
    p = got["planMap"]["rides"]
    print_lanes = p["lanes"]
    check(print_lanes[1]["blocks"] == [["c22020", "estimate", 20480], ["c22020", "estimate-cache", 8192]] and print_lanes[2]["blocks"] == [["c22020", "estimate", 12]],
          "на карте пунктиром веса и кэш, в RAM пунктиром то, что едет")
    check(print_lanes[1]["notes"] == ["≈28.0 GiB · part 1 of 2 · vLLM"] and print_lanes[2]["notes"] == ["≈12.0 GiB · part 2 of 2 · vLLM · comes to the card for every pass"],
          f"подпись в RAM говорит, что считает всё равно карта: это не «считает процессор» llama.cpp (получено {print_lanes[2]['notes']})")
    check(print_lanes[0]["grips"] == [] and print_lanes[1]["grips"] == [] and print_lanes[2]["grips"] == [[True, "Drag: how much of it lies on RAM"]],
          "ручка одна, на RAM: доля карты — GPU_MEMORY_UTILIZATION, её ручка не трогает")
    check(print_lanes[1]["links"] == 1 and print_lanes[2]["links"] == 1, "куски сшиты линией, как у других")
    check("12.0 GiB stays in RAM and comes to the card for every pass" in p["panel"] and "CPU_OFFLOAD_GB=12" in p["panel"] and "<b>→ GPU 1 · RAM</b>" in p["panel"],
          "строка плана: куда, какая цена и что изменится")
    check("not counted" not in got["planMap"]["ridesSize"], f"negative: доля RAM посчитана: «не считается» здесь неправда (получено {got['planMap']['ridesSize']})")
    run = got["planMap"]["ridesRunning"]
    check(run == [[], ["28.0 GiB · part 1 of 2 · vLLM"], ["14.0 GiB · part 2 of 2 · vLLM · comes to the card for every pass"]],
          f"работающая: кусок в RAM — её RSS, и подпись та же (получено {run})")


def section_launch_map(got):
    print("собираемый запуск на стойке:")
    lm = got["launchMap"]
    check(lm["ghost"] is not None and lm["ghost"][0] == "new" and sum(lm["dashes"]) > 0,
          f"собранный запуск выбран под ключом сборки — на полосах его пунктир, как у стоящей ячейки (получено {lm['ghost']}, {lm['dashes']})")
    check(lm["untold"] is None and lm["notChosen"] is None, "negative: запуск не сказан карте или не выбран — пунктира нет")
    check("new" not in lm["bench"], "negative: в списках машины его нет — ни строки, ни счёта")
    check("data-machine-place" not in lm["choice"] and "data-machine-place" not in lm["planned"]["choice"],
          "negative (issue #20): последняя строка запуска без кнопок мест — раскладка по картам перетаскиванием на карте")
    check(" hidden" not in lm["choice"].split(">")[0], "строка выбранного запуска видна")
    pl = lm["planned"]
    check(pl["ghost"] is not None and pl["ghost"][0] == "new" and pl["chosen"] == "new" and 'data-machine-plan-start="new"' in pl["choice"],
          "план для запуска: он выбран, пунктир по плану, в его строке Start плана")
    check(lm["plannedUntold"] is None, "negative: план под ключом, которого карта не знает, — пунктира нет")
    check(lm["targets"] == ["no", "ok", "ok"], f"пока ячейку несут, каждая полоса говорит, можно ли туда (получено {lm['targets']})")
    check(lm["noTargets"] == [None, None, None] and lm["notDragging"] == [None, None, None], "negative: без ответа по полосам или без переноса — полосы молчат")
    check(lm["ringNoPlan"] == [None, None, "no"], "defect-history: отказ над полосой без плана в руке тоже красит её кольцо — раньше кольцо было только при положенном плане")
    check(lm["page"] == [True, True, False], "сборка — под картой и над списком; negative: движки не сказаны — сборки нет")
    check(lm["live"] == [0, 1, True, True], "живой патч переписывает строку запуска, когда меняется план; negative: план тот же — не трогает")
    check(lm["liveUntold"] == 1, "negative: запуск не сказан — его строку патч не пишет")


def section_take(got):
    print("взятая сборка подсвечивает полосы (#513):")
    take = got["take"]
    bare = [["", ""], ["", ""], ["", ""]]
    lit = [["no", ""], ["ok", ""], ["no", ""]]
    check(take["before"] == {"marks": bare, "whole": 0}, f"negative: пока ничего не взято, полосы без отметок (получено {take['before']})")
    check(take["taken"] == {"marks": lit, "whole": 0},
          f"defect-history: сборку взяли, блоки и подписи те же — полосы уже говорят, куда можно, и не переписаны целиком (получено {take['taken']})")
    check(take["refused"] == {"marks": [["no", "no"], ["ok", ""], ["no", ""]], "whole": 0},
          f"defect-history: над полосой, что отказывает, — кольцо отказа, хотя полосы стоят как стояли (получено {take['refused']})")
    check(take["away"] == {"marks": lit, "whole": 0}, f"указатель ушёл с полосы — кольцо снято, подсветка осталась (получено {take['away']})")
    check(take["released"] == {"marks": bare, "whole": 0}, f"отпустили — отметок нет (получено {take['released']})")
    check(take["escaped"] == {"marks": bare, "whole": 0}, f"Escape — отметок нет (получено {take['escaped']})")
    check(take["over"]["marks"] == [["no", ""], ["ok", "ok"], ["no", ""]] and take["over"]["whole"] > 0,
          f"над полосой, что берёт: план нарисован, полосы переписаны, кольцо и подсветка на месте (получено {take['over']})")
    check(take["overReleased"]["marks"] == bare, f"defect-history: отпустили в стороне после этого — подсветка не остаётся (получено {take['overReleased']})")
    check(take["part"] == {"marks": [["no", ""], ["no", ""], ["no", ""]], "whole": 1},
          f"часть модели (#504) — как раньше: слово на полосе переписывает полосы целиком (получено {take['part']})")
    check(take["partReleased"] == {"marks": bare, "whole": 2}, f"часть отпустили — полосы переписаны снова, отметок нет (получено {take['partReleased']})")


def section_plan_map(got):
    print("план на стойке:")
    p = got["planMap"]
    off = p["off"]
    check(off["chosen"] == "" and all(not l["grips"] for l in off["lanes"]), "negative: плана нет и никто не выбран — ни пунктира, ни ручек")
    on = p["on"]
    check(on["chosen"] == "c22020" and [b for b in on["lanes"][1]["blocks"]] == [["c22020", "estimate"], ["c22020", "estimate-cache"]],
          "план: его ячейка выбрана, на карте её пунктир — веса и кэш")
    check(on["lanes"][1]["notes"] == ["≈20.0 GiB · 63% of the card · layers 0–19"], f"подпись: сколько, сколько карты, какие слои (получено {on['lanes'][1]['notes']})")
    check(on["lanes"][1]["free"] == "≈12.0 left" and on["lanes"][1]["freeTitle"] == "≈12.0 GiB will be left after the start"
          and on["lanes"][0]["free"] == "12.0 free" and on["lanes"][2]["free"] == "50.0 free",
          f"план в руках — его дорожка говорит, что останется после запуска (остаток — со знаком оценки), а дорожки, где его нет, — свою "
          f"свободу числом машины (получено {[(l['free'], l['freeTitle']) for l in on['lanes']]})")
    g1 = on["lanes"][1]["grips"][0]
    check(g1[0] is True and g1[2] == "Drag: how much of it lies on GPU 1" and 'data-machine-grip="1"' in g1[3] and 'data-machine-grip-from="0"' in g1[3] and 'data-machine-grip-whole="32"' in g1[3]
          and 'data-machine-grip-holds="20"' in g1[3] and 'data-t="machine-map-grip" data-t-id="1"' in g1[3] and g1[1] == 62.51,
          f"заполненная ручка на конце куска: откуда начинается доля, сколько всего, сколько держит (получено {g1})")
    g0 = on["lanes"][0]["grips"][0]
    check(g0[0] is False and g0[2] == "Drag: put a part of it on GPU 0" and 'data-machine-grip-from="12"' in g0[3] and 'data-machine-grip-holds="0"' in g0[3],
          "на карте с местом, где куска нет, — полая ручка: добавить её")
    check(on["lanes"][2]["grips"][0][0] is False, "и на RAM — полая")
    planned = launch_of(on["panels"], "c22020")
    check('data-t-state="planned"' in planned and "<b>→ GPU 1</b>" in planned and "data-machine-plan-start" in planned and "Start here" in planned
          and "data-machine-plan-cancel" in planned and "changes " in planned and 'data-machine-panel="c22007"' in on["panels"],
          "строка плана: куда, что поменяется, своя кнопка запуска и отмена; у других последняя строка на месте")
    check("data-machine-place" not in planned and "ui-pill" not in planned,
          "negative (issue #20): строка плана — только слова, Start и Cancel, без пилюль GPU/RAM")
    check('data-t="machine-model-window"' in planned or "data-cell-window-open" not in planned, "negative: кнопки самой строки на месте")
    check("DEVICE=CUDA1" in on["panels"] and "THREADS=" not in on["panels"].split("changes ")[1].split("<")[0],
          "в словах только то, что отличается от сохранённого: потоков места было столько же, а THREADS оператора план не трогает (issue #127)")
    check(p["busy"].count("disabled") == 2, "пока запуск идёт, обе кнопки плана закрыты")
    fz, uf = p["frozen"], p["unfrozen"]
    check(fz["verdict"] == "card" and [c["gb"] for c in fz["cards"]] == [20] and fz["ramGb"] == 0,
          f"defect-history (1.3.695, стенд): пока идёт запуск, план рисуется на показанной машине, а не на чтении карт, отставшем от стопа (получено {fz})")
    check(uf["verdict"] != "card" and uf["ramGb"] > 0, f"negative: без запуска — по живой машине, где карта занята (получено {uf})")
    check(p["othersLive"] is True, "negative: замороженная машина только у ячейки плана: другие ячейки считаются по живой")
    dr = p["dragging"]
    check(all(not l["grips"] for l in dr["lanes"]), "negative: пока тащат, ручек нет: план не утверждён")
    check('data-machine-drop="ok"' in dr["lanes"][1]["attrs"] and "data-machine-drop" not in dr["lanes"][0]["attrs"] and 'data-machine-drop="no"' in p["draggingNo"],
          "полоса под указателем говорит, ляжет ли; другие молчат")
    ev = p["evict"]
    check(ev["holders"] == [] and [b[0] for b in ev["lanes"][0]["blocks"]] == ["c22020", "c22020"] and ev["lanes"][0]["free"] == "≈4.0 left"
          and ev["lanes"][0].get("freeTitle") == "≈4.0 GiB will be left after the start",
          "вытесняемая не рисуется, её место считается свободным, а под полосой — то, что останется после плана, словами остатка и со знаком оценки")
    check(ev["bench"] == ["c22007", "c22020"] and "gives way: gemma" in ev["panels"] and "gives way: :" not in ev["panels"],
          "но в списке она есть, и строка плана говорит, кто уступит — именем, как её называет доска; negative: не портом")
    mv = p["moved"]
    moved_line = re.search(r'<span class="machine-pick-words">(.*?)</span>', mv["choice"]).group(1)
    standing_line = re.search(r'<span class="machine-pick-words">(.*?)</span>', on["choice"]).group(1)
    check("<b>→ GPU 1 · RAM</b> 7.6 GiB goes to RAM · the processor computes it · changes " in moved_line,
          f"работающая: куда ляжет — словами, в её второй строке этого нет (получено {moved_line})")
    check(re.search(r"</b> changes ", standing_line) is not None,
          f"negative: стоящая: сразу что изменится, куда ляжет уже сказала её вторая строка (получено {standing_line})")
    check([b[0] for b in mv["lanes"][0]["blocks"]] == [] and [b for b in mv["lanes"][1]["blocks"]][0] == ["c22007", "estimate"] and "Restart here" in mv["panels"],
          "перенос работающей: со старой карты убрана, на новой пунктиром, кнопка «Перезапустить здесь»")
    check("disabled" in p["noFit"].split('data-t-state="planned"')[1] and "machine-pick--bad" in p["noFit"] and "won&#39;t fit now" in p["noFit"].replace("won't", "won&#39;t"),
          "не влезает: запуск закрыт, строка плана красная и говорит почему")
    check(p["chosenNoPlan"] == [1, 1, 1], "у выбранной стоящей llama.cpp ручки есть и без плана: первый сдвиг его создаст")
    check(p["chosenPinned"] == [0, 0, 0], "negative: у сервера одной карты долей нет")
    check(p["fullCard"] == [0, 1, 1], "negative: на полной карте полой ручки нет: положить туда нечего")
    np = p["noPlaces"]
    check(all("data-machine-place" not in np[k] and "ui-pill" not in np[k] and "machine-pick-acts" not in np[k] for k in ("stopped", "running")),
          "negative (issue #20): последняя строка без плана не рисует кнопок мест — раскладка по картам только перетаскиванием на карте")
    lv = p["live"]
    check(lv["quiet"] == 0 and lv["laid"] == [1, True] and lv["again"] == 1 and lv["cleared"] == [2, False], "последняя строка пишется целиком только когда план поменялся")
    check(p["otherCell"] == [False, "c22007"], "выбрал другую ячейку: план снят")
    check(p["sameCell"] == [True, "c22020"], "negative: выбрал свою: план на месте")
    r = p["release"]
    check(r["shown"] == [True, "", False] and r["planned"] == [True, "", False],
          f"issue #152: сборку, что показывал блок, нажатие строки списка моделей отпускает и на стойке; её неприменённый план уходит с ней — "
          f"намеренно: план принадлежит своей ячейке (получено {r['shown']}, {r['planned']})")
    check(r["starting"] == [True, "", True], f"negative: план, чей старт уже идёт, остаётся — старт идёт дальше (получено {r['starting']})")
    check(r["otherPlan"] == [True, "", True] and r["otherChosen"] == [False, "c22007", True] and r["nothing"] == [False, "", False],
          "negative: план другой ячейки не трогается; выбрана другая ячейка — её выбор и план не трогаются; ничего не выбрано — ничего не меняется "
          f"(получено {r['otherPlan']}, {r['otherChosen']}, {r['nothing']})")


def section_open_rows(got):
    print("список у стойки (issue #22): три группы — запущенные, запускающиеся, остановленные конфигурации выбранной модели:")
    o = got["order"]
    check(o["full"] == [["caption", "running", "", "Running", None], ["c22020", "Hermes-GGUF · Q4", "running", 1, False, True, False],
                        ["caption", "picked-configs", "", "Stopped assemblies · 2", None],
                        ["c22007", "Zeta-GGUF · Q5_K_M · llama.cpp", "stopped", "idle", False, True, False],
                        ["c22008", "Zeta-GGUF · Q8_0 · llama.cpp", "stopped", "idle", False, True, True]],
          "три группы владельца (issue #22): запущенные (ячейки на картах, потом чужие процессы), запускающиеся, и остановленные сборки выбранной "
          "модели (issue #5, #67; строка компактная, как у запущенных, issue #69; issue #157: подпись группы одна, строка называет модель, квант и движок). "
          "negative: собираемого запуска нет (его рельс под стойкой), отдельной строки ячейки с планом нет (план на полосах и в окне ячейки), "
          "сломанной (c22009) и ячейки без модели (c22014) нет, свёрнутой «Outside the library» нет")
    check(o["folded"][2] == ["caption", "picked-configs", "", "Stopped assemblies · 2", None]
          and o["folded"][3:5] == [["c22007", "Zeta-GGUF · Q5_K_M · llama.cpp", "stopped", "idle", False, True, False],
                                   ["c22008", "Zeta-GGUF · Q8_0 · llama.cpp", "stopped", "idle", False, True, False]],
          "остановленные сборки выбранной модели стоят своей группой по порядку создания, строка компактная (issue #69); issue #157: подпись — "
          "одна, без имени модели, а каждая строка называет свою модель")
    check(o["none"] == [["caption", "running", "", "Running", None], ["c22020", "Hermes-GGUF · Q4", "running", 1, False, True, False]],
          "negative: у выбранной модели нет остановленных ячеек — её группы нет, и «ячеек здесь ещё нет» не сказано (issue #22): пустая группа не рисуется")
    check(all(r[1] != "picked-configs" for r in o["unpicked"] if r[0] == "caption"), "negative: ничего не выбрано — группы конфигураций нет")
    check(o["bare"] == [["caption", "picked-configs", "", "Stopped assemblies · 1", None], ["c22007", "Zeta-GGUF · Q5_K_M · llama.cpp", "stopped", "idle", False, True, False]],
          "на картах ничего, но конфигурация есть — стоит её группа; пустой группы запущенных нет и пустой заметки нет (issue #22)")
    check(o["empty"] == [], "negative: все три группы пусты — строк нет; список скажет «Память здесь никто не занимает» (RackLegend.empty)")
    html = o["html"]
    cfg = html.split('data-machine-config-row="c22007"')[1].split('<div class="ui-legend-item')[0]
    check('<div class="ui-legend-item is-open" data-legend-key="cfg:c22007" data-machine-config-row="c22007"><button type="button" class="ui-legend-row is-idle is-on" aria-pressed="true" aria-expanded="true"' in html
          and '<div class="ui-legend-more is-idle" data-machine-more="c22007" data-t="machine-map-more" data-t-id="c22007">' in html
          and "machine-config-hash" not in html and "machine-config-del" not in html
          and 'data-t="machine-model-start"' not in cfg and "machine-model-set" not in cfg and "machine-bench-fit" not in cfg
          and '<div class="ui-legend-cap" data-t="machine-map-group" data-t-id="running"><span>Running</span></div>' in html
          and '<div class="ui-legend-cap" data-t="machine-map-group" data-t-id="picked-configs"><span>Stopped assemblies · 2</span></div>' in html,
          "строка сборки (issue #5, #68): элемент с ключом cfg и меткой строки, раскрытая часть без hidden; хэш и лет-го переехали в окно слева — "
          "в правом списке их нет; negative: Start, настройки и вердикт — в окне ячейки, не в строке; подписи групп — запущенные и сборки выбранной модели")
    check("data-machine-outside" not in html and "data-machine-fold" not in html and 'data-t-id="outside"' not in html and 'data-t-id="picked"' not in html
          and 'data-legend-key="cell:new"' not in html and 'data-t-id="c22009"' not in html and 'data-t-id="c22014"' not in html,
          "negative (issue #22): ни складки вне библиотеки, ни группы «· its cells», ни строки сборки, ни сломанной/без модели — в списке только три группы")
    r = got["openRows"]
    check(r["opened"] == ["true", False, True, None],
          "выбор показан на месте: строка говорит, что раскрыта, её часть видна и поднята над соседями; negative: строка сборки о раскрытии молчит")
    check(r["launchChosen"] == ["false", True, False, None], "negative: выбрана сборка — ни одна строка не раскрыта: её раскрытие — строка под рельсом")
    check(r["letGo"] == ["false", True, False, None], "negative: выбор снят — строка закрыта, её часть спрятана")
    co = got["configOpen"]
    check(co["otherChosen"] == [True, False, "false", "false", False, "true"]
          and co["noneChosen"] == [True, False, "false", "false", True, "false"]
          and co["selfChosen"] == [False, True, "true", "true", True, "false"],
          "сборка раскрывается только своим выбором, как обычная ячейка (issue #69): метка строки сборки больше не держит её раскрытой всегда; "
          "выбрана другая ячейка или ничего — её часть спрятана и кнопка молчит о раскрытии; нажатость (aria-pressed) — лишь когда выбрана она")
    one = got["oneForm"]
    check(one["rows"] == [["caption", "running", "attrs,key,words", "Running"],
                          ["machine-map-legend", "c22020", "ornith-ai/Ornith-1.5-122B-GGUF · Q4_K_M"],
                          ["caption", "coming", "attrs,key,words", "Starting"],
                          ["machine-map-legend", "c22021", "bartowski/gemma-4-12B-it-GGUF · Q5_K_M"],
                          ["caption", "picked-configs", "attrs,key,words", "Stopped assemblies · 2"],
                          ["machine-map-config", "c22007", "unsloth/Ornith-1.0-35B-GGUF · Q4_K_M · llama.cpp"],
                          ["machine-map-config", "c22008", "unsloth/Ornith-1.0-35B-GGUF · Q4_K_M · vLLM"]],
          "issue #157: у всех трёх групп одна форма — подпись одна на своей строке (без имени модели: ключ, слова, метка), а под ней строки, "
          "и каждая называет свою модель так, как она лежит в хранилище (производитель/модель · квант); у остановленной — ещё и движок, "
          f"он отличает две сборки одной модели и кванта (получено {one['rows']!r})")
    caps = re.findall(r'<div class="ui-legend-cap"[^>]*>(.*?)</div>', one["html"])
    check(caps == ["<span>Running</span>", "<span>Starting</span>", "<span>Stopped assemblies · 2</span>"] and "<b>" not in one["html"],
          f"issue #157, negative: ни одна подпись списка не несёт имени модели (<b>) — только слова группы (получено {caps!r})")
    em = got["engineMarks"]
    check(em["rows"] == [["c22020", "🦙", "llama.cpp", False, "icon", "llama-server"],
                         ["Xorg", None],
                         ["c22021", "⚡", "vLLM", False, "icon", "vllm"],
                         ["c22007", "🌱", "PrismML", False, "icon", "prism"],
                         ["c22008", "◌", "Basalt", True, "neutral", "basalt"],
                         ["c22009", "◌", "Gone engine", True, "neutral", "gone"],
                         ["c22010", "◌", "engine not known", True, "neutral", ""]],
          "issue #156: у каждой сборки в списке — значок её движка из реестра раннеров (тот же, что в колонке «Движки» и на карточках шага "
          "«Движок»): у работающей — на котором запущена, у запускаемой и у остановленной — которым сделана; движок без значка в реестре "
          "и движок, которого реестр не знает, — нейтральный ◌ с именем в подсказке; несказанный движок — «engine not known»; negative: "
          f"чужого значка нет ни у кого, у чужого процесса (Xorg) знака нет (получено {em['rows']!r})")
    check(em["looks"] == [["c22020", "ui-lane-c"], ["c22021", "ui-lane-c ui-lane-c--estimate"], ["c22007", "is-idle"],
                          ["c22008", "is-idle"], ["c22009", "is-idle"], ["c22010", "is-idle"]],
          f"issue #156: состояние сборки не теряется — точка рядом со значком говорит его своим видом: работает, запускается, стоит (получено {em['looks']!r})")
    h = em["html"]
    check('<span class="ui-lane-dot" aria-hidden="true"></span><span class="ui-legend-mark" role="img" title="llama.cpp" aria-label="llama.cpp" '
          'data-t="machine-map-engine" data-t-id="c22020" data-t-state="icon" data-engine="llama-server">🦙</span><strong class="ui-legend-name">' in h
          and '<span class="ui-legend-mark is-neutral" role="img" title="Gone engine" aria-label="Gone engine" data-t="machine-map-engine" '
              'data-t-id="c22009" data-t-state="neutral" data-engine="gone">◌</span>' in h
          and '<div class="ui-legend-call ui-lane-c has-mark" aria-hidden="true" data-legend-call="c22020"' in h
          and h.count('data-t="machine-map-engine"') == 6,
          "issue #156: значок стоит между точкой и именем, с именем движка в подсказке и для читалки; нейтральный — тише; строка вызова под "
          "строкой со значком начинается под именем (has-mark); negative: значков ровно шесть — по одному на сборку")
    check(all(r[1] == "◌" and r[3] is True for r in em["bare"])
          and [r[2] for r in em["bare"]] == ["llama.cpp", "vLLM", "PrismML", "Basalt", "Gone engine", "engine not known"],
          "issue #156, negative: без строк реестра (доска их ещё не прочла) значки не угадываются — у всех нейтральный, с именем, которое "
          "сказал сборщик доски")
    check(em["of"] == ["⚡", "◌", "engine not known", "vllm", "◌"],
          "EngineMark.of: значок — только строки реестра с тем же id (negative: «VLLM» в другом регистре — не vLLM, а нейтральный); "
          "без id — «engine not known»; без строк — имя по id; нейтральный знак один — ◌")
    ls = got["lastStop"]
    at = 1794829320  # 2026-11-16 11:42 UTC
    check(ls["known"] == ["known", at, "11/16, 11:42 AM", "since November 16, 2026 at 11:42 AM", "Stopped since November 16, 2026 at 11:42 AM"],
          f"issue #158: известная остановка — момент на языке страницы: коротко в строке (день, месяц, время), целиком — в подсказке и в пути "
          f"(получено {ls['known']!r})")
    check(ls["ru"][2:4] == ["16.11, 11:42", "since 16 ноября 2026 г. в 11:42"] and ls["de"] == ["16.11., 11:42"],
          f"issue #158: момент пишется так, как его пишет язык страницы, — «16.11, 11:42» по-русски, «16.11., 11:42» по-немецки "
          f"(получено {ls['ru']!r}, {ls['de']!r})")
    check(ls["lastYear"] == ["05.03.2025, 09:07"],
          f"issue #158: год — только когда остановка не в этом году (получено {ls['lastYear']!r})")
    check(ls["never"] == ["never", None, "not started yet", "not started yet", "not started yet"]
          and ls["unknown"] == ["unknown", None, "time not known", "time not known", "When it was last stopped is not known"],
          "issue #158: «ещё не запускалась» и «не известно» — каждое своими словами, без даты")
    check(all(ls[key] == ls["unknown"] for key in ("none", "noAt", "zeroAt", "otherWord")),
          "issue #158, negative: нет слова контроллера, известная остановка без момента или с нулём, слово, которого контроллер не говорит, — "
          "«не известно», а не выдуманная дата (ни 1970-го, ни «сейчас»)")
    check(ls["noLang"] == "11/16, 11:42 AM", "язык страницы, которого никто не назвал, — английский, как у всех слов страницы")
    check(ls["rows"] == [["c22007", "11/16, 11:42 AM", "Stopped since November 16, 2026 at 11:42 AM", "known", str(at)],
                         ["c22008", "not started yet", "not started yet", "never", None],
                         ["c22009", "time not known", "When it was last stopped is not known", "unknown", None],
                         ["c22010", "time not known", "When it was last stopped is not known", "unknown", None]],
          f"issue #158: строка остановленной сборки говорит, когда её последний раз останавливали, — коротко после размера, целиком в подсказке; "
          f"negative: строка без слова контроллера — «не известно» (получено {ls['rows']!r})")
    check('<span class="ui-legend-figure">≈2.0 GiB</span><span class="ui-legend-when" title="Stopped since November 16, 2026 at 11:42 AM" '
          f'data-t="machine-map-stopped" data-t-id="c22007" data-t-state="known" data-at="{at}">11/16, 11:42 AM</span>' in ls["html"]
          and ls["html"].count('data-t="machine-map-stopped"') == 4 and "1970" not in ls["html"],
          "issue #158: момент стоит после размера, тихо, со своей подсказкой; у каждой остановленной сборки — по одному; negative: 1970-го нет")
    check(ls["mapOf"] == "since November 16, 2026 at 11:42 AM", "issue #158: путь выбранной сборки говорит то же, тем же правилом карты")
    check(got["configOnly"] == [["c22007", "cfg:c22007", "machine-map-config"]]
          and got["configCaps"] == [["picked-configs", "Stopped assemblies · 1"]],
          "в списке только остановленные конфигурации выбранной модели (issue #5, issue #22): её сломанная (c22009) и ячейка без модели (c22014) — не строки здесь; "
          "negative: остановленная ячейка другой модели (c22030) в группу не попадает")
    e = got["escape"]
    check(e["esc"] == [True, "", 0] and e["escStanding"] == [True, "", 1],
          "Escape закрывает раскрытую строку — ячейка отпущена, как повторным нажатием; у стоящей уходит пунктир — доска перерисована")
    check(e["other"] == [False, "c22020"] and e["inField"] == [False, "c22020"] and e["inDialog"] == [False, "c22020"]
          and e["dragging"] == [False, "c22020"] and e["layer"] == [False, "c22020"],
          "negative: другая клавиша, Escape в поле, в окне диалога, во время перетаскивания и над открытым слоем (подтверждение, меню) — строку не трогает")
    check(e["launchKey"] == [False, "new"] and e["notDrawn"] == [False, "c22099"], "negative: сборку Escape не отпускает; ячейку, чьей строки на странице нет, — тоже")
    rl = got["relist"]
    check(rl["appended"] == ["cell:c22020", "cell:c22008", "group:picked-configs", "cell:c22007"] and rl["removed"] == ["cell:c22099"]
          and rl["inserted"] == [["beforeend", '<div class="ui-legend-item" data-legend-key="other:Xorg"><div class="u']],
          "патч списка: элементы те же — переставлены в новом порядке, лишний убран, новый дорисован")
    check(rl["heads"][0].startswith('<button type="button" class="ui-legend-row ui-lane-c"') and rl["heads"][1].startswith('<div class="ui-legend-cap"><span>Stopped assemblies · 1</span>')
          and rl["looks"][3] == "ui-legend-more ui-lane-c ui-lane-c--estimate" and rl["open"][3] is True and rl["bound"],
          "у каждого оставленного переписана только сводка (вид и имя едут с группой), раскрытая часть — та же, с привязанными кнопками, с новым видом")
    check(rl["whole"] == "<whole>" and rl["page"] == {"box": 1, "map": 0, "legend": True},
          "список без строк пишется целиком — кнопок в нём нет; на странице полосы переписаны целиком, список — по-своему, сама карта — нет")


def section_groups(got):
    """Issue #455: the machine's on-demand groups in the list beside the lanes (on-demand-list.js draws them, MachineRack lays them)."""
    print("issue #455 — группы по запросу в списке у полос:")
    g = got["groups"]
    check(g["plain"] == ["group:running", "cell:c22020", "cell:c22001", "cell:c22003", "other:other processes", "other:Xorg", "group:coming", "cell:c22010",
                         "group:picked-configs", "cfg:c22007"]
          and g["keys"] == ["od:g1:5:10", "od:g1:c22020:run", "od:g1:c22007:stand", "od:g1:c99:gone", "od-end:g1:kept", "od-add:0",
                            "group:outside", "cell:c22001", "cell:c22003", "cell:c22010", "reserved:c22014",
                            "group:other-processes", "other:other processes", "other:Xorg"],
          "панель показывает группу и создание новой группы выше отдельных сборок. Резерв и сторонние процессы идут отдельно. "
          "У отдельной карты памяти без панели остаются группы по состоянию и выбранной модели")
    check(g["members"] == [["od:g1:c22020:run", "machine-map-legend", "c22020", "12.8 GiB", True, "card", False, False],
                           ["od:g1:c22007:stand", "on-demand-list-row", "c22007", "", True, "stand", False, False],
                           ["od:g1:c99:gone", "on-demand-list-row", "c99", "", False, None, True, True]],
          "работающая сборка группы сохраняет строку с цифрой и меткой machine-map-legend. Стоящая выбирается строкой без цифры. "
          "Состояние живёт в строке имени. У пропавшей из флота сборки вторая строка с кнопкой выхода, её строка имени ничего не выбирает")
    check(g["cards"] == ["GPU 0 · RTX 3090", "GPU 1 · RTX 5090", "GPU 7"] and g["head"],
          "группа подписана своей картой так, как её зовёт полоса: номер и модель без «NVIDIA GeForce»; negative: карта, которой машина не "
          "называет, — только номером, без выдуманного имени")
    check(g["captions"] == [[[None, ""], [4, ""], [None, ""]],
                            [[None, ""], [None, ""], [None, ""]],
                            [[None, ""], [None, ""], [None, ""]]] and g["lanesRekeyed"],
          "смена цвета дорожки меняет ключ живой отрисовки при тех же блоках. Значка группы в дорожке нет")
    shared = g["shared"]
    caption = "RTX 3090 · 24.0 GiB · 52 °C"
    check(shared["caption"] == [caption, "RTX 3090"] and shared["detail"]
          and shared["live"] == [caption] * 2 and shared["empty"] == caption,
          "GPU 0 всегда называет карту. Число сборок и имя первого резидента сохранены в подробностях")
    check(shared["bars"] == 1 and shared["blocks"] == [["c22001", 1024], ["c22003", 1024]],
          "одна полоса GPU 0 сохраняет измеренный блок каждой сборки")
    check(shared["rows"] == [["c22003", "card", "on the card", False], ["c22001", "card", "on the card", False],
                             ["c22007", "noroom", "no room", False]],
          "у двух сборок на карте свои строки, третья показывает нехватку места в строке имени")
    check(g["idle"] == [["od:g1:5:10", "od:g1:c22007:stand", "od-end:g1:kept", "od-add:0", "group:outside"], []],
          "даже без занятых полос группа открывает панель. Отдельная карта без групп остаётся пустой")
    check(g["reading"] == ["od-note:reading", "group:membership-unknown"] and g["none"],
          "пока идёт чтение групп, состав неизвестен. Отдельная карта без панели сохраняет прежний список")
    pt = g["patch"]
    check(len(pt["relisted"]["inserted"]) == 2 and pt["relisted"]["inserted"][0].startswith("od:g1:5:10:")
          and pt["relisted"]["inserted"][1] == "od:g1:c22007:stand" and "od-end:g1:kept" in pt["relisted"]["appended"] and pt["again"] == [],
          "живой патч: в группу вошла стоящая сборка, полосы те же — список всё равно переписан, обновлён счётчик группы, новая строка дорисована, остальные "
          "переставлены; negative: то же чтение второй раз ничего не трогает")
    sm = g["sum"]
    check(sm["same"] == ['<button type="button" '] and sm["changed"] == ["<div>new head</div>", '<button type="button" '] and sm["kept"],
          "элемент своей разметки (голова группы) живой патч не переписывает, пока его сумма та же: открытая панель и меню «⋯» живут, пока "
          "строки вокруг двигаются; сменилась разметка — переписан, и сумма новая; negative: строка данных переписывается каждый раз")
    cr = g["carry"]
    check(cr["admin"] == [["c22020", True, False], ["c22007", True, False], ["c22001", True, False], ["c22003", True, False], ["c22010", True, False]]
          and cr["carrying"] == [["c22020", True, False], ["c22007", True, False], ["c22001", True, True], ["c22003", True, False], ["c22010", True, False]]
          and cr["viewer"] == [[row[0], False, False] for row in cr["admin"]] and sorted(cr["plain"]) == sorted([row[0], False, False] for row in cr["admin"])
          and cr["drawn"] == [True, True, True] and cr["turned"] == [["is-carried", True]],
          "issue #456: строки сборок машины несут ручку ⠿ перетаскивания в группу и из неё — у администратора, когда группы прочитаны, — "
          "и та, что несётся, стоит бледной; ручка рисуется первой в строке, живой патч переключает бледность на месте; negative: у зрителя и "
          "на странице без групп ручки нет, а не несомая строка бледной не становится")


def section_stop_memory(got, ui_css):
    """Issue #124: while a cell stops, its memory stays its own, freeing, until its machine's readings free it (cell-stop.js CellStop)."""
    print("issue #124 — остановка: память сборки — её блок, пока машина её не освободила:")
    sm = got["stopMemory"]
    lanes, rows = sm["lanes"], sm["rows"]
    gpu1 = lambda key, side: lanes[key][side][1]  # noqa: E731
    check(gpu1("t2", "raw") == [["other", 31948, False, None, "31.2 GiB"]] and lanes["t2"]["raw"][2] == [["c9427d2e2", 10.5, False, 1, "41.9 GiB"]]
          and rows["t2"]["raw"] == ["10.5 GiB", "RAM", "running", 1] and sm["place"]["t2"]["raw"] == "RAM",
          "картина дефекта (сырая топология, ~2 с): на GPU 1 «другие процессы 31.2 GiB», в RAM блок подписан 41.9 и нарисован шириной 10.5, "
          "в списке «10.5 GiB · RAM», узел 4 «RAM» — ровно как на живой странице")
    check(gpu1("t2", "page") == [["other", 312, False, None, "0.3 GiB"], ["c9427d2e2", 31636, True, 1, "30.9 GiB"]]
          and gpu1("t45", "page") == gpu1("t2", "page") and gpu1("t0", "page")[1] == ["c9427d2e2", 31636, True, 1, "30.9 GiB"],
          f"issue #124: пока сборка останавливается, её 30,9 ГБ на GPU 1 — её блок, своим цветом, с пометкой «освобождается», и после того, как "
          f"скаут её сбросил (~4,5 с, «stopped»); «другие процессы» — только остаток 0,3 ГБ (получено {lanes['t2']['page']}, {lanes['t45']['page']})")
    check(lanes["t0"]["page"][2] == [["other", 10.2, False, None, "10.2 GiB"], ["c9427d2e2", 41.9, True, 1, "41.9 GiB"]]
          and lanes["t2"]["page"][2] == [["other", 10.5, False, None, "10.5 GiB"]] and lanes["tX"]["page"][2] == [["other", 10.5, False, None, "10.5 GiB"]],
          "RAM: пока машина держит её 41,9 ГБ — её блок «освобождается» той же ширины, что подпись; машина отпустила RAM (~2 с, занято 10,5 при "
          "10,2 системы) — блока нет, хотя RSS ещё 41,9; negative: не 41,9 подписью при ширине 10,5 и не система, выданная за сборку")
    check(lanes["t85"]["page"][1] == [] and lanes["t85"]["raw"][1] == [],
          "карта отпустила память (~8,5 с) — на GPU 1 ничего; negative: ни блока сборки из старых цифр, ни «других процессов»")
    check(rows["t0"]["page"] == ["72.8 GiB", "GPU 1 + RAM", "stopping…", 1] and rows["t2"]["page"] == ["30.9 GiB", "GPU 1 + RAM", "stopping…", 1]
          and rows["t45"]["page"] == rows["t2"]["page"] and rows["t85"]["page"] == ["", "GPU 1 + RAM", "stopping…", 1]
          and all(sm["groups"][k]["page"] == "running" for k in ("t0", "t2", "t45", "t85", "tX")),
          f"строка у стойки: среди запущенных, своим цветом, что ещё держит (72,8 → 30,9 → ничего — без выдуманной цифры), где лежала "
          f"(«GPU 1 + RAM» до конца остановки) и «останавливается…»; negative: не «оценка» и не под «Starting» (получено {rows})")
    check(all(sm["place"][k]["page"] == "GPU 1 + RAM" for k in ("t0", "t2", "t45", "t85")) and sm["place"]["t45"]["raw"] == "won't fit now",
          "issue #124: узел «4 · Место» остаётся тем, что был, — «GPU 1 + RAM» — всю остановку; negative: сырая топология на ~4,5 с говорит "
          "«won't fit now» — сборке не хватает места, которое держит её же память")
    check(all(sm["verdict"][k]["page"] == ["stopping", "busy", "stopping…"] for k in ("t0", "t2", "t45", "t85"))
          and sm["verdict"]["t45"]["raw"] == ["none", "busy", "won't fit now"] and sm["verdict"]["t85"]["raw"] == ["card", "good", "fits on GPU 1"],
          "вердикт строки — «останавливается…» жёлтым, data-t-state=stopping; negative: не «не влезет» на ~4,5 с; после остановки (без пометки "
          "доски) — «влезет на GPU 1»")
    stopping_band = ["busy", "Stopping Shockem/Qwen3.8 · IQ3_XXS · running 0 of 1",
                     'Stopping <span class="machine-band-name">Shockem/Qwen3.8 · IQ3_XXS</span> · running 0 of 1',
                     "Stopping Shockem/Qwen3.8 · IQ3_XXS · running 0 of 1"]
    check(all(sm["band"][k]["page"] == stopping_band for k in ("t0", "t2", "t45", "t85")) and sm["band"]["t45"]["raw"][:2] == ["idle", "No assembly is running"],
          "шапка: «Stopping <имя> · running 0 of 1», занятой, имя — в своём элементе; negative: не «No assembly is running», пока карта держит память")
    check(sm["size"]["t2"]["page"] == "30.9 GiB on the cards" and sm["size"]["t85"]["page"] == "memory freed" and sm["freedWords"][0] == "memory freed"
          and sm["freedWords"][1]["freed"] is True and sm["size"]["t2"]["raw"] == "41.9 GiB in RAM",
          "размер в строке: что держит по замеру карты; машина освободила всё, а процесс ещё не сброшен — «memory freed»; negative: не «41.9 GiB in RAM» "
          "по устаревшему RSS и не «memory not measured», когда замер был")
    left = sm["left"]
    check(left["t0"] == [{"1": {"mib": 31636, "live": True}}, 41.9, False] and left["t2"] == [{"1": {"mib": 31636, "live": False}}, 0, False]
          and left["t45"] == [{"1": {"mib": 31636, "live": False}}, 0, False] and left["t85"] == [{"1": {"mib": 0, "live": False}}, 0, True],
          f"правило CellStop: карта измеряет ячейку — её цифра; цифра ушла — сколько карта держит сверх других ячеек и сверх ничьего до остановки, "
          f"не больше, чем держала; RAM — пока машина её держит, 0 с уходом процесса; свободна — только когда карта сказала (получено {left})")
    check(sm["row"] == {"phase": "stopping", "gpuMem": {"1": 31636}, "ramBytes": 0,
                        "stopping": {"places": [{"cardIndex": "1", "ram": False}, {"ram": True}], "measured": True, "freed": False}},
          f"строка машины, как её читает страница (CellStop.over): фаза страницы «stopping», что ещё держит, где лежала; её кусок RAM машина "
          f"отпустила — сказанный 0, не «не замерено» (issue #138) (получено {sm['row']})")
    check(sm["same"] is True, "negative: остановки нет (или она другой машины) — страница читает сам замер, тот же объект, ничего не дорисовано")
    check(sm["blind"] == [False, [], True, True, {"places": [], "measured": False, "freed": False}, "memory not measured"],
          "никто не замерил, что держала: ни куска, ни места; «memory not measured», не «memory freed»; остановку решает уход процесса")
    check(sm["unread"] == [{"1": {"mib": None, "live": False}}, False, True],
          "карта не говорит, сколько занято: «не известно» (null), не 0; свободной её считает только уход процесса")
    check(sm["base"] == [0, 0, 300],
          "312 МиБ рабочего стола, ничьи до остановки, — не сборка; сверху 200 МиБ — шум карты (меньше 256), не её; 300 — её")
    check(sm["live"] == [{"1": {"mib": 100, "live": True}}, {"1": 31900}, {"1": {"mib": 31684, "live": False}}],
          "карта измеряет ячейку — её цифра, даже маленькая (100 МиБ не округлены в 0); запуск вырос после просьбы — держала больше")
    check(sm["llama"] == [[{"cardIndex": "0", "ram": False}], {}, None, ["other"]],
          "llama.cpp на карте отображает файл модели — её RSS не кусок RAM и в остановке, даже когда карта её отпустила; negative: блока RSS в RAM нет")
    check(sm["two"] == {"rows": [["c22030", {"0": 8192}], ["c22050", {"0": 2048}]], "named": [["c22030", {"0": 4096}], ["c22050", {}]]},
          f"две остановки на одной карте: ничьё сверх бывшего до них отдано один раз, в порядке создания (8 + 2 = 10 ГиБ прироста), не дважды; "
          f"процесс, который скаут назвал (python3 6 ГиБ), — его кусок, сборкам — остаток (получено {sm['two']})")
    check(sm["colours"] == {"page": [["c9427d2e2", 1, True], ["c22050", 2, False]], "raw": [["c22050", 1, False]]},
          "цвета: останавливаемая держит свой, созданная после — свой; negative: без пометки доски Hermes перекрасился бы в цвет ушедшей")
    check(sm["ramGone"] == [0, 41.9],
          "RAM уходит с процессом: процесса нет — RAM не её, что бы ни говорило занятое машины; процесс есть — сколько машина ещё держит")
    check(sm["doingSpeed"] == "stopping…",
          "останавливаемая, чей старый замер ещё говорит «отвечает на запрос», — «stopping…»; negative: не «41» t/s")
    check(sm["blockTitle"] == "Shockem/Qwen3.8 · IQ3_XXS · 30.9 GiB · stopping… — click to choose",
          "подсказка блока: имя, сколько ещё держит здесь, «stopping…»")
    check(' is-freeing"' in sm["blockHtml"][0] and "is-freeing" not in sm["blockHtml"][1],
          "блок освобождаемой памяти — класс is-freeing; negative: у блока работающей — нет")
    check(sm["fill"] == [False, True], "живой патч: стоп попросили — пометка «освобождается» на том же блоке, на месте")
    freeing = ui_css.get(".ui-lane-blk.is-freeing", {})
    check("dashed" in freeing.get("outline", "") and "opacity" in freeing and "background" not in freeing,
          "is-freeing — пунктир и бледность поверх её собственного цвета; negative: цвет серии не перекрыт")
    check(sm["bands"] == [["busy", "Stopping 2 · running 0 of 2", "Stopping 2 · running 0 of 2", "Stopping 2 · running 0 of 2 — Stopping: gemma, Hermes"],
                          ["busy", "Starting Hermes · running 0 of 2", 'Starting <span class="machine-band-name">Hermes</span> · running 0 of 2',
                           "Starting Hermes · running 0 of 2"]],
          "две остановки — «Stopping 2», в подсказке — какие; запуск рядом с остановкой — шапка называет запуск")
    section_stop_memory_rest(sm["rest142"])
    section_stop_memory_rest145(sm["rest145"])


def section_stop_memory_rest(r):
    """Issue #142: until «stopped», a stopping cell's memory on its card is its block, freeing — never «other processes», also while the card's
    reading and its process's disagree, and while its process is one nvidia-smi cannot name."""
    print("issue #142 — остановка: пока карта держит память сборки, это её блок, а не «другие процессы»:")
    mine = ["c9427d2e2", 31636, True, 1, "30.9 GiB"]
    check(r["partial"]["raw"] == [["other", 25600, False, None, "25.0 GiB"], ["c9427d2e2", 6451, False, 1, "6.3 GiB"]]
          and r["partial"]["page"] == [["other", 415, False, None, "0.4 GiB"], mine]
          and r["partial"]["row"] == ["72.8 GiB", "GPU 1 + RAM", "stopping…", 1],
          f"issue #142: процесс Basalt через ~3 с говорит 6,3 ГБ, а карта ещё держит 31,3 — картина дефекта «другие процессы · 25.0 GiB» рядом с "
          f"«… · 6.3 GiB»; страница: блок сборки 30,9 ГБ «освобождается» (сколько держала), «другие процессы» — остаток 0,4; в списке 72,8 ГБ "
          f"(получено {r['partial']})")
    check(r["nameless"]["raw"] == [["other", 25600, False, None, "25.0 GiB"], ["other", 6348, False, None, "6.2 GiB"]]
          and r["nameless"]["page"] == [["other", 312, False, None, "0.3 GiB"], mine]
          and r["nameless"]["outside"] == [[{"name": "", "engine": "", "mib": 300}], []],
          f"процесс ушёл между двумя чтениями — nvidia-smi не называет его (25 ГБ без имени): это её память — блок 30,9, «другие процессы» 0,3; "
          f"безымянный процесс снят с той карты, где его взял кусок; negative: на GPU 0, где остановки нет, — оставлен (получено {r['nameless']})")
    check(r["python"] == [["other", 25600, False, None, "25.0 GiB"], ["other", 264, False, None, "0.3 GiB"], ["c9427d2e2", 6084, True, 1, "5.9 GiB"]],
          f"negative: процесс, который назвал себя (python3 25 ГБ), — его кусок; сборке — только то, на чём нет имени (получено {r['python']})")
    check(r["full"] == [["other", 971, False, None, "0.9 GiB"], mine],
          f"negative: добор не больше, чем она держала (30,9): остаток карты 0,9 — «другие процессы», не её (получено {r['full']})")
    check(r["before"] == [["other", 2312, False, None, "2.3 GiB"], ["c9427d2e2", 25000, True, 1, "24.4 GiB"]],
          f"negative: безымянный процесс, что стоял на карте до остановки (2 ГиБ контейнера и 264 МиБ стола), — не её и после; карта уже "
          f"отпустила 4 ГиБ — блок 24,4, а не вся карта (получено {r['before']})")
    infer = r["infer"]
    own = ["c7d71845e", 31846, True, 1, "31.1 GiB"]
    check(infer["t2"]["raw"] == [["other", 9421, False, None, "9.2 GiB"], ["c7d71845e", 22729, False, 1, "22.2 GiB"]]
          and all(infer[k]["page"] == [["other", 304, False, None, "0.3 GiB"], own] for k in ("t0", "t2", "t7"))
          and infer["t7"]["raw"] == [["other", 32150, False, None, "31.4 GiB"]]
          and infer["t9"]["page"] == [["other", 304, False, None, "0.3 GiB"]] == infer["t9"]["raw"],
          f"InferSSD: ~2 с — дефект «другие процессы 9.2» рядом с 22,2; страница всю остановку — её блок 31,1 «освобождается» и 0,3 стола, "
          f"сколько бы ни говорил её процесс; карта отпустила (~9 с) — ничего, кроме стола (получено {infer})")
    check(r["twoLive"] == [["c22030", {"0": 8192}], ["c22050", {"0": 2048}]],
          f"две остановки на одной карте, процесс первой ещё говорит 4 из 8 ГиБ: безымянное отдано один раз — первой добор до 8, второй "
          f"остаток 2 (всего 10 ГиБ прироста), не дважды (получено {r['twoLive']})")
    check(r["untouched"] is True, "negative: остановки нет — чтение страницы — само чтение, тот же объект, ничего не дорисовано")


def section_stop_memory_rest145(r):
    """Issue #145: a stopping cell whose row names no process — its own, still named on the card, is its block too, never the program's
    name; a process truly another's keeps that name."""
    print("issue #145 — остановка: процесс сборки, ещё названный картой, когда строка уже не называет его, — её блок, не имя программы:")
    name = "LiquidAI/LFM2.5-Audio-1.5B-GGUF · Q8_0"
    mine = ["c22012", name, "2.3 GiB", True]
    t = r["timeline"]
    check(all(t[k]["page"] == [mine] for k in ("s035", "s356", "s442"))
          and t["s035"]["raw"] == [["c22012", name, "2.3 GiB", False]]
          and t["s356"]["raw"] == [["other", "llama-server", "2.3 GiB", False]]
          and t["s442"]["raw"] == [["other", _en("machineMapOther"), "2.3 GiB", False]],
          f"хронология задачи (c22012, GPU 0, 2,3 ГБ): 0,35 / 3,56 / 4,42 с — страница всюду рисует блок сборки «{name} · 2.3 GiB» "
          f"«освобождается»; картина дефекта на 3,56 с — «llama-server · 2.3 GiB» первым на полосе, без «освобождается»; на 4,42 с процесс "
          f"ушёл из списка карты, память ещё на ней — безымянный остаток (получено {t})")
    check(all(t[k]["row"] == {"phase": "stopping", "gpuMem": {"0": 2355},
                              "stopping": {"places": [{"cardIndex": "0", "ram": False}], "measured": True, "freed": False}}
              for k in ("s035", "s356", "s442"))
          and t["s035"]["outside"] is None and t["s356"]["outside"] == [] and t["s442"]["outside"] == [],
          f"строка страницы на тех же шагах: «stopping», её 2355 МиБ на GPU 0, не освобождена; названный процесс снят с outside карты, где "
          f"его взял кусок (получено {[t[k]['row'] for k in ('s035', 's356', 's442')]})")
    check(t["s1041"]["page"] == [] and t["s1041"]["row"] == {"phase": "stopping", "gpuMem": {},
          "stopping": {"places": [{"cardIndex": "0", "ram": False}], "measured": True, "freed": True}}
          and t["s1147"]["page"] == [] and t["s1147"]["row"] == {"phase": "stopped"},
          f"10,41 с — карта отпустила: блока нет, «freed»; 11,47 с — строка ушла в «stopped», холд доски отпустил по своему правилу "
          f"(ушла фаза И память свободна), страница читает сам замер — «Остановлена» (получено {t['s1041']}, {t['s1147']})")
    check(r["keepPid"] == {"page": [["other", "llama-server", "2.3 GiB", False]],
                           "outside": [{"name": "llama-server", "engine": "", "mib": 2355}]},
          f"negative: строка ещё называет свой процесс — контроллер кладёт в outside только чужие pid, и названный процесс держит свой "
          f"кусок под именем программы (получено {r['keepPid']})")
    check(r["engine"] == {"page": [["other", "Ollama", "1.0 GiB", False], mine],
                          "outside": [{"name": "Ollama", "engine": "ollama", "mib": 1024}]},
          f"negative: процесс движка (Ollama) — движка, не сборки, даже когда строка не называет процесса; сборке — её названный процесс "
          f"(получено {r['engine']})")
    check(r["namedThen"] == {"page": [["other", "llama-server", "4.6 GiB", False]],
                             "outside": [{"name": "llama-server", "engine": "", "mib": 4710}]},
          f"negative: имя стояло в outside карты до остановки — чужое тогда, чужое и теперь; сборка не берёт из него ничего "
          f"(получено {r['namedThen']})")
    check(r["twoUnbound"] == {"rows": [["c22030", {"0": 8192}], ["c22050", {"0": 8192}]], "outside": []},
          f"две остановки без названных процессов, их процессы — один названный владелец: отдан один раз, в порядке создания, по 8 ГиБ "
          f"каждой, не дважды (получено {r['twoUnbound']})")
    check(r["moreThanHeld"] == {"page": [["other", "llama-server", "4.0 GiB", False], mine],
                                "outside": [{"name": "llama-server", "engine": "", "mib": 4096}]},
          f"negative: названный процесс держит больше, чем держала сборка, — ей ровно сколько держала (2,3), остаток 4,0 — процессу "
          f"(получено {r['moreThanHeld']})")
    check(r["untouched"] is True, "negative: остановки нет — чтение страницы — само чтение, тот же объект; названный процесс — сам по себе")


def section_infer_estimate(e):
    """Issue #144: a stopped InferSSD's place says its RAM by its launcher's rule — the free RAM less 0.5 GiB — and «won't fit now» when that
    leaves its launcher no more than 0.5 GiB; a machine that does not say its RAM leaves the share not known, never 0."""
    print("issue #144 — оценка места InferSSD говорит и о RAM: свободная RAM машины без 0,5 ГБ:")
    rule = "its RAM: the machine's free RAM at its start, less 0.5 GiB"
    size = f"≈31.0 GiB, what its runner takes · {rule}"
    unknown = "Process RAM usage is measured after launch"
    ghost = "mrfakename/DeepSeek-V4.1-Flash-1017-GGUF · Q8_0 also keeps weights in RAM. Process usage is measured after launch"
    f = e["free"]
    check(f["place"] == {"verdict": "card", "cards": [["1", 31]], "ramGb": 50.9, "needGb": 81.9, "rule": 0.5, "short": None, "unknown": False}
          and f["estimate"] == f"≈31.0 GiB on GPU 1 + ≈50.9 GiB in RAM · {rule}" and f["size"] == size and f["verdict"] == "fits on GPU 1",
          f"issue #144: 51,4 ГБ свободно — место: 31,0 на GPU 1 и 50,9 в RAM (её запускатель оставляет системе 0,5), оценка и строка размера "
          f"говорят правило; negative: не «≈31.0 GiB» одной картой (получено {f})")
    check(f["ramLane"] == [[["estimate", 50.9, "≈50.9"]], "51.4 free", ""] and f.get("ramTitle") == "51.4 GiB free now",
          f"defect-history (до 2.1.21, стенд): полоса RAM под пунктиром выбранной стоящей сборки читалась «≈0.5 left» — оценочную занятость "
          f"стоящей сборки принимали за занятое место, и на пустую машину нечего было положить (issue #163); теперь пунктир её доли ≈50,9 "
          f"на полосе, а свобода — число машины; остаток после запуска говорит план, которому он и нужен (issue #153: «останется», а не «своб.»); "
          f"negative: не пусто (получено {f['ramLane']}, {f.get('ramTitle')})")
    s, edge, over = e["short"], e["edge"], e["over"]
    check(s["place"] == {"verdict": "none", "cards": [], "ramGb": 0, "needGb": 31, "rule": None, "short": [0.9, 1], "unknown": False}
          and s["estimate"] == "RAM: 0.9 GiB free, its launcher needs more than 1.0 GiB" and s["verdict"] == "won't fit now"
          and s["ramLane"] == [[], "0.9 free", ""] and s.get("ramTitle") == "0.9 GiB free now",
          f"RAM мало (0,9 свободно): «сейчас не влезет», и оценка говорит почему — не цифрой карты; на полосе RAM пунктира нет (получено {s})")
    check(edge["place"]["verdict"] == "none" and edge["place"]["short"] == [1, 1] and edge["verdict"] == "won't fit now"
          and over["place"]["verdict"] == "card" and over["place"]["ramGb"] == 0.6 and over["ramLane"][0] == [["estimate", 0.6, "≈0.6"]],
          f"boundary: ровно 1,0 свободно — её запускатель откажет (бюджет 0,5 не больше 0,5); 1,1 — запустится с 0,6 в RAM "
          f"(получено {edge['place']}, {over['place']})")
    b = e["blind"]
    check(b["place"] == {"verdict": "card", "cards": [["1", 31]], "ramGb": 0, "needGb": 31, "rule": None, "short": None, "unknown": True}
          and b["estimate"] == f"≈31.0 GiB on GPU 1 · {unknown}" and b["ramLane"] == [[], "", ghost],
          f"машина не говорит, сколько RAM занято: карта сказана, расход процесса в ОЗУ измеряется после запуска, полоса говорит то же; negative: не 0 и не "
          f"«влезет» молча (получено {b})")
    p, res = e["plain"], e["resident"]
    check(p["place"] == {"verdict": "card", "cards": [["1", 31]], "ramGb": 0, "needGb": 31, "rule": None, "short": None, "unknown": False}
          and p["estimate"] == "≈31.0 GiB on GPU 1" and p["size"] == "≈31.0 GiB, what its runner takes" and p["ramLane"] == [[], "51.4 free", ""],
          "negative: раннер одной карты без правила RAM (PersonaPlex) — только карта, ни слов о RAM, ни пунктира")
    check(res["estimate"] == f"≈31.0 GiB on GPU 1 · {unknown}" and res["size"] == "≈31.0 GiB, what its runner takes · plus its share of RAM: not known before it runs"
          and res["ramLane"] == [[], "51.4 free", ghost],
          "negative: раннер держит веса в RAM без правила (Basalt) — замер процесса после запуска; правило есть только у InferSSD")


def section_infer_ram(r):
    """Issue #138: a running InferSSD's RAM is its block, by the figure its window says; an RSS nobody said is said, never 0 or the system's.
    Issue #175: the same holds for a cell whose runner keeps no weights in RAM — the RSS is its piece of the lane, hatched as not weights."""
    print("issue #138 — RAM работающей InferSSD — её блок на полосе RAM, в списке — полный объём; issue #175 — та же память сборки на карте — штриховкой:")
    name = "mrfakename/DeepSeek-V4.1-Flash-1017-GGUF · Q8_0"
    k, m, u, z = r["kept"], r["mapped"], r["unsaid"], r["zero"]
    check(k["ram"] == [["other", 7.8, "7.8 GiB", "other"], ["c7d71845e", 50.6, "50.6 GiB", None]] and k["title"] == "the system and other processes · 7.8 GiB" and k["foot"] == "",
          f"issue #138: раннер держит веса в RAM (реестр: keepsRam) — RSS 50,6 ГБ, что пишет «Обзор», — её блок, своим цветом без штриховки; "
          f"«система» — остаток 7,8 из 58,4 (получено {k['ram']})")
    check(k["row"] == ["81.7 GiB", "GPU 1 + RAM", "running"] and k["words"] == "31.1 GiB on the cards + 50.6 GiB in RAM",
          f"в списке «Запущенные» — полный объём 81,7 ГБ, «GPU 1 + RAM»; строка размера — и карта, и RAM (получено {k['row']}, {k['words']!r})")
    check(m["ram"] == [["other", 7.8, "7.8 GiB", "other"], ["c7d71845e", 50.6, "50.6 GiB", "service"]]
          and m["title"] == "the system and other processes · 7.8 GiB" and m["foot"] == ""
          and m["row"] == ["81.7 GiB", "GPU 1 + RAM", "running"] and m["words"] == "31.1 GiB on the cards + 50.6 GiB in RAM",
          f"issue #175 (владелец: «модель какими то служебными что ли держит и в RAM, хотя все веса на видеокарте… можно часть заштрихованной "
          f"памяти на RAM помечать»): та же сборка, у которой раннер весов в RAM не держит, — её RSS 50,6 ГБ тот же кусок полосы, но штриховкой; "
          f"цифра строки та же 81,7 (дефектом было: весь RAM «система», в списке 31,1) (получено {m['ram']}, {m['words']!r})")
    check(u["ram"] == [["other", 58.4, "58.4 GiB", "other"]] and u["title"] == f"the system and other processes · 58.4 GiB · RAM not measured: {name}"
          and u["foot"] == f"RAM not measured: {name}" and u["row"] == ["31.1 GiB", "GPU 1", "RAM not measured"]
          and u["words"] == "31.1 GiB on the cards · RAM not measured",
          f"RSS никто не сказал: блока нет, но полоса, подсказка блока системы, строка списка и строка размера говорят «RAM не замерена»; "
          f"negative: не 0 и не молча в «систему» (получено {u})")
    check(z["ram"] == [["other", 58.4, "58.4 GiB", "other"]] and z["foot"] == "" and z["row"] == ["31.1 GiB", "GPU 1", "running"] and z["words"] == "31.1 GiB on the cards",
          "negative: RSS сказан нулём — в RAM у неё ничего, и это не «не замерено»")
    check(r["rule"] == [{"own": True, "gb": 3}, {"own": False, "gb": None}, {"own": True, "gb": 50.6}, {"own": True, "gb": None},
                        {"own": True, "gb": None}, {"own": True, "gb": 0}, {"own": False, "gb": None}, {"own": False, "gb": None}],
          f"правило CellRam одно на всех: без карты — её RSS; на карте — только у раннера, что держит веса в RAM; RSS не сказан — кусок есть, "
          f"размер не известен; у остановки — по её записи: RAM, что держала, 0 после освобождения, и карта, отпустившая память, не делает RSS "
          f"её куском (получено {r['rule']})")
    check(r["lane"] == [{"piece": True, "gb": 3, "service": False}, {"piece": True, "gb": 9, "service": True},
                        {"piece": True, "gb": 50.6, "service": False}, {"piece": True, "gb": None, "service": False},
                        {"piece": True, "gb": None, "service": False}, {"piece": True, "gb": 0, "service": False},
                        {"piece": False, "gb": None, "service": False},
                        {"piece": True, "gb": 50.6, "service": True}],
          f"полоса RAM рисует по CellRam.lane, и он говорит правду про каждый случай: свой кусок — solid; RAM сборки на карте без keepsRam — тот же "
          f"её RSS, но служебный (штриховка, #175); RSS не сказан — кусок есть, размера нет; остановка, в чьей записи RAM не было, — не кусок вовсе "
          f"(получено {r['lane']})")


def main():
    node = find_node()
    if node is None:
        print("js machine-head: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_machine_head.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        # llama.cpp's registry row as the controller sends it: the fields it keeps each role in (`roleFields`), by which the bench reads a
        # build on values' words (#651 step 5).
        llama_row = next(row for row in json.loads((ROOT / "contract" / "controller.json").read_text(encoding="utf-8"))["runners"]
                         if row["id"] == "llama-server")
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC",
               "LLAMA_ROW": json.dumps(llama_row)}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT,
                              env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js machine-head: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:2000])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    choose = " — click to choose"

    print("полосы карт:")
    check(got["holders"] == [["c22001", 1], ["c22003", 2], ["c22010", 3], ["c22020", 4]],
          "держат память работающие и прогревающиеся ячейки, по своим именам, в порядке, в каком их создали, у каждой свой цвет; "
          "negative: остановленная (c22007) и ячейка без модели — не держат")
    mo = got["madeOrder"]
    check(mo["holders"] == [["c22050", 1], ["c3f9a02b1", 2], ["c22002", 3]] and mo["bench"] == ["c22050", "c3f9a02b1", "c22002"] and mo["band"] == 3,
          f"порядок карты — порядок создания: созданная позже не берёт раньший цвет ни по имени, ни по номеру; negative: строка с портом, "
          f"но без имени ячейки — не ячейка: ни цвета, ни строки, ни счёта (получено {mo})")
    c0 = got["card0"]
    check(c0["label"] == "GPU 0" and c0["side"] == "RTX 3090 · 24.0 GiB · 52 °C" and c0["free"] == "12.0 free" and c0["total"] == 24576,
          "карта: номер, имя без «NVIDIA GeForce», объём и температура рядом; справа — сколько свободно; числа скаута, хотя он пишет их строкой")
    check(c0["blocks"] == [
        {"value": 1024, "kind": "other", "name": "Xorg", "short": "Xorg", "figure": "1.0 GiB", "title": "Xorg · 1.0 GiB", "owner": ""},
        {"value": 1024, "kind": "other", "name": "other processes", "short": "other processes", "figure": "1.0 GiB", "title": "other processes · 1.0 GiB", "owner": ""},
        {"value": 2048, "series": 3, "name": "gemma-4-12B-it", "figure": "2.0 GiB", "short": "2.0", "on": False, "cellId": "c22010", "calls": 0, "stage": "",
         "title": "gemma-4-12B-it · 2.0 GiB" + choose, "owner": "c22010", "pick": True},
        {"value": 8192, "series": 4, "name": "Hermes-4-70B", "figure": "8.0 GiB", "short": "8.0", "on": True, "cellId": "c22020", "calls": 0, "stage": "",
         "title": "Hermes-4-70B · 8.0 GiB" + choose, "owner": "c22020", "pick": True}],
          "блоки: чужой процесс штриховкой по имени, остаток занятого — «другие процессы», ячейки — своим цветом по замеру gpuMem, "
          "названы, как их называет доска, — без порта; выбранная — on; negative: остановленная c22007 с её 9999 MiB не нарисована, чужие — не кнопки")
    check(got["stageOf"] == ["prefill", "decode", "prefill", "", "", ""],
          "issue #45: префил, пока читает промпт (promptTps), декод, пока пишет ответ (genTps); префил раньше декода; ни то ни другое — стадии нет, не выдуманная")
    check(got["stageBlocks"] == [["c22031", "prefill"], ["c22032", "decode"]],
          "issue #45: блок ячейки несёт её стадию — каемка капель читает её (data-stage)")
    check(got["card0Pick"] == 'data-machine-pick="c22020" data-t="machine-map-block" data-t-id="c22020"',
          "блок ячейки — кнопка выбора по её имени (cellId), с меткой для теста")
    check(c0["attrs"] == 'data-t="machine-map-lane" data-t-id="gpu-0"' and c0["foot"] == "", "метка полосы для теста; negative: подписи под полосой нет")
    c1 = got["card1"]
    check(c1["side"] == "RTX 5090 · 31.8 GiB · 48 °C" and c1["free"] == "23.8 free"
          and [b.get("series") for b in c1["blocks"] if "series" in b] == [4]
          and c1["blocks"][0] == {"value": 4104, "kind": "other", "name": "other processes", "short": "other processes", "figure": "4.0 GiB", "title": "other processes · 4.0 GiB", "owner": ""},
          "та же ячейка на второй карте — тем же цветом (4): одна ячейка — один цвет на всех полосах")
    check(got["seven"] == [1, 2, 3, 4, 5, 6, 1], "boundary: седьмая работающая ячейка — снова первый цвет: цветов шесть, они идут по кругу")
    pc = got["planColour"]
    check(pc["held"] == [["c22070", 1], ["c22072", 2], ["c22073", 3]] and pc["between"] == 2 and pc["own"] == 2 and pc["after"] == 4
          and pc["newOne"] == 4 and pc["cycled"] == 2 and pc["none"] == 1,
          "issue #185: цвет, которым сборка будет на полосе, когда пойдёт, — то же её место среди держащих память, что даёт held(), в порядке "
          f"создания: стоящая между двумя держит за собой место (2), уходящая держит свой (2), стоящая после всех — 4, черновик, которого "
          f"машина ещё не знает, — после всех (4), восьмая по счёту — снова второй цвет круга; negative: машина без ячеек — первый цвет, "
          f"не пустота (получено {pc})")
    b = got["blind"]
    check(b[0]["total"] is None and b[0]["free"] == "" and b[0]["foot"] == "the scout does not report this card's memory"
          and "ui-lane-bar" not in got["blindHtml"] and "&lt;b&gt;" in got["blindHtml"] and "<b>" not in got["blindHtml"],
          "negative: объём карты не сказан — полосы нет вовсе (пустая читалась бы как свободная карта), «свободно» нет, причина сказана; "
          "имя карты экранировано")
    check(b[1]["total"] is None and b[1]["foot"] == "the scout does not report the RAM" and b[1]["side"] == "CPU —",
          "negative: RAM не сказана — тоже без полосы и со словами почему; загрузки CPU никто не измерил — у имени прочерк, а не пусто")
    w = got["waitingLanes"]
    check([lane[0] for lane in w] == ["GPU 0", "RAM"] and all(lane[2] == got["en"]["computeWaiting"] for lane in w)
          and all(lane[3].endswith(' data-t-state="waiting"') for lane in w),
          "issue #105: машина ждёт первого отчёта после запуска контроллера — её полосы говорят об этом словами, с меткой для теста")
    check(all(lane[1] == "" and lane[5] == 0 for lane in w) and w[0][4] == ["—", "—", "—"] and w[1][4][:2] == ["—", "—"],
          "negative: ни одна цифра не стоит за неизвестную — «свободно» нет, блоков нет, нагрузка и занятое — прочерк, не 0")
    check(got["blindLegend"] == [["c22002", "", "no place yet", "running", "machine-map-legend", "c22002"]]
          and 'data-machine-pick="c22002" data-t="machine-map-legend" data-t-id="c22002"' in got["blindHtml"],
          "сборка на карте, чья полоса не нарисована, — не пропала: она строка списка, её цифра не сказана, место названо словами, и её можно выбрать; "
          "строитель её не назвал — она названа своим именем, cellId")

    print("полоса RAM:")
    r = got["ram"]
    check(r["label"] == "RAM" and r["side"] == "60.5 GiB · CPU —" and r["free"] == "51.7 free" and r["total"] == 60.5,
          "RAM: объём и загрузка процессора рядом, свободно справа")
    check(got["ramRoom"] == [{"total": "60.5", "free": "51.7"}, {"total": "60.5", "free": None}, {"total": None, "free": None}, {"total": "8.0", "free": "0.0"}],
          "issue #281: RAM машины целиком — всего и свободно, для строки объёма узла «Место»; negative: не сказанное занятое или объём — null "
          f"(названо «не сказан», не нулём), занятое больше объёма — свободно 0, не отрицательное (получено {got['ramRoom']})")
    check(r["blocks"] == [
        {"value": 3, "series": 1, "name": "Qwen3-Embedding-0.6B", "figure": "3.0 GiB", "short": "3.0", "on": False, "cellId": "c22001", "calls": 0, "stage": "",
         "title": "Qwen3-Embedding-0.6B · 3.0 GiB · RSS of its processes · Scope readings unavailable." + choose, "owner": "c22001", "pick": True,
         "ramLimits": {"scope": None}},
        {"value": 5, "series": 3, "kind": "service", "name": "gemma-4-12B-it", "figure": "5.0 GiB", "short": "5.0", "on": False, "cellId": "c22010", "calls": 0, "stage": "",
         "title": "gemma-4-12B-it · 5.0 GiB · RAM that is not weights: RSS of its processes, its weights on a card · Scope readings unavailable." + choose,
         "owner": "c22010", "pick": True, "ramLimits": {"scope": None}},
        {"value": 0.8000000000000007, "series": 4, "kind": "service", "name": "Hermes-4-70B", "figure": "41.0 GiB", "short": "41.0", "on": True, "cellId": "c22020",
         "calls": 0, "stage": "",
         "title": "Hermes-4-70B · 41.0 GiB · RAM that is not weights: RSS of its processes, its weights on a card · Scope readings unavailable." + choose,
         "owner": "c22020", "pick": True, "ramLimits": {"scope": None}}],
          "в RAM — ячейка без карты по её RSS своим цветом, а ячейка на карте — своим цветом со штриховкой (не веса); «система» держит только остаток "
          "занятого машиной после них, здесь его нет (3 + 5 + 0,8 = 8,8); negative: сборка на карте не спрятана и не нарисована своим solid-блоком, "
          "её цифра — настоящий RSS 41,0 ГБ, а не обрезок (issue #175)")
    check(r["foot"] == "RAM not measured: gigaam <v3>",
          "issue #138: работающая ячейка без карты, чей RSS никто не сказал, — её RAM не замерена, и полоса RAM это говорит (и в подсказке "
          "блока системы, внутри которого эта память); negative: не 0 и не молча в «систему»")
    check(got["legend"][2] == ["gigaam <v3>", "", "no place yet", "memory not measured", "machine-map-legend", "c22003", 2,
                    'data-machine-pick="c22003" data-t="machine-map-legend" data-t-id="c22003"', False,
                    "gigaam <v3>\nplace not known\nmemory not measured", "c22003"]
          and 'data-machine-pick="c22003" data-t="machine-map-legend" data-t-id="c22003"' in got["html"] and "gigaam &lt;v3&gt;" in got["html"],
          "работающая ячейка, чью память никто не замерил, — не пропала: она строка списка, и слова говорят, что не замерено; имя экранировано")
    lm = got["loadingMemory"]
    check(lm["lanes"][1] == [["other", 264, False, None, "other"], ["c9427d2e2", 31636, True, 2, None]]
          and lm["lanes"][2] == [["other", 11.2, False, None, "other"], ["c9427d2e2", 40.9, True, 2, None]]
          and lm["lanes"][0][1] == ["c22001", 500, False, 1, None],
          f"issue #98: ячейка грузит модель — её 30,9 ГБ на GPU 1 и 40,9 ГБ в RAM (Basalt держит веса в RAM) — её собственные блоки, своим цветом "
          f"после работающих и с пометкой запуска; штриховкой они не помечены: у этой сборки веса в RAM и есть её память (#175); "
          f"«other processes» и «system» — только остаток (получено {lm['lanes']})")
    check(lm["rows"] == [["caption", "running"], ["c22001", "0.5 GiB", "GPU 0", 1], ["caption", "coming"], ["c9427d2e2", "71.8 GiB", "GPU 1 + RAM", "estimate"]]
          and lm["doing"] == "loading model · 46.0/105.4 GiB · 44% · 2.9 GiB/s · ~25 s left",
          f"issue #98: в списке она — среди ячеек в пути, с тем, что держит (30,9 + 40,9 = 71,8 ГБ, где — GPU 1 + RAM) и что делает; "
          f"negative: не «≈0.3» оценки и не в группе работающих (получено {lm['rows']}, {lm['doing']!r})")
    check(lm["blockTitle"] == "Shockem/Qwen3.8 · IQ3_XXS · 30.9 GiB · loading model · 46.0/105.4 GiB · 44% · 2.9 GiB/s · ~25 s left — click to choose",
          f"issue #98: подсказка её блока — имя страницы, сколько держит здесь и что делает запуск (получено {lm['blockTitle']!r})")
    check(lm["pair"] == [["other", 264, False, None, "other"], ["c9427d2e2", 31636, True, 2, None]],
          f"negative: незамеренная ячейка в пути не занимает цвет — замеренная за ней берёт следующий после работающих (получено {lm['pair']})")
    check(lm["unmeasured"] == [False, ["c9427d2e2", "", "GPU 0", "estimate"]] and lm["copying"] is False,
          "negative (issue #98): незамеренная ячейка в пути — ни одного блока (нечего рисовать); её движок берёт всю свободную память карты, а замера "
          "прошлых запусков нет — числа в строке нет (issue #653: раньше там стояло свободное место карты, ≈22.7); копирующая модель — "
          "процесса нет, цифры отчёта не её — блока нет")
    check(lm["llama"] == [[["other", 500, False, None, "other"], ["c22030", 600, True, 1, None]], [["other", 31900, False, None, "other"]],
                          [["other", 43.1, False, None, "other"], ["c22030", 9, True, 1, "service"]]],
          f"issue #98: llama.cpp грузится на карту — её блок на карте; её RSS в RAM — её собственный блок, но штриховкой: веса на карте, это не они "
          f"(правило RAM работающих ячеек, issue #175) (получено {lm['llama']})")
    check(' is-loading"' in lm["html"][0] and "is-loading" not in lm["html"][1],
          "блок ячейки в пути — класс is-loading (полосы поверх её цвета); negative: у блока работающей — нет")
    check(lm["fill"] == [True, False], f"живой патч: пока ячейка грузится, у её блока пометка запуска; заработала — пометка снята на месте (получено {lm['fill']})")
    ui_css = dict(CssRules.rules(CssRules.split((ROOT / "static" / "css" / "ui.css").read_text(encoding="utf-8"))[0]))
    # The stripes are a background-image, so they lie over the cell's own colour instead of painting it over.
    check("var(--ui-stripes-loading)" in ui_css.get(".ui-lane-blk.is-loading", {}).get("background-image", "")
          and "repeating-linear-gradient" in ui_css.get(":root", {}).get("--ui-stripes-loading", "")
          and "background" not in ui_css.get(".ui-lane-blk.is-loading", {}),
          "issue #98: блок ячейки в пути — полосы поверх её собственного цвета (background-image из токена), цвет серии не перекрыт")
    # Issue #175: the RAM a cell holds that is not its weights — its own colour, hatched, on the lane and in the meter's bar, and both
    # sayings at once (the hatch under the stripes) while such a piece is still on its way. A rule with no token would be a colour of its own.
    check("repeating-linear-gradient" in ui_css.get(":root", {}).get("--ui-hatch-service", "")
          and ui_css.get(".ui-lane-blk--service", {}).get("background-image") == "var(--ui-hatch-service)"
          and ui_css.get(".ui-meter-seg--service", {}).get("background-image") == "var(--ui-hatch-service)"
          and ui_css.get(".ui-lane-blk--service.is-loading", {}).get("background-image") == "var(--ui-hatch-service), var(--ui-stripes-loading)"
          and "background" not in ui_css.get(".ui-lane-blk--service", {}),
          "issue #175: RAM сборки, что не веса — штриховка по её собственному цвету (только background-image, из токена) на полосе и в бруске; "
          "у куска на пути — обе пометки разом, штриховка под полосами запуска")
    section_stop_memory(got, ui_css)
    section_infer_ram(got["inferRam"])
    section_infer_estimate(got["inferEstimate"])
    check(got["capped"] == [[3, "3.0 GiB", 1], [1, "3.0 GiB", 2]],
          "boundary: ячейки не рисуются дальше занятого машиной (4 ГБ): вторая обрезана до остатка, подпись — её настоящий RSS")
    check(got["unnamed"] == ["c22001", "c22010", "c22020"],
          "negative: строитель не назвал ячейку — каждый её блок, на полосе и в RAM, назван её именем (cellId), а не пустым местом и не портом")
    check(got["html"].startswith('<section class="machine-map" aria-label="What lies where" data-t="machine-map"><div class="machine-map-lanes" data-machine-map>')
          and got["html"].count('data-t="machine-map-lane"') == 3
          and '<button type="button" class="ui-lane-blk ui-lane-blk--s4 is-on"' in got["html"] and "data-machine-map>" in got["html"]
          and "data-machine-picks" not in got["html"] and got["html"].count('class="machine-pick') == got["html"].count("data-machine-more="),
          "карта: сразу полосы (ui-parts Lane), её имя — для экранного диктора; блок ячейки — кнопка (её достаёт клавиатура), выбранная "
          "обведена; negative: полосы выбранной ячейки под стойкой нет (владелец, 2026-11-02) — её последняя строка только в раскрытой строке списка")
    check("machine-map-head" not in got["html"] and "machine-map-title" not in got["html"] and "drag a model from below" not in got["html"]
          and "machine-map-key" not in got["html"] and "All cards" not in got["html"],
          "negative (владелец, 2026-11-08, вариант Б): строки заголовка «What lies where» с подсказкой у карты нет, легенды и итога карт — тоже: "
          "они в строке шапки")

    print("что блок сборки говорит о сохранённой сборке через карту (окна больше нет, issue #104; строка у стойки показывает сборку в блоке):")
    p = got["panels"]
    check('data-machine-panel="c22020" data-machine-own data-t="machine-pick" data-t-id="c22020">' in p
          and 'data-machine-panel="c22001" data-machine-own data-t="machine-pick" data-t-id="c22001" hidden' in p,
          "последняя строка есть у каждой ячейки: у выбранной (c22020) открыта, у остальных спрятана")
    hermes = launch_of(p, "c22020")
    stops = got["rowStops"]
    check('data-machine-bench-size="c22020">12.0 GiB on the cards + 41.0 GiB in RAM</span>' in hermes and 'data-t-state="running">running</span>' in hermes
          and 'data-cell-window-open' not in hermes
          and 'data-node-cell-stop' not in hermes and 'data-t="machine-model-stop"' not in hermes and 'data-t="machine-model-start"' not in hermes
          and 'class="ui-btn ui-btn--main ui-btn--danger" title="Stop server" data-node-cell-stop="box" data-cell-id="c22020" data-t="machine-model-stop" data-t-id="c22020">Stop</button>' in stops["c22020"],
          "окно c22020: что делает и сколько держит на картах и в RAM (#175: её RAM не веса — её же цифра, и строка говорит её, иначе строка "
          "противоречила бы своему куску на полосе); negative (issue #87): ни «Остановить», ни «Запустить» в окне — питание ячейки только тумблером; "
          "«Остановить» строки (страница без сборки) — атрибутами доски (тот же вопрос, то же действие)")
    check('<span class="machine-more-id" title="The assembly&#39;s own id: the caravan knows this assembly by it">assembly c22020</span>' in hermes
          and not re.search(r":\d{4,5}\b|\b220\d\d\b", hermes),
          "раскрытая строка говорит имя ячейки (cellId) первым, с подписью «cell» (issue #101); negative: ни одного номера порта в строке — ни «:22020», ни 22020")
    gemma = launch_of(p, "c22010")
    check("machine-bench-fit--busy" in gemma and "loading its weights" in gemma
          and 'data-machine-bench-size="c22010">2.0 GiB on the cards + 5.0 GiB in RAM<' in gemma
          and "data-cell-window-open" not in gemma and 'data-cell-id="c22010"' in stops["c22010"],
          "грузит веса — жёлтые слова, и её RAM не веса в её же цифре (#175); negative: окна у неё строитель не рисовал (полная карточка) — кнопки окна нет")
    giga = launch_of(p, "c22003")
    check("memory not measured" in giga and 'title="Not running" data-t="machine-model-stop" data-t-id="c22003" disabled' in stops["c22003"]
          and "data-node-cell-stop" not in stops["c22003"] and "machine-model-stop" not in giga,
          "negative: остановить нельзя — кнопка строки закрыта и говорит почему, без атрибутов доски; память не замерена — так и сказано; в окне кнопки нет")
    last_lines = lambda html: re.findall(r'<div class="machine-pick[^"]*" data-machine-panel="[^"]+"[^>]*>', html)
    check(len(last_lines(got["noChoice"])) == 6 and all(line.endswith(" hidden>") for line in last_lines(got["noChoice"]))
          and "Choose a cell" not in got["noChoice"] and 'data-machine-panel="c22007"' in got["noChoice"] and 'data-machine-panel="c22014"' in got["noChoice"],
          "ничего не выбрано — последние строки всех шести ячеек спрятаны: и тех, что держат память, и стоящих; negative: никакой «Выберите ячейку»")
    check(all(line.endswith(" hidden>") for line in last_lines(got["staleChoice"])) and len(last_lines(got["staleChoice"])) == 6,
          "negative: выбрана ячейка, которой у машины нет, — все спрятаны")
    stopped = launch_of(got["stoppedChoice"], "c22007")
    check('data-t="machine-pick" data-t-id="c22007">' in stopped
          and 'data-machine-bench-size="c22007">size not known</span>' in stopped and '>place not known</span>' in stopped
          and 'data-t="machine-model-start"' not in stopped and "data-node-cell-stop" not in stopped and stops["c22007"] == "",
          "остановленную ячейку можно выбрать: строитель не сказал ни размера, ни места — так и сказано; negative (issue #87): ни «Запустить», "
          "ни «Остановить» в окне — её запуск у тумблера, и у стоящей ячейки строка без «Остановить»")
    check(got["words"] == ["12.0 GiB on the cards + 41.0 GiB in RAM", "3.0 GiB in RAM", "memory not measured", "2.0 GiB on the cards + 5.0 GiB in RAM"]
          and got["zeroRss"] == "memory not measured",
          "что держит: на картах — сумма по картам, и к ней её RAM, даже если веса на карте (#175); без карт — RSS; не сказано — «не замерена»; "
          "negative: RSS 0 у живого процесса — не «0 ГБ»")
    check(got["brokenSub"] == ["its process runs, its engine does not answer", "1.0 GiB on the cards · RAM not measured"],
          "сломанная: процесс жив, движок молчит — словами; скаут не сказал её RSS — так и сказано, а не молчание (#175: она лежит на полосе ОЗУ)")
    tr = got["trouble"]
    check(tr[0] == ["busy", "crashed", "running · crashed 2× since it was last started by hand", "1.0 GiB on the cards · RAM not measured", False]
          and tr[1] == ["busy", "crashed", "running · crashed 1× since it was last started by hand", "1.0 GiB on the cards · RAM not measured", False],
          "defect-history (2026-10-26): ячейка в беде на странице машины — только окно, и беду говорит её строка, у каждой ячейки, а не только у выбранной: падала (сторож "
          "поднял) — янтарная и «💥 crashed …×», кнопка окна у обеих; negative (2026-11-08): слово «контроллер не достаёт» ушло — "
          "сборка слушает петлю своей машины, контроллер доходит через скаут, и старое `unreachable` строки не красит")
    check(tr[2] == ["good", "running", "running", "1.0 GiB on the cards · RAM not measured", False],
          "negative: без беды (0 падений, порт доступен) — зелёная, без лишних слов")

    print("полоса статуса в строке шапки:")
    bd = got["band"]
    check(bd["good"] == ["good", "Assemblies running: 4 of 5", ""], "работает — зелёная: сколько из скольких (ячейка без модели не в счёте); второй строки нет — её говорят полосы")
    check(bd["warming"] == ["busy", "Starting c22010 · running 3 of 5", ""],
          "сборка грузит веса — жёлтая: какая в пути (одна — названа, 1.3.657; без слова доски — своим именем, cellId) и сколько уже работает, одной строкой")
    check(bd["silent"] == ["bad", got["en"]["silent"], "<span data-live-hostage>7 min</span>"],
          "машина молчит — красная, и сколько молчит, в живом месте для патча")
    check(bd["waiting"] == ["idle", got["en"]["waiting"], "", True],
          "issue #105: машина из файла ждёт первого отчёта с запуска контроллера — тихая полоса «ждём отчёта», с меткой waiting; "
          "negative: не «молчит» (красная) и не число работающих ячеек, которого никто ещё не сказал")
    check(bd["coming"] == ["busy", "Starting c1 · running 1 of 2", ""] and bd["idle"] == ["idle", "No assembly is running", ""]
          and bd["empty"] == ["No assemblies yet", "No assemblies yet"],
          "в пути — жёлтая; ни одна не работает — тихая; нет ни одной ячейки — так и сказано")
    check(bd["named"] == "Starting Hermes-4-70B · running 1 of 2" and bd["two"] == ["busy", "Starting 2 · running 1 of 3", ""],
          "1.3.657 (владелец 2026-10-26: «где видно, какая сборка запускается?»): одна в пути — шапка её называет, как доска, без порта; "
          "negative: две — только сколько, имена — в строке под картой")
    check(bd["controller"] != "bad", "negative: молчание — только у машины со скаутом")
    check(bd["html"] == '<div class="ui-band ui-band--good ui-band--inline" role="status" data-machine-band data-t="machine-band" data-t-state="good"'
          ' title="Assemblies running: 4 of 5"><span class="ui-band-dot" aria-hidden="true"></span><div class="ui-band-text"><strong class="ui-band-title">'
          'Assemblies running: 4 of 5</strong></div></div>',
          "полоса — часть Band в строке (inline), с меткой и тоном для теста и для живого патча; её слова целиком — и в подсказке: строка шапки "
          "одна, и где ей тесно, слова режутся (issue #117)")
    check(bd["busyHtml"] == '<div class="ui-band ui-band--busy ui-band--inline" role="status" data-machine-band data-t="machine-band" data-t-state="busy"'
          ' title="Starting c1 · running 0 of 1"><span class="ui-band-dot" aria-hidden="true"></span><div class="ui-band-text"><strong class="ui-band-title">'
          'Starting <span class="machine-band-name">c1</span> · running 0 of 1</strong></div></div>',
          "issue #97: пока ячейка в пути, полоса нарисована — жёлтая, называет её (имя — своим элементом, который шапка режет многоточием), "
          "слова целиком — в подсказке; negative: не скрытый якорь, после которого шапка молчала все 24 с от «Старт» до работы")
    bb = got["bandBusy"]
    long_name = "Shockem/Qwen3.8-Flash-Next-UD-IQ3_XXS-Q8PLE-Basalt &lt;x&gt; · IQ3_XXS"
    check(f'<strong class="ui-band-title">Starting <span class="machine-band-name">{long_name}</span> · running 1 of 2</strong>' in bb["one"]
          and f'title="Starting {long_name} · running 1 of 2"' in bb["one"]
          and bb["oneTitle"] == bb["oneHover"] == "Starting Shockem/Qwen3.8-Flash-Next-UD-IQ3_XXS-Q8PLE-Basalt <x> · IQ3_XXS · running 1 of 2",
          "issue #97: длинное имя (подпись хранилища, как её показывает страница) — в элементе .machine-band-name, счёт «работает 1 из 2» — "
          "вне его и виден всегда; подсказка — слова целиком; имя экранировано и в словах, и в подсказке")
    check('<strong class="ui-band-title">Starting 2 · running 1 of 3</strong>' in bb["two"] and 'title="Starting 2 · running 1 of 3 — Starting: c1, c3"' in bb["two"]
          and "machine-band-name" not in bb["two"],
          "issue #97: две в пути — сколько их и сколько работает; какие — в подсказке, после самих слов целиком (issue #117: слова могут быть "
          "обрезаны); negative: имени в словах нет")
    check('data-t-state="busy"' in bb["starting"] and "<span hidden" not in bb["starting"] and 'class="machine-band-name">c1<' in bb["starting"],
          "issue #97: фаза starting (от нажатия до загрузки) — та же полоса, не пустое место")
    check(bb["quiet"][0] == "Assemblies running: 4 of 5" and bb["quiet"][1] == "Assemblies running: 4 of 5"
          and ' title="No assembly is running"' in bb["quiet"][2] and "machine-band-name" not in bb["quiet"][2]
          and bb["quiet"][3] == got["en"]["silent"],
          "issue #117: работает, стоит или машина молчит — подсказка полосы её слова целиком: строка шапки одна, и где ей тесно, слова режутся "
          "многоточием (machine.css); negative: элемента имени нет — его режут только у одной ячейки в пути")
    css_b = dict(CssRules.rules(CssRules.split((ROOT / "static" / "css" / "machine.css").read_text(encoding="utf-8"))[0]))
    nm = css_b.get(".machine-band-name", {})
    check(nm.get("overflow") == "hidden" and nm.get("text-overflow") == "ellipsis" and nm.get("white-space") == "nowrap"
          and nm.get("display") == "inline-block" and nm.get("max-width", "").endswith("em")
          and css_b.get(".machine-tools .ui-band-title", {}).get("white-space") == "nowrap",
          f"issue #97: имя в полосе режется многоточием в пределах своей ширины, слова полосы в одну строку — шапка не переносится на вторую строку "
          f"(получено {nm})")

    print("ячейки с ошибкой рядом с полосой (issue #95: «Assemblies running: 1 of 51» молчал о них):")
    be = got["bandErrors"]
    check(be["failed"] == ["c22031", "c22040", "c22050"] and be["cells"] == 5 and be["title"] == "Assemblies running: 1 of 5" and be["tone"] == "good",
          f"с ошибкой — ячейки в фазе error, в порядке создания; счёт «из скольких» прежний, без резерва (получено {be['failed']}, {be['cells']}, {be['title']!r})")
    check(be["next"] == ["c22031", "c22040", "c22050", "c22031", "c22031", "c22031"],
          f"нажатие ведёт к первой, а после выбранной с ошибкой — к следующей, с последней снова к первой; выбранная без ошибки и чужое имя — к первой (получено {be['next']})")
    check(be["key"] == "3|c22040|c22031|c22040|c22050", f"слово для живого патча: сколько, к какой ведёт и их имена (получено {be['key']!r})")
    check(be["html"] == '<button type="button" class="machine-band-errors" data-machine-band-errors="3|c22031|c22031|c22040|c22050" data-machine-pick="c22031"'
          ' data-t="machine-band-errors" data-t-id="c22031" title="Assemblies with an error: c22031, c22040, c22050. A press opens the window of the next one.">3 with an error</button>',
          "сколько с ошибкой — кнопка-выбор страницы, как строка (data-machine-pick): открывает окно следующей; имена — в подсказке")
    check(be["none"] == ['<span hidden data-machine-band-errors=""></span>', "", None],
          f"negative: ни одной с ошибкой — ни слова и ни нуля, только пустой якорь для патча (получено {be['none']})")
    tools_e = be["head"][be["head"].index('<div class="machine-tools">'):be["head"].index('<div class="ui-win-body">')]
    check(-1 < tools_e.find('data-t="machine-band"') < tools_e.find('data-t="machine-band-errors"') < tools_e.find('data-t="machine-menu"')
          and 'data-machine-pick="c22050"' in tools_e and 'title="Assemblies with an error: Qwen &lt;3&gt;, gemma, c22050. A press opens the window of the next one."' in tools_e,
          "в шапке — сразу за полосой и перед «⋯»; выбрана c22040 — ведёт к c22050; имена, как их называет страница, экранированы")
    busy_tools = be["busyHead"][be["busyHead"].index('<div class="machine-tools">'):be["busyHead"].index('<div class="ui-win-body">')]
    check(re.search(r'<div class="ui-band ui-band--busy[^"]*" role="status" data-machine-band data-t="machine-band" data-t-state="busy"[^>]*>.*?</div></div>'
                    r'<button type="button" class="machine-band-errors"', busy_tools) is not None
          and ">3 with an error</button>" in busy_tools and "<span hidden data-machine-band" not in busy_tools,
          "пока ячейка в пути, полоса говорит о запуске (issue #97), а ячейки с ошибкой стоят сразу за ней — счётчик их не прячет")
    check(be["silent"].startswith("3|"), "у замолчавшей машины ячейки с ошибкой из последнего отчёта тоже названы")
    el = got["errorsLive"]
    check(got["countFocus"] == 1, "only a focused counter that remains a button receives focus after a change")
    check(el["first"] == ["outer"] and el["written"].startswith('<button type="button" class="machine-band-errors" data-machine-band-errors="3|c22031|Qwen &lt;3&gt;|gemma|c22050"'),
          "живой патч: появились ячейки с ошибкой — счёт вписан на место якоря")
    check(el["again"] == 1, "negative: тот же счёт на следующем такте не переписывается")
    check(el["gone"] == '<span hidden data-machine-band-errors=""></span>' and el["writes"] == 2 and el["bandWrites"] == 0,
          "ошибок не стало — на месте счёта снова пустой якорь; полоса того же тона не тронута")
    css = dict(CssRules.rules(CssRules.split((ROOT / "static" / "css" / "machine.css").read_text(encoding="utf-8"))[0]))
    own = css.get(".machine-band-errors", {})
    dot = css.get(".ui-band + .machine-band-errors::before", {})
    check(own.get("white-space") == "nowrap" and own.get("color") == "var(--ui-bad)" and "overflow" not in own and "text-overflow" not in own,
          f"счёт с ошибкой — в одну строку, красным, и ничем не обрезан (получено {own})")
    check(dot.get("content") == '"·"' and dot.get("display") == "inline-block" and ".machine-band-errors::before" not in css,
          "за словами полосы — точка-разделитель своим блоком (подчёркивание под неё не идёт); negative: у одиноко стоящего счёта (полоса скрыта) точки нет")
    check(got["bench"]["load"]["resolving"] == "starting", "ожидание файлов не выдаётся за загрузку модели в память")

    print("паспорт:")
    h = got["head"]
    check(h["facts"] == "host · linux · 10.0.0.5 · scout 2.37.0", "кто это: роль, платформа, адрес, версия скаута")
    check(h["factsRelease"] == "host · linux · 10.0.0.5 · scout 33dbf22e", "скаут, назвавший свой выпуск: номер выпуска, версия стоит на месте")
    tools = h["html"][h["html"].index('<div class="machine-tools">'):h["html"].index('<div class="ui-win-body">')]
    check('<h1 class="ui-win-title" title="Box &lt;A&gt;">Box &lt;A&gt;</h1>' in h["html"] and 'class="ui-win ui-win--page"' in h["html"]
          and '<span class="node-scout-old">⟦warn⟧ old</span>' in h["html"] and 'data-machine-head' in h["html"]
          and 'class="ui-win-band"' not in h["html"]
          and tools.index("data-machine-band") < tools.index('data-t="machine-menu"')
          and h["html"].index('class="ui-win-body"') < h["html"].index('class="machine-map"'),
          "шапка — одна строка: имя (h1, экранировано), метка старого скаута, справа — что делает и «⋯»; под ней — карта; "
          "negative: отдельной полосы-карточки больше нет, и кнопки «Добавить модель» нет (issue #11)")
    check('<span class="ui-win-facts" title="host · linux · 10.0.0.5 · scout 2.37.0">host · linux · 10.0.0.5 · scout 2.37.0</span>' in h["html"],
          "issue #117: факты в строке шапки — с подсказкой, где они целиком: строка одна, и где ей тесно, факты режутся многоточием первыми")
    check(h["hardwareGone"] is True and "machine-hardware-link" not in h["html"] and "/hardware?" not in h["html"],
          "negative (issue #117): пути к карте железа в шапке машины нет — он в ряду значков шапки страницы (header-machines.js); из-за него "
          "«что делает машина» и «⋯» уходили во вторую строку")
    heat = got["heat"]
    esc = lambda s: (s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
                     .replace('"', "&quot;").replace("'", "&#39;"))   # as utils.js escapeHtml writes an attribute
    hot = _en("nodeHeatWords").replace("{temp}", "76").replace("{part}", _en("nodeHeatPartProcessor"))
    check(heat["reading"].startswith('<span class="node-heat" data-live-heat') and 'data-t-state="reading"' in heat["reading"]
          and f'aria-label="{esc(hot)}"' in heat["reading"] and heat["reading"].endswith(">⟦temperature⟧ 76 °C</span>"),
          "issue #359: шапка страницы машины спрашивает про самый горячий датчик тот же класс, что и карточка на доске: значок node-heat, "
          "источник есть в доступном имени, в строке только температура (#694)")
    check("node-heat--" not in heat["reading"] and "nvme@nvme0" in heat["reading"] and "50 °C" in heat["reading"],
          "свежий отсчёт не приглушён и не окрашен (75,5 под лимитом процессора), а в наведении — все датчики, каждый со своим градусом")
    check("node-heat--stale" in heat["stale"] and esc(_en("nodeHeatStale").replace("{s}", "90")) in heat["stale"],
          "отсчёту больше 90 с (или времени отсчёта нет) — тот же значок приглушён, и слово о возрасте в наведении; порог не свой, из класса")
    for state, key in (("none", "nodeHeatNone"), ("unread", "nodeHeatRootOnly"), ("unexplained", "nodeHeatUnexplained"),
                       ("silent", "nodeHeatSilent")):
        check(f'class="node-heat node-heat--quiet"' in heat[state] and f'data-t-state="{state}"' in heat[state]
              and heat[state].endswith(f'>⟦temperature⟧ {_en(key)}</span>') and " hidden" not in heat[state],
              f"об отсутствии шапка страницы говорит тем же словом, что и доска: {state} — «{_en(key)}», не чертой и не нулём, и не прячет значок")
    check('data-t-state="waiting"' in heat["waiting"] and heat["waiting"].endswith('" hidden></span>'),
          "машина ещё ни разу не доложила: значок есть, но скрыт — места в шапке он не занимает и ничего не обещает")
    check("node-heat--warn" in heat["warn"] and "--bad" not in heat["warn"] and "node-heat--bad" in heat["bad"],
          "цвет по части датчика: 88 у процессора — жёлтый (лимит 80), 93 — красный (90)")
    head_html = heat["head"]
    check(head_html.count("data-live-heat") == 1, "один значок на шапку: тот же факт в ней не рисуется дважды")
    order = [head_html.index(m) for m in ('class="ui-win-title"', "data-live-heat", 'class="machine-top"') if m in head_html]
    check(len(order) == 3 and order == sorted(order),
          "значок датчика — в строке паспорта: после имени и фактов, до карты памяти")
    check(f'data-heat-key="{esc(heat["key"])}"' in head_html,
          "значение, по которому живой патч узнаёт изменившееся, стоит в разметке: такт с тем же отсчётом в шапке ничего не перепишет")
    row = h["html"][:h["html"].index('<div class="ui-win-body">')]
    key = row[row.index('<div class="machine-head-key">'):row.index('<div class="machine-tools">')]
    check(row.index('<div class="ui-win-id">') < row.index('<div class="machine-head-key">') < row.index('<div class="machine-tools">')
          and key.startswith('<div class="machine-head-key"><span class="machine-map-key" title="weights · cache and buffers"><i class="is-weights" aria-hidden="true"></i>'
                             '<span class="machine-map-word">weights</span><i class="is-cache" aria-hidden="true"></i><span class="machine-map-word">cache and buffers</span></span>')
          and 'data-machine-chart="node:box:gpu" data-t="machine-map-total" data-t-id="gpu"><span data-node-metric-val="box:gpu">—</span>' in key
          and key.count('data-t="machine-map-total"') == 3 and "All cards" in key,
          "вариант Б (владелец, 2026-11-08): в одной строке шапки — имя с фактами, легенда карты с итогом всех карт (те же кнопки графиков и ключи "
          "монитора), потом что делает машина и «⋯»; слово легенды — свой элемент (CSS прячет слова, когда строка коротка), "
          "и подсказка значков говорит их")
    check(row.count('class="machine-map-key"') == 1 and h["html"].count('class="machine-map-key"') == 1 and "machine-map-title" not in h["html"],
          "negative: легенда одна — в шапке; над стойкой ни её, ни заголовка")
    check(h["addGone"] is True and 'data-t="machine-add"' not in h["html"] and "data-caravan-add" not in h["html"],
          "negative: кнопки «Добавить модель» нет — addButton удалён вместе с визардом (issue #11), и в шапке нет ни её хука, ни data-caravan-add")
    for attr, hook in (('data-reboot-host="box"', "node-reboot"), ('data-power-schedule-host="box"', "node-power-schedule"),
                       ('data-poweroff-host="box"', "node-poweroff"), ('data-scout-update="box"', "node-scout-update"), ('data-scout-disconnect="box"', "node-disconnect")):
        check(attr in h["menu"] and f'data-t="{hook}" data-t-id="box"' in h["menu"],
              f"в «⋯» — {hook}: атрибут, по которому кнопку слушает доска, и прежняя метка теста")
    check("23:30" in h["menu"], "заданное расписание выключения — в подсказке пункта")
    check(h["menu"].count("ui-menu-item--danger") == 2 and 'role="separator"' in h["menu"],
          "выключить и отпустить скаута — красные; отпускание — после черты")
    check("data-scout-disconnect" not in got["noScoutMenu"] and 'role="separator"' not in got["noScoutMenu"],
          "negative: у машины без скаута отпускать некого — пункта нет")

    print("выбор ячейки:")
    check(got["choose"] == ["c22020", True, "", False, "c22001", False, False, False, 0, 4],
          "выбор — имя ячейки; выбранная снова — отпущена; negative: пустое — не выбор; номер, которым её знали, и порт её работы — не её имя; "
          "знания строителя — только карта, иначе пусто")
    sh = got["show"]
    check(sh["one"] == {"on": [[False, "false"], [True, "true"], [True, "true"]], "shown": ["c22001"]},
          "показ без перерисовки: блоки выбранной обведены и aria-pressed (на всех полосах), открыта последняя строка её ряда")
    check(sh["letGo"] == {"on": [[False, "false"], [False, "false"], [False, "false"]], "shown": []},
          "отпущена — ни один блок не обведён, последних строк нет")
    check(sh["stale"]["shown"] == [], "negative: выбрана ячейка, которой тут нет, — ничего не открыто")
    check(sh["row"] == {"row": [True, None], "chip": [True, "true"], "heard": []},
          "элемент без кнопки обведён без aria-pressed, кнопка говорит «нажата»; negative (вариант Б, 2026-11-08): список моделей о выборе ячейки "
          "не слышит — выбор модели за ячейкой не ходит")
    bn = got["bind"]
    check(bn["listeners"] == 9, "привязан дважды — слушает один раз: нажатие, Escape, прокрутку списка у стойки и шесть событий подсветки (lane-light.js)")
    check(got["chartClick"] == [["node:h:gpu"], ""], "нажатие на показатель открывает график, ячейку не выбирает: слушатель общий, полосы пишутся заново между перерисовками")
    check(got["shownLines"] == [False, True], "линия выбранной ячейки рисуется без перерисовки доски")
    check(bn["afterShown"] == ["c22020", 0], "щелчок по блоку — выбор и показ на месте: окно ячейки в странице есть, доска не перерисована")
    check(bn["afterHidden"] == ["c22001", 1, ["machine-map-block:c22001"]],
          "окна выбранной в странице нет (список прячет её фильтром) — доска рисуется заново: выбранная ячейка тогда остаётся в списке; "
          "клавиатура возвращается на её блок")
    check(bn["afterFull"] == ["c22010", 1],
          "negative: ячейка, нарисованная полной карточкой, окна не имеет — выбор показан на месте, доска не перерисована зря")
    check(bn["afterMiss"] == ["c22010", 1], "negative: щелчок мимо блока выбора не трогает")
    lb = bn["listBrought"]
    check(lb == {"order": ["row", ["more", "40px"]], "scrolled": "64px", "pane": {}, "scrollListeners": 1},
          f"список у стойки листается в своей рамке: строку выбранной ячейки он сначала прокручивает к себе, раскрытая часть сдвигается за ней, "
          f"потом показывается она сама; прокрутка списка двигает раскрытую часть; negative: прокрутка панели или полки её не трогает (получено {lb})")
    check(bn["brought"] == [{"block": "nearest"}],
          "выбранная ячейка: её строка приезжает в вид настолько, насколько нужно; negative: снятие выбора и документ без строки ничего не двигают")

    print("живой патч:")
    lv = got["live"]
    check((lv["facts"], lv["factsWrites"]) == ("host · linux · 10.0.0.5 · scout 2.37.0", 1), "шапка догоняет скаута под открытой страницей (Update the scout): новые слова пишутся один раз, а не на каждый такт")
    check(lv["factsHover"] == ["host · linux · 10.0.0.5 · scout 2.37.0", 1],
          f"issue #117: подсказка фактов догоняет их слова, тоже один раз — строка шапки может их обрезать, и подсказка говорит их целиком; "
          f"negative: не старые слова и не запись на каждом такте (получено {lv['factsHover']})")
    check(lv["mapWrites"] == 1, "полосы карты переписаны один раз: второй тик с теми же числами не трогает их")
    check(lv["rowSize"] == "12.0 GiB on the cards + 41.0 GiB in RAM" and lv["rowSizeWrites"] == 1,
          "слова строки ячейки — на месте, один раз, и в них её RAM не веса (#175): её кнопки «Окно» и «Остановить» не перерисованы и держат фокус")
    bl = got["bandBusyLive"]
    check(bl["first"]["inner"] == 'Starting <span class="machine-band-name">Shockem/Qwen3.8 &lt;x&gt; · IQ3_XXS</span> · running 1 of 2'
          and bl["first"]["text"] == "Starting Shockem/Qwen3.8 <x> · IQ3_XXS · running 1 of 2"
          and bl["first"].get("hover") == "Starting Shockem/Qwen3.8 <x> · IQ3_XXS · running 1 of 2" and bl["first"].get("writes") == ["inner"]
          and bl["first"].get("band") == ["attr:title"],
          f"issue #97, живой патч в пути: слова сравниваются текстом и пишутся разметкой — имя в своём элементе, экранировано; подсказка — вместе "
          f"с ними (получено {bl['first']})")
    check(bl["again"] == [1, 1], f"negative (issue #97): те же слова на следующем такте не переписываются, подсказка тоже (получено {bl['again']})")
    check(bl["waiting"] == [0, 0], f"negative: полоса машины, ждущей отчёта (метка waiting, тон idle), не переписывается целиком на каждом такте "
          f"(получено {bl['waiting']})")
    check(bl["two"] == {"inner": "Starting 2 · running 1 of 3", "hover": "Starting 2 · running 1 of 3 — Starting: c22060, c22061"},
          f"issue #97: в пути стало две — слова считают, подсказка называет обе (получено {bl['two']})")
    check(lv["bandWrites"] == [] and lv["title"] == "Assemblies running: 4 of 5",
          "тот же тон — у полосы меняются только слова на месте")
    check(lv["toneChange"] == ["outer"], "тон сменился — полоса нарисована заново целиком")
    check(lv["empty"] == "quiet", "negative: на странице без головы машины патч молчит, не падает")
    check(lv["kept"] == [[[0, 1]], [[1, 0]], [[0, 0]]],
          f"issue #676: полоса состояния машины стоит над путём сборки — патч спрашивает о пути последним и один раз: слова полосы сменились, полоса написана заново, полосы нет (получено {lv['kept']})")
    print("панели страницы машины:")
    pn = got["panes"]
    check(pn["strip"] == 171, "A new drawing keeps the horizontal position of the phone step strip.")
    check(pn["tops"] == [640, 37, 300, 23, 88, 58, 45, 54, 61] and pn["drawn"] == "<new>" and pn["main"] == 640 and pn["side"] == 37,
          "доска нарисовала страницу заново: панели моделей и диска сохранили свою прокрутку")
    check(pn["body"] == 300,
          "defect-history (живая проверка, 2026-11-07): и тело страницы на широком экране осталось на месте — раньше каждая карточка, "
          "поставленная в сборку, перерисовывала страницу и бросала её в начало, прочь от полки")
    check(pn["list"] == [23, "23px"] and pn["mainFollowed"] is None,
          "и список у стойки, который листается в своей рамке, остался на месте, а раскрытая часть строки сдвинута за ним сразу, не кадром позже; "
          "negative: другие панели такого свойства не получают")
    check(pn["description"] == 0,
          "negative (issue #104, этап 2): окна под блоком с его описанием больше нет — его прокрутка не читается и не пишется; тексты модели — в узле «Модель» сцены")
    check(pn["stage"] == 88, "issue #104: сцена блока сборки — сетка карточек узла, его тексты — сохраняет прокрутку при перерисовке")
    check(pn["settings"] == 54, "issue #652: и список настроек сборки, который крутится сам над полосой «Не применено», остаётся на месте")
    check(pn["room"] == 45, "issue #752: и шаг «Настройки», который в низком блоке крутится целиком, остаётся на месте")
    check(pn["power"] == 58, "issue #676: и список шага «Питание» под строкой фактов — разговор или журнал — остаётся на месте")
    check(pn["nodes"] == 61, "issue #104 (низкий блок): комната узлов пути, пролистанная оператором, остаётся на месте при перерисовке")
    check(pn["placed"] == [[["<new>", 0]], 54],
          f"#750: то, что рисование оставило за страницей — вторая половина настроек, — возвращается до прокрутки: список снова той длины, на которой стоял (получено {pn['placed']})")
    check(pn["noPage"] == [0] * 9 and pn["noRoot"] == [0] * 9 and pn["boardDrawn"] == "<cards>",
          "negative: на главной доске панелей нет: она рисуется как рисовалась")
    check(got["planLines"] == [["c22020", False, "<c22020 start=true>"], ["c22020", True, "<c22020 start=true>"], ["new", True, "<new start=false>"]],
          "план меняется — каждая копия его строки пишется заново: у строки списка и у сохранённой сборки в узле «Место» — с «Запустить»/«Перезапустить» "
          "(так переставляют работающую, issue #104); negative: у собираемой сборки в блоке — без него, её запускает «Питание»")
    section_rack(got)
    section_open_rows(got)
    section_groups(got)
    sg = got["sig"]
    print("подпись хранилища (issue #16): производитель/модель · квант, одно правило для всех подписей страницы:")
    check(sg["all"] == ["ISTA-DASLab/DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF · Q8_0", "ISTA-DASLab/DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF"],
          "все части известны — модель как лежит в хранилище: производитель/модель, квант после « · »; основа (fullBase) — без кванта, "
          "он стоит отдельным span в строке ячейки")
    check(sg["noRepo"] == "Zeta-GGUF · IQ1_M", "репозиторий не назван — папка модели и квант, автор не угадан")
    check(sg["noQuant"] == "a/b", "negative: квант не известен — его нет, и « · » не повисает в конце")
    check(sg["nameOnly"] == "large-v3" and sg["nothing"] == "c5" and sg["nullFacts"] == "c6",
          "negative: библиотеки нет — показанное имя (размер whisper, имя движка, команда); ничего нет — cellId, а не выдумка и не пустота")
    check(sg["trim"] == "a/b · Q4", "пробелы по краям частей сняты")
    check(sg["readFact"] == "precomputed · Q8_0" and sg["fallback"] == "Zeta-GGUF · Q8_0" and sg["absent"] == "c9",
          "fullNamed читает подпись, что строитель посчитал один раз (один факт в одном месте); у факта без неё — считает из частей; "
          "negative: ячейки нет — её cellId")
    section_plan_map(got)
    section_launch_map(got)
    section_take(got)
    section_rides(got)
    ip = got["inPlace"]
    check(ip["rowOn"] == [["c22020", "true"]], "строка выбранной ячейки в списке после правки на месте тоже помечена")
    check(ip["notes"]["writes"] == 0 and "11.8 GiB" in ip["notes"]["figures"] and "GPU 0: 7.0 GiB · part 1 of 3" in ip["notes"]["title"] and ip["notes"].get("lead") == "45.84",
          f"цифры на карте сдвинулись — слова подписи и отвод куска правятся на месте, полосы не переписаны; цифра строки — сумма её кусков, "
          f"теперь и заштрихованного (#175) (получено {ip['notes']})")
    check(ip["first"] == {"map": 0, "inner": 0},
          "полосы, нарисованные доской, тем же набором блоков — патч не переписывает их целиком и не трогает слова внутри блоков")
    check(ip["after"]["map"] == 0 and ip["free"] == "51.5 free" and ip["hatched"] == ["1.32%", "1.65%"],
          "занятая RAM сдвинулась — на месте поменялись «свободно» и ширина заштрихованного куска, что держит остаток занятого (#175): кнопки "
          "ячеек не перерисованы, фокус и наведение остаются (щелчок не попадает между двумя переписями)")
    check(ip["freeTitle"] == ["51.7 GiB free now", "51.5 GiB free now"],
          f"и подсказка места правится на месте вместе со словами; negative: не та, что была нарисована (получено {ip['freeTitle']})")
    check(ip["chosen"] == [["c22020", "true"]], "выбранная ячейка после правки на месте — по-прежнему обведена и aria-pressed")
    check(ip["letGo"] == [[], "false", 0], "выбор снят — на месте снята и обводка, и aria-pressed; полосы целиком не переписаны")
    check(ip["rowLetGo"] == [[False, "false"]], "и строка списка снята тоже")
    check(ip["doing"] == "running", "negative: удалённая колонка работы не обновляется; запросы и скорость идут отдельной строкой под моделью")
    ca = got["calls"]
    check(ca["before"] == [[], [], []] and ca["during"] == [[["c22020", "2"]], [["c22020", "2"]], [["c22020", "2"]]] and ca["after"] == [[], [], []]
          and ca["writes"] == 0,
          "ячейка, что отвечает на запрос: каждый её блок — на обеих картах и на полосе ОЗУ, где он заштрихован (#175), — говорит, сколько "
          "запросов (data-calls), — живой патч пишет это на месте и снимает, когда запросов нет; negative: блоки других ячеек и до запроса — "
          "без data-calls, полосы целиком не переписаны")
    check(ca["parts"] == [[["c22010", 0], ["c22020", 2]], [["c22020", 2]], [["c22001", 0], ["c22010", 0], ["c22020", 2]]] and ca["others"] == [None, None, None],
          "блок ячейки знает число её запросов (MachineMap.callOf), 0 у той, что не отвечает, и это верно для её куска в ОЗу тоже (#175); "
          "negative: штриховка чужих процессов — не ячейка, у неё числа нет")
    check('data-calls="2"' in ca["html"] and "data-calls" not in ca["idleHtml"] and ca["words"] == ["3", "", "", "", "", ""],
          "разметка блока: data-calls с числом запросов; negative: 0, несказанное, дробь, отрицательное — без атрибута")
    ri = ca["ring"]
    check(ri["before"] == [] and ri["during"] == [["c22020", "calling", True, "false", "2 requests · 1 waiting · generating 41 t/s"]] and ri["after"] == []
          and ri["line"] == [False, "true", "2 requests · 1 waiting · generating 41 t/s", None],
          "вариант B: ячейка отвечает — у её точки кольцо, состояние calling, строка под ней появляется на месте со словами; перестала — кольцо и "
          "состояние сняты, строка гаснет и держит последние слова, пока гаснет; negative: до запроса — ни кольца, ни строки")
    check(ca["hover"] == ["Slots 4 · Batch / micro-batch 2048 / 512", None],
          "issue #182: пока ячейка читает, наведение над её строкой разбирает размеры, записанные коротко; перешла в генерацию — наведение "
          "снимается, sizes ей больше не показываются")
    check(ca["rowCall"] == [ROW_CALL, ROW_READ],
          f"строка ячейки знает её вызов: отвечающая — со словами и наведением, остальные работающие — без, у каждой метка для теста; "
          f"issue #182: в чтении цифра — скорость чтения, и размеры вписаны в строку (получено {ca['rowCall']})")
    check(ca["lineWords"] == ["1 request · generating 42 t/s", "3 requests · 2 waiting · no request measured yet",
                              "2 requests · reading the prompt 59 t/s · ×4 2048/512", ""],
          "слова строки (issue #182): стадия подписана, её скорость целым числом, как в колонке, а в чтении — ещё размеры, в которые читает; "
          "negative: цифры нет — названа её причина, а не молчание; ячейка, что не отвечает, — пусто")
    check(ip["reshaped"] == [1, 1],
          "negative: ячейка начала держать память или её наконец замерили (из фишек — в блок RAM) — набор блоков другой, полосы "
          "переписаны целиком")
    check(got["settingTyping"] == {"kept": [False, "lv-slots", "345", 1, 1], "spaced": [False, "lv-slots", "12345", 1, 1],
                                   "gone": [False, "star-context"]},
          "issues #33, #682, #752: a setting's field under the hand survives the page's redraw — the fresh one of the same setting takes the keyboard, "
          "its caret and the typed text; negative: a setting that is gone gives the keyboard to the first press left, never to the body "
          f"(получено {got['settingTyping']})")
    check(got["fallsUnderHand"] == [[where, "two", False, "true"] for where in ("machine-map-total", "uiMenuToggle", "machineModelsFind")],
          f"issue #764: страницу нарисовали заново под рукой — список «⋯» машины стоит открытым, клавиатура на той же цифре шапки, на том же «⋯», а у поля поиска — как было (получено {got['fallsUnderHand']})")
    check(not got["timeReads"], "a plain legend patch leaves the drawer clock alone")
    check(got["engineSearch"] == ["engine", [4, 4]], "#772: an open menu and the engine search caret survive together")
    check(got["findTyping"]["caret"] == [2, 5] and got["findTyping"]["focused"] == 1,
          "the list's search box keeps its own caret carry")
    check(got["noTyping"] is None, "negative: nothing focused — nothing carried, resume is a no-op")
    check(got["trustTyping"] == ["the press", "the node shown"],
          f"issue #703: the press that trusts the code keeps the keyboard through a redraw, and leaves it on the node shown when it is gone — {got['trustTyping']}")
    print("куда ляжет стоящая ячейка (CellFit):")
    f = got["fit"]
    check(got["fitModule"]["same"] is True and got["fitModule"]["ways"] == ["RamFit", "SpreadFit", "PlanFit", "CardFit", "FreeFit", "AsksFit", "CellFit", "CellFit"],
          "#677: CellFit с шестью путями лежит в cell-fit.js, а machine-head.js отдаёт тот же класс; каждое имя пути берёт свой класс, "
          "а пустое и незнакомое — основу, что не знает пути (negative: класс головы другой — читатель получил копию без таблицы)")
    cut = (ROOT / "static/js/cell-fit.js").read_text(encoding="utf-8")
    head = (ROOT / "static/js/machine-head.js").read_text(encoding="utf-8")
    taken = re.findall(r'^import\b[^;]*?\bfrom\s+"\./([\w.-]+\.js)"', cut, re.M | re.S)
    check(taken and "machine-head.js" not in taken and 'import { CellFit } from "./cell-fit.js";' in head and "export { CellFit };" in head
          and "class CellFit" not in head,
          f"#677: cell-fit.js не импортирует machine-head.js (его импорты: {taken}) — два модуля не читают друг друга (случай #456), "
          "а голова отдаёт CellFit дальше и своего класса не держит; negative: импорт назад — цикл из двух модулей")
    check(f["spread"][0] == ["cards", [["0", 16.92], ["1", 22.68]], 0, 39.6],
          "llama.cpp, 39.6 ГБ файлов на двух пустых картах: влезает — по картам пропорционально месту за полем --fit-target "
          "(23.0 и 30.84 ГБ за его 1024 MiB), как окно ячейки считает это место")
    check(f["spread"][1] == ["spill", [["0", 23], ["1", 30.84]], 33.36, 87.2] and f["spread"][2] == ["none", [], 0, 140],
          "не влезает на карты — карты до поля, остальное в RAM (33.36 из 51.8 свободных); negative: и в RAM не влезает — «сейчас не влезет»")
    check(f["spread"][3] == ["card", [["1", 20]], 0, 20],
          "DEVICE=CUDA1 — только вторая карта, и сказано «на GPU 1», а не «на карты»; negative: первая не нарисована")
    check(f["spread"][4] == ["spill", [["0", 20], ["1", 27.84]], 2.16, 50],
          "своё поле --fit-target (4096 MiB) — места на картах меньше: 20 и 27.84 ГБ, 2.16 уходит в RAM")
    check(f["tensor"] == [["cards", [["0", 20], ["1", 20]], 0, 40], ["none", [], 0, 60]],
          "тензорный сплит без частей — поровну, по месту меньшей карты; negative: не влезает — не влезет совсем, в RAM тензорный ничего не кладёт")
    check(f["held"][0][0] == "unknown" and f["held"][1][0] == "unknown",
          "negative: число слоёв задано руками (99) или эксперты отправлены на CPU — по размеру файлов не сказать, сколько останется на "
          "картах: «место не известно», а не догадка")
    check(f["held"][2] == ["cards", [["0", 17.09], ["1", 22.91]], 0, 40] and f["held"][3] == ["none", [], 0, 60] and f["held"][4] == ["none", [], 0, 60],
          "все слои руками (all) или подгонка выключена (FIT=0) — на карты или никуда: llama.cpp не подгоняет и в RAM не отдаёт")
    e = f["spreadEdge"]
    check(e[0] == ["ram", [], 2.8, 2.8] and e[1] == ["none", [], 0, 60],
          "машина без карт — llama.cpp считает на CPU: в RAM, пока она есть")
    check(e[2] == ["unknown", [], 0, None] and e[3] == ["unknown", [], 0, None],
          "negative: размер не известен, или он ноль (файл никто не мерил) — места нет и веса нет: в конце скамейки, а не «0 ГБ»")
    check(e[4][0] == "unknown" and e[5][0] == "unknown" and e[6][0] == "unknown",
          "negative: карта не сказала объём, DEVICE называет карту, которой нет, RAM не сказана там, где нужна, — «не известно», "
          "а не «влезет»")
    check(e[7][0] == "unknown" and e[8] == ["card", [["0", 2]], 0, 2],
          "negative: карта сказала объём, но не занятость, — свободного не известно, а не «вся свободна» (CardRoom); сказала "
          "свободное (memory.free) — его и хватает")
    c = f["card"]
    check(c[0] == ["card", [["0", 20]], 0, 20] and c[1] == ["card", [["1", 31]], 0, 31] and c[2] == ["none", [], 0, 32],
          "раннер на одной карте: без закрепления — карта 0, закреплённая в ENV — своя; целиком, до MiB: 31 ГБ на 31.8 влезает, 32 — нет")
    check(c[3] == ["card", [["0", 20]], 0, 20],
          "список «0,1» в ENV читается как закрепление за картой 0 — так ENV читает сервер (строки по переводу строки и запятой), одно правило")
    check(c[4][0] == "unknown" and c[5][0] == "unknown" and c[6][0] == "unknown",
          "negative: закреплён за картой, которой нет; размер не известен у раннера НЕ одной карты (команда, сервер, что сам выбирает "
          "устройство — карта была бы догадкой); машина без карт — «не известно», не «самая свободная карта»")
    check(c[10] == ["unsized", [["0", 0]], 0, None] and c[7] == ["unsized", [["1", 0]], 0, None],
          "раннер одной карты, размер не известен — карта всё равно названа: пин, иначе карта 0, где окажется старт; веса ей не "
          "выдумано (2026-10-27)")
    check(c[8][0] == "unknown" and c[9][0] == "unknown",
          "negative: раннер одной карты, размер не известен и карты нет — пин на чужую карту, машина без карт — «не известно»")
    u = got["unsized"]
    check(u["panel"] == u["panelWant"] and [b["state"] for b in u["bench"]] == ["unsized", "unsized"]
          and [b["words"] for b in u["bench"]] == u["benchWant"] and {b["tone"] for b in u["bench"]} == {"idle"},
          "стоящая ячейка с неизвестным размером: «размер не известен · пойдёт на GPU 0» — без пина карта 0, с пином своя; "
          "тон спокойный: «влезет» не обещано")
    check(got["benchRetry"] == [["retry", "busy", True], ["failed", "bad", True], ["failed", "bad", True]],
          "строка ячейки, которую скаут перезапускает, говорит «перезапуск… · попытка 2» в busy-тоне; отказавшийся скаут и "
          "заметка без обещанного запуска — по-прежнему «не запустилась» (issue #162)")
    untold = "RAM not measured: gigaam <v3>"
    check(u["foot"] == u["foot8"] == u["footNone"] == ["", "", untold] and u["dashed"] == 0,
          "при выборе ячейки с неизвестным размером подписи под полосами GPU пустые, пунктирного блока нет. "
          "Без выбора подписи тоже пустые")
    # 1.3.671 — the whole row of a cell that works was tinted in the block of the model picked; the block left the page (the owner's choice Б,
    # 2026-11-08), and a cell's state is its row's look in the list beside the rack: its series' colour while it holds memory, dashed on its way or
    # planned, hollow while it stands.
    css = (ROOT / "static" / "css" / "machine.css").read_text(encoding="utf-8")
    ui = (ROOT / "static" / "css" / "ui.css").read_text(encoding="utf-8")
    check(".machine-model-launch" not in css and ".machine-model-dot" not in css and "--launch-state" not in css,
          "negative: правил строки блока выбранной модели (зелёная, янтарная, красная рамка, точка у порта) не осталось — блока нет")
    check(re.search(r"\.ui-lane-c--estimate > \.ui-lane-dot \{[^}]*dashed", ui) and re.search(r"\.is-idle > \.ui-lane-dot \{[^}]*border: 1\.5px solid var\(--ui-muted\)", ui),
          "состояние ячейки в списке у стойки — вид её строки: в пути и в плане — пунктирная точка, стоящая — полая")
    check(f["auto"] == [["ram", [], 30, 30], ["ram", [], 2, 2], ["none", [], 0, 70]],
          "раннер, что сам выбирает устройство: карта мала — в RAM; карт нет — в RAM; negative: и RAM мала — не влезет")
    fr = f["free"]
    check(fr[0] == ["free", [["1", 31.84]], 0, 31.84] and fr[1] == ["free", [["1", 27.84]], 0, 27.84],
          "Strata берёт свободное на своей карте за вычетом резерва (FreeVramStart): 31.84 ГБ, с резервом 4096 MiB — 27.84")
    check(f["padded"] == [["free", [["0", 20]], 0, 20], fr[1]],
          f"предпросмотр Strata для 00 и 01 вычитает резерв 4096 МиБ на выбранной карте (получено {f['padded']})")
    check(fr[2] == ["none", [], 0, 39.06], "negative: свободного меньше её порога — не влезет, и сколько ей нужно (39.06 ГБ)")
    check(fr[3][0] == "unknown" and fr[4][0] == "unknown" and fr[6][0] == "unknown",
          "negative: резерв не число, карта закрепления не существует, карта не сказала свободное — «не известно»")
    check(fr[5] == ["free", [["0", 24]], 0, 24], "без закрепления — карта 0, как её прочтёт сервер")
    fe = f["freeEvery"]
    check(fe[0] == ["free", [["0", 24], ["1", 31.84]], 0, 55.84] and fe[1] == fe[0],
          "Strata · DeepSeek берёт свободное КАЖДОЙ карты (everyCard): обе карты, 24 + 31.84 = 55.84 ГБ, и закрепление карты этого не меняет "
          "(владелец, 2026-11-03: «fits on GPU 0» у ячейки, что заняла обе)")
    check(fe[2][0] == "unknown" and fe[3][0] == "unknown",
          "negative: карта не сказала свободное — место не известно целиком; карт нет — не известно")
    check(fe[4] == ["free", [["1", 31.84]], 0, 31.84], "на машине с одной картой — эта одна")
    check(fe[5] == ["free", [["1", 31.84]], 0, 31.84] and fe[6][0] == "unknown",
          "план машины считает только выбранную карту 1. Если часть набора недоступна, план не оценивает запуск")
    fw = f["freeEveryWords"]
    check(fw == ["takes the free memory of every card · plus its share of RAM: not known before it runs", "fits on the cards", "takes its card's free memory", "fits on GPU 1", "fits on GPU 1"],
          "слова: «берёт свободную память всех карт» и «влезет на карты»; negative: однокарточная Strata — своей карты и «на GPU 1», "
          f"и на машине с одной картой — «на GPU 1»: {fw}")
    a = f["asks"]
    check(a[0] == ["card", [["0", 21.6]], 0, 21.6] and a[1] == ["cards", [["0", 21.6], ["1", 21.6]], 0, 43.2],
          "vLLM — свою долю каждой карты, что он берёт (её считает CardShare по строке vLLM): одна карта — «на GPU 0», две — «на карты»")
    check(a[2][0] == "none" and a[3][0] == "none",
          "negative: доля больше свободного на карте, или веса не влезают в долю (weightsOver), — не запустится")
    check(a[4] == ["unknown", [], 0, None] and a[5][0] == "unknown",
          "negative: карт для доли нет (закрепление на несуществующей), карта не сказала свободное — «не известно»")
    check(f["ram"] == [["ram", [], 2.8, 2.8], ["none", [], 0, 60], ["unknown", [], 0, 2.8]],
          "сборка на CPU — в RAM, пока хватает свободной; negative: не хватает — не влезет; RAM не сказала, сколько занято, — не известно")
    check([x[0] for x in f["none"]] == ["unknown"] * 3,
          "negative: раннер без способа (ячейка движка, команда) и неизвестный способ — «место не известно»")
    dc = got["defaultCard"]
    check(dc["pin"] == [["1", "1"], ["", "0"], ["", "0"], ["", ""], ["0", "0"], ["1", "1"]],
          f"CardPin.pin — карта, закреплённая словами (CUDA_VISIBLE_DEVICES), «» без закрепа; negative: card() по-прежнему говорит «0» там, "
          f"куда ляжет незакреплённый старт (получено {dc['pin']})")
    check(dc["launch"] == ["free", [["1", 31.2]]] and dc["kept"] == ["free", [["0", 23.2]]] and dc["pinned"] == ["free", [["0", 23.2]]],
          f"issue #100: сборка Basalt без закрепа ложится на карту с наибольшим запасом — GPU 1, бюджет кэша ≈31.2 ГБ, а не GPU 0 с 0.6 ГБ остатка; "
          f"negative: ячейка, которая уже есть, — где её закреп (без него — карта 0, туда и пойдёт её старт); закреп сборки на GPU 0 — её, не трогается "
          f"(получено {dc['launch']}, {dc['kept']}, {dc['pinned']})")
    check(dc["ranBefore"] == ["free", [["0", 23.2]]] and dc["ranFull"] == ["free", [["1", 31.2]]] and dc["noneFits"] == ["none", []],
          f"issue #100: где ячейка того же файла на этой машине закреплена — туда, пока там влезает; не влезает там — где больше запаса; "
          f"negative: не влезает никуда — «не влезет», карта не выдумана (получено {dc['ranBefore']}, {dc['ranFull']}, {dc['noneFits']})")
    check(dc["card"] == [["card", [["1", 10]]], ["card", [["0", 10]]], ["card", [["1", 30]]], ["none", []]],
          f"issue #100: однокарточный раннер с размером — сборка на карте, где влезает с наибольшим запасом; negative: стоящая ячейка — на своей, "
          f"без запаса нигде — «не влезет» (получено {dc['card']})")
    mp = dc["map"]
    check(mp["ghost"] == [[], ["__launch__"], []]
          and mp["ramFoot"] == "Shockem/Qwen3.8 · IQ3_XXS also keeps weights in RAM. Process usage is measured after launch"
          and mp["planWords"] == "Process RAM usage is measured after launch · changes ENV=CUDA_VISIBLE_DEVICES=1",
          f"issue #100: пунктир выбранной сборки — на GPU 1; её доля в RAM ничем не взвешена — полоса RAM говорит это словами, и строка плана тоже "
          f"(получено {mp})")
    check(mp["plainFoot"] == "" and mp["plainWords"] == "changes ENV=CUDA_VISIBLE_DEVICES=1",
          "negative (issue #100): ячейка без доли в RAM — у полосы RAM нет этих слов, у строки плана — тоже")
    check(mp["weighed"] == [True, False, False],
          f"не взвешена доля RAM только у раннера, что держит её сам (keepsRam); negative: vLLM с CPU_OFFLOAD_GB — взвешена и нарисована, "
          f"сборка без доли — нечего говорить (получено {mp['weighed']})")
    fc = got["facts"]
    check(fc["free"] == {"how": "free", "bytes": 5, "source": "files", "keepsRam": True,
                         "fields": {"ENV": "A=1", "DEVICE": "CUDA1", "FIT_TARGET": "2048", "TENSOR_SPLIT": "3,1", "FIT": "1",
                                    "N_GPU_LAYERS": "auto", "N_CPU_MOE": "2", "CPU_MOE": "0", "KV_OFFLOAD": "1", "CPU_OFFLOAD_GB": "", "STRATA_DEVICES": ""},
                         "mode": "layer", "model": None, "split": None, "floorMiB": 6144, "reserve": "4096", "asks": [], "share": None, "over": False, "ridesGb": 0,
                         "speed": None, "orRam": False, "oneCard": False, "everyCard": False, "family": "", "cpuOk": False, "gpuOk": True, "onCard": "card", "parallel": False, "asksFor": None,
                         "pickCard": False, "file": "", "ramPlan": None, "fileSide": False},
          "что строитель берёт из конфига ячейки и строки реестра: поля способа так, как их покажет форма (флажок KV_OFFLOAD не сказан — "
          "включён), порог и резерв Strata по имени поля из реестра; модели не дали — не известна")
    check(fc["fileSide"] == [True, False, False, False, False],
          "файловая сторона — по роли пакета «эксперты в ОЗУ, ГиБ» (бюджет), а не по имени движка; negative: строка без роли, с ролью без поля, "
          "с другой ролью про экспертов (слои llama.cpp) и пустая — без неё")
    check(fc["planned"] == ["runner", "files", True] and fc["vllm"] == {"gb": 44.2, "source": "runner", "asks": [["0", 22630.4], ["1", 22630.4]], "over": True},
          "размер — «столько берёт раннер», когда это его замер или доля карт vLLM; иначе — файлы")
    check(fc["bare"]["how"] == "" and fc["bare"]["bytes"] is None and fc["bare"]["asks"] == [] and fc["bare"]["model"] is None,
          "negative: строитель ничего не сказал — ни способа, ни размера, ни модели, а не нули")
    sh = got["share"]
    shared = lambda short, weights=1.1: {"pct": 90, "weightsGb": weights, "short": short}
    check(sh["named"] == {**shared(""), "field": "FRACTION"}, "the place carries the package's share field")
    check(sh["fits"] == shared("") and sh["room"] == shared("room") and sh["over"] == shared("over") and sh["ram"] == shared("ram")
          and sh["unweighed"] == shared("", None) and sh["notVllm"] is None and sh["facts"] == {"util": 0.85, "weightsGb": 1.1},
          "issue #147: место vLLM говорит, что его число — доля карты (90% при GPU_MEMORY_UTILIZATION 0.9), сколько бы ни весила модель, "
          "и сколько весит сама модель (1.1 ГБ; не сказано — неизвестно, а не ноль), а где не помещается — почему: на картах нет столько "
          "свободного, модель с кэшем не помещается в долю, в RAM нет места весам, что он там оставляет; negative: у движка, что берёт "
          f"столько, сколько весит модель, доли нет (получено {sh})")
    check(fc["asksWeights"] == [["0", 22630.4, 15360], ["1", 22630.4, 15360]],
          "vLLM: веса чекпойнта (30 ГБ) поровну на две карты тензорного параллелизма, остаток доли — его кэш")
    sf = got["shareFacts"]
    check(sf["share"] == {"util": 0.5, "weightsGb": 2, "engine": "Sharer",
                          "fields": {"share": "MEM_FRACTION", "cards": "TP_SIZE", "offload": "OFFLOAD_GIB", "context": "", "cache": ""}}
          and sf["offload"] == "7.5",
          f"issue #417: доля карты — у движка по правилу его строки, не по id: факты несут, чей это движок и какие поля говорят его смыслы, "
          f"а поле весов в ОЗУ читается под своим именем (получено {sf})")
    check(sf["extra"] == [["OFFLOAD_GIB"], [], []],
          f"negative (issue #417): своё поле весов в ОЗУ добавляет к полям места только движок с долей, чья строка его несёт; движок без "
          f"такого поля и ячейка без доли лишнего поля не дают (получено {sf['extra']})")

    print("точный расчёт (1.3.635):")
    ex = got["exact"]
    check(ex["facts"] == ["plan", "plan", 62.48, [39.6, 22.88]] and ex["layers"] == 80,
          "llama.cpp с моделью из библиотеки — способ «план»: весит целиком — 39.6 ГБ весов и 22.88 кэша и буферов (131072 токена q8_0 "
          "на 80 слоях — 21.25, буферы 1.63) = 62.48 ГБ, «с кэшем»")
    check(ex["spill"] == {"verdict": "spill", "cards": [["0", 22.87, 14.36, 8.52], ["1", 30.48, 19.31, 11.17]], "ram": [9.13, 5.94, 3.19],
                          "need": 62.47},
          "план окна ячейки по свободному сейчас: карты от последней до поля --fit-target — 29 и 39 слоёв, каждая с весами, кэшем своих "
          "слоёв и половиной буферов; 12 первых слоёв в RAM — 5.94 весов и 3.19 кэша")
    check(ex["fits"] == {"verdict": "cards", "cards": [["0", 17.92, 16.83, 1.09], ["1", 23.96, 22.77, 1.19]], "ram": [0, 0, 0], "need": 41.89},
          "с контекстом 4096 — влезает: слои по свободному месту 34 и 46, в RAM ничего")
    check(ex["held999"]["verdict"] == "none" and ex["held999"]["cards"] == [] and ex["held999small"] == ex["fits"],
          "N_GPU_LAYERS=999 — все 80 слоёв на картах, без подгонки: со 131072 токенами первой карте не хватит — «не влезет», пунктира нет; "
          "с 4096 — влезает (у оценки по размеру это было «место не известно»)")
    check(ex["kvRam"] == {"verdict": "kvRam", "cards": [["0", 17.64, 16.83, 0.81], ["1", 23.58, 22.77, 0.81]], "ram": [21.25, 0, 21.25],
                          "need": 62.47},
          "KV_OFFLOAD выключен — слои на картах с буферами, весь кэш в RAM: «кэш уйдёт в RAM»")
    check(ex["ramShort"]["verdict"] == "none" and ex["noCard"]["verdict"] == "none",
          "negative: RAM меньше, чем уйдёт в неё, или машина без карт не вмещает 62 ГБ в RAM — «не влезет»")
    check(ex["noCardSmall"] == {"verdict": "ram", "cards": [], "ram": [41.89, 39.6, 2.29], "need": 41.89},
          "машина без карт — llama.cpp на CPU: в RAM веса и кэш порознь")
    check(ex["device"] == {"verdict": "spill", "cards": [["1", 30.82, 28.71, 2.11]], "ram": [11.07, 10.89, 0.18], "need": 41.89},
          "DEVICE=CUDA1 — план по одной второй карте: 58 слоёв с буферами целиком, 22 в RAM")
    check(ex["silentCard"]["verdict"] == "unknown" and ex["moe"]["verdict"] == "unknown",
          "negative: карта не сказала занятость, эксперты отправлены на CPU руками — «место не известно», не план наугад")
    check(ex["noBatch"] == ["spread", "files", 39.6, None], "#679: неизвестный итог не превращается в ноль байт")
    check(ex["unknownModel"] == ["spread", "files", 39.6, None] and ex["headless"] == ["spread", "files", 7, None]
          and ex["noModels"] == ["spread", "files", 39.6, None],
          "negative: модели нет в библиотеке, у строки нет заголовка или строитель не дал библиотеку — оценка по размеру файлов, «без "
          "кэша», а не «с кэшем» с нулём кэша")
    check(ex["projector"] == ["plan", "plan", 63.68, [40.8, 22.88]],
          "проектор ячейки — тоже её веса: 39.6 + 1.2 ГБ, как считает форма")
    check(ex["cpu"] == ["ram", "plan", 41.89, [39.6, 2.29]] and ex["cpuPlaced"] == ex["noCardSmall"],
          "сборка на CPU с известной моделью — в RAM целиком, веса и кэш порознь")
    check(ex["asks"]["cards"] == [["0", 22.1, 15, 7.1], ["1", 22.1, 15, 7.1]], "vLLM — на каждой карте его доля: 15 ГБ весов и 7.1 кэша")

    print("сборка на значениях на стенде (#651, шаг 5):")
    ov = got["onValues"]
    check(ov["words"] == ov["asFields"] == ["plan", "plan", 41.89, [39.6, 2.29]] and ov["placed"] == ov["placedFields"],
          f"сборка на значениях весит по словам своих значений — окно 4096, q8_0, один слот, пакеты 1024/512 — как сборка с такими полями; "
          f"negative: поля, что оставил ей перенос (131072, f16, три слота, пакет 256), не читаются (получено {ov['words']}, {ov['placed']})")
    check(ov["moved"] == ov["movedFields"] == ["plan", "plan", 62.48, [39.6, 22.88]],
          f"роль окна перешла к другому алиасу — стенд читает слово, что контроллер кладёт за новым держателем: 131072 токена (получено {ov['moved']})")
    check(ov["kvRam"] == ov["kvRamFields"] and ov["kvRam"]["verdict"] == "kvRam",
          f"значение «кэш на картах» выключено — кэш уходит в RAM, хотя поле переноса KV_OFFLOAD=1 (получено {ov['kvRam']})")
    check(ov["draft"] == ov["draftFields"] == ["plan", "plan", 43.17, [40.88, 2.29]],
          f"тип черновика из значений — draft-mtp: черновик грузится и весит; файл — своё поле сборки. Слово none в значениях выключает "
          f"черновик, хотя поле переноса SPEC_TYPE=draft-mtp (случай words выше) (получено {ov['draft']})")
    check(ov["fields"] == ov["fieldsBare"] == ["plan", "plan", 62.48, [39.6, 22.88]],
          "negative: сборка на полях с той же строкой реестра читает свои поля, как и без неё")
    check(ov["device"] == ov["deviceFields"],
          f"negative: поле места DEVICE — не роль, сборка на значениях держит его своим (получено {ov['device']})")
    print("черновик спекуляции в точном расчёте (2026-11-07):")
    dr = got["draft"]
    check(dr["plain"] == ["plan", "plan", 41.89, [39.6, 2.29]] and dr["told"] == ["plan", "plan", 43.17, [40.88, 2.29]],
          "positive (дефект): голова MTP 1.28 ГБ — в весе ячейки (41.89 → 43.17) и в её весах (39.6 → 40.88), кэш тот же")
    pd, pp = dr["placed"], dr["placedPlain"]
    diffs = [round(a[1] - b[1], 2) for a, b in zip(pd["cards"], pp["cards"])]
    check(pd["verdict"] == pp["verdict"] == "cards" and abs(sum(diffs) - 1.28) < 0.02 and all(d > 0 for d in diffs)
          and abs(diffs[0] / diffs[1] - (23.75 - 17.92) / (32607 / 1024 - 0.25 - 23.96)) < 0.05
          and all(abs((a[2] - b[2]) - d) < 0.015 for a, b, d in zip(pd["cards"], pp["cards"], diffs))
          and [a[3] for a in pd["cards"]] == [b[3] for b in pp["cards"]]
          and round(pd["need"] - pp["need"], 2) == 1.28,
          f"черновик на картах — поверх модели, по месту, что на каждой осталось (+{diffs}), он — веса; влезает (got {pd['cards']} против {pp['cards']})")
    check(dr["ram"]["cards"] == pp["cards"] and dr["ram"]["ram"] == [1.28, 1.28, 0] and dr["ram"]["need"] == 43.17,
          "SPEC_DRAFT_N_GPU_LAYERS 0 — карты те же, черновик в RAM (его веса)")
    check(dr["none"] == dr["plain"] and dr["ngram"] == dr["plain"],
          "negative: SPEC_TYPE none и ngram-* — черновик не грузится и не весит")
    check(dr["unsized"] == dr["plain"] and dr["byDefault"] == dr["plain"],
          "черновика нет в библиотеке — в сумме его нет (сказано словами ниже); negative: умолчание контроллера за пустым полем — не черновик ячейки")
    check(dr["cpu"] == {"verdict": "ram", "cards": [], "ram": [43.17, 40.88, 2.29], "need": 43.17}
          and dr["cpuPlain"] == {"verdict": "ram", "cards": [], "ram": [41.89, 39.6, 2.29], "need": 41.89},
          "сборка на CPU — черновик с ней в RAM, среди весов")
    check(dr["words"] == ["≈43.2 GiB with the cache · the draft's own cache is not counted",
                          "≈41.9 GiB with the cache · the draft's size is not known", "≈41.9 GiB with the cache", "≈41.9 GiB with the cache"],
          f"размер говорит, что собственный кэш черновика не посчитан, а черновика не из библиотеки — что его размер не известен; "
          f"negative: без черновика — как было (got {dr['words']})")
    eg = got["exactGhost"]
    title = "Hermes · ≈22.9 GiB · part 1 of 3 · layers 12–40 · weights ≈14.4 GiB · cache and buffers ≈8.5 GiB"
    check(eg["spill"][0] == [["estimate", 14699.52, "would go here Hermes", "≈14.4 GiB", title],
                             ["estimate-cache", 8720, "cache Hermes", "≈8.5 GiB", title]]
          and [b[0] for b in eg["spill"][2]] == ["estimate", "estimate-cache"] and eg["spill"][2][0][3] == "≈5.9 GiB",
          "пунктир на карте — два блока: веса и бледнее «кэш Hermes» (ячейка названа, как её называет доска, без порта), в подсказке какая он часть, "
          "какие слои и сколько чего на этой карте; в RAM — так же")
    check('class="ui-lane-blk ui-lane-blk--estimate ui-lane-blk--s1"' in eg["html"]
          and 'class="ui-lane-blk ui-lane-blk--estimate-cache ui-lane-blk--s1"' in eg["html"],
          "issue #185: пунктир на полосе — не только оценка: он в цвете той сборки, которой станет (одна ячейка на машине — первый цвет), "
          "и веса, и бледный кэш — оба в нём")
    check([[b[0] for b in lane] for lane in eg["kvRam"]] == [["estimate", "estimate-cache"], ["estimate", "estimate-cache"], ["estimate-cache"]],
          "кэш в RAM — на полосе RAM только бледный блок кэша; negative: блока весов нулевой ширины нет")
    check([[b[0] for b in lane] for lane in eg["byFiles"]] == [["estimate"], ["estimate"], []] and "without the cache" in eg["byFiles"][0][0][4],
          "negative: оценка по размеру файлов — один блок на карту, без бледного: кэш никто не считал, и подсказка это говорит")
    check(eg["words"] == ["≈62.5 GiB with the cache", "9.1 GiB goes to RAM", "9.1 GiB goes to RAM"]
          and eg["kvRamWords"] == "its cache goes to RAM",
          "слова: «≈62.5 ГБ с кэшем», «9.1 ГБ уйдёт в RAM»; кэш в RAM — «кэш уйдёт в RAM»")

    print("ячейки в списке моделей (скамейки нет с Н1, 2026-11-02; её правила и слова здесь):")
    bn = got["bench"]
    check(bn["standing"] == ["c22009", "c22020", "c22014", "c22026", "c22018", "c22023", "c22030", "c22005"],
          "стоящие — крупные первыми по тому, что взяли бы сейчас (70.7, 39.6, 31.84 свободных у Strata, 31, 3, 0.3); без размера — в "
          "конце, в порядке, в каком их создали (c22030 раньше c22005), а не по номеру; negative: работающие и те, что в пути, — не среди стоящих")
    check(bn["coming"] == ["c22017", "c22012"],
          "в пути — в порядке создания; negative: не по номеру и не по имени (c22017 создана первой); negative (issue #124): "
          "останавливаемая c22011 — не в пути, её память ещё её")
    check(bn["order"] == ["c22001", "c22011", "c22017", "c22012", "c22009", "c22020", "c22014", "c22026", "c22018", "c22023", "c22030", "c22005"],
          "1.3.659 (владелец, 2026-10-26: «запущенные ячейки — что убираются отсюда? не надо их убирать, надо показывать, и что они "
          "грузятся или запущены»): правило говорит о каждой ячейке машины — сначала работающие (и останавливаемая, пока её память "
          "не освобождена, issue #124), потом те, что в пути, потом стоящие; negative: запущенная из него не уходит")
    check(bn["groups"] == ["holds", "holds", "holds", "coming", "coming", "coming", "coming", "holds", "bench", "bench", "bench", "bench"],
          "где ячейка на странице: держит память (работает, прогревается, сломана, останавливается — пока машина не освободила её "
          "память, issue #124) — на полосах; в пути (копия, старт, загрузка, поиск файла) — под ними; остальное — только в списке")
    check(bn["fill"] == [50], "issue #39: the downloading model's row carries the copy's share (4 of 8 GiB = 50)");
    check('is-filling' in bn["fillHtml"] and '--fill: 50%' in bn["fillHtml"],
          "issue #39: the legend renders the share as a colour fill up to 50% of the row");
    check(bn["every"] == ["c22001", "c22011", "c22017", "c22012", "c22009", "c22020", "c22014", "c22026", "c22018", "c22023", "c22030", "c22005"],
          "каждая ячейка машины — один раз: на полосах (и останавливаемая), в пути, стоящие")
    html = bn["html"]
    # The column draws only running, coming and the picked model's stopped configurations (issue #22). What a cell's row says opened — its size,
    # verdict, context — is pinned on every cell's open part (bpanels), not only the ones the column happens to draw.
    panels = got["bpanels"]
    check('data-t="machine-map-group" data-t-id="picked-configs"><span>Stopped assemblies · 1</span>' in html
          and '<strong class="ui-legend-name">lmstudio-community/Hermes-4-70B-GGUF · llama.cpp</strong>' in html
          and 'data-t="machine-map-group" data-t-id="picked-configs"' not in bn["noPick"] and "machine-chosen" not in html + bn["noPick"]
          and '<span class="machine-models-hint">pick a model</span>' in html,
          "Models выбирает, список у стойки показывает остановленные готовые конфигурации выбранной модели своей группой (issue #5, issue #22), "
          "и строка называет модель так, как она лежит в хранилище, и движок (issue #157); negative: ничего не выбрано — такой группы нет; "
          "блока выбранной модели нет совсем")
    running = launch_of(html, "c22001")
    check('<span class="machine-bench-size" data-machine-bench-size="c22001">0.6 GiB in RAM</span>' in running
          and '<span class="machine-bench-fit machine-bench-fit--good" data-machine-bench-fit="c22001" data-t-state="running">running</span>' in running,
          "работающая — что держит сейчас и «работает» зелёным; negative: не «влезет на карты» — она уже там")
    check('data-machine-bench-size="c22017">size not known</span>'
          '<span class="machine-bench-fit machine-bench-fit--busy" data-machine-bench-fit="c22017" data-t-state="downloading">'
          'voice.safetensors · 4.0/8.0 GiB · 50%</span>' in html
          and 'data-machine-bench-fit="c22012" data-t-state="starting">starting</span>' in html
          and 'data-machine-bench-fit="c22011" data-t-state="stopping">stopping…</span>' in html
          and html.count("machine-bench-fit--busy") == 3,
          "в пути — жёлтым, что делает: копирует модель (файл и цифры копии), запускается, останавливается; те же слова, что у фишки «в пути»")
    ld = bn["load"]
    check(ld == {"warming": "loading its weights · 12.0/42.0 GiB · 29% · 480 MB/s · ~2 min left",
                 "starting": "starting · 3.0 GiB · 1.0 GiB/s", "still": "starting", "resolving": "starting"},
          "1.3.662: грузит веса — сколько из всей модели, доля, скорость, остаток (как копия); старт, чей процесс уже читает, — "
          "сколько и как быстро; negative: старт без замера — только слово")
    wv = bn["verdicts"]
    check(wv == [[{"tone": "busy", "words": "loading its weights", "state": "warming"}, "8.0 GiB on the cards · RAM not measured"],
                 [{"tone": "bad", "words": "its process runs, its engine does not answer", "state": "broken"}, "4.0 GiB on the cards · RAM not measured"],
                 [{"tone": "good", "words": "running", "state": "running"}, "memory not measured"]],
          "держит память: грузит веса — жёлтым, сломана — красным, работает — зелёным; что держит — по картам, и что скаут не сказал её RAM — "
          "сказано рядом, а не молчанием (#175); не измерено — так и сказано")
    hw = bn["htmlWs"]
    hermes = hw.split('data-machine-config-row="c22020"')[1].split("</div>")[0]
    check('<div class="ui-legend-item" data-legend-key="cfg:c22020" data-machine-config-row="c22020">' in hw
          and 'data-machine-more="c22020"' not in hw and "aria-expanded" not in hermes
          and "machine-config-hash" not in hw and "machine-config-delete" not in hw
          and "machine-more-id" not in hermes and "machine-bench-size" not in hermes
          and "machine-bench-fit" not in hermes and "machine-model-set" not in hermes
          and 'data-t="machine-model-start"' not in hermes and "machine-model-note" not in hermes,
          "остановленная сборка выбранной модели (issue #5, #69): строка компактная, как у запущенных, — без раскрытой части и ▴; "
          "хэш и лет-го переехали в окно слева (issue #68); negative: модели/раннера/кванта/размера, вердикта, настроек, заметки и Start нет в строке")
    check('<b class="machine-model-name">Hermes-4-70B-GGUF</b><small class="machine-model-repo" data-t="machine-model-repo" data-t-id="Hermes-4-70B-GGUF" '
          'title="lmstudio-community/Hermes-4-70B-GGUF">lmstudio-community/<wbr>Hermes-4-70B-GGUF</small>' in html,
          "под именем модели мелко — репозиторий на HF (владелец, 2026-10-27), как был под именем на карточке")
    check('data-t="machine-model-repo" data-t-id="Strata-Kimi" title="a&amp;b/&lt;c&gt;">a&amp;b/<wbr>&lt;c&gt;</small>' in bn["strataWs"]
          and bn["strataWindow"].count('data-t="machine-model-ctx" data-t-id="c22014" data-t-state="set"') == 1
          and 'data-t="machine-model-ctx" data-t-id="c22014"' not in bn["strataWs"]
          and bn["htmlWs"].count('data-t="machine-model-ctx" data-t-id="c22014"') == 0,
          "репозиторий экранирован по частям, перенос — после «/» автора (<wbr>), без пробелов по краям; контекст ячейки — в окне, "
          "компактная строка сборки его не дублирует (issue #69); negative: у ячейки, чей путь "
          "репозитория не называет, строки нет — автор не угадан, и пустой строки тоже нет; "
          "negative: ячейка модели, которая не выбрана, на странице не нарисована — блок рисует только выбранную")
    check('<strong class="machine-model-cell-name">lmstudio-community/Hermes-4-70B-GGUF</strong>' in bn["hermesWindow"]
          and '<span class="machine-model-runner">llama.cpp</span><span class="machine-model-quant"></span><span class="machine-model-ctx" data-t="machine-model-ctx" '
          'data-t-id="c22020" data-t-state="both" title="Context set: 32,768 tokens · the model is trained for 131,072">⟦context-window⟧ 32.8k / ⟦trained⟧ 131k</span>' in bn["hermesWindow"]
          and "machine-model-cell-name" not in hermes and "machine-model-ctx" not in hermes,
          "1.3.648 (владелец, 2026-10-26): рядом с раннером — заданный контекст и самый большой, на каком модель обучена, "
          "словами строки ячейки (CellContext): 🪟 задан / 🎓 обучена, числа целиком в подсказке. Имя модели — подпись хранилища "
          "(производитель/модель, issue #16); квант — в своём span, здесь его нет, и он не выдуман; всё это — в окне ячейки, "
          "компактная строка сборки не дублирует (issue #69)")
    check('class="machine-model-ctx over" data-t="machine-model-ctx" data-t-id="c22009" data-t-state="over" '
          'title="Context set: 196,608 tokens · the model is trained for 131,072 · past its training">'
          '⟦context-window⟧ 197k / ⟦trained⟧ 131k</span>' in panels,
          "окно больше обучения — предупреждением, как в строке; обучение не известно (Strata) — только заданное")
    check(not any(f'data-t="machine-model-ctx" data-t-id="{p}"' in panels for p in ("c22018", "c22005", "c22030", "c22026", "c22023")),
          "negative: у речи, у ячейки движка без чисел, у ячейки без модели и где контекст не сказан — строки контекста нет, "
          "а не «0» и не прочерк")
    check('data-t-state="spill">18.9 GiB goes to RAM</span>' in panels and 'machine-bench-fit--idle" data-machine-bench-fit="c22009"' in panels,
          "не влезает на карты — сколько уйдёт в RAM, спокойным тоном: это не отказ")
    check('machine-bench-fit--busy" data-machine-bench-fit="c22026" data-t-state="none">won&#39;t fit now</span>' in panels
          and "≈31.0 GiB, what its runner takes" in panels,
          "раннер со своим замером — «столько берёт раннер»; на свою карту не влезает — «сейчас не влезет» жёлтым")
    check("takes its card&#39;s free memory · plus its share of RAM: not known before it runs" in bn["strata"]
          and 'data-t-state="free">fits on GPU 1</span>' not in bn["strata"],
          "Strata: размер — берёт свободное своей карты, и сказано, что её доля RAM здесь не учтена; negative (issue #50): вердикт «влезет на GPU 1» — в окне ячейки, не в строке")
    check('machine-bench-fit--bad" data-machine-bench-fit="c22018" data-t-state="failed" title="exit 1: CUDA out of &lt;memory&gt;">failed to start</span>' in panels,
          "не запустилась — красным, причина в подсказке (экранирована); negative: не «влезет», хоть по размеру и влезла бы")
    check('<span class="machine-bench-size" data-machine-bench-size="c22030"></span><span class="machine-bench-fit machine-bench-fit--idle" data-machine-bench-fit="c22030" data-t-state="reserved">no model yet — choose it in the assembly window</span>' in panels
          and 'data-machine-more="c22030"' in panels,
          "сборка без модели — «без модели», без размера; negative: не «место не известно»")
    check('<span class="machine-bench-size" data-machine-bench-size="c22005">size not known</span><span class="machine-bench-fit machine-bench-fit--idle" data-machine-bench-fit="c22005" data-t-state="unknown">place not known</span>' in panels
          and 'data-machine-more="c22005"' in panels and '<strong class="machine-model-cell-name">ollama-qwen · ⟦text⟧ LLM</strong><span class="machine-model-runner">Ollama</span>' in panels,
          "сборка движка — размер и место не известны, так и сказано; negative: работа не из словаря («nonsense») не названа")
    check(bn["sizes"] == ["≈39.6 GiB by file size, without the cache", "takes its card's free memory · plus its share of RAM: not known before it runs",
                          "≈31.0 GiB, what its runner takes", "size not known"],
          "что весит — словами: по файлам, своё правило Strata, замер раннера, не известно")
    check(bn["models"] == [["Hermes-4-70B-GGUF", 1, "llm"], ["Strata-Kimi", 1, "llm"]]
          and sorted({jobs for _, jobs in bn["cellJobs"]}) == ["", "asr", "embed", "llm", "llm nonsense", "tts"],
          "у машины ячейки шести работ, а в списке моделей — две модели, обе языковые: модели остальных ячеек библиотека не называет")
    check(bn["jobs"] == [{"job": "llm", "count": 2}]
          and '<div class="machine-models-jobs" role="group" aria-label="Work">' in html
          and '<button type="button" class="ui-pill" aria-pressed="false" data-machine-job="llm" data-t="machine-models-job" data-t-id="llm">⟦text⟧ LLM <span class="ui-count">2</span></button>' in html
          and 'data-machine-job="tts"' not in html and 'data-machine-job="embed"' not in html,
          "issue #103: фильтр по работе над списком считает модели списка, как «All» рядом, — две языковые модели, а не шесть ячеек; "
          "negative: работы ячеек, чьих моделей в списке нет (эмбеддинг c22001, голос c22017), — не пилюли: нажатая, она оставила бы список пустым")
    tts = bn["ttsWs"]
    check('aria-pressed="true" data-machine-job=' not in tts
          and '<div class="ui-legend-item" data-legend-key="cfg:c22020" data-machine-config-row="c22020">' in tts
          and 'data-machine-pick="c22001"' in tts and 'data-machine-pick="c22017"' in tts,
          "выбрана работа «текст → речь», которой не делает ни одна модель списка, — ничего не сужено и не нажато; negative: список у стойки "
          "по работе не сужается — в нём то, что на стойке (запущенные и запускающиеся), и компактные сборки выбранной модели (issue #69)")
    check('aria-pressed="true" data-machine-job=' not in bn["stale"] and bn["stale"].count("data-machine-more=") == 5,
          "negative: выбрана работа, которой на машине нет (выбрали на другой машине), — ничего не сужено: снять выбор было бы нечем")
    check(bn["shown"] == ["llm", "", ""], "правило: работа стоит, пока её делает модель списка (issue #103); negative: работа одних ячеек, чужая и пустая — нет")
    check(bn["empty"].endswith('<p class="machine-models-empty">The library holds no models</p></section>')
          and 'data-t-state="empty"' in bn["empty"] and "data-machine-more" not in bn["empty"] and "machine-models-jobs" not in bn["empty"],
          "negative: ячеек на машине нет — ни строк ячеек, ни фильтров по работе")
    wk = bn["working"]
    check(wk.count("data-machine-more=") == 2 and 'data-t-state="models"' not in wk and 'data-t-state="running">running</span>' in wk
          and 'data-t-state="downloading">voice.safetensors · 4.0/8.0 GiB · 50%</span>' in wk,
          "defect-history (1.3.634–1.3.658): все ячейки работают или в пути — скамейка показывала «стоящих нет» и ни одной; теперь — их, "
          "с тем, что каждая делает")

    print("куда ляжет — пунктир на полосах:")
    g = got["ghost"]
    check(g["hermes"] == [[[16425.79, "≈16.0 GiB", "would go here lmstudio-community/Hermes-4-70B-GGUF",
                            "lmstudio-community/Hermes-4-70B-GGUF · ≈16.0 GiB · part 1 of 2 · llama.cpp · ≈39.6 GiB by file size, without the cache"]],
                          [[24124.61, "≈23.6 GiB", "would go here lmstudio-community/Hermes-4-70B-GGUF",
                            "lmstudio-community/Hermes-4-70B-GGUF · ≈23.6 GiB · part 2 of 2 · llama.cpp · ≈39.6 GiB by file size, without the cache"]], []],
          "выбрана стоящая — пунктир на картах, куда ляжет: доля каждой (первая карта занята на 2 ГБ — ей меньше); в подсказке — что весит "
          "и по чему; имя — подпись хранилища (производитель/модель, issue #16); negative: в RAM — ничего")
    check(g["spill"][2] == [[18.86, "≈18.9 GiB", "would go here Llama-3.3-70B", "Llama-3.3-70B · ≈18.9 GiB · part 3 of 3 · llama.cpp · ≈70.7 GiB by file size, without the cache"]]
          and g["spill"][0][0][1] == "≈21.0 GiB" and g["spill"][1][0][1] == "≈30.8 GiB",
          "не влезает на карты — пунктир заполняет их, остаток — пунктиром в RAM")
    check(g["strata"][0] == [] and g["strata"][1][0][:2] == [32607, "≈31.8 GiB"], "Strata — на своей карте, всё её свободное")
    check(g["none"] == [[], [], []] and g["running"] == [[], [], []] and g["reserved"] == [[], [], []],
          "negative: не влезет — пунктира нет нигде; выбрана работающая или ячейка без модели — тоже")
    check('class="ui-lane-blk ui-lane-blk--estimate ui-lane-blk--s3"' in g["lanesHtml"]
          and not re.search(r'class="ui-lane-(?:link|lead) ui-lane-c ui-lane-c--estimate[^"]*--s\d', g["lanesHtml"]),
          "issue #185: плановый кусок — в цвете той сборки, которой он станет на полосе (две ячейки держат память раньше неё — третий цвет); "
          "negative: нити между дорожками и их продолжение под полосой остаются акцентом плана — по ним видно, какой план выбран, "
          "а не чья это память")
    # Issue #163: the dashes of a chosen cell that only stands say where it would go; they are not a hold on the machine.
    free = got["ghost"]["free"]
    check(free["hermes"] == [["22.0 free", "22.0 GiB free now"], ["31.8 free", "31.8 GiB free now"], ["51.8 free", "51.8 GiB free now"]]
          and free["none"] == free["hermes"],
          f"defect-history (до 2.1.21, стенд): остановленная сборка, выбранная в списке, держала свою оценку занятой: дорожка пустой "
          f"карты читалась «≈8.2 left», и новая сборка не размещалась; теперь свобода — число машины, а пунктир остаётся подсказкой, "
          f"куда ляжет (получено {free['hermes']})")
    check(free["spill"][0] == free["hermes"][0] and free["spill"][2] == free["hermes"][2],
          "negative: пунктир залил обе карты и перелился в RAM — свобода всё равно своя: оценка перелившегося не отнимает то, что и так "
          "свободно (получено {0})".format(free["spill"]))

    print("три группы у стойки (issue #22): запущенные, запускающиеся, конфигурации выбранной модели:")
    bl = got["benchLegend"]
    check([row[0] for row in bl] == ["Qwen3-Embedding-0.6B", "gemma", "other processes", "voice-clone", "c22012"],
          "список: группа запущенных (ячейки по размеру — и останавливаемая gemma, пока её память не освобождена, issue #124 — потом чужие "
          "процессы), потом группа запускающихся в порядке создания; ячейка без имени названа своим именем (cellId), а не портом")
    check(got["benchLegendShape"] == [["caption", "running", "", "Running"], ["row", "c22001"], ["row", "c22011"], ["row", "other processes"],
                                      ["caption", "coming", "", "Starting"], ["row", "c22017"], ["row", "c22012"]],
          "две подписи групп — запущенные и запускающиеся; negative (issue #22): стоящих, сломанной и ячейки без модели нет (модель не выбрана), "
          "ни «· its cells», ни «Outside the library»; negative (issue #124): останавливаемая — не под «Starting»")
    check([bl[1][3]] + [row[3] for row in bl[3:]] == ["stopping…", "voice.safetensors · 4.0/8.0 GiB · 50%", "starting"],
          "что делает: останавливается, запускается, копирует модель (файл и цифры копии) — те же слова, что у строки ячейки (1.3.657)")
    check(all(row[1] == "" and row[2] == "no place yet" for row in [bl[1]] + bl[3:]),
          "negative: ячейке в пути ещё негде лечь — место названо словами, цифра не выдумана; останавливаемой, чью память никто не "
          "замерил, — тоже: ни цифры её посадки вместо замера (issue #124)")
    check([row[4] for row in bl] == ["machine-map-legend", "machine-map-legend", "machine-map-legend-other", "machine-map-legend", "machine-map-legend"]
          and [row[5] for row in bl] == ["c22001", "c22011", "other processes", "c22017", "c22012"]
          and "machine-map-coming" not in got["html"] and "machine-map-unplaced" not in got["html"],
          "строка списка — единственный выбор на странице, и по нему блок наверху показывает модель; negative: отдельных строк «в пути» "
          "и «не замерено» больше нет — ячейка названа один раз")

    print("части сборки в блоке — у каждой ячейки (узлы блока говорят всё; строка у стойки компактна, issue #50):")
    bp = got["bpanels"]
    stood = launch_of(bp, "c22020")
    bstops = got["bRowStops"]
    check('data-machine-bench-size="c22020">≈39.6 GiB by file size, without the cache</span>' in stood and '>fits on the cards</span>' in stood
          and 'data-cell-window-open' not in stood
          and "data-node-cell-play" not in stood and "machine-model-start" not in stood and "machine-model-stop" not in stood and bstops["c22020"] == "",
          "выбрана стоящая: что весит и куда ляжет; negative (issue #87): «Запустить» в окне нет — её запуск у тумблера питания, "
          "а строка стоящей ячейки «Остановить» не рисует")
    reserved = launch_of(bp, "c22030")
    check("machine-model-start" not in reserved and "data-node-cell-play" not in reserved and "no model yet — choose it in the assembly window" in reserved,
          "negative: ячейка без модели — никакой кнопки запуска в окне; строка говорит, где выбрать модель")
    failed = launch_of(bp, "c22018")
    check("machine-bench-fit--bad" in failed and '<span class="machine-pick-words">exit 1: CUDA out of &lt;memory&gt;</span>' in failed
          and "machine-model-start" not in failed,
          "не запустилась — красные слова, причина целиком в последней строке; запуск ещё раз — у тумблера (issue #87), не в окне")
    coming = launch_of(bp, "c22017")
    check("machine-bench-fit--busy" in coming and "voice.safetensors · 4.0/8.0 GiB · 50%" in coming and "machine-model-stop" not in coming
          and 'title="Not running" data-t="machine-model-stop" data-t-id="c22017" disabled>Stop</button>' in bstops["c22017"],
          "в пути — жёлтые слова с тем, что делает; «Остановить» строки — закрыта, раз строитель её не дал; в окне кнопки нет")
    sb = got["bsubs"]
    check(sb["c22011"].endswith("stopping…") and sb["c22012"].endswith("starting") and sb["c22023"] == "≈0.3 GiB by file size, without the cache · in RAM"
          and sb["c22014"] == "takes its card's free memory · plus its share of RAM: not known before it runs · fits on GPU 1"
          and sb["c22030"] == "no model yet — choose it in the assembly window" and sb["c22005"] == "size not known · place not known",
          "вторая строка ряда — теми же словами, что фишка «в пути»")

    print("раскрытая строка компактна (issue #50): настройки, заметка, вердикт и Start живут в окне ячейки:")
    dd = got["dedupe"]
    typeof_gone = lambda gone: gone == ["undefined", "undefined", "undefined"]
    check('<span class="machine-model-set" title="batch 1024">batch 1024</span>' in dd["window"]
          and 'data-machine-bench-fit="c22060" data-t-state="card">fits on GPU 0</span>' in dd["window"]
          and 'data-t="machine-model-start"' not in dd["window"] and "data-node-cell-play" not in dd["window"]
          and "⟦note⟧ signed by the owner" in dd["window"]
          and "machine-config-hash" not in dd["window"] and 'data-t="machine-config-delete"' not in dd["window"]
          and typeof_gone(got["gone"]),
          "узлы блока говорят о сборке всё: настройки (batch), вердикт размещения и заметку владельца; negative (issue #104): «×» "
          "рядом с номером больше нет — «Удалить» в ⋯ пути; (issue #87, #110): ни Start среди них — питание только тумблером, ни хэша сборки")
    ids = got["ids"]
    check('<span class="machine-more-id" title="The assembly&#39;s own id: the caravan knows this assembly by it">assembly c22060</span>' in ids["window"]
          and ids["window"].count("machine-more-id") == 1,
          "issue #101, #110: у окна один номер — номер записи «cell c22060», подписанный и с подсказкой (выбор владельца: номер записи)")
    check("assembly #" not in ids["window"] and "machine-config-hash" not in ids["window"] and ">c22060<" not in ids["window"],
          "negative (issue #110): хэша сборки на экране нет, и голого номера без подписи тоже")
    tw = got["twins"]
    check(tw["first"] == "c22061" and tw["second"] == "c22060" and tw["row"].endswith(" · same as c22060"),
          "issue #110, #122: копия, сохранённая дважды, говорит, какую сборку повторяет, — по слову контроллера в её строке (sameAs)")
    check(tw["other"] == "" and "same as" not in tw["alone"],
          "negative: сборку, о которой контроллер сказал «никакую» (sameAs: null), страница не помечает")
    check(tw["unsaid"] == "" and tw["unknown"] == "",
          "negative (issue #122): своего правила у страницы нет — строка с тем же конфигом, что у другой, без слова контроллера не помечена; "
          "строка без sameAs — тоже")
    check(tw["question"] == "This machine already has this assembly: assembly c22060 (acme/Set · Q4) — the same engine ID, model file and settings, "
          "and a machine keeps no second copy of an assembly. Start c22060 on ?",
          f"issue #110, #122: старт сборки, которая на машине уже есть, называет хранимую номером записи и её именем и говорит почему — "
          f"те же айдишник движка, файл и настройки (получено {tw['question']!r})")
    check(tw["runs"] == "This assembly already runs on this machine: assembly c22060 (acme/Set · Q4) — the same engine ID, model file and settings. "
          "No second copy is made.",
          f"issue #122: хранимая уже работает — сказано номером, именем и почему (получено {tw['runs']!r})")
    check(ids["none"] == "" and "machine-more-id" not in ids["line"] and "cell " not in ids["line"],
          "negative: строка без ячейки (cellId пуст) не пишет «cell » без номера — отсутствие не рисуется подписью")
    check("machine-model-set" not in dd["row"] and "machine-bench-fit" not in dd["row"]
          and 'data-t="machine-model-start"' not in dd["row"] and "machine-model-note" not in dd["row"]
          and "machine-more-id" not in dd["row"] and "machine-bench-size" not in dd["row"]
          and "machine-config-hash" not in dd["row"] and "machine-config-delete" not in dd["row"],
          "строка сборки компактная (issue #68, #69): хэш и лет-го переехали в окно слева; "
          "negative: модели/раннера/кванта/размера, настроек, вердикта, заметки и Start нет — они в заголовке и окне")
    check('data-machine-pick="c22060"' in dd["legend"] and 'class="ui-legend-row is-idle' in dd["legend"]
          and 'data-t="machine-map-group" data-t-id="picked-configs"' in dd["legend"]
          and "machine-model-set" not in dd["legend"] and 'data-t="machine-model-start"' not in dd["legend"],
          "строка открывает окно тем же нажатием (data-machine-pick), статус стоящей — её пустой точкой и подписью группы; "
          "negative: настроек и Start в списке нет")
    print("чип и карточка кванта в окне ячейки (issue #73, выбор владельца «чип + карточка»):")
    qc = got["quantCard"]
    chip, card = qc["shut"]["chip"], qc["shut"]["card"]
    check('data-t="machine-quant-chip"' in chip and 'class="machine-quant-chip is-low"' in chip and ">2.5 bits · not a first choice <" in chip
          and 'aria-expanded="false"' in chip and 'aria-controls="quantCard-c1"' in chip and "data-machine-own" in chip,
          "IQ3_XXS: чип у имени — средние биты и оценка в тоне полосы, свой элемент окна (data-machine-own); карточка закрыта")
    check('id="quantCard-c1"' in card and " hidden>" in card
          and "IQ — importance-aware quantization" in card and "XXS — the smallest grade of the IQ families." in card
          and "3 — about 3 bits per weight by name; this quant averages 2.5, about 16% of an F16 file." in card
          and '<p class="machine-quant-band">loses a lot — not a first choice</p>' in card
          and "Grades from small to large: XXS &lt; XS &lt; S &lt; M &lt; L &lt; XL &lt; XXL." in card
          and "(more bits, a bigger file): <code>IQ3_XS</code> 2.6 · <code>IQ3_S</code> 2.8 · <code>IQ3_M</code> 3</p>" in card
          and '<a href="/quants" data-t="machine-quant-help">What do these mean? ⟦forward⟧</a>' in card,
          "карточка IQ3_XXS: каждая часть имени (IQ, цифра со средним этого кванта, XXS), оценка, ступени, три ступени вверх, ссылка на /quants")
    check(qc["opened"] is True and 'aria-expanded="true"' in qc["open"]["chip"] and " hidden>" not in qc["open"]["card"]
          and " hidden>" in qc["other"]["card"] and qc["closed"] is False and " hidden>" in qc["again"]["card"],
          "нажатие открывает карточку своей ячейки и только её; второе — закрывает (состояние у QuantCard, переживает перерисовку)")
    check(qc["listeners"] == 1 and qc["afterOne"] == {"hidden": False, "expanded": "true", "openFor": "c7"}
          and qc["afterTwo"] == {"hidden": True, "expanded": "false", "openFor": ""} and qc["elsewhere"] == {"hidden": True, "openFor": ""},
          "один слушатель на документе: чип открывает и закрывает карточку на месте; negative: нажатие мимо чипа ничего не меняет")
    ud = qc["ud"]
    check("UD — Unsloth Dynamic" in ud["card"] and ">3.8 bits · the usual balance <" in ud["chip"] and "is-mid" in ud["chip"]
          and "4 — about 4 bits per weight by name; this quant averages 3.8, about 24% of an F16 file." in ud["card"]
          and "<code>Q3_K_XXL</code> 3.9 · <code>IQ4_NL</code> 4 · <code>Q4_1</code> 4.1</p>" in ud["card"],
          "UD-IQ4_XS: префикс объяснён, биты и ступени — базовой схемы IQ4_XS; при равном среднем (IQ4_NL и Q4_0 по 4) — одна ступень")
    check(">4.5 bits · the usual balance <" in qc["q4km"]["chip"]
          and "<code>Q4_K_L</code> 4.8 · <code>Q4_K_XL</code> 4.9 · <code>Q4_K_XXL</code> 4.95</p>" in qc["q4km"]["card"],
          "Q4_K_M: обычный баланс, три ступени вверх по таблице")
    check("is-ref" in qc["f16"]["chip"] and ">16 bits · the reference <" in qc["f16"]["chip"] and "Better —" not in qc["f16"]["card"]
          and "Grades from small" not in qc["f16"]["card"] and "is-top" in qc["top"]["chip"] and "Better —" not in qc["top"]["card"],
          "negative: F16 — эталон, и выше по таблице полная точность «лучшим» не названа; у Q8_K_XL ступеней вверх нет")
    bare = qc["bare"]
    check('class="machine-quant-chip" ' in bare["chip"] and ">what it means <" in bare["chip"]
          and "4 — about 4 bits per weight by name; the table holds no average for this quant." in bare["card"]
          and "machine-quant-band" not in bare["card"] and "Better —" not in bare["card"],
          "negative: Q4 читается, но таблица его не взвешивает — чип «что значит» без цифр и тона, в карточке сказано, что среднего нет")
    check(all(qc[k] == {"chip": "", "card": ""} for k in ("unknown", "empty", "mxfp4")),
          "negative: нечитаемое имя, пустой квант и MXFP4 (нет ни частей, ни бит) — ни чипа, ни карточки (отсутствие, не догадка)")
    check("machine-quant-chip" not in got["quantRowLines"] and "machine-quant-card" not in got["quantRowLines"],
          "negative: в компактной строке списка чипа и карточки кванта нет — о кванте говорит узел «Квант» блока запуска (issue #73, #749)")
    rp = got["browPanels"]
    rrun = launch_of(rp, "c22001")
    check('data-machine-bench-fit="c22001" data-t-state="running">running</span>' in rrun
          and 'data-t="machine-model-stop" data-t-id="c22001"' in rrun
          and "machine-model-set" not in rrun and 'data-t="machine-model-start"' not in rrun and "machine-model-note" not in rrun,
          "строка работающей ячейки: статус и «Остановить» — её собственные; negative: настроек, заметки и Start нет")
    rstood = launch_of(rp, "c22020")
    check("machine-bench-fit" not in rstood and '<span class="machine-bench-size" data-machine-bench-size="c22020">' in rstood
          and 'data-t="machine-model-start"' not in rstood,
          "строка стоящей ячейки: размер есть, вердикта размещения и Start нет — окно скажет")

    print("выбор на странице:")
    bb = got["bbind"]
    check(bb["chosenStopped"] == {"cellId": "c22020", "redraws": 1, "focus": ["machine-map-legend:c22020"]},
          "выбрана стоящая — доска рисуется заново (пунктир на полосах рисует только она), клавиатура — на ту же кнопку её имени в строке")
    check(bb["leftStopped"] == {"cellId": "c22001", "redraws": 2, "focus": ["machine-map-legend:c22020", "machine-map-block:c22001"]},
          "со стоящей на работающую — снова заново: пунктир надо убрать; клавиатура — на блок работающей, и страница за ней не едет: на высокой карте она уводила из"
          " окна путь, который только что показали (#676)")
    check(bb["runningToComing"] == {"cellId": "c22011", "redraws": 2},
          "negative: с работающей на ту, что в пути, — пунктира нет ни до, ни после: показ на месте, без перерисовки")
    check(bb["rowChosen"] == {"cellId": "c22026", "redraws": 1},
          "щелчок где угодно по строке ячейки выбирает её для планера, как щелчок по карточке выбирал")
    check(bb["ownPressed"] == {"cellId": "c22026", "redraws": 1},
          "negative: щелчок по «Окно сборки», «Запустить» или «Остановить» в строке — только это: ячейка не выбрана, ничего не нарисовано")
    check(bb["rowLetGo"] == {"cellId": "", "redraws": 2}, "снова по той же строке — выбор снят, как у блока")
    check(got["oldJob"] == ["undefined", "undefined", False],
          "работу выбирает список, и держит её он (MachineModelsChoice): у выбора ячейки своей копии нет")
    check(bb["standing"] == [True, False, False, False, False], "стоящая — та, что строитель отнёс к стоящим; negative: работающая, в пути, пусто, чужое имя")

    print("оценка модели в её строке (владелец, 2026-10-31):")
    en_js = (ROOT / "static" / "js" / "i18n" / "en.js").read_text(encoding="utf-8")
    like_words, dislike_words = (json.loads(re.search(rf'^  {key}: (".*"),$', en_js, re.M).group(1)).replace("'", "&#39;") for key in ("ratingLike", "ratingDislike"))
    html = got["bench"]["html"]
    rates = re.findall(r'<button type="button" class="model-rate-btn( is-on)?" aria-pressed="(true|false)" data-model-rate="(like|dislike)" data-model-rate-for="([^"]*)"'
                       r' data-t="machine-model-rate" data-t-id="\4:\3" title="([^"]*)" aria-label="\5">(⟦like⟧|⟦dislike⟧)</button>', html)
    check([(cls, pressed, kind, model, mark) for cls, pressed, kind, model, _, mark in rates]
          == [(" is-on", "true", "like", "Hermes-4-70B-GGUF", "⟦like⟧"), ("", "false", "dislike", "Hermes-4-70B-GGUF", "⟦dislike⟧")]
          and {words for _, _, _, _, words, _ in rates} == {like_words, dislike_words}
          and '<span class="model-mark-count" data-t="model-mark-count" data-t-state="like" data-t-score="8">×8</span>' in html,
          f"у строки модели — две кнопки и их число нажатий (issue #180), нажат тот вид, что стоит; negative: у модели, чей путь папки не называет, кнопок нет (got {rates})")
    start = html.index('data-machine-model-choose="Hermes-4-70B-GGUF"')
    opener = html[start:html.index("</button>", start) + len("</button>")]
    check("<button" not in opener and "model-rate-btn" not in opener and "model-engine-btn" not in opener
          and html.index('<span class="machine-model-rate model-mark-box"', start) > start + len(opener),
          "кнопки — рядом с кнопкой строки, не внутри неё: кнопка не держит другую кнопку (issue #92: ни оценок, ни движков — у них свои колонки строки)")
    st = got["rate"]
    check(st["pressed"] == {"looks": [["true", True], ["false", False]], "number": "×1", "other": None, "saved": [["strata", "like"]], "facts": [1, 1, 8], "cellId": True, "redraws": 0},
          "щелчок: сразу нажата на всех карточках модели, контроллеру ушло «модель, вид нажатия» (issue #180: вид, не число — число считает контроллер); "
          "у модели без оценки одно нажатие, и числа ещё нет; факты обеих ячеек помнят; negative: кнопка чужой модели не тронута, ячейка не выбрана, доска не перерисована")
    check(st["again"] == {"looks": [["true", True], ["false", False]], "number": "×2", "saved": [["strata", "like"]], "facts": [2, 2, 8]},
          "тот же щелчок ещё раз — оценка глубже (×2), а не снимается (владелец, 2026-11-23: «нажал 2 раза лайк = 👍2»)")
    check(st["changed"] == {"looks": [["true", True], ["false", False]], "number": "×1", "saved": [["strata", "dislike"]], "facts": [1, 1, 8]},
          "дизлайк после двух лайков — оценка 1 (владелец: «нажал после этого 1 дизлайк = 👍1»), и нажат по-прежнему 👍: знак числа говорит вид")
    check(st["balanced"] == {"looks": [["false", False], ["false", False]], "hidden": True, "number": "×0", "facts": [0, 0, 8]},
          "нажатия уравнялись — оценки нет: ни одна кнопка не нажата, и числа нет")
    check(st["refused"] == {"answer": False, "look": ["false", False], "other": ["true", True], "number": "×8", "facts": [0, 0, 8], "notes": ["no such model"]},
          "negative: контроллер отказал — число возвращается каким было (у Hermes ×8), факт тоже, причина сказана вслух")
    check(got["singleMark"] == [[[2, 1], ["true", True], True, "1"], [[-2, -1], ["true", True], True, "-1"]],
          "a refused second press restores the single hidden score of a model without a local build (#772)")
    check(st["unknown"] == [False] and st["sent"] == 0, "negative: кнопка без модели ничего не шлёт (модель без ячейки оценивается: scripts/test_js_machine_models.py)")

    print("живой патч строк ячеек:")
    lb = got["blive"]
    check(lb["found"][0] == ["c22001", "c22011", "c22012", "c22017"]
          and lb["found"][1] == ["c22001", "c22011", "c22012", "c22017"]
          and len(lb["found"][2]) == 12 and "c22014" not in lb["found"][0],
          "патч находит только то, что страница нарисовала (issue #22, issue #50, issue #56): вердикт в строке — статус работающей и той, что в пути "
          "(c22001, c22017/c22011/c22012); размер — в строках своих ячеек; размер конфигурации c22020 карточка не рисует — он только в окне; "
          "negative: стоящие ячейки невыбранной модели не нарисованы — писать там нечего")
    check(lb["drawnWrites"] == 0 and "c22020" not in lb["drawn"]
          and lb["window"]["c22020"][:2] == ["fits on the cards", "cards"],
          "доска нарисовала — патч с теми же числами не переписывает полосы; вердикт конфигурации — в окне ячейки, не в строке (issue #50), слова на месте")
    check(lb["ramFull"]["mapWrites"] == 0 and lb["ramFull"]["window"]["c22020"][:2] == ["fits on the cards", "cards"]
          and lb["ramFull"]["rows"] == [[None, "", "", 0, ""],
                                        ["c22001", "RAM", "running", 0,
                                         "Qwen3-Embedding-0.6B · 0.6 GiB\nRAM: 0.6 GiB · 1% of RAM · llama.cpp\nScope readings unavailable."],
                                        ["c22011", "no place yet", "stopping…", 0,
                                         "gemma\nplace not known\nstopping…"],
                                        ["other processes", "GPU 0", "", 0, "other processes · 2.0 GiB\nGPU 0: 2.0 GiB"],
                                        ["c22017", "no place yet", "voice.safetensors · 4.0/8.0 GiB · 50%", 0,
                                         "voice-clone\nplace not known\nvoice.safetensors · 6.0/8.0 GiB · 75%"],
                                        ["c22012", "no place yet", "starting", 0, "c22012\nplace not known\nstarting"],
                                        ["c22020", "GPU 0–1", "stopped", 0, "lmstudio-community/Hermes-4-70B-GGUF · ≈39.6 GiB\n≈39.6 GiB by file size, without the cache\nfits on the cards"]],
          "RAM заполнилась, копия пошла дальше - блоки те же: вердикт окна и подсказки актуальны; negative: удалённые колонки не обновляются, "
          "строки без перемен не тронуты; negative: строка заголовков - слова над колонками, не строка данных, "
          "и патч не пишет в неё цифру первой строки")
    check(lb["cardFull"]["mapWrites"] == 1 and lb["cardFull"]["window"]["c22020"] == ["7.3 GiB goes to RAM", "spill", "machine-bench-fit machine-bench-fit--idle"]
          and "c22014" not in lb["cardFull"]["verdicts"] and "c22014" not in lb["cardFull"]["window"],
          "вторую карту занял чужой процесс — на её полосе блок прибавился, полосы переписаны целиком; вердикт окна пересчитан: Hermes теперь "
          "отдаст 7.3 ГБ в RAM; negative: ячейка модели, которая не выбрана, не переписывается — её строки на странице нет")
    check(lb["drawn"].get("c22001") == ["running", "running", "machine-bench-fit machine-bench-fit--good"]
          and lb["drawn"].get("c22017") == ["voice.safetensors · 4.0/8.0 GiB · 50%", "downloading", "machine-bench-fit machine-bench-fit--busy"]
          and (lb["ramFull"]["verdicts"].get("c22017") or [""])[0] == "voice.safetensors · 6.0/8.0 GiB · 75%",
          "живой патч строк работающей и той, что в пути: «работает» зелёным; копия — её цифры, и они идут дальше на месте")
    check(lb["sizes"] == {"c22001": "0.6 GiB in RAM", "c22017": "size not known", "c22020": None}
          and lb["moved"] == {"size": "0.9 GiB in RAM", "writes": 1, "still": None, "windowStill": 0}
          and lb["windowSizes"] == {"c22020": ["≈39.6 GiB by file size, without the cache", 0]},
          "размер в строке — на месте: работающая держит 0.6 ГБ, потом 0.9 — переписано; размер конфигурации в строке не нарисован (issue #56) — "
          "negative: патч не создаёт копию, которой страница не рисовала; в окне размер стоящей не менялся и не переписан")
    check(lb["sizeMoved"] == {"row": [None, None], "window": ["≈41.2 GiB by file size, without the cache", 1]},
          "issue #50, issue #56: размер сменился — патч пишет туда, где нарисован: окно конфигурации; в строке-карточке размера нет — "
          "один факт во всех местах, где нарисован, и ни одной копии, которой страница не рисовала")
    check("c22018" not in lb["cardFull"]["verdicts"] and "c22030" not in lb["cardFull"]["verdicts"],
          "negative (issue #22): сломанная и ячейка без модели — не строки списка; патч не находит их строк и ничего им не пишет")

    print("доля блока на полосе (issue #522):")
    sl = got["shareLanes"]
    check('data-t="machine-map-block" data-t-id="c22020"><strong>Hermes-4-70B</strong><span>20.0</span></button>' in sl["html"] and "20.0 GiB — click to choose\n83%\"" in sl["html"],
          "карта: ячейка держит 83% её памяти, но блок стоит на 38% строки (брусок карты — 38% строки) и места для доли у него нет — единица и доля в подсказке")
    check("<strong>Hermes-4-70B</strong><span>40.0</span>" in sl["html"] and "click to choose\n63%\"" in sl["html"],
          "RAM: брусок на всю строку, блок ячейки на 63% строки — число без единицы, доля — в подсказке, после всех слов блока")
    check('title="the system and other processes · 10.0 GiB\n16%"' in sl["html"] and "<strong>the system" in sl["html"],
          "чужое в RAM: полное имя в разметке, доля — в подсказке под его словами")
    check([b[1] for b in sl["lanes"][0][2]] == ["20.0 GiB"] and all(b[2].count("\n") == 0 for lane in sl["lanes"] for b in lane[2]),
          "негатив: сами части полосы (их `figure` и `title`) долю не несут — её даёт часть ui-parts по общему правилу, а не каждый, кто строит блок")
    gpu1 = re.search(r'data-t-id="gpu-1">.*?data-t-id="ram"', sl["html"], re.S).group(0)
    check(sl["lanes"][1][1] is None and "ui-lane-bar" not in gpu1 and "ui-lane-blk" not in gpu1 and "%" not in re.sub(r"--lane-bar: \d+%", "", gpu1.split('class="ui-lane-metrics"')[0]),
          "negative: размер карты не сказан — у её полосы нет ни бруска, ни блоков (хотя ячейка держит на ней 4.0 GiB), и нет ни доли, ни «0%», ни «—»: нет целого — ничего не показываем")
    check(got["shareLive"] == [["Hermes-4-70B · 20.0 GiB — click to choose\n83%", "<strong>Hermes-4-70B</strong><span>20.0</span>", "Hermes-4-70B · 20.0 GiB — click to choose\n83%"],
                               ["the system and other processes · 10.0 GiB\n16%", "<strong>the system and other processes</strong><span>10.0</span>", None],
                               [got["shareLanes"]["lanes"][2][2][1][2].replace("40.0 GiB", "40.0 GiB") + "\n63%", "<strong>Hermes-4-70B</strong><span>40.0</span>", got["shareLanes"]["lanes"][2][2][1][2].replace("40.0 GiB", "40.0 GiB") + "\n63%"]],
          "живой патч пишет в уже нарисованные блоки те же слова, что и рисунок: подсказку со строкой доли и лицо блока без доли, а подпись кнопки для чтеца — ту же подсказку")
    print("картинки у полос стойки:")
    pc = got["pictures"]
    check(pc["lanes"] == [[f"gpu-{i}", "card"] for i in range(6)] + [["ram", "ram"]] and pc["count"] == 7,
          "шесть карт: у каждой полосы карты — картинка карты, у полосы RAM — планка памяти, по одной, перед подписью (владелец, 2026-11-02: «слева картинки у видеокарт и RAM»)")
    check(pc["laneOfCard"] is True and pc["laneOfRam"] is True, "картинку полосе даёт один класс (LanePicture)")
    for tag, path in (("card", "M2 5H22"), ("ram", "M2 6H22")):
        check(f'data-machine-lane-pic="{tag}" aria-hidden="true"' in pc[tag] and f'<path d="{path}' in pc[tag],
              f"контур Каравана B для {tag} скрыт от чтения с экрана")
    check(pc["refused"] == "refused" and "machine-lane-pic" not in pc["plain"],
          "negative: картинки неизвестного устройства нет — отказ, а не догадка; полоса, которой картинку не дали, без неё")
    ui_css = (ROOT / "static" / "css" / "ui.css").read_text(encoding="utf-8")
    box = re.search(r"\.machine-lane-pic\s*\{([^}]*)\}", css).group(1)
    lane_height = int(re.search(r"--lane-height:\s*(\d+)px", ui_css).group(1))
    box_height = int(re.search(r"(?<![-\w])height:\s*(\d+)px", box).group(1))
    drawing = re.search(r"\.machine-lane-pic svg\s*\{([^}]*)\}", css).group(1)
    check("width: 24px" in box and "flex: none" in box and box_height == 14 and box_height <= lane_height
          and "width: 100%" in drawing and "height: 100%" in drawing,
          f"рамка 24×14 (владелец, 2026-11-08: была 34×20, место ушло брускам), одна и не сжимается, рисунок 34×20 вписан в неё: подписи полос "
          f"начинаются в одном месте; {box_height} px — не выше полосы в {lane_height} px, и шесть карт не прибавляют высоты")
    sizes = {name: float(px) for name, px in re.findall(r"(--ui-fs-[\w-]+):\s*([\d.]+)px", ui_css)}
    rack = lambda sel: (re.search(re.escape(sel) + r"\s*\{([^}]*)\}", ui_css) or [None, ""])[1]
    label = re.search(r"font-size:\s*var\((--ui-fs-[\w-]+)\)", rack(".ui-lane--rack .ui-lane-label"))
    line = float(re.search(r"\.ui-lane-label\s*\{\s*font:\s*\d+\s+var\(--ui-fs-[\w-]+\)/([\d.]+)", ui_css).group(1))
    label_line = sizes[label.group(1)] * line if label else 0
    narrow = re.search(r"@container rack \(max-width: 780px\)\s*\{\s*\.machine-lane-pic", css)
    check(label is not None and box_height <= label_line and narrow is None,
          f"узкая стойка, где подпись стоит своей строкой, — картинка не выше строки подписи ({box_height} px при {label_line:g}): строка не растёт; "
          f"negative: своего узкого правила картинке не нужно")
    who = re.search(r"\.machine-rack-lanes\s*\{[^}]*--lane-who:\s*(\d+)px", css)
    room = re.search(r"\.machine-rack-lanes\s*\{[^}]*--lane-room:\s*(\d+)px", css)
    short = re.search(r"@container rack \([^)]*\)\s*\{\s*\.machine-rack-lanes\s*\{\s*--lane-who", css)
    check(who is not None and room is not None and (int(who.group(1)), int(room.group(1))) == (222, 76) and short is None,
          "слова полосы — 222 px (владелец, 2026-11-08: было 264), свободное место — 76: «≈24.0 free» и «24.0 libres» (72.9 px) не касаются бруска "
          "(владелец просил 72 — «libres» уходил под брусок на 0.9 px); negative: короткая стойка своей ширины слов не задаёт — 222 px вмещают "
          "подпись целиком на любой ширине, длиннее — режется, целиком в подсказке")
    # The room's words in every language, as wide as the owner measured the room by (issue #153): «≈23.7 своб.» under a plan was read as the
    # free before it, and «останется ≈23.7» says it right but runs 23 px under the bar — the short word stands there, the whole one in the hover.
    def glyphs(words):
        return sum(2 if unicodedata.east_asian_width(c) in "WF" else 1 for c in words)

    room_words = {}
    for lang in ("en", "zh", "es", "de", "ru", "ar"):
        text = (ROOT / "static" / "js" / "i18n" / f"{lang}.js").read_text(encoding="utf-8")
        said = {key: json.loads(re.search(r"(?m)^\s*" + key + r': ("(?:[^"\\]|\\.)*"),\s*$', text).group(1)) for key in ("machineLaneLeft", "machineLaneFree")}
        room_words[lang] = [said["machineLaneLeft"].replace("{gb}", "≈23.7"), said["machineLaneFree"].replace("{gb}", "24.0")]
    measured = glyphs("24.0 libres")
    widest = max(glyphs(words) for pair in room_words.values() for words in pair)
    check(widest <= measured and glyphs("останется ≈23.7") > measured,
          f"слова места у полосы на всех шести языках не шире «24.0 libres» ({measured} знаков, 72,9 px — по ним владелец мерил место в 76 px): "
          f"остаток после плана — коротким словом, целиком он в подсказке (issue #153); negative: «останется ≈23.7» мера не пропускает — "
          f"он зашёл бы под брусок (получено {room_words})")
    flat = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    frame = lambda sel: (re.search(r"(?m)^" + re.escape(sel) + r"\s*\{([^}]*)\}", flat) or [None, ""])[1]
    check(all(p in frame(".machine-rack-list") for p in ("position: relative", "contain: size"))
          and "overflow-y: auto" in frame(".machine-rack-list > .ui-legend") and "position: static" in frame(".machine-rack-list .ui-legend-item")
          and "top: auto; translate: 0 calc(-1 * var(--legend-scroll, 0px))" in frame(".machine-rack-list .ui-legend-more")
          and "ui-legend-heads" not in flat,
          "список у стойки (issue #36: отдельный блок на всю высоту карты и сборщика): рамка считается пустой, лишние строки листаются внутри; "
          "раскрытая часть строки лежит в рамке, которая не листается, — список её не режет, она сдвигается вслед за прокруткой; negative (issue #92): "
          "правил строки заголовков не осталось — её больше нет")
    ui_flat = re.sub(r"/\*.*?\*/", "", ui_css, flags=re.S)
    own_ui = lambda sel: (re.search(r"(?m)^" + re.escape(sel) + r"\s*\{([^}]*)\}", ui_flat) or [None, ""])[1]
    check("display: flex" in own_ui(".ui-legend-row") and "grid-template-columns" not in own_ui(".ui-legend-row")
          and "flex: 0 1 auto" in own_ui(".ui-legend-name") and "min-width: 0" in own_ui(".ui-legend-name")
          and "flex: none" in own_ui(".ui-legend-figure") and "margin-inline-start: auto" in own_ui(".ui-legend-chev")
          and "ui-legend-heads" not in ui_flat,
          "issue #92 (владелец: «GB рядом со своими числами»): строка — гибкая полоса: имя сжимается и режется, число стоит сразу за ним и не режется, "
          "стрелка раскрытия — в конце строки; negative: колонки чисел на краю (56 px справа) больше нет, и правил строки заголовков тоже")
    # The figures at the end of a lane: a size smaller, their heads smaller still, the little charts 44x12, each column as wide as its longest
    # figure and its chart (the owner, 2026-11-08); without the charts, as wide as its longest figure — and as its head where the page's
    # language makes the head wider (issue #129). The widths of the figures are the rack's (`--lane-fig-*` of `.ui-lanes`), at rest and narrow.
    mono = 6.62  # px a character of the mono font takes at 11 px, measured on the live page: «24.0 free» 59.6 px
    longest = {"load": "100%", "memory": "100%", "power": "575.0 W"}
    own = lambda sel: (re.search(r"(?m)^" + re.escape(sel) + r"\s*\{([^}]*)\}", ui_flat) or [None, ""])[1]
    figures_of = lambda block: [int((re.search(rf"--lane-fig-{name}:\s*(\d+)px", block) or [None, "0"])[1]) for name in ("load", "memory", "power")]
    narrow_block = (re.search(r"@container rack \(max-width: 1365px\)\s*\{(.*?)\n\}", ui_flat, re.S) or [None, ""])[1]
    phone_block = (re.search(r"@container rack \(max-width: 780px\)\s*\{(.*?)\n\}", ui_flat, re.S) or [None, ""])[1]
    lanes_rule = own(".ui-lanes")
    cols = figures_of(lanes_rule)
    narrow_cols = figures_of((re.search(r"\.ui-lanes\s*\{([^}]*)\}", narrow_block) or [None, ""])[1])
    check(len(re.findall(r"--machine-builds-width:\s*465px;", flat)) == 1
          and re.findall(r"(?m)^\.machine-drawer \.machine-builds\s*\{[^}]*?(?<![\w-])width:\s*([^;]+);", flat) == ["min(var(--machine-builds-width), calc(100% - 34px - 9px))"],
          "ширина панели сборок названа один раз, 465 px, и ограничена местом экрана рядом со вкладкой (#671, #733, #772)")
    spark = own(".ui-lane-metric-spark")
    spark_svg = own(".ui-lane-metric-spark svg")
    fits = all(col >= len(word) * mono + 4 + 44 for col, word in zip(cols, longest.values())) and all(col >= len(word) * mono for col, word in zip(narrow_cols, longest.values()))
    check(fits and sum(cols) + 2 * 8 == 310 and sum(narrow_cols) + 2 * 8 == 170
          and "width: 44px; height: 12px" in spark and "width: 44px; height: 12px" in spark_svg and "column-gap: var(--ui-s2)" in own(".ui-lane-metrics")
          and "font: 500 var(--ui-fs-label)/1.2 var(--ui-mono)" in own(".ui-lane-metric") and "var(--ui-fs-caption)/15px" in own(".ui-lane-heads > .ui-lane-metrics"),
          f"столбцы LOAD, MEMORY, POWER мельче (владелец, 2026-11-08: «можно им всем шрифт и размер уменьшить»): числа 11 px, заголовки 10, графики "
          f"44×12, столбцы {cols} — {sum(cols) + 16} px вместо 390, без графиков {narrow_cols}; самые длинные числа {list(longest.values())} целы")
    # Issue #129: the heads are as wide as their words in the page's language. The rack is one grid: its figure tracks are max-content, never
    # under their figure (and the figure's share of the subgrid's gap), and the heads and every lane stand on those tracks (subgrid), so a head
    # wider than its figures widens its column on every row. Measured in headless Chrome on these stylesheets, 10 px, macOS: «ЗАГРУЗКА» 58.7 px,
    # «МОЩНОСТЬ» 68.8, «SPEICHER, GB» 78.7, «POTENCIA» 57.3, «CARGA» 39.0 — past the 32 / 74 / 48 px the English fitted.
    tracks = " ".join(("minmax(calc(var(--lane-fig-load) + var(--ui-s2) / 2), max-content)", "minmax(calc(var(--lane-fig-memory) + var(--ui-s2)), max-content)",
                       "minmax(calc(var(--lane-fig-power) + var(--ui-s2) / 2), max-content)"))
    rack_columns = re.sub(r"\s+", " ", (re.search(r"grid-template-columns:([^;]*);", lanes_rule) or [None, ""])[1]).strip()
    subgrid = lambda sel: "grid-template-columns: subgrid" in own(sel)
    check("display: grid" in lanes_rule and rack_columns == f"var(--lane-who, 222px) var(--lane-room, 80px) minmax(0, 1fr) auto {tracks}"
          and subgrid(".ui-lane--rack") and "grid-column: 1 / -1" in own(".ui-lane--rack") and subgrid(".ui-lane-heads") and "grid-column: 1 / -1" in own(".ui-lane-heads")
          and subgrid(".ui-lane-metrics") and "grid-column: 5 / -1" in own(".ui-lane-heads > .ui-lane-metrics") and "grid-column: 5 / -1" in own(".ui-lane--rack > .ui-lane-metrics")
          and "white-space: nowrap" in own(".ui-lane-heads > .ui-lane-metrics") and "width: calc(10px + var(--lane-slots) * 6px)" in own(".ui-lane-spine")
          and "contain: inline-size" in own(".ui-lane--rack .ui-lane-metric")
          and not re.search(r"grid-template-columns:\s*\d+px \d+px \d+px|--lane-metrics", ui_flat),
          "issue #129: заголовок колонки — шириной своих слов на языке страницы: стойка — одна сетка, её дорожки чисел max-content (не уже своего "
          "самого длинного числа), заголовки и каждая полоса стоят на них (subgrid), и колонка шире там, где шире её заголовок, — над своими "
          "числами в каждой строке; само число колонку не расширяет (contain: inline-size): оно меняется на глазах, и «100.2 / 125.4» RAM, "
          "прибавив цифру, сдвинуло бы все полосы; negative: колонки в пикселях держали «ЗАГРУЗКА» (58,7 px) в 32 px «LOAD», и выходило "
          f"«ЗАГРУЗКАМЯТЬ, ГБ», «МОЩНОСТЬ» (68,8) — в 48 (получено {rack_columns!r})")
    check("grid-template-columns: minmax(0, 1fr)" in (re.search(r"\.ui-lanes\s*\{([^}]*)\}", phone_block) or [None, ""])[1]
          and "grid-template-columns: var(--lane-fig-load) var(--lane-fig-memory) var(--lane-fig-power)" in (re.search(r"\.ui-lane--rack > \.ui-lane-metrics\s*\{([^}]*)\}", phone_block) or [None, ""])[1],
          "под 780 px сетка стойки — одна колонка: заголовков нет, каждая полоса снова своя сетка, её числа в своих ширинах; negative: колонки "
          "стойки (222 + 76 + числа) стояли бы шире телефона")
    head = rack(".ui-lane--rack > .ui-lane-head")
    check(label is not None and sizes[label.group(1)] == 12 and "gap: 5px" in head
          and "font-size: var(--ui-fs-label)" in rack(".ui-lane--rack .ui-lane-side") and "font-size: var(--ui-fs-label)" in rack(".ui-lane--rack > .ui-lane-free")
          and sizes["--ui-fs-label"] == 11,
          "подпись полосы стойки на размер меньше: «GPU 0» 12 px, что за карта и сколько свободно — 11, промежуток 5 px")
    check("stroke: currentColor" in css and "fill: none" in css, "контур значка наследует цвет подписи из темы")

    print("колонка справа от карты (1.3.636):")
    sd = got["side"]
    full = sd["full"]
    at = lambda k: full.index(f'data-t="machine-side-{k}"')
    check(full.startswith('<aside class="machine-side" aria-label="What the machine runs its assemblies with" data-t="machine-side"><div class="w">!</div>')
          and at("disk") < at("activity")
          and 'data-t="machine-side-engines"' not in full and "<i>engines</i>" not in full
          and 'data-t="machine-side-incidents"' not in full and "machine-incidents" not in full
          and '<div class="machine-side-title">Model disk<span class="machine-side-whose">gpu-box</span></div><i>disk</i>' in full
          and 'data-t="machine-side-ondemand"' not in full and "<i>groups</i>" not in full
          and '<div class="machine-side-title">Activity<span class="machine-side-whose">gpu-box</span></div>' in full
          and 'aria-label="Model disk · gpu-box"' in full
          and full.index("<i>charts</i>") < full.index("<i>stats</i>"),
          "В правой колонке предупреждения, диск моделей и активность. Статистика контроллера под графиками. "
          "Устаревшие параметры engines, incidents и onDemand не добавляют секций в колонку.")
    em = sd["empty"]
    check('<div class="machine-side-title">Model disk</div>' in em and 'aria-label="Model disk"' in em
          and "machine-side-whose" not in em,
          "Если машина не названа, заголовки частей не содержат её имени.")
    check("The scout does not report its model cache" in em and "Nothing measured yet" in em,
          "negative: части нет — колонка так и говорит (скаут не сообщает о кэше, ничего не замерено), а не рисует пустое место")

    print()
    if _fail:
        print(f"js machine-head FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg)
        return 1
    print("js machine-head OK: полосы карт и RAM с ячейками и картинками, куда ляжет стоящая, ячейки в списке, в пути, панели, полоса в строке шапки, "
          "паспорт с «⋯», выбор, живой патч — значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
