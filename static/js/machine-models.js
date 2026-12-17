import { MachineSize } from "./machine-size.js";
import { MachineDrawer } from "./machine-drawer.js";
import { CaravanIcon } from "./caravan-icons.js";
// The model list in the drawer (#92). MACHINE_MODELS keeps the sort, filters and pick across redraws.
// The rack and builder share one pick (#152). Inspecting a cell selects its model, selecting a model
// leaves the inspected cell and pressing the selected row clears the pick (#151).
// MachineMap also imports this module. Ask it for the cell at drawing time, never at module load.
import { MachineMap } from "./machine-head.js";
import { MACHINE_BUILD, MachineBuild } from "./machine-build.js";
import { MachineDrag } from "./machine-plan.js";
import { lang, t } from "./i18n.js";
import { AssemblyParts } from "./assembly-parts.js";
import { LibraryLack } from "./library-lack.js";
import { ModelCacheLine } from "./model-cache.js";
import { LibraryPath } from "./library-path.js";
import { ModelCode } from "./model-code.js";
import { ModelCopy } from "./model-copy.js";
import { ModelFacts } from "./model-facts.js";
import { LAUNCH_SAFETY_MOTION } from "./launch-safety.js";
import { JOBS, JOB_LABELS, JOB_ICONS, JOB_MARKS, cellRunnerId } from "./model-jobs.js";
import { ModelRating } from "./model-rating.js";
import { ModelSources } from "./model-sources.js";
import { ModelEngines } from "./model-engines.js";
import { LaunchWorkspace } from "./launch-workspace.js";
import { EngineNote } from "./engine-note.js";
import { Button, Pill, Strip } from "./ui-parts.js";
import { state } from "./state.js";
import { escapeHtml, formatCtxTokens } from "./utils.js";
/**
 * The order of the list (issue #92, the owner's variant В: a table with a head over each column, sorted by a column). `by` names a column of
 * COLUMNS, or is "" — the usual order: by the model's name, every model alike (issue #121, the owner: «Всех в одну сортировку по умолчанию, по
 * имени модели»; until then the models with an assembly here stood first, and only then came the name). A head pressed sorts by its column
 * the way that column is read first (`up`: names from A, works in the vocabulary's order, the engines in the registry's, the smallest size;
 * the longest context and the liked first the other way); the same head again turns the order round, and a third press gives the usual order
 * back. Names are compared one way wherever they are (`byName`): in the usual order, in the name's column and between the ties of any other.
 *
 * A row that does not say what its column holds — a context nobody stated, a size nobody measured or no file of it here, no work said, no
 * engine marked, a file with no folder to keep a mark by — sorts after every row that says it, whichever way the column is turned: an
 * absence is neither the least nor the most of anything (patterns, «absence drawn as normality»). A model with no mark is no opinion, and
 * stands between the liked and the disliked.
 *
 * Sorted by its rating or its engines, a row moves when its mark changes — at the next drawing of the page, never under the press itself.
 */
export class MachineModelsSort {
  /** Each sortable column: the way it is read first, and what a row says there — null when it says nothing. Keys of one column are of one
   *  kind: a word, a number, or a list of numbers read in order. */
  static COLUMNS = {
    name: { up: true, key: (line) => String(line.name) },
    job: { up: true, key: (line) => (line.shownJobs?.length ? line.shownJobs.map((job) => JOBS.indexOf(job)) : null) },
    engines: { up: true, key: (line, { engines, engineRows }) => {
      if (!line.rated) return null;
      const rows = ModelEngines.rows(engineRows);
      const kept = ModelEngines.of(engines, line.name, rows).map((id) => rows.findIndex((row) => row.id === id)).sort((a, b) => a - b);
      return kept.length ? kept : null;
    } },
    context: { up: false, key: (line) => (line.window?.hi > 0 ? line.window.hi : null) },
    size: { up: true, key: (line) => {
      const known = (line.sizes || []).filter((gb) => Number(gb) > 0).map(Number);
      return known.length ? Math.min(...known) : null;
    } },
    rating: { up: false, key: (line) => (line.rated ? ModelRating.number(line.mark) : null) },
  };
  /** How two names compare (issue #121): by their letters whatever their case — "loose.gguf" stands between "Gone-GGUF" and "Zeta-GGUF",
   *  not after every capital — and by one collation on every page, so the list reads in one order in all six languages. */
  static NAMES = new Intl.Collator("en", { sensitivity: "base" });

  constructor() {
    this.by = "";
    this.down = false;
  }

  /** Two names in the list's order of names. Two that differ by their case alone still stand one way, so an order never rests on the
   *  order the rows came in. */
  static byName(a, b) {
    const [x, y] = [String(a), String(b)];
    return MachineModelsSort.NAMES.compare(x, y) || (x < y ? -1 : x > y ? 1 : 0);
  }

  /** Two keys of one column, in its own way. */
  static compare(a, b) {
    if (Array.isArray(a)) {
      for (let i = 0; i < Math.min(a.length, b.length); i += 1) if (a[i] !== b[i]) return a[i] - b[i];
      return a.length - b.length;
    }
    return typeof a === "string" ? MachineModelsSort.byName(a, b) : a - b;
  }

  /** A head pressed: its column the first way, the same again turned round, a third time the usual order. A head that names no column of
   *  COLUMNS sorts nothing. Says whether the order changed. */
  press(column) {
    const id = String(column ?? "");
    if (!Object.prototype.hasOwnProperty.call(MachineModelsSort.COLUMNS, id)) return false;
    if (this.by !== id) [this.by, this.down] = [id, false];
    else if (!this.down) this.down = true;
    else [this.by, this.down] = ["", false];
    return true;
  }

  /** Whether the column sorted by runs from the least to the most now: what its head's arrow says. */
  ascending() {
    const column = MachineModelsSort.COLUMNS[this.by];
    return !!column && column.up !== this.down;
  }

  /** The rows in the order chosen: by the column sorted by, its ties by name; in the usual order by name alone. Whatever order `lines` came in,
   *  they leave in this one. `ctx` is what a key reads besides the row: the engine marks and the registry rows they are drawn with. */
  order(lines, ctx = {}) {
    const column = MachineModelsSort.COLUMNS[this.by];
    const turn = this.ascending() ? 1 : -1;
    const byColumn = (a, b) => (!column ? 0
      : Number(a.key === null) - Number(b.key === null) || (a.key === null ? 0 : turn * MachineModelsSort.compare(a.key, b.key)));
    return lines.map((line) => ({ line, key: column ? column.key(line, ctx) : null }))
      .sort((a, b) => byColumn(a, b) || MachineModelsSort.byName(a.line.name, b.line.name))
      .map(({ line }) => line);
  }
}

/**
 * What the owner chose on the models, and the texts on them. `only` is a filter of FILTERS' ("" is all of them), `query` the words
 * typed, `job` the work it is narrowed to, `picked` the model the builder and the list beside the rack are drawn for ("" is nothing picked,
 * which the builder says in words), `sort` the order of the list (issue #92).
 * Recommendation texts and descriptions each have an explicit unread state. Neither absence is drawn as known empty text.
 */
export class MachineModelsChoice {
  /** The filters besides "all": what a row must be to stay. */
  static FILTERS = {
    cells: (line) => line.cells > 0,
    like: (line) => ModelRating.number(line.mark) > 0,
  };

  /** What a press inside a row acts with on its own (issue #92): a click there is that control's, and never picks the row's model. The
   *  rest of the row — its work, its context, its size — is a press that picks, as the whole row was before it had columns. */
  static ROW_CONTROLS = "button, a, input, select, textarea, label, .machine-model-engines, .machine-model-rate";

  /** Which map of this choice keeps each model text (LaunchWorkspace.FIELDS `id` → the map's own name here): one place the three are joined,
   *  so the box that opens and the answer that is kept read the same map (issue #276: all three texts are written here). */
  static TEXT_MAP = { note: "descriptions", params: "texts", comment: "comments" };

  constructor() {
    this.only = "";
    this.query = "";
    this.job = "";
    this.sort = new MachineModelsSort();
    // The model picked. One field, because one model is shown: what a row of the list is pressed for is this, and what an assembly shown picks
    // (issue #152). An empty string is not a model with no name: it names that nothing is picked.
    this.picked = "";
    // The pick whose row was last brought into the list's sight (`mounted`): another pick is brought there once, the same one never again.
    this.revealed = "";
    this.texts = null;
    this.descriptions = null;
    this.descriptionUnread = false;
    // The owner's own comment on each model (the third text, issue #12), read beside the note and the parameters.
    this.comments = null;
    // How long each text may be, as the controller said it (/api/model-notes `limits`): null is a reading that did not say, and a box of that
    // page puts no limit on its field.
    this.limits = null;
    // The text being written on this page: which model's, which of the three, what is typed, and whether a save of it is on its way. One box
    // at a time, as on /models (its `noteEdit`); its words wait for the operator where they were typed until a save or Escape lets them go.
    this.editing = null;
    // The engines each model is marked for (issue #23), and the registry rows the marks are drawn with, read with the texts from
    // /api/model-notes. Null is a reading not made yet; {} and [] are readings that found nothing — the two are not the same.
    this.engines = null;
    this.engineRows = null;
    this.unread = false;
    this.reading = null;
    this.bound = false;
    this.read = async () => null;
    this.redraw = () => {};
    this.leave = () => {};
  }

  /** Whether what does `jobs` stays while the list is narrowed to `job`. */
  static does(jobs, job) {
    return !job || jobs.includes(job);
  }

  /** The one rule of whether a row stays: `line` says its name, its repositories, its cells, its mark and its work; `job` is the work shown
   *  (jobOn). The picked row stays whatever the list is narrowed to: it is the row the builder and the list beside the rack are drawn for, and
   *  filtering it away would leave them drawn for a model the list does not show. */
  keeps(line, job) {
    return this.picked === line.name || this.matches(line, job);
  }

  /** A pinned selection can stay visible even when it is not a search result (#152). */
  found(lines, job) {
    return t("machineModelsFound", { shown: lines.filter((line) => this.matches(line, job)).length, total: lines.length });
  }

  matches(line, job) {
    const words = this.query.trim().toLowerCase();
    const filter = MachineModelsChoice.FILTERS[this.only];
    return (!filter || filter(line)) && MachineModelsChoice.does(line.shownJobs, job)
      && (!words || MachineModelsChoice.searched(line).includes(words));
  }

  /** What the words typed are looked for (issue #243, the owner, 2026-11-22: «хочу чтобы искалось именно по нижней строке. А не по имени
   *  модели. ведь в нижней строке и так уже будет имя»): the small print under the name — every repository the model's files answer by, whole,
   *  as the row's hover says them — and the name. The name stays in what is looked for: where the files come from several authors the small
   *  print says `2 sources: unsloth, Qwen`, authors without the model's name, and to look only there would lose a row the list found before.
   *  A model whose folder names no repository has no small print at all; its name is what the words are looked for in, so such a row is not lost
   *  either — which is what the issue asks for out loud. */
  static searched(line) {
    return [line.name, ...(line.sources || [])].join(" ").toLowerCase();
  }

  /** The model a click picks: the choose button's, or the row's when the click fell on a part of the row that is no control of its own
   *  (ROW_CONTROLS). Null when the click was not a press on a row at all — then it is not this list's to answer. */
  static pressed(target) {
    const choose = target?.closest?.("[data-machine-model-choose]");
    if (choose) return String(choose.dataset.machineModelChoose ?? "");
    const row = target?.closest?.("[data-machine-model]");
    if (!row || target.closest(MachineModelsChoice.ROW_CONTROLS)) return null;
    return String(row.dataset.machineModel ?? "");
  }

  /** The model `name` picked: a row of the list pressed, or an assembly of it shown (MachineBuild.inspect, issue #152). The same again changes
   *  nothing, and an empty name picks nothing — nothing picked is `drop`'s, said in words by the builder, never drawn as an empty one. Says
   *  whether it changed. */
  pick(name) {
    const n = String(name || "");
    if (!n || n === this.picked) return false;
    this.picked = n;
    return true;
  }

  /** Nothing picked: the row picked pressed again (`press`, issue #151), or an assembly shown whose model has no row here — a cell outside the
   *  library is no model of the list, and while it is shown no row stands framed for another one (issue #152). Says whether it changed. */
  drop() {
    if (!this.picked) return false;
    this.picked = "";
    return true;
  }

  /** A row of the list pressed, as a switch (issue #151, the owner: «повторный клик на эту модель должен снять выделение»): its model picked,
   *  or — the row picked pressed again — the pick let go, and nothing is picked, which the builder says in words. An empty name is no row and
   *  changes nothing. Says whether the pick changed. */
  press(name) {
    const n = String(name || "");
    if (!n) return false;
    return n === this.picked ? this.drop() : this.pick(n);
  }

  /** A filter pressed; the chosen one again lets it go. */
  narrow(only) {
    this.only = this.only === only ? "" : String(only || "");
  }

  /** The list narrowed to one work, or widened again: the chosen work again lets it go. */
  narrowJob(job) {
    const j = String(job ?? "");
    this.job = j === this.job ? "" : j;
    return this.job;
  }

  /** The words an attribute of a row says of itself: joined by a space, read back without a parser (issue #243). Two things use it — a row's works
   *  (`shownJobs`) and the repositories it answers by (`sources`) — because a repository id is no place for a space and a work's name never has
   *  one either. For the repositories it is the whole ids, never the one word the row shows the eye of several authors: that word says
   *  «2 sources» in the page's language and is for the eye, not for the rule. */
  static wordsSaid(said) {
    return String(said || "").split(" ").filter(Boolean);
  }

  /** What the rows of `root` say of themselves: enough to decide whether a row stays, and nothing more. Which row is picked is not something a row
   *  says of itself — it is the choice, and it has one place (`picked`). */
  static lineOf(row) {
    return { name: row.dataset.machineModel, cells: Number(row.dataset.machineModelCells) || 0, mark: ModelRating.number(Number(row.dataset.machineModelMark)),
             shownJobs: MachineModelsChoice.wordsSaid(row.dataset.machineModelJobs),
             sources: MachineModelsChoice.wordsSaid(row.dataset.machineModelSources) };
  }

  /** The work the list is narrowed to: the chosen one, while a pill says it. One chosen on another machine, or whose last model left, narrows
   *  nothing: no pill would be there to let it go. MachineModels.workShown says the same at a drawing. */
  jobOn(root) {
    return [...(root?.querySelectorAll?.("[data-machine-job]") || [])].some((pill) => pill.dataset.machineJob === this.job) ? this.job : "";
  }

  /** The choice shown without a drawing of the board: the rows that stay, the row picked, the filters pressed and how many each one holds. A
   *  filter, a work or the words typed never move the pick, so nothing here needs a drawing. */
  show(root) {
    const rows = [...(root?.querySelectorAll?.("[data-machine-model]") || [])];
    const job = this.jobOn(root);
    let shown = 0;
    for (const row of rows) {
      const line = MachineModelsChoice.lineOf(row);
      const keep = this.keeps(line, job);
      row.hidden = !keep;
      if (keep) shown += 1;
      const button = row.querySelector?.("[data-machine-model-choose]");
      button?.setAttribute?.("aria-pressed", String(this.picked === line.name));
    }
    for (const pill of root?.querySelectorAll?.("[data-machine-job]") || []) pill.setAttribute?.("aria-pressed", String(pill.dataset.machineJob === job));
    const lines = rows.map(MachineModelsChoice.lineOf);
    const result = root?.querySelector?.("[data-model-count]");
    if (result) result.textContent = this.found(lines, job);
    for (const pill of root?.querySelectorAll?.("[data-machine-models-only]") || []) {
      const only = pill.dataset.machineModelsOnly;
      pill.setAttribute?.("aria-pressed", String(only === this.only));
      const filter = MachineModelsChoice.FILTERS[only];
      const count = pill.querySelector?.(".ui-count");
      if (count) count.textContent = String(filter ? lines.filter(filter).length : lines.length);
    }
    const none = root?.querySelector?.("[data-machine-models-none]");
    if (none) none.hidden = shown > 0 || !rows.length;
  }

  /** A mark pressed on a model (issue #180): its rows say how deep the mark is at once, and the filter that counts the liked rows follows. */
  marked(root, model, presses) {
    for (const row of root?.querySelectorAll?.("[data-machine-model]") || []) {
      if (row.dataset.machineModel === model) row.dataset.machineModelMark = String(ModelRating.number(presses));
    }
    this.show(root);
  }

  /** An engine mark pressed on a model (issue #23): the map the list draws from follows at once, so the next drawing keeps what the press
   *  left; the buttons themselves are written in place by the pick that heard the press. An empty set takes the marks away. */
  engined(model, engines) {
    const kept = (this.engines ||= {});
    if (Array.isArray(engines) && engines.length) kept[model] = engines;
    else delete kept[model];
  }

  // ── a text of the model written here (issue #186) ─────────────────────────

  /** The press of a model text this page writes (issue #186 asked for the comment, issue #276 for all three: «Все три текста пишутся здесь,
   *  тем же полем, которое Comment уже открывает»): its ＋ or ✎ opens the box with the words the controller keeps, Save sends what was typed,
   *  Cancel puts back what is kept. `write(model, field, text)` is the page's one request, `notify(words)` its one word of what came of it.
   *  True when the box moved and the page is to be drawn again. */
  textPressed(el, { write = async () => null, notify = () => {} } = {}) {
    const model = String(el?.dataset?.modelTextFor || "");
    const field = String(el?.dataset?.modelTextField || "");
    if (!model || !field) return false;
    const which = String(el?.dataset?.modelText || "");
    if (which === "edit") return this.openText(model, field);
    if (which === "cancel") return this.closeText();
    // Save is not drawn by the press: its answer comes later, and the box is drawn once before the words go (a save on its way) and once when
    // the answer lands. False is that press having drawn itself, not the press being nobody's.
    if (which === "save") { this.saveText(model, field, { write, notify }); return false; }
    return false;
  }

  /** The box of `model`'s `field` opened with the words kept there. What is typed waits for a Save or a Cancel, and the box is drawn only for
   *  the model it was opened for, so words never stand in another model's row and coming back to this one finds them again.
   *
   *  All three texts are written here (issue #276; issue #186 asked for the comment alone): `TEXT_MAP` names the map each is kept in, and a
   *  field the table does not name has no map and no box of it is ever drawn. */
  openText(model, field) {
    if (this.editing?.model === model && this.editing?.field === field) return false;
    // The engine's note (issue #279) lives once, on its registry row (`engineRows`), not in a model-text map: the box opens over the owner's
    // note as kept there, never over the engine's own default description (which is not the owner's to edit until he writes his).
    if (field === "engineNote") {
      this.editing = { model, field, draft: EngineNote.noteOf(this.engineRows, model) ?? "", saving: false };
      return true;
    }
    const map = MachineModelsChoice.TEXT_MAP[field];
    if (!map) return false;
    this.editing = { model, field, draft: String(this[map]?.[model] ?? ""), saving: false };
    return true;
  }

  /** The box let go with nothing sent: what was typed goes, what the controller keeps stays. True when there was a box to let go. */
  closeText() {
    if (!this.editing) return false;
    this.editing = null;
    return true;
  }

  /** What is typed in a box, kept as it is typed, with no drawing: every drawing writes the box's words out of here, so a beat of the board
   *  that draws the stage again under the operator's hands loses nothing. */
  typedText(el) {
    const model = String(el?.dataset?.modelTextFor || "");
    const field = String(el?.dataset?.modelTextField || "");
    if (!this.editing || this.editing.model !== model || this.editing.field !== field) return;
    this.editing.draft = String(el?.value ?? "");
  }

  /** The Escape pressed in a box: its words are let go, as the Cancel button does, and the row says again what it said before. True when the
   *  key was this box's — the machine page's own Escape (machine-head.js `MachineHead.escaped`) already steps back from a box, so the two never
   *  answer one key. */
  escapeText(e) {
    if (e?.key !== "Escape" || !e.target?.matches?.("[data-model-text-input]")) return false;
    return this.closeText();
  }

  /** The box's words sent: what the controller answers is what the page keeps, so the row is drawn from the answer and not from what was
   *  typed — the controller trims, and a text of its own words would show a text the controller does not hold. Empty takes the text away, as it
   *  does on /models, and the empty place is its words again, never a field. A save on its way is its own state; a refusal says why in a word
   *  and leaves the box with its words, so nothing is ever shown as kept that was not. The answer is written even if the box was let go while
   *  these words were on their way: the controller has them either way, and the next drawing must not un-know them. */
  async saveText(model, field, { write = async () => null, notify = () => {} } = {}) {
    if (!this.editing || this.editing.saving || this.editing.model !== model || this.editing.field !== field) return false;
    const mine = this.editing;
    const text = mine.draft;
    mine.saving = true;
    this.redraw();
    let answer = null;
    try {
      answer = await write(model, field, text);
    } catch (err) {
      answer = { error: String(err?.message || err || "") };
    }
    const kept = answer?.ok && typeof answer.note === "string" ? answer.note : null;
    if (kept !== null) {
      // The engine's note (issue #279) is kept in the catalog, joined onto the registry rows the page reads: a save reads them again from the
      // controller, so the row is drawn from what is kept, never from a second local copy. A model's text is kept in its own map.
      if (field === "engineNote") await this.readTexts();
      else {
        const maps = (this[MachineModelsChoice.TEXT_MAP[field]] ||= {});
        if (kept) maps[model] = kept;
        else delete maps[model];
      }
    }
    if (this.editing === mine) {
      // The box that sent these words is still the open one: kept, it has nothing left to say; refused, it waits with its words.
      if (kept === null) mine.saving = false;
      else this.editing = null;
    }
    this.redraw();
    notify(kept === null ? String(answer?.error || "") : t(kept ? "mdlNoteSaved" : "mdlNoteGone"));
    return true;
  }

  /** The texts on the models read, once the page shows them and again when the row that is picked is drawn: they are written here too
   *  (issue #276), and a reading that lands while a box is open must not un-know what the operator typed. An answer that
   *  says nothing new draws nothing. A failure keeps what was read; with nothing read, it is said where the text would stand. */
  async readTexts() {
    this.reading ||= Promise.resolve().then(() => this.read()).finally(() => { this.reading = null; });
    let answer = null;
    try {
      answer = await this.reading;
    } catch {
      answer = null;
    }
    const params = answer?.params && typeof answer.params === "object" ? answer.params : null;
    const descriptions = answer?.notes && typeof answer.notes === "object" ? answer.notes : null;
    const comments = answer?.comments && typeof answer.comments === "object" ? answer.comments : null;
    const limits = answer?.limits && typeof answer.limits === "object" ? answer.limits : null;
    const descriptionUnread = !descriptions && !this.descriptions;
    const engines = answer?.engines && typeof answer.engines === "object" ? answer.engines : null;
    const engineRows = Array.isArray(answer?.runners) ? answer.runners : null;
    const unread = !params && !this.texts;
    const same = (params ? JSON.stringify(params) === JSON.stringify(this.texts) : unread === this.unread)
      && (descriptions ? JSON.stringify(descriptions) === JSON.stringify(this.descriptions) : descriptionUnread === this.descriptionUnread)
      && JSON.stringify(comments || this.comments) === JSON.stringify(this.comments)
      && JSON.stringify(limits || this.limits) === JSON.stringify(this.limits)
      && JSON.stringify(engines || this.engines) === JSON.stringify(this.engines)
      && JSON.stringify(engineRows || this.engineRows) === JSON.stringify(this.engineRows);
    if (same) return false;
    this.texts = params;
    if (descriptions) this.descriptions = descriptions;
    if (comments) this.comments = comments;
    if (limits) this.limits = limits;
    if (engines) this.engines = engines;
    if (engineRows) this.engineRows = engineRows;
    this.descriptionUnread = descriptionUnread;
    this.unread = unread;
    this.redraw();
    return true;
  }

  /** The first reading of the texts, when a machine's page is drawn. */
  readOnce() {
    if (this.texts || this.unread || this.reading) return null;
    return this.readTexts();
  }

  /** The row picked brought into the list's sight once a pick, after the drawing that drew it (issue #152): a pick made off the list — an
   *  assembly pressed on the rack, a link to one — names a row the list may hold far under its edge. A row in sight stays where it is, so a row
   *  pressed in the list never jumps, and the same pick drawn again moves nothing: the operator's own scroll stays. A row not drawn, or hidden,
   *  brings nothing, and is brought once it shows; with nothing picked there is nothing to bring. Called after every drawing of a machine's
   *  page (topology-render.js). True when the list scrolled. */
  mounted(root) {
    if (this.revealed === this.picked) return false;
    if (!this.picked) {
      this.revealed = "";
      return false;
    }
    const row = [...(root?.querySelectorAll?.("[data-machine-model]") || [])].find((one) => one.dataset?.machineModel === this.picked);
    if (!row || row.hidden) return false;
    this.revealed = this.picked;
    return MachineModelsChoice.bring(row);
  }

  /** `row` in sight in the pane the list scrolls in (MachineDrag.PANE) — the pane alone, never the page (issue #13's rule: the rack the press
   *  was made on stays where it is). Where the list's head stands over its rows (a window too low for the rack, machine.css
   *  `.machine-models-top`), a row under it is out of sight too. Where to scroll is the path's own rule of a room (MachineBuild.sight): one rule
   *  of bringing into sight on the page. True when the pane scrolled. */
  static bring(row) {
    const pane = row?.closest?.(MachineDrag.PANE);
    const frame = pane?.getBoundingClientRect?.();
    const box = row?.getBoundingClientRect?.();
    if (!frame || !box) return false;
    const head = pane.querySelector?.(".machine-models-top")?.getBoundingClientRect?.();
    const room = { top: Math.max(frame.top, head ? head.bottom : frame.top), bottom: frame.bottom };
    return MachineBuild.scroll(pane, MachineBuild.sight(room, box, Number(pane.scrollTop) || 0));
  }

  /** The list's listeners: `read` asks for the texts, `redraw` draws the page, `leave` lets go of what a row pressed takes the page away from
   *  — the assembly shown in the launch block and its choice on the rack (main.js). A text of the picked model written here (issue #186) goes
   *  through `write(model, field, text)` and says what came of it by `notify(words)`, the same two the rack's marks are written with. The
   *  new-cell wizard the list used to open (`newCell`) is gone (issue #11); a stopped configuration's Start runs a model again. */
  bind(doc, { read = async () => null, redraw = () => {}, leave = () => {}, write = async () => null, notify = () => {} } = {}) {
    if (this.bound || !doc?.addEventListener) return;
    this.bound = true;
    this.read = read;
    this.redraw = redraw;
    this.leave = leave;
    doc.addEventListener("click", (e) => {
      // A text of the model picked, written where it is looked at (issue #186): its box stands in the launch block, above the list, and a press
      // in it is nobody's row press — it must be answered before the rows are asked. A control that names no model and no text is not this
      // list's, and goes back to being the page's.
      const text = e.target?.closest?.("[data-model-text]");
      if (text?.dataset?.modelTextFor && text?.dataset?.modelTextField) {
        e.preventDefault?.();
        if (this.textPressed(text, { write, notify })) {
          this.redraw();
          // The box was drawn a moment ago by this press: the keyboard goes where the operator pressed, at the end of the words that were kept.
          const at = (this.editing?.draft || "").length;
          LaunchWorkspace.resume(doc, { model: this.editing?.model, field: this.editing?.field, start: at, end: at });
        }
        return;
      }
      const only = e.target?.closest?.("[data-machine-models-only]");
      if (only) {
        e.preventDefault?.();
        this.narrow(only.dataset.machineModelsOnly);
        this.show(doc);
        return;
      }
      const pill = e.target?.closest?.("[data-machine-job]");
      if (pill) {
        e.preventDefault?.();
        this.narrowJob(pill.dataset.machineJob);
        this.show(doc);
        return;
      }
      // A head of a column (issue #92): the rows stand in a new order, so the list is drawn again; nothing is read.
      const head = e.target?.closest?.("[data-machine-models-sort]");
      if (head) {
        e.preventDefault?.();
        if (this.sort.press(head.dataset.machineModelsSort)) this.redraw();
        return;
      }
      const name = MachineModelsChoice.pressed(e.target);
      if (name === null) return;
      e.preventDefault?.();
      // A press that names no model is nobody's: nothing is let go and nothing is picked.
      if (!name) return;
      // The page goes where the row says (issue #152): the assembly shown in the launch block, and its choice on the rack, go as a second press
      // on its row lets them go. The row picked pressed again lets its pick go too (issue #151): the path, the lanes and the list then speak of
      // no model — the path says none is picked, and the draft of that model and its preview on the lanes go with the pick (MachineBuild.follow).
      // So a press on the row framed because an assembly of its model is shown lets go of all of it, as a switch pressed again does.
      this.leave();
      this.press(name);
      const tab = e.target.closest?.(MachineDrawer.TAB);
      if (tab && this.picked) MachineDrawer.show(tab, null);
      // The builder and the list beside the rack are drawn for one model, or for none: every press draws the page again, and what its makers
      // recommend is read for a model picked.
      this.redraw();
      if (this.picked) {
        if (tab) doc.querySelector?.('[data-build-nodes] [data-build-step="engine"]')?.focus();
        this.readTexts();
      }
    });
    doc.addEventListener("input", (e) => {
      // What is typed into a box of a model text is kept without a drawing — the next drawing reads the words out of here, and drawing on every
      // keystroke would write the stage again under the operator's hands.
      if (e.target?.matches?.("[data-model-text-input]")) {
        this.typedText(e.target);
        return;
      }
      const box = e.target?.closest?.("[data-machine-models-find]");
      if (!box) return;
      this.query = String(box.value || "");
      this.show(doc);
    });
    // Escape in a box lets its words go; every other key is the field's own, and Enter is a line of the text, not a save (the press that saves
    // is the button beside the box, as it is on /models).
    doc.addEventListener("keydown", (e) => {
      if (!this.escapeText(e)) return;
      e.preventDefault?.();
      this.redraw();
    });
  }
}

export const MACHINE_MODELS = new MachineModelsChoice();

/**
 * The list of one drawing: the rows, worked out of the library's rows (state.models, state.artifacts: the same the new-cell form offers),
 * the cells of the machine, and the marks.
 *
 * `map` is the page's MachineMap: what a cell says of itself and the buttons it acts with are its rules and the panel's own.
 */
export class MachineModels {
  /** What a launch sets, in the words of its flags: what tells two saved launches of one model apart at a glance. */
  static MORE = [["PARALLEL", "parallel"], ["BATCH_SIZE", "batch"], ["TEMPERATURE", "temp"], ["TOP_P", "top_p"], ["TOP_K", "top_k"], ["MIN_P", "min_p"]];

  /** `build` is the launch builder under the map (machine-build.js), taken as a param for the reason `choice` is: a snapshot draws one without
   *  writing to the one the page holds. `runners` is what the board's builder told of the engines (the registry's rows and what each takes),
   *  for the builder; null draws no builder. `engines` and `engineRows` are the model marks of issue #23 and the registry rows they are drawn
   *  with, read with the texts from /api/model-notes — not the builder's registry, so the list and every other page read one answer. */
  constructor({ map, rows = [], artifacts = [], ratings = {}, engines = {}, engineRows = [], reserving = false, choice = MACHINE_MODELS, build = MACHINE_BUILD, runners = null } = {}) {
    this.map = map;
    this.rows = rows || [];
    // Whether the library's rows were read at all: before /api/models/rows answers, no row is no answer (AssemblyParts).
    this.libraryRead = Array.isArray(rows);
    this.artifacts = artifacts || [];
    this.ratings = ratings || {};
    this.engines = engines || {};
    this.engineRows = engineRows || [];
    // The same rows as a folder's job reads them (ModelFacts.of): rows not read stay null there, and a folder's job is not known —
    // an empty list would read as "no runner claims it" and draw every folder a chat.
    this.markRows = Array.isArray(engineRows) ? engineRows : null;
    this.reserving = !!reserving;
    this.choice = choice;
    this.build = build;
    this.runners = runners;
  }

  /** A build of a model as the list weighs it (issue #93: a split model with one part of nine in the library read "0.0–473.1 GB"): its file, its
   *  size in GB or null when that is not known, how many parts complete it and how many of them the library found. `parts` is the count the
   *  build is whole at: the listing asks the runner's rule (issue #213: ISTA-DASLab's set names six parts and brings five, the sixth is the
   *  Engram named apart — the name alone called the whole set short forever), and where no runner has a rule it is the name's count. A count
   *  the row does not say is read off the file's name (ModelCopy.part). A split model's first row carries the size of the parts found
   *  (`partsFound` of `parts`): with any missing, the build weighs what is missing too, and its size is not known — never the found part's.
   *  A size that is no positive number was never measured.
   *
   *  `partsMissing` is the one verdict on whether the library lacks parts of it: true only while the row counts fewer parts found than the
   *  build has. A count the row does not say (`found` null) is not known, and is never taken for parts missing. The size's hover of the list
   *  (`sizesTitle`) and the launch builder's quant cards (machine-build.js `quants`, issue #136: a quant of one part of nine was offered as a
   *  card like any other, and its start would fail) read it, so the two never count the parts each its own way.
   *
   *  `broken` is what the file's header says of it (issue #155, `ggufMeta.fits` — the controller's GgufHeader): true when a tensor it
   *  lists lies past the file's end, as a download that stopped leaves it. A header that says nothing of it (not read, or of a kind the
   *  reader does not size) is not checked, and never taken for whole or for broken. `lack` is the build's verdict the Quant step's cards
   *  and a saved assembly read (LibraryLack words it): parts missing, a file cut short, or null.
   *
   *  `failures` are the loads of the file that failed on the machine the list is drawn for, one an engine (issue #155, part 2: the
   *  machine's `loadFailures` as the controller keeps them, only the ones that stand, read with the machine's line of each engine:
   *  LibraryLack.failures, #429). The verdict of the build with an engine is LibraryLack.of: what the library lacks first, then the failed
   *  load of that engine; a file with none was not tried there — not checked.
   *
   *  `customCode` is what the build's folder says of its own Python code (issue #154, ModelCode.need): true, false, or null — not known, as
   *  for a folder whose config.json is not there or was not read (#172: the tokenizer's and the processor's files name it too); the Settings
   *  step of the launch builder says it, and its start is refused by it. */
  static build(row, failures = []) {
    const parts = Number(row?.parts) || ModelCopy.part(row?.path)?.count || 1;
    const said = Number(row?.partsFound);
    const found = parts > 1 ? (Number.isInteger(said) ? said : null) : 1;
    const gb = Number(row?.sizeGb);
    const partsMissing = found !== null && found < parts;
    const broken = row?.ggufMeta?.fits === false;
    const lack = partsMissing ? { state: "parts", found, parts } : broken ? { state: "broken" } : null;
    const file = String(row?.path ?? "");
    return { file, gb: found === parts && gb > 0 ? gb : null, parts, found, partsMissing, broken, lack,
             failures: Array.isArray(failures) ? failures.filter((one) => one && one.file === file) : [], customCode: ModelCode.need(row) };
  }

  /** What the library lacks of the model a cell's config runs (issue #149: an assembly of gemma-4-E4B · Q4_0 whose file had left the library
   *  said «ready to start», and its start died with «the controller has no …»), by the rule the Quant step's cards read (`build`,
   *  `partsMissing`, issue #136): {state: "parts", found, parts} for a split build of parts missing; {state: "absent"} for a file no row of
   *  the library is — the controller has nothing to give the machine; null for one it holds whole. Null as well where nothing is known, and
   *  nothing is refused on a guess: a runner that takes no file of the library by name (`runner`, the registry's row, whose `sharedPicker`
   *  is not "source": vLLM's id, whisper's size, an engine's own name), a path outside the library (absolute) or none, or the library's
   *  rows not read yet (`rows`, `artifacts`: state.models and state.artifacts, arrays once read). A file it holds says the build's own
   *  verdict with the cell's engine (LibraryLack.of: parts missing, or cut short, issue #155; else its load with that engine that failed
   *  on the cell's machine — `failures`, that machine's as LibraryLack.failures reads them) — and, of the same family, a file the library has never heard of while the machine
   *  the cell lives on holds it itself (`machine`, issue #170: `copies` the names the machine says it holds, `more` whether it said all of them, `off`
   *  whether its cache is off, `cacheModels` whether this cell reads its models through that cache at all). The board's ▶ (topology-nodes.js) asks it
   *  once a cell, and a saved assembly's Quant node and its Power read that answer; LibraryLack words it. */
  static lack(config, runner, rows, artifacts = [], failures = [], machine = null) {
    if (runner?.sharedPicker !== "source" || !Array.isArray(rows)) return null;
    const file = String(config?.[runner.modelField || "MODEL_FILE"] ?? "").trim();
    if (!file || file.startsWith("/")) return null;
    const row = rows.find((one) => one?.path === file) || (Array.isArray(artifacts) ? artifacts.find((one) => one?.path === file) : null);
    // The library's answer stands while the library has the file; when it has none, the machine still may (issue #170: an assembly whose file had left
    // the library was refused a start it would have made from its own cache, while the words above promised nothing).
    return row ? LibraryLack.of(MachineModels.build(row, failures), runner)
      : { state: MachineModels.cachedOn(machine, file) ? "cached" : "absent" };
  }

  /** Whether this machine would start `file` from a copy of its own (issue #170) — the one rule the verdict above reads, so a ▶ and a power switch never
   *  disagree about a cache they both look at. `machine` is what the scout said of its cache, or null when it said nothing: `copies` the library-relative
   *  names it holds — a folder it brought whole answers by its own name and for what lies under it, as the scout's `covers` does — `more` when the cache
   *  holds more names than one report carries, `off` when the machine has stopped keeping copies and reads its models from the library, and `cacheModels`
   *  whether this cell asked for the cache at all (a cell that reads over the network never touches a copy lying beside it). Nothing is promised on an
   *  absence: a machine that cannot say, or that said more than it carried, holds nothing for this rule. */
  static cachedOn(machine, file) {
    if (!machine || machine.off === true || machine.cacheModels !== true) return false;
    const copies = Array.isArray(machine.copies) ? machine.copies : null;
    if (copies === null || machine.more === true) return false;
    return copies.some((one) => file === one || file.startsWith(`${one}/`));
  }

  /** A size in GB as a figure: one decimal, two under 0.1 GB, so that a size that is known never reads as 0.0. */
  static gb(value) {
    return value < 0.1 ? value.toFixed(2) : MachineSize.tenth(value);
  }

  /** The sizes of a model's builds as a figure: one, or the smallest to the largest of those whose size is known, with "· ?" after it while a
   *  build's size is not; "?" when none is known; null when no file of it is in the library. Never a 0 for what nobody measured. */
  static sizeWords(sizes) {
    if (!sizes.length) return null;
    const known = sizes.filter((gb) => Number(gb) > 0).map(Number);
    if (!known.length) return "?";
    const low = Math.min(...known);
    const high = Math.max(...known);
    const figure = low === high ? `${MachineModels.gb(low)} ${MachineSize.unit}` : `${MachineModels.gb(low)}–${MachineModels.gb(high)} ${MachineSize.unit}`;
    return known.length < sizes.length ? `${figure} · ?` : figure;
  }

  /** The hover of the size column (issue #90: the column's words wrap, the whole is here): a line a build — as its folders name it,
   *  author/quant — with its size or why that is not known; "not in the library" for a model no file of which lies there. Parts missing are
   *  the build's own verdict (`build`, `partsMissing`), not counted again here. */
  static sizesTitle(line) {
    if (!line.builds?.length) return t("machineModelsNotHere");
    return line.builds.map(({ file, gb, parts, found, partsMissing }) => {
      const at = new LibraryPath(file).parts;
      // A cache folder is named by what it holds — the same words the shelf card gives it (machine-build.js `quants`, #168).
      const build = at.length >= 4 ? `${at[1]}/${at[2]}` : LibraryPath.cacheRepo(at.at(-1) || "") || at.at(-1) || file;
      const said = gb !== null ? `${MachineModels.gb(gb)} ${MachineSize.unit}`
        : partsMissing ? t("machineModelsPartsMissing", { found: String(found), parts: String(parts) }) : t("machineModelsSizeUnknown");
      return `${build} · ${said}`;
    }).join("\n");
  }

  /** A work in words: its mark and its label, as a pill and a row say it. */
  static jobHtmlWord(job) { return JOB_MARKS[job] + " " + escapeHtml(MachineModels.jobWords(job)); }
  static jobWords(job) {
    return t(JOB_LABELS[job]);
  }

  /** What a launch sets of MORE, in order. */
  static moreOf(config) {
    return MachineModels.MORE.map(([field, word]) => [word, String(config?.[field] ?? "").trim()]).filter(([, value]) => value)
      .map(([word, value]) => `${word} ${value}`).join(" · ");
  }

  /** The models to list, each with its cells here, in the order they were found: the list stands them in its own order (MachineModelsSort,
   *  by name unless a head sorts them), so nothing here sorts — until issue #121 this put the models with a cell first, a second home of the
   *  list's order. A row never moves under a press in the usual order: neither a mark nor a pick sorts. A later part of a split model is no
   *  model of its own. A file that lies straight in the library is listed by its own name, and has no mark: marks are kept by a model's
   *  folder. A model's repositories are its files' (`ModelSources`), not its first cell's (issue #165). */
  lines() {
    const facts = ModelFacts.of({ models: this.rows }, this.artifacts, this.markRows);
    // The loads that failed on this machine, read once with its line of each engine (issues #155 and #429).
    const failures = LibraryLack.failures(this.map.node);
    const models = new Map();
    const line = (name) => {
      if (!models.has(name)) models.set(name, { name, rated: false, builds: [], jobs: new Set(), said: 0, cellJobs: new Set(), launches: [], window: ModelFacts.blank() });
      return models.get(name);
    };
    const laterPart = (path) => (ModelCopy.part(path)?.index || 0) > 1;
    const rows = this.rows.filter((row) => row?.kind === "model" && !laterPart(row.path));
    for (const row of [...rows, ...this.artifacts.filter(Boolean)]) {
      const path = new LibraryPath(row.path);
      if (!path.listed()) continue;
      const model = line(path.listed());
      model.rated ||= !!path.model();
      // Each with the loads of its file that failed on this machine (issue #155).
      model.builds.push(MachineModels.build(row, failures));
      facts.take(model.window, row.path);
      const own = facts.of(row.path);
      if (own) model.said += 1;
      for (const job of own?.jobs || []) model.jobs.add(job);
    }
    for (const server of this.map.node.servers || []) {
      const cell = this.map.cells.get(MachineMap.idOf(server));
      if (!cell?.listed) continue;
      const model = line(cell.listed);
      model.rated ||= !!cell.model;
      model.launches.push(server);
      // What a cell's own model said: all there is of a model the library does not list.
      ModelFacts.told(model.window, { jobs: cell.jobs || [], window: ModelFacts.positive(cell.ctx?.max) });
      for (const job of cell.jobs || []) model.cellJobs.add(job);
    }
    // The cells of one model stand in the order this machine gave them, the order they were made: nothing sorts by phase. (Until
    // 2026-11-07 a model's default cell stood first; it is the launch builder's maker's set now, and not a cell.)
    return [...models.values()].map((model) => {
      const launches = model.launches;
      const files = model.builds.map((build) => build.file);
      // The repositories the model answers by (issue #165): its own files, every author among them. Of a model the library does not list —
      // its file left the shelf, or it was never there — what its cells' paths named is all there is; a folder of one author answers by that
      // one, a folder of several says so, and neither is the first cell's author, which was a guess about the model.
      const said = ModelSources.of(files);
      const sources = said.length ? said : ModelSources.named(launches.map((server) => this.map.cells.get(MachineMap.idOf(server))?.repo));
      // The files and their sizes, a pair a build in the order of the builds: what the engines are matched against and the size column says.
      // The launch builder's quant cards read the builds themselves (machine-build.js `quants`), each with its parts' verdict (issue #136).
      return { ...model, launches, cells: model.launches.length, files, sizes: model.builds.map((build) => build.gb),
               // `ModelSources` words the set: under the model's name here, under its name again in the Model node's header, and the 🤗 opens
               // what it allows. A row and a header can show different things — the header shows a build, and names that build's repository —
               // and neither names one author out of several (`buildRailHtml`, `repoHtml`).
               sources,
               mark: ModelRating.of(this.ratings, model.name),
               // A model's work is the model's own (issue #103): what its files say, by the rule /models reads them with (ModelFacts, the
               // model-jobs vocabulary). Its cells' words joined it until then, and a work only a cell said went with that cell — the
               // model went on doing it. A model the library does not list is known by its cells alone; one nothing says anything of
               // does no work anyone named, and says so (`jobHtml`).
               shownJobs: JOBS.filter((job) => (model.said ? model.jobs : model.cellJobs).has(job)) };
    });
  }

  /** The works a cell does, as far as the vocabulary names them. */
  static jobsOf(cell) {
    return (cell?.jobs || []).filter((job) => JOB_LABELS[job]);
  }

  /** The longest context a model was trained for, on its row (the owner, 2026-11-02): what /models says of it, in the short figures and under the 🎓 of
   *  its cells' rows. */
  static contextHtml(line) {
    const { state, text, tip } = ModelFacts.windowSaid(line.window, formatCtxTokens);
    return `<span class="machine-model-context${state === "known" ? "" : " is-dim"}" data-t="machine-model-context" data-t-id="${escapeHtml(line.name)}" data-t-state="${state}"${tip ? ` title="${escapeHtml(tip)}"` : ""}>`
      + `${state === "known" ? CaravanIcon.html("trained") + " " : ""}${escapeHtml(text)}</span>`;
  }

  /** The repository a model comes from, in small print under its name: whose build it is (the owner, 2026-10-27: "in small print, ISTA-DASLab
   *  and Qwen3.8-Flash-Next-GSQ-RCO-Coder-GGUF"), or — of a model whose files come from several authors — that it has several and who they are
   *  (issue #165: this one word had been the first cell's repository, so a folder of two authors named a build the page does not show, and its
   *  🤗 opened the other author's page). It may break after its "/" (a <wbr>, for a name with no hyphen): cut at its end, it lost the very part
   *  that told two builds apart. A model that names no repository has no such line; `ModelSources` is what says which line that is. */
  static repoHtml(line) {
    const sources = line.sources || [];
    const words = ModelSources.words(sources);
    if (!words) return "";
    const body = sources.length === 1 ? words.split("/").map((part) => escapeHtml(part)).join("/<wbr>") : escapeHtml(words);
    return `<small class="machine-model-repo" data-t="machine-model-repo" data-t-id="${escapeHtml(line.name)}" title="${escapeHtml(ModelSources.full(sources))}">${body}</small>`;
  }

  /** A model's name, and its repository under it. */
  static titleHtml(line) {
    return `<span class="machine-model-title"><b class="machine-model-name">${escapeHtml(line.name)}</b>${MachineModels.repoHtml(line)}</span>`;
  }

  /** A model's work. Each work a box of its own: the column wraps between two works, never inside one (issue #90: the second of two works was
   *  cut to "spe…"); the whole in the hover. */
  static jobHtml(line) {
    const jobs = line.shownJobs.map((j) => MachineModels.jobWords(j));
    // Nothing says what the model does (issue #103): said in words, never left blank as if the column had nothing to say, and never
    // guessed as a chat.
    if (!jobs.length) return `<span class="machine-model-job is-unknown" title="${escapeHtml(t("machineModelsJobUnknownTip"))}">${escapeHtml(t("machineModelsJobUnknown"))}</span>`;
    return `<span class="machine-model-job" title="${escapeHtml(jobs.join(", "))}">${jobs.map((words, i) => `<span class="machine-model-job-one">${JOB_MARKS[line.shownJobs[i]]} ${escapeHtml(words)}</span>`).join(", ")}</span>`;
  }

  /** A model's size, and every build of it in the hover (issue #90). */
  static sizesHtml(line) {
    return `<span class="machine-model-sizes" title="${escapeHtml(MachineModels.sizesTitle(line))}">${escapeHtml(MachineModels.sizeWords(line.sizes) ?? t("machineModelsNotHere"))}</span>`;
  }

  /** The columns of the list, in their order (issue #92, the owner's variant В: Model | Engines | Context | Size | Rating, with the work the
   *  rows said before kept by the name; the 📦 column of issue #6 is gone, issue #260, the owner: «удаляем столбец с коробками»): the word on
   *  each head and what a row draws there, one element a column whatever the row holds, so every row stands on the heads' grid
   *  (machine.css --machine-models-cols). A head with a sort key of MachineModelsSort sorts by its column. One table, so the heads and the rows
   *  cannot stand in two orders. */
  static COLUMNS = [
    { id: "name", head: "machineModelsColModel", cell: (list, line) => list.chooseHtml(line) },
    { id: "job", head: "machineModelsJobs", cell: (list, line) => MachineModels.jobHtml(line) },
    { id: "engines", head: "machineModelsColEngines", cell: (list, line) => list.enginesHtml(line) },
    { id: "context", head: "machineModelsColContext", cell: (list, line) => MachineModels.contextHtml(line) },
    { id: "size", head: "machineModelsColSize", cell: (list, line) => MachineModels.sizesHtml(line) },
    { id: "rating", head: "machineModelsColRating", cell: (list, line) => list.rateHtml(line) },
  ];

  /** The press of a row that a keyboard reaches: the model's name and repository, saying whether it is the one picked. */
  chooseHtml(line) {
    const id = escapeHtml(line.name);
    const picked = this.choice.picked === line.name;
    // Its hover says what a press on it does: the row picked is a switch pressed, and its press lets the pick go (issue #151).
    return `<button type="button" class="machine-model-choose" aria-pressed="${picked}" data-machine-model-choose="${id}"`
      + ` data-t="machine-model-choose" data-t-id="${id}" title="${escapeHtml(t(picked ? "machineModelsHintPicked" : "machineModelsHint"))}">${MachineModels.titleHtml(line)}</button>`;
  }

  /** The engines a model is marked for (issue #23), in their column (issue #92): the registry's toggles, the engine's name in each one's hover;
   *  a press keeps a mark and picks nothing. A file with no folder has no marks to keep, and the vocabulary not read offers none it cannot
   *  draw: their empty place keeps the columns even. */
  enginesHtml(line) {
    const engines = line.rated ? ModelEngines.buttonsHtml(line.name, this.engines, this.engineRows, t, { language: lang, cls: "machine-model-engines", hook: 'data-t="machine-model-engines"' }) : "";
    return engines || '<span class="machine-model-engines"></span>';
  }

  /** The owner's mark on a model: its two buttons and, once the presses count, their number (issue #180). A file with no folder has no mark
   *  to keep, and its empty place keeps the columns even. */
  rateHtml(line) {
    return line.rated ? ModelRating.buttonsHtml(line.name, line.mark, t, { cls: "machine-model-rate", hook: 'data-t="machine-model-rate"' }) : '<span class="machine-model-rate"></span>';
  }

  /** A row of the list: a press on it picks the model the block shows, and nothing else — its cells and their buttons are in the block, so a row
   *  here is no place to act but for its marks. A cell a column (COLUMNS); what the row says of the model is the helpers the block's Model node
   *  says it with (`factsHtml`); the marks are the row's own, and a press on one keeps it and picks nothing (MachineModelsChoice.pressed).
   *  Every row wears one look (issue #121): its class says no state — no quieter name for a model with no assembly here, as until then — and
   *  the one row that stands out is the model picked, which its press says (`chooseHtml`, aria-pressed; machine.css). */
  rowHtml(line, job) {
    const id = escapeHtml(line.name);
    return `<div class="machine-model" data-machine-model="${id}" data-machine-model-cells="${line.cells}" data-machine-model-mark="${ModelRating.number(line.mark)}"`
      + ` data-machine-model-jobs="${escapeHtml(line.shownJobs.join(" "))}" data-machine-model-sources="${escapeHtml((line.sources || []).join(" "))}"`
      + ` data-t="machine-model" data-t-id="${id}" data-t-state="${line.cells ? "cells" : "none"}"${this.choice.keeps(line, job) ? "" : " hidden"}>`
      + MachineModels.COLUMNS.map((column) => column.cell(this, line)).join("")
      + `</div>`;
  }

  /** The heads of the columns, over the rows (issue #92): each a press that sorts by its column (MachineModelsSort), the one sorted by saying so
   *  — pressed, its arrow the way it runs, its hover what the next press does. Every column has a head of its own (the 📦's empty head went
   *  with its column, issue #260). */
  headsHtml() {
    const sort = this.choice.sort;
    const heads = MachineModels.COLUMNS.map(({ id, head }) => {
      const words = t(head);
      const on = sort.by === id;
      const hint = t(!on ? "machineModelsSortBy" : sort.down ? "machineModelsSortBack" : "machineModelsSortAgain", { column: words });
      const way = sort.ascending() ? "up" : "down";
      return `<button type="button" class="machine-models-sort" aria-pressed="${on}" data-machine-models-sort="${id}" data-t="machine-models-sort" data-t-id="${id}"`
        + `${on ? ` data-t-state="${way}"` : ""} title="${escapeHtml(hint)}"><span class="machine-models-sort-words">${escapeHtml(words)}</span>`
        + `${on ? `<span class="machine-models-sort-way" aria-hidden="true">${way === "up" ? CaravanIcon.html("ascending") : CaravanIcon.html("descending")}</span>` : ""}</button>`;
    }).join("");
    return `<div class="machine-models-heads" role="group" aria-label="${escapeHtml(t("machineModelsSortGroup"))}">${heads}</div>`;
  }

  pillHtml(only, text, count) {
    return new Pill({ text, icon: only === "like" ? "like" : "", iconOnly: only === "like", count: String(count), on: this.choice.only === only, attrs: `data-machine-models-only="${only}" data-t="machine-models-filter" data-t-id="${only || "all"}"` }).html();
  }

  /** The works the models of the list do, each with how many models do it, in the vocabulary's order (issue #103): models, as «All», «With a
   *  cell here» and 👍 beside them count — not the machine's cells, whose count moved when a cell went or came while no model's work changed
   *  (the LLM pill went 36 → 35 → 36 around one rebuilt cell, with «All 71» all along). */
  static works(lines) {
    const count = new Map();
    for (const line of lines) for (const job of line.shownJobs) count.set(job, (count.get(job) || 0) + 1);
    return JOBS.filter((job) => count.has(job)).map((job) => ({ job, count: count.get(job) }));
  }

  /** The work the list is narrowed to, of the one chosen (`job`): the chosen one while a model of the list does it. A work chosen on
   *  another machine, or one whose last model left, narrows nothing — no pill would be there to let it go. */
  static workShown(lines, job) {
    return MachineModels.works(lines).some((one) => one.job === job) ? job : "";
  }

  /** The pills of work, after the filters in the head's one row (issue #115; a row of their own under the head until then): the works the
   *  list's models do, each with how many models do it (`works`); a press narrows the list to it in place. None when no model says what it
   *  does. */
  jobsHtml(job, lines) {
    const pills = MachineModels.works(lines).map(({ job: j, count }) => new Pill({
      text: MachineModels.jobWords(j), icon: JOB_ICONS[j], count: String(count), on: job === j,
      attrs: `data-machine-job="${escapeHtml(j)}" data-t="machine-models-job" data-t-id="${escapeHtml(j)}"` }).html()).join("");
    return pills ? `<div class="machine-models-jobs" role="group" aria-label="${escapeHtml(t("machineModelsJobs"))}">${pills}</div>` : "";
  }

  /** What the choice draws: the rows, and the work the list is narrowed to. Read once, so the builder and the list cannot say two things about
   *  one pick. `show` reads the same rule on a page already drawn. */
  shown() {
    const lines = this.lines();
    return { lines, job: MachineModels.workShown(lines, this.choice.job) };
  }

  /** The launch block under the map (the owner, 2026-11-06: under «What lies where»; the path and its stage since issue #104), for the model
   *  picked: what it offers is read off the same rows the list reads, and the assembly it builds is laid by the map — where it lies and, with a
   *  plan in hand, the plan's line are the map's (`choiceHtml`), the line every cell's row has opened. A saved assembly shown has its own path
   *  and stage in the same block (machine-build.js `cellView`); no window stands under it any more. */
  buildHtml() {
    return this.buildRailHtml(this.pickedLine());
  }

  buildRailHtml(line = this.pickedLine()) {
    const launch = this.map.launch;
    const inspection = this.inspection();
    const target = inspection?.server || launch;
    const planned = target && this.map.plan?.on && this.map.plan.cellId === MachineMap.idOf(target);
    // Where the locked assembly (or the cell inspected) would go, read once: whether a plan's place holds it, the place in words for the
    // power switch's line ("ready to start · GPU 1", issue #87), and what it takes there for the Place node (issue #100).
    const place = target ? this.map.fit(target) : null;
    // The model the Model node says: a saved assembly's own (issue #41), else the one picked for a new launch. A saved one carries the
    // repository of the build it runs already (`inspection`); the model picked for a new launch is named by `shownLine`.
    const model = this.shownLine(inspection ? inspection.line : line);
    return this.build.html(this.shownLine(line), String(this.map.node.id ?? ""), { cells: this.map.cells, inspection,
      // A saved assembly's plan line keeps its Start or Restart — the way a working one is moved; the assembly being built starts by its Power.
      choice: target ? this.map.choiceHtml(target, { start: !!inspection }) : "", canStart: !!planned && place.verdict !== "none",
      where: place ? this.map.planWhere(place) : "", on: !!target && this.map.chosen === MachineMap.idOf(target), runners: this.runners,
      place, unweighed: target ? this.map.ramUnweighed(MachineMap.idOf(target)) : false, gb: (value) => MachineMap.gb(value),
      notes: this.notes(), engineRows: this.choice.engineRows, modelFacts: model ? MachineModels.factsHtml(model) : "" });
  }

  /** The model as the block under the map shows it (issue #165): where the block shows a build, the model answers by that build's repository —
   *  the quant the operator has picked is a file, and a file has one author (`MachineBuild.shownRepo`) — and where it shows none, the model says
   *  what all its files say together, which for a folder of two authors is «2 sources», not one of them. The list's own line is left alone: a row
   *  shows the model, the header above it shows a build, and each says what it shows. */
  shownLine(line) {
    const repo = line ? this.build.shownRepo(line) : "";
    return line && repo ? { ...line, sources: ModelSources.named([repo]) } : line;
  }

  /** The model's three texts as the page read them (/api/model-notes), with the reading not made yet or failed said as such, the words of a box
   *  being written while it is open, and the longest each text may be as the controller said it. */
  notes() {
    return { texts: this.choice.descriptions, params: this.choice.texts, comments: this.choice.comments, unread: this.choice.descriptionUnread,
             editing: this.choice.editing, limits: this.choice.limits };
  }

  /** What the Model node says of the model beside its name: its repository, its work, the longest context it was trained for and its size —
   *  the helpers its row in the list says them with, so the two cannot say two things about one model. */
  static factsHtml(line) {
    return MachineModels.repoHtml(line) + MachineModels.jobHtml(line) + MachineModels.contextHtml(line) + MachineModels.sizesHtml(line);
  }

  /** A placement or a cell phase changes the block without a drawing of the page. The block drawn as a path is written again a part at a
   *  time (machine-build.js `parts`): the path when its words or switches changed, the stage when its content did — so a stage that holds the
   *  settings panel or a scrolled grid is not written under the operator for a word of the path, and a stage written again keeps its scroll.
   *  The block's own tag changed — another assembly shown, or the state of the one being built — it is written whole. */
  patchBuild(root, bindCellControls) {
    if (this.build.carry || this.map.plan?.dragging) return;
    const old = root?.querySelector?.('[data-t="machine-build"]');
    if (!old) return;
    // A box of a model text being typed in (issue #186) is written again with the block or the stage, so its caret is asked for before either
    // is replaced and given back after — the words themselves are not asked: the drawing writes them from the page's draft.
    const typed = LaunchWorkspace.typedIn(root.ownerDocument);
    const keepText = (part) => { if (typed) LaunchWorkspace.resume(part, typed); };
    const before = { html: this.build.rendered, parts: this.build.parts };
    const html = this.buildRailHtml();
    if (!html || html === before.html) return;
    const parts = this.build.parts;
    const path = old.querySelector?.('[data-t="machine-build-path"]');
    const stage = old.querySelector?.("[data-build-stage]");
    // The path's nodes scroll in a room of their own: written again — the path alone or the block whole — the room stays where it was (the
    // room of another path was put at its top before this drawing, machine-build.js `leaveRoom`), and the node shown is brought into sight
    // there only when it is another one (`reveal`).
    const nodesTop = Number(old.querySelector?.("[data-build-nodes]")?.scrollTop) || 0;
    const keepRoom = (part) => {
      const nodes = part?.querySelector?.("[data-build-nodes]");
      if (nodes) nodes.scrollTop = nodesTop;
    };
    if (parts && before.parts && parts.shell === before.parts.shell && path && stage) {
      if (parts.path !== before.parts.path) {
        path.outerHTML = parts.path;
        const written = old.querySelector('[data-t="machine-build-path"]');
        keepRoom(written);
        // The switches were just written fresh: carry each from the state it was in, so its cover/lever/ready change runs the
        // CSS transition instead of jumping (issue #4).
        LAUNCH_SAFETY_MOTION.settle(written, root.ownerDocument);
        bindCellControls(written);
        this.build.reveal(root.ownerDocument);
      }
      if (parts.stage !== before.parts.stage) {
        const same = stage.dataset?.tId === MachineModels.nodeOf(parts.stage);
        const top = Number(stage.scrollTop) || 0;
        // The requests a saved assembly answers, opened by the operator in its Power node, stay open across the writing (request-reasoning.js).
        const opened = new Set([...(stage.querySelectorAll?.("[data-reasoning-request][open]") || [])].map((row) => row.dataset.reasoningRequest));
        stage.outerHTML = parts.stage;
        const written = old.querySelector("[data-build-stage]");
        for (const row of written?.querySelectorAll?.("[data-reasoning-request]") || []) row.open = opened.has(row.dataset.reasoningRequest);
        if (same && written) written.scrollTop = top;
        keepText(written);
        this.build.mounted(root.ownerDocument);
        bindCellControls(written);
      }
      return;
    }
    old.outerHTML = html;
    const section = root.querySelector('[data-t="machine-build"]');
    keepRoom(section);
    keepText(section);
    LAUNCH_SAFETY_MOTION.settle(section, root.ownerDocument);
    this.build.mounted(root.ownerDocument);
    bindCellControls(section);
  }

  /** The node a drawn stage shows, read off its own tag (`data-t-id`). */
  static nodeOf(stageHtml) {
    return (String(stageHtml).match(/data-t="machine-build-stage" data-t-id="([^"]*)"/) || [])[1] ?? "";
  }

  pickedLine() {
    return this.shown().lines.find(line => line.name === this.choice.picked) || null;
  }

  /** The saved assembly shown in the block, as the list and the map say it, without changing the launch being assembled: its cell's facts
   *  (the board builder's, `cell`, with its panels, `cell.details`), its own model's line (issue #41), its name, and what its nodes say of it
   *  (`facts`): its quant, its settings, where it lies — the lanes it holds, else the map's word on it — the map's line of what it holds or
   *  where it would go (kept current by the live patch), the requests it answers now. Null while none is shown. */
  inspection() {
    const id = this.build.inspected;
    if (!id) return null;
    const server = this.map.everyCell().find(server => MachineMap.idOf(server) === id);
    if (!server) return null;
    const cell = this.map.cells.get(id);
    const found = this.lines().find(line => line.launches.some(server => MachineMap.idOf(server) === id));
    const name = found?.name || cell?.listed || cell?.model || "";
    // The cell's model as the list says it (issue #41): the block's header and jumps read this line. A model the library does not
    // list is said from the cell alone — its name, its work, the window its model stated — never as if the library held it. Its
    // repository is its own file's even when the library lists the model (#165: the folder holds another author's build, and a saved
    // assembly shows one build, so its header names that build and its 🤗 opens it); where the cell's path names none — vLLM's id, a
    // whisper size — the model's files answer, as they do on its row.
    const own = ModelSources.named([cell?.repo]);
    const line = found ? { ...found, sources: own.length ? own : found.sources } : (() => {
      const window = ModelFacts.blank();
      ModelFacts.told(window, { jobs: cell?.jobs || [], window: ModelFacts.positive(cell?.ctx?.max) });
      return { name, sources: ModelSources.named([cell?.repo]), shownJobs: JOBS.filter(job => (cell?.jobs || []).includes(job)),
               sizes: [], window, launches: [], files: [], builds: [], rated: false, mark: 0 };
    })();
    const holds = MachineMap.groupOf(MachineMap.phase(server)) === "holds";
    // What the library lacks of its model (issue #149): the board's answer for the cell (`lack`, MachineModels.lack, asked once a cell where
    // its ▶ is decided), in the words its Quant node and its power switch say it.
    const lack = cell?.lack || null;
    // What its model says of its own Python code (issue #167): the board's answer for the cell (`code`, ModelCode.ofConfig, asked once a
    // cell where its ▶ is decided), in the words its power switch says a start it withholds by.
    const code = cell?.code || null;
    // When it last stopped, as the controller heard it (issue #158): the path of a stopped one says it after its «Stopped».
    return { id, name, line, server, cell, holds, title: this.map.cellName(server),
      facts: { quant: String(cell?.quant || ""), sets: MachineModels.moreOf(server.slotConfig),
               verdict: (holds && this.map.whereOf(id)) || this.map.benchVerdict(server).words, bench: this.map.benchLineHtml(server),
               // Where it lies on the lanes now ("GPU 0 + GPU 1 + RAM") and the machine's RAM whole (issue #281): the Place node's volume line
               // says them beside the cell's own piece. `where` is "" for one that holds none; `ramRoom` names a figure nobody said as null.
               where: this.map.whereOf(id), ramRoom: this.map.ramRoom(),
               // The model's kind and file size as the neighbouring steps say them (issue #281: the Place card is not poorer than they): the
               // work's mark and label (jobWords), the builds' size (sizeWords) — null when no file of it is in the library, named not drawn.
               kind: (line.shownJobs || []).map((job) => MachineModels.jobWords(job)).join(" · "),
               fileSize: MachineModels.sizeWords(line.sizes || []),
               // The assembly's own parts (issue #504): the files its engine reads, each with its size and where its file lies on the machine.
               parts: this.partsOf(server),
               requests: cell?.requests || "", lack, lackWords: LibraryLack.words(lack), lackShort: LibraryLack.short(lack),
               code, codeWords: code?.refusal(name) || "",
               lastStop: this.map.lastStopOf(server) } };
  }

  /** The parts of a saved assembly (AssemblyParts): the files its engine reads by its row in the registry, sized by the library's rows, placed
   *  by the machine's shelves. Null when they are not known — an engine whose row names no files, or the library not read. */
  partsOf(server) {
    const config = server?.slotConfig || {};
    // The engine by the one rule of a cell's runner (model-jobs.js cellRunnerId, the controller's twin of it).
    const runnerId = cellRunnerId(config);
    const runner = (state?.runners || []).find((row) => row?.id === runnerId) || null;
    return AssemblyParts.of({ config, runner, rows: this.libraryRead ? this.rows : null, artifacts: this.artifacts,
                              cache: ModelCacheLine.of(this.map.node) }).list();
  }

  /** The head of the list: one row in every language (issue #115, the owner: «это давай в одну строку, а не в 3. Пусть прокрутка будет») — the
   *  title at its start and the words typed at its end, always in sight; between them a strip that scrolls sideways (ui-parts.js Strip) holds
   *  the filters, the pills of work and the hint, in that order. Until then the filters, the hint and the box stood in a row that wrapped,
   *  the pills of work in rows of their own under it: three rows on a laptop, the list pushed down. */
  headHtml(job, lines) {
    const title = t("machineModelsTitle");
    const count = (only) => lines.filter(MachineModelsChoice.FILTERS[only]).length;
    const pills = this.pillHtml("", t("machineModelsAll"), lines.length) + this.pillHtml("cells", t("machineModelsWithCell"), count("cells"))
      + this.pillHtml("like", t(ModelRating.WORDS.like), count("like"));
    const strip = new Strip({ key: "machine-models", cls: "machine-models-strip", attrs: 'data-t="machine-models-strip"',
      body: `<div class="machine-models-filters" role="group">${pills}</div>${this.jobsHtml(job, lines)}`
        + `<span class="machine-models-hint">${escapeHtml(t("machineModelsHint"))}</span>` });
    return `<div class="machine-models-head"><strong class="machine-models-title">${escapeHtml(title)}</strong>${strip.html()}`
      + `<input type="search" class="machine-models-find" data-machine-models-find data-t="machine-models-find" placeholder="${escapeHtml(t("machineModelsFind"))}"`
      + ` aria-label="${escapeHtml(t("machineModelsFind"))}" value="${escapeHtml(this.choice.query)}"></div>`;
  }

  /** The list: its head (`headHtml`), the heads of its columns, and a row per model in the order chosen (MachineModelsSort; the usual one: by
   *  name). Nothing else is here — the cells of the model picked, and the cells with no row to pick, are in the list
   *  beside the rack — so a row here is a thing to press, not a place to act. Its description is read in the reserved workspace, so a pick
   *  never expands its row. */
  listHtml() {
    const { lines, job } = this.shown();
    const title = t("machineModelsTitle");
    const shown = lines.some((line) => this.choice.keeps(line, job));
    const ordered = this.choice.sort.order(lines, { engines: this.engines, engineRows: this.engineRows });
    return `<section class="machine-models" aria-label="${escapeHtml(title)}" data-t="machine-models" data-t-state="${lines.length ? "models" : "empty"}">`
      + `<div class="machine-models-top">${this.headHtml(job, lines)}`
      + `<output data-model-count>${escapeHtml(this.choice.found(lines, job))}</output>${lines.length ? this.headsHtml() : ""}</div>`
      + (lines.length ? `<div class="machine-models-list">${ordered.map((line) => this.rowHtml(line, job)).join("")}</div>` : "")
      + (lines.length ? `<p class="machine-models-none" data-machine-models-none data-t="machine-models-none"${shown ? " hidden" : ""}>${escapeHtml(t("machineModelsNone"))}</p>`
        : `<p class="machine-models-empty">${escapeHtml(t("machineModelsEmpty"))}</p>`)
      + `</section>`;
  }
}
