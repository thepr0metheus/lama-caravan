// The order of the machine page's list of models (machine-models.js): which column it is sorted by and which way. Its own module, so the
// list's long file does not grow (check_oop_contract.py, #677); the list and its choice (`MachineModelsChoice.sort`) hold one of these.
import { JOBS } from "./model-jobs.js";
import { ModelFits } from "./model-fits.js";
import { ModelRating } from "./model-rating.js";
/**
 * The order of the list (issue #92, the owner's variant В: a table with a head over each column, sorted by a column). `by` names a column of
 * COLUMNS, or is "" — the usual order: by the model's name, every model alike (issue #121, the owner: «Всех в одну сортировку по умолчанию, по
 * имени модели»; until then the models with an assembly here stood first, and only then came the name). A head pressed sorts by its column
 * the way that column is read first (`up`: names from A, works in the vocabulary's order, the engine IDs a model is marked for in the table's
 * order, the smallest size;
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
    // The engine IDs a model is marked for (issue #720): their places in the table of engine IDs (`ids`), by the marks the page holds (`fits`).
    engines: { up: true, key: (line, { fits, ids }) => {
      if (!line.rated) return null;
      const marks = ModelFits.of(fits, line.name);
      const kept = ModelFits.runnable(ids).map((row, at) => (marks[row.number] ? at : -1)).filter((at) => at >= 0);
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
