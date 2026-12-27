// One grid of every engine ID a build can run by (issue #720, the owner's variant Б of 19.12.2026): the build window's first step on a
// machine's page (machine-build.js) and the «Engine ID» field of a saved build's settings (cell-settings.js) draw their choice by it. No
// engine ID with an engine is refused for the model's file: the marks only order the IDs — seen working first, said next, the rest
// after them, the ones whose version is on the machine before the others (model-fits.js `ordered`) — and a star beside each ID sets the mark
// or takes it off where it stands. A search and three filters — all, marked, on this machine — say how many IDs each shows; a filter that shows
// nothing says so and how to get back.
//
// An engine is one tile with all its IDs in it (issue #748, the owner's «2 · Движок и его версии» of 22.12.2026; a card an ID until then): the
// grid puts the IDs together (`tiles`), the page draws the tile (`tile` of `html`; engine-tile.js) and says there what it refuses on its own —
// the owner's block of an engine for a model, the machine's gate, an engine the registry lacks; the grid decides nothing of it. The search
// typed into the grid (`typed`) hides the IDs it does not find in place, by the rule the drawing hides them by (`wordsAttr`), and a tile left
// with none goes with them, by the styles alone (launch-engine.css). A machine is handed in by its id (`host`), which its versions are found by;
// the words name it as the board does (HostWords.nameOf, #736).
import { CaravanIcon } from "./caravan-icons.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineNote } from "./engine-note.js";
import { EngineWords } from "./engine-words.js";
import { HostWords } from "./host-words.js";
import { FitPicker, ModelFits } from "./model-fits.js";
import { escapeHtml } from "./utils.js";
import { VersionOrder } from "./version-order.js";

export class EngineIdGrid {
  /** The filters, in the toolbar's order: every ID, the ones the model is marked for, the ones whose version is on the machine. */
  static FILTERS = ["all", "fit", "host"];

  /** The words of each filter's pill. */
  static PILLS = { all: "fitFilterAll", fit: "fitFilterFit", host: "fitFilterHost" };

  /** `id` names the grid's box on the page (`data-fit-grid`): its presses and its search are this grid's alone. */
  constructor(id) {
    this.id = String(id ?? "");
    this.filter = "all";
    this.query = "";
  }

  /** A filter pressed: whether the grid changed. */
  choose(filter) {
    if (!EngineIdGrid.FILTERS.includes(filter) || filter === this.filter) return false;
    this.filter = filter;
    return true;
  }

  /** Words typed into the search: whether they changed. */
  search(query) {
    const said = String(query ?? "");
    if (said === this.query) return false;
    this.query = said;
    return true;
  }

  /** «Show all»: every ID again, the search emptied; whether the grid changed. */
  reset() {
    const changed = this.filter !== "all" || this.query !== "";
    this.filter = "all";
    this.query = "";
    return changed;
  }

  /** How a page names engine ID `row` (ModelFits.named) by the rows `known` of the registry and the engines' catalog (EngineNote.rows). An engine that
   *  neither names is called as its ID's own name calls it (issue #748): a note written on it is a row of the catalog, and no name (#787). A name that says the
   *  engine and the version is not said a second time beside them: the ID is its number alone. */
  static named(row, known, words, language) {
    const named = ModelFits.named(row, known, words, language), told = EngineIdLabel.engineOf(row);
    const engine = EngineWords.called(EngineNote.rowOf(known, row.engine), language, words) || told;
    return { ...named, engine, label: told === engine ? String(row.number) : named.label };
  }

  /** The label of a card in markup: its number, and the ID's own name after it where it has one of its own («E2 · probe»). Both read left to
   *  right in every language. */
  static labelHtml(card) {
    const own = card.named.label.slice(card.key.length).trim();
    return `<bdi dir="ltr"><b class="eid-number">${escapeHtml(card.key)}</b>${own ? ` <span class="eid-name">${escapeHtml(own)}</span>` : ""}</bdi>`;
  }

  /** A card of each engine ID of `rows` a build can run by (ModelFits.runnable), in the order the model's marks `marks` and machine `host`
   *  put them: its number (`key`), its row, its engine (`runner`), how a page names it (`named`), its mark (`fit`, null for none), whether
   *  its version is on the machine (`onHost`), its version ("" where none resolves) and the words a search finds it by. */
  static cards(rows, { marks = {}, host = "", runners = [], catalog = [], words, language = "en" } = {}) {
    const known = EngineNote.rows(runners, catalog);
    return ModelFits.ordered(ModelFits.runnable(rows), marks, host).map((row) => {
      const named = EngineIdGrid.named(row, known, words, language);
      return { key: row.number, row, runner: row.engine, named, fit: marks?.[row.number] || null, onHost: ModelFits.onHost(row, host),
               version: String(row.resolvedVersion || ""), words: ModelFits.words(row, named) };
    });
  }

  /** The engines of `cards`, each with its IDs together (issue #748), in the order their first IDs stand there, the newest version first in each:
   *  `{ runner, name, mark, cards }`. By the engine's id, never by its name: two engines may be called alike. An ID of an engine nobody knows whose
   *  own name is not the one its tile is called by keeps that name beside its number. */
  static tiles(cards) {
    const engines = new Map();
    for (const card of cards) engines.set(card.runner, [...(engines.get(card.runner) || []), card]);
    return [...engines].map(([runner, own]) => {
      const { engine: name, mark } = own[0].named;
      const labelled = (card) => (card.named.engine === name ? card : { ...card, named: { ...card.named, engine: name, label: `${card.key} · ${card.named.engine}` } });
      return { runner, name, mark, cards: VersionOrder.newestFirst(own.map(labelled)) };
    });
  }

  /** What an ID is called whole: its number, its engine and its version — «E33 · Basalt 0.8.0» —, or that it has none. */
  static said(card, words) {
    return `${card.named.label} · ${card.named.engine} ${card.version || words("engineIdsNoVersion")}`;
  }

  /** How many IDs each filter shows: the pills say it, whatever the search. */
  static counts(cards) {
    return { all: cards.length, fit: cards.filter((card) => card.fit).length, host: cards.filter((card) => card.onHost).length };
  }

  /** Whether `card` stands under `filter`. */
  static under(card, filter) {
    return filter === "fit" ? !!card.fit : filter === "host" ? card.onHost : true;
  }

  /** The IDs the grid draws now: the ones under its filter. */
  shown(cards) {
    return cards.filter((card) => EngineIdGrid.under(card, this.filter));
  }

  /** Whether the search finds `card` (ModelFits.matches, the picker's one rule). */
  found(card) {
    return ModelFits.matches(card.words, this.query);
  }

  /** Whether the version of `card` is known to be missing on the machine named: a version resolves and the machine lacks it. */
  static missing(card, host) {
    return !!host && !!card.version && !card.onHost;
  }

  /** The star of an ID for model `model` (ModelFits.starHtml): an admin's press that sets the mark (empty) or takes it off (lit) — the
   *  same press as the chips' and the picker's (model-fits.js, `data-fit-set`) —; a viewer sees the lit star of a mark and nothing else. A
   *  build of no model has no mark to set. */
  static starHtml(model, card, { editable = false, words }) {
    if (!model) return "";
    const on = !!card.fit;
    if (!editable) return on ? `<span class="fit-card-star is-on" aria-hidden="true">${ModelFits.starHtml(true)}</span>` : "";
    const title = escapeHtml(words(on ? "fitStarOn" : "fitStarOff"));
    return `<button type="button" class="fit-card-star${on ? " is-on" : ""}" data-fit-set="${escapeHtml(card.key)}" data-fit-for="${escapeHtml(model)}"`
      + ` data-fit-to="${on ? "off" : "on"}" aria-pressed="${on}" title="${title}" aria-label="${title}" data-t="model-fit-star"`
      + ` data-t-id="${escapeHtml(`${model}:${card.key}`)}">${ModelFits.starHtml(on)}</button>`;
  }

  /** The attributes of the node an ID stands in: the words the search finds it by, and hidden where the search does not find it. */
  wordsAttr(card) {
    return ` data-fit-words="${escapeHtml(card.words)}"${this.found(card) ? "" : " hidden"}`;
  }

  /** The search, the filters' pills with how many IDs each shows — the machine's only where a machine is named —, and at the end what the signs
   *  on the tiles mean (`legend`: what the page adds to it). A screen reader is told each sign in words, on the ID itself. */
  toolbarHtml(cards, { host = "", words, legend = "" }) {
    const counts = EngineIdGrid.counts(cards);
    const search = escapeHtml(words("fitGridSearch"));
    const pills = EngineIdGrid.FILTERS.filter((filter) => filter !== "host" || host).map((filter) => {
      const on = filter === this.filter;
      return `<button type="button" class="fit-pill${on ? " is-on" : ""}" data-fit-filter="${filter}" aria-pressed="${on}" data-t="fit-grid-filter"`
        + ` data-t-id="${filter}">${escapeHtml(words(EngineIdGrid.PILLS[filter], filter === "host" ? { host: HostWords.nameOf(host) } : {}))} <i>${counts[filter]}</i></button>`;
    }).join("");
    return `<div class="fit-grid-bar"><label class="fit-grid-find">${CaravanIcon.html("search")}<input type="search" class="fit-grid-search" data-fit-grid-search data-t="fit-grid-search"`
      + ` value="${escapeHtml(this.query)}" placeholder="${search}" aria-label="${search}" autocomplete="off"></label><div class="fit-pills">${pills}</div>`
      + `<div class="fit-grid-legend" aria-hidden="true">${legend}<span>${ModelFits.signHtml("auto")} ${escapeHtml(words("fitAuto"))}</span>`
      + `${host ? `<span><i></i> ${escapeHtml(words("engineIdsMissingOn", { machines: HostWords.nameOf(host) }))}</span>` : ""}</div></div>`;
  }

  /** What the grid says when it shows nothing: no engine ID with an engine at all — the Engines page makes them —; none on the machine —
   *  all of them again, or the Engines page, where a version is put on it —; none under the filter or found by the search — all of them
   *  again. Where the filter draws cards the last is drawn hidden, for the search typed in place to show it. */
  emptyHtml(cards, { host = "", words }) {
    const box = (state, body, acts, extra = "") => `<div class="fit-grid-empty" data-t="fit-grid-empty" data-t-state="${state}"${extra}><div>${body}</div>${acts}</div>`;
    const engines = `<a class="ui-btn ui-btn--sm" href="/engines" data-t="fit-grid-engines">${escapeHtml(words("fitOpenEngines"))}</a>`;
    const all = (n = null) => `<button type="button" class="ui-btn ui-btn--sm" data-fit-reset data-t="fit-grid-reset">${escapeHtml(n === null ? words("fitShowAll") : words("fitShowAllN", { n }))}</button>`;
    if (!cards.length) return box("none", `<span>${escapeHtml(words("fitGridNone"))}</span>`, `<div class="fit-grid-empty-acts">${engines}</div>`);
    const shown = this.shown(cards);
    if (!shown.length && this.filter === "host") {
      return box("host", `<span>${escapeHtml(words("fitGridHostNone", { host: HostWords.nameOf(host) }))}</span>`, `<div class="fit-grid-empty-acts">${all(cards.length)}${engines}</div>`);
    }
    const found = shown.some((card) => this.found(card));
    const extra = shown.length ? ` data-fit-none${found ? " hidden" : ""}` : "";
    return box("filter", `<strong>${escapeHtml(words("fitGridNoMatch"))}</strong><span>${escapeHtml(words("fitGridNoMatchHint"))}</span>`, all(), extra);
  }

  /** The grid whole: its box, the toolbar, the tiles that have an ID under its filter — each drawn by the page (`tile`), which is handed the engine's
   *  every ID and the ones shown (`shown`) — and its empty state. A tile's place is its first ID's in the whole list: no filter and no word of the
   *  search moves one. */
  html(cards, { host = "", words, tile, legend = "" }) {
    const id = escapeHtml(this.id);
    const tiles = EngineIdGrid.tiles(cards).map((one) => ({ ...one, shown: this.shown(one.cards) })).filter((one) => one.shown.length);
    return `<div class="fit-grid-box" data-fit-grid="${id}" data-t="fit-grid" data-t-id="${id}">${this.toolbarHtml(cards, { host, words, legend })}`
      + `<div class="fit-grid">${tiles.map(tile).join("")}</div>${this.emptyHtml(cards, { host, words })}</div>`;
  }

  /** The box of this grid that holds `target`, or null for a node outside it — another grid's box, or none. */
  boxOf(target) {
    const box = target?.closest?.("[data-fit-grid]");
    return box?.dataset?.fitGrid === this.id ? box : null;
  }

  /** A press in the grid's box: a filter, or «Show all»; whether the grid changed — the page draws it again. */
  clicked(target) {
    if (!this.boxOf(target)) return false;
    const pill = target.closest("[data-fit-filter]");
    if (pill) return this.choose(pill.dataset.fitFilter);
    return target.closest("[data-fit-reset]") ? this.reset() : false;
  }

  /** A star of the grid pressed: the model's mark for that ID set or taken off at the controller (`reading`: ModelFitsReading.press, an administrator's
   *  word), and the grid drawn again (`draw`) in the order the marks put it now, once the answer or a refusal came — the star only marks, it picks
   *  nothing. It is shut meanwhile, and a shut button lets go of the keyboard: the same star has it back in the new drawing, unless the person has
   *  gone on to something else. A star put out under «Fitting» goes with its ID: the filter that took it away has the keyboard then, not the top of
   *  the page (#772) — a press on it once more changes nothing, where one on the next star would put that out too. Whether a word went. */
  star(node, reading, { editable, draw }) {
    const doc = node.ownerDocument, held = !!doc && doc.activeElement === node, { fitSet } = node.dataset;
    return reading.press(node, { editable, done: () => {
      draw();
      if (!held || doc.activeElement !== doc.body) return;
      const drawn = (what) => [...doc.querySelectorAll(what)].filter((one) => this.boxOf(one)), star = drawn("[data-fit-set]").find((one) => one.dataset.fitSet === fitSet);
      if (star) star.focus({ preventScroll: true });
      else drawn(`[data-fit-filter="${this.filter}"]`)[0]?.focus();
    } });
  }

  /** Words typed into the grid's search: kept, and the IDs drawn filtered in place (FitPicker.filter) — no drawing, so the search keeps
   *  its caret; whether it was this grid's search. */
  typed(target) {
    if (!target?.matches?.("[data-fit-grid-search]")) return false;
    const box = this.boxOf(target);
    if (!box) return false;
    this.query = String(target.value ?? "");
    FitPicker.filter(box, this.query);
    return true;
  }
}
