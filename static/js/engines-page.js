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
// «＋ Add by link» (issue #224) is EngineAdd's, drawn over the page by EngineAddView in its own overlay; the card's main button opens it at
// the step its engine needs; its guide (issue #254) opens from «How it works» beside the button and in the window's head. What the
// machines installed from the packages (GET /api/engines/installed) is EngineInstalled's: the list's groups and the card's band and
// versions read it, and the dialog's machines. The copies of the versions on the NAS (issue #225) are EngineCopies' (GET
// /api/engines/copies and its job), drawn in the card's «Machines and versions» by EngineCopyView. The acts on a machine's versions
// (issue #306) are EngineVersionActs' — «Delete version», the trial —, and «Update…» opens EngineUpdate's
// window, drawn by EngineUpdateView in its own overlay; its guide (#307, engine-update-guide.js) opens from «How it works» in the window's
// head and from the tab of machines and versions, where the acts it names stand.
//
// The states of an engine (the second round of #227, the owner's choice of 2026-11-30) are EngineState's, read by the list's note and the
// card's band alike. An install on the card's engine is followed by InstallLog under its version's row: a beat of it draws the log and
// the band anew in their places, the rest of the card standing; its end reads the machines again.
import { EngineAdd } from "./engine-add.js";
import { EngineAddView } from "./engine-add-view.js";
import { EngineCard } from "./engine-card.js";
import { EngineCatalogPage } from "./engine-catalog-page.js";
import { EngineComments } from "./engine-comments.js";
import { EngineCopies } from "./engine-copies.js";
import { EngineCopyView } from "./engine-copy-view.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdChoices } from "./engine-id-form.js";
import { EngineIdWindows } from "./engine-id-windows.js";
import { EngineIds } from "./engine-ids.js";
import { EngineIdsDrag } from "./engine-ids-drag.js";
import { EngineIdsView } from "./engine-ids-view.js";
import { EngineInstalled } from "./engine-installed.js";
import { EngineJournal } from "./engine-journal.js";
import { EngineJournalView } from "./engine-journal-view.js";
import { InstallLog } from "./engine-install-log.js";
import { EngineList } from "./engine-list.js";
import { EngineStanding } from "./engine-standing.js";
import { EngineTrust } from "./engine-trust.js";
import { EngineTrustView } from "./engine-trust-view.js";
import { EngineUpdate } from "./engine-update.js";
import { EngineUpdateGuide } from "./engine-update-guide.js";
import { EngineUpdateView } from "./engine-update-view.js";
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
import { $, api, escapeHtml, markPageState, fillVersionChipFromHealth, toast } from "./utils.js";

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
                                         moved: () => this.follow(), admin: () => this.role === "admin" });
    const standing = (id) => this.machines.standing(id);
    this.installed = new EngineInstalled({ get });
    // The engine IDs (#649): which version of an engine its assemblies take is the ID's choice. The block above the page draws them; the
    // card's versions and the update window read who takes what.
    this.ids = new EngineIds({ call: get, admin: () => this.role === "admin", paint: () => this.paintIds(), changed: () => this.idsRead() });
    this.idChoices = new EngineIdChoices({ engines: () => this.engines, fleet: (id) => this.installed.fleet(id) });
    this.idWindows = new EngineIdWindows({ doc, ids: this.ids, choices: this.idChoices, machines: () => this.installed.machines() });
    this.idsDrag = new EngineIdsDrag({ doc, ids: this.ids });
    const anywhere = (id) => EngineStanding.anywhere(id, { runners: state?.runners, nodes: topology?.nodes || [], read: this.machines.state,
                                                          installed: this.installed.machines(), runnerOf: cellRunnerId });
    // The copies on the NAS (#225): the card's block draws them, and a job's lines redraw that block alone.
    this.copies = new EngineCopies({ call: get, changed: () => this.paintCopy() });
    this.copyView = new EngineCopyView({ copies: this.copies, machines: () => this.installed.machines(), need: (what) => this.installed.need(what),
                                         admin: () => this.role === "admin" });
    this.list = new EngineList({ catalog: this.enginePage, runners: () => state?.runners, standing, anywhere, installs: (id) => this.installed.installs(id),
                                 fleet: (id) => this.installed.fleet(id), fleetState: () => this.installed.state, kept: (row) => this.copyView.kept(row),
                                 comments: (id) => this.comments.count(id) });
    this.comments = new EngineComments({ call: get, machines: () => EnginesPage.fleet(), moved: (id) => this.paintComments(id) });
    // The versions of a machine (#306): their acts redraw the card and read the machines again; the update window reads them too.
    const name = (id) => { const row = this.engines.find((one) => one.id === id); return row ? EngineGroups.label(row) : id; };
    const machine = (id, hostId) => this.installed.machine(id, hostId);
    this.versionActs = new EngineVersionActs({ call: get, changed: () => this.reloadInstalled(), paint: () => this.paintCard(), name, machine });
    this.idsView = new EngineIdsView(this.ids, { engineName: name });
    // The window records a consent too: after its install and its choice the catalog's rows are read again with the machines.
    this.update = new EngineUpdate({ call: get, machine, needs: (what) => this.installed.need(what), name,
                                     changed: () => this.load(), paint: () => this.paintUpdate() });
    this.updateView = new EngineUpdateView(this.update, { ids: this.ids });
    // The guide of an update (#307) is the page's, not the window's: the card's tab of machines and versions asks for it, where «Update…»
    // and the llama.cpp panel stand, and the window shows it in place of its step (EngineUpdate.guideOpen).
    this.updateGuide = new EngineUpdateGuide({ stepWords: EngineUpdateView.STEP_WORDS });
    // The installs on the card's engine (#227): a beat draws its machine's log and the band; an end reads the machines again.
    this.installLog = new InstallLog({ call: get, paint: (hostId) => this.paintInstallLog(hostId), changed: () => this.reloadInstalled() });
    // The packages agents asked to install (#330): above the list and the card, the administrator's word on each. An approval adds an engine, so
    // the catalog and the machines are read again after it. The journal of an agent's installs (#330) stands under the card's table, opened by a press.
    const nameOf = (id) => { const row = this.engines.find((one) => one.id === id); return row ? EngineGroups.label(row) : id; };
    this.trust = new EngineTrust({ get, admin: () => this.role === "admin", changed: () => this.load(), paint: () => this.paintTrust() });
    this.trustView = new EngineTrustView(this.trust, { name: nameOf, machine: (hostId) => this.installed.machines().find((one) => one.hostId === hostId)?.name || "" });
    this.journal = new EngineJournal({ get, paint: () => this.paintCard() });
    this.journalView = new EngineJournalView(this.journal, { admin: () => this.role === "admin", machines: (id) => this.installed.fleet(id) });
    // What stands on a version of a machine (#481): the engine's assemblies there, by the picture and the names the board calls them.
    this.held = (id, hostId) => {
      const on = EngineStanding.standingOn(id, hostId, { nodes: topology?.nodes || [], read: this.machines.state, runnerOf: cellRunnerId });
      return { read: on.read, names: on.cells.map((cell) => new CellName(cell).title) };
    };
    this.card = new EngineCard({ catalog: this.enginePage, standing, machines: (id) => this.machines.show(id), failure: () => this.machines.error,
                                 held: this.held, comments: this.comments, anywhere, installs: (id) => this.installed.installs(id),
                                 assemblies: (id) => EngineStanding.assemblies(id, topology?.nodes || [], cellRunnerId),
                                 fleet: (id) => this.installed.fleet(id), fleetState: () => this.installed.state,
                                 fleetWords: () => this.installed.error, copy: (row) => this.copyView.html(row), versionActs: this.versionActs,
                                 need: (what) => this.installed.need(what), updateGuide: this.updateGuide, installLog: this.installLog,
                                 journal: this.journalView, ids: this.ids });
    this.add = new EngineAdd({ call: get, machines: () => this.installed.machines(), needs: (what) => this.installed.need(what),
                               changed: () => this.reloadAfterAdd(), paint: () => this.paintAdd() });
    this.addView = new EngineAddView(this.add, () => this.engines);
    // The caravan's incidents, above the list and the card; none on a page whose shell has no place for them (a test's bare page).
    const incidentsRoot = doc.getElementById?.("enginesIncidents");
    this.incidents = incidentsRoot ? new EnginesIncidents({ doc, root: incidentsRoot }) : null;
    this.focus = new PageFocus(doc);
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
      // and the catalog stands without it. The copies on the NAS the same: a reading that fails is said in the card's block.
      await Promise.all([this.installed.load(), this.copies.load(), this.ids.load()]);
      this.trust.load();
      this.endings.load();
      setState(controller);
      this.engines = catalog.engines;
      this.role = !me.enabled ? "admin" : me.authenticated ? me.role : ""; this.state = "read";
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
    this.rememberInstallScrolls();
    root.innerHTML = `<section class="engines-layout" data-t="engine-catalog" aria-label="${escapeHtml(t("engineCatalogTitle"))}">`
      + `${this.list.html()}<div class="engines-card-home" data-engines-card>${this.card.html()}</div></section>`;
    const list = root.querySelector?.(".engines-list");
    if (list) list.scrollTop = scrolled;
    this.machines.wire();
    this.drawn = { rows: this.list.rowsKey(), band: this.bandNow(), fleet: this.fleetKey(), held: this.heldKey() };
    this.focus.give(key);
    this.paintIds();
    this.endingsView.paint();
    this.followInstalls();
  }

  /** The block «Engine IDs» in its own place over the page (#649): drawn anew when the list moved, a window wrote, the page was read
   *  again; the control the keyboard was on is found again. The engines' names are the catalog's, so it waits for the catalog. */
  paintIds() {
    const root = this.doc.getElementById?.("enginesIds");
    if (!root) return;
    const key = this.focus.take();
    root.innerHTML = this.idsView.html();
    this.focus.give(key);
  }

  /** The list of IDs was read (or failed): what says who takes a version — the card's table, the update window — follows it. */
  idsRead() {
    if (this.state === "read") this.paintCard();
    if (this.update.open) this.paintUpdate();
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

  /** The installs of the card's engine followed, and those of another let go (InstallLog.follow): after every drawing of the card. A
   *  follower that began has no log in the card drawn before it, so the card is drawn once more; that drawing begins none. */
  followInstalls() {
    const row = this.state === "read" && !this.enginePage.adding ? this.enginePage.current() : null;
    const began = this.installLog.follow(row?.id || "", row ? this.installed.fleet(row.id) : []);
    for (const hostId of this.installLog.followers.keys()) this.installLog.restoreScroll(hostId, this.installLogBox(hostId));
    if (began) this.paintCard();
  }

  installLogBox(hostId) {
    return this.doc.querySelector?.(`[data-engines-install-log="${CSS.escape(String(hostId))}"]`);
  }

  rememberInstallScrolls() {
    for (const hostId of this.installLog.followers.keys()) this.installLog.rememberScroll(hostId, this.installLogBox(hostId));
  }

  /** A beat of the install followed on machine `hostId`: its log drawn anew in its place — scrolled to its end while the person keeps it
   *  there, else where it was —, and the band, whose minutes move with it. */
  paintInstallLog(hostId) {
    const box = this.installLogBox(hostId);
    if (!box) return;
    const key = this.focus.take();
    this.installLog.rememberScroll(hostId, box);
    box.innerHTML = this.installLog.html(hostId);
    this.focus.give(key);
    this.installLog.restoreScroll(hostId, box);
    this.refreshBand();
  }

  /** The block of the packages agents asked to install, in its own place over the page: drawn anew when a request moved — a reading, a word on
   *  one, the licence ticked, the reason being typed is NOT a drawing (`trustInput`). The control the keyboard was on is found again. */
  paintTrust() {
    const root = this.doc.getElementById?.("enginesTrust");
    if (!root) return;
    const key = this.focus.take();
    root.innerHTML = this.trustView.html();
    this.focus.give(key);
  }

  /** A press in the block of the packages agents asked to install: «Approve», «Refuse…», the refusal sent or let go. */
  trustClicked(target) {
    const press = target.closest("[data-engine-trust-act]");
    if (!press) return false;
    const { engineTrustAct: act, engineTrustId: id } = press.dataset;
    if (act === "approve") this.trust.decide(id, "approve");
    else if (act === "refuse") this.trust.startRefusing(id);
    else if (act === "refuse-send") this.trust.decide(id, "refuse");
    else if (act === "refuse-cancel") this.trust.stopRefusing();
    return true;
  }

  /** What is typed or ticked in the block: kept as it is, the buttons follow it, the block is not drawn anew (it would take the cursor). */
  trustInput(target) {
    const agree = target?.dataset?.engineTrustAgree;
    const why = target?.dataset?.engineTrustWhy;
    if (agree === undefined && why === undefined) return false;
    if (agree !== undefined) this.trust.agree(agree, !!target.checked);
    else this.trust.why = String(target.value ?? "");
    for (const button of this.doc.querySelectorAll?.("[data-engine-trust-act]") || []) {
      const act = button.dataset.engineTrustAct;
      if (act === "approve" || act === "refuse-send") button.disabled = !this.trust.can(button.dataset.engineTrustId, act === "approve" ? "approve" : "refuse");
    }
    return true;
  }

  /** The journal of an agent's installs under the card's table: its press opens or shuts it. */
  journalClicked(target) {
    const press = target.closest("[data-engine-journal-act]");
    if (!press || this.role !== "admin") return false;
    this.journal.toggle(press.dataset.engineJournalEngine);
    return true;
  }

  /** The dialog «＋ Add by link» in its overlay: drawn while it is open, hidden when it is closed. The box the keyboard was in is found
   *  again, and its cursor with it, so a drawing that a write's answer brings does not take the person's place. */
  paintAdd() {
    const overlay = this.doc.getElementById?.("engineAddOverlay");
    const box = overlay?.querySelector?.("[data-engine-add-box]");
    if (!overlay || !box) return;
    const log = `[${EngineAddView.LOG}]`;
    if (this.add.step === "install" && this.add.open) this.addView.log.remember(box.querySelector?.(log));
    else this.addView.log.reset();
    overlay.hidden = !this.add.open;
    const at = this.doc.activeElement;
    const field = at?.dataset?.engineAddField || "";
    const [start, end] = field && typeof at.selectionStart === "number" ? [at.selectionStart, at.selectionEnd] : [null, null];
    box.innerHTML = this.addView.html();
    this.addView.log.scroll.restore(box.querySelector?.(log));
    if (!field) return;
    const again = box.querySelector?.(`[data-engine-add-field="${field}"]`);
    again?.focus?.();
    if (again && start !== null && typeof again.setSelectionRange === "function") again.setSelectionRange(start, end);
  }

  /** After an add or an install the catalog's rows and the machines' installs are read again: the engine changes its group and its band. */
  async reloadAfterAdd() {
    await this.load();
  }

  /** After an act on a machine's versions (#306), or an install of the update window: the machines' installs read again, and the card
   *  and the list's counts drawn by them — the rest of the page stands. */
  async reloadInstalled() {
    await this.installed.load();
    if (this.state !== "read") return;
    this.paintCard();
    if (this.list.rowsKey() !== this.drawn.rows) this.paintRows();
  }

  /** The update window (#306) in its overlay: drawn while it is open, hidden when it is closed; the box the keyboard was in is found again. */
  paintUpdate() {
    const overlay = this.doc.getElementById?.("engineUpdateOverlay");
    const box = overlay?.querySelector?.("[data-engine-update-box]");
    if (!overlay || !box) return;
    const log = `[${EngineUpdateView.LOG}]`;
    if (this.update.step === "install" && this.update.open) this.updateView.log.remember(box.querySelector?.(log));
    else this.updateView.log.reset();
    overlay.hidden = !this.update.open;
    const field = this.doc.activeElement?.dataset?.engineUpdateField ? "agreed" : "";
    box.innerHTML = this.updateView.html();
    this.updateView.log.scroll.restore(box.querySelector?.(log));
    if (field) box.querySelector?.('[data-engine-update-field="agreed"]')?.focus?.();
  }

  /** A press in the update window: its acts and its close. */
  updateClicked(target) {
    if (!target.closest("[data-engine-update-box]") && !target.closest("[data-engine-update-close]")) return false;
    if (target.closest("[data-engine-update-close]")) { if (!this.update.busy) this.update.close(); return true; }
    const press = target.closest("[data-engine-update-act]");
    const act = press?.dataset?.engineUpdateAct;
    // The two ways on after an install (#649): an ID of the engine reassigned to the version, or a new ID on it; both windows open over this one.
    const acts = { next: () => this.update.next(), back: () => this.update.back(), install: () => this.update.install(),
                   guide: () => { this.update.toggleGuide(); this.updateGuideMoved(); },
                   reassign: () => this.idWindows.openReassign(press.dataset.engineUpdateId, { exact: this.update.chosen }),
                   "new-id": () => this.idWindows.openNew({ engine: this.update.row.id, exact: this.update.chosen }) };
    acts[act]?.();
    return true;
  }

  /** The update window's guide shown or hid (#307), like the add window's (#254): the window read from its top, the keyboard left on
   *  «How it works», which both faces of the window carry — in its head, and as «Back to the steps» in its foot. */
  updateGuideMoved() {
    const box = this.doc.getElementById?.("engineUpdateOverlay")?.querySelector?.("[data-engine-update-box]");
    if (!box) return;
    box.scrollTop = 0;
    box.querySelector?.('[data-engine-update-act="guide"]')?.focus?.();
  }

  /** A press on a machine's versions in the card (#306): «Update…» opens the window on that machine; the rest are the acts'. */
  versionClicked(target) {
    const press = target.closest("[data-engines-version-act]");
    if (!press || this.role !== "admin") return false;
    const { enginesVersionAct: act, enginesVersionEngine: id, enginesVersionHost: hostId } = press.dataset;
    const row = this.engines.find((one) => one.id === id);
    if (act === "update") { if (row) this.update.start(row, hostId); } else this.versionActs.press(press.dataset);
    return true;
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

  /** The copy's block drawn anew in its place — its job's lines, its mark after a save, a check or a removal —, the rest of the card standing. */
  paintCopy() {
    const row = this.state === "read" && !this.enginePage.adding ? this.enginePage.current() : null;
    const box = this.doc.querySelector?.("[data-engines-copy]");
    if (!row || !box) return;
    const key = this.focus.take();
    box.innerHTML = this.copyView.html(row);
    this.focus.give(key);
    if (this.list.rowsKey() !== this.drawn.rows) this.paintRows();
  }

  /** A press on the copy's block (#225): save, check, or delete once the person says so. */
  async copyAct(target) {
    const press = target.closest("[data-engine-copy-act]");
    if (!press || this.role !== "admin") return false;
    const { engineCopyAct: act, engineCopyId: id, engineCopyVersion: version } = press.dataset;
    if (act === "save") await this.copies.save(id, version, this.copyView.hostFor(id, version));
    else if (act === "check") await this.copies.check(id, version);
    else if (act === "delete") {
      const row = this.engines.find((one) => one.id === id);
      const name = row ? EngineGroups.label(row) : id;
      const asked = t("enginesCopyDeleteConfirm", { engine: name, version });
      if (await appConfirm(asked, { danger: true, confirmLabel: t("enginesCopyDelete") })) await this.copies.remove(id, version);
    }
    return true;
  }

  /** What the dialog's boxes say, kept as the person types; the buttons follow what can be done now, the rest of the dialog stands. */
  addInput(target) {
    if (target?.closest?.("[data-engine-add-box]") && this.add.icon.input(target)) return true;
    const field = target?.dataset?.engineAddField;
    if (!field) return false;
    if (field === "agreed") this.add.agreed = !!target.checked;
    else this.add[field] = String(target.value ?? "");
    this.syncAddButtons();
    return true;
  }

  /** The update window's buttons as what can be done now says them, without drawing the window anew. */
  syncUpdateButtons() {
    for (const button of this.doc.querySelectorAll?.("[data-engine-update-act]") || []) {
      if (["next", "install"].includes(button.dataset.engineUpdateAct)) button.disabled = !this.update.can(button.dataset.engineUpdateAct);
    }
  }

  /** The dialog's buttons as what can be done now says them, without drawing the dialog anew. */
  syncAddButtons() {
    for (const button of this.doc.querySelectorAll?.("[data-engine-add-act]") || []) {
      if (["inspect", "proceed", "recheck", "answer", "next", "add", "install"].includes(button.dataset.engineAddAct)) button.disabled = !this.add.can(button.dataset.engineAddAct);
    }
  }

  /** The guide shown or hidden (#254): the window read again from its top, and the keyboard on «How it works» in its head — both faces of
   *  the window have it —, not left on the page behind the window. */
  guideMoved() {
    const box = this.doc.getElementById?.("engineAddOverlay")?.querySelector?.("[data-engine-add-box]");
    if (!box) return;
    box.scrollTop = 0;
    box.querySelector?.('[data-engine-add-act="guide"]')?.focus?.();
  }

  /** A press in the dialog: its acts, its close, the words for an agent copied. */
  addClicked(target) {
    if (target.closest("[data-engine-add-close]")) { this.add.close(); return true; }
    const act = target.closest("[data-engine-add-act]")?.dataset?.engineAddAct;
    if (!act) return false;
    if (act === "brief") { this.add.briefOpen = !this.add.briefOpen; this.paintAdd(); return true; }
    if (act === "guide") { this.add.toggleGuide(); this.guideMoved(); return true; }
    if (act === "copy") {
      const text = this.add.look?.brief || "";
      this.doc.defaultView?.navigator?.clipboard?.writeText?.(text)?.then?.(() => toast(t("engineAddAgentCopied")), (error) => toast(error.message));
      return true;
    }
    const acts = { inspect: () => this.add.inspect(), proceed: () => this.add.proceed(), recheck: () => this.add.recheck(), answer: () => this.add.useAnswer(), next: () => this.add.next(),
                   back: () => this.add.back(), add: () => this.add.add(), install: () => this.add.install() };
    acts[act]?.();
    return true;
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
    this.rememberInstallScrolls();
    if (!this.redraw("[data-engines-card]", () => this.card.html())) return;
    this.machines.wire();
    this.drawn.band = this.bandNow();
    this.drawn.held = this.heldKey();
    this.followInstalls();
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

  /** The card's band drawn anew in its place when what it says changed — the machines moved, an install's minutes went by —, the rest of
   *  the card standing; the whole card where the band is not found. */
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
    // A log's scroll event does not bubble. Listen in capture so freshly drawn logs need no binding.
    this.doc.addEventListener("scroll", (event) => {
      const target = event.target;
      if (target?.matches?.(InstallLog.LINES)) {
        const box = target.closest(InstallLog.BOX);
        if (box && this.installLog.rememberScroll(box.dataset.enginesInstallLog, box)) {
          this.paintInstallLog(box.dataset.enginesInstallLog);
        }
      } else if (target?.matches?.(`[${EngineAddView.LOG}]`)) {
        if (this.addView.log.remember(target)) this.paintAdd();
      } else if (target?.matches?.(`[${EngineUpdateView.LOG}]`)) {
        if (this.updateView.log.remember(target)) this.paintUpdate();
      }
    }, true);
    this.doc.addEventListener("click", (event) => {
      const target = event.target;
      const menu = this.doc.getElementById("userMenu");
      if (target.closest("#userChipBtn") && menu) menu.hidden = !menu.hidden;
      else if (!target.closest("#userChip") && menu) menu.hidden = true;
      if (target.closest("#userMenuLogout")) this.get("/api/auth/logout", { method: "POST", body: {} }).then(() => { this.doc.defaultView.location.href = "/login"; });
      if (this.addClicked(target)) return;
      if (this.trustClicked(target)) return;
      if (this.idsClicked(target)) return;
      if (this.endingsView.clicked(target)) return;
      if (this.journalClicked(target)) return;
      if (this.updateClicked(target)) return;
      if (this.versionClicked(target)) return;
      if (target.closest("[data-engine-copy-act]")) { this.copyAct(target); return; }
      // The log of an install (#227): folded to its last line, or unfolded. Its «follow the end» box is a change, below.
      const fold = target.closest('[data-engines-install-log-act="fold"]');
      if (fold) { if (this.installLog.toggle(fold.dataset.enginesInstallLogHost, "fold")) this.paintInstallLog(fold.dataset.enginesInstallLogHost); return; }
      if (target.closest("[data-engines-add-link]") && this.role === "admin") { this.add.start(); return; }
      if (target.closest("[data-engines-add-guide]") && this.role === "admin") { this.add.showGuide(); this.guideMoved(); return; }
      // «How it works» of an update (#307), in the tab of machines and versions: the block comes and goes there, the card redrawn alone.
      if (target.closest("[data-engines-update-guide]") && this.role === "admin") { this.updateGuide.toggle(); this.paintCard(); return; }
      // The card's main button and its way out of the caravan (#224): the dialog at the step the engine needs, or the removal.
      const act = target.closest("[data-engines-act]");
      if (act && this.role === "admin") {
        const row = this.engines.find((one) => one.id === act.dataset.enginesActId);
        if (act.dataset.enginesAct === "remove") this.remove(act.dataset.enginesActId);
        else if (row) this.add.startFor(row);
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
      if (this.trustInput(event.target)) return;
      if (this.endingsView.input(event.target)) return;
      if (this.addInput(event.target)) return;
      if (this.comments.input(event.target)) return;
      if (!event.target?.matches?.("[data-engines-search]")) return;
      this.list.query = event.target.value;
      this.paintRows();
    });
    // A machine chosen in the dialog: the one its scout looks at the repository on, or the one the engine is installed on; or the engine
    // of a repository that is several.
    this.doc.addEventListener("change", (event) => {
      if (this.trustInput(event.target)) return;
      if (event.target?.matches?.("[data-engine-journal-host]")) { this.journal.choose(event.target.value); return; }
      if (event.target?.dataset?.enginesInstallLogAct === "end") {
        const hostId = event.target.dataset.enginesInstallLogHost;
        if (this.installLog.followEnd(hostId, this.installLogBox(hostId), event.target.checked)) this.paintInstallLog(hostId);
        return;
      }
      // The update window (#306): the version chosen, the consent ticked — its buttons follow, the window stands.
      if (event.target?.matches?.("[data-engine-update-version]")) { this.update.choose(event.target.value); this.syncUpdateButtons(); return; }
      if (event.target?.dataset?.engineUpdateField === "agreed") { this.update.agreed = !!event.target.checked; this.syncUpdateButtons(); return; }
      const host = event.target?.dataset?.engineAddHost;
      // The machine whose scout makes a copy's snapshot and wheels, or gives an archive's wheels — "" for none (#225).
      if (event.target?.dataset?.engineCopyHost) { this.copyView.choose(event.target.dataset.engineCopyHost, event.target.value); return; }
      if (event.target?.matches?.("[data-engine-add-engine]")) this.add.choose(event.target.value);
      else if (host === "look") this.add.lookHost = event.target.value;
      else if (host === "install") this.add.installHost = event.target.value;
      else { this.addInput(event.target); return; }
      this.syncAddButtons();
    });
    // Escape closes the guide first: the steps the person left stand behind it (#254). Then the dialog, unless a write is on its way;
    // the update window the same (#306), its guide first as well (#307).
    this.doc.addEventListener("keydown", (event) => {
      if (event.key !== "Escape") return;
      // A window of the engine IDs is a dialog of its own (AliasWindow): Escape closes it, and no more.
      if (this.idWindows.isOpen) return;
      // A question of the confirm window over the update window is that window's to answer: Escape says «no» there, and closes no more.
      const asking = this.doc.getElementById?.("confirmOverlay")?.hidden === false;
      if (this.update.open) {
        if (this.update.guideOpen) { this.update.hideGuide(); this.updateGuideMoved(); }
        else if (!this.update.busy && !asking) this.update.close();
        return;
      }
      if (!this.add.open) return;
      if (this.add.guideOpen) { this.add.hideGuide(); this.guideMoved(); } else if (!this.add.busy) this.add.close();
    });
  }
}

// Entry point only; all page state belongs to EnginesPage, so a second page/test has its own.
document.addEventListener("DOMContentLoaded", async () => {
  await initLanguage(); applyTheme(); applyLanguage(); setupLangSelect(); fillVersionChipFromHealth();
  const page = new EnginesPage(document); page.bind(); onLangChange(() => { page.paint(); page.paintTrust(); page.incidents?.paint(); });
  bindIncidentsModal(document);
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  $("confirmCancel").addEventListener("click", () => settleAppConfirm(false));
  $("confirmDelete").addEventListener("click", () => { if (ui.pendingConfirm) ui.pendingConfirm(); });
  $("confirmOverlay").addEventListener("click", (e) => { if (e.target.id === "confirmOverlay") settleAppConfirm(false); });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !$("confirmOverlay").hidden) settleAppConfirm(false); });
  await page.load(); page.start(); markPageState(page.state === "read" ? "ready" : "error", page.error || "");
});
