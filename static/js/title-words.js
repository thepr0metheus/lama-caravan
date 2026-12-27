// A hover made of several texts (issue #76): the icon of a page in the bar names its page first, then says what the page is for — with
// the bar tight, its words go and the icon is all that stands (the owner's variant В: «подпись — в подсказке»). The rule is one: the
// shared dictionary (i18n.js, `data-title-i18n` with its keys apart by a space) and /hf's own table (hf-page.js) both make the hover by it.
export class TitleWords {
  static SEPARATOR = " — ";
  /** The program, as a browser's tab names it. scripts/gen_header.py reads it here for the tab a page has before its script comes. */
  static PROGRAM = "Lama Caravan";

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

  /** The browser's tab: what the page's own head says, then the program (issue #787: eleven tabs stood in English in every language). Whoever
   *  writes the head calls it: a language (i18n.js) or `machine`. A head that says nothing leaves the tab. */
  static tab(doc) {
    const head = doc.querySelector(".page-title")?.textContent.trim();
    if (head) doc.title = TitleWords.join([head, TitleWords.PROGRAM]);
  }

  /** The head and the tab of a machine's page: the machine's name. A name is no word of a language, so the head gives up its key: the next
   *  language leaves it. */
  static machine(doc, name) {
    const head = doc.querySelector(".page-title");
    if (!head || !name) return;
    head.removeAttribute("data-i18n");
    head.textContent = name;
    TitleWords.tab(doc);
  }
}
