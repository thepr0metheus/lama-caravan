// How the versions of one engine stand to each other (issue #760): which one is the new one, which are older, what stands on them and which of them nobody
// needs — and by that, what the strip over the engine IDs has to say of the engine. The controller says what stands where (GET /api/engine-moves) and in what
// order the versions came it does not know: the order is VersionOrder's (#748), the only one there is. Versions are compared, never engine IDs: two IDs of one
// version are one version here, and neither is older. Nothing is drawn here: EngineMovesView draws the strip, EngineMoveWindow and EngineRemoveWindow the windows.
import { Dating } from "./i18n-data.js";
import { lang } from "./i18n.js";
import { VersionOrder } from "./version-order.js";

export class EngineAges {
  /** A version named by a day, as an agent names a build of a repository that has no releases: «2026-12-23-a65eac8». */
  static DAY = /^(\d{4})-(\d\d)-(\d\d)-/;
  /** What a build of the last move does once it is no more where the move put it: deleted, or put on another engine ID since. */
  static AWAY = ["gone", "elsewhere"];

  /** `said`: the engine as the answer gives it. */
  constructor(said) {
    const { engine, versions, last, removal, hidden, stamp } = said;
    Object.assign(this, { engine, last, removal, hidden, stamp });
    this.restarts = said.restarts || [];
    this.versions = [...versions].sort((a, b) => EngineAges.order(a, b) || 0);
  }

  /** What is said of the engine, as one string: whether a reading brought news of it. A folder weighed anew, a build that came up and a machine that went
   *  silent are none: neither what its line says nor what a press is answered with stands on them. */
  get fingerprint() { return JSON.stringify(this, (key, value) => (["bytes", "running", "online"].includes(key) ? undefined : value)); }

  /** Below zero where version `a` is newer than `b`. Where their numbers tie the engine ID made last tells, as for VersionOrder; NaN where one has none. */
  static order(a, b) {
    const made = (one) => ({ version: one.version, key: one.ids.map((id) => id.number).sort((x, y) => VersionOrder.compare({ key: x }, { key: y }))[0] });
    return VersionOrder.compare(made(a), made(b));
  }

  static older(a, b) { return EngineAges.order(b, a) < 0; }

  /** Whether a machine holds the whole folder of the version. */
  static whole(one) { return one.folders.some((folder) => folder.state === "installed"); }

  /** The engine ID builds are moved to on a version: one a build starts by; of several, one whose agent waits for no answer. None where no ID may be taken. */
  static target(one) {
    const fit = one.ids.filter((id) => !id.refusal);
    return fit.find((id) => !id.offers) || fit[0] || null;
  }

  static bytes(versions) { return versions.flatMap((one) => one.folders).reduce((sum, folder) => sum + folder.bytes, 0); }

  of(version) { return this.versions.find((one) => one.version === version) || null; }

  /** Whether a build can be moved to a version: a machine holds the whole of it, and one of its engine IDs may be taken. */
  static open(one) { return EngineAges.whole(one) && !!EngineAges.target(one); }

  /** The new version: the newest of those a build can start on. */
  get newest() { return this.versions.find(EngineAges.open) || null; }

  /** The versions older than `than`, the newest of them first. */
  olds(than = this.newest) { return than ? this.versions.filter((one) => EngineAges.older(one, than)) : []; }

  /** The builds on versions older than `than`, each with its version. One that names no engine ID holds its version and has no ID to be moved from. */
  older(than = this.newest) {
    return this.olds(than).flatMap((one) => one.builds.filter((build) => build.number).map((build) => ({ ...build, version: one.version })));
  }

  /** The old versions no build stands on and nobody names the folder of. */
  get free() { return this.olds().filter((one) => !one.builds.length && !one.named.length); }

  /** Whether a machine keeps the folder of one of them: there is something to delete. */
  get removable() { return this.free.some((one) => one.folders.length); }

  /** Whether a newer version came than `since`, which the person has answered. One that is gone meanwhile leaves the newest of those before it: no news. */
  came(since) {
    const was = this.of(since) || { version: since, ids: [] };
    return !!this.newest && this.newest.version !== since && !EngineAges.older(this.newest, was);
  }

  get isHidden() { return !!this.hidden && !this.came(this.hidden); }

  /** What came of the last move, by the builds that are still where it put them: null where there is none of those, or a newer version came since. */
  get moved() {
    const builds = (this.last?.builds || []).filter((build) => !EngineAges.AWAY.includes(build.state));
    if (!builds.length || this.came(this.last.newest)) return null;
    const { at, to } = this.last, into = this.of(to.version) || { version: to.version, ids: [to], folders: [] };
    return { at, to: to.version, builds, started: builds.filter((build) => build.state === "started"), failed: builds.filter((build) => build.state === "failed"),
             back: builds.filter((build) => build.back), elsewhere: this.last.builds.filter((build) => build.state === "elsewhere"),
             // Why one cannot go back, where it is not this strip that took its version away.
             held: builds.filter((build) => build.held && !this.done.some((one) => one.version === build.from.version)),
             // Those left on older versions, and whether they may follow: nobody is called to a version that was deleted since (#772).
             rest: this.older(into), follow: EngineAges.open(into) };
  }

  /** The versions deleted since the last word on the engine, and those the deletion has not done: the one that goes now, and those that stay with a reason. */
  get done() { return this.removal?.done || []; }
  get left() { return this.removal?.left || []; }
  get going() { return this.left.find((one) => one.state === "now") || this.left.find((one) => one.state === "waits") || null; }
  get stuck() { return this.left.filter((one) => one.state === "refused" || one.state === "stopped"); }

  get pendingRestarts() { return this.restarts.filter((job) => !job.why && !job.error); }

  get restartFailures() { return this.restarts.filter((job) => job.phase === "failed"); }
  get stayed() { return this.restarts.filter((job) => job.phase === "stayed"); }

  /** A return has to belong to the same saved move, even if a newer version arrived meanwhile. */
  restartBack(jobs) {
    return (this.last?.builds || []).filter((build) => build.back && jobs.some((job) => job.cellId === build.cellId));
  }

  /** A running restart comes first. A silent machine speaks only when no live job is left. */
  get restarting() {
    const pending = this.pendingRestarts;
    return pending.find((job) => !job.silent && job.phase !== "queued") || pending.find((job) => !job.silent) || pending[0];
  }

  /** A run left behind by a move on an earlier release. Match its saved ID, including the row key. */
  destination(cell) {
    for (const { builds, ids, version } of this.versions) {
      const build = builds.find((one) => one.cellId === cell);
      const id = build && ids.find((one) => one.number === build.number);
      if (id) return { number: id.number, rowId: id.rowId, version };
    }
    return null;
  }

  get kind() {
    if (this.restarts.length) return "restart";
    const moved = this.moved;
    if (moved?.failed.length) return "failed";
    if (moved && (moved.back.length || !this.done.length)) return "moved";
    if (!this.isHidden && this.offer) return this.offer;
    return this.removal ? "removed" : "";
  }

  /** What could be done with the engine: its agent's commands taken before a move, the builds moved, the old versions deleted. */
  get offer() {
    if (this.older().length) return EngineAges.target(this.newest).offers ? "offers" : "move";
    return this.removable ? "old" : "";
  }

  /** Whether the person put away a line that would stand there. */
  get covered() { return this.isHidden && !this.kind && !!this.offer; }

  /** A version as a line says it: one named by a day by its day, whole where the engine has two of that day. */
  short(version) {
    const day = EngineAges.DAY.exec(version);
    if (!day || this.versions.some((one) => one.version !== version && one.version.startsWith(day[0]))) return version;
    return Dating.of(lang).dayFigures(new Date(Number(day[1]), Number(day[2]) - 1, Number(day[3])));
  }

  /** What `build` is called, one that is deleted by now too: its name, with its cell where another build of the engine has the same one. */
  called({ cellId, name }) {
    const twice = this.versions.some((one) => one.builds.some((build) => build.name === name && build.cellId !== cellId));
    return { name: name || cellId, cell: twice ? cellId : "" };
  }
}
