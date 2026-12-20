// The grid of engine IDs in the Engine node of a machine's build window (issue #720, the owner's variant Б): machine-build.js draws its
// engine step by the one grid of engine-id-grid.js (box `build`), with the builder's card round each face, ordered by the marks of the
// model shown. Which cards may be picked, the pick and the carry stay the builder's (MachineBuild `engines`, `put`, `down`); the marks, the
// grid's filter and search, the card and its star are this class's — its own module, so the builder's long file does not grow (#677).
import { CaravanIcon } from "./caravan-icons.js";
import { EngineIdGrid } from "./engine-id-grid.js";
import { EngineNote } from "./engine-note.js";
import { lang, t } from "./i18n.js";
import { ModelFits, ModelFitsReading } from "./model-fits.js";
import { escapeHtml } from "./utils.js";

export class BuildIdGrid {
  /** `builder` is the build window (MachineBuild): the line it draws, its machine, the card its inspector opens, who looks, its drawing. */
  constructor(builder) {
    this.builder = builder;
    // Its filter and its search, kept for the page across drawings and drafts — the operator's way of looking, not a pick.
    this.grid = new EngineIdGrid("build");
  }

  /** The model the marks are kept by (model-fits.js): the line's own folder; "" for a file that lies straight in the library, which a
   *  mark is never kept for. */
  model() {
    const line = this.builder.drawn.line;
    return line?.rated ? String(line.name || "") : "";
  }

  /** The marks of the model shown (`model`), from the page's one reading of them (ModelFitsReading.PAGE, asked once while the builder is
   *  bound): none while it is not read — no mark is no opinion, and the cards stand in the table's order. */
  marks() {
    const reading = ModelFitsReading.PAGE, b = this.builder;
    if (b.bound && !reading.fits && reading.state === "") reading.read().then(() => b.redraw(), () => b.redraw());
    return ModelFits.of(reading.fits, this.model());
  }

  /** An engine ID's card (MachineBuild `engines`) in its state `state` (MachineBuild.cardState), the one picked where `on`: its face by the
   *  grid (EngineIdGrid.innerHtml: the engine and the ID, the version and the badges, the reason — or why the page refuses it, in the
   *  reason's place), the tick of the one picked; beside the button its star (an administrator's press, which marks and picks nothing) and
   *  its ⋯. Pressed or carried to the path it is put in its place; a refused one says so to a screen reader and is not taken into the hand
   *  (MachineBuild `down`). Its outer node carries the words the search finds it by (EngineIdGrid.wordsAttr). */
  cardHtml(card, on, state) {
    const b = this.builder, id = escapeHtml(`engine:${card.key}`);
    const title = [EngineNote.join(`${card.name} · ${card.named.label}`, card.note), card.why].filter(Boolean).join(" · ");
    const cls = `machine-build-card is-engine fit-card${card.fit ? ` is-${card.fit.source}` : ""}${on ? " is-on" : ""}${card.ok ? "" : card.unwanted ? " is-blocked" : " is-dim"}`;
    const more = `<button type="button" class="launch-card-more" data-launch-more="${escapeHtml(card.key)}" data-launch-kind="engine" data-t="machine-build-card-more"`
      + ` data-t-id="${id}" aria-label="${escapeHtml(t("launchDetails"))}" aria-expanded="${b.panel.card === card.key}">${CaravanIcon.html("more")}</button>`;
    const star = EngineIdGrid.starHtml(this.model(), card, { editable: !!b.admin?.(), words: t });
    return `<div class="launch-card-wrap is-engine is-fit"${this.grid.wordsAttr(card)}><button type="button" class="${cls}" data-build-card="engine"`
      + ` data-build-key="${escapeHtml(card.key)}" data-t="machine-build-card" data-t-id="${id}" data-t-state="${state}"`
      + ` title="${escapeHtml(title)}" aria-pressed="${on}"${card.ok ? "" : ' aria-disabled="true"'}>`
      + EngineIdGrid.innerHtml(card, { host: b.host, words: t, day: ModelFits.day(lang), why: card.why })
      + `${on ? `<span class="machine-build-tick" aria-hidden="true">${CaravanIcon.html("done")}</span>` : ""}</button>${star}${more}</div>`;
  }

  /** A star of the grid pressed: the model's mark for that ID set or taken off at the controller (POST /api/model-fits, an administrator's),
   *  and the grid drawn again in the order the marks put it now. A refusal is said; nothing else changes — the star only marks, it picks
   *  nothing. Whether a word went. */
  star(node) {
    const b = this.builder;
    return ModelFitsReading.PAGE.press(node, { editable: !!b.admin(), done: () => b.redraw() });
  }
}
