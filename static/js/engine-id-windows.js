import { CaravanIcon } from "./caravan-icons.js";
// The windows of the block «Engine IDs» (#649, step 2), each over the page in one native dialog (AliasWindow): «＋ Engine ID» (the engine, a
// name, the rule of the version, the command to start from), «Name…», «Reassign…» (the engine and the version, with «What moves» — what
// the controller says the change reaches, POST /api/engine-ids/preview — before anything is written) and «Delete» (a refusal that names
// the assemblies that take the ID, or one question). A window writes through EngineIds and says the controller's refusal in its own
// words (AliasRefusal) inside itself; it closes only when the write was done. The numbers and the names it draws come from the list the
// controller gave, so the same ID is said the same way here and on /params (EngineIdLabel).
import { AliasRefusal } from "./alias-refusal.js";
import { AliasWindow } from "./alias-window.js";
import { EngineAdding } from "./engine-adding.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdForm } from "./engine-id-form.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineIdLaunchWindow } from "./engine-id-launch-window.js";
import { EngineInstallWindow } from "./engine-install-window.js";
import { EngineOffersWindow } from "./engine-offers-window.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { Button } from "./ui-parts.js";
import { escapeHtml, toast } from "./utils.js";

export class EngineIdWindows {
  /** An assembly as the windows name it: its number and its name, «c8101 (Qwen3 chat)»; one of them when the other is missing or the same. */
  static cell(one) {
    const id = String(one.cellId || ""), name = String(one.name || "");
    return id && name && id !== name ? `${id} (${name})` : name || id;
  }

  /** `doc`: the page's document; `ids`: EngineIds; `choices`: EngineIdChoices; `machines`: the machines with a scout, which «Поставить
   *  движок» offers (EngineInstalled.machines); `add`: adds an engine to the caravan (EngineAdding) and gives the words of a refusal, "" for none. */
  constructor({ doc, ids, choices, machines = () => [], add = () => "" }) {
    Object.assign(this, { doc, ids, choices, add });
    this.win = new AliasWindow(doc);
    this.launchWin = new EngineIdLaunchWindow({ doc, ids });
    this.installWin = new EngineInstallWindow({ doc, call: ids.call, machines });
    this.offersWin = new EngineOffersWindow({ doc, ids });
    this.form = null; this.moves = null; this.error = null; this.token = 0; this.seen = false;
  }

  get isOpen() { return this.win.isOpen || this.launchWin.isOpen || this.installWin.isOpen || this.offersWin.isOpen; }

  close() { this.win.close(); this.launchWin.close(); this.installWin.close(); this.offersWin.close(); }

  /** Open the custom launch & adapter editor window for engine ID `number` (#719). */
  openLaunch(number) { this.launchWin.open(number); }

  /** «Поставить движок» (#714): the words for an agent that installs an engine. */
  openInstall() { this.installWin.open(); }

  /** «Принять команды» of engine ID `number` (#714): the commands its agent offered. */
  openOffers(number) { return this.offersWin.open(number); }

  // ── «＋ Engine ID» and «Reassign…» ───────────────────────────────────────────────────────────────────

  /** The window of a new ID: `engine` and `exact` pre-fill it (the update window's «＋ Engine ID with 0.6.0»). */
  openNew({ engine = "", exact = "" } = {}) {
    this.form = EngineIdForm.fresh(this.choices, { engine, exact });
    this.begin("engine-id-new", "engine-id-new-close", t("engineIdsNewTitle"));
  }

  /** The window of ID `number` reassigned; `exact` pre-fills the version (the update window's «Reassign E5…»). */
  openReassign(number, { exact = "" } = {}) {
    const row = this.ids.row(number);
    if (!row) return;
    this.form = EngineIdForm.of(row);
    if (exact && this.choices.versions(this.form.engine).includes(exact)) { this.form.kind = "exact"; this.form.exact = exact; }
    this.begin("engine-id-reassign", "engine-id-reassign-close", t("engineIdsReassignTitle", { id: new EngineIdLabel(row).text }));
  }

  begin(hook, closeHook, title) {
    this.moves = null; this.error = null; this.seen = false; this.writing = false;
    // The ID a write has made already, and why its engine was not added after it.
    this.made = ""; this.unadded = "";
    this.win.open({ title, hook, closeHook, cls: "engine-id-window", body: this.formHtml(), foot: this.formFoot(),
      click: (target) => this.formClicked(target), change: (target) => this.formChanged(target), input: (target) => this.formTyped(target) });
    this.read();
  }

  get isNew() { return !this.form.number; }

  /** The engine of a new ID the caravan does not have yet: the window asks what adding it asks, and its button answers. Null for any other. */
  get adding() {
    const engine = this.isNew ? this.choices.row(this.form.engine) : null;
    return engine?.added === false ? new EngineAdding(engine) : null;
  }

  /** What the window asks of the controller for «What moves»: the same body a write sends. */
  async read() {
    const mine = ++this.token;
    if (!this.form.ready) return this.repaint();
    this.moves = null; this.error = null; this.repaint();
    try {
      const moves = await this.ids.preview(this.form.body());
      if (mine === this.token) { this.moves = moves; this.seen = true; }
    } catch (error) {
      if (mine === this.token) this.error = error;
    }
    if (mine === this.token) this.repaint();
  }

  /** The window drawn anew; the control the keyboard was on (and the caret of the name) is found again, so a preview that arrives while a
   *  person picks or types does not take their place. */
  repaint() {
    const at = this.doc.activeElement, field = at?.dataset?.engineIdField || "", kind = at?.dataset?.tId || "";
    const caret = field === "name" && typeof at.selectionStart === "number" ? [at.selectionStart, at.selectionEnd] : null;
    this.win.paint({ body: this.formHtml(), foot: this.formFoot() });
    if (!field) return;
    const same = this.win.find(field === "kind" ? `[data-engine-id-field="kind"][data-t-id="${kind}"]` : `[data-engine-id-field="${field}"]`);
    same?.focus?.();
    if (same && caret && typeof same.setSelectionRange === "function") same.setSelectionRange(...caret);
  }

  engineOptions() {
    const list = this.choices.list({ all: this.isNew });
    // An ID whose engine is not offered (a command-only ID, an engine taken out of the caravan) keeps its own option: the select never
    // shows an engine the form does not hold.
    const customOpt = this.isNew
      ? `<option value="${EngineIdForm.CUSTOM}"${this.form.custom ? " selected" : ""}>${escapeHtml(t("engineIdsNewCustomEngine"))}</option>` : "";
    const own = this.form.custom || list.some((one) => one.id === this.form.engine) ? ""
      : `<option value="${escapeHtml(this.form.engine)}" selected>${escapeHtml(this.form.engine ? this.choices.label(this.form.engine) : t("paramsEngineNone"))}</option>`;
    return own + list.map((one) => `<option value="${escapeHtml(one.id)}"${!this.form.custom && one.id === this.form.engine ? " selected" : ""}>${escapeHtml(one.label)}</option>`).join("") + customOpt;
  }

  customLaunchHtml() {
    const f = this.form;
    return `<div class="engine-id-two">`
      + `<label><span>${escapeHtml(t("engineIdsCustomEngineFolder"))}</span><input data-engine-id-field="customEngine" data-t="engine-id-custom-engine" value="${escapeHtml(f.customEngine)}" placeholder="polystrata"></label>`
      + `<label><span>${escapeHtml(t("engineIdsCustomVersionFolder"))}</span><input data-engine-id-field="customExact" data-t="engine-id-custom-exact" value="${escapeHtml(f.exact)}" placeholder="v0.2.20"></label></div>`
      + `<div class="eid-field"><label>${escapeHtml(t("engineIdsLaunchCommand"))}</label><textarea class="eid-textarea" data-engine-id-field="launchCommand" data-t="engine-id-custom-command" placeholder="{home}/run.sh --model {model} --host {host} --port {port} {commands}">${escapeHtml(f.launchCommand)}</textarea></div>`
      + `<div class="eid-field"><label>${escapeHtml(t("engineIdsLaunchHealth"))}</label><input class="eid-input" data-engine-id-field="launchHealth" data-t="engine-id-custom-health" value="${escapeHtml(f.launchHealth)}"></div>`;
  }

  /** The rule of the version: «by package — now …» and «exact» with its versions; an engine with no package versions says it has none. */
  versionHtml() {
    if (this.form.custom) return this.customLaunchHtml();
    const form = this.form, pin = this.choices.pin(this.choices.row(form.engine));
    if (form.kind === "none") return `<p class="engine-id-note" data-t="engine-id-version-none">${escapeHtml(t("engineIdsVerNone"))}</p>`;
    // The version the ID stands on stays in the select even when no machine reports it now: it is what the form holds.
    const known = this.choices.versions(form.engine);
    const versions = form.exact && !known.includes(form.exact) ? [...known, form.exact] : known;
    const exact = versions.length
      ? `<select data-engine-id-field="exact" data-t="engine-id-exact"${form.kind === "exact" ? "" : " disabled"}>${versions.map((one) => `<option value="${escapeHtml(one)}"${one === form.exact ? " selected" : ""}>${escapeHtml(one)}</option>`).join("")}</select>`
      : `<small>${escapeHtml(t("engineIdsVerNoExact"))}</small>`;
    const option = (kind, words, note, extra = "") => `<label class="engine-id-opt${form.kind === kind ? " is-on" : ""}"><input type="radio" name="engine-id-kind" value="${kind}"`
      + ` data-engine-id-field="kind" data-t="engine-id-kind" data-t-id="${kind}"${form.kind === kind ? " checked" : ""}${kind === "exact" && !versions.length ? " disabled" : ""}>`
      + `<span><b>${escapeHtml(words)}</b><small>${escapeHtml(note)}</small></span>${extra}</label>`;
    return `<fieldset class="engine-id-versions"><legend>${escapeHtml(t("engineIdsFieldVersion"))}</legend>`
      + option("package", t("engineIdsVerPackage", { version: pin }), t("engineIdsVerPackageNote"))
      + option("exact", t("engineIdsVerExact"), t("engineIdsVerExactNote"), exact) + `</fieldset>`;
  }

  /** The commands a new ID can start from: one per ID that has commands, and an empty one. */
  fromHtml() {
    const options = this.ids.rows.filter((row) => row.commands > 0).map((row) => {
      const words = t("engineIdsFromOption", { id: new EngineIdLabel(row).text, engine: this.choices.label(row.engine), version: row.resolvedVersion || "—", n: row.commands });
      return `<option value="${escapeHtml(row.number)}"${row.number === this.form.from ? " selected" : ""}>${escapeHtml(words)}</option>`;
    }).join("");
    const source = this.ids.row(this.form.from);
    const hint = source ? `<p class="engine-id-note" data-t="engine-id-from-hint">${escapeHtml(t("engineIdsFromHint", { id: source.number, n: source.commands }))}</p>` : "";
    return `<label><span>${escapeHtml(t("engineIdsFrom"))}</span><select data-engine-id-field="from" data-t="engine-id-from">`
      + `<option value=""${this.form.from ? "" : " selected"}>${escapeHtml(t("engineIdsFromEmpty"))}</option>${options}</select></label>${hint}`
      + `<p class="engine-id-note">${escapeHtml(t("engineIdsNumberNote"))}</p>`;
  }

  /** «What moves»: the reading of the controller, drawn as the rows the owner asked for; a reading on its way or refused says so. */
  movesHtml() {
    const row = (head, words, state = "") => `<div class="engine-id-move${state ? ` is-${state}` : ""}"><b>${escapeHtml(head)}</b><span>${words}</span></div>`;
    if (this.error) return new AliasRefusal(this.error).html('data-t="engine-id-error"');
    if (!this.moves) return `<p class="engine-id-note" data-t="engine-id-moves" data-t-state="reading">${escapeHtml(t("engineIdsMoveReading"))}</p>`;
    const moves = this.moves, was = this.ids.row(this.form.number), id = was ? new EngineIdLabel(was).text : "";
    const rows = [];
    if (was) rows.push(row(t("engineIdsMoveWas"), `${escapeHtml(this.rule(was.engine, was.version, was.resolvedVersion))} <span class="engine-id-arrow">${CaravanIcon.html("next")}</span> ${escapeHtml(this.rule(moves.engine, moves.version, moves.resolvedVersion))}`));
    if (was) {
      const cells = moves.assemblies.length;
      rows.push(row(t("engineIdsMoveAssemblies", { n: cells }), cells ? `${escapeHtml(t("engineIdsMoveAssembliesNote"))}<ul>${moves.assemblies.map((one) => `<li>${escapeHtml(EngineIdWindows.cell(one))}</li>`).join("")}</ul>`
        : escapeHtml(t("engineIdsMoveNoAssemblies"))));
      const commands = moves.commands.length;
      rows.push(row(t("engineIdsMoveCommands", { n: commands }), commands ? escapeHtml(t("engineIdsMoveCommandsNote", { n: commands, id: was.number })) : escapeHtml(t("engineIdsMoveNoCommands"))));
      if (moves.engineChanged && commands) {
        rows.push(row(t("engineIdsMoveWarn"), escapeHtml(t("engineIdsMoveWarning", { id: was.number, old: this.choices.label(was.engine), engine: this.choices.label(moves.engine) })), "bad"));
      }
    }
    const missing = moves.missingMachines.map((one) => one.name || one.hostId).join(", ");
    // An ID with no version has nothing to be missing: «on every machine» would claim what nobody checked.
    if (moves.resolvedVersion) rows.push(row(t("engineIdsMoveMissing"), missing ? escapeHtml(t("engineIdsMoveMissingOn", { machines: missing, id: id || t("engineIdsNewTitle") })) : escapeHtml(t("engineIdsMoveMissingNone")), missing ? "bad" : ""));
    return `<div class="engine-id-moves" data-t="engine-id-moves" data-t-state="read"><h3>${escapeHtml(t("engineIdsMoves"))}</h3>${rows.join("")}</div>`;
  }

  /** «Basalt 0.5.5 by package», as a person reads a rule. */
  rule(engine, version, resolved) {
    const rule = version?.kind === "package" ? ` ${t("engineIdsRulePackage")}` : version?.kind === "exact" ? ` ${t("engineIdsRuleExact")}` : "";
    return `${this.choices.label(engine)} ${resolved || t("engineIdsNoVersion")}${rule}`;
  }

  formHtml() {
    const { form, adding } = this, question = adding ? `<p class="engine-id-adding" dir="auto" data-t="engine-id-adding">${escapeHtml(adding.question)}</p>` : "";
    if (this.made) return this.unaddedHtml() + question;
    const name = this.isNew ? `<label><span>${escapeHtml(t("engineIdsFieldName"))}</span><input data-engine-id-field="name" data-t="engine-id-name-field" maxlength="40" value="${escapeHtml(form.name)}" placeholder="${escapeHtml(t("engineIdsNamePlaceholder"))}"></label>` : "";
    return `<div class="engine-id-two"><label><span>${escapeHtml(t("engineIdsFieldEngine"))}</span><select data-engine-id-field="engine" data-t="engine-id-engine">${this.engineOptions()}</select></label>${name}</div>`
      + this.versionHtml() + (this.isNew ? this.fromHtml() : "") + this.movesHtml() + question;
  }

  /** The ID stands, and its engine is not the caravan's: what the window has left to do. */
  unaddedHtml() {
    return `<p class="alias-refusal" role="alert" dir="auto" data-t="engine-id-unadded">${IsolatedWords.html("engineIdsAddFailed", this.unadded)}</p>`;
  }

  formFoot() {
    const label = this.adding?.agree || (this.isNew ? t("engineIdsCreate") : t("engineIdsReassignDo", { id: this.form.number }));
    const ok = new Button({ kind: "main", text: label, disabled: !this.canWrite(), attrs: 'data-engine-id-write="" data-t="engine-id-write"' }).html();
    return `${new Button({ kind: "quiet", text: t("cancel"), attrs: "data-win-close" }).html()}${ok}`;
  }

  /** Whether the write can be asked now: the form is whole, what it moves was read, and no write is on its way. */
  canWrite() { return this.form.ready && this.seen && !this.error && !this.ids.busy && !this.writing; }

  formClicked(target) {
    if (target.closest("[data-engine-id-write]")) this.write();
  }

  formChanged(target) {
    const field = target.dataset?.engineIdField;
    if (!field) return;
    if (field === "engine") this.form.pick(this.choices, target.value);
    else if (field === "kind") {
      this.form.kind = target.value;
      // «Exact» chosen on an ID that follows the package: the select shows its first version, so the form holds it too.
      if (this.form.kind === "exact" && !this.form.exact) this.form.exact = this.choices.versions(this.form.engine)[0] || "";
    }
    else if (field === "exact") this.form.exact = target.value;
    else if (field === "from") this.form.from = target.value;
    else return;
    this.seen = false; this.read();
  }

  /** The name or custom-engine fields typed: kept as typed without stealing caret, and refreshes preview when custom fields change. */
  formTyped(target) {
    const field = target.dataset?.engineIdField;
    if (field === "name") { this.form.name = String(target.value ?? ""); return; }
    if (field === "customEngine") this.form.customEngine = String(target.value ?? "");
    else if (field === "customExact") this.form.exact = String(target.value ?? "");
    else if (field === "launchCommand") this.form.launchCommand = String(target.value ?? "");
    else if (field === "launchHealth") this.form.launchHealth = String(target.value ?? "");
    else return;
    this.seen = false;
    if (this.form.ready) void this.read();
    else this.win.paint({ foot: this.formFoot() });
  }

  /** The write of a new ID or of a reassigned one: the window closes when it was done, and says the refusal when it was not. An engine the caravan does not have is
   *  added after its ID, so there is one row of it whatever becomes of the second write: refused, it is asked again by itself. */
  async write() {
    if (!this.canWrite()) return;
    const { adding } = this, { dialog } = this.win;
    this.writing = true;
    const made = this.made || await this.put(dialog);
    const why = made && adding ? await this.add(adding) : "";
    if (this.win.dialog !== dialog) {
      if (why) toast(IsolatedWords.text("engineIdsAddFailed", { id: made, engine: EngineGroups.label(adding.engine), why }));
      return;
    }
    this.writing = false;
    if (!why) { if (made) this.win.close(); return; }
    this.made = made; this.unadded = { id: made, engine: EngineGroups.label(adding.engine), why }; this.repaint();
  }

  /** The ID written: its number, "" where the caravan refused — then the window says why, or the page does once the window is shut. */
  async put(dialog) {
    const { done, error, answer } = await this.ids.write("put", this.form.body({ withName: this.isNew }));
    if (done) return answer.engineId.number;
    if (this.win.dialog === dialog) { this.error = error; this.repaint(); } else toast(new AliasRefusal(error).words);
    return "";
  }

  // ── «Name…» ──────────────────────────────────────────────────────────────────────────────────────────

  openName(number) {
    const row = this.ids.row(number);
    if (!row) return;
    this.form = new EngineIdForm({ number, name: row.name || "" }); this.error = null;
    this.win.open({ title: t("engineIdsNameTitle", { id: number }), hook: "engine-id-name", closeHook: "engine-id-name-close", cls: "engine-id-window is-small",
      body: this.nameHtml(), foot: this.nameFoot(),
      click: (target) => this.nameClicked(target), input: (target) => this.formTyped(target) });
    this.win.find("[data-engine-id-field=name]")?.focus?.();
  }

  nameHtml() {
    const number = this.form.number;
    return `<label><span>${escapeHtml(t("engineIdsNameField"))}</span><input data-engine-id-field="name" data-t="engine-id-name-field" maxlength="40" value="${escapeHtml(this.form.name)}" placeholder="${escapeHtml(t("engineIdsNameNone"))}"></label>`
      + `<p class="engine-id-note">${escapeHtml(t("engineIdsNameHint", { id: number }))}</p>${this.error ? new AliasRefusal(this.error).html('data-t="engine-id-error"') : ""}`;
  }

  nameFoot() {
    return new Button({ kind: "quiet", text: t("engineIdsNameClear"), attrs: 'data-engine-id-name-clear="" data-t="engine-id-name-clear"' }).html()
      + new Button({ kind: "quiet", text: t("cancel"), attrs: "data-win-close" }).html()
      + new Button({ kind: "main", text: t("save"), attrs: 'data-engine-id-name-save="" data-t="engine-id-name-save"' }).html();
  }

  nameClicked(target) {
    if (target.closest("[data-engine-id-name-clear]")) { this.form.name = ""; this.saveName(); }
    else if (target.closest("[data-engine-id-name-save]")) this.saveName();
  }

  async saveName() {
    const { done, error } = await this.ids.write("put", { number: this.form.number, name: this.form.name.trim() || null });
    if (done) { this.win.close(); return; }
    this.error = error; this.win.paint({ body: this.nameHtml() });
  }

  // ── «Delete» ─────────────────────────────────────────────────────────────────────────────────────────

  /** The question, or the refusal that names the assemblies the ID has (the controller names them in the preview of the ID as it stands). */
  async openDelete(number) {
    const row = this.ids.row(number);
    if (!row) return;
    const label = new EngineIdLabel(row);
    let cells = [];
    try { cells = (await this.ids.preview({ number })).assemblies || []; } catch { cells = []; }
    // A reading that failed does not say the ID is free: the count the list gave stands (an absence is not drawn as «no assemblies»).
    const held = cells.length || row.assemblies;
    if (held) {
      this.win.open({ title: t("engineIdsHeldTitle", { id: label.text }), hook: "engine-id-delete-held", closeHook: "engine-id-delete-held-close", cls: "engine-id-window is-small",
        body: this.heldHtml(row, cells, held), foot: new Button({ kind: "main", text: t("engineIdsHeldOk"), attrs: "data-win-close" }).html() });
      return;
    }
    this.error = null;
    this.win.open({ title: t("engineIdsDeleteTitle", { id: label.text }), hook: "engine-id-delete", closeHook: "engine-id-delete-close", cls: "engine-id-window is-small",
      body: this.deleteHtml(row), foot: this.deleteFoot(row), click: (target) => this.deleteClicked(target, row) });
  }

  heldHtml(row, cells, held) {
    const names = cells.length ? `<ul>${cells.map((one) => `<li>${escapeHtml(EngineIdWindows.cell(one))}</li>`).join("")}</ul>` : "";
    return `<div class="engine-id-refuse" data-t="engine-id-held"><b>${escapeHtml(t("engineIdsHeldHead", { n: held }))}</b>${names}</div>`
      + `<p>${escapeHtml(t("engineIdsHeldSteps", { id: row.number }))}</p><ol><li>${escapeHtml(t("engineIdsHeldStep1"))}</li><li>${escapeHtml(t("engineIdsHeldStep2"))}</li></ol>`
      + (row.commands ? `<p class="engine-id-note">${escapeHtml(t("engineIdsHeldCommands", { n: row.commands }))}</p>` : "");
  }

  deleteHtml(row) {
    return `<p>${escapeHtml(t("engineIdsDeleteBody"))}${row.commands ? ` ${escapeHtml(t("engineIdsDeleteCommands", { n: row.commands }))}` : ""}</p>`
      + `<p class="engine-id-note">${escapeHtml(t("engineIdsDeleteNumber", { id: row.number }))}</p>${this.error ? new AliasRefusal(this.error).html('data-t="engine-id-error"') : ""}`;
  }

  deleteFoot(row) {
    return new Button({ kind: "quiet", text: t("cancel"), attrs: "data-win-close" }).html()
      + new Button({ kind: "danger", text: t("engineIdsDeleteDo", { id: row.number }), attrs: 'data-engine-id-delete-do="" data-t="engine-id-delete-do"' }).html();
  }

  deleteClicked(target, row) {
    if (target.closest("[data-engine-id-delete-do]")) this.remove(row);
  }

  async remove(row) {
    const { done, error } = await this.ids.write("remove", { number: row.number });
    if (done) { this.win.close(); return; }
    this.error = error; this.win.paint({ body: this.deleteHtml(row) });
  }
}
