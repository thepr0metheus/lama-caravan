// /engines — the engines of the caravan (issue #74). Since #760 the page is three blocks, one under another: the caravan's incidents (EnginesIncidents, moved here
// from the machine page on 2026-11-17), the table «Engine IDs» (EngineIdsView, #649), and the endings of one weight file the operator adds (WeightEndings, #722).
// The list of engines and the card that stood under the table are gone: what they said is in the rows of the table, which open. So a row is where an engine is
// named, noted, added to the caravan, started and stopped if it has a server of its own (MachineEngines), and where a version of it is deleted. The page installs
// nothing: an agent does, by the words of the window «Install an engine» (#714).
//
// The page reads what the table stands on — who looks, the catalogue, the controller's state, whose runners tell an engine that stands beside the cells —, gives
// each part its home and hears every press. It has one painter: whatever moved — the list of IDs, the versions, a machine, a person's hand — the table is written
// over itself where it stands (InPlace), so an opened row, the keyboard, the search and a press under the mouse outlive it.
import { appConfirm, settleAppConfirm } from "./dialogs.js";
import { EngineAdding } from "./engine-adding.js";
import { EngineEditWindow } from "./engine-edit-window.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdDetail } from "./engine-id-detail.js";
import { EngineIdChoices } from "./engine-id-form.js";
import { EngineIdLaunchView } from "./engine-id-launch-view.js";
import { EngineIdVersions } from "./engine-id-versions.js";
import { EngineIdWindows } from "./engine-id-windows.js";
import { EngineIds } from "./engine-ids.js";
import { EngineIdsDrag } from "./engine-ids-drag.js";
import { EngineIdsView } from "./engine-ids-view.js";
import { EngineInstalled } from "./engine-installed.js";
import { EngineMoves } from "./engine-moves.js";
import { EngineMovesView } from "./engine-moves-view.js";
import { EngineNote } from "./engine-note.js";
import { EngineTip } from "./engine-tip.js";
import { EngineVersionWindow } from "./engine-version-window.js";
import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { applyLanguage, applyTheme, errorWords, initLanguage, onLangChange, setupLangSelect, t } from "./i18n.js";
import { InPlace } from "./in-place.js";
import { MachineEngines } from "./machine-engines.js";
// After MachineEngines on purpose: the two blocks share the board's module graph, and its circles (charts ↔ polling ↔
// usage-stats ↔ provider-glances) settle in the order the page has always loaded them — incidents first entered the graph
// through a different edge and caught provider-glances' singleton before its READING_LANDED was initialized.
import { EnginesIncidents } from "./engines-incidents.js";
import { PageFocus } from "./page-focus.js";
import { WeightEndings } from "./weight-endings.js";
import { WeightEndingsView } from "./weight-endings-view.js";
import { SignOut } from "./sign-out.js";
import { setState, ui } from "./state.js";
import { bindIncidentsModal } from "./topology-nodes.js";
import { $, api, markPageState, fillVersionChipFromHealth, toast } from "./utils.js";

export class EnginesPage {
  constructor(doc, get = api) {
    this.doc = doc; this.get = get; this.role = ""; this.engines = [];
    /** The engine the address names (`?engine=…`), till the table is there to open its row. */
    this.asked = new URLSearchParams(doc.defaultView?.location?.search || "").get("engine");
    const admin = () => this.role === "admin", paint = () => this.paint(), engine = (id) => this.engine(id), engineName = (id) => EngineGroups.label(this.engine(id));
    this.focus = new PageFocus(doc);
    this.machines = new MachineEngines({ doc, get, admin, paint });
    this.installed = new EngineInstalled({ get, paint, away: () => doc.hidden });
    this.ids = new EngineIds({ call: get, admin, paint, beside: () => this.moves.read() });
    this.moves = new EngineMoves({ call: get, admin, paint, away: () => doc.hidden, changed: () => this.reread() });
    this.idWindows = new EngineIdWindows({ doc, ids: this.ids, choices: new EngineIdChoices({ engines: () => this.engines, named: () => this.ids.rows.map((row) => row.engine), folders: (id) => this.installed.folders(id) }),
                                         installed: this.installed, add: (adding) => this.add(adding) });
    this.movesView = new EngineMovesView(this.moves, { doc, focus: this.focus, ids: this.ids, engineName, paint, openOffers: (number) => this.idWindows.openOffers(number) });
    this.versionWindow = new EngineVersionWindow({ doc, moves: this.moves, ids: this.ids, words: this.movesView.words, closed: (id) => this.landOn(id),
                                                    noted: (id) => EngineNote.isNote(engine(id).note) });
    this.editWindow = new EngineEditWindow({ doc, save: (entry) => this.saveEntry(entry) });
    const detail = new EngineIdDetail({ ids: this.ids, engine, servers: this.machines, launch: new EngineIdLaunchView(this.ids), installed: this.installed,
                                        versions: new EngineIdVersions({ moves: this.moves, installed: this.installed, strip: this.movesView }) });
    this.idsView = new EngineIdsView(this.ids, { engine, detail: (row) => detail.html(row), strip: this.movesView });
    this.idsDrag = new EngineIdsDrag({ doc, ids: this.ids });
    this.tip = new EngineTip({ doc, engine });
    // The caravan's incidents, above the table; none on a page whose shell has no place for them (a test's bare page).
    const incidentsRoot = doc.getElementById("enginesIncidents");
    this.incidents = incidentsRoot ? new EnginesIncidents({ doc, root: incidentsRoot }) : null;
    this.endings = new WeightEndings({ get, admin, paint: () => this.endingsView.paint() });
    this.endingsView = new WeightEndingsView(this.endings, { doc, focus: this.focus });
  }

  /** The row of engine `id` in the catalogue; of one the catalogue does not have, its id alone. */
  engine(id) { return this.engines.find((one) => one.id === id) || { id }; }

  async load() {
    // The block over the table takes its place with the first drawing, its count a dash till the monitor has said: come later, it moved the table under the mouse (#772).
    this.incidents?.sync();
    this.paint();
    try {
      const [me, catalog, controller] = await Promise.all([this.get("/api/auth/me"), this.get("/api/engine-catalog"), this.get("/api/state")]);
      if (!Array.isArray(catalog?.engines)) throw new Error(t("enginesPageUnread"));
      // The registry's rows tell an engine that has a server of its own from the rest: without them its row would say nothing of it.
      if (!Array.isArray(controller?.runners)) throw new Error(t("enginesRunnersUnread"));
      setState(controller);
      this.engines = catalog.engines;
      this.role = !me.enabled ? "admin" : me.authenticated ? me.role : "";
      const chip = this.doc.getElementById("userChip");
      if (chip) { chip.hidden = !me.authenticated; this.doc.getElementById("userChipName").textContent = `${me.user || ""}${this.role === "viewer" ? t("userViewerSuffix") : ""}`; }
      void this.endings.load();
      await this.reread();
    } catch (error) {
      this.ids.fail(errorWords(error)); this.paint();
    }
  }

  /** The list of IDs, with the strip over it, and what the machines have installed: the table is drawn when the first is there, and again with the second and with a
   *  strip that came later. Each says its own failure in the table. */
  async reread() {
    await Promise.all([this.ids.load(), this.installed.load()]);
    this.paint();
  }

  /** The machines and the incidents, once a page: each reads on its own beat and says its own failures. */
  start() {
    this.machines.load();
    this.incidents?.load();
  }

  /** The table written over itself where it stands. The first drawing goes into an empty home. */
  paint() {
    const home = this.doc.getElementById("enginesIds");
    if (!home) return;
    const asked = this.openAsked(), key = this.focus.take(), html = this.idsView.html();
    if (home.firstElementChild) InPlace.write(home.firstElementChild, html); else home.innerHTML = html;
    // What the search field holds is its value and not its markup: a field that stands anew is given what a person typed in the last one.
    const field = home.querySelector("[data-engine-ids-find]");
    if (field && field.value !== this.ids.query) field.value = this.ids.query;
    this.focus.give(key); this.settle(key); this.movesView.settle(key); this.versionWindow.follow(); this.idWindows.follow(); this.tip.follow();
    if (asked) this.arrow(asked.number).closest("[data-engine-id-drop]").scrollIntoView({ block: "start" });
  }

  /** The row of the engine the address names (`EngineIds.rowOf`), opened with the first drawing of the table; null where there is none to open. An engine with no row
   *  is looked for by its name, and the search says that it found nothing. */
  openAsked() {
    if (!this.ids.known || this.asked === null) return null;
    const { asked } = this, row = this.ids.rowOf(asked);
    this.asked = null;
    if (row) this.ids.expanded.add(row.rowId); else this.ids.query = EngineGroups.label(this.engine(asked));
    return row;
  }

  /** The arrow of row `number`; null where the table has no such row. */
  arrow(number) { return this.doc.querySelector(`button[data-engine-ids-act="toggle"][data-engine-ids-id="${CSS.escape(number)}"]`); }

  /** After a drawing that took the control under the keyboard away for good: the arrow of its row, or the one of the block where the row is gone too. */
  settle(key) {
    const [, number] = /^engine-ids-\w+:(\w+)/.exec(key) || [];
    if (!number || !this.focus.lost() || this.doc.querySelector(`[data-engines-focus="${CSS.escape(key)}"]`)) return;
    (this.arrow(number) || this.doc.querySelector('[data-engine-ids-act="fold"]')).focus();
  }

  /** The window that deletes a version went: its button is shut while the version goes, so the keyboard comes to the arrow of the row it was opened from, or to what
   *  the strip says of the engine. */
  landOn(engine) {
    if (!this.focus.lost()) return;
    const arrow = this.arrow(this.openedFrom);
    if (arrow) arrow.focus(); else this.movesView.land(engine);
  }

  // ── a press in the table
  clicked(target) {
    const press = target.closest("[data-engine-ids-act]");
    if (!press) return false;
    const { engineIdsAct: act, engineIdsId: number } = press.dataset;
    if (act === "fold") this.ids.toggleFold();
    else if (act === "toggle") this.ids.toggle(number);
    else if (act === "clear") { this.ids.find(""); this.doc.querySelector("[data-engine-ids-find]").focus(); }
    else this.act(act, number, press.dataset);
    return true;
  }

  /** What only an administrator does, and only an administrator has the buttons of; a window asks before anything is written. */
  act(act, number, { engineIdsVersion: version, engineIdsRev: rev }) {
    const { idWindows: windows } = this, row = this.ids.row(number);
    if (act === "new") windows.openNew();
    else if (act === "install") windows.openInstall();
    else if (act === "offers") void windows.openOffers(number);
    else if (act === "launch") windows.openLaunch(number);
    else if (act === "revert-adapter") void this.ids.inTurn("adapter/revert", () => ({ number, rev: Number(rev) }), { show: true });
    else if (act === "name") windows.openName(number);
    else if (act === "reassign") windows.openReassign(number);
    else if (act === "delete") void windows.openDelete(number);
    else if (act === "edit") this.editWindow.open(this.engine(row.engine));
    else if (act === "add") void this.agree(new EngineAdding(this.engine(row.engine)));
    else if (act === "version") { this.openedFrom = number; void this.versionWindow.open(row.engine, version); }
  }

  /** An entry of the catalogue written: what the person changed of a name, an icon, a note. The caravan keeps the rest, and the word this page calls an engine nobody
   *  named by is not sent as its name (#787). A refusal is thrown: the window says it. */
  async saveEntry(entry) {
    this.engines = (await this.get("/api/engine-catalog/put", { method: "POST", body: entry })).engines;
    this.paint();
  }

  /** The engine of an opened row added to the caravan, once the person agrees to its licence. */
  async agree(adding) {
    if (!(await appConfirm(adding.question, { danger: false, confirmLabel: adding.agree }))) return;
    const refusal = await this.add(adding);
    if (refusal) toast(refusal);
  }

  /** An engine added to the caravan (#224) with the licence it was agreed to; the words of the refusal, "" for none. */
  async add(adding) {
    try {
      await this.get("/api/engines/add", { method: "POST", body: adding.body });
    } catch (error) { return errorWords(error); }
    await this.load();
    return "";
  }

  bind() {
    this.incidents?.bind(); this.idsDrag.bind(); this.tip.bind();
    onLangChange(() => { this.paint(); this.endingsView.paint(); this.incidents?.paint(); });
    this.doc.addEventListener("click", ({ target }) => {
      const menu = this.doc.getElementById("userMenu");
      if (target.closest("#userChipBtn") && menu) menu.hidden = !menu.hidden;
      else if (!target.closest("#userChip") && menu) menu.hidden = true;
      if (target.closest("#userMenuLogout")) void new SignOut(this.doc.defaultView).ask();
      for (const part of [this.movesView, this.machines, this, this.endingsView]) if (part.clicked(target)) return;
    });
    this.doc.addEventListener("submit", (event) => { if (this.endingsView.submitted(event.target)) event.preventDefault(); });
    this.doc.addEventListener("input", ({ target }) => {
      if (!this.endingsView.input(target) && target.matches("[data-engine-ids-find]")) this.ids.find(target.value);
    });
  }
}

// Entry point only; all page state belongs to EnginesPage, so a second page/test has its own.
document.addEventListener("DOMContentLoaded", async () => {
  await initLanguage(); applyTheme(); applyLanguage(); setupLangSelect(); fillVersionChipFromHealth();
  const page = new EnginesPage(document); page.bind();
  bindIncidentsModal(document);
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  $("confirmCancel").addEventListener("click", () => settleAppConfirm(false));
  $("confirmDelete").addEventListener("click", () => { if (ui.pendingConfirm) ui.pendingConfirm(); });
  $("confirmOverlay").addEventListener("click", (e) => { if (e.target.id === "confirmOverlay") settleAppConfirm(false); });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !$("confirmOverlay").hidden) settleAppConfirm(false); });
  await page.load(); page.start(); markPageState(page.ids.known ? "ready" : "error", page.ids.error);
});
