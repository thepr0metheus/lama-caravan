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

/** The engines, in the order the controller names them. The versions stand in no order: the page compares them. */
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
    Object.assign(this, { role, engines, calls: [], refuse: {}, lost: {}, same: {}, refused: {}, grouped: [], nowhere: [], silent: [], now: 1766484240 });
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
    const stays = state === "gone" || state === "elsewhere", gone = !this.id(one, moved.from.number);
    const held = !stays && gone ? { error: `the engine ID of ${moved.from.version} is gone`, key: "engineMoveIdGone", params: { engine, version: moved.from.version } } : null;
    return { cellId: moved.cellId, name: build?.name ?? moved.name, from: moved.from, state, why: state === "failed" ? moved.why : null, back: !stays && !held, held };
  }

  state() { return { ok: true, engines: Object.entries(this.engines).map(([engine, one]) => this.movesOf(engine, one)) }; }

  ids() {
    const rows = Object.entries(this.engines).flatMap(([engine, one]) => one.versions.flatMap((each) => each.ids.map((id) => ({ number: id.number, rowId: id.rowId, name: id.name, engine,
      version: { kind: "exact", value: each.version }, resolvedVersion: each.version, commands: id.commands, assemblies: one.builds.filter((build) => build.on === id.number).length,
      commandOffers: Array.from({ length: id.offers }, (_, at) => ({ state: "waiting", command: { words: [`--${at}`] } })), missingMachines: each.bytes ? [] : [MadeUpCaravan.HOST] }))));
    return { ok: true, engineIds: rows };
  }

  /** Where its on-demand group puts a build after the move: on GPU 1, or nowhere for one whose settings name another card and that the group never started. */
  cardOf(name) {
    if (!this.grouped.includes(name) && !this.nowhere.includes(name)) return null;
    const said = { by: "settings", fixed: "its last run was not measured as it stands", fixedReason: "unmeasured", needMiB: null };
    return this.nowhere.includes(name) ? { ...said, takes: [], refused: [{ card: 1, reason: "settings", setCard: 0 }], words: `${name} runs on GPU 0 by its settings` } : { ...said, takes: [1], refused: [], words: null };
  }

  preview({ engine, to }) {
    const one = this.engines[engine], builds = one.builds.filter((build) => this.on(one, build.on).version !== to.version).map((build) => ({
      cellId: build.cellId, hostId: MadeUpCaravan.HOST.hostId, name: build.name, from: { number: build.on, rowId: `r-${build.on}`, version: this.on(one, build.on).version }, running: build.run,
      cardFit: this.cardOf(build.name), lost: this.lost[build.name] || [], same: this.same[build.name] || null, refused: this.refused[build.name] || null }));
    return { ok: true, engine, to, builds };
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
      if (this.skips?.[moved.cellId]) { skipped.push({ cellId: moved.cellId, name: moved.name, why: this.skips[moved.cellId] }); continue; }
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

  /** The page's `api`: what is asked is kept, and `refuse[path]` is thrown as the page's own `api` throws a refusal; `status: 0` — no answer came at all. */
  get call() {
    return async (path, { method = "GET", body } = {}) => {
      this.calls.push([method, path, body && JSON.parse(JSON.stringify(body))]);
      const refusal = this.refuse[path];
      if (refusal) throw Object.assign(new Error(refusal.error), { status: refusal.status ?? 409, data: refusal });
      return JSON.parse(JSON.stringify(this.answer(path, body)));
    };
  }
  answer(path, body) {
    const said = {
      "/api/auth/me": () => ({ enabled: true, authenticated: true, role: this.role, user: "keeper" }),
      "/api/engine-catalog": () => ({ engines: Object.entries(this.engines).map(([id, one]) => ({ id, name: one.name, registered: true, package: "catalog", added: { from: "catalog" }, version: one.versions[0].version })) }),
      "/api/state": () => ({ runners: Object.keys(this.engines).map((id) => ({ id })), config: {}, artifacts: [], models: [], paths: {} }),
      "/api/engines/installed": () => ({ ok: true, machines: [{ ...MadeUpCaravan.HOST, online: true, cells: true, scoutVersion: "2.86.0", uses: {}, trials: {},
        installed: Object.entries(this.engines).flatMap(([engine, one]) => one.versions.filter((each) => each.bytes).map((each) => ({ engine, version: each.version, state: each.state, sizeBytes: each.bytes }))) }] }),
      "/api/engine-ids": () => this.ids(), "/api/engine-moves": () => this.state(), "/api/weight-endings": () => ({ ok: true, endings: [], warnings: [], formats: [], changed: null }),
      "/api/engine-moves/preview": () => this.preview(body), "/api/engine-moves/move": () => this.move(body), "/api/engine-moves/back": () => this.back(body),
      "/api/engine-moves/strip": () => this.strip(body), "/api/engine-moves/remove": () => this.remove(body),
      "/api/engine-ids/commands/preview": () => ({ ok: true, digest: "d", rows: [] }),
    }[path];
    if (!said) throw new Error(`the made-up caravan has no ${path}`);
    return said();
  }
}
