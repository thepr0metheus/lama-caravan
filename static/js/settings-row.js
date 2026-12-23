import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { SettingField } from "./settings-field.js";
import { SettingNote } from "./settings-note.js";
import { escapeHtml } from "./utils.js";

// One setting in the table of the «Settings» step (issue #752): its star, its name, its field, its explanation and its words in the launch command, on one
// line of one height. What does not fit ends with «…» and is whole in the tip. The row is the same for a saved assembly and for a new one: what a host
// hears of it are its own hooks.
export class SettingsRow {
  /** `row`: a SettingRow; `meaning`: what it is among the first ones, null for a row of another group; `table`: what the whole table was given
   *  (settings-table.js); `away`: the search has not found it. */
  constructor(row, meaning, table, { away = false } = {}) {
    Object.assign(this, { row, meaning, table, away, main: meaning !== null });
  }

  /** What the look of the row goes by: whether it says a value of its own, a switch that is off, a number that comes by itself, or nothing. */
  get look() {
    const { row } = this;
    if (row.value === false) return "off";
    if (row.set) return "set";
    return row.auto ? "auto" : "none";
  }

  html() {
    const { row, table, main } = this, { hooks } = table, line = this.lineHtml();
    const cls = ["setting-row", `is-${this.look}`, main && "is-main", row.changed && "is-changed", !line && "is-wide", this.away && "is-away"].filter(Boolean).join(" ");
    const field = new SettingField(row, { meaning: this.meaning, trained: table.trained, hooks, number: table.number, list: table.lists.has(row.id) });
    return `<div class="${cls}" data-setting-row="${escapeHtml(row.id)}" data-setting-type="${row.type}" data-in-place="${escapeHtml(row.id)}" ${hooks.row(row)}>`
      + `<span class="sr-star">${table.star(row)}</span><b class="sr-name" title="${escapeHtml(row.tip)}"><bdi>${escapeHtml(row.alias.name)}</bdi></b>`
      + `<div class="sr-field">${field.html()}</div>${new SettingNote(row, { main, hooks, name: table.key }).html()}${line}</div>`;
  }

  /** Its words in the launch command, as the controller built it. A value the command says nothing of is said so. While nobody has built the command, and
   *  where the controller does not tell which setting a word is of, the alias's own words stand here, and the tip says what they are: the number in them
   *  is left open. "" where there is nothing to say: no value. */
  lineHtml() {
    const { row } = this;
    if (row.line?.length) {
      const words = row.line.join(" ");
      return `<code class="sr-line" dir="ltr" title="${escapeHtml(words)}">${escapeHtml(words)}</code>`;
    }
    if (!row.set || row.refusal) return "";
    if (row.line || !row.pattern) return `<span class="sr-line is-silent">${escapeHtml(t("bvWritesNothing"))}</span>`;
    return `<code class="sr-line is-pattern" dir="ltr" title="${escapeHtml(IsolatedWords.text("bvPatternTip", { words: row.pattern }))}">${escapeHtml(row.pattern)}</code>`;
  }
}
