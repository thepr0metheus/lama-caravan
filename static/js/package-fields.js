// The cell form's fields for a package whose runner follows its own start line. Each field is named by the package's own words for it
// (`words.fields`, EngineWords.field), else by the field itself, and typed as plain words: the page reads no meaning of the dictionary for
// them (#651 step 5.4c), so the form waits for nothing and guesses no kind, list or bounds the engine never said.
import { CellConfig } from "./cell-config.js";
import { EngineWords } from "./engine-words.js";
import { lang, t } from "./i18n.js";
import { $, api, escapeHtml } from "./utils.js";

export class PackageFields {
  static #panels = new WeakMap();

  static at(prefix) {
    const box = $(prefix + "packageFields");
    if (!box) return null;
    if (!this.#panels.has(box)) this.#panels.set(box, new PackageFields(prefix, box));
    return this.#panels.get(box);
  }

  /** Shared controls keep their place outside the package's fields. */
  static existing(row, field) {
    return field === "ENV" || field === "MODEL_NAME" || field === row.page?.field || field === this.pickedField(row);
  }

  static pickedField(row) {
    return row?.sharedPicker === "source" ? row.modelField : null;
  }

  constructor(prefix, box) {
    this.prefix = prefix;
    this.box = box;
    this.drafts = new Map();
    this.view = null;
  }

  input(field) {
    return this.box.querySelector(`[data-package-field="${CSS.escape(field)}"]`);
  }

  values() {
    const values = { ...this.drafts.get(this.view?.runner) };
    for (const input of this.box.querySelectorAll("[data-package-field]")) {
      const field = input.dataset.packageField;
      if (input.value || Object.hasOwn(values, field)) values[field] = input.value;
    }
    return values;
  }

  show(row, runner, config, kept) {
    if (config) {
      this.drafts.clear();
      this.view = null;
    } else if (this.view) {
      if (this.view.row === row && this.view.runner === runner) return;
      this.drafts.set(this.view.runner, this.values());
    }
    const start = CellConfig.packageStart(row);
    const view = { row, runner, start, notice: null };
    this.view = view;
    this.box.innerHTML = "";
    if (start && !start.unreadable) {
      if (config) {
        const own = CellConfig.startFields(start).filter((field) => Object.hasOwn(config, field));
        this.drafts.set(runner, Object.fromEntries(own.map((field) => [field, config[field]])));
      }
    } else if (kept && (!row || start?.unreadable)) {
      view.notice = { key: "loadingEllipsis" };
      api("/api/engine-catalog").then((catalog) => {
        const engine = catalog?.engines?.find((entry) => entry.id === runner && entry.package === "link");
        const reason = engine?.unreadable || start?.unreadable;
        view.notice = reason ? { key: "enginesBandUnreadable", error: reason }
          : { key: engine ? "packageStartAbsent" : "packageRunnerAbsent", runner };
        this.draw(view);
      }, () => {
        view.notice = start?.unreadable ? { key: "enginesBandUnreadable", error: start.unreadable }
          : { key: "enginesPageUnread" };
        this.draw(view);
      });
    }
    this.draw(view);
  }

  /** A late catalog reply belongs only to the view that requested it. */
  draw(view = this.view) {
    if (!view || this.view !== view) return;
    const { notice, row, start } = view;
    const values = this.values();
    const fields = start && !start.unreadable ? CellConfig.startFields(start).filter((field) => !PackageFields.existing(row, field))
      .map((field) => this.field(row, field, values[field])).join("") : "";
    this.box.innerHTML = notice ? `<p class="field-note" role="status">${escapeHtml(t(notice.key, notice))}</p>` :
      fields ? `<div class="field-grid">${fields}</div>` : "";
    this.box.hidden = !this.box.innerHTML;
  }

  /** One field of the package's start line: its label the package's words for it in the page's language, else the field's own name;
   *  its input plain words, EXTRA_ARGS in a box of lines. An empty field says nothing, and the line takes its default. */
  field(row, field, value = "") {
    const label = EngineWords.field(row, field, lang) || field;
    const id = escapeHtml(this.prefix + "package-" + field);
    const name = escapeHtml(field);
    const attrs = `id="${id}" data-package-field="${name}"`;
    const words = escapeHtml(String(value));
    const control = field === "EXTRA_ARGS" ? `<textarea ${attrs} rows="3">${words}</textarea>` : `<input type="text" ${attrs} value="${words}">`;
    return `<div class="field" data-field="${name}"><div class="label-row"><label for="${id}">${escapeHtml(label)}</label></div>${control}</div>`;
  }
}
