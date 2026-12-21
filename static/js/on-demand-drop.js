// An assembly carried into an on-demand group, or out of one, by the rack's own drag (issue #456, epic #299; screen 2 of the mockup of #453,
// docs/mockups/453-on-demand-groups.html, accepted by the owner on 2026-12-02). The drag is the machine page's (machine-plan.js MachineDrag):
// a row of the list beside the lanes is taken as it is taken onto a lane — by the pointer, so a mouse and a finger alike —, and while it is
// carried over the list the place under it is this module's: a group's section takes it in, the outside section takes a member out.
//
// #733. All three entry points use one consent and one lock per assembly, including mixed gestures.
import { MachineBuildTargets } from "./machine-build-targets.js";
import { OnDemandMove } from "./on-demand-move.js";
import { OnDemandTransfer } from "./on-demand-transfer.js";
import { OnDemandList } from "./on-demand-list.js";
import { errorWords, t } from "./i18n.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

/** A refused add survives redraws without displacing the target or replacing the card holder's warning. */
class DropRefusal {
  constructor(groupId, cellId, error, direct = false) {
    Object.assign(this, { groupId, cellId, error, direct });
  }

  get words() {
    if (this.direct) return this.error;
    return t("onDemandJoinRefused", { error: errorWords(this.error) });
  }

  html(group, card) {
    if (this.groupId !== group.id || (!this.direct && group.member(this.cellId))) return "";
    const close = new Button({ kind: "icon", icon: "close", label: t("close"),
      attrs: `data-od-list-press="dismiss-drop" data-od-list-group="${escapeHtml(group.id)}"` });
    return `<div class="on-demand-drop-notice" role="alert"><strong>${escapeHtml(card)}</strong>${close.html()}`
      + `<span>${escapeHtml(this.words)}</span></div>`;
  }
}

/** What the rack's drag carries beside the lanes, and the place under the pointer: a value made anew at each move, read by the list to draw its
 *  places (on-demand-list.js) and by the drop to decide what it sends. `runs` — whether the assembly runs now, as the page reads it
 *  (`OnDemandDrop.runs`): its words differ, never the verdict. `over` — `{groupId, way}`: `in` a group's section, `out` the place over its own
 *  group; null where the pointer is over neither. */
export class OnDemandCarry {
  constructor({ cellId = "", runs = false, over = null, list = null, snapshot = null } = {}) {
    const place = over && over.groupId ? { groupId: String(over.groupId), way: over.way === "out" ? "out" : "in" } : null;
    Object.assign(this, { cellId: String(cellId ?? ""), runs: !!runs, over: place, list });
    this.snapshot = snapshot || new Map(list?.groups.map(group => [group.id, group.launchKey]));
  }

  /** The same carry over another place. */
  at(over, list = this.list) {
    return new OnDemandCarry({ cellId: this.cellId, runs: this.runs, over, list, snapshot: this.snapshot });
  }

  /** The group of `groups` the assembly is in; null for none. A record the fleet no longer has (`gone`) is none: it has no row to be carried by. */
  from(groups) {
    return (groups || []).find((group) => {
      const cell = group.member(this.cellId);
      return !!cell && !cell.gone;
    }) || null;
  }

  /** What `group` says of the assembly: `same` — it is in it, and nothing comes of a drop there; `ok` or `no` — the controller's verdict of an add
   *  now (OnDemandGroup.admitOf); `unknown` — the answer says none for it, which is no «may not»: a drop then asks the controller, whose answer
   *  stands. */
  move(group) {
    return this.list && new OnDemandMove(this.list, this.cellId, group, "in", this.runs);
  }

  verdict(group) {
    const move = this.move(group);
    if (move) return ["refresh", "unsupported"].includes(move.decision) ? "no" : move.decision;
    if (group.member(this.cellId)) return "same";
    const admit = group.admitOf(this.cellId);
    if (!admit) return "unknown";
    return admit.may === true ? "ok" : "no";
  }

  /** Whether the pointer stands over `group`'s place of way `way`. */
  overs(group, way) {
    return !!this.over && this.over.groupId === group.id && this.over.way === way;
  }

  /** What comes of a drop the controller takes, by whether the group is switched off and whether the assembly runs: a table, not a branch. A group
   *  that does not say whether it is on (a controller of before the switch, #333) worked as one switched on. */
  static IN = {
    "on:stands": "onDemandDropIn",
    "on:runs": "onDemandDropInRuns",
    "off:stands": "onDemandDropInOff",
    "off:runs": "onDemandDropInOffRuns",
  };

  /** What a group's place of taking in says while the assembly is carried over it, in the page's language: where the controller takes it, what
   *  comes of the drop; where it does not, why — its words, the page's own where it keyed them (`onDemandJoin*`, `onDemandCardsHeld`); where it
   *  said nothing, that it answers the drop. "" over its own group. */
  inWords(group) {
    const verdict = this.verdict(group);
    if (verdict === "same") return "";
    if (verdict === "reading") return t("onDemandReading");
    if (verdict === "unknown") return t("onDemandDropUnknown");
    if (verdict === "no") return t("onDemandDropNo", { why: this.move(group)?.reason || OnDemandCarry.why(group.admitOf(this.cellId)) });
    const move = this.move(group);
    const runs = move?.transfer ? move.runs : this.runs;
    return t(OnDemandCarry.IN[`${group.on === false ? "off" : "on"}:${runs ? "runs" : "stands"}`], { card: group.cardWords });
  }

  /** The controller's refusal of an add, in the page's language where it keyed it, else its sentence as it came. */
  static why(admit) {
    return errorWords({ error: String(admit?.error || ""), key: admit?.key || "", params: admit?.params || {} });
  }

  /** The hover of a group's place: the controller's own sentence of a refusal, whole — the place says it in the page's words; "" otherwise. */
  inTitle(group) {
    if (this.move(group)?.transfer) return this.verdict(group) === "no" ? this.move(group).reason : "";
    return this.verdict(group) === "no" ? String(group.admitOf(this.cellId)?.error || "") : "";
  }

  /** What the place over its own group says: the way out while the pointer is elsewhere; over it, what comes of the drop — one that runs
   *  finishes its answers and stops, one that stands stays standing. */
  outWords(group) {
    if (!this.overs(group, "out")) return t("onDemandDropOutHere");
    const run = group.member(this.cellId)?.run;
    const runs = run ? run.state !== "stopped" : this.runs;
    return t(runs ? "onDemandDropOut" : "onDemandDropOutStands");
  }
}

/** The places beside the lanes the rack's drag carries an assembly to (machine-plan.js MachineDrag `aside`): a group's section, which takes it
 *  in, and the outside section, which takes it out. It holds the carry while a drag lasts (`carry`, null between two drags) and sends
 *  the drop through the view's writes: one at a time per group, with fresh readings after a successful write. */
export class OnDemandDrop {
  /** `view` — the screen of the groups (on-demand-view.js OnDemandView): its reading, its writes, its question and its page. */
  constructor(view) {
    this.view = view;
    this.pending = new Set();
    this.clearFeedback();
    this.carry = null;
  }

  /** A late write belongs to its own drag, never to a newer attempt or its cancellation. */
  clearFeedback() {
    this.latest = null;
    this.refusal = null;
  }

  /** Whether the drag may carry an assembly beside the lanes now: the list of this page takes assemblies into its groups and out of them
   *  (OnDemandList.carriable). Any assembly of the machine: running, stopped, on its way up or down. */
  carries() {
    const node = this.view.node?.();
    return !!node && this.view.list(node).carriable;
  }

  /** Whether an assembly runs now, as the page reads what its builder said of it (MACHINE_PICK.cells): on the lanes or on its way up
   *  (MachineMap.groupOf), and no stop asked of it — one whose stop is under way is said as one that stands, which it is about to. */
  static runs(facts) {
    return ["holds", "coming"].includes(String(facts?.group || "")) && String(facts?.motion || "") !== "stop";
  }

  // Remember the original route while the controller reads the current permissions.
  preview(cellId, groupId = null, list = this.view.list(this.view.node())) {
    const routes = new Map(list.groups.map(group => [group.id, group.launchKey]));
    const source = new Map();
    for (const group of list.groups) {
      for (const cell of group.cells) if (!cell.gone) source.set(cell.cellId, group.id);
    }
    this.intent = { cellId, groupId, routes, source, host: list.node.id, pick: this.view.selection?.(), ready: this.view.preview() };
    return this.intent;
  }

  async fresh(cellId, place, menu, show) {
    const view = this.view;
    const intent = this.intent || this.preview(cellId);
    const changed = t("onDemandTransferChanged", { cell: cellId });
    if (!await intent.ready) {
      show(view.read()?.error ? t("onDemandNoAnswer", { error: view.read().error }) : changed);
      return null;
    }
    const move = this.read(cellId, place);
    const selected = menu ? intent.groupId === place.groupId && view.listChoice?.way === place.way : intent.cellId === cellId;
    if (this.intent !== intent || !selected || view.selection?.() !== intent.pick || !move || move.same
        || intent.host !== move.list.node.id || intent.source.get(cellId) !== move.source?.id
        || [move.group, move.source].some(g => g && intent.routes.get(g.id) !== g.launchKey)) {
      show(changed);
      return null;
    }
    return move;
  }

  /** The drag took the assembly `cellId`; `facts` — what the page's builder said of it. Carried to the groups only where the list takes it: the
   *  lanes take a viewer's drag too (a start or a stop is not the account's to say there, the controller refuses it), and the groups must not. */
  take(cellId, facts = {}) {
    if (this.pending.has(cellId)) return;
    this.clearFeedback();
    const list = this.view.list(this.view.node?.());
    this.carry = list?.carriable
      ? new OnDemandCarry({ cellId, runs: OnDemandDrop.runs(facts), list }) : null;
    if (this.carry && this.view.preview) this.preview(cellId, null, list);
  }

  /** The whole section owns its interior gaps. A drop outside names the source of this drag. */
  place(el, y) {
    if (!this.carry) return null;
    const list = el?.closest?.("[data-machine-legend]");
    if (list && Number.isFinite(y)) {
      const section = MachineBuildTargets.at(list, y);
      if (!section) return null;
      if (section.groupId) return { groupId: section.groupId, way: "in" };
      const source = this.carry.from(this.carry.list.groups);
      return source ? { groupId: source.id, way: "out" } : null;
    }
    const out = el?.closest?.("[data-od-drop-out]");
    if (out) return { groupId: String(out.dataset?.odDropOut || ""), way: "out" };
    const section = el?.closest?.("[data-od-list-group]");
    return section ? { groupId: String(section.dataset?.odListGroup || ""), way: "in" } : null;
  }

  /** The pointer moved over `place`, or over none of these (null): the list says it at the drag's next drawing of the page. Whether that place
   *  refuses the assembly — a group whose verdict is «no»: the tag under the pointer says it too. */
  hover(place) {
    if (!this.carry) return false;
    this.carry = this.carry.at(place);
    if (place?.way !== "in") return false;
    const list = this.carry.list.said === this.view.read() ? this.carry.list : this.view.list(this.view.node());
    const group = list.groups.find(g => g.id === place.groupId);
    return !!group && this.carry.at(place, list).verdict(group) === "no";
  }

  /** The drag is over, dropped or not: nothing is carried. */
  end() {
    this.carry = null;
  }

  /** The assembly let go over `place`. The carry is read here, before the drag lets it go (MachineDrag `up`), and what is sent comes after. What
   *  it sent and the controller took: false where nothing was sent — no such group, a drop on its own group, a verdict that refuses it, a
   *  question answered «no». */
  drop(place) {
    if (!this.carry || !place) return Promise.resolve(false);
    return this.prepare(this.carry.cellId, place, "drag", this.carry);
  }

  read(cellId, place, carry) {
    const view = this.view;
    const node = view.node?.();
    if (!node || !view.admin()) return null;
    const list = view.list(node);
    const group = list.groups.find(item => item.id === place.groupId);
    if (!group) return null;
    const runs = carry && !view.preview ? carry.runs : OnDemandDrop.runs(view.facts?.(cellId));
    return new OnDemandMove(list, cellId, group, place.way, runs);
  }

  async prepare(cellId, place, origin, carry = null) {
    const view = this.view;
    if (!cellId || this.pending.has(cellId) || view.rowing) return false;
    let move = this.read(cellId, place, carry);
    if (!move) {
      if (view.admin()) await view.refresh();
      return false;
    }
    if (move.same) return false;
    const keys = new Set([move.group, move.source].filter(Boolean).map(g => OnDemandList.groupKey(g.id)));
    if ([...keys].some(key => view.listBusy.has(key))) return false;
    const menu = origin === "group";
    const fromGrip = origin === "row" && view.doc.querySelector?.(".build-line .ui-menu-list[data-from-grip] [data-od-list-press]:focus");
    const key = menu ? OnDemandList.menuKey(place.groupId) : OnDemandList.groupKey(place.groupId);
    const token = this.latest = {};
    this.refusal = null;
    view.listWords.delete(key);
    const show = (words, direct = true) => {
      if (menu) view.listWords.set(key, direct ? words : errorWords(words));
      else if (this.latest === token) this.refusal = new DropRefusal(place.groupId, cellId, words, direct);
    };
    this.pending.add(cellId);
    for (const lock of keys) view.listBusy.add(lock);
    try {
      const changed = t("onDemandTransferChanged", { cell: cellId });
      if (view.preview) {
        move = await this.fresh(cellId, place, menu, show);
        if (!move) return false;
      }
      if (carry?.list && (carry.from(carry.list.groups)?.id !== move.source?.id
          || [move.group, move.source].some(group => group && carry.snapshot.get(group.id) !== group.launchKey))) {
        show(changed);
        return false;
      }
      if (move.decision !== "ok") {
        if (move.decision === "no" && !move.transfer) show(move.preview, false);
        else show(move.reason);
        if (!view.preview && (move.decision === "refresh" || move.preview?.key === "onDemandTransferBusy")) await view.refresh();
        return false;
      }
      const stamp = move.stamp(view);
      const body = structuredClone(move.command[1]);
      if (!await move.question(view)) return false;
      if (this.read(cellId, place, carry)?.stamp(view) !== stamp) {
        show(changed);
        return false;
      }
      if (!move.transfer) return await this.ordinary(move, body, show, key);
      const result = await new OnDemandTransfer(view, move, body).send();
      if (result.refusal) show(result.refusal);
      return result.saved;
    } finally {
      this.pending.delete(cellId);
      for (const lock of keys) view.listBusy.delete(lock);
      view.redraw();
      if (menu) view.focusTransfer(place.groupId, place.way);
      if (origin === "row") {
        const button = Array.from(view.doc.querySelectorAll(".build-line [data-machine-pick]")).find(b => b.dataset.machinePick === cellId);
        button?.closest(".build-line")?.querySelector(fromGrip ? ".ui-legend-grip" : "[data-ui-menu-toggle]")?.focus({ preventScroll: true });
      }
    }
  }

  async ordinary(move, body, show, key) {
    const view = this.view;
    const [action] = move.command;
    let saved = false;
    let uncertain = false;
    try {
      const result = await view.write("/api/on-demand/group/" + action, body);
      saved = result?.ok === true;
      uncertain = !saved;
      if (move.out && result?.stopped?.ok === false) {
        view.listWords.set(key, t("onDemandRemoveNotStopped", { error: String(result.stopped.error || "") }));
      }
    } catch (err) {
      if (!err?.data) uncertain = true;
      else if (move.out) show(t("onDemandLeaveRefused", { error: errorWords(err) }));
      else show(err, false);
    }
    const fresh = await OnDemandTransfer.reconcile(view, saved || uncertain);
    if (uncertain && !fresh) show(t("buildMoveUnknown"));
    return saved;
  }
}
