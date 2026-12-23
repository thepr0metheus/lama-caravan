import { lang, t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

// A number, a flag or a name inside a sentence of the page, kept apart from the words around it (issue #752; a day on an engine's tile was read «2112/»,
// #748). The page is written from left to right in every language, and an Arabic sentence in it from right to left: there «262 144» beside Arabic
// words shows its two halves the other way round, unless it is a run of its own.
export class IsolatedWords {
  static FIRST = "\u2068";
  static LAST = "\u2069";

  /** The sentence `key` as markup, each of `words` in a `<bdi>`; `vars` are what a plural is chosen by. */
  static html(key, words, vars = {}) {
    const names = Object.keys(words);
    const marked = Object.fromEntries(names.map((name, at) => [name, `\ue000${at}\ue001`]));
    return escapeHtml(t(key, { ...vars, ...marked })).replace(/\ue000(\d+)\ue001/g, (_, at) => `<bdi>${escapeHtml(String(words[names[at]]))}</bdi>`);
  }

  /** The same for a tip or a name a screen reader says, which hold no markup. Only where the page reads both ways: elsewhere the marks would come along
   *  with a copied text. */
  static text(key, words, vars = {}) {
    const apart = (word) => (lang === "ar" ? `${IsolatedWords.FIRST}${word}${IsolatedWords.LAST}` : word);
    return t(key, { ...vars, ...Object.fromEntries(Object.entries(words).map(([name, word]) => [name, apart(word)])) });
  }
}
