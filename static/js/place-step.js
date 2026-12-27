// The step «Place» of the launch block (issue #753, the owner's choice of 2026-12-27, «места строками»): what outlives one drawing of it — the question asked of
// the controller and its answer (places-ask.js), the press whose plan is on its way (place-choice.js), the parts named by the controller, the change in the
// start command, what the person unfolded — and the presses made in it. What one drawing knows is place-now.js, and launch-place-stage.js draws it.
import { InPlace } from "./in-place.js";
import { MachinePlan } from "./machine-placement.js";
import { PartPlanAsk, PartRows, PlanPart } from "./part-places.js";
import { PlaceChoice } from "./place-choice.js";
import { PlaceCommand } from "./place-command.js";
import { DraftPlaces, SavedPlaces } from "./place-now.js";
import { PlaceQuestion, PlacesAsk } from "./places-ask.js";

export class PlaceStep {
  /** The step's own room in the stage. */
  static ROOM = "[data-stage-room]";

  constructor(builder) {
    // The block alone is drawn again for what the controller said: the page over it stays as it is.
    const draw = () => (builder.patch || builder.redraw)();
    Object.assign(this, { builder, draw, forgot: "", unfolded: {}, kept: null });
    this.asked = new PlacesAsk({ write: (...said) => builder.panel.deps.write(...said), draw });
    this.choice = new PlaceChoice(builder);
    this.partsAsked = new PartPlanAsk();
    this.command = new PlaceCommand({ preview: (...said) => builder.preview(...said), draw });
  }

  /** The step of a saved build, as it is now. @param open whether the step is on the stage: a shut one asks nothing */
  saved({ inspection, open, ...given }) {
    const { builder: b } = this, { id, server, facts = {} } = inspection, admin = !!b.admin(), config = server.slotConfig || {};
    this.shows(id);
    const parts = open && admin ? this.partsAsked.of(id, config, b.host, this.draw) : PartPlanAsk.UNASKED;
    const rows = PartRows.of(facts.parts ?? null, parts.parts);
    // What a drag takes off a row of the parts is read off the drawing (machine-build.js `carryOf`).
    b.partsDrawn = { cellId: id, rows: rows || [] };
    // The aliases a plan's values are written by may be on their way: the question is made once they are read.
    const said = this.ask(open, () => PlaceQuestion.saved(b, { id, server }), "asking");
    return new SavedPlaces(this, { id, admin, server, withheld: Object.values(b.constructor.withheld(inspection)).find(Boolean) || "", ...given, ...said, kept: this.keptOf(id, server, said.answer), cell: inspection.cell || {}, lack: facts.lack,
      parts: rows, partsWhy: this.partsWhy, partsAsked: parts.state, config });
  }

  /** The step of the build being assembled. @param partsOf (record) → the files of a build by its fields (machine-models.js MachineModels.partsOf) */
  draft({ open, partsOf = () => null, ...given }) {
    const { builder: b } = this, id = b.constructor.KEY, locked = !!b.assembly.fixed, said = this.ask(open && locked, () => PlaceQuestion.draft(b), "none");
    this.shows(id);
    // The fields as they were asked about name the companions the caravan adds to the model picked.
    const config = said.body?.config || b.constructor.config(b.launch()), trained = this.trained(id);
    // What holds a new build back wherever it is laid is in its facts, and «Power» says it.
    return new DraftPlaces(this, { id, admin: !!b.admin(), locked, withheld: "", ...given, ...said, kept: null, cell: b.drawn.cells.get(id) || {}, lack: b.quantCard()?.lack ?? null,
      parts: locked ? PartRows.of(partsOf({ slotConfig: config }), trained.parts) : null, partsWhy: this.partsWhy, partsAsked: trained.state, config });
  }

  /** Why nobody can name the parts of the build. */
  get partsWhy() { return this.builder.drawn.rows === null ? "placeStepPartsUnread" : "placeStepPartsUnknown"; }

  /** What the controller says of the parts of a new build: the answer its train is drawn of, for a part is taken off the train (part-places.js TrainCarry). */
  trained(id) {
    const { train } = this.builder, now = train?.inspection?.id === id && train.local?.active ? train.draft || train.current : null;
    return { state: now ? "said" : train?.failure ? "failed" : "asking", parts: now && PlanPart.list(now) };
  }

  /** What was unfolded, and the peak forgotten, are of one build. */
  shows(id) {
    if (this.unfolded.id !== id) Object.assign(this, { unfolded: { id }, forgot: "" });
  }

  /** What the controller says of the places; `without`: the state while there is nothing to ask yet. */
  ask(open, question, without) {
    const now = open ? question() : null, { state, answer, error, body } = this.asked.of(now, now ? this.report : "");
    return { state: open && !now ? without : state, answer, error, body };
  }

  /** What the machine last said, with the groups «On demand» that hold its cards: news of either asks anew. */
  get report() {
    const { builder: b } = this;
    return PlaceQuestion.report(b.trainNode?.(), b.launchGroup?.demand.groups().forHost(b.host));
  }

  /** The last answer about the build as it is kept, with nothing of a plan in the question: the facts of the step stay of the place it stands at. */
  keptOf(id, server, answer) {
    const { plan, host } = this.builder, record = JSON.stringify([host, id, MachinePlan.recordOf(server)]);
    const plain = !(plan?.on && plan.cellId === id && (plan.part || plan.evict.length));
    if (answer && plain) this.kept = { record, answer };
    return this.kept?.record === record ? this.kept.answer : null;
  }

  // ── the presses ──────────────────────────────────────────────────────────────────────────────────────

  /** A press in the step: true where it was the step's own and is done. */
  clicked(e) {
    const at = (hook) => e.target?.closest?.(`[${hook}]`), lay = at("data-place-lay"), fold = at("data-place-fold")?.dataset.placeFold;
    if (lay) this.choice.lay(lay.dataset.placeBuild, lay.dataset.placeLay);
    else if (at("data-place-again")) this.asked.again();
    else if (fold) {
      this.unfolded[fold] = at("data-place-fold").getAttribute("aria-expanded") !== "true";
      this.draw();
    } else {
      // The controller forgets the peak by a press of its own (peak-mark.js PeakMark.bind), and the row says that it did.
      this.forgot = at("data-machine-peak-forget")?.dataset.machinePeakForget || this.forgot;
      return false;
    }
    return true;
  }

  /** The step written over the one on the stage, so that a press, a scroll and the caret stay where they are; false where the stage shows, or is to show,
   *  another step. */
  static over(stage, html) {
    if (!stage?.querySelector?.(PlaceStep.ROOM) || !html.includes(" data-stage-room ")) return false;
    InPlace.write(stage, html);
    return true;
  }
}
