import { InPlace } from "./in-place.js";
import { HeldControl } from "./held-control.js";
import { t } from "./i18n.js";
import { Icon } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

// The bar under the settings of a saved assembly (issue #652): what of them is not applied, with «Discard» and «Apply». It stood at the end of
// the list, 590 px under what was seen of it; it stands now under the list, outside what scrolls (launch-cell-stage.js `paramsHtml`), at the
// lower edge of what is seen of the block (launch-path.css), so its buttons are on the screen wherever the list is scrolled. Applied, the settings
// are saved, and over a running process they wait for its restart: the bar's place says so for as long as that is so (settings-run.js). The bar of a new
// assembly (issue #752) stands in the same place and says what was changed over a set: its launch takes that as it is. What was changed, and the presses, are
// the hosts' (cell-settings.js, launch-settings-step.js); here is how the bar is drawn, and that it never lies over the field the operator types into.
export class SettingsBar {
  /** The data-t names of the bar (docs/testability.md); data-t-id = the build's key. The bar says dirty, or busy while it saves; the line that
   *  stands in its place says its key of the dictionary. */
  static HOOKS = { dirty: "cell-window-dirty", apply: "cell-window-apply", discard: "cell-window-discard", saved: "cell-window-saved" };
  /** How many names of what is not applied the bar says before "and N more". */
  static NAMED = 3;

  /** The bar of build `key`: the names in `changed`, Discard and Apply; "" while nothing is changed — no bar, and no room kept for it. `running`:
   *  the build keeps the settings it started with until it restarts, and the bar says so. `why`: a value that is not taken, in words: its row may be
   *  scrolled away, so the reason stands here, and there is nothing to apply. `busy`: the question of «Apply» or its save is on its way; `saving`: the
   *  save is. Its words are whole in the tip too: long ones scroll in two lines (fold.css). */
  static html(key, changed, { running = false, busy = false, saving = false, why = "" } = {}) {
    if (!changed.length) return "";
    const k = escapeHtml(String(key)), H = SettingsBar.HOOKS;
    const said = saving ? { html: escapeHtml(t("trainSaving")), text: t("trainSaving") } : SettingsBar.names("cwDirtyText", changed, { why, then: running ? t("cwDirtyRunning") : "" });
    return SettingsBar.barHtml(said, `data-t="${H.dirty}" data-t-id="${k}" data-t-state="${busy ? "busy" : "dirty"}"`,
      SettingsBar.buttonHtml("cwDirtyDiscard", `data-cell-window-discard="${k}" data-t="${H.discard}" data-t-id="${k}"`, { shut: busy })
      + SettingsBar.buttonHtml("cwDirtyApply", `data-cell-window-apply="${k}" data-t="${H.apply}" data-t-id="${k}"`, { main: true, shut: busy || why !== "" }));
  }

  /** The place of a bar, outside what scrolls, `html` in it: empty while nothing waits. It takes the keyboard of a button that is gone from it
   *  (held-control.js). `attrs`: what its host knows it by. */
  static placeHtml(attrs, html) {
    return `<div class="cw-foot" ${attrs} data-setting-foot tabindex="-1" role="group" aria-label="${escapeHtml(t("machineBuildParams"))}">${html}</div>`;
  }

  /** A bar, of a saved assembly or of a new one: what it says, as `names` gives it, and its buttons. */
  static barHtml(said, attrs, buttons) {
    return `<div class="cw-dirty" role="status" ${attrs}><span class="cw-dirty-text" title="${escapeHtml(said.text)}">${said.html}</span>${buttons}</div>`;
  }

  static buttonHtml(word, attrs, { main = false, shut = false } = {}) {
    return `<button type="button" class="cw-btn${main ? " primary" : ""}" ${attrs}${shut ? " disabled" : ""}>${escapeHtml(t(word))}</button>`;
  }

  /** Why the value of `row` is not taken, for a bar that names `n` changes: with its setting, unless it is of the one change the bar has just named. */
  static reason(row, n) { return row.changed && n === 1 ? row.why : `${row.alias.name} — ${row.why}`; }

  /** The words of a bar, as markup and plain: the sentence `key` with the first of the names in its `{fields}` — what stands before them is its head —, and
   *  after it why a value is not taken, else `then`. */
  static names(key, changed, { why = "", then = "" } = {}) {
    const at = "\ue000", more = changed.length - SettingsBar.NAMED;
    const fields = changed.slice(0, SettingsBar.NAMED).join(", ") + (more > 0 ? ` ${t("cwDirtyMore", { n: String(more) })}` : "");
    const sentence = t(key, { fields: at }), [head, end] = sentence.split(at);
    return { text: [sentence.replace(at, fields), why || then].filter(Boolean).join(" "),
             html: `<b>${escapeHtml(head.trim())}</b> <bdi>${escapeHtml(fields)}</bdi>${escapeHtml(end)}${why ? ` <em class="cw-dirty-why">${escapeHtml(why)}</em>` : then ? ` ${escapeHtml(then)}` : ""}` };
  }

  /** What was saved of build `key`: the words of `line`, a key of the dictionary, and no button — the owner's word of 2026-12-22. "" for no line. */
  static savedHtml(key, line) {
    return line ? `<div class="cw-dirty is-saved" role="status" data-t="${SettingsBar.HOOKS.saved}" data-t-id="${escapeHtml(String(key))}" data-t-state="${line}">`
      + `${Icon.svg("done", 14)}<span class="cw-dirty-text">${escapeHtml(t(line))}</span></div>` : "";
  }

  /** Another panel saved the same build. Leave an edit and its focused buttons alone. */
  static dismiss(doc, key) {
    const slot = doc?.querySelector?.("[data-cell-window-foot]");
    if (slot?.dataset.cellWindowFoot === String(key)) SettingsBar.follow(doc, slot, "");
  }

  /** A reading of the board: the line comes or goes. The bar of what is not applied is the form's: its button may be under the hand. */
  static follow(doc, slot, html) {
    if (slot.innerHTML !== html && !slot.querySelector("[data-cell-window-apply]")) SettingsBar.paint(doc, slot, html);
  }

  /** The bar drawn in its slot. It may have come, or grown, over the field being typed into: that field is kept in sight. The keyboard on one of its
   *  buttons stays there, or in the bar's place: the next Tab goes on from beside the buttons (#750). */
  static paint(doc, slot, html) {
    const held = HeldControl.in(doc);
    // A reply can land between pointerdown and click. Preserve the button under the hand.
    if (html && slot.firstElementChild) InPlace.write(slot.firstElementChild, html);
    else slot.innerHTML = html;
    if (held?.bar) held.back(doc);
    SettingsBar.keep(doc);
  }

  /** The question of «Apply» is answered. Its window took the keyboard and leaves it to nobody: it goes back to the bar's place. */
  static answered(doc) { doc?.querySelector?.(HeldControl.BAR)?.focus?.({ preventScroll: true }); }

  /** While the bar stands, the field of the list that has the keyboard is not under it: the list goes by what is hidden of the field, and by
   *  nothing where all of it is seen. */
  static keep(doc) {
    const field = doc?.activeElement;
    if (field?.closest?.("[data-setting-list]") && doc.querySelector?.(`${HeldControl.BAR} > *`)) field.scrollIntoView?.({ block: "nearest" });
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
