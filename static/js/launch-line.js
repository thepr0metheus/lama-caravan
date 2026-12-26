import { BuildLimit } from "./build-limit.js";
import { CellLines } from "./cell-lines.js";
import { t } from "./i18n.js";
import { RamPlanAsk } from "./ram-plan.js";
import { refusedLine } from "./utils.js";

// What the controller says of the assembly a new build would start (issues #207, #752): its launch command, with the setting each word is of, and the
// memory ceiling its start would be held to. Both are asked of the very config that start keeps (main.js `launchConfig`), so the step promises nothing the
// start sends otherwise. A build is asked about once, a moment after its last change; an answer to an older question is let go.
export class LaunchLine {
  static KEY = "new";

  /** `deps()`: what the page gives — `config(launch)`: what a start keeps of the launch (null: nothing), its refusal thrown; `preview(config, values, engineId,
   *  hostId)`: the controller's command for that. `ram`: the asking of the ceiling. */
  constructor(deps, { ram = null } = {}) {
    this.deps = deps;
    this._ram = ram;
    // The launch asked of last: what it is of (`about`), all of it (`basis`), how far the question of its memory came, and what its start leaves out.
    this.asked = { about: "", basis: "", memory: "", unsent: [] };
  }

  // Both are made on first use: this module stands in a ring of modules that leads back to theirs. The line has waited already: the ceiling waits no more.
  get lines() { return this._lines ??= new CellLines(); }

  get ram() { return this._ram ??= new RamPlanAsk({ delay: 0 }); }

  static basis(launch) { return JSON.stringify(launch); }

  /** The machine, the file and the engine ID: with another of them, the words of the former command are no words of this launch. */
  static about({ host, file, engineId }) { return JSON.stringify([host, file, engineId]); }

  /** Asks what is said of `launch`, unless it is asked or answered already; `drawn()` is told of each answer. Whether it asks. */
  follow(launch, drawn) {
    if (!launch) return false;
    const basis = LaunchLine.basis(launch), about = LaunchLine.about(launch), same = this.asked.about === about;
    if (!same) this.lines.forget(LaunchLine.KEY);
    const asks = this.lines.follow(LaunchLine.KEY, null, drawn, { basis, ask: () => this.ask(launch, drawn) });
    if (asks) this.asked = { about, basis, memory: "asking", unsent: same ? this.asked.unsent : [] };
    return asks;
  }

  /** The answer to the question of the command, as the controller gives it; on its way there, the question of the memory. */
  async ask(launch, drawn) {
    const { asked } = this;
    try {
      const filled = await this.deps().config(launch);
      asked.memory = "failed";
      if (!filled) return null;
      asked.unsent = filled.unplaced || [];
      // Only the launch of now is weighed: the asking holds one question, and an older one would take its place.
      if (asked === this.asked) {
        this.ram.planFor(filled.view || filled.config, drawn, launch.host, "", { values: filled.values, engineId: launch.engineId });
        asked.memory = "asked";
        // What is known of the same launch already is told at once: nothing else draws it before the command comes.
        if (this.ram.said !== "asking") drawn();
      }
      return await this.deps().preview(filled.config, filled.values ?? null, launch.engineId, launch.host);
    } catch (error) {
      // The controller's refusal comes whole; the page's own is words already said in the reader's language; anything else is no answer at all.
      const refused = refusedLine(error);
      if (refused) return refused;
      if (asked.memory === "asked") return null;
      asked.memory = "failed";
      return { ok: false, error: error.message };
    }
  }

  /** The command is asked for once more at the next drawing, though the launch is the same: the aliases it is built by were read anew. */
  again() {
    this.lines.again(LaunchLine.KEY);
    this.asked.basis = "";
  }

  /** The command of `launch`, as CellLines has it: with the words it had before its last change, while the new ones are asked for. */
  said(launch) {
    const known = !!launch && this.asked.about === LaunchLine.about(launch), said = known ? this.lines.said(LaunchLine.KEY) : { state: launch ? "asking" : "none", words: [], named: false };
    return known && !this.answers(launch) ? { ...said, state: "asking" } : said;
  }

  answers(launch) { return this.asked.basis === LaunchLine.basis(launch); }

  /** What the pick of the model writes into the launch and no setting of the engine ID takes, in words: the start goes without it. */
  unsent(launch) { return launch && this.asked.about === LaunchLine.about(launch) ? this.asked.unsent : []; }

  /** The memory ceiling as a fact says it: one word or a figure (`text`), and the whole sentence (`tip`). Each absence has a word of its own: a figure of an
   *  older question, or a nought, would be read as the ceiling. */
  ceiling(launch) {
    if (!launch) return { state: "none", text: t("launchCeilingLater"), tip: t("launchCeilingIncomplete") };
    const memory = this.answers(launch) ? this.asked.memory : "asking";
    const line = memory === "asked" ? this.ram.ceilingLine() : memory === "failed" ? { state: "failed", text: t("launchCeilingFailed"), title: "" } : RamPlanAsk.askingLine();
    const text = line.state === "ceiling" && line.words.whose !== "free" ? BuildLimit.size(this.ram.plan.ceiling.high / 1024)
      : t({ ceiling: "launchCeilingFree", asking: "launchCeilingAsks", none: "launchCeilingUnweighed" }[line.state] || "launchCeilingUnknown");
    // The tip is the whole of it, each thing once: a title may begin with the very words of the short line.
    const short = (line.said ?? [line.text]).filter((words) => !line.title.includes(words)).join(" · ");
    return { state: line.state, text, tip: [short, line.title].filter(Boolean).join(/[.。]$/.test(short) ? " " : ". ") };
  }
}
