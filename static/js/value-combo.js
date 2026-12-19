// The field of a value on the build form that offers the values the alias has words for (#692): a list's variants, and the hints of a number,
// a file or a text, each with its note. It is a combobox of the pattern the screen readers know — a field, a button, a listbox of options —,
// and it takes the keys: the arrows move over the options, Enter takes the active one, Escape closes the list and leaves the window as it is,
// Tab closes the list and goes on. A list is chosen, never typed; a number, a file or a text may also be typed, and its own value stays as
// typed. What is chosen reaches the form the way a typed value does: the field says "input" (`CellSettings.onInput`). Which option is open
// and which is active live here, not in the DOM, because the tab is drawn again after every value (`CellSettings.paint`).
import { Icon } from "./ui-parts.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class ValueCombo {
  /** The list that is open (`id` of the alias, "" for none) and its active option (-1: none). */
  static state = { id: "", active: -1 };

  /** The note of `word` in an alias's rows, "" for none. */
  static noteOf(alias, word) {
    return (alias?.valueNotes || []).find((row) => row.value === word)?.note || "";
  }

  /** The note of a value, as a line of its own: the value in bold, then the words. "" when the value has none. */
  static noteHtml(alias, word, label) {
    const note = ValueCombo.noteOf(alias, word);
    return note ? `<div class="vc-note" data-t="value-note"><b>${escapeHtml(label)}</b> — ${escapeHtml(note)}</div>` : "";
  }

  /** Whether the row of this alias is a combo: a list always, a number, a file or a text when it has hints. */
  static takes(alias) { return alias.template?.type === "list" || !!alias.valueNotes?.length; }

  /** The combo of a row of the build form: a list's variants with their notes, or the hints of a number, a file or a text, to pick or to type over. */
  static field(alias, row, word, attrs) {
    const list = alias.template?.type === "list";
    return ValueCombo.html({ id: alias.id, kind: list ? "list" : "free", word, options: list ? ValueCombo.listOptions(alias, row.command?.choices || [], word) : alias.valueNotes,
      label: alias.name, own: list ? "" : t("bvComboOwn"), attrs, numeric: alias.template?.type === "number" });
  }

  /** The note under the value of a row that is no combo: a switch's (its word on or off said in bold), or a row said in words. */
  static under(alias, word, edited) {
    const switched = alias.template?.type === "boolean";
    const shown = switched ? ({ 1: "on", 0: "off" })[word] || "" : word;
    if (!shown || (!switched && edited)) return "";
    return ValueCombo.noteHtml(alias, shown, switched ? t(shown === "on" ? "bvOn" : "bvOff") : shown);
  }

  /** The options of a list for a row: «not set», each variant, and the word the value has when no variant says it. */
  static listOptions(alias, choices, word) {
    const named = [...choices];
    if (word && !named.includes(word)) named.push(word);
    return [{ value: "", note: "", unset: true }, ...named.map((value) => ({ value, note: ValueCombo.noteOf(alias, value) }))];
  }

  /** The field. `kind` "list" is readonly and offers «not set»; "free" is typed into and offers `own` under its options. `attrs` is what the
   *  caller's handlers bind by (the input's `id` among them). */
  static html({ id, kind, word, options, label, own = "", attrs = "", numeric = false }) {
    const open = ValueCombo.state.id === id;
    const k = escapeHtml(String(id));
    const at = open ? ValueCombo.state.active : -1;
    const chosen = options.findIndex((one) => one.value === word);
    const said = (one) => (one.unset ? t("bvUnset") : one.value);
    const items = options.map((one, i) => `<li id="vc-opt-${k}-${i}" role="option" aria-selected="${i === chosen}"`
      + ` class="vc-opt${i === chosen ? " is-on" : ""}${i === at ? " is-active" : ""}" data-vc-index="${i}" data-vc-value="${escapeHtml(one.value)}">`
      + `<span class="vc-val${one.unset ? " is-unset" : ""}">${escapeHtml(said(one))}</span><span class="vc-hint">${escapeHtml(one.note)}</span>`
      + `<span class="vc-check" aria-hidden="true">${i === chosen ? Icon.svg("done", 14) : ""}</span></li>`).join("");
    const input = `<input type="text" class="am-input vc-input" value="${escapeHtml(String(word ?? ""))}" role="combobox" aria-haspopup="listbox"`
      + ` aria-expanded="${open}" aria-controls="vc-list-${k}" aria-autocomplete="none" aria-label="${escapeHtml(label)}"`
      + `${open && at >= 0 ? ` aria-activedescendant="vc-opt-${k}-${at}"` : ""}${kind === "list" ? ` readonly placeholder="${escapeHtml(t("bvUnset"))}"` : ""}`
      + `${numeric ? ' inputmode="decimal"' : ""} autocomplete="off" spellcheck="false" ${attrs}>`;
    const foot = kind === "free" && own ? `<div class="vc-foot" data-t="value-combo-own">${escapeHtml(own)}</div>` : "";
    const note = ValueCombo.noteHtml({ valueNotes: options }, word, word);
    return `<div class="vc${open ? " is-open" : ""}" data-value-combo="${k}" data-vc-kind="${kind}" data-t="value-combo">`
      + `<div class="vc-field">${input}<button type="button" class="vc-toggle" tabindex="-1" data-vc-toggle aria-label="${escapeHtml(t("bvComboOpen", { name: label }))}">${Icon.svg("down", 16)}</button></div>`
      + `<div class="vc-pop"${open ? "" : " hidden"}><ul id="vc-list-${k}" role="listbox" aria-label="${escapeHtml(label)}">${items}</ul>${foot}</div>${note}</div>`;
  }

  // ── what is open: the state, and the part of the page that shows it ─────────────────────────────────

  static roots(doc) { return [...(doc?.querySelectorAll?.("[data-value-combo]") || [])]; }
  static rootOf(doc, el) { return el?.closest?.("[data-value-combo]") || ValueCombo.roots(doc).find((root) => root.dataset.valueCombo === ValueCombo.state.id) || null; }

  /** Writes the state into the combos on the page: the list shown or hidden, the active option marked and named for a screen reader. */
  static sync(doc) {
    for (const root of ValueCombo.roots(doc)) {
      const open = root.dataset.valueCombo === ValueCombo.state.id;
      const input = root.querySelector(".vc-input"), pop = root.querySelector(".vc-pop");
      if (pop) pop.hidden = !open;
      root.classList?.toggle("is-open", open);
      input?.setAttribute("aria-expanded", String(open));
      const options = [...root.querySelectorAll('[role="option"]')];
      options.forEach((option, i) => option.classList.toggle("is-active", open && i === ValueCombo.state.active));
      const active = open ? options[ValueCombo.state.active] : null;
      if (active) { input?.setAttribute("aria-activedescendant", active.id); active.scrollIntoView?.({ block: "nearest" }); }
      else input?.removeAttribute("aria-activedescendant");
    }
  }

  static open(doc, root, active) { ValueCombo.state = { id: root.dataset.valueCombo, active }; ValueCombo.sync(doc); }
  static close(doc) { ValueCombo.state = { id: "", active: -1 }; ValueCombo.sync(doc); }

  /** An option taken: its value goes into the field, the list closes, and the form hears it as a typed value. */
  static pick(doc, option) {
    const root = ValueCombo.rootOf(doc, option), input = root?.querySelector(".vc-input");
    if (!input) return;
    ValueCombo.close(doc);
    input.value = option.dataset.vcValue;
    input.dispatchEvent(new Event("input", { bubbles: true }));
  }

  // ── the keys and the clicks, delegated from the document ─────────────────────────────────────────────

  /** The document's listeners, once: the keys before the window's own Escape, a press that keeps the field's focus, a click outside. */
  static bind(doc) {
    doc.addEventListener("keydown", (e) => ValueCombo.onKey(e, doc), true);
    doc.addEventListener("mousedown", (e) => { if (e.target?.closest?.('[data-value-combo] [role="option"], [data-vc-toggle]')) e.preventDefault(); });
    doc.addEventListener("click", (e) => ValueCombo.onClick(e, doc));
  }

  /** True when the key was the combo's own. Escape is its own only while the list is open. */
  static onKey(e, doc) {
    const input = e.target;
    const root = input?.closest?.("[data-value-combo]");
    if (!root || !input.matches?.(".vc-input")) return false;
    const options = [...root.querySelectorAll('[role="option"]')];
    const open = ValueCombo.state.id === root.dataset.valueCombo;
    const at = ValueCombo.state.active;
    const move = (to) => { e.preventDefault(); ValueCombo.open(doc, root, Math.max(0, Math.min(options.length - 1, to))); return true; };
    switch (e.key) {
      case "ArrowDown": return open ? move(at + 1) : move(Math.max(0, options.findIndex((o) => o.classList.contains?.("is-on") || input.value === o.dataset.vcValue)));
      case "ArrowUp": return open ? move(at - 1) : move(Math.max(0, options.findIndex((o) => input.value === o.dataset.vcValue)));
      case "Home": return open ? move(0) : false;
      case "End": return open ? move(options.length - 1) : false;
      case "Enter":
        if (!open) { if (root.dataset.vcKind !== "list") return false; e.preventDefault(); ValueCombo.open(doc, root, Math.max(0, options.findIndex((o) => input.value === o.dataset.vcValue))); return true; }
        e.preventDefault();
        if (options[at]) ValueCombo.pick(doc, options[at]); else ValueCombo.close(doc);
        return true;
      case "Escape":
        if (!open) return false;
        e.preventDefault(); e.stopPropagation(); e.stopImmediatePropagation?.();
        ValueCombo.close(doc);
        return true;
      case "Tab":
        if (open) ValueCombo.close(doc);
        return false;
      default: return false;
    }
  }

  /** A click: an option takes, the button or a list's field opens and shuts, and anywhere else shuts the list. */
  static onClick(e, doc) {
    const target = e.target;
    const option = target?.closest?.('[role="option"]');
    if (option) return ValueCombo.pick(doc, option);
    const root = target?.closest?.("[data-value-combo]");
    if (!root) { if (ValueCombo.state.id) ValueCombo.close(doc); return undefined; }
    const toggle = target.closest("[data-vc-toggle]") || (root.dataset.vcKind === "list" && target.closest?.(".vc-input"));
    if (!toggle) return undefined;
    if (ValueCombo.state.id === root.dataset.valueCombo) ValueCombo.close(doc);
    else {
      const options = [...root.querySelectorAll('[role="option"]')], input = root.querySelector(".vc-input");
      ValueCombo.open(doc, root, Math.max(0, options.findIndex((o) => input.value === o.dataset.vcValue)));
      input?.focus?.({ preventScroll: true });
    }
    return undefined;
  }
}
