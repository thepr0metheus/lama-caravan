#!/usr/bin/env python3
"""The files of a model as bars, as a person reads them, and where their row stands (issue #749; quant-bars.js, quant-said.js, quant-place.js).

What each bar says is read on the drawn page (scripts/_page_tree.py): the words on it, what a screen reader calls it, whether it can be pressed and
what a press does — never the code's attributes alone. How high a bar is and which lines are drawn is test_js_quant_scale.py's; which files there
are, test_js_quant_row.py's.

Pinned, each with what must not happen:
  * a bar says the quant, «UD» over it, what tells it from another file of its name, and its size with one decimal, in the language of the page;
  * its hover and its accessible name are one line: quant, size, bits, quality, where it is, the file's whole name; what nobody knows is left out;
  * a file on the machine has «✓» under it and is pressed into the build; one that is not there, or not whole, is only looked at, and has the link
    to /hf with that file's quant ticked: «download», «download the rest», «download again»; one its engine reads not is not pressed at all;
  * a file whose last load failed is striped, has «!» with the reason, and is pressed all the same;
  * a size nobody knows is no number and no bar, never a zero; a name the table does not weigh is grey, «not graded»;
  * neighbours of one grade share one line with its words, once; the arrows say which way is better;
  * a saved build's own file is marked «this assembly», the others are seen, not pressed; its download links are the keyboard's too;
  * the row opens on the file picked, else on the first one here from the left; what is under the hand or the eyes stays when it is drawn again, by its
    place in the window: the arrows that come move the row's own edge;
  * a row that is whole cannot be turned so: for half a second a press by hand is taken only where that very file stood before; the keyboard's always is;
  * the wheel is the page's over a row that is whole or at its end; with motion reduced nothing slides.

Run: python3 scripts/test_js_quant_bars.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import emit  # noqa: E402
from _node import find_node, probe_args  # noqa: E402
from _page_tree import Tree  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const { LANG_KEY } = await import("../static/js/i18n-data.js");
localStorage.setItem(LANG_KEY, "ru");
const { initLanguage, setLang } = await import("../static/js/i18n.js");
await initLanguage();
const { MachineBuild } = await import("../static/js/machine-build.js");
const { QuantBars } = await import("../static/js/quant-bars.js");
const { QuantPlace } = await import("../static/js/quant-place.js");
const { QuantRow } = await import("../static/js/quant-row.js");
const { QuantSaid } = await import("../static/js/quant-said.js");
const REPO = "acme/Zeta-GGUF", GPUS = [{ name: "RTX 3090", gib: 24 }, { name: "RTX 5090", gib: 31.8 }];
/** A file of the library as the builder's card of it, in a folder called by its quant; `name`, its own name. */
const here = (quant, sizeGb, { name = `Zeta-${quant}.gguf`, author = "acme", ...over } = {}) => ({ kind: "quant", key: `Zeta-GGUF/${author}/${quant}/${name}`, name: quant, sizeGb, lack: null, ok: true, foreign: "", ...over });
const hub = (...files) => ({ [REPO]: files.map(([quant, gib, name = `Zeta-${quant}.gguf`]) => ({ kind: "model", quant, path: name, size: gib === null ? null : gib * 1073741824 })) });
const MIXED = [[here("Q4_K_M", 17.34), here("Q5_K_M", 20.25)], hub(["UD-IQ1_S", 8.3], ["Q4_K_M", 17.34], ["Q8_0", 30.3], ["BF16", 56.9])];
/** The row drawn: `on` the key of the file shown. */
const drawn = ([cards, files], { on = "", saved = false, gpus = GPUS, over = {} } = {}) => {
  const said = QuantRow.merge(cards, files).map((entry) => new QuantSaid({ ...entry, foreign: entry.card?.foreign || "", ...over }));
  return new QuantBars({ files: said, shown: said.find((one) => one.entry.key === on) || null, saved, cards: gpus, stage: "new", stateOf: MachineBuild.cardState }).html();
};
const Q4 = MIXED[0][0].key, ABSENT = `hf:${REPO}:zeta-q8_0`;
const lacks = (state, over = {}) => ({ ok: false, sizeGb: null, lack: { state, ...over } });
const FAILED = { state: "failed", error: "не хватило памяти", engine: "llama.cpp", version: "v1.2.1", at: 1700000000, line: "out of memory" };
const SCENES = {
  mixed: () => drawn(MIXED),
  picked: () => drawn(MIXED, { on: Q4 }),
  viewed: () => drawn(MIXED, { on: ABSENT }),
  parts: () => drawn([[here("Q6_K", null, lacks("parts", { found: 1, parts: 2 }))], hub(["Q6_K", 24.5])]),
  broken: () => drawn([[here("Q6_K", null, lacks("broken"))], hub(["Q6_K", 24.5])]),
  failed: () => drawn([[here("Q6_K", 24.5, { lack: FAILED, failed: true })], {}]),
  foreign: () => drawn([[here("Q6_K", 24.5, { ok: false, foreign: "Этот движок читает только файлы .basalt." })], {}]),
  barred: () => drawn([[here("Q6_K", 24.5, { ok: false })], hub(["Q8_0", 30.3])], { over: { barred: true } }),
  unsized: () => drawn([[here("Q6_K", 0)], hub(["Q8_0", null])]),
  tiny: () => drawn([[here("Q8_0", 0.07)], {}], { gpus: [] }),
  ungraded: () => drawn([[here("NVFP4", 20), here("default", 3)], {}]),
  twins: () => drawn([[here("NVFP4", 17, { name: "Zeta-26B-A4B-NVFP4.basalt" }), here("NVFP4", 21, { name: "Zeta-31B-NVFP4.basalt" })], {}]),
  double: () => drawn([[here("UD-Q4_K_XL", 17, { name: "Zeta-26B-UD-Q4_K_XL.gguf" }), here("UD-Q4_K_XL", 21, { name: "Zeta-31B-UD-Q4_K_XL.gguf" })], {}]),
  homeless: () => drawn([[{ ...here("Zeta-Q4.gguf", 4), key: "Zeta-Q4.gguf", ...lacks("broken") }], {}]),
  markup: () => drawn([[here("Q8_0", 4, { name: "<i>.gguf" }), here("Q8_0", 4, { name: "<u>.gguf" })], {}], { gpus: [{ name: "<b>", gib: 24 }] }),
  saved: () => drawn(MIXED, { on: Q4, saved: true }),
  savedGone: () => drawn(MIXED, { on: ABSENT, saved: true }),
  savedCopy: () => drawn([[here("Q4_K_M", 17, { lack: { state: "cached" } })], {}], { on: Q4, saved: true }),
};
const out = { html: Object.fromEntries(Object.entries(SCENES).map(([name, scene]) => [name, scene()])), langs: {} };
for (const code of ["en", "zh", "es", "de", "ru", "ar"]) {
  await setLang(code);
  out.langs[code] = [drawn([[here("Q4_K_M", 17.34), here("NVFP4", 30), here("Q6_K", null, lacks("parts", { found: 1, parts: 2 })), here("Q5_K_M", null, lacks("broken"))], hub(["Q8_0", 20.3])]), drawn([[here("Q8_0", 4)], {}])];
}
await setLang("ru");

// ── where the row stands: a page made of numbers ──
let calm = false, clock = 0;
Object.defineProperty(globalThis, "performance", { value: { now: () => clock }, configurable: true });
globalThis.matchMedia = () => ({ matches: calm });
globalThis.getComputedStyle = () => ({ minWidth: "54px" });
/** A drawn row: bars `keys`, `each` px wide, in a viewport `wide` px at the window's 100th — its 140th beside an arrow; `on` the one pressed, `whole` the ones
 *  here; they stand from the window's 200th down to `low`, a link under each. The step it stands in is 389 px high, 186 of them the bars'. */
const row = (keys, { on = "", whole = [], wide = 540, each = 54, from = 0, stage = "new", low = 370 } = {}) => {
  const edge = () => (arrows[0].hidden ? 100 : 140);
  const view = { wide, isConnected: true, slid: [], get clientWidth() { return wide; }, get scrollWidth() { return Math.max(wide, keys.length * each); }, at: from,
    get scrollLeft() { return view.at; }, set scrollLeft(px) { view.at = Math.max(0, Math.min(px, view.scrollWidth - wide)); },
    getBoundingClientRect: () => ({ left: edge(), right: edge() + wide, width: wide, top: 200, bottom: 390 }), matches: (what) => what === QuantPlace.VIEW, querySelectorAll: () => bars,
    closest: (what) => (what === QuantPlace.VIEW ? view : what === QuantPlace.ROW ? chart : null), scrollBy: ({ left, behavior }) => { view.slid.push([left, behavior]); view.scrollLeft += left; } };
  const stands = (i) => ({ left: edge() + i * each - view.at, right: edge() + (i + 1) * each - view.at, width: each, top: 200, bottom: low });
  const links = keys.map((key, i) => ({ dataset: {}, getAttribute: () => `/hf?pick=${key}`, getBoundingClientRect: () => ({ ...stands(i), top: low, bottom: low + 20 }) }));
  const bars = keys.map((key, i) => ({ dataset: { quantKey: key, quantFile: key.split("/").pop() }, offsetWidth: each, over: "", getBoundingClientRect: () => stands(i),
    matches(what) { return what === this.over || what === "[data-quant-whole]" && whole.includes(key) || what.includes("aria-pressed") && key === on; } }));
  const arrow = (way) => ({ dataset: { quantArrow: String(way) }, attrs: {}, hidden: false, getBoundingClientRect() { const left = this.hidden ? 0 : way < 0 ? 100 : 150 + wide; return { left, right: left + (this.hidden ? 0 : 30), top: 270, bottom: 330 }; }, getAttribute(name) { return this.attrs[name] ?? null; }, setAttribute(name, value) { this.attrs[name] = value; }, removeAttribute(name) { delete this.attrs[name]; },
    closest: (what) => (what === QuantPlace.ARROW ? arrows.find((one) => one.dataset.quantArrow === String(way)) : what === QuantPlace.ROW ? chart : null) });
  const arrows = [arrow(-1), arrow(1)];
  const chart = { dataset: { stageKey: stage }, clientWidth: wide, querySelector: (what) => (what === QuantPlace.VIEW ? view : what === ".launch-quant-lines" ? { querySelectorAll: () => [], getBoundingClientRect: () => ({ height: 186 }) } : null),
    set: {}, style: { setProperty(name, value) { chart.set[name] = value; } }, closest: () => ({ firstElementChild: { getBoundingClientRect: () => ({ top: 20 }) }, lastElementChild: { getBoundingClientRect: () => ({ bottom: 408.4 }) } }),
    querySelectorAll: (what) => (what === QuantPlace.ARROW ? arrows : what === QuantPlace.LINK ? links : bars) };
  return { view, bars, arrows, chart, doc: { querySelector: () => chart } };
};
const KEYS = Array.from({ length: 30 }, (_, i) => `f${i}`);
const place = new QuantPlace();
const shut = ({ arrows }) => arrows.map((one) => one.getAttribute("aria-disabled") === "true");
const opened = (drawing) => { const one = new QuantPlace(); one.mounted(drawing.doc); return [drawing.view.at, ...shut(drawing), drawing.arrows[0].hidden]; };
const room = row(KEYS);
new QuantPlace().mounted(room.doc);
out.room = room.chart.set;
out.opens = { picked: opened(row(KEYS, { on: "f20", whole: ["f3"] })), first: opened(row(KEYS, { whole: ["f12", "f25"] })), none: opened(row(KEYS)), last: opened(row(KEYS, { on: "f29" })), short: opened(row(KEYS.slice(0, 10), { on: "f9" })) };
/** Where a bar of a drawn row stands in the window. */
const placed = ({ bars }, key) => { const bar = bars.find((one) => one.dataset.quantKey === key); return bar && bar.getBoundingClientRect().left; };
/** The block written again: the row that was there is asked, and goes. */
const rewritten = (one, was, now) => { one.hold(); was.view.isConnected = false; one.mounted(now.doc); return now; };
/** A person at the page `one` listens to: `hand(name, event)` is what the hand does, and whether the page is let hear of it. */
const person = (one) => {
  const heard = [];
  one.bind({ addEventListener: (name, act) => heard.push([name, act]) });
  return (name, event = {}) => {
    const e = { type: name, pointerType: "mouse", detail: 1, clientY: 300, timeStamp: clock, target: null, through: true, stays: true, preventDefault() { e.stays = false; }, stopPropagation() { e.through = false; }, ...event };
    for (const [of, act] of heard) if (of === name) act(e);
    return e;
  };
};
/** The row as it was, what the person did, and the row drawn again of `next` files: where a bar stood and where it stands. */
const again = (did, next = KEYS, key = "f12", over = {}) => {
  const one = new QuantPlace(), was = row(KEYS, { whole: ["f12"] }), now = row(next, { whole: ["f12"], ...over });
  one.mounted(was.doc);
  did(one, was);
  const before = placed(was, key);
  rewritten(one, was, now);
  return [before, placed(now, key), now.view.at];
};
/** The mouse comes to a point of a bar, `into` px from its left edge. */
const over = (one, was, key, into = 20) => person(one)("pointermove", { clientX: placed(was, key) + into });
const MORE = KEYS.flatMap((key) => [`new-${key}`, key]);
const move = (one, was, px) => { was.view.scrollLeft = px; one.scrolled(was.view); };
// The engine tile used to be at the spot where a bar now stands. The pointer never moved over the row.
const fromTile = () => {
  const one = new QuantPlace(), hand = person(one), was = row(KEYS, { whole: ["f12"] });
  hand("pointermove", { clientX: 510 });
  hand("pointerdown", { clientX: 510 });
  one.mounted(was.doc);
  clock += 4000;
  const now = rewritten(one, was, row(MORE, { whole: ["f12"] }));
  return placed(now, "f12");
};
out.again = {
  fromTile: fromTile(),
  // Hugging Face answers: as many files again among the ones that are drawn.
  still: again((one, was) => person(one)("pointerover", { clientX: placed(was, "f14") + 20 }), MORE),
  answered: again(() => {}, MORE), under: again((one, was) => over(one, was, "f14"), MORE, "f14"), keyboard: again((_, was) => { was.bars[9].over = ":focus"; }, MORE, "f9"),
  moved: again((one, was) => move(one, was, 700), MORE, "f17"), gone: again((one, was) => move(one, was, 700), ["x", "f12", "y"]),
  // Turned in the very frame the block is written again: the page has not told of it yet. And the file in the middle is no more: the row stands where it stood.
  tapped: again((one, was) => person(one)("pointerdown", { pointerType: "touch", clientX: placed(was, "f14") + 20, target: was.view }), MORE),
  untold: again((_, was) => { was.view.scrollLeft = 700; }, MORE, "f17"), without: again((one, was) => move(one, was, 700), KEYS.filter((key) => key !== "f17"), "f16"),
  // A press in the row, or the one that clears the pick, is a person's: the row does not open anew under it.
  pressed: again((one, was) => one.pressed({ target: { closest: (what) => (what === QuantPlace.ROW ? was.chart : null) } }), KEYS, "f12", { on: "f25" }),
  another: again((one, was) => move(one, was, 700), KEYS, "f12", { stage: "c2" }),
};
{
  // The window changes its size: a row nobody moved is put by its rule again, one that was moved stays.
  const one = new QuantPlace(), drawing = row(KEYS, { on: "f20" });
  one.mounted(drawing.doc); one.hold();
  drawing.view.at = 0; one.mounted(drawing.doc);
  out.resized = [drawing.view.at];
  move(one, drawing, 300); one.mounted(drawing.doc);
  out.resized.push(drawing.view.at);
  one.mounted({ querySelector: () => null });
  out.left = one.row;
}
{
  // Four files are here, and no arrow stands beside them; the ones the hub adds bring the arrows, and move the row's own edge.
  const one = new QuantPlace(), was = row(["f5", "f9", "f12", "f20"], { each: 92, whole: ["f5", "f9", "f12", "f20"] });
  one.mounted(was.doc);
  over(one, was, "f9", 80);
  const now = rewritten(one, was, row(KEYS, { whole: ["f5", "f9", "f12", "f20"] })), mouse = placed(was, "f9") + 80;
  out.edge = { arrows: [was.arrows[0].hidden, now.arrows[0].hidden], under: [mouse - placed(now, "f9") >= 0, mouse - placed(now, "f9") < 54] };
  // The mouse is gone: the row, held under it once, is not turned anew by the drawings after it.
  person(one)("pointermove", { clientX: 5, clientY: 5 });
  out.edge.after = rewritten(one, now, row(KEYS, { whole: ["f5"] })).view.at - now.view.at;
}
{
  // A file fetched since is called by its place in the library: its bar is held as the same one.
  const one = new QuantPlace(), was = row(KEYS, { from: 0 });
  one.mounted(was.doc);
  over(one, was, "f4");
  const now = rewritten(one, was, row([...KEYS.slice(0, 2).flatMap((key) => [`new-${key}`, key]), ...KEYS.slice(2).map((key) => (key === "f4" ? "library/f4" : key))]));
  out.fetched = [placed(was, "f4"), placed(now, "library/f4")];
}
/** Four files here, a row that is whole; the hub answers, and it is whole again: the bars go to other places. `at` ms after that a hand presses at the window's `x`, `up` ms long. */
const FOUR = ["f1", "f2", "f3", "f4"], EIGHT = ["a", "f1", "b", "f2", "c", "f3", "d", "f4"];
const pressing = (at, { event = {}, x = 170, y = 300, next = row(EIGHT), turn = null, begun = null, up = 0 } = {}) => {
  const one = new QuantPlace(), hand = person(one), was = row(FOUR);
  clock = 1000;
  one.mounted(was.doc);
  hand("pointermove", { clientX: x });
  const target = (drawing) => ({ closest: (what) => (what === QuantPlace.ROW ? drawing.chart : what === QuantPlace.ARROW ? drawing.arrows.find((one) => one.getBoundingClientRect().left <= x && x < one.getBoundingClientRect().right) || null : null) });
  if (begun !== null) hand("pointerdown", { clientX: x, clientY: y, target: target(was), ...event });
  clock = 2000;
  rewritten(one, was, next);
  if (turn) turn(one, next);
  clock = 2000 + at;
  const down = begun === null && hand("pointerdown", { clientX: x, clientY: y, target: target(next), ...event });
  clock += up;
  const click = hand("click", { clientX: x, clientY: y, target: target(next), ...event });
  return [down && down.through, click.through, click.stays, next.view.slid.length];
};
out.hand = {
  // x 170 is on f2 before, on f1 after it; 110 is on f1, then on «a».
  scrolled: pressing(5, { next: row(KEYS), turn: (one, now) => move(one, now, 400) }),
  beforeScrollEvent: pressing(5, { next: row(KEYS), turn: (_, now) => { now.view.scrollLeft = 400; } }),
  automatic: pressing(5, { turn: (one, now) => one.scrolled(now.view) }),
  atOnce: pressing(5), late: pressing(501), just: pressing(499), heardLate: pressing(900, { event: { timeStamp: 2005 } }), finger: pressing(5, { event: { pointerType: "touch" } }), keyboard: pressing(5, { event: { detail: 0 } })[1],
  begunBefore: pressing(5, { begun: true })[1], long: pressing(400, { up: 300 }), same: pressing(5, { next: row(FOUR) }), nobody: pressing(5, { x: 620 }),
  // The same file, whose bar ends higher now: near its end the link under it stands, and leads to /hf. One that ends lower is still there.
  // The hand is under the bars, on the link of one file: that of another comes there.
  link: pressing(5, { y: 360, next: row(FOUR, { low: 350 }) }), links: pressing(5, { y: 380 }), lower: pressing(5, { y: 360, next: row(FOUR, { low: 385 }) }),
};
{
  // Two answers one after another: what stood there before the first is remembered while its half a second goes on.
  const one = new QuantPlace(), hand = person(one), rows = [row(FOUR), row(EIGHT), row(EIGHT)];
  clock = 1000; one.mounted(rows[0].doc); hand("pointermove", { clientX: 170 });
  clock = 2000; rewritten(one, rows[0], rows[1]);
  clock = 2300; rewritten(one, rows[1], rows[2]);
  const press = (at) => { clock = at; return hand("click", { clientX: 170, target: { closest: (what) => (what === QuantPlace.ROW ? rows[2].chart : null) } }).through; };
  out.hand.twice = [press(2400), press(2501)];
}
// The arrows come with the answer: one stands where there was nothing. One that was there turns the row at once, whatever file is behind it now.
const ARROWS = { came: [["f1", "f2"], KEYS], stood: [KEYS, MORE] };
out.hand.arrows = Object.fromEntries(Object.entries(ARROWS).map(([name, [before, after]]) => {
  const one = new QuantPlace(), hand = person(one), was = row(before, { from: 500 }), now = row(after);
  clock = 1000; one.mounted(was.doc);
  clock = 2000; rewritten(one, was, now);
  hand("click", { clientX: 700, target: { closest: (what) => (what === QuantPlace.ROW ? now.chart : what === QuantPlace.ARROW ? now.arrows[1] : null) } });
  return [name, now.view.slid.length];
}));
const turned = (drawing, target, event) => { let kept = false; place[event.key ? "keyed" : event.deltaY === undefined ? "pressed" : "wheeled"]({ ...event, target, preventDefault: () => { kept = true; } }); return [drawing.view.at, kept, drawing.view.slid]; };
const wheel = (at, deltaY, { count = 30, deltaX = 0 } = {}) => { const drawing = row(KEYS.slice(0, count), { from: at }); return turned(drawing, drawing.view, { deltaY, deltaX }).slice(0, 2); };
out.wheel = { on: wheel(100, 60), back: wheel(100, -60), end: wheel(1080, 60), start: wheel(0, -60), whole: wheel(0, 60, { count: 10 }), sideways: wheel(100, 10, { deltaX: 40 }) };
const key = (name, over = {}) => { const drawing = row(KEYS, { from: 200 }); return turned(drawing, drawing.view, { key: name, ...over }); };
out.keys = { right: key("ArrowRight"), left: key("ArrowLeft"), other: key("ArrowDown"), browser: key("ArrowLeft", { altKey: true }) };
const press = (way, { from = 200, off = false } = {}) => { const drawing = row(KEYS, { from }), arrow = drawing.arrows[way < 0 ? 0 : 1]; if (off) arrow.setAttribute("aria-disabled", "true"); return turned(drawing, arrow, {})[2]; };
out.arrows = { better: press(1), worse: press(-1), off: press(1, { off: true }) };
calm = true;
out.calm = [press(1), key("ArrowRight")[2]];
""" + emit("out")

SAID = {"mixed": [("UD IQ1_S 8,3", "UD-IQ1_S · 8,3\u00a0ГиБ · 0,5 бита · не первый выбор · нет на машине · Zeta-UD-IQ1_S.gguf"),
                  ("Q4_K_M 17,3", "Q4_K_M · 17,3\u00a0ГиБ · 4,5 бита · обычный баланс · на машине · Zeta-Q4_K_M.gguf"),
                  ("Q5_K_M 20,3", "Q5_K_M · 20,3\u00a0ГиБ · 5,3 бита · хороший · на машине · Zeta-Q5_K_M.gguf"),
                  ("Q8_0 30,3", "Q8_0 · 30,3\u00a0ГиБ · 8 бит · почти без потерь · нет на машине · Zeta-Q8_0.gguf"),
                  ("BF16 56,9", "BF16 · 56,9\u00a0ГиБ · 16 бит · эталон · нет на машине · Zeta-BF16.gguf")]}


class Bars:
    """What stands on the drawn row."""

    def __init__(self, got):
        self.got = got
        self.rows = {name: Tree.of(html) for name, html in got["html"].items()}

    def bars(self, scene):
        return self.rows[scene].all("machine-build-card")

    @staticmethod
    def mark(bar):
        """What stands under a bar."""
        return bar.parent.children[1]

    @staticmethod
    def press(bar):
        """What a press on it does: puts the file into the build, shows it, or nothing."""
        return "put" if bar["data-build-card"] else "look" if bar["data-quant-focus"] else ""

    @staticmethod
    def drawn(bar):
        """The picture's box, or None."""
        found = [one for one in bar.walk() if "launch-quant-fill" in one["class"]]
        return found[0] if found else None

    def said(self):
        """The words on a bar, and the one line its hover and its accessible name are."""
        for scene, want in SAID.items():
            bars = self.bars(scene)
            assert [(bar.says, bar.name) for bar in bars] == want, [(bar.says, bar.name) for bar in bars]
            assert all(bar["title"] == bar.name for bar in bars)
        assert [bar.says for bar in self.bars("twins")] == ["26B-A4B NVFP4 17,0", "31B NVFP4 21,0"], self.bars("twins")
        assert "NVFP4 · 26B-A4B · " in self.bars("twins")[0].name, "the one line has it too"
        assert [bar.says for bar in self.bars("double")] == ["UD 26B Q4_K_XL 17,0", "UD 31B Q4_K_XL 21,0"], self.bars("double")
        assert "is-double" in self.rows["double"].one("launch-quant-row")["class"] and "is-double" not in self.rows["twins"].one("launch-quant-row")["class"]

    def unknown(self):
        """A size nobody knows is no number, never a zero, and no bar; the file is there and pressed all the same. A size that is known is no 0,0."""
        here, absent = self.bars("unsized")
        assert here.says == "Q6_K" and absent.says == "Q8_0", (here, absent)
        assert self.drawn(here) is None and self.drawn(absent) is None and self.press(here) == "put" and self.press(absent) == "look"
        assert "ГиБ" not in here.name and here.name.startswith("Q6_K · 6 бит · хороший"), here.name
        assert self.bars("tiny")[0].says == "Q8_0 0,07", self.bars("tiny")

    def grades(self):
        """Neighbours of one grade share a line and its words, once; a name the table does not weigh is grey and has no grade."""
        groups = [(group["data-t-id"], len(group.all("machine-build-card")), group.tags("div")[-1].says) for group in self.rows["mixed"].all("launch-quant-band")]
        assert groups == [("low", 1, "не первый выбор"), ("mid", 1, "обычный баланс"), ("high", 1, "хороший"), ("top", 1, "почти без потерь"), ("ref", 1, "эталон")], groups
        band, = self.rows["ungraded"].all("launch-quant-band")
        assert band["data-t-id"] == "none" and band.tags("div")[-1].says == "без оценки", band
        assert [(bar.says, "is-none" in bar["class"]) for bar in self.bars("ungraded")] == [("NVFP4 20,0", True), ("default 3,0", True)], self.bars("ungraded")
        assert "без оценки" in self.bars("ungraded")[0].name and "4 бит" in self.bars("ungraded")[0].name and "бит" not in self.bars("ungraded")[1].name

    def states(self):
        """Filled or framed, what stands under it, what a press does."""
        table = {("mixed", 0): ("is-absent", "", "look"), ("mixed", 1): ("is-here", "⟦done⟧", "put"), ("parts", 0): ("is-parts", "", "look"), ("broken", 0): ("is-broken", "", "look"),
                 ("failed", 0): ("is-failed", "!", "put"), ("foreign", 0): ("is-here is-shut", "⟦done⟧", ""), ("barred", 0): ("is-here is-shut", "⟦done⟧", ""), ("barred", 1): ("is-absent is-shut", "", "")}
        for (scene, at), (state, under, press) in table.items():
            bar = self.bars(scene)[at]
            assert state in bar["class"] and self.press(bar) == press and bar.shut == (not press), (scene, at, bar["class"], self.press(bar), bar.shut)
            assert self.mark(bar).says.replace("⟦download⟧", "") == under, (scene, at, self.mark(bar))
        assert self.drawn(self.bars("parts")[0]) is None and self.bars("parts")[0].says == "Q6_K 1 из 2", "a file of parts has no size to draw"
        assert self.bars("broken")[0].says == "Q6_K обрезан", self.bars("broken")
        assert "24,5" in self.bars("failed")[0].says and "не хватило памяти" in self.mark(self.bars("failed")[0]).tags("b")[0]["title"], "the mark says why"
        assert "Этот движок читает только файлы .basalt." in self.bars("foreign")[0].name, "why it is shut is in its one line"
        assert "is-cut" in self.drawn(self.bars("mixed")[4])["class"] and "is-cut" not in self.drawn(self.bars("mixed")[3])["class"]

    def fetched(self):
        """The link under a file that is not here, or not whole: /hf with its repository and its quant ticked, called by what it does. The keyboard
        skips it in a new build, whose card has the same press for the file looked at; in a saved one it is the only way."""
        ways = {("mixed", 0): ("Скачать UD-IQ1_S: откроет /hf с отмеченным файлом", "UD-IQ1_S"), ("parts", 0): ("Докачать Q6_K: откроет /hf с отмеченным файлом", "Q6_K"),
                ("broken", 0): ("Скачать заново Q6_K: откроет /hf с отмеченным файлом", "Q6_K")}
        for (scene, at), (words, quant) in ways.items():
            link, = self.mark(self.bars(scene)[at]).tags("a")
            assert link.name == words == link["title"] and link.says == "⟦download⟧", link
            assert link["href"] == f"/hf?repo=acme%2FZeta-GGUF&file=Zeta-{quant}.gguf&pick={quant}" and link["tabindex"] == "-1" and "data-launch-catalog" in link.attrs, link.attrs
            assert "target" not in link.attrs, "it opens in this tab"
        assert not self.rows["homeless"].tags("a"), "a file of no repository is fetched nowhere"
        assert [("tabindex" in link.attrs) for link in self.rows["saved"].tags("a")] == [False, False, False], "a saved build's are the keyboard's too"

    def shown(self):
        """The one picked, or looked at, says so; the others do not."""
        for scene, want in (("mixed", []), ("picked", ["Q4_K_M"]), ("viewed", ["Q8_0"])):
            assert [bar.tags("b")[0].says for bar in self.bars(scene) if bar["aria-pressed"] == "true"] == want == [bar.tags("b")[0].says for bar in self.bars(scene) if "is-on" in bar["class"].split()], scene
            assert all(bar["aria-pressed"] in ("true", "false") for bar in self.bars(scene))

    def saved(self):
        """A saved build's bars are seen, not pressed; its own says so under it and to a screen reader — also where the library has no such file, and
        where its machine starts it from a copy of its own."""
        bars = self.bars("saved")
        assert all(bar.tag == "span" and bar["role"] == "img" and not self.press(bar) and "aria-pressed" not in bar.attrs for bar in bars)
        assert [(bar["aria-current"], "эта сборка" in self.mark(bar).says) for bar in bars] == [("", False), ("true", True), ("", False), ("", False), ("", False)], bars
        gone = next(bar for bar in self.bars("savedGone") if bar["aria-current"])
        assert gone.tags("b")[0].says == "Q8_0" and {"is-own", "is-absent"} <= set(gone["class"].split()) and self.mark(gone).says == "эта сборка", gone
        assert self.mark(self.bars("savedCopy")[0]).says == "⟦done⟧ эта сборка", self.mark(self.bars("savedCopy")[0])
        view = self.rows["saved"].one("launch-quant-viewport")
        assert view["tabindex"] == "0" and view.name == "Квант", "with nothing to press in it the row itself takes the keyboard"
        assert not self.rows["mixed"].all("launch-quant-viewport"), "negative: a row of presses is no stop of its own"

    def frame(self):
        """The arrows are called by where they lead; the lines say their cards; the chart reads left to right in every language."""
        for scene in ("mixed", "saved"):
            row = self.rows[scene].one("launch-quant-row")
            assert [arrow.name for arrow in row.all("launch-quant-arrow")] == ["листать к худшим", "листать к лучшим"] and row["dir"] == "ltr", row
        # The larger card sets the scale above the clipped BF16 bar's neighbour, with room for the label and the chart margin.
        heights = [line["style"] for line in self.rows["mixed"].all("launch-quant-line")]
        assert heights == ["bottom:65.5%", "bottom:86.8%"], heights
        assert [line.says for line in self.rows["mixed"].all("launch-quant-line")] == ["RTX 3090 · 24,0 ГиБ", "RTX 5090 · 31,8 ГиБ"], self.rows["mixed"].all("launch-quant-line")
        assert [line["title"] for line in self.rows["mixed"].all("launch-quant-line")] == ["RTX 3090 · 24,0\u00a0ГиБ", "RTX 5090 · 31,8\u00a0ГиБ"], "words with no room are in the hover"

    def markup(self):
        """A file's name and a card's are words, never markup."""
        assert not self.rows["markup"].tags("i") and not self.rows["markup"].tags("u"), self.got["html"]["markup"]
        assert [(bar.says, bar.name.split(" · ")[-1]) for bar in self.bars("markup")] == [("<i> Q8_0 4,0", "<i>.gguf"), ("<u> Q8_0 4,0", "<u>.gguf")], self.bars("markup")
        assert self.rows["markup"].one("launch-quant-line").says == "<b> · 24,0 ГиБ, выше графика", self.got["html"]["markup"]

    def languages(self):
        """Every word is there in six languages, no key among them, and a size has the language's own decimal sign."""
        for code, (many, few) in self.got["langs"].items():
            row, comma = Tree.of(many), code in ("es", "de", "ru")
            said = " ".join([row.says, *(one["title"] for one in row.walk())])
            assert not re.search(r"\bquant[A-Z]\w+|\{\w+\}", said), (code, said)
            sizes = {bar.says.split()[-1] for bar in row.all("machine-build-card")}
            assert ({"17,3", "20,3"} if comma else {"17.3", "20.3"}) <= sizes, (code, sizes)
            assert Tree.of(few).one("launch-quant-line").says.startswith("RTX 3090 · 24"), (code, few)

    def opens(self):
        """The row opens on the file picked, in its middle, else on the first one here; an arrow at its end is shut; a row that is whole has none."""
        assert self.got["opens"] == {"picked": [20 * 54 - 243, False, False, False], "first": [12 * 54 - 243, False, False, False], "none": [0, True, False, False],
                                     "last": [30 * 54 - 540, False, True, False], "short": [0, True, True, True]}, self.got["opens"]

    def room(self):
        """What the rest of the step takes is measured as it is drawn, a part of a pixel as a whole one: a number written for one language is short in another."""
        assert self.got["room"] == {"--quant-beside": "203px"}, self.got["room"]

    def again(self):
        """Drawn again, the row keeps what the person has: the bar under the mouse, the one with the keyboard, the ones in sight. Nobody touched it: it
        opens by its rule in the longer row. A bar the new row has not is no place to keep; another build's row is another row."""
        got = self.got["again"]
        assert got["fromTile"] == got["answered"][1], ("the engine tile does not hold a bar", got["fromTile"])
        assert got["still"] == got["answered"], ("the row appeared under a resting pointer", got)
        assert got["answered"][1] == got["tapped"][1] == 140 + 243, ("the first one here stands in the middle again; a finger that has gone holds nothing", got)
        for name in ("under", "keyboard", "moved", "untold", "without"):
            before, now, _ = got[name]
            assert before == now, (name, "it stays where it was on the screen", got[name])
        assert got["pressed"][0] == got["pressed"][1], ("a press in the row does not turn it", got["pressed"])
        assert got["gone"][2] == 0 and got["another"][2] == 12 * 54 - 243, got
        assert self.got["resized"] == [20 * 54 - 243, 300] and self.got["left"] is None, (self.got["resized"], self.got["left"])

    def window(self):
        """The place is one in the window: the arrows that come with the hub's files move the row's edge, and the bar under the mouse stays under it, though it is narrower now. Once a row was held so, it is
        the person's. A file fetched since keeps its bar's place."""
        assert self.got["edge"] == {"arrows": [True, False], "under": [True, True], "after": 0}, self.got["edge"]
        assert self.got["fetched"][0] == self.got["fetched"][1], self.got["fetched"]

    def hand(self):
        """The bars have gone to other places: for half a second a press by hand is taken only on what stood at that point before — a mouse's, a finger's, one begun before; neither a carry nor the
        link under a bar begins, also where the same file's bar ends higher now; no arrow turns the row. The keyboard's press is taken at once."""
        got = self.got["hand"]
        taken, refused = [True, True, True, 0], [False, False, False, 0]
        assert got["scrolled"] == got["beforeScrollEvent"] == taken, got
        kept = ("automatic", "atOnce", "just", "heardLate", "finger", "link", "links", "long")
        assert {name: got[name] for name in kept} == dict.fromkeys(kept, refused), got
        assert {name: got[name] for name in ("late", "same", "nobody", "lower")} == dict.fromkeys(("late", "same", "nobody", "lower"), taken), got
        assert got["keyboard"] is True and got["begunBefore"] is False and got["twice"] == [False, True] and got["arrows"] == {"came": 0, "stood": 1}, got

    def turns(self):
        """The wheel turns the row while it can, and is the page's otherwise; an arrow key turns it by 160 px, an arrow by what is seen less three
        bars; nothing slides where motion is reduced."""
        assert self.got["wheel"] == {"on": [160, True], "back": [40, True], "end": [1080, False], "start": [0, False], "whole": [0, False], "sideways": [100, False]}, self.got["wheel"]
        assert self.got["keys"] == {"right": [360, True, [[160, "smooth"]]], "left": [40, True, [[-160, "smooth"]]], "other": [200, False, []], "browser": [200, False, []]}, self.got["keys"]
        assert self.got["arrows"] == {"better": [[370, "smooth"]], "worse": [[-370, "smooth"]], "off": []}, self.got["arrows"]
        assert self.got["calm"] == [[[370, "auto"]], [[160, "auto"]]], self.got["calm"]


def drawn():
    node = find_node()
    if node is None:
        return None
    path = ROOT / "scripts" / ".probe_quant_bars.tmp.mjs"
    path.write_text(PROBE, encoding="utf-8")
    try:
        done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path), capture_output=True, text=True, cwd=ROOT, timeout=120,
                              env={**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "", "TZ": "UTC"})
    finally:
        path.unlink(missing_ok=True)
    if done.returncode:
        raise SystemExit(done.stdout[-2000:] + done.stderr[-4000:])
    return json.loads(done.stdout)


def main():
    got = drawn()
    if got is None:
        print("quant bars: SKIPPED — no node")
        return 0
    bars, failed = Bars(got), []
    for name in ("said", "unknown", "grades", "states", "fetched", "shown", "saved", "frame", "markup", "languages", "opens", "room", "again", "window", "hand", "turns"):
        try:
            getattr(bars, name)()
            print(f"  ok   {name}")
        except AssertionError as problem:
            failed.append(name)
            print(f"  FAIL {name}: {str(problem)[:1500]}")
    print(f"quant bars: {'FAILED — ' + ', '.join(failed) if failed else 'OK — each file says what it is, where it is and what a press does'}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
