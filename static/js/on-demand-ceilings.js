import { CardReserve, RamPlanAsk } from "./ram-plan.js";

/** What the controller says of the assemblies that stand, asked when a page needs it and kept between two drawings of the page, which make a new
 *  list each time. The question is `POST /api/cell-ram-plan` through `RamPlanAsk` and nothing else — the figures and their words are the
 *  controller's and `RamPlan`'s, this class only decides WHEN to ask.
 *
 *  Two readers: the hover of a build in the drawer names its RAM limit (`line`, `said`; build-limit.js, issue #653), and the machine's page lays a
 *  Qwen4 build by what its start reserves on its card and in memory (`reserve`, #574, #578). One question per assembly, its settings and its
 *  machine: a drawing of the same row on the next tick of the polling asks nothing, and changed settings are another question. The two readers ask
 *  different questions of a build on values — the limit's carries the values, as #712 asks — so each has an asking of its own, and neither takes
 *  the other's answer away; where the question is the same, one answer serves both. At most `LIMIT` are on the wire at once, in the order they
 *  came. Kept by `OnDemandView`, one per page: a module-level table would outlive the tests and the page. */
export class OnDemandCeilings {
  static LIMIT = 2;

  /** `timers` — where the next turn is scheduled; `asking` — makes the asking of one assembly; `redraw` — draws the page again, for a reserve the
   *  page lays an assembly by. */
  constructor({ timers = globalThis, asking = () => new RamPlanAsk(), redraw = () => {} } = {}) {
    Object.assign(this, { timers, asking, redraw });
    this.asks = new Map();    // a reader's key of an assembly on its machine → its asking
    this.waiting = new Map(); // the same key → the question not sent yet, in the order it came
    this.onWire = new Set();  // the keys whose question is on its way
    this.timer = null;
  }

  static idOf(hostId, cellId) {
    return `${hostId}|${cellId}`;
  }

  /** The key of the limit's question about the same assembly. */
  static limitOf(hostId, cellId) {
    return `limit:${OnDemandCeilings.idOf(hostId, cellId)}`;
  }

  /** The RAM limit of assembly `cellId` on machine `hostId`, of the settings it is saved with (`config`, and `build`: its values and engine ID, where
   *  it keeps them): the question is sent in its turn unless it was sent before, and `again()` is called when it came to an end. The pointer is on
   *  one row at a time, so a question that still waits for its turn is not sent once another row asks: nobody looks at that row any more. */
  line(hostId, cellId, config, build = {}, again = () => {}) {
    const id = OnDemandCeilings.limitOf(hostId, cellId);
    for (const key of this.waiting.keys()) if (key !== id && key.startsWith("limit:")) this.waiting.delete(key);
    if (!this.holding(hostId, cellId, config, build)) this.queue(id, { config, hostId, cellId, build, landed: again });
  }

  /** The plan the answer to that question holds (RamPlan), null while nobody asked it or it brought none. Asks nothing. */
  said(hostId, cellId, config, build = {}) {
    return this.holding(hostId, cellId, config, build)?.plan ?? null;
  }

  /** The asking that holds this very question, whichever reader sent it; null where nobody did. */
  holding(hostId, cellId, config, build) {
    return [OnDemandCeilings.limitOf(hostId, cellId), OnDemandCeilings.idOf(hostId, cellId)].map((id) => this.asks.get(id))
      .find((ask) => ask?.holds(config, hostId, cellId, build)) ?? null;
  }

  /** What the start of assembly `cellId` ("" — the launch being built) of this config reserves, `{ card, ram }`: on one of the cards `gpus`
   *  (CardReserve) and in the machine's memory (RamPlan), each null where the answer holds none; null altogether while nobody has said it —
   *  the question waits or is on its way, or it did not come through. A question that did not come through is asked again by the next
   *  drawing; a refused one (403) is not. */
  reserve(hostId, cellId, config, gpus) {
    const id = OnDemandCeilings.idOf(hostId, cellId);
    const ask = this.askOf(id);
    if (ask.said === "failed" && !ask.refused) ask.forget();
    if (ask.holds(config, hostId, cellId)) return ask.answer ? { card: CardReserve.from(ask.answer, gpus), ram: ask.plan } : null;
    // A question that did not come through changes nothing the page lays, and a drawing made for it would ask it again at once, without end.
    this.queue(id, { config, hostId, cellId, landed: () => { if (ask.said !== "failed") this.redraw(); } });
    return null;
  }

  askOf(id) {
    if (!this.asks.has(id)) this.asks.set(id, this.asking());
    return this.asks.get(id);
  }

  queue(id, question) {
    this.waiting.set(id, question);
    this.wake();
  }

  wake() {
    if (this.timer !== null) return;
    this.timer = this.timers.setTimeout(() => this.pump(), 0);
  }

  /** Sends the next questions while there is room on the wire. */
  pump() {
    this.timer = null;
    for (const [id, question] of this.waiting) {
      if (this.onWire.size >= OnDemandCeilings.LIMIT) break;
      this.waiting.delete(id);
      this.onWire.add(id);
      this.askOf(id).planFor(question.config, () => this.landed(id, question), question.hostId, question.cellId, question.build);
    }
  }

  /** An answer came, or the question came to an end: its reader is told at once, and the next one goes. */
  landed(id, question) {
    this.onWire.delete(id);
    question.landed();
    this.wake();
  }
}
