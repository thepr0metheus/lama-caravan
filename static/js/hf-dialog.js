// The /hf page's own window: a question, or words to read. The window the other pages share (dialogs.js) is written into markup of theirs, which
// this page does not have. Its keyboard is the shared one's (question-keys.js): Tab goes round in the window (#787: it left for the page under it), a key held down through the
// opening or the answer is one press, and the answer gives the keyboard back.
import { hfT } from "./hf-text.js";
import { QuestionKeys } from "./question-keys.js";
import { escapeHtml } from "./utils.js";

class HfDialogKeys extends QuestionKeys {
  static STOPS = "button, .hf-confirm-lines, .hf-confirm-body";

  /** The window on top, null while none stands. */
  get window() { return [...this.doc().querySelectorAll(".hf-confirm-overlay")].at(-1) || null; }
}

// Cancel, a click outside and Escape all answer no. What cannot be taken back has the keyboard on Cancel, as in the shared window.
export class HfDialog {
  constructor(doc) {
    this.doc = doc;
    this.keys = new HfDialogKeys(() => doc).bind();
  }

  /** `lines`: paragraphs between the title and the body; `notice`: words to read, with nothing to answer. */
  confirm(title, body, okLabel = hfT("deleteWord"), danger = true, { lines = [], notice = false } = {}) {
    return new Promise((resolve) => {
      this.keys.spend();
      this.keys.take();
      const overlay = this.doc.createElement("div");
      overlay.className = "hf-confirm-overlay";
      overlay.setAttribute("data-t", "hf-confirm");
      overlay.innerHTML = `<div class="hf-confirm-box" role="dialog" aria-modal="true">`
        + `<div class="hf-confirm-title" dir="auto">${escapeHtml(title)}</div>`
        + (lines.length ? `<div class="hf-confirm-lines">${lines.map((line) => `<p>${escapeHtml(line)}</p>`).join("")}</div>` : "")
        + (body ? `<div class="hf-confirm-body">${escapeHtml(body)}</div>` : "")
        + `<div class="hf-confirm-actions">${notice ? "" : `<button type="button" class="hf-confirm-cancel" data-t="hf-confirm-cancel">${escapeHtml(hfT("cancelWord"))}</button>`}`
        + `<button type="button" class="hf-confirm-ok ${danger ? "danger" : "primary"}" data-t="hf-confirm-ok">${escapeHtml(okLabel)}</button></div></div>`;
      const close = (value) => {
        overlay.remove();
        this.doc.removeEventListener("keydown", onKey, true);
        this.keys.spend();
        this.keys.give();
        resolve(value);
      };
      const onKey = (e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          close(false);
        }
      };
      overlay.addEventListener("click", (e) => { if (e.target === overlay) close(false); });
      overlay.querySelector(".hf-confirm-cancel")?.addEventListener("click", () => close(false));
      overlay.querySelector(".hf-confirm-ok").addEventListener("click", () => close(true));
      this.doc.addEventListener("keydown", onKey, true);
      this.doc.body.appendChild(overlay);
      overlay.querySelector(danger ? ".hf-confirm-cancel" : ".hf-confirm-ok").focus();
    });
  }
}
