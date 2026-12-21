import { CardReserve, RamPlanAsk } from "./ram-plan.js";

/** The memory ceilings of the assemblies that stand in the groups' sections, asked as their rows come to the list (issue #479). The question is
 *  `POST /api/cell-ram-plan` through `RamPlanAsk` and nothing else — the ceiling, its words and whether it fits are the controller's and
 *  `RamPlan`'s, this class only decides WHEN to ask and keeps the answers between two drawings of the page, which make a new list each time.
 *
 *  One question per assembly and per config on its machine: a drawing of the same row on the next tick of the polling asks nothing, and a
 *  changed config is another question. At most `LIMIT` are on the wire at once, in the order the rows came, so a list of twenty standing
 *  assemblies is not twenty requests in one breath; a question whose row has left the page before its turn is not sent (the next drawing
 *  that shows the row asks it). An answer is written into its row in place (`OnDemandCeilings.paintCeiling`), since the list's live patch
 *  keeps an item whose key did not change. Kept by `OnDemandView`, one per page: a module-level table would outlive the tests and the page.
 *
 *  The same answer says what a start reserves on its card (`vram`) and in the machine's memory (`ram`): the machine's page lays a Qwen4 build
 *  by both (`reserve`, #574, #578), through this one queue and keeper, so an assembly is asked once for all of it. */
export class OnDemandCeilings {
  static ceilingText(line) {
    return line.words ? line.words.sized : line.text;
  }

  /** The answer written into a line already on the page; true where something changed. */
  static paintCeiling(el, line) {
    let wrote = false;
    const mark = (name, value) => {
      if ((el.dataset[name] ?? "") === value) return;
      if (value) el.dataset[name] = value;
      else delete el.dataset[name];
      wrote = true;
    };
    mark("tState", line.state);
    mark("tWhose", line.words?.whose || "");
    if ((el.getAttribute("title") || "") !== line.title) {
      if (line.title) el.setAttribute("title", line.title);
      else el.removeAttribute("title");
      wrote = true;
    }
    const span = el.querySelector("[data-od-ceiling-words]");
    const text = OnDemandCeilings.ceilingText(line);
    if (span && span.textContent !== text) {
      span.textContent = text;
      wrote = true;
    }
    return wrote;
  }

  static LIMIT = 2;
  static MISSES = 4;
  static RETRY_MS = 250;

  /** `doc` — the page the rows are on; `timers` — where the next turn is scheduled; `asking` — makes the asking of one assembly;
   *  `redraw` — draws the page again, for a reserve the page lays an assembly by. */
  constructor({ doc = globalThis.document, timers = globalThis, asking = () => new RamPlanAsk(), redraw = () => {} } = {}) {
    Object.assign(this, { doc, timers, asking, redraw });
    this.laid = new Set();    // the ids the machine's page lays by the answer's reserve (`reserve`): asked with or without a row of a group
    this.asks = new Map();    // an assembly's id on its machine → its asking
    this.waiting = new Map(); // the same id → the question not sent yet, in the order its row came
    this.onWire = new Set();  // the ids whose question is on its way
    this.timer = null;
  }

  static idOf(hostId, cellId) {
    return `${hostId}|${cellId}`;
  }

  /** What the ceiling of assembly `cellId` on machine `hostId`, of the config it is saved with, says now (RamPlanAsk.ceilingLine): the question
   *  is sent in its turn, and until it is answered — or while the answer held is of another config — the line says it is on its way. */
  line(hostId, cellId, config) {
    const id = OnDemandCeilings.idOf(hostId, cellId);
    const ask = this.askOf(id);
    if (ask.holds(config, hostId, cellId)) return ask.ceilingLine();
    this.queue(id, { config, hostId, cellId });
    // A row already on the page may still wear the answer to the config before this one (the list's live patch keeps an item whose key did not
    // change): it says the new question is on its way, never the old figure under the new settings.
    for (const el of this.rows(id)) OnDemandCeilings.paintCeiling(el, RamPlanAsk.askingLine());
    return RamPlanAsk.askingLine();
  }

  /** What the start of assembly `cellId` ("" — the launch being built) of this config reserves, `{ card, ram }`: on one of the cards `gpus`
   *  (CardReserve) and in the machine's memory (RamPlan), each null where the answer holds none; null altogether while nobody has said it —
   *  the question waits or is on its way, or it did not come through. A question that did not come through is asked again by the next
   *  drawing; a refused one (403) is not. */
  reserve(hostId, cellId, config, gpus) {
    const id = OnDemandCeilings.idOf(hostId, cellId);
    const ask = this.askOf(id);
    this.laid.add(id);
    if (ask.said === "failed" && !ask.refused) ask.forget();
    if (ask.holds(config, hostId, cellId)) return ask.answer ? { card: CardReserve.from(ask.answer, gpus), ram: ask.plan } : null;
    this.queue(id, { config, hostId, cellId });
    return null;
  }

  askOf(id) {
    if (!this.asks.has(id)) this.asks.set(id, this.asking());
    return this.asks.get(id);
  }

  queue(id, question) {
    this.waiting.set(id, { ...question, missed: 0 });
    this.wake();
  }

  wake(delay = 0) {
    if (this.timer !== null) return;
    this.timer = this.timers.setTimeout(() => this.pump(), delay);
  }

  /** Sends the next questions while there is room on the wire. A row is looked for on the page when its turn comes, not when it was drawn:
   *  the page may not have put the drawing in yet, so a row not found is looked for again `MISSES` times, `RETRY_MS` apart, and then let be —
   *  the next drawing that shows it makes the question again. */
  pump() {
    this.timer = null;
    let retry = false;
    for (const [id, question] of this.waiting) {
      if (this.onWire.size >= OnDemandCeilings.LIMIT) break;
      if (!this.shown(id)) {
        question.missed += 1;
        if (question.missed >= OnDemandCeilings.MISSES) this.waiting.delete(id);
        else retry = true;
        continue;
      }
      this.waiting.delete(id);
      this.onWire.add(id);
      this.asks.get(id).planFor(question.config, () => this.landed(id), question.hostId, question.cellId);
    }
    if (retry) this.wake(OnDemandCeilings.RETRY_MS);
  }

  /** Whether somebody waits for the answer on the page: a row of a group, or the page's own laying of the assembly. */
  shown(id) {
    return this.laid.has(id) || this.rows(id).length > 0;
  }

  rows(id) {
    return [...(this.doc?.querySelectorAll?.("[data-od-ceiling]") || [])].filter((el) => el.dataset?.odCeiling === id);
  }

  /** An answer came, or the question came to an end: the rows of the assembly say it at once, and the next one goes. */
  landed(id) {
    this.onWire.delete(id);
    const ask = this.asks.get(id);
    const line = ask?.ceilingLine();
    for (const el of this.rows(id)) OnDemandCeilings.paintCeiling(el, line);
    // A question that did not come through changes nothing the page lays, and a drawing made for it would ask it again at once, without end.
    if (this.laid.has(id) && ask?.said !== "failed") this.redraw();
    this.wake();
  }
}
