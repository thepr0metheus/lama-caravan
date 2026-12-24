import { Listing } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

// A number, a flag or a name inside a sentence of the page, kept apart from the words around it (issue #752; a day on an engine's tile was read «2112/»,
// #748). The page is written from left to right in every language, and an Arabic sentence in it from right to left: there «262 144» beside Arabic
// words shows its two halves the other way round, unless it is a run of its own.
export class IsolatedWords {
  static FIRST = "\u2068";
  static LAST = "\u2069";

  /** The sentence `key` as markup, each of `words` in a `<bdi>`; one that is a list is written as the language joins it, each word of it apart; one that is
   *  a phrase of the page (IsolatedPhrase) runs on with the sentence. `vars` are what a plural is chosen by. */
  static html(key, words, vars = {}) {
    const names = Object.keys(words), apart = (word) => (word instanceof IsolatedPhrase ? word.html() : `<bdi>${escapeHtml(String(word))}</bdi>`);
    const marked = Object.fromEntries(names.map((name, at) => [name, `\ue000${at}\ue001`]));
    return escapeHtml(t(key, { ...vars, ...marked })).replace(/\ue000(\d+)\ue001/g, (_, at) => IsolatedWords.written(words[names[at]], apart));
  }

  /** The same for a tip or a name a screen reader says, which hold no markup. */
  static text(key, words, vars = {}) {
    return t(key, { ...vars, ...Object.fromEntries(Object.entries(words).map(([name, word]) => [name, IsolatedWords.written(word, IsolatedWords.mark)])) });
  }

  /** A word kept apart in a text without markup. Only where the page reads both ways: elsewhere the marks would come along with a copied text. */
  static mark(word) { return lang === "ar" ? `${IsolatedWords.FIRST}${word}${IsolatedWords.LAST}` : word; }

  static written(word, apart) {
    return Array.isArray(word) ? Listing.of(lang).written(word, apart) : apart(word);
  }
}

/** A phrase of the page that stands in a sentence of it — «dune-8b (the COMMAND field)» —: its names are kept apart, its own words are the sentence's. */
export class IsolatedPhrase {
  constructor(key, words) { Object.assign(this, { key, words }); }

  html() { return IsolatedWords.html(this.key, this.words); }

  /** The phrase as a list reads it to choose what stands before it. */
  toString() { return IsolatedWords.text(this.key, this.words); }
}
