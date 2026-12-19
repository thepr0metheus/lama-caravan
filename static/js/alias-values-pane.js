// The rows that say what each value of an alias is for, in the editor of /params (#692). One kind of row for each kind of value: a list has a
// row per variant in the tab of its engine ID — its words (`commands[E].choices`) and the note of the word, which is the alias's and the
// same in every tab —, a number, a file or a text has hints at the alias (a value the build form offers and a note of it), and a switch has
// its two constant rows. The pane draws and reads what is typed into the draft (`AliasDraft`); it decides nothing of the alias's rules —
// the controller checks every value by the alias's own template, and the page only names what would stop it first (`noteProblem`).
import { AliasCatalog } from "./alias-catalog.js";
import { AliasDraft } from "./alias-draft.js";
import { Icon } from "./ui-parts.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class AliasValuesPane {
  /** The data-t names of the rows (docs/testability.md): a box by its field, a button by its act. */
  static HOOKS = {
    choice: "alias-note-choice", "choice-note": "alias-note-choice-note", hint: "alias-note-hint", "hint-note": "alias-note-hint-note", switch: "alias-note-switch",
    "choice-add": "alias-note-choice-add", "choice-remove": "alias-note-choice-remove", "hint-add": "alias-note-hint-add", "hint-remove": "alias-note-hint-remove",
  };

  constructor(editor) { this.editor = editor; }

  get draft() { return this.editor.draft; }
  get off() { return this.editor.admin ? "" : " disabled"; }

  /** The words a role needs among the variants of a list (`requiredChoices`): their rows cannot be renamed or taken out. */
  needed() {
    const d = this.draft, need = d.role && d.type === "list" ? this.editor.catalog.roleTemplate(d.role)?.requiredChoices : null;
    return need || [];
  }

  /** The box of a row. A word of a list holds 80 characters, a note 400: the controller takes no more. */
  input(field, at, value, label, extra = "") {
    const max = field === "choice" ? AliasDraft.WORD_MAX : AliasDraft.NOTE_MAX;
    return `<input type="text" class="alias-vinput" data-alias-notes-field="${field}" data-alias-notes-at="${escapeHtml(String(at))}" value="${escapeHtml(value)}"`
      + ` maxlength="${max}" aria-label="${escapeHtml(label)}" autocomplete="off" spellcheck="false" data-t="${AliasValuesPane.HOOKS[field]}"${extra}>`;
  }

  button(act, at, label, icon, tone = "") {
    return `<button type="button" class="alias-vbtn${tone}" data-alias-notes-act="${act}"${at === "" ? "" : ` data-alias-notes-at="${escapeHtml(String(at))}"`}`
      + ` title="${escapeHtml(label)}" aria-label="${escapeHtml(label)}" data-t="${AliasValuesPane.HOOKS[act]}">${Icon.svg(icon, 16)}</button>`;
  }

  /** The head of the columns; `shared` marks the comment as one for every engine ID. */
  head(shared) {
    const mark = shared ? ` <span class="alias-shared" title="${escapeHtml(t("paramsNotesSharedTip"))}" data-t="alias-note-shared">${escapeHtml(t("paramsNotesShared"))}</span>` : "";
    return `<div class="alias-vhead" aria-hidden="true"><span>${escapeHtml(t("paramsNotesValue"))}</span><span>${escapeHtml(t("paramsNotesNote"))}${mark}</span></div>`;
  }

  add(act, full) {
    return this.editor.admin ? `<button type="button" class="alias-vadd" data-alias-notes-act="${act}" data-t="${AliasValuesPane.HOOKS[act]}"${full ? " disabled" : ""}>${Icon.svg("add", 14)} ${escapeHtml(t("paramsNotesAdd"))}</button>` : "";
  }

  /** The rows of the variants of engine ID `number`, for a list; "" for another kind of value. */
  choicesHtml(number) {
    const d = this.draft;
    if (d.type !== "list") return "";
    const need = this.needed(), role = AliasCatalog.roleName(d.role);
    const rows = (d.typed[number]?.choices || []).map((word, at) => {
      const locked = need.includes(word.trim());
      const tail = !this.editor.admin ? "" : locked
        ? `<span class="alias-vlock" title="${escapeHtml(t("paramsNotesLocked", { role }))}" data-t="alias-note-lock">${Icon.svg("locked", 16)}</span>`
        : this.button("choice-remove", at, t("paramsNotesRemove"), "close");
      const blank = word.trim() === "";
      return `<div class="alias-vrow" data-t="alias-value-row">${this.input("choice", at, word, t("paramsNotesValue"), locked ? " readonly" : this.off)}`
        + `${this.input("choice-note", at, d.noteOf(word.trim()), t("paramsNotesNote"), blank ? " disabled" : this.off)}${tail}</div>`;
    }).join("");
    return `<div class="alias-values" data-t="alias-values-list"><h4>${escapeHtml(t("paramsValuesHead"))}</h4>${this.head(true)}${rows}${this.add("choice-add", d.choicesFull(number))}`
      + `<p class="alias-hint">${escapeHtml(t("paramsNotesHelpList"))}</p></div>`;
  }

  /** The block of the alias, above the tabs: a switch's two rows, the hints of a number, a file or a text; "" for a list or no type. */
  html() {
    const d = this.draft;
    if (d.type === "boolean") {
      const rows = ["on", "off"].map((word) => `<div class="alias-vrow is-fixed" data-t="alias-value-row"><span class="alias-vfixed">${escapeHtml(t(word === "on" ? "bvOn" : "bvOff"))}</span>`
        + `${this.input("switch", word, d.noteOf(word), t("paramsNotesNote"), this.off)}</div>`).join("");
      return `<div class="alias-values" data-t="alias-values-switch"><h4>${escapeHtml(t("paramsSwitchHead"))}</h4>${this.head(false)}${rows}<p class="alias-hint">${escapeHtml(t("paramsNotesHelpSwitch"))}</p></div>`;
    }
    if (!["number", "file", "text"].includes(d.type)) return "";
    const rows = d.notes.map((row, at) => `<div class="alias-vrow" data-t="alias-value-row">${this.input("hint", at, row.value, t("paramsNotesValue"), this.off)}`
      + `${this.input("hint-note", at, row.note, t("paramsNotesNote"), this.off)}${this.editor.admin ? this.button("hint-remove", at, t("paramsNotesRemove"), "close") : ""}</div>`).join("");
    return `<div class="alias-values" data-t="alias-values-hints"><h4>${escapeHtml(t("paramsHintsHead"))}</h4>${this.head(false)}${rows}${this.add("hint-add", d.hintsFull)}`
      + `<p class="alias-hint">${escapeHtml(t("paramsNotesHelpHints"))}</p></div>`;
  }

  /** What stops «Save» in the rows, said under them. */
  problemHtml() {
    const problem = this.draft?.noteProblem;
    return problem ? `<p class="alias-hint alias-bad" role="alert" data-t="alias-notes-problem">${escapeHtml(t(problem.key, { value: problem.value }))}</p>` : "";
  }

  /** A box of a row typed into the draft. A word that was changed moves its note: the box beside it says the note of the new word. */
  input_(el) {
    const max = el.dataset.aliasNotesField === "choice" ? AliasDraft.WORD_MAX : AliasDraft.NOTE_MAX, clean = AliasDraft.line(el.value, max);
    if (clean !== el.value) el.value = clean;
    const d = this.draft, field = el.dataset.aliasNotesField, at = el.dataset.aliasNotesAt, tab = this.editor.tab;
    if (field === "choice") {
      d.renameChoice(tab, Number(at), el.value);
      const note = el.closest?.(".alias-vrow")?.querySelector?.('[data-alias-notes-field="choice-note"]');
      if (note) { note.value = d.noteOf(el.value.trim()); note.disabled = el.value.trim() === "" || !this.editor.admin; }
    } else if (field === "choice-note") d.setNote((d.typed[tab]?.choices || [])[Number(at)].trim(), el.value);
    else if (field === "switch") d.setNote(at, el.value);
    else if (field === "hint") d.setHint(Number(at), "value", el.value);
    else if (field === "hint-note") d.setHint(Number(at), "note", el.value);
  }

  /** A press of «+» or of a row's remove: true when the rows change shape and are to be drawn again. */
  press(button) {
    const d = this.draft, act = button.dataset.aliasNotesAct, at = Number(button.dataset.aliasNotesAt);
    if (act === "choice-add") d.addChoice(this.editor.tab);
    else if (act === "choice-remove") d.removeChoice(this.editor.tab, at);
    else if (act === "hint-add") d.addHint();
    else if (act === "hint-remove") d.removeHint(at);
    else return false;
    return true;
  }
}
