import { CaravanIcon } from "./caravan-icons.js";
// One parameter picker for current-launch additions and saved sets. A pick never creates a cell. Its rows are the caravan's aliases
// (#651 step 5.4c: a set is values by alias ID): for a launch or a set of one engine, the aliases with a command on its engine ID; for a
// set of no engine, every alias. Each is typed by its template and the choices of its command.
import { appConfirm, appConfirmTyped } from "./dialogs.js";
import { BuildAliasValues } from "./build-values.js";
import { LaunchCards } from "./launch-cards.js";
import { t } from "./i18n.js";
import { escapeHtml, toast } from "./utils.js";

export class LaunchSetEditor {
  /** `catalog` () → the page's reading of the aliases (an AliasCatalog), null while it is not read. */
  constructor({ doc, catalog = () => null, write, reload, admin, favorites = () => null, onFavorite = () => {} }) {
    Object.assign(this, { doc, catalog, write, reload, admin, favorites, onFavorite });
    this.dialog = null; this.busy = false;
  }

  static id(prefix = "s") { return prefix + "-" + globalThis.crypto.randomUUID(); }
  /** `takes` (alias ID) says which aliases the model of the launch or the cell takes: the host knows the model, the picker only the engine. */
  async choose({ runner, values, takes, apply }) { return this.open({ mode: "add", runner, already: values, takes, apply }); }
  async rename({ name, apply }) { return this.open({ mode: "name", values: {}, name, apply }); }

  async open({ set = null, values = {}, omitted = [], model = "", maker = false, mode = "set", runner = "", already = {}, takes = () => true, apply = null, base = null, name = "", saved = null } = {}) {
    if (mode === "set" && !this.admin() || this.busy || this.dialog?.open) return false;
    if (maker && !(await appConfirmTyped(t("launchMakerConfirm", { model }), model, { danger: false }))) return false;
    const scope = set?.engine || base?.engine;
    runner = scope || runner;
    Object.assign(this, { mode, runner, already, apply, base, saved });
    this.row = set ? structuredClone(set) : { id: LaunchSetEditor.id(), source: maker ? "maker" : "owner", model: maker ? model : undefined, name: maker ? model : name, values };
    this.confirm = maker ? model : "";
    const catalog = this.catalog();
    this.aliasCatalog = catalog;
    this.number = catalog && runner ? catalog.buildId("", runner) : "";
    const scoped = mode === "add" || !!scope;
    // An engine ID that starts from its fields — or an engine with no ID — takes no value of a run (#651 R1, SetOnEngine.why): the picker
    // offers none and says why, rather than a value the launch would then name as not sent.
    const onFields = mode === "add" && !!catalog && catalog.engineId(this.number)?.fromCommands !== true;
    this.entries = catalog && !onFields ? BuildAliasValues.inOrder(catalog, catalog.aliases.filter((alias) => takes(alias.id) && (!scoped || !!alias.commands?.[this.number]))) : [];
    const favorites = mode === "add" ? this.favorites() : null;
    if (favorites) this.entries = favorites.first(this.entries, (entry) => entry.id);
    const dialog = this.doc.createElement("dialog");
    this.dialog = dialog; dialog.className = "launch-editor" + (mode === "add" ? " launch-parameter-picker" : "");
    dialog.setAttribute("data-t", mode === "add" ? "launch-parameter-picker" : "launch-set-editor");
    const title = mode === "add" ? "launchAddParameters" : mode === "name" ? "launchRename" : set ? "launchEditSet" : Object.keys(values).length ? "launchSaveAs" : "launchNewSet";
    const names = mode === "add" ? "" : '<label class="launch-editor-name">' + escapeHtml(t("launchSetName")) + (maker ? "" : ' <small>' + escapeHtml(t("launchNameOptional")) + "</small>")
      + '<input name="name" maxlength="80" value="' + escapeHtml(this.row.name) + '"' + (maker ? " readonly" : "") + ' placeholder="' + escapeHtml(t("launchNameAutomatic")) + '" data-t="launch-set-name"></label>';
    const groups = [...new Set(this.entries.map(entry => entry.group))];
    const filters = mode === "name" ? "" : '<input type="search" class="launch-editor-search" data-set-search aria-label="' + escapeHtml(t("launchFindParams")) + '" placeholder="' + escapeHtml(t("launchFindParams")) + '"><nav class="launch-editor-groups" aria-label="' + escapeHtml(t("launchParamGroups")) + '">'
      + [["", t("paramsAll")], ...groups.map(group => [group, catalog.groupName(group)])].map(([key, label]) => '<button type="button" data-set-group="' + escapeHtml(key) + '" aria-pressed="' + (key === "") + '">' + escapeHtml(label) + "</button>").join("") + "</nav>";
    dialog.innerHTML = '<form><header><h2>' + (title === "launchNewSet" ? CaravanIcon.html("add") + " " : "") + escapeHtml(t(title)) + '</h2><button type="button" data-set-cancel aria-label="' + escapeHtml(t("close")) + `">${CaravanIcon.html("close")}</button></header>`
      + names + filters + (mode === "name" ? "" : '<div class="launch-set-values">' + this.entries.map(entry => this.input(entry)).join("") + "</div>")
      + (catalog || mode === "name" ? "" : '<p class="launch-warning">' + escapeHtml(t("launchAliasesUnread")) + "</p>")
      + (onFields ? '<p class="launch-warning">' + escapeHtml(t("launchSetOnFields")) + "</p>" : "")
      + (omitted.length ? '<p class="launch-warning">' + escapeHtml(t("launchOmitted", { fields: omitted.join(", ") })) + "</p>" : "")
      + '<p class="launch-error" role="alert"></p><footer><small data-set-count></small><button type="button" data-set-cancel>' + escapeHtml(t("cancel")) + "</button>"
      + (base?.id ? '<button type="submit" data-set-update>' + escapeHtml(t("launchUpdateSet", { name: LaunchCards.name(base) })) + "</button>" : "")
      + '<button type="submit" data-t="launch-set-save">' + escapeHtml(t(mode === "add" ? "launchAddParameters" : "save")) + "</button></footer></form>";
    this.doc.body.appendChild(dialog);
    dialog.addEventListener("submit", event => { event.preventDefault(); this.save(!!event.submitter?.hasAttribute("data-set-update")); });
    dialog.addEventListener("click", event => {
      if (event.target.closest("[data-set-cancel]")) this.close();
      const star = event.target.closest("[data-set-star]");
      if (star) this.toggleStar(star);
      const group = event.target.closest("[data-set-group]");
      if (group) { this.group = group.dataset.setGroup; this.filter(); }
    });
    dialog.addEventListener("cancel", event => { event.preventDefault(); this.close(); });
    dialog.addEventListener("input", event => {
      if (event.target.matches("[data-set-search]")) this.filter();
      else { this.dirty = true; this.inclusions(); }
    });
    this.group = ""; this.dirty = false; this.inclusions();
    dialog.showModal(); dialog.querySelector(mode === "add" ? "[data-set-search]" : '[name="name"]')?.focus();
    return true;
  }

  /** The choices alias `alias` takes: its command's on the engine ID of the picker; for a set of no engine, every command's. */
  choices(alias) {
    const commands = this.number ? [alias.commands?.[this.number]] : Object.values(alias.commands || {});
    return [...new Set(commands.flatMap((command) => (Array.isArray(command?.choices) ? command.choices : [])))];
  }

  input(entry) {
    const already = this.mode === "add" && Object.hasOwn(this.already, entry.id);
    const included = already || Object.hasOwn(this.row.values, entry.id);
    const value = already ? this.already[entry.id] : this.row.values[entry.id];
    const label = String(entry.name || entry.id);
    const attrs = 'data-set-value="' + escapeHtml(entry.id) + '" aria-label="' + escapeHtml(label) + '"';
    const template = entry.template || {};
    const choices = this.choices(entry);
    let input;
    if (template.type === "boolean") {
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
    const star = this.mode === "add" ? this.favorites()?.star(entry.id, "data-set-star", this.admin()) || "" : "";
    return '<div class="launch-set-value" data-set-id="' + escapeHtml(entry.id) + '" data-set-category="' + escapeHtml(entry.group) + '"><label><input type="checkbox" data-set-include="' + escapeHtml(entry.id) + '"' + (included ? " checked" : "") + (already ? " disabled" : "") + '><span>' + escapeHtml(label) + "</span>"
      + (already ? "<small>" + escapeHtml(t("launchAlreadyAdded")) + "</small>" : "") + "</label>" + star + input
      + "<small>" + escapeHtml(String(entry.comment || "")) + "</small></div>";
  }

  async toggleStar(button) {
    if (!this.admin()) return;
    try {
      const starred = await this.favorites().toggle(button.dataset.setStar);
      button.classList.toggle("on", starred);
      button.setAttribute("aria-pressed", String(starred));
      this.onFavorite();
    } catch (error) { toast(error.message); }
  }

  inclusions() {
    let count = 0;
    for (const item of this.dialog.querySelectorAll("[data-set-id]")) {
      const check = item.querySelector("[data-set-include]"), input = item.querySelector("[data-set-value]");
      input.disabled = !check.checked || check.disabled;
      input.required = check.checked && !check.disabled;
      item.classList.toggle("is-selected", check.checked);
      if (check.checked && !check.disabled) count++;
    }
    const countEl = this.dialog.querySelector("[data-set-count]");
    if (countEl) countEl.textContent = this.mode === "name" ? "" : t("launchSelectedCount", { n: count });
    const submit = this.dialog.querySelector('[data-t="launch-set-save"]');
    if (this.mode !== "name") for (const button of this.dialog.querySelectorAll('[type="submit"]')) button.disabled = !count;
    if (this.mode === "add") submit.textContent = t("launchAddCount", { n: count });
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
      if (!include?.checked || include.disabled) continue;
      const raw = [...this.dialog.querySelectorAll("[data-set-value]")].find(el => el.dataset.setValue === entry.id)?.value ?? "";
      const type = entry.template?.type;
      values[entry.id] = type === "boolean" ? raw === "true" : type === "number" ? (raw.trim() ? Number(raw) : null) : raw;
    }
    return values;
  }

  async save(update = false) {
    if (this.busy) return false;
    const values = this.mode === "name" ? {} : this.readValues();
    this.busy = true;
    this.working(true);
    this.dialog.querySelector('[type="submit"]').disabled = true;
    try {
      if (this.mode === "add" || this.mode === "name") {
        await this.apply(this.mode === "name" ? this.dialog.querySelector('[name="name"]').value.trim() : values);
        this.destroy(); return true;
      }
      const name = this.dialog.querySelector('[name="name"]').value.trim();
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
      if (!(await appConfirm(t("launchDiscardDraft")))) { this.dialog?.showModal(); return; }
    }
    this.destroy();
  }

  destroy() { this.dialog?.close(); this.dialog?.remove(); this.dialog = null; this.dirty = false; }

  async remove(set) {
    if (!this.admin() || !(await appConfirm(t("launchDeleteSet", { name: LaunchCards.name(set) })))) return false;
    try { await this.write("/api/launch-sets/remove", { id: set.id }); await this.reload(); return true; }
    catch (error) { toast(error.message); return false; }
  }

  async restore(set, values) {
    if (!this.admin() || !(await appConfirm(t("launchRestoreMaker")))) return false;
    try { await this.write("/api/launch-sets/put", { ...set, values, confirm: set.model }); await this.reload(set.id); return true; }
    catch (error) { toast(error.message); return false; }
  }
}
