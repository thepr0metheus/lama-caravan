// An assembly carried into an on-demand group, or out of one, by the rack's own drag (issue #456, epic #299; screen 2 of the mockup of #453,
// docs/mockups/453-on-demand-groups.html, accepted by the owner on 2026-12-02). The drag is the machine page's (machine-plan.js MachineDrag):
// a row of the list beside the lanes is taken as it is taken onto a lane — by the pointer, so a mouse and a finger alike —, and while it is
// carried over the list the place under it is this module's: a group's section takes it in, the place over its own group takes it out.
//
// What a drop does is the controller's word, said before the drop: whether the add takes an assembly into a group is the verdict the controller
// says of each assembly of the machine outside it (`admits` of `GET /api/on-demand/groups`, issue #454) — the add's own rule over the same
// reading —, so the place under the pointer says it with no request, and a drop it refuses sends nothing. What the page holds itself is only
// what is about the page: whether the assembly runs now (its words: one that runs goes on with its work, or stops), and the question before a
// running one leaves its group, for it stops.
//
// The requests are the controller's ordinary ones: `POST /api/on-demand/group/add {groupId, cellId}` takes an assembly in — a stopped one, a
// running one, one on its way up or down alike; a running one on another card the controller moves onto the group's itself —, and
// `POST /api/on-demand/group/remove {groupId, cellId}` takes it out and stops it. Neither switches the group: a group switched off stops a running
// assembly taken into it once its answers end, as it always did, and the place says so before the drop. Switching a group on — with the
// assembly taken in (`switchOn`), or with the one outside it stopped first (`group/switch` with `stopCellId`) — is the group's switch, not a drop.
import { OnDemandList } from "./on-demand-list.js";
import { errorWords, t } from "./i18n.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

/** A refused add survives redraws without displacing the target or replacing the card holder's warning. */
class DropRefusal {
  constructor(groupId, cellId, error) {
    Object.assign(this, { groupId, cellId, error });
  }

  get words() {
    return t("onDemandJoinRefused", { error: errorWords(this.error) });
  }

  html(group, card) {
    if (this.groupId !== group.id || group.member(this.cellId)) return "";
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
  constructor({ cellId = "", runs = false, over = null } = {}) {
    const place = over && over.groupId ? { groupId: String(over.groupId), way: over.way === "out" ? "out" : "in" } : null;
    Object.assign(this, { cellId: String(cellId ?? ""), runs: !!runs, over: place });
  }

  /** The same carry over another place. */
  at(over) {
    return new OnDemandCarry({ cellId: this.cellId, runs: this.runs, over });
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
  verdict(group) {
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
    if (verdict === "unknown") return t("onDemandDropUnknown");
    if (verdict === "no") return t("onDemandDropNo", { why: OnDemandCarry.why(group.admitOf(this.cellId)) });
    return t(OnDemandCarry.IN[`${group.on === false ? "off" : "on"}:${this.runs ? "runs" : "stands"}`], { card: group.cardWords });
  }

  /** The controller's refusal of an add, in the page's language where it keyed it, else its sentence as it came. */
  static why(admit) {
    return errorWords({ error: String(admit?.error || ""), key: admit?.key || "", params: admit?.params || {} });
  }

  /** The hover of a group's place: the controller's own sentence of a refusal, whole — the place says it in the page's words; "" otherwise. */
  inTitle(group) {
    return this.verdict(group) === "no" ? String(group.admitOf(this.cellId)?.error || "") : "";
  }

  /** What the place over its own group says: the way out while the pointer is elsewhere; over it, what comes of the drop — one that runs
   *  finishes its answers and stops, one that stands stays standing. */
  outWords(group) {
    if (!this.overs(group, "out")) return t("onDemandDropOutHere");
    return t(this.runs ? "onDemandDropOut" : "onDemandDropOutStands");
  }
}

/** The places beside the lanes the rack's drag carries an assembly to (machine-plan.js MachineDrag `aside`): a group's section, which takes it
 *  in, and the place over its own group, which takes it out. It holds the carry while a drag lasts (`carry`, null between two drags) and sends
 *  the drop through the view's writes (on-demand-view.js `listWrite`): one at a time per group, with fresh readings after a successful write. */
export class OnDemandDrop {
  /** `view` — the screen of the groups (on-demand-view.js OnDemandView): its reading, its writes, its question and its page. */
  constructor(view) {
    this.view = view;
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

  /** The drag took the assembly `cellId`; `facts` — what the page's builder said of it. Carried to the groups only where the list takes it: the
   *  lanes take a viewer's drag too (a start or a stop is not the account's to say there, the controller refuses it), and the groups must not. */
  take(cellId, facts = {}) {
    this.clearFeedback();
    this.carry = this.carries() ? new OnDemandCarry({ cellId, runs: OnDemandDrop.runs(facts) }) : null;
  }

  /** The place under the pointer, by the element there: `{groupId, way}` — the place over a group while one of its assemblies is carried
   *  (`out`), any item of a group's section (`in`) —, or null: nothing is carried, or the element is none of these. */
  place(el) {
    if (!this.carry) return null;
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
    const group = place?.way === "in" ? this.groupAt(place) : null;
    return !!group && this.carry.verdict(group) === "no";
  }

  /** The group of the page's machine `place` names, as the reading says it now; null for none. */
  groupAt(place) {
    const node = this.view.node?.();
    return place && node ? this.view.groups().forHost(node.id).find((one) => one.id === place.groupId) || null : null;
  }

  /** The drag is over, dropped or not: nothing is carried. */
  end() {
    this.carry = null;
  }

  /** The assembly let go over `place`. The carry is read here, before the drag lets it go (MachineDrag `up`), and what is sent comes after. What
   *  it sent and the controller took: false where nothing was sent — no such group, a drop on its own group, a verdict that refuses it, a
   *  question answered «no». */
  drop(place) {
    const carry = this.carry;
    const group = carry ? this.groupAt(place) : null;
    // A viewer's drop sends nothing, whatever began it: the controller would refuse every write of theirs anyway.
    if (!group || !this.view.admin()) return Promise.resolve(false);
    return place.way === "out" ? this.takeOut(group, carry) : this.takeIn(group, carry);
  }

  /** Only a release records a refusal. Hover and Escape never do. Use the same wording for a failed write. */
  async takeIn(group, carry, menu = null) {
    const verdict = carry.verdict(group);
    if (verdict === "same") return false;
    if (!menu) this.latest = carry;
    const show = (err) => {
      if (this.latest === carry) this.refusal = new DropRefusal(group.id, carry.cellId, err);
    };
    if (verdict === "no") {
      if (!menu) show(group.admitOf(carry.cellId));
      return false;
    }
    const key = OnDemandList.groupKey(group.id);
    const confirm = menu && carry.runs ? () => this.inQuestion(group, carry) : null;
    return this.view.listWrite(key, "/api/on-demand/group/add", { groupId: group.id, cellId: carry.cellId }, {
      ...menu, confirm, reread: true, refused: errorWords, showRefusal: menu ? undefined : show,
    });
  }

  /** Out of `group`, its own: one remove. One that runs stops — the question first, in the mockup's words; one that stands leaves with none.
   *  Where the machine did not stop it (`stopped.ok` false), that stands under the group's head: it is out of the group all the same. */
  async takeOut(group, carry, menu = null) {
    if (!group.member(carry.cellId)) return false;
    const key = OnDemandList.groupKey(group.id);
    const confirm = carry.runs ? () => this.view.ask(this.question(group, carry), { title: t("onDemandOutAskTitle"), confirmLabel: t("onDemandOutAskPress") }) : null;
    return this.view.listWrite(key, "/api/on-demand/group/remove", { groupId: group.id, cellId: carry.cellId }, {
      ...menu, confirm, reread: true,
      refused: menu ? errorWords : (err) => t("onDemandLeaveRefused", { error: errorWords(err) }),
      taken: (said) => {
        if (said?.stopped?.ok === false) {
          this.view.listWords.set(menu?.feedback ?? key, t("onDemandRemoveNotStopped", { error: String(said.stopped.error || "") }));
        }
      },
    });
  }

  /** The menu asks before moving a running assembly. A group that is off will stop it until it is switched on. */
  inQuestion(group, carry) {
    const name = this.view.name?.(carry.cellId) || carry.cellId;
    const action = t("onDemandListTransferIn");
    const words = t(group.on === false ? "onDemandListMoveOffAsk" : "onDemandListMoveAsk", { name, card: group.cardWords });
    return this.view.ask(words, { title: action, confirmLabel: action });
  }

  /** The question before a running assembly leaves its group: it finishes its answers and stops; and the group's next assembly takes the card
   *  — said only where the group is on and has another one to take it. */
  question(group, carry) {
    const name = this.view.name?.(carry.cellId) || group.name(carry.cellId) || carry.cellId;
    const others = group.cells.some((cell) => !cell.gone && String(cell.cellId) !== carry.cellId);
    return group.on !== false && others ? t("onDemandOutAsk", { name, card: group.cardWords }) : t("onDemandOutAskLast", { name });
  }
}
