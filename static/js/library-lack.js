// What the library lacks of a model's file, in words (issues #136, #149, #155): the one wording of the verdict the library gives
// (machine-models.js MachineModels.build for a file it lists, MachineModels.lack for the file a cell runs) — some parts of a split build,
// the file itself, or a file its header shows cut short — and, of the same family, a file that did not load on the machine with its engine
// the last time (issue #155, part 2: the machine's `loadFailures`, kept by the controller, rust/crates/admin/src/fleet/load_failures.rs).
// A few words beside a quant on its card and on a saved assembly's Quant node; the whole of it in a ▶'s hover and on a power switch's line.
// A missing part, a missing file and a file cut short refuse a start; the copy a machine holds does not — the start reads it there (issue #170) — and neither
// does a file that did not load last time: the operator may try it on purpose, and the start asks once, naming the error (`asked`). A file nobody tried is no
// verdict: not checked, never "it loads". A load that failed is said with its engine and the version that engine runs as on the machine (#429): the
// engine by its row of the registry, the version by the machine's line of it — for llama.cpp, the one the board's chip says —, which is trusted over the
// version the controller kept the failure by. A module of its own, and a light one: the launch builder (machine-build.js) says it as the list and the
// board do, and reads no list.
import { lang as pageLang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { EngineStanding } from "./engine-standing.js";
import { EngineWords } from "./engine-words.js";
import { LlamaBuild } from "./llama-build.js";

export class LibraryLack {
  /** Each state of a verdict: its whole words and its few, by key, each with the facts it names; whether it refuses a start, and the words a
   *  start it does not refuse asks with. */
  static WORDS = {
    parts: { words: "machineBuildPartsMissing", short: "machineBuildParts", refuses: true },
    absent: { words: "machineBuildFileMissing", short: "machineModelsNotHere", refuses: true },
    // Issue #170: nothing in the library, and the machine the cell lives on holds the file itself. Said, not refused: the start reads that copy.
    cached: { words: "machineBuildCacheCopy", short: "machineBuildCacheCopyShort", refuses: false },
    broken: { words: "machineBuildFileBroken", short: "machineBuildFileBrokenShort", refuses: true },
    failed: { words: "machineBuildLoadFailed", short: "machineBuildLoadFailedShort", asked: "machineBuildLoadFailedAsk", refuses: false },
  };

  /** The loads of a file that failed on machine `node` and stand, as the page reads them: its `loadFailures` as the controller keeps them
   *  (`{file, runner, version, error, line, at}`: the engine by its runner's id, the version the one the failure was kept by), each with
   *  what the machine's line of that engine says it runs as now (`runs`, EngineStanding.runsAs; "" where it says none). The one reading of
   *  a machine's failures that words go by: the builds of its list and the board's ▶ take them so (MachineModels.build, MachineModels.lack).
   *  The board's fingerprint keys its cards by the records themselves (topology-render.js `loads`: a record's version changes only with a
   *  new record, a new `at`) and by the machine's line apart (`llamaVer`: its build of before and `enginePackages`). */
  static failures(node) {
    const said = Array.isArray(node?.loadFailures) ? node.loadFailures : [];
    return said.filter((one) => one && typeof one === "object")
      .map((one) => ({ ...one, runs: EngineStanding.runsAs(node, String(one.runner ?? "")) }));
  }

  /** The verdict a build of the list (MachineModels.build) stands under with engine `runner`, the registry's row of the engine at hand: what
   *  the library lacks of its file first — parts, a file cut short —, else the last load of the file with that engine on this machine, when
   *  it failed ({state: "failed", error, engine, version, at, line}), else null. The engine is named by its row (EngineWords: the package's
   *  name, else the dictionary's word for it, else its id); the version is what the machine's line of the engine says it runs as (`runs`),
   *  trusted over the version the controller kept the failure by, which stands in where the line says none. No engine at hand, no failure
   *  is any engine's: there is no load to speak of. */
  static of(build, runner) {
    if (build?.lack) return build.lack;
    const id = String(runner?.id ?? "");
    const failed = id ? (Array.isArray(build?.failures) ? build.failures : []).find((one) => one?.runner === id) : null;
    if (!failed) return null;
    const version = [failed.runs, failed.version].map((said) => String(said ?? "").trim()).find(Boolean) ?? "";
    return { state: "failed", error: failed.error, engine: EngineWords.label(runner, pageLang, t), version, at: failed.at, line: failed.line };
  }

  /** Whether a verdict refuses a start: every state but a failed load, and a state nobody named as well — none is offered on a guess. */
  static refuses(lack) {
    return !!lack && LibraryLack.WORDS[lack.state]?.refuses !== false;
  }

  /** The day of a moment (epoch seconds) in the page's way of writing it, day and month, its digits Latin as the page's figures are; "" for
   *  no moment. `lang`: the page's language, English for one nobody named. */
  static day(at, lang = pageLang) {
    const seconds = Number(at);
    if (!Number.isFinite(seconds) || seconds <= 0) return "";
    return Dating.of(lang).dayFigures(seconds);
  }

  /** A version as a machine's chip says it: llama.cpp's build of before — the line its server says for `--version` — by its number after a
   *  «b» (LlamaBuild.tag); a version of a package as its folder names it, and a line that names no number, as they were said; "?", the
   *  chip's word for a version not known, for none. */
  static versionWords(version) {
    const said = String(version ?? "").trim();
    return LlamaBuild.tag(said) || said || "?";
  }

  /** The facts a verdict's words name: how many parts lie there of how many; for a failed load its cause, its engine, the version it runs
   *  as there, its day and the log's own line. */
  static facts(lack) {
    return { found: String(lack.found ?? ""), parts: String(lack.parts ?? ""), error: String(lack.error ?? ""), engine: String(lack.engine ?? ""),
             version: LibraryLack.versionWords(lack.version), date: LibraryLack.day(lack.at), line: String(lack.line ?? "") };
  }

  /** Why there is no start, or what a start is about to meet, and what to do: "" for no verdict, and for one of a state nobody named — never
   *  words made up for it. */
  static words(lack) {
    const said = LibraryLack.WORDS[lack?.state];
    return said ? t(said.words, LibraryLack.facts(lack)) : "";
  }

  /** The verdict in a few words: "" as for `words`. */
  static short(lack) {
    const said = LibraryLack.WORDS[lack?.state];
    return said ? t(said.short, LibraryLack.facts(lack)) : "";
  }

  /** What a start of a file under a verdict that refuses nothing says before its question: the error its last load met. "" for any other. */
  static asked(lack) {
    const said = LibraryLack.WORDS[lack?.state];
    return said?.asked ? t(said.asked, LibraryLack.facts(lack)) : "";
  }
}
