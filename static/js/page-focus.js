// The keyboard of the /engines page, moved out of engines-page.js (#677: the page stood at its length ceiling, and this class is not the
// page's reason to change). engines-page.js and the blocks it hands to its views (WeightEndingsView) are its only users.

/** The control the keyboard was on, found again after a drawing writes it anew — an arrow, a button of a row, the search — by the key
 *  it carries (`data-engines-focus`). A control drawn disabled for now (a write on its way) is owed to the next drawing. */
export class PageFocus {
  constructor(doc) {
    this.doc = doc; this.owed = "";
  }

  lost() {
    const at = this.doc.activeElement;
    return !at || at === this.doc.body;
  }

  /** Before a drawing: the key of the control that holds the focus, or the one still owed. */
  take() {
    const key = this.doc.activeElement?.closest?.("[data-engines-focus]")?.getAttribute?.("data-engines-focus") || "";
    return key || (this.lost() ? this.owed : "");
  }

  /** After it: the control again, where the drawing took the focus away. */
  give(key) {
    const at = this.doc.activeElement;
    // A control the drawing shut where it stands: the browser takes the keyboard off it a moment later.
    if (!key || !this.lost()) { this.owed = key && at.disabled ? key : ""; return; }
    this.doc.querySelector?.(`[data-engines-focus="${CSS.escape(key)}"]`)?.focus?.();
    this.owed = this.lost() ? key : "";
  }
}
