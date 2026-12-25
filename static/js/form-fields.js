// Which fields of a build its form shows, by the build's engine. The form puts its panels away by this (llama-edit.js `applyCellKindUI`), and the windows of
// /engines ask it before they name a field to a person (engine-version-need.js, #760): a build may keep words in a field that its form has no input for — the
// own words of a build put on an engine with its own start line, the variables of a llama.cpp one —, and nobody finds it there.
import { CellConfig } from "./cell-config.js";
import { numericFields, toggleFields } from "./constants.js";
import { cellKindOf, runnerRegistry, takesVariables, usesLlamaConfig } from "./llama-edit.js";

export class FormFields {
  /** What the panel of a typed command holds. */
  static TYPED = new Set(["COMMAND", "WORKDIR", "HEALTH_PATH"]);

  /** What the tabs of llama.cpp hold: the build's own words among the rest. */
  static TABBED = new Set([...numericFields, ...toggleFields, "MMPROJ_FILE", "CHAT_TEMPLATE_FILE"]);

  /** `runner`: the engine's id; `row`: its row in the registry, none for an engine the caravan's code does not describe. */
  constructor(runner, row) { Object.assign(this, { runner, row }); }

  static of(runner) { return new FormFields(runner, runnerRegistry().find((one) => one.id === runner)); }

  /** The typed command. */
  get command() { return cellKindOf(this.runner) === "command"; }

  /** The tabs of llama.cpp. */
  get tabs() { return usesLlamaConfig(this.runner); }

  /** The start line of a package whose fields are drawn one by one (package-fields.js); null for any other engine. */
  get line() {
    const start = CellConfig.packageStart(this.row);
    return start && !start.unreadable ? start : null;
  }

  /** The variables of the start. */
  get variables() { return takesVariables(this.runner) || !!this.line; }

  /** The engine's own: its model with the files beside it, and what its start line names. An engine with no row has the shared picker of a model alone. The pickers
   *  of a picture reader and of a draft are the tabs' own: an engine with neither the tabs nor a start line of its package takes one into its panel where it reads
   *  such a file and does not find it beside the model by itself (`ownCompanions`). */
  get own() {
    const found = this.row?.ownCompanions ?? [], taken = (field) => !CellConfig.packageStart(this.row) && !found.includes(field);
    const files = (this.row?.modelFiles ?? []).filter((field) => !FormFields.TABBED.has(field) || taken(field));
    return [this.row ? this.row.modelField : "MODEL_FILE", ...files, ...(this.line ? CellConfig.startFields(this.line) : [])];
  }

  /** Whether the form has an input for `field`, one a path can be typed in: the numbers and the choices of an engine's own panel are not told here. */
  shows(field) {
    return field === "MODEL_NAME" || (field === "ENV" && this.variables) || (this.command && FormFields.TYPED.has(field)) || (this.tabs && FormFields.TABBED.has(field)) || this.own.includes(field);
  }
}
