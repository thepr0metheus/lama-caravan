// The engine IDs of the caravan as /engines holds them (#649, step 2): the list GET /api/engine-ids gives, and the writes of #648 — the
// order, a name, a new ID, an ID reassigned, an ID deleted. An engine ID is a number the caravan gives (E1, E2…) with an optional name,
// an engine and a rule of version («by package»: it follows the package's version; «exact»: it stays on one). The class holds what was
// read, what a write answered, and what a person did with the table: which rows they opened, what they look for. It draws nothing:
// EngineIdsView draws the block, EngineIdWindows the windows. A list that was not read says so (`state`); an empty list is a list read, so
// the two are never the same thing. A list read once stays on the page when a later reading fails, and `error` says that it is old.
import { errorWords } from "./i18n.js";

export class EngineIds {
  static PATH = "/api/engine-ids";
  /** How long the list, once it is read, waits for what stands beside it, in ms. An answer that comes as fast as the list's own is drawn with it; the table does not
   *  stand empty for a slower one. */
  static TOGETHER = 300;

  /** `call`: the page's api (path, {method, body}); `admin`: whether the person may write; `paint`: the block drawn anew; `beside`: read with
   *  every read of the list, what stands in the block beside it (the strip over the table, #760). It says its own failures. `clock`: whose timers. */
  constructor({ call, admin = () => false, paint = () => {}, beside = () => {}, clock = globalThis } = {}) {
    Object.assign(this, { call, admin, paint, beside, clock });
    this.reads = 0;
    this.state = "asking"; this.rows = []; this.error = ""; this.refused = null; this.busy = ""; this.folded = false;
    // The rows opened, by the row and not by its number: a number freed is given to another row (#708).
    this.expanded = new Set();
    this.query = "";
  }

  /** Whether the list was read. */
  get known() { return this.state === "read"; }

  /** The list read. Two readings may be on their way at once (a write's, the page's): only the last one asked is kept, so an older answer
   *  never overwrites a newer. */
  async load() {
    const mine = ++this.reads, beside = Promise.resolve(this.beside());
    let drawn = false;
    void beside.then(() => { if (drawn) this.paint(); });
    try {
      const answer = await this.call(EngineIds.PATH);
      if (!Array.isArray(answer?.engineIds)) throw new Error("engine ids: the answer has no list");
      await Promise.race([beside, new Promise((done) => { this.clock.setTimeout(done, EngineIds.TOGETHER); })]);
      if (mine !== this.reads) return;
      this.rows = answer.engineIds; this.state = "read"; this.error = "";
    } catch (error) {
      if (mine !== this.reads) return;
      this.fail(errorWords(error));
    }
    drawn = true; this.paint();
  }

  /** The list, or what its rows are called by, was not read, and `words` say why. */
  fail(words) {
    if (!this.known) this.state = "failed";
    this.error = words;
  }

  row(number) { return this.rows.find((row) => row.number === number) || null; }

  /** How many commands an agent offered on row `row` wait for a person's choice (#714): an offer of no command is none, and an offer a
   *  person took or declined waits no more. */
  static offered(row) {
    return (Array.isArray(row?.commandOffers) ? row.commandOffers : []).filter((offer) => offer?.state === "waiting" && offer.command).length;
  }

  toggleFold() { this.folded = !this.folded; this.paint(); }

  isOpen(row) { return this.expanded.has(row.rowId); }

  /** Row `number` opened, or shut again. The others stay as they are. */
  toggle(number) {
    const { rowId } = this.row(number);
    if (!this.expanded.delete(rowId)) this.expanded.add(rowId);
    this.paint();
  }

  /** The rows that `query` finds, and no others, stand in the table. */
  find(query) { this.query = query; this.paint(); }

  /** Read one adapter file's UTF-8 content from the controller (`GET /api/engine-ids/adapter/file`). */
  adapterFile(number, name, rev = null) {
    const query = new URLSearchParams({ number, name });
    if (rev !== null && rev !== undefined) query.set("rev", String(rev));
    return this.call(`${EngineIds.PATH}/adapter/file?${query.toString()}`);
  }

  /** What a write would move, written nowhere (POST /api/engine-ids/preview); the answer, or a refusal thrown. */
  preview(body) { return this.call(`${EngineIds.PATH}/preview`, { method: "POST", body }); }

  /** A write: the list read again after it, done or not. Returns `{done, error, answer}`: the refusal as it came (AliasRefusal says it), never thrown. With
   *  `show` the block keeps it (`refused`) and says it itself, for a write no window asked (the order); a window says its own. */
  async write(path, body, { show = false } = {}) {
    if (this.busy) return { done: false, error: null, answer: null };
    this.busy = path; this.refused = null; this.paint();
    try {
      const answer = await this.call(`${EngineIds.PATH}/${path}`, { method: "POST", body });
      this.busy = "";
      await this.load();
      return { done: true, error: null, answer };
    } catch (error) {
      this.busy = ""; this.refused = show ? error : null; this.paint();
      // The list as it is now stands under the refusal: it may have changed meanwhile, and a write nobody answered may have been done.
      const read = this.load();
      if (show) await read;
      return { done: false, error, answer: null };
    }
  }

  /** The numbers of the rows with `number` moved before `before` (null: to the end). */
  order(number, before) {
    const rest = this.rows.map((row) => row.number).filter((one) => one !== number);
    const at = before === null ? rest.length : rest.indexOf(before);
    rest.splice(at < 0 ? rest.length : at, 0, number);
    return rest;
  }

  /** Row `number` dragged before row `before` (null: to the end). The order is the controller's: the list is read again from it. */
  move(number, before) {
    if (!this.admin() || number === before) return false;
    return this.write("order", { order: this.order(number, before) }, { show: true });
  }
}
