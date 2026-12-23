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
import { escapeHtml } from "./utils.js";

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
    // The groups of its machine, itself among them (OnDemand): a machine makes one start at a time, whichever group asks for it.
    this.onMachine = [this];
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

  /** Whether an assembly outside the group holds `card`: the rule's pass does not touch it (`shares`, rust/crates/admin/src/fleet/on_demand/plan.rs). */
  heldOutside(card) { return this.heldBy.some((holder) => holder.cards?.includes(card)); }

  /** Since when the rule is free to decide who leaves the group's cards, seconds; Infinity — it decides nothing now (`quiet`,
   *  rust/crates/admin/src/fleet/on_demand/plan.rs): a start is under way on the machine, or an assembly is on its way onto the group's card from one
   *  outside it. It is free anew when a start or a stop is over, and the controller keeps the last of them (`history`). */
  get openSince() {
    const busy = this.onMachine.some((group) => group.lanes.some((lane) => lane.state === "starting"))
      || this.lanes.some((lane) => lane.state === "leaving" && !this.cards.includes(lane.card));
    const over = this.onMachine.flatMap((group) => group.switch.history || []).flatMap((swap) => [swap.readyAt, swap.failedAt, swap.stoppedAt]);
    return busy ? Infinity : Math.max(0, ...over.map((at) => Number(at) || 0));
  }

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

  /** The messages of the machine's page in an assembly's queue (`queue.page`, issue #746), which the proxy's requests do not have: how many the
   *  model answers, how many wait and how long the first of them has, in seconds. null — none waits or is answered, or nobody says. */
  fromPage(cell) {
    const page = this.queue(cell)?.page;
    return page ? { running: page.running, waiting: page.waiting, waited: this.now - page.waitingSince } : null;
  }

  /** The controller's mark is used for admission. The reason can stay visible in waits after requests can queue again. */
  failed(cell) {
    return this.on !== false && cell?.mark !== "open" && (cell?.mark === "failed" || cell?.waits?.reason === "failed");
  }

  /** Why an assembly failed to start or its requests wait, as the page's key for the words and their holes. */
  why(cell) {
    if (this.failed(cell)) return OnDemandWaits.words({ reason: "failed", error: cell.waits?.error });
    if (cell?.waits?.reason === "failed") return null;
    // `free` of a card somebody is on: there is room by the figures, or nobody weighed it, and then the room is no fact to say.
    const place = cell?.waits?.reason === "free" ? new OnDemandPlace(this, cell) : null;
    if (place?.blind) return { key: "onDemandWhyBeside", vars: { names: place.names } };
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

/** Where a request takes an assembly of a group, who is on that card now, and what the controller's rule does with them (issue #746): `CardShare::step`,
 *  rust/crates/rules/src/on_demand.rs, and `release_for_pair`, rust/crates/admin/src/fleet/on_demand/pairs.rs. The page makes no rule of its own: it
 *  reads the figures of the last runs as the rule does (`OnDemandSwap.weighed`), in the rule's order, so that no word of it promises more. */
export class OnDemandPlace {
  constructor(group, cell) {
    this.cell = cell;
    this.cards = OnDemandPlace.cards(group, cell);
    const lanes = group.lanes.filter((lane) => this.cards.includes(lane.card));
    const holders = lanes.flatMap((lane) => lane.holders.map((holder) => holder.cellId));
    const ids = new Set(holders.length ? holders : lanes.map((lane) => lane.next).filter(Boolean));
    ids.delete(cell.cellId);
    // Who is there; else who comes there.
    this.others = [...ids].map((id) => ({ name: group.name(id), cell: group.member(id), on: holders.includes(id) })).filter(({ name }) => name);
  }

  /** The two cards of its model, in the model's order; every card that takes it, where all of them are taken: the rule goes over each and clears
   *  the first it can; else the one the controller names: the assembly is there, comes there, or finds it free. */
  static cards(group, cell) {
    const { cardFit, goes, waits } = cell;
    if (OnDemandPlace.paired(cell)) return cardFit.pair;
    const taken = goes?.reason === "busy" ? group.cards.filter((card) => cardFit?.takes?.includes(card) && !group.heldOutside(card)) : [];
    const card = goes?.card ?? waits?.card;
    return taken.length ? taken : Number.isInteger(card) ? [card] : group.cards;
  }

  /** Whether the model of `cell` takes two cards. */
  static paired(cell) { return Array.isArray(cell?.cardFit?.pair); }

  get names() { return this.others.map(({ name }) => name).join(", "); }

  /** A model of two cards is among them: its cards are cleared for it, and of it, by the pauses alone, with no figure weighed. */
  get pairs() { return [this.cell, ...this.others.map((one) => one.cell)].some(OnDemandPlace.paired); }

  /** The card is given up whatever the figures are: the controller has decided it, or a model of two cards is there or comes. */
  get cleared() { return this.cell.waits?.reason === "draining" || this.pairs; }

  /** What the assembly needs is not known, and the rule starts it beside whoever is there: no measured room is no refusal (`Room::takes`). */
  get blind() { return this.others.length > 0 && !this.cleared && !OnDemandSwap.weighed(this.cell); }

  /** Those the rule never takes off: what they hold is not known (`ShareFacts::measured`). One still coming is measured once it is there, and one
   *  that gives its card up already goes, whatever was saved meanwhile. */
  get kept() {
    return this.cleared ? [] : this.others.filter(({ cell, on }) => on && !OnDemandSwap.weighed(cell) && cell?.waits?.reason !== "leaving");
  }
}

/** When the card comes to an assembly whose requests wait for a card of its group (issue #743, variant «В» of its mock-ups): the strip in
 *  the panel of its model on Routing. The page makes no rule of its own. It reads the controller's rule (`CardShare::step`,
 *  rust/crates/rules/src/on_demand.rs, through `Stay::free_at`): a resident gives its place up only with no answer and no queue, not before
 *  its slice (`sliceMinutes`) has run since it came onto the card (`switch.lanes[].holders[].since`), and not before its agent has been
 *  quiet `waitSeconds` since its last answer (issue #744). So while the slice runs the strip counts down to that moment, «not sooner than»;
 *  after it, the end of an answer is not known before it comes, and the strip names the resident and the pause with no countdown. A group of
 *  two cards is weighed card by card, as the rule's pass goes over them, and the strip names the card that frees first.
 *  Once the start is under way the strip is its load alone: the answer does not say whether another assembly left the card for it
 *  (the coordinator's choice of 2026-12-22, recorded in the merge request). */
export class OnDemandSwap {
  // The parts' widths while the assembly waits: not times — the answer's end is not known — so the figures are said in words.
  static GROW = { slice: 5, answer: 3, load: 2 };
  // How long after the rule can weigh a resident its swap may still be on its way to the page, seconds: three readings of the groups (`ON_DEMAND_BEAT_MS`).
  static LATE = 15;

  constructor(fields) { Object.assign(this, fields); }

  /** The strip of `cell`, an assembly of `group`; null — no swap to say: the group is off or its start failed, its wait is none of the
   *  three, a figure is missing (the page's clock, the card, the slice, the pause, a resident's arrival or its answers), or no card that
   *  takes it has a resident the rule moves for it. Then the line of why it waits stays as it was. */
  static of(group, cell) {
    const waits = OnDemandSwap.waits(group, cell);
    if (waits?.reason === "starting") return OnDemandSwap.loading(group, waits.card, waits);
    const slice = group.sliceMinutes * 60;
    // The controller holds the card for it already: the pause is over, the resident finishes its answers, and then the start comes.
    if (waits?.reason === "draining" && slice > 0) return new OnDemandSwap({ card: waits.card, phase: "answer", slice, wait: 0,
      holder: group.name(waits.holder), expect: OnDemandSwap.seconds(waits.expectSeconds) });
    const terms = OnDemandSwap.terms(group, cell);
    if (!terms) return null;
    // The resident the rule can move first, of all the cards it may clear for the assembly: none of them gives its place up sooner.
    const first = OnDemandSwap.cards(group, cell).flatMap((card) => OnDemandSwap.movable(group, card, terms) || [])
      .sort((a, b) => a.freeAt - b.freeAt || a.since - b.since || String(a.cellId).localeCompare(String(b.cellId)))[0];
    if (!first) return null;
    const held = Math.max(0, group.now - first.since);
    const start = OnDemandGroup.start(cell);
    return new OnDemandSwap({ card: first.card, phase: held < slice ? "slice" : "answer", slice, held, left: first.freeAt - group.now, wait: terms.wait,
      holder: group.name(first.cellId), expect: start && !start.stale ? start.seconds : null });
  }

  /** Whether the rule moves nobody for `cell`, which has no room: it has weighed whom it would move on every card that takes `cell`, and the room is
   *  not enough (issue #746). The strip is gone then, in the same drawing: `movable` decides for both. False wherever it has not weighed them. */
  static keeps(group, cell) {
    const terms = OnDemandSwap.terms(group, cell);
    const cards = terms ? OnDemandSwap.cards(group, cell) : [];
    // A card another assembly waits for longer: its turn comes, and then the one of `cell`.
    return cards.length > 0 && cards.length === OnDemandSwap.takes(group, cell).length && cards.every((card) => OnDemandSwap.movable(group, card, terms) === null);
  }

  /** What `cell` waits for; null — nothing to draw: the group is off, the start of `cell` failed, or the page has no clock or no card. */
  static waits(group, cell) {
    const waits = cell?.waits;
    return waits && group.now !== null && group.on !== false && !group.failed(cell) && Number.isInteger(waits.card) && waits.card >= 0 ? waits : null;
  }

  /** What the rule goes by while `cell` waits for room: how long a resident keeps its place (`slice`, `wait`), and since when it has been asked for one
   *  (`asked`: Infinity where nobody says). null — `cell` waits for something else, or the answer has no such figure. */
  static terms(group, cell) {
    const { sliceMinutes, raw: { waitSeconds: wait } } = group;
    const known = OnDemandSwap.waits(group, cell)?.reason === "no-room" && sliceMinutes > 0 && Number.isFinite(wait);
    return known ? { slice: sliceMinutes * 60, wait, asked: cell.queue?.waitingSince ?? Infinity } : null;
  }

  /** The cards the rule may clear for `cell`, which has no room. `waits` names the first busy card, whichever frees first. The rule's pass (`shares`,
   *  rust/crates/admin/src/fleet/on_demand/plan.rs) gives a card to the assembly that waits for it longest: the one whose own `waits` says `no-room`
   *  or `draining` of that card. */
  static cards(group, cell) {
    const anothers = (card) => group.cells.some((other) => other !== cell && other.waits?.card === card && ["no-room", "draining"].includes(other.waits.reason));
    return OnDemandSwap.takes(group, cell).filter((card) => !anothers(card));
  }

  /** The cards that take it (`cardFit.takes`; the one `waits` names where a controller of before #356 does not say), but for those an assembly outside
   *  the group holds: the pass skips them. */
  static takes(group, cell) {
    return (cell.cardFit?.takes ?? [cell.waits.card]).filter((card) => !group.heldOutside(card));
  }

  /** The residents of `card` the rule can still move, each with the first moment it may (`freeAt`); null — it keeps them all. The rule weighs only the
   *  resident quiet the longest. One whose moment is `LATE` past it has weighed, if it was asked and free to decide (`openSince`) as long; the controller
   *  still says no room, so the memory of that one is not enough, and none of its neighbours is weighed — but for one quiet longer, whose slice runs. */
  static movable(group, card, terms) {
    const holders = group.lanes.find((lane) => lane.card === card)?.holders || [];
    const residents = holders.filter((one) => Number(one.since) > 0)
      .map(({ cellId, since }) => ({ card, cellId, since, freeAt: OnDemandSwap.freeAt(group.member(cellId), since, terms, group.now) }))
      .filter((one) => one.freeAt !== null);
    const weighed = residents.filter((one) => group.now - Math.max(one.freeAt, group.openSince, terms.asked) > OnDemandSwap.LATE);
    const quiet = ({ cellId, since }) => OnDemandSwap.quietSince(group.member(cellId).queue, since, group.now);
    const left = residents.filter((one) => weighed.every((other) => quiet(one) < quiet(other)));
    return weighed.length && !left.length ? null : left;
  }

  /** The first moment the rule lets `cell`, on the card since `since`, give its place up, by what is known at `now`: the controller's
   *  `Stay::free_at`, and one table holds both to it (contract/on_demand_stay.json). While it answers or a request of it waits its pause
   *  has not begun; where it answered nothing since it came, the pause counts from its arrival. null — the rule never moves it, or the
   *  proxy says nothing of its answers. */
  static freeAt(cell, since, { slice, wait }, now) {
    const queue = cell?.queue;
    if (!queue || !OnDemandSwap.weighed(cell)) return null;
    return Math.max(since + slice, Math.max(since, OnDemandSwap.quietSince(queue, since, now)) + wait);
  }

  /** Since when an assembly is quiet, by which the rule takes the first of several (`ShareFacts::idle_since`): its last answer, wherever it stood then,
   *  or its arrival where the proxy has none; not yet while it answers or a request of it waits. */
  static quietSince(queue, since, now) {
    return queue.running > 0 || queue.waiting > 0 ? now : queue.lastDoneAt ?? since;
  }

  /** The start under way: since when, and what its last measured start took (null — not measured; never a zero). */
  static loading(group, card, waits) {
    const since = Number(waits.since);
    if (!(since > 0)) return null;
    return new OnDemandSwap({ card, phase: "load", loaded: Math.max(0, group.now - since), expect: OnDemandSwap.seconds(waits.expectSeconds) });
  }

  static seconds(said) {
    return Number(said) > 0 ? Number(said) : null;
  }

  /** Whether the rule moves `cell` off its card at all: its last run measured as it stands, with what it held of the machine or of one
   *  card (`ShareFacts::measured` asks for `ram_mib` or `card_mib`: `CellView::start_need`, and `Mover` reads `vramMiB` of one row). */
  static weighed(cell) {
    const run = cell?.lastRun || {};
    const rows = Array.isArray(run.vramMiB) ? run.vramMiB : [];
    return run.state === "measured" && (Number.isFinite(run.ramMiB) || (rows.length === 1 && Number.isFinite(rows[0]?.mib)));
  }

  /** The words a reader sees over the parts, and the strip's name for a screen reader. */
  get head() {
    const card = this.card;
    if (this.phase === "slice") return t("onDemandSwapNotBefore", { card, time: QueueTime.clock(Math.ceil(this.left)) });
    if (this.phase === "answer") return this.wait > 0 ? t("onDemandSwapAfterPause", { card, name: this.holder, pause: QueueTime.left(this.wait) })
      : t("onDemandSwapAfterAnswer", { card, name: this.holder });
    const time = QueueTime.clock(this.loaded);
    return this.expect ? t("onDemandSwapLoading", { card, time, expect: OnDemandWaits.approx(this.expect) })
      : t("onDemandSwapLoadingNoTime", { card, time });
  }

  /** `[{look, grow, fill, words}]`: `fill` the share done, in per cent, null where its length is not known. */
  get parts() {
    const share = (done, whole) => Number(Math.min(100, done / whole * 100).toFixed(1));
    const words = this.expect ? t("onDemandSwapLoadPart", { expect: OnDemandWaits.approx(this.expect) }) : t("onDemandSwapLoadPartNoTime");
    if (this.phase === "load") return [{ look: "load", grow: 1, fill: this.expect ? share(this.loaded, this.expect) : null, words }];
    const slice = QueueTime.clock(this.slice);
    const first = this.phase === "slice"
      ? { fill: share(this.held, this.slice), words: t("onDemandSwapSlicePart", { name: this.holder, time: QueueTime.clock(this.held), slice }) }
      : { fill: 100, words: t("onDemandSwapSliceOver", { slice }) };
    const { GROW } = OnDemandSwap;
    return [{ look: "slice", grow: GROW.slice, ...first },
      { look: "answer", grow: GROW.answer, fill: null, words: t("onDemandSwapAnswerPart", { name: this.holder }) },
      { look: "load", grow: GROW.load, fill: null, words }];
  }

  /** One line of words over one bar in every phase: the strip keeps its place and height when the load takes the parts' place. The style
   *  cuts the words a narrow panel has no room for, so each line says them whole in its hover. */
  html() {
    const parts = this.parts;
    const head = escapeHtml(this.head);
    const bar = parts.map((part) => `<span class="pb-swap-part ${part.look}" style="flex-grow: ${part.grow}" title="${escapeHtml(part.words)}">`
      + `${part.fill === null ? "" : `<i style="width: ${part.fill}%"></i>`}<em>${escapeHtml(part.words)}</em></span>`).join("");
    return `<div class="pb-swap" data-t="pb-swap" data-t-state="${this.phase}" role="group" aria-label="${head}">`
      + `<div class="pb-swap-head" title="${head}">${head}</div>`
      + `<div class="pb-swap-bar" role="img" aria-label="${escapeHtml(parts.map((part) => part.words).join(" · "))}">${bar}</div></div>`;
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
    for (const group of this.groups) group.onMachine = this.forHost(group.hostId);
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

  /** When the card comes to Routing's model (`OnDemandSwap`); null — the model is none of the groups', or no swap is to be said. */
  swap(outputId) {
    const found = this.byOutput(outputId);
    return found ? OnDemandSwap.of(found.group, found.cell) : null;
  }

  /** The messages of the machine's page that Routing's model answers or that wait for it (`OnDemandGroup.fromPage`), or null. */
  fromPage(outputId) {
    const found = this.byOutput(outputId);
    return found ? found.group.fromPage(found.cell) : null;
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
