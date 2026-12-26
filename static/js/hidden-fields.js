import { HiddenWords } from "./hidden-words.js";

/** A field that shows the reader's word in the place of a hidden value (issue #772). A tab may be an administrator's one moment and a viewer's the next, and what
 *  is typed beside that word is the reader's edit of the word, not of the value: such a field is not typed into until the value itself has come. */
export class HiddenFields {
  /** Only the question about a note shares the note editor's rule. The next question uses the same input. */
  static async note(answer) {
    const field = globalThis.document?.getElementById?.("confirmInput");
    field?.setAttribute?.("data-editing-note", "");
    try { return await answer; }
    finally { field?.removeAttribute?.("data-editing-note"); }
  }

  /** Stops every edit of such a field of `doc` before it is made: a key, a paste, a cut, a drop. The field looks as it does to a viewer, whose fields are
   *  all shut, and its text can still be selected and copied. */
  static watch(doc) {
    doc.addEventListener("beforeinput", (event) => {
      const field = event.target;
      // A note is free text. A pasted mark must be removable after a refused save.
      if (field?.matches?.(".nsd-note-input, [data-editing-note]")) return;
      if (HiddenWords.among(field?.value)) event.preventDefault();
    }, true);
  }
}
