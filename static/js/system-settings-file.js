// The row «Settings file» of /system (#768): everything the caravan is set to in one file, and back from it. What goes into the file is said before it is saved, and what a file
// changes before it is loaded: the page of before listed the sections after the press, by their names in the controller. What a file holds is settings-file.js.
import { Dating } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { SettingsFile } from "./settings-file.js";
import { SettingsLoad } from "./settings-load.js";
import { Reading } from "./system-reading.js";
import { SystemParts, SystemRow } from "./system-row.js";
import { Button, Switch } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class SystemSettingsFile extends SystemRow {
  static HEIRS = { choose: "system-file-shut", shut: "system-file-load", load: "system-file-load" };

  constructor(page) {
    super(page);
    // The settings as the file would have them, without the keys: read while somebody looks into the row, and not before.
    this.now = new Reading(async () => new SettingsFile((await page.call("/api/settings/export?secrets=0")).bundle));
    this.secrets = false;   // whether the keys and the accounts go along
    this.pass = "";         // the password they are shut with
    this.chosen = null;     // a file that was chosen to be loaded, and what the controller says of it: `warnings` are what a load of it leaves undone
    this.done = "";         // what the last loading did: it stands until the next press
    this.busy = false;
  }

  get id() { return "settings"; }
  get name() { return t("sysRowSettings"); }

  /** A file is made when it is asked for, and of settings that were read: the row asks nothing for its dot, and the page knows whether they were. */
  facts() { return { settingsUnread: !!this.page.unreadSettings.words }; }

  /** What the file would hold is said of now: the settings are changed on other pages while this one stands open. */
  async read({ beat = false } = {}) {
    if (!this.page.open.has(this.id) || !this.page.admin() || !this.now.due(beat)) return;
    await this.now.again();
    this.page.paint();
  }

  /** An opened row draws its field anew, empty: a password typed before that is no more, or a file would be shut with one nobody sees. */
  opened() { this.pass = ""; void this.read(); }

  // ── the drawing
  line(state) { return `<span>${escapeHtml(state === "settings-unread" ? this.page.unreadSettings.words : t("sysFileLine"))}</span>`; }

  action(_state, open) { return open || !this.page.admin() || !this.page.unreadSettings.saves(false) ? "" : this.button("save", "save", "system-file-quick"); }

  button(act, words, hook, more = {}) { return new Button({ text: typeof words === "string" ? t(words) : words.said, attrs: `data-sys-act="${act}" data-t="${hook}"`, ...more, disabled: this.busy || !!more.disabled }).html(); }

  body() {
    if (!this.page.admin()) return `<p>${escapeHtml(t("sysFileAdmin"))}</p><p class="sys-soft">${escapeHtml(t("sysFileWithout"))}</p><div class="sys-buttons">${this.button("save", "sysFileDo", "system-file-save", this.shut)}${this.button("choose", "sysFileLoad", "system-file-load", this.shut)}</div>`;
    return `${this.done ? `<p role="status" data-t="system-file-done">${escapeHtml(this.done)}</p>` : ""}${this.chosen ? this.loading() : this.saving()}`
      + '<input type="file" accept=".json,application/json" hidden data-in-place="file" data-sys-change="file" data-t="system-file-input">';
  }

  /** A button who looks may not press says why. */
  get shut() { return { disabled: true, title: t("sysFileAdmin") }; }

  static list(rows, cls = "") { return `<ul class="sys-list is-plain${cls}" data-t="system-file-parts">${rows.join("")}</ul>`; }

  saving() {
    // While the controller would make no file, nothing is said of what is in it, the reason stands in the row's line and on the button that is shut: a file to load is the way out.
    const unread = this.page.unreadSettings, save = unread.saves(this.secrets) ? {} : { disabled: true, title: unread.words };
    const parts = this.now.known ? SystemSettingsFile.list(this.now.value.parts.map((words) => `<li><span>${escapeHtml(words)}</span></li>`), " is-tight") : `<p class="sys-soft" data-t="system-file-unread">${escapeHtml(this.now.words)}</p>`;
    const inside = unread.saves(false) ? `<h3>${escapeHtml(t("sysFileInside"))}</h3>${parts}<p class="sys-soft">${escapeHtml(t("sysFileWithout"))}</p>` : "";
    const secrets = escapeHtml(t("sysFileSecrets"));
    return `<section class="sys-part is-file" data-in-place="saving">${inside}`
      + `<div class="sys-turn">${new Switch({ on: this.secrets, label: t("sysFileSecrets"), disabled: this.busy, attrs: 'data-sys-act="secrets" data-t="system-file-secrets"' }).html()}<span aria-hidden="true">${secrets}</span></div>`
      + `${this.secrets ? this.field("sysFilePass", "new-password", this.pass ? "" : `<span class="is-todo" data-t="system-file-bare">${escapeHtml(t("sysFileBare"))}</span>`) : ""}`
      + `<div class="sys-buttons">${this.button("save", "sysFileDo", "system-file-save", { kind: "main", ...save })}${this.button("choose", "sysFileLoad", "system-file-load")}</div></section>`;
  }

  field(words, complete, hint) {
    return `<div class="sys-add" data-in-place="pass:${words}"><label class="sys-field"><span>${escapeHtml(t(words))}</span><input type="password" autocomplete="${complete}" data-sys-type="pass" data-t="system-file-pass"></label>${hint}</div>`;
  }

  /** A file chosen to be loaded: when it was made, what of the present it changes, and what of it stays out. */
  loading() {
    const { name, savedAt, changes, keys, warnings } = this.chosen, has = (action) => changes.some((one) => one.action === action), n = this.taken;
    const at = savedAt ? ` <span class="sys-soft">${IsolatedWords.html("sysFileSavedAt", { at: Dating.of(lang).short(savedAt) })}</span>` : "", said = { replace: "sysFileReplace", same: "sysFileSame", locked: "sysFileLocked", skip: "sysFileSkip" };
    const rows = changes.map((one) => `<li data-t="system-file-change" data-t-id="${escapeHtml(one.name)}"><span>${escapeHtml(one.words)}</span><span class="${one.action === "same" ? "sys-soft" : "is-todo"}">${escapeHtml(t(said[one.action] || "sysFileSkip"))}</span></li>`);
    const accounts = changes.some((one) => one.name === "auth-db" && (one.action === "replace" || (one.action === "locked" && this.pass)));
    return `<section class="sys-part is-file" data-in-place="loading"><h3><bdi>${escapeHtml(name)}</bdi>${at}</h3>${SystemSettingsFile.list(rows, " is-file")}`
      + `${has("locked") ? this.field("sysFilePassOf", "off", this.pass ? "" : `<span class="sys-soft">${escapeHtml(t("sysFilePassNo"))}</span>`) : ""}`
      + `${accounts ? `<p class="is-todo" data-t="system-file-accounts">${escapeHtml(t("sysFilePeopleSo"))}</p>` : ""}${warnings.map((words) => `<p class="is-todo" data-t="system-file-warning">${escapeHtml(words)}</p>`).join("")}`
      + `<p class="sys-soft">${escapeHtml([n ? "" : t("sysFileNothing"), keys ? "" : t("sysFileNoKeys"), n ? t("sysFileCopy") : ""].filter(Boolean).join(" "))}</p>`
      + `<div class="sys-buttons">${this.button("load", { said: t("sysFileLoadDo", { n }) }, "system-file-do", { kind: "main", disabled: !n })}${this.button("shut", "cancel", "system-file-shut")}</div></section>`;
  }

  /** How many sections of the chosen file take the place of what is now: a locked one with its password only. */
  get taken() { return this.chosen.changes.filter((one) => one.action === "replace" || (one.action === "locked" && this.pass)).length; }

  // ── what a person does
  pressed(act) {
    const does = {
      save: () => void this.working(() => this.save()), load: () => void this.working(() => this.load()), choose: () => this.page.doc.querySelector('[data-t="system-file-input"]')?.click(),
      secrets: () => Object.assign(this, { secrets: !this.secrets, pass: "" }), shut: () => Object.assign(this, { chosen: null, pass: "" }),
    }[act];
    if (!does) return;
    if (act !== "choose") this.done = "";
    does();
    this.page.paint();
  }

  typed(act, control) { if (act === "pass") { this.pass = control.value; this.page.paint(); } }

  changed(act, _id, control) {
    const [file] = control.files || [];
    if (act !== "file" || !file) return;
    void this.working(async () => { await this.choose(file); });
    control.value = "";   // the same file chosen again is a choice too
  }

  /** What the controller is asked by a press: the buttons wait for its answer, and a refusal stands in the row. */
  async working(run) {
    this.busy = true;
    this.page.paint();
    try { await run(); this.busy = false; this.page.paint(); } catch (error) { this.busy = false; this.refuse(error); }
  }

  /** The file as it is now, made anew by the press. A password goes in a body and never in an address: addresses reach logs. From a shut row it is saved without the keys. */
  async save() {
    const secrets = this.secrets && this.page.open.has(this.id), { pass } = this;
    const { bundle } = await (secrets && pass ? this.page.call("/api/settings/export", { method: "POST", body: { secrets, passphrase: pass } }) : this.page.call(`/api/settings/export?secrets=${secrets ? 1 : 0}`));
    const name = SettingsFile.name(Date.now());
    this.page.save(name, JSON.stringify(bundle, null, 2));
    this.page.say(IsolatedWords.text(secrets ? "sysFileSavedKeys" : "sysFileSaved", { name }));
  }

  /** What the controller says of a file before anything is written. One that is no settings file is told by its name. */
  async choose(file) {
    let bundle = null;
    try { bundle = JSON.parse(await file.text()); } catch { /* said below: a file of another kind */ }
    if (!bundle?.files) throw new Error(IsolatedWords.text("sysFileNotOne", { name: file.name }));
    const said = await this.import({ bundle, dryRun: true });
    Object.assign(this, { pass: "", chosen: { name: file.name, bundle, savedAt: said.exportedAt, keys: SettingsFile.CREDENTIALS.some((one) => new SettingsFile(bundle).content(one) !== null), changes: new SettingsFile(bundle).changes(said.changes), warnings: new SettingsLoad(said).warnings() } });
  }

  /** The import answers a refusal with a code of 200. */
  async import(body) {
    const said = await this.page.call("/api/settings/import", { method: "POST", body });
    if (said.ok === false) throw Object.assign(new Error(said.error), { data: said });
    return said;
  }

  /** The chosen file over the present settings. Everything the page shows is read again after it, and after a refusal too: a part of the file may be in place by then. */
  async load() {
    const { bundle } = this.chosen, file = new SettingsFile(bundle);
    try {
      const said = await this.import({ bundle, passphrase: this.pass }), left = said.skipped.map((section) => file.lines(section).join(" · ")).join(", ");
      Object.assign(this, { chosen: null, pass: "", done: [new SettingsLoad(said).done(), IsolatedWords.text("sysFileKept", { path: said.backup }), left ? t("sysFileLeft", { what: left }) : ""].filter(Boolean).join(" ") });
    } finally { await this.page.read(); }
  }
}
