import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { SavedNow } from "./saved-now.js";
import { SettingRow } from "./settings-model.js";
import { SettingNumber } from "./settings-scale.js";
import { escapeHtml } from "./utils.js";

// What stands beside the field of a setting (issue #752). One place, and the first that has something to say has it: why the value is not taken; what
// somebody else saved meanwhile (saved-now.js, #750); the value before the person's change, with the model's advice beside it where it is not taken; that
// advice; else what the setting is, after where its value came from.
export class SettingNote {
  static id(id) { return `setting-note-${id}`; }

  /** The id of the words that describe the box to a screen reader: why it is refused, or what is saved now; "" for none of these. */
  static describes(row) {
    return row.refusal ? SettingNote.id(row.id) : row.met !== undefined ? SavedNow.id(row.id) : "";
  }

  /** `main`: the row stands in «Главное», where the source of a value is said too — elsewhere the head of its group says it; `name`: the build's key. */
  constructor(row, { main = false, hooks, name = "" }) {
    Object.assign(this, { row, main, hooks, name });
  }

  get kind() {
    const { row } = this;
    if (row.refusal) return "refused";
    if (row.met !== undefined) return "met";
    if (row.changed) return "was";
    return row.advised ? "advice" : "";
  }

  /** Where the value came from, as the first words of the explanation; "" where that is nothing to say. */
  get source() {
    const { row } = this;
    if (row.taken) return t("bvAdviceTaken");
    if (row.byItself) return t(row.auto.note);
    const word = SettingRow.SOURCES[row.from];
    return word && this.main ? t(word) : "";
  }

  html() {
    const { row, kind } = this;
    const body = {
      refused: () => IsolatedWords.html(row.refusal.key, { min: SettingNumber.spaced(row.refusal.min), max: SettingNumber.spaced(row.refusal.max) }, row.refusal),
      met: () => SavedNow.html(this.name, row.id, SavedNow.words(row.words(row.met))),
      was: () => `<span class="sn-was" title="${escapeHtml(IsolatedWords.text("bvWas", { v: row.was }))}">${IsolatedWords.html("bvWas", { v: row.was })}</span>${row.advised ? this.advice() : ""}`,
      advice: () => this.advice(),
      "": () => escapeHtml(row.barred ? t(row.barred) : [this.source, row.brief].filter(Boolean).join(" ")),
    }[kind];
    const tip = kind === "" ? row.tip : kind === "refused" ? row.why : "";
    return `<span class="sr-note${kind ? ` is-${kind}` : ""}" id="${escapeHtml(SettingNote.id(row.id))}"${tip ? ` title="${escapeHtml(tip)}"` : ""}>${body()}</span>`;
  }

  /** The advice the row does not have yet, and the press that takes it. The words alone where the settings may not be edited. */
  advice() {
    const { row } = this, words = IsolatedWords.html("bvAdvice", { v: row.words(row.advice) });
    if (!row.editable) return `<span class="sn-advice">${words}</span>`;
    return `<button type="button" class="sn-advice" ${this.hooks.advice(row.id)} title="${escapeHtml(t("bvAdviceTip"))}">${words} · <u>${escapeHtml(t("bvAdviceTake"))}</u></button>`;
  }
}
