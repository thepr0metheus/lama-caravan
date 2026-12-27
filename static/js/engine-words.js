// A package's words of its own (issue #224, docs/engine-packages.md: `[words.name]`, `[words.about]`) as a page says them: in the
// page's language, else in English — the language a package must say them in. The caravan's dictionary has no word of an engine it has
// never seen, so an engine added by link says its name and what it is itself; a package that said none has none, and nothing is made up.
//
// Since #443 a package also says what its engine is good at (`words.benefits`), what it costs (`words.minus`), why a model does not fit it
// (`words.needs`) and what a field it names means (`words.fields.<FIELD>`). The controller puts them in `words` of the engine's row and
// the page reads them here, once, for every place that shows them (#447). A package that said a part has no dictionary word of that part
// (the format refuses both), so reading the package first and the dictionary second costs nothing and drops no word.

export class EngineWords {
  /** The package name first. A legacy row can still carry a reported label or a dictionary key. */
  static label(row, language, say, legacy = "") {
    return EngineWords.of(row?.words?.name, language) || legacy || (row?.labelKey ? say(row.labelKey) : "") || row?.id || "";
  }

  /** What engine `row` is called: the name its owner gave it, else its package's, else the dictionary's; "" where nobody named it — its row holds a note or an
   *  icon alone (#787) — and where there is no row. */
  static called(row, language, say) {
    return row?.name || EngineWords.label(row && { ...row, id: "" }, language, say);
  }

  /** The words `said` ({language: text}) in `language`, else in English; null when the package said none. */
  static of(said, language = "en") {
    if (!said || typeof said !== "object" || Array.isArray(said)) return null;
    const pick = (code) => (typeof said[code] === "string" && said[code] !== "" ? said[code] : null);
    return pick(String(language || "")) ?? pick("en");
  }

  /** What the package of `row` says under `part` (`name`, `about`, `benefits`, `minus`, `needs`) in `language`, else in English. null when it
   *  said none: no words, not an empty text. `fields` is not a text but a map of them, and `field` reads it. */
  static said(row, part, language = "en") {
    return EngineWords.of(row?.words?.[part], language);
  }

  /** What the package of `row` says of the field `field` it names, in `language`, else in English; null when it said none. */
  static field(row, field, language = "en") {
    return EngineWords.of(row?.words?.fields?.[field], language);
  }

  /** One line of `part` (`benefits`, `minus`, `needs`) for a page: the package's words, else the dictionary word its row names
   *  (`<part>Key`, said by `say`), else null — a row that names neither has nothing to say, and the page draws nothing. */
  static line(row, part, language, say) {
    const said = EngineWords.said(row, part, language);
    if (said !== null) return said;
    const key = row?.[`${part}Key`];
    if (typeof key !== "string" || key === "" || typeof say !== "function") return null;
    const word = say(key);
    return typeof word === "string" && word !== "" ? word : null;
  }
}

/** The words the registry rows say of their fields, held for `fieldHelp` (i18n.js): a page learns the rows with the controller's answer
 *  (`setState`, state.js) and replaces them whole with the next one, so a field a package no longer names has no words left. The first row
 *  that names a field says it: the format lets a package say only a field it names, and a field helps once (scripts/check_engine_packages.py). */
export class FieldWords {
  constructor() {
    this.rows = [];
  }

  /** The rows of the registry (`state.runners`); anything but a list is no rows, and a row that is not an object is passed over. */
  register(rows) {
    this.rows = Array.isArray(rows) ? rows.filter((row) => row && typeof row === "object") : [];
  }

  /** What a package says of `field` in `language`, else in English; null when none does. */
  of(field, language = "en") {
    if (typeof field !== "string" || field === "") return null;
    for (const row of this.rows) {
      const said = EngineWords.field(row, field, language);
      if (said !== null) return said;
    }
    return null;
  }
}

export const fieldWords = new FieldWords();
