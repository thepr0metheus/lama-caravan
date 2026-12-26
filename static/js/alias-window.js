import { CaravanIcon } from "./caravan-icons.js";
// A window of /params and /engines (#649): one modal `<dialog>` with a title, a body, a foot and a ✕, opened over the page and closed by
// ✕, «Escape» or its own cancel button. The window draws nothing of its own: the caller hands it the markup of its body and its foot, and
// the presses and changes inside it come back to the caller's `on` handlers by the `data-*` the caller wrote. One window stands at a time;
// the next one replaces the first. (The page's one confirm — appConfirm — stays for the plain yes/no; this is for a window with fields.)
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class AliasWindow {
  constructor(doc) { this.doc = doc; this.dialog = null; }

  get isOpen() { return !!this.dialog?.open; }

  /** `click` that hears one press of a double click. For a window with steps: the next one may draw its button where the pressed one stood, as in a low window, and the second press
   *  would answer what nobody has read. */
  static single(click) { return (target, event) => { if (!(event.detail > 1)) click(target, event); }; }

  /**
   * `title`: its words, `body`/`foot`: markup, `hook`: its `data-t` and `closeHook` the ✕'s (each written whole by the caller, so the registry of hooks finds it), `cls`: the caller's own class, `click(target, event)`, `change(target)`
   * and `input(target)`: what the caller does with a press, a finished change and a typed character inside the window,
   * `closed()`: called once when the window goes (by any way).
   */
  open({ title, body, foot = "", hook, closeHook, cls = "", click = null, change = null, input = null, closed = null }) {
    this.close();
    const dialog = this.doc.createElement("dialog"); this.dialog = dialog; this.closedFn = closed;
    dialog.className = `launch-editor alias-window ${cls}`.trim();
    dialog.setAttribute("data-t", hook);
    dialog.innerHTML = `<form method="dialog" data-alias-window-form=""><header><h2 dir="auto">${escapeHtml(title)}</h2>`
      + `<button type="button" data-win-close aria-label="${escapeHtml(t("close"))}" data-t="${closeHook}">${CaravanIcon.html("close")}</button></header>`
      + `<div class="alias-window-body" data-win-body>${body}</div><footer data-win-foot>${foot}</footer></form>`;
    this.doc.body.appendChild(dialog);
    dialog.addEventListener("submit", (event) => event.preventDefault());
    dialog.addEventListener("click", (event) => {
      if (event.target.closest("[data-win-close]")) return this.close();
      click?.(event.target, event);
    });
    dialog.addEventListener("change", (event) => change?.(event.target));
    dialog.addEventListener("input", (event) => input?.(event.target));
    dialog.addEventListener("cancel", (event) => { event.preventDefault(); this.close(); });
    dialog.showModal();
    return dialog;
  }

  /** The body and the foot drawn again (the window stays open, so a choice in it shows its consequence). */
  paint({ body, foot }) {
    if (!this.dialog) return;
    if (body !== undefined) this.dialog.querySelector("[data-win-body]").innerHTML = body;
    if (foot !== undefined) this.dialog.querySelector("[data-win-foot]").innerHTML = foot;
  }

  find(selector) { return this.dialog?.querySelector(selector) || null; }

  close() {
    const dialog = this.dialog, closed = this.closedFn;
    this.dialog = null; this.closedFn = null;
    if (!dialog) return;
    dialog.close?.(); dialog.remove();
    closed?.();
  }
}
