import { CaravanIcon } from "./caravan-icons.js";
// #455, #467, #659. MachineRack lists each group member once, including a member holding two cards.
// The host's spare cards can form a group singly or in pairs. The controller decides admission.
// The list shares the rack's rowOf and reads the switch, holders and refusals from OnDemandGroup.
// Absences are said, never drawn as a normal value: groups not read yet, or a controller that does not answer, are a line of their own where
// the groups stand — not a machine with no group and no press to make one; a start nobody measured is said as not measured, never ≈0; a proxy
// that says nothing is a queue not counted, not a queue of nobody; an assembly the group names and the fleet does not have is said gone.
//
// An assembly gets into a group and out of it by the drag of the rack (issue #456, screen 2 of the mockup; on-demand-drop.js): every group of an
// administrator's list has a place it is dropped on while a drag carries an assembly from outside the group. The hint replaces the rows so
// the group's height stays fixed. While one of its own assemblies is carried a place over the group takes it out. The hint says the controller's
// verdict of an add (`admits`): lit where it takes it, dim where it does not — and under the pointer what the drop does, or why not.
import { OnDemandGroup, OnDemandWaits } from "./on-demand.js";
import { Button, Menu, Meter, RackLegend, Switch } from "./ui-parts.js";
import { errorWords, t } from "./i18n.js";
import { CardReserve, RamPlanAsk } from "./ram-plan.js";
import { escapeHtml } from "./utils.js";

/** One assembly of a group as the list says it: what it does now, in one word (`state`) and in its `words`. Read off the
 *  group's answer and the page's clock (OnDemandGroup's `now`), and from nothing else: the words move on the monitor's beat because the clock
 *  does, and the controller's next answer moves it again. */
export class OnDemandMember {
  /** `group` — an OnDemandGroup; `cell` — one assembly of its answer. */
  constructor(group, cell) {
    Object.assign(this, { group, cell: cell || {}, id: String(cell?.cellId || "") });
  }

  /** The order the assemblies of a group stand in (the mockup: «на карте, ждёт, стоит»): the ones on the card, the ones moving onto it or off
   *  it, the ones whose requests wait, a failed one, the ones that stand, and last one the fleet no longer has. */
  static ORDER = ["card", "leaving", "coming", "noroom", "waiting", "failed", "stand", "gone"];

  /** The look of the line by the state: a table, not a branch (machine.css `.on-demand-list-why--…`). */
  static LOOKS = { card: "card", leaving: "swap", coming: "swap", noroom: "noroom", waiting: "wait", failed: "bad", stand: "stand", gone: "gone" };

  /** What it does now, in one word. A failed start the controller says either by its mark or by the reason its requests hear (`waits`). */
  get state() {
    const { group, cell, id } = this;
    const reason = cell.waits?.reason;
    if (cell.gone) return "gone";
    if (group.failed(cell)) return "failed";
    if (reason === "failed") return cell.mark === "open" ? "card" : "stand";
    if (reason === "leaving") return "leaving";
    if (reason === "no-room") return "noroom";
    const lane = group.laneOf(id);
    if (lane?.next === id || reason === "starting" || reason === "draining") return "coming";
    if (lane?.state === "leaving" && lane.holders.length === 1) return "leaving";
    if (lane || cell.mark === "open") return "card";
    if (Number(group.queue(cell)?.waiting) > 0 || reason) return "waiting";
    return "stand";
  }

  get rank() {
    return OnDemandMember.ORDER.indexOf(this.state);
  }

  get look() {
    return OnDemandMember.LOOKS[this.state] || "stand";
  }

  get lineId() {
    return `${this.group.id}|${this.id}`;
  }

  nameMode(calling = false) {
    if (calling) return "cycle";
    if (this.state === "failed") return "status";
    return this.state === "stand" || this.state === "gone" ? "name" : "cycle";
  }

  get timeMs() {
    return this.group.now === null ? Date.now() : Math.round(this.group.now * 1000);
  }

  /** The words of each state, in the page's language. */
  static WORDS = {
    card: () => t("onDemandListOnCard"),
    leaving: () => `${t("onDemandListLeaving")} · ${t("onDemandListFinishing")}`,
    coming: (m) => `${t("onDemandListComing")} · ${m.startWords()}`,
    noroom: () => t("onDemandListNoRoom"),
    waiting: (m) => m.waitWords(),
    failed: (m) => m.group.whyWords(m.cell),
    stand: () => "",
    gone: () => t("onDemandGone"),
  };

  get words() {
    const words = OnDemandMember.WORDS[this.state](this);
    const cards = this.group.cardsOf(this.id);
    return cards.length > 1 ? `${words} · GPU ${cards.join(" + ")}` : words;
  }

  /** The hover of the line: why its requests wait or why the fleet no longer has it. */
  get title() {
    if (this.cell.gone) return String(this.cell.gone);
    return this.group.whyWords(this.cell);
  }

  /** What its last start took (OnDemandGroup.start): measured, measured before its settings changed, or never — said, never a zero. */
  startWords() {
    const took = OnDemandGroup.start(this.cell);
    if (!took) return t("onDemandStartUnmeasured");
    return t(took.stale ? "onDemandListStartStale" : "onDemandListStart", { time: OnDemandWaits.approx(took.seconds) });
  }

  /** One whose requests wait: how many and how long the oldest has waited, as the proxy counts them; the word alone where the controller says
   *  they wait and the proxy gave no count. */
  waitWords() {
    const waits = t("onDemandListWaiting");
    const n = Number(this.group.queue(this.cell)?.waiting) || 0;
    if (!(n > 0)) return waits;
    const requests = t("onDemandListRequests", { n });
    const waited = this.group.waited(this.cell);
    return `${waits} · ${waited ? t("onDemandListWaited", { requests, time: waited }) : requests}`;
  }
}

/** The memory ceilings of the assemblies that stand in the groups' sections, asked as their rows come to the list (issue #479). The question is
 *  `POST /api/cell-ram-plan` through `RamPlanAsk` and nothing else — the ceiling, its words and whether it fits are the controller's and
 *  `RamPlan`'s, this class only decides WHEN to ask and keeps the answers between two drawings of the page, which make a new list each time.
 *
 *  One question per assembly and per config on its machine: a drawing of the same row on the next tick of the polling asks nothing, and a
 *  changed config is another question. At most `LIMIT` are on the wire at once, in the order the rows came, so a list of twenty standing
 *  assemblies is not twenty requests in one breath; a question whose row has left the page before its turn is not sent (the next drawing
 *  that shows the row asks it). An answer is written into its row in place (`OnDemandList.paintCeiling`), since the list's live patch
 *  keeps an item whose key did not change. Kept by `OnDemandView`, one per page: a module-level table would outlive the tests and the page.
 *
 *  The same answer says what a start reserves on its card (`vram`) and in the machine's memory (`ram`): the machine's page lays a Qwen4 build
 *  by both (`reserve`, #574, #578), through this one queue and keeper, so an assembly is asked once for all of it. */
export class OnDemandCeilings {
  static LIMIT = 2;
  static MISSES = 4;
  static RETRY_MS = 250;

  /** `doc` — the page the rows are on; `timers` — where the next turn is scheduled; `asking` — makes the asking of one assembly;
   *  `redraw` — draws the page again, for a reserve the page lays an assembly by. */
  constructor({ doc = globalThis.document, timers = globalThis, asking = () => new RamPlanAsk(), redraw = () => {} } = {}) {
    Object.assign(this, { doc, timers, asking, redraw });
    this.laid = new Set();    // the ids the machine's page lays by the answer's reserve (`reserve`): asked with or without a row of a group
    this.asks = new Map();    // an assembly's id on its machine → its asking
    this.waiting = new Map(); // the same id → the question not sent yet, in the order its row came
    this.onWire = new Set();  // the ids whose question is on its way
    this.timer = null;
  }

  static idOf(hostId, cellId) {
    return `${hostId}|${cellId}`;
  }

  /** What the ceiling of assembly `cellId` on machine `hostId`, of the config it is saved with, says now (RamPlanAsk.ceilingLine): the question
   *  is sent in its turn, and until it is answered — or while the answer held is of another config — the line says it is on its way. */
  line(hostId, cellId, config) {
    const id = OnDemandCeilings.idOf(hostId, cellId);
    const ask = this.askOf(id);
    if (ask.holds(config, hostId, cellId)) return ask.ceilingLine();
    this.queue(id, { config, hostId, cellId });
    // A row already on the page may still wear the answer to the config before this one (the list's live patch keeps an item whose key did not
    // change): it says the new question is on its way, never the old figure under the new settings.
    for (const el of this.rows(id)) OnDemandList.paintCeiling(el, RamPlanAsk.askingLine());
    return RamPlanAsk.askingLine();
  }

  /** What the start of assembly `cellId` ("" — the launch being built) of this config reserves, `{ card, ram }`: on one of the cards `gpus`
   *  (CardReserve) and in the machine's memory (RamPlan), each null where the answer holds none; null altogether while nobody has said it —
   *  the question waits or is on its way, or it did not come through. A question that did not come through is asked again by the next
   *  drawing; a refused one (403) is not. */
  reserve(hostId, cellId, config, gpus) {
    const id = OnDemandCeilings.idOf(hostId, cellId);
    const ask = this.askOf(id);
    this.laid.add(id);
    if (ask.said === "failed" && !ask.refused) ask.forget();
    if (ask.holds(config, hostId, cellId)) return ask.answer ? { card: CardReserve.from(ask.answer, gpus), ram: ask.plan } : null;
    this.queue(id, { config, hostId, cellId });
    return null;
  }

  askOf(id) {
    if (!this.asks.has(id)) this.asks.set(id, this.asking());
    return this.asks.get(id);
  }

  queue(id, question) {
    this.waiting.set(id, { ...question, missed: 0 });
    this.wake();
  }

  wake(delay = 0) {
    if (this.timer !== null) return;
    this.timer = this.timers.setTimeout(() => this.pump(), delay);
  }

  /** Sends the next questions while there is room on the wire. A row is looked for on the page when its turn comes, not when it was drawn:
   *  the page may not have put the drawing in yet, so a row not found is looked for again `MISSES` times, `RETRY_MS` apart, and then let be —
   *  the next drawing that shows it makes the question again. */
  pump() {
    this.timer = null;
    let retry = false;
    for (const [id, question] of this.waiting) {
      if (this.onWire.size >= OnDemandCeilings.LIMIT) break;
      if (!this.shown(id)) {
        question.missed += 1;
        if (question.missed >= OnDemandCeilings.MISSES) this.waiting.delete(id);
        else retry = true;
        continue;
      }
      this.waiting.delete(id);
      this.onWire.add(id);
      this.asks.get(id).planFor(question.config, () => this.landed(id), question.hostId, question.cellId);
    }
    if (retry) this.wake(OnDemandCeilings.RETRY_MS);
  }

  /** Whether somebody waits for the answer on the page: a row of a group, or the page's own laying of the assembly. */
  shown(id) {
    return this.laid.has(id) || this.rows(id).length > 0;
  }

  rows(id) {
    return [...(this.doc?.querySelectorAll?.("[data-od-ceiling]") || [])].filter((el) => el.dataset?.odCeiling === id);
  }

  /** An answer came, or the question came to an end: the rows of the assembly say it at once, and the next one goes. */
  landed(id) {
    this.onWire.delete(id);
    const ask = this.asks.get(id);
    const line = ask?.ceilingLine();
    for (const el of this.rows(id)) OnDemandList.paintCeiling(el, line);
    // A question that did not come through changes nothing the page lays, and a drawing made for it would ask it again at once, without end.
    if (this.laid.has(id) && ask?.said !== "failed") this.redraw();
    this.wake();
  }
}

/** One clock per page. Keep the last face by assembly so a redraw during a drag or a hover can keep the same words in sight. */
class OnDemandNameClock {
  static NAME_MS = 6000;
  static CYCLE_MS = 9000;
  static pages = new WeakMap();

  static of(doc) {
    if (!this.pages.has(doc)) this.pages.set(doc, new OnDemandNameClock(doc));
    return this.pages.get(doc);
  }

  static phase(now) {
    return now % this.CYCLE_MS < this.NAME_MS ? "name" : "status";
  }

  constructor(doc) {
    this.doc = doc;
    this.phases = new Map();
    this.timer = null;
  }

  initial(id, now) {
    this.schedule(now);
    const phase = this.phases.get(id) ?? OnDemandNameClock.phase(now);
    this.phases.set(id, phase);
    return phase;
  }

  blocked() {
    return this.doc.documentElement?.classList?.contains("machine-dragging")
      || !!this.doc.querySelector('[data-t="on-demand-list-menu"] > .ui-menu-list:not([hidden]), .on-demand-list-panel');
  }

  static show(el, phase) {
    if (el.dataset.odListPhase === phase) return false;
    el.dataset.odListPhase = phase;
    return true;
  }

  cycle(el, phase, blocked) {
    const { odListWhy, odListPhase } = el.dataset;
    const held = blocked || el.closest(".ui-legend-row")?.matches(":hover, :focus-visible");
    const shown = held ? this.phases.get(odListWhy) ?? odListPhase : phase;
    this.phases.set(odListWhy, shown);
    return OnDemandNameClock.show(el, shown);
  }

  paint(el, mode, now) {
    if (mode !== "cycle") {
      this.phases.delete(el.dataset.odListWhy);
      return OnDemandNameClock.show(el, mode);
    }
    const phase = OnDemandNameClock.phase(now);
    const wrote = this.cycle(el, phase, this.blocked());
    this.schedule(now, el.dataset.odListPhase !== phase);
    return wrote;
  }

  /** Wake at the next change. While a face is held past it, check for release without waiting out the next phase. */
  schedule(now, held = false) {
    if (this.timer !== null || !this.doc.defaultView) return;
    const { NAME_MS, CYCLE_MS } = OnDemandNameClock;
    const elapsed = now % CYCLE_MS;
    const untilChange = (elapsed < NAME_MS ? NAME_MS : CYCLE_MS) - elapsed;
    this.timer = this.doc.defaultView.setTimeout(() => this.tick(), held ? Math.min(untilChange, 100) : untilChange);
  }

  tick(now = Date.now()) {
    this.timer = null;
    const names = this.doc.querySelectorAll('[data-od-list-mode="cycle"]');
    const shown = new Set();
    const phase = OnDemandNameClock.phase(now);
    const blocked = this.blocked();
    let held = false;
    for (const el of names) {
      this.cycle(el, phase, blocked);
      shown.add(el.dataset.odListWhy);
      held ||= el.dataset.odListPhase !== phase;
    }
    for (const id of this.phases.keys()) if (!shown.has(id)) this.phases.delete(id);
    if (names.length) this.schedule(now, held);
  }
}

/** The groups of one machine in the list beside its lanes: the items the list draws after its own sections, and the members it leaves to them.
 *  Made anew for every drawing of the page (topology-nodes.js machineHeadOf, by on-demand-view.js `list`), from the reading the polling holds
 *  and what the page holds between two drawings: which panel stands open, what is typed in it, which press is on the wire, what was refused,
 *  and the assembly the rack's drag carries. */
export class OnDemandList {
  static SERIES = [4, 2];

  /**
   * @param groups the machine's groups (OnDemand.forHost), in the order the controller made them
   * @param said the reading as the polling holds it (state.js `latestOnDemand`): nothing — none came back yet; `{answer: null, error}` — the
   *   controller never answered; `{answer}` — read
   * @param node the machine's node: its id and its cards (`gpus`)
   * @param admin whether the account may change groups: a viewer reads the groups with no press drawn
   * @param panels the ids of the groups whose panel of figures stands open
   * @param typed a group's id → the figures typed in its panel and not saved yet, `{sliceMinutes, waitSeconds}` as the fields hold them
   * @param busy the keys of the presses on the wire (`groupKey`, `addKey`)
   * @param words a press's key → the words of its last refusal, until the next press
   * @param blocked the groups whose last switch was refused because an outside assembly held the card
   * @param openMenu the id of the menu the operator opened; `choice` is its choice of transfers, or null
   * @param name names an assembly as the machine page names it
   * @param refusal the last refused drop, kept across redraws until dismissal or another transfer
   * @param carry the assembly the rack's drag carries and the place under the pointer (on-demand-drop.js OnDemandCarry); null while none is
   * @param facts (cellId) → the assembly as the page holds it, with its saved `slotConfig`: the config the ceiling of a standing row is asked of
   * @param ceilings the page's OnDemandCeilings: where the ceilings of the standing rows are asked and kept; none — no row says a ceiling
   */
  constructor({ groups = [], said = null, node = null, admin = false, panels = new Set(), typed = new Map(), busy = new Set(), words = new Map(),
                blocked = new Set(), openMenu = "", choice = null, name = null, carry = null, refusal = null, facts = null, ceilings = null } = {}) {
    Object.assign(this, { groups: Array.isArray(groups) ? groups : [], said, node: node || {}, admin: !!admin, panels, typed, busy, words,
                          blocked, openMenu, choice, name, carry, refusal, facts, ceilings });
  }

  /** Whether the list takes an assembly into its groups and out of them (issue #456): an administrator's, its groups read, one of them
   *  readable. One rule for the drag that carries an assembly here (on-demand-drop.js OnDemandDrop.carries) and for the grip its rows wear
   *  (machine-head.js MachineRack). */
  get carriable() {
    return this.admin && this.reading === "read" && this.groups.some((group) => !group.unreadable);
  }

  /** Whether the row of the assembly `cellId` is the one being carried: it stays where it stood, faint, until the drop. */
  carried(cellId) {
    return !!this.carry && this.carry.cellId === String(cellId ?? "");
  }

  /** The lock for a group's writes, and the feedback key for its figures, delete and drag. */
  static groupKey(groupId) {
    return `group:${groupId}`;
  }

  static switchKey(groupId) { return `switch:${groupId}`; }

  static menuKey(groupId) { return `menu:${groupId}`; }

  /** The key of the press that makes a group on card `card` of machine `hostId`: a refusal stands on the page of the machine it was asked for. */
  static addKey(hostId, card) {
    return `add:${hostId}|${card}`;
  }

  /** How far the reading came: `read`, `reading` (nothing back yet) or `silent` (the controller never answered; an answer once had is kept). */
  get reading() {
    if (!this.said) return "reading";
    return this.said.answer ? "read" : "silent";
  }

  /** The assemblies the groups take out of the list's own sections: every one a group of this machine names and the fleet still has. */
  members() {
    const ids = new Set();
    for (const group of this.groups) for (const cell of group.cells) if (!cell.gone) ids.add(String(cell.cellId));
    return ids;
  }

  /** The machine's cards no group holds, in the order the machine reported them: one press each makes a group there. */
  freeCards() {
    const held = new Set(this.groups.flatMap((group) => group.cards.map(String)));
    return (this.node.gpus || []).map((gpu) => gpu?.index).filter((index) => index !== undefined && index !== null && !held.has(String(index)))
      .map(String);
  }

  /** The colour follows the group's place in the machine's list, including groups switched off. */
  series(group) {
    return OnDemandList.SERIES[this.groups.indexOf(group) % OnDemandList.SERIES.length];
  }

  /** The card's group colour while it is on, and the name of its first resident with the count of residents. */
  cardGroup(index) {
    const card = Number(index);
    const group = this.groups.find((one) => one.cards.includes(card));
    if (!group) return null;
    const labelSeries = group.on === true ? this.series(group) : null;
    const holders = group.lanes.find((lane) => lane.card === card)?.holders;
    if (!holders?.length) return { labelSeries };
    const count = t("machineHolders", { count: holders.length });
    const first = group.name(holders[0].cellId);
    return { labelSeries, caption: first ? `${count} · ${first}` : count };
  }

  /** The assemblies of a group in the order they stand in the list (OnDemandMember.ORDER), and in the controller's order within one state. */
  ordered(group) {
    return group.cells.map((cell) => new OnDemandMember(group, cell)).sort((a, b) => a.rank - b.rank);
  }

  /** The items after the list's own sections (RackLegend rows): per group its head, its assemblies and its foot, then the presses that make a
   *  group. `rowOf(cellId)` — the list's own row of an assembly, null where the machine lists none; `cardOf(index)` — a card as the lanes name it.
   *  A machine that reported no card says nothing here while nothing is read: no group can share what it does not have. */
  items({ rowOf = () => null, cardOf = (index) => `GPU ${index}` } = {}) {
    const reading = this.reading;
    if (reading !== "read") return (this.node.gpus || []).length ? [this.noteItem(reading)] : [];
    const groups = this.groups.flatMap((group) => this.groupItems(group, rowOf, cardOf));
    if (!this.admin) return groups;
    const free = this.freeCards();
    const pairs = free.flatMap((card, i) => free.slice(i + 1).map((second) => `${card},${second}`));
    return [...groups, ...[...free, ...pairs].map((card) => this.addItem(card, cardOf))];
  }

  /** An administrator's drag shows one place per readable group: above the source group to take out, or over the target's rows to take in. */
  groupItems(group, rowOf, cardOf) {
    const members = group.unreadable ? [] : this.ordered(group);
    const verdict = this.admin && !group.unreadable ? this.carry?.verdict(group) : null;
    const out = verdict === "same" && this.carry.from([group]) ? [this.outItem(group)] : [];
    const dropping = Boolean(verdict && verdict !== "same");
    const drop = dropping ? [this.dropItem(group, members.length, verdict)] : [];
    return [...out, this.headItem(group, cardOf), ...drop,
      ...members.map((member) => this.memberItem(member, rowOf, dropping)), this.endItem(group, members.length, dropping)];
  }

  /** An item of the group's section: its look a class of the list's own (`top`, `in`, `end`: machine.css draws the section's frame by them), and
   *  the group named on it, so the section can be read as one. */
  static itemOf(group, kind, item) {
    const mark = `data-od-list-group="${escapeHtml(group.id)}"`;
    return { ...item, itemCls: `on-demand-list-item on-demand-list-item--${kind}`, itemAttrs: [item.itemAttrs, mark].filter(Boolean).join(" ") };
  }

  /** The head of a group and its controls. The key includes the markup so the live patch sees a switch made on another page. */
  headItem(group, cardOf) {
    const id = escapeHtml(group.id);
    const card = group.cards.map((index) => cardOf(index)).join(", ");
    const color = Meter.classes("ui-lane-c", { series: this.series(group) }, "On-demand group");
    const cap = `<span class="on-demand-list-cap" title="${escapeHtml(card)}">${escapeHtml(t("machineOnDemandTitle"))}`
      + `${card ? ` · <b class="${color}">${escapeHtml(card)}</b>` : ""}</span>`;
    const broken = group.unreadable ? `<p class="on-demand-list-words">${escapeHtml(t("onDemandBroken", { why: group.unreadable }))}</p>` : "";
    const refused = this.words.get(OnDemandList.groupKey(group.id));
    const words = refused ? `<p class="on-demand-list-words" role="alert" data-t="on-demand-list-refused" data-t-id="${id}">${escapeHtml(refused)}</p>` : "";
    const press = this.admin && !group.unreadable;
    const state = group.on === null ? "unknown" : group.on ? "on" : "off";
    const busy = this.busy.has(OnDemandList.groupKey(group.id));
    const status = group.unreadable ? null : this.status(group, card, state, press, busy);
    const menu = press ? this.menu(group, card, busy) : null;
    const notice = press && !this.carry && this.refusal ? this.refusal.html(group, card) : "";
    const top = cap + (status?.switch || "");
    const line = status?.line || "";
    const heading = `<div class="on-demand-list-line">${top}${menu?.html() || ""}</div>${line}`;
    const html = `<div class="on-demand-list-top" data-t="on-demand-list-group" data-t-id="${id}">`
      + `${heading}${press && this.panels.has(group.id) ? this.panel(group) : ""}${broken}${words}${notice}</div>`;
    const key = `od:${group.id}:${group.sliceMinutes}:${group.waitSeconds}:${RackLegend.sum(top + line + (menu?.contentHtml() || "") + broken + words + notice)}`;
    return OnDemandList.itemOf(group, "top", { key, html });
  }

  /** The state and what a switch would do, with the refusal and recovery choices beside the switch. */
  status(group, card, state, press, busy) {
    const id = escapeHtml(group.id);
    const name = t("onDemandListGroup", { card });
    const stateWord = state === "unknown" ? "" : t(group.on ? "onDemandListOn" : "onDemandListOff");
    const summary = state === "unknown" ? t("onDemandListSwitchUnknown")
      : t(group.on ? "onDemandListOnState" : "onDemandListOffState", { card: group.cardWords });
    const toggle = press && state !== "unknown" ? new Switch({
      on: group.on, busy, disabled: busy, label: name, title: summary,
      attrs: `data-od-list-press="switch" data-od-list-group="${id}" data-od-list-on="${!group.on}" data-t="on-demand-list-switch" data-t-id="${id}"`,
    }).html() : "";
    const mark = stateWord ? `<span class="on-demand-list-switch" data-od-list-state="${state}">${toggle}<span>${escapeHtml(stateWord)}</span></span>` : "";
    const held = group.heldBy.length ? t("onDemandListHeld", { held: OnDemandWaits.heldWords(group.heldBy) }) : "";
    const refused = this.words.get(OnDemandList.switchKey(group.id));
    const line = refused || held || (state === "unknown" ? summary : "");
    const holder = press && group.on === false && this.blocked.has(group.id) ? group.onlyHolder : null;
    return { switch: mark,
      line: (line ? `<p class="${refused || held ? "on-demand-list-words" : "on-demand-list-empty"}" data-t="on-demand-list-status"`
        + ` data-t-id="${id}" data-t-state="${state}"${refused ? ' role="alert"' : ""}>${escapeHtml(line)}</p>` : "")
        + (holder ? this.recover(group, holder, busy) : "") };
  }

  recover(group, holder, busy) {
    const id = escapeHtml(group.id);
    const cell = escapeHtml(holder.cellId);
    const press = (action, text, disabled = false, detail = "") => new Button({ text, disabled: busy || disabled, title: detail,
      attrs: `data-od-list-press="${action}" data-od-list-group="${id}" data-od-list-cell="${cell}"` }).html();
    const admit = group.admitOf(holder.cellId);
    const take = admit ? press("take-and-switch", t("onDemandListTakeOn"), admit.may !== true, admit.may === true ? "" : errorWords(admit)) : "";
    return `<div class="on-demand-list-recovery">${take}${press("stop-and-switch", t("onDemandListStopOn"))}</div>`;
  }

  /** The menu keeps the current choice under its own group. Candidate refusals are already in the group reading. */
  menu(group, card, busy) {
    const id = escapeHtml(group.id);
    const label = t("onDemandListGroup", { card });
    const open = this.openMenu === group.id;
    const way = open && this.choice?.groupId === group.id ? this.choice.way : null;
    const error = this.words.get(OnDemandList.menuKey(group.id));
    const attrs = `data-t="on-demand-list-menu" data-t-id="${id}"`;
    if (way) {
      const action = t(way === "in" ? "onDemandListTransferIn" : "onDemandListTransferOut");
      return new Menu({ label: `${action} · ${label}`, attrs, open, error, ...this.choices(group, way, label, busy) });
    }
    const figures = t("onDemandListFiguresTitle", { slice: t("onDemandMinutes", { n: group.sliceMinutes }),
                                                    wait: t("pbQueueSec", { n: String(group.waitSeconds) }) });
    return new Menu({ label, attrs, open, items: [
      { text: t("onDemandListFigures"), title: figures, disabled: busy,
        attrs: `data-od-list-press="figures" data-od-list-group="${id}" data-t="on-demand-list-figures" data-t-id="${id}"` },
      this.transferItem(group, t("onDemandListTransferIn"), label, "choose-in", { disabled: busy }),
      this.transferItem(group, t("onDemandListTransferOut"), label, "choose-out", { disabled: busy }),
      "-",
      { text: t("onDemandListDelete"), title: t("onDemandListDeleteTitle"), danger: true, disabled: busy,
        attrs: `data-od-list-press="delete" data-od-list-group="${id}" data-t="on-demand-list-delete" data-t-id="${id}"` },
    ] });
  }

  choices(group, way, label, busy) {
    const inside = way === "out";
    const rows = inside ? group.cells : group.admits;
    const items = [this.transferItem(group, t("onDemandListMenuBack"), label, "choose-back", { disabled: busy })];
    if (!rows?.length) return { items, note: t(rows === null ? "onDemandListAdmitsUnknown" : "onDemandListNoChoices") };
    for (const row of rows) {
      const cell = String(row.cellId);
      const text = this.name?.(cell) || row.name || cell;
      const detail = inside ? String(row.gone || "") : row.may === true ? "" : errorWords(row);
      items.push(this.transferItem(group, text, label, inside ? "move-out" : "move-in",
        { cell, detail, disabled: busy || (!inside && row.may !== true) }));
    }
    return { items };
  }

  transferItem(group, text, label, action, { cell = "", detail = "", disabled = false } = {}) {
    return { text, label: `${text} · ${label}`, detail, disabled,
      attrs: `data-od-list-press="${action}" data-od-list-group="${escapeHtml(group.id)}" data-ui-menu-keep-open`
        + (cell ? ` data-od-list-cell="${escapeHtml(cell)}"` : "") };
  }

  /** The panel of a group's two figures (what the window's «Изменить» held): the figures typed and not saved yet where there are some, else the
   *  group's own; the ranges the controller holds them to (OnDemandGroup.FIGURES). The form is sent by its Save or by Enter (on-demand-view.js). */
  panel(group) {
    const id = escapeHtml(group.id);
    const typed = this.typed.get(group.id) || {};
    const busy = this.busy.has(OnDemandList.groupKey(group.id));
    const field = (name, value, label, note, suffix) => {
      const range = OnDemandGroup.FIGURES[name];
      return `<div class="dlg-field"><span class="dlg-field-label">${escapeHtml(label)}</span><div class="dlg-field-box">`
        + `<input name="${name}" type="number" value="${escapeHtml(String(typed[name] ?? value))}" min="${range.min}" max="${range.max}" required data-od-list-figure="${id}">`
        + `<span class="dlg-field-suffix">${escapeHtml(suffix)}</span></div><p class="dlg-field-note">${escapeHtml(note)}</p></div>`;
    };
    const cancel = new Button({ kind: "quiet", text: t("cancel"), attrs: `data-od-list-press="cancel" data-od-list-group="${id}" data-t="on-demand-list-cancel" data-t-id="${id}"` });
    const save = new Button({ kind: "main", text: t("save"), submit: true, disabled: busy, attrs: `data-t="on-demand-list-save" data-t-id="${id}"` });
    return `<form class="on-demand-list-panel" data-od-list-form="${id}" data-t="on-demand-list-panel" data-t-id="${id}">`
      + field("sliceMinutes", group.sliceMinutes, t("onDemandWinSlice"), t("onDemandWinSliceNote"), t("onDemandMinuteShort"))
      + field("waitSeconds", group.waitSeconds, t("onDemandWinWait"), t("onDemandWinWaitNote"), t("onDemandSecondShort"))
      + `<div class="on-demand-list-panel-foot">${cancel.html()}${save.html()}</div></form>`;
  }

  /** An assembly of the group: the list's own row of it (`rowOf`) with what it does now in its name — or, for one the machine does not
   *  list (the fleet no longer has it, or its machine has not reported it), a row of its name that picks nothing. Its key says whether the row is a
   *  running one or one that stands: the two are drawn differently, and the list's live patch writes an item anew only when its key changes. */
  memberItem(member, rowOf, dropping) {
    const gone = member.state === "gone";
    const row = gone ? null : rowOf(member.id);
    const look = row ? (row.idle ? "stand" : "run") : gone ? "gone" : "unlisted";
    const base = row || this.plainRow(member, look);
    const itemAttrs = [base.itemAttrs, dropping ? "data-od-list-replaced" : ""].filter(Boolean).join(" ");
    const callInName = look === "run" && base.call ? member : null;
    const words = gone ? { under: this.goneHtml(member) }
      : { nameHtml: OnDemandList.nameHtml(member, base.name, callInName ? base.call : null, callInName ? base.callAttrs : ""),
          ...(look === "stand" ? { under: this.ceilingHtml(member) } : {}) };
    return OnDemandList.itemOf(member.group, "in", { ...base, itemAttrs, callInName,
      key: `od:${member.group.id}:${member.id}:${look}${dropping ? ":drop" : ""}`, ...words });
  }

  /** The row of an assembly the machine does not list: its name, or its id where the group names none, and no press on it. */
  plainRow(member, look) {
    const id = escapeHtml(member.id);
    return { name: String(member.cell.name || member.id), figure: "", idle: true, t: "on-demand-list-row", tId: member.id,
             attrs: `data-t="on-demand-list-row" data-t-id="${id}" data-t-state="${look}"` };
  }

  static wordsAttrs(member) {
    const title = member.title;
    return `data-od-list-why="${escapeHtml(member.lineId)}" data-t="on-demand-list-why"`
      + ` data-t-id="${escapeHtml(member.id)}" data-t-state="${member.state}"${title ? ` title="${escapeHtml(title)}"` : ""}`;
  }

  static callTitle(call) {
    return call?.on ? [call.words, call.hint].filter(Boolean).join(" · ") : "";
  }

  static nameHtml(member, name, call, callAttrs) {
    const mode = member.nameMode(call?.on);
    const phase = mode === "cycle" ? OnDemandNameClock.of(document).initial(member.lineId, member.timeMs) : mode;
    const calling = call?.on ? ' data-od-list-calling=""' : "";
    const title = OnDemandList.callTitle(call);
    return `<span class="on-demand-list-name" ${OnDemandList.wordsAttrs(member)} data-od-list-mode="${mode}" data-od-list-phase="${phase}"${calling}>`
      + `<span class="on-demand-list-model">${escapeHtml(name || "")}</span>`
      + `<span class="${OnDemandList.wordsClass(member)}"${callAttrs ? ` ${callAttrs}` : ""}`
      + `${title ? ` title="${escapeHtml(title)}"` : ""} data-od-list-words>${escapeHtml(call?.on ? call.words : member.words)}</span></span>`;
  }

  /** The line below a standing assembly's name that says the memory ceiling its machine will hold it to once it starts (issue #479): what the
   *  machine will LET it hold, not what it holds now — a standing assembly holds nothing, and a line of «from nought to the ceiling» beside
   *  the lanes was read as taken room (#478). The words are the Settings step's own (`RamPlanAsk.ceilingLine`, `RamPlan.ceilingWords`), asked
   *  once through the page's OnDemandCeilings; whether it fits stays the controller's verdict, said in the line's hover. Nothing where the
   *  page cannot ask: a viewer (the question is an administrator's, `POST /api/cell-ram-plan`), no saved config held for the assembly, or no
   *  asking given — never a line that would say «the machine did not answer» of a question nobody sent. */
  ceilingHtml(member) {
    const config = this.facts?.(member.id)?.slotConfig;
    if (!this.admin || !this.ceilings || !config) return "";
    const line = this.ceilings.line(String(this.node.id ?? ""), member.id, config);
    const id = OnDemandCeilings.idOf(String(this.node.id ?? ""), member.id);
    return `<div class="on-demand-list-why" data-od-ceiling="${escapeHtml(id)}" data-t="on-demand-list-ceiling" data-t-id="${escapeHtml(member.id)}"`
      + `${OnDemandList.ceilingMarks(line)}><span data-od-ceiling-words>${escapeHtml(OnDemandList.ceilingText(line))}</span></div>`;
  }

  /** What the line says: the sentence of whose the ceiling is and what the machine lets the assembly hold (`ceilingWords().sized`), or the
   *  state's own word where there is no ceiling. The short «memory ceiling 8.3 GB» would read as a figure of the lane. */
  static ceilingText(line) {
    return line.words ? line.words.sized : line.text;
  }

  /** The marks a ceiling line wears and rewrites with its answer: the state, whose the figure is (`data-t-whose`: named, need, promise or
   *  share — the operator's own, the machine's sum of weighed parts, a promise with room above it, the machine's share) and the whole of its
   *  words in the hover. */
  static ceilingMarks(line) {
    const whose = line.words?.whose;
    return ` data-t-state="${escapeHtml(line.state)}"${whose ? ` data-t-whose="${escapeHtml(whose)}"` : ""}${line.title ? ` title="${escapeHtml(line.title)}"` : ""}`;
  }

  /** The answer written into a line already on the page; true where something changed. */
  static paintCeiling(el, line) {
    let wrote = false;
    const mark = (name, value) => {
      if ((el.dataset[name] ?? "") === value) return;
      if (value) el.dataset[name] = value;
      else delete el.dataset[name];
      wrote = true;
    };
    mark("tState", line.state);
    mark("tWhose", line.words?.whose || "");
    if ((el.getAttribute("title") || "") !== line.title) {
      if (line.title) el.setAttribute("title", line.title);
      else el.removeAttribute("title");
      wrote = true;
    }
    const span = el.querySelector("[data-od-ceiling-words]");
    const text = OnDemandList.ceilingText(line);
    if (span && span.textContent !== text) {
      span.textContent = text;
      wrote = true;
    }
    return wrote;
  }

  /** One the fleet no longer has keeps a line below its name: there is no assembly page with a press to take it out (issue #335). */
  goneHtml(member) {
    const id = escapeHtml(member.id);
    const leave = this.admin ? new Button({ kind: "quiet", text: t("onDemandRowLeave"),
      attrs: `data-od-leave="${id}" data-od-group="${escapeHtml(member.group.id)}" data-t="on-demand-list-leave" data-t-id="${id}"` }).html() : "";
    return `<div class="on-demand-list-why ${OnDemandList.wordsClass(member)}" ${OnDemandList.wordsAttrs(member)}>`
      + `<span data-od-list-words>${escapeHtml(member.words)}</span>${leave}</div>`;
  }

  static wordsClass(member) {
    return `on-demand-list-why--${member.look}`;
  }

  /** The rack supplies the call on readings of its metrics. Between those readings the group beat keeps any call already shown. */
  static paint(el, member, call) {
    const inline = el.dataset.odListMode !== undefined;
    if (inline === (member.state === "gone")) return false; // The next list patch replaces the row with or without its leave button.
    let wrote = false;
    const span = el.querySelector("[data-od-list-words]");
    const wasCalling = el.dataset.odListCalling !== undefined;
    const calling = call?.on ?? wasCalling;
    if (calling !== wasCalling) {
      if (calling) el.dataset.odListCalling = "";
      else delete el.dataset.odListCalling;
      wrote = true;
    }
    if (call) {
      const hint = OnDemandList.callTitle(call);
      if ((span.title || "") !== hint) {
        if (hint) span.title = hint;
        else span.removeAttribute("title");
        wrote = true;
      }
    }
    const words = calling ? (call?.words ?? span.textContent) : member.words;
    if (span.textContent !== words) {
      span.textContent = words;
      wrote = true;
    }
    if (el.dataset.tState !== member.state) {
      el.dataset.tState = member.state;
      wrote = true;
    }
    const title = member.title;
    if ((el.getAttribute("title") || "") !== title) {
      if (title) el.setAttribute("title", title);
      else el.removeAttribute("title");
      wrote = true;
    }
    if (!inline) return wrote;
    const cls = OnDemandList.wordsClass(member);
    if (span.className !== cls) {
      span.className = cls;
      wrote = true;
    }
    const mode = member.nameMode(calling);
    if (el.dataset.odListMode !== mode) {
      el.dataset.odListMode = mode;
      wrote = true;
    }
    return OnDemandNameClock.of(el.ownerDocument).paint(el, mode, member.timeMs) || wrote;
  }

  /** The empty-state words leave room for a drop hint even when there are no assembly rows. */
  endItem(group, count, dropping) {
    const id = escapeHtml(group.id);
    const empty = !group.unreadable && count === 0;
    const words = empty ? `<p class="on-demand-list-empty"${dropping ? " data-od-list-replaced" : ""}>${escapeHtml(t("onDemandListEmpty"))}</p>` : "";
    const html = `<div class="on-demand-list-foot" data-t="on-demand-list-end" data-t-id="${id}" data-t-state="${empty ? "empty" : "kept"}">${words}</div>`;
    return OnDemandList.itemOf(group, "end", { key: `od-end:${group.id}:${empty ? "empty" : "kept"}`, html });
  }

  /** The hint overlays the group's rows. The title gives the full text if the list is too narrow to show it all. */
  dropItem(group, count, state) {
    const id = escapeHtml(group.id);
    const over = this.carry.overs(group, "in");
    const prompt = t(count === 0 && group.on === false ? "onDemandDropEmpty" : "onDemandDropHere");
    const words = over ? this.carry.inWords(group) : prompt;
    const title = (over && this.carry.inTitle(group)) || words;
    const message = over && state === "no"
      ? `<span class="on-demand-drop-notice" role="status">${escapeHtml(words)}</span>` : escapeHtml(words);
    const html = `<div class="on-demand-list-drop" data-od-drop="${id}" data-t="on-demand-list-drop" data-t-id="${id}" data-t-state="${state}"`
      + `${over ? " data-od-over" : ""} title="${escapeHtml(title)}">${over ? "" : `<b aria-hidden="true">${CaravanIcon.html("add")}</b> `}${message}</div>`;
    return OnDemandList.itemOf(group, "drop", { key: `od-drop:${group.id}:${state}:${RackLegend.sum(html)}`, html });
  }

  /** The place over a group that takes one of its assemblies out (issue #456): drawn only while one of them is carried, outside the group's
   *  frame and with no mark of it, so the pointer there is over no group. It says the way out, and under the pointer what the drop does: one
   *  that runs finishes its answers and stops, one that stands stays standing. */
  outItem(group) {
    const id = escapeHtml(group.id);
    const over = this.carry.overs(group, "out");
    const html = `<div class="on-demand-list-out" data-od-drop-out="${id}" data-t="on-demand-list-out" data-t-id="${id}" data-t-state="${over ? "over" : "away"}"`
      + `${over ? " data-od-over" : ""}>${escapeHtml(this.carry.outWords(group))}</div>`;
    return { key: `od-out:${group.id}:${over ? "over" : "away"}`, html, itemCls: "on-demand-list-item on-demand-list-item--out" };
  }

  /** The press that makes a group on card `card`, named as the lanes name it, with the words of its last refusal under it. */
  addItem(card, cardOf) {
    const host = String(this.node.id ?? "");
    const key = OnDemandList.addKey(host, card);
    const name = String(card).split(",").map((one) => cardOf(one)).join(" + ");
    const button = new Button({ kind: "quiet", icon: "plus", text: t("onDemandListGroup", { card: name }), title: t("onDemandListAddTitle", { card: name }),
      disabled: this.busy.has(key),
      attrs: `data-od-list-press="add" data-od-list-host="${escapeHtml(host)}" data-od-list-card="${escapeHtml(card)}" data-t="on-demand-list-add" data-t-id="${escapeHtml(card)}"` });
    const refused = this.words.get(key);
    const words = refused ? `<p class="on-demand-list-words" role="alert" data-t="on-demand-list-add-refused" data-t-id="${escapeHtml(card)}">${escapeHtml(refused)}</p>` : "";
    return { key: `od-add:${card}`, html: `<div class="on-demand-list-add">${button.html()}${words}</div>`, itemCls: "on-demand-list-item on-demand-list-item--add" };
  }

  /** Where the groups stand while they are not read: that they are being read, or that the controller does not answer — never the look of a
   *  machine with no group. */
  noteItem(reading) {
    const words = reading === "reading" ? t("onDemandReading") : t("onDemandNoAnswer", { error: String(this.said?.error || "") });
    return { key: `od-note:${reading}`, html: `<p class="ui-legend-empty on-demand-list-note" data-t="on-demand-list-note" data-t-state="${reading}">${escapeHtml(words)}</p>` };
  }
}
