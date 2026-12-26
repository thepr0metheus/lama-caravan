// What a person fills in to make an engine ID or to reassign one (#649, step 2): the engine, the rule of its version, a name, and for a
// new ID the command to start from. EngineIdChoices says which engines and versions can be chosen; EngineIdForm holds the choice and
// writes it as the body POST /api/engine-ids/{preview,put} reads. An engine that comes with no package versions has no version to
// choose — its ID has «none» — and the form never offers a rule it would be refused for.
import { EngineGroups } from "./engine-groups.js";
import { t } from "./i18n.js";

export class EngineIdChoices {
  /** `engines`: the catalog's rows (/api/engine-catalog); `named`: the engines the IDs of the table name; `folders`: an engine's id → the versions of it the machines
   *  report (EngineInstalled.folders). */
  constructor({ engines = () => [], named = () => [], folders = () => [] } = {}) { Object.assign(this, { engines, named, folders }); }

  /** The engines an ID can stand on: the ones added to the caravan (a runner of the registry, a package added by link). With `all`, after them, those only an ID of
   *  the table names (`own`), and those the caravan can still add: an engine without an engine ID has no row in the table to be added from (#760). */
  list({ all = false } = {}) {
    const rows = this.engines().filter((row) => EngineGroups.engine(row)), added = rows.filter((row) => row.added !== false);
    const option = (row) => ({ id: row.id, label: row.added === false ? t("engineIdsNotAdded", { engine: EngineGroups.label(row) }) : EngineGroups.label(row), pin: this.pin(row) });
    return [...added, ...all ? [...this.own().map((id) => ({ id })), ...rows.filter((row) => row.added === false)] : []].map(option);
  }

  /** The engines the catalogue does not have, each of which some ID of the table starts by a launch line of its own. */
  own() { return [...new Set(this.named())].filter((id) => id && !this.row(id)); }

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

  /** The engine chosen: the rule of its version falls to what the engine can say. One the catalogue does not have starts by a launch line of its own, and its folder
   *  is named by it already. */
  pick(choices, engine) {
    if (engine === EngineIdForm.CUSTOM || choices.own().includes(engine)) {
      this.custom = true; this.engine = engine; this.kind = "exact"; this.exact = "";
      this.customEngine = engine === EngineIdForm.CUSTOM ? "" : engine;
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

  /** The key of a row that is not made yet. A browser whose connection closed with no answer says the request again by itself, and by the key the caravan makes one row
   *  of the two (#772). */
  static key() { return `r-${[...crypto.getRandomValues(new Uint8Array(8))].map((byte) => byte.toString(16).padStart(2, "0")).join("")}`; }

  /** The body of a preview or a write. A new ID carries the command to copy, and where it is made (`making`) its name and the key of its row; a reassigned one only its engine and version. */
  body({ making = false } = {}) {
    const engine = this.custom ? this.customEngine.trim() : this.engine;
    const body = { engine, version: this.version() };
    if (this.custom) body.launch = { command: this.launchCommand.trim(), health: this.launchHealth.trim() || "/health" };
    if (this.number) body.number = this.number;
    else if (this.from) body.copyCommandsFrom = this.from;
    if (making) Object.assign(body, { name: this.name.trim() || null, rowId: EngineIdForm.key() });
    return body;
  }

  /** Whether the form can be written: an engine, and for «exact» a version; custom engine also needs a launch command. */
  get ready() {
    if (this.custom) return !!this.customEngine.trim() && !!this.exact.trim() && !!this.launchCommand.trim();
    return !!this.engine && (this.kind !== "exact" || !!this.exact);
  }
}
