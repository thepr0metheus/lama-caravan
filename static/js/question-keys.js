// The keyboard of the question window (#confirmOverlay, dialogs.js): the window takes it while a question stands in it and gives it back with the answer; Tab stays
// in the window; and a key held down through the opening or the answer is one press, not many (#772: Enter held on «Start» opened the question and answered it).
// One object for the page, as the window is one. It hears the page's keys, so a window whose opener wrote its fields by itself (an earlier build put back, an account deleted)
// is served as well, and so is every `<dialog>` of the page as to a key held down (#787). A page with a window of its own (hf-dialog.js) has an object of its own for it.
import { UiMenus } from "./ui-menus.js";

export class QuestionKeys {
  /** Where Tab may stop: what is pressed or typed in, and the two texts, which take the keyboard once they are longer than their place: the arrows scroll them. */
  static STOPS = "button, input, select, textarea, #confirmText, #confirmPath";

  /** `doc`: () → the page. */
  constructor(doc) {
    this.doc = doc;
    // `from`: what had the keyboard before the window took it, null where nothing had. `last`: the key that went down last, by its place on the keyboard.
    // `spent`: the keys whose press opened a question or answered it, till they go down anew. `under`: what each key went down on, and the `<dialog>` it stood in at that moment.
    this.from = null; this.last = ""; this.spent = new Set(); this.under = new Map();
  }

  bind() {
    // Before anything on the page hears the key: what is stopped here, nothing hears.
    this.doc().addEventListener("keydown", (event) => this.pressed(event), true);
    this.doc().addEventListener("keydown", (event) => this.tab(event));
    return this;
  }

  /** The window with a question in it, null while it is shut. */
  get window() {
    const overlay = this.doc().getElementById("confirmOverlay");
    return overlay?.hidden === false ? overlay : null;
  }

  /** The press heard last has done its work: a question is open by it, or answered. */
  spend() { this.spent.add(this.last); }

  /** A key goes down, or is held: a browser then presses it again and again, wherever the keyboard is by then. A spent one, or one that is not where it went down, presses
   *  nothing till it goes down anew. */
  pressed(event) {
    if (!event.repeat) { this.last = event.code; this.spent.delete(event.code); this.under.set(event.code, { at: event.target, over: QuestionKeys.over(event.target) }); return; }
    if (!this.spent.has(event.code) && QuestionKeys.stays(this.under.get(event.code), event)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
  }

  /** The `<dialog>` a control stands in, null in none. */
  static over(at) { return at?.closest?.("dialog") ?? null; }

  /** Whether a held key is still where it went down, on `from`: in the same `<dialog>` or in none, and Enter, which presses, on the same control — drawn anew, it is the one of the same
   *  hook and row. Enter held on a button opened its window, pressed the ✕ there, which has the keyboard first, and opened the window again, as long as it was held (#787); a window that
   *  goes on to a question of its own was led there and back the same way. The `<dialog>` is the one of the first press: a window that draws itself anew on every letter has put another
   *  field in the place of that one by the next, and a field off the page stands in no window. */
  static stays(from, { key, target }) {
    const named = (at) => at?.dataset?.t && `${at.dataset.t} ${at.dataset.tId ?? ""}`;
    if (!from || from.over !== QuestionKeys.over(target)) return false;
    return key !== "Enter" || from.at === target || (!!named(from.at) && named(from.at) === named(target));
  }

  /** Tab goes round in the window: the page under it is covered, and nothing of it is to be pressed unseen. */
  tab(event) {
    if (event.key !== "Tab" || event.defaultPrevented || !this.window) return;
    event.preventDefault();
    this.take();
    const stops = [...this.window.querySelectorAll(this.constructor.STOPS)];
    if (event.shiftKey) stops.reverse();
    const at = stops.indexOf(this.doc().activeElement);
    // The next one that takes the keyboard: the browser gives it to nothing hidden or shut, and to no text that fits.
    [...stops.slice(at + 1), ...stops.slice(0, at + 1)].find((el) => { el.focus(); return this.doc().activeElement === el; });
  }

  /** What has the keyboard now gets it back with the answer. Where the window has it already, a question opened over another one, what was remembered stays. */
  take() {
    const { activeElement: at, body } = this.doc();
    if (at && at !== body && !this.window?.contains(at)) this.from = at;
  }

  /** The question is answered: the keyboard goes back, and the page scrolls nowhere for it. */
  give() {
    const { from } = this;
    this.from = null;
    if (from) this.stands(from)?.focus({ preventScroll: true });
  }

  /** `from` as it stands on the page by now: itself, or what a drawing wrote in its place, by its hook and its row. The item of a menu that closed over it gives way to
   *  the menu's button, as after Escape. Null where the page has no such thing any more. */
  stands(from) {
    const { t, tId } = from.dataset;
    const at = from.isConnected ? from : [...this.doc().querySelectorAll(`[data-t="${CSS.escape(t)}"]`)].find((el) => el.dataset.tId === tId) || null;
    return at && (UiMenus.buttonOver(at) || at);
  }
}
