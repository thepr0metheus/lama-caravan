import { HeldControl } from "./held-control.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

// The bar under the settings of a saved assembly (issue #652): what of them is not applied, with «Discard» and «Apply». It stood at the end of
// the list, 590 px under what was seen of it; it stands now under the list, outside what scrolls (launch-cell-stage.js `paramsHtml`), at the
// lower edge of what is seen of the block (launch-path.css), so its buttons are on the screen wherever the list is scrolled. Applied over a
// running process, the settings wait for its restart: the bar's place says so for as long as that process runs (settings-run.js). What is not
// applied, and the presses, are the tab's (cell-settings.js CellSettings); here is how the bar is drawn, and that it never lies over the field
// the operator types into.
export class SettingsBar {
  /** The data-t names of the bar (docs/testability.md); data-t-id = the build's key. The bar says dirty, or busy while it saves; the line that
   *  stands in its place says its key of the dictionary. */
  static HOOKS = { dirty: "cell-window-dirty", apply: "cell-window-apply", discard: "cell-window-discard", saved: "cell-window-saved" };
  /** How many names of what is not applied the bar says before "and N more". */
  static NAMED = 4;

  /** The bar of build `key`: the names in `changed`, Discard and Apply; "" while nothing is changed — no bar, and no room kept for it. `running`:
   *  the build keeps the settings it started with until it restarts, and the bar says so. Its words are whole in the tip too: long ones
   *  scroll in two lines (fold.css). */
  static html(key, changed, { running = false, busy = false } = {}) {
    if (!changed.length) return "";
    const k = escapeHtml(String(key));
    const H = SettingsBar.HOOKS;
    const more = changed.length - SettingsBar.NAMED;
    const fields = changed.slice(0, SettingsBar.NAMED).join(", ") + (more > 0 ? ` ${t("cwDirtyMore", { n: String(more) })}` : "");
    const words = escapeHtml(t("cwDirtyText", { fields }) + (running ? ` ${t("cwDirtyRunning")}` : ""));
    const button = (hook, attr, cls, word) => `<button type="button" class="cw-btn${cls}" ${attr}="${k}" data-t="${hook}" data-t-id="${k}"${busy ? " disabled" : ""}>`
      + `${escapeHtml(t(word))}</button>`;
    return `<div class="cw-dirty" role="status" data-t="${H.dirty}" data-t-id="${k}" data-t-state="${busy ? "busy" : "dirty"}">`
      + `<span class="cw-dirty-text" title="${words}">${words}</span>`
      + button(H.discard, "data-cell-window-discard", "", "cwDirtyDiscard") + button(H.apply, "data-cell-window-apply", " primary", "cwDirtyApply") + "</div>";
  }

  /** What was saved of build `key` and waits for its restart: the words of `line`, a key of the dictionary, and no button — the owner's word of
   *  2026-12-22. "" for no line. */
  static savedHtml(key, line) {
    return line ? `<div class="cw-dirty" role="status" data-t="${SettingsBar.HOOKS.saved}" data-t-id="${escapeHtml(String(key))}" data-t-state="${line}">`
      + `<span class="cw-dirty-text">${escapeHtml(t(line))}</span></div>` : "";
  }

  /** A reading of the board: the line comes or goes. The bar of what is not applied is the form's: its button may be under the hand. */
  static follow(doc, slot, html) {
    if (slot.innerHTML !== html && !slot.querySelector("[data-cell-window-apply]")) SettingsBar.paint(doc, slot, html);
  }

  /** The bar drawn in its slot. It may have come, or grown, over the field being typed into: that field is kept in sight. The keyboard on one of its
   *  buttons stays there, or in the bar's place: the next Tab goes on from beside the buttons (#750). */
  static paint(doc, slot, html) {
    const held = HeldControl.in(doc);
    slot.innerHTML = html;
    if (held?.bar) held.back(doc);
    SettingsBar.keep(doc);
  }

  /** The question of «Apply» is answered. Its window took the keyboard and leaves it to nobody: it goes back to the bar's place. */
  static answered(doc) { doc?.querySelector?.(HeldControl.BAR)?.focus?.({ preventScroll: true }); }

  /** While the bar stands, the field of the list that has the keyboard is not under it: the list goes by what is hidden of the field, and by
   *  nothing where all of it is seen. */
  static keep(doc) {
    const field = doc?.activeElement;
    if (field?.closest?.("[data-stage-list]") && doc.querySelector?.("[data-cell-window-foot] > *")) field.scrollIntoView?.({ block: "nearest" });
  }

  /** Once: a press on a field half under the bar brings the whole of it in sight; a press on anything else moves nothing. «▾» of another row and a
   *  value of its list leave the keyboard where it was (value-combo.js), it may be in a field scrolled far away: brought back, that field would take
   *  the row from under the hand. At the click, not at the focus: a list that goes between the press and its release would choose the words of the
   *  field. Tab scrolls by itself, past the room the page keeps for the bar. */
  static bind(doc) {
    doc.addEventListener("click", ({ target }) => {
      if (target === doc.activeElement && target.matches?.("input, select, textarea")) SettingsBar.keep(doc);
    });
  }
}
