#!/usr/bin/env python3
"""Actual ram-plan.js: what a cell keeps in the machine's memory, for the cell form's RAM scale (1.3.574).

The owner, 2026-10-18, looking at the form of a Strata cell: "I do not see the planned amount of RAM on the scale on the right" — the VRAM
scale said "≈ 31.4\u00a0GB", the RAM scale only what was in use. The figure is the runner's own promise (runner.py, ram_reservation), the one a
start sends the scout and the scout refuses a start by; the form asks the controller for it (POST /api/cell-ram-plan), so the rule has one
copy. RamPlan is the answer and the arithmetic the scale needs; RamPlanAsk is the asking: one per form, a moment after the last change,
an answer for a config the form no longer holds dropped.

The module is loaded FOR REAL (utils.js with it); the controller and the clock are stand-ins passed to the class.

Run: python3 scripts/test_js_ram_plan.py
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
import "./_js_globals.mjs";
import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
const { RamPlan, RamPlanAsk } = await import(pathToFileURL(process.env.JS_ROOT + "/ram-plan.js").href);
const pass = [];
const pin = (cond, why) => { assert.ok(cond, why); pass.push(why); };
// `ceilingWords()` says `text` and `title` (the form's RAM scale and the Settings step), `sized` and `whose` (the hover of a build that stands,
// build-limit.js): the older pins hold the pair they were written for, the new ones hold the rest.
const pair = (words) => ({ text: words.text, title: words.title });
const eq = (got, want, why) => { assert.deepEqual(got, want, why + ` (got ${JSON.stringify(got)})`); pass.push(why); };

// #660: the same budget in both panels, even where an incomplete need cannot show a total.
{
  const words = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
  const { SettingRow } = await import(pathToFileURL(process.env.JS_ROOT + "/settings-model.js").href);
  const { Units } = await import(pathToFileURL(process.env.JS_ROOT + "/units.js").href);
  const plan = { runner: "basalt", ram: { reserveMiB: 10240 },
    need: { weightsMiB: 32768, kvMiB: 3072, buffersMiB: 1024, draftMiB: 0, cacheMiB: 8192, totalMiB: 45056 },
    ceiling: { highMiB: 46080, totalMiB: 64000, needMiB: 45056, measured: true, raised: true } };
  const measured = RamPlan.from(plan);
  eq(measured.need.cache, 8192, "conversation budget is separate from KV");
  pin(measured.holdsWords().text.includes("44.0\u00a0GB") && measured.holdsWords().title.includes("3.00\u00a0GB"), "the total includes both caches once");
  const partial = RamPlan.from({ ...plan, ram: null, need: { cacheMiB: 8192, totalMiB: null } });
  pin(partial.holdsWords().text.includes("8.0\u00a0GiB") && partial.reserveMiB === null, "cache-only plan without invented weights");
  for (const language of ["ru","de","es","zh","ar","en"]) {
    await words.setLang(language);
    const card = { ram: null, need: { weightsMiB: 0, cacheMiB: 8192, totalMiB: null },
      ceiling: { highMiB: 45875, maxMiB: 52428, totalMiB: 65536, measured: false, raised: false } };
    const free = RamPlan.from(card).ceilingWords();
    pin(free.title.includes(RamPlan.size(0)) && !free.title.includes("n/a"), language + " zero weights are a known size");
    eq(RamPlan.said(null), words.t("ramPartUnknown"), language + " absent weights stay unknown");
    eq(RamPlan.said(0, "no draft"), "no draft", language + " zero draft retains its own words");
    pin(free.whose === "free" && free.text === free.sized && free.title.includes(free.text)
      && !JSON.stringify(free).includes("44.8") && free.text !== "ramCeilingFree", language + " #316: available RAM at launch determines the ceiling");
    if (language === "ru") pin(free.text.includes("доступной памяти при запуске"), "the scout sizes at launch");
    const manual = RamPlan.from({ ...card, ceiling: { ...card.ceiling, highSaid: "operator", highMiB: 14000 } }).ceilingWords();
    pin(manual.whose === "named" && manual.text.includes(Units.say("13.7", "GB")), language + " manual ceiling still wins");
    const ordinary = RamPlan.from({ ...card, ram: { reserveMiB: 10240 } }).ceilingWords();
    pin(ordinary.whose === "share" && ordinary.text.includes(Units.say("44.8", "GB")), language + " the share is still known for weights in RAM");
    const help = words.fieldHelp("CACHE_RAM");
    pin(["Basalt","Strata","Strata-DS","llama.cpp","PrismML","8192","-1","0","auto"].every(word => help.includes(word)), language + " defaults and limits");
    // The row of the alias that holds the conversation cache on the «Settings» step (#651 step 5.4c: a row is an alias, by its role; #752): its own
    // name and comment, and in the same tip the words of the cache's defaults and limits: an empty field there is a default of its own, never the
    // engine's silence.
    const alias = { id: "u-test", role: "cache-ram", name: "Owner", comment: "Old", template: { type: "number", integer: true } };
    const { set, tip } = new SettingRow({ alias, command: { words: ["--cache-ram", "{v}"] } });
    pin(!set && ["Owner", "Old", "8192", "Basalt"].every((word) => tip.includes(word)), language + " keeps the alias and explains the empty field");
    if (language === "ru") {
      const refused = RamPlan.from({ ...plan, ram: null, need:{cacheMiB:8192,totalMiB:null},
        needVsBound: { said:"above",needMiB:8192,roomMiB:2048,boundMiB:0 } }).ceilingWords().title;
      pin(refused.includes("8,0\u00a0ГиБ и ещё 2,0\u00a0ГиБ запаса") && refused.includes("0\u00a0МиБ") && refused.includes("откажет"), "нулевая граница и обязательный запас");
      for (const line of [measured.holdsWords(), measured.ceilingWords()]) pin(line.title.includes("кэш разговоров 8,0\u00a0ГиБ"), "budget in both memory breakdowns");
      pin(RamPlan.from({ ...plan, need: { cacheMiB: 0 } }).holdsWords().text.includes("выключен"), "zero is disabled");
      pin(RamPlan.from({ ...plan, runner: "prism", cacheUnlimited: true, need: { cacheMiB: null } }).holdsWords().text.includes("без лимита"), "unlimited is named");
    }
  }
}

// ── the plan ──
{
  const strata = { ok: true, runner: "strata", ram: { reserveMiB: 52531, who: "Strata", why: "its experts stay in memory" }, headroomMiB: 2048 };
  const plan = RamPlan.from(strata);
  eq([plan.reserveMiB, plan.headroomMiB, plan.who, plan.addGb, plan.headroomGb], [52531, 2048, "Strata", 52531 / 1024, 2],
     "the plan is the controller's promise and the room the scout leaves the system, in MiB and in GB (the scale's own unit)");
  pin(RamPlan.from({ ok: true, runner: "llama-server", ram: null, headroomMiB: 2048 }) === null,
      "negative: a runner that keeps nothing it can name in memory has no plan — never a plan of zero");
  pin(RamPlan.from({ ram: { reserveMiB: 0 } }) === null && RamPlan.from({ ram: { reserveMiB: -5 } }) === null && RamPlan.from({ ram: { reserveMiB: "many" } }) === null
      && RamPlan.from({ ram: {} }) === null && RamPlan.from({}) === null && RamPlan.from(null) === null && RamPlan.from(undefined) === null,
      "negative: an answer that says nothing usable (zero, negative, not a number, empty, none) is no plan");
  eq(RamPlan.from({ ram: { reserveMiB: 1024 } }).headroomMiB, 0, "an answer with no room for the system counts none: the plan is still drawn, by what it says");
  eq(RamPlan.from({ ram: { reserveMiB: 1024 }, headroomMiB: -7 }).headroomMiB, 0, "negative: a room that is not a size is none, not a negative size that would make everything fit");
  eq(RamPlan.from({ ram: { reserveMiB: 1024 } }).who, "", "boundary: no name for the runner is an empty name");
}

// ── the ceiling the machine holds the promise to (issue #183 step 3, with #181) ──
{
  const at = (ceiling) => RamPlan.from({ ram: { reserveMiB: 52531 }, headroomMiB: 2048, ceiling });
  const lifted = at({ highMiB: 54275, maxMiB: 57344, totalMiB: 65536, raised: true });
  eq(lifted.ceiling, { high: 54275, total: 65536, named: false, raised: true, measured: false, need: 0 },
     "the ceiling the machine's scout will set for this promise travels with the promise: the form and the start say one number");
  eq(pair(lifted.ceilingWords()), { text: "memory ceiling 53.0\u00a0GB",
      title: "The machine will let its assembly hold 53.0\u00a0GB of memory: the 51.3\u00a0GB it promises there, and room above for what its figure leaves out. "
      + "The engine's need in the machine's memory is not weighed: the ceiling stands above it with room for what nobody measured." },
     "a promise above its share of the machine says the ceiling it lifted and where the ceiling comes from — the promise and the room above it, "
     + "and says in words that the need itself was not weighed (issue #207: the Settings step of the build path reads these very words)");
  eq(at({ highMiB: 45875, maxMiB: 52428, totalMiB: 65536, raised: false }).ceilingWords().title,
     "The machine will let its assembly hold 44.8\u00a0GB — its share of the 64.0\u00a0GB of memory the machine has. "
     + "The engine's need in the machine's memory is not weighed: the ceiling stands above it with room for what nobody measured.",
     "a promise under its share says the share it is given, not a room the promise never needed — and says in words the need was not weighed "
     + "wherever the ceiling is read (issue #207)");
  pin(at(null).ceiling === null && at({}).ceiling === null && at({ highMiB: 0, totalMiB: 65536 }).ceiling === null
      && at({ highMiB: 54275 }).ceiling === null && at({ highMiB: "54275", totalMiB: true }).ceiling === null,
      "negative: an answer with no ceiling (no machine named, a machine that never reported its memory) is no ceiling, and a ceiling without the machine's memory it is a share of is none either");
  pin(at(null).ceilingWords() === null, "negative: no ceiling is drawn, never a ceiling of nothing");
}

  // ── the ceiling its operator wrote for the cell (issue #192) ──
  {
    const at = (ceiling) => RamPlan.from({ ram: { reserveMiB: 52531 }, headroomMiB: 2048, ceiling });
    const theirs = at({ highMiB: 47104, maxMiB: 52428, totalMiB: 65536, highSaid: "operator", raised: false, measured: false, needMiB: 47104 });
    eq(theirs.ceiling, { high: 47104, total: 65536, named: true, raised: false, measured: false, need: 47104 },
       "the answer says whose figure the ceiling is, and the plan carries that word: the 46.0\u00a0GB the operator wrote, not the share the machine would have given");
    eq(pair(theirs.ceilingWords()), { text: "memory ceiling 46.0\u00a0GB",
        title: "The ceiling is the 46.0\u00a0GB you set for this assembly: the start writes that figure into its memory scope, and nothing of the machine's shares moves it." },
       "the scale says whose number this is — the machine's share and the room above a promise have no part in it, and are not said over it (issue #192: "
       + "a machine ran a year on a 46\u00a0GiB ceiling written by hand while the form answered with its own near miss beside it)");
    pin(theirs.ceilingWords().title.indexOf("is not weighed") === -1,
        "negative: a ceiling someone wrote is not sized by a need and does not say the need was unweighed — that sentence belongs to the rule's arithmetic");
    const noMachine = at({ highMiB: 47104, maxMiB: 52428, totalMiB: null, highSaid: "operator" });
    pin(noMachine.ceiling !== null && noMachine.ceilingWords().text === "memory ceiling 46.0\u00a0GB",
        "a named ceiling stands without the machine's memory: their figure is the whole of it, and no share of an unreported machine is needed to show it");
    pin(at({ highMiB: 47104, totalMiB: null }).ceiling === null && at({ highMiB: 47104, totalMiB: null, highSaid: "rule" }).ceiling === null
        && at({ highMiB: 47104, totalMiB: null, highSaid: "operator" }).ceiling.named === true,
        "negative: the rule's figure with no machine's memory to be a share of is still no ceiling, whoever the answer names as its author");
    pin(at({ highMiB: 47104, totalMiB: 65536, highSaid: null }).ceiling.named === false
        && at({ highMiB: 47104, totalMiB: 65536 }).ceiling.named === false,
        "an answer that names no author (a controller too old for the field) is the rule's ceiling, which is the truth of every ceiling drawn before the field");
  }

// ── what the cell will hold beyond its promise (issue #189) ──
{
  // The Basalt cell of the issue: 46.0 GB of weights promised, the cache of its 32768-token window 10.0 GB more, its batches 1.7.
  const answer = (need, ceiling = null) => RamPlan.from(
    { ram: { reserveMiB: 47104, who: "llama.cpp" }, headroomMiB: 2048, need, ceiling });
  const parts = { weightsMiB: 47104, kvMiB: 10240, buffersMiB: 1728, draftMiB: 0, totalMiB: 59072 };
  const wide = answer(parts);
  eq(wide.need, { weights: 47104, kv: 10240, buffers: 1728, draft: 0, total: 59072 },
     "the parts the controller weighed travel with the promise: the same figures the chips of the estimate are drawn from");
  pin(wide.addGb === 47104 / 1024 && wide.fits(50),
      "the scale's bar and the scout's cut stay the promise: the scout refuses a start by what the weights ask, not by the sum");
  eq(wide.holdsWords(), { text: "while it works it holds 57.7\u00a0GB of memory — its cache and buffers come with its weights",
       title: "What it holds there: its weights 46.0\u00a0GB, its KV cache 10.0\u00a0GB, its buffers 1.69\u00a0GB, its draft none." },
     "defect-history (#189): the form said 46.0\u00a0GB and the assembly went on to hold 57.7, its scope never told — the whole of it is said now");
  pin(answer({ ...parts, totalMiB: 47104 }).holdsWords() === null && answer({ ...parts, totalMiB: 46000 }).holdsWords() === null,
      "negative: a need no bigger than the promise says nothing new and draws no line — the promise is the figure, once");
  pin(answer(null).holdsWords() === null && answer({}).holdsWords() === null
      && answer({ ...parts, totalMiB: null }).holdsWords() === null,
      "negative: an answer of no need (a controller too old to send one), and a need whose parts were not weighed and so says no sum, draw nothing");
  const sized = answer(parts, { highMiB: 60096, maxMiB: 61120, totalMiB: 65536, raised: true, measured: true, needMiB: 59072 });
  eq(sized.ceilingWords().title,
     "The machine will let its assembly hold 58.7\u00a0GB of memory: the 57.7\u00a0GB it will hold there, part by part, and room above that a measurement leaves. "
     + "Its parts: weights 46.0\u00a0GB, KV cache 10.0\u00a0GB, buffers 1.69\u00a0GB, draft none.",
     "a ceiling raised by a measured need says it was sized by the sum, and the sum's parts with it — not by the promise it did not use");
  const unknown = answer({ weightsMiB: 47104, kvMiB: null, buffersMiB: null, draftMiB: null, totalMiB: null },
    { highMiB: 49152, maxMiB: 52428, totalMiB: 65536, raised: true, measured: false, needMiB: 47104 });
  eq(unknown.ceilingWords().title,
     "The machine will let its assembly hold 48.0\u00a0GB of memory: the 46.0\u00a0GB it promises there, and room above for what its figure leaves out. "
     + "The engine's need in the machine's memory is not weighed: the ceiling stands above it with room for what nobody measured. "
     + "Its parts: weights 46.0\u00a0GB, KV cache not known, buffers not known, draft not known.",
     "the old wording stays for an unwweighed cell, the parts it could not weigh are named as not known — a nought would be a figure for what "
     + "nobody measured — and the ceiling says in words it stands over a need nobody weighed (issue #207: the Settings step of the build path "
     + "reads these very words)");
  eq(unknown.ceilingWords().text, "memory ceiling 48.0\u00a0GB",
     "negative: the unweighed need is told in the tip's words, not drawn as a zero need beside the ceiling (issue #207: an absence is said, "
     + "never counted)");
  pin(sized.ceilingWords().title.indexOf("is not weighed") === -1,
      "negative: a ceiling sized by a measured need does NOT say the need was unweighed — the sentence belongs to the absence only "
      + "(issue #207: the same rule says both states, and says each of them only where it stands)");
  pin(unknown.holdsWords() === null, "negative: where nothing was weighed the promise keeps being the figure the form says");

  // the fit of the need under the machine's bound (issue #203, step A3a): the verdict is the rules', carried by `needVsBound`.
  // The page shows the word the answer gave — it does not work a "does not fit" out of the figures (negative а), does not draw
  // an absence as a zero or as silence about a fact it was given (negative б), and does not treat a half-weighed draft as a
  // whole need (negative г).  The marker is the English sentence itself; it must appear exactly where the field says so.
  const marked = (plan) => plan.ceilingWords().title.includes("It stands above the ceiling of this machine");
  const overCeiling = { highMiB: 49152, maxMiB: 52428, totalMiB: 65536, raised: true, measured: true, needMiB: 59072 };
  const withFit = (fit) => RamPlan.from(
    { ram: { reserveMiB: 47104, who: "llama.cpp" }, headroomMiB: 2048, need: parts, ceiling: overCeiling, needVsBound: fit });
  pin(!marked(answer(parts, overCeiling)),
      "negative (а): the figures alone do not speak — need 57.7\u00a0GB over a 48.0\u00a0GB ceiling is no sentence while the answer's `needVsBound` "
      + "field does not say it: a page that reads the fit out of the numbers is a second arithmetic where the rules are the one copy");
  const onlyCache = boundMiB => RamPlan.from({ ram: null, need: {cacheMiB:8192, totalMiB:null},
    ceiling: { highMiB:45875, totalMiB:65536 }, needVsBound:{said:"above",needMiB:8192,roomMiB:2048,boundMiB} });
  pin(marked(onlyCache(0)) && onlyCache(0).ceilingWords().title.includes("0\u00a0MiB"), "a zero bound is an actual refusal");
  pin(!marked(onlyCache(undefined)) && !marked(onlyCache(null)), "a missing bound is no figure");
  pin(onlyCache(9000).ceilingWords().title.includes("8.0\u00a0GiB plus 2.0\u00a0GiB") && marked(onlyCache(9000)), "the required margin explains this refusal");
  pin(marked(withFit({ said: "above", needMiB: 59072, roomMiB: 9216, boundMiB: 51200 }))
      && withFit({ said: "above", needMiB: 59072, roomMiB: 9216, boundMiB: 51200 }).ceilingWords().title.includes("needs 57.7\u00a0GiB plus 9.0\u00a0GiB of headroom, the ceiling is 50.0\u00a0GiB"),
      "the answer said above — the sentence is said, with both figures of the rules in it (the refusal itself the machine says at the request, by these same figures — A3b)");
  pin(!marked(withFit({ said: "fits", needMiB: 59072, roomMiB: 9216, boundMiB: 61440 })),
      "a fitting need says nothing new: its two figures are already in the ceiling's line, and a sentence per plain case is noise");
  pin(!marked(withFit(null)) && !marked(withFit({})) && !marked(withFit({ said: "maybe" }))
      && RamPlan.fitOf({ needVsBound: "above" }) === null && RamPlan.fitOf({}) === null,
      "negative: an answer that says the fit with no field, with an empty field or with a word outside the four — and a controller too old "
      + "to send the field — is the fact not told; the plan holds nothing and draws nothing about it");
  pin(!marked(withFit({ said: "above" })),
      "negative: an `above` whose figures the answer hid has said a fact that cannot be shown — nothing is drawn, no gigabytes are made up");
  for (const absence of ["machineUnsaid", "needUnweighed"]) {
    const plan = withFit({ said: absence });
    pin(!marked(plan), `negative (б): ${absence} is an absence, not a fit and not a refusal — no "stands above" from it`);
  }
  pin(withFit({ said: "machineUnsaid" }).ceilingWords().title.includes("the machine has not reported its memory"),
      "a machine that never reported its memory: the ceiling shown is the answer's, and the fit is named as not known — not drawn as room enough");
  const draftless = RamPlan.from({ ram: { reserveMiB: 47104, who: "llama.cpp" }, headroomMiB: 2048,
    need: { weightsMiB: 47104, kvMiB: 10240, buffersMiB: 1728, draftMiB: null, totalMiB: null },
    ceiling: { highMiB: 49152, maxMiB: 52428, totalMiB: 65536, raised: true, measured: false, needMiB: 47104 },
    needVsBound: { said: "needUnweighed" } });
  pin(!marked(draftless)
      && draftless.ceilingWords().title.includes("which of its parts were, the lines above say")
      && draftless.ceilingWords().title.includes("draft not known"),
      "negative (г): the parts weighed and the draft not — the need is not whole, and the fit is named as not known where the parts say "
      + "themselves what they weighed; a half-weighed need is never shown as a weighed one");
}

// ── the scout's rule: no more than free, less the room it leaves the system ──
{
  const at = (mib) => new RamPlan(mib, 2048, "Strata");
  pin(at(51200).fits(52) && !at(51201).fits(52),
      "boundary: with 52\u00a0GB free and 2\u00a0GB left to the system a promise of 50\u00a0GB (51200\u00a0MiB) fits and one MiB more does not — the scout's own cut (MemoryLedger.short)");
  pin(!at(52531).fits(52.1) && at(40 * 1024).fits(52.1),
      "the Swift IQ3_S promise (51.3\u00a0GB) does not fit 52.1\u00a0GB free, a 40\u00a0GB one does");
  pin(new RamPlan(1024, 0, "").fits(1) && !new RamPlan(1025, 0, "").fits(1),
      "no room left to the system: the promise fits what is free, to the MiB");
  pin(!at(1).fits(0) && !at(1).fits(2), "negative: nothing free (or only the system's room) fits nothing");
}

// ── the asking ──
const sleep = () => new Promise((resolve) => setImmediate(resolve));
const rig = (answers = {}) => {
  // a clock that keeps what is waiting, by id, and drops what is cleared
  const timers = { queue: [], last: 0, setTimeout(fn, ms) { this.queue.push({ fn, ms, id: ++this.last }); return this.last; },
                   clearTimeout(id) { this.queue = this.queue.filter((job) => job.id !== id); } };
  const calls = [], drawn = [], cells = [], bodies = [];
  const call = async (path, opts) => {
    const body = JSON.parse(opts.body);
    calls.push([path, body.config, body.hostId]);
    cells.push(body.cellId);
    bodies.push(body);
    const key = body.config.MODEL_FILE;
    if (answers[key] instanceof Error) throw answers[key];
    return answers[key];
  };
  const ask = new RamPlanAsk({ call, delay: 160, timers });
  const fire = async () => { const job = timers.queue.shift(); if (job) job.fn(); await sleep(); await sleep(); };
  return { ask, timers, calls, drawn, cells, bodies, again: () => drawn.push(1), fire };
};
const STRATA = { ok: true, runner: "strata", ram: { reserveMiB: 52531, who: "Strata" }, headroomMiB: 2048 };
{
  const r = rig({ a: STRATA });
  const A = { RUNNER: "strata", MODEL_FILE: "a" };
  pin(r.ask.planFor(A, r.again) === null && r.timers.queue.length === 1 && r.timers.queue[0].ms === 160 && r.calls.length === 0,
      "the first draw has no plan and asks nothing yet: the controller is asked a moment (160\u00a0ms) after the last change, not at once");
  pin(r.ask.said === "asking",
      "issue #207: a config under a question is named as such — whoever shows it (the Settings step of the build path) says it is asking, "
      + "and promises nothing else meanwhile");
  await r.fire();
  eq(r.calls, [["/api/cell-ram-plan", A, ""]], "the controller is asked with the config the form holds, at /api/cell-ram-plan, and with no machine where the form names none");
  pin(r.drawn.length === 1, "the answer redraws the scale once");
  pin(r.ask.said === "plan", "issue #207: an answer with a plan says it came, and says it once the plan is held");
  const plan = r.ask.planFor(A, r.again);
  pin(plan instanceof RamPlan && plan.reserveMiB === 52531 && r.timers.queue.length === 0 && r.calls.length === 1,
      "a redraw of the same config gets the plan that is held — no new request, no new timer");
  pin(r.ask.planFor({ ...A }, r.again) === plan && r.calls.length === 1,
      "the config is compared by what it says, not by identity: the form reads a new object at every draw");
}
{
  const r = rig({ a: STRATA });
  r.ask.planFor({ MODEL_FILE: "a" }, r.again, "sierra-pc");
  await r.fire();
  eq(r.calls, [["/api/cell-ram-plan", { MODEL_FILE: "a" }, "sierra-pc"]],
     "the machine the form plans on goes with the question: what of the model stays off its cards, and what its memory will let the assembly hold, are the machine's answers (issue #181)");
  pin(r.ask.planFor({ MODEL_FILE: "a" }, r.again, "other-box") === null && r.timers.queue.length === 1,
      "negative: the same config on another machine is another question — the plan held for one machine is not drawn for another");
}
{
  const r = rig({ a: STRATA });
  r.ask.planFor({ MODEL_FILE: "a" }, r.again, "sierra-pc", "cbb38981c");
  await r.fire();
  eq(r.cells, ["cbb38981c"],
     "issue #376: the cell the form edits goes with the question — its running copy is no neighbour of its own plan, whatever setting the form changed");
  pin(r.ask.planFor({ MODEL_FILE: "a" }, r.again, "sierra-pc", "cbb38981c") !== null && r.timers.queue.length === 0,
      "a redraw of the same cell's config gets the plan that is held");
  pin(r.ask.planFor({ MODEL_FILE: "a" }, r.again, "sierra-pc", "c0a0a0a0a") === null && r.timers.queue.length === 1,
      "negative: the same config of another cell is another question — the plan held for one cell is not drawn for another");
  await r.fire();
  eq(r.cells, ["cbb38981c", "c0a0a0a0a"], "and the other cell is asked of by its own id");
  const fresh = rig({ a: STRATA });
  fresh.ask.planFor({ MODEL_FILE: "a" }, fresh.again, "sierra-pc");
  await fresh.fire();
  eq(fresh.cells, [""], "negative: a form of a cell not made yet names none, and the controller looks for the cell by its assembly, as before");
}
{
  const r = rig({ a: STRATA, b: { ok: true, runner: "strata", ram: { reserveMiB: 36352 + 1024, who: "Strata" }, headroomMiB: 2048 } });
  r.ask.planFor({ MODEL_FILE: "a" }, r.again);
  await r.fire();
  pin(r.ask.planFor({ MODEL_FILE: "b" }, r.again) === null && r.ask.plan === null,
      "a config that changed has no plan until it is answered: the plan of the model before is not drawn for the model now");
  await r.fire();
  eq(r.ask.planFor({ MODEL_FILE: "b" }, r.again).reserveMiB, 37376, "and then it has its own");
  eq(r.drawn.length, 2, "each answer redrew once");
}
{
  const r = rig({ a: STRATA, b: STRATA });
  r.ask.planFor({ MODEL_FILE: "a" }, r.again);
  r.ask.planFor({ MODEL_FILE: "b" }, r.again);
  eq(r.timers.queue.length, 1, "debounce: a change made while the controller is still to be asked clears the wait of the change before it — one wait stands");
  await r.fire();
  eq(r.calls.map((c) => c[1].MODEL_FILE), ["b"], "and the controller is asked of the last config only: the one before was never asked");
}
{
  // issue #712 (I5): a build on values is asked of by what it says — its values and its engine ID —, as the machine page's question says them.
  // The controller keeps a peak by the print of the build it was measured on, a build on values by its values: a question that says none
  // asks of another build, and the peak of this one is "stale" in its own window.
  const A = { MODEL_FILE: "a" }, VALUES = { a1: "32768" };
  const r = rig({ a: STRATA });
  r.ask.planFor(A, r.again, "sierra-pc", "c1", { values: VALUES, engineId: "E33" });
  await r.fire();
  eq([r.bodies[0].values, r.bodies[0].engineId], [VALUES, "E33"], "the question of a build on values carries its values and its engine ID, beside its config");
  pin(r.ask.holds(A, "sierra-pc", "c1", { values: { ...VALUES }, engineId: "E33" }) && !r.ask.holds(A, "sierra-pc", "c1"),
      "the question is held by the values and the engine ID too: the same config without them is another question");
  pin(r.ask.planFor(A, r.again, "sierra-pc", "c1", { values: { ...VALUES }, engineId: "E33" }) !== null && r.timers.queue.length === 0 && r.calls.length === 1,
      "a redraw of the same build gets the plan that is held — the values are compared by what they say, not by identity");
  pin(r.ask.planFor(A, r.again, "sierra-pc", "c1", { values: { a1: "65536" }, engineId: "E33" }) === null && r.timers.queue.length === 1,
      "negative: a value changed in the form is another question — the plan and the peak held are of the value before");
  await r.fire();
  pin(r.ask.planFor(A, r.again, "sierra-pc", "c1", { values: { a1: "65536" }, engineId: "E34" }) === null && r.timers.queue.length === 1,
      "negative: the same values on another engine ID are another question");
  await r.fire();
  eq(r.bodies.map((body) => [body.values, body.engineId]), [[VALUES, "E33"], [{ a1: "65536" }, "E33"], [{ a1: "65536" }, "E34"]],
     "and each is asked of with the values and the engine ID it was made with");
  const fields = rig({ a: STRATA });
  fields.ask.planFor(A, fields.again, "sierra-pc", "c1");
  fields.ask.planFor({ ...A }, fields.again, "sierra-pc", "c1", {});
  await fields.fire();
  eq(fields.bodies, [{ config: A, hostId: "sierra-pc", cellId: "c1" }],
     "negative: a build on fields says no values and no engine ID — its question is the one it always was, key for key, and `{}` is no other build");
}
{
  // the answer to a config the form has left
  let release;
  const slow = new Promise((resolve) => { release = resolve; });
  const timers = { queue: [], setTimeout(fn) { this.queue.push(fn); return 1; }, clearTimeout() {} };
  const drawn = [];
  const ask = new RamPlanAsk({ call: async (path, opts) => (JSON.parse(opts.body).config.MODEL_FILE === "a" ? slow : STRATA), delay: 1, timers });
  ask.planFor({ MODEL_FILE: "a" }, () => drawn.push("a"));
  timers.queue.shift()();
  await sleep();
  ask.planFor({ MODEL_FILE: "b" }, () => drawn.push("b"));
  release(STRATA);
  await sleep(); await sleep();
  pin(ask.plan === null && drawn.length === 0,
      "negative: an answer that arrives for a config the form has moved on from is dropped — it is neither kept as the plan of the config now nor drawn");
}
{
  const r = rig({ a: new Error("controller is down") });
  r.ask.planFor({ MODEL_FILE: "a" }, r.again);
  await r.fire();
  pin(r.ask.plan === null && r.ask.said === "failed" && r.timers.queue.length === 0 && r.calls.length === 1,
      "negative: a failed request leaves no plan and is not asked again for the same config — a plan that is not there is not made up, "
      + "and a down controller is not hammered");
  pin(r.drawn.length === 1,
      "issue #207: the failed question still redraws whoever waits on a figure: the Settings step of the build path must trade 'asking' "
      + "for 'the answer will not come', and the RAM scale of the form adds no line from it — it draws what it draws by the plan alone");
  pin(r.ask.planFor({ MODEL_FILE: "a" }, r.again) === null && r.timers.queue.length === 0 && r.calls.length === 1,
      "negative: the same config after the failure is not asked again — a plan that is not there is not made up, and a down controller is not hammered");
  const none = rig({ a: { ok: true, runner: "llama-server", ram: null, headroomMiB: 2048 } });
  none.ask.planFor({ MODEL_FILE: "a" }, none.again);
  await none.fire();
  pin(none.ask.plan === null && none.ask.said === "none" && none.drawn.length === 1,
      "issue #207: an answer of no promise is still an answer: the asking says 'none' in words of its own, and redraws whoever waits — "
      + "for the scale it draws nothing new, there is no line to add");
}
{
  const a = RamPlanAsk.of("tr-"), b = RamPlanAsk.of("");
  pin(a === RamPlanAsk.of("tr-") && a !== b && a instanceof RamPlanAsk, "one asking per form: the cell form (tr-) and the main form () do not share a plan");
}

// ── the ceiling of a standing assembly (issue #479), whose hover in the drawer names it (issue #653) ──
{
  const at = (ceiling, need = null) => RamPlan.from({ ram: { reserveMiB: 52531 }, headroomMiB: 2048, ceiling, need });
  const lifted = at({ highMiB: 54275, maxMiB: 57344, totalMiB: 65536, raised: true }).ceilingWords();
  const share = at({ highMiB: 45875, maxMiB: 52428, totalMiB: 65536, raised: false }).ceilingWords();
  const named = at({ highMiB: 47104, maxMiB: 52428, totalMiB: 65536, highSaid: "operator" }).ceilingWords();
  const measured = at({ highMiB: 60096, maxMiB: 61120, totalMiB: 65536, raised: true, measured: true, needMiB: 59072 },
    { weightsMiB: 47104, kvMiB: 10240, buffersMiB: 1728, draftMiB: 0, totalMiB: 59072 }).ceilingWords();
  eq([lifted.whose, share.whose, named.whose, measured.whose], ["promise", "share", "named", "need"],
     "the words say whose the figure is — the machine's promise with room above it, its plain share, the operator's own, a sum of weighed parts: "
     + "whoever draws it names it by this field and never reads the sentence back");
  pin([lifted, share, named, measured].every((words) => words.title.startsWith(words.sized)) && lifted.sized.startsWith("The machine will let its assembly hold 53.0\u00a0GB"),
      "`sized` is the first sentence of the hover and nothing else, and the whole hover stays the same one");
  pin(named.sized.startsWith("The ceiling is the 46.0\u00a0GB you set") && !named.sized.includes("The machine will let"),
      "negative: the operator's own figure is said as theirs — the machine's «will let» is not said over it (issue #192)");

  // the asking says what it holds, so a page that asks once per assembly knows without asking again
  const A = { RUNNER: "strata", MODEL_FILE: "a" };
  const r = rig({ a: { ...STRATA, ceiling: { highMiB: 54275, maxMiB: 57344, totalMiB: 65536, raised: true } } });
  pin(!r.ask.holds(A, "sierra-pc", "c1"), "nothing is held before the first question");
  r.ask.planFor(A, r.again, "sierra-pc", "c1");
  pin(r.ask.holds({ ...A }, "sierra-pc", "c1") && !r.ask.holds(A, "other-box", "c1") && !r.ask.holds(A, "sierra-pc", "c2") && !r.ask.holds({ ...A, MODEL_FILE: "b" }, "sierra-pc", "c1"),
      "the question is held once planFor took it — by the config's content, the machine and the cell — and a changed config, machine or cell is another one");
  eq(r.ask.ceilingLine(), RamPlanAsk.askingLine(), "while the question is on its way the line says so");
  await r.fire();
  const said = r.ask.ceilingLine();
  pin(said.state === "ceiling" && said.words.whose === "promise" && said.text === "memory ceiling 53.0\u00a0GB" && said.title === said.words.title,
      "an answered question says its ceiling through RamPlan.ceilingWords — the one rule of the words");
  const memory = rig({ a: { ...STRATA, ceiling: null } });
  memory.ask.planFor(A, memory.again, "sierra-pc", "c1"); await memory.fire();
  const none = rig({ a: { ok: true, runner: "llama-server", ram: null, headroomMiB: 2048 } });
  none.ask.planFor(A, none.again, "sierra-pc", "c1"); await none.fire();
  const down = rig({ a: new Error("down") });
  down.ask.planFor(A, down.again, "sierra-pc", "c1"); await down.fire();
  eq([memory.ask.ceilingLine().state, none.ask.ceilingLine().state, down.ask.ceilingLine().state], ["memory", "none", "failed"],
     "negative: a promise with no ceiling, an answer of no plan and a question that did not come through are each a state of their own — none of them is a ceiling, and none is silence");
  pin([memory, none, down].every((one) => one.ask.ceilingLine().words === null && !/GB/.test(one.ask.ceilingLine().text)),
      "negative: an absence draws no figure — not a ceiling of nought");
}

for (const why of pass) console.log("  ok  " + why);
console.log(`js ram-plan OK: ${pass.length} pins — the plan, the scout's cut, the asking`);
'''


def main():
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_ram_plan.tmp.mjs"
    probe.write_text(PROBE)
    try:
        result = subprocess.run(node_args(node, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=60)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
