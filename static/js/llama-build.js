// A llama.cpp build as its server's `--version` says it — the scout's `llamaBinaryVersion`: its number, its commit and, since llama.cpp
// numbers its releases, the release word. The one reading of that line on the page: a machine's build chip (topology-nodes.js
// `parseLlamaBuildVersion`, `tag`), the words of a load that failed with that build (library-lack.js, issues #155 and #429) and the build
// panel of /engines (llama-build-panel.js, issue #306) read it alike. A light module of its own, so the launch builder says the build
// without the board.
//
// Two lines, one reading. Until October 2026 the server said «version: 9947 (abc1234)». Builds from 0.8.0-dev on say
// «version: 0.8.0-dev (build 2744, commit 8642541b2)», and the old pattern read none of them: the chip and its ⇪ vanished from every
// machine with a new build, the board's card and /engines alike (found 2026-11-29, issue #306). A line in neither form is still no build.
export class LlamaBuild {
  static OLD = /version:\s*(\d+)\s*\(([0-9a-f]+)\)/i;
  static NEW = /version:\s*([^\s(]+)\s*\(\s*build\s+(\d+)\s*,\s*commit\s+([0-9a-f]+)\s*\)/i;

  /** {build, commit, release} of a version line — `release` is the release word of the newer line, "" for the older one; null for a line
   *  that says neither, and for none. */
  static of(version) {
    if (!version) return null;
    const line = String(version);
    const newer = line.match(LlamaBuild.NEW);
    if (newer) return { build: parseInt(newer[2], 10), commit: newer[3], release: newer[1] };
    const older = line.match(LlamaBuild.OLD);
    if (!older) return null;
    return { build: parseInt(older[1], 10), commit: older[2], release: "" };
  }

  /** The build's number in words, as a machine's chip says it without its «b»; the line itself where it names no number — the scout's
   *  words, never one made up — and "" for none. */
  static number(version) {
    const said = LlamaBuild.of(version);
    return said ? String(said.build) : String(version ?? "").trim();
  }

  /** The build as a machine's chip names it: its number after a «b» (b9947), as llama.cpp names its releases; "" for a line that names no
   *  number, and for none. */
  static tag(version) {
    const said = LlamaBuild.of(version);
    return said ? `b${said.build}` : "";
  }
}
