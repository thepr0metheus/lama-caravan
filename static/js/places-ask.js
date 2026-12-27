// Where one build can stand on its machine, asked of the controller (POST /api/cell-places, issue #753): the step «Place» draws a row a place from
// the answer and works nothing out itself. The controller weighs every place by the rules a start goes by, from the machine's last report, and asks
// the machine nothing.
//
// One question at a time, and only while the step is open: a new one when another build or plan is shown, or when the machine reported a figure the
// step shows as another one. An answer of another build is never laid on this one: it goes with its question. The last answer of the same build stays
// on the screen while the next one is on its way.
import { DraftTrain, PlacePreview } from "./place-preview.js";

export class PlacesAsk {
  static PATH = "/api/cell-places";
  /** How long an answer is waited for, ms. */
  static WAIT_MS = 15000;

  /** @param write (path, body, signal) → the controller's answer, a refusal thrown; @param draw () → the step drawn again. */
  constructor({ write = async () => null, draw = () => {} } = {}) {
    Object.assign(this, { write, draw });
    this.forget();
  }

  /** Nothing is asked any more, and what was said is of no build. */
  forget() {
    clearTimeout(this.pending?.timer);
    this.pending?.abort.abort();
    this.question = this.pending = this.answer = this.error = this.body = null;
    this.key = this.report = "";
  }

  /** What is known of the places of `question` (PlaceQuestion; null: nothing is asked) on the machine that last said `report`. */
  of(question, report = "") {
    const key = question?.key || "";
    if (key !== this.key) this.forget();
    const news = !!question && (!this.question || report !== this.report);
    Object.assign(this, { question, key, report });
    if (news) this.ask();
    return this;
  }

  /** "none" — nothing is asked; "asking" — nothing is known yet; "said" — `answer`; "failed" — none came, and `error` says why. `body` is the question last put
   *  to the controller. */
  get state() {
    if (!this.question) return "none";
    return this.answer ? "said" : this.pending ? "asking" : "failed";
  }

  /** Asked again by hand, after no answer came. */
  again() {
    this.ask();
    this.draw();
  }

  async ask() {
    if (this.pending) return;
    const { question, report } = this;
    const request = this.pending = { abort: new AbortController() };
    request.timer = setTimeout(() => request.abort.abort(), PlacesAsk.WAIT_MS);
    let answer = null, error = null;
    try {
      const body = await question.body();
      if (this.pending !== request) return;
      this.body = body;
      answer = await this.write(PlacesAsk.PATH, body, request.abort.signal);
      if (!Array.isArray(answer?.places)) throw answer?.error ? answer : new Error("the answer names no places");
    } catch (reason) {
      answer = null;
      error = reason;
    }
    if (this.pending !== request) return;
    clearTimeout(request.timer);
    Object.assign(this, { pending: null, answer, error });
    if (report !== this.report) this.ask();
    this.draw();
  }
}

/** What is asked: `key` tells one question from another, `body` () is the question itself, at once or as a promise. */
export class PlaceQuestion {
  constructor(key, body) {
    Object.assign(this, { key: JSON.stringify(key), body });
  }

  /** A saved build is asked by its cell alone, and the controller reads its record. A plan may add to it: the settings with a part of the model
   *  moved, and the builds that stop before it starts on one place. Both are an administrator's to ask. */
  static saved(builder, { id, server }) {
    const { plan, host } = builder;
    const planned = plan?.on && plan.cellId === id && builder.admin();
    const body = { hostId: host, cellId: id };
    if (planned && plan.part) {
      const build = builder.keptBuild(server, id);
      if (!build || build.refusal) return null;
      const { config, values, engineId } = build.laid(plan.fields);
      Object.assign(body, { config, ...(values ? { values } : {}), engineId: engineId || String(server.engineId || "") });
    }
    if (planned && plan.evict.length) Object.assign(body, PlaceQuestion.stops(builder));
    // The record is a part of the question: another hand may save it while the step is open.
    return new PlaceQuestion([body, server.slotConfig, server.slotValues, server.engineId], () => body);
  }

  /** A new build is asked by its settings, once it is locked: what a start would keep of it, with the parts of it that were moved. A guest's is not
   *  asked: the controller weighs only kept builds for one. */
  static draft(builder) {
    const launch = builder.trainLaunch();
    if (!launch || !builder.admin()) return null;
    const { plan } = builder, planned = plan?.on && plan.cellId === builder.constructor.KEY;
    const from = planned ? plan.from : null;
    const stops = planned && plan.evict.length ? PlaceQuestion.stops(builder) : {};
    return new PlaceQuestion([launch, from && [from.config, from.values, from.engineId], stops],
      async () => ({ hostId: launch.host, ...await DraftTrain.launchOf(builder, launch, from), ...stops }));
  }

  /** The place a plan lays the build at, and the runs that stop before it starts there. */
  static stops(builder) {
    return { placement: DraftTrain.placement(builder.plan.destination), evict: PlacePreview.stops(builder) };
  }

  /** What the machine last said of its memory and of what runs on it, to a tenth of a GiB: the figures the step shows. A figure that moved by less
   *  than it shows is no news. */
  static report(node, groups = []) {
    const tenth = (gib) => (Number.isFinite(gib) ? Math.round(gib * 10) : null);
    const mib = (value) => tenth(Number.isFinite(value) ? value / 1024 : NaN);
    const { totalGb, usedGb, availableGb } = node?.cpu?.ram || {};
    return JSON.stringify([node?.online, [totalGb, usedGb, availableGb].map(tenth),
      (node?.gpus || []).map((gpu) => [gpu.index, gpu.available, mib(gpu.memoryTotalMiB), mib(gpu.memoryFreeMiB)]),
      (node?.servers || []).map(({ cellId, pid, phase }) => [cellId, pid, phase]), groups.map((group) => [group.launchKey, group.on])]);
  }
}
