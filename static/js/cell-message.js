// A message from this page to an assembly of an on-demand group, from «Send» to its end (issue #746).
//
// The model may stand: the message waits its turn in the group's queue until the caravan puts the model on its card, an hour at the most. No
// request may wait that long — the proxy before the controller cuts one after a minute — so the controller keeps the message and its answer
// (rust/crates/admin/src/fleet/on_demand/page_messages.rs), and the page holds the message's number and asks after it:
//   POST /api/cell-talk/message            → its number; it waits, or is answered at once where the model is on its card
//   GET  /api/cell-talk/message?id=…       → waiting, running, or its end: done, refused, cancelled, unknown
//   POST /api/cell-talk/message/cancel     → «Cancel», and the page closed (a beacon)
// The questions keep the rule of every poll here (poll-pace.js, issue #735): one on its way at a time, whatever the number of messages; a
// silent or busy controller is asked less often. An assembly has one message at a time: its field is shut while one waits.
//
// What stands here is the wire and the clock. The words of it are the conversation's (cell-chat.js): an end is given as the controller said it.
import { PollPace } from "./poll-pace.js";
import { api } from "./utils.js";

export class CellMessages {
  static DOOR = "/api/cell-talk/message";
  static BEAT_MS = 1000;
  /** A question not answered in this long is given up. */
  static GIVE_UP_MS = 4000;
  /** Refusals of a question that are not its end: a login that ran out is the page's own business (utils.js `api`), the other two say «later». */
  static AGAIN = [401, 408, 429];

  constructor({ call = api, now = () => Date.now(), every = (fn, ms) => setInterval(fn, ms), stop = (timer) => clearInterval(timer),
                beacon = (url, body) => globalThis.navigator?.sendBeacon?.(url, body) } = {}) {
    Object.assign(this, { call, now, every, stop, beacon });
    this.kept = new Map();     // an assembly's id → its message under way
    this.pace = new PollPace(CellMessages.BEAT_MS, { now });
    this.timer = null;         // it runs only while a message is kept
    this.changed = () => {};   // (cellId): its message waits, or is answered now, or its «Cancel» was heard or not
    this.ticked = () => {};    // (cellId): its message waits on: a second passed, or the controller said how long by now
  }

  /** The browser leaves the page: what waits is taken back at once, or the caravan would change the model for nobody. The browser may give the
   *  same page back («Back»): it asks at once what became of its messages. So does a tab shown again, whose timers slept. */
  bind(doc) {
    const win = doc.defaultView;
    doc.addEventListener("visibilitychange", () => { if (!doc.hidden) this.wake(); });
    win?.addEventListener?.("pagehide", () => this.leave());
    win?.addEventListener?.("pageshow", (event) => { if (event.persisted) this.wake(); });
  }

  /** The message of `cellId` under way: `state` is "sending" — its number is not here yet —, "waiting" or "running"; `seconds` it has waited, by
   *  the controller's word and the time since; `stopping` — «Cancel» is on its way; `stopError` — why the last one was not heard. null: none. */
  of(cellId) {
    const one = this.kept.get(String(cellId));
    return one ? { state: one.state, seconds: one.waited + Math.max(0, this.now() - one.at) / 1000, stopping: one.stopping, stopError: one.stopError } : null;
  }

  /** Sends `body` to `cellId`. Its end, as the controller said it: `{state: "done", answer, waitedSeconds}`, `{state: "refused", reason, error, …}`,
   *  `{state: "cancelled"}` — with the reason "left" where this page took it back by being closed —, `{state: "unknown"}`. Thrown: the controller did
   *  not take the message, or refused to be asked after it. */
  async send(cellId, body) {
    const one = { cellId: String(cellId), id: "", state: "sending", waited: 0, at: this.now(), asked: 0, stopping: false, stopError: null, left: false };
    const over = new Promise((end, fail) => Object.assign(one, { end, fail }));
    this.kept.set(one.cellId, one);
    this.timer ??= this.every(() => this.beat(), CellMessages.BEAT_MS);
    let said;
    try {
      said = await this.call(CellMessages.DOOR, { method: "POST", body });
    } catch (err) {
      this.drop(one);
      throw err;
    }
    one.id = String(said.id);
    this.hear(one, said);
    if (one.stopping) this.take(one);
    return over;
  }

  /** «Cancel»: the message is taken out of the queue. Pressed before its number came, it goes as soon as the number does. */
  cancel(cellId) {
    const one = this.kept.get(String(cellId));
    if (!one || one.stopping) return;
    Object.assign(one, { stopping: true, stopError: null });
    this.changed(one.cellId);
    if (one.id) this.take(one);
  }

  async take(one) {
    try {
      const said = await this.call(`${CellMessages.DOOR}/cancel`, { method: "POST", body: { id: one.id } });
      one.stopping = false;
      this.hear(one, said);
    } catch (err) {
      Object.assign(one, { stopping: false, stopError: err });
      this.changed(one.cellId);
    }
  }

  beat() {
    for (const cellId of this.kept.keys()) this.ticked(cellId);
    this.ask();
  }

  /** One question, about the message asked after the longest ago, where one is due. */
  async ask() {
    const [one] = [...this.kept.values()].filter((each) => each.id).sort((a, b) => a.asked - b.asked);
    if (!one || !this.pace.due()) return;
    one.asked = this.now();
    try {
      this.hear(one, await this.pace.poll(() => this.call(`${CellMessages.DOOR}?id=${encodeURIComponent(one.id)}`, { signal: AbortSignal.timeout(CellMessages.GIVE_UP_MS) })));
    } catch (err) {
      // A controller that refuses the question will refuse the next one too; one that is silent or busy is asked again, later.
      if (err?.status >= 400 && err.status < 500 && !CellMessages.AGAIN.includes(err.status) && this.drop(one)) one.fail(err);
    }
  }

  /** What the controller says of `one`: it goes on, or this is its end. A word that comes after the end is heard no more. */
  hear(one, said) {
    if (this.kept.get(one.cellId) !== one) return;
    if (["waiting", "running"].includes(said?.state)) {
      const same = one.state === said.state;
      Object.assign(one, { state: said.state, waited: Number(said.waitedSeconds) || 0, at: this.now() });
      if (same) this.ticked(one.cellId);
      else this.changed(one.cellId);
      return;
    }
    this.drop(one);
    // A word this page does not know is no wait without an end: the page has lost the message, as with one the controller does not know.
    const known = ["done", "refused", "cancelled"].includes(said?.state);
    one.end({ ...said, state: known ? said.state : "unknown", ...(one.left && said?.state === "cancelled" ? { reason: "left" } : {}) });
  }

  /** `one` is over: whether it was still under way. */
  drop(one) {
    if (this.kept.get(one.cellId) !== one) return false;
    this.kept.delete(one.cellId);
    if (!this.kept.size) {
      this.stop(this.timer);
      this.timer = null;
      this.pace.reset();
    }
    return true;
  }

  leave() {
    for (const one of this.kept.values()) {
      if (one.state !== "waiting") continue;
      one.left = true;
      this.beacon(`${CellMessages.DOOR}/cancel`, JSON.stringify({ id: one.id }));
    }
  }

  wake() {
    if (!this.kept.size || this.pace.inflight) return;
    this.pace.reset();
    this.ask();
  }
}
