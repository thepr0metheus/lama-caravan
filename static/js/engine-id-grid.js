// One grid of every engine ID a build can run by (issue #720, the owner's variant Б of 19.12.2026): the build window's first step on a
// machine's page (machine-build.js) and the «Engine ID» field of a saved build's settings (cell-settings.js) draw their choice by it. No
// engine ID with an engine is refused for the model's file: the marks only order the cards — seen working first, said next, the rest
// after them, the ones whose version is on the machine before the others (model-fits.js `ordered`) — and a star on each card sets the mark
// or takes it off where it stands. A search and three filters — all, marked, on this machine — say how many each shows; a filter that shows
// nothing says so and how to get back. What a page refuses on its own (the owner's block of an engine for a model, the machine's trial gate,
// an engine the registry lacks) it hands in as the card's reason; the grid decides nothing of it.
//
// The grid is the box, the toolbar, the empty states and the face of a card; the card itself — the button the page picks by, its hooks,
// its ⋯ — is the page's (`card` of `html`), drawn round `innerHtml` and `starHtml` with `wordsAttr` on its outer node, so the search
// typed into the grid (`typed`) hides the cards it does not find in place, by the rule the drawing hides them by. A machine is handed in by
// its id (`host`), which its versions are found by; the words name it as the board does (HostWords.nameOf, #736).
import { HostWords } from "./host-words.js";
import { FitPicker, ModelFits } from "./model-fits.js";
import { escapeHtml } from "./utils.js";

export class EngineIdGrid {
  /** The filters, in the toolbar's order: every card, the ones the model is marked for, the ones whose version is on the machine. */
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

  /** «Show all»: every card again, the search emptied; whether the grid changed. */
  reset() {
    const changed = this.filter !== "all" || this.query !== "";
    this.filter = "all";
    this.query = "";
    return changed;
  }

  /** A card of each engine ID of `rows` a build can run by (ModelFits.runnable), in the order the model's marks `marks` and machine `host`
   *  put them: its number (`key`), its row, its engine (`runner`), how a page names it (`named`), its mark (`fit`, null for none), whether
   *  its version is on the machine (`onHost`), its version ("" where none resolves) and the words a search finds it by. */
  static cards(rows, { marks = {}, host = "", runners = [], words, language = "en" } = {}) {
    return ModelFits.ordered(ModelFits.runnable(rows), marks, host).map((row) => {
      const named = ModelFits.named(row, runners, words, language);
      return { key: row.number, row, runner: row.engine, named, fit: marks?.[row.number] || null, onHost: ModelFits.onHost(row, host),
               version: String(row.resolvedVersion || ""), words: ModelFits.words(row, named) };
    });
  }

  /** How many cards each filter shows: the pills say it, whatever the search. */
  static counts(cards) {
    return { all: cards.length, fit: cards.filter((card) => card.fit).length, host: cards.filter((card) => card.onHost).length };
  }

  /** Whether `card` stands under `filter`. */
  static under(card, filter) {
    return filter === "fit" ? !!card.fit : filter === "host" ? card.onHost : true;
  }

  /** The cards the grid draws now: the ones under its filter. */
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

  /** The badges under a card's name: its mark — seen working with its day where it has one, said —, that its version is not on the
   *  machine, or that it is not marked. */
  static badges(card, { host = "", words, day = null }) {
    const out = [];
    if (card.fit) out.push(`<span class="fit-badge is-${card.fit.source}">${ModelFits.signHtml(card.fit.source)} ${escapeHtml(ModelFits.sourceWords(card.fit, words, day))}</span>`);
    if (EngineIdGrid.missing(card, host)) out.push(`<span class="fit-badge is-off">${escapeHtml(words("engineIdsMissingOn", { machines: HostWords.nameOf(host) }))}</span>`);
    if (!out.length) out.push(`<span class="fit-badge">${escapeHtml(words("fitNone"))}</span>`);
    return out.join("");
  }

  /** What a card says under its badges: that it may be picked though its version is not on the machine, else why it stands where it
   *  stands — the caravan marked it after a start, a person did, nobody did and it may be tried. */
  static reason(card, { host = "", words }) {
    if (EngineIdGrid.missing(card, host)) return words("fitReasonOff");
    return words(card.fit?.source === "auto" ? "fitReasonAuto" : card.fit ? "fitReasonManual" : "fitReasonNone");
  }

  /** The face of a card: its engine's mark and name, its ID; its version and badges; its reason — or the page's refusal (`why`) in its
   *  place. */
  static innerHtml(card, { host = "", words, day = null, why = "" }) {
    const name = `${card.named.mark ? `${card.named.mark} ` : ""}${escapeHtml(card.named.engine)}`;
    const version = escapeHtml(card.version || words("engineIdsNoVersion"));
    return `<span class="fit-card-top"><span class="fit-card-name">${name}</span><span class="fit-card-eid">${escapeHtml(card.named.label)}</span></span>`
      + `<span class="fit-card-meta"><code>${version}</code>${EngineIdGrid.badges(card, { host, words, day })}</span>`
      + `<span class="fit-card-reason${why ? " is-why" : ""}">${escapeHtml(why || EngineIdGrid.reason(card, { host, words }))}</span>`;
  }

  /** The star of a card for model `model` (ModelFits.starHtml): an admin's press that sets the mark (empty) or takes it off (lit) — the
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

  /** The attributes of a card's outer node: the words the search finds it by, and hidden where the search does not find it. */
  wordsAttr(card) {
    return ` data-fit-words="${escapeHtml(card.words)}"${this.found(card) ? "" : " hidden"}`;
  }

  /** The search and the filters' pills with how many each shows; the machine's filter only where a machine is named. */
  toolbarHtml(cards, { host = "", words }) {
    const counts = EngineIdGrid.counts(cards);
    const search = escapeHtml(words("fitGridSearch"));
    const pills = EngineIdGrid.FILTERS.filter((filter) => filter !== "host" || host).map((filter) => {
      const on = filter === this.filter;
      return `<button type="button" class="fit-pill${on ? " is-on" : ""}" data-fit-filter="${filter}" aria-pressed="${on}" data-t="fit-grid-filter"`
        + ` data-t-id="${filter}">${escapeHtml(words(EngineIdGrid.PILLS[filter], filter === "host" ? { host: HostWords.nameOf(host), n: counts.host } : { n: counts[filter] }))}</button>`;
    }).join("");
    return `<div class="fit-grid-bar"><input type="search" class="fit-grid-search" data-fit-grid-search data-t="fit-grid-search" value="${escapeHtml(this.query)}"`
      + ` placeholder="${search}" aria-label="${search}" autocomplete="off">${pills}</div>`;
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

  /** The grid whole: its box, the toolbar, the cards its filter shows — each drawn by the page (`card`) — and its empty state. */
  html(cards, { host = "", words, card }) {
    const id = escapeHtml(this.id);
    return `<div class="fit-grid-box" data-fit-grid="${id}" data-t="fit-grid" data-t-id="${id}">${this.toolbarHtml(cards, { host, words })}`
      + `<div class="fit-grid">${this.shown(cards).map(card).join("")}</div>${this.emptyHtml(cards, { host, words })}</div>`;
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

  /** Words typed into the grid's search: kept, and the cards drawn filtered in place (FitPicker.filter) — no drawing, so the search keeps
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
