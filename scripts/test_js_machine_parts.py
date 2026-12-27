#!/usr/bin/env python3
"""Value snapshot: a part of an assembly's model carried onto a lane, and the caravan's advice in its row (issue #504, points 3–4 of the
owner's epic #500; the mock-ups taken on 2026-12-06, docs/mockups/504-parts-placement.html, variant Б of both points), on the real modules.

Pinned, each claim with its negative:
  * the rows of «Части сборки» (part-places.js PartRows): a file that holds parts the controller names (`parts` of POST /api/cell-ram-plan) is
    drawn as those parts — the table of n-grams in part 2 of 2, the experts in part 1 of 2, by the library's figures of each file (`splitParts`)
    — and what it holds past them is one row more at the end; the rows sum to the files' sum, never a part twice; a file the controller names
    no part in stays a file; a whole-file part (Strata · DeepSeek's Engram, llama.cpp's projector) is its file's row; with no answer the files
    are the rows, as before;
  * the projector of a vision model (#517): its row is its file's, named «projector», taken by its grip onto the card of its start
    (OFFLOAD_MMPROJ=1), where it lies now said with the field the rule read, advised where it lies;
  * a part in hand (PartCarry): each lane says before the drop whether it takes the part and why not, in the page's words where the controller
    keyed them; the place it lies now says so; a shelf its file is not on refuses it in the page's own words; the advice's lane wears a ★;
  * the rack's drag (machine-plan.js MachineDrag) carries a part taken by its row's grip: every lane says its word from the moment it is
    taken, a drop on the shelf its file lies on lays the assembly's plan with the controller's fields (LAZY_MODE=on), a drop on a card lays
    nothing and says why; Escape lets it go; a part with no lane that takes it is not carried; the advice's press lays the same plan by layTo;
  * the lanes say it (machine-head.js MachineRack): a word on every lane, the shelves too, lit or stepped back, the heads say what it is;
  * the asking (PartPlanAsk) says «asking», then the parts.
The step «Place» draws the rows and the start line's change: test_js_place_step.py.

Run: python3 scripts/test_js_machine_parts.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const en = (await import("../static/js/i18n/en.js")).default;
const say = (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, n) => (vars[n] === undefined ? `{${n}}` : vars[n]));
globalThis.__stubReturns = { "i18n.t": say, "i18n.errorWords": (e) => (e?.key && en[e.key] ? say(e.key, e.params || {}) : String(e?.error || "")) };
const M = await import("../static/js/machine-head.js");
const P = await import("../static/js/machine-plan.js");
const { AssemblyParts } = await import("../static/js/assembly-parts.js");
const { ModelCacheLine } = await import("../static/js/model-cache.js");
const PP = await import("../static/js/part-places.js");
const STATE = await import("../static/js/state.js");
STATE.setState({ models: [] });
const GIB = 2 ** 30;
const out = {};

// --- a machine with two cards, the RAM and two shelves; an assembly of Qwen4 split in two, its projector in the library.
const CACHE = { keep: 1, managedBytes: 85 * GIB, dir: "/mnt/nvme/llama-model-cache", disk: { totalBytes: 916 * GIB, freeBytes: 205 * GIB }, off: false,
                copies: { files: ["org/qwen4-GGUF/UD-IQ4_XS"] },
                work: { dir: "/mnt/nvme/strata", chosen: true, bytes: 400 * GIB, modelsBytes: 227 * GIB, madeBytes: 173 * GIB, rotational: false,
                        disk: { totalBytes: 916 * GIB, freeBytes: 205 * GIB },
                        inventory: [{ name: "org/ds41/IQ4_NL", bytes: 114 * GIB, files: ["org/ds41/IQ4_NL/engram.gguf"], complete: true, inUse: false }] } };
const NODE = { id: "sierra", name: "sierra", online: true, cpu: { availableCores: 8, physicalCores: 8, ram: { totalGb: 62.7, usedGb: 54.1 } },
               gpus: [{ index: 2, name: "NVIDIA GeForce RTX 3090", memoryTotalMiB: 24576, memoryUsedMiB: 18432, memoryFreeMiB: 6144 },
                      { index: 5, name: "NVIDIA GeForce RTX 5090", memoryTotalMiB: 32607, memoryUsedMiB: 0, memoryFreeMiB: 32607 }],
               modelCache: CACHE, servers: [{ cellId: "c3f1a2b4", phase: "running", gpuMem: { 2: 18432 }, slotConfig: {} }] };
const LLAMA = { id: "llama-server", modelField: "MODEL_FILE", modelFiles: ["MODEL_FILE", "MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE"] };
const STRATA_DS = { id: "strata-ds", modelField: "MODEL_FILE", modelFiles: ["MODEL_FILE", "STRATA_ENGRAM_FILE", "STRATA_META_FILE"] };
const P1 = "org/qwen4-GGUF/UD-IQ4_XS/qwen4-UD-IQ4_XS-00001-of-00002.gguf";
const P2 = "org/qwen4-GGUF/UD-IQ4_XS/qwen4-UD-IQ4_XS-00002-of-00002.gguf";
const MMPROJ = "org/qwen4-GGUF/mmproj-F16.gguf";
const ENGRAM = "org/ds41/IQ4_NL/engram.gguf";
const SPLIT = [{ index: 1, bytes: 22033000000, partSizes: {"expert-layers-in-ram": 15900000000, "lazy-mode": 0} }, { index: 2, bytes: 12369000000, partSizes: {"expert-layers-in-ram": 0, "lazy-mode": 11500000000} }];
const ROWS = [{ path: P1, size: 34402000000, parts: 2, partsFound: 2, splitParts: SPLIT }, { path: P2, size: 12369000000 }, { path: MMPROJ, size: 900000000 },
              { path: ENGRAM, size: 111 * GIB }];
const cache = ModelCacheLine.of(NODE);
const files = (config, runner = LLAMA, rows = ROWS) => AssemblyParts.of({ config, runner, rows, artifacts: [], cache }).list();
const CONFIG = { MODEL_FILE: P1, MMPROJ_FILE: MMPROJ, LAZY_MODE: "off" };
// The controller's answer, as POST /api/cell-ram-plan says it (the frozen `model-parts` answer's shape, docs/http-api.md).
const OFF_CARDS = (card) => ({ place: "card", card, may: false, error: "llama.cpp keeps the table of n-grams off the cards", key: "partMoveOffCards", params: { flag: "--lazy-mode" }, fields: null });
const ANSWER = { ok: true, parts: [
  { kind: "ple", fileField: "MODEL_FILE", bytes: 11500000000, now: { place: "ram", by: "rule", field: "LAZY_MODE" },
    places: [OFF_CARDS(2), OFF_CARDS(5), { place: "ram", card: null, may: false, error: "this part lies in the machine's memory already", key: "partMoveHere", params: { place: "ram" }, fields: null },
             { place: "disk", card: null, may: true, error: null, key: null, params: null, fields: { LAZY_MODE: "on" } }],
    recommend: { place: "disk", card: null, why: "ramShort", params: { shortMiB: 4096 } } },
  { kind: "experts", fileField: "MODEL_FILE", bytes: 15900000000, now: null, places: null, recommend: null }] };
const parts = PP.PlanPart.list(ANSWER);
const brief = (rows) => rows && rows.map((r) => [r.kind, r.part?.kind || r.file?.key || "", r.small, r.bytes, r.where.state, ...(r.where.shelves || [])]);

// --- the rows.
const rows = PP.PartRows.of(files(CONFIG), parts);
out.rows = brief(rows);
// A row supplied by the controller may carry a display kind the field editor has never seen.
const renamed = new PP.PlanPart({kind: "custom", role:"lazy-mode", fileField:"MODEL_FILE", bytes:11500000000});
out.byRole = brief(PP.PartRows.of(files(CONFIG), [renamed]))[0];
out.rowsTotal = PP.PartRows.total(rows);
out.filesTotal = AssemblyParts.total(files(CONFIG));
out.noAnswer = brief(PP.PartRows.of(files(CONFIG), null));
out.unknownFiles = PP.PartRows.of(null, parts);
out.listNone = [PP.PlanPart.list({ ok: true }), PP.PlanPart.list(null), PP.PlanPart.list({ parts: [] }).length];
// A file whose figures the library did not weigh: the parts have no place among the files, and the rest no size — named, not guessed.
out.unweighed = brief(PP.PartRows.of(files(CONFIG, LLAMA, ROWS.map((r) => (r.path === P1 ? { ...r, splitParts: SPLIT.map((s) => ({ ...s, partSizes: {...s.partSizes, "lazy-mode": null} })) } : r))), parts));
// Strata · DeepSeek: the Engram is its file's row, every lane refuses it by its engine's rule, and the advice is «only from the disk».
const DS_ANSWER = { parts: [{ kind: "engram", fileField: "STRATA_ENGRAM_FILE", bytes: 111 * GIB, now: { place: "disk", by: "rule", field: null },
  places: [{ place: "card", card: 2, may: false, error: "its engine lays this part on the disk by its own rule", key: "partMoveFixed", params: { place: "disk" }, fields: null },
           { place: "ram", card: null, may: false, error: "its engine lays this part on the disk by its own rule", key: "partMoveFixed", params: { place: "disk" }, fields: null },
           { place: "disk", card: null, may: false, error: "this part lies on the disk its file lies on already", key: "partMoveHere", params: { place: "disk" }, fields: null }],
  recommend: { place: "disk", card: null, why: "diskOnly", params: null } }] };
const dsRows = PP.PartRows.of(files({ MODEL_FILE: P1, STRATA_ENGRAM_FILE: ENGRAM }, STRATA_DS), PP.PlanPart.list(DS_ANSWER));
out.ds = brief(dsRows);
out.dsEngram = { movable: dsRows[2].movable, still: dsRows[2].part.stillWords(), advice: dsRows[2].advice(), now: dsRows[2].nowWords({}) };
const table = rows[0];
out.table = { now: table.nowWords(CONFIG), nowEmpty: table.nowWords({ ...CONFIG, LAZY_MODE: "" }), advice: table.advice(), experts: rows[1].advice(), expertsNow: rows[1].nowWords(CONFIG),
              expertsStill: rows[1].part.stillWords(), movable: [table.movable, rows[1].movable] };

// The projector of a vision model (#517): a file of its own, named whole by its field; the switch OFFLOAD_MMPROJ moves it between the card of its
// start and the RAM, and the disk refuses it.
const PROJECTOR = { kind: "mmproj", fileField: "MMPROJ_FILE", bytes: 900000000, now: { place: "ram", by: "rule", field: "OFFLOAD_MMPROJ" },
  places: [{ place: "card", card: 2, may: false, error: "llama.cpp lays the projector on a card only with the layers, and this start lays its layers on GPU 5: move the assembly onto GPU 2",
             key: "partMoveWithLayers", params: {}, fields: null },
           { place: "card", card: 5, may: true, error: null, key: null, params: null, fields: { OFFLOAD_MMPROJ: "1" } },
           { place: "ram", card: null, may: false, error: "this part lies in the machine's memory already", key: "partMoveHere", params: { place: "ram" }, fields: null },
           { place: "disk", card: null, may: false, error: "llama.cpp reads the projector whole when it starts", key: "partMoveOffDisk", params: {}, fields: null }],
  recommend: { place: "ram", card: null, why: "alreadyThere", params: null } };
const visionRows = PP.PartRows.of(files(CONFIG), PP.PlanPart.list({ parts: [PROJECTOR] }));
const projector = visionRows.find((row) => row.part?.kind === "mmproj");
const onCard = new PP.PartRow({ key: "MMPROJ_FILE:mmproj", kind: "part", part: new PP.PlanPart({ ...PROJECTOR, now: { place: "card", card: 5, by: "rule", field: "OFFLOAD_MMPROJ" } }) });
const projectorCarry = new PP.PartCarry({ cellId: "c3f1a2b4", row: projector });
out.projector = { rows: brief(visionRows), words: projector.words, whole: projector.part.whole, movable: projector.movable, now: projector.nowWords(CONFIG),
                  nowCard: onCard.nowWords({ ...CONFIG, OFFLOAD_MMPROJ: "1" }), advice: projector.advice(), tag: projectorCarry.tag,
                  says: projectorCarry.says(NODE), lay: projectorCarry.lay("5"), layRefused: [projectorCarry.lay("2"), projectorCarry.lay("ram"), projectorCarry.lay("shelf:cache")] };

// --- the part in hand.
const carry = new PP.PartCarry({ cellId: "c3f1a2b4", row: table });
out.carry = { tag: carry.tag, says: carry.says(NODE), targets: carry.targets(NODE), lay: carry.lay("shelf:cache"), layRefused: carry.lay("2"),
              planned: carry.planned("shelf:cache"), plannedDisk: carry.planned("disk"), lanes: PP.PartCarry.lanesOf(NODE) };

// --- the rack's drag.
{
  const listeners = {};
  let under = null;
  const tags = [];
  const doc = { documentElement: { classList: { add() {}, remove() {} } }, body: { appendChild: (el) => tags.push(el) },
    createElement: () => ({ style: {}, classList: { toggle() {} }, remove() {} }),
    addEventListener: (type, fn) => { (listeners[type] ||= []).push(fn); }, elementFromPoint: () => under, querySelector: () => null };
  const fire = (type, e) => (listeners[type] || []).forEach((fn) => fn(e));
  const fieldsOf = () => ({ ENV: "", DEVICE: "", FIT_TARGET: "", TENSOR_SPLIT: "", FIT: "", N_GPU_LAYERS: "", N_CPU_MOE: "", CPU_MOE: "", KV_OFFLOAD: "" });
  const cells = new Map([["c3f1a2b4", { name: "Qwen4", group: "holds", launch: "", stop: "data-s",
                                        fit: { how: "spread", family: "llama", bytes: 30 * GIB, fields: fieldsOf(), mode: "layer", keepsRam: false } }],
                         ["c5e8b0d3", { name: "DS", group: "bench", launch: "data-y", stop: "", fit: { how: "free", family: "pinned", fields: fieldsOf(), bytes: GIB } }]]);
  const log = [];
  const plan = new P.MachinePlan();
  const drag = new P.MachineDrag(plan);
  const carries = { "c3f1a2b4:ple": carry, "c3f1a2b4:experts": new PP.PartCarry({ cellId: "c3f1a2b4", row: rows[1] }),
                    "c5e8b0d3:engram": new PP.PartCarry({ cellId: "c5e8b0d3", row: dsRows[2] }) };
  drag.bind(doc, { cells: () => cells, node: () => NODE, place: () => ({ verdict: "cards", cards: [], ramGb: 0 }), choose: (id, node) => log.push(["choose", id, node || ""]),
                   patch: () => log.push(["patch"]), bring: (id) => log.push(["bring", id]), stop: (id) => log.push(["stop", id]), notify: (m) => log.push(["notify", m]),
                   nextFrame: () => 0, parts: (cellId, kind) => carries[`${cellId}:${kind}`] || null });
  const grip = (cellId, kind) => ({ closest: (sel) => (sel === "[data-machine-part]" ? { dataset: { machinePart: cellId, machinePartKind: kind } } : null) });
  const pressOn = (cellId, kind) => fire("pointerdown", { button: 0, clientX: 500, clientY: 500, target: grip(cellId, kind) });
  const lane = (id) => ({ closest: (sel) => (sel === '[data-t="machine-map-lane"]' ? { dataset: { tId: id } } : null) });
  const shelf = (id) => ({ closest: (sel) => (sel === '[data-t="machine-map-shelf"]' ? { dataset: { tId: id } } : null) });
  const moveTo = (el) => { under = el; fire("pointermove", { buttons: 1, clientX: 200, clientY: 100, preventDefault() {} }); };
  const release = () => fire("pointerup", {});
  const wait = async () => (await import("node:timers/promises")).setTimeout(P.MachineDrag.CLICK_MS + 30);
  const snap = () => ({ on: plan.on, cellId: plan.cellId, fields: plan.fields, moved: plan.moved, part: plan.part || null, dragging: plan.dragging, busy: drag.busy,
                        drop: plan.drop, dropOk: plan.dropOk });
  out.drag = {};
  pressOn("c3f1a2b4", "ple"); moveTo({ closest: () => null });
  out.drag.taken = { ...snap(), targets: plan.targets ? { ...plan.targets } : null, says: plan.says ? Object.keys(plan.says) : null, tag: tags[tags.length - 1]?.textContent ?? null };
  moveTo(lane("gpu-2"));
  out.drag.overCard = snap();
  moveTo(shelf("work"));
  out.drag.overOtherShelf = snap();
  moveTo(shelf("cache"));
  out.drag.overShelf = snap();
  release();
  out.drag.dropped = { ...snap(), says: plan.says, log: log.splice(0) };
  await wait();
  plan.clear();
  // Dropped on a card: nothing laid, the lane's word said.
  pressOn("c3f1a2b4", "ple"); moveTo(lane("gpu-5")); release();
  out.drag.droppedCard = { ...snap(), log: log.splice(0).filter((l) => l[0] === "notify" || l[0] === "choose") };
  await wait();
  // Escape lets it go.
  pressOn("c3f1a2b4", "ple"); moveTo(shelf("cache"));
  fire("keydown", { key: "Escape" });
  out.drag.escaped = snap();
  log.splice(0);
  // No lane takes it: not carried at all.
  pressOn("c3f1a2b4", "experts"); moveTo(shelf("cache"));
  out.drag.experts = snap();
  release(); await wait();
  pressOn("c5e8b0d3", "engram"); moveTo(shelf("work"));
  out.drag.engram = snap();
  release(); await wait(); log.splice(0);
  // The advice's press: the same plan, by layTo, with no pointer.
  const click = (target) => { const e = { prevented: false, preventDefault() { this.prevented = true; }, target }; fire("click", e); return e.prevented; };
  const press = (cellId, kind, place) => ({ closest: (sel) => (sel === "[data-part-lay]" ? { disabled: false, dataset: { partLay: cellId, partKind: kind, partPlace: place } } : null) });
  out.drag.pressed = click(press("c3f1a2b4", "ple", "disk"));
  out.drag.laid = { ...snap(), log: log.splice(0) };
  plan.clear();
  out.drag.layRefused = [drag.layTo("c3f1a2b4", "ram", "ple"), plan.on, log.splice(0)];
}

// --- the lanes while the part is carried.
{
  const plan = new P.MachinePlan();
  plan.dragging = true;
  plan.targets = carry.targets(NODE);
  plan.says = carry.says(NODE);
  plan.drop = "shelf:cache";
  plan.dropOk = true;
  const map = new M.MachineMap(NODE, { plan });
  const lanes = map.lanes();
  out.lanes = lanes.map((l) => [l.label, (l.attrs.match(/data-machine-target="(\w+)"/) || [])[1] || "", (l.attrs.match(/data-machine-drop="(\w+)"/) || [])[1] || "",
                                l.say ? [l.say.tone, l.say.words, !!l.say.star] : null]);
  const html = map.rackLanesHtml(lanes);
  out.lanesHtml = { says: (html.match(/data-t="machine-map-say"/g) || []).length, head: html.includes(`>${en.partSayHead}<`), star: (html.match(/ui-lane-say-star/g) || []).length };
  out.shapeChanges = JSON.stringify(M.MachineHeadLive.lanesOf(lanes)) !== JSON.stringify(M.MachineHeadLive.lanesOf(new M.MachineMap(NODE).lanes()));
  // The page reads a lane's word back off its markup (MachineHeadLive.shapeOf): the key it writes must read as the key the lanes say, or the
  // live patch would write the rack whole on every tick of a drag.
  const { Lane } = await import("../static/js/ui-parts.js");
  const unescape = (v) => v.replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
  out.sayKeys = lanes.map((l) => { const m = new Lane(l).html().match(/data-lane-say-key="([^"]*)"/); return [m ? unescape(m[1]) : "", Lane.sayKey(l)]; });
  const quiet = new M.MachineMap(NODE).lanes();
  out.quiet = quiet.map((l) => [l.say || null, /data-machine-target/.test(l.attrs)]);
  out.quietHead = new M.MachineMap(NODE).rackLanesHtml(quiet).includes(en.partSayHead);
}

// --- the asking.
{
  let asked = null;
  let again = 0;
  const fake = { said: "", answer: null, planFor(config, cb, hostId, cellId) { asked = { config, hostId, cellId }; this.said = this.said || "asking"; this.cb = cb; return null; } };
  const ask = new PP.PartPlanAsk({ asking: () => fake });
  const first = ask.of("c3f1a2b4", CONFIG, "sierra", () => { again += 1; });
  fake.said = "none"; fake.answer = ANSWER;
  const second = ask.of("c3f1a2b4", CONFIG, "sierra", () => {});
  fake.said = "failed";
  const third = ask.of("c3f1a2b4", CONFIG, "sierra", () => {});
  out.ask = { first, second: [second.state, second.parts.map((p) => p.kind)], third, asked };
}
'''+ emit("out")

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    node = find_node()
    if node is None:
        print("js machine-parts: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_machine_parts.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT, env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js machine-parts: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:3000])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])

    print("строки «Частей сборки»:")
    check(got["rows"] == [["part", "ple", "part 2 of 2", 11500000000, "shelves", "cache"], ["part", "experts", "part 1 of 2", 15900000000, "shelves", "cache"],
                          ["file", "MMPROJ_FILE", "", 900000000, "library"],
                          ["rest", "", "parts 1–2 of 2", (22033000000 - 15900000000) + (12369000000 - 11500000000), "shelves", "cache"]],
          f"таблица n-грамм — в части 2 из 2, эксперты — в части 1 из 2 (по splitParts библиотеки), проектор — свой файл, «слои и прочее» — "
          f"остаток обеих частей (22.0 − 15.9 и 12.4 − 11.5 ГБ) в конце; получено {got['rows']}")
    check(got["rowsTotal"] == got["filesTotal"] == 22033000000 + 12369000000 + 900000000,
          "сумма строк — сумма файлов: часть не посчитана дважды; negative: сумма файлов взята из AssemblyParts, а не из строк")
    check(got["noAnswer"] == [["file", "MODEL_FILE:1", "", 22033000000, "shelves", "cache"], ["file", "MODEL_FILE:2", "", 12369000000, "shelves", "cache"],
                              ["file", "MMPROJ_FILE", "", 900000000, "library"]],
          "negative: контроллер не ответил — строки те же файлы, что до #504 пп. 3–4")
    check(got["unknownFiles"] is None and got["listNone"] == [None, None, 0],
          "файлы не известны — строк нет (null); ответ без `parts` — частей не сказано (null), не пустой список")
    check(got["byRole"][2:4] == ["part 2 of 2", 11500000000], "номер части определяет роль из плана")
    check(got["unweighed"][0][2] == "" and got["unweighed"][-1][3] is None,
          f"negative: библиотека не взвесила таблицу в файлах — у части нет места среди файлов, у остатка нет размера: не догадка; получено {got['unweighed']}")
    check(got["ds"] == [["file", "MODEL_FILE:1", "", 22033000000, "shelves", "cache"], ["file", "MODEL_FILE:2", "", 12369000000, "shelves", "cache"],
                        ["part", "engram", "engram.gguf", 111 * 2 ** 30, "shelves", "work"]],
          f"Strata · DeepSeek: Engram — строка своего файла на SSD-кэше, файлы модели — как были; получено {got['ds']}")
    e = got["dsEngram"]
    check(e["movable"] is False and e["still"] == "its engine lays it by its own rule" and e["advice"]["why"] == "only from the disk"
          and e["advice"]["place"] == "SSD cache" and e["advice"]["press"] == "" and e["now"] == {"place": "SSD cache", "by": "by rule"},
          f"Engram: ни одна полоса не берёт — без ручки, причина — правило движка; совет «только с диска» без кнопки; в памяти — «SSD-кэш · по правилу»; получено {e}")
    tb = got["table"]
    check(tb["now"] == {"place": "RAM", "by": "by rule · LAZY_MODE=off"} and tb["nowEmpty"] == {"place": "RAM", "by": "by rule · LAZY_MODE is empty"},
          f"в памяти: место, «по правилу» и поле, которое правило прочло, со значением из конфига; пустое поле сказано пустым; получено {tb['now']}, {tb['nowEmpty']}")
    check(tb["advice"] == {"place": "Cache, from the disk", "why": "RAM is short", "title": "the machine's memory is 4.00\u00a0GiB short of what the assembly needs", "press": "disk"},
          f"совет: ★ полка, где лежит файл, «с диска», причина «ОЗУ мало», нехватка в подсказке, кнопка кладёт на диск; получено {tb['advice']}")
    check(tb["experts"] is None and tb["expertsNow"] is None and tb["movable"] == [True, False] and tb["expertsStill"] == "no field moves it apart from the assembly",
          "negative: эксперты — контроллер не сказал ни места, ни совета: null, без ручки, причина — нет поля")

    print("проектор (#517):")
    pj = got["projector"]
    check(pj["rows"] == [["file", "MODEL_FILE:1", "", 22033000000, "shelves", "cache"], ["file", "MODEL_FILE:2", "", 12369000000, "shelves", "cache"],
                         ["part", "mmproj", "mmproj-F16.gguf", 900000000, "library"]],
          f"проектор — строка своего файла в библиотеке, файлы модели — как были, строки «слои и прочее» нет; получено {pj['rows']}")
    check(pj["words"] == "projector" and pj["whole"] is True and pj["tag"] == "projector · 0.84\u00a0GiB",
          f"строка названа словом страницы «проектор» (partProjector), как строка файла до #517, — не сырым kind; часть — целый файл; получено "
          f"{pj['words']!r}, whole={pj['whole']}, {pj['tag']!r}")
    check(pj["movable"] is True and pj["now"] == {"place": "RAM", "by": "by rule · OFFLOAD_MMPROJ is empty"}
          and pj["nowCard"] == {"place": "GPU 5", "by": "by rule · OFFLOAD_MMPROJ=1"},
          f"у строки есть ручка; в памяти — «ОЗУ · по правилу · OFFLOAD_MMPROJ пусто», на карте — «GPU 5 · … OFFLOAD_MMPROJ=1»; получено {pj['now']}, {pj['nowCard']}")
    check(pj["advice"] == {"place": "RAM", "why": "already there", "title": "", "press": ""},
          f"совет — ★ ОЗУ «уже там», без кнопки; получено {pj['advice']}")
    check(pj["says"] == {"2": {"tone": "no", "words": "only with their layers", "star": False,
                               "title": "llama.cpp lays the projector on a card only with the layers, and this start lays its layers on GPU 5: move the assembly onto GPU 2"},
                         "5": {"tone": "ok", "words": "on GPU 5", "title": "", "star": False},
                         "ram": {"tone": "here", "words": "here now", "title": "this part lies in the machine's memory already", "star": True},
                         "shelf:cache": {"tone": "no", "words": "the file is on no shelf of this machine", "title": "the file is on no shelf of this machine", "star": False},
                         "shelf:work": {"tone": "no", "words": "the file is on no shelf of this machine", "title": "the file is on no shelf of this machine", "star": False}},
          f"каждая полоса говорит до броска: карта запуска берёт, другая карта — «только вместе со слоями», ОЗУ — «сейчас здесь» и ★ совета; получено {pj['says']}")
    check(pj["lay"] == {"how": "", "fields": {"OFFLOAD_MMPROJ": "1"}} and pj["layRefused"] == [None, None, None],
          "бросок на карту запуска пишет поле контроллера OFFLOAD_MMPROJ=1; negative: другая карта, ОЗУ, где он лежит, и полка — плана нет")

    print("часть в руке:")
    c = got["carry"]
    check(c["lanes"] == ["2", "5", "ram", "shelf:cache", "shelf:work"] and c["tag"] == "table of n-grams · 10.7\u00a0GiB",
          "полосы — карты по индексу, ОЗУ и две полки; метка у указателя — часть и её размер")
    check(c["says"] == {"2": {"tone": "no", "words": "RAM or disk only", "title": "llama.cpp keeps the table of n-grams off the cards", "star": False},
                        "5": {"tone": "no", "words": "RAM or disk only", "title": "llama.cpp keeps the table of n-grams off the cards", "star": False},
                        "ram": {"tone": "here", "words": "here now", "title": "this part lies in the machine's memory already", "star": False},
                        "shelf:cache": {"tone": "ok", "words": "from the disk · RAM −10.7\u00a0GiB", "title": "", "star": True},
                        "shelf:work": {"tone": "no", "words": "the file is on the shelf «Cache»", "title": "the file is on the shelf «Cache»", "star": False}},
          f"каждая полоса говорит до броска: карта — «только ОЗУ или диск» словами страницы по ключу контроллера, ОЗУ — «сейчас здесь», "
          f"полка файла — «с диска · ОЗУ −10.7 ГБ» и ★ совета, другая полка — «файл на полке „Кэш“»; получено {c['says']}")
    check(c["targets"] == {"2": False, "5": False, "ram": False, "shelf:cache": True, "shelf:work": False},
          "загорается только полка, где лежит файл; negative: ОЗУ, где часть лежит сейчас, не цель")
    check(c["lay"] == {"how": "", "fields": {"LAZY_MODE": "on"}} and c["layRefused"] is None,
          "бросок пишет поля контроллера (LAZY_MODE=on); negative: на карту — плана нет")
    check(c["planned"] == {"kind": "ple", "target": "shelf:cache", "where": "Cache", "to": "from the disk", "goes": "from the disk · RAM −10.7\u00a0GiB",
                           "words": "table of n-grams from the disk · RAM −10.7\u00a0GiB"}
          and c["plannedDisk"]["where"] == "Cache",
          f"план говорит, куда и что: «→ Кэш таблица n-грамм с диска · ОЗУ −10.7 ГБ»; совет «на диск» — та же полка; получено {c['planned']}")

    print("перетаскивание (MachineDrag):")
    d = got["drag"]
    check(d["taken"]["busy"] and d["taken"]["dragging"] and d["taken"]["targets"] == c["targets"]
          and d["taken"]["says"] == ["2", "5", "ram", "shelf:cache", "shelf:work"] and d["taken"]["tag"] == "table of n-grams · 10.7\u00a0GiB" and not d["taken"]["on"],
          f"часть взята за ручку строки: перетаскивание началось, каждая полоса говорит своё с первой секунды, плана ещё нет; получено {d['taken']}")
    check(not d["overCard"]["on"] and d["overCard"]["drop"] == "2" and d["overCard"]["dropOk"] is False,
          "над картой: плана нет, кольцо «нельзя»")
    check(not d["overOtherShelf"]["on"] and d["overOtherShelf"]["drop"] == "shelf:work" and d["overOtherShelf"]["dropOk"] is False,
          "над другой полкой: плана нет, кольцо «нельзя» — файл не на ней")
    o = d["overShelf"]
    check(o["on"] and o["cellId"] == "c3f1a2b4" and o["fields"] == {"LAZY_MODE": "on"} and o["moved"] is True and o["dropOk"] is True
          and o["part"] == c["planned"],
          f"над полкой файла: план сборки с полем контроллера; работающая сборка — перезапуск (moved); получено {o}")
    dr = d["dropped"]
    check(dr["on"] and not dr["busy"] and dr["says"] is None and ["choose", "c3f1a2b4", "place"] in dr["log"] and ["bring", "c3f1a2b4"] in dr["log"],
          f"брошена: план остался, сборка выбрана на узле «Место», слова полос ушли; получено {dr}")
    check(not d["droppedCard"]["on"] and d["droppedCard"]["log"] == [["notify", "RAM or disk only"]],
          f"брошена на карту: плана нет, сказано почему; получено {d['droppedCard']}")
    check(not d["escaped"]["on"] and not d["escaped"]["busy"], "Escape отпускает часть: плана нет")
    check(not d["experts"]["busy"] and not d["experts"]["on"] and not d["engram"]["busy"],
          "negative: эксперты (мест не сказано) и Engram (ни одна полоса не берёт) не тащатся")
    check(d["pressed"] and d["laid"]["on"] and d["laid"]["fields"] == {"LAZY_MODE": "on"} and d["laid"]["part"]["where"] == "Cache"
          and ["choose", "c3f1a2b4", "place"] in d["laid"]["log"],
          f"кнопка совета кладёт тот же план через layTo, без указателя; получено {d['laid']}")
    check(d["layRefused"] == [False, False, [["notify", "here now"]]],
          f"negative: положить туда, где часть уже лежит, нельзя — сказано, плана нет; получено {d['layRefused']}")

    print("полосы стойки:")
    check(got["lanes"] == [["GPU 2", "no", "", ["no", "RAM or disk only", False]], ["GPU 5", "no", "", ["no", "RAM or disk only", False]],
                           ["RAM", "no", "", ["here", "here now", False]], ["Cache", "ok", "ok", ["ok", "from the disk · RAM −10.7\u00a0GiB", True]],
                           ["SSD cache", "no", "", ["no", "the file is on the shelf «Cache»", False]]],
          f"каждая полоса и обе полки говорят слово, загораются или отступают; кольцо — на полке под указателем; ★ — на полке совета; получено {got['lanes']}")
    check(got["lanesHtml"] == {"says": 5, "head": True, "star": 1},
          f"в разметке пять слов полос, заголовок «можно ли сюда», одна ★; получено {got['lanesHtml']}")
    check(got["shapeChanges"], "живая правка видит слова полос: стойка переписывается целиком, когда часть взята")
    check(all(written == said and said for written, said in got["sayKeys"]),
          f"ключ слова полосы в разметке читается так же, как его говорят полосы: живая правка не переписывает стойку на каждом такте; получено {got['sayKeys']}")
    check(all(say is None and not target for say, target in got["quiet"]) and not got["quietHead"],
          "negative: без части в руке у полос нет слов, заголовки — обычные")

    print("вопрос контроллеру:")
    a = got["ask"]
    check(a["first"] == {"state": "asking", "parts": None} and a["second"] == ["said", ["ple", "experts"]] and a["third"] == {"state": "failed", "parts": None}
          and a["asked"] == {"config": {"MODEL_FILE": "org/qwen4-GGUF/UD-IQ4_XS/qwen4-UD-IQ4_XS-00001-of-00002.gguf", "MMPROJ_FILE": "org/qwen4-GGUF/mmproj-F16.gguf", "LAZY_MODE": "off"},
                             "hostId": "sierra", "cellId": "c3f1a2b4"},
          f"вопрос — сохранённый конфиг сборки, её машина и её id; «спрашиваю», потом части; отказ — «failed»; получено {a}")
    if _fail:
        print(f"\njs machine-parts: FAILED — {len(_fail)} проверок не прошли")
        return 1
    print("\njs machine-parts: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
