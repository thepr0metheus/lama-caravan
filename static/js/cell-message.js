// A message from this page to an assembly of an on-demand group, from «Send» to its end (issue #746).
//
// The model may stand: the message waits its turn in the group's queue until the caravan puts the model on its card, an hour at the most. No
// request may wait that long — the proxy before the controller cuts one after a minute — so the controller keeps the message and its answer
// (rust/crates/admin/src/fleet/on_demand/page_messages.rs), and the page asks after it by its number:
//   POST /api/cell-talk/message            → the message with its number; it waits, or is answered at once where the model is on its card
//   GET  /api/cell-talk/message?id=…       → waiting, running, or its end: done, refused, cancelled, unknown
//   POST /api/cell-talk/message/cancel     → «Cancel», and the page closed (a beacon)
// The number is the page's own, given before the message goes (issue #772): the page knows it whatever becomes of the answer to «Send». An answer
// lost on its way is asked after, and is no «not taken» over a message that waits in the queue; and «Cancel», or the page closed, takes back a
// message whose answer has not come. One taken back before it reached the controller is not queued when it does.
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
                beacon = (url, body) => globalThis.navigator?.sendBeacon?.(url, body), number = CellMessages.number } = {}) {
    Object.assign(this, { call, now, every, stop, beacon, number });
    this.kept = new Map();     // an assembly's id → its message under way
    this.pace = new PollPace(CellMessages.BEAT_MS, { now });
    this.timer = null;         // it runs only while a message is kept
    this.changed = () => {};   // (cellId): its message waits, or is answered now, or its «Cancel» was heard or not
    this.ticked = () => {};    // (cellId): its message waits on: a second passed, or the controller said how long by now
  }

  /** A number for a message, as the controller draws it for a page that gives none (`MessageNumber::drawn`): 12 random bytes, for whoever knows it
   *  reads the answer. */
  static number() {
    const bytes = globalThis.crypto.getRandomValues(new Uint8Array(12));
    return `m${btoa(String.fromCharCode(...bytes)).replaceAll("+", "-").replaceAll("/", "_")}`;
  }

  /** The browser leaves the page: what waits is taken back at once, or the caravan would change the model for nobody. The browser may give the
   *  same page back («Back»): it asks at once what became of its messages. So does a tab shown again, whose timers slept. */
  bind(doc) {
    const win = doc.defaultView;
    doc.addEventListener("visibilitychange", () => { if (!doc.hidden) this.wake(); });
    win?.addEventListener?.("pagehide", () => this.leave());
    win?.addEventListener?.("pageshow", (event) => { if (event.persisted) this.wake(); });
  }

  /** The message of `cellId` under way: `state` is "sending" — the controller has said nothing of it yet —, "waiting" or "running"; `seconds` it has
   *  waited, by the controller's word and the time since; `stopping` — «Cancel» is on its way; `stopError` — why the last one was not heard. null: none. */
  of(cellId) {
    const one = this.kept.get(String(cellId));
    return one ? { state: one.state, seconds: one.waited + Math.max(0, this.now() - one.at) / 1000, stopping: one.stopping, stopError: one.stopError } : null;
  }

  /** Sends `body` to `cellId`. Its end, as the controller said it: `{state: "done", answer, waitedSeconds}`, `{state: "refused", reason, error, …}`,
   *  `{state: "cancelled"}` — with the reason "left" where this page took it back by being closed —, `{state: "unknown"}`. Thrown: the controller did
   *  not take the message, or refused to be asked after it. */
  send(cellId, body) {
    const one = { cellId: String(cellId), id: this.number(), state: "sending", waited: 0, at: this.now(), asked: 0, lost: null,
                  stopping: false, stopError: null, unwanted: false, left: false };
    const over = new Promise((end, fail) => Object.assign(one, { end, fail }));
    this.kept.set(one.cellId, one);
    this.timer ??= this.every(() => this.beat(), CellMessages.BEAT_MS);
    this.post(one, { ...body, id: one.id });
    return over;
  }

  /** The message goes to the controller. A refusal of the controller itself, or of a gateway that let the message through no further, is its end. Any
   *  other failure is of the answer alone: the controller may hold the message, and is asked after it. */
  async post(one, body) {
    let said;
    try {
      said = await this.call(CellMessages.DOOR, { method: "POST", body });
    } catch (err) {
      if (err?.data || (err?.status >= 400 && err.status < 500)) {
        this.fall(one, err);
      } else if (this.kept.get(one.cellId) === one) {
        one.lost = err;
        this.ask();
      }
      return;
    }
    // A controller of before #772 draws the number itself: the message is known by the one it says, and a «Cancel» pressed meanwhile goes again by it.
    const again = one.stopping && one.id !== String(said.id);
    one.id = String(said.id);
    this.hear(one, said);
    if (again) this.take(one);
  }

  /** «Cancel»: the message is taken out of the queue, or kept out of it where it has not come yet. */
  cancel(cellId) {
    const one = this.kept.get(String(cellId));
    if (!one || one.stopping) return;
    Object.assign(one, { stopping: true, stopError: null, unwanted: true });
    this.changed(one.cellId);
    this.take(one);
  }

  async take(one) {
    try {
      const said = await this.back(one);
      // The controller of before (`post`): its number for the message is still to come, and «Cancel» goes again with it.
      if (said?.state === "unknown" && one.state === "sending" && !one.lost) return;
      one.stopping = false;
      this.hear(one, said);
    } catch (err) {
      Object.assign(one, { stopping: false, stopError: err });
      this.changed(one.cellId);
    }
  }

  back(one, options = {}) { return this.call(`${CellMessages.DOOR}/cancel`, { method: "POST", body: { id: one.id }, ...options }); }

  beat() {
    for (const cellId of this.kept.keys()) this.ticked(cellId);
    this.ask();
  }

  /** One question, about the message asked after the longest ago, where one is due. A message on its way to the controller is not asked after: its
   *  pictures may take a minute to go, and the controller knows nothing of it before their end. */
  async ask() {
    const [one] = [...this.kept.values()].filter((each) => each.state !== "sending" || each.lost).sort((a, b) => a.asked - b.asked);
    if (!one || !this.pace.due()) return;
    one.asked = this.now();
    try {
      this.hear(one, await this.pace.poll(() => this.look(one)));
    } catch (err) {
      // A controller that refuses the question will refuse the next one too; one that is silent or busy is asked again, later.
      if (err?.status >= 400 && err.status < 500 && !CellMessages.AGAIN.includes(err.status)) this.fall(one, err);
    }
  }

  /** What the controller says of `one`. Where the answer to «Send» was lost and the controller knows no such message, the message may still be on its
   *  way: it is taken back first, or it would wait in the queue for nobody. */
  async look(one) {
    const inTime = () => ({ signal: AbortSignal.timeout(CellMessages.GIVE_UP_MS) });
    const said = await this.call(`${CellMessages.DOOR}?id=${encodeURIComponent(one.id)}`, inTime());
    return one.lost && said?.state === "unknown" ? this.back(one, inTime()) : said;
  }

  /** What the controller says of `one`: it goes on, or this is its end. A word that comes after the end is heard no more. */
  hear(one, said) {
    if (this.kept.get(one.cellId) !== one) return;
    if (["waiting", "running"].includes(said?.state)) {
      const same = one.state === said.state;
      Object.assign(one, { state: said.state, waited: Number(said.waitedSeconds) || 0, at: this.now(), lost: null });
      if (same) this.ticked(one.cellId);
      else this.changed(one.cellId);
      return;
    }
    this.drop(one);
    // A word this page does not know is no wait without an end: the page has lost the message, as with one the controller does not know.
    const known = ["done", "refused", "cancelled"].includes(said?.state);
    const none = !known || said.state === "cancelled";
    // The controller never held the message, and nobody but this page took it back (`look`): it was not taken.
    if (none && one.lost && !one.unwanted && !one.left) one.fail(one.lost);
    else one.end({ ...said, state: known ? said.state : "unknown", ...(one.left && said?.state === "cancelled" ? { reason: "left" } : {}) });
  }

  /** `one` is over by `err`: it was not taken, or may not be asked after. */
  fall(one, err) {
    if (this.drop(one)) one.fail(err);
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
      if (one.state === "running") continue;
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
