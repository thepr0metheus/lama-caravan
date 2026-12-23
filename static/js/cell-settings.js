import { CaravanIcon } from "./caravan-icons.js";
// The Settings tab of a build's block: what the build runs with, said by alias (#650 step 4, the owner's mockups of 2026-12-12; before
// it issue #197, «алиасы — главные, полная форма по кнопке»). The tab leads with the engine ID the build is on — a build picks an engine
// ID, not an engine — and the aliases with a command on that ID, by the groups and places of the /params page: each row the alias's
// value typed by its template, what its command writes into the line for it, and the model's advice where one is placed by flag. Under
// the rows the line itself, each word by its source. The service fields, the build's own fields and its own words are the second half:
// the one `#cellEditor` node placed here by its button (`CellForm.mount`, #196), less the fields the aliases already show.
//
// A build keeps its values by alias ID, and the tab edits those (#651 step 5, the coordinator's variant 1: the form works only on values):
// the form holds them (remote-cells.js CellForm), Apply saves them as they are with the fields and the engine ID, and no field of an alias
// is read or written here. A build of an engine that starts from alias commands, still on its fields, keeps none: the tab says so, shows
// the values its fields say as the controller's move would make them (build-values.js BuildDraft) with the reasons it stays, and puts the
// build onto them only at the operator's word. What draws a value row is here; the rules it draws with — the template's check, an engine
// ID's aliases, the words of a command, the advice by flag — are in build-values.js, one job a class. Kept here is the state of this
// surface: which build the form is filled with, and what its fields and values said when it was filled; the search and the filter, which
// dim rows and never redraw them; the picker of engine IDs and its trial; and, while the form holds the build, the editor's node standing
// in the tab.
import { toast, escapeHtml } from "./utils.js";
import { lang as pageLang, t } from "./i18n.js";
import { AliasCatalog } from "./alias-catalog.js";
import { BuildEdit } from "./build-edit.js";
import { AliasCatalogReader, AliasLineWords, BuildAliasValues, BuildDraft, BuildLineSources, BuildValueFields, ModelAdvicePlaces } from "./build-values.js";
import { Qwen4Build } from "./cell-config.js";
import { CellDetails } from "./cell-details.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineWords } from "./engine-words.js";
import { modelsByPath } from "./form.js";
import { LAUNCH_CATALOG } from "./launch-catalog.js";
import { LaunchFields } from "./launch-fields.js";
import { LaunchKeys } from "./launch-path.js";
import { LaunchSetEditor } from "./launch-set-editor.js";
import { LaunchSetNames } from "./launch-set-names.js";
import { LastStop } from "./last-stop.js";
import { LibraryPath } from "./library-path.js";
import { runnerRegistry, usesLlamaConfig } from "./llama-edit.js";
import { MachineBuild } from "./machine-build.js";
import { FitPicker } from "./model-fits.js";
import { LaunchThreads } from "./placement.js";
import { boardCell } from "./remote-cells.js";
import { SavedNow } from "./saved-now.js";
import { SettingsBar } from "./settings-bar.js";
import { SettingsIdGrid } from "./settings-id-grid.js";
import { SettingsRun } from "./settings-run.js";
import { Icon } from "./ui-parts.js";
import { ValueCombo } from "./value-combo.js";
export class CellSettings {
  /** The data-t names of the tab (docs/testability.md); data-t-id = the build's key (its id); a row's, a star's and an advice's add
   *  ":<alias ID>", an engine ID's ":<number>". The view says idle (the form holds another build, or none) or open; a row says set,
   *  changed, empty, refused (the build's value is one its alias does not take), draft (a value the fields of a build on fields say, not
   *  yet the build's) or unheld (the build keeps no value for it: it starts by its fields); the picker says closed or open, an engine ID
   *  in it current, offered or refused (its engine is not in the registry) — the grid of engine IDs it is (issue #720) keeps the hooks of
   *  engine-id-grid.js —; the line says asking, ready or none. The note of a build that keeps no values (`draft`) says
   *  fields (idle: it starts by its fields), asking, ready, taken or failed (the values its fields say, asked of the controller, shown,
   *  put in the form's hands, or not read), or engine (its engine starts every build by its fields). The fields' button and its host say
   *  idle or open — whether the engine editor stands in this tab. The provenance line says absent (the config keeps no mark of a set) or
   *  named (it keeps one, and the set resolves); a mark whose set is gone draws no line at all (issue #205). */
  static HOOKS = {
    view: "cell-settings", open: "cell-settings-open", query: "cell-settings-query", only: "cell-settings-only",
    star: "cell-settings-star", alias: "cell-settings-alias", group: "cell-settings-group", advice: "cell-settings-advice", unplaced: "cell-settings-unplaced",
    engineId: "cell-settings-engine-id", pick: "cell-settings-pick", trial: "cell-settings-trial", take: "cell-settings-take",
    line: "cell-settings-line", fields: "cell-settings-fields", fieldsHost: "cell-settings-fields-host",
    add: "cell-settings-add", saveSet: "cell-settings-save-set", provenance: "cell-settings-provenance", draft: "cell-settings-draft",
  };
  /** The note of a build that keeps no values, while the form holds none for it (`draft`). */
  static NO_DRAFT = Object.freeze({ state: "none", values: null, reasons: [], error: "" });
  /** Where the engine editor stands while the tab of a build holds it: one host per build key. The home is the markup's own place for
   *  the node (`#cellEditorHome`), hidden between mounts — no screen shows it there (issue #195). */
  static ENGINE = "cws-engine-";
  static HOME = "cellEditorHome";
  /** The wait before the line is asked again after an edit, ms: one question for a word typed, not one per key. */
  static LINE_WAIT = 250;

  static engineHost(key) {
    return CellSettings.ENGINE + key;
  }

  /** What the line under the rows says of the set the build was launched from (issue #205, the owner's variant B): its three states,
   *  decided from the mark the build's record keeps and the sets the page holds — never from a guess.
   *  "absent": no mark is kept — the honest line the tab always said (`cwSetProvenance`).
   *  "named": the mark's id resolves to a live set — named by the live set's own name and the moment it was taken.
   *  "gone": the mark is kept but its set resolves to none — nothing is said of the set then.
   *  `mark` is the record's {id, name, takenAt} or null; `sets` the live sets as /api/launch-sets said them; `catalog` the aliases a set's
   *  values are named by (an AliasCatalog; null: the page's reading). */
  static provenance(mark, sets, when = { lang: "en", now: Date.now() }, catalog = null) {
    if (!mark || !mark.id) return { state: "absent" };
    const set = (sets || []).find((one) => one?.id === mark.id);
    if (!set) return { state: "gone" };
    // The moment as the page writes a moment (LastStop.written): an unreadable one is said unknown, never drawn as a date it is not.
    const taken = new LastStop({ state: "known", at: Number(mark.takenAt) }, when);
    return { state: "named", name: LaunchSetNames.of(set, null, catalog), when: taken.state === "known" ? taken.written(true) : t("lastStopUnknown") };
  }

  static css(value) {
    return globalThis.CSS?.escape ? globalThis.CSS.escape(value) : String(value).replace(/["\\]/g, "\\$&");
  }

  /** Draws with `paint` and gives the keyboard back to the control of the tab that had it (launch-path.js LaunchKeys), the search of the engine IDs'
   *  grid by its grid's name (FitPicker, issue #720). */
  static keepFocus(doc, paint) {
    const held = LaunchKeys.held(doc), searched = FitPicker.typedIn(doc);
    paint();
    FitPicker.resume(doc, searched);
    LaunchKeys.resume(doc, held);
  }

  constructor({ catalog = null, aliases = null, admin = () => false, line = null, basis = null, draft = null, fits = null } = {}) {
    // The page's readers: the launch sets and the stars (launch-catalog.js) and the aliases (`GET /api/aliases`). A reader handed in is kept
    // as given; the page's own launch reader is read through the accessor below, at the moment a row is drawn — never while this class is
    // built: `CELL_SETTINGS` is built as its module evaluates, and that reader stands across an import cycle (`launch-catalog.js` →
    // `i18n.js` → … → this module). The aliases' reader and the asking of the line are made at their first use for the same reason
    // (build-values.js stands in that cycle too); so is the asking of the basis a trial says.
    this.given = catalog;
    this.aliasReader = aliases;
    // The marks' reader handed in (issue #720), for the picker's grid of engine IDs (`ids`), made at its first use for the same reason.
    this.fitsReader = fits;
    this.admin = admin;
    this.lineAsk = line;
    this.basisAsk = basis;
    this.draftAsk = draft;
    this.dictAsk = null;
    this.aliasAsk = null;
    // The form, confirmation, and saved-set writer are wired when the board binds the settings tab.
    this.form = null;
    this.confirm = async () => false;

    this.editor = null;
    // What the board drew per build, while its tab stands: {engine, engineId, config, provenance, values} — the tab's idle reading,
    // before the form holds it. `provenance` is the mark of the last set the build was launched from (issue #205): null when none is
    // kept. `values` the build's values by alias ID (`slotValues`): null for a build that keeps none.
    this.cells = new Map();
    // The build the form is filled with for its tab, and what the person changed of it (`edit`).
    this.key = "";
    this.change = null;
    this.recovery = null;
    this.query = "";
    this.onlySet = true;
    this.busy = false;
    this.writing = false;
    this.bound = false;
    // The picker of engine IDs: open or not, and the ID tried before it is taken ("" none).
    this.picking = false;
    this.trial = "";
    // What a save on the tried ID would keep the build on, as the controller said it (`askBasis`): "values", "fields", or null while it is
    // not known — asked, or the asking failed —; and the count of askings, so the answer of a trial that ended is let go.
    this.trialBasis = null;
    this.basisSeq = 0;
    // The line of the build the form holds, as the controller built it last: {state: "asking" | "ready" | "none", words}.
    this.line = { state: "none", words: [] };
    this.lineSeq = 0;
    this.lineTimer = null;
    // What the fields of the held build say as values, for a build of an engine that starts from its values still on its fields
    // (BuildDraft): {state: "none" | "asking" | "ready" | "failed", values, reasons, error}; and the count of askings, so the answer for a
    // build let go is let go too.
    this.draft = CellSettings.NO_DRAFT;
    this.draftSeq = 0;
    // The page's language and moment for the provenance line's date, read at each drawing — a test gives its own.
    this.when = () => ({ lang: pageLang, now: Date.now() });
  }

  // ── what the tab reads ──────────────────────────────────────────────────────────────────────────────

  /** What the form was filled with, what it says now, and the record it stands on (build-edit.js); made at its first use, for that module stands in the
   *  import cycle too. */
  get edit() { return this.change ??= new BuildEdit(); }

  /** True while the form holds build `key` for its tab. */
  holds(key) {
    if (!this.key || this.key !== String(key) || !this.form) return false;
    return this.form.holds(this.key);
  }

  /** Are the engine's fields standing in the tab of `key` now? The answer is the form's, not a flag kept here (#196). */
  fieldsOpen(key) {
    return this.holds(key) && this.form?.hostId?.() === CellSettings.engineHost(key);
  }

  /** The half of the tab shown: "values" — the engine ID and the values by alias —, or "fields" — the service fields, the build's fields
   *  and its own words in their place (the owner's mockup 4: the button of the second half shows it instead of the first). */
  half(key) {
    return this.fieldsOpen(key) ? "fields" : "values";
  }

  /** What is not applied: the fields and the aliases whose value the person changed; the build put onto values from its fields; an engine ID picked; and
   *  anything of these, or the switch of the copy on the machine's disk. */
  dirty() { return this.edit.mine.fields; }
  valuesDirty() { return this.edit.mine.values; }
  ontoValues() { return this.holds(this.key) && this.edit.onto; }
  idChanged() { return this.holds(this.key) && this.edit.mine.id; }
  pending() { return this.holds(this.key) && this.edit.pending; }

  /** The engine the build's config is written for: the form's runner while it holds the build, else what the board says. */
  engineOf(key) {
    if (this.holds(key)) return this.form.runner();
    return this.cells.get(String(key))?.engine || "";
  }

  /** The aliases, read: an AliasCatalog, or null while they are not (asked, or the asking failed). */
  catalogOfAliases() {
    const data = this.aliases.data;
    if (!data) return null;
    try { return new AliasCatalog(data); } catch { return null; }
  }

  /** The engine ID the build of `key` is on: the one the form saves while it holds the build, the one the board says otherwise — while
   *  its engine is still the build's — and else the first ID of the build's engine, which the controller gives a build that says none.
   *  "" where the engine has no ID (a command of the operator's own). */
  numberOf(key, catalog = this.catalogOfAliases()) {
    const said = this.holds(key) ? this.form.engineId?.() || "" : this.cells.get(String(key))?.engineId || "";
    // A waiting cell has no saved engine. Its first ID must be a choice, even when it is the first in the catalog.
    if (this.holds(key) && this.recovery) return said;
    return catalog?.buildId(said, this.engineOf(key)) || "";
  }

  /** The path of a config's model file in the library; "" for a build of none. The one reading of the field here. */
  static modelFile(fields) {
    return String(fields?.MODEL_FILE || "");
  }

  /** The model row of the library for a config, null where the library does not list its model. */
  static modelOf(fields) {
    return modelsByPath().get(CellSettings.modelFile(fields)) || null;
  }

  /** The config the tab reads for build `key`, whole: the form's while it holds the build, else the one the board last drew. The model and
   *  the place's threads are read from it, and the service fields and the build's own fields of the second half are it. */
  configOf(key) {
    const k = String(key);
    return this.holds(k) ? this.form.read() : (this.cells.get(k)?.config || {});
  }

  /** The values build `key` keeps by alias ID: the form's while it holds the build, else the board's; null where it keeps none. */
  valuesOf(key) {
    const k = String(key);
    if (this.holds(k)) return this.form.valuesNow();
    return this.cells.get(k)?.values ?? null;
  }

  /** The reading the tab draws now: the config, the engine ID and its aliases, the values the build keeps for them and the values it kept
   *  at the filling, the model's advice placed by flag, and each alias's row. A build that keeps no values has its rows unheld — or, while
   *  the form holds it, the values its fields say (`draft`), shown and not yet its own. One reading per drawing; the rows, the counts and
   *  the filter all take it from here. */
  reading(key) {
    const k = String(key);
    const catalog = this.catalogOfAliases();
    if (!catalog) return null;
    const fields = this.configOf(k);
    const number = this.numberOf(k, catalog);
    const values = new BuildAliasValues(catalog, number);
    const kept = this.valuesOf(k);
    // The first edit supplies the values. Opening a waiting record must never turn absence into a saved empty object.
    const held = kept !== null || !!(this.holds(k) && this.recovery && values.fromCommands && number);
    const draft = !held && this.holds(k) && this.draft.state === "ready" ? this.draft.values : null;
    const read = values.values(kept ?? draft);
    const base = this.holds(k) ? values.values(this.edit.base.values).values : read.values;
    const model = CellSettings.modelOf(fields);
    const engine = values.row?.engine || "";
    const advice = new ModelAdvicePlaces(usesLlamaConfig(engine) ? model?.advice : [], values);
    const caravan = { window: Number(model?.ggufMeta?.contextLength || 0), threads: String(fields[LaunchThreads.PLACE] || ""), llama: usesLlamaConfig(engine) };
    const rows = values.aliases.map((alias) => {
      const command = values.command(alias);
      const value = read.values[alias.id];
      const refusal = read.refused[alias.id] || null;
      const said = value !== undefined || refusal !== null;
      const state = !held ? (said ? "draft" : "unheld") : refusal ? "refused" : value === undefined ? "empty"
        : Object.hasOwn(base, alias.id) && BuildAliasValues.same(base[alias.id], value) ? "set" : "changed";
      return { alias, command, value, held, state, refusal, advice: advice.of(alias.id),
               line: refusal ? AliasLineWords.refused() : AliasLineWords.of(alias, command, value, caravan) };
    });
    return { catalog, number, values, kept, read, rows, advice, fields, engine, met: this.holds(k) ? this.edit.met : { fields: {}, values: {}, id: null } };
  }

  /** The values the build says as a set, for «Сохранить как набор…»: `{values, omitted}` (#651 step 5.4c, the remainder's R3). A build on
   *  values says its values by alias ID, as its engine ID takes them now; the settings it keeps beside them — its own words, a service
   *  field — no set keeps, and they are named (`omitted`); a field its move left says nothing. A build on its fields says the values the
   *  controller's move makes of them (BuildDraft, `askDraft`) once they are read for the build the form holds, and else none: the page
   *  makes up no values out of fields. Every setting it keeps is named then. */
  setValues(key) {
    const fields = MachineBuild.fieldsOfCell(this.configOf(key));
    const reading = this.aliases.data ? this.reading(key) : null;
    const named = (only) => Object.keys(fields).filter((field) => fields[field] !== "" && (!only || only.has(field)));
    // A build on values of an ID that names no service fields (no answer of the controller said them) names every setting it keeps.
    if (reading?.kept != null) return { values: { ...reading.read.values }, omitted: named(CellSettings.shownOnly(reading)) };
    const draft = this.holds(key) && this.draft.state === "ready" ? this.draft.values : null;
    return draft ? { values: { ...draft }, omitted: named(reading?.values.serviceFields || null) } : { values: {}, omitted: named(null) };
  }

  // ── what the form says, and what it is told ─────────────────────────────────────────────────────────

  /** Fills the form with build `key`'s saved config, unless it holds it already: edits of another build not applied are let go only when
   *  the operator says so. True when the form holds `key` after it. */
  async open(key, doc = globalThis.document) {
    const k = String(key);
    if (!this.form) return false;
    if (this.catalog.favorites && this.catalog.data) this.ensureDictionary(doc, true);
    if (this.holds(k)) return true;
    if (!(await this.leave(k, doc))) return false;
    const was = { key: this.key, query: this.query, onlySet: this.onlySet };
    // Selecting another build can detach the old host with the editor inside it. Fill and its synchronous readback look up fields by
    // document id, so the node must be back in the document before either runs.
    const previousHost = this.fieldsOpen(was.key) && CellSettings.engineHost(was.key);
    if (previousHost && !this.form.mount(CellSettings.HOME)) return false;
    // The key first: the filling is heard back at once as "filled" (refill), which reads the form for the build held.
    this.key = k;
    this.query = "";
    this.onlySet = true;
    this.picking = false;
    this.dropTrial();
    if (!this.form.fill(k)) {
      Object.assign(this, was);
      if (previousHost) this.form.mount(previousHost);
      return false;
    }
    if (was.key && was.key !== k) this.paintAll(doc, was.key);
    return this.holds(k);
  }

  /** The form filled for build `key` by another hand — the launch builder's headless fill (launch-config.js) — edited here as it stands.
   *  `onlySet`: whether the list opens on the rows that hold a value or an advice only. False when the form holds another build. */
  adopt(key, { onlySet = false } = {}, doc = globalThis.document) {
    const k = String(key);
    if (!k || !this.form?.holds(k)) return false;
    const was = this.key;
    this.key = k;
    this.query = "";
    this.onlySet = !!onlySet;
    this.takeBase();
    this.dropDraft();
    if (was && was !== k) {
      if (this.form.hostId?.() === CellSettings.engineHost(was)) this.form.mount(CellSettings.HOME);
      this.paintAll(doc, was);
    }
    this.askDraft(doc);
    return true;
  }

  /** The other hand let the form go: build `key` is no one's to keep here, and what was typed for it is let go. */
  release(key) {
    if (!this.key || this.key !== String(key)) return false;
    if (this.fieldsOpen(this.key)) this.form.mount(CellSettings.HOME);
    this.key = "";
    this.takeBase();
    this.picking = false;
    this.dropTrial();
    this.dropDraft();
    return true;
  }

  /** What the form holds for the build of this tab is the new start, over the record the board's row says; all of it let go where the form holds another
   *  build, or none. A build not made yet, or one that waits for a choice, has no record: it is saved whole. */
  takeBase() {
    const held = this.holds(this.key);
    this.change = held ? new BuildEdit(BuildEdit.recorded(boardCell(this.key)), BuildEdit.readBy(this.form)) : new BuildEdit();
    if (held) SettingsRun.filled(this.key, this.edit.base);
    // Snapshot the public refusal at filling. A board redraw must not renew an edit in progress.
    const refusal = held && this.form.held?.startRefusal;
    this.recovery = refusal?.key === "buildAdoptRefused" ? { id: this.key, hostId: this.form.held.hostId, version: refusal.version } : null;
    if (this.recovery) this.onlySet = false;
  }

  /** The form was filled — by this tab or by another hand: for the build held, what it says is the new start. A build that keeps no
   *  values while its engine ID starts from them has what its fields say asked (`askDraft`). */
  refill(doc = globalThis.document) {
    if (!this.key || this.writing) return;   // what this tab writes itself is no new start (`told`)
    this.takeBase();
    this.dropDraft();
    this.paintAll(doc);
    this.askDraft(doc);
    this.askLine(doc);
  }

  /** The form was saved — by this tab's Apply: `sent`, the record of build `id`, is what it has now. What was typed meanwhile waits. */
  settle(doc = globalThis.document, sent = BuildEdit.readBy(this.form), id = this.key) {
    if (!this.holds(this.key) || id !== this.key) return;
    if (this.edit.record) this.told(sent, doc, { own: true });
    else {
      this.change = new BuildEdit(sent, sent);
      this.edit.now = BuildEdit.readBy(this.form);
    }
    this.recovery = null;
    if (this.edit.base.values) this.dropDraft();
    this.paint(doc);
    this.paintFoot(doc);
  }

  /** The build is saved as `saved` from now on (issue #750): the form is told what differs, what the person changed stays in it (BuildEdit.tell), and the tab is
   *  drawn once, the search, the filter, the picker and the caret as they were. `own`: the record is of this tab's Apply. False where nothing differs. */
  told(saved, doc = globalThis.document, { own = false } = {}) {
    const { edit } = this, engine = this.catalogOfAliases()?.engineId(saved.engineId)?.engine;
    if (!own && !BuildEdit.any(BuildEdit.between(edit.record, saved))) return false;
    let came = false;
    this.writing = true;
    try {
      CellSettings.keepFocus(doc, () => { came = edit.tell(this.form, this.key, saved, { own, engine }); });
    } finally {
      this.writing = false;
    }
    if (own && !came) return true;
    if (!own) SettingsRun.filled(this.key, edit.base);
    if (edit.now.values === null) this.dropDraft();
    this.paintAll(doc);
    this.askDraft(doc);
    this.askLine(doc);
    return true;
  }

  /** May the form be filled for build `key` now? The edits here not applied would go: not without the operator's word. */
  async leave(key, doc = globalThis.document) {
    if (!this.holds(this.key) || !this.pending()) return true;
    const cell = CellDetails.titleIn(doc, this.key) || this.key;
    return !!(await this.confirm(t("cwDirtyLeave", { cell }), { danger: false }));
  }

  /** The values the form holds from now on (`next`, by alias ID; null: none), put through the form's own hand (CellForm.putValues), and
   *  what it says now drawn. */
  putValues(next, doc = globalThis.document) {
    if (!this.holds(this.key)) return false;
    this.writing = true;
    try {
      this.form.putValues(next);
      this.edit.now = BuildEdit.readBy(this.form);
    } finally {
      this.writing = false;
    }
    this.paint(doc);
    this.paintFoot(doc);
    this.askLine(doc);
    return true;
  }

  /** Alias `id`'s value written into the values the form holds: a word without its edge spaces — as the controller reads a value
   *  (`BuildValue::read`) — or a switch's true or false; no value — "" — takes the alias's value away. */
  writeValue(id, value, doc = globalThis.document) {
    const next = { ...(this.form.valuesNow() || {}) };
    if (typeof value === "boolean") next[id] = value;
    else if (String(value ?? "").trim() === "") delete next[id];
    else next[id] = BuildAliasValues.edit(next[id] ?? this.edit.base.values?.[id], String(value).trim());
    return this.putValues(next, doc);
  }

  /** One row's edit, as its control says it: a word typed or chosen, or a switch's "1", "0" or "" (no value). False for a build whose
   *  values the form does not hold — it starts by its fields — and for an alias with no command on its engine ID. */
  setValue(id, word, doc = globalThis.document) {
    const reading = this.holds(this.key) ? this.reading(this.key) : null;
    const row = reading?.rows.find((one) => one.alias.id === String(id));
    if (!row?.held) return false;
    const value = row.alias.template?.type === "boolean" && word !== "" ? word === "1" : String(word ?? "");
    return this.writeValue(row.alias.id, value, doc);
  }

  /** «Взять»: the model's advice for alias `id` written as its value. */
  takeAdvice(id, doc = globalThis.document) {
    const reading = this.holds(this.key) ? this.reading(this.key) : null;
    const row = reading?.rows.find((one) => one.alias.id === String(id));
    if (!row?.held || row.advice === undefined) return false;
    return this.writeValue(row.alias.id, row.advice, doc);
  }

  /** The form changed by another hand — the map, the fields standing in this tab, a value a field's own control writes — : what it says
   *  now, drawn. */
  sync(doc = globalThis.document) {
    if (this.writing || !this.holds(this.key)) return false;
    const before = this.edit.now;
    this.edit.now = BuildEdit.readBy(this.form);
    if (!BuildEdit.any(BuildEdit.between(before, this.edit.now))) return false;
    this.paint(doc);
    this.paintFoot(doc);
    this.askLine(doc);
    return true;
  }

  /** The aliases whose value the template or the command does not take, by name: Apply sends none of them — the controller refuses such a
   *  value, and the operator is told which ones before anything is asked. */
  refusedNames() {
    const reading = this.holds(this.key) ? this.reading(this.key) : null;
    return (reading?.rows || []).filter((row) => row.state === "refused").map((row) => row.alias.name);
  }

  /** The editor's Apply: its checks, its question, its save (heard back as "saved"). True when saved. */
  async apply(doc = globalThis.document) {
    if (this.busy || !this.holds(this.key)) return false;
    if (this.recovery) {
      const reading = this.reading(this.key);
      const modelField = runnerRegistry().find((row) => row.id === reading?.engine)?.modelField;
      if (!this.recovery.version || !this.recovery.hostId || this.form.cellId() !== this.recovery.id || !this.form.saveRecovery) {
        toast(t("buildRecoveryChanged"));
        return false;
      }
      if (!reading?.values.row || !modelField || !String(reading.fields[modelField] ?? "").trim()
          || (reading.values.fromCommands && !Object.keys(reading.kept ?? {}).length)) {
        toast(t("buildAdoptRefused"));
        return false;
      }
    }
    const refused = this.refusedNames();
    if (refused.length) {
      toast(t("bvApplyRefused", { n: refused.length, aliases: refused.join(", ") }));
      return false;
    }
    this.busy = true;
    this.paintFoot(doc);
    let ok = false;
    try {
      this.edit.now = BuildEdit.readBy(this.form);
      // Recovery needs its own conditional submit. Never fall back to an ordinary save, even on an older form.
      ok = this.recovery ? !!(await this.form.saveRecovery(this.recovery)) : !!(await this.form.save({ edit: this.edit }));
    } finally {
      this.busy = false;
    }
    this.catchUp(doc);
    this.paintFoot(doc);
    return ok;
  }

  /** Back to the saved config: the form filled again from it (heard back as "filled"). */
  discard() {
    if (this.busy || !this.holds(this.key)) return false;
    this.picking = false;
    this.dropTrial();
    return !!this.form.fill(this.key);
  }

  // ── a build on its fields ───────────────────────────────────────────────────────────────────────────

  /** The note let go, and the answer on its way for it. */
  dropDraft() {
    this.draft = CellSettings.NO_DRAFT;
    this.draftSeq += 1;
  }

  /** The held build keeps no values, and a build on its engine ID starts from them: what its fields say as values, and why it stays on its
   *  fields, asked of the controller (BuildDraft, the move module's) — once a filling, again at the operator's retry. Nothing is asked for a
   *  build that keeps values, a cell not made yet, an ID whose engine starts every build by its fields, or while the aliases are not read. */
  askDraft(doc = globalThis.document, retry = false) {
    const key = this.key;
    if (this.recovery || !this.holds(key) || this.form.valuesNow() !== null || (!retry && this.draft.state !== "none")) return false;
    const cellId = String(this.form.cellId?.() ?? key);
    const reading = this.aliases.data ? this.reading(key) : null;
    if (!cellId || !reading?.values.fromCommands) return false;
    const seq = ++this.draftSeq;
    this.draft = { ...CellSettings.NO_DRAFT, state: "asking" };
    this.paint(doc);
    Promise.resolve().then(() => (this.draftAsk ?? BuildDraft.of)(cellId)).then((said) => {
      if (seq !== this.draftSeq || key !== this.key) return;
      this.draft = said.values ? { state: "ready", values: said.values, reasons: said.reasons, error: "" }
        : { ...CellSettings.NO_DRAFT, state: "failed", reasons: said.reasons, error: said.error };
      this.paint(doc);
    }, (error) => {
      if (seq !== this.draftSeq || key !== this.key) return;
      this.draft = { ...CellSettings.NO_DRAFT, state: "failed", error: String(error?.message || error || "") };
      this.paint(doc);
    });
    return true;
  }

  /** «Перевести сборку на эти значения»: the values its fields say put in the form's hands, to edit and apply; Apply puts the build onto
   *  them, and Discard leaves it on its fields. */
  takeDraft(doc = globalThis.document) {
    if (!this.holds(this.key) || this.draft.state !== "ready" || this.form.valuesNow() !== null) return false;
    return this.putValues(this.draft.values, doc);
  }

  /** What the note of a build that keeps no values says: "engine" — its engine ID starts every build by its fields —, "fields" — the tab
   *  idle —, the draft's state while the form holds the build ("taken" once its values are in the form's hands), or "none". */
  draftState(key, reading) {
    if (!reading?.rows.length) return "none";
    if (!reading.values.fromCommands) return reading.kept === null ? "engine" : "none";
    if (!this.holds(key)) return reading.kept === null ? "fields" : "none";
    if (reading.kept !== null) return this.draft.state === "ready" ? "taken" : "none";
    return this.draft.state;
  }

  /** The button of the service fields and the build's fields: the one editor comes to this tab, or goes home when pressed again —
   *  moved, never copied (#196). Filling the form for the build comes first. */
  async fields(key, doc = globalThis.document) {
    const k = String(key);
    if (!this.form) return false;
    if (this.fieldsOpen(k)) return this.form.mount(CellSettings.HOME);
    if (!this.holds(k) && !(await this.open(k, doc))) return false;
    return !!this.form.mount(CellSettings.engineHost(k));
  }

  /** «Сохранить как набор…»: the build's values now, as a saved set of the caravan — admin's hand only. */
  saveAsSet(key) {
    if (!this.admin() || !this.editor || !this.holds(key)) return false;
    const read = this.setValues(key);
    return this.editor.open({ values: { ...read.values }, omitted: [...read.omitted], runner: this.engineOf(key) });
  }

  // ── the engine ID ───────────────────────────────────────────────────────────────────────────────────

  /** The picker opened or closed. Opened, it asks for the marks of the models once for the page (SettingsIdGrid.read). */
  togglePicker(doc = globalThis.document) {
    if (!this.holds(this.key)) return false;
    this.picking = !this.picking;
    this.dropTrial();
    if (this.picking) this.ids.read(() => this.paint(doc));
    this.paint(doc);
    return this.picking;
  }

  /** The picker's grid of engine IDs and the marks of the models it orders by (settings-id-grid.js, issue #720), made at its first use. */
  get ids() {
    this.idGrid ??= new SettingsIdGrid(this.fitsReader);
    return this.idGrid;
  }

  /** The picker's grid of the build the form holds: its filter and its words searched. */
  get grid() {
    return this.ids.grid(this.key);
  }

  /** The model the build's marks are of (issue #720): the folder of its model file in the library, as the controller keys them; "" for a
   *  build of no model file — it has no marks to draw or set, and that is no fault. */
  static fitModel(fields) {
    return new LibraryPath(CellSettings.modelFile(fields)).model();
  }

  /** The trial ends — cancelled, taken, the picker closed, the form filled again or let go: an answer on its way for it is let go. */
  dropTrial() {
    this.trial = "";
    this.trialBasis = null;
    this.basisSeq += 1;
  }

  /** An engine ID chosen in the picker: the one the build is on closes the picker; any other is tried first (`trial`) — an ID of the
   *  build's own engine as well, for it may lack commands the build's values have (the owner's mockup 3: E1 → E2, both llama.cpp): the
   *  tab says what changes, and «Взять» takes it. */
  pickId(number, doc = globalThis.document) {
    const catalog = this.catalogOfAliases();
    const row = catalog?.engineId(String(number));
    if (!this.holds(this.key) || !row?.engine || !SettingsIdGrid.offer(row).ok) return false;
    if (row.number === this.numberOf(this.key, catalog)) {
      this.picking = false;
      this.dropTrial();
    } else {
      this.trial = row.number;
      this.askBasis(row, doc);
    }
    this.paint(doc);
    return true;
  }

  /** What a save of the build on the tried engine ID `row` would keep it on, asked of the controller (`BuildLineSources.basis`, the save's
   *  own decision): the trial promises the line of the ID's commands only for "values", and neither promise while it does not know. Asked
   *  for the config and the values «Взять» would leave (note 18165): the form's config as its pick leaves it (`CellForm.readAs` — another
   *  runner's choice writes its own fields), and the values it keeps there (`onId`). A pick the form cannot say before it is not
   *  asked about: the trial says where to look after the choice. */
  askBasis(row, doc = globalThis.document) {
    const seq = ++this.basisSeq;
    this.trialBasis = null;
    const reading = this.reading(this.key);
    const config = reading ? this.form.readAs(row.engine) : this.configOf(this.key);
    if (!config) return false;
    const values = reading ? CellSettings.onId(reading, row).kept : null;
    const ask = this.basisAsk ?? BuildLineSources.basis;
    Promise.resolve().then(() => ask(config, row.number, values)).catch(() => null).then((basis) => {
      if (seq !== this.basisSeq) return;
      this.trialBasis = BuildLineSources.BASES.includes(basis) ? basis : null;
      this.paint(doc);
    });
    return true;
  }

  /** What engine ID `row` makes of the values the build keeps (reading `reading`): one reading for the trial's words, its asking and
   *  «Взять». `refused`: the values the ID does not take, each with its alias — the alias's template or the closed list of its command on
   *  the ID refuses it, as the controller's save would (`BuildValues::check`). `lost`: the values that write into the line now and have no
   *  command on the ID — they stay with their alias and leave the line (the mockup's «Значения сборки остаются при алиасах»). `kept`: the
   *  values the build keeps after «Взять», every one but the refused; null on an ID whose engine starts every build by its fields, and
   *  where the build keeps none — the form holds no values there. A value of an alias the page does not know stays as it is: the
   *  controller decides it. */
  static onId(reading, row) {
    const next = new BuildAliasValues(reading.catalog, row.number);
    const said = reading.kept || {};
    const known = BuildAliasValues.inOrder(reading.catalog, reading.catalog.aliases.filter((alias) => Object.hasOwn(said, alias.id)));
    const refused = known.filter((alias) => next.refusal(alias, said[alias.id])).map((alias) => ({ alias, value: said[alias.id] }));
    const lost = reading.rows.filter((one) => one.held && one.value !== undefined && !next.command(one.alias))
      .map((one) => ({ alias: one.alias, value: one.value }));
    const out = new Set(refused.map((one) => one.alias.id));
    const kept = row.fromCommands === true && reading.kept
      ? Object.fromEntries(Object.entries(reading.kept).filter(([id]) => !out.has(id))) : null;
    return { kept, refused, lost };
  }

  /** The engine ID taken: the form's runner follows its engine, and the build's values stay with their aliases (`onId`). */
  takeId(number, doc = globalThis.document) {
    const catalog = this.catalogOfAliases();
    const row = catalog?.engineId(String(number));
    if (!this.holds(this.key) || !row?.engine || !SettingsIdGrid.offer(row).ok) return false;
    const before = this.reading(this.key);
    this.writing = true;
    try {
      this.form.pick(row.number, row.engine);
    } finally {
      this.writing = false;
    }
    this.picking = false;
    this.dropTrial();
    this.putValues(before ? CellSettings.onId(before, row).kept : this.form.valuesNow(), doc);
    return true;
  }

  cancelTrial(doc = globalThis.document) {
    this.dropTrial();
    this.paint(doc);
    return true;
  }

  // ── the drawing ─────────────────────────────────────────────────────────────────────────────────────

  /** The engine ID row: the ID the build is on, the counts of its aliases, the way to /engines; the picker and its trial while open. */
  engineIdHtml(key, reading) {
    const k = escapeHtml(String(key));
    const H = CellSettings.HOOKS;
    const held = this.holds(key);
    const row = reading.values.row;
    // A build of no engine ID (a command of the operator's own) says a dash here: the rows below say why it has no values.
    const label = row ? `${new EngineIdLabel(row).html()} <span class="cws-eid-engine">${escapeHtml(this.engineWords(row))}</span>` : "—";
    // Set: the values the build keeps — the values the fields of a build on fields say are not its own yet.
    const set = reading.rows.filter((one) => one.held && one.value !== undefined).length;
    const counts = row ? t("bvCounts", { n: reading.rows.length, id: row.number, set, advised: reading.advice.count }) : "";
    return `<div class="cws-eid" data-cw-layer="engine-id"><span class="cws-eid-label">${escapeHtml(t("bvEngineId"))}</span>`
      + `<button type="button" class="cws-eid-pick" data-cell-settings-picker="${k}" data-t="${H.engineId}" data-t-id="${k}"`
      + ` data-t-state="${this.picking && held ? "open" : "closed"}"${held && (row || this.recovery) ? "" : " disabled"}>${label} <span aria-hidden="true">${CaravanIcon.html("down")}</span></button>`
      + `<span class="cws-eid-note">${escapeHtml(counts)}</span>`
      + (reading.met.id === null ? "" : SavedNow.html(key, "engine-id", SavedNow.words(reading.met.id)))
      + `<a class="cws-eid-link" href="/engines">${escapeHtml(t("bvEnginesPage"))} ${CaravanIcon.html("external")}</a></div>`
      // The trial first, under the row: what changes and its buttons stand in sight, not under the long list (the owner's mockup 3).
      + (held && this.trial ? this.trialHtml(key, reading) : "")
      + (held && this.picking ? this.ids.html(key, reading, { model: CellSettings.fitModel(reading.fields), host: String(this.form?.held?.hostId || ""),
                                                              trial: this.trial, editable: !!this.admin(), hook: H.pick, catalog: this.catalog.data?.engineCatalog }) : "");
  }

  /** The name of engine `engine` by the page's one rule for it (`EngineWords.label`: its package's name, a label the row still carries,
   *  the dictionary word of its `labelKey`, its id); the words of no engine for an ID of commands only. */
  static engineName(engine) {
    const runner = engine ? runnerRegistry().find((one) => one.id === engine) : null;
    return runner ? EngineWords.label(runner, pageLang, t, runner.label || "") : engine || t("bvIdNoEngineShort");
  }

  /** The engine, its version and the version's rule as an engine ID row says them («llama.cpp v1.1.0 · package version», the owner's
   *  mockup 3); an ID no version resolves for says so, as the /engines page does, with no rule to name (`version` is the ID's rule, an
   *  object, not words). */
  engineWords(row) {
    const engine = CellSettings.engineName(row.engine);
    if (!row.resolvedVersion) return `${engine} ${t("engineIdsNoVersion")}`;
    return `${engine} ${row.resolvedVersion} · ${t(row.version?.kind === "exact" ? "bvIdRuleExact" : "bvIdRulePackage")}`;
  }

  /** Whether a row says something «only those set and advised» keeps in sight: a value, a word its template refuses — Apply waits until
   *  it is fixed or cleared, so it is never put away —, or the model's advice. */
  static says(row) {
    return row.value !== undefined || row.refusal !== null || row.advice !== undefined;
  }

  /** The row of the tab the keyboard stands in, by its alias or its field; null when it stands in none. */
  static underCaret(doc = globalThis.document) {
    const row = doc?.activeElement?.closest?.("[data-cw-alias], .field[data-field]");
    return row?.dataset?.cwAlias ?? row?.dataset?.field ?? null;
  }

  /** Whether a row of build `key` stands in sight, and whether the search found it: the one rule of the rows, said by their markup
   *  (`aliasRow`) and by the filter over rows already drawn (`applyFilter`), so a list written again is never whole for a moment (#750). The
   *  search and «only those set and advised» are of the build the form holds. The filter leaves a row with a change not applied, and the
   *  row the keyboard stands in: a number erased for another to be typed does not go from under the caret. */
  sight(key, row, reading, at = CellSettings.underCaret()) {
    const held = this.holds(key);
    const q = held ? this.query.trim().toLowerCase() : "";
    const { alias } = row;
    const found = q !== "" && (reading.catalog.matches(alias, q) || BuildAliasValues.word(row.value).toLowerCase().includes(q));
    const kept = () => CellSettings.says(row) || at === alias.id || this.valuesDirty().includes(alias.id);
    return { found, shown: q !== "" ? found : !held || !this.onlySet || kept() };
  }

  /** A value as a row says it in words: a switch's on or off, any other value as it is. */
  static valueWords(value) {
    return typeof value === "boolean" ? t(value ? "bvOn" : "bvOff") : BuildAliasValues.word(value);
  }

  /** The trial's words by what a save on the tried ID would keep the build on (`trialBasis`, null: not known): the line of the ID's
   *  commands, and the values that leave it, are promised only for "values" (the owner's mockup 3); "fields" says the caravan builds the
   *  line from the build's fields still; not known says where to look after the choice — the line's block, by its name on the screen. */
  static TRIAL_WORDS = {
    values: { line: "bvTrialLine", lost: "bvTrialLost" },
    fields: { line: "bvTrialFields", lost: "bvTrialNoCommand" },
    unknown: { line: "bvTrialUnknown", lost: "bvTrialNoCommand" },
  };

  /** What taking the tried engine ID changes, said before it is taken: how the line is built after it (`TRIAL_WORDS`), each alias with a
   *  value and no command there named with its value, the values it does not take — «Взять» leaves them out of the build (`onId`) —, the
   *  advice it cannot place, and that a running build takes it at its next start. */
  trialHtml(key, reading) {
    const k = escapeHtml(String(key));
    const H = CellSettings.HOOKS;
    const row = reading.catalog.engineId(this.trial);
    if (!row) return "";
    const id = row.number;
    // The values the build keeps: a build on its fields keeps none, and the values its fields say are not its own to lose.
    const { lost, refused } = CellSettings.onId(reading, row);
    const next = new BuildAliasValues(reading.catalog, id);
    const model = CellSettings.modelOf(reading.fields);
    const advice = new ModelAdvicePlaces(usesLlamaConfig(row.engine) ? model?.advice : [], next);
    const line = (words, warn = false) => `<p${warn ? ' class="cws-trial-warn"' : ""}>${escapeHtml(words)}</p>`;
    const state = this.trialBasis ?? "unknown";
    const words = CellSettings.TRIAL_WORDS[state];
    return `<div class="cws-trial" data-t="${H.trial}" data-t-id="${k}" data-t-state="${state}" role="group">`
      + `<p class="cws-trial-head">${escapeHtml(t("bvTrialHead", { id }))}</p>`
      + line(t(words.line, { id, block: t("bvLineHead") }))
      + (lost.length ? line(t(words.lost, { n: lost.length, id }), true) + `<ul class="cws-trial-lost">`
        + lost.map((one) => `<li>${escapeHtml(`${one.alias.name} — ${CellSettings.valueWords(one.value)}`)}</li>`).join("") + `</ul>` : "")
      + (refused.length ? line(t("bvTrialRefused", { n: refused.length, id,
        aliases: refused.map((one) => `${one.alias.name} (${CellSettings.valueWords(one.value)})`).join(", ") }), true) : "")
      + advice.unplaced.map((one) => line(`${t("bvAdviceUnplaced")} ${this.unplacedWords(one, id)}`, true)).join("")
      + line(t("bvTrialRunning", { id }))
      + `<div class="cw-buttons"><button type="button" class="cw-btn primary" data-cell-settings-take="${escapeHtml(id)}" data-t="${H.take}"`
      + ` data-t-id="${k}:${escapeHtml(id)}">${escapeHtml(t("bvTrialTake", { id }))}</button>`
      + `<button type="button" class="cw-btn" data-cell-settings-trial-cancel="${k}">${escapeHtml(t("bvTrialCancel"))}</button></div></div>`;
  }

  /** The words of an advice not placed (ModelAdvicePlaces `said`). */
  unplacedWords(one, id) {
    return ModelAdvicePlaces.said(one, id);
  }

  /** One alias's row: its star, name and comment; its value typed by its template with what the template takes; its command and what
   *  that writes into the line; the model's advice. A row of a build that keeps no values takes no edit: it says the value its fields say
   *  (a draft's), or a dash. `sight`: whether it stands in sight and is found by the search. */
  aliasRow(key, row, reading, held, sight = this.sight(key, row, reading)) {
    const k = escapeHtml(String(key));
    const H = CellSettings.HOOKS;
    const { alias } = row;
    const id = escapeHtml(alias.id);
    const star = this.favorites?.star(alias.id, "data-cell-settings-star", this.admin(), `data-t="${H.star}" data-t-id="${k}:${id}"`) || "";
    // The word in the box: the value, a switch's "1" or "0" — or, for a value the template does not take, the word it says.
    const word = row.value === undefined ? String(row.refusal?.word ?? "") : typeof row.value === "boolean" ? (row.value ? "1" : "0") : CellSettings.valueWords(row.value);
    const met = reading.met?.values ?? {}, saved = Object.hasOwn(met, alias.id) ? SavedNow.html(key, alias.id, SavedNow.words(met[alias.id])) : "";
    const described = saved ? ` aria-describedby="${escapeHtml(SavedNow.id(alias.id))}"` : "";
    const attrs = `id="bv-${id}" data-cell-settings-value="${id}"${described}`;
    let control;
    if (!row.held || !held) {
      // In words: the value, a switch's on or off, «not set» — and a dash where the build keeps no values and its fields say none here.
      const said = row.state === "unheld" ? "—" : word === "" ? t("bvUnset") : CellSettings.valueWords(row.value === undefined ? word : row.value);
      control = `<span class="am-value">${escapeHtml(said)}</span>`;
    } else if (alias.template?.type === "boolean") {
      control = LaunchFields.segments({ label: alias.name, current: word,
        options: [{ value: "1", label: t("bvOn") }, { value: "0", label: t("bvOff") }, { value: "", label: t("bvUnset") }],
        attrs: (one) => `data-cell-settings-value="${id}" data-cell-settings-word="${escapeHtml(one)}"${described}` });
    } else if (ValueCombo.takes(alias)) control = ValueCombo.field(alias, row, word, attrs);
    else control = LaunchFields.input({ value: word, attrs, numeric: alias.template?.type === "number" });
    const under = ValueCombo.under(alias, word, row.held && held);   // the note of the value a switch, or a row said in words, has (a combo draws its own)
    const hint = row.refusal ? t(row.refusal.key, row.refusal) : AliasLineWords.hint(alias, row.command, reading.number);
    // Beside the field: the alias's command, then what it writes into the line now — an empty field shows its command too, and why the
    // line gets no flag.
    const command = AliasLineWords.command(row.command);
    const line = row.line.words ? `→ ${row.line.words.join(" ")}${row.line.note ? ` — ${t(row.line.note)}` : ""}`
      : row.line.as ? `→ ${t(row.line.as, row.line)}` : `→ ${t("bvNothing", { why: t(row.line.why) })}`;
    let advice = "";
    if (row.advice !== undefined) {
      const said = typeof row.advice === "boolean" ? t(row.advice ? "bvOn" : "bvOff") : String(row.advice);
      advice = String(row.advice) === BuildAliasValues.word(row.value)
        ? `<span class="bv-advice is-same">${CaravanIcon.html("done")} ${escapeHtml(t("bvAdvice", { v: said }))}</span>`
        : `<span class="bv-advice">${escapeHtml(t("bvAdvice", { v: said }))}`
          + (held && row.held ? ` · <button type="button" class="bv-advice-take" data-cell-settings-advice="${id}" data-t="${H.advice}"`
            + ` data-t-id="${k}:${id}">${escapeHtml(t("bvAdviceTake"))}</button>` : "") + `</span>`;
    }
    const comment = String(alias.comment || "").split("\n")[0];
    return `<div class="cwm bv-row${sight.shown ? "" : " cws-off"}${sight.found ? " cws-found" : ""}" data-cw-alias="${id}" data-t="${H.alias}" data-t-id="${k}:${id}" data-t-state="${row.state}">${star}`
      + `<div class="bv-name"><b title="${escapeHtml(alias.comment || "")}">${escapeHtml(alias.name)}</b>`
      + `<span class="bv-comment">${escapeHtml(comment)}</span></div>`
      + `<div class="bv-input">${control}${saved}${under}<span class="am-hint${row.refusal ? " warn" : ""}">${escapeHtml(hint)}</span></div>`
      + `<div class="bv-words">${command ? `<code class="bv-command">${escapeHtml(command)}</code>` : ""}`
      + `<code class="bv-result${row.line.words ? " is-words" : ""}">${escapeHtml(line)}</code>${advice}</div></div>`;
  }

  /** The rows by group, each group headed by its name and how many of its rows say a value; then the advice not placed, and the line about
   *  the set the build was launched from. Rows the search or the filter puts away are drawn away, and a group with none in sight with them. */
  valuesHtml(key) {
    const k = escapeHtml(String(key));
    const H = CellSettings.HOOKS;
    if (!this.aliases.data) {
      return this.aliasAsk
        ? `<p class="cw-empty">${escapeHtml(t("bvCatalogReading"))}</p>`
        : `<p class="cw-empty">${escapeHtml(t("bvCatalogUnread"))}</p><div class="cw-buttons"><button type="button" class="cw-btn"`
          + ` data-cell-settings-retry="${k}">${escapeHtml(t("cloudTryAgain"))}</button></div>`;
    }
    const reading = this.reading(key);
    if (!reading) return `<p class="cw-empty">${escapeHtml(t("bvCatalogUnread"))}</p>`;
    const held = this.holds(key);
    // The advice no command of the ID writes is named and never written — under the rows, and where the ID has no command at all too:
    // there every advice is one no alias places.
    const unplaced = reading.advice.unplaced.map((one) => `<p class="cws-note" data-t="${H.unplaced}" data-t-id="${k}" data-t-state="unknown">`
      + `${escapeHtml(t("bvAdviceUnplaced"))} ${escapeHtml(this.unplacedWords(one, reading.number))} `
      + `<a href="/params">${escapeHtml(t("bvAdviceGoParams"))} ${CaravanIcon.html("external")}</a></p>`).join("");
    if (!reading.rows.length) {
      return `<p class="cw-empty">${escapeHtml(reading.number ? t("bvNoAliases", { id: reading.number }) : t("bvNoIds", { engine: this.engineOf(key) || "—" }))}</p>`
        + unplaced + this.provenanceHtml(key);
    }
    const groups = [];
    for (const row of reading.rows) {
      const last = groups[groups.length - 1];
      if (last?.id === row.alias.group) last.rows.push(row);
      else groups.push({ id: row.alias.group, rows: [row] });
    }
    const starred = (rows) => this.favorites?.first(rows, (row) => row.alias.id) || rows;
    const sights = new Map(reading.rows.map((row) => [row, this.sight(key, row, reading)]));
    const html = groups.map((group) => `<div class="cws-group${group.rows.some((row) => sights.get(row).shown) ? "" : " cws-off"}" data-cw-group="${escapeHtml(group.id)}" data-t="${H.group}" data-t-id="${k}:${escapeHtml(group.id)}">`
      + `<p class="cws-group-head">${escapeHtml(reading.catalog.groupName(group.id))} <span class="cws-group-count">`
      + `${escapeHtml(t("bvGroupCount", { n: group.rows.filter((row) => row.held && row.value !== undefined).length, total: group.rows.length }))}</span></p>`
      + starred(group.rows).map((row) => this.aliasRow(key, row, reading, held, sights.get(row))).join("") + `</div>`).join("");
    return this.draftHtml(key, reading) + html + unplaced + this.provenanceHtml(key);
  }

  /** The note above the rows of a build that keeps no values (`draftState`): why it has none — its engine starts every build by its
   *  fields, or it is still on its fields —, while the form holds it the values its fields say with the reasons it stays there, and the
   *  way onto them; nothing for a build that keeps values. */
  draftHtml(key, reading) {
    const state = this.draftState(key, reading);
    if (state === "none") return "";
    const k = escapeHtml(String(key));
    const note = (words, warn = false) => `<p class="cws-note${warn ? " warn" : ""}">${escapeHtml(words)}</p>`;
    const why = this.draft.reasons.length
      ? note(t("bvDraftWhy")) + `<ul class="cws-draft-why">${this.draft.reasons.map((one) => `<li>${escapeHtml(one)}</li>`).join("")}</ul>`
      : "";
    const button = (attr, words, primary = false) => `<div class="cw-buttons"><button type="button" class="cw-btn${primary ? " primary" : ""}"`
      + ` ${attr}="${k}">${escapeHtml(words)}</button></div>`;
    const body = {
      engine: () => note(t("bvEngineFields", { engine: CellSettings.engineName(reading.engine) })),
      fields: () => note(t("bvOnFields")),
      asking: () => note(t("bvDraftAsking")),
      failed: () => note(t("bvDraftFailed", { error: this.draft.error || "—" }), true) + button("data-cell-settings-draft-retry", t("cloudTryAgain")),
      ready: () => note(t("bvDraftReady")) + (why || note(t("bvDraftSame"))) + button("data-cell-settings-draft-take", t("bvDraftTake"), true),
      taken: () => note(t("bvDraftTaken")) + why,
    }[state];
    return `<div class="cws-draft" data-t="${CellSettings.HOOKS.draft}" data-t-id="${k}" data-t-state="${state}">${body()}</div>`;
  }

  /** The line under the rows about the set the build was launched from (issue #205), in the three states of `provenance`. */
  provenanceHtml(key) {
    const said = CellSettings.provenance(this.cells.get(String(key))?.provenance, this.catalog.data?.sets, this.when(), this.catalogOfAliases());
    if (said.state === "gone") return "";
    const H = CellSettings.HOOKS.provenance;
    if (said.state === "absent") return `<p class="cws-note" data-t="${H}" data-t-state="absent">${escapeHtml(t("cwSetProvenance"))}</p>`;
    return `<p class="cws-note" data-t="${H}" data-t-state="named">`
      + `${escapeHtml(t("cwSetProvenanceFrom", { name: said.name, when: said.when }))}</p>`;
  }

  /** The row above the values — search and «only those set and advised» — while the form holds the build. */
  topHtml(key) {
    const k = escapeHtml(String(key));
    const H = CellSettings.HOOKS;
    const reading = this.reading(key);
    const rows = reading?.rows || [];
    const shown = rows.filter(CellSettings.says).length;
    return `<div class="cws-top" data-cw-layer="top"><input type="search" id="cws-query" class="cws-query"`
      + ` data-cell-settings-query="${k}" data-t="${H.query}" data-t-id="${k}" value="${escapeHtml(this.query)}"`
      + ` placeholder="${escapeHtml(t("cwSetSearch"))}" aria-label="${escapeHtml(t("cwSetSearch"))}"`
      + ` autocomplete="off" spellcheck="false">`
      + `<label class="cws-only"><input type="checkbox" id="cws-only" data-cell-settings-only="${k}" data-t="${H.only}"`
      + ` data-t-id="${k}"${this.onlySet ? " checked" : ""}> ${escapeHtml(t("bvOnly", { n: shown, total: rows.length }))}</label></div>`;
  }

  /** The buttons under the rows: «Править здесь» while the form holds another build; the way to a new alias on /params and «Сохранить
   *  как набор…» for an admin; and always the button of the second half — the one editor's, its state said rather than drawn away. While
   *  the second half stands, the buttons lead it (the owner's mockup 4): the way back to the values of the aliases, and the half shown. */
  actionsHtml(key) {
    const k = escapeHtml(String(key));
    const H = CellSettings.HOOKS;
    const held = this.holds(key);
    const open = this.fieldsOpen(key);
    const fields = this.reading(key)?.rows.length ?? 0;
    if (open) {
      return `<div class="cw-buttons cws-actions" data-cw-layer="actions">`
        + `<button type="button" class="cw-btn" data-cell-settings-fields="${k}" data-t="${H.fields}" data-t-id="${k}"`
        + ` aria-pressed="true" data-t-state="open">${CaravanIcon.html("back")} ${escapeHtml(t("bvFieldsClose", { n: fields }))}</button>`
        + `<span class="cw-btn is-pressed" aria-current="true">${t("bvFieldsNow", {}, true)}</span></div>`;
    }
    return `<div class="cw-buttons cws-actions" data-cw-layer="actions">`
      + (held ? ""
        : `<button type="button" class="cw-btn" data-cell-settings-open="${k}" data-t="${H.open}" data-t-id="${k}">`
          + `${escapeHtml(t("cwSetOpen"))}</button>`)
      + (held && this.admin() ? `<a class="cw-btn" href="/params" data-t="${H.add}" data-t-id="${k}">`
        + `${Icon.svg("plus")}<span>${escapeHtml(t("bvAddAlias"))}</span></a>` : "")
      + (held && this.editor && this.admin() ? `<button type="button" class="cw-btn" data-cell-settings-save-set="${k}"`
        + ` data-t="${H.saveSet}" data-t-id="${k}">${escapeHtml(t("launchSaveAs"))}</button>` : "")
      + `<button type="button" class="cw-btn" data-cell-settings-fields="${k}" data-t="${H.fields}" data-t-id="${k}"`
      + ` aria-pressed="${open}" data-t-state="${open ? "open" : "idle"}">`
      + `${open ? CaravanIcon.html("back") + " " + escapeHtml(t("bvFieldsClose", { n: fields })) : t("bvFieldsOpen", {}, true)}</button></div>`;
  }

  /** What the line block says while it has no words (`BuildLineSources.said`): asked, refused (`BuildLineSources.refusalWords`), built
   *  of nothing (no model yet), or not asked at all. */
  static lineGap(said) {
    if (said.state === "refused") return BuildLineSources.refusalWords(said);
    return t({ asking: "bvLineAsking", unavailable: "commandPreviewUnavailable" }[said.state] || "bvLineNone");
  }

  /** The line of the build the form holds, each word coloured by where it comes from, with the legend of the four sources. */
  lineHtml(key) {
    if (!this.holds(key)) return "";
    const k = escapeHtml(String(key));
    const said = this.line;
    const words = said.words.length
      ? said.words.map((one) => `<span class="bv-src-${one.kind}">${escapeHtml(one.word)}</span>`).join(" ")
      : escapeHtml(CellSettings.lineGap(said));
    const legend = Object.entries(BuildLineSources.WORDS).map(([kind, key]) => `<span class="bv-src-${kind}">${escapeHtml(t(key))}</span>`).join(" ");
    return `<div class="bv-line${said.state === "asking" ? " is-asking" : ""}" data-cw-layer="line" data-t="${CellSettings.HOOKS.line}"`
      + ` data-t-id="${k}" data-t-state="${said.state}">`
      + `<p class="bv-line-head">${escapeHtml(t("bvLineHead"))}</p><code class="bv-line-words">${words}</code>`
      + `<p class="bv-line-legend">${legend}</p></div>`;
  }

  /** The fields the second half shows alone for `reading` (#651 step 5, P5): the service fields of a build of an engine ID that names them
   *  (`serviceFields`, an ID whose builds start from values) — a field of its aliases, or one no start of it reads, is no setting of it.
   *  A build still on its fields there is shown them alone too (#651 step 5.4c, the remainder's R3): its values are the draft of the first
   *  half, and its way onto them is «Перевести сборку на эти значения», then «Применить». null for an ID whose builds start from their
   *  fields: the controller names no service fields there, and every field is a setting of the build. */
  static shownOnly(reading) {
    return reading?.values.serviceFields ?? null;
  }

  /** Whether the second half hides `field` for `reading`: every field but the service fields an engine ID names (`shownOnly`); none on an
   *  ID that names none. */
  static hides(reading, field) {
    const only = CellSettings.shownOnly(reading);
    return !!only && !only.has(field);
  }

  /** The fields of the roles the aliases of `reading`'s engine ID hold, by the registry row of its engine (BuildValueFields.carried, #651
   *  step 5.4c, R0: the role is the one link between a field and an alias): a word of such a field in a line of fields is an alias's.
   *  None while the tab reads no aliases. */
  static carried(reading) {
    if (!reading) return new Set();
    const runner = runnerRegistry().find((one) => one.id === reading.engine) || null;
    return new BuildValueFields(reading.catalog, reading.number, runner).carried;
  }

  /** What the second half does not show while it stands in this tab (`hides`), and the runner's tabs — the build picks an engine ID above,
   *  not an engine. A rule of the host, not a change to the editor: the editor moved home shows all of itself again. Nothing is hidden for
   *  a build on no engine ID (a command of its own): its tabs are its only way to an engine. A field of the editor says its name by
   *  `data-field`: a row of its groups, and a field of a runner's panel. */
  hideHtml(key, reading) {
    if (!reading?.number) return "";
    const host = `#${CellSettings.css(CellSettings.engineHost(key))}`;
    const only = CellSettings.shownOnly(reading);
    const rules = only ? [`${host} [data-field]${[...only].map((field) => `:not([data-field="${CellSettings.css(field)}"])`).join("")}`] : [];
    rules.push(`${host} .cell-kind-row`);
    return `<style data-cw-layer="hide">${rules.join(",")}{display:none}</style>`;
  }

  /** The line that leads the tab: the engine ID whose aliases the rows are, or — no ID, or the aliases unread — what the tab is. */
  leadHtml(number) {
    return `<p class="cw-lead">${escapeHtml(t(number ? "bvLead" : "cwSetLead", { id: number }))}</p>`;
  }

  /** The Settings tab of build `key`: the engine ID, the values by alias and the line, and under them the host that holds the second half
   *  while the tab does. "" only for a build whose settings may not be edited now. */
  html(key, { editable = false, engine = "", engineId = null, config = null, provenance = null, values = null } = {}) {
    if (!editable) return "";
    const k = String(key);
    // A redraw of the board brings the build's config with it; the tab's own re-draw (paint) does not and keeps what the board last said.
    // A Qwen4 build's stored config is listed without what the build neither reads nor refuses (#557).
    const runner = String(engine || this.cells.get(k)?.engine || "");
    const build = config && Qwen4Build.of(runnerRegistry().find((one) => one.id === runner), config.MODEL_FILE);
    this.cells.set(k, {
      engine: runner,
      engineId: config ? String(engineId || "") : (this.cells.get(k)?.engineId || ""),
      config: config ? (build ? build.kept(config) : config) : (this.cells.get(k)?.config || {}),
      provenance: config ? (provenance ?? null) : (this.cells.get(k)?.provenance ?? null),
      values: config ? (values && typeof values === "object" && !Array.isArray(values) ? values : null) : (this.cells.get(k)?.values ?? null),
    });
    this.ensureAliases();
    this.ensureDictionary();
    const ek = escapeHtml(k);
    const host = escapeHtml(CellSettings.engineHost(k));
    const reading = this.aliases.data ? this.reading(k) : null;
    const number = reading?.number || "";
    return `<section class="cw-sec cws" data-cell-settings-view="${ek}" data-t="${CellSettings.HOOKS.view}"`
      + ` data-t-id="${ek}" data-t-state="${this.holds(k) ? "open" : "idle"}" data-cws-half="${this.half(k)}">`
      + (reading ? this.engineIdHtml(k, reading) : "")
      + this.leadHtml(number)
      + (this.holds(k) ? this.topHtml(k) : "")
      + `<div class="cws-meanings" data-cw-layer="values">${this.valuesHtml(k)}</div>`
      + this.actionsHtml(k)
      + this.lineHtml(k)
      + this.hideHtml(k, reading)
      + `<div class="cws-engine" id="${host}" data-cw-layer="engine" data-t="${CellSettings.HOOKS.fieldsHost}"`
      + ` data-t-id="${ek}" data-t-state="${this.fieldsOpen(k) ? "open" : "idle"}"></div></section>`;
  }

  /** The names of what is not applied as the operator knows them: the engine ID picked, by its words and number (the engine it brings
   *  is said by it, not by RUNNER); the build put onto values; a value by its alias's name; a field by its own. */
  changedNames(key) {
    const catalog = this.catalogOfAliases();
    const picked = this.idChanged();
    const names = picked ? [`${t("bvEngineId")} ${this.edit.now.engineId}`.trim()] : [];
    if (this.ontoValues()) names.push(t("bvOntoValues"));
    else for (const id of this.valuesDirty()) names.push(catalog?.alias(id)?.name || id);
    for (const field of this.dirty()) {
      if (picked && field === "RUNNER") continue;
      if (!names.includes(field)) names.push(field);
    }
    if (this.edit.mine.cache) names.push(t("cacheModelsTitle"));
    return names;
  }

  /** The tab's foot of build `key` (settings-bar.js): what is not applied, Discard and Apply — `running`: the build keeps the settings it
   *  started with until it restarts, and the foot says so —; else what was saved here and waits for that restart (settings-run.js). */
  footHtml(key, { running = false } = {}) {
    const bar = this.holds(key) ? SettingsBar.html(key, this.changedNames(key), { running, busy: this.busy }) : "";
    return bar || SettingsBar.savedHtml(key, SettingsRun.line(key));
  }

  /** What somebody else saved of the build the form holds — another tab, an agent, this page's own train — comes into the tab (`told`), by the board's row as
   *  it stands now. Not while the question or the save of this tab's Apply is on its way, nor from a reading that set out before its answer. */
  catchUp(doc = globalThis.document) {
    if (this.busy || !this.holds(this.key) || !this.edit.record || SettingsRun.waits(this.key)) return false;
    const record = BuildEdit.recorded(boardCell(this.key));
    return !!record && this.told(record, doc);
  }

  /** A reading of the board landed, drawn or held back (topology-render.js): what is saved now, and another process, whose foot has no line. */
  followBoard(doc = globalThis.document) {
    SettingsRun.follow();
    this.catchUp(doc);
    const slot = doc?.querySelector?.("[data-cell-window-foot]");
    if (slot) SettingsBar.follow(doc, slot, this.footHtml(slot.dataset.cellWindowFoot, { running: slot.dataset.running === "1" }));
  }

  /** Redraw the values and their pending changes without replacing chat or log content — and never the host of the editor. */
  paintAll(doc, key = this.key) {
    this.paint(doc, key);
    this.paintFoot(doc, key);
  }

  paint(doc, key = this.key) {
    if (!key) return;
    const view = doc?.querySelector?.(`[data-cell-settings-view="${CellSettings.css(key)}"]`);
    if (!view) return;
    const held = this.holds(key);
    if (view.dataset.tState !== (held ? "open" : "idle") || !view.querySelector('[data-cw-layer="engine-id"]') !== !this.aliases.data) {
      // Idle and open differ by more than the rows; the section as a whole is drawn again only across that line, and an editor standing
      // in the old host has already been moved out of it by the hand that changed the state.
      CellSettings.keepFocus(doc, () => { view.outerHTML = this.html(key, { editable: true, engine: this.engineOf(key) }); });
      return;
    }
    const reading = this.aliases.data ? this.reading(key) : null;
    CellSettings.keepFocus(doc, () => {
      const swap = (layer, html) => {
        const el = view.querySelector(`[data-cw-layer="${layer}"]`);
        if (el) el.outerHTML = html;
        return !!el;
      };
      const eid = view.querySelector('[data-cw-layer="engine-id"]');
      if (eid && reading) {
        // The engine ID row is the row and, while open, the picker and the trial after it: all of it is drawn again.
        while (eid.nextElementSibling && !eid.nextElementSibling.matches?.(".cw-lead")) eid.nextElementSibling.remove();
        eid.outerHTML = this.engineIdHtml(key, reading);
      }
      // The lead names the engine ID: a pick changes it.
      const lead = view.querySelector(".cw-lead");
      if (lead) lead.outerHTML = this.leadHtml(reading?.number || "");
      const top = view.querySelector('[data-cw-layer="top"]');
      if (held && !top) view.querySelector('[data-cw-layer="values"]').insertAdjacentHTML("beforebegin", this.topHtml(key));
      else if (top && held) top.outerHTML = this.topHtml(key);
      else if (top) top.remove();
      const layer = view.querySelector('[data-cw-layer="values"]');
      if (layer) layer.innerHTML = this.valuesHtml(key);
      swap("actions", this.actionsHtml(key));
      if (!swap("line", this.lineHtml(key)) && held) view.querySelector('[data-cw-layer="actions"]')?.insertAdjacentHTML("afterend", this.lineHtml(key));
      const hide = this.hideHtml(key, reading);
      if (!swap("hide", hide) && hide) view.querySelector('[data-cw-layer="engine"]')?.insertAdjacentHTML("beforebegin", hide);
    });
    const host = view.querySelector('[data-cw-layer="engine"]');
    if (host) host.dataset.tState = this.fieldsOpen(key) ? "open" : "idle";
    view.dataset.cwsHalf = this.half(key);
    this.applyFilter(doc, key);
  }

  /** Search and «only those set and advised» over the rows (`sight`), «only those set» over the fields of the second half, without
   *  redrawing either: rows that miss are put away (`cws-off`), rows the search found are marked (`cws-found`). A group whose rows are all
   *  away goes with them. */
  applyFilter(doc = globalThis.document, key = this.key) {
    if (!key) return false;
    const view = doc?.querySelector?.(`[data-cell-settings-view="${CellSettings.css(key)}"]`);
    if (!view) return false;
    const reading = this.aliases.data ? this.reading(key) : null;
    const at = CellSettings.underCaret(doc);
    for (const el of view.querySelectorAll("[data-cw-alias]")) {
      const row = reading?.rows.find((one) => one.alias.id === el.dataset.cwAlias);
      if (!row) continue;
      const { shown, found } = this.sight(key, row, reading, at);
      el.classList.toggle("cws-off", !shown);
      el.classList.toggle("cws-found", found);
    }
    for (const group of view.querySelectorAll("[data-cw-group]")) {
      group.classList.toggle("cws-off", ![...group.querySelectorAll("[data-cw-alias]")].some((el) => !el.classList.contains("cws-off")));
    }
    // The second half stands alone in the tab, without the search box: «only set» alone puts its fields away, the field of the build's own
    // words never (it is where they are typed); a group of the editor whose fields are all away goes with them, and the half says how
    // many fields are away and shows them at a press — none is put away without a word.
    const hidden = (field) => CellSettings.hides(reading, field);
    const dirty = new Set(this.dirty());
    let away = 0;
    for (const row of view.querySelectorAll(".field[data-field]")) {
      const field = row.dataset.field;
      const shown = field === BuildLineSources.OWN || !this.onlySet || String(this.edit.now.config[field] ?? "") !== "" || dirty.has(field) || field === at;
      row.classList.toggle("cws-off", !shown);
      row.classList.toggle("cws-found", false);
      if (!shown && !hidden(field) && CellSettings.shownPart(row)) away++;
    }
    for (const group of view.querySelectorAll("#cellEditor .advanced-group")) {
      const fields = [...group.querySelectorAll(".field[data-field]")];
      group.classList.toggle("cws-off", !fields.some((el) => !el.classList.contains("cws-off") && !hidden(el.dataset.field)));
    }
    SavedNow.under(view.querySelector("#cellEditor"), key, reading?.met.fields ?? {});
    const more = view.querySelector("[data-cws-more]");
    if (more) {
      more.hidden = away === 0;
      const words = more.querySelector?.("[data-cws-more-words]");
      if (words) words.textContent = t("bvFieldsMore", { n: away });
    }
    return true;
  }

  /** Whether a field row of the editor stands in a part its runner shows: not inside a panel put away (by the attribute hidden, or by the
   *  display none the runner's switch writes on it). */
  static shownPart(row) {
    return !row.closest?.('[hidden], [style*="display: none"], [style*="display:none"]');
  }

  /** «Показать все» of the second half: «only set» let go — the fields it put away stand again, here and in the first half's box. */
  showAllFields(doc = globalThis.document) {
    if (!this.holds(this.key)) return false;
    this.onlySet = false;
    this.paint(doc);
    return true;
  }

  /** The tab's foot, redrawn. */
  paintFoot(doc, key = this.key) {
    if (!key) return;
    const slot = doc?.querySelector?.(`[data-cell-window-foot="${CellSettings.css(key)}"]`);
    if (slot) SettingsBar.paint(doc, slot, this.footHtml(key, { running: slot.dataset?.running === "1" }));
  }

  /** The line asked of the controller again, a moment after the last edit; the answer drawn when it is still the latest. While it is
   *  asked the line says so at once, the words it had kept until the answer replaces them. */
  askLine(doc = globalThis.document) {
    if (!this.holds(this.key) || !this.form?.held?.hostId) return false;
    const key = this.key;
    const seq = ++this.lineSeq;
    this.line = { state: "asking", words: this.line.words };
    this.drawLine(doc, key);
    clearTimeout(this.lineTimer);
    this.lineTimer = setTimeout(async () => {
      const reading = this.aliases.data ? this.reading(key) : null;
      // The line of what Apply saves: the record with the change over it, or the form of a build that is saved whole.
      const { config, engineId, values } = this.edit.record ? this.edit.over() : BuildEdit.readBy(this.form);
      const reply = await (this.lineAsk ?? BuildLineSources.ask)(config, this.form.held.hostId, engineId, values);
      if (seq !== this.lineSeq || key !== this.key) return;
      this.line = BuildLineSources.said(reply, CellSettings.carried(reading), reading?.values.row?.reservedFlags || []);
      this.drawLine(doc, key);
    }, CellSettings.LINE_WAIT);
    return true;
  }

  drawLine(doc, key) {
    const view = doc?.querySelector?.(`[data-cell-settings-view="${CellSettings.css(key)}"]`);
    const el = view?.querySelector('[data-cw-layer="line"]');
    if (el) el.outerHTML = this.lineHtml(key);
  }

  get favorites() { return this.catalog.favorites; }

  /** The reader of `GET /api/aliases`: the one handed in, otherwise the page's one (the build's engine step reads it too), taken at its
   *  first use. */
  get aliases() {
    this.aliasReader ??= AliasCatalogReader.PAGE;
    return this.aliasReader;
  }

  async star(id, doc = globalThis.document) {
    if (!this.admin() || !this.favorites) return false;
    try {
      const starred = await this.favorites.toggle(id);
      this.paintViews(doc);
      return starred;
    } catch (error) { toast(error.message); return false; }
  }

  // ── the readers ─────────────────────────────────────────────────────────────────────────────────────

  /** The aliases, read once for the page and drawn again when they arrive: without them the tab has no rows to say the build in, and
   *  the silence is said (bvCatalogReading / bvCatalogUnread), never a blank. */
  ensureAliases(doc = globalThis.document, fresh = false) {
    if (this.aliases.data && !fresh) return Promise.resolve(this.aliases.data);
    if (!this.aliasAsk) {
      this.aliasAsk = this.aliases.read(fresh).then((data) => {
        this.aliasAsk = null;
        this.paintViews(doc);
        this.askDraft(doc);
        return data;
      }, () => {
        this.aliasAsk = null;
        this.paintViews(doc);
        return null;
      });
    }
    return this.aliasAsk;
  }

  /** The launch sets and the stars (launch-catalog.js), read once for the page: the provenance line and «Сохранить как набор…» read them. */
  ensureDictionary(doc = globalThis.document, fresh = false) {
    if (this.catalog.data && !fresh) return Promise.resolve(this.catalog.data);
    if (!this.dictAsk) {
      this.dictAsk = this.catalog.read(fresh).then((data) => {
        this.dictAsk = null;
        this.paintViews(doc);
        return data;
      }, () => {
        this.dictAsk = null;
        this.paintViews(doc);
        return null;
      });
    }
    return this.dictAsk;
  }

  paintViews(doc = globalThis.document) {
    if (!doc?.querySelectorAll) return;
    for (const view of doc.querySelectorAll("[data-cell-settings-view]")) this.paint(doc, view.dataset.cellSettingsView);
  }

  // ── the page ────────────────────────────────────────────────────────────────────────────────────────

  /// The launch reader of this surface: the one handed in (`bind`, or a test's fake), otherwise the page's one reader (`launch-catalog.js`),
  /// asked for at the moment a row is drawn and not while the module graph is still evaluating.
  get catalog() {
    return this.given ?? LAUNCH_CATALOG;
  }

  /** Once (the lanes are repainted wholesale): the buttons of the tab, its search and filter, the rows' controls, the picker, the stars,
   *  Discard and Apply; the form's own edits (the map, the fields standing in the tab), its filling and saving, and where its editor was
   *  moved. The question about edits let go before a filling is this tab's own (`leave`). */
  bind(doc = globalThis.document, { form = null, confirm = null, write = null, admin = null, catalog = null, aliases = null } = {}) {
    if (this.bound || !doc) return;
    this.bound = true;
    this.form = form;
    if (confirm) this.confirm = confirm;
    if (admin) this.admin = admin;
    if (catalog) this.given = catalog;
    if (aliases) this.aliasReader = aliases;
    if (write) {
      this.editor = new LaunchSetEditor({
        doc,
        catalog: () => this.catalogOfAliases(),
        write,
        reload: () => this.catalog.read(true),
        admin: this.admin,
        favorites: () => this.favorites,
        onFavorite: () => this.paintViews(doc),
      });
    }
    doc.addEventListener("click", (e) => this.onClick(e, doc));
    SettingsBar.bind(doc);
    ValueCombo.bind(doc);   // the list of a value (#692): its keys, its presses, its outside click
    doc.addEventListener("input", (e) => this.onInput(e, doc));
    doc.addEventListener("change", (e) => this.onChange(e, doc));
    if (!form) return;
    form.on?.("filled", () => this.refill(doc));
    form.on?.("saved", (sent, id) => this.settle(doc, sent, id));
    form.on?.("moved", () => this.paintAll(doc));
    form.on?.("answered", () => this.busy && SettingsBar.answered(doc));
    for (const kind of ["input", "change"]) form.element?.()?.addEventListener?.(kind, () => this.sync(doc));
  }

  onClick(e, doc = globalThis.document) {
    const target = e.target;
    const star = target?.closest?.("[data-cell-settings-star]");
    if (star) {
      const key = star.closest("[data-cell-settings-view]")?.dataset.cellSettingsView;
      return this.cells.has(key) ? this.star(star.dataset.cellSettingsStar, doc) : null;
    }
    const apply = target?.closest?.("[data-cell-window-apply]");
    if (apply) return apply.dataset.cellWindowApply === this.key ? this.apply(doc) : null;
    const discard = target?.closest?.("[data-cell-window-discard]");
    if (discard) return discard.dataset.cellWindowDiscard === this.key ? this.discard() : null;
    const open = target?.closest?.("[data-cell-settings-open]");
    if (open) return this.open(open.dataset.cellSettingsOpen, doc);
    const fields = target?.closest?.("[data-cell-settings-fields]");
    if (fields) return this.fields(fields.dataset.cellSettingsFields, doc);
    const saveSet = target?.closest?.("[data-cell-settings-save-set]");
    if (saveSet) return this.saveAsSet(saveSet.dataset.cellSettingsSaveSet);
    const retry = target?.closest?.("[data-cell-settings-retry]");
    if (retry) return this.ensureAliases(doc, true);
    const all = target?.closest?.("[data-cell-settings-all]");
    if (all && this.mine(all)) return this.showAllFields(doc);
    const picker = target?.closest?.("[data-cell-settings-picker]");
    if (picker && this.mine(picker)) return this.togglePicker(doc);
    // The picker's grid (issue #720): a filter or «Show all» draws it again; a star sets the model's mark or takes it off, and picks nothing.
    if (this.mine(target) && this.grid.clicked(target)) { this.paint(doc); return true; }
    const fit = target?.closest?.("[data-fit-set]");
    if (fit && this.mine(fit) && this.grid.boxOf(fit)) return this.grid.star(fit, this.ids.fits, { editable: !!this.admin(), draw: () => this.paint(doc) });
    const pick = target?.closest?.("[data-cell-settings-pick]");
    if (pick && this.mine(pick)) return this.pickId(pick.dataset.cellSettingsPick, doc);
    const take = target?.closest?.("[data-cell-settings-take]");
    if (take && this.mine(take)) return this.takeId(take.dataset.cellSettingsTake, doc);
    const cancel = target?.closest?.("[data-cell-settings-trial-cancel]");
    if (cancel && this.mine(cancel)) return this.cancelTrial(doc);
    const advice = target?.closest?.("[data-cell-settings-advice]");
    if (advice && this.mine(advice)) return this.takeAdvice(advice.dataset.cellSettingsAdvice, doc);
    const draftTake = target?.closest?.("[data-cell-settings-draft-take]");
    if (draftTake && this.mine(draftTake)) return this.takeDraft(doc);
    const draftRetry = target?.closest?.("[data-cell-settings-draft-retry]");
    if (draftRetry && this.mine(draftRetry)) return this.askDraft(doc, true);
    const word = target?.closest?.("[data-cell-settings-word]");
    if (word && this.mine(word)) return this.setValue(word.dataset.cellSettingsValue, word.dataset.cellSettingsWord, doc);
    // The Settings node of a saved build whose settings are edited in its block (its shell says so, `data-cell-edits`): the form is filled
    // for it now, not at a second click — unless that would let edits of another build go; its Open button asks then.
    const node = target?.closest?.('[data-build-step="params"]');
    const block = node?.closest?.("[data-cell-details-live]");
    if (!block?.hasAttribute?.("data-cell-edits")) return null;
    const cellId = String(block.dataset.cellId || "");
    if (cellId !== this.key && this.holds(this.key) && this.pending()) return null;
    return this.open(cellId, doc);
  }

  /** True for a part of the tab of the build the form holds: an editor left from another build writes nothing. */
  mine(el) {
    return !!this.key && el?.closest?.("[data-cell-settings-view]")?.dataset?.cellSettingsView === this.key && this.holds(this.key);
  }

  onInput(e, doc = globalThis.document) {
    // A word typed into the picker's search filters its cards in place (EngineIdGrid.typed): the search keeps its caret.
    if (this.mine(e.target) && this.grid.typed(e.target)) return this.grid.query;
    const query = e.target?.closest?.("[data-cell-settings-query]");
    if (query && this.mine(query)) {
      this.query = query.value;
      this.applyFilter(doc);
      return this.query;
    }
    const value = e.target?.closest?.("[data-cell-settings-value]");
    if (value && this.mine(value) && value.tagName === "INPUT") return this.setValue(value.dataset.cellSettingsValue, value.value, doc);
    return null;
  }

  onChange(e, doc = globalThis.document) {
    const only = e.target?.closest?.("[data-cell-settings-only]");
    if (only && this.mine(only)) {
      this.onlySet = !!only.checked;
      this.applyFilter(doc);
      return this.onlySet;
    }
    return null;
  }

  /** After the board was drawn again (topology-render.js), the editor stands where its host says (`CellForm.mount` stays the only hand
   *  that places it); the drawing gives the keyboard back to the field that had it (launch-path.js LaunchKeys). */
  mounted() {
    return !!this.form && this.fieldsOpen(this.key) && this.form.mount(CellSettings.engineHost(this.key));
  }
}

export const CELL_SETTINGS = new CellSettings();
