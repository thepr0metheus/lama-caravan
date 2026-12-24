// Whether a version of an engine is still needed, and by whom (issue #760): asked of every version there is something to delete of — by the window that deletes the
// old ones, by an opened row of the table and by the window that deletes one. The three say it in the same words. The controller asks the same once more before
// it deletes a version, so nothing here is what holds one.
import { EngineAges } from "./engine-ages.js";
import { EngineMovesWords } from "./engine-moves-words.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { escapeHtml } from "./utils.js";

export class EngineVersionNeed {
  /** What is said of a version that can go, each asking more of the person than the one before it: only the ID goes, nobody needs it, its folder is not whole,
   *  builds left it and have nowhere else to start yet. */
  static STATES = ["absent", "free", "partial", "left"];

  /** `ages`: EngineAges of the engine. */
  constructor(ages) { this.ages = ages; }

  /** What becomes of version `one`: `state` — what is said of it, `off` — it cannot go, `why` — the words as markup, `soft` where they are no warning. */
  state(one) {
    const names = (builds) => EngineMovesWords.builds(this.ages, builds), html = IsolatedWords.html, n = (list) => ({ n: list.length });
    const row = (state, why, more) => ({ state, why: [why], ...more }), needed = (state, why) => row(state, why, { off: true });
    if (one.builds.length) return needed("builds", html("engineRemoveWinBuilds", {}, n(one.builds)));
    if (one.runs.length) return needed("runs", html("engineRemoveWinRuns", { names: names(one.runs) }, n(one.runs)));
    if (one.named.length) return needed("named", html("engineRemoveWinNamed", { who: this.namers(one) }, n(this.namers(one))));
    if (one.left.length) return row("left", html("engineRemoveWinLeft", { version: this.startsOn([one]) }, n(one.left)));
    if (!one.folders.length) return row("absent", html("engineRemoveWinNoFolder", { machines: EngineVersionNeed.machines(this.ages.versions) }, n(one.ids)), { soft: true });
    // Its folder may be on its way to the machine right now: an agent installs it.
    if (!EngineAges.whole(one)) return row("partial", escapeHtml(t("engineRemoveWinNotWhole")));
    return { state: "free", why: [] };
  }

  /** The versions the builds that left `versions` have still to start on: those they stand on now. */
  startsOn(versions) {
    const cells = new Set(versions.flatMap((one) => one.left.map((build) => build.cellId))), { last, newest } = this.ages;
    const on = this.ages.versions.filter((one) => one.builds.some((build) => cells.has(build.cellId))).map((one) => one.version);
    // A build that names no engine ID may stand on a version no engine ID and no folder has.
    return (on.length ? on : [last?.to.version || newest.version]).map((version) => this.ages.short(version));
  }

  /** Who names the folder: the builds that do it in their settings, and the engine IDs that do it in their line or commands. */
  namers(one) { return one.named.flatMap(({ number, builds }) => (number ? [number] : builds.map((build) => EngineMovesWords.build(this.ages, build)))); }

  /** The machines that hold one of `versions`, by name. */
  static machines(versions) { return [...new Set(versions.flatMap((one) => one.folders.map((folder) => folder.name)))]; }
}
