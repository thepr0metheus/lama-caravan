// One thing the page /system asks the controller, and how that went (#768). Never asked, being asked, read, refused: four states, each with its own words. A refusal is not
// an empty answer, and an answer from before a refusal is not today's: `known` is said only while the last question was answered.
import { errorWords, t } from "./i18n.js";

export class Reading {
  /** `ask(…)`: the question, a promise of the answer; it throws when the controller refuses. What `again` is called with is how it is asked this time. */
  constructor(ask) {
    this.ask = ask;
    this.value = null;
    this.refusal = null;
    this.turn = 0;         // the newest question: an older one that is answered later says nothing
    this.asking = false;   // whether the newest one still waits for its answer
  }

  get known() { return this.value !== null && this.refusal === null; }

  /** Asked and refused, and not asked with success since. */
  get failed() { return this.refusal !== null; }

  /** A refusal in the reader's language. Of one for the account itself (403) the controller says by a key who reads what was asked for, as on every page; to a press it says it in
   *  English alone, and nothing here helps against it but another account. */
  static why(error) { return error?.status === 403 && !error.data?.key ? t("sysOnlyAdmin") : errorWords(error); }

  /** Why there is nothing to show: it is being read, or the refusal. */
  get words() { return this.failed ? t("sysUnread", { why: Reading.why(this.refusal) }) : t("sysReading"); }

  /** Whether it is to be asked now. By the clock (`beat`), and not after a change, what still waits for its answer is let be: an answer that takes longer than a beat would never be
   *  heard, and a controller that is slow would be asked for more. */
  due(beat) { return !(beat && this.asking); }

  /** Asks again, and says whether this answer is the one that stands: a question asked after it takes its place. It never throws: what went wrong is the reading's state, and the
   *  row says it. */
  async again(...how) {
    const turn = ++this.turn;
    this.asking = true;
    let value = null, refusal = null;
    try { value = await this.ask(...how); } catch (error) { refusal = error; }
    if (turn !== this.turn) return false;
    this.asking = false;
    if (refusal === null) this.value = value;
    this.refusal = refusal;
    return true;
  }
}
