// Who names a model file, by the marks the controller says them with (`References::owners`, rust/crates/admin/src/models/gc.rs): an assembly by its machine and its number,
// «machine:cell», and the controller's own launch config by a word of the wire. That one is no assembly, and a person does not know the word: a page has words of its
// own for it (issue #772).
import { IsolatedWords } from "./isolated-words.js";

export class ModelOwners {
  /** The mark of the controller's own launch config. */
  static OWN_CONFIG = "legacy";

  /** `marks`: as an answer says them; nothing where it says nothing of them. */
  constructor(marks) {
    const all = marks || [];
    this.cells = all.filter((mark) => mark !== ModelOwners.OWN_CONFIG);
    this.ownConfig = this.cells.length < all.length;
  }

  /** What says an assembly's mark in the words `answer` has for it (`assemblies`, rust/crates/admin/src/models/gc/called.rs): its name and its machine. A mark the answer has none
   *  for is said as it came: that assembly was saved since, or is gone. */
  static by(answer) { return (mark) => answer?.assemblies?.[mark] || mark; }

  /** The assemblies as `name` says a mark, two of one name said once. */
  names(name) { return [...new Set(this.cells.map(name))]; }

  /** The same in one line, for a sentence of a page. */
  line(name) { return IsolatedWords.mark(this.names(name).join(", ")); }
}
