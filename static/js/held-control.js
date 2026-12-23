// The control of a saved assembly's settings the keyboard stands on, found again after its part of the page was written anew (#750). The list's own
// drawing (cell-settings.js `keepFocus`) and the board's (machine-models.js `patchBuild`, machine-head.js MachinePanes, both through launch-path.js
// LaunchKeys) write markup over the control the person is at: the keyboard would fall to the page, and the next Tab would start from its top.
export class HeldControl {
  /** Where these controls stand: the settings of a build, the engine's fields in them included. */
  static ROOM = "[data-cell-settings-view]";
  /** The place of the bar under them, «Discard» and «Apply» (settings-bar.js). It keeps the keyboard for a button that is gone, or waits for an answer. */
  static BAR = "[data-cell-window-foot]";
  /** The engine's fields: one node moved into the settings and never written, so a control in it is itself after a drawing. */
  static MOVED = "#cellEditor";

  /** The control that has the keyboard, or null: none of the settings and of their bar, or one that nothing names — the search of the engine IDs' grid
   *  keeps its own caret (model-fits.js FitPicker). */
  static in(doc) {
    const el = doc?.activeElement, bar = !!el?.closest?.(HeldControl.BAR);
    if (!bar && !el?.closest?.(HeldControl.ROOM)) return null;
    const { t, tId, cellSettingsValue: value, cellSettingsWord: word } = el.dataset || {};
    // A segment of a switch is named by its alias and the word it writes, any other press by its hook and its row.
    const same = word !== undefined ? (one) => one.cellSettingsValue === value && one.cellSettingsWord === word : t && tId ? (one) => one.t === t && one.tId === tId : null;
    return bar || el.id || same || el.closest(HeldControl.MOVED) ? new HeldControl(el, same, bar) : null;
  }

  constructor(el, same, bar) {
    this.el = el;
    this.same = same;
    this.bar = bar;
    this.caret = typeof el.selectionStart === "number" ? [el.selectionStart, el.selectionEnd] : null;
    this.typed = typeof el.value === "string" ? el.value : null;
  }

  /** The control as the drawing has it: itself, or the one named as it is; the bar's place for a button of the bar that is gone, or may not be pressed. */
  again(doc) {
    if (this.el.isConnected) return this.el;
    if (this.el.id) return doc.getElementById?.(this.el.id);
    const presses = [...(doc.querySelectorAll?.(`${this.bar ? HeldControl.BAR : HeldControl.ROOM} button`) || [])];
    return presses.find((one) => !one.disabled && this.same?.(one.dataset)) || (this.bar ? doc.querySelector?.(HeldControl.BAR) : null);
  }

  /** The keyboard given back, with the caret — and with the text the hand typed, where the drawing says the same value without the spaces at its edges
   *  (a value is read trimmed): the space typed before the next word stays in the box. A value another hand wrote meanwhile is as it was drawn.
   *  A field filled again where it stands kept the keyboard and lost the caret; one nobody wrote is left alone. False, and nothing done, for a
   *  control the drawing has no more. */
  back(doc) {
    const again = this.again(doc);
    if (!again) return false;
    if (this.typed !== null && again.value !== this.typed && again.value === this.typed.trim()) again.value = this.typed;
    const kept = again === doc.activeElement;
    if (!kept) again.focus?.({ preventScroll: true });
    if (this.caret && !(kept && again.selectionStart === this.caret[0] && again.selectionEnd === this.caret[1])) again.setSelectionRange?.(this.caret[0], this.caret[1]);
    return true;
  }
}
