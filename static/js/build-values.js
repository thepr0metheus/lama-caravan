import { CaravanIcon } from "./caravan-icons.js";
// #650, #651, #659. The form keeps alias values by ID, including the entire placement of a part.
// Roles connect aliases with the runner's fields. The controller supplies the conversion of a legacy build.
// Settings owns the edits. CellLines asks the controller for the actual launch line.
import { AliasCatalog } from "./alias-catalog.js";
import { AliasCommandText } from "./alias-command-text.js";
import { AliasRoles } from "./alias-roles.js";
import { CellFields } from "./cell-plan.js";
import { toggleFields } from "./constants.js";
import { errorWords, t } from "./i18n.js";
import { OwnLine } from "./own-line.js";
import { api, escapeHtml } from "./utils.js";
/** Whether a template takes a value, as the controller checks it (template.rs `check_value`): the same verdict for the same value, pinned
 *  by `contract/build_values.json` («checks»). A refusal is the key of its words and what they name; null is a value the template takes. */
export class AliasValueCheck {
  /** The longest text value (template.rs `TEXT_MAX`). */
  static TEXT_MAX = 160;
  /** Control characters (Rust's `char::is_control`: the categories Cc). */
  static CONTROL = /[\u0000-\u001f\u007f-\u009f]/;
  /** A number as Rust's `f64` parse reads one, less infinity and NaN, which it reads and the check refuses. */
  static NUMBER = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/;
  /** A whole number as Rust's `i64` parse reads one. */
  static INTEGER = /^[+-]?\d+$/;

  /** Why `template` does not take `value` — a word, or a switch's true/false —, or null. `choices`: the closed list of the alias's
   *  command on the engine ID, null where it keeps none. */
  static refusal(template, value, choices = null) {
    const word = typeof value === "string" ? value : null;
    const plain = word !== null && word !== "" && !AliasValueCheck.CONTROL.test(word);
    switch (template?.type) {
      case "number": return AliasValueCheck.number(template, word);
      case "boolean": return typeof value === "boolean" ? null : { key: "bvNotSwitch" };
      case "file": {
        const extensions = template.extensions || [];
        return plain && extensions.some((ext) => word.toLowerCase().endsWith(ext)) ? null : { key: "bvFileExtension", ext: extensions.join(", ") };
      }
      case "list": return plain && (!Array.isArray(choices) || choices.includes(word)) ? null : { key: "bvNotChoice" };
      case "text": return plain && [...word].length <= AliasValueCheck.TEXT_MAX ? null : { key: "bvTextLength", n: AliasValueCheck.TEXT_MAX };
      default: return { key: "bvNoTemplate" };
    }
  }

  static number(template, word) {
    if (word === null || word === "" || word.trim() !== word || !AliasValueCheck.NUMBER.test(word)) return { key: "bvNotNumber" };
    const value = Number(word);
    const whole = AliasValueCheck.INTEGER.test(word) && Number.isSafeInteger(value);
    if (template.integer && (!whole || !Number.isInteger(value))) return { key: "bvNotInteger" };
    const below = Number.isFinite(template.min) && value < template.min;
    const above = Number.isFinite(template.max) && value > template.max;
    return below || above ? { key: "bvOutOfRange", min: template.min ?? "", max: template.max ?? "" } : null;
  }
}

/** One engine ID's aliases, and a build's values for them by alias ID (#651 step 5): what the build form edits. */
export class BuildAliasValues {
  /** `catalog`: an AliasCatalog; `number`: the engine ID the build is on. */
  constructor(catalog, number) {
    this.catalog = catalog;
    this.number = String(number || "");
    this.row = catalog.engineId(this.number);
  }

  /** Use the saved engine ID or the default for a new build. Return null until the page has a valid catalog (#651). */
  static onPage(said, engine, data = AliasCatalogReader.PAGE.data) {
    if (!data) return null;
    let catalog;
    try { catalog = new AliasCatalog(data); } catch { return null; }
    return new BuildAliasValues(catalog, catalog.buildId(String(said || ""), String(engine || "")));
  }

  /** The aliases with a command on the engine ID, in the order of the /params page: the groups in their order, places within a group. */
  get aliases() {
    return BuildAliasValues.inOrder(this.catalog, this.catalog.aliases.filter((alias) => alias.commands?.[this.number]));
  }

  /** Aliases `aliases` of `catalog` in the order of the /params page: by the order of their groups, by their places within one. */
  static inOrder(catalog, aliases) {
    const order = new Map(catalog.groups.map((group, at) => [group.id, at]));
    return [...aliases].sort((a, b) => (order.get(a.group) ?? order.size) - (order.get(b.group) ?? order.size) || (a.place ?? 0) - (b.place ?? 0));
  }

  /** The alias's command on the engine ID. */
  command(alias) { return alias.commands?.[this.number] || null; }

  /** The controller tells the form which engine IDs launch from alias values. */
  get fromCommands() { return this.row?.fromCommands === true; }

  /** Fields outside the alias commands, or null if the build still starts from fields (#651). */
  get serviceFields() { return Array.isArray(this.row?.serviceFields) ? new Set(this.row.serviceFields) : null; }

  // Only the scalar belongs to the input. Keep the physical placement for the next controller check.
  static word(value) { return AliasRoles.placed(value) ? AliasRoles.valueWord(value) ?? "" : String(value ?? ""); }

  /** A placed alias is a record. Scalar form fields still compare by the words their controls show. */
  static same(a, b) {
    if (!AliasRoles.placed(a) && !AliasRoles.placed(b)) return String(a ?? "") === String(b ?? "");
    return !!AliasRoles.placed(a) && !!AliasRoles.placed(b) && Object.keys(a).length === Object.keys(b).length
      && Object.keys(a).every((key) => Object.hasOwn(b, key) && a[key] === b[key]);
  }

  static edit(previous, word) { return AliasRoles.placed(previous) ? { ...previous, value: word } : word; }

  /** Keep rejected words visible. Preserve values with no command on this engine ID outside the visible rows. */
  values(kept) {
    const values = {}, refused = {};
    for (const alias of this.aliases) {
      if (!kept || !Object.hasOwn(kept, alias.id)) continue;
      const value = kept[alias.id];
      const refusal = this.refusal(alias, value);
      if (refusal) refused[alias.id] = { ...refusal, word: typeof value === "boolean" ? (value ? "1" : "0") : BuildAliasValues.word(value) };
      else values[alias.id] = value;
    }
    return { values, refused };
  }

  /** Why the alias's template and its command on the ID do not take `value` (AliasValueCheck: the closed list is the command's), or null. */
  refusal(alias, value) {
    if (AliasRoles.placed(value)) {
      const pattern = this.command(alias)?.places?.[value.place];
      if (!pattern?.length) return { key: "bvNoCommand" };
      if (!AliasCommandText.hasValue(pattern)) return null;
      value = AliasRoles.valueWord(value);
    }
    return AliasValueCheck.refusal(alias?.template, value, this.command(alias)?.choices ?? null);
  }

  /** The value alias `alias` keeps for `word`, a word as a field says it: a switch true or false (AliasRoles.ON), any other alias the
   *  word. The one reading of a field's word into a value: the fields of a build (`BuildValueFields.read`) and the role words a writer of
   *  the form puts into a build on values (CellForm.write, #651 step 5). */
  static valueOf(alias, word) {
    const said = String(word ?? "");
    return alias?.template?.type === "boolean" ? AliasRoles.ON.includes(said.toLowerCase()) : said;
  }

  /** Where role words `roles` (role ID → word; "" takes the value away) go in the values of a build on the engine ID (#651 step 5, the
   *  coordinator's variant 1, point 3: a writer writes the value of the alias that holds the role): each into the value of the alias that
   *  holds the role on the ID (AliasRoles.holderOf), as its template keeps the word (`valueOf`). `{ writes, unheld, refused, id }`: the
   *  values by alias ID, the roles no alias holds there, and the words their holder refuses (`{role, word}`) — neither written, the writer
   *  names them (AliasRoles.unwritten) —, and the engine ID they were placed on. The one placing of the form's writers (CellForm.write)
   *  and of a plan's Start on the machine's map (PlannedBuild). */
  placeRoles(roles) {
    const writes = {}, unheld = [], refused = [];
    for (const [role, word] of Object.entries(roles || {})) {
      const holder = AliasRoles.holderOf(this.catalog, this.number, role);
      const said = String(word ?? "").trim();
      if (!holder) { if (said) unheld.push(role); continue; }
      const value = said ? BuildAliasValues.valueOf(holder, said) : "";
      if (said && this.refusal(holder, value)) { refused.push({ role, word: said }); continue; }
      writes[holder.id] = value;
    }
    return { writes, unheld, refused, id: this.number };
  }

  /** Values `values` (by alias ID) as the controller keeps them (values.rs `BuildValue::read`): a switch true or false, any other value its
   *  word — a number by its figures, a word without its edge spaces (AliasRoles.valueWord) —; "" for a value of nothing, which takes the
   *  alias's value away where it is written (`written`). A set keeps its values typed by their kind — a window 8192 —, the form keeps
   *  words: the checks of the page (`values`) and of the controller read this one form (#651 step 5.4c, the launch builder's values). */
  static stored(values) {
    return Object.fromEntries(Object.entries(values || {}).map(([id, value]) => [id, typeof value === "boolean" || AliasRoles.placed(value) ? value : AliasRoles.valueWord(value) ?? ""]));
  }

  /** Values `values` (by alias ID; null: none) with `writes` put in, a new object: a value written, "" or none taking the alias's value
   *  away. The one putting of the form's writers (CellForm.write) and of a plan's Start (PlannedBuild). */
  static written(values, writes) {
    const next = { ...(values || {}) };
    for (const [id, value] of Object.entries(writes || {})) {
      if (value === "" || value === null || value === undefined) delete next[id];
      else next[id] = value;
    }
    return next;
  }
}

/**
 * A stored build with the fields of a plan of the machine's map laid over it: what the save of the plan's Start keeps (machine-plan.js
 * MachinePlanStart.run; #651 step 5, the coordinator's letter of 2026-12-13 on the start from the map).
 *
 * A save that sends a build's config alone takes its values away and builds them again out of its fields (ServerCells::save_build, the
 * transitional move): a value that differs from its field — a window of 16384 over the 8192 its move left in the field — went back to
 * the field, and a value no field says was lost, at every start from the map. Here a build on values keeps its values: each field of the
 * plan that keeps a role on the build's engine (the registry row's `roleFields`, CellFields.roleByField) goes into the value of the alias
 * that holds the role, by the form's one rule (BuildAliasValues.placeRoles); a word the build already says for the role, as its readers
 * read it (CellFields.byRoles), is no change, and that value stays as it is. The plan's other fields — the cards, the layers, the threads
 * of the place, the pin — go into the config; the fields of the roles there stay as they are, the build's way back. A build of an engine
 * that starts by its fields keeps its config alone, as it always did.
 *
 * Refused, with the words why (`refusal`), before anything is stopped: a build of an engine that starts from alias commands that keeps no
 * values (its save would make them out of its fields, a save #651 step 5.5 refuses); any build while the aliases are not read (no role can
 * be placed, and whether its engine starts from commands is not known); a build on values whose engine row the page has not read (which
 * of the plan's fields keep a role is not known). The page makes up no values — `{}` least of all, which takes every value away.
 */
export class PlannedBuild {
  /** A build that keeps no values: the plan's fields over its config — the launch built under the map on an engine ID that starts from
   *  its fields, or while the aliases are not read (launch-config.js LaunchConfig). */
  static onFields(config, engineId = "") {
    return new PlannedBuild({ config, engineId });
  }

  /** The launch built under the map (machine-build.js) as the plan's Start saves it (#651 step 5.4c): with the values the builder placed
   *  on its engine ID (`values`, by alias ID: launch-config.js LaunchValues) where that ID starts from its values, the plan's roles placed
   *  in them as in a kept build's — the aliases of the ID (`aliases`, a BuildAliasValues) and the engine's registry row (`row`) to place
   *  them by, or where that says no roles the stand-in of the ID's own line that says them (own-line.js OwnLine.row, #721: the controller
   *  starts such a build by the line). On its fields where the ID, read, starts from its fields. Refused, as a kept build is (`of`): while
   *  the aliases are not read (`aliases` null) — which ID it is put on and what that starts from are not known, and a start by its fields
   *  would stop its neighbours and save no values (the reader's Important 3 on !1149) —, and where neither row says roles: which fields of
   *  the plan keep a role is not known, and a place on the cards that went into the config alone would leave the line of values unsaid.
   *  `cell` names the launch in the words of the refusal; `engineId` the ID it is put on, the build window's pick (#720), which the save names. */
  static made({ config, values = null, aliases = null, row = null, cell = "", engineId = "" }) {
    if (!aliases) return new PlannedBuild({ config, refusal: t("machinePlanUnread", { cell: String(cell) }) });
    if (!values) return PlannedBuild.onFields(config, engineId);
    const placing = [row, OwnLine.of(aliases.row)?.row()].find((one) => PlannedBuild.object(one?.roleFields));
    if (placing) return new PlannedBuild({ config, values, aliases, row: placing, engineId });
    return new PlannedBuild({ config, refusal: t("machinePlanNoRow", { cell: String(cell), engine: String(row?.id || "") }) });
  }

  /** The same build with config `config`: the one a start keeps of a launch (main.js launchConfig — MachineBuild.kept, the start's own
   *  checks) over the one the builder placed its values with. */
  over(config) {
    return new PlannedBuild({ config, values: this.values, aliases: this.aliases, row: this.row, refusal: this.refusal, engineId: this.engineId });
  }

  /** The build of the board's row `server` (its `slotConfig`, `slotValues`, `engineId`) of the engine of registry row `row` (`{ id }` alone
   *  where the registry has none), named `cell` in the words of a refusal, its aliases read first by `reader`: the page's one reading. */
  static async read({ server, row, cell = "", reader = AliasCatalogReader.PAGE }) {
    await reader.read().catch(() => null);
    let catalog = null;
    try { catalog = reader.data ? new AliasCatalog(reader.data) : null; } catch { catalog = null; }
    return PlannedBuild.of({ server, row, catalog, cell });
  }

  /** The same, its aliases read: `catalog` an AliasCatalog, null while they are not. A build on values is placed as `made` places one. */
  static of({ server, row = null, catalog = null, cell = "" }) {
    const config = PlannedBuild.object(server?.slotConfig) || {};
    const values = PlannedBuild.object(server?.slotValues);
    const refused = (key, vars = {}) => new PlannedBuild({ config, refusal: t(key, { cell: String(cell), ...vars }) });
    if (!catalog) return refused("machinePlanUnread");
    const aliases = new BuildAliasValues(catalog, catalog.buildId(String(server?.engineId || ""), String(row?.id || "")));
    if (!aliases.fromCommands) return new PlannedBuild({ config });
    if (!values) return refused("machinePlanOnFields");
    return PlannedBuild.made({ config, values, aliases, row, cell });
  }

  constructor({ config = {}, values = null, aliases = null, row = null, refusal = "", engineId = "" } = {}) {
    // The role words the controller laid on the board's config are a view of the values (AliasRoles.KEY), never saved.
    const { [AliasRoles.KEY]: _view, ...fields } = config || {};
    Object.assign(this, { config: fields, values, aliases, row, refusal: String(refusal || ""), engineId: String(engineId || "") });
  }

  /** What the save keeps of the build with the plan's fields `fields` laid over it: `{ config, values, unwritten, engineId }` — `values` null for a
   *  build that keeps none (the save is sent none), `unwritten` the words naming each role the plan changes that the build's engine ID takes no
   *  value of (AliasRoles.unwritten: no alias holds it there, or its holder refuses the word), `engineId` as `made` says. Throws the refusal. */
  laid(fields = {}) {
    if (this.refusal) throw new Error(this.refusal);
    const plan = PlannedBuild.object(fields) || {};
    if (!this.values) return { config: { ...this.config, ...plan }, values: null, unwritten: [], engineId: this.engineId };
    const kept = CellFields.roleByField(this.row);
    const now = CellFields.ofConfig({ [AliasRoles.KEY]: AliasRoles.laidOf(this.aliases.catalog, this.aliases.number, this.values) }, {}, this.row);
    const config = { ...this.config };
    const roles = {};
    for (const [key, value] of Object.entries(plan)) {
      const role = kept.get(key);
      if (!role) config[key] = value;
      else if (PlannedBuild.word(key, value) !== now.text(key)) roles[role] = String(value ?? "").trim();
    }
    const placed = this.aliases.placeRoles(roles);
    return { config, values: BuildAliasValues.written(this.values, placed.writes),
             unwritten: AliasRoles.unwritten(placed, placed.id, t).map((one) => one.words), engineId: this.engineId };
  }

  /** The question of a plan's Start (`question`) with the roles the plan's fields `fields` leave unwritten said before it (`laid`), as
   *  what a start meets stands before its question (machine-head.js MachineMap.planQuestion): the operator answers knowing it. */
  asked(fields, question) {
    return [...this.laid(fields).unwritten, question].filter(Boolean).join(" ");
  }

  /** A field's word as the readers of a role read it (CellFields.byRoles): a box "1" or "0" — an unsaid one by the engine's own default —,
   *  any other field its text without its edge spaces. What a plan's word is compared by, never what is written: a box the plan leaves
   *  unsaid is no change where the build says the default, and where it changes, the value is taken away, unsaid as the plan has it. */
  static word(key, value) {
    return toggleFields.includes(key) ? (CellFields.toggle(key, { [key]: value }) ? "1" : "0") : String(value ?? "").trim();
  }

  /** `value` where it is an object of keys, else null. */
  static object(value) {
    return value && typeof value === "object" && !Array.isArray(value) ? value : null;
  }
}

/** One engine ID's aliases and the fields each keeps its value in while builds stay on their fields (transitional: #651 step 5 takes the
 *  fields away): the fields of the role the alias holds on the ID, as the registry row of the ID's engine names them (`roleFields`,
 *  AliasRoles.fields). The role is the one link between a field and an alias (#651 step 5.4c, R0): an alias that holds no role keeps its
 *  value in no field (`fieldsOf` null), whatever field the controller's translation reads its flag from. The form reads no value of a
 *  build here: the advice it writes by itself into a build on fields and the launch builder still write fields. */
export class BuildValueFields extends BuildAliasValues {
  /** `catalog`: an AliasCatalog; `number`: the engine ID; `runner`: the registry row of the ID's engine (`runners` of /api/state), null
   *  where the page holds none — then no alias keeps its value in a field. */
  constructor(catalog, number, runner) {
    super(catalog, number);
    this.runner = runner || null;
  }

  /** The fields alias `id` reads its value from: the fields of each role it holds on the ID (AliasRoles.holderOf); null where it holds
   *  none, or the row keeps its role in no field. */
  fieldsOf(id) {
    const roles = (this.catalog.roles || []).filter((role) => AliasRoles.holderOf(this.catalog, this.number, role?.id)?.id === id);
    const fields = [...new Set(roles.flatMap((role) => AliasRoles.fields(this.runner, role.id)))];
    return fields.length ? fields : null;
  }

  /** Every field an alias of the ID reads on a build on fields: a word of such a field in the line of a build on fields is the alias's
   *  (BuildLineSources). */
  get carried() { return new Set(this.aliases.flatMap((alias) => this.fieldsOf(alias.id) || [])); }

  /** The word a field says, as the line builder reads it (rules `ConfigField::word`): nothing for an empty or a false value, else the
   *  value without its edge spaces. */
  static word(config, field) {
    const value = config?.[field];
    const truthy = value === true || (typeof value === "number" && value !== 0) || (typeof value === "string" && value !== "")
      || (Array.isArray(value) && value.length > 0) || (value && typeof value === "object" && !Array.isArray(value) && Object.keys(value).length > 0);
    return truthy ? String(value).trim() : "";
  }

  /** What the fields of `config` say for each alias of the ID: the values, a word or a switch's true/false, and each alias whose fields
   *  say no one value or a value its template does not take (FieldsToValues `value_of`). A refusal keeps the word the fields say (`word`,
   *  the first one said): the row shows what was typed, not an empty box under the hand that is typing «-1». A field no alias reads is
   *  not said here: it stays a field of the second half. */
  read(config) {
    const values = {}, refused = {};
    for (const alias of this.aliases) {
      const fields = this.fieldsOf(alias.id);
      if (!fields) continue;
      const words = fields.map((field) => BuildValueFields.word(config, field));
      const word = words.find((one) => one !== "");
      if (word === undefined) continue;
      if (words.some((other) => other !== word)) { refused[alias.id] = { key: "bvFieldsDiffer", fields: fields.join(", "), word }; continue; }
      const value = BuildAliasValues.valueOf(alias, word);
      const refusal = this.refusal(alias, value);
      if (refusal) { refused[alias.id] = { ...refusal, word }; continue; }
      values[alias.id] = value;
    }
    return { values, refused };
  }

  /** The fields to write so the build says `value` for alias `id`: each field of the alias the same word — a switch "1" or "0", no value
   *  "" (the field unstated). Null for an alias that keeps its value in no field. */
  write(id, value) {
    const fields = this.fieldsOf(id);
    if (!fields) return null;
    const word = typeof value === "boolean" ? (value ? "1" : "0") : BuildAliasValues.word(value);
    return Object.fromEntries(fields.map((field) => [field, word]));
  }
}

/** What an alias writes into the line for a value, as the row says it: the words, or nothing and why. The caravan's own values for an
 *  unset role (the model's window, the place's threads: line.rs `CaravanValues`) are said as such — the line under the rows shows them. */
export class AliasLineWords {
  /** `command`: the alias's command on the engine ID; `value`: a word, true/false, or undefined for no value. `caravan`: what the caravan
   *  fills for an unset role here — {window, threads} — and `llama`: whether the engine's window of 0 is the model's (llama.cpp's). */
  static of(alias, command, value, { window = 0, threads = "", llama = false } = {}) {
    if (!command) return { words: null, why: "bvNoCommand" };
    if (AliasRoles.placed(value)) return AliasCommandText.placed(command, value);
    if (Array.isArray(command.on) || Array.isArray(command.off)) {
      if (value === undefined) return { words: null, why: "bvNoValue" };
      const words = value ? command.on || [] : command.off || [];
      return words.length ? { words } : { words: null, why: value ? "bvOnEmpty" : "bvOffEmpty" };
    }
    const unset = value === undefined || value === "";
    if (alias.role === AliasRoles.CONTEXT && llama && (unset || value === "0") && window > 0) {
      return { words: AliasCommandText.render(command.words || [], String(window)), note: "bvModelWindow" };
    }
    if ([AliasRoles.THREADS, AliasRoles.BATCH_THREADS].includes(alias.role) && unset && threads) {
      return { words: AliasCommandText.render(command.words || [], threads), note: "bvPlaceThreads" };
    }
    if (unset) return { words: null, why: "bvNoValue" };
    return { words: AliasCommandText.render(command.words || [], String(value)) };
  }

  /** What the line writes for a value its alias's template or command does not take: nothing — the controller refuses such a value at
   *  a save and at a start, and the line block says its words. */
  static refused() {
    return { words: null, why: "bvValueRefused" };
  }

  /** The alias's command on the engine ID beside its field, the words the line gets made of: its words with `{v}` where the value goes
   *  («--parallel {v}»); a switch says both commands, an empty one as nothing («on --cont-batching · off nothing»). "" for no command. */
  static command(command) {
    if (!command) return "";
    if (Array.isArray(command.on) || Array.isArray(command.off)) {
      const side = (words) => (words?.length ? AliasCommandText.join(words) : t("bvCommandNone"));
      return `${t("bvOn")} ${side(command.on)} · ${t("bvOff")} ${side(command.off)}`;
    }
    return AliasCommandText.join(command.words || []);
  }

  /** The hint under an alias's input: what the template takes, in words («Integer · 1–999 999», «List · 6 choices on E5»). */
  static hint(alias, command, number) {
    const tpl = alias.template || {};
    if (tpl.type === "number") {
      const unit = tpl.unit ? `${tpl.unit} · ` : "";
      const bounds = Number.isFinite(tpl.min) || Number.isFinite(tpl.max) ? ` · ${tpl.min ?? "…"}–${tpl.max ?? "…"}` : "";
      return `${unit}${t(tpl.integer ? "bvHintInteger" : "bvHintNumber")}${bounds}`;
    }
    if (tpl.type === "boolean") return t("bvHintSwitch");
    if (tpl.type === "file") return `${t("bvHintFile")} · ${(tpl.extensions || []).join(", ")}`;
    if (tpl.type === "list") return t("bvHintList", { n: (command?.choices || []).length, id: number });
    return t("bvHintText", { n: AliasValueCheck.TEXT_MAX });
  }
}

/** The one rule of where an advice in llama.cpp's flags goes on a build, the page's half (the server's is `AdvicePlaces`,
 *  rust/crates/admin/src/domain/aliases/advice_places.rs; both answer the cases of contract/build_values.json `advice`, held by
 *  scripts/test_js_build_values.py). The owner's rule: «Советы модели форма показывает в алиасах по флагу». An advice goes to the one alias
 *  whose command on the engine ID writes the same flags, its value read where the command has its `{v}`. An advice no alias writes
 *  (`none`), two aliases write (`many`), or the alias's template does not take (`template`), is not written — and is named, in the advice's
 *  order, never dropped in silence. The model's advice is its row's `advice` (models/advice.rs `ModelAdvice`: its maker's and its family's
 *  flags), and the tables advise llama.cpp's builds only (plan #627, the addendum of 2026-12-10): the tab hands in the advice for a build
 *  whose engine reads llama.cpp's config (`usesLlamaConfig`), and none for another. The YaRN of a window and the depth of a draft go by it
 *  too (#651). */
export class ModelAdvicePlaces {
  /** A word that begins a flag: a dash and not a figure or a point after it, so `-1` stays a value (ModelAdvice `flag`). */
  static flag(word) { return /^-[^0-9.]/.test(String(word)); }

  /** Words cut into groups, each a flag and the words after it. */
  static groups(words) {
    const out = [];
    for (const word of words || []) {
      if (ModelAdvicePlaces.flag(word) || !out.length) out.push([word]);
      else out[out.length - 1].push(word);
    }
    return out;
  }

  /** The value an advice group gives a pattern group, "" for a pattern without `{v}`; null where they differ. */
  static fit(pattern, words) {
    if (pattern.length !== words.length) return null;
    let value = "";
    for (let at = 0; at < pattern.length; at += 1) {
      const part = pattern[at];
      if (!part.includes(AliasCommandText.V)) { if (part !== words[at]) return null; continue; }
      const [head, ...rest] = part.split(AliasCommandText.V);
      const tail = rest.join(AliasCommandText.V);
      const word = words[at];
      if (!word.startsWith(head) || !word.endsWith(tail) || word.length < head.length + tail.length) return null;
      const said = word.slice(head.length, word.length - tail.length);
      if (value && value !== said) return null;
      value = said;
    }
    return value;
  }

  /** Each pattern group of `pattern` against a distinct advice group: the value they give and the groups taken; null where one fails. */
  static claim(pattern, advice) {
    const taken = [];
    let value = null;
    for (const group of ModelAdvicePlaces.groups(pattern)) {
      const at = advice.findIndex((words, index) => !taken.includes(index) && ModelAdvicePlaces.fit(group, words) !== null);
      if (at < 0) return null;
      const said = ModelAdvicePlaces.fit(group, advice[at]);
      if (said !== "" && value !== null && value !== said) return null;
      if (said !== "") value = said;
      taken.push(at);
    }
    return taken.length ? { value, taken } : null;
  }

  /** `advice`: the model's flag groups; `fields`: a BuildValueFields of the build's engine ID. */
  constructor(advice, fields) {
    this.advice = Array.isArray(advice) ? advice.filter((words) => Array.isArray(words) && words.length) : [];
    this.byAlias = {};
    // The advice groups each placed alias took, by their place in `advice`: the page's own (the form names an advice placed on an alias
    // no field of a build on fields holds, AdviceWrites), no part of the answer the controller's twin gives.
    this.taken = {};
    this.unplaced = [];
    const claims = [];
    for (const alias of fields.aliases) {
      const command = fields.command(alias);
      const tries = Array.isArray(command?.on) || Array.isArray(command?.off)
        ? [[command.on || [], true], [command.off || [], false]] : [[command?.words || [], null]];
      for (const [pattern, switched] of tries) {
        const claim = pattern.length ? ModelAdvicePlaces.claim(pattern, this.advice) : null;
        if (claim) { claims.push({ alias, command, value: switched === null ? claim.value ?? "" : switched, taken: claim.taken }); break; }
      }
    }
    const holders = this.advice.map((_, at) => claims.filter((claim) => claim.taken.includes(at)));
    const unplaced = [];
    for (const claim of claims) {
      if (claim.taken.some((at) => holders[at].length > 1)) continue;
      const refusal = AliasValueCheck.refusal(claim.alias.template, claim.value, claim.command?.choices ?? null);
      if (refusal) {
        unplaced.push({ at: Math.min(...claim.taken), one: { words: claim.taken.flatMap((at) => this.advice[at]), why: "template", aliases: [claim.alias.name] } });
        continue;
      }
      this.byAlias[claim.alias.id] = claim.value;
      this.taken[claim.alias.id] = claim.taken;
    }
    this.advice.forEach((words, at) => {
      if (holders[at].length > 1) unplaced.push({ at, one: { words, why: "many", aliases: holders[at].map((claim) => claim.alias.name) } });
      else if (!holders[at].length) unplaced.push({ at, one: { words, why: "none", flag: words[0] } });
    });
    this.unplaced = unplaced.sort((a, b) => a.at - b.at).map(({ one }) => one);
  }

  /** The words of the page an unplaced advice is named by (`one` of `unplaced`), on engine ID `id`. */
  static said(one, id) {
    const words = one.words.join(" ");
    if (one.why === "none") return t("bvAdviceNone", { words, id, flag: one.flag });
    return t(one.why === "many" ? "bvAdviceMany" : "bvAdviceTemplate", { words, aliases: one.aliases.join(", ") });
  }

  /** The advice for alias `id`, or undefined where the model advises nothing it writes. */
  of(id) { return this.byAlias[id]; }

  get count() { return Object.keys(this.byAlias).length; }
}

/** The advice the form writes by itself into a build on fields (#651): the depth of a held draft (cell-config.js DraftDepth), the YaRN of a
 *  window longer than the model's (form.js YarnChip), and what the model pick writes for a launch (launch-config.js). The one rule of
 *  advice (`ModelAdvicePlaces`) puts each advice on the alias of the build's engine ID whose command writes its flag, and the fields of
 *  the role that alias holds take the value (`BuildValueFields.write`), as «Взять» writes a model's advice. An alias that holds no role
 *  keeps its value in no field (#651 step 5.4c, R0): the depth's and YaRN's do not — the addendum of plan #627 counts `draft-tokens`,
 *  `rope-scaling`, `rope-scale` and `yarn-orig-ctx` among the aliases that are no roles —, so a build on fields takes neither, and a build
 *  on values does (AdviceValues). What is not written is named, never dropped: an advice the rule does not place (`none`, `many`,
 *  `template`), one placed on an alias no field of a build on fields holds (`unheld`, with the way out: the build onto its values), and
 *  every advice while the page has not read the aliases (`unread`). */
export class AdviceWrites {
  /** `advice`: flag groups; `aliases`: a BuildValueFields of the build's engine ID, null while the page has not read the aliases. */
  constructor(advice, aliases) {
    const groups = Array.isArray(advice) ? advice.filter((words) => Array.isArray(words) && words.length) : [];
    this.aliases = aliases || null;
    this.writes = {};
    this.values = {};
    if (!this.aliases) {
      this.unplaced = groups.map((words) => ({ words, why: "unread" }));
      return;
    }
    const places = new ModelAdvicePlaces(groups, this.aliases);
    const unheld = [];
    for (const [id, value] of Object.entries(places.byAlias)) {
      const fields = this.aliases.write(id, value);
      if (!fields) {
        unheld.push({ words: places.taken[id].flatMap((at) => places.advice[at]), why: "unheld", aliases: [this.aliases.catalog.alias(id)?.name || id] });
        continue;
      }
      Object.assign(this.writes, fields);
      this.values[id] = value;
    }
    this.unplaced = [...places.unplaced, ...unheld];
  }

  /** Whether `config` says every value placed — read by the same aliases (`BuildValueFields.read`); false where nothing is placed. */
  heldIn(config) {
    const placed = Object.entries(this.values);
    if (!placed.length) return false;
    const said = this.aliases.read(config).values;
    return placed.every(([id, value]) => Object.hasOwn(said, id) && String(said[id]) === String(value));
  }

  /** The words of the page an advice not written is named by (`one` of `unplaced`), on engine ID `id`. */
  static said(one, id) {
    const words = one.words.join(" ");
    if (one.why === "unread") return t("bvAdviceUnread", { words });
    if (one.why === "unheld") return t("bvAdviceUnheld", { words, aliases: one.aliases.join(", ") });
    return ModelAdvicePlaces.said(one, id);
  }

  /** The aliases of the engine ID a build of engine `engine` is on — the one it says (`said`) while that ID's engine is still the build's,
   *  else its engine's first (`AliasCatalog.buildId`) — out of the page's one reading of the aliases, with `runner`, the engine's registry
   *  row, naming the fields of their roles; null while the page holds no aliases. */
  static aliasesOf(said, engine, runner) {
    const data = AliasCatalogReader.PAGE.data;
    if (!data) return null;
    let catalog;
    try { catalog = new AliasCatalog(data); } catch { return null; }
    return new BuildValueFields(catalog, catalog.buildId(String(said || ""), String(engine || "")), runner);
  }
}

/** The advice the form writes by itself into a build on values (#651 step 5, the coordinator's variant 1: the form works only on values):
 *  the one rule of advice (`ModelAdvicePlaces`) puts each advice on the alias of the build's engine ID whose command writes its flag, and
 *  that alias takes the value — no field between, so an alias no field holds takes it too. What is not written is named as AdviceWrites
 *  names it: an advice the rule does not place (`none`, `many`, `template`), and every advice while the page has not read the aliases
 *  (`unread`). `writes` are the values by alias ID, as the writers of the form read an AdviceWrites's fields. */
export class AdviceValues {
  /** `advice`: flag groups; `aliases`: the aliases of the build's engine ID (a BuildAliasValues), null while the page has not read them. */
  constructor(advice, aliases) {
    const groups = Array.isArray(advice) ? advice.filter((words) => Array.isArray(words) && words.length) : [];
    this.aliases = aliases || null;
    if (!this.aliases) {
      this.writes = {};
      this.taken = new Set();
      this.unplaced = groups.map((words) => ({ words, why: "unread" }));
      return;
    }
    const places = new ModelAdvicePlaces(groups, this.aliases);
    this.writes = { ...places.byAlias };
    // The groups written, by their place in `advice`: what a writer takes out of the words the advice came from (OwnWordsMove).
    this.taken = new Set(Object.values(places.taken).flat());
    this.unplaced = places.unplaced;
  }
}

/** The own words of a build on values (EXTRA_ARGS) moved into its values (#651 step 5, the coordinator's variant 1, point 3): each flag
 *  group of them goes by the one rule of advice (AdviceValues) to the alias whose command on the build's engine ID writes it, its value
 *  read where the command has its `{v}`; a group the rule does not place stays. `writes`: the values by alias ID; `kept`: the own words
 *  left, as a line — the line as typed where nothing moves; `unplaced`: the groups left, as AdviceValues names them (`none`, `many`,
 *  `template`; every group `unread` while the aliases are not read). The page's twin of the controller's rule (`AdvicePlaces`): nothing is
 *  asked of the controller. */
export class OwnWordsMove {
  /** `text`: the own words as typed; `aliases`: the aliases of the build's engine ID, null while the page has not read them. */
  constructor(text, aliases) {
    const line = String(text ?? "");
    const groups = ModelAdvicePlaces.groups(AliasCommandText.split(line));
    const placed = new AdviceValues(groups, aliases);
    this.writes = placed.writes;
    this.unplaced = placed.unplaced;
    this.kept = placed.taken.size ? AliasCommandText.join(groups.filter((_, at) => !placed.taken.has(at)).flat()) : line;
  }

  /** Whether a flag moved into the values. */
  get moved() { return Object.keys(this.writes).length > 0; }
}

/** What each word of the line comes from, for the line under the rows (the mockup's «Новая команда (на машине)»): the controller says
 *  which field made each word (`owners` of `/api/llama-command-preview`); a word of an alias's field is the alias's command, of EXTRA_ARGS
 *  the build's own words, of the service part's fields or of no field the service part, of any other field a field of the build. */
export class BuildLineSources {
  /** The service part's fields whose words the launcher places, with no flag of the caravan's to tell them by: its launcher (a
   *  launcher's program and port are said by `RUNNER`), where it listens, its model and the model's name at the machine's entry
   *  (llama.cpp's model path is `LLAMA_MODELS_DIR`'s, its port `PORT`'s). Every other word of the service part is said behind a flag the
   *  engine keeps for itself, and the controller lists those flags per engine ID (`reservedFlags` of `GET /api/aliases`, the plan's
   *  «Служебная часть»: the layers on the cards, fit, the device, the companions' files, the metrics…): a field that writes one is the
   *  service part's on this engine. */
  static SERVICE = ["RUNNER", "HOST", "PORT", "API_PREFIX", "LLAMA_MODELS_DIR", "MODEL_FILE", "MODEL_NAME", "ALIAS", "VLLM_MODEL"];
  static OWN = "EXTRA_ARGS";
  /** The four sources, each with the words of its legend. */
  static WORDS = { service: "bvLineService", build: "bvLineBuild", alias: "bvLineAlias", own: "bvLineOwn" };

  /** The source of a word made by field `owner` (null: no field), with `carried` the fields of the aliases and `reserved` the fields that
   *  write a flag the engine keeps for itself. */
  static of(owner, carried, reserved) {
    if (!owner) return "service";
    if (owner === BuildLineSources.OWN) return "own";
    if (carried.has(owner)) return "alias";
    return BuildLineSources.SERVICE.includes(owner) || reserved.has(owner) ? "service" : "build";
  }

  /** The words of a reply with their sources: [{word, kind}]. `flags`: the flags the build's engine ID keeps for the caravan
   *  (`reservedFlags`); a field that writes one of them is the service part's. */
  static words(reply, carried, flags) {
    const tokens = Array.isArray(reply?.tokens) ? reply.tokens : [];
    // A line of values names the source of each word itself (#651: the controller lays it unit by unit); it is read only whole.
    const sources = Array.isArray(reply?.sources) ? reply.sources : [];
    if (tokens.length && sources.length === tokens.length && sources.every((kind) => kind in BuildLineSources.WORDS)) {
      return tokens.map((word, at) => ({ word, kind: sources[at] }));
    }
    const owners = Array.isArray(reply?.owners) ? reply.owners : [];
    const reserved = new Set(tokens.flatMap((word, at) => (owners[at] && flags.includes(AliasCommandText.flag(word)) ? [owners[at]] : [])));
    return tokens.map((word, at) => ({ word, kind: BuildLineSources.of(owners[at] ?? null, carried, reserved) }));
  }

  /** What the line block says of a reply: `ready` with its words; `refused` with the controller's refusal, the one a start meets — its
   *  sentence, and the key and the parameters it is said by where the controller named them (`refusal`); `none` where the controller
   *  built no line (no model yet); `unavailable` where it could not be asked. */
  static said(reply, carried, flags) {
    if (!reply) return { state: "unavailable", words: [] };
    if (reply.ok === false) return { state: "refused", words: [], ...BuildLineSources.refusal(reply) };
    const words = BuildLineSources.words(reply, carried, flags);
    return { state: words.length ? "ready" : "none", words };
  }

  /** A refusal of the line as the block keeps it: the controller's sentence (`error`, "" for none), and the key and the parameters a
   *  page says it by, where the controller named a key (rules::AppError::answer). */
  static refusal(reply) {
    const params = reply?.params && typeof reply.params === "object" && !Array.isArray(reply.params) ? reply.params : {};
    const key = typeof reply?.key === "string" && reply.key ? { key: reply.key, params } : {};
    return { error: String(reply?.error || ""), ...key };
  }

  /** The words of a refusal of the line — a reply refused, or what `said` keeps of it — for every block that shows the line: the page's
   *  words for its key in the reader's language where the page has them (i18n.js errorWords), else the controller's sentence, else that
   *  the controller returned no command. Said at each drawing, so a block drawn after a change of language says it in the new one (the review's
   *  finding on !1149: the blocks said the English sentence alone). */
  static refusalWords(refused) {
    const refusal = BuildLineSources.refusal(refused);
    return (refusal.key || refusal.error ? errorWords(refusal) : "") || t("commandPreviewUnavailable");
  }

  /** The line of `config` with its values `values` (by alias ID; null: none — a build of an engine that starts from its fields) on machine
   *  `hostId`, as the controller builds it for a start on engine ID `engineId` ("" for none): the controller checks the version that start
   *  runs on, the engine ID's own (`EngineIds::start_exact_version`), not the machine's. The reply as it comes, a refusal included; null
   *  when it could not be asked. */
  static async ask(config, hostId, engineId = "", values = null) {
    const body = { config, runnerCommand: true, hostId, ...(engineId ? { engineId } : {}), ...(values ? { values } : {}) };
    try {
      return await api("/api/llama-command-preview", { method: "POST", body });
    } catch (error) {
      return error.data?.ok === false ? error.data : null;
    }
  }

  /** The two things a build's line is made from, as the controller names them: its alias values, or its fields (#650, transitional). */
  static BASES = ["values", "fields"];

  /** What a save of `config` with its values `values` (null: none) on engine ID `engineId` would keep the build on, as the controller
   *  decides it (`POST /api/aliases/basis`, the save's own decision, written nowhere): "values" — its line from the commands of its aliases
   *  — or "fields"; null when it could not be asked, or the answer names neither. */
  static async basis(config, engineId, values = null) {
    try {
      const reply = await api("/api/aliases/basis", { method: "POST", body: { config, engineId, ...(values ? { values } : {}) } });
      return BuildLineSources.BASES.includes(reply?.basis) ? reply.basis : null;
    } catch {
      return null;
    }
  }
}

/** What a saved build of an engine that starts from alias commands, still on its fields, would say as values, and why it stays on them
 *  (#651 step 5, the coordinator's variant 1): the controller's move module says both in the build's row of the check of lines
 *  (`GET /api/aliases/lines?cell=`) — the values its move would make of its fields now, and today's reasons it would stay. The page reads
 *  no table of the move: the build form holds these values, and Apply puts the build onto them. */
export class BuildDraft {
  /** The draft of build `cellId`: {values, reasons, error} — `values` its move would make (null where its line could not be checked,
   *  `error` says why), `reasons` why it stays on its fields: today's, or the ones its move kept where none is said today;
   *  none where it would move. Throws when the controller could not be asked, or says no row of the build. */
  static async of(cellId, call = (path) => api(path)) {
    const id = String(cellId || "");
    const reply = await call(`/api/aliases/lines?cell=${encodeURIComponent(id)}`);
    const row = Array.isArray(reply?.builds) ? reply.builds.find((one) => one?.cell === id) : null;
    if (!row) throw new Error(`the check of lines said no row of ${id}`);
    const words = (list) => (Array.isArray(list) ? list.map(String) : null);
    const error = typeof row.error === "string" ? row.error : "";
    const values = !error && row.values && typeof row.values === "object" && !Array.isArray(row.values) ? { ...row.values } : null;
    return { values, reasons: words(row.reasons) ?? words(row.keptRefused) ?? [], error };
  }
}

/** The page's one reader of `GET /api/aliases` for the build form: read once, again on demand. `data` is the answer, null until read. */
export class AliasCatalogReader {
  static #page = null;

  /** The reader of the page: the Settings tab and the build's engine step read one answer, asked once. Made at its first use, never while
   *  the modules evaluate (this module stands in an import cycle of the page). */
  static get PAGE() {
    AliasCatalogReader.#page ??= new AliasCatalogReader();
    return AliasCatalogReader.#page;
  }

  constructor(call = (path) => api(path)) {
    this.call = call;
    this.data = null;
    this.asking = null;
  }

  /** What the page says of the aliases while it holds none: they are being read, or the reading did not come (nothing asks again until a
   *  view asks). The one choice of the words: the form's bar and its writers say it alike. */
  unreadWords() {
    return t(this.asking ? "bvCatalogReading" : "bvCatalogUnread");
  }

  read(fresh = false) {
    if (this.data && !fresh) return Promise.resolve(this.data);
    if (!this.asking) {
      this.asking = this.call("/api/aliases").then((data) => { this.data = data; this.asking = null; return data; },
        (error) => { this.asking = null; throw error; });
    }
    return this.asking;
  }
}

/**
 * The line a saved build of the llama.cpp family starts with, as the controller builds it (#651): the side panel of a node's server
 * (topology-nodes.js nodeServerDetailHtml) shows it, the same line the Settings tab names «Новая команда (на машине)» (cell-settings.js
 * lineHtml), asked the same way (BuildLineSources.ask: the build's config, its machine, its engine ID). The page builds no line of its own:
 * until #651 the panel rewrote the builder in JS, and after #651 step 1 that copy drew a line no start runs.
 *
 * The controller names each word's source by trying the build's fields one by one (`CellCommand::token_owners`), so a line is asked only
 * while the operator keeps the panel's block open, and once per build as it stands (`basis`: its config, machine and engine ID): a drawing
 * of the board asks nothing again, a changed build is asked anew. The answer is kept and drawn into each block of the build when it comes
 * (`paint`). An open made by the operator asks again (`open`): a line the controller could not give is not kept from the next look.
 */
export class CellLines {
  /** The hook of the block (docs/testability.md): its state is `asking`, `ready`, `refused`, `none`, `unavailable`, or `folded` — the
   *  block shut and nothing asked yet. */
  static HOOK = "cell-line";

  /** `ask(config, hostId, engineId, values)`: the asking (BuildLineSources.ask); `doc()`: the document the blocks are painted in. */
  constructor({ ask = (...said) => BuildLineSources.ask(...said), doc = () => globalThis.document } = {}) {
    this.ask = ask;
    this.doc = doc;
    /** Cell id → the build last drawn: { config, hostId, engineId }. */
    this.builds = new Map();
    /** Cell id → the last asking: { basis, said, command }. */
    this.kept = new Map();
  }

  /** The build as it is asked: its saved fields, without the role words the controller lays over them for the page (AliasRoles.KEY,
   *  never saved), its machine, its engine ID ("" for none) and its values by alias ID (#651 step 5: the board's `slotValues`; null for a
   *  build that keeps none) — a build on values is started from its values, not its fields, and its line is asked so. */
  static build(config, hostId, engineId, values = null) {
    const fields = { ...(config || {}) };
    delete fields[AliasRoles.KEY];
    const kept = values && typeof values === "object" && !Array.isArray(values) ? { ...values } : null;
    return { config: fields, hostId: String(hostId || ""), engineId: String(engineId || ""), values: kept };
  }

  static basis(build) {
    return JSON.stringify([build.config, build.hostId, build.engineId, build.values]);
  }

  /** What the block of cell `id` says, the build `build` drawn: the kept answer while the build stands as it was asked; else — the block
   *  open — the asking, started here; else nothing asked ("folded"). */
  said(id, build, open) {
    this.builds.set(id, build);
    const kept = this.kept.get(id);
    if (kept?.basis === CellLines.basis(build)) return kept;
    if (!open) return { said: { state: "folded", words: [] }, command: "" };
    return this.#asking(id, build);
  }

  /** The operator opened the block of cell `id`: its line asked again — unless the same build is being asked now — and the block drawn
   *  at once. False for a cell no block of which was drawn. */
  open(id) {
    const build = this.builds.get(id);
    if (!build) return false;
    const kept = this.kept.get(id);
    if (kept?.said.state !== "asking" || kept.basis !== CellLines.basis(build)) this.#asking(id, build);
    this.paint(id);
    return true;
  }

  #asking(id, build) {
    const entry = { basis: CellLines.basis(build), said: { state: "asking", words: [] }, command: "" };
    this.kept.set(id, entry);
    Promise.resolve()
      .then(() => this.ask(build.config, build.hostId, build.engineId, build.values))
      .then((reply) => reply, () => null)
      .then((reply) => {
        if (this.kept.get(id) !== entry) return;
        entry.said = BuildLineSources.said(reply, new Set(), []);
        entry.command = entry.said.state === "ready" && typeof reply?.command === "string" && reply.command.trim()
          ? reply.command : entry.said.words.map((one) => one.word).join(" ");
        this.paint(id);
      });
    return entry;
  }

  /** The block of cell `id`, the build `build` drawn; `open`: the operator keeps it open. */
  html(id, build, open) {
    const { said, command } = this.said(id, build, open);
    const k = escapeHtml(id);
    const copy = said.state === "ready"
      ? ` <button class="nsd-copy-btn" type="button" data-cell-command-copy="${escapeHtml(command)}" title="${escapeHtml(t("copyCommand"))}">${CaravanIcon.html("copy")}</button>`
      : "";
    const head = `<div class="nsd-cfg-head">${escapeHtml(t("bvLineHead"))}${copy}</div>`;
    const body = said.state === "ready"
      ? `<pre class="command-preview nsd-cmd-pre">${CellLines.wordsHtml(said.words.map((one) => one.word))}</pre>`
      : `<pre class="command-preview nsd-cmd-pre muted">${escapeHtml(CellLines.gap(said))}</pre>`;
    return `<div class="nsd-cfg-section" data-t="${CellLines.HOOK}" data-t-id="${k}" data-t-state="${said.state}">${head}${body}</div>`;
  }

  /** What the block says while it has no words: the words of the Settings tab's line (cell-settings.js CellSettings.lineGap). */
  static gap(said) {
    if (said.state === "refused") return BuildLineSources.refusalWords(said);
    if (said.state === "folded") return "";
    return t({ asking: "bvLineAsking", unavailable: "commandPreviewUnavailable" }[said.state] || "bvLineNone");
  }

  /** The words, a flag with its value on a line of their own. */
  static wordsHtml(words) {
    const parts = [];
    for (let at = 0; at < words.length; at += 1) {
      const word = words[at];
      const value = words[at + 1];
      if (word.startsWith("--") && value !== undefined && !value.startsWith("-")) {
        parts.push(`<span class="cmd-token">${escapeHtml(word)} <span class="cmd-value">${escapeHtml(value)}</span></span>`);
        at += 1;
      } else parts.push(`<span class="cmd-token">${escapeHtml(word)}</span>`);
    }
    return parts.join("\n");
  }

  /** Each block of cell `id` in the document, drawn again with what is kept. */
  paint(id) {
    const build = this.builds.get(id);
    const doc = this.doc();
    if (!build || !doc?.querySelectorAll) return;
    const at = String(id).replace(/["\\]/g, "\\$&");
    for (const block of doc.querySelectorAll(`[data-t="${CellLines.HOOK}"][data-t-id="${at}"]`)) block.outerHTML = this.html(id, build, true);
  }
}

/** The page's one keeper of the lines (the board draws a panel a cell, the details control opens them). */
export const CELL_LINES = new CellLines();
