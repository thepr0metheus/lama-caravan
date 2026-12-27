// The step «Place» of the launch block as it is drawn (issue #753, the owner's choice of 2026-12-27, «места строками»): the row of facts over it and one card
// under it — what is to be known first, the places of the machine a row each (place-rows.js), the parts of the build (place-parts.js) — and at its foot the
// plan, while one is laid (place-plan.js). What it says is the step's (place-now.js); nothing is decided here.
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { PlaceParts } from "./place-parts.js";
import { PlacePlan } from "./place-plan.js";
import { PlaceRows } from "./place-rows.js";
import { StageParts } from "./stage-parts.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class PlaceStage {
  /** The mark of a note, by its tone. */
  static MARKS = { "": "info", warn: "warn", bad: "warn" };

  /** @param view what the step is drawn of: MachineBuild.pathView, or its cellView for a build that is `saved`; `view.place` is the step as it is now */
  constructor(view, { saved = false } = {}) {
    Object.assign(this, { view, saved, now: view.place, builder: view.builder });
  }

  /** A new build's step: nothing is counted before it is locked. */
  static draftHtml(view) { return new PlaceStage(view).html(); }

  /** A saved build's step: where it stands, and where else it may go. */
  static savedHtml(view) { return new PlaceStage(view, { saved: true }).html(); }

  html() {
    const { now, view } = this, foot = now.plan ? new PlacePlan(now, view.facts).html() : "";
    return `<div class="place-room" data-stage-room data-t="machine-build-place" data-t-id="${escapeHtml(now.id)}" data-t-state="${now.state}">${this.factsHtml()}`
      + `<div class="stage-card place-card" data-t="machine-build-place-card">${this.noteHtml()}<div class="place-list" data-stage-list>${this.rowsHtml()}${this.partsHtml()}</div>${foot}</div></div>`;
  }

  // ── the row of facts ─────────────────────────────────────────────────────────────────────────────────

  factsHtml() {
    const { now } = this, id = escapeHtml(now.id);
    return StageParts.factsHtml(now.facts().map((fact) => (fact.forget ? { ...fact, html: PlaceStage.peakHtml(fact, id) } : fact)),
      { attrs: `data-t="machine-build-place-facts" data-t-id="${id}"`, end: now.drags ? `<span class="stage-ends">${this.dragHtml()}</span>` : "" });
  }

  static peakHtml({ text }, id) {
    return `<bdi>${escapeHtml(text)}</bdi> ${new Button({ kind: "quiet", text: t("placeStepForget"), title: t("peakForgetTip"),
      attrs: `data-machine-peak-forget="${id}" data-machine-own data-t="machine-build-place-forget" data-t-id="${id}"` }).html()}`;
  }

  /** The build taken by the hand onto a lane over the step (machine-plan.js MachineDrag). */
  dragHtml() {
    const id = escapeHtml(this.now.id);
    return `<button type="button" class="place-drag" data-machine-pick="${id}" aria-pressed="${!!this.view.on}" title="${escapeHtml(t("placeStepDragTip"))}" data-t="machine-build-cargo" data-t-id="${id}">`
      + `<span aria-hidden="true">${CaravanIcon.html("grip")}</span><b>${escapeHtml(t("placeStepDrag"))}</b></button>`;
  }

  // ── the card ─────────────────────────────────────────────────────────────────────────────────────────

  noteHtml() {
    const note = this.now.note(this.view);
    if (!note) return "";
    const presses = note.presses.map(({ text, attrs, main }) => new Button({ kind: main ? "main" : "plain", text, attrs: `${attrs} data-machine-own` }).html()).join("");
    return `<div class="place-note${note.tone ? ` is-${note.tone}` : ""}" role="${note.tone ? "alert" : "status"}" data-t="machine-build-place-note" data-t-id="${note.id}">`
      + `<span aria-hidden="true">${CaravanIcon.html(PlaceStage.MARKS[note.tone])}</span><p${note.tip ? ` title="${escapeHtml(note.tip)}"` : ""}>${escapeHtml(note.words)}</p>${presses}</div>`;
  }

  rowsHtml() {
    const { now } = this;
    return new PlaceRows({ rows: now.rows, state: now.state, head: now.head, best: now.best, planned: now.planned, busy: now.step.choice.busy, press: now.press, moves: now.moves,
      cancel: this.builder.plan?.busy ? "" : "data-machine-plan-cancel", key: now.id }).html();
  }

  /** What the model is made of. Of a new build it is known once the build is locked. */
  partsHtml() {
    const { now, saved } = this;
    if (!now.locked) return "";
    return new PlaceParts({ rows: now.parts, why: now.partsWhy, asked: now.partsAsked, config: now.config, memory: saved, moves: now.admin, train: !saved,
      planned: now.part && { kind: now.part.kind, goes: now.partGoes.place }, note: now.draftTip, gone: now.gone, unfolded: now.step.unfolded, key: now.id }).html();
  }
}
