import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { ModelText } from "./model-text.js";
import { escapeHtml } from "./utils.js";

// The words a maker recommends its model's parameters in, whole, in a small window over the page (issue #752): the «⋯» of the maker's set opens it, where the
// window of the set had them folded until then. The Model step shows the same text by its first lines (model-text.js).
export class MakerText {
  constructor(doc) { this.doc = doc; }

  open(text) {
    const { doc } = this, name = escapeHtml(t("launchMakerRead")), dialog = doc.createElement("dialog");
    dialog.className = "launch-editor maker-text";
    dialog.setAttribute("data-t", "machine-build-maker-text");
    dialog.setAttribute("aria-label", t("launchMakerRead"));
    dialog.innerHTML = `<header><h2>${name}</h2><button type="button" data-maker-text-close aria-label="${escapeHtml(t("close"))}">${CaravanIcon.html("close")}</button></header>`
      + `<div class="maker-text-words" tabindex="0">${ModelText.wholeHtml(text)}</div>`;
    doc.body.appendChild(dialog);
    // Esc closes it too; whichever way it goes, it leaves the page, and the browser gives the keyboard back to what had it.
    dialog.addEventListener("close", () => dialog.remove());
    dialog.addEventListener("click", ({ target }) => { if (target === dialog || target.closest("[data-maker-text-close]")) dialog.close(); });
    dialog.showModal();
    return dialog;
  }
}
