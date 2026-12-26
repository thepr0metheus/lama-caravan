// The one search over the table of engine IDs on /engines (issue #760): a number, a name, a version, a job, a word of the note on the engine. What a row says of
// itself is looked at first. The words only the note has show the pieces of the note they stand in, each word marked, so a person sees why the row is there. A
// number typed whole is that engine ID and no other — «E2» is not E21 —, with the Latin letter or the Russian one.
import { EngineNote } from "./engine-note.js";
import { escapeHtml } from "./utils.js";

export class EngineIdFind {
  static NUMBER = /^[eе](\d+)$/iu;
  /** A word that stands further than this from the beginning of its line, or from the word marked before it, is shown with the words right before it, and not with all
   *  that stands between. */
  static FAR = 60;
  static BEFORE = 48;

  constructor(query) {
    const words = query.trim();
    this.asked = words !== "";
    this.number = EngineIdFind.NUMBER.exec(words)?.[1] ?? "";
    this.words = words.split(/\s+/).map((word) => new RegExp(word.replace(/[\^$\\.*+?()[\]{}|/]/g, "\\$&"), "iu"));
  }

  /** By what a row is found: null — it is not; "" — by itself; else by the note, the pieces of it as markup, a line each. `own`: what the row says of itself. */
  hit({ number, own, note }) {
    if (!this.asked) return "";
    if (this.number) return number === `E${this.number}` ? "" : null;
    const left = this.words.filter((word) => !own.some((said) => word.test(said))), lines = EngineNote.lines(note), shown = new Set();
    for (const word of left) {
      // A line that is shown already says where this word stands too.
      const line = [...shown, ...lines].find((one) => word.test(one));
      if (line === undefined) return null;
      shown.add(line);
    }
    return lines.filter((line) => shown.has(line)).map((line) => EngineIdFind.piece(line, left)).join("<br>");
  }

  /** `line` with the first place of each of `words` in it marked; two that stand in one place are one mark. */
  static piece(line, words) {
    const places = words.map((word) => word.exec(line)).filter(Boolean).map(({ 0: said, index }) => ({ at: index, end: index + said.length }));
    let html = "", from = 0;
    for (const { at, end } of places.sort((a, b) => a.at - b.at || b.end - a.end)) {
      if (end <= from) continue;
      const near = at - EngineIdFind.BEFORE, start = at - from < EngineIdFind.FAR ? from : near + line.slice(near, at).indexOf(" ") + 1;
      html += `${start === from ? "" : from ? " … " : "… "}${escapeHtml(line.slice(start, at))}<mark>${escapeHtml(line.slice(Math.max(at, from), end))}</mark>`;
      from = end;
    }
    return html + escapeHtml(line.slice(from));
  }
}
