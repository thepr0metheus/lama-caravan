// What the strip over the engine IDs of /engines stands on (issue #760): what GET /api/engine-moves said last of each engine (EngineAges), and the writes of
// /api/engine-moves/* — the builds of an engine moved to another engine ID and put back, a line put away, old versions deleted. The opened rows of the table say
// by it what stands on each version, to a viewer too. It is read together with the list of IDs (EngineIds `beside`), so the strip comes with the table; and while
// something goes on by itself — a version is deleted, a moved build has not started yet — it is read again on a beat of its own.
import { EngineAges } from "./engine-ages.js";
import { PressAnswer } from "./press-answer.js";
import { isConflict } from "./utils.js";

export class EngineMoves {
  static PATH = "/api/engine-moves";
  /** How soon it is looked at again: while a version is deleted, and while a moved build waits for its start or the last look brought no answer. */
  static BEAT = { goes: 2000, waits: 15000 };
  /** How long a look waits for its answer, in ms. */
  static PATIENCE = 15000;

  /** `call`: the page's api; `admin`: whether the person may write; `paint`: the page drawn anew; `changed`: called when what else the page
   *  shows — the list of IDs, the installed versions — is another by now; `away`: whether nobody looks at the page; `clock`: whose timers. */
  constructor({ call, admin = () => false, paint = () => {}, changed = () => {}, away = () => false, clock = globalThis }) {
    Object.assign(this, { call, admin, paint, changed, away, clock });
    // `timer`: the end of the patience of the look that is on its way (`asking`), or the next look. There is one of the two at a time.
    this.reads = 0; this.asking = null; this.timer = 0; this.busy = false;
    this.engines = []; this.error = null; this.known = false;
    // What the last press on an engine's line was answered with (PressAnswer), till the next one.
    this.answers = new Map();
  }

  /** Whether nothing is known yet: neither the first answer nor a refusal of it has come. */
  get coming() { return !this.known && !this.error; }

  of(engine) { return this.engines.find((one) => one.engine === engine) || null; }

  /** Whatever was asked before is old from now on: a look on its way is let go, and its connection with it. */
  outdate() { this.asking?.abort(); return ++this.reads; }

  /** The answer read. It never throws: the list of IDs does not wait for the strip. What was read before stays, and `error` says that it is old. An answer that never
   *  comes is a refusal once the patience is over: the strip said «reading» till the page was opened anew (#772). */
  async read() {
    const mine = this.outdate(), asking = this.asking = new AbortController();
    this.clock.clearTimeout(this.timer);
    this.timer = this.clock.setTimeout(() => asking.abort(EngineMoves.late()), EngineMoves.PATIENCE);
    try {
      const answer = await this.call(EngineMoves.PATH, { signal: asking.signal });
      if (mine === this.reads) this.take(answer);
    } catch (error) {
      if (mine === this.reads) this.error = error;
    }
    if (mine === this.reads) this.wait();
  }

  take(answer) {
    if (!Array.isArray(answer?.engines)) throw new Error("engine moves: the answer names no engines");
    this.engines = answer.engines.map((said) => new EngineAges(said)); this.error = null; this.known = true;
  }

  /** The look nobody answered in time, as a refusal the page knows the words of. */
  static late() {
    const seconds = EngineMoves.PATIENCE / 1000;
    return Object.assign(new Error(`the caravan did not answer in ${seconds} seconds`), { data: { key: "engineMovesLate", params: { seconds } } });
  }

  /** The next look, where something goes on by itself, or where the last one brought no answer. */
  wait() {
    this.clock.clearTimeout(this.timer);
    const waits = (one) => one.restarts.length || one.moved?.builds.some((build) => build.state === "waits");
    const pace = this.engines.some((one) => one.going || one.restarting) ? "goes" : this.error || this.engines.some(waits) ? "waits" : "";
    this.timer = pace ? this.clock.setTimeout(() => this.look(), EngineMoves.BEAT[pace]) : 0;
  }

  async look() {
    if (this.away()) this.wait(); else await this.renew();
  }

  /** Read again and drawn. Where what the table says is another by now — the builds of an engine ID, the ID itself, a version on a machine —, by another
   *  person's hand too, the table and the installed versions are read as well: the page says one thing. */
  async renew() {
    const listed = () => JSON.stringify(this.engines.map((one) => one.versions.map(({ version, ids, folders, builds }) => [version, ids, folders.map((folder) => [folder.hostId, folder.state]),
      builds.map((build) => build.number)])));
    const was = listed();
    await this.read();
    if (listed() !== was) await this.changed(); else this.paint();
  }

  /** What the engine's builds would lose on `to`; written nowhere. A refusal is thrown. */
  preview(engine, to) { return this.call(`${EngineMoves.PATH}/preview`, { method: "POST", body: { engine, to } }); }

  /** A write; its answer is what the strip says from now on. `{done, error, answer}`: a refusal is returned, and never thrown. */
  async write(engine, act, body) {
    if (this.busy) return { done: false, error: null, answer: null };
    this.busy = true;
    for (const said of [engine, ""]) this.answers.delete(said);
    this.paint();
    let answer = null, error = null;
    try {
      answer = await this.call(`${EngineMoves.PATH}/${act}`, { method: "POST", body });
      // What was asked before the write is older than its answer, whenever it comes.
      this.outdate();
      this.take(answer);
    } catch (refusal) { error = refusal; }
    this.busy = false;
    if (error) { this.paint(); return { done: false, error, answer: null }; }
    this.wait(); this.paint();
    // The lists are read again behind the answer: a window closes when the write is done, and not when the table is drawn.
    void this.changed();
    return { done: true, error: null, answer };
  }

  /** The same for a press on the line of `engine`, which says a refusal itself; where the line was another by then, it is read again. */
  async press(engine, act, body) {
    const { done, error, answer } = await this.write(engine, act, body);
    if (answer?.skipped?.length) { this.answers.set(engine, new PressAnswer({ skipped: answer.skipped }).settle(this.of(engine))); this.paint(); }
    if (error) await this.refuse(engine, error);
    return done;
  }

  /** `error` said by the line of `engine`: no window is open to say it. */
  async refuse(engine, error) {
    const answer = new PressAnswer({ error });
    this.answers.set(engine, answer); this.paint();
    if (isConflict(error)) await this.renew();
    answer.settle(this.of(engine));
  }

  /** Builds `cells` of the last move put back where they stood. */
  back(engine, cells) { return this.press(engine, "back", { engine, at: this.of(engine).last.at, cells }); }

  /** What came of a move and of a deletion put away: the person has seen it. */
  close(engine) { return this.press(engine, "strip", { engine, close: this.of(engine).stamp }); }

  /** An offer put away till a newer version comes than the one it speaks of. */
  hide(engine) { return this.press(engine, "strip", { engine, hide: this.of(engine).newest.version }); }

  showHidden() { return this.press("", "strip", { hide: null }); }

  /** The versions `names` of the engine deleted, each with the engine IDs the page shows on it. */
  static removal(engine, ages, names) {
    const versions = names.map((name) => ages.of(name)).filter(Boolean);
    return { engine, versions: versions.map(({ version, ids }) => ({ version, rowIds: ids.map((id) => id.rowId) })) };
  }

  /** Those the last deletion left tried again. One that is gone meanwhile leaves nothing to try: the line is put away. */
  retry(engine) {
    const ages = this.of(engine), body = EngineMoves.removal(engine, ages, ages.stuck.map((one) => one.version));
    return body.versions.length ? this.press(engine, "remove", body) : this.close(engine);
  }
}
