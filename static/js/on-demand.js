// What an on-demand group of assemblies is, and what can be said about it (issue #304, epic #299).
//
// The controller decides who starts and who gives up its place (`rust/crates/admin/src/fleet/on_demand/`). It names the waits by
// reason and figures and lets the page say them in its six languages (its own words, marks.rs:3), and it says nothing at all where a
// figure is missing — which happens more often than it looks, and every such case is named out loud, not drawn as a normal value:
// `waits.expectSeconds` is null while `lastRun.state` is not "measured" (a new assembly and one that changed its settings since are
// both without an estimate); `queue` is null while the proxy says nothing (its state file gone or older than 15 s), which is not the
// same as nobody waiting; a wait may name an assembly the group no longer has, and that is said as "an assembly outside the group".
//
// The page reads the proxy's `waitingSince` against its clock, as the model queue does. The clock comes in as `now` so the tests
// can check the words without a wall clock (scripts/test_js_on_demand.py).
import { t } from "./i18n.js";
import { QueueTime } from "./model-queue.js";

/** One assembly's wait: the controller's figures → the page's keys for the words and their holes. */
export class OnDemandWaits {
  /** `waits` — of an assembly in the group's answer; `names(cellId)` — an assembly's name by its id.
   *  null — nothing waits, or this assembly has the cards itself. An unknown reason is said, not passed over: a hole in the
   *  table shows as words, not as silence. */
  static words(waits, names) {
    if (!waits || !waits.reason) return null;
    const said = OnDemandWaits.TABLE[waits.reason];
    if (!said) return { key: "onDemandWhyUnknown", vars: { reason: String(waits.reason) } };
    return said(waits, names);
  }

  // An unmeasured or changed assembly has no estimate. Use the key that says so.
  static TABLE = {
    failed: (w) => w.error ? { key: "onDemandWhyFailed", vars: { why: String(w.error) } } : { key: "onDemandFailedTitlePlain" },
    starting: (w) => OnDemandWaits.said(w.expectSeconds, "onDemandWhyStarting", "onDemandWhyStartingNoTime"),
    draining: (w, names) => ({
      key: "onDemandWhyDraining", vars: { name: names(w.holder) },
      ...(w.why === "no-room" ? { detail: OnDemandWaits.noRoom(w) } : {}),
    }),
    leaving: (w, names) => ({ key: "onDemandWhyLeaving", vars: { name: names(w.next) } }),
    behind: (w, names) => ({ key: "onDemandWhyBehind", vars: { name: names(w.first) } }),
    free: (w) => OnDemandWaits.said(w.expectSeconds, "onDemandWhyFree", "onDemandWhyFreeNoTime"),
    "no-room": (w) => OnDemandWaits.noRoom(w),
    // An assembly outside the group holds the cards that take it (issue #333): named with its cards, never as one of the group's.
    held: (w) => ({ key: "onDemandWhyHeld", vars: { held: OnDemandWaits.heldWords(w.heldBy) } }),
  };

  static noRoom({ card }) {
    return Number.isInteger(card) && card >= 0
      ? { key: "onDemandWhyNoRoom", vars: { card } }
      : { key: "onDemandWhyNoRoomNoCard", vars: {} };
  }

  /** The assemblies outside a group that hold its cards, in words: «GPU 1 — Basalt», «GPU 0, 1 — Basalt»; one whose cards neither its
   *  settings nor its machine's report name is said with a «?» for its cards, not passed over. */
  static heldWords(heldBy) {
    return (Array.isArray(heldBy) ? heldBy : []).map((one) => {
      const cards = Array.isArray(one?.cards) ? `GPU ${one.cards.join(", ")}` : "GPU ?";
      return `${cards} — ${String(one?.name || one?.cellId || "")}`;
    }).join("; ");
  }

  /** Which of the two keys an estimate gives, and its hole filled. */
  static said(seconds, withTime, without) {
    return seconds > 0 ? { key: withTime, vars: { time: OnDemandWaits.approx(seconds) } } : { key: without, vars: {} };
  }

  /** "≈47 s" — what the assembly's last measured start took. Empty where there is no estimate; the caller says that in words,
   *  because a zero would read as a fast start: the assembly either never came up from the shelf, or changed its settings since. */
  static approx(seconds) {
    const said = Number(seconds);
    return said > 0 ? `≈${QueueTime.left(said)}` : "";
  }
}

/** One group from `GET /api/on-demand/groups`, shared by the machine's list, the assembly page and the queue on Routing. */
export class OnDemandGroup {
  /** `shown` — one record of the answer; `now` — the page's clock in seconds (the same clock the model queue reads by). */
  constructor(shown, now = null) {
    this.raw = shown || {};
    this.now = Number(now) > 0 ? Number(now) : null;
    this.cells = (Array.isArray(this.raw.cells) ? this.raw.cells : []).filter((cell) => cell && cell.cellId);
  }

  /** The two figures of a group as the controller holds them (rust/crates/admin/src/domain/on_demand.rs: `SLICES` and `SLICE_MINUTES`, `WAITS`
   *  and `WAIT_SECONDS`): the limits for the group's panel in the list beside the lanes. */
  static FIGURES = {
    sliceMinutes: { min: 1, max: 60, start: 5 },
    waitSeconds: { min: 0, max: 120, start: 10 },
  };

  get id() { return String(this.raw.id || ""); }
  get hostId() { return String(this.raw.hostId || ""); }
  get cards() { return (this.raw.cards || []).map(Number); }
  get sliceMinutes() { return Number(this.raw.sliceMinutes) || 0; }
  get waitSeconds() { return Number(this.raw.waitSeconds) || 0; }
  get switch() { return this.raw.switch || {}; }

  /** Whether the group is switched on (issue #333): true, false, or null where the answer does not say — a controller of before the
   *  switch, whose group is drawn as it always was, with no word of a state nobody gave. */
  get on() { return typeof this.raw.on === "boolean" ? this.raw.on : null; }

  /** The assemblies outside the group that hold its cards, as the controller names them: `[{cellId, name, cards}]`. */
  get heldBy() { return Array.isArray(this.raw.heldBy) ? this.raw.heldBy : []; }

  /** A holder the operator can name in a single recovery command. With several holders the controller would still refuse the switch. */
  get onlyHolder() {
    const holders = this.heldBy;
    return holders.length === 1 && holders[0]?.cellId ? holders[0] : null;
  }

  /** Each card and its swap: `[{card, state, holders: [{cellId, since}], next, since}]`. A flattened swap describes the first card. */
  get lanes() {
    const { lanes } = this.switch;
    if (Array.isArray(lanes)) return lanes.map((lane) => OnDemandGroup.lane(lane));
    return this.cards.length ? [OnDemandGroup.lane(this.switch, this.cards[0])] : [];
  }

  /** Read older single-holder answers in the same shape. An explicit empty list is the controller's word. */
  static lane(lane, card = lane.card) {
    const holders = Array.isArray(lane.holders) ? lane.holders
      : lane.holder ? [{ cellId: lane.holder, since: lane.holderSince ?? null }] : [];
    return { ...lane, card: Number(card), holders };
  }

  /** The lane `cellId` is on or comes onto, or null if it has neither place. */
  cardsOf(cellId) {
    const id = String(cellId);
    const lanes = this.lanes.filter((lane) => lane.next === id || lane.holders.some((holder) => holder.cellId === id)).map((lane) => lane.card);
    const pair = this.member(id)?.cardFit?.pair;
    return lanes.length === 2 && Array.isArray(pair) && pair.length === 2 && lanes.every((n) => pair.includes(n)) ? [...pair] : lanes;
  }

  laneOf(cellId) {
    const id = String(cellId || "");
    return id ? this.lanes.find((lane) => lane.next === id || lane.holders.some((holder) => holder.cellId === id)) || null : null;
  }

  /** A record that does not read: the answer gives it only `{id, unreadable}`. That is not an empty group — it is a broken one,
   *  and it has to be told apart from "this machine has no group". */
  get unreadable() { return this.raw.unreadable ? String(this.raw.unreadable) : ""; }

  /** An assembly of the group by its id; null when the group has it not. */
  member(cellId) {
    return this.cells.find((cell) => String(cell.cellId) === String(cellId)) || null;
  }

  /** Whether the add would take the assembly `cellId` of the group's machine, outside the group, now (`admits` of the answer, issue #454):
   *  `{cellId, may, error, key, params, cardFit}` — the add's own rule, read by the controller over the same reading, so a page that carries an
   *  assembly over the group says the controller's verdict before any request (issue #456). null — the answer says none for it: a controller
   *  of before #454 says no `admits` at all, and an assembly the last reading did not have is in none; that is no «may not». */
  admitOf(cellId) {
    return this.admits?.find((row) => String(row.cellId) === String(cellId)) || null;
  }

  /** Every candidate and the controller's verdict. Null means the controller did not send the list. */
  get admits() {
    return Array.isArray(this.raw.admits) ? this.raw.admits.filter((row) => row?.cellId) : null;
  }

  /** Missing or filtered-out members are not a confirmed empty group. */
  get completeMembers() {
    return !this.unreadable && !!this.id && !!this.hostId && Array.isArray(this.raw.cells) && this.cells.length === this.raw.cells.length;
  }

  /** A confirmation belongs to this group, membership and card assignment. Ignore transient loads and reservations:
   *  the controller checks the actual booking when asked to start. Never accept a partial reading as an empty group. */
  get launchKey() {
    if (!this.completeMembers || this.on === null || !Array.isArray(this.raw.cards) || !this.raw.cards.length
        || !this.raw.cards.every(card => Number.isInteger(card) && card >= 0)) return null;
    return JSON.stringify([this.hostId, this.id, this.on, this.cards, this.cells.map(cell => [cell.cellId, !!cell.gone]).sort()]);
  }

  /** The group's cards as the controller says them in its words: «GPU 1», «GPU 0, 1» (domain/on_demand.rs `words_of`). */
  get cardWords() {
    return `GPU ${this.cards.join(", ")}`;
  }

  /** An assembly's name by its id: the controller names a holder and a next one by id, and only the group knows their names. An
   *  assembly the group no longer has is not left unsaid — there is a word for it, or the line would carry an empty hole. */
  name(cellId) {
    const cell = this.member(cellId);
    if (cell) return String(cell.name || "");
    return cellId ? t("onDemandOutside") : "";
  }

  /** How the first card's swap reads in one word. */
  get state() { return String(this.switch.state || ""); }

  /** The proxy says nothing: its state file is gone or older than 15 s. Then every `queue` is null and nothing may be decided.
   *  This is a state of its own, not "no requests", and the page says it as one. */
  get quiet() { return this.state === "no-proxy"; }

  /** An assembly's queue as the proxy said it: `{waiting, running, waitingSince}` or null — the proxy says nothing. null and "none
   *  waits" are different facts and draw differently: silence is never a zero. */
  queue(cell) { return cell && cell.queue ? cell.queue : null; }

  /** How long the oldest waiting request of an assembly has waited; "" — none waits, or the proxy said nothing, or no clock. */
  waited(cell) {
    const queue = this.queue(cell);
    if (!queue || !(Number(queue.waiting) > 0) || !(Number(queue.waitingSince) > 0) || this.now === null) return "";
    return QueueTime.left(this.now - Number(queue.waitingSince));
  }

  /** The controller's mark is used for admission. The reason can stay visible in waits after requests can queue again. */
  failed(cell) {
    return this.on !== false && cell?.mark !== "open" && (cell?.mark === "failed" || cell?.waits?.reason === "failed");
  }

  /** Why an assembly failed to start or its requests wait, as the page's key for the words and their holes. */
  why(cell) {
    if (this.failed(cell)) return OnDemandWaits.words({ reason: "failed", error: cell.waits?.error });
    if (cell?.waits?.reason === "failed") return null;
    return OnDemandWaits.words(cell?.waits, (cellId) => this.name(cellId));
  }

  /** The group's list and the Routing queue use the same words for the wait. */
  whyWords(cell) {
    const said = this.why(cell);
    if (!said) return "";
    const words = t(said.key, said.vars);
    return said.detail ? `${words} · ${t(said.detail.key, said.detail.vars)}` : words;
  }

  /** What the assembly's last measured start took: `{seconds, stale}` or null — never measured (and never a 0 either).
   *  `stale` — the figures are those of before its settings or its machine changed: they are said as a past measurement, never as
   *  an estimate of the next start (the controller itself keeps `expectSeconds` null for those). */
  static start(cell) {
    const run = (cell && cell.lastRun) || {};
    const seconds = Number(run.healthSeconds);
    if (run.state === "measured" && seconds > 0) return { seconds, stale: false };
    return run.state === "stale" && seconds > 0 ? { seconds, stale: true } : null;
  }
}

/** The groups read off the controller: the machine's ones, and the group behind a model of Routing. */
export class OnDemand {
  /** `answer` — the body of `GET /api/on-demand/groups`; `now` — the page's clock in seconds. */
  static of(answer, now = null) {
    return new OnDemand((Array.isArray(answer?.groups) ? answer.groups : []).map((group) => new OnDemandGroup(group, now)), now);
  }

  constructor(groups, now = null) {
    this.groups = groups || [];
    this.now = Number(now) > 0 ? Number(now) : null;
  }

  /** The groups of a machine, in the order they were made (the answer gives them in that order and nothing is resorted: two
   *  pictures of one fleet say the same order). `hostId` is the board's node id; the controller canonicalises what it is
   *  given and what it keeps (`HostIds::canonical`: `"skynet"` and `"controller"` are one machine), so the comparison does the same. */
  forHost(hostId) {
    const wanted = OnDemand.hostKey(hostId);
    return this.groups.filter((group) => OnDemand.hostKey(group.hostId) === wanted);
  }

  /** The group and the assembly behind a local model of Routing, named by its router output (`out:<id>`, `ModelQueue.outputKey`):
   *  the controller says an assembly's output (`cell.output`) with the very id Routing keys its model by, so the join is the
   *  controller's and not the page guessing by name. null — the model is none of the groups'. */
  byOutput(outputId) {
    const wanted = String(outputId || "").replace(/^out:/, "");
    if (!wanted) return null;
    for (const group of this.groups) {
      const cell = group.cells.find((one) => String(one.output) === wanted);
      if (cell) return { group, cell };
    }
    return null;
  }

  /** Why the requests of Routing's model wait, in words; "" — the model is no group's assembly, or nothing waits for it. An assembly of
   *  a group switched off has no queue at all — its requests are refused at once — and that is what its line says (issue #334). */
  reason(outputId) {
    const found = this.byOutput(outputId);
    if (!found) return "";
    return found.group.on === false ? t("onDemandWhyOff") : found.group.whyWords(found.cell);
  }

  static hostKey(hostId) {
    const said = String(hostId || "").trim();
    return said === "skynet" ? "controller" : said;
  }
}

/** A missing answer, an unreadable group and a confirmed empty membership are different (#733).
 *  Keep the first live occurrence in controller order. Gone records are separate cleanup actions. */
export class OnDemandMembership {
  constructor(groups, answer) {
    this.ids = new Set();
    this.repeated = new Set();
    this.problem = answer?.ok === false || !Array.isArray(answer?.groups) || answer.groups.some(group => !group?.hostId)
      ? "machineBuildsUnknown" : "";
    for (const group of groups) {
      if (!group.completeMembers) this.problem = "machineBuildsUnknown";
      if (group.unreadable) continue;
      for (const cell of group.cells) {
        if (cell.gone) continue;
        const id = String(cell.cellId);
        if (this.ids.has(id)) this.repeated.add(cell);
        this.ids.add(id);
      }
    }
    if (this.repeated.size) this.problem = "machineBuildsConflict";
  }
}
