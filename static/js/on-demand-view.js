import { OnDemand } from "./on-demand.js";
import { OnDemandRefusal, OnDemandStart } from "./on-demand-cell.js";
import { OnDemandDrop } from "./on-demand-drop.js";
import { OnDemandCeilings } from "./on-demand-ceilings.js";
import { OnDemandList, OnDemandMember } from "./on-demand-list.js";
import { OnDemandPlaces } from "./on-demand-member.js";
import { OnDemandTalk } from "./on-demand-talk.js";
import { BOARD_CLOCK } from "./board-clock.js";
import { BOARD_VIEW } from "./board-view.js";
import { CellMemory } from "./cell-memory.js";
import { ACTIVITY_SEEN } from "./topology-activity.js";
import { appConfirm } from "./dialogs.js";
import { errorWords, t } from "./i18n.js";
import { MachineMap } from "./machine-head.js";
import { RoomScroll } from "./room-scroll.js";
import { RUN_STRIPS } from "./run-strips.js";
import { topology, ui } from "./state.js";
import { api } from "./utils.js";

/** Reads the controller's groups, handles presses in the machine's group list and on an assembly's page, says what a person who writes to an
 *  assembly of a group is told, and updates the time readings between polls. */
export class OnDemandView {
  /**
   * @param reread () → the fleet read again (main.js: the topology): after an assembly is carried into a group or out of it, the lanes say what
   *   the move did at once
   * @param name (cellId) → an assembly as the page names it (MACHINE_PICK.shownOf): the question before one leaves its group says it so; none —
   *   the name it answers to at the entry, as the group's answer says it
   * @param patch () → the machine's page written in place, once the day its strips draw has come (run-strips.js)
   */
  constructor({ doc = document, read = () => ui.latestOnDemand, admin = () => ui.accountRole === "admin",
                 node = () => (topology?.nodes || []).find((one) => String(one.id) === String(BOARD_VIEW.machine)) || null,
                 write = (path, body) => api(path, { method: "POST", body }), ask = (words, opts) => appConfirm(words, opts),
                 refresh = async () => {}, reread = async () => {}, redraw = () => {}, name = null, facts = () => null, patch = () => {} } = {}) {
    Object.assign(this, { doc, read, admin, node, write, ask, refresh, reread, redraw, name, facts, patch });
    this.rowing = false;        // «Switch the group on» of an assembly's page is asked about, or on the wire: it is not sent twice
    // The groups in the list beside the lanes (issue #455), between two drawings of the page: OnDemandList reads them.
    this.panels = new Set();    // the ids of the groups whose panel of figures stands open
    this.typed = new Map();     // a group's id → the figures typed in its panel and not saved yet
    this.listBusy = new Set();  // the keys of the list's presses on the wire (OnDemandList.groupKey, addKey): one is not sent twice
    this.listWords = new Map(); // such a key → the words of its last refusal, until the next press of it
    this.listAsked = new Map(); // a group's id → where the last refused press asked its switch to stand (`switchRefusal`)
    this.listBlocked = new Set(); // a refused switch that offers an action for the holder named by the current reading
  }

  /** Delegate presses to the document because the board can replace the group's rows and controls. */
  bind(doc, deps = {}) {
    Object.assign(this, deps);
    this.doc = doc || this.doc;
    RUN_STRIPS.bind(this.doc, { node: () => this.node(), patch: () => this.patch() });
    if (this.preview) this.doc.addEventListener("builds-open", () => this.preview());
    this.doc.addEventListener("click", (event) => this.click(event));
    this.doc.addEventListener("submit", (event) => this.submitted(event));
    this.doc.addEventListener("input", (event) => this.typing(event));
    ACTIVITY_SEEN.add(() => this.paintList());
  }

  /** The places beside the lanes the rack's drag carries an assembly to, and the assembly it carries (issue #456; main.js tells the drag of
   *  them): made once, on the first use, and kept. Not while this module evaluates: `ON_DEMAND` is built as on-demand-view.js runs, and
   *  `OnDemandDrop` belongs to a module of the ring that leads back here (on-demand-drop.js reads i18n.js, whose graph reaches this one through
   *  form.js, remote-cells.js and topology-nodes.js), so a page entering the ring from that side would die at "Cannot access 'OnDemandDrop'
   *  before initialization" — the trap of issue #206 (machine-build.js `panel`). The late answer is the same object the early one would be. */
  get drop() { return this._drop ??= new OnDemandDrop(this); }

  /** Where what the controller says of the assemblies that stand is asked and kept (their RAM limit, what their start reserves), made on first use
   *  for the same reason as `drop`: the ring of imports. */
  get ceilings() { return this._ceilings ??= new OnDemandCeilings({ redraw: () => this.redraw() }); }

  /** Where its assemblies stood while their machine was heard (they stand there while it is silent, #737): made on first use for the same reason. */
  get places() { return this._places ??= new OnDemandPlaces(); }

  /** What the start of assembly `cellId` ("" — the launch being built) of `config` reserves on a card of machine `node` and in its memory,
   *  `{ card, ram }`, from the same asking (OnDemandCeilings.reserve, #574); null for an account that may not ask — the question is an
   *  administrator's — and while nobody has said it. */
  reserveOf(node, cellId, config, build) {
    return this.admin() ? this.ceilings.reserve(String(node.id ?? ""), cellId, config, node.gpus, build) : null;
  }

  /** The machine `node`'s groups as the list beside its lanes draws them (topology-nodes.js machineHeadOf): from the reading the polling holds,
   *  in the page's clock, with what this view holds between two drawings. */
  list(node) {
    const openMenu = this.doc.querySelector?.('[data-t="on-demand-list-menu"] > .ui-menu-list:not([hidden])')?.parentElement?.dataset?.tId;
    return new OnDemandList({ groups: node ? this.groups().forHost(node.id) : [], said: this.read(), node, admin: this.admin(),
                              panels: this.panels, typed: this.typed, busy: this.listBusy, words: this.listWords, carry: this.drop.carry, refusal: this.drop.refusal,
                              switchRefusal: (groupId) => this.switchRefusal(groupId), blocked: this.listBlocked, openMenu, ceilings: this.ceilings,
                              nameOf: (cellId) => this.name?.(cellId) || "", strips: RUN_STRIPS, places: this.places });
  }

  /** The line of each assembly of a group in the list, written in place on the monitor's beat (OnDemandList.paint): its slice counts down and its
   *  wait counts up between two readings. A line whose assembly the reading no longer names is let be — the list's next patch takes its row away.
   *  How many lines were written. */
  paintList() {
    const lines = [...(this.doc.querySelectorAll?.("[data-od-list-why]") || [])];
    const node = lines.length ? this.node?.() : null;
    if (!node) return 0;
    const groups = this.groups().forHost(node.id);
    let painted = 0;
    for (const el of lines) {
      const [groupId, cellId] = String(el.dataset?.odListWhy || "").split("|");
      const group = groups.find((one) => one.id === groupId);
      const cell = group?.member(cellId);
      if (cell && OnDemandList.paint(el, new OnDemandMember(group, cell))) painted += 1;
    }
    return painted;
  }

  /** The answer read for this page, by the controller's clock: the moments in it are its own and the proxy's, and a computer whose clock is off
   *  would count a start or a wait by its own error (board-clock.js; Routing reads the groups the same way, pool-board.js). */
  groups() {
    return OnDemand.of(this.read()?.answer, BOARD_CLOCK.now());
  }

  /** The group of machine `node` the assembly `cellId` is in; null for none — nor for a record the fleet no longer has. */
  groupOf(node, cellId) {
    return this.groups().forHost(node?.id).find((group) => { const cell = group.member(cellId); return cell && !cell.gone; }) || null;
  }

  /** What an assembly's own page says of its start, over its conversation (on-demand-cell.js): "" for nothing. */
  startHtml(cellId) {
    const node = this.node?.();
    if (!node) return "";
    const group = this.admin() ? this.groupOf(node, cellId) : null;
    const off = group?.on === false ? group : null;
    return new OnDemandStart({ cellId, refusal: OnDemandRefusal.read(node, cellId), off, refused: off ? this.switchRefusal(off.id) : "" }).html();
  }

  /** Whether the machine of this page does not answer. */
  get silent() { return this.node?.()?.online === false; }

  /** What a person who writes to the assembly `cellId` is told (on-demand-talk.js, issue #746); null — it is no member of a switched-on group,
   *  and is written to as any assembly. What it does now is its machine's own word: the group's answer calls one that still loads «on its
   *  card» too, and goes on calling so, some seconds, one that was stopped by hand. It loads through every phase of its start, the one that
   *  holds its memory already among them (`warming`): nearly the whole load of a llama-server is that one. */
  talk(cellId) {
    const node = this.node?.();
    const group = this.groupOf(node, cellId);
    if (!group) return null;
    const phase = MachineMap.phase(node.servers?.find((one) => MachineMap.idOf(one) === String(cellId)));
    // The extended group read after a reply can already confirm readiness while the page still has the previous warm-up report.
    const cell = group.member(cellId);
    const ready = cell.run?.state === "ready" && this.read()?.seen === node.lastSeen;
    return OnDemandTalk.of(group, cell, { silent: this.silent, running: ready || phase === "running", loading: !ready && CellMemory.onItsWay(phase) });
  }

  /** Dispatch the group's list controls and the press of an assembly's page. */
  click(event) {
    if (event.button) return;
    const enable = event.target.closest?.("[data-od-enable]");
    if (enable && !enable.disabled) return this.enableMember(enable.dataset.odGroup, enable.dataset.odEnable);
    const listed = event.target.closest?.("[data-od-list-press]");
    if (listed) {
      // The second click of a double press on «…»: the list has only just brought this line of the menu under the pointer (machine-builds-panel.js).
      if (event.detail > 1 && listed.closest(".ui-menu-list")) return;
      const press = OnDemandView.LIST_PRESSES[String(listed.dataset.odListPress || "")];
      if (press && this.admin() && !listed.disabled) press(this, listed.dataset);
      return;
    }
    // A gone assembly has its leave button in the group list because it has no page of its own.
    const leave = event.target.closest?.("[data-od-leave]");
    if (leave && this.admin()) this.leaveGroup(String(leave.dataset.odGroup), String(leave.dataset.odLeave));
  }

  async enableMember(groupId, cellId) {
    const group = this.listGroup(groupId);
    const key = group?.launchKey;
    const cell = group?.member(cellId);
    if (this.rowing || !key || group.on || !cell || cell.gone) return;
    this.rowing = true;
    try {
      const cards = OnDemandStart.cardNames(this.node(), group.cards);
      const words = t(OnDemandRefusal.GROUP_OFF, { cell: group.name(cellId), group: group.cardWords });
      if (!await this.ask(`${cards} · ${words}`, { danger: false, confirmLabel: t("pathEnableGroup") })) return;
      if (await this.refresh() && this.listGroup(groupId)?.launchKey === key) {
        await this.switchGroup(groupId, "switch", "", true);
      }
      this.redraw();
    } finally {
      this.rowing = false;
    }
  }

  /** Why the last press of the switch of group `groupId` was refused, "" for no refusal. It stands until the next press, and only while the group is
   *  not where that press asked it to be: one that came there since — another person's press, or this one's whose answer was lost — has nothing
   *  refused, and the refusal does not come back when the group leaves again (#737). */
  switchRefusal(groupId) {
    const key = OnDemandList.switchKey(groupId);
    if (!this.listWords.has(key)) return "";
    if (this.groups().groups.find((group) => group.id === groupId)?.on === this.listAsked.get(groupId)) {
      this.listWords.delete(key);
      this.say("");
    }
    return this.listWords.get(key) || "";
  }

  /** The refusal of a group's switch said aloud, once, as it comes, and "" when it is over. The list is drawn anew with the page, and a live region drawn
   *  with its words would say an old refusal at every drawing: the drawer draws its region empty (machine-builds-panel.js `foot`), and only this writes in it. */
  say(words) {
    const voice = this.doc.querySelector?.('[data-t="on-demand-list-voice"]');
    if (voice) voice.textContent = words;
  }

  listGroup(groupId) {
    const node = this.node();
    return node && this.admin() ? this.groups().forHost(node.id).find((group) => group.id === groupId && !group.unreadable) : null;
  }

  /** Return keyboard focus after replacing the list. Leave focus elsewhere if the operator moved it while waiting. */
  focusList(groupId, part, selector = "", options) {
    // Cancel resolves before the browser blurs the button in the now hidden confirmation.
    const active = this.doc.activeElement;
    if (active && active !== this.doc.body && !active.closest?.("#confirmOverlay[hidden]")) return;
    const root = Array.from(this.doc.querySelectorAll?.(`[data-t="${part}"]`) || []).find((el) => el.dataset.tId === groupId);
    const target = selector ? root?.querySelector(selector) : root;
    target?.focus(options);
  }

  publish(answer) {
    ui.latestOnDemand = { answer, seen: this.node()?.lastSeen, at: Date.now() };
  }

  /** First try the plain switch. Only a keyed holder refusal unlocks either single-request recovery. */
  switchGroup(groupId, action = "switch", cellId = "", intended = null) {
    if (this.drop.pending.has(cellId)) return false;
    const group = this.listGroup(groupId);
    if (!group || group.on === null) return false;
    const recovery = action !== "switch";
    if (recovery && (group.on || !this.listBlocked.has(groupId) || group.onlyHolder?.cellId !== cellId)) return false;
    const take = action === "take-and-switch";
    if (take && group.admitOf(cellId)?.may !== true) return false;
    const on = intended ?? !group.on;
    if (on === group.on) return false;
    const body = take ? { groupId, cellId, switchOn: true }
      : recovery ? { groupId, on: true, stopCellId: cellId } : { groupId, on };
    let refused = false;
    return this.listWrite(OnDemandList.groupKey(groupId), take ? "/api/on-demand/group/add" : "/api/on-demand/group/switch", body, {
      feedback: OnDemandList.switchKey(groupId),
      confirm: on ? null : () => this.ask(t("onDemandSwitchOffAsk")),
      refused: (err) => {
        refused = true;
        this.listAsked.set(groupId, on);
        if (err?.data?.key === "onDemandCardsHeld") this.listBlocked.add(groupId);
        else if (!recovery) this.listBlocked.delete(groupId);
        return errorWords(err);
      },
      taken: () => this.listBlocked.delete(groupId),
      reread: true,
      rereadOnRefusal: action === "stop-and-switch",
      focus: () => {
        this.focusList(groupId, "on-demand-list-switch");
        if (refused) this.say(this.switchRefusal(groupId));
      },
    });
  }
}

/** The presses of the groups in the list beside the lanes (issue #455), by the word on the pressed element (`data-od-list-press`), each with the
 *  element's marks: a table, not a branch. */
OnDemandView.LIST_PRESSES = {
  figures: (view, said) => view.figures(String(said.odListGroup || "")),
  cancel: (view, said) => view.figures(String(said.odListGroup || ""), false),
  delete: (view, said) => view.deleteGroup(String(said.odListGroup || "")),
  add: (view, said) => view.makeGroup(String(said.odListHost || ""), String(said.odListCard || "")),
  switch: (view, said) => view.switchGroup(said.odListGroup, "switch", "", said.odListOn === "true"),
  "take-and-switch": (view, said) => view.switchGroup(said.odListGroup, "take-and-switch", said.odListCell),
  "stop-and-switch": (view, said) => view.switchGroup(said.odListGroup, "stop-and-switch", said.odListCell),
  "end-join": (view, said) => view.endJoin(String(said.odListGroup || ""), String(said.odListCell || "")),
  // The cross goes with the words it closes. The keyboard steps to the group's «…» before the drawing, which keeps it there: a control the drawing
  // does not find again sends it to the drawer's own tab (machine-drawer.js `resume`).
  "dismiss-drop": (view, said) => {
    view.drop.clearFeedback();
    view.doc.activeElement?.blur?.();
    view.focusList(said.odListGroup, "on-demand-list-menu", "[data-ui-menu-toggle]", { preventScroll: true });
    view.redraw();
  },
};

/** The panel of a group's figures opened or closed (`open`: undefined turns it over). Closed, what was typed in it goes: «Cancel» is that. The
 *  page is drawn anew, the panel stands in the list's head of the group. */
OnDemandView.prototype.figures = function figures(groupId, open = undefined) {
  if (!groupId) return;
  const opens = open === undefined ? !this.panels.has(groupId) : !!open;
  this.listWords.delete(OnDemandList.groupKey(groupId));
  if (opens) this.panels.add(groupId);
  else {
    this.letPanelGo(groupId);
    this.doc.activeElement?.blur?.();
    this.focusList(groupId, "on-demand-list-menu", "[data-ui-menu-toggle]");
  }
  this.redraw();
  if (opens) {
    const panel = Array.from(this.doc.querySelectorAll?.('[data-t="on-demand-list-panel"]') || []).find(el => el.dataset.tId === groupId);
    if (panel) {
      RoomScroll.bring(panel.closest("[data-machine-legend]"), panel);
      panel.querySelector("input")?.focus({ preventScroll: true });
    }
  }
};

/** A figure typed in a group's panel, kept: a drawing of the page that comes before «Save» draws the panel with it, not with the group's own. */
OnDemandView.prototype.typing = function typing(event) {
  const field = event.target?.closest?.("[data-od-list-figure]");
  if (!field?.name) return;
  const groupId = String(field.dataset.odListFigure || "");
  this.typed.set(groupId, { ...(this.typed.get(groupId) || {}), [field.name]: String(field.value ?? "") });
};

/** A group's panel sent — its «Save», or Enter in a field: the two figures go to the controller in one `change`, as typed. */
OnDemandView.prototype.submitted = function submitted(event) {
  const form = event.target?.closest?.("[data-od-list-form]");
  if (!form) return;
  event.preventDefault?.();
  if (!this.admin()) return;
  const groupId = String(form.dataset.odListForm || "");
  const figure = (name) => form.querySelector?.(`[name="${name}"]`)?.value ?? this.typed.get(groupId)?.[name];
  this.saveFigures(groupId, { sliceMinutes: Number(figure("sliceMinutes")), waitSeconds: Number(figure("waitSeconds")) });
};

/** One write per group, from confirmation through the next reading. `feedback` says where the controller's refusal belongs. */
OnDemandView.prototype.listWrite = async function listWrite(key, path, body, {
  refused, taken = () => {}, feedback = key, confirm = null, reread = false, rereadOnRefusal = false, focus = null,
  showRefusal = (err) => this.listWords.set(feedback, refused(err)),
}) {
  if (this.listBusy.has(key)) return false;
  this.listBusy.add(key);
  let took = false;
  let sent = false;
  try {
    if (confirm && !(await confirm())) return false;
    if (!this.admin()) return false;
    this.listWords.delete(feedback);
    this.redraw();
    sent = true;
    try {
      const said = await this.write(path, body);
      took = true;
      taken(said);
    } catch (err) {
      showRefusal(err);
    }
    await this.refresh();
    if (reread && (took || rereadOnRefusal)) await this.reread();
    return took;
  } finally {
    this.listBusy.delete(key);
    if (sent || confirm) this.redraw();
    focus?.();
  }
};

/** What the page holds of a group's panel, let go: it is closed, and what was typed in it goes with it. */
OnDemandView.prototype.letPanelGo = function letPanelGo(groupId) {
  this.panels.delete(groupId);
  this.typed.delete(groupId);
};

/** «＋ On-demand group on GPU N»: a group on that card, with no assembly in it and the figures a group is made with — no window, it joins the
 *  list at once. The controller decides whether the card may have one (another group's card, a card the machine does not have: refused in its
 *  words, `onDemandCardTaken` in the page's). */
OnDemandView.prototype.makeGroup = async function makeGroup(hostId, card) {
  if (!hostId || card === "") return false;
  return this.listWrite(OnDemandList.addKey(hostId, card), "/api/on-demand/group/create", { hostId, cards: String(card).split(",").map(Number), cellIds: [] },
                        { refused: (err) => t("onDemandListAddRefused", { error: errorWords(err) }) });
};

/** «Save» of a group's panel: its slice and its wait in one `change`; taken, the panel closes and what was typed goes. The keyboard returns to
 *  the group's «…» after the write, as it does after «Cancel» and the list's other writes: the drawing takes the panel's button away. */
OnDemandView.prototype.saveFigures = async function saveFigures(groupId, { sliceMinutes, waitSeconds }) {
  if (!groupId) return false;
  return this.listWrite(OnDemandList.groupKey(groupId), "/api/on-demand/group/change", { groupId, sliceMinutes, waitSeconds },
                        { refused: (err) => t("onDemandListChangeRefused", { error: errorWords(err) }), taken: () => this.letPanelGo(groupId),
                          focus: () => this.focusList(groupId, "on-demand-list-menu", "[data-ui-menu-toggle]") });
};

/** «Delete the group…»: it asks first (its assemblies stay where they run), then the controller deletes it. */
OnDemandView.prototype.deleteGroup = async function deleteGroup(groupId) {
  if (!groupId || this.listBusy.has(OnDemandList.groupKey(groupId))) return false;
  if (!(await this.ask(t("onDemandDeleteAsk")))) {
    this.focusList(groupId, "on-demand-list-menu", "[data-ui-menu-toggle]");
    return false;
  }
  return this.listWrite(OnDemandList.groupKey(groupId), "/api/on-demand/group/delete", { groupId },
                        { refused: (err) => t("onDemandListDeleteRefused", { error: errorWords(err) }), taken: () => this.letPanelGo(groupId) });
};

/** «Out of the group» of the list, on a record the fleet no longer has: it has no row to be carried by (OnDemandList.goneHtml). It asks first.
 *  The controller sends no stop to one that is gone (issue #354); one that came back since the list was drawn it stops, and is asked about so. */
OnDemandView.prototype.leaveGroup = async function leaveGroup(groupId, cellId) {
  if (this.drop.pending.has(cellId) || !groupId || !cellId) return;
  const gone = !!this.groups().forHost(this.node?.()?.id).find((group) => group.id === groupId)?.member(cellId)?.gone;
  const key = OnDemandList.groupKey(groupId);
  return this.listWrite(key, "/api/on-demand/group/remove", { groupId, cellId }, {
    confirm: () => this.ask(gone ? t("onDemandLeaveGoneAsk", { id: cellId }) : t("onDemandLeaveAsk")),
    refused: (err) => t("onDemandLeaveRefused", { error: errorWords(err) }),
    taken: (said) => { if (said?.stopped?.ok === false) this.listWords.set(key, t("onDemandRemoveNotStopped", { error: String(said.stopped.error || "") })); },
  });
};

/** «Cancel» of an assembly that waits to join the group, and «Close» of a refusal somebody has read: its line goes (issue #763). Nothing of it runs for the
 *  group yet, so nothing is stopped and nothing asked. One that joined meanwhile stays where it is, and the controller says so. */
OnDemandView.prototype.endJoin = async function endJoin(groupId, cellId) {
  if (!groupId || !cellId) return false;
  return this.listWrite(OnDemandList.groupKey(groupId), "/api/on-demand/group/remove", { groupId, cellId, waiting: true },
                        { refused: errorWords, focus: () => this.focusList(groupId, "on-demand-list-menu", "[data-ui-menu-toggle]") });
};

export const ON_DEMAND = new OnDemandView();
