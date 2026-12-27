// «Положить сюда» of the step «Place» (issue #753): a press chooses a place for the whole build, a saved one or a new one, and starts nothing. The
// controller lays the model there with its companions (POST /api/cell-ram-plan `placement`), as a gesture on the train does, and what it answers is
// the plan: the page counts no field of it. A model larger than one card is laid on the one chosen, and what does not fit goes where its engine puts it.
//
// Nothing changes before the answer but the press itself, and a refusal is said and changes nothing. An answer that comes after the build, its plan or
// its machine changed is of nothing any more.
import { t } from "./i18n.js";
import { MachinePlan } from "./machine-placement.js";
import { DraftTrain } from "./place-preview.js";

export class PlaceChoice {
  /** How long an answer is waited for, ms. */
  static WAIT_MS = 15000;

  constructor(builder) {
    Object.assign(this, { builder, asked: null, refused: null });
  }

  /** The place whose plan is on its way, "" while none is. */
  get busy() { return this.asked?.place ?? ""; }

  /** Why the place pressed last was not taken, {place, error}, while the build and its plan are what they were; else null. */
  get refusal() { return this.refused && this.refused.key === this.stamp(this.refused.cellId) ? this.refused : null; }

  /** The build `cellId` laid at `place`: a card by its number, "ram". */
  async lay(cellId, place) {
    const { builder } = this, { plan } = builder;
    if (this.asked || plan.busy || !builder.admin()) return;
    const request = this.asked = { place, key: this.stamp(cellId) };
    this.refused = null;
    builder.redraw();
    let laid = null, error = null;
    try {
      const { body, from, record, moved } = await this.question(cellId);
      const answer = await builder.train.write("/api/cell-ram-plan", { ...body, train: true, placement: DraftTrain.placement(place) }, AbortSignal.timeout(PlaceChoice.WAIT_MS));
      laid = { train: DraftTrain.candidate(answer?.train, body, answer), start: answer.start ?? null, chosen: { from, record }, moved };
    } catch (reason) {
      error = reason;
    }
    this.asked = null;
    const key = this.stamp(cellId);
    if (key === request.key && error) this.refused = { cellId, place, key, error };
    else if (key === request.key) plan.applyTrain(cellId, laid.train, laid);
    builder.redraw();
  }

  /** The build as it is asked about: a saved one by its record, a new one by what a start would keep of it, over the parts applied to it on the train
   *  (`from`). The place chosen before is no part of it. */
  async question(cellId) {
    const { builder: b } = this;
    if (cellId !== b.constructor.KEY) {
      const server = this.recordOf(cellId);
      if (!server) throw new Error(t("trainReload"));
      return { body: { ...b.train.question(server), hostId: b.host, cellId }, from: null, record: MachinePlan.recordOf(server), moved: MachinePlan.HOLDS.includes(server.phase) };
    }
    const launch = b.trainLaunch(), from = b.plan.on && b.plan.cellId === cellId ? b.plan.from : null;
    if (!launch) throw new Error(t("trainReload"));
    return { body: { hostId: launch.host, ...await DraftTrain.launchOf(b, launch, from) }, from, record: null, moved: false };
  }

  recordOf(cellId) { return this.builder.trainNode()?.servers?.find((one) => String(one.cellId) === cellId); }

  /** The build with its plan and its machine, as they are now: whatever of them changes while the controller answers, the answer is of another. */
  stamp(cellId) {
    const { builder: b } = this, server = cellId === b.constructor.KEY ? null : this.recordOf(cellId);
    return JSON.stringify([b.host, cellId, b.plan.key(false), server ? [MachinePlan.recordOf(server), MachinePlan.HOLDS.includes(server.phase)] : b.trainLaunch()]);
  }
}
