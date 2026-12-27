#!/usr/bin/env python3
"""Actual machine-models.js: the two parts of the models on a machine's page (the owner's choices М1 and Н1, 2026-11-02, and the block he
asked for on 2026-11-05).

The owner: "at the bottom a list of all the models, row by row, with their likes and dislikes; a press on one shows the launches saved for
it"; then: "we still have that block of cells for some reason; move all that is useful into Models, and take nothing from them"; then the same
on 2026-11-05: "add a block under «What lies where» and above Models: it shows the row picked in Models and the Assembly window and Start buttons
there — Models keeps only the picking". Pinned, by value:
  * what is a row: a model's folder, once, whatever its builds; a checkpoint folder too; a file straight in the library, with no mark to
    keep; a model only a cell here names, said not to be in the library. A later part and a projector are no rows. Its work, its sizes,
    its cells, its mark, its repositories — the files' own, every author of the folder (issue #165);
  * the picking: `pick` says whether it changed — the same name again changes nothing, and an empty name is not a model with no name but
    the state of nothing picked, `drop`'s, which the block says in words; a row pressed is a switch (`press`, issue #151): the row picked
    pressed again lets the pick go, and its hover says so beforehand; the list has no rule of its own that follows a chosen cell — an
    assembly shown picks its model through the builder (MachineBuild.inspect, issue #152, test_js_machine_build.py) and a drawing moves no
    pick; a row pressed lets go of the assembly shown and its choice on the rack (`leave`), and draws the page again when either changed;
    the block is drawn for one model, so `show` says when the page has to be drawn again, and the list never does;
  * the row picked off the list in the list's sight (issue #152, `mounted`): once a pick, the list's pane alone and never the page, a row
    in sight left where it is, a hidden or missing row not moved to;
  * the order (issue #121, the owner: «Всех в одну сортировку по умолчанию, по имени модели»): by name, whatever the case, every model
    alike — a model with an assembly here no longer stands first, and whatever order the rows come in they leave in this one; the list's
    order has one home (MachineModelsSort), the rows (`lines`) sort nothing. Neither a mark nor a pick sorts: a row never moves under a
    press. Within a model its cells keep the machine's order;
  * a model's repositories (issue #165, the owner over a screenshot: «почему справа одно имя, а слева другое»): its files' own, in the order
    the library gives them — one author and the small print is its repository, several and it says how many and who they are, none and there is
    no line. Never the first cell's: the cells of one folder can be builds of two authors, and the model is none of them. The Model node's header
    says the same words, and where it shows a build it names that build's repository and its 🤗 opens that page;
  * one look for every row (issue #121): a row's class says no state — none for no assembly here — and the model picked is the
    one row that stands out, said by its press alone (aria-pressed); its look is machine.css's (test_machine_models_rows_css.py);
  * no row is a model's default cell any more (2026-11-07: the maker's numbers are the launch builder's own set, machine-build.js): a cell a
    controller marked so before is drawn as any other — no origin, no word of a missing file, no rule of its own in machine.css — and the
    words of the default cells are in no language;
  * the box column is gone (issue #260, the owner: «удаляем столбец с коробками»): no 📦 in the list, no `stoppedHtml`/`endHtml`, no
    `stoppedReady` on a row and no attribute of it; the per-cell boxes of old (issue #6) are gone too, nothing of them kept;
  * the work: JOB_MARKS before each label, one source; the pills over the list narrow it in place, with no drawing, together with the filters
    and the words typed by one rule; a work no model here does narrows nothing; a cell of other work inside the block is hidden;
  * a model's work (issue #103): its own — what its files say, the rule /models reads; its cells' words only for a model the library does
    not list; nothing said is said as «not known», never a guessed chat; the pills of work count models, as the filters beside them do,
    not cells — a cell gone or come moves neither a model's work nor a count;
  * the filters and the words typed: what stays, what the counts say, the word when nothing stays — and an empty library is said apart;
  * what a row says of itself is only what a row can say of itself: its name, its cells, its mark, its works — not whether it is picked, which is
    the choice and has one place (`picked`). The picked row stands whatever the list is narrowed to;
  * the block: the picked model's parts, drawn by the same helper as the row, so the two cannot say two things about one model; then a row per
    cell of it — its own name, the cellId, with a dot (a button that chooses the cell; no port: a cell holds one only while it runs), runner, build, windows, what it sets, then size and verdict on a second
    line, a failed one's reason in its hover; its Window and Start or Stop apart, under names of their own; a Start with nothing to start with
    is shut; a click anywhere on it chooses, a click on its buttons does not; the mark is not in the block: it stays on the row, where a press
    keeps it;
  * the cells with no row to pick: named as the page names them, each with a row of its own to choose, start or open, inside the block; gone while the
    list is searched for a model or a mark;
  * what its makers recommend: said when kept, nothing when not, a word of its own when it could not be read — never as if it said nothing;
  * a new assembly: the wizard and its button are gone (issue #11) — the list and the builder's rail draw no new-cell button, and a
    new-cell click opens nothing; a stopped configuration's Start runs a model again;
  * a press on a mark: works for a model with no cell, turns by what stands on its buttons, comes back when refused, and the row and the 👍
    count follow at once;
  * the engine IDs a model is marked for (issue #720, model-fits.js): the column's chips, seen working first, an ID of no engine never shown;
    an admin's × and «+» with its picker, whose row sets a mark by the page's one reading and picks nothing; the marks read again with the
    texts; a viewer has nothing to press; a file with no folder has none, and nothing is drawn before the table of engine IDs is read;
  * a drawing of the page keeps the choice, the caret in the search box and the scroll;
  * the longest context a model was trained for, on the parts a model says of itself (the owner, 2026-11-02: "there is no word here on the
    largest context the model can take"): 🎓 and the window; a range when its builds differ; what its cell's model says when the library lists
    none; "not known" for a model that takes a window nobody stated, never a 0; a dash for work with no window in tokens;
  * the chosen cell (the strip under the rack went into its row, the owner, 2026-11-02): its row stands whatever the list is narrowed to, its
    cell's row too, a cell with no model's row too; a choice moves the block to its model, and the row is brought into sight; its row ends in
    the cell's last line, and a plan's Start stands in for its own;
  * the bench is gone: no such section, no such words in any language, no such rules in the stylesheet.

The modules are loaded FOR REAL (machine-models.js, machine-head.js and what they read); i18n (the English words) is a stand-in.

Run: python3 scripts/test_js_machine_models.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402
from _board_source import BoardSource  # noqa: E402
from _js_pins import emit  # noqa: E402
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
LANGS = sorted(p.stem for p in (ROOT / "static" / "js" / "i18n").glob("*.js"))
KEYS = ["machineModelsTitle", "machineModelsAll", "machineModelsWithCell", "machineModelsFind", "machineModelsNone", "machineModelsEmpty",
        "machineModelsNotHere", "machineModelsPartsMissing", "machineModelsSizeUnknown", "machineModelsHint", "machineModelsHintPicked", "machineModelsJobs", "machinePickReserved",
        "machineLegendRunning", "machineLegendComing", "machineLegendPlanned",
        "mdlWindowTip", "mdlWindowUnknown", "mdlWindowUnknownTip", "mdlWindowNoneTip", "modelEnginesTitle"]
# The block of the model picked left the page (the owner's choice Б, 2026-11-08): its words with it.
GONE_KEYS = ["machineBenchTitle", "machineBenchHint", "machineBenchJobs", "machineBenchEmpty", "machinePickNone", "machinePickNoneSub", "machinePickStopped", "machineNoModel",
             "machineModelsCells", "machineModelsOneCell", "machineModelsNoCell",
             "machineModelsDefaultCell", "cellNoFileYet", "cellDefaultNotDeleted", "cellDefaultNoAutostart",
             "machineChosenTitle", "machineChosenHint", "machineChosenNone", "machineModelsOutside", "machineModelsNoLaunch", "machineCellRowHint",
             "machineModelsNew", "machineBuildCreate", "caravanAddModel", "caravanAddTitle", "caravanAddCount", "launchAll", "launchAllHint",
             "machineLegendItsCells", "machineLegendNoCells", "machineLegendOutside",
             "machineModelsMakers", "machineModelsTextsUnread", "machineModelsStatedOnce"]

PROBE = r'''
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import assert from "node:assert/strict";
const en = (await import("../static/js/i18n/en.js")).default;
// The words, as the page's t() says them: the real counting rule of i18n-data (Counting) over the English table, since a row of a
// model of several sources counts them (issue #165). The rest of the stub stays: a key nobody wrote is named, not invented.
const { Counting } = await import("../static/js/i18n-data.js");
globalThis.__stubReturns = {
  "i18n.t": (key, vars = {}) => Counting.written("en", String(en[key] ?? `?${key}`), vars).replace(/\{(\w+)\}/g, (_, name) => (vars[name] === undefined ? `{${name}}` : vars[name])),
};
const st = await import("../static/js/state.js");
const { MachineModels, MachineModelsChoice } = await import("../static/js/machine-models.js");
const { MachineModelsSort } = await import("../static/js/machine-models-sort.js");
const { LibraryLack } = await import("../static/js/library-lack.js");
const { EngineStanding } = await import("../static/js/engine-standing.js");
const { ModelCode } = await import("../static/js/model-code.js");
const { LlamaBuild } = await import("../static/js/llama-build.js");
const { LaunchWorkspace } = await import("../static/js/launch-workspace.js");
const { EngineNote } = await import("../static/js/engine-note.js");
const { MACHINE_BUILD } = await import("../static/js/machine-build.js");
const { escapeHtml } = await import("../static/js/utils.js");
const { MachineHead, MachineHeadLive, MachineMap, MachinePanes, MachinePick } = await import("../static/js/machine-head.js");
const { JOB_MARKS } = await import("../static/js/model-jobs.js");
const pass = [];
const pin = (cond, why) => { assert.ok(cond, why); pass.push(why); };
const eq = (got, want, why) => { assert.deepEqual(got, want, why + ` (got ${JSON.stringify(got)})`); pass.push(why); };

const ROWS = [
  { kind: "model", path: "Zeta-GGUF/unsloth/Q4/zeta-Q4.gguf", sizeGb: 17.6, ggufMeta: { contextLength: 65536 } },
  { kind: "model", path: "Zeta-GGUF/unsloth/Q5/zeta-Q5.gguf", sizeGb: 20.9, ggufMeta: { contextLength: 262144 } },
  { kind: "model", path: "Alpha-GGUF/a/Q4/alpha-00001-of-00002.gguf", sizeGb: 40.5, parts: 2, partsFound: 2, ggufMeta: {} },
  { kind: "model", path: "Alpha-GGUF/a/Q4/alpha-00002-of-00002.gguf", sizeGb: 40.5, ggufMeta: {} },
  { kind: "mmproj", path: "Alpha-GGUF/a/Q4/mmproj.gguf", sizeGb: 1 },
  { kind: "model", path: "stt-GGUF/b/Q8/stt.gguf", sizeGb: 0.3, ggufMeta: { sttVariant: "gigaam" } },
  { kind: "model", path: "loose.gguf", sizeGb: 2, ggufMeta: {} },
];
const ARTIFACTS = [{ kind: "safetensors", path: "Cosmos/nvidia/ST", sizeGb: 4.8, arch: "Qwen3ForCausalLM", contextLength: 8192 }];
const cell = (over) => ({ runner: "llama.cpp", jobs: ["llm"], ctx: { set: 8192, max: 131072 }, key: "h:1", window: true, quant: "Q4", ...over, listed: over.listed ?? over.model });
const CELLS = new Map([
  ["c22030", cell({ model: "Zeta-GGUF", launch: 'data-start-a="c22030"', stop: "", repo: "  unsloth/<Zeta>-GGUF  " })],
  ["c1a2b3c4d", cell({ model: "Zeta-GGUF", quant: "Q5", launch: "", stop: 'data-stop-a="c1a2b3c4d"', repo: "other/Zeta-GGUF" })],
  ["c5e1d7a90", cell({ model: "Gone-GGUF", runner: "vLLM", ctx: null, jobs: ["llm"], launch: 'data-start-a="c5e1d7a90"', reason: "out of <memory>" })],
  ["c22050", cell({ model: "", name: "ollama-qwen", runner: "Ollama", jobs: ["llm", "nonsense"], ctx: null })],
  ["c22060", cell({ model: "", listed: "", name: "Reserved assembly", jobs: [], ctx: null })],
]);
const NODE = { id: "hotel", servers: [{ cellId: "c22030", port: null, phase: "stopped", slotConfig: { PARALLEL: "3", TEMPERATURE: "1.0", TOP_K: "" } },
                                      { cellId: "c1a2b3c4d", port: 22031, phase: "running", slotConfig: {} },
                                      { cellId: "c5e1d7a90", port: null, phase: "error", slotConfig: {} },
                                      { cellId: "c22050", port: null, phase: "stopped", slotConfig: {} },
                                      { cellId: "c22060", port: null, phase: "reserved", slotConfig: {} }] };
const STATE = { c5e1d7a90: "failed" };
const MAP = {
  node: NODE, cells: CELLS, chosen: "",
  // The machine's cells as the map reads them: the rows that name a cell, by the map's own rule.
  cellsMade() { return (this.node.servers || []).filter((s) => MachineMap.idOf(s)); },
  cellName: (s) => `${s.cellId} name`,
  benchSize: (s) => `≈${s.cellId} GiB`,
  benchVerdict: (s) => ({ tone: "good", words: `fits ${s.cellId}`, state: STATE[s.cellId] || "card" }),
  actionsHtml: (s) => `<ACTS ${s.cellId}>`,
  choiceHtml: (s) => `<CHOICE ${s.cellId}>`,
  works: (s) => s.phase === "running",
};
const choice = () => new MachineModelsChoice();
// The registry rows the engines are named by, as /api/model-notes carries them.
const ENGINE_ROWS = [
  { id: "llama-server", icon: "🦙", labelKey: "runnerLlama" },
  { id: "vllm", icon: "⚡", labelKey: "runnerVllm" },
];
// The engine IDs of issue #720, as the builder's reading of the aliases carries them (the one the list reads, AliasCatalogReader.PAGE), and the
// marks, as the page's one reading holds them (ModelFitsReading.PAGE): Alpha on E2 (said) and on E6, an ID of no engine; Zeta on E1 (seen
// working) and E2, listed the other way; stt on E1.
const { AliasCatalogReader } = await import("../static/js/build-values.js");
const { ModelFitsReading } = await import("../static/js/model-fits.js");
const ENGINE_IDS = [{ number: "E1", engine: "llama-server", name: "" }, { number: "E2", engine: "vllm", name: "" }, { number: "E6", engine: "", name: "" }];
const FITS = { "Alpha-GGUF": { E2: { source: "manual", at: null }, E6: { source: "manual", at: null } },
  "Zeta-GGUF": { E2: { source: "manual", at: null }, E1: { source: "auto", at: 1766102400 } }, "stt-GGUF": { E1: { source: "manual", at: null } } };
AliasCatalogReader.PAGE.data = { engineIds: ENGINE_IDS };
ModelFitsReading.PAGE.fits = FITS;
// The list in the pane that scrolls, as it is drawn. Until the owner's choice Б of 2026-11-08 a block of the model picked stood over it; what it said of
// a cell is the cell's row opened in the list beside the rack now (machine-head.js, pinned in test_js_machine_head.py).
const pageOf = (m) => m.listHtml();
const list = (over = {}) => { const m = new MachineModels({ map: MAP, rows: ROWS, artifacts: ARTIFACTS, ratings: { "Alpha-GGUF": -3, "stt-GGUF": 2 }, engineRows: ENGINE_ROWS, choice: choice(), ...over }); return Object.assign(m, { html: () => pageOf(m) }); };

// What is a row, and in what order: the rows as the list stands them in its usual order (MachineModelsSort), the one home of the order.
const usual = (rows) => new MachineModelsSort().order(rows);
const lines = usual(list().lines());
eq(lines.map((l) => l.name), ["Alpha-GGUF", "Cosmos", "Gone-GGUF", "loose.gguf", "stt-GGUF", "Zeta-GGUF"],
   "issue #121: by name whatever the case — loose.gguf and stt-GGUF stand among the capitals, not after them; a model with an assembly here "
   + "(Gone, Zeta) does not stand first; a mark does not sort; a file straight in the library is a row");
eq(lines.find((l) => l.name === "Zeta-GGUF").sizes, [17.6, 20.9], "a model's builds are one row with both sizes");
eq(lines.find((l) => l.name === "Alpha-GGUF").sizes, [40.5], "a later part and a projector are no builds");
eq(lines.map((l) => l.cells), [0, 0, 1, 0, 0, 2], "the cells that run each model here");
eq(lines.map((l) => "stoppedReady" in l), [false, false, false, false, false, false], "negative (issue #260): a row carries no count of stopped assemblies — the box column is gone, the count lives in the assembly block's legend alone");
eq(lines.map((l) => l.mark), [-3, 0, 0, 0, 2, 0], "the marks kept by the folder are presses: 3 dislikes, 2 likes, and no mark is 0 (issue #180)");
eq(lines.map((l) => l.rated), [true, true, true, false, true, true], "a file with no folder has nothing to keep a mark by");
// The one rule of names (issue #121): by their letters whatever their case, and two names that differ by case alone still one way.
eq(["beta", "Alpha", "zeta-mini", "alpha", "ALPHA2", "Zeta", "Gamma"].sort(MachineModelsSort.byName),
   ["Alpha", "alpha", "ALPHA2", "beta", "Gamma", "Zeta", "zeta-mini"],
   "issue #121: names by their letters whatever their case — no capital stands before a small letter for being a capital");
eq([MachineModelsSort.byName("alpha", "Alpha") > 0, MachineModelsSort.byName("Alpha", "alpha") < 0, MachineModelsSort.byName("Zeta", "Zeta")], [true, true, 0],
   "negative: names that differ by case alone are not one name to the order — the capital first — so no order rests on how the rows came in");
eq(usual([...list().lines()].reverse()).map((l) => l.name), lines.map((l) => l.name),
   "issue #121: the rows turned round on their way in leave in the same order: the usual order rests on the names and nothing else");
eq(lines.find((l) => l.name === "stt-GGUF").shownJobs, ["asr"], "a recognizer says its work");
eq(lines.find((l) => l.name === "Cosmos").shownJobs, ["llm"], "a checkpoint folder is a model with its work");
// #363: what a folder does is its runner's package's word, read off the engine rows /api/model-notes carries (`stArchs`, `jobs`).
const claimed = (engineRows) => list({ artifacts: [{ ...ARTIFACTS[0], arch: "zeta_voice" }], engineRows }).lines().find((l) => l.name === "Cosmos").shownJobs;
eq([claimed([...ENGINE_ROWS, { id: "zeta", icon: "🎙", labelKey: "", stArchs: ["zeta_voice"], jobs: ["tts"] }]), claimed(ENGINE_ROWS), claimed(null)],
   [["tts"], ["llm"], []],
   "#363: a folder of an architecture an engine's package claims does that engine's work; one no package claims is a chat (vLLM); negative: "
   + "the engine rows not read — its work is not known, not a chat by a guess");
eq(lines.find((l) => l.name === "Gone-GGUF").files, [], "a model only a cell names has no file here");
eq(usual(new MachineModels({ map: MAP, rows: null, artifacts: null, ratings: null, choice: choice() }).lines()).map((l) => l.name), ["Gone-GGUF", "Zeta-GGUF"], "lists not come yet: the cells still have their models");
eq(lines.map((l) => "chosen" in l), [false, false, false, false, false, false], "negative: a row says nothing of a chosen cell: the pick is the choice's one field, which an assembly shown moves through the builder (issue #152), never a row");
eq(list({ map: { ...MAP, chosen: "c5e1d7a90" } }).lines().map((l) => "chosen" in l), [false, false, false, false, false, false], "and nothing when one is chosen either");
{
  // Issue #155, part 2: the list of a machine's page hands each build the loads of its file that failed on that machine (its node's
  // `loadFailures`), which the quant cards read; negative: a machine that says none hands none. Issue #429: the record says the version
  // it was kept by and no engine, and each comes with what the machine's line of its engine says it runs as now (LibraryLack.failures) —
  // here llama.cpp's build of before, by the line its server says.
  const LINE = "version: 9947 (abc1234)";
  const failed = { file: "Zeta-GGUF/unsloth/Q5/zeta-Q5.gguf", runner: "llama-server", version: LINE, error: "missing tensor", line: "x", at: 5 };
  const zeta = (node) => list({ map: { ...MAP, node } }).lines().find((l) => l.name === "Zeta-GGUF").builds.map((build) => build.failures);
  eq([zeta({ ...MAP.node, llamaBinaryVersion: LINE, loadFailures: [failed] }), zeta(MAP.node)], [[[], [{ ...failed, runs: LINE }]], [[], []]],
     "issue #155: a build of the machine's list carries the failed loads of its file there, the other build none; issue #429: each with the machine's line of its engine; negative: a machine with none says none");
}

// The order of one model's cells: as this machine gave them. Until 2026-11-07 a model's default cell stood first; a cell an older controller
// marked so moves nowhere now — the mark is no rule of the page. Issue #165: and no cell names the model's repository either, in this order or
// in any other — the cells of one folder can be builds of two authors.
const oldMark = new Map([["c22030", cell({ model: "Zeta-GGUF", repo: "unsloth/Zeta-GGUF" })],
                         ["c1a2b3c4d", cell({ model: "Zeta-GGUF", quant: "Q5", defaultFor: "Zeta-GGUF", repo: "first/Zeta-GGUF" })]]);
const ordered = new MachineModels({ map: { ...MAP, cells: oldMark }, choice: choice() }).lines().find((l) => l.name === "Zeta-GGUF");
eq(ordered.launches.map((s) => s.cellId), ["c22030", "c1a2b3c4d"], "a model's cells keep the machine's order, the order they were made, an old mark of a default cell moves nothing");
eq(list().lines().find((l) => l.name === "Zeta-GGUF").sources, ["unsloth/Zeta-GGUF"],
   "issue #165: while the library lists the model, its files answer: the same two cells add nothing to the row");
eq(ordered.sources, ["unsloth/Zeta-GGUF", "first/Zeta-GGUF"],
   "issue #165: of a model no file of this library names, its cells' paths say what they say — both authors of two cells, not the first of them");
eq(new MachineModels({ map: MAP, choice: choice() }).lines().find((l) => l.name === "Zeta-GGUF").launches.map((s) => s.cellId),
   ["c22030", "c1a2b3c4d"], "negative: nothing is sorted by name, by port or by phase — c1a2b3c4d would stand first by its name");

// Figures.
eq(MachineModels.sizeWords([113202019848 / 2 ** 30]), "105.4 GiB", "issue #696: a binary size keeps its unit");
eq([MachineModels.sizeWords([17.6, 20.9]), MachineModels.sizeWords([8.8, 8.8]), MachineModels.sizeWords([])],
   ["17.6–20.9 GiB", "8.8 GiB", null], "one size, a range, and no file of it in the library is null");
// Issue #93: a build whose size is not known is said as not known — never as a 0 that opens the range.
eq([MachineModels.sizeWords([0]), MachineModels.sizeWords([null]), MachineModels.sizeWords([null, 473.1]), MachineModels.sizeWords([473.1, null, 4.2]),
    MachineModels.sizeWords([0.04, 473.1]), MachineModels.sizeWords([0.04])],
   ["?", "?", "473.1 GiB · ?", "4.2–473.1 GiB · ?", "0.04–473.1 GiB", "0.04 GiB"],
   "issue #93: a size nobody measured is «?», alone or after the known ones; a known size under 0.1 GiB keeps two decimals — no 0.0");
{
  // The builds of a model as the library's rows say them: a split model is known only while every part is there.
  const b = (row) => { const { gb, parts, found } = MachineModels.build(row); return [gb, parts, found]; };
  eq([b({ path: "D/m/Q8_0/d-00001-of-00010.gguf", sizeGb: 473.1, parts: 10, partsFound: 10 }),
      b({ path: "D/u/Q8_K_XL/d-00001-of-00009.gguf", sizeGb: 0.01, parts: 9, partsFound: 1 }),
      b({ path: "D/u/Q8_K_XL/d-00001-of-00009.gguf", sizeGb: 0.01 }),
      b({ path: "D/u/Q8_0/dspark.gguf", sizeGb: 4.2 }),
      b({ path: "D/u/Q8_0/zero.gguf", sizeGb: 0 }),
      b({ path: "D/u/Q8_0/none.gguf" })],
     [[473.1, 10, 10], [null, 9, 1], [null, 9, null], [4.2, 1, 1], [null, 1, 1], [null, 1, 1]],
     "issue #93: every part found — its size; a part of nine — not known, not the part's 0.01; parts the row does not say are read off the name and not known; a size of 0 or none is not known");
  // Issue #136: the one verdict on parts missing, which the size's hover and the launch builder's quant cards read (machine-build.js `quants`).
  eq([{ path: "D/m/Q8_0/d-00001-of-00010.gguf", sizeGb: 473.1, parts: 10, partsFound: 10 },
      { path: "D/u/Q8_K_XL/d-00001-of-00009.gguf", sizeGb: 0.01, parts: 9, partsFound: 1 },
      { path: "D/u/Q8_K_XL/d-00001-of-00009.gguf", sizeGb: 0.01, parts: 9, partsFound: 0 },
      { path: "D/u/Q8_K_XL/d-00001-of-00009.gguf", sizeGb: 0.01 },
      { path: "D/u/Q8_0/dspark.gguf", sizeGb: 4.2 }].map((row) => MachineModels.build(row).partsMissing),
     [false, true, true, false, false],
     "issue #136: parts missing only while the row counts fewer found than the build has; negative: every part found, a count the row does not say (not known), a whole file — none missing");
  // Issue #149: what the library lacks of the model a cell's config runs, by the same build's verdict — and a file no row is.
  const LLAMA = { id: "llama-server", sharedPicker: "source", modelField: "MODEL_FILE" };
  const LIB = [{ path: "G/o/Q4_0/g-Q4_0.gguf", kind: "model", sizeGb: 4 },
               { path: "D/u/Q8_K_XL/d-00001-of-00009.gguf", kind: "model", sizeGb: 0.01, parts: 9, partsFound: 1 },
               { path: "D/m/Q8_0/d-00001-of-00002.gguf", kind: "model", sizeGb: 60, parts: 2, partsFound: 2 }];
  const ARTS = [{ path: "LFM/LiquidAI/default", kind: "lfm-audio-st", sizeGb: 3 }];
  const lack = (file, runner = LLAMA, rows = LIB, field = "MODEL_FILE", machine = null) => MachineModels.lack({ [field]: file }, runner, rows, ARTS, [], machine);
  eq([lack("G/o/Q4_0/g-Q4_0.gguf"), lack("D/m/Q8_0/d-00001-of-00002.gguf"), lack("D/u/Q8_K_XL/d-00001-of-00009.gguf"), lack("G/o/Q4_0/gone-Q4_0.gguf"),
      lack("LFM/LiquidAI/default", { id: "lfm-audio", sharedPicker: "source", modelField: "MODEL_FILE" }),
      lack("LFM/LiquidAI/gone", { id: "lfm-audio", sharedPicker: "source", modelField: "MODEL_FILE" })],
     [null, null, { state: "parts", found: 1, parts: 9 }, { state: "absent" }, null, { state: "absent" }],
     "issue #149: a file held whole lacks nothing; a split build of parts missing lacks its parts (the Quant step's verdict, issue #136); a file no row of the library is, a folder no artifact is — absent");
  eq([lack("Qwen/Qwen3-8B", { id: "vllm", sharedPicker: "aim", modelField: "VLLM_MODEL" }, LIB, "VLLM_MODEL"),
      lack("large-v3", { id: "whisper", sharedPicker: "carrier", modelField: "WHISPER_MODEL" }, LIB, "WHISPER_MODEL"),
      lack("x.gguf", null), lack("/models/G/o/Q4_0/gone-Q4_0.gguf"), lack(""), MachineModels.lack({ MODEL_FILE: "G/o/Q4_0/gone-Q4_0.gguf" }, LLAMA, undefined, ARTS)],
     [null, null, null, null, null, null],
     "negative (issue #149): nothing is refused on a guess — a runner that takes no file of the library by name (vLLM's id, whisper's size), no runner known, a path outside the library, no path, the library's rows not read yet");
  eq([LibraryLack.words({ state: "absent" }), LibraryLack.short({ state: "absent" }), LibraryLack.words(null), LibraryLack.short(null),
      LibraryLack.words({ state: "nonsense" })],
     ["the library has no file of this model — fetch it on /hf first", "not in the library", "", "", ""],
     "issue #149: an absent file in words, long for the ⟦active⟧ and the power switch, short beside the quant; nothing lacking says nothing, and a state nobody named neither");
  // Issue #170: the library having nothing is not the end of the question — the machine the cell lives on may hold the file itself, and its start reads
  // that copy (`ensure_file`). The answer comes from what the scout says of its cache, and a machine that cannot say is not answered for.
  const HERE = { copies: ["G/o/Q4_0/gone-Q4_0.gguf", "LFM/LiquidAI", "org/x/one.gguf"], more: false, off: false, cacheModels: true };
  const onMachine = (file, machine, runner = LLAMA, rows = LIB) => lack(file, runner, rows, "MODEL_FILE", machine)?.state ?? null;
  eq([onMachine("G/o/Q4_0/gone-Q4_0.gguf", HERE), onMachine("LFM/LiquidAI/gone", HERE, { id: "lfm-audio", sharedPicker: "source", modelField: "MODEL_FILE" }),
      onMachine("org/x/one.gguf", { ...HERE, copies: ["org/x"] }), onMachine("G/o/Q4_0/gone-Q4_0.gguf", { ...HERE, off: true }),
      onMachine("G/o/Q4_0/gone-Q4_0.gguf", { ...HERE, cacheModels: false }), onMachine("G/o/Q4_0/gone-Q4_0.gguf", { ...HERE, more: true }),
      onMachine("G/o/Q4_0/gone-Q4_0.gguf", { ...HERE, copies: undefined }), onMachine("G/o/Q4_0/gone-Q4_0.gguf", null),
      onMachine("G/o/Q4_0/g-Q4_0.gguf", { ...HERE, copies: [] })],
     ["cached", "cached", "cached", "absent", "absent", "absent", "absent", "absent", null],
     "issue #170: файла нет в библиотеке, а копия на машине — это «копия на машине», а не отказ: копия по имени и папка, принесённая целиком (её имя отвечает за то, что под ней); negative: машина с выключенным кэшем и ячейка, читающая модели по сети, копии не касаются; список, который не влез в доклад, и скаут, который ничего не сказал, — не ответ; файл, который в библиотеке есть, читается по ответу библиотеки");
  eq([LibraryLack.words({ state: "cached" }), LibraryLack.short({ state: "cached" }), LibraryLack.refuses({ state: "cached" })],
     ["no copy in the library — this machine starts from its own copy", "copy on the machine", false],
     "issue #170: копия на машине — в словах (длинные для ▶ и «Питания», короткие для узла «Квант») и старта не отнимает");
  // Issue #155: what the file's header says of its tensors (ggufMeta.fits, the controller's GgufHeader) is the build's verdict too: a file
  // cut short lacks its end; one whose header says nothing of it was not checked, and is neither whole nor cut short; parts missing come first.
  const head = (fits) => ({ path: "M/o/F16/m-F16.gguf", kind: "model", sizeGb: 1.1, ggufMeta: fits === undefined ? {} : { fits } });
  eq([MachineModels.build(head(false)).lack, MachineModels.build(head(true)).lack, MachineModels.build(head(null)).lack, MachineModels.build(head(undefined)).lack,
      MachineModels.build({ ...head(false), path: "D/u/Q8_K_XL/d-00001-of-00009.gguf", parts: 9, partsFound: 1 }).lack,
      MachineModels.lack({ MODEL_FILE: "M/o/F16/m-F16.gguf" }, LLAMA, [head(false)]), MachineModels.lack({ MODEL_FILE: "M/o/F16/m-F16.gguf" }, LLAMA, [head(null)])],
     [{ state: "broken" }, null, null, null, { state: "parts", found: 1, parts: 9 }, { state: "broken" }, null],
     "issue #155: a header whose tensors lie past the file's end — cut short, on the build and on the file a cell runs; negative: a header that says they fit, and one that says nothing (not checked) — no verdict; a split build of parts missing says its parts first");
  eq([LibraryLack.words({ state: "broken" }), LibraryLack.short({ state: "broken" })],
     ["the file is cut short: tensors its header lists lie past its end — fetch it again on /hf", "file cut short"],
     "issue #155: a file cut short in words, whole and short");
  // Issue #155, part 2: a load of the file that failed on the machine with an engine, as the controller keeps it (the machine's
  // `loadFailures`): the same verdict, of the engine at hand — the file's own verdict first, and none for another engine or for none.
  // Issue #429: the record names no engine and says the version it was kept by (`version`) — on a machine of no version of llama.cpp's
  // package, the line of its build of before; the engine at hand is its row of the registry, and the row names it.
  const LLAMA_ROW = { ...LLAMA, labelKey: "runnerLlama" };
  const FAILED = { file: "M/o/F16/m-F16.gguf", runner: "llama-server", version: "version: 9947 (abc1234)",
                   error: "wrong number of tensors", line: "llama_model_load: error loading model: done_getting_tensors: wrong number of tensors", at: 1794830400 };
  const OTHER = { ...FAILED, file: "M/o/Q8_0/m-Q8_0.gguf" };
  const tried = MachineModels.build(head(true), [OTHER, FAILED, null]);
  eq([tried.failures, MachineModels.build(head(true)).failures, MachineModels.build(head(true), "junk").failures],
     [[FAILED], [], []],
     "issue #155: a build carries the failed loads of its own file on the machine, and none of another file; negative: a machine that remembers none, or says no list — none");
  const failedLack = { state: "failed", error: FAILED.error, engine: "llama.cpp", version: FAILED.version, at: FAILED.at, line: FAILED.line };
  eq([LibraryLack.of(tried, LLAMA_ROW), LibraryLack.of(tried, { ...LLAMA_ROW, id: "prism" }), LibraryLack.of(tried, { id: "" }), LibraryLack.of(tried),
      LibraryLack.of(tried, "llama-server"),
      LibraryLack.of(MachineModels.build(head(false), [FAILED]), LLAMA_ROW), LibraryLack.of(MachineModels.build(head(true)), LLAMA_ROW), LibraryLack.of(null, LLAMA_ROW)],
     [failedLack, null, null, null, null, { state: "broken" }, null, null],
     "issue #155: the verdict of a build with an engine — its failed load with that engine, the engine named by its row (#429); negative: another engine, no engine at hand (no load to speak of), an engine's id where its row belongs (#429: a word is no row, and names nothing), a file cut short (the library's verdict first), a file never tried there (not checked, never «loads»), no build at all");
  eq([MachineModels.lack({ MODEL_FILE: FAILED.file }, LLAMA_ROW, [head(true)], [], [FAILED]), MachineModels.lack({ MODEL_FILE: FAILED.file }, LLAMA_ROW, [head(true)], [], [OTHER]),
      MachineModels.lack({ MODEL_FILE: FAILED.file }, { ...LLAMA_ROW, id: "prism" }, [head(true)], [], [FAILED]), MachineModels.lack({ MODEL_FILE: FAILED.file }, LLAMA_ROW, [], [], [FAILED]),
      MachineModels.lack({ MODEL_FILE: FAILED.file }, LLAMA_ROW, [head(true)])],
     [failedLack, null, null, { state: "absent" }, null],
     "issue #155: the file a cell runs, with the cell's engine on its machine — a failed load; negative: another file's failure, another engine's cell, a file the library lacks (absent first), a machine that says none");
  eq([LibraryLack.refuses({ state: "parts" }), LibraryLack.refuses({ state: "absent" }), LibraryLack.refuses({ state: "broken" }), LibraryLack.refuses(failedLack),
      LibraryLack.refuses(null), LibraryLack.refuses({ state: "nonsense" })],
     [true, true, true, false, false, true],
     "issue #155: the library's verdicts refuse a start; a failed load refuses nothing — the operator may try it on purpose; negative: no verdict refuses nothing, and a state nobody named is refused, not offered on a guess");
  eq([LibraryLack.short(failedLack), LibraryLack.words(failedLack), LibraryLack.asked(failedLack), LibraryLack.asked({ state: "broken" }), LibraryLack.asked(null)],
     ["did not load last time: wrong number of tensors (llama.cpp b9947, 11/16)",
      "did not load last time: wrong number of tensors (llama.cpp b9947, 11/16). The log said: “llama_model_load: error loading model: done_getting_tensors: wrong number of tensors”",
      "Last time this file did not load: wrong number of tensors (llama.cpp b9947, 11/16).", "", ""],
     "issue #155: a failed load in words — the cause, the engine and its version (#429: llama.cpp's build of before by its number after a «b», as the chip says it), the day; whole with the log's line; and what a start says before its question; negative: a verdict that refuses, and none, add nothing to a start's question");
  eq([LibraryLack.day(1794830400, "ru"), LibraryLack.day(1794830400, "en"), LibraryLack.day(1794830400, () => 0), LibraryLack.day(1794830400, ""),
      LibraryLack.day(0), LibraryLack.day(undefined), LibraryLack.day("x")],
     ["16.11", "11/16", "11/16", "11/16", "", "", ""],
     "issue #155: the day in the page's language, Latin digits; a language nobody named is English; negative: no moment — no day made up");
  eq([LibraryLack.short({ ...failedLack, version: "version: unknown" }), LlamaBuild.tag("version: 9947 (abc1234)"), LlamaBuild.tag("version: 0.8.0-dev (build 2744, commit 8642541b2)"), LlamaBuild.tag("b12854"), LlamaBuild.tag(null)],
     ["did not load last time: wrong number of tensors (llama.cpp version: unknown, 11/16)", "b9947", "b2744", "", ""],
     "issue #155: a build by its tag, as the chip says it, of both forms of the line (#429); negative: a line that names no number is said as the scout said it — never a number made up —, a version of a package is no line of a build, and none is none");
  // Issue #429: what a machine's line of an engine says a start of it runs as (EngineStanding.runsAs, the board's chip of llama.cpp reads it
  // so): the version of its package in use there — the package's own, or chosen for the machine —, with no version of the package there
  // llama.cpp's build of before by its line; "" where the line says none.
  const RUNS = "version: 9947 (abc1234)";
  const pkg = (use, versions = ["b12854", "b13000"]) => ({ versions, use, pin: "b12854" });
  const PIN = { "llama-server": pkg({ state: "pin", version: "b12854", chosen: null }) };
  const CHOSEN = { "llama-server": pkg({ state: "chosen", version: "b13000", chosen: "b13000" }) };
  const IDLE = { "llama-server": pkg({ state: "none", version: null, chosen: null }) };
  const MISSING = { "llama-server": pkg({ state: "missing", version: null, chosen: "b13100" }) };
  const UNREAD = { "llama-server": pkg({ state: "unreadable", why: "x" }) };
  const on = (enginePackages, llamaBinaryVersion = RUNS, extra = {}) => ({ llamaBinaryVersion, enginePackages, ...extra });
  eq([EngineStanding.runsAs(on(PIN), "llama-server"), EngineStanding.runsAs(on(CHOSEN), "llama-server"), EngineStanding.runsAs(on(IDLE), "llama-server"),
      EngineStanding.runsAs(on({}), "llama-server"), EngineStanding.runsAs(on({ prism: pkg({ state: "pin", version: "prism-b10743-adfffbe", chosen: null }, ["prism-b10743-adfffbe"]) }), "prism"),
      EngineStanding.runsAs(on(MISSING), "llama-server"), EngineStanding.runsAs(on(UNREAD), "llama-server"), EngineStanding.runsAs(on(IDLE, ""), "llama-server"),
      EngineStanding.runsAs(on({}), "prism"), EngineStanding.runsAs(on({ fork: pkg({ state: "none", version: null, chosen: null }, ["f1"]) }), "fork"),
      EngineStanding.runsAs(null, "llama-server")],
     ["b12854", "b13000", "", RUNS, "prism-b10743-adfffbe", "", "", "", "", "", ""],
     "issue #429: an engine runs as the version of its package in use — the package's, or chosen for the machine —, with no version of the package there as llama.cpp's build of before by its line; negative: versions held and none in use (#568: a start is refused), a chosen version the machine lost, a choice that does not read, no line of a build of before, an engine of no version and no build of before (PrismML, a fork added by link whose pin the line does not name), no machine — none said");
  eq([LibraryLack.failures(on(PIN, RUNS, { loadFailures: [FAILED, null, "junk", { ...FAILED, runner: "prism" }] })),
      LibraryLack.failures({ loadFailures: "junk" }), LibraryLack.failures({}), LibraryLack.failures(null)],
     [[{ ...FAILED, runs: "b12854" }, { ...FAILED, runner: "prism", runs: "" }], [], [], []],
     "issue #429: a machine's failures as the page reads them — each with what the machine's line of its engine says it runs as; negative: a record that is no record, a list that is none and no machine — none");
  // The words name the version the machine's line says (the board's chip), trusted over the version the controller kept the failure by,
  // which is said where the line says none; the engine is named by its row: the package's name, else the dictionary's, else its id.
  const told = (node, runner = LLAMA_ROW) => LibraryLack.short(LibraryLack.of(MachineModels.build(head(true), LibraryLack.failures(node)), runner));
  const kept = (version, runner = "llama-server") => [{ ...FAILED, runner, version }];
  const PRISM_ROW = { id: "prism", labelKey: "runnerPrism", sharedPicker: "source", modelField: "MODEL_FILE" };
  const FORK_ROW = { id: "fork", words: { name: { en: "Fork of llama", ru: "Форк llama" } }, sharedPicker: "source", modelField: "MODEL_FILE" };
  const cause = "did not load last time: wrong number of tensors";
  eq([told(on(PIN, RUNS, { loadFailures: kept("b12854") })), told(on({}, RUNS, { loadFailures: kept(RUNS) })), told(on(IDLE, RUNS, { loadFailures: kept("b13000") })),
      told(on(CHOSEN, RUNS, { loadFailures: kept("b12854") })), told(on({}, "version: 9950 (def5678)", { loadFailures: kept(RUNS) })),
      told(on(MISSING, RUNS, { loadFailures: kept("b12854") })), told(on(UNREAD, RUNS, { loadFailures: kept("b12854") })),
      told(on({}, RUNS, { loadFailures: kept("prism-b10743-adfffbe", "prism") }), PRISM_ROW),
      told(on({ fork: pkg({ state: "none", version: null, chosen: null }, ["fork-b1"]) }, RUNS, { loadFailures: kept("fork-b1", "fork") }), FORK_ROW),
      told(on({}, "", { loadFailures: kept("") })), told(on(PIN, RUNS, { loadFailures: kept("b12854") }), { id: "llama-server", sharedPicker: "source" })],
     [`${cause} (llama.cpp b12854, 11/16)`, `${cause} (llama.cpp b9947, 11/16)`, `${cause} (llama.cpp b13000, 11/16)`,
      `${cause} (llama.cpp b13000, 11/16)`, `${cause} (llama.cpp b9950, 11/16)`,
      `${cause} (llama.cpp b12854, 11/16)`, `${cause} (llama.cpp b12854, 11/16)`,
      `${cause} (PrismML prism-b10743-adfffbe, 11/16)`, `${cause} (Fork of llama fork-b1, 11/16)`,
      `${cause} (llama.cpp ?, 11/16)`, `${cause} (llama-server b12854, 11/16)`],
     "issue #429: a failed load names its engine and the version it runs as on the machine — the version of llama.cpp's package in use, its build of before by its number; where the machine's line and the record differ, the line's (a version chosen since, a build of before rebuilt); negative: where the line says none — versions held and none in use, a chosen version lost, a choice unread, an engine of no line (PrismML, a fork added by link) — the record's, as it was said; neither says one — «?», the chip's word for a version not known; a row of no words — the engine's id");
}
{
  // Issue #93 as the owner saw it: DeepSeek-V4.1-Flash-1017-GGUF holds a whole Q8_0 of ten parts, the first part of nine of Unsloth's Q8_K_XL (the
  // one header Strata reads) and a draft of its own. The row said "0.0–473.1 GB": the part's 0.01 GB opened the range as the model's smallest build.
  const deep = [
    { kind: "model", path: "DeepSeek-V4.1-Flash-1017-GGUF/mrfakename/Q8_0/DeepSeek-V4.1-Flash-1017-Q8_0-00001-of-00010.gguf", sizeGb: 473.1, parts: 10, partsFound: 10, ggufMeta: {} },
    { kind: "model", path: "DeepSeek-V4.1-Flash-1017-GGUF/mrfakename/Q8_0/DeepSeek-V4.1-Flash-1017-Q8_0-00002-of-00010.gguf", sizeGb: 49.1, ggufMeta: {} },
    { kind: "model", path: "DeepSeek-V4.1-Flash-1017-GGUF/unsloth/Q8_K_XL/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf", sizeGb: 0.01, parts: 9, partsFound: 1, ggufMeta: {} },
    { kind: "model", path: "DeepSeek-V4.1-Flash-1017-GGUF/unsloth/Q8_0/dspark-DeepSeek-V4.1-Flash-1017-Q8_0.gguf", sizeGb: 4.2, ggufMeta: {} },
  ];
  const deepList = new MachineModels({ map: { ...MAP, node: { id: "hotel", servers: [] }, cells: new Map() }, rows: deep, choice: choice() });
  const line = deepList.lines()[0];
  eq([line.name, line.files.length, line.sizes], ["DeepSeek-V4.1-Flash-1017-GGUF", 3, [473.1, null, 4.2]],
     "issue #93: three builds, the later part is none; the part of nine weighs what is not known");
  const deepRow = deepList.listHtml();
  pin(deepRow.includes(">4.2–473.1 GiB · ?</span>") && !deepRow.includes("0.0") && !deepRow.includes("0.01"),
      "issue #93: the row says the known builds and a «?» for the one with parts missing — no 0.0 opens the range");
  pin(deepRow.includes('<span class="machine-model-sizes" title="mrfakename/Q8_0 · 473.1 GiB\nunsloth/Q8_K_XL · 1 of 9 parts in the library — size not known\nunsloth/Q8_0 · 4.2 GiB">'),
      "issue #90: the hover of the size says every build by its folders, with its size or why it is not known");
  pin(deepRow.includes('<span class="machine-model-sizes" title="') && MachineModels.sizesTitle({ builds: [] }) === "not in the library"
      && MachineModels.sizesTitle({ builds: [MachineModels.build({ path: "loose.gguf" })] }) === "loose.gguf · size not known",
      "the hover with no file: «not in the library»; a file straight in the library is named by itself, its size not known when nobody measured it");
  // Issue #217: the UD- variant and the plain scheme are two builds, named apart by their folders — the size hover the quant
  // cards read (machine-build.js `quants`, pinned in test_js_machine_build.py) never shows one label for the two.
  eq(MachineModels.sizesTitle({ builds: [
       MachineModels.build({ path: "Qwen3.8-Flash-Next-GGUF/unsloth/Q4_K_XL/Qwen3.8-Flash-Next-Q4_K_XL-00001-of-00004.gguf", sizeGb: 20, parts: 4, partsFound: 4 }),
       MachineModels.build({ path: "Qwen3.8-Flash-Next-GGUF/unsloth/UD-Q4_K_XL/Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf", sizeGb: 21, parts: 4, partsFound: 4 })] }),
     "unsloth/Q4_K_XL · 20.0 GiB\nunsloth/UD-Q4_K_XL · 21.0 GiB",
     "issue #217: обе папки замера — Q4_K_XL и UD-Q4_K_XL — названы раздельно, каждая со своим весом; UD-вариант не подменяется обычным квантом");
}
{
  // Issue #213: the listing asks the runner how many parts complete a set (strata-ds `parts_brought`, the rule a start reads):
  // ISTA-DASLab's set names six parts and brings five — the sixth is the Engram, named apart, and does not exist on HF. These rows
  // are as the listing sends them: `parts` is the count the build is whole at, the runner's answer, not the name's. The name alone
  // called the whole set short forever — a «?» on what lay whole, and the operator re-downloaded it. The honest part of nine keeps its «?».
  const set = "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ2_XS/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ2_XS-00001-of-00006.gguf";
  const whole = { kind: "model", path: set, sizeGb: 144.6, parts: 5, partsFound: 5, ggufMeta: {} };
  const honest = { kind: "model", path: "DeepSeek-V4.1-Flash-1017-GGUF/unsloth/Q8_K_XL/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf", sizeGb: 0.01, parts: 9, partsFound: 1, ggufMeta: {} };
  const b = (row) => { const { gb, parts, found, partsMissing, lack } = MachineModels.build(row); return [gb, parts, found, partsMissing, lack]; };
  eq([b(whole), b({ ...whole, partsFound: 4 }), b(honest),
      b({ kind: "model", path: "D/I/IQ1_M/d-IQ1_M-00001-of-00004.gguf", sizeGb: 30, parts: 4, partsFound: 4, ggufMeta: {} })],
     [[144.6, 5, 5, false, null], [null, 5, 4, true, { state: "parts", found: 4, parts: 5 }],
      [null, 9, 1, true, { state: "parts", found: 1, parts: 9 }], [30, 4, 4, false, null]],
     "issue #213: five of the six-named set is whole — its size, no verdict, and the row's count wins over the name's; four of the five the rule brings is short; the honest part of nine keeps its verdict; the four-part layout is whole by the name");
  const m = new MachineModels({ map: { ...MAP, node: { id: "hotel", servers: [] }, cells: new Map() }, rows: [whole, honest], choice: choice() });
  const lines = usual(m.lines());
  eq(lines.map((line) => MachineModels.sizeWords(line.sizes)), ["?", "144.6 GiB"],
     "issue #213: the whole set says its size — no «?»; the honest part of nine says «?»");
  const html = m.listHtml();
  pin(html.includes('<span class="machine-model-sizes" title="ISTA-DASLab/IQ2_XS · 144.6 GiB">144.6 GiB</span>'),
      "issue #213: the whole set's row says its size, and the hover names the build whole — no «?» in the size cell");
  pin(html.includes('<span class="machine-model-sizes" title="unsloth/Q8_K_XL · 1 of 9 parts in the library — size not known">?</span>'),
      "issue #213: the honest part of nine keeps its «?» and the hover says why — one of nine, not five of six");
  const at = html.indexOf('data-machine-model="DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF"');
  const next = html.indexOf('data-machine-model="', at + 24);
  pin(at !== -1 && !html.slice(at, next === -1 ? html.length : next).includes("?"),
      "issue #213: no «?» anywhere on the whole set's row — the operator does not re-download what lies whole");
}
// The line of what a saved build launches with (#737 remark 7, #652 step 7): the values it starts from, by alias ID, and only the aliases its
// engine ID has a command for; never «parallel» (the owner, 2026-12-22: «только тут вообще можно "папраллельность" не указывать») — the build's fields are read only where the engine ID starts from fields. Real contract, real engine IDs.
{
  const { SettingsLine } = await import("../static/js/settings-line.js");
  const { BuildAliasValues } = await import("../static/js/build-values.js");
  const BV = JSON.parse((await import("node:fs")).readFileSync(new URL("../contract/build_values.json", import.meta.url), "utf8"));
  const data = (on) => ({ groups: BV.groups, aliases: BV.aliases, unread: 0, roles: BV.aliases.filter((a) => a.role).map((a) => ({ id: a.role, holder: a.id })),
    engineIds: BV.engineIds.map((row) => ({ ...row, name: null, fromCommands: on.includes(row.engine) })) });
  const on = (engine, number, ...values) => BuildAliasValues.onPage(number, engine, data(values));
  const FIELDS = { PARALLEL: "1", BATCH_SIZE: "1024", TEMPERATURE: "1.0", TOP_K: "", TOP_P: 0.95 };
  const basaltOnValues = on("basalt", "E3", "basalt");
  const basalt = (values) => ({ cellId: "cac665ee3", engineId: "E3", slotConfig: FIELDS, slotValues: values });
  // Basalt has a command for none of the line's settings but the one the line never says.
  eq(SettingsLine.of(basalt({ parallel: "2" }), basaltOnValues), "", "a Basalt build of parallel 2 has nothing to name");
  // Step 7 of #652: Basalt has no batch; a value or a field left over for it is not a setting of the build.
  eq(SettingsLine.of(basalt({ parallel: "2", batch: "512" }), basaltOnValues), "", "a value of an alias Basalt has no command for is not said");
  eq(SettingsLine.of(basalt({ parallel: "2", temperature: "0.6", "top-p": "0.9" }), basaltOnValues), "", "an alias with no command on Basalt's ID says nothing");
  eq(SettingsLine.of(basalt(null), basaltOnValues), "", "a build of such an ID that keeps no values says no field: the page makes up no values");
  // llama.cpp on fields keeps its fields — those its ID has a command for; an empty one is left out.
  const llama = (over) => ({ cellId: "c1", engineId: "E1", slotConfig: { ...FIELDS, ...over }, slotValues: null });
  eq(SettingsLine.of(llama({}), on("llama-server", "E1")), "batch 1024 · temp 1.0 · top_p 0.95", "llama.cpp on fields says its fields, an empty one left out");
  eq(SettingsLine.of(llama({}), on("llama-server", "E1")).includes("batch"), true, "llama.cpp with BATCH_SIZE says batch");
  eq(SettingsLine.of(llama({ BATCH_SIZE: "" }), on("llama-server", "E1")).includes("batch"), false, "negative: llama.cpp with no BATCH_SIZE says none");
  // llama.cpp on values: the values, in order.
  eq(SettingsLine.of({ ...llama({}), slotValues: { batch: "256", parallel: 4, temperature: "0.6" } }, on("llama-server", "E1", "llama-server")), "batch 256 · temp 0.6",
     "llama.cpp on values says the values it starts from, not the old fields, in the line's order");
  // A fields build of vLLM, which has no batch command either.
  eq(SettingsLine.of({ cellId: "c2", engineId: "E2", slotConfig: FIELDS, slotValues: null }, on("vllm", "E2")), "", "vLLM on fields has a command for parallel alone: nothing to name");
  eq(SettingsLine.of({ cellId: "c3", slotConfig: { RUNNER: "whisper", PARALLEL: "1", BATCH_SIZE: "1024" } }, on("whisper", "")), "",
     "a speech engine on fields, with no engine ID, has neither: nothing to name");
  // Absence is said: no aliases read is no empty line.
  eq(SettingsLine.of(llama({}), null), (await import("../static/js/build-values.js")).AliasCatalogReader.PAGE.unreadWords(), "while the aliases are not read the line says so, and none of the fields");
  eq(SettingsLine.of(undefined, on("llama-server", "E1")), "", "no build says nothing");
  // The live caravan's aliases (#737 remark 7, the second round): every ID is the controller's «u-…» (#651 step 7), every name the owner's,
  // the roles name those IDs. A meaning no role names is found by the flag its command writes on the build's engine ID.
  const owned = BV.aliases.map((alias) => ({ ...alias, id: `u-${alias.id}`, name: `настройка ${alias.id}` }));
  const liveData = (fromCommands, aliases = owned) => ({ ...data(fromCommands), aliases,
    roles: aliases.filter((a) => a.role).map((a) => ({ id: a.role, holder: a.id })) });
  const live = (engine, number, fromCommands, aliases) => BuildAliasValues.onPage(number, engine, liveData(fromCommands, aliases));
  const onValues = (values) => ({ cellId: "c22007", engineId: "E1", slotConfig: FIELDS, slotValues: values });
  const SIX = { "u-parallel": "3", "u-batch": "2048", "u-temperature": "1.0", "u-top-p": "0.95", "u-top-k": "64", "u-min-p": "0.05" };
  const llamaLive = live("llama-server", "E1", ["llama-server"]);
  eq(SettingsLine.of(onValues(SIX), llamaLive), "batch 2048 · temp 1.0 · top_p 0.95 · top_k 64 · min_p 0.05",
     "a llama.cpp build on values says all five settings, whatever ID its aliases have");
  eq(SettingsLine.of(onValues({ "u-parallel": "3", "u-batch": "2048", "u-temperature": "1.0", "u-top-p": "0.95", "u-top-k": "64" }), llamaLive),
     "batch 2048 · temp 1.0 · top_p 0.95 · top_k 64", "the live build c22007");
  const sixFields = { PARALLEL: "1", BATCH_SIZE: "1024", TEMPERATURE: "0.7", TOP_P: "0.8", TOP_K: "20", MIN_P: "0.01" };
  eq(SettingsLine.of(llama(sixFields), live("llama-server", "E1", [])), "batch 1024 · temp 0.7 · top_p 0.8 · top_k 20 · min_p 0.01",
     "and so does a llama.cpp build on fields");
  eq(SettingsLine.of({ ...onValues(SIX), engineId: "E3" }, live("basalt", "E3", ["basalt"])), "",
     "negative: a setting whose alias has no command on the build's engine ID is not said, its value kept");
  const noTopK = owned.map((alias) => (alias.id === "u-top-k" ? { ...alias, commands: {} } : alias));
  eq(SettingsLine.of(onValues(SIX), live("llama-server", "E1", ["llama-server"], noTopK)), "batch 2048 · temp 1.0 · top_p 0.95 · min_p 0.05",
     "negative: top_k alone loses its command on llama.cpp's ID, and top_k alone is not said");
  // The command's flag is the carrier: llama.cpp's other spelling of the temperature, a second alias of one flag that holds no value.
  const spelled = owned.map((alias) => (alias.id === "u-temperature" ? { ...alias, commands: { E1: { words: ["--temperature", "{v}"] } } } : alias));
  const twin = owned.map((alias) => (alias.id === "u-min-p" ? { ...alias, commands: { E1: { words: ["--temp", "{v}"] } } } : alias));
  eq(SettingsLine.of(onValues({ "u-temperature": "0.6" }), live("llama-server", "E1", ["llama-server"], spelled)), "temp 0.6",
     "--temperature is the temperature too");
  eq(SettingsLine.of(onValues({ "u-min-p": "0.6" }), live("llama-server", "E1", ["llama-server"], twin)), "temp 0.6",
     "of two aliases that write --temp, the one the build keeps a value of is said, once");
  // No line of any build on any engine says «parallel», though each keeps it: by value and by field, by the contract's IDs and the live ones.
  const lines = BV.engineIds.flatMap((row) => [[data, SIX, "parallel"], [liveData, SIX, "u-parallel"]].flatMap(([made, values, id]) => [[], [row.engine]].map((from) =>
    SettingsLine.of({ cellId: "c9", engineId: row.number, slotConfig: sixFields, slotValues: from.length ? { ...values, [id]: "7" } : null },
      BuildAliasValues.onPage(row.number, row.engine, made(from))))));
  eq([lines.length, lines.filter((line) => line.includes("parallel"))], [BV.engineIds.length * 4, []], "negative: «parallel» is in no line");
  pin(lines.some((line) => line.includes("batch")), "and the lines that were looked at are no empty ones: llama.cpp's say their batch");
}

// The box column is gone (issue #260, the owner: «удаляем столбец с коробками»): no 📦 in the list and no helper of it; the per-cell boxes
// of old (issue #6) are gone too — no mark per cell, no +N, nothing of them kept.
pin(typeof MachineModels.cellMarks === "undefined" && typeof MachineModels.cellsHtml === "undefined"
    && typeof MachineModels.CELL_MARK === "undefined" && typeof MachineModels.MARKS_FIT === "undefined",
    "negative (issue #6): the per-cell boxes are gone with their helpers — the owner: \"ячейки уберем, не будем их сохранять\"");
pin(typeof MachineModels.stoppedHtml === "undefined" && typeof MachineModels.endHtml === "undefined",
    "negative (issue #260): the box column is gone with its helpers — no stoppedHtml and no endHtml");

// The work: its marks, from the vocabulary.
eq(["llm", "asr", "speech-translate", "voice-chat"].map((j) => MachineModels.jobHtmlWord(j)),
   [`${JOB_MARKS.llm} LLM`, `${JOB_MARKS.asr} speech → text`, `${JOB_MARKS["speech-translate"]} speech → translation`, `${JOB_MARKS["voice-chat"]} speech → speech`], "a work says its mark from JOB_MARKS, then its label");

// The row.
const html = list().html();
const row = (text, name) => text.slice(text.indexOf(`data-machine-model="${name}"`), text.indexOf("data-machine-model=", text.indexOf(`data-machine-model="${name}"`) + 10) + 1 || undefined);
// A row's own tag, its class with it: `row` starts after the class, and runs on into the class of the row under it.
const rowTag = (text, name) => (text.match(new RegExp(`<div class="[^"]*" data-machine-model="${name.replace(/\./g, "\\.")}"[^>]*>`)) || [""])[0];
// The rows' names in the order the list draws them.
const drawnOrder = (text) => [...text.matchAll(/data-machine-model="([^"]+)"/g)].map((m) => m[1]);
pin(html.includes('data-t="machine-models" data-t-state="models"'), "the list says it holds models");
eq(drawnOrder(html), ["Alpha-GGUF", "Cosmos", "Gone-GGUF", "loose.gguf", "stt-GGUF", "Zeta-GGUF"], "issue #121: the list is drawn in the usual order — by name");
const zeta = row(html, "Zeta-GGUF");
pin(zeta.includes("17.6–20.9 GiB") && zeta.includes('<span class="machine-model-job" title="LLM"><span class="machine-model-job-one">⟦text⟧ LLM</span></span>'), "a row: its work with its mark and its sizes; no ⟦models⟧ — the box column is gone (issue #260)");
// Issue #90: two works are two boxes, the column breaks between them and never inside one; the hover says them all.
{
  const { ModelFacts } = await import("../static/js/model-facts.js");
  const omni = { name: "Omni", repo: "", shownJobs: ["llm", "voice-chat"], builds: [], sizes: [], window: ModelFacts.blank() };
  const two = MachineModels.jobHtml(omni) + MachineModels.sizesHtml(omni);
  pin(two.includes(`<span class="machine-model-job" title="LLM, speech → speech"><span class="machine-model-job-one">${JOB_MARKS.llm} LLM</span>, <span class="machine-model-job-one">${JOB_MARKS["voice-chat"]} speech → speech</span></span>`),
      "issue #90: «LLM, speech → speech» — each work a box of its own, a comma between, the whole in the hover");
  pin(two.includes('<span class="machine-model-sizes" title="not in the library">not in the library</span>'),
      "issue #90: «not in the library» whole in the hover of the size column too");
}
pin(!/\b2 cells</.test(zeta) && !zeta.includes("⏸") && (zeta.match(/⟦models⟧/g) || []).length === 0, "negative: no count text, no ⏸ badge, and no ⟦models⟧ at all in the row (issue #260)");
pin(row(html, "stt-GGUF").includes('<span class="machine-model-job" title="speech → text"><span class="machine-model-job-one">⟦asr⟧ speech → text</span></span>'), "another work, its own mark");
pin(row(html, "Gone-GGUF").includes("not in the library") && !row(html, "Gone-GGUF").includes("⟦models⟧"), "no file here: said, no size made up; no ⟦models⟧ — the box column is gone (issue #260)");
pin(!row(html, "Cosmos").includes("⟦models⟧") && rowTag(html, "Cosmos").startsWith('<div class="machine-model" data-machine-model="Cosmos" data-machine-model-cells="0"'),
    "no cell here: no ⟦models⟧ (issue #260), and the row is no quieter than any other — its class is every row's (issue #121)");
pin(row(html, "Alpha-GGUF").includes('data-model-rate="dislike" data-model-rate-for="Alpha-GGUF"') && /is-on" aria-pressed="true" data-model-rate="dislike"/.test(row(html, "Alpha-GGUF")), "a row has the model's mark pressed");
pin(!/is-on/.test(row(html, "Cosmos")) && row(html, "Cosmos").includes('aria-pressed="false" data-machine-model-choose="Cosmos"'), "a model with no mark has nothing pressed, and its row is not the picked one");
pin(row(html, "loose.gguf").includes("2.0 GiB") && !row(html, "loose.gguf").includes("data-model-rate") && row(html, "loose.gguf").includes('<span class="machine-model-rate"></span>'), "a file straight in the library: its size, no mark buttons, their place kept for the columns");
// The engine IDs a model is marked for (issue #720): the column's chips, seen working first; an admin's × on each and «+» with its picker.
const fitChips = (text) => [...text.matchAll(/data-t="model-fit" data-t-id="([^"]*)" data-t-state="([a-z]+)"/g)].map((m) => `${m[1]} ${m[2]}`);
const fitButtons = (text) => [(text.match(/data-t="model-fit-off"/g) || []).length, (text.match(/data-t="model-fit-add"/g) || []).length];
eq([fitChips(row(html, "Alpha-GGUF")), fitChips(row(html, "Zeta-GGUF")), fitChips(row(html, "stt-GGUF"))],
   [["Alpha-GGUF:E2 manual"], ["Zeta-GGUF:E1 auto", "Zeta-GGUF:E2 manual"], ["stt-GGUF:E1 manual"]],
   "a row shows the engine IDs its model is marked for, several at once, seen working before said; negative: the mark on E6, an ID of no engine, is not shown");
eq([fitButtons(row(html, "Zeta-GGUF")), row(html, "Cosmos").includes('<span class="machine-model-fits"></span>')], [[0, 0], true],
   "a viewer's list: the chips and nothing to press, and a model with no marks an empty place");
{
  const admin = choice(); admin.admin = () => true;
  const own = list({ choice: admin }).html();
  eq([fitChips(row(own, "Zeta-GGUF")), fitButtons(row(own, "Zeta-GGUF")), fitButtons(row(own, "Cosmos")),
      row(own, "Zeta-GGUF").includes(`aria-label="${en.fitAdd}">⟦add⟧</button>`), row(own, "Cosmos").includes(`>⟦add⟧ ${en.fitAdd}</button>`),
      row(own, "Zeta-GGUF").includes(" E2 ⟦favorite⟧</span>") && !row(own, "Zeta-GGUF").includes("· E2 ⟦favorite⟧")],
     [["Zeta-GGUF:E1 auto", "Zeta-GGUF:E2 manual"], [0, 1], [0, 1], true, true, true],
     "an admin's list, as the mockup's #final-machine-models draws it: the chips as a folded row draws them — the ID and its sign, no engine's name, "
     + "no × (a mark is taken off in the picker, by its star) — and «+»: the sign alone beside chips, its words where the row has none");
  admin.fits.picker.toggle("Cosmos");
  const picking = list({ choice: admin }).html();
  eq([...row(picking, "Cosmos").matchAll(/data-t="model-fit-pick" data-t-id="Cosmos:([^"]+)"/g)].map((m) => m[1]), ["E1", "E2"],
     "«+» opens the picker of its row: the engine IDs a build can run by, in the table's order; negative: E6, an ID of no engine, is not offered");
  admin.fits.picker.close();
}
{
  // An engine the registry has no row of (issue #760): the engines' catalogue, which the page's launch builder reads, knows its name, its icon and its note. The catalogue not read, or read as nothing: the
  // list stands as it did, the engine by its id.
  const hovers = (text) => [...text.matchAll(/data-t="model-fit" [^>]*? title="([^"]*)"/g)].map((m) => m[1].split("\n"));
  const held = MACHINE_BUILD.engineCatalog, noted = ENGINE_ROWS.map((one) => (one.id === "vllm" ? { ...one, note: "Takes the card whole." } : one));
  AliasCatalogReader.PAGE.data = { engineIds: [...ENGINE_IDS, { number: "E7", engine: "lineengine", name: "" }] };
  ModelFitsReading.PAGE.fits = { "Alpha-GGUF": { E2: { source: "manual", at: null }, E7: { source: "manual", at: null } } };
  const drawn = (engineCatalog, over = {}) => { MACHINE_BUILD.engineCatalog = engineCatalog; return row(list({ engineRows: noted, ...over }).html(), "Alpha-GGUF"); };
  const known = [{ id: "vllm", name: null, icon: "⚡", labelKey: "runnerVllm", registered: true }, { id: "lineengine", name: "Threadworks", icon: "🧵", registered: false, note: "Set up by hand." }];
  const VLLM = [`${en.runnerVllm} · E2 — ${en.fitManual}`, "Takes the card whole."], text = drawn(known);
  eq([hovers(text), text.includes(">🧵 E7 "), [undefined, null, []].map((none) => hovers(drawn(none)))],
     [[VLLM, [`Threadworks · E7 — ${en.fitManual}`, "Set up by hand."]], true, Array(3).fill([VLLM, [`lineengine · E7 — ${en.fitManual}`]])],
     "#760: under the mouse the engine the catalogue alone knows says its name and its note, and the chip wears its icon; an engine of the registry says its note as before; negative: with no catalogue the list is what it was");
  const admin = choice(); admin.admin = () => true; admin.fits.picker.toggle("Alpha-GGUF"); admin.fits.picker.query = "thread";
  const picks = (text) => [...text.matchAll(/data-t="model-fit-pick" data-t-id="Alpha-GGUF:([^"]+)" aria-pressed="[a-z]+" title="[^"]*">/g)].map((m) => m[1]);
  eq([picks(drawn(known, { choice: admin })), picks(drawn(null, { choice: admin }))], [["E7"], []], "the picker finds it by that name; negative: with no catalogue no engine is called so");
  MACHINE_BUILD.engineCatalog = held;
  AliasCatalogReader.PAGE.data = { engineIds: ENGINE_IDS };
  ModelFitsReading.PAGE.fits = FITS;
}
pin(!row(html, "loose.gguf").includes("data-t=\"model-fit") && row(html, "loose.gguf").includes('<span class="machine-model-fits"></span>'),
    "negative: a file straight in the library has no folder to keep a mark by: no chips, its place kept");
AliasCatalogReader.PAGE.data = null;
pin(!list().html().includes('data-t="model-fit'), "negative: the table of engine IDs not read — no chip drawn, no picker offered that could not be filled");
{
  const { Page } = await import("./_js_dom.mjs");
  const models = list(), page = new Page(models.listHtml());
  const line = page.hit('[data-machine-model="Zeta-GGUF"]');
  const chips = () => line.querySelectorAll('[data-t="model-fit"]').length;
  eq(chips(), 0, "No chips until engine IDs arrive.");
  AliasCatalogReader.PAGE.data = { engineIds: ENGINE_IDS };
  models.patchBuild(page.body, () => {});
  eq(chips(), 2, "An alias reply fills the row without replacing the assembly.");
}

// Issue #92, the owner's variant В: a table — a head over each column, the rows on the same grid, sorted by a column.
{
  const VOID = new Set(["wbr", "br", "input", "img", "hr", "meta", "link"]);
  // A row's whole element, and its children: one element a column whatever the row holds, or the row stands off its heads' grid.
  const rowOuter = (text, name) => {
    const at = text.lastIndexOf("<div", text.indexOf(`data-machine-model="${name}"`));
    let depth = 0;
    for (const m of text.slice(at).matchAll(/<(\/?)([a-z0-9]+)\b[^>]*>/g)) {
      if (m[1]) { depth -= 1; if (depth === 0) return text.slice(at, at + m.index + m[0].length); continue; }
      if (!VOID.has(m[2])) depth += 1;
    }
    return "";
  };
  const kids = (outer) => {
    let depth = 0;
    const out = [];
    for (const m of outer.matchAll(/<(\/?)([a-z0-9]+)\b([^>]*)>/g)) {
      if (m[1]) { depth -= 1; continue; }
      if (depth === 1) out.push((m[3].match(/class="([^"]*)"/) || [])[1] || m[2]);
      if (!VOID.has(m[2])) depth += 1;
    }
    return out;
  };
  const names = ["Gone-GGUF", "Zeta-GGUF", "Alpha-GGUF", "Cosmos", "loose.gguf", "stt-GGUF"];
  const drawn = list().html();
  eq(MachineModels.COLUMNS.map((c) => c.id), ["name", "job", "engines", "context", "size", "rating"],
     "issue #92: the columns in the owner's order — Model | Work | Engines | Context | Size | Rating — the work kept by the name; the ⟦models⟧ column is gone (issue #260)");
  eq(names.map((name) => kids(rowOuter(drawn, name)).length), names.map(() => MachineModels.COLUMNS.length),
     "issue #92: every row draws one element a column — with a cell or none, marks or none, a file with no folder — so it stands on its heads' grid");
  eq(kids(rowOuter(drawn, "Zeta-GGUF")), ["machine-model-choose", "machine-model-job", "machine-model-fits", "machine-model-context", "machine-model-sizes", "machine-model-rate model-mark-box"],
     "issue #92: a row's cells in the order of the columns: the name's press, the work, the engines, the context, the size, the marks "
     + "(issue #180: the marks' box carries the shared class of a mark's drawing beside the page's own; the ⟦models⟧ column is gone, issue #260)");
  eq(kids(rowOuter(drawn, "loose.gguf")), ["machine-model-choose", "machine-model-job", "machine-model-fits", "machine-model-context is-dim", "machine-model-sizes", "machine-model-rate"],
     "issue #92: a file with no folder keeps the empty places of the engines and the marks, not a column less");
  AliasCatalogReader.PAGE.data = null;
  eq(kids(rowOuter(list().html(), "Zeta-GGUF")).length, MachineModels.COLUMNS.length,
     "negative: the table of engine IDs not read — no chips, and their place kept all the same");
  AliasCatalogReader.PAGE.data = { engineIds: ENGINE_IDS };
  pin(!drawn.includes("machine-model-engine-row") && !drawn.includes("machine-model-row\""),
      "negative (issue #92): no strip of engines under the row and no inner row: the third floor of a row is gone");
  // The heads, over the rows: in the list's top, after the pills of work; a press each, every column with a head (the 📦's empty head went with its column, issue #260).
  const heads = drawn.slice(drawn.indexOf('<div class="machine-models-heads"'), drawn.indexOf('<div class="machine-models-list">'));
  pin(drawn.indexOf("machine-models-jobs") < drawn.indexOf("machine-models-heads") && drawn.indexOf("machine-models-heads") < drawn.indexOf("machine-models-list")
      && drawn.indexOf("machine-models-heads") < drawn.indexOf('</div><div class="machine-models-list">'),
      "issue #92: the heads stand in the list's top, under the pills of work and over the rows, so they stay with the top where it stays (a low window)");
  eq([...heads.matchAll(/data-machine-models-sort="([a-z]+)"[^>]*>(?:<span class="machine-models-sort-words">([^<]*)<\/span>)/g)].map((m) => [m[1], m[2]]),
     [["name", "Model"], ["job", "Work"], ["engines", "Engines"], ["context", "Context"], ["size", "Size"], ["rating", "Rating"]],
     "issue #92: a head a column with its words, in the columns' order; the work's head is the word the pills of work are labelled with");
  pin(!heads.includes("machine-models-head-none") && kids(heads).length === MachineModels.COLUMNS.length
      && heads.includes('<div class="machine-models-heads" role="group" aria-label="Order of the list">'),
      "issue #92: a head a column, none empty — the heads stand on the rows' grid; the ⟦models⟧'s empty head is gone with its column (issue #260); the group says what it does");
  pin(heads.includes('<button type="button" class="machine-models-sort" aria-pressed="false" data-machine-models-sort="size" data-t="machine-models-sort" data-t-id="size" title="Sort by Size">')
      && !heads.includes('aria-pressed="true"') && !heads.includes("data-t-state=") && !heads.includes("machine-models-sort-way"),
      "issue #92: in the usual order no head is pressed, none has an arrow, and each one's hover says what a press does");
  const bareList = new MachineModels({ map: { ...MAP, node: { id: "h", servers: [] }, cells: new Map() }, choice: choice() }).listHtml();
  pin(!bareList.includes("machine-models-heads"), "negative: an empty library has no heads over no rows");

  // The order: a head pressed sorts by its column the way it is read first, again turned round, a third time the usual order.
  const s = new MachineModelsSort();
  eq([s.press("size"), s.by, s.down, s.ascending()], [true, "size", false, true], "issue #92: a head pressed: its column, the way it is read first — the smallest size first");
  eq([s.press("size"), s.by, s.down, s.ascending()], [true, "size", true, false], "the same head again turns the order round");
  eq([s.press("size"), s.by, s.down, s.ascending()], [true, "", false, false], "a third press gives the usual order back");
  eq([s.press("nonsense"), s.press(""), s.press("constructor"), s.by], [false, false, false, ""], "negative: a head that names no column sorts nothing");
  s.press("name"); s.press("name"); s.press("context");
  eq([s.by, s.down, s.ascending()], ["context", false, false], "another head starts its own column its first way — the longest context first, the arrow down");
  const ls = list().lines();
  const by = (column, down = false) => { const o = new MachineModelsSort(); o.press(column); if (down) o.press(column); return o.order(ls, { fits: FITS, ids: ENGINE_IDS }).map((l) => l.name); };
  const thrice = new MachineModelsSort(); thrice.press("size"); thrice.press("size"); thrice.press("size");
  eq([new MachineModelsSort().order(ls).map((l) => l.name), thrice.order(ls).map((l) => l.name)],
     [["Alpha-GGUF", "Cosmos", "Gone-GGUF", "loose.gguf", "stt-GGUF", "Zeta-GGUF"], ["Alpha-GGUF", "Cosmos", "Gone-GGUF", "loose.gguf", "stt-GGUF", "Zeta-GGUF"]],
     "issue #121: the usual order is by name — before any head is pressed, and again after a head's third press; negative: no model with an assembly here first");
  pin(ls.map((l) => l.name).join() !== by("name").join(),
      "the rows come in an order that is not by name (the order they were found in): the usual order above is the sort's work, not theirs");
  // Names that differ by case alone, where two rules of names part ways: the usual order and the name's column read them one way.
  const twins = [{ name: "beta" }, { name: "alpha" }, { name: "Alpha" }];
  const named = new MachineModelsSort(); named.press("name");
  eq([new MachineModelsSort().order(twins).map((l) => l.name), named.order(twins).map((l) => l.name)], [["Alpha", "alpha", "beta"], ["Alpha", "alpha", "beta"]],
     "issue #121: the usual order and the name's column read names by one rule (MachineModelsSort.byName) — two names that differ by case alone stand "
     + "one way in both, never a second rule's way in one of them");
  eq(by("name"), ["Alpha-GGUF", "Cosmos", "Gone-GGUF", "loose.gguf", "stt-GGUF", "Zeta-GGUF"], "by the name: from A, whether a model has a cell or not — the usual order's own rule of names");
  eq(by("name", true), ["Zeta-GGUF", "stt-GGUF", "loose.gguf", "Gone-GGUF", "Cosmos", "Alpha-GGUF"], "and turned round");
  eq(by("context"), ["Zeta-GGUF", "Cosmos", "Alpha-GGUF", "Gone-GGUF", "loose.gguf", "stt-GGUF"],
     "by the context: the longest first (Zeta's 262k, its largest build); a context nobody stated and a work with none after them, by name");
  eq(by("context", true), ["Cosmos", "Zeta-GGUF", "Alpha-GGUF", "Gone-GGUF", "loose.gguf", "stt-GGUF"],
     "turned round, the shortest first — and what says no context stays at the end: an absence is neither the least nor the most");
  eq(by("size"), ["stt-GGUF", "loose.gguf", "Cosmos", "Zeta-GGUF", "Alpha-GGUF", "Gone-GGUF"], "by the size: the smallest build first; a model with no file here at the end");
  eq(by("size", true), ["Alpha-GGUF", "Zeta-GGUF", "Cosmos", "loose.gguf", "stt-GGUF", "Gone-GGUF"], "turned round, the largest first — the one with no file still at the end");
  eq(by("rating"), ["stt-GGUF", "Cosmos", "Gone-GGUF", "Zeta-GGUF", "Alpha-GGUF", "loose.gguf"],
     "by the rating: the liked first, no mark (no opinion) between, the disliked after; a file with no folder to keep a mark by at the end");
  eq(by("rating", true), ["Alpha-GGUF", "Cosmos", "Gone-GGUF", "Zeta-GGUF", "stt-GGUF", "loose.gguf"], "turned round; the file with no folder still at the end");
  eq(by("engines"), ["stt-GGUF", "Zeta-GGUF", "Alpha-GGUF", "Cosmos", "Gone-GGUF", "loose.gguf"],
     "by the engine IDs (issue #720): in the table's order — E1 alone, E1 and E2, E2 alone (Alpha's mark on E6, an ID of no engine, counts for nothing); "
     + "no mark after them, by name");
  eq(by("engines", true), ["Alpha-GGUF", "Zeta-GGUF", "stt-GGUF", "Cosmos", "Gone-GGUF", "loose.gguf"], "turned round; the unmarked still after the marked");
  eq(by("job"), ["Alpha-GGUF", "Cosmos", "Gone-GGUF", "loose.gguf", "Zeta-GGUF", "stt-GGUF"], "by the work: in the vocabulary's order, the models of one work by name");
  // The key of a range: the smallest build and the longest context — two lines whose ranges cross say which end is read.
  const { ModelFacts } = await import("../static/js/model-facts.js");
  const ranged = (name, sizes, lo, hi) => ({ name, sizes, window: { ...ModelFacts.blank(), lo, hi, models: 1 }, shownJobs: ["llm"], rated: true, mark: 0 });
  const crossed = [ranged("Wide", [1.5, 50], 4096, 262144), ranged("Mid", [10], 131072, 131072)];
  const sortedBy = (column) => { const o = new MachineModelsSort(); o.press(column); return o.order(crossed).map((l) => l.name); };
  eq([sortedBy("size"), sortedBy("context")], [["Wide", "Mid"], ["Wide", "Mid"]],
     "a range sorts by its smallest build (1.5 GiB before 10) and by its longest context (262k before 131k), never by the other end");
  const unknownSize = [ranged("Unweighed", [null], 0, 0), ranged("Weighed", [3], 0, 0)];
  const unknownSorted = (() => { const o = new MachineModelsSort(); o.press("size"); return o.order(unknownSize).map((l) => l.name); })();
  eq(unknownSorted, ["Weighed", "Unweighed"], "a size nobody measured («?») sorts after every size measured, not as a 0 before them");

  // A drawing in the order chosen: the rows move, the head sorted by says so.
  const sorted = choice(); sorted.sort.press("size");
  const sortedHtml = list({ choice: sorted }).html();
  eq([...sortedHtml.matchAll(/data-machine-model="([^"]+)"/g)].map((m) => m[1]), ["stt-GGUF", "loose.gguf", "Cosmos", "Zeta-GGUF", "Alpha-GGUF", "Gone-GGUF"],
     "issue #92: the rows drawn in the order chosen");
  pin(sortedHtml.includes('<button type="button" class="machine-models-sort" aria-pressed="true" data-machine-models-sort="size" data-t="machine-models-sort" data-t-id="size" data-t-state="up" title="Sorted by Size — press to turn the order round"><span class="machine-models-sort-words">Size</span><span class="machine-models-sort-way" aria-hidden="true">⟦ascending⟧</span></button>')
      && (sortedHtml.match(/aria-pressed="true" data-machine-models-sort/g) || []).length === 1,
      "the head sorted by is pressed, its arrow says the way, its hover what the next press does; no other head is pressed");
  sorted.sort.press("size");
  const turned = list({ choice: sorted }).html();
  pin(turned.includes('data-t-id="size" data-t-state="down" title="Sorted by Size, turned round — press for the usual order: by name"><span class="machine-models-sort-words">Size</span><span class="machine-models-sort-way" aria-hidden="true">⟦descending⟧</span>'),
      "turned round: the arrow the other way, and the hover names the usual order the next press gives back — by name (issue #121)");
  const kept = choice(); kept.pick("Alpha-GGUF"); kept.only = "like"; kept.sort.press("name");
  const keptHtml = list({ choice: kept }).html();
  pin(kept.picked === "Alpha-GGUF" && /<div class="machine-model[^"]*" data-machine-model="Cosmos"[^>]* hidden>/.test(keptHtml) && !/data-machine-model="Alpha-GGUF"[^>]* hidden>/.test(keptHtml),
      "negative: an order moves no pick and lifts no filter — the rows a filter hides stay hidden, the picked one stands");

  // A press inside a row: a part that is no control of its own picks the row's model; the engines and the marks are their own.
  const inRow = (inside) => ({ closest: (sel) => (sel === "[data-machine-model-choose]" ? null : sel === "[data-machine-model]" ? { dataset: { machineModel: "Cosmos" } }
    : sel === MachineModelsChoice.ROW_CONTROLS ? (inside ? { dataset: {} } : null) : null) });
  eq([MachineModelsChoice.pressed(inRow(false)), MachineModelsChoice.pressed(inRow(true)), MachineModelsChoice.pressed({ closest: () => null })], ["Cosmos", null, null],
     "issue #92: a press on the work, the context or the size picks the row's model, as the whole row did before it had columns; negative: one on an engine or a mark "
     + "is that control's, and one outside every row is not the list's");
  pin(MachineModelsChoice.ROW_CONTROLS.split(", ").includes(".machine-model-fits") && MachineModelsChoice.ROW_CONTROLS.split(", ").includes(".machine-model-rate")
      && MachineModelsChoice.ROW_CONTROLS.split(", ").includes("button"),
      "the controls a row's press leaves alone: every button and link, and the whole cells of the engine IDs and of the marks — a slip between two chips picks nothing");
}

// A model with stopped assemblies wears a row like any other (issue #121, the owner: «Не надо выделять тех, у кого ящики»): until then a class
// of its own wore a stripe and a tint, and a model with no cell a quieter name. The 📦 column that marked it is gone (issue #260): no count
// attribute on the row and no box in it.
pin(rowTag(html, "Zeta-GGUF").startsWith('<div class="machine-model" data-machine-model="Zeta-GGUF" data-machine-model-cells="2" data-machine-model-mark='),
    "issue #121: the row with a parked launch is every row's: no count attribute of stopped assemblies (issue #260), nothing highlights it");
pin(!row(html, "Zeta-GGUF").includes("machine-model-end") && !row(html, "Zeta-GGUF").includes("⟦models⟧"),
    "negative (issue #260): no box column in the row — no machine-model-end and no ⟦models⟧");
pin(rowTag(html, "Gone-GGUF").startsWith('<div class="machine-model" data-machine-model="Gone-GGUF" data-machine-model-cells="1" data-machine-model-mark=')
    && !row(html, "Gone-GGUF").includes("⟦models⟧"),
    "negative: a failed cell's row carries no count attribute and no ⟦models⟧ (issue #260)");
eq([...html.matchAll(/<div class="([^"]*)" data-machine-model="/g)].map((m) => m[1]), drawnOrder(html).map(() => "machine-model"),
   "issue #121: every row's class is the same — with an assembly here or none, marked or not");
pin(!html.includes("has-stopped-configs") && !html.includes("is-idle"),
    "negative (issue #121): no class of a parked launch (has-stopped-configs) and none of no assembly here (is-idle) is drawn anywhere in the list");

// Its repositories, under its name: its files' own (issue #165 — this line was the first cell's repository, and a folder of two authors then
// named a build the page does not show).
pin(zeta.includes('<span class="machine-model-title"><b class="machine-model-name">Zeta-GGUF</b><small class="machine-model-repo" data-t="machine-model-repo" data-t-id="Zeta-GGUF" title="unsloth/Zeta-GGUF">unsloth/<wbr>Zeta-GGUF</small></span>'),
    "a row says its files' repository under its name, escaped part by part, with a break after the author's / and the whole id in its hover");
pin(!zeta.includes("other/Zeta-GGUF"), "negative: a cell's repository that no file of the folder is stays out of the row");
pin(row(html, "Cosmos").includes('title="nvidia/Cosmos">nvidia/<wbr>Cosmos</small>'),
    "a checkpoint folder names its repository by its own path: no cell is needed to read it, and nothing is guessed");
pin(!row(html, "Gone-GGUF").includes("machine-model-repo") && !row(html, "loose.gguf").includes("machine-model-repo"),
    "negative: a model only a cell names whose path names no repository, and a file straight in the library, have one line: no author is invented");

// Issue #165, the case the owner was shown: one folder, files of two authors, a build of one of them running. Neither author is the model's own.
const TWO_ROWS = [
  { kind: "model", path: "Trio-GGUF/unsloth/Q4_K_XL/trio-q4.gguf", sizeGb: 42.2, ggufMeta: {} },
  { kind: "model", path: "Trio-GGUF/Qwen/Q4_K_M/trio-q5.gguf", sizeGb: 46.2, ggufMeta: {} },
];
const SHELF = { ...MAP, node: { id: "hotel", servers: [] }, cells: new Map() };
const twoList = (over = {}) => list({ rows: TWO_ROWS, artifacts: [], engines: {}, engineRows: {}, map: SHELF, ...over });
{
  const line = twoList().lines().find((l) => l.name === "Trio-GGUF");
  eq(line.sources, ["unsloth/Trio-GGUF", "Qwen/Trio-GGUF"], "a folder of two authors answers by both, in the order the library gives them");
  eq(MachineModels.repoHtml(line), `<small class="machine-model-repo" data-t="machine-model-repo" data-t-id="Trio-GGUF" title="unsloth/Trio-GGUF, Qwen/Trio-GGUF">2 sources: unsloth, Qwen</small>`,
     "its row says how many sources it has and who they are, the whole ids in its hover, and names none of them as the model's own");
  pin(LaunchWorkspace.jumps(line).includes('href="/hf?q=Trio-GGUF"') && !LaunchWorkspace.jumps(line).includes("/hf?q=unsloth"),
      "issue #165: its ⟦hf⟧ opens the search that lists every author's build, not one author's page chosen for the model");
  eq(MachineModels.sizeWords(line.sizes), "42.2–46.2 GiB", "and its size is still said for all of them, as it was");
  pin(!MachineModels.repoHtml({ name: "X", sources: [] }) && !LaunchWorkspace.jumps({ name: "X", sources: [] }).includes("/hf?q="),
      "negative: a model that names no repository has no line and no /hf link");
}

// The picking: a row of the list picks the model the launch builder builds and the list beside the rack names the cells of.
const pk = choice();
eq([pk.pick("Zeta-GGUF"), pk.pick("Zeta-GGUF"), pk.pick("Alpha-GGUF"), pk.pick(""), pk.picked], [true, false, true, false, "Alpha-GGUF"],
   "a pick says whether it changed: the same name again changes nothing; an empty name is not a model with no name, it is the state of nothing picked");
// Issue #152: nothing picked is a state of its own — an assembly shown whose model has no row here frames no row for another model.
eq([pk.drop(), pk.picked, pk.drop(), choice().drop()], [true, "", false, false],
   "issue #152: `drop` — nothing picked, and says whether it changed; negative: dropping nothing changes nothing");
// Issue #151: a row pressed is a switch — its model picked; the row picked pressed again lets the pick go; an empty name is no row.
{
  const sw = choice();
  eq([sw.press("Zeta"), sw.picked, sw.press("Zeta"), sw.picked, sw.press("Alpha"), sw.press("Zeta"), sw.picked, sw.press(""), sw.picked],
     [true, "Zeta", true, "", true, true, "Zeta", false, "Zeta"],
     "issue #151: a press picks; the row picked pressed again lets the pick go — nothing picked; another row moves the pick; negative: an empty name changes nothing");
}
pin(typeof pk.chose === "undefined" && typeof MachineModelsChoice.keepsCell === "undefined" && typeof pk.keepsRest === "undefined",
    "negative: the list keeps no rule of its own that follows a chosen cell (an assembly shown picks its model through the builder, issue #152), and none hides a cell's row by the list's filters");
pin(!html.includes("machine-chosen") && !html.includes("machine-model-launch") && !html.includes("machine-models-rest"), "negative: the page draws no block of the model picked");
const picked = choice(); picked.pick("Zeta-GGUF");
const pickedHtml = list({ choice: picked }).html();
const zetaLine = list({ choice: picked }).lines().find((l) => l.name === "Zeta-GGUF");
const partHelpers = [MachineModels.titleHtml, MachineModels.jobHtml, MachineModels.contextHtml, MachineModels.sizesHtml];
pin(partHelpers.every((part) => row(pickedHtml, "Zeta-GGUF").includes(part(zetaLine))) && row(pickedHtml, "Zeta-GGUF").indexOf("<ACTS") < 0,
    "the row of the list says the model's parts, each in its own column (issue #92); a row of the list is a press and no place to act");
// Issue #747: the Model node says each fact under a caption of its own, in the words the row says it with — for every model of the list.
{
  const bare = (part) => part.replace(/<[^>]*>/g, "").replace(/⟦[^⟧]*⟧ ?/g, "").trim();
  const said = list({ choice: picked }).lines().map((line) => [line, MachineModels.factsOf(line).filter((fact) => fact?.text)]);
  pin(said.length > 5 && said.every(([line, facts]) => [["job", MachineModels.jobHtml], ["context", MachineModels.contextHtml], ["size", MachineModels.sizesHtml]]
        .every(([id, part]) => escapeHtml(facts.find((fact) => fact.id === id)?.text ?? "") === bare(part(line)))),
      "issue #747: a model's work, context and size in the block are the words of its row of the list");
  eq(MachineModels.factsOf(zetaLine).map((fact) => [fact.id, fact.word, fact.state]), [["author", "Author", "known"], ["job", "Type", "known"], ["context", "Context", "known"], ["size", "Size", "known"]],
     "issue #747: its author, type, context and size, in this order, each captioned");
  const nobody = { ...zetaLine, sources: [], shownJobs: [], sizes: [] };
  eq(MachineModels.factsOf(nobody).map((fact) => fact && [fact.id, fact.text, fact.state]), [null, ["job", en.machineModelsJobUnknown, "unknown"], ["context", "65.5k – 262k", "known"], ["size", en.machineModelsNotHere, "unknown"]],
     "negative: a model of no author says none, and a work or a size nobody knows is said as such, in the list's words");
}
pin(typeof MachineModels.partsHtml === "undefined" && typeof MachineModels.factsHtml === "undefined", "negative: no header of a block stands over the list any more — the Model node says the facts (issue #104)");
pin(row(pickedHtml, "Zeta-GGUF").includes('<button type="button" class="machine-model-choose" aria-pressed="true" data-machine-model-choose="Zeta-GGUF" data-t="machine-model-choose" data-t-id="Zeta-GGUF" title="picked — press again to clear the pick">'),
    "the row picked says it is pressed, and its hover says what its press does: it clears the pick (issue #151)");
pin(row(pickedHtml, "Alpha-GGUF").includes('aria-pressed="false" data-machine-model-choose="Alpha-GGUF" data-t="machine-model-choose" data-t-id="Alpha-GGUF" title="pick a model">'),
    "negative: the rows not picked are not pressed, and their hover says a press picks");
// The model picked is the one row that stands out (issue #121): its press says so, and no other's; the look is machine.css's, read off that
// press (test_machine_models_rows_css.py), so the row itself carries nothing of the pick — one place says it.
{
  const pressed = (text) => [...text.matchAll(/class="machine-model-choose" aria-pressed="true" data-machine-model-choose="([^"]+)"/g)].map((m) => m[1]);
  const moved = choice(); moved.pick("Zeta-GGUF"); moved.pick("Alpha-GGUF");
  eq([pressed(html), pressed(pickedHtml), pressed(list({ choice: moved }).html())], [[], ["Zeta-GGUF"], ["Alpha-GGUF"]],
     "issue #121: nothing picked — no row stands out; a model picked — its row alone, and another pick moves it");
  pin(rowTag(pickedHtml, "Zeta-GGUF") === rowTag(html, "Zeta-GGUF") && rowTag(html, "Zeta-GGUF") !== "",
      "negative: a pick adds nothing to the row's own tag — no class, no data: the press is the one place that says it");
}
pin(!pickedHtml.includes("data-machine-model-new"), "negative: the list has no new-cell button — the wizard is gone (issue #11)");
{
  const built = list({ choice: picked, runners: { rows: [], takes: () => ({ ok: false }) } }).buildHtml();
  pin(!built.includes("data-machine-model-new"),
      "negative: the builder's rail draws no new-cell button — the wizard is gone (issue #11); the plan's Start makes the cell");
  pin(list({ choice: choice(), runners: { rows: [], takes: () => ({ ok: false }) } }).buildHtml().indexOf("data-machine-model-new") < 0,
      "negative: nothing picked — no rail, and no new assembly of no model");
}
pin(/data-machine-model="stt-GGUF"[^>]*data-machine-model-jobs="asr"/.test(html) && /data-machine-model="Zeta-GGUF"[^>]*data-machine-model-jobs="llm"/.test(html),
    "a row says its works, for the list to narrow without a drawing");
pin(!/data-machine-model-works/.test(html), "negative: it says nothing about a cell working: nothing reads that any more, since the buttons are not on the row");
const hiddenAway = choice(); hiddenAway.pick("Zeta-GGUF"); hiddenAway.only = "like";
pin(!/<div class="machine-model[^"]*" data-machine-model="Zeta-GGUF"[^>]* hidden>/.test(list({ choice: hiddenAway }).html()),
    "the picked row stands whatever the filter narrows the list to: it is the row the builder and the list beside the rack are drawn for");
pin(/<div class="machine-model[^"]*" data-machine-model="Alpha-GGUF"[^>]* hidden>/.test(list({ choice: hiddenAway }).html()),
    "negative: another model's row goes by the filter");
// Issue #152: an assembly's model picked while the operator's filters hide its row — a work, 👍, words typed: the filters stay as they were, and
// the row picked stands framed among the rows they leave (`keeps`), so the list never frames a row it hides.
{
  const narrowed = choice(); narrowed.only = "like"; narrowed.narrowJob("asr"); narrowed.query = "stt";
  const hiddenBefore = /data-machine-model="Zeta-GGUF"[^>]* hidden>/.test(list({ choice: narrowed }).html());
  narrowed.pick("Zeta-GGUF");
  const after = list({ choice: narrowed }).html();
  eq([hiddenBefore, /data-machine-model="Zeta-GGUF"[^>]* hidden>/.test(after), row(after, "Zeta-GGUF").includes('aria-pressed="true" data-machine-model-choose="Zeta-GGUF"'),
      [narrowed.only, narrowed.job, narrowed.query], /data-machine-model="Alpha-GGUF"[^>]* hidden>/.test(after)],
     [true, false, true, ["like", "asr", "stt"], true],
     "issue #152: a model picked while the filters hide its row — the row stands, framed; the operator's filter, work and words stay; negative: the rows they hide stay hidden");
}
// A drawing moves no pick: an assembly shown picks its model at the press that shows it (MachineBuild.inspect, issue #152), never while the page
// is drawn — a drawing that wrote the pick would make what the page shows depend on the order it is drawn in.
{
  const kept = choice(); kept.pick("Alpha-GGUF");
  list({ map: { ...MAP, chosen: "c1a2b3c4d" }, choice: kept }).html();
  eq(kept.picked, "Alpha-GGUF", "a drawing with a cell of another model chosen keeps the pick where it was");
}
// The longest context a model was trained for, on its row.
{
  const said = (chosenLines, name) => MachineModels.contextHtml(chosenLines.find((l) => l.name === name));
  const safe = (words) => String(words).replace(/'/g, "&#39;");
  const inRow = list().lines();
  eq(said(inRow, "Cosmos"), `<span class="machine-model-context" data-t="machine-model-context" data-t-id="Cosmos" data-t-state="known" title="${safe(en.mdlWindowTip)}">⟦trained⟧ 8.2k</span>`, "the window a folder's config states, under the ⟦trained⟧ of its cells");
  pin(said(inRow, "Zeta-GGUF").includes(">⟦trained⟧ 65.5k – 262k<"), "a range when its builds differ, and its cells' models are counted in: 131k lies inside");
  eq(said(inRow, "Alpha-GGUF"), `<span class="machine-model-context is-dim" data-t="machine-model-context" data-t-id="Alpha-GGUF" data-t-state="unknown" title="${safe(en.mdlWindowUnknownTip)}">${en.mdlWindowUnknown}</span>`, "a model that takes a window nobody stated says so");
  eq(said(inRow, "stt-GGUF"), `<span class="machine-model-context is-dim" data-t="machine-model-context" data-t-id="stt-GGUF" data-t-state="none" title="${safe(en.mdlWindowNoneTip)}">—</span>`, "work with no window in tokens: a dash");
  pin(said(inRow, "Gone-GGUF").includes('data-t-state="unknown"'), "a model only a cell names, whose cell knows no window: not known");
  pin(!inRow.some((l) => MachineModels.contextHtml(l).includes("⟦trained⟧ 0")), "negative: never a zero");
  const told = { ...MAP, cells: new Map([...CELLS, ["c5e1d7a90", cell({ model: "Gone-GGUF", runner: "vLLM", ctx: { set: 0, max: 4096 }, jobs: ["llm"] })]]) };
  pin(said(list({ map: told }).lines(), "Gone-GGUF").includes(">⟦trained⟧ 4.1k<"), "what its cell's model says is all there is of a model the library does not list");
  const wholeRow = row(list().html(), "Zeta-GGUF");
  pin(wholeRow.indexOf("machine-model-job") < wholeRow.indexOf("machine-model-context") && wholeRow.indexOf("machine-model-context") < wholeRow.indexOf("machine-model-sizes"), "its place on the row: between the work and the size");
  eq(MachineModels.contextHtml({ name: "Nothing", window: { lo: Infinity, hi: 0, unnamed: false, models: 0 } }),
     '<span class="machine-model-context is-dim" data-t="machine-model-context" data-t-id="Nothing" data-t-state="none"></span>', "a row with no model to speak of says nothing, and its column stays");
}
eq(drawnOrder(list({ choice: picked }).html()), drawnOrder(html), "a row never moves under a pick");
const otherPick = choice(); otherPick.pick("stt-GGUF"); otherPick.pick("Alpha-GGUF");
eq(drawnOrder(list({ choice: otherPick }).html()), drawnOrder(html), "nor does another pick: the order is the names', not the pick's");

// The model's note in the Model node, escaped, with explicit empty/reading/failed states; no sampling banner is invented.
const said = (texts, unread = false) => LaunchWorkspace.rows("Zeta-GGUF", { texts, params: {}, comments: {}, unread }).split('data-t-id="params"')[0];
pin(said({ "Zeta-GGUF": "Description <b>\nSecond paragraph" }).includes("Description &lt;b&gt;</p><p>Second paragraph"), "description paragraphs are escaped before horizontal layout");
for (const empty of [{}, { "Zeta-GGUF": "   " }, { constructor: "x" }]) pin(said(empty).includes('data-t-state="empty"'), "missing description is named, never invented");
pin(said(null).includes('data-t-state="reading"') && said(null, true).includes('data-t-state="unread"'), "reading and failed are different from an empty description");
pin(typeof LaunchWorkspace.description === "undefined" && typeof LaunchWorkspace.html === "undefined",
    "negative (issue #104, stage 2): no window under the block reads the note apart — the Model node's column is the one place");
const read = choice(); read.pick("Zeta-GGUF"); read.texts = { "Zeta-GGUF": "top_k 20" }; read.descriptions = { "Zeta-GGUF": "Description <b>" };
const readRow = list({ choice: read }).html();
pin(!row(readRow, "Zeta-GGUF").includes("machine-model-said") && !readRow.includes("machine-model-stated"), "the selected row stays compact: prose moved up, the automatic numbers banner removed");
pin(!row(readRow, "Alpha-GGUF").includes("machine-model-said"), "negative: a row that is not picked has nothing to say but its parts");
const { MachineBuild } = await import("../static/js/machine-build.js");
// The block of the model picked on a builder of its own (a snapshot never writes to the page's), drawn as the page draws it: the first
// drawing follows the model, the stage on its first step; the Model node pressed, its stage holds the three texts.
const blockOf = (over = {}, step = "model") => {
  const build = new MachineBuild();
  const one = list({ runners: { rows: [], takes: () => ({ ok: false }) }, build, ...over });
  one.buildHtml();
  build.step = step;
  return one.buildHtml();
};
const work = blockOf({ choice: read });
const texts = [...work.matchAll(/data-t="machine-build-text" data-t-id="([a-z]+)" data-t-state="([a-z]+)"/g)].map((m) => [m[1], m[2]]);
pin(work.includes('data-t="machine-build-stage" data-t-id="model"') && JSON.stringify(texts) === JSON.stringify([["note", "said"], ["params", "said"], ["comment", "reading"]])
    && work.includes('Description &lt;b&gt;'),
    "issue #747: the chosen model's three texts are the parts of one card in the Model node (issue #276's rows before it, issue #104's columns before those), each in its own state, the prose escaped");
pin(!work.includes('data-t="machine-build-workspace"'), "negative: the assembly being built has no room of its own under the block any more: its texts are the stage's");
pin(!work.includes("Stated once by its makers.") && !work.includes("Recommended by its makers."), "no automatic recommendation banner or sampling summary in the description");
// Jump links to /models and /hf (issue #18): the model pre-filled, absence gives no button to nowhere.
pin(LaunchWorkspace.jumps({ name: "Zeta-GGUF", sources: ["author/Zeta-GGUF"] }).includes('href="/models?q=Zeta-GGUF"')
    && LaunchWorkspace.jumps({ name: "Zeta-GGUF", sources: ["author/Zeta-GGUF"] }).includes('href="/hf?q=author%2FZeta-GGUF"'),
    "the selected model links to /models by its folder and /hf by its repository, the query encoded");
pin(LaunchWorkspace.jumps({ name: "Zeta-GGUF", sources: [] }).includes("/models?q=") && !LaunchWorkspace.jumps({ name: "Zeta-GGUF", sources: [] }).includes("/hf?q="),
    "negative: a model with no repository gives a /models link but no /hf link");
pin(LaunchWorkspace.jumps({ name: "", sources: [] }) === "" && LaunchWorkspace.jumps(null) === "",
    "negative: nothing named gives no links at all");
pin(LaunchWorkspace.jumps({ name: "a b", sources: ["x/y"] }).includes("/models?q=a%20b"), "the query is URL-encoded");
// Issue #86 (the owner's variant В of 2026-11-14): with no model picked the room under the strip keeps its height and holds the three steps of a
// launch, each with a hint under it; the third names the power switch by its own label, so a renamed switch renames the step.
{
  const room = new MachineBuild().html(null, "h", { runners: { rows: [], takes: () => ({ ok: false }) } });
  const steps = [...room.matchAll(/<li class="launch-workspace-how-step" data-t="machine-build-how-step" data-t-id="(\d)"><span class="launch-workspace-how-mark" aria-hidden="true">(\d)<\/span><strong>([^<]*)<\/strong><span>([^<]*)<\/span><\/li>/g)]
    .map((m) => [m[1], m[2], m[3], m[4]]);
  eq(steps, [["1", "1", "Pick a model", "in the Models tab"], ["2", "2", "Engine and quant", "what fits lights up"],
             ["3", "3", "Onto a lane, then “Power”", "drag the assembly onto a card"]],
     "issue #86: no model picked — three steps with their numbers, what to do and a hint, in the order they are taken");
  pin(room.includes('data-t="machine-build-stage" data-t-id="howto"') && room.includes('<ol class="launch-workspace-how" data-t="machine-build-how"')
      && !room.includes("launch-workspace-empty"),
      "issue #104: the stage of the block says nothing is picked and holds the steps; negative: the lone phrase that stood in its room is gone");
  const was = en.launchSafetyPower;
  en.launchSafetyPower = "Mains";
  try {
    pin(LaunchWorkspace.howHtml().includes("Onto a lane, then “Mains”"), "the third step reads the power switch's own label: one word for one switch");
  } finally { en.launchSafetyPower = was; }
  const picked = blockOf({ choice: read }, "engine");
  pin(picked.includes('data-t="machine-build-stage" data-t-id="engine"') && !picked.includes("machine-build-how"), "negative: a model picked — the build opens in the same stage, the steps go");
}
pin(LaunchWorkspace.jumps({ name: "Zeta-GGUF", sources: ["author/Zeta-GGUF"] }).includes('target="_blank" rel="noopener"'),
      "the jump links open in a new tab, the machine's page stays (issue #32)");
pin(LaunchWorkspace.jumps({ name: "Zeta-GGUF", sources: ["author/Zeta-GGUF"] }).includes('<span aria-hidden="true">⟦models⟧</span>')
    && LaunchWorkspace.jumps({ name: "Zeta-GGUF", sources: ["author/Zeta-GGUF"] }).includes('<span aria-hidden="true">⟦hf⟧</span>'),
      "the links wear their marks: ⟦models⟧ On /models, ⟦hf⟧ On Hugging Face (issue #32)");
{
  const jumped = blockOf({ choice: read });
  const facts = jumped.slice(jumped.indexOf('data-t="machine-build-model"'), jumped.indexOf('data-t="machine-build-texts"'));
  pin(/<nav aria-label="[^"]+"><a class="stage-link"/.test(facts) && facts.includes('data-t="machine-model-jump-models"') && facts.includes('href="/models?q=Zeta-GGUF"'),
      "the Model node draws the jump links");
  pin(!jumped.slice(jumped.indexOf('data-t="machine-build-texts"')).includes('class="stage-link"'),
      "the links stand in the facts' row of the Model node, not on a row of their own (issue #32)");
}
{
  // Issue #165, the owner's screenshot: the folder holds unsloth's and Qwen's builds, the running assembly is Qwen's, and the header of the
  // model named unsloth — the first cell's repository, a guess about a model that is not one author's. The header shows a build when it shows
  // one, and it names that build; while it shows none, the model says it has two sources.
  const pickTrio = choice(); pickTrio.pick("Trio-GGUF");
  const rail = new MachineBuild();
  const railList = list({ rows: TWO_ROWS, artifacts: [], engines: {}, engineRows: {}, map: SHELF, choice: pickTrio, build: rail, runners: { rows: [], takes: () => ({ ok: false }) } });
  const head = () => { const out = railList.buildHtml(); const at = out.indexOf('data-t="machine-build-model"'); return out.slice(at, out.indexOf('data-t="machine-build-texts"')); };
  railList.buildHtml();   // the first drawing follows the model; the stage of the block opens on its first step with the second
  rail.step = "model";   // the Model node shown: its header is where the two names were read apart
  const author = (names, whole) => head().includes(`title="${whole}"><dt><bdi>Author</bdi></dt><dd><bdi>${names}</bdi></dd>`);
  pin(author("unsloth, Qwen", "unsloth/Trio-GGUF, Qwen/Trio-GGUF") && head().includes('href="/hf?q=Trio-GGUF"'),
      "issue #165: with no build picked the header names the model's two authors, their repositories whole in the hover, and its ⟦hf⟧ opens the search that lists every author's build");
  rail.picked.quant = "Trio-GGUF/Qwen/Q4_K_M/trio-q5.gguf";
  pin(author("Qwen", "Qwen/Trio-GGUF") && head().includes('href="/hf?q=Qwen%2FTrio-GGUF"') && !head().includes("unsloth/Trio-GGUF"),
      "issue #165: the quant picked is a build, and the header names the author of that file — the folder's other author is not said, and the ⟦hf⟧ opens this repository");
  rail.picked.quant = "Trio-GGUF/unsloth/Q4_K_XL/trio-q4.gguf";
  pin(author("unsloth", "unsloth/Trio-GGUF") && !head().includes('href="/hf?q=Qwen'),
      "the other build names its own author: the header follows the build, not the order the files came in");
  rail.picked.quant = "Elsewhere/x/Q8/other.gguf";
  pin(author("unsloth, Qwen", "unsloth/Trio-GGUF, Qwen/Trio-GGUF"), "negative: a file no build of this model is shows no build — the model says its authors again");
  rail.picked.quant = "";
  eq(rail.shownRepo(railList.lines().find((l) => l.name === "Trio-GGUF")), "", "and the block that shows no build asks nothing of no repository");
  // A saved assembly is a build too, and the block that shows it says so (issue #165 — the header in the owner's screenshot was one).
  const inspBuild = new MachineBuild();
  inspBuild.inspected = "ctrio00001";
  const inspList = list({ rows: TWO_ROWS, artifacts: [], engines: {}, engineRows: {},
    map: { ...SHELF, node: { id: "hotel", servers: [{ cellId: "ctrio00001", phase: "stopped", slotConfig: {} }] },
           cells: new Map([["ctrio00001", cell({ model: "Trio-GGUF", repo: "Qwen/Trio-GGUF", quant: "Q4_K_M" })]]),
           everyCell: () => [{ cellId: "ctrio00001", phase: "stopped", slotConfig: {} }],
           whereOf: () => "", benchLineHtml: () => "", lastStopOf: () => null, ramRoom: () => ({ total: null, free: null }) },
    choice: choice(), build: inspBuild, runners: { rows: [], takes: () => ({ ok: false }) } });
  eq(inspList.inspection().line.sources, ["Qwen/Trio-GGUF"],
     "issue #165: a saved assembly shows one build — the file it runs — so its line answers by that file's repository, not by the folder's two authors");
  inspList.map.cells.get("ctrio00001").repo = "";
  eq(inspList.inspection().line.sources, ["unsloth/Trio-GGUF", "Qwen/Trio-GGUF"],
     "a cell whose path names no repository (vLLM's id, a whisper size) leaves the model's own files to answer, as they do on its row");
}
{
  const column = work.indexOf('data-t="machine-build-text" data-t-id="params"');
  const number = work.indexOf("top_k <b>20</b>");
  pin(number > column && column > 0 && work.indexOf("Description &lt;b&gt;") > 0 && work.indexOf("Description &lt;b&gt;") < column,
      "the recommendation text stands in its own column, never in the description's place");
}
{
  // The three texts the parts of one card (issue #747; issue #276's rows before it, issue #104's columns before those): each kind shows its own
  // text in its own part, and a kind with nothing says so in its own words rather than borrowing another's text.
  const data = { texts: { "Zeta-GGUF": "the note" }, params: { "Zeta-GGUF": "top_k 20" }, comments: { "Zeta-GGUF": "my comment" }, unread: false };
  const column = (html, id) => (html.match(new RegExp(`<section class="stage-part[^"]*" data-t="machine-build-text" data-t-id="${id}"[\\s\\S]*?</section>`)) || [""])[0];
  const all = LaunchWorkspace.rows("Zeta-GGUF", data);
  pin(column(all, "note").includes("the note") && column(all, "params").includes("top_k <b>20</b>") && column(all, "comment").includes("my comment"),
      "each part shows its own kind: the note, the recommended parameters, the owner's comment");
  pin(!column(all, "note").includes("top_k") && !column(all, "params").includes("my comment") && !column(all, "comment").includes("the note"),
      "negative: no part borrows another's text");
  pin(all.indexOf('data-t-id="note"') < all.indexOf('data-t-id="params"') && all.indexOf('data-t-id="params"') < all.indexOf('data-t-id="comment"')
      && column(all, "note").includes(">⟦note⟧</span><b>Description</b>") && column(all, "comment").includes(">⟦comment⟧</span><b>Comment</b>"),
      "in their order, each under the mark and the word the cell window's tabs say it by — one vocabulary");
  const partial = LaunchWorkspace.rows("Zeta-GGUF", { texts: { "Zeta-GGUF": "the note" }, params: {}, comments: {}, unread: false });
  pin(column(partial, "params").startsWith('<section class="stage-part is-line is-quiet" data-t="machine-build-text" data-t-id="params" data-t-state="empty">')
      && column(partial, "params").includes(`>${en.launchParamsNone}<`) && !column(partial, "note").includes("is-quiet"),
      "a kind with nothing is dim and says so in its own words; negative: a kind that says something is not dimmed");
  pin(column(LaunchWorkspace.rows("Zeta-GGUF", { texts: null, params: null, comments: null, unread: false }), "note").includes('data-t-state="reading"')
      && column(LaunchWorkspace.rows("Zeta-GGUF", { texts: null, unread: true }), "comment").includes('data-t-state="unread"')
      && ![false, true].some((unread) => LaunchWorkspace.rows("Zeta-GGUF", { texts: null, params: null, comments: null, unread }).includes("is-quiet")),
      "reading and failed are said in every part, different from an empty kind and never dimmed as one");
  pin(LaunchWorkspace.rows("Zeta-GGUF", null).includes('data-t-state="reading"'), "negative: notes nobody read are a reading, never empty texts");
}
{
  // A text of the model written where it is looked at (issue #186 asked for the comment, issue #276 for all three: «Все три текста пишутся
  // здесь, тем же полем, которое Comment уже открывает»). The absence is a word and the press that makes it a box; a text that has words
  // carries the press that opens them; the box — its field with its two presses — stands only where one of those presses came.
  const column = (html, id) => (html.match(new RegExp(`<section class="stage-part[^"]*" data-t="machine-build-text" data-t-id="${id}"[\\s\\S]*?</section>`)) || [""])[0];
  const kept = { texts: { "Zeta-GGUF": "the note" }, params: { "Zeta-GGUF": "top_k 20" }, comments: { "Zeta-GGUF": "мой комментарий" }, unread: false, limits: { comment: 1000 } };
  const openBox = (draft = "мой комментарий", saving = false, model = "Zeta-GGUF", field = "comment") => ({ editing: { model, field, draft, saving } });
  const said = (over = {}) => column(LaunchWorkspace.rows("Zeta-GGUF", { ...kept, ...over }), "comment");
  const empty = (over = {}) => said({ ...over, comments: {} });
  pin(empty().includes('data-t-state="empty"') && empty().includes(en.launchTextAdd) && empty().includes('data-t="machine-build-text-add"'),
      "issue #186: where a model has no comment its absence is said and beside it the press that adds one, in the one word every empty part adds with");
  pin(said().includes("мой комментарий") && said().includes('data-t="machine-build-text-edit"') && said().includes(`aria-label="Comment: ${en.edit}" title="Comment: ${en.edit}"`)
      && !said().includes(en.launchTextAdd),
      "a comment that has words shows them and the ⟦edit⟧ that opens them, under the page's own word for editing");
  pin(!said().includes("<textarea") && !said().includes("data-model-text-input") && !empty().includes("<textarea") && !empty().includes("data-model-text-input"),
      "negative: neither an empty place nor a written one is a field — a box stands only where a press opened one");
  const box = said(openBox());
  pin(box.includes('data-t="machine-build-text-box" data-t-id="comment" data-t-state="editing"') && box.includes("мой комментарий")
      && box.includes(en.mdlCommentPlaceholder) && box.includes('data-t="machine-build-text-save"') && box.includes(`>${en.save}<`)
      && box.includes('data-t="machine-build-text-cancel"') && box.includes(`>${en.cancel}<`),
      "the box: the words the controller keeps, a word of what to write there, and the two presses that save them or let them go");
  pin(!box.includes('data-t-state="empty"') && !box.includes(en.launchCommentNone) && !box.includes('data-t="machine-build-text-edit"'),
      "negative: while the box stands its part does not say the comment is missing, and offers no second press to open it");
  pin(box.includes('maxlength="1000"') && !said({ ...openBox(), limits: null }).includes("maxlength")
      && !said({ ...openBox(), limits: {} }).includes("maxlength"),
      "the field is as long as the controller said a comment may be; a page it did not tell puts no limit of its own");
  pin(said(openBox("<b> слова")).includes("&lt;b&gt; слова") && !said(openBox("<script>x</script>")).includes("<script>"),
      "what was typed is text, never markup: escaped on its way back into the box");
  pin(said(openBox("мой", true)).includes('data-t="machine-build-text-save" data-t-id="comment" disabled>')
      && !said(openBox("мой", false)).includes('data-t="machine-build-text-save" data-t-id="comment" disabled>'),
      "a save on its way is said as itself: the box stays with its words and its press is shut, so the same words are not sent twice");
  pin(!said(openBox("x", false, "Other")).includes("<textarea") && !said(openBox("x", false, "Zeta-GGUF", "note")).includes("<textarea")
      && empty(openBox("x", false, "Other")).includes('data-t="machine-build-text-add"'),
      "negative: a box belongs to one model and one of its texts — another model's part and another text's part hold no field, and an empty place keeps its word and its press");
  const unreadBox = column(LaunchWorkspace.rows("Zeta-GGUF", { texts: null, params: null, comments: null, unread: true, ...openBox() }), "comment");
  const readingBox = column(LaunchWorkspace.rows("Zeta-GGUF", { texts: null, params: null, comments: null, unread: false, ...openBox() }), "comment");
  pin(!unreadBox.includes("<textarea") && !unreadBox.includes("data-model-text") && !readingBox.includes("<textarea") && !readingBox.includes("data-model-text"),
      "negative: a text the page has not read offers nothing to write — a box over a comment it never read would save over it (the rule hf-comments.js states for /hf)");
  const other = LaunchWorkspace.rows("Zeta-GGUF", { ...kept, ...openBox() });
  pin(column(other, "note").includes('data-t="machine-build-text-edit"') && column(other, "params").includes('data-t="machine-build-text-edit"')
      && !column(other, "note").includes("<textarea") && !column(other, "params").includes("<textarea"),
      "issue #276: the description and the parameters are written here too — each keeps its own ⟦edit⟧ while the comment's box stands, and no second box opens");
  // The other two parts' own boxes (issue #276): the same field the comment opens, each with its own hint and the controller's own limit.
  const noteBox = column(LaunchWorkspace.rows("Zeta-GGUF", { ...kept, limits: { note: 1000, params: 4000 }, ...openBox("the note", false, "Zeta-GGUF", "note") }), "note");
  pin(noteBox.includes('data-t="machine-build-text-box" data-t-id="note" data-t-state="editing"') && noteBox.includes(en.mdlNotePlaceholder)
      && noteBox.includes('maxlength="1000"') && noteBox.includes("the note"),
      "the description's box: the words kept, the hint /models writes it with, and the controller's limit of a description");
  const paramsBox = column(LaunchWorkspace.rows("Zeta-GGUF", { ...kept, limits: { note: 1000, params: 4000 }, ...openBox("top_k 20", false, "Zeta-GGUF", "params") }), "params");
  pin(paramsBox.includes('data-t="machine-build-text-box" data-t-id="params" data-t-state="editing"') && paramsBox.includes(escapeHtml(en.mdlParamsPlaceholder))
      && paramsBox.includes('maxlength="4000"'),
      "the parameters' box: its own hint and the controller's limit of parameters, not the comment's");
  const emptyNote = column(LaunchWorkspace.rows("Zeta-GGUF", { ...kept, texts: {} }), "note");
  const emptyParams = column(LaunchWorkspace.rows("Zeta-GGUF", { ...kept, params: {} }), "params");
  pin(emptyNote.includes(`>${en.launchDescriptionNone}<`) && emptyNote.includes(en.launchTextAdd) && emptyNote.includes('data-t="machine-build-text-add" data-t-id="note"')
      && emptyParams.includes(`>${en.launchParamsNone}<`) && emptyParams.includes(en.launchTextAdd) && emptyParams.includes('data-t="machine-build-text-add" data-t-id="params"')
      && [emptyNote, emptyParams].every((part) => part.includes(" is-line ") && !part.includes("stage-part-body")),
      "issue #276: an empty description and empty parameters are each one line — their absence in words and the press that adds, never a card saying nothing");
  pin(emptyNote.includes('aria-label="Description: Add"') && emptyParams.includes('aria-label="Parameters: Add"'), "issue #747: a screen reader hears which text each press adds");
  // The block as the page draws it, not only the helper: what the list hands the Model node is what a box needs.
  const drawn = choice();
  drawn.pick("Zeta-GGUF");
  drawn.descriptions = { "Zeta-GGUF": "the note" };
  drawn.texts = { "Zeta-GGUF": "top_k 20" };
  drawn.comments = { "Zeta-GGUF": "мой комментарий" };
  drawn.limits = { comment: 1000 };
  drawn.editing = { model: "Zeta-GGUF", field: "comment", draft: "мой комментарий", saving: false };
  const stage = blockOf({ choice: drawn });
  pin(stage.includes('data-t="machine-build-text-box" data-t-id="comment" data-t-state="editing"') && stage.includes('maxlength="1000"'),
      "the Model node of the block is drawn with the box and the controller's limit: the page hands them down, the helper does not invent them");
  drawn.editing.saving = true;
  pin(blockOf({ choice: drawn }).includes('data-t="machine-build-text-box" data-t-id="comment" data-t-state="saving"'),
      "and the same block says a save is on its way");
  drawn.editing = null;
  pin(blockOf({ choice: drawn }).includes("мой комментарий") && blockOf({ choice: drawn }).includes('data-t="machine-build-text-edit"'),
      "and with the box gone the comment stands again as a text with its ⟦edit⟧");
}
{
  // What the presses of that box do (issue #186), and what the page keeps after them.
  const c = choice();
  c.pick("Zeta-GGUF");
  c.comments = { "Zeta-GGUF": "мой комментарий" };
  const draws = [];
  c.redraw = () => { draws.push(1); };
  const said = [];
  const wrote = [];
  const press = (which, model = "Zeta-GGUF", field = "comment") => ({ dataset: { modelText: which, modelTextFor: model, modelTextField: field } });
  const write = async (model, field, note) => { wrote.push([model, field, note]); return { ok: true, note: note.trim() }; };
  eq(c.textPressed(press("edit"), { write }), true, "the ⟦edit⟧ press is answered, so the page is drawn again");
  eq({ ...c.editing }, { model: "Zeta-GGUF", field: "comment", draft: "мой комментарий", saving: false }, "the box opens with the words the controller keeps");
  eq(c.textPressed(press("edit"), { write }), false, "the same text again changes nothing");
  eq(c.textPressed(press("edit", "Other"), { write }), true, "another model's ⟦edit⟧ opens a box for that model");
  eq([c.editing.model, c.editing.draft], ["Other", ""], "a model with no comment keeps no words: the box opens empty, and the empty place is still not a field");
  eq(c.textPressed({ dataset: {} }, { write }), false, "a press that names nothing is nobody's");
  eq(c.textPressed(press("nope"), { write }), false, "negative: a press of no known kind changes nothing");
  c.closeText();
  eq(c.editing, null, "and Cancel — the press of the same name — lets the box go");
  eq(c.textPressed(press("cancel"), { write }), false, "negative: with no box open there is nothing to let go");
  c.textPressed(press("edit"), { write });
  c.typedText({ dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, value: "  новые слова  " });
  eq([c.editing.draft, draws], ["  новые слова  ", []], "what is typed is kept without a drawing: a beat of the board that draws the stage again loses nothing");
  c.typedText({ dataset: { modelTextFor: "Other", modelTextField: "comment" }, value: "не сюда" });
  eq(c.editing.draft, "  новые слова  ", "negative: words typed for another model do not move this box");
  let saved = await c.saveText("Zeta-GGUF", "comment", { write, notify: (m) => said.push(m) });
  eq([saved, wrote], [true, [["Zeta-GGUF", "comment", "  новые слова  "]]], "the box's words go once: the model, which text of it, and what was typed");
  eq([c.comments["Zeta-GGUF"], c.editing, said, draws.length], ["новые слова", null, ["Saved"], 2],
     "the page keeps what the controller says it kept, not what was typed; the box is gone, and the word of what became of it is said");
  const shown = () => ({ texts: c.descriptions, params: c.texts, comments: c.comments, unread: c.descriptionUnread, editing: c.editing, limits: c.limits });
  const third = LaunchWorkspace.FIELDS[2];
  eq(LaunchWorkspace.fieldPanel("Zeta-GGUF", shown(), third).state, "said", "and the column is a text with its ⟦edit⟧ again, not a field");
  c.openText("Zeta-GGUF", "comment");
  eq(c.editing.draft, "новые слова", "the ⟦edit⟧ opens the box with what the controller keeps, so emptying it is the operator's own act, never the page's");
  c.typedText({ dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, value: "   " });
  saved = await c.saveText("Zeta-GGUF", "comment", { write, notify: (m) => said.push(m) });
  eq([saved, c.comments["Zeta-GGUF"] === undefined, c.editing, said[1]], [true, true, null, "Removed"],
     "words cleared and sent take the comment away, as they do on /models, and the place is its words and its press again");
  {
    // A refusal leaves the words where they are: nothing is shown as kept that was not.
    const refused = [];
    c.openText("Zeta-GGUF", "comment");
    eq(c.editing.draft, "", "an empty place opens an empty box");
    c.typedText({ dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, value: "то, что не приняли" });
    const answer = await c.saveText("Zeta-GGUF", "comment", { write: async () => { throw new Error("model must be the name of a folder of the models list"); }, notify: (m) => refused.push(m) });
    eq([answer, c.editing?.draft, c.editing?.saving, refused],
       [true, "то, что не приняли", false, ["model must be the name of a folder of the models list"]],
       "refused: the box stays with its words, its press is open again, and the controller's own reason is said");
    eq(c.comments["Zeta-GGUF"], undefined, "and nothing was written into what the page keeps");
    eq(LaunchWorkspace.fieldPanel("Zeta-GGUF", shown(), third).state, "editing", "and the column is drawn as a box again, not as a text that was kept");
  }
  {
    // A save on its way: the box is shut for a second press of the same words.
    let resolve = null;
    const sent = [];
    c.closeText();
    c.openText("Zeta-GGUF", "comment");
    c.typedText({ dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, value: "одни и те же" });
    const going = c.saveText("Zeta-GGUF", "comment", { write: async (...a) => { sent.push(a); return await new Promise((r) => { resolve = () => r({ ok: true, note: a[2] }); }); }, notify: () => {} });
    eq([c.editing.saving, await c.saveText("Zeta-GGUF", "comment", { write: async () => { throw new Error("вторая отправка"); }, notify: () => {} })], [true, false],
       "a save on its way is said, and a second press of Save sends nothing");
    resolve();
    await going;
    eq(sent.length, 1, "negative: the words were sent once");
  }
  {
    // The words the controller took are known to the page even if the box was let go while they were on their way.
    c.closeText();
    c.openText("Zeta-GGUF", "comment");
    c.typedText({ dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, value: "ушли без поля" });
    let resolve = null;
    const going = c.saveText("Zeta-GGUF", "comment", { write: async () => await new Promise((r) => { resolve = () => r({ ok: true, note: "ушли без поля" }); }), notify: () => {} });
    eq(c.textPressed(press("cancel"), { write: async () => null }), true, "Cancel while a save is on its way lets the box go");
    resolve();
    await going;
    eq([c.editing, c.comments["Zeta-GGUF"]], [null, "ушли без поля"], "and what the controller kept is kept by the page too: the next drawing must not un-know it");
  }
  {
    // The engine's note (issue #279) opens over the owner's note as kept on its registry row, never over the engine's own default description;
    // a save reads the rows again from the controller, so the row is drawn from what is kept, not a second local copy.
    const ec = choice();
    ec.redraw = () => {};
    ec.engineRows = [{ id: "basalt", icon: "🌋" }];
    ec.read = async () => ({ runners: [{ id: "basalt", icon: "🌋", note: "runs hot" }], limits: { comment: 1000 } });
    eq(ec.openText("basalt", "engineNote"), true, "the engine note's box opens");
    eq([ec.editing.field, ec.editing.draft], ["engineNote", ""], "an engine with no owner note opens an empty box, not its own description");
    ec.typedText({ dataset: { modelTextFor: "basalt", modelTextField: "engineNote" }, value: "runs hot" });
    const sent = [];
    const ok = await ec.saveText("basalt", "engineNote", { write: async (...a) => { sent.push(a); return { ok: true, note: a[2] }; }, notify: () => {} });
    eq([ok, sent[0], ec.editing, EngineNote.noteOf(ec.engineRows, "basalt")], [true, ["basalt", "engineNote", "runs hot"], null, "runs hot"],
       "the engine note is sent by its field and read again from the controller's rows after the save");
    ec.engineRows = [{ id: "basalt", icon: "🌋", note: "runs hot" }];
    ec.openText("basalt", "engineNote");
    eq(ec.editing.draft, "runs hot", "a kept engine note opens the box over its own words");
    // An engine the registry lacks has its note with its catalog entry alone: a box opened empty over it would lose it at the save (issue #748).
    const catalog = MACHINE_BUILD.engineCatalog;
    MACHINE_BUILD.engineCatalog = [{ id: "lineengine", name: "LineEngine", registered: false, note: "set up by hand" }];
    ec.openText("lineengine", "engineNote");
    eq(ec.editing.draft, "set up by hand", "the note of an engine only its ID names is opened from its catalog entry");
    // Not read is no «no note» (issue #772): the box opened empty, and Save put its words over the note nobody had read.
    ec.closeText();
    MACHINE_BUILD.engineCatalog = null;
    eq([ec.openText("lineengine", "engineNote"), ec.editing], [false, null], "an engine only its ID names opens no box while the engines' catalog is not read: nobody knows its note");
    eq([ec.openText("basalt", "engineNote"), ec.editing.draft], [true, "runs hot"], "and the note of one the registry has a row of is known without the catalog");
    ec.closeText();
    ec.engineRows = null;
    eq([ec.openText("basalt", "engineNote"), ec.editing], [false, null], "with no row read there is no box over any engine's note");
    MACHINE_BUILD.engineCatalog = catalog;
  }
  // Escape, and the keyboard of a box the page draws again under the operator's hands.
  c.closeText();
  c.openText("Zeta-GGUF", "comment");
  eq([c.escapeText({ key: "Enter", target: { matches: (s) => s === "[data-model-text-input]" } }), c.editing !== null], [false, true],
     "Enter is a line of the text, not a save and not a way out");
  eq([c.escapeText({ key: "Escape", target: { matches: (s) => s !== "[data-model-text-input]" } }), c.editing !== null], [false, true],
     "negative: an Escape elsewhere is the page's, not this box's");
  eq([c.escapeText({ key: "Escape", target: { matches: (s) => s === "[data-model-text-input]" } }), c.editing], [true, null], "Escape in the box lets its words go");
  {
    const typedBox = { matches: (s) => s === "[data-model-text-input]", dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, selectionStart: 4, selectionEnd: 9 };
    eq(LaunchWorkspace.typedIn({ activeElement: typedBox }), { model: "Zeta-GGUF", field: "comment", start: 4, end: 9 }, "where the caret stood in a box, read off the box itself");
    eq(LaunchWorkspace.typedIn({ activeElement: { matches: () => false } }), null, "negative: no box, nothing to carry");
    const back = [];
    const fresh = { dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, focus: () => back.push("focus"), setSelectionRange: (a, b) => back.push(a, b) };
    eq(LaunchWorkspace.resume({ querySelectorAll: () => [fresh] }, { model: "Zeta-GGUF", field: "comment", start: 4, end: 9 }), true, "the keyboard given back to the box drawn anew");
    eq(back, ["focus", 4, 9], "the caret where it was, in the box of this model and this text, found by what it says of itself");
    eq(LaunchWorkspace.resume({ querySelectorAll: () => [] }, { model: "Zeta-GGUF", field: "comment", start: 1, end: 1 }), false, "negative: no box drawn, no keyboard to give");
    // A drawing of the whole page (machine-head.js) and a drawing of the stage alone (patchBuild) both ask this and give it back.
    const caret = [];
    const pageBox = { matches: (s) => s === "[data-model-text-input]", dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, selectionStart: 2, selectionEnd: 3 };
    const restored = { dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, focus() { this.focused = true; }, setSelectionRange: (a, b) => caret.push(a, b) };
    const page = { ownerDocument: { activeElement: pageBox }, innerHTML: "", querySelector: (sel) => (sel === "[data-machine-head]" ? null : { focus() { throw new Error("took the keyboard"); }, scrollTop: 0 }), querySelectorAll: (sel) => (sel === "[data-model-text-input]" ? [restored] : []) };
    MachinePanes.replace(page, "<new>");
    eq([restored.focused, caret], [true, [2, 3]], "a page drawn whole keeps the box's caret as it keeps the search box's and a launch value's");
  }
}

{
  // The other two texts' presses (issue #276): the box opens with the words of its own map, and a save keeps the answer in that map —
  // one TEXT_MAP joins the three, so no text is kept in another's place.
  const c = choice();
  c.pick("Zeta-GGUF");
  c.descriptions = { "Zeta-GGUF": "the note" };
  c.texts = { "Zeta-GGUF": "top_k 20" };
  c.comments = { "Zeta-GGUF": "мой комментарий" };
  const wrote = [];
  const write = async (model, field, note) => { wrote.push([model, field, note]); return { ok: true, note: note.trim() }; };
  const press = (which, field) => ({ dataset: { modelText: which, modelTextFor: "Zeta-GGUF", modelTextField: field } });
  eq(c.textPressed(press("edit", "note"), { write }), true, "the description's ⟦edit⟧ is answered");
  eq({ ...c.editing }, { model: "Zeta-GGUF", field: "note", draft: "the note", saving: false },
     "the box opens with the description the controller keeps, not the comment's words");
  c.typedText({ dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "note" }, value: " новое описание " });
  await c.saveText("Zeta-GGUF", "note", { write, notify: () => {} });
  eq([c.descriptions["Zeta-GGUF"], c.comments["Zeta-GGUF"], c.texts["Zeta-GGUF"], wrote],
     ["новое описание", "мой комментарий", "top_k 20", [["Zeta-GGUF", "note", " новое описание "]]],
     "the answer is kept in the description's own map; the comment and the parameters are not touched");
  c.openText("Zeta-GGUF", "params");
  eq(c.editing.draft, "top_k 20", "the parameters' box opens with the parameters");
  c.typedText({ dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "params" }, value: "   " });
  await c.saveText("Zeta-GGUF", "params", { write, notify: () => {} });
  eq([c.texts["Zeta-GGUF"] === undefined, c.descriptions["Zeta-GGUF"]], [true, "новое описание"],
     "words cleared and sent take the parameters away, as they do on /models, and the description stays");
  eq(c.openText("Zeta-GGUF", "nope"), false, "negative: a text the table does not name opens no box");
  eq(c.editing, null, "and nothing was opened");
}

{
  // Words typed into a box and not sent are the person's (issue #772): a text opened over another one threw them away and asked nothing. One box is
  // open at a time still; the one left waits with its words, whichever text, model or engine it is of, until a Save or a Cancel of its own.
  const c = choice(), said = [];
  let answers = [];
  c.pick("Zeta-GGUF");
  c.descriptions = { "Zeta-GGUF": "the note" };
  c.texts = { "Zeta-GGUF": "top_k 20" };
  c.comments = {};
  c.engineRows = [{ id: "basalt", icon: "🌋", note: "runs hot" }];
  const write = (model, field, note) => new Promise((take, refuse) => { answers.push({ note, take: () => take({ ok: true, note: note.trim() }), refuse: () => refuse(new Error("no room")) }); });
  const at = (field, model) => ({ modelTextFor: model, modelTextField: field });
  const press = (which, field, model = "Zeta-GGUF") => c.textPressed({ dataset: { modelText: which, ...at(field, model) } }, { write, notify: (words) => said.push(words) });
  const type = (field, value, model = "Zeta-GGUF") => c.typedText({ dataset: at(field, model), value });
  const box = () => c.editing && [c.editing.model, c.editing.field, c.editing.draft, c.editing.saving];
  const settled = async () => { for (let i = 0; i < 6; i += 1) await null; };
  press("edit", "note");
  type("note", "набирал пять минут");
  press("edit", "comment");
  eq(box(), ["Zeta-GGUF", "comment", "", false], "another text of the model opens over its own words, not over the ones typed for the first");
  type("comment", "и отзыв");
  press("edit", "engineNote", "basalt");
  type("engineNote", "и о движке", "basalt");
  press("edit", "note", "Other");
  type("note", "у другой модели", "Other");
  press("edit", "note");
  eq(box(), ["Zeta-GGUF", "note", "набирал пять минут", false], "the first box opened again holds what was typed there, not the text kept before");
  press("edit", "engineNote", "basalt");
  eq(box(), ["basalt", "engineNote", "и о движке", false], "the engine's note is one of these boxes");
  press("edit", "note", "Other");
  eq(box(), ["Other", "note", "у другой модели", false], "and a text of another model is not mistaken for this one's");
  press("edit", "note");
  press("cancel", "note");
  eq([box(), c.descriptions["Zeta-GGUF"]], [null, "the note"], "Cancel lets go of the open box");
  press("edit", "note");
  eq(box(), ["Zeta-GGUF", "note", "the note", false], "and of its words for good: the box opens over the kept text again");
  press("edit", "comment");
  eq(box(), ["Zeta-GGUF", "comment", "и отзыв", false], "the words of a box that waits are not let go with it");
  c.descriptions = { "Zeta-GGUF": "written on another page" };
  press("edit", "note");
  eq(box(), ["Zeta-GGUF", "note", "written on another page", false], "a box left with nothing typed waits for nobody: it opens over the text as it is now");

  // A save on its way while another text is opened. Refused, its words wait in their box; taken, they are kept and the box is over.
  type("note", "отправлено и отвергнуто");
  press("save", "note");
  press("edit", "comment");
  answers[0].refuse();
  await settled();
  eq([box(), said], [["Zeta-GGUF", "comment", "и отзыв", false], ["no room"]], "a refusal that comes over another box moves nothing there, and is said");
  press("edit", "note");
  eq(box(), ["Zeta-GGUF", "note", "отправлено и отвергнуто", false], "the words the caravan refused are in their box, and Save can be pressed again");
  press("save", "note");
  press("edit", "comment");
  press("edit", "note");
  eq(box(), ["Zeta-GGUF", "note", "отправлено и отвергнуто", true], "a box opened again before the answer still says that its save is on its way");
  press("save", "note");
  eq(answers.length, 2, "and the same words are not sent twice");
  press("edit", "comment");
  answers[1].take();
  await settled();
  eq([box(), c.descriptions["Zeta-GGUF"], said[1]], [["Zeta-GGUF", "comment", "и отзыв", false], "отправлено и отвергнуто", "Saved"], "taken over another box, the words are the kept text");
  c.descriptions = { "Zeta-GGUF": "written on another page" };
  press("edit", "note");
  eq(box(), ["Zeta-GGUF", "note", "written on another page", false], "and the box they were sent from is over: it opens over the text as it is now");

  // What is typed on after Save was pressed is not what was sent.
  type("note", "первая часть");
  press("save", "note");
  type("note", "первая часть и вторая");
  answers[2].take();
  await settled();
  eq([box(), c.descriptions["Zeta-GGUF"]], [["Zeta-GGUF", "note", "первая часть и вторая", false], "первая часть"], "words typed while a save was on its way stay in the box");
  press("edit", "comment");
  press("edit", "note");
  eq(box(), ["Zeta-GGUF", "note", "первая часть и вторая", false], "and wait there as any others");
  type("note", "written on another page");
  press("edit", "comment");
  press("edit", "note");
  eq(box(), ["Zeta-GGUF", "note", "written on another page", false], "words typed back to the text of before that save are the person's own again: they wait");
  type("note", "первая часть");
  press("edit", "comment");
  c.descriptions = { "Zeta-GGUF": "a later text" };
  press("edit", "note");
  eq(box(), ["Zeta-GGUF", "note", "a later text", false], "and the saved ones, left as they are, wait for nobody");
}

// A saved assembly in the launch block (issue #104, stage 2), drawn as the page draws it: its own path and stage on the node named, its model's
// line, its panels (CellDetails), the notes and the engines' notes as the list reads them. No window stands under the block any more.
const cellOf = (details, node, notes, line, engineRows = null, phase = "stopped") => {
  const build = new MachineBuild();
  build.nodes.set(details.key, node);
  const server = { cellId: details.key, phase, slotConfig: {} };
  const inspection = { id: details.key, name: line.name, line, server, cell: { details, runner: details.runner, runnerId: details.runner, quant: "Q4" }, title: details.title,
                       facts: { quant: "Q4", sets: "", verdict: "fits GPU 0", bench: "<BENCH>", requests: "" } };
  return build.html(null, "hotel", { runners: { rows: [], takes: () => ({ ok: false }) }, inspection, notes, engineRows, modelFacts: MachineModels.factsOf(line) });
};
// Issue #41: the model's facts, its one pair of jump links and its three texts stand whether a model is only picked or a saved assembly of it
// is shown — the Model node says them in both, so nothing the model-only state showed is lost when an assembly opens. The jump pair is one.
{
  const { CellDetails } = await import("../static/js/cell-details.js");
  const data = { texts: { "Zeta-GGUF": "the note" }, params: { "Zeta-GGUF": "top_k 20" }, comments: { "Zeta-GGUF": "my comment" }, unread: false };
  const line = list({ choice: read }).lines().find((l) => l.name === "Zeta-GGUF");
  const modelOnly = blockOf({ choice: read });
  pin((modelOnly.match(/class="stage-link"/g) || []).length === 2, "issue #41: the Model node draws exactly one jump pair (⟦models⟧ /models, ⟦hf⟧ /hf)");
  pin(modelOnly.includes('data-t="machine-model-jump-models"') && modelOnly.includes('data-t="machine-model-jump-hf"'), "issue #41: the pair keeps its hooks");
  pin(!modelOnly.includes('data-cell-window-panel='), "issue #41 negative: with no assembly shown there are no panels of one — absence, not a fake");
  const details = new CellDetails({ key: "c22030", name: "Zeta cell", overview: { tiles: [{ id: "gpu", label: "GPU", value: "22G" }] }, log: [], settings: {} });
  const cellState = cellOf(details, "model", data, line);
  pin(cellState.includes('data-t="machine-build" data-t-id="c22030" data-t-state="cell"') && cellState.includes('data-t="machine-build-stage" data-t-id="model"'),
      "issue #104: a saved assembly is drawn in the block itself, on its Model node");
  pin((cellState.match(/class="stage-link"/g) || []).length === 2, "issue #41: a saved assembly's Model node draws the SAME one jump pair, not a second");
  pin(MachineModels.factsOf(line).every((fact) => cellState.includes(`<dt><bdi>${fact.word}</bdi></dt><dd><bdi>${fact.text}</bdi></dd>`)), "issue #41: its model's facts stand, as the list says them");
  pin(cellState.includes("the note") && cellState.includes("top_k <b>20</b>") && cellState.includes("my comment"), "issue #41: the model's note, params and comment stay reachable with an assembly — nothing lost");
  pin(!cellState.includes("data-cell-window-tab=") && !cellState.includes("launch-text-tabs") && !cellState.includes("data-launch-workspace"),
      "negative (issue #104, stage 2): no tab strip, no window under the block — the path is the one navigation");
}

// Issue #53: the engine tab — the cell window says the owner's note on the runner the cell runs on, the same text the engine
// editor keeps (issue #52), read from the ONE store (the /api/model-notes "runners" rows the engine-icon rows already carry), never a
// second copy. No note is said in its own words; a reading not made yet says so; a cell with no runner draws no engine tab.
{
  const { CellDetails } = await import("../static/js/cell-details.js");
  const rows = [{ id: "ollama", labelKey: "engineOllama", note: "Runs on the GPU\nand likes long context" }, { id: "vllm", labelKey: "runnerVllm" }, { id: "basalt", labelKey: "runnerBasalt", note: "The caravan's own runner" }];
  // A part of its step's card since #748: its state, its name, what stands beside the name and what is written under it.
  const partOf = (...asked) => { const part = LaunchWorkspace.enginePart(...asked); return { ...part, state: (part.attrs.match(/data-t-state="([a-z]+)"/) || [])[1], all: `${part.word}${part.beside || ""}${part.body || ""}` }; };
  const said = partOf("ollama", rows);
  pin(said.body === "<p>Runs on the GPU</p><p>and likes long context</p>" && said.word === en.engineNoteTitle, "issue #53: the engine note stands as prose, a paragraph a line, the same text the editor keeps");
  pin(said.attrs === 'data-t="machine-build-engine-note" data-t-id="ollama" data-t-state="said"', "issue #53: the note keeps its hook, its engine and its state");
  const empty = partOf("vllm", rows);
  pin(empty.state === "empty" && empty.all.includes(en.engineNoteNone) && !empty.body && empty.quiet === true, "issue #53: no note is said in its own words, on one quiet line, never invented text");
  const reading = partOf("ollama", null);
  pin(reading.state === "reading" && reading.all.includes(en.cwEngineNoteReading) && !reading.all.includes(en.engineNoteNone) && !reading.quiet, "issue #53: a reading not made yet says so, not drawn as empty");
  const escaped = partOf("x", [{ id: "x", note: "<script>alert(1)</script>" }]);
  pin(escaped.all.includes("&lt;script&gt;") && !escaped.all.includes("<script>"), "issue #53: the note is escaped, never drawn as markup");
  // Issue #143: InferSSD's card said «No description has been added» where an operator needs to know it takes a whole card. Until the owner
  // writes a note, the engine's own description stands there, by the word its row names; the note, once written, takes its place.
  const own = partOf("inferssd", [{ id: "inferssd", labelKey: "runnerInferssd", noteKey: "runnerInferssdNote" }]);
  const ownFirst = en.runnerInferssdNote.split("\n")[0].replaceAll("'", "&#39;");
  pin(own.state === "default" && own.body.includes(ownFirst) && !own.all.includes(en.engineNoteNone) && own.word === en.engineAboutTitle
      && (own.body.match(/<p>/g) || []).length === en.runnerInferssdNote.split("\n").length,
      "issue #143: the engine's own description stands as prose under its own name, a paragraph a line, marked default; negative: not «no note»");
  const owners = partOf("inferssd", [{ id: "inferssd", noteKey: "runnerInferssdNote", note: "Mine" }]);
  pin(owners.state === "said" && owners.body === "<p>Mine</p>" && !owners.all.includes(ownFirst) && owners.word === en.engineNoteTitle,
      "issue #143 negative: the owner's note, once written, stands alone in its place");
  const other = partOf("vllm", [{ id: "inferssd", noteKey: "runnerInferssdNote" }, { id: "vllm", labelKey: "runnerVllm" }]);
  pin(other.state === "empty" && !other.all.includes(ownFirst),
      "issue #143 negative: an engine with no description of its own says so in its words, never another engine's description");
  const line = list({ choice: read }).lines().find((l) => l.name === "Zeta-GGUF");
  const notes = { texts: {}, params: {}, comments: {}, unread: false };
  const engineCell = cellOf(new CellDetails({ key: "cE", name: "Engine cell", runner: "ollama", overview: {}, log: [], settings: {} }), "engine", notes, line, rows);
  pin(engineCell.includes('data-t="machine-build-engine-note"') && engineCell.includes("Runs on the GPU"), "issue #53: a saved assembly's Engine node shows its runner's note from the one store");
  const noRunner = cellOf(new CellDetails({ key: "cN", name: "No runner", overview: {}, log: [], settings: {} }), "engine", notes, line, rows);
  pin(noRunner.includes(`<dd><bdi>${en.pathCellUnsaid}</bdi></dd>`) && !noRunner.includes('data-t="machine-build-engine-note"') && !noRunner.includes("Runs on the GPU"),
      "issue #53 negative: an assembly that names no runner says so, never another engine's note");
  const ownRunner = cellOf(new CellDetails({ key: "cB", name: "Basalt cell", runner: "basalt", overview: {}, log: [], settings: {} }), "engine", notes, line, rows);
  pin(ownRunner.includes("The caravan&#39;s own runner"), "issue #53: a caravan runner (basalt) with no launcher engine still shows its note in its Engine node");
  const engineNode = blockOf({ choice: read }, "engine");
  pin(!engineNode.includes('data-cell-window-panel=') && !engineNode.includes('data-t="machine-build-engine-note"') && engineNode.includes(`data-t-id="engine" data-t-state="none" title="${en.engineFactNone}"`),
      "issue #53 negative: the assembly being built has no panels of a saved one: its Engine node says the note of the engine picked (issue #748: over the tiles), and none is picked yet");
}

// A new assembly: the wizard and its button are gone (issue #11).
pin(typeof list().newHtml !== "function", "negative: the list draws no new-cell button — newHtml is gone with the wizard (issue #11)");

// The filters, the work and the words typed: one rule.
const c = choice();
const L = (name, cells = 0, mark = 0, jobs = [], sources = []) => ({ name, cells, mark, shownJobs: jobs, sources });
eq([c.keeps(L("A"), ""), (c.narrow("cells"), c.keeps(L("A"), "")), c.keeps(L("A", 1), ""), (c.narrow("cells"), c.only)], [true, false, true, ""], "with a cell here; pressed again it lets go");
eq([(c.narrow("like"), c.keeps(L("A", 1), "")), c.keeps(L("A", 0, 8), ""), c.keeps(L("A", 0, -3), ""), c.keeps(L("A", 0, 0), "")], [false, true, false, false],
   "issue #180: ⟦like⟧ keeps the models whose presses lean that way, whatever their depth — a disliked model and one with no mark both step aside");
c.narrow("");
c.query = "  ZET ";
eq([c.keeps(L("Zeta-GGUF"), ""), c.keeps(L("Alpha"), "")], [true, false], "the words typed, any case, spaces trimmed");
// Issue #243 (the owner: «хочу чтобы искалось именно по нижней строке. А не по имени модели»): the small print under a name — its repositories, whole.
const r = choice();
const R = (name, sources) => L(name, 0, "", [], sources);
r.query = "unsloth/inkling-2-mini-gguf";
eq([r.keeps(R("Inkling-2-Mini-GGUF", ["unsloth/Inkling-2-Mini-GGUF"]), ""), r.keeps(R("Inkling-2-Mini-GGUF", ["Qwen/Inkling-2-Mini-GGUF"]), ""), r.keeps(R("Inkling-2-Mini-GGUF", []), "")],
   [true, false, false],
   "issue #243: the repository typed whole finds the row that answers by it; negative: another author's build does not stay, nor a row that names no repository");
r.query = "unsloth";
eq([r.keeps(R("Inkling-2-Mini-GGUF", ["unsloth/Inkling-2-Mini-GGUF"]), ""), r.keeps(R("Inkling-2-Mini-GGUF", ["Qwen/Inkling-2-Mini-GGUF"]), ""), r.keeps(R("unsloth-notes", []), "")],
   [true, false, true],
   "issue #243: an author alone finds the builds that answer by him (his word is nowhere in the model's name); negative: another author's row does "
   + "not stay; and a row that names no repository stays by its name — the name is not lost where there is no small print to look in");
r.query = "inkling";
eq([r.keeps(R("Inkling-2-Mini-GGUF", ["unsloth/Inkling-2-Mini-GGUF", "Qwen/Inkling-2-Mini-GGUF"]), ""), r.keeps(R("Cosmos", ["nvidia/Cosmos"]), "")],
   [true, false], "issue #243: a part of the name, in the name or in a repository — the name alone is no longer all the list looked at");
const two = choice();
two.query = "qwen/inkling-2-mini-gguf";
eq([two.keeps(R("Inkling-2-Mini-GGUF", ["unsloth/Inkling-2-Mini-GGUF", "Qwen/Inkling-2-Mini-GGUF"]), ""), two.keeps(R("Inkling-2-Mini-GGUF", ["unsloth/Inkling-2-Mini-GGUF"]), "")],
   [true, false],
   "issue #243: a model of two authors answers by both whole ids, not by the one word «2 sources: unsloth, Qwen» its row shows the eye (issue #165)");
const j = choice();
eq([j.keeps(L("A", 0, 0, ["llm"]), "llm"), j.keeps(L("A", 0, 0, ["llm", "asr"]), "asr"), j.keeps(L("A", 0, 0, ["asr"]), "llm"), j.keeps(L("A", 0, 0, []), "llm"), j.keeps(L("A", 0, 0, ["asr"]), "")],
   [true, true, false, false, true], "a row stays when its model does the work; negative: one that does another, or says none, goes; no work chosen keeps it");
j.query = "zeta";
eq([j.keeps(L("Zeta", 0, 0, ["llm"]), "llm"), j.keeps(L("Alpha", 0, 0, ["llm"]), "llm"), j.keeps(L("Zeta", 0, 0, ["asr"]), "llm")], [true, false, false], "the work and the words together: it has to answer both");
j.query = ""; j.only = "like";
eq([j.keeps(L("Zeta", 0, 2, ["llm"]), "llm"), j.keeps(L("Zeta", 0, 0, ["llm"]), "llm"), j.keeps(L("Zeta", 0, 2, ["asr"]), "llm")], [true, false, false], "the work and a filter together too");
eq([j.narrowJob("llm"), j.job, j.narrowJob("asr"), j.narrowJob("asr"), j.job, j.narrowJob(undefined)], ["llm", "llm", "asr", "", "", ""], "a work pressed narrows, another takes its place, the same again lets it go");

const filtered = choice(); filtered.only = "like";
const narrowed = list({ choice: filtered }).html();
pin(/data-machine-model="stt-GGUF"[^>]*data-t-state="none">/.test(narrowed) && /data-machine-model="Zeta-GGUF"[^>]* hidden>/.test(narrowed), "a drawing keeps the filter");
pin(/data-machine-model="Zeta-GGUF"[^>]*data-machine-model-sources="unsloth\/Zeta-GGUF"/.test(narrowed) && /data-machine-model="loose.gguf"[^>]*data-machine-model-sources=""/.test(narrowed),
    "issue #243: a row says its repositories whole in its attribute, as its hover says them; a file straight in the library says none, and is searched by its name alone");
const repo = choice(); repo.query = "unsloth";
const foundByRepo = list({ choice: repo }).html();
pin(!/data-machine-model="Zeta-GGUF"[^>]* hidden>/.test(foundByRepo) && /data-machine-model="Cosmos"[^>]* hidden>/.test(foundByRepo)
    && /data-machine-model="loose.gguf"[^>]* hidden>/.test(foundByRepo),
    "issue #243: the author typed finds the row in a drawing, and the rows that answer by another author or none go");
pin(/data-machine-models-only="like"[^>]*>⟦like⟧ <span class="ui-count">1<\/span>/.test(narrowed) && narrowed.includes('aria-pressed="true" data-machine-models-only="like"'), "the filter is pressed and counts");
pin(/data-machine-models-only=""[^>]*>All <span class="ui-count">6<\/span>/.test(narrowed) && /data-machine-models-only="cells"[^>]*>With an assembly here <span class="ui-count">2<\/span>/.test(narrowed), "the other filters count too");
pin(/data-machine-models-none[^>]* hidden>/.test(narrowed), "something stays: no word");
const nothing = choice(); nothing.query = "nope";
pin(/data-machine-models-none data-t="machine-models-none">No model matches/.test(list({ choice: nothing }).html()), "nothing stays: said");
const typedAgain = choice(); typedAgain.query = 'a"b';
pin(list({ choice: typedAgain }).html().includes('value="a&quot;b"'), "the words typed stay in the box, escaped");
const bare = { ...MAP, node: { id: "h", servers: [] }, cells: new Map() };
pin(pageOf(new MachineModels({ map: bare, choice: choice() })).includes('data-t-state="empty"') && pageOf(new MachineModels({ map: bare, choice: choice() })).includes("The library holds no models"), "an empty library is said apart");
pin(!pageOf(new MachineModels({ map: bare, choice: choice() })).includes("machine-models-jobs"), "negative: no cell says what it does: no row of pills");

// The pills of the work, in the head, and the words of each part.
pin(html.includes('<strong class="machine-models-title">Models</strong>') && html.includes('<span class="machine-models-hint">pick a model</span>'), "the head of the list: its title and what a press on its rows does");
pin(html.includes('<div class="machine-models-jobs" role="group" aria-label="Work"><button type="button" class="ui-pill" aria-pressed="false" data-machine-job="llm" data-t="machine-models-job" data-t-id="llm">⟦text⟧ LLM <span class="ui-count">5</span></button><button type="button" class="ui-pill" aria-pressed="false" data-machine-job="asr" data-t="machine-models-job" data-t-id="asr">⟦asr⟧ speech → text <span class="ui-count">1</span></button></div>'),
    "the pills of work: each work with its mark and how many models do it (issue #103: five language models, one recognizer — not the four cells), none pressed");
pin(html.indexOf("machine-models-head") < html.indexOf("machine-models-jobs") && html.indexOf("machine-models-jobs") < html.indexOf("machine-models-list"), "in the head, over the list");
// The head is one row (issue #115, the owner: «это давай в одну строку, а не в 3. Пусть прокрутка будет»): the title, a strip that scrolls
// sideways — the filters, the pills of work and the hint, in that order — and the box of words at its end, outside the strip, so it never
// scrolls away. Until then the pills of work were rows of their own under the head: three rows at 1600 px.
{
  const VOID = new Set(["wbr", "br", "input", "img", "hr", "meta", "link"]);
  const outer = (text, marker) => {
    const at = text.lastIndexOf("<div", text.indexOf(marker));
    let depth = 0;
    for (const m of text.slice(at).matchAll(/<(\/?)([a-z0-9]+)\b[^>]*>/g)) {
      if (m[1]) { depth -= 1; if (depth === 0) return text.slice(at, at + m.index + m[0].length); continue; }
      if (!VOID.has(m[2])) depth += 1;
    }
    return "";
  };
  const kids = (o) => {
    let depth = 0;
    const out = [];
    for (const m of o.matchAll(/<(\/?)([a-z0-9]+)\b([^>]*)>/g)) {
      if (m[1]) { depth -= 1; continue; }
      if (depth === 1) out.push((m[3].match(/class="([^"]*)"/) || [])[1] || m[2]);
      if (!VOID.has(m[2])) depth += 1;
    }
    return out;
  };
  const head = outer(html, 'class="machine-models-head"');
  const strip = outer(head, "data-ui-strip=");
  eq(kids(head), ["machine-models-title", "ui-strip machine-models-strip", "machine-models-find"],
     "issue #115: the head is one row — the title, the strip, and the box of words at its end; nothing of the head stands after the box");
  eq(kids(strip), ["machine-models-filters", "machine-models-jobs", "machine-models-hint"],
     "issue #115: the strip holds the filters, the pills of work and the hint, in that order");
  pin(strip.startsWith('<div class="ui-strip machine-models-strip" data-ui-strip="machine-models" data-t="machine-models-strip">'),
      "issue #115: the strip is the parts' strip (ui-parts.js Strip), named on the page so a drawing puts it back where it was scrolled, with a test hook of its own");
  eq(kids(outer(html, 'class="machine-models-top"')), ["machine-models-head", "output", "machine-models-heads"],
     "negative (issue #115): no row of pills of its own under the head — the top holds the head’s one row, search result count and the heads of the columns");
  pin(!strip.includes("machine-models-find") && !strip.includes("machine-models-title"),
      "negative (issue #115): the box of words and the title are not in the strip: they never scroll away");
  const emptyHead = outer(pageOf(new MachineModels({ map: bare, choice: choice() })), 'class="machine-models-head"');
  eq(kids(outer(emptyHead, "data-ui-strip=")), ["machine-models-filters", "machine-models-hint"],
     "issue #115: with no work said there is no group of pills, and the strip keeps the filters and the hint");
}
const onJob = choice(); onJob.job = "asr";
const jobbed = list({ choice: onJob }).html();
pin(jobbed.includes('aria-pressed="true" data-machine-job="asr"') && jobbed.includes('aria-pressed="false" data-machine-job="llm"'), "a work chosen: its pill is pressed, at a drawing");
pin(!/data-machine-model="stt-GGUF"[^>]* hidden>/.test(jobbed) && /data-machine-model="Zeta-GGUF"[^>]* hidden>/.test(jobbed) && /data-machine-model="Cosmos"[^>]* hidden>/.test(jobbed), "the rows that do it stay, those that do not are hidden");
const wordy = choice(); wordy.job = "asr"; wordy.query = "zeta";
pin(list({ choice: wordy }).html().includes("data-model-count>Found 0 of "), "#696: count the matches after both filters");
pin(/data-machine-models-none data-t="machine-models-none">No model matches/.test(list({ choice: wordy }).html()), "the work and the words leave none: said, as the list says it");
const staleJob = choice(); staleJob.job = "voice-chat";
const stale = list({ choice: staleJob }).html();
pin(!stale.includes('aria-pressed="true" data-machine-job=') && !/data-machine-model="Zeta-GGUF"[^>]* hidden>/.test(stale), "negative: a work no model here does (chosen on another machine) narrows nothing: no pill would let it go");
// Shown in place, on a page of stand-ins: the list is shown by hiding and pressing, and a filter, a work or words typed never need a drawing.
const el = (dataset, kids = {}) => {
  const e = { dataset, hidden: false, attrs: {}, on: new Set(), setAttribute(k, v) { this.attrs[k] = v; }, getAttribute(k) { return this.attrs[k] ?? null; }, querySelector: (sel) => kids[sel] || null, querySelectorAll: () => [] };
  e.classList = { toggle: (cls, on) => (on ? e.on.add(cls) : e.on.delete(cls)) };
  return e;
};
const rowEl = (name, cells, mark, jobs = "", sources = "") => {
  const choose = el({});
  return Object.assign(el({ machineModel: name, machineModelCells: String(cells), machineModelMark: mark, machineModelJobs: jobs, machineModelSources: sources },
                          { "[data-machine-model-choose]": choose }), { choose });
};
const countEl = () => ({ textContent: "" });
const pillOf = (only) => { const count = countEl(); return Object.assign(el({ machineModelsOnly: only }, { ".ui-count": count }), { count }); };
const rows = [rowEl("Zeta", 2, "", "llm", "unsloth/Zeta-GGUF first/Zeta-GGUF"), rowEl("Alpha", 0, "8", "llm asr", "a/Alpha-GGUF"), rowEl("Cosmos", 0, "", "asr")];
const pills = ["", "cells", "like"].map(pillOf);
const jobPills = ["llm", "asr"].map((job) => el({ machineJob: job }));
const none = el({});
const page = {
  querySelectorAll: (sel) => (sel === "[data-machine-model]" ? rows : sel === "[data-machine-models-only]" ? pills : sel === "[data-machine-job]" ? jobPills : []),
  querySelector: (sel) => (sel === "[data-machine-models-none]" ? none : null),
};
eq(MachineModelsChoice.lineOf(rows[0]),
   { name: "Zeta", cells: 2, mark: 0, shownJobs: ["llm"], sources: ["unsloth/Zeta-GGUF", "first/Zeta-GGUF"] },
   "what a row says of itself: its name, its cells, its mark, its works, its repositories (issue #243: the words typed are looked for there too) — and nothing else, since a row here acts nowhere");
eq(MachineModelsChoice.lineOf(rows[2]).sources, [], "negative: a row that names no repository says none, and is searched by its name alone");
const shown = choice();
shown.only = "cells"; shown.show(page);
eq(rows.map((r) => r.hidden), [false, true, true], "the rows the filter leaves");
eq(rows.map((r) => r.choose.attrs["aria-pressed"]), ["false", "false", "false"], "nothing picked: no row says it is pressed");
eq(pills.map((p) => [p.attrs["aria-pressed"], p.count.textContent]), [["false", "3"], ["true", "1"], ["false", "1"]], "the filters pressed and their counts");
eq(none.hidden, true, "something stays: no word");
eq(shown.show(page), undefined, "shown in place: nothing to draw, nothing to say so");
eq(shown.pick("Alpha"), true, "a pick: its listener draws the page, the builder and the list beside the rack being drawn for one model");
shown.show(page);
eq([rows[1].hidden, rows[1].choose.attrs["aria-pressed"]], [false, "true"], "the picked row stands under a filter it would not answer, and says it is pressed");
shown.only = ""; shown.query = "nope"; shown.show(page);
eq([rows.map((r) => r.hidden), none.hidden], [[true, false, true], true], "the picked row stands while the list is searched, and the word says nothing else stayed");
shown.query = ""; shown.only = "like"; shown.show(page);
eq(rows.map((r) => r.hidden), [true, false, true], "the ⟦like⟧ filter, with the picked row kept by the pick");
shown.marked(page, "Cosmos", 3);
eq([rows[2].dataset.machineModelMark, rows[2].hidden, pills[2].count.textContent], ["3", false, "2"],
   "issue #180: a mark pressed — the row says how deep it is, and the ⟦like⟧ filter's count follows at once");
shown.marked(page, "Cosmos", 0);
eq([rows[2].hidden, pills[2].count.textContent], [true, "1"], "a mark taken off: it leaves the ⟦like⟧ filter");
shown.only = "";
shown.narrowJob("asr"); shown.show(page);
eq([rows.map((r) => r.hidden), jobPills.map((p) => p.attrs["aria-pressed"])], [[true, false, false], ["false", "true"]], "a work pressed, in place: the rows that do it, and the pill");
shown.query = "alp"; shown.show(page);
eq(rows.map((r) => r.hidden), [true, false, true], "with the words typed: one rule, neither overwrites the other");
shown.query = "cosmo"; shown.only = "like"; shown.show(page);
eq([rows.every((r) => r.hidden), none.hidden], [false, true], "negative: the picked row is not the word 'nothing matches': it stayed");
shown.query = ""; shown.only = ""; shown.narrowJob("asr"); shown.show(page);
eq([rows.map((r) => r.hidden), jobPills.map((p) => p.attrs["aria-pressed"]), none.hidden], [[false, false, false], ["false", "false"], true], "the same again lets it go");
shown.job = "voice-chat"; shown.show(page);
eq([rows.map((r) => r.hidden), jobPills.map((p) => p.attrs["aria-pressed"])], [[false, false, false], ["false", "false"]], "negative: a work with no pill narrows nothing here either");
shown.job = "";
// Issue #243 (the owner: «хочу чтобы искалось именно по нижней строке»): the words typed are looked for in the small print too — here, in place,
// where rows are hidden without a drawing and the only thing a row tells the rule is what it says in its own attributes. Clean state: no filter,
// no work, no words; the pick is Alpha (a pin above), and that row stays by the pick, whatever the words say.
shown.query = "unsloth"; shown.show(page);
eq([rows[0].hidden, rows[1].hidden, rows[2].hidden], [false, false, true],
   "issue #243, in place: the author typed finds the row whose small print names him; Cosmos answers him nowhere and hides; Alpha stays by the pick, not by the word");
shown.query = "first/Zeta-GGUF"; shown.show(page);
eq([rows[0].hidden, rows[2].hidden], [false, true],
   "issue #243: one whole repository of the two this row answers by, typed whole, finds it; negative: Cosmos, which answers neither of them");
shown.query = "cosmo"; shown.show(page);
eq([rows[0].hidden, rows[2].hidden], [true, false],
   "negative, issue #243: a row that names no repository is still found by its name — the name was not pushed out of what the words look for");
shown.query = ""; shown.show(page);
// The map's own listener chooses a cell and moves no pick: the pick follows the assembly shown through the builder's listener (MachineBuild.inspect,
// issue #152, test_js_machine_build.py), one funnel for every way of showing one. A cell that holds memory is shown in place, its row opened brought
// into sight; let go, nothing is brought.
{
  const lanePick = { dataset: { machinePick: "c22030", t: "machine-map-block" }, closest: () => null };
  const docListeners = [];
  const asked = [];
  const pageDoc = { addEventListener: (type, fn) => docListeners.push([type, fn]),
                    querySelector: (sel) => (sel.startsWith("[data-machine-more=") ? { scrollIntoView: (how) => asked.push(["more", how]) } : sel.startsWith(".fold-slot") ? {} : null),
                    querySelectorAll: () => [] };
  const list2 = choice(); list2.pick("Alpha");
  const pick2 = new MachinePick();
  pick2.know(new Map([["c22030", { group: "holds", key: "h:1", window: true, listed: "Zeta" }]]));
  let draws = 0;
  pick2.bind(pageDoc, { redraw: () => { draws += 1; } });
  const clicked = (target) => docListeners.filter(([type]) => type === "click").forEach(([, fn]) => fn({ preventDefault() {}, target }));
  const onBlock = { closest: (sel) => (sel === "[data-machine-pick]" ? lanePick : null) };
  clicked(onBlock);
  eq([pick2.cellId, list2.picked, draws, asked.map(([what]) => what)], ["c22030", "Alpha", 0, ["more"]],
     "a block on the rack chosen: the pick stays where it was, nothing is drawn, and the cell's row opened is brought into sight");
  asked.length = 0;
  clicked(onBlock);
  eq([pick2.cellId, list2.picked, draws, asked], ["", "Alpha", 0, []], "let go: the choice goes, nothing is drawn and nothing brought");
}

// The list's own listeners for that box (issue #186): the press of its add or ✎, what is typed into it, the Escape that lets it go. They
// answer before the rows are asked, because the box stands above them and a press in it is nobody's row.
{
  const heard = [];
  const ls = {};
  const field = { dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, focused: 0, caret: [],
                  focus() { field.focused += 1; }, setSelectionRange: (a, b) => field.caret.push(a, b) };
  const doc = { addEventListener: (type, fn) => { ls[type] = fn; }, querySelectorAll: (sel) => (sel === "[data-model-text-input]" ? [field] : []) };
  const c = choice();
  c.pick("Zeta-GGUF");
  c.comments = { "Zeta-GGUF": "мой комментарий" };
  c.bind(doc, { read: async () => ({}), redraw: () => heard.push("draw"),
                write: async (model, noteField, note) => { heard.push(["write", model, noteField, note]); return { ok: true, note }; },
                notify: (words) => heard.push(["told", words]) });
  const at = (which) => ({ preventDefault: () => heard.push("prevented"), target: { closest: (sel) => (sel === "[data-model-text]"
    ? { dataset: { modelText: which, modelTextFor: "Zeta-GGUF", modelTextField: "comment" } } : null) } });
  ls.click(at("edit"));
  eq([c.editing?.model, heard], ["Zeta-GGUF", ["prevented", "draw"]],
     "issue #186: the ⟦edit⟧ press is the list's, the page drawn again and no row picked (the box stands above them)");
  eq([field.focused, field.caret], [1, [c.editing.draft.length, c.editing.draft.length]],
     "the keyboard goes to the box the press drew, at the end of the words it was opened with");
  heard.length = 0;
  ls.input({ target: { matches: (sel) => sel === "[data-model-text-input]", dataset: { modelTextFor: "Zeta-GGUF", modelTextField: "comment" }, value: "правлю" } });
  eq([c.editing.draft, c.query, heard, field.focused], ["правлю", "", [], 1],
     "what is typed is kept, without a drawing and without touching the search box the same listener used to serve");
  ls.keydown({ key: "Escape", preventDefault: () => heard.push("prevented"), target: { matches: (sel) => sel === "[data-model-text-input]" } });
  eq([c.editing, heard], [null, ["prevented", "draw"]], "Escape in the box lets its words go and draws the page again");
  heard.length = 0;
  ls.keydown({ key: "n", target: { matches: () => false } });
  eq([c.editing, heard], [null, []], "negative: an ordinary key, and a key outside a box, are neither of them the box's");
  ls.click({ preventDefault: () => heard.push("prevented"), target: { closest: (sel) => (sel === "[data-model-text]" ? { dataset: {} } : null) } });
  eq(heard, [], "negative: a press that names no model and no text is answered by nobody and draws nothing");
}

// The texts.
const reader = choice();
let answers = [], asked = 0, drawn = 0;
reader.read = async () => { asked += 1; const a = answers.shift(); if (a instanceof Error) throw a; return a; };
reader.redraw = () => { drawn += 1; };
answers = [{ params: { a: "x" } }];
eq([await reader.readTexts(), reader.texts, drawn], [true, { a: "x" }, 1], "read: drawn with the texts");
answers = [{ params: { a: "x" } }];
eq([await reader.readTexts(), drawn], [false, 1], "the same again: no drawing");
answers = [new Error("down")];
eq([await reader.readTexts(), reader.texts, reader.unread, drawn], [false, { a: "x" }, false, 1], "a failure after a reading keeps what was read");
const failing = choice();
failing.read = async () => { throw new Error("down"); };
failing.redraw = () => { drawn += 1; };
eq([await failing.readTexts(), failing.texts, failing.unread, drawn], [true, null, true, 2], "a failure with nothing read: said, drawn once");
eq([await failing.readTexts(), drawn], [false, 2], "and not drawn again");
{
  // Issue #186: the reading also brings what the owner wrote on a model and how long each text may be.
  const r2 = choice();
  let drew = 0;
  r2.redraw = () => { drew += 1; };
  const gives = (a) => { r2.read = async () => a; };
  gives({ params: { a: "x" } });
  eq([await r2.readTexts(), r2.limits, drew], [true, null, 1], "a reading that says no limits is kept as one that did not say them");
  gives({ params: { a: "x" }, comments: { Zeta: "моё слово" }, limits: { comment: 1000 } });
  eq([await r2.readTexts(), r2.comments, r2.limits, drew], [true, { Zeta: "моё слово" }, { comment: 1000 }, 2],
     "issue #186: the reading also brings the owner's comments and how long each text may be, as the controller said it");
  gives({ params: { a: "x" }, comments: { Zeta: "моё слово" }, limits: { comment: 1000 } });
  eq([await r2.readTexts(), drew], [false, 2], "the same comments and the same limits again: no drawing");
  gives({ params: { a: "x" }, comments: { Zeta: "другое слово" } });
  eq([await r2.readTexts(), r2.comments, r2.limits], [true, { Zeta: "другое слово" }, { comment: 1000 }],
     "a comment changed on /models is drawn here too, and a reading that says no limits leaves the ones already known: a box is never drawn shorter than the controller allows");
}
answers = [{ params: { a: "x" }, defaults: { a: { TOP_K: "20" } } }];
eq([await reader.readTexts(), "stated" in reader, drawn], [false, false, 2],
   "negative (#651): the numbers a maker stated once left the answer of /api/model-notes (its advice is in flags, placed by alias); an answer that still carries them changes nothing and draws nothing");
const once = choice();
let reads = 0;
once.read = async () => { reads += 1; return { params: {} }; };
await once.readOnce(); await once.readOnce();
eq(reads, 1, "a page's drawings read them once");
const descriptions = choice();let descriptionDraws=0;
descriptions.redraw=()=>{descriptionDraws++};
descriptions.read=async()=>({params:{},notes:{Model:"Description one"}});await descriptions.readTexts();
eq([descriptions.descriptions,descriptions.descriptionUnread,descriptionDraws],[{Model:"Description one"},false,1],"the actual Description field is read beside recommendations");
descriptions.read=async()=>({params:{},notes:{Model:"Description two"}});await descriptions.readTexts();
eq([descriptions.descriptions,descriptionDraws],[{Model:"Description two"},2],"a changed description redraws even when recommendations have not changed");
const missingDescription=choice();missingDescription.read=async()=>({params:{}});await missingDescription.readTexts();
eq([missingDescription.descriptions,missingDescription.descriptionUnread],[null,true],"a missing description response is unread, not an empty description");
// The registry rows the engine IDs are named by are read with the texts: one answer, the same every page reads.
const engineReader = choice();
let engineDraws = 0;
engineReader.redraw = () => { engineDraws += 1; };
engineReader.read = async () => ({ params: {}, runners: ENGINE_ROWS });
eq([await engineReader.readTexts(), engineReader.engineRows, engineDraws], [true, ENGINE_ROWS, 1], "the rows the engines are named by are read with the texts");
engineReader.read = async () => ({ params: {} });
eq([await engineReader.readTexts(), engineReader.engineRows, engineDraws], [false, ENGINE_ROWS, 1], "negative: an answer that says nothing of the rows keeps what was read");
eq(choice().engineRows, null, "negative: a reading not made yet is null, not an empty list drawn as known");
// The marks of the engine IDs (issue #720) are read again with the texts, fresh, by the page's one reading: set on /models, /hf or by a start
// meanwhile, they are drawn. A list not bound asks nothing.
{
  const turns = async () => { for (let i = 0; i < 8; i += 1) await new Promise((r) => setImmediate(r)); };
  const asked = () => globalThis.__fetchCalls.filter((c) => c.path === "/api/model-fits").map((c) => c.method);
  globalThis.__fetchCalls.length = 0;
  await engineReader.readTexts(); await turns();
  const unbound = asked();
  let freshDraws = 0;
  const fresh = choice();
  fresh.bind({ addEventListener: () => {} }, { read: async () => ({ params: {} }), redraw: () => { freshDraws += 1; } });
  globalThis.__fetchReply["/api/model-fits"] = { ok: true, fits: { ...FITS, Cosmos: { E1: { source: "manual", at: null } } } };
  await fresh.readTexts(); await turns();
  const changed = [asked(), Object.keys(ModelFitsReading.PAGE.fits).includes("Cosmos"), freshDraws];
  await fresh.readTexts(); await turns();
  eq([unbound, changed, [asked().length, freshDraws]], [[], [["GET"], true, 2], [2, 2]],
     "bound, the marks are read again with the texts, and new ones draw the list; negative: a list not bound asks nothing, and the same marks again draw nothing "
     + "(the texts' own answer drew once)");
  delete globalThis.__fetchReply["/api/model-fits"];
  ModelFitsReading.PAGE.fits = FITS;
}

// The listeners.
const listeners = {};
const doc = { addEventListener: (type, fn) => { listeners[type] = fn; }, querySelectorAll: () => [], querySelector: () => null };
const bound = choice();
const opened2 = [];
let boundDraws = 0;
let boundReads = 0;
bound.bind(doc, { read: async () => { boundReads += 1; return { params: {} }; }, redraw: () => { boundDraws += 1; } });
bound.bind({ addEventListener: () => { throw new Error("bound twice"); } });
const low = { scrollTop: 100, getBoundingClientRect: () => ({top:0,bottom:200}),
  querySelector: () => ({getBoundingClientRect: () => ({bottom:85})}) };
const hiddenPick = {closest: (selector) => selector === ".launch-path-switch" ? null : low, getBoundingClientRect: () => ({top:40,bottom:80})};
listeners.focusin?.({target:{matches: () => true,closest: () => hiddenPick}});
eq(low.scrollTop, 0, "#772: a keyboard step brings the model out from under the sticky header");
const click = (attr, data, expanded = "false") => listeners.click({ preventDefault() {}, target: { closest: (sel) => (sel === attr ? { dataset: data, getAttribute: () => expanded } : null) } });
click("[data-machine-models-only]", { machineModelsOnly: "like" });
eq(bound.only, "like", "a filter pressed");
click("[data-machine-job]", { machineJob: "llm" });
eq([bound.job, boundDraws], ["llm", 0], "a work pressed: narrowed in place, nothing drawn");
click("[data-machine-job]", { machineJob: "llm" });
eq([bound.job, boundDraws], ["", 0], "pressed again: let go");
const settled = async () => { for (let i = 0; i < 40; i += 1) await Promise.resolve(); };   // the harness holds the timers: microtasks only
click("[data-machine-model-choose]", { machineModelChoose: "Zeta" });
await settled();
eq([bound.picked, boundReads, boundDraws], ["Zeta", 1, 2], "a row pressed picks the model the block shows: the page is drawn again for it, and what its makers recommend is read for the model now picked and drawn with it");
click("[data-machine-model-choose]", { machineModelChoose: "Zeta" });
await settled();
eq([bound.picked, boundReads, boundDraws], ["", 1, 3],
   "issue #151: the row picked pressed again lets the pick go, as a switch: nothing is picked and the page is drawn again — the path says no model is picked; nothing is read");
click("[data-machine-model-choose]", { machineModelChoose: "" });
await settled();
eq([bound.picked, boundReads, boundDraws], ["", 1, 3], "negative: a button that names no model picks nothing, lets nothing go and draws nothing");
click("[data-machine-model-choose]", { machineModelChoose: "Alpha" });
await settled();
eq([bound.picked, boundReads, boundDraws], ["Alpha", 2, 4], "another row: drawn again for it, and read again for it — the same table, so its texts draw nothing more");
click("[data-machine-model-new]", { machineModelNew: "m/a/q/f.gguf", machineModelHost: "hotel", machineModelName: "m", machineModelJob: "llm" });
eq(opened2, [], "negative: a new-cell click opens nothing — the wizard is gone (issue #11)");
click("[data-machine-models-sort]", { machineModelsSort: "size" });
eq([bound.sort.by, bound.sort.down, boundDraws, boundReads], ["size", false, 5, 2], "issue #92: a head pressed sorts by its column and draws the list again; nothing is read");
click("[data-machine-models-sort]", { machineModelsSort: "nonsense" });
eq([bound.sort.by, boundDraws], ["size", 5], "negative: a head that names no column draws nothing");
bound.sort.press("size"); bound.sort.press("size");
const rowPart = (inside) => listeners.click({ preventDefault() { if (inside) throw new Error("a control's press is the control's"); },
  target: { closest: (sel) => (sel === "[data-machine-model]" ? { dataset: { machineModel: "Cosmos" } } : sel === MachineModelsChoice.ROW_CONTROLS && inside ? { dataset: {} } : null) } });
rowPart(true);
await settled();
eq([bound.picked, boundDraws, boundReads], ["Alpha", 5, 2], "negative: a press inside a row's engines or marks picks nothing, draws nothing and is left to that control");
rowPart(false);
await settled();
eq([bound.picked, boundDraws, boundReads], ["Cosmos", 6, 3], "issue #92: a press on a row's work, context or size picks its model: drawn again for it, its texts read");
listeners.input({ target: { closest: () => ({ value: "gem" }) } });
eq(bound.query, "gem", "words typed");
listeners.input({ target: { closest: () => null } });
eq(bound.query, "gem", "typing elsewhere changes nothing");
listeners.click({ preventDefault() { throw new Error("not ours"); }, target: { closest: () => null } });
// Issue #152, #151: a row pressed takes the page where it says — the assembly the launch block showed, and its choice on the rack, are let go
// first (`leave`, main.js); the row picked pressed again lets the pick go as well, as a switch, also while it is framed because an assembly of its
// model is shown. Every press draws the page again; only a model picked has its texts read.
{
  const ls = {};
  const away = choice();
  let shown = "c22030", lefts = 0, draws = 0, reads = 0;
  const opens = []; // how many times the page was drawn when the path of the model picked was asked into the window
  away.bind({ addEventListener: (type, fn) => { ls[type] = fn; } }, {
    read: async () => { reads += 1; return { params: {} }; }, redraw: () => { draws += 1; },
    leave: () => { lefts += 1; shown = ""; }, opened: () => { opens.push(draws); } });
  const press = async (name) => {
    ls.click({ preventDefault() {}, target: { closest: (sel) => (sel === "[data-machine-model-choose]" ? { dataset: { machineModelChoose: name } } : null) } });
    await settled();
  };
  // Zeta framed because its assembly c22030 is shown (MachineBuild.inspect picked it, issue #152).
  away.pick("Zeta");
  await press("Zeta");
  eq([away.picked, lefts, draws, reads, shown], ["", 1, 1, 0, ""],
     "issue #151: the row framed because an assembly of its model is shown, pressed: the pick goes with the assembly and its choice — nothing is "
     + "picked, the page is drawn again (the path says no model is picked), nothing is read");
  await press("Zeta");
  eq([away.picked, lefts, draws, reads], ["Zeta", 2, 3, 1], "pressed once more: picked again, drawn for it and again with its texts read");
  shown = "c1a2b3c4d";
  await press("Alpha");
  eq([away.picked, lefts, draws, reads, shown], ["Alpha", 3, 4, 2, ""],
     "issue #152: another row while an assembly is shown: the assembly and its choice let go, the model picked, drawn, its texts read");
  await press("");
  eq([away.picked, lefts, draws, reads], ["Alpha", 3, 4, 2], "negative: a press that names no model lets nothing go, picks nothing and draws nothing");
  eq(opens, [2, 4], "issue #676: the path of a model picked is asked into the page's window once a press, after its drawing; negative: not when the pick is let go, "
     + "not when its texts are read and drawn, not for a press that names no model");
}
// Issue #152: the row of a model picked off the list comes into the list's sight after the drawing that draws it — the list's pane alone, never
// the page; once a pick, so the operator's own scroll stays; a row already in sight, hidden, or not drawn is not moved to.
{
  const { MachineDrag } = await import("../static/js/machine-plan.js");
  const pane = { scrollTop: 0, getBoundingClientRect: () => ({ top: 100, bottom: 500 }), querySelector: (sel) => (sel === ".machine-models-top" ? head : null) };
  // The list's head: at the list's top, going away with the rows as they scroll — or, on a window too low for the rack, standing over them.
  let sticky = false;
  const head = { getBoundingClientRect: () => (sticky ? { top: 100, bottom: 160 } : { top: 100 - pane.scrollTop, bottom: 160 - pane.scrollTop }) };
  // A row by where it lies with the list at its top; what the page reads of it moves with the pane's scroll. The page itself never moves.
  const at = (name, y, hidden = false) => ({ dataset: { machineModel: name }, hidden, closest: (sel) => (sel === MachineDrag.PANE ? pane : null),
    getBoundingClientRect: () => ({ top: y - pane.scrollTop, bottom: y + 30 - pane.scrollTop }), scrollIntoView: () => { throw new Error("the page moved"); } });
  const rows = [at("Alpha", 170), at("Gone", 900), at("Cosmos", 1400, true)];
  const root = { querySelectorAll: (sel) => (sel === "[data-machine-model]" ? rows : []) };
  const seen = choice();
  const nothing = [seen.mounted(root), pane.scrollTop];
  seen.pick("Gone");
  const far = [seen.mounted(root), pane.scrollTop];
  pane.scrollTop = 0;
  const again = [seen.mounted(root), pane.scrollTop];
  seen.pick("Alpha");
  const inSight = [seen.mounted(root), pane.scrollTop];
  seen.pick("Cosmos");
  const hidden = [seen.mounted(root), pane.scrollTop, seen.revealed];
  rows[2].hidden = false;
  const later = [seen.mounted(root), pane.scrollTop];
  seen.pick("Nowhere");
  const missing = [seen.mounted(root), pane.scrollTop];
  // Nothing picked between two picks of one model: the second is a pick of its own, and its row comes into sight again.
  seen.pick("Gone");
  seen.mounted(root);
  pane.scrollTop = 0;
  seen.drop();
  seen.mounted(root);
  seen.pick("Gone");
  const repicked = [seen.mounted(root), pane.scrollTop];
  eq([nothing, far, again, inSight, hidden, later, missing, repicked],
     [[false, 0], [true, 430], [false, 0], [false, 0], [false, 0, "Alpha"], [true, 930], [false, 930], [true, 430]],
     "issue #152: a model picked off the list — its row far under the list's edge comes up to the bottom of the list's pane, under the list's head; "
     + "negative: nothing picked moves nothing; the same pick again leaves the operator's scroll; a row in sight is not moved to; a hidden row is not "
     + "moved to, and is brought once it shows; a model with no row brings nothing and says no error; picked again after nothing was, it comes again");
  const headAway = choice(); headAway.pick("Alpha"); sticky = false; pane.scrollTop = 60;
  const awayHead = [headAway.mounted(root), pane.scrollTop];
  const headOver = choice(); headOver.pick("Alpha"); sticky = true; pane.scrollTop = 60;
  const overHead = [headOver.mounted(root), pane.scrollTop];
  eq([awayHead, overHead], [[false, 60], [true, 0]],
     "issue #152: on a window too low for the rack the list's head stands over its rows — a row under it is out of sight and comes out from under it; "
     + "negative: with the head gone up with the rows the same row is in sight, and nothing moves");
  pin(MachineDrag.PANE === ".machine-main" && MachinePanes.PANES.includes(MachineDrag.PANE),
      "issue #152: the pane the row is brought into sight in is the list's own, one whose scroll a drawing of the page keeps (MachinePanes)");
}

// A mark on a model with no cell (issue #180, the owner, 2026-11-23: «можно ставить несколько лайков и дизлайков и чтобы было бы видно «×2»»):
// a press moves the model's number, the box of buttons says how deep it is, and the controller is the one that counts the presses.
const pick = new MachinePick();
pick.know(new Map([["1", { model: "Has-Cell", rating: 3 }]]));
const rateBox = (presses) => {
  const count = { dataset: { tState: presses > 0 ? "like" : presses < 0 ? "dislike" : "", tScore: String(presses) },
                  hidden: Math.abs(presses) < 2, textContent: `×${Math.abs(presses)}` };
  const box = { count, buttons: [], querySelector: (sel) => (sel.includes("model-mark-count") ? count : null),
                closest: (sel) => (sel === ".model-mark-box" ? box : null) };
  box.querySelectorAll = () => box.buttons;
  return box;
};
const rateButton = (box, model, kind, pressed = false) => {
  const b = { dataset: { modelRateFor: model, modelRate: kind }, attrs: { "aria-pressed": String(pressed) }, on: new Set(),
              setAttribute(k, v) { this.attrs[k] = v; }, getAttribute(k) { return this.attrs[k]; }, closest: (sel) => (sel === ".model-mark-box" ? box : null) };
  b.classList = { toggle: (cls, on) => (on ? b.on.add(cls) : b.on.delete(cls)) };
  box.buttons.push(b);
  return b;
};
const noCellBox = rateBox(-3);
const like = rateButton(noCellBox, "Bare", "like"), dislike = rateButton(noCellBox, "Bare", "dislike", true);
const rateRoot = { querySelectorAll: () => [like, dislike] };
const saves = [], marks = [];
eq(await pick.rate(like, { root: rateRoot, save: async (m, k) => { saves.push([m, k]); return { rating: -2, ratings: { Bare: -2 } }; },
                           marked: (m, p) => marks.push([m, p]) }), true, "a model with no cell takes a press");
eq(saves, [["Bare", "like"]], "issue #180: the press is kept by its KIND — the controller counts the presses, a page that summed its own view would lose another page's press");
eq([like.attrs["aria-pressed"], dislike.attrs["aria-pressed"], noCellBox.count.dataset.tScore, noCellBox.count.textContent, marks],
   ["false", "true", "-2", "×2", [["Bare", -2]]], "both buttons and the number of presses say so at once, and the list hears the number");
eq(await pick.rate(dislike, { root: rateRoot, save: async () => ({ rating: -8, ratings: {} }) }), true, "pressed again");
eq([noCellBox.count.dataset.tScore, noCellBox.count.textContent, dislike.attrs["aria-pressed"]], ["-8", "×8", "true"],
   "issue #180: what the controller counted stands, not the sum the page drew before the answer");
const refused = [], heard = [];
eq(await pick.rate(like, { root: rateRoot, save: async () => { throw new Error("no"); }, notify: (m) => refused.push(m), marked: (m, p) => heard.push([m, p]) }),
   false, "refused");
eq([noCellBox.count.dataset.tScore, noCellBox.count.textContent, refused, heard], ["-8", "×8", ["no"], [["Bare", -7], ["Bare", -8]]],
   "refused: the number goes back to what stood, the reason is said, and the list hears both");
eq(await pick.rate({ dataset: {} }, { root: rateRoot }), false, "a button that names nothing does nothing");
const balanced = rateBox(1);
const bLike = rateButton(balanced, "Balanced", "like"), bDislike = rateButton(balanced, "Balanced", "dislike");
eq(await pick.rate(bDislike, { root: { querySelectorAll: () => [bLike, bDislike] }, save: async () => ({ rating: 0, ratings: {} }) }), true, "a press that balances the mark");
eq([balanced.count.hidden, balanced.count.dataset.tScore, bLike.attrs["aria-pressed"], bDislike.attrs["aria-pressed"]], [true, "0", "false", "false"],
   "нажатия уравнялись: оценки нет — ни одна кнопка не нажата, и числа нет (один знак говорит сам за себя)");
pick.know(new Map([["1", { model: "Has-Cell", rating: 3 }]]));
const cellBox = rateBox(3);
const hasCell = rateButton(cellBox, "Has-Cell", "dislike");
const hasSaves = [];
await pick.rate(hasCell, { root: { querySelectorAll: () => [hasCell] }, save: async (m, k) => { hasSaves.push(k); return { rating: 2, ratings: {} }; } });
eq([hasSaves, pick.cells.get("1").rating, cellBox.count.textContent], [["dislike"], 2, "×2"], "a model with a cell turns by the cell's number, as before");
// A press on the engine IDs of a row (issue #720): the list's own listener hands it to the marks' hands (model-fits.js FitHands) — «+» opens the
// picker of its row, a row of the picker sets a mark by the page's one reading, whose answer the list draws, and Escape shuts the picker; none
// of them picks the row's model. A viewer's press sends nothing.
{
  const turns = async () => { for (let i = 0; i < 8; i += 1) await new Promise((r) => setImmediate(r)); };
  const heard = {};
  let draws = 0, admin = true;
  const hands = choice();
  hands.bind({ addEventListener: (type, fn) => { heard[type] = fn; } }, { read: async () => ({ params: {} }), redraw: () => { draws += 1; }, admin: () => admin });
  const press = (sel, data) => heard.click({ preventDefault() {}, target: { dataset: data, closest(s) { return s === sel ? this : null; } } });
  press("[data-fit-add]", { fitAdd: "Cosmos" });
  const opened = [hands.fits.picker.model, hands.picked, draws];
  globalThis.__fetchCalls.length = 0;
  globalThis.__fetchReply["/api/model-fits"] = { ok: true, model: "Cosmos", engineId: "E2", fit: true, fits: { E2: { source: "manual", at: 1766188800 } } };
  press("[data-fit-set]", { fitSet: "E2", fitFor: "Cosmos", fitTo: "on" }); await turns();
  const set = [globalThis.__fetchCalls.map((c) => [c.method, c.path, JSON.parse(c.body)]), ModelFitsReading.PAGE.fits.Cosmos, hands.picked, draws];
  heard.keydown({ key: "Escape", target: { closest: () => null } });
  const shut = [hands.fits.picker.model, draws];
  admin = false; globalThis.__fetchCalls.length = 0;
  press("[data-fit-set]", { fitSet: "E2", fitFor: "Cosmos", fitTo: "off" }); await turns();
  eq([opened, set, shut, globalThis.__fetchCalls.length], [["Cosmos", "", 1],
     [[["POST", "/api/model-fits", { model: "Cosmos", engineId: "E2", fit: true }]], { E2: { source: "manual", at: 1766188800 } }, "", 2], ["", 3], 0],
     "«+» opens its row's picker, a row of it sets the mark and the list draws the answer, Escape shuts the picker — no row picked by any of them; "
     + "negative: a viewer's press sends nothing");
  delete globalThis.__fetchReply["/api/model-fits"];
  ModelFitsReading.PAGE.fits = FITS;
}

// A drawing of the page.
const caret = [];
const box = { matches: (sel) => sel === "[data-machine-models-find]", selectionStart: 2, selectionEnd: 3 };
const newBox = { focused: false, focus() { this.focused = true; }, setSelectionRange: (a, b) => caret.push(a, b) };
const paneEl = { scrollTop: 40 };
const root = { ownerDocument: { activeElement: box }, innerHTML: "", querySelector: (sel) => (sel === "[data-machine-models-find]" ? newBox : sel === ".machine-main" ? paneEl : null) };
MachinePanes.replace(root, "<new>");
eq([root.innerHTML, newBox.focused, caret, paneEl.scrollTop], ["<new>", true, [2, 3], 40], "typing survives a drawing: the box has the keyboard, the caret where it was");
const elsewhere = { ownerDocument: { activeElement: { matches: () => false } }, innerHTML: "", querySelector: (sel) => (sel === "[data-machine-head]" ? null : { focus() { throw new Error("took the keyboard"); }, scrollTop: 0 }) };
MachinePanes.replace(elsewhere, "<new>");
pass.push("the keyboard elsewhere stays there");
const noDoc = { innerHTML: "", querySelector: () => null };
MachinePanes.replace(noDoc, "<new>");
eq(noDoc.innerHTML, "<new>", "a root with no document still draws");
// The strip of the list's head (issue #115) is drawn anew with the page: the drawing puts it back where it was scrolled sideways, by its name.
{
  const strip = (key, left = 0) => ({ dataset: { uiStrip: key }, scrollLeft: left });
  const before = [strip("machine-models", 240), strip("idle")];
  const after = [strip("machine-models"), strip("idle"), strip("fresh")];
  let standing = before;
  const page = { querySelector: () => null, querySelectorAll: (sel) => (sel === "[data-ui-strip]" ? standing : []),
                 get innerHTML() { return ""; }, set innerHTML(_) { standing = after; } };
  MachinePanes.replace(page, "<new>");
  eq(after.map((s) => s.scrollLeft), [240, 0, 0],
     "issue #115: a drawing puts the strip of the list's head back where it was scrolled sideways, found by its name; negative: a strip never scrolled and a strip not there before stand at their start");
  eq([...MachinePanes.readStrips({ querySelectorAll: () => [strip("a", 12.5), strip("b")] })], [["a", 12.5], ["b", 0]],
     "where each strip stands, read by its name");
}

// On the page: the head draws inside «What lies where» — its lanes, its legend, then the block of the model picked — and under the map the list
// that picks it; the bench is no more.
const pageCells = new Map([["c22030", cell({ model: "Zeta-GGUF", launch: 'data-start-a="c22030"', playTitle: "go" })]]);
const pageNode = { id: "hotel", name: "hotel", servers: [{ cellId: "c22030", port: null, phase: "stopped", slotConfig: {} }] };
const headOf = (picked) => new MachineHead(pageNode, { cells: pageCells, choice: picked, library: { rows: ROWS, artifacts: ARTIFACTS, ratings: { "Zeta-GGUF": 2 }, engineRows: ENGINE_ROWS } }).html();
const headHtml = headOf(choice());
pin(headHtml.indexOf("data-machine-legend") > headHtml.indexOf("data-machine-map") && !headHtml.includes("machine-chosen") && headHtml.indexOf("data-machine-map") < headHtml.indexOf('data-t="machine-models"'),
    "the map with the list beside its lanes, then the list of models; negative (the owner's choice Б, 2026-11-08): no block of the model picked between them");
pin(!headHtml.includes('data-t="machine-map-group" data-t-id="picked-configs"'),
    "negative: with nothing picked the list beside the rack has no group of a model's stopped configurations (issue #22)");
pin(headHtml.includes('<span class="machine-models-hint">pick a model</span>'), "the list says what its rows are for: the picking");
pin(!headHtml.includes("machine-bench\"") && !headHtml.includes("machine-bench-card") && !headHtml.includes("machine-bench-slot"), "negative: no block of cells is drawn any more");
pin(headHtml.includes('data-machine-model="Zeta-GGUF"') && headHtml.includes('data-model-rate-for="Zeta-GGUF"'), "the row of the library's model, with its mark");
eq(fitChips(row(headHtml, "Zeta-GGUF")), ["Zeta-GGUF:E1 auto", "Zeta-GGUF:E2 manual"], "and the engine IDs its model is marked for (issue #720)");
// A pick names a group of the list beside the rack: the same head drawn for the model picked shows its cell that stands, its row opening with the
// buttons the builder gave that cell.
const pickedHead = headOf((() => { const c = choice(); c.pick("Zeta-GGUF"); return c; })());
pin(/data-t="machine-map-group" data-t-id="picked-configs"><span>Stopped assemblies · \d+<\/span><\/div>/.test(pickedHead)
    && /data-t="machine-map-config" data-t-id="[^"]+"[^>]*><span class="ui-lane-dot" aria-hidden="true"><\/span>(?:<span class="ui-legend-mark[^>]*>[^<]*<\/span>)?<strong class="ui-legend-name">Zeta-GGUF · /.test(pickedHead),
    "the list beside the rack shows the model picked's stopped assemblies as a group of their own, its caption alone and each row naming the model (issue #5, issue #22, issue #157)");
pin(!/class="ui-legend-cap"[^>]*><b>/.test(pickedHead), "negative (issue #157): no caption of the list names a model in its line");
pin(!pickedHead.includes('data-t="machine-model-start"') && !pickedHead.includes('data-t="machine-config-delete"'),
    "a cell's row, opened, is compact (issue #50, #68): its Start and its let-go are the cell window's at the bottom left, not the right list's");
pin(!pickedHead.includes("machine-pick-start") && !pickedHead.includes("data-machine-picks") && !pickedHead.includes("ui-band-sub\">stopped"), "negative: no strip under the rack: its words and buttons are the row's");
pin(!pickedHead.includes('data-machine-config-hash') && pickedHead.includes('data-machine-pick'),
    "the identity hash moved to the cell window too (issue #68); the row still picks its cell");
pin(typeof new MachineMap({}).benchHtml === "undefined" && typeof new MachineMap({}).benchCard === "undefined" && typeof MachineMap.ratingHtml === "undefined", "the bench's drawing is gone from the map; its rules stay");
eq(["benchVerdict", "benchSize", "bench"].map((rule) => typeof new MachineMap({})[rule]), ["function", "function", "function"], "those it read by");
eq(["benchJobs", "jobShown"].map((rule) => typeof new MachineMap({})[rule]), ["undefined", "undefined"],
   "negative (issue #103): the map counts no works of its cells any more — the pills count the list's models (MachineModels.works)");

// Issue #103: a model's work is the model's own — its files' words, the rule /models reads — not its cell's. On the owner's machine the LLM pill went
// 36 → 35 when a cell was deleted and back to 36 with a new one, «All 71» all along: the pills counted the machine's cells, and a model's row
// took its cells' words besides its own.
{
  const names = (ls) => Object.fromEntries(ls.map((l) => [l.name, l.shownJobs]));
  const counts = (m) => MachineModels.works(m.lines());
  // Zeta's two cells say a work its files do not (a voice put in front of it): the model's own work stays what its files say.
  const loud = new Map([...CELLS, ["c22030", cell({ model: "Zeta-GGUF", jobs: ["tts"], launch: "", stop: "" })], ["c1a2b3c4d", cell({ model: "Zeta-GGUF", jobs: ["voice-chat"], launch: "", stop: "" })]]);
  const withCells = list({ map: { ...MAP, cells: loud } });
  const noCells = list({ map: { ...MAP, node: { id: "hotel", servers: NODE.servers.filter((s) => !["c22030", "c1a2b3c4d"].includes(s.cellId)) } } });
  eq([names(withCells.lines())["Zeta-GGUF"], names(noCells.lines())["Zeta-GGUF"]], [["llm"], ["llm"]],
     "issue #103: a model whose cells say another work does what its files say — with its cells and with none; negative: no «speech → speech» or voice borrowed from a cell");
  eq(counts(withCells), counts(noCells), "the pills say the same whether the model's cells stand or not, and whatever they say of their own");
  eq(counts(noCells), [{ job: "llm", count: 5 }, { job: "asr", count: 1 }],
     "issue #103: the pills count models — five language models, one recognizer — the same with Zeta's two cells deleted: a cell gone moves no count");
  eq(counts(list()), counts(noCells), "and the same with them: two cells of one model count it once");
  // A model the library does not list is known by its cell alone; when its last cell goes, so does its row — and «All» with it, one picture.
  eq(names(list().lines())["Gone-GGUF"], ["llm"], "a model only its cell names does what its cell says: all there is of it");
  const quiet = list({ map: { ...MAP, cells: new Map([...CELLS, ["c5e1d7a90", cell({ model: "Gone-GGUF", runner: "custom", jobs: [], ctx: null })]]) } });
  const quietLine = quiet.lines().find((l) => l.name === "Gone-GGUF");
  eq(quietLine.shownJobs, [], "negative: a model nothing says anything of does no work anyone named — never a guessed chat");
  pin(MachineModels.jobHtml(quietLine) === '<span class="machine-model-job is-unknown" title="Neither the model&#39;s files nor its assemblies say what it does">not known</span>',
      "issue #103: its work is said «not known», in words and with why — never a blank column read as «nothing to say»");
  pin(MachineModels.jobHtml(list().lines().find((l) => l.name === "Zeta-GGUF")).includes('<span class="machine-model-job-one">⟦text⟧ LLM</span>')
      && !MachineModels.jobHtml(list().lines().find((l) => l.name === "Zeta-GGUF")).includes("is-unknown"),
      "negative: a work said is drawn as before, with no state of «unknown»");
  // The work shown: the chosen one while a model of the list does it.
  const ls = list().lines();
  eq([MachineModels.workShown(ls, "asr"), MachineModels.workShown(ls, "tts"), MachineModels.workShown(ls, "")], ["asr", "", ""],
     "a work chosen stands while a model of the list does it; negative: a work no model does, or none, narrows nothing");
  eq(MachineModels.works([{ shownJobs: ["voice-chat"] }, { shownJobs: ["llm", "voice-chat"] }, { shownJobs: [] }]),
     [{ job: "llm", count: 1 }, { job: "voice-chat", count: 2 }], "a model of two works counts in both; one of none counts in none; the vocabulary's order");
}
// The real map, its pills and what a stale work does there: the rule MachineModels.html asks.
const realMap = new MachineMap({ id: "h", servers: [{ cellId: "c1", port: null, phase: "stopped" }, { cellId: "c2", port: 22102, phase: "running" }] }, { cells: new Map([["c1", cell({ model: "A", jobs: ["llm"] })], ["c2", cell({ model: "B", jobs: ["asr"] })]]) });
eq([realMap.works({ phase: "stopped" }), realMap.works({ phase: "error" }), realMap.works({ phase: "reserved" }), realMap.works({ phase: "running" }), realMap.works({ phase: "warming" }), realMap.works({ phase: "broken" }), realMap.works({ phase: "starting" }), realMap.works({ phase: "downloading" }), realMap.works({ phase: "stopping" })],
   [false, false, false, true, true, true, true, true, true], "a cell works or is on its way: what opens a row; one that stands, failed or has no model does not");
// Selecting another cell inspects its own model, without moving the launch's model choice.
const inspectingChoice=choice();inspectingChoice.picked='Alpha-GGUF';
inspectingChoice.descriptions={'Alpha-GGUF':'WRONG MODEL','Zeta-GGUF':'Selected cell description'};
const inspectingBuild={inspected:'c22030',step:'params',picked:{engine:'llama-server',quant:'alpha.gguf',params:'draft'}};
const inspectingMap={...MAP,everyCell:()=>NODE.servers,benchLineHtml:s=>'<BENCH '+s.cellId+'>',whereOf:id=>'GPU 9 '+id,
  fit:()=>({verdict:'card',cards:[{index:'0',gb:17.6}],ramGb:0,needGb:17.6}),planWhere:()=>'GPU 0',ramUnweighed:()=>false,
  ramRoom:()=>({total:'60.5',free:'9.6'}),
  lastStopOf:s=>({since:()=>'<SINCE '+s.cellId+'>'})};
const inspecting=list({choice:inspectingChoice,build:inspectingBuild,map:inspectingMap});
{
  // Remark 7 of #737 as the operator reads it: the words of step "3 · Settings" of a Basalt build whose old field says parallel 1, batch 1024.
  const { LaunchPath } = await import("../static/js/launch-path.js");
  const BV = JSON.parse((await import("node:fs")).readFileSync(new URL("../contract/build_values.json", import.meta.url), "utf8"));
  const data = { groups: BV.groups, aliases: BV.aliases, unread: 0, roles: BV.aliases.filter((a) => a.role).map((a) => ({ id: a.role, holder: a.id })),
    engineIds: BV.engineIds.map((row) => ({ ...row, name: null, fromCommands: row.engine === "basalt" })) };
  const basalt = { cellId: "c22030", port: null, phase: "stopped", engineId: "E3", slotConfig: { RUNNER: "basalt", PARALLEL: "1", BATCH_SIZE: "1024" }, slotValues: { parallel: "2" } };
  const words = (server) => {
    const view = list({ choice: inspectingChoice, build: { ...inspectingBuild, aliasesRead: () => ({ data }) }, map: { ...inspectingMap, everyCell: () => [server] } }).inspection();
    return LaunchPath.nodeHtml(LaunchPath.NODES.find((node) => node.step === "params"), { nodes: { params: { words: view.facts.sets, done: true } }, shown: "params", open: true });
  };
  const said = words(basalt);
  pin(!said.includes("<strong") && !said.includes("batch") && !said.includes("parallel") && said.includes(`title="3 · ${en.machineBuildParams}"`),
      "#737 remark 7: step «3 · Settings» of a Basalt build is its title alone — no «parallel», no batch, no empty value and no tail in its hover");
  pin(words({ ...basalt, engineId: "E1", slotConfig: { ...basalt.slotConfig, RUNNER: "llama-server" }, slotValues: null }).includes("<strong>batch 1024</strong>"),
      "negative: a build of llama.cpp that stands on its fields says its batch");
}
{
  const { CellLabel } = await import("../static/js/cell-label.js");
  const previous = st.state;
  st.setState({runners:[]});
  const s = { ownLine: {modelField:"SOURCE"}, slotConfig:{SOURCE:"Qwen4-35B-A3B/vendor/UD-IQ4_XS/Qwen4-35B-A3B-UD-IQ4_XS-00001-of-00002.gguf", MODEL_FILE:"Wrong/a/Q/file"} };
  const read = () => new CellLabel({s, make:{_runner:"external",_scfg:s.slotConfig}, named:{}, life:{}, cellId:"saved"}).heldRef;
  eq([read()?.model(),read()?.quant()],["Qwen4-35B-A3B","UD-IQ4_XS"],"own line follows its saved field without a library row");
  s.slotConfig.SOURCE="Other/repo/Q8_0/b.gguf";
  eq([read()?.model(),read()?.quant()],["Other","Q8_0"],"poll updates the saved build");
  delete s.slotConfig.SOURCE;
  eq(read()?.model() || "", "", "no fallback to a different field");
  st.setState(previous);
}
const inspected=inspecting.inspection();
eq(inspected.name,'Zeta-GGUF','inspection names the cell model, independently of the builder model');
eq([inspected.line.name,inspected.server.slotConfig.PARALLEL],['Zeta-GGUF','3'],'issue #49: inspection carries the cell\'s own model line and saved config — what a released lock reads into the draft');
const { lastStop: inspectedStop, ...inspectedFacts } = inspected.facts;
eq(inspectedFacts,{quant:'Q4',sets:(await import("../static/js/build-values.js")).AliasCatalogReader.PAGE.unreadWords(),verdict:'fits c22030',bench:'<BENCH c22030>',
   where:'GPU 9 c22030',ramRoom:{total:'60.5',free:'9.6'},kind:'LLM',fileSize:'17.6–20.9 GiB',parts:null,requests:'',
   lack:null,lackWords:'',lackShort:'',code:null,codeWords:''},
   'what its nodes say of it: its quant, its settings, the map\'s word on a stopped one, the map\'s line of what it weighs, where it lies and the '
   + 'machine\'s RAM whole (issue #281), the model\'s kind and file size as the neighbouring steps say them, the requests it answers; nothing its library lacks (the board said none); '
   + 'its parts not known (issue #504): the registry here names no row of its engine, so no parts are made up');
eq(inspectedStop.since(),'<SINCE c22030>','issue #158: and when it last stopped, by the map\'s one rule of it (MachineMap.lastStopOf)');
// Issue #149: what the board said its library lacks of its model rides into its facts, in the words its Quant node and its power say.
{
  const lackMap=(lack)=>({...inspectingMap,cells:new Map([...inspectingMap.cells].map(([id,c])=>[id,id==='c22030'?{...c,lack}:c]))});
  const absent=list({choice:inspectingChoice,build:inspectingBuild,map:lackMap({state:'absent'})}).inspection().facts;
  const parts=list({choice:inspectingChoice,build:inspectingBuild,map:lackMap({state:'parts',found:1,parts:9})}).inspection().facts;
  eq([absent.lack,absent.lackWords,absent.lackShort,parts.lackWords,parts.lackShort],
     [{state:'absent'},'the library has no file of this model — fetch it on /hf first','not in the library',
      '1 of 9 parts in the library — fetch the rest on /hf first','1 of 9 parts'],
     'issue #149: a file the library does not hold, and one it holds only some parts of — each said in the words of the Quant step\'s verdict (issue #136)');
}
// Issue #167: what the board said of the model's own Python code rides into the same facts, with the words its power switch withholds a
// start by — the key the controller's refusal carries (rules::AppError::said), with the model named as this list names it.
{
  const trustRow = { paramCarriers: { 'trust-model-code': { fields: ['TRUST_REMOTE_CODE'] } }, roleFields: { 'trust-model-code': ['TRUST_REMOTE_CODE'] } };
  const codeMap = (code) => ({ ...inspectingMap, cells: new Map([...inspectingMap.cells].map(([id, c]) => [id, id === 'c22030' ? { ...c, code } : c])) });
  const saidBy = (code) => list({ choice: inspectingChoice, build: inspectingBuild, map: codeMap(code) }).inspection().facts;
  const trusted = saidBy(new ModelCode(true, trustRow, { TRUST_REMOTE_CODE: '1' }));
  const refused = saidBy(new ModelCode(true, trustRow, {}));
  const unknown = saidBy(new ModelCode(null, trustRow, {}));
  eq([trusted.codeWords, refused.codeWords, unknown.codeWords], ['',
      en.startCodeRefused.replace('{model}', 'Zeta-GGUF').replace('{field}', 'TRUST_REMOTE_CODE'), ''],
     'issue #167: a model that needs its own code and is trusted, and one nobody read, say nothing; the one that is not trusted says where the trust is, naming the cell\'s model');
  eq(refused.code.refused, true, 'and the verdict itself rides with the words, so the switch decides by it, not by a sentence');
}
const running=list({choice:inspectingChoice,build:{...inspectingBuild,inspected:'c1a2b3c4d'},map:inspectingMap}).inspection();
eq(running.facts.verdict,'GPU 9 c1a2b3c4d','one that holds memory says the lanes it lies on, as its row does');
pin(!('html' in inspected)&&!('description' in inspected),'negative (issue #104, stage 2): no window\'s facts or description are worked out for a saved assembly');
// The block drawn for the assembly shown, by a real builder: its Model node reads its own model's description, not the builder's model's.
{
  const realBuild=new MachineBuild();realBuild.inspect('c22030','model');
  const shownList=list({choice:inspectingChoice,build:realBuild,map:inspectingMap,runners:{rows:[],takes:()=>({ok:false})}});
  const shown=shownList.buildHtml();
  pin(shown.includes('data-t="machine-build" data-t-id="c22030" data-t-state="cell"')&&shown.includes('Selected cell description')&&!shown.includes('WRONG MODEL'),
      'the Model node of the assembly shown reads its own model\'s description');
  realBuild.inspect('c22030','place');
  const placed=shownList.buildHtml();
  pin(placed.includes('<CHOICE c22030>')&&placed.includes('<BENCH c22030>')&&!placed.includes('data-launch-workspace'),
      'its Place node: the map\'s plan line and the map\'s line of what it weighs; no window under the block');
  // A saved assembly's plan line keeps its Start or Restart — the way a working one is moved; the assembly being built starts by its Power.
  const asked=[];const spy={...inspectingMap,choiceHtml:(server,o)=>{asked.push([server.cellId,o?.start]);return '<CHOICE '+server.cellId+'>';}};
  list({choice:inspectingChoice,build:realBuild,map:spy,runners:{rows:[],takes:()=>({ok:false})}}).buildHtml();
  list({choice:inspectingChoice,build:new MachineBuild(),map:{...spy,launch:{cellId:'new'}},runners:{rows:[],takes:()=>({ok:false})}}).buildHtml();
  eq(asked,[['c22030',true],['new',false]],'the plan line of a saved assembly with its Start; negative: the draft\'s without it');
}
// The names of the machine's cache the builder is handed (issue #749): the files a build not made yet would start from without the library, by the one
// rule of a name (`cachedOn`, issue #170).
{
  const files=['Alpha-GGUF/x/Q4_0/a-Q4_0.gguf','Alpha-GGUF/x/Q4_0/mmproj-a.gguf'];
  const handed=(modelCache)=>{let said=null;const build=new MachineBuild();build.html=(line,host,more)=>{said=more.copies;return '';};
    list({choice:choice(),build,map:{...inspectingMap,node:{...inspectingMap.node,modelCache}},runners:{rows:[],takes:()=>({ok:false})}}).buildHtml();return said;};
  eq([handed({keep:2,copies:{files}}),handed({keep:2,copies:{files},off:true}),handed({keep:2,copies:{files,more:true}}),handed({keep:2,copies:{files:[]}}),handed({keep:2}),handed(undefined)],[files,[],[],[],[],[]],
     'every name of the cache; negative: a machine that keeps no copies, one that did not name them all, one that holds none or says nothing');
}
eq(inspectingChoice.picked,'Alpha-GGUF','inspection does not change the model selected for building');
eq(inspectingBuild.picked.params,'draft','inspection does not discard the active draft');
// The live patch: the block a part at a time, and nothing under it — the window a saved assembly had is its block now.
{
const patched=[];inspecting.patchBuild=(root,bind)=>{patched.push([root,bind]);};
const asked=[];const liveRoot={querySelector:(sel)=>{asked.push(sel);return null;}};
const bindActions=()=>{};
new MachineHeadLive().workspace(liveRoot,{models:()=>inspecting,build:{mounted(){}}},bindActions);
eq([patched.length,patched[0][0]===liveRoot,patched[0][1]===bindActions,asked],[1,true,true,[]],
   'issue #104, stage 2: the live patch writes the launch block a part at a time and looks for no window under it');
eq(inspectingBuild.picked.params,'draft','live inspection keeps the draft intact');
}
''' + emit("{ pass: pass.length }")


def check_words():
    missing = []
    for lang in LANGS:
        text = (ROOT / "static" / "js" / "i18n" / f"{lang}.js").read_text(encoding="utf-8")
        missing.extend(f"{lang}.{key}" for key in KEYS if f"  {key}: " not in text)
        missing.extend(f"{lang}.{key} still here" for key in GONE_KEYS if f"  {key}: " in text)
    if missing:
        print("  FAIL words:", missing)
        raise SystemExit(1)
    print(f"  ok  the words of the block and of the list are in all {len(LANGS)} languages, the bench's in none")


def check_wiring():
    nodes = BoardSource.text()
    render = (ROOT / "static/js/topology-render.js").read_text(encoding="utf-8")
    main = (ROOT / "static/js/main.js").read_text(encoding="utf-8")
    for text, needle, why in ((nodes, "library: { rows: state.models, artifacts: state.artifacts, ratings: topology?.modelRatings, engineRows: MACHINE_MODELS.engineRows }", "the head is given the library, the marks and the registry rows the engine IDs are named by (issue #720)"),
                              (nodes, 'quant: heldRef ? heldRef.quant() : ""', "the builder says which build a cell runs"),
                              (nodes, 'listed: heldRef ? heldRef.listed() : ""', "and what the list calls its model, from the library's row and nothing else"),
                              (nodes, 'const heldRef = libraryRef || (vllmArt && BoardEngines.isVllm(_runner) ? new LibraryPath(vllmArt.path) : null)', "a vLLM cell's model through the library's row"),
                              (nodes, '|| (named.vllmFile ? new LibraryPath(named.vllmFile.path) : null)', "a vLLM GGUF file through the models list's row (issue #3)"),
                              (render, "MACHINE_MODELS.readOnce();", "a machine's page reads the makers' texts"),
                              (render, "MACHINE_BUILD.mounted(document);\n    // The row of a model picked off the list — an assembly pressed on the rack, a link — in the list's sight, its pane alone (issue #152).\n    MACHINE_MODELS.mounted(document);",
                               "issue #152: after every drawing of a machine's page the row of a model picked off the list comes into the list's sight"),
                              (main, 'MACHINE_MODELS.bind(document, { read: () => api("/api/model-notes"), redraw: renderTopology', "the listeners are bound"),
                              (main, 'if (field !== "engineNote") return api("/api/model-notes", { method: "POST", body: { model, field, note } });',
                               "issue #186: a text of the model picked is written by the one endpoint every page writes it with, on the machine's page too"),
                              (main, 'return MACHINE_BUILD.writeEngineNote(model, note, api);',
                               "issue #279: the engine's note is written by the catalog's one endpoint; what is asked and what an entry says is test_js_engine_step.py's (#748, #772)"),
                              (main, "notify: toast,\n                                  leave:", "and what came of that write is said in the page's own word"),
                              (main, "marked: (model, presses) => MACHINE_MODELS.marked(document, model, presses)", "the list hears how deep a mark is (issue #180)"),
                              (main, "save: async (model, kind) => {\n                                  const res = await api(\"/api/model-rating\", { method: \"POST\", body: { model, rating: kind } });",
                               "issue #180: a press is sent by its kind, because the controller counts the presses of a model"),
                              (main, 'MACHINE_MODELS.bind(document, { read: () => api("/api/model-notes"), redraw: renderTopology, admin: () => ui.accountRole === "admin",',
                               "a mark of an engine ID in the list is an admin's word (issue #720)"),
                              (main, 'document.addEventListener("visibilitychange", () => {\n    if (document.hidden || !BOARD_VIEW.isMachine) return;\n    MACHINE_MODELS.readTexts();',
                               "a machine's page come back into view reads the marks again, as /hf does"),
                              (main, 'if (MACHINE_BUILD.read === "failed") MACHINE_BUILD.readOnce(true);\n  });',
                               "and what the launch block could not read of the engines (issue #772): no drawing asks for it a second time"),
                              (main, 'MACHINE_PICK.bind(document, { redraw: renderTopology, notify: toast, openChart: openChartModal,',
                               "a choice of a cell is the map's own listener: the model follows the assembly shown through the builder (MachineBuild.inspect, issue #152)")):
        if needle not in text:
            print(f"  FAIL {why}: {needle}")
            raise SystemExit(1)
    print("  ok  the page draws the block and the list, reads its texts and binds its listeners")


def check_one_source():
    """The marks of the work have one home: a copy of one in the list, or a bench's rule left in the stylesheet, would read the same until it did not."""
    jobs = (ROOT / "static/js/model-jobs.js").read_text(encoding="utf-8")
    marks = re.findall(r'job: "[^"]+", mark: "([a-z-]+)"', jobs)
    copies = [mark for mark in marks for name in ("machine-models.js", "machine-head.js") if f'CaravanIcon.html("{mark}")' in (ROOT / "static/js" / name).read_text(encoding="utf-8")]
    if len(set(marks)) != 8 or copies:
        print(f"  FAIL a work's mark written outside model-jobs.js: {copies} (marks read: {len(marks)})")
        raise SystemExit(1)
    print("  ok  the marks of the work have one home")
    css = (ROOT / "static/css/machine.css").read_text(encoding="utf-8")
    left = sorted(set(re.findall(r"\.(machine-bench-(?!fit|size)[\w-]+)", css)))
    if left:
        print(f"  FAIL the bench's rules are still in machine.css: {left}")
        raise SystemExit(1)
    print("  ok  no rule of the bench's card is left; its size and verdict's stay")


def check_look():
    """What the drawing cannot say of itself: the rows stay even, its head stays over it on a low window, no rule of a default cell's row is left, and
    none of the block of the model picked, which left the page with the owner's choice Б of 2026-11-08."""
    css = (ROOT / "static/css/machine.css").read_text(encoding="utf-8")
    base = (ROOT / "static/css/base.css").read_text(encoding="utf-8")
    # The table of issue #92: one template for the heads and the rows, its tracks as many as the columns machine-models.js draws, in their order.
    template = re.search(r"\.machine-models-heads, \.machine-model\s*\{[^}]*--machine-models-cols:\s*([^;]+);[^}]*grid-template-columns:\s*var\(--machine-models-cols\)", css)
    narrow = re.search(r"@container models \(max-width: (\d+)px\)\s*\{\s*\.machine-models-heads, \.machine-model\s*\{\s*--machine-models-cols:\s*([^;]+);\s*\}([^@]*)", css)
    phone = re.search(r"@container models \(max-width: (\d+)px\)\s*\{\s*\.machine-models-heads, \.machine-model\s*\{\s*--machine-models-cols:\s*([^;]+);([^@]*)", css[css.index("@container models (max-width: 719px)") + 1:]) if "@container models (max-width: 719px)" in css else None
    table = re.search(r"static COLUMNS = \[(.*?)\n  \];", (ROOT / "static/js/machine-models.js").read_text(encoding="utf-8"), re.S)
    ids = re.findall(r'\{ id: "([a-z]+)"', table.group(1)) if table else []
    tracks = re.findall(r"minmax\([^)]*\)|\d+px", template.group(1)) if template else []
    # The rule that hid a row's own Start behind a plan's went with the last Start of a cell's own (issue #87: the cell window's), which the
    # power switch is now: a rule for a hook nothing draws would only stand in a reader's way.
    if "machine-picks" in css or "machine-model-start" in css:
        print("  FAIL the strip's rules are back, or a rule names machine-model-start, which nothing draws since issue #87")
        raise SystemExit(1)
    sticky = re.search(r"\.machine-models-top\s*\{([^}]*)\}", css)
    for cond, why in ((ids == ["name", "job", "engines", "context", "size", "rating"], "issue #92: the columns machine-models.js draws, in their order (MachineModels.COLUMNS); the ⟦models⟧ column is gone (issue #260)"),
                      (template and re.fullmatch(r"minmax\(160px, 1fr\) minmax\(0, \d+px\) \d+px \d+px \d+px \d+px", template.group(1)) and len(tracks) == len(ids),
                       "issue #92: the heads and the rows on one template, a track a column; every column but the name's has its width and the name takes the rest "
                       "(160 px at least), the work's column gives way first: rows with marks or without stand even under their heads"),
                      (narrow and re.fullmatch(r"minmax\(0, 1fr\) \d+px \d+px \d+px \d+px", narrow.group(2)) and int(narrow.group(1)) < 760
                       and re.search(r'\.machine-models-sort\[data-machine-models-sort="job"\]\s*\{\s*display:\s*none;', narrow.group(3))
                       and re.search(r"\.machine-model-job\s*\{\s*grid-column:\s*1;\s*grid-row:\s*2;", narrow.group(3)),
                       "issue #92: a narrow list (the page between 1101 and ~1440 px) puts the work under the name, its column and head gone: one track fewer"),
                      (phone and int(phone.group(1)) == 479 and re.fullmatch(r"minmax\(0, 1fr\) \d+px \d+px", phone.group(2))
                       and re.search(r'\.machine-models-sort\[data-machine-models-sort="engines"\], \.machine-models-sort\[data-machine-models-sort="rating"\]\s*\{\s*display:\s*none;', phone.group(3))
                       and re.search(r"\.machine-model-fits\s*\{\s*grid-column:\s*1;\s*grid-row:\s*3;", phone.group(3))
                       and re.search(r"\.machine-model-rate\s*\{\s*grid-column:\s*1;\s*grid-row:\s*4;", phone.group(3)),
                       "issue #280: a phone's list (container 479 px and less) folds to the name, the context and the size — the engines and the marks under the name, "
                       "their heads gone, so the page does not scroll sideways (it did: 374 px of tracks in a 330 px box, the page 404 px at a 390 px window; "
                       "the tracks' width fit is pinned in test_pages_fit_phone_css.py)"),
                      (phone and re.search(r"\.machine-models-head\s*\{\s*display:\s*grid;\s*grid-template-columns:\s*auto minmax\(0, 1fr\);", phone.group(3))
                       and re.search(r"\.machine-models-title\s*\{\s*grid-column:\s*1;\s*grid-row:\s*1;", phone.group(3))
                       and re.search(r"\.machine-models-find\s*\{\s*grid-column:\s*2;\s*grid-row:\s*1;", phone.group(3))
                       and re.search(r"\.machine-models-strip\s*\{\s*grid-column:\s*1 / -1;\s*grid-row:\s*2;", phone.group(3)),
                       "negative (issue #280): the phone's head is no one row — the title and the search share the first, the filters' strip takes the whole second; "
                       "the one row of issue #115 squeezed the strip to 66 px between them, and the pills scrolled in a window narrower than one pill"),
                      (re.search(r"\.machine-model\[hidden\]\s*\{\s*display:\s*none;\s*\}", css), "a row the list hides stays hidden although the row is a grid of its own"),
                      (bool(tracks) and tracks[-1].endswith("px") and int(tracks[-1][:-2]) >= 74,
                       "issue #180: the rating's column holds the two buttons and the number of presses beside them (24 + 2 + 24 px, a gap and ×N), "
                       "so a deep mark is not cut off and no row grows under a press"),
                      (not re.search(r"\.machine-model-rate\s*\{[^}]*display:\s*inline-flex", css)
                       and re.search(r"\.model-mark-box\s*\{[^}]*display:\s*inline-flex[^}]*gap:", base),
                       "issue #180: the box of the two buttons and their number is drawn once for every page (base.css .model-mark-box); "
                       "machine.css keeps only where the box stands in its column"),
                      (re.search(r"\.model-mark-count\[hidden\]\s*\{\s*display:\s*none;\s*\}", base),
                       "issue #180: a mark with nothing to count — no presses, or a single one the glyph already says — keeps its number out of sight, "
                       "and the row is measured with the place it will come back to"),
                      (not re.search(r"data-machine-model-(likes|dislikes)\b", (ROOT / "static/js/machine-models.js").read_text(encoding="utf-8"))
                       and "model-like-count" not in base and "model-dislike-count" not in base,
                       "negative (issue #180): no tally of likes and a tally of dislikes apart: a model carries ONE number, and a row wears it once"),
                      (re.search(r"\.machine-models\s*\{\s*container:\s*models / inline-size;\s*\}", css), "the list is the container its narrow layout is measured by"),
                      (not re.search(r"\.machine-model-stopped|\.machine-model-end\b", css), "negative (issue #260): no rule of the box column is left — no .machine-model-stopped and no .machine-model-end"),
                      (not re.search(r"\.machine-model-cells", css), "negative (issue #6): no rule of the per-cell boxes is left"),
                      (not re.search(r"\.machine-model-engine-row|\.machine-model-row\b", css), "negative (issue #92): no strip of engines under a row and no inner row: the engines are a column of the row (issue #23)"),
                      (not re.search(r"\.machine-model-choose\s*\{[^}]*grid-template-columns", css), "negative (issue #92): the press of a row is its name, not a grid of the parts: they are the row's own columns"),
                      (re.search(r"\.machine-map \.ui-legend-row\[data-machine-pick\][^{]*\{ touch-action: pan-y; \}", css), "a finger on a row of the list beside the rack scrolls the page or drags the row"),
                      ('data-t-state="default"' not in css and "--ui-stated" not in (ROOT / "static/css/ui.css").read_text(encoding="utf-8") + css,
                       "negative: no rule of a default cell's row is left, and no token of its background"),
                      (sticky and "position: sticky" in sticky.group(1), "the list's head stays while its rows scroll on a low window"),
                      (not re.search(r"\.machine-chosen|\.machine-model-launch|\.machine-models-rest|\.machine-model-port", css), "negative: no rule of the block of the model picked is left"),
                      (".machine-model-said" not in css, "no prose box under a selected model row: it is in the shared workspace"),
                      (not re.search(r"\.machine-model-more|\.machine-model\.is-open", css), "negative: no rule of an opened row of the list of models: a row there is a press and nothing else; the rows that open are beside the rack")):
        if not cond:
            print(f"  FAIL {why}")
            raise SystemExit(1)
        print(f"  ok  {why}")
    # Issue #90: the work, the window and the size wrap to a second line rather than be cut — read by value, rule by rule.
    rules = {}
    for selector, declarations in CssRules.rules(CssRules.split(css)[0]):
        rules.setdefault(selector, {}).update(declarations)
    for column in (".machine-model-job", ".machine-model-sizes", ".machine-model-context"):
        said = rules.get(column, {})
        cond = (said.get("-webkit-line-clamp") == "2" and said.get("display") == "-webkit-box" and said.get("overflow") == "hidden"
                and said.get("white-space") != "nowrap" and "text-overflow" not in said)
        if not cond:
            print(f"  FAIL issue #90: {column} wraps to two lines at most and cuts nothing with an ellipsis (got {said})")
            raise SystemExit(1)
    if rules.get(".machine-model-job-one", {}).get("display") != "inline-block":
        print("  FAIL issue #90: a work is a box of its own, so the column breaks between works and not inside one")
        raise SystemExit(1)
    print("  ok  issue #90: the work, the window and the size wrap to two lines rather than be cut; a work breaks only between works")
    # The one row of issue #115 is the head AT REST: a phone's head folds into two rows of its own (issue #280, pinned in check_look),
    # so its grid must not read as the rest's rule — the rest is the sheet without its @media AND its @container blocks.
    head_rules = {}
    for selector, declarations in CssRules.rules(CssRules.split(CssRules.split(css)[0], at="container")[0]):
        head_rules.setdefault(selector, {}).update(declarations)
    for cond, why in head_row_claims(head_rules):
        if not cond:
            print(f"  FAIL {why}")
            raise SystemExit(1)
        print(f"  ok  {why}")


def head_row_claims(rules):
    """Issue #115 (the owner, 2026-11-15: «это давай в одну строку, а не в 3. Пусть прокрутка будет»): the head of the list is one row in
    every language. Nothing in it wraps, so it is one height whatever the words; the strip between the title and the box of words takes the
    room they leave and scrolls the rest (ui.css .ui-strip, pinned in test_js_ui_parts.py); the title and the box keep their places, so the
    box never scrolls away. `rules` is machine.css at rest — outside its @media and its @container blocks — by selector: the one row is
    the desktop's, a phone's head folds into two rows of its own (issue #280, pinned in check_look). Measured on the stand at 1956, 1600 and 1280 px in all six languages:
    the head 24 px and the list's top 65 px everywhere, where it was 93–149 px (changelog.d/2026-11-15-models-head-one-row.md)."""
    said = lambda selector: rules.get(selector, {})  # noqa: E731
    head, strip, find = said(".machine-models-head"), said(".machine-models-strip"), said(".machine-models-find")
    return (
        (head.get("display") == "flex" and head.get("flex-wrap") == "nowrap" and head.get("min-width") == "0",
         "issue #115: the head is one row that never wraps, and nothing in it pushes the page sideways"),
        (strip.get("flex") == "1 1 0", "issue #115: the strip takes the room the title and the box of words leave, and scrolls the rest"),
        (said(".machine-models-title").get("flex") == "none" and said(".machine-models-title").get("white-space") == "nowrap",
         "issue #115: the title keeps its place and its one line at the row's start"),
        (find.get("flex") == "0 1 200px" and find.get("min-width") == "120px" and "margin-left" not in find and "max-width" not in find,
         "issue #115: the box of words keeps its 200 px at the row's end, 120 px at the least, after the strip that takes the rest"),
        (said(".machine-models-filters").get("flex-wrap") == "nowrap" and said(".machine-models-jobs").get("flex-wrap") == "nowrap",
         "issue #115: neither the filters nor the pills of work wrap"),
        (said(".machine-models .ui-pill").get("white-space") == "nowrap" and said(".machine-models .ui-pill").get("flex") == "none",
         "issue #115: a pill's words never wrap and a pill never shrinks, so every pill is one line high in every language"),
        (said(".machine-models-hint").get("white-space") == "nowrap", "issue #115: the hint keeps one line"),
        (not [selector for selector, values in rules.items() if selector.startswith(".machine-models") and values.get("flex-wrap") == "wrap"],
         "negative (issue #115): no part of the list's head wraps any more — the pills of work took two rows of their own under it"),
    )


def check_empty_room():
    """Issue #86 (variant В): with no model picked the three steps of a launch fill the room that keeps the page from jumping when a model is
    picked (the owner, 2026-11-14) — three columns, the whole height, never a room of their own size. Since issue #104 that room is the launch
    block's stage, one height in every state (`--stage-height`, test_machine_page_fit_css.py); the window that stood under the block is gone."""
    rules = {}
    for selector, declarations in CssRules.rules(CssRules.split((ROOT / "static/css/launch-settings.css").read_text(encoding="utf-8"))[0]):
        rules.setdefault(selector, {}).update(declarations)
    room, how = rules.get(".launch-workspace", {}), rules.get(".launch-workspace-how", {})
    for cond, why in ((not room, "no room of its own under the block: the steps stand in the launch block's stage, one height with a model picked and without one"),
                      (how.get("height") == "100%" and how.get("display") == "grid" and how.get("grid-template-columns") == "repeat(3, minmax(0, 1fr))",
                       "the three steps fill the room: three equal columns, its whole height"),
                      ("dashed" in rules.get(".launch-workspace-how-step", {}).get("border", ""), "each step a dashed box: what to do, not a thing to press")):
        if not cond:
            print(f"  FAIL issue #86: {why} (got {room}, {how})")
            raise SystemExit(1)
        print(f"  ok  issue #86: {why}")


def main():
    check_words()
    check_wiring()
    check_one_source()
    check_look()
    check_empty_room()
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_machine_models.tmp.mjs"
    probe.write_text(PROBE)
    try:
        harness = ROOT / "scripts" / "_js_harness.mjs"
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=90)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    if result.returncode:
        raise SystemExit(result.returncode)
    print("machine models: ok, " + json.loads(result.stdout.strip().splitlines()[-1])["pass"].__str__() + " pins")


if __name__ == "__main__":
    main()
