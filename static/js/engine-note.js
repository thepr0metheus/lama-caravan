// What an engine's hover says (issue #52, the owner: «в движках добавь поле куда могу пометки о движке написать… надо когда я на движки
// навожу мышь - чтобы я видел это описание»). One rule for every place an engine is shown — the builder's shelf, the
// engine-icon rows of /models, /machine and /hf: the name, and the owner's note on the next line when there is one. No note is name only,
// as before: never an empty line, never a drawn "no description". The note itself lives once, with the engine catalog entry by its
// Permanent ID (rust/crates/admin/src/domain/engine_catalog.rs); this module only joins what the rows already carry. It keeps no i18n:
// /hf hands in its own words, so the rule takes the name already said and stays free of the shared dictionary.
//
// The cell window's engine tab (issue #53) reads the same note by `noteOf`: the one reading of the rows the /api/model-notes answer
// already carries, so the tab and the hover cannot tell two stories about one engine. What counts as a note is `isNote`, asked by both.
//
// Until the owner writes his note, an engine whose runner has a description of its own says that one (issue #143: InferSSD's card said
// «no description has been added» where an operator needs to know it takes a whole card): the rows name it by its word (`noteKey`,
// rust RunnerRow.note_key), and a page says it in its own words (`ownWords`). `of` is the one answer for every place: the owner's note,
// else the engine's own description, else nothing.
import { EngineWords } from "./engine-words.js";

export class EngineNote {
  /** Only a non-empty string is a note: null, undefined, "" and anything not a string are absence, never a drawn emptiness. */
  static isNote(note) {
    return typeof note === "string" && note !== "";
  }

  /** The name, plus the note when there is one. No note is the name alone, as before. */
  static join(name, note) {
    return EngineNote.isNote(note) ? `${name}\n${note}` : name;
  }

  /** The row of engine `id` among the rows a page read (the /api/model-notes "runners" answer, or the engine catalog's), or null. */
  static rowOf(rows, id) {
    return (Array.isArray(rows) ? rows : []).find((one) => one && one.id === id) || null;
  }

  /** The rows a page names the engines by and reads their notes from: the registry's `rows`, joined with the notes (null while nobody read them), each called as
   *  the owner named it in the catalog, and after them the catalog's of an engine the registry has no row of — its name, its icon and its note are with its
   *  catalog entry alone (issue #748: an engine only its ID names). */
  static rows(rows, catalog) {
    if (!Array.isArray(rows)) return null;
    const listed = Array.isArray(catalog) ? catalog : [];
    return [...rows.map((row) => ({ ...row, name: EngineNote.rowOf(listed, row?.id)?.name })), ...listed.filter((one) => !EngineNote.rowOf(rows, one?.id))];
  }

  /** Whether nobody can say what the note of engine `id` is (issue #772): it has a row in neither of the two lists, and one of them is not read. The note of an
   *  engine only its ID names is with its entry of the `catalog` alone, and a catalog not read is no «no note»: a box opened empty over a note is saved over
   *  it. `rows` are the registry's, or the two joined (`rows`). */
  static unread(rows, catalog, id) {
    return !Array.isArray(rows) || !(Array.isArray(catalog) || EngineNote.rowOf(rows, id));
  }

  /** The owner's note of engine `id`, wherever it is kept: "" for none, null while nobody can say (`unread`). */
  static kept(rows, catalog, id) {
    return EngineNote.unread(rows, catalog, id) ? null : EngineNote.noteOf(EngineNote.rows(rows, catalog), id) ?? "";
  }

  /** The owner's note of engine `id` from the registry rows (the one store, issue #52), or null when there is none. The rows are the
   *  /api/model-notes "runners" answer with the note joined by Permanent ID; a reading that brought no rows, or a row that states no
   *  note, is absence — null, not an empty text and not a guess. */
  static noteOf(rows, id) {
    const row = EngineNote.rowOf(rows, id);
    return EngineNote.isNote(row?.note) ? row.note : null;
  }

  /** The engine's own description in the page's `words` (issue #143): the word its row names, `noteKey`. null when the row names none,
   *  or the words do not know it — a page that keeps a small dictionary of its own (/hf) says the name alone, as before, and the word
   *  itself is never drawn as text. A package added by link (issue #224) says what it is in its own words (`words.about`), which a page
   *  that names its `language` says in it, else in English. */
  static ownWords(row, words, language = "") {
    const key = row?.noteKey;
    if (!EngineNote.isNote(key) || typeof words !== "function") return language ? EngineWords.of(row?.words?.about, language) : null;
    const said = words(key);
    return EngineNote.isNote(said) && said !== key ? said : null;
  }

  /** What is said of an engine under its name, wherever it is shown: the owner's note, else its own description, else null. */
  static of(row, words, language = "") {
    return EngineNote.isNote(row?.note) ? row.note : EngineNote.ownWords(row, words, language);
  }

  /** The paragraphs of a note, as its writer broke it into lines; none of a note that is not there. */
  static lines(note) {
    return EngineNote.isNote(note) ? note.split("\n").map((line) => line.trim()).filter(Boolean) : [];
  }
}
