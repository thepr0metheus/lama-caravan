// What the line of a running cell says of speed — and whether the line breathes.
import { t } from "./i18n.js";
import { Units } from "./units.js";

/**
 * The speed on a cell's line and whether the cell is working, from one rule.
 *
 * A cell is working while it answers a request: its server says how many it has (`requestsProcessing`), and the line breathes on a number
 * above 0. The speed is another fact. The scout reports the rate of the last request and holds it while the cell is idle, so a speed above 0
 * is no sign of work. The line used to breathe on it: a cell that had answered once breathed for good, with both video cards at 0 %
 * (the owner, 2026-10-18). A held speed stays on the line, quiet, and the word `last` stands before it.
 *
 * A scout that does not say how many requests run (an older one, a server without the number) leaves "not told" (null). A line that cannot
 * tell work from a held speed does not claim work: no breathing, and the speed is the last one. "Not told" is not 0, and it is not 1.
 *
 * The line is drawn twice — by the card builder and by the live patch — and both ask this class, so they cannot disagree.
 */
export class CellSpeed {
  /** A request count as the scout told it: a whole number from 0, or null — not told. Never a 0 in its place. */
  static count(value) {
    return typeof value === "number" && Number.isInteger(value) && value >= 0 ? value : null;
  }

  /** The stage an answer is in (issue #45): prefill while the server reads the prompt, decode while it writes the answer, "" while neither
   *  moves. The one rule of it — the drops along a cell's block are coloured by it, and since issue #182 so is the line under its row, which
   *  before knew only the writing rate and so went silent while the model read. The scout names both rates for every engine (llama.cpp and
   *  Prism gauges, vLLM counters, Strata live speeds); a server that says neither says no stage. */
  static stageOf(server) {
    if (Number(server?.promptTps) > 0) return "prefill";
    if (Number(server?.genTps) > 0) return "decode";
    return "";
  }

  constructor(server, running) {
    const s = server || {};
    const speed = Number(s.genTps);
    const prompt = Number(s.promptTps);
    this.running = !!running;
    this.requests = CellSpeed.count(s.requestsProcessing);
    // The two rates an answer moves at, as its server says them, each 0 where it says no figure. Which of them the cell is at now is `stage`;
    // the line under its row in the list beside the rack shows that one (cell-call.js, issue #182) — and the stage of a cell is read off these
    // two figures the same way whether or not the cell runs, as the blocks' drops always did.
    this.genTps = Number.isFinite(speed) && speed > 0 ? speed : 0;
    this.promptTps = Number.isFinite(prompt) && prompt > 0 ? prompt : 0;
    this.stage = CellSpeed.stageOf(s);
    // The speed the line may show: only a running cell has one, and only a figure above 0.
    this.speed = this.running ? this.genTps : 0;
    this.working = this.running && this.requests !== null && this.requests > 0;
    this.held = this.speed > 0 && !this.working;
    // Its server answered that it keeps no metrics (the scout heard 404 or 501, 2.41 — llama.cpp started without --metrics): no
    // speed and no count can come, and the window says the speed is not measured — not that no request came, which is what it
    // said on Hermes while Hermes answered (the owner, 2026-10-26). Only a true is the fact; anything else is not told.
    this.unmeasured = this.running && s.noMetrics === true;
    // Whether the cell's next start brings them: the controller reads its box by the builder's own rule (topology.py metricsNext).
    this.measuredNext = this.unmeasured && s.metricsNext === true;
  }

  /** What the line is allowed to show of the speed the answer moves at: in the stage the answer is in — the reading rate while the cell reads
   *  the prompt, the writing rate while it writes the answer (issue #182). A cell that does not run answers nothing and has no rate of now,
   *  whichever rate it holds; 0 where its server says no figure of the stage it is in. */
  get stageTps() {
    if (!this.running) return 0;
    return this.stage === "prefill" ? this.promptTps : this.speed;
  }

  /** The words on the line: the speed, its number written by `format` (the board's formatTps), with `last` before it when it is held. */
  words(format) {
    if (!(this.speed > 0)) return "";
    const speed = Units.say(format(this.speed), "t/s");
    return this.held ? `${t("tpsLastLabel")} ${speed}` : speed;
  }

  /** What hovering the speed says: only a held speed needs explaining. "" for any other. */
  hint() {
    return this.held ? t("tpsLastHelp") : "";
  }

  /** A rate as a row of facts has room for it: whole from a hundred, else three digits that mean something. The exact one is in the hover. */
  static short(tps) {
    return Units.say(tps >= 100 ? Math.round(tps) : Number(tps.toPrecision(3)), "t/s");
  }

  /** Its two facts in the row of the Power step (stage-parts.js, issue #676): how fast it writes an answer, and how fast it read the last prompt.
   *  The row has the figure alone; that it is the last answer's and not this moment's is in the hover, and said to a reader of the screen. A speed
   *  nobody measured says so, with the reason. The prompt's is there when its server says one. */
  facts(format) {
    const fact = (id, word, more) => ({ id, word: t(word), text: "", said: "", tip: "", state: "known", live: true, ...more });
    const why = this.unmeasured ? (this.measuredNext ? "cwSpeedNoMetricsNext" : "cwSpeedNoMetrics") : "cwSpeedNone";
    return [
      fact("speed", "cwTileSpeed", !this.speed ? { text: t("cwSpeedUnread"), said: t(why), state: "unknown" }
        : { text: CellSpeed.short(this.speed), ...(this.held ? { said: this.words(format), tip: this.hint() } : { tip: this.words(format) }) }),
      fact("prompt", "cwFactPrompt", this.promptTps ? { text: CellSpeed.short(this.promptTps), tip: t("cwPromptSpeed", { tps: format(this.promptTps) }) } : {}),
    ];
  }
}
