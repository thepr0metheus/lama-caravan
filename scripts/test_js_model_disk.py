#!/usr/bin/env python3
"""Actual model-disk.js and the folder actions of model-cache.js: the model disk on a machine's own page (2026-11-03).

The owner, 2026-11-03, looking at the old line on the machine's page: "make it prettier"; and: an SSD cache of its own, always there and
red until one is chosen — no start that needs it until then, with a hint where to choose it — and every folder either moved with its files, moved with them
deleted, or removed (its files deleted, the cache back in its own folder, the SSD cache's row red again).

Later that day: the engines' models stay in the SSD cache up to a limit he changes there (300\u00a0GiB unless he says); the row says to choose a fast disk and what the engines
write to it, warns when the disk spins and when it has less room than the limit leaves.

Pinned, by value: for whom the block is drawn; the head (on or off, Clear only while the cache holds something, the switch); the disk as a bar, and no bar
for a disk nobody measured; each folder's row — its path whole, Change…, ✕ only where the operator chose the folder; the SSD cache's row red with its words
while none is chosen, and absent for a scout that keeps no such folder; its limit's box, its models with their names, its hints and warnings, each only
when the scout said what it rests on; a move under way and the words of one that failed; the live patch of the bar, of a move's progress and of what
the SSD cache holds; the clicks — what is asked, what is sent, what is said; the words in all six languages.

The modules are loaded FOR REAL, with utils.js, state.js and ui-parts.js; i18n (English words, filled as the board fills them) and the dialogs are
stand-ins; the network and the toast are the harness's.

Run: python3 scripts/test_js_model_disk.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402
from _board_source import BoardSource  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
LANGS = sorted(p.stem for p in (ROOT / "static" / "js" / "i18n").glob("*.js"))
KEYS = ["modelDiskOnWord", "modelDiskDisk", "modelDiskOthers", "modelDiskCacheShare", "modelDiskWorkLabel", "modelDiskWorkHelp", "modelDiskWorkUnset",
        "modelDiskWorkChoose", "modelDiskWorkPrompt", "modelDiskWorkTitle", "modelDiskWorkSet", "modelDiskWorkRemoveHelp", "modelDiskWorkRemoveTitle",
        "modelDiskWorkRemoveConfirm", "modelDiskWorkRemoved", "modelDiskCacheRemoveHelp", "modelDiskCacheRemoveTitle", "modelDiskCacheRemoveConfirm",
        "modelDiskRemove", "modelDiskCarryQuestion", "modelDiskCarryWhat", "modelDiskCarryMove", "modelDiskCarryDelete", "modelDiskMoveStarted",
        "modelDiskMoving", "modelDiskWhatCache", "modelDiskWhatWork", "modelDiskMoveFailed", "modelDiskWorkFast", "modelDiskWorkHdd", "modelDiskWorkWear",
        "modelDiskWorkShort", "modelDiskWorkModels", "modelDiskWorkNoModels", "modelDiskWorkLimit", "modelDiskWorkLimitHelp", "modelDiskWorkLimitBad",
        "modelDiskWorkLimitSet", "modelDiskWorkApart", "modelDiskWorkUsed", "modelDiskWorkDiskFree", "modelDiskWorkOutside", "modelCacheLimitMax",
        "modelDiskEngineDataLabel", "modelDiskEngineDataHelp", "modelDiskEngineDataUnset", "modelDiskEngineDataName", "modelDiskEngineDataPrompt",
        "modelDiskEngineDataSet", "modelDiskEngineDataGone", "modelDiskEngineDataFiles", "diskPolicy", "diskOtherFile", "diskNoFile", "diskUnpaired",
        "diskGoesFirst", "diskWaits", "diskNeeded", "diskMoved", "diskUnsure", "diskAlike", "diskUntold"]

PROBE = r'''
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import assert from "node:assert/strict";
const en = (await import("../static/js/i18n/en.js")).default;
(await import("../static/js/board-view.js")).BOARD_VIEW.machine = "h1";
const asked = [], prompted = [], choiceAsked = [], refreshes = [];
let answer = true, typed = null, chosen = "move";
const say = (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, name) => (vars[name] === undefined ? `{${name}}` : vars[name]));
const { CopyReasons } = await import("../static/js/copy-reasons.js");
// As i18n.js does when it loads: a refusal is said by its key where the page has words for it, else in the words it came with.
(await import("../static/js/utils.js")).sayRefusals(({ key, params, error }) =>
  (en[key] ? say(key, key === CopyReasons.FOLDER_KEEPS ? { why: CopyReasons.said(params, say) } : params) : error));
globalThis.__stubReturns = {
  "i18n.t": say,
  "dialogs.appConfirm": async (message, opts) => { asked.push({ message, opts }); return answer; },
  "dialogs.appPrompt": async (message, opts) => { prompted.push({ message, opts }); return typed; },
  "dialogs.appConfirmChoice": async (message, opts) => { choiceAsked.push({ message, opts }); return chosen; },
};
const toastEl = { textContent: "", classList: { add() {}, remove() {} } };
globalThis.__fields = { toast: toastEl };
const spoken = [];
Object.defineProperty(toastEl, "textContent", { get() { return spoken.at(-1) ?? ""; }, set(v) { spoken.push(v); } });
const st = await import("../static/js/state.js");
st.ui.accountRole = "admin";
const { ModelCacheLine } = await import("../static/js/model-cache.js");
const { ModelDisk } = await import("../static/js/model-disk.js");
const pass = [];
const pin = (cond, why) => { assert.ok(cond, why); pass.push(why); };
const eq = (got, want, why) => { assert.deepEqual(got, want, why + ` (got ${JSON.stringify(got)})`); pass.push(why); };
const GB = 2 ** 30;
const FACTS = { keep: 1, budgetBytes: 2 * GB, managedBytes: 100 * GB, dir: "/home/u/llama-model-cache", dirChosen: false, dirOwn: "/home/u/llama-model-cache",
                off: false, through: false, canThrough: true, disk: { totalBytes: 1000 * GB, freeBytes: 400 * GB },
                work: { dir: "/home/u/llama-model-cache", chosen: false, bytes: 0 } };
const node = (facts, id = "h1") => ({ id, name: "Box", modelCache: facts });
const draw = (facts) => ModelDisk.of(node(facts)).html();
const reset = () => { asked.length = 0; prompted.length = 0; choiceAsked.length = 0; refreshes.length = 0; spoken.length = 0; answer = true; typed = null; chosen = "move";
                      globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {}; };
const refresh = async () => { refreshes.push(1); };
const sent = () => globalThis.__fetchCalls.map((c) => ({ path: c.path, body: JSON.parse(c.body) }));
const row = (html, name) => { const m = html.match(new RegExp(`<div class="mdisk-row[^"]*" data-t="${name}"[^>]*>`)); return m ? m[0] : ""; };

// ── for whom it is drawn ──
{
  pin(draw(FACTS).includes('data-t="node-cache" data-t-id="h1" data-t-state="on"'), "a scout that reports its cache gets the block, on");
  eq([undefined, null, {}, { keep: 0 }].map((facts) => draw(facts)), ["", "", "", ""], "negative: a scout that says nothing of its cache gets no block — never one with a made-up setting");
}

// ── the head ──
{
  const html = draw(FACTS);
  pin(html.includes(">Model cache</span>") && html.includes('class="ui-badge ui-badge--good">On</span>'), "the head says the cache and that it is on");
  pin(html.includes('data-cache-clear="h1"') && html.includes('data-cache-off="h1"') && !html.includes('data-cache-on="h1"'), "on, holding something: Clear and Turn off");
  pin(!draw({ ...FACTS, managedBytes: 0 }).includes("data-cache-clear"), "negative: nothing held, nothing to clear: no Clear");
  const off = draw({ ...FACTS, off: true, through: true });
  pin(off.includes('data-t-state="off"') && off.includes('class="ui-badge">Off</span>') && off.includes('data-cache-on="h1"') && !off.includes("data-cache-off="),
      "off: the badge says so, and the one button is Turn on");
  pin(!draw({ ...FACTS, off: undefined }).includes("ui-badge"), "negative: a scout that cannot switch its cache gets no state and no switch");
}

// ── the off cache's fold (issue #61) ──
{
  ModelCacheLine.cacheOffOpen.clear();
  const facts = { ...FACTS, off: true, through: true, foreign: { files: 15, bytes: 1.5 * GB } };
  const folded = draw(facts);
  pin(folded.includes('data-cache-fold="h1"') && folded.includes('aria-expanded="false"') && folded.includes("⟦right⟧"),
      "off: the caret stands in the compact line, shut");
  pin(!folded.includes("data-live-diskbar") && !folded.includes("data-live-cachefigures") && !folded.includes('data-t="node-cache-library"') && !folded.includes('data-t="node-cache-foreign"'),
      "off, folded by default: the disk, the figures, the reads-from and the foreign files hide — only the name, Off and Turn on stay");
  pin(folded.includes('data-cache-on="h1"') && folded.includes(">Model cache</span>"), "the compact line keeps the name and Turn on");
  ModelCacheLine.cacheOffOpen.add("h1");
  const opened = draw(facts);
  pin(opened.includes('aria-expanded="true"') && opened.includes("⟦down⟧") && opened.includes("data-live-diskbar") && opened.includes('data-t="node-cache-library"') && opened.includes('data-t="node-cache-foreign"'),
      "off, opened: the caret opens, and the disk, the reads-from and the foreign files stand again");
  pin(draw(facts).includes("data-live-diskbar"), "the fold survives a redraw: opened once, the next drawing keeps it open");
  ModelCacheLine.cacheOffOpen.clear();
  pin(!draw(facts).includes("data-live-diskbar"), "negative: folded again, the body hides");
  pin(!draw(FACTS).includes("data-cache-fold") && draw(FACTS).includes("data-live-diskbar"), "negative: on, the block stands in full and has no caret — the fold is the off cache's alone");
  pin(!draw({ ...FACTS, off: undefined }).includes("data-cache-fold"), "negative: a scout that cannot switch its cache gets no caret");
  // The caret toggles the fold and asks for a redraw.
  let redraws = 0;
  const btn = { dataset: { cacheFold: "h1" }, addEventListener: (ev, fn) => { btn.click = fn; } };
  const root = { querySelectorAll: (sel) => (sel === "[data-cache-fold]" ? [btn] : []) };
  ModelCacheLine.bind(root, () => { redraws += 1; });
  btn.click({ stopPropagation() {} });
  pin(ModelCacheLine.cacheOffOpen.has("h1") && redraws === 1, "the caret opens the fold and asks for a redraw");
  btn.click({ stopPropagation() {} });
  pin(!ModelCacheLine.cacheOffOpen.has("h1") && redraws === 2, "a second press folds it back");
  // The redraw it asks for draws again only what moved the fingerprint (issue #125): the fold must move it, or the block stays as it was.
  const fp = (f) => ModelCacheLine.of(node(f)).fingerprint();
  const shut = fp(facts);
  btn.click({ stopPropagation() {} });
  const opened1 = fp(facts);
  pin(opened1 !== shut && fp(facts) === opened1 && draw(facts).includes('data-t="node-cache-library"'),
      "issue #125: the caret's press moves the fingerprint, so the redraw it asks for draws the block open, the reads-from row with it — and it stays open, the same fingerprint, at the next redraw with the same data");
  btn.click({ stopPropagation() {} });
  pin(fp(facts) === shut, "folded back, the fingerprint is the folded one again");
  // The button the issue is about: the library's Change… of an off cache that reads from a mounted folder.
  const fromFolder = { ...FACTS, off: true, through: false, library: "/mnt/lib" };
  const change = /<button[^>]*data-t="node-cache-library-set"[^>]*data-cache-library="h1"[^>]*>Change…<\/button>/;
  pin(!change.test(draw(fromFolder)), "negative: folded, the library's Change… is not on the page — what issue #125 left the operator with");
  const beforePress = fp(fromFolder);
  btn.click({ stopPropagation() {} });
  pin(fp(fromFolder) !== beforePress && change.test(draw(fromFolder)),
      "issue #125: one press, and the redraw it asks for has the library's Change… — its hook the one ModelCacheLine.bind wires to nameLibrary");
  btn.click({ stopPropagation() {} });
  pin(fp(fromFolder) === beforePress && !change.test(draw(fromFolder)), "a second press folds it, Change… with it, at the next redraw");
  ModelCacheLine.cacheOffOpen.add("h2");
  pin(fp(facts) === shut, "negative: another machine's fold moves nothing on this one");
  ModelCacheLine.cacheOffOpen.add("h1");
  pin(fp(FACTS) === (() => { ModelCacheLine.cacheOffOpen.clear(); return fp(FACTS); })(),
      "negative: an on cache draws no caret, so its set moves nothing there either");
  ModelCacheLine.cacheOffOpen.clear();
}

// ── the disk as a bar ──
{
  const disk = ModelDisk.of(node(FACTS));
  eq(disk.meterParts(), { total: 1000 * GB, parts: [{ value: 500 * GB, kind: "other", title: "other files on this disk" }, { value: 100 * GB, series: 1, title: "the model cache" }] },
     "the bar: the disk's other files hatched, the cache in its colour, of the disk's size");
  pin(draw(FACTS).includes('data-live-diskbar') && draw(FACTS).includes('style="width: 50%"') && draw(FACTS).includes('style="width: 10%"'), "the bar is drawn in its shares");
  eq(ModelDisk.of(node({ ...FACTS, managedBytes: null })).meterParts().parts.map((p) => p.value), [600 * GB], "negative: the cache not measured — all the used space is other files, no share made up");
  pin(!draw({ ...FACTS, disk: null }).includes("data-live-diskbar"), "negative: a disk nobody measured has no bar — an empty one would read as a free disk");
  pin(draw(FACTS).includes('data-live-cachefigures>holds 100\u00a0GiB · 400\u00a0GiB free of 1000\u00a0GiB</div>'), "the figures stand under the bar, patched in place");
}

// ── the cache's folder ──
{
  const html = draw(FACTS);
  pin(row(html, "node-cache-dir") && html.includes('<code class="mdisk-path" dir="ltr">/home/u/llama-model-cache</code>'), "the folder's path is written whole, left to right");
  pin(html.includes('data-t="node-cache-dir-change" data-t-id="h1" data-cache-dir="h1"'), "Change… is found by the hook the card's line has");
  pin(!html.includes("data-cache-dir-remove"), "negative: a folder nobody chose cannot be removed — there is nothing to go back to");
  const chosen = draw({ ...FACTS, dir: "/mnt/hdd/cache", dirChosen: true });
  pin(chosen.includes('data-t="node-cache-dir-remove" data-t-id="h1" data-cache-dir-remove="h1"') && chosen.includes('title="Back to /home/u/llama-model-cache: what the caravan downloaded into this folder is deleted"'),
      "a chosen folder has its ⟦close⟧, and its tip names where the cache goes back to and what goes");
  pin(draw({ ...FACTS, budgetBytes: 2 * GB }).includes('data-cache-budget="h1"') && draw({ keep: 3, managedBytes: 0 }).includes('data-cache-keep="h1"'),
      "the rule: the budget's box where the scout keeps one, the box of the last N where it does not");
  // Off, the block folds to its compact line (issue #61): the reads-from hides with the rest of the body until the caret opens it.
  ModelCacheLine.cacheOffOpen.clear();
  const off = draw({ ...FACTS, off: true, through: true });
  pin(!off.includes("data-cache-budget") && !row(off, "node-cache-dir") && !off.includes('data-t="node-cache-library"'),
      "off, folded: no rule, no folder for copies, and the reads-from hides with the rest of the body");
  ModelCacheLine.cacheOffOpen.add("h1");
  pin(draw({ ...FACTS, off: true, through: true }).includes('data-t="node-cache-library" data-t-id="h1" data-t-state="through"'),
      "off, opened: where the models are read from stands again");
  pin(draw({ ...FACTS, off: true, through: false, library: "/mnt/lib" }).includes('<code class="mdisk-path" dir="ltr">/mnt/lib</code>'), "off, opened, from a mounted folder: its path");
  ModelCacheLine.cacheOffOpen.clear();
}

// ── the SSD cache ──
{
  const unset = draw(FACTS);
  pin(row(unset, "node-cache-work").includes("mdisk-row--bad") && row(unset, "node-cache-work").includes('data-t-state="unset"')
      && unset.includes("Not chosen: until a folder is chosen, the engines that need it do not start and on-demand groups do not answer") && unset.includes('data-cache-work="h1"') && unset.includes(">Choose…</button>"),
      "none chosen: the row is red, says the engines that need it do not start and the groups do not answer, and offers Choose…");
  pin(!unset.includes("data-cache-work-remove"), "negative: nothing chosen, nothing to remove");
  pin(unset.includes('data-t="node-cache-work-fast" data-t-id="h1">Choose a folder on an SSD: while it answers, the engine reads its model here at random; on an HDD it stalls.</span>'),
      "none chosen: the moment of choosing says what to choose — a fast disk");
  const set = draw({ ...FACTS, work: { dir: "/mnt/nvme/ssd-cache", chosen: true, bytes: 2.3 * GB } });
  pin(!row(set, "node-cache-work").includes("mdisk-row--bad") && row(set, "node-cache-work").includes('data-t-state="chosen"')
      && set.includes("Engines&#39; SSD cache · <span data-live-workbytes>used 2.30\u00a0GiB</span>") && set.includes('<code class="mdisk-path" dir="ltr">/mnt/nvme/ssd-cache</code>')
      && set.includes('data-cache-work-remove="h1"'), "chosen: its path whole, what lies there, Change… and ⟦close⟧");
  pin(!draw({ ...FACTS, work: { dir: "/mnt/nvme/ssd-cache", chosen: true, bytes: 0 } }).includes("SSD cache · "), "negative: nothing made there yet: no size after the name");
  // Issue #91, as the main session saw it: «SSD cache · 818 GB», «Models 810 GB at most 900 GB», «97.8 GB free of 916 GB · … outside the folder» —
  // what the 818 was went unsaid, and «Model cache» beside «SSD cache» read as two caches of one kind.
  const seen = draw({ ...FACTS, off: true, work: { dir: "/mnt/nvme/caravan/ssd-cache", chosen: true, bytes: 818 * GB, modelsBytes: 810 * GB, budgetBytes: 900 * GB,
    models: [{ name: "M/Q8_0", bytes: 810 * GB }], disk: { freeBytes: 97.8 * GB, totalBytes: 916 * GB } } });
  pin(seen.includes("Engines&#39; SSD cache · <span data-live-workbytes>used 818\u00a0GiB</span>") && seen.includes("data-live-workmodels>models take 810\u00a0GiB</span>")
      && seen.includes("<span>limit</span>") && seen.includes("disk: 97.8\u00a0GiB free of 916\u00a0GiB · other files 0.20\u00a0GiB"),
      "issue #91: every figure says what it is — used 818\u00a0GiB, models take 810\u00a0GiB, the limit, the disk's free of its whole and the other files on it");
  pin(!/data-live-workbytes>\d/.test(seen) && !seen.includes(">Models ") && !seen.includes("at most") && !seen.includes("outside the folder"),
      "negative (issue #91): no bare figure after the name, and none of the old words that said nothing of what a figure is");
  pin(seen.includes('<span class="mdisk-name" title="') && seen.includes(">Model cache</span>") && en.modelDiskWorkLabel !== en.modelCacheHead
      && !en.modelDiskWorkLabel.toLowerCase().startsWith(en.modelCacheHead.toLowerCase().split(" ")[0]) && /engines/i.test(en.modelDiskWorkLabel),
      "issue #91: the two caches have names apart — the model cache, and the engines' SSD cache, which says whose it is");
  pin(set.includes('data-t="node-cache-work-wear" data-t-id="h1">Writes to this disk: a model once, when an assembly first starts with it;'),
      "chosen: what the engines write to the disk is said under it");
{
  // Issue #34: the whole disk under the work folder as one bar — models, the folder's rest, the unmarked outside, the free
  // track, the limit a tick; no measurement, no bar.
  const disked = draw({ ...FACTS, work: { dir: "/mnt/nvme/strata", chosen: true, bytes: 672 * GB,
    disk: { freeBytes: 100 * GB, totalBytes: 1000 * GB }, modelsBytes: 665 * GB, models: [{ name: "M/Q4", bytes: 665 * GB }], budgetBytes: 780 * GB } });
  pin(disked.includes('data-t="node-cache-work-disk" data-t-id="h1"'), "the whole-disk bar stands in the work row (issue #34)");
  pin(disked.includes('class="is-models" style="width:66.5%"') && disked.includes('class="is-rest" style="width:0.7%"')
      && disked.includes('class="is-other" style="width:22.8%"'),
      "models 665, the folder's rest 7, the unmarked outside 228 — each its share of the whole 1000\u00a0GiB disk");
  pin(disked.includes('class="mdisk-work-limit" style="left:78%"'), "the «at most» limit stands as a tick at its share of the disk");
  pin(disked.includes('<div class="mdisk-figures">disk: 100\u00a0GiB free of 1000\u00a0GiB · other files 228\u00a0GiB</div>'),
      "the figures say the free of the whole and the unmarked place outside the folder — each named (issue #91)");
  const noDisk = draw({ ...FACTS, work: { dir: "/mnt/nvme/strata", chosen: true, bytes: 672 * GB, budgetBytes: 780 * GB } });
  pin(!noDisk.includes("mdisk-work-bar"), "negative: the scout did not measure the disk — no bar, not a zero one");
  const noOutside = draw({ ...FACTS, work: { dir: "/mnt/nvme/strata", chosen: true, bytes: 672 * GB,
    disk: { freeBytes: 328 * GB, totalBytes: 1000 * GB }, modelsBytes: 665 * GB, models: [{ name: "M/Q4", bytes: 665 * GB }], budgetBytes: 780 * GB } });
  pin(noOutside.includes('<div class="mdisk-figures">disk: 328\u00a0GiB free of 1000\u00a0GiB</div>'),
      "negative: nothing lies outside the folder — the figures say only the free of the whole");
}
  pin(set.includes('data-t="node-cache-work-apart" data-t-id="h1">Apart from the model cache: its Turn off and Clear do not touch this folder.</span>'),
      "chosen: the card says in words that the cache's switch and Clear do not reach it");
  pin(!unset.includes("node-cache-work-apart"), "negative: none chosen, nothing there to be touched or not");
  pin(!set.includes("data-cache-work-budget") && !set.includes("node-cache-work-hdd") && set.includes("node-cache-work-fast"),
      "negative: a scout that keeps no limit gets no box; one that does not say the disk's kind gets the hint, not a warning");
  const full = { dir: "/ssd/cache", chosen: true, bytes: 72 * GB, modelsBytes: 70 * GB, madeBytes: 2 * GB, budgetBytes: 300 * GB, budgetChosen: false,
                 disk: { totalBytes: 1000 * GB, freeBytes: 500 * GB }, budgetMaxBytes: 572 * GB, rotational: false,
                 models: [{ name: "q/q-00001-of-00002.gguf", bytes: 60 * GB }, { name: "mtp-q2_0.gguf", bytes: 10 * GB }] };
  const ssd = draw({ ...FACTS, work: full });
  pin(ssd.includes('<input type="number" class="cache-budget" min="1" step="1" inputmode="numeric" value="300"') && ssd.includes('data-cache-work-budget="h1"'),
      "the limit's box holds the folder's 300\u00a0GiB");
  pin(ssd.includes('data-t="node-cache-limit-max" data-t-id="h1">at most ≈572\u00a0GiB</span>'),
      "and says the most this disk can give it — the scout's number (#164), so that the hint here and the refusal of a bigger number cannot disagree");
  pin(!draw({ ...FACTS, work: { ...full, budgetMaxBytes: undefined } }).includes("node-cache-limit-max")
      && !draw({ ...FACTS, work: { ...full, budgetMaxBytes: null } }).includes("node-cache-limit-max"),
      "negative: a machine that names no bound is not answered with a ceiling nobody measured");
  pin(ssd.includes('title="q/q-00001-of-00002.gguf · 60.0\u00a0GiB\nmtp-q2_0.gguf · 10.0\u00a0GiB" data-live-workmodels>models take 70.0\u00a0GiB</span>'),
      "what its models take, with their names in the tip");
  pin(!ssd.includes("node-cache-work-fast") && !ssd.includes("node-cache-work-hdd") && !ssd.includes("node-cache-work-short"),
      "negative: an SSD with room: no hint of a disk, no warning");
  const hdd = draw({ ...FACTS, work: { ...full, rotational: true } });
  pin(hdd.includes('data-t="node-cache-work-hdd" data-t-id="h1">⟦warn⟧ This folder is on an HDD: the engine stalls here. Move it to a folder on an SSD.</span>') && !hdd.includes("node-cache-work-fast"),
      "a disk that spins is said in red, and why");
  const tight = draw({ ...FACTS, work: { ...full, disk: { totalBytes: 1000 * GB, freeBytes: 100 * GB }, budgetMaxBytes: 172 * GB } });
  pin(tight.includes("⟦warn⟧ The disk has 100\u00a0GiB free — less than the 230\u00a0GiB the limit still leaves for models: a bigger model will not fit."),
      "a limit the disk cannot hold is said before a start meets it, by the bound the scout named (#164), not by one the page counts");
  pin(!draw({ ...FACTS, work: { ...full, disk: null } }).includes("node-cache-work-short") && !draw({ ...FACTS, work: { ...full, modelsBytes: undefined } }).includes("node-cache-work-short"),
      "negative: a disk or models nobody measured warn of nothing");
  pin(draw({ ...FACTS, work: { ...full, models: [] } }).includes('title="No models yet: they come with the first assembly start"'), "no models yet: the tip says when they come");
  const fp = (work) => ModelCacheLine.of(node({ ...FACTS, work })).fingerprint();
  pin(fp(full) === fp({ ...full, bytes: 80 * GB, modelsBytes: 78 * GB, disk: { totalBytes: 1000 * GB, freeBytes: 420 * GB } }),
      "what the folder holds moves with a copy, and never redraws the page");
  pin(fp(full) !== fp({ ...full, budgetBytes: 200 * GB }) && fp(full) !== fp({ ...full, rotational: true }) && fp(full) !== fp({ ...full, models: [] })
      && fp(full) !== fp({ ...full, disk: { totalBytes: 1000 * GB, freeBytes: 100 * GB }, budgetMaxBytes: 172 * GB }),
      "its limit, the bound over it, its disk's kind and its models' names redraw it; its figures do not");
  for (const [work, why] of [[undefined, "the scout keeps no such folder"], [{ dir: "relative", chosen: true }, "a path that is no path"], [{ dir: "/x" }, "chosen or not, unsaid"]]) {
    pin(!draw({ ...FACTS, work }).includes("node-cache-work"), `negative: no row when ${why}`);
  }
  pin(draw({ ...FACTS, off: true, through: true }).includes('data-t="node-cache-work"'), "the row stands with the cache off too: the engines that need a fast disk write their files either way");
  // A card of its own, not a row under the cache's switch (the owner, 2026-11-03: the cache's Turn off must not touch Strata).
  const apart = draw({ ...FACTS, work: { dir: "/ssd/cache", chosen: true, bytes: 0 } });
  const cacheCard = apart.slice(apart.indexOf('data-t="node-cache" '), apart.indexOf('data-t="node-strata"'));
  pin(apart.indexOf('data-t="node-strata"') > apart.indexOf('data-t="node-cache" ') && !cacheCard.includes("node-cache-work")
      && apart.slice(apart.indexOf('data-t="node-strata"')).includes('data-t="node-cache-work"') && apart.startsWith('<div class="mdisk-stack">'),
      "The SSD cache is a card of its own after the cache's: no row of it under the cache's switch");
  pin(unset.includes('class="mdisk mdisk--work mdisk--bad" data-t="node-strata"') && !apart.includes("mdisk--bad"), "none chosen, the card is red; chosen, it is not");
  const movingWork = draw({ ...FACTS, work: { dir: "/ssd/cache", chosen: true, bytes: 0 }, moving: { what: "work", to: "/ssd/b", doneBytes: 1, totalBytes: 2 } });
  const movingCache = draw({ ...FACTS, work: { dir: "/ssd/cache", chosen: true, bytes: 0 }, moving: { what: "cache", to: "/hdd/c", doneBytes: 1, totalBytes: 2 } });
  pin(movingWork.slice(movingWork.indexOf('data-t="node-strata"')).includes("node-cache-moving")
      && !movingCache.slice(movingCache.indexOf('data-t="node-strata"')).includes("node-cache-moving"),
      "a move stands in the card of the folder that moves");
}

// ── a move under way, and one that failed ──
{
  const moving = { what: "cache", to: "/mnt/hdd/cache", doneBytes: 3 * GB, totalBytes: 12 * GB };
  const html = draw({ ...FACTS, moving });
  pin(html.includes('data-t="node-cache-moving" data-t-id="h1" data-t-state="cache"') && html.includes("Moving the model cache to /mnt/hdd/cache: 3.00\u00a0GiB of 12.0\u00a0GiB")
      && html.includes('data-live-moveshare style="width: 25%"'), "a move says what moves where and how far, with its bar");
  pin(!draw(FACTS).includes("node-cache-moving") && !draw({ ...FACTS, moving: { what: "else", to: "/x", doneBytes: 1, totalBytes: 2 } }).includes("node-cache-moving"),
      "negative: no move, or one the board cannot read, draws nothing");
  pin(draw({ ...FACTS, moveError: "x/two.bin: no space" }).includes("The last move did not happen: x/two.bin: no space. The old folder stays as it was."), "the words of a move that failed stay until the next");
  pin(!draw({ ...FACTS, moveError: "" }).includes("node-cache-move-error"), "negative: no words, no line");
  const fp = (facts) => ModelCacheLine.of(node(facts)).fingerprint();
  pin(fp({ ...FACTS, moving }) === fp({ ...FACTS, moving: { ...moving, doneBytes: 9 * GB } }) && fp({ ...FACTS, moving }) !== fp(FACTS),
      "how far a move is never redraws the page; a move starting or ending does");
}

// ── the live patch ──
{
  const seg = () => ({ style: { width: "" } });
  const disk = [seg(), seg()], share = seg(), words = { textContent: "" };
  const bar = { querySelectorAll: () => disk };
  const el = { querySelector: (sel) => ({ "[data-live-diskbar]": bar, "[data-live-movewords]": words, "[data-live-moveshare]": share })[sel] || null };
  ModelDisk.patch(el, node({ ...FACTS, managedBytes: 200 * GB, moving: { what: "work", to: "/mnt/x", doneBytes: 1 * GB, totalBytes: 4 * GB } }));
  eq([disk[0].style.width, disk[1].style.width, share.style.width, words.textContent], ["40%", "20%", "25%", "Moving the engines' SSD cache to /mnt/x: 1.00\u00a0GiB of 4.00\u00a0GiB"],
     "the bar's shares, a move's share and its words are written in place");
  const one = [seg()];
  ModelDisk.patch({ querySelector: (sel) => (sel === "[data-live-diskbar]" ? { querySelectorAll: () => one } : null) }, node(FACTS));
  eq(one[0].style.width, "", "negative: a bar whose parts came or went is not patched — the fingerprint draws it again");
  ModelDisk.patch(null, node(FACTS));
  pass.push("negative: no element, no patch, no throw");
  const held = { textContent: "used 2.00\u00a0GiB" }, models = { textContent: "models take 1.00\u00a0GiB" };
  const work = { querySelector: (sel) => ({ "[data-live-workbytes]": held, "[data-live-workmodels]": models })[sel] || null };
  ModelDisk.patch(work, node({ ...FACTS, work: { dir: "/ssd/cache", chosen: true, bytes: 40 * GB, modelsBytes: 38 * GB } }));
  eq([held.textContent, models.textContent], ["used 40.0\u00a0GiB", "models take 38.0\u00a0GiB"],
     "what the SSD cache holds is written in place as a copy grows — with the words that say what each figure is, as the drawing says them (issue #91)");
  ModelDisk.patch(work, node({ ...FACTS, work: { dir: "/ssd/cache", chosen: true } }));
  eq([held.textContent, models.textContent], ["used 40.0\u00a0GiB", "models take 38.0\u00a0GiB"], "negative: figures not said leave the last ones, never an empty or a zero");
}

// ── the clicks ──
{
  const DIR = "/api/topology/client-llama/cache-dir", WORK = "/api/topology/client-llama/cache-work";
  const chosenCache = { ...FACTS, dir: "/mnt/hdd/cache", dirChosen: true, managedBytes: 30 * GB, keepsLastCopies: true };
  // A copy the library lacks keeps the folder it is in: the window says so before the press, and the answer names it (a scout of 2.82).
  const KEEPS = "If the library does not have one of the copies, the folder and all its files stay, and the caravan names that copy.";
  const OLD_SCOUT = "The scout of this machine is an old one: when it deletes, it does not check whether the library has the copies. Update the scout first.";
  const KEPT = { __status: 409, error: "h1: stays", key: "modelFolderKeepsCopies", params: { none: "a-Q4" } };
  const KEPT_WORDS = "The folder stays, and nothing was deleted. The library does not have the file: a-Q4. Move the folder together with its files.";
  st.setTopology({ nodes: [node(chosenCache)] });
  reset();
  globalThis.__fetchReply[DIR] = { ok: true, result: { ok: true, dir: "/home/u/llama-model-cache", removed: 4, freedBytes: 30 * GB } };
  await ModelCacheLine.removeFolder("h1", refresh);
  eq([asked[0].message, asked[0].opts.title, asked[0].opts.confirmLabel],
     [`On Box, the model cache goes back to /home/u/llama-model-cache, and what the caravan downloaded into /mnt/hdd/cache (30.0\u00a0GiB) is deleted. ${KEEPS} An assembly brings its model again when it starts.`,
      "Remove this folder of the model cache?", "Remove"], "⟦close⟧ asks first, naming where the cache goes back to and what goes");
  eq(sent(), [{ path: DIR, body: { hostId: "h1", path: "", how: "delete" } }], "yes: the folder is removed, its files deleted");
  eq(spoken, ["The model cache of Box is in /home/u/llama-model-cache now · Freed 30.0\u00a0GiB · files deleted: 4"], "and the operator is told");
  reset();
  globalThis.__fetchReply[DIR] = KEPT;
  await ModelCacheLine.removeFolder("h1", refresh);
  eq([spoken, refreshes.length], [[KEPT_WORDS], 1], "a folder with a copy the library lacks stays: said in the page's words, the copy named");
  reset();
  st.setTopology({ nodes: [node({ ...chosenCache, keepsLastCopies: undefined })] });
  answer = false;
  await ModelCacheLine.removeFolder("h1", refresh);
  pin(asked[0].message.includes(`is deleted. ${OLD_SCOUT} An assembly`), "negative: a scout of before deletes any copy, and the window says that");
  st.setTopology({ nodes: [node(chosenCache)] });
  reset();
  answer = false;
  await ModelCacheLine.removeFolder("h1", refresh);
  pin(asked.length === 1 && sent().length === 0, "negative: no — nothing goes");
  reset();
  st.setTopology({ nodes: [node(FACTS)] });
  await ModelCacheLine.removeFolder("h1", refresh);
  pin(asked.length === 0 && sent().length === 0, "negative: a folder nobody chose is not removed, and nothing is asked");

  reset();
  typed = " /mnt/nvme/ssd-cache ";
  globalThis.__fetchReply[WORK] = { ok: true, result: { ok: true, dir: "/mnt/nvme/ssd-cache", chosen: true, removed: 0, freedBytes: 0 } };
  await ModelCacheLine.chooseWork("h1", refresh);
  eq([prompted[0].message, prompted[0].opts.value, prompted[0].opts.placeholder],
     ["Folder for the SSD cache on Box — the full path on that machine. Choose a fast disk (SSD): the engines that need it stall on an HDD.", "", "/mnt/nvme/caravan/ssd-cache"],
     "Choose… asks the folder, empty while none is chosen, and says what disk to choose");
  pin(choiceAsked.length === 0, "nothing made yet: nothing to carry, and no choice asked");
  eq(sent(), [{ path: WORK, body: { hostId: "h1", path: "/mnt/nvme/ssd-cache", how: "delete" } }], "the folder goes to the controller, trimmed");
  eq(spoken, ["The SSD cache on Box goes to /mnt/nvme/ssd-cache"], "and the operator is told where it goes — and nothing of a deletion that did not happen");

  const setWork = { ...FACTS, keepsLastCopies: true, work: { dir: "/mnt/nvme/ssd-cache", chosen: true, bytes: 2 * GB } };
  st.setTopology({ nodes: [node(setWork)] });
  reset();
  typed = "/mnt/fast/ssd-cache";
  globalThis.__fetchReply[WORK] = { ok: true, result: { ok: true, moving: true, dir: "/mnt/fast/ssd-cache", totalBytes: 2 * GB, files: 3 } };
  await ModelCacheLine.chooseWork("h1", refresh);
  eq([prompted[0].opts.value, choiceAsked[0].message, choiceAsked[0].opts.title, choiceAsked[0].opts.detail],
     ["/mnt/nvme/ssd-cache", "The old folder holds 2.00\u00a0GiB of the caravan's files. Move them to the new folder, or delete them? Deleting works only when the library has every copy. "
      + "Otherwise the cache stays in the old folder, and the caravan names the copies the library does not have.", "Move the SSD cache?", "/mnt/nvme/ssd-cache → /mnt/fast/ssd-cache"],
     "Change…: the present folder in the box, then whether the files go with it");
  eq(sent()[0].body, { hostId: "h1", path: "/mnt/fast/ssd-cache", how: "move" }, "moving them is sent");
  eq(spoken, ["Moving 2.00\u00a0GiB to /mnt/fast/ssd-cache: the page shows how far it is"], "a move under way is said as one");
  reset();
  typed = "/mnt/nvme/ssd-cache";
  await ModelCacheLine.chooseWork("h1", refresh);
  pin(sent().length === 0 && choiceAsked.length === 0, "negative: the folder it is in — nothing asked, nothing sent");

  reset();
  globalThis.__fetchReply[WORK] = { ok: true, result: { ok: true, dir: "/home/u/llama-model-cache", chosen: false, removed: 3, freedBytes: 2 * GB } };
  await ModelCacheLine.removeWork("h1", refresh);
  eq(asked[0].message, "On Box, the models of the engines and of on-demand groups and what the assemblies made in /mnt/nvme/ssd-cache (2.00\u00a0GiB) are deleted. Until a folder is chosen again, the engines that need it do not start and on-demand groups do not answer. The folder itself and anything else in it stay. " + KEEPS,
     "⟦close⟧ by the SSD cache asks first, naming what goes — the engines' models too — and that the engines that need it stop starting");
  eq(sent(), [{ path: WORK, body: { hostId: "h1", path: "", how: "delete" } }], "yes: the folder is removed");
  eq(spoken, ["Box has no SSD cache folder: until one is chosen, the engines that need it do not start and on-demand groups do not answer · Freed 2.00\u00a0GiB · files deleted: 3"], "and the operator is told the engines and the groups wait");
  reset();
  globalThis.__fetchReply[WORK] = KEPT;
  await ModelCacheLine.removeWork("h1", refresh);
  eq([spoken, refreshes.length], [[KEPT_WORDS], 1], "a copy the library lacks keeps the SSD cache's folder as well");
  reset();
  st.setTopology({ nodes: [node(FACTS)] });
  await ModelCacheLine.removeWork("h1", refresh);
  pin(asked.length === 0 && sent().length === 0, "negative: nothing chosen, nothing to remove");
  reset();
  typed = "/mnt/nvme/ssd-cache";
  globalThis.__fetchReply[WORK] = { __status: 502, error: "h1: the SSD cache does not move while a cell keeps its files there: :22009 — stop it first" };
  await ModelCacheLine.chooseWork("h1", refresh);
  pin(spoken.length === 1 && spoken[0].includes(":22009 — stop it first") && refreshes.length === 1, "negative: the scout refuses — its words, the cell named, are said");

  const LIMIT = "/api/topology/client-llama/cache-work-budget";
  st.setTopology({ nodes: [node({ ...FACTS, work: { dir: "/ssd/cache", chosen: true, bytes: 0, budgetBytes: 300 * GB } })] });
  const box = (value) => ({ value, disabled: false, dataset: { cacheWorkBudget: "h1" }, blur() {} });
  reset();
  globalThis.__fetchReply[LIMIT] = { ok: true, result: { ok: true, budgetBytes: 500 * GB, removed: 0, freedBytes: 0, waiting: false } };
  await ModelCacheLine.setWorkBudget(box(" 500 "), refresh);
  eq(sent(), [{ path: LIMIT, body: { hostId: "h1", budgetBytes: 500 * GB } }], "the limit in GB goes to the controller in bytes");
  eq(spoken, ["Models in the SSD cache on Box may take up to 500\u00a0GiB"], "and the operator is told");
  reset();
  globalThis.__fetchReply[LIMIT] = { ok: true, result: { ok: true, budgetBytes: 300 * GB, removed: 2, freedBytes: 70 * GB, waiting: false } };
  await ModelCacheLine.setWorkBudget(box(""), refresh);
  eq(sent()[0].body, { hostId: "h1", budgetBytes: null }, "an empty box gives the folder its own limit back");
  eq(spoken, ["Models in the SSD cache on Box may take up to 300\u00a0GiB · Freed 70.0\u00a0GiB · files deleted: 2"], "what a lower limit deleted is said");
  for (const bad of ["0", "2.5", "x"]) {
    reset();
    const b = box(bad);
    await ModelCacheLine.setWorkBudget(b, refresh);
    pin(sent().length === 0 && spoken[0] === "The SSD cache limit is a whole number of GiB, 1 or more" && b.value === "300", `negative: ${bad} is no limit — said, nothing sent, the box back to 300`);
  }
  reset();
  globalThis.__fetchReply[LIMIT] = { __status: 502, error: "h1: budgetBytes must be a whole number of bytes" };
  const refused = box("9");
  await ModelCacheLine.setWorkBudget(refused, refresh);
  pin(spoken[0].includes("budgetBytes must be") && refused.value === "300" && refreshes.length === 1, "negative: the scout refuses — its words, the box back");
}

// ── the wiring ──
{
  const fs = await import("node:fs");
  // The files go by their names: the text of all of them is over what one environment variable may hold on Linux (128 KiB).
  const nodes = JSON.parse(process.env.BOARD_FILES).map((rel) => `// ---- ${rel}\n` + fs.readFileSync(new URL(`../${rel}`, import.meta.url), "utf8")).join("\n");
  const render = fs.readFileSync(new URL("../static/js/topology-render.js", import.meta.url), "utf8");
  pin(/disk: ModelDisk\.of\(n, MACHINE_MODELS\.picked, ui\.accountRole === "admin"\)\.html\(\)/.test(nodes) && !/disk: ModelCacheLine\.of\(n\)\.html\(\)/.test(nodes), "the machine's page draws the block for the picked model (issue #35); the board's card keeps its line");
  pin(/ModelDisk\.patch\(nodeEl, n\)/.test(render), "the render's live patch writes the bar and a move's progress");
}

// ── the words ──
{
  const langs = JSON.parse(process.env.LANGS), keys = JSON.parse(process.env.KEYS);
  const holes = (s) => [...String(s).matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");
  const want = { modelDiskWorkPrompt: "host", modelDiskWorkSet: "dir,host", modelDiskWorkRemoveConfirm: "folder,host,last,size", modelDiskWorkRemoved: "host",
                 modelDiskWorkShort: "free,room", modelDiskWorkModels: "size", modelDiskWorkUsed: "size", modelDiskWorkDiskFree: "free,total", modelDiskWorkOutside: "size", modelCacheLimitMax: "size",
                 modelDiskWorkLimitSet: "host,size", modelDiskWorkFast: "", modelDiskWorkHdd: "", modelDiskWorkWear: "",
                 modelDiskCacheRemoveHelp: "dir", modelDiskCacheRemoveConfirm: "dir,folder,host,last,size", modelDiskCarryQuestion: "last,size", modelDiskMoveStarted: "dir,size",
                 modelDiskMoving: "done,to,total,what", modelDiskMoveFailed: "words" };
  const lacking = [], wrong = [], same = [];
  for (const lang of langs) {
    const m = (await import(`../static/js/i18n/${lang}.js`)).default;
    for (const key of keys) {
      if (!m[key]) { lacking.push(`${lang}.${key}`); continue; }
      if (lang !== "en" && m[key] === en[key]) same.push(`${lang}.${key}`);
      if (key in want && holes(m[key]) !== want[key]) wrong.push(`${lang}.${key}: ${holes(m[key])}`);
    }
  }
  // #772. The folder keeps the models of on-demand groups too: whoever removes it, or sees that none is chosen, reads what becomes of the groups.
  const groups = { ru: "групп[аы]? по запросу", en: "on-demand groups", de: "Gruppen nach Bedarf", es: "grupos bajo demanda", ar: "مجموعات عند الطلب", zh: "按请求的组" };
  const silent = [];
  for (const lang of langs) {
    const m = (await import(`../static/js/i18n/${lang}.js`)).default;
    for (const [key, times] of [["modelDiskWorkRemoveHelp", 2], ["modelDiskWorkRemoveConfirm", 2], ["modelDiskWorkRemoved", 1], ["modelDiskWorkUnset", 1]])
      if ((m[key].match(new RegExp(groups[lang], "g")) || []).length !== times) silent.push(`${lang}.${key}`);
  }
  eq(silent, [], "the groups are named in every language: what is deleted of theirs, and that they answer nobody until a folder is chosen");
  eq(lacking, [], `all ${keys.length} words exist in all ${langs.length} languages`);
  eq(wrong, [], "every language fills the holes the code fills, and no other");
  eq(same, [], "no language is left with the English text");
  eq(Object.entries(want).filter(([key, h]) => holes(en[key]) !== h).map(([key]) => key), [], "and the English words have exactly those holes");
}


const quant = {name: "Gemma/owner/Q8_0", bytes: 10, files: ["Gemma/owner/Q8_0/one.gguf"], completeFiles: 1, totalFiles: 2, progressParts: 1.5, complete: false, loading: false, inUse: false};
const inventoryNode = {id: "inventory-host", name: "Inventory host", modelCache: {keep: 1, work: {dir: "/fast", chosen: true, inventory: [quant]}}};
// A report must reach both the size and the partial-file bar without interrupting the rest of syncTopologyLive (#696).
{
  const size = { textContent: "old" }, bar = { value: 0 };
  const element = { dataset: { workQuant: quant.name }, querySelector: sel => ({ "[data-live-quantbytes]": size, progress: bar })[sel] };
  const root = { querySelector: () => null, querySelectorAll: sel => sel === "[data-work-quant]" ? [element] : [] };
  const report = inventory => ModelDisk.patch(root, node({ ...FACTS, work: { dir: "/fast", chosen: true, inventory } }));
  report([{ ...quant, bytes: 5 * GB }]);
  eq([size.textContent, bar.value], ["5.00\u00a0GiB", 1.5], "a live quant shows its binary size and partial progress");
  report([{ ...quant, bytes: 12 * GB, progressParts: 1.75 }]);
  report([]);
  eq([size.textContent, bar.value], ["12.0\u00a0GiB", 1.75], "the next reading advances both, a missing row cannot overwrite them");
}
const inventory = ModelDisk.of(inventoryNode).inventoryHtml();
pin(inventory.includes("<strong>Gemma</strong>") && inventory.includes("owner/<wbr>Gemma") && inventory.includes("Q8_0") && inventory.includes("is-shut") && !inventory.includes("<progress"),
    "issue #35: nothing picked — the quant folds to its head (model, quant, state, size stay), no progress under it");
pin(!inventory.includes("<strong>Gemma/owner</strong>") && inventory.includes('class="mdisk-quant-repo"'),
    "issue #37: the name reads as the Models list reads it — model in the head, author/model small under it; the inverted model/author is gone");
pin(!ModelDisk.of({ ...inventoryNode, modelCache: { ...inventoryNode.modelCache, work: { ...inventoryNode.modelCache.work, inventory: [{ ...quant, name: "Solo/Q8_0" }] } } }).inventoryHtml().includes("mdisk-quant-repo"),
    "negative: a quant whose path names no author gets no repository line, not an empty one");
pin(ModelDisk.of(inventoryNode, "Gemma").inventoryHtml().includes('value="1.5"'), "incomplete quant: the picked model's row stands open with its measured partial-file progress");
pin(ModelDisk.of(inventoryNode, "Gemma").inventoryHtml().includes("is-picked") && !ModelDisk.of(inventoryNode, "Gemma").inventoryHtml().includes("is-shut"),
    "issue #35: the picked model's row is lit and open");
{
  const two = { ...inventoryNode, modelCache: { ...inventoryNode.modelCache, work: { ...inventoryNode.modelCache.work,
    inventory: [quant, { ...quant, name: "Other/owner/Q4_0", complete: true }] } } };
  const html = ModelDisk.of(two, "Gemma").inventoryHtml();
  pin(html.includes('data-work-quant="Other/owner/Q4_0"') && html.match(/data-work-quant="Other\/owner\/Q4_0"[^>]*class="[^"]*is-shut/) === null
      ? html.includes("is-shut") && html.includes("Q4_0") && html.includes("Ready") : false,
      "issue #35: the other model stays folded, its quant and state still said in the head");
  const shutPrint = ModelCacheLine.of(two).fingerprint();
  ModelCacheLine.workQuantOpen.add("Other/owner/Q4_0");
  const opened = ModelDisk.of(two, "Gemma").inventoryHtml();
  pin(!opened.match(/data-work-quant="Other\/owner\/Q4_0" class="mdisk-quant is-shut"/) && opened.includes("is-picked"),
      "a press of the caret unfolds the other quant; the fold lives in ModelCacheLine.workQuantOpen");
  pin(ModelCacheLine.of(two).fingerprint() !== shutPrint,
      "issue #125: a quant unfolded moves the fingerprint too — the redraw its caret asks for draws it open");
  ModelCacheLine.workQuantOpen.delete("Other/owner/Q4_0");
  ModelCacheLine.workQuantOpen.add("Elsewhere/owner/Q2_K");
  pin(ModelCacheLine.of(two).fingerprint() === shutPrint, "negative: a quant this machine does not hold moves nothing");
  ModelCacheLine.workQuantOpen.delete("Elsewhere/owner/Q2_K");
  const notYet = ModelDisk.of(inventoryNode, "Absent").inventoryHtml();
  pin(notYet.includes('data-work-quant="Absent"') && notYet.includes("is-picked") && notYet.includes(en.modelDiskWorkNotYet),
      "issue #35: a picked model the folder does not hold yet is said as not on disk yet, lit, beside the folded rest");
}
pin(!ModelDisk.of({...inventoryNode, modelCache: {...inventoryNode.modelCache, work: {...inventoryNode.modelCache.work, inventory: [{...quant, complete: true}]}}}).inventoryHtml().includes("<progress"), "complete quant: progress bar disappears");
pin(inventory.includes('data-machine-model-choose="Gemma"') && inventory.includes('aria-pressed="false"')
    && ModelDisk.of(inventoryNode, "Gemma").inventoryHtml().includes('aria-pressed="true"'),
    "issue #38: the fast-cache row's name wears the Models list's pick handle (the model, not the quant path), pressed while picked — one pick for both sides");
pin(!inventory.includes('data-machine-model-choose="Gemma/owner/Q8_0"'),
    "negative: the pick handle names the model, not the whole quant path");
pin(ModelDisk.of({...inventoryNode, modelCache: {...inventoryNode.modelCache, work: {...inventoryNode.modelCache.work, inventory: [{...quant, inUse: true}]}}}).inventoryHtml().includes(" disabled"), "live quant cannot be deleted");
const absent = ModelDisk.of({id: "old", modelCache: {keep: 1, work: {dir: "/fast", chosen: true}}}).inventoryHtml();
pin(absent.includes(en.cacheQuantUnknown), "missing inventory is unknown, not an empty cache");

reset(); st.setTopology({nodes: [inventoryNode]});
answer = false;
await ModelCacheLine.deleteWorkQuant("inventory-host", quant.name, refresh);
const LOOK = {path: `/api/topology/client-llama/cache-work-pair?hostId=inventory-host&name=${encodeURIComponent(quant.name)}`, body: null};
eq(sent(), [LOOK], "declining cached quant deletion sends nothing but the question that came before it");
reset(); answer = true;
await ModelCacheLine.deleteWorkQuant("inventory-host", quant.name, refresh);
eq(sent()[0], LOOK, "the machine says first what the library has of it");
eq(sent()[1], {path: "/api/topology/client-llama/cache-work-delete", body: {hostId: "inventory-host", name: quant.name, expectBytes: quant.bytes, expectFiles: quant.files}}, "confirmed deletion sends exactly the displayed snapshot");
// ── the engine's own data folders (issue #258): shown and weighed, never touched ──
{
  const mtp = { dir: "/home/u/Strata-data/mtp", exists: true, bytes: 6.5 * GB, files: 12 };
  const gone = { dir: "/home/u/Strata-data/gone", exists: false };
  const data = { dirs: [mtp, gone], bytes: 6.5 * GB, files: 12 };
  const facts = { ...FACTS, engineData: data };
  const html = draw(facts);
  pin(html.includes('data-t="node-engine-data" data-t-id="h1"') && html.includes(">Engine data · 6.50\u00a0GiB</span>"),
      "the engine data card stands with its name and the total weight the scout said");
  pin(html.includes('<code class="mdisk-path" dir="ltr">/home/u/Strata-data/mtp</code>') && html.includes(">6.50\u00a0GiB · "),
      "each folder's path whole, with its weight and its file count");
  pin(html.includes('<span class="mdisk-warn">the folder is gone</span>'), "a folder that is gone is named as gone, in red — not weighed as zero");
  pin(html.includes('data-engine-data="h1"') && !html.includes("data-engine-data-remove"),
      "one button names the list; no remove, no move: the caravan never touches these folders");
  pin(!draw(FACTS).includes("node-engine-data"), "negative: a scout from before the folders gets no card");
  const empty = draw({ ...FACTS, engineData: { dirs: [] } });
  pin(empty.includes("No folders named: what the engines wrote outside the library is not shown") && empty.includes(">Name…</button>"),
      "nothing named: the words say so, and the button is Name…");
  pin(!empty.includes("· 0.00\u00a0GiB"), "negative: no made-up total for folders nobody named");
  const odd = draw({ ...FACTS, engineData: { dirs: [{ dir: "relative", exists: true }, { dir: "/no-standing" }, null] } });
  pin(odd.includes("No folders named"), "a row without a path or without its standing is no fact");
  // The list asked, comma-separated; an empty list forgets; a step back sends nothing; the same list sends nothing.
  reset(); st.setTopology({ nodes: [node(facts)] });
  typed = "/home/u/Strata-data/packs, /home/u/Strata-data/mtp";
  await ModelCacheLine.nameEngineData("h1", refresh);
  eq(sent(), [{ path: "/api/topology/client-llama/engine-data", body: { hostId: "h1", dirs: ["/home/u/Strata-data/packs", "/home/u/Strata-data/mtp"] } }],
     "the named list is sent as the scout takes it, in the order typed");
  pin(prompted[0].opts.value === "/home/u/Strata-data/mtp, /home/u/Strata-data/gone", "the prompt offers the list as it stands");
  reset(); st.setTopology({ nodes: [node(facts)] });
  typed = "";
  await ModelCacheLine.nameEngineData("h1", refresh);
  eq(sent(), [{ path: "/api/topology/client-llama/engine-data", body: { hostId: "h1", dirs: [] } }], "an empty list forgets the folders");
  reset(); st.setTopology({ nodes: [node(facts)] });
  typed = null;
  await ModelCacheLine.nameEngineData("h1", refresh);
  eq(sent(), [], "negative: a step back sends nothing");
  reset(); st.setTopology({ nodes: [node(facts)] });
  typed = "/home/u/Strata-data/mtp, /home/u/Strata-data/gone";
  await ModelCacheLine.nameEngineData("h1", refresh);
  eq(sent(), [], "negative: the same list sends nothing");
  reset(); st.setTopology({ nodes: [node(FACTS)] });
  await ModelCacheLine.nameEngineData("h1", refresh);
  eq(sent(), [], "negative: a scout from before the folders is asked nothing");
  // The binding finds the button by its hook, as the other folder buttons.
  reset(); st.setTopology({ nodes: [node(facts)] });
  const btn = { dataset: { engineData: "h1" }, addEventListener: (ev, fn) => { btn.click = fn; } };
  ModelCacheLine.bind({ querySelectorAll: (sel) => (sel === "[data-engine-data]" ? [btn] : []) }, refresh);
  typed = null;
  btn.click({ stopPropagation() {} });
  await new Promise((resolve) => setImmediate(resolve));
  pin(prompted.length === 1, "the hook names the list: a press asks for it");
  // The weight is drawn again when it changes: an engine writes at a setup, not with every serving chunk.
  const before = ModelCacheLine.of(node(facts)).fingerprint();
  const after = ModelCacheLine.of(node({ ...facts, engineData: { ...data, bytes: 7 * GB, dirs: [{ ...mtp, bytes: 7 * GB }, gone] } })).fingerprint();
  pin(before !== after, "the folders' weight changes the fingerprint: the card is drawn again");
  pin(ModelCacheLine.of(node(facts)).fingerprint() === before, "the same report keeps the fingerprint");
}

// #695. Both ledgers share a disk only when the mount confirms it.
{
  reset();
  const disk = { totalBytes: 916*GB, freeBytes: 183*GB, mount: "/data", device: "d" };
  const row = (name, size, extra = {}) => ({ name, bytes: size*GB, files: [name+"/m.gguf"], inUse:false, loading:false, held:false, complete:true, ...extra });
  const cache = row("cached/x", 10), active = row("live/y", 12, {inUse:true}), promised = row("held/z", 5, {held:true});
  const facts = {...FACTS, dir:"/data/cache", reserveBytes:20*GB, disk, modelsBytes:13*GB, madeBytes:2*GB,
    copies:{files:cache.files}, inventory:[cache], work:{chosen:true,dir:"/data/work",disk,modelsBytes:17*GB,madeBytes:GB,inventory:[promised, active]}};
  const html = draw(facts);
  pin(html.includes(`⟦info⟧ <bdi>${en.diskPolicy}</bdi>`), "the shared drawer labels the policy with one decorative icon");
  pin(!draw({...facts,off:true}).includes("data-cache-fold"), "shared storage never gets the old off switch fold");
  pin(draw({...facts,disk:null}).includes(`⟦warn⟧ <bdi>${en.diskNoReading}</bdi>`), "missing measurement keeps the warning and explanation");
  pin(draw({...facts,modelsBytes:GB}).includes(`⟦warn⟧ <bdi>${en.modelCacheHead} · ${en.diskPartial}</bdi>`), "a contradictory total is a warning");
  pin(!/data-cache-(work-)?budget|data-cache-keep/.test(html + ModelCacheLine.of(node(facts)).html()), "new scout has no folder limit, including the card");
  pin(html.includes("163\u00a0GiB") && html.match(/data-disk-space=/g)?.length === 1, "183 free less one 20\u00a0GiB reserve");
  pin(html.includes("3\u00a0GiB") && html.includes(en.diskUnlisted), "models without a group stay separate from service files");
  pin(html.indexOf("live/y") < html.indexOf("cached/x") && !html.includes("data-work-quant-delete"), "active first, held and active cannot be deleted");
  const apart = draw({...facts,work:{...facts.work,disk:{...disk,mount:"/second",freeBytes:9*GB}}});
  pin(apart.match(/data-disk-space=/g)?.length === 2 && apart.includes("0\u00a0GiB"), "two equal-size disks, no negative available space");
  pin(draw({...facts,modelsBytes:GB}).includes(en.diskPartial), "inconsistent inventory is labelled");
  pin(draw({...facts,disk:null,work:null}).includes(en.diskNoReading), "unknown disk is not zero");
  pin(!/data-cache-clear|data-disk-choose|data-disk-check/.test(ModelDisk.of(node(facts), "", false).html()), "viewer cannot mutate or run checks");
  eq(sent(), [], "drawing performs no requests");
  const { DiskPlan } = await import("../static/js/disk-plan.js");
  const file = "new/a/m.gguf", companion = cache.files[0];
  const source = {line:ModelCacheLine.of(node(facts)), runner:{modelFiles:["main","draft","extra"]}, config:{main:file,draft:companion,extra:file},
    cacheModels:true,file, rows:[{path:file,size:200*GB},{path:companion,size:10*GB}]};
  const plan = (options={}) => new DiskPlan({...source,...options}).request();
  eq(plan(),{hostId:"h1",how:"preview",path:"/data",shelf:"cache",needBytes:200*GB,files:[file,companion]}, "existing companion protected and shared file counted once");
  eq(plan({runner:{...source.runner,workFolder:true}}).needBytes,210*GB,"other shelf is not a local copy");
  const own = {runner:{...source.runner,workFolder:true}, ownLine:{refusal:null,modelField:"main"}};
  eq(plan(own),{hostId:"h1",how:"preview",path:"/data",shelf:"cache",needBytes:200*GB,files:[file]},"an engine ID's own line takes its model alone from the regular cache");
  eq(plan({...own,cacheModels:false}),null,"a library start needs no disk preview");
  eq(plan({...own,group:true,cacheModels:false}).shelf,"work","the group keeps the model on its SSD");
  eq(plan({...own,group:null}),null,"an unknown group is no proof of either shelf");
  for(const change of [{rows:[]},{rows:[{path:file,size:null}]},{file:"other"},{config:{main:file,draft:"/etc/local"}},{line:ModelCacheLine.of(node(FACTS))},
    {line:ModelCacheLine.of(node({...facts,inventory:[{...cache,files:[companion,"x/y"]}]}))}]) {
    eq(plan(change),null,"ambiguous selection, group, path, legacy or missing size blocks preview");
  }
  eq(plan({runner:{...source.runner,ownCompanions:["missing"]}}),null,"controller-resolved paths cannot be guessed");
  eq(plan({line:ModelCacheLine.of(node({...facts,modelsBytes:1}))}),null,"contradictory inventory blocks any estimate");
  eq(plan({config:{main:companion},file:companion}).needBytes,0,"a complete hit needs zero new bytes");
  // #699. The drawer and the rack show the same usable groups, but the plan must inspect the whole report.
  const { DiskShelf } = await import("../static/js/disk-shelf.js");
  const { RackDisk } = await import("../static/js/rack-disk.js");
  const { ShelfLanes } = await import("../static/js/machine-head.js");
  // Both copies are protected by a request. Only one is open in the process.
  {
    const file = "speech/q/m.gguf", other = "speech/q/part.gguf";
    const idle = {file,bytes:GB,inUse:false,lastRun:null}, live = {...idle,inUse:true};
    const copy = row("speech/q",1,{inUse:true,fileFacts:[idle]});
    const copies = (left,right) => ({...facts,inventory:[left],work:{...facts.work,inventory:[right]}});
    const listed = (left,right) => new DiskShelf({line:ModelCacheLine.of(node(copies(left,right))),admin:true}).list().body;
    const used = {...copy,held:true,fileFacts:[live]};
    const both = listed(copy,used);
    eq(both.split(en.cacheQuantInUse).length-1,1,"same name and protection, only the running copy is in use");
    pin(both.startsWith('<details class="ds-row ds-used" data-disk-part="work/speech/q"') && both.includes(en.diskProtected),
      "actual work copy first and protected cache copy clearly labelled");
    const swapped = listed(used,copy);
    pin(swapped.includes(en.diskProtected) && !swapped.includes("ds-used\" data-disk-part=\"work") && !swapped.includes("data-work-quant-delete"),
      "inactive protected copy has neither the usage highlight nor a delete action");
    const line = ModelCacheLine.of(node(copies(used,copy)));
    pin(line.workInventory[0].inUse && !line.canDelete(line.workInventory[0]) && copy.inUse,"the deletion guard still sees the original protection");
    const splitCopy = {...copy,files:[file,other],bytes:2*GB,fileFacts:[{...live,file:other},idle]};
    pin(listed(copy,splitCopy).includes('ds-used" data-disk-part="work/'),"one live part suffices regardless of file order");
    for (const fileFacts of [[],[idle],[idle,{...live,file:"different/path"}],[idle,{file:other}],[null]]) {
      const partial = listed(copy,{...splitCopy,fileFacts});
      pin(!partial.includes("ds-used") && !partial.includes(en.cacheQuantReady) && partial.includes(en.diskProtected),
        "partial readings cannot turn request protection into proven activity or permission");
    }
    const loading = listed({...copy,loading:true},{...copy,held:true});
    pin(loading.includes(en.diskHeld) && loading.includes(en.cacheQuantLoading) && !loading.includes("ds-used"),"held and loading keep their labels");
    pin(listed(copy,{...copy,fileFacts:undefined}).includes('ds-used" data-disk-part="work/'),"older report retains group usage");
    eq(sent(),[],"status, sort and file inspection do not run commands");
  }
  const zero = row("empty/q",0);
  for (const key of ["cache","work"]) {
    for (const broken of [{bytes:undefined}, {files:undefined}, {files:null}, {bytes:-1}, {name:null}, {files:[null]}]) {
      const inventory = [zero, {...row("broken/q",0), ...broken}];
      const data = key==="cache" ? {...facts, inventory, modelsBytes:0,work:null}
        : {...facts,inventory:[],modelsBytes:0,work:{...facts.work,inventory,modelsBytes:0}};
      const line = ModelCacheLine.of(node(data));
      const view = new DiskShelf({line,admin:true}).list();
      const rack = RackDisk.lanes(ShelfLanes.of(node(data)),null,20*GB)[0].diskView;
      eq(view.count,"1 / 1","only the intact group is searchable in "+key);
      pin(view.body.includes(en.diskPartial) && !view.body.includes("broken/q"),"discarded groups never imply a complete ledger");
      eq(rack.files.map(f=>[f.name,f.bytes]),[[zero.files[0],0]],"rack and drawer agree on a true zero");
      pin(rack.table().includes(en.diskPartial),"the file detail records an incomplete inventory");
      eq(new DiskPlan({line}).missing(new Map(line.shelves).get(key),new Map()),null,"the displayed subset cannot prove an estimate");
      eq(new DiskPlan({line}).missing(key==="cache"?line.facts:line.work,new Map()),null,"raw incomplete ledger blocks an estimate");
    }
  }
  const absent = {...facts,inventory:undefined,work:null};
  const unseen = ModelCacheLine.of(node(absent));
  const missing = new DiskShelf({line:unseen}).list();
  pin(missing.count==="0 / 0" && missing.body.includes(en.diskPartial),"no ledger is not an empty ledger");
  eq(new DiskPlan({line:unseen}).missing(unseen.facts,new Map()),null,"no estimate without the ledger");
  const [unknown] = RackDisk.lanes(ShelfLanes.of(node(absent)),null,20*GB);
  eq(unknown.diskView.files.map(f=>[f.name,f.bytes]),[[companion,null]],"legacy list has a name but no measured size");
  pin(unknown.diskView.table().includes(en.diskPartial),"partial ledger labelled in the rack");
  eq(RackDisk.lanes(ShelfLanes.of(node({...facts,work:{...facts.work,disk:{...disk,mount:"/other"}}})),null,20*GB).length,2,
      "same device name does not override different mounts on a current scout");
  eq(sent(),[],"reading both views and rejecting a partial estimate sends nothing");
  const first="new/a/m-00001-of-00002.gguf", second="new/a/m-00002-of-00002.gguf";
  const split={file:first,config:{main:first},rows:[{path:first,size:13,parts:2,splitParts:[{index:1,bytes:6},{index:2,bytes:7}]}]};
  eq(plan(split).files,[first,second],"every split part protected");
  eq(plan(split).needBytes,13,"no double count of a split");
  eq(plan({...split,rows:[{path:first,size:13,parts:2}]}),null,"unknown split sizes cannot be estimated");
}

// The controller must receive only a disk selection or a read-only preview, never a deletion plan.
{
  const { DiskPlan } = await import("../static/js/disk-plan.js");
  const { DiskActions } = await import("../static/js/disk-actions.js");
  const { DiskShelf } = await import("../static/js/disk-shelf.js");
  const disk = {totalBytes:916*GB, freeBytes:183*GB, mount:"/data"};
  const file = "New/A/model.gguf", config = {main:file};
  const facts = {...FACTS, disk, inventory:[], copies:{files:[]}, reserveBytes:20*GB};
  const owner = ModelDisk.of(node(facts));
  const shelf = new DiskShelf(owner);
  const source = {line:owner.line, runner:{modelFiles:["main"]}, file, config, cacheModels:true, rows:[{path:file,size:200*GB}]};
  const plan = new DiskPlan(source);
  const candidates = [{file:"Old/q/first",shelf:"work",bytes:17.5*GB,lastRun:5},{file:"Old/r/next",shelf:"cache",bytes:Math.round(21.6*GB),lastRun:10}];
  const candidateBytes = candidates[0].bytes + candidates[1].bytes;
  const yes = {ok:true,disk,reserveBytes:20*GB,needBytes:200*GB,requiredBytes:37*GB,possible:true,candidates,candidateBytes,
    removeCount:2,missingBytes:0,remainingBytes:Math.round(22.1*GB)};
  const no = {...yes,needBytes:240*GB,requiredBytes:77*GB,possible:false,removeCount:0,missingBytes:77*GB-candidateBytes,remainingBytes:null};
  pin(plan.accepts(yes,plan.request()) && plan.accepts(no,{...plan.request(),needBytes:240*GB}),"both outcomes are typed and match the chosen disk");
  for (const change of [{disk:{...disk,mount:"/elsewhere"}},{missingBytes:null},{possible:false},{removeCount:0},{candidates:[{}]},{candidateBytes:null}])
    pin(!plan.accepts({...yes,...change},plan.request()),"never promise a partial or stale estimate");
  const { DiskOutcome } = await import("../static/js/disk-outcome.js");
  const names = {"box:c1":"acme/Finch · Q8_0","bay:c2":"Tern <9B> (Bay)","box:c3":"acme/Finch · Q8_0"};
  const actions = new DiskActions({}, {refresh,name:(mark)=>names[mark]});
  const said = (answer) => new DiskOutcome(answer,shelf).html(), outcome = said(yes);
  pin(outcome.startsWith("⟦done⟧ ") && said(no).startsWith("⟦warn⟧ "), "distinct symbols for a fit and a shortfall");
  pin(/^⟦done⟧ <bdi>[^<]*22\.1\u00a0GiB[^<]*<\/bdi>/.test(outcome) && outcome.indexOf("Old/q/first") < outcome.indexOf("Old/r/next"),"use scout order, show remaining bytes");
  pin(said(no).includes("37.9\u00a0GiB") && !said(no).includes(en.diskRemoval),"negative estimate promises no removals");
  // #763. Why a copy goes out of its turn, and every copy that does not match the library: what lies there, and what becomes of it.
  {
    const lone = (file,library,word,more={}) => ({shelf:"work",file,bytes:GB,library,word,neededBy:[],inUse:false,...more});
    const told = {...yes,candidates:[{...candidates[0],why:"other"},{...candidates[1],why:null}],alike:2,unknown:3,unpaired:[
      lone("Old/q/first","other","goes-first",{bytes:2*GB}), lone("Lost/q/waits","none","waits",{shelf:"cache"}),
      lone("Lost/q/needed","none","needed",{neededBy:["box:c1","bay:c2"]}), lone("Lost/q/moved","none","moved"),
      lone("Lost/q/doubt","none","unknown"), lone("Lost/q/later","none","a word of a later scout"),
      lone("Lost/q/busy","none","goes-first",{inUse:true}), lone("Lost/<q>/odd","none","waits"),
      lone("Lost/q/config","none","needed",{neededBy:["legacy"]}), lone("Lost/q/both","none","needed",{neededBy:["box:c1","legacy"]})]};
    const html = said(told);
    const rowOf = (file) => html.split("<li>").filter((row) => row.includes(`>${file}<`)).at(-1);
    // Each part keeps its own direction: beside Arabic words a number went to the far end of the line, away from its GiB.
    pin(html.includes(`Old/q/first</bdi> · <bdi>${en.diskWork}</bdi> · <bdi>17.5\u00a0GiB</bdi> · <bdi>${en.diskOtherFile}</bdi></li>`),"the reason stands in the row of the copy that goes");
    pin(html.includes(`Old/r/next</bdi> · <bdi>${en.modelCacheHead}</bdi> · <bdi>21.6\u00a0GiB</bdi></li>`),"an ordinary copy goes by its turn, with no reason beside it");
    for (const [why,word] of [["partial",en.cacheQuantIncomplete],["gone",en.diskNoFile]])
      pin(said({...yes,candidates:[{...candidates[0],why},candidates[1]]}).includes(`<bdi>17.5\u00a0GiB</bdi> · <bdi>${word}</bdi></li>`),`${why}, in words`);
    pin(html.includes(`<bdi>${en.diskUnpaired}</bdi> · <bdi>10</bdi> · <bdi>11\u00a0GiB</bdi></summary>`),"how many copies do not match the library, and what they take");
    pin(rowOf("Old/q/first").includes(en.diskOtherFile) && rowOf("Old/q/first").includes(en.diskGoesFirst),"another file in its place");
    pin(rowOf("Lost/q/waits").includes(en.modelCacheHead) && rowOf("Lost/q/waits").includes(en.diskNoFile) && rowOf("Lost/q/waits").includes(en.diskWaits),"no file, and it stays for now");
    pin(rowOf("Lost/q/needed").includes(`${en.diskNeeded}: <bdi dir="ltr">box:c1, bay:c2</bdi>`) && !html.includes("legacy"),"the assemblies it stays for");
    // #772. The controller's own launch config names a file too, by a mark of the wire: it is no assembly, and is said in words.
    const ownConfig = en.diskNeededByConfig.replace("'","&#39;");
    pin(rowOf("Lost/q/config").includes(` · <bdi>${ownConfig}</bdi></li>`) && !rowOf("Lost/q/config").includes(en.diskNeeded),"a copy the controller itself needs names no assembly");
    pin(rowOf("Lost/q/both").includes(`${en.diskNeeded}: <bdi dir="ltr">box:c1</bdi></bdi> · <bdi>${ownConfig}</bdi></li>`),"an assembly and the controller, each said for itself");
    // #772. A person knows an assembly by its name, not by «machine:number».
    const named = actions.outcome({answer:{...told,unpaired:[lone("Lost/q/needed","none","needed",{neededBy:["box:c1","bay:c2","box:c3"]})]},held:shelf},shelf).html();
    pin(named.includes(`${en.diskNeeded}: <bdi dir="ltr">acme/Finch · Q8_0, Tern &lt;9B&gt; (Bay)</bdi>`),"by the names the page knows them by, two of one name said once");
    pin(rowOf("Lost/q/moved").includes(en.diskMoved) && !rowOf("Lost/q/moved").includes(en.diskWaits),"it stays by its namesake");
    pin(["doubt","later"].every((name) => rowOf("Lost/q/"+name).includes(en.diskUnsure)),"a doubt, and a word this page does not know, promise nothing");
    pin(rowOf("Lost/q/busy").includes(en.diskProtected) && !rowOf("Lost/q/busy").includes(en.diskGoesFirst),"a copy in use does not go");
    pin(html.includes("Lost/&lt;q&gt;/odd") && !html.includes("<q>"),"names are text");
    pin(html.includes(`<bdi>${en.diskUntold.replace("{n}","3")}</bdi>`),"the copies nobody could tell of are counted, not left out");
    const begun = html.indexOf(`<bdi>${en.diskAlike.replace("{n}","2")}</bdi>`);
    pin(begun > html.indexOf("Lost/q/busy"),"and under the list, those it may lack: only their beginning was read");
    const saysNothing = (html) => [en.diskUnpaired,en.diskAlike,en.diskUntold].every((words) => !html.includes(words.split("{n}")[0]));
    pin(saysNothing(said({...told,alike:0,unknown:0,unpaired:[]})),"nothing to say, nothing said");
    pin(saysNothing(outcome),"a scout of before says nothing of them");
    pin(said({...told,unknown:0,unpaired:[]}).includes(en.diskAlike.split("{n}")[0]),"an empty list may lack them too");
  }
  const input = {value:"/target",isConnected:true};
  actions.shelf = () => shelf;
  actions.sync = () => {};
  reset();answer=false;
  await actions.choose(input);
  eq(sent(),[],"cancelled disk selection leaves both folders alone");
  reset();input.value="/target";
  await actions.choose(input);
  eq(sent(),[{path:"/api/topology/client-llama/cache-work",body:{hostId:"h1",how:"disk",path:"/target"}}],"confirmed selection sends only a mount and explicit disk operation");
  {
    // A folder with a copy the library lacks is not left for another disk either: the window says so first, and the answer names the copy.
    const DISK = "/api/topology/client-llama/cache-work";
    const last = asked.at(-1).message, keeps = say("modelLastCopiesKeepFolder"), old = say("modelLastCopiesGo");
    eq([last.includes(old), last.includes(keeps)], [true, false], "the window over a scout of before promises nothing");
    actions.shelf = () => ({...shelf, line:ModelCacheLine.of(node({...facts,keepsLastCopies:true}))});
    const refused = async (key, params) => {
      reset(); answer = true; input.value = "/target";
      globalThis.__fetchReply[DISK] = { __status: 409, error: "h1: stays", key, params };
      await actions.choose(input);
      return spoken.at(-1);
    };
    eq(await refused("modelFolderKeepsCopies", { none: "a-Q4", unknown: "b-Q4" }),
       "The folder stays, and nothing was deleted. The library does not have the file: a-Q4. The caravan could not tell whether the library has the file: b-Q4. Move the folder together with its files.",
       "the choice of a disk that is refused names the models, by the reason");
    pin(asked.at(-1).message.includes(keeps), "and the window said before the press that such a copy keeps the folder");
    eq(await refused("modelFolderIsLibrary", { folder: "/target/caravan" }), say("modelFolderIsLibrary", { folder: "/target/caravan" }), "a disk whose folder for models is the library's is refused in the page's words");
    delete globalThis.__fetchReply[DISK];
    actions.shelf = () => shelf;
  }
  // The machine answers 409 while its check goes on or once the data moved. Settings that did not read are a 409 of every change: they are said as they are.
  {
    const WORK = "/api/topology/client-llama/cache-work";
    const asks = new DiskActions({}, {library:() => ({rows:source.rows})});
    asks.current = () => ({key:"k",shelf,source});
    asks.sync = () => {};
    const told = async (refusal) => {
      reset();asks.pending = null;globalThis.__fetchReply[WORK] = {__status:409,...refusal};
      await asks.check();
      return [asks.pending.message,asks.pending.failed,sent().length];
    };
    eq(await told({error:"another check is under way"}),[en.diskBusy,true,1],"negative: the machine's own 409 says to try later");
    eq(await told({error:"the caravan did not read its settings file",key:"settingsUnread",params:{file:"admin.json",why:"the file is empty"}}),
      [say("settingsUnread",{file:"admin.json",why:"the file is empty"}),true,1],"a refusal of unread settings names them, and no check that goes on");
  }
  reset();
  const partial = {...facts,inventory:[{name:"New/A",files:["New/A/model.tmp"],bytes:1,complete:false}]};
  eq(new DiskPlan({...source,line:ModelCacheLine.of(node(partial))}).request(),null,"unfinished transfer has no confirmed additional bytes");
  eq(new DiskPlan({...source,line:ModelCacheLine.of(node({...facts,copies:{files:[file]}}))}).request(),null,"copies without a ledger prove no ownership");
  // #772. The free space moves with every report of a machine, and the answer to «Check space» went with it. It stays while it is true: a report that
  // changes what it says takes it off, and its figures are of the disk as it is now.
  {
    const PREVIEW = "/api/topology/client-llama/cache-work", MIB = 2 ** 20, big = "New/B/model.gguf";
    const copy = (file,bytes,more={}) => ({name:file.slice(0,file.lastIndexOf("/")),files:[file],bytes,complete:true,loading:false,inUse:false,held:false,...more});
    const first = copy("Old/q/first",candidates[0].bytes), next = copy("Old/r/next",candidates[1].bytes), busy = copy("Live/q/main",5*GB,{inUse:true});
    const start = {...facts,copies:{files:[...next.files,...busy.files]},inventory:[next,busy],modelsBytes:30*GB,madeBytes:0,
      work:{dir:"/data/work",chosen:true,disk,inventory:[first],modelsBytes:18*GB,madeBytes:0}};
    const pick = (main,runner=source.runner) => ({runner,file:main,config:{main},cacheModels:true});
    const box = () => ({innerHTML:"",textContent:"",classList:{toggle(){}},contains:()=>false,querySelectorAll:()=>[]});
    // The drawer «Disk» open on a machine's page, and «Check space» pressed. `report` is what the machine's next report changes, `says` what stands by the button.
    const opened = async (answer, {facts=start,picked=pick(file)} = {}) => {
      const parts = Object.fromEntries(["disk-check","disk-result","disk-count","disk-volumes","work-inventory"].map((name) => [`[data-${name}]`,box()]));
      const root = {dataset:{diskHost:"h1"},closest:()=>root,querySelector:(css)=>parts[css]};
      const now = {facts,picked};
      const page = new DiskActions({querySelector:()=>root,activeElement:null},{disk:()=>ModelDisk.of(node(now.facts)),source:()=>now.picked,refresh,
        library:()=>({rows:[...source.rows,{path:big,size:240*GB}],artifacts:[]})});
      const report = (more) => { now.facts = {...now.facts,...more}; DiskActions.page = page; DiskActions.patch({querySelector:()=>root},ModelDisk.of(node(now.facts))); };
      reset();globalThis.__fetchReply[PREVIEW] = answer;
      await page.check();
      return {page,now,report,says:()=>parts["[data-disk-result]"].innerHTML.split("</strong>")[1]};
    };
    const free = (freeBytes,more={}) => ({disk:{...disk,freeBytes,...more},work:{...start.work,disk:{...disk,freeBytes,...more}}});
    const idle = `⟦info⟧ <bdi>${en.diskPolicy}</bdi>`;
    const fits = await opened(yes);
    pin(fits.says().includes("22.1\u00a0GiB") && fits.says().includes("Old/q/first"),"the answer of the check stands by the button");
    fits.report(free(disk.freeBytes-8*MIB));
    pin(fits.says().includes("22.1\u00a0GiB") && fits.says().includes("Old/r/next"),"a report with 8\u00a0MiB less leaves the answer where it stands");
    fits.report(free(disk.freeBytes-2*GB));
    pin(fits.says().includes("39\u00a0GiB") && fits.says().includes("20.1\u00a0GiB"),"and its figures are of the disk as it is now");
    const short = await opened(no,{picked:pick(big)});
    short.report(free(disk.freeBytes+37*GB));
    pin(short.says().startsWith("⟦warn⟧ ") && short.says().includes("40\u00a0GiB") && short.says().includes("0.9\u00a0GiB"),"an answer that it does not fit stays as well, with what lacks now");
    const room = {...yes,disk:{...disk,device:"d",freeBytes:400*GB},requiredBytes:0,candidates:[],candidateBytes:0,removeCount:0,remainingBytes:200*GB};
    for (const [why,more,asked=yes,where] of [["these copies make no room any more",free(disk.freeBytes-3*GB)],["fewer copies are enough by now",free(disk.freeBytes+20*GB)],
      ["nothing has to go any more",free(disk.freeBytes+40*GB)],["it fits by now",free(disk.freeBytes+38*GB),no,{picked:pick(big)}],
      ["another disk stands at this place",free(disk.freeBytes,{device:"e"}),room,{facts:{...start,...free(disk.freeBytes,{device:"d"})}}],
      ["a copy of the list is gone",{work:{...start.work,inventory:[],modelsBytes:0}}],["a copy of the list is in use",{work:{...start.work,inventory:[{...first,inUse:true}]}}],
      ["a copy that was in use is free",{inventory:[next,{...busy,inUse:false}]}]]) {
      const at = await opened(asked,where);
      pin(at.says() !== idle,"an answer to take off: "+why);
      at.report(more);
      eq(at.says(),idle,"negative: "+why+", and the answer goes");
    }
    fits.now.picked = pick(big);
    fits.page.sync();
    eq(fits.says(),idle,"negative: another file is picked, and the answer goes");
    // The scout measures the disk for its answer: a model deleted since the page's last report is counted already.
    const fresh = await opened({...yes,disk:{...disk,freeBytes:213*GB},requiredBytes:7*GB,candidates:[candidates[0]],candidateBytes:candidates[0].bytes,removeCount:1,remainingBytes:30.5*GB});
    pin(fresh.says().includes("7\u00a0GiB") && fresh.says().includes("30.5\u00a0GiB"),"the answer's own reading of the disk is newer than the page's");
    fresh.report(free(213*GB));
    pin(fresh.says().includes("30.5\u00a0GiB"),"and the report that comes after says the same");
    // What stands there for an answer goes with its reason, not with the free space.
    const loading = copy("New/C/model.gguf",GB,{complete:false,loading:true});
    const refused = await opened({__status:409,error:"a model transfer is in progress"},{facts:{...start,inventory:[next,busy,loading]}});
    refused.report({...free(disk.freeBytes-GB),inventory:[next,busy,{...loading,bytes:2*GB}]});
    pin(refused.says().includes(en.diskBusy),"a scout that brings a model is busy for as long as it brings it");
    refused.report({inventory:[next,busy,{...loading,complete:true,loading:false}]});
    eq(refused.says(),idle,"negative: the model is here, and the scout is not busy any more");
    const blind = await opened(yes,{facts:{...start,...free(null)}});
    blind.report({modelsBytes:31*GB});
    pin(blind.says().includes(en.diskNoReading) && !sent().length,"a disk nobody measured is asked of nobody, and the page says so for as long as it is");
    blind.report(free(disk.freeBytes));
    eq(blind.says(),idle,"negative: the disk is measured, and the reason is gone");
    const unsized = await opened(yes,{facts:{...start,...free(null)},picked:pick("New/unsized/model.gguf")});
    unsized.report(free(disk.freeBytes));
    eq(unsized.says(),idle,"negative: another reason stands in its way by now, and the first one is not said of it");
  }
}

for (const why of pass) console.log("  ok  " + why);
console.log(`js model-disk OK: ${pass.length} pins`);
'''


def main() -> int:
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_model_disk.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        harness = ROOT / "scripts" / "_js_harness.mjs"
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs", "LANGS": json.dumps(LANGS), "KEYS": json.dumps(KEYS), "BOARD_FILES": json.dumps(BoardSource.FILES),
                                     "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=90)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())
