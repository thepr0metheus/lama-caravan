// The grid of engine IDs in a saved build's settings (issue #720, the owner's variant Б): the picker of cell-settings.js draws its choice by
// the build window's own grid (engine-id-grid.js, box `settings:<key>`) with the settings' card round each face, ordered by the marks of the
// models this class reads. Which ID the build is on, the trial and «Взять» stay the settings' (CellSettings); the marks, the grid's filter
// and search, the cards and what the picker offers are this class's — its own module, so the settings' long file does not grow (#677).
import { EngineIdGrid } from "./engine-id-grid.js";
import { lang as pageLang, t } from "./i18n.js";
import { runnerRegistry } from "./llama-edit.js";
import { ModelFits, ModelFitsReading } from "./model-fits.js";
import { RunnerOffer } from "./runner-offer.js";
import { escapeHtml } from "./utils.js";

export class SettingsIdGrid {
  /** `fits` is the reader of the marks handed in, else the page's one (model-fits.js), taken at its first use. */
  constructor(fits = null) {
    this.reader = fits;
    this.box = null;
  }

  /** The reader of the marks of the models (GET/POST /api/model-fits): the one handed in, otherwise the page's one — the build window reads
   *  it too, so a star pressed in one is the mark the other draws —, taken at its first use, never while the modules evaluate. */
  get fits() {
    this.reader ??= ModelFitsReading.PAGE;
    return this.reader;
  }

  /** The marks, asked of the controller while the page holds none and no asking is on its way: `redraw` is heard when they come and when
   *  the asking failed — the grid orders nothing by marks then, and the next opening asks again. Whether it asked. */
  read(redraw) {
    const reading = this.fits;
    if (reading.fits || reading.asking) return false;
    reading.read().then(redraw, redraw);
    return true;
  }

  /** The grid of build `key`: its filter and the words searched; another build's is a grid of its own. */
  grid(key) {
    const id = `settings:${key}`;
    if (this.box?.id !== id) this.box = new EngineIdGrid(id);
    return this.box;
  }

  /** Whether a build may be put on engine ID `row`: an ID with an engine the registry has. No ID is refused for the build's model file
   *  (the owner's variant Б): the marks order the grid, and the engine says at its start, in the build's log, what it cannot read. {ok,
   *  why}: why is the words of a refusal — or, on an offered ID, of an engine that takes no file of the library (RunnerOffer: its own
   *  weights, an engine of its own), said in the card's reason as the build window's card says it (machine-build.js `engines`), so one
   *  card says one thing on both pages. */
  static offer(row) {
    if (!row?.engine) return { ok: false, why: t("bvIdNoEngine") };
    const runner = runnerRegistry().find((one) => one.id === row.engine);
    if (!runner) return { ok: false, why: t("bvIdNoRunner", { engine: row.engine }) };
    return RunnerOffer.offered(runner) ? { ok: true } : { ok: true, why: t("machineBuildOwnWeights") };
  }

  /** The grid of the engine IDs build `key` (its reading `reading`) can be put on: every ID with an engine, the ones model `model` is
   *  marked for first, then the ones whose version is on the build's machine `host`; a search, the filters with their counts and a star on
   *  each card where the person may set marks (`editable`). Each card is the settings' (`cardHtml`). An ID of no engine is not drawn. */
  html(key, reading, { model, host, trial, editable, hook }) {
    const grid = this.grid(key);
    const cards = EngineIdGrid.cards(reading.catalog.engineIds, { marks: ModelFits.of(this.fits.fits, model), host, runners: runnerRegistry(),
                                                                    words: t, language: pageLang });
    return grid.html(cards, { host, words: t, card: (card) => SettingsIdGrid.cardHtml(grid, key, reading, card, { model, host, trial, editable, hook }) });
  }

  /** An engine ID's card: its face by the grid (EngineIdGrid.innerHtml — the engine and the ID, the version and the badges, the reason,
   *  or the refusal in the reason's place), then how many aliases have a command on it and whether the build is on it now; beside the
   *  button its star. The ID the build is on and the one tried (`trial`) stand out; a refused one is disabled. `hook` is the card's test
   *  hook, the settings' own. */
  static cardHtml(grid, key, reading, card, { model, host, trial, editable, hook }) {
    const said = SettingsIdGrid.offer(card.row);
    const current = card.key === reading.number;
    const n = reading.catalog.aliases.filter((alias) => alias.commands?.[card.key]).length;
    const state = current ? "current" : said.ok ? "offered" : "refused";
    const cls = `fit-card cws-eid-card${card.fit ? ` is-${card.fit.source}` : ""}${current ? " is-current" : ""}${card.key === trial ? " is-trial" : ""}`
      + (said.ok ? "" : " is-dim");
    const count = [t("bvIdAliases", { n }), current ? t("bvIdNow") : ""].filter(Boolean).join(" · ");
    return `<div class="fit-card-wrap"${grid.wordsAttr(card)}><button type="button" class="${cls}" data-cell-settings-pick="${escapeHtml(card.key)}"`
      + ` data-t="${hook}" data-t-id="${escapeHtml(`${key}:${card.key}`)}" data-t-state="${state}" aria-pressed="${current}"${said.ok ? "" : " disabled"}>`
      + EngineIdGrid.innerHtml(card, { host, words: t, day: ModelFits.day(pageLang), why: said.why || "" })
      + `<span class="cws-eid-count">${escapeHtml(count)}</span></button>${EngineIdGrid.starHtml(model, card, { editable, words: t })}</div>`;
  }
}
