// Where an engine stands on the fleet, as the machines' reports say it — /engines' list counts it, the card's band says it and its
// «Machines and versions» tab draws it (issue #227, part 1 of the page in variant А). One rule for the three, so a row cannot say
// «2 of 3» beside a band that says another figure.
//
// A machine's report says three things of engines today, and the block of the machines' engines draws them (machine-engines.js): the
// build of the caravan's own llama.cpp (`llamaBinaryVersion`, the caravan's strip) or a version of its package the machine holds whole
// (`enginePackages`, #229, package-standing.js PackageStanding), the runtime of an engine the scout installs apart or a version of its package
// (PrismML's `prismRuntime`: installed or not, its release and archive — part 2 of issue #227), and the engines next to the cells that the
// scout finds (`engines`: Ollama, LM Studio — the registry marks their runners `engineCell`). Of any other engine the page draws no report,
// so where it stands is not said: a count of nothing would read «0 of 3», an engine installed nowhere — an absence drawn as a value.
// The count waits for the picture as well: before the machines are read, and when the reading failed, there is no figure.

import { PackageStanding } from "./package-standing.js";

/** What a machine's report says of an engine's runtime (PrismML's `prismRuntime`, rust/crates/scout/src/runtimes/prism.rs
 *  PrismRuntime::facts): installed — with the release and the archive it came from (or `custom`, a binary the scout's own settings name) —,
 *  not installed by a scout that knows it, or nothing at all from a scout that does not. The report's `version` is not read: it is what the
 *  server printed for `--version`, its error stream with it (`ggml_cuda_init: failed to initialize CUDA…`), not a version; the release
 *  names the build. A release the scout reports while the runtime is not installed is the one it would install, and is not said either. */
export class RuntimeReport {
  static STATES = ["installed", "absent", "silent"];
  /** The release word of a binary the scout's own settings name (`prismServerBin`), not an installed release. */
  static OWN = "custom";

  constructor(said) {
    const facts = said && typeof said === "object" && !Array.isArray(said) ? said : {};
    this.state = facts.installed === true ? "installed" : facts.supported === true ? "absent" : "silent";
    const word = (key) => (this.state === "installed" && typeof facts[key] === "string" ? facts[key].trim() : "");
    this.release = word("release"); this.asset = word("asset"); this.binary = word("binary");
  }

  /** Whether it is a binary of the scout's own settings rather than a release it installed. */
  get own() { return this.release === RuntimeReport.OWN; }
}

export class EngineStanding {
  /** The runner whose build every scout reports (`llamaBinaryVersion`): the caravan's own llama.cpp — the one a cell runs when its
   *  config names no other runner (model-jobs.js cellRunnerId). */
  static BUILD_RUNNER = "llama-server";
  /** The engines a scout installs apart and reports by a field of their own, by the runner's id: PrismML by `prismRuntime`. The field is the
   *  scout's own word for it; an engine that comes as a package (issue #222) is reported by the package, and leaves this table. */
  static RUNTIMES = { prism: "prismRuntime" };
  /** How the picture of the fleet stands, as the machines' block holds it (MachineEngines.state). */
  static READS = ["asking", "read", "failed"];

  /** How a machine's report says engine `id`: "build" — the caravan's llama.cpp, by the build the machine reports; "runtime" — an engine
   *  the scout installs apart, by its runtime's field (RUNTIMES); "engine" — an engine next to the cells (the registry's `engineCell`), by
   *  the engines the machine reports; "" — by no report the page draws. */
  static way(id, runners) {
    if (id === EngineStanding.BUILD_RUNNER) return "build";
    if (Object.hasOwn(EngineStanding.RUNTIMES, id)) return "runtime";
    const runner = (Array.isArray(runners) ? runners : []).find((one) => one?.id === id);
    return runner?.engineCell === true ? "engine" : "";
  }

  /** What a start of engine `id` runs as on machine `node`, as the machine's report says it — the board's build chip says it so for
   *  llama.cpp: the version of its package in use there (PackageStanding: the one chosen for the machine, else the package's own); on a
   *  machine that holds no version of the package whole, llama.cpp's build of before, the line its server says for `--version`
   *  (`llamaBinaryVersion`). "" where the report says none: versions held and none in use (a chosen one the machine lacks whole, or the
   *  package's own with no other chosen), a choice that does not read, an engine of no version and no build of before. The words of a load
   *  that failed name the version by it (library-lack.js, #429). The controller keeps such a load by what the engine runs as too
   *  (rust/crates/admin/src/fleet/load_failures.rs `RunsAs`), by three rules this reading does not know: a scout older than 2.63.0 runs
   *  the build of before whatever version is in use; the version a package added by link pins is in use there, while `enginePackages`
   *  names no pin of such a package; and with versions held and none in use it keeps a load by the build of before. */
  static runsAs(node, id) {
    const pkg = PackageStanding.of(node, id);
    if (pkg) return pkg.inUse ? pkg.version : "";
    return id === EngineStanding.BUILD_RUNNER ? String(node?.llamaBinaryVersion ?? "").trim() : "";
  }

  /** Engine `id` on the machines `nodes` of the picture, read as far as `read` says, by the registry's `runners`. */
  static of(id, { runners = [], nodes = [], read = "asking" } = {}) {
    return new EngineStanding({ id, way: EngineStanding.way(id, runners), nodes, read });
  }

  /** Whether engine `id` stands on any machine (issue #224, the list's groups «on the machines» and «added, installed nowhere»): a report
   *  says it — a build of llama.cpp, a runtime, an engine next to the cells —, a machine reports a version of its package installed
   *  (`installed`: the machines of GET /api/engines/installed, a scout that does not say being no word either way), or a machine keeps an
   *  assembly of it (its cells' `slotConfig`, by the runner rule of model-jobs.js). null while the picture is not read: «nowhere» is said
   *  only of a picture that came. */
  static anywhere(id, { runners = [], nodes = [], read = "asking", installed = [], runnerOf = () => "" } = {}) {
    if (read !== "read") return null;
    if (EngineStanding.of(id, { runners, nodes, read }).count > 0) return true;
    const versions = (Array.isArray(installed) ? installed : []).flatMap((machine) => (Array.isArray(machine?.installed) ? machine.installed : []));
    if (versions.some((row) => row?.engine === id && row?.state === "installed")) return true;
    return EngineStanding.assemblies(id, nodes, runnerOf) > 0;
  }

  /** The assemblies of engine `id` the machines `nodes` keep, each cell by its runner (`runnerOf(slotConfig)`). */
  static cellsOf(id, nodes = [], runnerOf = () => "") {
    return (Array.isArray(nodes) ? nodes : [])
      .flatMap((node) => (Array.isArray(node?.servers) ? node.servers : []))
      .filter((cell) => cell?.slotConfig && runnerOf(cell.slotConfig) === id);
  }

  /** How many of them there are. */
  static assemblies(id, nodes = [], runnerOf = () => "") {
    return EngineStanding.cellsOf(id, nodes, runnerOf).length;
  }

  /** The assemblies of engine `id` on machine `hostId`, which start on the version in use there (#481): `{read, cells}`. «None» is said
   *  only of a machine the picture holds (`read` "read"); else `read` says why nothing is known — "asking", or "failed", a picture
   *  without the machine among them. A reserved cell names no model yet, so no version stands under it. */
  static standingOn(id, hostId, { nodes = [], read = "asking", runnerOf = () => "" } = {}) {
    const node = read === "read" && Array.isArray(nodes) ? nodes.find((one) => String(one?.id) === String(hostId)) : null;
    if (!node) return { read: read === "asking" ? "asking" : "failed", cells: [] };
    return { read: "read", cells: EngineStanding.cellsOf(id, [node], runnerOf).filter((cell) => cell.phase !== "reserved") };
  }

  constructor({ id = "", way = "", nodes = [], read = "asking" } = {}) {
    this.id = String(id ?? "");
    this.way = way === "build" || way === "engine" || (way === "runtime" && Object.hasOwn(EngineStanding.RUNTIMES, this.id)) ? way : "";
    this.nodes = Array.isArray(nodes) ? nodes.filter(Boolean) : [];
    if (!EngineStanding.READS.includes(read)) throw new Error(`EngineStanding: no reading "${read}" (${EngineStanding.READS.join(", ")})`);
    this.read = read;
  }

  /** Whether a machine's report says this engine at all. */
  get known() {
    return this.way !== "";
  }

  /** What machine `node` reports of this engine's runtime — for an engine the scout installs apart (way "runtime"), else null. */
  runtime(node) {
    return this.way === "runtime" ? new RuntimeReport(node?.[EngineStanding.RUNTIMES[this.id]]) : null;
  }

  /** Whether machine `node` reports it: a build of llama.cpp or a version of its package held whole, its runtime installed, or this engine
   *  among the engines the scout found (in any state — stopped or silent, it is there). A machine whose cells run in an engine it does not
   *  report does not have it: the board names that so. */
  stands(node) {
    if (this.way === "build") return String(node?.llamaBinaryVersion ?? "").trim() !== "" || PackageStanding.of(node, this.id) !== null;
    if (this.way === "runtime") return this.runtime(node).state === "installed" || PackageStanding.of(node, this.id) !== null;
    if (this.way === "engine") return (Array.isArray(node?.engines) ? node.engines : []).some((e) => String(e?.kind ?? "") === this.id);
    return false;
  }

  /** Whether there is a figure to say: a report that says the engine, over a picture that came. */
  get counted() {
    return this.known && this.read === "read";
  }

  /** How many machines report it — null while there is no figure. */
  get count() {
    return this.counted ? this.nodes.filter((n) => this.stands(n)).length : null;
  }

  /** How many machines the picture holds — null while there is no figure. */
  get total() {
    return this.counted ? this.nodes.length : null;
  }
}
