#!/usr/bin/env python3
"""Carrying a pool's step (static/js/step-carry.js), by values, on a small model of the page.

The operator, 2026-10-11: steps are carried the way the home start page carries its cards — the card
follows the pointer, its seat stays as an empty place, the others slide aside, letting go lands it,
Esc gives it back, Alt+arrows move it. The model lays the rungs out by their order (40 px each), so
where the empty place goes, what is saved and what is not can be checked as values.
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import assert from "node:assert/strict";
const { StepCarry, Slide } = await import("../static/js/step-carry.js");

// ── a small page: an <ol> of rungs laid out by their order, each 40 px tall, the list at y = 100 ──
const key = (attr) => attr.slice(6, -1).replace(/-([a-z])/g, (_, c) => c.toUpperCase());
class El {
  constructor(cls = "", data = {}) {
    this.classes = new Set(cls.split(" ").filter(Boolean)); this.dataset = data; this.children = []; this.parentElement = null;
    this.h = 40; this.anims = []; this.listeners = {}; this.focused = 0;
    const props = {}; this.style = { props, transform: "", setProperty(k, v) { props[k] = v; }, removeProperty(k) { delete props[k]; } };
  }
  get classList() { const c = this.classes; return { add: (x) => c.add(x), remove: (x) => c.delete(x), contains: (x) => c.has(x) }; }
  matches(sel) { return sel.startsWith("[data-") ? key(sel) in this.dataset : sel.split(".").filter(Boolean).every((c) => this.classes.has(c)); }
  closest(sel) { for (let n = this; n; n = n.parentElement) if (n.matches(sel)) return n; return null; }
  querySelector(sel) {
    if (sel === ":scope > .pool-step") return this.children.find((c) => c.classes.has("pool-step")) || null;
    const walk = (n) => { for (const c of n.children) { if (c.matches(sel)) return c; const d = walk(c); if (d) return d; } return null; };
    return walk(this);
  }
  detach() { if (this.parentElement) this.parentElement.children.splice(this.parentElement.children.indexOf(this), 1); this.parentElement = null; }
  appendChild(el) { el.detach(); this.children.push(el); el.parentElement = this; return el; }
  insertBefore(el, ref) { el.detach(); const at = ref ? this.children.indexOf(ref) : -1; this.children.splice(at < 0 ? this.children.length : at, 0, el); el.parentElement = this; return el; }
  get nextSibling() { const s = this.parentElement?.children; return s ? s[s.indexOf(this) + 1] || null : null; }
  get isConnected() { let n = this; while (n.parentElement) n = n.parentElement; return n === page.root; }
  get offsetTop() { if (this === page.list) return 100; const s = this.parentElement.children; return 100 + s.slice(0, s.indexOf(this)).reduce((a, c) => a + c.h, 0); }
  get offsetHeight() { return this.h; }
  getBoundingClientRect() { return { top: this.parentElement === page.list ? this.offsetTop : this === page.list ? 100 : 0 }; }
  getAnimations() { return this.anims.filter((a) => a.running); }
  animate(frames, opts) { const a = { frames, opts, id: "", running: true, cancel() { a.running = false; a.oncancel?.(); }, onfinish: null, oncancel: null }; this.anims.push(a); return a; }
  addEventListener(type, fn) { (this.listeners[type] ||= []).push(fn); }
  focus() { this.focused += 1; }
}
const page = {};
function build(ids) {
  page.root = new El("lane");
  const section = page.root.appendChild(new El("subscription-pool", { poolId: "work" }));
  page.list = section.appendChild(new El("pool-ladder"));
  page.grips = {};
  for (const id of ids) {
    const rung = page.list.appendChild(new El("pool-rung"));
    const card = rung.appendChild(new El("pool-step", { poolStep: id }));
    card.h = 34;
    page.grips[id] = card.appendChild(new El("pool-grip", { poolGrip: "" }));
  }
  return page;
}
const win = {
  listeners: {}, frames: [], timers: [], innerHeight: 800, scrolled: 0,
  addEventListener(type, fn) { (this.listeners[type] ||= []).push(fn); },
  removeEventListener(type, fn) { this.listeners[type] = (this.listeners[type] || []).filter((f) => f !== fn); },
  requestAnimationFrame(fn) { this.frames.push(fn); return this.frames.length; },
  cancelAnimationFrame() {},
  setTimeout(fn, ms) { this.timers.push({ fn, ms }); return this.timers.length; },
  clearTimeout() {},
  scrollBy(_x, y) { this.scrolled += y; },
  getSelection: () => ({ removeAllRanges() {} }),
};
const run = () => { while (win.frames.length) win.frames.shift()(); };
const tick = () => { const due = win.timers.splice(0); for (const t of due) t.fn(); };
const fire = (type, fields) => { for (const fn of [...(win.listeners[type] || [])]) fn({ pointerId: 1, preventDefault() {}, stopPropagation() {}, ...fields }); };
const doc = { body: new El("body") };
const saved = [];
let answer = () => Promise.resolve();
const order = () => StepCarry.order(page.list);

build(["a", "b", "c"]);
const carry = new StepCarry(page.root, { onSort: (poolId, ids) => { saved.push([poolId, ids]); return answer(); }, win, doc });
const press = (target, y, extra = {}) => page.root.listeners.pointerdown[0]({ target, button: 0, isPrimary: true, pointerId: 1, clientX: 50, clientY: y, preventDefault() {}, ...extra });

// a press anywhere but on a grip carries nothing
press(page.list.children[0].children[0], 120);
assert.equal(carry.phase, "idle", "negative: only the grip carries a step");

// a press on a's grip that stays within a few pixels is a press, not a carry
press(page.grips.a, 120);
assert.equal(carry.phase, "pending");
fire("pointermove", { clientX: 52, clientY: 123 });
assert.equal(carry.phase, "pending", "within 5 px it is still a press");
fire("pointerup", { clientX: 52, clientY: 123 });
assert.deepEqual([carry.phase, saved.length, order()], ["idle", 0, ["a", "b", "c"]], "negative: a plain press moves and saves nothing");

// carried down past b's middle: the empty place moves, b slides up, the card stays under the pointer
press(page.grips.a, 120);
fire("pointermove", { clientX: 50, clientY: 130 });
assert.equal(carry.phase, "carrying");
run();
const rungA = page.list.children[0];
assert.ok(rungA.classes.has("carried") && page.list.classes.has("sorting") && doc.body.classes.has("step-carrying"),
  "the card rises: the seat is marked, the list sorts, the page shows it");
assert.equal(rungA.style.props["--hole-h"], "34px", "the empty place is the size of what was lifted");
assert.equal(carry.busy, true, "a carried step holds the lane");
fire("pointermove", { clientX: 50, clientY: 170 });
run();
assert.deepEqual(order(), ["b", "a", "c"], "past b's middle the place goes after b");
assert.equal(page.list.children[0].anims.length, 1, "b slides into a's old place");
assert.equal(rungA.children[0].style.transform, "translate(0px, 10px)", "the card stays under the pointer though its seat moved 40 px");
fire("pointermove", { clientX: 50, clientY: 175 });
run();
assert.deepEqual(order(), ["b", "a", "c"], "negative: short of c's middle nothing moves again");
fire("pointermove", { clientX: 250, clientY: 175 });
run();
assert.equal(rungA.children[0].style.transform, "translate(200px, 15px)", "a carrier told no sway follows the pointer sideways as far as it goes (the default, as before 1.3.548)");
fire("pointermove", { clientX: 50, clientY: 175 });
run();

// letting go: the card glides home, then the order is saved — and the lane waits for the answer
let settle;
answer = () => new Promise((resolve) => { settle = resolve; });
fire("pointerup", { clientX: 50, clientY: 175 });
assert.equal(carry.phase, "landing");
assert.equal(rungA.children[0].anims.at(-1).opts.duration, StepCarry.GLIDE, "it glides into its place");
tick();
assert.deepEqual(saved, [["work", ["b", "a", "c"]]], "the order it left behind is saved, once, for its pool");
assert.ok(!rungA.classes.has("carried") && !page.list.classes.has("sorting") && !doc.body.classes.has("step-carrying"),
  "landed: the marks come off");
assert.equal(rungA.style.props["--hole-h"], undefined);
assert.deepEqual([carry.phase, carry.busy], ["idle", true], "while the save is out the hand is free, and the lane is not drawn over the new order");
settle(); await Promise.resolve(); await Promise.resolve();
assert.deepEqual([carry.phase, carry.busy], ["idle", false], "the save answered: the lane may draw again");
rungA.children[0].anims.at(-1).onfinish?.();
assert.equal(saved.length, 1, "negative: the glide's own end lands nothing a second time");

// a refused save frees the lane too, and is named in the console
const errors = [];
const keepError = console.error;
console.error = (...args) => errors.push(args.map(String).join(" "));
answer = () => Promise.reject(new Error("refused"));
press(page.grips.c, 200);
fire("pointermove", { clientX: 50, clientY: 110 });
run();
assert.deepEqual(order(), ["c", "b", "a"], "carried to the top");
fire("pointerup", { clientX: 50, clientY: 110 });
tick();
await Promise.resolve().catch(() => {}); await new Promise((r) => setImmediate(r));
assert.deepEqual([saved.at(-1)[1], carry.phase], [["c", "b", "a"], "idle"], "negative: a refusal does not hold the lane forever");
console.error = keepError;
const mine = errors.filter((e) => e.startsWith("step-carry:"));
assert.ok(mine.length === 1 && mine[0].includes("not saved") && mine[0].includes("refused"), `the refusal is named, not swallowed (got ${JSON.stringify(mine)})`);
assert.deepEqual(order(), ["b", "a", "c"], "and the step goes back to where it stood");
answer = () => Promise.resolve();

// Esc gives the step back: the order it had when it was lifted, nothing saved
const n = saved.length;
press(page.grips.c, 200);
fire("pointermove", { clientX: 50, clientY: 105 });
run();
assert.deepEqual(order(), ["c", "b", "a"]);
for (const fn of [...win.listeners.keydown]) fn({ key: "Escape", pointerId: undefined, preventDefault() {}, stopPropagation() {} });
assert.deepEqual(order(), ["b", "a", "c"], "Esc: the steps go back to where they were");
tick();
assert.deepEqual([saved.length, carry.phase], [n, "idle"], "negative: a carry given up saves nothing");

// given up, and the steps could not even be put back (a home that failed): still nothing is saved
const keepHome = carry.home;
carry.home = () => {};
press(page.grips.c, 200);
fire("pointermove", { clientX: 50, clientY: 105 });
run();
for (const fn of [...win.listeners.keydown]) fn({ key: "Escape", pointerId: undefined, preventDefault() {}, stopPropagation() {} });
tick();
carry.home = keepHome;
assert.deepEqual([saved.length, carry.phase], [n, "idle"], "negative: a cancelled carry never saves, whatever order it left");

// the lane drawn over a carried step (an answer that came in the middle): nothing lands, nothing is saved
press(page.grips.b, 160);
fire("pointermove", { clientX: 50, clientY: 110 });
run();
page.list.parentElement.detach();
fire("pointerup", { clientX: 50, clientY: 110 });
assert.deepEqual([carry.phase, saved.length], ["idle", n], "negative: a carry whose list is gone lands nothing");
assert.equal(doc.body.classes.has("step-carrying"), false, "and leaves the page without the closed hand it was carried with");

// a second finger takes no step: not the one the first finger carries, and none while the first rests elsewhere on the page
{
  build(["a", "b", "c"]);
  const before = saved.length, touch = new StepCarry(page.root, { onSort: (poolId, ids) => { saved.push([poolId, ids]); return Promise.resolve(); }, win, doc });
  const down = (id, y, more) => page.root.listeners.pointerdown[0]({ target: page.grips[id], button: 0, isPrimary: true, pointerId: 1, clientX: 50, clientY: y, preventDefault() {}, ...more });
  const second = { isPrimary: false, pointerId: 2 };
  down("c", 200, second);
  assert.equal(touch.phase, "idle", "negative: the second finger alone on a grip, the first one elsewhere, carries nothing");
  down("a", 120);
  fire("pointermove", { clientX: 50, clientY: 130 });
  down("a", 130, second);
  fire("pointermove", { clientX: 50, clientY: 300, pointerId: 2 });
  fire("pointerup", { clientX: 50, clientY: 300, pointerId: 2 });
  run();
  assert.deepEqual([touch.phase, order()], ["carrying", ["a", "b", "c"]], "the second finger on the carried step, moved and lifted: the first one carries it still, where it was");
  fire("pointermove", { clientX: 50, clientY: 170 });
  run();
  fire("pointerup", { clientX: 50, clientY: 170 });
  tick();
  await Promise.resolve(); await Promise.resolve();
  assert.deepEqual([saved.slice(before), touch.busy], [[["work", ["b", "a", "c"]]], false], "one order goes, by where the first finger let go");
}

// the keyboard: Alt+↑/↓ on a grip moves the step; one save a moment after the last press
build(["a", "b", "c"]);
const keys = new StepCarry(page.root, { onSort: (poolId, ids) => { saved.push([poolId, ids]); return Promise.resolve(); }, win, doc });
const altKey = (target, k) => page.root.listeners.keydown[0]({ target, key: k, altKey: true, preventDefault() {} });
altKey(page.grips.c, "ArrowUp");
altKey(page.grips.c, "ArrowUp");
assert.deepEqual(order(), ["c", "a", "b"], "two presses, two places up");
assert.equal(keys.busy, true, "the keyboard's moves hold the lane until they are saved");
altKey(page.grips.c, "ArrowUp");
assert.deepEqual(order(), ["c", "a", "b"], "negative: the first step has no place above it");
const m = saved.length;
tick();
assert.deepEqual(saved.slice(m), [["work", ["c", "a", "b"]]], "saved once, after the last press");
await Promise.resolve(); await Promise.resolve();
assert.equal(keys.busy, false);
page.root.listeners.keydown[0]({ target: page.grips.a, key: "ArrowUp", altKey: false, preventDefault() {} });
tick();
assert.equal(saved.length, m + 1, "negative: an arrow without Alt moves nothing");

// one step: nothing to carry it among
build(["solo"]);
const lone = new StepCarry(page.root, { onSort: () => saved.push("lone"), win, doc });
page.root.listeners.pointerdown[0]({ target: page.grips.solo, button: 0, isPrimary: true, pointerId: 1, clientX: 0, clientY: 120, preventDefault() {} });
assert.equal(lone.phase, "idle", "negative: a pool of one step has no order to change");

// ── a quick hand (#764): where the button is let go decides, and a carry begun while the last one lands or is being saved is not lost ──
const settled = () => new Promise((r) => setImmediate(r));
function hand(ids = ["a", "b", "c"]) {
  build(ids);
  Object.assign(win, { timers: [], frames: [], listeners: {} });
  const h = { sent: [], from: [], answers: [], rests: 0 };
  h.carry = new StepCarry(page.root, { win, doc, onRest: () => { h.rests += 1; },
    onSort: (_owner, order, from) => { h.sent.push(order.join("")); h.from.push(from?.join("")); return new Promise((resolve, reject) => h.answers.push({ resolve, reject })); } });
  h.down = (id, y, more = {}) => page.root.listeners.pointerdown[0]({ target: page.grips[id], button: 0, isPrimary: true, pointerId: 1, clientX: 50, clientY: y, preventDefault() {}, ...more });
  h.to = (y, more = {}) => { fire("pointermove", { clientX: 50, clientY: y, ...more }); run(); };
  h.up = (y) => fire("pointerup", { clientX: 50, clientY: y });
  h.esc = () => { for (const fn of [...win.listeners.keydown]) fn({ key: "Escape", pointerId: undefined, preventDefault() {}, stopPropagation() {} }); };
  h.key = (id, k) => page.root.listeners.keydown[0]({ target: page.grips[id], key: k, altKey: true, preventDefault() {} });
  h.kept = async () => { h.answers.shift().resolve({ ok: true }); await settled(); };
  h.refused = async () => { h.answers.shift().resolve(null); await settled(); };
  h.now = () => order().join("");
  return h;
}

// no move of the pointer between the press and the release: the place it was let go at decides
let h = hand();
h.down("a", 120); h.up(170);
assert.equal(h.now(), "bac", "a press let go past b's middle carries a there, though no move was heard");
tick();
assert.deepEqual(h.sent, ["bac"], "and the order is saved");
await h.kept(); tick();
assert.deepEqual([h.carry.busy, h.rests], [false, 1], "answered: the lane is told once that it may draw");
h = hand();
h.down("a", 120); h.up(124); tick();
assert.deepEqual([h.now(), h.sent, h.carry.phase, h.rests], ["abc", [], "idle", 1], "negative: let go within 5 px of the press it is a plain press; what waited for it may be drawn");
h = hand();
h.down("a", 120);
fire("pointercancel", { clientX: 50, clientY: 170 });
assert.equal(h.carry.phase, "idle", "negative: a press the browser took away is no carry, wherever it was taken");
tick();
assert.deepEqual([h.now(), h.sent], ["abc", []]);
h = hand();
h.down("a", 120); h.to(170); h.to(115); h.up(115); tick(); tick();
assert.deepEqual([h.now(), h.sent, h.rests], ["abc", [], 1], "negative: a step brought back to its own place tells no order");

// the next step is taken while the last one still glides into its place
h = hand();
h.down("a", 120); h.up(170);
assert.equal(h.carry.phase, "landing");
h.down("c", 200); h.up(110);
assert.deepEqual([h.now(), h.sent], ["cba", ["bac"]], "the first lands at once and is saved; the second is carried from the order it left");
tick();
assert.deepEqual(h.sent, ["bac"], "one save at a time: the second waits for the answer to the first");
await h.kept();
assert.deepEqual([h.sent, h.carry.busy, h.rests], [["bac", "cba"], true, 0], "then it is saved; the lane is held to the end");
await h.kept(); tick();
assert.deepEqual([h.now(), h.carry.busy, h.rests], ["cba", false, 1]);

// the very card that still glides is taken again: a card in the hand lets the pointer through (its styles), and the grip of one let go does not —
// its grip alone, the card may still cover the grip of another
h = hand();
const cardA = page.list.children[0].children[0], hold = () => page.grips.a.style.props["pointer-events"];
h.down("a", 120); h.to(170);
assert.equal(hold(), undefined, "carried, the grip is as its styles say");
h.up(170);
assert.deepEqual([hold(), cardA.style.props["pointer-events"]], ["auto", undefined], "let go, its grip can be pressed before the card lands; negative: the rest of the card cannot");
h.down("a", 170); h.to(200); h.to(210);
assert.deepEqual([h.now(), cardA.getAnimations().length, cardA.style.transform, hold()], ["bca", 0, "translate(0px, 0px)", undefined],
  "it goes on in the hand: its glide does not hold it back");
h.up(210); tick();
await h.kept(); await h.kept(); tick();
assert.deepEqual([h.sent, h.now(), hold(), h.carry.busy], [["bac", "bca"], "bca", undefined, false], "both orders are saved, and at rest the grip is as its styles say");

// a glide that was cut short ends nothing after it
h = hand();
h.down("a", 120); h.up(170);
const early = [...win.timers];
h.down("c", 200); h.up(110);
for (const timer of early) timer.fn();
assert.deepEqual([h.carry.phase, h.sent], ["landing", ["bac"]], "negative: the first card's own time does not bring the second one down");

// the next step is taken while the last order is being saved
h = hand();
h.down("a", 120); h.up(170); tick();
h.down("c", 200); h.to(150); h.to(110);
assert.deepEqual([h.now(), h.carry.phase], ["cba", "carrying"], "a step is carried while the save of the last one is out");
await h.kept();
assert.deepEqual([h.now(), h.carry.phase, h.rests], ["cba", "carrying", 0], "its answer moves nothing under the hand, and the lane stays held");
h.up(110); tick();
assert.deepEqual(h.sent, ["bac", "cba"]);
await h.kept(); tick();
assert.deepEqual([h.carry.busy, h.rests], [false, 1]);

// Esc gives back the step in the hand alone
h = hand();
h.down("a", 120); h.up(170); tick();
h.down("c", 200); h.to(110); h.esc();
assert.equal(h.now(), "bac", "Esc: c goes back, a stays where it was let go");
tick(); await h.kept(); tick();
assert.deepEqual([h.sent, h.now(), h.rests > 0], [["bac"], "bac", true]);

// an order the controller did not keep: its step goes back, and what is in the hand stays in the hand
h = hand();
h.down("a", 120); h.up(170); tick();
h.down("c", 200); h.to(110);
await h.refused();
assert.deepEqual([h.now(), h.carry.phase], ["cab", "carrying"], "a goes back before b, c stays in the hand");
const cardC = page.list.children[0].children[0];
assert.equal(cardC.style.transform, "translate(0px, -10px)", "and its card stays under the pointer");
h.up(110); tick();
assert.deepEqual(h.sent, ["bac", "cab"], "the second order is told without the first move");
await h.kept(); tick();
assert.deepEqual([h.now(), h.rests], ["cab", 1]);

// steps of different heights: the one that went back moves the seat in the hand, and the card stays under the pointer
h = hand();
page.list.children[1].h = 100;
h.down("a", 120); h.up(250); tick();
h.down("c", 260); h.to(210);
assert.deepEqual([h.now(), h.carry.card().style.transform], ["bca", "translate(0px, -10px)"]);
await h.refused();
assert.deepEqual([h.now(), h.carry.card().style.transform], ["acb", "translate(0px, 50px)"], "its seat went 60 px up: over it stands a, and not b");
h.esc(); tick();

// the same with the second order waiting for its turn; and both refused
h = hand();
h.down("a", 120); h.up(170); tick();
h.down("c", 200); h.up(110); tick();
await h.refused();
assert.deepEqual([h.now(), h.sent], ["cab", ["bac", "cab"]], "an order that waited is told without the move that was refused");
await h.refused(); tick();
assert.deepEqual([h.now(), h.carry.busy, h.rests], ["abc", false, 1], "both refused: the steps stand as they stood");
h = hand();
h.down("a", 120); h.up(170); tick();
h.down("a", 160); h.up(210); tick();
await h.refused();
assert.deepEqual([h.now(), h.sent], ["bca", ["bac", "bca"]], "the same step carried twice: its last place is what the person meant");
await h.kept(); tick();

// a save that throws is a refusal too
h = hand();
const loud = []; console.error = (...args) => loud.push(args.map(String).join(" "));
h.down("a", 120); h.up(170); tick();
h.answers.shift().reject(new Error("gone")); await settled(); tick();
console.error = keepError;
assert.deepEqual([h.now(), h.carry.busy, h.rests, loud.filter((line) => line.startsWith("step-carry:")).length], ["abc", false, 1, 1]);

// the keyboard does not wait for the save of the last order either
h = hand();
h.down("a", 120); h.up(170); tick();
h.key("c", "ArrowUp");
assert.equal(h.now(), "bca", "Alt+↑ moves c while the save is out");
tick();
assert.deepEqual(h.sent, ["bac"]);
await h.refused();
assert.deepEqual([h.now(), h.sent], ["acb", ["bac", "acb"]], "and its order is told without the refused one");
await h.kept(); tick();
assert.deepEqual([h.now(), h.rests], ["acb", 1]);
h = hand();
h.down("a", 120); h.up(170);
h.key("c", "ArrowUp");
assert.deepEqual([h.now(), h.sent], ["bca", ["bac"]], "nor for the last card to land");
await h.refused();
assert.equal(h.now(), "acb", "refused before the keyboard's order is told: its moves stay, on the order without the refused one");
tick();
assert.deepEqual(h.sent, ["bac", "acb"]);
await h.kept(); tick();
h = hand();
h.key("c", "ArrowUp"); h.key("c", "ArrowDown"); tick();
assert.deepEqual([h.now(), h.sent, h.carry.busy], ["abc", [], false], "negative: moved up and down again, nothing is told");
h = hand();
h.key("c", "ArrowUp"); h.key("c", "ArrowUp"); h.key("b", "ArrowUp"); h.key("c", "ArrowDown");
assert.equal(h.now(), "bca");
tick(); await h.refused(); tick();
assert.deepEqual([h.sent, h.now()], [["bca"], "abc"], "a few presses are one order, and one refusal gives all of them back");

// the keyboard goes on in another list: each list has an order of its own
h = hand(["a", "b"]);
const other = page.root.appendChild(new El("subscription-pool", { poolId: "night" })).appendChild(new El("pool-ladder"));
for (const id of ["x", "y"]) page.grips[id] = other.appendChild(new El("pool-rung")).appendChild(new El("pool-step", { poolStep: id })).appendChild(new El("pool-grip", { poolGrip: "" }));
const owners = []; h.carry.onSort = async (owner, ids) => { owners.push([owner, ids.join("")]); return {}; };
h.key("b", "ArrowUp"); h.key("y", "ArrowUp"); tick(); await settled();
assert.deepEqual(owners, [["work", "ba"], ["night", "yx"]]);

// an order is told with the one it was carried from (issue #762): another window may have put the steps in a third one meanwhile, and only the caller can tell
h = hand();
h.down("a", 120); h.up(170); tick();
h.down("c", 200); h.up(110); tick();
await h.kept(); await h.kept(); tick();
assert.deepEqual([h.sent, h.from], [["bac", "cba"], ["abc", "bac"]], "two carries in a row: the second was carried from the order the first left");
h = hand();
h.down("a", 120); h.up(170); tick();
h.down("c", 200); h.to(110);
await h.refused();
h.up(110); tick(); await h.kept(); tick();
assert.deepEqual([h.sent, h.from], [["bac", "cab"], ["abc", "abc"]], "the first refused with the second in the hand: the second is then carried from the order the first was");
h = hand();
h.down("a", 120); h.up(170); tick();
h.down("c", 200); h.up(110); tick();
await h.refused(); await h.kept(); tick();
assert.deepEqual([h.sent, h.from], [["bac", "cab"], ["abc", "abc"]], "the same with the second waiting for its turn");
h = hand();
h.key("c", "ArrowUp"); h.key("c", "ArrowUp"); tick(); await h.kept(); tick();
assert.deepEqual([h.sent, h.from], [["cab"], ["abc"]], "a few presses of the keyboard are one order, from the one before the first of them");

// the page is left (issue #762): what was let go is told now, not when the glide or the keyboard's wait is over; an order that waits for its turn is named
h = hand();
assert.deepEqual([h.carry.leave(), h.sent], [false, []], "negative: nothing was moved, nothing is told");
h.key("c", "ArrowUp");
assert.deepEqual([h.carry.leave(), h.sent], [false, ["acb"]], "the keyboard's moves do not wait for the end of their 0.7 s");
await h.kept(); tick();
assert.deepEqual(h.sent, ["acb"], "negative: and are not told a second time when it comes");
h = hand();
h.down("a", 120); h.up(170);
assert.deepEqual([h.carry.leave(), h.sent, h.carry.phase], [false, ["bac"], "idle"], "nor does a step that still glides wait for its landing");
h.down("c", 200); h.up(110);
assert.deepEqual([h.carry.leave(), h.sent], [true, ["bac"]], "the next order waits for the answer to the first, and only the hand knows of it");
await h.kept();
assert.deepEqual([h.carry.leave(), h.sent], [false, ["bac", "cba"]], "its turn has come: it is with the controller");
await h.kept(); tick();
h = hand();
h.down("a", 120); h.to(170);
assert.deepEqual([h.carry.leave(), h.sent, h.carry.phase], [false, [], "carrying"], "negative: a step in the hand is not let go yet");
h.esc(); tick();

// the button let go where the page could not hear it: the step stays where it was last seen, and the next click is nobody's carry
h = hand();
h.down("a", 120, { buttons: 1 }); h.to(170, { buttons: 1 });
h.to(400, { buttons: 0 });
assert.deepEqual([h.now(), h.carry.phase], ["bac", "landing"], "a move with no button held: the step was let go");
tick();
assert.deepEqual(h.sent, ["bac"]);

// the click a carry ends with is nobody's: it comes with the letting go or not at all. A click made by hand has a press of its own first, and one no pointer made
// has none (`detail` 0): both are the person's, however soon after the carry they come (issue #772)
const stopped = (fields) => { let times = 0; fire("click", { detail: 1, ...fields, preventDefault() {}, stopPropagation() { times += 1; } }); return times; };
const carried = () => { h = hand(); h.down("a", 120); h.to(170); h.up(170); };
carried();
fire("pointerdown", {});
assert.equal(stopped(), 0, "a click made at once after a carry, with a press of its own, is heard");
carried();
assert.deepEqual([stopped(), stopped()], [1, 0], "the carry's own click is stopped, and one click alone");
carried();
assert.deepEqual([stopped({ detail: 0 }), stopped()], [0, 1], "so is a click of the keyboard, and the carry's own is waited for still");
carried();
tick();
assert.equal(stopped(), 0, "negative: no click came with the letting go, and nobody waits for it any longer");
for (const type of ["click", "pointerdown"]) assert.equal((win.listeners[type] || []).length, 0, `nothing is left listening to ${type}`);

// Slide: what moved slides from where it was seen; what did not move does not
build(["a", "b"]);
const [ra, rb] = page.list.children;
Slide.run([rb], () => page.list.insertBefore(rb, ra));
assert.deepEqual(rb.anims[0].frames, [{ transform: "translateY(40px)" }, { transform: "none" }], "b slides up from where it was seen");
Slide.run([ra], () => {});
assert.equal(ra.anims.length, 0, "negative: nothing moved, nothing slides");
// ── Routing's cards (1.3.503): the same carrier, told what a card is made of (`parts`). The column
//    is positioned — its seats' offsets count from it, not from the parent it shares with them — and the
//    board's own box scrolls when the pointer leans on its edge, not the window ──
class Seat extends El {
  get offsetParent() { return this.parentElement; }
  get offsetTop() { const s = this.parentElement.children; return s.slice(0, s.indexOf(this)).reduce((a, c) => a + c.h, 0); }
  getBoundingClientRect() { return { top: 100 + this.offsetTop }; }
  get isConnected() { let n = this; while (n.parentElement) n = n.parentElement; return n === column.root; }
}
const column = {};
function buildColumn(ids) {
  column.root = new El("board");
  column.list = column.root.appendChild(new El("pb-col", { pbList: "pools" }));
  Object.defineProperty(column.list, "offsetTop", { get: () => 7777 });   // where the column stands under the board: not a seat's offset
  column.list.getBoundingClientRect = () => ({ top: 100 });
  column.list.appendChild(new El("pb-col-head")).h = 30;
  column.grips = {};
  for (const id of ids) {
    const seat = column.list.appendChild(new Seat("pb-seat", { pbSeat: id }));
    seat.h = 120;
    const card = seat.appendChild(new El("pb-card"));
    card.h = 110;
    column.grips[id] = card.appendChild(new El("pb-card-grip", { pbCardGrip: "" }));
  }
}
buildColumn(["std", "eco", "fast"]);
const parts = { item: ".pb-seat", list: "[data-pb-list]", grip: "[data-pb-card-grip]", idOf: (seat) => seat.dataset.pbSeat,
  ownerOf: (list) => list.dataset.pbList, card: (seat) => seat.children[0] };
const box = { scrollTop: 0, getBoundingClientRect: () => ({ top: 100, bottom: 600 }) };
const sorted = [], moved = [], told = [];
const cards = new StepCarry(column.root, { onSort: (kind, ids) => { sorted.push([kind, ids]); return Promise.resolve(); }, win, doc, parts,
  scroller: (list) => { told.push(list); return box; }, sway: 10, onMove: () => moved.push(1) });
const seats = () => StepCarry.order(column.list, parts);
const once = () => { for (const fn of win.frames.splice(0)) fn(); };
assert.deepEqual([StepCarry.within(column.list, column.list.children[2]), StepCarry.within(page.list, page.list.children[1])], [150, 40],
  "a seat's place in its list: from the list itself when the list is what its offsets count from; else the list's own offset is taken away");
column.root.listeners.pointerdown[0]({ target: column.grips.std, button: 0, isPrimary: true, pointerId: 1, clientX: 50, clientY: 150, preventDefault() {} });
fire("pointermove", { clientX: 50, clientY: 320 });
once();
assert.deepEqual(seats(), ["eco", "std", "fast"], "past eco's middle the card's place goes after it — counted in the column, not by the column's place on the board");
assert.ok(moved.length >= 1 && column.list.children[2].children[0].style.transform.startsWith("translate("), "each step of the carry is told (Routing draws its cables again), the card travels");
fire("pointermove", { clientX: 400, clientY: 320 });
once();
const sideways = column.list.children[2].children[0].style.transform;
fire("pointermove", { clientX: -300, clientY: 320 });
once();
assert.deepEqual([sideways.startsWith("translate(10px,"), column.list.children[2].children[0].style.transform.startsWith("translate(-10px,")], [true, true],
  "a card of Routing is carried along its column: it sways ten pixels to either side and no more, since the column that scrolls cuts what stands out of it");
fire("pointermove", { clientX: 50, clientY: 320 });
once();
const scrolledBefore = win.scrolled;
fire("pointermove", { clientX: 50, clientY: 590 });
once();
once();
assert.ok(box.scrollTop > 0 && win.scrolled === scrolledBefore, `near the board's bottom edge the board scrolls, not the window (box ${box.scrollTop}, window ${win.scrolled - scrolledBefore})`);
assert.ok(told.length > 0 && told.every((list) => list === column.list), "the scroller is told the list the card is carried in: Routing scrolls that column");
fire("pointerup", { clientX: 50, clientY: 590 });
tick();
await Promise.resolve(); await Promise.resolve();
assert.deepEqual([sorted, cards.phase], [[["pools", ["eco", "fast", "std"]]], "idle"], "the column's kind and its cards' ids are saved, once");
assert.equal(column.list.children[0].classes.has("pb-col-head"), true, "negative: the column's head is no card — it stays first");

// A column that scrolls itself (1.3.548): the pointer's place in it is counted from what it holds, not from what is seen.
// Order now: eco, fast, std. Carry eco with the pointer 100 px under the column's top: unscrolled that is above fast's middle — eco stays
// first —; scrolled by 120 px the same place is 220 px into the column, below it: eco goes after fast.
const unscrolled = (() => {
  column.root.listeners.pointerdown[0]({ target: column.grips.eco, button: 0, isPrimary: true, pointerId: 1, clientX: 50, clientY: 150, preventDefault() {} });
  fire("pointermove", { clientX: 50, clientY: 200 });
  once();
  const got = seats();
  fire("pointerup", { clientX: 50, clientY: 200 });
  return got;
})();
tick();
await Promise.resolve(); await Promise.resolve();
column.list.scrollTop = 120;
column.root.listeners.pointerdown[0]({ target: column.grips.eco, button: 0, isPrimary: true, pointerId: 1, clientX: 50, clientY: 150, preventDefault() {} });
fire("pointermove", { clientX: 50, clientY: 200 });
once();
const scrolledList = seats();
fire("pointerup", { clientX: 50, clientY: 200 });
tick();
await Promise.resolve(); await Promise.resolve();
column.list.scrollTop = 0;
assert.deepEqual([unscrolled, scrolledList], [["eco", "fast", "std"], ["fast", "eco", "std"]],
  "a scrolled column: the same place under the pointer is further into it, so the card's place goes after fast; negative: unscrolled it stays first");
console.log("step carry OK: grip only, press vs carry, the empty place by the layout, the card under the pointer, glide and one save, the lane held until the answer, a refusal frees it, Esc gives back, a redrawn lane lands nothing, Alt+arrows with one save, a pool of one, slides from where seen; Routing's cards in a positioned column, its box scrolled, each step told, a sway of ten pixels, the list told to the scroller, a column that scrolls itself");
'''


def main():
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_step_carry.tmp.mjs"
    probe.write_text(PROBE)
    try:
        harness = ROOT / "scripts" / "_js_harness.mjs"
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": ""}, capture_output=True, text=True, timeout=30)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
