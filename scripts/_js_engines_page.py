"""The page /engines drawn over a made-up caravan: what the pins of the table of engine IDs, of the strip over it and of their windows stand on (issue #760).

The real page (static/js/engines-page.js) runs in Node with the real modules, over what the controller answers (_js_engine_moves.mjs MadeUpCaravan). A pin
presses what the page drew and reads what a person sees, in Russian unless it says otherwise. The strip is read by test_js_engine_moves.py, its windows by
test_js_engine_move_windows.py, the table by test_js_engine_ids_table.py, an opened row and its windows by test_js_engine_row.py.

`PREAMBLE` is the JS that _js_pins.py puts before the pins. A module of one string and not a class: it keeps no state and decides nothing.
"""

PREAMBLE = r"""
import "./_js_globals.mjs";
import { Page, seen } from "./_js_dom.mjs";
import { MadeUpCaravan, ENGINES, ROWS } from "./_js_engine_moves.mjs";
import { pathToFileURL } from "node:url";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const I = await j("i18n.js");
const { EnginesPage } = await j("engines-page.js");
await I.setLang("ru");
// What a person is asked by the page's own confirm, and what they answer. test_js_engine_row.py has the dialogs served by this; the others ask nothing there.
const ASKED = [];
globalThis.__stubReturns = { "dialogs.appConfirm": async (question, { confirmLabel }) => { ASKED.push([question, confirmLabel]); return ASKED.agrees; } };
const TOAST = globalThis.__fields = { toast: { textContent: "", classList: { add() {}, remove() {} }, setAttribute() {} } };
const reset = () => { ASKED.length = 0; ASKED.agrees = true; TOAST.toast.textContent = ""; };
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
    // The page stays as it was drawn in `lang`, and the rest of the pin speaks Russian.
    if (lang) { I.onLangChange(() => {}); await I.setLang("ru"); }
    await settle();
    return visit;
  }
  // `search`: what the address of the page asks.
  constructor(caravan, search = "") {
    this.caravan = caravan;
    this.doc = new Page('<div id="enginesIds"></div><div id="enginesEndings"></div>');
    this.doc.defaultView = { location: { search }, addEventListener() {} };
    // The board's handlers, which the page uses, ask by the page's one `api`: it is the same caravan that answers.
    globalThis.fetch = async (path, { method, body } = {}) => {
      const answer = (said, status) => new Response(JSON.stringify(said), { status, headers: { "content-type": "application/json" } });
      try { return answer(await caravan.call(path, { method, body: body && JSON.parse(body) }), 200); } catch (error) { if (!error.data) throw error; return answer(error.data, error.status); }
    };
    this.page = new EnginesPage(this.doc, caravan.call);
    this.page.moves.clock = this.clock = new Clock();
    // How long the table waits for the strip: it runs out when a pin says so (`late`).
    this.page.ids.clock = this.patience = new Clock();
    this.page.bind();
  }
  get calls() { return this.caravan.calls.filter(([method]) => method !== "GET").map(([, path, body]) => [path.replace("/api/", ""), Visit.told(body)]); }
  // What was asked, with the key the page draws for a row that is not made yet read as «r-new».
  static told(body) { return body && !body.number && /^r-[0-9a-f]{16}$/.test(body.rowId) ? { ...body, rowId: "r-new" } : body; }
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
    const builds = caravan.preview({ engine, to: target }).builds.filter((b) => !b.lost.length && !b.same && !b.refused && (!only || only.includes(b.name))).map((b) => ({ cellId: b.cellId, rowId: b.from.rowId, lost: [], woken: b.woken.map((one) => one.alias), same: null }));
    caravan.move({ engine, to: target, newest: ages.newest.version, builds });
    return this.again();
  }
  async again() { await this.page.ids.load(); await settle(); return this; }
  // The strip's answer has been waited for long enough: the table is drawn without it.
  late() { return this.patience.tick(); }
  // What stands in the strip's place while nothing is known of it, and the height kept for it there; null where none is.
  get place() { const el = this.doc.querySelector("[data-engine-moves]"); return el && [el.querySelectorAll('[data-t="engine-moves-reading"]').map((p) => seen(p)), el.getAttribute("style")]; }
  // The strip has read the caravan again, and the list of IDs behind it is still on its way: nothing is drawn by the new answer yet. The rest comes when what is given back is called.
  async half() { const rest = this.hold("engine-ids", this.page.ids); void this.page.moves.renew(); await settle(); return rest; }
  // How many builds the table under the strip counts on an engine ID.
  counts(number) { return seen(this.doc.hit(`[data-t="engine-ids-row"][data-t-id="${number}"]`).hit('[data-t="engine-ids-assemblies"]')); }

  // ── the table of engine IDs
  row(number) { return this.doc.hit(`[data-t="engine-ids-row"][data-t-id="${number}"]`); }
  // Every row there: its number and name, its engine, its version with the marks beside it, how many assemblies, how many commands, the machines without the version.
  get table() { return this.doc.querySelectorAll('[data-t="engine-ids-row"]').map((row) => row.hit(".engine-ids-line").querySelectorAll('[role="cell"]').slice(1, 7).map((cell) => seen(cell))); }
  get numbers() { return this.doc.querySelectorAll('[data-t="engine-ids-row"]').map((row) => row.getAttribute("data-t-id")); }
  get opened() { return this.doc.querySelectorAll('[data-t="engine-ids-row"][data-t-state="open"]').map((row) => row.getAttribute("data-t-id")); }
  get count() { return seen(this.doc.hit('[data-t="engine-ids-count"]')); }
  get note() { const el = this.doc.querySelector('[data-t="engine-ids-note"]'); return el && [el.getAttribute("data-t-state"), seen(el)]; }
  // The piece of the note the search found under a row; null where the row was found by itself.
  hit(number) { const el = this.row(number).querySelector('[data-t="engine-ids-hit"]'); return el && el.childNodes.map((one) => (one.tag === "mark" ? `[${one.textContent}]` : one.tag === "br" ? " / " : one.textContent)).join(""); }
  // A press in the table, as a person does it: on a button of a row, on its line, on what stands in the head.
  async pressed(selector) {
    const el = this.doc.hit(selector);
    if (el.disabled) throw new Error(`${selector} is shut`);
    if (el.tag === "button") el.focus();
    this.doc.fire("click", { target: el }); await settle(); return this;
  }
  act(act, number) { return this.pressed(`button[data-engine-ids-act="${act}"][data-engine-ids-id="${number}"]`); }
  acts(number) { return this.row(number).hit(".engine-ids-acts").querySelectorAll("button").map((one) => seen(one)); }
  unfold(number) { return this.act("toggle", number); }
  async seek(words) { this.doc.type("[data-engine-ids-find]", words); await settle(); return this; }
  // The machines are read, as the page does it once it is loaded; `beat` is their next reading.
  async machines() { await this.page.machines.load(); this.page.machines.stop(); await settle(); return this; }
  async beat() { await this.page.machines.read(); this.page.machines.sync(); await settle(); return this; }
  // The parts of an opened row, in their order, and what one of them says.
  parts(number) { return this.row(number).querySelectorAll('[data-t="engine-row-part"]').map((part) => part.getAttribute("data-t-id")); }
  part(number, id) { const el = this.row(number).querySelector(`[data-t="engine-row-part"][data-t-id="${id}"]`); return el && seen(el); }

  foot(number) { const el = this.row(number).querySelector('[data-t="engine-row-foot"]'); return el && seen(el); }
  link(number, hook) { const el = this.row(number).querySelector(`[data-t="${hook}"]`); return el && [seen(el), el.getAttribute("href")]; }
  // The versions in an opened row: each with «>» where the row stands on it, its engine IDs, its builds, the size of its folder, its button, and what is said under it.
  versions(number) {
    return this.row(number).querySelectorAll('[data-t="engine-version"]').map((el) => { const button = el.querySelector("button");
      return [(el.classes.includes("is-me") ? "> " : "") + seen(el.hit("code")), ...["ids", "builds", "size"].map((part) => seen(el.hit(`.engine-version-${part}`))), button && seen(button) + (button.disabled ? " (выкл)" : ""),
        ...el.querySelectorAll(".engine-version-why").map((why) => seen(why))]; });
  }
  // What is said under the versions of a row.
  under(number) { return this.row(number).querySelectorAll('[data-t="engine-versions-said"]').map((el) => seen(el)); }
  // «Delete version…» in the row of `number`, pressed.
  drop(number, version) { return this.pressed(`button[data-engine-ids-act="version"][data-engine-ids-id="${number}"][data-engine-ids-version="${version}"]`); }

  // ── the note on an engine that stands by its name: the name and the lines of the note; null where none is
  get tip() {
    const all = this.doc.querySelectorAll('[data-t="engine-tip"]');
    if (all.length > 1) throw new Error("two notes stand at once");
    return all[0] ? [seen(all[0].hit("b")), ...all[0].querySelectorAll("p").map((line) => seen(line))] : null;
  }
  name(number) { return this.row(number).hit("[data-engine-tip]"); }
  arrow(number) { return this.row(number).hit('button[data-engine-ids-act="toggle"]'); }
  // The mouse comes to `target`. A finger comes with a press.
  over(target) { this.doc.fire("pointerover", { target }); return this.tip; }
  finger(target) { this.over(target); this.doc.fire("pointerdown", { target }); return this.tip; }
  // The keyboard comes to `target`, as Tab brings it.
  tab(target) { this.doc.keys = true; target.focus(); return this.tip; }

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
  // Why the version the window moves to takes no build by now.
  get gone() { const el = this.win.querySelector('[data-t="engine-move-gone"]'); return el && seen(el); }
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
  // ── the windows of an engine ID: its number and name, its launch, the engine and the version it stands on, its agent's commands
  // The paragraphs of the window, and `value` chosen or typed in the control `hook` names.
  get paragraphs() { return this.win.hit("[data-win-body]").querySelectorAll("p").map((p) => seen(p)); }
  async pick(hook, value) { const field = this.win.hit(`[data-t="${hook}"]`); field.value = value; this.doc.fire("change", { target: field }); await settle(); return this; }
  async write(hook, words) { this.doc.type(`[data-t="${hook}"]`, words); await settle(); return this; }
  // The next answer of the caravan to `path`, asked by `by`, waits until what is given back is called.
  hold(path, by = this.page.moves) {
    const call = by.call; let let_go; const gate = new Promise((done) => { let_go = done; });
    by.call = async (asked, o) => { if (asked.replace("/api/", "") === path) { by.call = call; await gate; } return call(asked, o); };
    return async () => { let_go(); await settle(); };
  }
}
"""
