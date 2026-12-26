/** What only an administrator reads comes to another account's page as a mark: the controller puts it in the place of the value (`ViewerSight`,
 *  rust/crates/admin/src/config/shown/viewer.rs, issue #772). The page says the reader's word there as it draws, not as it reads the answer: the
 *  word follows the page's language, and a value that happens to read «hidden» is still itself. No DOM. */
export class HiddenWords {
  /** The controller's own word, `ViewerSight::MARK`: scripts/test_js_hidden_words.py holds the two together. */
  static MARK = "‹hidden›";
  /** Stands behind the reader's word, seen by nobody (U+2063): of a text a field gives back it says in every language that a hidden value was in it.
   *  The controller takes no save with it (`SentBack::SIGN`), so the word is never kept in the place of the value. */
  static SIGN = "\u2063";
  /** The mark in the reader's language. i18n.js, which has the words, gives it as it loads: this module knows no language. */
  static word = () => "hidden";

  /** Whether `value` is hidden whole: a sentence that would be read out of it then says who sees it instead. */
  static is(value) { return value === HiddenWords.MARK; }

  /** Whether a part of `value` is hidden, as the controller marks it or as the page says it. */
  static among(value) { return typeof value === "string" && (value.includes(HiddenWords.MARK) || value.includes(HiddenWords.SIGN)); }

  /** The settings of a build as a form writes them into its fields: a field takes its words past the markup, where every other text is said. */
  static fields(config) {
    return Object.fromEntries(Object.entries(config).map(([name, value]) => [name, typeof value === "string" ? HiddenWords.said(value) : value]));
  }

  /** `value` as text, with the reader's word in the place of every mark. */
  static said(value) {
    const text = String(value);
    return text.includes(HiddenWords.MARK) ? text.replaceAll(HiddenWords.MARK, HiddenWords.word() + HiddenWords.SIGN) : text;
  }
}
