// The owner's engine marks on a model (rust/crates/admin/src/models/notes.rs, ModelEngines; issue #23, the owner: "чтобы я видел, на каком
// движке я пометку делал, на каком её лучше запускать"). Several engines at once, one set for all a model's quants, kept by its folder as its
// description is. The icons and names are the runner registry's rows, read WITH the marks (/api/model-notes "runners"), so every page draws
// the same set the same way and no page keeps a registry of its own. The rows carry the owner's engine note too (issue #52), and the word of
// an engine's own description (issue #143): a hover says the name and what is said of the engine, by the one rule of engine-note.js. One rule for what a mark is called and drawn, on every page that shows
// one: /hf does not load the shared dictionary, so a page hands in its own words. A model with no marks draws nothing: no mark is no opinion.
import { EngineMark } from "./engine-mark.js";
import { LibraryPath } from "./library-path.js";
import { EngineNote } from "./engine-note.js";
import { EngineWords } from "./engine-words.js";
import { escapeHtml } from "./utils.js";

export class ModelEngines {
  /** The rows the marks are drawn with: the registry's id, icon and name. A reading that brought none has no vocabulary. */
  static rows(runners) {
    return Array.isArray(runners) ? runners.filter((row) => row && typeof row.id === "string" && row.id !== "") : [];
  }

  /** The marks on a model's folder in the controller's map: the ids the rows name, in the order kept, each once. Anything else there is no mark. */
  static of(engines, model, rows) {
    const said = model && Object.prototype.hasOwnProperty.call(engines || {}, model) ? engines[model] : null;
    if (!Array.isArray(said)) return [];
    const known = ModelEngines.rows(rows);
    const out = [];
    for (const id of said) {
      if (known.some((row) => row.id === id) && !out.includes(id)) out.push(id);
    }
    return out;
  }

  /** The marks of the model a path of the library lies in. */
  static ofPath(engines, path, rows) {
    return ModelEngines.of(engines, new LibraryPath(path).model(), rows);
  }

  /** What a press leaves: the engine pressed joins the set, or leaves it when it was already there. */
  static pressed(current, id) {
    const kept = Array.isArray(current) ? current : [];
    return kept.includes(id) ? kept.filter((one) => one !== id) : [...kept, id];
  }

  /** The marks as a list shows them: one badge an engine, its name in hover and label; nothing when none. */
  static markHtml(model, engines, rows, words, language) {
    const kept = ModelEngines.of(engines, model, rows);
    if (!kept.length) return "";
    const known = ModelEngines.rows(rows);
    const name = escapeHtml(String(model));
    const marks = kept.map((id) => known.find((row) => row.id === id));
    const labels = marks.map((row) => EngineWords.label(row, language, words));
    const badges = marks.map((row, at) => {
      const said = escapeHtml(EngineNote.join(labels[at], EngineNote.of(row, words)));
      return `<span class="model-engine" data-t="model-engine" data-t-id="${name}:${row.id}" title="${said}" aria-label="${said}">${EngineMark.from(row).html()}</span>`;
    }).join("");
    const title = escapeHtml(`${words("modelEnginesTitle")}: ${labels.join(", ")}`);
    return `<span class="model-engines" data-t="model-engines" data-t-id="${name}" title="${title}" aria-label="${title}">${badges}</span>`;
  }

  /** How many grey toggles the row shows folded when the model has no marks (issue #48); hover or focus opens the whole row. */
  static FOLDED = 3;

  /** Which toggles a row of `known` engines shows folded for a model marked for `kept` (issue #48, the owner: «изначально показывай его коротким
   *  где то в 3 первых серых… если же уже какой то выбрали - тогда показывай только выбранных»). The rule of the drawing and of the row written
   *  in place after a press (issue #187) — one place, so a press cannot leave the row showing what another rule had folded. */
  static fold(kept, known) {
    return kept.length ? kept.slice() : known.slice(0, ModelEngines.FOLDED);
  }

  /** The buttons that set them: one an engine of the registry, pressed while the model is marked for it. `hook` the attribute a test finds
   *  them by, spelled whole where it is given (scripts/testability_names.py reads it there), `cls` the box's class where a page places it.
   *  No rows, no buttons: a page that did not read the vocabulary offers no marks it cannot draw.
   *  Folded (issue #48, the owner: «изначально показывай его коротким где то в 3 первых серых, а при наведении - покажи весь ряд… если же уже
   *  какой то выбрали - тогда показывай только выбранных»), the row shows the marks set, or the first FOLDED when none; hover or focus opens
   *  the whole row over the layout, the folded place kept by a hidden sizer so nothing shifts. One renderer for every page that shows it. */
  static buttonsHtml(model, engines, rows, words, { cls = "", hook = "", language } = {}) {
    const known = ModelEngines.rows(rows);
    if (!known.length) return "";
    const name = escapeHtml(String(model));
    const kept = ModelEngines.of(engines, model, rows);
    const label = escapeHtml(words("modelEnginesTitle"));
    const shown = new Set(ModelEngines.fold(kept, known.map((row) => row.id)));
    const one = (row) => {
      const said = escapeHtml(EngineNote.join(EngineWords.label(row, language, words), EngineNote.of(row, words)));
      const on = kept.includes(row.id);
      return `<button type="button" class="model-engine-btn${on ? " is-on" : ""}${shown.has(row.id) ? " is-shown" : ""}" aria-pressed="${on}" data-model-engine="${row.id}" data-model-engine-for="${name}"`
        + ` ${hook} data-t-id="${name}:${row.id}" title="${said}" aria-label="${said}">${EngineMark.from(row).html()}</button>`;
    };
    const sizer = known.filter((row) => shown.has(row.id)).map((row) => `<span class="model-engine-btn" aria-hidden="true">${EngineMark.from(row).html()}</span>`).join("");
    // The box names its model, so a press can find the row again and write it in place (`markRow`, issue #187).
    return `<span class="${escapeHtml(cls)} model-engines-fold" data-model-engines-for="${name}"><span class="model-engines-sizer" aria-hidden="true">${sizer}</span>`
      + `<span class="model-engines-row" role="group" aria-label="${label}">${known.map(one).join("")}</span></span>`;
  }

  /** A button's look when the model's marks are `engines`: pressed, or not. The fold of the row it stands in is not its business (`markRow`). */
  static mark(button, engines) {
    const kept = Array.isArray(engines) ? engines : [];
    const on = kept.includes(button.dataset.modelEngine);
    button.classList?.toggle?.("is-on", on);
    button.setAttribute?.("aria-pressed", String(on));
  }

  /** A row of toggles written anew where it stands, for a model whose marks are `engines` (issue #187): the pressed state AND the fold, by the
   *  rule the drawing used. Writing only the pressed state was the defect: a fold hides the toggles it does not show, so the mark the operator
   *  had just made stayed among the hidden ones while the row kept the grey trio it was drawn with — and a list narrowed to one work is never
   *  drawn again, so the choice looked as if it had not taken. The hidden sizer keeps the folded place of the row and is written with it, or the
   *  row would shift when hover opens it. `box` is a fold's span, the buttons it holds stand in the order they were drawn in. Whether the row is
   *  hidden by a filter or not makes no difference: what the marks are is written either way. */
  static markRow(box, engines) {
    const buttons = [...(box?.querySelectorAll?.(".model-engines-row [data-model-engine]") || [])];
    if (!buttons.length) return false;
    const kept = Array.isArray(engines) ? engines : [];
    const shown = new Set(ModelEngines.fold(kept, buttons.map((button) => String(button.dataset?.modelEngine ?? ""))));
    for (const button of buttons) {
      ModelEngines.mark(button, kept);
      button.classList?.toggle?.("is-shown", shown.has(String(button.dataset?.modelEngine ?? "")));
    }
    const sizer = box?.querySelector?.(".model-engines-sizer");
    if (sizer) sizer.innerHTML = buttons.filter((button) => shown.has(String(button.dataset?.modelEngine ?? "")))
      .map((button) => `<span class="model-engine-btn" aria-hidden="true">${button.innerHTML ?? ""}</span>`).join("");
    return true;
  }
}
