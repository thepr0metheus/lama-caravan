// The engine IDs in the Engine node of a machine's build window (issue #720, the owner's variant Б; the tiles are #748's): machine-build.js draws
// its engine step by the one grid of engine-id-grid.js (box `build`), an engine a tile (BuildTile), ordered by the marks of the model shown. Which
// IDs may be picked, the pick and the carry stay the builder's (MachineBuild `engines`, `put`, `down`); the marks, the grid's filter and search, the
// tiles with their «⋯», and whether the note of the engine picked is open are this class's — its own module, so the builder's long file does not
// grow (#677).
import { CaravanIcon } from "./caravan-icons.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdGrid } from "./engine-id-grid.js";
import { BuildTile } from "./engine-tile.js";
import { t } from "./i18n.js";
import { ModelFits, ModelFitsReading } from "./model-fits.js";
import { Menu } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class BuildIdGrid {
  /** `builder` is the build window (MachineBuild): the line it draws, its machine, who looks, its drawing. */
  constructor(builder) {
    this.builder = builder;
    // Its filter and its search, kept for the page across drawings and drafts — the operator's way of looking, not a pick.
    this.grid = new EngineIdGrid("build");
    // The engine whose note is shown whole: another engine picked shows its own on one line.
    this.opened = "";
  }

  /** The model the marks are kept by (model-fits.js): the line's own folder; "" for a file that lies straight in the library, which a
   *  mark is never kept for. */
  model() {
    const line = this.builder.drawn.line;
    return line?.rated ? String(line.name || "") : "";
  }

  /** The marks of the model shown (`model`), from the page's one reading of them (ModelFitsReading.PAGE, asked once while the builder is
   *  bound; what they change is drawn as the IDs' own table is, MachineBuild `catalogChanged`): none while it is not read — no mark is no
   *  opinion, and the IDs stand in the table's order. */
  marks() {
    const reading = ModelFitsReading.PAGE, b = this.builder;
    if (b.bound && !reading.fits && reading.state === "") reading.read().then(b.catalogChanged, b.catalogChanged);
    return ModelFits.of(reading.fits, this.model());
  }

  /** Whether the marks are known: "read", "reading", or "unread" when the asking failed. A mark not read is not «not marked» (issue #748). */
  reading() {
    const { fits, state } = ModelFitsReading.PAGE;
    return fits ? "read" : state === "failed" ? "unread" : "reading";
  }

  /** What is said over the search while no ID is picked: that the marked ones come first, that there are no marks and how one comes, or — while the
   *  marks are not known, or are never kept for this file — only that any ID can be picked. */
  hint() {
    if (this.reading() !== "read" || !this.model()) return t("engineHintAny");
    return t(this.builder.engines().some((card) => card.fit) ? "engineHintMarked" : "engineHintNoMarks");
  }

  /** The grid (EngineIdGrid.html), an engine a tile; `notes` are the rows the engines' notes are read from. */
  html(notes) {
    const b = this.builder, { grid } = this;
    const at = { builder: b, grid, host: b.host, catalog: b.engineCatalog, notes, model: this.model(), editable: !!b.admin?.(), marked: this.reading() === "read" };
    return grid.html(b.engines(), { host: b.host, words: t, tile: (tile) => new BuildTile(tile, at).html() });
  }

  /** The item that opens the engine's parameters on /params, in this tab: the launch being built is there on the way back (MachineBuild
   *  `rememberReturn`). */
  static paramsItem(runner) {
    return { text: t("launchJumpParams"), mark: CaravanIcon.html("params"), href: EngineGroups.href("parameters", runner), title: t("launchJumpParamsHint"),
             attrs: `data-launch-catalog data-t="engine-menu-params" data-t-id="${escapeHtml(runner)}"` };
  }

  /** The «⋯» of an engine — its tile's, and the one over the grid while its ID is picked (`hook`, `id`: whose it is) — with `items` and the owner's
   *  block of it for the model shown, set or taken off (LaunchSettingsPanel.blockEngine): offered to an administrator, of an engine the registry
   *  has, once the blocks are read; shut while a launch starts or while the last word of it is on its way. "" with nothing to offer. */
  static menuHtml(builder, card, { hook, name, id = card.runner, note = "", items = [] }) {
    const own = escapeHtml(id), blocks = card.blockable && builder.admin?.() && builder.warnings !== null;
    const busy = builder.starting() || builder.panel.blocks(card.runner);
    const block = { text: t(card.unwanted ? "launchEngineUnblock" : "machineBuildBlockEngine"), mark: CaravanIcon.html(card.unwanted ? "restore" : "blocked"), disabled: busy,
                    title: busy ? t("launchSafetyBusy") : "", attrs: `data-launch-warning="${escapeHtml(card.runner)}" data-t="engine-menu-block" data-t-id="${own}"` };
    const all = [...items, ...(blocks ? [block] : [])];
    return all.length ? new Menu({ label: t("engineTileActs", { engine: name }), items: all, note, over: true, toggle: `data-t="${hook}" data-t-id="${own}"` }).html() : "";
  }

  /** The note of engine `runner` shown whole, or put back to its one line. */
  openNote(runner) { this.opened = this.opened === runner ? "" : runner; }

  /** A press of the step's own: a filter, «Show all», a star — the model's mark set or taken off (`star`) —, the note opened; null for any other. */
  clicked(target) {
    const star = target?.closest?.('[data-fit-grid="build"] [data-fit-set]'), note = target?.closest?.("[data-engine-note-open]");
    if (star) return this.star(star);
    if (note) this.openNote(note.dataset.engineNoteOpen);
    else if (!this.grid.clicked(target)) return null;
    this.builder.redraw();
    return true;
  }

  /** A star of the grid pressed (EngineIdGrid.star). */
  star(node) {
    const b = this.builder;
    return this.grid.star(node, ModelFitsReading.PAGE, { editable: !!b.admin(), draw: () => b.redraw() });
  }
}
