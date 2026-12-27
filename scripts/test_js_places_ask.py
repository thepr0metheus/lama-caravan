#!/usr/bin/env python3
"""What the step «Place» of a machine's page asks the controller, and when; what «Положить сюда» sends and lays (issue #753). The page's own modules
run in node over a controller made up here, which answers when the test says so; the test reads what was sent and what the plan became, never how the
code does it. What a person reads on the step is test_js_place_step.py's.

The question of the places (static/js/places-ask.js, POST /api/cell-places):
  * a saved build is asked by its machine and its cell alone; with a part of its model moved, by the settings of that plan; with a build that stops
    before it, by the place and that build's process; what a guest may not ask is not sent;
  * a new build is asked once it is locked, by the settings a start would keep of it, over the parts applied to it on the train;
  * another build, or another record of the same one, drops what was said: no answer of a former question is laid, however late it comes;
  * a report of the machine that moves a figure the step shows is asked about, one that moves it by less is not; what was said stays meanwhile;
  * one question at a time; no answer is said as none, and asked again at the next report or by the press, never in a circle.

«Положить сюда» (static/js/place-choice.js, POST /api/cell-ram-plan):
  * nothing is laid before the answer, and a refusal lays nothing;
  * the plan is the controller's candidate, a build's that keeps no values staying one on its fields; a running build's is a move;
  * a second place is chosen over what the first one was, so that nothing of the first choice stays;
  * an answer that comes after the plan or the build changed lays nothing.

The plan (static/js/machine-placement.js):
  * the controller's word on the start closes and opens it: refused is closed however the figures read, allowed is open however short they are;
  * a drop on a lane after a choice starts from what the build was before it.

Run: python3 scripts/test_js_places_ask.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import emit  # noqa: E402
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r"""
import "./_js_globals.mjs";
const { MachinePlan } = await import("../static/js/machine-placement.js");
const { DraftTrain, PlacePreview } = await import("../static/js/place-preview.js");
const { PlacesAsk, PlaceQuestion } = await import("../static/js/places-ask.js");
const { PlaceChoice } = await import("../static/js/place-choice.js");
const { PlannedBuild } = await import("../static/js/build-values.js");

const settled = async () => { for (let i = 0; i < 8; i += 1) await new Promise((done) => setImmediate(done)); };
/** A controller that answers when it is told to: `sent` what it was asked, `say(i, answer)` what it says to the i-th question. */
const controller = () => {
  const sent = [], waits = [];
  const write = (path, body, signal) => { sent.push([path, JSON.parse(JSON.stringify(body))]); return new Promise((done, fail) => { waits.push({ done, fail }); signal?.addEventListener?.("abort", () => fail(new Error("aborted"))); }); };
  return { sent, write, say: async (i, answer) => { answer instanceof Error ? waits[i].fail(answer) : waits[i].done(answer); await settled(); } };
};
const question = (key) => new PlaceQuestion([key], () => ({ key }));
const said = (word) => ({ ok: true, word, places: [] });
const out = {};

// ── when it is asked ──
{
  const at = controller();
  let drawn = 0;
  const asks = new PlacesAsk({ write: at.write, draw: () => { drawn += 1; } });
  const steps = [];
  const look = (what) => steps.push([what, asks.state, asks.answer?.word ?? null, at.sent.length, drawn]);
  asks.of(null, "r1"); look("nothing");
  asks.of(question("a"), "r1"); await settled(); look("asked");
  asks.of(question("a"), "r1"); await settled(); look("drawn again");
  await at.say(0, said("one")); look("said");
  asks.of(question("a"), "r1"); await settled(); look("nothing new");
  asks.of(question("a"), "r2"); await settled(); look("another report");
  asks.of(question("a"), "r3"); await settled(); look("a third, the second on its way");
  await at.say(1, said("two")); look("the newest is asked");
  await at.say(2, said("three")); look("said anew");
  asks.of(question("b"), "r3"); await settled(); look("another build");
  asks.of(question("a"), "r3"); await settled(); look("back to the first");
  await at.say(3, said("late")); look("the late answer of the other");
  await at.say(4, said("four")); look("said for the first");
  asks.of(null, "r3"); await settled(); look("the step is shut");
  out.asks = steps;
}
{
  const at = controller();
  const asks = new PlacesAsk({ write: at.write, draw: () => {} });
  const steps = [];
  const look = (what) => steps.push([what, asks.state, asks.error?.message ?? asks.error?.key ?? null, at.sent.length]);
  asks.of(question("a"), "r1"); await settled();
  await at.say(0, new Error("no answer")); look("none came");
  asks.of(question("a"), "r1"); await settled(); look("not asked in a circle");
  asks.again(); await settled(); look("asked by the press");
  await at.say(1, { ok: false, error: "silent", key: "engineMachineSilent" }); look("a refusal");
  asks.of(question("a"), "r2"); await settled(); look("a new report");
  await at.say(2, { ok: true }); look("an answer with no places");
  asks.again(); await settled(); await at.say(3, said("one")); look("said at last");
  asks.of(question("a"), "r3"); await settled(); await at.say(4, new Error("gone")); look("said, then none came");
  out.failures = steps;
}

// ── what is asked ──
const NODE = { id: "box", online: true, cpu: { ram: { totalGb: 60.5, usedGb: 33.4, availableGb: 27.1 } }, gpus: [{ index: 0, available: true, memoryTotalMiB: 24576, memoryFreeMiB: 21197 }, { index: 1, available: true, memoryTotalMiB: 32607, memoryFreeMiB: 9011 }],
  servers: [{ cellId: "c1", phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "a.gguf" }, engineId: "E1" }, { cellId: "c2", pid: 77, phase: "running", slotConfig: {}, engineId: "E1" }] };
const lane = (card, shortGiB = 0) => ({ card, totalBytes: 2 ** 34, freeMiB: 20000, shortGiB });
/** The controller's candidate at `card` (null: the RAM). */
const train = (card, more = {}) => ({ config: { RUNNER: "llama-server", MODEL_FILE: "a.gguf", DEVICE: card === null ? "" : `CUDA${card}` }, values: {}, engineId: "E1",
  layout: { cards: card === null ? [] : [card], primary: card }, memory: { cards: card === null ? [] : [lane(card)], ramWeightsBytes: 0 }, ramShortGiB: 0, ...more });
const OPEN = { starts: true, card: null, ram: null, refusal: null }, SHUT = { starts: false, card: null, ram: { needMiB: 40000, roomMiB: 21000, shortMiB: 19000 }, refusal: null };
/** The page's builder, as the step reads it: the saved build `c1` shown, or a new one that is locked. */
const page = ({ admin = true, launch = null, plan = new MachinePlan(), write = async () => null, node = NODE } = {}) => {
  const b = { plan, host: "box", round: 1, drawn: { inspection: null, estimate: null }, assembly: { current: {}, fixed: !!launch }, redraws: 0, admin: () => admin, trainNode: () => node, trainLaunch: () => launch, starting: () => false };
  b.redraw = () => { b.redraws += 1; };
  b.keptBuild = (server) => PlannedBuild.onFields(server.slotConfig, server.engineId);
  b.train = { write, config: async (one) => ({ build: new PlannedBuild({ config: { ...one.fields }, values: one.values ?? null, engineId: one.engineId }) }), question: ({ slotConfig, slotValues, engineId }) => ({ config: slotConfig, ...(slotValues ? { values: slotValues } : {}), engineId }) };
  Object.defineProperty(b, "constructor", { value: { KEY: "new" } });
  return b;
};
const saved = (b, id = "c1") => PlaceQuestion.saved(b, { id, server: b.trainNode().servers.find((s) => s.cellId === id) });
const LAUNCH = { host: "box", name: "New", engineId: "E1", fields: { RUNNER: "llama-server", MODEL_FILE: "new.gguf" } };
/** The same on an engine ID that starts from values. */
const VALUED = { ...LAUNCH, values: { window: "4096" } };
{
  const planned = (fields, more = {}) => { const plan = new MachinePlan(); plan.set("c1", { fields, how: "" }, more); return plan; };
  const ask = async (q) => (q ? { key: q.key, body: await q.body() } : null);
  const other = { ...NODE, servers: NODE.servers.map((s) => (s.cellId === "c1" ? { ...s, slotConfig: { ...s.slotConfig, N_GPU_LAYERS: "3" } } : s)) };
  out.saved = {
    plain: await ask(saved(page())), other: await ask(saved(page({ node: other }))),
    whole: await ask(saved(page({ plan: planned({ DEVICE: "CUDA0" }, { target: "0" }) }))),
    part: await ask(saved(page({ plan: planned({ MMPROJ_OFFLOAD: "0" }, { target: "ram", part: { kind: "projector" } }) }))),
    evict: await ask(saved(page({ plan: planned({ DEVICE: "CUDA1" }, { target: "1", evict: ["c2"] }) }))),
    guest: await ask(saved(page({ admin: false, plan: planned({ DEVICE: "CUDA1" }, { target: "1", evict: ["c2"], part: { kind: "projector" } }) }))),
  };
  const applied = new MachinePlan();
  applied.applyTrain("new", train(1));
  out.draft = {
    unlocked: await ask(PlaceQuestion.draft(page())), guest: await ask(PlaceQuestion.draft(page({ launch: LAUNCH, admin: false }))),
    locked: await ask(PlaceQuestion.draft(page({ launch: LAUNCH }))), valued: await ask(PlaceQuestion.draft(page({ launch: VALUED }))),
    applied: await ask(PlaceQuestion.draft(page({ launch: VALUED, plan: applied }))), onFields: await ask(PlaceQuestion.draft(page({ launch: LAUNCH, plan: applied }))),
  };
  const report = (over = {}, ram = {}) => PlaceQuestion.report({ ...NODE, ...over, cpu: { ram: { ...NODE.cpu.ram, ...ram } } });
  out.report = { same: report() === report({}, { usedGb: 33.41, availableGb: 27.09 }), ram: report() === report({}, { availableGb: 26.9 }),
    card: report() === report({ gpus: [{ ...NODE.gpus[0], memoryFreeMiB: 20000 }, NODE.gpus[1]] }), run: report() === report({ servers: [NODE.servers[0]] }), silent: report() === report({ online: false }) };
}

// ── «Положить сюда» ──
const plan = (p) => (p.on ? { cell: p.cellId, at: p.destination, moved: p.moved, device: p.train?.config.DEVICE ?? null, values: p.train?.values ?? null, fields: p.launchFields, start: p.start?.starts ?? null, verdict: p.trainPlace()?.verdict ?? null } : null);
{
  const at = controller(), b = page({ write: at.write });
  const choice = new PlaceChoice(b), steps = [];
  const look = (what) => steps.push([what, choice.busy, choice.refusal ? choice.refusal.place : null, plan(b.plan)]);
  choice.lay("c1", "0"); await settled(); look("asked");
  choice.lay("c1", "1"); await settled(); look("a second press while it is asked");
  await at.say(0, { ok: true, train: train(0), start: OPEN }); look("laid");
  choice.lay("c1", "ram"); await settled(); look("another place is asked");
  await at.say(1, { ok: false, error: "no", key: "trainGpu" }); look("refused");
  choice.lay("c1", "1"); await settled(); await at.say(2, { ok: true, train: train(1), start: SHUT }); look("laid, and its start refused");
  b.plan.clear(); look("let go");
  choice.lay("c2", "0"); await settled(); await at.say(3, { ok: true, train: train(0), start: OPEN }); look("a running one");
  out.saves = steps;
  out.sent = at.sent;
}
{
  const at = controller(), p = new MachinePlan();
  p.applyTrain("new", train(1, { values: { split: "none" } }));
  const b = page({ launch: VALUED, plan: p, write: at.write }), choice = new PlaceChoice(b);
  choice.lay("new", "0"); await settled(); await at.say(0, { ok: true, train: train(0), start: OPEN });
  const first = plan(b.plan);
  choice.lay("new", "ram"); await settled(); await at.say(1, { ok: true, train: train(null), start: OPEN });
  out.draftLaid = { first, second: plan(b.plan), sent: at.sent.map(([, body]) => body), from: b.plan.from?.config.DEVICE };
}
{
  const at = controller(), b = page({ write: at.write }), choice = new PlaceChoice(b);
  choice.lay("c1", "0"); await settled();
  b.plan.set("c1", { fields: { DEVICE: "CUDA1" }, how: "" }, { target: "1" });
  await at.say(0, { ok: true, train: train(0), start: OPEN });
  const dropped = plan(b.plan);
  choice.lay("c1", "0"); await settled(); b.host = "other";
  await at.say(1, { ok: true, train: train(0), start: OPEN });
  out.late = { dropped, elsewhere: plan(b.plan), busy: choice.busy };
}

// ── the plan ──
{
  const laid = (start, short) => { const p = new MachinePlan(); p.applyTrain("c1", train(0, { ramShortGiB: short }), { start }); return [p.trainPlace().verdict, p.start]; };
  const over = (start, yields) => { const p = new MachinePlan(); p.applyTrain("c1", train(0, { layout: { cards: [0], primary: 0, yields }, memory: { cards: [lane(0, 3)], ramWeightsBytes: 2 ** 30 } }), { start }); const { verdict, cards, ramGb } = p.trainPlace(); return [verdict, cards[0].gb, ramGb]; };
  out.spills = { itself: over(OPEN, true), byHand: over(OPEN, false), unsaid: over(null, true), shut: over(SHUT, true) };
  out.verdicts = { open: laid(OPEN, 0)[0], openShort: laid(OPEN, 3)[0], shut: laid(SHUT, 0)[0], unsaid: laid(null, 0)[0], unsaidShort: laid(null, 3)[0] };
  const p = new MachinePlan();
  p.applyTrain("c1", train(0), { start: OPEN, chosen: { from: null } });
  const kept = p.snapshot();
  p.set("c1", { fields: { DEVICE: "CUDA1" }, how: "" }, { target: "1" });
  const base = [p.trainBase, p.start];
  p.restore(kept);
  out.dropped = { base, back: [p.from, p.start.starts, p.destination] };
  const applied = new MachinePlan();
  applied.applyTrain("new", train(1));
  applied.set("new", { fields: { DEVICE: "CUDA0" }, how: "" }, { target: "0" });
  out.dropped.applied = applied.trainBase?.config.DEVICE;
}
{
  // What a saved plan is weighed by, and what the weighing says of its start.
  const p = new MachinePlan(), b = page({ plan: p }), server = NODE.servers[0];
  p.applyTrain("c1", train(0), { start: OPEN, chosen: { from: null } });
  const at = controller(), preview = new PlacePreview(at.write, () => {});
  const report = async (word) => { preview.mount(PlacePreview.of(b, { id: "c1", server }), "box", word); await settled(); };
  await report("r1");
  const [, body] = at.sent[0];
  await at.say(0, { ok: true, train: train(0), start: SHUT });
  const shut = [p.start.starts, b.redraws];
  await report("r2"); await at.say(1, { ok: true, train: train(0), start: SHUT });
  out.weighed = { device: body.config.DEVICE, engineId: body.engineId, cellId: body.cellId, shut, same: b.redraws };
  await report("r3"); p.clear(); preview.mount(null, "box", "r3"); await at.say(2, { ok: true, train: train(0), start: OPEN });
  out.weighed.late = p.start;
}
{
  // Right before anything is stopped for the plan's start the controller is asked anew, whatever it said before and whatever is on its way.
  const p = new MachinePlan(), b = page({ plan: p }), server = NODE.servers[0], at = controller(), preview = new PlacePreview(at.write, () => {});
  const none = await preview.startSaid();
  p.applyTrain("c1", train(0), { start: OPEN, chosen: { from: null } });
  preview.mount(PlacePreview.of(b, { id: "c1", server }), "box", "r1"); await settled();
  const heard = ({ start, error }) => [start, error && (error.key || error.message)];
  const once = async (i, answer) => { const asked = preview.startSaid(); await settled(); await at.say(i, answer); return heard(await asked); };
  const no = await once(1, { ok: true, train: train(0), start: SHUT }), kept = p.start.starts;
  // The page draws another question while this one is on its way: its answer is of nobody any more.
  const cut = async (i) => { const asked = preview.startSaid(); await settled(); preview.mount({ ...PlacePreview.of(b, { id: "c1", server }), evict: [{ cellId: "n1", pid: 7 }] }, "box", "r2"); await at.say(i, { ok: true, train: train(0), start: OPEN }); return heard(await asked); };
  out.again = { none: heard(none), no, kept, yes: await once(2, { ok: true, train: train(0), start: OPEN }), older: await once(3, { ok: true, train: train(0) }), silent: await once(4, new Error("no answer")), cut: await cut(5), sent: at.sent.length };
}
out.placements = ["ram", "0", "12"].map(DraftTrain.placement);
"""


class Test:
    def __init__(self):
        self.failures = []

    def same(self, got, want, what):
        if got != want:
            self.failures.append(f"{what}\n    got:  {json.dumps(got, ensure_ascii=False)}\n    want: {json.dumps(want, ensure_ascii=False)}")

    def run(self):
        node = find_node()
        if not node:
            print("test_js_places_ask: SKIPPED (no node)")
            return 0
        probe = ROOT / "scripts" / ".probe_places_ask.tmp.mjs"
        probe.write_text(PROBE + emit("out"), encoding="utf-8")
        try:
            said = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, timeout=120, check=False,
                                  env={**os.environ, "JS_ROOT": str(ROOT), "JS_STUBS": "{}", "TZ": "UTC"})
        finally:
            probe.unlink(missing_ok=True)
        if said.returncode:
            print(f"test_js_places_ask: FAILED\n{said.stderr[-3000:]}")
            return 1
        self.read(json.loads(said.stdout[said.stdout.index("{"):]))
        for failure in self.failures:
            print(f"FAIL: {failure}")
        print("test_js_places_ask: " + (f"{len(self.failures)} FAILED" if self.failures else "OK"))
        return 1 if self.failures else 0

    def read(self, out):
        self.asks(out)
        self.questions(out)
        self.presses(out)
        self.plan(out)

    def asks(self, out):
        self.same(out["asks"], [
            ["nothing", "none", None, 0, 0], ["asked", "asking", None, 1, 0], ["drawn again", "asking", None, 1, 0], ["said", "said", "one", 1, 1],
            ["nothing new", "said", "one", 1, 1], ["another report", "said", "one", 2, 1], ["a third, the second on its way", "said", "one", 2, 1],
            ["the newest is asked", "said", "two", 3, 2], ["said anew", "said", "three", 3, 3], ["another build", "asking", None, 4, 3],
            ["back to the first", "asking", None, 5, 3], ["the late answer of the other", "asking", None, 5, 3], ["said for the first", "said", "four", 5, 4],
            ["the step is shut", "none", None, 5, 4]], "when the places are asked: [what, state, answer, questions sent, drawings]")
        self.same(out["failures"], [
            ["none came", "failed", "no answer", 1], ["not asked in a circle", "failed", "no answer", 1], ["asked by the press", "asking", "no answer", 2],
            ["a refusal", "failed", "engineMachineSilent", 2], ["a new report", "asking", "engineMachineSilent", 3],
            ["an answer with no places", "failed", "the answer names no places", 3], ["said at last", "said", None, 4],
            ["said, then none came", "failed", "gone", 5]], "no answer: [what, state, why, questions sent]")

    def questions(self, out):
        plain = {"hostId": "box", "cellId": "c1"}
        bodies = {name: one and one["body"] for name, one in out["saved"].items()}
        moved = {**plain, "config": {"RUNNER": "llama-server", "MODEL_FILE": "a.gguf", "MMPROJ_OFFLOAD": "0"}, "engineId": "E1"}
        self.same(bodies, {"plain": plain, "other": plain, "whole": plain, "guest": plain, "part": moved,
                           "evict": {**plain, "placement": {"kind": "model", "cards": [1]}, "evict": [{"cellId": "c2", "pid": 77}]}}, "what a saved build is asked by")
        keys = {name: one["key"] for name, one in out["saved"].items()}
        self.same([keys["whole"] == keys["plain"], keys["guest"] == keys["plain"], keys["other"] == keys["plain"], keys["part"] == keys["plain"], keys["evict"] == keys["plain"]],
                  [True, True, False, False, False], "a place that is only chosen is no new question; another record, a part moved or a build that stops is one")
        draft = {name: one and one["body"] for name, one in out["draft"].items()}
        body = {"hostId": "box", "config": {"RUNNER": "llama-server", "MODEL_FILE": "new.gguf"}, "engineId": "E1"}
        self.same(draft["unlocked"], None, "a new build is not asked about before its lock")
        self.same(draft["guest"], None, "a guest's new build is not asked about")
        self.same(draft["locked"], body, "what a new build is asked by")
        self.same(draft["valued"], {**body, "values": {"window": "4096"}}, "what a new build of values is asked by")
        over = {**body, "config": {"RUNNER": "llama-server", "MODEL_FILE": "a.gguf", "DEVICE": "CUDA1"}}
        self.same([draft["applied"], draft["onFields"]], [{**over, "values": {}}, over], "a new build with parts applied on the train is asked over them, and one that keeps no values sends none")
        self.same(out["report"], {"same": True, "ram": False, "card": False, "run": False, "silent": False}, "which report is news")

    def presses(self, out):
        base = {"cell": "c1", "moved": False, "values": None, "fields": {}}
        first = {**base, "at": "0", "device": "CUDA0", "start": True, "verdict": "card"}
        self.same(out["saves"], [
            ["asked", "0", None, None], ["a second press while it is asked", "0", None, None], ["laid", "", None, first],
            ["another place is asked", "ram", None, first], ["refused", "", "ram", first],
            ["laid, and its start refused", "", None, {**first, "at": "1", "device": "CUDA1", "start": False, "verdict": "none"}], ["let go", "", None, None],
            ["a running one", "", None, {**first, "cell": "c2", "moved": True}]], "«Положить сюда» for a saved build: [what, asked for, refused at, the plan]")
        config = {"RUNNER": "llama-server", "MODEL_FILE": "a.gguf"}
        asked = {"hostId": "box", "cellId": "c1", "train": True, "engineId": "E1", "config": config}
        self.same(out["sent"], [["/api/cell-ram-plan", {**asked, "placement": {"kind": "model", "cards": [0]}}], ["/api/cell-ram-plan", {**asked, "placement": {"kind": "model", "place": "ram"}}],
                                ["/api/cell-ram-plan", {**asked, "placement": {"kind": "model", "cards": [1]}}],
                                ["/api/cell-ram-plan", {**asked, "cellId": "c2", "config": {}, "placement": {"kind": "model", "cards": [0]}}]], "what the press sends")
        laid = out["draftLaid"]
        over = {"RUNNER": "llama-server", "MODEL_FILE": "a.gguf", "DEVICE": "CUDA1"}
        self.same([body["config"] for body in laid["sent"]], [over, over], "both choices of a new build start from the parts applied on the train, the second not from the first")
        self.same([body["values"] for body in laid["sent"]], [{"split": "none"}] * 2, "and so do its values")
        self.same([body["placement"] for body in laid["sent"]], [{"kind": "model", "cards": [0]}, {"kind": "model", "place": "ram"}], "the places a new build is asked at")
        self.same(["cellId" in body for body in laid["sent"]], [False, False], "a new build has no cell to be asked by")
        self.same([laid["first"]["at"], laid["second"]["at"], laid["from"]], ["0", "ram", "CUDA1"], "what a new build's plan is, and what the next choice starts from")
        self.same(out["late"]["dropped"]["at"], "1", "a plan laid by the hand meanwhile stays")
        self.same([out["late"]["elsewhere"]["at"], out["late"]["busy"]], ["1", ""], "an answer that comes when another machine is shown lays nothing")

    def plan(self, out):
        self.same(out["verdicts"], {"open": "card", "openShort": "unknown", "shut": "none", "unsaid": "card", "unsaidShort": "none"},
                  "the controller's word decides whether a plan can start; without it the figures do. A start that is allowed over a shortage is no promise that it fits")
        self.same(out["spills"], {"itself": ["spill", 13, 4], "byHand": ["unknown", 16, 1], "unsaid": ["none", 16, 1], "shut": ["none", 16, 1]},
                  "what a card is short of goes to the RAM where the engine puts it there itself and its start is allowed: [verdict, GiB on the card, GiB in the RAM]")
        self.same(out["dropped"], {"base": [None, None], "back": [None, True, "0"], "applied": "CUDA1"}, "a drop after a choice starts from what the build was before it")
        self.same(out["weighed"], {"device": "CUDA0", "engineId": "E1", "cellId": "c1", "shut": [False, 1], "same": 1, "late": None},
                  "a chosen place is weighed at every report, and the page drawn when the start's word changes")
        shut = {"starts": False, "card": None, "ram": {"needMiB": 40000, "roomMiB": 21000, "shortMiB": 19000}, "refusal": None}
        self.same(out["again"], {"none": [None, "trainReload"], "no": [shut, None], "kept": False, "yes": [{**shut, "starts": True, "ram": None}, None], "older": [None, None], "silent": [None, "no answer"],
                                 "cut": [None, "trainReload"], "sent": 7},
                  "the start asked about once more: its word is given back and kept by the plan; where there is none, why: nothing was asked, no answer came, or the question was cut short")
        self.same(out["placements"], [{"kind": "model", "place": "ram"}, {"kind": "model", "cards": [0]}, {"kind": "model", "cards": [12]}], "how a place is named to the controller")


if __name__ == "__main__":
    sys.exit(Test().run())
