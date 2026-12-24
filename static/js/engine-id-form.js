// What a person fills in to make an engine ID or to reassign one (#649, step 2): the engine, the rule of its version, a name, and for a
// new ID the command to start from. EngineIdChoices says which engines and versions can be chosen; EngineIdForm holds the choice and
// writes it as the body POST /api/engine-ids/{preview,put} reads. An engine that comes with no package versions has no version to
// choose — its ID has «none» — and the form never offers a rule it would be refused for.
import { EngineGroups } from "./engine-groups.js";
import { t } from "./i18n.js";

export class EngineIdChoices {
  /** `engines`: the catalog's rows (/api/engine-catalog); `folders`: an engine's id → the versions of it the machines report (EngineInstalled.folders). */
  constructor({ engines = () => [], folders = () => [] } = {}) { Object.assign(this, { engines, folders }); }

  /** The engines an ID can stand on: the ones added to the caravan (a runner of the registry, a package added by link). With `all`, after them, those it can
   *  still add: an engine without an engine ID has no row in the table to be added from (#760). */
  list({ all = false } = {}) {
    const rows = this.engines().filter((row) => EngineGroups.engine(row)), added = rows.filter((row) => row.added !== false);
    const option = (row) => ({ id: row.id, label: row.added === false ? t("engineIdsNotAdded", { engine: EngineGroups.label(row) }) : EngineGroups.label(row), pin: this.pin(row) });
    return [...added, ...all ? rows.filter((row) => row.added === false) : []].map(option);
  }

  row(id) { return this.engines().find((row) => row.id === id) || null; }

  label(id) { const row = this.row(id); return row ? EngineGroups.label(row) : String(id || ""); }

  /** The version the package of `row` pins, "" for an engine that comes with none (its ID has no version). */
  pin(row) { return row?.version ? String(row.version) : ""; }

  /** The versions an «exact» ID can stand on: the package's own first, then the ones a machine holds whole (the controller refuses a
   *  version no machine has a folder of), then the ones the package names past its pin. */
  versions(id) {
    const row = this.row(id), seen = new Set(), out = [];
    const add = (version) => { const one = String(version || ""); if (one && !seen.has(one)) { seen.add(one); out.push(one); } };
    add(this.pin(row));
    for (const one of this.folders(id)) if (one.state === "installed") add(one.version);
    for (const one of Array.isArray(row?.versions?.newer) ? row.versions.newer : []) add(one?.version);
    return out;
  }
}

export class EngineIdForm {
  static CUSTOM = "__custom__";

  /** `number` "" for an ID not made yet. */
  constructor({ number = "", engine = "", kind = "package", exact = "", name = "", from = "", custom = false, customEngine = "", launchCommand = "", launchHealth = "/health" } = {}) {
    Object.assign(this, { number, engine, kind, exact, name, from, custom, customEngine, launchCommand, launchHealth });
  }

  /** The form of ID row `row` of `GET /api/engine-ids`, to reassign it. */
  static of(row) {
    return new EngineIdForm({ number: row.number, engine: row.engine || "", name: row.name || "",
      kind: row.version?.kind === "exact" ? "exact" : row.version?.kind === "none" ? "none" : "package", exact: row.version?.value || "" });
  }

  /** A form for a new ID: on `engine` (the first the caravan has, or can add, when none is named), «by package» or on `exact`. */
  static fresh(choices, { engine = "", exact = "" } = {}) {
    const form = new EngineIdForm({ engine: engine || choices.list({ all: true })[0]?.id || "" });
    form.pick(choices, form.engine);
    if (exact && choices.versions(form.engine).includes(exact)) { form.kind = "exact"; form.exact = exact; }
    return form;
  }

  /** The engine chosen: the rule of its version falls to what the engine can say. */
  pick(choices, engine) {
    if (engine === EngineIdForm.CUSTOM) {
      this.custom = true; this.engine = EngineIdForm.CUSTOM; this.kind = "exact"; this.exact = "";
      return;
    }
    this.custom = false;
    this.engine = engine;
    const pinned = !!choices.pin(choices.row(engine));
    const versions = choices.versions(engine);
    this.kind = !pinned ? "none" : this.kind === "exact" && versions.includes(this.exact) ? "exact" : "package";
    if (this.kind !== "exact") this.exact = versions[0] || "";
  }

  /** The rule of the version as the controller reads it. */
  version() {
    if (this.custom) return { kind: "exact", value: this.exact.trim() };
    return this.kind === "exact" ? { kind: "exact", value: this.exact } : { kind: this.kind };
  }

  /** The body of a preview or a write. A new ID carries its name and the command to copy; a reassigned one only its engine and version. */
  body({ withName = false } = {}) {
    const engine = this.custom ? this.customEngine.trim() : this.engine;
    const body = { engine, version: this.version() };
    if (this.custom) body.launch = { command: this.launchCommand.trim(), health: this.launchHealth.trim() || "/health" };
    if (this.number) body.number = this.number;
    else if (this.from) body.copyCommandsFrom = this.from;
    if (withName) body.name = this.name.trim() || null;
    return body;
  }

  /** Whether the form can be written: an engine, and for «exact» a version; custom engine also needs a launch command. */
  get ready() {
    if (this.custom) return !!this.customEngine.trim() && !!this.exact.trim() && !!this.launchCommand.trim();
    return !!this.engine && (this.kind !== "exact" || !!this.exact);
  }
}
