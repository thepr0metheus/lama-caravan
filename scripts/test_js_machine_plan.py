#!/usr/bin/env python3
"""Value snapshot: static/js/machine-plan.js — what the operator lays out on a machine's rack before it happens (К1, 2026-10-31).

The owner: "drag a model onto a video card or elsewhere to start it and say where; divide it between the cards by dragging". A model
dropped on a lane, or a handle moved, is a plan: the fields of the cell's config it would change. Nothing on the machine changes until
Start, which stops what gives way, saves the config and starts the cell.

Pinned by value, each claim with its negative:
  * MachineRoom: what a leaving cell holds is free again, on its cards and, for a cell not on a card or one that keeps its weights in
    RAM, in RAM; a figure nobody said stays unsaid; nothing leaving, the machine itself;
  * RackShares: a drop fills its card, the other cards in order, then RAM; a share set by hand keeps the whole, takes from RAM first and
    the last card next, gives to the cards in use first, RAM next and a card not in use last, never past a room;
  * the moves, a kind per family: llama.cpp alone on a card it fits, over the others when it does not, on the processor by the form's
    own fields; a server of one card by its ENV's pin, its other rows kept; vLLM by its pin and what it would ask; refused by name where
    a cell cannot lie — an engine's, a card-only runner in RAM, a processor-only one on a card, a tensor-parallel vLLM;
  * issue #127: a llama.cpp move writes where the model lies and nothing else — every field of it stands in contract/assembly.json's place
    group, the threads it gives in the place's own PLACE_THREADS, never the operator's THREADS or THREADS_BATCH — so a kept assembly carried
    into RAM, or onto a card, by the plan's Start is saved with the very settings it had, its own threads among them;
  * MachinePlan: the facts as the plan would have them, what a start would change, whether it still means anything;
  * PaneLean: the pointer near a pane's top leans up, near its bottom down, in the middle not at all, and a pane too low has no edges;
  * a drag leans the list's pane where the pointer is on its edge, else the page — the document on a narrow screen, the page's body where it
    scrolls on a wide one — where the pointer is on the edge of the window: the rack above a launch carried up comes into sight;
  * MachineDrag: a press that does not move is a click; a press on a cell's own button takes nothing; a drag from a cell's row lays a plan,
    or says why not; a model that fits leaves what lies under it alone, one that does not takes its place; a running cell dropped on the list
    of models stops; Escape goes back; a handle sets a share, by pointer and by arrow keys;
  * MachinePlanStart: stops, waits, saves, starts, in that order; a cell that does not let go is said by name, and the plan stays;
  * #651 step 5 (the coordinator's letter of 2026-12-13): the build a start saves lays the plan's fields over it before anything stops
    (build-values.js PlannedBuild): a build on values goes to the save with its values, the window of 16384 kept over a field of 8192;
    a build refused — one of an engine that starts from commands, kept on its fields — stops nobody and saves nothing;
  * every cell by its own name, its cellId (2026-11-08: a cell holds a port only while it runs): a port names no cell to the room, the plan
    or the start; the launch built under the map is planned under the builder's key, saved with no cellId on its machine — the save makes
    the cell and names it — and from then on the plan is that cell's, started by that name; a save that names no cell is said, not guessed.

The module is loaded FOR REAL with placement.js; i18n (the English words) is a stand-in, and the document is one.

Run: python3 scripts/test_js_machine_plan.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402
from _node import find_node, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r'''
import "./_js_globals.mjs";
(await import("../static/js/state.js")).setState({ runners: [] });
import { readFileSync } from "node:fs";
const en = (await import("../static/js/i18n/en.js")).default;
globalThis.__stubReturns = { "i18n.t": (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, n) => (vars[n] === undefined ? `{${n}}` : vars[n])), "i18n.errorWords": (error) => String(error?.message ?? error?.data?.error ?? error?.error ?? error) };
const P = await import("../static/js/machine-plan.js");
const out = {};
{
  const assert = (await import("node:assert/strict")).default;
  const p = new P.MachinePlan();
  const train = {layout:{cards:[1],primary:1},config:{file:"Q4"},values:{budget:"18"},engineId:"E33"};
  p.applyTrain("new",train);
  const saved=p.snapshot(), key=p.key();
  p.set("new",{fields:{gpu:0}},{target:"0"});
  assert.equal(p.train,null);
  assert.equal(p.trainBase,train);
  p.restore(saved);
  assert.equal(p.train,train);
  assert.equal(p.key(),key);
  p.applyTrain("new",{...train,values:{budget:"12"}});
  assert.notEqual(p.key(),key);
  p.set("kept",{fields:{}});
  assert.equal(p.trainBase,null);
  p.clear();
  assert.equal(p.train,null);
}
// contract/assembly.json, the rule of one assembly the controller holds: where a model lies is its `place` group, and every field outside
// the groups is a setting.
const ASSEMBLY = __ASSEMBLY__;
const PLACE = new Set(ASSEMBLY.fields.place);
const GROUPED = new Set(Object.values(ASSEMBLY.fields).flat());
const GIB = 2 ** 30;
{
  // A build on fields says where its experts lie in the fields its registry row names for each role (`roleFields`, contract/controller.json):
  // the page writes no field of an alias out of a set any more (#651 step 5.4c), and a build of the place keeps them.
  const { AliasRoles } = await import("../static/js/alias-roles.js");
  const engine = "llama-server";
  const row = JSON.parse(readFileSync(new URL("../contract/controller.json", import.meta.url), "utf8")).runners.find((one) => one.id === engine);
  const model = { weightsGb: 40, kvGb: 2, batchGb: 1, layers: 40, experts: 128, expertsGb: 30 };
  const room = { cards: [{ index: 0, freeGb: 24, ceilingGb: 23.75 }], all: [0], ramFreeGb: 60, cores: 16 };
  out.expertStarts = [];
  for (const [role, word] of [["all-experts-in-ram", "1"], ["expert-layers-in-ram", "8"]]) {
    const fields = { [AliasRoles.field(row, role)]: word };
    const moving = P.CellMove.of({ family: "llama", fields, model, bytes: 43 * GIB, mode: "layer" });
    const plan = new P.MachinePlan();
    plan.set("c22020", moving.to("0", room));
    const saved = [];
    const requested = [];
    const start = new P.MachinePlanStart({
      save: async ({ config }) => { saved.push(config); },
      act: async (id, action) => { requested.push([id, action]); return true; },
      phase: async () => "starting",
      now: () => 0,
    });
    await start.run({ plan, config: { ...fields, RUNNER: engine, MODEL_FILE: "model.gguf" } });
    out.expertStarts.push({ fields: [saved[0].N_CPU_MOE, saved[0].CPU_MOE, saved[0].FIT], requested, needGb: moving.needGb });
  }
}
// A machine's cells by their names (cellId): a running one holds the port its run leased, a stopped one none.
const NODE = {
  id: "box", cpu: { availableCores: 16, physicalCores: 8, ram: { totalGb: 60.5, usedGb: 20 } },
  gpus: [{ index: 1, memoryTotalMiB: "32768", memoryUsedMiB: "2048", memoryFreeMiB: "30720" }, { index: 0, memoryTotalMiB: "24576", memoryUsedMiB: "18432", memoryFreeMiB: "6144" }],
  servers: [{ cellId: "c22007", port: 22007, phase: "running", gpuMem: { 0: 12288 }, ramBytes: 5 * GIB }, { cellId: "c3f9a02b1", port: 22041, phase: "running", ramBytes: 3 * GIB },
            { cellId: "c22009", port: 22009, phase: "running", gpuMem: { 1: 2048 }, ramBytes: 30 * GIB }, { cellId: "c22020", port: null, phase: "stopped" }],
};
const keeps = (s) => s.cellId === "c22009";
{
  const onCard = P.MachineRoom.without(NODE, ["c22007"], keeps);
  const inRam = P.MachineRoom.without(NODE, ["c3f9a02b1"], keeps);
  const kept = P.MachineRoom.without(NODE, ["c22009"], keeps);
  const blind = P.MachineRoom.without({ gpus: [{ index: 0 }], cpu: {}, servers: [{ cellId: "c1", gpuMem: { 0: 100 }, ramBytes: GIB }] }, ["c1"]);
  // A port names no cell: a cell is known by its name, and holds a port only while it runs.
  const byPort = P.MachineRoom.without(NODE, ["22007", 22041], keeps);
  out.room = {
    onCard: { card0: [onCard.gpus[1].memoryUsedMiB, onCard.gpus[1].memoryFreeMiB], card1Same: onCard.gpus[0] === NODE.gpus[0], ram: onCard.cpu.ram.usedGb, leaving: onCard.servers.filter((s) => s.leaving).map((s) => s.cellId) },
    inRam: inRam.cpu.ram.usedGb, kept: [kept.cpu.ram.usedGb, kept.gpus[0].memoryUsedMiB],
    // Issue #138: the cell that keeps weights in RAM with an RSS nobody said gives back no RAM a plan could count on — not NaN, not a guess.
    keptUnsaid: P.MachineRoom.without({ ...NODE, servers: NODE.servers.map((s) => (s.cellId === "c22009" ? { ...s, ramBytes: null } : s)) }, ["c22009"], keeps).cpu.ram.usedGb,
    byPort: [byPort.servers.filter((s) => s.leaving).length, byPort.gpus[1].memoryUsedMiB, byPort.cpu.ram.usedGb],
    none: P.MachineRoom.without(NODE, []) === NODE, source: NODE.gpus[1].memoryUsedMiB,
    blind: [blind.gpus[0].memoryUsedMiB ?? null, blind.gpus[0].memoryFreeMiB ?? null, blind.cpu.ram ?? null],
    of: P.MachineRoom.of(NODE),
    ofBlind: P.MachineRoom.of({ gpus: [{ index: 0 }], cpu: {} }),
    rooms: P.MachineRoom.rooms(P.MachineRoom.of(NODE)),
    crumb: P.MachineRoom.rooms(P.MachineRoom.of({ gpus: [{ index: 0, memoryFreeMiB: 700, memoryTotalMiB: 1000, memoryUsedMiB: 300 }, { index: 1, memoryFreeMiB: 800, memoryTotalMiB: 1000, memoryUsedMiB: 200 }], cpu: {} })).of,
  };
}
{
  const rooms = { ids: ["0", "1", "2", "ram"], of: { 0: 10, 1: 20, 2: 5, ram: 30 } };
  const sum = (s) => Object.values(s).reduce((a, b) => a + b, 0);
  const set = (from, id, want) => { const s = P.RackShares.set(from, id, want, rooms); return { s, whole: sum(s) }; };
  out.shares = {
    drop: P.RackShares.dropped(12, "1", rooms), dropSpill: P.RackShares.dropped(40, "1", rooms), dropOver: P.RackShares.dropped(90, "ram", rooms),
    fromRam: set({ 0: 4, 1: 4, 2: 0, ram: 4 }, "0", 6),
    fromCards: set({ 0: 4, 1: 4, 2: 2, ram: 0 }, "0", 7),
    toUsed: set({ 0: 4, 1: 4, 2: 0, ram: 4 }, "0", 2),
    toRam: set({ 0: 10, 1: 20, 2: 0, ram: 0 }, "1", 15),
    toIdle: set({ 0: 10, 1: 20, 2: 0, ram: 30 }, "1", 15),
    pastRoom: set({ 0: 5, 1: 10, 2: 0, ram: 0 }, "0", 99),
    toZero: set({ 0: 4, 1: 4, 2: 2, ram: 0 }, "2", -3),
    cannotGo: set({ 0: 10, 1: 20, 2: 5, ram: 30 }, "1", 1),
    cards: P.RackShares.cards({ 2: 3, 0: 1, 1: 0, ram: 9 }),
  };
}
{
  const fields = (extra = {}) => ({ ENV: "", DEVICE: "", FIT_TARGET: "", TENSOR_SPLIT: "", FIT: "", N_GPU_LAYERS: "", N_CPU_MOE: "", CPU_MOE: "", KV_OFFLOAD: "", ...extra });
  const modelOf = (gb) => ({ weightsGb: gb * 0.65, kvGb: gb * 0.3, batchGb: gb * 0.05, layers: 60, experts: 0, expertsGb: 0 });
  const room = P.MachineRoom.of(NODE);
  const llama = (bytesGb, extra = {}) => P.CellMove.of({ family: "llama", bytes: bytesGb * GIB, model: modelOf(bytesGb), fields: fields(), mode: "layer", ...extra });
  // The board's builder (topology-nodes.js) over CardShare: what a start with these fields asks.
  // The speed it would answer at (DecodeSpeed), as CardShare counts it for those fields: here a figure per gigabyte left in RAM.
  const vllmAt = (needed, weightsGb = 30) => (f) => { const rides = Number(f.CPU_OFFLOAD_GB) || 0; return { asks: [{ index: f.ENV, mib: 1 }], over: needed > rides, ridesGb: rides, offloadNeededGb: needed, weightsGb,
    speed: { now: 100 / (1 + rides), full: 100, slower: 1 + rides } }; };
  // The share the builder says of the cell (machine-head.js CellFit.facts, memory.js CardShare, issue #417): the engine that takes it and the
  // fields its registry row says each meaning by — vLLM's own; an engine of other names; one whose row carries no field for the weights in RAM.
  const VLLM = { engine: "vLLM", fields: { share: "GPU_MEMORY_UTILIZATION", cards: "TENSOR_PARALLEL", offload: "CPU_OFFLOAD_GB", context: "MAX_MODEL_LEN", cache: "KV_CACHE_DTYPE" } };
  const SHARER = { engine: "Sharer", fields: { share: "MEM_FRACTION", cards: "TP_SIZE", offload: "OFFLOAD_GIB", context: "", cache: "" } };
  const BARE = { engine: "Bare", fields: { share: "", cards: "", offload: "", context: "", cache: "" } };
  const sharerAt = (needed) => (f) => { const rides = Number(f.OFFLOAD_GIB) || 0;
    return { asks: [{ index: f.ENV, mib: 1 }], over: needed > rides, ridesGb: rides, offloadNeededGb: needed, weightsGb: 30, speed: null }; };
  out.moves = {
    sizable: [llama(10).sizable, P.CellMove.of({ family: "pinned" }).sizable, P.CellMove.of({}).sizable],
    alone: llama(10).to("1", room),
    over: llama(62).to("1", room),
    other: llama(62).to("0", room),
    ram: llama(62).to("ram", room),
    noCard: llama(10).to("7", room),
    unknownSize: P.CellMove.of({ family: "llama", bytes: null, fields: fields(), mode: "layer" }).to("1", room),
    noModel: P.CellMove.of({ family: "llama", bytes: 10 * GIB, model: null, fields: fields(), mode: "layer" }).to("1", room),
    tensor: llama(62, { mode: "tensor" }).to("1", room),
    tensorOne: llama(10, { mode: "tensor" }).to("1", room),
    kvOff: llama(10, { fields: fields({ KV_OFFLOAD: "0" }) }).to("1", room),
    shared: llama(62).share({ 0: 5, 1: 30, ram: 27 }, "1", 20, room),
    sharedAll: llama(30).share({ 0: 5, 1: 20, ram: 5 }, "ram", 0, room),
    sharedFloor: llama(40).share({ 0: 5, 1: 30, ram: 5 }, "ram", 0, room),
    sharedOff: llama(10).share({ 0: 5, 1: 5, ram: 0 }, "1", 0, room),
    sharedNone: llama(10).share({ 0: 0, 1: 10, ram: 0 }, "ram", 10, room),
    pinned: P.CellMove.of({ family: "pinned", onCard: "free", cpuOk: true, gpuOk: true, fields: fields({ ENV: "A=1\nCUDA_VISIBLE_DEVICES=0\nB=2" }) }).to("1", room),
    deepseek: P.CellMove.of({ family: "pinned", deviceField: "STRATA_DEVICES", gpuOk: true }).to("1", room),
    pinnedCard: P.CellMove.of({ family: "pinned", gpuOk: true, fields: fields() }).to("0", room),
    pinnedRam: P.CellMove.of({ family: "pinned", cpuOk: true, fields: fields({ ENV: "A=1\nCUDA_VISIBLE_DEVICES=0" }) }).to("ram", room),
    pinnedNoRam: P.CellMove.of({ family: "pinned", cpuOk: false, fields: fields() }).to("ram", room),
    pinnedBack: P.CellMove.of({ family: "pinned", gpuOk: true, fields: fields({ ENV: "TTS_DEVICE=cpu\nCUDA_VISIBLE_DEVICES=" }) }).to("1", room),
    cpuOnly: P.CellMove.of({ family: "pinned", cpuOk: true, gpuOk: false, fields: fields() }).to("0", room),
    vllm: P.CellMove.of({ family: "share", share: VLLM, fields: fields({ ENV: "X=1" }), asksFor: vllmAt(0) }).to("1", room),
    vllmBig: P.CellMove.of({ family: "share", share: VLLM, fields: fields(), asksFor: vllmAt(12) }).to("1", room),
    vllmOwn: P.CellMove.of({ family: "share", share: VLLM, fields: fields({ CPU_OFFLOAD_GB: "20" }), asksFor: vllmAt(12) }).to("1", room),
    vllmSmall: P.CellMove.of({ family: "share", share: VLLM, fields: fields({ CPU_OFFLOAD_GB: "5" }), asksFor: vllmAt(0) }).to("1", room),
    vllmSize: ["ram", "0", "1"].map((id) => P.CellMove.of({ family: "share", share: VLLM, fields: fields(), asksFor: vllmAt(0) }).canSet(id)),
    vllmSizable: [P.CellMove.of({ family: "share", share: VLLM, fields: fields(), asksFor: vllmAt(0) }).sizable, P.CellMove.of({ family: "share", share: VLLM, parallel: true, fields: fields(), asksFor: vllmAt(0) }).sizable, P.CellMove.of({ family: "share", share: VLLM, fields: fields() }).sizable],
    vllmShare: [10.2, 10.3, 0, -3, 500, "x"].map((want) => P.CellMove.of({ family: "share", share: VLLM, fields: fields({ ENV: "A=1" }), asksFor: vllmAt(0) }).share({}, "ram", want, { ramFreeGb: 40 }).fields),
    vllmShareRoom: P.CellMove.of({ family: "share", share: VLLM, fields: fields(), asksFor: vllmAt(0, 500) }).share({}, "ram", 100, { ramFreeGb: 40.3 }).fields.CPU_OFFLOAD_GB,
    vllmShareBlind: P.CellMove.of({ family: "share", share: VLLM, fields: fields(), asksFor: vllmAt(0, 500) }).share({}, "ram", 100, { ramFreeGb: null }).fields.CPU_OFFLOAD_GB,
    vllmShareRidesOver: P.CellMove.of({ family: "share", share: VLLM, fields: fields(), asksFor: vllmAt(0) }).share({}, "ram", 6, { ramFreeGb: 40 }),
    // The plan keeps the speed of the placement it holds: set, kept through a drag let go nowhere, given to the planned cell's facts.
    vllmPlanSpeed: (() => { const plan = new P.MachinePlan(); const laid = P.CellMove.of({ family: "share", share: VLLM, fields: fields(), asksFor: vllmAt(0) }).share({}, "ram", 4, { ramFreeGb: 40 });
      plan.set("c22020", laid); const kept = plan.snapshot(); plan.clear(); const cleared = plan.speed; plan.restore(kept);
      return [laid.speed, plan.facts({ fields: {} }).speed, cleared]; })(),
    llamaSets: ["ram", "1"].map((id) => P.CellMove.of({ family: "llama", fields: fields() }).canSet(id)),
    vllmRam: P.CellMove.of({ family: "share", share: VLLM, fields: fields() }).to("ram", room),
    vllmParallel: P.CellMove.of({ family: "share", share: VLLM, parallel: true, fields: fields() }).to("1", room),
    // Issue #417: an engine of other names, by its own fields; one whose row has no field for the weights in RAM; a family named by an id.
    sharer: P.CellMove.of({ family: "share", share: SHARER, fields: fields({ ENV: "X=1" }), asksFor: sharerAt(12) }).to("1", room),
    sharerKept: P.CellMove.of({ family: "share", share: SHARER, fields: fields({ OFFLOAD_GIB: "20" }), asksFor: sharerAt(12) }).to("1", room).fields,
    sharerHandle: P.CellMove.of({ family: "share", share: SHARER, fields: fields(), asksFor: sharerAt(0) }).share({}, "ram", 10.3, { ramFreeGb: 40 }).fields,
    sharerParallel: P.CellMove.of({ family: "share", share: SHARER, parallel: true, fields: fields() }).to("1", room),
    bare: P.CellMove.of({ family: "share", share: BARE, fields: fields(), asksFor: sharerAt(12) }).to("1", room),
    bareSizable: P.CellMove.of({ family: "share", share: BARE, fields: fields(), asksFor: sharerAt(0) }).sizable,
    byId: P.CellMove.of({ family: "vllm", fields: fields(), asksFor: vllmAt(0) }).to("1", room),
    engine: P.CellMove.of({ family: "", fields: fields() }).to("1", room),
    none: P.CellMove.of(null).to("1", room),
  };
}
{
  const plan = new P.MachinePlan();
  const facts = { how: "spread", bytes: 1, fields: { DEVICE: "", FIT_TARGET: "9", ENV: "" }, asks: ["was"] };
  out.plan = { offFacts: plan.on, key: plan.key(), leaving: plan.leaving() };
  plan.set("c22020", { how: "plan", fields: { DEVICE: "CUDA1", FIT_TARGET: "1", PLACE_THREADS: "1" }, shares: { 1: 5 } }, { evict: ["c22007"], moved: true });
  out.plan.on = plan.on;
  out.plan.leavingOn = plan.leaving();
  out.plan.facts = plan.facts(facts);
  out.plan.changes = plan.changes({ DEVICE: "CUDA0", FIT_TARGET: "1", PLACE_THREADS: "8" });
  out.plan.changesNone = plan.changes({ DEVICE: "CUDA1", FIT_TARGET: "1", PLACE_THREADS: "1" });
  plan.set("c22020", { how: "asks", fields: { ENV: "CUDA_VISIBLE_DEVICES=1\nA=2", DEVICE: "" }, asks: ["new"] });
  out.plan.factsAsks = plan.facts(facts);
  out.plan.changesEmpty = plan.changes({ DEVICE: "CUDA1", ENV: "" });
  const key = plan.key();
  const saved = plan.snapshot();
  plan.clear();
  out.plan.cleared = [plan.on, plan.cellId, plan.fields, plan.key()];
  plan.restore(saved);
  out.plan.restored = [plan.on, plan.key() === key];
  const phase = (s) => s.phase;
  const nodeWith = (me, other) => ({ servers: [{ cellId: "c22020", port: null, phase: me }, ...(other ? [{ cellId: "c22007", port: 22007, phase: other }] : [])] });
  const valid = (moved, evict, node) => { const p = new P.MachinePlan(); p.set("c22020", { how: "plan", fields: { A: "1" } }, { moved, evict }); return p.validFor(node, phase); };
  out.plan.valid = {
    standing: valid(false, [], nodeWith("stopped")), startedSince: valid(false, [], nodeWith("running")), movedHolds: valid(true, [], nodeWith("running")),
    movedStopped: valid(true, [], nodeWith("stopped")), gone: valid(false, [], { servers: [] }), evictHolds: valid(false, ["c22007"], nodeWith("stopped", "running")),
    evictLeft: valid(false, ["c22007"], nodeWith("stopped", "stopped")), evictGone: valid(false, ["c22007"], nodeWith("stopped")),
    // A row that holds the cell's old port is no cell of that name: the plan of c22020 finds nothing there.
    byPort: valid(false, [], { servers: [{ port: 22020, phase: "stopped" }] }),
  };
  const busy = new P.MachinePlan();
  busy.set("c22020", { how: "plan", fields: { A: "1" } }, { moved: true });
  busy.busy = true;
  out.plan.valid.busy = busy.validFor(nodeWith("stopped"), phase);
}
// The pointer, on a document of stand-ins: what is under the pointer is set by each step.
{
  const made = [];
  const listeners = {};
  let under = null;
  const lane = (id) => ({ dataset: { tId: id } });
  const pointAt = (spec) => {
    under = spec ? { closest: (sel) => {
      if (sel === '[data-t="machine-map-lane"]') return spec.lane ? lane(spec.lane) : null;
      if (sel === '[data-t="machine-map-block"]') return spec.block ? { dataset: { machinePick: spec.block } } : null;
      if (sel === P.MachineDrag.BLOCK) return spec.onBlock ? {} : null;
      return null;
    } } : null;
  };
  const docEl = { classes: new Set(), classList: { add: (c) => docEl.classes.add(c), remove: (c) => docEl.classes.delete(c) } };
  const barRect = { left: 100, width: 400 };
  const gripEl = (id) => ({ dataset: { machineGrip: id }, focusCount: 0, focus() { this.focusCount += 1; }, closest: () => ({ querySelector: () => ({ getBoundingClientRect: () => barRect }) }) });
  const grips = { 1: gripEl("1") };
  const doc = {
    documentElement: docEl, body: { appendChild: (el) => made.push(el) },
    createElement: () => { const el = { style: {}, removed: false, remove() { this.removed = true; } }; return el; },
    addEventListener: (type, fn) => { (listeners[type] ||= []).push(fn); },
    elementFromPoint: () => under,
    querySelector: (sel) => { if (sel === ".machine-main") return pane; const m = sel.match(/data-machine-grip="([^"]+)"/); return m ? grips[m[1]] : null; },
  };
  // The pane the list stands in, 800 px tall from y = 100, with 300 px still to scroll up and a browser that stops at 0.
  const frames = [];
  let paneTop = 300;
  let pane = { get scrollTop() { return paneTop; }, set scrollTop(v) { paneTop = Math.max(0, v); }, getBoundingClientRect: () => ({ top: 100, bottom: 900 }) };
  const fieldsOf = () => ({ ENV: "", DEVICE: "", FIT_TARGET: "", TENSOR_SPLIT: "", FIT: "", N_GPU_LAYERS: "", N_CPU_MOE: "", CPU_MOE: "", KV_OFFLOAD: "" });
  const llamaFit = (gb) => ({ how: "spread", family: "llama", bytes: gb * GIB, fields: fieldsOf(), mode: "layer", keepsRam: false });
  const cells = new Map([
    ["c22020", { name: "Hermes", group: "bench", launch: "data-y", stop: "", fit: llamaFit(20) }],
    ["c22021", { name: "Huge", group: "bench", launch: "data-y", stop: "", fit: llamaFit(50) }],
    ["c22007", { name: "gemma", group: "holds", launch: "", stop: "data-s", fit: llamaFit(12) }],
    ["c22005", { name: "whisper", group: "holds", launch: "", stop: "data-s", fit: { how: "card", family: "pinned", cpuOk: false, gpuOk: true, fields: fieldsOf(), bytes: 2 * GIB } }],
    ["c22008", { name: "big", group: "holds", launch: "", stop: "data-s", fit: llamaFit(50) }],
    ["c22030", { name: "reserved", group: "bench", launch: "", stop: "", fit: llamaFit(1) }],
    ["c22031", { name: "coming", group: "coming", launch: "", stop: "data-s", fit: llamaFit(1) }],
    ["c22040", { name: "Giant", group: "bench", launch: "data-y", stop: "", fit: llamaFit(200) }],
  ]);
  const node = { id: "box", cpu: { availableCores: 8, physicalCores: 8, ram: { totalGb: 60, usedGb: 10 } },
                 gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 18432, memoryFreeMiB: 6144 }, { index: 1, memoryTotalMiB: 32768, memoryUsedMiB: 0, memoryFreeMiB: 32768 }],
                 servers: [{ cellId: "c22007", port: 22007, phase: "running", gpuMem: { 0: 12288 } }, { cellId: "c22005", port: 22005, phase: "running", gpuMem: { 0: 2048 } }, { cellId: "c22008", port: 22008, phase: "running", gpuMem: { 0: 1024 } }] };
  const log = [];
  let chosen = "";
  let pageNode = node;
  const plan = new P.MachinePlan();
  const drag = new P.MachineDrag(plan);
  // Where the facts lay the cell: a rule of its own, as simple as the test needs (machine-head.js CellFit is pinned on its own).
  const place = (facts, at) => {
    const free = (at.gpus || []).reduce((sum, g) => sum + Number(g.memoryFreeMiB) / 1024, 0);
    const need = Number(facts.bytes) / GIB;
    return need <= free - 0.5 ? { verdict: "cards", cards: [{ index: "1", gb: need }], ramGb: 0 } : need <= free + 40 ? { verdict: "spill", cards: [{ index: "1", gb: free }], ramGb: need - free } : { verdict: "none", cards: [], ramGb: 0 };
  };
  drag.bind(doc, { cells: () => cells, node: () => pageNode, place, chosenId: () => chosen, choose: (p, node) => { chosen = String(p); log.push(["choose", p, ...(node ? [node] : [])]); }, bring: (p) => log.push(["bring", p]), patch: () => log.push(["patch"]),
                   // The page's stop is the cell's own button clicked: a click the guard of a drag's last click may eat.
                   stop: (p) => { let eaten = false; (listeners.click || []).forEach((fn) => fn({ target: { closest: () => null }, stopPropagation() { eaten = true; }, preventDefault() {} })); log.push(["stop", p, eaten ? "eaten" : "pressed"]); },
                   // The page names a cell by the builder's word (MachinePick.nameOf): told apart here from a name the drag makes up.
                   name: (id) => `${cells.get(id)?.name || "?"} (${id})`,
                   notify: (m) => log.push(["notify", m]), nextFrame: (fn) => { frames.push(fn); return frames.length; } });
  drag.bind(doc, { patch: () => log.push(["second bind"]) });
  const fire = (type, e) => (listeners[type] || []).forEach((fn) => fn(e));
  const pressOn = (cellId, extra = {}) => fire("pointerdown", { button: 0, clientX: 500, clientY: 500, target: { closest: (sel) => (sel === "[data-machine-pick]" ? { dataset: { machinePick: cellId } } : null) }, ...extra });
  const moveTo = (spec, x = 200, y = 100) => { pointAt(spec); fire("pointermove", { buttons: 1, clientX: x, clientY: y, preventDefault() {} }); };
  const release = () => fire("pointerup", {});
  const snap = () => ({ on: plan.on, cellId: plan.cellId, device: plan.fields?.DEVICE ?? null, evict: [...plan.evict], moved: plan.moved, dragging: plan.dragging, busy: drag.busy, chosen });
  const clicked = () => { const e = { stopped: false, stopPropagation() { this.stopped = true; }, preventDefault() {} }; fire("click", e); return e.stopped; };
  out.drag = { binds: (listeners.pointerdown || []).length };
  // A drag told no way to name a cell names it by its cellId, never by a port.
  out.drag.bareName = (() => { const bare = new P.MachineDrag(new P.MachinePlan()); bare.bind({ addEventListener() {} }, {}); return bare.name("c3f9a02b1"); })();
  // The pane comes along: the pointer on its top edge, then still; what lies under it changes as it moves.
  const runFrame = () => frames.shift()?.();
  const point = (spec, y, x = 200) => moveTo(spec, x, y);
  pressOn("c22020"); point({}, 500);
  out.drag.leanMiddle = { waiting: frames.length, top: paneTop };
  runFrame();
  out.drag.leanMiddleRan = { waiting: frames.length, top: paneTop };
  point({}, 500); point({}, 110); point({}, 104);
  out.drag.leanOneFrame = frames.length;
  pointAt({ lane: "gpu-1" });
  runFrame();
  out.drag.leanMoved = { top: paneTop, waiting: frames.length, on: plan.on, device: plan.fields?.DEVICE ?? null };
  paneTop = 0;
  runFrame();
  out.drag.leanAtEnd = { top: paneTop, waiting: frames.length };
  point({}, 104);
  release();
  plan.clear();
  log.length = 0;
  out.drag.leanAfterEnd = (() => { paneTop = 200; runFrame(); return { top: paneTop, waiting: frames.length }; })();
  frames.length = 0;
  pressOn("c22020"); point({}, 895); runFrame();
  out.drag.leanDown = { top: paneTop, waiting: frames.length };
  const realPane = pane; pane = null; runFrame();
  out.drag.leanNoPane = { top: paneTop, waiting: frames.length };
  pane = realPane; frames.length = 0; release(); plan.clear(); log.length = 0; pointAt(null); made.length = 0;
  await (await import("node:timers/promises")).setTimeout(P.MachineDrag.CLICK_MS + 30);

  // A press that does not move: a click, as it was.
  pressOn("c22020"); fire("pointermove", { buttons: 1, clientX: 502, clientY: 501, preventDefault() {} }); release();
  out.drag.still = { ...snap(), swallowed: clicked(), log: log.splice(0) };
  // A cell that cannot be taken.
  pressOn("c22030"); moveTo({ lane: "gpu-1" }); out.drag.noLaunch = [drag.busy, plan.on]; release();
  pressOn("c22031"); moveTo({ lane: "gpu-1" }); out.drag.onItsWay = [drag.busy, plan.on]; release();
  pressOn("c22999"); moveTo({ lane: "gpu-1" }); out.drag.noFacts = [drag.busy, plan.on]; release();
  pressOn("c22020", { button: 2 }); moveTo({ lane: "gpu-1" }); out.drag.rightButton = [drag.busy, plan.on]; release();
  pressOn("c22020", { target: { closest: (sel) => (sel === "[data-model-rate]" ? {} : sel === "[data-machine-pick]" ? { dataset: { machinePick: "c22020" } } : null) } }); moveTo({ lane: "gpu-1" }); out.drag.rating = [drag.busy, plan.on]; release();
  // A cell's row is taken by any place on it but its own buttons.
  const inRow = (...own) => ({ closest: (sel) => (own.includes(sel) ? {} : sel === "[data-machine-pick]" ? { dataset: { machinePick: "c22020", t: "machine-model-launch" } } : null) });
  pressOn("c22020", { target: inRow("[data-machine-own]") }); moveTo({ lane: "gpu-1" }); out.drag.ownButton = [drag.busy, plan.on]; release();
  plan.clear();
  pressOn("c22020", { target: inRow() }); moveTo({ lane: "gpu-1" }); out.drag.fromRow = [drag.busy, plan.on, plan.cellId]; release();
  plan.clear();
  made.length = 0;
  out.drag.taken = [P.MachineDrag.taken(inRow())?.dataset?.machinePick ?? null, P.MachineDrag.taken(inRow("[data-machine-own]")), P.MachineDrag.taken(inRow("[data-model-rate]")), P.MachineDrag.taken({ closest: () => null }), P.MachineDrag.taken(null)];
  log.splice(0);
  // Every lane lit or dim from the moment a cell is taken, by the rule the ring of the lane under the pointer says.
  {
    const lit = (cellId) => {
      pressOn(cellId); moveTo({}, 300, 200);
      const targets = plan.targets && { ...plan.targets };
      const rings = Object.fromEntries(["gpu-0", "gpu-1", "ram"].map((lane) => { moveTo({ lane }, 300, 200); return [lane.replace(/^gpu-/, ""), plan.dropOk]; }));
      fire("keydown", { key: "Escape" });
      return { targets, rings, after: plan.targets };
    };
    out.drag.lit = { small: lit("c22020"), huge: lit("c22021"), pinned: lit("c22005"), giant: lit("c22040") };
    // Issue #163: what a stopped assembly would take is not what it holds — the lanes say where a start may lie, by the machine's own memory.
    const wasChosen = chosen;
    chosen = "c22021";
    out.drag.litChosen = lit("c22020").targets;
    chosen = wasChosen;
    plan.clear(); log.splice(0); made.length = 0;
    out.drag.lies = [P.MachineDrag.lies({ result: { refused: "x" }, verdict: "cards" }), P.MachineDrag.lies({ result: {}, verdict: "none" }),
                     P.MachineDrag.lies({ result: {}, verdict: "spill" }), P.MachineDrag.lies({ result: {}, verdict: "cards" })];
  }
  // A drag onto a card.
  pressOn("c22020"); moveTo({ lane: "gpu-1" }, 300, 200);
  out.drag.during = { ...snap(), tag: made[0]?.textContent, tagAt: made[0]?.style.transform, cls: [...docEl.classes], drop: [plan.drop, plan.dropOk], patches: log.filter((l) => l[0] === "patch").length };
  moveTo({ lane: "gpu-1" }, 310, 210);
  out.drag.samePlace = log.filter((l) => l[0] === "patch").length;
  moveTo({}, 310, 210);
  out.drag.left = snap();
  moveTo({ lane: "gpu-1" }, 300, 200);
  release();
  out.drag.dropped = { ...snap(), tagGone: made[0]?.removed, cls: [...docEl.classes], drop: plan.drop, targets: plan.targets, swallowed: clicked(), next: clicked(), log: log.splice(0).filter((l) => l[0] !== "patch") };
  // Dropped nowhere: back to the plan there was.
  chosen = "";
  const was = plan.key();
  pressOn("c22021"); moveTo({ lane: "gpu-0" }); moveTo({}); release();
  out.drag.nowhere = { same: plan.key() === was, chosen, log: log.splice(0).filter((l) => l[0] !== "patch") };
  // Escape, and the pointer gone.
  pressOn("c22021"); moveTo({ lane: "gpu-0" }); fire("keydown", { key: "Escape" });
  out.drag.escape = { same: plan.key() === was, busy: drag.busy, dragging: plan.dragging, cls: [...docEl.classes] };
  pressOn("c22021"); moveTo({ lane: "gpu-0" }); fire("pointercancel", {});
  out.drag.cancel = { same: plan.key() === was, busy: drag.busy };
  pressOn("c22021"); moveTo({ lane: "gpu-0" }); fire("pointermove", { buttons: 0, clientX: 1, clientY: 1 });
  out.drag.noButtons = { same: plan.key() === was, busy: drag.busy };
  plan.clear(); log.splice(0);
  // Refused: said, and no plan.
  pressOn("c22005"); moveTo({ lane: "ram" }); out.drag.refusedOver = [plan.on, plan.drop, plan.dropOk]; release();
  out.drag.refused = { ...snap(), log: log.splice(0).filter((l) => l[0] !== "patch") };
  // Issue #417: a start over several cards refused says whose engine it is and the field that sets its cards.
  cells.set("c22050", { name: "Sharer", group: "bench", launch: "data-y", stop: "", fit: { how: "asks", family: "share", parallel: true, bytes: 2 * GIB, fields: fieldsOf(),
                                                                                          share: { engine: "Sharer", fields: { cards: "TP_SIZE", offload: "OFFLOAD_GIB" } } } });
  pressOn("c22050"); moveTo({ lane: "gpu-1" }); release();
  out.drag.refusedWords = { on: plan.on, log: log.splice(0).filter((l) => l[0] === "notify") };
  cells.delete("c22050");
  // A running cell moved: its own memory is free where it goes.
  pressOn("c22007"); moveTo({ lane: "gpu-1" }); release();
  out.drag.moved = { ...snap(), log: log.splice(0).filter((l) => l[0] !== "patch") };
  plan.clear();
  // A running cell dropped on the list of models: its own Stop.
  pressOn("c22007"); moveTo({ onBlock: true }); release();
  out.drag.blockAtOnce = log.filter((l) => l[0] === "stop").length;
  // The page's timers are unref'd here (_js_globals.mjs): only a timer of node's own keeps the process waiting for them.
  await (await import("node:timers/promises")).setTimeout(P.MachineDrag.CLICK_MS + 30);
  out.drag.onBlock = { ...snap(), log: log.splice(0).filter((l) => l[0] !== "patch") };
  // A stopped one dropped on the list: nothing.
  pressOn("c22020"); moveTo({ onBlock: true }); release();
  out.drag.standingOnBlock = { ...snap(), log: log.splice(0).filter((l) => l[0] !== "patch") };
  // On a block: one that fits leaves it alone; one that does not takes its place.
  pressOn("c22020"); moveTo({ lane: "gpu-0", block: "c22007" }); release();
  out.drag.fitsBlock = snap();
  plan.clear();
  pressOn("c22021"); moveTo({ lane: "gpu-0", block: "c22007" }); release();
  out.drag.takesBlock = snap();
  plan.clear();
  pressOn("c22008"); moveTo({ lane: "gpu-0", block: "c22008" }); release();
  out.drag.ownBlock = snap();
  plan.clear();
  log.splice(0);
  // A handle, a plan in hand: the share follows the pointer on its bar.
  chosen = "c22021";
  pressOn("c22021"); moveTo({ lane: "gpu-1" }); release();
  const gripPress = (id, extra = {}) => fire("pointerdown", { button: 0, preventDefault() {}, stopPropagation() {}, target: { closest: (sel) => (sel === "[data-machine-grip]" ? { dataset: { machineGrip: id, machineGripFrom: "0", machineGripWhole: "32" } } : null) }, ...extra });
  const before = { ...plan.shares };
  gripPress("1");
  out.drag.gripBusy = drag.busy;
  fire("pointermove", { buttons: 1, clientX: 300, clientY: 0, preventDefault() {} });
  out.drag.grip = { before, after: { ...plan.shares }, target: plan.fields.FIT_TARGET };
  release();
  out.drag.gripDone = drag.busy;
  // A handle whose piece starts further along the bar: the share is what lies past that start.
  gripPress("1", { target: { closest: (sel) => (sel === "[data-machine-grip]" ? { dataset: { machineGrip: "1", machineGripFrom: "8", machineGripWhole: "32" } } : null) } });
  fire("pointermove", { buttons: 1, clientX: 300, clientY: 0, preventDefault() {} });
  out.drag.gripFrom = plan.shares["1"];
  release();
  // Arrow keys on a focused handle.
  const arrow = (key) => { const e = { key, prevented: false, preventDefault() { this.prevented = true; }, target: { closest: (sel) => (sel === "[data-machine-grip]" ? { dataset: { machineGrip: "1", machineGripHolds: "9" } } : null) } }; fire("keydown", e); return e.prevented; };
  const keep = plan.shares["1"];
  out.drag.keys = { right: arrow("ArrowRight"), afterRight: plan.shares["1"] - keep, left: arrow("ArrowLeft"), afterLeft: plan.shares["1"] - keep, other: arrow("a"), focused: grips[1].focusCount };
  // A handle with no plan yet: one is made from where the cell would lie now.
  plan.clear();
  chosen = "c22020";
  gripPress("1");
  fire("pointermove", { buttons: 1, clientX: 200, clientY: 0, preventDefault() {} });
  out.drag.gripFresh = { on: plan.on, cellId: plan.cellId, shares: { ...plan.shares } };
  release();
  // One that cannot be sized, and none at all.
  plan.clear();
  chosen = "c22005";
  gripPress("1"); fire("pointermove", { buttons: 1, clientX: 200, clientY: 0, preventDefault() {} }); release();
  out.drag.gripPinned = plan.on;
  chosen = "";
  gripPress("1"); fire("pointermove", { buttons: 1, clientX: 200, clientY: 0, preventDefault() {} }); release();
  out.drag.gripNone = plan.on;
  // The place buttons are gone (issue #20): a click carrying their old attribute lays no plan — a cell is laid across cards by dragging on the map.
  plan.clear(); log.splice(0); chosen = "";
  const pillClick = { stopped: false, target: { closest: (sel) => (sel === "[data-machine-place]" ? { dataset: { machinePlaceFor: "c22020", machinePlace: "1" } } : null) }, stopPropagation() { this.stopped = true; }, preventDefault() {} };
  fire("click", pillClick);
  out.drag.noPlaceBtn = { on: plan.on, chosen, swallowed: pillClick.stopped, log: log.splice(0) };
  // Not on a machine's page.
  pageNode = null;
  pressOn("c22020"); moveTo({ lane: "gpu-1" }); out.drag.otherPage = [drag.busy, plan.on]; release();
}
// Issue #456: the places beside the lanes (`aside`: the on-demand groups of the list, on-demand-drop.js). A cell the lanes would not take (one on its
// way) is carried there all the same, lays no plan on a lane, and every lane steps back; the place under the pointer is told, its refusal reddens the
// tag, and a drop there is told before the drag lets the carry go; a cancel ends the carry with no drop; a cell the lanes take keeps its lanes; one
// carried for the places alone is no stop on the list of models.
{
  const listeners = {};
  let under = null;
  const tags = [];
  const doc = { documentElement: { classList: { add() {}, remove() {} } }, body: { appendChild: (el) => tags.push(el) },
    createElement: () => { const classes = new Set(); return { style: {}, classes, classList: { toggle: (c, on) => (on ? classes.add(c) : classes.delete(c)) }, remove() {} }; },
    addEventListener: (type, fn) => { (listeners[type] ||= []).push(fn); }, elementFromPoint: () => under, querySelector: () => null };
  const fire = (type, e) => (listeners[type] || []).forEach((fn) => fn(e));
  const fieldsOf = () => ({ ENV: "", DEVICE: "", FIT_TARGET: "", TENSOR_SPLIT: "", FIT: "", N_GPU_LAYERS: "", N_CPU_MOE: "", CPU_MOE: "", KV_OFFLOAD: "" });
  const fit = (gb) => ({ how: "spread", family: "llama", bytes: gb * GIB, fields: fieldsOf(), mode: "layer", keepsRam: false });
  const cells = new Map([
    ["c22020", { name: "Hermes", group: "bench", launch: "data-y", stop: "", fit: fit(10) }],
    ["c22031", { name: "coming", group: "coming", launch: "", stop: "data-s", fit: fit(1) }],
    ["c22032", { name: "stopping", group: "holds", launch: "", stop: "", motion: "stop", fit: fit(1) }],
    ["c22099", { name: "nobody's", group: "coming", launch: "", stop: "data-s", fit: fit(1) }],
  ]);
  const node = { id: "box", cpu: { availableCores: 8, physicalCores: 8, ram: { totalGb: 60, usedGb: 10 } },
                 gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 0, memoryFreeMiB: 24576 }, { index: 1, memoryTotalMiB: 32768, memoryUsedMiB: 0, memoryFreeMiB: 32768 }],
                 servers: [] };
  const place = (facts, at) => ({ verdict: "cards", cards: [{ index: "1", gb: Number(facts.bytes) / GIB }], ramGb: 0 });
  const calls = [];
  const log = [];
  const aside = {
    carries: (id) => { calls.push(["carries", id]); return id !== "c22099"; },
    take: (id, facts) => calls.push(["take", id, facts.group || ""]),
    place: (el) => el?.place || null,
    hover: (at) => { calls.push(["hover", at]); return !!at && at.groupId === "gNo"; },
    drop: (at) => { calls.push(["drop", at]); return Promise.resolve(true); },
    end: () => calls.push(["end"]),
  };
  const plan = new P.MachinePlan();
  const drag = new P.MachineDrag(plan);
  drag.bind(doc, { cells: () => cells, node: () => node, place, choose: (id) => log.push(["choose", id]), patch: () => {}, bring: () => {},
                   stop: (id) => log.push(["stop", id]), notify: (m) => log.push(["notify", m]), nextFrame: () => 0, aside });
  const lane = (id) => ({ closest: (sel) => (sel === '[data-t="machine-map-lane"]' ? { dataset: { tId: id } } : null) });
  const at = (groupId, way = "in") => ({ place: { groupId, way }, closest: () => null });
  const block = { closest: (sel) => (sel === P.MachineDrag.BLOCK ? {} : null) };
  const pressOn = (cellId) => fire("pointerdown", { button: 0, clientX: 500, clientY: 500, target: { closest: (sel) => (sel === "[data-machine-pick]" ? { dataset: { machinePick: cellId } } : null) } });
  const moveTo = (el, x = 200, y = 100) => { under = el; fire("pointermove", { buttons: 1, clientX: x, clientY: y, preventDefault() {} }); };
  const release = () => fire("pointerup", {});
  // The page's timers are unref'd here (_js_globals.mjs): only a timer of node's own keeps the process waiting for them.
  const wait = async () => (await import("node:timers/promises")).setTimeout(P.MachineDrag.CLICK_MS + 30);
  out.aside = {};
  // On its way: the lanes would not take it — the places beside them do.
  pressOn("c22031"); moveTo({ closest: () => null });
  out.aside.taken = { busy: drag.busy, targets: { ...plan.targets }, calls: calls.splice(0) };
  moveTo(lane("gpu-1"));
  out.aside.overLane = { on: plan.on, drop: plan.drop, calls: calls.splice(0) };
  moveTo(at("g1"));
  const tag = tags[tags.length - 1];
  out.aside.overPlace = { on: plan.on, calls: calls.splice(0), refused: tag.classes.has("is-refused") };
  moveTo(at("gNo"));
  out.aside.overRefusing = { calls: calls.splice(0), refused: tag.classes.has("is-refused") };
  moveTo(at("g1"));
  out.aside.backOk = tag.classes.has("is-refused");
  calls.splice(0);
  release();
  out.aside.dropped = { busy: drag.busy, on: plan.on, calls: calls.splice(0), log: log.splice(0) };
  await wait();
  // A cell the lanes take: over a place no plan stands; back on a lane the plan is laid as before, and the release lays it — no drop told.
  pressOn("c22020"); moveTo({ closest: () => null }); calls.splice(0);
  moveTo(at("g1"));
  const overPlace = { on: plan.on, calls: calls.splice(0) };
  moveTo(lane("gpu-1"));
  const overLane = { on: plan.on, calls: calls.splice(0) };
  release();
  out.aside.lanes = { overPlace, overLane, released: calls.splice(0), log: log.splice(0) };
  plan.clear();
  await wait();
  // A cancel ends the carry with no drop.
  pressOn("c22031"); moveTo(at("g1")); calls.splice(0);
  fire("pointercancel", {});
  out.aside.cancel = { busy: drag.busy, calls: calls.splice(0) };
  // One being stopped, which the lanes would not take, is carried too; one the places refuse is not carried at all.
  pressOn("c22032"); moveTo({ closest: () => null });
  out.aside.stopping = [drag.busy, calls.splice(0).filter((c) => c[0] === "take")];
  release(); await wait(); calls.splice(0);
  pressOn("c22099"); moveTo(lane("gpu-1"));
  out.aside.refusedCarry = [drag.busy, plan.on, calls.splice(0)];
  release(); await wait(); calls.splice(0);
  // Carried for the places alone, it is no stop on the list of models.
  pressOn("c22031"); moveTo(block); release(); await wait();
  out.aside.onBlock = { log: log.splice(0), calls: calls.splice(0).map((c) => c[0]) };
  // A drag with no places beside the lanes: one on its way is not carried, as before issue #456.
  const bare = new P.MachineDrag(new P.MachinePlan());
  out.aside.bare = [P.MachineDrag.NO_ASIDE.carries("c1"), P.MachineDrag.NO_ASIDE.place({ place: { groupId: "g1" } }), P.MachineDrag.NO_ASIDE.hover({ groupId: "g1" }),
                    bare.aside === P.MachineDrag.NO_ASIDE];
}
// Issue #127: a llama.cpp move writes where the model lies and nothing else — the threads it gives in the place's own field.
{
  const fields = { ENV: "", DEVICE: "", FIT_TARGET: "", TENSOR_SPLIT: "", FIT: "", N_GPU_LAYERS: "", N_CPU_MOE: "", CPU_MOE: "", KV_OFFLOAD: "" };
  const room = P.MachineRoom.of(NODE);
  const modelOf = (gb) => ({ weightsGb: gb * 0.65, kvGb: gb * 0.3, batchGb: gb * 0.05, layers: 60, experts: 0, expertsGb: 0 });
  const llama = (gb, extra = {}) => P.CellMove.of({ family: "llama", bytes: gb * GIB, model: modelOf(gb), fields, mode: "layer", ...extra });
  const moves = { alone: llama(10).to("1", room), over: llama(62).to("1", room), ram: llama(62).to("ram", room),
                  noModel: P.CellMove.of({ family: "llama", bytes: 10 * GIB, model: null, fields, mode: "layer" }).to("1", room),
                  tensor: llama(62, { mode: "tensor" }).to("1", room), shared: llama(62).share({ 0: 5, 1: 30, ram: 27 }, "1", 20, room) };
  out.placeOnly = Object.fromEntries(Object.entries(moves).map(([name, move]) => [name, Object.keys(move.fields).filter((key) => !PLACE.has(key))]));
  // A kept assembly — the operator's own threads among its settings — carried from a card into RAM by the plan's Start (MachinePlanStart.run
  // saves the config with the plan's fields over it): its settings come out as they went in, its place is the new one.
  const kept = { RUNNER: "llama-server", MODEL_FILE: "m.gguf", CTX_SIZE: "4096", THREADS: "8", THREADS_BATCH: "6", DEVICE: "CUDA0", MAIN_GPU: "0",
                 PLACE_THREADS: "1", FIT_TARGET: "1024", MODEL_NAME: "m" };
  const settings = (config) => Object.fromEntries(Object.entries(config).filter(([key]) => !GROUPED.has(key)));
  const save = async (cellId, move) => {
    const plan = new P.MachinePlan();
    plan.set(cellId, { how: move.how, fields: move.fields, shares: move.shares });
    const bodies = [];
    const start = new P.MachinePlanStart({ save: async (body) => { bodies.push(body); return { ok: true }; }, act: async () => true,
                                           phase: async () => "starting", pause: async () => {}, now: () => 0 });
    await start.run({ plan, config: kept, cacheModels: false });
    return bodies[0].config;
  };
  const intoRam = await save("c22020", moves.over);
  const ontoCard = await save("c22020", moves.alone);
  out.carried = { before: settings(kept), intoRam: settings(intoRam), ontoCard: settings(ontoCard),
                  places: [intoRam.PLACE_THREADS, ontoCard.PLACE_THREADS, intoRam.DEVICE, ontoCard.DEVICE] };
}
// A start.
{
  // `make`: the plan is the launch built under the map, under the builder's key, and the save makes its cell on that machine; `answer` is
  // what the save answers.
  // `reuse`: the launch built under the map is an assembly the machine keeps already (issue #110), and that cell is the one started.
  const run = async ({ phases = {}, failSave = false, failAct = false, refuse = [], evict = [], moved = false, now = null, seen = "starting",
                       make = "", reuse = "", answer = { ok: true }, set = null }) => {
    const log = [];
    const plan = new P.MachinePlan();
    plan.set(make || reuse ? "new" : "c22020", { how: "plan", fields: { DEVICE: "CUDA1", FIT_TARGET: "1" } }, { evict, moved });
    const ticks = { n: 0 };
    const start = new P.MachinePlanStart({
      save: async (body) => { if (failSave) throw new Error("refused"); log.push(["save", body]); return answer; },
      act: async (id, a) => {
        if (failAct) throw new Error("no");
        log.push([a, String(id)]);
        if (refuse.includes(`${a}:${id}`)) return false;
        if (a === "start") phases[id] = [seen];
        return true;
      },
      phase: async (id) => { const list = phases[id] || ["stopped"]; const v = list.length > 1 ? list.shift() : list[0]; log.push(["phase", String(id), v]); return v; },
      name: (id) => ({ c22007: "gemma" }[id] || id),
      pause: async () => { ticks.n += 1; }, now: now || (() => ticks.n),
    });
    try {
      const done = await start.run({ plan, makeOn: make, reuse, config: { MODEL_FILE: "m.gguf", DEVICE: "", THREADS: "8" }, cacheModels: true,
                                     setProvenance: set, made: (key, id) => log.push(["made", key, id]) });
      return { log, ticks: ticks.n, done, leaving: plan.leaving(), moved: plan.moved, cellId: plan.cellId };
    } catch (err) {
      return { log, error: String(err.message), cellId: plan.cellId };
    }
  };
  // What a save that made a cell answers: the cell's name among the rest.
  const NEW = { ok: true, hostId: "box", cellId: "c3f9a02b1" };
  out.start = {
    plain: await run({}),
    evict: await run({ evict: ["c22007", "c22008"], phases: { c22007: ["running", "stopping", "stopped"], c22008: ["stopped"] } }),
    moved: await run({ moved: true, phases: { c22020: ["stopping", "stopped"] } }),
    stuck: await run({ evict: ["c22007"], phases: { c22007: ["running"] }, now: (() => { let t = 0; return () => { t += 60_000; return t; }; })() }),
    failSave: await run({ failSave: true }),
    refusedStart: await run({ refuse: ["start:c22020"], moved: true, evict: ["c22007"], phases: { c22007: ["stopped"], c22020: ["stopped"] } }),
    refusedStop: await run({ refuse: ["stop:c22007"], evict: ["c22007", "c22008"] }),
    unseen: await run({ seen: "stopped", now: (() => { let t = 0; return () => { t += 4000; return t; }; })() }),
    seenError: await run({ seen: "error" }),
    // A kept cell's save that answers another cell's name: the plan's own cell is the one started.
    keptAnswer: await run({ answer: NEW }),
    made: await run({ make: "box", answer: NEW }),
    madeRefused: await run({ make: "box", answer: NEW, refuse: ["start:c3f9a02b1"] }),
    madeFailedSave: await run({ make: "box", failSave: true }),
    madeUnnamed: await run({ make: "box", answer: { ok: true, hostId: "box" } }),
    reused: await run({ reuse: "c5e6f7a8b" }),
    // Issue #205: a launch taken from a saved set carries its mark to the save — beside the config, never in it; a reuse too.
    madeFromSet: await run({ make: "box", answer: NEW, set: { id: "cool", name: "Cool set" } }),
    reusedFromSet: await run({ reuse: "c5e6f7a8b", set: { id: "warm", name: "Warm set" } }),
    fits: ["cards", "card", "free", "unsized", "ram", "rides", "none", "unknown", "spill"].map((v) => P.MachineDrag.fits(v)),
    letGo: ["stopped", "error", "reserved", "", null, "running", "warming", "stopping", "downloading"].map((p) => P.MachinePlanStart.letGo(p)),
    stands: ["stopped", "error", "reserved", "", null, "running", "warming", "stopping", "downloading"].map((p) => P.MachinePlanStart.stands(p)),
  };
  // A start told no way to name a cell says the one that does not let go by its cellId, never by a port.
  out.start.stuckBare = await (async () => {
    let at = 0;
    const bare = new P.MachinePlanStart({ save: async () => ({}), act: async () => true, phase: async () => "running", pause: async () => {}, now: () => { at += 60_000; return at; } });
    try { await bare.waitFor("c22007"); return null; } catch (err) { return String(err.message); }
  })();
  {
    const held = new P.MachinePlan();
    held.set("c22020", { how: "plan", fields: { A: "1" } }, { evict: ["c22007"], moved: true });
    const room = { mark: 1 };
    held.begin(room);
    const during = [held.busy, held.room === room, held.leaving()];
    held.letGone();
    const gone = [held.leaving(), held.moved, held.on];
    held.end();
    const after = [held.busy, held.room, held.on];
    held.begin(room);
    held.clear();
    out.planLife = { during, gone, after, cleared: [held.busy, held.room] };
  }
  {
    // A plan for the launch being built on the page (machine-build.js): no cell of the machine yet, standing under the builder's key.
    const built = new P.MachinePlan();
    built.set("new", { how: "plan", fields: { DEVICE: "CUDA1" } });
    const box = { servers: [{ cellId: "c22007", port: 22007, phase: "running" }] };
    const launch = { cellId: "new", phase: "stopped", virtual: true };
    const before = [built.validFor(box, undefined, launch), built.validFor(box), built.validFor(box, undefined, { ...launch, cellId: "other" })];
    // Its Start made the cell: the plan is that cell's, found by its new name, and the builder's key is nobody's any more.
    built.becomes("c3f9a02b1");
    out.launchPlan = [...before, built.cellId, built.validFor({ servers: [...box.servers, { cellId: "c3f9a02b1", port: null, phase: "stopped" }] }),
                      built.validFor(box, undefined, launch)];
  }
  {
    // #651 step 5 (the coordinator's letter of 2026-12-13): what a start saves is the plan's fields laid over the build (PlannedBuild), laid
    // before anything stops. A build on values keeps its values: the save of its config alone took them away and built them again out of
    // its fields, and a window of 16384 went back to the 8192 its field says.
    const { BuildAliasValues, PlannedBuild } = await import("../static/js/build-values.js");
    const { AliasCatalog } = await import("../static/js/alias-catalog.js");
    const catalog = new AliasCatalog({ groups: [{ id: "g", label: "G" }], unread: 0, roles: [{ id: "context", holder: "u-window" }],
      aliases: [{ id: "u-window", name: "u-window", group: "g", place: 1, template: { type: "number", integer: true, min: 0 },
                  commands: { E1: { words: ["--ctx-size", "{v}"] } } }],
      engineIds: [{ number: "E1", engine: "llama-server", fromCommands: true }] });
    const row = { id: "llama-server", roleFields: { context: ["CTX_SIZE"], "primary-gpu": ["MAIN_GPU"] } };
    const server = (values) => ({ cellId: "c22020", engineId: "E1", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m.gguf", CTX_SIZE: "8192" },
                                  slotValues: values });
    const laidRun = async (build) => {
      const log = [];
      const plan = new P.MachinePlan();
      plan.set("c22020", { how: "plan", fields: { DEVICE: "CUDA1", N_GPU_LAYERS: "auto", MAIN_GPU: "", PLACE_THREADS: "1" } }, { evict: ["c22007"] });
      const start = new P.MachinePlanStart({ save: async (body) => { log.push(["save", body]); return { ok: true }; },
        act: async (id, a) => { log.push([a, String(id)]); return true; }, phase: async (id) => (id === "c22007" ? "stopped" : "starting"),
        pause: async () => {}, now: () => 0 });
      try { return { done: await start.run({ plan, build, cacheModels: false }), log, on: plan.on }; }
      catch (err) { return { error: String(err.message), log, on: plan.on }; }
    };
    out.laid = {
      kept: await laidRun(PlannedBuild.of({ server: server({ "u-window": "16384" }), row, catalog, cell: "gemma" })),
      refused: await laidRun(PlannedBuild.of({ server: server(null), row, catalog, cell: "gemma" })),
      // Issue #720: a launch built under the map names the engine ID the build window picked, on values or on fields alone, and its save
      // names it too; the kept build above names none and stays on the one its record keeps.
      picked: await laidRun(PlannedBuild.made({ config: { RUNNER: "llama-server", MODEL_FILE: "m.gguf" }, values: { "u-window": "16384" },
                                               aliases: new BuildAliasValues(catalog, "E1"), row, cell: "gemma", engineId: "E1" })),
      onFields: await laidRun(PlannedBuild.onFields({ RUNNER: "llama-server", MODEL_FILE: "m.gguf" }, "E1")),
      unnamed: await laidRun(PlannedBuild.onFields({ RUNNER: "llama-server", MODEL_FILE: "m.gguf" })),
    };
    // The plan's button hands the start the build its target read.
    const saved = [];
    const listen = [];
    const bound = new P.MachinePlan();
    new P.MachinePlanStart({ save: async (body) => { saved.push(body); return { ok: true }; }, act: async () => true, phase: async () => "starting" })
      .bind({ addEventListener: (type, fn) => listen.push(fn) }, { plan: bound, confirm: async () => true,
        target: () => ({ build: PlannedBuild.of({ server: server({ "u-window": "16384" }), row, catalog, cell: "gemma" }), cacheModels: true, question: "go?", room: null }) });
    bound.set("c22020", { how: "plan", fields: { DEVICE: "CUDA1" } });
    await Promise.all(listen.map((fn) => fn({ target: { closest: (sel) => (sel === "[data-machine-plan-start]" ? {} : null) }, preventDefault() {} })));
    out.laid.bound = saved;
    // #750: somebody — an agent, another tab — saves the assembly while its plan is asked about, and once more while a neighbour is stopped for it. Each reading of the
    // board is a row of its own. Its Start keeps their record and lays the place over it; with no record sure under it nothing is stopped, saved or started.
    const { SavedTarget } = await import("../static/js/launch-target.js");
    const { MachineMap } = await import("../static/js/machine-head.js");
    const { PlacePlan } = await import("../static/js/place-plan.js");
    const { PlacePreview } = await import("../static/js/place-preview.js");
    // `answers` (preview, target) → what the controller says to the question before a stop; `evict`, `moved` — whom the plan stops.
    const started = async ({ beforeDraw = () => {}, building = () => {}, asked = () => {}, stopping = () => {}, unread = false, laid = false, answers = null, evict = ["c22007"], moved = false }) => {
      const log = [], presses = [], plan = new P.MachinePlan();
      const board = { id: "box", servers: [server({ "u-window": "16384" }), { cellId: "c22007" }] };
      const save = (values, more = {}) => { board.servers[0] = { ...server(values), ...more }; };
      // The name belongs to the last drawing. A new board can arrive before the next drawing (#772).
      const cells = new Map([["c22020", { fullName: "Maker / Model", modelWord: "m.gguf" }], ["c22007", { fullName: "Neighbour" }]]);
      beforeDraw(save);
      const target = new SavedTarget({ build: async (one, cell) => { building(save); return PlannedBuild.of({ server: one, row, catalog, cell }); }, notify: (words) => log.push(["said", words]),
        map: () => new MachineMap(board, { cells, plan }),
        read: async () => {
          log.push(["read"]);
          if (unread) throw new Error("no answer");
          const file = board.servers.find(one => one.cellId === "c22020")?.slotConfig.MODEL_FILE;
          if (file !== "m.gguf") cells.set("c22020", { fullName: file, modelWord: file });
        }, file: one => one.slotConfig.MODEL_FILE, ...(answers ? { refused: (one) => PlacePlan.heldBack(one, preview) } : {}) });
      const builder = { plan, trainNode: () => board, redraw() {}, keptBuild: (one, cell) => PlannedBuild.of({ server: one, row, catalog, cell }) };
      const preview = new PlacePreview(() => { log.push(["may it start"]); return answers(preview, () => PlacePreview.of(builder, { id: "c22020", server: board.servers[0] })); }, () => {});
      const left = new Set();
      new P.MachinePlanStart({ phase: async (id) => (id === "c22007" || left.delete(id) ? "stopped" : "starting"), pause: async () => {}, now: () => 0,
        save: async (body) => { log.push(["save", body.config.CTX_SIZE, body.config.DEVICE, body.values, body.cacheModels]); return { ok: true }; },
        act: async (id, action) => { log.push([action, id]); if (action === "stop") { left.add(id); stopping(save, board); } return true; } })
        .bind({ addEventListener: (type, fn) => presses.push(fn) }, { plan, target: (one) => target.of(one), notify: (words) => log.push(["said", words]),
          confirm: async (question) => { log.push(["ask", question]); asked(save, board); return true; } });
      plan.set("c22020", { how: "plan", fields: { DEVICE: "CUDA1" } }, { target: "1", evict, moved });
      // The page asked of the plan already when the operator presses its Start, and that answer is not the one the start goes by.
      Object.assign(preview, { target: answers && PlacePreview.of(builder, { id: "c22020", server: board.servers[0] }), hostId: "box", report: "r1", key: "as it was" });
      // «Положить сюда» of the step «Place» lays the whole build as the controller worked it out of the record it read then (#753).
      if (laid) plan.applyTrain("c22020", { config: { ...board.servers[0].slotConfig, DEVICE: "CUDA1" }, values: { "u-window": "16384" }, engineId: board.servers[0].engineId, layout: { cards: [1], primary: 1 } },
                                { start: { starts: true }, chosen: { from: null, record: P.MachinePlan.recordOf(board.servers[0]) } });
      await Promise.all(presses.map((fn) => fn({ target: { closest: (sel) => (sel === "[data-machine-plan-start]" ? {} : null) }, preventDefault() {} })));
      return { log, on: plan.on, busy: plan.busy };
    };
    const other = { slotConfig: { RUNNER: "llama-server", MODEL_FILE: "other.gguf", CTX_SIZE: "8192" } };
    out.savedSince = {
      nobody: await started({}),
      asked: await started({ asked: (save) => save({ "u-window": "32768" }, { cacheModels: true }) }),
      stopping: await started({ stopping: (save) => save({ "u-window": "65536" }, { cacheModels: true }) }),
      onFields: await started({ asked: (save) => save(null) }),
      gone: await started({ asked: (save, board) => { board.servers.shift(); } }),
      unread: await started({ unread: true }),
      // #772: what they saved is another model. The operator agreed to the one the question named.
      building: await started({ building: (save) => save({ "u-window": "16384" }, other) }),
      beforeDraw: await started({ beforeDraw: (save) => save({ "u-window": "16384" }, other) }),
      otherAsked: await started({ asked: (save) => save({ "u-window": "16384" }, other) }),
      otherStopping: await started({ stopping: (save) => save({ "u-window": "16384" }, other) }),
      // #753: the step's plan is a whole build. Laid over a record saved anew since, it would write the old settings back.
      laid: await started({ laid: true }),
      laidAsked: await started({ laid: true, asked: (save) => save({ "u-window": "32768" }) }),
      laidStopping: await started({ laid: true, stopping: (save) => save({ "u-window": "65536" }) }),
    };
    // The controller's word once more, right before anything is stopped (#753): `silences` are the four ways it does not come.
    const clock = globalThis.setTimeout, says = (start) => async () => ({ train: {}, start }), SHORT = { starts: false, ram: { shortMiB: 8602 }, card: null, refusal: null };
    const silences = {
      another: async () => { throw Object.assign(new Error("occupants changed"), { data: { error: "occupants changed", key: "trainReload" } }); },
      lost: async () => { throw new TypeError("Failed to fetch"); },
      late: (preview) => { queueMicrotask(preview.late); return new Promise((_, no) => preview.pending.controller.signal.addEventListener("abort", () => no(new DOMException("late", "AbortError")))); },
      // The board's news change the plan's question: the page asks anew and drops the one on its way.
      news: (preview, target) => { if (preview.asks++) return new Promise(() => {}); const signal = preview.pending.controller.signal;
        queueMicrotask(() => preview.mount({ ...target(), evict: [{ cellId: "c22007", pid: 8 }] }, "box", "r2"));
        return new Promise((_, no) => signal.addEventListener("abort", () => no(new DOMException("cut", "AbortError")))); },
    };
    // A wait of 15 s ends when a silence says so.
    const timed = (answers) => (preview, target) => { preview.asks ??= 0; return answers(preview, target); };
    globalThis.setTimeout = (fn, ms, ...more) => (ms === 15000 ? (PlacePreview.prototype.late = fn, 0) : clock(fn, ms, ...more));
    out.wordBeforeStop = { may: await started({ answers: says({ starts: true }) }), mayNot: await started({ answers: says(SHORT) }) };
    for (const [name, answers] of Object.entries(silences)) {
      out.wordBeforeStop[name] = { stops: await started({ answers: timed(answers) }), moves: await started({ answers: timed(answers), evict: [], moved: true }), alone: await started({ answers: timed(answers), evict: [] }) };
    }
    out.wordBeforeStop.older = { stops: await started({ answers: says(undefined) }), alone: await started({ answers: says(undefined), evict: [] }) };
    out.wordBeforeStop.moves = await started({ answers: says({ starts: true }), evict: [], moved: true });
    globalThis.setTimeout = clock;
  }
  {
    // The reader's Important 1 on !1149 (0bc5ae062): the controller is asked which kept cell is the launch of the very build its save
    // sends — the plan's roles laid in its values —, before anything stops. A copy kept on card 1 of two, the launch laid on card 1 again:
    // asked of the build before the plan, the controller named none, the neighbour on card 1 was stopped, and the save met 409.
    const { BuildAliasValues, PlannedBuild } = await import("../static/js/build-values.js");
    const { AliasCatalog } = await import("../static/js/alias-catalog.js");
    const { LaunchTarget } = await import("../static/js/launch-target.js");
    const number = { type: "number", integer: true, min: 0 };
    const catalog = new AliasCatalog({ groups: [{ id: "g", label: "G" }], unread: 0,
      roles: [{ id: "context", holder: "u-window" }, { id: "primary-gpu", holder: "u-main" }],
      aliases: [{ id: "u-window", name: "u-window", group: "g", place: 1, template: number, commands: { E1: { words: ["--ctx-size", "{v}"] } } },
                { id: "u-main", name: "u-main", group: "g", place: 2, template: number, commands: { E1: { words: ["--main-gpu", "{v}"] } } }],
      engineIds: [{ number: "E1", engine: "llama-server", fromCommands: true }] });
    const row = { id: "llama-server", roleFields: { context: ["CTX_SIZE"], "primary-gpu": ["MAIN_GPU"] } };
    const config = { RUNNER: "llama-server", MODEL_FILE: "m.gguf" };
    // The controller as it keeps one assembly of a build on values: its values, whole (AssemblyFields::with_values).
    const said = (values) => JSON.stringify(Object.entries(values || {}).sort());
    // `unread`: the page could not read the aliases and has none kept (AliasCatalogReader.PAGE.data null): the builder's LaunchConfig
    // hands the build no aliases and no values (launch-config.js), whatever the engine ID starts from.
    // `saved`: what somebody saves into the kept copy while the neighbour is stopped for the launch; `lost`: the board cannot be read by then.
    const run = async (copies, { unread = false, saved = null, lost = false } = {}) => {
      const log = [];
      const copy = (values) => copies.find((one) => said(one.values) === said(values))?.cellId ?? null;
      const plan = new P.MachinePlan();
      plan.set("new", { how: "plan", fields: { MAIN_GPU: "1", DEVICE: "CUDA1" } }, { evict: ["c22007"] });
      const before = JSON.stringify(plan.snapshot());
      const values = unread ? null : { "u-window": "8192" };
      const target = await new LaunchTarget({
        launch: () => ({ host: "box", runner: "llama-server", file: "m.gguf", name: "M", fields: {} }),
        config: async () => ({ config, cacheModels: false, values,
          build: PlannedBuild.made({ config, values, aliases: unread ? null : new BuildAliasValues(catalog, "E1"), row, cell: "M" }) }),
        same: async (hostId, asked, values) => { log.push(["same", values]); return { cellId: copy(values) }; },
        map: () => ({ node: {}, launch: {}, cells: new Map([["c22030", { modelWord: "m.gguf" }]]), planQuestion: () => "make it?", sameQuestion: () => "start the kept one?" }),
        seen: (id) => copies.map((one) => ({ cellId: one.cellId, phase: "stopped", engineId: "E1", slotConfig: one.config || config, slotValues: one.values }))
          .find((one) => one.cellId === id) || null,
        read: async () => { log.push(["read"]); if (lost) throw new Error("no answer"); },
        notify: (words) => log.push(["said", words]),
        build: (server, id) => PlannedBuild.of({ server, row, catalog, cell: id }) }).of(plan);
      if (!target) return { done: null, log, intact: JSON.stringify(plan.snapshot()) === before };
      const start = new P.MachinePlanStart({
        save: async (body) => {
          log.push(["save", body.cellId || `on ${body.hostId}`, body.values]);
          if (!body.cellId && copy(body.values)) throw new Error(`409: ${copy(body.values)} is this assembly already`);
          return { ok: true, cellId: body.cellId || "c3f9a02b1" };
        },
        act: async (id, a) => { log.push([a, String(id)]); if (a === "stop" && saved) copies = saved(copies); return true; },
        phase: async (id) => { log.push(["phase", String(id)]); return id === "c22007" ? "stopped" : "starting"; }, pause: async () => {}, now: () => 0 });
      try { return { done: await start.run({ plan, ...target }), log }; } catch (err) { return { done: String(err.message), log }; }
    };
    const onCard = [{ cellId: "c22030", values: { "u-window": "8192", "u-main": "1" } }];
    out.copyOnCard = {
      kept: await run(onCard),
      none: await run([]),
      // #772: the launch is written into the kept copy as the question knew it, never over what somebody saved there while the neighbour was leaving.
      otherModel: await run(onCard, { saved: ([copy]) => [{ ...copy, config: { ...config, MODEL_FILE: "other.gguf" } }] }),
      otherWindow: await run(onCard, { saved: ([copy]) => [{ ...copy, values: { ...copy.values, "u-window": "65536" } }] }),
      gone: await run(onCard, { saved: () => [] }),
      lost: await run(onCard, { lost: true }),
      // The reader's Important 3 on !1149: a new build while the aliases are not read is refused as a kept one is (PlannedBuild.of),
      // before the question, a stop, a save or a start.
      unread: await run([], { unread: true }),
      unreadWords: globalThis.__stubReturns["i18n.t"]("machinePlanUnread", { cell: "M" }),
    };
  }
  {
    // Issue #724: a build is kept on an engine ID, and the page asks the controller which kept cell a launch is with the ID the build
    // window picked — the very ID its save names. A copy kept on E1 is the kept cell of a launch on E1; a launch on E2 of the same
    // model and values is another assembly, saved as a new build on E2, and nothing kept is started instead.
    const { BuildAliasValues, PlannedBuild } = await import("../static/js/build-values.js");
    const { AliasCatalog } = await import("../static/js/alias-catalog.js");
    const { LaunchTarget } = await import("../static/js/launch-target.js");
    const number = { type: "number", integer: true, min: 0 };
    const words = { words: ["--ctx-size", "{v}"] };
    const catalog = new AliasCatalog({ groups: [{ id: "g", label: "G" }], unread: 0, roles: [{ id: "context", holder: "u-window" }],
      aliases: [{ id: "u-window", name: "u-window", group: "g", place: 1, template: number, commands: { E1: words, E2: words } }],
      engineIds: [{ number: "E1", engine: "llama-server", fromCommands: true }, { number: "E2", engine: "llama-server", fromCommands: true }] });
    const row = { id: "llama-server", roleFields: { context: ["CTX_SIZE"] } };
    const config = { RUNNER: "llama-server", MODEL_FILE: "m.gguf" };
    const values = { "u-window": "8192" };
    const kept = { cellId: "c22030", phase: "stopped", engineId: "E1", slotConfig: config, slotValues: values };
    const launchOn = async (engineId) => {
      const log = [];
      const plan = new P.MachinePlan();
      plan.set("new", { how: "plan", fields: {} });
      const target = await new LaunchTarget({
        launch: () => ({ host: "box", runner: "llama-server", file: "m.gguf", name: "M", fields: {}, engineId }),
        config: async () => ({ config, cacheModels: false, values,
          build: PlannedBuild.made({ config, values, aliases: new BuildAliasValues(catalog, engineId), row, cell: "M", engineId }) }),
        same: async (hostId, asked, said, engine) => {
          log.push(["same", engine ?? null]);
          return { cellId: engine === kept.engineId && JSON.stringify(said) === JSON.stringify(kept.slotValues) ? kept.cellId : null };
        },
        map: () => ({ node: {}, launch: {}, cells: new Map([["c22030", { modelWord: "m.gguf" }]]), planQuestion: () => "make it?", sameQuestion: () => "start the kept one?" }),
        seen: (id) => (id === kept.cellId ? kept : null),
        notify: (said) => log.push(["said", said]),
        build: (server, id) => PlannedBuild.of({ server, row, catalog, cell: id }) }).of(plan);
      if (!target) return { done: null, log };
      const start = new P.MachinePlanStart({
        save: async (body) => { log.push(["save", body.cellId || `on ${body.hostId}`, body.engineId ?? null]); return { ok: true, cellId: body.cellId || "c3f9a02b1" }; },
        act: async (id, a) => { log.push([a, String(id)]); return true; },
        phase: async () => "starting", pause: async () => {}, now: () => 0 });
      return { done: await start.run({ plan, ...target }), reuse: target.reuse ?? null, log };
    };
    out.engineIdCopy = { onE1: await launchOn("E1"), onE2: await launchOn("E2") };
  }
  // #696: the matching cell belongs to the group, not the launch being built. A changed answer cancels the command.
  {
    const { LaunchGroup } = await import("../static/js/launch-target.js");
    const { OnDemand } = await import("../static/js/on-demand.js");
    const plan = { key: () => key };
    const target = { reuse: "c1", host: "box", where: "GPU 1", question: "Start c1 on GPU 1?" };
    const writes = [];
    let key, answer, admin, accepted, cellId, refresh, host, beforeMatch;
    const reset = (on, cards = [1]) => {
      key = "plan"; admin = true; accepted = false; cellId = "c1"; host = "box";
      answer = { groups: [{ id: "g1", hostId: host, on, cards, cells: [{ cellId }, { cellId: "c2" }] }] };
      beforeMatch = () => {}; refresh = () => true;
      writes.length = 0;
    };
    const demand = { admin: () => admin, read: () => ({ answer }), groups: () => OnDemand.of(answer),
      refresh: async () => refresh(), switchGroup: (...args) => writes.push(args), switchRefusal: () => "" };
    const match = async () => { beforeMatch(); return cellId === null ? null : { launch: { host }, sameId: cellId }; };
    const guard = new LaunchGroup({ demand, match, confirm: async () => accepted, redraw: () => {} });
    const check = () => guard.allow(plan, target);
    reset(false);
    if (await check() || writes.length) throw Error("cancel must not start");
    accepted = true;
    admin = false;
    if (await check() || writes.length) throw Error("viewer");
    admin = true;
    if (await check() || JSON.stringify(writes) !== '[["g1","switch","",true]]') throw Error("switch only");

    for (const cards of [[1], [0, 1]]) {
      reset(true, cards);
      const kept = await check();
      if (!kept || kept.question !== target.question || !await kept.verify() || writes.length) throw Error("enabled group: ordinary start");
      guard.current = null;
      guard.previewKey = null;
      guard.preview(plan, { host });
      await guard.request;
      const said = guard.preview(plan, { host });
      if (said?.off !== false || JSON.stringify(said.cards) !== JSON.stringify(cards)) throw Error(`an enabled group is told as on, with its cards, and does not mask Power: ${JSON.stringify(said)}`);
    }
    const stale = {
      group: g => g.id = "g2", state: g => g.on = !g.on, cards: g => g.cards = [0], gone: g => g.cells[0].gone = true,
      composition: g => g.cells.pop(), removed: () => answer.groups = [], unread: () => answer = null,
      unknown: g => g.on = null, viewer: () => admin = false, plan: () => key = "other",
      moved: () => host = "other", match: () => cellId = "c2", error: () => cellId = null,
    };
    for (const on of [true, false]) {
      for (const [name, change] of Object.entries(stale)) {
        reset(on);
        accepted = true;
        beforeMatch = () => change(answer.groups[0]);
        const kept = await check();
        if ((kept && await kept.verify()) || writes.length) throw Error("stale " + name);
      }
      reset(on);
      accepted = true;
      refresh = () => false;
      const kept = await check();
      if ((kept && await kept.verify()) || writes.length) throw Error("failed group refresh");
    }
    reset(true);
    answer = {};
    if (await check()) throw Error("missing groups must not mean no group");
    reset(true);
    answer.groups = [];
    const ungrouped = await check();
    if (!await ungrouped.verify()) throw Error("ungrouped start");
    reset(true);
    if (await ungrouped.verify()) throw Error("joined during confirmation");
    const create = await guard.allow(plan, { makeOn: "box" });
    if (await create.verify()) throw Error("a match appeared, no duplicate");
    // #787: whose group is off is said as the list says it, the build by its name and the group by its cards, and never by their codes.
    for (const [cards, named] of [[[1], "GPU 1"], [[0, 1], "GPU 0, 1"]]) {
      reset(false, cards);
      Object.assign(answer.groups[0].cells, [{ cellId: "c2", name: "sierra-a" }, { cellId: "c1", name: "sierra-b" }]);
      guard.previewKey = null;
      guard.preview(plan, { host });
      await guard.request;
      const { words } = guard.preview(plan, { host });
      if (words !== `sierra-b is in the on-demand group ${named}, which is off: switch the group on, and it puts its assemblies on its cards itself.`) throw Error("codes: " + words);
    }
  }
  // The panel's buttons.
  const listeners = [];
  const doc = { addEventListener: (type, fn) => listeners.push([type, fn]) };
  const log = [];
  const plan = new P.MachinePlan();
  let answer = true;
  let saveFails = false;
  let actRefused = false;
  const rooms = [];
  const start = new P.MachinePlanStart({ save: async () => { log.push("save"); rooms.push(plan.room); if (saveFails) throw new Error("refused"); return { ok: true }; },
                                         act: async (id, a) => { log.push(a); return !actRefused; }, phase: async () => "starting" });
  start.bind(doc, { plan, target: (p) => ({ config: {}, cacheModels: false, question: `go ${p.cellId}?`, room: { shown: p.cellId } }), confirm: async (q) => { log.push(q); return answer; }, notify: (m) => log.push(`said ${m}`), redraw: () => log.push("redraw") });
  start.bind(doc, { plan, redraw: () => log.push("second") });
  const press = (attr) => Promise.all(listeners.map(([, fn]) => fn({ target: { closest: (sel) => (sel === attr ? {} : null) }, preventDefault() {} })));
  const lay = () => plan.set("c22020", { how: "plan", fields: { A: "1" } });
  lay();
  await press("[data-machine-plan-start]");
  out.buttons = { binds: listeners.length, ok: [...log], on: plan.on };
  log.length = 0;
  lay(); answer = false;
  await press("[data-machine-plan-start]");
  out.buttons.declined = [[...log], plan.on, plan.busy];
  log.length = 0;
  answer = true; saveFails = true;
  await press("[data-machine-plan-start]");
  out.buttons.failed = [[...log], plan.on, plan.busy];
  log.length = 0;
  saveFails = false; actRefused = true;
  await press("[data-machine-plan-start]");
  out.buttons.refused = [[...log], plan.on, plan.busy, plan.room];
  out.buttons.rooms = [...rooms];
  actRefused = false;
  log.length = 0;
  plan.busy = true;
  await press("[data-machine-plan-start]");
  out.buttons.whileBusy = [...log];
  plan.busy = false;
  await press("[data-machine-plan-cancel]");
  out.buttons.cancel = [[...log], plan.on];
  log.length = 0;
  await press("[data-machine-plan-start]");
  out.buttons.noPlan = [...log];
  await press("[data-other]");
  out.buttons.other = [...log];
  {
    // A target that takes a while (the launch builder's: the cell form filled), the cell its save makes heard as soon as it is named, a
    // second press while the first is asked, and a plan that went while the operator was asked.
    const heard = [];
    const said = [];
    const listen = [];
    const plan2 = new P.MachinePlan();
    const waiting = [];
    const release = () => waiting.splice(0).forEach((resolve) => resolve());
    let asks = 0;
    let gone = false;
    const start2 = new P.MachinePlanStart({ save: async (body) => { heard.push(`save:${body.cellId || `on ${body.hostId}`}`); return { ok: true, cellId: "c3f9a02b1" }; },
                                            act: async (id, a) => { heard.push(`${a}:${id}`); return true; }, phase: async () => "starting" });
    start2.bind({ addEventListener: (type, fn) => listen.push(fn) }, {
      plan: plan2,
      target: (p) => { asks += 1; return new Promise((resolve) => { waiting.push(() => resolve({ makeOn: "box", config: {}, cacheModels: false, question: `make ${p.cellId}?`, room: null })); }); },
      confirm: async (q) => { said.push(q); if (gone) plan2.clear(); return true; },
      redraw: () => heard.push("redraw"),
      made: (key, id) => heard.push(`made:${key}:${id}`),
    });
    const press2 = () => Promise.all(listen.map((fn) => fn({ target: { closest: (sel) => (sel === "[data-machine-plan-start]" ? {} : null) }, preventDefault() {} })));
    plan2.set("new", { how: "plan", fields: { DEVICE: "CUDA1" } });
    const first = press2();
    await Promise.resolve();
    const second = press2();
    await Promise.resolve();
    const whileAsked = { asks, heard: [...heard] };
    release();
    await first;
    await second;
    out.asked = { whileAsked, heard: [...heard], said: [...said], on: plan2.on };
    heard.length = 0; said.length = 0; gone = true;
    plan2.set("new", { how: "plan", fields: { DEVICE: "CUDA1" } });
    const third = press2();
    await Promise.resolve();
    release();
    await third;
    out.asked.gone = { heard: [...heard], said: [...said], on: plan2.on, busy: plan2.busy };
  }
}
const L = (y, top = 100, bottom = 900) => P.PaneLean.at(y, top, bottom);
out.lean = { middle: L(500), topEdge: L(100), halfTop: L(128), bottomEdge: L(900), halfBottom: L(872), past: [L(50), L(990)], low: L(150, 100, 200) };
// The page comes along too: where the pointer leans on the edge of what shows the page and not on the list's pane, the page moves — the
// document on a narrow screen, the page's own body where it scrolls on a wide one; the list's pane first where the pointer is on its edge.
{
  const leanOf = ({ y, builds = false, paneTop = 300, docTop = 400, body = null, paneBox = { top: 100, bottom: 900 } }) => {
    let pane = paneTop;
    let top = docTop;
    const frames = [];
    const overs = [];
    const doc = {
      querySelector: (sel) => ((builds ? sel.includes("[data-machine-legend]") : sel === ".machine-main")
        ? { get scrollTop() { return pane; }, set scrollTop(v) { pane = Math.min(500, Math.max(0, v)); }, getBoundingClientRect: () => ({ left: 0, right: 300, ...paneBox }) }
        : sel === P.MachineDrag.PAGE ? body : null),
      scrollingElement: { get scrollTop() { return top; }, set scrollTop(v) { top = Math.max(0, v); } },
      defaultView: { innerHeight: 900 },
    };
    const d = new P.MachineDrag(new P.MachinePlan());
    Object.assign(d, { doc, nextFrame: (fn) => { frames.push(fn); return frames.length; }, over: (x, yy) => overs.push(yy) });
    d.drag = { pointer: { x: 10, y }, frame: 0 };
    d.leanStep(d.drag);
    return { pane, page: top, body: body ? body.scrollTop : null, waiting: frames.length, overs: overs.length };
  };
  const body = (scrolls) => {
    let at = 200;
    return { scrollHeight: scrolls ? 1500 : 800, clientHeight: 800, get scrollTop() { return at; }, set scrollTop(v) { at = Math.max(0, v); }, getBoundingClientRect: () => ({ top: 60, bottom: 860 }) };
  };
  // A drag from a lane reaches the Assemblies tab. As the panel moves below the map, hit testing must see the exposed lane.
  const tab = { dataset: {}, style: { getPropertyValue: () => "", setProperty(k, v) { this.bottom = v; } },
                querySelector: () => ({ setAttribute(k, v) { tab.expanded = v; } }) };
  tab.parentElement = { querySelectorAll: () => [tab] };
  const label = { closest: () => tab };
  const lane = { dataset: { tId: "ram" }, closest: (s) => s.includes("machine-map-lane") ? lane : null };
  const d = new P.MachineDrag(new P.MachinePlan());
  d.doc = {
    querySelector: (s) => s === ".machine-map" ? { getBoundingClientRect: () => ({ bottom: 275 }) } : tab.dataset.open ? tab : null,
    elementFromPoint: () => tab.style.bottom ? lane : { closest: (s) => s === ".edge-label" ? label : null },
  };
  d.aside = P.MachineDrag.NO_ASIDE;
  const exposed = d.under(90, 190);
  out.drawer = [tab.expanded, tab.style.bottom, exposed.target];
  out.pageLean = {
    lowList: leanOf({ builds: true, y: 290, paneBox: { top: 238, bottom: 291 } }),
    listEnd: leanOf({ builds: true, y: 889, paneBox: { top: 440, bottom: 890 }, paneTop: 500 }),
    narrowUp: leanOf({ y: 20 }),
    middle: leanOf({ y: 450 }),
    atTop: leanOf({ y: 20, docTop: 0 }),
    paneFirst: leanOf({ y: 104 }),
    wideBody: leanOf({ y: 70, body: body(true) }),
    bodyStill: leanOf({ y: 20, body: body(false) }),
    bothEdges: leanOf({ y: 20, paneBox: { top: 10, bottom: 900 } }),
    paneAtEnd: leanOf({ y: 20, paneTop: 0, paneBox: { top: 10, bottom: 900 } }),
    nothing: (() => { const d = new P.MachineDrag(new P.MachinePlan()); d.doc = { querySelector: () => null }; return [d.paneOf(), d.pageOf()]; })(),
  };
}
''' + emit("out")


def section_room(got):
    print("машина после ухода ячеек:")
    r = got["room"]
    check(r["onCard"]["card0"] == [6144, 18432] and r["onCard"]["card1Same"] is True,
          "что держала уходящая на карте, свободно; другая карта та же; negative: исходные числа топологии не тронуты")
    check(r["source"] == "18432", "negative: копия, а не правка: исходная машина как была")
    check(r["onCard"]["ram"] == 20 and r["onCard"]["leaving"] == ["c22007"],
          "negative: RSS ячейки на карте — отображённый файл, RAM она не возвращает; уходящая помечена для рисунка — по своему имени")
    check(r["byPort"] == [0, "18432", 20],
          f"negative: порт ячейку не называет — по старому порту и по порту её работы никто не уходит, ни карта, ни RAM не освобождаются (получено {r['byPort']})")
    check(r["inRam"] == 17, "сборка без карты возвращает свой RSS")
    check(r["kept"] == [0, 0], "ячейка, что держит веса в RAM (keepsRam), возвращает и карту, и свой RSS; boundary: не меньше нуля")
    check(r["keptUnsaid"] == 20, "issue #138: её RSS не сказан — RAM, на которую план мог бы рассчитывать, не возвращается (20 как было); negative: не NaN и не догадка")
    check(r["none"] is True, "negative: никто не уходит — та же машина")
    check(r["blind"] == [None, None, None], "negative: число, которого не сказали, не появляется")
    o = r["of"]
    check([c["index"] for c in o["cards"]] == [0, 1] and o["cards"][1]["freeGb"] == 30 and o["ramFreeGb"] == 40.5 and o["all"] == [0, 1] and o["cores"] == 8,
          "карты по порядку, свободное каждой, RAM, ядра — не больше физических")
    check(o["cards"][0]["ceilingGb"] == 5.75, "потолок карты — свободное без запаса, который llama.cpp оставляет всегда")
    check(r["ofBlind"]["cards"][0]["freeGb"] == 0 and r["ofBlind"]["ramFreeGb"] is None, "negative: карта без чисел — места нет; RAM без чисел — не известно, а не ноль")
    check(r["rooms"]["ids"] == ["0", "1", "ram"] and r["rooms"]["of"]["ram"] == 40.5, "места: карты по порядку, RAM последней")
    check(r["crumb"]["0"] == 0 and r["crumb"]["1"] == 0.53125, "boundary: меньше полугигабайта на карте — места нет: крошка модели не держит ни слоя и только называет карту")


def section_shares(got):
    print("доли:")
    s = got["shares"]
    check(s["drop"] == {"0": 0, "1": 12, "2": 0, "ram": 0}, "сброс на карту, где модель влезает: вся на ней")
    check(s["dropSpill"] == {"0": 10, "1": 20, "2": 5, "ram": 5}, "не влезает: эта карта доверху, другие по порядку, остаток в RAM")
    check(s["dropOver"] == {"0": 10, "1": 20, "2": 5, "ram": 30}, "boundary: больше всего места — занято всё, не больше")
    w = s["fromRam"]
    check(w["s"] == {"0": 6, "1": 4, "2": 0, "ram": 2} and w["whole"] == 12, "больше здесь — сначала из RAM, модель целая")
    w = s["fromCards"]
    check(w["s"] == {"0": 7, "1": 3, "2": 0, "ram": 0} and w["whole"] == 10, "RAM нет — с последней занятой карты, затем с предыдущей")
    w = s["toUsed"]
    check(w["s"] == {"0": 2, "1": 6, "2": 0, "ram": 4} and w["whole"] == 12, "меньше здесь — сначала на занятые карты, RAM не растёт")
    w = s["toRam"]
    check(w["s"] == {"0": 10, "1": 15, "2": 0, "ram": 5} and w["whole"] == 30, "занятые карты полны — в RAM")
    w = s["toIdle"]
    check(w["s"] == {"0": 10, "1": 15, "2": 5, "ram": 30} and w["whole"] == 60, "RAM полна — на незанятую карту: доля не теряется")
    w = s["pastRoom"]
    check(w["s"] == {"0": 10, "1": 5, "2": 0, "ram": 0} and w["whole"] == 15, "boundary: не больше места карты и не больше всей модели")
    w = s["toZero"]
    check(w["s"]["2"] == 0 and w["s"]["0"] + w["s"]["1"] == 10 and w["whole"] == 10, "boundary: ручка в ноль и дальше — карта выходит из модели, а не уходит в минус")
    w = s["cannotGo"]
    check(w["s"]["1"] == 20 and w["whole"] == 65, "negative: другим некуда взять — столько, сколько им некуда деть, остаётся здесь")
    check(s["cards"] == [0, 2], "карты с долей — по возрастанию, без пустых и без RAM")


def section_moves(got):
    print("как ячейка ложится, по семьям раннеров:")
    m = got["moves"]
    check(m["sizable"] == [True, False, False], "доля задаётся рукой только у llama.cpp")
    a = m["alone"]
    check(a["how"] == "plan" and a["fields"]["DEVICE"] == "CUDA1" and a["fields"]["MAIN_GPU"] == "1" and a["fields"]["SPLIT_MODE"] == "" and a["fields"]["N_GPU_LAYERS"] == "auto"
          and a["fields"]["FIT"] == "1" and a["fields"].get("PLACE_THREADS") == "1" and a["fields"]["FIT_TARGET"].isdigit() and a["shares"] == {"1": 10},
          f"влезает на карту: только она, llama.cpp сам подбирает слои, потоков места один (получено {a['fields']})")
    o = m["over"]
    check(o["shares"] == {"0": 5.75, "1": 29.75, "ram": 26.5} and o["fields"]["DEVICE"] == "" and o["fields"]["MAIN_GPU"] == "" and o["fields"]["SPLIT_MODE"] == "layer"
          and o["fields"].get("PLACE_THREADS") == "8" and len(o["fields"]["FIT_TARGET"].split(",")) == 2,
          f"не влезает: эта карта доверху, другая, остаток в RAM; DEVICE пуст — это все карты; часть в RAM считает процессор всеми ядрами (получено {o['shares']}, {o['fields'].get('PLACE_THREADS')})")
    check(m["other"]["shares"]["0"] == 5.75 and m["other"]["shares"]["1"] == 29.75, "сброс на другую карту: она первая, но влезает столько же")
    r = m["ram"]
    check(r == {"how": "ram", "shares": None, "fields": {"N_GPU_LAYERS": "0", "DEVICE": "", "SPLIT_MODE": "", "TENSOR_SPLIT": "", "MAIN_GPU": "", "PLACE_THREADS": "8", "FIT_TARGET": ""}},
          "в RAM: те же поля, что пишет плитка CPU формы (потоки места — ядра машины), и запас карт снят")
    check(m["noCard"] == {"refused": "machineMoveFixed"}, "negative: карты такой нет — отказ, не догадка")
    u = m["unknownSize"]
    check(u["how"] == "spread" and u["fields"]["DEVICE"] == "CUDA1", "boundary: размер не известен — на эту карту, без расчёта долей")
    n = m["noModel"]
    check(n["how"] == "spread" and n["fields"]["N_GPU_LAYERS"] == "auto" and n["fields"]["FIT"] == "1" and n["fields"]["FIT_TARGET"].isdigit() and n["fields"].get("PLACE_THREADS") == "1",
          "заголовок модели не известен — поля те же, путь spread, запас по долям")
    t = m["tensor"]
    check(t["fields"]["SPLIT_MODE"] == "tensor" and t["fields"]["TENSOR_SPLIT"] != "" and t["fields"]["FIT_TARGET"] == "",
          "сборка в tensor на двух картах остаётся в tensor: доли пишутся в TENSOR_SPLIT")
    check(m["tensorOne"]["fields"]["SPLIT_MODE"] == "" and m["tensorOne"]["fields"]["TENSOR_SPLIT"] == "", "boundary: на одной карте делить нечего")
    check(m["kvOff"]["fields"]["KV_OFFLOAD"] == "0", "кэш, который просили держать в RAM, там и остаётся")
    s = m["shared"]
    check(s["shares"] == {"0": 5.75, "1": 20, "ram": 36.25} and s["fields"]["FIT_TARGET"] == "256,10240",
          f"ручка: доля карты меньше — сначала на другую занятую, пока та не полна, остальное в RAM; предел карты равен доле, раз часть в RAM (получено {s['shares']}, {s['fields']['FIT_TARGET']})")
    check(m["sharedAll"]["shares"] == {"0": 5.75, "1": 24.25, "ram": 0} and m["sharedAll"]["fields"].get("PLACE_THREADS") == "1",
          f"ручка RAM в ноль: всё на картах, потоков места снова один (получено {m['sharedAll']['shares']})")
    check(m["sharedFloor"]["shares"]["ram"] == 4.5, "boundary: на карты всё не влезет — в RAM остаётся то, что им некуда деть")
    check(m["sharedOff"]["fields"]["DEVICE"] == "CUDA0" and m["sharedOff"]["shares"]["1"] == 0, "карта в ноль выходит из DEVICE")
    check(m["sharedNone"]["how"] == "ram", "ничего на картах — это ячейка на процессоре")
    p = m["pinned"]
    check(p == {"how": "free", "fields": {"ENV": "A=1\nB=2\nCUDA_VISIBLE_DEVICES=1"}}, "сервер одной карты: закрепление в ENV, прежняя карта снята, чужие строки целы, способ свой (Strata: free)")
    check(m["deepseek"] == {"how": "free", "fields": {"STRATA_DEVICES": "CUDA1"}},
          "перенос Strata · DeepSeek на карту 1 записывает тот же выбор, что и форма сборки")
    po = got["placeOnly"]
    check(len(po) == 6 and all(keys == [] for keys in po.values()),
          f"issue #127: каждое поле, которое пишет перенос llama.cpp, стоит в группе place таблицы contract/assembly.json (получено {po})")
    check(not any(key in move["fields"] for move in (a, o, r, n, t, s, m["sharedAll"]) for key in ("THREADS", "THREADS_BATCH")),
          "negative: ни один перенос не пишет THREADS и THREADS_BATCH — это настройки оператора; до issue #127 писал, и сборка, "
          "перенесённая в RAM или обратно, становилась для контроллера другой")
    c = got["carried"]
    check(c["intoRam"] == c["before"] and c["ontoCard"] == c["before"] and c["before"]["THREADS"] == "8" and c["before"]["THREADS_BATCH"] == "6",
          f"«Старт» плана сохраняет хранимую сборку на новом месте с теми же настройками — и с потоками оператора 8/6 — "
          f"что в RAM, что на карту: та же сборка (получено {c})")
    check(c["places"] == ["8", "1", "", "CUDA1"],
          f"negative: место меняется — потоки места 8 в RAM и 1 на карте, карты свои (получено {c['places']})")
    check(m["pinnedCard"] == {"how": "card", "fields": {"ENV": "CUDA_VISIBLE_DEVICES=0"}}, "способ по умолчанию — card")
    check(m["pinnedRam"] == {"how": "ram", "fields": {"ENV": "A=1\nTTS_DEVICE=cpu\nCUDA_VISIBLE_DEVICES="}}, "умеет процессор — ENV говорит «без карты»")
    check(m["pinnedNoRam"] == {"refused": "machineMoveNeedsCard"}, "negative: не умеет — отказ")
    check(m["pinnedBack"]["fields"]["ENV"] == "CUDA_VISIBLE_DEVICES=1", "с процессора обратно на карту: «TTS_DEVICE=cpu» не остаётся, иначе ячейка так и считала бы на процессоре")
    check(m["cpuOnly"] == {"refused": "machineMoveCpuOnly"}, "negative: раннер только для процессора на карту — отказ")
    v = m["vllm"]
    check(v["how"] == "asks" and v["fields"] == {"ENV": "X=1\nCUDA_VISIBLE_DEVICES=1", "CPU_OFFLOAD_GB": ""} and v["asks"] == [{"index": "X=1\nCUDA_VISIBLE_DEVICES=1", "mib": 1}] and v["over"] is False and v["ridesGb"] == 0,
          f"vLLM: закрепление, и его доля считается заново для новой строки ENV; влезает — всё на карте (получено {v})")
    big = m["vllmBig"]
    check(big["fields"]["CPU_OFFLOAD_GB"] == "12" and big["over"] is False and big["ridesGb"] == 12, "vLLM, веса больше доли карты: сколько нужно остаётся в RAM: иначе он не запустится, а план это скажет")
    check(m["vllmOwn"]["fields"]["CPU_OFFLOAD_GB"] == "20" and m["vllmSmall"]["fields"]["CPU_OFFLOAD_GB"] == "5", "negative: то, что оставил оператор, не отбирается: ни меньше нужного, ни при большой карте")
    check(m["vllmSize"] == [True, False, False] and m["llamaSets"] == [True, True], "ручка у vLLM только на RAM: доля карты — его GPU_MEMORY_UTILIZATION; у llama.cpp — везде")
    check(m["vllmSizable"] == [True, False, False], "negative: tensor-parallel и ячейка, чью долю не посчитать, — без ручки")
    check([x["CPU_OFFLOAD_GB"] for x in m["vllmShare"]] == ["10", "10.5", "", "", "30", ""] and all(x["ENV"] == "A=1" for x in m["vllmShare"]),
          f"ручка: по полгигабайта; 0, минус и не число — пусто; не больше весов; закрепление на месте (получено {m['vllmShare']})")
    check(m["vllmShareRoom"] == "40", "не больше, чем свободно в RAM: шаг не выносит за предел")
    check(m["vllmPlanSpeed"] == [{"now": 20, "full": 100, "slower": 5}, {"now": 20, "full": 100, "slower": 5}, None],
          "план держит оценку скорости той раскладки, что в нём: ручка её даёт, снимок её хранит, факты ячейки её получают; пустой план — null (получено %r)" % (m["vllmPlanSpeed"],))
    check(m["vllmShareBlind"] == "100", "negative: машина не сказала, сколько в RAM свободно: не ноль, а не ограничено")
    check(m["vllmShareRidesOver"]["ridesGb"] == 6 and m["vllmShareRidesOver"]["how"] == "asks", "ручка отдаёт тот же план, что и бросок")
    check(m["vllmRam"] == {"refused": "machineMoveNeedsCard"}
          and m["vllmParallel"] == {"refused": "machineMoveParallel", "holes": {"engine": "vLLM", "field": "TENSOR_PARALLEL"}},
          f"negative: vLLM в RAM и на нескольких картах — отказ по имени; отказ называет движок и его поле карт (получено {m['vllmParallel']})")
    sr = m["sharer"]
    check(sr == {"how": "asks", "fields": {"ENV": "X=1\nCUDA_VISIBLE_DEVICES=1", "OFFLOAD_GIB": "12"}, "asks": [{"index": "X=1\nCUDA_VISIBLE_DEVICES=1", "mib": 1}],
                 "over": False, "ridesGb": 12, "speed": None},
          f"issue #417: движок с долей карты под другими именами полей: закрепление и веса в ОЗУ — в его поле OFFLOAD_GIB, а не в CPU_OFFLOAD_GB (получено {sr})")
    check(m["sharerKept"] == {"ENV": "CUDA_VISIBLE_DEVICES=1", "OFFLOAD_GIB": "20"} and m["sharerHandle"] == {"ENV": "", "OFFLOAD_GIB": "10.5"},
          f"issue #417: то, что оставил оператор, не отбирается, и ручка ОЗУ пишет то же своё поле (получено {m['sharerKept']}, {m['sharerHandle']})")
    check(m["sharerParallel"] == {"refused": "machineMoveParallel", "holes": {"engine": "Sharer", "field": "TP_SIZE"}},
          f"issue #417: отказ на нескольких картах называет свой движок и своё поле карт (получено {m['sharerParallel']})")
    b = m["bare"]
    check(b["fields"] == {"ENV": "CUDA_VISIBLE_DEVICES=1"} and b["over"] is True and b["ridesGb"] == 0 and m["bareSizable"] is False,
          f"negative (issue #417): у строки нет поля для весов в ОЗУ — перенос пишет только закрепление, ручки нет, и план говорит, что веса "
          f"не помещаются, а не прячет их в чужое поле (получено {b}, ручка {m['bareSizable']})")
    check(m["byId"] == {"refused": "machineMoveFixed"},
          f"negative (issue #417): семья по id «vllm» — не семья: доля карты — правило строки, а не имя движка (получено {m['byId']})")
    check(m["engine"] == {"refused": "machineMoveFixed"} and m["none"] == {"refused": "machineMoveFixed"}, "negative: ячейка движка и ячейка без сведений — отказ, а не догадка")


def section_plan(got):
    print("план:")
    p = got["plan"]
    check(p["offFacts"] is False and p["key"] == "" and p["leaving"] == [], "negative: плана нет — никто не уходит, ключ пуст")
    check(p["on"] is True and p["leavingOn"] == ["c22007", "c22020"], "уйдут те, кто уступает, и сама ячейка, если её переносят — по их именам")
    check(p["facts"]["how"] == "plan" and p["facts"]["fields"] == {"DEVICE": "CUDA1", "FIT_TARGET": "1", "ENV": ""} and p["facts"]["asks"] == ["was"] and p["facts"]["bytes"] == 1,
          "сведения глазами плана: способ и поля подменены, чего нет в способе (PLACE_THREADS) не добавлено, остальное как было")
    check(p["factsAsks"]["asks"] == ["new"], "доля vLLM — новая, когда план её назвал")
    check(p["changes"] == ["DEVICE=CUDA1", "PLACE_THREADS=1"], "что поменяется: только то, что отличается от сохранённого")
    check(p["changesNone"] == [], "negative: совпало — менять нечего")
    check(p["changesEmpty"] == ["ENV=CUDA_VISIBLE_DEVICES=1 A=2", 'DEVICE=""'], "многострочное значение в одну строку, пустое — видно, что пустое")
    check(p["cleared"] == [False, "", None, ""] and p["restored"] == [True, True], "снять и вернуть — то же самое")
    v = p["valid"]
    check(v["standing"] is True and v["movedHolds"] is True and v["evictHolds"] is True, "план в силе: стоящая к запуску, работающая к переносу, уступающая ещё держит место")
    check(v["startedSince"] is False and v["movedStopped"] is False and v["gone"] is False and v["evictLeft"] is False and v["evictGone"] is False,
          "negative: ячейка запустилась, остановилась, исчезла; уступающая уже ушла — план больше ничего не значит")
    check(v["byPort"] is False, "negative: строка с прежним портом ячейки — не та ячейка: план ищет её по имени")
    check(v["busy"] is True, "пока запуск его выполняет, план его и переносимая уже остановленная его не отменяет")


def section_lean(got):
    print("панель едет за указателем:")
    l = got["lean"]
    check(l["middle"] == 0 and l["topEdge"] == -1 and l["halfTop"] == -0.5 and l["bottomEdge"] == 1 and l["halfBottom"] == 0.5,
          "у верхнего края вверх, у нижнего вниз, чем ближе, тем быстрее, в середине стоит")
    check(l["past"] == [0, 1], "над панелью указатель на стойке: панель стоит; negative: за нижним краем не быстрее предела")
    check(l["low"] == 0, "negative: панель ниже двух зон краёв не едет: у неё нет середины, и она дёргалась бы от любого движения")
    d = got["drag"]
    check(d["leanMiddle"] == {"waiting": 1, "top": 300} and d["leanMiddleRan"] == {"waiting": 0, "top": 300},
          "указатель в середине панели: кадр проходит, панель стоит, новых кадров нет")
    check(d["leanOneFrame"] == 1, "negative: сколько бы указатель ни двигался, ждёт один кадр")
    check(d["leanMoved"]["top"] == 283 and d["leanMoved"]["waiting"] == 1, "указатель у верхнего края: панель поехала вверх, и следующий кадр ждёт без движения указателя")
    check(d["leanMoved"]["on"] is True and d["leanMoved"]["device"] == "CUDA1",
          "панель поехала — то, что под указателем, прочитано снова: стойка выехала под него, и план нарисован")
    check(d["leanAtEnd"] == {"top": 0, "waiting": 0}, "negative: панель дошла до конца — кадры кончились")
    check(d["leanAfterEnd"]["top"] == 200 and d["leanAfterEnd"]["waiting"] == 0, "negative: кадр после конца перетаскивания панель не двигает")
    check(d["leanDown"]["top"] == 216 and d["leanDown"]["waiting"] == 1, "указатель у нижнего края: панель едет вниз")
    check(d["leanNoPane"] == {"top": 216, "waiting": 0}, "negative: панели на странице нет — кадр молчит и не падает")
    check(got["drawer"] == ["true", "275px", "ram"],
          "перенос с карты открывает панель групп и снова проверяет цель после сдвига панели под карту (#671)")
    pl = got["pageLean"]
    check(pl["lowList"]["pane"] > 300 and pl["lowList"]["overs"] == 1,
          "в низком окне прокручивается даже список высотой 53 px, цель проверяется повторно")
    check(pl["listEnd"]["page"] == 400, "у нижнего края списка групп страница под ним не уезжает")
    check(pl["narrowUp"] == {"pane": 300, "page": 388, "body": None, "waiting": 1, "overs": 1},
          f"указатель у верхнего края окна над панелью: едет страница, под указателем прочитано снова, следующий кадр ждёт (получено {pl['narrowUp']})")
    check(pl["middle"] == {"pane": 300, "page": 400, "body": None, "waiting": 0, "overs": 0}, "negative: указатель посреди окна — ни панель, ни страница не едут")
    check(pl["atTop"] == {"pane": 300, "page": 0, "body": None, "waiting": 0, "overs": 0}, "negative: страница уже в начале — кадры кончились")
    check(pl["paneFirst"] == {"pane": 283, "page": 400, "body": None, "waiting": 1, "overs": 1}, "у края панели едет панель, а не страница")
    check(pl["wideBody"] == {"pane": 300, "page": 400, "body": 185, "waiting": 1, "overs": 1},
          f"на широком экране едет тело страницы, где оно прокручивается; negative: документ стоит (получено {pl['wideBody']})")
    check(pl["bodyStill"]["page"] == 388 and pl["bodyStill"]["body"] == 200, "тело, которому некуда ехать, не в счёт — едет документ")
    check(pl["nothing"] == [None, None], "negative: страницы и панели не знаем — ехать нечему")
    check(pl["bothEdges"] == {"pane": 285, "page": 400, "body": None, "waiting": 1, "overs": 1}, "указатель у края и панели, и окна: едет панель; negative: страница стоит")
    check(pl["paneAtEnd"] == {"pane": 0, "page": 388, "body": None, "waiting": 1, "overs": 1}, "панели ехать некуда — едет страница")


def section_aside(got):
    """Issue #456: the places beside the lanes the rack's drag carries a cell to (the on-demand groups, on-demand-drop.js)."""
    print("указатель: места рядом с полосами (группы по запросу, #456):")
    a = got["aside"]
    check(a["taken"]["busy"] is True and a["taken"]["targets"] == {"0": False, "1": False, "ram": False}
          and a["taken"]["calls"] == [["carries", "c22031"], ["take", "c22031", "coming"], ["hover", None]],
          "сборка в пути, которую полосы не берут, несётся к местам рядом с полосами: места её берут, перенос начат, все полосы отступают")
    check(a["overLane"] == {"on": False, "drop": "", "calls": [["hover", None]]},
          "над полосой такая сборка плана не кладёт и кольца не зажигает; места рядом сказано, что указатель ни над одним из них")
    check(a["overPlace"] == {"on": False, "calls": [["hover", {"groupId": "g1", "way": "in"}]], "refused": False}
          and a["overRefusing"] == {"calls": [["hover", {"groupId": "gNo", "way": "in"}]], "refused": True} and a["backOk"] is False,
          "над местом рядом с полосами плана нет, место сказано; место, которое сборку не берёт, красит метку у указателя, и краска уходит с него")
    check(a["dropped"] == {"busy": False, "on": False, "calls": [["drop", {"groupId": "g1", "way": "in"}], ["end"]], "log": []},
          "отпущенная над местом — ему сказано о броске до конца переноса, потом конец; плана, выбора и остановки нет")
    ln = a["lanes"]
    check(ln["overPlace"] == {"on": False, "calls": [["hover", {"groupId": "g1", "way": "in"}]]}
          and ln["overLane"] == {"on": True, "calls": [["hover", None]]} and ln["released"] == [["end"]] and ln["log"] == [["choose", "c22020"]],
          "сборка, которую берут полосы, над местом рядом — без плана, снова над полосой — план как прежде, и отпущенная там кладёт его; "
          "о броске местам не сказано")
    check(a["cancel"] == {"busy": False, "calls": [["end"]]}, "отменённый перенос кончается без броска")
    check(a["stopping"] == [True, [["take", "c22032", "holds"]]],
          "сборка, чья остановка идёт (полосам её не взять), тоже несётся к местам рядом")
    check(a["refusedCarry"] == [False, False, [["carries", "c22099"]]],
          "negative: сборку, которую не берут ни полосы, ни места рядом, перенос не берёт вовсе")
    check(a["onBlock"] == {"log": [], "calls": ["carries", "take", "hover", "end"]},
          "negative: несомая только к местам рядом сборка, отпущенная на списке моделей, не останавливается — это не перенос полос")
    check(a["bare"] == [False, None, False, True],
          "negative: без мест рядом (NO_ASIDE) перетаскивание прежнее — сборка в пути не несётся")


def section_drag(got):
    print("указатель:")
    d = got["drag"]
    check(d["binds"] == 1, "negative: второй bind ничего не добавляет")
    s = d["still"]
    check(s["on"] is False and s["busy"] is False and s["swallowed"] is False and s["log"] == [], "нажатие без движения — обычный клик: плана нет, клик проходит")
    for key, words in (("noLaunch", "сборка без запуска"), ("onItsWay", "сборка в пути"), ("noFacts", "сборка без сведений"), ("rightButton", "правая кнопка"), ("rating", "кнопка оценки на карточке")):
        check(d[key] == [False, False], f"negative: {words} не тащится")
    du = d["during"]
    check(du["on"] and du["cellId"] == "c22020" and du["device"] == "CUDA1" and du["dragging"] is True and du["busy"] is True, "над картой: план уже нарисован, доска его не перерисует")
    check(du["tag"] == "Hermes (c22020)" and du["tagAt"] == "translate(314px, 188px)" and du["cls"] == ["machine-dragging"] and du["drop"] == ["1", True],
          f"ярлык у указателя назван так, как страница называет ячейку (её name), полоса подсвечена (получено {du['tag']!r})")
    check(d["bareName"] == "c3f9a02b1", "negative: без правила имени перетаскивание называет ячейку её id, а не портом")
    check(d["samePlace"] == du["patches"], "negative: то же место под указателем — без перерисовки")
    check(d["left"]["on"] is False, "ушёл с полосы — плана снова нет, как было")
    dr = d["dropped"]
    check(dr["on"] and dr["cellId"] == "c22020" and dr["chosen"] == "c22020" and dr["dragging"] is False and dr["busy"] is False, "отпустил на карте: план остался, ячейка выбрана")
    check(dr["tagGone"] is True and dr["cls"] == [] and dr["drop"] == "", "ярлык и подсветка убраны")
    check(dr["swallowed"] is True and dr["next"] is False, "клик в конце перетаскивания не выбор; следующий — обычный")
    check(dr["log"] == [["choose", "c22020", "place"], ["bring", "c22020"]],
          "план лёг: ячейка выбрана, её строка приехала в вид, а блок сборки показывает узел «Место», где его строка, «Запустить» или «Перезапустить» "
          "и «Отмена» (issue #104); negative: ни остановки, ни сообщений")
    check(d["nowhere"]["same"] is True and d["nowhere"]["chosen"] == "" and d["nowhere"]["log"] == [], "отпустил мимо: прежний план на месте, выбор не менялся")
    check(d["escape"] == {"same": True, "busy": False, "dragging": False, "cls": []}, "Escape: как будто не брал")
    check(d["cancel"] == {"same": True, "busy": False} and d["noButtons"] == {"same": True, "busy": False}, "указатель потерян, кнопка отпущена вне окна: тоже")
    check(d["refusedOver"] == [False, "ram", False], "над местом, где нельзя: полоса красная, плана нет")
    r = d["refused"]
    check(r["on"] is False and r["log"] == [["notify", "this runner computes on a card only"]], "отпустил там: причина сказана, плана нет")
    rw = d["refusedWords"]
    check(rw == {"on": False, "log": [["notify", "an assembly of Sharer over several cards (TP_SIZE) takes its cards in order: set that in its window"]]},
          f"issue #417: отказ на нескольких картах сказан словами с движком и его полем, а не словами о vLLM (получено {rw})")
    m = d["moved"]
    check(m["on"] and m["moved"] is True and m["device"] == "CUDA1" and m["log"] == [["choose", "c22007", "place"], ["bring", "c22007"]],
          "работающая на другую карту: план переноса, показан узел «Место» с «Перезапустить»")
    check(d["onBlock"]["on"] is False and d["onBlock"]["log"] == [["choose", "c22007"], ["stop", "c22007", "pressed"]],
          f"работающая на блок выбранной модели: сначала её действия в общей области, потом её Stop; защита от клика конца перетаскивания его не съела (получено {d['onBlock']['log']})")
    check(d["blockAtOnce"] == 0, "defect-history (1.3.695, стенд): Stop нажимается после защиты: нажатый сразу, он был съеден, и перетаскивание вниз ничего не делало")
    check(d["standingOnBlock"]["on"] is False and d["standingOnBlock"]["log"] == [], "negative: стоящая на блок — ничего")
    check(d["ownButton"] == [False, False], "negative: нажатие на «Окно сборки», «Запустить» или «Остановить» в строке — перетаскивание не начинается")
    check(d["fromRow"] == [True, True, "c22020"], "строку ячейки тащат наверх, на полосу, как тащили карточку: план лёг")
    check(d["taken"] == ["c22020", None, None, None, None], "что берёт нажатие: строка или блок; negative: своя кнопка внутри, оценка, ничего — не берут")
    check(d["fitsBlock"]["evict"] == [] and d["fitsBlock"]["on"], "модель влезает — блок под указателем не трогает")
    check(d["takesBlock"]["evict"] == ["c22007"], "не влезает, отпущена на блоке — занимает его место")
    check(d["ownBlock"]["evict"] == [], "negative: на собственном блоке уступать некому")
    check(d["gripBusy"] is True and d["gripDone"] is False, "ручка в руке: доска не перерисует")
    g = d["grip"]
    check(g["before"]["1"] != g["after"]["1"] and g["after"]["1"] == 16, f"ручка на середине полосы в 32 ГБ: 16 ГБ (получено {g['after']})")
    check(d["gripFrom"] == 8, "доля — то, что от начала куска: 16-й гигабайт бруска при начале на 8-м — 8 ГБ")
    k = d["keys"]
    check(k["right"] is True and k["afterRight"] == 0.5 and k["left"] is True and k["afterLeft"] == 0 and k["other"] is False and k["focused"] == 2,
          "стрелки двигают на 0,5 ГБ, фокус остаётся на ручке; другие клавиши не её")
    check(d["gripFresh"]["on"] is True and d["gripFresh"]["cellId"] == "c22020" and d["gripFresh"]["shares"]["1"] == 8,
          f"плана ещё нет: он делается из того, куда ячейка легла бы сейчас (получено {d['gripFresh']})")
    check(d["gripPinned"] is False and d["gripNone"] is False, "negative: у сервера одной карты и без выбранной ячейки ручка ничего не делает")
    check(d["otherPage"] == [False, False], "negative: не на странице машины — ничего")
    lit = d["lit"]
    for key, words in (("small", "20 ГБ"), ("huge", "50 ГБ"), ("pinned", "сервер одной карты"), ("giant", "200 ГБ")):
        one = lit[key]
        check(one["targets"] == one["rings"], f"{words}: каждая полоса подсвечена с момента взятия тем же правилом, что кольцо под указателем (получено {one})")
        check(one["after"] is None, f"negative: {words}: перетаскивание кончилось — полосы молчат")
    check(lit["small"]["targets"] == {"0": True, "1": True, "ram": True} and lit["pinned"]["targets"]["ram"] is False,
          f"20 ГБ ляжет на любую полосу; negative: сервер одной карты в RAM — тускло (получено {lit['small']['targets']}, {lit['pinned']['targets']})")
    check(lit["giant"]["targets"] == {"0": False, "1": False, "ram": False},
          f"negative: 200 ГБ не ляжет никуда — тусклы все полосы, и кольцо над каждой красное (получено {lit['giant']['targets']})")
    check(got["drag"]["litChosen"] == lit["small"]["targets"],
          f"defect-history (до 2.1.21, стенд): выбранная остановленная сборка держала свою оценку занятой, и оператор не мог положить на "
          f"пустую карту новую; подсветка полос считается по памяти машины — призрак выбранной сборки их не тёмнит (получено "
          f"{got['drag']['litChosen']})")
    check(d["lies"] == [False, False, True, True], "ляжет: ход не отказан и место есть; negative: отказ или «никуда» — нет")
    check(d["dropped"]["targets"] is None, "negative: отпустил — подсветка полос снята")
    check(d["noPlaceBtn"] == {"on": False, "chosen": "", "swallowed": False, "log": []},
          "negative (issue #20): клик со старым атрибутом пилюли места не кладёт план и не съеден защитой перетаскивания — обработчика пилюль нет, раскладка перетаскиванием")


def section_start(got):
    print("запуск:")
    s = got["start"]
    plain = s["plain"]["log"]
    check([x[0] for x in plain] == ["save", "start", "phase"] and s["plain"]["done"] is True and plain[0][1] == {"cellId": "c22020", "cacheModels": True,
                                                                         "config": {"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "THREADS": "8", "FIT_TARGET": "1"}}
          and plain[1] == ["start", "c22020"],
          "сохраняет весь конфиг с полями плана под именем ячейки и запускает её по имени; negative: другие поля на месте, никого не останавливает, ни машины, ни порта в теле")
    e = s["evict"]["log"]
    check([x for x in e if x[0] == "stop"] == [["stop", "c22007"], ["stop", "c22008"]] and [x[0] for x in e][-3:] == ["save", "start", "phase"]
          and [x[2] for x in e if x[0] == "phase"] == ["running", "stopping", "stopped", "stopped", "starting"] and s["evict"]["ticks"] == 2,
          "сначала останавливает уступающих по их именам, ждёт, пока отпустят память, и только потом сохраняет и запускает")
    check([x[0] for x in s["moved"]["log"]][0] == "stop" and s["moved"]["log"][0][1] == "c22020" and [x[0] for x in s["moved"]["log"]][-3:] == ["save", "start", "phase"], "перенос: сама ячейка останавливается первой")
    check(s["stuck"].get("error") == "gemma did not stop in two minutes" and "save" not in [x[0] for x in s["stuck"]["log"]],
          f"negative: не отпустила за две минуты — сказано именем, каким её называет страница, настройки не тронуты (получено {s['stuck'].get('error')!r})")
    check(s["stuckBare"] == "c22007 did not stop in two minutes", f"negative: без правила имени — её id, а не порт (получено {s['stuckBare']!r})")
    check(s["failSave"].get("error") == "refused" and "start" not in [x[0] for x in s["failSave"]["log"]], "negative: контроллер отказал в сохранении — не запускается")
    check(s["fits"] == [True, True, True, True, True, True, False, False, False], "что значит «влезает, никого не трогая»: веса vLLM в RAM тоже; negative: перелив llama.cpp — повод занять чужое место")
    check(s["letGo"] == [True, True, True, True, True, False, False, False, False], "что значит «отпустила память»")
    check(s["stands"] == [True, False, True, True, True, False, False, False, False], "что значит «стоит, ничего не просили»: ошибка — уже не это")
    rs = s["refusedStart"]
    check(rs["done"] is False and [x[0] for x in rs["log"] if x[0] != "phase"] == ["stop", "stop", "save", "start"] and rs["log"][-1][0] == "start",
          "defect-history (1.3.695, стенд): старт отказан: run говорит «не вышло» и не ждёт старта, которого не будет")
    check(rs["leaving"] == [] and rs["moved"] is False, "отпустившие отпустили: план после отказа — на ячейку, которая стоит, а не на перенос работающей")
    rf = s["refusedStop"]
    check(rf["done"] is False and [x[0] for x in rf["log"]] == ["stop"], "negative: отказ в остановке: дальше никого не трогает, ничего не сохраняет")
    un = s["unseen"]
    check(un["done"] is True and [x[0] for x in un["log"]].count("phase") == 4 and un["ticks"] == 3,
          "старт так и не показан: подождали SEEN_MS (шагами) и отпустили; не вечно")
    check([x[2] for x in s["seenError"]["log"] if x[0] == "phase"] == ["error"] and s["seenError"]["ticks"] == 0, "старт упал и это видно: сразу, не ждём SEEN_MS")
    ka = s["keptAnswer"]
    check(ka["done"] is True and [x for x in ka["log"] if x[0] == "start"] == [["start", "c22020"]] and "made" not in [x[0] for x in ka["log"]] and ka["cellId"] == "c22020",
          "negative: ячейка, что есть, запускается своим именем, даже если ответ сохранения назвал другую; «создана» не слышно")
    md = s["made"]
    check([x[0] for x in md["log"]] == ["save", "made", "start", "phase"] and md["log"][0][1] == {"hostId": "box", "cacheModels": True,
                                                                                                "config": {"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "THREADS": "8", "FIT_TARGET": "1"}},
          f"запуск сборки: сохранение без имени ячейки, с машиной — оно её создаёт; ключ сборки контроллеру не уходит (получено {md['log'][:1]})")
    check(md["log"][1] == ["made", "new", "c3f9a02b1"] and md["log"][2] == ["start", "c3f9a02b1"] and md["done"] is True and md["cellId"] == "c3f9a02b1",
          "созданная ячейка слышна сразу, с ключом, под которым лежал план, и запускается по имени, которое дал контроллер; план теперь её")
    mr = s["madeRefused"]
    check(mr["done"] is False and [x[0] for x in mr["log"]] == ["save", "made", "start"] and mr["cellId"] == "c3f9a02b1",
          "старт созданной отказан: она уже есть — слышно, что создана, а план остаётся на ней: второй Start запустит её, а не создаст ещё одну")
    ru = s["reused"]
    check([x[0] for x in ru["log"]] == ["save", "made", "start", "phase"]
          and ru["log"][0][1] == {"cellId": "c5e6f7a8b", "cacheModels": True,
                                "config": {"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "THREADS": "8", "FIT_TARGET": "1"}}
          and ru["log"][1] == ["made", "new", "c5e6f7a8b"] and ru["log"][2] == ["start", "c5e6f7a8b"] and ru["done"] is True and ru["cellId"] == "c5e6f7a8b",
          "issue #110: сборку, которую машина уже хранит, план записывает на новое место и запускает её саму; negative: новой ячейки нет — "
          "сохранение идёт с именем хранимой, без машины")
    ms = s["madeFromSet"]["log"][0][1]
    check(ms == {"hostId": "box", "cacheModels": True, "setProvenance": {"id": "cool", "name": "Cool set"},
                 "config": {"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "THREADS": "8", "FIT_TARGET": "1"}},
          f"issue #205: запуск из набора несёт его метку сохранению — рядом с конфигом, не полем его: команду и ENV метка не трогает "
          f"(получено {ms})")
    rfs = s["reusedFromSet"]["log"][0][1]
    check(rfs == {"cellId": "c5e6f7a8b", "cacheModels": True, "setProvenance": {"id": "warm", "name": "Warm set"},
                  "config": {"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "THREADS": "8", "FIT_TARGET": "1"}},
          f"issue #205: и хранимую сборку запускают из набора — метка последнего набора перезаписывает прежнюю (получено {rfs})")
    check("setProvenance" not in plain[0][1] and "setProvenance" not in md["log"][0][1] and "setProvenance" not in ru["log"][0][1],
          "negative: запуск не из набора метки не создаёт — телу сохранения нечего добавить, прежняя метка ячейки остаётся при ней")
    mf = s["madeFailedSave"]
    check(mf.get("error") == "refused" and [x[0] for x in mf["log"]] == [] and mf["cellId"] == "new",
          "negative: сохранение не прошло — ячейки нет: «создана» не слышно, ничего не запущено, план остаётся на сборке")
    mu = s["madeUnnamed"]
    check(mu.get("error") == "The controller named no new assembly: nothing was started" and [x[0] for x in mu["log"]] == ["save"] and mu["cellId"] == "new",
          f"negative: ответ сохранения не назвал ячейку — сказано словами, ничего не запущено наугад (получено {mu.get('error')!r})")
    check(got["launchPlan"] == [True, False, False, "c3f9a02b1", True, False],
          "план собираемого запуска жив, пока запуск собран, под ключом сборки; negative: без запуска и с чужим ключом — нет; "
          "старт создал ячейку — план её, по её новому имени, а ключ сборки больше ничей")
    pl = got["planLife"]
    check(pl["during"] == [True, True, ["c22007", "c22020"]], "begin: запуск идёт, машина для рисунка у плана")
    check(pl["gone"] == [[], False, True], "letGone: уступавших больше нет, план жив")
    check(pl["after"] == [False, None, True], "end: план снова у оператора, рисуется по живой машине")
    check(pl["cleared"] == [False, None], "clear снимает и это")
    b = got["buttons"]
    check(b["binds"] == 1, "negative: второй bind ничего не добавляет")
    check(b["ok"] == ["go c22020?", "redraw", "save", "start", "redraw"] and b["on"] is False, "кнопка: вопрос, сохранить, запустить; план снят")
    check(b["declined"] == [["go c22020?"], True, False], "negative: ответил «нет» — ничего, план на месте")
    check(b["failed"] == [["go c22020?", "redraw", "save", "said refused", "redraw"], True, False], "negative: отказ сказан, план на месте, можно повторить")
    check(b["refused"] == [["go c22020?", "redraw", "save", "start", "redraw"], True, False, None],
          "defect-history (1.3.695, стенд): запуск отказан, причину сказал act: план на месте, кнопка снова жива; он исчезал молча с уже изменённым конфигом")
    check(b["rooms"][-1] == {"shown": "c22020"}, "план держит машину, какой её показали, пока запуск идёт")
    check(b["whileBusy"] == [], "negative: идёт запуск — второго не начать")
    check(b["cancel"] == [["redraw"], False], "Отмена снимает план и рисует заново")
    check(b["noPlan"] == [] and b["other"] == [], "negative: без плана и по чужой кнопке — ничего")
    a = got["asked"]
    check(a["whileAsked"] == {"asks": 1, "heard": []}, f"negative: пока собирается то, что нужно старту, второе нажатие — не второй старт (получено {a['whileAsked']})")
    check(a["heard"] == ["redraw", "save:on box", "made:new:c3f9a02b1", "start:c3f9a02b1", "redraw"] and a["said"] == ["make new?"] and a["on"] is False,
          f"цель, которая готовится не сразу, дождана; сохранение на машине создаёт ячейку — слышно сразу; запущена по её имени; план снят (получено {a['heard']})")
    check(a["gone"]["heard"] == [] and a["gone"]["on"] is False and a["gone"]["busy"] is False,
          "negative: план ушёл, пока оператора спрашивали (рисунок не нашёл ячейку), — ничего не сохранено и не запущено")
    laid = got["laid"]
    kept = laid["kept"]
    check(kept.get("done") is True and [x[0] for x in kept["log"]] == ["stop", "save", "start"]
          and [x for x in kept["log"] if x[0] == "save"] == [["save", {"cellId": "c22020", "cacheModels": False,
                                                                       "config": {"RUNNER": "llama-server", "MODEL_FILE": "m.gguf", "CTX_SIZE": "8192",
                                                                                  "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto", "PLACE_THREADS": "1"},
                                                                       "values": {"u-window": "16384"}}]],
          f"#651 шаг 5 (письмо координатора 13.12): старт с карты сборки на значениях несёт её `values` — окно 16384 остаётся при поле "
          f"8192; поля места — в конфиг; negative: тело без `values` сохранение заменяло значениями из полей (получено {kept})")
    check(laid["bound"] == [{"cellId": "c22020", "cacheModels": True, "values": {"u-window": "16384"},
                             "config": {"RUNNER": "llama-server", "MODEL_FILE": "m.gguf", "CTX_SIZE": "8192", "DEVICE": "CUDA1"}}],
          f"кнопка плана отдаёт старту сборку, которую прочла её цель: сохранение несёт значения (получено {laid['bound']})")
    named = {k: [x[1].get("engineId") for x in laid[k]["log"] if x[0] == "save"] for k in ("picked", "onFields", "unnamed")}
    check(named == {"picked": ["E1"], "onFields": ["E1"], "unnamed": [None]} and laid["picked"].get("done") is True
          and [x[1].get("values") for x in laid["picked"]["log"] if x[0] == "save"] == [{"u-window": "16384"}],
          "issue #720: сборка из окна сборки сохраняется с айдишником, который выбрали в окне, — на значениях и на одних полях; "
          f"negative: сборка без айдишника и сохранённая сборка не шлют `engineId` (получено {named})")
    refused = laid["refused"]
    check(refused.get("error", "").startswith("gemma starts by its fields") and refused["log"] == [],
          f"сборка движка, который стартует из команд, без значений: отказ вслух до остановки соседа — никто не остановлен, ничего не "
          f"сохранено и не запущено (получено {refused})")
    since = got["savedSince"]
    ends = lambda window, cache=False: [["save", "8192", "CUDA1", {"u-window": window}, cache], ["start", "c22020"]]  # noqa: E731
    begins, quiet = [["ask", "Stop Neighbour and start Maker / Model on GPU 1?"], ["read"]], {"on": False, "busy": False}
    check(since["nobody"] == {"log": [*begins, ["stop", "c22007"], ["read"], *ends("16384")], **quiet},
          f"#750: старт по плану читает доску после согласия оператора и после остановки соседа (получено {since['nobody']})")
    check(since["asked"] == {"log": [*begins, ["stop", "c22007"], ["read"], *ends("32768", True)], **quiet},
          f"#750: пока оператора спрашивали, сборку сохранил другой: старт сохраняет его окно 32768 и его кэш, своё — только место; "
          f"negative: прежний код писал окно 16384, которое прочёл до вопроса (получено {since['asked']})")
    check(since["stopping"] == {"log": [*begins, ["stop", "c22007"], ["read"], *ends("65536", True)], **quiet},
          f"#750: сборку сохранили, пока останавливали соседа: старт сохраняет окно 65536 и чужой кэш (получено {since['stopping']})")
    check(since["onFields"]["log"][:2] == begins and len(since["onFields"]["log"]) == 3 and since["onFields"]["log"][2][1].startswith("c22020 starts by its fields")
          and since["onFields"]["on"] is True,
          f"#750: другой сохранил сборку без значений: отказ словами до остановки соседа (получено {since['onFields']})")
    check(since["gone"]["log"][:2] == begins and [line[0] for line in since["gone"]["log"][2:]] == ["said"] and since["gone"]["log"][2][1].startswith("The assembly changed."),
          f"#750, negative: сборки на доске больше нет — сказано, ничего не остановлено и не сохранено (получено {since['gone']})")
    check(since["unread"] == {"log": [*begins, ["said", "no answer"]], "on": True, "busy": False},
          f"#750, negative: доска не прочитана — сказано, ничего не остановлено и не сохранено, план цел (получено {since['unread']})")
    changed = ["said", since["gone"]["log"][2][1]]
    check(since["building"] == {"log": [changed], "on": True, "busy": False},
          f"#772: the file changed while reading aliases. No question or actions ({since['building']})")
    check(since["beforeDraw"] == {"log": [changed], "on": True, "busy": False},
          f"#772: the name on screen belongs to another file. No question, stop, save or start ({since['beforeDraw']})")
    check(since["otherAsked"] == {"log": [*begins, changed], "on": True, "busy": False},
          f"#772: пока оператора спрашивали о модели m.gguf, другой сохранил в сборку other.gguf. Страница говорит, что сборка изменилась. "
          f"Сосед не остановлен, ничего не сохранено и не запущено, план на месте (получено {since['otherAsked']})")
    check(since["otherStopping"] == {"log": [*begins, ["stop", "c22007"], ["read"], changed], "on": True, "busy": False},
          f"#772: другую модель сохранили, пока останавливали соседа: сказано, ничего не сохранено и не запущено (получено {since['otherStopping']})")
    sure = {"log": [*begins, ["stop", "c22007"], ["read"], *ends("16384")], **quiet}
    check(since["laid"] == sure, f"#753: план шага «Место» — целая сборка, как её посчитал сервер: старт сохраняет её и запускает (получено {since['laid']})")
    check(since["laidAsked"] == {"log": [*begins, changed], "on": True, "busy": False},
          f"#753: пока оператора спрашивали о плане шага «Место», сборку сохранил другой. План посчитан по прежней записи: страница говорит, что сборка изменилась. "
          f"Сосед не остановлен, ничего не сохранено и не запущено, план на месте (получено {since['laidAsked']})")
    check(since["laidStopping"] == {"log": [*begins, ["stop", "c22007"], ["read"], changed], "on": True, "busy": False},
          f"#753: сборку сохранили, пока останавливали соседа: чужая запись цела, старта нет (получено {since['laidStopping']})")
    word, asks = got["wordBeforeStop"], [begins[0], ["may it start"]]
    check(word["may"] == {"log": [*asks, ["read"], *sure["log"][2:]], **quiet},
          f"#753: сервер ещё раз отвечает, пройдёт ли старт, — после согласия оператора и до остановки соседа (получено {word['may']})")
    check(word["mayNot"] == {"log": [*asks, ["said", "8.4\u00a0GiB of RAM short, the start will not go through. Choose another place or a smaller context window."]], "on": True, "busy": False},
          f"#753, negative: сервер ответил, что старт не пройдёт: названа причина, сосед не остановлен, ничего не сохранено, план на месте (получено {word['mayNot']})")
    # Whoever is to stop stays while nobody says that the start goes: a neighbour of the plan, or the build itself on its way to another place.
    own = [["ask", "Restart Maker / Model on GPU 1?"], ["may it start"]]
    alone = [["ask", "Start Maker / Model on GPU 1?"], ["may it start"], ["read"], *ends("16384")]
    silent = "The machine did not answer the calculation. Whether the assembly fits is not known yet."
    for name, why in (("another", "occupants changed"), ("lost", silent), ("late", silent), ("news", "the question changed meanwhile")):
        # The page asks anew by itself when the news of the board change the question.
        held, got_, anew = ["said", f"Nothing was stopped, and the plan stays. {why}"], word[name], [["may it start"]] * (name == "news")
        check(got_["stops"] == {"log": [*asks, *anew, held], "on": True, "busy": False},
              f"#753, negative: ответа о старте нет ({name}): сосед не остановлен, ничего не сохранено, план на месте, причина сказана (получено {got_['stops']})")
        check(got_["moves"] == {"log": [*own, *anew, held], "on": True, "busy": False},
              f"#753, negative: ответа о старте нет ({name}): сама сборка, которая переезжает, продолжает работать (получено {got_['moves']})")
        check(got_["alone"] == {"log": [*alone[:2], *anew, *alone[2:]], **quiet},
              f"#753: ответа о старте нет ({name}), и план никого не останавливает: старт идёт, отказать может машина (получено {got_['alone']})")
    check(word["older"]["stops"] == {"log": [*asks, ["said", f"Nothing was stopped, and the plan stays. {silent}"]], "on": True, "busy": False} and word["older"]["alone"] == {"log": alone, **quiet},
          f"#753, negative: в ответе нет слова о старте — то же, что молчание (получено {word['older']})")
    check(word["moves"] == {"log": [*own, ["read"], ["stop", "c22020"], ["read"], *ends("16384")], **quiet},
          f"#753: сервер сказал «пройдёт»: работающая сборка останавливается и стартует на новом месте (получено {word['moves']})")
    copy = got["copyOnCard"]
    final = {"u-window": "8192", "u-main": "1"}
    left = [["same", final], ["stop", "c22007"], ["phase", "c22007"], ["read"]]
    check(copy["kept"]["done"] is True and copy["kept"]["log"] == [*left, ["save", "c22030", final], ["start", "c22030"], ["phase", "c22030"]],
          f"Ревью, Important 1: копию спрашивают по сборке, которую шлёт сохранение, — роли плана уже в значениях. Копия на карте 1 из "
          f"двух названа, план запускает её; negative: вопрос без роли карты не находил копию, сосед стоял зря, сохранение получало 409 "
          f"(получено {copy['kept']})")
    for name, what in {"otherModel": "другую модель", "otherWindow": "другое окно", "gone": "удалил эту сборку"}.items():
        check(copy[name]["done"] is False and copy[name]["log"] == [*left, changed],
              f"#772: старт берёт сборку, которая на машине уже есть. Пока останавливали соседа, другой человек сохранил или сделал: {what}. "
              f"Чужая правка цела, старт сказал о ней и не начался (получено {copy[name]})")
    check(copy["lost"]["done"] is False and copy["lost"]["log"] == [*left, ["said", "no answer"]],
          f"#772, negative: доска не прочитана — сказано, ничего не сохранено и не запущено (получено {copy['lost']})")
    check(copy["unread"]["done"] is None and copy["unread"]["log"] == [["said", copy["unreadWords"]]]
          and copy["unreadWords"].startswith("The aliases could not be read") and copy["unread"]["intact"] is True,
          "Ревью, Important 3: алиасы не прочитаны и кэша нет — новой сборке отказ, как сохранённой (PlannedBuild.of): ни вопроса о копии, "
          f"ни остановки, ни сохранения, ни старта, и план цел (получено {copy['unread']})")
    check(copy["none"]["done"] is True and copy["none"]["log"][0] == ["same", final] and copy["none"]["log"][3] == ["save", "on box", final],
          f"negative: копии нет — вопрос и новое сохранение несут одни и те же значения (получено {copy['none']})")
    engine = got["engineIdCopy"]
    on_e1, on_e2 = engine["onE1"], engine["onE2"]
    check(on_e1["log"][0] == ["same", "E1"] and on_e1["reuse"] == "c22030" and ["save", "c22030", None] in on_e1["log"]
          and ["start", "c22030"] in on_e1["log"],
          f"#724: вопрос «уже есть» несёт айдишник движка, который выбрало окно сборки. Копия на E1 — та же сборка, план запускает "
          f"её и не делает новую (получено {on_e1})")
    check(on_e2["log"][0] == ["same", "E2"] and on_e2["reuse"] is None and ["save", "on box", "E2"] in on_e2["log"]
          and not any(line[:2] == ["save", "c22030"] for line in on_e2["log"]),
          f"#724, negative: та же модель и те же значения на E2 — другая сборка. План сохраняет новую сборку на E2 и не трогает "
          f"копию на E1 (получено {on_e2})")


def main():
    node = find_node()
    if node is None:
        print("js machine-plan: SKIPPED — node не найден")
        return 0
    probe = ROOT / "scripts" / ".probe_machine_plan.tmp.mjs"
    probe.write_text(PROBE.replace("__ASSEMBLY__", json.dumps(Contract.table("assembly"))), encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js machine-plan: FAILED — харнесс не отработал")
        print(proc.stdout[-2000:])
        print(proc.stderr[-2000:])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    section_room(got)
    section_shares(got)
    section_moves(got)
    section_plan(got)
    section_drag(got)
    section_aside(got)
    section_lean(got)
    section_start(got)
    # The build says one role in one field (its row's `roleFields`): the other expert field stays unsaid, not written "0" by a set (#651 5.4c).
    check(got["expertStarts"] == [
        {"fields": ["", "1", "0"], "requested": [["c22020", "start"]], "needGb": 13},
        {"fields": ["8", "", "0"], "requested": [["c22020", "start"]], "needGb": 37},
    ], "ручное размещение экспертов переживает перенос на карту и попадает в конфиг перед стартом")
    if _fail:
        print(f"\njs machine-plan FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  -", msg)
        return 1
    print("\njs machine-plan OK: машина после ухода, доли, ходы по семьям раннеров, план, указатель, запуск — значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
