// The copies of engine versions on the NAS (issue #225), as /engines reads them (GET /api/engines/copies) and acts on them: a copy saved —
// with the machine whose scout makes its snapshot and wheels, when it takes one —, checked again, taken away. One job at a time on the
// controller; while one runs its lines are followed (GET /api/engines/copies/status) and the copies read again when it ends.
//
// What is not known is said so: a reading that failed is its words, never «no copy»; a store that takes no copy says why; a copy whose
// pieces are not all there is broken, never drawn whole; the mark «the hash matches» is the last check's, with its moment.

export class EngineCopies {
  /** How often a running job is asked how far it is. */
  static FOLLOW_MS = 1500;
  /** How many of a job's last lines are kept to show. */
  static KEEP_LINES = 6;

  /** `call`: the controller (`api`); `changed`: the copies or the job moved, the page draws them again; `clock`: timers. */
  constructor({ call, changed = () => {}, clock = globalThis } = {}) {
    this.call = call; this.changed = changed; this.clock = clock;
    this.state = "asking"; this.error = ""; this.answer = null;
    this.lines = []; this.next = 0; this.timer = null; this.acting = ""; this.failure = "";
  }

  async load() {
    try {
      const answer = await this.call("/api/engines/copies");
      if (!answer?.store || !Array.isArray(answer?.copies)) throw new Error("no copies in the answer");
      this.answer = answer; this.state = "read"; this.error = "";
    } catch (error) {
      this.answer = null; this.state = "failed"; this.error = error.message;
    }
    if (this.job()?.running) this.follow();
  }

  /** The store: `{root, usable, refused, limitBytes, usedBytes, freeBytes}`; null while not read. */
  store() { return this.state === "read" ? this.answer.store : null; }

  /** The copy of `engine`'s `version`; null for none or while not read. */
  copyOf(engine, version) {
    return this.state === "read" ? this.answer.copies.find((copy) => copy.engine === engine && copy.version === version) || null : null;
  }

  /** The inventories that do not read, `{unreadable, why}` each: said, never left out. */
  unreadable() { return this.state === "read" ? this.answer.copies.filter((copy) => copy.unreadable) : []; }

  /** Engine `id`'s inventories that do not read, `{unreadable, why, version}` each, by the file the store keeps one to a version in
   *  (`versions/<engine>/<version>.json`): said where the engine's copy is drawn, never drawn as «no copy». */
  unreadableOf(id) {
    return this.unreadable().flatMap((copy) => {
      const [file, engine] = String(copy.unreadable).split(/[\\/]/).reverse();
      return engine === id ? [{ ...copy, version: String(file).replace(/\.json$/, "") }] : [];
    });
  }

  /** The copies of engine `id` kept at versions other than `version`, the one its package pins: an install takes none of them, and they
   *  take their room until they are deleted. None while not read. */
  othersOf(id, version) {
    return this.state === "read" ? this.answer.copies.filter((copy) => copy.engine === id && copy.version !== version) : [];
  }

  /** What engine `id` would be copied as: `{version, savable, machine, refused}`; null for none or while not read. */
  savable(id) { return this.state === "read" ? this.answer.savable?.[id] || null : null; }

  /** The job that runs or ran last; null before the first. */
  job() {
    const job = this.state === "read" ? this.answer.job : null;
    return job && job.kind ? job : null;
  }

  /** Whether the job of `tag` (`engine@version`) runs now. */
  running(tag) { return !!this.job()?.running && this.job().tag === tag; }

  /** A copy of `engine`'s `version` saved, with `host` making its snapshot and wheels when it takes one. */
  save(engine, version, host) {
    const body = host ? { engine, version, hostId: host } : { engine, version };
    return this.act("/api/engines/copies/save", body);
  }

  /** The copy of `engine`'s `version` checked again. */
  check(engine, version) { return this.act("/api/engines/copies/check", { engine, version }); }

  /** The copy of `engine`'s `version` taken away; the page asks first. */
  async remove(engine, version) {
    this.failure = "";
    try {
      await this.call("/api/engines/copies/delete", { method: "POST", body: { engine, version } });
    } catch (error) { this.failure = error.message; }
    await this.load();
    this.changed();
  }

  /** A job asked for: its first status taken, then followed; a refusal is said where the copy is drawn. */
  async act(path, body) {
    this.failure = ""; this.acting = `${body.engine}@${body.version}`;
    this.changed();
    try {
      const status = await this.call(path, { method: "POST", body });
      if (this.answer) this.answer.job = status;
      this.lines = []; this.next = 0;
      this.follow();
    } catch (error) { this.failure = error.message; }
    this.acting = "";
    this.changed();
  }

  /** The running job asked how far it is, again and again until it ends: its lines kept, then the copies read again. */
  follow() {
    if (this.timer !== null) return;
    this.timer = this.clock.setInterval(() => this.look(), EngineCopies.FOLLOW_MS);
  }

  async look() {
    try {
      const status = await this.call(`/api/engines/copies/status?since=${this.next}`);
      this.lines = [...this.lines, ...(Array.isArray(status?.lines) ? status.lines : [])].slice(-EngineCopies.KEEP_LINES);
      this.next = Number.isFinite(status?.next) ? status.next : this.next;
      if (this.answer) this.answer.job = status;
      if (!status?.running) {
        this.clock.clearInterval(this.timer); this.timer = null;
        await this.load();
      }
    } catch (error) { this.failure = error.message; }
    this.changed();
  }
}
