// The strips under the cards of a machine's on-demand groups, between two drawings of the drawer (issue #737): the day the controller answered, and what the
// mouse and the keys light on them. One per page.
//
// The day is asked (GET /api/machine-runs) while the drawer of assemblies is open, and asked again only when the board's picture says that a run began or
// ended: `runsRevision` of the machine is the `revision` of what the answer holds. What moves by itself — the segment of a model that works, «now», a silence
// that lasts — the page counts from the same answer.
import { BOARD_CLOCK } from "./board-clock.js";
import { lang } from "./i18n.js";
import { MachineDrawer } from "./machine-drawer.js";
import { PollPace } from "./poll-pace.js";
import { RunDay } from "./run-day.js";
import { RunStrip } from "./run-strip.js";
import { RunTime } from "./run-time.js";
import { api } from "./utils.js";

export class RunStrips {
  static BEAT_MS = 1000;
  static STEPS = { ArrowLeft: -1, ArrowRight: 1, Home: -Infinity, End: Infinity };

  /** `clock` — the controller's (BoardClock); `ask` — how the day of a machine is asked; `timeZone` — the browser's own when none is given. */
  constructor({ clock = BOARD_CLOCK, pace = new PollPace(RunStrips.BEAT_MS), timeZone = undefined,
                ask = (host) => api(`/api/machine-runs?hostId=${encodeURIComponent(host)}`, { signal: AbortSignal.timeout(4000) }) } = {}) {
    Object.assign(this, { clock, pace, timeZone, ask });
    this.host = "";           // the machine the day is of
    this.said = {};           // what came of the questions (RunDay): the last answer, when it came, and why none came after it
    this.asked = null;        // the revision the last question was sent for; null — none was, or it brought no answer
    this.strips = new Map();  // a group's id → its strip as drawn last
    this.pointed = null;      // what the mouse lights (RunStrip.lit)
    this.walked = null;       // what the keys light, while the keyboard is on a strip
    this.place = null;        // where the keys stood last: the keyboard comes back there, a drawing of the whole page included
  }

  /** The drawer's document, with `node` () → the machine of the page and `patch` () → its page written in place. */
  bind(doc, { node, patch }) {
    Object.assign(this, { doc, node, patch });
    doc.addEventListener("builds-open", () => this.follow(this.node()));
    for (const type of ["mouseover", "mousemove"]) doc.addEventListener(type, (event) => this.point(event.buttons ? this.pointed : this.under(event)));
    doc.addEventListener("mouseout", (event) => { if (!event.relatedTarget) this.point(null); });   // out of the window
    doc.addEventListener("focusin", (event) => this.arrive(event));
    doc.addEventListener("focusout", (event) => { if (this.stripOf(event)) this.leave(); });
    doc.addEventListener("keydown", (event) => this.walk(event));
  }

  /** What is lit now: the last of the mouse and the keys to move says it. */
  get light() { return this.pointed ?? this.walked; }

  /** The strip of one group of machine `node`, made for one drawing of the drawer. `buildOf`: RunStrip. */
  strip(node, group, buildOf) {
    this.follow(node);
    const now = this.clock.now();
    const day = new RunDay(this.host === String(node.id) ? this.said : {}, node, now);
    const strip = new RunStrip(day, group, { buildOf, times: new RunTime({ lang, now: now * 1000, timeZone: this.timeZone }) });
    this.strips.set(strip.id, strip);
    return strip;
  }

  /** Asks for the day of machine `node` where the drawer is open and the answer the page holds is of another revision than the board's picture. */
  follow(node) {
    const host = String(node?.id ?? "");
    if (!host || !this.doc?.querySelector(MachineDrawer.BUILDS)) return;
    if (host !== this.host) Object.assign(this, { host, said: {}, asked: null });
    const wanted = String(node.runsRevision ?? ""), known = !this.said.error && this.said.answer?.revision === wanted;
    if (this.asked !== wanted && !known) void this.read(host, wanted);
  }

  /** One question at a time. One that brought nothing leaves the answer before it, which speaks up to the moment it came, and is asked again by the next
   *  drawing, less and less often (PollPace). So is one the controller answered with its journal unread (`failed`): what it has heard itself is drawn, and
   *  of all the rest nobody can speak. */
  async read(host, wanted) {
    let said;
    try {
      const answer = await this.pace.poll(async () => {
        this.asked = wanted;
        const answer = await this.ask(host);
        if (answer.failed) throw Object.assign(new Error("the journal is not read"), { answer });
        return answer;
      });
      if (answer === PollPace.SKIPPED) return;
      said = { answer, at: this.clock.now(), error: "" };
    } catch (err) {
      said = { ...this.said, ...(err?.answer ? { answer: err.answer, at: this.clock.now() } : {}), error: String(err?.message || err) };
    }
    // The page went to another machine meanwhile: its own question is on its way, or goes with the next drawing.
    if (host !== this.host) return;
    this.said = said;
    if (said.error) this.asked = null;
    this.patch();
  }

  stripOf(event) { return this.strips.get(event.target?.closest?.(".run-bar")?.dataset.tId); }

  /** What is under the mouse: a mark of a strip, or an assembly by its row in the drawer. */
  under(event) {
    const strip = this.stripOf(event);
    if (strip) {
      const box = event.target.closest(".run-bar").getBoundingClientRect(), part = (at, size) => Math.min(1, Math.max(0, at / size));
      const mark = strip.at(part(event.clientX - box.left, box.width), part(event.clientY - box.top, box.height));
      return mark && { group: strip.id, key: mark.key };
    }
    const row = event.target?.closest?.(".machine-builds .ui-legend-item");
    const cell = row?.dataset.buildId || row?.querySelector('[data-t="on-demand-list-row"]')?.dataset.tId;
    return cell ? { cell } : null;
  }

  point(light) {
    const was = this.pointed;
    if (light?.cell === was?.cell && light?.group === was?.group && light?.key === was?.key) return;
    this.pointed = light;
    this.paint();
  }

  /** The keyboard comes to a strip: to the mark under the mouse that pressed it, else to where it stood there last, else to the latest one. */
  arrive(event) {
    const strip = this.stripOf(event);
    if (strip) this.stand(strip, strip.step([this.pointed, this.place].find((light) => light?.group === strip.id)?.key, 0));
  }

  walk(event) {
    const strip = this.stripOf(event), by = RunStrips.STEPS[event.key];
    if (!strip || !by || event.ctrlKey || event.metaKey || event.altKey) return;
    event.preventDefault();
    const from = this.pointed?.group === strip.id ? this.pointed : this.walked;
    this.stand(strip, strip.step(from?.key, by));
  }

  stand(strip, mark) {
    this.walked = this.place = mark && { group: strip.id, key: mark.key };
    this.pointed = null;
    this.paint();
  }

  leave() {
    this.walked = null;
    this.paint();
  }

  /** The light on the strips drawn already. */
  paint() {
    for (const el of this.doc.querySelectorAll(".run-strip")) this.strips.get(el.dataset.runStrip)?.write(el, this.light);
  }
}

export const RUN_STRIPS = new RunStrips();
