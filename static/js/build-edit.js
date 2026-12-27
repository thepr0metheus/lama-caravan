import { AliasRoles } from "./alias-roles.js";
import { BuildAliasValues } from "./build-values.js";
import { runnerRegistry } from "./llama-edit.js";
import { t } from "./i18n.js";
import { toast } from "./utils.js";
import { TrainPlaces } from "./train-places.js";

// What a person changed in the settings of a saved assembly, and the record «Apply» writes of it (issue #750).
//
// The controller keeps a record as it is sent, whole: the config, the values by alias ID, the engine ID and the cache switch. The form cannot say a
// record. It reads the fields it has, by its own words where the record says nothing, and it does not know the rest. Sent whole, it put back what
// somebody else had saved meanwhile and wiped what it did not know. So three things are kept: the record the form stands on, what the form
// read of it, and what stands in the form now. The person's change is the difference of the last two; a save is the record saved now with that
// change over it. The record the words were typed over goes with the save (issue #787): where another one is kept by then, the controller writes nothing.
export class BuildEdit {
  /** The controller kept the change. The machine may still have its previous autostart request (#772). */
  static saySaved(answer, announce = false) {
    const boot = answer?.autostart;
    if (boot?.ok === false) toast([t("savedAutostartUnconfirmed"), boot.error].filter(Boolean).join(" "), "warn");
    else if (announce) toast(t("saved"));
  }

  /** What a form that holds no assembly reads. */
  static NOTHING = Object.freeze({ config: {}, values: null, engineId: "", cacheModels: false });

  /** The record in the board's row of an assembly. The role words the controller lays on a config are a view of the values, never saved. Null where there is
   *  none to go by: no row, or an assembly the controller could not restore, which waits for a choice. */
  static recorded(server) {
    if (!server || server.startRefusal?.key === "buildAdoptRefused") return null;
    const { slotConfig, slotValues, engineId, cacheModels } = server, { [AliasRoles.KEY]: _view, ...config } = slotConfig || {};
    return { config, values: slotValues || null, engineId: String(engineId || ""), cacheModels: cacheModels === true };
  }

  /** What `form` (remote-cells.js CellForm) reads now, by the same four parts. */
  static readBy(form) {
    return { config: { ...form.read() }, values: form.valuesNow() ?? null, engineId: String(form.engineId?.() || ""), cacheModels: form.caching?.() === true };
  }

  /** The names whose words differ in two maps. */
  static changed(a, b) {
    const names = new Set([...Object.keys(a || {}), ...Object.keys(b || {})]);
    return [...names].filter((name) => !BuildAliasValues.same(a?.[name], b?.[name])).sort();
  }

  /** What differs in two records, or in two readings of the form, by their parts. `basis`: one of them keeps values and the other none. */
  static between(a, b) {
    return { fields: BuildEdit.changed(a.config, b.config), values: BuildEdit.changed(a.values, b.values), basis: (a.values === null) !== (b.values === null),
             id: a.engineId !== b.engineId, cache: a.cacheModels !== b.cacheModels };
  }

  /** Whether anything differs in what `between` found. */
  static any({ fields, values, basis, id, cache }) {
    return fields.length > 0 || values.length > 0 || basis || id || cache;
  }

  /** `map` with the words of `names` as `said` has them. A name it does not have goes. */
  static laid(map, names, said) {
    const next = { ...(map || {}) };
    for (const name of names) {
      if (Object.hasOwn(said || {}, name)) next[name] = said[name];
      else delete next[name];
    }
    return next;
  }

  /** What a pick of a model writes beside it (cell-config.js ModelPick.writes): its name, and files that are of that model alone. */
  static OF_MODEL = ["ALIAS", "MMPROJ_FILE", "OFFLOAD_MMPROJ", "SPEC_DRAFT_MODEL_FILE"];

  /** A record's word as a field of the form reads it: a switch by «1» and «0», no word as an empty one. */
  static word(value) {
    return typeof value === "boolean" ? (value ? "1" : "0") : String(value ?? "");
  }

  /** `record`: what the form stands on; null where there is none to compare with — an assembly not made yet, one that waits for a choice — and the form is
   *  saved whole. `read`: what the form reads of it. */
  constructor(record = null, read = BuildEdit.NOTHING) {
    // `kept`: that record as the controller said it last. What this form sent is not: the controller may drop a word of it. Null while it is not known.
    Object.assign(this, { record, kept: record, base: read, now: read });
    // The parts somebody else saved while the person had their own word in them.
    this.both = new Set();
  }

  /** The person's change. */
  get mine() { return BuildEdit.between(this.base, this.now); }

  /** Whether the form holds values for an assembly that kept none: a save puts it onto them. */
  get onto() { return this.base.values === null && this.now.values !== null; }

  /** Compare the stored layout with the exact record Apply would save, including the effects of a new engine. */
  removedPlaces() {
    const layout = this.record?.config[TrainPlaces.KEY];
    if (!layout || !this.pending) return [];
    const next = this.over().config[TrainPlaces.KEY] || {};
    return TrainPlaces.PARTS.filter((part) => Object.hasOwn(layout, part) && !Object.hasOwn(next, part));
  }

  get pending() { return BuildEdit.any(this.mine); }

  /** The same change for a save on its way: what is typed or read after it is not in it. */
  copy() { return Object.assign(new BuildEdit(this.record, this.base), { now: this.now, kept: this.kept }); }

  /** The fields the person's words go into over `saved`: those they changed, and with another model picked, what goes with a model — a word of it may be
   *  the one it was, while somebody else's is of the model they picked. */
  fields(saved) {
    const { fields } = this.mine;
    const beside = fields.includes("MODEL_FILE") ? BuildEdit.OF_MODEL.filter((field) => !BuildAliasValues.same(saved.config[field], this.now.config[field])) : [];
    return [...new Set([...fields, ...beside])];
  }

  /** The record a save writes: `saved`, what the board says now, with the person's change over it. */
  over(saved = this.record) {
    const { mine, now } = this, fields = this.fields(saved);
    // A part of the train keeps the place it is saved in: the person's word is a number.
    const typed = Object.fromEntries(Object.entries(now.values || {}).map(([id, value]) => [id, saved.values?.[id] === undefined ? value
      : BuildAliasValues.edit(saved.values[id], AliasRoles.placed(value) ? value.value : value)]));
    // The values let go with an engine that starts from fields are none to send.
    const values = !mine.basis && !mine.values.length ? saved.values : now.values === null ? null : BuildEdit.laid(saved.values, mine.values, typed);
    return TrainPlaces.kept(saved, { config: BuildEdit.laid(saved.config, fields, now.config), values,
      engineId: mine.id ? now.engineId : saved.engineId, cacheModels: mine.cache ? now.cacheModels : saved.cacheModels });
  }

  /** What the form will read of `saved`: what it read of the record, with the words of what differs. The train's places are a list, and no field of it. */
  reads(saved) {
    const theirs = BuildEdit.changed(this.record.config, saved.config).filter((field) => typeof (saved.config[field] ?? this.record.config[field]) !== "object");
    const said = Object.fromEntries(theirs.map((field) => [field, BuildEdit.word(saved.config[field])]));
    return { ...saved, config: { ...this.base.config, ...said }, engineId: saved.engineId || this.base.engineId };
  }

  /** The form stands on `saved` from now on and reads `read`: it was told what somebody else changed, and the person's words are left in it. `own`: the
   *  record is of this form's save. A word saved as the form says it is no change of the person any more. */
  stand(saved, read, { own = false } = {}) {
    const { mine } = this, theirs = BuildEdit.between(this.record, saved), base = this.reads(saved);
    if (own) this.both.clear();
    else {
      for (const part of ["fields", "values"]) for (const name of theirs[part]) if (mine[part].includes(name)) this.both.add(`${part} ${name}`);
      if (mine.id && theirs.id) this.both.add("id");
    }
    const left = mine.fields.filter((field) => !BuildAliasValues.same(BuildEdit.word(saved.config[field]), read.config[field]));
    this.record = saved;
    this.kept = own ? null : saved;
    this.base = { ...base, config: BuildEdit.laid(read.config, left, base.config), engineId: mine.id ? base.engineId : read.engineId };
    this.now = read;
  }

  /** `form` (remote-cells.js CellForm), which holds assembly `key`, told `saved`: what differs from the record it stood on is written into it, and what the person
   *  changed stays. One number is written into its field alone — the caret and the list stay where they are. A record the fields cannot be told word by
   *  word (`wrote`) fills the form again, and the person's words are laid over it. `engine`: of the record's engine ID. Whether anything came into the form. */
  tell(form, key, saved, { own = false, engine = "" } = {}) {
    const before = this.now = BuildEdit.readBy(form);   // read anew: a field the page writes itself sends no word of it
    if (this.wrote(form, saved, engine)) this.stand(saved, BuildEdit.readBy(form), { own });
    else {
      const { config, ...rest } = this.over(saved);
      form.fill(key);
      this.stand(saved, BuildEdit.readBy(form), { own });
      form.lay({ ...rest, config: form.rolesOf(config, rest.values, rest.engineId) ?? config }, { saved: true });
      form.putValues(rest.values);   // the form's own listeners draw what reads it
      this.now = BuildEdit.readBy(form);
    }
    return BuildEdit.any(BuildEdit.between(before, this.now));
  }

  /** What differs in `saved` written into the fields, the values and the switches of `form`, but where the person has a word of their own. False where it takes
   *  more than that: another engine or model, whose fields and lists are others, or a word the field does not take as it is — a list that does not offer it. */
  wrote(form, saved, engine) {
    const { mine } = this, theirs = BuildEdit.between(this.record, saved), own = this.fields(saved);
    const fields = theirs.fields.filter((field) => !own.includes(field) && typeof (saved.config[field] ?? "") !== "object");
    const model = runnerRegistry().find((row) => row.id === form.runner())?.modelField;
    if (["RUNNER", "CELL_KIND", "MODEL_FILE", model].some((field) => fields.includes(field))) return false;
    if (theirs.id && !mine.id && engine !== form.runner()) return false;
    if (theirs.id && !mine.id) form.pick(saved.engineId, engine);
    for (const field of fields) form.set(field, BuildEdit.word(saved.config[field]));
    if (theirs.cache && !mine.cache) form.caching(saved.cacheModels);
    if (theirs.values.length || theirs.basis) form.putValues(this.over(saved).values);
    const { config } = BuildEdit.readBy(form);
    return fields.every((field) => BuildAliasValues.same(config[field], BuildEdit.word(saved.config[field])));
  }

  /** What is saved now of the words somebody else saved while the person had their own in them, by the parts of a record: a name to its word, "" where none
   *  is saved; `id` null where there is nothing to say. A word is said of only while the two differ. */
  get met() {
    const { mine, base } = this;
    const said = (part, map) => Object.fromEntries(mine[part].filter((name) => this.both.has(`${part} ${name}`)).map((name) => [name, map?.[name] ?? ""]));
    return { fields: said("fields", base.config), values: said("values", base.values), id: mine.id && this.both.has("id") ? base.engineId : null };
  }
}
