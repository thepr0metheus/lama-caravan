// The grid of engine IDs in a saved build's settings (issue #720, the owner's variant Б; the tiles are #748's): the picker of cell-settings.js draws
// its choice by the build window's own grid (engine-id-grid.js, box `settings:<key>`), an engine a tile (SettingsTile), ordered by the marks of the
// models this class reads. Which ID the build is on, the trial and «Взять» stay the settings' (CellSettings); the marks, the grid's filter
// and search, the tiles and what the picker offers are this class's — its own module, so the settings' long file does not grow (#677). It is a card
// of its own, whatever stands over it.
import { EngineIdGrid } from "./engine-id-grid.js";
import { SettingsTile } from "./engine-tile.js";
import { lang as pageLang, t } from "./i18n.js";
import { runnerRegistry } from "./llama-edit.js";
import { ModelFits, ModelFitsReading } from "./model-fits.js";
import { OwnLine } from "./own-line.js";
import { RunnerOffer } from "./runner-offer.js";
import { StageParts } from "./stage-parts.js";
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

  /** Whether a build may be put on engine ID `row`: a registered engine or a ready line of its own, else `why` in words. No ID is refused for the build's
   *  model file (the owner's variant Б): the marks order the grid, and the engine says at its start, in the build's log, what it cannot read.
   *  `ownModel`: its engine takes no file of the library (RunnerOffer: its own weights, an engine of its own) — no refusal, the tile says it. */
  static offer(row) {
    if (!row?.engine) return { ok: false, why: t("bvIdNoEngine") };
    const line = OwnLine.of(row);
    if (line && !line.starts) return { ok: false, why: line.why() };
    const runner = runnerRegistry().find((one) => one.id === row.engine) || line?.row();
    return runner ? { ok: true, why: "", ownModel: !RunnerOffer.offered(runner) } : { ok: false, why: t("bvIdNoRunner", { engine: row.engine }) };
  }

  /** What the grey number on an ID is, for the end of the toolbar: a number of aliases as it stands there, with its words. */
  static legendHtml() {
    return `<span>${escapeHtml(t("bvIdAliases", { n: 12 })).replace(/\p{Nd}+/u, (n) => `<b class="engine-version-count">${n}</b>`)}</span>`;
  }

  /** The grid of the engine IDs build `key` (its reading `reading`) can be put on: every ID with an engine, the ones model `model` is
   *  marked for first, then the ones whose version is on the build's machine `host`; a search, the filters with their counts and a star on
   *  each ID where the person may set marks (`editable`). `trial` is the ID tried, `catalog` the engines' catalog, which says what each engine does;
   *  `hook` the test hook of an ID, the settings' own. An ID of no engine is not drawn. */
  html(key, reading, { model, host, trial, editable, hook, catalog = null }) {
    const grid = this.grid(key), marks = this.fits.fits;
    const cards = EngineIdGrid.cards(reading.catalog.engineIds, { marks: ModelFits.of(marks, model), host, runners: runnerRegistry(), catalog, words: t, language: pageLang });
    const at = { build: key, reading, trial, hook, grid, host, catalog, model, editable, marked: !!marks };
    return StageParts.cardHtml([{ body: grid.html(cards, { host, words: t, legend: SettingsIdGrid.legendHtml(), tile: (tile) => new SettingsTile(tile, at).html() }) }]);
  }
}
