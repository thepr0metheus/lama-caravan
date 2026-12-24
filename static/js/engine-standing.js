// What a start of an engine runs as on a machine, as the machine's report says it (issue #429): the words of a load that failed name the version by it
// (library-lack.js), and the board's chip of llama.cpp stands on the same report (node-launchers.js).
import { PackageStanding } from "./package-standing.js";

export class EngineStanding {
  /** The runner whose build every scout reports (`llamaBinaryVersion`): the caravan's own llama.cpp — the one a cell runs when its
   *  config names no other runner (model-jobs.js cellRunnerId). */
  static BUILD_RUNNER = "llama-server";

  /** What a start of engine `id` runs as on machine `node`, as the machine's report says it — the board's build chip says it so for
   *  llama.cpp: the version of its package in use there (PackageStanding: the one chosen for the machine, else the package's own); on a
   *  machine that holds no version of the package whole, llama.cpp's build of before, the line its server says for `--version`
   *  (`llamaBinaryVersion`). "" where the report says none: versions held and none in use (a chosen one the machine lacks whole, or the
   *  package's own with no other chosen), a choice that does not read, an engine of no version and no build of before. The controller keeps
   *  a load that failed by what the engine runs as too (rust/crates/admin/src/fleet/load_failures.rs `RunsAs`), by three rules this reading
   *  does not know: a scout older than 2.63.0 runs the build of before whatever version is in use; the version a package added by link pins
   *  is in use there, while `enginePackages` names no pin of such a package; and with versions held and none in use it keeps a load by the
   *  build of before. */
  static runsAs(node, id) {
    const pkg = PackageStanding.of(node, id);
    if (pkg) return pkg.inUse ? pkg.version : "";
    return id === EngineStanding.BUILD_RUNNER ? String(node?.llamaBinaryVersion ?? "").trim() : "";
  }
}
