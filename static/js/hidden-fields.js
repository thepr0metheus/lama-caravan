import { HiddenWords } from "./hidden-words.js";

/** A field that shows the reader's word in the place of a hidden value (issue #772). A tab may be an administrator's one moment and a viewer's the next, and what
 *  is typed beside that word is the reader's edit of the word, not of the value: such a field is not typed into until the value itself has come. */
export class HiddenFields {
  /** Stops every edit of such a field of `doc` before it is made: a key, a paste, a cut, a drop. The field looks as it does to a viewer, whose fields are
   *  all shut, and its text can still be selected and copied. */
  static watch(doc) {
    doc.addEventListener("beforeinput", (event) => { if (HiddenWords.among(event.target?.value)) event.preventDefault(); }, true);
  }
}
