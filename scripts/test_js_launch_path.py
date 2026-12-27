#!/usr/bin/env python3
"""The launch path of the machine page, by value (issue #104, the owner's form 2 «Путь сбоку» of 2026-11-14).

The block under the rack is a path at the left — Model → 1 Engine → 2 Quant → 3 Settings → the «Lock assembly» switch → 4 Place → the
«Power» switch, the last (issue #676) — and a stage at the right with the node pressed. What it says is decided apart from its drawing, as the switches'
states are (launch-switch-state.js): launch-path-state.js decides the state line (PathPhase), what a start still waits for (PowerChecks) and
what a placed assembly takes (PlaceEstimate); launch-path.js draws the path, launch-stage.js the stage, launch-safety.js the switches — one
form since the old strip went (issue #104). Pinned here, each claim with its negative:
  * the state line of every draft state: no model, the assembly of a link the machine does not have (issue #652), the three steps, assembled,
    locked, ready, too small, viewer, a start being made;
  * the switch the line asks the operator to turn (issue #133): the lock once assembled, the power once ready — a saved assembly's too —
    marked on its row in the path, and no switch in any other phase;
  * the list of what a start waits for is all ticked exactly when the power switch is ready to start — one table of every case, the two
    copies of the same conditions read against it;
  * the estimate says the card and the RAM (issue #100), a share of RAM nobody weighs as such, and a size nobody knows in words;
  * the path: its nodes in order, the switches among them (their case and hooks the switch's own, one form), every step
    shut with no model, the node shown pressed, the next one framed, ✓ done, ✕ a place too small, the power's ▸ a step of its own;
  * the stage: a node a drawing, a node nobody named draws the how-to and never another node's content;
  * the quant step's scale of quality (issue #210): the five bands, worst first, the picked file's band marked, and
    both absences said — no file picked, and a file the one table of bits does not weigh; a saved assembly's step draws
    the same whole row and scale (issue #263), its own quant marked, the row read and not picked;
  * the keyboard stays, across a drawing, on the node, the press of the trust, a link of the facts or a press of the card (issue #747) that held it,
    and goes to the node shown when nothing of that is left (issue #748);
  * a saved assembly (stage 2): its state line read off its power switch in every state that switch has — running, on its way in or out,
    failed, not answering, stopped, laid by a plan — with the switch's lamp, a stopped one that may start said stopped, not ready; its one
    number with what it is in its hover; its stage a node a drawing, a node nobody named its Power node. What its Engine node holds — its facts, its
    card, the presses of its two switches (issue #279) — is test_js_engine_step.py's (issue #748).

The modules are loaded FOR REAL; i18n (the English words) is a stand-in.

Run: python3 scripts/test_js_launch_path.py
"""
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
import './_js_globals.mjs';
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import assert from 'node:assert/strict';
const en = (await import('../static/js/i18n/en.js')).default;
globalThis.__stubReturns = { 'i18n.t': (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (m, name) => vars[name] ?? m) };
const { PathPhase, PowerChecks, PlaceEstimate } = await import('../static/js/launch-path-state.js');
const { CheckRun } = await import('../static/js/check-run.js');
const { LaunchKeys, LaunchPath } = await import('../static/js/launch-path.js');
const { HeldControl } = await import('../static/js/held-control.js');
const { LaunchStage } = await import('../static/js/launch-stage.js');
const { CellStage } = await import('../static/js/launch-cell-stage.js');
const { LaunchSafety } = await import('../static/js/launch-safety.js');
const { SwitchState } = await import('../static/js/launch-switch-state.js');

// ── the state line ──
{
  const at = (facts) => { const p = PathPhase.ofDraft(facts); return [p.state, p.lamp, p.word, p.says]; };
  const parts = { engine: "llama-server", quant: "q4.gguf", params: "" };
  // Issue #676, the owner: «Лишнее. Ты думаешь челвоек не поймет что надо делать?» With no model picked the word stands alone: no line under it, nothing in its hover.
  assert.deepEqual(at({}), ["none", "", "No model picked", ""]);
  const bare = LaunchPath.phaseHtml(PathPhase.ofDraft({}));
  assert.ok(bare.includes("<b>No model picked</b></div>") && !bare.includes("title=") && !bare.includes("launch-path-says"), `nothing under the word and nothing in its hover: ${bare}`);
  // The assembly a link names and the machine does not have (issue #652): said where «No model picked» stood, and no longer once a model is picked.
  const absent = { cell: "cdead0001", host: "Box" };
  assert.deepEqual(at({ absent }), ["absent", "", "No such assembly here", "Box has no assembly cdead0001. It may have been deleted."]);
  assert.equal(at({ absent, model: true, picked: { engine: "", quant: "", params: "" } })[0], "building", "negative: with a model picked its own step is said");
  assert.equal(PathPhase.ofDraft({ absent }).waits, "", "it asks for no switch");
  // Anybody writes an address: both names go to the page as words, in the sentence and in its hover.
  const typed = LaunchPath.phaseHtml(PathPhase.ofDraft({ absent: { cell: '<img src=x onerror=alert(1)>', host: '"><b id=x>' } }));
  assert.deepEqual([typed.includes("<img"), typed.includes("<b id"), typed.match(/&lt;img src=x onerror=alert\(1\)&gt;/g).length, typed.match(/&quot;&gt;&lt;b id=x&gt;/g).length], [false, false, 2, 2]);
  // Six languages: the word is another one than «No model picked», and the sentence names the assembly and the machine; in Russian the owner's words.
  const said = {};
  for (const lang of ["en", "zh", "es", "de", "ru", "ar"]) {
    const words = (await import(`../static/js/i18n/${lang}.js`)).default;
    said[lang] = [words.pathPhaseAbsent, words.pathSayAbsent];
    assert.ok(words.pathPhaseNone && !("pathSayNone" in words), `${lang}: the word is there, and its hint is in no dictionary (#676)`);
    assert.ok(words.pathPhaseAbsent && words.pathPhaseAbsent !== words.pathPhaseNone && words.pathSayAbsent.includes("{cell}") && words.pathSayAbsent.includes("{host}"), lang);
  }
  assert.equal(new Set(Object.values(said).map(String)).size, 6, "each language in its own words");
  assert.deepEqual(said.ru, ["Такой сборки здесь нет", "Сборки {cell} на {host} нет. Возможно, её удалили."]);
  assert.deepEqual(at({ model: true, picked: { engine: "", quant: "", params: "" } }), ["building", "", "Building", "step 1 of 3 · choose an engine ID"]);
  assert.deepEqual(at({ model: true, picked: { engine: "llama-server", quant: "", params: "" } }), ["building", "", "Building", "step 2 of 3 · choose a quant"]);
  // Whole, no set chosen: the settings are optional, and the line says so — the step is still the third, not "assembled".
  assert.deepEqual(at({ model: true, whole: true, picked: parts }), ["building", "", "Building", "step 3 of 3 · settings, optional"]);
  assert.deepEqual(at({ model: true, whole: true, picked: { ...parts, params: "maker" } }), ["assembled", "", "Assembled", "lock it to place it on the machine"]);
  // An engine and a quant that make no launch (the engine refused for the model) are the engine's step again, never "step 3".
  assert.deepEqual(at({ model: true, whole: false, picked: parts }), ["building", "", "Building", "step 1 of 3 · choose an engine ID"]);
  const locked = { model: true, whole: true, picked: parts, fixed: true };
  for (const canStart of [true,false]) {
    const uncertain={...locked, planned:true, admin:true, where:"GPU 1", canStart, uncertainty:"unknown size", start:"go"};
    assert.equal(PathPhase.ofDraft(uncertain).state,"unknown");
    assert.equal(PowerChecks.ofDraft(uncertain).rows.find(r=>r.id==="fits").ok,false);
    const toggle=SwitchState.powerOfDraft(uncertain);
    assert.equal(toggle.state,"unknown");
    assert.equal(toggle.live,canStart);
  }
  assert.deepEqual(at(locked), ["locked", "", "Locked", "drag it onto GPU or RAM above"]);
  assert.deepEqual(at({ ...locked, admin: true }), ["locked", "", "Locked", "press “Put it here” or drag it onto GPU or RAM above"], "issue #753: the step's own press is named to the one who has it");
  assert.deepEqual(at({ ...locked, planned: true, canStart: false, where: "GPU 0" }), ["nofit", "trouble", "Doesn't fit", "GPU 0 cannot hold it"]);
  assert.deepEqual(at({ ...locked, planned: true, canStart: true, where: "GPU 1 · RAM", admin: false }), ["ready", "", "Ready", "only an administrator can start it"]);
  assert.deepEqual(at({ ...locked, planned: true, canStart: true, where: "GPU 1 · RAM", admin: true, estimate: "≈31.0 GiB on GPU 1 + ≈41.0 GiB in RAM" }),
    ["ready", "", "Ready", "starts on GPU 1 · RAM · ≈31.0 GiB on GPU 1 + ≈41.0 GiB in RAM"]);
  assert.equal(at({ ...locked, planned: true, canStart: true, where: "GPU 1", admin: true }).at(3), "starts on GPU 1", "negative: no estimate is left out, not drawn as \" · \"");
  assert.deepEqual(at({ ...locked, planned: true, canStart: true, admin: true, busy: true }), ["starting", "moving", "Starting", "the start is being made"]);
  // Issue #703: placed, and the model's own Python code is not trusted. That is the one thing said until it is, whatever else the place or
  // another refusal has to say, and it asks for no switch: the press stands in the warning beside the card. Negative: with no place yet the
  // place is asked first, a start being made is told as itself, and with nothing to trust the line is what it was.
  const trust = { words: "the whole warning", alias: "u-trust", why: "" };
  const placed = { ...locked, planned: true, canStart: true, admin: true, where: "GPU 0" };
  for (const over of [{}, { canStart: false }, { admin: false }, { uncertainty: "unknown size" }, { group: { words: "another refusal", label: "x" } }])
    assert.deepEqual(at({ ...placed, ...over, trust }), ["locked", "", "Locked", "trust the model's code first"], `the few words first: ${JSON.stringify(over)}`);
  assert.equal(PathPhase.ofDraft({ ...placed, trust }).waits, "");
  assert.deepEqual([at({ ...locked, trust }).at(3), at({ ...placed, trust, busy: true }).at(3), at({ ...placed, trust: null }).at(3)],
    ["drag it onto GPU or RAM above", "the start is being made", "starts on GPU 0"]);
  // A phase nobody named is no phase at all: it says nothing is built, never a state guessed from its name.
  assert.equal(new PathPhase("cooking").state, "none");
  assert.equal(new PathPhase("ready", "x").state, "ready", "negative: a phase of the table is kept");
  // Issue #133: the switch the line asks the operator to turn — the lock once assembled, the power once laid where it fits, for a viewer
  // too (the switch says why it stays shut); none while a step, the place, a smaller place or a start is what the line speaks of.
  const waits = (facts) => PathPhase.ofDraft(facts).waits;
  assert.deepEqual([waits({}), waits({ model: true, picked: { engine: "", quant: "", params: "" } }), waits({ model: true, whole: true, picked: parts }),
    waits({ model: true, whole: true, picked: { ...parts, params: "maker" } }), waits(locked), waits({ ...locked, planned: true, canStart: false }),
    waits({ ...locked, planned: true, canStart: true, admin: false }), waits({ ...locked, planned: true, canStart: true, admin: true }),
    waits({ ...locked, planned: true, canStart: true, admin: true, busy: true })],
    ["", "", "", "fix", "", "", "power", "power", ""], "the lock waits once assembled, the power once ready; nothing else waits on a switch");
  assert.equal(new PathPhase("cooking").waits, "", "negative: a phase nobody named asks for no switch");
}

// ── the state line of a saved assembly: read off its power switch, one table ──
{
  const at = (cell, line = {}) => { const power = SwitchState.powerOfCell({ admin: true, ...cell }); const p = PathPhase.ofCell({ power, ...line });
    return [power.state, p.state, p.lamp === (power.state === "room" ? "trouble" : power.lamp), p.word, p.says]; };
  const stop = 'data-node-cell-stop="h1"', launch = 'data-node-cell-launch="h1"';
  const running = PathPhase.ofCell({ power: SwitchState.powerOfCell({ admin: true, phase: "running", stop }) });
  assert.equal(LaunchPath.phaseHtml(running),
    '<div class="launch-path-phase is-running" data-t="machine-build-phase" data-t-state="running" role="status"><span class="launch-path-lamp is-on" aria-hidden="true"></span><b>Running</b></div>');
  assert.deepEqual([
    at({ phase: "running", stop }),
    at({ phase: "running", stop, stopping: true }),
    at({ phase: "loading", stop }),
    at({ phase: "loading", stop, retry: { try: 3 } }),
    at({ phase: "error", launch, retry: { try: 2 } }),
    at({ phase: "broken", stop }),
    at({ phase: "broken", stop }, { reason: "  " }),
    at({ phase: "broken", stop }, { reason: "health check fails" }),
    at({ phase: "error", launch }),
    at({ phase: "error", launch }, { reason: "out of memory" }),
    at({ phase: "stopped", launch }),
    at({ phase: "stopped", playWhy: "no model yet" }),
    at({ phase: "stopped", launch, planned: true, canStart: true, planStart: "x", where: "GPU 1" }, { planned: true, where: "GPU 1" }),
    at({ phase: "stopped", launch, planned: true, canStart: false }, { planned: true, where: "GPU 0" }),
    at({ phase: "orbiting" }),
    at({ phase: "running", stop }, { check: "a check is running" }),
    at({ phase: "loading", stop }, { check: "a check is running" }),
    at({ phase: "loading", stop, retry: { try: 3 } }, { check: "a check is running" }),
    at({ phase: "running", stop, stopping: true }, { check: "a check is running" }),
  ], [
    ["running", "running", true, "Running", ""],
    ["stopping", "stopping", true, "Stopping", "it is letting its memory go"],
    ["starting", "starting", true, "Starting", "the start is being made"],
    ["starting", "starting", true, "Starting", "the start is being made · try\u00a03"],
    ["retry", "retry", true, "Restarting", "the scout restarts it by itself · try\u00a02"],
    ["broken", "broken", true, "Not answering", "its process runs but does not answer"],
    ["broken", "broken", true, "Not answering", "its process runs but does not answer"],
    ["broken", "broken", true, "Not answering", "health check fails"],
    ["failed", "error", true, "Failed", ""],
    ["failed", "error", true, "Failed", ""],
    ["ready", "stopped", true, "Stopped", "turn on “Power” to start it, or drag it onto another lane"],
    ["standing", "stopped", true, "Stopped", "no model yet"],
    ["ready", "ready", true, "Ready", "starts on GPU 1"],
    ["room", "nofit", true, "Doesn't fit", "GPU 0 cannot hold it"],
    ["unknown", "unknown", true, "Unknown", "the machine does not say what it does"],
    // Issue #778: whose run it is stands beside its word while it runs and while it comes, and one that goes says that it goes.
    ["running", "running", true, "Running", "a check is running"],
    ["starting", "starting", true, "Starting", "a check is running"],
    ["starting", "starting", true, "Starting", "a check is running · try\u00a03"],
    ["stopping", "stopping", true, "Stopping", "it is letting its memory go"],
  ], "every state of the power switch is one state of the line, with the switch's lamp (a place too small is said in red); a broken one says the board's reason when it gives one, a failed one says nothing under its word (#737)");
  assert.ok(!LaunchPath.phaseHtml(PathPhase.ofCell({ power: SwitchState.powerOfCell({ admin: true, phase: "error", launch }), reason: "crashed 4 times" })).includes("crashed"),
    "negative: the reason of a failed start is not written under the word «Failed»");
  assert.deepEqual(Object.keys(PathPhase.CELL).sort(), Object.keys(SwitchState.LOOKS).filter((state) => ["running", "broken", "starting", "stopping", "ready", "room", "failed", "retry", "standing", "admin", "unknown"].includes(state)).sort(),
    "the table reads every state SwitchState.powerOfCell gives, and no draft's state");
  assert.equal(PathPhase.ofCell({ power: SwitchState.powerOfCell({ admin: true, phase: "stopped", launch }), planned: true, where: "GPU 1" }).state, "ready",
    "negative: a stopped assembly is ready only where a plan lays it");
  // Issue #133: a saved assembly laid where it fits waits on its power as a draft does; one running or stopped asks for no switch.
  assert.deepEqual([
    PathPhase.ofCell({ power: SwitchState.powerOfCell({ admin: true, phase: "stopped", launch, planned: true, canStart: true, planStart: "x" }), planned: true }).waits,
    PathPhase.ofCell({ power: SwitchState.powerOfCell({ admin: true, phase: "running", stop }) }).waits,
    PathPhase.ofCell({ power: SwitchState.powerOfCell({ admin: true, phase: "stopped", launch }) }).waits,
  ], ["power", "", ""]);
  assert.equal(PathPhase.ofCell({}).state, "unknown", "no switch at all is no state guessed");
  assert.deepEqual([undefined, null, { passes: null }, { passes: 3 }, { passes: 0 }, { passes: null, unsure: true }].map((check) => [CheckRun.words(check), CheckRun.apart(check)]),
    [["", false], ["", false], ["a check is running", false], ["a check is running: loop × 3", true], ["a check is running, without loop", true], ["a check is running", true]],
    "#778: a number is the check's own, 0 one pass among them; null is a run of the saved settings, and it serves everybody. #787: one of which nobody can say the number serves nobody");
  // Issue #753: a viewer is not told to turn on a switch that is not theirs. Said as for the launch being built; what else a build does is said to everybody.
  assert.deepEqual([
    at({ phase: "stopped", launch, admin: false }), at({ phase: "stopped", launch, admin: false }, { since: "not started yet" }),
    at({ phase: "stopped", launch, admin: false, planned: true, canStart: true, planStart: "x" }, { planned: true, where: "GPU 1" }),
    at({ phase: "stopped", launch, admin: false, planned: true, canStart: false }, { planned: true, where: "GPU 0" }),
    at({ phase: "stopped", admin: false, playWhy: "no model yet" }), at({ phase: "running", stop, admin: false }), at({ phase: "error", launch, admin: false }),
  ], [
    ["admin", "stopped", true, "Stopped", "only an administrator can start it"], ["admin", "stopped", true, "Stopped", "not started yet · only an administrator can start it"],
    ["admin", "ready", true, "Ready", "only an administrator can start it"], ["room", "nofit", true, "Doesn't fit", "GPU 0 cannot hold it"],
    ["standing", "stopped", true, "Stopped", "no model yet"], ["running", "running", true, "Running", ""], ["failed", "error", true, "Failed", ""],
  ], "#753: the line of a saved assembly in a viewer's hands; negative: a place too small and the board's reason are told to them as to anybody");
  // Issue #158: a stopped assembly says since when it stands, first, by the words the list's rule gives (LastStop.since); a running one says none.
  const since = "since November 16, 2026 at 11:42 AM";
  assert.deepEqual([
    at({ phase: "stopped", launch }, { since }),
    at({ phase: "stopped", playWhy: "no model yet" }, { since: "not started yet" }),
    at({ phase: "running", stop }, { since }),
    at({ phase: "stopped", launch, planned: true, canStart: true, planStart: "x", where: "GPU 1" }, { planned: true, where: "GPU 1", since }),
  ].map((row) => row[4]), [
    "since November 16, 2026 at 11:42 AM · turn on “Power” to start it, or drag it onto another lane",
    "not started yet · no model yet",
    "",
    "starts on GPU 1",
  ], "issue #158: the line of a stopped assembly says since when it stands before how it starts; negative: a running one, and one a plan lays "
     + "somewhere, say nothing of a stop");
}

// ── what a start waits for: all ticked exactly when the power switch is ready ──
{
  let cases = 0;
  const wanted = { words: "the whole warning", alias: "u-trust", why: "" };
  for (const whole of [false, true]) for (const fixed of [false, true]) for (const planned of [false, true]) for (const canStart of [false, true]) for (const admin of [false, true]) for (const trust of [null, wanted]) {
    // What the page can be in: a lock needs a whole launch, a plan a lock, a place that holds it a plan; the trust is asked for beside a
    // placed card only (issue #703).
    if ((fixed && !whole) || (planned && !fixed) || (canStart && !planned) || (trust && !planned)) continue;
    cases += 1;
    const facts = { whole, fixed, planned, canStart, admin, trust, where: "GPU 1" };
    const checks = PowerChecks.ofDraft(facts);
    const power = SwitchState.powerOfDraft({ ...facts, start: 'data-machine-plan-start="new"' });
    assert.equal(checks.ready, power.state === "ready", `the list and the switch tell one story: ${JSON.stringify(facts)}`);
    assert.equal(checks.rows.every((row) => row.ok === (row.why === "")), true, "a row met says no reason, a row not met says its reason");
  }
  assert.equal(cases, 14, "every case the page can be in is read");
  const none = PowerChecks.ofDraft({});
  assert.deepEqual(none.rows.map((row) => [row.id, row.ok, row.words, row.why]), [
    ["parts", false, "Engine and quant chosen", "choose them in steps 1 and 2"],
    ["locked", false, "The assembly is locked", "turn “Lock assembly” on"],
    ["place", false, "A place on the machine", "drag the assembly onto a lane"],
    ["fits", false, "It fits there", "known once it has a place"],
    ["admin", false, "You may start models", "only an administrator can start a model"],
  ]);
  // A place that does not hold it: the fit is no longer "known once it has a place" but the place's own refusal.
  const small = PowerChecks.ofDraft({ whole: true, fixed: true, planned: true, canStart: false, admin: true, where: "GPU 0" });
  assert.deepEqual(small.rows.find((row) => row.id === "fits"), { id: "fits", ok: false, words: "It fits there", why: "GPU 0 cannot hold it" });
  assert.equal(small.ready, false);
  assert.equal(PowerChecks.ofDraft({ whole: true, fixed: true, planned: true, canStart: true, admin: true }).ready, true, "negative: all met is ready");
  // Issue #703: every line ticked and the trust missing is no readiness; the warning under the list says what is missing (LaunchStage.trustHtml).
  const untrusted = PowerChecks.ofDraft({ whole: true, fixed: true, planned: true, canStart: true, admin: true, trust: wanted });
  assert.deepEqual([untrusted.ready, untrusted.rows.every((row) => row.ok)], [false, true]);
}

// ── what a placed assembly takes ──
{
  const gb = (v) => Number(v).toFixed(1);
  const words = (place, over = {}) => new PlaceEstimate(place, { gb, ...over }).words();
  assert.equal(words({ verdict: "spill", cards: [{ index: "1", gb: 31 }], ramGb: 41, needGb: 72 }), "≈31.0\u00a0GiB on GPU 1 + ≈41.0\u00a0GiB in RAM", "the card and the RAM (issue #100)");
  assert.equal(words({ verdict: "cards", cards: [{ index: "0", gb: 10 }, { index: "1", gb: 12.5 }], ramGb: 0, needGb: 22.5 }), "≈22.5\u00a0GiB on the cards");
  assert.equal(words({ verdict: "card", cards: [{ index: "1", gb: 31 }], ramGb: 0, needGb: 31 }, { unweighed: true }), "≈31.0\u00a0GiB on GPU 1 · Process RAM usage is measured after launch",
    "a share of RAM nobody weighs is said, never left out");
  assert.equal(words({ verdict: "card", cards: [{ index: "1", gb: 31 }], ramGb: 0, needGb: 31 }), "≈31.0\u00a0GiB on GPU 1", "negative: a weighed one says no such note");
  assert.equal(words({ verdict: "unknown", cards: [], ramGb: 0, needGb: null }), "size not known");
  assert.equal(words({ verdict: "unsized", cards: [{ index: "0", gb: 0 }], ramGb: 0, needGb: null }), "goes to GPU 0");
  assert.equal(words({ verdict: "none", cards: [], ramGb: 0, needGb: 227.5 }), "needs ≈227.5\u00a0GiB");
  // Issue #147: a figure that is the engine's share of its cards says so — a 1.1 GB model read «needs ≈21.6 GB», vLLM's 90% of a 24 GB card.
  const share = (short, weightsGb = 1.1) => ({ pct: 90, weightsGb, short, field: "GPU_MEMORY_UTILIZATION" });
  for (const [short, fact, action] of [["room", "no card has that free", "lower"], ["over", "the model with its cache does not fit that share", "raise"]]) {
    const estimate = field => words({ verdict: "none", needGb: 21.6, share: { ...share(short), field } });
    assert.ok(estimate("FRACTION").includes("(FRACTION)") && estimate("FRACTION").includes(`${action} FRACTION in Settings`));
    assert.equal(estimate(""), `the engine reserves ≈21.6\u00a0GiB, 90% of each card it takes, whatever the model weighs; the model itself ≈1.1\u00a0GiB · ${fact}`);
  }
  const reserves = "the engine reserves ≈21.6\u00a0GiB, 90% of each card it takes (GPU_MEMORY_UTILIZATION), whatever the model weighs; the model itself ≈1.1\u00a0GiB";
  assert.equal(words({ verdict: "none", cards: [], ramGb: 0, needGb: 21.6, share: share("room") }),
    `${reserves} · no card has that free: lower GPU_MEMORY_UTILIZATION in Settings, or pick an engine that takes only what the model needs`,
    "the share, the model's own weight and the way out; negative: not «needs ≈21.6 GiB», as if the model needed it");
  assert.equal(words({ verdict: "none", cards: [], ramGb: 0, needGb: 21.6, share: share("over") }),
    `${reserves} · the model with its cache does not fit that share: raise GPU_MEMORY_UTILIZATION in Settings, or give it more cards`,
    "a model that does not fit the share says that, not that the cards are short");
  assert.equal(words({ verdict: "none", cards: [], ramGb: 0, needGb: 21.6, share: share("ram") }), `${reserves} · won't fit now`,
    "a share short of RAM for the weights it leaves there claims no card short of room");
  assert.equal(words({ verdict: "card", cards: [{ index: "1", gb: 21.6 }], ramGb: 0, needGb: 21.6, share: share("") }),
    "≈21.6\u00a0GiB on GPU 1 · the engine's share: 90% of each card it takes (GPU_MEMORY_UTILIZATION), whatever the model weighs; the model itself ≈1.1\u00a0GiB",
    "a share that fits says what the figure is, too");
  assert.equal(words({ verdict: "card", cards: [{ index: "1", gb: 21.6 }], ramGb: 0, needGb: 21.6, share: share("", null) }),
    "≈21.6\u00a0GiB on GPU 1 · the engine's share: 90% of each card it takes (GPU_MEMORY_UTILIZATION), whatever the model weighs; what the model weighs is not known",
    "a model nobody weighed is said so, never a zero");
  assert.equal(words({ verdict: "none", cards: [], ramGb: 0, needGb: null }), "won't fit now", "a refusal nobody sized says it does not fit, not a zero");
  assert.equal(words({ verdict: "ram", cards: [], ramGb: 0, needGb: 0 }), "size not known", "negative: figures of nothing are no figure");
  assert.equal(words(null), "");
  assert.deepEqual([null, { verdict: "unknown" }, { verdict: "unsized" }, { verdict: "card" }].map((place) => new PlaceEstimate(place).state), ["none", "unknown", "unknown", "known"]);
}

// ── the switch in the path: its tile, its words at its right, one form ──
{
  const lock = SwitchState.lockOfDraft({ whole: true, fixed: false });
  const tileOf = (html) => (html.match(/<button type="button" class="launch-safety-toggle"[\s\S]*?<\/button>/) || [""])[0];
  const row = LaunchSafety.html(lock, "new");
  assert.equal(tileOf(row), LaunchSafety.toggleHtml(lock, "new"), "the tile is the switch's own press, by its hooks");
  assert.ok(row.startsWith('<div class="launch-safety-switch is-fix is-live"'), "a switch of its kind and its state, for the motion and the css");
  assert.ok(!row.includes("is-row") && LaunchSafety.toggle === undefined && LaunchSafety.row === undefined,
    "negative: one form only — the column form of the old strip, its pair and its row class are gone with it (issue #104)");
  const said = '<span class="launch-safety-words"><span class="launch-safety-label">Lock assembly</span><span class="launch-safety-state" data-t="launch-safety-state" data-t-id="new:fix">ready to lock</span></span>';
  assert.ok(row.endsWith(`${said}</div>`), "its label and its line at its right, and nothing after them");
  assert.ok(LaunchSafety.html(lock, "new", (words) => `<b>${words}</b>`).endsWith(`</button><b>${said}</b></div>`),
    "its words are given to whoever draws them as something more (the power's are a press), and its tile stands outside of it");
}

// ── the path ──
const fix = SwitchState.lockOfDraft({ whole: true, fixed: true });
const power = SwitchState.powerOfDraft({ admin: true, fixed: true, planned: true, canStart: false, where: "GPU 0" });
const view = (over = {}) => ({ open: true, shown: "engine", key: "new", fix, power, phase: new PathPhase("locked", "drag it"), number: "", tools: "",
  nodes: { model: { words: "Zeta", done: true }, engine: { words: "🦙 llama.cpp", done: true }, quant: { words: "Q4_K_M · 17.6 GiB", done: true, next: false },
           params: { words: "No set" }, place: { words: "GPU 0 · too small", bad: true } }, ...over });
{
  const html = LaunchPath.html(view());
  const order = [...html.matchAll(/data-build-step="([a-z]+)"[^>]*data-t="machine-build-(?:step|show-power)"|class="launch-path-switch is-([a-z]+)/g)].map((m) => m[1] || `switch:${m[2]}`);
  assert.deepEqual(order, ["model", "engine", "quant", "params", "switch:fix", "place", "switch:power", "power"],
    "Model → 1 Engine → 2 Quant → 3 Settings → the lock → 4 Place → the power, whose words are its step's press; the power is the last (issue #676)");
  assert.deepEqual(LaunchPath.STEPS, ["model", "engine", "quant", "params", "place", "power"], "every node a press may show, the power's too");
  // Issue #676: the step «Summary and talk» is gone, for an assembly being built and for a saved one; its conversation is the power's.
  assert.ok(![html, LaunchPath.html(view({ key: "c22011", number: "assembly c22011" })), LaunchPath.html(view({ open: false }))].some((drawn) => /data-build-step="talk"|is-talk/.test(drawn)),
    "negative: no step of the talk is on any path");
  const nodes = [...html.matchAll(/<button type="button" class="launch-path-node is-([a-z]+)([^"]*)" data-build-step="[a-z]+" data-machine-own aria-pressed="(true|false)"( disabled)? data-t="machine-build-step" data-t-id="[a-z]+" data-t-state="([a-z]+)" title="([^"]*)">[\s\S]*?<small>([^<]*)<\/small><strong[^>]*>(?:<span>)?([^<]*)(?:<\/span>)?<\/strong><\/span><b class="launch-path-mark" aria-hidden="true">([^<]*)<\/b>/g)]
    .map((m) => [m[1], m[3] === "true", !!m[4], m[5], m[7], m[8], m[9], m[6]]);
  assert.deepEqual(nodes, [
    ["model", false, false, "done", "Model", "Zeta", "", "Model · Zeta"],
    ["engine", true, false, "done", "1 · Engine ID", "🦙 llama.cpp", "⟦done⟧", "1 · Engine ID · 🦙 llama.cpp"],
    ["quant", false, false, "done", "2 · Quant", "Q4_K_M · 17.6 GiB", "⟦done⟧", "2 · Quant · Q4_K_M · 17.6 GiB"],
    ["params", false, false, "open", "3 · Settings", "No set", "", "3 · Settings · No set"],
    ["place", false, false, "bad", "4 · Place", "GPU 0 · too small", "⟦error⟧", "4 · Place · GPU 0 · too small"],
  ], "each step says its number, its value and its mark, the whole of it in the node's hover (a long model name is cut on the path); the one "
     + "shown is pressed; the model wears no tick");
  // #747: the model's name is a name, kept on one line; what the other steps say is a reason, and stays as it was.
  assert.deepEqual([...html.matchAll(/<strong[^>]*>[\s\S]*?<\/strong>/g)].map((m) => m[0]).filter((one) => !one.includes("launch-safety")),
    ['<strong class="launch-path-line"><span>Zeta</span></strong>', "<strong>🦙 llama.cpp</strong>", "<strong>Q4_K_M · 17.6 GiB</strong>", "<strong>No set</strong>",
     "<strong>GPU 0 · too small</strong>"], "#747: the model's name alone is kept on one line");
  assert.ok(LaunchPath.html(view({ nodes: { ...view().nodes, model: { words: 'a<b>"c', done: true } } })).includes("<span>a&lt;b&gt;&quot;c</span>"), "#747: the name is words, not markup");
  assert.ok(LaunchPath.html(view({ nodes: { ...view().nodes, place: { words: "after the lock", dim: true } } })).includes('class="launch-path-node is-place is-dim"')
    && !html.includes("is-dim"), "a step that waits for another is dim; negative: none is by itself");
  assert.ok(html.includes('class="launch-path-node is-place is-bad"') && !html.includes("is-place is-done"), "negative: a place too small is no place done");
  // The next step is framed and marked; a step done is not the next one.
  const next = LaunchPath.html(view({ nodes: { ...view().nodes, params: { words: "No set", next: true } } }));
  assert.ok(/class="launch-path-node is-params is-next"[\s\S]*?<b class="launch-path-mark" aria-hidden="true">⟦next⟧<\/b>/.test(next));
  assert.ok(!html.includes("is-next"), "negative: nothing next, nothing framed");
  // No model: every step shut, the ▸ too; the switches stay what their states say.
  const shut = LaunchPath.html(view({ open: false, shown: "howto" }));
  assert.equal((shut.match(/data-t="machine-build-step"/g) || []).length, (shut.match(/ disabled data-t="machine-build-step"/g) || []).length, "with no model every step is shut");
  assert.ok(/data-build-step="power" data-machine-own aria-pressed="false" disabled data-t="machine-build-show-power"/.test(shut));
  assert.ok(!/ disabled data-t="machine-build-step"/.test(html), "negative: with a model none is shut");
  // Issue #676: the power's words, its line of now and its ⟦right⟧ are one press, which shows its step as any step's does; the toggle stands
  // outside of it and is the only thing that turns the power, so a hand that misses it stops nothing.
  const powerRow = html.slice(html.indexOf('<div class="launch-path-switch is-power'));
  const press = (powerRow.match(/<button type="button" class="launch-path-show"[\s\S]*?<\/button>/) || [""])[0];
  assert.equal(press, '<button type="button" class="launch-path-show" data-build-step="power" data-machine-own aria-pressed="false" data-t="machine-build-show-power"'
    + ` title="Power · ${power.words}"><span class="launch-safety-words"><span class="launch-safety-label">Power</span><span class="launch-safety-state" data-t="launch-safety-state" data-t-id="new:power">${power.words}</span></span>`
    + '<span class="launch-path-go" aria-hidden="true">⟦right⟧</span></button>', "the press says what the row says, whole in its hover, and is named by its words");
  assert.ok(!press.includes("launch-safety-toggle") && powerRow.indexOf("launch-safety-toggle") < powerRow.indexOf(press) && !/data-node-cell|role="switch"/.test(press),
    "negative: the press has nothing of the toggle's");
  assert.deepEqual([(html.match(/data-build-step="power"/g) || []).length, (html.match(/class="launch-path-show"/g) || []).length], [1, 1],
    "one hook of the step, so the keyboard comes back to where it was; negative: the lock has no step to show");
  assert.ok(/class="launch-path-show"[^>]* aria-pressed="true"/.test(LaunchPath.html(view({ shown: "power" }))), "pressed while its step is shown");
  // The switches are the states handed in, under the key handed in.
  assert.ok(html.includes('data-t="launch-safety-toggle" data-t-id="new:fix" data-t-state="locked"') && html.includes('data-t="launch-safety-toggle" data-t-id="new:power" data-t-state="room"'));
  assert.equal((html.match(/class="launch-safety-switch is-/g) || []).length, 2);
  assert.ok(html.includes('<div class="launch-path-switch is-power is-shown">') === false && LaunchPath.html(view({ shown: "power" })).includes('<div class="launch-path-switch is-power is-shown">'),
    "the power's row is lit while its node is shown, and not otherwise");
  // Issue #133: the switch the line asks for is marked, the one row of it; another phase marks none.
  const marked = (phase, over = {}) => [...LaunchPath.html(view({ phase, ...over })).matchAll(/<div class="launch-path-switch is-([a-z]+)[^"]*"( data-build-waits="([a-z]+)")?>/g)]
    .map((m) => [m[1], m[3] || ""]);
  assert.deepEqual([marked(new PathPhase("ready", "x")), marked(new PathPhase("assembled", "x")), marked(new PathPhase("locked", "x")),
    marked(new PathPhase("ready", "x"), { shown: "power" })],
    [[["fix", ""], ["power", "power"]], [["fix", "fix"], ["power", ""]], [["fix", ""], ["power", ""]], [["fix", ""], ["power", "power"]]],
    "«Ready» marks the power's row, «Assembled» the lock's; «Locked» marks none; the power's row lit as shown keeps its mark");
  // The state line and the foot.
  assert.ok(html.includes('<div class="launch-path-phase is-locked" data-t="machine-build-phase" data-t-state="locked" role="status"><span class="launch-path-lamp" aria-hidden="true"></span><b>Locked</b><span class="launch-path-says" title="drag it">drag it</span></div>'));
  assert.ok(LaunchPath.html(view({ phase: new PathPhase("nofit", "x") })).includes('<span class="launch-path-lamp is-trouble"'), "a lamp of its colour when it has one");
  assert.ok(!html.includes('data-t="machine-build-number"') && LaunchPath.html(view({ number: "assembly c22011" })).includes('<span class="launch-path-number" data-t="machine-build-number">assembly c22011</span>'),
    "the foot names a number only where there is one");
  const saved = LaunchPath.html(view({ number: "assembly c22011", numberTip: "its own id", title: "vendor/Zeta · Q4_K_M", tools: "<MORE>" }));
  assert.ok(saved.includes('<span class="launch-path-number" data-t="machine-build-number" title="its own id">assembly c22011</span><span class="cell-details-name">vendor/Zeta · Q4_K_M</span>')
    && saved.includes('<span class="launch-path-tools"><MORE></span></div>'),
    "a saved assembly: its one number with what it is in its hover, its name for a reader and for a question asked about it, its tools last");
  assert.ok(!LaunchPath.html(view({ number: "assembly c22011" })).includes("cell-details-name") && !LaunchPath.html(view({ title: "Zeta" })).includes("cell-details-name"),
    "negative: no number, no name; a draft has neither");
  // No ⤢ at the foot (issue #497, the owner, 2026-12-05): since #492 the block stands at the window's bottom, and its press made it no taller.
  assert.ok([html, saved].every((drawn) => !drawn.includes("data-build-wide") && !drawn.includes("machine-build-wide") && !drawn.includes("⟦expand⟧")),
    "negative: neither a draft's foot nor a saved assembly's draws ⟦expand⟧");
  assert.ok(html.includes('<div class="launch-path-rail" data-build-rail>'), "the rail is where a card carried from the stage is let go");
  // The low block (the owner, 2026-11-15): the nodes scroll in a room of their own, between the state line before it and the foot after it.
  const where = (needle) => html.indexOf(needle);
  assert.ok(html.includes('<div class="launch-path-nodes" data-build-nodes><div class="launch-path-rail" data-build-rail>')
    && where('data-t="machine-build-phase"') < where("data-build-nodes") && where("data-build-nodes") < where('class="launch-path-foot"')
    && (html.split("data-build-nodes")[1].split('class="launch-path-foot"')[0].match(/data-t="machine-build-step"/g) || []).length === 5,
    "the room holds the rail with every node; the state line stands before it, the foot after it — neither scrolls with the nodes");
}

// ── the keyboard in the block, through a drawing of it (issue #703) ──
{
  // Elements by their attributes, asked by the selectors the module really uses; a node of the path stands in the path's room, and the page
  // scrolls that room to a node the keyboard reaches (room-scroll.js `bring`).
  const has = (attrs, part) => [...part.matchAll(/\[([\w-]+)(?:="([^"]*)")?\]/g)].every(([, name, value]) => name in attrs && (value === undefined || attrs[name] === value));
  const page = (...all) => {
    const doc = { activeElement: null, room: { scrollTop: 40 }, moved: [] };
    const els = all.map((attrs) => {
      const inRoom = "data-build-step" in attrs;
      const el = { attrs, dataset: { buildStep: attrs["data-build-step"] },
        matches: (sel) => { const parts = sel.split(" "); return has(attrs, parts.pop()) && parts.every((part) => has(inRoom ? { "data-build-nodes": "" } : {}, part)); },
        closest: (sel) => (inRoom && sel === "[data-build-nodes]" ? doc.room : null),
        focus: (how) => { doc.activeElement = el; doc.moved.push(how); if (inRoom) doc.room.scrollTop = 0; } };
      return el;
    });
    doc.querySelector = (sel) => els.find((el) => el.matches(sel)) || null;
    doc.hold = (sel) => { doc.activeElement = doc.querySelector(sel); return doc; };
    return doc;
  };
  const press = { "data-build-trust": "" };
  const node = (step, shown = false) => ({ "data-build-step": step, "aria-pressed": String(shown) });
  const nodes = [node("engine"), node("place", true), node("power")];
  // From one drawing to the next: what holds the keyboard after it, how it was given, and where the path's room stands.
  const carried = (before, sel, after) => { const held = LaunchKeys.held(before.hold(sel)); LaunchKeys.resume(after, held);
    return [after.activeElement?.attrs ?? null, after.moved, after.room.scrollTop]; };
  const still = [{ preventScroll: true }];
  assert.deepEqual(carried(page(press, ...nodes), "[data-build-trust]", page(press, ...nodes)), [press, still, 40], "the warning written again: its press keeps the keyboard");
  assert.deepEqual(carried(page(press, ...nodes), "[data-build-trust]", page(...nodes)), [node("place", true), still, 40],
    "the press made and gone with its warning: the node the stage shows has the keyboard, never the body");
  for (const step of ["engine", "place", "power"])
    assert.deepEqual(carried(page(...nodes), `[data-build-step="${step}"]`, page(...nodes))[0]["data-build-step"], step, "a node keeps it by its step, whichever is shown");
  assert.deepEqual(carried(page(...nodes), '[data-build-step="place"]', page(...nodes)), [node("place", true), still, 40], "and a drawing moves no room: the path stays where the operator scrolled it");
  assert.deepEqual([carried(page(press, ...nodes), "[data-other]", page(press, ...nodes)), carried(page(press), "[data-build-trust]", page())], [[null, [], 40], [null, [], 40]],
    "negative: the keyboard elsewhere is not taken; with nothing to give it to, nothing is done");
  assert.equal(LaunchKeys.held(null), null);
}

// ── the keyboard on a switch of the path, across a drawing (issue #676): the toggle that stopped a model starts it ──
{
  const page = (...toggles) => {
    const doc = { activeElement: null, moved: [] };
    const el = (dataset, sel, disabled = false) => { const one = { dataset, disabled, matches: (asked) => asked === sel, closest: () => null, focus: (how) => { doc.activeElement = one; doc.moved.push(how); } }; return one; };
    const all = toggles.map(([id, shut]) => el({ tId: id }, LaunchKeys.TOGGLE, shut)), node = el({ buildStep: "power" }, LaunchKeys.NODE);
    return Object.assign(doc, { hold: (id) => { doc.activeElement = all.find((one) => one.dataset.tId === id); return doc; },
      querySelector: (sel) => (sel === `${LaunchKeys.NODE}[aria-pressed="true"]` ? node : null), querySelectorAll: (sel) => (sel === LaunchKeys.TOGGLE ? all : []) });
  };
  const carried = (id, after) => { LaunchKeys.resume(after, LaunchKeys.held(page(["c1:fix"], ["c1:power"]).hold(id))); return [after.activeElement?.dataset, after.moved]; };
  const still = [{ preventScroll: true }];
  assert.deepEqual([carried("c1:power", page(["c1:fix"], ["c1:power"])), carried("c1:fix", page(["c1:fix"], ["c1:power"]))], [[{ tId: "c1:power" }, still], [{ tId: "c1:fix" }, still]],
    "a switch written again keeps the keyboard, each by its own name, and the page does not move for it");
  assert.deepEqual([carried("c1:power", page(["c1:fix"], ["c1:power", true])), carried("c1:power", page(["c2:fix"], ["c2:power"]))], [[{ buildStep: "power" }, still], [{ buildStep: "power" }, still]],
    "one that cannot hold it, and one of another assembly: the node the stage shows has it, never the top of the page");
}

// ── the keyboard on a press of the facts or of the card (issue #747), across a drawing ──
{
  // The room the card's presses stand in, as LaunchKeys asks it: every press of it, and the part each belongs to.
  const card = (...all) => {
    const doc = { activeElement: null, moved: [] };
    const els = all.map(([hook, id, part, { quantFile, ...more } = {}]) => {
      const el = { dataset: { t: hook, tId: id, ...(quantFile && { quantFile }) }, disabled: false, ...more, matches: (sel) => (sel === "textarea" ? !!more.typed : sel === LaunchKeys.PRESS),
        closest: (sel) => (sel === LaunchKeys.PART && part ? { dataset: { tId: part } } : null), focus: (how) => { doc.activeElement = el; doc.moved.push(how); } };
      return el;
    });
    doc.querySelector = () => null;
    doc.querySelectorAll = (sel) => (sel === LaunchKeys.PRESS ? els : []);
    doc.hold = (hook, id) => { doc.activeElement = els.find((el) => el.dataset.t === hook && el.dataset.tId === id); return doc; };
    return doc;
  };
  const link = ["machine-model-jump-hf", "Zeta"], pencil = (id) => ["machine-build-text-edit", id, id], add = (id) => ["machine-build-text-add", id, id];
  const box = (id, saving = false) => [["machine-build-text-input", id, id, { typed: true }], ["machine-build-text-save", id, id, { disabled: saving }], ["machine-build-text-cancel", id, id]];
  const carried = (before, hook, id, after) => { LaunchKeys.resume(after, LaunchKeys.held(before.hold(hook, id))); const at = after.activeElement?.dataset; return at ? [at.t, at.tId] : null; };
  const three = [link, pencil("note"), pencil("params"), pencil("comment")];
  assert.deepEqual([carried(card(...three), link[0], "Zeta", card(...three)), carried(card(...three), pencil("")[0], "params", card(...three))],
    [["machine-model-jump-hf", "Zeta"], ["machine-build-text-edit", "params"]], "a link or a pencil written again keeps the keyboard, each by its own name");
  assert.deepEqual(carried(card(link, ...box("note"), pencil("params")), "machine-build-text-save", "note", card(link, ...box("note", true), pencil("params"))), ["machine-build-text-input", "note"],
    "Save pressed and shut while the words are on their way: the keyboard is in their box");
  assert.deepEqual([carried(card(link, ...box("note"), pencil("params")), "machine-build-text-cancel", "note", card(link, pencil("note"), pencil("params"))),
                    carried(card(add("comment")), "machine-build-text-add", "comment", card(pencil("comment")))],
    [["machine-build-text-edit", "note"], ["machine-build-text-edit", "comment"]], "a press gone with its box or its absence: the part's own press has the keyboard, not another part's");
  const lost = card(link, pencil("note"));
  assert.deepEqual([carried(card(...three), pencil("")[0], "comment", lost), lost.moved], [null, []], "negative: a part the drawing has no more gives the keyboard to nobody else's press");
  // The bar of a file (issue #749), called by where the file lies: fetched with the keyboard on it, it has another name, and is the same bar. Of two authors' files of one name each is itself.
  const arrow = ["launch-quant-arrow", "worse", "bars"], bar = (at, file) => ["machine-build-card", `quant:${at}`, "bars", { quantFile: file }];
  const asked = [arrow, bar("Z/acme/Q4/z-q4.gguf", "z-q4"), bar("hf:acme/Z:z-q8", "z-q8")], came = [arrow, bar("Z/acme/Q4/z-q4.gguf", "z-q4"), bar("Z/acme/Q8/z-q8.gguf", "z-q8")];
  const two = [bar("Z/acme/Q8/z-q8.gguf", "z-q8"), bar("Z/beta/Q8/z-q8.gguf", "z-q8")];
  assert.deepEqual([carried(card(...asked), "machine-build-card", "quant:hf:acme/Z:z-q8", card(...came)), carried(card(...two), "machine-build-card", two[1][1], card(...two))].map((one) => one[1]),
    ["quant:Z/acme/Q8/z-q8.gguf", "quant:Z/beta/Q8/z-q8.gguf"], "the keyboard stays on the file's bar, wherever the file lies");
  // A build being stopped (issue #748): its «Stop» is gone and the press of its lock is shut, so its part has nothing to hold the keyboard.
  const change = (id, more) => ["machine-build-switch", id, "change", more];
  const stopping = card(link, change("fix", { disabled: true }), pencil("note"));
  const node = { focus: () => { stopping.activeElement = node; } };
  stopping.querySelector = (sel) => (sel === '[data-build-nodes] [data-build-step][aria-pressed="true"]' ? node : null);
  LaunchKeys.resume(stopping, LaunchKeys.held(card(link, change("power"), change("fix", { disabled: true })).hold("machine-build-switch", "power")));
  assert.equal(stopping.activeElement, node, "a press gone with nothing left of its part: the node the stage shows has the keyboard, not the top of the page");
  assert.equal(LaunchKeys.held(card(...box("note")).hold("machine-build-text-input", "note")), null, "negative: the box itself is not named here: launch-workspace.js keeps its caret as well");
}

// ── the keyboard on a control of a saved assembly's settings (issue #750), across a drawing ──
{
  // The settings as a drawing writes them: each control by what names it; `moved` — a field of the engine's editor, one node put into every drawing;
  // `card` — a press of the engine IDs' grid, which is a card (issue #748). `node` is the node of the path the stage shows.
  const page = (...all) => {
    const doc = { activeElement: null };
    const els = all.map((of) => {
      const { id = "", value, moved = false, room = true, card = false, ...dataset } = of;
      const el = { id, dataset, isConnected: true, how: [], value: value?.[0], selectionStart: value?.[1] ?? null, selectionEnd: value?.[2] ?? null, card, matches: (sel) => card && sel === LaunchKeys.PRESS,
        closest: (sel) => (room && sel === HeldControl.ROOM || moved && sel === HeldControl.MOVED ? {} : null),
        focus: (how) => { doc.activeElement = el; el.how.push(how); }, setSelectionRange: (a, b) => { el.range = [a, b]; } };
      return el;
    });
    const node = { how: [], focus: (how) => { doc.activeElement = node; node.how.push(how); } };
    return Object.assign(doc, { els, node, ownerDocument: doc, getElementById: (id) => els.find((el) => el.id === id) ?? null,
      querySelector: (sel) => (sel === `${LaunchKeys.NODE}[aria-pressed="true"]` ? node : null),
      querySelectorAll: (sel) => (sel === LaunchKeys.PRESS ? els.filter((el) => el.card) : [HeldControl.CONTROLS, "button"].some((one) => sel === `${HeldControl.ROOM} ${one}`) ? els.filter((el) => el.selectionStart === null) : []) });
  };
  // From one drawing to the next, the keyboard on the control number `at`: which one of the new page has it, how it was given, its words and its caret.
  const carried = (before, at, after) => {
    before.activeElement = before.els[at];
    const held = LaunchKeys.held(before);
    for (const el of before.els) if (!after.els.includes(el)) el.isConnected = false;
    LaunchKeys.resume(after, held);
    const now = after.activeElement;
    return now && [after.els.indexOf(now), now.how, now.value ?? null, now.range ?? null];
  };
  const still = [{ preventScroll: true }], on = { cellSettingsValue: "flash", cellSettingsWord: "1" }, off = { ...on, cellSettingsWord: "0" }, star = { t: "cell-settings-star", tId: "c1:flash" };
  const box = (value) => ({ id: "bv-context", value });
  assert.deepEqual(carried(page(on, off, star), 1, page(star, on, off)), [2, still, null, null], "a segment of a switch keeps the keyboard by its alias and its word: a hook it has none");
  assert.deepEqual(carried(page(on, star), 1, page(on, { ...star, tId: "c1:batch" }, star)), [2, still, null, null], "a press keeps it by its hook and its row, not another row's");
  assert.deepEqual(carried(page(box(["81 ", 3, 3])), 0, page(on, box(["81", 0, 0]))), [1, still, "81 ", [3, 3]], "a value keeps it with its caret, and the space typed before the next word");
  assert.deepEqual(carried(page(box(["81", 2, 2])), 0, page(box(["4096", 0, 0]))), [0, still, "4096", [2, 2]], "a value another hand wrote meanwhile is as it was drawn");
  {
    const before = page({ id: "tr-ALIAS", value: ["a", 1, 1], moved: true }), after = page(on), field = before.els[0];
    after.els.push(field);
    assert.deepEqual(carried(before, 0, after), null, "negative: the page drawn anew does not say whose the keyboard is by itself");
    assert.deepEqual([field.how, field.range], [still, [1, 1]], "a field of the editor is itself after it was moved: it has the keyboard and its caret");
  }
  assert.deepEqual([carried(page(star, on), 1, page(star, off)), carried(page(star, {}), 1, page(star, {}))], [[0, still, null, null], [0, still, null, null]],
    "a control the drawing has no more, and one nothing names, leave the keyboard to the first press of the step (#752), not to the top of the page");
  assert.deepEqual([carried(page({ room: false, ...star }), 0, page(star)), carried(page(on), 0, page())], [null, null], "negative: one outside the settings, and settings with nothing left to press, give it to nobody here");
  { const same = page(on), el = same.els[0]; same.activeElement = el; const held = LaunchKeys.held(same); LaunchKeys.resume(same, held); assert.deepEqual(el.how, [], "negative: what the drawing left in place is not focused again"); }
  // A star's own press shuts the star, and the keyboard is gone before the drawing: that one the grid gives back by itself (engine-id-grid.js `star`).
  const mark = (id) => ({ t: "model-fit-star", tId: `m:${id}`, card: true }), left = page(mark("E1"));
  assert.deepEqual(carried(page(mark("E1"), mark("E2")), 1, page(mark("E2"), mark("E1"))), [0, still, null, null], "a press of the engine IDs' grid keeps it wherever a drawing puts its ID");
  carried(page(mark("E1"), mark("E2")), 1, left);
  assert.equal(left.activeElement, left.els[0], "an ID gone from the grid between two drawings: its press is gone, and the first press of the step has the keyboard, not the top of the page");
  const none = page(); carried(page(mark("E1"), mark("E2")), 1, none);
  assert.equal(none.activeElement, none.node, "the grid gone whole, with nothing of the settings left: the node the stage shows has it (#748)");
}

// ── the keyboard in a conversation of the block (issue #746): what stands in the block is the page's, and a person types in it while the page
// writes it again — with a reading of the groups every five seconds, with another language, with a card carried in another window
{
  const { CELL_CHAT } = await import('../static/js/cell-chat.js');
  const { Page } = await import('./_js_dom.mjs');
  const drawn = () => `<div data-build-stage>${CELL_CHAT.html("c1", { running: true })}</div>`;
  const page = new Page(`<main>${drawn()}</main>`);
  page.defaultView = { innerHeight: 900 };
  const old = page.hit("[data-cell-chat-draft]");
  old.focus();
  CELL_CHAT.draft("c1", old.value = "hello world");
  old.setSelectionRange(2, 5, "backward");
  const held = LaunchKeys.held(page);
  page.hit("main").innerHTML = drawn();
  assert.equal(page.activeElement, page.body, "the drawing threw the field away, and the keyboard with it");
  LaunchKeys.resume(page.hit("main"), held);
  const field = page.hit("[data-cell-chat-draft]");
  assert.notEqual(field, old);
  assert.deepEqual([page.activeElement === field, field.value, field.selectionStart, field.selectionEnd, field.selectionDirection], [true, "hello world", 2, 5, "backward"],
    "the field written again has the keyboard, the words typed, the caret and the selection");
  page.hit("main").innerHTML = "";
  LaunchKeys.resume(page.hit("main"), held);
  assert.equal(page.activeElement, page.body, "negative: the conversation is off the page — nothing takes the keyboard instead");
  // The step beside it keeps its own way (issue #747): a press of the model's card is held by its hook, and is no part of a conversation.
  page.hit("main").innerHTML = '<div class="stage-card"><div class="stage-part" data-t-id="note"><button data-t="machine-build-text-edit" data-t-id="note">✎</button></div></div>';
  page.hit(".stage-card button").focus();
  assert.deepEqual(LaunchKeys.held(page), { hook: "machine-build-text-edit", id: "note", part: "note" });
  assert.throws(() => page.hit(".stage-card:is(button)"), /reads a tag/, "negative: the small page says so where it cannot read a selector");
}

// ── an open «⋯» of the stage, across a drawing (issue #748): it is drawn shut, and is open again after, with the keyboard where it was ──
{
  // Two engines' menus: the button, its list, two items. `open` names the engine whose list is open.
  const block = (open, { ids = ["zeta", "iota"], shut = [] } = {}) => {
    const doc = { activeElement: null, moved: [] }, els = [];
    const put = (hook, id, menu, item) => {
      const el = { dataset: { t: hook, tId: id }, disabled: false, attrs: {}, matches: (sel) => sel === LaunchKeys.PRESS, setAttribute: (name, value) => { el.attrs[name] = value; },
        closest: (sel) => (sel === ".ui-menu" ? menu : sel === "[hidden]" && item && menu.list.hidden ? menu.list : null), focus: () => { doc.activeElement = el; doc.moved.push([hook, id]); } };
      els.push(el);
      return el;
    };
    for (const id of ids) {
      const menu = { list: { hidden: id !== open }, querySelector: (sel) => (sel === ".ui-menu-list" ? menu.list : null) };
      menu.toggle = put("engine-tile-menu", id, menu);
      menu.toggle.disabled = shut.includes(id);
      for (const hook of ["engine-menu-params", "engine-menu-block"]) put(hook, id, menu, true);
    }
    doc.querySelector = (sel) => (sel === LaunchKeys.MENU ? els.find((el) => el.dataset.tId === open && el.dataset.t === "engine-tile-menu") || null : null);
    doc.querySelectorAll = (sel) => (sel === LaunchKeys.PRESS ? els : []);
    doc.hold = (hook, id) => { doc.activeElement = els.find((el) => el.dataset.t === hook && el.dataset.tId === id) || null; return doc; };
    doc.opened = () => els.filter((el) => el.dataset.t === "engine-tile-menu" && !el.closest(".ui-menu").list.hidden).map((el) => [el.dataset.tId, el.attrs["aria-expanded"]]);
    return doc;
  };
  const carried = (before, after) => { LaunchKeys.resume(after, LaunchKeys.held(before)); const at = after.activeElement?.dataset; return [after.opened(), at ? [at.t, at.tId] : null]; };
  assert.deepEqual(carried(block("iota").hold("engine-menu-block", "iota"), block("")), [[["iota", "true"]], ["engine-menu-block", "iota"]],
    "a press of the open list has the keyboard: the list is open again first, then the same press takes it");
  assert.deepEqual(carried(block("zeta").hold("engine-tile-menu", "zeta"), block("")), [[["zeta", "true"]], ["engine-tile-menu", "zeta"]], "the keyboard on «⋯» itself: it stays there, with its list open");
  assert.deepEqual(carried(block("zeta"), block("")), [[["zeta", "true"]], null], "opened by the mouse, the keyboard nowhere: the list is open again, the keyboard is given to nobody");
  assert.deepEqual([carried(block("iota"), block("", { ids: ["zeta"] })), carried(block("iota"), block("", { shut: ["iota"] }))], [[[], null], [[], null]],
    "negative: a tile the drawing has no more, or whose «⋯» is shut, opens nothing, and nobody else's list");
  assert.deepEqual(carried(block("").hold("engine-tile-menu", "zeta"), block("")), [[], ["engine-tile-menu", "zeta"]], "negative: a list that was shut stays shut");
  // The press is in a list the drawing left shut: a hidden press is not one the keyboard can stand on.
  const shut = block("");
  assert.deepEqual([LaunchKeys.pressOf(shut, { hook: "engine-menu-block", id: "zeta" }), LaunchKeys.pressOf(shut, { hook: "engine-tile-menu", id: "zeta" })?.dataset.tId], [undefined, "zeta"],
    "negative: a press nobody sees is passed by, its neighbour in sight is found");
}

// ── what a hand holds anywhere on the page, across a drawing of it (issue #764): the press under the keyboard, the lists that stand open, the rows unfolded ──
{
  const { Page } = await import('./_js_dom.mjs'), { HeldPress } = await import('../static/js/held-control.js'), { Menu } = await import('../static/js/ui-parts.js'), { UI_MENUS } = await import('../static/js/ui-menus.js');
  const menu = (hook, id, more = {}) => new Menu({ label: "More", items: [{ text: "Stop", attrs: `data-t="${hook}-stop" data-t-id="${id}"` }], attrs: `data-t="${hook}" data-t-id="${id}"`, ...more }).html();
  const own = '<button data-cell-window-more="c1" data-t="cell-details-more" data-t-id="c1" aria-haspopup="menu" aria-expanded="false">⋯</button><div class="cwh-menu" role="menu" hidden><a>Note</a></div>';
  const drawn = (said, { groups = ["g1", "g2"], rows = ["r1", "r2"] } = {}) => `<header>${menu("machine-menu", "box")}<button data-machine-chart="node:box:gpu" data-t="machine-map-total" data-t-id="gpu">${said}</button><button class="bare">bare</button></header>`
    + `<section data-t="machine-build" data-t-id="c1"><nav>${own}</nav><div data-t="machine-build-stage" data-t-id="place"><button data-t="machine-build-cargo" data-t-id="c1">c1</button>${own}</div>`
    + `${rows.map((id) => `<details data-reasoning-request="${id}"><summary>${id}</summary></details>`).join("")}</section>${groups.map((id) => menu("group", id, { over: true })).join("")}`;
  const called = (el) => { const of = el.closest("[data-t-id]"); return el.id ? `#${el.id}` : `${el.dataset.t ?? of.dataset.t} ${of.dataset.tId}${el.closest('[data-t="machine-build-stage"]') ? " on the stage" : ""}`; };
  const MACHINE = '[data-t="machine-menu"]', G1 = '[data-t="group"][data-t-id="g1"]', open = (page, where) => { const more = page.hit(`${where} [aria-haspopup="menu"]`); UI_MENUS.show(more.nextElementSibling, more); return more; };
  /** The page as `hand` leaves it, drawn anew: what has the keyboard, which lists stand open and which presses say so, which rows are unfolded. `meanwhile`: what else the drawing does. */
  const over = (hand, { meanwhile = () => {}, ...next } = {}) => {
    const page = new Page(`<main>${drawn("one")}</main><button id="aside"></button>`), root = page.hit("main");
    hand(page);
    const held = new HeldPress(root);
    root.innerHTML = drawn("two", next);
    meanwhile(page);
    held.back(root);
    const at = page.activeElement;
    return { at: at === page.body ? null : called(at), lists: page.querySelectorAll('[role="menu"]').filter((list) => !list.hidden).map(called), said: page.querySelectorAll('[aria-expanded="true"]').map(called),
      rows: page.querySelectorAll("details[open]").map((row) => row.dataset.reasoningRequest) };
  };
  const at = (where, more) => over((page) => page.hit(where).focus(), more).at;
  const presses = { '[data-t="machine-map-total"]': "machine-map-total gpu", [`${MACHINE} button`]: "machine-menu box", '[data-t="machine-build-cargo"]': "machine-build-cargo c1 on the stage", "nav button": "cell-details-more c1",
    '[data-t="machine-build-stage"] [data-cell-window-more]': "cell-details-more c1 on the stage", [`${G1} button`]: "group g1" };
  assert.deepEqual(Object.keys(presses).map((where) => at(where)), Object.values(presses), "the press the keyboard is on is found by its name; of two by one name, the one that stands where that one stood");
  assert.deepEqual([at(".bare"), at(`${G1} button`, { groups: ["g2"] }), at("#aside")], [null, null, "#aside"],
    "negative: a press that says no name, or that the drawing has no more, is not guessed at; the keyboard outside of the drawing stays there");
  assert.equal(at(`${MACHINE} button`, { meanwhile: (page) => page.hit('[data-t="machine-build-cargo"]').focus() }), "machine-build-cargo c1 on the stage", "negative: whom the drawing itself gave the keyboard keeps it");
  const shown = (...lists) => ({ lists, said: lists });
  const lists = (hand, more) => { const { lists, said } = over(hand, more); return { lists, said }; };
  assert.deepEqual([MACHINE, "nav", G1].map((where) => lists((page) => open(page, where))), [shown("machine-menu box"), shown("machine-build c1"), shown("group g1")].map((want, n) => (n === 1 ? { lists: ["machine-build c1"], said: ["cell-details-more c1"] } : want)),
    "a list that stood open stands open again, and its press says so");
  assert.deepEqual(over((page) => { open(page, MACHINE); open(page, "nav"); page.hit('[data-t="machine-menu-stop"]').focus(); }), { at: "machine-menu-stop box", lists: ["machine-menu box", "machine-build c1"], said: ["machine-menu box", "cell-details-more c1"], rows: [] },
    "the keyboard in an open list: the list is open first, then the same press of it has the keyboard");
  assert.deepEqual([lists(() => {}), lists((page) => open(page, G1), { groups: ["g2"] })], [shown(), shown()], "negative: a list that was shut stays shut, and one that is gone opens nobody else's");
  let times = 0;
  over((page) => open(page, G1), { meanwhile: (page) => { const list = open(page, G1).nextElementSibling; list.showPopover = () => { times += 1; }; } });
  assert.equal(times, 0, "negative: a list the drawing has open already is not shown twice");
  const unfolded = (more) => over((page) => page.hit('[data-reasoning-request="r2"]').setAttribute("open", ""), more).rows;
  assert.deepEqual([unfolded(), unfolded({ rows: ["r1"] })], [["r2"], []], "a row a person unfolded is unfolded again, and no other; negative: one that is gone unfolds nothing");
}

// ── the stage ──
{
  const drawn = [];
  const fake = (name) => (view) => { drawn.push([name, view.shown]); return `<${name}>`; };
  const real = { ...LaunchStage.DRAW };
  for (const [node, method] of Object.entries(LaunchStage.DRAW)) LaunchStage[`test_${method}`] = fake(node);
  for (const node of Object.keys(real)) LaunchStage.DRAW[node] = `test_${real[node]}`;
  assert.deepEqual(["howto", "model", "engine", "quant", "params", "place", "power", "talk", "nope", ""].map((shown) => LaunchStage.html({ shown })),
    ["<howto>", "<model>", "<engine>", "<quant>", "<params>", "<place>", "<power>", "<howto>", "<howto>", "<howto>"],
    "a node a drawing; a node nobody named draws the how-to, never another node's content");
  Object.assign(LaunchStage.DRAW, real);
  const how = LaunchStage.html({ shown: "howto" });
  assert.ok(how.includes('data-t="machine-build-how"') && how.includes("Open Assemblies and select a saved assembly"), "the how-to, and where a saved assembly is found");
  const checks = PowerChecks.ofDraft({ whole: true, fixed: true, planned: false, admin: true });
  const powerHtml = LaunchStage.html({ shown: "power", checks });
  assert.deepEqual([...powerHtml.matchAll(/data-t="machine-build-check" data-t-id="([a-z]+)" data-t-state="([a-z]+)">[\s\S]*?class="launch-check-mark" aria-hidden="true">([^<]*)</g)].map((m) => [m[1], m[2], m[3]]),
    [["parts", "ok", "⟦done⟧"], ["locked", "ok", "⟦done⟧"], ["place", "missing", "⟦missing⟧"], ["fits", "missing", "⟦missing⟧"], ["admin", "ok", "⟦done⟧"]]);
  assert.ok(powerHtml.includes('data-t="machine-build-checks" data-t-state="waiting"') && powerHtml.includes("— drag the assembly onto a lane"));
  assert.ok(!powerHtml.includes("— choose them in steps 1 and 2"), "negative: a row met says no reason");
  assert.ok(!/role="tab|machine-build-talk|machine-build-fact|stage-card/.test(powerHtml) && ![en.cwTabTalk, en.pathTalkLater].some((words) => powerHtml.includes(words)),
    "issue #676: an assembly not saved yet has the checks before its start and no more; negative: no tabs, no facts, no word of a talk");
}
// ── the stage of a saved assembly ──
{
  const real = { ...CellStage.DRAW };
  for (const [node, method] of Object.entries(real)) CellStage[`test_${method}`] = (view) => `<${node}>`;
  for (const node of Object.keys(real)) CellStage.DRAW[node] = `test_${real[node]}`;
  assert.deepEqual(["model", "engine", "quant", "params", "place", "power", "talk", "howto", "nope", ""].map((shown) => CellStage.html({ shown })),
    ["<model>", "<engine>", "<quant>", "<params>", "<place>", "<power>", "<power>", "<power>", "<power>", "<power>"],
    "a node a drawing; a node nobody named draws the Power node, where a saved assembly opens (issue #676)");
  Object.assign(CellStage.DRAW, real);
  assert.deepEqual(Object.keys(CellStage.DRAW), LaunchPath.STEPS, "every node of the path has its drawing for a saved assembly");
}
// ── the engine step of a saved assembly started by its engine ID's own line ──
{
  const { MachineBuild } = await import('../static/js/machine-build.js');
  const engine = new MachineBuild().engineStep({}, {engineId:"E34", ownLine:{modelField:"SOURCE"}});
  assert.ok(/E34/.test(engine.words), `an assembly started by its engine ID's own line is named by that ID on its step: ${engine.words}`);
}
console.log("launch path OK: the state line of every draft state and of every state of a saved assembly's power, the list of what a start waits for told against the power switch in every case, the estimate with the RAM, the switch in the path, the path's nodes and marks, the stage's nodes");
'''


MEASURE_PROBE = r'''
// How many lines each word of the path takes in the real path column, in the six languages: a switch's line (its state) and a
// node's value. Paste into the machine page's console with a saved assembly shown (the path drawn); it reads every language's table.
(async () => {
  const STATE_KEYS = ["launchSafetyMissing", "launchLockReady", "launchSafetyFixed", "launchSafetyFrozenFirst", "launchSafetyPickPlace", "launchSafetyReadOnly",
    "launchSafetyNoRoom", "launchPowerReady", "launchPowerFailed", "launchPowerStarting", "launchPowerRunning", "launchPowerBroken", "launchPowerStopping",
    "launchPowerCannot", "launchPowerUnknown", "launchPowerRetry", "launchRetryTry", "launchTrustFirst"];
  const NODE_KEYS = ["pathModelNone", "pathPlaceAfterLock", "placeStepChoose", "pathPlaceTooSmall", "machineBuildNoParams",
    "pathCellUnsaid", "machineBuildCacheCopyShort"];
  const fill = (text) => text.replace("{where}", "GPU 0 · GPU 1").replace("{n}", "2");
  // Asked for anew for each language: the board's reading writes the path again while a table is on its way, and a line that left the page measures nothing.
  const stateOf = () => document.querySelector(".launch-path-switch.is-power .launch-safety-state");
  // The quant's value or the place's: the names of the model and of the engine keep to one line whatever they say (issues #747, #748).
  const strongOf = () => document.querySelector(".launch-path-node strong:not(.launch-path-line)");
  const lines = (el, text) => {
    const probe = el.cloneNode(false);
    probe.textContent = text;
    probe.style.webkitLineClamp = "unset"; probe.style.display = "block"; probe.style.overflow = "visible";
    el.parentElement.appendChild(probe);
    const lh = parseFloat(getComputedStyle(probe).lineHeight);
    const n = Math.round(probe.getBoundingClientRect().height / lh);
    probe.remove();
    return n;
  };
  const out = { stateWidth: Math.round(stateOf().getBoundingClientRect().width), nodeWidth: Math.round(strongOf().getBoundingClientRect().width) };
  for (const lang of ["en", "ru", "de", "es", "zh", "ar"]) {
    const table = (await import(`/js/i18n/${lang}.js`)).default;
    const states = STATE_KEYS.map((k) => [k, fill(table[k] || "")]);
    // the line of a start on its way and of a place ready, with their figures as the switch says them
    states.push(["launchPowerStarting+load", `${table.launchPowerStarting} 44% · ~20 s`], ["launchPowerReady+where", `${table.launchPowerReady} · GPU 0 · GPU 1`],
    // issue #162: the line of a cell the scout's watchdog brings back says which start it owes the cell
    ["launchPowerRetry+try", `${table.launchPowerRetry} · ${fill(table.launchRetryTry)}`]);
    const nodes = NODE_KEYS.map((k) => [k, fill(table[k] || "")]);
    // issue #170: the copy a machine holds is said beside the quant, after the quant itself
    nodes.push(["quant+cache", `Q8_0 · ${fill(table.machineBuildCacheCopyShort)}`]);
    const worst = (list, el) => list.map(([k, text]) => [k, lines(el, text), text]).sort((a, b) => b[1] - a[1]);
    const ws = worst(states, stateOf()), wn = worst(nodes, strongOf());
    out[lang] = { stateMax: ws[0][1], stateWorst: ws[0][0], nodeMax: wn[0][1], nodeWorst: wn[0][0], words: [...ws.map(([k, , text]) => [k, text]), ...wn.map(([k, , text]) => [k, text])] };
  }
  return out;
})()
'''


class PathWords:
    """The words of the path read whole (the live page, 2026-11-15: «put the assembly on a…», cut by an ellipsis): a switch's line and a node's
    value — a name apart (`ONE_LINE`) — wrap to two lines, never cut on one (launch-path.css), and two lines hold every one of them in the six languages — measured on the
    stand (Chrome at 1389 × 868, the owner's window) in the narrowest place each has: the power switch's line, 136 px beside its ⟦right⟧, and a node's
    value, 184 px — with a start's figures («starting… 44% · ~20 s»), a place's («ready to start · GPU 0 · GPU 1») and a watchdog's restart
    («restarting… · try 2», issue #162) and the copy a machine holds («Q8_0 · copy on the machine», issue #170). MEASURED holds, a language, the most lines a switch's line and a node's value took and a digest of the
    words measured: a word changed since asks to be measured again (MEASURE_PROBE, pasted into the console of the machine page with a saved
    assembly shown), and the table written anew with what it says. The numbers below are the owner's window's, 1389 × 868; a word measured
    since — «restarting… · try 2» (issue #162) and «Q8_0 · copy on the machine» (issue #170, two lines in German, one elsewhere) — was measured in a stand
    of the same CSS holding those two widths (132 px and 184 px) on the same fonts, which repeats the recorded maxima of every word above; such a stand says
    nothing about a font it does not carry, so it is not the place to measure a word that sits close to a line. «choose engine ID and quant» (issue #724,
    the switch's line naming the engine ID in the six languages) was measured so too, by MEASURE_PROBE as it is over the CSS of index.html in its
    order in headless Chrome: the words before it repeated every maximum below, and the words after it left them as they were. «trust the model's
    code first» (issue #703) was measured by MEASURE_PROBE on the stand's own page in headless Chrome at 1389 × 868: the two widths were 132 px and
    184 px, every maximum below came out again, and the new word takes two lines at most (one in Chinese and in Arabic). «Kopie auf der Maschine»
    (issue #772: German calls a machine by one word) was measured the same way: two lines, as the word before it took, and every maximum of the
    tables before it came out again. The probe takes a value that wraps: the names of the model and of the engine keep to one line since #747 and #748.
    Until 2026-12-27 a switch's line was 400 wide in weight and had 132 px, which is what the notes above name; with the tile of issue #753 it is 500 and has
    136 px. Every word was measured again then, on the stand's own page: each language took the lines it took before. «try 2» holds together since: its number
    stood alone on the second line.
    «choose a place» (issue #753, before it «drag onto a lane») was measured by MEASURE_PROBE in headless Chrome over the CSS of index.html, the two widths
    held at 132 px and 184 px: one line of a node's value, and every maximum below came out again. «press “Put it here” or drag it» (issue #753, before it «put the assembly
    on a lane») was measured by the same probe in the block the step's Chrome test draws, at 136 px and 184 px: two lines at most, one in Chinese, and no maximum moved."""
    KEYS = ["launchSafetyMissing", "launchLockReady", "launchSafetyFixed", "launchSafetyFrozenFirst", "launchSafetyPickPlace", "launchSafetyReadOnly",
            "launchSafetyNoRoom", "launchPowerReady", "launchPowerFailed", "launchPowerStarting", "launchPowerRunning", "launchPowerBroken",
            "launchPowerStopping", "launchPowerCannot", "launchPowerUnknown", "launchPowerRetry", "launchRetryTry", "launchTrustFirst",
            "pathModelNone", "pathPlaceAfterLock", "placeStepChoose", "pathPlaceTooSmall",
            "machineBuildNoParams", "pathCellUnsaid", "machineBuildCacheCopyShort"]
    MEASURED = {"en": (2, 1, "67b1967136771b95"), "ru": (2, 1, "4154cde6fa3d01d0"), "de": (2, 2, "ba4bce92cbac8c18"),
                "es": (2, 1, "bf3053af6bfd6c86"), "zh": (1, 1, "e0c252f48f88a673"), "ar": (2, 1, "5224c14925059cc8")}

    @classmethod
    def digest(cls, lang):
        text = (ROOT / "static" / "js" / "i18n" / f"{lang}.js").read_text(encoding="utf-8")
        table = {k: json.loads(v) for k, v in re.findall(r'^\s*([A-Za-z0-9_]+):\s*("(?:[^"\\]|\\.)*")', text, re.M)}
        return hashlib.sha256("\n".join(table.get(k, "") for k in cls.KEYS).encode("utf-8")).hexdigest()[:16]

    #: The model's name, and the engine ID with its engine and version (issue #748), is no reason to read but a name (issue #747; the owner, 2026-12-22: «еще не нравится что если название модели длинное - то
    #: оно в несколько строк», and the choice of «Многоточие»): one line, cut by «…», the place of a mark given to it while no mark stands there. The
    #: rules by their selectors, each with what it must say; test_js_model_card_chrome.py measures the same in Chrome.
    ONE_LINE = ((".launch-path-words .launch-path-line", ("display: block", "white-space: nowrap")),
                (".launch-path-line", ("overflow: hidden",)),   # what leaves the line on the way covers nothing beside it (Routing's rows, issue #754)
                (".launch-path-line > span", ("overflow: hidden", "text-overflow: ellipsis")),
                (".launch-path-words:has(> .launch-path-line) + .launch-path-mark:empty", ("display: none",)))

    @classmethod
    def one_line(cls, flat):
        said = {sel: (re.search(r"(?:^|\})\s*" + re.escape(sel) + r"\s*\{([^}]*)\}", flat) or [None, ""])[1] for sel, _ in cls.ONE_LINE}
        return [f"a name of the path does not keep to one line: {sel} needs {one}" for sel, all_of in cls.ONE_LINE for one in all_of if one not in said[sel]]

    @classmethod
    def problems(cls, css):
        bad = []
        flat = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
        for sel in (".launch-path-words strong", ".launch-safety-state"):
            body = (re.search(r"(?:^|\})\s*" + re.escape(sel) + r"\s*\{([^}]*)\}", flat) or [None, ""])[1]
            if "-webkit-line-clamp: 2" not in body or "line-clamp: 2" not in body or "nowrap" in body or "ellipsis" in body:
                bad.append(f"{sel} is cut on one line: it needs a clamp of two lines and no nowrap or ellipsis")
        bad += cls.one_line(flat)
        for lang, (state, node, digest) in cls.MEASURED.items():
            if state > 2 or node > 2:
                bad.append(f"{lang}: a word took more than two lines on the stand — {state}, {node}")
            if cls.digest(lang) != digest:
                bad.append(f"{lang}: a word of the path changed since it was measured ({cls.digest(lang)} ≠ {digest}): measure it again on the stand")
        return bad


class LaunchPathTest:
    def run(self):
        node = find_node()
        if not node:
            print("launch path: SKIPPED - node not found")
            return 0
        probe = ROOT / "scripts" / ".probe_launch_path.tmp.mjs"
        probe.write_text(PROBE, encoding="utf-8")
        try:
            result = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe),
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n"},
                                    capture_output=True, text=True, timeout=60)
        finally:
            probe.unlink(missing_ok=True)
        print((result.stdout + result.stderr).strip())
        # The path's own sheet, the line of a name that Routing shows too (path-line.css), and the switch's, whose line is the switch's own (launch-safety.css).
        css = "\n".join((ROOT / "static" / "css" / name).read_text(encoding="utf-8") for name in ("path-line.css", "launch-path.css", "launch-safety.css"))
        bad = PathWords.problems(css)
        cut = PathWords.problems(css.replace("-webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; overflow-wrap: anywhere;\n  font: 600",
                                             "white-space: nowrap; overflow: hidden; text-overflow: ellipsis;\n  font: 600", 1))
        line = PathWords.problems(css.replace("-webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; text-align: start; white-space: normal;",
                                              "overflow: hidden; text-align: start; white-space: nowrap; text-overflow: ellipsis;", 1))
        # Each rule of the one-line name taken away must be seen (issue #747).
        for sel, _ in PathWords.ONE_LINE:
            if not PathWords.problems(css.replace(sel + " {", sel + "-gone {", 1)):
                print(f"launch path words FAILED: the model's name without {sel} is not seen")
                return 1
        # The saved Engine node keeps its own room, for what it holds since issue #748: 225 px — the row of facts and the card's three parts in the
        # language that takes the most (test_js_engine_step_chrome.py measures it). Two negatives: taking the rule away — the node then takes the
        # Model node's 274 px — must be seen, and so must the 202 px of what stood there before, under which the last part is scrolled out of sight.
        def room_ok(sheet, node, px):
            room = f'.machine-build.is-path{".is-cell" if node == "engine" else ""}:has(.launch-stage[data-t-id="{node}"])'
            flat = re.sub(r"/\*.*?\*/", "", sheet, flags=re.S)
            m = re.search(re.escape(room) + r"\s*\{([^}]*)\}", flat)
            return bool(m) and f"--stage-height: {px}px" in m.group(1)
        if (not room_ok(css, "engine", 225) or room_ok(css.replace("--stage-height: 225px", "--stage-height: 274px", 1), "engine", 225)
                or room_ok(css.replace("--stage-height: 225px", "--stage-height: 202px", 1), "engine", 225)):
            print("launch path words FAILED: the saved Engine node's own 225 px room is missing, or its removal is not seen")
            return 1
        # The Place node keeps its own room too, an assembly's and a draft's: 440 px, what the owner gave it on 2026-12-06 for the table of the
        # assembly's parts (issue #504, «Поднять ради таблицы»), and its rows of two cards and the RAM stand in it whole (issue #753). Two
        # negatives: taking the rule away must be seen, and so must the 189 px of the card that stood there first.
        if (not room_ok(css, "place", 440) or room_ok(css.replace("--stage-height: 440px", "--stage-height: 274px", 1), "place", 440)
                or room_ok(css.replace("--stage-height: 440px", "--stage-height: 189px", 1), "place", 440)):
            print("launch path words FAILED: the Place node's own 440 px room is missing, or its removal is not seen")
            return 1
        # The Power node stands beside the whole path (issue #676, requirement 2: «Путь целиком виден в окне 1120 × 713 px»), an assembly's and a
        # draft's: 436 px, a little over what the path takes where it takes the most. Negative: the block's common 274 px, under which the last step went
        # out of sight.
        if not room_ok(css, "power", 436) or room_ok(css.replace("--stage-height: 436px", "--stage-height: 274px", 1), "power", 436):
            print("launch path words FAILED: the Power node's own 436 px room, the whole path's, is missing, or its removal is not seen")
            return 1
        if bad or not cut or not line:
            print("launch path words FAILED:", bad or ("a path value cut on one line is not seen" if not cut else "a switch's line cut on one line is not seen"))
            return 1
        print(f"launch path words OK: a switch's line and a node's value wrap to two lines and two lines hold them in the six languages "
              f"(measured on the stand), the model's name alone keeps to one (#747); negative: a value or a switch's line cut on one line is seen, and so is "
              f"a name let onto two")
        return result.returncode


if __name__ == "__main__":
    sys.exit(LaunchPathTest().run())
