"""The page /engines drawn over a made-up caravan: what the pins of the strip over the engine IDs and of its two windows stand on (issue #760).

The real page (static/js/engines-page.js) runs in Node with the real modules, over what the controller answers (_js_engine_moves.mjs MadeUpCaravan). A pin
presses what the page drew and reads what a person sees, in Russian unless it says otherwise. The strip is read by test_js_engine_moves.py, the windows by
test_js_engine_move_windows.py.

`PREAMBLE` is the JS that _js_pins.py puts before the pins. A module of one string and not a class: it keeps no state and decides nothing.
"""

PREAMBLE = r"""
import "./_js_globals.mjs";
import { Page, seen } from "./_js_dom.mjs";
import { MadeUpCaravan, ENGINES } from "./_js_engine_moves.mjs";
import { pathToFileURL } from "node:url";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const I = await j("i18n.js");
const { EnginesPage } = await j("engines-page.js");
await I.setLang("ru");
const reset = () => {};
const settle = async () => { for (let i = 0; i < 30; i++) await new Promise((done) => setImmediate(done)); };

// The clock of the strip, turned by hand: what it is asked to do next, and how soon. Two things asked at once would be two readings for one beat.
class Clock {
  constructor() { this.asked = new Map(); this.count = 0; }
  get next() { if (this.asked.size > 1) throw new Error("the strip asks its clock twice"); return [...this.asked.values()][0] ?? null; }
  setTimeout(fn, ms) { this.asked.set(++this.count, { fn, ms }); return this.count; }
  clearTimeout(id) { this.asked.delete(id); }
  async tick() { const { fn } = this.next; this.asked.clear(); await fn(); await settle(); }
}

// A person on the page: what they press, and what they see of the strip.
class Visit {
  static async open({ before = null, lang = "", ...said } = {}) {
    const visit = new Visit(new MadeUpCaravan(said));
    before?.(visit.caravan);
    if (lang) await I.setLang(lang);
    await visit.page.load();
    if (lang) await I.setLang("ru");
    await settle();
    return visit;
  }
  constructor(caravan) {
    this.caravan = caravan;
    this.doc = new Page('<div id="enginesIds"></div><div id="enginesEndings"></div><div id="enginesRoot"></div>');
    this.page = new EnginesPage(this.doc, caravan.call);
    this.page.moves.clock = this.clock = new Clock();
    this.page.bind();
  }
  get calls() { return this.caravan.calls.filter(([method]) => method !== "GET").map(([, path, body]) => [path.replace("/api/", ""), body]); }
  line(engine) { return this.doc.querySelector(`[data-engine-moves-line="${engine}"]`); }
  static buttons(el) { return el.querySelectorAll(".engine-moves-acts button").map((one) => seen(one) + (one.disabled ? " (выкл)" : "")); }
  // What a line says, its buttons, its colour.
  says(engine) { const el = this.line(engine); return el && [seen(el.hit(".engine-moves-words")), Visit.buttons(el), el.getAttribute("data-t-tone")]; }
  words(engine) { return this.says(engine)?.[0] ?? null; }
  get lines() { return this.doc.querySelectorAll("[data-engine-moves-line]").map((el) => this.says(el.getAttribute("data-engine-moves-line"))); }
  async press(act, engine) {
    const el = this.doc.hit(`[data-engine-moves-act="${act}"][data-engine-moves-engine="${engine}"]`);
    if (el.disabled) throw new Error(`${act} of ${engine} is shut`);
    el.focus(); this.doc.fire("click", { target: el }); await settle(); return this;
  }
  // The engine's older builds — all of them, or those called `only` — moved to its newest version, as the window's main button does it, and the strip read again.
  async moved(engine, to = null, only = null) {
    const { caravan } = this, one = caravan.engines[engine], ages = this.page.moves.of(engine), into = ages.versions.find((v) => v.version === (to || ages.newest.version));
    const [{ number, rowId }] = into.ids, target = { number, rowId, version: into.version };
    const builds = caravan.preview({ engine, to: target }).builds.filter((b) => !b.lost.length && !b.same && !b.refused && (!only || only.includes(b.name))).map((b) => ({ cellId: b.cellId, rowId: b.from.rowId, lost: [], same: null }));
    caravan.move({ engine, to: target, newest: ages.newest.version, builds });
    return this.again();
  }
  async again() { await this.page.ids.load(); await settle(); return this; }
  // The strip has read the caravan again, and the list of IDs behind it is still on its way: nothing is drawn by the new answer yet. The rest comes when what is given back is called.
  async half() { const rest = this.hold("engine-ids", this.page.ids); void this.page.moves.renew(); await settle(); return rest; }
  // How many builds the table under the strip counts on an engine ID.
  counts(number) { return seen(this.doc.hit(`[data-t="engine-ids-row"][data-t-id="${number}"]`).hit('[data-t="engine-ids-assemblies"]')); }

  // ── the window that is open: null where none is
  get win() { return this.doc.querySelector("dialog"); }
  get title() { return this.win && seen(this.win.hit("h2")); }
  // A row: its box — «+» ticked, «-» not, «×» shut —, its name, what stands at its end, and each reason under it.
  static row(el) {
    const box = el.hit("input");
    return [box.disabled ? "×" : box.hasAttribute("checked") ? "+" : "-", ...["name", "side"].map((part) => seen(el.hit(`.engine-ticks-${part}`))), ...el.querySelectorAll(".engine-ticks-why").map((why) => seen(why))];
  }
  get rows() { return this.win.querySelectorAll("li.engine-ticks-row").filter((el) => !el.hidden).map(Visit.row); }
  get all() { const el = this.win.querySelector(".is-all"); return el && Visit.row(el); }
  // The versions to choose from: the chosen one with «>», one that cannot be chosen with «×».
  get choices() { return this.win.querySelectorAll("option").map((el) => (el.hasAttribute("selected") ? "> " : el.disabled ? "× " : "") + seen(el)); }
  // The notes under the list; a warning begins with «!».
  get notes() { return this.win.querySelectorAll('[data-t="engine-ticks-note"]').map((el) => (el.classes.includes("is-warn") ? "! " : "") + seen(el)); }
  get refusal() { const el = this.win.querySelector('[data-t="engine-ticks-refusal"]'); return el && seen(el); }
  get deed() { const el = this.win.hit('[data-engine-ticks="do"]'); return seen(el) + (el.disabled ? " (выкл)" : ""); }
  get at() { const el = this.doc.activeElement; return el.dataset.engineTicks || el.dataset.enginesFocus || (el.hasAttribute("data-win-close") ? "close" : el.tag); }
  async change(key, said) {
    const el = this.win.hit(`[data-engine-ticks="${key}"]`);
    if (el.disabled) throw new Error(`${key} is shut`);
    el.focus(); Object.assign(el, said);
    this.doc.fire("change", { target: el }); await settle(); return this;
  }
  tick(key, on = true) { return this.change(key, { checked: on }); }
  choose(rowId) { return this.change("to", { value: rowId }); }
  find(words) { this.doc.type('[data-engine-ticks="find"]', words); return this; }
  async go() {
    const el = this.win.hit('[data-engine-ticks="do"]');
    if (el.disabled) throw new Error("the main button is shut");
    el.focus(); this.doc.fire("click", { target: el }); await settle(); return this;
  }
  async shut() { this.doc.fire("cancel", { target: this.win }); await settle(); return this; }
  // The next answer of the caravan to `path`, asked by `by`, waits until what is given back is called.
  hold(path, by = this.page.moves) {
    const call = by.call; let let_go; const gate = new Promise((done) => { let_go = done; });
    by.call = async (asked, o) => { if (asked.replace("/api/", "") === path) { by.call = call; await gate; } return call(asked, o); };
    return async () => { let_go(); await settle(); };
  }
}
"""
