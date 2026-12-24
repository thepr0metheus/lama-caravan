// The engine IDs a model is marked for (issue #720): the owner's word «this model runs on such an engine» and the caravan's own «it got
// ready there», by the model's folder and the engine ID's number, as the controller keeps them (rust/crates/admin/src/models/fits/mod.rs,
// GET/POST /api/model-fits). One set of marks on every page that shows one — /models, /hf, the machine's models list, its build window and
// a saved build's settings (engine-id-grid.js) — in place of the engine marks of #23 by engine name, which no page draws any more: a page
// reads, draws and sets them here, and keeps no rule of its own. A mark is a hint the build window sorts by, never a refusal: every engine
// ID with an engine can be picked. A model with no marks draws none: no mark is no opinion.
//
// The page hands in what it reads: the engine IDs (`rows`, `engineIds` of /api/engine-ids or /api/aliases), the rows the engines' icons, names
// and notes come from (`runners`: the registry's, and the engines' catalogue's of an engine the registry has no row of, EngineNote.rows), its
// words (/hf keeps a dictionary of its own) and how it writes a day.
import { CaravanIcon } from "./caravan-icons.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineMark } from "./engine-mark.js";
import { EngineNote } from "./engine-note.js";
import { EngineWords } from "./engine-words.js";
import { Dating } from "./i18n-data.js";
import { LibraryPath } from "./library-path.js";
import { api, escapeHtml, toast } from "./utils.js";

export class ModelFits {
  /** The sources a read shows: seen working (`auto`), said by a person or an agent (`manual`). A mark taken off never comes to a page. */
  static SOURCES = ["auto", "manual"];

  /** The icons of the star that sets a mark or takes it off (caravan-icons.js): lit, empty. */
  static STAR = { on: "favorite", off: "favorite-add" };

  /** The icon a mark of each source wears (caravan-icons.js): seen working, said — a said mark wears the lit star itself. */
  static SIGNS = { auto: "done", manual: ModelFits.STAR.on };

  /** The icon of a mark of `source`, after its words: a chip's, a card's badge; a picker row's is rowSignHtml. */
  static signHtml(source) {
    return CaravanIcon.html(ModelFits.SIGNS[source]);
  }

  /** The sign after a picker row's engine: how its mark came, where the row's lit star does not say it already. A said mark's sign is that
   *  star, and a row draws one star: the mockup's «E34 · PolyStrata ★» beside «E33 · Basalt ✓ ★» (#720). None of a row not marked. */
  static rowSignHtml(mark) {
    return mark && ModelFits.SIGNS[mark.source] !== ModelFits.STAR.on ? ` ${ModelFits.signHtml(mark.source)}` : "";
  }

  /** The star that sets a mark or takes it off: lit where the model is marked, empty where it is not — the picker's rows and the grid's
   *  cards (engine-id-grid.js) draw this one, as /hf draws its favourites. */
  static starHtml(on) {
    return CaravanIcon.html(on ? ModelFits.STAR.on : ModelFits.STAR.off);
  }

  /** The marks of `model` in `fits` (model → number → {source, at}, the answer's `fits`): number → {source, at}, of the sources a read
   *  shows, `at` a moment in seconds or null — a mark carried over from #23 has none. None of a model not there, of a reading not done, of a
   *  name every object inherits. */
  static of(fits, model) {
    const said = model && fits && typeof fits === "object" && Object.hasOwn(fits, model) ? fits[model] : null;
    if (!said || typeof said !== "object" || Array.isArray(said)) return {};
    const out = {};
    for (const [number, mark] of Object.entries(said)) {
      if (ModelFits.SOURCES.includes(mark?.source)) out[number] = { source: mark.source, at: Number.isFinite(mark.at) ? mark.at : null };
    }
    return out;
  }

  /** The marks of the model a path of the library lies in: its first folder, by the rule the controller keys them by. */
  static ofPath(fits, path) {
    return ModelFits.of(fits, new LibraryPath(path).model());
  }

  /** The engine IDs a build can run by, in the table's order: the rows that name an engine. An ID of no engine starts nothing, so it is
   *  neither offered nor shown with a mark. */
  static runnable(rows) {
    const named = (word) => typeof word === "string" && word !== "";
    return Array.isArray(rows) ? rows.filter((row) => named(row?.number) && named(row?.engine)) : [];
  }

  /** The place a mark gives an engine ID: seen working first, said next, none last. */
  static rank(mark) {
    return mark?.source === "auto" ? 0 : mark?.source === "manual" ? 1 : 2;
  }

  /** Whether engine ID `row` is on machine `host`: a version resolves for it and the machine holds that version — the controller's own
   *  check of what each machine reported (`missingMachines`). An ID of no version is not known to be on any machine. */
  static onHost(row, host) {
    if (!host || !row?.resolvedVersion) return false;
    const missing = Array.isArray(row.missingMachines) ? row.missingMachines : [];
    return !missing.some((one) => String(one?.hostId ?? "") === String(host));
  }

  /** `rows` in the order the marks `marks` put them, a new array: seen working, then said, then the rest — the ones on machine `host`
   *  before the others when a machine is named —, each group in the table's own order. */
  static ordered(rows, marks, host = "") {
    const place = (row) => {
      const rank = ModelFits.rank(marks?.[row.number]);
      return rank * 2 + (rank === 2 && host && !ModelFits.onHost(row, host) ? 1 : 0);
    };
    return rows.map((row, at) => ({ row, at, place: place(row) })).sort((a, b) => a.place - b.place || a.at - b.at).map((one) => one.row);
  }

  /** Engine ID `row` as a page names it: its engine's mark and name by the rows `runners` (EngineNote.rows) — the name the owner gave it before its own words, the
   *  engine's id where no row names it —, its label («E2 · probe», EngineIdLabel) and what is said of the engine, null for nothing (EngineNote). */
  static named(row, runners, words, language) {
    const runner = EngineNote.rowOf(runners, row.engine);
    const mark = EngineMark.from(runner);
    return { mark: mark.known ? mark.html() : "", engine: runner?.name || EngineWords.label(runner, language, words) || String(row.engine),
             label: new EngineIdLabel(row).text, note: EngineNote.of(runner, words, language) };
  }

  /** The words a search finds engine ID `row` by, named `named`: its label, its engine's name and id, its version, in lower case. */
  static words(row, named) {
    return [named.label, named.engine, row.engine, row.resolvedVersion].filter(Boolean).join(" ").toLowerCase();
  }

  /** Whether every word of `query` stands in `words`, in any case; an empty query finds everything. The one rule of the picker's drawing
   *  and of its filter in place (`FitPicker.filter`), and of the build window's search (engine-id-grid.js). */
  static matches(words, query) {
    const hay = String(words || "").toLowerCase();
    return String(query || "").toLowerCase().split(/\s+/).filter(Boolean).every((word) => hay.includes(word));
  }

  /** How a page writes the day a mark says its model was seen working (`day` of the drawings, at → words): in figures, in the page's
   *  language `language` (i18n-data.js) — one way on every page. */
  static day(language) {
    return (at) => Dating.of(language).dayNum(at);
  }

  /** What a mark says in words: seen working, with its day where the page writes days (`day`, at → words) and the mark has a moment; said. */
  static sourceWords(mark, words, day = null) {
    if (mark.source !== "auto") return words("fitManual");
    const on = day && mark.at !== null ? day(mark.at) : "";
    return on ? words("fitAutoOn", { day: on }) : words("fitAuto");
  }

  /** The marked engine IDs of `marks` that `rows` can run by, seen working first, each with its name: what a row of chips draws. */
  static shown(marks, rows, runners, words, language) {
    const runnable = ModelFits.runnable(rows).filter((row) => marks?.[row.number]);
    return ModelFits.ordered(runnable, marks).map((row) => ({ row, mark: marks[row.number], named: ModelFits.named(row, runners, words, language) }));
  }

  /** One chip: its look by the source, its hover the engine, the ID and the mark's words, and the note on the engine under them (#52); `tail` a
   *  button after what it shows. It shows the engine's icon, the ID and the sign of its source — and the engine's name before the ID where it
   *  is `named`. */
  static chipHtml(model, one, words, day, { named = false, tail = "" } = {}) {
    const id = escapeHtml(`${model}:${one.row.number}`);
    const title = escapeHtml(EngineNote.join(`${one.named.engine} · ${one.named.label} — ${ModelFits.sourceWords(one.mark, words, day)}`, one.named.note));
    const said = `${named ? `${one.named.engine} · ` : ""}${one.named.label}`;
    const face = `${one.named.mark ? `${one.named.mark} ` : ""}${escapeHtml(said)} ${ModelFits.signHtml(one.mark.source)}`;
    return `<span class="fit-chip is-${one.mark.source}" data-t="model-fit" data-t-id="${id}" data-t-state="${one.mark.source}" title="${title}">${face}${tail}</span>`;
  }

  /** The marks of `model` as a folded row shows them (`marks`: ModelFits.of): a chip a mark — the engine's icon, the ID, the sign of its
   *  source —, seen working first. Nothing when it has none, and nothing for a mark of an ID the page cannot run by. */
  static chipsHtml(model, marks, rows, runners, words, { language = "en", day = null } = {}) {
    const shown = ModelFits.shown(marks, rows, runners, words, language);
    if (!shown.length) return "";
    const chips = shown.map((one) => ModelFits.chipHtml(model, one, words, day));
    return `<span class="model-fits" data-t="model-fits" data-t-id="${escapeHtml(model)}">${chips.join("")}</span>`;
  }

  /** The marks of `model` with the way to change them, where a model is open (/models' foot, /hf's head) or in the machine's list: each
   *  chip names the engine and has its ×, which takes the mark off; «+ Engine ID ▾» opens the picker (`picker`, a FitPicker) under it.
   *  `compact` is the machine's list (the mockup's #final-machine-models): the chips as a folded row draws them — no engine's name, no × —
   *  and «+» alone beside them, «+ Engine ID» where the row has none; a mark is taken off there in the picker, by its star. A viewer
   *  (`editable` false) sees the chips and nothing to press. `hook` is the box's test hook. Nothing with no table of engine IDs; a viewer's
   *  model with no marks has nothing to show either. */
  static editHtml(model, marks, rows, runners, words, { language = "en", day = null, picker, hook, editable = false, compact = false } = {}) {
    if (!Array.isArray(rows)) return "";
    const shown = ModelFits.shown(marks, rows, runners, words, language);
    if (!editable && !shown.length) return "";
    const name = escapeHtml(model);
    const chips = shown.map((one) => {
      if (compact || !editable) return ModelFits.chipHtml(model, one, words, day, { named: !compact });
      const off = escapeHtml(words("fitOff", { id: one.named.label }));
      const tail = `<button type="button" class="fit-chip-x" data-fit-set="${escapeHtml(one.row.number)}" data-fit-for="${name}" data-fit-to="off"`
        + ` data-t="model-fit-off" data-t-id="${escapeHtml(`${model}:${one.row.number}`)}" title="${off}" aria-label="${off}">${CaravanIcon.html("close")}</button>`;
      return ModelFits.chipHtml(model, one, words, day, { named: true, tail });
    }).join("");
    if (!editable) return `<div class="fit-chips" data-t="${escapeHtml(hook)}" data-t-id="${name}">${chips}</div>`;
    const open = picker?.model === model;
    const add = escapeHtml(words("fitAdd"));
    const face = !compact ? `>${CaravanIcon.html("add")} ${add} ${CaravanIcon.html("down")}</button>`
      : shown.length ? ` title="${add}" aria-label="${add}">${CaravanIcon.html("add")}</button>` : `>${CaravanIcon.html("add")} ${add}</button>`;
    const button = `<button type="button" class="fit-chip is-add" data-fit-add="${name}" data-t="model-fit-add" data-t-id="${name}" aria-expanded="${open}"${face}`;
    return `<div class="fit-chips" data-t="${escapeHtml(hook)}" data-t-id="${name}">${chips}${button}`
      + `${open ? ModelFits.popHtml(model, marks, rows, runners, words, language, picker.query) : ""}</div>`;
  }

  /** The picker under «+ Engine ID»: a search, and a row an engine ID a build can run by — marked first, in the order the marks put them —,
   *  each with its star, lit where the model is marked for it; a press on a row sets the mark or takes it off. The rows the query does not
   *  find are hidden, and «nothing found» shows when it finds none — the same rule as the filter in place of a typed word. */
  static popHtml(model, marks, rows, runners, words, language, query = "") {
    const name = escapeHtml(model);
    const search = escapeHtml(words("fitSearch"));
    let found = 0;
    const list = ModelFits.ordered(ModelFits.runnable(rows), marks).map((row) => {
      const mark = marks?.[row.number] || null;
      const named = ModelFits.named(row, runners, words, language);
      const said = ModelFits.words(row, named);
      const finds = ModelFits.matches(said, query);
      if (finds) found += 1;
      return `<button type="button" class="fit-pop-row${mark ? " is-on" : ""}" data-fit-set="${escapeHtml(row.number)}" data-fit-for="${name}" data-fit-to="${mark ? "off" : "on"}"`
        + ` data-fit-words="${escapeHtml(said)}" data-t="model-fit-pick" data-t-id="${escapeHtml(`${model}:${row.number}`)}" aria-pressed="${!!mark}"`
        + ` title="${escapeHtml(words(mark ? "fitStarOn" : "fitStarOff"))}"${finds ? "" : " hidden"}>`
        + `<span><b>${escapeHtml(named.label)}</b> · ${named.mark ? `${named.mark} ` : ""}${escapeHtml(named.engine)}${ModelFits.rowSignHtml(mark)}</span>`
        + `<span class="fit-star" aria-hidden="true">${ModelFits.starHtml(!!mark)}</span></button>`;
    }).join("");
    return `<div class="fit-pop" data-fit-pop="${name}" data-t="model-fit-pop" data-t-id="${name}">`
      + `<input type="search" class="fit-pop-search" data-fit-search="${name}" value="${escapeHtml(query)}" placeholder="${search}" aria-label="${search}" autocomplete="off">`
      + `<div class="fit-pop-list" role="group" aria-label="${escapeHtml(words("modelEnginesTitle"))}">${list}</div>`
      + `<p class="fit-pop-none" data-fit-none${found ? " hidden" : ""}>${escapeHtml(words("fitNoMatch"))}</p></div>`;
  }
}

/** Which model's picker is open on a page and the words typed into its search: kept by the page's own object, not in the markup, which is
 *  drawn anew after every answer — a picker only the markup held would shut, and lose what was typed, at the next drawing. One picker open
 *  at a time. */
export class FitPicker {
  constructor() {
    this.model = "";
    this.query = "";
  }

  /** The picker of `model` opened, or shut when it was the one open; whether one is open now. Another model's starts with no words. */
  toggle(model) {
    const name = String(model ?? "");
    this.model = this.model === name ? "" : name;
    this.query = "";
    return this.model !== "";
  }

  close() {
    this.model = "";
    this.query = "";
  }

  /** The search of a picker or of an engine IDs' grid (engine-id-grid.js) that has the keyboard in `doc`, with its caret: `{ kind, id,
   *  start, end }` — the picker's model or the grid's name —, null for none. A page drawn again while it is typed in gives it back
   *  (`resume`), or typing is one click a letter. */
  static typedIn(doc) {
    const box = doc?.activeElement;
    if (!box?.matches?.("[data-fit-search], [data-fit-grid-search]")) return null;
    const grid = box.matches("[data-fit-grid-search]");
    const id = grid ? box.closest?.("[data-fit-grid]")?.dataset?.fitGrid : box.dataset?.fitSearch;
    return { kind: grid ? "grid" : "pop", id: String(id ?? ""), start: box.selectionStart, end: box.selectionEnd };
  }

  /** The search `typed` names (`typedIn`) given the keyboard back in `root`, drawn again, with its caret where it was. */
  static resume(root, typed) {
    if (!typed) return;
    const boxes = [...(root?.querySelectorAll?.(typed.kind === "grid" ? "[data-fit-grid-search]" : "[data-fit-search]") || [])];
    const box = boxes.find((one) => String((typed.kind === "grid" ? one.closest?.("[data-fit-grid]")?.dataset?.fitGrid : one.dataset?.fitSearch) ?? "") === typed.id);
    box?.focus?.({ preventScroll: true });
    box?.setSelectionRange?.(typed.start, typed.end);
  }

  /** The rows of a drawn picker or grid (`box`) the words `query` do not find hidden, in place, as the drawing hides them (ModelFits.matches
   *  over each row's `data-fit-words`); «nothing found» shown when none is left. How many rows are found. A typed word filters without a
   *  drawing: the search keeps its cursor. */
  static filter(box, query) {
    if (!box?.querySelectorAll) return 0;
    let found = 0;
    for (const row of box.querySelectorAll("[data-fit-words]")) {
      const finds = ModelFits.matches(row.dataset?.fitWords, query);
      row.hidden = !finds;
      if (finds) found += 1;
    }
    const none = box.querySelector?.("[data-fit-none]");
    if (none) none.hidden = found > 0;
    return found;
  }
}

/** A page's hands on the marks `editHtml` draws (/models' foot, /hf's head, the machine's list of models): «+ Engine ID» opens or shuts the
 *  picker of its model, a chip's × or a row of the picker sends its word (ModelFitsReading.press), a word typed into the picker's search is
 *  kept and filters its rows in place, and Escape shuts the picker. The stars of an engine IDs' grid are the hands of the grid's page
 *  (machine-build.js, cell-settings.js), never these. `reading` is the page's ModelFitsReading, `editable()` whether its person may change
 *  marks, `redraw()` draws the page again, `refused(words)` says a refusal: the shared toast of utils.js, which /hf has not — it says
 *  them in a toast of its own. */
export class FitHands {
  constructor({ reading, editable = () => false, redraw = () => {}, refused = (words) => toast(words) } = {}) {
    this.reading = reading;
    this.editable = editable;
    this.redraw = redraw;
    this.refused = refused;
    this.picker = new FitPicker();
    // The engines' catalogue as this page read it last, null for none, and the reading of it on its way.
    this.catalog = null;
    this.naming = null;
  }

  /** The marks read anew, and beside them the engines' catalogue, which names the engines the registry has no row of (`rows`). The marks are what the page waits
   *  for: it is drawn again when the catalogue says something new. One that does not come leaves what was read before, and nothing is said of it: such an engine
   *  stands by its id, with no note. */
  read() {
    this.naming ||= Promise.resolve().then(() => this.reading.get("/api/engine-catalog")).then((answer) => {
      if (!Array.isArray(answer?.engines) || JSON.stringify(answer.engines) === JSON.stringify(this.catalog)) return;
      this.catalog = answer.engines;
      this.redraw();
    }, () => {}).finally(() => { this.naming = null; });
    return this.reading.read(true);
  }

  /** The rows the marks' engines are named by, of the registry's `runners` the page read: with the catalogue's (EngineNote.rows). */
  rows(runners) {
    return EngineNote.rows(runners, this.catalog);
  }

  /** A click on the page: whether it was the marks' — the page does nothing else with it then. */
  clicked(target) {
    const set = target?.closest?.("[data-fit-set]");
    if (set && !set.closest?.("[data-fit-grid]")) {
      this.reading.press(set, { editable: this.editable(), done: () => this.redraw(), refused: this.refused });
      return true;
    }
    const add = target?.closest?.("[data-fit-add]");
    if (!add) return false;
    this.picker.toggle(add.dataset?.fitAdd);
    this.redraw();
    return true;
  }

  /** Words typed: whether they were the open picker's search — kept, and its rows filtered in place, with no drawing, so the search keeps its
   *  caret. */
  typed(target) {
    const box = target?.closest?.("[data-fit-search]");
    if (!box || !this.picker.model || String(box.dataset?.fitSearch ?? "") !== this.picker.model) return false;
    this.picker.query = String(box.value ?? "");
    FitPicker.filter(box.closest?.("[data-fit-pop]"), this.picker.query);
    return true;
  }

  /** Escape while a picker is open shuts it; whether it did. */
  escaped(event) {
    if (event?.key !== "Escape" || !this.picker.model) return false;
    this.picker.close();
    this.redraw();
    return true;
  }
}

/** A page's reading of the marks (GET /api/model-fits) and its words on them (POST): what the page holds, by model (`fits`, null until a
 *  reading came — not known is not «no marks»), and the answer of each word written into it, so the page needs no second trip. A page that
 *  asks through ways of its own (/hf) hands them in. */
export class ModelFitsReading {
  static #page = null;

  /** The reading of the page: the machine's models list, its build window and a saved build's settings read one, so a star pressed in one
   *  is the mark the others draw. Made at its first use, never while the modules evaluate. */
  static get PAGE() {
    ModelFitsReading.#page ??= new ModelFitsReading();
    return ModelFitsReading.#page;
  }

  constructor({ get = (path) => api(path), post = (path, body) => api(path, { method: "POST", body }) } = {}) {
    this.get = get;
    this.post = post;
    this.fits = null;
    this.state = "";
    this.asking = null;
  }

  /** The marks, asked once — again when `fresh` — while no answer is on its way: `state` "asking", then "read", or "failed" (the marks
   *  the page held stay; none before stays none). */
  read(fresh = false) {
    if (this.fits && !fresh) return Promise.resolve(this.fits);
    if (!this.asking) {
      this.state = "asking";
      this.asking = Promise.resolve().then(() => this.get("/api/model-fits")).then((answer) => {
        if (!answer?.ok || !answer.fits || typeof answer.fits !== "object") throw new Error("the marks of the models are unreadable");
        this.fits = answer.fits;
        this.state = "read";
        return this.fits;
      }).catch((error) => {
        this.state = "failed";
        throw error;
      }).finally(() => { this.asking = null; });
    }
    return this.asking;
  }

  /** A word on one mark: `fit` true sets the mark of `model` for engine ID `number`, false takes it off. The controller's answer — the
   *  model's marks as a read shows them now — replaces the model's in what the page holds, none taking the model out. A refusal throws
   *  with the controller's words and changes nothing. */
  async say(model, number, fit) {
    const answer = await this.post("/api/model-fits", { model, engineId: number, fit });
    if (!answer?.ok) throw new Error(String(answer?.error || "the mark was not kept"));
    const kept = { ...(this.fits || {}) };
    if (answer.fits && typeof answer.fits === "object" && Object.keys(answer.fits).length) kept[answer.model] = answer.fits;
    else delete kept[answer.model];
    this.fits = kept;
    return answer;
  }

  /** A press on a mark's button — a grid's star, a chip's ×, a row of the picker (`data-fit-set`, `data-fit-for`, `data-fit-to`) —: its word
   *  written (`say`) and the button disabled meanwhile, so a second press sends no second word. `done` is heard after the answer and after
   *  a refusal, whose words `refused` hears. Whether a word went: none by a viewer (`editable` false), none by a button held, or naming no
   *  model or no ID. The one reading of the press for every page that draws one. */
  press(node, { editable = false, done = () => {}, refused = (words) => toast(words) } = {}) {
    const model = String(node?.dataset?.fitFor || ""), number = String(node?.dataset?.fitSet || "");
    if (!editable || !model || !number || node.disabled) return false;
    node.disabled = true;
    this.say(model, number, node.dataset.fitTo === "on").then(() => done(), (error) => { refused(error.message); done(); });
    return true;
  }
}
