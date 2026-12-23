import { AliasLineWords } from "./build-values.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { LaunchFields } from "./launch-fields.js";
import { SettingNote } from "./settings-note.js";
import { SettingNumber, ShareScale, WindowScale } from "./settings-scale.js";
import { Icon } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";
import { ValueCombo } from "./value-combo.js";

// The control of a setting in the table of the «Settings» step (issue #752): what its value is typed, picked or pressed in. A row of «Главное» has a
// bigger number and a hand on it beside the box — a slider, «−» and «+» —; any other row has the box alone. Every hand writes the box and says «input» of it
// (settings-hands.js), so the host of the table hears one thing: a word typed into a field. Where the settings may not be edited there is no control,
// and the row says its value in words.
export class SettingField {
  /** The letters of all the variants of a list together that may stand as buttons. More are a list at once, however wide the column is. */
  static LETTERS = 30;

  /** `row`: a SettingRow; `meaning`: what it is among the first ones (settings-main.js), null for a row of no such group; `trained`: the window the model
   *  was trained with, 0 where nobody knows; `hooks`: the attributes the host hears its controls by; `number`: the engine ID; `list`: whether its variants
   *  stood as a list when they were last measured (settings-fit.js). */
  constructor(row, { meaning = null, trained = 0, hooks, number = "", list = false }) {
    Object.assign(this, { row, meaning, trained, hooks, number, list, main: meaning !== null });
  }

  html() {
    const { row } = this;
    if (!row.editable) return `<span class="sf-said${row.shown ? "" : " is-none"}" title="${escapeHtml(row.shown)}"><bdi>${escapeHtml(row.shown || "—")}</bdi></span>`;
    if (row.type === "boolean") return this.buttons([["1", "bvOn", "on"], ["0", "bvOff", "off"]].map(([value, label, said]) => ({ value, label: t(label), note: ValueCombo.noteOf(row.alias, said) })));
    const variants = row.type === "list" ? ValueCombo.listOptions(row.alias, row.command?.choices || [], row.word).filter((one) => !one.unset) : [];
    if (this.main && variants.length && variants.map((one) => one.value).join("").length <= SettingField.LETTERS) {
      return `<div class="sf-either${this.list ? " is-list" : ""}" data-setting-either="${escapeHtml(row.id)}">`
        + `${this.buttons(variants.map((one) => ({ ...one, label: one.value })))}${this.combo()}</div>`;
    }
    const box = ValueCombo.takes(row.alias) ? this.combo() : this.box();
    return this.main ? `${box}${this.hand()}${this.clear()}` : box;
  }

  /** The tip of the box: what may be typed into it, or, for a value with a note of its own, that note. */
  get tip() {
    const { row } = this, { alias } = row, { type, min, max, integer, unit } = alias.template || {};
    const note = ValueCombo.noteOf(alias, row.word);
    if (note) return `${row.word} — ${note}`;
    if (type !== "number" || !(Number.isFinite(min) || Number.isFinite(max))) return AliasLineWords.hint(alias, row.command, this.number);
    const bounds = { min: SettingNumber.spaced(min ?? "…"), max: SettingNumber.spaced(max ?? "…") };
    return `${unit ? `${unit} · ` : ""}${IsolatedWords.text(integer ? "bvBoundsWhole" : "bvBounds", bounds)}`;
  }

  /** What every box of the row carries: the host's name of it, its tip, and what a screen reader says of a value that is refused. */
  get attrs() {
    const { row } = this, described = SettingNote.describes(row);
    return `${this.hooks.control(row.id)} title="${escapeHtml(this.tip)}"${row.refusal ? ' aria-invalid="true"' : ""}${described ? ` aria-describedby="${escapeHtml(described)}"` : ""}`;
  }

  /** What stands in an empty box: the number the launch takes by itself, else that nothing is set. */
  get empty() { return this.row.auto ? SettingNumber.spaced(this.row.auto.word) : this.main ? "—" : t("bvUnset"); }

  /** The word at rest: a number of «Главное» with its thousands apart — under the caret it has none (settings-hands.js) —, any other as it was typed. */
  get rest() { return this.main && this.row.type === "number" ? SettingNumber.spaced(this.row.word) : this.row.word; }

  box() {
    const { row } = this;
    const input = LaunchFields.input({ value: this.rest, placeholder: this.empty, numeric: row.type === "number", attrs: `aria-label="${escapeHtml(row.alias.name)}" ${this.attrs}` });
    return `<span class="sf-box">${input}${this.main ? "" : this.clear()}</span>`;
  }

  combo() {
    return `<div class="sf-list">${ValueCombo.field(this.row.alias, this.row, this.rest, this.attrs, this.empty)}</div>`;
  }

  /** The variants as buttons, and «—» after them: not set, the engine decides. */
  buttons(options) {
    const { row, hooks } = this, unset = { value: "", label: "—", note: t("bvDash") };
    const notes = new Map([...options, unset].map((one) => [String(one.value), one.note || ""]));
    return LaunchFields.segments({ label: row.alias.name, current: row.word, options: [...options, unset],
      attrs: (word) => `${hooks.word(row.id, word)}${notes.get(String(word)) ? ` title="${escapeHtml(notes.get(String(word)))}"` : ""}` });
  }

  /** «×»: takes the value away. Not on a value the caravan gives: there is nothing of the person's to take. */
  clear() {
    const { row } = this;
    if (!row.set || row.from === "caravan") return "";
    return `<button type="button" class="sf-clear" data-setting-clear title="${escapeHtml(t("bvClear"))}" aria-label="${escapeHtml(`${t("bvClear")}: ${row.alias.name}`)}">${Icon.svg("close", 12)}</button>`;
  }

  /** The hand beside the box of «Главное»: the slider of the window and of a share, «−» and «+» of the requests; none for the rest. */
  hand() {
    const { row } = this, { template } = row.alias;
    if (this.meaning === "requests") return this.nudges();
    const scale = this.meaning === "window" ? WindowScale.of(Math.min(this.trained || 0, template?.max ?? Infinity)) : ShareScale.of(template);
    return scale ? this.slider(scale) : "";
  }

  slider(scale) {
    const { row } = this, word = row.stands, at = scale.at(word);
    return `<input type="range" class="sf-slide${word === "" ? " is-unset" : ""}" min="${scale.min}" max="${scale.max}" step="any" value="${at}" data-setting-slide="${scale.name}"`
      + ` style="--sf-at:${(100 * (at - scale.min) / (scale.max - scale.min)).toFixed(2)}%" aria-label="${escapeHtml(row.alias.name)}" aria-valuetext="${escapeHtml(row.shown || t("bvUnset"))}">`;
  }

  /** «−» is shut at the least number and with no value: there is nothing less to ask for. */
  nudges() {
    const { row } = this, n = Number(row.stands), { min = 1, max = Infinity } = row.alias.template || {};
    const press = (by, icon, word, shut) => `<button type="button" data-setting-nudge="${by}" title="${escapeHtml(t(word))}" aria-label="${escapeHtml(`${t(word)}: ${row.alias.name}`)}"${shut ? " disabled" : ""}>${Icon.svg(icon, 12)}</button>`;
    return `<span class="sf-nudge">${press(-1, "minus", "bvLess", !row.stands || !(n > Math.max(1, min)))}${press(1, "add", "bvMore", n >= max)}</span>`;
  }
}
