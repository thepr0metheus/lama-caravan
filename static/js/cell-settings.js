// The Settings tab of a build's block: what the build runs with, said by alias (#650 step 4, the owner's mockups of 2026-12-12; before
// it issue #197, «алиасы — главные, полная форма по кнопке»). A build picks an engine ID, not an engine, and its settings are the aliases with
// a command on that ID. Since issue #752 they stand as one table, a setting a row, over the launch command: how the step is drawn is
// cell-settings-step.js. The service fields, the build's own fields and its own words are the second half: the one `#cellEditor` node placed here by its
// button (`CellForm.mount`, #196), less the fields the aliases already show.
//
// A build keeps its values by alias ID, and the tab edits those (#651 step 5, the coordinator's variant 1: the form works only on values):
// the form holds them (remote-cells.js CellForm), Apply saves them as they are with the fields and the engine ID, and no field of an alias
// is read or written here. A build of an engine that starts from alias commands, still on its fields, keeps none: the tab says so, shows
// the values its fields say as the controller's move would make them (build-values.js BuildDraft) with the reasons it stays, and puts the
// build onto them only at the operator's word. The rules of a value — the template's check, an engine ID's aliases, the advice by flag — are in
// build-values.js, one job a class. Kept here is the state of this surface: which build the form is filled with, and what its fields and values said when
// it was filled; how the person has each build's table open; the picker of engine IDs and its trial; and, while the form holds the build, the editor's
// node standing in the tab.
import { toast, escapeHtml } from "./utils.js";
import { lang as pageLang, t } from "./i18n.js";
import { AliasCatalog } from "./alias-catalog.js";
import { AliasRoles } from "./alias-roles.js";
import { BuildEdit } from "./build-edit.js";
import { AliasCatalogReader, AliasLineWords, BuildAliasValues, BuildDraft, BuildLineSources, BuildValueFields, ModelAdvicePlaces } from "./build-values.js";
import { Qwen4Build } from "./cell-config.js";
import { CellDetails } from "./cell-details.js";
import { CellLines } from "./cell-lines.js";
import { CellSettingsStep } from "./cell-settings-step.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineWords } from "./engine-words.js";
import { modelsByPath } from "./form.js";
import { LAUNCH_CATALOG } from "./launch-catalog.js";
import { LaunchSetEditor } from "./launch-set-editor.js";
import { LaunchSetNames } from "./launch-set-names.js";
import { LastStop } from "./last-stop.js";
import { LibraryPath } from "./library-path.js";
import { runnerRegistry, usesLlamaConfig } from "./llama-edit.js";
import { MachineBuild } from "./machine-build.js";
import { ModelCode } from "./model-code.js";
import { FitPicker } from "./model-fits.js";
import { LaunchThreads } from "./placement.js";
import { boardCell } from "./remote-cells.js";
import { SavedNow } from "./saved-now.js";
import { SettingsBar } from "./settings-bar.js";
import { SETTINGS_HANDS } from "./settings-hands.js";
import { SettingsIdGrid } from "./settings-id-grid.js";
import { SettingRow } from "./settings-model.js";
import { SettingsPaint } from "./settings-paint.js";
import { SettingsRun } from "./settings-run.js";
import { SettingNumber } from "./settings-scale.js";
import { SettingsView } from "./settings-view.js";
import { state } from "./state.js";
import { ValueCombo } from "./value-combo.js";
export class CellSettings {
  /** The data-t names of the tab (docs/testability.md); data-t-id = the build's key (its id); a row's, a star's and an advice's add
   *  ":<alias ID>", an engine ID's ":<number>". The view says idle (the form holds another build, or none) or open; a row says set,
   *  changed, empty, refused (the build's value is one its alias does not take), draft (a value the fields of a build on fields say, not
   *  yet the build's) or unheld (the build keeps no value for it: it starts by its fields); the picker says closed or open, an engine ID
   *  in it current, offered or refused (its engine is not in the registry) — the grid of engine IDs it is (issue #720) keeps the hooks of
   *  engine-id-grid.js —; the line says asking, ready or none; `shut` says the key of the words why nothing may be changed, `code` what the model's own code
   *  asks for: needs, trusted or unknown. The note of a build that
   *  keeps no values (`draft`) says fields (idle: it starts by its fields), asking, ready, taken or failed (the values its fields say, asked of the
   *  controller, shown, put in the form's hands, or not read), or engine (its engine starts every build by its fields). The fields' button and its host say
   *  idle or open — whether the engine editor stands in this tab. The provenance line says absent (the config keeps no mark of a set) or
   *  named (it keeps one, and the set resolves); a mark whose set is gone draws no line at all (issue #205). */
  static HOOKS = {
    view: "cell-settings", open: "cell-settings-open", query: "cell-settings-query", tab: "cell-settings-tab", shut: "cell-settings-shut", details: "cell-settings-details",
    star: "cell-settings-star", alias: "cell-settings-alias", group: "cell-settings-group", advice: "cell-settings-advice", unplaced: "cell-settings-unplaced",
    engineId: "cell-settings-engine-id", pick: "cell-settings-pick", trial: "cell-settings-trial", take: "cell-settings-take",
    line: "cell-settings-line", fields: "cell-settings-fields", fieldsHost: "cell-settings-fields-host",
    add: "cell-settings-add", saveSet: "cell-settings-save-set", provenance: "cell-settings-provenance", draft: "cell-settings-draft",
    code: "cell-settings-code", trust: "cell-settings-trust",
  };
  /** The note of a build that keeps no values, while the form holds none for it (`draft`). */
  static NO_DRAFT = Object.freeze({ state: "none", values: null, reasons: [], error: "" });
  /** Where the engine editor stands while the tab of a build holds it: one host per build key. The home is the markup's own place for
   *  the node (`#cellEditorHome`), hidden between mounts — no screen shows it there (issue #195). */
  static ENGINE = "cws-engine-";
  static HOME = "cellEditorHome";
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

  constructor({ catalog = null, aliases = null, admin = () => false, line = undefined, basis = null, draft = null, fits = null } = {}) {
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
    // What the board drew per build, while its tab stands: {shut, engine, engineId, config, provenance, values, details} — the tab's idle reading,
    // before the form holds it. `shut` is the key of the words why its settings may not be changed now, "" where they may. `provenance` is the mark of
    // the last set the build was launched from (issue #205): null when none is kept. `values` the build's values by alias ID (`slotValues`): null for a
    // build that keeps none. `details` the rows of «Build details» (server-detail.js).
    this.cells = new Map();
    // How the person has the table of each build open (settings-view.js), by its key.
    this.views = new Map();
    // Whether the second half shows the fields nobody set, and where the table was scrolled when it gave its place to that half.
    this.allFields = false;
    this.left = 0;
    // The build the form is filled with for its tab, and what the person changed of it (`edit`).
    this.key = "";
    this.change = null;
    this.recovery = null;
    // `busy`: the question of «Apply», or its save, is on its way; `saving`: the save is.
    this.busy = false;
    this.saving = false;
    this.writing = false;
    this.bound = false;
    // The picker of engine IDs: open or not, and the ID tried before it is taken ("" none).
    this.picking = false;
    this.trial = "";
    // What a save on the tried ID would keep the build on, as the controller said it (`askBasis`): "values", "fields", or null while it is
    // not known — asked, or the asking failed —; and the count of askings, so the answer of a trial that ended is let go.
    this.trialBasis = null;
    this.basisSeq = 0;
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

  /** What is not applied: the fields the person changed; the build put onto values from its fields; an engine ID picked; and anything of these, a value, or
   *  the switch of the copy on the machine's disk. */
  dirty() { return this.edit.mine.fields; }
  ontoValues() { return this.holds(this.key) && this.edit.onto; }
  /** The values a change is held against: the ones the form was filled with; of a build put onto values, the ones its fields said. */
  get from() { return this.ontoValues() ? this.draft.values : this.edit.base.values; }
  idChanged() { return this.holds(this.key) && this.edit.mine.id; }
  pending() { return this.holds(this.key) && this.edit.pending; }

  /** How the table of build `key` is open. */
  viewOf(key) {
    const k = String(key);
    if (!this.views.has(k)) this.views.set(k, new SettingsView());
    return this.views.get(k);
  }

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

  /** The reading the tab draws now: the config, the engine ID and its aliases, the values the build keeps for them, the model's advice placed by flag, the
   *  launch command, and each alias's row (settings-model.js SettingRow). A build that keeps no values has its rows unheld — or, while the form holds
   *  it, the values its fields say (`draft`), shown and not yet its own. One reading per drawing: the rows and the counts all take it from here. */
  reading(key) {
    const k = String(key);
    const catalog = this.catalogOfAliases();
    if (!catalog) return null;
    const fields = this.configOf(k);
    const number = this.numberOf(k, catalog);
    const values = new BuildAliasValues(catalog, number);
    const kept = this.valuesOf(k), ours = this.holds(k);
    // The first edit supplies the values. Opening a waiting record must never turn absence into a saved empty object.
    const held = kept !== null || !!(ours && this.recovery && values.fromCommands && number);
    const draft = !held && ours && this.draft.state === "ready" ? this.draft.values : null;
    const read = values.values(kept ?? draft);
    const { from } = this, changed = new Set(ours && held ? BuildEdit.changed(from, kept) : []);
    const model = CellSettings.modelOf(fields), engine = values.row?.engine || "", llama = usesLlamaConfig(engine);
    const advice = new ModelAdvicePlaces(llama ? model?.advice : [], values);
    const caravan = { window: Number(model?.ggufMeta?.contextLength || 0), threads: String(fields[LaunchThreads.PLACE] || ""), llama };
    const said = this.lines.said(k, CellSettings.owners(catalog, number, engine), values.row?.reservedFlags || []);
    const met = ours ? this.edit.met : { fields: {}, values: {}, id: null };
    const editable = held && ours && !this.cells.get(k)?.shut;
    const rows = values.aliases.map((alias) => {
      const { id } = alias, value = read.values[id], refusal = read.refused[id] || null, is = value !== undefined || refusal !== null;
      return new SettingRow({ alias, command: values.command(alias), value, refusal, editable, advice: advice.of(id),
        auto: held || draft ? AliasLineWords.auto(alias, caravan) : null, base: from?.[id], changed: changed.has(id),
        met: Object.hasOwn(met.values, id) ? met.values[id] : undefined, line: CellLines.of(said, id),
        state: !held ? (is ? "draft" : "unheld") : refusal ? "refused" : changed.has(id) ? "changed" : is ? "set" : "empty" });
    });
    return { catalog, number, values, kept, held, read, rows, advice, fields, engine, said, met, window: caravan.window || Number(boardCell(k)?.ctxTrained || 0) };
  }

  /** The launch commands of the builds, as the controller builds them (cell-lines.js); made at the first use, for this module stands in the import cycle. */
  get lines() { return this._lines ??= new CellLines({ ask: this.lineAsk }); }

  /** The launch command of build `key`, as far as it is known. */
  lineOf(key, reading) { return reading?.said ?? this.lines.said(String(key)); }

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
    const was = this.key;
    // Selecting another build can detach the old host with the editor inside it. Fill and its synchronous readback look up fields by
    // document id, so the node must be back in the document before either runs.
    const previousHost = this.fieldsOpen(was) && CellSettings.engineHost(was);
    if (previousHost && !this.form.mount(CellSettings.HOME)) return false;
    // The key first: the filling is heard back at once as "filled" (refill), which reads the form for the build held.
    this.key = k;
    this.viewOf(k).again();
    this.allFields = false;
    this.picking = false;
    this.dropTrial();
    if (!this.form.fill(k)) {
      this.key = was;
      if (previousHost) this.form.mount(previousHost);
      return false;
    }
    return this.holds(k);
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
    if (this.recovery) {
      this.viewOf(this.key).tab = "all";
      this.allFields = true;
    }
  }

  /** The form was filled — by this tab or by another hand: for the build held, what it says is the new start. A build that keeps no
   *  values while its engine ID starts from them has what its fields say asked (`askDraft`). */
  refill(doc = globalThis.document) {
    if (!this.key || this.writing) return;   // what this tab writes itself is no new start (`told`)
    this.takeBase();
    this.dropDraft();
    this.paintAll(doc);
    this.askDraft(doc);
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
   *  drawn once, the search, the tab, the picker and the caret as they were. `own`: the record is of this tab's Apply. False where nothing differs. */
  told(saved, doc = globalThis.document, { own = false } = {}) {
    const { edit } = this, engine = this.catalogOfAliases()?.engineId(saved.engineId)?.engine;
    if (!own && !BuildEdit.any(BuildEdit.between(edit.record, saved))) return false;
    let came = false;
    this.writing = true;
    try {
      came = edit.tell(this.form, this.key, saved, { own, engine });
    } finally {
      this.writing = false;
    }
    if (own && !came) return true;
    if (!own) SettingsRun.filled(this.key, edit.base);
    if (edit.now.values === null) this.dropDraft();
    this.paintAll(doc);
    this.askDraft(doc);
    return true;
  }

  /** May the form be filled for build `key` now? The edits here not applied would go: not without the operator's word. */
  async leave(key, doc = globalThis.document) {
    if (!this.holds(this.key) || !this.pending()) return true;
    const cell = CellDetails.titleIn(doc, this.key) || this.key;
    return !!(await this.confirm(t("cwDirtyLeave", { cell }), { danger: false, from: doc?.activeElement }));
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

  /** One row's edit, as its control says it: a word typed or chosen, or a switch's "1", "0" or "" (no value). False where the row takes no edit: the form
   *  does not hold the build's values, or they may not be changed now. */
  setValue(id, word, doc = globalThis.document) {
    const reading = this.holds(this.key) ? this.reading(this.key) : null;
    const row = reading?.rows.find((one) => one.id === String(id));
    if (!row?.editable) return false;
    const value = row.type === "boolean" && word !== "" ? word === "1" : row.type === "number" ? SettingNumber.bare(word) : String(word ?? "");
    return this.writeValue(row.id, value, doc);
  }

  /** «взять»: the model's advice for alias `id` written as its value. */
  takeAdvice(id, doc = globalThis.document) {
    const reading = this.holds(this.key) ? this.reading(this.key) : null;
    const row = reading?.rows.find((one) => one.id === String(id));
    if (!row?.editable || row.advice === undefined) return false;
    return this.writeValue(row.id, row.advice, doc);
  }

  /** What the model of a build says of its own Python code against the build's trust in it (model-code.js), by the values the build has now; null where there is
   *  nothing to say. */
  static codeOf({ catalog, number, read, held, fields, engine }) {
    const said = held ? { ...fields, [AliasRoles.KEY]: AliasRoles.laidOf(catalog, number, read.values) } : fields;
    return ModelCode.ofConfig(said, runnerRegistry().find((one) => one.id === engine), state?.models, state?.artifacts, state?.paths?.modelsDir);
  }

  /** The alias that holds the trust on the build's engine ID, null where none does: a build on values cannot say it then. */
  static trustOf({ catalog, number }) { return AliasRoles.holderOf(catalog, number, AliasRoles.TRUST_MODEL_CODE); }

  /** The press that trusts the model's code: a build on values says it by the value of the alias that holds the trust, a build on fields by its field. */
  trust(doc = globalThis.document) {
    const reading = this.holds(this.key) ? this.reading(this.key) : null, code = reading && CellSettings.codeOf(reading);
    if (!code?.field) return false;
    return reading.held ? this.setValue(CellSettings.trustOf(reading)?.id, "1", doc) : this.form.set(code.field, "1");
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
    return true;
  }

  /** The rows whose value the template or the command does not take: Apply sends none of them — the controller refuses such a value, and the operator is
   *  told which ones before anything is asked. */
  refused(reading = this.holds(this.key) ? this.reading(this.key) : null) { return (reading?.rows || []).filter((row) => row.refusal); }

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
    const refused = this.refused();
    if (refused.length) {
      toast(t("bvApplyRefused", { n: refused.length, aliases: refused.map((row) => row.alias.name).join(", ") }));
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
      this.saving = false;
    }
    this.catchUp(doc);
    this.paintFoot(doc);
    return ok;
  }

  /** The question of «Apply» is closed: what is on its way now is the save — the board read, and the record written over it —, and the bar says so. */
  answered(doc) {
    if (!this.busy) return;
    this.saving = true;
    this.paintFoot(doc);
    SettingsBar.answered(doc);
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
    const scroller = () => { const room = this.roomOf(doc, k); return room ? SettingsPaint.scroller(room) : null; };
    if (this.fieldsOpen(k)) {
      const home = this.form.mount(CellSettings.HOME), back = scroller();
      if (back) back.scrollTop = this.left;   // the table stands where it was left
      return home;
    }
    if (!this.holds(k) && !(await this.open(k, doc))) return false;
    this.left = scroller()?.scrollTop || 0;
    const here = !!this.form.mount(CellSettings.engineHost(k)), now = scroller();
    if (now) now.scrollTop = 0;
    return here;
  }

  /** «Сохранить как набор…»: the build's values now, as a saved set of the caravan — admin's hand only. */
  saveAsSet(key) {
    if (!this.admin() || !this.editor || !this.holds(key)) return false;
    const read = this.setValues(key);
    return this.editor.open({ values: { ...read.values }, omitted: [...read.omitted], runner: this.engineOf(key) });
  }

  // ── the engine ID ───────────────────────────────────────────────────────────────────────────────────

  /** The picker opened or closed. Opened, it asks for the marks of the models once for the page (SettingsIdGrid.read). It stands over the table: the
   *  service fields in the table's place go home first. */
  togglePicker(doc = globalThis.document) {
    if (!this.holds(this.key)) return false;
    const over = this.fieldsOpen(this.key);
    if (over) this.form.mount(CellSettings.HOME);
    this.picking = over || !this.picking;
    this.dropTrial();
    if (this.picking) {
      this.viewOf(this.key).sought = "picker";
      this.ids.read(() => this.paint(doc));
    }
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
      this.viewOf(this.key).sought = "picker";   // its words stand over the list, whatever far down the ID was pressed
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
    const lost = (reading.held ? reading.rows : []).filter((one) => one.value !== undefined && !next.command(one.alias))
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

  /** The list of the engine IDs the build may be put on, the trial of one first: what changes and its buttons stand in sight, not under the long list (the
   *  owner's mockup 3 of #650); and the way to the page of the engines. */
  pickerHtml(key, reading) {
    return (this.trial ? this.trialHtml(key, reading) : "")
      + this.ids.html(key, reading, { model: CellSettings.fitModel(reading.fields), host: String(this.form?.held?.hostId || ""), trial: this.trial, editable: !!this.admin(),
                                      hook: CellSettings.HOOKS.pick, catalog: this.catalog.data?.engineCatalog })
      + `<a class="stage-link" href="/engines">${escapeHtml(t("bvEnginesPage"))}</a>`;
  }

  /** The name of engine `engine` by the page's one rule for it (`EngineWords.label`: its package's name, a label the row still carries,
   *  the dictionary word of its `labelKey`, its id); the words of no engine for an ID of commands only. */
  static engineName(engine) {
    const runner = engine ? runnerRegistry().find((one) => one.id === engine) : null;
    return runner ? EngineWords.label(runner, pageLang, t, runner.label || "") : engine || t("bvIdNoEngineShort");
  }

  /** The engine ID as the row of facts says it: its number, its name where it has one of its own, its engine and its version — «E3 · llama.cpp v1.1.1». What
   *  an ID does not have — a version — is not there, as on the engine's step (launch-engine-stage.js). */
  static engineWords(row) {
    const known = runnerRegistry().some((one) => one.id === row.engine) || !row.engine;
    const engine = [known ? CellSettings.engineName(row.engine) : EngineIdLabel.engineOf(row), row.resolvedVersion].filter(Boolean).join(" ");
    return row.name && row.name !== engine ? `${new EngineIdLabel(row).text} · ${engine}` : `${row.number} · ${engine}`;
  }

  /** The field of the second half the keyboard stands in, by its name; null when it stands in none. */
  static underCaret(doc = globalThis.document) {
    return doc?.activeElement?.closest?.(".field[data-field]")?.dataset?.field ?? null;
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
      + line(t(words.line, { id, block: t("bvCommandNew") }))
      + (lost.length ? line(t(words.lost, { n: lost.length, id }), true) + `<ul class="cws-trial-lost">`
        + lost.map((one) => `<li>${escapeHtml(`${one.alias.name} — ${CellSettings.valueWords(one.value)}`)}</li>`).join("") + `</ul>` : "")
      + (refused.length ? line(t("bvTrialRefused", { n: refused.length, id,
        aliases: refused.map((one) => `${one.alias.name} (${CellSettings.valueWords(one.value)})`).join(", ") }), true) : "")
      + advice.unplaced.map((one) => line(`${t("bvAdviceUnplaced")} ${ModelAdvicePlaces.said(one, id)}`, true)).join("")
      + line(t("bvTrialRunning", { id }))
      + `<div class="cw-buttons"><button type="button" class="cw-btn primary" data-cell-settings-take="${escapeHtml(id)}" data-t="${H.take}"`
      + ` data-t-id="${k}:${escapeHtml(id)}">${escapeHtml(t("bvTrialTake", { id }))}</button>`
      + `<button type="button" class="cw-btn" data-cell-settings-trial-cancel="${k}">${escapeHtml(t("bvTrialCancel"))}</button></div></div>`;
  }

  /** The star of a row: what the person keeps in «Главное», on this step and on /params alike. */
  starHtml(key, { id, alias }) {
    return this.favorites?.star(id, "data-cell-settings-star", this.admin(), `data-t="${CellSettings.HOOKS.star}" data-t-id="${escapeHtml(`${key}:${id}`)}"`,
      { tip: t("bvStarTip"), label: `${t("bvStar")}: ${alias.name}` }) || "";
  }

  /** Which set the build was launched from (issue #205), in the three states of `provenance`; "" for a mark whose set is gone. */
  provenanceHtml(key) {
    const said = CellSettings.provenance(this.cells.get(String(key))?.provenance, this.catalog.data?.sets, this.when(), this.catalogOfAliases());
    if (said.state === "gone") return "";
    const words = said.state === "absent" ? t("cwSetProvenance") : t("cwSetProvenanceFrom", { name: said.name, when: said.when });
    return `<span data-t="${CellSettings.HOOKS.provenance}" data-t-state="${said.state}">${escapeHtml(words)}</span>`;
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

  /** The fields the aliases of engine ID `number` hold by their roles, each with its alias, by the registry row of the engine (BuildValueFields.owners, #651
   *  step 5.4c, R0: the role is the one link between a field and an alias): a word of such a field in a line of fields is that alias's. */
  static owners(catalog, number, engine) {
    return new BuildValueFields(catalog, number, runnerRegistry().find((one) => one.id === engine) || null).owners;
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
    return `<style data-in-place="hide">${rules.join(",")}{display:none}</style>`;
  }

  /** What the board says of build `key`, at every drawing of it: `shut`, the key of the words why its settings may not be changed now, "" where they may;
   *  `details`, the rows of its details; and its record. The tab is drawn of it while the form does not hold the build. */
  tell(key, { shut = "", engine = "", engineId = null, config = {}, provenance = null, values = null, details = [] } = {}) {
    // A Qwen4 build's stored config is listed without what the build neither reads nor refuses (#557).
    const build = Qwen4Build.of(runnerRegistry().find((one) => one.id === engine), config.MODEL_FILE);
    this.cells.set(String(key), { shut, engine: String(engine || ""), engineId: String(engineId || ""), config: build ? build.kept(config) : config, provenance,
      values: values && typeof values === "object" && !Array.isArray(values) ? values : null, details });
    this.ensureAliases();
    this.ensureDictionary();
  }

  /** The Settings tab of build `key` (cell-settings-step.js). */
  html(key) { return new CellSettingsStep(this, key).html(); }

  /** The names of what is not applied as the operator knows them: the engine ID picked, by its words and number (the engine it brings
   *  is said by it, not by RUNNER); the build put onto values; a value by its alias's name; a field by its own. */
  changedNames(key) {
    const catalog = this.catalogOfAliases();
    const picked = this.idChanged();
    const names = picked ? [`${t("bvEngineId")} ${this.edit.now.engineId}`.trim()] : [];
    if (this.ontoValues()) names.push(t("bvOntoValues"));
    for (const id of new CellSettingsStep(this, key).inOrder(BuildEdit.changed(this.from, this.edit.now.values))) names.push(catalog?.alias(id)?.name || id);
    for (const field of this.dirty()) {
      if (picked && field === "RUNNER") continue;
      if (!names.includes(field)) names.push(field);
    }
    if (this.edit.mine.cache) names.push(t("cacheModelsTitle"));
    return names;
  }

  /** The tab's foot of build `key` (settings-bar.js): what is not applied, Discard and Apply — `running`: the build keeps the settings it
   *  started with until it restarts, and the foot says so —; else what was saved here (settings-run.js). A value nobody takes is said here too, and shuts
   *  «Apply»: its row may be scrolled away. It is named, unless it is of the one change the bar has just named. */
  footHtml(key, { running = false } = {}) {
    const names = this.holds(key) ? this.changedNames(key) : [], refused = names.length ? this.refused()[0] : null;
    const why = refused ? SettingsBar.reason(refused, names.length) : "";
    return SettingsBar.html(key, names, { running, busy: this.busy, saving: this.saving, why }) || SettingsBar.savedHtml(key, SettingsRun.line(key));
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

  /** The room of the step of build `key` on the page, null where it is not shown. */
  roomOf(doc, key) { return doc?.querySelector?.(`[data-cell-settings-view="${CellSettings.css(key)}"]`) || null; }

  paint(doc, key = this.key) {
    const room = key ? this.roomOf(doc, key) : null;
    if (!room) return;
    const searched = FitPicker.typedIn(doc);
    this.askLine(doc, key);
    SettingsPaint.write(doc, room, new CellSettingsStep(this, key).html());
    FitPicker.resume(doc, searched);
    this.placed(doc, room, key);
  }

  /** The room is drawn, by this tab or by the board: what only the page can do of it, and the launch command asked for, where the build has changed. */
  placed(doc, room, key) {
    SETTINGS_HANDS.drawn(room);
    this.applyFilter(doc, key);
    const view = this.viewOf(key);
    if (view.sought) SettingsPaint.seek(room, view.sought);
    view.sought = "";
    // The board drew the build as it is now with the words of its former command: they are drawn once more, as what they are.
    if (this.askLine(doc, key) && this.lineOf(key).words.length) this.paint(doc, key);
  }

  /** The step of build `key` stands on the page, and the form is filled for it, whatever brought the person here: the node of the path, a link, the
   *  assembly's card on the board, a reload. So the step looks one way. Not where its settings may not be changed now, nor over the edits of another
   *  build not applied: the first line of the card says so, and its press asks. */
  take(key, doc = globalThis.document) {
    const k = String(key), other = this.holds(this.key) && this.key !== k && this.pending();
    if (!this.form || this.holds(k) || other || this.cells.get(k)?.shut !== "" || !boardCell(k)) return false;
    return this.open(k, doc);
  }

  /** «Only those set» over the fields of the second half, which no drawing writes: it stands alone in the tab, without a search. The field of the build's own
   *  words is never put away (it is where they are typed); a group of the editor whose fields are all away goes with them, and the half says how many
   *  fields are away and shows them at a press — none is put away without a word. */
  applyFilter(doc = globalThis.document, key = this.key) {
    const view = key && this.fieldsOpen(key) ? this.roomOf(doc, key) : null;
    if (!view) return false;
    const reading = this.aliases.data ? this.reading(key) : null, at = CellSettings.underCaret(doc);
    const hidden = (field) => CellSettings.hides(reading, field);
    const dirty = new Set(this.dirty());
    let away = 0;
    for (const row of view.querySelectorAll(".field[data-field]")) {
      const field = row.dataset.field;
      const shown = field === BuildLineSources.OWN || this.allFields || String(this.edit.now.config[field] ?? "") !== "" || dirty.has(field) || field === at;
      row.classList.toggle("cws-off", !shown);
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

  /** «Показать все» of the second half: the fields put away stand again. */
  showAllFields(doc = globalThis.document) {
    if (!this.holds(this.key)) return false;
    this.allFields = true;
    return this.applyFilter(doc);
  }

  /** The tab's foot, redrawn. */
  paintFoot(doc, key = this.key) {
    if (!key) return;
    const slot = doc?.querySelector?.(`[data-cell-window-foot="${CellSettings.css(key)}"]`);
    if (slot) SettingsBar.paint(doc, slot, this.footHtml(key, { running: slot.dataset?.running === "1" }));
  }

  /** The launch command of build `key` asked of the controller, where the build is not the one it was asked for last: what «Apply» would save of the one the
   *  form holds — without a value nobody takes: it is said in its row, and the command is of the rest —, the record of any other. */
  askLine(doc = globalThis.document, key = this.key) {
    const ours = this.holds(key), server = boardCell(key), hostId = ours ? this.form.held?.hostId : server?.clientId;
    const record = ours ? (this.edit.record ? this.edit.over() : BuildEdit.readBy(this.form)) : BuildEdit.recorded(server);
    if (!hostId || !record) return false;
    const out = ours ? this.refused().map((row) => row.id) : [];
    const values = record.values && Object.fromEntries(Object.entries(record.values).filter(([id]) => !out.includes(id)));
    return this.lines.follow(String(key), CellLines.build(record.config, hostId, record.engineId, values), () => this.paint(doc, key));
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
      });
    }
    doc.addEventListener("click", (e) => this.onClick(e, doc));
    SettingsBar.bind(doc);
    ValueCombo.bind(doc);   // the list of a value (#692): its keys, its presses, its outside click
    SETTINGS_HANDS.join({ tableOf: (el) => this.tableOf(el, doc) });   // the hands of the table (#752): its sliders, tabs and search
    SETTINGS_HANDS.bind(doc);
    doc.addEventListener("input", (e) => this.onInput(e, doc));
    if (!form) return;
    form.on?.("filled", () => this.refill(doc));
    form.on?.("saved", (sent, id) => this.settle(doc, sent, id));
    form.on?.("moved", () => this.paintAll(doc));
    form.on?.("answered", () => this.answered(doc));
    for (const kind of ["input", "change"]) form.element?.()?.addEventListener?.(kind, () => this.sync(doc));
  }

  /** The table `el` stands in, for its hands: how it is open, and its drawing. Null for one of no saved build. */
  tableOf(el, doc = globalThis.document) {
    const key = el?.closest?.("[data-cell-settings-view]")?.dataset.cellSettingsView;
    return key ? { view: this.viewOf(key), draw: () => this.paint(doc, key) } : null;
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
    const trust = target?.closest?.("[data-cell-settings-trust]");
    if (trust && this.mine(trust)) return this.trust(doc);
    const whole = target?.closest?.("[data-cell-details-command]")?.closest("[data-cell-details-live]");
    return whole ? this.showWhole(whole.dataset.cellId, doc) : null;
  }

  /** The ⋯'s «Launch command and details»: both unfolded, and the details, which stand at the end of the table, brought in sight. */
  showWhole(key, doc = globalThis.document) {
    Object.assign(this.viewOf(key), { command: true, details: true, sought: "details" });
    this.paint(doc, key);
    return true;
  }

  /** True for a part of the tab of the build the form holds: an editor left from another build writes nothing. */
  mine(el) {
    return !!this.key && el?.closest?.("[data-cell-settings-view]")?.dataset?.cellSettingsView === this.key && this.holds(this.key);
  }

  onInput(e, doc = globalThis.document) {
    // A word typed into the picker's search filters its cards in place (EngineIdGrid.typed): the search keeps its caret.
    if (this.mine(e.target) && this.grid.typed(e.target)) return this.grid.query;
    const value = e.target?.closest?.("[data-cell-settings-value]");
    if (value && this.mine(value) && value.tagName === "INPUT") return this.setValue(value.dataset.cellSettingsValue, value.value, doc);
    return null;
  }

  /** After the board was drawn again (topology-render.js), the editor stands where its host says (`CellForm.mount` stays the only hand
   *  that places it), and the table is as the hands left it; the drawing gives the keyboard back to the field that had it (launch-path.js LaunchKeys). */
  mounted(doc = globalThis.document) {
    const mounted = !!this.form && this.fieldsOpen(this.key) && this.form.mount(CellSettings.engineHost(this.key));
    for (const room of doc?.querySelectorAll?.("[data-cell-settings-view]") || []) {
      SettingsPaint.drawn(doc, room);
      this.placed(doc, room, room.dataset.cellSettingsView);
      this.take(room.dataset.cellSettingsView, doc);
    }
    return mounted;
  }
}

export const CELL_SETTINGS = new CellSettings();
