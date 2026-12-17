// The weight endings the operator adds to the caravan (issue #722, step 3): the list `GET /api/weight-endings` answers, and the whole
// list written back by `POST /api/weight-endings/save`. A word here tells the caravan to count files of that ending as weights of one
// file, beside GGUF and the formats the engine packages declare — every library, every machine, every page.
//
// The controller owns the rule and the reading of a word, so this class copies none of it: it sends the field as the person left it and
// keeps what the answer says. A word that already means something else is saved all the same and comes back with a warning, so a warning
// is not a refusal and keeps the word in the list; a refusal stays for the nonsense the rule cannot read, and it names the word it refused.
// The answer of a save is the whole list as it stands now, so the block shows the saved words, never what was typed.
//
// It draws nothing (WeightEndingsView draws the block) and keeps no second copy of the endings the rule counts (`formats` is the
// controller's, and the block only says it).
import { errorWords } from "./i18n.js";

export class WeightEndings {
  static PATH = "/api/weight-endings";

  /** `get`: the page's api (path, {method, body}); `admin`: whether the person may write the list; `paint`: the block drawn anew. */
  constructor({ get, admin = () => false, paint = () => {} } = {}) {
    Object.assign(this, { get, admin, paint });
    this.reads = 0;
    this.state = "asking"; this.words = []; this.warnings = []; this.formats = []; this.changedBy = null;
    this.error = ""; this.refused = null; this.busy = false; this.folded = false; this.draft = "";
  }

  /** Whether the list was read: only then can the block say what the rule counts, and only then does it offer its field. */
  get known() { return this.state === "read"; }

  /** The list read. Two readings may be on their way at once (a write's, the page's): only the last one asked is kept, so an older answer
   *  never overwrites a newer. */
  async load() {
    const mine = ++this.reads;
    try {
      const answer = await this.get(WeightEndings.PATH);
      if (mine !== this.reads) return;
      this.take(answer);
    } catch (error) {
      if (mine !== this.reads) return;
      this.state = "failed"; this.error = errorWords(error);
    }
    this.paint();
  }

  /** The list as the controller answers it, both for a reading and for a save. An answer that names no list is a reading that failed,
   *  never an empty list; the warnings, the endings the rule counts by now and the author of the last save are the controller's words,
   *  and a list that has none of them keeps no place of its own. */
  take(answer) {
    if (!Array.isArray(answer?.endings)) throw new Error("weight endings: the answer has no list");
    this.words = answer.endings.map((one) => String(one));
    this.warnings = Array.isArray(answer.warnings) ? answer.warnings : [];
    this.formats = Array.isArray(answer.formats) ? answer.formats : [];
    this.changedBy = answer.changed && typeof answer.changed === "object" ? answer.changed : null;
    this.state = "read"; this.error = ""; this.refused = null;
  }

  /** The warning a saved word carries, or null: the controller gives it with the word, so the block never guesses what an ending means. */
  warning(word) { return this.warnings.find((one) => one?.word === word) || null; }

  toggleFold() { this.folded = !this.folded; this.paint(); }

  /** The field added to the list, and the whole list saved: the controller reads the word, keeps it once, and answers the list as it
   *  stands. An empty field has nothing to send. A refusal leaves the field as the person left it (the view says why). */
  add() {
    if (!this.admin() || this.busy || !this.draft.trim()) return false;
    return this.save([...this.words, this.draft]);
  }

  /** The word taken out of the list, and the whole list saved. */
  remove(word) {
    if (!this.admin() || this.busy || !word) return false;
    return this.save(this.words.filter((one) => one !== word));
  }

  /** POST /api/weight-endings/save with the whole list: what stands after the save is the answer's, not what was asked for. */
  async save(words) {
    if (this.busy) return { done: false, error: null };
    this.busy = true; this.refused = null; this.paint();
    let answer;
    try {
      answer = await this.get(`${WeightEndings.PATH}/save`, { method: "POST", body: { endings: words } });
    } catch (error) {
      this.busy = false; this.refused = error; this.paint();
      return { done: false, error };
    }
    this.busy = false;
    try {
      this.take(answer); this.draft = "";
    } catch (error) {
      // A save the controller answered with something that is no list: the block keeps the list it had and says what came.
      this.refused = error;
    }
    this.paint();
    return { done: true, error: null };
  }
}
