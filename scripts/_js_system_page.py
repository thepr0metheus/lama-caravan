"""The page /system drawn over a made-up caravan: what the pins of its rows stand on (issue #768).

The real page (static/js/system-page.js) runs in Node with the real modules, over what the controller answers (_js_system.mjs MadeUpCaravan). A pin
presses what the page drew and reads what a person sees, in Russian unless it says otherwise. The rows are read by the tests named after them
(test_js_system_caravan.py and the others), the table of the dots by test_js_system_dots.py.

`PREAMBLE` is the JS that _js_pins.py puts before the pins. A module of one string and not a class: it keeps no state and decides nothing.
"""

#: How the page says `UNREAD` of the made-up controller, below, and how the file of a list of the board: the caravan reads that one again by itself.
UNREAD_LIST = "Караван не прочёл файл %s: expected value at line 1. Что в нём, не известно, и запрос, которому он нужен, получает отказ. Исправьте файл, и Караван прочтёт его сам, или загрузите настройки из файла на странице «Система»."
UNREAD = "Караван не прочёл файл настроек admin.json: expected value at line 1. Ничего не изменено. Исправьте файл и перезапустите Караван или загрузите настройки из файла на странице «Система»."

PREAMBLE = r"""
import "./_js_globals.mjs";
import { Page, seen as words } from "./_js_dom.mjs";
import { DAY, DRIVER, FILES, HOUR, HOSTS, MadeUpCaravan, MINUTE, NOW } from "./_js_system.mjs";
import { pathToFileURL } from "node:url";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const I = await j("i18n.js");
// What a person reads: `seen` parts the texts of two elements by a space, and a mark that follows a name has none before it.
const seen = (el) => words(el).replace(/ (?=[,.:;)»])/g, "");
// The day of the pins is said and not read: a date of another year is written with its year.
// `CLOCK.ahead`: by how many seconds the computer of who looks runs ahead of the controller, less than none for one that is behind.
const CLOCK = { ahead: 0 };
Date.now = () => (NOW + CLOCK.ahead) * 1000;
const { SystemPage, SystemAddress } = await j("system-page.js"), { BOARD_CLOCK } = await j("board-clock.js");
await I.setLang("ru");
// What the page's own yes-or-no asked, and what a person answers to it. `ASKED.amid`: what goes on elsewhere while the question stands.
const ASKED = [];
const TOAST = globalThis.__fields = { toast: { textContent: "", classList: { add() {}, remove() {} }, setAttribute() {} } };
globalThis.__stubReturns = { "dialogs.appConfirm": async (question, options = {}) => {
  ASKED.push([options.title || "", question, options.confirmLabel || ""]);
  // The question takes the keyboard, and gives it back with the answer to the press it was told it is asked from (dialogs.js, `from`).
  const { doc } = ASKED, held = doc.activeElement;
  doc.holds = null; await ASKED.amid?.();
  if (options.from && options.from === held) held.focus();
  return ASKED.agrees;
} };
// What went to the clipboard. One that is `shut` takes nothing by either way the page has: the browser's own, and a marked field and its command.
const COPIED = [], made = document.createElement;
Object.defineProperty(globalThis, "navigator", { configurable: true, value: { clipboard: { writeText: async (text) => { if (COPIED.shut) throw new Error("denied"); COPIED.push(text); } } } });
Object.assign(document, { createElement: (tag) => ({ ...made(tag), select() {}, remove() {} }), execCommand: () => false }); document.body.appendChild = () => {};
const reset = () => { CLOCK.ahead = BOARD_CLOCK.offset = 0; ASKED.length = 0; COPIED.length = 0; COPIED.shut = false; ASKED.agrees = true; ASKED.amid = null; TOAST.toast.textContent = ""; };
const settle = async () => { for (let i = 0; i < 30; i++) await new Promise((done) => setImmediate(done)); };
const refused = (status, error, more = {}) => ({ ok: false, status, error, ...more });
// What the controller answers to any change, and to who asks for the settings file, while it has not read its settings.
const UNREAD = MadeUpCaravan.unread("admin.json");

// A person on the page: what they press, and what they see of its rows.
class Visit {
  static async open({ hash = "", role = "", lang = "", ahead = 0, before = null } = {}) {
    CLOCK.ahead = ahead;
    const visit = new Visit(new MadeUpCaravan(), hash);
    if (role) visit.caravan.answers["/api/auth/me"].role = role;
    before?.(visit.caravan);
    if (lang) await I.setLang(lang);
    await visit.page.load(); await settle();
    if (lang) { I.onLangChange(() => {}); await I.setLang("ru"); }
    return visit;
  }
  constructor(caravan, hash) {
    this.caravan = caravan;
    this.doc = new Page('<span id="projectGitBranch"></span><div class="user-chip" id="userChip" hidden><button id="userChipBtn" aria-expanded="false"></button><span id="userChipName"></span><div id="userMenu" hidden><button id="userMenuLogout"></button></div></div><div id="systemRows"></div>');
    this.address = hash; this.beats = []; ASKED.doc = this.doc;
    const visit = this;
    this.doc.defaultView = {
      location: { get hash() { return visit.address; }, pathname: "/system", search: "", href: "/system" },
      history: { replaceState(_state, _title, to) { visit.address = to.startsWith("#") ? to : ""; visit.wrote = to; } },
      addEventListener: (type, heard) => { (this.heard ??= {})[type] = heard; },
      setInterval: (fn, ms) => { this.beats.push([fn, ms]); return this.beats.length; }, clearInterval() {}, setTimeout: (fn, ms) => { (this.later ??= []).push([fn, ms]); return this.later.length; }, clearTimeout() {},
    };
    this.page = new SystemPage(this.doc, (path, options) => caravan.call(path, options));
    // A file handed to the browser: its name and its text. How the browser takes it is seen in a real one.
    this.saved = []; this.page.save = (name, text) => { this.saved.push([name, JSON.parse(text)]); };
    // The one door of the caravan's deletions asks by itself, past the page: it is answered by the same caravan.
    globalThis.fetch = async (path, { method = "GET", body } = {}) => {
      try { const said = await caravan.call(path, { method, body }); return { ok: true, status: 200, text: async () => JSON.stringify(said) }; }
      catch (error) { return { ok: false, status: error.status, statusText: error.message, text: async () => JSON.stringify(error.data) }; }
    };
    this.page.bind();
  }
  row(id) { return this.doc.hit(`[data-t="system-row"][data-t-id="${id}"]`); }
  // What the closed row says: the colour of its dot, its state, its button.
  says(id) { const row = this.row(id); return [row.getAttribute("data-t-state"), seen(row.hit(".sys-state")), ...row.hit(".sys-acts").querySelectorAll("button").map((one) => seen(one))]; }
  get rows() { return this.doc.querySelectorAll('[data-t="system-row"]').map((row) => row.getAttribute("data-t-id")); }
  get opened() { return this.doc.querySelectorAll('[data-t="system-row"]').filter((row) => row.classes.includes("is-open")).map((row) => row.getAttribute("data-t-id")); }
  body(id) { return seen(this.row(id).hit(".sys-body")); }
  fact(row, id) { const el = this.row(row).querySelector(`[data-t="system-fact"][data-t-id="${id}"]`); return el && seen(el.hit("dd")); }
  buttons(id) { return this.row(id).hit(".sys-body").querySelectorAll("button").map((one) => seen(one) + (one.disabled ? " (выкл)" : "")); }
  at(hook, id = null) { return this.doc.querySelector(`[data-t="${hook}"]${id === null ? "" : `[data-t-id="${id}"]`}`); }
  // A press as a person does it: the keyboard goes to the control, and the page hears the click.
  async press(selector) {
    const el = typeof selector === "string" ? this.doc.hit(selector) : selector;
    if (el.disabled) throw new Error(`${selector} is shut`);
    if (el.tag === "button") el.focus();
    this.doc.fire("click", { target: el }); await settle(); return this;
  }
  hook(name, id = null) { return this.press(`[data-t="${name}"]${id === null ? "" : `[data-t-id="${id}"]`}`); }
  // A window over the page, and what a person does in it besides a press: a box ticked, a word typed.
  get window() { return this.doc.querySelector("dialog"); }
  async tick(name, id, on = true) { const box = this.at(name, id); box.checked = on; this.doc.fire("change", { target: box }); await settle(); return this; }
  async type(name, words) { this.doc.type(`[data-t="${name}"]`, words); await settle(); return this; }
  // A file chosen on this computer.
  async file(name, field, text) { const box = this.at(field); box.files = [{ name, text: async () => (typeof text === "string" ? text : JSON.stringify(text)) }]; this.doc.fire("change", { target: box }); await settle(); return this; }
  // A form as a person sends it, by itself or by Enter in a field of it: with what stands in its fields.
  async send(name) { this.doc.fire("submit", { target: this.at(name).closest("form"), preventDefault() {} }); await settle(); return this; }
  async unfold(id) { if (!this.opened.includes(id)) await this.hook("system-row-toggle", id); return this; }
  get said() { return TOAST.toast.textContent; }
  // The page's clock turns once. `cut`: what of the caravan answers nothing from now on, everything unless said otherwise; `mend`: it answers again.
  async beat() { await this.beats[0][0](); await settle(); return this; }
  cut(...doors) { this.caravan.refuses = new Proxy({}, { get: (_, door) => (door.startsWith("/") && (!doors.length || doors.includes(door)) ? refused(503, "away") : undefined) }); return this; }
  mend() { this.caravan.refuses = {}; return this; }
  // What the page put off comes now: the first of it, or everything that is due while it lasts.
  async wait() { const [fn, ms] = this.later.shift(); await fn(); await settle(); return ms; }
}
"""
