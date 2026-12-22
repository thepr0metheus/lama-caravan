// The heads over the list of /models (issue #725). Every row of the list is a grid of its own, so a column cannot size itself to its head: in
// Russian and in Spanish two heads were printed on each other. The page measures what the heads ask in the language and the font it is read in,
// and every row takes it: the columns of models.html (`--cols`) are no narrower.
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class ModelHeads {
  /** The row of heads. One place has one column of sizes, and its icon says whether the place is a library; all places have two. `data-head`: the
   *  heads that may ask more than the numbers under them. */
  static html({ two, library }) {
    const words = (key, icon = "") => `${icon && `${CaravanIcon.html(icon)} `}${escapeHtml(t(key))}`;
    const size = (column, icon, key) => `<span class="mdl-c-size" data-head="${column}">${words(key, icon)}</span>`;
    return `<div class="mdl-row mdl-head" data-t="models-tree-head"><span>${words("mdlColModel")}</span>`
      + `<span class="mdl-c-job">${words("mdlColJob")}</span><span class="mdl-c-window" data-head="window">${words("mdlColWindow")}</span>`
      + `<span class="mdl-c-status">${words("mdlColStatus")}</span>`
      + (two ? size("here", "home", "mdlColHere") + size("library", "library", "mdlColLibrary") : size("size", library ? "library" : "home", "mdlColSize"))
      + `<span class="mdl-c-age" data-head="age">${words("mdlColAge")}</span><span></span></div>`;
  }

  /** Watches the heads of `tree`, drawn just now: what each asks stands on the tree as `--head-<column>` before the browser paints, and is read
   *  again when the row changes — it is not there up to 720 px. */
  static watch(tree) {
    ModelHeads.eye?.disconnect();
    const row = tree.querySelector?.(".mdl-head");
    if (!row) return;
    ModelHeads.eye = new ResizeObserver(() => {
      for (const head of row.querySelectorAll("[data-head]")) tree.style.setProperty(`--head-${head.dataset.head}`, `${ModelHeads.asks(head)}px`);
    });
    ModelHeads.eye.observe(row);
  }

  /** The room a head's words and its icon take, in whole pixels. */
  static asks(head) {
    const words = document.createRange();
    words.selectNodeContents(head);
    return Math.ceil(words.getBoundingClientRect().width);
  }
}
