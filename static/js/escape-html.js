// One encoding for markup in pages, icons and translated labels. No DOM or application state.
import { HiddenWords } from "./hidden-words.js";

export class HtmlText {
  /** `value` as markup reads it. Every text of a page passes here, so a value hidden from its reader is said here, in their language. */
  static escape(value) {
    return HiddenWords.said(value)
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll('"', "&quot;")
      .replaceAll("'", "&#39;");
  }
}
