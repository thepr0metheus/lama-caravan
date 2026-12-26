import { CaravanIcon } from "./caravan-icons.js";
// The window of a saved set: which settings it holds, and with what values. It never creates a cell. Its rows are the caravan's aliases
// (#651 step 5.4c: a set is values by alias ID): for a set of one engine, the aliases with a command on its engine ID; for a set of no
// engine, every alias. Each is typed by its template and the choices of its command.
import { appConfirm, appConfirmTyped } from "./dialogs.js";
import { BuildAliasValues } from "./build-values.js";
import { LaunchCards } from "./launch-cards.js";
import { HiddenWords } from "./hidden-words.js";
import { t } from "./i18n.js";
import { escapeHtml, toast } from "./utils.js";

export class LaunchSetEditor {
  /** `catalog` () → the page's reading of the aliases (an AliasCatalog), null while it is not read. */
  constructor({ doc, catalog = () => null, write, reload, admin }) {
    Object.assign(this, { doc, catalog, write, reload, admin });
    this.dialog = null; this.busy = false;
  }

  static id(prefix = "s") { return prefix + "-" + globalThis.crypto.randomUUID(); }
  async rename({ name, apply }) { return this.open({ mode: "name", values: {}, name, apply }); }

  async open({ set = null, values = {}, omitted = [], model = "", maker = false, mode = "set", runner = "", apply = null, base = null, name = "", saved = null } = {}) {
    if (mode === "set" && !this.admin() || this.busy || this.dialog?.open) return false;
    if (maker && !(await appConfirmTyped(t("launchMakerConfirm", { model }), model, { danger: false, from: this.doc.activeElement }))) return false;
    const scope = set?.engine || base?.engine;
    runner = scope || runner;
    Object.assign(this, { mode, runner, apply, base, saved });
    this.row = set ? structuredClone(set) : { id: LaunchSetEditor.id(), source: maker ? "maker" : "owner", model: maker ? model : undefined, name: maker ? model : name, values };
    this.confirm = maker ? model : "";
    const catalog = this.catalog();
    this.aliasCatalog = catalog;
    this.number = catalog && runner ? catalog.buildId("", runner) : "";
    this.entries = catalog ? BuildAliasValues.inOrder(catalog, catalog.aliases.filter((alias) => !scope || !!alias.commands?.[this.number])) : [];
    const dialog = this.doc.createElement("dialog");
    this.dialog = dialog; dialog.className = "launch-editor";
    dialog.setAttribute("data-t", "launch-set-editor");
    const title = mode === "name" ? "launchRename" : set ? "launchEditSet" : Object.keys(values).length ? "launchSaveAs" : "launchNewSet";
    const names = '<label class="launch-editor-name">' + escapeHtml(t("launchSetName")) + (maker ? "" : ' <small>' + escapeHtml(t("launchNameOptional")) + "</small>")
      + '<input name="name" maxlength="80" value="' + escapeHtml(this.row.name) + '"' + (maker ? " readonly" : "") + ' placeholder="' + escapeHtml(t("launchNameAutomatic")) + '" data-t="launch-set-name"></label>';
    const groups = [...new Set(this.entries.map(entry => entry.group))];
    const filters = mode === "name" ? "" : '<input type="search" class="launch-editor-search" data-set-search aria-label="' + escapeHtml(t("launchFindParams")) + '" placeholder="' + escapeHtml(t("launchFindParams")) + '"><nav class="launch-editor-groups" aria-label="' + escapeHtml(t("launchParamGroups")) + '">'
      + [["", t("paramsAll")], ...groups.map(group => [group, catalog.groupName(group)])].map(([key, label]) => '<button type="button" data-set-group="' + escapeHtml(key) + '" aria-pressed="' + (key === "") + '">' + escapeHtml(label) + "</button>").join("") + "</nav>";
    dialog.innerHTML = '<form><header><h2>' + (title === "launchNewSet" ? CaravanIcon.html("add") + " " : "") + escapeHtml(t(title)) + '</h2><button type="button" data-set-cancel aria-label="' + escapeHtml(t("close")) + `">${CaravanIcon.html("close")}</button></header>`
      + names + filters + (mode === "name" ? "" : '<div class="launch-set-values">' + this.entries.map(entry => this.input(entry)).join("") + "</div>")
      + (catalog || mode === "name" ? "" : '<p class="launch-warning">' + escapeHtml(t("launchAliasesUnread")) + "</p>")
      + (omitted.length ? '<p class="launch-warning">' + escapeHtml(t("launchOmitted", { fields: omitted.join(", ") })) + "</p>" : "")
      + '<p class="launch-error" role="alert"></p><footer><small data-set-count></small><button type="button" data-set-cancel>' + escapeHtml(t("cancel")) + "</button>"
      + (base?.id ? '<button type="submit" data-set-update>' + escapeHtml(t("launchUpdateSet", { name: LaunchCards.name(base) })) + "</button>" : "")
      + '<button type="submit" data-t="launch-set-save">' + escapeHtml(t("save")) + "</button></footer></form>";
    this.doc.body.appendChild(dialog);
    dialog.addEventListener("submit", event => { event.preventDefault(); this.save(!!event.submitter?.hasAttribute("data-set-update")); });
    dialog.addEventListener("click", event => {
      if (event.target.closest("[data-set-cancel]")) this.close();
      const group = event.target.closest("[data-set-group]");
      if (group) { this.group = group.dataset.setGroup; this.filter(); }
    });
    dialog.addEventListener("cancel", event => { event.preventDefault(); this.close(); });
    dialog.addEventListener("input", event => {
      if (event.target.matches("[data-set-search]")) this.filter();
      else { this.dirty = true; this.inclusions(); }
    });
    this.group = ""; this.dirty = false; this.inclusions();
    dialog.showModal(); dialog.querySelector('[name="name"]')?.focus();
    return true;
  }

  /** The choices alias `alias` takes: its command's on the engine ID of the set; for a set of no engine, every command's. */
  choices(alias) {
    const commands = this.number ? [alias.commands?.[this.number]] : Object.values(alias.commands || {});
    return [...new Set(commands.flatMap((command) => (Array.isArray(command?.choices) ? command.choices : [])))];
  }

  input(entry) {
    const included = Object.hasOwn(this.row.values, entry.id), value = this.row.values[entry.id];
    const label = String(entry.name || entry.id);
    const attrs = 'data-set-value="' + escapeHtml(entry.id) + '" aria-label="' + escapeHtml(label) + '"';
    const template = entry.template || {};
    const choices = this.choices(entry);
    let input;
    // A value hidden from its reader stands in words whatever its kind: a switch or a number would say another value in its place (issue #772).
    if (HiddenWords.among(value)) {
      input = '<input ' + attrs + ' type="text" value="' + escapeHtml(value) + '">';
    } else if (template.type === "boolean") {
      input = '<select ' + attrs + '><option value="true"' + (value === true ? " selected" : "") + ">" + escapeHtml(t("enabled")) + '</option><option value="false"' + (value === false ? " selected" : "") + ">" + escapeHtml(t("disabled")) + "</option></select>";
    } else if (choices.length) {
      const options = value !== undefined && !choices.includes(String(value)) ? [String(value), ...choices] : choices;
      input = '<select ' + attrs + ">" + options.map(word => '<option value="' + escapeHtml(word) + '"' + (word === String(value ?? "") ? " selected" : "") + ">" + escapeHtml(word) + "</option>").join("") + "</select>";
    } else {
      const numeric = template.type === "number";
      const bound = (key, said) => (numeric && Number.isFinite(said) ? ' ' + key + '="' + said + '"' : "");
      input = '<input ' + attrs + ' type="' + (numeric ? "number" : "text") + '"' + (numeric ? ' step="' + (template.integer ? "1" : "any") + '"' : "")
        + bound("min", template.min) + bound("max", template.max) + ' value="' + escapeHtml(String(value ?? "")) + '">';
    }
    return '<div class="launch-set-value" data-set-id="' + escapeHtml(entry.id) + '" data-set-category="' + escapeHtml(entry.group) + '"><label><input type="checkbox" data-set-include="' + escapeHtml(entry.id) + '"' + (included ? " checked" : "") + '><span>' + escapeHtml(label) + "</span></label>" + input
      + "<small>" + escapeHtml(String(entry.comment || "")) + "</small></div>";
  }

  inclusions() {
    let count = 0;
    for (const item of this.dialog.querySelectorAll("[data-set-id]")) {
      const check = item.querySelector("[data-set-include]"), input = item.querySelector("[data-set-value]");
      input.disabled = !check.checked;
      input.required = check.checked;
      item.classList.toggle("is-selected", check.checked);
      if (check.checked) count++;
    }
    const countEl = this.dialog.querySelector("[data-set-count]");
    if (countEl) countEl.textContent = this.mode === "name" ? "" : t("launchSelectedCount", { n: count });
    if (this.mode !== "name") for (const button of this.dialog.querySelectorAll('[type="submit"]')) button.disabled = !count;
  }

  filter() {
    const query = this.dialog.querySelector("[data-set-search]").value.trim().toLocaleLowerCase();
    for (const item of this.dialog.querySelectorAll("[data-set-id]")) {
      const entry = this.entries.find(entry => entry.id === item.dataset.setId);
      item.hidden = !!this.group && entry.group !== this.group || !(String(entry.name || entry.id) + " " + String(entry.comment || "")).toLocaleLowerCase().includes(query);
    }
    for (const button of this.dialog.querySelectorAll("[data-set-group]")) button.setAttribute("aria-pressed", String(button.dataset.setGroup === this.group));
  }

  readValues() {
    const values = {};
    for (const entry of this.entries) {
      const include = [...this.dialog.querySelectorAll("[data-set-include]")].find(el => el.dataset.setInclude === entry.id);
      if (!include?.checked) continue;
      const raw = [...this.dialog.querySelectorAll("[data-set-value]")].find(el => el.dataset.setValue === entry.id)?.value ?? "";
      const type = HiddenWords.among(raw) ? "text" : entry.template?.type;
      values[entry.id] = type === "boolean" ? raw === "true" : type === "number" ? (raw.trim() ? Number(raw) : null) : raw;
    }
    return values;
  }

  async save(update = false) {
    if (this.busy) return false;
    const naming = this.mode === "name", values = naming ? {} : this.readValues();
    this.busy = true;
    this.working(true);
    this.dialog.querySelector('[type="submit"]').disabled = true;
    try {
      const name = this.dialog.querySelector('[name="name"]').value.trim();
      if (naming) { await this.apply(name); this.destroy(); return true; }
      const row = update && this.base ? { ...this.base, values, name } : { ...this.row, values, name };
      const result = await this.write("/api/launch-sets/put", { ...row, confirm: this.confirm });
      await this.saved?.(result?.set || row);
      this.destroy(); await this.reload(result?.set?.id || row.id); return true;
    } catch (error) {
      this.dialog.querySelector(".launch-error").textContent = error.message; return false;
    } finally {
      this.busy = false;
      this.working(false);
      const submit = this.dialog?.querySelector('[type="submit"]');
      if (submit) submit.disabled = false;
    }
  }

  working(on) {
    if (on) this.frozen = [...(this.dialog?.querySelectorAll?.("input, select, button") || [])].map(input => [input, input.disabled]);
    for (const [input, disabled] of this.frozen || []) input.disabled = on || disabled;
    if (!on) this.frozen = [];
  }

  async close() {
    if (this.busy) return;
    if (this.dirty) {
      this.dialog?.close();
      if (!(await appConfirm(t("launchDiscardDraft"), { from: this.doc.activeElement }))) { this.dialog?.showModal(); return; }
    }
    this.destroy();
  }

  destroy() { this.dialog?.close(); this.dialog?.remove(); this.dialog = null; this.dirty = false; }

  async remove(set) {
    if (!this.admin() || !(await appConfirm(t("launchDeleteSet", { name: LaunchCards.name(set) }), { from: this.doc.activeElement }))) return false;
    try { await this.write("/api/launch-sets/remove", { id: set.id }); await this.reload(); return true; }
    catch (error) { toast(error.message); return false; }
  }

  async restore(set, values) {
    if (!this.admin() || !(await appConfirm(t("launchRestoreMaker"), { from: this.doc.activeElement }))) return false;
    try { await this.write("/api/launch-sets/put", { ...set, values, confirm: set.model }); await this.reload(set.id); return true; }
    catch (error) { toast(error.message); return false; }
  }
}
