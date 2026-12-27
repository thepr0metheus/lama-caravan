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
import { Counting, Dating, hasKey } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { QueueTime } from "./model-queue.js";
import { escapeHtml } from "./utils.js";

/** One assembly's wait: the controller's figures → the page's keys for the words and their holes. */
export class OnDemandWaits {
  /** `waits` — of an assembly in the group's answer; `names(cellId)` — an assembly's name by its id; `now` — the page's clock, null for none.
   *  null — nothing waits, or this assembly has the cards itself. An unknown reason is said, not passed over: a hole in the
   *  table shows as words, not as silence. */
  static words(waits, names, now = null) {
    if (!waits || !waits.reason) return null;
    const said = OnDemandWaits.TABLE[waits.reason];
    if (!said) return { key: "onDemandWhyUnknown", vars: { reason: String(waits.reason) } };
    return said(waits, names, now);
  }

  // An unmeasured or changed assembly has no estimate. Use the key that says so.
  static TABLE = {
    failed: (w) => {
      if (w.stopped) return { key: "onDemandWhyStopped", vars: {} };
      if (hasKey(lang, w.key)) return { key: w.key, vars: w.params };
      return w.error ? { key: "onDemandWhyFailed", vars: { why: String(w.error) } } : { key: "onDemandFailedTitlePlain" };
    },
    starting: (w) => OnDemandWaits.said(w.expectSeconds, "onDemandWhyStarting", "onDemandWhyStartingNoTime"),
    // What they give the card up for is said by the row of its own reason.
    draining: (w, names) => {
      const detail = OnDemandWaits.words({ ...w, reason: w.why }, names);
      return {
        ...(w.holders?.length > 1 ? { key: "onDemandWhyDrainingMany", vars: { names: w.holders.map(names).join(", ") } } : { key: "onDemandWhyDraining", vars: { name: names(w.holder) } }),
        ...(detail ? { detail } : {}),
      };
    },
    leaving: (w, names) => ({ key: "onDemandWhyLeaving", vars: { name: names(w.next) } }),
    unreported: ({ card }) => ({ key: "onDemandTalkMissUnreported", vars: { card } }),
    behind: (w, names) => ({ key: "onDemandWhyBehind", vars: { name: names(w.first) } }),
    free: (w) => OnDemandWaits.said(w.expectSeconds, "onDemandWhyFree", "onDemandWhyFreeNoTime"),
    "no-room": (w, names) => OnDemandWaits.noRoom(w, names),
    "at-work": (w, names) => OnDemandWaits.atWork(w, names),
    // Its machine is not heard, and every request is refused at once (issue #761): neither a start that failed nor a group switched off.
    silent: (w, names, now) => ({ key: "onDemandWhySilent", vars: { machine: w.machine, time: OnDemandWaits.heard(w.since, now) } }),
    // An assembly outside the group holds the cards that take it (issue #333): named with its cards, never as one of the group's. Where it stands on
    // a card of a switched-on group the controller stops it itself (`stopping`, issue #355), and then nobody has to do anything (issue #754).
    held: ({ heldBy }) => ({ key: heldBy?.length && heldBy.every((one) => one.stopping) ? "onDemandWhyHeldStops" : "onDemandWhyHeld", vars: { held: OnDemandWaits.heldWords(heldBy) } }),
  };

  /** Too little memory: which one, and by how much, as the controller says it (`lacks`, issue #755). It names one without figures while those on the
   *  card may still leave, and none where nobody measured what the start needs; one of before #755 never does. Then the words are of the card. */
  static noRoom(w, names) {
    const lacks = OnDemandWaits.lacks(w, names);
    if (lacks) return { key: "onDemandWhyLacks", vars: { lacks } };
    const short = (w.lacks || []).map((one) => one.of), ram = short.includes("ram");
    if (ram && !short.includes("card")) return { key: "onDemandWhyNoRam", vars: {} };
    if (!(Number.isInteger(w.card) && w.card >= 0)) return { key: "onDemandWhyNoRoomNoCard", vars: {} };
    return { key: ram ? "onDemandWhyNoRamNoRoom" : "onDemandWhyNoRoom", vars: { card: w.card } };
  }

  /** There is memory for its start, and too little of the card for it and those there (`beside`) once all of them answer (issue #761): no want of room now,
   *  but a turn it waits for. What it takes then and what they leave are the controller's figures, where they are of now. */
  static atWork({ card, beside, lacks: [short] }, names) {
    const vars = { card, names: beside.map(names).join(", ") };
    return short.needMiB ? { key: "onDemandWhyAtWork", vars: { ...vars, ...OnDemandWaits.figures(short) } } : { key: "onDemandWhyAtWorkNoFigures", vars };
  }

  /** The memory that stays too little whoever leaves: what the start needs, and what there would be without those the controller names (`without`).
   *  "" — no figures, or nobody is named. */
  static lacks({ card, lacks = [], without = [] }, names) {
    const others = without.map(names).filter(Boolean).join(", ");
    if (!others) return "";
    return lacks.map((one) => t(one.of === "ram" ? "onDemandLackRam" : "onDemandLackCard", { card, names: others, ...OnDemandWaits.figures(one) })).join("; ");
  }

  /** What is needed and what is left, GiB: the need is rounded up and the rest down, or two near figures would read alike. */
  static figures({ needMiB, leftMiB }) {
    const gib = (mib, round) => Counting.of(lang).figure(round(Number((mib / 102.4).toFixed(3))) / 10);
    return { need: gib(needMiB, Math.ceil), left: gib(leftMiB, Math.floor) };
  }

  /** The assemblies outside a group that hold its cards, in words: «GPU 1 — Basalt», «GPU 0, 1 — Basalt»; one whose cards neither its
   *  settings nor its machine's report name is said with a «?» for its cards, not passed over. */
  static heldWords(heldBy) {
    return (Array.isArray(heldBy) ? heldBy : []).map((one) => {
      const cards = Array.isArray(one?.cards) ? `GPU ${one.cards.join(", ")}` : "GPU ?";
      return `${cards} — ${String(one?.name || one?.cellId || "")}`;
    }).join("; ");
  }

  /** When a silent machine was last heard: the hour, with the day where it was not today. */
  static heard(at, now) {
    const clock = now ?? Date.now() / 1000, dating = Dating.of(lang);
    return dating.date(at) === dating.date(clock) ? dating.time(at) : dating.short(at, { now: clock * 1000 });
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

  /** Whether an assembly outside the group holds `card`: the rule's pass does not touch it (rust/crates/admin/src/fleet/on_demand/plan.rs). */
  heldOutside(card) { return this.heldBy.some((holder) => holder.cards?.includes(card)); }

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

  /** A record that does not read: the answer gives it only `{id, hostId, unreadable}`, with no `hostId` where the record names no machine. That is
   *  not an empty group — it is a broken one, and it has to be told apart from "this machine has no group". */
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

  /** Those that wait to join the group and those it did not take, as the controller lists them (`joining`, issue #763; on-demand-joins.js): in the
   *  order they were asked into it. A controller of before names none. */
  get joins() {
    return (Array.isArray(this.raw.joining) ? this.raw.joining : []).filter((row) => row?.cellId);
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

  /** The names of `cellIds`, in their order. */
  names(cellIds) { return cellIds.map((cellId) => this.name(cellId)).join(", "); }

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

  /** The hour after which a request of an assembly refused for minutes is tried again (issue #755). "" — it is not refused, or for less than a minute,
   *  or for good (`retryAt` is null then), or the page has no clock. */
  retryTime(cell) {
    const at = cell?.waits?.retryAt;
    return this.now !== null && at - this.now > 60 ? Dating.of(lang).time(at) : "";
  }

  /** Why an assembly failed to start or its requests wait, as the page's key for the words and their holes. */
  why(cell) {
    if (this.failed(cell)) {
      // Nobody leaves a card for it again with these settings (issue #751), and a person has something to do about it; or its requests are refused
      // for minutes (issue #755), and then it is tried again.
      const time = this.retryTime(cell);
      const detail = cell.place?.why === "failed" ? { key: "onDemandWhyBarred" } : time ? { key: "onDemandWhyRetryAt", vars: { time } } : null;
      return { ...OnDemandWaits.words({ ...cell.waits, reason: "failed" }), ...(detail ? { detail } : {}) };
    }
    const { waits, place } = cell || {};
    if (waits?.reason === "failed") return null;
    if (waits?.reason === "behind" && this.lanes.some((lane) => lane.card === waits.card && lane.holders.some((one) => one.cellId === waits.first))) {
      if (OnDemandPlace.paired(cell)) {
        const place = new OnDemandPlace(this, cell);
        if (place.others.length > 1) return { key: "onDemandTalkOnMany", vars: { card: place.cards.join(", "), names: place.names } };
      }
      return { key: "onDemandWhyOccupied", vars: { name: this.name(waits.first) } };
    }
    // Nobody knows what it needs: that is why everybody leaves before it, and «no room» would be a figure nobody has.
    if (waits?.reason === "no-room" && place?.alone && place.leaves.length) return { key: "onDemandWhyAlone", vars: { names: this.names(place.leaves.map((one) => one.cellId)) } };
    return OnDemandWaits.words(waits, (cellId) => this.name(cellId), this.now);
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
    if (run.state === "measured" && seconds > 0) {
      const took = { seconds, stale: false };
      if (run.formerVersion) took.formerVersion = run.formerVersion;
      return took;
    }
    return run.state === "stale" && seconds > 0 ? { seconds, stale: true } : null;
  }
}

/** Where a request takes an assembly of a group, who is on that card now, and who leaves it for the assembly (issue #746). Who, when, and why nobody
 *  does is the controller's word (`said`: the `place` of its row, issue #751, rust/crates/admin/src/fleet/on_demand/place.rs); the page works out nothing
 *  of its own. null — nothing is promised: the figures are not of now, or a model of two cards is there or comes. */
export class OnDemandPlace {
  constructor(group, cell) {
    Object.assign(this, { group, cell, said: cell.place || null });
    this.cards = OnDemandPlace.cards(group, cell);
    const lanes = group.lanes.filter((lane) => this.cards.includes(lane.card));
    const holders = lanes.flatMap((lane) => lane.holders.map((holder) => holder.cellId));
    const ids = new Set(holders.length ? holders : lanes.map((lane) => lane.next).filter(Boolean));
    ids.delete(cell.cellId);
    // Who is there; else who comes there.
    this.others = [...ids].map((id) => ({ name: group.name(id), cell: group.member(id) })).filter(({ name }) => name);
  }

  /** The two cards of its model, in the model's order; the card the controller names; every card that takes it, where all of them are taken and none is
   *  named yet; else the one the assembly is on, comes onto, or finds free. */
  static cards(group, cell) {
    const { cardFit, goes, waits, place } = cell;
    if (OnDemandPlace.paired(cell)) return cardFit.pair;
    if (place) return [place.card];
    const taken = goes?.reason === "busy" ? group.cards.filter((card) => cardFit?.takes?.includes(card) && !group.heldOutside(card)) : [];
    const card = goes?.card ?? waits?.card;
    return taken.length ? taken : Number.isInteger(card) ? [card] : group.cards;
  }

  /** Whether the model of `cell` takes two cards. */
  static paired(cell) { return Array.isArray(cell?.cardFit?.pair); }

  /** Those that give the card up for the assembly, by id, once the controller has decided the swap (`waits` says `draining`). */
  static givers(waits) { return waits.holders || [waits.holder]; }

  get names() { return this.others.map(({ name }) => name).join(", "); }

  /** A model of two cards is among them: its cards are cleared for it, and of it, by the pauses alone, with no figure weighed (`release_for_pair`,
   *  rust/crates/admin/src/fleet/on_demand/pairs.rs). */
  get pairs() { return [this.cell, ...this.others.map((one) => one.cell)].some(OnDemandPlace.paired); }

  /** Who leaves the card for it, by id: decided already, or once each may. null — nobody says. */
  get leaving() {
    const { cell: { waits }, said } = this;
    if (waits?.reason === "draining") return OnDemandPlace.givers(waits);
    return said && !said.why ? said.leaves.map((one) => one.cellId) : null;
  }
}

/** When the card comes to an assembly whose requests wait for a card of its group (issue #743, variant «В» of its mock-ups): the strip in
 *  the panel of its model on Routing. The controller says who leaves the card for it and the first moment each may (`place`, issue #751): a resident gives
 *  its place up only with no answer and no queue, not before its slice (`sliceMinutes`) has run since it came onto the card
 *  (`switch.lanes[].holders[].since`), and not before its agent has been quiet `waitSeconds` since its last answer (issue #744). They leave together, so
 *  the card is free no sooner than the last of them may: while the slice of that one runs the strip counts down to its moment, «not sooner than»;
 *  after it, the end of an answer is not known before it comes, and the strip names everybody who leaves and the pause with no countdown.
 *  Once the start is under way the strip is its load alone: the answer does not say whether another assembly left the card for it
 *  (the coordinator's choice of 2026-12-22, recorded in the merge request). */
export class OnDemandSwap {
  // The parts' widths while the assembly waits: not times — the answer's end is not known — so the figures are said in words.
  static GROW = { slice: 5, answer: 3, load: 2 };
  // The waits that end with a swap once the residents may leave: too little memory for the start, or for all of them at work (issue #761).
  static SHORT = ["no-room", "at-work"];

  constructor(fields) { Object.assign(this, fields); }

  /** The strip of `cell`, an assembly of `group`; null — no swap to say: the group is off or its start failed, its wait ends with no
   *  swap, the controller promises none, or a figure is missing (the page's clock, the card, the slice, a resident's arrival). Then the line of why it
   *  waits stays as it was. */
  static of(group, cell) {
    const waits = OnDemandSwap.waits(group, cell);
    if (waits?.reason === "starting") return OnDemandSwap.loading(group, waits.card, waits);
    const slice = group.sliceMinutes * 60;
    if (!waits || !(slice > 0)) return null;
    // The controller holds the card for it already: the pause is over, the residents finish their answers, and then the start comes.
    if (waits.reason === "draining") return new OnDemandSwap({ card: waits.card, phase: "answer", slice, wait: 0,
      leavers: OnDemandPlace.givers(waits).map((id) => group.name(id)), expect: OnDemandSwap.seconds(waits.expectSeconds) });
    const last = OnDemandSwap.SHORT.includes(waits.reason) ? OnDemandSwap.last(group, cell.place) : null;
    if (!last) return null;
    const { card, leaves } = cell.place;
    const held = Math.max(0, group.now - last.since);
    const start = OnDemandGroup.start(cell);
    return new OnDemandSwap({ card, phase: held < slice ? "slice" : "answer", slice, held, left: (last.busy ? last.since + slice : last.at) - group.now, wait: group.waitSeconds,
      last: group.name(last.cellId), leavers: leaves.map((one) => group.name(one.cellId)), expect: start && !start.stale ? start.seconds : null });
  }

  /** The last of those that leave: its moment (`at`), its arrival (`since`), and whether it answers or has a queue (`busy`) — then its moment moves with
   *  the clock, and only the end of its slice stands still. null — nobody leaves, or nobody says. */
  static last(group, place) {
    const holders = group.lanes.find((lane) => lane.card === place?.card)?.holders || [];
    const leaves = (place?.leaves || []).map((one) => {
      const queue = group.member(one.cellId)?.queue;
      return { ...one, since: holders.find((holder) => holder.cellId === one.cellId)?.since, busy: queue?.running > 0 || queue?.waiting > 0 };
    });
    return leaves.filter((one) => one.since > 0).sort((a, b) => a.at - b.at || a.since - b.since).at(-1) || null;
  }

  /** What `cell` waits for; null — nothing to draw: the group is off, the start of `cell` failed, or the page has no clock or no card. */
  static waits(group, cell) {
    const waits = cell?.waits;
    return waits && group.now !== null && group.on !== false && !group.failed(cell) && Number.isInteger(waits.card) && waits.card >= 0 ? waits : null;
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

  /** The last measurement is a comparison, not a deadline. */
  get longer() { return this.phase === "load" && this.expect !== null && this.loaded > this.expect; }

  /** The words a reader sees over the parts, and the strip's name for a screen reader. */
  get head() {
    const card = this.card;
    if (this.phase === "slice") return t("onDemandSwapNotBefore", { card, time: QueueTime.clock(Math.ceil(this.left)) });
    if (this.phase === "answer") return this.after;
    const time = QueueTime.clock(this.loaded);
    if (this.longer) return t("onDemandSwapLonger", { card, time });
    return this.expect ? t("onDemandSwapLoading", { card, time, expect: OnDemandWaits.approx(this.expect) })
      : t("onDemandSwapLoadingNoTime", { card, time });
  }

  /** The head once no slice runs: after whose answers the card is free, and how long a pause comes then. */
  get after() {
    const { card, leavers, wait } = this, pause = QueueTime.left(wait);
    if (leavers.length > 1) return t(wait > 0 ? "onDemandSwapAfterPauses" : "onDemandSwapAfterAnswers", { card, names: leavers.join(", "), pause });
    return t(wait > 0 ? "onDemandSwapAfterPause" : "onDemandSwapAfterAnswer", { card, name: leavers[0], pause });
  }

  /** `[{look, grow, fill, words}]`: `fill` the share done, in per cent, null where its length is not known. */
  get parts() {
    const share = (done, whole) => Number(Math.min(100, done / whole * 100).toFixed(1));
    const label = this.longer ? "onDemandSwapPrevious" : "onDemandSwapLoadPart";
    const words = this.expect ? t(label, { expect: OnDemandWaits.approx(this.expect) }) : t("onDemandSwapLoadPartNoTime");
    if (this.phase === "load") return [{ look: "load", grow: 1, fill: this.expect ? share(this.loaded, this.expect) : null, words }];
    const slice = QueueTime.clock(this.slice);
    const first = this.phase === "slice"
      ? { fill: share(this.held, this.slice), words: t("onDemandSwapSlicePart", { name: this.last, time: QueueTime.clock(this.held), slice }) }
      : { fill: 100, words: t("onDemandSwapSliceOver", { slice }) };
    const { GROW } = OnDemandSwap, { leavers } = this;
    const answer = leavers.length > 1 ? t("onDemandSwapAnswersPart", { names: leavers.join(", ") }) : t("onDemandSwapAnswerPart", { name: leavers[0] });
    return [{ look: "slice", grow: GROW.slice, ...first }, { look: "answer", grow: GROW.answer, fill: null, words: answer }, { look: "load", grow: GROW.load, fill: null, words }];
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
