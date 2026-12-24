// The one search over the table of engine IDs on /engines (issue #760): a number, a name, a version, a job, a word of the note on the engine. What a row says of
// itself is looked at first. A word only the note has shows the piece of the note it stands in, so a person sees why the row is there. A number typed whole is
// that engine ID and no other — «E2» is not E21 —, with the Latin letter or the Russian one.
import { EngineNote } from "./engine-note.js";
import { escapeHtml } from "./utils.js";

export class EngineIdFind {
  static NUMBER = /^[eе](\d+)$/iu;
  /** A word that stands further than this from the beginning of its line is shown with the words right before it, and not with the whole beginning. */
  static FAR = 60;
  static BEFORE = 48;

  constructor(query) {
    const words = query.trim();
    this.asked = words !== "";
    this.number = EngineIdFind.NUMBER.exec(words)?.[1] ?? "";
    this.words = words.split(/\s+/).map((word) => new RegExp(word.replace(/[\^$\\.*+?()[\]{}|/]/g, "\\$&"), "iu"));
  }

  /** By what a row is found: null — it is not; "" — by itself; else by the note, the piece of it as markup. `own`: what the row says of itself. */
  hit({ number, own, note }) {
    if (!this.asked) return "";
    if (this.number) return number === `E${this.number}` ? "" : null;
    const left = this.words.filter((word) => !own.some((said) => word.test(said))), lines = EngineNote.lines(note);
    const found = left.map((word) => lines.find((line) => word.test(line)));
    if (found.includes(undefined)) return null;
    return left.length ? EngineIdFind.piece(found[0], left[0]) : "";
  }

  static piece(line, word) {
    const { 0: said, index: at } = word.exec(line), near = at - EngineIdFind.BEFORE;
    const from = at < EngineIdFind.FAR ? 0 : near + line.slice(near, at).indexOf(" ") + 1;
    return `${from ? "… " : ""}${escapeHtml(line.slice(from, at))}<mark>${escapeHtml(said)}</mark>${escapeHtml(line.slice(at + said.length))}`;
  }
}
