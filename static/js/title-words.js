// A hover made of several texts (issue #76): the icon of a page in the bar names its page first, then says what the page is for — with
// the bar tight, its words go and the icon is all that stands (the owner's variant В: «подпись — в подсказке»). The rule is one: the
// shared dictionary (i18n.js, `data-title-i18n` with its keys apart by a space) and /hf's own table (hf-page.js) both make the hover by it.
export class TitleWords {
  static SEPARATOR = " — ";

  /** The keys of a hover, as an attribute names them: apart by a space. */
  static keys(said) {
    return String(said ?? "").split(" ").filter(Boolean);
  }

  /** The texts joined: each once, in their order, an empty one left out. Nothing to say says nothing. */
  static join(texts) {
    return [...new Set((texts || []).map((text) => String(text ?? "").trim()).filter(Boolean))].join(TitleWords.SEPARATOR);
  }

  /** An element's hover and its name for a reader, from the keys its `data-title-i18n` names, in the words of `words` — the shared
   *  dictionary's t, or /hf's own hfT (issue #106: /hf worded three of the bar's eight icons by a list of its own, and five had no hover).
   *  Says the words it wrote. */
  static apply(el, words) {
    const text = TitleWords.join(TitleWords.keys(el?.dataset?.titleI18n).map((key) => words(key)));
    el.title = text;
    el.setAttribute("aria-label", text);
    return text;
  }
}
