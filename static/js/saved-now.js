import { BuildAliasValues } from "./build-values.js";
import { secretFields, toggleFields } from "./constants.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { escapeHtml } from "./utils.js";

// «Currently saved: 2048»: what a setting is saved as at this moment, while the person's own word stands in it not applied and somebody else has saved
// another one (issue #750; which settings these are, build-edit.js `met` says). Under the setting for as long as the two differ: «Apply» writes the
// person's word over the saved one, «Discard» shows the saved one.
export class SavedNow {
  /** The words for the saved `word`; "" is no value saved. A secret is never written out. */
  static words(word, { secret = false } = {}) {
    if (word === "") return t("bvSavedNone");
    return secret ? t("bvSavedOther") : IsolatedWords.text("bvSavedNow", { v: typeof word === "boolean" ? t(word ? "bvOn" : "bvOff") : BuildAliasValues.word(word) });
  }

  /** The id of the words of `name`, for the control they describe. */
  static id(name) { return `saved-now-${name}`; }

  /** `name`: the alias's ID, the field's name or «engine-id»; `key` the build's. */
  static html(key, name, words) {
    return `<span class="bv-saved-now" id="${escapeHtml(SavedNow.id(name))}" data-saved-now="${escapeHtml(name)}" data-t="cell-settings-saved-now"`
      + ` data-t-id="${escapeHtml(`${key}:${name}`)}">${escapeHtml(words)}</span>`;
  }

  /** The words under the engine's fields, which no drawing writes (`editor`, the one node of them): put under each field of `met` — its name to its
   *  saved word —, and taken from any other. */
  static under(editor, key, met) {
    for (const note of editor?.querySelectorAll?.("[data-saved-now]") || []) if (!Object.hasOwn(met, note.dataset.savedNow)) SavedNow.drop(editor, note);
    for (const [field, word] of Object.entries(met)) {
      const control = editor?.querySelector?.(`#tr-${field}`), old = editor?.querySelector?.(`[data-saved-now="${field}"]`);
      const words = SavedNow.words(toggleFields.includes(field) && word !== "" ? word === "1" : word, { secret: secretFields.includes(field) });
      if (old) old.textContent = words;
      else control?.closest("[data-field], .model-file-field, .runner-field, label, div")?.insertAdjacentHTML("beforeend", SavedNow.html(key, field, words));
      control?.setAttribute("aria-describedby", SavedNow.id(field));
    }
  }

  static drop(editor, note) {
    editor.querySelector(`#tr-${note.dataset.savedNow}`)?.removeAttribute("aria-describedby");
    note.remove();
  }
}
