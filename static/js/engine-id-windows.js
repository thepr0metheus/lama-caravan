import { CaravanIcon } from "./caravan-icons.js";
// The windows of the block «Engine IDs» (#649, step 2), each over the page in one native dialog (AliasWindow): «＋ Engine ID» (the engine, a
// name, the rule of the version, the command to start from), «Name…», «Reassign…» (the engine and the version, with «What moves» — what
// the controller says the change reaches, POST /api/engine-ids/preview — before anything is written) and «Delete» (a refusal that names
// the assemblies that take the ID, or one question). A window writes through EngineIds and says the controller's refusal in its own
// words (EngineIdRefusal) inside itself; it closes only when the write was done. The numbers and the names it draws come from the list the
// controller gave, so the same ID is said the same way here and on /params (EngineIdLabel).
import { EngineIdRefusal, ReadingRefusal } from "./alias-refusal.js";
import { AliasWindow } from "./alias-window.js";
import { EngineAdding } from "./engine-adding.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdForm } from "./engine-id-form.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineIdLaunchView } from "./engine-id-launch-view.js";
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

  static cellsHtml(cells) { return `<ul>${cells.map((one) => `<li><bdi>${escapeHtml(EngineIdWindows.cell(one))}</bdi></li>`).join("")}</ul>`; }

  static cancelHtml() { return new Button({ kind: "quiet", text: t("cancel"), attrs: 'dir="auto" data-win-close' }).html(); }

  /** `doc`: the page's document; `ids`: EngineIds; `choices`: EngineIdChoices; `installed`: EngineInstalled, whose machines «Поставить
   *  движок» offers; `add`: adds an engine to the caravan (EngineAdding) and gives the words of a refusal, "" for none. */
  constructor({ doc, ids, choices, installed, add = () => "" }) {
    Object.assign(this, { doc, ids, choices, add });
    this.win = new AliasWindow(doc);
    // «Launch…» as it was opened last; null until it is.
    this.launchWin = null;
    this.installWin = new EngineInstallWindow({ doc, call: ids.call, installed });
    this.offersWin = new EngineOffersWindow({ doc, ids });
    // How the window that stands is drawn anew.
    this.draw = null;
    // What the form moves, as the controller read it, or why it did not; and why the write of the form was not done.
    this.form = null; this.moves = null; this.unread = null; this.refusal = null; this.token = 0; this.seen = false;
  }

  get isOpen() { return this.win.isOpen || !!this.launchWin?.isOpen || this.installWin.isOpen || this.offersWin.isOpen; }

  close() { this.win.close(); this.launchWin?.close(); this.installWin.close(); this.offersWin.close(); }

  /** Open the custom launch & adapter editor window for engine ID `number` (#719): a window of its own each time, so what the one before still writes is not this one's. */
  openLaunch(number) {
    const row = this.ids.row(number);
    if (!row) return;
    this.launchWin = new EngineIdLaunchWindow({ doc: this.doc, ids: this.ids, row });
    this.launchWin.open();
  }

  /** «Поставить движок» (#714): the words for an agent that installs an engine. */
  openInstall() { this.installWin.open(); }

  /** «Принять команды» of engine ID `number` (#714): the commands its agent offered. */
  openOffers(number) { return this.offersWin.open(number); }

  /** The page was drawn anew, so a write may have begun or ended: the button that asks for one is shut or open by it, and stands where it stood. */
  follow() {
    const button = this.win.find("[data-engine-id-write]");
    if (button) button.disabled = !this.canWrite();
    this.launchWin?.follow(); this.installWin.follow();
  }

  /** Whether `dialog`, which asked for a write, is still the window open here. One the person shut is not opened by a late answer, and the window opened since is left
   *  alone: the page says the refusal then. */
  stands(dialog, refusal) {
    const stands = this.win.dialog === dialog;
    if (!stands && refusal) toast(refusal.words);
    return stands;
  }

  /** A write asked for: `{done, answer, refusal}`, `refusal` — why it was not done; none while another write is on its way. */
  async send(path, body) {
    const { done, error, answer } = await this.ids.write(path, body);
    return { done, answer, refusal: error && new EngineIdRefusal(error) };
  }

  /** The write a window of one question asks for: done, it goes; refused, it says why. */
  async ask(path, asked) {
    const { dialog } = this.win, { done, refusal } = await this.send(path, asked);
    if (!this.stands(dialog, refusal)) return;
    if (done) this.win.close(); else { this.refusal = refusal; this.repaint(); }
  }

  refusedHtml() { return this.refusal ? this.refusal.html('data-t="engine-id-error"') : ""; }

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
    this.moves = null; this.unread = null; this.refusal = null; this.seen = false; this.writing = false;
    // The ID a write has made already, and why its engine was not added after it.
    this.made = ""; this.unadded = "";
    this.draw = () => ({ body: this.formHtml(), foot: this.formFoot() });
    this.win.open({ title, hook, closeHook, cls: "engine-id-window", ...this.draw(),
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
    // A write nobody answered may have been done: this window asks for no other, or there would be two IDs.
    if (!this.form.ready || this.refusal?.unanswered) return this.repaint();
    this.moves = null; this.unread = null; this.refusal = null; this.repaint();
    try {
      const moves = await this.ids.preview(this.form.body());
      if (mine === this.token) { this.moves = moves; this.seen = true; }
    } catch (error) {
      if (mine === this.token) this.unread = new ReadingRefusal(error);
    }
    if (mine === this.token) this.repaint();
  }

  /** The window drawn anew; the control the keyboard was on, and the caret of a field, are found again, so a preview that arrives while a
   *  person picks or types does not take their place. */
  repaint() {
    const at = this.doc.activeElement, field = at?.dataset?.engineIdField || "", kind = at?.dataset?.tId || "";
    const caret = typeof at?.selectionStart === "number" ? [at.selectionStart, at.selectionEnd] : null;
    this.win.paint(this.draw());
    if (!field) return;
    const same = this.win.find(field === "kind" ? `[data-engine-id-field="kind"][data-t-id="${kind}"]` : `[data-engine-id-field="${field}"]`);
    same?.focus?.();
    if (same && caret && typeof same.setSelectionRange === "function") same.setSelectionRange(...caret);
  }

  engineOptions() {
    const list = this.choices.list({ all: this.isNew });
    // An ID whose engine is not offered (a command-only ID, an engine taken out of the caravan) keeps its own option: the select never
    // shows an engine the form does not hold.
    const { custom, engine } = this.form, option = (id, label, on) => `<option dir="auto" value="${escapeHtml(id)}"${on ? " selected" : ""}>${escapeHtml(label)}</option>`;
    const own = custom || list.some((one) => one.id === engine) ? "" : option(engine, engine ? this.choices.label(engine) : t("paramsEngineNone"), true);
    return own + list.map((one) => option(one.id, one.label, one.id === engine)).join("") + (this.isNew ? option(EngineIdForm.CUSTOM, t("engineIdsNewCustomEngine"), engine === EngineIdForm.CUSTOM) : "");
  }

  customLaunchHtml() {
    const f = this.form;
    return `<div class="engine-id-two">`
      + `<label><span dir="auto">${escapeHtml(t("engineIdsCustomEngineFolder"))}</span><input data-engine-id-field="customEngine" data-t="engine-id-custom-engine" value="${escapeHtml(f.customEngine)}" placeholder="polystrata"></label>`
      + `<label><span dir="auto">${escapeHtml(t("engineIdsCustomVersionFolder"))}</span><input data-engine-id-field="customExact" data-t="engine-id-custom-exact" value="${escapeHtml(f.exact)}" placeholder="v0.2.20"></label></div>`
      + `<div class="eid-field"><label dir="auto">${escapeHtml(t("engineIdsLaunchCommand"))}</label><textarea class="eid-textarea" data-engine-id-field="launchCommand" data-t="engine-id-custom-command" placeholder="{home}/run.sh --model {model} --host {host} --port {port} {commands}">${escapeHtml(f.launchCommand)}</textarea></div>`
      + `<div class="eid-field"><label dir="auto">${escapeHtml(t("engineIdsLaunchHealth"))}</label><input class="eid-input" data-engine-id-field="launchHealth" data-t="engine-id-custom-health" value="${escapeHtml(f.launchHealth)}"></div>`;
  }

  /** The rule of the version: «by package — now …» and «exact» with its versions; an engine with no package versions says it has none. */
  versionHtml() {
    if (this.form.custom) return this.customLaunchHtml();
    const form = this.form, pin = this.choices.pin(this.choices.row(form.engine));
    if (form.kind === "none") return `<p class="engine-id-note" dir="auto" data-t="engine-id-version-none">${escapeHtml(t("engineIdsVerNone"))}</p>`;
    // The version the ID stands on stays in the select even when no machine reports it now: it is what the form holds.
    const known = this.choices.versions(form.engine);
    const versions = form.exact && !known.includes(form.exact) ? [...known, form.exact] : known;
    const exact = versions.length
      ? `<select data-engine-id-field="exact" data-t="engine-id-exact"${form.kind === "exact" ? "" : " disabled"}>${versions.map((one) => `<option value="${escapeHtml(one)}"${one === form.exact ? " selected" : ""}>${escapeHtml(one)}</option>`).join("")}</select>`
      : `<small dir="auto">${escapeHtml(t("engineIdsVerNoExact"))}</small>`;
    const option = (kind, words, note, extra = "") => `<label class="engine-id-opt${form.kind === kind ? " is-on" : ""}"><input type="radio" name="engine-id-kind" value="${kind}"`
      + ` data-engine-id-field="kind" data-t="engine-id-kind" data-t-id="${kind}"${form.kind === kind ? " checked" : ""}${kind === "exact" && !versions.length ? " disabled" : ""}>`
      + `<span><b dir="auto">${words}</b><small dir="auto">${escapeHtml(t(note))}</small></span>${extra}</label>`;
    return `<fieldset class="engine-id-versions"><legend dir="auto">${escapeHtml(t("engineIdsFieldVersion"))}</legend>`
      + option("package", IsolatedWords.html("engineIdsVerPackage", { version: pin }), "engineIdsVerPackageNote")
      + option("exact", escapeHtml(t("engineIdsVerExact")), "engineIdsVerExactNote", exact) + `</fieldset>`;
  }

  /** The commands a new ID can start from: one per ID that has commands, and an empty one. The ID chosen stays in the select when it is gone by now, or has none left:
   *  the select never shows a choice the form does not hold. */
  fromHtml() {
    const { from } = this.form, source = this.ids.row(from);
    const options = this.ids.rows.filter((row) => row.commands > 0 || row === source).map((row) => {
      const words = IsolatedWords.text("engineIdsFromOption", { id: new EngineIdLabel(row).text, engine: this.choices.label(row.engine), version: row.resolvedVersion || "—" }, { n: row.commands });
      return `<option dir="auto" value="${escapeHtml(row.number)}"${row === source ? " selected" : ""}>${escapeHtml(words)}</option>`;
    }).join("") + (from && !source ? `<option value="${escapeHtml(from)}" selected>${escapeHtml(from)}</option>` : "");
    const hint = source ? `<p class="engine-id-note" dir="auto" data-t="engine-id-from-hint">${IsolatedWords.html("engineIdsFromHint", { id: source.number }, { n: source.commands })}</p>` : "";
    return `<label><span dir="auto">${escapeHtml(t("engineIdsFrom"))}</span><select data-engine-id-field="from" data-t="engine-id-from">`
      + `<option dir="auto" value=""${from ? "" : " selected"}>${escapeHtml(t("engineIdsFromEmpty"))}</option>${options}</select></label>${hint}`
      + `<p class="engine-id-note" dir="auto">${escapeHtml(t("engineIdsNumberNote"))}</p>`;
  }

  /** «What moves»: the reading of the controller, drawn as the rows the owner asked for; a reading on its way or refused says so. */
  movesHtml() {
    const row = (head, words, state = "") => `<div class="engine-id-move${state ? ` is-${state}` : ""}"><b dir="auto">${escapeHtml(head)}</b><span dir="auto">${words}</span></div>`, say = (key) => escapeHtml(t(key));
    const no = this.refusal || this.unread;
    if (no) return no.html('data-t="engine-id-error"');
    if (!this.moves) return `<p class="engine-id-note" dir="auto" data-t="engine-id-moves" data-t-state="reading">${say("engineIdsMoveReading")}</p>`;
    const moves = this.moves, was = this.ids.row(this.form.number);
    const rows = [];
    if (was) rows.push(row(t("engineIdsMoveWas"), `${this.ruleHtml(was)} <span class="engine-id-arrow">${CaravanIcon.html("next")}</span> ${this.ruleHtml(moves)}`));
    if (was) {
      const cells = moves.assemblies.length;
      rows.push(row(t("engineIdsMoveAssemblies", { n: cells }), cells ? say("engineIdsMoveAssembliesNote") + EngineIdWindows.cellsHtml(moves.assemblies) : say("engineIdsMoveNoAssemblies")));
      const commands = moves.commands.length;
      rows.push(row(t("engineIdsMoveCommands", { n: commands }), commands ? IsolatedWords.html("engineIdsMoveCommandsNote", { id: was.number }, { n: commands }) : say("engineIdsMoveNoCommands")));
      if (moves.engineChanged && commands) {
        rows.push(row(t("engineIdsMoveWarn"), IsolatedWords.html("engineIdsMoveWarning", { id: was.number, old: this.choices.label(was.engine), engine: this.choices.label(moves.engine) }), "bad"));
      }
    }
    const machines = moves.missingMachines.map((one) => one.name || one.hostId), missing = machines.length > 0;
    // An ID with no version has nothing to be missing: «on every machine» would claim what nobody checked.
    if (moves.resolvedVersion) {
      const lacking = () => (was ? IsolatedWords.html("engineIdsMoveMissingOn", { machines, id: new EngineIdLabel(was).text }) : IsolatedWords.html("engineIdsMoveMissingNew", { machines }));
      rows.push(row(t("engineIdsMoveMissing"), missing ? lacking() : say("engineIdsMoveMissingNone"), missing ? "bad" : ""));
    }
    // A new ID of an engine with no version moves nothing and lacks nothing: no head over an empty block.
    if (!rows.length) return "";
    return `<div class="engine-id-moves" data-t="engine-id-moves" data-t-state="read"><h3 dir="auto">${say("engineIdsMoves")}</h3>${rows.join("")}</div>`;
  }

  /** «Basalt 0.5.5 by package», as a person reads a rule: of an engine ID, or of what it becomes. */
  ruleHtml({ engine, version, resolvedVersion }) {
    const rule = { package: "engineIdsRulePackage", exact: "engineIdsRuleExact" }[version?.kind];
    return `<bdi>${escapeHtml(`${this.choices.label(engine)} ${resolvedVersion || t("engineIdsNoVersion")}${rule ? ` ${t(rule)}` : ""}`)}</bdi>`;
  }

  formHtml() {
    const { form, adding } = this, question = adding ? `<p class="engine-id-adding" dir="auto" data-t="engine-id-adding">${escapeHtml(adding.question)}</p>` : "";
    if (this.made) return this.unaddedHtml() + question;
    const name = this.isNew ? `<label><span dir="auto">${escapeHtml(t("engineIdsFieldName"))}</span><input data-engine-id-field="name" data-t="engine-id-name-field" maxlength="40" value="${escapeHtml(form.name)}" placeholder="${escapeHtml(t("engineIdsNamePlaceholder"))}"></label>` : "";
    return `<div class="engine-id-two"><label><span dir="auto">${escapeHtml(t("engineIdsFieldEngine"))}</span><select data-engine-id-field="engine" data-t="engine-id-engine">${this.engineOptions()}</select></label>${name}</div>`
      + this.versionHtml() + (this.isNew ? this.fromHtml() : "") + this.movesHtml() + question;
  }

  /** The ID stands, and its engine is not the caravan's: what the window has left to do. */
  unaddedHtml() {
    return `<p class="alias-refusal" role="alert" dir="auto" data-t="engine-id-unadded">${IsolatedWords.html("engineIdsAddFailed", this.unadded)}</p>`;
  }

  formFoot() {
    const label = this.adding?.agree || (this.isNew ? t("engineIdsCreate") : t("engineIdsReassignDo", { id: this.form.number }));
    return EngineIdWindows.cancelHtml() + new Button({ kind: "main", text: label, disabled: !this.canWrite(), attrs: 'dir="auto" data-engine-id-write="" data-t="engine-id-write"' }).html();
  }

  /** Whether the write can be asked now: the form is whole, what it moves was read, and no write is on its way. */
  canWrite() { return this.form.ready && this.seen && !this.refusal && !this.ids.busy && !this.writing; }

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
    if (field === "name") {
      this.form.name = String(target.value ?? "");
      // The caravan refused the form as it was sent. What the form moves was read and does not hang on its name, so the write is open again.
      if (this.refusal && !this.refusal.unanswered) { this.refusal = null; this.repaint(); }
      return;
    }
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
    const { done, answer, refusal } = await this.send("put", this.form.body({ making: this.isNew }));
    if (done) return answer.engineId.number;
    if (this.stands(dialog, refusal)) { this.refusal = refusal; this.repaint(); }
    return "";
  }

  // ── «Name…» ──────────────────────────────────────────────────────────────────────────────────────────

  openName(number) {
    const row = this.ids.row(number);
    if (!row) return;
    // What a window shut meanwhile still reads is not this one's: its answer would draw the field anew under the person's typing.
    this.form = new EngineIdForm({ number, name: row.name || "" }); this.refusal = null; this.token++;
    this.draw = () => ({ body: this.nameHtml() });
    this.win.open({ title: t("engineIdsNameTitle", { id: number }), hook: "engine-id-name", closeHook: "engine-id-name-close", cls: "engine-id-window is-small",
      ...this.draw(), foot: this.nameFoot(),
      click: (target) => this.nameClicked(target), input: (target) => this.formTyped(target) });
    this.win.find('[data-engine-id-field="name"]')?.focus?.();
  }

  nameHtml() {
    const number = this.form.number;
    return `<label><span dir="auto">${escapeHtml(t("engineIdsNameField"))}</span><input data-engine-id-field="name" data-t="engine-id-name-field" maxlength="40" value="${escapeHtml(this.form.name)}" placeholder="${escapeHtml(t("engineIdsNameNone"))}"></label>`
      + `<p class="engine-id-note" dir="auto">${IsolatedWords.html("engineIdsNameHint", { id: number })}</p>${this.refusedHtml()}`;
  }

  nameFoot() {
    return new Button({ kind: "quiet", text: t("engineIdsNameClear"), attrs: 'dir="auto" data-engine-id-name-clear="" data-t="engine-id-name-clear"' }).html()
      + EngineIdWindows.cancelHtml() + new Button({ kind: "main", text: t("save"), attrs: 'dir="auto" data-engine-id-name-save="" data-t="engine-id-name-save"' }).html();
  }

  nameClicked(target) {
    if (target.closest("[data-engine-id-name-clear]")) { this.form.name = ""; this.saveName(); }
    else if (target.closest("[data-engine-id-name-save]")) this.saveName();
  }

  saveName() { return this.ask("put", { number: this.form.number, name: this.form.name.trim() || null }); }

  // ── «Delete» ─────────────────────────────────────────────────────────────────────────────────────────

  /** The question, or the refusal that names the assemblies the ID has (the controller names them in the preview of the ID as it stands). */
  async openDelete(number) {
    const row = this.ids.row(number), mine = ++this.token;
    if (!row) return;
    const label = new EngineIdLabel(row);
    let cells = [];
    try { cells = (await this.ids.preview({ number })).assemblies || []; } catch { cells = []; }
    // Meanwhile the person asked it of another ID, or opened another window: this question does not stand over it.
    if (mine !== this.token || [...this.doc.querySelectorAll("dialog")].some((one) => one.open)) return;
    // A reading that failed does not say the ID is free: the count the list gave stands (an absence is not drawn as «no assemblies»).
    const held = cells.length || row.assemblies;
    if (held) {
      this.win.open({ title: t("engineIdsHeldTitle", { id: label.text }), hook: "engine-id-delete-held", closeHook: "engine-id-delete-held-close", cls: "engine-id-window is-small",
        body: this.heldHtml(row, cells, held), foot: new Button({ kind: "main", text: t("engineIdsHeldOk"), attrs: 'dir="auto" data-win-close' }).html() });
      return;
    }
    this.refusal = null;
    this.draw = () => ({ body: this.deleteHtml(row) });
    this.win.open({ title: t("engineIdsDeleteTitle", { id: label.text }), hook: "engine-id-delete", closeHook: "engine-id-delete-close", cls: "engine-id-window is-small",
      ...this.draw(), foot: this.deleteFoot(row), click: (target) => this.deleteClicked(target, row) });
  }

  heldHtml(row, cells, held) {
    return `<div class="engine-id-refuse" dir="auto" data-t="engine-id-held"><b>${escapeHtml(t("engineIdsHeldHead", { n: held }))}</b>${cells.length ? EngineIdWindows.cellsHtml(cells) : ""}</div>`
      + `<p dir="auto">${IsolatedWords.html("engineIdsHeldSteps", { id: row.number })}</p><ol dir="auto"><li>${escapeHtml(t("engineIdsHeldStep1"))}</li><li>${escapeHtml(t("engineIdsHeldStep2"))}</li></ol>`
      + (row.commands ? `<p class="engine-id-note" dir="auto">${escapeHtml(t("engineIdsHeldCommands", { n: row.commands }))}</p>` : "");
  }

  deleteHtml(row) {
    return `<p dir="auto">${escapeHtml(t("engineIdsDeleteBody"))}${row.commands ? ` ${escapeHtml(t("engineIdsDeleteCommands", { n: row.commands }))}` : ""}</p>`
      + EngineIdLaunchView.goes([row]).map((words) => `<p dir="auto">${words}</p>`).join("") + this.staysHtml(row)
      + `<p class="engine-id-note" dir="auto">${IsolatedWords.html("engineIdsDeleteNumber", { id: row.number })}</p>${this.refusedHtml()}`;
  }

  /** What the machines keep of the engine once its last ID is deleted, and how the engine comes back to the table, which has no row of it then; "" where it has
   *  another ID, or no machine is known to keep a folder of it. */
  staysHtml(row) {
    const folders = this.ids.rows.some((one) => one.engine === row.engine && one.rowId !== row.rowId) ? [] : this.choices.folders(row.engine);
    const machines = [...new Set(folders.map((one) => one.machine))];
    return folders.length ? `<p dir="auto">${IsolatedWords.html("engineIdsDeleteLast", { machines, button: t("engineIdsNew") }, { n: folders.length })}</p>` : "";
  }

  deleteFoot(row) {
    return EngineIdWindows.cancelHtml() + new Button({ kind: "danger", text: t("engineIdsDeleteDo", { id: row.number }), attrs: 'dir="auto" data-engine-id-delete-do="" data-t="engine-id-delete-do"' }).html();
  }

  deleteClicked(target, row) {
    if (target.closest("[data-engine-id-delete-do]")) this.remove(row);
  }

  remove(row) { return this.ask("remove", { number: row.number }); }
}
