import { CaravanIcon } from "./caravan-icons.js";
// The alias editor at the right of /params (#649, mockup a5): the name, the alias ID, the group, the comment, the system role, the type
// of the value and, for each engine ID the alias is written for, one command. It is both the view and the place to change: what a person
// types goes into the `AliasDraft`, and nothing is stored before «Save». The editor draws; the page does every write and every read.
// A viewer sees the same pane with its fields off and no buttons.
import { AliasCatalog } from "./alias-catalog.js";
import { AliasCommandText } from "./alias-command-text.js";
import { AliasRefusal } from "./alias-refusal.js";
import { AliasDraft } from "./alias-draft.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { ParamsList } from "./params-list.js";
import { AliasTypeTiles } from "./alias-type-tiles.js";
import { AliasValuesPane } from "./alias-values-pane.js";
import { Button, Icon, Tabs } from "./ui-parts.js";
import { errorWords, t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class AliasEditor {
  /** The hooks of the fields that are many of one kind, each written whole (the registry of hooks reads them as they stand). */
  static HOOKS = { min: "alias-number-min", max: "alias-number-max", unit: "alias-number-unit", line: "alias-command-line", on: "alias-command-on", off: "alias-command-off" };

  constructor({ catalog, engines, admin }) {
    Object.assign(this, { catalog, engines, admin });
    this.draft = null; this.tab = ""; this.message = ""; this.sample = ""; this.busy = false;
    this.values = new AliasValuesPane(this);
  }

  /** The rows of the notes of the values (#692): typed into the draft, pressed, and what stops «Save» in them. */
  notesInput(el) { this.values.input_(el); }
  notesPress(button) { return this.values.press(button); }
  problemHtml() { return this.values.problemHtml(); }
  get notesWrong() { return !!this.draft?.noteProblem; }

  /** The draft `draft` stands in the pane; the first engine ID it has a command for is the tab shown. */
  open(draft) { this.modelPath = ""; this.probe = null; this.draft = draft; this.tab = this.tabs[0] || ""; this.message = ""; this.sample = ""; }
  close() { this.draft = null; this.tab = ""; this.message = ""; }

  // ── what the page asks of the pane ──────────────────────────────────────────────────────────────────

  /** The engine IDs the alias has a tab for, in the order of the engine IDs block of /engines (the controller's order of `engineIds`),
   *  not the order of the keys of its commands. A tab of an ID the controller no longer lists comes last. */
  get tabs() {
    const d = this.draft, known = this.catalog.engineIds.map((row) => row.number);
    return [...known.filter((number) => d.tabs.includes(number)), ...d.tabs.filter((number) => !known.includes(number))];
  }

  /** The words of an engine ID's lead: «E1 · llama.cpp v1.1.0». */
  engineWords(row) {
    const engine = this.engines.find((one) => one.id === row.engine);
    const name = engine ? EngineGroups.label(engine) : row.engine || t("paramsEngineNone");
    return { name, version: row.resolvedVersion || t("paramsVersionNone") };
  }

  /** The value an example line is made from: the one the person typed, else one that fits the type. */
  sampleValue() {
    if (this.sample !== "") return this.sample;
    const d = this.draft;
    if (d.type === "number") return String(d.number.min !== "" ? d.number.min : 1);
    if (d.type === "file") return `model${(d.extensions.split(/[\s,]+/).filter(Boolean)[0]) || ".gguf"}`;
    if (d.type === "list") return (d.typed[this.tab]?.choices || [])[0] || "value";
    return "text";
  }

  /** What is wrong with the command typed for engine ID `number`, said before «Save» (the controller still has the last word). */
  notes(number) {
    const d = this.draft, typed = d.typed[number] || {}, row = this.catalog.engineId(number);
    const out = [];
    const lines = d.type === "boolean" ? [typed.on || "", typed.off || ""] : [typed.line || ""];
    lines.forEach((line) => {
      const words = AliasCommandText.split(line);
      if (!words.length) return;
      if (d.type === "boolean" && AliasCommandText.hasValue(words)) out.push(t("paramsNoteBooleanValue"));
      if (d.type !== "boolean" && !AliasCommandText.hasValue(words)) out.push(t("paramsNoteNeedValue"));
      if (!words[0].startsWith("-")) out.push(t("paramsNoteNeedFlag"));
      for (const word of words) {
        const flag = AliasCommandText.flag(word);
        if (flag && (row?.reservedFlags || []).includes(flag)) out.push(t("paramsNoteReserved", { flag }));
      }
    });
    const need = d.role ? this.catalog.roleTemplate(d.role)?.requiredChoices : null;     // words the controller requires in the list of this role (lazy-mode: on, off)
    if (d.type === "list" && need?.length && AliasCommandText.store(d.type, typed)) {
      const left = need.filter((word) => !(typed.choices || []).includes(word));
      if (left.length) out.push(t("paramsNoteRoleChoices", { role: AliasCatalog.roleName(d.role), choices: left.join(", ") }));
    }
    return [...new Set(out)];
  }

  /** Whether the tab of `number` holds a command that passes the checks here. */
  tabOk(number) {
    return !!AliasCommandText.store(this.draft.type, this.draft.typed[number] || {}) && this.notes(number).length === 0;
  }

  // ── drawing ─────────────────────────────────────────────────────────────────────────────────────────

  /** A role, held or chosen and not yet saved, fixes the type and the whole-number rule of the number. */
  get locked() { return !!this.draft?.role; }

  /** The outer bounds a number role gives, `{min, max}`, or null where the draft has no number role. */
  get roleBounds() {
    const d = this.draft, template = d?.role && d.type === "number" ? this.catalog.roleTemplate(d.role) : null;
    return template?.type === "number" ? template : null;
  }

  /** Whether a bound is empty or outside the role's bounds: the controller refuses it, so «Save» waits (an alias narrows the bounds, never widens them). */
  get boundsWrong() {
    const bounds = this.roleBounds;
    return !!bounds && !(AliasDraft.within(this.draft.number.min, bounds) && AliasDraft.within(this.draft.number.max, bounds));
  }

  /** What the person is told about the bounds under the fields: the room the role leaves, in red when a bound is outside it. */
  boundsHtml() {
    const bounds = this.roleBounds;
    if (!bounds) return "";
    const words = { role: AliasCatalog.roleName(this.draft.role), min: bounds.min, max: bounds.max };
    return `<p class="alias-hint${this.boundsWrong ? " alias-bad" : ""}" data-t="alias-number-locked" data-t-state="${this.boundsWrong ? "outside" : "inside"}">${escapeHtml(t(this.boundsWrong ? "paramsNumRoleBounds" : "paramsNumLocked", words))}</p>`;
  }

  html() {
    const d = this.draft;
    if (!d) return `${this.messageHtml()}<div class="params-card-empty" data-t="alias-editor-empty">${t(this.catalog.empty ? "paramsPickEmpty" : "paramsPick", {}, true)}</div>`;
    const state = !this.admin ? "viewer" : d.isNew ? "new" : d.dirty ? "dirty" : "clean";
    return `<section class="alias-editor" data-t="alias-editor" data-t-state="${state}">${this.headHtml()}${this.messageHtml()}${this.bodyHtml()}${this.footHtml()}</section>`;
  }

  off() { return this.admin ? "" : " disabled"; }

  headHtml() {
    const d = this.draft;
    const idFrame = d.isNew
      ? `<span class="alias-id-frame is-new" data-t="alias-id-frame">${escapeHtml(t("paramsIdNew"))}</span>`
      : `<button type="button" class="alias-id-frame" data-alias-copy="${escapeHtml(d.id)}" title="${escapeHtml(t("paramsCopyId"))}" aria-label="${escapeHtml(t("paramsCopyId"))}" data-t="alias-id-frame">`
        + `<code>${escapeHtml(d.id)}</code><span data-t="alias-id-copy" aria-hidden="true">${Icon.svg("copy", 14)}</span></button>`;
    const groups = this.catalog.groups.map((g) => `<option value="${escapeHtml(g.id)}"${g.id === d.group ? " selected" : ""}>${escapeHtml(this.catalog.groupName(g.id))}</option>`).join("");
    const noGroup = d.group ? "" : `<option value="" selected>${escapeHtml(t("paramsGroupPick"))}</option>`;
    return `<header class="alias-head"><label class="alias-name"><span>${escapeHtml(t("paramsFieldName"))}</span>`
      + `<input type="text" maxlength="80" value="${escapeHtml(d.name)}" data-alias-field="name" data-t="alias-name"${this.off()}></label>`
      + `${idFrame}<label class="alias-group"><span>${escapeHtml(t("paramsFieldGroup"))}</span><select data-alias-field="group" data-t="alias-group-select"${this.off()}>${noGroup}${groups}</select></label></header>`
      + `<div class="alias-comment-row"><label class="alias-comment"><span>${escapeHtml(t("paramsFieldComment"))}</span>`
      + `<textarea rows="2" maxlength="4000" required data-alias-field="comment" data-t="alias-comment" placeholder="${escapeHtml(t("paramsCommentHint"))}"${this.off()}>${escapeHtml(d.comment)}</textarea></label>`
      + `${this.roleHtml()}</div>`;
  }

  roleHtml() {
    const d = this.draft, held = d.heldRole;
    const free = this.catalog.freeRoles;
    const options = held
      ? `<option value="${escapeHtml(held)}" selected>${escapeHtml(AliasCatalog.roleName(held))}</option>`
      : `<option value=""${d.role ? "" : " selected"}>${escapeHtml(t("paramsRoleNo"))}</option>`
        + free.map((role) => `<option value="${escapeHtml(role)}"${role === d.role ? " selected" : ""}>${escapeHtml(AliasCatalog.roleName(role))}</option>`).join("");
    const move = held && this.admin ? new Button({ kind: "quiet", text: t("paramsRoleMove"), attrs: 'data-alias-role-move="" data-t="alias-role-move"' }).html() : "";
    const does = d.role ? `<small class="alias-role-does" data-t="alias-role-does">${escapeHtml(AliasCatalog.roleDoes(d.role))}</small>` : "";
    return `<div class="alias-role"><label><span>${escapeHtml(t("paramsFieldRole"))}</span>`
      + `<select data-alias-field="role" data-t="alias-role"${held || !this.admin ? " disabled" : ""}>${options}</select></label>${move}${does}</div>`;
  }

  // Keep a refusal in the language of the controller until the open form is drawn.
  get message() { return this.notice instanceof AliasRefusal ? this.notice.html() : this.notice; }
  set message(value) { this.notice = value; }

  messageHtml() { return this.message ? `<div class="alias-message" data-t="alias-message">${this.message}</div>` : ""; }

  bodyHtml() {
    const d = this.draft;
    const tiles = new AliasTypeTiles({ type: d.type, locked: this.locked, admin: this.admin }).html();
    const lock = this.locked ? `<p class="alias-hint" data-t="alias-type-locked">${escapeHtml(t("paramsTypeLocked", { role: AliasCatalog.roleName(d.role) }))}</p>` : "";
    return `<div class="alias-block" data-t="alias-type-block"><h3>${escapeHtml(t("paramsFieldType"))}</h3>${tiles}${lock}${this.templateHtml()}</div>`
      + this.partHtml()
      + this.valuesHtml()
      + `<div class="alias-block" data-t="alias-commands">${this.commandsHtml()}</div>`;
  }

  /** The block of the notes of the values, above the commands; a list has its rows in the tabs, so it has the problem line only. */
  valuesHtml() {
    return `<div class="alias-block" data-alias-values="" data-t="alias-values">${this.values.html()}<div data-alias-notes-problem="">${this.problemHtml()}</div></div>`;
  }

  partHtml() {
    const d = this.draft, off = this.off();
    if (!["number", "list"].includes(d.type)) return "";
    const toggle = `<label class="alias-part-toggle"><input type="checkbox" data-alias-field="is-part"${d.part ? " checked" : ""}${off}>${escapeHtml(t("trainFilePart"))}</label>`;
    if (!d.part) return toggle;
    const unit = d.type !== "number" ? "" : `<label>${escapeHtml(t("paramsNumUnit"))}<select data-alias-field="part-unit"${off}><option value="">—</option><option value="ГиБ"${d.part.unit ? " selected" : ""}>${escapeHtml(t("trainGib", { n: "" }).trim())}</option></select></label>`;
    const check = this.admin ? `<div class="alias-check"><label>${escapeHtml(t("trainFile"))}<input data-alias-field="part-model" list="part-models" value="${escapeHtml(this.modelPath || "")}" autocomplete="off"><datalist id="part-models"></datalist></label>`
      + new Button({ kind: "quiet", text: t("trainPreview"), attrs: 'data-check-part=""' }).html()
      + `<output data-part-result aria-live="polite">${escapeHtml(this.result())}</output></div>` : "";
    return `<section class="alias-block">${toggle}<div class="alias-masks"><label>${escapeHtml(t("trainMasks"))}<textarea rows="3" spellcheck="false" data-alias-field="part-masks"${off}>${escapeHtml(d.part.masks.join("\n"))}</textarea></label>${unit}</div>${check}</section>`;
  }

  /** A scan may count matches without knowing their size. A measured zero remains a number. */
  result() {
    const probe = this.probe;
    if (!probe || probe.key !== this.draft.fingerprint() || probe.path !== this.modelPath) return "";
    if (probe.pending) return t("loading");
    if (probe.error || probe.answer?.refusal) return errorWords(probe.error || probe.answer.refusal);
    if (probe.answer?.errors?.length) return probe.answer.errors.map((error) => new AliasRefusal(error).words).join(" ");
    const { pieces, bytes } = probe.answer?.partSize || {};
    const size = bytes == null ? t("trainUnknown") : t("trainGib", { n: Number((bytes / 2 ** 30).toPrecision(4)) });
    return `${pieces == null ? t("trainUnmeasured") : t("trainFound", { n: pieces })} · ${size}`;
  }

  placesHtml(number) {
    const d = this.draft;
    if (!d.part && d.type !== "file") return "";
    const examples = this.result() && this.probe?.answer?.examples?.[number]?.places;
    return AliasCommandText.PLACES.map(({ place, word, key }) => [place, key ? t(key) : word]).map(([place, label]) => {
      const value = AliasCommandText.join(d.typed[number]?.places?.[place]);
      return `<label class="alias-command"><span>${escapeHtml(label)}</span><input type="text" spellcheck="false" data-alias-place="${place}" value="${escapeHtml(value)}"${this.off()}><code data-part-example>${escapeHtml(examples?.[place]?.line || "")}</code></label>`;
    }).join("");
  }

  templateHtml() {
    const d = this.draft, off = this.off(), closed = this.locked ? " disabled" : off;     // a role closes the whole-number rule; the bounds the person narrows inside the role's
    if (d.type === "number") {
      const field = (key, label) => `<label><span>${escapeHtml(t(label))}</span><input type="${key === "unit" ? "text" : "number"}" step="any" value="${escapeHtml(d.number[key])}" data-alias-field="number-${key}" data-t="${AliasEditor.HOOKS[key]}"${off}></label>`;
      const note = `<div data-alias-bounds="">${this.boundsHtml()}</div>`;
      return `<div class="alias-template">${field("unit", "paramsNumUnit")}${field("min", "paramsNumMin")}${field("max", "paramsNumMax")}`
        + `<label class="alias-check"><input type="checkbox" data-alias-field="number-integer" data-t="alias-number-integer"${d.number.integer ? " checked" : ""}${closed}><span>${escapeHtml(t("paramsNumInteger"))}</span></label></div>${note}`;
    }
    if (d.type === "file") {
      return `<div class="alias-template"><label><span>${escapeHtml(t("paramsFileExt"))}</span><input type="text" value="${escapeHtml(d.extensions)}" placeholder=".gguf .bin" data-alias-field="extensions" data-t="alias-extensions"${off}></label></div>`;
    }
    return "";
  }

  commandsHtml() {
    const d = this.draft;
    const head = `<h3>${escapeHtml(t("paramsCommandTabs"))}</h3>`;
    if (!d.type) return `${head}<p class="alias-hint" data-t="alias-commands-wait">${escapeHtml(t("paramsCommandNeedType"))}</p>`;
    return `${head}<div data-alias-tabs="">${this.tabsHtml()}</div><div data-alias-panels="">${this.panelsHtml()}</div>`;
  }

  /** The tabs: one per engine ID of the alias, then «＋». Each says whether its command is whole (✓) or not (!). */
  tabsHtml() {
    const d = this.draft;
    const tabs = this.tabs.map((number) => {
      const row = this.catalog.engineId(number);
      const words = row ? this.engineWords(row) : null;
      return { text: row ? new EngineIdLabel(row).text : number, sub: words ? `${words.name} ${words.version}` : "", countIcon: this.tabOk(number) ? "done" : "warn", on: number === this.tab, attrs: `data-alias-tab="${escapeHtml(number)}" data-t="alias-tab" data-t-state="${this.tabOk(number) ? "ok" : "todo"}"` };
    });
    if (this.admin) tabs.push({ icon: "add", on: false, attrs: `data-alias-tab-add="" title="${escapeHtml(t("paramsTabAdd"))}" data-t="alias-tab-add"` });
    return new Tabs({ label: t("paramsCommandTabs"), tabs, cls: "alias-tabs" }).html();
  }

  panelsHtml() {
    return this.tab && this.tabs.includes(this.tab) ? this.panelHtml(this.tab)
      : `<p class="alias-hint" data-t="alias-commands-none">${t("paramsCommandNone", {}, true)}</p>`;
  }

  /** The panel of one engine ID: who it is, the field of its command and the line it makes. */
  panelHtml(number) {
    const d = this.draft, row = this.catalog.engineId(number), typed = d.typed[number] || {}, off = this.off();
    const words = row ? this.engineWords(row) : { name: "", version: "" };
    const lead = `<p class="alias-lead" data-t="alias-lead">${escapeHtml(t("paramsTabLead", { id: row ? new EngineIdLabel(row).text : number, engine: words.name, version: words.version }))}`
      + ` <a href="/engines#engine-ids" data-t="alias-reassign-link">${CaravanIcon.html("external")} ${escapeHtml(t("paramsReassignLink"))}</a></p>`;
    const remove = this.admin ? new Button({ kind: "danger", text: t("paramsTabRemove", { id: row ? new EngineIdLabel(row).text : number }), attrs: `data-alias-tab-remove="${escapeHtml(number)}" data-t="alias-tab-remove"` }).html() : "";
    const area = (key, label, value, extra = "") => `<label class="alias-command"><span>${escapeHtml(t(label))}</span>`
      + `<input type="text" spellcheck="false" value="${escapeHtml(value)}" data-alias-command="${key}" data-t="${AliasEditor.HOOKS[key]}"${off}${extra}></label>`;
    let fields;
    if (d.type === "boolean") fields = area("on", "paramsCommandOn", typed.on || "") + area("off", "paramsCommandOff", typed.off || "");
    else {
      fields = area("line", "paramsCommand", typed.line || "");
      if (d.type === "list") fields += this.values.choicesHtml(number);
    }
    const insert = d.type !== "boolean" && this.admin
      ? `<div class="alias-insert">${new Button({ kind: "plain", text: t("paramsInsertValue"), attrs: 'data-alias-insert-v="" data-t="alias-insert-v"' }).html()}<span class="alias-hint">${escapeHtml(t("paramsWhyValue"))}</span></div>` : "";
    return `<div class="alias-panel" role="tabpanel" data-t="alias-panel" data-alias-panel="${escapeHtml(number)}">${lead}${fields}${insert}${this.placesHtml(number)}`
      + `<div data-alias-notes="">${this.notesHtml(number)}</div><div data-alias-example="">${this.exampleHtml(number)}</div>${this.copyHtml(number)}<div class="alias-panel-acts">${remove}</div></div>`;
  }

  notesHtml(number) {
    const notes = this.notes(number).map((text) => `<li data-t="alias-note">${escapeHtml(text)}</li>`).join("");
    return notes ? `<ul class="alias-notes" data-t="alias-notes">${notes}</ul>` : "";
  }

  /** Just the line an example makes, for the sample typed so far (the box of the sample keeps the caret). */
  exampleLine(number) {
    const command = AliasCommandText.store(this.draft.type, this.draft.typed[number] || {});
    return command && this.draft.type !== "boolean" ? AliasCommandText.example(this.draft.type, command, this.sampleValue()) : "";
  }

  /** What a person types on the machine's form, and the line it makes: the same rule the controller uses for `{v}`. */
  exampleHtml(number) {
    const d = this.draft, command = AliasCommandText.store(d.type, d.typed[number] || {});
    if (!command) return "";
    if (d.type === "boolean") {
      const ex = AliasCommandText.example("boolean", command);
      return `<div class="alias-example" data-t="alias-example"><span>${escapeHtml(t("paramsExampleOn"))}</span><code>${escapeHtml(ex.on)}</code><span>${escapeHtml(t("paramsExampleOff"))}</span><code>${escapeHtml(ex.off || "—")}</code></div>`;
    }
    if (!AliasCommandText.hasValue(command.words)) return "";
    const value = this.sampleValue();
    return `<div class="alias-example" data-t="alias-example"><label><span>${escapeHtml(t("paramsExampleInput"))}</span>`
      + `<input type="text" value="${escapeHtml(value)}" data-alias-sample="" data-t="alias-sample"></label>`
      + `<div class="alias-example-line"><span>${escapeHtml(t("paramsExampleLine"))}</span><code data-t="alias-example-line">${escapeHtml(AliasCommandText.example(d.type, command, value))}</code></div></div>`;
  }

  /** Whether engine ID `number` has a command in the draft already: copying another command to it would replace that one. */
  replaces(number) { return !!AliasCommandText.store(this.draft.type, this.draft.typed[number] || {}); }

  /** «Copy this command to»: the engine IDs that have a tab already or have none yet. */
  copyHtml(number) {
    const d = this.draft;
    if (!this.admin || !AliasCommandText.store(d.type, d.typed[number] || {})) return "";
    const others = this.catalog.engineIds.filter((row) => row.number !== number);
    if (!others.length) return "";
    const chips = others.map((row) => this.replaces(row.number)
      ? `<button type="button" class="alias-chip is-replace" data-alias-copy-to="${escapeHtml(row.number)}" title="${escapeHtml(t("paramsCopyReplacesHint", { id: new EngineIdLabel(row).text }))}" data-t="alias-copy-to" data-t-state="replaces">${new EngineIdLabel(row).html()} <small>${escapeHtml(t("paramsCopyReplaces"))}</small></button>`
      : `<button type="button" class="alias-chip" data-alias-copy-to="${escapeHtml(row.number)}" data-t="alias-copy-to" data-t-state="free">${new EngineIdLabel(row).html()}</button>`).join("");
    return `<div class="alias-copy" data-t="alias-copy"><span>${escapeHtml(t("paramsCopyTo"))}</span>${chips}</div>`;
  }

  /** The foot: the state, «Undo», «Save», and «Delete alias» — or why a system alias is not deleted. */
  footHtml() {
    const d = this.draft;
    if (!this.admin) return "";
    const missing = d.missing;
    const status = d.isNew ? (missing.length ? t("paramsLeft", { what: missing.map((key) => t(`paramsMissing.${key}`)).join(", ") }) : t("paramsReadyToSave"))
      : d.dirty ? t("paramsUnsaved") : t("paramsAllSaved");
    const save = new Button({ kind: "main", text: t("save"), icon: "save", disabled: !d.dirty || missing.length > 0 || this.boundsWrong || this.notesWrong || this.busy, attrs: 'data-alias-save="" data-t="alias-save"' }).html();
    const undo = new Button({ kind: "plain", text: t("paramsUndo"), disabled: !d.dirty || this.busy, attrs: 'data-alias-undo="" data-t="alias-undo"' }).html();
    const del = d.isNew ? ""
      : d.heldRole ? new Button({ kind: "quiet", icon: "locked", text: t("paramsSystemNoDelete"), attrs: 'data-alias-delete-system="" data-t="alias-delete-system"' }).html()
        : new Button({ kind: "danger", text: t("paramsDelete"), attrs: 'data-alias-delete="" data-t="alias-delete"' }).html();
    return `<footer class="alias-foot" data-t="alias-foot"><span class="alias-state" data-t="alias-state">${escapeHtml(status)}</span>${undo}${save}${del}</footer>`;
  }
}
