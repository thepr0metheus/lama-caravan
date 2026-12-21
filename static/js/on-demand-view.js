import { OnDemand } from "./on-demand.js";
import { OnDemandCellRow, OnDemandRefusal } from "./on-demand-cell.js";
import { OnDemandDrop } from "./on-demand-drop.js";
import { OnDemandCeilings, OnDemandList, OnDemandMember } from "./on-demand-list.js";
import { BOARD_VIEW } from "./board-view.js";
import { ACTIVITY_SEEN } from "./topology-activity.js";
import { appConfirm } from "./dialogs.js";
import { errorWords, t } from "./i18n.js";
import { topology, ui } from "./state.js";
import { api } from "./utils.js";

/** Reads the controller's groups, handles presses in the machine's group list and on an assembly's page,
 *  and updates the time readings between polls. */
export class OnDemandView {
  /**
   * @param reread () → the fleet read again (main.js: the topology): after an assembly is carried into a group or out of it, the lanes say what
   *   the move did at once
   * @param name (cellId) → an assembly as the page names it (MACHINE_PICK.shownOf): the question before one leaves its group says it so; none —
   *   the name it answers to at the entry, as the group's answer says it
   */
  constructor({ doc = document, read = () => ui.latestOnDemand, admin = () => ui.accountRole === "admin",
                 node = () => (topology?.nodes || []).find((one) => String(one.id) === String(BOARD_VIEW.machine)) || null,
                 write = (path, body) => api(path, { method: "POST", body }), ask = (words, opts) => appConfirm(words, opts),
                 refresh = async () => {}, reread = async () => {}, redraw = () => {}, name = null, facts = () => null } = {}) {
    Object.assign(this, { doc, read, admin, node, write, ask, refresh, reread, redraw, name, facts });
    this.rowWords = new Map();   // an assembly's id → the words of the last press on its page's row that was refused, until the next press
    this.rowing = false;
    // The groups in the list beside the lanes (issue #455), between two drawings of the page: OnDemandList reads them.
    this.panels = new Set();    // the ids of the groups whose panel of figures stands open
    this.typed = new Map();     // a group's id → the figures typed in its panel and not saved yet
    this.listBusy = new Set();  // the keys of the list's presses on the wire (OnDemandList.groupKey, addKey): one is not sent twice
    this.listWords = new Map(); // such a key → the words of its last refusal, until the next press of it
    this.listBlocked = new Set(); // a refused switch that offers an action for the holder named by the current reading
    this.listChoice = null;    // {groupId, way} while the group's menu shows transfer choices
  }

  /** Delegate presses to the document because the board can replace the group's rows and controls. */
  bind(doc, deps = {}) {
    Object.assign(this, deps);
    this.doc = doc || this.doc;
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

  /** Where the ceilings of the standing rows are asked and kept (issue #479), made on first use for the same reason as `drop`: the ring of imports. */
  get ceilings() { return this._ceilings ??= new OnDemandCeilings({ doc: this.doc, redraw: () => this.redraw() }); }

  /** What the start of assembly `cellId` ("" — the launch being built) of `config` reserves on a card of machine `node` and in its memory,
   *  `{ card, ram }`, from the same asking (OnDemandCeilings.reserve, #574); null for an account that may not ask — the question is an
   *  administrator's — and while nobody has said it. */
  reserveOf(node, cellId, config) {
    return this.admin() ? this.ceilings.reserve(String(node.id ?? ""), cellId, config, node.gpus) : null;
  }

  /** The machine `node`'s groups as the list beside its lanes draws them (topology-nodes.js machineHeadOf): from the reading the polling holds,
   *  in the page's clock, with what this view holds between two drawings. */
  list(node) {
    const openMenu = this.doc.querySelector?.('[data-t="on-demand-list-menu"] > .ui-menu-list:not([hidden])')?.parentElement?.dataset?.tId;
    return new OnDemandList({ groups: node ? this.groups().forHost(node.id) : [], said: this.read(), node, admin: this.admin(),
                              panels: this.panels, typed: this.typed, busy: this.listBusy, words: this.listWords, carry: this.drop.carry, refusal: this.drop.refusal,
                              blocked: this.listBlocked, openMenu, choice: this.listChoice, name: this.name, facts: this.facts, ceilings: this.ceilings });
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

  /** The answer read for this page, in the page's clock: the moments in it are the controller's and the proxy's, and comparing them
   *  against the page's seconds is what the model queue already does with `queue.since` (model-queue.js). */
  groups() {
    return OnDemand.of(this.read()?.answer, Date.now() / 1000);
  }

  /** The group's row of an assembly's own page (issue #335), from the same reading as the machine's list: where the assembly stands in its
   *  machine's group and the press that changes it — running or stopped alike (issue #456). "" where there is nothing to say — no machine on
   *  the page, no group read, no group on the machine. */
  rowHtml(cellId) {
    const node = this.node?.();
    if (!node) return "";
    const reading = OnDemandCellRow.read({ groups: this.groups().forHost(node.id), cellId, admin: this.admin() });
    return OnDemandCellRow.html(reading, { cellId, cards: reading ? OnDemandCellRow.cardNames(node, reading.group.cards) : "",
      refused: this.rowWords.get(String(cellId)) || (reading?.state === "in" && this.switchRefusal(reading.group.id)) || "", refusal: OnDemandRefusal.read(node, cellId) });
  }

  /** Dispatch the group's list controls and the assembly membership buttons. */
  click(event) {
    if (event.button) return;
    const toggle = this.preview && event.target.closest?.(".build-line [data-ui-menu-toggle], .build-line .ui-legend-grip");
    if (toggle && toggle.getAttribute("aria-expanded") === "true" && this.admin()) {
      this.drop.preview(toggle.closest("[data-build-id]")?.dataset.buildId);
    }
    const enable = event.target.closest?.("[data-od-enable]");
    if (enable && !enable.disabled) return this.enableMember(enable.dataset.odGroup, enable.dataset.odEnable);
    const listed = event.target.closest?.("[data-od-list-press]");
    if (listed) {
      const press = OnDemandView.LIST_PRESSES[String(listed.dataset.odListPress || "")];
      if (press && this.admin() && !listed.disabled) press(this, listed.dataset);
      return;
    }
    // A gone assembly has its leave button in the group list because it has no page of its own.
    const join = event.target.closest?.("[data-od-join]");
    if (join) {
      if (this.admin()) this.joinGroup(String(join.dataset.odGroup), String(join.dataset.odJoin));
      return;
    }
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
      const cards = OnDemandCellRow.cardNames(this.node(), group.cards);
      const words = t("onDemandStartGroupOff", { cell: cellId, group: groupId });
      if (!await this.ask(`${cards} · ${words}`, { danger: false, confirmLabel: t("pathEnableGroup") })) return;
      if (await this.refresh() && this.listGroup(groupId)?.launchKey === key) {
        await this.switchGroup(groupId, "switch", "", true);
      }
      this.redraw();
    } finally {
      this.rowing = false;
    }
  }

  switchRefusal(groupId) {
    return this.listWords.get(OnDemandList.switchKey(groupId)) || "";
  }

  listGroup(groupId) {
    const node = this.node();
    return node && this.admin() ? this.groups().forHost(node.id).find((group) => group.id === groupId && !group.unreadable) : null;
  }

  /** Return keyboard focus after replacing the list. Leave focus elsewhere if the operator moved it while waiting. */
  focusList(groupId, part, selector = "") {
    // Cancel resolves before the browser blurs the button in the now hidden confirmation.
    const active = this.doc.activeElement;
    if (active && active !== this.doc.body && !active.closest?.("#confirmOverlay[hidden]")) return;
    const root = Array.from(this.doc.querySelectorAll?.(`[data-t="${part}"]`) || []).find((el) => el.dataset.tId === groupId);
    const target = selector ? root?.querySelector(selector) : root;
    target?.focus();
  }

  chooseTransfer(groupId, way) {
    if (!this.listGroup(groupId) || this.listBusy.has(OnDemandList.groupKey(groupId))) return;
    this.listWords.delete(OnDemandList.menuKey(groupId));
    this.drop.clearFeedback();
    if (way && this.preview) this.drop.preview(null, groupId);
    this.listChoice = way ? { groupId, way } : null;
    this.redraw();
    this.focusTransfer(groupId, way);
  }

  focusTransfer(groupId, way) {
    const selector = way ? ".ui-menu-list:not([hidden]) button:not([disabled])" : "[data-ui-menu-toggle]";
    this.focusList(groupId, "on-demand-list-menu", selector);
  }

  publish(answer) {
    ui.latestOnDemand = { answer, seen: this.node()?.lastSeen, at: Date.now() };
  }

  moveAssembly(groupId, cellId, way) {
    const group = this.listGroup(groupId);
    if (!group || !cellId || this.listChoice?.groupId !== groupId || this.listChoice.way !== way) return false;
    if (way === "in" && !group.admitOf(cellId) && !this.list(this.node()).members().has(cellId)) return false;
    return this.drop.prepare(cellId, { groupId, way }, "group");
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
    return this.listWrite(OnDemandList.groupKey(groupId), take ? "/api/on-demand/group/add" : "/api/on-demand/group/switch", body, {
      feedback: OnDemandList.switchKey(groupId),
      confirm: on ? null : () => this.ask(t("onDemandSwitchOffAsk")),
      refused: (err) => {
        if (err?.data?.key === "onDemandCardsHeld") this.listBlocked.add(groupId);
        else if (!recovery) this.listBlocked.delete(groupId);
        return errorWords(err);
      },
      taken: () => this.listBlocked.delete(groupId),
      reread: true,
      rereadOnRefusal: action === "stop-and-switch",
      focus: () => this.focusList(groupId, "on-demand-list-switch"),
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
  "dismiss-drop": (view, said) => {
    view.drop.clearFeedback();
    view.redraw();
    view.focusTransfer(said.odListGroup, null);
  },
  "choose-in": (view, said) => view.chooseTransfer(said.odListGroup, "in"),
  "choose-out": (view, said) => view.chooseTransfer(said.odListGroup, "out"),
  "choose-back": (view, said) => view.chooseTransfer(said.odListGroup, null),
  "row-in": (view, said) => view.drop.prepare(said.odListCell, { groupId: said.odListGroup, way: "in" }, "row"),
  "row-out": (view, said) => view.drop.prepare(said.odListCell, { groupId: said.odListGroup, way: "out" }, "row"),
  "move-in": (view, said) => view.moveAssembly(said.odListGroup, said.odListCell, "in"),
  "move-out": (view, said) => view.moveAssembly(said.odListGroup, said.odListCell, "out"),
};

/** The panel of a group's figures opened or closed (`open`: undefined turns it over). Closed, what was typed in it goes: «Cancel» is that. The
 *  page is drawn anew, the panel stands in the list's head of the group. */
OnDemandView.prototype.figures = function figures(groupId, open = undefined) {
  if (!groupId) return;
  const opens = open === undefined ? !this.panels.has(groupId) : !!open;
  this.listWords.delete(OnDemandList.groupKey(groupId));
  if (opens) this.panels.add(groupId);
  else this.letPanelGo(groupId);
  this.redraw();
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

/** «Save» of a group's panel: its slice and its wait in one `change`; taken, the panel closes and what was typed goes. */
OnDemandView.prototype.saveFigures = async function saveFigures(groupId, { sliceMinutes, waitSeconds }) {
  if (!groupId) return false;
  return this.listWrite(OnDemandList.groupKey(groupId), "/api/on-demand/group/change", { groupId, sliceMinutes, waitSeconds },
                        { refused: (err) => t("onDemandListChangeRefused", { error: errorWords(err) }), taken: () => this.letPanelGo(groupId) });
};

/** «Delete the group…»: it asks first (its assemblies stay where they run), then the controller deletes it. */
OnDemandView.prototype.deleteGroup = async function deleteGroup(groupId) {
  if (!groupId || this.listBusy.has(OnDemandList.groupKey(groupId)) || !(await this.ask(t("onDemandDeleteAsk")))) return false;
  return this.listWrite(OnDemandList.groupKey(groupId), "/api/on-demand/group/delete", { groupId },
                        { refused: (err) => t("onDemandListDeleteRefused", { error: errorWords(err) }), taken: () => this.letPanelGo(groupId) });
};

/** «Into the group» pressed on an assembly's page (issue #335): the controller decides whether it may — its cards, one group, its name at
 *  the entry — and a refusal stands in the row in the page's language where the controller keyed it, else as it came (`errorWords`) until
 *  the next press. A press while one is on the wire is not sent twice. The row and the list redraw from a fresh reading. */
OnDemandView.prototype.joinGroup = async function joinGroup(groupId, cellId) {
  if (this.rowing || this.drop.pending.has(cellId) || !groupId || !cellId) return;
  this.rowing = true;
  this.rowWords.delete(cellId);
  try {
    await this.write("/api/on-demand/group/add", { groupId, cellId });
  } catch (err) {
    this.rowWords.set(cellId, t("onDemandJoinRefused", { error: errorWords(err) }));
  }
  await this.settled();
};

/** On an assembly's page, removal asks first and shows a failed stop in the assembly's row.
 *  For an assembly marked `gone`, the list asks to remove its record. The controller does not send a stop (issue #354).
 *  A refusal goes to the controls that sent the request. */
OnDemandView.prototype.leaveGroup = async function leaveGroup(groupId, cellId) {
  if (this.rowing || this.drop.pending.has(cellId) || !groupId || !cellId) return;
  const gone = !!this.groups().forHost(this.node?.()?.id).find((group) => group.id === groupId)?.member(cellId)?.gone;
  const path = "/api/on-demand/group/remove";
  const body = { groupId, cellId };
  const refused = (err) => t("onDemandLeaveRefused", { error: errorWords(err) });
  if (gone) {
    return this.listWrite(OnDemandList.groupKey(groupId), path, body, {
      confirm: () => this.ask(t("onDemandLeaveGoneAsk", { id: cellId })), refused,
    });
  }
  if (!(await this.ask(t("onDemandLeaveAsk")))) return;
  this.rowing = true;
  this.rowWords.delete(cellId);
  try {
    const said = await this.write(path, body);
    if (said?.stopped?.ok === false) this.rowWords.set(cellId, t("onDemandRemoveNotStopped", { error: String(said.stopped.error || "") }));
  } catch (err) {
    this.rowWords.set(cellId, refused(err));
  }
  await this.settled();
};

/** After an assembly's press, refresh the membership and redraw the page. */
OnDemandView.prototype.settled = async function settled() {
  this.rowing = false;
  await this.refresh();
  this.redraw();
};

export const ON_DEMAND = new OnDemandView();
