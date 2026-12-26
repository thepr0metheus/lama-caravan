// /system: how Caravan itself is (#768, the owner's choice «1 · Строки»). Seven rows, one under another: a dot, a name, a state in one line, the one thing to do with it. A press
// opens a row where it stands. The six tabs of before, the four figures over them and the version under them are gone: what they said is in the rows (docs/frontend.md).
//
// The page reads what the rows stand on, draws them and hears every press. It has one painter: whatever moved — an answer, a press, the language — the rows are written over
// themselves where they stand (InPlace), so an opened row, the keyboard, a field being typed in and what is marked in it outlive the drawing.
import { BOARD_CLOCK } from "./board-clock.js";
import { appConfirm, settleAppConfirm } from "./dialogs.js";
import { initDialogLlamas } from "./dialog-llamas.js";
import { HeaderFit } from "./header-fit.js";
import { HeaderMachines } from "./header-machines.js";
import { applyLanguage, applyTheme, initLanguage, onLangChange, setupLangSelect, t } from "./i18n.js";
import { InPlace } from "./in-place.js";
import { setState, ui } from "./state.js";
import { SystemAgents } from "./system-agents.js";
import { SystemCaravan } from "./system-caravan.js";
import { SystemDisk } from "./system-disk.js";
import { SystemDriver } from "./system-driver.js";
import { SystemPeople } from "./system-people.js";
import { Reading } from "./system-reading.js";
import { SystemScouts } from "./system-scouts.js";
import { SystemSettingsFile } from "./system-settings-file.js";
import { UnreadSettings } from "./unread-settings.js";
import { $, api, fillVersionChipFromHealth, markPageState, toast } from "./utils.js";
import { VersionChip } from "./version-chip.js";

/** Which row an address opens: the row's own name, and the names of the tabs of before, which the main board and a person's bookmarks still say. */
export class SystemAddress {
  static BEFORE = { controller: "caravan", diag: "caravan", security: "people" };

  /** The row the address names among `rows`; "" for an address that names none — `#vllm`, the tab that went to /engines, is one. */
  static row(hash, rows) {
    const word = String(hash || "").replace(/^#/, ""), id = Object.hasOwn(SystemAddress.BEFORE, word) ? SystemAddress.BEFORE[word] : word;
    return rows.includes(id) ? id : "";
  }
}

/** The keyboard over the drawings of the rows. What is the same in two drawings is the same element (in-place.js), and the keyboard stays on it. Two drawings take it away: one
 *  without the control it was on, and one that bars the control while its change is on its way — the browser lets go of a barred one a moment later. A mouse leaves the keyboard on
 *  what it pressed, so nothing here moves the page: it would jump under the hand. */
class RowsKeyboard {
  constructor(page) { this.page = page; this.barred = null; }

  /** What the keyboard is on; null while it is on nothing. */
  get on() { const { activeElement, body } = this.page.doc; return activeElement && activeElement !== body ? activeElement : null; }

  /** Before a drawing: the control of a row the keyboard is on, or waits for, and which row that is. */
  take() {
    const control = this.on || this.barred;
    return { control, row: control?.closest?.("[data-sys-row]")?.getAttribute("data-sys-row") || "" };
  }

  /** After it: the keyboard waits for a control that is barred, and is on the others as it was. The control is no more — it is on the one the row names in its place, or on the
   *  name of the row. */
  give({ control, row }) {
    this.barred = row && control.isConnected && control.disabled ? control : null;
    if (!row || this.barred || this.on) return;
    for (const one of [control, this.page.row(row).heir(control), this.page.toggleOf(row)]) if (!this.on) one?.focus({ preventScroll: true });
  }
}

export class SystemPage {
  /** How often what moves by itself is read again, ms: the figures of the page of before turned at the same beat. A page nobody looks at asks nothing. */
  static BEAT = 30_000;

  constructor(doc, get = api) {
    Object.assign(this, { doc, get, open: new Set(), going: new Map() });
    this.me = new Reading(() => this.whoLooks());
    this.controller = new Reading(() => this.get("/api/controller-info"));
    this.state = new Reading(() => this.settings());
    this.topology = new Reading(() => this.picture());
    this.releases = new Reading(() => this.scoutReleases());
    this.files = new Reading(() => this.get("/api/models/unused"));
    this.rows = [SystemCaravan, SystemScouts, SystemDisk, SystemDriver, SystemPeople, SystemAgents, SystemSettingsFile].map((Row) => new Row(this));
    this.keyboard = new RowsKeyboard(this);
  }

  // ── what the rows stand on
  /** The role of who looks; "" while it is not known, and nothing is changed by who is not known. */
  get role() { return this.me.value?.role ?? ""; }
  admin() { return this.role === "admin"; }

  /** Which files of the settings the caravan has not read, by the last answers that say it: a question that was refused tells nothing new, neither that they read nor that they do
   *  not. */
  get unreadSettings() { return new UnreadSettings(this.files.value, this.topology.value); }

  /** The controller. The same change asked for again before it is answered is one change: a button pressed twice does its work once, and either press hears how it went. */
  call(path, options) {
    if (!options) return this.get(path);
    const change = JSON.stringify([path, options]);
    if (!this.going.has(change)) this.going.set(change, this.get(path, options).finally(() => this.going.delete(change)));
    return this.going.get(change);
  }

  say(words) { toast(words); }
  /** A question over the page. It takes the keyboard, and with the answer gives it back to the control it was asked from. */
  ask(question, options) { return appConfirm(question, { ...options, from: this.keyboard.on }); }

  /** Hands `text` to the browser as a file: the person decides where it lives, and it is on the machine they sit at. */
  save(name, text) {
    const view = this.doc.defaultView, url = view.URL.createObjectURL(new view.Blob([text], { type: "application/json" })), link = Object.assign(this.doc.createElement("a"), { href: url, download: name });
    this.doc.body.append(link); link.click(); link.remove();
    view.setTimeout(() => view.URL.revokeObjectURL(url), 5000);
  }

  /** The controller's settings. The board's own words for an assembly (cell-name.js) read them from the page's state, as on the board. */
  async settings() {
    const said = await this.get("/api/state");
    setState(said);
    return said;
  }

  /** The board's picture, and the controller's clock with it: a machine's silence is counted by that one. */
  async picture() {
    const picture = await this.get("/api/topology");
    BOARD_CLOCK.hear(picture.time);
    return picture;
  }

  /** What the controller's release says of each machine that answers. A machine it says nothing of is left out: its scout is not called old for that. */
  async scoutReleases() {
    const machines = (this.topology.value?.nodes || []).filter((one) => one.role === "host" && one.online);
    const said = await Promise.all(machines.map(async ({ id }) => [id, await this.get(`/api/fleet/scout-release?hostId=${encodeURIComponent(id)}`).catch(() => null)]));
    return Object.fromEntries(said.filter(([, one]) => one !== null));
  }

  /** Who looks: a caravan without accounts has one administrator, whoever opens it; an account of a role this page has no name for may only look. */
  async whoLooks() {
    const me = await this.get("/api/auth/me"), role = !me.enabled ? "admin" : me.authenticated ? me.role : "";
    const chip = this.doc.getElementById("userChip");
    if (chip) { chip.hidden = !me.authenticated; this.doc.getElementById("userChipName").textContent = `${me.user || ""}${role === "viewer" ? t("userViewerSuffix") : ""}`; }
    return { role };
  }

  /** Everything asked once more, each drawn as it comes: a slow answer holds nothing but its own row. What an account may do is asked first, every time: the controls of the page and
   *  what its rows ask stand on it, and a person whose role was changed elsewhere looks at a page that stays open. `beat`: by the clock, and not after a change (`Reading.due`). */
  async read({ beat = false } = {}) {
    const rows = this.rows.filter((row) => row.readings.every((one) => one.due(beat))), drawn = async (one) => { if (one.due(beat)) await one.again(); this.paint(); };
    await drawn(this.me);
    await Promise.all([drawn(this.controller), drawn(this.files), drawn(this.state), drawn(this.topology).then(() => drawn(this.releases)), ...rows.map((row) => row.read({ beat }))]);
  }

  async load() {
    this.toAddress();
    this.paint();
    await this.read();
    this.bring();
  }

  // ── the drawing
  html() { return `<div class="sys-rows">${this.rows.map((row) => row.html(this.open.has(row.id))).join("")}</div>`; }

  paint() {
    const home = this.doc.getElementById("systemRows");
    if (!home) return;
    const held = this.keyboard.take();
    if (home.firstElementChild) InPlace.write(home.firstElementChild, this.html()); else home.innerHTML = this.html();
    // What a box or a choice shows is its own state and not its markup: it is told what the drawing says.
    home.querySelectorAll("[data-sys-checked]").forEach((one) => { one.checked = one.getAttribute("data-sys-checked") === "true"; });
    this.keyboard.give(held);
    this.rows.forEach((row) => row.painted());
    // The version in the header is the one the rows were read from: a release comes while the page stands open.
    if (this.state.value) VersionChip.show(this.doc.getElementById("projectGitBranch"));
  }

  row(id) { return this.rows.find((one) => one.id === id) || null; }

  toggleOf(id) { return this.doc.querySelector(`[data-t="system-row-toggle"][data-t-id="${id}"]`); }

  // ── which rows are open
  /** Opens a row that is shut, and tells it: what it asks only for who looks into it, it asks now. */
  unfold(id) {
    if (this.open.has(id)) return;
    this.open.add(id);
    this.row(id).opened();
  }

  toggle(id) {
    const open = !this.open.has(id);
    if (open) this.unfold(id); else this.open.delete(id);
    this.toHistory(open ? id : [...this.open].at(-1) || "");
    this.paint();
  }

  /** The address says the row opened last, so that a page loaded again, or sent to somebody, opens at it. */
  toHistory(id) {
    const { history, location } = this.doc.defaultView;
    history.replaceState(null, "", id ? `#${id}` : `${location.pathname}${location.search}`);
  }

  /** Opens the row the address names. */
  toAddress() {
    this.asked = SystemAddress.row(this.doc.defaultView.location.hash, this.rows.map((row) => row.id));
    if (this.asked) this.unfold(this.asked);
  }

  /** Brings the row the address named to the top of the window, once it stands as high as it will. */
  bring() {
    if (this.asked) this.toggleOf(this.asked)?.closest("[data-sys-row]").scrollIntoView({ block: "start" });
    this.asked = "";
  }

  // ── what a person does
  /** The row an element of the page stands in. */
  rowOf(el) { return this.row(el?.closest?.("[data-sys-row]")?.getAttribute("data-sys-row")); }

  pressed(target) {
    const row = this.rowOf(target);
    if (!row) return;
    const control = target.closest("[data-sys-act]");
    if (control) {
      const act = control.getAttribute("data-sys-act");
      if (act === "toggle") this.toggle(row.id); else { row.refused = ""; row.pressed(act, control.getAttribute("data-sys-id") || "", control); }
    } else if (target.closest("[data-sys-line]") && !this.marked()) this.toggle(row.id);
  }

  /** A field of a row that changed: which one it is, and what it is on. */
  changed(target) {
    const field = target.closest?.("[data-sys-change]");
    if (field) this.rowOf(field)?.changed(field.getAttribute("data-sys-change"), field.getAttribute("data-sys-id") || "", field);
  }

  /** The same while it is being typed in. */
  typed(target) {
    const field = target.closest?.("[data-sys-type]");
    if (field) this.rowOf(field)?.typed(field.getAttribute("data-sys-type"), field);
  }

  /** A form of a row that was sent: which one it is, and what stands in its fields by their names. */
  sent(form) {
    void this.rowOf(form)?.sent(form.getAttribute("data-sys-form"), Object.fromEntries([...form.querySelectorAll("[name]")].map((field) => [field.getAttribute("name"), field.value])));
  }

  /** Whether a person has just marked some words: letting the mouse go is no press then. */
  marked() { return !!String(this.doc.getSelection?.() || ""); }

  userMenu(target) {
    const menu = this.doc.getElementById("userMenu"), button = this.doc.getElementById("userChipBtn");
    if (!menu) return;
    menu.hidden = target.closest("#userChipBtn") ? !menu.hidden : target.closest("#userChip") ? menu.hidden : true;
    button?.setAttribute("aria-expanded", String(!menu.hidden));
    if (target.closest("#userMenuLogout")) this.get("/api/auth/logout", { method: "POST", body: {} }).finally(() => { this.doc.defaultView.location.href = "/login"; });
  }

  bind() {
    const view = this.doc.defaultView;
    onLangChange(() => this.paint());
    this.doc.addEventListener("click", ({ target }) => { this.userMenu(target); this.pressed(target); });
    this.doc.addEventListener("change", ({ target }) => this.changed(target));
    this.doc.addEventListener("input", ({ target }) => this.typed(target));
    this.doc.addEventListener("submit", (event) => { if (!event.target.closest?.("[data-sys-form]")) return; event.preventDefault(); this.sent(event.target); });
    const beat = () => { if (!this.doc.hidden) void this.read({ beat: true }); };
    this.doc.addEventListener("visibilitychange", beat);
    view.addEventListener("hashchange", () => { this.toAddress(); this.paint(); this.bring(); });
    view.setInterval(beat, SystemPage.BEAT);
  }

  /** What the page is, for who waits for it: ready with one row read at the least, else the first refusal. */
  get standing() {
    const all = [this.controller, this.state, this.topology];
    return all.some((one) => one.known) ? ["ready", ""] : ["error", all.find((one) => one.failed)?.words || ""];
  }
}

// Entry point only; all page state belongs to SystemPage, so a second page or a test has its own.
document.addEventListener("DOMContentLoaded", async () => {
  await initLanguage(); applyTheme(); applyLanguage(); setupLangSelect(); fillVersionChipFromHealth(); initDialogLlamas();
  const page = new SystemPage(document); page.bind();
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  $("confirmCancel").addEventListener("click", () => settleAppConfirm(false));
  $("confirmDelete").addEventListener("click", () => { if (ui.pendingConfirm) ui.pendingConfirm(); });
  $("confirmOverlay").addEventListener("click", (e) => { if (e.target.id === "confirmOverlay") settleAppConfirm(false); });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !$("confirmOverlay").hidden) settleAppConfirm(false); });
  await page.load(); markPageState(...page.standing);
});
