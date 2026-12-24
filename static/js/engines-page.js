// /engines — the engines of the caravan on their own page (issue #74), laid out as variant А «Список и карточка» (issue #227, the
// owner's choice of 2026-11-21): the list at the left (engine-list.js EngineList: a search, the jobs, the groups, the operator's shared
// order) and the card of the chosen engine at the right (engine-card.js EngineCard: the passport, the band, the tabs «Machines and
// versions», «Parameters», «Comments · N», «Description»). Above them stand the caravan's incidents, moved here from the machine page on
// 2026-11-17 (engines-incidents.js EnginesIncidents); their list opens in the board's own modal, whose ways out bindIncidentsModal binds on
// this page as on the board. Over them stand the engine IDs (#649), and under them the endings of one weight file the operator adds
// (#722): weight-endings.js WeightEndings reads and writes that list, weight-endings-view.js WeightEndingsView draws it in its own hook.
//
// The page loads what the list and the card stand on — the catalog, who is looking, and the controller's state, whose runners tell the
// groups apart — and gives each part its home. It reads no dictionary (#651 step 5.4c): the card counts the commands of the aliases on
// the engine's IDs, which the IDs' own reading brings. The catalog editing is EngineCatalogPage's
// (one owner); the machines are MachineEngines', which reads the picture on its own beat and tells the page when it moved, so the
// list's counts and the card's band follow it while the rest stands; the comments are EngineComments' (part 2 of the issue), which reads
// the feed of the engine the card comes to and tells the page when a feed moved, so the tab's count, the pinned comments and the feed
// follow it in their places. A drawing that writes the control the keyboard is on finds it again (PageFocus).
//
// The card's main button adds an engine of the catalog to the caravan, its licence agreed to in the confirm window (`addToCaravan`, #715).
// The page installs no version: an agent does, by the words of the window «Install an engine» in the block «Engine IDs» (#714); the
// windows «＋ Add by link» and «Update…» and the button «Install on a machine…» are gone since #715. What the machines installed from the
// packages (GET /api/engines/installed) is EngineInstalled's: the list's groups and the card's band and versions read it. The block
// «Copy on the NAS» went with the install in #715. The acts on a machine's versions (issue #306) are EngineVersionActs' — «Delete
// version», the trial.
//
// The states of an engine (the second round of #227, the owner's choice of 2026-11-30) are EngineState's, read by the list's note and the
// card's band alike.
import { EngineCard } from "./engine-card.js";
import { EngineCatalogPage } from "./engine-catalog-page.js";
import { EngineComments } from "./engine-comments.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdChoices } from "./engine-id-form.js";
import { EngineIdWindows } from "./engine-id-windows.js";
import { EngineIds } from "./engine-ids.js";
import { EngineIdsDrag } from "./engine-ids-drag.js";
import { EngineIdsView } from "./engine-ids-view.js";
import { EngineInstalled } from "./engine-installed.js";
import { EngineList } from "./engine-list.js";
import { EngineMoves } from "./engine-moves.js";
import { EngineMovesView } from "./engine-moves-view.js";
import { EngineStanding } from "./engine-standing.js";
import { EngineVersionActs } from "./engine-version-acts.js";
import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { applyLanguage, applyTheme, errorWords, initLanguage, onLangChange, setupLangSelect, t } from "./i18n.js";
import { appConfirm, settleAppConfirm } from "./dialogs.js";
import { MachineEngines } from "./machine-engines.js";
import { cellRunnerId } from "./model-jobs.js";
// After MachineEngines on purpose: the two blocks share the board's module graph, and its circles (charts ↔ polling ↔
// usage-stats ↔ provider-glances) settle in the order the page has always loaded them — incidents first entered the graph
// through a different edge and caught provider-glances' singleton before its READING_LANDED was initialized.
import { EnginesIncidents } from "./engines-incidents.js";
import { PageFocus } from "./page-focus.js";
import { WeightEndings } from "./weight-endings.js";
import { WeightEndingsView } from "./weight-endings-view.js";
import { setState, state, topology, ui } from "./state.js";
import { bindIncidentsModal, CellName } from "./topology-nodes.js";
import { $, api, escapeHtml, markPageState, fillVersionChipFromHealth } from "./utils.js";

export class EnginesPage {
  constructor(doc, get = api) {
    this.doc = doc; this.get = get; this.state = "asking"; this.role = "";
    this.engines = [];
    const query = new URLSearchParams(doc.defaultView?.location?.search || "");
    const write = (path, body) => this.get(path, { method: "POST", body });
    this.enginePage = new EngineCatalogPage({ doc, write, admin: () => this.role === "admin", reload: () => this.load(), paint: () => this.paint(),
      rows: () => this.engines,
      parameters: id => { this.doc.defaultView.location.href = `/params?engine=${encodeURIComponent(id)}`; } });
    this.enginePage.selected = query.get("engine") || "";
    const root = doc.getElementById?.("enginesRoot") || null;
    this.machines = new MachineEngines({ doc, get, host: root, panel: () => root?.querySelector?.("[data-engines-machines]") || null,
                                         moved: () => this.follow() });
    const standing = (id) => this.machines.standing(id);
    this.installed = new EngineInstalled({ get });
    // The engine IDs (#649): which version of an engine its assemblies take is the ID's choice. The block above the page draws them; the
    // card's versions read who takes what.
    this.ids = new EngineIds({ call: get, admin: () => this.role === "admin", paint: () => this.paintIds(), changed: () => this.idsRead(), beside: () => this.moves.read() });
    this.idChoices = new EngineIdChoices({ engines: () => this.engines, fleet: (id) => this.installed.fleet(id) });
    this.idWindows = new EngineIdWindows({ doc, ids: this.ids, choices: this.idChoices, machines: () => this.installed.machines() });
    this.idsDrag = new EngineIdsDrag({ doc, ids: this.ids });
    const anywhere = (id) => EngineStanding.anywhere(id, { runners: state?.runners, nodes: topology?.nodes || [], read: this.machines.state,
                                                          installed: this.installed.machines(), runnerOf: cellRunnerId });
    this.list = new EngineList({ catalog: this.enginePage, runners: () => state?.runners, standing, anywhere, installs: (id) => this.installed.installs(id),
                                 fleet: (id) => this.installed.fleet(id), fleetState: () => this.installed.state, comments: (id) => this.comments.count(id) });
    this.comments = new EngineComments({ call: get, machines: () => EnginesPage.fleet(), moved: (id) => this.paintComments(id) });
    // The versions of a machine (#306): their acts redraw the card and read the machines again.
    const name = (id) => { const row = this.engines.find((one) => one.id === id); return row ? EngineGroups.label(row) : id; };
    const machine = (id, hostId) => this.installed.machine(id, hostId);
    this.versionActs = new EngineVersionActs({ call: get, changed: () => this.reloadInstalled(), paint: () => this.paintCard(), name, machine });
    this.focus = new PageFocus(doc);
    // The strip over the table of IDs (#760): the builds of an engine moved to its new version, its old versions deleted.
    this.moves = new EngineMoves({ call: get, admin: () => this.role === "admin", paint: () => this.movesView.paint(), away: () => doc.hidden,
                                   changed: () => Promise.all([this.ids.load(), this.reloadInstalled()]) });
    this.movesView = new EngineMovesView(this.moves, { doc, focus: this.focus, ids: this.ids, engineName: name, openOffers: (number) => this.idWindows.openOffers(number) });
    this.idsView = new EngineIdsView(this.ids, { engineName: name, strip: this.movesView });
    // What stands on a version of a machine (#481): the engine's assemblies there, by the picture and the names the board calls them.
    this.held = (id, hostId) => {
      const on = EngineStanding.standingOn(id, hostId, { nodes: topology?.nodes || [], read: this.machines.state, runnerOf: cellRunnerId });
      return { read: on.read, names: on.cells.map((cell) => new CellName(cell).title) };
    };
    this.card = new EngineCard({ catalog: this.enginePage, standing, machines: (id) => this.machines.show(id), failure: () => this.machines.error,
                                 held: this.held, comments: this.comments, anywhere, installs: (id) => this.installed.installs(id),
                                 assemblies: (id) => EngineStanding.assemblies(id, topology?.nodes || [], cellRunnerId),
                                 fleet: (id) => this.installed.fleet(id), fleetState: () => this.installed.state,
                                 fleetWords: () => this.installed.error, versionActs: this.versionActs,
                                 need: (what) => this.installed.need(what), ids: this.ids });
    // The caravan's incidents, above the list and the card; none on a page whose shell has no place for them (a test's bare page).
    const incidentsRoot = doc.getElementById?.("enginesIncidents");
    this.incidents = incidentsRoot ? new EnginesIncidents({ doc, root: incidentsRoot }) : null;
    // The endings of one weight file the operator adds (#722): over the list and the card, under the engine IDs. The block reads and writes
    // its own list, its view draws it in its hook and lends it the page's keyboard.
    this.endings = new WeightEndings({ get, admin: () => this.role === "admin", paint: () => this.endingsView.paint() });
    this.endingsView = new WeightEndingsView(this.endings, { doc, focus: this.focus });
    this.drawn = { rows: "", band: "", fleet: "", held: "" };
  }

  /** The fleet's machines as the picture names them, [{id, name}]: what a comment may be about, and the names its label is said by. */
  static fleet() {
    return (topology?.nodes || []).map((n) => ({ id: String(n?.id ?? ""), name: String(n?.name || n?.id || "") })).filter((n) => n.id);
  }

  async load() {
    try {
      const [me, catalog, controller] = await Promise.all([this.get("/api/auth/me"), this.get("/api/engine-catalog"), this.get("/api/state")]);
      if (!Array.isArray(catalog?.engines)) throw new Error(t("enginesPageUnread"));
      // The registry's rows tell the list's groups apart (an engine next to the cells is the user's to install): without them an engine
      // of the user's would stand among the caravan's own.
      if (!Array.isArray(controller?.runners)) throw new Error(t("enginesRunnersUnread"));
      // What the machines installed from the packages: a reading that fails is said where it is read (no figure, no machine to choose),
      // and the catalog stands without it.
      // Who looks and what the engines are called go first: the block of the IDs is drawn as soon as they are read, whole.
      this.engines = catalog.engines;
      this.role = !me.enabled ? "admin" : me.authenticated ? me.role : "";
      await Promise.all([this.installed.load(), this.ids.load()]);
      this.endings.load();
      setState(controller);
      this.state = "read";
      const chip = this.doc.getElementById?.("userChip");
      const name = this.doc.getElementById?.("userChipName");
      if (chip && name) { chip.hidden = !me.authenticated; name.textContent = `${me.user || ""}${this.role === "viewer" ? t("userViewerSuffix") : ""}`; }
    } catch (error) { this.state = "failed"; this.error = error.message; }
    this.paint();
  }

  /** The machines and the incidents, once a page: each reads on its own beat and says its own failures; the catalog's readiness waits for
   *  neither, and a reload of the catalog after a write restarts neither. */
  start() {
    this.machines.load();
    this.incidents?.load();
  }

  paint() {
    const root = this.doc.getElementById("enginesRoot"); if (!root) return;
    if (this.state !== "read") { root.textContent = this.state === "failed" ? this.error : t("enginesPageReading"); return; }
    // The engine the card comes to: its comments are read (again, when the card comes back to it), and drawn as they stand meanwhile.
    const shown = this.enginePage.adding ? null : this.enginePage.current();
    if (shown) this.comments.show(shown.id);
    const key = this.focus.take();
    // The list scrolls by itself: drawn anew, it comes back where it was scrolled, so a row chosen low in it stays in sight.
    const scrolled = root.querySelector?.(".engines-list")?.scrollTop || 0;
    root.innerHTML = `<section class="engines-layout" data-t="engine-catalog" aria-label="${escapeHtml(t("engineCatalogTitle"))}">`
      + `${this.list.html()}<div class="engines-card-home" data-engines-card>${this.card.html()}</div></section>`;
    const list = root.querySelector?.(".engines-list");
    if (list) list.scrollTop = scrolled;
    this.machines.wire();
    this.drawn = { rows: this.list.rowsKey(), band: this.bandNow(), fleet: this.fleetKey(), held: this.heldKey() };
    this.focus.give(key);
    this.paintIds();
    this.endingsView.paint();
  }

  /** The block «Engine IDs» in its own place over the page (#649): drawn anew when the list moved, a window wrote, the page was read
   *  again; the control the keyboard was on is found again. The engines' names are the catalog's, so it waits for the catalog. */
  paintIds() {
    const root = this.doc.getElementById?.("enginesIds");
    if (!root) return;
    const key = this.focus.take();
    root.innerHTML = this.idsView.html();
    this.focus.give(key); this.movesView.settle(key);
  }

  /** The list of IDs was read (or failed): what says who takes a version — the card's table — follows it. */
  idsRead() {
    if (this.state === "read") this.paintCard();
  }

  /** A press in the block «Engine IDs»: fold, «Поставить движок», «＋ Engine ID», and an ID's «Принять команды», «Name…», «Reassign…»,
   *  «Delete»; «to the block» from the card. */
  idsClicked(target) {
    const press = target.closest("[data-engine-ids-act]");
    if (!press) return false;
    const { engineIdsAct: act, engineIdsId: number } = press.dataset;
    if (act === "fold") this.ids.toggleFold();
    else if (act === "toggle-launch") this.ids.toggleExpand(number);
    else if (act === "goto") {
      this.ids.folded = false; this.paintIds();
      this.doc.getElementById?.("engine-ids")?.scrollIntoView?.({ block: "start" });
    } else if (this.role === "admin") {
      if (act === "new") this.idWindows.openNew();
      else if (act === "install") this.idWindows.openInstall();
      else if (act === "offers") void this.idWindows.openOffers(number);
      else if (act === "launch") this.idWindows.openLaunch(number);
      else if (act === "revert-adapter") void this.ids.write("adapter/revert", { number, rev: Number(press.dataset.engineIdsRev) }, { show: true });
      else if (act === "name") this.idWindows.openName(number);
      else if (act === "reassign") this.idWindows.openReassign(number);
      else if (act === "delete") this.idWindows.openDelete(number);
    }
    return true;
  }

  /** After an act on a machine's versions (#306): the machines' installs read again, and the card and the list's counts drawn by them —
   *  the rest of the page stands. */
  async reloadInstalled() {
    await this.installed.load();
    if (this.state !== "read") return;
    this.paintCard();
    if (this.list.rowsKey() !== this.drawn.rows) this.paintRows();
  }

  /** A press on a machine's versions in the card (#306): the acts'. */
  versionClicked(target) {
    const press = target.closest("[data-engines-version-act]");
    if (!press || this.role !== "admin") return false;
    this.versionActs.press(press.dataset);
    return true;
  }

  /** Engine `row` of the catalog added to the caravan (#224), once the person agrees to its licence in the confirm window (#715): the
   *  window names the engine, its licence and the version the licence is of, and under them the models' licence its package names
   *  (`licenseModels`); «I agree» sends `{engine, license}` — the licence as it was shown —, and an engine of which the program says no
   *  licence is added by `{engine}` alone. «Cancel» sends nothing. A refusal is said
   *  in its words where the catalog says its own. */
  async addToCaravan(row) {
    if (this.role !== "admin") return;
    const name = EngineGroups.label(row);
    const license = row.license ? { spdx: String(row.license), version: row.version ? String(row.version) : null } : null;
    const question = license
      ? t("enginesAddConfirm", { name, license: license.spdx, version: license.version || "—", agree: t("enginesAddAgree") })
      : t("enginesAddConfirmFree", { name });
    // The models' licence the package names is agreed to with the engine's: it stands under the question, as the window of #224 said it.
    const asked = row.licenseModels ? `${question}\n\n${t("enginesAddModels", { text: String(row.licenseModels) })}` : question;
    const confirmLabel = t(license ? "enginesAddAgree" : "enginesAddDo");
    if (!(await appConfirm(asked, { danger: false, confirmLabel }))) return;
    try {
      await this.get("/api/engines/add", { method: "POST", body: license ? { engine: row.id, license } : { engine: row.id } });
      await this.load();
    } catch (error) {
      this.enginePage.message = errorWords(error);
      this.paint();
    }
  }

  /** Engine `id` taken out of the caravan, once the person says so; a refusal (a machine still has a version of it) is said in its words. */
  async remove(id) {
    const row = this.engines.find((one) => one.id === id);
    if (!row || this.role !== "admin") return;
    if (!(await appConfirm(t("enginesRemoveConfirm", { name: EngineGroups.label(row) }), { danger: true, confirmLabel: t("enginesRemove") }))) return;
    try {
      await this.get("/api/engines/remove", { method: "POST", body: { engine: id } });
      await this.load();
    } catch (error) {
      this.enginePage.message = errorWords(error);
      this.paint();
    }
  }

  /** The machines a comment's label names and its form offers, in one word: the page draws the comments anew when they changed. */
  fleetKey() { return EnginesPage.fleet().map((n) => `${n.id}=${n.name}`).join("|"); }

  /** What the card's table of versions says of the assemblies (#481), in one word, for the machines that hold a version of its engine:
   *  the page draws the card anew when it changed. */
  heldKey() {
    const row = this.enginePage.current();
    if (!row || this.enginePage.adding) return "";
    return JSON.stringify(this.installed.fleet(row.id).filter((one) => one.versions.length).map((one) => [one.hostId, this.held(row.id, one.hostId)]));
  }

  /** The card's band as it would be drawn now, "" while the card shows no engine. */
  bandNow() {
    const row = this.enginePage.current();
    return row && !this.enginePage.adding ? this.card.bandHtml(row) : "";
  }

  // A part of the page drawn anew in its place — the rows, the jobs, the card —, the rest standing; where the place is not there to
  // be found (the page not drawn yet), the whole page.
  redraw(selector, html) {
    const box = this.doc.querySelector?.(selector);
    if (!box) { this.paint(); return false; }
    const key = this.focus.take();
    box.innerHTML = html();
    this.focus.give(key);
    return true;
  }

  paintRows() {
    if (this.redraw("[data-engines-rows]", () => this.list.rowsHtml())) this.drawn.rows = this.list.rowsKey();
  }

  paintList() {
    if (this.redraw("[data-engines-jobs]", () => this.list.pillsHtml())) this.paintRows();
  }

  paintCard() {
    if (!this.redraw("[data-engines-card]", () => this.card.html())) return;
    this.machines.wire();
    this.drawn.band = this.bandNow();
    this.drawn.held = this.heldKey();
  }

  // The machines' picture came, failed or moved: the list's counts, the card's band and the comments' machines follow it, each only when
  // what it says changed. The tab of the machines redraws itself (MachineEngines.paint); the card is drawn anew with it only when the
  // assemblies its table of versions speaks of changed (#481). An open editor of the notes, on another tab, is left as it is.
  follow() {
    if (this.state !== "read") return;
    if (this.list.rowsKey() !== this.drawn.rows) this.paintRows();
    const fleet = this.fleetKey();
    if (fleet !== this.drawn.fleet) {
      this.drawn.fleet = fleet;
      const row = this.enginePage.current();
      if (row) this.paintComments(row.id);
    }
    if (this.card.tab === "machines" && this.heldKey() !== this.drawn.held) this.paintCard();
    this.refreshBand();
  }

  /** The card's band drawn anew in its place when what it says changed — the machines moved —, the rest of the card standing; the whole
   *  card where the band is not found. */
  refreshBand() {
    const band = this.bandNow();
    if (band === this.drawn.band) return;
    const box = this.doc.querySelector?.('[data-engines-card] [data-t="engines-card-band"]');
    if (box) { box.outerHTML = band; this.drawn.band = band; } else this.paintCard();
  }

  /** A feed of engine `id` came, a write on it was answered, or a press opened or closed an edit: what shows it is drawn anew in its place — the
   *  tabs (the comments' count), the pinned comments over the machines, the feed's own tab —, while the rest of the card stands (an open editor
   *  of the notes, the machines). Nothing for an engine the card does not show: its feed is drawn when the card comes to it. */
  paintComments(id) {
    // The list's 💬 reads this feed's count once the page has read it (#343): a comment written, taken away or read anew moves the row.
    if (this.state === "read" && this.list.rowsKey() !== this.drawn.rows) this.paintRows();
    const row =this.state === "read" && !this.enginePage.adding ? this.enginePage.current() : null;
    if (!row || row.id !== id) return;
    const key = this.comments.takeNext() || this.focus.take();
    const tabs = this.doc.querySelector?.("[data-engines-card] .ui-win-tabs");
    if (tabs) tabs.outerHTML = this.card.tabsHtml(row);
    const pinned = this.doc.querySelector?.("[data-engines-pinned]");
    if (pinned) pinned.innerHTML = this.comments.pinnedHtml(id);
    const feed = this.doc.querySelector?.("[data-engines-comments]");
    if (feed) feed.innerHTML = this.comments.feedHtml(id);
    this.focus.give(key);
  }

  bind() {
    this.enginePage.bind();
    this.machines.bind();
    this.incidents?.bind();
    this.idsDrag.bind();
    this.doc.addEventListener("click", (event) => {
      const target = event.target;
      const menu = this.doc.getElementById("userMenu");
      if (target.closest("#userChipBtn") && menu) menu.hidden = !menu.hidden;
      else if (!target.closest("#userChip") && menu) menu.hidden = true;
      if (target.closest("#userMenuLogout")) this.get("/api/auth/logout", { method: "POST", body: {} }).then(() => { this.doc.defaultView.location.href = "/login"; });
      if (this.movesView.clicked(target)) return;
      if (this.idsClicked(target)) return;
      if (this.endingsView.clicked(target)) return;
      if (this.versionClicked(target)) return;
      // The card's main button and its way out of the caravan (#224): the add, its licence agreed to in the confirm window, or the removal.
      const act = target.closest("[data-engines-act]");
      if (act && this.role === "admin") {
        const row = this.engines.find((one) => one.id === act.dataset.enginesActId);
        if (act.dataset.enginesAct === "remove") this.remove(act.dataset.enginesActId);
        else if (act.dataset.enginesAct === "add" && row) void this.addToCaravan(row);
        return;
      }
      if (this.enginePage.clicked(target)) return;
      if (this.comments.clicked(target)) return;
      // A job pressed again is taken off: the list is whole again, as with «All».
      const job = target.closest("[data-engines-job]");
      if (job) { const asked = job.dataset.enginesJob || ""; this.list.job = asked && asked === this.list.job ? "" : asked; this.paintList(); return; }
      const tab = target.closest("[data-engines-tab]");
      if (tab && this.card.choose(tab.dataset.enginesTab)) this.paintCard();
    });
    // A comment's form is sent by its button or by Enter in its line, never by the page reloading.
    this.doc.addEventListener("submit", (event) => {
      if (this.endingsView.submitted(event.target)) { event.preventDefault(); return; }
      if (!event.target?.matches?.("[data-comment-form]")) return;
      event.preventDefault();
      this.comments.submitted(event.target);
    });
    this.doc.addEventListener("input", (event) => {
      if (this.endingsView.input(event.target)) return;
      if (this.comments.input(event.target)) return;
      if (!event.target?.matches?.("[data-engines-search]")) return;
      this.list.query = event.target.value;
      this.paintRows();
    });
  }
}

// Entry point only; all page state belongs to EnginesPage, so a second page/test has its own.
document.addEventListener("DOMContentLoaded", async () => {
  await initLanguage(); applyTheme(); applyLanguage(); setupLangSelect(); fillVersionChipFromHealth();
  const page = new EnginesPage(document); page.bind(); onLangChange(() => { page.paint(); page.incidents?.paint(); });
  bindIncidentsModal(document);
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  $("confirmCancel").addEventListener("click", () => settleAppConfirm(false));
  $("confirmDelete").addEventListener("click", () => { if (ui.pendingConfirm) ui.pendingConfirm(); });
  $("confirmOverlay").addEventListener("click", (e) => { if (e.target.id === "confirmOverlay") settleAppConfirm(false); });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !$("confirmOverlay").hidden) settleAppConfirm(false); });
  await page.load(); page.start(); markPageState(page.state === "read" ? "ready" : "error", page.error || "");
});
