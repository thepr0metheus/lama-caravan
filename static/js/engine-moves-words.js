// What the strip over the engine IDs and its two windows call things by (issue #760): a build, a list of builds, a size, a refusal.
import { errorWords, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { RamPlan } from "./ram-plan.js";

export class EngineMovesWords {
  /** How many builds a line names before it says how many more there are. */
  static NAMED = 3;

  /** `engineName`: an engine's id → its name as the page says it. */
  constructor({ engineName }) { this.engineName = engineName; }

  /** A build in a sentence: its name, with its cell where the name alone does not tell which one. */
  static build(ages, build) {
    const { name, cell } = ages.called(build);
    return cell ? `${name} (${cell})` : name;
  }

  /** `builds` as the words of a list: the first of them, and how many more where they are many. */
  static builds(ages, builds) {
    const named = builds.length > EngineMovesWords.NAMED + 1 ? builds.slice(0, EngineMovesWords.NAMED) : builds;
    const words = named.map((build) => EngineMovesWords.build(ages, build));
    return named.length < builds.length ? [...words, t("engineMovesMore", { n: builds.length - named.length })] : words;
  }

  /** What the folders of `bytes` take; the smallest of them is no nought. */
  static size(bytes) { return RamPlan.size(Math.max(1, Math.round(bytes / 1048576))); }

  /** `words` with what they free or take after them, if anything: a run of its own, which stays whole beside Arabic words. */
  static sized(words, bytes) { return bytes ? `${words} · ${IsolatedWords.mark(EngineMovesWords.size(bytes))}` : words; }

  /** A refusal in the reader's language, the engine by its name; the words the strip's own refusals are filled with stand apart in the sentence. One no
   *  page knows is said as the controller or the machine said it. */
  why(refusal) {
    const said = refusal?.data ?? refusal, params = said?.params;
    if (!params) return errorWords(refusal);
    const words = { ...params, ...(params.engine ? { engine: this.engineName(params.engine) } : {}) }, own = said.key?.startsWith("engine");
    return errorWords({ ...said, params: own ? Object.fromEntries(Object.entries(words).map(([name, word]) => [name, IsolatedWords.mark(word)])) : words });
  }
}
