#!/usr/bin/env python3
"""Actual cell-memory.js: the two badges of the memory a cell holds, RAM and GPU, on its line and on its card (1.3.583).

The owner, 2026-10-18, looking at the thin rows of a machine's cells, where only the video memory a cell holds was written: "for each model show
two badges, how much it holds in RAM and how much on the GPU, as separate badges, even if one of them is not occupied".

Four things a badge can say, and they look different — what the cell HOLDS now, what it is EXPECTED to hold when it runs, that it holds NOTHING,
and that the caravan is NOT TOLD. Since #183 a running cell wears a third chip too: what its own memory scope holds — its charge — against the
ceilings that scope was given, amber while the charge is over the soft one: above it the kernel takes the cell's pages back while it works, and a
42.4 GiB Basalt cell under a 42.3 GiB ceiling ran twenty to fifty times slower for an evening, silently. What a squeeze is is decided once, in
`scopeOf`; the card, the window, the machine's warning line and the row of running cells only show that one answer. Pinned, by value, each with its negative: the figure's words (one place of gigabytes, "0" for nothing, "<0.1G"
for a sliver); a running cell's two measured badges; a figure the scout (RAM, from 2.35) or the machine's cards (GPU) did not tell, drawn as a dash
and never as a zero; a zero that was measured, drawn plain; a cell that is not running — its estimate where the card knows one (the runner's own
measured figure, else the model file's size; on the CPU the file is RAM, and the GPU holds none), a dash where it does not; a port with no model yet
saying nothing; an engine cell's own tip; garbage in (booleans, text, negatives) treated as not told; the classes and hooks; the words in all 20 languages;
and the wiring: the card builds both badges once, from the class, and keeps no copy of the old single chip.

#183: a cell that runs wears a third chip — what its own memory scope holds (its charge) against the ceilings the scope was given, and it turns
amber while the charge is over the soft ceiling: above it the kernel takes the cell's pages back while it works, and a 42.4 GiB cell under a
42.3 GiB ceiling ran twenty to fifty times slower for an evening. What a squeeze is is decided once, in `scopeOf` — the card, the cell's window,
the machine's warning line and the row of running cells only show that one answer. The chip is drawn for every running cell, so the live patch
carries the squeeze coming and going while the card stands.

#204 (the owner: «кроме текущей подписи пиши там "что это значит"»): digits alone say neither what a squeeze does to the build nor what to do
about it, so the squeeze is said in words beside its figures — `squeezeMeans` (what the kernel takes back, and why that costs a build) and
`squeezeFix` (the three moves the board has), composed by `squeezeLine` for the places with room. Every one of them answers "" while the cell
is not squeezed: nothing is explained in advance. They are asked for nowhere but in cell-memory.js, and the four places that show a squeeze —
the machine's warning line and the board's badge (`squeezeLine`), the row of «Running» and the ⚠ of a folded line (the short `squeezeMeans` in
their hover), the chip in the window's «worth knowing» (its tip) — are pinned to read them from the class, not to write sentences of their own.

The live patch (2026-11-07: a voice cell's badge said "GPU 0.3G" for minutes while it held 2.4): the report read once for the builder and the patch
(`cards`, `measured` — nothing filled in where nothing is told), a card's figure in the window ("2.4 GB", the dash for none), the facts of the Power step
(issue #676: what it holds, with its ceiling), and `patch` — it writes a drawing again from the next report, writes nothing when nothing moved, and nothing for a memory no process
holds or a port with no model. The patch over the real board is pinned in test_js_cell_memory_live.py.

The module is loaded FOR REAL with utils.js; i18n (English words) is a stand-in.

Run: python3 scripts/test_js_cell_memory.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402
from _node import find_node, probe_args  # noqa: E402
from _board_source import BoardSource  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
LANGS = sorted(p.stem for p in (ROOT / "static" / "js" / "i18n").glob("*.js"))
KEYS = ["cellRamTitle", "cellMemUnknownTitle", "cellRamEstChipTitle", "cellMemIdleTitle", "cellMemLoadingTitle",
        # #676: the words of the two facts of the Power step's row.
        "cwTileGpu", "cwFactOf", "cwMemHeld", "cwMemNone", "cwMemUnknown",
        # #183: the words of the charge against its ceilings — the chip, the window's tile, the machine's warning line, the row of running cells.
        "cwScopeNone", "cellMemLimitUnknown", "cellMemLimitOldScout", "cellMemLimitMac", "cellMemLimitNone", "cellMemLimitTip", "cellMemSqueezedTip", "cellMemLimitHard", "cellMemLimitCrossings",
        "cellMemLimitStall", "cwScopeRoom", "cwScopeSqueezed", "cwScopeRoomOperator", "cwScopeSqueezedOperator", "cwScopeSqueezedMeans", "cwScopeSqueezedFix",
        "cwScopeStallSeconds", "cwScopeStallMinutes", "cwScopeStallHours", "machineDoingSqueezed"]

PROBE = r'''
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import assert from "node:assert/strict";
const en = (await import("../static/js/i18n/en.js")).default;
const { Counting } = await import("../static/js/i18n-data.js");
// How the board says a string (i18n-data.js `translate`): a count first, in the plural form of the language the string is
// written in, then its placeholders. The stub and the pins below say it the same way, so a counted word is pinned as the
// operator reads it — «1 second», «5 seconds» (Counting, issue #135).
const say = (key, vars = {}) => {
  let text = String(en[key] ?? `?${key}`);
  text = Counting.written("en", text, vars);
  for (const [name, value] of Object.entries(vars)) text = text.replaceAll(`{${name}}`, value);
  return text;
};
globalThis.__stubReturns = { "i18n.t": say };
const { CellMemory } = await import("../static/js/cell-memory.js");
const { StageParts } = await import("../static/js/stage-parts.js");
const { Page } = await import("./_js_dom.mjs");
const pass = [];
const eq = (got, want, why) => { assert.deepEqual(got, want, why + ` (got ${JSON.stringify(got)})`); pass.push(why); };
const GB = 2 ** 30;
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
// [which, class, state, text] of each badge
const badges = (html) => [...html.matchAll(/<span class="mbadge mbadge-([\w-]+)" data-t="cell-(ram|gpu)" data-t-state="(\w+)" title="([^"]*)">([^<]*)<\/span>/g)].map((x) => [x[2], x[1], x[3], x[5]]);
const titles = (html) => [...html.matchAll(/ title="([^"]*)"/g)].map((x) => x[1]);
// [class, state, tip, text] of the memory-ceiling chip (#183): every running cell wears one, however near its ceiling is.
const scope = (html) => { const m = html.replace("⟦limit⟧ <span>", "⟦limit⟧ ").match(/<span class="([^"]*)" data-t="cell-mem-limit" data-t-state="(\w+)" title="([^"]*)">([^<]*)<\/span>/); return m && m.slice(1); };
// the English words the i18n stub fills, so a tip can be pinned by its own text
const w = say;
const of = (f) => CellMemory.of(f).html();

// ── the figure ──
eq([0, 0.5 * GB, 0.04 * GB, 0.05 * GB, 31 * GB, 63.4 * GB, 1536 * GB].map((b) => CellMemory.gb(b)), ["0", "0.5G", "<0.1G", "0.1G", "31.0G", "63.4G", "1536.0G"],
   "a size says gigabytes with one place, \"0\" for nothing and \"<0.1G\" for what one place would round to nothing — the unit the board prints (GiB)");
eq([-1, NaN, "x", null, undefined, Infinity].map((b) => CellMemory.gb(b)), ["", "", "", "", "", ""], "negative: a size that is negative, not a number, or missing says nothing — never \"0\" or \"NaN\"");

// ── which phases hold memory: one list for the card's badges and the machine's map (machine-head.js) ──
eq(["running", "warming", "broken", "stopped", "reserved", "error", "downloading", "", null, undefined].map((p) => CellMemory.holds(p)),
   [true, true, true, false, false, false, false, false, false, false],
   "a process holds memory while it runs, warms up or is broken; negative: stopped, reserved, failed, still copying its model, or no phase at all — holds none");

// ── a cell that runs: two measured badges ──
eq(badges(of({ live: true, gpuKnown: true, ramBytes: 4.2 * GB, vramBytes: 31 * GB })),
   [["ram", "ram", "held", "RAM 4.2G"], ["gpu", "vram", "held", "GPU 31.0G"]],
   "a running cell: what its processes hold in RAM, then what they hold on the cards — two separate badges, RAM first, solid (held)");
eq(titles(of({ live: true, gpuKnown: true, ramBytes: 4.2 * GB, vramBytes: 31 * GB, split: "GPU1: 31.0 GiB" })).map((t) => t.replace(/&#39;/g, "'")),
   [en.cellRamTitle, `${en.vramChipTitle} — GPU1: 31.0 GiB`, en.cellMemLimitUnknown],
   "the tips: the RAM badge says it is the resident size and what it counts; the GPU badge keeps its old words and the split by card; the chip of the charge says it is not told (#183)");
eq(badges(of({ live: true, gpuKnown: true, ramBytes: 13 * GB, vramBytes: 0 })),
   [["ram", "ram", "held", "RAM 13.0G"], ["gpu", "mem-zero", "none", "GPU 0"]],
   "a running cell on the CPU on a machine whose cards were read: the GPU badge is there, and it says 0 — plain, not green (nothing held there)");
eq(badges(of({ live: true, gpuKnown: true, ramBytes: 0.3 * GB, vramBytes: 12 * GB })).map((b) => b[3]), ["RAM 0.3G", "GPU 12.0G"],
   "a cell that sits on the card holds little RAM — and the RAM badge still says it (0.3G), not nothing");

// ── not told is not zero ──
eq(badges(of({ live: true, gpuKnown: true, ramBytes: null, vramBytes: 31 * GB })),
   [["ram", "mem-unknown", "unknown", "RAM —"], ["gpu", "vram", "held", "GPU 31.0G"]],
   "negative: a scout older than 2.35 does not say the RAM of a cell — a dash (muted, dashed), never a 0 that would say the cell holds none; the GPU badge is unaffected");
eq(badges(of({ live: true, gpuKnown: false, ramBytes: 2 * GB, vramBytes: 0 })),
   [["ram", "ram", "held", "RAM 2.0G"], ["gpu", "mem-unknown", "unknown", "GPU —"]],
   "negative: a machine whose cards were not read (no NVIDIA driver, macOS) has no GPU figure to sum — a dash, not 0 (a 0 would say the card holds none of it)");
eq(titles(of({ live: true, gpuKnown: false, ramBytes: null })).map((t) => t.replace(/&#39;/g, "'")), [en.cellMemUnknownTitle, en.cellMemUnknownTitle, en.cellMemLimitUnknown],
   "the dash's tip says why there is no figure and that a dash is not a zero");
eq(badges(of({ live: true, gpuKnown: true, ramBytes: 0, vramBytes: 1 * GB })).map((b) => b.slice(1)), [["mem-zero", "none", "RAM 0"], ["vram", "held", "GPU 1.0G"]],
   "boundary: a RAM of exactly 0 that was measured is a plain 0 — a measure, and said");

// ── garbage in is not told ──
eq(badges(of({ live: true, gpuKnown: true, ramBytes: true, vramBytes: "12" })).map((b) => [b[0], b[2]]).concat(badges(of({ live: true, gpuKnown: true, ramBytes: "x", vramBytes: -5 })).map((b) => [b[0], b[2]])),
   [["ram", "unknown"], ["gpu", "held"], ["ram", "unknown"], ["gpu", "unknown"]],
   "negative: a boolean, a negative, or a word where a size should be is not told (a number given as text is read, as the topology's other figures are)");
eq(badges(of({ live: true, gpuKnown: true, ramBytes: undefined, vramBytes: undefined })).map((b) => b[2]), ["unknown", "unknown"], "negative: no figure at all — both not told");

// ── a cell that does not run ──
eq(badges(of({ cpu: true, fileBytes: 13 * GB })), [["ram", "ram-est", "expected", "RAM ≈13.0G"], ["gpu", "mem-zero", "none", "GPU 0"]],
   "a parked CPU cell: its weights will be in RAM (the file's size, an estimate: dashed, ≈) and it will hold none on the cards (0, known from the config)");
eq(titles(of({ cpu: true, fileBytes: 13 * GB })).map((t) => t.replace(/&#39;/g, "'")), [en.cellRamEstChipTitle, en.topologyCpuCellsHint], "its tips: the RAM estimate's words, and the CPU hint for the 0");
eq(badges(of({ cpu: true })).map((b) => b.slice(1)), [["mem-unknown", "idle", "RAM —"], ["mem-zero", "none", "GPU 0"]],
   "negative: a parked CPU cell with no file size — RAM is a dash (nothing says how much), GPU is still 0: that is known");
eq(badges(of({ fileBytes: 7.5 * GB })).map((b) => b.slice(1)), [["mem-unknown", "idle", "RAM —"], ["vram-est", "expected", "GPU ≈7.5G"]],
   "a parked cell that will be on a card: the file's size is the GPU estimate (the old chip, now named); RAM has nothing to expect — a dash");
const withReserve = (facts) => badges(of({ ramReserveMiB: 12011, ...facts }))[0].slice(1);
eq(withReserve({ phase: "stopped" }), ["ram-est", "expected", "RAM ≈11.7G"], "#662: a reserve is dashed like an estimate");
eq(withReserve({ live: true, ramBytes: GB }), ["ram", "held", "RAM 1.0G"], "a live process reports its own RAM");
eq(withReserve({ phase: "starting" }), ["mem-unknown", "loading", "RAM —"], "a start does not report a reserve as progress");
eq(withReserve({ cpu: true, fileBytes: 3 * GB }), ["ram-est", "expected", "RAM ≈3.0G"], "a CPU estimate stays the file size");
eq(withReserve({ cpu: true }), ["mem-unknown", "idle", "RAM —"], "no CPU estimate without a file size");
eq(badges(of({ fileBytes: 4.7 * GB, plannedGb: 12.5 })).map((b) => b[3]), ["RAM —", "GPU ≈12.5G"],
   "the runner's own measured figure wins over the file's size (llama.cpp-omni's GGUF is 4.7 GB, its cell takes 12.5)");
eq(titles(of({ fileBytes: 4.7 * GB, plannedGb: 12.5 })).map((t) => t.replace(/&#39;/g, "'")), [en.cellMemIdleTitle, en.vramPlanChipTitle], "…and its tip says it is a measure of the engine, not the file");
eq(titles(of({ fileBytes: 7.5 * GB })).map((t) => t.replace(/&#39;/g, "'")), [en.cellMemIdleTitle, en.vramEstChipTitle], "…and the estimate's tip says it is from the file's size");
eq(badges(of({ fileBytes: 87.2 * GB, takesFree: true, freeBytes: 31.4 * GB })).map((b) => b.slice(1)),
   [["mem-unknown", "idle", "RAM —"], ["vram-est", "expected", "GPU ≈31.4G"]],
   "defect-history (2026-10-26): a runner that takes its card's free memory (Strata) is expected to hold that room less its reserve, as the "
   + "bench lays it — not its files: an 87 GB pack read \"GPU ≈87.2G\" on a 32 GB card");
eq(titles(of({ fileBytes: 87.2 * GB, takesFree: true, freeBytes: 31.4 * GB })).map((t) => t.replace(/&#39;/g, "'"))[1], en.machineSizeFree,
   "…and its tip says so in the bench's own words");
eq(titles(of({ fileBytes: 87.2 * GB, takesFree: true, everyCard: true, freeBytes: 31.4 * GB })).map((t) => t.replace(/&#39;/g, "'"))[1], en.machineSizeFreeEvery,
   "…and of EVERY card when its runner takes them all (the registry's everyCard): the owner, 2026-11-04 — the row said «every card» while "
   + "the tip still said «its card»; the words are one rule, CellMemory.freeWords, which machine-head.js reads too");
eq(badges(of({ fileBytes: 87.2 * GB, takesFree: true, freeBytes: null })).map((b) => b.slice(1))[1], ["mem-unknown", "idle", "GPU —"],
   "negative: its card's room is not known (or the card lacks its floor) — a dash, not the files' size and not a 0");
eq(badges(of({ fileBytes: 87.2 * GB, takesFree: true, freeBytes: 0 })).map((b) => b[2])[1], "idle",
   "negative: a room of nothing is no figure to expect — a dash");
eq(badges(of({ cpu: true, takesFree: true, freeBytes: 31.4 * GB, fileBytes: 13 * GB })).map((b) => b[3]), ["RAM ≈13.0G", "GPU 0"],
   "negative: a CPU cell says what a CPU cell says, whatever its runner's plan");
eq(badges(of({})).map((b) => b.slice(1)), [["mem-unknown", "idle", "RAM —"], ["mem-unknown", "idle", "GPU —"]],
   "negative: a parked cell of which nothing is known — both dashes, \"not running, nothing says how much\": no estimate made up");
eq(badges(of({ live: false, gpuKnown: true, ramBytes: 5 * GB, vramBytes: 9 * GB })).map((b) => b[3]), ["RAM —", "GPU —"],
   "negative: a cell that does not run holds nothing now — the figures of a process that is not there are not shown as held");

// ── a port with no model yet, and an engine's own tip ──
eq([of({ reserved: true }), of({ reserved: true, live: true, ramBytes: 1, vramBytes: 1, gpuKnown: true })], ["", ""], "negative: a reserved port has no model — nothing to say, no badges");
eq(titles(of({ live: true, gpuKnown: true, ramBytes: GB, vramBytes: GB, heldTitle: "Memory Ollama holds" })).map((t) => t.replace(/&#39;/g, "'")), ["Memory Ollama holds", "Memory Ollama holds", en.cellMemLimitUnknown],
   "an engine's cell: both held badges say that the engine reports it (its own words)");
eq(titles(of({ live: true, gpuKnown: false, ramBytes: null, heldTitle: "Memory Ollama holds" })).map((t) => t.replace(/&#39;/g, "'")),
   [en.cellMemUnknownTitle, en.cellMemUnknownTitle, en.cellMemLimitUnknown],
   "negative: the engine's words go on what is held only — a dash keeps its own tip");

// ── the cell's charge against the ceilings of its own scope (#183) ──
{
  const mem = (charge, high, max, events, stall) => ({ live: true, gpuKnown: true, ramBytes: 4 * GB, vramBytes: 2 * GB,
    ...CellMemory.measured({ memory: { chargeBytes: charge === null ? null : charge * GB, highBytes: high === null ? null : high * GB,
              maxBytes: max === null ? null : max * GB, highEvents: events ?? null, stallMicros: stall ?? null } }, { gpus: [{ index: 0 }] }) });
  const room = scope(of(mem(38, 46, 48, 3, 5 * 10 ** 6)));
  eq([room[0], room[1], room[3]], ["mbadge mbadge-mem-limit", "room", "⟦limit⟧ 38.0G/46.0G"],
     "a cell under its ceiling: the chip is there and says room — the charge and the ceiling are shown before the slowdown, not after (#183)");
  eq([room[2].includes(w("cellMemLimitTip", { charge: "38.0G", ceiling: "46.0G" })), room[2].includes(w("cellMemLimitHard", { hard: "48.0G" })),
      room[2].includes(w("cellMemLimitStall", { stall: w("cwScopeStallSeconds", { s: 5 }) })),
      room[2].includes(esc(w("cwScopeSqueezedMeans"))) || room[2].includes(esc(w("cwScopeSqueezedFix")))], [true, true, true, false],
     "its tip weighs the charge against both ceilings and says how far it was already pushed under them; negative (issue #204): "
     + "a cell with room under its ceiling hears no words of a squeeze it does not have — nothing is said to scare in advance");
  const squeezed = scope(of(mem(46, 45, 48, 6642355, 131265686)));
  eq([squeezed[0], squeezed[1], squeezed[3]], ["mbadge mbadge-mem-limit mbadge-mem-squeezed", "squeezed", "⟦limit⟧ 46.0G/45.0G"],
     "the charge over the soft ceiling: the same chip turns amber — this is what made the Basalt build 20×–50× slower (#183)");
  assert(squeezed[2].includes(w("cellMemSqueezedTip", { charge: "46.0G", ceiling: "45.0G" }))
         && squeezed[2].includes(esc(w("cwScopeSqueezedMeans"))) && squeezed[2].includes(esc(w("cwScopeSqueezedFix"))),
     "the tip of a squeezed cell says the figures, what the kernel does to the build above the ceiling, and what the operator can "
     + "do about it — the owner read «44.3G of 42.3G» and asked «что это значит» (issue #204)");
  eq(scope(of(mem(12, null, 20)))[3], "⟦limit⟧ 12.0G/20.0G", "a cell given only the hard ceiling is weighed against that one");
  eq([scope(of(mem(12)))[1], scope(of(mem(12)))[3]], ["room", "⟦limit⟧ 12.0G/—"],
     "a cell with no ceiling at all: room — and the ceiling a dash: nothing was set, and «no limit» is drawn as nothing, not as a number");
  eq(scope(of(mem(null, 45)))[1], "unknown", "negative: a scope that does not say its charge is not told — no figure and no ceiling are made up from the rest");
  eq(scope(of({ live: true, gpuKnown: true, ...CellMemory.measured({ memory: { chargeBytes: "a lot", highBytes: 45 * GB } }, { gpus: [] }) }))[1], "unknown",
     "negative: garbage where the charge should be is not told, and does not squeeze — a word is not a gigabyte");
  eq(scope(of({ live: true, gpuKnown: true, ramBytes: GB })), ["mbadge mbadge-mem-limit", "unknown", en.cellMemLimitUnknown.replace(/'/g, "&#39;"), "⟦limit⟧ —/—"],
     "nothing is said of the scope: the chip is still drawn — a dash, never a silent absence, and the tip says it is not known");
  // #653: why the report says no limit is the machine's to tell. The words blamed «this machine's scout (before 2.50)» on every machine, so a
  // Mac with today's scout, where a build runs with no limit of its own, was told to look at its scout.
  const box = (scoutVersion, platform = "linux") => ({ platform, scoutVersion, gpus: [{ index: 0 }] });
  const why = (node) => {
    const memory = CellMemory.of({ live: true, ...CellMemory.measured({ ramBytes: GB, memory: null }, node) });
    const [kind, tip] = scope(memory.html()).slice(1);
    const { said } = memory.facts().find(({ id }) => id === "ram");
    assert.deepEqual([kind, tip, said], ["unknown", esc(memory.scopeWords()), `${en.cwMemHeld} · ${memory.scopeWords()}`], "the chip's tip and the RAM's fact say one sentence");
    return memory.scopeWords();
  };
  const all = (words, n) => Array(n).fill(words);
  eq(["2.8", "1.99.9", "2.35.2", "2.49.9"].map((scout) => why(box(scout))), all(en.cellMemLimitOldScout, 4),
     "a scout before 2.50 is the cause, and the words say so; versions are compared by their numbers: 2.8 is before 2.50");
  eq(["2.50", "2.50.0", "2.80.0", "3.0.0", "10.1.0"].map((scout) => why(box(scout))), all(en.cellMemLimitUnknown, 5),
     "negative: a scout of 2.50 and later says what it knows — it is not blamed, and the limit is not known; 2.80 is after 2.50, and 10.1 too");
  eq(["2.80.0", "2.8", ""].map((scout) => why(box(scout, "darwin"))), all(en.cellMemLimitMac, 3),
     "on macOS a build has no limit of its own, whatever its scout: a newer one would bring none");
  eq([box(""), box(undefined), {}, undefined].map((node) => why(node)), all(en.cellMemLimitUnknown, 4),
     "negative: a machine that does not say the version of its scout blames nobody");
  const starting = CellMemory.of({ phase: "starting", ...CellMemory.measured({ ramBytes: GB }, box("2.80.0", "darwin")) });
  eq(scope(starting.html())[2], esc(en.cellMemLimitMac), "a build on its way has the chip too, with the same reason");
  eq([scope(of({ gpuKnown: true, ramBytes: GB })), scope(of({ live: true, reserved: true, ramBytes: GB }))], [null, null],
     "negative: a cell that does not run holds nothing, and a port with no model has no scope — no chip on either");
  eq([CellMemory.scopeOf(undefined), CellMemory.scopeOf({ chargeBytes: "x" })], [null, null],
     "negative: no scope, or no charge in it, is no weighing at all — the answer is none, not a zero charge");
  const sc = CellMemory.scopeOf({ chargeBytes: 46 * GB, highBytes: 45 * GB, maxBytes: 48 * GB, highEvents: 6642355, stallMicros: 131265686 });
  eq([sc.kind, sc.charge, sc.soft, sc.hard, sc.ceiling, sc.crossings, sc.stalled], ["squeezed", 46 * GB, 45 * GB, 48 * GB, 45 * GB, 6642355, 131265686],
     "the verdict lives here once: charge, both ceilings, the soft one as the ceiling that squeezes, the counters");
  eq([CellMemory.stallWords(10 ** 6), CellMemory.stallWords(5 * 10 ** 6), CellMemory.stallWords(131265686), CellMemory.stallWords(7200 * 10 ** 6),
      CellMemory.stallWords(0), CellMemory.stallWords(null)],
     [w("cwScopeStallSeconds", { s: 1 }), w("cwScopeStallSeconds", { s: 5 }), w("cwScopeStallMinutes", { m: 2 }), w("cwScopeStallHours", { h: 2 }),
      "", ""],
     "the stall time the kernel reports in microseconds, as the line says it: one second in the language's own singular form, "
     + "two in its plural, a whole minute in minutes, an hour in hours — and nothing for no time or no figure");
  const sq = (charge, high) => CellMemory.scopeOf({ chargeBytes: charge * GB, highBytes: high * GB });
  eq([CellMemory.squeezeWords(sq(46, 45)), CellMemory.squeezeWords(sq(38, 46)), CellMemory.squeezeWords(null)],
     [w("machineDoingSqueezed", { charge: "46.0G", ceiling: "45.0G" }), "", ""],
     "the one line for the row of running cells and the machine's warning line: the squeeze, or nothing — room is not news");
  eq([CellMemory.squeezed(sq(46, 45))?.kind, CellMemory.squeezed(sq(38, 46)), CellMemory.squeezed(null), CellMemory.squeezed(undefined)],
     ["squeezed", null, null, null],
     "the question every place asks before it says a word about a squeeze, asked once: is this cell pressed — null says there is nothing to say");
  // #204 (the owner, 2026-11-20: «кроме текущей подписи пиши там "что это значит"»): the digits of a charge against a
  // ceiling say neither what happens above the ceiling nor what to do about it. The words live beside them, in this file,
  // once; the places that show a squeeze show these and write none of their own.
  eq([CellMemory.squeezeMeans(sq(46, 45)), CellMemory.squeezeFix(sq(46, 45))], [en.cwScopeSqueezedMeans, en.cwScopeSqueezedFix],
     "a squeeze explains itself in words: the kernel takes back the pages a disk can hand over again, and the board names the moves that lift it");
  assert(!/[0-9]/.test(`${en.cwScopeSqueezedMeans}${en.cwScopeSqueezedFix}`),
     "the explanation carries no figure of its own: it says what the figures mean, it does not count anything");
  eq([CellMemory.squeezeLine(sq(46, 45))],
     [[w("machineDoingSqueezed", { charge: "46.0G", ceiling: "45.0G" }), w("cwScopeSqueezedMeans"), w("cwScopeSqueezedFix")].join(". ")],
     "the line of a place with room — the board's badge, the machine's warning line — is the figures AND the words, not the digits alone (#204)");
  eq([CellMemory.squeezeMeans(sq(38, 46)), CellMemory.squeezeFix(sq(38, 46)), CellMemory.squeezeLine(sq(38, 46)),
      CellMemory.squeezeMeans(null), CellMemory.squeezeLine(undefined)], ["", "", "", "", ""],
     "negative (issue #204): a cell under its ceiling, or a cell the scout says nothing of, is told no squeeze — an explanation of a squeeze "
     + "that is not there would scare the operator in advance, and absence is not drawn as a warning");
  eq([CellMemory.of(mem(38, 46)).scopeWords(), CellMemory.of(mem(38, null)).scopeWords()], [w("cwScopeRoom", { ceiling: "46.0G" }), en.cwScopeNone],
     "the ceiling in words: how near it is; negative: a scope with no ceiling says that it has none, and not «under its none ceiling» (issue #676)");
  // #192: the same figures under a ceiling the operator wrote themselves say whose number it is. «Over its own ceiling» does not
  // tell them the way out is a field of their own; «over the ceiling you set» does, and an answer of a scout too old to name an
  // author is the rule's ceiling — the truth of every scope drawn before the field, not a guess of one.
  const mine = (charge, high, said = "operator") =>
    ({ live: true, scope: { chargeBytes: charge * GB, highBytes: high * GB, ...(said ? { highSaid: said } : {}) } });
  eq([CellMemory.of(mine(38, 46)).scopeWords(), CellMemory.of(mine(46, 45)).scopeWords(),
      CellMemory.of(mine(38, 46, "rule")).scopeWords(), CellMemory.of(mine(38, 46, null)).scopeWords()],
     [w("cwScopeRoomOperator", { ceiling: "46.0G" }), w("cwScopeSqueezedOperator", { ceiling: "45.0G" }),
      w("cwScopeRoom", { ceiling: "46.0G" }), w("cwScopeRoom", { ceiling: "46.0G" })],
     "the ceiling's author is said with its figure, in the squeeze and out of it: an operator's own number points at their own field, "
     + "and an answer that names none is the rule's (negative: the absence is not read as an operator's)");
  eq(["resolving", "downloading", "starting", "loading"].map((phase) => { const s = scope(of({ phase, gpuKnown: true, ramBytes: GB })); return s && s[1]; }),
     [null, null, "unknown", "unknown"],
     "the chip is drawn where a process can already hold a charge (its start runs), and not where none is — resolving, copying");
  eq([CellMemory.of({}).squeezeChip(), CellMemory.of(mem(38, 46)).squeezeChip(), !!CellMemory.of(mem(46, 45)).squeezeChip()],
     ["", "", true],
     "the squeeze alone belongs where only a problem belongs — the window's «worth knowing» line: a parked cell and a cell with room say nothing there");
}

// ── the markup ──
{
  const html = of({ live: true, gpuKnown: true, ramBytes: GB, vramBytes: GB });
  eq([html.includes('data-t="cell-ram"'), html.includes('data-t="cell-gpu"'), (html.match(/data-t-state="held"/g) || []).length, html.includes('data-t="cell-mem-limit"')],
     [true, true, 2, true],
     "each badge has its hook and says its state (held, expected, none, unknown, idle), and the charge against the ceilings has its own — a test finds it by that, not by its colour");
  const tip = of({ live: true, gpuKnown: true, ramBytes: GB, vramBytes: GB, heldTitle: `a "quoted" <b>engine</b> & 'more'` });
  eq(tip.includes("&quot;quoted&quot; &lt;b&gt;engine&lt;/b&gt; &amp; &#39;more&#39;") && !tip.includes("<b>"), true, "negative: a tip is escaped — a model's or an engine's name cannot break the markup");
}

// ── the report read once, for the builder and the live patch (2026-11-07) ──
eq(CellMemory.cards({ gpuIndexes: [0, 1], gpuMem: { "0": 2434 } }), [{ i: 0, mib: 2434 }, { i: 1, mib: 0 }],
   "the cards a cell's processes are on, as its entry lists them (gpuIndexes), with what each holds in MiB (gpuMem); a card listed with no figure holds 0 there");
eq([CellMemory.cards({ gpuMem: { "0": 2434 } }), CellMemory.cards({ gpuIndexes: "0", gpuMem: { "0": 2434 } }), CellMemory.cards(null)], [[], [], []],
   "negative: a figure for a card the cell is not listed on is not its; a list that is no list, or no report, gives no cards — and does not throw on the card");
eq(CellMemory.measured({ gpuIndexes: [0, 1], gpuMem: { "0": 2434, "1": 1024 }, ramBytes: 5860118528 }, { gpus: [{ index: 0 }, { index: 1 }] }),
   { gpuKnown: true, ramBytes: 5860118528, scope: null, limitWhy: "cellMemLimitUnknown", vramBytes: 3458 * 2 ** 20, split: "GPU0: 2.4\u00a0GiB · GPU1: 1.0\u00a0GiB", cards: [{ i: 0, mib: 2434 }, { i: 1, mib: 1024 }] },
   "what a cell's processes hold, read off its report as the badges take it: the RSS, the video memory summed over its cards, the split for the tip, "
   + "the cards, and the scope's figures as the scout said them (#183) — none where the report says no scope");
eq(CellMemory.measured({ memory: { chargeBytes: 46 * 2 ** 30, highBytes: null } }, { gpus: [] }).scope, { chargeBytes: 46 * 2 ** 30, highBytes: null },
   "the scope figures come through as one object, neither weighed here (that is `scopeOf`'s one place) nor dropped where they exist");
{
  const told = CellMemory.measured({ gpuIndexes: [0], gpuMem: { "0": 2434 } }, { gpus: [] });
  eq([told.gpuKnown, told.ramBytes, badges(of({ live: true, ...told })).map((b) => b[3])], [false, undefined, ["RAM —", "GPU —"]],
     "negative: a machine whose cards were not read and a scout that does not tell the RAM — nothing is filled in: both badges say the dash, not 0");
}
eq([2434, 1024, 0, null, undefined, NaN, -5, "x"].map((mib) => CellMemory.cardFigure(mib)), ["2.4 GB", "1.0 GB", "—", "—", "—", "—", "—", "—"],
   "a card's figure in the window's Memory tab: one place of gigabytes; negative: nothing held there, or no figure, is the dash — never \"0.0 GB\" or \"NaN GB\"");

// ── its two facts in the row of the Power step (issue #676): the figures alone, what they are in the hover and for a reader of the screen ──
const HELD = { live: true, gpuKnown: true, ramBytes: 23.4 * GB, vramBytes: 23.6 * GB, split: "GPU1: 23.6 GiB" };
const facts = (more = {}) => CellMemory.of({ ...HELD, ...more }).facts();
const under = (charge, high, more = {}) => ({ scope: { chargeBytes: charge * GB, highBytes: high === null ? null : high * GB, ...more } });
{
  const gpu = { id: "gpu", word: en.cwTileGpu, text: "23.6 GB", said: en.cwMemHeld, tip: `${en.vramChipTitle} — GPU1: 23.6 GiB`, state: "known", tone: "", live: true };
  const mine = under(31.2, 44, { highSaid: "operator" });
  const ram = { id: "ram", word: en.cwTileRam, text: "23.4 of 44 GB", said: `${en.cwMemHeld} · ${w("cwScopeRoomOperator", { ceiling: "44.0G" })}`,
                tip: CellMemory.of({ ...HELD, ...mine }).scopeTitle(), state: "known", tone: "", live: true };
  eq(facts(mine), [gpu, ram], "the video memory, then the RAM with its ceiling beside it; that it is held now and whose the ceiling is go to the hover and to the reader");
  assert.ok(ram.tip.includes("31.2G"), "and the hover tells the charge the ceiling is weighed against");
  eq(facts(under(31.2, 42.3))[1].text, "23.4 of 42.3 GB", "a ceiling that is no whole number is told whole");
  const alone = [[under(31.2, null), en.cwScopeNone], [{}, en.cellMemLimitUnknown], [{ limitWhy: "cellMemLimitMac" }, en.cellMemLimitMac]];
  eq(alone.map(([more]) => { const { text, said, tip } = facts(more)[1]; return [text, said, tip]; }), alone.map(([, why]) => ["23.4 GB", `${en.cwMemHeld} · ${why}`, ""]),
     "negative: no ceiling, or nobody says one — the held figure alone, and the hover says why: that alone, no word of a limit the build runs under");
  const over = facts(under(46, 45))[1];
  eq([over.tone, over.said], ["warn", `${en.cwMemHeld} · ${w("cwScopeSqueezed", { ceiling: "45.0G" })}`], "over its ceiling the fact is a warning, in words too");
  eq([facts({ vramBytes: 0 })[0], facts({ gpuKnown: false })[0], facts({ ramBytes: null, ...under(31.2, 44) })[1]].map(({ text, said, state }) => [text, said, state]),
     [["0 GB", en.cwMemNone, "known"], [en.cwMemUnknown, "", "unknown"], [en.cwMemUnknown, w("cwScopeRoom", { ceiling: "44.0G" }), "unknown"]],
     "nothing held is a measured 0; negative: a figure nobody told is said as not told, quiet — never a dash, and never a 0");
  eq(facts({ reserved: true }), [], "negative: a port with no model has none");
}

// ── the live patch writes a drawing again (topology-render.js syncTopologyLive) ──
{
  // A badge, a figure and a card's figure as the browser holds them, counting what is written.
  const EL = (attrs = {}, text = "") => {
    const el = { attrs: { ...attrs }, text, writes: 0 };
    Object.defineProperty(el, "className", { get: () => el.attrs.class || "", set: (v) => { el.attrs.class = v; el.writes++; } });
    Object.defineProperty(el, "textContent", { get: () => el.text, set: (v) => { el.text = v; el.writes++; } });
    el.getAttribute = (k) => (k in el.attrs ? el.attrs[k] : null);
    el.setAttribute = (k, v) => { el.attrs[k] = String(v); el.writes++; };
    return el;
  };
  const ROOT = (els) => ({ querySelector: (sel) => els[sel] || null, querySelectorAll: (sel) => els[`all ${sel}`] || [] });
  const page = () => {
    const ram = EL({ class: "mbadge mbadge-ram", "data-t": "cell-ram", "data-t-state": "held", title: en.cellRamTitle }, "RAM 3.7G");
    const gpu = EL({ class: "mbadge mbadge-vram", "data-t": "cell-gpu", "data-t-state": "held", title: `${en.vramChipTitle} — GPU0: 0.3\u00a0GiB` }, "GPU 0.3G");
    const sc = EL({ class: "mbadge mbadge-mem-limit", "data-t": "cell-mem-limit", "data-t-state": "room", title: "old tip" }, "3.7G/46.0G");
    const card0 = EL({ "data-live-cwcard": "0" }, "0.3 GB"), card1 = EL({ "data-live-cwcard": "1" }, "1.0 GB");
    sc.lastElementChild = sc;
    return { ram, gpu, sc, cards: [card0, card1],
             root: ROOT({ '[data-t="cell-ram"]': ram, '[data-t="cell-gpu"]': gpu, "all [data-live-cwcard]": [card0, card1],
                          'all [data-t="cell-mem-limit"]': [sc] }) };
  };
  const said = (p) => [p.ram.attrs.class, p.ram.attrs["data-t-state"], p.ram.text, p.gpu.attrs.class, p.gpu.text, p.gpu.attrs.title,
                       ...p.cards.map((x) => x.text), p.sc.attrs.class, p.sc.attrs["data-t-state"], p.sc.text];
  const writes = (p) => [p.ram, p.gpu, p.sc, ...p.cards].reduce((sum, x) => sum + x.writes, 0);
  const later = { live: true, ...CellMemory.measured({ gpuIndexes: [0], gpuMem: { "0": 2434 } }, { gpus: [{ index: 0 }] }) };
  const p = page();
  CellMemory.of(later).patch(p.root);
  eq(said(p), ["mbadge mbadge-mem-unknown", "unknown", "RAM —", "mbadge mbadge-vram", "GPU 2.4G", `${en.vramChipTitle} — GPU0: 2.4\u00a0GiB`,
               "2.4 GB", "—",
               "mbadge mbadge-mem-limit", "unknown", "—/—"],
     "the patch writes a drawing again from the next report: the GPU badge's figure and tip, the RAM badge turned into the dash (no longer told) with "
     + "its class and state, each card's figure — a card it holds nothing on any more says the dash; and the chip of the "
     + "charge goes to the dash too (#183): the room it was drawn with must not outlive the scope that said it");
  const again = writes(p);
  CellMemory.of(later).patch(p.root);
  eq(writes(p) - again, 0, "negative: the same memory patched again writes nothing — not one attribute, not one text");
  // #183: a squeeze is not a phase — it comes and goes while the card stands, and the patch must not keep saying «room».
  const squeeze = page();
  CellMemory.of({ ...later, scope: { chargeBytes: 46 * GB, highBytes: 45 * GB, maxBytes: 48 * GB, highEvents: 9, stallMicros: 7 * 10 ** 6 } }).patch(squeeze.root);
  eq([squeeze.sc.attrs.class, squeeze.sc.attrs["data-t-state"], squeeze.sc.text], ["mbadge mbadge-mem-limit mbadge-mem-squeezed", "squeezed", "46.0G/45.0G"],
     "the squeeze comes: the chip turns amber in place");
  CellMemory.of({ ...later, scope: { chargeBytes: 40 * GB, highBytes: 45 * GB, maxBytes: 48 * GB, highEvents: 9, stallMicros: 7 * 10 ** 6 } }).patch(squeeze.root);
  eq([squeeze.sc.attrs.class, squeeze.sc.attrs["data-t-state"]], ["mbadge mbadge-mem-limit", "room"], "the squeeze goes (the kernel took a page back, the charge fell under): the chip calms down");
  const parked = page();
  CellMemory.of({ ...later, live: false, fileBytes: 7.5 * GB }).patch(parked.root);
  const reserved = page();
  CellMemory.of({ ...later, reserved: true }).patch(reserved.root);
  eq([writes(parked), writes(reserved)], [0, 0],
     "negative: a memory no process holds now writes nothing (a parked cell keeps the estimate it was drawn with), nor does a port with no model");
  let threw = "";
  try { CellMemory.of(later).patch(null); CellMemory.of(later).patch(ROOT({})); } catch (e) { threw = String(e); }
  eq(threw, "", "negative: no drawing, or a drawing without the badges (a hidden cell, a card whose line shows a status) — nothing to write, and no error");
  // Issue #99: a start whose process runs already writes what it holds so far as it grows; its estimate and its dash, drawn with the card from
  // its config, stay — this reading has no config to make them from.
  const loading = page();
  CellMemory.of({ ...later, live: false, phase: "loading" }).patch(loading.root);
  eq(said(loading), ["mbadge mbadge-ram", "held", "RAM 3.7G", "mbadge mbadge-vram-est", "GPU 2.4G", `${en.cellMemLoadingTitle} — GPU0: 2.4\u00a0GiB`,
                     "2.4 GB", "—",
                     "mbadge mbadge-mem-limit", "unknown", "—/—"],
     "issue #99: a cell loading its model — the patch writes the GPU figure its process holds so far (dashed: not yet what it will hold); the RAM it "
     + "did not measure stays as drawn, not turned into a dash");
  const copying = page();
  CellMemory.of({ ...later, live: false, phase: "downloading" }).patch(copying.root);
  eq(writes(copying), 0, "negative (issue #99): a cell whose model is still copied has no process — a figure its report carries is no one's, nothing is written");
  // The row of facts of the Power step (issue #676): «23.4 of 44 GB» is two figures that move, and both are written where they stand.
  const row = new Page(`<section>${StageParts.factsHtml(facts(under(31.2, 44)))}</section>`).hit("section");
  const [first, second] = row.querySelectorAll('[data-t="machine-build-fact"]');
  const reads = () => row.querySelectorAll('[data-t="machine-build-fact"]').map((el) => [el === first || el === second, el.querySelector("dd").textContent, el.getAttribute("class")]);
  CellMemory.of({ ...HELD, ramBytes: 24.1 * GB, vramBytes: 0, ...under(46, 45) }).patch(row);
  eq(reads(), [[true, `0 GB, ${en.cwMemNone}`, null], [true, `24.1 of 45 GB, ${en.cwMemHeld} · ${w("cwScopeSqueezed", { ceiling: "45.0G" })}`, "is-warn"]],
     "the patch writes the two facts too: the held figures, the ceiling, its words and its warning");
  CellMemory.of({ ...HELD, live: false, phase: "loading", ...under(1, 45) }).patch(row);
  eq(reads()[0][1], `0 GB, ${en.cwMemNone}`, "negative: a build on its way has no such row, and one drawn before is not written with what its start holds so far");
}

// ── a cell on its way (issue #99: its window said "the cell is not running" beside "loading model · 46.0/105.4 GB") ──
{
  eq(badges(of({ phase: "loading", gpuKnown: true, ramBytes: 40.9 * GB, vramBytes: 31.2 * GB, split: "GPU1: 31.2 GiB" })),
     [["ram", "ram-est", "loading", "RAM 40.9G"], ["gpu", "vram-est", "loading", "GPU 31.2G"]],
     "issue #99: a cell loading its model — what its processes hold so far, on both badges, dashed (it grows; it is not yet what the cell will hold)");
  eq(badges(of({ phase: "loading", gpuKnown: true, takesFree: true, freeBytes: 31.4 * GB, vramBytes: 0 })).map((b) => b.slice(1)),
     [["mem-unknown", "loading", "RAM —"], ["vram-est", "expected", "GPU ≈31.4G"]],
     "issue #99: an estimate it has stays one until its process holds something (Basalt: its card's free room); the RAM with nothing to expect is the start's dash");
  eq(badges(of({ phase: "downloading", gpuKnown: true, ramBytes: 3 * GB, vramBytes: 2 * GB, fileBytes: 7.5 * GB })).map((b) => b.slice(1)),
     [["mem-unknown", "loading", "RAM —"], ["vram-est", "expected", "GPU ≈7.5G"]],
     "negative (issue #99): while its model is copied there is no process — figures its report still carries are not taken, the file's estimate stays");
  eq(badges(of({ phase: "loading", cpu: true, gpuKnown: true, ramBytes: 12 * GB })).map((b) => b.slice(1)), [["ram-est", "loading", "RAM 12.0G"], ["mem-zero", "none", "GPU 0"]],
     "a CPU cell loading: its RAM so far, and still none on the cards");
  eq(["resolving", "downloading", "starting", "loading", "warming", "running", "stopped", "error", "", undefined].map((p) => CellMemory.onItsWay(p)),
     [true, true, true, true, true, false, false, false, false, false], "the phases on their way — one list, which every place that sorts builds reads");
}

// ── the words ──
{
  const langs = JSON.parse(process.env.LANGS), keys = JSON.parse(process.env.KEYS);
  const lacking = [], same = [];
  for (const lang of langs) {
    const m = (await import(`../static/js/i18n/${lang}.js`)).default;
    for (const key of keys) {
      if (!m[key]) { lacking.push(`${lang}.${key}`); continue; }
      if (lang !== "en" && m[key] === en[key]) same.push(`${lang}.${key}`);
    }
  }
  eq(lacking, [], `all ${keys.length} keys of the badges' and the chip's tips exist in every language`);
  eq(same, [], "no language is left with the English text");
  // #653: the scout is named by the words about an old scout, and by no others.
  const blames = {};
  for (const lang of langs) {
    const m = (await import(`../static/js/i18n/${lang}.js`)).default;
    blames[lang] = ["cellMemLimitUnknown", "cellMemLimitMac", "cellMemLimitOldScout"].map((key) => /scout|скаут|2\.50/i.test(m[key]));
  }
  eq(blames, Object.fromEntries(langs.map((lang) => [lang, [false, false, true]])),
     "only the words about a scout before 2.50 name the scout, in every language");
  const ru = (await import("../static/js/i18n/ru.js")).default;
  eq([ru.cellMemLimitMac, ru.cellMemLimitUnknown], ["На macOS у сборки нет своего предела памяти.", "Предел памяти этой сборки не известен."],
     "the two new sentences, as the owner took them");
}

for (const why of pass) console.log("  ok  " + why);
console.log(`js cell-memory OK: ${pass.length} pins — the figure, a running cell, not told is not zero, garbage in, a cell that does not run, the charge against its ceilings, a port with no model, the markup, the report read once, the live patch, the words`);
'''


def wiring():
    """The card builds the two badges once, from the class, and keeps no copy of the old single chip: one fact in one place."""
    nodes = BoardSource.text()
    problems = []
    if len(re.findall(r"CellMemory\.of\(", nodes)) != 2 or "const memBadge = memory.html();" not in nodes:
        problems.append("topology-nodes.js must build the memory badges from CellMemory.of(...) — once for an engine's cell and once for the others — and take memBadge from memory.html()")
    if re.search(r'const memBadge = engineRunner\s*\?', nodes) or 'mbadge("vram", `${escapeHtml((_vramMib' in nodes:
        problems.append("topology-nodes.js has the old single memory chip again — the two badges are cell-memory.js's")
    if "const row = new CellRow({" in nodes and "chip: memBadge || deviceChip" not in nodes:
        problems.append("the line (CellRow) must carry the same badges as the card: chip: memBadge || deviceChip")
    # 2026-11-07: the builder and the live patch read the cell's report through one door, and the patch writes what the class says.
    if "CellMemory.measured(s, node)" not in nodes:
        problems.append("topology-nodes.js must read what the cell's processes hold through CellMemory.measured(s, node) — the live patch reads it there too")
    render = (ROOT / "static" / "js" / "topology-render.js").read_text(encoding="utf-8")
    # Issue #99: a cell on its way is told by its phase too, so what its process holds so far is written again as it grows.
    if not re.search(r"CellMemory\.of\(\{ live: CellMemory\.holds\(topologyServerPhase\(s\)\), phase: topologyServerPhase\(s\), \.\.\.CellMemory\.measured\(s, n\) \}\)", render) \
            or "memory.patch(line);" not in render or "memory.patch(card);" not in render:
        problems.append("syncTopologyLive (topology-render.js) must write the badges again from CellMemory — CellMemory.of({ live: CellMemory.holds(...), "
                        "phase: ..., ...CellMemory.measured(s, n) }).patch(...) on the line and on the card or window")
    if "CellMemory.of({ live: CellMemory.holds(phase), phase, " not in nodes:
        problems.append("topology-nodes.js must tell CellMemory the cell's phase (issue #99): a cell on its way says its start, not that it does not run")
    css = (ROOT / "static" / "css" / "modals.css").read_text(encoding="utf-8")
    fold = (ROOT / "static" / "css" / "fold.css").read_text(encoding="utf-8")

    def rule(sheet, selector):
        merged = {}
        for sel, decl in CssRules.rules(sheet):
            if sel == selector:
                merged.update(decl)
        return merged
    for cls in ("mbadge-ram", "mbadge-ram-est", "mbadge-mem-zero", "mbadge-mem-unknown", "mbadge-mem-limit", "mbadge-mem-squeezed"):
        if not rule(css, f".{cls}"):
            problems.append(f"modals.css has no rule for .{cls}")
    held, expected, zero, unknown = (rule(css, f".{c}") for c in ("mbadge-ram", "mbadge-ram-est", "mbadge-mem-zero", "mbadge-mem-unknown"))
    if "dashed" in held.get("border", "") or "#4593ff" not in held.get("border-color", ""):
        problems.append(".mbadge-ram must be solid, in the CPU's blue (#4593ff): a held figure")
    if "dashed" not in expected.get("border", ""):
        problems.append(".mbadge-ram-est must be dashed: an estimate reads as a forecast, as the GPU's does")
    if "dashed" not in unknown.get("border", "") or unknown.get("background") != "transparent":
        problems.append(".mbadge-mem-unknown (a dash: not told) must be dashed and have no fill — it must not look like a figure")
    if "solid" not in zero.get("border", "") or "dashed" in zero.get("border", ""):
        problems.append(".mbadge-mem-zero (a measured 0) must be plain: a zero and a dash are not the same fact and must not look alike")
    if rule(fold, ".cell-row.parked .mbadge-ram-est") != rule(fold, ".cell-row.parked .mbadge-vram-est") or not rule(fold, ".cell-row.parked .mbadge-ram-est"):
        problems.append("a parked line's RAM estimate must go grey with its GPU estimate (fold.css: one rule for both)")
    room, squeezed = (rule(css, f".{c}") for c in ("mbadge-mem-limit", "mbadge-mem-squeezed"))
    if "solid" not in room.get("border", "") or "dashed" in room.get("border", ""):
        problems.append(".mbadge-mem-limit (the charge under its ceiling) must be a plain solid outline: a figure to read before the slowdown, not a warning")
    if squeezed.get("background", "transparent") == "transparent" or "dashed" in squeezed.get("border", ""):
        problems.append(".mbadge-mem-squeezed (the charge over its ceiling) must be filled and solid — the amber that says «look here now», as the other chips of the kind")
    # #183: every place that shows the squeeze reads the one verdict of the class — none decides it again.
    if "nodeMemorySqueezeHtml(servers)" not in nodes or "memory.squeezeChip()" not in nodes or "memory.facts()" not in nodes:
        problems.append("topology-nodes.js must show the machine's squeeze lines (nodeMemorySqueezeHtml over its servers), the card's squeeze in its alerts "
                        "and folded ⟦warn⟧ (memory.squeezeChip), and the RAM's fact with its ceiling (memory.facts) — all from CellMemory, none deciding again")
    head = (ROOT / "static" / "js" / "machine-head.js").read_text(encoding="utf-8")
    if "CellMemory.squeezeWords" not in head:
        problems.append("the row of «Running» (MachineRack.doingOf) must say the squeeze before the speed (#183), reading it through CellMemory.squeezeWords")
    # #204: the words that say what a squeeze means and what to do with it are the class's too — said once, beside its figures,
    # and read by every place that shows one. A sentence written where a signal is drawn is a second place a squeeze explains
    # itself, and the two copies drift apart exactly as the two figures of the charge would.
    rows = (ROOT / "static" / "js" / "card-rows.js").read_text(encoding="utf-8")
    for where, text, need in [
        # The board's badge and the machine's warning line have room: they print the whole of it.
        ("topology-nodes.js", nodes, "CellMemory.squeezeLine("),
        # The ⚠ of a folded running line has a hover: it carries the short form.
        ("topology-nodes.js", nodes, "CellMemory.squeezeMeans(memory.scope)"),
        # The row of «Running» has a hover: the same short form, from the same rule.
        ("machine-head.js", head, "CellMemory.squeezeMeans("),
    ]:
        if need not in text:
            problems.append(f"{where} must show what a squeeze means through CellMemory ({need}): the explanation of a squeeze "
                            "lives beside its figures, in cell-memory.js, and is not written again where it is drawn (issue #204)")
    if 'this.warnHint || t("cellRowWarnTitle")' not in rows:
        problems.append("the ⟦warn⟧ of a folded line (card-rows.js) must hover what the card knows the trouble to be (warnHint), "
                        "and keep its generic words where nothing has a word of its own (issue #204)")
    second_home = sorted(path.name for path in (ROOT / "static" / "js").glob("*.js")
                         if path.name != "cell-memory.js"
                         and any(word in path.read_text(encoding="utf-8") for word in ("cwScopeSqueezedMeans", "cwScopeSqueezedFix")))
    if second_home:
        problems.append("the squeeze's words are said by cell-memory.js alone: " + ", ".join(second_home)
                        + " ask for them by key — say them through CellMemory.squeezeMeans / squeezeFix / squeezeLine (issue #204)")
    return problems


def main():
    problems = wiring()
    if problems:
        print("js cell-memory FAILED (wiring):")
        for line in problems:
            print("  - " + line)
        raise SystemExit(1)
    print("  ok  the card builds both badges once from the class; the line carries them; the builder and the live patch read the report through "
          "CellMemory.measured; no copy of the old chip; every class has a rule")
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_cell_memory.tmp.mjs"
    probe.write_text(PROBE)
    try:
        harness = ROOT / "scripts" / "_js_harness.mjs"
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n", "LANGS": json.dumps(LANGS), "KEYS": json.dumps(KEYS),
                                     "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=90)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
