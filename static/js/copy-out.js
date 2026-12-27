// The part of the question window that gives words away and leaves the window where it is (dialogs.js `appCopies`, #786): a button for each of them, what the clipboard has by now said
// over the buttons, and a line under them. A client's key is shown once: a window shut by the first copy would take the key away, and the second thing to copy with it.
import { t } from "./i18n.js";
import { $, copyText, escapeHtml } from "./utils.js";

export class CopyOut {
  /** `copies`: [{label, text, said}], the first one behind the window's main button; `copy(text)`: whether the text is in the clipboard now; `note`: the line under the buttons, "" for none. */
  constructor({ copies, copy = copyText, note = "" }) {
    Object.assign(this, { copies, copy, shut: false, overlay: $("confirmOverlay") });
    const main = $("confirmDelete"), actions = main.parentNode;
    main.insertAdjacentHTML("beforebegin", copies.slice(1).map((one, at) => `<button type="button" class="dlg-copy" data-copy="${at + 1}" data-t="confirm-copy">${escapeHtml(one.label)}</button>`).join(""));
    // The place of these words is there from the start: a button that moved under a double click would give away the other thing.
    actions.insertAdjacentHTML("beforebegin", `<p class="dlg-said" role="status" data-t="confirm-said"></p>`);
    if (note) actions.insertAdjacentHTML("afterend", `<p class="dlg-note" data-t="confirm-note">${escapeHtml(note)}</p>`);
    this.parts = [...this.overlay.querySelectorAll(".dlg-copy, .dlg-said, .dlg-note")];
    this.overlay.querySelectorAll(".dlg-copy").forEach((button) => { button.onclick = () => this.take(Number(button.dataset.copy)); });
    // A press beside the window shuts a question; here it would take away what is shown nowhere again, so the page does not hear it.
    this.beside = (event) => { if (event.target === this.overlay) event.stopImmediatePropagation(); };
    this.overlay.addEventListener("click", this.beside, true);
  }

  /** The words of `copies[at]` into the clipboard, and what came of it said in the window: words that did not go stand there, to be selected by hand. */
  async take(at) {
    const { text, said } = this.copies[at], from = document.activeElement, copied = await this.copy(text);
    if (this.shut) return;
    // On a page without HTTPS the words are copied out of a field of their own (utils.js `copyText`), which takes the keyboard with it.
    if (document.activeElement === document.body) from.focus({ preventScroll: true });
    const line = this.overlay.querySelector(".dlg-said");
    line.textContent = copied ? said : t("sysCopyFailed");
    line.dataset.tone = copied ? "" : "refused";
    $("confirmPath").textContent = copied ? "" : text;
  }

  /** The window is shut, or another question stands in it: nothing of this one is left, its own words too. */
  close() {
    this.shut = true;
    this.parts.forEach((part) => part.remove());
    this.overlay.removeEventListener("click", this.beside, true);
    $("confirmPath").textContent = "";
    $("confirmText").textContent = "";
  }
}
