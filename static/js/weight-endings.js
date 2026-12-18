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
import { errorWords, t } from "./i18n.js";

export class WeightEndings {
  static PATH = "/api/weight-endings";

  /** `get`: the page's api (path, {method, body}); `admin`: whether the person may write the list; `paint`: the block drawn anew. */
  constructor({ get, admin = () => false, paint = () => {} } = {}) {
    Object.assign(this, { get, admin, paint });
    this.reads = 0; this.reading = false;
    this.state = "asking"; this.words = []; this.warnings = []; this.formats = []; this.changedBy = null;
    this.error = ""; this.refused = null; this.busy = false; this.folded = false; this.draft = "";
  }

  /** Whether the list was read: only then can the block say what the rule counts, and only then does it offer its field. */
  get known() { return this.state === "read"; }

  /** The list read. Two readings may be on their way at once (a write's, the page's): only the last one asked is kept, so an older answer
   *  never overwrites a newer. While the one the block waits for is on its way, `reading` says so: the block offers no second reading then. */
  async load() {
    const mine = ++this.reads;
    this.reading = true;
    try {
      const answer = await this.get(WeightEndings.PATH);
      if (mine !== this.reads) return;
      this.take(answer);
    } catch (error) {
      if (mine !== this.reads) return;
      this.state = "failed"; this.error = errorWords(error);
    }
    this.reading = false;
    this.paint();
  }

  /** The same reading the page did when it opened, for a list that did not come. Nothing is asked while an answer of ours is still on its
   *  way, so a second press cannot put two readings on the wire; the block draws the button disabled by the same flag. */
  retry() {
    if (this.reading) return false;
    this.load();
    return true;
  }

  /** The list as the controller answers it, both for a reading and for a save. An answer that names no list is a reading that failed,
   *  never an empty list; the person is told so by the block's own words for a list that did not come, because to this code an answer it
   *  cannot read IS that. The warnings, the endings the rule counts by now and the author of the last save are the controller's words,
   *  and a list that has none of them keeps no place of its own. */
  take(answer) {
    if (!Array.isArray(answer?.endings)) throw new Error(t("weightEndingsUnread"));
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

  /** POST /api/weight-endings/save with the whole list: what stands after the save is the answer's, not what was asked for. `done` says
   *  whether the list on the screen is the saved one: a refusal never is, and neither is an answer this code cannot read. */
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
      // A save the controller answered with something that is no list: the block keeps the list it had and says what came. The word may
      // well be written — what is not done is showing the list as it stands now.
      this.refused = error; this.paint();
      return { done: false, error };
    }
    this.paint();
    return { done: true, error: null };
  }
}
