// A made-up caravan for the pins of the strip over the engine IDs of /engines (issue #760): the engines of a real one by their shape — how many builds stand
// on which version, which folders are there and how big —, their builds under made-up names, and a controller that answers as the real one does
// (rust/crates/admin/src/fleet/engine_moves/told.rs, frozen by its own tests). It keeps what was moved and removed, so the pins press what the page drew and
// look at the next answer. test_js_engine_moves.py runs it in Node, test_js_engine_moves_chrome.py in a real browser.

/** A version: the engine IDs on it, `[number, commands, more]`, and its folder in bytes, 0 for none. `beside` in `more`: folders said as they are, of another
 *  machine or of a size nobody said. */
const version = (name, ids, bytes, more = {}) => ({ version: name, bytes, state: "installed",
  ids: ids.map(([number, commands = 6, said = {}]) => ({ number, rowId: `r-${number}`, commands, name: null, offers: 0, refusal: null, ...said })), ...more });

/** Builds `names` on engine ID `on`; `run` says which of them run, from the version they stand on. */
const builds = (on, names, { run = [], prefix = "c" } = {}) => names.map((name, at) => ({ cellId: `${prefix}${on.slice(1).padStart(2, "0")}${at}a`, name, on, run: run.includes(name) }));

const NUMBERED = (word, count) => Array.from({ length: count }, (_, at) => `${word}-${String(at + 1).padStart(2, "0")}`);

/** The engines of the table's own pins (step 3 of #760), in the order of the table: each kind of row there is. `facts`: what the catalogue says of an engine
 *  besides its name, `false` for one it has no entry of; `bare`: engine IDs of no version; `cell`: it stands beside the cells of a machine, whose scout reports its
 *  `server`. Engine IDs under the name "" are of no engine: commands alone. */
export const ROWS = () => ({
  basalt: { name: "Basalt", facts: { icon: "🪨", license: "Apache-2.0", jobs: ["chat"], note: "Main engine of the day.\nTakes the whole card." },
            versions: [version("0.10.0", [["E21", 6, { name: "main" }]], 371872202), version("0.8.0", [["E33", 1]], 364250841)], builds: [...builds("E33", ["north-7b"], { run: ["north-7b"] }), ...builds("E21", ["ember-30b"])] },
  strata: { name: "Strata", facts: { license: "MIT", jobs: ["chat"], note: `${"One long line of the note, in which the word stands far from its beginning and is found there: ".repeat(2)}the quiet harbour at night.` },
            versions: [version("v0.2.28", [["E7", 5]], 1932325976), version("v0.2.33", [["E32", 5]], 0)], builds: [] },
  "strata-ds": { name: "Strata · DS", facts: { jobs: ["chat"] }, versions: [version("v0.2.13.1", [["E8", 4]], 961019904)], builds: [] },
  whisper: { name: "whisper.cpp", facts: { jobs: ["asr"], noteKey: "vllmOffline" }, versions: [version("1.8.2", [["E12", 0, { byPackage: true }]], 88080384)], builds: builds("E12", ["ear-small"]) },
  poly: { name: "Poly", facts: false, versions: [version("v0.2.20", [["E28", 3, { weightFormats: ["poly"], launch: { command: "{home}/run.sh --model {model} --port {port} {commands}", health: "/ready",
            adapter: { current: 3, ready: true, reviewedAt: 1766052000, files: [{ name: "adapter.py", size: 2048 }], revisions: [{ rev: 3, createdAt: 1766050000, reviewed: true, files: [{ name: "adapter.py" }] }, { rev: 2, createdAt: 1765900000, reviewed: true, files: [{ name: "older.py" }] }] } } }]], 1252523010)], builds: [] },
  ollama: { name: "Ollama", facts: { jobs: [] }, cell: true, bare: [["E26", 0]], versions: [], builds: [],
            server: { kind: "ollama", label: "Ollama", port: 11434, state: "ok", version: "0.12.1", listen: "loopback", ramBytes: 2 * 1024 ** 3, controls: ["stop", "unload", "delete"],
              models: [{ name: "north:8b", loaded: true, vramBytes: 6 * 1024 ** 3 }, { name: "ember:4b", loaded: false, fileBytes: 3 * 1024 ** 3 }] } },
  command: { name: "Own command", facts: { jobs: [], added: false }, bare: [["E25", 0]], versions: [], builds: [] },
});

/** The engines, in the order the controller names them. The versions stand in no order: the page compares them. `registry` of one: what its row in the registry
 *  says besides its id. */
export const ENGINES = () => ({
  basalt: { name: "Basalt", versions: [version("0.10.0", [["E21"]], 371872202), version("0.6.0", [["E22"]], 304998969), version("0.8.0", [["E33"]], 364250841)],
            builds: [...builds("E33", ["north-7b", "harbor-12b", "harbor-12b"], { run: ["north-7b", "harbor-12b"] }), ...builds("E21", ["ember-30b", "delta-4b"])] },
  "ik-llama-cpp": { name: "ik_llama.cpp",
            versions: [version("2026-12-22-1a2b3c4", [["E29", 31]], 2304293458), version("2026-12-23-5d6e7f8", [["E35", 34]], 2268041950), version("t0002", [["E30", 2]], 1157680056)],
            builds: [...builds("E30", ["quartz-9b"]), ...builds("E29", ["quartz-20b"]), ...builds("E35", ["quartz-31b", "quartz-70b"])] },
  "llama-server": { name: "llama.cpp", versions: [version("v1.1.0", [["E2", 77]], 0), version("v1.1.1", [["E3", 77]], 669486103)], builds: builds("E3", NUMBERED("gale", 44)) },
  prism: { name: "PrismML", versions: [version("prism-b10743-adfffbe", [["E4", 71]], 0), version("prism-b12232-f702476", [["E5", 71]], 290352540)], builds: builds("E5", ["cobalt-1b", "cobalt-4b"]) },
  strata: { name: "Strata", versions: [version("v0.2.19", [["E6", 5]], 0), version("v0.2.24", [], 881013124), version("v0.2.28", [["E7", 5]], 1932325976), version("v0.2.33", [["E32", 5]], 1913022438)],
            builds: builds("E32", ["mesa-120b"]) },
  transcribe: { name: "transcribe.cpp", versions: [version("b6a6aca", [["E13", 0]], 252302065), version("v0.5.2", [], 323300699)], builds: builds("E13", ["ear-small", "ear-large"]) },
  unsloth: { name: "Unsloth", versions: [version("b13559-mix-79559e3", [["E31", 72, { offers: 3 }]], 472315660)], builds: builds("E31", ["dune-8b"]) },
  polystrata: { name: "PolyStrata", versions: [version("v0.2.20-poly.15", [["E34", 5]], 1252523010)], builds: [] },
});

export class MadeUpCaravan {
  static HOST = { hostId: "alpha", name: "alpha-pc" };

  /** `role`: who looks; `engines`: a caravan of one's own. */
  constructor({ role = "admin", engines = ENGINES() } = {}) {
    Object.assign(this, { role, engines, calls: [], refuse: {}, lost: {}, woken: {}, same: {}, refused: {}, stuck: {}, bareLines: [], grouped: [], nowhere: [], silent: [], others: [], cells: [], beside: [], order: [], offered: [], warned: [], cut: [], next: 60, now: 1766484240 });
    for (const one of Object.values(this.engines)) {
      Object.assign(one, { last: null, removal: null, hidden: null, stamp: 0, going: "" });
      // `began`: the version its last run began on, `proved`: the one its last run that got ready began on; null where none was heard.
      for (const build of one.builds) { const on = build.run ? this.on(one, build.on).version : null; Object.assign(build, { began: on, proved: on }); }
    }
  }

  /** The version engine ID `number` stands on. */
  on(one, number) { return one.versions.find((each) => each.ids.some((id) => id.number === number)); }
  id(one, number) { return one.versions.flatMap((each) => each.ids).find((id) => id.number === number); }
  build(engine, name) { return this.engines[engine].builds.find((one) => one.name === name || one.cellId === name); }

  // ── what a caravan does by itself
  /** Its builds started again: each is ready on the version it stands on now, but `fell`. */
  start(engine, { fell = [], only = null } = {}) {
    const one = this.engines[engine];
    for (const moved of one.last?.builds || []) {
      const build = one.builds.find((each) => each.cellId === moved.cellId);
      if (!build || (only && !only.includes(build.name))) continue;
      const { version: began } = this.on(one, build.on);
      if (fell.includes(build.name)) { Object.assign(moved, { state: "failed", why: { error: "exit 1" } }); Object.assign(build, { run: false, began }); continue; }
      moved.state = "started";
      Object.assign(build, { run: true, began, proved: began });
    }
  }
  /** The version that goes is gone, with its engine IDs; the next one's turn. `why`: its machine refused. */
  removed(engine, why = null) {
    const one = this.engines[engine], turn = one.removal.left.find((left) => !left.why);
    if (why) turn.why = why;
    else {
      one.versions = one.versions.filter((each) => each.version !== turn.version);
      one.removal.left = one.removal.left.filter((left) => left !== turn);
      one.removal.done.push({ version: turn.version, bytes: turn.bytes });
    }
    one.going = one.removal.left.find((left) => !left.why)?.version || "";
    one.stamp++;
  }
  /** A version an agent installed, the newest one. */
  arrives(engine, name, id, bytes, more = {}) { this.engines[engine].versions.push(version(name, [id], bytes, more)); }

  // ── what it answers
  said(build) { return { cellId: build.cellId, name: build.name, hostId: MadeUpCaravan.HOST.hostId, running: build.run }; }

  movesOf(engine, one) {
    const { hostId, name } = MadeUpCaravan.HOST, stands = (build, each) => each.ids.some((id) => id.number === build.on);
    const waits = (build, each) => (one.last?.builds || []).some((moved) => moved.cellId === build.cellId && moved.from.version === each.version && ["waits", "failed"].includes(moved.state));
    const was = (build, each) => [build.began, build.proved].includes(each.version) || waits(build, each);
    const versions = one.versions.map((each) => {
      const away = one.builds.filter((build) => !stands(build, each));
      return { version: each.version, ids: each.ids.map(({ number, rowId, name: called, offers, refusal }) => ({ number, rowId, name: called, offers, refusal })),
               folders: [...(each.bytes ? [{ hostId, name, online: !this.silent.includes(hostId), state: each.state, bytes: each.bytes }] : []), ...(each.beside || [])],
               builds: one.builds.filter((build) => stands(build, each)).map((build) => ({ ...this.said(build), number: build.on })),
               runs: away.filter((build) => build.run && build.began === each.version).map((build) => this.said(build)), named: each.named || [],
               left: away.filter((build) => !(build.run && build.began === each.version) && was(build, each)).map((build) => this.said(build)) };
    });
    const last = one.last && { ...one.last, builds: one.last.builds.map((moved) => this.lastOf(engine, one, moved)) };
    const removal = one.removal && { at: one.removal.at, done: one.removal.done, left: one.removal.left.map((left) => ({ ...left,
      state: left.why ? "refused" : !one.going ? "stopped" : one.going === left.version ? "now" : "waits" })) };
    return { engine, versions, last, removal, hidden: one.hidden, stamp: one.stamp };
  }
  lastOf(engine, one, moved) {
    const build = one.builds.find((each) => each.cellId === moved.cellId), state = !build ? "gone" : build.on !== one.last.to.number ? "elsewhere" : moved.state;
    const stays = this.stays(engine, one, moved, state), away = state === "gone" || state === "elsewhere";
    return { cellId: moved.cellId, name: build?.name ?? moved.name, from: moved.from, state, why: state === "failed" ? moved.why : null, back: !stays, held: away ? null : stays };
  }
  /** Why a build of the last move cannot go back, null for one that can: one rule for what the strip promises and for what a press on it is answered with.
   *  `stuck[cellId]`: a setting of it that its old engine ID takes no more. */
  stays(engine, one, { cellId, from }, state) {
    if (state === "gone") return { error: `${cellId} is deleted`, key: "engineMoveBuildGone", params: { cell: cellId } };
    if (state === "elsewhere") return { error: `${cellId} was put on another engine ID since`, key: "engineMoveBuildElsewhere", params: { cell: cellId } };
    if (!this.id(one, from.number)) return { error: `the engine ID of ${from.version} is gone`, key: "engineMoveIdGone", params: { engine, version: from.version } };
    return this.stuck[cellId] || null;
  }

  /** An engine of no version, folder or record is not named. */
  state() { return { ok: true, engines: Object.entries(this.engines).filter(([, one]) => one.versions.length || one.last || one.removal || one.hidden).map(([engine, one]) => this.movesOf(engine, one)) }; }

  /** The machines that run assemblies and have no folder of `engine`'s `version`: none for no version. */
  lacking(engine, version) {
    if (!version) return [];
    const here = this.engines[engine].versions.some((each) => each.version === version && each.bytes);
    return [...(here ? [] : [MadeUpCaravan.HOST]), ...(this.others || []).filter(({ cells, installed }) => cells && !(installed || []).some((each) => each.engine === engine && each.version === version))
      .map(({ hostId, name }) => ({ hostId, name }))];
  }

  ids() {
    const row = (engine, one, id, each) => ({ number: id.number, rowId: id.rowId ?? `r-${id.number}`, name: id.name ?? null, engine: engine || null, launch: id.launch, weightFormats: id.weightFormats,
      version: !each ? { kind: "none" } : id.byPackage ? { kind: "package" } : { kind: "exact", value: each.version }, resolvedVersion: each?.version ?? null, commands: id.commands,
      assemblies: one.builds.filter((build) => build.on === id.number).length,
      commandOffers: Array.from({ length: id.offers || 0 }, (_, at) => ({ state: "waiting", command: { words: [`--${at}`] } })), missingMachines: this.lacking(engine, each?.version) });
    const rows = Object.entries(this.engines).flatMap(([engine, one]) => [...one.versions.flatMap((each) => each.ids.map((id) => row(engine, one, id, each))),
      ...(one.bare || []).map(([number, commands, said]) => row(engine, one, { number, commands, ...said }))]);
    const place = (one) => { const at = this.order.indexOf(one.number); return at < 0 ? rows.length : at; };
    return { ok: true, engineIds: rows.sort((a, b) => place(a) - place(b)) };
  }

  /** An engine's row of the catalogue; none for an engine it has no entry of. */
  entry(id, one) {
    return one.facts === false ? [] : [{ id, name: one.name, registered: true, package: one.cell ? null : "catalog", added: { from: "catalog" }, version: one.versions[0]?.version ?? null, jobs: [],
      note: null, noteKey: null, license: null, icon: null, ...one.facts }];
  }
  catalog() { return { ok: true, engines: Object.entries(this.engines).flatMap(([id, one]) => this.entry(id, one)) }; }

  /** The board's picture, as far as the servers beside the cells go. `cells`: the builds of the machine, `beside`: other machines. */
  picture() {
    const { hostId: id, name } = MadeUpCaravan.HOST;
    return { nodes: [{ id, name, gpus: [], servers: this.cells, engines: Object.values(this.engines).flatMap((one) => one.server || []) }, ...this.beside] };
  }
  /** The server of an engine started or stopped. */
  serve({ kind }, state) {
    Object.assign(this.engines[kind].server, state === "ok" ? { state, controls: ["stop", "unload", "delete"] } : { state, controls: ["start"], ramBytes: null, models: [] });
    return { ok: true, topology: this.picture() };
  }
  /** A model its server lets go of, or deletes. */
  let_go({ kind, model }, gone = false) {
    const { server } = this.engines[kind];
    server.models = server.models.filter((one) => !gone || one.name !== model).map((one) => (one.name === model ? { name: model, loaded: false } : one));
    return { ok: true, topology: this.picture() };
  }

  // ── the writes of the table and of an opened row
  /** What is said of engine `id` — a name, a note, an icon — written, and what is not said kept (engine_catalog.rs). The answer is the whole catalogue. */
  describe({ id, name, ...said }) {
    const one = this.engines[id];
    Object.assign(one, { name: name ?? one.name, facts: { ...(one.facts || { registered: false, package: null }), ...said } });
    return this.catalog();
  }
  add({ engine }) { const one = this.engines[engine]; one.facts = { ...one.facts, added: { from: "catalog" } }; return { ok: true, engine, added: one.facts.added }; }
  /** What engine ID `number` has, and which machines lack the version it would stand on. `offered`: the rows of what its agent offers; `warned`: what the caravan warns of in
   *  the endings of its weights. */
  asked({ number = null, engine, version }) {
    const was = this.ids().engineIds.find((row) => row.number === number), id = engine ?? was?.engine ?? null, one = this.engines[id], rule = version ?? was?.version ?? { kind: "none" };
    const resolved = { exact: rule.value, package: one?.versions[0]?.version }[rule.kind] ?? null;
    return { ok: true, number: was ? number : null, name: was?.name ?? null, engine: id, version: rule, resolvedVersion: resolved, engineChanged: !!was && was.engine !== id, warning: null,
      assemblies: (was ? this.engines[was.engine].builds : []).filter((build) => build.on === number).map(({ cellId, name }) => ({ cellId, hostId: MadeUpCaravan.HOST.hostId, name })),
      commands: Array.from({ length: was?.commands || 0 }, (_, at) => ({ id: `u-${at}`, name: `alias-${at}` })), missingMachines: this.lacking(id, resolved) };
  }
  /** A new engine ID — on the version the engine's package pins, or on none —, or the name and the launch of one that is there. */
  put({ number: known, engine, name, launch, weightFormats, rowId: key }) {
    const id = known && Object.values(this.engines).map((one) => this.id(one, known)).find(Boolean);
    if (id) { Object.assign(id, { ...(name !== undefined && { name }), ...(launch && { launch: { ...id.launch, ...launch } }), ...(weightFormats && { weightFormats }) }); return { ...this.ids(), engineId: id, warnings: this.warned }; }
    // The same request again, by the key of its row: the row is made.
    const made = Object.values(this.engines).flatMap((one) => one.versions.flatMap((each) => each.ids)).find((each) => each.rowId === key);
    if (made) return { ...this.ids(), engineId: made };
    const one = this.engines[engine], number = `E${++this.next}`, rowId = key ?? `r-new-${number}`;
    if (one.versions.length) one.versions[0].ids.push({ number, rowId, commands: 0, name: name ?? null, offers: 0, refusal: null }); else (one.bare ??= []).push([number, 0, { rowId, name: name ?? null }]);
    return { ...this.ids(), engineId: { number, rowId } };
  }
  /** The adapter of an engine ID: `files` its next revision, `rev` in force again, or the one in force marked as read. */
  adapt({ number, files, rev }, read = false) {
    const id = Object.values(this.engines).map((one) => this.id(one, number)).find(Boolean), adapter = id.launch.adapter ??= { revisions: [] };
    if (files && !read) { rev = 1 + Math.max(0, ...adapter.revisions.map((one) => one.rev)); adapter.revisions.unshift({ rev, createdAt: 1766060000, reviewed: false, files: files.map(({ name }) => ({ name })) }); }
    const one = adapter.revisions.find((each) => each.rev === rev);
    if (read) one.reviewed = true;
    Object.assign(adapter, { current: rev, ready: one.reviewed, files: one.files });
    return { ...this.ids(), engineId: id };
  }
  /** The commands an agent offered for engine ID `number`, taken or declined: none waits any more. */
  settled({ number }) {
    Object.values(this.engines).map((one) => this.id(one, number)).find(Boolean).offers = 0;
    return this.ids();
  }
  gone({ number }) {
    for (const one of Object.values(this.engines)) {
      for (const each of one.versions) each.ids = each.ids.filter((id) => id.number !== number);
      one.versions = one.versions.filter((each) => each.ids.length || each.bytes); one.bare = one.bare?.filter(([bare]) => bare !== number);
    }
    return this.ids();
  }

  /** Where its on-demand group puts a build after the move: on GPU 1, or nowhere for one whose settings name another card and that the group never started. */
  cardOf(name) {
    if (!this.grouped.includes(name) && !this.nowhere.includes(name)) return null;
    const said = { by: "settings", fixed: "its last run was not measured as it stands", fixedReason: "unmeasured", needMiB: null };
    return this.nowhere.includes(name) ? { ...said, takes: [], refused: [{ card: 1, reason: "settings", setCard: 0 }], words: `${name} runs on GPU 0 by its settings` } : { ...said, takes: [1], refused: [], words: null };
  }

  preview({ engine, to }) {
    const one = this.engines[engine], builds = one.builds.filter((build) => this.on(one, build.on).version !== to.version).map((build) => ({
      cellId: build.cellId, hostId: MadeUpCaravan.HOST.hostId, name: build.name, from: { number: build.on, rowId: `r-${build.on}`, version: this.on(one, build.on).version }, running: build.run, silent: build.silent || null, starts: !!build.fell,
      cardFit: this.cardOf(build.name), lost: this.lost[build.name] || [], woken: this.woken[build.name] || [], same: this.same[build.name] || null, refused: this.refused[build.name] || null }));
    // `bareLines`: the engine IDs whose own start line writes no setting.
    return { ok: true, engine, to, takesSettings: !this.bareLines.includes(to.number), builds };
  }

  move({ engine, to, newest, builds: asked }) {
    const one = this.engines[engine];
    const moved = asked.map(({ cellId }) => { const build = one.builds.find((each) => each.cellId === cellId);
      const from = { number: build.on, rowId: `r-${build.on}`, version: this.on(one, build.on).version };
      build.on = to.number; return { cellId, name: build.name, from, state: "waits", why: null }; });
    // Moved to the same engine ID before: one move made in steps.
    const before = one.last?.to.rowId === to.rowId ? one.last.builds.filter((each) => !moved.some((build) => build.cellId === each.cellId)) : [];
    Object.assign(one, { last: { at: ++this.now, to, newest, builds: [...before, ...moved] }, removal: null, stamp: one.stamp + 1 });
    return this.state();
  }
  back({ engine, cells }) {
    const one = this.engines[engine], returned = [], skipped = [];
    for (const moved of [...one.last.builds]) {
      if (cells && !cells.includes(moved.cellId)) continue;
      const why = this.stays(engine, one, moved, this.lastOf(engine, one, moved).state);
      if (why) { skipped.push({ cellId: moved.cellId, name: moved.name, why }); continue; }
      one.builds.find((build) => build.cellId === moved.cellId).on = moved.from.number;
      one.last.builds = one.last.builds.filter((each) => each !== moved);
      returned.push(moved.cellId);
    }
    if (!one.last.builds.length) one.last = null;
    one.stamp++;
    return { ...this.state(), returned, skipped };
  }
  strip({ engine, hide, close }) {
    if (hide === null) for (const one of Object.values(this.engines)) one.hidden = null;
    else if (hide) Object.assign(this.engines[engine], { hidden: hide, removal: null });
    else if (close !== undefined) Object.assign(this.engines[engine], { last: null, removal: null });
    return this.state();
  }
  remove({ engine, versions }) {
    const one = this.engines[engine], bytes = (name) => one.versions.find((each) => each.version === name)?.bytes || 0;
    one.removal = { at: ++this.now, done: one.removal?.done || [], left: versions.map((each) => ({ version: each.version, bytes: bytes(each.version), why: null })) };
    Object.assign(one, { going: versions[0].version, stamp: one.stamp + 1 });
    return this.state();
  }

  /** The page's `api`: what is asked is kept, and `refuse[path]` is thrown as the page's own `api` throws a refusal. `status: 0` — the caravan is not reached at all, as
   *  the browser says it; 502 — a gateway answers instead of the caravan; a path of `cut` — what was asked is done, and its answer is lost on the way back. */
  get call() {
    return async (path, { method = "GET", body } = {}) => {
      this.calls.push([method, path, body && JSON.parse(JSON.stringify(body))]);
      const refusal = this.refuse[path];
      if (refusal?.status === 0) throw new TypeError(refusal.error);
      if (refusal) throw Object.assign(new Error(refusal.error), { status: refusal.status ?? 409, data: refusal.status === 502 ? null : refusal });
      const said = JSON.parse(JSON.stringify(this.answer(path.split("?")[0], body)));
      if (this.cut.includes(path)) throw new TypeError("Failed to fetch");
      return said;
    };
  }
  answer(path, body) {
    const said = {
      "/api/auth/me": () => ({ enabled: true, authenticated: true, role: this.role, user: "keeper" }),
      "/api/engine-catalog": () => this.catalog(), "/api/engine-catalog/put": () => this.describe(body), "/api/engines/add": () => this.add(body),
      "/api/engine-ids/put": () => this.put(body), "/api/engine-ids/remove": () => this.gone(body), "/api/engine-ids/order": () => { this.order = body.order; return this.ids(); },
      "/api/engine-ids/preview": () => this.asked(body), "/api/engine-ids/install-brief": () => { const linkFits = body.link.startsWith("https://github.com/"); return { ok: true, linkFits, text: linkFits ? "Install it." : "" }; },
      "/api/engine-ids/adapter/file": () => ({ ok: true, content: "#!/bin/sh", executable: true }),
      "/api/state": () => ({ runners: Object.entries(this.engines).map(([id, one]) => ({ id, engineCell: !!one.cell, ...one.registry })), config: {}, artifacts: [], models: [], paths: {} }),
      "/api/engines/installed": () => ({ ok: true, machines: this.others && [{ ...MadeUpCaravan.HOST, online: true, cells: true, scoutVersion: "2.86.0", uses: {},
        installed: Object.entries(this.engines).flatMap(([engine, one]) => one.versions.filter((each) => each.bytes).map((each) => ({ engine, version: each.version, state: each.state, sizeBytes: each.bytes,
          source: each.source, error: each.error }))) }, ...this.others] }),
      "/api/engine-ids": () => this.ids(), "/api/engine-moves": () => this.state(), "/api/weight-endings": () => ({ ok: true, endings: [], warnings: [], formats: [], changed: null }),
      "/api/engine-moves/preview": () => this.preview(body), "/api/engine-moves/move": () => this.move(body), "/api/engine-moves/back": () => this.back(body),
      "/api/engine-moves/strip": () => this.strip(body), "/api/engine-moves/remove": () => this.remove(body),
      "/api/engine-ids/commands/preview": () => ({ ok: true, digest: "d", rows: this.offered }), "/api/engine-ids/adapter/revert": () => this.adapt(body),
      "/api/engine-ids/commands/take": () => this.settled(body), "/api/engine-ids/offers/decline": () => this.settled(body),
      "/api/engine-ids/adapter/save": () => this.adapt(body), "/api/engine-ids/adapter/review": () => this.adapt(body, true),
      "/api/topology": () => this.picture(), "/api/engines/stop": () => this.serve(body, "stopped"), "/api/engines/start": () => this.serve(body, "ok"),
      "/api/engines/unload": () => this.let_go(body), "/api/engines/delete": () => this.let_go(body, true),
      "/api/engine-outputs/expose": () => ({ ok: true, topology: this.picture() }),
      "/api/topology/server-slot/add": () => { this.cells.push({ port: 0, phase: "stopped", slotConfig: { RUNNER: body.engine, ENGINE_MODEL: body.model } }); return { ok: true, cell: { id: "c-new" } }; },
    }[path];
    if (!said) throw new Error(`the made-up caravan has no ${path}`);
    return said();
  }
}
